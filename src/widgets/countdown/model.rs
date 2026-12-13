//! A countdown's data, its lenient read and the store that keeps the list in
//! `%APPDATA%\Vale\countdowns.json`. A wrong field takes its default, a bad
//! entry is dropped and an unreadable file is moved aside on the first save,
//! so a hand-edited file never keeps Vale from starting.

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime};
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::io;
use std::path::PathBuf;

use crate::config::backup_path;
use crate::i18n::{Key, Lang, text};
use crate::widgets::countdown::{CARD_H, CARD_W, MAX_COUNTDOWNS, TITLE_MAX};
use crate::widgets::sticky::{DipRect, Paper};

#[derive(Clone, Debug, PartialEq)]
pub struct Countdown {
    pub id: String,
    /// Already clipped (`clip_title`); empty shows the default title.
    pub title: String,
    pub date: NaiveDate,
    /// None: the whole day counts.
    pub time: Option<NaiveTime>,
    pub paper: Paper,
    pub pinned: bool,
    /// The monitor's path and the card's top-left in dip, relative to its
    /// placement area, like a sticky note's rect.
    pub monitor: String,
    pub x: f32,
    pub y: f32,
    /// Its island notice was shown or skipped; never shown again.
    pub notified: bool,
}

impl Countdown {
    /// A new card: no title, a week from `today`, no time, Krem.
    pub fn fresh(id: String, today: NaiveDate) -> Countdown {
        Countdown {
            id,
            title: String::new(),
            date: today + Days::new(7),
            time: None,
            paper: Paper::Krem,
            pinned: false,
            monitor: String::new(),
            x: 0.0,
            y: 0.0,
            notified: false,
        }
    }

    /// The date at its time, or at 00:00.
    pub fn target(&self) -> NaiveDateTime {
        self.date.and_time(self.time.unwrap_or(NaiveTime::MIN))
    }

    pub fn rect(&self) -> DipRect {
        DipRect::new(self.x, self.y, CARD_W, CARD_H)
    }

    /// The title, or "Hitung mundur" when it is empty.
    pub fn shown_title(&self, lang: Lang) -> String {
        if self.title.trim().is_empty() {
            text(lang, Key::CountdownName).to_owned()
        } else {
            self.title.clone()
        }
    }
}

/// One line, trimmed and cut to `TITLE_MAX` characters, never inside one.
pub fn clip_title(s: &str) -> String {
    let breaks = |c: char| c.is_control() || c == '\u{2028}' || c == '\u{2029}';
    let line: String = s.chars().map(|c| if breaks(c) { ' ' } else { c }).collect();
    let cut: String = line.trim().chars().take(TITLE_MAX).collect();
    cut.trim_end().to_owned()
}

const DATE_FMT: &str = "%Y-%m-%d";
const TIME_FMT: &str = "%H:%M";

/// One entry, field by field. `None` without an id or a valid date.
fn lenient(v: &Value) -> Option<Countdown> {
    let map = v.as_object()?;
    let str_of = |key: &str| map.get(key).and_then(Value::as_str);
    let flag = |key: &str| map.get(key).and_then(Value::as_bool).unwrap_or(false);
    let number = |key: &str| {
        map.get(key)
            .and_then(Value::as_f64)
            .map(|n| n as f32)
            .filter(|n| n.is_finite())
            .unwrap_or(0.0)
    };
    let id = str_of("id").map(str::trim).filter(|s| !s.is_empty())?;
    let date = NaiveDate::parse_from_str(str_of("date")?, DATE_FMT).ok()?;
    Some(Countdown {
        id: id.to_owned(),
        title: clip_title(str_of("title").unwrap_or_default()),
        date,
        time: str_of("time").and_then(|t| NaiveTime::parse_from_str(t, TIME_FMT).ok()),
        paper: str_of("paper").and_then(Paper::from_name).unwrap_or_default(),
        pinned: flag("pinned"),
        monitor: str_of("monitor").unwrap_or_default().to_owned(),
        x: number("x"),
        y: number("y"),
        notified: flag("notified"),
    })
}

/// The countdowns of a file's text, the bad ones and a repeated id dropped,
/// at most `MAX_COUNTDOWNS`. `None` when it is not JSON or has no
/// `countdowns` list.
pub fn parse(json: &str) -> Option<Vec<Countdown>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let list = v.get("countdowns")?.as_array()?;
    let mut seen = HashSet::new();
    let kept = list.iter().filter_map(lenient).filter(|c| seen.insert(c.id.clone()));
    Some(kept.take(MAX_COUNTDOWNS).collect())
}

fn to_value(c: &Countdown) -> Value {
    let mut map = Map::new();
    map.insert("id".into(), json!(c.id));
    map.insert("title".into(), json!(c.title));
    map.insert("date".into(), json!(c.date.format(DATE_FMT).to_string()));
    if let Some(t) = c.time {
        map.insert("time".into(), json!(t.format(TIME_FMT).to_string()));
    }
    map.insert("paper".into(), json!(c.paper.name()));
    map.insert("pinned".into(), json!(c.pinned));
    map.insert("monitor".into(), json!(c.monitor));
    map.insert("x".into(), json!(c.x));
    map.insert("y".into(), json!(c.y));
    map.insert("notified".into(), json!(c.notified));
    Value::Object(map)
}

/// The countdowns kept in a local JSON file. Changes stay in memory until `save`.
pub struct CountdownStore {
    path: PathBuf,
    list: Vec<Countdown>,
    /// The file existed but could not be read or parsed. It is moved aside
    /// (`countdowns.json.bak`) before the first save instead of being overwritten.
    keep_old: bool,
}

impl CountdownStore {
    /// A missing, unreadable or malformed file yields an empty store; the
    /// file itself is left untouched until the next `save`.
    pub fn open(path: PathBuf) -> Self {
        let (list, keep_old) = match std::fs::read_to_string(&path) {
            Ok(s) => match parse(s.strip_prefix('\u{feff}').unwrap_or(&s)) {
                Some(list) => (list, false),
                None => (Vec::new(), true),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Vec::new(), false),
            Err(_) => (Vec::new(), true),
        };
        CountdownStore {
            path,
            list,
            keep_old,
        }
    }

    /// `%APPDATA%\Vale\countdowns.json`, next to the config file.
    pub fn default_path() -> PathBuf {
        crate::config::path().with_file_name("countdowns.json")
    }

    /// True while an existing file that could not be read or parsed waits to
    /// be moved aside by the next `save`.
    #[cfg(test)]
    pub fn load_failed(&self) -> bool {
        self.keep_old
    }

    pub fn list(&self) -> &[Countdown] {
        &self.list
    }

    pub fn get(&self, id: &str) -> Option<&Countdown> {
        self.list.iter().find(|c| c.id == id)
    }

    /// False, and nothing added, at `MAX_COUNTDOWNS`.
    pub fn add(&mut self, c: Countdown) -> bool {
        if self.list.len() >= MAX_COUNTDOWNS {
            return false;
        }
        self.list.push(c);
        true
    }

    /// Runs `f` on the countdown `id`; false when there is none.
    pub fn update(&mut self, id: &str, f: impl FnOnce(&mut Countdown)) -> bool {
        match self.list.iter_mut().find(|c| c.id == id) {
            Some(c) => {
                f(c);
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.list.len();
        self.list.retain(|c| c.id != id);
        self.list.len() != before
    }

    /// `c{now}-{n}` with the smallest `n` from 1 not taken in the store.
    pub fn new_id(&self, now: i64) -> String {
        (1..)
            .map(|n| format!("c{now}-{n}"))
            .find(|id| self.get(id).is_none())
            .unwrap_or_default()
    }

    /// Writes pretty JSON to a sibling `.tmp` file, then renames it over the
    /// real file so a crash mid-write never leaves a truncated store. A file
    /// that could not be loaded is renamed to a backup first; if that fails,
    /// nothing is written.
    pub fn save(&mut self) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if self.keep_old {
            match std::fs::rename(&self.path, backup_path(&self.path)) {
                Ok(()) => {}
                // Gone meanwhile: nothing left to keep.
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            self.keep_old = false;
        }
        let doc = json!({ "countdowns": self.list.iter().map(to_value).collect::<Vec<_>>() });
        let json = serde_json::to_string_pretty(&doc).map_err(io::Error::other)?;
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::countdown::MAX_COUNTDOWNS;
    use chrono::{NaiveDate, NaiveTime};
    use serde_json::json;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A fresh directory under the system temp dir; removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static SEQ: AtomicU32 = AtomicU32::new(0);
            let dir = std::env::temp_dir().join(format!(
                "vale-countdowns-{name}-{}-{}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn file(&self) -> PathBuf {
            self.0.join("countdowns.json")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn entry(id: &str) -> serde_json::Value {
        json!({ "id": id, "title": "Rilis", "date": "2026-12-23" })
    }

    #[test]
    fn fresh_is_a_week_ahead_in_krem() {
        let c = Countdown::fresh("c1-1".into(), day(2026, 12, 11));
        assert_eq!(c.date, day(2026, 12, 18));
        assert_eq!((c.title.as_str(), c.time, c.paper), ("", None, Paper::Krem));
        assert!(!c.pinned && !c.notified);
        assert_eq!(c.shown_title(Lang::Id), "Hitung mundur");
        assert_eq!(c.shown_title(Lang::En), "Countdown");
        assert_eq!(c.target(), day(2026, 12, 18).and_hms_opt(0, 0, 0).unwrap());
        let r = c.rect();
        assert_eq!((r.w, r.h), (200.0, 168.0));
    }

    #[test]
    fn clip_title_keeps_whole_chars() {
        let smiles = "😀".repeat(50);
        let clipped = clip_title(&smiles);
        assert_eq!(clipped.chars().count(), 40);
        assert!(clipped.chars().all(|c| c == '😀'));
        assert_eq!(clip_title("  Rilis  "), "Rilis");
        assert_eq!(clip_title(&"a".repeat(200)).len(), 40);
        // A cut never leaves a blank at the end, and a line break or tab
        // from a hand-edited file is a space: the card draws one line.
        assert_eq!(clip_title(&format!("{} bc", "a".repeat(39))), "a".repeat(39));
        assert_eq!(clip_title("Rilis\r\nVale\t6"), "Rilis  Vale 6");
        assert_eq!(clip_title("\u{1}Rilis\u{7f}"), "Rilis");
        assert_eq!(clip_title("Rilis\u{2028}Vale\u{2029}6"), "Rilis Vale 6");
        assert_eq!(clip_title("\u{2028}Rilis"), "Rilis");
    }

    #[test]
    fn parse_round_trip() {
        let tmp = TempDir::new("round-trip");
        let mut store = CountdownStore::open(tmp.file());
        assert!(!store.load_failed(), "a missing file is no failure");
        let timed = Countdown {
            id: "c1-1".into(),
            title: "Rilis Vale 6".into(),
            date: day(2026, 12, 23),
            time: NaiveTime::from_hms_opt(17, 0, 0),
            paper: Paper::Sage,
            pinned: true,
            monitor: r"\\?\DISPLAY#A".into(),
            x: 24.0,
            y: 48.5,
            notified: true,
        };
        let plain = Countdown {
            title: "Libur".into(),
            ..Countdown::fresh("c1-2".into(), day(2026, 12, 11))
        };
        assert!(store.add(timed.clone()));
        assert!(store.add(plain.clone()));
        store.save().unwrap();

        let reopened = CountdownStore::open(tmp.file());
        assert_eq!(reopened.list(), &[timed, plain][..]);
        let raw: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(tmp.file()).unwrap()).unwrap();
        let list = raw["countdowns"].as_array().unwrap();
        assert_eq!(list[0]["date"], "2026-12-23");
        assert_eq!(list[0]["time"], "17:00");
        assert_eq!(list[0]["paper"], "Sage");
        assert!(list[1].get("time").is_none(), "date-only has no time key");
    }

    #[test]
    fn parse_is_lenient() {
        let wrong = json!({ "countdowns": [{
            "id": "c1-1", "title": 5, "date": "2026-12-23", "time": "late",
            "paper": "Neon", "pinned": "yes", "monitor": 3, "x": "far", "y": null,
            "notified": 1
        }] });
        let list = parse(&wrong.to_string()).unwrap();
        assert_eq!(list.len(), 1);
        let c = &list[0];
        assert_eq!((c.title.as_str(), c.time, c.paper), ("", None, Paper::Krem));
        assert!(!c.pinned && !c.notified);
        assert_eq!((c.monitor.as_str(), c.x, c.y), ("", 0.0, 0.0));

        let dropped = json!({ "countdowns": [
            { "id": "c1-1", "date": "2026-02-30" },
            { "id": "c1-2", "date": 20261223 },
            { "date": "2026-12-23" },
            { "id": "", "date": "2026-12-23" },
            "not an object",
            entry("c1-3"),
        ] });
        let list = parse(&dropped.to_string()).unwrap();
        assert_eq!(list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["c1-3"]);

        let long = json!({ "countdowns": [{
            "id": "c1-1", "date": "2026-12-23", "title": "x".repeat(200)
        }] });
        assert_eq!(parse(&long.to_string()).unwrap()[0].title.len(), 40);

        // A repeated id would make one card's edit or delete hit another.
        let twice = json!({ "countdowns": [entry("c1-1"), entry("c1-2"), entry("c1-1")] });
        let list = parse(&twice.to_string()).unwrap();
        assert_eq!(list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["c1-1", "c1-2"]);

        let many: Vec<_> = (0..15).map(|i| entry(&format!("c1-{i}"))).collect();
        let list = parse(&json!({ "countdowns": many }).to_string()).unwrap();
        assert_eq!(list.len(), MAX_COUNTDOWNS);
        assert_eq!(list[9].id, "c1-9", "the first ten are kept");

        assert_eq!(parse("{not json"), None);
        assert_eq!(parse("[]"), None);
        assert_eq!(parse(r#"{"countdowns": 3}"#), None);
        assert_eq!(parse(r#"{"countdowns": []}"#), Some(vec![]));
    }

    #[test]
    fn unreadable_file_moves_to_bak() {
        let tmp = TempDir::new("bak");
        std::fs::write(tmp.file(), "{not json").unwrap();
        let mut store = CountdownStore::open(tmp.file());
        assert!(store.load_failed());
        assert!(store.list().is_empty());
        assert_eq!(std::fs::read_to_string(tmp.file()).unwrap(), "{not json");
        store.add(Countdown::fresh("c1-1".into(), day(2026, 12, 11)));
        store.save().unwrap();
        assert!(!store.load_failed(), "moved aside");
        let bak = tmp.0.join("countdowns.json.bak");
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "{not json");
        assert_eq!(CountdownStore::open(tmp.file()).list().len(), 1);
        // Only once: the next save just replaces the good file.
        store.save().unwrap();
        assert!(!tmp.0.join("countdowns.json.bak2").exists());
    }

    #[test]
    fn add_stops_at_ten() {
        let tmp = TempDir::new("cap");
        let mut store = CountdownStore::open(tmp.file());
        for i in 0..MAX_COUNTDOWNS {
            let id = store.new_id(7);
            assert!(store.add(Countdown::fresh(id, day(2026, 12, 11))), "card {i}");
        }
        assert!(!store.add(Countdown::fresh("c9-9".into(), day(2026, 12, 11))));
        assert_eq!(store.list().len(), MAX_COUNTDOWNS);

        let id = store.list()[3].id.clone();
        assert!(store.update(&id, |c| c.pinned = true));
        assert!(store.get(&id).unwrap().pinned);
        assert!(!store.update("nope", |c| c.pinned = true));
        assert!(store.remove(&id));
        assert!(!store.remove(&id));
        assert!(store.get(&id).is_none());
        assert!(store.add(Countdown::fresh("c9-9".into(), day(2026, 12, 11))));
    }

    #[test]
    fn new_id_is_unique() {
        let tmp = TempDir::new("ids");
        let mut store = CountdownStore::open(tmp.file());
        let a = store.new_id(1765400000);
        assert!(a.starts_with("c1765400000-"), "{a}");
        assert_eq!(store.new_id(1765400000), a, "nothing taken yet");
        store.add(Countdown::fresh(a.clone(), day(2026, 12, 11)));
        let b = store.new_id(1765400000);
        assert_ne!(a, b);
        store.add(Countdown::fresh(b.clone(), day(2026, 12, 11)));
        let c = store.new_id(1765400000);
        assert!(c != a && c != b, "{c}");
    }
}
