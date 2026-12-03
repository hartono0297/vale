//! Kaca, the glass notch fill: the value ranges the config reads, the
//! backdrop blur pipeline, the small-state tint, what a frame asks of the
//! renderer and the screen rect a capture covers.

use std::sync::LazyLock;

use super::geometry::ShapeRect;
use super::mascot::mix;
use crate::theme::{Accent, Palette};
use super::notch_colour::{contrast, CREAM, INK};

/// A rect on the screen: (left, top, right, bottom), physical px.
pub type ScreenRect = (i32, i32, i32, i32);

pub const GLASS_TINT_MIN: u8 = 0;
pub const GLASS_TINT_MAX: u8 = 80;
pub const GLASS_TINT_DEFAULT: u8 = 0;
pub const GLASS_BLUR_MIN: u8 = 8;
pub const GLASS_BLUR_MAX: u8 = 48;
pub const GLASS_BLUR_DEFAULT: u8 = 20;

pub const DOWNSCALE: u32 = 4;
pub const SATURATE: f32 = 1.5;
pub const BRIGHTEN: f32 = 1.0;

/// The rim: a white line `RIM_W` dip wide inside the edge, at the polarity's
/// alpha (times the glass share). On a Notch it is clear down to `RIM_FROM` of
/// the height and full from `RIM_FULL`, so the island still hangs from the
/// screen edge.
pub const RIM_W: f32 = 1.0;
pub const RIM_FROM: f32 = 0.18;
pub const RIM_FULL: f32 = 0.45;
/// The white sheen fading up from the bottom edge, at the polarity's alpha.
pub const SHEEN_H: f32 = 14.0;

/// The least tint, as a share, over a backdrop that already suits the ink:
/// the glass never reads fully bare.
pub const SMOKE_FLOOR: f32 = 0.12;
pub const FROST_FLOOR: f32 = 0.15;
/// The most tint `need` asks for; past it the glass would stop being glass.
pub const TINT_CAP: f32 = 0.75;
/// The contrast the ink must reach on the worst backdrop pixel, and on a
/// raised tile over it.
pub const GLASS_TARGET: f32 = 4.8;
pub const TILE_TARGET: f32 = 4.5;
/// The frost tint's colour; smoke uses the colour the caller passes.
pub const FROST_RGB: u32 = 0xFFFBF5;
/// How much cheaper the other polarity must be before a held one flips, so
/// the glass does not flicker between smoke and frost on a borderline backdrop.
pub const FLIP_GAP: f32 = 0.10;
/// The raised tile's fill over the tinted glass, as (colour, alpha).
pub const RAISED_SMOKE: (u32, f32) = (0xFFFFFF, 0.08);
pub const RAISED_HI_SMOKE: f32 = 0.12;
pub const RAISED_FROST: (u32, f32) = (0xFFFBF5, 0.30);
/// The rim and the sheen at the bottom edge, per polarity (alpha).
pub const RIM_SMOKE: f32 = 0.28;
pub const RIM_FROST: f32 = 0.6;
pub const SHEEN_SMOKE: f32 = 0.06;
pub const SHEEN_FROST: f32 = 0.12;

/// Whether the glass turns smoke (dark, light ink) or frost (light, dark ink).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polarity {
    Smoke,
    Frost,
}

/// The darkest and the lightest backdrop pixel (0xRRGGBB) under a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extremes {
    pub darkest: u32,
    pub lightest: u32,
}

impl Polarity {
    /// The ink drawn on this glass.
    pub fn ink(self) -> u32 {
        match self {
            Polarity::Smoke => CREAM,
            Polarity::Frost => INK,
        }
    }
    /// The tint's colour: `smoke` for smoke, frost white for frost.
    pub fn tint_rgb(self, smoke: u32) -> u32 {
        match self {
            Polarity::Smoke => smoke,
            Polarity::Frost => FROST_RGB,
        }
    }
    pub fn floor(self) -> f32 {
        match self {
            Polarity::Smoke => SMOKE_FLOOR,
            Polarity::Frost => FROST_FLOOR,
        }
    }
    pub fn rim(self) -> f32 {
        match self {
            Polarity::Smoke => RIM_SMOKE,
            Polarity::Frost => RIM_FROST,
        }
    }
    pub fn sheen(self) -> f32 {
        match self {
            Polarity::Smoke => SHEEN_SMOKE,
            Polarity::Frost => SHEEN_FROST,
        }
    }
    /// The raised tile's fill as (colour, alpha).
    pub fn raised(self) -> (u32, f32) {
        match self {
            Polarity::Smoke => RAISED_SMOKE,
            Polarity::Frost => RAISED_FROST,
        }
    }
}

/// The backdrop pixel that is hardest on this polarity's ink: the lightest
/// under light ink, the darkest under dark ink.
pub fn worst(p: Polarity, e: Extremes) -> u32 {
    match p {
        Polarity::Smoke => e.lightest,
        Polarity::Frost => e.darkest,
    }
}

/// The least tint (in 0.01 steps, up to `TINT_CAP`) that lets the ink reach
/// `GLASS_TARGET` on the worst pixel and, for a tile, `TILE_TARGET` on the
/// raised fill over it. `TINT_CAP` when nothing passes.
pub fn need(p: Polarity, e: Extremes, smoke: u32, tile: bool) -> f32 {
    let (w, rgb, ink) = (worst(p, e), p.tint_rgb(smoke), p.ink());
    let (raised, raised_a) = p.raised();
    let cap = (TINT_CAP * 100.0).round() as u32;
    for i in 0..=cap {
        let a = i as f32 / 100.0;
        let glass = mix(w, rgb, a);
        let ok = contrast(ink, glass) >= GLASS_TARGET
            && (!tile || contrast(ink, mix(glass, raised, raised_a)) >= TILE_TARGET);
        if ok {
            return a;
        }
    }
    TINT_CAP
}

/// A tint in whole hundredths, so needs compare without float noise.
fn hundredths(a: f32) -> i32 {
    (a * 100.0).round() as i32
}

/// The contrast the polarity's ink gets on glass of tint `tint` over the
/// backdrop pixel `worst`.
pub fn ink_contrast(p: Polarity, worst: u32, tint: f32, smoke: u32) -> f32 {
    contrast(p.ink(), mix(worst, p.tint_rgb(smoke), tint))
}

/// The polarity with the lower raw need (a tie is frost). A held polarity
/// stays unless the other is `FLIP_GAP` cheaper.
pub fn decide(on: Extremes, smoke: u32, held: Option<Polarity>) -> Polarity {
    let s = hundredths(need(Polarity::Smoke, on, smoke, false));
    let f = hundredths(need(Polarity::Frost, on, smoke, false));
    let best = if s < f { Polarity::Smoke } else { Polarity::Frost };
    let Some(h) = held else { return best };
    let (kept, other) = if h == Polarity::Smoke { (s, f) } else { (f, s) };
    if kept - other >= hundredths(FLIP_GAP) { best } else { h }
}

/// The tint drawn: the need, never under the polarity's floor or the slider.
pub fn tint(p: Polarity, e: Extremes, smoke: u32, tile: bool, slider: u8) -> f32 {
    need(p, e, smoke, tile).max(p.floor()).max(f32::from(slider) / 100.0)
}

/// A Notch's rim from top to bottom as (position, alpha) stops at `rim`.
pub fn rim_stops(rim: f32) -> [(f32, f32); 4] {
    [(0.0, 0.0), (RIM_FROM, 0.0), (RIM_FULL, rim), (1.0, rim)]
}

/// What a glass frame asks of the renderer (`render::Frame::glass`). A
/// classic island draws it only while the renderer holds a backdrop
/// (`Renderer::set_backdrop`); without one it draws as if `glass` were
/// `None`. A live island draws it either way (`unmeasured`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassFrame {
    /// How far the fill is glass (0..=1), morphing like the fill: the solid
    /// fill fades by `1 - share`, the glass layers come in by `share`, and
    /// the Notch's shoulders shrink to 0 (`geometry::glass_shoulder`).
    pub share: f32,
    /// Smoke or frost, one for the small states and the panel alike, so
    /// nothing jumps while the panel opens or closes.
    pub polarity: Polarity,
    /// The small states' tint (`tint` over the small shape's extremes).
    pub tint: f32,
    /// The open panel's tint, made with the raised tile in mind. The
    /// renderer blends the two by how far the panel is open (`blend_tint`).
    pub panel_tint: f32,
    /// The backdrop pixel under the small shape that is hardest on the ink
    /// (`worst`), the one `tint` was made for.
    pub small_worst: u32,
    /// The same under the panel's shape; `small_worst` while no panel is known.
    pub panel_worst: u32,
    /// The island's surface colour, which smoke tints with.
    pub smoke: u32,
    /// The accent the light palette is made for (`theme::glass_palette`).
    pub accent: Accent,
}

/// What the tints of a frame are made from: the polarity, the small shape's
/// and the panel's backdrop extremes, the smoke colour and the tint slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TintKey {
    pub polarity: Polarity,
    pub small: Option<Extremes>,
    pub panel: Option<Extremes>,
    pub smoke: u32,
    pub slider: u8,
}

/// The tints and worst pixels of a glass frame, made once per `TintKey`, so a
/// frame that changes none of it runs no `need` loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tints {
    pub key: TintKey,
    pub tint: f32,
    pub panel_tint: f32,
    pub small_worst: u32,
    pub panel_worst: u32,
}

impl Tints {
    /// The panel falls back to the small extremes, and with no backdrop yet
    /// both tints are the polarity's floor or the slider, made for the worst
    /// pixel the polarity could meet (black under frost, white under smoke).
    pub fn new(key: TintKey) -> Tints {
        let TintKey { polarity, small, panel, smoke, slider } = key;
        let bare = polarity.floor().max(f32::from(slider) / 100.0);
        let unknown = match polarity {
            Polarity::Smoke => 0xFFFFFF,
            Polarity::Frost => 0x000000,
        };
        let small_worst = small.map_or(unknown, |e| worst(polarity, e));
        let panel = panel.or(small);
        Tints {
            key,
            tint: small.map_or(bare, |e| tint(polarity, e, smoke, false, slider)),
            panel_tint: panel.map_or(bare, |e| tint(polarity, e, smoke, true, slider)),
            small_worst,
            panel_worst: panel.map_or(small_worst, |e| worst(polarity, e)),
        }
    }

    /// The tints for `key`: the ones in `cache` when they were made for it,
    /// else made now and left in `cache`.
    pub fn cached(cache: &mut Option<Tints>, key: TintKey) -> Tints {
        match *cache {
            Some(t) if t.key == key => t,
            _ => *cache.insert(Tints::new(key)),
        }
    }
}

/// What a frame asks of the renderer for Kaca: nothing at share 0 or for
/// Jadi muka. The tints come from the small shape's and the panel's backdrop
/// extremes (`Tints::new`). The island and the demo draw through
/// `frame_of` with cached tints; this is the plain form the tests read.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn frame(
    share: f32,
    face: bool,
    glass_tint: u8,
    polarity: Polarity,
    small: Option<Extremes>,
    panel: Option<Extremes>,
    smoke: u32,
    accent: Accent,
) -> Option<GlassFrame> {
    if share <= 0.0 || face {
        return None;
    }
    let key = TintKey { polarity, small, panel, smoke, slider: glass_tint };
    frame_of(share, face, &Tints::new(key), accent)
}

/// `frame` from tints made before (`Tints::cached`).
pub fn frame_of(share: f32, face: bool, t: &Tints, accent: Accent) -> Option<GlassFrame> {
    if share <= 0.0 || face {
        return None;
    }
    Some(GlassFrame {
        share,
        polarity: t.key.polarity,
        tint: t.tint,
        panel_tint: t.panel_tint,
        small_worst: t.small_worst,
        panel_worst: t.panel_worst,
        smoke: t.key.smoke,
        accent,
    })
}

/// Live glass with no snapshot measured under it yet: the live backdrop
/// shows at once, but nothing says how light it is. Smoke at `TINT_CAP`, its
/// worst pixel taken as the island's own surface, keeps the cream ink at
/// least as readable as the solid smoke island.
pub fn unmeasured(smoke: u32, accent: Accent, share: f32) -> GlassFrame {
    GlassFrame {
        share,
        polarity: Polarity::Smoke,
        tint: TINT_CAP,
        panel_tint: TINT_CAP,
        small_worst: smoke,
        panel_worst: smoke,
        smoke,
        accent,
    }
}

/// Whether a glass frame is `unmeasured`: live glass whose small shape has
/// no extremes yet. A classic island draws no glass without a snapshot, and
/// a live one that measured once keeps those extremes.
pub fn is_unmeasured(live: bool, small: Option<Extremes>) -> bool {
    live && small.is_none()
}

/// The tint drawn while the island morphs between a small state and the
/// panel: `small` closed, `panel` fully open, in between by `panel_share`
/// (cut to 0..=1), so neither the open nor the close jumps.
pub fn blend_tint(small: f32, panel: f32, panel_share: f32) -> f32 {
    let t = if panel_share.is_nan() { 0.0 } else { panel_share.clamp(0.0, 1.0) };
    small + (panel - small) * t
}

/// The margin round a backdrop capture, in physical px: the reach of the
/// 3-pass box blur in full-size pixels, so the blur at the island's edge
/// sees what lies past it.
pub fn pad(glass_blur: u8) -> i32 {
    (3 * blur_radius(glass_blur) * DOWNSCALE) as i32
}

/// `shape` (logical px in a window whose top-left is `origin` at `scale`)
/// on the screen, rounded outward.
pub fn on_screen(origin: (i32, i32), scale: f32, shape: ShapeRect) -> ScreenRect {
    let px = |v: f32| v * scale;
    (
        origin.0 + px(shape.x).floor() as i32,
        origin.1 + px(shape.y).floor() as i32,
        origin.0 + px(shape.x + shape.w).ceil() as i32,
        origin.1 + px(shape.y + shape.h).ceil() as i32,
    )
}

/// The overlap of `a` and `b`; empty (right <= left or bottom <= top) when
/// they do not meet.
pub fn clip(a: ScreenRect, b: ScreenRect) -> ScreenRect {
    let (l, t) = (a.0.max(b.0), a.1.max(b.1));
    (l, t, a.2.min(b.2).max(l), a.3.min(b.3).max(t))
}

/// The screen rect a backdrop for `shape` covers: the shape on screen,
/// padded by `pad` and clipped to `monitor`, the island's monitor, so the
/// blur's margin never reaches a neighbour monitor or the uncovered part of
/// the virtual screen (which reads black).
pub fn capture_rect(origin: (i32, i32), scale: f32, shape: ShapeRect, glass_blur: u8, monitor: ScreenRect) -> ScreenRect {
    let (l, t, r, b) = on_screen(origin, scale, shape);
    let pad = pad(glass_blur);
    clip((l - pad, t - pad, r + pad, b + pad), monitor)
}

/// The smallest shape holding both `a` and `b` (its radius is `a`'s).
pub fn shape_union(a: ShapeRect, b: ShapeRect) -> ShapeRect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    ShapeRect {
        x,
        y,
        w: (a.x + a.w).max(b.x + b.w) - x,
        h: (a.y + a.h).max(b.y + b.h) - y,
        radius: a.radius,
    }
}

/// The darkest and lightest pixels of `b` inside `rect` (screen px), the
/// shape a tint is for: the blur's margin round it does not count. The
/// whole capture's extremes when `rect` misses the backdrop.
pub fn extremes_within(b: &Backdrop, rect: ScreenRect) -> Extremes {
    let step = if b.step > 0.0 { b.step } else { 1.0 };
    let span = |lo: i32, hi: i32, origin: i32, n: u32| {
        let a = (((lo - origin) as f32 / step).floor().max(0.0) as u32).min(n);
        let z = (((hi - origin) as f32 / step).ceil().max(0.0) as u32).min(n);
        (a, z)
    };
    let (x0, x1) = span(rect.0, rect.2, b.origin.0, b.w);
    let (y0, y1) = span(rect.1, rect.3, b.origin.1, b.h);
    if x0 >= x1 || y0 >= y1 || b.bgra.len() < (b.w * b.h * 4) as usize {
        return Extremes { darkest: b.darkest, lightest: b.lightest };
    }
    let rows = || {
        (y0..y1).flat_map(|y| {
            let row = ((y * b.w + x0) * 4) as usize..((y * b.w + x1) * 4) as usize;
            b.bgra[row].chunks_exact(4)
        })
    };
    extremes_of(rows())
}

/// Per-pass box radius in downscaled pixels for the blur slider.
pub fn blur_radius(glass_blur: u8) -> u32 {
    ((glass_blur as f32 / 4.0).round() as u32).max(1)
}

/// Box average of f x f blocks (BGRA in, BGRA out with alpha 255).
pub fn downscale(bgra: &[u8], w: u32, h: u32, f: u32) -> (u32, u32, Vec<u8>) {
    let (ow, oh) = ((w / f).max(1), (h / f).max(1));
    let mut out = vec![255u8; (ow * oh * 4) as usize];
    for oy in 0..oh {
        for ox in 0..ow {
            let mut sum = [0u32; 3];
            let mut n = 0u32;
            for y in oy * f..((oy + 1) * f).min(h) {
                for x in ox * f..((ox + 1) * f).min(w) {
                    let o = ((y * w + x) * 4) as usize;
                    for c in 0..3 {
                        sum[c] += bgra[o + c] as u32;
                    }
                    n += 1;
                }
            }
            let o = ((oy * ow + ox) * 4) as usize;
            for c in 0..3 {
                out[o + c] = ((sum[c] + n / 2) / n.max(1)) as u8;
            }
        }
    }
    (ow, oh, out)
}

/// One running-sum box pass along a line of `n` pixels at `stride` bytes apart.
fn box_line(buf: &mut [u8], start: usize, stride: usize, n: usize, r: usize, tmp: &mut Vec<u8>) {
    let win = (2 * r + 1) as u32;
    for c in 0..3 {
        tmp.clear();
        tmp.extend((0..n).map(|i| buf[start + i * stride + c]));
        let at = |i: isize| tmp[i.clamp(0, n as isize - 1) as usize] as u32;
        let mut sum: u32 = (-(r as isize)..=r as isize).map(at).sum();
        for i in 0..n {
            buf[start + i * stride + c] = ((sum + win / 2) / win) as u8;
            sum = sum + at(i as isize + r as isize + 1) - at(i as isize - r as isize);
        }
    }
}

/// Three passes of horizontal plus vertical box blur, edges clamped, alpha untouched.
pub fn box_blur3(bgra: &mut [u8], w: u32, h: u32, r: u32) {
    let (w, h, r) = (w as usize, h as usize, r as usize);
    if w == 0 || h == 0 || r == 0 {
        return;
    }
    let mut tmp = Vec::with_capacity(w.max(h));
    for _ in 0..3 {
        for y in 0..h {
            box_line(bgra, y * w * 4, 4, w, r, &mut tmp);
        }
        for x in 0..w {
            box_line(bgra, x * 4, w * 4, h, r, &mut tmp);
        }
    }
}

/// Saturate around luma, then brighten (BGRA bytes).
pub fn grade(bgra: &mut [u8], saturate: f32, brighten: f32) {
    for p in bgra.chunks_exact_mut(4) {
        let (b, g, r) = (p[0] as f32, p[1] as f32, p[2] as f32);
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let f = |c: f32| ((y + (c - y) * saturate) * brighten).round().clamp(0.0, 255.0) as u8;
        p[0] = f(b);
        p[1] = f(g);
        p[2] = f(r);
    }
}

/// The darkest and the lightest pixel of BGRA bytes; both 0 when empty.
pub fn extremes(bgra: &[u8]) -> Extremes {
    extremes_of(bgra.chunks_exact(4))
}

/// sRGB bytes as linear light, made once: the extremes scan reads three per
/// pixel, and a table costs far less than three `powf` calls.
static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let s = i as f32 / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    })
});

/// The relative luminance of an `0xRRGGBB` colour (WCAG), 0..=1.
pub fn luminance(rgb: u32) -> f32 {
    let lin = &*LINEAR;
    let c = |s: u32| lin[((rgb >> s) & 0xFF) as usize];
    0.2126 * c(16) + 0.7152 * c(8) + 0.0722 * c(0)
}

/// The pixels with the lowest and the highest relative luminance, in one
/// pass; the first one wins a tie.
fn extremes_of<'a>(pixels: impl Iterator<Item = &'a [u8]>) -> Extremes {
    let lin = &*LINEAR;
    let (mut lo, mut hi) = ((f32::MAX, 0u32), (f32::MIN, 0u32));
    for p in pixels {
        let l = 0.2126 * lin[p[2] as usize] + 0.7152 * lin[p[1] as usize] + 0.0722 * lin[p[0] as usize];
        if l < lo.0 || l > hi.0 {
            let rgb = (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32;
            if l < lo.0 {
                lo = (l, rgb);
            }
            if l > hi.0 {
                hi = (l, rgb);
            }
        }
    }
    Extremes { darkest: lo.1, lightest: hi.1 }
}

/// The panel palette for a small glass state over `behind` (the tinted
/// backdrop): colours that fail against it fall back to `ink`, the
/// polarity's own.
pub fn small_palette(panel: Palette, behind: u32, ink: u32) -> Palette {
    let text = |c: u32| if contrast(c, behind) >= 4.5 { c } else { ink };
    let mark = |c: u32| if contrast(c, behind) >= 3.0 { c } else { ink };
    Palette {
        surface: behind,
        raised: behind,
        raised_hi: behind,
        track: behind,
        column: behind,
        placeholder: behind,
        dot_off: mark(panel.dot_off),
        text: text(panel.text),
        accent: mark(panel.accent),
        on_accent: panel.on_accent,
        secondary: text(panel.secondary),
        sage: mark(panel.sage),
        ochre: mark(panel.ochre),
        plum: mark(panel.plum),
    }
}

pub struct Backdrop {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
    /// Physical screen pixel of the capture's top-left.
    pub origin: (i32, i32),
    /// Physical pixels per backdrop pixel.
    pub step: f32,
    pub darkest: u32,
    pub lightest: u32,
    pub generation: u64,
}

/// A fixed sample "wallpaper" for Settings' preview: a soft diagonal gradient
/// from #2C8C88 to #E2683C with one light blob, `w` x `h` opaque BGRA. Pure and
/// deterministic, so the preview never captures the screen.
pub fn sample_backdrop(w: u32, h: u32) -> Vec<u8> {
    const FROM: [f32; 3] = [44.0, 140.0, 136.0];
    const TO: [f32; 3] = [226.0, 104.0, 60.0];
    const BLOB: [f32; 3] = [255.0, 244.0, 226.0];
    let mut out = Vec::with_capacity((w as usize) * (h as usize) * 4);
    let (fw, fh) = ((w.max(2) - 1) as f32, (h.max(2) - 1) as f32);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / fw, y as f32 / fh);
            let t = ((u + v) / 2.0).clamp(0.0, 1.0);
            // The blob sits right of centre, toward the top, wider than tall
            // in pixels so it reads on a wide screen.
            let (dx, dy) = (u - 0.68, v - 0.30);
            let k = (-(dx * dx / 0.020 + dy * dy / 0.060)).exp() * 0.55;
            let c = |i: usize| {
                let base = FROM[i] + (TO[i] - FROM[i]) * t;
                (base + (BLOB[i] - base) * k).round().clamp(0.0, 255.0) as u8
            };
            out.extend_from_slice(&[c(2), c(1), c(0), 255]);
        }
    }
    out
}

pub fn build_backdrop(shot: &[u8], w: u32, h: u32, origin: (i32, i32), glass_blur: u8, generation: u64) -> Backdrop {
    build_backdrop_graded(shot, w, h, origin, glass_blur, generation, SATURATE)
}

/// The blur and saturation a snapshot backdrop is built with. Live glass is
/// blurred and saturated by the compositor, so its snapshot is only the
/// fallback for text colour and gets the default blur and no extra saturation.
pub fn snapshot_grade(live: bool, blur: u8) -> (u8, f32) {
    if live { (GLASS_BLUR_DEFAULT, 1.0) } else { (blur, SATURATE) }
}

pub fn build_backdrop_graded(shot: &[u8], w: u32, h: u32, origin: (i32, i32), glass_blur: u8, generation: u64, saturate: f32) -> Backdrop {
    let (bw, bh, mut bgra) = downscale(shot, w, h, DOWNSCALE);
    box_blur3(&mut bgra, bw, bh, blur_radius(glass_blur));
    grade(&mut bgra, saturate, BRIGHTEN);
    let Extremes { darkest, lightest } = extremes(&bgra);
    Backdrop { w: bw, h: bh, bgra, origin, step: DOWNSCALE as f32, darkest, lightest, generation }
}

/// `build_backdrop_graded` for a shot the screen DC already shrank by
/// `prescaled` (`capture::win::grab_measure`). It shrinks only what is left
/// of `DOWNSCALE`, and keeps the blur's reach in screen pixels, so its
/// extremes match the full build's. A `prescaled` past `DOWNSCALE` keeps
/// its own step and blurs with a shorter radius.
#[allow(clippy::too_many_arguments)]
pub fn build_measure(shot: &[u8], w: u32, h: u32, origin: (i32, i32), prescaled: u32, glass_blur: u8, generation: u64, saturate: f32) -> Backdrop {
    let prescaled = prescaled.max(1);
    let rest = (DOWNSCALE / prescaled).max(1);
    let (bw, bh, mut bgra) = if rest > 1 { downscale(shot, w, h, rest) } else { (w, h, shot.to_vec()) };
    let step = prescaled * rest;
    let reach = blur_radius(glass_blur) * DOWNSCALE;
    let radius = ((reach as f32 / step as f32).round() as u32).max(1);
    box_blur3(&mut bgra, bw, bh, radius);
    grade(&mut bgra, saturate, BRIGHTEN);
    let Extremes { darkest, lightest } = extremes(&bgra);
    Backdrop { w: bw, h: bh, bgra, origin, step: step as f32, darkest, lightest, generation }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_backdrop_is_opaque_and_varied() {
        let px = sample_backdrop(64, 32);
        assert_eq!(px.len(), 64 * 32 * 4);
        assert!(px.chunks(4).all(|p| p[3] == 255));
        assert_ne!(&px[0..3], &px[(64 * 32 - 1) * 4..(64 * 32 - 1) * 4 + 3]);
    }

    #[test]
    fn sample_backdrop_runs_from_teal_to_orange() {
        let px = sample_backdrop(100, 50);
        let at = |x: usize, y: usize| {
            let p = &px[(y * 100 + x) * 4..][..4];
            (p[2] as i32, p[1] as i32, p[0] as i32)
        };
        let (r0, _, b0) = at(0, 0);
        let (r1, _, b1) = at(99, 49);
        assert!(r1 > r0 && b1 < b0);
        assert_eq!(sample_backdrop(0, 5).len(), 0);
    }

    #[test] fn blur_radius_maps_the_slider() {
        assert_eq!((blur_radius(8), blur_radius(20), blur_radius(48)), (2, 5, 12));
    }
    #[test] fn downscale_averages_blocks() {
        let mut px = vec![0u8; 8 * 4 * 4];
        for y in 0..4 { for x in 4..8 { let o = (y * 8 + x) * 4; px[o..o + 3].copy_from_slice(&[255, 255, 255]); } }
        let (w, h, out) = downscale(&px, 8, 4, 4);
        assert_eq!((w, h), (2, 1));
        assert_eq!(&out[0..4], &[0, 0, 0, 255]);
        assert_eq!(&out[4..8], &[255, 255, 255, 255]);
    }
    #[test] fn blur_keeps_a_flat_image_flat_and_spreads_an_edge() {
        let mut flat = [90u8, 120, 200, 255].repeat(20 * 10);
        box_blur3(&mut flat, 20, 10, 3);
        assert!(flat.chunks(4).all(|p| p == [90, 120, 200, 255]));
        let mut edge = vec![0u8; 20 * 1 * 4];
        for x in 10..20 { edge[x * 4..x * 4 + 4].copy_from_slice(&[255, 255, 255, 255]); }
        box_blur3(&mut edge, 20, 1, 3);
        assert!(edge[9 * 4] > 0 && edge[9 * 4] < 255, "edge got soft");
        assert_eq!(edge[0], 0); assert_eq!(edge[19 * 4], 255);
    }
    #[test] fn grade_saturates_and_brightens_but_keeps_grey_grey() {
        let mut grey = vec![100u8, 100, 100, 255];
        grade(&mut grey, SATURATE, BRIGHTEN);
        assert_eq!(&grey[..3], &[100, 100, 100]);
        let mut red = vec![40u8, 40, 200, 255];
        grade(&mut red, 2.0, 1.0);
        assert!(red[2] > 200 && red[0] < 40);
    }
    #[test] fn backdrop_records_its_darkest_pixel() {
        let mut px = [200u8, 200, 200, 255].repeat(16 * 16);
        for y in 0..8 { for x in 0..8 { let o = (y * 16 + x) * 4; px[o..o + 3].copy_from_slice(&[0, 0, 0]); } }
        let b = build_backdrop(&px, 16, 16, (100, 0), 8, 7);
        assert_eq!((b.w, b.h, b.origin, b.generation), (4, 4, (100, 0), 7));
        assert!(contrast(b.darkest, 0x000000) < contrast(0xC8C8C8, 0x000000));
    }
    #[test]
    fn a_capture_is_clipped_to_the_islands_monitor() {
        // (10, 0, 200 x 40) at 1.5 from (1000, 0) is (1015, 0)-(1315, 60);
        // blur 36 is radius 9, so the pad is 3 * 9 * 4 = 108 physical px.
        let s = ShapeRect { x: 10.0, y: 0.0, w: 200.0, h: 40.0, radius: 12.0 };
        assert_eq!((pad(36), pad(8)), (108, 24));
        assert_eq!(on_screen((1000, 0), 1.5, s), (1015, 0, 1315, 60));
        // A monitor far bigger than the padded shape leaves it whole.
        let huge = (-10_000, -10_000, 10_000, 10_000);
        assert_eq!(capture_rect((1000, 0), 1.5, s, 36, huge), (907, -108, 1423, 168));
        // The island's own monitor cuts the pad above its top edge and past
        // its left edge, never reaching into the neighbour's pixels (or the
        // uncovered part of the virtual screen).
        let monitor = (960, 0, 2880, 1080);
        assert_eq!(capture_rect((1000, 0), 1.5, s, 36, monitor), (960, 0, 1423, 168));
        // A shorter neighbour on the right: the pad stops at the boundary.
        let left = (-1920, 0, 1320, 900);
        assert_eq!(capture_rect((1000, 0), 1.5, s, 36, left), (907, 0, 1320, 168));
        // Rects that do not meet clip to an empty one.
        let (l, t, r, b) = clip((0, 0, 10, 10), (20, 20, 30, 30));
        assert!(r <= l || b <= t);
    }

    #[test]
    fn a_morph_capture_covers_both_ends() {
        let a = ShapeRect { x: 100.0, y: 0.0, w: 500.0, h: 300.0, radius: 20.0 };
        let b = ShapeRect { x: 250.0, y: 0.0, w: 200.0, h: 40.0, radius: 12.0 };
        let u = shape_union(a, b);
        assert_eq!((u.x, u.y, u.w, u.h), (100.0, 0.0, 500.0, 300.0));
        let c = ShapeRect { x: 50.0, w: 100.0, ..b };
        let u = shape_union(c, b);
        assert_eq!((u.x, u.y, u.w, u.h), (50.0, 0.0, 400.0, 40.0));
    }

    #[test]
    fn the_tint_blends_across_the_panel_morph_both_ways() {
        let (small, panel) = (0.55, 0.20);
        // Opening: the panel's share goes 0, 0.5, 1 with the morph.
        let open: Vec<f32> = [0.0, 0.5, 1.0].iter().map(|&t| blend_tint(small, panel, t)).collect();
        // Closing: it goes 1, 0.5, 0.
        let close: Vec<f32> = [0.0, 0.5, 1.0].iter().map(|&t| blend_tint(small, panel, 1.0 - t)).collect();
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(open[0], small) && near(open[1], 0.375) && near(open[2], panel), "{open:?}");
        assert!(near(close[0], panel) && near(close[1], 0.375) && near(close[2], small), "{close:?}");
        // Out-of-range shares (a spring's overshoot) stay between the two.
        assert!(near(blend_tint(small, panel, 1.2), panel) && near(blend_tint(small, panel, -0.1), small));
    }

    #[test]
    fn glass_frame_follows_the_share() {
        use Polarity::{Frost, Smoke};
        let acc = crate::theme::Accent::Sage;
        let small = Extremes { darkest: 0x000000, lightest: 0x404040 };
        assert_eq!(frame(0.0, false, 20, Frost, Some(small), None, SMOKE_RGB, acc), None);
        // Jadi muka never gets glass.
        assert_eq!(frame(1.0, true, 20, Frost, Some(small), None, SMOKE_RGB, acc), None);
        let g = frame(0.4, false, 20, Frost, Some(small), None, SMOKE_RGB, acc).unwrap();
        assert_eq!((g.share, g.polarity, g.smoke, g.accent), (0.4, Frost, SMOKE_RGB, acc));
        assert_eq!((g.tint, g.small_worst), (tint(Frost, small, SMOKE_RGB, false, 20), 0x000000));
        // No panel known: the panel reads the small extremes, with the tile.
        assert_eq!((g.panel_tint, g.panel_worst), (tint(Frost, small, SMOKE_RGB, true, 20), 0x000000));
        // A panel known: its own extremes, on the same polarity.
        let panel = Extremes { darkest: 0x808080, lightest: 0xFFFFFF };
        let g = frame(1.0, false, 0, Smoke, Some(small), Some(panel), SMOKE_RGB, acc).unwrap();
        assert_eq!((g.tint, g.small_worst), (tint(Smoke, small, SMOKE_RGB, false, 0), 0x404040));
        assert_eq!((g.panel_tint, g.panel_worst), (tint(Smoke, panel, SMOKE_RGB, true, 0), 0xFFFFFF));
        // Without a backdrop yet: the floor or the slider, over the worst
        // pixel each polarity could meet.
        let g = frame(1.0, false, 0, Frost, None, None, SMOKE_RGB, acc).unwrap();
        assert_eq!((g.tint, g.panel_tint, g.small_worst, g.panel_worst), (0.15, 0.15, 0x000000, 0x000000));
        let g = frame(1.0, false, 30, Smoke, None, None, SMOKE_RGB, acc).unwrap();
        assert_eq!((g.tint, g.panel_tint, g.small_worst, g.panel_worst), (0.30, 0.30, 0xFFFFFF, 0xFFFFFF));
    }

    #[test] fn small_palette_falls_back_to_the_ink_it_is_given() {
        let panel = crate::theme::glass_palette(crate::theme::Accent::Terracotta);
        let dark = mix(0x000000, FROST_RGB, 0.55);
        let p = small_palette(panel, dark, INK);
        assert_eq!((p.text, p.secondary, p.accent), (INK, INK, INK));
        let light = mix(0xFFFFFF, FROST_RGB, 0.25);
        let p = small_palette(panel, light, INK);
        assert_eq!((p.secondary, p.accent), (panel.secondary, panel.accent));
        // On smoke a colour that fails falls back to cream, not INK.
        let island = crate::theme::island(crate::theme::Accent::Terracotta, crate::theme::Surface::Espresso);
        let pale = mix(0xFFFFFF, SMOKE_RGB, 0.15);
        let p = small_palette(island, pale, CREAM);
        assert_eq!((p.text, p.secondary), (CREAM, CREAM));
    }

    const GREYS: [u32; 6] = [0x000000, 0x2B2B2B, 0x756D58, 0xA9BC9F, 0xC6E4FF, 0xFFFFFF];
    const BLACK: Extremes = Extremes { darkest: 0x000000, lightest: 0x000000 };
    const WHITE: Extremes = Extremes { darkest: 0xFFFFFF, lightest: 0xFFFFFF };
    const SMOKE_RGB: u32 = 0x17120F;

    #[test]
    fn need_reaches_the_target_on_both_polarities() {
        let lum = |c: u32| contrast(c, 0x000000);
        for &d in &GREYS {
            for &l in &GREYS {
                if lum(d) > lum(l) {
                    continue;
                }
                let e = Extremes { darkest: d, lightest: l };
                for p in [Polarity::Smoke, Polarity::Frost] {
                    let a = need(p, e, SMOKE_RGB, false);
                    if a >= TINT_CAP {
                        continue;
                    }
                    let on = |a: f32| contrast(p.ink(), mix(worst(p, e), p.tint_rgb(SMOKE_RGB), a));
                    assert!(on(a) >= GLASS_TARGET, "{p:?} {e:?} a={a}");
                    if a > 0.0 {
                        let less = ((a * 100.0).round() - 1.0) / 100.0;
                        assert!(on(less) < GLASS_TARGET, "{p:?} {e:?} a-0.01={less}");
                    }
                }
            }
        }
    }

    #[test]
    fn need_with_tile_holds_4_5_on_the_raised_fill() {
        let e = Extremes { darkest: 0x52482A, lightest: 0xA3BF94 };
        let p = Polarity::Smoke;
        let (plain, tiled) = (need(p, e, SMOKE_RGB, false), need(p, e, SMOKE_RGB, true));
        assert!(tiled >= plain);
        let glass = mix(worst(p, e), p.tint_rgb(SMOKE_RGB), tiled);
        let (rgb, a) = p.raised();
        assert!(contrast(p.ink(), mix(glass, rgb, a)) >= TILE_TARGET);
    }

    #[test]
    fn smoke_is_clear_on_black_and_frost_on_white() {
        assert_eq!(need(Polarity::Smoke, BLACK, SMOKE_RGB, false), 0.0);
        assert_eq!(need(Polarity::Frost, WHITE, SMOKE_RGB, false), 0.0);
        assert_eq!(decide(BLACK, SMOKE_RGB, None), Polarity::Smoke);
        assert_eq!(decide(WHITE, SMOKE_RGB, None), Polarity::Frost);
        let olive = Extremes { darkest: 0x796D4D, lightest: 0x7F704F };
        assert_eq!(decide(olive, SMOKE_RGB, None), Polarity::Smoke);
    }

    #[test]
    fn decide_holds_until_the_other_is_a_tenth_cheaper() {
        // Extremes (a grey pair, every 3rd level) whose raw needs differ by
        // exactly `gap` hundredths; the costlier polarity is returned too.
        let find = |gap: i32| {
            let hundredths = |a: f32| (a * 100.0).round() as i32;
            for d in (0..=255u32).step_by(3) {
                for l in (d..=255u32).step_by(3) {
                    let e = Extremes { darkest: d * 0x010101, lightest: l * 0x010101 };
                    let s = hundredths(need(Polarity::Smoke, e, SMOKE_RGB, false));
                    let f = hundredths(need(Polarity::Frost, e, SMOKE_RGB, false));
                    if s - f == gap {
                        return (e, Polarity::Smoke, Polarity::Frost);
                    }
                    if f - s == gap {
                        return (e, Polarity::Frost, Polarity::Smoke);
                    }
                }
            }
            panic!("no extremes with a gap of {gap}")
        };
        let (nine, held9, other9) = find(9);
        assert_eq!(decide(nine, SMOKE_RGB, Some(held9)), held9);
        assert_eq!(decide(nine, SMOKE_RGB, None), other9);
        let (ten, held10, other10) = find(10);
        assert_eq!(decide(ten, SMOKE_RGB, Some(held10)), other10);
        // Held on the cheaper one it never moves.
        assert_eq!(decide(ten, SMOKE_RGB, Some(other10)), other10);
    }

    #[test]
    fn tint_has_floors_and_the_slider_is_a_minimum() {
        assert_eq!(tint(Polarity::Smoke, BLACK, SMOKE_RGB, false, 0), 0.12);
        assert_eq!(tint(Polarity::Frost, WHITE, SMOKE_RGB, false, 0), 0.15);
        assert_eq!(tint(Polarity::Frost, WHITE, SMOKE_RGB, false, 40), 0.40);
    }

    #[test]
    fn extremes_within_reads_inside_the_rect_only() {
        // 16 x 16 backdrop px from (100, 0), 4 physical px each: a black
        // border margin round a grey middle.
        let mut bgra = [0u8, 0, 0, 255].repeat(16 * 16);
        for y in 4..12 { for x in 4..12 { let o = (y * 16 + x) * 4; bgra[o..o + 3].copy_from_slice(&[128, 128, 128]); } }
        let b = Backdrop { w: 16, h: 16, bgra, origin: (100, 0), step: 4.0, darkest: 0x010203, lightest: 0xFEDCBA, generation: 1 };
        let middle = (100 + 20, 20, 100 + 40, 40);
        assert_eq!(extremes_within(&b, middle), Extremes { darkest: 0x808080, lightest: 0x808080 });
        // Over the margin and the middle both show.
        assert_eq!(extremes_within(&b, (100, 0, 100 + 64, 64)), Extremes { darkest: 0x000000, lightest: 0x808080 });
        // Off the backdrop: the whole capture's extremes.
        assert_eq!(extremes_within(&b, (0, 0, 50, 50)), Extremes { darkest: 0x010203, lightest: 0xFEDCBA });
    }

    #[test]
    fn the_linear_table_matches_the_srgb_curve() {
        for (i, &got) in LINEAR.iter().enumerate() {
            let s = i as f32 / 255.0;
            let want = if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) };
            assert!((got - want).abs() < 1e-6, "{i}: {got} vs {want}");
        }
    }

    #[test]
    fn one_pass_finds_both_extremes() {
        // The slow reference: the luminance of every pixel, scanned twice.
        let lum = |p: &[u8]| {
            let lin = |c: u8| {
                let s = c as f32 / 255.0;
                if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * lin(p[2]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[0])
        };
        let rgb = |p: &[u8]| (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32;
        let px = sample_backdrop(97, 41);
        let pick = |better: fn(f32, f32) -> bool| {
            let mut best: Option<(f32, u32)> = None;
            for p in px.chunks_exact(4) {
                if best.is_none_or(|(l, _)| better(lum(p), l)) {
                    best = Some((lum(p), rgb(p)));
                }
            }
            best.unwrap().1
        };
        let want = Extremes { darkest: pick(|a, b| a < b), lightest: pick(|a, b| a > b) };
        assert_eq!(extremes(&px), want);
        assert_eq!(extremes(&[]), Extremes { darkest: 0, lightest: 0 });
    }

    #[test]
    fn tints_are_made_once_per_key() {
        let small = Extremes { darkest: 0x000000, lightest: 0x404040 };
        let key = TintKey { polarity: Polarity::Frost, small: Some(small), panel: None, smoke: SMOKE_RGB, slider: 20 };
        let mut cache = None;
        let made = Tints::cached(&mut cache, key);
        assert_eq!(made, Tints::new(key));
        assert_eq!(cache, Some(made));
        // The same key hands back what is cached, untouched.
        let marked = Tints { tint: 0.5, ..made };
        cache = Some(marked);
        assert_eq!(Tints::cached(&mut cache, key), marked);
        // Any change of key makes them again.
        for other in [
            TintKey { polarity: Polarity::Smoke, ..key },
            TintKey { small: None, ..key },
            TintKey { panel: Some(small), ..key },
            TintKey { smoke: 0x101010, ..key },
            TintKey { slider: 21, ..key },
        ] {
            cache = Some(marked);
            assert_eq!(Tints::cached(&mut cache, other), Tints::new(other));
        }
        // A frame from cached tints is the frame `frame` makes.
        let acc = crate::theme::Accent::Sage;
        assert_eq!(frame_of(0.4, false, &made, acc), frame(0.4, false, 20, Polarity::Frost, Some(small), None, SMOKE_RGB, acc));
        assert_eq!(frame_of(0.0, false, &made, acc), None);
        assert_eq!(frame_of(1.0, true, &made, acc), None);
    }

    #[test]
    fn build_backdrop_records_the_lightest() {
        let mut px = [60u8, 60, 60, 255].repeat(16 * 16);
        for y in 0..8 { for x in 0..8 { let o = (y * 16 + x) * 4; px[o..o + 3].copy_from_slice(&[240, 240, 240]); } }
        let b = build_backdrop(&px, 16, 16, (0, 0), 8, 1);
        assert!(contrast(b.lightest, 0x000000) > contrast(b.darkest, 0x000000));
        assert_eq!(b.lightest, extremes(&b.bgra).lightest);
    }

    #[test]
    fn the_grade_keeps_colour_without_brightening() {
        let mut grey = vec![128u8, 128, 128, 255];
        grade(&mut grey, SATURATE, BRIGHTEN);
        assert_eq!(&grey[..3], &[128, 128, 128]);
    }

    #[test]
    fn snapshot_grade_depends_on_live() {
        assert_eq!(snapshot_grade(false, 33), (33, SATURATE));
        assert_eq!(snapshot_grade(true, 33), (GLASS_BLUR_DEFAULT, 1.0));
    }

    #[test]
    fn a_lower_saturate_keeps_the_backdrop_less_colourful() {
        let px = [200u8, 120, 60, 255].repeat(16 * 16);
        let spread = |b: &Backdrop| {
            let p = &b.bgra[..3];
            p.iter().max().unwrap() - p.iter().min().unwrap()
        };
        let plain = build_backdrop_graded(&px, 16, 16, (0, 0), 8, 1, 1.0);
        let vivid = build_backdrop_graded(&px, 16, 16, (0, 0), 8, 1, SATURATE);
        assert!(spread(&plain) < spread(&vivid));
    }

    /// Relative luminance of 0xRRGGBB, as `extremes_of` weighs it.
    fn lum(rgb: u32) -> f32 {
        let lin = &*LINEAR;
        let c = |s: u32| lin[((rgb >> s) & 0xFF) as usize];
        0.2126 * c(16) + 0.7152 * c(8) + 0.0722 * c(0)
    }

    /// A `w` x `h` opaque shot from a colour per pixel.
    fn shot_of(w: u32, h: u32, at: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let [r, g, b] = at(x, y);
                px.extend_from_slice(&[b, g, r, 255]);
            }
        }
        px
    }

    /// The measure grab shrinks the shot on the screen DC (`StretchBlt`
    /// HALFTONE); a box average stands in for it here. Its extremes, the whole
    /// capture's and those under an inner rect, stay within 0.02 luminance of
    /// the full-size build.
    fn measure_matches_full(shot: &[u8], w: u32, h: u32, prescaled: u32) {
        let origin = (100, 0);
        let (blur, saturate) = snapshot_grade(true, GLASS_BLUR_DEFAULT);
        let full = build_backdrop_graded(shot, w, h, origin, blur, 1, saturate);
        let (sw, sh, small) = downscale(shot, w, h, prescaled);
        let m = build_measure(&small, sw, sh, origin, prescaled, blur, 2, saturate);
        assert_eq!(m.step, prescaled.max(DOWNSCALE) as f32, "step {prescaled}");
        assert_eq!((m.origin, m.generation), (origin, 2));
        let near = |a: Extremes, b: Extremes, what: &str| {
            for (x, y, end) in [(a.darkest, b.darkest, "darkest"), (a.lightest, b.lightest, "lightest")] {
                let d = (lum(x) - lum(y)).abs();
                assert!(d <= 0.02, "step {prescaled}, {what} {end}: {x:06X} vs {y:06X} ({d:.3})");
            }
        };
        near(
            Extremes { darkest: m.darkest, lightest: m.lightest },
            Extremes { darkest: full.darkest, lightest: full.lightest },
            "whole",
        );
        let inner = (origin.0 + 64, origin.1 + 24, origin.0 + w as i32 - 64, origin.1 + h as i32 - 24);
        near(extremes_within(&m, inner), extremes_within(&full, inner), "inner");
    }

    #[test]
    fn a_measure_backdrop_matches_the_full_build_on_a_gradient() {
        let (w, h) = (320, 120);
        let shot = shot_of(w, h, |x, y| {
            let v = (30 + x * 200 / (w - 1)) as u8;
            [v, v.saturating_add((y / 4) as u8), 255 - v]
        });
        for prescaled in [1, 2, 4] {
            measure_matches_full(&shot, w, h, prescaled);
        }
    }

    #[test]
    fn a_measure_backdrop_matches_the_full_build_half_black_half_white() {
        let (w, h) = (320, 120);
        let shot = shot_of(w, h, |x, _| if x < w / 2 { [0, 0, 0] } else { [255, 255, 255] });
        for prescaled in [1, 2, 4] {
            measure_matches_full(&shot, w, h, prescaled);
        }
    }

    #[test]
    fn a_measure_at_the_full_build_step_is_the_full_build() {
        let (w, h) = (160, 64);
        let shot = shot_of(w, h, |x, y| [(x * 3 % 256) as u8, (y * 5 % 256) as u8, 90]);
        let full = build_backdrop_graded(&shot, w, h, (0, 0), 20, 1, 1.0);
        let (sw, sh, small) = downscale(&shot, w, h, DOWNSCALE);
        let m = build_measure(&small, sw, sh, (0, 0), DOWNSCALE, 20, 1, 1.0);
        assert_eq!((m.w, m.h, m.step), (full.w, full.h, full.step));
        assert!(m.bgra == full.bgra, "the pixels differ");
    }

    #[test]
    fn unmeasured_glass_is_smoke_at_the_cap() {
        let g = unmeasured(0x1C1B1F, Accent::default(), 0.4);
        assert_eq!(g.polarity, Polarity::Smoke);
        assert_eq!((g.tint, g.panel_tint), (TINT_CAP, TINT_CAP));
        assert_eq!((g.small_worst, g.panel_worst), (0x1C1B1F, 0x1C1B1F));
        assert_eq!((g.smoke, g.share, g.accent), (0x1C1B1F, 0.4, Accent::default()));
    }

    #[test]
    fn only_live_glass_with_nothing_measured_is_unmeasured() {
        let e = Extremes { darkest: 0, lightest: 0xFFFFFF };
        assert!(is_unmeasured(true, None));
        assert!(!is_unmeasured(true, Some(e)));
        assert!(!is_unmeasured(false, None));
        assert!(!is_unmeasured(false, Some(e)));
    }
}
