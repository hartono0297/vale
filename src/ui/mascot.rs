//! The falk (cockatiel) and the sitting octopus: their shapes as pure data on
//! the 64-unit grid, and their painting (`RobotPainter::paint` calls it in
//! place of the cat's rim, silhouette and calico patches).
//!
//! The falk is painted crest group (base and four feathers, turned and scaled
//! by `crest_pose`), egg, face mask clipped to the egg, cheeks; then, after
//! the cat's face marks, its beak. The octopus is painted six arms, mantle,
//! spots, suckers. Every still path is built once and kept
//! (`RobotPainter::mascot_path`); only the octopus's moving arms (dance,
//! greeting, typing) are built per frame while they move.
//!
//! The corgi is painted as the sheet's `head()`: both ears (each turned and
//! stretched about its base by `corgi_ears`, the right one folded), the
//! head, then, under a layer masked by the head, Merle's patches, the blush
//! and the white (blaze, muzzle, cheeks, chin); after the eyes, its tongue,
//! "w" mouth and nose. The face group slides 0.7 of the eyes' slide; the
//! head's mask keeps it on the head without rebuilding anything per frame.

use std::mem::ManuallyDrop;

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_COMBINE_MODE_INTERSECT, D2D1_ELLIPSE,
    D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, ID2D1Geometry, ID2D1Layer,
    ID2D1RenderTarget, ID2D1SolidColorBrush,
};
use windows::core::{Interface, Result as WinResult};
use windows_numerics::{Matrix3x2, Vector2};

use crate::theme::{CorgiColor, FalkColor, Mascot, OctopusColor};
use crate::ui::cat_style::solid;
use crate::ui::geometry::Rect;
use crate::ui::peek_face::PeekMark;
use crate::ui::robot::{
    Expr, GRID, HEAD, PAW_RX, PAW_RY, PAWS, Pose, RobotPainter, Seg, head_rect, path,
};

/// The egg.
pub const FALK_BODY: &[Seg] = &[
    Seg::Move(9.0, 43.0),
    Seg::Quad(9.0, 22.0, 32.0, 22.0),
    Seg::Quad(55.0, 22.0, 55.0, 43.0),
    Seg::Quad(55.0, 57.0, 32.0, 57.0),
    Seg::Quad(9.0, 57.0, 9.0, 43.0),
    Seg::Close,
];

/// The crest's feathers: base, tip, half-width, sideways bend.
pub const CREST: [((f32, f32), (f32, f32), f32, f32); 4] = [
    ((28.0, 27.0), (27.0, 11.0), 2.8, -3.5),
    ((30.5, 26.0), (35.0, 3.0), 3.2, -5.0),
    ((33.0, 26.0), (42.0, 6.0), 3.2, -5.0),
    ((35.5, 27.0), (46.0, 14.0), 2.6, -3.5),
];

/// The crest rotates and scales round this point.
pub const CREST_PIVOT: (f32, f32) = (32.0, 27.0);
/// The crest's base ellipse, under the feathers: cx, cy, rx, ry.
pub const CREST_BASE: (f32, f32, f32, f32) = (32.0, 26.0, 5.5, 4.0);

pub const FALK_CHEEKS: [(f32, f32); 2] = [(15.5, 44.5), (48.5, 44.5)];
pub const CHEEK_R: f32 = 4.4;
/// The face mask ellipse: cx, cy, rx, ry.
pub const FALK_FACE: (f32, f32, f32, f32) = (32.0, 33.0, 22.0, 17.0);
pub const FALK_BEAK: u32 = 0xD9978F;

/// A tapered quad leaf from `base` to `tip`: the normal of base to tip, the
/// mid point pushed by `bend` along it, `half_w` either side.
pub fn feather(base: (f32, f32), tip: (f32, f32), half_w: f32, bend: f32) -> Vec<Seg> {
    let (dx, dy) = (tip.0 - base.0, tip.1 - base.1);
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    let n = (-dy / len, dx / len);
    let mid = ((base.0 + tip.0) / 2.0 + n.0 * bend, (base.1 + tip.1) / 2.0 + n.1 * bend);
    vec![
        Seg::Move(base.0, base.1),
        Seg::Quad(mid.0 + n.0 * half_w, mid.1 + n.1 * half_w, tip.0, tip.1),
        Seg::Quad(mid.0 - n.0 * half_w, mid.1 - n.1 * half_w, base.0, base.1),
        Seg::Close,
    ]
}

/// The crest's turn (degrees clockwise round `CREST_PIVOT`) and scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrestPose {
    pub rot_deg: f32,
    pub scale: f32,
}

pub fn crest_pose(expr: Expr, pose: &Pose) -> CrestPose {
    if let Some(story) = pose.crest {
        return story;
    }
    let (rot_deg, scale) = match expr {
        Expr::Idle | Expr::Focus | Expr::Think | Expr::Typing => (10.0, 1.0),
        Expr::Happy => (2.0, 1.08),
        Expr::Music | Expr::Sing => {
            let sway = if pose.dancing { 9.0 * pose.beat.sin() } else { 0.0 };
            (6.0 + sway, 1.0)
        }
        Expr::Alert => (-4.0, 1.22),
        Expr::Sleep => (62.0, 0.8),
        Expr::Sad => (46.0, 0.75),
        Expr::Wave => (10.0 + if pose.waving { 10.0 * pose.wave } else { 0.0 }, 1.0),
        // The sleep reminder's hours droop it toward the Sleep angle.
        Expr::Drowsy => (30.0, 0.92),
        Expr::Yawn => (38.0, 0.9),
        Expr::Doze => (50.0, 0.85),
    };
    CrestPose { rot_deg, scale }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FalkInk {
    pub body: u32,
    pub face: u32,
    pub crest: u32,
    pub cheek: Option<u32>,
}

pub fn falk_ink(c: FalkColor) -> FalkInk {
    match c {
        FalkColor::Lutino => FalkInk { body: 0xF1E4A2, face: 0xF6D04A, crest: 0xF6D04A, cheek: Some(0xEC6B3A) },
        // Kuning: the head egg (`body`) is the face's yellow, so no band shows
        // under the mask.
        FalkColor::Grey => FalkInk { body: 0xF2D35A, face: 0xF2D35A, crest: 0xE9CF62, cheek: Some(0xEC6B3A) },
        FalkColor::WhiteFace => FalkInk { body: 0x9A959C, face: 0xF4EFE6, crest: 0xE4DED6, cheek: None },
    }
}

/// The beak: closed is one path, open is the upper and the lower.
pub fn falk_beak(open: bool) -> Vec<Vec<Seg>> {
    if open {
        vec![
            vec![
                Seg::Move(29.4, 43.8),
                Seg::Quad(32.0, 42.0, 34.6, 43.8),
                Seg::Quad(34.2, 46.8, 32.0, 47.6),
                Seg::Quad(29.8, 46.8, 29.4, 43.8),
                Seg::Close,
            ],
            vec![
                Seg::Move(30.4, 49.2),
                Seg::Quad(32.0, 48.6, 33.6, 49.2),
                Seg::Quad(33.0, 51.2, 32.0, 51.4),
                Seg::Quad(31.0, 51.2, 30.4, 49.2),
                Seg::Close,
            ],
        ]
    } else {
        vec![vec![
            Seg::Move(29.4, 44.2),
            Seg::Quad(32.0, 42.4, 34.6, 44.2),
            Seg::Quad(34.4, 48.4, 32.0, 49.8),
            Seg::Quad(29.6, 48.4, 29.4, 44.2),
            Seg::Close,
        ]]
    }
}

pub fn beak_open(expr: Expr, pose: &Pose) -> bool {
    if let Some(story) = pose.beak_open {
        return story;
    }
    match expr {
        Expr::Sing | Expr::Alert => true,
        Expr::Music => pose.dancing,
        // The falk yawns with its beak: open in the still pose, and while
        // the yawn is more than a crack open.
        Expr::Yawn => pose.yawn.is_none_or(|a| a > 0.3),
        _ => false,
    }
}

/// The typing feather tip at (x, y).
pub fn feather_tip(x: f32, y: f32) -> Vec<Seg> {
    vec![
        Seg::Move(x - 4.0, y + 1.0),
        Seg::Quad(x - 3.5, y - 2.6, x, y - 2.6),
        Seg::Quad(x + 4.4, y - 2.4, x + 4.0, y + 1.2),
        Seg::Quad(x, y + 2.4, x - 4.0, y + 1.0),
        Seg::Close,
    ]
}

fn sample(segs: &[Seg], steps: usize, out: &mut Vec<(f32, f32)>) {
    let mut cur = (0.0, 0.0);
    for s in segs {
        match *s {
            Seg::Move(x, y) | Seg::Line(x, y) => {
                cur = (x, y);
                out.push(cur);
            }
            Seg::Quad(cx, cy, x, y) => {
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let u = 1.0 - t;
                    out.push((
                        u * u * cur.0 + 2.0 * u * t * cx + t * t * x,
                        u * u * cur.1 + 2.0 * u * t * cy + t * t * y,
                    ));
                }
                cur = (x, y);
            }
            Seg::Cubic(c1x, c1y, c2x, c2y, x, y) => {
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let u = 1.0 - t;
                    out.push((
                        u * u * u * cur.0 + 3.0 * u * u * t * c1x + 3.0 * u * t * t * c2x + t * t * t * x,
                        u * u * u * cur.1 + 3.0 * u * u * t * c1y + 3.0 * u * t * t * c2y + t * t * t * y,
                    ));
                }
                cur = (x, y);
            }
            Seg::Close => {}
        }
    }
}

/// Grid points of the body and of every crest feather (its half-width
/// included) after the crest's pose; the clamp tests read it.
pub fn falk_outline(expr: Expr, pose: &Pose) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    sample(FALK_BODY, 16, &mut out);
    let cp = crest_pose(expr, pose);
    let (sin, cos) = cp.rot_deg.to_radians().sin_cos();
    let mut crest = Vec::new();
    for &(base, tip, w, bend) in &CREST {
        sample(&feather(base, tip, w, bend), 12, &mut crest);
    }
    for (x, y) in crest {
        let (dx, dy) = ((x - CREST_PIVOT.0) * cp.scale, (y - CREST_PIVOT.1) * cp.scale);
        out.push((CREST_PIVOT.0 + dx * cos - dy * sin, CREST_PIVOT.1 + dx * sin + dy * cos));
    }
    out
}

// ---------- the sitting octopus ----------

/// The mantle (the head), behind nothing: the arms are drawn first.
pub const MANTLE: &[Seg] = &[
    Seg::Move(32.0, 9.0),
    Seg::Cubic(50.0, 9.0, 55.0, 25.0, 50.0, 37.0),
    Seg::Quad(47.0, 45.0, 40.0, 46.0),
    Seg::Line(24.0, 46.0),
    Seg::Quad(17.0, 45.0, 14.0, 37.0),
    Seg::Cubic(9.0, 25.0, 14.0, 9.0, 32.0, 9.0),
    Seg::Close,
];

/// Shade spots on the mantle: cx, cy, r.
pub const OCT_SPOTS: [(f32, f32, f32); 3] = [(22.0, 20.0, 2.2), (40.0, 15.0, 1.6), (45.0, 24.0, 1.3)];
/// The face's marks sit this much higher than the cat's.
pub const OCT_EYE_LIFT: f32 = -3.0;
pub const ARM_W: f32 = 5.0;
pub const SUCKER_R: f32 = 0.85;
pub const FLUSH_RGB: u32 = 0xD63A55;

/// Left arms, outer to inner: start, control, end.
const ARM_REST: [((f32, f32), (f32, f32), (f32, f32)); 3] = [
    ((19.0, 42.0), (8.0, 51.0), (3.0, 54.0)),
    ((24.0, 45.0), (15.0, 57.0), (9.5, 57.5)),
    ((29.0, 46.0), (27.0, 58.0), (21.0, 58.5)),
];

/// One arm: a quad from `start` through `ctrl` to `end`, then a curl of
/// `curl` times its size toward `curl_side` (-1 left, 1 right).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    pub start: (f32, f32),
    pub ctrl: (f32, f32),
    pub end: (f32, f32),
    pub curl_side: f32,
    pub curl: f32,
}

/// The six arms: 0..2 left outer to inner, 3..5 right outer to inner.
pub fn arms(expr: Expr, pose: &Pose) -> [Arm; 6] {
    let mut out = [Arm { start: (0.0, 0.0), ctrl: (0.0, 0.0), end: (0.0, 0.0), curl_side: 1.0, curl: 1.0 }; 6];
    for side_idx in 0..2 {
        let side: f32 = if side_idx == 0 { -1.0 } else { 1.0 };
        let mx = |v: f32| if side_idx == 0 { v } else { 64.0 - v };
        for (i, &(s, c, e)) in ARM_REST.iter().enumerate() {
            let mut ctrl = (mx(c.0), c.1);
            let mut end = (mx(e.0), e.1);
            let mut curl = 1.0;
            let mut o = side;
            if i == 2 {
                o = -o;
            }
            match expr {
                Expr::Happy => {
                    end.1 -= 3.0;
                    curl = 1.25;
                    // The outer arm's curl would reach the clock beside the
                    // robot when it looks right; pull its end in a little.
                    if i == 0 {
                        end.0 -= side * 0.4;
                    }
                }
                Expr::Alert => {
                    end.0 += side * 2.5;
                    end.1 -= 2.5;
                    curl = 1.3;
                }
                Expr::Sad => {
                    curl = 0.4;
                    end.1 += 1.0;
                }
                Expr::Sleep => {
                    curl = 1.8;
                    end = (mx(e.0 + 4.0), e.1 - 1.0);
                }
                // The sleep reminder's hours curl them more, toward Sleep's coil.
                Expr::Drowsy | Expr::Yawn => curl = 1.2,
                Expr::Doze => curl = 1.5,
                _ => {}
            }
            if pose.dancing && matches!(expr, Expr::Music | Expr::Sing) {
                // beat = pi * t / BEAT_MS, so this is t / 190 ms.
                let t_190 = pose.beat * crate::ui::robot::BEAT_MS as f32 / (std::f32::consts::PI * 190.0);
                let w = (t_190 + i as f32 * 1.4 + side_idx as f32).sin();
                end.0 += w * 2.0;
                end.1 -= w.max(0.0) * 2.5;
            }
            if expr == Expr::Wave && side_idx == 1 && i == 0 {
                let w = if pose.waving { pose.wave } else { 0.0 };
                ctrl = (58.0, 40.0);
                end = (60.0 + w * 1.5, 28.0 + w * 3.0);
                curl = 1.1;
            }
            if expr == Expr::Typing && side_idx == 0 && i < 2 {
                ctrl = (mx(s.0) - 8.0, 50.0);
                end = (if i == 0 { 1.0 } else { 9.5 }, 53.0 - pose.paw_lift[i]);
                curl = 0.3;
            }
            out[side_idx * 3 + i] = Arm { start: (mx(s.0), s.1), ctrl, end, curl_side: o, curl };
        }
    }
    out
}

/// The arm's quad, then its two curl quads.
pub fn arm_segs(a: &Arm) -> Vec<Seg> {
    let (o, k) = (a.curl_side, a.curl);
    let e = a.end;
    let m = (e.0 + o * 3.2 * k, e.1 - 3.2 * k);
    vec![
        Seg::Move(a.start.0, a.start.1),
        Seg::Quad(a.ctrl.0, a.ctrl.1, e.0, e.1),
        Seg::Quad(e.0 + o * 3.4 * k, e.1 + 0.2, m.0, m.1),
        Seg::Quad(m.0 - 0.2, m.1 - 2.4 * k, m.0 - o * 2.4 * k, m.1 - 2.2 * k),
    ]
}

/// Two suckers along the arm's quad (t 0.55 and 0.8), 1.6 below it.
pub fn suckers(a: &Arm) -> [(f32, f32); 2] {
    let at = |t: f32| {
        let u = 1.0 - t;
        (
            u * u * a.start.0 + 2.0 * u * t * a.ctrl.0 + t * t * a.end.0,
            u * u * a.start.1 + 2.0 * u * t * a.ctrl.1 + t * t * a.end.1 + 1.6,
        )
    };
    [at(0.55), at(0.8)]
}

pub fn octopus_rgb(c: OctopusColor) -> u32 {
    match c {
        OctopusColor::Coral => 0xE87C8E,
        OctopusColor::Red => 0xD9505F,
        OctopusColor::Purple => 0xA98BD6,
        OctopusColor::Blue => 0x5FA8C9,
    }
}

/// The corgi's coat colours: head, inner ears, white, nose, Merle's patch,
/// blush (the head 50 % toward #E8607A) and the folded flap (the right ear
/// 14 % toward black).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorgiInk {
    pub head: u32,
    pub inner: u32,
    pub white: u32,
    pub nose: u32,
    pub patch: Option<u32>,
    pub blush: u32,
    pub fold: u32,
}

pub fn corgi_ink(c: CorgiColor) -> CorgiInk {
    let (head, inner, white, patch) = match c {
        CorgiColor::Jeruk => (0xF5873A, 0xFFC2A2, 0xFFFAF3, None),
        CorgiColor::Karamel => (0xDB9450, 0xF6C99E, 0xFFF8EE, None),
        CorgiColor::Merle => (0xA9B4C6, 0xEFC3C9, 0xFFFAF3, Some(0x4A5168)),
        CorgiColor::Krem => (0xEEC68C, 0xFFC4B4, 0xFFFBF4, None),
    };
    CorgiInk {
        head,
        inner,
        white,
        nose: 0x33231C,
        patch,
        blush: mix(head, 0xE8607A, 0.5),
        fold: mix(patch.unwrap_or(head), 0x000000, 0.14),
    }
}

/// The corgi's head: round, widest low.
pub const CORGI_HEAD: &[Seg] = &[
    Seg::Move(7.0, 44.0),
    Seg::Quad(7.0, 26.5, 32.0, 26.5),
    Seg::Quad(57.0, 26.5, 57.0, 44.0),
    Seg::Quad(57.0, 51.0, 51.0, 55.0),
    Seg::Quad(44.0, 58.5, 32.0, 58.5),
    Seg::Quad(20.0, 58.5, 13.0, 55.0),
    Seg::Quad(7.0, 51.0, 7.0, 44.0),
    Seg::Close,
];

/// The standing left ear, then its inner ear.
const CORGI_EAR_L: &[Seg] = &[
    Seg::Move(10.0, 38.0),
    Seg::Cubic(7.0, 28.0, 8.0, 15.0, 12.0, 9.5),
    Seg::Quad(14.5, 6.5, 17.2, 9.2),
    Seg::Cubic(22.5, 14.5, 26.5, 20.0, 29.0, 28.0),
    Seg::Close,
];
const CORGI_IN_L: &[Seg] = &[
    Seg::Move(13.6, 32.5),
    Seg::Cubic(11.5, 26.0, 11.8, 17.5, 13.8, 14.0),
    Seg::Quad(15.0, 12.4, 16.4, 13.8),
    Seg::Cubic(20.0, 17.5, 23.0, 22.0, 24.6, 28.0),
    Seg::Close,
];
/// The right ear up to its fold, the folded flap hanging outward, and the
/// inner ear below the fold.
const CORGI_EAR_R: &[Seg] = &[
    Seg::Move(54.0, 38.0),
    Seg::Cubic(57.0, 28.0, 56.6, 21.0, 55.4, 16.6),
    Seg::Line(48.6, 13.6),
    Seg::Cubic(44.0, 18.0, 38.0, 22.0, 35.0, 28.0),
    Seg::Close,
];
const CORGI_FLAP: &[Seg] = &[
    Seg::Move(55.4, 16.6),
    Seg::Line(48.6, 13.6),
    Seg::Cubic(52.0, 11.6, 57.5, 13.0, 61.8, 19.8),
    Seg::Quad(63.4, 22.6, 61.0, 23.4),
    Seg::Cubic(59.0, 23.4, 57.4, 20.0, 55.4, 16.6),
    Seg::Close,
];
const CORGI_IN_R: &[Seg] = &[
    Seg::Move(50.4, 32.5),
    Seg::Cubic(52.5, 26.0, 52.6, 21.5, 52.0, 18.6),
    Seg::Line(48.6, 17.0),
    Seg::Cubic(45.6, 20.6, 41.4, 23.6, 39.4, 28.0),
    Seg::Close,
];
/// The white blaze down the forehead to the nose.
const CORGI_BLAZE: &[Seg] = &[
    Seg::Move(29.0, 26.0),
    Seg::Quad(32.0, 24.6, 35.0, 26.0),
    Seg::Line(35.4, 40.0),
    Seg::Quad(34.0, 44.6, 32.0, 44.6),
    Seg::Quad(30.0, 44.6, 28.6, 40.0),
    Seg::Close,
];
const CORGI_NOSE: &[Seg] = &[
    Seg::Move(29.7, 46.2),
    Seg::Quad(32.0, 45.1, 34.3, 46.2),
    Seg::Quad(34.5, 48.0, 32.0, 49.0),
    Seg::Quad(29.5, 48.0, 29.7, 46.2),
    Seg::Close,
];
const CORGI_TONGUE: &[Seg] = &[
    Seg::Move(30.9, 51.4),
    Seg::Quad(32.0, 51.1, 33.1, 51.4),
    Seg::Quad(33.4, 54.4, 32.0, 54.6),
    Seg::Quad(30.6, 54.4, 30.9, 51.4),
    Seg::Close,
];
/// The "w" mouth under the nose. Open figures: `path` draws them as lines,
/// never filled.
const CORGI_MOUTH: &[Seg] = &[
    Seg::Move(32.0, 48.8),
    Seg::Line(32.0, 50.4),
    Seg::Move(29.3, 50.2),
    Seg::Quad(30.65, 52.0, 32.0, 50.4),
    Seg::Quad(33.35, 52.0, 34.7, 50.2),
];
/// Each ear turns and stretches about its base: left, right.
pub const CORGI_PIVOTS: [(f32, f32); 2] = [(19.0, 31.0), (45.0, 31.0)];
pub const CORGI_EAR_STROKE: f32 = 2.5;
pub const CORGI_MOUTH_W: f32 = 1.2;
pub const CORGI_TONGUE_RGB: u32 = 0xE8818F;
/// The white ovals under the blaze: muzzle, two cheeks, chin (cx, cy, rx, ry).
pub const CORGI_WHITE: [(f32, f32, f32, f32); 4] =
    [(32.0, 47.6, 5.0, 4.5), (25.2, 53.0, 7.4, 7.4), (38.8, 53.0, 7.4, 7.4), (32.0, 59.5, 17.0, 4.5)];
pub const CORGI_BLUSH: [(f32, f32, f32, f32); 2] = [(13.6, 49.2, 3.8, 2.4), (50.4, 49.2, 3.8, 2.4)];
/// Merle's patches on the head: cx, cy, rx, ry, turn (deg).
pub const CORGI_PATCHES: [(f32, f32, f32, f32, f32); 3] =
    [(15.0, 33.0, 6.5, 4.6, -20.0), (49.0, 37.0, 3.6, 2.8, 0.0), (44.5, 30.5, 2.4, 1.8, 0.0)];
/// The face group (white, blush, nose, mouth, tongue) slides this share of
/// the eyes' slide across and down (the sheet's `fx * 0.7`, `fy * 0.5`).
pub const CORGI_MUZZLE_SLIDE: (f32, f32) = (0.7, 0.5);
/// The wave paw: centre and radii, the sock (cx, cy, rx, ry), the turn's
/// pivot, its turn at rest and per unit of swing (deg).
pub const CORGI_PAW: (f32, f32, f32, f32) = (55.0, 45.0, 4.6, 6.4);
pub const CORGI_SOCK: (f32, f32, f32, f32) = (55.0, 41.8, 4.2, 3.2);
pub const CORGI_PAW_PIVOT: (f32, f32) = (55.0, 51.0);
pub const CORGI_PAW_TURN: (f32, f32) = (-18.0, 22.0);
pub const CORGI_TWITCH_DEG: f32 = 10.0;
/// An ear turned out also tucks this far toward the head per degree (grid
/// units; turned in, it does not): the folded flap of the Sad ears (32 deg)
/// would otherwise reach the clock beside the head when the corgi looks
/// right at 160 x 28 (`the_looking_cat_stays_in_the_idle_island`). 0 at
/// rest, so the still drawing is the sheet's.
pub const CORGI_TUCK: f32 = 0.04;
pub const CORGI_DANCE_DEG: f32 = 6.0;
/// The shared yawning mouth (`robot::YAWN_MOUTH`, y 44.9..52.1) would cover
/// the corgi's nose (down to y 49): on the corgi it sits this much lower,
/// its top at the nose's bottom, and moves with the nose.
pub const CORGI_YAWN_DY: f32 = 4.1;
// The mini face (peek pill and Jadi muka).
/// The muzzle, nose and mouth sit this much higher on the mini face than on
/// the head, so they fit the 34 x 14 pill with the full look down.
pub const CORGI_MINI_DY: f32 = -2.4;
/// The blaze's strip up past the pill's and the notch's top: x, y, w, h.
pub const CORGI_STRIP: (f32, f32, f32, f32) = (29.2, 14.0, 5.6, 16.0);
pub const CORGI_MINI_BLUSH: [(f32, f32); 2] = [(18.75, 44.0), (45.25, 44.0)];
pub const CORGI_MINI_BLUSH_R: f32 = 2.2;
/// Merle's patches on the mini face, as dots (the sheet's `faceMarks` ovals).
pub const CORGI_MINI_PATCHES: [(f32, f32, f32); 3] = [(13.0, 33.0, 5.0), (51.0, 36.0, 3.5), (-8.0, 45.0, 4.2)];

/// The corgi's ear pose: `up` stretches both from their pivot by
/// `1 + up / 26`; `left_deg` and `right_deg` turn each outward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorgiEars {
    pub up: f32,
    pub left_deg: f32,
    pub right_deg: f32,
}

/// The corgi's ears for `expr`: the sheet's `EARS` table keyed by face (Alert
/// up 4; Sleep 24 deg out, Sad 32, Happy 6; the sleep reminder's Drowsy and
/// Yawn 12, Doze 19; every other face 0). On top: the dance's bounce
/// (`CORGI_DANCE_DEG * |sin beat|` on Music and Sing), `pose.ear_flap` (the
/// happy notice's flap, a story's bounce), and the blink's twitch
/// (`CORGI_TWITCH_DEG` on the left ear while the eyes are shut, only on the
/// faces whose ears stand: Idle, Focus, Alert, Think, Typing).
pub fn corgi_ears(expr: Expr, pose: &Pose) -> CorgiEars {
    let (up, rot) = match expr {
        Expr::Alert => (4.0, 0.0),
        Expr::Sleep => (0.0, 24.0),
        Expr::Sad => (0.0, 32.0),
        Expr::Happy => (0.0, 6.0),
        Expr::Drowsy | Expr::Yawn => (0.0, 12.0),
        Expr::Doze => (0.0, 19.0),
        _ => (0.0, 0.0),
    };
    let dance = if pose.dancing && matches!(expr, Expr::Music | Expr::Sing) {
        CORGI_DANCE_DEG * pose.beat.sin().abs()
    } else {
        0.0
    };
    let both = rot + dance + pose.ear_flap;
    let stands = matches!(expr, Expr::Idle | Expr::Focus | Expr::Alert | Expr::Think | Expr::Typing);
    let twitch = if pose.blink && stands { CORGI_TWITCH_DEG } else { 0.0 };
    CorgiEars { up, left_deg: both + twitch, right_deg: both }
}

/// The ear's transform, grid to grid: the sheet's `rotate(r piv)
/// translate(0 py) scale(1 s) translate(0 -py)`, positive degrees clockwise
/// as in SVG and Direct2D (the left ear turns by `-left_deg`), then the
/// ear tucked toward the head by `CORGI_TUCK` per degree turned out. The
/// painter and the outline share it.
pub fn corgi_ear_xf(left: bool, ears: CorgiEars) -> Matrix3x2 {
    let (px, py) = CORGI_PIVOTS[usize::from(!left)];
    let (turn, tuck) = if left {
        (-ears.left_deg, CORGI_TUCK * ears.left_deg.max(0.0))
    } else {
        (ears.right_deg, -CORGI_TUCK * ears.right_deg.max(0.0))
    };
    Matrix3x2::translation(0.0, -py)
        * Matrix3x2::scale(1.0, 1.0 + ears.up / 26.0)
        * Matrix3x2::translation(0.0, py)
        * Matrix3x2::rotation_around(turn, Vector2::new(px, py))
        * Matrix3x2::translation(tuck, 0.0)
}

/// The tongue shows on Happy, or as a story says (`pose.tongue`); never on
/// the yawn, whose open mouth has none.
pub fn tongue_out(expr: Expr, pose: &Pose) -> bool {
    expr != Expr::Yawn && pose.tongue.unwrap_or(expr == Expr::Happy)
}

/// The "w" mouth shows on every face but while the yawn's own mouth is
/// open: on Yawn in the still pose (`pose.yawn` `None`, wide open) or while
/// the yawn is more than shut (`Some(a)`, `a > 0`) it gives way to the
/// shared yawning mouth; before the yawn opens and once it shuts it is back.
pub fn corgi_w_mouth(expr: Expr, pose: &Pose) -> bool {
    expr != Expr::Yawn || pose.yawn.is_some_and(|a| a <= 0.0)
}

/// The wave paw's turn about `CORGI_PAW_PIVOT`, in degrees.
pub fn corgi_paw_turn(pose: &Pose) -> f32 {
    CORGI_PAW_TURN.0 + CORGI_PAW_TURN.1 * if pose.waving { pose.wave } else { 0.0 }
}

/// `m` applied to a point (row vector, as Direct2D).
fn apply(m: &Matrix3x2, (x, y): (f32, f32)) -> (f32, f32) {
    (x * m.M11 + y * m.M21 + m.M31, x * m.M12 + y * m.M22 + m.M32)
}

/// Grid points of the corgi's head, both ears and the folded flap at their
/// pose (each with its `CORGI_EAR_STROKE`), and the wave paw on `Expr::Wave`;
/// the clamp tests and the halo read it.
pub fn corgi_outline(expr: Expr, pose: &Pose) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    sample(CORGI_HEAD, 16, &mut out);
    let ears = corgi_ears(expr, pose);
    let r = CORGI_EAR_STROKE / 2.0;
    for (left, shapes) in [(true, &[CORGI_EAR_L][..]), (false, &[CORGI_EAR_R, CORGI_FLAP][..])] {
        let xf = corgi_ear_xf(left, ears);
        for segs in shapes {
            let mut pts = Vec::new();
            sample(segs, 12, &mut pts);
            for p in pts {
                let (x, y) = apply(&xf, p);
                for k in 0..8 {
                    let g = k as f32 * std::f32::consts::FRAC_PI_4;
                    out.push((x + r * g.cos(), y + r * g.sin()));
                }
            }
        }
    }
    if expr == Expr::Wave {
        let (cx, cy, rx, ry) = CORGI_PAW;
        let pivot = Vector2::new(CORGI_PAW_PIVOT.0, CORGI_PAW_PIVOT.1);
        let turn = Matrix3x2::rotation_around(corgi_paw_turn(pose), pivot);
        for k in 0..16 {
            let g = k as f32 * std::f32::consts::PI / 8.0;
            out.push(apply(&turn, (cx + rx * g.cos(), cy + ry * g.sin())));
        }
    }
    out
}

/// Channel-wise blend of `a` toward `b` by `t` (0 is `a`, 1 is `b`).
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |sh: u32| {
        let (x, y) = (((a >> sh) & 0xFF) as f32, ((b >> sh) & 0xFF) as f32);
        ((x + (y - x) * t).round().clamp(0.0, 255.0) as u32) << sh
    };
    ch(16) | ch(8) | ch(0)
}

/// The coat at 0.82 of its brightness (spots).
pub fn shade(rgb: u32) -> u32 {
    mix(0, rgb, 0.82)
}

/// The coat 55 % toward white (suckers).
pub fn sucker_rgb(rgb: u32) -> u32 {
    mix(rgb, 0xFFFFFF, 0.55)
}

/// Grid points of the mantle, every arm (quad and curl, with round caps of
/// `ARM_W / 2`) and the suckers; the clamp tests read it.
#[cfg_attr(not(test), allow(dead_code))]
pub fn octopus_outline(expr: Expr, pose: &Pose) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    sample(MANTLE, 16, &mut out);
    let ring = |c: (f32, f32), r: f32, out: &mut Vec<(f32, f32)>| {
        for k in 0..8 {
            let g = k as f32 * std::f32::consts::FRAC_PI_4;
            out.push((c.0 + r * g.cos(), c.1 + r * g.sin()));
        }
    };
    for a in &arms(expr, pose) {
        let mut pts = Vec::new();
        sample(&arm_segs(a), 12, &mut pts);
        for p in pts {
            ring(p, ARM_W / 2.0, &mut out);
        }
        for s in suckers(a) {
            ring(s, SUCKER_R, &mut out);
        }
    }
    out
}

// ---------- the halo ----------

/// The box the see-through halo covers for mascot `m` drawn in `area` (a
/// square), in px, and its corner radius (the cat head's, scaled). The cat:
/// its head (`head_rect`). The falk: the egg's width, from the top of its
/// crest for `expr` and `pose` down to the egg's base. The octopus: the
/// mantle and the arms with their curls, x -3..67, y 9..61; the mantle alone
/// when `pose.bare_octopus`, x 9..55, y 9..46. The corgi: its head, both
/// ears at their pose (the flap and the twitch included) and the wave paw
/// (`corgi_outline`).
pub fn mascot_box(m: Mascot, area: Rect, expr: Expr, pose: &Pose) -> (Rect, f32) {
    let k = area.w / GRID;
    let (x0, y0, x1, y1) = match m {
        Mascot::Cat => return head_rect(area),
        Mascot::Falk => {
            let top = falk_outline(expr, pose).iter().map(|p| p.1).fold(f32::MAX, f32::min);
            (9.0, top, 55.0, 57.0)
        }
        // The mantle alone (a story draws the long arms): x 9..55, y 9..46.
        Mascot::Octopus if pose.bare_octopus => (9.0, 9.0, 55.0, 46.0),
        Mascot::Octopus => (-3.0, 9.0, 67.0, 61.0),
        Mascot::Corgi => corgi_outline(expr, pose).iter().fold(
            (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
            |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)),
        ),
    };
    (
        Rect {
            x: area.x + x0 * k,
            y: area.y + y0 * k,
            w: (x1 - x0) * k,
            h: (y1 - y0) * k,
        },
        HEAD.4 * k,
    )
}

// ---------- painting ----------

/// A falk, octopus or corgi path the painter builds once and keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MascotShape {
    FalkBody,
    /// `CREST[i]`'s feather.
    Feather(usize),
    /// The face mask ellipse clipped to the egg.
    FaceOnBody,
    /// The beak, closed or open (both halves in one path).
    Beak(bool),
    /// A typing feather tip at (0, 0); it is moved to each key.
    Tip,
    Mantle,
    /// The corgi's head (`CORGI_HEAD`), its ears, inner ears and folded
    /// flap (in the grid at rest; the painter turns them), blaze, nose, "w"
    /// mouth (open lines) and tongue.
    CorgiHead,
    CorgiEarL,
    CorgiInL,
    CorgiEarR,
    CorgiFlap,
    CorgiInR,
    CorgiBlaze,
    CorgiNose,
    CorgiMouth,
    CorgiTongue,
    /// Arm `i` of `expr` at rest (`arms(expr, &Pose::default())`).
    Arm(Expr, usize),
}

impl MascotShape {
    fn segments(self) -> Vec<Seg> {
        match self {
            MascotShape::FalkBody | MascotShape::FaceOnBody => FALK_BODY.to_vec(),
            MascotShape::Feather(i) => {
                let (base, tip, w, bend) = CREST[i];
                feather(base, tip, w, bend)
            }
            MascotShape::Beak(open) => falk_beak(open).concat(),
            MascotShape::Tip => feather_tip(0.0, 0.0),
            MascotShape::Mantle => MANTLE.to_vec(),
            MascotShape::CorgiHead => CORGI_HEAD.to_vec(),
            MascotShape::CorgiEarL => CORGI_EAR_L.to_vec(),
            MascotShape::CorgiInL => CORGI_IN_L.to_vec(),
            MascotShape::CorgiEarR => CORGI_EAR_R.to_vec(),
            MascotShape::CorgiFlap => CORGI_FLAP.to_vec(),
            MascotShape::CorgiInR => CORGI_IN_R.to_vec(),
            MascotShape::CorgiBlaze => CORGI_BLAZE.to_vec(),
            MascotShape::CorgiNose => CORGI_NOSE.to_vec(),
            MascotShape::CorgiMouth => CORGI_MOUTH.to_vec(),
            MascotShape::CorgiTongue => CORGI_TONGUE.to_vec(),
            MascotShape::Arm(expr, i) => arm_segs(&arms(expr, &Pose::default())[i]),
        }
    }
}

fn ellipse((cx, cy, rx, ry): (f32, f32, f32, f32)) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE {
        point: Vector2::new(cx, cy),
        radiusX: rx,
        radiusY: ry,
    }
}

impl RobotPainter {
    /// `shape`'s geometry, built the first time it is asked for.
    pub(super) fn mascot_path(&self, shape: MascotShape) -> Option<ID2D1Geometry> {
        if let Some((_, g)) = self.mascot_paths.borrow().iter().find(|(s, _)| *s == shape) {
            return Some(g.clone());
        }
        let built = (|| -> WinResult<ID2D1Geometry> {
            let g: ID2D1Geometry = path(&self.factory, &shape.segments())?.cast()?;
            if shape != MascotShape::FaceOnBody {
                return Ok(g);
            }
            let face: ID2D1Geometry =
                unsafe { self.factory.CreateEllipseGeometry(&ellipse(FALK_FACE))? }.cast()?;
            self.combine(&face, &g, D2D1_COMBINE_MODE_INTERSECT)
        })()
        .ok()?;
        self.mascot_paths.borrow_mut().push((shape, built.clone()));
        Some(built)
    }

    /// The falk in `world`, under its face marks: the crest group, the egg,
    /// the face mask on the egg, and the cheeks in `cheeks` (the head plus
    /// half the eyes' slide).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_falk_body(
        &self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        coat: FalkColor,
        expr: Expr,
        pose: &Pose,
        (world, cheeks): (&Matrix3x2, &Matrix3x2),
        alpha: f32,
    ) {
        let ink = falk_ink(coat);
        let cp = crest_pose(expr, pose);
        let (px, py) = CREST_PIVOT;
        let crest = Matrix3x2::translation(-px, -py)
            * Matrix3x2::scale(cp.scale, cp.scale)
            * Matrix3x2::translation(px, py)
            * Matrix3x2::rotation_around(cp.rot_deg, Vector2::new(px, py))
            * *world;
        unsafe {
            // The glass edge, under the coat: the crest and the egg.
            if let Some((rgb, a, w)) = self.glass_edge(world) {
                brush.SetColor(&solid(rgb, a * alpha));
                rt.SetTransform(&crest);
                rt.DrawEllipse(&ellipse(CREST_BASE), brush, 2.0 * w, None);
                for i in 0..CREST.len() {
                    if let Some(g) = self.mascot_path(MascotShape::Feather(i)) {
                        rt.DrawGeometry(&g, brush, 2.0 * w, &self.round);
                    }
                }
                rt.SetTransform(world);
                if let Some(g) = self.mascot_path(MascotShape::FalkBody) {
                    rt.DrawGeometry(&g, brush, 2.0 * w, &self.round);
                }
            }
            rt.SetTransform(&crest);
            brush.SetColor(&solid(ink.crest, alpha));
            rt.FillEllipse(&ellipse(CREST_BASE), brush);
            for i in 0..CREST.len() {
                if let Some(g) = self.mascot_path(MascotShape::Feather(i)) {
                    rt.FillGeometry(&g, brush, None);
                }
            }
            rt.SetTransform(world);
            if let Some(g) = self.mascot_path(MascotShape::FalkBody) {
                brush.SetColor(&solid(ink.body, alpha));
                rt.FillGeometry(&g, brush, None);
            }
            if let Some(g) = self.mascot_path(MascotShape::FaceOnBody) {
                brush.SetColor(&solid(ink.face, alpha));
                rt.FillGeometry(&g, brush, None);
            }
            if let Some(rgb) = ink.cheek {
                rt.SetTransform(cheeks);
                brush.SetColor(&solid(rgb, alpha));
                for (cx, cy) in FALK_CHEEKS {
                    rt.FillEllipse(&ellipse((cx, cy, CHEEK_R, CHEEK_R)), brush);
                }
            }
        }
    }

    /// The falk's beak, a face mark, in the eyes' transform.
    pub(super) fn paint_falk_beak(
        &self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        expr: Expr,
        pose: &Pose,
        eyes: &Matrix3x2,
        alpha: f32,
    ) {
        if let Some(g) = self.mascot_path(MascotShape::Beak(beak_open(expr, pose))) {
            unsafe {
                rt.SetTransform(eyes);
                brush.SetColor(&solid(FALK_BEAK, alpha));
                rt.FillGeometry(&g, brush, None);
            }
        }
    }

    /// The typing falk's two feather tips on the keys, at the cat's paw
    /// places lifted by `paw_lift`, in `fixed` (the grid, not tilted).
    pub(super) fn paint_falk_tips(
        &self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        coat: FalkColor,
        paw_lift: [f32; 2],
        fixed: &Matrix3x2,
        alpha: f32,
    ) {
        let Some(g) = self.mascot_path(MascotShape::Tip) else {
            return;
        };
        unsafe {
            brush.SetColor(&solid(falk_ink(coat).body, alpha));
            for (i, &(x, y)) in PAWS.iter().enumerate() {
                rt.SetTransform(&(Matrix3x2::translation(x, y - paw_lift[i]) * *fixed));
                rt.FillGeometry(&g, brush, None);
            }
        }
    }

    /// The octopus in `world`, under its face marks: the six arms, the
    /// mantle, the spots and the suckers. The flush tints the mantle and the
    /// arms; the spots and the suckers keep the coat's own tints.
    /// `pose.bare_octopus` leaves out the arms and their suckers.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_octopus_body(
        &self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        coat: OctopusColor,
        expr: Expr,
        pose: &Pose,
        world: &Matrix3x2,
        alpha: f32,
    ) {
        let base = octopus_rgb(coat);
        let col = mix(base, FLUSH_RGB, pose.flush.clamp(0.0, 1.0));
        let now = arms(expr, pose);
        // At rest the arms are the face's own, kept; moving (dance, greeting,
        // typing) they are built for this frame.
        let still = now == arms(expr, &Pose::default());
        unsafe {
            rt.SetTransform(world);
            // The glass edge, under the coat: every arm, then the mantle.
            if let Some((rgb, a, w)) = self.glass_edge(world) {
                brush.SetColor(&solid(rgb, a * alpha));
                for (i, arm) in now.iter().enumerate().filter(|_| !pose.bare_octopus) {
                    let g = if still {
                        self.mascot_path(MascotShape::Arm(expr, i))
                    } else {
                        path(&self.factory, &arm_segs(arm)).ok().and_then(|g| g.cast().ok())
                    };
                    if let Some(g) = g {
                        rt.DrawGeometry(&g, brush, ARM_W + 2.0 * w, &self.round);
                    }
                }
                if let Some(g) = self.mascot_path(MascotShape::Mantle) {
                    rt.DrawGeometry(&g, brush, 2.0 * w, &self.round);
                }
            }
            brush.SetColor(&solid(col, alpha));
            for (i, arm) in now.iter().enumerate().filter(|_| !pose.bare_octopus) {
                let g = if still {
                    self.mascot_path(MascotShape::Arm(expr, i))
                } else {
                    path(&self.factory, &arm_segs(arm)).ok().and_then(|g| g.cast().ok())
                };
                if let Some(g) = g {
                    rt.DrawGeometry(&g, brush, ARM_W, &self.round);
                }
            }
            if let Some(g) = self.mascot_path(MascotShape::Mantle) {
                rt.FillGeometry(&g, brush, None);
            }
            brush.SetColor(&solid(shade(base), alpha));
            for (cx, cy, r) in OCT_SPOTS {
                rt.FillEllipse(&ellipse((cx, cy, r, r)), brush);
            }
            brush.SetColor(&solid(sucker_rgb(base), alpha));
            for arm in now.iter().filter(|_| !pose.bare_octopus) {
                for (cx, cy) in suckers(arm) {
                    rt.FillEllipse(&ellipse((cx, cy, SUCKER_R, SUCKER_R)), brush);
                }
            }
        }
    }
}

impl RobotPainter {
    /// The corgi in `world`, under the eyes: the left ear, the right ear
    /// with its folded flap (each at `corgi_ears(expr, pose)`), the head,
    /// then, cut to the head by a layer, Merle's patches (in `world`) and the
    /// blush and the white (in `muzzle`, the head plus 0.7 of the eyes'
    /// slide).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_corgi_body(
        &self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        coat: CorgiColor,
        expr: Expr,
        pose: &Pose,
        (world, muzzle): (&Matrix3x2, &Matrix3x2),
        alpha: f32,
    ) {
        let ink = corgi_ink(coat);
        let ears = corgi_ears(expr, pose);
        let outer_r = ink.patch.unwrap_or(ink.head);
        let inner_r = ink.patch.map_or(ink.inner, |p| mix(p, ink.inner, 0.45));
        let left = [(MascotShape::CorgiEarL, ink.head, true), (MascotShape::CorgiInL, ink.inner, false)];
        let right = [
            (MascotShape::CorgiEarR, outer_r, true),
            (MascotShape::CorgiInR, inner_r, false),
            (MascotShape::CorgiFlap, ink.fold, true),
        ];
        unsafe {
            // The glass edge, under the coat: the ears with their strokes,
            // the flap and the head.
            if let Some((rgb, a, w)) = self.glass_edge(world) {
                brush.SetColor(&solid(rgb, a * alpha));
                for (is_left, parts) in [(true, &left[..]), (false, &right[..])] {
                    rt.SetTransform(&(corgi_ear_xf(is_left, ears) * *world));
                    for &(shape, _, _) in parts.iter().filter(|p| p.2) {
                        if let Some(g) = self.mascot_path(shape) {
                            rt.DrawGeometry(&g, brush, CORGI_EAR_STROKE + 2.0 * w, &self.round);
                        }
                    }
                }
                rt.SetTransform(world);
                if let Some(g) = self.mascot_path(MascotShape::CorgiHead) {
                    rt.DrawGeometry(&g, brush, 2.0 * w, &self.round);
                }
            }
            for (is_left, parts) in [(true, &left[..]), (false, &right[..])] {
                rt.SetTransform(&(corgi_ear_xf(is_left, ears) * *world));
                for &(shape, rgb, stroked) in parts {
                    if let Some(g) = self.mascot_path(shape) {
                        brush.SetColor(&solid(rgb, alpha));
                        rt.FillGeometry(&g, brush, None);
                        if stroked {
                            rt.DrawGeometry(&g, brush, CORGI_EAR_STROKE, &self.round);
                        }
                    }
                }
            }
            rt.SetTransform(world);
            let Some(head) = self.mascot_path(MascotShape::CorgiHead) else {
                return;
            };
            brush.SetColor(&solid(ink.head, alpha));
            rt.FillGeometry(&head, brush, None);
            // The marks run off the head as they slide: cut them to it. The
            // mask is in the transform in force at the push (`world`).
            let params = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F {
                    left: -f32::MAX,
                    top: -f32::MAX,
                    right: f32::MAX,
                    bottom: f32::MAX,
                },
                geometricMask: ManuallyDrop::new(Some(head)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            // No layer object: Direct2D manages one (Windows 8 and later).
            rt.PushLayer(&params, None::<&ID2D1Layer>);
            // The layer keeps its own reference while pushed.
            drop(ManuallyDrop::into_inner(params.geometricMask));
            if let Some(rgb) = ink.patch {
                brush.SetColor(&solid(rgb, alpha));
                for (cx, cy, rx, ry, turn) in CORGI_PATCHES {
                    rt.SetTransform(&(Matrix3x2::rotation_around(turn, Vector2::new(cx, cy)) * *world));
                    rt.FillEllipse(&ellipse((cx, cy, rx, ry)), brush);
                }
            }
            rt.SetTransform(muzzle);
            brush.SetColor(&solid(ink.blush, alpha));
            for oval in CORGI_BLUSH {
                rt.FillEllipse(&ellipse(oval), brush);
            }
            brush.SetColor(&solid(ink.white, alpha));
            if let Some(g) = self.mascot_path(MascotShape::CorgiBlaze) {
                rt.FillGeometry(&g, brush, None);
            }
            for oval in CORGI_WHITE {
                rt.FillEllipse(&ellipse(oval), brush);
            }
            rt.PopLayer();
        }
    }

    /// The corgi's face marks over the eyes, in `muzzle`: the tongue (on
    /// Happy, or as a story says: `tongue_out`), the "w" mouth (not while
    /// the yawn's own mouth is open: `corgi_w_mouth`) and the nose.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_corgi_face(
        &self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        coat: CorgiColor,
        expr: Expr,
        pose: &Pose,
        muzzle: &Matrix3x2,
        alpha: f32,
    ) {
        let ink = corgi_ink(coat);
        unsafe {
            rt.SetTransform(muzzle);
            if tongue_out(expr, pose)
                && let Some(g) = self.mascot_path(MascotShape::CorgiTongue)
            {
                brush.SetColor(&solid(CORGI_TONGUE_RGB, alpha));
                rt.FillGeometry(&g, brush, None);
            }
            brush.SetColor(&solid(ink.nose, alpha));
            if corgi_w_mouth(expr, pose)
                && let Some(g) = self.mascot_path(MascotShape::CorgiMouth)
            {
                rt.DrawGeometry(&g, brush, CORGI_MOUTH_W, &self.round);
            }
            if let Some(g) = self.mascot_path(MascotShape::CorgiNose) {
                rt.FillGeometry(&g, brush, None);
            }
        }
    }

    /// The Wave face's raised paw with its white sock, in `world` (it tilts
    /// with the face), turned by `corgi_paw_turn` about `CORGI_PAW_PIVOT`.
    pub(super) fn paint_corgi_paw(
        &self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        coat: CorgiColor,
        pose: &Pose,
        world: &Matrix3x2,
        alpha: f32,
    ) {
        let ink = corgi_ink(coat);
        let pivot = Vector2::new(CORGI_PAW_PIVOT.0, CORGI_PAW_PIVOT.1);
        unsafe {
            rt.SetTransform(&(Matrix3x2::rotation_around(corgi_paw_turn(pose), pivot) * *world));
            brush.SetColor(&solid(ink.head, alpha));
            rt.FillEllipse(&ellipse(CORGI_PAW), brush);
            brush.SetColor(&solid(ink.white, alpha));
            rt.FillEllipse(&ellipse(CORGI_SOCK), brush);
        }
    }

    /// One of the corgi's mini face marks (`PeekMark::CorgiFur`, `CorgiNose`,
    /// `CorgiMouth`) in the current (eyes' grid) transform, which it
    /// restores: the white (the blaze's strip, the blaze, the muzzle moved
    /// up `CORGI_MINI_DY`, the cheeks and the chin as on the head), the nose
    /// or the "w" mouth moved up as far as the muzzle. Any other mark draws
    /// nothing.
    pub(super) unsafe fn fill_corgi_mark(
        &self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        alpha: f32,
        mark: PeekMark,
    ) {
        unsafe {
            let mut t = Matrix3x2::default();
            rt.GetTransform(&mut t);
            let raised = Matrix3x2::translation(0.0, CORGI_MINI_DY) * t;
            match mark {
                PeekMark::CorgiFur { rgb } => {
                    brush.SetColor(&solid(rgb, alpha));
                    let (x, y, w, h) = CORGI_STRIP;
                    let strip = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
                    rt.FillRectangle(&strip, brush);
                    if let Some(g) = self.mascot_path(MascotShape::CorgiBlaze) {
                        rt.FillGeometry(&g, brush, None);
                    }
                    let (cx, cy, rx, ry) = CORGI_WHITE[0];
                    rt.FillEllipse(&ellipse((cx, cy + CORGI_MINI_DY, rx, ry)), brush);
                    for &oval in &CORGI_WHITE[1..] {
                        rt.FillEllipse(&ellipse(oval), brush);
                    }
                }
                PeekMark::CorgiNose { rgb } => {
                    if let Some(g) = self.mascot_path(MascotShape::CorgiNose) {
                        rt.SetTransform(&raised);
                        brush.SetColor(&solid(rgb, alpha));
                        rt.FillGeometry(&g, brush, None);
                    }
                }
                PeekMark::CorgiMouth { rgb } => {
                    if let Some(g) = self.mascot_path(MascotShape::CorgiMouth) {
                        rt.SetTransform(&raised);
                        brush.SetColor(&solid(rgb, alpha));
                        rt.DrawGeometry(&g, brush, CORGI_MOUTH_W, &self.round);
                    }
                }
                PeekMark::Dot { .. } | PeekMark::Beak { .. } => {}
            }
            rt.SetTransform(&t);
        }
    }

    /// The typing corgi's two white paws on the keys, at the cat's paw
    /// places lifted by `paw_lift`, in `fixed` (the grid, not tilted).
    pub(super) fn paint_corgi_paws(
        &self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        coat: CorgiColor,
        paw_lift: [f32; 2],
        fixed: &Matrix3x2,
        alpha: f32,
    ) {
        unsafe {
            rt.SetTransform(fixed);
            brush.SetColor(&solid(corgi_ink(coat).white, alpha));
            for (i, &(x, y)) in PAWS.iter().enumerate() {
                rt.FillEllipse(&ellipse((x, y - paw_lift[i], PAW_RX, PAW_RY)), brush);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corgi_coats_are_the_specs() {
        use CorgiColor::*;
        let ink = |head, inner, white, patch: Option<u32>| CorgiInk {
            head,
            inner,
            white,
            nose: 0x33231C,
            patch,
            blush: mix(head, 0xE8607A, 0.5),
            fold: mix(patch.unwrap_or(head), 0x000000, 0.14),
        };
        assert_eq!(corgi_ink(Jeruk), ink(0xF5873A, 0xFFC2A2, 0xFFFAF3, None));
        assert_eq!(corgi_ink(Karamel), ink(0xDB9450, 0xF6C99E, 0xFFF8EE, None));
        assert_eq!(corgi_ink(Merle), ink(0xA9B4C6, 0xEFC3C9, 0xFFFAF3, Some(0x4A5168)));
        assert_eq!(corgi_ink(Krem), ink(0xEEC68C, 0xFFC4B4, 0xFFFBF4, None));
        // The two mixes, pinned: (blush, folded ear flap) per coat.
        let mixed = [Jeruk, Karamel, Merle, Krem].map(|c| (corgi_ink(c).blush, corgi_ink(c).fold));
        assert_eq!(
            mixed,
            [(0xEF745A, 0xD37432), (0xE27A65, 0xBC7F45), (0xC98AA0, 0x404659), (0xEB9383, 0xCDAA78)]
        );
    }

    #[test]
    fn the_corgi_head_is_round_and_widest_low() {
        let mut pts = Vec::new();
        sample(CORGI_HEAD, 16, &mut pts);
        let (l, t, r, b) = pts.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, p| {
            (a.0.min(p.0), a.1.min(p.1), a.2.max(p.0), a.3.max(p.1))
        });
        assert!((l - 7.0).abs() < 0.01 && (r - 57.0).abs() < 0.01, "{l}..{r}");
        assert!((t - 26.5).abs() < 0.01 && (b - 58.5).abs() < 0.01, "{t}..{b}");
    }

    #[test]
    fn the_crest_carries_the_mood() {
        let p = Pose::default();
        let c = |e| crest_pose(e, &p);
        assert_eq!((c(Expr::Idle).rot_deg, c(Expr::Idle).scale), (10.0, 1.0));
        assert_eq!((c(Expr::Happy).rot_deg, c(Expr::Happy).scale), (2.0, 1.08));
        assert_eq!((c(Expr::Alert).rot_deg, c(Expr::Alert).scale), (-4.0, 1.22));
        assert_eq!((c(Expr::Sleep).rot_deg, c(Expr::Sleep).scale), (62.0, 0.8));
        assert_eq!((c(Expr::Sad).rot_deg, c(Expr::Sad).scale), (46.0, 0.75));
        for e in [Expr::Focus, Expr::Think, Expr::Typing] { assert_eq!(c(e).rot_deg, 10.0); }
        assert_eq!(c(Expr::Music).rot_deg, 6.0); // at rest, not dancing
        let dancing = Pose { dancing: true, beat: std::f32::consts::FRAC_PI_2, ..Pose::default() };
        assert!((crest_pose(Expr::Music, &dancing).rot_deg - 15.0).abs() < 1e-4); // 6 + 9·sin
        let waving = Pose { waving: true, wave: -1.0, ..Pose::default() };
        assert!((crest_pose(Expr::Wave, &waving).rot_deg - 0.0).abs() < 1e-4); // 10 + 10·wave
    }

    #[test]
    fn the_falk_crest_droops_by_the_hour() {
        let p = Pose::default();
        let c = |e| (crest_pose(e, &p).rot_deg, crest_pose(e, &p).scale);
        assert_eq!(c(Expr::Drowsy), (30.0, 0.92));
        assert_eq!(c(Expr::Yawn), (38.0, 0.9));
        assert_eq!(c(Expr::Doze), (50.0, 0.85));
        assert_eq!(c(Expr::Sleep), (62.0, 0.8));
        assert!(beak_open(Expr::Yawn, &Pose::default()));
        assert!(!beak_open(Expr::Yawn, &Pose { yawn: Some(0.1), ..Pose::default() }));
    }

    #[test]
    fn the_octopus_curls_more_each_hour() {
        let p = Pose::default();
        for (e, curl) in [(Expr::Drowsy, 1.2), (Expr::Yawn, 1.2), (Expr::Doze, 1.5), (Expr::Sleep, 1.8)] {
            assert!(arms(e, &p).iter().all(|a| a.curl == curl), "{e:?}");
        }
    }

    #[test]
    fn falk_coats_are_the_specs() {
        assert_eq!(falk_ink(FalkColor::Lutino), FalkInk { body: 0xF1E4A2, face: 0xF6D04A, crest: 0xF6D04A, cheek: Some(0xEC6B3A) });
        // Kuning (stored as `Grey`): yellow all over.
        assert_eq!(falk_ink(FalkColor::Grey), FalkInk { body: 0xF2D35A, face: 0xF2D35A, crest: 0xE9CF62, cheek: Some(0xEC6B3A) });
        assert_eq!(falk_ink(FalkColor::WhiteFace), FalkInk { body: 0x9A959C, face: 0xF4EFE6, crest: 0xE4DED6, cheek: None });
    }

    #[test]
    fn the_kuning_head_has_no_band_under_the_mask() {
        // The head egg is drawn in `body` and the mask in `face`; where they
        // differed, a band showed under the cheeks (the "beard").
        let k = falk_ink(FalkColor::Grey);
        assert_eq!(k.body, k.face);
    }

    #[test]
    fn the_falk_outline_holds_the_crest_tip_and_the_body() {
        let o = falk_outline(Expr::Idle, &Pose::default());
        let top = o.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        let bottom = o.iter().map(|p| p.1).fold(f32::MIN, f32::max);
        assert!(top < 8.0, "the crest reaches near the grid top, got {top}");
        assert!((bottom - 57.0).abs() < 0.5);
        // the Alert crest is the tallest
        let alert = falk_outline(Expr::Alert, &Pose::default()).iter().map(|p| p.1).fold(f32::MAX, f32::min);
        assert!(alert < top);
    }

    #[test]
    fn the_beak_opens_to_sing_and_on_alert() {
        assert!(beak_open(Expr::Sing, &Pose::default()));
        assert!(beak_open(Expr::Alert, &Pose::default()));
        assert!(!beak_open(Expr::Music, &Pose::default()));
        assert!(beak_open(Expr::Music, &Pose { dancing: true, ..Pose::default() }));
        assert_eq!(falk_beak(false).len(), 1);
        assert_eq!(falk_beak(true).len(), 2);
    }

    #[test]
    fn octopus_arms_mirror_and_rest_on_the_floor() {
        let a = arms(Expr::Idle, &Pose::default());
        assert_eq!(a[0].start, (19.0, 42.0)); assert_eq!(a[0].end, (3.0, 54.0));
        assert_eq!(a[2].end, (21.0, 58.5));
        for i in 0..3 { assert_eq!(a[i + 3].start.0, 64.0 - a[i].start.0); assert_eq!(a[i + 3].end, (64.0 - a[i].end.0, a[i].end.1)); }
        assert!(a.iter().all(|x| x.curl == 1.0));
    }

    #[test]
    fn octopus_arms_carry_the_mood() {
        let p = Pose::default();
        assert!(arms(Expr::Happy, &p).iter().all(|x| x.curl == 1.25));
        assert!(arms(Expr::Alert, &p)[0].end.0 < 3.0 && arms(Expr::Alert, &p)[0].curl == 1.3);
        assert!(arms(Expr::Sad, &p).iter().all(|x| x.curl == 0.4));
        assert!(arms(Expr::Sleep, &p).iter().all(|x| x.curl == 1.8)); // coiled
        let wave = arms(Expr::Wave, &Pose { waving: true, wave: 0.0, ..p });
        assert_eq!(wave[3].end, (60.0, 28.0));
        let typing = arms(Expr::Typing, &Pose { paw_lift: [1.6, 0.0], ..p });
        assert_eq!(typing[0].end, (1.0, 53.0 - 1.6)); assert_eq!(typing[1].end, (9.5, 53.0));
    }

    #[test]
    fn the_dancing_arms_sway_with_a_190_ms_phase() {
        // beat = pi * t / BEAT_MS, so t = 190 ms gives sin(1 + i*1.4 + side).
        let beat = std::f32::consts::PI * 190.0 / crate::ui::robot::BEAT_MS as f32;
        let rest = arms(Expr::Music, &Pose::default());
        let dance = arms(Expr::Music, &Pose { dancing: true, beat, ..Pose::default() });
        for side in 0..2 {
            for i in 0..3 {
                let k = side * 3 + i;
                let want = 2.0 * (1.0 + i as f32 * 1.4 + side as f32).sin();
                let got = dance[k].end.0 - rest[k].end.0;
                assert!((got - want).abs() < 1e-4, "arm {k}: {got} vs {want}");
            }
        }
    }

    #[test]
    fn octopus_coats_and_tints() {
        assert_eq!(octopus_rgb(OctopusColor::Coral), 0xE87C8E);
        assert_eq!(octopus_rgb(OctopusColor::Blue), 0x5FA8C9);
        assert_eq!(mix(0xE87C8E, FLUSH_RGB, 0.0), 0xE87C8E);
        assert_eq!(mix(0xE87C8E, FLUSH_RGB, 1.0), FLUSH_RGB);
    }

    use crate::theme::{CatAccessory, Mascot};
    use crate::ui::cat_style::{CatLook, solid};
    use crate::ui::geometry::Rect;
    use crate::ui::robot::RobotPainter;

    fn painter() -> RobotPainter {
        use windows::Win32::Graphics::Direct2D::{
            D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1CreateFactory, ID2D1Factory,
        };
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.expect("factory");
        RobotPainter::new(&factory).expect("painter")
    }

    /// The mascot painted into a 64 x 64 px area (one px per grid unit) on
    /// black, by Direct2D's software rasterizer into a WIC bitmap: no window.
    /// Each pixel is `0xRRGGBB`.
    fn render(look: CatLook, expr: Expr, pose: Pose) -> Vec<u32> {
        render_on(&painter(), look, expr, pose)
    }

    /// `render` with `painter` (and its factory), so a test can read its caches.
    fn render_on(painter: &RobotPainter, look: CatLook, expr: Expr, pose: Pose) -> Vec<u32> {
        render_in(painter, look, expr, pose, 64, 0.0)
    }

    /// `render_on` on a `size` px square canvas, the 64-unit area at (`at`,
    /// `at`): room for ink that leaves the area.
    fn render_in(painter: &RobotPainter, look: CatLook, expr: Expr, pose: Pose, size: u32, at: f32) -> Vec<u32> {
        render_area(painter, look, expr, pose, size, Rect { x: at, y: at, w: 64.0, h: 64.0 })
    }

    /// The mascot painted into `area` on a `size` px square canvas.
    fn render_area(painter: &RobotPainter, look: CatLook, expr: Expr, pose: Pose, size: u32, area: Rect) -> Vec<u32> {
        use windows::Win32::Graphics::Direct2D::Common::{
            D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
        };
        use windows::Win32::Graphics::Direct2D::{
            D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
        };
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
        use windows::Win32::Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
            WICBitmapCacheOnLoad,
        };
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .expect("wic");
            let bitmap = wic
                .CreateBitmap(size, size, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)
                .expect("bitmap");
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let rt = painter
                .factory
                .CreateWicBitmapRenderTarget(&bitmap, &props)
                .expect("target");
            let brush = rt.CreateSolidColorBrush(&solid(0, 1.0), None).expect("brush");
            rt.BeginDraw();
            rt.Clear(Some(&solid(0x000000, 1.0)));
            painter.paint(&rt, &brush, area, expr, pose, 1.0, look);
            rt.EndDraw(None, None).expect("end draw");
            let mut out = vec![0u8; (size * size * 4) as usize];
            bitmap.CopyPixels(std::ptr::null(), size * 4, &mut out).expect("pixels");
            out.chunks(4)
                .map(|p| (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32)
                .collect()
        }
    }

    fn px(img: &[u32], x: u32, y: u32) -> u32 {
        img[(y * 64 + x) as usize]
    }

    #[track_caller]
    fn assert_near(got: u32, want: u32) {
        let off = [16, 8, 0]
            .iter()
            .map(|s| (((got >> s) & 0xFF) as i32 - ((want >> s) & 0xFF) as i32).abs())
            .max()
            .unwrap();
        assert!(off <= 6, "got #{got:06X}, want #{want:06X}");
    }

    fn corgi(c: CorgiColor) -> CatLook {
        CatLook { mascot: Mascot::Corgi, corgi: c, ..CatLook::default() }
    }

    fn falk(c: FalkColor) -> CatLook {
        CatLook { mascot: Mascot::Falk, falk: c, ..CatLook::default() }
    }

    /// `a` and `b` agree on every pixel of the 64 px image in `xs` x `ys`.
    fn region_eq(a: &[u32], b: &[u32], xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) -> bool {
        ys.clone().all(|y| xs.clone().all(|x| px(a, x, y) == px(b, x, y)))
    }

    fn octopus(c: OctopusColor) -> CatLook {
        CatLook { mascot: Mascot::Octopus, octopus: c, ..CatLook::default() }
    }

    #[test]
    fn the_falk_paints_its_coat_and_face() {
        let img = render(falk(FalkColor::Lutino), Expr::Idle, Pose::default());
        // (16, 45), not (15, 44): the face ellipse's edge at y 44 is x 15.2.
        assert_near(px(&img, 16, 45), 0xEC6B3A); // a cheek
        assert_near(px(&img, 32, 28), 0xF6D04A); // the face mask
        assert_near(px(&img, 32, 55), 0xF1E4A2); // the body below the mask
        assert_near(px(&img, 24, 40), 0x17120F); // an eye
        assert_near(px(&img, 32, 46), 0xD9978F); // the beak
        let white = render(falk(FalkColor::WhiteFace), Expr::Idle, Pose::default());
        assert_near(px(&white, 17, 44), 0xF4EFE6); // no cheek on Muka putih
    }

    #[test]
    fn the_octopus_paints_low_eyes_arms_and_flush() {
        let img = render(octopus(OctopusColor::Coral), Expr::Idle, Pose::default());
        assert_near(px(&img, 32, 20), 0xE87C8E);
        assert_near(px(&img, 24, 37), 0x17120F); // eyes lifted by 3
        // Only the lifted pill (y 32..42) covers (24, 33); the cat's (35..45)
        // would cover (24, 44) and not this one.
        assert_near(px(&img, 24, 33), 0x17120F);
        assert_near(px(&img, 24, 44), 0xE87C8E);
        // (4, 52), not (5, 53): the arm's t 0.8 sucker at (5.2, 54.2) covers (5, 53).
        assert_near(px(&img, 4, 52), 0xE87C8E); // an outer arm on the floor
        let red = render(
            octopus(OctopusColor::Coral),
            Expr::Alert,
            Pose { flush: 1.0, ..Pose::default() },
        );
        assert_near(px(&red, 32, 20), FLUSH_RGB);
    }

    #[test]
    fn the_corgi_paints_its_coat_ears_and_face() {
        let ink = corgi_ink(CorgiColor::Jeruk);
        let img = render(corgi(CorgiColor::Jeruk), Expr::Idle, Pose::default());
        assert_near(px(&img, 10, 22), 0xF5873A); // the standing ear, outside its inner
        assert_near(px(&img, 16, 20), 0xFFC2A2); // the left inner ear
        assert_near(px(&img, 53, 30), 0xF5873A); // the right ear, beside the head
        assert_near(px(&img, 47, 24), 0xFFC2A2); // the right inner ear
        assert_near(px(&img, 58, 18), ink.fold); // the folded flap, a little darker
        assert_near(px(&img, 18, 45), 0xF5873A); // the head
        assert_near(px(&img, 32, 33), 0xFFFAF3); // the blaze
        assert_near(px(&img, 35, 48), 0xFFFAF3); // the muzzle
        assert_near(px(&img, 32, 52), 0xFFFAF3); // the cheeks under the mouth, no tongue
        assert_near(px(&img, 24, 40), 0x17120F); // an eye
        assert_near(px(&img, 32, 47), 0x33231C); // the nose
        assert_near(px(&img, 13, 49), ink.blush); // a blush, the coat 50 % toward #E8607A
        assert_eq!(ink.blush, 0xEF745A);
        // The tongue is 2.2 units wide, so no pixel is all tongue: pink, not white.
        let pink = |t: u32| (t >> 16) > 0xC0 && (t >> 8 & 0xFF) < 0xB0;
        let happy = render(corgi(CorgiColor::Jeruk), Expr::Happy, Pose::default());
        assert!(pink(px(&happy, 32, 52)), "#{:06X}", px(&happy, 32, 52));
        let story = render(corgi(CorgiColor::Jeruk), Expr::Idle, Pose { tongue: Some(true), ..Pose::default() });
        assert!(pink(px(&story, 32, 52)));
        let shut = render(corgi(CorgiColor::Jeruk), Expr::Happy, Pose { tongue: Some(false), ..Pose::default() });
        assert_near(px(&shut, 32, 52), 0xFFFAF3);
    }

    /// On Yawn the "w" mouth gives way to the shared yawning mouth, moved
    /// below the nose; no tongue.
    #[test]
    fn the_yawning_corgi_opens_its_mouth_below_the_nose() {
        let look = corgi(CorgiColor::Jeruk);
        let still = render(look, Expr::Yawn, Pose::default());
        assert_near(px(&still, 32, 47), 0x33231C); // the nose, uncovered
        assert_near(px(&still, 32, 53), 0x17120F); // the open mouth under it
        assert_near(px(&still, 30, 51), 0x17120F); // where the "w" would be, inside the mouth
        assert_near(px(&still, 32, 57), 0xFFFAF3); // below it, the chin's white
        // A story's tongue does not show in the yawn.
        assert_eq!(still, render(look, Expr::Yawn, Pose { tongue: Some(true), ..Pose::default() }));
    }

    /// Before the yawn opens and once it has shut again the corgi keeps its
    /// "w" mouth; while the yawn is open (or in the still pose) only the
    /// yawning mouth shows. Never a tongue.
    #[test]
    fn the_corgi_keeps_its_w_mouth_while_the_yawn_is_shut() {
        let look = corgi(CorgiColor::Jeruk);
        let yawn = |a: Option<f32>, tongue| render(look, Expr::Yawn, Pose { yawn: a, tongue, ..Pose::default() });
        let red = |img: &[u32], x, y| px(img, x, y) >> 16;
        // (32, 49): the "w"'s stem under the nose, above a half-open yawn.
        let shut = yawn(Some(0.0), None);
        assert!(red(&shut, 32, 49) < 0x90, "the stem: #{:06X}", px(&shut, 32, 49));
        assert_near(px(&shut, 32, 53), 0xFFFAF3); // no yawning mouth
        assert_eq!(shut, yawn(Some(-0.3), None), "shut is shut");
        assert_eq!(shut, yawn(Some(0.0), Some(true)), "no tongue");
        let half = yawn(Some(0.5), None);
        assert!(red(&half, 32, 49) > 0xE0, "no stem: #{:06X}", px(&half, 32, 49));
        assert_near(px(&half, 32, 52), 0x17120F); // the yawning mouth, half open
        assert_eq!(half, yawn(Some(0.5), Some(true)), "no tongue");
        let still = yawn(None, None);
        assert_near(px(&still, 32, 50), 0x17120F); // the full yawn covers the stem
    }

    #[test]
    fn the_merle_corgi_has_its_patches_and_a_dark_ear() {
        let img = render(corgi(CorgiColor::Merle), Expr::Idle, Pose::default());
        assert_near(px(&img, 15, 33), 0x4A5168); // the big patch over the left eye's corner
        assert_near(px(&img, 49, 37), 0x4A5168); // the small patch on the right cheek
        assert_near(px(&img, 53, 30), 0x4A5168); // the right ear is the patch colour
        assert_near(px(&img, 47, 24), 0x948494); // its inner ear: patch 45 % toward #EFC3C9
        assert_near(px(&img, 16, 20), 0xEFC3C9); // the left inner ear
        assert_near(px(&img, 10, 22), 0xA9B4C6); // the left ear is the coat
        assert_near(px(&img, 58, 18), corgi_ink(CorgiColor::Merle).fold);
    }

    #[test]
    fn the_folded_ear_stays_folded_in_every_face() {
        for c in [CorgiColor::Jeruk, CorgiColor::Merle] {
            let fold = corgi_ink(c).fold;
            for e in Expr::ALL {
                let img = render(corgi(c), e, Pose::default());
                let n = img.iter().filter(|&&p| [16, 8, 0].iter().all(|s| ((p >> s) & 0xFF).abs_diff((fold >> s) & 0xFF) <= 6)).count();
                assert!(n > 10, "{c:?} {e:?}: {n} fold pixels");
            }
        }
    }

    #[test]
    fn the_white_and_the_blush_slide_inside_the_head() {
        let look = corgi(CorgiColor::Jeruk);
        // 12 dip of eye slide at one px per unit: the face group slides 8.4.
        let far = render(look, Expr::Idle, Pose { eye_dx_dip: 12.0, ..Pose::default() });
        assert_near(px(&far, 58, 49), 0x000000); // the blush would be here, past the head's edge
        assert_near(px(&far, 22, 49), corgi_ink(CorgiColor::Jeruk).blush); // it moved
        assert_near(px(&far, 13, 49), 0xF5873A);
        // The head's mask is taken in the transform in force at the push, so
        // it follows the head wherever and however large it is drawn.
        let p = painter();
        let blush = corgi_ink(CorgiColor::Jeruk).blush;
        let at = |img: &[u32], x: u32, y: u32| img[(y * 192 + x) as usize];
        // Offset: the grid's origin at (64, 64).
        let moved = render_in(&p, look, Expr::Idle, Pose::default(), 192, 64.0);
        assert_near(at(&moved, 64 + 32, 64 + 33), 0xFFFAF3); // the blaze
        assert_near(at(&moved, 64 + 13, 64 + 49), blush);
        // Offset and scaled twice: grid (x, y) is px (32 + 2x, 16 + 2y).
        let area = Rect { x: 32.0, y: 16.0, w: 128.0, h: 128.0 };
        let big = render_area(&p, look, Expr::Idle, Pose::default(), 192, area);
        assert_near(at(&big, 96, 82), 0xFFFAF3); // the blaze at (32, 33)
        assert_near(at(&big, 59, 114), blush); // the blush at (13.6, 49.2)
        // 24 dip of eye slide at k 2 is 12 units: the blush moves 8.4 and
        // is still cut at the head's edge.
        let far = render_area(&p, look, Expr::Idle, Pose { eye_dx_dip: 24.0, ..Pose::default() }, 192, area);
        assert_near(at(&far, 76, 114), blush); // the left blush at x 22
        assert_near(at(&far, 148, 114), 0x000000); // the right one, past the edge at x 58
    }

    #[test]
    fn the_left_ear_twitches_while_the_eyes_are_shut() {
        let look = corgi(CorgiColor::Jeruk);
        let shut = Pose { blink: true, ..Pose::default() };
        let (open, closed) = (render(look, Expr::Idle, Pose::default()), render(look, Expr::Idle, shut));
        assert!(!region_eq(&open, &closed, 0..30, 0..26), "the left ear turned");
        assert!(region_eq(&open, &closed, 34..64, 0..26), "the right ear did not");
        // Sad's ears already droop: no twitch.
        assert!(region_eq(&render(look, Expr::Sad, Pose::default()), &render(look, Expr::Sad, shut), 0..64, 0..26));
    }

    #[test]
    fn the_ears_flap_and_the_paw_waves() {
        let look = corgi(CorgiColor::Karamel);
        let flap = Pose { ear_flap: crate::ui::robot::FLAP_DEG, ..Pose::default() };
        assert!(!region_eq(&render(look, Expr::Happy, Pose::default()), &render(look, Expr::Happy, flap), 0..64, 0..30));
        let wave = |w: f32| render(look, Expr::Wave, Pose { waving: true, wave: w, ..Pose::default() });
        assert_ne!(wave(-1.0), wave(1.0), "the paw swings");
        let idle = render(look, Expr::Idle, Pose::default());
        let ink = corgi_ink(CorgiColor::Karamel);
        let white = |p: u32| [16, 8, 0].iter().all(|s| ((p >> s) & 0xFF).abs_diff((ink.white >> s) & 0xFF) <= 6);
        assert!(wave(0.0).iter().zip(&idle).any(|(w, i)| w != i && white(*w)), "a white sock on the paw");
    }

    #[test]
    fn the_typing_corgi_rests_white_paws_on_the_keys() {
        let look = corgi(CorgiColor::Jeruk);
        let img = render(look, Expr::Typing, Pose::default());
        for (x, y) in PAWS {
            assert_near(px(&img, x.round() as u32, y.round() as u32), 0xFFFAF3);
        }
    }

    #[test]
    fn the_cat_ignores_the_other_mascots_pose_fields() {
        let busy = Pose { flush: 1.0, hop_px: 0.0, waving: true, wave: 1.0, beat: 1.0, ear_flap: 26.0, tongue: Some(true), ..Pose::default() };
        let a = render(CatLook::default(), Expr::Idle, Pose::default());
        let b = render(CatLook::default(), Expr::Idle, busy);
        assert_eq!(a, b);
        // The falk and the octopus ignore the corgi's fields as well.
        for look in [falk(FalkColor::Lutino), octopus(OctopusColor::Coral)] {
            let corgi_only = Pose { ear_flap: 26.0, tongue: Some(true), ..Pose::default() };
            assert_eq!(render(look, Expr::Idle, Pose::default()), render(look, Expr::Idle, corgi_only));
        }
    }

    #[test]
    fn every_mascot_paints_every_face_and_accessory() {
        for m in Mascot::ALL {
            for e in Expr::ALL {
                for acc in CatAccessory::ALL {
                    let look = CatLook { mascot: *m, accessory: *acc, ..CatLook::default() };
                    render(look, e, Pose::default()); // no panic, EndDraw Ok
                }
            }
        }
    }

    #[test]
    fn the_bandana_is_painted_under_every_chin() {
        use crate::ui::cat_style::bandana_fit;
        for &m in Mascot::ALL {
            let ((_, ky), _) = bandana_fit(m);
            let row = (ky + 2.0) as u32;
            let with = render(CatLook { mascot: m, accessory: CatAccessory::Bandana, ..CatLook::default() }, Expr::Idle, Pose::default());
            let without = render(CatLook { mascot: m, ..CatLook::default() }, Expr::Idle, Pose::default());
            assert_near(px(&with, 32, row), 0xD23F6A);
            assert_ne!(px(&without, 32, row), px(&with, 32, row), "{m:?}");
        }
    }

    #[test]
    fn still_paths_are_built_once_and_moving_arms_are_not_kept() {
        let p = painter();
        let count = || p.mascot_paths.borrow().len();
        for look in [falk(FalkColor::Grey), octopus(OctopusColor::Blue)] {
            render_on(&p, look, Expr::Typing, Pose::default());
        }
        for c in [CorgiColor::Jeruk, CorgiColor::Merle] {
            for e in [Expr::Typing, Expr::Happy, Expr::Wave, Expr::Yawn] {
                render_on(&p, corgi(c), e, Pose::default());
            }
        }
        let once = count();
        for look in [falk(FalkColor::Lutino), octopus(OctopusColor::Coral)] {
            render_on(&p, look, Expr::Typing, Pose { paw_lift: [1.6, 0.0], ..Pose::default() });
        }
        // Nothing new for a corgi coat, a flap, a twitch, a look or a swing.
        for c in [CorgiColor::Krem, CorgiColor::Karamel] {
            let busy = Pose { ear_flap: 20.0, blink: true, eye_dx_dip: 4.0, waving: true, wave: 0.5, ..Pose::default() };
            for e in [Expr::Typing, Expr::Happy, Expr::Wave, Expr::Yawn] {
                render_on(&p, corgi(c), e, busy);
            }
        }
        assert_eq!(count(), once, "a coat or a lifted tip builds nothing new");
        let dancing = |beat| Pose { beat, ..Pose::default() }.dance(1.0, 0.5, 0.0);
        let still = render_on(&p, octopus(OctopusColor::Coral), Expr::Music, Pose::default());
        let a = render_on(&p, octopus(OctopusColor::Coral), Expr::Music, dancing(0.3));
        let b = render_on(&p, octopus(OctopusColor::Coral), Expr::Music, dancing(1.9));
        assert_ne!(a, b, "the dancing arms sway");
        assert_ne!(still, a);
        let music = count();
        render_on(&p, octopus(OctopusColor::Coral), Expr::Music, dancing(2.7));
        assert_eq!(count(), music, "moving arms are built for the frame, not kept");
    }

    #[test]
    fn the_octopus_marks_are_espresso_and_nothing_wears_the_black_cats_rim() {
        use crate::theme::CatColor;
        for &color in CatColor::ALL {
            for m in [Mascot::Falk, Mascot::Octopus, Mascot::Corgi] {
                let look = CatLook { mascot: m, color, ..CatLook::default() };
                assert_eq!(look.eye_rgb(), 0x17120F, "{m:?} {color:?}");
                assert_eq!(look.rim(), None, "{m:?} {color:?}");
            }
        }
    }

    #[test]
    fn the_halo_box_holds_each_mascot() {
        let area = Rect { x: 10.0, y: 0.0, w: 32.0, h: 32.0 };
        let p = Pose::default();
        assert_eq!(mascot_box(Mascot::Cat, area, Expr::Idle, &p), crate::ui::robot::head_rect(area));
        let (o, r) = mascot_box(Mascot::Octopus, area, Expr::Idle, &p);
        assert_eq!((o.x, o.y, o.w, o.h, r), (8.5, 4.5, 35.0, 26.0, 8.5));
        let (f, _) = mascot_box(Mascot::Falk, area, Expr::Idle, &p);
        assert_eq!((f.x, f.w), (14.5, 23.0));
        assert!((f.y + f.h - 28.5).abs() < 1e-4);
        assert!(f.y < 4.0, "the crest is inside: {}", f.y);
        let (alert, _) = mascot_box(Mascot::Falk, area, Expr::Alert, &p);
        assert!(alert.y < f.y, "the Alert crest stands taller");
        let o = corgi_outline(Expr::Idle, &p);
        let (l, t, r, b) = o.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, q| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1)));
        let (c, cr) = mascot_box(Mascot::Corgi, area, Expr::Idle, &p);
        for (got, want) in [(c.x, 10.0 + l / 2.0), (c.y, t / 2.0), (c.x + c.w, 10.0 + r / 2.0), (c.y + c.h, b / 2.0), (cr, 8.5)] {
            assert!((got - want).abs() < 1e-4, "{got} {want}");
        }
        assert!(c.y < 4.0, "the ears are inside: {}", c.y);
        let (alert, _) = mascot_box(Mascot::Corgi, area, Expr::Alert, &p);
        assert!(alert.y < c.y, "the Alert ears stand taller");
    }

    #[test]
    fn the_octopus_outline_holds_the_mantle_and_the_curls() {
        let o = octopus_outline(Expr::Idle, &Pose::default());
        let (l, r) = o.iter().fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.0), r.max(p.0)));
        assert!(l < 3.0 && r > 61.0, "arms reach the sides: {l}..{r}");
        assert!(o.iter().any(|p| p.1 < 10.0)); // the mantle top
    }

    #[test]
    fn the_corgi_ears_carry_the_mood() {
        use std::f32::consts::FRAC_PI_2;
        let p = Pose::default();
        let e = |x| corgi_ears(x, &p);
        let ears = |up, l, r| CorgiEars { up, left_deg: l, right_deg: r };
        assert_eq!(e(Expr::Idle), ears(0.0, 0.0, 0.0));
        assert_eq!(e(Expr::Alert), ears(4.0, 0.0, 0.0));
        assert_eq!(e(Expr::Sleep), ears(0.0, 24.0, 24.0));
        assert_eq!(e(Expr::Sad), ears(0.0, 32.0, 32.0));
        assert_eq!(e(Expr::Happy), ears(0.0, 6.0, 6.0));
        for x in [Expr::Focus, Expr::Music, Expr::Sing, Expr::Think, Expr::Wave, Expr::Typing] {
            assert_eq!(e(x), e(Expr::Idle), "{x:?}");
        }
        // The dance bounces both ears out with the beat, on Music and Sing only.
        let dancing = Pose { dancing: true, beat: FRAC_PI_2, ..p };
        assert_eq!(corgi_ears(Expr::Music, &dancing), ears(0.0, 6.0, 6.0));
        assert_eq!(corgi_ears(Expr::Sing, &Pose { beat: -FRAC_PI_2, ..dancing }), ears(0.0, 6.0, 6.0));
        assert_eq!(corgi_ears(Expr::Idle, &dancing), e(Expr::Idle));
        // The flap and a story's bounce add to both ears, either way.
        assert_eq!(corgi_ears(Expr::Happy, &Pose { ear_flap: 26.0, ..p }), ears(0.0, 32.0, 32.0));
        assert_eq!(corgi_ears(Expr::Idle, &Pose { ear_flap: -5.0, ..p }), ears(0.0, -5.0, -5.0));
        // The twitch: the standing left ear only, only while shut.
        let shut = Pose { blink: true, ..p };
        for x in [Expr::Idle, Expr::Focus, Expr::Alert, Expr::Think, Expr::Typing] {
            let (o, s) = (e(x), corgi_ears(x, &shut));
            assert_eq!(s, CorgiEars { left_deg: o.left_deg + 10.0, ..o }, "{x:?}");
        }
        for x in [Expr::Sad, Expr::Sleep, Expr::Happy, Expr::Music, Expr::Sing, Expr::Wave] {
            assert_eq!(corgi_ears(x, &shut), e(x), "{x:?}");
        }
    }

    /// The sleep reminder's hours turn the ears out toward Sleep's 24.
    #[test]
    fn the_corgi_ears_droop_by_the_hour() {
        let p = Pose::default();
        let rot = |x| {
            let e = corgi_ears(x, &p);
            assert_eq!((e.up, e.left_deg), (0.0, e.right_deg), "{x:?}");
            e.right_deg
        };
        assert_eq!([Expr::Drowsy, Expr::Yawn, Expr::Doze, Expr::Sleep].map(rot), [12.0, 12.0, 19.0, 24.0]);
        // Drowsy's slow blinks do not twitch an ear that is already out.
        let shut = Pose { blink: true, ..p };
        for x in [Expr::Drowsy, Expr::Yawn, Expr::Doze] {
            assert_eq!(corgi_ears(x, &shut), corgi_ears(x, &p), "{x:?}");
        }
    }

    #[test]
    fn the_ear_transform_stretches_and_turns_about_the_pivot() {
        let at = |m: Matrix3x2, (x, y): (f32, f32)| (x * m.M11 + y * m.M21 + m.M31, x * m.M12 + y * m.M22 + m.M32);
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
        let rest = CorgiEars { up: 0.0, left_deg: 0.0, right_deg: 0.0 };
        for left in [true, false] {
            let pivot = CORGI_PIVOTS[usize::from(!left)];
            assert!(near(at(corgi_ear_xf(left, rest), (14.5, 6.5)), (14.5, 6.5)));
            assert!(near(at(corgi_ear_xf(left, CorgiEars { up: 4.0, ..rest }), pivot), pivot));
        }
        // Up 4 stretches by 1 + 4/26 from the pivot's y.
        let up = at(corgi_ear_xf(true, CorgiEars { up: 4.0, ..rest }), (19.0, 5.0));
        assert!(near(up, (19.0, 31.0 - 26.0 * (1.0 + 4.0 / 26.0))));
        // Outward: the left tip goes left, the right flap's tip goes right and
        // down; each then tucks `CORGI_TUCK` per degree toward the head.
        let l = at(corgi_ear_xf(true, CorgiEars { left_deg: 10.0, ..rest }), (14.5, 6.5));
        assert!(near(l, (10.314 + 0.4, 7.654)), "{l:?}");
        let r = at(corgi_ear_xf(false, CorgiEars { right_deg: 32.0, ..rest }), (63.4, 22.6));
        assert!(near(r, (65.055 - 1.28, 33.627)), "{r:?}");
        // Turned in, no tuck.
        let i = at(corgi_ear_xf(true, CorgiEars { left_deg: -5.0, ..rest }), (19.0, 31.0));
        assert!(near(i, (19.0, 31.0)), "{i:?}");
    }

    #[test]
    fn the_tongue_is_out_on_happy_unless_a_story_says_otherwise() {
        let p = Pose::default();
        assert!(tongue_out(Expr::Happy, &p));
        for x in Expr::ALL.into_iter().filter(|x| *x != Expr::Happy) {
            assert!(!tongue_out(x, &p), "{x:?}");
        }
        assert!(tongue_out(Expr::Idle, &Pose { tongue: Some(true), ..p }));
        assert!(!tongue_out(Expr::Happy, &Pose { tongue: Some(false), ..p }));
        // The yawn's open mouth has no tongue, whatever a story says.
        assert!(!tongue_out(Expr::Yawn, &Pose { tongue: Some(true), ..p }));
    }

    #[test]
    fn the_corgi_outline_holds_the_head_the_ears_and_the_paw() {
        use crate::ui::robot::FLAP_DEG;
        let b = |x, p: &Pose| {
            corgi_outline(x, p).iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, q| {
                (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
            })
        };
        let p = Pose::default();
        let idle = b(Expr::Idle, &p);
        assert!((idle.0 - 7.0).abs() < 0.3, "the head's left: {idle:?}");
        assert!(idle.1 > 6.0 && idle.1 < 7.5, "the ear tips with their stroke: {idle:?}");
        assert!(idle.2 > 63.0 && idle.2 < 64.5, "the folded flap: {idle:?}");
        assert!((idle.3 - 58.5).abs() < 1e-3, "the chin: {idle:?}");
        assert!(b(Expr::Alert, &p).1 < 4.0, "the Alert ears stand taller");
        // Sad's ears turn 32 deg out and tuck 1.28 in (`CORGI_TUCK`).
        let sad = b(Expr::Sad, &p);
        assert!(sad.0 < 2.0 && sad.2 > 64.5 && sad.2 < 66.0, "{sad:?}");
        assert_eq!(b(Expr::Happy, &Pose { ear_flap: FLAP_DEG, ..p }), sad, "a flapping happy corgi reaches as far as a sad one");
        // The wave paw stays left of x 61 at every swing.
        for wave in [-1.0, 0.0, 1.0] {
            let w = b(Expr::Wave, &Pose { waving: true, wave, ..p });
            assert!(w.2 < 64.5, "{wave}: {w:?}");
            assert!(corgi_outline(Expr::Wave, &Pose { waving: true, wave, ..p }).len() > corgi_outline(Expr::Idle, &p).len());
        }
    }

    #[test]
    fn the_octopus_has_its_arms_unless_a_story_asks_for_the_mantle_alone() {
        let coral = octopus(OctopusColor::Coral);
        let with = render(coral, Expr::Idle, Pose::default());
        let bare = render(coral, Expr::Idle, Pose { bare_octopus: true, ..Pose::default() });
        // The default is the sitting octopus: an outer arm on the floor.
        assert_near(px(&with, 4, 52), 0xE87C8E);
        // Bare: no arm, no sucker; the mantle, its spots and the eyes stay.
        assert_near(px(&bare, 4, 52), 0x000000);
        assert_near(px(&bare, 32, 20), 0xE87C8E);
        assert_near(px(&bare, 24, 37), 0x17120F);
        assert_near(px(&bare, 22, 20), shade(0xE87C8E));
        // Nothing of an arm is left below the mantle (y 46) or beside it (x < 9).
        for y in 0..64 {
            for x in 0..64 {
                if y > 47 || x < 8 || x > 56 {
                    assert_near(px(&bare, x, y), 0x000000);
                }
            }
        }
        assert!(with.iter().zip(&bare).filter(|(w, b)| w != b).count() > 100);
    }

    #[test]
    fn a_bare_octopus_keeps_its_coat_flush_and_accessory() {
        use crate::theme::CatAccessory;
        let bare = |look, pose: Pose| render(look, Expr::Idle, Pose { bare_octopus: true, ..pose });
        let blue = bare(octopus(OctopusColor::Blue), Pose::default());
        assert_near(px(&blue, 32, 20), 0x5FA8C9);
        let red = bare(octopus(OctopusColor::Coral), Pose { flush: 1.0, ..Pose::default() });
        assert_near(px(&red, 32, 20), FLUSH_RGB);
        let plain = bare(octopus(OctopusColor::Coral), Pose::default());
        let hat = CatLook { accessory: CatAccessory::Nightcap, ..octopus(OctopusColor::Coral) };
        assert_ne!(plain, bare(hat, Pose::default()), "the accessory comes along");
    }

    #[test]
    fn the_halo_of_a_bare_octopus_is_the_mantles() {
        let area = Rect { x: 10.0, y: 0.0, w: 32.0, h: 32.0 };
        let bare = Pose { bare_octopus: true, ..Pose::default() };
        let (o, r) = mascot_box(Mascot::Octopus, area, Expr::Idle, &bare);
        // The mantle's x 9..55, y 9..46 at half a unit per grid unit.
        assert_eq!((o.x, o.y, o.w, o.h, r), (14.5, 4.5, 23.0, 18.5, 8.5));
        let (all, _) = mascot_box(Mascot::Octopus, area, Expr::Idle, &Pose::default());
        assert_eq!((all.x, all.w, all.h), (8.5, 35.0, 26.0), "the sitting octopus's box is as ever");
    }

    /// The box of every non-black pixel of `img` (a `canvas` px square whose
    /// grid origin is at `at` px), in grid units, ink to the pixel's far edge.
    fn ink(img: &[u32], canvas: u32, at: f32) -> (f32, f32, f32, f32) {
        let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (i, p) in img.iter().enumerate() {
            if *p != 0 {
                let (x, y) = ((i as u32 % canvas) as f32 - at, (i as u32 / canvas) as f32 - at);
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1.0), b.max(y + 1.0));
            }
        }
        (l, t, r, b)
    }

    #[test]
    fn the_corgi_ink_stays_inside_its_outline() {
        // What the clamp tests read is what is painted: the outline's box
        // holds every pixel of ink, and is no more than 1.5 units looser.
        let p = painter();
        let (canvas, at) = (192, 64.0);
        let poses = [
            Pose::default(),
            Pose { blink: true, ..Pose::default() },
            Pose { ear_flap: crate::ui::robot::FLAP_DEG, ..Pose::default() },
        ];
        // Faces with nothing floating beside the head (no z's, notes, dots, heart, laptop).
        for c in [CorgiColor::Jeruk, CorgiColor::Merle] {
            for e in [Expr::Idle, Expr::Happy, Expr::Focus, Expr::Alert, Expr::Sad] {
                for pose in poses {
                    let o = corgi_outline(e, &pose);
                    let ob = o.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, q| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1)));
                    let face_bob = crate::ui::robot::face(e, false).bob;
                    let i = ink(&render_in(&p, corgi(c), e, pose, canvas, at), canvas, at);
                    let ob = (ob.0, ob.1 + face_bob, ob.2, ob.3 + face_bob);
                    assert!(i.0 >= ob.0 - 1.0 && i.1 >= ob.1 - 1.0 && i.2 <= ob.2 + 1.0 && i.3 <= ob.3 + 1.0, "{c:?} {e:?} {pose:?}: ink {i:?} leaves {ob:?}");
                    let slack = (i.0 - ob.0).max(i.1 - ob.1).max(ob.2 - i.2).max(ob.3 - i.3);
                    assert!(slack <= 1.5, "{c:?} {e:?}: ink {i:?} against {ob:?}");
                }
            }
        }
    }

    #[test]
    fn a_bare_octopus_stays_inside_its_ink_box_with_every_face_and_accessory() {
        use crate::ui::play::stories::BARE_OCTOPUS_INK;
        let p = painter();
        // 64 px on each side of the area is more than any ink reaches.
        let (canvas, at) = (192, 64.0);
        let mut bare = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        // Not the typing cat's laptop, a prop no story gives a head.
        for e in Expr::ALL.into_iter().filter(|e| *e != Expr::Typing) {
            for acc in CatAccessory::ALL {
                let look = CatLook { mascot: Mascot::Octopus, accessory: *acc, ..CatLook::default() };
                for flush in [0.0, 1.0] {
                    let pose = Pose { flush, bare_octopus: true, ..Pose::default() };
                    let i = ink(&render_in(&p, look, e, pose, canvas, at), canvas, at);
                    bare = (bare.0.min(i.0), bare.1.min(i.1), bare.2.max(i.2), bare.3.max(i.3));
                }
            }
        }
        let b = BARE_OCTOPUS_INK;
        assert!(bare.0 >= b.0 && bare.1 >= b.1 && bare.2 <= b.2 && bare.3 <= b.3, "ink {bare:?} leaves {b:?}");
        // And the box is no looser than the measure plus its margin, or it
        // would hide a bug in the other direction.
        let slack = (bare.0 - b.0).max(bare.1 - b.1).max(b.2 - bare.2).max(b.3 - bare.3);
        assert!(slack <= 2.0, "ink {bare:?} against {b:?}");
    }
}
