//! The corgi's "Pantat di lubang" (rump in the hole): the head scoots to a
//! spot over the lip and dives through the island's floor; under the island
//! only its round rump, the tail stub and two paddling hind legs show,
//! wiggling, then kicking and denting the lip; pop, the head is back with
//! its tongue out and shakes its ears. Timeline from
//! `docs/design/maskot-corgi.html`, story `lubang` (7.6 s), plus the slot
//! head's scoot to the hole and back. Plays with the clock on or off.

use std::f32::consts::PI;

use super::corgi_cast::seg;
use super::{Draw, Ease, Layer, MascotShot, Part, Shot, Slot, Stage, blinks, bump, island_box, kept, kf};
use crate::ui::geometry::{WINDOW_H, WINDOW_W, corner_radius};
use crate::ui::mascot::corgi_ink;
use crate::ui::play::art::corgi::{RumpPose, rump};
use crate::ui::play::shape::{Deform, lip_dent};
use crate::ui::play::trigger::Story;
use crate::ui::robot::{Expr, GRID, Seg};

use Ease::{Io, Lin};

/// The hole's centre sits this far right of the lip's flat start: the
/// sheet's room head + 22 + 13, the rump over the flat lip.
const HOLE: f32 = 29.0;

/// How far the slot head has scooted to the hole: 0 in its slot, 1 over it.
fn scoot(t: f32) -> f32 {
    kf(t, &[(0.0, 0.0, Lin), (0.45, 1.0, Io), (6.9, 1.0, Lin), (7.35, 0.0, Io)])
}

/// How far the head has sunk through the floor; at 1 its ear tips are under
/// the lip at every island height.
fn sink(t: f32) -> f32 {
    seg(t, 0.5, 1.0).min(1.0 - seg(t, 5.6, 6.2))
}

/// How far the rump has come out below the lip.
fn out_k(t: f32) -> f32 {
    seg(t, 1.2, 1.55).min(1.0 - seg(t, 5.0, 5.2))
}

/// The tail's wiggle: the sheet's on/off wiggle, eased in and out.
fn wig(t: f32) -> f32 {
    (t / 0.11).sin() * seg(t, 1.8, 2.0).min(1.0 - seg(t, 4.3, 4.5))
}

/// The hind legs' kick, once.
fn kick(t: f32) -> f32 {
    bump(t, 4.5, 0.5)
}

/// The ears' shake as the head pops back, degrees.
fn flap(t: f32) -> f32 {
    if (6.2..=6.8).contains(&t) { 22.0 * ((t - 6.2) / 0.6 * 3.0 * PI).sin().abs() } else { 0.0 }
}

/// The head's face: alert at the floor, eyes down before it dives, happy
/// with its tongue out coming back.
fn face(t: f32) -> MascotShot {
    let expr = if (0.3..1.0).contains(&t) {
        Expr::Alert
    } else if (5.6..6.9).contains(&t) {
        Expr::Happy
    } else {
        Expr::Idle
    };
    MascotShot {
        expr,
        glance: (0.0, 1.5 * seg(t, 0.3, 0.5).min(1.0 - seg(t, 0.9, 1.1))),
        ear_flap: flap(t),
        blink: blinks(t, &[7.1]) > 0.25,
        ..MascotShot::REST
    }
}

/// The hanging rump's pose.
fn rump_pose(t: f32) -> RumpPose {
    RumpPose { wig: wig(t), paddle: t / 0.09, kick: kick(t) }
}

/// The window from `y` down: the rump is cut to it, so with the Back layer
/// cutting the island away nothing of it shows above a floating Pill.
fn below(y: f32) -> Vec<Seg> {
    vec![Seg::Move(0.0, y), Seg::Line(WINDOW_W, y), Seg::Line(WINDOW_W, WINDOW_H), Seg::Line(0.0, WINDOW_H), Seg::Close]
}

/// One moment of the story on `stage`, in the coat of its look. `beat.alpha`
/// eases it home by the wind-down's time (`kept`): the head's moves over
/// 0.7, the face from 0.4, the rump and the dent over 0.6 and 0.58. Cut
/// short it holds where the cut found it. Exactly at rest at 0 s, at the
/// end and with `alpha` 0.
pub fn shot(stage: &Stage) -> Shot {
    let Stage { style, shape: s, beat, look, .. } = *stage;
    let (t, a) = (beat.cut_at.map_or(beat.t, |c| beat.t.min(c)), beat.alpha.clamp(0.0, 1.0));
    let mut out = Shot::rest(style, s);
    if t <= 0.0 || t >= Story::PantatLubang.secs() || a == 0.0 {
        return out;
    }
    let Some(slot) = stage.room().robot else {
        return out;
    };
    let u = slot.w / GRID;
    let rest = (slot.x + 32.0 * u, slot.y + 40.0 * u);
    let ax = s.x + corner_radius(style, s) + HOLE;
    let (move_k, ease) = (kept(a, 0.0, 0.7), kept(a, 0.4, 1.0));
    let f = face(t);
    out.slot = Slot::Story(MascotShot {
        dx: (ax - rest.0) * scoot(t) * move_k,
        dy: (s.h + 1.0) * sink(t) * move_k,
        glance: (f.glance.0 * ease, f.glance.1 * ease),
        ear_flap: f.ear_flap * ease,
        expr: if ease > 0.5 { f.expr } else { Expr::Idle },
        blink: f.blink && a >= 1.0,
        ..MascotShot::REST
    });

    let ok = out_k(t);
    if ok > 0.0 {
        let sc = 1.5 * u;
        let oy = s.y + s.h - 3.0 - 44.0 * sc * (1.0 - ok);
        out.parts.push(Part {
            layer: Layer::Back,
            draw: Draw::Clipped {
                clip: below(s.y),
                items: vec![Draw::Group {
                    at: (ax, oy),
                    rot_deg: 8.0 * wig(t),
                    scale: (sc, sc),
                    pivot: (0.0, 0.0),
                    items: rump(&rump_pose(t), corgi_ink(look.corgi)),
                }],
            },
            alpha: kept(a, 0.0, 0.6),
        });
        let depth = 2.2 * kick(t) + 0.9 * ok * wig(t).abs();
        if depth > 0.0 {
            out.deform = Deform { dents: vec![lip_dent(style, s, ax, 7.5, depth * kept(a, 0.0, 0.58))], ..Deform::default() };
        }
    }
    out.island = island_box(style, s, &out.deform);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Style;
    use crate::theme::{CorgiColor, Mascot};
    use crate::ui::cat_style::CatLook;
    use crate::ui::play::shape::is_rest;
    use crate::ui::play::state::Beat;
    use crate::ui::play::stories::wind_down_frames;
    use crate::ui::play::testing::shape;

    crate::ui::play::stories::story_contract_tests!(Story::PantatLubang, shot);

    const SIZES: [(f32, f32); 3] = crate::ui::play::stories::CONTRACT_SIZES;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-4, "{a} vs {b}");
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

    fn fills(d: &Draw, out: &mut Vec<u32>) {
        match d {
            Draw::Fill { rgb, .. } | Draw::Ellipse { rgb, .. } => out.push(*rgb),
            Draw::Group { items, .. } | Draw::Clipped { items, .. } => items.iter().for_each(|i| fills(i, out)),
            _ => {}
        }
    }

    #[test]
    fn the_head_dives_the_rump_hangs_and_pops_back() {
        close(sink(0.75), 0.5);
        assert_eq!((sink(3.0), sink(6.5)), (1.0, 0.0));
        close(out_k(1.375), 0.5);
        assert_eq!((out_k(1.0), out_k(3.0), out_k(5.3)), (0.0, 1.0, 0.0));
        close(out_k(5.1), 0.5);
        assert_eq!((wig(1.5), wig(4.6)), (0.0, 0.0));
        close(wig(3.0), (3.0f32 / 0.11).sin());
        close(kick(4.75), 1.0);
        close(rump_pose(2.7).paddle, 30.0);
    }

    #[test]
    fn the_faces_are_the_sheets() {
        assert_eq!([face(0.6).expr, face(3.0).expr, face(6.0).expr, face(7.0).expr], [Expr::Alert, Expr::Idle, Expr::Happy, Expr::Idle]);
        close(face(6.3).ear_flap, 22.0);
        close(face(0.7).glance.1, 1.5);
        assert!(face(7.1).blink);
        assert_eq!(face(7.5), MascotShot::REST);
        assert_eq!((scoot(3.0), scoot(7.4)), (1.0, 0.0));
    }

    #[test]
    fn the_head_sinks_through_the_floor_and_comes_back_happy() {
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                for clock in [true, false] {
                    let st = stage(style, w, h, playing(3.0), clock);
                    let Slot::Story(m) = shot(&st).slot else { panic!() };
                    let s = st.shape;
                    assert!((m.dy - (s.h + 1.0)).abs() < 1e-3, "{style:?} {w}x{h}");
                    let r = st.room().robot.unwrap();
                    let centre = r.x + 32.0 * r.w / GRID + m.dx;
                    assert!((centre - (s.x + corner_radius(style, s) + HOLE)).abs() < 1e-3, "{style:?} {w}x{h}");
                    let Slot::Story(back) = shot(&stage(style, w, h, playing(6.5), clock)).slot else { panic!() };
                    assert_eq!((back.dy, back.expr), (0.0, Expr::Happy), "{style:?} {w}x{h}");
                }
            }
        }
    }

    #[test]
    fn the_rump_hangs_under_the_lip_only_while_it_is_out() {
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let s = shape(style, w, h);
                let r = corner_radius(style, s);
                let mut t = 0.0;
                while t < Story::PantatLubang.secs() {
                    let back: Vec<_> = at(style, w, h, t).parts.into_iter().filter(|p| p.layer == Layer::Back).collect();
                    assert_eq!(back.len(), usize::from(out_k(t) > 0.0), "{style:?} {w}x{h} t={t}");
                    for p in back {
                        let b = p.draw.bounds();
                        assert!(b.y >= s.y - 1e-3 && b.y + b.h <= s.y + s.h + 30.0, "{style:?} {w}x{h} t={t}: {b:?}");
                        assert!(b.x >= s.x + r - 2.0 && b.x + b.w <= s.x + s.w - r, "{style:?} {w}x{h} t={t}: {b:?}");
                    }
                    t += 0.02;
                }
            }
        }
    }

    #[test]
    fn the_lip_dents_with_the_wiggle_and_stretches_with_the_kick() {
        for style in [Style::Notch, Style::Pill] {
            let depth = |t: f32| at(style, 190.0, 34.0, t).deform.dents.first().map_or(0.0, |d| d.depth);
            assert_eq!(depth(1.0), 0.0);
            assert!(depth(4.75) > depth(3.0) && depth(3.0) >= 0.0, "{style:?}");
            assert_eq!(depth(5.4), 0.0);
            let mut t = 0.0;
            while t < Story::PantatLubang.secs() {
                let d = at(style, 190.0, 34.0, t).deform;
                assert!(d.swing_deg == 0.0 && d.shift == (0.0, 0.0) && d.tilt_deg == 0.0, "{style:?} t={t}");
                t += 0.02;
            }
        }
    }

    #[test]
    fn a_wind_down_lifts_the_head_home_and_fades_the_rump() {
        for style in [Style::Notch, Style::Pill] {
            for cut in [0.4, 0.8, 1.4, 3.0, 4.75, 6.3] {
                let frames = wind_down_frames(Story::PantatLubang, cut, 0.0, |beat| shot(&stage(style, 190.0, 34.0, beat, true)));
                for (ms, beat, shot) in &frames {
                    let home = beat.alpha == 0.0 && *shot == Shot::rest(style, shape(style, 190.0, 34.0));
                    assert!(home || matches!(shot.slot, Slot::Story(m) if m.alpha == 1.0), "{style:?} cut {cut} +{ms}");
                    if beat.alpha < 0.25 {
                        assert!(is_rest(style, &shot.deform), "{style:?} cut {cut} +{ms}");
                    }
                }
                assert_eq!(frames.last().unwrap().2, Shot::rest(style, shape(style, 190.0, 34.0)), "{style:?} cut {cut}");
            }
        }
    }

    #[test]
    fn the_rump_wears_the_corgi_coat() {
        for coat in CorgiColor::ALL.iter().copied() {
            let look = CatLook { mascot: Mascot::Corgi, corgi: coat, ..CatLook::default() };
            let st = Stage { look, ..stage(Style::Pill, 190.0, 34.0, playing(3.0), false) };
            let mut rgb = Vec::new();
            shot(&st).parts.iter().for_each(|p| fills(&p.draw, &mut rgb));
            let ink = corgi_ink(coat);
            assert!(rgb.contains(&ink.head) && rgb.contains(&ink.white), "{coat:?}");
            assert_eq!(ink.patch.is_some_and(|p| rgb.contains(&p)), ink.patch.is_some(), "{coat:?}");
        }
    }
}
