//! The corgi's "Pantat di lubang" (rump in the hole): the head dives
//! through the island's floor, and under the island only its round rump,
//! the tail stub and two paddling hind legs show, wiggling and denting the
//! lip; pop, it is back with its tongue out. Placeholder: the island rests
//! until its timeline lands.

use super::{Shot, Stage};

/// The story's shot on `stage`.
pub fn shot(stage: &Stage) -> Shot {
    Shot::rest(stage.style, stage.shape)
}
