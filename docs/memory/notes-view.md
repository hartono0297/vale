---
tags: [decision, gotcha, notes, panel, wheel, config]
date: 2026-12-17
---

# The Notes page: scroll and three views

The panel's Notes page scrolls by pixels and shows the notes as **Kartu** (the
default, the old two-column cards), **Daftar** (one 34 dip row per note) or
**Ringkas** (three columns of 44 dip tiles, title and time only). Spec
`docs/superpowers/specs/2026-12-17-notes-view-design.md`, plan beside it,
mockup `docs/design/notes-view.html`.

## Why it paged before

"+N lagi" was not about power or drawing cost. In the v2 panel the wheel turns
the pages, and the Notes page was built before any page could scroll without
clashing with that. Pengingat and the Calendar's day view still page with
"+N lagi": the owner did not take the offer to change them too.

## Decisions

- **The wheel follows Perangkat's rule** ([[devices]]): over the list it scrolls
  40 dip a notch, an end spends the notch, and a list that fits turns the page.
  Over the header, the dots or the panel's edge it always turns the page.
- **The switch is the only control.** Three icons left of "+ Baru", in the look
  of the Calendar's selector, each with a tip. No Settings row, like the
  cleaner's mode.
- **The view is remembered, the position is not.** `notes_view` in
  `config.json` is the island's own setting (`merge_owned`) and goes with the
  settings export. The list starts at the top when the page comes into view,
  after a view switch, and after a saved note (it moves to the top). A delete,
  a pin or a desktop edit keeps the position, clamped to the new end.
- **The time and the picture count are in full `secondary`**: at the old 75 %
  they read 4.03:1 on a card.

## Where it lives

`panel_layout::notes_layout` / `notes_max_scroll` (geometry per view, regions
clipped to the list), `render_panel::paint_notes` (one painter per view),
`src/app_notes.rs` (the scroll, the wheel, the resets), `Hit::NotesView`. The
list's rect sits in `regions.devices_list`, shared with Perangkat and Susun.

## Gotchas

- **`sync_notes` runs at the top of `refresh`, before the draw**, not beside
  `sync_devices` in `sync_timers`. With Windows animations off a page turn
  starts no slide, so `refresh` draws at once and a reset after it would show
  the old position first. `sync_devices` still has that order: with animations
  off Perangkat can keep its old scroll on screen until the next redraw (known,
  not fixed).
- **Daftar's time column is 90 dip** because "hari ini 22.58" is 88.2 dip in
  JetBrains Mono; a test measures it in both fonts.
- **Icons keep a 1.5 dip stroke at every size** ([[studio-icons]]), so at 14 dip
  any gap under about 4 grid units closes up. `ViewCards` has wide gaps for that
  reason, and `ViewCompact`'s tiny rects are filled by the stroke on purpose.
- The test filter for `render_panel.rs` is `ui::render::`: the file is mounted
  as `mod panel` there, so `cargo test render_panel` matches nothing.

## Left to the owner's eye

A real touchpad, the fade on a switch and none with animations off, Kaca, 150 %
scale, and the same view after a restart. `assets/screenshots/notes.png` and
`tour.png` still show the page without the switch; retake them with the next
captures ([[screenshot-capture-script]]). Size: [[exe-size]].
