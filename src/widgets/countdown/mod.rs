//! Countdown cards on the desktop ("12 hari lagi"). The pure rules live in
//! `model` (the data, its lenient read and the store) and `label` (what a
//! card says and when its notice is due), tested without a window.

#[cfg(debug_assertions)]
pub mod demo;
pub mod entry;
pub mod host;
pub mod label;
pub mod model;
pub mod notice;
pub mod paint;
pub mod pop;

use windows::Win32::UI::WindowsAndMessaging::WM_APP;

/// At most this many countdowns on the desktop.
pub const MAX_COUNTDOWNS: usize = 10;
/// A card's fixed size (dip).
pub const CARD_W: f32 = 200.0;
pub const CARD_H: f32 = 168.0;
/// A title is at most this many characters.
pub const TITLE_MAX: usize = 40;
/// Posted to the island when the cards or the editor have something for it.
pub const WM_APP_COUNTDOWN: u32 = WM_APP + 103;

/// Whether one more countdown fits, given how many there are.
pub fn can_add(n: usize) -> bool {
    n < MAX_COUNTDOWNS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_message_and_cap() {
        assert_eq!(WM_APP_COUNTDOWN, WM_APP + 103);
        assert!(can_add(9));
        assert!(!can_add(10));
    }
}
