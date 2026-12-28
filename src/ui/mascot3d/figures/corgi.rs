//! Its stories come later.

use super::FigureMesh;
use crate::ui::cat_style::CatLook;
use crate::ui::mascot3d::scene::{Figure, Item};
use crate::ui::play::art::corgi::{BodyPose, RumpPose};
use crate::ui::play::trigger::Story;

pub const READY: &[Story] = &[];

pub fn build() -> Vec<FigureMesh> {
    Vec::new()
}

pub fn body(_: &mut Figure, _: CatLook, _: &Item, _: &BodyPose, _: f32) {}

pub fn rump(_: &mut Figure, _: CatLook, _: &Item, _: &RumpPose) {}
