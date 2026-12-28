//! The falk's stories.

use super::FigureMesh;
use crate::ui::cat_style::CatLook;
use crate::ui::mascot3d::scene::{Figure, Item};
use crate::ui::play::trigger::Story;

pub const READY: &[Story] = &[];

/// One piece of the bird.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bird {}

impl Bird {
    /// Adds it to `fig`, which sees it straight on.
    pub fn draw(self, _: &mut Figure, _: CatLook, _: &Item) {
        match self {}
    }
}

pub fn build() -> Vec<FigureMesh> {
    Vec::new()
}
