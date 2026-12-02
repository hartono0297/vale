//! The corgi's "Ambil angka" (fetch the digit): the clock's last digit
//! wiggles, then is flung to the left like a ball and lies there; the corgi
//! scoots out of its slot, play-bows, pounces, carries the digit in its
//! mouth to the clock and tosses it back crooked, barks it straight, wags
//! its rump and walks home. Needs the clock. Spec beats from the sheet
//! `docs/design/maskot-corgi.html`, story `ambil`, compressed from 10.0 s
//! to 8.6 s: the carry walk 1.4 to 1.0 s, the think and the happy wiggle a
//! little shorter, the walk home 1.2 to 0.75 s.

use std::f32::consts::PI;

use super::corgi_cast::{Cast, Lane, cast, lane, seg, walk};
use super::{DIGIT_X, Draw, Ease, Layer, MascotShot, Part, Shot, Stage, blinks, bump, kept, kf, lerp, toward_rest};
use crate::ui::mascot::corgi_ink;
use crate::ui::play::art::corgi::{BodyPose, FLOOR_Y, Figure, HEAD_DX};
use crate::ui::play::shape::rigid;
use crate::ui::play::trigger::Story;
use crate::ui::render::DigitFx;
use crate::ui::robot::Expr;

use Ease::{Io, Lin};

/// The digit the corgi fetches: the minute's last.
const STOLEN: usize = 4;
/// The figure's head shows over the slot head from `SHOW_IN` and is back to
/// the slot head by `SHOW_OUT`.
const SHOW_IN: (f32, f32) = (1.65, 1.8);
const SHOW_OUT: (f32, f32) = (7.85, 8.0);
/// Dip the gait covers per stride.
const STRIDE: f32 = 9.0;

/// The head leaves its slot for the first stop and goes home again.
fn scoot(t: f32) -> f32 {
    kf(t, &[(0.0, 0.0, Lin), (0.45, 1.0, Io), (8.0, 1.0, Lin), (8.45, 0.0, Io)])
}

/// The figure's head shows over the slot head (1) or not (0).
fn show(t: f32) -> f32 {
    kf(t, &[(SHOW_IN.0, 0.0, Lin), (SHOW_IN.1, 1.0, Lin), (SHOW_OUT.0, 1.0, Lin), (SHOW_OUT.1, 0.0, Lin)])
}

/// The body grows from the chin once the figure has the slot, and shrinks
/// away again before it hands back.
fn grow(t: f32) -> f32 {
    seg(t, 1.8, 2.1).min(1.0 - seg(t, 7.55, 7.85))
}

/// Where the digit lies, window dip: 0.675 of the lane, kept 30 to 54 dip
/// from its left end.
fn land_x(l: &Lane) -> f32 {
    l.left + (0.675 * (l.right - l.left)).clamp(30.0, 54.0)
}

/// The walk's stops (time, origin x, facing): out to the left end, the
/// pounce's stop (the mouth ends on the lying digit), the carry to the
/// clock, a turn there and the walk home.
fn stops(l: &Lane, land: f32) -> [(f32, f32, f32); 8] {
    let (left, pounce, right) = (l.left, land - 54.0 * l.unit, l.right);
    [
        (1.8, left, 1.0),
        (2.8, left, 1.0),
        (3.2, pounce, 1.0),
        (3.4, pounce, 1.0),
        (4.4, right, 1.0),
        (6.5, right, 1.0),
        (6.74, right, -1.0),
        (7.5, left, -1.0),
    ]
}

/// The play-bow: front down, rump up.
fn bow(t: f32) -> f32 {
    seg(t, 2.2, 2.4).min(1.0 - seg(t, 2.7, 2.85))
}

/// The rump wiggle's envelope (twice: after the bow and after the bark);
/// the tail wags while it is on.
fn wiggle_env(t: f32) -> f32 {
    if (2.3..=2.8).contains(&t) {
        seg(t, 2.3, 2.4).min(1.0 - seg(t, 2.7, 2.8))
    } else if (5.75..=6.6).contains(&t) {
        seg(t, 5.75, 5.85).min(1.0 - seg(t, 6.5, 6.6))
    } else {
        0.0
    }
}

fn wiggle(t: f32) -> f32 {
    (t / 0.055).sin() * wiggle_env(t)
}

/// The whole figure's dip in the pounce.
fn hop(t: f32) -> f32 {
    -6.0 * bump(t, 2.8, 0.4)
}

/// The ears flap with the bark.
fn flap(t: f32) -> f32 {
    if (5.75..=6.35).contains(&t) { 22.0 * ((t - 5.75) / 0.6 * 3.0 * PI).sin().abs() } else { 0.0 }
}

/// The head's tilt (degrees) while it thinks.
fn tilt(t: f32) -> f32 {
    9.0 * seg(t, 4.9, 5.05).min(1.0 - seg(t, 5.3, 5.45))
}

/// The head's face: expression, the eyes on the digit (`look_x`, its side
/// of the head in 30 dip) and then ahead, the blink, the tilt and the ears.
fn face(t: f32, look_x: f32) -> MascotShot {
    let expr = if (1.0..2.1).contains(&t) || (5.4..5.75).contains(&t) {
        Expr::Alert
    } else if (2.25..2.8).contains(&t) || (5.75..6.6).contains(&t) {
        Expr::Happy
    } else if (4.9..5.4).contains(&t) {
        Expr::Think
    } else {
        Expr::Idle
    };
    let w1 = seg(t, 0.95, 1.05).min(1.0 - seg(t, 2.1, 2.3));
    let w2 = seg(t, 2.1, 2.3).min(1.0 - seg(t, 8.0, 8.4));
    MascotShot {
        expr,
        glance: (w1 * 4.0 * look_x.clamp(-1.0, 1.0) + w2 * 2.5, w1),
        blink: blinks(t, &[3.95]) > 0.25,
        rot_deg: tilt(t),
        ear_flap: flap(t),
        ..MascotShot::REST
    }
}

/// The fetched digit: still on the clock, or loose in the island.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Loose {
    Clock(DigitFx),
    Away { at: (f32, f32), rot: f32 },
}

/// Where the digit is at `t`. `home` is its place on the clock, `land`
/// where it lies, `mouth` where the corgi's mouth is and `turn` the island's
/// turn (degrees) while it is carried.
fn digit(t: f32, home: (f32, f32), land: (f32, f32), mouth: (f32, f32), turn: f32) -> Loose {
    let between = |a: (f32, f32), b: (f32, f32), p: f32| (lerp(a.0, b.0, p), lerp(a.1, b.1, p));
    if !(0.5..5.75).contains(&t) {
        Loose::Clock(DigitFx::IDENTITY)
    } else if t < 0.9 {
        Loose::Clock(DigitFx { rot_deg: 12.0 * ((t - 0.5) / 0.4 * 3.0 * PI).sin(), ..DigitFx::IDENTITY })
    } else if t < 1.7 {
        let p = (t - 0.9) / 0.8;
        Loose::Away {
            at: (lerp(home.0, land.0, seg(p, 0.0, 1.0)), lerp(home.1, land.1, p) - 14.0 * (PI * p).sin()),
            rot: 90.0 * (1.2 * p).min(1.0),
        }
    } else if t < 2.1 {
        Loose::Away { at: (land.0, land.1 - 3.0 * (PI * (t - 1.7) / 0.4).sin()), rot: 90.0 }
    } else if t < 3.2 {
        Loose::Away { at: land, rot: 90.0 }
    } else if t < 4.4 {
        Loose::Away { at: between(land, mouth, seg(t, 3.2, 3.35)), rot: 90.0 + turn }
    } else if t < 4.9 {
        let p = (t - 4.4) / 0.5;
        let a = between(mouth, home, p);
        Loose::Away { at: (a.0, a.1 - 10.0 * (PI * p).sin()), rot: lerp(90.0, 18.0, p) }
    } else if t < 5.45 {
        Loose::Clock(DigitFx { rot_deg: 18.0, ..DigitFx::IDENTITY })
    } else {
        let p = (t - 5.45) / 0.3;
        Loose::Clock(DigitFx { dy: -4.0 * (PI * p).sin(), rot_deg: 18.0 * (1.0 - seg(p, 0.0, 1.0)), ..DigitFx::IDENTITY })
    }
}

/// The story's shot on `stage`: the island never moves. Exactly at rest at
/// 0 s, at the end, with `alpha` 0 and without the slot or the clock.
pub fn shot(stage: &Stage) -> Shot {
    let Stage { style, shape: s, beat, look, .. } = *stage;
    let mut out = Shot::rest(style, s);
    let t = beat.cut_at.map_or(beat.t, |c| beat.t.min(c));
    let a = beat.alpha.clamp(0.0, 1.0);
    if t <= 0.0 || t >= Story::AmbilAngka.secs() || a == 0.0 {
        return out;
    }
    let room = stage.room();
    let (Some(lane), Some(clock)) = (lane(style, s, room), room.clock) else {
        return out;
    };
    let u = lane.unit;
    let land_x = land_x(&lane);
    let land = (land_x, s.y + s.h - (FLOOR_Y - 54.0) * u);
    let home = (clock.x + clock.w / 2.0 + DIGIT_X[STOLEN], s.y + s.h / 2.0);

    let w = walk(t, &stops(&lane, land_x), STRIDE);
    let x = lerp(lane.rest.0 - (32.0 + HEAD_DX * w.face) * u, w.x, scoot(t));
    let m = rigid(style, s, &out.deform);
    let digit_x = match digit(t, home, land, (0.0, 0.0), 0.0) {
        Loose::Clock(_) => home.0,
        Loose::Away { at, .. } => at.0,
    };
    let head_x = x + (32.0 + HEAD_DX) * u;
    let look_x = (digit_x - head_x) / 30.0;
    let wig = wiggle(t);
    let fig = Figure {
        face: w.face,
        grow: grow(t),
        pose: BodyPose { phase: w.phase, gait: w.gait, speed: 0.4, bow: bow(t), wiggle: wig, wag: wig != 0.0, t, ..BodyPose::STAND },
        head_dy: 0.0,
        head: face(t, look_x),
    };
    let cue = cast(&mut out, &lane, &m, a, &Cast { show: show(t), x, lift: hop(t), fig }, corgi_ink(look.corgi));

    let dk = kept(a, 0.0, 0.6);
    match digit(t, home, land, cue.mouth, cue.turn) {
        Loose::Clock(fx) => out.digits[STOLEN] = toward_rest(fx, dk),
        Loose::Away { at, rot } => {
            out.digits[STOLEN] = DigitFx { scale: 1.0 - dk, alpha: 1.0 - dk, ..DigitFx::IDENTITY };
            out.parts.push(Part { layer: Layer::Inside, draw: Draw::Digit { index: STOLEN, at, rot_deg: rot, home }, alpha: dk });
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Style;
    use crate::theme::{CorgiColor, Mascot};
    use crate::ui::cat_style::CatLook;
    use crate::ui::geometry::{IdleLayout, ROBOT_COMPACT, ShapeRect};
    use crate::ui::play::shape::is_rest;
    use crate::ui::play::state::Beat;
    use crate::ui::play::stories::{FRAME_FADE, Slot, figure_heads, wind_down_frames};
    use crate::ui::play::testing::shape;
    use crate::ui::robot::GRID;

    crate::ui::play::stories::story_contract_tests!(Story::AmbilAngka, shot);

    const SIZES: [(f32, f32); 3] = crate::ui::play::stories::CONTRACT_SIZES;
    const HOME: (f32, f32) = (388.2, 17.0);
    const LAND: (f32, f32) = (280.475, 25.875);
    const MOUTH: (f32, f32) = (330.0, 25.875);

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-3, "{a} != {b}")
    }

    fn away(l: Loose) -> ((f32, f32), f32) {
        match l {
            Loose::Away { at, rot } => (at, rot),
            other => panic!("{other:?}"),
        }
    }

    fn clock(l: Loose) -> DigitFx {
        match l {
            Loose::Clock(fx) => fx,
            other => panic!("{other:?}"),
        }
    }

    fn room(style: Style, w: f32, h: f32) -> (ShapeRect, IdleLayout) {
        let s = shape(style, w, h);
        (s, crate::ui::play::state::spread_offsets(crate::ui::geometry::idle_layout_lead(s, true, true, 0.0), s, 1.0))
    }

    fn lane_of(style: Style, w: f32, h: f32) -> Lane {
        let (s, r) = room(style, w, h);
        lane(style, s, r).unwrap()
    }

    fn lane_190() -> Lane {
        lane_of(Style::Notch, 190.0, 34.0)
    }

    fn stage(style: Style, w: f32, h: f32, beat: Beat, clock: bool) -> Stage {
        let look = CatLook { mascot: Mascot::Corgi, ..CatLook::default() };
        Stage::idle(style, shape(style, w, h), beat, look, clock)
    }

    fn playing(t: f32) -> Beat {
        Beat { spread: 1.0, alpha: 1.0, t, cut_at: None }
    }

    fn at(style: Style, w: f32, h: f32, t: f32) -> Shot {
        shot(&stage(style, w, h, playing(t), true))
    }

    fn rest_pivot(st: &Stage) -> (f32, f32) {
        let r = st.room().robot.unwrap();
        let k = r.w / GRID;
        (r.x + 32.0 * k, r.y + 40.0 * k)
    }

    fn heads(shot: &Shot) -> Vec<((f32, f32), f32)> {
        figure_heads(shot)
    }

    fn fills(d: &Draw, out: &mut Vec<u32>) {
        match d {
            Draw::Fill { rgb, .. } | Draw::Ellipse { rgb, .. } => out.push(*rgb),
            Draw::Group { items, .. } | Draw::Clipped { items, .. } => items.iter().for_each(|i| fills(i, out)),
            _ => {}
        }
    }

    #[test]
    fn the_digit_wiggles_flies_left_and_lands_lying_down() {
        let d = |t| digit(t, HOME, LAND, MOUTH, 0.0);
        assert_eq!(clock(d(0.3)), DigitFx::IDENTITY);
        close(clock(d(0.7)).rot_deg, -12.0);
        let (at, rot) = away(d(1.3));
        close(at.0, (HOME.0 + LAND.0) / 2.0);
        close(rot, 54.0);
        let (at, rot) = away(d(1.9));
        close(at.1, LAND.1 - 3.0);
        close(rot, 90.0);
        assert_eq!(away(d(2.5)), (LAND, 90.0));
    }

    #[test]
    fn it_is_picked_up_carried_and_tossed_back_crooked() {
        let d = |t| digit(t, HOME, LAND, MOUTH, 1.5);
        assert_eq!(away(d(3.2)).0, LAND);
        assert_eq!(away(d(3.4)), (MOUTH, 91.5));
        let (at, rot) = away(d(4.65));
        close(at.0, (MOUTH.0 + HOME.0) / 2.0);
        close(at.1, (MOUTH.1 + HOME.1) / 2.0 - 10.0);
        close(rot, 54.0);
        assert_eq!(clock(d(5.0)), DigitFx { rot_deg: 18.0, ..DigitFx::IDENTITY });
        let fx = clock(d(5.6));
        close(fx.dy, -4.0);
        close(fx.rot_deg, 9.0);
        assert_eq!(clock(d(5.8)), DigitFx::IDENTITY);
    }

    #[test]
    fn the_digit_lands_where_the_pounce_ends() {
        let l = lane_190();
        close(land_x(&l), 280.475);
        let s = stops(&l, land_x(&l));
        close(s[2].1 + 54.0 * l.unit, land_x(&l));
        // At the smallest island it still lands clear of the head.
        let small = lane_of(Style::Notch, 160.0, 28.0);
        close(land_x(&small) - small.left, 30.0);
    }

    #[test]
    fn the_beats_are_the_sheets() {
        assert_eq!((bow(2.5), bow(3.0)), (1.0, 0.0));
        close(hop(3.0), -6.0);
        close(flap(5.85), 22.0);
        close(tilt(5.2), 9.0);
        assert_eq!(wiggle(2.0), 0.0);
        let e = |t| face(t, 0.5).expr;
        assert_eq!(
            [e(1.5), e(2.6), e(3.8), e(5.1), e(5.6), e(6.0), e(7.0)],
            [Expr::Alert, Expr::Happy, Expr::Idle, Expr::Think, Expr::Alert, Expr::Happy, Expr::Idle]
        );
        close(face(1.5, 0.5).glance.0, 2.0);
        close(face(1.5, 0.5).glance.1, 1.0);
        close(face(3.0, 0.5).glance.0, 2.5);
        assert!(face(3.95, 0.0).blink);
        assert_eq!(face(8.5, 0.0), MascotShot::REST);
    }

    #[test]
    fn the_digit_is_carried_in_the_mouth_and_its_place_is_empty() {
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let shot = at(style, w, h, 3.8);
                let digits: Vec<_> = shot.parts.iter().filter(|p| matches!(p.draw, Draw::Digit { .. })).collect();
                assert_eq!(digits.len(), 1, "{style:?} {w}x{h}");
                let Draw::Digit { index, at: d, rot_deg, .. } = digits[0].draw else { unreachable!() };
                assert_eq!((index, digits[0].layer), (STOLEN, Layer::Inside));
                assert!((rot_deg - 90.0).abs() < 1e-3);
                // Right of the nose: 18 units right of the head's pivot and 14 below it.
                let (hp, _) = heads(&shot)[0];
                let u = ROBOT_COMPACT / GRID;
                assert!((d.0 - (hp.0 + 18.0 * u)).abs() < 1e-3 && (d.1 - (hp.1 + 14.0 * u)).abs() < 1e-3, "{style:?} {w}x{h}: {d:?} {hp:?}");
                assert_eq!(shot.digits[STOLEN].alpha, 0.0);
            }
        }
    }

    #[test]
    fn it_flies_and_lands_on_the_floor_inside_the_island() {
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let s = shape(style, w, h);
                let lying = at(style, w, h, 2.5);
                let Some(Draw::Digit { at: d, .. }) = lying.parts.iter().map(|p| &p.draw).find(|d| matches!(d, Draw::Digit { .. })) else {
                    panic!()
                };
                assert!((d.1 - (s.y + s.h - 20.0 * ROBOT_COMPACT / GRID)).abs() < 1e-3, "{style:?} {w}x{h}: {d:?}");
                assert!(d.0 > s.x + 20.0 && d.0 < s.x + s.w - 40.0, "{style:?} {w}x{h}: {d:?}");
            }
        }
    }

    #[test]
    fn it_comes_back_crooked_and_the_bark_straightens_it() {
        for style in [Style::Notch, Style::Pill] {
            let crooked = at(style, 190.0, 34.0, 5.2);
            assert!(crooked.parts.iter().all(|p| !matches!(p.draw, Draw::Digit { .. })));
            assert_eq!(crooked.digits[STOLEN], DigitFx { rot_deg: 18.0, ..DigitFx::IDENTITY });
            assert_eq!(at(style, 190.0, 34.0, 5.8).digits, [DigitFx::IDENTITY; 5]);
        }
    }

    #[test]
    fn a_cut_while_carried_fades_it_and_the_clock_regrows_its_own() {
        for style in [Style::Notch, Style::Pill] {
            let frames = wind_down_frames(Story::AmbilAngka, 3.8, 0.0, |beat| shot(&stage(style, 190.0, 34.0, beat, true)));
            let mut last_loose = 1.0;
            for (ms, _, shot) in &frames {
                let loose = shot.parts.iter().filter(|p| matches!(p.draw, Draw::Digit { .. })).map(|p| p.alpha).fold(0.0, f32::max);
                assert!(last_loose - loose <= FRAME_FADE + 1e-4, "+{ms}: {last_loose} to {loose}");
                assert!((shot.digits[STOLEN].alpha - (1.0 - loose)).abs() < 1e-4, "+{ms}");
                last_loose = loose;
            }
            assert_eq!(frames.last().unwrap().2, Shot::rest(style, shape(style, 190.0, 34.0)));
        }
    }

    #[test]
    fn the_corgi_hands_over_in_its_slot_and_back() {
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                for t in [1.7, 1.75, 7.9, 7.95] {
                    let st = stage(style, w, h, playing(t), true);
                    let shot = shot(&st);
                    let case = format!("{style:?} {w}x{h} t={t}");
                    let Slot::Story(m) = shot.slot else { panic!("{case}: {:?}", shot.slot) };
                    assert_eq!(m.alpha, 1.0, "{case}");
                    let hs = heads(&shot);
                    assert_eq!(hs.len(), 1, "{case}");
                    let slot = (rest_pivot(&st).0 + m.dx, rest_pivot(&st).1 + m.dy);
                    assert!((hs[0].0.0 - slot.0).abs() < 1e-3 && (hs[0].0.1 - slot.1).abs() < 1e-3, "{case}");
                    assert!(hs[0].1 > 0.0 && hs[0].1 < 1.0 && (shot.halo - (1.0 - hs[0].1)).abs() < 1e-6, "{case}");
                }
                for t in [2.0, 4.0, 6.0, 7.6] {
                    assert_eq!(at(style, w, h, t).slot, Slot::Empty, "{style:?} {w}x{h} t={t}");
                }
                let end = at(style, w, h, 8.5);
                assert!(matches!(end.slot, Slot::Story(m) if m == MascotShot::REST) && end.parts.is_empty(), "{style:?} {w}x{h}");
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
                while t < Story::AmbilAngka.secs() {
                    for p in at(style, w, h, t).parts.iter().filter(|p| p.layer == Layer::Dark) {
                        let b = p.draw.bounds();
                        assert!(b.x + b.w < clock.x - 2.0 && b.x >= s.x, "{style:?} {w}x{h} t={t}: {b:?}");
                    }
                    t += 0.02;
                }
            }
        }
    }

    #[test]
    fn a_wind_down_brings_the_corgi_home_through_its_slot() {
        for style in [Style::Notch, Style::Pill] {
            for cut in [0.7, 1.3, 1.75, 2.5, 3.8, 5.2, 6.0, 7.9] {
                let frames = wind_down_frames(Story::AmbilAngka, cut, 0.0, |beat| shot(&stage(style, 190.0, 34.0, beat, true)));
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
            let st = Stage { look, ..stage(Style::Pill, 190.0, 34.0, playing(2.5), true) };
            let mut rgb = Vec::new();
            shot(&st).parts.iter().for_each(|p| fills(&p.draw, &mut rgb));
            let ink = corgi_ink(coat);
            assert!(rgb.contains(&ink.head) && rgb.contains(&ink.white), "{coat:?}: {rgb:x?}");
            assert_eq!(ink.patch.is_some_and(|p| rgb.contains(&p)), ink.patch.is_some(), "{coat:?}");
        }
    }

    #[test]
    fn the_island_never_moves() {
        for style in [Style::Notch, Style::Pill] {
            let mut t = 0.0;
            while t < Story::AmbilAngka.secs() {
                let s = at(style, 190.0, 34.0, t);
                assert_eq!(s.deform.swing_deg, 0.0, "{style:?} t={t}");
                assert!(s.deform.dents.is_empty(), "{style:?} t={t}");
                t += 0.02;
            }
        }
    }
}