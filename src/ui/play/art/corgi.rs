//! The corgi's side-view body for its stories, ported from
//! `docs/design/maskot-corgi.html` (`rig`, `headFollow`, `body`). Pure: a
//! pose and a coat in, `Draw`s out, on the head's 64-unit grid, facing
//! right (the rear at negative x), the feet on `FLOOR_Y`. The head itself
//! is the app's painter (`Draw::Head`), so its face, coat and accessory
//! come along; nothing here draws or reads it.
//!
//! The sheet's `moving` is `gait` here (0 standing, 1 trotting), so a walk
//! eases the legs in and out instead of snapping them; at 0 or 1 every
//! value is the sheet's. Its times are ms, `BodyPose::t` is seconds.

use std::f32::consts::PI;

use crate::ui::cat_style::CatLook;
use crate::ui::geometry::Rect;
use crate::ui::mascot::{CorgiInk, corgi_ink, mix};
use crate::ui::mascot3d::scene::Piece;
use crate::ui::play::stories::{Draw, MascotShot, circle_segs, union};
use crate::ui::robot::Seg;

/// The island floor on the grid: the feet rest on it.
pub const FLOOR_Y: f32 = 74.0;

/// The figure's head sits this many grid units right of its origin, times
/// its facing.
pub const HEAD_DX: f32 = 4.0;

/// Under the chin: the body grows from here when the figure appears.
pub const GROW_PIVOT: (f32, f32) = (34.0, 60.0);

/// How the body stands or moves. `phase` is the gait's (radians, two
/// bounces a stride), `gait` how far it trots (0 still, 1 trotting),
/// `speed` 0 (walk) to 1 (run); `sploot`, `bow` and `sit` 0 to 1;
/// `wiggle` -1 to 1 turns the rump; `wag` sets the tail going fast; `t`
/// (seconds) runs the breathing and the tail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyPose {
    pub phase: f32,
    pub gait: f32,
    pub speed: f32,
    pub sploot: f32,
    pub bow: f32,
    pub sit: f32,
    pub wiggle: f32,
    pub wag: bool,
    pub t: f32,
}

impl BodyPose {
    /// Standing still at walking speed, breathing from `t` 0.
    pub const STAND: BodyPose = BodyPose {
        phase: 0.0,
        gait: 0.0,
        speed: 0.6,
        sploot: 0.0,
        bow: 0.0,
        sit: 0.0,
        wiggle: 0.0,
        wag: false,
        t: 0.0,
    };
}

/// The body's frame for a pose: its bounce (`bob`, grid units, up
/// negative), how far the chest and the rump drop, the sploot's front and
/// rear shares (`f_p`, `r_p`) and the torso's tilt (degrees, clockwise).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    pub bob: f32,
    pub front_drop: f32,
    pub rear_drop: f32,
    pub f_p: f32,
    pub r_p: f32,
    pub tilt_deg: f32,
}

/// The sheet's `rig`: two bounces a stride while trotting, a slow breath
/// while still (blended by `gait`); the sploot drops the chest first, then
/// the rump; the bow drops the chest and lifts the rump; the sit drops the
/// rump.
pub fn rig(p: &BodyPose) -> Rig {
    let f_p = (p.sploot / 0.6).clamp(0.0, 1.0);
    let r_p = ((p.sploot - 0.35) / 0.65).clamp(0.0, 1.0);
    let bob = p.gait * -(0.6 + 1.1 * p.speed) * p.phase.sin().abs()
        + (1.0 - p.gait) * 0.35 * (p.t / 0.7).sin();
    let front_drop = 7.0 * f_p + 7.0 * p.bow;
    let rear_drop = 6.0 * r_p + 6.0 * p.sit - 3.0 * p.bow;
    let tilt_deg = (front_drop - rear_drop).atan2(62.0).to_degrees();
    Rig { bob, front_drop, rear_drop, f_p, r_p, tilt_deg }
}

/// Where the head goes with the body: `dy` (grid units, down the chest, a
/// small late counter-bob while trotting, half the breath standing) and an
/// ear swing `flap` (degrees, outward) while trotting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    pub dy: f32,
    pub flap: f32,
}

/// The sheet's `headFollow`, blended by `gait`.
pub fn head_follow(p: &BodyPose) -> Follow {
    let r = rig(p);
    let dy = 0.85 * r.front_drop
        + p.gait * (0.55 * r.bob + 0.6 * (2.0 * p.phase - 0.8).sin())
        + (1.0 - p.gait) * 0.5 * r.bob;
    let flap = p.gait * (4.0 + 6.0 * p.speed) * (2.0 * p.phase + 0.4).sin();
    Follow { dy, flap }
}

/// The torso: a soft bean, the chest tucked under the chin (x <= 45) so
/// nothing sticks out past the head.
pub fn torso() -> Vec<Seg> {
    vec![
        Seg::Move(38.0, 41.0),
        Seg::Cubic(22.0, 37.0, -6.0, 37.0, -20.0, 40.0),
        Seg::Cubic(-30.0, 42.0, -34.0, 50.0, -32.0, 58.0),
        Seg::Cubic(-30.0, 65.0, -22.0, 67.0, -14.0, 67.0),
        Seg::Cubic(0.0, 68.0, 18.0, 68.0, 30.0, 67.0),
        Seg::Cubic(39.0, 66.0, 45.0, 61.0, 45.0, 53.0),
        Seg::Cubic(45.0, 47.0, 42.0, 43.0, 38.0, 41.0),
        Seg::Close,
    ]
}

/// `circle_segs` turning the other way round (its y mirrored about the
/// centre), the way the torso turns.
fn ccw_circle(c: (f32, f32), r: f32) -> Vec<Seg> {
    let m = |y: f32| 2.0 * c.1 - y;
    circle_segs(c, r)
        .into_iter()
        .map(|s| match s {
            Seg::Move(x, y) => Seg::Move(x, m(y)),
            Seg::Line(x, y) => Seg::Line(x, m(y)),
            Seg::Quad(a, b, x, y) => Seg::Quad(a, m(b), x, m(y)),
            Seg::Cubic(a, b, c2, d, x, y) => Seg::Cubic(a, m(b), c2, m(d), x, m(y)),
            Seg::Close => Seg::Close,
        })
        .collect()
}

/// What the whites and the Merle patches are cut to: the torso and the
/// round rump, both turning the same way so the nonzero fill covers their
/// overlap.
pub fn body_clip() -> Vec<Seg> {
    let mut clip = torso();
    clip.extend(ccw_circle((-24.0, 52.0), 14.0));
    clip
}

/// One leg from its hip `(x0, y0)`: thigh angle `a` (degrees from straight
/// down, positive toward the rear), knee bend `b` (the shin folds back);
/// 7.5 + 7.5 units: its hip, knee and foot.
fn leg_joints(x0: f32, y0: f32, a: f32, b: f32) -> [(f32, f32); 3] {
    let (ra, rb) = (a.to_radians(), (a + b).to_radians());
    let knee = (x0 - 7.5 * ra.sin(), y0 + 7.5 * ra.cos());
    let foot = (knee.0 - 7.5 * rb.sin(), knee.1 + 7.5 * rb.cos());
    [(x0, y0), knee, foot]
}

/// A flat leg: round ends, the sock on the last half of the shin.
fn leg([hip, knee, foot]: [(f32, f32); 3], col: u32, sock: u32) -> [Draw; 2] {
    let mid = (knee.0 + (foot.0 - knee.0) * 0.5, knee.1 + (foot.1 - knee.1) * 0.5);
    [
        Draw::Stroke {
            path: vec![Seg::Move(hip.0, hip.1), Seg::Line(knee.0, knee.1), Seg::Line(mid.0, mid.1)],
            rgb: col,
            width: 8.0,
        },
        Draw::Stroke { path: vec![Seg::Move(mid.0, mid.1), Seg::Line(foot.0, foot.1)], rgb: sock, width: 8.0 },
    ]
}

/// The trot (diagonal pairs): a leg's thigh swing and knee bend at `off`
/// into the stride; a leg swinging forward bends its knee.
fn gait_of(p: &BodyPose, off: f32) -> (f32, f32) {
    let (a, b) = (16.0 + 18.0 * p.speed, 30.0 + 30.0 * p.speed);
    let q = p.phase + off;
    (p.gait * a * q.sin(), p.gait * b * (-q.cos()).max(0.0))
}

/// Where a pose puts the body, on the grid, for the flat one and the 3D one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joints {
    /// Hip, knee and foot of the far rear, far front, near rear and near
    /// front leg.
    pub legs: [[(f32, f32); 3]; 4],
    /// The torso's drop (down positive) and its tilt about (8, 56), degrees.
    pub lift: f32,
    pub tilt_deg: f32,
    /// How much taller a breath makes it, about y 62.
    pub breath: f32,
    /// The tail stub's turn about (-35, 46), degrees.
    pub wag_deg: f32,
}

pub fn joints(p: &BodyPose) -> Joints {
    let r = rig(p);
    let (nf, ff, nr, fr) = (gait_of(p, 0.0), gait_of(p, PI), gait_of(p, PI), gait_of(p, 0.0));
    let front_a = |a: f32| a - 80.0 * r.f_p - 42.0 * p.bow;
    let rear_a = |a: f32| a + 88.0 * r.r_p - 58.0 * p.sit;
    let rear_b = |b: f32| b * (1.0 - r.r_p) + 118.0 * p.sit;
    // Hips 55 down: with 7.5 + 7.5 legs and round ends the feet rest on
    // `FLOOR_Y`, about 10 units of leg under the belly.
    let y_f = 55.0 + r.bob + r.front_drop;
    let y_r = 55.0 + r.bob + r.rear_drop;
    let fast = 22.0 * (p.t / 0.085).sin();
    Joints {
        legs: [
            leg_joints(-15.0, y_r, rear_a(fr.0), rear_b(fr.1)),
            leg_joints(33.0, y_f, front_a(ff.0), ff.1 * (1.0 - r.f_p)),
            leg_joints(-23.0, y_r, rear_a(nr.0), rear_b(nr.1)),
            leg_joints(25.0, y_f, front_a(nf.0), nf.1 * (1.0 - r.f_p)),
        ],
        lift: r.bob + (r.front_drop + r.rear_drop) / 2.0 - 3.0,
        tilt_deg: r.tilt_deg,
        breath: (1.0 - p.gait) * 0.012 * (p.t / 0.65).sin(),
        wag_deg: if p.wag { fast } else { 6.0 * (p.t / 0.4).sin() * (1.0 - p.gait) + fast * p.gait },
    }
}

/// The sheet's `body`: nine items, bottom first: the far rear leg (upper,
/// sock), the far front leg (upper, sock), shaded; the torso `Group` (the
/// rump with its wagging tail stub, the bean, the Merle patches and the
/// whites cut to the body, tilted by the poses and breathing); the near
/// rear leg and the near front leg (upper, sock).
pub fn body(p: &BodyPose, ink: CorgiInk) -> Vec<Draw> {
    let j = joints(p);
    let far = mix(ink.head, 0x000000, 0.2);
    let far_sock = mix(ink.white, 0x000000, 0.12);

    let rump = Draw::Group {
        at: (-14.0, 60.0),
        rot_deg: 7.0 * p.wiggle,
        scale: (1.0, 1.0),
        pivot: (-14.0, 60.0),
        items: vec![
            Draw::Group {
                at: (-35.0, 46.0),
                rot_deg: j.wag_deg,
                scale: (1.0, 1.0),
                pivot: (-35.0, 46.0),
                items: vec![Draw::Ellipse { c: (-39.0, 43.5), r: (5.6, 4.6), rgb: ink.head }],
            },
            Draw::Ellipse { c: (-24.0, 52.0), r: (14.0, 14.0), rgb: ink.head },
        ],
    };
    let mut inner = vec![rump, Draw::Fill { path: torso(), rgb: ink.head }];
    if let Some(patch) = ink.patch {
        inner.push(Draw::Clipped {
            clip: body_clip(),
            items: vec![
                Draw::Ellipse { c: (-10.0, 44.0), r: (9.0, 5.0), rgb: patch },
                Draw::Ellipse { c: (-28.0, 53.0), r: (5.0, 4.0), rgb: patch },
                Draw::Ellipse { c: (13.0, 43.0), r: (5.0, 3.0), rgb: patch },
            ],
        });
    }
    // White trousers, belly and chest.
    inner.push(Draw::Clipped {
        clip: body_clip(),
        items: vec![
            Draw::Ellipse { c: (-29.0, 61.0), r: (8.5, 6.5), rgb: ink.white },
            Draw::Ellipse { c: (8.0, 67.0), r: (24.0, 4.0), rgb: ink.white },
            Draw::Ellipse { c: (38.0, 58.0), r: (10.0, 9.0), rgb: ink.white },
        ],
    });
    let torso_group = Draw::Group {
        at: (8.0, 56.0 + j.lift),
        rot_deg: j.tilt_deg,
        scale: (1.0, 1.0),
        pivot: (8.0, 56.0),
        items: vec![Draw::Group {
            at: (8.0, 62.0),
            rot_deg: 0.0,
            scale: (1.0, 1.0 + j.breath),
            pivot: (8.0, 62.0),
            items: inner,
        }],
    };

    let [far_rear, far_rear_sock] = leg(j.legs[0], far, far_sock);
    let [far_front, far_front_sock] = leg(j.legs[1], far, far_sock);
    let [near_rear, near_rear_sock] = leg(j.legs[2], ink.head, ink.white);
    let [near_front, near_front_sock] = leg(j.legs[3], ink.head, ink.white);
    vec![
        far_rear,
        far_rear_sock,
        far_front,
        far_front_sock,
        torso_group,
        near_rear,
        near_rear_sock,
        near_front,
        near_front_sock,
    ]
}

/// A corgi in a story: its body turned to `face` (1 right, -1 left, through
/// 0 as it turns) under a head that always faces you, grown `grow` (0 to 1)
/// out from under the chin, posed by `pose`; the head lifted `head_dy` grid
/// units more (a pant, a carried digit) and wearing `head` (its face, look
/// and ear flap). Origin on the grid, feet on `FLOOR_Y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    pub face: f32,
    pub grow: f32,
    pub pose: BodyPose,
    pub head_dy: f32,
    pub head: MascotShot,
}

/// How big the body is as it grows from under the chin: from 0.35 at
/// `grow` 0, eased out with a small overshoot (up to about 1.03) to 1.
/// Below 0 it stays at 0.35.
pub fn grow_scale(grow: f32) -> f32 {
    if grow >= 1.0 {
        return 1.0;
    }
    let g = grow.max(0.0) - 1.0;
    0.35 + 0.65 * (1.0 + 2.2 * g.powi(3) + 1.2 * g.powi(2))
}

/// The head's pivot (`HEAD_PIVOT` of its own grid) on the figure's grid:
/// `HEAD_DX` toward its facing, following the body.
pub fn head_point(f: &Figure) -> (f32, f32) {
    (32.0 + HEAD_DX * f.face, 40.0 + head_follow(&f.pose).dy + f.head_dy)
}

/// Where a carried clock digit lies in the mouth (its centre, right of the
/// nose toward the facing), on the figure's grid.
pub fn mouth_point(f: &Figure) -> (f32, f32) {
    (32.0 + 22.0 * f.face, 54.0 + head_follow(&f.pose).dy + f.head_dy)
}

/// The figure's body and its head, each on the figure's grid. The body
/// mirrors about the head (grid x 32) by `face` and grows about
/// `GROW_PIVOT`; the head never turns or mirrors, only its look follows the
/// facing, and its ears take the trot's swing on top of `head.ear_flap`.
/// The body's own fade as it grows (`(2 grow).clamp(0, 1)`) is the
/// caller's part alpha. In a 3D look the body turns behind the head in
/// place of the mirroring.
pub fn figure_items(f: &Figure, look: CatLook) -> (Draw, Draw) {
    let gs = grow_scale(f.grow);
    let flat = body(&f.pose, corgi_ink(look.corgi));
    let body = if look.style.is_3d() {
        let chin = (32.0 + (GROW_PIVOT.0 - 32.0) * f.face, GROW_PIVOT.1);
        let ink = boxed(&flat);
        // Mirrored about the head, and its depth as it turns.
        let (a, b) = (32.0 + (ink.x - 32.0) * f.face, 32.0 + (ink.x + ink.w - 32.0) * f.face);
        let deep = DEEP * (1.0 - f.face * f.face).max(0.0).sqrt();
        let bounds = Rect { x: a.min(b) - deep, w: (b - a).abs() + 2.0 * deep, ..ink };
        let items = vec![Draw::Solid { piece: Piece::CorgiBody { pose: f.pose, face: f.face }, bounds }];
        Draw::Group { at: chin, rot_deg: 0.0, scale: (gs, gs), pivot: chin, items }
    } else {
        Draw::Group {
            at: (32.0, 0.0),
            rot_deg: 0.0,
            scale: (f.face, 1.0),
            pivot: (32.0, 0.0),
            items: vec![Draw::Group { at: GROW_PIVOT, rot_deg: 0.0, scale: (gs, gs), pivot: GROW_PIVOT, items: flat }],
        }
    };
    let follow = head_follow(&f.pose);
    let head = Draw::Head {
        at: head_point(f),
        shot: MascotShot {
            ear_flap: f.head.ear_flap + follow.flap,
            glance: (f.head.glance.0.abs() * f.face, f.head.glance.1),
            ..f.head
        },
    };
    (body, head)
}

/// Half the 3D body's thickness, grid units.
const DEEP: f32 = 14.0;

/// The box round all of `items`.
fn boxed(items: &[Draw]) -> Rect {
    items.iter().map(Draw::bounds).reduce(union).expect("a drawing")
}

/// The rump stuck in a hole (Pantat di lubang): `wig` (-1 to 1) wags the
/// tail stub, `paddle` (radians) runs the hind legs in turns, `kick` (0 to
/// 1) stretches them. The whole rump's turn (`8 wig` degrees) is the
/// story's group.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RumpPose {
    pub wig: f32,
    pub paddle: f32,
    pub kick: f32,
}

/// A rectangle with corners rounded by `r`.
fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Seg> {
    vec![
        Seg::Move(x + r, y),
        Seg::Line(x + w - r, y),
        Seg::Quad(x + w, y, x + w, y + r),
        Seg::Line(x + w, y + h - r),
        Seg::Quad(x + w, y + h, x + w - r, y + h),
        Seg::Line(x + r, y + h),
        Seg::Quad(x, y + h, x, y + h - r),
        Seg::Line(x, y + r),
        Seg::Quad(x, y, x + r, y),
        Seg::Close,
    ]
}

/// The sheet's `lubang` `front`, before its `translate`, `scale` and
/// `rotate`: on its own grid, the origin at the rump's top centre, the legs
/// down. In order: the left and the right hind leg (each a `Group` turning
/// about its hip (x, 22): the leg a round-capped stroke, its sock an
/// ellipse), the back, the two haunches, the Merle patches (Merle only),
/// the whites, the tail stub's `Group` last. In a 3D look all of it is one
/// piece.
pub fn rump(p: &RumpPose, look: CatLook) -> Vec<Draw> {
    let flat = flat_rump(p, corgi_ink(look.corgi));
    if look.style.is_3d() {
        return vec![Draw::Solid { piece: Piece::CorgiRump { pose: *p }, bounds: boxed(&flat) }];
    }
    flat
}

fn flat_rump(p: &RumpPose, ink: CorgiInk) -> Vec<Draw> {
    let leg = |x: f32, angle: f32| Draw::Group {
        at: (x, 22.0),
        rot_deg: angle,
        scale: (1.0, 1.0),
        pivot: (x, 22.0),
        items: vec![
            Draw::Stroke { path: vec![Seg::Move(x, 24.0), Seg::Line(x, 36.0 + 5.0 * p.kick)], rgb: ink.head, width: 8.0 },
            Draw::Ellipse { c: (x, 36.5 + 5.0 * p.kick), r: (4.0, 3.5), rgb: ink.white },
        ],
    };
    let mut out = vec![
        leg(-17.0, 14.0 + 20.0 * p.paddle.sin()),
        leg(17.0, -14.0 + 20.0 * (p.paddle + PI).sin()),
        Draw::Fill { path: round_rect(-15.0, -4.0, 30.0, 20.0, 6.0), rgb: ink.head },
        Draw::Ellipse { c: (-10.0, 20.0), r: (13.5, 13.5), rgb: ink.head },
        Draw::Ellipse { c: (10.0, 20.0), r: (13.5, 13.5), rgb: ink.head },
    ];
    if let Some(patch) = ink.patch {
        out.push(Draw::Ellipse { c: (9.0, 16.0), r: (7.0, 5.0), rgb: patch });
        out.push(Draw::Ellipse { c: (-8.0, 5.0), r: (4.0, 3.0), rgb: patch });
    }
    out.push(Draw::Ellipse { c: (-9.0, 27.0), r: (8.0, 6.5), rgb: ink.white });
    out.push(Draw::Ellipse { c: (9.0, 27.0), r: (8.0, 6.5), rgb: ink.white });
    out.push(Draw::Group {
        at: (0.0, 30.0),
        rot_deg: 30.0 * p.wig,
        scale: (1.0, 1.0),
        pivot: (0.0, 30.0),
        items: vec![Draw::Ellipse { c: (0.0, 33.5 + 1.5 * p.wig.abs()), r: (4.6, 3.8), rgb: ink.head }],
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::CorgiColor;
    use crate::ui::mascot::{corgi_ink, mix};

    fn wearing(corgi: CorgiColor) -> CatLook {
        CatLook { corgi, ..CatLook::default() }
    }

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-4, "{a} != {b}")
    }

    /// The last point of a stroke: a sock's foot.
    fn end(d: &Draw) -> (f32, f32) {
        let Draw::Stroke { path, .. } = d else { panic!("{d:?}") };
        match path.last() {
            Some(Seg::Line(x, y)) => (*x, *y),
            other => panic!("{other:?}"),
        }
    }

    fn near(p: (f32, f32), q: (f32, f32)) {
        assert!((p.0 - q.0).abs() < 1e-3 && (p.1 - q.1).abs() < 1e-3, "{p:?} != {q:?}")
    }

    /// Every fill colour, groups and clips opened.
    fn fills(d: &Draw, out: &mut Vec<u32>) {
        match d {
            Draw::Fill { rgb, .. } | Draw::Ellipse { rgb, .. } => out.push(*rgb),
            Draw::Group { items, .. } | Draw::Clipped { items, .. } => items.iter().for_each(|i| fills(i, out)),
            _ => {}
        }
    }

    /// Twice the signed area of each figure of `path` by its end points.
    fn areas(path: &[Seg]) -> Vec<f32> {
        let mut out = Vec::new();
        let mut pts: Vec<(f32, f32)> = Vec::new();
        let close_figure = |pts: &mut Vec<(f32, f32)>, out: &mut Vec<f32>| {
            if pts.len() > 2 {
                let n = pts.len();
                out.push((0..n).map(|i| {
                    let (a, b) = (pts[i], pts[(i + 1) % n]);
                    a.0 * b.1 - b.0 * a.1
                }).sum());
            }
            pts.clear();
        };
        for seg in path {
            match *seg {
                Seg::Move(x, y) => {
                    close_figure(&mut pts, &mut out);
                    pts.push((x, y));
                }
                Seg::Line(x, y) | Seg::Quad(_, _, x, y) | Seg::Cubic(_, _, _, _, x, y) => pts.push((x, y)),
                Seg::Close => {}
            }
        }
        close_figure(&mut pts, &mut out);
        out
    }

    #[test]
    fn standing_the_feet_rest_on_the_floor() {
        let b = body(&BodyPose::STAND, corgi_ink(CorgiColor::Jeruk));
        assert_eq!(b.len(), 9);
        assert!(matches!(b[4], Draw::Group { .. }));
        for i in [1, 3, 6, 8] {
            let r = b[i].bounds();
            assert!((r.y + r.h - FLOOR_Y).abs() < 1e-3, "leg {i}: {r:?}");
        }
    }

    #[test]
    fn the_trot_moves_the_legs_in_diagonal_pairs() {
        let p = BodyPose { phase: std::f32::consts::FRAC_PI_2, gait: 1.0, speed: 0.6, ..BodyPose::STAND };
        let b = body(&p, corgi_ink(CorgiColor::Jeruk));
        // Near front with far rear (back), near rear with far front (forward).
        near(end(&b[8]), (18.236_84, 67.128_79));
        near(end(&b[1]), (-21.763_16, 67.128_79));
        near(end(&b[6]), (-16.236_84, 67.128_79));
        near(end(&b[3]), (39.763_16, 67.128_79));
    }

    #[test]
    fn a_leg_swinging_forward_bends_its_knee() {
        let p = BodyPose { phase: std::f32::consts::PI, gait: 1.0, speed: 0.6, ..BodyPose::STAND };
        let b = body(&p, corgi_ink(CorgiColor::Jeruk));
        let Draw::Stroke { path, .. } = &b[7] else { panic!() };
        assert!(matches!(path[1], Seg::Line(x, y) if (x - 25.0).abs() < 1e-3 && (y - 62.5).abs() < 1e-3), "{path:?}");
        near(end(&b[8]), (19.426_41, 67.518_48));
        near(end(&b[3]), (33.0, 70.0));
    }

    #[test]
    fn the_far_legs_are_shaded_and_every_leg_has_a_white_sock() {
        let ink = corgi_ink(CorgiColor::Karamel);
        let b = body(&BodyPose::STAND, ink);
        let rgb = |d: &Draw| match d {
            Draw::Stroke { rgb, width, .. } => {
                assert_eq!(*width, 8.0);
                *rgb
            }
            _ => panic!("{d:?}"),
        };
        assert_eq!([rgb(&b[0]), rgb(&b[2])], [mix(ink.head, 0, 0.2); 2]);
        assert_eq!([rgb(&b[1]), rgb(&b[3])], [mix(ink.white, 0, 0.12); 2]);
        assert_eq!([rgb(&b[5]), rgb(&b[7])], [ink.head; 2]);
        assert_eq!([rgb(&b[6]), rgb(&b[8])], [ink.white; 2]);
    }

    #[test]
    fn the_body_wears_every_coat() {
        for c in CorgiColor::ALL.iter().copied() {
            let ink = corgi_ink(c);
            let mut rgb = Vec::new();
            body(&BodyPose::STAND, ink).iter().for_each(|d| fills(d, &mut rgb));
            assert!(rgb.contains(&ink.head) && rgb.contains(&ink.white), "{c:?}: {rgb:x?}");
            assert_eq!(ink.patch.is_some_and(|p| rgb.contains(&p)), ink.patch.is_some(), "{c:?}");
        }
    }

    #[test]
    fn the_whites_and_the_patches_are_cut_to_the_body() {
        // Both figures of the clip turn the same way, so nonzero fills their overlap.
        let a = areas(&body_clip());
        assert_eq!(a.len(), 2);
        assert!(a[0] * a[1] > 0.0, "{a:?}");
        // Every clipped group in the torso is cut by exactly that clip.
        let b = body(&BodyPose::STAND, corgi_ink(CorgiColor::Merle));
        let mut clips = 0;
        fn walk(d: &Draw, n: &mut usize) {
            match d {
                Draw::Clipped { clip, .. } => {
                    assert_eq!(*clip, body_clip());
                    *n += 1
                }
                Draw::Group { items, .. } => items.iter().for_each(|i| walk(i, n)),
                _ => {}
            }
        }
        walk(&b[4], &mut clips);
        assert_eq!(clips, 2, "the Merle patches and the whites");
    }

    #[test]
    fn nothing_pokes_out_under_the_chin() {
        let p = crate::ui::play::stories::path_box(&torso(), 0.0);
        assert!(p.x + p.w <= 45.0 + 1e-4, "{p:?}");
        for pose in [BodyPose::STAND, BodyPose { sploot: 1.0, ..BodyPose::STAND }] {
            let r = body(&pose, corgi_ink(CorgiColor::Jeruk))[4].bounds();
            assert!(r.x + r.w <= 46.0, "{pose:?}: {r:?}");
        }
    }

    #[test]
    fn standing_still_it_breathes_and_the_head_follows_half() {
        let p = BodyPose { t: 0.7 * std::f32::consts::FRAC_PI_2, ..BodyPose::STAND };
        let r = rig(&p);
        close(r.bob, 0.35);
        close(r.front_drop, 0.0);
        close(r.rear_drop, 0.0);
        let h = head_follow(&p);
        close(h.dy, 0.175);
        close(h.flap, 0.0);
    }

    #[test]
    fn trotting_it_bounces_twice_a_stride_and_the_ears_swing_late() {
        let p = BodyPose { phase: std::f32::consts::FRAC_PI_2, gait: 1.0, speed: 1.0, ..BodyPose::STAND };
        close(rig(&p).bob, -1.7);
        let h = head_follow(&p);
        close(h.dy, -0.504_586);
        close(h.flap, -3.894_183);
        // Half in, half the bounce and half the breath (0 at t 0).
        close(rig(&BodyPose { gait: 0.5, ..p }).bob, -0.85);
    }

    #[test]
    fn the_poses_drop_the_chest_and_the_rump() {
        let drops = |p: BodyPose| {
            let r = rig(&p);
            (r.front_drop, r.rear_drop)
        };
        // Sploot: the chest first, then the rump.
        let (f, r) = drops(BodyPose { sploot: 0.3, ..BodyPose::STAND });
        close(f, 3.5);
        close(r, 0.0);
        let (f, r) = drops(BodyPose { sploot: 1.0, ..BodyPose::STAND });
        close(f, 7.0);
        close(r, 6.0);
        // Play bow: front down, rump up. Sit: rump down.
        let (f, r) = drops(BodyPose { bow: 1.0, ..BodyPose::STAND });
        close(f, 7.0);
        close(r, -3.0);
        let (f, r) = drops(BodyPose { sit: 1.0, ..BodyPose::STAND });
        close(f, 0.0);
        close(r, 6.0);
        close(rig(&BodyPose { sploot: 1.0, ..BodyPose::STAND }).tilt_deg, 0.924_045);
        close(rig(&BodyPose { bow: 1.0, ..BodyPose::STAND }).tilt_deg, 9.162_347);
        // The head goes down with the chest.
        close(head_follow(&BodyPose { sploot: 1.0, ..BodyPose::STAND }).dy, 5.95);
    }

    fn fig(face: f32, grow: f32, pose: BodyPose) -> Figure {
        Figure { face, grow, pose, head_dy: 0.0, head: MascotShot { glance: (2.5, 0.0), ear_flap: 5.0, ..MascotShot::REST } }
    }

    #[test]
    fn the_body_grows_from_under_the_chin_with_a_small_overshoot() {
        assert!((grow_scale(0.0) - 0.35).abs() < 1e-5);
        assert_eq!(grow_scale(1.0), 1.0);
        assert!((grow_scale(0.5) - 1.016_25).abs() < 1e-5);
        assert!((0..=1000).all(|i| grow_scale(i as f32 / 1000.0) <= 1.035));
        let (b, _) = figure_items(&fig(1.0, 0.0, BodyPose::STAND), wearing(CorgiColor::Jeruk));
        let Draw::Group { items, .. } = &b else { panic!() };
        assert!(matches!(items[0], Draw::Group { at, pivot, scale, .. } if at == GROW_PIVOT && pivot == GROW_PIVOT && (scale.0 - 0.35).abs() < 1e-5 && scale.0 == scale.1));
    }

    #[test]
    fn the_body_turns_under_a_front_facing_head() {
        for (face, x) in [(1.0, 36.0), (0.0, 32.0), (-1.0, 28.0), (-0.5, 30.0)] {
            let (b, h) = figure_items(&fig(face, 1.0, BodyPose::STAND), wearing(CorgiColor::Jeruk));
            assert!(matches!(b, Draw::Group { at, pivot, scale, rot_deg, .. } if at == (32.0, 0.0) && pivot == (32.0, 0.0) && scale == (face, 1.0) && rot_deg == 0.0), "{face}");
            let Draw::Head { at, shot } = h else { panic!() };
            assert!((at.0 - x).abs() < 1e-5 && (at.1 - 40.0).abs() < 1e-5, "{face}: {at:?}");
            // Never turned: the head stays the app's front-facing one; its look turns with the body.
            assert_eq!(shot.rot_deg, 0.0);
            assert!((shot.glance.0 - 2.5 * face).abs() < 1e-5, "{face}: {:?}", shot.glance);
        }
    }

    #[test]
    fn the_head_follows_the_trot_and_its_ears_swing() {
        let p = BodyPose { phase: std::f32::consts::FRAC_PI_2, gait: 1.0, speed: 1.0, ..BodyPose::STAND };
        let f = fig(1.0, 1.0, p);
        let (_, h) = figure_items(&f, wearing(CorgiColor::Jeruk));
        let Draw::Head { at, shot } = h else { panic!() };
        assert!((at.1 - (40.0 - 0.504_586)).abs() < 1e-4, "{at:?}");
        assert!((shot.ear_flap - (5.0 - 3.894_183)).abs() < 1e-4, "{}", shot.ear_flap);
        assert_eq!(head_point(&f), at);
    }

    #[test]
    fn the_mouth_is_right_of_the_nose_where_it_carries_a_digit() {
        assert_eq!(mouth_point(&fig(1.0, 1.0, BodyPose::STAND)), (54.0, 54.0));
        assert_eq!(mouth_point(&fig(-1.0, 1.0, BodyPose::STAND)), (10.0, 54.0));
        let lifted = Figure { head_dy: -2.0, ..fig(1.0, 1.0, BodyPose::STAND) };
        assert_eq!(mouth_point(&lifted), (54.0, 52.0));
    }

    fn leg_of(d: &Draw) -> (f32, &Vec<Draw>) {
        let Draw::Group { rot_deg, items, .. } = d else { panic!("{d:?}") };
        (*rot_deg, items)
    }

    #[test]
    fn the_hind_legs_paddle_in_turns() {
        let ink = wearing(CorgiColor::Jeruk);
        let r = rump(&RumpPose { paddle: std::f32::consts::FRAC_PI_2, ..RumpPose::default() }, ink);
        assert!((leg_of(&r[0]).0 - 34.0).abs() < 1e-4 && (leg_of(&r[1]).0 + 34.0).abs() < 1e-4);
        let r = rump(&RumpPose::default(), ink);
        assert!((leg_of(&r[0]).0 - 14.0).abs() < 1e-4 && (leg_of(&r[1]).0 + 14.0).abs() < 1e-4);
        // Each leg turns about its hip, (x, 22).
        assert!(matches!(r[0], Draw::Group { at, pivot, .. } if at == (-17.0, 22.0) && pivot == (-17.0, 22.0)));
        assert!(matches!(r[1], Draw::Group { at, pivot, .. } if at == (17.0, 22.0) && pivot == (17.0, 22.0)));
    }

    #[test]
    fn a_kick_stretches_the_legs_by_five() {
        let ink = wearing(CorgiColor::Jeruk);
        let bottom = |k: f32| {
            let r = rump(&RumpPose { kick: k, ..RumpPose::default() }, ink);
            let (_, items) = leg_of(&r[0]);
            let b = items[0].bounds();
            b.y + b.h
        };
        assert!((bottom(1.0) - bottom(0.0) - 5.0).abs() < 1e-4);
        assert!((bottom(0.0) - 40.0).abs() < 1e-4, "a leg is the sheet's 20-unit rect from y 20");
    }

    #[test]
    fn the_tail_stub_wags_with_the_wiggle() {
        let ink = wearing(CorgiColor::Jeruk);
        for (wig, rot, cy) in [(0.0, 0.0, 33.5), (1.0, 30.0, 35.0), (-0.5, -15.0, 34.25)] {
            let r = rump(&RumpPose { wig, ..RumpPose::default() }, ink);
            let Draw::Group { rot_deg, pivot, items, .. } = r.last().unwrap() else { panic!() };
            assert!((rot_deg - rot).abs() < 1e-4 && *pivot == (0.0, 30.0), "{wig}");
            assert!(matches!(items[0], Draw::Ellipse { c, .. } if (c.1 - cy).abs() < 1e-4), "{wig}");
        }
    }

    #[test]
    fn the_rump_wears_every_coat() {
        for c in CorgiColor::ALL.iter().copied() {
            let ink = corgi_ink(c);
            let mut rgb = Vec::new();
            rump(&RumpPose::default(), wearing(c)).iter().for_each(|d| fills(d, &mut rgb));
            assert!(rgb.contains(&ink.head) && rgb.contains(&ink.white), "{c:?}");
            assert_eq!(ink.patch.is_some_and(|p| rgb.contains(&p)), ink.patch.is_some(), "{c:?}");
        }
    }
}
