//! The island's side of the countdown cards (`crate::widgets::countdown`):
//! it owns the `CountdownStore` and the `CountdownHost`, applies what the user
//! does to a card or in its editor, makes a new card from the gallery's (+),
//! and puts a countdown's one notice on the island. A child of `app`, so it
//! works on `App` directly.
//!
//! Power: no timer of its own. The island's 1 s `TIMER_SYSTEM` tick hands the
//! labels to the host (a card is drawn only when its label changed), runs the
//! fullscreen check and finds the due notices. Every change is saved at once.

use std::time::Instant;

use chrono::{Local, NaiveDateTime};

use super::App;
use crate::i18n;
use crate::model::Event;
use crate::notch_monitor;
use crate::notes::Note;
use crate::widgets::countdown::can_add;
use crate::widgets::countdown::entry::Draft;
use crate::widgets::countdown::host::{CountdownEvent, CountdownHost, Ctx};
use crate::widgets::countdown::label::{self, Due, Label, notified_after_edit};
use crate::widgets::countdown::model::{Countdown, CountdownStore};
use crate::widgets::countdown::notice::notice;
use crate::widgets::countdown::pop::{self, PopResult};
use crate::widgets::place;
use crate::widgets::snap;
use crate::widgets::sticky::DipRect;

pub(super) struct CountdownState {
    store: CountdownStore,
    host: Option<CountdownHost>,
    /// Made by the (+) and not saved in its editor yet: Batal removes it.
    fresh: Option<String>,
}

impl CountdownState {
    /// `countdowns.json`; a missing or unreadable file starts empty.
    pub(super) fn open() -> Self {
        CountdownState {
            store: CountdownStore::open(CountdownStore::default_path()),
            host: None,
            fresh: None,
        }
    }
}

/// The sticky notes a card snaps to and a new card avoids: (monitor, rect).
/// A tucked note is only a tab, so it is left out; a rolled-up one counts at
/// its shown height.
fn notes_for_snap(notes: &[Note]) -> Vec<(String, DipRect)> {
    notes
        .iter()
        .filter_map(|n| n.sticky.as_ref())
        .filter(|s| s.tuck.is_none())
        .map(|s| {
            let h = crate::widgets::paint::shown_h(s.rect.h, s.rolled);
            (s.monitor.clone(), DipRect { h, ..s.rect })
        })
        .collect()
}

/// The countdowns whose notice is due now, and the ones missed on an earlier
/// day that are only marked.
fn tick_changes(cards: &[Countdown], now: NaiveDateTime) -> (Vec<String>, Vec<String>) {
    let (mut notify, mut silent) = (Vec::new(), Vec::new());
    for c in cards {
        match label::due(c, now) {
            Due::Notify => notify.push(c.id.clone()),
            Due::MarkSilently => silent.push(c.id.clone()),
            Due::NotYet => {}
        }
    }
    (notify, silent)
}

impl App {
    /// Startup: the cards come up, and a notice missed while the island was
    /// off shows when it is still its day (older ones are only marked).
    pub(super) fn countdown_start(&mut self) {
        if self.countdown.host.is_none() {
            self.countdown.host = Some(CountdownHost::new(self.hwnd));
        }
        // Kaca knows the solid fallback before the first card is measured.
        self.countdown_kaca_system(self.widgets_kaca_fallback());
        self.countdown_sync();
        self.countdown_tick();
    }

    /// Brings the cards to the store, the notes, the widget settings and the
    /// displays.
    pub(super) fn countdown_sync(&mut self) {
        let now = Local::now().naive_local();
        let lang = i18n::lang();
        let cards: Vec<(Countdown, Label)> = self
            .countdown
            .store
            .list()
            .iter()
            .map(|c| (c.clone(), label::label(lang, c, now)))
            .collect();
        let notes = notes_for_snap(self.notes.list());
        let animate = self.motion().moves() && self.animations;
        let Some(host) = self.countdown.host.as_mut() else {
            return;
        };
        host.sync(&Ctx {
            cards: &cards,
            notes: &notes,
            prefs: self.config.widgets,
            displays: &self.displays,
            lang,
            font: self.config.font,
            animate,
        });
    }

    /// The 1 s system tick: Kaca cards whose surroundings changed are
    /// measured (nothing at all without one).
    pub(super) fn countdown_kaca_tick(&mut self, now: Instant) {
        if let Some(host) = self.countdown.host.as_mut() {
            host.kaca_tick(now);
        }
    }

    /// Transparency, high contrast, battery saver or the wallpaper changed:
    /// Kaca cards follow the solid `fallback` and are measured again.
    pub(super) fn countdown_kaca_system(&mut self, fallback: bool) {
        if let Some(host) = self.countdown.host.as_mut() {
            host.kaca_system_changed(fallback);
        }
    }

    /// A display or DPI change: Kaca cards are measured again.
    pub(super) fn countdown_kaca_display(&mut self) {
        if let Some(host) = self.countdown.host.as_mut() {
            host.kaca_display_changed();
        }
    }

    /// The 1 s system tick: the labels, the fullscreen check, and the
    /// notices that came due. `notified` is saved before a notice shows, so
    /// a crash never shows it twice.
    pub(super) fn countdown_tick(&mut self) {
        let now = Local::now().naive_local();
        let lang = i18n::lang();
        if let Some(host) = self.countdown.host.as_mut() {
            let labels: Vec<(String, Label)> = self
                .countdown
                .store
                .list()
                .iter()
                .map(|c| (c.id.clone(), label::label(lang, c, now)))
                .collect();
            host.set_labels(&labels);
            host.fullscreen_tick(|hwnd| crate::sources::fullscreen::is_fullscreen(Some(hwnd)));
        }
        let (notify, silent) = tick_changes(self.countdown.store.list(), now);
        if notify.is_empty() && silent.is_empty() {
            return;
        }
        for id in notify.iter().chain(&silent) {
            self.countdown.store.update(id, |c| c.notified = true);
        }
        let _ = self.countdown.store.save();
        let notices: Vec<_> = notify
            .iter()
            .filter_map(|id| self.countdown.store.get(id))
            .map(|c| notice(lang, c))
            .collect();
        for n in notices {
            self.apply_now(Event::Notice(n));
        }
    }

    /// `WM_APP_COUNTDOWN`: what the user did to a card or in its editor.
    pub(super) fn countdown_events(&mut self) {
        if self.countdown_apply(true) {
            let _ = self.countdown.store.save();
            self.countdown_sync();
            self.sync_settings();
        }
    }

    /// Applies what the editor and the cards queued to the store (the queues
    /// are emptied). The editor's results come first: they happened before
    /// the card events that the same message carries. True when the store
    /// changed. `live` false while the island ends: the store only, no editor
    /// opened and no window touched.
    fn countdown_apply(&mut self, live: bool) -> bool {
        let results = pop::drain();
        let events = self.countdown.host.as_mut().map(|h| h.drain()).unwrap_or_default();
        let now = Local::now().naive_local();
        let mut changed = false;
        for r in results {
            let id = match r {
                PopResult::Saved { id, draft } => {
                    changed |= self.countdown.store.update(&id, |c| {
                        draft.apply_to(c);
                        c.notified = notified_after_edit(c, now);
                    });
                    if self.countdown.fresh.as_deref() == Some(id.as_str()) {
                        self.countdown.fresh = None;
                    }
                    id
                }
                PopResult::Cancelled { id } => {
                    if self.countdown.fresh.as_deref() == Some(id.as_str()) {
                        self.countdown.fresh = None;
                        changed |= self.countdown.store.remove(&id);
                    }
                    id
                }
            };
            if live && let Some(host) = self.countdown.host.as_mut() {
                host.lift(&id, false);
            }
        }
        for e in events {
            let store = &mut self.countdown.store;
            match e {
                CountdownEvent::Placed { id, monitor, x, y } => {
                    changed |= store.update(&id, |c| {
                        c.monitor = monitor;
                        c.x = x;
                        c.y = y;
                    });
                }
                CountdownEvent::Pinned { id, on } => changed |= store.update(&id, |c| c.pinned = on),
                CountdownEvent::Delete { id } => {
                    changed |= store.remove(&id);
                    if self.countdown.fresh.as_deref() == Some(id.as_str()) {
                        self.countdown.fresh = None;
                    }
                }
                CountdownEvent::Edit { id } => {
                    if live {
                        self.countdown_edit(&id);
                    }
                }
            }
        }
        changed
    }

    /// Opens the editor of card `id` beside it, the card lifted above windows
    /// while it is open.
    fn countdown_edit(&mut self, id: &str) {
        let Some(draft) = self.countdown.store.get(id).map(Draft::of) else {
            return;
        };
        let Some(host) = self.countdown.host.as_mut() else {
            return;
        };
        let Some(beside) = host.card_rect_px(id) else {
            return;
        };
        host.lift(id, true);
        pop::open(self.hwnd, id, beside, draft, i18n::lang(), self.config.font);
    }

    /// The gallery's (+): a card a week ahead, on the first free slot near the
    /// notch on the notch's monitor, with its editor open. Nothing at the cap.
    pub(super) fn countdown_add(&mut self) {
        // A Simpan still queued keeps its card; a card from an earlier (+)
        // that never got one goes, as Batal would take it.
        self.countdown_events();
        if let Some(old) = self.countdown.fresh.take()
            && self.countdown.store.remove(&old)
        {
            let _ = self.countdown.store.save();
            self.countdown_sync();
        }
        if !can_add(self.countdown.store.list().len()) {
            return;
        }
        let now = Local::now();
        let id = self.countdown.store.new_id(now.timestamp());
        let mut c = Countdown::fresh(id.clone(), now.date_naive());
        if let Some(i) = notch_monitor::resolve(&self.config.notch_monitor, &self.displays)
            && let Some(d) = self.displays.get(i)
        {
            let on_it = |monitor: &str| place::resolve(monitor, &self.displays).is_some_and(|(j, _)| j == i);
            // Notes and cards on that monitor are taken. `place_new` sizes
            // the slot for a note, larger than a card, so the card fits it.
            let taken: Vec<DipRect> = notes_for_snap(self.notes.list())
                .into_iter()
                .filter(|(m, _)| on_it(m))
                .map(|(_, r)| r)
                .chain(self.countdown.store.list().iter().filter(|k| on_it(&k.monitor)).map(Countdown::rect))
                .collect();
            let r = snap::place_new(&place::snap_area(d), &taken);
            c.monitor = d.path.clone();
            c.x = r.x;
            c.y = r.y;
        }
        // The widgets come back if they were hidden (saved and synced).
        self.widgets_reveal();
        if !self.countdown.store.add(c) {
            return;
        }
        self.countdown.fresh = Some(id.clone());
        let _ = self.countdown.store.save();
        self.countdown_sync();
        self.sync_settings();
        self.countdown_edit(&id);
    }

    /// How many countdowns there are, for Settings.
    pub(super) fn countdown_count(&self) -> usize {
        self.countdown.store.list().len()
    }

    /// `TaskbarCreated`: the desktop layer's owner is a new window.
    pub(super) fn countdown_taskbar(&mut self) {
        if let Some(host) = self.countdown.host.as_mut() {
            host.on_taskbar_created();
        }
    }

    /// The sticky notes moved, were resized or tucked: the cards snap to
    /// where they are now. Nothing is drawn.
    pub(super) fn countdown_notes(&mut self) {
        let notes = notes_for_snap(self.notes.list());
        if let Some(host) = self.countdown.host.as_mut() {
            host.set_notes(&notes);
        }
    }

    /// `WM_ENDSESSION` and `WM_DESTROY`: the editor closes as Batal, what it
    /// and the cards still have queued is kept, a card from the (+) that
    /// never got its Simpan goes, and the store is written.
    pub(super) fn countdown_flush(&mut self) {
        pop::close();
        let mut changed = self.countdown_apply(false);
        if let Some(id) = self.countdown.fresh.take() {
            changed |= self.countdown.store.remove(&id);
        }
        if changed {
            let _ = self.countdown.store.save();
        }
    }

    /// `WM_DESTROY`: the last save, then the windows go.
    pub(super) fn countdown_shutdown(&mut self) {
        self.countdown_flush();
        if let Some(mut host) = self.countdown.host.take() {
            host.shutdown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Days, NaiveDate, NaiveTime};

    use crate::widgets::sticky::{ROLLED_H, Sticky};
    use crate::widgets::tuck::Edge;

    fn note(id: &str, sticky: Option<Sticky>) -> Note {
        Note {
            id: id.into(),
            text: String::new(),
            updated: 0,
            sticky,
        }
    }

    #[test]
    fn notes_for_snap_skips_tucked_and_plain_notes() {
        let rect = DipRect::new(40.0, 60.0, 240.0, 208.0);
        let stuck = Sticky {
            monitor: r"\\?\DISPLAY#2".into(),
            rect,
            ..Sticky::default()
        };
        let tucked = Sticky {
            tuck: Some(Edge::Right),
            ..Sticky::default()
        };
        let rolled = Sticky {
            monitor: "B".into(),
            rect,
            rolled: true,
            ..Sticky::default()
        };
        let notes = [
            note("plain", None),
            note("stuck", Some(stuck)),
            note("tucked", Some(tucked)),
            note("rolled", Some(rolled)),
        ];
        // A rolled-up note takes only its shown height, as the notes snap to it.
        let shown = DipRect { h: ROLLED_H, ..rect };
        assert_eq!(
            notes_for_snap(&notes),
            vec![(r"\\?\DISPLAY#2".to_owned(), rect), ("B".to_owned(), shown)]
        );
    }

    #[test]
    fn tick_changes_splits_notify_and_silent() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let five = NaiveTime::from_hms_opt(17, 0, 0).unwrap();
        let now = today.and_time(five);
        let card = |id: &str, date: NaiveDate, notified: bool| Countdown {
            date,
            time: Some(five),
            notified,
            ..Countdown::fresh(id.into(), today)
        };
        let cards = [
            card("today", today, false),
            card("yesterday", today - Days::new(1), false),
            card("tomorrow", today + Days::new(1), false),
            card("done", today, true),
        ];
        assert_eq!(tick_changes(&cards, now), (vec!["today".to_owned()], vec!["yesterday".to_owned()]));
    }
}
