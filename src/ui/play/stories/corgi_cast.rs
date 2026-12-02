//! What the corgi's stories share: the sheet's eased segment, walking
//! between keyed stops, and the lane on the island the figure runs in.
//! Ported from `docs/design/maskot-corgi.html` (`seg`, `ease2`, `path`,
//! the stage's stops). Window dip; the sheet's ms are seconds here.

use std::f32::consts::{PI, TAU};

use super::HEAD_PIVOT;
use crate::config::Style;
use crate::ui::geometry::{IdleLayout, ShapeRect, corner_radius};
use crate::ui::play::art::corgi::FLOOR_Y;
use crate::ui::robot::GRID;

/// The sheet's `ease2`: quadratic in-out.
#[cfg_attr(not(test), allow(dead_code))]
fn ease2(p: f32) -> f32 {
    if p < 0.5 { 2.0 * p * p } else { 1.0 - (-2.0 * p + 2.0).powi(2) / 2.0 }
}

/// The sheet's `seg`: 0 before `a`, 1 after `b`, eased in and out between.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn seg(t: f32, a: f32, b: f32) -> f32 {
    ease2(((t - a) / (b - a)).clamp(0.0, 1.0))
}

/// Where a corgi figure runs on the island (window dip). `unit` is the
/// slot's dip per grid unit; `left` and `right` the figure origin's x at
/// its two ends (the rump and the tail clear the island's left corner, the
/// head stops short of the clock or, without it, the right corner);
/// `rest` the slot head's pivot; `top` the figure origin's y with its head
/// exactly on the slot head's; `floor` its y with the feet on the lip.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Lane {
    pub unit: f32,
    pub left: f32,
    pub right: f32,
    pub rest: (f32, f32),
    pub top: f32,
    pub floor: f32,
}

/// The lane on island `s` with the slot and the clock where `room` puts
/// them; `None` without a slot.
///
/// `left` is 11 dip in from the left corner's radius (the sheet's 82 on a
/// 55..245 notch). With the clock `right` is 50 dip left of its box:
/// turned to face left there the body mirrors about the head (grid x 32)
/// and the tail reaches 44.9 dip right of the origin, 5 dip short of the
/// clock box (the sheet's 146 grazes it); facing right the head's front is
/// 25 dip short of it. Without the clock `right` mirrors the left stop's
/// clearance of the island's right corner.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn lane(style: Style, s: ShapeRect, room: IdleLayout) -> Option<Lane> {
    let slot = room.robot?;
    let r = corner_radius(style, s);
    let unit = slot.w / GRID;
    let right = match room.clock {
        Some(c) => c.x - 50.0,
        None => s.x + s.w - r - 37.0,
    };
    Some(Lane {
        unit,
        left: s.x + r + 11.0,
        right,
        rest: (slot.x + HEAD_PIVOT.0 * unit, slot.y + HEAD_PIVOT.1 * unit),
        top: slot.y,
        floor: s.y + s.h - FLOOR_Y * unit,
    })
}

/// Where a walk is: the origin's `x`, the facing (1 right, -1 left,
/// through 0 while it turns), how far it trots (`gait`, 0 to 1) and the
/// gait's phase (radians).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Walk {
    pub x: f32,
    pub face: f32,
    pub gait: f32,
    pub phase: f32,
}

/// The sheet's `path`: along keyed `stops` (time, x, facing), eased in and
/// out between two stops at different x; two stops at the same x with
/// different facings turn it in place over the first 240 ms between them.
/// The phase follows the distance walked so far (`stride` per stride), so
/// the legs never jump; the trot eases in and out over the first and last
/// sixth of a moving stretch and is 0 on holds, before the first stop and
/// after the last.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn walk(t: f32, stops: &[(f32, f32, f32)], stride: f32) -> Walk {
    let (mut x, mut face) = (stops[0].1, stops[0].2);
    let mut dist = 0.0;
    for w in stops.windows(2) {
        let ((ta, xa, fa), (tb, xb, fb)) = (w[0], w[1]);
        if t >= ta && t < tb {
            let p = (t - ta) / (tb - ta);
            let x = xa + (xb - xa) * ease2(p);
            dist += (x - xa).abs();
            let moving = xa != xb;
            let face = if !moving && fa != fb { fa * (PI * ((t - ta) / (tb - ta).min(0.24)).clamp(0.0, 1.0)).cos() } else { fa };
            let gait = if moving { (6.0 * p.min(1.0 - p)).min(1.0) } else { 0.0 };
            return Walk { x, face, gait, phase: dist / stride * TAU };
        }
        if t >= tb {
            (x, face) = (xb, fb);
            dist += (xb - xa).abs();
        }
    }
    Walk { x, face, gait: 0.0, phase: dist / stride * TAU }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-3, "{a} != {b}")
    }

    #[test]
    fn seg_is_the_sheets_eased_segment() {
        close(seg(0.5, 0.0, 1.0), 0.5);
        close(seg(0.25, 0.0, 1.0), 0.125);
        assert_eq!((seg(-1.0, 0.0, 1.0), seg(3.0, 0.0, 1.0)), (0.0, 1.0));
    }

    #[test]
    fn a_walk_eases_between_stops_and_turns_in_place() {
        let stops = [(0.0, 10.0, 1.0), (1.0, 30.0, 1.0), (1.24, 30.0, -1.0), (2.0, 10.0, -1.0)];
        let w = |t| walk(t, &stops, 7.0);
        let a = w(-1.0);
        assert_eq!((a.x, a.face, a.gait, a.phase), (10.0, 1.0, 0.0, 0.0));
        let b = w(0.5);
        close(b.x, 20.0);
        close(b.gait, 1.0);
        close(b.phase, 10.0 / 7.0 * std::f32::consts::TAU);
        close(w(0.05).gait, 0.3);
        let c = w(1.0);
        close(c.x, 30.0);
        close(c.face, 1.0);
        close(c.gait, 0.0);
        close(w(1.12).face, 0.0);
        close(w(1.24).face, -1.0);
        let d = w(3.0);
        close(d.x, 10.0);
        close(d.face, -1.0);
        close(d.gait, 0.0);
        close(d.phase, 40.0 / 7.0 * std::f32::consts::TAU);
        // The legs never jump: the phase runs on across a stop.
        assert!((w(1.0 - 1e-4).phase - w(1.0).phase).abs() < 0.01);
    }

    fn room(style: Style, w: f32, h: f32, clock: bool) -> (ShapeRect, IdleLayout) {
        let s = crate::ui::play::testing::shape(style, w, h);
        (s, crate::ui::play::state::spread_offsets(crate::ui::geometry::idle_layout_lead(s, true, clock, 0.0), s, 1.0))
    }

    #[test]
    fn the_lane_runs_from_the_left_corner_to_short_of_the_clock() {
        let (s, r) = room(Style::Notch, 190.0, 34.0, true);
        let l = lane(Style::Notch, s, r).unwrap();
        close(l.unit, 0.406_25);
        close(l.left, 242.0);
        close(l.right, 299.0);
        close(l.rest.0, 240.0);
        close(l.rest.1, 20.25);
        close(l.top, 4.0);
        close(l.floor, 3.9375);
        let (s, r) = room(Style::Notch, 190.0, 34.0, false);
        close(lane(Style::Notch, s, r).unwrap().right, 352.0);
        let (s, r) = room(Style::Pill, 160.0, 28.0, true);
        let l = lane(Style::Pill, s, r).unwrap();
        close(l.left, 255.0);
        close(l.right, 288.0);
        close(l.rest.0, 251.0);
        close(l.rest.1, 25.25);
        close(l.top, 9.0);
        close(l.floor, 5.9375);
        // Room to run at every size.
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in crate::ui::play::stories::CONTRACT_SIZES {
                for clock in [true, false] {
                    let (s, r) = room(style, w, h, clock);
                    let l = lane(style, s, r).unwrap();
                    assert!(l.right - l.left >= 29.0, "{style:?} {w}x{h} clock={clock}: {} {}", l.left, l.right);
                }
            }
        }
    }
}
