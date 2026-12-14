//! `--demo-countdown` (debug builds): the countdown cards on their own, with a
//! made-up file in the temp folder (`%TEMP%\vale-countdown-demo`, never
//! `%APPDATA%`, never the real config). The first time, or with the argument
//! `reset`, it seeds the mockup's five cards relative to now: twelve days
//! ahead, five hours ahead, today without a time, three days past and twenty
//! days ahead, and a Kaca card a week ahead, pinned so it sits over windows.
//! After that the file keeps what was moved, pinned and edited.
//!
//! Everything is live: drag, pin, "Ubah..." or a double click opens the
//! editor, and "Hapus" deletes. A 1 s timer of its own keeps the labels; there
//! is no island, so no notice. The theme comes from `DI_ACCENT`,
//! `DI_SURFACE`, `DI_WINDOW`, the font from `DI_FONT` and the language from
//! `DI_LANG`. The scene ends when its last card is gone (or with Ctrl+C in the
//! console).

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Instant;

use chrono::{Days, Local, NaiveDateTime, TimeDelta, Timelike};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, KillTimer, MSG,
    PostQuitMessage, RegisterClassExW, SetTimer, TranslateMessage, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

use crate::arrange_win;
use crate::config::UiFont;
use crate::i18n;
use crate::notch_monitor::Display;
use crate::theme;
use crate::ui::tray;
use crate::widgets::countdown::entry::Draft;
use crate::widgets::countdown::host::{CountdownEvent, CountdownHost, Ctx};
use crate::widgets::countdown::label::{Label, label, notified_after_edit};
use crate::widgets::countdown::model::{Countdown, CountdownStore};
use crate::widgets::countdown::pop::{self, PopResult};
use crate::widgets::countdown::{CARD_W, WM_APP_COUNTDOWN};
use crate::widgets::prefs::WidgetPrefs;
use crate::widgets::sticky::Paper;

/// The labels' tick, on the owner window.
const TICK_TIMER: usize = 1;
const TICK_MS: u32 = 1000;

struct Demo {
    owner: HWND,
    store: CountdownStore,
    host: CountdownHost,
    displays: Vec<Display>,
    font: UiFont,
}

thread_local! {
    static DEMO: RefCell<Option<Demo>> = const { RefCell::new(None) };
}

fn with_demo<R>(f: impl FnOnce(&mut Demo) -> R) -> Option<R> {
    DEMO.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        guard.as_mut().map(f)
    })
}

fn store_path() -> PathBuf {
    std::env::temp_dir()
        .join("vale-countdown-demo")
        .join("countdowns.json")
}

/// The mockup's five cards and a Kaca one at `now`, in a row on the primary
/// monitor.
pub fn seed(now: NaiveDateTime) -> Vec<Countdown> {
    let today = now.date();
    // Five and a half hours from now, up to the whole minute, so it reads
    // "5 jam lagi" for about half an hour.
    let soon = now + TimeDelta::minutes(5 * 60 + 30);
    let cut = soon.with_second(0).and_then(|t| t.with_nanosecond(0)).unwrap_or(soon);
    let soon = if cut < soon { cut + TimeDelta::minutes(1) } else { cut };
    let cards = [
        ("Rilis Vale 6", today + Days::new(12), None, Paper::Krem),
        ("Serah terima", soon.date(), Some(soon.time()), Paper::Sage),
        ("Ulang tahun Ibu", today, None, Paper::Terakota),
        ("Libur Natal", today - Days::new(3), None, Paper::Laut),
        ("Tahun baru", today + Days::new(20), None, Paper::Gelap),
        ("Pindahan", today + Days::new(7), None, Paper::Kaca),
    ];
    cards
        .into_iter()
        .enumerate()
        .map(|(i, (title, date, time, paper))| Countdown {
            title: title.to_owned(),
            date,
            time,
            paper,
            x: 24.0 + i as f32 * (CARD_W + 20.0),
            y: 96.0,
            pinned: paper == Paper::Kaca,
            ..Countdown::fresh(format!("demo-{}", i + 1), today)
        })
        .collect()
}

/// `--demo-countdown [reset]`.
pub fn run(reset: bool) {
    theme::set_system_light(theme::read_system_light());
    theme::set_current(theme::theme_from_env());
    tray::follow_system_menu_theme();
    let path = store_path();
    if reset {
        let _ = std::fs::remove_file(&path);
    }
    let mut store = CountdownStore::open(path);
    if store.list().is_empty() {
        for c in seed(Local::now().naive_local()) {
            store.add(c);
        }
        let _ = store.save();
    }
    let Some(owner) = create_owner() else {
        eprintln!("countdown-demo: cannot create the owner window");
        return;
    };
    let font = UiFont::from_name(&std::env::var("DI_FONT").unwrap_or_default()).unwrap_or_default();
    let host = CountdownHost::new(owner);
    DEMO.with(|cell| {
        *cell.borrow_mut() = Some(Demo {
            owner,
            store,
            host,
            displays: arrange_win::displays(),
            font,
        });
    });
    with_demo(Demo::sync);
    with_demo(|d| d.host.kaca_system_changed(crate::widgets::demo::kaca_fallback()));
    unsafe {
        let _ = SetTimer(Some(owner), TICK_TIMER, TICK_MS, None);
    }
    println!("countdown-demo: countdowns in {}", store_path().display());
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = KillTimer(Some(owner), TICK_TIMER);
    }
    pop::close();
    with_demo(|d| d.host.shutdown());
    DEMO.with(|cell| *cell.borrow_mut() = None);
}

impl Demo {
    fn labels(&self) -> Vec<(Countdown, Label)> {
        let now = Local::now().naive_local();
        let lang = i18n::lang();
        self.store.list().iter().map(|c| (c.clone(), label(lang, c, now))).collect()
    }

    fn sync(&mut self) {
        let cards = self.labels();
        self.host.sync(&Ctx {
            cards: &cards,
            notes: &[],
            prefs: WidgetPrefs::default(),
            displays: &self.displays,
            lang: i18n::lang(),
            font: self.font,
            animate: true,
        });
        if self.host.count() == 0 {
            unsafe { PostQuitMessage(0) };
        }
    }

    fn tick(&mut self) {
        let labels: Vec<(String, Label)> = self.labels().into_iter().map(|(c, l)| (c.id, l)).collect();
        self.host.set_labels(&labels);
        self.host.kaca_tick(Instant::now());
    }

    /// The cards' events and the editor's results, applied to the demo file.
    fn events(&mut self) {
        let mut changed = false;
        for ev in self.host.drain() {
            match ev {
                CountdownEvent::Placed { id, monitor, x, y } => {
                    changed |= self.store.update(&id, |c| {
                        c.monitor = monitor;
                        c.x = x;
                        c.y = y;
                    });
                }
                CountdownEvent::Pinned { id, on } => {
                    changed |= self.store.update(&id, |c| c.pinned = on);
                }
                CountdownEvent::Edit { id } => self.edit(&id),
                CountdownEvent::Delete { id } => changed |= self.store.remove(&id),
            }
        }
        for r in pop::drain() {
            match r {
                PopResult::Saved { id, draft } => {
                    let now = Local::now().naive_local();
                    changed |= self.store.update(&id, |c| {
                        draft.apply_to(c);
                        c.notified = notified_after_edit(c, now);
                    });
                    self.host.lift(&id, false);
                }
                PopResult::Cancelled { id } => self.host.lift(&id, false),
            }
        }
        if changed {
            let _ = self.store.save();
            self.sync();
        }
    }

    fn edit(&mut self, id: &str) {
        let (Some(c), Some(beside)) = (self.store.get(id), self.host.card_rect_px(id)) else {
            return;
        };
        let draft = Draft::of(c);
        self.host.lift(id, true);
        pop::open(self.owner, id, beside, draft, i18n::lang(), self.font);
    }
}

fn create_owner() -> Option<HWND> {
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(owner_proc),
        hInstance: module.into(),
        lpszClassName: w!("ValeCountdownDemoOwner"),
        ..Default::default()
    };
    unsafe {
        RegisterClassExW(&wc);
        // A hidden top-level window (as `--demo-widgets`): it gets the
        // broadcasts (`WM_DISPLAYCHANGE`, `TaskbarCreated`), is never shown and
        // is a tool window, so no taskbar button and no Alt+Tab entry.
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("ValeCountdownDemoOwner"),
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )
    }
    .ok()
}

unsafe extern "system" fn owner_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APP_COUNTDOWN => {
            with_demo(Demo::events);
            return LRESULT(0);
        }
        WM_TIMER if wparam.0 == TICK_TIMER => {
            with_demo(Demo::tick);
            return LRESULT(0);
        }
        WM_SETTINGCHANGE => {
            with_demo(|d| d.host.kaca_system_changed(crate::widgets::demo::kaca_fallback()));
        }
        WM_DISPLAYCHANGE => {
            let displays = arrange_win::displays();
            with_demo(|d| {
                d.displays = displays;
                d.sync();
                d.host.kaca_display_changed();
            });
            return LRESULT(0);
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ if tray::is_taskbar_created(msg) => {
            with_demo(|d| d.host.on_taskbar_created());
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use crate::widgets::countdown::label::Phase;
    use chrono::NaiveDate;

    #[test]
    fn seed_matches_the_mockup() {
        let now = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap().and_hms_opt(10, 0, 0).unwrap();
        let got: Vec<(String, String, Phase)> = seed(now)
            .iter()
            .map(|c| {
                let l = label(Lang::Id, c, now);
                (l.number, l.unit, l.phase)
            })
            .collect();
        let want = [
            ("12", "hari lagi", Phase::Ahead),
            ("5", "jam lagi", Phase::Ahead),
            ("Hari ini!", "tepat hari H", Phase::Today),
            ("3", "hari lewat", Phase::Past),
            ("20", "hari lagi", Phase::Ahead),
            ("7", "hari lagi", Phase::Ahead),
        ];
        let want: Vec<(String, String, Phase)> =
            want.iter().map(|(n, u, p)| (n.to_string(), u.to_string(), *p)).collect();
        assert_eq!(got, want);
    }

    /// The "Serah terima" card seeded at `now`: its date and what it reads at
    /// `later`.
    fn handover(now: NaiveDateTime, later: NaiveDateTime) -> (NaiveDate, (String, String, Phase)) {
        let c = seed(now).into_iter().find(|c| c.title == "Serah terima").unwrap();
        let l = label(Lang::Id, &c, later);
        (c.date, (l.number, l.unit, l.phase))
    }

    #[test]
    fn seed_handover_reads_five_hours() {
        let five = ("5".to_owned(), "jam lagi".to_owned(), Phase::Ahead);
        let day = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        // After 19:00 it falls on the next day.
        let night = day.and_hms_opt(21, 0, 0).unwrap();
        assert_eq!(handover(night, night), (day.succ_opt().unwrap(), five.clone()));
        // A start part-way through a second still reads 5, and so it stays
        // for a good while after.
        let odd = day.and_hms_milli_opt(10, 0, 0, 700).unwrap();
        assert_eq!(handover(odd, odd).1, five);
        let late = day.and_hms_milli_opt(10, 0, 59, 900).unwrap();
        assert_eq!(handover(late, late + TimeDelta::minutes(29)).1, five);
    }
}
