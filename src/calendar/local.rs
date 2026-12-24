//! Events kept on this PC, with no Google login: a local JSON file beside the
//! reminders. Dates and times are local wall-clock values, so 15:00 stays
//! 15:00 when the PC's time zone changes.

use chrono::{DateTime, Duration, Local, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;

use super::{CalEvent, EventDraft, EventTime, LOCAL_CALENDAR, Remind};
use crate::config::backup_path;
use crate::reminders::local_unix;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalEvent {
    pub id: String,
    #[serde(flatten)]
    pub draft: EventDraft,
    /// Local wall-clock time it still has to ring at; `None` once dismissed or never.
    #[serde(default)]
    pub ring: Option<NaiveDateTime>,
}

impl LocalEvent {
    /// `None` when its local time cannot be worked out.
    fn cal_event(&self) -> Option<CalEvent> {
        let d = &self.draft;
        let at = |time| {
            let utc = DateTime::from_timestamp(local_unix(d.date, time)?, 0)?;
            Some(EventTime::At(utc.with_timezone(&Local)))
        };
        let (start, end) = if d.all_day {
            (
                EventTime::AllDay(d.date),
                EventTime::AllDay(d.date.succ_opt()?),
            )
        } else {
            (at(d.start)?, at(d.end)?)
        };
        Some(CalEvent {
            id: self.id.clone(),
            calendar_id: LOCAL_CALENDAR.into(),
            title: d.title.clone(),
            start,
            end,
            description: d.description.clone(),
            color: None,
            editable: true,
        })
    }
}

/// When `d` rings, set at `now`: at its pill's moment, or at its start when
/// that moment has passed, or not at all when the start has passed too.
fn ring_for(d: &EventDraft, now: NaiveDateTime) -> Option<NaiveDateTime> {
    if !Remind::choices(d.all_day).contains(&d.remind) {
        return None;
    }
    let start = d.date.and_time(d.start);
    let hour = |h| NaiveTime::from_hms_opt(h, 0, 0);
    let moment = match d.remind {
        Remind::None => return None,
        Remind::AtStart => start,
        Remind::Min10 => start - Duration::minutes(10),
        Remind::Min30 => start - Duration::minutes(30),
        Remind::Hour1 => start - Duration::hours(1),
        Remind::Morning => d.date.and_time(hour(8)?),
        Remind::EveningBefore => d.date.pred_opt()?.and_time(hour(20)?),
    };
    if moment > now {
        Some(moment)
    } else {
        (!d.all_day && start > now).then_some(start)
    }
}

/// The events in a file read as `read`, and whether the file must be kept
/// aside: it exists but is unreadable or not an events list. A missing file
/// is simply empty.
fn load(read: io::Result<String>) -> (Vec<LocalEvent>, bool) {
    match read {
        Ok(text) => {
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            match serde_json::from_str(text) {
                Ok(items) => (items, false),
                Err(_) => (Vec::new(), true),
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (Vec::new(), false),
        Err(_) => (Vec::new(), true),
    }
}

/// The events of this PC. Every change is written at once.
pub struct LocalEvents {
    path: PathBuf,
    items: Vec<LocalEvent>,
    /// The file existed but could not be read or parsed. It is moved aside
    /// (`calendar-local.json.bak`) before the first save instead of being
    /// overwritten.
    keep_old: bool,
}

impl LocalEvents {
    /// A missing, unreadable or malformed file yields an empty store and is
    /// left untouched until the next save.
    pub fn open(path: PathBuf) -> Self {
        let (items, keep_old) = load(std::fs::read_to_string(&path));
        LocalEvents {
            path,
            items,
            keep_old,
        }
    }

    /// `%APPDATA%\Vale\calendar-local.json`, next to the config file.
    pub fn default_path() -> PathBuf {
        crate::config::path().with_file_name("calendar-local.json")
    }

    /// True while an existing file that could not be read or parsed waits to
    /// be moved aside by the next save.
    pub fn load_failed(&self) -> bool {
        self.keep_old
    }

    pub fn get(&self, id: &str) -> Option<&LocalEvent> {
        self.items.iter().find(|ev| ev.id == id)
    }

    /// Adds or edits, and writes the file. An unknown id becomes a new event.
    /// On error nothing changed.
    pub fn save_event(
        &mut self,
        id: Option<&str>,
        draft: EventDraft,
        now: NaiveDateTime,
    ) -> io::Result<String> {
        let mut items = self.items.clone();
        let id = match id.and_then(|id| items.iter_mut().find(|ev| ev.id == id)) {
            Some(ev) => {
                let when = |d: &EventDraft| (d.date, d.all_day, d.start, d.remind);
                // Only the text changed: a dismissed reminder must not ring again.
                if when(&ev.draft) != when(&draft) {
                    ev.ring = ring_for(&draft, now);
                }
                ev.draft = draft;
                ev.id.clone()
            }
            None => {
                let id = self.next_id(now);
                items.push(LocalEvent {
                    id: id.clone(),
                    ring: ring_for(&draft, now),
                    draft,
                });
                id
            }
        };
        self.write(&items)?;
        self.items = items;
        Ok(id)
    }

    /// False when `id` is unknown. On error nothing changed.
    pub fn delete(&mut self, id: &str) -> io::Result<bool> {
        if self.get(id).is_none() {
            return Ok(false);
        }
        let mut items = self.items.clone();
        items.retain(|ev| ev.id != id);
        self.write(&items)?;
        self.items = items;
        Ok(true)
    }

    /// The reminder was dismissed: `ring` goes. It stays gone for this run
    /// even if the write fails.
    pub fn dismiss(&mut self, id: &str) -> io::Result<()> {
        let Some(ev) = self.items.iter_mut().find(|ev| ev.id == id) else {
            return Ok(());
        };
        ev.ring = None;
        let items = self.items.clone();
        self.write(&items)
    }

    /// Ids whose `ring` is at or before `now`, earliest first.
    pub fn due(&self, now: NaiveDateTime) -> Vec<String> {
        let mut due: Vec<_> = self
            .items
            .iter()
            .filter_map(|ev| Some((ev.ring.filter(|&ring| ring <= now)?, &ev.id)))
            .collect();
        due.sort_by_key(|&(ring, _)| ring);
        due.into_iter().map(|(_, id)| id.clone()).collect()
    }

    /// Unix time of the earliest `ring` among events not in `skip`.
    pub fn next_ring(&self, skip: &[String]) -> Option<i64> {
        self.items
            .iter()
            .filter(|ev| !skip.contains(&ev.id))
            .filter_map(|ev| ev.ring)
            .filter_map(|ring| local_unix(ring.date(), ring.time()))
            .min()
    }

    /// Timed: its end has passed. All day: its date has passed. False for an
    /// unknown id.
    pub fn is_over(&self, id: &str, now: NaiveDateTime) -> bool {
        self.get(id).is_some_and(|ev| {
            let d = &ev.draft;
            if d.all_day {
                now.date() > d.date
            } else {
                now >= d.date.and_time(d.end)
            }
        })
    }

    /// Takes the PC events out of `events` and puts the current ones in.
    pub fn merge_into(&self, events: &mut Vec<CalEvent>) {
        events.retain(|ev| !ev.is_local());
        events.extend(self.items.iter().filter_map(LocalEvent::cal_event));
    }

    /// Writes `items` as pretty JSON. A file that could not be loaded is
    /// renamed to a backup first; if that fails, nothing is written.
    fn write(&mut self, items: &[LocalEvent]) -> io::Result<()> {
        let json = serde_json::to_string_pretty(items).map_err(io::Error::other)?;
        if self.keep_old {
            match std::fs::rename(&self.path, backup_path(&self.path)) {
                Ok(()) => {}
                // Gone meanwhile: nothing left to keep.
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        crate::cli::write_atomic(&self.path, &json)?;
        self.keep_old = false;
        Ok(())
    }

    /// `event-{unix seconds}-{n}`, skipping ids already present.
    fn next_id(&self, now: NaiveDateTime) -> String {
        let unix = local_unix(now.date(), now.time()).unwrap_or_default();
        let mut n = 0;
        loop {
            let id = format!("event-{unix}-{n}");
            if self.get(&id).is_none() {
                return id;
            }
            n += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, Timelike};
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn date(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
        date(d).and_hms_opt(h, m, 0).unwrap()
    }

    fn temp_dir() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "vale-local-events-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// An empty store in a fresh folder, and its file.
    fn store() -> (LocalEvents, PathBuf) {
        let path = temp_dir().join("calendar-local.json");
        (LocalEvents::open(path.clone()), path)
    }

    fn clean(path: &Path) {
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    fn timed(
        title: &str,
        d: u32,
        start: (u32, u32),
        end: (u32, u32),
        remind: Remind,
    ) -> EventDraft {
        let hm = |(h, m)| NaiveTime::from_hms_opt(h, m, 0).unwrap();
        EventDraft {
            title: title.into(),
            date: date(d),
            all_day: false,
            start: hm(start),
            end: hm(end),
            description: String::new(),
            remind,
        }
    }

    fn all_day(title: &str, d: u32, remind: Remind) -> EventDraft {
        EventDraft {
            all_day: true,
            ..timed(title, d, (9, 0), (10, 0), remind)
        }
    }

    fn merged(store: &LocalEvents) -> Vec<CalEvent> {
        let mut events = Vec::new();
        store.merge_into(&mut events);
        events
    }

    #[test]
    fn events_survive_a_reopen() {
        let (mut s, path) = store();
        let now = at(23, 8, 0);
        let service = EventDraft {
            description: "Bawa buku servis".into(),
            ..timed("Servis motor", 23, (16, 0), (17, 0), Remind::Min10)
        };
        let a = s.save_event(None, service.clone(), now).unwrap();
        let b = s
            .save_event(None, all_day("Libur", 26, Remind::Morning), now)
            .unwrap();
        assert_ne!(a, b);
        assert!(a.starts_with("event-") && b.starts_with("event-"), "{a} {b}");

        let again = LocalEvents::open(path.clone());
        assert!(!again.load_failed());
        assert_eq!(again.get(&a).unwrap().draft, service);
        for id in [&a, &b] {
            assert!(s.get(id).is_some());
            assert_eq!(again.get(id), s.get(id));
        }
        clean(&path);
    }

    #[test]
    fn a_missing_file_is_empty_and_not_a_failure() {
        let (s, path) = store();
        assert!(merged(&s).is_empty());
        assert!(!s.load_failed());
        assert!(!path.parent().unwrap().exists());
    }

    #[test]
    fn a_damaged_file_is_kept_aside() {
        let path = temp_dir().join("calendar-local.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"[{"id":"#).unwrap();
        let mut s = LocalEvents::open(path.clone());
        assert!(s.load_failed());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"[{"id":"#);

        s.save_event(None, all_day("Libur", 26, Remind::None), at(23, 8, 0))
            .unwrap();
        assert!(!s.load_failed());
        let bak = path.with_file_name("calendar-local.json.bak");
        assert_eq!(std::fs::read_to_string(bak).unwrap(), r#"[{"id":"#);
        let again = LocalEvents::open(path.clone());
        assert!(!again.load_failed());
        assert_eq!(merged(&again).len(), 1);
        clean(&path);
    }

    #[test]
    fn a_failed_write_changes_nothing() {
        let now = at(23, 8, 0);
        let dir = temp_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, "x").unwrap();
        let mut s = LocalEvents::open(blocker.join("calendar-local.json"));
        let draft = timed("Rapat", 23, (16, 0), (17, 0), Remind::Min10);
        assert!(s.save_event(None, draft.clone(), now).is_err());
        assert!(merged(&s).is_empty());
        let _ = std::fs::remove_dir_all(&dir);

        let (mut s, path) = store();
        let a = s.save_event(None, draft.clone(), now).unwrap();
        let folder = path.parent().unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        std::fs::write(folder, "x").unwrap();
        let renamed = EventDraft {
            title: "Rapat besar".into(),
            ..draft
        };
        assert!(s.save_event(Some(&a), renamed, now).is_err());
        assert_eq!(s.get(&a).unwrap().draft.title, "Rapat");
        assert!(s.delete(&a).is_err());
        assert_eq!(s.get(&a).unwrap().draft.title, "Rapat");
        let _ = std::fs::remove_file(folder);
    }

    #[test]
    fn merge_replaces_only_the_pc_events() {
        let (mut s, path) = store();
        let now = at(23, 8, 0);
        let t = s
            .save_event(None, timed("Servis", 23, (16, 0), (17, 0), Remind::None), now)
            .unwrap();
        let d = s
            .save_event(None, all_day("Libur", 26, Remind::None), now)
            .unwrap();
        let google = CalEvent {
            id: "g".into(),
            calendar_id: "primary".into(),
            title: "Google".into(),
            start: EventTime::AllDay(date(23)),
            end: EventTime::AllDay(date(24)),
            description: String::new(),
            color: Some(0x33_66_99),
            editable: false,
        };
        let mut events = vec![google.clone()];
        s.merge_into(&mut events);
        s.merge_into(&mut events);
        assert_eq!(events.len(), 3);
        assert_eq!(events[0], google);

        let ev = events.iter().find(|e| e.id == t).unwrap();
        assert!(ev.is_local() && ev.editable && ev.color.is_none());
        assert_eq!((ev.calendar_id.as_str(), ev.title.as_str()), (LOCAL_CALENDAR, "Servis"));
        let (EventTime::At(start), EventTime::At(end)) = (&ev.start, &ev.end) else {
            panic!("a timed event: {ev:?}");
        };
        assert_eq!(start.naive_local(), at(23, 16, 0));
        assert_eq!((end.date_naive(), end.hour(), end.minute()), (date(23), 17, 0));

        let ev = events.iter().find(|e| e.id == d).unwrap();
        assert!(ev.is_local() && ev.editable);
        assert_eq!(ev.start, EventTime::AllDay(date(26)));
        assert_eq!(ev.end, EventTime::AllDay(date(27)));

        assert!(s.delete(&t).unwrap());
        assert!(!s.delete(&t).unwrap(), "already gone");
        s.merge_into(&mut events);
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| e.id != t));
        assert_eq!(merged(&LocalEvents::open(path.clone())).len(), 1);
        clean(&path);
    }

    #[test]
    fn an_unknown_id_becomes_a_new_event() {
        let (mut s, path) = store();
        let id = s
            .save_event(
                Some("event-gone"),
                all_day("Libur", 26, Remind::None),
                at(23, 8, 0),
            )
            .unwrap();
        assert_ne!(id, "event-gone");
        assert!(s.get(&id).is_some());
        assert!(s.get("event-gone").is_none());
        clean(&path);
    }

    #[test]
    fn the_ring_follows_the_pill() {
        let (mut s, path) = store();
        let mut ring = |draft: EventDraft| {
            let id = s.save_event(None, draft, at(23, 8, 0)).unwrap();
            s.get(&id).unwrap().ring
        };
        for (remind, want) in [
            (Remind::None, None),
            (Remind::AtStart, Some(at(23, 16, 0))),
            (Remind::Min10, Some(at(23, 15, 50))),
            (Remind::Min30, Some(at(23, 15, 30))),
            (Remind::Hour1, Some(at(23, 15, 0))),
            (Remind::Morning, None),
        ] {
            let got = ring(timed("Servis", 23, (16, 0), (17, 0), remind));
            assert_eq!(got, want, "{remind:?}");
        }
        for (remind, want) in [
            (Remind::Morning, Some(at(26, 8, 0))),
            (Remind::EveningBefore, Some(at(25, 20, 0))),
            (Remind::Min10, None),
        ] {
            assert_eq!(ring(all_day("Libur", 26, remind)), want, "{remind:?}");
        }
        clean(&path);
    }

    #[test]
    fn a_reminder_set_too_late_rings_at_the_start_or_not_at_all() {
        let (mut s, path) = store();
        let mut ring = |draft: EventDraft, now| {
            let id = s.save_event(None, draft, now).unwrap();
            s.get(&id).unwrap().ring
        };
        let soon = timed("Servis", 23, (16, 0), (17, 0), Remind::Min10);
        assert_eq!(ring(soon.clone(), at(23, 15, 55)), Some(at(23, 16, 0)));
        assert_eq!(ring(soon, at(23, 16, 5)), None);
        assert_eq!(ring(all_day("Libur", 23, Remind::Morning), at(23, 9, 0)), None);
        clean(&path);
    }

    #[test]
    fn editing_only_the_text_keeps_the_reminder_as_it_was() {
        let (mut s, path) = store();
        let draft = timed("Servis", 23, (16, 0), (17, 0), Remind::Min10);
        let id = s.save_event(None, draft.clone(), at(23, 8, 0)).unwrap();
        let retitled = EventDraft {
            title: "Servis mobil".into(),
            ..draft.clone()
        };
        // After the pill's moment: a ring worked out again would be 16:00.
        s.save_event(Some(&id), retitled, at(23, 15, 52)).unwrap();
        assert_eq!(s.get(&id).unwrap().draft.title, "Servis mobil");
        assert_eq!(s.get(&id).unwrap().ring, Some(at(23, 15, 50)), "pending");

        s.dismiss(&id).unwrap();
        let renamed = EventDraft {
            title: "Servis motor".into(),
            ..draft
        };
        let same = s
            .save_event(Some(&id), renamed.clone(), at(23, 15, 52))
            .unwrap();
        assert_eq!(same, id);
        assert_eq!(s.get(&id).unwrap().draft.title, "Servis motor");
        assert_eq!(s.get(&id).unwrap().ring, None);

        let moved = timed("Servis motor", 23, (18, 0), (19, 0), Remind::Min10);
        let mut ring = |draft: &EventDraft| {
            s.save_event(Some(&id), draft.clone(), at(23, 15, 52)).unwrap();
            s.get(&id).unwrap().ring
        };
        assert_eq!(ring(&moved), Some(at(23, 17, 50)), "start");
        let mut changed = moved;
        changed.remind = Remind::Min30;
        assert_eq!(ring(&changed), Some(at(23, 17, 30)), "remind");
        changed.date = date(24);
        assert_eq!(ring(&changed), Some(at(24, 17, 30)), "date");
        changed.all_day = true;
        assert_eq!(ring(&changed), None, "all day");
        assert_eq!(merged(&s).len(), 1);
        clean(&path);
    }

    #[test]
    fn due_next_and_over() {
        let (mut s, path) = store();
        let now = at(23, 8, 0);
        let later = s
            .save_event(None, timed("A", 23, (16, 0), (17, 0), Remind::Min10), now)
            .unwrap();
        let first = s
            .save_event(None, timed("B", 23, (16, 0), (17, 0), Remind::Min30), now)
            .unwrap();
        let holiday = s
            .save_event(None, all_day("Libur", 26, Remind::None), now)
            .unwrap();
        assert!(s.due(at(23, 15, 29)).is_empty());
        assert_eq!(s.due(at(23, 15, 50)), [first.clone(), later.clone()]);

        let unix = |t: NaiveDateTime| local_unix(t.date(), t.time());
        assert_eq!(s.next_ring(&[]), unix(at(23, 15, 30)));
        let mut skip = vec![first.clone()];
        assert_eq!(s.next_ring(&skip), unix(at(23, 15, 50)));
        skip.push(later.clone());
        assert_eq!(s.next_ring(&skip), None);

        assert!(!s.is_over(&later, at(23, 16, 59)));
        assert!(s.is_over(&later, at(23, 17, 0)));
        assert!(!s.is_over(&holiday, at(26, 23, 59)));
        assert!(s.is_over(&holiday, at(27, 0, 0)));
        assert!(!s.is_over("event-gone", at(27, 0, 0)));

        s.dismiss(&first).unwrap();
        assert_eq!(s.due(at(23, 15, 50)), [later.clone()]);
        let again = LocalEvents::open(path.clone());
        assert_eq!(again.due(at(23, 15, 50)), [later]);
        clean(&path);
    }

    #[test]
    fn a_dismissal_that_cannot_be_written_still_holds_for_this_run() {
        let (mut s, path) = store();
        let draft = timed("A", 23, (16, 0), (17, 0), Remind::Min10);
        let id = s.save_event(None, draft, at(23, 8, 0)).unwrap();
        let folder = path.parent().unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        std::fs::write(folder, "x").unwrap();
        assert!(s.dismiss(&id).is_err());
        assert!(s.due(at(23, 15, 50)).is_empty());
        let _ = std::fs::remove_file(folder);
    }
}
