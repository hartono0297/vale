---
tags: [spec, settings, search]
date: 2026-12-04
---

# Settings search

## Why

The Settings window has ten sections and well over a hundred rows. To change
one setting the user has to guess which section holds it ("is Lirik under
Fitur or Tampilan?"). The owner asked for search in Settings: type a word and
land on the setting. The owner left the exact UI and UX to the builder; the
calls below are the session's, approved by the owner with this document.

## Goals

- A search field always visible in the sidebar. Typing shows matching
  settings at once; opening one goes to its section, scrolls to its row and
  marks it briefly.
- Finds a setting by its row label, its description, its card title or its
  section name, in Indonesian or English, whichever language is shown.
- Works from the keyboard alone: Ctrl+F, type, arrows, Enter.
- The index follows the real Settings pages, so a row added later is found
  without anyone updating a list.

## Non-goals

- No fuzzy or typo-tolerant matching, no synonyms list.
- No search inside the island's panel or the tray; Settings only.
- No search history, no recent searches.
- No filtering of the current page in place (dimming rows that don't match).

## Anti-goals (a failure even if it "works")

- A hand-kept list of settings that drifts from the real rows.
- A result that opens the wrong section or does not bring the row into view.
- Anything running while the Settings window idles (no timer left ticking;
  [[bata-idle-power-budget]]).
- Breaking an existing row's `Hit`, `Action` or layout test, or the 720x520
  minimum window.

## Approaches considered

1. **Index built from the layout (chosen).** `Builder::row_text` (89 calls,
   every setting row) also records the row: label, description, the current
   card eyebrow, the section, and its rect. The index is built by laying out
   every section. It cannot drift from the pages, and the rect gives the
   scroll target for free.
2. **Hand-written table** of `Key`s with section and card. Simple and exact,
   but every new row must be added by hand; it drifts. Rejected (anti-goal).
3. **Filter in place:** dim non-matching rows on the current page and show
   match counts on the sidebar sections. Feels light, but the user still has
   to hop between sections; more drawing changes. Rejected.

## Design

### Look

- **Field:** in the sidebar under the logo and "Vale", above the section
  list, the nav's width (`NAV_W`), 32 dip high, the Settings field style
  (rounded, field fill). A search glyph at its left (`Icon` search; add one if
  none exists, drawn in the existing icon style), placeholder "Cari
  pengaturan" / "Search settings". When the field has text, a small ✕ at its
  right clears it. Tooltip on the field: "Ctrl+F".
- **Nav moves down** by the field's height plus a gap so the ten sections still
  fit the 520 dip minimum height with a bottom margin (today the list ends at
  452; it may end near 492). Layout tests that pin nav positions are updated,
  not deleted.
- **Results page** (while the field has text, after trimming): the content
  column's title reads "n hasil" / "n results" (singular "1 hasil" /
  "1 result"). Below it one card with a row per result, divided like other
  list rows:
  - left: the row label (Font::Label, primary), the description under it
    (Font::Desc, secondary) when the row has one; the matched part of the
    label is drawn bold or in the accent colour (builder's choice of the
    two, whichever the text drawing supports simply);
  - right: where it lives, "Tampilan › Notch" (section › card eyebrow;
    section only when the row has no card title), Font::Desc, secondary,
    truncated before the label is;
  - the keyboard-selected row has the hover fill; the pointer hover looks the
    same.
  - A footnote under the card: "↑ ↓ pilih · Enter buka · Esc hapus" /
    "↑ ↓ select · Enter open · Esc clear".
  - The results page scrolls like any long section (viewport, wheel,
    scrollbar); arrow keys keep the selected row in view.
- **No match:** no card; a centred line "Tidak ada pengaturan untuk "xyz"" /
  "No settings match "xyz"" and under it, secondary, "Coba kata lain, misalnya
  notch atau lirik" / "Try another word, like notch or lyrics".
- **Sidebar while searching:** no section is shown selected.

### What is searched

- Every row that goes through `row_text` (and `row_text_lines`) in every
  section, plus the rows of the Catatan tempel sub-page (laid out with
  `sticky_page` on). Each entry keeps: section, sub-page flag, card eyebrow
  text (the last `eyebrow` before the row, if the card has one), label,
  description (if any, not chips), and the row's rect in content
  coordinates.
- Section names and card eyebrows are searched too, but they lead to rows:
  typing "notch" lists every row in the Notch card. A section name match
  lists that section's rows.
- **Both languages:** the index holds each entry's text in the shown
  language and in the other one (lay each section out twice, once per
  `Lang`, and pair rows by order within a section). If a section yields a
  different row count in the two languages, that section is indexed in the
  shown language only. Results always display in the shown language.
- Descriptions that show live values (a folder path, "Ikuti kucing · Laut")
  are indexed as shown; that is acceptable.
- The index is built when the field first gets text and rebuilt when the
  Settings model changes while searching (a toggle flip can change a
  description); building is the same work as laying out each section once
  per language, done on the UI thread.

### Matching and order

- Case-insensitive; Indonesian and English need no accent folding, but fold
  ASCII case only (`to_lowercase` on both sides is fine).
- The query is split on whitespace; every word must appear somewhere in the
  entry's label, description, card eyebrow or section name (either
  language). An empty or all-space query means "not searching".
- Order: (1) label starts with the first word, (2) a label word starts with
  a query word, (3) label contains a query word, (4) card or section name
  matches, (5) description only. Within a rank, Settings order (section
  order, then top to bottom).
- Duplicates (the same label in the same card) are shown once.

### Keyboard and pointer

- **Ctrl+F** anywhere in the Settings window focuses the field and selects
  its text. Typing into the field updates results on every change
  (`EN_CHANGE`).
- **↓ / ↑** in the field move the selection through the results (clamped,
  no wrap). The first result is selected after every change.
- **Enter** opens the selected result. Click opens the clicked one.
- **Esc** in the field: with text, clears it (back to the section shown
  before searching); when empty, behaves as today (closes the window).
- Clicking a sidebar section while searching clears the field and goes
  there.
- Tab order: the field is reachable with Tab like the other fields; the
  builder fits it into the existing Tab handling without changing where Tab
  goes on each section today, except that the search field may come first.

### Searching is an overlay, not a section switch

- Typing in the field does **not** leave the current section: no
  `switch_section`, no cleanup. A search flag (the query being non-empty)
  replaces what the content column draws with the results page. Fitur's
  template editor, the own-shortcut form and its typed text, the Catatan
  tempel sub-page, a pending import file and the section's scroll all stay
  as they were.
- While the results show, the section's native EDITs are hidden (they would
  sit over the results) but keep their text; clearing the search (Esc, ✕)
  puts the section back exactly as it was, scroll included, EDITs shown
  again. A hotkey recording in progress is stopped when the field takes
  focus, as any click outside the recording field does today.
- The results page has its own scroll, reset to 0 on every query change.

### Opening a result

- Opening a result **is** a section switch, with the same cleanup as clicking
  that section in the sidebar today (editor closed, form reset, import
  cancelled, scroll reset), **also when the target is the section already
  shown** (`switch_section` returns early for the same section; opening a
  result needs a path that runs the cleanup anyway). Whatever leaving Fitur
  or Panel does today with an open editor or form, opening a result does the
  same; nothing new is asked.
- The Widget page shows the sub-page that holds the row: the Catatan tempel
  page for its rows, the gallery for the gallery's rows.
- **The index is laid out in a clean state** for every section (editor and
  form closed, no import pending, scroll 0, gallery for Widget plus a
  separate layout with `sticky_page` on). Each entry stores its section,
  sub-page and its order among that page's rows, not a rect to trust. After
  switching, the scroll target is found in the live layout by that order.
- Then: clears the field, switches to the result's section, then scrolls so the row sits in view with a little room above it
  (about one row from the viewport top; clamped to the scroll range; no
  scroll when the section does not scroll).
- The row gets an accent ring (the card's row rect, `CONTROL_RADIUS`,
  1.5 dip accent stroke) for about 1.2 s, then it goes. Use one one-shot
  timer to remove it; a short fade-out is welcome only if the window's
  existing content-fade machinery can do it without a new continuous timer.
  With reduced motion, no fade. Any click, scroll or section change removes
  it early.
- The row's own control is not activated; keyboard focus returns to the
  window (not the field) so arrow keys and Enter don't act on a stale search.

### Text (i18n)

New `Key`s, both languages: the placeholder, the result count (singular and
plural), the empty line, its hint, the keys footnote, the ✕ tooltip
("Hapus pencarian" / "Clear search"), and the field tooltip. Wording above;
the builder may shorten to fit the measured widths, and the existing
label-fits tests must cover the new texts.

## Constraints

- Rust 2024, Win32 + Direct2D; Settings is `ui/settings.rs` (window, native
  EDITs, keys), `ui/settings_layout.rs` (pure layout, tested), `i18n.rs`.
- The layout stays pure and tested in both languages with `Estimate`.
- Native EDIT for the field, like `Field::TileName`; it never scrolls (it is
  in the sidebar) and must not be hidden by the content fade.
- Window minimum 720x520 must still fit the sidebar.
- `cargo test --locked`; the Z: drive test
  `app::record::tests::a_folder_is_writable_only_when_a_file_can_be_made_in_it`
  fails on this PC and is not a regression.
- A parallel session (`kaca-fixes`) may change `src/ui/render.rs` and
  `src/ui/glass*.rs`; this work should not need those files.

## Left to the builder

- How the index is stored (a `Vec` in the window state, rebuilt as above).
- Exact dip values of the field, gaps and the result row height, within the
  spacing rules of [[settings-spacing]].
- Bold vs accent for the matched part of the label.
- Whether `--settings` demo gets a way to open with a query (useful for
  checking; e.g. `--settings search:notch`).
