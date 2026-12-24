# Calendar events without a Google login: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Inside Orca, one Orca coding worker runs each task (AGENTS.md, "The Orca flow"). A worker without those skills: write the failing test, run it and see it fail, write the least code that makes it pass, run it again, commit; find the cause of a failure before changing code; paste the command output before saying it works.

**Goal:** Events can be made, edited, deleted and reminded about on this PC with no Google login, and show together with Google's when there is one.

**Architecture:** A `LocalEvents` store (`src/calendar/local.rs`) keeps the events in `calendar-local.json`. `App` owns it on the UI thread and adds its events, marked with the calendar id `vale-local`, to every `CalendarSnapshot` the Google sync thread sends, so the views need no second data source. The Google sync thread and its cache do not change. Reminders reuse the existing one-shot timer and the `NoticeKind::Reminder` notice.

**Tech Stack:** Rust 2024, `windows` 0.62, Direct2D, `chrono`, `serde_json`. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-23-local-calendar-events-design.md` (mockup: `docs/design/kalender-lokal.html`). Read both first.

## Global Constraints

- Windows 11 x64 only. `Cargo.toml` and `Cargo.lock` do not change.
- Run only the `cargo test --locked <filter>` commands named here, never the full suite (about 15 minutes). A filter with `::` picks a module, for example `cargo test --locked calendar::local`.
- Tests never touch `%APPDATA%`, the network or the real clipboard, and never show a window. Test files go in a fresh folder under `std::env::temp_dir()`, removed at the end (see `temp_dir()` in `src/calendar/sync.rs` tests).
- Never run `cargo fmt` (the repo is not rustfmt-clean); format new code by hand like the code around it.
- Never stop the user's running Vale (`vale.exe`). Never touch `%APPDATA%\Vale`.
- Every user-facing text comes from `src/i18n.rs`, Indonesian and English. No em dash characters anywhere.
- Comments: one short line that says why. Change only what the task needs.
- PC events are never sent to Google and are not in the settings export (`src/config_transfer.rs` does not change).
- No new timer, thread or poll.
- Commit at least once per task, style `feat(calendar): ...`, ending with `Co-Authored-By:` for the model that wrote it.

## Review Focus

1. A Google fetch lands right after a PC event was saved, or twice in a row: the event is there exactly once. Task 1, `merge_replaces_only_the_pc_events`.
2. The events file is damaged (half written, edited by hand): nothing is lost, the old file becomes `.bak` on the next save. Task 1, `a_damaged_file_is_kept_aside`.
3. The disk refuses the write: the calendar stays as it was and the editor says so. Task 1, `a_failed_write_changes_nothing`; Task 4 answers the editor.
4. The title is corrected after "Selesai" was pressed: the reminder does not ring a second time. Task 1, `editing_only_the_text_keeps_the_reminder_as_it_was`.
5. A crowded day without a login (100 events): "+ Tambah acara", the Google link and "+N lagi" never overlap. Task 2, `the_google_link_shares_the_add_row`.

## Order

- **Task 1** first.
- **Task 2** and **Task 3** need Task 1 only and touch different files: run them in parallel.
- **Task 4** needs Tasks 1 and 3 merged. It may run while Task 2 is still open.

| Task | Files | Needs |
|---|---|---|
| 1 Data, store, texts | `src/calendar/mod.rs`, `src/calendar/local.rs` (new), `src/calendar/api.rs` (test helper), `src/i18n.rs`, `src/ui/editor.rs` (constructors only) | nothing |
| 2 Calendar page | `src/ui/panel_layout.rs`, `src/ui/render_panel.rs`, `src/ui/demo.rs` | 1 |
| 3 Editor | `src/ui/editor_layout.rs`, `src/ui/editor.rs`, `src/app.rs` (only to keep it compiling) | 1 |
| 4 App wiring | `src/app.rs` | 1, 3 |

---

### Task 1: Data types, the store, and every new text

**Files:**
- Modify: `src/calendar/mod.rs` (`EventDraft` line 70, `draft_from`, `new_draft`, `CalEvent`)
- Create: `src/calendar/local.rs`
- Modify: `src/i18n.rs` (keys near lines 143-190, 212, 428, 1687; one helper near `save_failed_because`, line 3447)
- Modify, only to compile: the `EventDraft { .. }` literals in `src/calendar/api.rs:493`, `src/ui/editor.rs:287, 2915, 2950, 3154, 3380` (those without a `..` base) get `remind: Remind::None`

**Interfaces:**
- Consumes: `cli::write_atomic(path: &Path, text: &str) -> io::Result<()>` (`src/cli.rs:492`), `config::path()`, `config::backup_path(&Path) -> PathBuf` (`src/config.rs:1218`), `reminders::local_unix(NaiveDate, NaiveTime) -> Option<i64>`.
- Produces in `crate::calendar`:

```rust
pub const LOCAL_CALENDAR: &str = "vale-local";

/// When a PC event reminds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Remind { #[default] None, AtStart, Min10, Min30, Hour1, Morning, EveningBefore }

impl Remind {
    /// The pills, in order. Timed: None, AtStart, Min10, Min30, Hour1. All day: None, Morning, EveningBefore.
    pub fn choices(all_day: bool) -> &'static [Remind];
    /// The pill a new event starts on: Min10 when timed, None when all day.
    pub fn first_pick(all_day: bool) -> Remind;
}

// EventDraft: derive Serialize, Deserialize too, and a last field:
//     #[serde(default)]
//     pub remind: Remind,

impl CalEvent { pub fn is_local(&self) -> bool }  // calendar_id == LOCAL_CALENDAR

/// Google is in play, so PC events carry their icon.
pub fn marks_local(status: CalStatus, events: &[CalEvent]) -> bool;
```

- Produces in `crate::calendar::local`:

```rust
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalEvent {
    pub id: String,
    #[serde(flatten)]
    pub draft: EventDraft,
    /// Local wall-clock time it still has to ring at; `None` once dismissed or never.
    #[serde(default)]
    pub ring: Option<NaiveDateTime>,
}

impl LocalEvents {
    pub fn open(path: PathBuf) -> Self;
    pub fn default_path() -> PathBuf;            // calendar-local.json beside the config
    pub fn load_failed(&self) -> bool;
    pub fn get(&self, id: &str) -> Option<&LocalEvent>;
    /// Adds or edits, and writes the file. An unknown id becomes a new event. On error nothing changed.
    pub fn save_event(&mut self, id: Option<&str>, draft: EventDraft, now: NaiveDateTime) -> io::Result<String>;
    /// False when `id` is unknown. On error nothing changed.
    pub fn delete(&mut self, id: &str) -> io::Result<bool>;
    /// The reminder was dismissed: `ring` goes. It stays gone for this run even if the write fails.
    pub fn dismiss(&mut self, id: &str) -> io::Result<()>;
    /// Ids whose `ring` is at or before `now`, earliest first.
    pub fn due(&self, now: NaiveDateTime) -> Vec<String>;
    /// Unix time of the earliest `ring` among events not in `skip`.
    pub fn next_ring(&self, skip: &[String]) -> Option<i64>;
    /// Timed: its end has passed. All day: its date has passed. False for an unknown id.
    pub fn is_over(&self, id: &str, now: NaiveDateTime) -> bool;
    /// Takes the PC events out of `events` and puts the current ones in.
    pub fn merge_into(&self, events: &mut Vec<CalEvent>);
}
```

- Produces in `crate::i18n`: `pub fn event_starts(lang: Lang, when: &str) -> String` ("Mulai {when}" / "Starts {when}") and these keys:

| Key | Indonesian | English |
|---|---|---|
| `PlaceThisPc` | PC ini | This PC |
| `PlaceGoogle` | Google | Google |
| `RemindNone` | Tidak | None |
| `RemindAtStart` | Saat mulai | At start |
| `RemindMin10` | 10 mnt | 10 min |
| `RemindMin30` | 30 mnt | 30 min |
| `RemindHour1` | 1 jam | 1 hour |
| `RemindMorning` | Hari itu 08.00 | That day 08:00 |
| `RemindEveningBefore` | Sehari sebelumnya 20.00 | Day before 20:00 |
| `ReasonDisk` | cek disk | check the disk |
| `LocalEventsSaveFailed` | Gagal simpan acara di PC | Couldn't save the events on this PC |
| `LocalEventsUnreadable` | calendar-local.json tidak terbaca | Can't read calendar-local.json |
| `LocalEventsUnreadableBody` | Disimpan sebagai calendar-local.json.bak saat menyimpan berikutnya | Will be saved as calendar-local.json.bak on the next save |

  Changed texts: `ReconnectGoogle` Indonesian becomes "Masuk Google lagi" (English stays "Reconnect Google"); `TipPageCalendar` becomes "Acara per hari, minggu, atau bulan, dari PC ini dan Google Calendar." / "Your events by day, week or month, from this PC and Google Calendar."

- [ ] **Step 1: Write the failing tests**

In `src/calendar/mod.rs` tests (use the `event`, `date`, `local` helpers there):

```rust
#[test]
fn the_pc_icon_shows_only_when_google_is_in_play() {
    let mut pc = event("a", EventTime::AllDay(date(2026, 12, 23)), EventTime::AllDay(date(2026, 12, 24)));
    pc.calendar_id = LOCAL_CALENDAR.into();
    let google = event("b", pc.start.clone(), pc.end.clone());
    assert!(pc.is_local() && !google.is_local());
    for s in [CalStatus::Ok, CalStatus::Offline, CalStatus::Reconnect] {
        assert!(marks_local(s, &[pc.clone()]), "{s:?}");
    }
    for s in [CalStatus::NotConfigured, CalStatus::NeedsLogin] {
        assert!(!marks_local(s, &[pc.clone()]), "{s:?}");
        assert!(marks_local(s, &[pc.clone(), google.clone()]), "cached Google events, {s:?}");
    }
}

#[test]
fn a_new_event_starts_on_the_ten_minute_reminder() {
    assert_eq!(new_draft(date(2026, 12, 23)).remind, Remind::Min10);
    assert_eq!(Remind::first_pick(true), Remind::None);
    assert_eq!(Remind::choices(false).len(), 5);
    assert_eq!(Remind::choices(true), [Remind::None, Remind::Morning, Remind::EveningBefore]);
}
```

In `src/calendar/local.rs` tests, with helpers `at(d, h, m) -> NaiveDateTime` (December 2026), `store() -> (LocalEvents, PathBuf)` in a fresh temp folder, and `timed(title, d, (h, m), (h, m), remind) -> EventDraft` / `all_day(title, d, remind) -> EventDraft`:

```rust
#[test]
fn events_survive_a_reopen() {
    // Save a timed event with notes "Bawa buku servis" and an all-day one; open the path again.
    // Assert: `get` gives equal LocalEvents for both ids, and the ids differ and start with "event-".
}

#[test]
fn a_missing_file_is_empty_and_not_a_failure() {
    // open(<no such file>): merge_into adds nothing, load_failed() is false, no folder was made.
}

#[test]
fn a_damaged_file_is_kept_aside() {
    // Write `[{"id":` to the file. load_failed() is true; the file is unchanged after open.
    // After save_event: load_failed() is false, "<file>.bak" holds the old text, a reopen gives one event.
}

#[test]
fn a_failed_write_changes_nothing() {
    // Path "<temp>/blocker/calendar-local.json" where "<temp>/blocker" is a file, not a folder.
    // save_event is Err and merge_into adds nothing.
    // With a good store holding event A, then its folder replaced by a file of the same name:
    // save_event(Some(A), changed title) and delete(A) are Err and get(A) still has the old title.
}

#[test]
fn merge_replaces_only_the_pc_events() {
    // events = [one Google event]; store with a timed (16.00-17.00 on the 23rd) and an all-day (26th) event.
    // merge_into twice: 3 events, the Google one first and unchanged.
    // The timed one: is_local, editable, color None, start EventTime::At 16.00 local, end 17.00.
    // The all-day one: AllDay(26) to AllDay(27).
    // After delete of the timed one, merge_into leaves 2.
}

#[test]
fn an_unknown_id_becomes_a_new_event() {
    // save_event(Some("event-gone"), ..) gives a fresh id, and get(that id) is Some.
}

#[test]
fn the_ring_follows_the_pill() {
    // now = 23rd 08.00, event 23rd 16.00-17.00:
    // None -> None, AtStart -> 16.00, Min10 -> 15.50, Min30 -> 15.30, Hour1 -> 15.00.
    // All day on the 26th: Morning -> 26th 08.00, EveningBefore -> 25th 20.00.
    // A pill of the other kind (Morning on a timed event, Min10 on an all-day one) -> None.
}

#[test]
fn a_reminder_set_too_late_rings_at_the_start_or_not_at_all() {
    // now 15.55, event 16.00, Min10 -> ring 16.00. now 16.05 -> None.
    // All day today, Morning, now 09.00 -> None.
}

#[test]
fn editing_only_the_text_keeps_the_reminder_as_it_was() {
    // Min10 event at 16.00, dismissed at 15.51 (ring None). Save with a new title at 15.52: ring stays None.
    // Move it to 18.00: ring 17.50.
}

#[test]
fn due_next_and_over() {
    // Two events ringing 15.50 and 15.30. due(15.29) = []; due(15.50) = [the 15.30 one, the 15.50 one].
    // next_ring(&[]) = local_unix(23rd, 15.30); with that id skipped, 15.50; with both skipped, None.
    // is_over: 16.00-17.00 is false at 16.59, true at 17.00; an all-day one on the 26th is false at
    // 26th 23.59, true at 27th 00.00; an unknown id is false.
    // dismiss on the first: due(15.50) holds only the second, also after a reopen.
}
```

Each comment block above is the exact content of that test: write every line of it as asserts. In `src/i18n.rs` add `event_starts(lang, "15.00")` to the list in `no_formatted_text_leaks_the_other_language` and a test `local_event_texts` asserting `event_starts(Lang::Id, "15.00") == "Mulai 15.00"`, `event_starts(Lang::En, "15:00") == "Starts 15:00"` and `text(Lang::Id, Key::ReconnectGoogle) == "Masuk Google lagi"`.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --locked calendar::`
Expected: does not compile (`LOCAL_CALENDAR`, `Remind`, `local` not found).

- [ ] **Step 3: Implement**

Add `pub mod local;` to `src/calendar/mod.rs` and write the types and functions with the signatures above. Decisions:
- `draft_from` sets `remind: Remind::None`; `new_draft` sets `Remind::first_pick(false)`. `api.rs` bodies ignore the field.
- The file is a pretty JSON array of `LocalEvent`. Reading follows `load` in `src/reminders.rs:98` (BOM stripped, missing file is empty, anything else unreadable sets `keep_old`). Writing: when `keep_old`, first rename the file to `config::backup_path(&path)` (a missing file is fine), then `cli::write_atomic`.
- Ids: `event-<unix seconds of now>-<n>`, counting `n` up past ids already present (see `next_id` in `src/reminders.rs:331`).
- `save_event` and `delete` change a copy of the list, write it, and only then keep it.
- `ring` on save: if an existing event's date, all-day flag, start and `remind` are unchanged, keep its `ring`. Otherwise take the pill's moment if it is after `now`; else, for a timed event with a pill other than None, its start if that is after `now`; else `None`.
- To `CalEvent`: turn a wall time into `DateTime<Local>` through `reminders::local_unix`; an event whose time cannot be worked out is left out of the merge, not dropped from the file.
- Until Task 4 the compiler warns that parts of `local.rs` are unused. Leave the warnings; do not add `allow`.

- [ ] **Step 4: Run the tests and see them pass**

Run: `cargo test --locked calendar::` then `cargo test --locked i18n::`
Expected: all pass.

- [ ] **Step 5: Commit** `feat(calendar): store for events on this PC`

---

### Task 2: The calendar page: the Google link and the PC icon

**Files:**
- Modify: `src/ui/panel_layout.rs`: constants 1199-1205, `Stack` and `stack` 1612-1665, `calendar_layout` 1700-1862, `day_timeline` 1882-2085, tests 7008-7040
- Modify: `src/ui/render_panel.rs`: `paint_calendar`, `paint_month`, `paint_week`, `paint_day`, `paint_add` (4789-5140)
- Modify: `src/ui/demo.rs`: `demo_calendar` (5407) and the scene snapshot (3509)

**Interfaces:**
- Consumes (Task 1): `calendar::marks_local(status, &events) -> bool`, `CalEvent::is_local()`, `calendar::LOCAL_CALENDAR`; `Icon::Monitor` (exists); `Key::ConnectGoogle`, `Key::ReconnectGoogle`.
- Produces: no name another task uses. `CalendarLayout.connect: Option<Rect>` keeps its name and its `Hit::CalConnect`; it is now the link's rect.

- [ ] **Step 1: Write the failing layout tests**

In `src/ui/panel_layout.rs` tests replace `connect_button_26_high_in_every_view` with:

```rust
#[test]
fn the_google_link_shares_the_add_row() {
    for style in [Style::Notch, Style::Pill] {
        let s = shape_for(style, ShapeKind::Panel);
        for n in [0, 1, 100] {
            let events = many_events(n, oct25());
            for view in [CalView::Day, CalView::Week, CalView::Month] {
                let lay = |status| calendar_layout(s, view, oct25(), oct25(), &events, &status, 0, false);
                let out = lay(CalStatus::NeedsLogin);
                let c = out.connect.expect("link");
                assert_eq!((c.y, c.h), (out.add.y, out.add.h), "{view:?} {n}");
                assert!(c.x >= out.add.right() + 8.0 && c.right() <= right(s), "{view:?} {n}");
                assert!(c.w >= 120.0, "room for the label, {view:?}");
                if let Some((_, more)) = out.more && view == CalView::Day {
                    assert!(more.x >= c.right() + 8.0 && more.right() <= right(s), "{n}");
                }
                // The events get the room the big button took.
                assert_eq!(out.rows, lay(CalStatus::Ok).rows, "{view:?} {n}");
            }
        }
    }
}
```

`many_events` makes all-day events; add a second loop over a day of 100 timed events built with the tests' `timed` helper, day view only, with the same `connect` / `more` asserts.

- [ ] **Step 2: Run and see it fail**

Run: `cargo test --locked panel_layout::tests::the_google_link`
Expected: FAIL (the button is 26 high and above the rows).

- [ ] **Step 3: Implement the layout**

- `ADD_W` 130 becomes 96. New `LINK_W = 132.0`, `LINK_GAP = 8.0`; the link's rect is `(add.right() + LINK_GAP, add.y, LINK_W, ADD_H)`, in the month view cut at the list's right edge. `CONNECT_W`, `CONNECT_H`, `CONNECT_GAP` go, and the doc comment of `CalendarLayout.connect` says it is the link beside "+ Tambah acara".
- `stack` and `day_timeline` no longer reserve room for the button. In the day view "+N lagi" starts 12 right of the link when there is one, else 12 right of `add`, as today.
- If "+ Tambah acara" with its icon does not fit 96 (Step 5 measures it), raise `ADD_W` and lower `LINK_W` by the same amount.

- [ ] **Step 4: Run the layout tests**

Run: `cargo test --locked panel_layout::`
Expected: all pass. Tests that pinned the old button's place are updated to the new row; any other failing test means a mistake in the layout.

- [ ] **Step 5: Write the failing painting tests**

In `src/ui/render_panel.rs` tests (or beside `painted` in `src/ui/render.rs` tests, where `renderer()` and `painted()` live):

```rust
#[test]
fn the_add_row_labels_fit() {
    // For Lang::Id and Lang::En, with renderer(): text_width in fonts.eleven of
    //   Key::AddEvent + 20 (its icon)  <= ADD_W
    //   Key::ConnectGoogle and Key::ReconnectGoogle  <= LINK_W
}

#[test]
fn a_pc_event_carries_the_icon_only_beside_google() {
    // One timed event today, month page, everything else equal (start from the calendar frame in
    // populated_panel_cases()). Paint it with calendar_id "a" and with LOCAL_CALENDAR.
    // Status Ok: the two pictures differ (the icon). Status NeedsLogin with only that event: for
    // LOCAL_CALENDAR, mark_rect of its row has no ink; with status Ok it has some.
}
```

Make `ADD_W` and `LINK_W` `pub(super)` for the first test. For the second, put the icon's place into `fn mark_rect(text_right: f32, row: Rect) -> Rect` (11 x 11, 5 right of the time text, never past the row's right edge).

Run: `cargo test --locked a_pc_event_carries` and `cargo test --locked the_add_row_labels`
Expected: FAIL.

- [ ] **Step 6: Paint**

- `paint_calendar` computes `let mark = marks_local(snap.status, events);` once and hands it to the three views. An event gets the icon when `mark && ev.is_local()`.
- The icon: `icon_colored(Icon::Monitor, rect, 11.0, p.secondary, 1.0, None)`. Month: after the time text. Week timed chip: after the time, 9 dip. Week all-day chip, day block and day all-day band: at the right end inside the padding, and the text area ends 4 before it.
- `paint_add`: the link in `fonts.eleven`, `p.secondary`, left aligned in its rect, with a 1 dip line in `p.dot_off` as wide as the text under it. No accent fill any more.

- [ ] **Step 7: Demo data**

`demo_calendar` gets two PC events (`calendar_id: LOCAL_CALENDAR`, `color: None`): "Servis motor" today 16.00 to 17.00 and "Arisan keluarga" all day `day(3)`. In the scene snapshot, a scene with status `NeedsLogin` keeps only the `is_local()` events.

- [ ] **Step 8: Run and commit**

Run: `cargo test --locked panel_layout::`, `cargo test --locked render_panel::`, `cargo test --locked populated` and `cargo test --locked demo::`
Expected: all pass.
Commit: `feat(calendar): Google link on the add row, icon on PC events`

---

### Task 3: The event editor: where to save, reminder, delete

**Files:**
- Modify: `src/ui/editor_layout.rs` (`Item` 162, `Labels` 281, `Spec` 299, `Layout` 318, `layout` event branch 435-500 and footer 585-612, tests)
- Modify: `src/ui/editor.rs` (`EditorKind::Event`, `EditorResult`, `EventState`, `Mode::Event`, `compute_layout`, painting 1624-1680 and 1836-1890, `activate` 2070, `run_demo` 2809, tests)
- Modify: `src/app.rs`, only to compile: `choose_place: false` in both `EditorKind::Event` literals of `event_editor_kind` (11352), `..` in its test pattern (15646), and an empty `EditorResult::EventDeleted { .. } => {}` arm in `on_editor_result` (4478). Task 4 fills these in.

**Interfaces:**
- Consumes (Task 1): `Remind` with `choices` and `first_pick`, `EventDraft.remind`, `LOCAL_CALENDAR`, keys `PlaceThisPc`, `PlaceGoogle`, `Remind*`; `Key::SavedOnThisComputer` (exists); `Icon::Bell`, `Icon::Download` (exist).
- Produces:

```rust
// EditorKind::Event gains a last field:
//     /// A new event may go to Google or to this PC: the editor shows the two segments.
//     choose_place: bool,
// `calendar_id: Some(LOCAL_CALENDAR)` is a PC event, new or existing; a new one with `None` goes to Google.
// EditorResult gains:
EventDeleted { id: String },     // a last result, like ReminderDeleted

// editor_layout:
pub enum Place { Pc, Google }    // Clone, Copy, Debug, PartialEq, Eq
// Item gains Remind(Remind) and Place(Place)
// Labels gains: remind: &'a [&'a str]  (empty: no reminder row), places: Option<[&'a str; 2]>
// Layout gains: place_track: Option<Rect>
```

- [ ] **Step 1: Write the failing layout tests** in `src/ui/editor_layout.rs`

The test helper `spec(form)` sets `delete: form != Form::Event`, `remind: &[]`, `places: None`, so today's tests keep their numbers (the event editor stays 400 x 361).

```rust
const REMIND: [&str; 5] = ["Tidak", "Saat mulai", "10 mnt", "30 mnt", "1 jam"];
const REMIND_DAY: [&str; 3] = ["Tidak", "Hari itu 08.00", "Sehari sebelumnya 20.00"];

#[test]
fn a_pc_event_has_a_reminder_row_and_delete() {
    // Spec { delete: true, labels: Labels { remind: &REMIND, ..labels() }, ..spec(Form::Event) }: check() passes.
    // The five Item::Remind pills follow Item::EndChip and come before Item::Notes in focus_order(), in
    // Remind::choices(false) order; all sit between the time row and the notes box; a Bell icon is on their row.
    // Item::Delete is at x == PAD_X and is as wide as the reminder's; the dot is right of it, the status right
    // of the dot and left of Cancel.
    // all_day: true with REMIND_DAY: three pills in Remind::choices(true) order, and check() passes.
}

#[test]
fn a_new_event_can_choose_its_place() {
    // places: Some(["PC ini", "Google"]), remind: &REMIND: check() passes; Place(Pc) then Place(Google) come after
    // the reminder pills and before Notes, inside place_track, with a Download icon on the row.
    // With remind: &[] the window is one row (PILL_H + GAP) shorter when the pills fit one line.
    // With places: None place_track is None and no Item::Place is there.
}
```

Add `("place", l.place_track)` to the list in `check`.

- [ ] **Step 2: Run and see them fail**: `cargo test --locked editor_layout::`. Expected: does not compile.

- [ ] **Step 3: Implement the layout**

In the event branch, after the time row (or the pills when all day) and before the notes: the reminder pills, sized and wrapped like the quick-time pills (`PILL_H`, `PILL_GAP`, `PILL_PAD`), then the place segments, sized like the repeat segments (`SEG_H`, `SEG_PAD`, `SEG_TEXT_PAD`); `GAP` after each row. Pills are `Remind::choices(spec.all_day)` zipped with `labels.remind`. The footer places Delete for an event too when `spec.delete`, with the reminder's narrow width, and the dot and status start after it.

Run: `cargo test --locked editor_layout::`. Expected: all pass.

- [ ] **Step 4: Write the failing editor tests** in `src/ui/editor.rs`

`event_mode` gets `choose_place: false`; `ev(..)` gets `remind: Remind::None`. Add `pc_mode(event_id: Option<&str>, choose_place: bool, ev: EventState) -> Mode` with `calendar_id: Some(LOCAL_CALENDAR.into())`.

```rust
#[test]
fn a_pc_event_saves_with_its_reminder() {
    // pc_mode(None, false, ev(false, 10.00, 11.00) with remind Min30).event_save("Servis motor", "")
    // == Some(Ok(EventSave { event_id: None, calendar_id: Some("vale-local"), draft with remind Min30 }))
}

#[test]
fn the_all_day_toggle_resets_the_reminder() {
    // EventState with Min30: toggle_all_day() -> all_day, remind None; again -> timed, remind Min10.
}

#[test]
fn choosing_a_place_switches_where_it_saves() {
    // Mode::Event new, calendar_id None, choose_place true:
    // set_place(Place::Pc): event_save carries Some("vale-local"); set_place(Place::Google): None again.
    // On a mode with choose_place false, set_place changes nothing.
}

#[test]
fn rows_and_delete_follow_the_kind_of_event() {
    // event_rows(&mode) -> (reminder: bool, places: bool, delete: bool):
    // existing PC event (true, false, true); new PC event without a choice (true, false, false);
    // new with a choice on Google (false, true, false); the same on PC (true, true, false);
    // existing Google event (false, false, false); read-only (false, false, false).
}

#[test]
fn the_footer_says_where_a_pc_event_lives() {
    // account_label(Lang::Id, Some(LOCAL_CALENDAR)) == "Disimpan di komputer ini"; Lang::En "Saved on this computer".
}

#[test]
fn deleting_an_event_closes_the_editor() {
    // EditorResult::EventDeleted { id: "e".into() }.closes_editor()
}
```

- [ ] **Step 5: Run and see them fail**: `cargo test --locked ui::editor::`. Expected: does not compile.

- [ ] **Step 6: Implement**

- `EventState` gets `remind: Remind`, carried from and to the draft, and `fn toggle_all_day(&mut self)`. `Mode` gets `fn set_place(&mut self, p: Place)`. `fn event_rows(mode: &Mode) -> (bool, bool, bool)` feeds `compute_layout`; label texts come from the `Remind*` and `Place*` keys in `choices` order.
- `activate`: `Item::Remind(r)` sets it, `Item::Place(p)` calls `set_place`, both then `after_change()` and `Next::Refresh` (the row count may change); `Item::AllDay` calls `toggle_all_day`; `Item::Delete` on an event with an id finishes with `EventDeleted`.
- Painting: the on pill is `selection` with accent text, the on segment is accent, as the date pills and the repeat segments are today. Those three loops hold the same drawing code; move it into two private functions (`draw_pill`, `draw_segment`) and use them for the old and the new rows. Delete on an event is drawn as on a reminder.
- The doc comments on `EditorKind::Event`, `account_label` and the module head say what is true now.
- `run_demo`: `event-local` (an existing PC event, Min30) and `event-choose` (new, `choose_place: true`), also in its doc comment.

- [ ] **Step 7: Run and commit**

Run: `cargo test --locked ui::editor` and `cargo test --locked event_editor_is_read_only`
Expected: all pass.
Commit: `feat(calendar): reminder, place and delete in the event editor`

---

### Task 4: The app: save, show, delete, remind

**Files:**
- Modify: `src/app.rs`: construction 633-670, `apply` 1871, `Effect::OpenEventEditor` 3166, `Effect::ReminderDone` 3275, `fire_reminders` 3297, `arm_reminders` 3325, `settle_reminders` 3345, `on_editor_result` 4478, `event_editor_kind` 11352, `reminders_unreadable_notice` 11475, tests 15631-15710

**Interfaces:**
- Consumes (Task 1): all of `calendar::local::LocalEvents`, `calendar::LOCAL_CALENDAR`, `i18n::event_starts`, keys `ReasonDisk`, `LocalEventsSaveFailed`, `LocalEventsUnreadable`, `LocalEventsUnreadableBody`. (Task 3): `EditorKind::Event { choose_place, .. }`, `EditorResult::EventDeleted { id }`. Existing: `post_status(reply, Result<(), String>)`, `i18n::save_failed_because`, `reminder_wait_ms`, `NoticeKind::Reminder { id }`.
- Produces (private to `app`):

```rust
fn event_editor_kind(events: &[CalEvent], local: &LocalEvents, status: CalStatus,
                     event_id: Option<&str>, date: NaiveDate) -> Option<EditorKind>;
fn event_notice(ev: &LocalEvent, now: NaiveDateTime, startup: bool) -> Notice;
fn local_events_unreadable_notice(local: &LocalEvents) -> Option<Notice>;
fn earliest(a: Option<i64>, b: Option<i64>) -> Option<i64>;
```

- [ ] **Step 1: Write the failing tests**

Extend `event_editor_is_read_only_unless_editable` for the new parameters (an empty `LocalEvents` in a temp folder, `CalStatus::Ok`); a new event with status `Ok` is still `(None, None, date(27), false)`. Add:

```rust
#[test]
fn a_new_event_goes_where_the_login_allows() {
    // New event: Ok and Offline -> calendar_id None, choose_place true.
    // NotConfigured, NeedsLogin, Reconnect -> calendar_id Some("vale-local"), choose_place false.
    // In all five the draft's remind is Min10.
}

#[test]
fn a_pc_event_opens_with_its_stored_reminder() {
    // Store an event with Min30, merge it into an empty list, open it by id with status NeedsLogin:
    // event_id Some(id), calendar_id Some("vale-local"), draft == the stored draft, read_only false, choose_place false.
}

#[test]
fn event_notice_on_time_late_and_on_another_day() {
    // Event "Servis motor" on the 27th 15.00-16.00, ring 14.50 (dates of this module are October 2026).
    // now 27th 14.50, startup false: title "Servis motor", body "Mulai 15.00", source "Kalender",
    //   key "event-remind-<id>", kind NoticeKind::Reminder { id }.
    // now 27th 14.55 (over REMINDER_LATE_SECS): "Terlewat · Mulai 15.00". startup true: the same.
    // now 26th 20.00, ring 26th 20.00: "Mulai 27 Okt 15.00".
    // All day on the 27th: on the 27th "Seharian", on the 26th "Seharian · 27 Okt".
    // English: "Starts 15:00", "Missed · Starts 15:00".
}

#[test]
fn unreadable_pc_events_are_announced() {
    // As unreadable_reminders_file_is_announced, title "calendar-local.json tidak terbaca".
}

#[test]
fn the_timer_takes_the_earlier_of_both() {
    // earliest: (None, None) None; (Some(5), None) Some(5); (None, Some(7)) Some(7); (Some(9), Some(7)) Some(7).
}
```

- [ ] **Step 2: Run and see them fail**: `cargo test --locked app::tests::a_new_event_goes`. Expected: does not compile.

- [ ] **Step 3: Implement**

- `App` gets `local_events: LocalEvents`, opened from `LocalEvents::default_path()` beside `reminders`; its events are merged into the first empty snapshot too. At startup the unreadable notice is raised beside the reminders' one.
- `Event::Calendar(mut snapshot)`: `self.local_events.merge_into(&mut snapshot.events)` before it is kept.
- `EventSave` with `calendar_id == Some(LOCAL_CALENDAR)`: `save_event(event_id, draft, Local::now().naive_local())`; on Ok merge into `self.calendar.events`, `settle_reminders(now)`, `post_status(reply, Ok(()))`; on Err `post_status(reply, Err(save_failed_because(lang, tr(Key::ReasonDisk))))`, and a message nobody took becomes `save_failed_notice`. Every other `EventSave` goes to the sync thread exactly as today.
- `EventDeleted { id }`: `delete`, then merge and `settle_reminders`; on Err the notice `island_notice("calendar-local", tr(Key::LocalEventsSaveFailed), &error.to_string())`.
- Reminders: ids of PC events ("event-...") share `reminder_fired` with reminder ids ("r...").
  - `fire_reminders`: after the reminders, for each id in `local_events.due(now)` not in `reminder_fired`: when `is_over`, `dismiss` it without a notice; else push it, raise `event_notice`, and ring once for everything together.
  - `arm_reminders`: waits for `earliest(next_due(&pending), local_events.next_ring(&self.reminder_fired))`.
  - `settle_reminders`: "still due" is both stores' due ids.
  - `Effect::ReminderDone(id)`: when `local_events.get(&id)` is Some, `dismiss` it (Err: the same `LocalEventsSaveFailed` notice); else as today.
- `event_editor_kind`: an event id found in `local` uses its stored draft; status `Ok` or `Offline` means a usable Google login.

- [ ] **Step 4: Run the tests and see them pass**

Run: `cargo test --locked event_`, `cargo test --locked reminder`, `cargo test --locked unreadable`, `cargo test --locked the_timer_takes`, `cargo test --locked a_new_event_goes`, `cargo test --locked a_pc_event_opens`
Expected: all pass, and the build has no "never used" warning from `src/calendar/local.rs`.

- [ ] **Step 5: Commit** `feat(calendar): make, edit, delete and remind about events on this PC`

---

## After the last task

- Whole-branch review, then the project's finish steps (AGENTS.md steps 4 to 6): merge into `main`, memory note (`docs/memory/local-calendar-events.md`, linked from the index and from `studio-calendar-day-view`), README (the Calendar row and the "Calendar from Google" caption), push, cleanup.
- By hand, by the owner: add, edit and delete an event without a login and after a restart; one reminder ringing live and "Selesai"; a real Google login beside PC events, saving once to each place; the look at their DPI.
