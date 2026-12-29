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
use crate::ui::play::art::tube::{along, catmull_rom, plen};
use crate::ui::play::stories::union;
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
/// how light: 0 the body's tone, 1 the primaries', and below 0 toward the rim's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quill {
    pub root: [f32; 3],
    pub tip: [f32; 3],
    pub n: V3,
    pub wid: f32,
    pub light: f32,
}

/// How many feathers each row of a wing has, in `wing`'s order, as the flat
/// one: the primaries, the secondaries, and the coverts over them.
const ROWS: [usize; 3] = [5, 4, 4];

/// The bone's tube, dip wide at the shoulder and at the tip, and how far it
/// lies over the body: its shoulder grows out of it.
const BONE: (f32, f32) = (6.8, 3.6);
const BONE_LIFT: (f32, f32) = (-1.6, 2.4);
/// In front the wing clears the chin and the beak.
const FRONT: f32 = 7.0;

/// The body's roundness, which a wing lies on, and the open air beside it.
fn drape((x, y): Pt) -> f32 {
    let r2 = (x / 7.6).powi(2) + ((y + BODY_UP) / 9.6).powi(2);
    let k = (1.0 - r2 / 1.5).max(0.0);
    BODY_Z * UNIT + 6.5 * k / (k + 0.15).sqrt() * 1.15f32.sqrt()
}

/// A feather `len` long from `root` heading `deg`, `lift` over the body.
fn laid(root: Pt, deg: f32, len: f32, wid: f32, lift: f32, light: f32) -> Quill {
    let tip = toward(root, deg, len);
    let at = |p: Pt| [p.0, p.1, drape(p) + lift];
    let mid = lerp2(root, tip, 0.5);
    const E: f32 = 0.25;
    let slope = |dx: f32, dy: f32| (drape((mid.0 + dx, mid.1 + dy)) - drape((mid.0 - dx, mid.1 - dy))) / (2.0 * E);
    // Up in the picture is up in space; an open feather leans back a little
    // toward its tip, so its root catches the light.
    let (sin, cos) = deg.to_radians().sin_cos();
    let n = [-slope(E, 0.0) - 0.18 * cos, slope(0.0, E) + 0.18 * sin, 1.0].map(|v| f64::from(v.clamp(-1.2, 1.2)));
    Quill { root: at(root), tip: at(tip), n: norm(n), wid, light }
}

/// The feathers of one wing, row by row (`ROWS`), each row from the shoulder
/// out: the hand and its primaries as `before` had them, as the flat wing's.
pub fn wing(side: i8, now: WingPose, before: WingPose, front: bool) -> Vec<Quill> {
    let (p, q) = (now, before);
    let (sh, wr, tip) = bones(side, (SHOULDER.0 * f32::from(side), SHOULDER.1), now, before);
    let m = |a: f32| if side > 0 { a } else { 180.0 - a };
    let over = if front { FRONT } else { 0.0 };
    let mut out = Vec::with_capacity(ROWS.iter().sum());
    // (root, heading, length, width, lift, light), the flat plume's with its
    // rim; the inner ones overlap, every second one a shade off.
    let mut row = |n: usize, each: &dyn Fn(f32) -> (Pt, f32, f32, f32, f32, f32)| {
        for i in 0..ROWS[n] {
            let (root, deg, len, wid, lift, light) = each(i as f32 / (ROWS[n] - 1) as f32);
            let light = if i % 2 == 1 { light - 0.3 } else { light };
            out.push(laid(root, m(deg), len + 0.5, wid + 0.8, over + lift, light));
        }
    };
    row(0, &|u| {
        let deg = q.arm + q.hand + q.sweep * (1.0 - u * 0.86 * q.fan);
        (lerp2(wr, tip, u * 0.85), deg, lerp(10.5, 13.6, u), lerp(5.0, 4.4, u), 0.7 - 0.6 * u, 1.0)
    });
    row(1, &|u| {
        (lerp2(sh, wr, 0.18 + 0.82 * u), p.arm + p.sweep + (u - 0.5) * 9.0 * p.fan, 9.0, 5.2, 1.4 - 0.5 * u, 0.5)
    });
    row(2, &|u| (lerp2(sh, wr, 0.28 + 0.77 * u), p.arm + p.sweep * 0.9, 6.2, 5.6, 2.1 - 0.5 * u, -0.25));
    out
}

/// The wing's front edge, one tube from the shoulder over the wrist to the
/// tip as the flat wing's: places in dip with their radius, round at both ends.
pub fn bone(side: i8, now: WingPose, before: WingPose, front: bool) -> Vec<[f32; 4]> {
    const CAP: usize = 8;
    const LONG: usize = 48;
    let (sh, wr, tip) = bones(side, (SHOULDER.0 * f32::from(side), SHOULDER.1), now, before);
    let line = catmull_rom(&[sh, wr, tip], 12);
    let line = along(&line, plen(&line), LONG);
    let over = if front { FRONT } else { 0.0 };
    let at = |p: Pt, u: f32, r: f32| [p.0, p.1, drape(p) + over + lerp(BONE_LIFT.0, BONE_LIFT.1, (u * 3.0).clamp(-0.5, 1.0)), r];
    let radius = |u: f32| lerp(BONE.0, BONE.1, u.powf(1.1)) / 2.0;
    // Past an end, a quarter turn at a time: short into the body, drawn out
    // along the first feather.
    let round = |end: Pt, next: Pt, u: f32, i: usize| {
        let (sin, cos) = (i as f32 / CAP as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        let (r, long) = (radius(u), lerp(0.6, 2.4, u));
        let k = r * long * sin / (end.0 - next.0).hypot(end.1 - next.1);
        let to = (end.0 + (end.0 - next.0) * k, end.1 + (end.1 - next.1) * k);
        at(to, if u == 0.0 { -sin / 6.0 } else { 1.0 }, if i == CAP { 0.0 } else { r * cos })
    };
    let mut out: Vec<[f32; 4]> = (1..=CAP).rev().map(|i| round(line[0], line[1], 0.0, i)).collect();
    out.extend(line.iter().enumerate().map(|(i, &p)| (p, i as f32 / LONG as f32)).map(|(p, u)| at(p, u, radius(u))));
    out.extend((1..=CAP).map(|i| round(line[LONG], line[LONG - 1], 1.0, i)));
    out
}

/// The tail's three plumes, the middle one over the others.
pub fn tail(spread: f32) -> Vec<Quill> {
    let plume = |a: f32, len: f32, lift: f32| {
        let deg = 90.0 - a * 2.0 - spread * if a == 0.0 { 0.0 } else { a.signum() };
        let root = (a * 0.6, -3.0);
        let tip = toward(root, deg, len);
        let n = norm([f64::from(a) * 0.15, 0.15, 1.0]);
        Quill { root: [root.0, root.1, lift - 3.2], tip: [tip.0, tip.1, lift - 2.6], n, wid: 4.6, light: 1.0 }
    };
    vec![plume(-1.4, 18.6, 0.0), plume(1.4, 18.6, 0.0), plume(0.0, 20.1, 0.5)]
}

fn loose(light: bool) -> Vec<Quill> {
    let light = if light { 1.0 } else { 0.5 };
    vec![Quill { root: [-3.6, 0.0, 0.0], tip: [3.6, 0.0, 0.0], n: norm([0.0, 0.35, 1.0]), wid: 3.2, light }]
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
            _ => {
                let mut b = reach(&self.quills());
                if let Bird::Wing { side, now, before, front } = self {
                    for [x, y, _, r] in bone(side, now, before, front) {
                        b = union(b, Rect { x: x - r - 1.0, y: y - r - 1.0, w: 2.0 * r + 2.0, h: 2.0 * r + 2.0 });
                    }
                }
                b
            }
        }
    }

    /// Adds it to `fig`, which sees it straight on.
    pub fn draw(self, fig: &mut Figure, look: CatLook, item: &Item) {
        let ink = coat(look).c[0];
        fig.cb.ear = [0.0, 0.0, 1.0, 0.0];
        fig.cb.c[5] = [0.0; 4];
        // The third tone is what the shader ripples a limb with.
        let mut tones = |own: u32, light: u32| {
            // A lamp has no shade between the feathers, so its rims are darker.
            let rim = mix(tone(ink, RIM), 0, if look.style == MascotLook::LampuTidur { 0.16 } else { 0.0 });
            for (c, rgb) in fig.cb.c.iter_mut().zip([own, light, own, rim]) {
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
            Bird::Tail { .. } => tones(ink, tone(ink, TAIL)),
            Bird::Wing { .. } | Bird::Feather { .. } => tones(ink, tone(ink, PRIM)),
        }
        if let Bird::Wing { side, now, before, front } = self {
            let all = bone(side, now, before, front);
            let [o, up] = [0.0, 1.0].map(|y| m4::point(&item.world, [0.0, y, 0.0]));
            let size = (up[0] - o[0]).hypot(up[1] - o[1]);
            // The rest of the path's points stay on the tip, a hair apart.
            let path = std::array::from_fn(|i| {
                let [x, y, z, r] = all[i.min(all.len() - 1)];
                let more = i.saturating_sub(all.len() - 1) as f32 * 1e-3;
                let p = m4::point(&item.world, [x / UNIT + more * f32::from(side), -y / UNIT, z / UNIT]);
                [p[0], p[1], p[2], r / UNIT * size]
            });
            fig.paths.push(path);
            let part = PartCb::of(mat::LIMB, m4::ID, item.alpha);
            fig.draws.push(Draw { geo: Geo::Mesh(MeshId::Limb), part, instances: 1, path: Some(0), casts: false });
        }
        fig.quills = self.quills().iter().map(Quill::blade).collect();
        if !fig.quills.is_empty() {
            let place = m4::mul(&item.world, &WING_IN.out());
            let part = PartCb { prof: 3.0, ..PartCb::of(mat::HEAD, place, item.alpha) };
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
            tag: [self.light.max(0.0), (-self.light).max(0.0), 0.0, 0.0],
            len: long as f32,
            wid: self.wid / UNIT,
            r: 0.5,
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
                            let (from, to) = if n < 1 { (wr, tip) } else { (sh, wr) };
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
    fn the_bone_is_the_flat_wings_tube() {
        for (name, pose) in POSES {
            for side in [1i8, -1] {
                let all = bone(side, pose, pose, false);
                let (sh, wr, tip) = bones(side, (SHOULDER.0 * f32::from(side), SHOULDER.1), pose, pose);
                // As wide as the flat one there: 6.8 dip thinning to 3.6.
                for (at, least, most) in [(sh, 3.2, 3.5), (wr, 2.2, 3.0), (tip, 1.6, 1.9)] {
                    let near = |p: &&[f32; 4]| (p[0] - at.0).hypot(p[1] - at.1);
                    let p = all.iter().min_by(|a, b| near(a).total_cmp(&near(b))).expect("a bone");
                    assert!(near(&p) < 0.5 && (least..most).contains(&p[3]), "{name} side {side}: {p:?} at {at:?}");
                }
                let (first, last) = (all[0], all[all.len() - 1]);
                assert!(first[3] == 0.0 && last[3] == 0.0, "{name} side {side}: an open end");
            }
        }
    }

    #[test]
    fn the_tail_is_as_slim_as_the_flat_one() {
        // Three plumes of 3.6 dip on rims of 4.6, apart when it fans.
        let all = tail(0.0);
        assert!(all.len() == 3 && all.iter().all(|q| q.wid <= 4.6), "{all:?}");
        let fan = tail(16.0);
        assert!((fan[0].tip[0] - fan[2].tip[0]).abs() > 4.6 && (fan[1].tip[0] - fan[2].tip[0]).abs() > 4.6, "{fan:?}");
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
