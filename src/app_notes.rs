//! The island's side of the Notes page: the list's scroll position and when
//! it goes back to the top (the page coming into view, a view switch, or the
//! editor saving a change). A child of `app`, so it works on `App` directly.
//! The layout is `panel_layout::notes_layout`.
//!
//! Power: nothing runs at idle. No timer, no frame clock and no polling; the
//! wheel redraws only when the scroll actually changed.

use std::time::Instant;

use super::App;
use super::devices_page::wheel_scroll;
use crate::model::Page;
use crate::ui::geometry::{ShapeKind, shape_for};
use crate::ui::panel_layout::notes_max_scroll;

/// What the Notes page keeps for its scrolling list.
#[derive(Default)]
pub(super) struct NotesListState {
    /// How far the list is scrolled (dip).
    pub(super) scroll: f32,
    /// The page showed at the last `sync_notes`.
    pub(super) shown: bool,
}

/// The list's scroll after a wheel turn of `delta` (120 a notch, positive
/// away from the user: up). `None` when everything fits (`max <= 0`), so the
/// notch turns the page as anywhere else; otherwise the notch belongs to the
/// list, even at either end. Clamps a stale scroll past a list that shrank
/// first so the first notch up moves at once.
pub(super) fn notes_wheel_step(scroll: f32, delta: i32, max: f32) -> Option<f32> {
    if !(max > 0.0) {
        return None;
    }
    Some(wheel_scroll(scroll.clamp(0.0, max), delta, max))
}

impl App {
    /// The Notes page is what the open panel shows (a notice over it does
    /// not count).
    fn notes_page_shown(&self) -> bool {
        self.state.page() == Page::Notes && self.state.panel_is_open() && !self.state.fullscreen()
    }

    fn notes_max_scroll(&self) -> f32 {
        notes_max_scroll(
            shape_for(self.config.style, ShapeKind::Panel),
            self.state.waiting_strip().is_some(),
            self.state.notes_view(),
            self.notes.list().len(),
        )
    }

    /// The wheel over the list scrolls it while it overflows (the notch is
    /// spent at either end); with everything fitting, `false`: the notch
    /// turns the page as anywhere else.
    pub(super) fn notes_wheel(&mut self, delta: i32) -> bool {
        let Some(next) = notes_wheel_step(self.notes_list.scroll, delta, self.notes_max_scroll())
        else {
            return false;
        };
        if next != self.notes_list.scroll {
            self.notes_list.scroll = next;
            if !self.animating() {
                self.draw(Instant::now());
            }
        }
        true
    }

    /// The Notes page just came into view: the list starts at the top. It
    /// leaving does nothing; what it showed stays for its closing fade.
    pub(super) fn sync_notes(&mut self) {
        let wanted = self.notes_page_shown();
        let reset = wanted && !self.notes_list.shown;
        self.notes_list.shown = wanted;
        if reset {
            let moved = self.notes_list.scroll != 0.0;
            self.notes_list.scroll = 0.0;
            // With Windows animations off `refresh` already drew this page
            // before `sync_timers` ran, so a non-zero scroll needs one
            // redraw at the top.
            if moved && !self.animating() {
                self.draw(Instant::now());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_wheel_step_scrolls_spends_ends_and_passes_when_it_fits() {
        // Everything fits: the notch is not the list's, the page turns.
        assert_eq!(notes_wheel_step(0.0, -120, 0.0), None);
        // A notch toward the user goes 40 dip down the list.
        assert_eq!(notes_wheel_step(0.0, -120, 300.0), Some(40.0));
        // A touchpad's small delta moves in proportion.
        assert_eq!(notes_wheel_step(0.0, -30, 300.0), Some(10.0));
        // At either end the notch is spent: same place, still the list's.
        assert_eq!(notes_wheel_step(0.0, 120, 300.0), Some(0.0));
        assert_eq!(notes_wheel_step(300.0, -120, 300.0), Some(300.0));
        // A stale scroll past a list that shrank moves on the first notch up.
        assert_eq!(notes_wheel_step(900.0, 120, 300.0), Some(260.0));
    }
}
