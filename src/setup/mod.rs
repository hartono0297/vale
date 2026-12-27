//! The first-run setup ("Setup Vale"): a small window that offers Vale's own
//! setup or four short steps, applied live to the real notch. See
//! `docs/superpowers/specs/2026-12-15-setup-awal-design.md` and
//! `docs/superpowers/specs/2026-12-16-setup-awal-v3-design.md`.
//!
//! - `choices`: pure rules, what a choice means for the config.
//! - `desk`: pure geometry of the desk, its notch and the card.
//! - `layout`: pure screens, geometry, hits, clicks and keys of the window.
//! - `motion`: pure animation timeline; `window` samples it.
//! - `window`: the Win32 window, Direct2D drawing, input, `--setup`.
//!
//! The window never calls into `App`: it posts a boxed `Event` to the island
//! with `WM_APP_SETUP`, and the island applies it as Settings actions.

pub mod choices;
pub mod desk;
pub mod layout;
pub mod motion;
mod window;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::config::{Loaded, UiFont};
use crate::i18n::Lang;
use crate::pages::PanelPages;
use crate::theme::{Accent, Surface, WindowTheme};
use crate::ui::cat_style::CatLook;
use crate::ui::settings_window::Rc;
use choices::Choices;
use layout::Screen;

#[cfg(debug_assertions)]
pub use window::run_demo;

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

/// What the setup window opens with.
pub struct OpenArgs {
    /// The island, which gets `WM_APP_SETUP`. `None` in the demo: the events
    /// are only printed.
    pub island: Option<HWND>,
    pub choices: Choices,
    /// The run's base pages: the summary counts what the panel will show.
    pub pages: PanelPages,
    pub lang: Lang,
    pub first_run: bool,
    pub font: UiFont,
    pub accent: Accent,
    pub surface: Surface,
    pub window_theme: WindowTheme,
    /// The mascots' coats (the accessory is not drawn).
    pub look: CatLook,
    /// The notch monitor's work area, px.
    pub area: Rc,
    pub dpi: u32,
    /// The notch's bottom edge, px.
    pub notch_bottom: i32,
    pub screen: Screen,
}

/// Opens the window and shows it. When it is already open it is only brought
/// forward and `args` is ignored, so the first open's state stays. False when
/// the window could not be made.
pub fn open(args: OpenArgs) -> bool {
    window::open(args)
}

/// The mascots' look or their shapes changed (`mascot3d`): an open window
/// draws them again.
pub fn mascot_changed() {
    window::mascot_changed();
}

/// Closes the window without an event (the island is ending).
pub fn close() {
    window::close();
}

#[cfg(debug_assertions)]
pub fn is_open() -> bool {
    window::hwnd().is_some()
}

/// The dpi the window renders at on a monitor of `dpi`: lower when `area` is
/// shorter than `WIN_H` dip at `dpi`, so the whole window, footer included,
/// fits.
pub(crate) fn effective_dpi(area: Rc, dpi: u32) -> u32 {
    let fits = (area.height().max(1) as f32 * 96.0 / layout::WIN_H).floor() as u32;
    dpi.max(96).min(fits).max(1)
}

/// The window's rect: `WIN_W` x `WIN_H` dip at `effective_dpi`, centred in `area`,
/// 24 dip under the notch and kept inside `area`.
pub fn place(area: Rc, dpi: u32, notch_bottom: i32) -> Rc {
    let dpi = effective_dpi(area, dpi);
    let px = |dip: f32| (dip * dpi as f32 / 96.0).round() as i32;
    let (w, h) = (px(layout::WIN_W), px(layout::WIN_H));
    let left = (area.left + (area.width() - w) / 2).max(area.left);
    let top = (notch_bottom + px(24.0)).min(area.bottom - h).max(area.top);
    Rc { left, top, right: left + w, bottom: top + h }
}

/// The setup shows at start until a first run finished, but never over a
/// config that came from a corrupt file, nor after an update: a saved file
/// counts only when `seen` (`whats_new_seen`, read before this start stamps
/// it) is already `current`, which the first start stamped.
pub fn first_run_due(onboarding_done: bool, loaded: Loaded, seen: &str, current: &str) -> bool {
    !onboarding_done
        && match loaded {
            Loaded::Fresh => true,
            Loaded::File => seen == current,
            Loaded::Corrupt => false,
        }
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
        let now = "6.0.0";
        assert!(first_run_due(false, Loaded::Fresh, "", now));
        // Crash mid-setup: this version was stamped at the first start.
        assert!(first_run_due(false, Loaded::File, now, now));
        assert!(!first_run_due(false, Loaded::Corrupt, now, now));
        // An existing user who never answered the access prompt, updated:
        // an update never shows the setup.
        assert!(!first_run_due(false, Loaded::File, "5.9.0", now));
        assert!(!first_run_due(false, Loaded::File, "", now));
        assert!(!first_run_due(true, Loaded::File, now, now)); // every existing user
        assert!(!first_run_due(true, Loaded::Fresh, "", now));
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
    fn place_centres_under_the_notch() {
        let area = Rc { left: 0, top: 0, right: 1920, bottom: 1040 };
        let r = place(area, 96, 32);
        assert_eq!((r.left, r.top, r.width(), r.height()), (640, 56, 640, 620));
        let r = place(area, 144, 32);
        assert_eq!((r.width(), r.height()), (960, 930));
        assert_eq!(r.left, 480);
        assert!(r.top >= 0 && r.bottom <= 1040, "{r:?}");
    }

    /// A work area under 620 dip (1920x1080 at 175 %, about 569 dip): the
    /// window renders at a lower dpi so all of it, footer included, fits.
    #[test]
    fn place_fits_a_short_work_area() {
        let area = Rc { left: 0, top: 0, right: 1920, bottom: 996 };
        let dpi = effective_dpi(area, 168);
        assert!(dpi < 168, "{dpi}");
        let r = place(area, 168, 56);
        assert!(r.top >= 0 && r.bottom <= 996, "{r:?}");
        assert_eq!(r.height(), (620.0_f32 * dpi as f32 / 96.0).round() as i32);
        assert_eq!(r.left, (1920 - r.width()) / 2);
        let tall = Rc { left: 0, top: 0, right: 1920, bottom: 1040 };
        assert_eq!(effective_dpi(tall, 144), 144);
    }

    #[test]
    fn take_event_round_trips() {
        let event = Event::Apply(choices::Choices::vale());
        let lparam = LPARAM(Box::into_raw(Box::new(event.clone())) as isize);
        assert_eq!(unsafe { take_event(lparam) }, Some(event));
        assert_eq!(unsafe { take_event(LPARAM(0)) }, None);
    }
}
