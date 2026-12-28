//! The falk in its stories: the body with its feathers, the tail and the
//! feet. The page has none of them.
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
use crate::ui::mascot3d::coat::{coat, linear};
use crate::ui::mascot3d::scene::{Draw, Figure, Geo, Item, M4, PartCb, m4, mat};
use crate::ui::mascot3d::shape::{Blade, MeshId, Sculpt, V3, add, blade, dot, ell, mul, norm, polygonize, rcone, scatter, smin, sstep, sub};
use crate::ui::play::art::falk::{BELLY, FOOT, RIM, TAIL, tone, toward};
use crate::ui::play::trigger::Story;

pub const READY: &[Story] = &[];

/// One piece of the bird.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bird {
    Body,
    /// Its outer plumes `spread` degrees out.
    Tail { spread: f32 },
    Feet,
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
