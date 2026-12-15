//! The first-run setup ("Setup Vale"): a small window that offers Vale's own
//! setup or four short steps, applied live to the real notch. See
//! `docs/superpowers/specs/2026-12-15-setup-awal-design.md`.
//!
//! - `choices`: pure rules, what a choice means for the config.
//! - `layout`: pure screens, geometry, hits, clicks and keys of the window.
//!
//! The window never calls into `App`: it posts a boxed `Event` to the island
//! with `WM_APP_SETUP`, and the island applies it as Settings actions.

pub mod choices;
pub mod layout;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::config::Loaded;
use crate::i18n::Lang;
use choices::Choices;

/// Posted to the island by the setup window: `lparam` is a `Box<Event>`.
pub const WM_APP_SETUP: u32 = WM_APP + 104;

/// What the user did in the setup window.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Show these choices on the notch now (and save them).
    Apply(Choices),
    Lang(Lang),
    /// The close button or Esc: back to the choices at open.
    Close,
    /// "Mulai pakai Vale": keep the choices.
    Finish,
}

/// The event `post_event` boxed into `lparam`; `None` for a null one.
///
/// # Safety
/// `lparam` must be null or come from `post_event`, and be taken once.
pub unsafe fn take_event(lparam: LPARAM) -> Option<Event> {
    let ptr = lparam.0 as *mut Event;
    (!ptr.is_null()).then(|| *unsafe { Box::from_raw(ptr) })
}

pub fn post_event(island: HWND, event: Event) {
    let ptr = Box::into_raw(Box::new(event));
    let posted = unsafe { PostMessageW(Some(island), WM_APP_SETUP, WPARAM(0), LPARAM(ptr as isize)) };
    if posted.is_err() {
        drop(unsafe { Box::from_raw(ptr) });
    }
}

/// The setup shows at start until a first run finished, but never over a
/// config that came from a corrupt file.
pub fn first_run_due(onboarding_done: bool, loaded: Loaded) -> bool {
    !onboarding_done && loaded != Loaded::Corrupt
}

/// Indonesian (primary language 0x21) for an Indonesian Windows, English for
/// any other.
pub fn lang_for_langid(langid: u16) -> Lang {
    if langid & 0x3ff == 0x21 { Lang::Id } else { Lang::En }
}

/// The first run's language, from the Windows display language.
pub fn system_lang() -> Lang {
    lang_for_langid(unsafe { GetUserDefaultUILanguage() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_due_cases() {
        assert!(first_run_due(false, Loaded::Fresh));
        assert!(first_run_due(false, Loaded::File)); // crash mid-setup
        assert!(!first_run_due(false, Loaded::Corrupt));
        assert!(!first_run_due(true, Loaded::File)); // every existing user
        assert!(!first_run_due(true, Loaded::Fresh));
    }

    #[test]
    fn langid_picks_indonesian_or_english() {
        assert_eq!(lang_for_langid(0x0421), Lang::Id);
        assert_eq!(lang_for_langid(0x0409), Lang::En);
        assert_eq!(lang_for_langid(0x0809), Lang::En);
        assert_eq!(lang_for_langid(0x0021), Lang::Id);
    }

    #[test]
    fn the_message_number_is_pinned() {
        assert_eq!(WM_APP_SETUP, WM_APP + 104);
    }

    #[test]
    fn take_event_round_trips() {
        let event = Event::Apply(choices::Choices::vale());
        let lparam = LPARAM(Box::into_raw(Box::new(event.clone())) as isize);
        assert_eq!(unsafe { take_event(lparam) }, Some(event));
        assert_eq!(unsafe { take_event(LPARAM(0)) }, None);
    }
}
