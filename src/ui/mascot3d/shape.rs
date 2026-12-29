//! The mascots' shapes: distance functions sculpted in space, turned into
//! meshes with surface nets, plus the tubes and the scattered blades (fur,
//! feathers) that go on them. Pure data, ported number for number from
//! `docs/design/maskot-3d.html` (`SHAPES`, `polygonize`, `tube`, `scatter`).
//!
//! One unit is 32 grid units of the flat mascot (its 64 grid); x is right, y
//! up, z toward the viewer. The origin is grid (32, 40).

use super::accessory::{self, Worn};
use super::figures::{self, FigureMesh, FigurePart};
use crate::theme::Mascot;

pub type V3 = [f64; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn mul(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}

pub fn norm(a: V3) -> V3 {
    let l = len(a);
    mul(a, 1.0 / if l == 0.0 { 1.0 } else { l })
}

/// The page's `sstep`: a smoothstep whose edges may be given either way round.
pub fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn smin(a: f64, b: f64, k: f64) -> f64 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

pub(super) fn smax(a: f64, b: f64, k: f64) -> f64 {
    -smin(-a, -b, k)
}

/// The page's seeded generator (mulberry32), 0 to 1.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed)
    }

    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// An ellipsoid at `c` with radii `r`.
pub(super) fn ell(p: V3, c: V3, r: V3) -> f64 {
    let q = sub(p, c);
    let k0 = len([q[0] / r[0], q[1] / r[1], q[2] / r[2]]);
    let k1 = len([q[0] / (r[0] * r[0]), q[1] / (r[1] * r[1]), q[2] / (r[2] * r[2])]);
    if k1 < 1e-6 { -r[0].min(r[1]).min(r[2]) } else { k0 * (k0 - 1.0) / k1 }
}

/// A cone from `a` (radius `r1`) to `b` (radius `r2`) with round ends.
pub(super) fn rcone(p: V3, a: V3, b: V3, r1: f64, r2: f64) -> f64 {
    let sign = |v: f64| if v == 0.0 { 0.0 } else { v.signum() };
    let ba = sub(b, a);
    let l2 = dot(ba, ba);
    let rr = r1 - r2;
    let a2 = l2 - rr * rr;
    let il2 = 1.0 / l2;
    let pa = sub(p, a);
    let y = dot(pa, ba);
    let z = y - l2;
    let q = sub(mul(pa, l2), mul(ba, y));
    let (x2, y2, z2) = (dot(q, q), y * y * l2, z * z * l2);
    let k = sign(rr) * rr * rr * x2;
    if sign(z) * a2 * z2 > k {
        return (x2 + z2).sqrt() * il2 - r2;
    }
    if sign(y) * a2 * y2 < k {
        return (x2 + y2).sqrt() * il2 - r1;
    }
    ((x2 * a2 * il2).sqrt() + y * rr) * il2 - r1
}

/// One sculpted shape: its box, the distance to it, and what a point of it
/// belongs to (left ear, right ear, inside of an ear, the folded flap).
pub struct Sculpt {
    pub lo: V3,
    pub hi: V3,
    pub d: fn(V3) -> f64,
    pub tag: fn(V3) -> [f64; 4],
}

pub(super) fn no_tag(_: V3) -> [f64; 4] {
    [0.0; 4]
}

fn cat_inner(p: V3) -> f64 {
    rcone([p[0], p[1], p[2] * 1.4], [0.445, 0.37, 0.27], [0.565, 0.76, 0.10], 0.175, 0.035)
}

fn cat_d(p: V3) -> f64 {
    let [x, y, z] = p;
    let m = [x.abs(), y, z];
    let mut d = ell(p, [0.0, 0.03, 0.0], [0.74, 0.52, 0.60]);
    d = smin(d, ell(m, [0.36, -0.13, 0.10], [0.39, 0.30, 0.45]), 0.2);
    if y > -0.05 {
        d = smin(d, rcone([m[0], y, z * 1.75], [0.425, 0.27, -0.06], [0.59, 0.90, -0.12], 0.30, 0.06), 0.12);
        d = smax(d, -cat_inner(m), 0.05);
    }
    d = smin(d, ell(m, [0.085, -0.165, 0.565], [0.125, 0.09, 0.10]), 0.08);
    smin(d, ell(p, [0.0, -0.27, 0.50], [0.11, 0.08, 0.10]), 0.08)
}

fn cat_tag(p: V3) -> [f64; 4] {
    let [x, y, z] = p;
    let e = sstep(0.24, 0.50, y) * sstep(0.12, 0.30, x.abs());
    let inner = if z > -0.05 && y > 0.18 { 1.0 - sstep(0.02, 0.07, cat_inner([x.abs(), y, z])) } else { 0.0 };
    [if x < 0.0 { e } else { 0.0 }, if x > 0.0 { e } else { 0.0 }, inner, 0.0]
}

fn corgi_inner(p: V3) -> f64 {
    let q = [p[0], p[1], p[2] * 1.4];
    rcone(q, [-0.44, 0.32, 0.26], [-0.55, 0.80, 0.12], 0.14, 0.05)
        .min(rcone(q, [0.44, 0.32, 0.26], [0.56, 0.60, 0.13], 0.14, 0.08))
}

fn corgi_flap(p: V3) -> f64 {
    rcone([p[0], p[1], (p[2] - 0.02) * 1.7], [0.62, 0.70, 0.06], [0.90, 0.47, 0.26], 0.135, 0.055)
}

fn corgi_d(p: V3) -> f64 {
    let [x, y, z] = p;
    let m = [x.abs(), y, z];
    let mut d = ell(p, [0.0, -0.05, 0.0], [0.72, 0.49, 0.56]);
    d = smin(d, ell(m, [0.40, -0.25, 0.08], [0.40, 0.33, 0.43]), 0.2);
    if y > -0.05 {
        let q = [x, y, z * 1.8];
        d = smin(d, rcone(q, [-0.43, 0.20, -0.04], [-0.56, 0.93, -0.10], 0.25, 0.085), 0.12);
        d = smin(d, rcone(q, [0.43, 0.20, -0.04], [0.60, 0.66, -0.06], 0.25, 0.14), 0.12);
        d = smax(d, -corgi_inner(p), 0.05);
        d = smin(d, corgi_flap(p), 0.05);
    }
    d = smin(d, ell(p, [0.0, -0.21, 0.50], [0.21, 0.15, 0.27]), 0.13);
    d = smin(d, ell(m, [0.10, -0.275, 0.63], [0.135, 0.105, 0.13]), 0.05);
    smin(d, ell(p, [0.0, -0.375, 0.56], [0.11, 0.07, 0.11]), 0.05)
}

fn corgi_tag(p: V3) -> [f64; 4] {
    let [x, y, z] = p;
    let e = sstep(0.20, 0.46, y) * sstep(0.10, 0.28, x.abs());
    let f = if y > 0.3 && x > 0.4 { 1.0 - sstep(0.0, 0.05, corgi_flap(p)) } else { 0.0 };
    let inner = if z > -0.05 && y > 0.14 { (1.0 - sstep(0.02, 0.07, corgi_inner(p))) * (1.0 - f) } else { 0.0 };
    [if x < 0.0 { e } else { 0.0 }, if x > 0.0 { e } else { 0.0 }, inner, f]
}

fn falk_d(p: V3) -> f64 {
    let m = [p[0].abs(), p[1], p[2]];
    let mut d = ell(p, [0.0, 0.02, 0.0], [0.68, 0.53, 0.57]);
    d = smin(d, ell(p, [0.0, -0.20, 0.02], [0.70, 0.33, 0.56]), 0.2);
    d = smin(d, ell(m, [0.455, -0.13, 0.36], [0.14, 0.13, 0.10]), 0.07);
    smin(d, ell(p, [0.0, -0.06, 0.53], [0.13, 0.09, 0.10]), 0.09)
}

fn octopus_d(p: V3) -> f64 {
    let mut d = ell(p, [0.0, 0.43, -0.05], [0.62, 0.55, 0.55]);
    d = smin(d, ell(p, [0.0, -0.02, 0.0], [0.45, 0.32, 0.42]), 0.3);
    smin(d, ell(p, [0.0, -0.37, 0.0], [0.53, 0.21, 0.50]), 0.24)
}

fn beak_d(p: V3) -> f64 {
    let d = rcone(p, [0.0, -0.085, 0.60], [0.0, -0.13, 0.70], 0.088, 0.066);
    smin(d, rcone(p, [0.0, -0.13, 0.70], [0.0, -0.225, 0.70], 0.062, 0.014), 0.04)
}

fn nose_d(p: V3) -> f64 {
    let m = [p[0].abs(), p[1], p[2]];
    smin(ell(m, [0.036, 0.014, 0.0], [0.052, 0.040, 0.05]), ell(p, [0.0, -0.022, 0.004], [0.034, 0.040, 0.045]), 0.045)
}

fn paw_d(p: V3) -> f64 {
    let m = [p[0].abs(), p[1], p[2]];
    let mut d = ell(p, [0.0; 3], [0.16, 0.13, 0.18]);
    d = smin(d, ell(m, [0.075, -0.02, 0.13], [0.062, 0.072, 0.075]), 0.03);
    smin(d, ell(p, [0.0, -0.015, 0.15], [0.058, 0.074, 0.075]), 0.03)
}

const BEAK: Sculpt = Sculpt { lo: [-0.16, -0.30, 0.42], hi: [0.16, 0.06, 0.90], d: beak_d, tag: no_tag };
const NOSE: Sculpt = Sculpt { lo: [-0.13, -0.10, -0.09], hi: [0.13, 0.09, 0.10], d: nose_d, tag: no_tag };
const PAW: Sculpt = Sculpt { lo: [-0.24, -0.20, -0.26], hi: [0.24, 0.22, 0.26], d: paw_d, tag: no_tag };

pub fn head(m: Mascot) -> Sculpt {
    match m {
        Mascot::Cat => Sculpt { lo: [-1.0, -0.62, -0.74], hi: [1.0, 1.06, 0.84], d: cat_d, tag: cat_tag },
        Mascot::Falk => Sculpt { lo: [-0.86, -0.68, -0.72], hi: [0.86, 0.72, 0.80], d: falk_d, tag: no_tag },
        Mascot::Octopus => Sculpt { lo: [-0.80, -0.62, -0.76], hi: [0.80, 1.08, 0.76], d: octopus_d, tag: no_tag },
        Mascot::Corgi => Sculpt { lo: [-1.0, -0.74, -0.74], hi: [1.12, 1.14, 0.98], d: corgi_d, tag: corgi_tag },
    }
}

/// The height the mascot sits on: the page's `floor`.
pub fn floor(m: Mascot) -> f64 {
    match m {
        Mascot::Cat => -0.44,
        Mascot::Falk => -0.53,
        Mascot::Octopus => -0.60,
        Mascot::Corgi => -0.57,
    }
}

/// The front of the head at (`x`, `y`): where an eye sits.
pub fn front_z(m: Mascot, x: f64, y: f64) -> f64 {
    let d = head(m).d;
    let mut z = 0.95;
    for _ in 0..26 {
        z -= d([x, y, z]) * 0.8;
    }
    z
}

pub fn grad(d: fn(V3) -> f64, [x, y, z]: V3) -> V3 {
    let e = 0.004;
    norm([
        d([x + e, y, z]) - d([x - e, y, z]),
        d([x, y + e, z]) - d([x, y - e, z]),
        d([x, y, z + e]) - d([x, y, z - e]),
    ])
}

/// A vertex as the graphics card reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub nor: [f32; 3],
    pub tag: [f32; 4],
    /// How open the surface is to the sky, 0 to 1.
    pub ao: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub verts: Vec<Vertex>,
    pub idx: Vec<u32>,
}

/// One hair or feather, an instance of a small strip.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blade {
    pub pos: [f32; 3],
    pub nor: [f32; 3],
    /// Where it lies down to.
    pub dir: [f32; 3],
    pub tag: [f32; 4],
    pub len: f32,
    pub wid: f32,
    pub r: f32,
    pub ao: f32,
}

/// A mesh the engine draws by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeshId {
    Head(Mascot),
    Figure(FigurePart),
    Beak,
    Nose,
    Paw,
    Ball,
    /// A cube with round edges.
    Cube,
    Smile,
    Sleep,
    /// A shut eye.
    Line,
    /// The corgi's "w".
    Mouth,
    /// A strip the shader bends along a path: (along, round).
    Arm,
    /// A finer one for a story's long arm or tail.
    Limb,
    Sucker,
    /// What only an accessory uses.
    Worn(Worn),
}

/// Suckers on the stage's eight arms: eleven pairs each.
pub const SUCKERS: u32 = 176;

/// Where each sucker sits: arm, along it, round it, size.
pub fn suckers() -> Vec<[f32; 4]> {
    let mut out = Vec::with_capacity(SUCKERS as usize);
    for arm in 0..8u8 {
        for i in 0..11u8 {
            for row in [-1.0, 1.0] {
                let i = f32::from(i);
                out.push([f32::from(arm), 0.26 + i * 0.062, 1.5708 + row * 0.42, 0.62 - i * 0.012]);
            }
        }
    }
    out
}

/// Everything one mascot adds to the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct MascotMesh {
    pub mascot: Mascot,
    pub head: Mesh,
    /// Fur or feathers, in an order where any prefix covers evenly.
    pub fur: Vec<Blade>,
    /// The falk's crest, the cat's whiskers.
    pub extra: Vec<Blade>,
    /// Its body for the stories.
    pub figure: Vec<FigureMesh>,
}

fn to32(v: V3) -> [f32; 3] {
    v.map(|c| c as f32)
}

fn to64(v: [f32; 3]) -> V3 {
    v.map(f64::from)
}

/// Surface nets: one point per cell the surface passes, then joined.
pub(super) fn polygonize(sh: &Sculpt, cell: f64) -> Mesh {
    let n = [0, 1, 2].map(|i| ((sh.hi[i] - sh.lo[i]) / cell).ceil() as usize + 1);
    let [nx, ny, nz] = n;
    let id = |i: usize, j: usize, k: usize| i + nx * (j + ny * k);
    let at = |i: f64, j: f64, k: f64| (sh.d)([sh.lo[0] + i * cell, sh.lo[1] + j * cell, sh.lo[2] + k * cell]);
    let mut field = vec![0f32; nx * ny * nz];
    // Coarse first: a block far from the surface keeps its middle's distance.
    const STEP: usize = 4;
    let skip = cell * STEP as f64 * 1.8 * 1.9;
    for k0 in (0..nz).step_by(STEP) {
        for j0 in (0..ny).step_by(STEP) {
            for i0 in (0..nx).step_by(STEP) {
                let half = STEP as f64 / 2.0;
                let c = at(i0 as f64 + half, j0 as f64 + half, k0 as f64 + half);
                for k in k0..nz.min(k0 + STEP) {
                    for j in j0..ny.min(j0 + STEP) {
                        for i in i0..nx.min(i0 + STEP) {
                            field[id(i, j, k)] =
                                if c.abs() > skip { c } else { at(i as f64, j as f64, k as f64) } as f32;
                        }
                    }
                }
            }
        }
    }
    let mut pos: Vec<V3> = Vec::new();
    let mut cell_vert = vec![u32::MAX; nx * ny * nz];
    for k in 0..nz - 1 {
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let f: [f64; 8] =
                    std::array::from_fn(|c| f64::from(field[id(i + (c & 1), j + ((c >> 1) & 1), k + (c >> 2))]));
                let inside = f.iter().filter(|v| **v < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut s, mut m) = ([0.0; 3], 0.0);
                for a in 0..8usize {
                    for axis in 0..3 {
                        let b = a | (1 << axis);
                        if b == a || (f[a] < 0.0) == (f[b] < 0.0) {
                            continue;
                        }
                        for (c, s) in s.iter_mut().enumerate() {
                            *s += ((a >> c) & 1) as f64 + if c == axis { f[a] / (f[a] - f[b]) } else { 0.0 };
                        }
                        m += 1.0;
                    }
                }
                cell_vert[id(i, j, k)] = pos.len() as u32;
                let g = [i, j, k];
                pos.push(std::array::from_fn(|c| sh.lo[c] + (g[c] as f64 + s[c] / m) * cell));
            }
        }
    }
    let mut idx = Vec::new();
    let mut quad = |a: usize, b: usize, c: usize, d: usize, flip: bool| {
        let [a, b, c, d] = [a, b, c, d].map(|i| cell_vert[i]);
        if [a, b, c, d].contains(&u32::MAX) {
            return;
        }
        idx.extend(if flip { [a, c, b, a, d, c] } else { [a, b, c, a, c, d] });
    };
    for k in 1..nz - 1 {
        for j in 1..ny - 1 {
            for i in 1..nx - 1 {
                let v = field[id(i, j, k)] < 0.0;
                if v != (field[id(i + 1, j, k)] < 0.0) {
                    quad(id(i, j - 1, k - 1), id(i, j, k - 1), id(i, j, k), id(i, j - 1, k), !v);
                }
                if v != (field[id(i, j + 1, k)] < 0.0) {
                    quad(id(i - 1, j, k - 1), id(i - 1, j, k), id(i, j, k), id(i, j, k - 1), !v);
                }
                if v != (field[id(i, j, k + 1)] < 0.0) {
                    quad(id(i - 1, j - 1, k), id(i, j - 1, k), id(i, j, k), id(i - 1, j, k), !v);
                }
            }
        }
    }
    Mesh { verts: pos.into_iter().map(|p| finish(sh, p)).collect(), idx }
}

/// Pulls a point onto the surface (one Newton step) and reads its normal, tag
/// and openness there.
fn finish(sh: &Sculpt, p: V3) -> Vertex {
    let p = sub(p, mul(grad(sh.d, p), (sh.d)(p) * 0.9));
    let nor = grad(sh.d, p);
    let mut shut = 0.0;
    for s in 1..=4 {
        let h = f64::from(s) * 0.055;
        shut += (h - (sh.d)(add(p, mul(nor, h)))).max(0.0) / h / f64::from(s);
    }
    Vertex {
        pos: to32(p),
        nor: to32(nor),
        tag: (sh.tag)(p).map(|v| v as f32),
        ao: (1.0 - shut * 0.62).clamp(0.12, 1.0) as f32,
    }
}

/// The index list of a `rows` x `cols` grid of quads, its points row by row.
pub fn grid_idx(rows: u32, cols: u32, quad: impl Fn(u32, u32) -> [u32; 6]) -> Vec<u32> {
    let mut idx = Vec::with_capacity((rows * cols * 6) as usize);
    for i in 0..rows {
        for k in 0..cols {
            let a = i * (cols + 1) + k;
            idx.extend(quad(a, a + cols + 1));
        }
    }
    idx
}

/// The page's `6.283185`.
const TURN: f64 = 6.283185;

fn sphere(nu: u32, nv: u32) -> Mesh {
    let mut verts = Vec::new();
    for j in 0..=nv {
        for i in 0..=nu {
            let a = f64::from(i) / f64::from(nu) * TURN;
            let b = f64::from(j) / f64::from(nv) * std::f64::consts::PI;
            let p = to32([b.sin() * a.sin(), b.cos(), b.sin() * a.cos()]);
            verts.push(Vertex { pos: p, nor: p, ao: 1.0, ..Vertex::default() });
        }
    }
    Mesh { verts, idx: grid_idx(nv, nu, |a, b| [a, b, a + 1, a + 1, b, b + 1]) }
}

/// The ball pushed out toward a cube, its edges still round.
fn cube() -> Mesh {
    let mut m = sphere(40, 28);
    for v in &mut m.verts {
        let p = to64(v.pos);
        let n8 = p.iter().map(|x| x.powi(10)).sum::<f64>().powf(0.1);
        v.nor = to32(norm(p.map(|x| if x == 0.0 { 0.0 } else { x.signum() } * (x / n8).abs().powi(9))));
        v.pos = to32(mul(p, 1.0 / n8));
    }
    m
}

/// A tube of radius `r` along `path` (0 to 1), its ends narrowing by `taper`.
pub fn tube(path: impl Fn(f64) -> V3, r: f64, taper: f64, seg: u32, ring: u32) -> Mesh {
    let mut verts = Vec::new();
    for i in 0..=seg {
        let t = f64::from(i) / f64::from(seg);
        let p = path(t);
        let along = norm(sub(path((t + 0.01).min(1.0)), path((t - 0.01).max(0.0))));
        let b = norm(cross(along, if along[2].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] }));
        let n = cross(b, along);
        let e = t.min(1.0 - t) * 2.0;
        let end = (1.0 - (1.0 - (e * 3.0).min(1.0)).powi(2)).max(0.0).sqrt();
        let rr = r * (1.0 - taper + taper * end);
        for k in 0..=ring {
            let a = f64::from(k) / f64::from(ring) * TURN;
            let o = add(mul(b, a.cos()), mul(n, a.sin()));
            verts.push(Vertex { pos: to32(add(p, mul(o, rr))), nor: to32(o), ao: 1.0, ..Vertex::default() });
        }
    }
    Mesh { verts, idx: grid_idx(seg, ring, |a, b| [a, a + 1, b, a + 1, b + 1, b]) }
}

/// An arc `w` to each side and `h` high: a smile, a shut eye.
fn arc(w: f64, h: f64, r: f64) -> Mesh {
    let path = |t: f64| {
        let a = (t - 0.5) * 2.0;
        [a * w, h * (1.0 - a * a) - h * 0.5, 0.0]
    };
    tube(path, r, 1.0, 26, 10)
}

/// The meshes every mascot shares, and the small parts of each.
pub fn small_parts() -> Vec<(MeshId, Mesh)> {
    let mouth = |t: f64| {
        let a = (t - 0.5) * 2.0;
        [a * 0.10, -0.030 * (a.abs() * std::f64::consts::PI).sin() + 0.004, 0.0]
    };
    let round = |t: f64| [(t * 6.2832).cos() * 0.36, (t * 6.2832).sin() * 0.36, 0.0];
    const FINE: f64 = 0.014;
    let mut all = vec![
        (MeshId::Beak, polygonize(&BEAK, FINE)),
        (MeshId::Nose, polygonize(&NOSE, FINE)),
        (MeshId::Paw, polygonize(&PAW, FINE)),
        (MeshId::Ball, sphere(28, 18)),
        (MeshId::Cube, cube()),
        (MeshId::Smile, arc(0.128, 0.135, 0.038)),
        (MeshId::Sleep, arc(0.128, -0.095, 0.038)),
        (MeshId::Line, arc(0.112, -0.020, 0.024)),
        (MeshId::Mouth, tube(mouth, 0.0135, 1.0, 30, 8)),
        (MeshId::Arm, strip(44, 14)),
        (MeshId::Limb, strip(110, 12)),
        (MeshId::Sucker, tube(round, 0.17, 0.0, 18, 8)),
    ];
    all.extend(accessory::meshes());
    all
}

/// A flat grid of (along 0 to 1, round 0 to a turn) the shader bends into an
/// arm.
fn strip(seg: u32, ring: u32) -> Mesh {
    let mut verts = Vec::new();
    for i in 0..=seg {
        for k in 0..=ring {
            let pos = to32([f64::from(i) / f64::from(seg), f64::from(k) / f64::from(ring) * TURN, 0.0]);
            verts.push(Vertex { pos, nor: [0.0, 0.0, 1.0], ao: 1.0, ..Vertex::default() });
        }
    }
    Mesh { verts, idx: grid_idx(seg, ring, |a, b| [a, b, a + 1, a + 1, b, b + 1]) }
}

/// A random point on a mesh.
pub(super) struct Spot {
    pub p: V3,
    pub n: V3,
    pub tag: [f64; 4],
    pub ao: f64,
    pub r: f64,
    pub r2: f64,
}

/// `count` points spread evenly over the mesh in a random order, so any
/// prefix is even too; only those `keep` accepts.
pub(super) fn scatter(m: &Mesh, count: usize, seed: u32, keep: impl Fn(V3) -> bool) -> Vec<Spot> {
    let mut r = Rng::new(seed);
    let mut sum = 0.0;
    let cum: Vec<f32> = m
        .idx
        .chunks(3)
        .map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| to64(m.verts[i as usize].pos));
            sum += len(cross(sub(b, a), sub(c, a))) * 0.5;
            sum as f32
        })
        .collect();
    let mut out = Vec::with_capacity(count);
    for _ in 0..count * 6 {
        if out.len() == count {
            break;
        }
        let x = r.next() * sum;
        let t = cum.partition_point(|&c| f64::from(c) < x).min(cum.len() - 1);
        let (mut u, mut v) = (r.next(), r.next());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let w = 1.0 - u - v;
        let [a, b, c] = std::array::from_fn(|i| &m.verts[m.idx[t * 3 + i] as usize]);
        let mix = |a: f32, b: f32, c: f32| f64::from(a) * w + f64::from(b) * u + f64::from(c) * v;
        let spot = Spot {
            p: std::array::from_fn(|i| mix(a.pos[i], b.pos[i], c.pos[i])),
            n: norm(std::array::from_fn(|i| mix(a.nor[i], b.nor[i], c.nor[i]))),
            tag: std::array::from_fn(|i| mix(a.tag[i], b.tag[i], c.tag[i])),
            ao: mix(a.ao, b.ao, c.ao),
            r: r.next(),
            r2: r.next(),
        };
        if keep(spot.p) {
            out.push(spot);
        }
    }
    out
}

/// Which way a blade lies at `p`: away from the face's centre `c`, combed
/// down, or up along an ear.
fn comb(p: V3, n: V3, c: V3, down: f64, up: f64) -> V3 {
    let mut d = add(norm(sub(p, c)), [0.0, -down, -0.35]);
    if up != 0.0 {
        d = add(d, [p[0].signum() * 0.25 * up, 2.2 * up, 0.0]);
    }
    norm(sub(d, mul(n, dot(d, n))))
}

pub(super) fn blade(s: &Spot, dir: V3, len: f64, wid: f64) -> Blade {
    Blade {
        pos: to32(s.p),
        nor: to32(s.n),
        dir: to32(dir),
        tag: s.tag.map(|v| v as f32),
        len: len as f32,
        wid: wid as f32,
        r: s.r as f32,
        ao: s.ao as f32,
    }
}

fn cat_fur(head: &Mesh) -> Vec<Blade> {
    scatter(head, 19000, 11, |p| p[2] < 0.0 || (p[0] * 0.9).hypot(p[1] + 0.095) > 0.055)
        .iter()
        .map(|q| {
            let [x, y, z] = q.p;
            let ear = q.tag[0].max(q.tag[1]);
            let face = if z > 0.0 { sstep(0.42, 0.08, x.hypot(y + 0.05)) } else { 0.0 };
            let cheek = sstep(0.42, 0.74, x.abs()) * sstep(0.12, -0.12, y);
            let len = (0.070 + 0.105 * cheek) * (1.0 - 0.62 * face) * (1.0 - 0.35 * ear) * (0.7 + 0.6 * q.r2)
                + 0.09 * q.tag[2] * sstep(0.62, 0.30, y);
            blade(q, comb(q.p, q.n, [0.0, -0.08, 0.55], 0.45, ear), len, 0.0205 * (1.0 - 0.35 * face))
        })
        .collect()
}

fn corgi_fur(head: &Mesh) -> Vec<Blade> {
    scatter(head, 20000, 12, |p| p[2] < 0.0 || p[0].hypot((p[1] + 0.165) * 1.1) > 0.105)
        .iter()
        .map(|q| {
            let [x, y, z] = q.p;
            let ear = q.tag[0].max(q.tag[1]);
            let face = if z > 0.0 { sstep(0.44, 0.08, x.hypot(y + 0.10)) } else { 0.0 };
            let cheek = sstep(0.34, 0.72, x.abs()) * sstep(0.10, -0.18, y);
            let len = (0.074 + 0.135 * cheek) * (1.0 - 0.66 * face) * (1.0 - 0.40 * ear) * (0.7 + 0.6 * q.r2);
            let up = ear * (1.0 - q.tag[3]);
            blade(q, comb(q.p, q.n, [0.0, -0.12, 0.60], 0.55, up), len, 0.0215 * (1.0 - 0.35 * face))
        })
        .collect()
}

fn falk_feathers(head: &Mesh) -> Vec<Blade> {
    scatter(head, 3600, 13, |p| p[2] < 0.0 || p[0].hypot(p[1] + 0.12) > 0.10)
        .iter()
        .map(|q| {
            let [x, y, z] = q.p;
            let face = if z > 0.0 { sstep(0.60, 0.12, x.hypot(y + 0.03)) } else { 0.0 };
            let len = (0.175 - 0.085 * face) * (0.85 + 0.3 * q.r2);
            blade(q, comb(q.p, q.n, [0.0, 0.0, 0.62], 0.75, 0.0), len, 0.125 - 0.062 * face)
        })
        .collect()
}

/// The crest's nine feathers: root, direction, length, width.
const CREST: [(V3, V3, f64, f64); 9] = [
    ([0.0, 0.43, 0.16], [0.02, 0.92, 0.10], 0.56, 0.15),
    ([0.02, 0.46, 0.08], [0.16, 0.98, 0.0], 0.74, 0.17),
    ([0.0, 0.47, 0.0], [0.30, 0.92, -0.10], 0.80, 0.17),
    ([0.03, 0.46, -0.08], [0.50, 0.82, -0.14], 0.70, 0.16),
    ([-0.03, 0.45, 0.12], [-0.14, 0.98, 0.04], 0.48, 0.14),
    ([-0.05, 0.45, 0.02], [-0.26, 0.94, -0.08], 0.40, 0.13),
    ([0.06, 0.44, -0.12], [0.72, 0.66, -0.2], 0.50, 0.13),
    ([0.01, 0.42, 0.22], [0.10, 0.92, 0.28], 0.34, 0.12),
    ([-0.03, 0.42, 0.20], [-0.10, 0.92, 0.30], 0.30, 0.11),
];

fn crest() -> Vec<Blade> {
    CREST
        .iter()
        .enumerate()
        .map(|(i, &(p, dir, len, wid))| {
            let d = norm(dir);
            let n = norm([-0.25 * dir[0], -0.05, 1.0]);
            Blade {
                pos: to32([p[0], p[1] - 0.03, p[2]]),
                nor: to32(norm(sub(n, mul(d, dot(n, d))))),
                dir: to32(d),
                tag: [1.0, 0.0, 0.0, 0.0],
                len: len as f32,
                wid: wid as f32,
                r: (i as f64 * 0.37).fract() as f32,
                ao: 1.0,
            }
        })
        .collect()
}

fn whiskers() -> Vec<Blade> {
    let mut out = Vec::new();
    for s in [-1.0, 1.0] {
        for i in 0..3 {
            let i = f64::from(i);
            out.push(Blade {
                pos: to32([s * 0.17, -0.155 - i * 0.035, 0.585]),
                nor: to32(norm([s * 0.25, 0.1, 1.0])),
                dir: to32(norm([s, 0.14 - i * 0.17, 0.05])),
                tag: [0.0; 4],
                len: (0.62 - i * 0.05) as f32,
                wid: 0.013,
                r: 0.5,
                ao: 1.0,
            });
        }
    }
    out
}

/// The mascot's own shapes, always the same ones.
pub fn build(m: Mascot) -> MascotMesh {
    let head = polygonize(&head(m), 0.032);
    let (fur, extra) = match m {
        Mascot::Cat => (cat_fur(&head), whiskers()),
        Mascot::Falk => (falk_feathers(&head), crest()),
        Mascot::Octopus => (Vec::new(), Vec::new()),
        Mascot::Corgi => (corgi_fur(&head), Vec::new()),
    };
    MascotMesh { mascot: m, head, fur, extra, figure: figures::build(m) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::OnceLock;

    /// Each mascot built once for every test that only looks at it.
    fn built(m: Mascot) -> &'static MascotMesh {
        static ALL: [OnceLock<MascotMesh>; 4] = [const { OnceLock::new() }; 4];
        ALL[m as usize].get_or_init(|| build(m))
    }

    fn mesh_is_closed(m: Mascot) {
        let mesh = &built(m).head;
        assert!(mesh.idx.len() > 3000, "{m:?}: {} indices", mesh.idx.len());
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        for t in mesh.idx.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let odd = edges.values().filter(|&&n| n != 2).count();
        assert_eq!(odd, 0, "{m:?}: {odd} of {} edges are not shared by two triangles", edges.len());
    }

    fn mesh_is_inside_its_box(m: Mascot) {
        for v in &built(m).head.verts {
            let far = v.pos.iter().map(|c| c * c).sum::<f32>().sqrt();
            assert!(far < 1.6, "{m:?}: {:?} is {far} from the origin", v.pos);
        }
    }

    fn normals_have_length_one(m: Mascot) {
        for v in &built(m).head.verts {
            let len = v.nor.iter().map(|c| c * c).sum::<f32>().sqrt();
            assert!((len - 1.0).abs() < 1e-3, "{m:?}: a normal of length {len}");
        }
    }

    fn building_twice_gives_the_same_mesh(m: Mascot) {
        assert!(build(m) == *built(m), "{m:?}");
    }

    macro_rules! for_each_mascot {
        ($($name:ident: $m:expr),* $(,)?) => {$(
            mod $name {
                use super::Mascot;
                #[test]
                fn mesh_is_closed() { super::mesh_is_closed($m) }
                #[test]
                fn mesh_is_inside_its_box() { super::mesh_is_inside_its_box($m) }
                #[test]
                fn normals_have_length_one() { super::normals_have_length_one($m) }
                #[test]
                fn building_twice_gives_the_same_mesh() { super::building_twice_gives_the_same_mesh($m) }
            }
        )*};
    }
    for_each_mascot!(cat: Mascot::Cat, falk: Mascot::Falk, octopus: Mascot::Octopus, corgi: Mascot::Corgi);

    #[test]
    fn furry_mascots_have_the_pages_number_of_blades() {
        let blades = |m| (built(m).fur.len(), built(m).extra.len());
        assert_eq!(blades(Mascot::Cat), (19000, 6));
        assert_eq!(blades(Mascot::Corgi), (20000, 0));
        assert_eq!(blades(Mascot::Falk), (3600, 9));
        assert_eq!(blades(Mascot::Octopus), (0, 0));
    }

    #[test]
    fn the_shapes_are_the_pages() {
        // Vertices, indices and vertex 100 of `polygonize(SHAPES[k], .032)`.
        let page = [
            (Mascot::Cat, 8794, 52752, [-0.024005776, -0.17631562, -0.5503812]),
            (Mascot::Falk, 7324, 43932, [0.116037115, -0.055981424, -0.5804922]),
            (Mascot::Octopus, 8282, 49680, [0.048026096, 0.4840373, -0.5956359]),
            (Mascot::Corgi, 9116, 54684, [-0.08742662, -0.14597537, -0.54488063]),
        ];
        for (m, verts, idx, p) in page {
            let head = &built(m).head;
            assert_eq!((head.verts.len(), head.idx.len()), (verts, idx), "{m:?}");
            let got = head.verts[100].pos;
            assert!(got.iter().zip(p).all(|(a, b): (&f32, f32)| (a - b).abs() < 1e-5), "{m:?}: {got:?}");
        }
        // The cat's first hair.
        let first = built(Mascot::Cat).fur[0].pos;
        let page = [-0.78194707, -0.09658993, 0.027048093];
        assert!(first.iter().zip(page).all(|(a, b): (&f32, f32)| (a - b).abs() < 1e-5), "{first:?}");
    }

    #[test]
    fn the_random_numbers_are_the_pages() {
        // `rng(5)` in the page.
        let mut r = Rng::new(5);
        let got = [r.next(), r.next(), r.next()];
        assert!(got.iter().zip([0.6897749109193683, 0.7727432732935995, 0.21976301027461886]).all(|(a, b)| (a - b).abs() < 1e-15), "{got:?}");
    }
}
