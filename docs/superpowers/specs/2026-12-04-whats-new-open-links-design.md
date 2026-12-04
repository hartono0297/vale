---
tags: [spec, settings, whats-new]
date: 2026-12-04
---

# What's new: "Buka ›" links to the setting

## Why

The owner asked: every patch note should have a button that takes you to the
menu the note talks about. Today the "Apa yang baru" card (Settings → Tentang,
the latest 3 versions) only says where a feature lives ("Pilih di Pengaturan →
Tampilan → Notch"); the user then has to find it by hand. The owner's reason: so the user knows
what the feature is and where its setting lives. So every point that names a
Settings place gets a link, not only each version's headline point.

## Goals

- A point that names a Settings place or a setting gets an accent text link
  **"Buka ›" / "Open ›"** at its right (look A, picked by the owner).
- A click goes to that setting: the section (and the Catatan tempel sub-page
  when the row is there), scrolled so the row is in view, with the same 1.2 s
  accent ring the Settings search draws.
- A link can never silently point nowhere: a test fails when a target row is
  gone or renamed.

## Non-goals

- Points with no Settings menu (a story, a fix, something opened from the
  island's panel such as right-click shelf card → Tanda tangani) get no link.
- No links into the island's panel, the tray or other windows; Settings only.
- No change to the "Diperbarui" notice (it still opens the card).
- Versions older than the three the card shows get no targets (they are never
  drawn); new entries may add them.

## Anti-goals

- A link that opens the wrong section or does not bring the row into view.
- A card taller than today when no point has a link; text running under a link.
- A second copy of the search's "open a row" logic that drifts from it.
- Anything ticking while Settings idles (the ring keeps its one one-shot timer).

## Approaches

1. **Target by the row's label `Key` (chosen).** A point names `(Section,
   Catatan tempel page or not, label Key)`. On click the section is laid out
   clean and the row whose label equals that Key's text in the shown language
   is found in `Layout.search_rows`, which every setting row already fills.
   New rows above it do not break it; a test catches a renamed or removed row.
2. Target by row order. Simple, but a new row above shifts every link. Rejected.
3. A stable id per Settings row. Strongest, but every row needs one: much more
   code for the same result. Rejected.

## Design

- **Table (`src/whats_new.rs`):** `Entry` gets a sparse list
  `go: &[(usize, Go)]`, point index → target; `go: &[]` for entries without
  links. `Go { section: Section, sticky: bool, row: Key }`. Index and target
  hold for both languages (the points are parallel).
- **Targets for the shown entries** (builder confirms each row's label Key):
  - 5.8.0: point 0 (Kaca, Tampilan → Notch) → Appearance, `Key::NotchFill`.
  - 5.7.0: point 0 (Corgi) → Mascot, `Key::MascotLabel`; point 1 (coats) →
    the coat row; point 3 (Bandana) → `Key::CatAccessoryLabel`.
  - 5.6.4: point 0 (1-4 a.m. yawn) → its Mascot row; point 2 (sticky note
    settings page) → Widgets with the Catatan tempel page, its first row;
    point 3 (draw on screen) → Features, `Key::ShotAfterCaptureSetting`.
  - Other points: no link.
- **Card:** a point with a link wraps its text in a width narrowed by the
  link's width plus a gap; the link sits at the right, vertically on the
  point's first line, accent text with a right chevron (the existing
  `Disclosure(false)` / `Link` look, builder's pick of whichever draws "Buka ›"
  without new drawing code). Hover like other links. Points without a link
  wrap as today, so a card with no links lays out exactly as now.
- **Click:** one shared "open row" path used by both a search result and a
  What's new link: leave-section cleanup (also for the same section), switch
  section and sticky page, relayout, `scroll_to_row`, ring, focus to the
  window. The search's `open_result` is refactored onto it, behaviour unchanged.
- **Unresolvable target at runtime** (should not happen past the test): the
  link still shows; the click opens the section at its top with no ring
  (builder's call: checking every target while laying out the card would lay
  out other sections on every frame).
- **Text:** new i18n Key for "Buka" / "Open".

## Tests

- Every `go` in `ENTRIES` (all versions) has an index inside the points and
  resolves to a row in its section, in both languages.
- Layout: in the shown entries each link sits inside the card, right of and not
  over its point's text; points without links unchanged; both languages,
  `Estimate`.
- Clicking a link's hit opens the target section with the row in the viewport
  and the ring on it (the existing search open tests keep passing).

## Left to the builder

The hit shape (`Hit` variant carrying version and point index), exact
spacing, and the coat / sleep / sticky row Keys.
