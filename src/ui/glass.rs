//! Kaca, the glass notch fill: the value ranges the config reads, the
//! backdrop blur pipeline and the small-state tint.

use super::mascot::mix;
use crate::theme::Palette;
use super::notch_colour::{contrast, CREAM, INK};

pub const GLASS_TINT_MIN: u8 = 15;
pub const GLASS_TINT_MAX: u8 = 80;
pub const GLASS_TINT_DEFAULT: u8 = 20;
pub const GLASS_BLUR_MIN: u8 = 8;
pub const GLASS_BLUR_MAX: u8 = 48;
pub const GLASS_BLUR_DEFAULT: u8 = 36;

pub const DOWNSCALE: u32 = 4;
pub const SATURATE: f32 = 2.0;
pub const BRIGHTEN: f32 = 1.12;
pub const SMALL_FLOOR: f32 = 0.25;
pub const SMALL_CAP: f32 = 0.55;
pub const SMALL_STEP: f32 = 0.05;
pub const SMALL_TARGET: f32 = 4.8;
pub const PLATE_RGB: u32 = 0xFFFBF5;
pub const PLATE_ALPHA: f32 = 0.72;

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

/// 0xRRGGBB of the pixel with the lowest relative luminance.
pub fn darkest(bgra: &[u8]) -> u32 {
    let lin = |c: u8| {
        let s = c as f32 / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    let mut best = (f32::MAX, 0u32);
    for p in bgra.chunks_exact(4) {
        let l = 0.2126 * lin(p[2]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[0]);
        if l < best.0 {
            best = (l, (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32);
        }
    }
    best.1
}

/// Tint alpha for small glass states: the slider, or more when the darkest
/// backdrop pixel needs it for INK to reach `SMALL_TARGET`.
pub fn small_tint(darkest: u32, glass_tint: u8) -> f32 {
    let mut a = SMALL_FLOOR;
    let adaptive = loop {
        if contrast(INK, mix(darkest, CREAM, a)) >= SMALL_TARGET {
            break a;
        }
        if a + SMALL_STEP > SMALL_CAP + 1e-4 {
            break SMALL_CAP;
        }
        a += SMALL_STEP;
    };
    (glass_tint as f32 / 100.0).max(adaptive)
}

/// The darkest plate the panel can sit on: black behind, the minimum tint,
/// then the cream plate.
pub fn worst_plate() -> u32 {
    mix(mix(0x000000, CREAM, GLASS_TINT_MIN as f32 / 100.0), PLATE_RGB, PLATE_ALPHA)
}

/// The panel palette for a small glass state over `behind` (the tinted
/// backdrop): colours that fail against it fall back to INK.
pub fn small_palette(panel: Palette, behind: u32) -> Palette {
    let text = |c: u32| if contrast(c, behind) >= 4.5 { c } else { INK };
    let mark = |c: u32| if contrast(c, behind) >= 3.0 { c } else { INK };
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
    let (bw, bh, mut bgra) = downscale(shot, w, h, DOWNSCALE);
    box_blur3(&mut bgra, bw, bh, blur_radius(glass_blur));
    grade(&mut bgra, SATURATE, BRIGHTEN);
    let darkest = darkest(&bgra);
    Backdrop { w: bw, h: bh, bgra, origin, step: DOWNSCALE as f32, darkest, generation }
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
        assert_eq!((blur_radius(8), blur_radius(36), blur_radius(48)), (2, 9, 12));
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
        grade(&mut grey, 2.0, 1.12);
        assert_eq!(&grey[..3], &[112, 112, 112]);
        let mut red = vec![40u8, 40, 200, 255];
        grade(&mut red, 2.0, 1.0);
        assert!(red[2] > 200 && red[0] < 40);
    }
    #[test] fn small_tint_follows_the_backdrop() {
        assert!((small_tint(0x000000, 15) - 0.55).abs() < 1e-6, "black needs the cap");
        assert!((small_tint(0xFFFFFF, 15) - 0.25).abs() < 1e-6, "white needs only the floor");
        assert!((small_tint(0xFFFFFF, 60) - 0.60).abs() < 1e-6, "the slider wins when higher");
        let a = small_tint(0x163848, 20);
        assert!(contrast(INK, mix(0x163848, CREAM, a)) >= 4.8 || (a - 0.55).abs() < 1e-6);
    }
    #[test] fn backdrop_records_its_darkest_pixel() {
        let mut px = [200u8, 200, 200, 255].repeat(16 * 16);
        for y in 0..8 { for x in 0..8 { let o = (y * 16 + x) * 4; px[o..o + 3].copy_from_slice(&[0, 0, 0]); } }
        let b = build_backdrop(&px, 16, 16, (100, 0), 8, 7);
        assert_eq!((b.w, b.h, b.origin, b.generation), (4, 4, (100, 0), 7));
        assert!(contrast(b.darkest, 0x000000) < contrast(0xC8C8C8, 0x000000));
    }
    #[test] fn small_palette_falls_back_to_ink_over_black_and_keeps_colour_over_light() {
        let panel = crate::theme::glass_palette(crate::theme::Accent::Terracotta);
        let dark = mix(0x000000, CREAM, 0.55);
        let p = small_palette(panel, dark);
        assert_eq!((p.text, p.secondary, p.accent), (INK, INK, INK));
        let light = mix(0xFFFFFF, CREAM, 0.25);
        let p = small_palette(panel, light);
        assert_eq!((p.secondary, p.accent), (panel.secondary, panel.accent));
    }
}
