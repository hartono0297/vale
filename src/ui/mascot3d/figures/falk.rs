//! The falk in its stories: the body with its feathers, the tail, the feet
//! and the two wings. The page has none of them; a wing lies on the flat
//! one's bones (`art::falk::bones`), so it reaches where that one does.
//!
//! Places are the flat bird's: dip from between its feet, y down, and z
//! toward the viewer.
//!
//! The shader paints the falk's coat by where a point is, as on its head. A
//! body and a wing want two tones by feather instead, and an even glow, so
//! their points are kept small and behind the head's face (`BODY_IN`,
//! `WING_IN`), where only the tag blends the first two colours.

use super::{FigureMesh, FigurePart};
use crate::theme::MascotLook;
use crate::ui::cat_style::CatLook;
use crate::ui::geometry::Rect;
use crate::ui::mascot::mix;
use crate::ui::mascot3d::coat::{coat, linear};
use crate::ui::mascot3d::scene::{Draw, Figure, Geo, Item, M4, PartCb, m4, mat};
use crate::ui::mascot3d::shape::{Blade, MeshId, Sculpt, V3, add, blade, dot, ell, mul, norm, polygonize, rcone, scatter, smin, sstep, sub};
use crate::ui::play::art::falk::{BELLY, FOOT, PRIM, RIM, SHOULDER, TAIL, WingPose, bones, lerp, lerp2, tone, toward};
use crate::ui::play::trigger::Story;

pub const READY: &[Story] = &[Story::Kelelawar, Story::MalingAngka, Story::TerbangKeliling];

type Pt = (f32, f32);

/// One piece of the bird.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bird {
    Body,
    /// Its outer plumes `spread` degrees out.
    Tail { spread: f32 },
    Feet,
    /// `front` wraps before the head.
    Wing { side: i8, now: WingPose, before: WingPose, front: bool },
    /// One let go, its middle at the origin, pointing right.
    Feather { light: bool },
}

/// Dip per unit.
const UNIT: f32 = 13.0;
/// The body's middle, dip above the feet, and its depth in units.
const BODY_UP: f32 = 10.0;
const BODY_Z: f32 = -0.12;

/// How a place in units is kept: `(p - from) / size + to`.
struct Kept {
    size: f32,
    from: [f32; 3],
    to: [f32; 3],
}

const BODY_IN: Kept = Kept { size: 2.0, from: [0.0; 3], to: [0.0, -0.08, -0.6] };
const WING_IN: Kept = Kept { size: 6.0, from: [0.0, 1.0, 0.0], to: [0.0, -0.08, -0.65] };

impl Kept {
    fn keep(&self, p: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| (p[i] - self.from[i]) / self.size + self.to[i])
    }

    /// From kept places back to units.
    fn out(&self) -> M4 {
        let (f, t, s) = (self.from, self.to, self.size);
        m4::all(&[m4::t(f[0], f[1], f[2]), m4::s(s, s, s), m4::t(-t[0], -t[1], -t[2])])
    }
}

/// `p` of the kept body in units from the body's middle.
fn of_body(p: V3) -> V3 {
    std::array::from_fn(|i| (p[i] - f64::from(BODY_IN.to[i])) * f64::from(BODY_IN.size))
}

const BODY: Sculpt = Sculpt { lo: [-0.34, -0.54, -0.92], hi: [0.34, 0.34, -0.28], d: body_d, tag: belly };

/// A full chest over a narrower belly, two thighs, and the tail's root.
fn body_d(p: V3) -> f64 {
    let q = of_body(p);
    let m = [q[0].abs(), q[1], q[2]];
    let mut d = ell(q, [0.0, -0.05, 0.0], [0.575, 0.66, 0.48]);
    d = smin(d, ell(q, [0.0, 0.24, 0.06], [0.48, 0.48, 0.45]), 0.2);
    d = smin(d, ell(m, [0.20, -0.60, 0.14], [0.15, 0.16, 0.18]), 0.08);
    d = smin(d, rcone(q, [0.0, -0.45, -0.12], [0.0, -0.68, -0.24], 0.28, 0.10), 0.16);
    d / f64::from(BODY_IN.size)
}

/// How much of the belly's tone a point has: the flat one's oval.
fn belly(p: V3) -> [f64; 4] {
    let [x, y, z] = of_body(p);
    let r = (x / 0.37).hypot((y + 0.26) / 0.48);
    [sstep(1.15, 0.65, r) * sstep(-0.05, 0.15, z), 0.0, 0.0, 0.0]
}

pub fn build() -> Vec<FigureMesh> {
    let mesh = polygonize(&BODY, 0.016);
    let fur = scatter(&mesh, 3000, 16, |_| true)
        .into_iter()
        .map(|mut q| {
            let y = of_body(q.p)[1];
            let down = [q.n[0] * 0.3, -1.0, -0.15];
            let dir = norm(sub(down, mul(q.n, dot(down, q.n))));
            // The head's shade on the neck.
            q.ao *= 0.55 + 0.45 * sstep(0.70, 0.35, y);
            let len = 0.17 * (0.85 + 0.3 * q.r2);
            blade(&q, mul(dir, 1.0 / f64::from(BODY_IN.size)), len, 0.115)
        })
        .collect();
    vec![FigureMesh { part: FigurePart::FalkBody, mesh: Some(mesh), fur }]
}

/// One feather: its root and its tip, the way its face looks, how wide it is,
/// how light (0 the wing's dark tone, 1 the primaries').
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quill {
    pub root: [f32; 3],
    pub tip: [f32; 3],
    pub n: V3,
    pub wid: f32,
    pub light: f32,
    /// Every second one a shade off, as the flat wing's.
    odd: bool,
}

/// How many feathers each row of a wing has, in `wing`'s order: the
/// primaries, the hand's coverts, the secondaries, and the arm's coverts,
/// each row shorter and over the one before.
const ROWS: [usize; 6] = [7, 4, 6, 6, 6, 5];

/// The body's roundness, which a wing lies on, and the open air beside it.
fn drape((x, y): Pt) -> f32 {
    let r2 = (x / 7.6).powi(2) + ((y + BODY_UP) / 9.6).powi(2);
    let k = (1.0 - r2 / 1.5).max(0.0);
    BODY_Z * UNIT + 6.5 * k / (k + 0.15).sqrt() * 1.15f32.sqrt()
}

/// A feather `len` long from `root` heading `deg`, `lift` over the body.
fn laid(root: Pt, deg: f32, len: f32, wid: f32, lift: f32, light: f32, odd: bool) -> Quill {
    let tip = toward(root, deg, len);
    let at = |p: Pt| [p.0, p.1, drape(p) + lift];
    let mid = lerp2(root, tip, 0.5);
    const E: f32 = 0.25;
    let slope = |dx: f32, dy: f32| (drape((mid.0 + dx, mid.1 + dy)) - drape((mid.0 - dx, mid.1 - dy))) / (2.0 * E);
    // Up in the picture is up in space; an open feather leans back a little
    // toward its tip, so its root catches the light.
    let (sin, cos) = deg.to_radians().sin_cos();
    let n = [-slope(E, 0.0) - 0.18 * cos, slope(0.0, E) + 0.18 * sin, 1.0].map(|v| f64::from(v.clamp(-1.2, 1.2)));
    Quill { root: at(root), tip: at(tip), n: norm(n), wid, light, odd }
}

/// The feathers of one wing, row by row (`ROWS`), each row from the shoulder
/// out: the hand and its primaries as `before` had them, as the flat wing's.
pub fn wing(side: i8, now: WingPose, before: WingPose, front: bool) -> Vec<Quill> {
    let (p, q) = (now, before);
    let shoulder = (SHOULDER.0 * f32::from(side), SHOULDER.1);
    let (sh, wr, tip) = bones(side, shoulder, now, before);
    let m = |a: f32| if side > 0 { a } else { 180.0 - a };
    // In front it clears the chin and the beak.
    let over = if front { 7.0 } else { 0.0 };
    // The bone is thick: the short coverts root ahead of it, away from where
    // the long feathers point.
    let ahead = |at: Pt, arm: f32, sweep: f32, by: f32| toward(at, m(arm - 90.0), by * sweep.to_radians().sin());
    let mut out = Vec::with_capacity(ROWS.iter().sum());
    let mut row = |n: usize, each: &dyn Fn(f32) -> (Pt, f32, f32, f32, f32, f32)| {
        for i in 0..ROWS[n] {
            let u = i as f32 / (ROWS[n] - 1) as f32;
            let (root, deg, len, wid, lift, light) = each(u);
            out.push(laid(root, m(deg), len, wid, over + lift, light, i % 2 == 1));
        }
    };
    let hand = q.arm + q.hand;
    row(0, &|u| {
        let deg = hand + q.sweep * (1.0 - u * 0.86 * q.fan);
        (lerp2(wr, tip, u * 0.85), deg, lerp(10.5, 13.6, u), lerp(5.4, 4.6, u), 0.7 - 0.6 * u, 1.0)
    });
    row(1, &|u| {
        let deg = hand + q.sweep * (0.95 - u * 0.75 * q.fan);
        (ahead(lerp2(wr, tip, u * 0.9), hand, q.sweep, 1.2), deg, lerp(6.0, 5.6, u), 4.4, 1.9 - 0.4 * u, 0.4)
    });
    row(2, &|u| {
        (lerp2(sh, wr, 0.18 + 0.82 * u), p.arm + p.sweep + (u - 0.5) * 9.0 * p.fan, 9.0, 5.2, 1.5 - 0.5 * u, 0.7)
    });
    row(3, &|u| (lerp2(sh, wr, 0.05 + u), p.arm + p.sweep * 0.9, 6.4, 5.0, 2.3 - 0.4 * u, 0.25));
    row(4, &|u| {
        let root = ahead(lerp2(sh, wr, u), p.arm, p.sweep, lerp(1.8, 1.2, u));
        (root, p.arm + p.sweep * 0.85, 5.0, 4.6, 2.9 - 0.4 * u, 0.5)
    });
    row(5, &|u| {
        let root = ahead(lerp2(sh, wr, 0.9 * u), p.arm, p.sweep, lerp(3.4, 2.2, u));
        (root, p.arm + p.sweep * 0.8, 3.9, 4.2, 3.4 - 0.4 * u, 0.75)
    });
    out
}

/// The tail's three plumes, the middle one over the others.
pub fn tail(spread: f32) -> Vec<Quill> {
    let plume = |a: f32, len: f32, lift: f32| {
        let deg = 90.0 - a * 2.0 - spread * if a == 0.0 { 0.0 } else { a.signum() };
        let root = (a * 0.6, -3.0);
        let tip = toward(root, deg, len);
        let n = norm([f64::from(a) * 0.15, 0.15, 1.0]);
        Quill { root: [root.0, root.1, lift - 3.2], tip: [tip.0, tip.1, lift - 2.6], n, wid: 5.0, light: 0.8, odd: a == 0.0 }
    };
    vec![plume(-1.4, 18.0, 0.0), plume(1.4, 18.0, 0.0), plume(0.0, 19.5, 0.5)]
}

fn loose(light: bool) -> Vec<Quill> {
    let light = if light { 1.0 } else { 0.7 };
    vec![Quill { root: [-3.6, 0.0, 0.0], tip: [3.6, 0.0, 0.0], n: norm([0.0, 0.35, 1.0]), wid: 1.9, light, odd: false }]
}

/// The box the ink of `quills` stays in, dip.
fn reach(quills: &[Quill]) -> Rect {
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for q in quills {
        for p in [q.root, q.tip] {
            let r = q.wid / 2.0 + 1.0;
            lo = (lo.0.min(p[0] - r), lo.1.min(p[1] - r));
            hi = (hi.0.max(p[0] + r), hi.1.max(p[1] + r));
        }
    }
    Rect { x: lo.0, y: lo.1, w: hi.0 - lo.0, h: hi.1 - lo.1 }
}

impl Bird {
    fn quills(self) -> Vec<Quill> {
        match self {
            Bird::Body | Bird::Feet => Vec::new(),
            Bird::Tail { spread } => tail(spread),
            Bird::Wing { side, now, before, front } => wing(side, now, before, front),
            Bird::Feather { light } => loose(light),
        }
    }

    /// The box its ink stays in, dip from between the feet.
    pub fn bounds(self) -> Rect {
        match self {
            Bird::Body => Rect { x: -9.0, y: -20.5, w: 18.0, h: 21.5 },
            Bird::Feet => Rect { x: -5.0, y: -2.6, w: 10.0, h: 4.2 },
            _ => reach(&self.quills()),
        }
    }

    /// Adds it to `fig`, which sees it straight on.
    pub fn draw(self, fig: &mut Figure, look: CatLook, item: &Item) {
        let ink = coat(look).c[0];
        fig.cb.ear = [0.0, 0.0, 1.0, 0.0];
        fig.cb.c[5] = [0.0; 4];
        let mut tones = |dark: u32, light: u32| {
            for (c, rgb) in fig.cb.c.iter_mut().zip([dark, light]) {
                let [r, g, b] = unlit(rgb, look);
                *c = [r, g, b, 1.0];
            }
        };
        match self {
            Bird::Body => {
                tones(ink, tone(ink, BELLY));
                let place = m4::all(&[item.world, m4::t(0.0, BODY_UP / UNIT, BODY_Z), BODY_IN.out()]);
                let part = PartCb::of(mat::HEAD, place, item.alpha);
                let mut put = |geo, part, casts| fig.draws.push(Draw { geo, part, instances: 1, path: None, casts });
                put(Geo::Mesh(MeshId::Figure(FigurePart::FalkBody)), part, true);
                if look.style == MascotLook::BuluAsli {
                    // As the head's at this size.
                    let part = PartCb { prof: 1.0, len_k: 0.85, wid_k: 2.2, ..part };
                    put(Geo::FigureFur(FigurePart::FalkBody, 500), part, false);
                }
            }
            Bird::Feet => {
                for x in [-2.6, 2.6] {
                    // The leg, then three toes over the edge it stands on.
                    let parts = [([0.0, -1.2, 0.8], [0.75, 1.3, 0.8]), ([-1.25, 0.1, 2.0], [0.62, 1.05, 1.2]), ([0.0, 0.3, 2.3], [0.62, 1.1, 1.3]), ([1.25, 0.1, 2.0], [0.62, 1.05, 1.2])];
                    for (at, size) in parts {
                        let [px, py, pz] = [(x + at[0]) / UNIT, -at[1] / UNIT, at[2] / UNIT];
                        let place = m4::all(&[item.world, m4::t(px, py, pz), m4::s(size[0] / UNIT, size[1] / UNIT, size[2] / UNIT)]);
                        let part = PartCb { tint: linear(FOOT), mp: [0.45, 0.4, 0.5, 0.1], ..PartCb::of(mat::HARD, place, item.alpha) };
                        fig.draws.push(Draw { geo: Geo::Mesh(MeshId::Ball), part, instances: 1, path: None, casts: true });
                    }
                }
            }
            Bird::Tail { .. } => tones(tone(ink, RIM), tone(ink, TAIL)),
            Bird::Wing { .. } | Bird::Feather { .. } => tones(mix(tone(ink, RIM), 0, 0.1), tone(ink, PRIM)),
        }
        fig.quills = self.quills().iter().map(Quill::blade).collect();
        if !fig.quills.is_empty() {
            let place = m4::mul(&item.world, &WING_IN.out());
            let part = PartCb { prof: 1.0, ..PartCb::of(mat::HEAD, place, item.alpha) };
            let instances = fig.quills.len() as u32;
            fig.draws.push(Draw { geo: Geo::Quills, part, instances, path: None, casts: true });
        }
    }
}

/// What to paint a broad pale surface so that it is about `rgb` once lit: the
/// studio's light alone would bleach it. The key light on fur is warm; a lamp
/// glows in its own colour.
fn unlit(rgb: u32, look: CatLook) -> [f32; 3] {
    let (all, red, deeper) = if look.style == MascotLook::LampuTidur { (1.0, 1.0, 0.15) } else { (0.8, 0.96, 0.65) };
    let c = linear(rgb);
    let most = c.iter().fold(1e-3f32, |a, v| a.max(*v));
    let [r, g, b] = c.map(|v| all * v * (v / most).powf(deeper));
    [r * red, g, b]
}

impl Quill {
    fn blade(&self) -> Blade {
        let up = |p: [f32; 3]| [p[0] / UNIT, -p[1] / UNIT, p[2] / UNIT];
        let (root, tip) = (up(self.root), up(self.tip));
        let along = sub(tip.map(f64::from), root.map(f64::from));
        let long = dot(along, along).sqrt();
        let d = mul(along, 1.0 / long);
        let n = norm(add(self.n, mul(d, -dot(self.n, d))));
        Blade {
            pos: WING_IN.keep(root),
            nor: n.map(|v| v as f32),
            dir: mul(d, 1.0 / f64::from(WING_IN.size)).map(|v| v as f32),
            tag: [self.light, 0.0, 0.0, 0.0],
            len: long as f32,
            wid: self.wid * 1.5 / UNIT,
            r: if self.odd { 0.2 } else { 0.7 },
            ao: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POSES: [(&str, WingPose); 5] = [
        ("FOLD", WingPose::FOLD),
        ("SPREAD", WingPose::SPREAD),
        ("CROSS", WingPose::CROSS),
        ("LOW", WingPose::LOW),
        ("FLARE", WingPose::FLARE),
    ];

    /// Where row `n` starts in `wing`'s list.
    fn first(n: usize) -> usize {
        ROWS[..n].iter().sum()
    }

    #[test]
    fn a_wing_never_turns_inside_out() {
        for (a, from) in POSES {
            for (b, to) in POSES {
                for i in 0..=20 {
                    let pose = WingPose::mix(from, to, i as f32 / 20.0);
                    for (side, front) in [(1, false), (-1, false), (1, true), (-1, true)] {
                        let case = format!("{a} to {b}, step {i}, side {side}, front {front}");
                        let all = wing(side, pose, pose, front);
                        assert_eq!(all.len(), ROWS.iter().sum::<usize>(), "{case}");
                        let shoulder = (SHOULDER.0 * f32::from(side), SHOULDER.1);
                        let (sh, wr, tip) = bones(side, shoulder, pose, pose);
                        for (n, count) in ROWS.into_iter().enumerate() {
                            // Out along the bone the row roots on.
                            let (from, to) = if n < 2 { (wr, tip) } else { (sh, wr) };
                            let far = |q: &Quill| (q.root[0] - from.0) * (to.0 - from.0) + (q.root[1] - from.1) * (to.1 - from.1);
                            let row = &all[first(n)..first(n) + count];
                            assert!(row.windows(2).all(|w| far(&w[0]) < far(&w[1])), "{case}: row {n} is out of order");
                            assert!(row.iter().all(|q| q.n[2] > 0.3), "{case}: row {n} shows its back");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_wing_lies_over_the_body() {
        // The body's front at a place, dip.
        let front = |x: f32, y: f32| {
            let d = BODY.d;
            let at = |z: f32| BODY_IN.keep([x / UNIT, -(y + BODY_UP) / UNIT, z / UNIT]).map(f64::from);
            (0..200).map(|i| 9.0 - i as f32 * 0.1).find(|z| d(at(*z)) < 0.0).map(|z| z + BODY_Z * UNIT)
        };
        for (name, pose, wraps) in [("FOLD", WingPose::FOLD, false), ("CROSS", WingPose::CROSS, true)] {
            for q in wing(1, pose, pose, wraps) {
                for p in [q.root, q.tip] {
                    if let Some(z) = front(p[0], p[1]) {
                        assert!(p[2] > z, "{name}: {p:?} is inside the body, whose front is at {z}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_body_is_as_large_as_the_flat_one() {
        // An ellipse of 7.6 by 9.6 dip about 10 above the feet.
        let all = build();
        let mesh = all[0].mesh.as_ref().expect("a body");
        let back = |v: [f32; 3]| of_body(v.map(f64::from)).map(|c| c as f32 * UNIT);
        let most = |i: usize, k: f32| mesh.verts.iter().map(|v| back(v.pos)[i] * k).fold(f32::MIN, f32::max);
        for (got, want) in [(most(0, 1.0), 7.6), (most(0, -1.0), 7.6), (most(1, 1.0), 9.6), (most(1, -1.0), 9.6)] {
            assert!((got - want).abs() < 1.5, "{got} for {want}");
        }
        // Where the shader leaves the head's marks out.
        assert!(mesh.verts.iter().all(|v| v.pos[2] < -0.2), "the body reaches into the face");
    }
}
