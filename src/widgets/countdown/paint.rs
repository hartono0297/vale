//! How a countdown card looks: the geometry the host's pointer shares, the
//! tones per phase, and the drawing. The card is drawn in dip under a scale
//! transform, inside a transparent margin for the soft shadow (a sticky
//! note's: alpha 0 there is click-through).

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_ROUNDED_RECT, ID2D1RenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_FAR,
    DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    IDWriteTextLayout,
};
use windows_numerics::{Matrix3x2, Vector2};

use crate::i18n::Lang;
use crate::shot_edit::gfx::color;
use crate::widgets::countdown::label::{Label, Phase};
use crate::widgets::countdown::model::Countdown;
use crate::widgets::countdown::{CARD_H, CARD_W};
use crate::widgets::kaca::KacaBackdrop;
use crate::widgets::paint::{RADIUS, Res, SHADOW, draw_glass};
use crate::widgets::sticky::{DipRect, Tones};

/// The transparent room around the card for its shadow, on every side (dip).
pub const MARGIN: f32 = SHADOW;
/// The header strip's height, and the text's inset from the card's sides.
const HEADER_H: f32 = 36.0;
/// 12, not the mockup's 14: a 24 character footer in the Mono font (600 of
/// 1000 em a glyph) is 172.8 dip at 12 dip.
const PAD: f32 = 12.0;
const TITLE_PT: f32 = 13.0;
const UNIT_PT: f32 = 15.0;
const FOOTER_PT: f32 = 12.0;
/// The number never shrinks below this to fit.
const NUMBER_MIN: f32 = 24.0;

/// Where the parts of a card go, in dip from the card's top-left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardLayout {
    pub header: DipRect,
    /// The "···" button, at the header's right end.
    pub dots: DipRect,
    pub number: DipRect,
    pub unit: DipRect,
    pub footer: DipRect,
}

pub fn layout() -> CardLayout {
    let inner = CARD_W - 2.0 * PAD;
    CardLayout {
        header: DipRect::new(0.0, 0.0, CARD_W, HEADER_H),
        dots: DipRect::new(CARD_W - 10.0 - 24.0, 6.0, 24.0, 24.0),
        number: DipRect::new(PAD, 40.0, inner, 56.0),
        unit: DipRect::new(PAD, 98.0, inner, 22.0),
        footer: DipRect::new(PAD, CARD_H - PAD - 22.0, inner, 22.0),
    }
}

/// The big number's size: "Hari ini!" is a word, so smaller.
pub fn number_size(phase: Phase) -> f32 {
    if phase == Phase::Today { 34.0 } else { 48.0 }
}

/// The unit's tone: on the day the title's (and semibold), afterwards the
/// quieter secondary; every one holds 4.5:1 on the paper.
pub fn unit_tone(t: &Tones, phase: Phase) -> u32 {
    match phase {
        Phase::Ahead => t.body,
        Phase::Today => t.title,
        Phase::Past => t.secondary,
    }
}

pub fn number_tone(t: &Tones, phase: Phase) -> u32 {
    if phase == Phase::Past { t.secondary } else { t.title }
}

/// How wide `s` is drawn at `size` (dip), with tabular figures for the number.
pub fn text_width(res: &Res, s: &str, size: f32, weight: u16, tabular: bool) -> f32 {
    let made = if tabular {
        res.layout_tabular(s, size, weight, 10_000.0)
    } else {
        res.layout(s, size, weight, 10_000.0)
    };
    let mut m = DWRITE_TEXT_METRICS::default();
    match made {
        Ok(l) if unsafe { l.GetMetrics(&mut m) }.is_ok() => m.width,
        _ => 0.0,
    }
}

/// The number's size in a box `width` wide: its phase's size, stepped down
/// until it fits (a wide font draws "Hari ini!" wider than the card).
pub fn number_fit(res: &Res, s: &str, phase: Phase, width: f32) -> f32 {
    let mut size = number_size(phase);
    while size > NUMBER_MIN && text_width(res, s, size, 700, true) > width {
        size -= 1.0;
    }
    size
}

fn unit_weight(phase: Phase) -> u16 {
    if phase == Phase::Today { 600 } else { 500 }
}

fn rr(x: f32, y: f32, w: f32, h: f32, r: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h },
        radiusX: r,
        radiusY: r,
    }
}

/// One line of text in `r`, cut with an ellipsis where the box ends.
fn line(
    rt: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    res: &Res,
    layout: IDWriteTextLayout,
    r: DipRect,
    rgb: u32,
    align: DWRITE_PARAGRAPH_ALIGNMENT,
) {
    unsafe {
        let _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        let _ = layout.SetMaxWidth(r.w);
        let _ = layout.SetMaxHeight(r.h);
        let _ = layout.SetParagraphAlignment(align);
        if let Ok(sign) = res.gfx.dwrite.CreateEllipsisTrimmingSign(&layout) {
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            let _ = layout.SetTrimming(&trimming, &sign);
        }
        brush.SetColor(&color(rgb, 1.0));
        rt.DrawTextLayout(Vector2::new(r.x, r.y), &layout, brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
    }
}

/// Draws card `c` saying `l` into a target the size of the card plus
/// `MARGIN` on every side at `scale` (DPI over 96). The "···" shows at
/// `dots_alpha` (0 at rest, 1 while the pointer is over the card).
#[allow(clippy::too_many_arguments)]
pub fn draw(
    rt: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    res: &Res,
    c: &Countdown,
    l: &Label,
    lang: Lang,
    tones: &Tones,
    dots_alpha: f32,
    scale: f32,
    backdrop: Option<&KacaBackdrop>,
) {
    let set = |rgb: u32, a: f32| unsafe { brush.SetColor(&color(rgb, a)) };
    let at = layout();
    unsafe {
        rt.SetTransform(&(Matrix3x2::translation(MARGIN, MARGIN) * Matrix3x2::scale(scale, scale)));
    }
    // A soft shadow, then the paper (a sticky note's); glass has no shadow.
    if let Some(g) = tones.glass {
        let flat = Matrix3x2::scale(scale, scale);
        draw_glass(rt, brush, res, g, &rr(0.0, 0.0, CARD_W, CARD_H, RADIUS), backdrop, &flat, 1.0);
    } else {
        for (grow, alpha) in [(5.0, 0.035), (3.0, 0.05), (1.5, 0.07)] {
            set(0x000000, alpha);
            unsafe {
                rt.FillRoundedRectangle(
                    &rr(-grow, -grow + 2.0, CARD_W + 2.0 * grow, CARD_H + 2.0 * grow, RADIUS + grow),
                    brush,
                );
            }
        }
        set(tones.fill, 1.0);
        unsafe { rt.FillRoundedRectangle(&rr(0.0, 0.0, CARD_W, CARD_H, RADIUS), brush) };
    }
    if let Some(strip) = tones.strip {
        set(strip, 1.0);
        unsafe {
            let top = D2D_RECT_F { left: 0.0, top: 0.0, right: CARD_W, bottom: 3.0 };
            rt.PushAxisAlignedClip(&top, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.FillRoundedRectangle(&rr(0.0, 0.0, CARD_W, 3.0 + 2.0 * RADIUS, RADIUS), brush);
            rt.PopAxisAlignedClip();
        }
    }

    // The title, up to the "···".
    let h = at.header;
    let title_box = DipRect::new(PAD, h.y, at.dots.x - 4.0 - PAD, h.h);
    if let Ok(t) = res.layout(&c.shown_title(lang), TITLE_PT, 600, title_box.w) {
        line(rt, brush, res, t, title_box, tones.title, DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    }
    if dots_alpha > 0.0 {
        set(tones.secondary, dots_alpha.min(1.0));
        let (cx, cy) = (at.dots.x + at.dots.w / 2.0, at.dots.y + at.dots.h / 2.0);
        for dx in [-4.5f32, 0.0, 4.5] {
            unsafe {
                rt.FillEllipse(
                    &D2D1_ELLIPSE { point: Vector2::new(cx + dx, cy), radiusX: 1.4, radiusY: 1.4 },
                    brush,
                );
            }
        }
    }

    // The number sits at the bottom of its box, on the unit, so a smaller
    // "Hari ini!" stays next to it; it shrinks to fit a wide font.
    let size = number_fit(res, &l.number, l.phase, at.number.w);
    if let Ok(n) = res.layout_tabular(&l.number, size, 700, at.number.w) {
        let ink = number_tone(tones, l.phase);
        line(rt, brush, res, n, at.number, ink, DWRITE_PARAGRAPH_ALIGNMENT_FAR);
    }
    if let Ok(u) = res.layout(&l.unit, UNIT_PT, unit_weight(l.phase), at.unit.w) {
        let ink = unit_tone(tones, l.phase);
        line(rt, brush, res, u, at.unit, ink, DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    }
    if let Ok(f) = res.layout(&l.footer, FOOTER_PT, 400, at.footer.w) {
        line(rt, brush, res, f, at.footer, tones.secondary, DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    }
    unsafe { rt.SetTransform(&Matrix3x2::identity()) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Accent, Surface, island};
    use crate::widgets::countdown::{CARD_H, CARD_W};
    use crate::config::UiFont;
    use crate::widgets::sticky::{Paper, contrast, tones};

    const SURFACES: [Surface; 6] = [
        Surface::Espresso,
        Surface::Graphite,
        Surface::Sea,
        Surface::Night,
        Surface::Plum,
        Surface::Terminal,
    ];

    fn inside(r: &DipRect) -> bool {
        r.x >= 0.0 && r.y >= 0.0 && r.right() <= CARD_W && r.bottom() <= CARD_H && r.w > 0.0 && r.h > 0.0
    }

    fn overlap(a: &DipRect, b: &DipRect) -> bool {
        a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    }

    #[test]
    fn layout_fits_the_card() {
        let l = layout();
        let parts = [l.header, l.number, l.unit, l.footer];
        for r in parts.iter().chain([&l.dots]) {
            assert!(inside(r), "{r:?} inside {CARD_W} x {CARD_H}");
        }
        for (i, a) in parts.iter().enumerate() {
            for b in &parts[i + 1..] {
                assert!(!overlap(a, b), "{a:?} and {b:?} overlap");
            }
        }
        // The dots sit in the header, at its right end.
        assert!(l.dots.x >= l.header.x && l.dots.right() <= l.header.right());
        assert!(l.dots.y >= l.header.y && l.dots.bottom() <= l.header.bottom());
        assert!(l.dots.x > l.header.x + l.header.w / 2.0, "right half: {:?}", l.dots);
        assert!(l.header.right() - l.dots.right() <= 12.0, "near the right end: {:?}", l.dots);
    }

    /// Every kind of label, on every weekday, in both languages.
    fn all_labels() -> Vec<(Lang, Label)> {
        use crate::widgets::countdown::label::label;
        use chrono::{NaiveDate, NaiveTime};
        let at = |d: NaiveDate, h: u32, m: u32| d.and_time(NaiveTime::from_hms_opt(h, m, 0).unwrap());
        let mut out = Vec::new();
        for lang in [Lang::Id, Lang::En] {
            for offset in 0..7 {
                let now_day = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap() + chrono::Days::new(offset);
                let now = at(now_day, 10, 0);
                let mut c = Countdown::fresh("c".into(), now_day);
                for (date, time) in [
                    (now_day, None),                                           // Hari ini!
                    (now_day, Some(NaiveTime::from_hms_opt(9, 0, 0).unwrap())), // arrived
                    (now_day + chrono::Days::new(3), None),                     // days ahead
                    (now_day + chrono::Days::new(3650), Some(NaiveTime::from_hms_opt(17, 0, 0).unwrap())),
                    (now_day + chrono::Days::new(1), Some(NaiveTime::from_hms_opt(9, 0, 0).unwrap())),
                    (now_day, Some(NaiveTime::from_hms_opt(10, 59, 0).unwrap())), // minutes
                    (now_day - chrono::Days::new(3650), None),                   // past
                ] {
                    c.date = date;
                    c.time = time;
                    out.push((lang, label(lang, &c, now)));
                }
            }
        }
        out
    }

    #[test]
    fn every_label_fits_in_both_fonts() {
        let at = layout();
        for font in UiFont::ALL.iter().copied() {
            let res = Res::new(font).expect("resources");
            for (lang, l) in all_labels() {
                let n = number_fit(&res, &l.number, l.phase, at.number.w);
                let w = text_width(&res, &l.number, n, 700, true);
                assert!(w <= at.number.w, "{font:?} {lang:?} number {:?} at {n}: {w}", l.number);
                assert!(n >= 28.0, "{font:?} {:?} stays big: {n}", l.number);
                let w = text_width(&res, &l.unit, UNIT_PT, unit_weight(l.phase), false);
                assert!(w <= at.unit.w, "{font:?} {lang:?} unit {:?}: {w}", l.unit);
                let w = text_width(&res, &l.footer, FOOTER_PT, 400, false);
                assert!(w <= at.footer.w, "{font:?} {lang:?} footer {:?}: {w}", l.footer);
            }
        }
    }

    #[test]
    fn a_number_that_fits_keeps_its_size() {
        let at = layout();
        for font in UiFont::ALL.iter().copied() {
            let res = Res::new(font).expect("resources");
            assert_eq!(number_fit(&res, "12", Phase::Ahead, at.number.w), 48.0);
            assert_eq!(number_fit(&res, "Today!", Phase::Today, at.number.w), 34.0);
        }
    }

    #[test]
    fn number_sizes() {
        assert_eq!(number_size(Phase::Ahead), 48.0);
        assert_eq!(number_size(Phase::Past), 48.0);
        assert_eq!(number_size(Phase::Today), 34.0);
    }

    #[test]
    fn tones_hold_contrast() {
        for surface in SURFACES {
            for accent in Accent::ALL {
                let island = island(*accent, surface);
                for paper in Paper::ALL {
                    let t = tones(paper, &island, *accent);
                    for phase in [Phase::Ahead, Phase::Today, Phase::Past] {
                        for (name, ink) in [
                            ("number", number_tone(&t, phase)),
                            ("unit", unit_tone(&t, phase)),
                            ("footer", t.secondary),
                        ] {
                            let c = contrast(ink, t.fill);
                            assert!(
                                c >= 4.5,
                                "{paper:?} {name} {phase:?} on {surface:?}/{accent:?}: {c:.2}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn past_is_quieter_and_today_stands_out() {
        let island = island(Accent::ALL[0], Surface::Espresso);
        let t = tones(Paper::Krem, &island, Accent::ALL[0]);
        assert_eq!(number_tone(&t, Phase::Past), t.secondary);
        assert_eq!(unit_tone(&t, Phase::Past), t.secondary);
        assert_eq!(number_tone(&t, Phase::Ahead), t.title);
        assert_eq!(unit_tone(&t, Phase::Ahead), t.body);
        assert_eq!(unit_tone(&t, Phase::Today), t.title);
        assert!(unit_weight(Phase::Today) > unit_weight(Phase::Ahead));
    }

    #[test]
    fn countdown_kaca_card_has_no_shadow() {
        use crate::ui::glass::Polarity;
        use crate::widgets::countdown::label::label;
        use crate::widgets::kaca::{KacaLook, kaca_tones};
        use crate::widgets::paint::offscreen;
        use chrono::{NaiveDate, NaiveTime};
        use windows::core::Interface;

        let look = KacaLook { polarity: Polarity::Smoke, tint: 0.40, worst: None };
        let t = kaca_tones(&look, &island(Accent::ALL[0], Surface::Espresso), Accent::ALL[0]);
        let day = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let c = Countdown::fresh("c".into(), day + chrono::Days::new(3));
        let l = label(Lang::En, &c, day.and_time(NaiveTime::from_hms_opt(10, 0, 0).unwrap()));
        let res = Res::new(UiFont::Sans).expect("resources");
        let size = ((CARD_W + 2.0 * MARGIN) as i32, (CARD_H + 2.0 * MARGIN) as i32);
        let pixels = offscreen(&res, size, |cv| {
            let (rt, brush, _) = cv.parts();
            let rt: ID2D1RenderTarget = rt.cast().expect("a render target");
            draw(&rt, brush, &res, &c, &l, Lang::En, &t, 0.0, 1.0, None);
        });
        let alpha = |x: f32, y: f32| pixels[((y as i32 * size.0 + x as i32) * 4 + 3) as usize] as i32;
        // 3 dip left of the card, half way down: the shadow band.
        assert_eq!(alpha(MARGIN - 3.0, MARGIN + CARD_H / 2.0), 0, "no shadow round a Kaca card");
        // Inside the card's left edge, left of the text: the tint alone.
        let a = alpha(MARGIN + 6.0, MARGIN + CARD_H / 2.0);
        assert!((a - 102).abs() <= 3, "the card is the tint, 0.40 opaque: alpha {a}");
    }
}
