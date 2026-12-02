//! The corgi's side-view body for its stories, ported from
//! `docs/design/maskot-corgi.html` (`rig`, `headFollow`, `body`). Pure: a
//! pose and a coat in, `Draw`s out, on the head's 64-unit grid, facing
//! right (the rear at negative x), the feet on `FLOOR_Y`. The head itself
//! is the app's painter (`Draw::Head`), so its face, coat and accessory
//! come along; nothing here draws or reads it.
//!
//! The sheet's `moving` is `gait` here (0 standing, 1 trotting), so a walk
//! eases the legs in and out instead of snapping them; at 0 or 1 every
//! value is the sheet's. Its times are ms, `BodyPose::t` is seconds.

/// The island floor on the grid: the feet rest on it.
#[cfg_attr(not(test), allow(dead_code))]
pub const FLOOR_Y: f32 = 74.0;

/// The figure's head sits this many grid units right of its origin, times
/// its facing.
#[cfg_attr(not(test), allow(dead_code))]
pub const HEAD_DX: f32 = 4.0;

/// Under the chin: the body grows from here when the figure appears.
#[cfg_attr(not(test), allow(dead_code))]
pub const GROW_PIVOT: (f32, f32) = (34.0, 60.0);

/// How the body stands or moves. `phase` is the gait's (radians, two
/// bounces a stride), `gait` how far it trots (0 still, 1 trotting),
/// `speed` 0 (walk) to 1 (run); `sploot`, `bow` and `sit` 0 to 1;
/// `wiggle` -1 to 1 turns the rump; `wag` sets the tail going fast; `t`
/// (seconds) runs the breathing and the tail.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct BodyPose {
    pub phase: f32,
    pub gait: f32,
    pub speed: f32,
    pub sploot: f32,
    pub bow: f32,
    pub sit: f32,
    pub wiggle: f32,
    pub wag: bool,
    pub t: f32,
}

impl BodyPose {
    /// Standing still at walking speed, breathing from `t` 0.
    #[cfg_attr(not(test), allow(dead_code))]
    pub const STAND: BodyPose = BodyPose {
        phase: 0.0,
        gait: 0.0,
        speed: 0.6,
        sploot: 0.0,
        bow: 0.0,
        sit: 0.0,
        wiggle: 0.0,
        wag: false,
        t: 0.0,
    };
}

/// The body's frame for a pose: its bounce (`bob`, grid units, up
/// negative), how far the chest and the rump drop, the sploot's front and
/// rear shares (`f_p`, `r_p`) and the torso's tilt (degrees, clockwise).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Rig {
    pub bob: f32,
    pub front_drop: f32,
    pub rear_drop: f32,
    pub f_p: f32,
    pub r_p: f32,
    pub tilt_deg: f32,
}

/// The sheet's `rig`: two bounces a stride while trotting, a slow breath
/// while still (blended by `gait`); the sploot drops the chest first, then
/// the rump; the bow drops the chest and lifts the rump; the sit drops the
/// rump.
#[cfg_attr(not(test), allow(dead_code))]
pub fn rig(p: &BodyPose) -> Rig {
    let f_p = (p.sploot / 0.6).clamp(0.0, 1.0);
    let r_p = ((p.sploot - 0.35) / 0.65).clamp(0.0, 1.0);
    let bob = p.gait * -(0.6 + 1.1 * p.speed) * p.phase.sin().abs()
        + (1.0 - p.gait) * 0.35 * (p.t / 0.7).sin();
    let front_drop = 7.0 * f_p + 7.0 * p.bow;
    let rear_drop = 6.0 * r_p + 6.0 * p.sit - 3.0 * p.bow;
    let tilt_deg = (front_drop - rear_drop).atan2(62.0).to_degrees();
    Rig { bob, front_drop, rear_drop, f_p, r_p, tilt_deg }
}

/// Where the head goes with the body: `dy` (grid units, down the chest, a
/// small late counter-bob while trotting, half the breath standing) and an
/// ear swing `flap` (degrees, outward) while trotting.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Follow {
    pub dy: f32,
    pub flap: f32,
}

/// The sheet's `headFollow`, blended by `gait`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn head_follow(p: &BodyPose) -> Follow {
    let r = rig(p);
    let dy = 0.85 * r.front_drop
        + p.gait * (0.55 * r.bob + 0.6 * (2.0 * p.phase - 0.8).sin())
        + (1.0 - p.gait) * 0.5 * r.bob;
    let flap = p.gait * (4.0 + 6.0 * p.speed) * (2.0 * p.phase + 0.4).sin();
    Follow { dy, flap }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-4, "{a} != {b}")
    }

    #[test]
    fn standing_still_it_breathes_and_the_head_follows_half() {
        let p = BodyPose { t: 0.7 * std::f32::consts::FRAC_PI_2, ..BodyPose::STAND };
        let r = rig(&p);
        close(r.bob, 0.35);
        close(r.front_drop, 0.0);
        close(r.rear_drop, 0.0);
        let h = head_follow(&p);
        close(h.dy, 0.175);
        close(h.flap, 0.0);
    }

    #[test]
    fn trotting_it_bounces_twice_a_stride_and_the_ears_swing_late() {
        let p = BodyPose { phase: std::f32::consts::FRAC_PI_2, gait: 1.0, speed: 1.0, ..BodyPose::STAND };
        close(rig(&p).bob, -1.7);
        let h = head_follow(&p);
        close(h.dy, -0.504_586);
        close(h.flap, -3.894_183);
        // Half in, half the bounce and half the breath (0 at t 0).
        close(rig(&BodyPose { gait: 0.5, ..p }).bob, -0.85);
    }

    #[test]
    fn the_poses_drop_the_chest_and_the_rump() {
        let drops = |p: BodyPose| {
            let r = rig(&p);
            (r.front_drop, r.rear_drop)
        };
        // Sploot: the chest first, then the rump.
        let (f, r) = drops(BodyPose { sploot: 0.3, ..BodyPose::STAND });
        close(f, 3.5);
        close(r, 0.0);
        let (f, r) = drops(BodyPose { sploot: 1.0, ..BodyPose::STAND });
        close(f, 7.0);
        close(r, 6.0);
        // Play bow: front down, rump up. Sit: rump down.
        let (f, r) = drops(BodyPose { bow: 1.0, ..BodyPose::STAND });
        close(f, 7.0);
        close(r, -3.0);
        let (f, r) = drops(BodyPose { sit: 1.0, ..BodyPose::STAND });
        close(f, 0.0);
        close(r, 6.0);
        close(rig(&BodyPose { sploot: 1.0, ..BodyPose::STAND }).tilt_deg, 0.924_045);
        close(rig(&BodyPose { bow: 1.0, ..BodyPose::STAND }).tilt_deg, 9.162_347);
        // The head goes down with the chest.
        close(head_follow(&BodyPose { sploot: 1.0, ..BodyPose::STAND }).dy, 5.95);
    }
}
