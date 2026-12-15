# Countdown widget ("Hitung mundur"): design

Date: 2026-12-11. Approved by the owner from the chat mockup
(`countdown-mockup-a1.html`: the five card states, the editor popover, the
island notice, the second gallery card).

## Intent

A second desktop widget next to the sticky notes: a small card that counts
down to a date the owner picks (a deadline, a holiday, a release), for example
"12 hari lagi". The owner asked for it after seeing a list of widget ideas
("countdown menarik"); the old widget plan (`docs/design/rencana-widget.html`)
already listed it as a small phase-5 widget.

## Goals

- Make, edit and delete countdown cards on the desktop.
- Each card shows a title, a big number with its unit, and the target date.
- The label follows the time left: days, then hours, then minutes; "Hari ini!"
  on the day; "N hari lewat" afterwards.
- One island notice when a countdown arrives.
- Cards behave like sticky notes: drag with snap, per-monitor place, desktop
  layer or pinned above windows, hidden over fullscreen by the same rule, Kunci
  posisi, Tampilkan widget.
- A second card "Hitung mundur" with a (+) in Settings -> Widget -> Galeri.

## Non-goals (this version)

- Picking a date from Google Calendar or reminders.
- Resizing a card (fixed size), stacks, tuck, cat peek, tilt, send to phone.
- A tray item or a hotkey.
- Repeating countdowns (yearly birthdays).
- Sticky notes snapping to countdown cards (countdown cards do snap to notes).
- A What's new entry (written at release time).

## Anti-goals

- No new repeating timer and no work at idle beyond the existing 1 s tick
  ([[bata-idle-power-budget]]).
- No change in how sticky notes behave or look. `widgets/host.rs` (8,500
  lines) is not restructured.
- No new config keys: the countdowns are user data in their own file.

## Approaches considered

1. **Own small host, reusing the pure widget modules (chosen).** A new
   `ValeCountdown` layered window type with its own thread-local state, built
   like the sticky note list window (`list_win.rs`) and the reminder popover
   (`remind_pop.rs`): `arrange_overlay::Canvas` on the shared `Gfx`, and the
   pure `snap`, `place`, `prefs` and `sticky::tones` modules. Keeps the sticky
   note code untouched; costs some duplicated window plumbing (z-order,
   drag loop).
2. **A widget kind inside `widgets/host.rs`.** Least duplicated plumbing, but
   every path in that host (editing, stacks, tuck, images, the format bar)
   assumes a note, so it would need a kind check in dozens of places and risks
   regressions in sticky notes.
3. **Countdown as a special sticky note** (a note with a target date). Reuses
   all of it for free, but the card is not a note: it has no text body, and it
   would show up on the Notes page and in the note list.

The owner handed the how to the builder; approach 1 was stated in the chat and
the owner approved the proposal.

## What the owner sees

### The card

Fixed 200 x 168 dip (owner saw 200 wide; the height is the builder's to fit
the content), corner radius 10 like a sticky note, the same soft shadow margin.

- Header strip 36 dip: the title (semibold, one line, ellipsis) on the left;
  the "···" button on the right, shown only while the pointer is over the card
  (same fade as a note's header buttons).
- The big number (bold, about 48 dip, tabular figures), the unit under it
  (about 15 dip), and the footer line (12 dip, secondary tone).
- Paper: the six sticky papers (Krem, Terakota, Sage, Plum, Laut, Gelap) with
  the colours from `sticky::tones`, so contrast rules already hold. A new
  card is Krem.
- Font: Vale's Font setting (`Face::for_role_in`), like the notes.

### The label rules

`target` is the date at 00:00 (no time) or the date at the chosen time.
"today" and "now" are local.

| Situation | Number | Unit | Footer |
|---|---|---|---|
| Date only, target date after today | days between today and the date | "hari lagi" | "Rab, 23 Des 2026" |
| Date only, target date is today | "Hari ini!" (smaller, 34 dip) | "tepat hari H" | the date |
| With time, 24 h or more left | days between today's date and the target date | "hari lagi" | date and time |
| With time, 1 h to under 24 h left | whole hours left (rounded down) | "jam lagi" | "Hari ini, 17.00" or "Besok, 09.00" |
| With time, under 1 h left | minutes left (rounded up, so the last seconds show 1) | "menit lagi" | "Hari ini, 17.00" |
| With time, reached, still that day | "Hari ini!" | "sudah tiba" | "Hari ini, 17.00" |
| Any, a later day | days since the target date | "hari lewat" | "Selesai Sel, 8 Des 2026" |

English: "days to go" / "day to go", "hours to go", "minutes to go",
"Today!", "it's the day", "it's time", "days ago" / "day ago", "Wed, 23 Dec
2026", "Today, 17:00", "Tomorrow, 09:00", "Ended Tue, 8 Dec 2026". Indonesian
has no plural. Times follow the existing `remind::chip_label` style (17.00 in
Indonesian, 17:00 in English).

- On the day: the unit line is in a tone that holds 4.5:1 on every paper and
  surface (tested), semibold, so the day stands out without relying on colour
  alone (the big "Hari ini!" already says it).
- Past: the number and unit use the paper's `secondary` tone (still 4.5:1),
  not window opacity.

### The "···" menu (also the right click on the card)

- **Ubah...**: opens the editor popover for this card.
- **Sematkan di atas jendela**: a check item; pinned cards are topmost like a
  pinned note (and follow the fullscreen rule).
- **Hapus**: two clicks, like a sticky note ("Klik lagi untuk hapus" on the
  next opening; any other action disarms it).

A double click on the card also opens the editor.

### The editor popover

A layered popover in the style of the reminder popover (`remind_pop.rs`),
dark surface:

- **Judul**: a one-line text field (the hidden-EDIT pattern of the note list's
  search box), at most 40 characters, placeholder "Hitung mundur".
- **Tanggal**: three steppers, Tanggal / Bulan / Tahun (wheel works; the day
  clamps to the month's length).
- **Pakai jam**: a switch; on, it shows Jam and Menit steppers (5 minute
  steps) under it. Off is the default.
- **Warna**: six round swatches.
- **Batal** and **Simpan**. Enter is Simpan, Esc and a click elsewhere are
  Batal (a right click or ··· on the card being edited does nothing, see
  `2026-12-15-countdown-rclick-while-editing-design.md`). Simpan is always
  enabled: a past date is allowed (the card then says "N hari lewat").
- An empty title saves as "Hitung mundur".

### Making a countdown

The (+) on the gallery's "Hitung mundur" card makes a card at once (title
"Hitung mundur", date today + 7 days, no time, Krem), places it at the first
free slot on the notch's monitor (`snap::place_new`, the same rule as a new
note, counting notes and countdowns as taken), shows it above other windows
while its popover is open, and opens the popover beside it. Batal on a card
made this way removes it; Simpan keeps it. Making one turns `show` back on,
as a new note does. The (+) is disabled at 10 countdowns with "Maksimal 10".

### The notice

One island notice per countdown, once:

- Title: the countdown's title. Body: "Hari ini!" (date only) or
  "Sekarang · 17.00" (with time). Source "Hitung mundur".
- When: a timed countdown at its time; a date-only one at 09:00 on the day.
  If Vale was not running then, at start-up, but only while it is still the
  target day; otherwise it is marked done silently.
- A normal timed notice with the standard close button ([[notice-close]]);
  a click dismisses it. The robot is happy; with the robot off the badge is an
  hourglass or clock icon in the accent (builder's pick among existing icons).
- `notified` is stored per countdown so it never repeats, and resets when the
  date or time is edited to a moment still ahead.

### Settings -> Widget

- The gallery gets a second card, "Hitung mundur", with a still picture of a
  card ("12 hari lagi" on Sage) and a (+). Its description is
  "N di desktop" for countdowns.
- The gallery eyebrow's right-hand count is the total of notes and countdowns.
- Clicking the countdown card itself does nothing more than the (+) area
  (there is no Hitung mundur settings page in this version).
- The shared rows (Lapisan, Layar penuh, Kunci posisi on the Catatan tempel
  page, and Tampilkan widget) also govern countdowns. Moving them to a shared
  page is left for later.

## Data

`%APPDATA%\Vale\countdowns.json`, next to `notes.json`:

```json
{ "countdowns": [ {
  "id": "c-1765400000-1",
  "title": "Rilis Vale 6",
  "date": "2026-12-23",
  "time": "17:00",
  "paper": "Krem",
  "pinned": false,
  "monitor": "\\\\?\\DISPLAY#...",
  "x": 24.0, "y": 48.0,
  "notified": false
} ] }
```

- `time` is absent for a date-only countdown. `x`, `y` are dip relative to
  the monitor's placement area, like a note's rect (`place.rs`), with the
  fixed size.
- Read leniently: a bad entry is dropped, a bad field takes its default, more
  than 10 entries keeps the first 10; an unreadable file is moved to
  `countdowns.json.bak` (the `notes.json` rule) and Vale starts with none.
- Written at once on each change (they are rare: a drop after a drag, a
  Simpan, a pin, a delete, `notified`).

## Behaviour shared with sticky notes

- Layer: `WidgetPrefs.layer` Desktop (`HWND_BOTTOM`, owned by the shell window,
  re-forced in `WM_WINDOWPOSCHANGING`) or Top; a pinned card is topmost.
  `TaskbarCreated` re-applies it.
- Fullscreen: the same check on the existing 1 s tick, only for pinned cards
  or the Top layer.
- Drag anywhere on the card (no text to edit), snapping with `snap::snap_move`
  against the other countdowns and the sticky notes on the monitor; Alt
  disables snap; Kunci posisi blocks the drag.
- Per-monitor place, a missing monitor falls back to the primary without
  rewriting the save, `WM_DPICHANGED`, display changes ride the existing
  `TIMER_DISPLAYS` path.
- `WS_EX_TOOLWINDOW`: no taskbar button, not in Alt+Tab, Susun skips it.
  Not excluded from capture.

## Power

- No new timer. On the island's existing 1 s `TIMER_SYSTEM` tick, the island
  computes each card's label; a card is redrawn only when its label text
  changed. The same tick checks whether a notice is due.
- `WM_TIMECHANGE` and resume need nothing extra: the next tick sees the new
  time.
- The "···" fade rides the frame clock only while it moves, like a note's
  header.

## Code layout (builder may adjust)

- `src/widgets/countdown/mod.rs`, `model.rs` (the data, lenient read, store,
  cap), `label.rs` (pure label rules and the notice due rule),
  `host.rs` (windows, drag, menu, z-order), `paint.rs`, `pop.rs` (the editor),
  `demo.rs` (debug only).
- `src/app_countdown.rs`: the island's side (store, start-up, sync, 1 s tick,
  events, notice, Settings (+)).
- Edits: `i18n.rs` (all new strings, ID and EN), `model.rs` / `state.rs` /
  `ui/geometry.rs` / `ui/robot.rs` / `ui/demo.rs` (the notice kind),
  `ui/settings_layout.rs` / `ui/settings_controls.rs` / `ui/settings.rs` (the
  gallery card), `app.rs` (wiring).
- Demo: `--demo-countdown [reset]` (debug), its own file in
  `%TEMP%\vale-countdown-demo\`, seeded with the five states of the mockup;
  `DI_LANG`, `DI_FONT` and theme variables work as for `--demo-widgets`.

## Testing

Coding workers run focused `cargo test --locked <filter>` for what they touch,
not the full suite. Pure tests: every row of the label table in both
languages, across midnight and month ends, the 09:00 rule, the missed-notice
rule, lenient reads, the cap. Contrast: the "on the day" tone on every paper
and surface. Settings layout: two gallery cards, the (+) disabled at 10.
App: no timer id added (`timer_ids_never_collide` unchanged).

## Left to the builder

- The exact card height, spacing and font sizes within the mockup's look.
- The notice badge icon.
- How the countdown host posts its events to the island (a new `WM_APP + n`,
  checked against the numbers in use).
- Whether the gallery card picture is drawn with the countdown painter or a
  simplified still.

## Calls made in the brainstorm (owner to check)

- Notice is a normal timed notice with the close button, not a sticky one with
  a "Tutup" chip as drawn in the mockup; a click dismisses.
- Date-only countdowns notify at 09:00.
- "Hari ini!" stays for the rest of the target day, then "N hari lewat".
- Fixed card size, at most 10 countdowns.
- No settings page for countdowns; they follow the shared widget settings.
