---
tags: [decision, settings, search]
date: 2026-12-04
---

# Settings search

A "Cari pengaturan" / "Search settings" field sits in the Settings sidebar
under the logo (top 64, 32 high, nav width); `NAV_Y` moved to 108 so the ten
sections still fit 720x520. Spec:
`docs/superpowers/specs/2026-12-04-settings-search-design.md`.

- **The index is the layout.** `Builder::row_text` / `row_text_lines` record
  every setting row into `Layout.search_rows` (`RowEntry`: card eyebrow as
  written, label, description, rect). `ui/settings_search.rs::build_index`
  lays out every section in a clean state (no editor, form, drag, import,
  scroll; Widgets twice: gallery and Catatan tempel) in both languages and
  pairs rows by order; a page whose row count differs between languages is
  indexed in the shown language only. A new row is searchable with no list
  to update. Rows not drawn through `row_text` are not indexed.
- **Card title:** `eyebrow()` sets a pending title, `card()` takes it; a
  second card under one eyebrow has none, so its place shows the section only.
- **Matching:** lowercase, every query word must appear in label, desc, card
  or section (either language); rank 0 label starts with the first word,
  1 a label word starts with a word, 2 label contains, 3 card/section,
  4 description; stable within a rank; same section+sticky+card+label once.
- **Overlay, not a section switch:** typing never runs section cleanup; the
  section's EDITs hide but keep their text, its scroll is kept apart from the
  results' scroll, Esc/✕ restore it exactly. Opening a result runs the
  cleanup (`leave_section_state`, also for the same section, closes the
  own-shortcut form), scrolls with `scroll_to_row` one row under the
  viewport top, and draws a 1.2 s accent ring (one-shot `TIMER_SEARCH_RING`
  6; cleared by click, wheel or section change). Index built on the first
  non-empty query, dropped on every model update.
- **Keys:** Ctrl+F from the window or any EDIT (its WM_CHAR 0x06 swallowed),
  ↑ ↓ clamp, Enter opens, Esc clears then closes; Up/Down are swallowed
  while searching so they never step sections; Tab from the window goes to
  the search field first.
- **Match emphasis** is coloured, not bold: `Font::Label` is already heavy
  and bold 700 was invisible. The colour is the palette's tag ink (accent
  mixed toward the text), because the plain accent is about 4.3:1 on a light
  card; a test holds >= 4.5:1 for every accent in light, warm dark and
  Terminal dark.
- **i18n names:** `Key::SearchHint` / `SearchEmptyHint` already belonged to
  the quick search, so the Settings ones are `SettingsSearchHint` /
  `SettingsSearchEmptyHint`.
- **Demo:** `cargo run -- --settings search:notch` opens with the field filled.
  Keystrokes from a script do not reach the window (foreground lock); post
  `WM_KEYDOWN` to the EDIT (id 105) or `WM_LBUTTON*` to the window, and
  capture with `PrintWindow`.

Related: [[settings-structure]], [[settings-spacing]], [[settings-window-size]]
