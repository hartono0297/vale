# What's new "Buka ›" links Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A What's new point that names a Settings place gets an accent "Buka ›" / "Open ›" link that opens Settings at that row with the search's 1.2 s ring.

**Architecture:** `whats_new::Entry` gains a sparse `go` list (point index → `Go { section, sticky, row: Key }`). The About card lays each point out itself and puts a link at the right of a linked point's first line. A click runs the same "open a row" path as a search result; the row is found in the freshly laid-out target section by its label text (`row_order`).

**Tech Stack:** Rust 2024, Win32 + Direct2D; pure layout in `src/ui/settings_layout.rs` (tested with `Estimate`), window state in `src/ui/settings.rs`.

**Spec:** `docs/superpowers/specs/2026-12-04-whats-new-open-links-design.md`

## Global Constraints

- `CARGO_TARGET_DIR=C:\Users\hartono\AppData\Local\vale-target-whats-new-links` for every cargo command.
- Run focused test filters only (never the full suite): `whats_new`, `settings`, `i18n::`. `app::record::tests::a_folder_is_writable_only_when_a_file_can_be_made_in_it` fails on this PC and is not a regression.
- Link copy: "Buka" (Indonesian) / "Open" (English), drawn with a right chevron.
- A card whose shown entries have no `go` lays out exactly as today.
- Ring: the existing `TIMER_SEARCH_RING` one-shot, `SEARCH_RING_MS`; no new timer.
- Settings only: no links into the island panel or other windows.

## Review Focus

- Two consecutive one-line linked points (5.7.0 points 0 and 1): link hit rects must not overlap → Task 2 test `whats_new_links_do_not_overlap`.
- A label shared by two rows in one section (e.g. "Warna"): `row_order` takes the first in drawing order; the target test pins the section's rect landing in the viewport → Task 2 `every_whats_new_target_resolves`.
- Clicking a link while Settings is already on About with the search field filled: the search clears and the target opens → Task 3 `whats_new_link_clears_a_search`.
- Clicking a link whose target is the Catatan tempel page while the Widgets gallery is shown → Task 3 `whats_new_link_opens_the_sticky_page`.
- English layout: "Open ›" is narrower than "Buka ›"; text must still stop before the link in both languages → Task 2 `whats_new_link_sits_right_of_its_text`.

---

### Task 1: Targets in the What's new table

Model: **haiku** (mechanical).

**Files:**
- Modify: `src/whats_new.rs`

**Interfaces:**
- Produces: `pub struct Go { pub section: crate::ui::settings_layout::Section, pub sticky: bool, pub row: crate::i18n::Key }` (`Clone, Copy, Debug, PartialEq`), and `Entry.go: &'static [(usize, Go)]`, sorted by index. Every existing entry gets `go: &[]` except the three below.

- [ ] **Step 1: Write the failing test** in `whats_new::tests`:

```rust
#[test]
fn go_points_inside_the_entry() {
    for e in ENTRIES {
        let mut last = None;
        for (i, _) in e.go {
            assert!(*i < e.id.len() && *i < e.en.len(), "{} point {i}", e.version);
            assert!(last < Some(*i), "{} go not sorted/unique", e.version);
            last = Some(*i);
        }
    }
    let v = |s: &str| ENTRIES.iter().find(|e| e.version == s).unwrap().go.iter().map(|g| g.0).collect::<Vec<_>>();
    assert_eq!(v("5.8.0"), [0]);
    assert_eq!(v("5.7.0"), [0, 1, 3]);
    assert_eq!(v("5.6.4"), [0, 2, 3]);
}
```

- [ ] **Step 2: Run** `cargo test --locked whats_new` → FAIL (no field `go`).

- [ ] **Step 3: Add `Go`, the `go` field and the targets**
  - 5.8.0: `(0, Go { section: Section::Appearance, sticky: false, row: Key::NotchFill })`
  - 5.7.0: `(0, Cat, MascotLabel)`, `(1, Cat, CatColorLabel)`, `(3, Cat, CatAccessoryLabel)` (all `sticky: false`)
  - 5.6.4: `(0, Cat, SleepReminder)`, `(2, Widgets, sticky: true, StickyName)`, `(3, Features, ShotAfterCaptureSetting)`
  - Add one line to the module doc: a point that names a Settings place gets a `go` target; the Settings test checks it resolves.

- [ ] **Step 4: Run** `cargo test --locked whats_new` → PASS.

- [ ] **Step 5: Commit** `feat(whats-new): settings targets per point`

---

### Task 2: Links in the About card

Model: **sonnet**.

**Files:**
- Modify: `src/i18n.rs` (new `Key::WhatsNewOpen => "Buka", "Open"`)
- Modify: `src/ui/settings_layout.rs` (`Hit`, `row_order`, `whats_new_card`, tests)

**Interfaces:**
- Consumes: `whats_new::{Entry, Go}`, `Entry.go`.
- Produces:
  - `Hit::WhatsNewGo { entry: usize, point: usize }` (`entry` = index in `whats_new::ENTRIES`).
  - `pub fn row_order(l: &Layout, label: &str) -> Option<usize>`: index of the first `search_rows` entry whose `label == label`.
  - `pub fn whats_new_target(entry: usize, point: usize) -> Option<whats_new::Go>`.

Layout rule for `whats_new_card` (replaces the `row_text_lines` call): the version label and `record_row` as today; each point wrapped on its own (`"• point"`), in `text_w` when unlinked, in `text_w - link_w - GAP` when linked (`link_w = button_w(&[label], ButtonKind::Disclosure(false))`). Lines step `DESC_LINE_H`; after a linked point add `LINK_POINT_GAP = 6.0`. The link is a `Control::Button` of kind `Disclosure(false)`, right edge `b.g.right`, height 20, vertically centred on its point's first line (line top + 8). Row height = `wrapped_row_h(total lines)` + the added gaps. No links → identical layout to today.

- [ ] **Step 1: Write the failing tests** (`settings_layout` tests, both `Lang`s, `Estimate`):
  - `every_whats_new_target_resolves`: for every entry in `ENTRIES` and every `(i, go)`, lay out `go.section` from `base_for(lang)` (with `sticky_page = go.sticky`, tall window), `row_order(&l, text(lang, go.row))` is `Some(o)` and `scroll_to_row(&l, o)` puts `l.search_rows[o].rect` inside the viewport (same check as `scroll_to_row_brings_a_far_row_into_the_viewport`).
  - `whats_new_card_has_one_link_per_go`: About layout; buttons with `Hit::WhatsNewGo` equal, in order, the `go` pairs of `latest(3)` (entry indexes as in `ENTRIES`); label `text(lang, Key::WhatsNewOpen)`.
  - `whats_new_link_sits_right_of_its_text`: each link rect is inside the last card's rect and every text drawn on the same line band left of it ends before `link.x - GAP + 0.5`.
  - `whats_new_links_do_not_overlap`: no two `WhatsNewGo` rects intersect.
  - The existing `whats_new_card_text_stays_inside_the_card` and `about_has_the_whats_new_card` keep passing.

- [ ] **Step 2: Run** `cargo test --locked settings_layout` → the new tests FAIL.

- [ ] **Step 3: Add the Key, the Hit, `row_order`, `whats_new_target` and the card layout** as above. Wherever an exhaustive `match` on `Hit` needs an arm (tooltips, enabled, etc.), give `WhatsNewGo` the same treatment as a plain link.

- [ ] **Step 4: Run** `cargo test --locked settings_layout` and `cargo test --locked i18n::` → PASS (the i18n label-fit tests must cover the new Key if such a list exists).

- [ ] **Step 5: Commit** `feat(settings): Buka links in What's new`

---

### Task 3: Open the row on click

Model: **sonnet**.

**Files:**
- Modify: `src/ui/settings.rs`

**Interfaces:**
- Consumes: `Hit::WhatsNewGo { entry, point }`, `row_order`, `whats_new_target`, existing `scroll_to_row`, `leave_section_state`, `ring`, `TIMER_SEARCH_RING`.
- Produces:
  - `fn go_to_row(&mut self, section: Section, sticky: bool, find: impl FnOnce(&Layout) -> Option<usize>) -> Section`: the shared tail of today's `open_result` from the nav/content tweens through `start_clock` (cleanup also for the same section, `tile_form = None`, set section and `sticky_page`, relayout at scroll 0, `scroll = scroll_to_row(..)`, relayout, ring + timer). When `find` gives `None`, the section still opens at its top with no ring.
  - `open_result` keeps its search-clearing head and calls `go_to_row(section, sticky, |_| Some(order))`: behaviour unchanged.
  - `fn open_whats_new(&mut self, entry: usize, point: usize) -> Option<Section>`: resolves `whats_new_target`, clears an active search exactly like `open_result` does (`search`, `search_found`, the field text), then `go_to_row(go.section, go.sticky, |l| row_order(l, text(lang, go.row)))`.
  - `After::OpenWhatsNew(usize, usize)`; `Hit::WhatsNewGo { entry, point } => vec![After::OpenWhatsNew(entry, point)]`; the After handler calls a free fn `open_whats_new_link(hwnd, entry, point)` mirroring `open_search_result` (clear search text, form reset rules for Fitur, `SetFocus(hwnd)`, `relayout_and_place`).

- [ ] **Step 1: Write the failing tests** next to the existing search-open tests in `settings.rs` (reuse their state helpers):
  - `whats_new_link_opens_the_row_with_a_ring`: state on About; `open_whats_new(<index of 5.8.0>, 0)` → `section == Appearance`, `ring == Some((Appearance, false, o))` where `o = row_order(&layout, text(lang, Key::NotchFill))`, and that row's rect lies inside the viewport.
  - `whats_new_link_opens_the_sticky_page`: state on Widgets gallery; open 5.6.4 point 2 → `section == Widgets`, `sticky_page == true`, ring set.
  - `whats_new_link_clears_a_search`: a query set and results showing; open 5.7.0 point 0 → `search.is_none()`, field text empty, `section == Cat`.
  - `whats_new_hit_posts_open`: the hit→After mapping gives `[After::OpenWhatsNew(e, p)]`.
  - Existing `open_result` tests keep passing unchanged.

- [ ] **Step 2: Run** `cargo test --locked settings::` → new tests FAIL.

- [ ] **Step 3: Implement `go_to_row`, refactor `open_result`, add `open_whats_new`, the After variant and its handler.**

- [ ] **Step 4: Run** `cargo test --locked settings` and `cargo test --locked whats_new` → PASS; `cargo build --release --locked` succeeds.

- [ ] **Step 5: Commit** `feat(settings): What's new links open their row`

---

### After the tasks (controller)

- Whole-branch review on **opus**.
- Look at it: `cargo run --release -- --settings about` (and `en`), screenshot the card, click a link.
- Merge into `main`, focused tests on `main` (`whats_new`, `settings`, `i18n::`), update `docs/memory/whats-new.md` + index line, commit "docs: update memory and README", push `main`, remove the worktree, branches and the target folder.
