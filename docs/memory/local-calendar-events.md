---
tags: [decision, calendar, reminders, editor, gotcha]
date: 2026-12-25
---

# Calendar events on this PC, no Google login

The owner (2026-12-23): "bikin kalender nya user bisa create event tanpa harus
login google". Before, every event came from Google and "+ Tambah acara"
without a login ended in "hubungkan Google dulu". Spec
`docs/superpowers/specs/2026-12-23-local-calendar-events-design.md`, plan
beside it, mockup `docs/design/kalender-lokal.html` (the spec wins where they
differ).

## Decisions

- **Own file, merged on the UI thread.** `LocalEvents` (`src/calendar/local.rs`)
  keeps `%APPDATA%\Vale\calendar-local.json`, written with `cli::write_atomic`.
  `App` adds its events, marked with the calendar id `vale-local`
  (`LOCAL_CALENDAR`), to every `CalendarSnapshot` the Google sync thread sends
  (`merge_into` drops the old PC events first, so a fetch never doubles or
  drops one). Rejected: storing them in the Google cache, which is replaced on
  every fetch and holds only the range last looked at.
- **Never sent to Google, never moved.** A PC event stays a PC event after a
  login; a logout keeps it. Not in the settings export (as for notes and
  reminders, [[settings-transfer]]).
- **Wall-clock values on disk**, so 15.00 stays 15.00 when the time zone
  changes. Ids are `event-<unix seconds>-<n>`.
- **Damaged file:** left alone, a startup notice says so, and the next save
  renames it to `calendar-local.json.bak` first (the `reminders.json` rule).
- **Where to save:** with a usable login (`Ok` or `Offline`) a new event gets
  "PC ini / Google" segments and starts on Google, so nothing changes for a
  logged-in user; otherwise it goes to this PC with no choice shown. The owner
  asked for the place row **above** the reminder row (the mockup has it
  below): the reminder row appears when "PC ini" is picked, and above it, it
  pushed the segments 34 px down under the pointer, so a double click turned
  the reminder off.
- **Reminders** for PC events only: pills (timed: Tidak, Saat mulai, 10 mnt,
  30 mnt, 1 jam, default 10 mnt; all day: Tidak, Hari itu 08.00, Sehari
  sebelumnya 20.00). They ring as a `NoticeKind::Reminder` notice on the
  reminders' existing one-shot timer. A text-only edit keeps the reminder as
  it was. No new timer, thread or poll ([[bata-idle-power-budget]]).
- **Delete** ("Hapus") for PC events only; Google events still cannot be
  deleted from Vale.
- **The page:** "Hubungkan Google" is a small link on the "+ Tambah acara" row
  ("Masuk Google lagi" when it needs a new login). PC events carry a monitor
  icon only while Google is in play, and not in day lanes under 70 dip
  (`BLOCK_MARK_MIN_W`), where it left room for one letter of the title.

## Gotchas

- **The clocks-back hour.** `LocalEvents::due()` compares wall-clock times,
  `next_ring()` gives the first instant of a repeated hour, so a ring can be
  past while not due. Waiting 1 ms for it would spin the one-shot timer for up
  to an hour, so `ring_or_retry` waits 30 s, but only when nothing is due and
  unfired: a due reminder rings at once.
- **The editor grows off screen.** `refresh` resized with `SWP_NOMOVE`, so
  turning all day off or picking "PC ini" near the bottom pushed Batal and
  Simpan under the taskbar. It now moves the window up to stay in its
  monitor's work area (`kept_top`), for every editor that shares `refresh`.
- **Contrast on frost.** Timed day blocks now use `fill_wash` (an accent block
  on frosted glass over black was 4.11:1). All-day bands still use
  `set_color`; a dark red Google calendar colour there is about 4.38:1 on the
  worst frost, an open finding from before this change.
- **ADD_W 100, LINK_W 128:** "Tambah acara" with its icon is 99.2 in JetBrains
  Mono, and "Masuk Google lagi" is 112.2.
- **No test drives `App`.** The save, delete, fire, arm, settle and merge arms
  were checked by reading; the pure helpers they call are tested.

Related: [[studio-calendar-day-view]], [[exe-size]].
