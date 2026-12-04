//! The closed island's background: solid black (as always) or see-through.
//! Pure alpha math, so the renderer and the app only ask for numbers.
//!
//! Scope: the compact views (idle, music, lyric, timer) and the notices use
//! `fill_alpha`; the open panel uses `panel_fill_alpha`, the same but never
//! under its style's floor (`panel_floor`), so its text still reads on a
//! light wallpaper.

use super::mascot::mix;
use super::notch_colour::contrast;
use crate::config::NotchFill;

/// The lowest alpha a see-through fill is drawn at, 3 / 255 (8-bit alpha 3).
/// A layered window only takes the pointer on pixels with alpha above 0, so a
/// notch set to 0 % must still be hovered and clicked; the same idea as the
/// drag margin's `HALO_ALPHA` in `render.rs`, which is invisible too.
pub const FILL_FLOOR: f32 = 3.0 / 255.0;

/// From this alpha up the fill is dark enough to read on, so no text shadow.
const LEGIBLE_FROM: f32 = 0.85;

/// The surface fill's alpha for the closed island: 1 for Solid, otherwise
/// `opacity_pct` % (clamped to 0..=100) but never below `FILL_FLOOR`.
pub fn fill_alpha(fill: NotchFill, opacity_pct: u8) -> f32 {
    match fill {
        NotchFill::Solid | NotchFill::Glass => 1.0,
        NotchFill::Transparent => (f32::from(opacity_pct.min(100)) / 100.0).max(FILL_FLOOR),
    }
}

/// The least alpha the open panel is drawn at on Tembus under Polos. Its
/// grey and accent text is lifted to read there (`see_through_ink`), so every
/// text that reads on the solid panel reads at this floor over a white
/// wallpaper (`see_through_panel_text_reads_on_white`).
pub const PANEL_FLOOR: f32 = 0.75;
/// `PANEL_FLOOR` under Gradasi (and Jadi muka, whose panel draws the same
/// gradient): its bottom is lighter, so the panel needs more of it.
pub const PANEL_FLOOR_GRADIENT: f32 = 0.80;

/// The bar text on the see-through panel is lifted to, at most; icons use 3.
pub const INK_TEXT: f32 = 4.5;
/// A little over the bar: the panel's 8-bit pixels round the fill by a
/// level, which costs about 0.03.
const INK_HEADROOM: f32 = 0.1;
/// From this alpha a dimmed look may be raised toward full strength; below
/// it a fade keeps its alpha and only its colour moves (as `glass_ink`).
const DIM_LIFT_FROM: f32 = 0.6;

/// The open panel's floor on Tembus: `PANEL_FLOOR`, or
/// `PANEL_FLOOR_GRADIENT` when the panel draws Gradasi's gradient.
pub fn panel_floor(gradient: bool) -> f32 {
    if gradient { PANEL_FLOOR_GRADIENT } else { PANEL_FLOOR }
}

/// The open panel's fill alpha: 1 for Solid and Kaca (its glass is drawn
/// over a solid fill), otherwise `fill_alpha` but never under `panel_floor`.
pub fn panel_fill_alpha(fill: NotchFill, opacity_pct: u8, gradient: bool) -> f32 {
    match fill {
        NotchFill::Solid | NotchFill::Glass => 1.0,
        NotchFill::Transparent => fill_alpha(fill, opacity_pct).max(panel_floor(gradient)),
    }
}

/// What the see-through panel's text reads on over the worst wallpaper,
/// white: the panel's lightest fill colour `base` at its `fill` alpha over it.
pub fn see_through_worst(base: u32, fill: f32) -> u32 {
    mix(0xFFFFFF, base, fill.clamp(0.0, 1.0))
}

/// `rgb` at `alpha`, a text (`bar` 4.5) or icon (`bar` 3) colour on the
/// see-through panel over `worst` (`see_through_worst`, or a fill drawn on
/// it over that), made to read there as well as it reads on the solid
/// panel's `surface`, up to `bar` (with a little headroom): pulled toward
/// `text` only as far as it takes. Only where even `text` falls short is a
/// look of `DIM_LIFT_FROM` or more raised in steps of 0.05; a fade below it
/// keeps its alpha. A colour that already reads, or a dark ink on a fill of
/// its own (as low on the solid panel's surface), is kept.
pub fn see_through_ink(rgb: u32, alpha: f32, text: u32, surface: u32, worst: u32, bar: f32) -> (u32, f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    let reads = |c: u32, a: f32, on: u32| contrast(mix(on, c, a), on);
    let need = reads(rgb, alpha, surface).min(bar) + INK_HEADROOM;
    if reads(rgb, alpha, worst) >= need {
        return (rgb, alpha);
    }
    let lifts = if alpha >= DIM_LIFT_FROM { ((1.0 - alpha) / 0.05).ceil() as usize } else { 0 };
    for step in 0..=lifts {
        let a = (alpha + step as f32 * 0.05).min(1.0);
        let pulled = (1..=100).map(|i| mix(rgb, text, i as f32 / 100.0)).find(|&c| reads(c, a, worst) >= need);
        if let Some(c) = pulled {
            return (c, a);
        }
    }
    (text, if alpha >= DIM_LIFT_FROM { 1.0 } else { alpha })
}

/// The fill's alpha part-way through a morph from `from` to `to`, `t` the
/// eased progress (clamped, so the overshoot never leaves 0..=1).
pub fn morph_fill_alpha(from: f32, to: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    from + (to - from) * t
}

/// The progress to blend with when the island shrinks from a more solid fill
/// into a see-through one (a panel closing into the notch): the panel's
/// content is still on screen for most of the morph, so the fill holds solid
/// and turns see-through over the last 30 %, with the compact content fading
/// in. 0 until 70 % of the way, 1 at the end.
pub fn closing_fill_t(t: f32) -> f32 {
    ((t - 0.7) / 0.3).clamp(0.0, 1.0)
}

/// The fill's alpha at eased progress `t` of a morph from `from` to `to`:
/// growing more solid (opening a panel) follows the morph, becoming more
/// see-through (closing it) waits for the end (`closing_fill_t`).
pub fn morph_fill(from: f32, to: f32, t: f32) -> f32 {
    if to < from {
        morph_fill_alpha(from, to, closing_fill_t(t))
    } else {
        morph_fill_alpha(from, to, t)
    }
}

/// How strong the text shadow is for a fill of `alpha`: 0 from 0.85 up (and
/// for Solid), rising linearly to 1 at 0.
pub fn legibility(alpha: f32) -> f32 {
    ((LEGIBLE_FROM - alpha.clamp(0.0, 1.0)) / LEGIBLE_FROM).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_is_fully_opaque_at_any_opacity() {
        for pct in [0, 30, 100, 255] {
            assert_eq!(fill_alpha(NotchFill::Solid, pct), 1.0);
        }
    }

    #[test]
    fn transparent_follows_the_percentage_above_the_floor() {
        assert_eq!(fill_alpha(NotchFill::Transparent, 100), 1.0);
        assert_eq!(fill_alpha(NotchFill::Transparent, 200), 1.0);
        assert!((fill_alpha(NotchFill::Transparent, 30) - 0.3).abs() < 1e-6);
        assert!((fill_alpha(NotchFill::Transparent, 50) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn zero_percent_is_still_a_pixel_the_window_owns() {
        let a = fill_alpha(NotchFill::Transparent, 0);
        assert!(a > 0.0 && a == FILL_FLOOR);
        // 8-bit alpha 3: what the layered window needs to take the pointer.
        assert_eq!((a * 255.0).round() as u8, 3);
        // And too faint to see.
        assert!(a < 0.02);
    }

    #[test]
    fn the_alpha_never_falls_as_the_opacity_rises() {
        let mut last = 0.0;
        for pct in 0..=100u8 {
            let a = fill_alpha(NotchFill::Transparent, pct);
            assert!(a >= last, "{pct}");
            last = a;
        }
    }

    #[test]
    fn a_morph_runs_from_one_alpha_to_the_other_and_never_past_them() {
        assert_eq!(morph_fill_alpha(0.3, 1.0, 0.0), 0.3);
        assert_eq!(morph_fill_alpha(0.3, 1.0, 1.0), 1.0);
        assert!((morph_fill_alpha(0.0, 1.0, 0.5) - 0.5).abs() < 1e-6);
        // The eased overshoot is clamped.
        assert_eq!(morph_fill_alpha(0.3, 1.0, 1.02), 1.0);
        assert_eq!(morph_fill_alpha(0.3, 1.0, -0.1), 0.3);
        assert_eq!(morph_fill_alpha(1.0, 0.3, 1.02), 0.3);
    }

    #[test]
    fn opening_follows_the_morph_and_closing_waits_for_the_end() {
        let a = 0.3;
        // Opening: more solid as the morph goes.
        assert_eq!(morph_fill(a, 1.0, 0.0), a);
        assert!(morph_fill(a, 1.0, 0.5) > a);
        assert_eq!(morph_fill(a, 1.0, 1.0), 1.0);
        // Closing: solid while the panel's content is still there.
        assert_eq!(morph_fill(1.0, a, 0.0), 1.0);
        assert_eq!(morph_fill(1.0, a, 0.5), 1.0);
        assert_eq!(morph_fill(1.0, a, 0.7), 1.0);
        assert!(morph_fill(1.0, a, 0.85) < 1.0);
        assert!((morph_fill(1.0, a, 1.0) - a).abs() < 1e-6);
        // Never pops: continuous and steady in the last stretch.
        let mut last = 1.0;
        for i in 0..=100 {
            let v = morph_fill(1.0, a, i as f32 / 100.0);
            assert!(v <= last + 1e-6 && last - v < 0.05, "{i}");
            last = v;
        }
        // Same on both ends: nothing moves.
        assert_eq!(morph_fill(1.0, 1.0, 0.4), 1.0);
        assert_eq!(morph_fill(a, a, 0.4), a);
    }

    #[test]
    fn the_shadow_is_off_for_solid_and_full_at_zero() {
        assert_eq!(legibility(fill_alpha(NotchFill::Solid, 30)), 0.0);
        assert_eq!(legibility(1.0), 0.0);
        assert_eq!(legibility(0.85), 0.0);
        assert_eq!(legibility(0.9), 0.0);
        assert_eq!(legibility(0.0), 1.0);
        // Rising as the fill thins.
        let mut last = 0.0;
        for i in (0..=100).rev() {
            let l = legibility(i as f32 / 100.0);
            assert!(l >= last, "{i}");
            last = l;
        }
        assert!(legibility(FILL_FLOOR) > 0.98);
        assert!(legibility(0.3) > 0.5 && legibility(0.3) < 1.0);
    }

    #[test]
    fn panel_keeps_a_floor_on_see_through() {
        for gradient in [false, true] {
            assert_eq!(panel_fill_alpha(NotchFill::Solid, 30, gradient), 1.0);
            assert_eq!(panel_fill_alpha(NotchFill::Glass, 30, gradient), 1.0);
            assert_eq!(panel_fill_alpha(NotchFill::Transparent, 0, gradient), panel_floor(gradient));
            assert!((panel_fill_alpha(NotchFill::Transparent, 90, gradient) - 0.9).abs() < 1e-6);
            assert_eq!(panel_fill_alpha(NotchFill::Transparent, 100, gradient), 1.0);
        }
        assert_eq!(PANEL_FLOOR, 0.75);
        assert!(PANEL_FLOOR_GRADIENT >= 0.80);
        assert_eq!(panel_floor(false), PANEL_FLOOR);
        assert_eq!(panel_floor(true), PANEL_FLOOR_GRADIENT);
    }

    #[test]
    fn a_fade_keeps_its_alpha_and_only_its_colour_moves() {
        use crate::theme::{Accent, Surface, island};
        let p = island(Accent::Terracotta, Surface::Espresso);
        let worst = see_through_worst(p.surface, PANEL_FLOOR);
        for alpha in [0.0, 0.1, 0.4] {
            for rgb in [p.text, p.secondary, p.accent] {
                let (_, a) = see_through_ink(rgb, alpha, p.text, p.surface, worst, INK_TEXT);
                assert_eq!(a, alpha, "{rgb:06X} at {alpha}");
            }
        }
        // A look meant to be seen may still be raised.
        assert!(see_through_ink(p.text, 0.6, p.text, p.surface, worst, INK_TEXT).1 > 0.6);
    }

    #[test]
    fn icons_lift_to_their_own_bar() {
        use crate::theme::{Accent, Surface, island};
        let p = island(Accent::Terracotta, Surface::Espresso);
        let worst = see_through_worst(p.surface, PANEL_FLOOR);
        let (text, _) = see_through_ink(p.secondary, 1.0, p.text, p.surface, worst, INK_TEXT);
        let (icon, _) = see_through_ink(p.secondary, 1.0, p.text, p.surface, worst, 3.0);
        // An icon needs less than text, so it moves less (or not at all).
        assert!(contrast(icon, worst) >= 3.0);
        assert!(contrast(icon, worst) <= contrast(text, worst));
    }

    #[test]
    fn grey_and_accent_text_lift_only_as_far_as_they_must() {
        use crate::theme::{Accent, Surface, island};
        let p = island(Accent::Terracotta, Surface::Espresso);
        let worst = see_through_worst(p.surface, PANEL_FLOOR);
        let reads = |c: u32| contrast(c, worst);
        let ink = |rgb: u32, alpha: f32, on: u32| see_through_ink(rgb, alpha, p.text, p.surface, on, INK_TEXT);
        // The text colour already reads at the floor: kept.
        assert!(reads(p.text) >= 4.5);
        assert_eq!(ink(p.text, 1.0, worst), (p.text, 1.0));
        for rgb in [p.secondary, p.accent, p.sage] {
            let (ink, a) = ink(rgb, 1.0, worst);
            assert_eq!(a, 1.0);
            assert!(reads(rgb) < 4.5, "{rgb:06X} needs lifting");
            assert!(reads(ink) >= 4.5, "{rgb:06X} -> {ink:06X}: {:.2}", reads(ink));
            assert_ne!(ink, p.text, "{rgb:06X}: lifted part way, not to the text colour");
            // One step less would not read: no further than it must.
            let t = (0..=100).find(|&i| mix(rgb, p.text, i as f32 / 100.0) == ink).unwrap();
            assert!(reads(mix(rgb, p.text, (t - 1) as f32 / 100.0)) < 4.5 + INK_HEADROOM, "{rgb:06X}");
        }
        // On the solid panel nothing moves.
        assert_eq!(see_through_worst(p.surface, 1.0), p.surface);
        assert_eq!(ink(p.secondary, 1.0, p.surface), (p.secondary, 1.0));
        // A dark ink on its own fill (an accent button's label) is kept.
        assert_eq!(ink(p.on_accent, 1.0, p.accent), (p.on_accent, 1.0));
        // A look dimmed on purpose reads only as well as on the solid panel.
        let on = |bg: u32, c: u32, a: f32| contrast(mix(bg, c, a), bg);
        let (dim, a) = ink(p.secondary, 0.6, worst);
        assert!(on(worst, dim, a) >= on(p.surface, p.secondary, 0.6).min(4.5));
        // A dimmed text colour that reads on the solid panel is raised just
        // enough to read see-through.
        let (c, a) = ink(p.text, 0.6, worst);
        assert!(on(p.surface, p.text, 0.6) >= 4.5);
        assert_eq!(c, p.text);
        assert!(a > 0.6 && on(worst, c, a) >= 4.5 && on(worst, c, a - 0.05) < 4.6, "{a}");
    }

    #[test]
    fn panel_closing_into_see_through_notch_waits() {
        // The panel's floor holds while its content is still there and
        // reaches the notch's 30 % at the end, never popping.
        assert_eq!(morph_fill(PANEL_FLOOR, 0.3, 0.5), PANEL_FLOOR);
        assert!((morph_fill(PANEL_FLOOR, 0.3, 1.0) - 0.3).abs() < 1e-6);
        // Opening from the notch follows the morph up to the floor.
        assert!(morph_fill(0.3, PANEL_FLOOR, 0.5) > 0.3);
        assert_eq!(morph_fill(0.3, PANEL_FLOOR, 1.0), PANEL_FLOOR);
    }
}
