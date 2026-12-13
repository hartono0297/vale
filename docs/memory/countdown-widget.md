---
tags: [feature, widgets, countdown, win32, decision, gotcha]
date: 2026-12-13
---

# Countdown widget ("Hitung mundur")

The second desktop widget after the sticky notes ([[widgets]]): up to 10 fixed
200 x 168 dip cards that count down to a date ("12 hari lagi", then hours,
minutes, "Hari ini!", "N hari lewat"), with an editor popover, one island
notice when the day or time arrives, and a second tile in Settings -> Widget ->
Galeri ([[settings-structure]]). Spec
`docs/superpowers/specs/2026-12-11-countdown-widget-design.md`, plan
`docs/superpowers/plans/2026-12-13-countdown-widget.md`. Data in
`%APPDATA%\Vale\countdowns.json` (no config key).

## Decisions

- **Its own small host** (`widgets/countdown/host.rs`), not a widget kind in
  `widgets/host.rs`: every path there assumes a note. The sticky host was not
  modified; the countdown host copies what it needs (z-order, drag, snap).
- **No new timer.** The island's 1 s `TIMER_SYSTEM` tick builds the labels and
  checks notices; `set_labels` redraws only a card whose label changed
  ([[bata-idle-power-budget]]). The "···" fade is a per-window timer on the
  card, alive only while it fades. Events reach the island as
  `WM_APP_COUNTDOWN` = `WM_APP + 103`.
- **Notice once:** date-only at 09:00 on the day, timed at its time. `notified`
  is saved *before* the notice shows, so a clock moved back never repeats it. A
  notice missed while Vale was off shows at start-up only on the target day;
  older ones are marked silently. An edit re-arms only when the new moment is
  still ahead.
- **Shared widget settings:** Tampilkan widget, Lapisan, Saat layar penuh and
  Kunci posisi (on the Catatan tempel page) govern the cards too; there is no
  countdown settings page yet.
- **Snapping is one-way:** cards snap to notes and other cards, notes do not
  snap to cards.

## Gotchas found in review

- A card lifted only for its editor must go **directly under the island**
  (the sticky host's `z_place` / `Z::UnderIsland`, [[sticky-note-on-top]]),
  not plain topmost: a new card sits just under the notch and would cover the
  island and its open panel. The host needs the island window itself as its
  owner for that check.
- **JetBrains Mono is wide**: at 34 dip "Hari ini!" and the longest footers did
  not fit 172 dip. The number now steps its size down by measuring
  (`number_fit`, never below 24 dip) and the padding is 12 dip; a test
  measures every label kind, weekday and language in both fonts.
- **Editor, one result per open:** every open ends in exactly one `Saved` or
  `Cancelled` (also when the window fails to open); opening the id whose editor
  is already open is a no-op. A draft title over 40 characters made the EDIT's
  EN_CHANGE loop forever (stack overflow), so `make()` clips the title first.
- **Snap targets go stale:** moving, resizing, rolling or tucking a note is not
  "structural", so the host gets the notes through `set_notes` (no
  `SetWindowPos`, no redraw) from `widgets_apply_list`, and a rolled-up note
  counts at its shown height.
- **Shutdown and `WM_ENDSESSION`:** `countdown_flush` closes the editor, applies
  the queued results and card events (a queued Simpan is kept), removes a
  (+) card that never got Simpan, then saves. Editor results are applied
  before card events in a batch (they happened first).

## Open

- The privacy page (`site/privacy.html`) does not list `countdowns.json` yet;
  add it with the release (pushing `site/` deploys). The What's new entry is
  written at release time too.
- By the spec's "a click elsewhere is Batal": a right click on a card whose
  editor is open closes the editor as Batal, so a just-made (+) card vanishes.
  The owner may want this changed.
- Hand checks not done: drag and snap with a real mouse, the editor with a real
  keyboard, IME and touchpad, Win+D, a fullscreen app over a pinned card, a
  notice at a real target time, a restart across a target, unplugging a
  monitor, light and dark surfaces. `--demo-countdown [reset]` (debug) shows
  five seeded cards from `%TEMP%\vale-countdown-demo\`.
