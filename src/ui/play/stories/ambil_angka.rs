//! The corgi's "Ambil angka" (fetch the digit): the clock's last digit is
//! flung to the left like a ball; the corgi play-bows, pounces, carries it
//! in its mouth to the clock and tosses it back, wags its rump and walks
//! home. Needs the clock. Placeholder: the island rests until its
//! timeline lands.

use super::{Shot, Stage};

/// The story's shot on `stage`.
pub fn shot(stage: &Stage) -> Shot {
    Shot::rest(stage.style, stage.shape)
}
