# Calendar events without a Google login (design)

Date: 2026-12-23. The owner chose the look from the clickable mockup
`docs/design/kalender-lokal.html` (committed with this spec), then asked for
the recommended option on the rest ("ikut saran u terbaikny gimana"). Where
the mockup and this text differ, this text wins.

## Intent

The owner's words: "bikin kalender nya user bisa create event tanpa harus
login google".

Today every event comes from Google. "+ Tambah acara" shows without a login
and opens the editor, but Simpan answers "Gagal menyimpan: hubungkan Google
dulu". So the form is a dead end for anyone without a Google login.

After this change an event can live on this PC: made, edited, deleted and
reminded about by Vale alone, with no login and no network.

## Goals

1. Without a Google login, "+ Tambah acara" saves an event on this PC. It
   shows at once in the day, week and month views and as a dot in the month
   grid, survives a restart, and works offline.
2. PC events can be edited (click) and deleted ("Hapus" in the editor).
3. A PC event has: title, date, all day or start and end time, notes, and a
   reminder.
4. With a Google login, PC events and Google events show together. A PC event
   carries a small monitor icon beside its time.
5. With a Google login, a new event can be saved to Google or to this PC.
6. Without a login, "Hubungkan Google" is a small text link on the row of
   "+ Tambah acara", no longer a big button above the events.

## Non-goals

- PC events are never sent to Google, not even after a later login, and an
  event does not move between the two.
- No delete, and no reminder, for Google events (Vale has neither today).
- No repeating events, no events over several days, no colours to pick, no
  search over events.
- PC events are not in the settings export ("Pindah ke PC lain"). The owner
  ruled for that export: general settings only, nothing private; reminders
  and notes stay out too (`docs/memory/settings-transfer.md`).

## Anti-goals

The change fails, even if it works, when:

- a Google fetch, a login, a logout or a failed refresh loses or hides a PC
  event;
- a damaged events file is overwritten without a copy;
- it adds a timer, thread or poll that runs while Vale is idle
  (`docs/memory/bata-idle-power-budget.md`);
- a user with a Google login finds new events silently going somewhere else
  than before.

## Approaches considered

1. **An own file, merged on the UI thread (chosen).** A `LocalEvents` store
   beside the reminders store reads and writes `calendar-local.json`. The app
   adds its events to each snapshot the Google sync thread sends, so the
   views, the month dots and the greeting's counts work unchanged. Saving is
   immediate and needs no network. Cost: one more small store.
2. **Inside the Google sync thread and its cache.** One place for all events,
   but that cache is replaced on every fetch and holds only the range last
   looked at, so a mistake there loses the owner's events. Rejected: the data
   that exists nowhere else must not sit in a cache.
3. **Events as reminders.** The Pengingat file already works without Google.
   But a reminder has no end, no all-day and no notes, and its page would
   fill with events. Rejected.

## Behaviour

### Storage

- `%APPDATA%\Vale\calendar-local.json`, pretty JSON, written with the
  existing `cli::write_atomic` (temporary file, then rename).
- A missing file is an empty calendar. A file that cannot be read or parsed is
  left alone, a notice says so at startup, and the next save first renames it
  to `calendar-local.json.bak`. Same rule as `reminders.json`.
- Dates and times are stored as local wall-clock values: "15.00" stays 15.00
  if the PC's time zone changes.
- Ids are `event-<unix seconds>-<n>`; in memory the events carry the calendar
  id `vale-local`, which marks them as PC events.

### Showing

- PC events are added to every calendar snapshot, whatever its status.
- Colour: the ones an event without a calendar colour already gets (accent
  when timed, sage when all day).
- The monitor icon, in `secondary`, shows after the time (month list, week
  chip) or at the right end (day blocks and all-day bands, and week all-day
  chips). It shows only when Google is in play: status `Ok`, `Offline` or
  `Reconnect`, or any Google event is in the data (cached ones stay after a
  logout). Otherwise every event is a PC event and the icon says nothing.
- The Google link: 11 px text in `secondary` with a hairline under it, right
  of "+ Tambah acara" in all three views, in the statuses where the big
  button shows today. In `Reconnect` it reads "Masuk Google lagi"
  ("Hubungkan ulang Google" does not fit beside "+ Tambah acara"). The
  room the button took goes back to the events. In the day view "+N lagi"
  moves right of it.

### The editor

- **Where to save.** A new event with a usable Google login (status `Ok` or
  `Offline`) gets a row with two segments: "PC ini" and "Google". It starts on
  **Google**, so nothing changes for someone who is logged in. Every other
  new event goes to this PC and the row does not show. An existing event
  shows no row.
- **Footer**: "Disimpan di komputer ini" (the reminder editor's text) for a PC
  event, "Google Calendar" (and
  the account) as today for a Google one. It follows the segments.
- **Reminder**, PC events only: a row of pills behind a bell icon, one always
  on.
  - Timed: Tidak, Saat mulai, 10 mnt, 30 mnt, 1 jam. A new event starts on
    **10 mnt**.
  - All day: Tidak, Hari itu 08.00, Sehari sebelumnya 20.00. Starts on
    **Tidak**.
  - Turning "Sepanjang hari" on or off puts the row back on that kind's
    starting pill.
  - Pills and not the mockup's first drop-down: every choice in sight, one
    click, and the reminder editor already has them.
- **Hapus** at the left of the footer of an existing PC event, in the error
  colour, as in the reminder editor. It deletes at once, as there.
- Checks stay: a title, and an end after the start.
- A save that fails on disk keeps the editor open with the reason in red, as
  a failed Google save does, and leaves the calendar as it was. A delete that
  fails on disk shows a notice and the event stays.

### Reminders

- When its time comes, the event shows as the same sticky notice a reminder
  uses: the title, the event's own time under it ("Mulai 15.00", "Seharian",
  with the date when it is not today), source "Kalender", "Selesai" to
  dismiss, one sound.
- Editing only the title or notes leaves the reminder as it is: one already
  dismissed does not ring again.
- Late at startup or after sleep: it still rings, marked "Terlewat", unless
  the event is already over; then it is dropped in silence.
- Set too late (the pill's moment has passed while the start has not): it
  rings at the start instead. If the start has passed too, it does not ring.
- Not dismissed before Vale closes: it rings again at the next start.
- Editing or deleting an event takes its open notice down when it is no
  longer due.
- The wait uses the reminders' existing one-shot timer, set to the earliest of
  both. Nothing new runs at idle.

## Texts (Indonesian / English)

| Where | Indonesian | English |
|---|---|---|
| Segments | PC ini / Google | This PC / Google |
| Footer (exists) | Disimpan di komputer ini | Saved on this computer |
| Link, status Reconnect | Masuk Google lagi | Reconnect Google |
| Pills, timed | Tidak, Saat mulai, 10 mnt, 30 mnt, 1 jam | None, At start, 10 min, 30 min, 1 hour |
| Pills, all day | Tidak, Hari itu 08.00, Sehari sebelumnya 20.00 | None, That day 08:00, Day before 20:00 |
| Notice body, timed | Mulai 15.00, or Mulai 24 Des 15.00 | Starts 15:00, or Starts 24 Dec 15:00 |
| Notice body, all day | Seharian, or Seharian · 24 Des | All day, or All day · 24 Dec |
| Save failed | Gagal simpan: cek disk | Couldn't save: check the disk |
| Delete or dismiss failed (title) | Gagal simpan acara di PC | Couldn't save the events on this PC |
| Unreadable file | calendar-local.json tidak terbaca / Disimpan sebagai calendar-local.json.bak saat menyimpan berikutnya | Can't read calendar-local.json / Will be saved as calendar-local.json.bak on the next save |
| Page tip | Acara per hari, minggu, atau bulan, dari PC ini dan Google Calendar. | Your events by day, week or month, from this PC and Google Calendar. |

## Constraints

- Rust 2024, Win32, Direct2D; Windows 11 x64; no new dependency.
- Text at 4.5:1 or better on every surface; both languages; `i18n.rs` holds
  every text.
- Tests never touch `%APPDATA%`, the network or the real clipboard, and show
  no window. Focused `cargo test --locked <filter>` only. Never `cargo fmt`.
  Never stop the owner's Vale.

## Left to the builder

Exact pixel positions within the layouts above, the monitor glyph's path, and
how the tests are split.

## Done means

- With no login and no network: add, edit, delete, restart, still there.
- With a login: both kinds together, the icon only on PC events, and a new
  event lands where the segment says.
- A reminder set for a PC event rings once and stays gone after "Selesai".
- The focused tests of every task pass.

By hand (owner): a real Google login beside PC events, one reminder ringing
live, and the look at the owner's DPI.
