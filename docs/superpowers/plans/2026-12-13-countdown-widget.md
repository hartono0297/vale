# Countdown widget ("Hitung mundur") Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Inside Orca, Orca coding workers run the tasks instead (AGENTS.md, "The Orca flow").

**Goal:** A second desktop widget: cards that count down to a date the owner picks ("12 hari lagi"), with an editor popover, one island notice on arrival, and a "Hitung mundur" card in Settings -> Widget -> Galeri.

**Architecture:** A new `src/widgets/countdown/` module: pure data, store and label rules; its own small layered-window host (modelled on `widgets/list_win.rs` and `widgets/remind_pop.rs`, reusing `snap`, `place`, `prefs` and `sticky::tones`) so `widgets/host.rs` stays untouched; an editor popover; and `src/app_countdown.rs` for the island's side. The island's existing 1 s `TIMER_SYSTEM` tick drives labels and the notice: no new timer.

**Tech Stack:** Rust 2024, `windows` 0.62 (Win32 layered windows, Direct2D, DirectWrite), `chrono`, `serde_json`.

**Spec:** `docs/superpowers/specs/2026-12-11-countdown-widget-design.md` (read it first; this plan argues from it).

## Global Constraints

- Windows 11 x64 only; build `cargo build --release --locked`, tests `cargo test --locked`.
- Coding workers run only focused filters (`cargo test --locked <filter>`), never the full ~15 min suite.
- Never run `cargo fmt` on the repo ([[repo-not-rustfmt-clean]]); format new code by hand in the house style.
- No new timer id and no repeating work at idle; `app::tests::timer_ids_never_collide` stays unchanged.
- No new config key; data lives in `%APPDATA%\Vale\countdowns.json`.
- `widgets/host.rs` (sticky notes) is not modified.
- Every user-facing string goes through `i18n.rs` with Indonesian and English (`keys!` macro: `Name => "id", "en";`).
- `MAX_COUNTDOWNS` = 10, card 200 x 168 dip, title at most 40 characters, default title "Hitung mundur" / "Countdown", new card date = today + 7 days, no time, `Paper::Krem`.
- Date-only countdowns notify at 09:00 on the target day; timed ones at their time.
- Tests that open windows never show them on screen ([[test-spawns-no-window]]).
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. The clock jumps (sleep across the target, `WM_TIMECHANGE`, clock moved back): a notice shows at most once and the label is right on the next tick. Pinned by T1 `due_*` tests (moved-back clock with `notified` true; missed target a day later).
2. A card's monitor is unplugged or changes DPI: the card shows on the primary, clamped, and its saved place is not rewritten. Pinned by T3 `card_place_falls_back_without_rewrite`.
3. A title with emoji, an IME composition, or 200 pasted characters: cut at 40 characters on a char boundary, drawn with an ellipsis. Pinned by T1 `clip_title_keeps_whole_chars`.
4. A corrupt or hand-edited `countdowns.json` (wrong types, 15 entries, bad dates): Vale starts, keeps the good entries, a broken file goes to `.bak` before the first save. Pinned by T1 `parse_*` and `unreadable_file_moves_to_bak`.
5. Stepping dates in the editor at month ends and leap days (31 Jan -> Feb, 29 Feb -> next year): the day clamps, never panics. Pinned by T4 `entry_*` tests.

## Task order and dependencies

| Task | Depends on | Runs in parallel with |
|---|---|---|
| T1 Model, store, labels, strings | none | none |
| T2 Island notice kind | T1 | T3, T4, T5 |
| T3 Card painting and window host | T1 | T2, T4, T5 |
| T4 Editor popover | T1 | T2, T3, T5 |
| T5 Settings gallery card | T1 | T2, T3, T4 |
| T6 Island side and wiring | T2, T3, T4, T5 | T7 |
| T7 `--demo-countdown` | T3, T4 | T6 |

Files touched per task are disjoint except where noted (T5 and T6 both touch `app.rs`, T6 after T5).

---

### Task 1: Model, store, label rules and every string

**Files:**
- Create: `src/widgets/countdown/mod.rs`, `src/widgets/countdown/model.rs`, `src/widgets/countdown/label.rs`
- Modify: `src/widgets/mod.rs` (add `pub mod countdown;`), `src/i18n.rs` (a new "Countdown" block of keys after the widget keys near `GroupWidgetsGallery`)

**Interfaces:**
- Consumes: `widgets::sticky::{Paper, DipRect}`, `i18n::{editor_date, time_hm, Lang, Key, text}`, `notes::NotesStore` save pattern (tmp + rename, `.bak` on unreadable).
- Produces (`crate::widgets::countdown`):
  - `mod.rs`: `pub const MAX_COUNTDOWNS: usize = 10; pub const CARD_W: f32 = 200.0; pub const CARD_H: f32 = 168.0; pub const TITLE_MAX: usize = 40; pub const WM_APP_COUNTDOWN: u32 = WM_APP + 103;` (verify 103 is unused with a grep first), `pub fn can_add(n: usize) -> bool`.
  - `model.rs`:
    ```rust
    #[derive(Clone, Debug, PartialEq)]
    pub struct Countdown {
        pub id: String, pub title: String, pub date: NaiveDate,
        pub time: Option<NaiveTime>, pub paper: Paper, pub pinned: bool,
        pub monitor: String, pub x: f32, pub y: f32, pub notified: bool,
    }
    impl Countdown {
        pub fn fresh(id: String, today: NaiveDate) -> Countdown; // title "", date today+7, no time, Krem
        pub fn target(&self) -> NaiveDateTime;                  // date at time, or 00:00
        pub fn rect(&self) -> DipRect;                          // x, y, CARD_W, CARD_H
        pub fn shown_title(&self, lang: Lang) -> String;        // title, or the default when empty
    }
    pub fn clip_title(s: &str) -> String;                       // trim, first TITLE_MAX chars
    pub fn parse(json: &str) -> Option<Vec<Countdown>>;        // None: not JSON / no array
    pub struct CountdownStore { /* path, list, keep_old */ }
    impl CountdownStore {
        pub fn open(path: PathBuf) -> Self; pub fn default_path() -> PathBuf; // config dir / countdowns.json
        pub fn load_failed(&self) -> bool; pub fn list(&self) -> &[Countdown];
        pub fn get(&self, id: &str) -> Option<&Countdown>;
        pub fn add(&mut self, c: Countdown) -> bool;            // false at MAX_COUNTDOWNS
        pub fn update(&mut self, id: &str, f: impl FnOnce(&mut Countdown)) -> bool;
        pub fn remove(&mut self, id: &str) -> bool;
        pub fn new_id(&self, now: i64) -> String;               // "c{now}-{n}", unique in the store
        pub fn save(&mut self) -> io::Result<()>;
    }
    ```
    JSON shape exactly as the spec's Data section (`date` "YYYY-MM-DD", `time` "HH:MM" absent when none, `paper` by `Paper` name).
  - `label.rs`:
    ```rust
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Phase { Ahead, Today, Past }
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Label { pub number: String, pub unit: String, pub footer: String, pub phase: Phase }
    pub fn label(lang: Lang, c: &Countdown, now: NaiveDateTime) -> Label;
    pub fn notice_at(c: &Countdown) -> NaiveDateTime;          // time, or date at 09:00
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Due { NotYet, Notify, MarkSilently }
    pub fn due(c: &Countdown, now: NaiveDateTime) -> Due;
    pub fn notified_after_edit(c: &Countdown, now: NaiveDateTime) -> bool; // notice_at(c) <= now
    pub fn notice_body(lang: Lang, c: &Countdown) -> String;   // "Hari ini!" or "Sekarang · 17.00"
    pub fn on_desktop(lang: Lang, n: usize) -> String;         // reuse sticky::on_desktop_label's wording
    ```
  - i18n keys (ID, EN): `CountdownName` (Hitung mundur, Countdown), `CountdownDayAhead` (hari lagi, day to go), `CountdownDaysAhead` (hari lagi, days to go), `CountdownHourAhead` (jam lagi, hour to go), `CountdownHoursAhead` (jam lagi, hours to go), `CountdownMinuteAhead` (menit lagi, minute to go), `CountdownMinutesAhead` (menit lagi, minutes to go), `CountdownToday` (Hari ini!, Today!), `CountdownTheDay` (tepat hari H, it's the day), `CountdownArrived` (sudah tiba, it's time), `CountdownDayPast` (hari lewat, day ago), `CountdownDaysPast` (hari lewat, days ago), `CountdownEnded` (Selesai, Ended), `CountdownTodayAt` (Hari ini, Today), `CountdownTomorrowAt` (Besok, Tomorrow), `CountdownNow` (Sekarang, Now), `CountdownEdit` (Ubah..., Edit...), `CountdownPin` (Sematkan di atas jendela, Keep above windows), `CountdownDelete` (Hapus, Delete), `CountdownDeleteArmed` (Klik lagi untuk hapus, Click again to delete), `CountdownTitle` (Judul, Title), `CountdownDate` (Tanggal, Date), `CountdownDay` (Tanggal, Day), `CountdownMonth` (Bulan, Month), `CountdownYear` (Tahun, Year), `CountdownUseTime` (Pakai jam, Set a time), `CountdownHour` (Jam, Hour), `CountdownMinute` (Menit, Minute), `CountdownColour` (Warna, Colour), `CountdownMax` (Maksimal 10, 10 at most), `CountdownNew` (Hitung mundur baru, New countdown). Reuse existing Batal / Simpan keys for the buttons.

Label rules (copy of the spec table; `days` = `(c.date - now.date()).num_days()`, `left` = `c.target() - now`):

| Case | number | unit | footer (ID example) |
|---|---|---|---|
| no time, days > 0 | days | Day(s)Ahead | `editor_date(date)` "Rab, 23 Des 2026" |
| no time, days == 0 | CountdownToday | CountdownTheDay | `editor_date(date)` |
| time, left >= 24 h | days | Day(s)Ahead | "Rab, 23 Des 2026 · 17.00" |
| time, 1 h <= left < 24 h | left whole hours, rounded down | Hour(s)Ahead | "Hari ini, 17.00" / "Besok, 09.00" |
| time, 0 < left < 1 h | left minutes, rounded up | Minute(s)Ahead | "Hari ini, 17.00" |
| time, left <= 0, days == 0 | CountdownToday | CountdownArrived | "Hari ini, 17.00" |
| days < 0 | -days | Day(s)Past | "Selesai Sel, 8 Des 2026" |

Phase is `Ahead`, `Today`, `Past` for the three groups. Singular unit when the number is 1 (English only differs).

Due rule: `notified` -> `NotYet`; `now < notice_at` -> `NotYet`; `now.date() == c.date` -> `Notify`; else `MarkSilently`.

- [ ] **Step 1: Write the failing tests** in `label.rs` and `model.rs` `#[cfg(test)]` modules. Use `now = 2026-12-11 10:00` unless said.
  - `label_date_only_days_ahead`: 2026-12-23 no time -> `("12", "hari lagi", "Rab, 23 Des 2026", Ahead)` in Id; `("12", "days to go", "Wed, 23 Dec 2026", Ahead)` in En. (Check the weekday with chrono when writing it.)
  - `label_one_day_is_singular_in_english`: 2026-12-12 -> En unit "day to go".
  - `label_date_only_today`: 2026-12-11 -> number "Hari ini!", unit "tepat hari H", `Today`.
  - `label_timed_over_a_day`: 2026-12-13 09:00 (47 h) -> "2", "hari lagi", footer ends " · 09.00".
  - `label_timed_hours`: 2026-12-11 17:00 at 11:20 -> "5", "jam lagi", "Hari ini, 17.00"; 2026-12-12 09:00 at 20:00 -> "13", footer "Besok, 09.00".
  - `label_timed_minutes_round_up`: 17:00 at 16:59:30 -> "1", "menit lagi"; at 16:20 -> "40".
  - `label_timed_arrived_same_day`: 17:00 at 17:00:00 and at 23:59 -> "Hari ini!", "sudah tiba", `Today`.
  - `label_past`: 2026-12-08 -> "3", "hari lewat", "Selesai Sel, 8 Des 2026", `Past`; timed 2026-12-10 23:30 at 2026-12-11 00:10 -> "1", `Past`.
  - `label_across_month_and_year`: now 2026-12-31 22:00, target 2027-01-01 no time -> "1"; target 2027-03-01 from 2027-02-28 -> "1".
  - `due_date_only_waits_for_nine`: 2026-12-11 no time at 08:59 -> `NotYet`; at 09:00 -> `Notify`; at 23:59 -> `Notify`.
  - `due_timed`: 17:00 at 16:59 -> `NotYet`; at 17:00 -> `Notify`.
  - `due_missed_day_is_silent`: target 2026-12-10 at now 2026-12-11 10:00 -> `MarkSilently`.
  - `due_never_twice`: `notified = true`, any now (also a now moved back before the target) -> `NotYet`.
  - `notified_after_edit_rules`: edited to tomorrow -> false; edited to today with no time at 15:00 -> true; edited to today 18:00 at 15:00 -> false.
  - `notice_body_texts`: no time -> "Hari ini!" / "Today!"; 17:00 -> "Sekarang · 17.00" / "Now · 17:00".
  - `clip_title_keeps_whole_chars`: 50 "😀" -> 40 chars, valid; "  Rilis  " -> "Rilis"; 200 ASCII -> 40.
  - `parse_round_trip`: a store with one timed and one date-only countdown saves and reopens equal; the date-only JSON has no `time` key.
  - `parse_is_lenient`: a wrong-type field takes its default (`pinned: "yes"` -> false, unknown paper -> Krem); an entry without a valid `date` or `id` is dropped; 15 valid entries keep the first 10.
  - `unreadable_file_moves_to_bak`: `"{not json"` on disk -> `load_failed()` true, empty list, the first `save()` leaves `countdowns.json.bak` with the old bytes.
  - `add_stops_at_ten` and `new_id_is_unique`.

- [ ] **Step 2: Run them to see them fail**
  Run: `cargo test --locked countdown::`
  Expected: compile errors / FAIL (module missing).

- [ ] **Step 3: Implement** `mod.rs`, `model.rs`, `label.rs` and the i18n keys to the interfaces above. Lenient read mirrors `sticky::lenient` (per field). Save mirrors `NotesStore::save` (create dir, `.bak` once when the file was unreadable, write `.tmp`, rename).

- [ ] **Step 4: Run them to see them pass**
  Run: `cargo test --locked countdown::` and `cargo test --locked i18n::`
  Expected: PASS (the i18n tests check both languages for every key).

- [ ] **Step 5: Commit** `feat(countdown): data, store and label rules`

---

### Task 2: The island notice

**Files:**
- Create: `src/widgets/countdown/notice.rs` (add `pub mod notice;` in `countdown/mod.rs`)
- Modify: `src/model.rs` (`NoticeKind`), `src/state.rs` (the queue grouping near the `CleanDone` arm ~line 720 and any exhaustive match), `src/ui/geometry.rs` (badge, ~line 1567), `src/ui/robot.rs` (sort, ~line 2132), `src/ui/demo.rs` (a `countdown` notice scene next to `sticky-reminder`)

**Interfaces:**
- Consumes: T1 `Countdown`, `label::notice_body`, `Key::CountdownName`.
- Produces: `NoticeKind::Countdown { id: String }`; `pub fn notice(lang: Lang, c: &Countdown) -> Notice` with `key: format!("vale-countdown-{id}")`, `source: CountdownName`, `title: c.shown_title(lang)`, `body: notice_body(lang, c)`.

Behaviour: an ordinary timed notice (default duration), closable (it is not in `notice_kind_closable`'s exclusion list), no action (`notice_has_action` false: a click dismisses), not sticky. Badge with the robot off: `tint(p.accent, Icon::Timer)`. Robot: the happy face, the same way `CleanDone` gets it.

- [ ] **Step 1: Write the failing tests**
  - `countdown::notice::tests::notice_fields`: a timed countdown "Rilis" 17:00 -> key "vale-countdown-<id>", title "Rilis", body "Sekarang · 17.00", kind `Countdown { id }`; empty title -> "Hitung mundur".
  - `state::tests::countdown_notice_is_closable_and_times_out`: apply `Event::Notice(..)` of that kind; `notice_kind_closable` true; after its duration it is gone (follow an existing CleanDone timing test).
  - `ui::geometry::tests::countdown_badge_is_timer`: the badge icon is `Icon::Timer`.

- [ ] **Step 2: Run to fail**: `cargo test --locked countdown::notice` and `cargo test --locked countdown_` — FAIL.
- [ ] **Step 3: Implement** the variant and every match the compiler asks for, the constructor, the badge, the robot sort and the demo scene (`--demo` notice name `countdown`).
- [ ] **Step 4: Run to pass**: the same filters plus `cargo test --locked ui::demo` — PASS.
- [ ] **Step 5: Commit** `feat(countdown): island notice`

---

### Task 3: Card painting and the window host

**Files:**
- Create: `src/widgets/countdown/paint.rs`, `src/widgets/countdown/host.rs` (add both to `countdown/mod.rs`)
- Read for patterns (do not modify): `src/widgets/list_win.rs` (class, Canvas on the shared `Gfx`, thread-local state), `src/widgets/host.rs` (`apply_z`, `z_place`, `WM_WINDOWPOSCHANGING`, drag + `snap_move`, fullscreen tick, two-click delete menu), `src/widgets/place.rs`, `src/widgets/snap.rs`

**Interfaces:**
- Consumes: T1 `Countdown`, `Label`, `Phase`, `CARD_W/H`, `WM_APP_COUNTDOWN`, i18n menu keys; `sticky::tones`, `prefs::WidgetPrefs`, `place::{resolve, area_px, to_px, to_dip, snap_area, scale_of, path_to_save}`, `snap::snap_move`, `notch_monitor::Display`.
- Produces:
  ```rust
  // paint.rs
  pub struct CardLayout { pub header: DipRect, pub dots: DipRect, pub number: DipRect, pub unit: DipRect, pub footer: DipRect }
  pub fn layout() -> CardLayout;                 // in card dip, 200 x 168
  pub fn number_size(phase: Phase) -> f32;       // 48.0, Today 34.0
  pub fn unit_tone(t: &Tones, phase: Phase) -> u32; // Ahead: body, Today: title (semibold), Past: secondary
  pub fn number_tone(t: &Tones, phase: Phase) -> u32; // Past: secondary, else title
  pub fn draw(rt, gfx, c: &Countdown, l: &Label, tones: &Tones, font: UiFont, dots_alpha: f32, scale: f32);
  // host.rs
  #[derive(Clone, Debug, PartialEq)]
  pub enum CountdownEvent { Placed { id: String, monitor: String, x: f32, y: f32 }, Pinned { id: String, on: bool }, Edit { id: String }, Delete { id: String } }
  pub struct Ctx<'a> { pub cards: &'a [(Countdown, Label)], pub notes: &'a [(String, DipRect)], pub prefs: WidgetPrefs, pub displays: &'a [Display], pub lang: Lang, pub font: UiFont, pub animate: bool }
  pub fn card_place(c: &Countdown, displays: &[Display]) -> Option<(usize, Rect, bool)>; // display, px rect, fallback
  pub struct CountdownHost { .. }
  impl CountdownHost {
      pub fn new(owner: HWND) -> CountdownHost;
      pub fn sync(&mut self, ctx: &Ctx);              // create/move/restyle/show/hide, z-order
      pub fn set_labels(&mut self, labels: &[(String, Label)]); // redraw only cards whose label changed
      pub fn drain(&mut self) -> Vec<CountdownEvent>;
      pub fn lift(&mut self, id: &str, on: bool);     // above windows while its popover is open
      pub fn card_rect_px(&self, id: &str) -> Option<Rect>;
      pub fn fullscreen_tick(&mut self, is_fullscreen: impl FnMut(HWND) -> bool);
      pub fn on_taskbar_created(&mut self);
      pub fn count(&self) -> usize;
      pub fn shutdown(&mut self);
  }
  ```
  `notes` is `(monitor path, rect)` of the sticky notes for snapping. Events are announced to the owner with `WM_APP_COUNTDOWN` (posted once per batch, like `WM_APP_WIDGET`).

Behaviour (spec "The card", "The ··· menu", "Behaviour shared with sticky notes"): class `ValeCountdown`, `WS_EX_LAYERED | WS_EX_TOOLWINDOW`, `WS_POPUP`; the shadow margin of a note (8 dip sides and bottom, 8 top); drag anywhere (press, 4 px threshold), `snap_move` against other cards and `notes` on that monitor, Alt off, `prefs.lock` blocks; on release one `Placed` with `path_to_save` of the monitor it ended on. The "···" (and right click) opens a native menu: Ubah..., Sematkan di atas jendela (checked), Hapus (two clicks: the second opening reads `CountdownDeleteArmed`; any other action disarms). Double click is `Edit`. The "···" shows while hovered with a 120 ms fade on a window timer of the card that is set only during the fade. Z-order and `WM_WINDOWPOSCHANGING` as notes: desktop layer owned by the shell window at `HWND_BOTTOM`; pinned, the Top layer or `lift` -> topmost. Fullscreen hide follows `prefs.fullscreen` for topmost cards only. `prefs.show` false hides every card.

- [ ] **Step 1: Write the failing tests**
  - `paint::tests::layout_fits_the_card`: every rect of `layout()` lies inside 200 x 168 and they do not overlap; `dots` is in the header's right end.
  - `paint::tests::tones_hold_contrast`: for every `Paper`, every island surface (as `sticky`'s contrast test iterates them) and every `Phase`, `number_tone`, `unit_tone` and the footer's `secondary` hold >= 4.5:1 on `tones.fill`.
  - `host::tests::card_place_falls_back_without_rewrite`: a countdown on a path not in `displays` -> `Some((primary, rect, true))` inside the primary's area, and the `Countdown` value is unchanged.
  - `host::tests::card_place_clamps_inside_area`: x, y far outside -> rect inside the area.
  - `host::tests::sync_makes_hidden_windows_per_card` (no window shown; follow `host.rs`'s hidden-window tests): sync with two cards and `show: false` -> `count() == 2`, both invisible; sync with one -> `count() == 1`.
  - `host::tests::set_labels_redraws_only_changed` : expose a `#[cfg(test)] fn draws(&self) -> usize` counter; the same labels twice -> no new draw; one changed -> one draw.

- [ ] **Step 2: Run to fail**: `cargo test --locked countdown::paint` and `cargo test --locked countdown::host` — FAIL.
- [ ] **Step 3: Implement** `paint.rs` then `host.rs` to the interfaces and behaviour above.
- [ ] **Step 4: Run to pass**: the same two filters — PASS.
- [ ] **Step 5: Commit** `feat(countdown): desktop cards`

---

### Task 4: The editor popover

**Files:**
- Create: `src/widgets/countdown/pop.rs`, `src/widgets/countdown/entry.rs` (add both to `countdown/mod.rs`)
- Read for patterns: `src/widgets/remind_pop.rs` (layered popover, steppers, wheel, Esc / deactivation close), `src/widgets/list_win.rs` (hidden-EDIT text field, IME, caret), `src/widgets/remind.rs` `Entry`

**Interfaces:**
- Consumes: T1 `Countdown`, `clip_title`, `TITLE_MAX`, `WM_APP_COUNTDOWN`, i18n popover keys; `sticky::{Paper, tones}`.
- Produces:
  ```rust
  // entry.rs (pure)
  #[derive(Clone, Debug, PartialEq)]
  pub struct Draft { pub title: String, pub date: NaiveDate, pub time: Option<NaiveTime>, pub paper: Paper }
  impl Draft {
      pub fn of(c: &Countdown) -> Draft;
      pub fn step_day(&mut self, by: i32);   // wraps within the month
      pub fn step_month(&mut self, by: i32); // wraps 12 -> 1, day clamped to the month
      pub fn step_year(&mut self, by: i32, this_year: i32); // clamped to this_year - 1 ..= this_year + 10, day clamped
      pub fn set_use_time(&mut self, on: bool); // on: 09:00 the first time
      pub fn step_hour(&mut self, by: i32);  // wraps 0..23
      pub fn step_minute(&mut self, by: i32); // 5-minute steps, wraps, snaps to a multiple of 5
      pub fn apply_to(&self, c: &mut Countdown); // title through clip_title
  }
  // pop.rs
  #[derive(Clone, Debug, PartialEq)]
  pub enum PopResult { Saved { id: String, draft: Draft }, Cancelled { id: String } }
  pub fn open(owner: HWND, id: &str, beside_px: Rect, draft: Draft, lang: Lang, font: UiFont);
  pub fn is_open() -> bool;
  pub fn close();                        // as Batal
  pub fn drain() -> Vec<PopResult>;      // announced with WM_APP_COUNTDOWN
  ```

Behaviour (spec "The editor popover"): dark surface like `remind_pop`; Judul field (placeholder `shown_title` default, hidden EDIT limited to `TITLE_MAX` chars); Tanggal / Bulan / Tahun steppers; Pakai jam switch revealing Jam / Menit steppers (the popover grows); six paper swatches; Batal, Simpan. Enter = Simpan, Esc / click elsewhere / deactivation = Batal. Placed beside `beside_px` (right, else left, else below), clamped inside the monitor's work area. Topmost; takes the foreground (`take_foreground`).

- [ ] **Step 1: Write the failing tests** (`entry.rs`)
  - `entry_month_end_clamps`: 2026-01-31 `step_month(1)` -> 2026-02-28; 2028-01-31 -> 2028-02-29.
  - `entry_leap_day_year_step`: 2028-02-29 `step_year(1, 2026)` -> 2029-02-28.
  - `entry_year_range`: from 2026, `step_year(-5, 2026)` -> 2025; `step_year(20, 2026)` -> 2036.
  - `entry_day_wraps_in_month`: 2026-02-28 `step_day(1)` -> 2026-02-01; 2026-02-01 `step_day(-1)` -> 2026-02-28.
  - `entry_time_steps`: `set_use_time(true)` -> 09:00; `step_minute(-1)` -> 09:55 hour unchanged (wrap within the hour); 23:xx `step_hour(1)` -> 00:xx; `set_use_time(false)` -> `None`.
  - `entry_apply_clips_title`: 60-char title -> 40 chars in the countdown; other fields copied.

- [ ] **Step 2: Run to fail**: `cargo test --locked countdown::entry` — FAIL.
- [ ] **Step 3: Implement** `entry.rs`, then `pop.rs` (drawing and routing only; all stepping through `Draft`).
- [ ] **Step 4: Run to pass**: `cargo test --locked countdown::entry` and `cargo test --locked countdown::pop` — PASS.
- [ ] **Step 5: Commit** `feat(countdown): editor popover`

---

### Task 5: Settings -> Widget gallery card

**Files:**
- Modify: `src/ui/settings_layout.rs` (`Hit`, `widgets_gallery_page` ~line 4726, `widget_tile`, tips ~line 438, the gallery tests ~line 13051), `src/ui/settings_controls.rs` (the tile picture ~line 1325), `src/ui/settings.rs` (`Action`, model field next to `sticky_count` ~line 632, the optimistic count ~line 5552), `src/app.rs` (model build ~line 8121: `countdown_count: 0` placeholder with a comment for T6; a no-op `SettingsAction::CountdownAdd => {}` arm ~line 8304)

**Interfaces:**
- Consumes: T1 `MAX_COUNTDOWNS`, `can_add`, `label::on_desktop`, `Key::{CountdownName, CountdownMax, CountdownNew}`.
- Produces: `Hit::CountdownAdd`; settings `Action::CountdownAdd` (app side: `SettingsAction::CountdownAdd`); model field `countdown_count: usize` (in the settings model and the layout `State`).

Behaviour (spec "Settings -> Widget"): the gallery card grid holds two tiles side by side (Catatan tempel, Hitung mundur), each `TILE_H` tall, wrapping to two rows if the content width is too small at the 720 x 520 minimum. The countdown tile: picture of a Sage card reading "Rilis / 12 / hari lagi", title `CountdownName`, description `on_desktop(n)` or `CountdownMax` in `Tone::Warn` at 10, its own (+) (`Hit::CountdownAdd`, disabled at 10, tooltip `CountdownNew`). The tile itself has no click of its own. The eyebrow's count is `sticky_count + countdown_count`. `Action::CountdownAdd` bumps `countdown_count` optimistically (capped at 10).

- [ ] **Step 1: Write the failing tests** in `settings_layout.rs`
  - `widget_gallery_has_two_cards`: both languages, `tiles.len() == 2`, one `Hit::WidgetAdd` and one `Hit::CountdownAdd`, and `has(CountdownName)`.
  - `countdown_plus_disabled_at_ten`: `countdown_count = 10` -> the `CountdownAdd` button is disabled and `CountdownMax` is drawn.
  - `gallery_count_is_the_total`: `sticky_count = 3`, `countdown_count = 1` -> the eyebrow count reads `on_desktop_label(4)`.
  - `gallery_fits_at_min_size`: at 720 x 520 no tile overlaps another or the card's edge.
  - Update `widget_page_has_the_show_switch_and_the_gallery_only` if it asserts one tile.

- [ ] **Step 2: Run to fail**: `cargo test --locked settings_layout::tests::widget` and `cargo test --locked gallery` — FAIL.
- [ ] **Step 3: Implement** the layout, the picture, the hit, the action and the two `app.rs` placeholders.
- [ ] **Step 4: Run to pass**: `cargo test --locked settings_layout` and `cargo test --locked ui::settings::` — PASS.
- [ ] **Step 5: Commit** `feat(countdown): gallery card in Settings`

---

### Task 6: The island side and wiring

**Files:**
- Create: `src/app_countdown.rs` (child module of `app`, like `app_widgets.rs`)
- Modify: `src/app.rs` (module decl, `App` field, start-up next to `widgets_start`, `TIMER_SYSTEM` arm next to `widgets_mood_tick` ~line 6876, `WM_APP_COUNTDOWN` dispatch next to `WM_APP_WIDGET` ~line 12376, `TaskbarCreated`, shutdown, settings model `countdown_count`, `SettingsAction::CountdownAdd`), `src/app_widgets.rs` (call `self.countdown_sync()` at the end of `widgets_sync`)

**Interfaces:**
- Consumes: everything from T1-T5: `CountdownStore`, `label::{label, due, Due, notified_after_edit}`, `notice::notice`, `CountdownHost` + `Ctx` + `CountdownEvent`, `pop::{open, drain, PopResult}`, `entry::Draft`, `SettingsAction::CountdownAdd`.
- Produces (on `App`, `pub(super)`): `countdown_start()`, `countdown_sync()`, `countdown_tick()`, `countdown_events()`, `countdown_add()`; `CountdownState { store: CountdownStore, host: Option<CountdownHost>, fresh: Option<String> }`; pure helpers `fn notes_for_snap(notes: &[Note]) -> Vec<(String, DipRect)>` (skips tucked notes) and `fn tick_changes(cards: &[Countdown], now: NaiveDateTime) -> (Vec<String> /*notify*/, Vec<String> /*mark silently*/)`.

Behaviour:
- Start-up: open `CountdownStore::default_path()` (an unreadable file just starts empty, no notice); make the host; `countdown_sync`; run `countdown_tick` once (missed notices: same-day ones notify, older ones are marked silently).
- `countdown_sync`: build `Ctx` from the store, the labels at `Local::now()`, `notes_for_snap(self.notes.list())`, the widget prefs, displays, lang, font, animate; `host.sync`.
- `countdown_tick` (every `TIMER_SYSTEM`): `host.set_labels` with fresh labels; for `tick_changes`: set `notified = true` and save **before** showing the notices; `apply(Event::Notice(notice(..)))` for each to notify.
- `WM_APP_COUNTDOWN`: drain host events and popover results. `Placed` -> update monitor, x, y; `Pinned` -> update; `Delete` -> remove; `Edit` -> `host.lift(id, true)`, `pop::open` beside `card_rect_px`. `Saved` -> `draft.apply_to`, `notified = notified_after_edit`, clear `fresh` if it was this id; `Cancelled` -> remove the card if `fresh == Some(id)`. Both: `host.lift(id, false)`. Save at once after each change, then `countdown_sync` and refresh the Settings model.
- `countdown_add` (from `SettingsAction::CountdownAdd`): no-op at the cap; `Countdown::fresh(store.new_id(now), today)` placed with `snap::place_new` on the notch's monitor (follow `new_sticky`'s monitor choice) counting notes and cards as taken; `fresh = Some(id)`; turn `widgets.show` on if off (as `new_sticky` does); add, save, sync, lift, open the popover.
- Fullscreen: `host.fullscreen_tick` next to `widgets_fullscreen_tick`. `TaskbarCreated`: `host.on_taskbar_created()`. Shutdown: `host.shutdown()`.
- Settings model: `countdown_count: self.countdown.store.list().len()` replaces T5's placeholder.

- [ ] **Step 1: Write the failing tests** in `app_countdown.rs`
  - `notes_for_snap_skips_tucked_and_plain_notes`: a plain note, a sticky note, a tucked sticky -> one entry with that note's monitor and rect.
  - `tick_changes_splits_notify_and_silent`: today 17:00 at 17:00 -> notify; yesterday -> silent; tomorrow -> neither; `notified` -> neither.
  - `app::tests::timer_ids_never_collide` still passes untouched.
- [ ] **Step 2: Run to fail**: `cargo test --locked app_countdown` — FAIL.
- [ ] **Step 3: Implement** `app_countdown.rs` and the wiring.
- [ ] **Step 4: Run to pass**: `cargo test --locked app_countdown`, `cargo test --locked timer_ids_never_collide`, `cargo test --locked countdown`, then `cargo build --locked` — PASS / builds.
- [ ] **Step 5: Commit** `feat(countdown): island side`

---

### Task 7: `--demo-countdown`

**Files:**
- Create: `src/widgets/countdown/demo.rs` (`#[cfg(debug_assertions)] pub mod demo;` in `countdown/mod.rs`)
- Modify: `src/main.rs` (the debug flag list ~line 112 and a `Some("--demo-countdown")` arm next to `--demo-widgets` ~line 232)
- Read for patterns: `src/widgets/demo.rs` (hidden top-level owner window `ValeWidgetsDemoOwner`, temp file, `reset`, ends with its last card)

**Interfaces:**
- Consumes: T1 store and labels, T3 host, T4 popover.
- Produces: `pub fn run(reset: bool)`; `pub fn seed(today: NaiveDateTime) -> Vec<Countdown>`.

Behaviour: own file `%TEMP%\vale-countdown-demo\countdowns.json`, seeded (when missing or `reset`) with the mockup's five cards relative to now: "Rilis Vale 6" +12 days Krem, "Serah terima" today at now + 5 h Sage, "Ulang tahun Ibu" today no time Terakota, "Libur Natal" -3 days Laut, "Tahun baru" +20 days Gelap. Its owner window handles `WM_APP_COUNTDOWN` (events and popover results applied to the demo store), a 1 s timer of its own for labels, `DI_LANG`, `DI_FONT` and theme variables as `--demo-widgets`. No island, so no notice. It quits when the last card is deleted.

- [ ] **Step 1: Write the failing test** `countdown::demo::tests::seed_matches_the_mockup`: at 2026-12-11 10:00, the five labels' (number, unit, phase) are ("12", "hari lagi", Ahead), ("5", "jam lagi", Ahead), ("Hari ini!", "tepat hari H", Today), ("3", "hari lewat", Past), ("20", "hari lagi", Ahead).
- [ ] **Step 2: Run to fail**: `cargo test --locked countdown::demo` — FAIL.
- [ ] **Step 3: Implement** `demo.rs` and the `main.rs` arm.
- [ ] **Step 4: Verify**: `cargo test --locked countdown::demo` PASS; `cargo build --locked`; run `target\debug\vale.exe --demo-countdown reset` and check with `Get-Process` that it runs, then stop it (the owner looks at the cards by hand).
- [ ] **Step 5: Commit** `feat(countdown): demo scene`

---

## After the last task

One Opus review of the whole branch, then the project's finish (AGENTS.md steps 4-6): merge into `main`, `cargo test --locked` on `main`, memory note `docs/memory/countdown-widget.md` + index line + README widget line, push, cleanup. Owner hand checks to list then: dragging and snapping with a real mouse, the popover with a real keyboard and IME, Win+D, a real fullscreen app over a pinned card, the notice at a real target time, light and dark surfaces.
