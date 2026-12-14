//! Kaca on a sticky note or a countdown card: the look a measured backdrop
//! gives (smoke or frost, at the least tint that reads, with the notch's
//! `ui/glass.rs` maths), the tones drawn on it and when a widget is measured.
//! Pure: the grab and the painting live in the hosts.

use std::time::Instant;

use crate::capture::Rect;
use crate::theme::{Accent, Palette};
use crate::ui::glass::{self, Extremes, Polarity, TINT_CAP};
use crate::ui::glass_policy::MIN_GAP;
use crate::ui::mascot::mix;
use crate::widgets::sticky::{blend, contrast, DipRect, Paper, Tones, INK};
use crate::widgets::sticky::{DONE_ALPHA, RULING_ALPHA, RULING_ALPHA_DARK, SECONDARY_ALPHA};

/// The glass under a Kaca widget's text: the tint's colour and share and the
/// rim's alpha, in hundredths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassFill {
    pub tint_rgb: u32,
    pub tint_pct: u8,
    pub rim_pct: u8,
}

/// A classic-mode backdrop already cut to one window: opaque BGRA, top-down,
/// covering `dest` (dip, in the window's unrotated drawing space).
/// `generation` changes whenever the pixels do, and no two backdrops shown at
/// once share one: the painters cache the uploaded bitmap by it.
pub struct KacaBackdrop {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
    pub dest: DipRect,
    pub generation: u64,
}

/// What a widget's backdrop made of its glass: smoke or frost, the tint, and
/// the backdrop pixel hardest on the ink (`None` before the first measure).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KacaLook {
    pub polarity: Polarity,
    pub tint: f32,
    pub worst: Option<u32>,
}

/// Before the first measure: smoke at the cap, as the notch's
/// `glass::unmeasured`.
pub fn unmeasured() -> KacaLook {
    KacaLook { polarity: Polarity::Smoke, tint: TINT_CAP, worst: None }
}

/// The look over a backdrop with extremes `e`, smoke tinting with `smoke`.
/// A `held` polarity stays unless the other is `FLIP_GAP` cheaper.
pub fn look_from(e: Extremes, smoke: u32, held: Option<Polarity>) -> KacaLook {
    let p = glass::decide(e, smoke, held);
    KacaLook {
        polarity: p,
        tint: glass::tint(p, e, smoke, false, 0),
        worst: Some(glass::worst(p, e)),
    }
}

const TEXT_MIN: f64 = 4.5;
const ACCENT_MIN: f64 = 3.0;

/// `from` pulled toward `ink` in 0.01 steps until it holds `min` on every
/// colour in `on`.
fn pull(from: u32, ink: u32, on: &[u32], min: f64) -> u32 {
    (0..=100)
        .map(|i| blend(ink, from, i as f32 / 100.0))
        .find(|c| on.iter().all(|bg| contrast(*c, *bg) >= min))
        .unwrap_or(ink)
}

/// The ruling: `alpha` of the ink over `fill`, weakened in 0.01 steps until
/// the ink keeps `TEXT_MIN` over it. The glass's ink is only just past it on
/// the fill, so the ruling may fade to the fill itself.
fn ruling(ink: u32, fill: u32, alpha: f32) -> u32 {
    (0..=(alpha * 100.0).round() as u32)
        .rev()
        .map(|i| blend(ink, fill, i as f32 / 100.0))
        .find(|l| contrast(ink, *l) >= TEXT_MIN)
        .unwrap_or(fill)
}

/// The tones of a Kaca widget with `look`. `fill` is the opaque colour the
/// text is judged on: the tint over the worst pixel, or before the first
/// measure over the pixel hardest on the ink (white under smoke, black under
/// frost), so the text reads on any backdrop. Secondary and done read on the
/// fill and on the ruling.
pub fn kaca_tones(look: &KacaLook, island: &Palette, accent: Accent) -> Tones {
    let p = look.polarity;
    let (ink, tint_rgb) = (p.ink(), p.tint_rgb(island.surface));
    let (bare, pastel_accent, ruling_alpha) = match p {
        Polarity::Smoke => (0xFFFFFF, island.accent, RULING_ALPHA_DARK),
        Polarity::Frost => (0x000000, blend(INK, accent.light_rgb(), 0.22), RULING_ALPHA),
    };
    let fill = mix(look.worst.unwrap_or(bare), tint_rgb, look.tint);
    let line = ruling(ink, fill, ruling_alpha);
    Tones {
        fill,
        title: ink,
        body: ink,
        secondary: pull(blend(ink, fill, SECONDARY_ALPHA), ink, &[fill, line], TEXT_MIN),
        done: pull(blend(ink, fill, DONE_ALPHA), ink, &[fill, line], TEXT_MIN),
        accent: pull(pastel_accent, ink, &[fill], ACCENT_MIN),
        strip: None,
        line,
        glass: Some(GlassFill {
            tint_rgb,
            tint_pct: (look.tint * 100.0).round() as u8,
            rim_pct: (p.rim() * 100.0).round() as u8,
        }),
    }
}

/// A text colour `rgb` on `t`: on glass, pulled toward the ink until it
/// keeps 4.5:1 on the fill and the ruling; on any other paper, as it is.
pub fn text_rgb(rgb: u32, t: &Tones) -> u32 {
    if t.glass.is_none() {
        return rgb;
    }
    pull(rgb, t.body, &[t.fill, t.line], TEXT_MIN)
}

/// Smoke glass carries light text, like a dark paper.
pub fn is_dark(look: &KacaLook) -> bool {
    look.polarity == Polarity::Smoke
}

/// The paper Kaca draws as under the solid fallback.
pub fn solid_paper(p: Polarity) -> Paper {
    match p {
        Polarity::Frost => Paper::Krem,
        Polarity::Smoke => Paper::Gelap,
    }
}

/// Why a widget might be measured now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Shown, or switched to Kaca.
    Shown,
    /// A drag, resize, roll or untuck ended.
    MoveEnd,
    /// The wallpaper changed.
    Settings,
    /// A display or DPI change.
    Display,
    /// The 1 s check saw the windows above or below it change.
    WindowsChanged,
}

/// Whether a widget measured last at `last` is measured now. A covered one
/// never is (the grab would see the window over it); a windows change waits
/// `MIN_GAP` since the last measure.
pub fn measure_due(why: Why, last: Option<Instant>, now: Instant, covered: bool) -> bool {
    if covered {
        return false;
    }
    match why {
        Why::WindowsChanged => last.is_none_or(|t| now.saturating_duration_since(t) >= MIN_GAP),
        _ => true,
    }
}

/// Whether any window rect in `above` overlaps `paper` by a positive area.
pub fn covered(paper: Rect, above: &[Rect]) -> bool {
    above.iter().any(|r| !paper.intersect(r).is_empty())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::theme::{island, Surface};
    use crate::ui::glass::{need, FLIP_GAP};

    /// Black, white, half and half, mid grey, and saturated red with white.
    const BACKDROPS: [Extremes; 5] = [
        Extremes { darkest: 0x000000, lightest: 0x000000 },
        Extremes { darkest: 0xFFFFFF, lightest: 0xFFFFFF },
        Extremes { darkest: 0x000000, lightest: 0xFFFFFF },
        Extremes { darkest: 0x808080, lightest: 0x808080 },
        Extremes { darkest: 0xE03131, lightest: 0xFFFFFF },
    ];

    const WHYS: [Why; 5] =
        [Why::Shown, Why::MoveEnd, Why::Settings, Why::Display, Why::WindowsChanged];

    fn surfaces() -> impl Iterator<Item = Surface> {
        Surface::ALL.iter().copied().filter(|s| *s != Surface::Auto)
    }

    fn assert_reads(t: &Tones, bg: u32, what: &str) {
        let text = [("title", t.title), ("body", t.body), ("secondary", t.secondary), ("done", t.done)];
        for (name, c) in text {
            let r = contrast(c, bg);
            assert!(r >= 4.5, "{name} {c:06X} on {bg:06X} is {r:.2}:1 ({what})");
        }
        let r = contrast(t.accent, bg);
        assert!(r >= 3.0, "accent {:06X} on {bg:06X} is {r:.2}:1 ({what})", t.accent);
    }

    /// Every text tone keeps 4.5:1 over the ruling too (`Tones::line`).
    fn assert_reads_over_ruling(t: &Tones, what: &str) {
        let text = [("title", t.title), ("body", t.body), ("secondary", t.secondary), ("done", t.done)];
        for (name, c) in text {
            let r = contrast(c, t.line);
            assert!(r >= 4.5, "{name} {c:06X} on the ruling {:06X} is {r:.2}:1 ({what})", t.line);
        }
    }

    #[test]
    fn unmeasured_is_smoke_at_cap() {
        let l = unmeasured();
        assert_eq!(l.polarity, Polarity::Smoke);
        assert_eq!(l.tint, TINT_CAP);
        assert_eq!(l.worst, None);
        assert!(is_dark(&l));
    }

    #[test]
    fn kaca_text_reads_on_any_backdrop() {
        for s in surfaces() {
            for &accent in Accent::ALL {
                let pal = island(accent, s);
                // Before the first measure the text must read on any
                // backdrop: smoke is judged over white, frost over black.
                let frost = KacaLook { polarity: Polarity::Frost, ..unmeasured() };
                for (look, hardest) in [(unmeasured(), 0xFFFFFF), (frost, 0x000000)] {
                    let t = kaca_tones(&look, &pal, accent);
                    let what = format!("unmeasured {:?}, {s:?}, {accent:?}", look.polarity);
                    let tint_rgb = look.polarity.tint_rgb(pal.surface);
                    assert_eq!(t.fill, mix(hardest, tint_rgb, look.tint), "{what}");
                    assert_reads(&t, t.fill, &what);
                    assert_reads_over_ruling(&t, &what);
                }
                for e in BACKDROPS {
                    for held in [None, Some(Polarity::Smoke), Some(Polarity::Frost)] {
                        let look = look_from(e, pal.surface, held);
                        let t = kaca_tones(&look, &pal, accent);
                        let g = t.glass.expect("Kaca tones carry a glass fill");
                        let what = format!("{e:X?}, held {held:?}, {s:?}, {accent:?}");
                        assert_reads(&t, t.fill, &what);
                        assert_reads_over_ruling(&t, &what);
                        let other = match look.polarity {
                            Polarity::Smoke => e.darkest,
                            Polarity::Frost => e.lightest,
                        };
                        let far = mix(other, g.tint_rgb, look.tint);
                        assert_reads(&t, far, &format!("far extreme, {what}"));
                    }
                }
            }
        }
    }

    #[test]
    fn coloured_text_reads_on_any_kaca() {
        use crate::widgets::styles::{fg_rgb, Fg};
        for s in surfaces() {
            for &accent in Accent::ALL {
                let pal = island(accent, s);
                let frost = KacaLook { polarity: Polarity::Frost, ..unmeasured() };
                let mut looks = vec![unmeasured(), frost];
                for e in BACKDROPS {
                    for held in [None, Some(Polarity::Smoke), Some(Polarity::Frost)] {
                        looks.push(look_from(e, pal.surface, held));
                    }
                }
                for look in looks {
                    let t = kaca_tones(&look, &pal, accent);
                    for f in [Fg::Merah, Fg::Biru, Fg::Hijau] {
                        let c = text_rgb(fg_rgb(f, is_dark(&look)), &t);
                        let what = format!("{f:?} {c:06X}, {look:?}, {s:?}, {accent:?}");
                        let (on_fill, on_line) = (contrast(c, t.fill), contrast(c, t.line));
                        assert!(on_fill >= 4.5, "on the fill {:06X}: {on_fill:.2}:1, {what}", t.fill);
                        assert!(on_line >= 4.5, "on the ruling {:06X}: {on_line:.2}:1, {what}", t.line);
                    }
                }
            }
        }
    }

    #[test]
    fn coloured_text_keeps_its_colour_off_kaca() {
        use crate::widgets::styles::{fg_rgb, Fg};
        let pal = island(Accent::Sage, Surface::Espresso);
        for paper in Paper::ALL.into_iter().filter(|p| *p != Paper::Kaca) {
            let t = crate::widgets::sticky::tones(paper, &pal, Accent::Sage);
            for f in [Fg::Merah, Fg::Biru, Fg::Hijau] {
                for dark in [false, true] {
                    assert_eq!(text_rgb(fg_rgb(f, dark), &t), fg_rgb(f, dark), "{paper:?}");
                }
            }
        }
    }

    #[test]
    fn light_backdrop_is_frost_dark_is_smoke() {
        let smoke = island(Accent::Sage, Surface::Espresso).surface;
        let light = Extremes { darkest: 0xF8F8F8, lightest: 0xF8F8F8 };
        let dark = Extremes { darkest: 0x101010, lightest: 0x101010 };
        assert_eq!(look_from(light, smoke, None).polarity, Polarity::Frost);
        assert_eq!(look_from(dark, smoke, None).polarity, Polarity::Smoke);
        assert!(!is_dark(&look_from(light, smoke, None)));
        assert!(is_dark(&look_from(dark, smoke, None)));
    }

    #[test]
    fn held_polarity_needs_flip_gap() {
        let smoke = island(Accent::Sage, Surface::Espresso).surface;
        let hundredths = |a: f32| (a * 100.0).round() as i32;
        let gap = hundredths(FLIP_GAP);
        let mut kept_some = false;
        let mut flipped_some = false;
        for g in 0..=255u32 {
            let grey = g * 0x010101;
            let e = Extremes { darkest: grey, lightest: grey };
            let s = hundredths(need(Polarity::Smoke, e, smoke, false));
            let f = hundredths(need(Polarity::Frost, e, smoke, false));
            for (held, kept, other, other_p) in [
                (Polarity::Smoke, s, f, Polarity::Frost),
                (Polarity::Frost, f, s, Polarity::Smoke),
            ] {
                let cheaper_by = kept - other;
                let got = look_from(e, smoke, Some(held)).polarity;
                if cheaper_by > 0 && cheaper_by < gap {
                    assert_eq!(got, held, "grey {grey:06X}: other cheaper by {cheaper_by}");
                    kept_some = true;
                } else if cheaper_by >= gap {
                    assert_eq!(got, other_p, "grey {grey:06X}: other cheaper by {cheaper_by}");
                    flipped_some = true;
                }
            }
        }
        assert!(kept_some, "some grey is a borderline backdrop");
        assert!(flipped_some, "some grey flips a held polarity");
    }

    #[test]
    fn solid_paper_maps() {
        assert_eq!(solid_paper(Polarity::Frost), Paper::Krem);
        assert_eq!(solid_paper(Polarity::Smoke), Paper::Gelap);
    }

    #[test]
    fn covered_widget_is_never_due() {
        let now = Instant::now();
        for why in WHYS {
            assert!(!measure_due(why, None, now, true), "{why:?}, never measured");
            let long_ago = now.checked_sub(Duration::from_secs(60)).unwrap_or(now);
            assert!(!measure_due(why, Some(long_ago), now, true), "{why:?}, a minute ago");
        }
    }

    #[test]
    fn windows_changed_waits_two_seconds() {
        let t0 = Instant::now();
        let after = |ms: u64| t0 + Duration::from_millis(ms);
        assert!(!measure_due(Why::WindowsChanged, Some(t0), after(1900), false));
        assert!(measure_due(Why::WindowsChanged, Some(t0), after(2000), false));
        assert!(measure_due(Why::WindowsChanged, None, t0, false));
        assert!(measure_due(Why::MoveEnd, Some(t0), after(100), false));
        for why in WHYS.into_iter().filter(|w| *w != Why::WindowsChanged) {
            assert!(measure_due(why, Some(t0), t0, false), "{why:?}");
        }
        // A last measure later than now (a clock read out of order) waits.
        assert!(!measure_due(Why::WindowsChanged, Some(after(1000)), t0, false));
    }

    #[test]
    fn covered_needs_real_overlap() {
        let paper = Rect::new(100, 100, 200, 150);
        assert!(!covered(paper, &[]));
        // Touching the right, left, bottom and top edges only.
        assert!(!covered(paper, &[Rect::new(300, 100, 50, 50)]));
        assert!(!covered(paper, &[Rect::new(50, 100, 50, 50)]));
        assert!(!covered(paper, &[Rect::new(100, 250, 50, 50)]));
        assert!(!covered(paper, &[Rect::new(100, 50, 50, 50)]));
        // One pixel of overlap at the bottom-right corner.
        assert!(covered(paper, &[Rect::new(299, 249, 10, 10)]));
        // One window that misses and one that overlaps.
        assert!(covered(paper, &[Rect::new(0, 0, 10, 10), Rect::new(150, 150, 10, 10)]));
        // A window with no area over the paper covers nothing.
        assert!(!covered(paper, &[Rect::new(150, 150, 0, 50)]));
        assert!(!covered(paper, &[Rect::new(150, 150, 50, 0)]));
        // A monitor left of and above the primary: negative coordinates.
        let left = Rect::new(-1920, -200, 200, 150);
        assert!(!covered(left, &[Rect::new(-1720, -200, 50, 50)]));
        assert!(!covered(left, &[Rect::new(-1920, -50, 50, 50)]));
        assert!(covered(left, &[Rect::new(-1721, -51, 10, 10)]));
    }
}
