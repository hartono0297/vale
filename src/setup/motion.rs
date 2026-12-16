//! Pure one-shot animation timeline for the setup window; `window` samples it
//! on its frame clock while anything moves.

use std::time::{Duration, Instant};

use super::layout::{Screen, State, visible};
use crate::config::Style;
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
    Open { from: f32, tiles: f32 },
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

    /// Drops the screen 0 arrow nudge once the user has tried the notch and the
    /// arrow is no longer shown.
    pub fn stop_arrow(&mut self) {
        self.running.retain(|&(a, _)| !matches!(a, Anim::Arrow));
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

    /// Samples the visual state of the setup window for `s` at `now`.
    /// Finished animations are ignored; with motion off this is `Frame::still`
    /// with the happy-face hold applied.
    pub fn frame(&self, s: &State, now: Instant) -> Frame {
        let pill_target = if s.choices.style == Style::Pill { 1.0 } else { 0.0 };
        let open_target = if s.open { 1.0 } else { 0.0 };
        let expr = if self.happy(now) { Expr::Happy } else { Expr::Idle };
        let mut f = Frame::still(pill_target, open_target, expr);

        for &(anim, started) in &self.running {
            let e = now.saturating_duration_since(started);
            if e >= duration(anim) {
                continue;
            }
            match anim {
                Anim::Card => {
                    let t = ease(frac(e, CARD_MS));
                    f.card_dy = CARD_SLIDE * (1.0 - t);
                    f.card_alpha = t;
                }
                Anim::Morph { from } => {
                    f.pill = from + (pill_target - from) * ease(frac(e, MORPH_MS));
                }
                Anim::Open { from, tiles } => {
                    f.open = from + (open_target - from) * ease(frac(e, OPEN_MS));
                    if s.open {
                        let delay = Duration::from_millis(TILES_DELAY_MS);
                        let delayed = if e < delay {
                            0.0
                        } else {
                            frac(e - delay, TILES_MS)
                        };
                        f.tiles_alpha = tiles + (1.0 - tiles) * delayed;
                    } else {
                        f.tiles_alpha = f.open.min(tiles);
                    }
                }
                Anim::Pop(page) => {
                    f.pops.push((page, pop(frac(e, POP_MS))));
                }
                Anim::Count { from } => {
                    f.count = Some((from, frac(e, COUNT_MS)));
                }
                Anim::Greet(m) => {
                    let (e_expr, pose) = greet_pose(m, e);
                    f.expr = e_expr;
                    f.pose = pose;
                }
                Anim::React(m) => {
                    f.expr = Expr::Happy;
                    f.pose = react_pose(m, e);
                }
                Anim::Arrow => {
                    f.arrow_dy = arrow_dy(e);
                }
                Anim::Try => {
                    f.try_alpha = frac(e, TRY_MS);
                }
            }
        }
        f
    }
}

fn frac(elapsed: Duration, total_ms: u64) -> f32 {
    ((elapsed.as_secs_f64() * 1000.0) / total_ms as f64).clamp(0.0, 1.0) as f32
}

/// Animations started by moving from `old` (`None` when the window just
/// opened) to `new`, continuing smooth transitions from `cur`.
pub fn changes(old: Option<&State>, new: &State, cur: &Frame) -> Vec<Anim> {
    let mut out = Vec::new();
    let entered = old.is_none_or(|o| o.screen != new.screen);
    if entered && new.screen == Screen::Welcome && !new.tried {
        if let Some(m) = new.choices.mascot {
            out.push(Anim::Greet(m));
        }
        out.push(Anim::Arrow);
    }
    if entered && new.screen == Screen::Done {
        if let Some(m) = new.choices.mascot {
            out.push(Anim::React(m));
        }
    }
    let Some(old) = old else {
        return out;
    };
    if old.screen != new.screen || (new.screen == Screen::Welcome && old.tried != new.tried) {
        out.push(Anim::Card);
    }
    if old.choices.style != new.choices.style {
        out.push(Anim::Morph { from: cur.pill });
    }
    if old.open != new.open {
        out.push(Anim::Open { from: cur.open, tiles: cur.tiles_alpha });
    }
    let on_features = old.screen == Screen::Features && new.screen == Screen::Features;
    if (new.open || on_features)
        && (old.choices.ticked != new.choices.ticked || old.pages != new.pages)
    {
        let old_vis = visible(old);
        let new_vis = visible(new);
        if new.open {
            for &page in &new_vis {
                if !old_vis.contains(&page) {
                    out.push(Anim::Pop(page));
                }
            }
        }
        if on_features && old_vis.len() != new_vis.len() {
            out.push(Anim::Count { from: old_vis.len() });
        }
    }
    let mascot_react = old.pokes != new.pokes
        || (old.screen == Screen::Mascot
            && new.screen == Screen::Mascot
            && old.choices.mascot != new.choices.mascot);
    if mascot_react {
        if let Some(m) = new.choices.mascot {
            out.push(Anim::React(m));
        }
    }
    if old.screen == Screen::Open
        && new.screen == Screen::Open
        && (old.try_ok != new.try_ok || old.choices.open_mode != new.choices.open_mode)
    {
        out.push(Anim::Try);
    }
    out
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
        m.start(Anim::Open { from: 0.0, tiles: 0.0 }, t0);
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
        assert_eq!(
            duration(Anim::Open { from: 0.0, tiles: 0.0 }),
            ms(OPEN_MS.max(TILES_DELAY_MS + TILES_MS)),
        );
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

    use crate::config::{OpenMode, Style};
    use crate::i18n::Lang;
    use crate::pages::PanelPages;
    use crate::setup::choices::Choices;
    use crate::setup::layout::{Hit, Screen, State, click, hover};

    fn st(screen: Screen) -> State {
        State::new(screen, Choices::vale(), PanelPages::fresh(), Lang::Id, true)
    }

    #[test]
    fn opening_on_welcome_greets_and_points_up() {
        let s = st(Screen::Welcome);
        let a = changes(None, &s, &Frame::still(0.0, 0.0, Expr::Idle));
        assert!(a.contains(&Anim::Greet(Mascot::Cat)) && a.contains(&Anim::Arrow), "{a:?}");
    }

    #[test]
    fn each_change_starts_its_own_animation() {
        let still = Frame::still(0.0, 0.0, Expr::Idle);
        let shape = st(Screen::Shape);
        let pill = click(&shape, Hit::Shape(Style::Pill)).0;
        assert_eq!(changes(Some(&shape), &pill, &still), vec![Anim::Morph { from: 0.0 }]);
        let feats = State { open: true, ..st(Screen::Features) };
        let ticked = click(&feats, Hit::Feature(Page::Mixer)).0;
        let a = changes(Some(&feats), &ticked, &Frame::still(0.0, 1.0, Expr::Idle));
        assert!(a.contains(&Anim::Pop(Page::Mixer)) && a.contains(&Anim::Count { from: 9 }), "{a:?}");
        let back = changes(Some(&ticked), &feats, &Frame::still(0.0, 1.0, Expr::Idle));
        assert!(!back.iter().any(|x| matches!(x, Anim::Pop(_))), "{back:?}");
        let falk = click(&st(Screen::Mascot), Hit::Mascot(Some(Mascot::Falk))).0;
        assert!(changes(Some(&st(Screen::Mascot)), &falk, &still).contains(&Anim::React(Mascot::Falk)));
        let none = click(&st(Screen::Mascot), Hit::Mascot(None)).0;
        assert!(changes(Some(&st(Screen::Mascot)), &none, &still).is_empty());
        let open = st(Screen::Open);
        let tried = hover(&hover(&open, Some(Hit::Notch)), None);
        assert!(changes(Some(&open), &tried, &still).contains(&Anim::Try));
        let done = click(&open, Hit::Next).0;
        let a = changes(Some(&open), &done, &still);
        assert!(a.contains(&Anim::Card) && a.contains(&Anim::React(Mascot::Cat)), "{a:?}");
    }

    #[test]
    fn a_reversed_morph_starts_where_the_shape_is() {
        let t0 = Instant::now();
        let shape = st(Screen::Shape);
        let pill = click(&shape, Hit::Shape(Style::Pill)).0;
        let mut m = Motion::new(true);
        for a in changes(Some(&shape), &pill, &m.frame(&shape, t0)) {
            m.start(a, t0);
        }
        let mid = t0 + Duration::from_millis(110);
        let before = m.frame(&pill, mid);
        assert!(before.pill > 0.0 && before.pill < 1.0);
        for a in changes(Some(&pill), &shape, &before) {
            m.start(a, mid);
        }
        assert!((m.frame(&shape, mid).pill - before.pill).abs() < 1e-3);
        assert_eq!(m.frame(&shape, mid + Duration::from_millis(MORPH_MS)).pill, 0.0);
    }

    #[test]
    fn tiles_wait_for_the_panel_to_open() {
        let t0 = Instant::now();
        let s = st(Screen::Done);
        let opened = State { open: true, ..s.clone() };
        let mut m = Motion::new(true);
        for a in changes(Some(&s), &opened, &m.frame(&s, t0)) {
            m.start(a, t0);
        }
        assert_eq!(m.frame(&opened, t0 + Duration::from_millis(60)).tiles_alpha, 0.0);
        assert_eq!(m.frame(&opened, t0 + Duration::from_millis(400)), Frame::still(0.0, 1.0, Expr::Idle));
    }

    #[test]
    fn without_motion_every_frame_is_still() {
        let t0 = Instant::now();
        let shape = st(Screen::Shape);
        let pill = click(&shape, Hit::Shape(Style::Pill)).0;
        let mut m = Motion::new(false);
        for a in changes(Some(&shape), &pill, &m.frame(&shape, t0)) {
            m.start(a, t0);
        }
        assert_eq!(m.frame(&pill, t0), Frame::still(1.0, 0.0, Expr::Idle));
        assert!(!m.moving(t0));
    }

    #[test]
    fn welcome_try_pokes_open_mode_and_no_mascot_cases() {
        let still = Frame::still(0.0, 0.0, Expr::Idle);

        // Welcome opened with no mascot still points up, without greeting.
        let mut no_mascot = st(Screen::Welcome);
        no_mascot.choices.mascot = None;
        assert_eq!(changes(None, &no_mascot, &still), vec![Anim::Arrow]);

        // Opening directly on Done reacts without a card slide.
        assert_eq!(changes(None, &st(Screen::Done), &still), vec![Anim::React(Mascot::Cat)]);

        // Welcome try flips tried and opens the panel: both Card and Open fire.
        let welcome = st(Screen::Welcome);
        let tried = hover(&welcome, Some(Hit::Notch));
        assert_eq!(
            changes(Some(&welcome), &tried, &still),
            vec![Anim::Card, Anim::Open { from: 0.0, tiles: 0.0 }],
        );
        // Leaving the notch closes the panel without sliding the card again.
        let closed = hover(&tried, None);
        assert_eq!(
            changes(Some(&tried), &closed, &Frame::still(0.0, 1.0, Expr::Idle)),
            vec![Anim::Open { from: 1.0, tiles: 1.0 }],
        );

        // Going back to a tried Welcome slides the card without re-greeting.
        let shape = State { tried: true, ..st(Screen::Shape) };
        let back = click(&shape, Hit::Back).0;
        assert_eq!(changes(Some(&shape), &back, &still), vec![Anim::Card]);

        // Pokes (including u8 wrap) react when a mascot is chosen.
        let mascot = State { pokes: u8::MAX, ..st(Screen::Mascot) };
        let poked = click(&mascot, Hit::Notch).0;
        assert_eq!(poked.pokes, 0);
        assert_eq!(changes(Some(&mascot), &poked, &still), vec![Anim::React(Mascot::Cat)]);
        // Picking the already-selected mascot starts nothing.
        let same_mascot = click(&mascot, Hit::Mascot(Some(Mascot::Cat))).0;
        assert!(changes(Some(&mascot), &same_mascot, &still).is_empty());

        // Switching open mode on Open fades the try line; leaving Open after
        // a try does not fade the try line even though try_ok resets.
        let open = st(Screen::Open);
        let click_mode = click(&open, Hit::Open(OpenMode::Click)).0;
        assert_eq!(changes(Some(&open), &click_mode, &still), vec![Anim::Try]);
        let done_after_try = click(&State { try_ok: true, ..open }, Hit::Next).0;
        let to_done = changes(Some(&State { try_ok: true, ..st(Screen::Open) }), &done_after_try, &still);
        assert!(!to_done.contains(&Anim::Try) && to_done.contains(&Anim::Card));

        // Done with no mascot slides the card without reacting.
        let mut open_none = st(Screen::Open);
        open_none.choices.mascot = None;
        let done_none = click(&open_none, Hit::Next).0;
        assert_eq!(changes(Some(&open_none), &done_none, &still), vec![Anim::Card]);

        // Language switch starts no animation.
        let en = click(&welcome, Hit::Lang(Lang::En)).0;
        assert!(changes(Some(&welcome), &en, &still).is_empty());
    }

    #[test]
    fn frame_samples_every_running_animation_and_closing_tiles() {
        let t0 = Instant::now();
        let mut m = Motion::new(true);
        let s = State { open: false, ..st(Screen::Features) };

        // Closing panel fades tiles alongside open and reverses smoothly.
        m.start(Anim::Open { from: 1.0, tiles: 1.0 }, t0);
        let mid_close = m.frame(&s, t0 + ms(OPEN_MS / 2));
        assert!(mid_close.open > 0.0 && mid_close.open < 1.0);
        assert_eq!(mid_close.tiles_alpha, mid_close.open);
        let opened = State { open: true, ..s.clone() };
        for a in changes(Some(&s), &opened, &mid_close) {
            m.start(a, t0 + ms(OPEN_MS / 2));
        }
        let reopened = m.frame(&opened, t0 + ms(OPEN_MS / 2));
        assert!((reopened.open - mid_close.open).abs() < 1e-4);
        assert!(mid_close.tiles_alpha > 0.0);
        assert!((reopened.tiles_alpha - mid_close.tiles_alpha).abs() < 1e-4);
        let fading_in = m.frame(&opened, t0 + ms(OPEN_MS / 2 + TILES_DELAY_MS + TILES_MS / 2));
        let want_mid = mid_close.tiles_alpha + (1.0 - mid_close.tiles_alpha) * 0.5;
        assert!((fading_in.tiles_alpha - want_mid).abs() < 1e-4);

        // Card, Pop, Count, Arrow, Try, Greet, React, and happy hold.
        let mut m = Motion::new(true);
        m.start(Anim::Card, t0);
        m.start(Anim::Pop(Page::Mixer), t0);
        m.start(Anim::Count { from: 9 }, t0);
        m.start(Anim::Arrow, t0);
        m.start(Anim::Try, t0);
        m.start(Anim::Greet(Mascot::Falk), t0);

        let f0 = m.frame(&opened, t0);
        assert_eq!((f0.card_dy, f0.card_alpha, f0.try_alpha), (CARD_SLIDE, 0.0, 0.0));
        assert_eq!(f0.count, Some((9, 0.0)));
        assert_eq!(f0.pops.len(), 1);
        assert!((f0.pops[0].1 - 0.3).abs() < 1e-4);
        assert_eq!(f0.expr, Expr::Wave);
        assert!(f0.pose.waving);

        let f_mid = m.frame(&opened, t0 + ms(80));
        assert!(f_mid.card_dy > 0.0 && f_mid.card_dy < CARD_SLIDE);
        assert!((f_mid.card_dy - CARD_SLIDE * (1.0 - f_mid.card_alpha)).abs() < 1e-4);
        assert_eq!(f_mid.count, Some((9, 0.5)));
        assert!((f_mid.try_alpha - 0.5).abs() < 1e-4);

        let f_arrow = m.frame(&opened, t0 + ms(ARROW_DELAY_MS + ARROW_MS / 4));
        assert!((f_arrow.arrow_dy + ARROW_PX).abs() < 0.01);

        // React pose during HOP_MS, then happy face hold until HAPPY_MS.
        m.start(Anim::React(Mascot::Falk), t0);
        let reacting = m.frame(&opened, t0 + ms(100));
        assert_eq!(reacting.expr, Expr::Happy);
        assert_eq!(reacting.pose.hop_px, hop_offset(ms(100)));
        let holding = m.frame(&opened, t0 + ms(HOP_MS + 100));
        assert_eq!(holding.expr, Expr::Happy);
        assert_eq!(holding.pose, Pose::default());
        let settled = m.frame(&opened, t0 + ms(HAPPY_MS));
        assert_eq!(settled.expr, Expr::Idle);

        // With motion off, React still shows the happy face on a still frame.
        let mut off = Motion::new(false);
        off.start(Anim::React(Mascot::Corgi), t0);
        assert_eq!(off.frame(&opened, t0 + ms(100)), Frame::still(0.0, 1.0, Expr::Happy));
        assert_eq!(off.frame(&opened, t0 + ms(HAPPY_MS)), Frame::still(0.0, 1.0, Expr::Idle));
    }

    #[test]
    fn a_quick_leave_before_tiles_appear_never_flashes_them() {
        let t0 = Instant::now();
        let closed = st(Screen::Done);
        let opened = State { open: true, ..closed.clone() };
        let mut m = Motion::new(true);
        for a in changes(Some(&closed), &opened, &m.frame(&closed, t0)) {
            m.start(a, t0);
        }
        let leave_at = t0 + ms(60);
        let cur = m.frame(&opened, leave_at);
        assert!(cur.open > 0.0 && cur.open < 1.0);
        assert_eq!(cur.tiles_alpha, 0.0);

        for a in changes(Some(&opened), &closed, &cur) {
            m.start(a, leave_at);
        }
        for dt in [0, 20, 60, 110, 180, OPEN_MS, 240] {
            let f = m.frame(&closed, leave_at + ms(dt));
            assert_eq!(f.tiles_alpha, 0.0, "tiles flashed at +{dt}ms: {f:?}");
        }
        assert!((m.frame(&closed, leave_at).open - cur.open).abs() < 1e-4);
        assert_eq!(m.frame(&closed, leave_at + ms(OPEN_MS)).open, 0.0);
    }

    #[test]
    fn stopping_the_arrow_lets_motion_rest_once_other_anims_finish() {
        let t0 = Instant::now();
        let mut m = Motion::new(true);
        let greet = Anim::Greet(Mascot::Cat);
        let open = Anim::Open { from: 0.0, tiles: 0.0 };
        m.start(greet, t0);
        m.start(Anim::Arrow, t0);
        m.start(open, t0);
        let others_end = duration(greet).max(duration(open));
        assert!(others_end < duration(Anim::Arrow));
        assert!(m.moving(t0 + others_end));

        m.stop_arrow();
        assert!(m.moving(t0 + ms(100)));
        assert!(!m.moving(t0 + others_end));
    }
}
