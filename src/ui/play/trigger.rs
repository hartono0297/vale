//! When a story may play and which one.

use std::time::Duration;

use crate::theme::{Mascot, MascotLook, MascotPlay};
use crate::ui::mascot3d::Status;
use crate::ui::play::stories::ready_in;

/// An automatic story only plays once the owner has been idle this long: any
/// sooner they are mid-keystroke.
pub const PRESENCE_MIN: Duration = Duration::from_secs(15);
/// Past this they have left the desk and nobody would see it.
pub const PRESENCE_MAX: Duration = Duration::from_secs(300);
/// How long the island takes to settle back when a story is cut short.
pub const WIND_DOWN: Duration = Duration::from_millis(200);

/// Why a story is being picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Idle,
    Hour,
    Greeting,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Story {
    PetakUmpet,
    BantalAngka,
    PianoEkor,
    SyalEkor,
    PenasaranJam,
    PelukPulau,
    Bungee,
    Kelelawar,
    MalingAngka,
    TerbangKeliling,
    Zoomies,
    AmbilAngka,
    PantatLubang,
}

impl Story {
    pub fn mascot(self) -> Mascot {
        match self {
            Self::PetakUmpet | Self::BantalAngka | Self::PianoEkor | Self::SyalEkor => Mascot::Cat,
            Self::PenasaranJam | Self::PelukPulau | Self::Bungee => Mascot::Octopus,
            Self::Kelelawar | Self::MalingAngka | Self::TerbangKeliling => Mascot::Falk,
            Self::Zoomies | Self::AmbilAngka | Self::PantatLubang => Mascot::Corgi,
        }
    }

    /// The story plays with the clock digits, so it is skipped when the clock
    /// is off.
    pub fn needs_clock(self) -> bool {
        matches!(
            self,
            Self::BantalAngka
                | Self::PianoEkor
                | Self::PenasaranJam
                | Self::MalingAngka
                | Self::AmbilAngka
        )
    }

    pub fn secs(self) -> f32 {
        match self {
            Self::PetakUmpet => 7.8,
            Self::BantalAngka => 8.6,
            Self::PianoEkor | Self::SyalEkor => 8.4,
            Self::PenasaranJam => 7.6,
            Self::PelukPulau => 7.8,
            Self::Bungee => 7.4,
            Self::Kelelawar => 7.6,
            Self::MalingAngka => 7.8,
            Self::TerbangKeliling => 7.9,
            Self::Zoomies | Self::AmbilAngka => 8.6,
            Self::PantatLubang => 7.6,
        }
    }

    /// The story preferred for a greeting.
    fn warm(mascot: Mascot) -> Self {
        match mascot {
            Mascot::Cat => Self::SyalEkor,
            Mascot::Octopus => Self::PelukPulau,
            Mascot::Falk => Self::TerbangKeliling,
            Mascot::Corgi => Self::Zoomies,
        }
    }
}

pub(crate) const ALL: [Story; 13] = [
    Story::PetakUmpet,
    Story::BantalAngka,
    Story::PianoEkor,
    Story::SyalEkor,
    Story::PenasaranJam,
    Story::PelukPulau,
    Story::Bungee,
    Story::Kelelawar,
    Story::MalingAngka,
    Story::TerbangKeliling,
    Story::Zoomies,
    Story::AmbilAngka,
    Story::PantatLubang,
];

pub fn presence_ok(since_input: Duration) -> bool {
    (PRESENCE_MIN..=PRESENCE_MAX).contains(&since_input)
}

/// `story` is the mascot's, and not a clock one while the clock is off.
fn owns(story: Story, mascot: Mascot, clock_on: bool) -> bool {
    story.mascot() == mascot && (clock_on || !story.needs_clock())
}

/// `story` is the mascot's to play now: it owns it and it is ready
/// in `style` (`stories::ready_in`).
fn playable(story: Story, mascot: Mascot, clock_on: bool, style: MascotLook) -> bool {
    owns(story, mascot, clock_on) && ready_in(story, style)
}

/// Every story the mascot owns, ready or not, without the clock ones when
/// the clock is off.
#[cfg(test)]
fn owned(mascot: Mascot, clock_on: bool) -> Vec<Story> {
    ALL.into_iter().filter(|s| owns(*s, mascot, clock_on)).collect()
}

/// The stories the mascot can play in `style`. Empty when none is ready, and then it
/// never plays (`gate::Env::has_story`).
pub fn pool(mascot: Mascot, clock_on: bool, style: MascotLook) -> Vec<Story> {
    ALL.into_iter().filter(|s| playable(*s, mascot, clock_on, style)).collect()
}

/// `pool` is not empty, without building it (read on every frame of a play).
pub fn has_ready(mascot: Mascot, clock_on: bool, style: MascotLook) -> bool {
    ALL.into_iter().any(|s| playable(s, mascot, clock_on, style))
}

/// Whether a story can be drawn: in a 3D look none starts before the mascot
/// is there. One already `playing` goes on.
pub fn drawable(style: MascotLook, status: Status, playing: bool) -> bool {
    !style.is_3d() || playing || status == Status::Ready
}

/// Never returns `last`, unless it is the pool's only story. `roll` is a
/// random number from the caller, so the choice is deterministic in it. The
/// pool is not empty: the gates keep a mascot without one from starting.
pub fn pick(
    mascot: Mascot,
    clock_on: bool,
    style: MascotLook,
    last: Option<Story>,
    moment: Moment,
    roll: u32,
) -> Story {
    pick_from(&pool(mascot, clock_on, style), mascot, last, moment, roll)
}

/// `pick` from `pool`, the stories of `mascot`.
fn pick_from(pool: &[Story], mascot: Mascot, last: Option<Story>, moment: Moment, roll: u32) -> Story {
    let mut fresh: Vec<Story> = pool.iter().copied().filter(|s| Some(*s) != last).collect();
    // A one-story pool plays it again rather than nothing.
    if fresh.is_empty() {
        fresh = pool.to_vec();
    }
    if moment == Moment::Greeting {
        let warm = Story::warm(mascot);
        if fresh.contains(&warm) {
            return warm;
        }
    }
    if moment == Moment::Hour {
        let clock: Vec<Story> = fresh.iter().copied().filter(|s| s.needs_clock()).collect();
        if !clock.is_empty() {
            return clock[roll as usize % clock.len()];
        }
    }
    fresh[roll as usize % fresh.len()]
}

/// A preset's idle wait in minutes, `(low, high)`, `None` when it has no timer.
pub fn wait_range(preset: MascotPlay) -> Option<(u64, u64)> {
    match preset {
        MascotPlay::Sering => Some((8, 15)),
        MascotPlay::Sesekali => Some((15, 35)),
        MascotPlay::Jarang => Some((45, 90)),
        MascotPlay::Sapaan | MascotPlay::Mati => None,
    }
}

/// How long to wait before an idle story, `None` when the preset has no timer.
pub fn wait_for(preset: MascotPlay, roll: u32) -> Option<Duration> {
    let (lo, hi) = wait_range(preset)?;
    let (lo, hi) = (lo * 60, hi * 60);
    Some(Duration::from_secs(lo + u64::from(roll) % (hi - lo + 1)))
}

/// The steps, in hours, the owner can pick for the stories on the hour (0 is off).
pub const HOUR_STEPS: [u8; 6] = [0, 1, 2, 3, 4, 6];
/// How long past the hour a story on the hour may still start.
pub const HOUR_WINDOW: Duration = Duration::from_secs(10 * 60);
/// How soon to ask the gate again while it refuses an hour story.
pub const HOUR_RETRY: Duration = Duration::from_secs(30);

/// Time from the local `hour:min:sec` to the next multiple of `step` hours
/// strictly after it, clamped to 24:00. `None` when `step` is 0.
pub fn next_hour(hour: u32, min: u32, sec: u32, step: u8) -> Option<Duration> {
    if step == 0 {
        return None;
    }
    let step = u32::from(step);
    let target = ((hour / step + 1) * step).min(24);
    let now = hour * 3600 + min * 60 + sec;
    Some(Duration::from_secs(u64::from(target * 3600 - now)))
}

/// The hours of the day (0 to 23) that are multiples of `step`, none for 0.
pub fn hours_of(step: u8) -> Vec<u32> {
    if step == 0 {
        return Vec::new();
    }
    (0..24).step_by(usize::from(step)).collect()
}

/// The least time between two automatic stories.
pub fn cooldown(preset: MascotPlay) -> Duration {
    let mins = match preset {
        MascotPlay::Sering => 6,
        MascotPlay::Sesekali | MascotPlay::Sapaan => 12,
        MascotPlay::Jarang => 40,
        MascotPlay::Mati => 0,
    };
    Duration::from_secs(mins * 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::mascot3d::figures;

    #[test]
    fn the_presence_window_is_fifteen_seconds_to_five_minutes() {
        assert!(!presence_ok(Duration::from_secs(14)));
        assert!(presence_ok(Duration::from_secs(15)));
        assert!(presence_ok(Duration::from_secs(299)));
        assert!(presence_ok(Duration::from_secs(300)));
        assert!(!presence_ok(Duration::from_millis(300_001)));
        assert!(!presence_ok(Duration::from_secs(301)));
    }

    #[test]
    fn every_mascot_owns_at_least_two_stories_without_the_clock() {
        // By design, once every story is ready (Part 2).
        for &m in Mascot::ALL {
            assert!(owned(m, true).len() >= 3, "{m:?}");
            assert!(owned(m, false).len() >= 2, "{m:?} without the clock");
            assert!(owned(m, false).iter().all(|s| !s.needs_clock()), "{m:?}");
        }
    }

    #[test]
    fn with_the_clock_off_every_mascot_keeps_two_stories() {
        // The real pool, ready stories only: the four clock stories drop out
        // and each mascot still has two to choose between.
        for &m in Mascot::ALL {
            let pool = pool(m, false, MascotLook::Datar);
            assert!(pool.len() >= 2, "{m:?}: {pool:?}");
            assert!(pool.iter().all(|s| !s.needs_clock()), "{m:?}: {pool:?}");
            assert!(has_ready(m, false, MascotLook::Datar), "{m:?}");
        }
    }

    #[test]
    fn only_ready_stories_are_in_the_pool() {
        for &m in Mascot::ALL {
            for clock_on in [true, false] {
                let want: Vec<Story> = owned(m, clock_on).into_iter().filter(|s| ready_in(*s, MascotLook::Datar)).collect();
                assert_eq!(pool(m, clock_on, MascotLook::Datar), want, "{m:?} clock_on={clock_on}");
            }
        }
        // Derived, no per-mascot lists (P27): every story is ready, so the
        // pool is all the mascot owns, never empty and never a clock story
        // with the clock off.
        for &m in Mascot::ALL {
            for clock_on in [true, false] {
                assert_eq!(pool(m, clock_on, MascotLook::Datar), owned(m, clock_on), "{m:?} clock_on={clock_on}");
                assert!(!pool(m, clock_on, MascotLook::Datar).is_empty(), "{m:?} clock_on={clock_on}");
            }
            assert!(pool(m, false, MascotLook::Datar).iter().all(|s| !s.needs_clock()), "{m:?}");
        }
    }

    #[test]
    fn has_ready_says_whether_the_pool_has_a_story() {
        for &m in Mascot::ALL {
            for clock_on in [true, false] {
                assert_eq!(has_ready(m, clock_on, MascotLook::Datar), !pool(m, clock_on, MascotLook::Datar).is_empty(), "{m:?} clock_on={clock_on}");
            }
        }
        assert!(has_ready(Mascot::Falk, true, MascotLook::Datar));
        assert!(has_ready(Mascot::Corgi, false, MascotLook::Datar));
    }

    #[test]
    fn it_waits_for_ready() {
        for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
            for status in [Status::Off, Status::Preparing, Status::Unsupported] {
                assert!(!drawable(style, status, false), "{style:?} {status:?}");
                // One that runs is not ended by it.
                assert!(drawable(style, status, true), "{style:?} {status:?}");
            }
            assert!(drawable(style, Status::Ready, false), "{style:?}");
        }
        assert!(drawable(MascotLook::Datar, Status::Off, false));
    }

    #[test]
    fn a_3d_look_plays_only_the_stories_with_figures() {
        for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
            for &m in Mascot::ALL {
                for clock_on in [true, false] {
                    let want: Vec<Story> = owned(m, clock_on).into_iter().filter(|s| figures::ready(*s)).collect();
                    assert_eq!(pool(m, clock_on, style), want, "{m:?} {style:?}");
                    assert_eq!(has_ready(m, clock_on, style), !want.is_empty(), "{m:?} {style:?}");
                }
            }
        }
    }

    #[test]
    fn a_one_story_pool_plays_its_story_again() {
        for moment in [Moment::Idle, Moment::Hour, Moment::Greeting, Moment::Manual] {
            for roll in 0..20 {
                let s = pick_from(&[Story::MalingAngka], Mascot::Falk, Some(Story::MalingAngka), moment, roll);
                assert_eq!(s, Story::MalingAngka, "{moment:?} roll={roll}");
            }
        }
    }

    #[test]
    fn the_clock_stories_are_exactly_the_five_with_digits() {
        let clock: Vec<Story> = ALL.into_iter().filter(|s| s.needs_clock()).collect();
        assert_eq!(
            clock,
            [
                Story::BantalAngka,
                Story::PianoEkor,
                Story::PenasaranJam,
                Story::MalingAngka,
                Story::AmbilAngka
            ]
        );
    }

    #[test]
    fn a_pick_never_repeats_the_last_story() {
        for &m in Mascot::ALL {
            for clock_on in [true, false] {
                let p = owned(m, clock_on);
                for &last in &p {
                    for moment in [Moment::Idle, Moment::Hour, Moment::Greeting, Moment::Manual] {
                        for roll in 0..50 {
                            assert_ne!(
                                pick_from(&p, m, Some(last), moment, roll),
                                last,
                                "{m:?} {moment:?} roll={roll}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_pick_reaches_every_other_story_in_the_pool() {
        for &m in Mascot::ALL {
            let p = owned(m, true);
            let last = Some(p[0]);
            let seen: std::collections::HashSet<Story> = (0..50)
                .map(|r| pick_from(&p, m, last, Moment::Idle, r))
                .collect();
            assert_eq!(seen.len(), p.len() - 1, "{m:?}");
        }
    }

    #[test]
    fn the_hour_prefers_a_clock_story_and_the_greeting_a_warm_one() {
        let pick = |m: Mascot, clock_on: bool, last: Option<Story>, moment: Moment, roll: u32| {
            pick_from(&owned(m, clock_on), m, last, moment, roll)
        };
        for roll in 0..20 {
            assert!(pick(Mascot::Cat, true, None, Moment::Hour, roll).needs_clock());
            assert_eq!(
                pick(Mascot::Octopus, true, None, Moment::Greeting, roll),
                Story::PelukPulau
            );
            assert_eq!(
                pick(Mascot::Cat, true, None, Moment::Greeting, roll),
                Story::SyalEkor
            );
            assert_eq!(
                pick(Mascot::Falk, false, None, Moment::Greeting, roll),
                Story::TerbangKeliling
            );
            assert_eq!(pick(Mascot::Corgi, false, None, Moment::Greeting, roll), Story::Zoomies);
            assert_eq!(pick(Mascot::Corgi, true, None, Moment::Hour, roll), Story::AmbilAngka);
        }
        assert!(
            !pick(Mascot::Cat, false, None, Moment::Hour, 0).needs_clock(),
            "no clock, no clock story"
        );
    }

    #[test]
    fn the_hour_still_avoids_a_repeat_when_one_clock_story_is_left() {
        // The octopus has one clock story: it was just played, so the hour
        // falls back to the ordinary pick instead of repeating it.
        let s = pick_from(
            &owned(Mascot::Octopus, true),
            Mascot::Octopus,
            Some(Story::PenasaranJam),
            Moment::Hour,
            0,
        );
        assert_ne!(s, Story::PenasaranJam);
        assert_eq!(s.mascot(), Mascot::Octopus);
    }

    #[test]
    fn the_presets_carry_the_specs_waits_and_cooldowns() {
        assert_eq!(wait_for(MascotPlay::Mati, 0), None);
        assert_eq!(wait_for(MascotPlay::Sapaan, 0), None);
        for (p, lo, hi) in [
            (MascotPlay::Sering, 8, 15),
            (MascotPlay::Sesekali, 15, 35),
            (MascotPlay::Jarang, 45, 90),
        ] {
            let waits: Vec<u64> = (0..3000)
                .map(|r| wait_for(p, r).unwrap().as_secs())
                .collect();
            assert!(
                waits.iter().all(|w| (lo * 60..=hi * 60).contains(w)),
                "{p:?}"
            );
            assert_eq!(
                *waits.iter().min().unwrap(),
                lo * 60,
                "{p:?} reaches the low end"
            );
            assert_eq!(
                *waits.iter().max().unwrap(),
                hi * 60,
                "{p:?} reaches the high end"
            );
        }
        for (p, mins) in [
            (MascotPlay::Sering, 6),
            (MascotPlay::Sesekali, 12),
            (MascotPlay::Jarang, 40),
            (MascotPlay::Sapaan, 12),
        ] {
            assert_eq!(cooldown(p), Duration::from_secs(mins * 60), "{p:?}");
        }
    }

    #[test]
    fn next_hour_counts_to_the_next_multiple_strictly_after_now() {
        let m = |h, mi, s| (h, mi, s);
        let cases = [
            (m(1, 30, 0), 1u8, 30 * 60),
            (m(1, 0, 0), 1, 3600),
            (m(23, 59, 59), 2, 1),
            (m(23, 59, 59), 6, 1),
            (m(18, 0, 0), 6, 6 * 3600),
            (m(17, 59, 59), 6, 1),
            (m(0, 0, 0), 3, 3 * 3600),
            (m(13, 10, 0), 4, 2 * 3600 + 50 * 60),
            (m(21, 0, 0), 5, 3 * 3600), // 5 does not divide 24: clamps at 24:00
        ];
        for ((h, mi, s), step, secs) in cases {
            assert_eq!(next_hour(h, mi, s, step), Some(Duration::from_secs(secs)), "{h}:{mi}:{s} step {step}");
        }
        assert_eq!(next_hour(10, 0, 0, 0), None);
    }

    #[test]
    fn hours_of_lists_the_multiples_from_midnight() {
        assert_eq!(hours_of(0), Vec::<u32>::new());
        assert_eq!(hours_of(1).len(), 24);
        assert_eq!(hours_of(2), vec![0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22]);
        assert_eq!(hours_of(3), vec![0, 3, 6, 9, 12, 15, 18, 21]);
        assert_eq!(hours_of(4), vec![0, 4, 8, 12, 16, 20]);
        assert_eq!(hours_of(6), vec![0, 6, 12, 18]);
    }

    #[test]
    fn wait_range_is_the_table_wait_for_draws_from() {
        assert_eq!(wait_range(MascotPlay::Sering), Some((8, 15)));
        assert_eq!(wait_range(MascotPlay::Sesekali), Some((15, 35)));
        assert_eq!(wait_range(MascotPlay::Jarang), Some((45, 90)));
        assert_eq!(wait_range(MascotPlay::Sapaan), None);
        assert_eq!(wait_range(MascotPlay::Mati), None);
    }

    #[test]
    fn the_wind_down_is_two_hundred_milliseconds() {
        assert_eq!(WIND_DOWN, Duration::from_millis(200));
    }

    #[test]
    fn each_story_lasts_as_long_as_the_mockup() {
        let secs: Vec<f32> = ALL.iter().map(|s| s.secs()).collect();
        assert_eq!(secs, [7.8, 8.6, 8.4, 8.4, 7.6, 7.8, 7.4, 7.6, 7.8, 7.9, 8.6, 8.6, 7.6]);
    }

    #[test]
    fn each_mascot_owns_exactly_its_stories() {
        assert_eq!(
            owned(Mascot::Cat, true),
            vec![
                Story::PetakUmpet,
                Story::BantalAngka,
                Story::PianoEkor,
                Story::SyalEkor
            ]
        );
        assert_eq!(
            owned(Mascot::Octopus, true),
            vec![Story::PenasaranJam, Story::PelukPulau, Story::Bungee]
        );
        assert_eq!(
            owned(Mascot::Falk, true),
            vec![Story::Kelelawar, Story::MalingAngka, Story::TerbangKeliling]
        );
    }

    #[test]
    fn the_corgi_owns_three_stories_two_without_the_clock() {
        let corgi = [Story::Zoomies, Story::AmbilAngka, Story::PantatLubang];
        assert!(corgi.iter().all(|s| s.mascot() == Mascot::Corgi));
        assert_eq!(owned(Mascot::Corgi, true), corgi.to_vec());
        assert_eq!(owned(Mascot::Corgi, false), vec![Story::Zoomies, Story::PantatLubang]);
        assert_eq!(corgi.map(Story::secs), [8.6, 8.6, 7.6]);
        assert_eq!(Story::warm(Mascot::Corgi), Story::Zoomies);
        assert_eq!(pool(Mascot::Corgi, true, MascotLook::Datar), corgi.to_vec());
        assert_eq!(pool(Mascot::Corgi, false, MascotLook::Datar), vec![Story::Zoomies, Story::PantatLubang]);
        assert!(has_ready(Mascot::Corgi, true, MascotLook::Datar) && has_ready(Mascot::Corgi, false, MascotLook::Datar));
    }

    #[test]
    fn all_holds_every_story_once() {
        // An exhaustive match with no wildcard: adding a variant to `Story`
        // stops this compiling until it is added here and to `ALL` too.
        fn index(s: Story) -> usize {
            match s {
                Story::PetakUmpet => 0,
                Story::BantalAngka => 1,
                Story::PianoEkor => 2,
                Story::SyalEkor => 3,
                Story::PenasaranJam => 4,
                Story::PelukPulau => 5,
                Story::Bungee => 6,
                Story::Kelelawar => 7,
                Story::MalingAngka => 8,
                Story::TerbangKeliling => 9,
                Story::Zoomies => 10,
                Story::AmbilAngka => 11,
                Story::PantatLubang => 12,
            }
        }
        let mut count = [0; 13];
        for s in ALL {
            count[index(s)] += 1;
        }
        assert_eq!(count, [1; 13], "each story must appear in ALL exactly once");
    }
}
