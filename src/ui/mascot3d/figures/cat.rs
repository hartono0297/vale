//! The seated cat's body and tail, ported number for number from
//! `docs/design/maskot-3d.html` (`SHAPES.body`, `FUR.body`, `FUR.tail`), and
//! the small paw on its own.

use super::{FigureMesh, FigurePart};
use crate::theme::MascotLook;
use crate::ui::cat_style::CatLook;
use crate::ui::mascot3d::coat::{coat, linear};
use crate::ui::mascot3d::scene::{Draw, Figure, Geo, Item, PartCb, m4, mat};
use crate::ui::mascot3d::shape::{
    Blade, MeshId, Rng, Sculpt, V3, add, blade, dot, ell, mul, no_tag, norm, polygonize, rcone, scatter, smax, smin, sstep, sub,
};
use crate::ui::play::trigger::Story;

pub const READY: &[Story] = &[Story::SyalEkor, Story::BantalAngka, Story::PetakUmpet, Story::PianoEkor];

/// What it sits on: grid 86.
const FLOOR: f64 = -1.4375;

const BODY: Sculpt = Sculpt { lo: [-0.68, -1.50, -0.62], hi: [0.68, -0.24, 0.60], d: body_d, tag: no_tag };

fn body_d(p: V3) -> f64 {
    let m = [p[0].abs(), p[1], p[2]];
    let mut d = ell(p, [0.0, -0.72, -0.04], [0.33, 0.46, 0.31]);
    d = smin(d, ell(p, [0.0, -1.10, -0.14], [0.43, 0.33, 0.40]), 0.18);
    d = smin(d, ell(m, [0.355, -1.17, 0.06], [0.155, 0.255, 0.30]), 0.07);
    d = smin(d, rcone(m, [0.125, -0.74, 0.17], [0.130, -1.32, 0.27], 0.125, 0.092), 0.05);
    d = smin(d, ell(m, [0.130, -1.362, 0.345], [0.112, 0.075, 0.145]), 0.03);
    d = smin(d, ell(m, [0.375, -1.375, 0.255], [0.105, 0.062, 0.165]), 0.03);
    smax(d, FLOOR - p[1], 0.03)
}

pub fn build() -> Vec<FigureMesh> {
    let mesh = polygonize(&BODY, 0.032);
    let fur = scatter(&mesh, 15000, 14, |p| p[1] > -1.42)
        .into_iter()
        .map(|mut q| {
            let [x, y, z] = q.p;
            let leg = sstep(-1.12, -1.30, y);
            let bib = if z > 0.0 { sstep(0.34, 0.10, x.hypot(y + 0.68)) } else { 0.0 };
            let len = (0.085 + 0.06 * bib) * (1.0 - 0.55 * leg) * (0.7 + 0.6 * q.r2);
            let down = [x * 0.15, -1.0, -0.12];
            let dir = norm(add(sub(down, mul(q.n, dot(down, q.n))), [0.0, -1e-3, 0.0]));
            // The head's shade on the neck.
            q.ao *= 0.45 + 0.55 * sstep(-0.44, -0.72, y);
            blade(&q, dir, len, 0.0215)
        })
        .collect();
    let mut r = Rng::new(15);
    let tail = (0..9000)
        .map(|_| Blade {
            pos: [r.next() as f32, (r.next() * 6.283185) as f32, 0.0],
            nor: [0.0, 0.0, 1.0],
            dir: [1.0, 0.0, 0.0],
            tag: [0.0; 4],
            len: (0.085 * (0.7 + 0.6 * r.next())) as f32,
            wid: 0.021,
            r: r.next() as f32,
            ao: 1.0,
        })
        .collect();
    vec![
        FigureMesh { part: FigurePart::CatBody, mesh: Some(mesh), fur },
        FigureMesh { part: FigurePart::CatTail, mesh: None, fur: tail },
    ]
}

/// The share of its fur a body has, as the head's at that size, in
/// thousandths, and how it is thickened for it.
const SHARE: f32 = 120.0;
const FULLER: (f32, f32) = (0.85, 2.2);

/// Adds the skin `part` and, in the furry look, `fur` over it.
pub(super) fn furred(fig: &mut Figure, look: CatLook, mesh: MeshId, part: PartCb, fur: FigurePart, share: f32) {
    let furry = look.style == MascotLook::BuluAsli;
    let path = (part.mat == mat::TAIL).then_some(0);
    let skin = PartCb { fur: f32::from(u8::from(furry)), ..part };
    fig.draws.push(Draw { geo: Geo::Mesh(mesh), part: skin, instances: 1, path, casts: true });
    if furry {
        let part = PartCb { len_k: FULLER.0, wid_k: FULLER.1, ..part };
        fig.draws.push(Draw { geo: Geo::FigureFur(fur, share.round() as u32), part, instances: 1, path, casts: false });
    }
}

pub fn body(fig: &mut Figure, look: CatLook, item: &Item) {
    // Nearer the camera than the head's middle, its paws would show below
    // the seat.
    let place = m4::mul(&item.world, &m4::s(1.0, 0.93, 1.0));
    let part = PartCb { part: 1, ..PartCb::of(mat::HEAD, place, item.alpha) };
    furred(fig, look, MeshId::Figure(FigurePart::CatBody), part, FigurePart::CatBody, SHARE);
}

/// The tail along the figure's one path, `long` dip.
pub fn tail(fig: &mut Figure, look: CatLook, item: &Item, long: f32) {
    let part = PartCb { part: 2, ..PartCb::of(mat::TAIL, m4::ID, item.alpha) };
    furred(fig, look, MeshId::Limb, part, FigurePart::CatTail, SHARE * (long / 60.0).min(1.0));
}

/// The flat paw is 7.2 by 4.8 grid units.
pub fn paw(fig: &mut Figure, look: CatLook, item: &Item) {
    let ink = coat(look);
    let place = m4::mul(&item.world, &m4::s(0.75, 0.6, 0.75));
    let part = PartCb { tint: linear(ink.c[0]), ..PartCb::of(mat::PAW, place, item.alpha) };
    fig.draws.push(Draw { geo: Geo::Mesh(MeshId::Paw), part, instances: 1, path: None, casts: true });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_is_the_pages() {
        // Vertices, indices and vertex 100 of `polygonize(SHAPES.body, .032)`,
        // and the first hair of `FUR.body`.
        let all = build();
        let [body, tail] = &all[..] else { panic!("{} parts", all.len()) };
        let mesh = body.mesh.as_ref().expect("a body");
        assert_eq!((mesh.verts.len(), mesh.idx.len()), (5346, 32064));
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        assert!(near(mesh.verts[100].pos, [0.13621342, -1.1, -0.51931655]), "{:?}", mesh.verts[100].pos);
        assert!(near(body.fur[0].pos, [0.15007403, -1.3855705, 0.002431026]), "{:?}", body.fur[0].pos);
        assert_eq!((body.fur.len(), tail.fur.len()), (15000, 9000));
    }
}
