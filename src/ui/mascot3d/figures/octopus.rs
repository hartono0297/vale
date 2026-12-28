//! The octopus in its stories: the mantle its long arms hang from. The arms
//! are the shared limbs.

use super::{FigureMesh, FigurePart};
use crate::ui::mascot3d::shape::{Sculpt, V3, ell, no_tag, polygonize, smin};
use crate::ui::play::trigger::Story;

pub const READY: &[Story] = &[Story::Bungee, Story::PenasaranJam, Story::PelukPulau];

const MANTLE: Sculpt = Sculpt { lo: [-0.80, -0.40, -0.76], hi: [0.80, 1.08, 0.76], d: mantle_d, tag: no_tag };

/// The head's, ending round where the flat mantle ends: just under the
/// arms' roots.
fn mantle_d(p: V3) -> f64 {
    let d = ell(p, [0.0, 0.43, -0.05], [0.62, 0.55, 0.55]);
    smin(d, ell(p, [0.0, 0.02, 0.0], [0.48, 0.30, 0.45]), 0.3)
}

pub fn build() -> Vec<FigureMesh> {
    vec![FigureMesh { part: FigurePart::Mantle, mesh: Some(polygonize(&MANTLE, 0.032)), fur: Vec::new() }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mantle_ends_under_its_arms() {
        // The arms leave it 4.9 to 6.4 dip under grid 30, up to 2.15 thick.
        let all = build();
        let verts = &all[0].mesh.as_ref().expect("a mantle").verts;
        let low = verts.iter().map(|v| v.pos[1]).fold(f32::MAX, f32::min);
        let root = -(6.4 / 13.0 - 10.0 / 32.0);
        assert!(low < root - 0.05 && low > root - 2.15 / 13.0, "{low} by {root}");
    }
}
