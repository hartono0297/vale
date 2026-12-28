//! What a story draws of the mascot besides its head, in the 3D looks: each
//! mascot's body shapes and which of its stories have them, and how a story
//! frame's parts become pictures.

pub mod cat;
pub mod corgi;
pub mod falk;
mod octopus;

use windows_numerics::Matrix3x2;

use super::scene::{Item, LimbKind, M4, Piece, Shotlist, m4};
use super::shape::{Blade, Mesh};
use crate::theme::Mascot;
use crate::ui::cat_style::CatLook;
use crate::ui::geometry::{ROBOT_COMPACT, Rect, WINDOW_H, WINDOW_W};
use crate::ui::play::stories::{Draw, HEAD_PIVOT, Layer, Part, PAINT_ORDER, group_matrix, head_matrix, path_box, union};
use crate::ui::play::trigger::Story;
use crate::ui::robot::{GRID, Seg};

/// Whether `story` has its 3D figures.
pub fn ready(story: Story) -> bool {
    [cat::READY, octopus::READY, corgi::READY, falk::READY].iter().any(|of| of.contains(&story))
}

/// What a mascot's body is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FigurePart {
    CatBody,
    /// Only fur: its tube is the shared limb.
    CatTail,
    /// The octopus's head without the foot its sitting arms hide.
    Mantle,
    /// The corgi from the side: its barrel, its hips, its tail stub, and the
    /// upper and the lower half every leg has.
    CorgiTorso,
    CorgiHips,
    CorgiTail,
    CorgiLeg,
    CorgiFoot,
    /// Its rump from behind.
    CorgiSeat,
    FalkBody,
}

impl FigurePart {
    pub fn mascot(self) -> Mascot {
        match self {
            FigurePart::CatBody | FigurePart::CatTail => Mascot::Cat,
            FigurePart::Mantle => Mascot::Octopus,
            FigurePart::CorgiTorso | FigurePart::CorgiHips | FigurePart::CorgiTail | FigurePart::CorgiLeg | FigurePart::CorgiFoot | FigurePart::CorgiSeat => {
                Mascot::Corgi
            }
            FigurePart::FalkBody => Mascot::Falk,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FigureMesh {
    pub part: FigurePart,
    pub mesh: Option<Mesh>,
    /// In an order where any prefix covers evenly.
    pub fur: Vec<Blade>,
}

/// The shapes `m`'s stories add to its head.
pub fn build(m: Mascot) -> Vec<FigureMesh> {
    match m {
        Mascot::Cat => cat::build(),
        Mascot::Octopus => octopus::build(),
        Mascot::Corgi => corgi::build(),
        Mascot::Falk => falk::build(),
    }
}

/// One picture of a story frame, in place of the parts `parts` (their places
/// in the list, in paint order).
#[derive(Clone, Debug, PartialEq)]
pub struct Cut<'a> {
    pub parts: Vec<usize>,
    pub layer: Layer,
    pub alpha: f32,
    /// What it is cut to, window dip.
    pub clip: Option<&'a [Seg]>,
    /// What it covers of the window, dip.
    pub rect: Rect,
    pub items: Vec<Item>,
}

/// The pictures `parts` need: neighbours in a layer with the same strength
/// and clip share one, so they hide each other as solid things do. `face`
/// is the box of the island, all that shows of a part cut to it.
pub fn pictures(parts: &[Part], face: Rect, px_per_dip: f32) -> Vec<Cut<'_>> {
    let mut out: Vec<Cut> = Vec::new();
    for pass in PAINT_ORDER {
        let mut open = false;
        for (i, part) in parts.iter().enumerate().filter(|(_, p)| p.layer.pass() == pass && p.alpha > 0.0) {
            if !solid(&part.draw) {
                open = false;
                continue;
            }
            let (clip, draws) = match &part.draw {
                Draw::Clipped { clip, items } => (Some(&clip[..]), &items[..]),
                draw => (None, std::slice::from_ref(draw)),
            };
            let mut items = Vec::new();
            for draw in draws {
                add(draw, &Matrix3x2::identity(), ROBOT_COMPACT / GRID, &mut items);
            }
            if items.is_empty() {
                continue;
            }
            let rect = part.draw.bounds();
            match out.last_mut() {
                Some(c) if open && c.layer == part.layer && c.alpha == part.alpha && c.clip == clip => {
                    c.parts.push(i);
                    c.rect = union(c.rect, rect);
                    c.items.extend(items);
                }
                _ => out.push(Cut { parts: vec![i], layer: part.layer, alpha: part.alpha, clip, rect, items }),
            }
            open = true;
        }
    }
    for c in &mut out {
        c.rect = grown(c.rect);
        if let Some(clip) = c.clip {
            c.rect = common(c.rect, path_box(clip, 0.0));
        }
        match c.layer {
            Layer::Dark | Layer::Wrap(None) => c.rect = common(c.rect, face),
            Layer::Wrap(Some(r)) => c.rect = common(common(c.rect, face), r),
            _ => {}
        }
        let end = c.rect.y + c.rect.h;
        c.rect = steady(common(c.rect, Rect { x: 0.0, y: 0.0, w: WINDOW_W, h: WINDOW_H }), px_per_dip);
        // The room of a step goes above: just below the island's edge there
        // may be limbs that do not show.
        if matches!(c.layer, Layer::Dark | Layer::Wrap(_)) {
            c.rect.y = (end * px_per_dip).ceil() / px_per_dip - c.rect.h;
        }
    }
    out.retain(|c| c.rect.w > 0.0 && c.rect.h > 0.0);
    stack_arms(&mut out);
    out
}

/// An arm painted later lies over the ones before it, as the flat ones do;
/// one that shows behind the island and on it is at one depth in both.
fn stack_arms(cuts: &mut [Cut]) {
    let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
    for item in cuts.iter().flat_map(|c| &c.items) {
        if let Piece::Limb { path, kind: LimbKind::Arm { .. }, .. } = &item.piece && !paths.contains(path) {
            paths.push(path.clone());
        }
    }
    for item in cuts.iter_mut().flat_map(|c| &mut c.items) {
        if let Piece::Limb { path, .. } = &item.piece && let Some(i) = paths.iter().position(|p| p == path) {
            item.world[14] = 0.15 * (i as f32 + 1.0 - paths.len() as f32);
        }
    }
}

/// What the card draws for `cuts`.
pub fn shotlist(cuts: &[Cut], look: CatLook, px_per_dip: f32) -> Shotlist {
    Shotlist { pictures: cuts.iter().map(|c| (c.rect, c.items.clone())).collect(), look, px_per_dip }
}

/// `draw` is the mascot's own: solid pieces and heads, nothing flat.
pub fn solid(draw: &Draw) -> bool {
    match draw {
        Draw::Solid { .. } | Draw::Head { .. } => true,
        Draw::Group { items, .. } | Draw::Clipped { items, .. } => !items.is_empty() && items.iter().all(solid),
        _ => false,
    }
}

/// Adds `draw`, placed by `m` and a head `unit` per grid unit, to `out`.
fn add(draw: &Draw, m: &Matrix3x2, unit: f32, out: &mut Vec<Item>) {
    let mut put = |piece: Piece, world| out.push(Item { piece, world, alpha: 1.0 });
    match draw {
        Draw::Head { at, shot } => {
            put(Piece::Head { shot: *shot }, on_grid(&(head_matrix(*at, shot) * *m), *at, unit));
        }
        Draw::Solid { piece: Piece::Limb { path, width, kind }, .. } => {
            let size = (m.M11 * m.M22 - m.M12 * m.M21).abs().sqrt();
            let path = path.iter().map(|p| (p.0 * m.M11 + p.1 * m.M21 + m.M31, p.0 * m.M12 + p.1 * m.M22 + m.M32)).collect();
            put(Piece::Limb { path, width: width.iter().map(|w| w * size).collect(), kind: *kind }, m4::ID);
        }
        // The bird's pieces are in dip from between its feet.
        Draw::Solid { piece: piece @ Piece::Bird(_), .. } => put(piece.clone(), on_grid(m, (0.0, 0.0), ROBOT_COMPACT / GRID)),
        Draw::Solid { piece, .. } => {
            let at = if matches!(piece, Piece::CatPaw | Piece::CorgiRump { .. }) { (0.0, 0.0) } else { HEAD_PIVOT };
            put(piece.clone(), on_grid(m, at, unit));
        }
        Draw::Group { at, rot_deg, scale, pivot, items } => {
            let m = group_matrix(*at, *rot_deg, *scale, *pivot) * *m;
            items.iter().for_each(|d| add(d, &m, 1.0, out));
        }
        _ => {}
    }
}

/// `Item::world` of what has its origin at `at` before `m`, on a grid of
/// `unit`.
fn on_grid(m: &Matrix3x2, at: (f32, f32), unit: f32) -> M4 {
    let k = unit * GRID / ROBOT_COMPACT;
    let (x, y) = (at.0 * m.M11 + at.1 * m.M21 + m.M31, at.0 * m.M12 + at.1 * m.M22 + m.M32);
    let mut world = super::scene::place((x, y), 0.0, (1.0, 1.0));
    (world[0], world[1], world[4], world[5]) = (m.M11 * k, -m.M12 * k, -m.M21 * k, m.M22 * k);
    world[10] = m.M11.hypot(m.M12) * k;
    world
}

/// Room for fur and light past the ink's box, dip.
const ROOM: f32 = 3.0;

fn grown(r: Rect) -> Rect {
    Rect { x: r.x - ROOM, y: r.y - ROOM, w: r.w + 2.0 * ROOM, h: r.h + 2.0 * ROOM }
}

fn common(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (w, h) = ((a.x + a.w).min(b.x + b.w) - x, (a.y + a.h).min(b.y + b.h) - y);
    Rect { x, y, w: w.max(0.0), h: h.max(0.0) }
}

/// `r` from a whole pixel on, its size a step up: a figure that moves keeps
/// the size of its picture, so the card keeps its targets.
fn steady(r: Rect, px_per_dip: f32) -> Rect {
    const STEP: f32 = 16.0;
    let whole = |v: f32| (v * px_per_dip).floor() / px_per_dip;
    let (x, y) = (whole(r.x), whole(r.y));
    let size = |from: f32, to: f32| ((to - from) / STEP).ceil() * STEP;
    let some = r.w > 0.0 && r.h > 0.0;
    Rect { x, y, w: if some { size(x, r.x + r.w) } else { 0.0 }, h: if some { size(y, r.y + r.h) } else { 0.0 } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::play::stories::MascotShot;

    fn part(layer: Layer, alpha: f32, draw: Draw) -> Part {
        Part { layer, draw, alpha }
    }

    fn head(x: f32) -> Draw {
        Draw::Head { at: (x, 40.0), shot: MascotShot::REST }
    }

    fn paw(x: f32) -> Draw {
        let bounds = Rect { x: -4.0, y: -3.0, w: 8.0, h: 6.0 };
        let items = vec![Draw::Solid { piece: Piece::CatPaw, bounds }];
        Draw::Group { at: (x, 30.0), rot_deg: 0.0, scale: (0.5, 0.5), pivot: (0.0, 0.0), items }
    }

    fn digit() -> Draw {
        Draw::Digit { index: 1, at: (300.0, 17.0), rot_deg: 0.0, home: (300.0, 17.0) }
    }

    /// On an island in the window's middle.
    fn cuts(parts: &[Part]) -> Vec<Cut<'_>> {
        pictures(parts, Rect { x: 180.0, y: 0.0, w: 260.0, h: 40.0 }, 1.0)
    }

    fn runs(parts: &[Part]) -> Vec<Vec<usize>> {
        cuts(parts).into_iter().map(|c| c.parts).collect()
    }

    #[test]
    fn neighbours_are_one() {
        let parts = [part(Layer::Front, 1.0, paw(200.0)), part(Layer::Front, 1.0, head(230.0))];
        let all = cuts(&parts);
        assert_eq!((all.len(), &all[0].parts, all[0].items.len()), (1, &vec![0, 1], 2));
        let (r, a, b) = (all[0].rect, parts[0].draw.bounds(), parts[1].draw.bounds());
        for b in [a, b] {
            assert!(r.x <= b.x && r.x + r.w >= b.x + b.w && r.y <= b.y.max(0.0) && r.y + r.h >= b.y + b.h, "{r:?} holds {b:?}");
        }
        // A part of its own strength, or its own rect, is a picture of its own.
        let parts = [part(Layer::Front, 1.0, paw(200.0)), part(Layer::Front, 0.5, head(230.0))];
        assert_eq!(runs(&parts), [[0], [1]]);
        let cut = Rect { x: 0.0, y: 0.0, w: 260.0, h: 40.0 };
        let parts = [part(Layer::Wrap(None), 1.0, paw(200.0)), part(Layer::Wrap(Some(cut)), 1.0, paw(230.0))];
        assert_eq!(runs(&parts), [[0], [1]]);
        // What does not show is no picture.
        assert!(cuts(&[part(Layer::Front, 0.0, head(200.0)), part(Layer::Front, 1.0, digit())]).is_empty());
    }

    #[test]
    fn a_digit_between_two_solids_makes_two_pictures() {
        let parts = [
            part(Layer::Front, 1.0, head(200.0)),
            part(Layer::Front, 1.0, digit()),
            part(Layer::Front, 1.0, paw(210.0)),
        ];
        assert_eq!(runs(&parts), [[0], [2]]);
    }

    #[test]
    fn behind_and_in_front_are_two_pictures() {
        // Parts of another layer in between do not part neighbours.
        let parts = [
            part(Layer::Back, 1.0, head(200.0)),
            part(Layer::Front, 1.0, paw(200.0)),
            part(Layer::Back, 1.0, paw(260.0)),
        ];
        assert_eq!(runs(&parts), [vec![0, 2], vec![1]]);
    }

    #[test]
    fn a_picture_on_the_island_ends_at_its_edge() {
        // The arms run just under the lip: what lies below it never shows.
        let face = Rect { x: 180.0, y: 0.0, w: 260.0, h: 40.3 };
        for layer in [Layer::Wrap(None), Layer::Dark] {
            for y in [36.0, 44.0] {
                let bounds = Rect { x: -16.0, y: -12.0, w: 32.0, h: 24.0 };
                let items = vec![Draw::Solid { piece: Piece::CatPaw, bounds }];
                let parts = [part(layer, 1.0, Draw::Group { at: (220.0, y), rot_deg: 0.0, scale: (1.0, 1.0), pivot: (0.0, 0.0), items })];
                for scale in [1.0, 2.0] {
                    let r = pictures(&parts, face, scale)[0].rect;
                    let end = (r.y + r.h - 40.3) * scale;
                    assert!((0.0..1.0).contains(&end), "{layer:?} at {scale}: {end} px below");
                    assert_eq!((r.w % 16.0, r.h % 16.0), (0.0, 0.0), "{r:?}");
                }
            }
        }
    }

    #[test]
    fn a_later_arm_lies_over_the_ones_before() {
        use crate::ui::play::art::octopus::arm;
        let look = CatLook { mascot: Mascot::Octopus, style: crate::theme::MascotLook::BuluAsli, ..CatLook::default() };
        let (low, high) = ([(200.0, 30.0), (260.0, 30.0)], [(230.0, 10.0), (230.0, 38.0)]);
        let of = |layer, path: &[(f32, f32)]| {
            let items = arm(path, look, 1, 1.0, 0.0);
            part(layer, 1.0, Draw::Group { at: (0.0, 0.0), rot_deg: 0.0, scale: (1.0, 1.0), pivot: (0.0, 0.0), items })
        };
        let parts = [of(Layer::Back, &low), of(Layer::Back, &high), of(Layer::Wrap(None), &low), of(Layer::Wrap(None), &high)];
        let depths: Vec<Vec<f32>> = cuts(&parts).iter().map(|c| c.items.iter().map(|i| i.world[14]).collect()).collect();
        assert_eq!(depths, [[-0.15, 0.0], [-0.15, 0.0]]);
    }

    #[test]
    fn a_story_takes_two_samples_each_way_at_every_scale() {
        use crate::ui::mascot3d::scene;
        let look = CatLook { style: crate::theme::MascotLook::BuluAsli, ..CatLook::default() };
        let parts = [part(Layer::Front, 1.0, head(230.0))];
        for px_per_dip in [1.0, 1.25, 1.5, 2.0] {
            let samples: Vec<u32> = scene::story(&shotlist(&cuts(&parts), look, px_per_dip)).iter().map(|s| s.ss).collect();
            assert_eq!(samples, [2], "at {px_per_dip}");
        }
    }

    /// How far the tube of `path` turns between two rings of its mesh, in
    /// degrees, at its sharpest where it is over a dip across, and where that is.
    fn sharpest(path: &crate::ui::mascot3d::scene::Path) -> (f32, f32) {
        // As `tailAt` and `tailFrame` in `common.hlsl` read the points.
        let at = |s: f32| {
            let x = s.clamp(0.0, 1.0) * 111.0;
            let i = (x as usize).min(110);
            std::array::from_fn::<f32, 4, _>(|c| path[i][c] + (path[i + 1][c] - path[i][c]) * (x - i as f32))
        };
        let heading = |s: f32| {
            let (a, b) = (at(s - 0.012), at(s + 0.012));
            (b[1] - a[1]).atan2(b[0] - a[0])
        };
        let ring = |k: usize| k as f32 / 110.0;
        (0..110)
            .filter(|k| at(ring(*k))[3] > 0.5 / 13.0)
            .map(|k| {
                let d = (heading(ring(k + 1)) - heading(ring(k))).to_degrees();
                ((d + 540.0).rem_euclid(360.0) - 180.0).abs()
            })
            .enumerate()
            .fold((0.0, 0.0), |best, (k, d)| if d > best.0 { (d, ring(k)) } else { best })
    }

    #[test]
    fn a_limb_goes_round_its_bends() {
        use crate::config::Style;
        use crate::theme::MascotLook;
        use crate::ui::mascot3d::{scene, shape::MeshId};
        use crate::ui::play::stories::{Stage, ready_in, shot};
        use crate::ui::play::{state::Beat, testing::shape, trigger::ALL};
        let mut cut = Vec::new();
        for story in ALL.into_iter().filter(|s| ready_in(*s, MascotLook::LampuTidur)) {
            let look = CatLook { mascot: story.mascot(), style: MascotLook::LampuTidur, ..CatLook::default() };
            for style in [Style::Notch, Style::Pill] {
                let s = shape(style, 190.0, 34.0);
                let mut worst = (0.0, 0.0, 0.0);
                for i in 1..(story.secs() * 20.0) as u32 {
                    let beat = Beat { spread: 1.0, alpha: 1.0, t: i as f32 / 20.0, cut_at: None };
                    let parts = shot(story, &Stage::idle(style, s, beat, look, true)).parts;
                    let all = pictures(&parts, Rect { x: s.x, y: s.y, w: s.w, h: s.h }, 2.0);
                    let shots = scene::story(&shotlist(&all, look, 2.0));
                    let limbs = shots.iter().flat_map(|s| &s.figures).filter(|f| f.draws.iter().any(|d| d.geo == scene::Geo::Mesh(MeshId::Limb)));
                    for (turn, at) in limbs.map(|f| sharpest(&f.paths[0])) {
                        if turn > worst.0 {
                            worst = (turn, at, beat.t);
                        }
                    }
                }
                println!("{story:?} {style:?}: {:.0} degrees at {:.2} of its length, {:.2} s", worst.0, worst.1, worst.2);
                if worst.0 > 60.0 {
                    cut.push((story, style, worst));
                }
            }
        }
        assert!(cut.is_empty(), "sawn off where they turn: {cut:?}");
    }

    #[test]
    fn a_bend_leaves_the_suckers_where_they_are() {
        use crate::theme::MascotLook;
        use crate::ui::mascot3d::{scene, shape::MeshId};
        use crate::ui::play::art::octopus::arm;
        let look = CatLook { mascot: Mascot::Octopus, style: MascotLook::LampuTidur, ..CatLook::default() };
        // Right for 50, then back over itself for 40.
        let line: Vec<(f32, f32)> = (0..=90).map(|i| (200.0 + if i < 50 { i as f32 } else { 100.0 - i as f32 }, 30.0)).collect();
        let part = part(Layer::Back, 1.0, Draw::Group { at: (0.0, 0.0), rot_deg: 0.0, scale: (1.0, 1.0), pivot: (0.0, 0.0), items: arm(&line, look, 1, 1.0, 0.0) });
        let shots = scene::story(&shotlist(&cuts(&[part]), look, 2.0));
        let fig = &shots[0].figures[0];
        let mut far = Vec::new();
        for d in fig.draws.iter().filter(|d| d.geo == scene::Geo::Mesh(MeshId::Sucker)) {
            for n in 0..d.instances {
                let at = (d.part.suck[0] + d.part.suck[1] * n as f32) * 111.0;
                let (a, b) = (fig.paths[0][at as usize], fig.paths[0][(at as usize + 1).min(111)]);
                let x = (a[0] + (b[0] - a[0]) * at.fract()) * 13.0;
                // The half of the mesh past the bend is the way back.
                far.push(if at > 60.0 { x - 210.0 } else { 90.0 - (x - 200.0) });
            }
        }
        far.sort_by(f32::total_cmp);
        assert_eq!(far.len(), 38, "{far:?}");
        for (n, d) in far.iter().enumerate() {
            assert!((d - (1.5 + 2.3 * n as f32)).abs() < 0.35, "{n}: {d} of {far:?}");
        }
    }

    #[test]
    fn a_clipped_head_keeps_its_clip() {
        let clip = vec![Seg::Move(0.0, 30.0), Seg::Line(400.0, 30.0), Seg::Line(400.0, 80.0), Seg::Close];
        let parts = [
            part(Layer::Back, 1.0, paw(200.0)),
            part(Layer::Back, 1.0, Draw::Clipped { clip: clip.clone(), items: vec![head(200.0)] }),
        ];
        let all = cuts(&parts);
        assert_eq!(all.iter().map(|c| c.clip).collect::<Vec<_>>(), [None, Some(&clip[..])]);
    }
}
