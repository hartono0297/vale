//! Kaca's glass policy: which views are glass, when a backdrop capture runs,
//! and when the island falls back to Solid. Pure rules, no Win32 calls.

use std::time::{Duration, Instant};

use crate::config::{GlassPart, NotchFill};

/// The views the island can draw. `Closed` covers idle, the media compact,
/// the lyric, the timer and the recording strips. `Notice` covers both notice
/// kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Panel,
    Notice,
    Closed,
    Eyes,
}

/// Whether a view is drawn as glass. Solid and Transparent never are, the
/// face style never is, and fallback wins over the part setting.
pub fn is_glass(
    fill: NotchFill,
    part: GlassPart,
    face_style: bool,
    fallback: bool,
    slot: Slot,
) -> bool {
    if fill != NotchFill::Glass || face_style || fallback {
        return false;
    }
    match (part, slot) {
        (_, Slot::Eyes) => false,
        (GlassPart::All, _) => true,
        (GlassPart::PanelNotices, Slot::Panel | Slot::Notice) => true,
        (GlassPart::PanelNotices, Slot::Closed) => false,
    }
}

/// The conditions that make Kaca fall back to Solid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Env {
    pub transparency_off: bool,
    pub high_contrast: bool,
    pub saver: bool,
    pub capture_failed: bool,
    /// The island is presented through Windows.UI.Composition, so the glass
    /// is live and a failed snapshot capture does not matter.
    pub live: bool,
}

impl Env {
    /// True if any fallback condition holds.
    pub fn fallback(self) -> bool {
        self.transparency_off
            || self.high_contrast
            || self.saver
            || (self.capture_failed && !self.live)
    }
}

/// What asked for a backdrop capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Morph,
    /// Glass is showing and there is no backdrop.
    Missing,
    Tick,
    Display,
    Raise,
}

/// The shortest gap between two ticked captures.
pub const MIN_GAP: Duration = Duration::from_secs(2);

/// The gap between live ticks that capture with nothing changed under the
/// island, while the panel shows. The panel-area snapshot is the costly one
/// (measured 125 ms CPU per 10 s at a 2 s gap), so it is taken less often.
pub const LIVE_PANEL_GAP: Duration = Duration::from_secs(5);

/// Whether a capture should run now. Only ticks are throttled, and a tick
/// captures only when the area under the island changed. A live island has
/// no change signal to wait for, so its ticks only keep the gap: `MIN_GAP`
/// for the small notch, `LIVE_PANEL_GAP` while the `panel` shows. A change
/// under the island still captures at `MIN_GAP`.
pub fn should_capture(
    trigger: Trigger,
    last: Option<Instant>,
    now: Instant,
    under_changed: bool,
    live: bool,
    panel: bool,
) -> bool {
    match trigger {
        Trigger::Morph | Trigger::Missing | Trigger::Display | Trigger::Raise => true,
        Trigger::Tick => {
            let gap = if under_changed || !(live && panel) { MIN_GAP } else { LIVE_PANEL_GAP };
            (under_changed || live) && last.map_or(true, |t| now.saturating_duration_since(t) >= gap)
        }
    }
}

/// How often live glass measures the backdrop under the closed island.
pub const MEASURE_MS: u32 = 250;

/// How often live glass measures while the panel shows. Over a moving
/// backdrop a measurement can repaint the whole panel, and a full panel
/// paint costs ~40-50 ms CPU on the software renderer (WARP), against a few
/// ms for the closed notch's dirty rect.
pub const LIVE_PANEL_MEASURE_MS: u32 = 500;

/// The measure interval while the `panel` is drawn, or the closed island.
pub fn measure_ms(panel: bool) -> u32 {
    if panel { LIVE_PANEL_MEASURE_MS } else { MEASURE_MS }
}

/// The least time between two polarity flips, so a flickering backdrop
/// cannot make the island blink.
pub const FLIP_DWELL: Duration = Duration::from_millis(400);

/// Whether a polarity flip is allowed now, given when the last one happened.
pub fn flip_allowed(last_flip: Option<Instant>, now: Instant) -> bool {
    last_flip.map_or(true, |t| now.saturating_duration_since(t) >= FLIP_DWELL)
}

/// Whether the measure timer should run: only while live glass shows, the
/// island is in front and the screen is not away.
pub fn measure_due(live: bool, glass_shows: bool, front: bool, away: bool) -> bool {
    live && glass_shows && front && !away
}

/// What to do with the island's capture exclusion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AffinityAction {
    Exclude,
    Restore,
    Leave,
}

/// Decides the exclusion from screen capture. Live glass must not see
/// itself, so it excludes the island while it shows. It restores the
/// default afterwards, unless Vale's own recording runs, because then the
/// recording's Excluder owns the affinity.
pub fn affinity_action(live_glass_shows: bool, recording: bool, excluded_now: bool) -> AffinityAction {
    match (live_glass_shows, recording, excluded_now) {
        (true, _, false) => AffinityAction::Exclude,
        (false, false, true) => AffinityAction::Restore,
        _ => AffinityAction::Leave,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semua_makes_everything_glass_but_the_eyes() {
        for slot in [Slot::Panel, Slot::Notice, Slot::Closed] {
            assert!(is_glass(NotchFill::Glass, GlassPart::All, false, false, slot), "{slot:?}");
        }
        assert!(!is_glass(NotchFill::Glass, GlassPart::All, false, false, Slot::Eyes));
    }

    #[test]
    fn panel_and_notices_keeps_the_closed_notch_solid() {
        assert!(is_glass(NotchFill::Glass, GlassPart::PanelNotices, false, false, Slot::Panel));
        assert!(is_glass(NotchFill::Glass, GlassPart::PanelNotices, false, false, Slot::Notice));
        assert!(!is_glass(NotchFill::Glass, GlassPart::PanelNotices, false, false, Slot::Closed));
    }

    #[test]
    fn face_style_is_never_glass() {
        for slot in [Slot::Panel, Slot::Notice, Slot::Closed, Slot::Eyes] {
            assert!(!is_glass(NotchFill::Glass, GlassPart::All, true, false, slot));
        }
    }

    #[test]
    fn fallback_wins_over_part() {
        assert!(!is_glass(NotchFill::Glass, GlassPart::All, false, true, Slot::Panel));
        assert!(Env { saver: true, ..Env::default() }.fallback());
        assert!(!Env::default().fallback());
    }

    #[test]
    fn solid_and_tembus_are_never_glass() {
        for fill in [NotchFill::Solid, NotchFill::Transparent] {
            assert!(!is_glass(fill, GlassPart::All, false, false, Slot::Panel));
        }
    }

    #[test]
    fn ticks_capture_only_on_a_real_change_and_not_too_often() {
        let t0 = Instant::now();
        let soon = t0 + Duration::from_millis(500);
        let later = t0 + MIN_GAP;
        assert!(!should_capture(Trigger::Tick, Some(t0), later, false, false, false), "nothing changed");
        assert!(!should_capture(Trigger::Tick, Some(t0), soon, true, false, false), "too soon");
        assert!(should_capture(Trigger::Tick, Some(t0), later, true, false, false));
        assert!(should_capture(Trigger::Tick, None, soon, true, false, false));
        for t in [Trigger::Morph, Trigger::Missing, Trigger::Display, Trigger::Raise] {
            assert!(should_capture(t, Some(t0), soon, false, false, false), "{t:?}");
        }
    }

    #[test]
    fn live_glass_ignores_a_failed_capture() {
        assert!(!Env { capture_failed: true, live: true, ..Default::default() }.fallback());
        assert!(Env { capture_failed: true, live: false, ..Default::default() }.fallback());
    }

    #[test]
    fn live_ticks_keep_only_the_gap() {
        let t0 = Instant::now();
        assert!(should_capture(Trigger::Tick, Some(t0), t0 + MIN_GAP, false, true, false));
        assert!(!should_capture(Trigger::Tick, Some(t0), t0 + MIN_GAP, false, false, false));
        assert!(!should_capture(Trigger::Tick, Some(t0), t0 + Duration::from_secs(1), false, true, false));
    }

    #[test]
    fn live_panel_ticks_wait_longer_when_nothing_changed() {
        let t0 = Instant::now();
        let tick = |at, changed, live, panel| should_capture(Trigger::Tick, Some(t0), at, changed, live, panel);
        assert!(!tick(t0 + MIN_GAP, false, true, true));
        assert!(tick(t0 + LIVE_PANEL_GAP, false, true, true));
        assert!(tick(t0 + MIN_GAP, false, true, false));
        assert!(tick(t0 + MIN_GAP, true, true, true), "a change under the island keeps MIN_GAP");
        assert!(tick(t0 + MIN_GAP, true, false, true));
        assert!(!tick(t0 + LIVE_PANEL_GAP, false, false, true), "classic: unchanged never captures");
        assert!(!tick(t0 + MIN_GAP - Duration::from_millis(1), true, true, true));
    }

    #[test]
    fn flip_dwell_gates_flips() {
        let now = Instant::now();
        assert!(flip_allowed(None, now));
        assert!(!flip_allowed(Some(now - Duration::from_millis(399)), now));
        assert!(flip_allowed(Some(now - Duration::from_millis(400)), now));
    }

    #[test]
    fn the_open_panel_measures_half_as_often() {
        assert_eq!(measure_ms(false), 250);
        assert_eq!(measure_ms(true), 500);
    }

    #[test]
    fn measure_runs_only_when_everything_holds() {
        for bits in 0..16u8 {
            let (l, g, f, a) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
            assert_eq!(measure_due(l, g, f, a), l && g && f && !a, "{bits:04b}");
        }
    }

    #[test]
    fn affinity_follows_glass_and_recording() {
        use AffinityAction::*;
        for recording in [false, true] {
            assert_eq!(affinity_action(true, recording, false), Exclude);
            assert_eq!(affinity_action(true, recording, true), Leave);
        }
        assert_eq!(affinity_action(false, false, true), Restore);
        assert_eq!(affinity_action(false, false, false), Leave);
        assert_eq!(affinity_action(false, true, true), Leave);
        assert_eq!(affinity_action(false, true, false), Leave);
    }
}
