//! What the mascots wear in 3D: the ten accessories of `cat_style`, at the
//! same places and in the same colours, sitting on the sculpted heads.
//!
//! Units and axes are `shape`'s: 32 grid units to one, y up, the origin at
//! grid (32, 40).

use std::f64::consts::{PI, TAU};

use super::pose::Pose3;
use super::scene::{M4, m4};
use super::shape::{self, Mesh, MeshId, V3, Vertex, add, cross, dot, front_z, grad, mul, norm, sstep, sub, tube};
use crate::theme::{CatAccessory, Mascot};
use crate::ui::cat_style::{Anchors, EYES_DARK, anchors, bandana_fit};
use crate::ui::robot::CREAM;

const RASPBERRY: u32 = 0xD23F6A;
const ROSE: u32 = 0xF07A9A;
const NAVY: u32 = 0x2F4A7A;
const NAVY_DARK: u32 = 0x253A5F;
const NAVY_PALE: u32 = 0x5878AE;
const MUSTARD: u32 = 0xE0A526;
const MUSTARD_DARK: u32 = 0xC48A18;
const PINK: u32 = 0xF29BB5;
const GOLD: u32 = 0xF2B33D;
const GOLD_DARK: u32 = 0xC8861C;
const GOLD_RIM: u32 = 0x7A5210;
const SAILOR_WHITE: u32 = 0xF6F1EA;

/// What a part is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    /// Glossy: frames, earcups, gold.
    Hard,
    Cloth,
    Petal,
}

impl Material {
    /// Roughness, clear coat, light through, sheen: `PartCb::mp`.
    pub fn mp(self) -> [f32; 4] {
        match self {
            Material::Hard => [0.30, 1.0, 0.0, 0.0],
            Material::Cloth => [0.90, 0.0, 0.0, 0.1],
            Material::Petal => [0.65, 0.0, 0.2, 0.1],
        }
    }
}

/// One part of an accessory, placed by `local` on the head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub mesh: MeshId,
    pub local: M4,
    pub rgb: u32,
    pub material: Material,
}

/// The meshes only accessories use. Those with a mascot are cut to its head.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Worn {
    /// A round frame of radius 1, 0.15 thick.
    Ring,
    /// A low cylinder with round edges along y, radius and half height 1.
    Disc,
    /// The right half of a bow, 1 long and 1 half high.
    Wing,
    /// Five points round a ring of radius 1, 1 high.
    Crown,
    Cone(Mascot),
    /// The headphone's band.
    Band(Mascot),
    Scarf(Mascot),
    /// The scarf's knot, a wrapped ball of radius 1.
    Knot,
    /// The scarf's end: hangs from the origin, 1 long and 1 half wide.
    Tail,
    Bandana(Mascot),
}

/// The parts of `accessory` on `mascot`. Glasses follow the eyes, the cat's
/// bow and flower their ear; the rest only the head.
pub fn parts(mascot: Mascot, accessory: CatAccessory, pose: &Pose3) -> Vec<Solid> {
    use Material::{Cloth, Hard, Petal};
    use MeshId::{Ball, Cube};
    let a = anchors(mascot);
    // The long hair inside an ear reaches this much further out.
    let tuft = if matches!(mascot, Mascot::Cat | Mascot::Corgi) { 0.09 } else { 0.0 };
    let mut out = Vec::new();
    let mut put = |mesh: MeshId, rgb: u32, material: Material, local: &[M4]| {
        out.push(Solid { mesh, local: m4::all(local), rgb, material });
    };
    match accessory {
        CatAccessory::None => {}
        CatAccessory::Glasses => {
            let y = -a.eye_lift / 32.0 + 0.015 + pose.ly * 0.055 + pose.eye_dy;
            let x = pose.lx * 0.075;
            let z = front_z(mascot, f64::from(x), f64::from(y)) as f32 + 0.10;
            let on = m4::t(x, y, z);
            for side in [-1.0, 1.0] {
                put(MeshId::Worn(Worn::Ring), EYES_DARK, Hard, &[
                    on,
                    m4::t(side * 0.25, 0.0, -0.045),
                    m4::ry(side * 0.32),
                    m4::s(0.205, 0.205, 0.205),
                ]);
                // The temple, gone in the fur beside the eye.
                put(Cube, EYES_DARK, Hard, &[
                    on,
                    m4::t(side * 0.475, 0.02, -0.20),
                    m4::ry(side * 0.22),
                    m4::s(0.018, 0.022, 0.12),
                ]);
            }
            put(MeshId::Smile, EYES_DARK, Hard, &[on, m4::t(0.0, 0.03, 0.0), m4::s(0.42, 0.45, 0.8)]);
        }
        CatAccessory::Bow => {
            let k = if mascot == Mascot::Cat { 1.18 } else { 1.0 };
            let on = m4::mul(&ear(mascot, pose, 1.0), &stuck(mascot, a.right, 0.05 + tuft));
            for side in [-1.0, 1.0] {
                put(MeshId::Worn(Worn::Wing), RASPBERRY, Cloth, &[on, m4::ry(side * 0.15), m4::s(side * 0.205 * k, 0.140 * k, 0.085)]);
            }
            put(Ball, ROSE, Cloth, &[on, m4::t(0.0, 0.0, 0.03), m4::s(0.058 * k, 0.066 * k, 0.065)]);
        }
        CatAccessory::Bowtie => {
            let on = m4::mul(&under_chin(mascot, a.tie), &m4::t(0.0, 0.0, 0.06));
            for side in [-1.0, 1.0] {
                put(MeshId::Worn(Worn::Wing), NAVY, Cloth, &[on, m4::ry(side * 0.15), m4::s(side * 0.205, 0.128, 0.075)]);
            }
            put(Ball, NAVY_PALE, Cloth, &[on, m4::t(0.0, 0.0, 0.03), m4::s(0.052, 0.058, 0.055)]);
        }
        CatAccessory::Flower => {
            let k = if mascot == Mascot::Cat { 1.25 } else { 1.18 };
            let on = m4::all(&[ear(mascot, pose, -1.0), stuck(mascot, a.left, 0.05 + tuft), m4::s(k, k, k)]);
            for i in 0..5u8 {
                let turn = f32::from(i) * 72f32.to_radians();
                put(Ball, PINK, Petal, &[on, m4::rz(turn), m4::t(0.0, 0.096, 0.0), m4::rx(0.35), m4::s(0.070, 0.080, 0.026)]);
            }
            put(Ball, GOLD, Petal, &[on, m4::t(0.0, 0.0, 0.015), m4::s(0.058, 0.058, 0.045)]);
        }
        CatAccessory::Crown => {
            let (r, h) = if mascot == Mascot::Cat { (0.255, 0.285) } else { (0.215, 0.255) };
            let s = seat(mascot, r);
            let on = m4::mul(&s, &m4::t(0.0, -0.05, 0.0));
            put(MeshId::Worn(Worn::Crown), GOLD, Hard, &[on, m4::s(r, h, r)]);
            let trim = match mascot {
                Mascot::Cat => GOLD_DARK,
                Mascot::Falk => GOLD_RIM,
                _ => GOLD,
            };
            put(MeshId::Worn(Worn::Ring), trim, Hard, &[on, m4::t(0.0, 0.085, 0.0), m4::rx(PI as f32 / 2.0), m4::s(r * 1.05, r * 1.05, 0.15)]);
            for i in 0..5u8 {
                let turn = f32::from(i) * 72f32.to_radians();
                let rgb = if mascot == Mascot::Falk { GOLD_RIM } else { GOLD };
                put(Ball, rgb, Hard, &[on, m4::ry(turn), m4::t(0.0, h, r * 1.13), m4::s(0.032, 0.032, 0.032)]);
            }
        }
        CatAccessory::Nightcap => {
            let c = cap(mascot);
            let on = seat(mascot, c.r);
            put(MeshId::Worn(Worn::Cone(mascot)), NAVY, Cloth, &[on]);
            put(MeshId::Worn(Worn::Ring), CREAM, Cloth, &[on, m4::rx(PI as f32 / 2.0), m4::s(c.r, c.r * 0.96, 0.40)]);
            let [x, y, z] = c.at(1.0).map(|v| v as f32);
            put(Ball, CREAM, Cloth, &[on, m4::t(x, y, z), m4::s(c.pom, c.pom, c.pom)]);
        }
        CatAccessory::Sailor => {
            let r = if mascot == Mascot::Octopus { 0.345 } else { 0.375 };
            let on = seat(mascot, r);
            put(MeshId::Worn(Worn::Disc), NAVY, Cloth, &[on, m4::s(r * 1.05, 0.040, r * 1.05)]);
            put(MeshId::Worn(Worn::Disc), NAVY, Cloth, &[on, m4::t(0.0, 0.065, 0.0), m4::s(r * 0.90, 0.070, r * 0.90)]);
            put(Ball, SAILOR_WHITE, Cloth, &[on, m4::t(0.0, 0.125, 0.0), m4::s(r * 0.95, 0.135, r * 0.95)]);
        }
        CatAccessory::Headphone => {
            put(MeshId::Worn(Worn::Band(mascot)), CREAM, Hard, &[m4::ID]);
            let (x0, x1, y, _) = a.hp;
            let out = 0.9 * fluff(mascot) as f32;
            for (side, x) in [(-1.0, x0 + 0.5), (1.0, x1 - 0.5)] {
                let x = (x - 32.0) / 32.0 + side * out;
                let on = m4::all(&[m4::t(x, (40.0 - y) / 32.0, 0.10 + 2.5 * out), m4::ry(-side * 0.55), m4::rz(-side * PI as f32 / 2.0)]);
                put(MeshId::Worn(Worn::Disc), CREAM, Hard, &[on, m4::s(0.185, 0.066, 0.185)]);
                put(MeshId::Worn(Worn::Disc), NAVY, Hard, &[on, m4::t(0.0, 0.060, 0.0), m4::s(0.112, 0.024, 0.112)]);
                put(MeshId::Worn(Worn::Disc), NAVY, Cloth, &[on, m4::t(0.0, -0.085, 0.0), m4::s(0.150, 0.050, 0.150)]);
            }
        }
        CatAccessory::Scarf => {
            let (band, tail) = if mascot == Mascot::Falk { (NAVY, NAVY_DARK) } else { (MUSTARD, MUSTARD_DARK) };
            put(MeshId::Worn(Worn::Scarf(mascot)), band, Cloth, &[m4::ID]);
            let s = scarf(mascot);
            // The knot sits on the band, left of the middle, and the tail
            // comes out from under it.
            let [x, y, z] = s.at(s.knot).map(|v| v as f32);
            let (half, thick) = (s.half as f32, s.thick as f32);
            let on = m4::mul(&m4::t(x, y, z), &m4::ry(s.knot as f32 * 0.8));
            put(MeshId::Worn(Worn::Knot), band, Cloth, &[on, m4::t(0.0, 0.0, thick * 0.9), m4::rz(0.25), m4::s(half * 1.10, half * 1.18, thick * 1.2)]);
            let (w, h) = s.end;
            put(MeshId::Worn(Worn::Tail), tail, Cloth, &[on, m4::t(0.0, 0.0, thick * 1.1), m4::rz(-0.16), m4::s(w, h, 0.035)]);
        }
        CatAccessory::Bandana => {
            put(MeshId::Worn(Worn::Bandana(mascot)), RASPBERRY, Cloth, &[m4::ID]);
            let (at, drop) = bandana_fit(mascot);
            let k = f64::from(drop) / 10.0;
            for (dx, dy) in [(-5.0, 1.5), (4.0, 2.5), (0.0, 5.5)] {
                let (x, y) = (dx / 32.0, neck_y(at.1) - dy * k / 32.0);
                let z = hang(mascot, x, y) + CLOTH_LIFT + fluff(mascot) * 0.6 + 0.028;
                put(Ball, ROSE, Cloth, &[m4::t(x as f32, y as f32, z as f32), m4::ry(x as f32 * 1.6), m4::s(0.034, 0.034, 0.012)]);
            }
        }
    }
    out
}

/// How thick the fur or feathers lie: what is worn on top must clear them.
fn fluff(m: Mascot) -> f64 {
    match m {
        Mascot::Cat | Mascot::Corgi => 0.05,
        Mascot::Falk => 0.035,
        Mascot::Octopus => 0.0,
    }
}

/// Fits neckwear on the Settings stage, whose floor would cut what hangs
/// below the head: drawn up toward its top edge.
pub fn stage_fit(m: Mascot, accessory: CatAccessory) -> M4 {
    let (top, up, tall) = match (m, accessory) {
        (Mascot::Cat, CatAccessory::Bandana) => (-0.20, 0.05, 0.68),
        (Mascot::Falk, CatAccessory::Bandana) => (-0.25, 0.0, 0.76),
        (Mascot::Corgi, CatAccessory::Bandana) => (-0.36, 0.0, 0.80),
        (Mascot::Cat, CatAccessory::Scarf) => (-0.21, 0.03, 0.66),
        (Mascot::Falk, CatAccessory::Scarf) => (-0.27, 0.0, 0.82),
        (Mascot::Corgi, CatAccessory::Scarf) => (-0.38, 0.005, 0.66),
        _ => return m4::ID,
    };
    m4::all(&[m4::t(0.0, top + up, 0.0), m4::s(1.0, tall, 1.0), m4::t(0.0, -top, 0.0)])
}

/// How far back a hat lays the falk's crest, so no feather goes through it.
pub fn crest_back(m: Mascot, accessory: CatAccessory) -> f32 {
    match (m, accessory) {
        (Mascot::Falk, CatAccessory::Nightcap | CatAccessory::Sailor) => 0.55,
        _ => 0.0,
    }
}

/// How far aside and forward the paws lie on the stage for what is worn
/// between them.
pub fn paw_room(accessory: CatAccessory) -> (f32, f32) {
    match accessory {
        CatAccessory::Bandana => (0.17, 0.10),
        CatAccessory::Scarf => (0.27, 0.14),
        _ => (0.0, 0.0),
    }
}

/// A grid y as a height on the head.
fn unit_y(y: f32) -> f64 {
    (40.0 - f64::from(y)) / 32.0
}

/// The same for what hangs in front of the chin, which the camera, a little
/// above it, sees larger and lower.
fn neck_y(y: f32) -> f64 {
    0.16 + (unit_y(y) - 0.16) / 1.115
}

/// On the head's front at a grid point, `lift` off it and leaning with it.
fn stuck(m: Mascot, (x, y): (f32, f32), lift: f64) -> M4 {
    let (x, y) = ((f64::from(x) - 32.0) / 32.0, unit_y(y));
    let z = front_z(m, x, y) + fluff(m);
    let n = grad(shape::head(m).d, [x, y, z]);
    m4::all(&[
        m4::t(x as f32, y as f32, (z + lift) as f32),
        m4::ry((n[0].atan2(n[2]) * 0.5).clamp(-0.6, 0.6) as f32),
        m4::rx((-n[1].clamp(-1.0, 1.0).asin() * 0.4) as f32),
    ])
}

fn under_chin(m: Mascot, (_, y): (f32, f32)) -> M4 {
    // Lower it would sink in the stage's floor.
    let y = neck_y(y).max(shape::floor(m) + 0.14);
    m4::t(0.0, y as f32, hang(m, 0.0, y) as f32)
}

/// How a cloth hangs: as far out as the head is at `y` or just above it.
fn hang(m: Mascot, x: f64, y: f64) -> f64 {
    (0..6).map(|i| front_z(m, x, y + f64::from(i) * 0.05)).fold(-0.2, f64::max)
}

/// The turn and lift of the cat's ear on `side`, as `deform` in
/// `common.hlsl`; nothing for the other mascots.
fn ear(m: Mascot, pose: &Pose3, side: f32) -> M4 {
    if m != Mascot::Cat {
        return m4::ID;
    }
    let (turn, x, y) = (if side < 0.0 { pose.ear_l } else { -pose.ear_r }, side * 0.44, 0.24);
    // It sits at the ear's middle, 0.28 above the root.
    m4::all(&[m4::t(x, y + 0.28 * (pose.ear_up - 1.0), 0.0), m4::rz(turn), m4::rx(pose.ear_f), m4::t(-x, -y, 0.0)])
}

/// Where a hat of radius `r` sits: the middle of its brim, tipped forward so
/// the front of the brim lies on the forehead.
fn seat(m: Mascot, r: f32) -> M4 {
    let top = unit_y(anchors(m).top.1) as f32;
    let tilt: f32 = match m {
        Mascot::Falk => 0.34,
        Mascot::Octopus => 0.16,
        _ => 0.30,
    };
    let front = top - 0.075;
    let z = front_z(m, 0.0, f64::from(front)) as f32;
    m4::mul(&m4::t(0.0, front + r * tilt.sin(), z + 0.04 + fluff(m) as f32 - r * tilt.cos()), &m4::rx(tilt))
}

/// A nightcap: brim radius, where its tip is from the brim's middle, and its
/// pompom's radius.
struct Cap {
    r: f32,
    tip: (f64, f64),
    pom: f32,
}

fn cap(m: Mascot) -> Cap {
    match m {
        Mascot::Cat => Cap { r: 0.395, tip: (-0.545, 0.545), pom: 0.094 },
        Mascot::Octopus => Cap { r: 0.385, tip: (-0.41, 0.22), pom: 0.078 },
        _ => Cap { r: 0.425, tip: (-0.42, 0.37), pom: 0.078 },
    }
}

impl Cap {
    /// The middle of the cone, 0 at the brim and 1 at the tip.
    fn at(&self, t: f64) -> V3 {
        let (x, y) = self.tip;
        [x * t.powf(1.35), y * (t * PI / 2.0).sin(), 0.20 * t]
    }
}

/// The scarf's ring: its height in front, how far its sides ride up, half
/// height, thickness, the most it is wide, the angle its knot sits at, and
/// its tail's half width and length.
struct Scarf {
    m: Mascot,
    y: f64,
    rise: f64,
    half: f64,
    thick: f64,
    wide: f64,
    knot: f64,
    end: (f32, f32),
}

fn scarf(m: Mascot) -> Scarf {
    // Below the nose and the mouth.
    let (y, rise, half, wide, knot, end) = match m {
        Mascot::Cat => (-0.345, 0.085, 0.106, 0.80, -0.30, (0.110, 0.225)),
        Mascot::Falk => (-0.37, 0.085, 0.086, 0.70, -0.48, (0.090, 0.192)),
        Mascot::Octopus => (-0.185, 0.075, 0.078, 0.56, -0.64, (0.082, 0.225)),
        Mascot::Corgi => (-0.482, 0.075, 0.085, 0.60, -0.36, (0.090, 0.168)),
    };
    Scarf { m, y, rise, half, thick: 0.08, wide, knot, end }
}

impl Scarf {
    /// The band's middle at an angle from the front, on the head's skin.
    fn at(&self, a: f64) -> V3 {
        let d = shape::head(self.m).d;
        let (dx, dz) = a.sin_cos();
        // Outside the chin and cheeks that hang over it.
        let r = (0..5u8)
            .map(|i| {
                let y = self.y + f64::from(i) * 0.04;
                (0..24).fold(1.1, |r, _| r - d([dx * r, y, dz * r]) * 0.8)
            })
            .fold(0.0, f64::max);
        let r = (r + self.thick * 0.5 + fluff(self.m) * 0.7).min((self.wide - self.thick) / dx.abs().max(1e-3));
        [dx * r, self.y + self.rise * (1.0 - dz.max(0.0)), dz * r]
    }

    /// An angle from the knot, half a turn at most.
    fn off(&self, a: f64) -> f64 {
        (a - self.knot + PI).rem_euclid(TAU) - PI
    }

    /// How full the cloth is at an angle: gathered at the knot, uneven on.
    fn full(&self, a: f64) -> f64 {
        0.90 + 0.34 * (-(self.off(a) / 0.42).powi(2)).exp() + 0.06 * (a * 3.0 + 0.6).sin()
    }
}

/// A closed skin over a grid: `f` of (0 to 1 along, an angle round it).
/// `wrap` joins its two ends as well.
fn skin(along: u32, round: u32, wrap: bool, f: impl Fn(f64, f64) -> V3) -> Mesh {
    let (rows, cols) = (along as usize + 1, round as usize + 1);
    let mut p: Vec<V3> = Vec::with_capacity(rows * cols);
    for i in 0..rows {
        let i = if wrap { i % along as usize } else { i };
        for k in 0..cols {
            p.push(f(i as f64 / f64::from(along), (k % round as usize) as f64 / f64::from(round) * TAU));
        }
    }
    let row = |i: usize| &p[i * cols..i * cols + round as usize];
    let middle = |i: usize| mul(row(i).iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / f64::from(round));
    let mut nor = Vec::with_capacity(p.len());
    let mut out = 0.0;
    for i in 0..rows {
        let (before, after) = if wrap {
            ((i + along as usize - 1) % along as usize, (i + 1) % along as usize)
        } else {
            (i.saturating_sub(1), (i + 1).min(rows - 1))
        };
        for k in 0..cols {
            let around = sub(row(i)[(k + 1) % round as usize], row(i)[(k + round as usize - 1) % round as usize]);
            let n = cross(sub(row(after)[k % round as usize], row(before)[k % round as usize]), around);
            // Where a row is one point, the way out of the shape.
            let n = if dot(n, n) < 1e-14 { None } else { Some(norm(n)) };
            if let Some(n) = n {
                out += dot(n, norm(sub(row(i)[k % round as usize], middle(i))));
            }
            nor.push(n.unwrap_or([0.0; 3]));
        }
    }
    let verts = p
        .iter()
        .zip(&nor)
        .enumerate()
        .map(|(j, (p, n))| {
            let i = j / cols;
            let n = if *n == [0.0; 3] {
                norm(sub(middle(i), middle(if i == 0 { 1 } else { i - 1 })))
            } else {
                mul(*n, f64::signum(out))
            };
            Vertex { pos: p.map(|v| v as f32), nor: n.map(|v| v as f32), ao: 1.0, ..Vertex::default() }
        })
        .collect();
    Mesh { verts, idx: shape::grid_idx(along, round, |a, b| [a, b, a + 1, a + 1, b, b + 1]) }
}

/// A circle squared off by `n` (2 is round).
fn squared(a: f64, n: f64) -> (f64, f64) {
    let (s, c) = a.sin_cos();
    let k = (s.abs().powf(n) + c.abs().powf(n)).powf(-1.0 / n);
    (c * k, s * k)
}

fn disc() -> Mesh {
    skin(14, 32, false, |t, a| {
        let (y, r) = squared(t * PI, 5.0);
        [a.sin() * r, y, a.cos() * r]
    })
}

fn wing() -> Mesh {
    skin(12, 20, false, |t, a| {
        // Narrow at the knot, full at the end, with folds running out of it.
        let end = (1.0 - ((t - 0.80).max(0.0) / 0.20).powi(3)).max(0.0).sqrt();
        let (c, s) = squared(a, 2.6);
        let fold = 1.0 - 0.30 * (1.0 - t) * (a * 3.0).cos().powi(2);
        let high = (0.30 + 0.70 * sstep(0.0, 0.85, t)) * end;
        let deep = (0.45 + 0.55 * (t * PI).sin()) * end;
        [t, s * high, c * deep * fold]
    })
}

fn crown() -> Mesh {
    skin(60, 10, true, |t, a| {
        let phi = t * TAU;
        // A straight rise to each of five points, a rounded valley between.
        let far = ((t * 5.0 + 0.5).fract() - 0.5).abs() * 2.0;
        let top = 1.0 - 0.52 * far.powf(0.9);
        let (c, s) = squared(a, 3.0);
        let y = top * (0.5 + 0.5 * s);
        let r = 1.0 + 0.13 * y + 0.065 * c;
        [phi.sin() * r, y, phi.cos() * r]
    })
}

fn cone(m: Mascot) -> Mesh {
    let cap = cap(m);
    let r0 = f64::from(cap.r);
    skin(22, 28, false, |t, a| {
        let [cx, cy, cz] = cap.at(t);
        let r = r0 * ((1.0 - t).powf(0.85) + 0.12 * t) * (1.0 + 0.05 * (t * PI).sin());
        // It folds as it falls over.
        let r = r * (1.0 + 0.05 * (t * PI).sin() * (a * 5.0 + t * 7.0).sin());
        let lean = 0.9 * t;
        let (x, z) = (a.sin() * r, a.cos() * r);
        [cx + x * lean.cos(), cy + x * lean.sin(), cz + z]
    })
}

fn band(m: Mascot) -> Mesh {
    let Anchors { hp: (x0, x1, y, top), .. } = anchors(m);
    let d = shape::head(m).d;
    let (y, top) = (unit_y(y - 3.0), unit_y(top));
    let half = f64::from(x1 - x0) / 64.0 - 1.0 / 32.0 + fluff(m);
    let pull = half - if m == Mascot::Octopus { 0.03 } else { 0.0 };
    let path = |t: f64| {
        let u = 1.0 - t;
        let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        let mut p = [half * (b3 - b0) + pull * (b2 - b1), y * (b0 + b3) + top * (b1 + b2), 0.10 + 2.5 * fluff(m) + 0.12 * (t * PI).sin()];
        for _ in 0..6 {
            let near = 0.05 + 1.7 * fluff(m) - d(p);
            if near > 0.0 {
                p = add(p, mul(grad(d, p), near));
            }
        }
        p
    };
    skin(40, 10, false, |t, a| {
        let p = path(t);
        let along = norm(sub(path((t + 0.02).min(1.0)), path((t - 0.02).max(0.0))));
        let out = norm(cross([0.0, 0.0, 1.0], along));
        let (c, s) = squared(a, 3.0);
        add(p, add(mul(out, c * 0.034), mul(cross(along, out), s * 0.062)))
    })
}

fn scarf_ring(m: Mascot) -> Mesh {
    let ring = scarf(m);
    let raw: Vec<V3> = (0..72).map(|i| ring.at(f64::from(i) / 72.0 * TAU)).collect();
    // Cloth bridges the dents between cheek and chin.
    let middle: Vec<V3> = (0..72).map(|i| mul((0..11).fold([0.0; 3], |sum, j| add(sum, raw[(i + j + 67) % 72])), 1.0 / 11.0)).collect();
    // Folds fan out from the knot and fade as they go. More points in front.
    let section = |a: f64| squared(a - 0.55 * a.sin(), 2.4);
    let shut = |t: f64, a: f64| {
        let (c, s) = section(a);
        let off = ring.off(t * TAU);
        let from = |start: f64, end: f64| sstep(start, start + 0.4, off) * (1.0 - sstep(end - 0.7, end, off));
        let folds = [
            (0.40 - 0.50 * off, from(-0.3, 1.8)),
            (-0.42 - 0.10 * off, from(-0.3, 0.9) * 0.7),
            (1.00 - 0.50 * off, from(0.8, 2.6)),
            (0.10 + 0.35 * off, from(-1.9, 0.3)),
        ];
        folds.iter().map(|(at, deep)| crease(s - at, 0.62) * deep).fold(0.0, f64::max) * sstep(0.0, 0.5, c)
    };
    creased(72, 28, true, shut, |t, a| {
        let [x, y, z] = middle[(t * 72.0).round() as usize % 72];
        let (c, s) = section(a);
        let full = ring.full(t * TAU);
        let k = 1.0 + ring.thick * full * c * (1.0 - 0.60 * shut(t, a)) / x.hypot(z);
        [x * k, y + s * ring.half * full, z * k]
    })
}

/// How deep in a crease `wide` to each side a point `off` its line is: 1 at
/// the bottom, with round shoulders.
fn crease(off: f64, wide: f64) -> f64 {
    (1.0 - off.abs() / wide).max(0.0).powi(2)
}

/// `skin`, darker where `shut` says the cloth is folded shut.
fn creased(along: u32, round: u32, wrap: bool, shut: impl Fn(f64, f64) -> f64, f: impl Fn(f64, f64) -> V3) -> Mesh {
    let mut mesh = skin(along, round, wrap, f);
    let cols = round as usize + 1;
    for (j, v) in mesh.verts.iter_mut().enumerate() {
        let (t, a) = ((j / cols) as f64 / f64::from(along), (j % cols) as f64 / f64::from(round) * TAU);
        v.ao = (1.0 - 0.65 * shut(t, a)) as f32;
    }
    mesh
}

fn knot() -> Mesh {
    let at = |t: f64, a: f64| {
        let (y, r) = squared(t * PI, 2.5);
        (y, r, a.sin() * r)
    };
    // The cloth wraps over it from the upper left to the lower right.
    let shut = |t: f64, a: f64| {
        let (y, _, x) = at(t, a);
        crease(y + 0.45 * x - 0.32, 0.48).max(crease(y + 0.60 * x + 0.42, 0.48)) * sstep(-0.1, 0.4, a.cos())
    };
    creased(20, 28, false, shut, |t, a| {
        let (y, r, x) = at(t, a);
        let k = 1.0 - 0.28 * shut(t, a);
        [x * k, y * (1.0 - 0.10 * shut(t, a)), a.cos() * r * k]
    })
}

fn tail() -> Mesh {
    let shut = |t: f64, a: f64| {
        let x = squared(a, 3.0).1;
        crease(x - 0.34 - 0.08 * t, 0.42).max(crease(x + 0.30 + 0.12 * t, 0.42)) * (1.0 - 0.55 * t) * sstep(0.0, 0.4, a.cos())
    };
    creased(18, 32, false, shut, |t, a| {
        // Gathered under the knot, wide at the hem.
        let end = (1.0 - ((t - 0.90).max(0.0) / 0.10).powi(3)).max(0.0).sqrt() * sstep(-0.1, 0.05, t);
        let (c, s) = squared(a, 3.0);
        let x = s * (0.55 + 0.45 * sstep(0.0, 0.8, t));
        let z = (c * (1.0 - 0.6 * shut(t, a)) + 0.35 * (x * 5.0 + 0.5).sin() * t) * end;
        [x * (0.3 + 0.7 * end), -t * (1.0 + 0.10 * x), z]
    })
}

/// How far a cloth hangs off the head.
const CLOTH_LIFT: f64 = 0.055;

fn bandana(m: Mascot) -> Mesh {
    let ((_, y), drop) = bandana_fit(m);
    let k = f64::from(drop) / 10.0 / 32.0;
    let y = neck_y(y);
    skin(28, 16, false, |t, a| {
        let u = t * 2.0 - 1.0;
        let x = u * 15.4 / 32.0;
        // The outline's top and bottom edge, the point rounded.
        let top = y + (2.5 - 2.0 * (1.0 - u * u)) * k + 0.02;
        let side = (u.abs().powi(2) + 0.012).sqrt();
        let low = y - (10.6 - 12.9 * side.min(1.0)) * k - 0.02;
        let w = 0.5 - 0.5 * a.cos();
        let p = top + (low.min(top) - top) * w;
        let ends = 1.0 - u.powi(4);
        // Gathers fall from the edge that goes round the neck.
        let gather = 0.012 * (u * 9.0).cos() * (1.0 - w) * ends;
        [x, p, hang(m, x, p) + (CLOTH_LIFT + fluff(m) * 0.6) * (0.1 + 0.9 * ends) + 0.022 * a.sin() * ends.max(0.2) + gather]
    })
}

/// Every mesh accessories use beside the shared small parts.
pub fn meshes() -> Vec<(MeshId, Mesh)> {
    let circle = |t: f64| [(t * TAU).cos(), (t * TAU).sin(), 0.0];
    let mut all = vec![
        (Worn::Ring, tube(circle, 0.15, 0.0, 40, 10)),
        (Worn::Disc, disc()),
        (Worn::Wing, wing()),
        (Worn::Knot, knot()),
        (Worn::Tail, tail()),
        (Worn::Crown, crown()),
    ];
    for &m in Mascot::ALL {
        all.extend([(Worn::Cone(m), cone(m)), (Worn::Band(m), band(m)), (Worn::Scarf(m), scarf_ring(m)), (Worn::Bandana(m), bandana(m))]);
    }
    all.into_iter().map(|(id, mesh)| (MeshId::Worn(id), mesh)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{CatColor, MascotLook};
    use crate::ui::cat_style::{self, Anchor, CatLook, Piece, Tone, pieces};
    use crate::ui::mascot3d::scene::{self, Geo, m4};
    use crate::ui::mascot3d::{Request, coat, shape};
    use crate::ui::robot::{CREAM, Expr, Pose, Seg};
    use std::collections::{BTreeSet, HashMap};
    use std::sync::OnceLock;

    fn each(mut check: impl FnMut(Mascot, CatAccessory)) {
        for m in Mascot::ALL {
            for a in &CatAccessory::ALL[1..] {
                check(*m, *a);
            }
        }
    }

    fn mesh(id: MeshId) -> &'static shape::Mesh {
        static ALL: OnceLock<HashMap<MeshId, shape::Mesh>> = OnceLock::new();
        &ALL.get_or_init(|| shape::small_parts().into_iter().collect())[&id]
    }

    /// The part's corners on the head.
    fn points(p: &Solid) -> impl Iterator<Item = [f32; 3]> {
        mesh(p.mesh).verts.iter().map(|v| {
            let [x, y, z, _] = m4::point(&p.local, v.pos);
            [x, y, z]
        })
    }

    fn request(mascot: Mascot, accessory: CatAccessory) -> Request {
        let look = CatLook { mascot, accessory, style: MascotLook::BuluAsli, ..CatLook::default() };
        Request { look, expr: Expr::Idle, pose: Pose::default(), unit_px: 640.0, frac: (0.0, 0.0), stage: None }
    }

    /// Left, top, right, bottom on the flat mascot's 64-unit grid, as the
    /// notch's camera sees it.
    fn seen(m: Mascot, a: CatAccessory) -> [f32; 4] {
        let req = request(m, a);
        let (w, h, origin) = scene::frame(&req);
        let vp = scene::single(&req).figures[0].cb.vp;
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in parts(m, a, &Pose3::REST).iter().flat_map(points) {
            let [x, y, _, near] = m4::point(&vp, p);
            let x = ((x / near * 0.5 + 0.5) * w as f32 + origin.0 as f32) / 10.0;
            let y = ((0.5 - y / near * 0.5) * h as f32 + origin.1 as f32) / 10.0;
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
        b
    }

    /// The flat accessory's box as painted: its curves, not their control
    /// points as in `piece_bounds`, and the glasses at the mascot's eyes.
    fn flat_box(m: Mascot, a: CatAccessory) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (anchor, piece) in pieces(m, a) {
            let lift = if anchor == Anchor::Eyes { cat_style::anchors(m).eye_lift } else { 0.0 };
            let (dots, pad) = match &piece {
                Piece::Shape { segs, edge, .. } => (on_curves(segs), edge.unwrap_or(0.0) / 2.0),
                Piece::Stroke { segs, width, .. } => (on_curves(segs), width / 2.0),
                Piece::Dot { cx, cy, r, .. } => (vec![(*cx, *cy)], *r),
                Piece::Ring { cx, cy, r, width, .. } => (vec![(*cx, *cy)], r + width / 2.0),
            };
            for (x, y) in dots {
                b = [b[0].min(x - pad), b[1].min(y + lift - pad), b[2].max(x + pad), b[3].max(y + lift + pad)];
            }
        }
        b
    }

    fn on_curves(segs: &[Seg]) -> Vec<(f32, f32)> {
        let mut out: Vec<(f32, f32)> = Vec::new();
        for seg in segs {
            let from = out.last().copied().unwrap_or_default();
            // Any segment as a cubic.
            let line = |x, y| [from, from, (x, y), (x, y)];
            let mix = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            let c = match *seg {
                Seg::Close => continue,
                Seg::Move(x, y) => [(x, y); 4],
                Seg::Line(x, y) => line(x, y),
                Seg::Quad(a, b, x, y) => [from, mix(from, (a, b), 2.0 / 3.0), mix((x, y), (a, b), 2.0 / 3.0), (x, y)],
                Seg::Cubic(a, b, c, d, x, y) => [from, (a, b), (c, d), (x, y)],
            };
            for i in 0..=16u8 {
                let t = f32::from(i) / 16.0;
                let [p, q, r] = [0, 1, 2].map(|i| mix(c[i], c[i + 1], t));
                out.push(mix(mix(p, q, t), mix(q, r, t), t));
            }
        }
        out
    }

    #[test]
    fn every_accessory_has_parts() {
        each(|m, a| assert!(!parts(m, a, &Pose3::REST).is_empty(), "{m:?} {a:?}"));
    }

    #[test]
    fn none_has_no_parts() {
        for m in Mascot::ALL {
            assert!(parts(*m, CatAccessory::None, &Pose3::REST).is_empty(), "{m:?}");
        }
    }

    #[test]
    fn its_box_matches_the_flat_one() {
        let mut off = Vec::new();
        each(|m, a| {
            let flat = flat_box(m, a);
            let got = seen(m, a);
            if flat.iter().zip(got).any(|(f, g)| (f - g).abs() > 3.0) {
                off.push(format!("{m:?} {a:?}: flat {flat:.1?}, 3D {got:.1?}"));
            }
        });
        assert!(off.is_empty(), "left, top, right, bottom:\n{}", off.join("\n"));
    }

    #[test]
    fn colours_are_the_flat_ones() {
        let rgb = |t: &Tone| match t {
            Tone::Fixed(rgb) => *rgb,
            Tone::Frame => cat_style::EYES_DARK,
        };
        each(|m, a| {
            let flat: BTreeSet<u32> = pieces(m, a)
                .iter()
                .map(|(_, p)| match p {
                    Piece::Shape { fill, .. } => rgb(fill),
                    Piece::Stroke { tone, .. } | Piece::Dot { tone, .. } | Piece::Ring { tone, .. } => rgb(tone),
                })
                .collect();
            let got: BTreeSet<u32> = parts(m, a, &Pose3::REST).iter().map(|p| p.rgb).collect();
            assert_eq!(got, flat, "{m:?} {a:?}");
        });
    }

    #[test]
    fn it_touches_the_head() {
        each(|m, a| {
            let d = shape::head(m).d;
            let near = parts(m, a, &Pose3::REST).iter().flat_map(points).map(|p| d(p.map(f64::from))).fold(f64::MAX, f64::min);
            assert!(near < 0.08, "{m:?} {a:?} hangs {near:.3} off the head");
        });
    }

    #[test]
    fn the_stages_floor_cuts_nothing() {
        let mut cut = Vec::new();
        each(|m, a| {
            let fit = stage_fit(m, a);
            let fitted = parts(m, a, &Pose3::REST).into_iter().map(|p| Solid { local: m4::mul(&fit, &p.local), ..p });
            let low = fitted.flat_map(|p| points(&p).map(|p| p[1]).collect::<Vec<_>>()).fold(f32::MAX, f32::min);
            if f64::from(low) < shape::floor(m) {
                cut.push(format!("{m:?} {a:?}: {low:.3}, the floor is at {:.3}", shape::floor(m)));
            }
        });
        assert!(cut.is_empty(), "{}", cut.join("\n"));
    }

    #[test]
    fn glasses_follow_the_eyes_and_the_cats_bow_its_ear() {
        let moved = |m, a, pose: Pose3| parts(m, a, &Pose3::REST) != parts(m, a, &pose);
        let looking = Pose3 { lx: 1.0, ..Pose3::REST };
        let sad = Pose3 { ear_l: 0.6, ear_r: 0.6, ..Pose3::REST };
        for m in Mascot::ALL {
            assert!(moved(*m, CatAccessory::Glasses, looking), "{m:?}");
            assert!(!moved(*m, CatAccessory::Crown, looking), "{m:?}");
            for a in [CatAccessory::Bow, CatAccessory::Flower] {
                assert_eq!(moved(*m, a, sad), *m == Mascot::Cat, "{m:?} {a:?}");
            }
        }
    }

    /// The lowest and highest point of the scarf's band at `x` in front.
    fn band_at(m: Mascot, x: f32) -> (f32, f32) {
        let near = mesh(MeshId::Worn(Worn::Scarf(m))).verts.iter().map(|v| v.pos).filter(|p| p[2] > 0.0 && (p[0] - x).abs() < 0.05);
        near.fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])))
    }

    #[test]
    fn the_scarf_sags_in_front_and_is_fullest_at_its_knot() {
        for m in Mascot::ALL {
            let mid = |x| (band_at(*m, x).0 + band_at(*m, x).1) / 2.0;
            let tall = |x| band_at(*m, x).1 - band_at(*m, x).0;
            let side = scarf(*m).wide as f32 * 0.8;
            for x in [-side, side] {
                assert!(mid(x) > mid(0.0) + 0.03, "{m:?}: {:.3} at {x:.2}, {:.3} in the middle", mid(x), mid(0.0));
            }
            let knot = scarf(*m).at(scarf(*m).knot)[0] as f32;
            assert!(tall(knot) > 1.2 * tall(-knot), "{m:?}: {:.3} at the knot, {:.3} across", tall(knot), tall(-knot));
        }
    }

    #[test]
    fn the_scarf_has_folds() {
        for m in Mascot::ALL {
            let verts = &mesh(MeshId::Worn(Worn::Scarf(*m))).verts;
            let deep = verts.iter().filter(|v| v.ao < 0.6).count();
            assert!(deep * 20 > verts.len(), "{m:?}: {deep} of {} points lie in a fold", verts.len());
        }
    }

    /// Left and right of each draw `keep` picks, on the stage, in units.
    fn stage_span(m: Mascot, keep: impl Fn(&scene::Draw) -> bool) -> Vec<(f32, f32)> {
        let stage = Some(crate::ui::mascot3d::Stage { w: 240, h: 240, bg: 0 });
        let fig = scene::single(&Request { stage, unit_px: 168.0, ..request(m, CatAccessory::Scarf) }).figures.remove(0);
        let span = |d: &scene::Draw, id: MeshId| {
            let at = m4::all(&[fig.cb.vp, d.part.head, d.part.local]);
            mesh(id).verts.iter().map(|v| m4::point(&at, v.pos)).fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                let x = p[0] / p[3] * 1.43;
                (lo.min(x), hi.max(x))
            })
        };
        fig.draws.iter().filter(|d| keep(d)).filter_map(|d| if let Geo::Mesh(id) = d.geo { Some(span(d, id)) } else { None }).collect()
    }

    #[test]
    fn the_paws_leave_the_scarf_and_its_tail_free_on_the_stage() {
        for m in [Mascot::Cat, Mascot::Corgi] {
            let paws = stage_span(m, |d| d.geo == Geo::Mesh(MeshId::Paw));
            let tail = stage_span(m, |d| d.geo == Geo::Mesh(MeshId::Worn(Worn::Tail)));
            let (left, right) = (paws[0].1, paws[1].0);
            assert!(right - left > 0.6, "{m:?}: {left:.2} to {right:.2} is free");
            assert!(tail[0].0 > left - 0.02 && tail[0].1 < right, "{m:?}: tail {:.2?}, free {left:.2} to {right:.2}", tail[0]);
        }
    }

    /// The flat one's mouth rises with its eyes, behind a scarf or a tie.
    #[test]
    fn the_octopus_yawns_behind_what_is_round_its_neck() {
        let bare = Request { expr: Expr::Yawn, ..request(Mascot::Octopus, CatAccessory::None) };
        let shot = scene::single(&bare);
        let fig = &shot.figures[0];
        let mouth = fig.draws.iter().find(|d| d.geo == Geo::Mesh(MeshId::Ball)).expect("a mouth");
        let y = mouth.part.local[13];
        let (y0, y1) = cat_style::anchors(Mascot::Octopus).band;
        assert!(f64::from(y) < neck_y(y0) && f64::from(y) > neck_y(y1), "{y:.3}, the band is {:.3} to {:.3}", neck_y(y0), neck_y(y1));
    }

    #[test]
    fn a_hat_lays_the_falks_crest_back() {
        let lean = |a| scene::single(&request(Mascot::Falk, a)).figures[0].cb.ear[3];
        let bare = lean(CatAccessory::None);
        for a in [CatAccessory::Nightcap, CatAccessory::Sailor] {
            assert!(lean(a) < bare - 0.3, "{a:?}");
        }
        assert_eq!(lean(CatAccessory::Crown), bare, "a crown is open");
    }

    /// Every mascot in every accessory, a row of ten per mascot.
    #[test]
    #[ignore = "writes picture sheets to target/mascot3d"]
    fn accessory_sheet() {
        use crate::ui::mascot3d::{Stage, Status, gpu, picture, status};
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        if gpu::adapter().is_err() {
            eprintln!("skipped: no hardware GPU");
            return;
        }
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
            for size in [26u32, 240] {
                let stage = (size == 240).then_some(Stage { w: 240, h: 240, bg: 0x17120F });
                let unit_px = if stage.is_some() { 480.0 / 2.856 } else { 26.0 };
                let (w, h) = if stage.is_some() { (240, 240) } else { (64, 44) };
                let mut px = [0x0F, 0x12, 0x17, 0xFF].repeat(w * 10 * h * 4);
                let mut cell = 0;
                each(|m, a| {
                    let look = CatLook { style, ..request(m, a).look };
                    let req = Request { look, unit_px, stage, ..request(m, a) };
                    let p = loop {
                        if let Some(p) = picture(&req) {
                            break p;
                        }
                        assert_ne!(status(), Status::Unsupported);
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    };
                    let (x0, y0) = (cell % 10 * w, cell / 10 * h);
                    for (j, src) in p.bgra.chunks(4).enumerate() {
                        let at = ((y0 + j / w) * w * 10 + x0 + j % w) * 4;
                        for c in 0..3 {
                            px[at + c] = src[c] + (u32::from(px[at + c]) * u32::from(255 - src[3]) / 255) as u8;
                        }
                    }
                    cell += 1;
                });
                let mut dib = Vec::with_capacity(40 + px.len());
                for v in [40, w as i32 * 10, -(h as i32) * 4, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                    dib.extend(v.to_le_bytes());
                }
                dib.extend(px);
                let name = format!("accessories-{}-{size}.png", style.name()).to_lowercase();
                let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/mascot3d").join(name);
                assert!(crate::clipboard::drag::write_png(&dib, &path), "{}", path.display());
            }
        }
    }

    #[test]
    fn the_picture_holds_the_accessory_in_its_colours() {
        let tints = |req: &Request| -> Vec<[f32; 3]> {
            scene::single(req).figures[0].draws.iter().filter(|d| matches!(d.geo, Geo::Mesh(_))).map(|d| d.part.tint).collect()
        };
        each(|m, a| {
            let bare = tints(&request(m, CatAccessory::None)).len();
            assert_eq!(tints(&request(m, a)).len(), bare + parts(m, a, &Pose3::REST).len(), "{m:?} {a:?}");
        });
        let mut black = request(Mascot::Cat, CatAccessory::Glasses);
        assert!(!tints(&black).contains(&coat::linear(CREAM)));
        black.look.color = CatColor::Black;
        assert!(tints(&black).contains(&coat::linear(CREAM)), "dark glasses would vanish on the black cat");
    }
}
