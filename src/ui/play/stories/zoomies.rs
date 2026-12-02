//! The corgi's "Zoomies": out of its slot it runs laps inside the island,
//! faster each time, never into the clock, the island swaying at each
//! turn; then it sploots flat, pants and walks home to be the face
//! again. Placeholder: the island rests until its timeline lands.

use super::{Shot, Stage};

/// The story's shot on `stage`.
pub fn shot(stage: &Stage) -> Shot {
    Shot::rest(stage.style, stage.shape)
}
