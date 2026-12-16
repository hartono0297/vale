//! Pure one-shot animation timeline for the setup window; `window` samples it
//! on its frame clock while anything moves.

use std::time::{Duration, Instant};

use crate::model::Page;
use crate::theme::Mascot;
use crate::ui::robot::{
    BOUNCES, BOUNCE_MS, Expr, FLAP_MS, FLUSH_MS, HOP_MS, Pose, WAVE_MS, bounce_offset, flap_angle,
    flush_amount, hop_offset, wave_swing,
};

pub const CARD_MS: u64 = 220;
pub const CARD_SLIDE: f32 = 12.0;
pub const MORPH_MS: u64 = 220;
pub const OPEN_MS: u64 = 220;
pub const TILES_DELAY_MS: u64 = 80;
pub const TILES_MS: u64 = 160;
pub const POP_MS: u64 = 220;
pub const COUNT_MS: u64 = 160;
pub const HAPPY_MS: u64 = 1400;
pub const ARROW_DELAY_MS: u64 = 600;
pub const ARROW_MS: u64 = 1000;
pub const ARROW_PX: f32 = 6.0;
pub const TRY_MS: u64 = 160;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anim {
    Card,
    Morph { from: f32 },
    Open { from: f32 },
    Pop(Page),
    Count { from: usize },
    Greet(Mascot),
    React(Mascot),
    Arrow,
    Try,
}

pub fn duration(a: Anim) -> Duration {
    let ms = match a {
        Anim::Card => CARD_MS,
        Anim::Morph { .. } => MORPH_MS,
        Anim::Open { .. } => OPEN_MS.max(TILES_DELAY_MS + TILES_MS),
        Anim::Pop(_) => POP_MS,
        Anim::Count { .. } => COUNT_MS,
        Anim::Greet(Mascot::Cat) => BOUNCE_MS * BOUNCES,
        Anim::Greet(_) => WAVE_MS,
        Anim::React(Mascot::Cat) => BOUNCE_MS * BOUNCES,
        Anim::React(Mascot::Falk) => HOP_MS,
        Anim::React(Mascot::Octopus) => FLUSH_MS,
        Anim::React(Mascot::Corgi) => FLAP_MS,
        Anim::Arrow => ARROW_DELAY_MS + ARROW_MS,
        Anim::Try => TRY_MS,
    };
    Duration::from_millis(ms)
}

/// Ease-out cubic `1 - (1 - t)^3`, clamped to `0..=1`.
pub fn ease(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

/// Scale curve for a newly ticked tile: 0.3 at 0, 1 at 1, with a small
/// back-out overshoot in between.
pub fn pop(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    let c1 = 1.70158_f32;
    let back = 1.0 + (c1 + 1.0) * u * u * u + c1 * u * u;
    0.3 + 0.7 * back
}

/// Vertical offset in dip for the screen 0 arrow: still for `ARROW_DELAY_MS`,
/// then two upward nudges of `ARROW_PX` over `ARROW_MS`, then still.
pub fn arrow_dy(elapsed: Duration) -> f32 {
    let delay = Duration::from_millis(ARROW_DELAY_MS);
    let end = Duration::from_millis(ARROW_DELAY_MS + ARROW_MS);
    if elapsed < delay || elapsed >= end {
        return 0.0;
    }
    let since_ms = (elapsed - delay).as_secs_f32() * 1000.0;
    let half = ARROW_MS as f32 / 2.0;
    let t = (since_ms % half) / half;
    -ARROW_PX * (std::f32::consts::PI * t).sin()
}

/// Screen 0 greeting pose: the cat bounces happily (it has no waving arm),
/// the other mascots wave.
pub fn greet_pose(m: Mascot, elapsed: Duration) -> (Expr, Pose) {
    match m {
        Mascot::Cat => (
            Expr::Happy,
            Pose { bounce_px: bounce_offset(elapsed), ..Pose::default() },
        ),
        Mascot::Falk | Mascot::Octopus | Mascot::Corgi => (
            Expr::Wave,
            Pose {
                waving: true,
                wave: wave_swing(elapsed).unwrap_or(0.0),
                ..Pose::default()
            },
        ),
    }
}

/// Mascot reaction pose for a pick, a click on the notch, or screen 5.
pub fn react_pose(m: Mascot, elapsed: Duration) -> Pose {
    match m {
        Mascot::Cat => Pose { bounce_px: bounce_offset(elapsed), ..Pose::default() },
        Mascot::Falk => Pose { hop_px: hop_offset(elapsed), ..Pose::default() },
        Mascot::Octopus => Pose { flush: flush_amount(elapsed), ..Pose::default() },
        Mascot::Corgi => Pose { ear_flap: flap_angle(elapsed), ..Pose::default() },
    }
}

/// Sampled visual state of the setup window at one instant.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub pill: f32,
    pub open: f32,
    pub tiles_alpha: f32,
    pub pops: Vec<(Page, f32)>,
    pub card_dy: f32,
    pub card_alpha: f32,
    /// `(previous number, roll progress 0..1)` while the feature counter rolls.
    pub count: Option<(usize, f32)>,
    pub arrow_dy: f32,
    pub try_alpha: f32,
    pub expr: Expr,
    pub pose: Pose,
}

impl Frame {
    pub fn still(pill: f32, open: f32, expr: Expr) -> Frame {
        Frame {
            pill,
            open,
            tiles_alpha: open,
            pops: Vec::new(),
            card_dy: 0.0,
            card_alpha: 1.0,
            count: None,
            arrow_dy: 0.0,
            try_alpha: 1.0,
            expr,
            pose: Pose::default(),
        }
    }
}

/// Active one-shot animations and the happy-face hold timer.
#[derive(Clone, Debug)]
pub struct Motion {
    on: bool,
    running: Vec<(Anim, Instant)>,
    happy_until: Option<Instant>,
}

fn same_kind(a: Anim, b: Anim) -> bool {
    match (a, b) {
        (Anim::Card, Anim::Card)
        | (Anim::Morph { .. }, Anim::Morph { .. })
        | (Anim::Open { .. }, Anim::Open { .. })
        | (Anim::Count { .. }, Anim::Count { .. })
        | (Anim::Greet(_) | Anim::React(_), Anim::Greet(_) | Anim::React(_))
        | (Anim::Arrow, Anim::Arrow)
        | (Anim::Try, Anim::Try) => true,
        (Anim::Pop(x), Anim::Pop(y)) => x == y,
        _ => false,
    }
}

impl Motion {
    pub fn new(on: bool) -> Motion {
        Motion {
            on,
            running: Vec::new(),
            happy_until: None,
        }
    }

    pub fn on(&self) -> bool {
        self.on
    }

    /// Switches motion on or off. Turning it off drops every running
    /// animation; the happy face hold stays.
    pub fn set_on(&mut self, on: bool) {
        self.on = on;
        if !on {
            self.running.clear();
        }
    }

    /// Starts `a` at `now`, replacing any running animation of the same kind.
    /// With motion off nothing is queued, though `React` still holds the happy
    /// face for `HAPPY_MS`.
    pub fn start(&mut self, a: Anim, now: Instant) {
        if matches!(a, Anim::React(_)) || (self.on && matches!(a, Anim::Greet(Mascot::Cat))) {
            self.happy_until = Some(now + Duration::from_millis(HAPPY_MS));
        }
        if !self.on {
            return;
        }
        self.running.retain(|&(existing, _)| !same_kind(existing, a));
        self.running.push((a, now));
    }

    /// True while any running animation has not yet reached its duration.
    /// The happy face hold does not count.
    pub fn moving(&self, now: Instant) -> bool {
        self.running
            .iter()
            .any(|&(a, started)| now.saturating_duration_since(started) < duration(a))
    }

    /// Drops finished animations and an expired happy face hold.
    pub fn prune(&mut self, now: Instant) {
        self.running
            .retain(|&(a, started)| now.saturating_duration_since(started) < duration(a));
        if self.happy_until.is_some_and(|until| now >= until) {
            self.happy_until = None;
        }
    }

    pub fn happy(&self, now: Instant) -> bool {
        self.happy_until.is_some_and(|until| now < until)
    }

    /// Time remaining until the happy face reverts to idle, for a one-shot
    /// window timer.
    pub fn face_revert_in(&self, now: Instant) -> Option<Duration> {
        self.happy_until
            .and_then(|until| (now < until).then(|| until.saturating_duration_since(now)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn curves_start_and_end_where_they_should() {
        assert_eq!((ease(0.0), ease(1.0)), (0.0, 1.0));
        assert!(ease(0.5) > 0.5);
        let samples: Vec<f32> = (0..=100).map(|i| ease(i as f32 / 100.0)).collect();
        assert!(samples.windows(2).all(|w| w[1] >= w[0]));
        assert!((pop(0.0) - 0.3).abs() < 1e-4 && (pop(1.0) - 1.0).abs() < 1e-4);
        let peak = (0..=100).map(|i| pop(i as f32 / 100.0)).fold(0.0, f32::max);
        assert!(peak > 1.0 && peak < 1.15, "{peak}");
    }

    #[test]
    fn an_animation_moves_for_its_duration_then_stops() {
        let t0 = Instant::now();
        let mut m = Motion::new(true);
        m.start(Anim::Card, t0);
        assert!(m.moving(t0 + ms(100)));
        assert!(!m.moving(t0 + ms(CARD_MS)));
        m.start(Anim::Card, t0 + ms(100));
        assert_eq!(m.running.len(), 1);
        assert!(m.moving(t0 + ms(300)));
        m.start(Anim::Arrow, t0);
        assert!(m.moving(t0 + ms(1500)) && !m.moving(t0 + ms(1600)));
    }

    #[test]
    fn turning_motion_off_stops_everything() {
        let t0 = Instant::now();
        let mut m = Motion::new(true);
        m.start(Anim::Open { from: 0.0 }, t0);
        m.set_on(false);
        assert!(!m.moving(t0));
        let mut off = Motion::new(false);
        off.start(Anim::Card, t0);
        off.start(Anim::React(Mascot::Corgi), t0);
        assert!(!off.moving(t0));
        assert!(off.happy(t0 + ms(1399)) && !off.happy(t0 + ms(HAPPY_MS)));
        assert_eq!(off.face_revert_in(t0), Some(ms(HAPPY_MS)));
    }

    #[test]
    fn the_mascots_greet_and_react_with_the_islands_moves() {
        let e = ms(100);
        let (expr, pose) = greet_pose(Mascot::Cat, e);
        assert_eq!((expr, pose.bounce_px), (Expr::Happy, bounce_offset(e)));
        let (expr, pose) = greet_pose(Mascot::Falk, e);
        assert_eq!((expr, pose.waving, pose.wave), (Expr::Wave, true, wave_swing(e).unwrap()));
        assert_eq!(react_pose(Mascot::Falk, e).hop_px, hop_offset(e));
        assert_eq!(react_pose(Mascot::Octopus, e).flush, flush_amount(e));
        assert_eq!(react_pose(Mascot::Corgi, e).ear_flap, flap_angle(e));
        assert_eq!(duration(Anim::React(Mascot::Cat)), ms(BOUNCE_MS * BOUNCES));
    }

    #[test]
    fn the_arrow_waits_then_nudges_twice() {
        assert_eq!(arrow_dy(ms(0)), 0.0);
        assert_eq!(arrow_dy(ms(ARROW_DELAY_MS - 1)), 0.0);
        assert!((arrow_dy(ms(ARROW_DELAY_MS + ARROW_MS / 4)) + ARROW_PX).abs() < 0.01);
        assert!(arrow_dy(ms(ARROW_DELAY_MS + 3 * ARROW_MS / 4)) < -5.9);
        assert_eq!(arrow_dy(ms(ARROW_DELAY_MS + ARROW_MS)), 0.0);
    }

    #[test]
    fn a_still_frame_is_at_rest() {
        let f = Frame::still(1.0, 0.0, Expr::Idle);
        assert_eq!(
            (f.pill, f.open, f.tiles_alpha, f.card_alpha, f.card_dy, f.try_alpha, f.arrow_dy),
            (1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0),
        );
        assert!(f.pops.is_empty() && f.count.is_none());
    }

    #[test]
    fn pop_replaces_per_page_and_prune_drops_finished() {
        let t0 = Instant::now();
        let mut m = Motion::new(true);
        assert!(m.on());
        m.start(Anim::Pop(Page::Mixer), t0);
        m.start(Anim::Pop(Page::Notes), t0);
        assert_eq!(m.running.len(), 2);
        m.start(Anim::Pop(Page::Mixer), t0 + ms(50));
        assert_eq!(m.running.len(), 2);
        m.prune(t0 + ms(POP_MS));
        assert_eq!(m.running.len(), 1);
        assert_eq!(m.running[0].0, Anim::Pop(Page::Mixer));
        m.prune(t0 + ms(50 + POP_MS));
        assert!(m.running.is_empty());
    }

    #[test]
    fn happy_hold_follows_greet_react_and_motion_toggle() {
        let t0 = Instant::now();
        let mut on = Motion::new(true);
        on.start(Anim::Greet(Mascot::Cat), t0);
        assert!(on.happy(t0));
        on.set_on(false);
        assert!(!on.on());
        assert!(!on.moving(t0));
        assert!(on.happy(t0));
        assert_eq!(on.face_revert_in(t0 + ms(400)), Some(ms(1000)));
        on.prune(t0 + ms(HAPPY_MS));
        assert!(on.happy_until.is_none());
        assert!(!on.happy(t0 + ms(HAPPY_MS)));
        assert_eq!(on.face_revert_in(t0 + ms(HAPPY_MS)), None);

        let mut off = Motion::new(false);
        off.start(Anim::Greet(Mascot::Cat), t0);
        assert!(!off.happy(t0));
        assert_eq!(off.face_revert_in(t0), None);
    }

    #[test]
    fn durations_match_all_variants() {
        assert_eq!(duration(Anim::Card), ms(CARD_MS));
        assert_eq!(duration(Anim::Morph { from: 0.0 }), ms(MORPH_MS));
        assert_eq!(duration(Anim::Open { from: 0.0 }), ms(OPEN_MS.max(TILES_DELAY_MS + TILES_MS)));
        assert_eq!(duration(Anim::Pop(Page::Notes)), ms(POP_MS));
        assert_eq!(duration(Anim::Count { from: 0 }), ms(COUNT_MS));
        assert_eq!(duration(Anim::Try), ms(TRY_MS));
        assert_eq!(duration(Anim::Greet(Mascot::Cat)), ms(BOUNCE_MS * BOUNCES));
        assert_eq!(duration(Anim::Greet(Mascot::Falk)), ms(WAVE_MS));
        assert_eq!(duration(Anim::Greet(Mascot::Octopus)), ms(WAVE_MS));
        assert_eq!(duration(Anim::Greet(Mascot::Corgi)), ms(WAVE_MS));
        assert_eq!(duration(Anim::React(Mascot::Cat)), ms(BOUNCE_MS * BOUNCES));
        assert_eq!(duration(Anim::React(Mascot::Falk)), ms(HOP_MS));
        assert_eq!(duration(Anim::React(Mascot::Octopus)), ms(FLUSH_MS));
        assert_eq!(duration(Anim::React(Mascot::Corgi)), ms(FLAP_MS));
        assert_eq!(duration(Anim::Arrow), ms(ARROW_DELAY_MS + ARROW_MS));
    }

    #[test]
    fn timing_constants_match_spec_literals() {
        assert_eq!(
            (
                CARD_MS,
                MORPH_MS,
                OPEN_MS,
                TILES_DELAY_MS,
                TILES_MS,
                POP_MS,
                COUNT_MS,
                HAPPY_MS,
                ARROW_DELAY_MS,
                ARROW_MS,
                TRY_MS,
            ),
            (220, 220, 220, 80, 160, 220, 160, 1400, 600, 1000, 160),
        );
        assert_eq!(CARD_SLIDE, 12.0);
        assert_eq!(ARROW_PX, 6.0);
    }

    #[test]
    fn greet_and_react_share_one_mascot_slot() {
        let t0 = Instant::now();
        let mut m = Motion::new(true);
        m.start(Anim::Greet(Mascot::Falk), t0);
        m.start(Anim::React(Mascot::Falk), t0 + ms(100));
        assert_eq!(m.running, vec![(Anim::React(Mascot::Falk), t0 + ms(100))]);
        m.start(Anim::Greet(Mascot::Corgi), t0 + ms(200));
        assert_eq!(m.running, vec![(Anim::Greet(Mascot::Corgi), t0 + ms(200))]);
    }
}
