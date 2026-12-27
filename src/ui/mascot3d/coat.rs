//! Colours, patterns and surface textures of the 3D mascots, from `COATS`
//! and `tileTextures` in `docs/design/maskot-3d.html`.

use super::shape::Rng;
use crate::theme::{CatColor, CorgiColor, FalkColor, Mascot, OctopusColor};
use crate::ui::cat_style::CatLook;

/// One coat: the main colour, the light one, the marks, inside the ears, the
/// blush or second mark, and whether it has cheeks (white is yes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub c: [u32; 6],
    /// The glow inside the eye.
    pub iris: u32,
    /// Which marks the shader draws: 0 tabby (or none), 1 calico, 2 plain, 3
    /// black, 4 merle.
    pub pattern: i32,
}

const fn ink(c: [u32; 6], iris: u32, pattern: i32) -> Ink {
    Ink { c, iris, pattern }
}

pub fn coat(look: CatLook) -> Ink {
    match look.mascot {
        Mascot::Cat => match look.color {
            CatColor::Terracotta => ink([0xE2683C, 0xF9D9BC, 0xA63D1C, 0xF2A48C, 0x2B2420, 0], 0xFFB35A, 0),
            CatColor::Calico => ink([0xF4EDE4, 0xFFF8EF, 0xE2683C, 0xF2B4A4, 0x2B2420, 0], 0x8FE0B0, 1),
            CatColor::White => ink([0xF1EBE4, 0xFFFDF8, 0xD8CFC6, 0xF2B8AE, 0x2B2420, 0], 0x7CC4FF, 2),
            CatColor::Black => ink([0x2C2834, 0x3A3444, 0x17141C, 0x6E5A78, 0x2B2420, 0], 0xFFC04A, 3),
        },
        Mascot::Falk => match look.falk {
            FalkColor::Lutino => ink([0xF3E6A8, 0xF8CF3E, 0xEC5F26, 0, 0, 0xFFFFFF], 0xFF8A5A, 0),
            FalkColor::Grey => ink([0xF2CD48, 0xF6D659, 0xEC5F26, 0, 0, 0xFFFFFF], 0xFF8A5A, 0),
            FalkColor::WhiteFace => ink([0x8D8890, 0xF6F1E8, 0xBDB6B8, 0, 0, 0], 0x8FB8FF, 0),
        },
        Mascot::Octopus => match look.octopus {
            OctopusColor::Coral => ink([0xE8637B, 0xFFC3BC, 0xA92C4C, 0, 0, 0], 0xFFB07A, 0),
            OctopusColor::Red => ink([0xD8414F, 0xFFA99C, 0x861B2E, 0, 0, 0], 0xFFC08A, 0),
            OctopusColor::Purple => ink([0x9C78D4, 0xE3CDFB, 0x5D3E9E, 0, 0, 0], 0xFFB0E0, 0),
            OctopusColor::Blue => ink([0x479DC4, 0xBDE9F0, 0x1F5E88, 0, 0, 0], 0x7CF0E0, 0),
        },
        Mascot::Corgi => match look.corgi {
            CorgiColor::Jeruk => ink([0xF27C2C, 0xFFFAF3, 0xA9501A, 0xFFC2A2, 0xEE7258, 0], 0xFFB35A, 0),
            CorgiColor::Karamel => ink([0xD58A42, 0xFFF8EE, 0x8E5A28, 0xF6C99E, 0xE2785E, 0], 0xFFC070, 0),
            CorgiColor::Merle => ink([0x9FADC4, 0xFFFAF3, 0x414962, 0xEFC3C9, 0xC98AA0, 0], 0x8CC8FF, 4),
            CorgiColor::Krem => ink([0xEDBF7E, 0xFFFBF4, 0xB98A48, 0xFFC4B4, 0xF0957E, 0], 0xFFB35A, 0),
        },
    }
}

/// An sRGB colour as light.
pub fn linear(rgb: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| {
        let v = ((rgb >> s) & 0xFF) as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}

/// Side of a surface texture.
pub const TILE: usize = 256;

/// Repeating noise on an `f` x `f` lattice.
struct Lattice {
    f: usize,
    g: Vec<f32>,
}

impl Lattice {
    fn new(f: usize, r: &mut Rng) -> Self {
        Lattice { f, g: (0..f * f).map(|_| r.next() as f32).collect() }
    }

    fn at(&self, x: f64, y: f64) -> f64 {
        let f = self.f as f64;
        let (u, v) = (x * f, y * f);
        let (i, j) = (u.floor(), v.floor());
        let (a, b) = (u - i, v - j);
        let (s, t) = (a * a * (3.0 - 2.0 * a), b * b * (3.0 - 2.0 * b));
        let q = |m: f64, n: f64| f64::from(self.g[m.rem_euclid(f) as usize + self.f * n.rem_euclid(f) as usize]);
        (q(i, j) * (1.0 - s) + q(i + 1.0, j) * s) * (1.0 - t) + (q(i, j + 1.0) * (1.0 - s) + q(i + 1.0, j + 1.0) * s) * t
    }
}

/// Distance to the nearest of 24 x 24 repeating points: skin pores.
fn pores(points: &[(f64, f64)], x: f64, y: f64) -> f64 {
    let (u, v) = (x * 24.0, y * 24.0);
    let (i, j) = (u.floor(), v.floor());
    let mut d = 9f64;
    for b in [-1.0, 0.0, 1.0] {
        for a in [-1.0, 0.0, 1.0] {
            let p = points[(i + a).rem_euclid(24.0) as usize + 24 * (j + b).rem_euclid(24.0) as usize];
            d = d.min((i + a + p.0 - u).hypot(j + b + p.1 - v));
        }
    }
    d
}

/// The three surface textures (fur, wet skin, smooth), each with its smaller
/// copies down to one pixel: RGBA, two of slope, one of roughness, one of
/// height.
pub fn tiles() -> [Vec<Vec<u8>>; 3] {
    let mut r = Rng::new(7);
    let l = [4, 8, 16, 32, 64, 128].map(|f| Lattice::new(f, &mut r));
    let l2 = [4, 8, 64].map(|f| Lattice::new(f, &mut r));
    let points: Vec<(f64, f64)> = (0..24 * 24).map(|_| (r.next(), r.next())).collect();
    let height = |layer: usize, x: f64, y: f64| match layer {
        0 => {
            let u = (x + l[1].at(x, y) * 0.10) % 1.0;
            0.55 * l[5].at(u, (y * 0.25 + 1.0) % 1.0) + 0.30 * l[4].at(u, (y * 0.25) % 1.0) + 0.25 * l[2].at(x, y)
        }
        1 => 0.55 * (pores(&points, x, y) * 1.25).clamp(0.0, 1.0) + 0.25 * l[4].at(x, y) + 0.2 * l[1].at(x, y),
        _ => 0.6 * l[3].at(x, y) + 0.4 * l[4].at(x, y),
    };
    let unit = |i: usize| i as f64 / TILE as f64;
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0) as u8;
    std::array::from_fn(|layer| {
        let h: Vec<f32> = (0..TILE * TILE).map(|i| height(layer, unit(i % TILE), unit(i / TILE)) as f32).collect();
        let at = |x: usize, y: usize| f64::from(h[(y % TILE) * TILE + x % TILE]);
        let mut top = Vec::with_capacity(TILE * TILE * 4);
        for y in 0..TILE {
            for x in 0..TILE {
                top.push(byte(0.5 - (at(x + 1, y) - at(x + TILE - 1, y)) * 2.6));
                top.push(byte(0.5 - (at(x, y + 1) - at(x, y + TILE - 1)) * 2.6));
                top.push(byte(0.25 + 0.5 * l2[2].at(unit(x), unit(y)) + 0.25 * l2[0].at(unit(x), unit(y))));
                top.push(byte(at(x, y) * 1.05));
            }
        }
        let mut levels = vec![top];
        let mut side = TILE;
        while side > 1 {
            levels.push(halve(levels.last().expect("the first level"), side));
            side /= 2;
        }
        levels
    })
}

/// `side` x `side` RGBA pixels at half the size.
fn halve(px: &[u8], side: usize) -> Vec<u8> {
    let half = side / 2;
    let mut out = Vec::with_capacity(half * half * 4);
    for y in 0..half {
        for x in 0..half {
            for c in 0..4 {
                let at = |x: usize, y: usize| u32::from(px[(y * side + x) * 4 + c]);
                let sum = at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1);
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    out
}
