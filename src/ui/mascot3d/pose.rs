//! What a face and a pose of the flat mascot mean in 3D: the page's `REST`,
//! `poseFor` and `MOVES.solid`, fed by today's `Expr` and `Pose` so both
//! looks move alike.
//!
//! What only moves the mascot (lift, bounce, hop, nod, the look's slide) is
//! not here: `RobotPainter` places the picture by it.

use std::f32::consts::PI;

use super::shape;
use crate::theme::Mascot;
use crate::ui::cat_style::CatLook;
use crate::ui::mascot::{beak_open, corgi_ears, crest_pose, tongue_out};
use crate::ui::robot::{BEAT_MS, Expr, LOOK_EYE_DIP, Pose, SQUASH_H, SQUASH_W, face};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eye {
    Pill,
    Smile,
    Low,
    Round,
    Sleep,
}

/// The page's `REST()`, in units of 32 grid units and radians (counter
/// clockwise, as y points up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose3 {
    pub x: f32,
    pub y: f32,
    pub roll: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub sx: f32,
    pub sy: f32,
    /// Ears turned outward; the falk's crest leans by `ear_l`.
    pub ear_l: f32,
    pub ear_r: f32,
    /// How long the ears or the crest are.
    pub ear_up: f32,
    pub ear_f: f32,
    pub eye: Eye,
    /// 0 is a shut eye.
    pub open: f32,
    pub lx: f32,
    pub ly: f32,
    pub eye_dy: f32,
    pub flush: f32,
    pub glow: f32,
    pub tongue: f32,
    pub beak: f32,
    /// The yawning mouth's opening.
    pub mouth: f32,
    pub curl: f32,
    pub dance: f32,
    pub wave: f32,
    pub swing: f32,
    /// How high each typing paw is lifted, grid units; `None` without the
    /// laptop.
    pub tap: Option<[f32; 2]>,
    /// The octopus without its arms.
    pub bare: bool,
    /// Seconds into the dance; 1 at rest, where the page's stills stand.
    pub t: f32,
}

impl Pose3 {
    pub const REST: Pose3 = Pose3 {
        x: 0.0,
        y: 0.0,
        roll: 0.0,
        yaw: 0.0,
        pitch: 0.0,
        sx: 1.0,
        sy: 1.0,
        ear_l: 0.0,
        ear_r: 0.0,
        ear_up: 1.0,
        ear_f: 0.0,
        eye: Eye::Pill,
        open: 1.0,
        lx: 0.0,
        ly: 0.0,
        eye_dy: 0.0,
        flush: 0.0,
        glow: 1.0,
        tongue: 0.0,
        beak: 0.0,
        mouth: 0.0,
        curl: 1.0,
        dance: 0.0,
        wave: 0.0,
        swing: 0.0,
        tap: None,
        bare: false,
        t: 1.0,
    };
}

/// Grid units an eye slides per unit of `lx`.
const EYE_SLIDE: f32 = 0.075 * 32.0;

pub fn pose3(look: CatLook, expr: Expr, pose: &Pose) -> Pose3 {
    let m = look.mascot;
    let (falk, corgi) = (m == Mascot::Falk, m == Mascot::Corgi);
    let flat = face(expr, false);
    let turned = pose.eye_dx_dip / LOOK_EYE_DIP;
    let nod = pose.squash;
    // The flat face turns about grid (32, 40), the 3D head about its floor.
    let roll = -(flat.tilt + pose.tilt_deg).to_radians();
    let h = -shape::floor(m) as f32;
    let mut s = Pose3 {
        x: h * roll.sin(),
        y: h * (1.0 - roll.cos()) - flat.bob / 32.0,
        roll,
        yaw: 0.42 * turned,
        sx: 1.0 + SQUASH_W * nod,
        sy: 1.0 - SQUASH_H * nod,
        open: if pose.blink && expr.blinks() { 0.0 } else { 1.0 },
        lx: turned,
        flush: pose.flush,
        tongue: if tongue_out(expr, pose) { 1.0 } else { 0.0 },
        bare: pose.bare_octopus,
        ..Pose3::REST
    };
    // Ears turned outward, for the mascots that have them.
    let mut ears = 0.0;
    match expr {
        Expr::Idle => {}
        Expr::Happy => {
            s.eye = Eye::Smile;
            s.glow = 1.25;
            s.curl = 1.25;
        }
        Expr::Focus => {
            s.eye = Eye::Low;
            s.open *= 0.55;
            s.eye_dy = -0.02;
        }
        Expr::Music | Expr::Sing => {
            s.eye = Eye::Smile;
            s.curl = 1.1;
            s.glow = 1.15 + 0.2 * nod;
            if pose.dancing {
                s.dance = 1.0;
                s.t = pose.beat * BEAT_MS as f32 / 1000.0 / PI;
            }
            if beak_open(expr, pose) {
                s.beak = 0.7;
            }
        }
        Expr::Alert => {
            s.eye = Eye::Round;
            s.ear_up = 1.12;
            s.curl = 1.3;
            s.beak = 0.9;
            s.glow = 1.5;
        }
        Expr::Think => {
            (s.lx, s.ly) = (0.75, 0.95);
            s.eye_dy = 0.03;
            // The page tips it about its floor.
            s.roll -= 0.10;
            s.yaw = 0.30;
            s.pitch = -0.29;
        }
        Expr::Sleep => {
            s.eye = Eye::Sleep;
            s.pitch = 0.18;
            s.sy *= 0.975;
            s.curl = 1.75;
            s.glow = 0.38;
            ears = 18f32.to_radians();
        }
        Expr::Sad => {
            s.eye = Eye::Low;
            s.eye_dy = -0.05;
            s.ear_up = 0.94;
            (s.lx, s.ly) = (turned * 0.3, -0.5);
            s.yaw = s.lx * 0.40;
            s.pitch = 0.26;
            s.sy *= 0.97;
            s.curl = 0.4;
            s.glow = 0.55;
            ears = 0.62;
        }
        Expr::Wave => {
            s.eye = Eye::Smile;
            s.glow = 1.25;
            if corgi || m == Mascot::Octopus {
                s.wave = 1.0;
                s.swing = if pose.waving { pose.wave } else { 0.0 };
            }
        }
        Expr::Typing => {
            (s.lx, s.ly) = (-0.7, -0.5);
            s.yaw = -0.30;
            s.pitch = 0.06;
            s.tap = Some(pose.paw_lift);
        }
        // The sleep reminder's faces are not on the page: they lean from Idle
        // toward Sleep as the flat ones do.
        Expr::Drowsy => {
            s.open *= 0.5;
            s.pitch = 0.05;
            s.curl = 1.2;
            s.glow = 0.75;
            ears = 0.10;
        }
        Expr::Yawn => {
            s.eye = Eye::Sleep;
            let open = pose.yawn.unwrap_or(1.0);
            if falk {
                s.beak = open;
            } else {
                s.mouth = open;
            }
            s.pitch = -0.06;
            s.curl = 1.2;
            s.glow = 0.75;
            ears = 0.10;
        }
        Expr::Doze => {
            s.eye = Eye::Sleep;
            s.pitch = 0.12;
            s.curl = 1.5;
            s.glow = 0.5;
            ears = 0.20;
        }
    }
    let glance = (pose.glance_x / EYE_SLIDE, -pose.glance_y / EYE_SLIDE);
    s.lx += glance.0;
    s.ly += glance.1;
    s.yaw += 0.34 * glance.0;
    s.pitch -= 0.16 * glance.1;
    match m {
        Mascot::Falk => {
            let crest = crest_pose(expr, pose);
            s.ear_up = crest.scale;
            s.ear_l = -(crest.rot_deg - 10.0).to_radians() * 0.9 - 0.02;
            // A crest that lies down also falls back.
            s.ear_f = -0.10 - 0.2 * ((crest.rot_deg - 10.0) / 52.0).max(0.0);
            if pose.crest.is_none() {
                match expr {
                    Expr::Sleep => (s.ear_l, s.ear_up) = (-0.80, 0.85),
                    Expr::Sad => (s.ear_l, s.ear_f, s.ear_up) = (-0.57, -0.40, 0.85),
                    Expr::Think => s.ear_l += 0.12,
                    _ => {}
                }
            }
            if let Some(open) = pose.beak_open {
                s.beak = if open { s.beak.max(0.7) } else { 0.0 };
            }
        }
        Mascot::Corgi => {
            let e = corgi_ears(expr, pose);
            (s.ear_l, s.ear_r) = (e.left_deg.to_radians(), e.right_deg.to_radians());
            if expr == Expr::Think {
                (s.ear_l, s.ear_r) = (s.ear_l + 0.12, s.ear_r - 0.04);
            }
            s.ear_r *= 0.8;
        }
        Mascot::Cat | Mascot::Octopus => {
            (s.ear_l, s.ear_r) = (ears, ears);
            if expr == Expr::Think {
                (s.ear_l, s.ear_r) = (0.12, -0.04);
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::mascot::CrestPose;

    fn look(mascot: Mascot) -> CatLook {
        CatLook { mascot, ..CatLook::default() }
    }

    fn cat(expr: Expr) -> Pose3 {
        pose3(look(Mascot::Cat), expr, &Pose::default())
    }

    fn falk(expr: Expr) -> Pose3 {
        pose3(look(Mascot::Falk), expr, &Pose::default())
    }

    #[track_caller]
    fn near(got: f32, want: f32) {
        assert!((got - want).abs() < 1e-3, "{got}, not {want}");
    }

    #[test]
    fn idle_is_the_pages_rest() {
        assert_eq!(cat(Expr::Idle), Pose3::REST);
    }

    #[test]
    fn a_blink_shuts_open_eyes_and_leaves_arcs() {
        let shut = Pose { blink: true, ..Pose::default() };
        for expr in Expr::ALL {
            let s = pose3(look(Mascot::Cat), expr, &shut);
            assert_eq!(s.open == 0.0, expr.blinks(), "{expr:?}");
        }
    }

    #[test]
    fn happy_smiles() {
        assert_eq!(cat(Expr::Happy).eye, Eye::Smile);
    }

    #[test]
    fn focus_narrows_the_eyes() {
        let s = cat(Expr::Focus);
        assert_eq!(s.eye, Eye::Low);
        near(s.open, 0.55);
        near(s.eye_dy, -0.02);
    }

    #[test]
    fn music_and_sing_smile() {
        for expr in [Expr::Music, Expr::Sing] {
            assert_eq!(cat(expr).eye, Eye::Smile, "{expr:?}");
        }
    }

    #[test]
    fn alert_is_startled() {
        let s = cat(Expr::Alert);
        assert_eq!(s.eye, Eye::Round);
        near(s.ear_up, 1.12);
        near(s.beak, 0.9);
        near(falk(Expr::Alert).ear_up, 1.22);
    }

    #[test]
    fn think_looks_up_and_aside() {
        let s = cat(Expr::Think);
        assert_eq!((s.lx, s.ly), (0.75, 0.95));
        near(s.roll, -0.10);
    }

    #[test]
    fn sleep_sinks_and_dims() {
        let s = cat(Expr::Sleep);
        assert_eq!(s.eye, Eye::Sleep);
        near(s.sy, 0.975);
        near(s.glow, 0.38);
    }

    #[test]
    fn sad_droops() {
        let s = cat(Expr::Sad);
        assert_eq!(s.eye, Eye::Low);
        near(s.eye_dy, -0.05);
        near(s.ear_l, 0.62);
        near(s.ear_r, 0.62);
    }

    #[test]
    fn wave_smiles_and_tips_like_the_flat_one() {
        let s = cat(Expr::Wave);
        assert_eq!(s.eye, Eye::Smile);
        near(s.roll, 7f32.to_radians());
    }

    #[test]
    fn typing_looks_at_the_laptop_and_taps() {
        let s = pose3(look(Mascot::Cat), Expr::Typing, &Pose { paw_lift: [0.0, 1.6], ..Pose::default() });
        assert_eq!((s.lx, s.ly), (-0.7, -0.5));
        near(s.yaw, -0.30);
        assert_eq!(s.tap, Some([0.0, 1.6]));
        assert_eq!(cat(Expr::Idle).tap, None);
    }

    #[test]
    fn the_sleep_reminders_faces_lean_toward_sleep() {
        let drowsy = cat(Expr::Drowsy);
        assert_eq!(drowsy.eye, Eye::Pill);
        near(drowsy.open, 0.5);
        near(drowsy.ear_l, 0.10);
        let doze = cat(Expr::Doze);
        assert_eq!(doze.eye, Eye::Sleep);
        near(doze.ear_l, 0.20);
        near(doze.roll, -6f32.to_radians());
    }

    #[test]
    fn a_yawn_opens_the_mouth_or_the_beak() {
        let yawn = |m, yawn| pose3(look(m), Expr::Yawn, &Pose { yawn, ..Pose::default() });
        let still = yawn(Mascot::Cat, None);
        assert_eq!(still.eye, Eye::Sleep);
        near(still.mouth, 1.0);
        near(yawn(Mascot::Cat, Some(0.4)).mouth, 0.4);
        near(yawn(Mascot::Falk, Some(0.4)).beak, 0.4);
        near(yawn(Mascot::Falk, None).mouth, 0.0);
    }

    #[test]
    fn lift_bounce_hop_and_slide_do_not_change_the_picture() {
        let moved = Pose {
            lift_px: 2.0,
            bounce_px: 3.0,
            hop_px: 1.0,
            nod_dip: 1.5,
            head_dx_dip: 7.0,
            note_dy_dip: -2.0,
            note_fade: 0.5,
            ..Pose::default()
        };
        for &m in Mascot::ALL {
            for expr in Expr::ALL {
                assert_eq!(pose3(look(m), expr, &moved), pose3(look(m), expr, &Pose::default()), "{m:?} {expr:?}");
            }
        }
    }

    #[test]
    fn every_everyday_motion_matches_the_page() {
        // A full look: 6 degrees, the eyes 4 dip across.
        let s = pose3(look(Mascot::Cat), Expr::Idle, &Pose::default().looking(1.0));
        near(s.roll, -6f32.to_radians());
        near(s.lx, 1.0);
        near(s.yaw, 0.42);
        // The nod.
        let s = pose3(look(Mascot::Cat), Expr::Music, &Pose::default().dance(1.0, 0.0, 0.0));
        near(s.sx, 1.04);
        near(s.sy, 0.94);
        near(s.dance, 1.0);
        // The falk's crest leans by what a story or the face says.
        let crest = Some(CrestPose { rot_deg: 28.0, scale: 0.9 });
        let s = pose3(look(Mascot::Falk), Expr::Idle, &Pose { crest, ..Pose::default() });
        near(s.ear_l, -18f32.to_radians() * 0.9 - 0.02);
        near(s.ear_up, 0.9);
        // The octopus blushes, the corgi flaps its ears.
        let s = pose3(look(Mascot::Octopus), Expr::Alert, &Pose { flush: 0.6, ..Pose::default() });
        near(s.flush, 0.6);
        let s = pose3(look(Mascot::Corgi), Expr::Happy, &Pose { ear_flap: 26.0, ..Pose::default() });
        near(s.ear_l, 32f32.to_radians());
        near(s.ear_r, 32f32.to_radians() * 0.8);
    }

    #[test]
    fn only_the_ones_that_wave_raise_something() {
        let swing = Pose { waving: true, wave: 0.5, ..Pose::default() };
        for &m in Mascot::ALL {
            let s = pose3(look(m), Expr::Wave, &swing);
            let waves = matches!(m, Mascot::Octopus | Mascot::Corgi);
            assert_eq!((s.wave, s.swing), if waves { (1.0, 0.5) } else { (0.0, 0.0) }, "{m:?}");
        }
    }
}
