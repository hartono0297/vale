//! What the corgi's stories share: the sheet's eased segment, walking
//! between keyed stops, the lane on the island the figure runs in, and
//! casting the figure (the slot hand-over, the island's motion, the
//! wind-down).
//! Ported from `docs/design/maskot-corgi.html` (`seg`, `ease2`, `path`,
//! the stage's stops). Window dip; the sheet's ms are seconds here.

use std::f32::consts::{PI, TAU};

use windows_numerics::Matrix3x2;

use super::{Draw, HEAD_PIVOT, Layer, MascotShot, Part, Shot, Slot, group_matrix, kept};
use crate::config::Style;
use crate::ui::geometry::{IdleLayout, ShapeRect, corner_radius};
use crate::ui::mascot::CorgiInk;
use crate::ui::play::art::corgi::{FLOOR_Y, Figure, HEAD_DX, figure_items, head_point, mouth_point};
use crate::ui::robot::{Expr, GRID};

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

/// One moment of the corgi figure. `show` 0 to 1: below 1 the figure is
/// still its slot head (its head fading in over the identical slot head,
/// the body not grown), at 1 it has taken the slot over. `x` is the
/// figure's origin x (window dip, before the island's motion), `lift`
/// raises (negative) or lowers it (dip), `fig` its pose, facing, growth
/// and face.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Cast {
    pub show: f32,
    pub x: f32,
    pub lift: f32,
    pub fig: Figure,
}

/// Where the cast figure is, window dip: its head's pivot, its mouth (a
/// carried digit's centre) and its turn with the island (degrees,
/// clockwise).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Cue {
    pub head: (f32, f32),
    pub mouth: (f32, f32),
    pub turn: f32,
}

/// `p` through `m`.
fn apply(m: &Matrix3x2, p: (f32, f32)) -> (f32, f32) {
    (p.0 * m.M11 + p.1 * m.M21 + m.M31, p.0 * m.M12 + p.1 * m.M22 + m.M32)
}

/// Casts the figure `c` into `out` (its slot, its halo and its parts, all
/// in `Layer::Dark`) on `lane`, riding the island's rigid motion `m`, at
/// beat alpha `a`; the one rule both figure stories keep.
///
/// The wind-down: the figure fades by `kept(a, 0.15, 0.73)` while the slot
/// head comes back in its place by the same amount (one corgi), the face
/// eases to rest by `kept(a, 0.4, 1.0)`, and a figure still in its slot
/// slides home by `kept(a, 0.0, 0.7)`. A blink only while it plays.
///
/// In the slot (`show < 1`) the slot head moves with the figure (`dx`) and
/// the figure's head shows over it at `show`; taken over, the slot is
/// empty (or the resting head fading back in) and the figure stands from
/// `lane.top` (its head on the slot head's) down to `lane.floor` as it
/// grows, its body fading in by `2 grow`.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn cast(out: &mut Shot, lane: &Lane, m: &Matrix3x2, a: f32, c: &Cast, ink: CorgiInk) -> Cue {
    let u = lane.unit;
    let fig_k = kept(a, 0.15, 0.73);
    let ease = kept(a, 0.4, 1.0);
    let move_k = kept(a, 0.0, 0.7);
    let shown = c.show * fig_k;
    out.halo = 1.0 - shown;
    let face = c.fig.face;
    let g = c.fig.head;
    let h = MascotShot {
        glance: (g.glance.0.abs() * face * ease, g.glance.1 * ease),
        ear_flap: g.ear_flap * ease,
        rot_deg: g.rot_deg * ease,
        expr: if ease > 0.5 { g.expr } else { Expr::Idle },
        blink: g.blink && a >= 1.0,
        ..g
    };
    if c.show < 1.0 {
        debug_assert!(c.fig.grow <= 0.0, "the body grows only once the figure has the slot");
        let hp = (32.0 + HEAD_DX * face, HEAD_PIVOT.1);
        let dx = (c.x + hp.0 * u - lane.rest.0) * move_k;
        out.slot = Slot::Story(MascotShot { dx, dy: 0.0, alpha: 1.0, ..h });
        if shown > 0.0 {
            out.parts.push(Part {
                layer: Layer::Dark,
                draw: Draw::Group {
                    at: (lane.rest.0 + dx - hp.0 * u, lane.rest.1 - HEAD_PIVOT.1 * u),
                    rot_deg: 0.0,
                    scale: (u, u),
                    pivot: (0.0, 0.0),
                    items: vec![Draw::Head { at: hp, shot: MascotShot { dx: 0.0, dy: 0.0, alpha: 1.0, ..h } }],
                },
                alpha: shown,
            });
        }
        let head = (lane.rest.0 + dx, lane.rest.1);
        let mouth = (head.0 + (22.0 - HEAD_DX) * face * u, head.1 + 14.0 * u);
        return Cue { head, mouth, turn: 0.0 };
    }
    out.slot = if 1.0 - fig_k <= 0.0 {
        Slot::Empty
    } else {
        Slot::Story(MascotShot { alpha: 1.0 - fig_k, ..MascotShot::REST })
    };
    let grow = c.fig.grow.clamp(0.0, 1.0);
    let origin = (c.x, lane.top + (lane.floor - lane.top) * grow + c.lift);
    let world = apply(m, origin);
    let turn = m.M12.atan2(m.M11).to_degrees();
    let fig = Figure { head: h, ..c.fig };
    let (body, head) = figure_items(&fig, ink);
    let group = |item: Draw| Draw::Group { at: world, rot_deg: turn, scale: (u, u), pivot: (0.0, 0.0), items: vec![item] };
    if c.fig.grow > 0.0 {
        out.parts.push(Part { layer: Layer::Dark, draw: group(body), alpha: shown * (2.0 * c.fig.grow).clamp(0.0, 1.0) });
    }
    out.parts.push(Part { layer: Layer::Dark, draw: group(head), alpha: shown });
    let place = group_matrix(world, turn, (u, u), (0.0, 0.0));
    Cue { head: apply(&place, head_point(&fig)), mouth: apply(&place, mouth_point(&fig)), turn }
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

    use crate::theme::CorgiColor;
    use crate::ui::mascot::corgi_ink;
    use crate::ui::play::art::corgi::{BodyPose, Figure};
    use crate::ui::play::stories::{Draw, Layer, MascotShot, Shot, Slot, figure_heads};
    use crate::ui::robot::Expr;
    use windows_numerics::Matrix3x2;

    /// The lane of the Notch 190 x 34 with the clock, spread whole
    /// (`u` 0.40625, left 242, right 299), and its island.
    fn lane_190() -> (Lane, ShapeRect) {
        let (s, r) = room(Style::Notch, 190.0, 34.0, true);
        (lane(Style::Notch, s, r).unwrap(), s)
    }

    fn standing(grow: f32) -> Figure {
        Figure { face: 1.0, grow, pose: BodyPose::STAND, head_dy: 0.0, head: MascotShot::REST }
    }

    /// Each figure head of `shot`: its pivot in window dip and its part's alpha.
    fn head_at(shot: &Shot) -> Vec<((f32, f32), f32)> {
        figure_heads(shot)
    }

    #[test]
    fn in_its_slot_the_figure_is_the_slot_head() {
        let (l, s) = lane_190();
        let mut out = Shot::rest(Style::Notch, s);
        let cue = cast(&mut out, &l, &Matrix3x2::identity(), 1.0, &Cast { show: 0.5, x: l.left, lift: 0.0, fig: standing(0.0) }, corgi_ink(CorgiColor::Jeruk));
        let Slot::Story(m) = out.slot else { panic!("{:?}", out.slot) };
        close(m.dx, 16.625);
        assert_eq!((m.dy, m.alpha), (0.0, 1.0));
        assert_eq!(out.parts.len(), 1);
        assert_eq!((out.parts[0].layer, out.parts[0].alpha, out.halo), (Layer::Dark, 0.5, 0.5));
        let heads = head_at(&out);
        close(heads[0].0.0, 256.625);
        close(heads[0].0.1, 20.25);
        assert_eq!(cue.head, heads[0].0);
    }

    #[test]
    fn taken_over_the_slot_is_empty_and_the_body_stands_on_the_lip() {
        let (l, s) = lane_190();
        let mut out = Shot::rest(Style::Notch, s);
        let cue = cast(&mut out, &l, &Matrix3x2::identity(), 1.0, &Cast { show: 1.0, x: l.left, lift: 0.0, fig: standing(1.0) }, corgi_ink(CorgiColor::Jeruk));
        assert_eq!((out.slot, out.halo), (Slot::Empty, 0.0));
        assert_eq!(out.parts.iter().map(|p| p.alpha).collect::<Vec<_>>(), [1.0, 1.0]);
        close(cue.head.0, 256.625);
        close(cue.head.1, 20.1875);
        close(cue.mouth.0, 263.9375);
        close(cue.mouth.1, 25.875);
        let b = out.parts[0].draw.bounds();
        close(b.y + b.h, 34.0);
        // Half grown, the body is half faded in.
        let mut half = Shot::rest(Style::Notch, s);
        cast(&mut half, &l, &Matrix3x2::identity(), 1.0, &Cast { show: 1.0, x: l.left, lift: 0.0, fig: standing(0.25) }, corgi_ink(CorgiColor::Jeruk));
        assert_eq!(half.parts[0].alpha, 0.5);
    }

    #[test]
    fn the_figure_rides_the_islands_swing() {
        let (l, s) = lane_190();
        let mut out = Shot::rest(Style::Notch, s);
        out.deform.swing_deg = 2.0;
        let m = crate::ui::play::shape::rigid(Style::Notch, s, &out.deform);
        let cue = cast(&mut out, &l, &m, 1.0, &Cast { show: 1.0, x: l.left, lift: 0.0, fig: standing(1.0) }, corgi_ink(CorgiColor::Jeruk));
        close(cue.turn, 2.0);
        let (x, y) = (256.625, 20.1875);
        close(cue.head.0, x * m.M11 + y * m.M21 + m.M31);
        close(cue.head.1, x * m.M12 + y * m.M22 + m.M32);
        assert!(out.parts.iter().all(|p| matches!(p.draw, Draw::Group { rot_deg, .. } if (rot_deg - 2.0).abs() < 1e-4)));
    }

    #[test]
    fn a_wind_down_hands_the_figure_back_through_the_slot_as_one_corgi() {
        let (l, s) = lane_190();
        for alpha in [1.0, 0.9, 0.6, 0.3, 0.1] {
            for show in [0.5, 1.0] {
                let mut out = Shot::rest(Style::Notch, s);
                let grow = if show < 1.0 { 0.0 } else { 1.0 };
                let face = MascotShot { expr: Expr::Happy, ear_flap: 20.0, glance: (2.5, 0.0), ..MascotShot::REST };
                cast(&mut out, &l, &Matrix3x2::identity(), alpha, &Cast { show, x: l.left, lift: 0.0, fig: Figure { head: face, ..standing(grow) } }, corgi_ink(CorgiColor::Jeruk));
                let slot = match out.slot {
                    Slot::Story(m) => m.alpha,
                    Slot::Empty => 0.0,
                    Slot::App => 1.0,
                };
                let fig = head_at(&out).iter().map(|h| h.1).fold(0.0, f32::max);
                if show >= 1.0 {
                    assert!((slot + fig - 1.0).abs() < 1e-4, "alpha {alpha}: {slot} + {fig}");
                    if let Slot::Story(m) = out.slot {
                        assert_eq!(MascotShot { alpha: 1.0, ..m }, MascotShot::REST)
                    }
                } else {
                    assert_eq!(slot, 1.0);
                }
            }
        }
    }
}
