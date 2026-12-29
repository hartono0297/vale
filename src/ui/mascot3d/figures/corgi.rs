//! The corgi in its stories: its body from the side and its rump from
//! behind, built on the flat ones' own joints (`play::art::corgi`).
//!
//! Its marks need no shader of their own. `common.hlsl` paints and lights a
//! mesh as a head by where it is in the head's space, so each is moved there
//! by its `*_OFF`: a Merle patch lies on the rump, and the lamp is inside the
//! body. What is white says so in its tag, the inside of a head's ear.

use super::cat::furred;
use super::{FigureMesh, FigurePart};
use crate::ui::cat_style::CatLook;
use crate::ui::mascot3d::scene::{Figure, Item, M4, PartCb, m4, mat};
use crate::ui::mascot3d::shape::{
    Blade, MeshId, Sculpt, V3, add, blade, dot, ell, mul, norm, polygonize, rcone, scatter, smin, sstep, sub,
};
use crate::ui::play::art::corgi::{BodyPose, RumpPose, joints};
use crate::ui::play::trigger::Story;

pub const READY: &[Story] = &[Story::Zoomies, Story::AmbilAngka, Story::PantatLubang];

/// A length of the flat grid in units.
const fn g(v: f64) -> f64 {
    v / 32.0
}

/// A point of the flat grid in units from (32, 40), the head's middle.
const fn at(x: f64, y: f64, z: f64) -> V3 {
    [g(x - 32.0), g(40.0 - y), z]
}

/// How white `p` is in a spot of the flat body: an ellipse about `c` with
/// radii `r`, both on the grid.
fn white(p: V3, c: (f64, f64), r: (f64, f64)) -> f64 {
    let c = at(c.0, c.1, 0.0);
    sstep(1.08, 0.92, ((p[0] - c[0]) / g(r.0)).hypot((p[1] - c[1]) / g(r.1)))
}

const fn tag(white: f64) -> [f64; 4] {
    [0.0, 0.0, white, 0.0]
}

/// Its sides are flatter than its back and belly.
const FLAT: f64 = 0.88;

/// The lamp is over grid (-12, 61), and as bright to both sides.
const BODY_OFF: V3 = [1.375, 0.576, 0.05];
const TORSO: Sculpt = Sculpt { lo: [-0.78, -0.42, -0.42], hi: [1.88, 0.74, 0.52], d: torso_d, tag: torso_tag };

fn torso_d(p: V3) -> f64 {
    let p = sub(p, BODY_OFF);
    let q = [p[0], p[1], p[2] / FLAT];
    let d = rcone(q, at(-19.0, 53.0, 0.0), at(31.0, 53.4, 0.0), g(14.2), g(13.8));
    // The chest between its front legs.
    smin(d, ell(p, at(33.0, 57.0, 0.0), [g(11.0), g(10.0), g(10.0)]), 0.08) * 0.95
}

fn torso_tag(p: V3) -> [f64; 4] {
    let p = sub(p, BODY_OFF);
    tag(white(p, (8.0, 67.0), (24.0, 4.5)).max(white(p, (38.0, 58.0), (10.0, 9.0))))
}

const HIPS: Sculpt = Sculpt { lo: [-0.88, -0.32, -0.46], hi: [0.16, 0.72, 0.56], d: hips_d, tag: hips_tag };

fn hips_d(p: V3) -> f64 {
    ell(sub(p, BODY_OFF), at(-24.0, 52.0, 0.0), [g(14.0), g(14.0), g(13.2)])
}

/// White trousers.
fn hips_tag(p: V3) -> [f64; 4] {
    tag(white(sub(p, BODY_OFF), (-29.0, 61.0), (9.5, 7.0)))
}

const TAIL: Sculpt = Sculpt { lo: [-1.10, 0.24, -0.20], hi: [-0.58, 0.70, 0.30], d: tail_d, tag: |_| tag(0.0) };

fn tail_d(p: V3) -> f64 {
    ell(sub(p, BODY_OFF), at(-39.0, 43.5, 0.0), [g(5.8), g(4.8), g(4.8)])
}

/// Half a leg, `HALF` long, hangs from its joint at the origin. Beside every
/// mark, where the lamp is weaker.
const HALF: f64 = g(7.5);
const LEG_R: f64 = g(4.0);
const LEG_OFF: V3 = [0.78, 0.1, 0.05];
const LEG: Sculpt = Sculpt { lo: [0.52, -0.34, -0.20], hi: [1.04, 0.34, 0.30], d: leg_d, tag: |_| tag(0.0) };
const FOOT: Sculpt = Sculpt { lo: [0.56, -0.34, -0.18], hi: [1.06, 0.32, 0.28], d: foot_d, tag: foot_tag };

fn leg_d(p: V3) -> f64 {
    rcone(sub(p, LEG_OFF), [0.0; 3], [0.0, -HALF, 0.0], g(5.0), LEG_R)
}

fn foot_d(p: V3) -> f64 {
    let p = sub(p, LEG_OFF);
    let d = rcone(p, [0.0; 3], [0.0, -HALF, 0.0], LEG_R, g(3.7));
    // The toes, a little ahead, no lower than the flat paw.
    smin(d, ell(p, [g(1.6), -HALF - g(1.2), 0.0], [g(4.6), g(2.8), g(4.0)]), 0.03)
}

fn foot_tag(p: V3) -> [f64; 4] {
    tag(sstep(-0.42, -0.58, (p[1] - LEG_OFF[1]) / HALF))
}

/// The rump from behind, from the flat one's own grid: the top of the back
/// at (0, 0).
const SEAT_OFF: V3 = [0.0, 0.64, -0.85];
const SEAT: Sculpt = Sculpt { lo: [-0.84, -0.52, -1.36], hi: [0.84, 0.88, -0.32], d: seat_d, tag: seat_tag };

fn seat_d(p: V3) -> f64 {
    let p = sub(p, SEAT_OFF);
    let m = [p[0].abs(), p[1], p[2]];
    // As wide as the flat back where it comes out of the island.
    let back = rcone([(m[0] - g(6.0)).max(0.0), p[1], p[2]], [0.0, g(-4.0), g(-3.0)], [0.0, g(-14.0), g(-1.0)], g(9.0), g(11.0));
    smin(back, ell(m, [g(10.0), g(-20.0), 0.0], [g(13.5), g(13.5), g(13.0)]), 0.10)
}

fn seat_tag(p: V3) -> [f64; 4] {
    let p = sub(p, SEAT_OFF);
    tag(white([p[0].abs() - 1.0, p[1] + 1.25, 0.0], (9.0, 27.0), (8.0, 6.5)))
}

/// How open the sky is over the shoulders, under the head.
fn neck(p: [f32; 3]) -> f32 {
    0.45 + 0.55 * sstep(g(18.0 - 32.0), g(2.0 - 32.0), f64::from(p[0]) - BODY_OFF[0]) as f32
}

/// A mesh and its short fur: `long` where it is white, combed `along`.
fn grown(part: FigurePart, sculpt: &Sculpt, (count, seed): (usize, u32), (short, long): (f64, f64), along: V3) -> FigureMesh {
    let mut mesh = polygonize(sculpt, 0.032);
    if part == FigurePart::CorgiTorso {
        mesh.verts.iter_mut().for_each(|v| v.ao *= neck(v.pos));
    }
    let fur: Vec<Blade> = scatter(&mesh, count, seed, |_| true)
        .into_iter()
        .map(|q| {
            let dir = norm(add(sub(along, mul(q.n, dot(along, q.n))), [0.0, -1e-3, 0.0]));
            blade(&q, dir, (short + (long - short) * q.tag[2]) * (0.7 + 0.6 * q.r2), 0.0215)
        })
        .collect();
    FigureMesh { part, mesh: Some(mesh), fur }
}

pub fn build() -> Vec<FigureMesh> {
    let back = [-1.0, -0.45, 0.0];
    let down = [-0.1, -1.0, 0.0];
    vec![
        grown(FigurePart::CorgiTorso, &TORSO, (14000, 21), (0.060, 0.085), back),
        grown(FigurePart::CorgiHips, &HIPS, (6000, 22), (0.060, 0.100), back),
        grown(FigurePart::CorgiTail, &TAIL, (1500, 23), (0.075, 0.075), back),
        grown(FigurePart::CorgiLeg, &LEG, (1500, 24), (0.040, 0.040), down),
        grown(FigurePart::CorgiFoot, &FOOT, (1500, 25), (0.030, 0.030), down),
        grown(FigurePart::CorgiSeat, &SEAT, (22000, 26), (0.060, 0.080), down),
    ]
}

/// The share of its fur a part has, in thousandths, as the cat's body.
const SHARE: f32 = 120.0;

/// A turn of the flat grid, `deg` clockwise about `c` (from (32, 40)).
fn about(c: (f32, f32), deg: f32) -> M4 {
    let (x, y) = ((c.0 - 32.0) / 32.0, (40.0 - c.1) / 32.0);
    m4::all(&[m4::t(x, y, 0.0), m4::rz(-deg.to_radians()), m4::t(-x, -y, 0.0)])
}

fn off(v: V3) -> M4 {
    let [x, y, z] = v.map(|c| -c as f32);
    m4::t(x, y, z)
}

/// Half a leg from `a` to `b` on the grid, `z` deep.
fn half(part: FigurePart, a: (f32, f32), b: (f32, f32), z: f32) -> (FigurePart, M4) {
    let turn = (b.0 - a.0).atan2(b.1 - a.1);
    let m = m4::all(&[m4::t((a.0 - 32.0) / 32.0, (40.0 - a.1) / 32.0, z), m4::rz(turn), off(LEG_OFF)]);
    (part, m)
}

/// How far behind the head's middle the body is, and its legs to each side
/// of its own, in units.
const BEHIND: f32 = 0.46;
const APART: f32 = 0.17;

/// Every part of the side body, in units from the head's middle.
fn body_parts(pose: &BodyPose, face: f32) -> Vec<(FigurePart, M4)> {
    let j = joints(pose);
    // Round its own middle, away from the camera: at 0 it is behind the head.
    let turn = m4::mul(&m4::t(0.0, 0.0, -BEHIND), &m4::ry(-face.clamp(-1.0, 1.0).acos()));
    let up = (40.0 - 62.0) / 32.0;
    let breath = m4::all(&[m4::t(0.0, up, 0.0), m4::s(1.0, 1.0 + j.breath, 1.0), m4::t(0.0, -up, 0.0)]);
    let torso = m4::all(&[m4::t(0.0, -j.lift / 32.0, 0.0), about((8.0, 56.0), j.tilt_deg), breath]);
    let hips = m4::mul(&torso, &about((-14.0, 60.0), 7.0 * pose.wiggle));
    let tail = m4::mul(&hips, &about((-35.0, 46.0), j.wag_deg));
    let mut out = vec![
        (FigurePart::CorgiTorso, m4::mul(&torso, &off(BODY_OFF))),
        (FigurePart::CorgiHips, m4::mul(&hips, &off(BODY_OFF))),
        (FigurePart::CorgiTail, m4::mul(&tail, &off(BODY_OFF))),
    ];
    for ([hip, knee, foot], z) in j.legs.into_iter().zip([-APART, -APART, APART, APART]) {
        out.push(half(FigurePart::CorgiLeg, hip, knee, z));
        out.push(half(FigurePart::CorgiFoot, knee, foot, z));
    }
    out.into_iter().map(|(p, m)| (p, m4::mul(&turn, &m))).collect()
}

/// Every part of the rump, in units from the top of its back.
fn rump_parts(pose: &RumpPose) -> Vec<(FigurePart, M4)> {
    // `about` and `half` count from the head's middle.
    let top = m4::t(1.0, -1.25, 0.0);
    let mut out = vec![(FigurePart::CorgiSeat, off(SEAT_OFF))];
    let stub = m4::all(&[
        top,
        about((0.0, 30.0), 30.0 * pose.wig),
        m4::t(-1.0, (40.0 - 33.5 - 1.5 * pose.wig.abs()) / 32.0, 0.36),
        m4::s(0.80, 0.80, 0.80),
        off(add(BODY_OFF, at(-39.0, 43.5, 0.0))),
    ]);
    out.push((FigurePart::CorgiTail, stub));
    for (x, deg, phase) in [(-17.0, 14.0, 0.0), (17.0, -14.0, std::f32::consts::PI)] {
        let hip = m4::mul(&top, &about((x, 22.0), deg + 20.0 * (pose.paddle + phase).sin()));
        let knee = 28.5 + 5.0 * pose.kick;
        for (part, from) in [(FigurePart::CorgiLeg, 24.0), (FigurePart::CorgiFoot, knee)] {
            // The toes point away.
            let side = (x - 32.0) / 32.0;
            let away = m4::all(&[m4::t(side, 0.0, 0.0), m4::ry(std::f32::consts::FRAC_PI_2), m4::t(-side, 0.0, 0.0)]);
            let (part, m) = half(part, (x, from), (x, from + 7.5), 0.0);
            out.push((part, m4::all(&[hip, away, m])));
        }
    }
    out
}

fn draw(fig: &mut Figure, look: CatLook, item: &Item, parts: Vec<(FigurePart, M4)>) {
    // What a head has besides its coat and patches is in the coat's colour
    // here; the inside of an ear is what is white.
    let c = fig.cb.c;
    fig.cb.c = [c[0], c[0], c[2], c[1], c[0], c[5]];
    for (of, m) in parts {
        let part = PartCb::of(mat::HEAD, m4::mul(&item.world, &m), item.alpha);
        furred(fig, look, MeshId::Figure(of), part, of, SHARE);
    }
}

pub fn body(fig: &mut Figure, look: CatLook, item: &Item, pose: &BodyPose, face: f32) {
    draw(fig, look, item, body_parts(pose, face));
}

pub fn rump(fig: &mut Figure, look: CatLook, item: &Item, pose: &RumpPose) {
    draw(fig, look, item, rump_parts(pose));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::mascot3d::scene::m4;
    use crate::ui::play::art::corgi::{FLOOR_Y, rig};
    use std::sync::OnceLock;

    /// The corners of `part`'s mesh placed by `m`, on the flat grid with
    /// their depth in units, the grid's `origin` at the mesh space's.
    fn points(part: FigurePart, m: &M4, origin: (f32, f32)) -> Vec<[f32; 3]> {
        static ALL: OnceLock<Vec<FigureMesh>> = OnceLock::new();
        let all = ALL.get_or_init(build);
        let mesh = all.iter().find(|f| f.part == part).and_then(|f| f.mesh.as_ref()).expect("a mesh");
        let at = |v: [f32; 3]| {
            let p = m4::point(m, v);
            [origin.0 + 32.0 * p[0], origin.1 - 32.0 * p[1], p[2]]
        };
        mesh.verts.iter().map(|v| at(v.pos)).collect()
    }

    /// Each `part` of `pose`: its box on the grid (left, top, right, bottom)
    /// and its nearest and farthest depth.
    fn boxes(parts: &[(FigurePart, M4)], part: FigurePart, origin: (f32, f32)) -> Vec<[f32; 6]> {
        let of = parts.iter().filter(|(p, _)| *p == part);
        of.map(|(p, m)| {
            points(*p, m, origin).iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN, f32::MAX], |b, p| {
                [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1]), b[4].max(p[2]), b[5].min(p[2])]
            })
        })
        .collect()
    }

    const HEAD: (f32, f32) = (32.0, 40.0);

    fn side(pose: BodyPose, face: f32, part: FigurePart) -> Vec<[f32; 6]> {
        boxes(&body_parts(&pose, face), part, HEAD)
    }

    #[test]
    fn paws_touch_the_floor() {
        for t in [0.0, 0.5, 1.1, 2.0] {
            for face in [1.0, -1.0] {
                let feet = side(BodyPose { t, ..BodyPose::STAND }, face, FigurePart::CorgiFoot);
                assert_eq!(feet.len(), 4);
                for (i, b) in feet.iter().enumerate() {
                    assert!((b[3] - FLOOR_Y).abs() < 0.5, "foot {i} at {t} s: {} is not {FLOOR_Y}", b[3]);
                }
            }
        }
    }

    #[test]
    fn the_body_follows_the_rig() {
        // Two points of the barrel, 31 to each side of its middle, on the grid.
        let ends = |pose: &BodyPose| {
            let m = body_parts(pose, 1.0).into_iter().find(|(p, _)| *p == FigurePart::CorgiTorso).expect("a torso").1;
            let y = |x| 40.0 - 32.0 * m4::point(&m, add(at(x, 56.0, 0.0), BODY_OFF).map(|v| v as f32))[1];
            (y(39.0), y(-23.0))
        };
        let still = ends(&BodyPose::STAND);
        for pose in [
            BodyPose { bow: 1.0, ..BodyPose::STAND },
            BodyPose { sit: 1.0, ..BodyPose::STAND },
            BodyPose { sploot: 1.0, ..BodyPose::STAND },
        ] {
            let (r, now) = (rig(&pose), ends(&pose));
            let (chest, rump) = (now.0 - still.0, now.1 - still.1);
            assert!((chest - r.front_drop).abs() < 0.1, "{pose:?}: the chest {chest}, {}", r.front_drop);
            assert!((rump - r.rear_drop).abs() < 0.1, "{pose:?}: the rump {rump}, {}", r.rear_drop);
        }
    }

    #[test]
    fn it_turns_round_behind_its_head() {
        let torso = |face| side(BodyPose::STAND, face, FigurePart::CorgiTorso)[0];
        let (right, left, away) = (torso(1.0), torso(-1.0), torso(0.0));
        // The flat bean, from x -33 to 45 and y 38 to 68, three up.
        for (got, want) in right[..4].iter().zip([-33.0, 35.0, 45.0, 65.0]) {
            assert!((got - want).abs() < 1.5, "{right:?}");
        }
        assert!((left[0] - (64.0 - right[2])).abs() < 0.1 && (left[2] - (64.0 - right[0])).abs() < 0.1, "{left:?}");
        assert!(away[0] > 12.0 && away[2] < 52.0, "no wider than the head: {away:?}");
        for b in [right, left] {
            assert!(b[4] < 0.05, "behind the head's edge: {b:?}");
        }
        assert!(away[5] < -1.5 && away[4] < 0.3, "it goes behind: {away:?}");
    }

    #[test]
    fn the_rump_has_the_flat_ones_size_and_paddles() {
        let of = |pose: RumpPose, part| boxes(&rump_parts(&pose), part, (0.0, 0.0));
        let still = RumpPose::default();
        let b = of(still, FigurePart::CorgiSeat)[0];
        for (got, want) in b[..4].iter().zip([-23.5, -4.0, 23.5, 33.5]) {
            assert!((got - want).abs() < 1.5, "{b:?}");
        }
        let feet = |pose| of(pose, FigurePart::CorgiFoot);
        let (rest, kick) = (feet(still), feet(RumpPose { kick: 1.0, ..still }));
        assert_eq!(rest.len(), 2);
        assert!(kick[0][3] - rest[0][3] > 4.0, "a kick stretches: {rest:?} {kick:?}");
        // They paddle apart and together, as the flat ones do.
        let apart = feet(RumpPose { paddle: std::f32::consts::FRAC_PI_2, ..still });
        assert!(apart[0][0] < rest[0][0] - 2.0 && apart[1][2] > rest[1][2] + 2.0, "{rest:?} {apart:?}");
    }
}
