# Notes page: scroll and three views (design)

Date: 2026-12-17. The owner chose three views with an icon switch after the
clickable mockup in the chat (`docs/design/notes-view.html`, committed with
this spec). The mockup is the visual reference; where it and this text
differ, this text wins.

## Intent

The owner asked why the panel's Notes page pages with "+N lagi" instead of
scrolling, and asked for more ways to see the notes: "bisa list, bisa kyk
sekarang dll."

Why "+N lagi" exists: in the v2 panel the mouse wheel turns the panel's
pages (`docs/superpowers/specs/2026-10-25-dynamic-island-v2-panel-design.md`).
The Notes page was built at the same time, before any page could scroll
without clashing with that rule, so it paged. It was not about power or
drawing cost. Later pages (Clipboard, Notifikasi, Perangkat, Susun) settled
the rule this design reuses: the wheel over a list that has more to show
scrolls it, an end of the list spends the notch, and a list that fits lets
the wheel turn the page as anywhere else.

So: the notes scroll, and the owner can pick one of three views. The view is
remembered.

## Goals

1. The notes list scrolls with the wheel and a touchpad, by pixels, 40 dip a
   notch, like the Perangkat page. The row below the fold shows in part, so
   it is plain there is more.
2. Three views:
   - **Kartu** (the default): today's cards, two columns, 92 dip tall.
   - **Daftar**: one note per 34 dip row: title, a line of the text, the
     time and the pin.
   - **Ringkas**: three columns of 44 dip tiles with the title and the time.
3. A switch of three icons in the page header, left of "+ Baru", drawn like
   the Calendar's Hari / Minggu / Bulan selector. Each icon has a panel tip
   with the view's name and one line on what it shows.
4. The choice is remembered (`notes_view` in `config.json`), survives a
   restart, and goes with the settings export ("Pindah ke PC lain").
5. "+N lagi" goes from the Notes page.
6. The time and the picture count on a note are drawn in full `secondary`.
   Today they are at 75 % and read 4.03:1 on a card, under 4.5:1.

## Non-goals

- Pengingat and the Calendar's day view keep "+N lagi". The owner did not
  take the offer to change them too.
- No keyboard use of the Notes page. It has none today, and the panel never
  takes the focus for it.
- No Settings window entry for the view. The switch on the page is the only
  control, like the cleaner's mode (`clean_mode`).
- No search, sorting, filtering or grouping. Newest first, as today.
- No change to the note editor, the desktop sticky notes, the right-click
  menu, the pin, or the empty text.
- No animated or eased scrolling.

## Anti-goals

The change fails, even if it works, when:

- the wheel over the notes turns the page while the list still has more to
  show (the clash v2 avoided);
- a long scroll that hits the end runs on into the next page;
- anything runs while the panel is idle: a timer, a frame clock, a poll
  (`docs/memory/bata-idle-power-budget.md`);
- any text reads under 4.5:1;
- it needs a new dependency or a web view.

## Constraints

- Rust 2024, Win32 with Direct2D and DirectWrite, Windows 11 x64 only.
- Layout in dip; the renderer's scale handles DPI.
- Both languages (id, en), every surface and accent, the Kaca glass.
- Motion follows the Windows "show animations" setting
  (`SPI_GETCLIENTAREAANIMATION`), as the panel's reveal already does.
- Tests never open a window, never touch `%APPDATA%`, never touch the real
  clipboard.
- Coding workers run only focused `cargo test --locked <filter>` runs. Never
  `cargo fmt` (the repo is not rustfmt-clean). Never stop or start the
  owner's running Vale.

## Approaches considered

1. **Pixel scroll like Perangkat (chosen).** The scroll is a dip offset;
   `wheel_scroll` (`src/app_devices.rs`) moves it `delta / 120 × 40` dip and
   clamps it; the list is clipped to its rect, and a 3 dip thumb shows the
   position. Touchpads send small deltas, so they scroll smoothly with no
   animation. It reuses the code and the feel of two pages that already
   scroll, keeps the part-shown row at the bottom, and redraws only when the
   wheel moves.
2. **Row steps like Clipboard.** Each notch moves one row. In Kartu a row is
   101 dip, so each notch jumps a whole row of cards, and the part-shown row
   that says "there is more" is lost. Rejected.
3. **Animated glide.** Each notch eases to its target over a few frames. It
   needs the frame clock running while it moves, and touchpads are smooth
   already. Rejected.

## What the owner sees

### The header

```
 Notes                          [▦ | ☰ | ▪▪▪]  [+ Baru]  [⚙]
 ┌──────────────────────────────────────────────────────┐
 │ the list: 520 × 226 dip, clipped, scrolls             │ ▌ thumb
 │                                                        │
 └──────────────────────────────────────────────────────┘
                         • • • ● • • • • •
```

- The title keeps the left. Its rect ends 8 dip before the switch.
- The switch: three 30 × 22 dip buttons in one raised track (`raised`,
  radius `radius::CONTROL`), `SEG_PAD` (2 dip) of track each side; the
  track's right edge is 8 dip left of "+ Baru". The active button gets the
  Calendar selector's plate (`raised_hi`, inset 2 dip top and bottom, radius
  `radius::SEGMENT`). Its icon is `text`; the other two are `secondary`.
  Icons are 14 dip.
- "+ Baru" and the Settings button do not move.
- The switch shows in every state, an empty list included. A click on an
  empty list only changes and remembers the view.

### Kartu

Today's card, unchanged except where noted:

- two columns, card width `(list.w - 9) / 2`, height 92 dip, 9 dip gaps
  both ways, newest top left;
- every note is a card (no paging); the list's content height is
  `rows × 92 + (rows - 1) × 9`;
- with the list 226 dip tall, two rows show whole and the third shows its
  top 24 dip;
- the time and the picture count at full `secondary` (was 75 %).

### Daftar

- One row per note, the list's full width, 34 dip tall, a 1 dip hairline in
  `column` at the foot of each row, as Pengingat's rows have (the mockup's
  hairline is a little brighter; follow Pengingat).
- Left to right: the title (`body_medium`, at most 55 % of the room left of
  the time), 10 dip gap, one line of the text (`note_snippet`, `secondary`,
  12 dip, trimmed with an ellipsis, takes what is left), the picture mark
  when the note has pictures (icon 12 dip and count, `secondary`), the time
  (caption 10.5, `secondary`, right-aligned in a 90 dip column, wide enough
  for "hari ini 22.58" in JetBrains Mono), and the pin
  (22 dip, centred on the row, 6 dip after the time, flush with the list's
  right edge).
- An empty note's title is "Catatan kosong" (`Key::StickyEmpty`) in
  `secondary`, as on a card. No text line then.
- Six rows show whole; the seventh shows its top 22 dip.

### Ringkas

- Three columns, tile width `(list.w - 16) / 3`, height 44 dip, 8 dip gaps
  both ways, `raised` fill, radius 12.
- The title (`body_medium`) at (11, 6) inside the tile, 17 dip tall, ending
  33 dip before the tile's right edge; the time (micro 9.5, `secondary`) at
  (11, 24), 13 dip tall; the pin (22 dip) at the tile's right minus 27, top
  plus 11.
- No text line and no picture mark: title and time only is the point of
  this view.
- Twelve notes show whole; the fifth row shows its top 18 dip.

### All three views

- The pin keeps its look and colours (the accent while the note is on the
  desktop), its tip and its click.
- A click on a card, row or tile opens the note in the editor; a right click
  gives the one-item menu, as today (`note_card_menu_target` reads the hit,
  so it needs no change).
- Cards, rows, tiles, pins and hairlines are clipped to the list rect.
  Their click regions are clipped the same way (like Perangkat's
  `clipped(r, l.list)`): a card half under the header takes clicks only on
  its visible half.
- The empty text stays: "Belum ada catatan. Klik + Baru untuk menulis." /
  "No notes yet. Click + New to write one."
- Paint with the same helpers as today's cards and Pengingat's rows
  (`set_raised`, `text2`, `text_colored`, `icon_colored`), so the Kaca glass
  and every surface keep working without new colour code.

### The thumb

As on Perangkat: shown only while the list overflows; 3 dip wide
(`CLIP_SCROLLBAR_W`) at the list's right edge plus 6; height
`list.h² / (list.h + max)` clamped between 24 and `list.h`; top
`list.y + (list.h - h) × scroll / max`; `secondary` at 0.55. It shows the
position only and cannot be dragged, like Perangkat's.

### The tips

| Hit | Name | Second line |
|---|---|---|
| Kartu | Kartu / Cards | Judul, dua baris isi dan waktu, dua kolom. / Title, two lines and the time, in two columns. |
| Daftar | Daftar / List | Satu catatan per baris. / One note per line. |
| Ringkas | Ringkas / Compact | Judul dan waktu saja, tiga kolom. / Title and time only, in three columns. |

Same 500 ms rest and look as the panel's other tips (`panel_tips.rs`).

## The wheel and the touchpad on the Notes page

| Where | What happens |
|---|---|
| Over the list, the list has more than fits | The list scrolls 40 dip a notch; a touchpad's small deltas scroll in proportion. |
| Over the list, at the top or the bottom | The notch is spent: nothing moves, the page does not turn. |
| Over the list, everything fits (or no notes) | The page turns, as today. |
| Over the header, the dots, the thumb or the panel's edge | The page turns, as today. |
| A sideways swipe, the dock | Unchanged: they turn the page from anywhere. |

This is the Perangkat rule, so `on_wheel` gets one more branch beside
Perangkat's and Susun's, before the volume and page fallbacks.

As on Clipboard, Notifikasi and Perangkat today, a fast spin through the
pages that lands on Notes with the pointer over a list that overflows goes
on to scroll the list. The mockup told the owner this ("roda di atas catatan
tidak lagi pindah halaman").

## Remembered, and where the list starts

- `notes_view` in `config.json`: "Cards" (the default), "List" or "Compact",
  read by name in any case; any other value or a config without it reads as
  Cards. It is the island's own setting: `merge_owned` keeps the island's
  value over the file, as for `clean_mode`. It is in the settings export
  (`config_transfer::EXPORTED`).
- The scroll position is not remembered. The list starts at the top:
  - each time the Notes page comes into view (the panel opens on it, or the
    page turns to it), as Perangkat does in `sync_devices`;
  - after a view switch;
  - after the note editor saves a change, since that note moves to the top.
- Any other change to the list (a delete, a pin, a desktop note's edit, a
  sync) keeps the position, clamped to the new end. The layout also clamps
  the scroll it is given, so the strip coming over the page never shows
  past the end.
- A closing panel fades out with the position it had: nothing resets the
  scroll on close; the next showing does.

## Motion

- A view switch uses the panel's existing in-place reveal
  (`RevealDir::Fade`, 160 ms). With Windows animations off it switches at
  once, as every reveal does.
- Scrolling is not animated.
- Nothing new runs at idle. The wheel redraws only when the scroll changed,
  as `devices_wheel` does.

## The icons

Three new icons in `src/ui/icons.rs`, line only (no duotone), on the set's
24-unit grid with its fixed 1.5 dip stroke. That fixed stroke is why the
shapes below have wide gaps: at 14 dip one unit is 0.58 dip, and any gap
under about 4 units closes up.

| Icon | Shape (24-unit grid) | Reads as |
|---|---|---|
| `ViewCards` | four rects 6.75 × 5.75, radius 1.5, at (3, 4), (14.25, 4), (3, 14.25), (14.25, 14.25) | four open boxes |
| `ViewList` | path `M4 6h1M4 12h1M4 18h1M9 6h11M9 12h11M9 18h11` | three rows with bullets |
| `ViewCompact` | six rects 2.4 × 2.4, radius 0.6, at x 4.3, 10.8, 17.3 and y 7.3, 14.3 | six small solid tiles |

The `ViewCompact` rects are small enough that the stroke fills them: solid
tiles on purpose, so they read apart from Kartu's open boxes. The mockup
draws the same shapes with a non-scaling 1.5 px stroke; they were checked at
14 px and 21 px on dark and light. The builder may tune a shape by up to a
unit after looking at the demo scenes, keeping the three ideas.

## Copy

New i18n keys (names are the builder's):

| Use | id | en |
|---|---|---|
| Kartu's name | Kartu | Cards |
| Daftar's name | Daftar | List |
| Ringkas's name | Ringkas | Compact |
| Kartu's tip line | Judul, dua baris isi dan waktu, dua kolom. | Title, two lines and the time, in two columns. |
| Daftar's tip line | Satu catatan per baris. | One note per line. |
| Ringkas's tip line | Judul dan waktu saja, tiga kolom. | Title and time only, in three columns. |

Unchanged: "Notes", "Baru" / "New", the empty text, the pin's tips, the
time labels (`note_time_label`).

## Code layout (builder may adjust)

- `src/config.rs`: a `named_enum!` `NotesView { Cards, List, Compact }`, the
  `notes_view` field with its default, `merge_owned`, the full-`Config` test
  literal, and a test in the style of
  `cleaner_settings_default_and_belong_to_the_island`.
- `src/config_transfer.rs`: `"notes_view"` in `EXPORTED`.
- `src/model.rs`: `Hit::NotesView(NotesView)` in, `Hit::NotesMore` out;
  `Event::NotesViewSetting(NotesView)` (startup); `Effect::SaveNotesView`.
- `src/state.rs`: a `notes_view` field set by the event; the hit sets it and
  emits the effect, and a click on the active view does nothing (as
  `CleanMode`). `notes_page` goes everywhere: the field, its reset on close,
  `ShownPanel`, the getter, the hit arm and its test. The linger tests that
  click `Hit::NotesMore` as a neutral in-panel click use
  `Hit::RemindersMore` instead.
- `src/ui/motion.rs`: `SubView.notes_page` becomes `notes_view`; a change on
  `Page::Notes` gives `RevealDir::Fade`.
- `src/ui/panel_layout.rs`: Notes gets its own layout struct (header, the
  switch's track and three buttons, "+ Baru", the list rect, the placed
  items, the thumb, the max scroll). `ListLayout` stays for Pengingat.
  `notes_layout` takes the view and the scroll, and a `notes_max_scroll`
  sits beside it for the wheel. Per-view pin rects. `regions` clips like
  Perangkat. `NOTE_ROWS` goes; `chunk`, `LIST_MORE_GAP` and `LIST_MORE_W`
  stay (the Calendar day stack and Pengingat use them). The test generator
  (`all_layouts`) and the drawn-rects test cover every view.
- `src/ui/render_panel.rs`: the switch (the Calendar selector's paint with
  icons), the three views, the clip, the thumb. `NOTE_TIME_ALPHA` goes.
- `src/ui/render.rs`: `Frame.notes_page` becomes `notes_view` and
  `notes_scroll`. The list rect joins the renderer's scroll-list region
  (today `regions.devices_list`, already shared by Perangkat and Susun; the
  builder may rename it).
- `src/app.rs` (or a small `app_notes.rs`): the scroll offset and its resets,
  `notes_wheel` (the `devices_wheel` pattern, reusing `wheel_scroll`), the
  `on_wheel` branch, the startup event, the save effect.
- `src/ui/panel_tips.rs`: `has_tip` and `tip_for` for `Hit::NotesView`.
- `src/i18n.rs`: the keys above.
- `src/ui/icons.rs`: the three icons.
- `src/ui/demo.rs`: scenes for each view with 30 notes, Kartu scrolled part
  way (the clip and the thumb), Daftar with a picture note, and the strip
  over the page.

## Testing

All pure; nothing opens a window.

- Layout, per view: item rects and sizes, content height, max scroll for 0,
  1, 3, 13 and 30 notes, with and without the strip; the part-shown row; the
  switch's rects sit left of "+ Baru" with the gaps above and do not overlap
  the title.
- Regions: clipped to the list; nothing outside it takes a click; a pin half
  out of view takes clicks only on its visible part; each view's hits are
  present.
- The thumb's size and place at the top, middle and end; none when it fits.
- `wheel_scroll` at the ends with the new max (spent notch, clamping).
- State: the hit sets the view and emits the save once; the active view
  emits nothing; the startup event sets it without saving.
- Motion: a view change on Notes is a Fade; nothing else on Notes reveals.
- Config: default, an old config without the key, any case, a typo, the
  saved name, `merge_owned`; the export classification test passes with the
  new key.
- Tips: each view's name and line, in both languages.
- i18n: the new keys in both languages (the existing completeness tests).

Focused filters only, for example `cargo test --locked notes`,
`cargo test --locked panel_layout`, `cargo test --locked config`.

## Left to the builder

- The names of types, fields, keys and helpers.
- Whether the scroll lives in `App` (as Perangkat's) or in `State`; this
  design assumes `App`, which keeps `State` free of layout numbers.
- Pixel tweaks within a dip or two, and the icon tuning above.
- How the editor-save reset is wired (after `save_note`'s change, or
  through the effect path).

## Calls made in the brainstorm (owner to check)

1. Kartu is the default, so nothing looks different until a view is picked.
2. The switch shows even with no notes.
3. Ringkas shows no picture mark and no text line.
4. The list goes back to the top on every showing of the page, on a view
   switch, and after the editor saves. It never remembers a position.
5. The view goes with the settings export.
6. The tips get a second line (what the view shows), like most panel tips.
7. The time and the picture count go to full `secondary` in all three views,
   Kartu included. They will look a little brighter than today.

## Docs at finish

- A new memory note `docs/memory/notes-view.md` (the views, the wheel rule
  on Notes, the resets, the icons' stroke limit), linked from
  `docs/memory/index.md`; the Notes card section of
  `docs/memory/panel-pages.md` points to it.
- `README.md`: the "Reminders, Notes, Pomodoro" row mentions that notes
  scroll and come in three views.
