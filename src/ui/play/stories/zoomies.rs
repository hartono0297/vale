//! The corgi's "Zoomies": out of its slot it runs laps inside the island,
//! faster each time, never into the clock, the island swaying at each
//! turn; then it sploots flat, pants and walks home to be the face
//! again.
//! Timeline from `docs/design/maskot-corgi.html`, story `zoomies`,
//! compressed to 8.6 s (shorter runs and panting, every beat kept; the
//! sheet's 200 ms regroup is the app's own wind-down after `secs`).

use std::f32::consts::TAU;

use super::corgi_cast::{Cast, Lane, cast, lane, seg, walk};
use super::{Ease, MascotShot, Shot, Stage, blinks, bump, island_box, kept, kf, lerp};
use crate::ui::mascot::corgi_ink;
use crate::ui::play::art::corgi::{BodyPose, Figure, HEAD_DX};
use crate::ui::play::shape::{lip_dent, rigid};
use crate::ui::play::trigger::Story;
use crate::ui::robot::Expr;

use Ease::{Io, Lin};

/// The body takes the slot over (the head fading in over the slot head)
/// and hands it back over these spans.
const SHOW_IN: (f32, f32) = (0.45, 0.6);
const SHOW_OUT: (f32, f32) = (7.8, 7.95);
/// Distance walked per gait stride, grid units.
const STRIDE: f32 = 7.0;

/// The head's scoot from its slot to the start of the lane and back.
fn scoot(t: f32) -> f32 {
    kf(t, &[(0.0, 0.0, Lin), (0.45, 1.0, Io), (7.95, 1.0, Lin), (8.4, 0.0, Io)])
}

/// How far the figure has taken the slot over.
fn show(t: f32) -> f32 {
    kf(t, &[(SHOW_IN.0, 0.0, Lin), (SHOW_IN.1, 1.0, Lin), (SHOW_OUT.0, 1.0, Lin), (SHOW_OUT.1, 0.0, Lin)])
}

/// The body grows from the chin once the figure has the slot and shrinks
/// away before it hands it back.
fn grow(t: f32) -> f32 {
    seg(t, 0.6, 0.9).min(1.0 - seg(t, 7.45, 7.75))
}

/// The walk's keyed stops `(time, x, facing)`: a lap out and back, a short
/// lap, a long one, then the run to mid-lane where it sploots, and the walk
/// home. `L`, `R` the lane's ends, `N` just right of `L`, `M` mid-lane.
fn stops(l: &Lane) -> [(f32, f32, f32); 11] {
    let (left, right) = (l.left, l.right);
    let n = left + 0.094 * (right - left);
    let m = left + 0.47 * (right - left);
    [
        (0.6, left, 1.0),
        (0.95, left, 1.0),
        (1.75, right, 1.0),
        (1.99, right, -1.0),
        (2.75, n, -1.0),
        (2.99, n, 1.0),
        (3.6, right, 1.0),
        (3.84, right, -1.0),
        (4.4, m, -1.0),
        (6.6, m, -1.0),
        (7.4, left, -1.0),
    ]
}

/// The gait's speed: faster each lap, slow again for the walk home. It
/// changes only at stops.
fn speed(t: f32) -> f32 {
    if t < 1.75 {
        0.5
    } else if t < 2.99 {
        0.7
    } else if t < 6.6 {
        1.0
    } else {
        0.2
    }
}

/// Flat on its belly, legs out.
fn sploot(t: f32) -> f32 {
    seg(t, 4.4, 4.8).min(1.0 - seg(t, 6.25, 6.55))
}

/// The island's sway, degrees: a kick at each turn at the lane's ends.
fn swing(t: f32) -> f32 {
    1.8 * bump(t, 1.75, 0.5) - 1.8 * bump(t, 2.75, 0.5) + 2.16 * bump(t, 3.6, 0.5)
}

/// The head's pant, grid units down: 3.6 Hz while it lies flat.
fn pant(t: f32) -> f32 {
    if (4.9..6.3).contains(&t) {
        0.8 * (TAU * 3.6 * (t - 4.9)).sin() * seg(t, 4.9, 5.0).min(1.0 - seg(t, 6.2, 6.3))
    } else {
        0.0
    }
}

/// The face: happy while it runs, panting and walking home, ears back on
/// the run, a look ahead as it scoots out.
fn face(t: f32) -> MascotShot {
    let happy = (0.95..4.4).contains(&t) || (4.9..6.3).contains(&t) || (6.6..7.4).contains(&t);
    MascotShot {
        expr: if happy { Expr::Happy } else { Expr::Idle },
        ear_flap: -6.0 * seg(t, 0.95, 1.1).min(1.0 - seg(t, 4.25, 4.4)),
        glance: (2.5 * seg(t, 0.25, 0.45).min(1.0 - seg(t, 7.95, 8.35)), 0.0),
        blink: blinks(t, &[5.72]) > 0.25,
        ..MascotShot::REST
    }
}

/// The story's shot on `stage`.
pub fn shot(stage: &Stage) -> Shot {
    let Stage { style, shape: s, beat, look, .. } = *stage;
    let (t, a) = (beat.cut_at.map_or(beat.t, |c| beat.t.min(c)), beat.alpha.clamp(0.0, 1.0));
    let mut out = Shot::rest(style, s);
    if t <= 0.0 || t >= Story::Zoomies.secs() || a == 0.0 {
        return out;
    }
    let Some(lane) = lane(style, s, stage.room()) else {
        return out;
    };
    let u = lane.unit;
    // The island sways only as the wind-down lets it; the head scoots from
    // its slot to the start of the lane and back home, facing as it walks.
    let settle = kept(a, 0.0, 0.58);
    out.deform.swing_deg = swing(t) * settle;
    let w = walk(t, &stops(&lane), STRIDE);
    let x = lerp(lane.rest.0 - (32.0 + HEAD_DX * w.face) * u, w.x, scoot(t));
    let m = rigid(style, s, &out.deform);
    let pose = BodyPose { phase: w.phase, gait: w.gait, speed: speed(t), sploot: sploot(t), wag: (4.9..6.3).contains(&t), t, ..BodyPose::STAND };
    let fig = Figure { face: w.face, grow: grow(t), pose, head_dy: pant(t), head: face(t) };
    let cue = cast(&mut out, &lane, &m, a, &Cast { show: show(t), x, lift: 0.0, fig }, corgi_ink(look.corgi));
    // Lying flat it presses the lip down under its chest.
    if sploot(t) > 0.0 {
        out.deform.dents.push(lip_dent(style, s, cue.head.0, 7.5, 1.4 * sploot(t) * settle));
    }
    out.island = island_box(style, s, &out.deform);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{CorgiColor, Mascot};
    use crate::ui::cat_style::CatLook;
    use crate::ui::play::shape::is_rest;
    use crate::ui::play::state::Beat;
    use crate::ui::play::stories::{Draw, FRAME_FADE, Slot, figure_heads, wind_down_frames};
    use crate::ui::play::testing::shape;
    use crate::ui::robot::GRID;
    use crate::config::Style;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-3, "{a} != {b}")
    }

    /// The lane of the Notch 190 x 34 with the clock, spread whole:
    /// left 242, right 299.
    fn lane_190() -> Lane {
        let s = crate::ui::play::testing::shape(Style::Notch, 190.0, 34.0);
        let look = crate::ui::cat_style::CatLook { mascot: crate::theme::Mascot::Corgi, ..Default::default() };
        let beat = crate::ui::play::state::Beat { spread: 1.0, alpha: 1.0, t: 1.0, cut_at: None };
        let st = Stage::idle(Style::Notch, s, beat, look, true);
        lane(Style::Notch, s, st.room()).unwrap()
    }

    #[test]
    fn the_stops_fit_the_lane_and_every_turn_takes_240_ms() {
        let l = lane_190();
        let s = stops(&l);
        assert_eq!((s[0].1, s[2].1, s[4].1, s[8].1, s[10].1), (l.left, l.right, l.left + 0.094 * 57.0, l.left + 0.47 * 57.0, l.left));
        for w in s.windows(2) {
            if w[0].1 == w[1].1 && w[0].2 != w[1].2 {
                close(w[1].0 - w[0].0, 0.24)
            }
        }
        assert_eq!((s[0].0, s[10].0), (0.6, 7.4));
    }

    #[test]
    fn the_island_swings_at_each_turn_and_rests_between() {
        assert_eq!(swing(1.0), 0.0);
        close(swing(2.0), 1.8);
        close(swing(3.0), -1.8);
        close(swing(3.85), 2.16);
        assert_eq!(swing(4.2), 0.0);
    }

    #[test]
    fn it_runs_faster_then_walks_home() {
        assert_eq!([speed(1.0), speed(2.0), speed(3.2), speed(7.0)], [0.5, 0.7, 1.0, 0.2]);
    }

    #[test]
    fn the_sploot_comes_down_pants_and_gets_up() {
        assert_eq!((sploot(4.3), sploot(5.5), sploot(6.6)), (0.0, 1.0, 0.0));
        close(pant(5.5), 0.675_462);
        assert_eq!((pant(4.8), pant(6.4)), (0.0, 0.0));
    }

    #[test]
    fn the_body_shows_only_between_the_hand_overs() {
        assert_eq!((show(0.3), show(0.6), show(7.0), show(8.0)), (0.0, 1.0, 1.0, 0.0));
        assert_eq!((grow(0.55), grow(0.9), grow(7.0), grow(7.8)), (0.0, 1.0, 1.0, 0.0));
        close(grow(0.75), 0.5);
        // Grown only once the figure has the slot, gone before it hands it back.
        assert!(grow(SHOW_IN.1) == 0.0 && grow(SHOW_OUT.0) == 0.0);
    }

    #[test]
    fn the_faces_are_the_sheets_in_the_apps_expressions() {
        assert_eq!([face(1.2).expr, face(4.6).expr, face(5.5).expr, face(7.6).expr], [Expr::Happy, Expr::Idle, Expr::Happy, Expr::Idle]);
        close(face(2.0).ear_flap, -6.0);
        assert!(face(5.72).blink && !face(5.0).blink);
        assert_eq!(face(1.0).glance, (2.5, 0.0));
        assert_eq!(face(0.0005), MascotShot { glance: face(0.0005).glance, ..MascotShot::REST });
        assert_eq!(face(8.5), MascotShot::REST);
    }

    crate::ui::play::stories::story_contract_tests!(Story::Zoomies, shot);

    const SIZES: [(f32, f32); 3] = crate::ui::play::stories::CONTRACT_SIZES;

    /// The idle island `w` x `h` with the corgi, the clock on or off.
    fn stage(style: Style, w: f32, h: f32, beat: Beat, clock: bool) -> Stage {
        let look = CatLook { mascot: Mascot::Corgi, ..CatLook::default() };
        Stage::idle(style, shape(style, w, h), beat, look, clock)
    }

    fn playing(t: f32) -> Beat {
        Beat { spread: 1.0, alpha: 1.0, t, cut_at: None }
    }

    /// At `t`, playing, with the clock.
    fn at(style: Style, w: f32, h: f32, t: f32) -> Shot {
        shot(&stage(style, w, h, playing(t), true))
    }

    /// The slot head's resting pivot on `st`.
    fn rest_pivot(st: &Stage) -> (f32, f32) {
        let r = st.room().robot.unwrap();
        let k = r.w / GRID;
        (r.x + 32.0 * k, r.y + 40.0 * k)
    }

    /// Each figure head of `shot`: its window pivot and its part's alpha.
    fn heads(shot: &Shot) -> Vec<((f32, f32), f32)> {
        figure_heads(shot)
    }

    /// Every fill colour, groups and clips opened.
    fn fills(d: &Draw, out: &mut Vec<u32>) {
        match d {
            Draw::Fill { rgb, .. } | Draw::Ellipse { rgb, .. } => out.push(*rgb),
            Draw::Group { items, .. } | Draw::Clipped { items, .. } => items.iter().for_each(|i| fills(i, out)),
            _ => {}
        }
    }

    #[test]
    fn the_corgi_hands_over_in_its_slot_and_back() {
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                for clock in [true, false] {
                    for t in [0.5, 0.55, 7.85, 7.9] {
                        let st = stage(style, w, h, playing(t), clock);
                        let shot = shot(&st);
                        let case = format!("{style:?} {w}x{h} clock={clock} t={t}");
                        let Slot::Story(m) = shot.slot else { panic!("{case}: {:?}", shot.slot) };
                        assert_eq!(m.alpha, 1.0, "{case}");
                        let hs = heads(&shot);
                        assert_eq!(hs.len(), 1, "{case}");
                        let slot = (rest_pivot(&st).0 + m.dx, rest_pivot(&st).1 + m.dy);
                        assert!((hs[0].0.0 - slot.0).abs() < 1e-3 && (hs[0].0.1 - slot.1).abs() < 1e-3, "{case}");
                        assert!(hs[0].1 > 0.0 && hs[0].1 < 1.0 && (shot.halo - (1.0 - hs[0].1)).abs() < 1e-6, "{case}");
                    }
                    for t in [0.7, 2.0, 5.5, 7.6] {
                        assert_eq!(shot(&stage(style, w, h, playing(t), clock)).slot, Slot::Empty, "{style:?} {w}x{h} t={t}");
                    }
                    let end = shot(&stage(style, w, h, playing(8.5), clock));
                    assert!(matches!(end.slot, Slot::Story(m) if m == MascotShot::REST) && end.parts.is_empty(), "{style:?} {w}x{h}");
                }
            }
        }
    }

    #[test]
    fn it_never_runs_into_the_clock_or_off_the_island() {
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let st = stage(style, w, h, playing(1.0), true);
                let clock = st.room().clock.unwrap();
                let s = st.shape;
                let mut t = 0.0;
                while t < Story::Zoomies.secs() {
                    for p in at(style, w, h, t).parts {
                        let b = p.draw.bounds();
                        assert!(b.x + b.w < clock.x - 2.0 && b.x >= s.x, "{style:?} {w}x{h} t={t}: {b:?}");
                    }
                    t += 0.02;
                }
            }
        }
    }

    #[test]
    fn without_the_clock_it_runs_to_the_islands_end() {
        let st = stage(Style::Notch, 190.0, 34.0, playing(1.8), false);
        let s = st.shape;
        let right = shot(&st).parts.iter().map(|p| { let b = p.draw.bounds(); b.x + b.w }).fold(0.0, f32::max);
        assert!(right > s.x + s.w - 40.0 && right < s.x + s.w - 4.0, "{right}");
    }

    #[test]
    fn the_island_swings_only_while_the_figure_has_the_slot() {
        for style in [Style::Notch, Style::Pill] {
            let mut most = 0.0f32;
            let mut t = 0.0;
            while t < Story::Zoomies.secs() {
                let shot = at(style, 190.0, 34.0, t);
                if shot.deform.swing_deg != 0.0 {
                    assert_eq!(shot.slot, Slot::Empty, "{style:?} t={t}")
                }
                most = most.max(shot.deform.swing_deg.abs());
                t += 0.01;
            }
            assert!(most > 2.0 && most <= 2.16 + 1e-4, "{style:?}: {most}");
        }
    }

    #[test]
    fn the_feet_stand_on_the_lip_and_the_sploot_dents_it() {
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let s = shape(style, w, h);
                // Grown and standing at the start stop.
                let stand = at(style, w, h, 0.92);
                let b = stand.parts[0].draw.bounds();
                assert!((b.y + b.h - (s.y + s.h)).abs() < 0.5, "{style:?} {w}x{h}: {b:?}");
                assert!(stand.deform.dents.is_empty());
                let flat = at(style, w, h, 5.5);
                assert_eq!(flat.deform.dents.len(), 1, "{style:?} {w}x{h}");
                assert!(flat.deform.dents[0].depth > 0.0);
            }
        }
    }

    #[test]
    fn a_wind_down_brings_the_corgi_home_through_its_slot() {
        for style in [Style::Notch, Style::Pill] {
            for cut in [0.3, 0.5, 1.2, 2.0, 5.5, 7.0, 7.85] {
                let frames = wind_down_frames(Story::Zoomies, cut, 0.0, |beat| shot(&stage(style, 190.0, 34.0, beat, true)));
                let mut last: Option<f32> = None;
                for (ms, beat, shot) in &frames {
                    let case = format!("{style:?} cut {cut} +{ms:.1} ms (alpha {})", beat.alpha);
                    let slot = match shot.slot {
                        Slot::Story(m) => m.alpha,
                        Slot::Empty => 0.0,
                        Slot::App => 1.0,
                    };
                    if let Some(l) = last {
                        assert!((slot - l).abs() <= FRAME_FADE + 1e-4, "{case}: {l} to {slot}")
                    }
                    last = Some(slot);
                    // One corgi at a time is the contract macro's test; here the slot head
                    // only comes back by a frame's fade and the island settles.
                    if beat.alpha < 0.25 {
                        assert!(is_rest(style, &shot.deform), "{case}: {:?}", shot.deform)
                    }
                }
                let (_, beat, end) = frames.last().unwrap();
                assert_eq!(beat.alpha, 0.0);
                assert_eq!(*end, Shot::rest(style, shape(style, 190.0, 34.0)), "{style:?} cut {cut}");
            }
        }
    }

    #[test]
    fn the_body_wears_the_corgi_coat() {
        for coat in CorgiColor::ALL.iter().copied() {
            let look = CatLook { mascot: Mascot::Corgi, corgi: coat, ..CatLook::default() };
            let st = Stage { look, ..stage(Style::Pill, 190.0, 34.0, playing(3.0), true) };
            let mut rgb = Vec::new();
            shot(&st).parts.iter().for_each(|p| fills(&p.draw, &mut rgb));
            let ink = corgi_ink(coat);
            assert!(rgb.contains(&ink.head) && rgb.contains(&ink.white), "{coat:?}: {rgb:x?}");
            assert_eq!(ink.patch.is_some_and(|p| rgb.contains(&p)), ink.patch.is_some(), "{coat:?}");
        }
    }
}
