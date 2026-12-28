//! What one picture holds: the camera, the light, and every part of the
//! mascot with its place and material. Pure data for `gpu` to draw, ported
//! from the page's `render`.
//!
//! Matrices are 16 numbers column by column, applied to a column vector.

use super::accessory;
use super::coat::{coat, linear};
use super::figures::{self, FigurePart, falk::Bird};
use super::pose::{Eye, Pose3, pose3};
use super::shape::{self, Blade, MeshId, V3, cross, dot, norm, sstep, sub};
use super::{Request, Stage};
use crate::theme::{CatAccessory, CatColor, Mascot, MascotLook};
use crate::ui::cat_style::{CatLook, EYES_DARK};
use crate::ui::geometry::Rect;
use crate::ui::mascot::mix;
use crate::ui::play::art::corgi::{BodyPose, RumpPose};
use crate::ui::play::stories::MascotShot;
use crate::ui::robot::{CREAM, Pose};

pub type M4 = [f32; 16];

pub mod m4 {
    use super::*;

    pub const ID: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

    pub fn mul(a: &M4, b: &M4) -> M4 {
        std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[i / 4 * 4 + k]).sum())
    }

    /// The product, left to right: the last is applied first.
    pub fn all(m: &[M4]) -> M4 {
        m.iter().fold(ID, |a, b| mul(&a, b))
    }

    pub fn t(x: f32, y: f32, z: f32) -> M4 {
        [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., x, y, z, 1.]
    }

    pub fn s(x: f32, y: f32, z: f32) -> M4 {
        [x, 0., 0., 0., 0., y, 0., 0., 0., 0., z, 0., 0., 0., 0., 1.]
    }

    pub fn rx(a: f32) -> M4 {
        let (s, c) = a.sin_cos();
        [1., 0., 0., 0., 0., c, s, 0., 0., -s, c, 0., 0., 0., 0., 1.]
    }

    pub fn ry(a: f32) -> M4 {
        let (s, c) = a.sin_cos();
        [c, 0., -s, 0., 0., 1., 0., 0., s, 0., c, 0., 0., 0., 0., 1.]
    }

    pub fn rz(a: f32) -> M4 {
        let (s, c) = a.sin_cos();
        [c, s, 0., 0., -s, c, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.]
    }

    /// A lens with half height `1 / f` at distance 1; depth 0 at `n`, 1 at
    /// `fa`, as Direct3D has it.
    pub fn persp(f: f32, aspect: f32, n: f32, fa: f32) -> M4 {
        [f / aspect, 0., 0., 0., 0., f, 0., 0., 0., 0., fa / (n - fa), -1., 0., 0., fa * n / (n - fa), 0.]
    }

    pub fn look(eye: V3, at: V3) -> M4 {
        let z = norm(sub(eye, at));
        let x = norm(cross([0., 1., 0.], z));
        let y = cross(z, x);
        let c = |i: usize| [x[i] as f32, y[i] as f32, z[i] as f32, 0.];
        let [a, b, d] = [c(0), c(1), c(2)];
        let e = [-dot(x, eye) as f32, -dot(y, eye) as f32, -dot(z, eye) as f32, 1.];
        [a, b, d, e].concat().try_into().expect("16 numbers")
    }

    /// A box `half` wide each way seen from far away: depth 0 at `n`, 1 at `fa`.
    pub fn ortho(half: (f32, f32), n: f32, fa: f32) -> M4 {
        [1. / half.0, 0., 0., 0., 0., 1. / half.1, 0., 0., 0., 0., 1. / (n - fa), 0., 0., 0., n / (n - fa), 1.]
    }

    pub fn inverse(m: &M4) -> M4 {
        let mut a: [[f64; 8]; 4] =
            std::array::from_fn(|r| std::array::from_fn(|c| if c < 4 { f64::from(m[c * 4 + r]) } else { f64::from(u8::from(c - 4 == r)) }));
        for i in 0..4 {
            let p = (i..4).max_by(|&x, &y| a[x][i].abs().total_cmp(&a[y][i].abs())).unwrap_or(i);
            a.swap(i, p);
            let d = a[i][i];
            a[i] = a[i].map(|v| v / d);
            for r in (0..4).filter(|&r| r != i) {
                let f = a[r][i];
                a[r] = std::array::from_fn(|c| a[r][c] - f * a[i][c]);
            }
        }
        std::array::from_fn(|i| a[i % 4][i / 4 + 4] as f32)
    }

    pub fn point(m: &M4, p: [f32; 3]) -> [f32; 4] {
        std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
    }
}

/// `Figure` in `common.hlsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FigureCb {
    pub vp: M4,
    pub lvp: M4,
    pub ivp: M4,
    pub c: [[f32; 4]; 6],
    pub ear: [f32; 4],
    pub cam: [f32; 3],
    pub floor: f32,
    pub key_p: [f32; 3],
    pub time: f32,
    pub key_c: [f32; 3],
    pub flush: f32,
    pub rim_a: [f32; 3],
    pub small: f32,
    pub rim_b: [f32; 3],
    pub glow: f32,
    pub kind: i32,
    pub look: i32,
    pub pat: i32,
    pub wide: f32,
    pub mirror: f32,
    pub tail_l: f32,
    pub pad: [f32; 2],
}

/// `Part` in `common.hlsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartCb {
    pub head: M4,
    pub local: M4,
    /// Roughness, clear coat, light through, sheen.
    /// Of a small eye: the light it gives off.
    pub mp: [f32; 4],
    pub tint: [f32; 3],
    /// How far an eye is stretched, or a `solid` mesh stands out.
    pub pill: f32,
    pub mat: i32,
    pub part: i32,
    pub fade: f32,
    pub fur: f32,
    pub prof: f32,
    pub len_k: f32,
    pub wid_k: f32,
    /// 1 draws it in `tint` alone, a mesh without any light.
    pub solid: f32,
    pub eye_g: [f32; 4],
    pub eye_cut: f32,
    pub pad: [f32; 3],
    pub suck: [f32; 4],
}

impl PartCb {
    /// A plain part of `mat`, placed by `head`.
    pub fn of(mat: i32, head: M4, fade: f32) -> PartCb {
        PartCb {
            head,
            local: m4::ID,
            mp: [0.5, 0.0, 0.0, 0.0],
            tint: [1.0; 3],
            pill: 0.0,
            mat,
            part: 0,
            fade,
            fur: 0.0,
            prof: 0.0,
            len_k: 1.0,
            wid_k: 1.0,
            solid: 0.0,
            eye_g: [0.0; 4],
            eye_cut: 0.0,
            pad: [0.0; 3],
            suck: [0.0; 4],
        }
    }
}

/// `uMat` in `common.hlsl`.
pub mod mat {
    pub const HEAD: i32 = 0;
    pub const EYE: i32 = 1;
    pub const PAW: i32 = 3;
    pub const ARMS: i32 = 5;
    pub const SUCKERS: i32 = 6;
    pub const HARD: i32 = 7;
    pub const SCREEN: i32 = 8;
    pub const TAIL: i32 = 9;
    pub const LIMB: i32 = 10;
    pub const LIMB_SUCKERS: i32 = 11;
}

/// The points of a limb, or of six to eight arms: place and radius.
pub type Path = [[f32; 4]; 112];

/// What a draw call draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Geo {
    Mesh(MeshId),
    /// Only this share of the mascot's blades, in thousandths.
    Fur(Mascot, u32),
    /// The crest or the whiskers.
    Extra(Mascot),
    /// `Fur`, of a story's body.
    FigureFur(FigurePart, u32),
    /// The figure's own feathers (`Figure::quills`).
    Quills,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    pub geo: Geo,
    pub part: PartCb,
    pub instances: u32,
    /// Which of the figure's paths the shader bends it along.
    pub path: Option<usize>,
    /// Whether it casts a shadow.
    pub casts: bool,
}

/// One mascot or limb with its own camera and light.
#[derive(Clone, Debug)]
pub struct Figure {
    pub cb: FigureCb,
    pub paths: Vec<Path>,
    pub draws: Vec<Draw>,
    /// Feathers laid out for this frame, a wing's (`Geo::Quills`).
    pub quills: Vec<Blade>,
}

/// The Settings stage's floor: `Stage` in `stage.hlsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageCb {
    pub bg: [f32; 3],
    pub foot_r: f32,
    pub lamp_c: [f32; 3],
    pub contact_y: f32,
    pub res: [f32; 2],
    pub px: f32,
    pub aspect: f32,
}

/// One picture for the graphics card.
#[derive(Clone, Debug)]
pub struct Shot {
    pub w: u32,
    pub h: u32,
    /// Drawn this many times larger each way, then averaged.
    pub ss: u32,
    pub stage: Option<StageCb>,
    pub figures: Vec<Figure>,
    /// The mascot upside down below the stage's floor.
    pub mirror: Option<Figure>,
    pub bloom: f32,
}

/// The notch picture round a head `HEAD` dip wide whose top left is at `AT`
/// in it, in dip.
pub const BOX: (f32, f32) = (64.0, 44.0);
pub const AT: (f32, f32) = (19.0, 9.0);
pub const HEAD: f32 = 26.0;

/// The size of `req`'s picture and where its top left is from the pixel the
/// head's top left lies in.
pub fn frame(req: &Request) -> (u32, u32, (i32, i32)) {
    if let Some(stage) = req.stage {
        return (stage.w.max(1), stage.h.max(1), (0, 0));
    }
    let k = req.unit_px / HEAD;
    let along = |frac: f32, at: f32, size: f32| {
        let start = frac - at * k;
        let origin = (start + 1e-3).floor();
        ((start - origin + size * k - 1e-3).ceil().max(1.0) as u32, origin as i32)
    };
    let (w, x) = along(req.frac.0, AT.0, BOX.0);
    let (h, y) = along(req.frac.1, AT.1, BOX.1);
    (w, h, (x, y))
}

/// The two rim lights and the key light's place, near and warm.
const KEY_AT: [f32; 3] = [-0.95, 3.3, 1.55];
const CAM: [f32; 3] = [0.0, 0.16, 6.3];

fn scaled(v: [f32; 3], k: f32) -> [f32; 3] {
    v.map(|c| c * k)
}

/// The part of the figure's constants its coat and pose decide.
fn figure_cb(look: CatLook, s: &Pose3, small: bool) -> FigureCb {
    let ink = coat(look);
    let lamp = look.style == MascotLook::LampuTidur;
    let kc = if lamp { 0.42 } else { 1.0 };
    let kr = if lamp { 0.5 } else { 1.0 };
    let (key, a, b) = if small { (1.75, 1.0, 0.7) } else { (2.25, 1.5, 1.05) };
    FigureCb {
        c: ink.c.map(|rgb| {
            let [r, g, b] = linear(rgb);
            [r, g, b, 1.0]
        }),
        ear: [s.ear_l, s.ear_r, s.ear_up, s.ear_f],
        floor: shape::floor(look.mascot) as f32,
        time: s.t,
        key_c: scaled([1.0, 0.86, 0.70], key * kc),
        flush: s.flush,
        rim_a: scaled([0.62, 0.78, 1.0], a * kr),
        small: f32::from(u8::from(small)),
        rim_b: scaled([1.0, 0.55, 0.42], b * kr),
        glow: s.glow,
        kind: match look.mascot {
            Mascot::Cat => 0,
            Mascot::Falk => 1,
            Mascot::Octopus => 2,
            Mascot::Corgi => 3,
        },
        look: if lamp { 2 } else { 0 },
        pat: ink.pattern,
        ..FigureCb::default()
    }
}

/// How much bloom a picture gets.
fn bloom(look: CatLook, small: bool) -> f32 {
    match (small, look.style == MascotLook::LampuTidur) {
        (true, true) => 0.05,
        (true, false) => 0.016,
        (false, _) => 0.10,
    }
}

/// The picture `req` asks for.
pub fn single(req: &Request) -> Shot {
    let look = req.look;
    let mut s = pose3(look, req.expr, &req.pose);
    let (w, h, origin) = frame(req);
    let small = req.stage.is_none();
    if small && s.eye == Eye::Sleep {
        // Tipped and drooping as far as on the stage it would leave the notch.
        s.pitch = 0.05;
        if look.mascot != Mascot::Falk {
            s.ear_l *= 0.5;
        }
        s.ear_r *= 0.5;
    }
    let (wf, hf) = (w as f32, h as f32);
    // One unit is half the head's width.
    let span = hf * 2.0 / req.unit_px;
    let (cam, at) = if small { (CAM, 0.25) } else { ([0.0, 0.42, 6.3], 0.17) };
    let lens = m4::persp(2.0 * cam[2] / span, wf / hf, 2.0, 14.0);
    let mut vp = m4::mul(&lens, &m4::look(cam.map(f64::from), [0.0, at, 0.0]));
    if small {
        // The head's centre from the picture's, in pixels.
        let off = |frac: f32, origin: i32, size: f32| frac - origin as f32 + req.unit_px / 2.0 - size / 2.0;
        let (dx, dy) = (off(req.frac.0, origin.0, wf), off(req.frac.1, origin.1, hf));
        vp = m4::mul(&m4::t(2.0 * dx / wf, -2.0 * dy / hf, 0.0), &vp);
    }
    let key = KEY_AT.map(f64::from);
    let mut cb = figure_cb(look, &s, small);
    cb.vp = vp;
    cb.ivp = m4::inverse(&vp);
    cb.lvp = m4::mul(&m4::persp(1.0 / 0.26f32.tan(), 1.0, 1.4, 6.5), &m4::look(key, [0.0, 0.05, 0.0]));
    cb.cam = cam;
    cb.key_p = KEY_AT;
    let dens = if small { 0.12 } else { (wf.min(hf) / 520.0).clamp(0.62, 1.0) };
    let figure = |mirror: f32, dens: f32| {
        let mut fig = Figure { cb: FigureCb { mirror, ..cb }, paths: Vec::new(), draws: Vec::new(), quills: Vec::new() };
        mascot(&mut fig, look, &s, &m4::ID, 1.0, dens, 2.0 / req.unit_px);
        if small {
            rim(&mut fig, look, 0.0, 2.0 / req.unit_px);
        }
        fig
    };
    // A stage as small as Settings' would be all jagged edges.
    let ss = if small { 4 } else { (240.0 / hf).ceil().clamp(1.0, 3.0) as u32 };
    Shot {
        w,
        h,
        ss,
        stage: req.stage.map(|stage| stage_cb(look, &s, stage, ss, &cb)),
        figures: vec![figure(0.0, dens)],
        mirror: req.stage.map(|_| figure(1.0, dens * 0.35)),
        bloom: bloom(look, small),
    }
}

fn stage_cb(look: CatLook, s: &Pose3, stage: Stage, ss: u32, cb: &FigureCb) -> StageCb {
    let (w, h) = (stage.w as f32, stage.h as f32);
    let foot = m4::point(&cb.vp, [0.0, cb.floor, 0.45]);
    let [r, g, b, _] = cb.c[0];
    StageCb {
        bg: linear(stage.bg),
        foot_r: if look.mascot == Mascot::Octopus { 0.95 } else { 0.72 },
        lamp_c: if cb.look == 2 { scaled([r, g, b], 0.85 * s.glow) } else { scaled([1.0, 0.1, 0.1], s.flush * 0.12) },
        contact_y: 0.5 - 0.5 * foot[1] / foot[3],
        // In the pixels it is drawn in, before they are averaged.
        res: [w * ss as f32, h * ss as f32],
        px: 3.4 / h + 0.002,
        aspect: h / w,
    }
}

/// Where a mascot's eyes sit and how large they are, on the stage.
struct Eyes {
    x: f32,
    y: f32,
    rx: f32,
    h: f32,
}

fn eyes(m: Mascot) -> Eyes {
    let (x, y, rx, h) = match m {
        Mascot::Cat => (0.255, 0.005, 0.098, 0.86),
        Mascot::Corgi => (0.250, 0.030, 0.095, 0.80),
        Mascot::Falk => (0.262, 0.030, 0.096, 0.78),
        Mascot::Octopus => (0.250, 0.105, 0.100, 0.80),
    };
    Eyes { x, y, rx, h }
}

/// Eyes fitted to the pixel grid at notch size, as type is hinted: 3 x 5 px
/// in a 26 px head, 2 px off its middle. `px` is a pixel in units.
fn small_eyes(m: Mascot, px: f32) -> Eyes {
    // The camera makes what lies on the face this much larger.
    const NEAR: f32 = 1.10;
    let k = 2.0 / px / HEAD;
    let wide = (3.0 * k).round().max(2.0);
    let gap = (2.0 * k - 0.01).round().max(1.0);
    Eyes {
        x: (gap + wide / 2.0) * px / NEAR,
        y: (eyes(m).y / px).round() * px / NEAR,
        rx: wide / 2.0 * px / NEAR,
        h: 0.667,
    }
}

const DARK: [f32; 3] = [0.012, 0.010, 0.010];

/// The Black cat's flat `AMBER` and `RIM`, and the island's fill, as light
/// that `look` in `post.hlsl` turns into those colours.
const AMBER_LIGHT: [f32; 3] = [0.712, 0.331, 0.077];
const RIM_LIGHT: [f32; 3] = [0.192, 0.155, 0.336];
const ISLAND_LIGHT: [f32; 3] = [0.021, 0.012, 0.005];

/// The cat whose near-black fur hides its eyes and edges on the island.
fn black_fur(look: CatLook) -> bool {
    look.style == MascotLook::BuluAsli && look.mascot == Mascot::Cat && look.color == CatColor::Black
}

/// Adds the Black cat's rim, as wide as the flat one's and at least a pixel
/// (`px` units): every skin again, larger, with only its far side showing.
/// `dk` deep in the dark.
fn rim(fig: &mut Figure, look: CatLook, dk: f32, px: f32) {
    /// Past the skin, in units: most of the fur, and the rim.
    const FUR: f32 = 0.06;
    const WIDE: f32 = 0.05;
    if !black_fur(look) {
        return;
    }
    let tint = mix3(RIM_LIGHT, ISLAND_LIGHT, 0.9 * dk.clamp(0.0, 1.0));
    let skins = fig.draws.iter().filter_map(|d| {
        let fur = match d.geo {
            Geo::Mesh(MeshId::Head(_) | MeshId::Figure(_) | MeshId::Limb) => FUR,
            Geo::Mesh(MeshId::Paw) => 0.0,
            _ => return None,
        };
        Some(Draw { part: PartCb { solid: 1.0, tint, pill: fur + WIDE.max(px), ..d.part }, casts: false, ..d.clone() })
    });
    let rims: Vec<Draw> = skins.collect();
    fig.draws.extend(rims);
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Adds the mascot's head and all that hangs on it to `fig`, placed by
/// `world`. `dens` is the share of its fur, `px` a pixel in units.
#[allow(clippy::too_many_arguments)]
fn mascot(fig: &mut Figure, look: CatLook, s: &Pose3, world: &M4, fade: f32, dens: f32, px: f32) {
    let m = look.mascot;
    let small = fig.cb.small > 0.5;
    let floor = fig.cb.floor;
    let fur = look.style == MascotLook::BuluAsli && m != Mascot::Octopus;
    let ink = coat(look);
    let c = ink.c.map(linear);
    let head = m4::all(&[
        *world,
        m4::t(s.x, s.y + floor, 0.0),
        m4::rz(s.roll),
        m4::s(s.sx, s.sy, s.sx),
        m4::t(0.0, -floor, 0.0),
        m4::ry(s.yaw),
        m4::rx(s.pitch),
    ]);
    let base = PartCb {
        head,
        local: m4::ID,
        mp: [0.5, 0.0, 0.0, 0.0],
        tint: [1.0; 3],
        pill: 0.0,
        mat: mat::HEAD,
        part: 0,
        fade,
        fur: if fur && m != Mascot::Falk { 1.0 } else { 0.0 },
        prof: 0.0,
        len_k: 1.0,
        wid_k: 1.0,
        solid: 0.0,
        eye_g: [0.0; 4],
        eye_cut: 0.0,
        pad: [0.0; 3],
        suck: [0.0; 4],
    };
    fig.cb.ear[3] -= accessory::crest_back(m, look.accessory);
    let arms = (m == Mascot::Octopus && !s.bare).then(|| {
        fig.paths.push(sitting_arms(s, small));
        fig.paths.len() - 1
    });
    let mut add = |geo: Geo, part: PartCb, instances: u32, path: Option<usize>, casts: bool| {
        fig.draws.push(Draw { geo, part, instances, path, casts });
    };
    let one = |id: MeshId, mat: i32, tint: [f32; 3], mp: [f32; 4], local: M4| {
        (Geo::Mesh(id), PartCb { mat, tint, mp, local, ..base }, 1, None, true)
    };
    let mut put = |d: (Geo, PartCb, u32, Option<usize>, bool)| add(d.0, d.1, d.2, d.3, d.4);

    let skull = if m == Mascot::Octopus && s.bare { MeshId::Figure(FigurePart::Mantle) } else { MeshId::Head(m) };
    put((Geo::Mesh(skull), base, 1, None, true));
    if arms.is_some() {
        put((Geo::Mesh(MeshId::Arm), PartCb { mat: mat::ARMS, ..base }, if small { 6 } else { 8 }, arms, true));
        if !small {
            put((Geo::Mesh(MeshId::Sucker), PartCb { mat: mat::SUCKERS, ..base }, shape::SUCKERS, arms, false));
        }
    }
    if m == Mascot::Falk {
        let open = m4::all(&[m4::t(0.0, -0.08, 0.6), m4::rx(-s.beak * 0.28), m4::t(0.0, 0.08, -0.6)]);
        put(one(MeshId::Beak, mat::HARD, linear(0xD98F86), [0.32, 0.8, 0.5, 0.1], open));
        if s.beak > 0.02 {
            let lower = m4::mul(&m4::t(0.0, -0.175 - s.beak * 0.035, 0.640), &m4::s(0.055, 0.028 + s.beak * 0.02, 0.055));
            put(one(MeshId::Ball, mat::HARD, linear(0xA85A58), [0.32, 0.8, 0.5, 0.1], lower));
        }
    }
    let (sx, sy) = (s.lx * 0.02, s.ly * 0.015);
    let corgi = m == Mascot::Corgi;
    let black = ink.pattern == 3;
    let paw_rgb = if corgi {
        c[1]
    } else if black {
        scaled(c[1], 0.9)
    } else {
        mix3(c[0], c[1], 0.85)
    };
    // The body lights what lies on it.
    let lamp = look.style == MascotLook::LampuTidur;
    let near = if lamp { scaled(c[0], 0.6 * s.glow) } else { [0.0; 3] };
    let fit = if small { m4::ID } else { accessory::stage_fit(m, look.accessory) };
    for w in accessory::parts(m, look.accessory, s) {
        // Espresso frames would vanish on the black cat.
        let rgb = if black && w.rgb == EYES_DARK { CREAM } else { w.rgb };
        let rgb = linear(rgb);
        let tint = std::array::from_fn(|i| rgb[i] * (1.0 + near[i]));
        let (geo, part, n, path, _) = one(w.mesh, mat::HARD, tint, w.material.mp(), m4::mul(&fit, &w.local));
        // A frame's thin shadow breaks into specks on fur.
        put((geo, part, n, path, look.accessory != CatAccessory::Glasses));
    }
    if corgi || m == Mascot::Cat {
        let (at, size, rgb) = if corgi {
            ([0.0, -0.165, 0.775], [0.92, 0.88, 0.95], 0x2A1B15)
        } else {
            ([0.0, -0.095, 0.655], [0.54, 0.52, 0.60], if black { 0x8A6478 } else { 0xD9685C })
        };
        let place = m4::mul(&m4::t(at[0] + sx, at[1] + sy, at[2]), &m4::s(size[0], size[1], size[2]));
        put(one(MeshId::Nose, mat::HARD, linear(rgb), [0.28, 1.0, 0.2, 0.0], place));
        if corgi {
            if s.mouth <= 0.0 {
                put(one(MeshId::Mouth, mat::HARD, linear(0x4A2A20), [0.5, 0.3, 0.3, 0.0], m4::t(sx, -0.300 + sy, 0.752)));
            }
            if s.tongue > 0.02 {
                let place = m4::all(&[
                    m4::t(sx, -0.335 - 0.055 * s.tongue + sy, 0.700),
                    m4::rx(0.25),
                    m4::s(0.062, 0.085 * s.tongue, 0.030),
                ]);
                put(one(MeshId::Ball, mat::HARD, linear(0xF07A8C), [0.35, 0.7, 0.8, 0.0], place));
            }
        }
        let (aside, forward) = if small { (0.0, 0.0) } else { accessory::paw_room(look.accessory) };
        for side in [-1.0, 1.0] {
            let up = if side > 0.0 { s.wave } else { 0.0 };
            if small && up <= 0.05 {
                continue;
            }
            let tap = if s.dance > 0.0 { (s.t * 5.2 + side * 1.57).sin().max(0.0) * 0.06 } else { 0.0 };
            let place = m4::all(&[
                m4::t(
                    side * (0.30 + aside + up * 0.42),
                    floor + 0.105 + up * 0.30 + tap,
                    0.47 + forward + up * if small { 0.30 } else { 0.05 },
                ),
                m4::rz(-up * 0.35 * side + up * s.swing * 0.25),
                m4::rx(-up * 0.95),
            ]);
            put(one(MeshId::Paw, mat::PAW, paw_rgb, [0.5, 0.0, 0.0, up * 0.30], place));
        }
    }
    if s.mouth > 0.0 {
        let y = match m {
            Mascot::Corgi => -0.36,
            // Up with its eyes, behind what it wears round its neck.
            Mascot::Octopus => -0.15,
            _ => -0.30,
        } + sy;
        let z = shape::front_z(m, f64::from(sx), f64::from(y)) as f32;
        let place = m4::mul(&m4::t(sx, y, z), &m4::s(0.075, 0.075 * s.mouth, 0.05));
        put(one(MeshId::Ball, mat::HARD, DARK, [0.25, 0.9, 0.0, 0.0], place));
    }
    if let Some(tap) = s.tap {
        // The laptop and the paws stay put while the head tips.
        let desk = m4::all(&[m4::t(-1.21, -0.455, 0.30), m4::ry(-0.50)]);
        let lid = m4::all(&[desk, m4::t(-0.47, 0.02, 0.0), m4::rz(0.16)]);
        let mut go = |id: MeshId, mat: i32, tint: [f32; 3], mp: [f32; 4], at: M4| {
            put((Geo::Mesh(id), PartCb { head: *world, local: at, fur: 0.0, mat, tint, mp, ..base }, 1, None, true));
        };
        let cube = |m: &M4, at: [f32; 3], size: [f32; 3]| {
            m4::all(&[*m, m4::t(at[0], at[1], at[2]), m4::s(size[0], size[1], size[2])])
        };
        go(MeshId::Cube, mat::HARD, linear(0x8F857C), [0.42, 0.3, 0.0, 0.0], cube(&desk, [0.0; 3], [0.52, 0.048, 0.34]));
        go(MeshId::Cube, mat::HARD, linear(0x4A423C), [0.4, 0.4, 0.0, 0.0], cube(&lid, [0.0, 0.40, 0.0], [0.030, 0.40, 0.34]));
        go(MeshId::Cube, mat::SCREEN, linear(0x9CC8E8), [0.3, 0.0, 0.0, 0.75], cube(&lid, [0.026, 0.41, 0.0], [0.012, 0.345, 0.295]));
        go(MeshId::Cube, mat::HARD, linear(0x5D554E), [0.6, 0.0, 0.0, 0.0], cube(&desk, [0.02, 0.045, 0.0], [0.36, 0.010, 0.27]));
        if m != Mascot::Octopus {
            for (i, x) in [-0.95, -0.68].into_iter().enumerate() {
                let at = [x, -0.345 + tap[i] / 32.0, 0.56];
                let (id, rgb, size) = if m == Mascot::Falk {
                    (MeshId::Ball, c[0], [0.135, 0.085, 0.13])
                } else {
                    (MeshId::Paw, paw_rgb, [0.56, 0.5, 0.56])
                };
                go(id, mat::PAW, rgb, [0.6, 0.0, 0.0, 0.0], cube(&m4::ID, at, size));
            }
        }
    }

    let e = if small { small_eyes(m, px) } else { eyes(m) };
    let eye_k = if small { 1.12 } else { 1.0 };
    let ek = e.rx * eye_k;
    let d = shape::head(m).d;
    let amber = small && black_fur(look);
    let shut = s.open < 0.12 && !matches!(s.eye, Eye::Smile | Eye::Sleep);
    for side in [-1.0, 1.0] {
        let (x, y) = (f64::from(side * e.x + s.lx * 0.075), f64::from(e.y + s.ly * 0.055 + s.eye_dy));
        let z = shape::front_z(m, x, y);
        let n = shape::grad(d, [x, y, z]);
        let on = m4::all(&[
            m4::t((x - n[0] * 0.012) as f32, (y - n[1] * 0.012) as f32, (z - n[2] * 0.012) as f32),
            m4::ry((n[0].atan2(n[2]) * 0.8) as f32),
            m4::rx((-n[1].clamp(-1.0, 1.0).asin() * 0.7) as f32),
        ]);
        let arc = match s.eye {
            _ if shut => Some((MeshId::Line, if amber { 1.8 } else { 1.0 })),
            Eye::Smile => Some((MeshId::Smile, 0.55 + 0.45 * s.open)),
            Eye::Sleep => Some((MeshId::Sleep, if small { 1.5 } else { 1.0 })),
            _ => None,
        };
        if let Some((id, tall)) = arc {
            let place = m4::all(&[on, m4::t(0.0, 0.0, 0.018), m4::s(eye_k, eye_k * tall, if small { 1.4 } else { 1.0 })]);
            let (geo, part, n, path, casts) = one(id, mat::HARD, if amber { AMBER_LIGHT } else { DARK }, [0.25, 0.9, 0.0, 0.0], place);
            put((geo, PartCb { solid: f32::from(u8::from(amber)), ..part }, n, path, casts));
            continue;
        }
        let (size, pill) = match s.eye {
            Eye::Round => ([ek * 1.38, ek * 1.38, ek * 0.7], 0.12),
            Eye::Low => ([ek, ek, ek * 0.62], 0.10),
            _ => ([ek, ek, ek * 0.62], e.h),
        };
        let place = m4::mul(&on, &m4::s(size[0], size[1] * s.open.clamp(0.14, 1.05), size[2]));
        let iris = scaled(linear(ink.iris), s.glow);
        let [r, g, b] = if amber { AMBER_LIGHT } else { [0.0; 3] };
        let (geo, part, n, path, casts) = one(MeshId::Ball, mat::EYE, iris, [r, g, b, 0.0], place);
        put((geo, PartCb { pill, ..part }, n, path, casts));
    }

    // Fur is pushed aside under an open eye.
    let (cut, wider) = match s.eye {
        _ if shut => (0.0, 1.06),
        Eye::Smile | Eye::Sleep => (0.0, 1.06),
        Eye::Round => (1.12, 1.42),
        Eye::Low => (1.1, 1.06),
        Eye::Pill => (1.0 + e.h, 1.06),
    };
    let strand = PartCb { fur: 0.0, eye_g: [e.x, e.y + s.ly * 0.055 + s.eye_dy, -s.lx * 0.075, ek * wider], eye_cut: cut, ..base };
    if m == Mascot::Falk {
        let crest = PartCb { prof: 2.0, wid_k: if small { 1.25 } else { 1.0 }, ..strand };
        put((Geo::Extra(m), crest, 1, None, true));
    }
    if fur {
        let falk = m == Mascot::Falk;
        let share = if falk { dens.max(if small { 0.5 } else { 1.0 }) } else { dens };
        let part = PartCb {
            prof: if falk { 1.0 } else { 0.0 },
            len_k: if small { 0.85 } else { 1.0 },
            wid_k: if small { 2.2 } else { 1.0 / dens.clamp(0.25, 1.0).sqrt() },
            ..strand
        };
        put((Geo::Fur(m, (share * 1000.0).round() as u32), part, 1, None, false));
    }
    if m == Mascot::Cat && !small {
        let tint = if black { [0.55, 0.5, 0.62] } else { [1.0, 0.95, 0.88] };
        put((Geo::Extra(m), PartCb { solid: 1.0, tint, ..strand }, 1, None, false));
    }
}

/// The octopus's arms sitting: 14 points each, six at notch size and eight on
/// the stage.
fn sitting_arms(s: &Pose3, small: bool) -> Path {
    const STAGE: [f64; 8] = [6., 40., 76., -34., 174., 140., 104., 214.];
    const NOTCH: [f64; 8] = [2., 36., 66., 178., 144., 114., 214., -34.];
    let mut out = [[0f32; 4]; 112];
    let floor = shape::floor(Mascot::Octopus);
    let [t, dance, wave_up, swing] = [s.t, s.dance, s.wave, s.swing].map(f64::from);
    let bend = |p: [f64; 3], u: f64| (1.0 - u).powi(2) * p[0] + 2.0 * u * (1.0 - u) * p[1] + u * u * p[2];
    for (a, deg) in (if small { NOTCH } else { STAGE }).into_iter().enumerate() {
        let points = &mut out[a * 14..a * 14 + 14];
        let af = a as f64;
        if let (Some(tap), 3 | 4) = (s.tap, a) {
            // The two arms that type.
            let i = a - 3;
            let far = i == 0;
            let end = [if far { -0.98 } else { -0.72 }, if far { -0.385 } else { -0.43 } + f64::from(tap[i]) / 32.0, if far { 0.40 } else { 0.70 }];
            let ctrl = [-0.60, if far { -0.24 } else { -0.40 }, if far { 0.38 } else { 0.66 }];
            for (j, p) in points.iter_mut().enumerate() {
                let u = j as f64 / 13.0;
                let at = |n: usize| bend([[-0.2, -0.24, 0.22][n], ctrl[n], end[n]], u) as f32;
                *p = [at(0), at(1), at(2), (0.105 * (1.0 - u).powf(0.7) + 0.036) as f32];
            }
            continue;
        }
        if a == 0 && small && wave_up > 0.5 {
            // The arm that greets.
            let end = [0.80 + swing * 0.045, 0.30 - swing * 0.10];
            for (j, p) in points.iter_mut().enumerate() {
                let j = j as f64;
                let (u, q) = ((j / 9.0).min(1.0), (j - 9.0).max(0.0) / 4.0 * 3.6);
                let x = bend([0.24, 0.98, end[0]], u) + 0.10 * q.sin();
                let y = bend([-0.24, -0.42, end[1]], u) + 0.10 * (1.0 - q.cos());
                *p = [x as f32, y as f32, 0.30, (0.125 * (1.0 - j / 13.0).powf(0.7) + 0.036) as f32];
            }
            continue;
        }
        let side = if deg.to_radians().cos() >= 0.0 { 1.0 } else { -1.0 };
        let sway = (t * 1.1 + af * 1.7).sin() * 0.05 + dance * (t * 5.2 + af * 1.4).sin() * 0.22;
        let wave = if a == 0 { wave_up } else { 0.0 };
        let phi = (deg + (sway * 40.0 - wave * 6.0) * side).to_radians();
        let (dz, dx) = phi.sin_cos();
        let curl = f64::from(s.curl) * (0.9 + 0.2 * (af * 2.3).sin());
        let mut p = [dx * 0.24, -0.24, dz * 0.24];
        for (i, out) in points.iter_mut().enumerate() {
            let u = i as f64 / 13.0;
            let r = 0.130 * (1.0 - u).powf(0.85) + 0.030;
            p[1] = p[1].max(floor + r);
            *out = [p[0] as f32, p[1] as f32, p[2] as f32, r as f32];
            let mut th = -1.15
                + 1.15 * sstep(0.0, 0.42, u)
                + ((u - 0.46).max(0.0) / 0.54).powf(1.15) * curl * 4.1
                + dance * 0.35 * (t * 5.2 + af * 1.4).sin().max(0.0) * u;
            th += wave * (1.9 * sstep(0.02, 0.35, u) - 1.2 * sstep(0.5, 1.0, u) + 0.45 * swing * u);
            let ds = 1.18 / 13.0 * (1.0 - 0.30 * u);
            p = [p[0] + dx * th.cos() * ds, p[1] + th.sin() * ds, p[2] + dz * th.cos() * ds];
        }
    }
    out
}

// ---- Stories ----

/// Something a story draws, placed by `world` from its own space into the
/// story's: units of half a slot head (13 dip), y up, the window's top left
/// at the origin (`place`).
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub piece: Piece,
    pub world: M4,
    pub alpha: f32,
}

/// The corgi's and the bird's bodies come with their stories.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// The head with the shot's face, its grid (32, 40) at the origin. The
    /// shot's own place, turn and scale are `Item::world`'s.
    Head { shot: MascotShot },
    /// A long limb along a path in window dip, `width` across at each point.
    Limb { path: Vec<(f32, f32)>, width: Vec<f32>, kind: LimbKind },
    /// The seated cat without its head and tail, on the head's own grid.
    /// `dk` is how deep in the island's dark it is (`CatPose::dk`).
    CatBody { dk: f32 },
    /// One small paw, its middle at the origin.
    CatPaw,
    /// The corgi from the side without its head, on the head's own grid,
    /// turned to `face` (1 right, -1 left) behind it.
    CorgiBody { pose: BodyPose, face: f32 },
    /// Its rump from behind, the top of its back at the origin.
    CorgiRump { pose: RumpPose },
    /// A piece of the falk below its head, in dip from between its feet.
    Bird(Bird),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LimbKind {
    /// The cat's tail, `dk` deep in the dark, behind its body or `over` its
    /// face.
    Tail { dk: f32, over: bool },
    /// An octopus arm; its suckers are on `side` of the path.
    Arm { side: i8, flush: f32 },
}

/// The pictures of one story frame, each of a rectangle of the window (dip),
/// drawn with one shadow pass for all.
#[derive(Clone, Debug, PartialEq)]
pub struct Shotlist {
    pub pictures: Vec<(Rect, Vec<Item>)>,
    pub look: CatLook,
    pub px_per_dip: f32,
    /// Two samples each way per pixel in place of four.
    pub half: bool,
}

/// Dip per unit in a story.
const UNIT: f32 = HEAD / 2.0;

/// A place in the window (dip), turned clockwise and scaled, as `Item::world`.
pub fn place(at: (f32, f32), rot_deg: f32, scale: (f32, f32)) -> M4 {
    m4::all(&[
        m4::t(at.0 / UNIT, -at.1 / UNIT, 0.0),
        m4::rz(-rot_deg.to_radians()),
        m4::s(scale.0, scale.1, scale.0),
    ])
}

/// Every picture of `list`, lit as one scene.
pub fn story(list: &Shotlist) -> Vec<Shot> {
    let key = norm(KEY_AT.map(f64::from));
    let lvp = sunlight(list, key);
    list.pictures
        .iter()
        .map(|(rect, items)| {
            let (w, h) = ((rect.w * list.px_per_dip).round().max(1.0), (rect.h * list.px_per_dip).round().max(1.0));
            let figures = items.iter().map(|item| story_figure(list, rect, item, &lvp, key)).collect();
            Shot {
                w: w as u32,
                h: h as u32,
                ss: if list.half { 2 } else { 4 },
                stage: None,
                figures,
                mirror: None,
                bloom: bloom(list.look, true),
            }
        })
        .collect()
}

/// The key light from far away, over everything the pictures show.
fn sunlight(list: &Shotlist, key: V3) -> M4 {
    let view = m4::look(key, [0.0; 3]);
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for (r, _) in &list.pictures {
        for x in [r.x, r.x + r.w] {
            for y in [r.y, r.y + r.h] {
                for z in [-1.0, 1.0] {
                    let p = m4::point(&view, [x / UNIT, -y / UNIT, z]);
                    for i in 0..3 {
                        lo[i] = lo[i].min(p[i]);
                        hi[i] = hi[i].max(p[i]);
                    }
                }
            }
        }
    }
    let mid = |i: usize| (lo[i] + hi[i]) / 2.0;
    let half = |i: usize| (hi[i] - lo[i]) / 2.0;
    m4::all(&[m4::ortho((half(0), half(1)), -hi[2], -lo[2]), m4::t(-mid(0), -mid(1), 0.0), view])
}

fn story_figure(list: &Shotlist, rect: &Rect, item: &Item, lvp: &M4, key: V3) -> Figure {
    let (hw, hh) = (rect.w / 2.0 / UNIT, rect.h / 2.0 / UNIT);
    let middle = [(rect.x + rect.w / 2.0) / UNIT, -(rect.y + rect.h / 2.0) / UNIT];
    // The notch picture's own camera, so a head looks as it does in its slot.
    let lens = m4::persp(CAM[2] / hh, hw / hh, 2.0, 14.0);
    let view = m4::look(CAM.map(f64::from), [0.0, 0.25, 0.0]);
    let px = 1.0 / (UNIT * list.px_per_dip);
    // Seen from in front of itself, wherever it is in the picture. The
    // camera's middle is `0.25` above the head's.
    let in_front = |s: &Pose3| {
        let at = [item.world[12], item.world[13], item.world[14]];
        let mut cb = figure_cb(list.look, s, true);
        cb.vp = m4::all(&[
            m4::t((at[0] - middle[0]) / hw, (at[1] + 0.25 - middle[1]) / hh, 0.0),
            lens,
            view,
            m4::t(-at[0], -at[1], -at[2]),
        ]);
        cb.cam = std::array::from_fn(|i| CAM[i] + at[i]);
        cb.key_p = std::array::from_fn(|i| KEY_AT[i] + at[i]);
        Figure { cb, paths: Vec::new(), draws: Vec::new(), quills: Vec::new() }
    };
    // Seen straight on, as a limb is, so its paws are where the flat ones are.
    let straight_on = || {
        let depth = |z: f32| {
            let p = m4::point(&lens, [0.0, 0.0, z - CAM[2]]);
            p[2] / p[3]
        };
        let mut cb = figure_cb(list.look, &Pose3::REST, true);
        cb.vp = m4::mul(
            &m4::t(-middle[0] / hw, -middle[1] / hh, depth(0.0)),
            &m4::s(1.0 / hw, 1.0 / hh, (depth(0.3) - depth(-0.3)) / 0.6),
        );
        cb.cam = [middle[0], middle[1], 60.0];
        cb.key_p = std::array::from_fn(|i| key[i] as f32 * 60.0 + [middle[0], middle[1], 0.0][i]);
        Figure { cb, paths: Vec::new(), draws: Vec::new(), quills: Vec::new() }
    };
    let mut fig = match &item.piece {
        Piece::CorgiBody { pose, face } => {
            let mut fig = straight_on();
            figures::corgi::body(&mut fig, list.look, item, pose, *face);
            fig
        }
        Piece::CorgiRump { pose } => {
            let mut fig = straight_on();
            figures::corgi::rump(&mut fig, list.look, item, pose);
            fig
        }
        Piece::CatBody { dk } => {
            let mut fig = in_front(&Pose3::REST);
            darken(&mut fig.cb, list.look, *dk);
            figures::cat::body(&mut fig, list.look, item);
            fig
        }
        Piece::CatPaw => {
            let mut fig = in_front(&Pose3::REST);
            figures::cat::paw(&mut fig, list.look, item);
            fig
        }
        Piece::Head { shot } => {
            let s = pose3(list.look, shot.expr, &shot.pose(Pose::default()));
            let mut fig = in_front(&s);
            let size = item.world[0].hypot(item.world[1]).max(1e-3);
            mascot(&mut fig, list.look, &s, &item.world, item.alpha, 0.12, px / size);
            fig
        }
        Piece::Limb { .. } | Piece::Bird(_) => {
            let mut cb = figure_cb(list.look, &Pose3::REST, true);
            // Seen straight on, so it lies exactly on its path; its depth
            // follows the heads' camera.
            let depth = |z: f32| {
                let p = m4::point(&lens, [0.0, 0.0, z - CAM[2]]);
                p[2] / p[3]
            };
            let (z0, dz) = (depth(0.0), (depth(0.3) - depth(-0.3)) / 0.6);
            let mut vp = m4::s(1.0 / hw, 1.0 / hh, dz);
            (vp[12], vp[13], vp[14]) = (-middle[0] / hw, -middle[1] / hh, z0);
            cb.vp = vp;
            cb.cam = [middle[0], middle[1], 60.0];
            cb.key_p = std::array::from_fn(|i| key[i] as f32 * 60.0 + [middle[0], middle[1], 0.0][i]);
            let mut fig = Figure { cb, paths: Vec::new(), draws: Vec::new(), quills: Vec::new() };
            match &item.piece {
                Piece::Limb { path, width, kind } => limb(&mut fig, list.look, path, width, *kind, item),
                Piece::Bird(bird) => bird.draw(&mut fig, list.look, item),
                _ => {}
            }
            fig
        }
    };
    let dk = match item.piece {
        Piece::CatBody { dk } | Piece::Limb { kind: LimbKind::Tail { dk, .. }, .. } => dk,
        _ => 0.0,
    };
    rim(&mut fig, list.look, dk, px);
    fig.cb.lvp = *lvp;
    fig.cb.wide = 1.0;
    fig
}

/// The island's fill, which the dark takes a body toward, as the flat one's
/// (`art::cat`'s `tint`), and off its rim and its lamp.
fn darken(cb: &mut FigureCb, look: CatLook, dk: f32) {
    const NOTCH: u32 = 0x17120F;
    if dk <= 0.001 {
        return;
    }
    let k = 0.9 * dk.min(1.0);
    for (c, rgb) in cb.c.iter_mut().zip(coat(look).c) {
        let [r, g, b] = linear(mix(rgb, NOTCH, k));
        *c = [r, g, b, 1.0];
    }
    (cb.rim_a, cb.rim_b) = (scaled(cb.rim_a, 1.0 - k), scaled(cb.rim_b, 1.0 - k));
    cb.glow *= 1.0 - k;
}

/// Suckers along an arm, back from its tip in dip as `art::octopus::arm` has
/// them: the first, the step, and how near the root the last may be.
const SUCKER_START: f32 = 1.5;
const SUCKER_EVERY: f32 = 2.3;
const SUCKER_END: f32 = 1.2;

/// A corner sharper than this (radians) gets a round end: a tube's rings flip
/// over there, which leaves it sawn off.
const CORNER: f32 = 0.6;
/// How far along the mesh a corner of `turn` radians goes: a ring about every
/// 22 degrees, and as many as `tailFrame` in `common.hlsl` looks over for the
/// way a ring faces.
fn bend(turn: f32) -> f32 {
    turn.abs() / std::f32::consts::FRAC_PI_8 / 111.0 + 0.024
}

/// One straight stretch of a limb between its corners: where it starts and
/// ends along the path in dip, and along the mesh from 0 to 1.
struct Stretch {
    dip: (f32, f32),
    mesh: (f32, f32),
}

/// `path` as x, y and width, each corner made a turn on the spot too small to
/// see, with where each point is along the mesh, and the stretches between
/// the corners. A turn has rings of its own, so they go round it.
fn rounded(path: &[(f32, f32)], width: &[f32]) -> (Vec<[f32; 3]>, Vec<f32>, Vec<Stretch>) {
    const STEPS: usize = 12;
    const STEP: f32 = 0.004;
    let way = |i: usize| (path[i].0 - path[i - 1].0, path[i].1 - path[i - 1].1);
    let turn = |i: usize| {
        let ((ax, ay), (bx, by)) = (way(i), way((i + 1).min(path.len() - 1)));
        Some((ax * by - ay * bx).atan2(ax * bx + ay * by)).filter(|t| t.abs() > CORNER)
    };
    let long: f32 = (1..path.len()).map(|i| way(i).0.hypot(way(i).1)).sum();
    let turns: f32 = (1..path.len()).filter_map(turn).map(bend).sum();
    // Dip to mesh along a stretch; the corners take the rest.
    let k = (1.0 - turns).max(0.5) / long;
    let mut points = vec![[path[0].0, path[0].1, width[0]]];
    let mut at = vec![0.0f32];
    let (mut dip, mut mesh, mut start, mut stretches) = (0.0, 0.0, (0.0, 0.0), Vec::new());
    for i in 1..path.len() {
        let (dx, dy) = way(i);
        dip += dx.hypot(dy);
        mesh += dx.hypot(dy) * k;
        let (mut x, mut y) = path[i];
        points.push([x, y, width[i]]);
        at.push(mesh);
        let Some(turn) = turn(i) else { continue };
        stretches.push(Stretch { dip: (start.0, dip), mesh: (start.1, mesh) });
        for n in 0..STEPS {
            let a = dy.atan2(dx) + turn * (n as f32 + 0.5) / STEPS as f32;
            (x, y) = (x + STEP * a.cos(), y + STEP * a.sin());
            mesh += bend(turn) / STEPS as f32;
            points.push([x, y, width[i]]);
            at.push(mesh);
        }
        start = (dip, mesh);
    }
    stretches.push(Stretch { dip: (start.0, dip), mesh: (start.1, mesh) });
    (points, at, stretches)
}

fn limb(fig: &mut Figure, look: CatLook, path: &[(f32, f32)], width: &[f32], kind: LimbKind, item: &Item) {
    if path.len() < 2 || width.len() != path.len() {
        return;
    }
    let (path, at, stretches) = rounded(path, width);
    let (long, mesh) = (stretches[stretches.len() - 1].dip.1, at[at.len() - 1]);
    if long <= 0.0 {
        return;
    }
    let mut points = [[0f32; 4]; 112];
    let mut i = 0;
    for (k, out) in points.iter_mut().enumerate() {
        let s = k as f32 / 111.0;
        while i + 2 < path.len() && at[i + 1] < s * mesh {
            i += 1;
        }
        let f = ((s * mesh - at[i]) / (at[i + 1] - at[i]).max(1e-6)).clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * f;
        let [x, y, w] = std::array::from_fn(|c| mix(path[i][c], path[i + 1][c]));
        // A curled tip lies over its own arm; a tail starts behind the body.
        let z = match kind {
            LimbKind::Tail { over: false, .. } => -0.22 + 0.1 * s,
            LimbKind::Tail { over: true, .. } => 1.0,
            LimbKind::Arm { .. } => 0.12 * s * s,
        };
        let p = m4::point(&item.world, [x / UNIT, -y / UNIT, z]);
        *out = [p[0], p[1], p[2], w / 2.0 / UNIT];
    }
    fig.paths.push(points);
    fig.cb.tail_l = long;
    if let LimbKind::Tail { dk, .. } = kind {
        darken(&mut fig.cb, look, dk);
        return figures::cat::tail(fig, look, item, long);
    }
    let base = PartCb::of(mat::LIMB, m4::ID, item.alpha);
    fig.draws.push(Draw { geo: Geo::Mesh(MeshId::Limb), part: base, instances: 1, path: Some(0), casts: true });
    if let LimbKind::Arm { side, flush } = kind {
        fig.cb.flush = flush;
        // The suckers `n` with their place back from the tip in each stretch.
        let end = (long - SUCKER_START) / SUCKER_EVERY;
        let count = (end - SUCKER_END / SUCKER_EVERY).ceil().max(0.0);
        for s in stretches {
            let first = (end - s.dip.1 / SUCKER_EVERY).ceil().max(0.0);
            let last = (end - s.dip.0 / SUCKER_EVERY).ceil().min(count);
            if first >= last {
                continue;
            }
            let k = (s.mesh.1 - s.mesh.0) / (s.dip.1 - s.dip.0) / mesh;
            let from = s.mesh.1 / mesh - (s.dip.1 - (long - SUCKER_START - SUCKER_EVERY * first)) * k;
            let suck = [from, -SUCKER_EVERY * k, f32::from(side) * 0.85, 0.62];
            let part = PartCb { mat: mat::LIMB_SUCKERS, suck, ..base };
            fig.draws.push(Draw { geo: Geo::Mesh(MeshId::Sucker), part, instances: (last - first) as u32, path: Some(0), casts: false });
        }
    }
}
