# Settings Search Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A search field in the Settings sidebar that finds any setting row by label, description, card title or section name (Indonesian or English) and opens it scrolled into view with a short accent ring.

**Architecture:** `Builder::row_text` / `row_text_lines` record every setting row into `Layout.search_rows`. A new pure module `ui/settings_search.rs` lays out every section in a clean state in both languages to build the index and ranks matches. `settings_layout.rs` draws the sidebar field and a results page when `State.search` is set; `settings.rs` owns the native EDIT, keys, and opening a result.

**Tech Stack:** Rust 2024, Win32 (`windows` crate), Direct2D/DirectWrite. Tests: `#[cfg(test)]` modules in `src/**`.

**Spec:** `docs/superpowers/specs/2026-12-04-settings-search-design.md`

## Global Constraints

- Every build and test runs with `CARGO_TARGET_DIR=C:\Users\hartono\AppData\Local\vale-target-settings-search` (PowerShell: `$env:CARGO_TARGET_DIR='C:\Users\hartono\AppData\Local\vale-target-settings-search'`).
- Test command: `cargo test --locked` (filter by test name where a step says so). `app::record::tests::a_folder_is_writable_only_when_a_file_can_be_made_in_it` always fails on this PC; it is not a regression.
- Window minimum stays 720x520 (`CLIENT_W`, `CLIENT_H`); the ten sections must fit the sidebar with a bottom margin at that height.
- Layout stays pure and tested in both `Lang::Id` and `Lang::En` with `Estimate`.
- No continuous timer while Settings idles; the ring uses one one-shot timer (and the existing `anims`/frame clock only if fading).
- Do not touch `src/ui/render.rs` or `src/ui/glass*.rs` (a parallel session edits them).
- Every existing `Hit`, `Action`, `SettingsAction` keeps its behaviour; existing layout tests are updated only where the nav moved, never deleted.
- Copy (exact): placeholder "Cari pengaturan" / "Search settings"; count "1 hasil" / "1 result", "{n} hasil" / "{n} results"; empty `Tidak ada pengaturan untuk "{q}"` / `No settings match "{q}"`; empty hint "Coba kata lain, misalnya notch atau lirik" / "Try another word, like notch or lyrics"; footnote "↑ ↓ pilih · Enter buka · Esc hapus" / "↑ ↓ select · Enter open · Esc clear"; clear tip "Hapus pencarian" / "Clear search"; field tip "Cari pengaturan (Ctrl+F)" / "Search settings (Ctrl+F)".
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. A query with extra spaces or mixed case ("  NOTCH  lebar ") — expected: same results as "notch lebar". Test in Task 3 (`find_ignores_case_and_extra_spaces`).
2. The other language ("lyrics" while the UI is Indonesian) — expected: finds "Lirik di notch", shown in Indonesian. Test in Task 3 (`find_matches_the_other_language_and_shows_the_shown_one`).
3. A row on the Catatan tempel sub-page or on a section that scrolls (Fitur, far down) — expected: the result opens the sub-page and the row lands inside the viewport. Tests in Task 2 (`scroll_to_row_brings_a_far_row_into_the_viewport`) and Task 3 (`index_has_the_sticky_page_rows`).
4. Typing while Fitur's template editor or Panel's own-shortcut form is open, then Esc — expected: the editor/form and scroll are exactly as before. Covered by Task 5's manual check list (window state, not unit-testable in the pure layout) plus Task 4 test `searching_lays_out_no_section_fields`.
5. Many results at 720x520 — expected: the results page scrolls and the selected row stays in view. Test in Task 4 (`results_page_scrolls_and_keeps_the_selected_row_in_view`).

---

### Task 1: Search copy (i18n)

**Files:**
- Modify: `src/i18n.rs` (add `Key`s in the `Key` table next to `SecAbout`, helpers near `tr_used`)

**Interfaces:**
- Produces: `Key::SearchHint`, `Key::SearchTip`, `Key::SearchClear`, `Key::SearchEmptyHint`, `Key::SearchKeys`; `pub fn search_count(lang: Lang, n: usize) -> String`; `pub fn search_empty(lang: Lang, query: &str) -> String`.

- [ ] **Step 1: Write the failing test** (in `i18n.rs` tests)

```rust
#[test]
fn search_texts_in_both_languages() {
    assert_eq!(text(Lang::Id, Key::SearchHint), "Cari pengaturan");
    assert_eq!(text(Lang::En, Key::SearchHint), "Search settings");
    assert_eq!(search_count(Lang::Id, 1), "1 hasil");
    assert_eq!(search_count(Lang::En, 1), "1 result");
    assert_eq!(search_count(Lang::Id, 12), "12 hasil");
    assert_eq!(search_count(Lang::En, 12), "12 results");
    assert_eq!(search_empty(Lang::Id, "xyz"), "Tidak ada pengaturan untuk \"xyz\"");
    assert_eq!(search_empty(Lang::En, "xyz"), "No settings match \"xyz\"");
}
```

- [ ] **Step 2: Run it, expect a compile failure** — `cargo test --locked search_texts_in_both_languages`
- [ ] **Step 3: Add the keys and the two helpers** with the exact copy from Global Constraints.
- [ ] **Step 4: Run it, expect PASS**, then the whole `i18n` module tests (`cargo test --locked i18n::`).
- [ ] **Step 5: Commit** `feat(settings): search copy`

### Task 2: Rows recorded by the layout, search types, scroll target

**Files:**
- Modify: `src/ui/settings_layout.rs` (`Builder`, `card`, `eyebrow`, `row_text`, `row_text_lines`, `Layout`, `scroll`, new types and fn near `CardId`)

**Interfaces:**
- Produces:
  ```rust
  /// One setting row as drawn: its card's title (as written, not uppercased),
  /// label, description (lines joined with " "; none for a chip or no desc)
  /// and the row's rect (card x/w, row top, row height), scrolled with the content.
  #[derive(Clone, Debug, PartialEq)]
  pub struct RowEntry { pub card: Option<String>, pub label: String, pub desc: Option<String>, pub rect: Rect }
  // Layout gains: pub search_rows: Vec<RowEntry>
  /// One result as the results page shows it.
  #[derive(Clone, Debug, PartialEq)]
  pub struct SearchHit { pub label: String, pub desc: Option<String>, pub place: String, pub mark: Option<std::ops::Range<usize>> } // byte range in label
  #[derive(Clone, Debug, Default, PartialEq)]
  pub struct SearchView { pub query: String, pub hits: Vec<SearchHit>, pub selected: usize, pub scroll: f32 }
  // State gains: pub search: Option<SearchView>   (None = not searching)
  /// The scroll that puts row `order` of an unscrolled layout one ROW_H below VIEW_TOP, clamped to 0..=scroll_max (0 when the section does not scroll).
  pub fn scroll_to_row(l: &Layout, order: usize) -> f32
  ```
- Card title tracking: `eyebrow` stores the plain title in a pending slot; `card()` moves the pending slot into the current card title (`None` for an untitled card). Row rect height: `ROW_H` for `row_text`, `wrapped_row_h(lines.len())` for `row_text_lines`.
- Every place that builds a `State` (tests' state helper, `settings.rs::state`, demo) sets `search: None`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn every_row_is_recorded_with_its_card_title() {
    for lang in [Lang::Id, Lang::En] {
        let s = state_in(lang); // the module's existing test State helper
        let l = layout(Section::Appearance, &s, &Estimate);
        let font = l.search_rows.iter().find(|r| r.label == text(lang, Key::UiFont)).unwrap();
        assert_eq!(font.card.as_deref(), Some(text(lang, Key::CardIsland)));
        assert!(l.search_rows.iter().all(|r| !r.label.is_empty()));
    }
}

#[test]
fn search_rows_scroll_with_the_content() {
    let mut s = state_in(Lang::Id);
    let top = layout(Section::Features, &s, &Estimate).search_rows[0].rect.y;
    s.scroll = 40.0;
    assert_eq!(layout(Section::Features, &s, &Estimate).search_rows[0].rect.y, top - 40.0);
}

#[test]
fn scroll_to_row_brings_a_far_row_into_the_viewport() {
    let s = state_in(Lang::Id);
    let l = layout(Section::Features, &s, &Estimate);
    let last = l.search_rows.len() - 1;
    let to = scroll_to_row(&l, last);
    assert!(to > 0.0 && to <= l.scroll_max);
    let v = l.viewport.unwrap();
    let r = l.search_rows[last].rect;
    assert!(r.y - to >= v.y && r.y - to + r.h <= v.y + v.h);
    assert_eq!(scroll_to_row(&layout(Section::General, &s, &Estimate), 0), 0.0);
}
```

(Use the real `Key` names for the Font row and the Island eyebrow as they exist in `i18n.rs`; the test helper's real name too.)

- [ ] **Step 2: Run, expect compile failure** — `cargo test --locked settings_layout::tests::every_row_is_recorded`
- [ ] **Step 3: Implement** the types, recording in `row_text`/`row_text_lines`, title tracking in `eyebrow`/`card`, scroll offset of `search_rows` in `scroll()`, `scroll_to_row`, and `search: None` in every `State` literal.
- [ ] **Step 4: Run the whole crate's tests, expect PASS** (bar the known Z: test) — `cargo test --locked`
- [ ] **Step 5: Commit** `feat(settings): layout records setting rows for search`

### Task 3: Search index and matching (new module)

**Files:**
- Create: `src/ui/settings_search.rs`
- Modify: `src/ui/mod.rs` (add `pub mod settings_search;` beside `settings_layout`)

**Interfaces:**
- Consumes: `layout_in`, `Section::ALL`, `State`, `Measure`, `RowEntry`, `SearchHit` (Task 2); `text(lang, section.key())`.
- Produces:
  ```rust
  #[derive(Clone, Debug, PartialEq)]
  pub struct Texts { pub section: String, pub card: Option<String>, pub label: String, pub desc: Option<String> }
  #[derive(Clone, Debug, PartialEq)]
  pub struct Entry { pub section: Section, pub sticky: bool, pub order: usize, pub shown: Texts, pub other: Option<Texts> }
  /// Every row of every section, laid out clean: sticky_page false (plus a second Widgets layout with it true, sticky = true),
  /// arrange_edit None, tile_form None, drag None, transfer Idle, transcript_choose false, scroll 0, search None, at (CLIENT_W, CLIENT_H).
  /// `other` pairs rows by order with the same page laid out in the other Lang; None for the whole page when the counts differ.
  pub fn build_index(s: &State, m: &dyn Measure) -> Vec<Entry>
  /// Indices into `index`, ranked, duplicates (same section, sticky, card and label) dropped. Empty for an empty/blank query.
  pub fn find(index: &[Entry], query: &str) -> Vec<usize>
  /// The hit the results page shows for entry `e`: shown texts, place "Section › Card" (section alone without a card),
  /// mark = byte range of the first query word in the shown label (lowercase compare), if any.
  pub fn hit(e: &Entry, query: &str) -> SearchHit
  ```
- Matching: lowercase both sides; split the query on whitespace; every word must appear in label, desc, card or section of `shown` or `other`. Rank: 0 label starts with the first word, 1 a label word starts with a query word, 2 label contains a query word, 3 card or section contains one, 4 description only; ties keep index order (stable sort). Ranks look at both `shown` and `other` labels.

- [ ] **Step 1: Write the failing tests** (in the new module; build `State` with the layout tests' helper made `pub(crate)` under `#[cfg(test)]` if it is private)

```rust
#[test] fn find_matches_label_desc_card_and_section() { /* "font" finds Font (Tampilan); "notch" finds the Lebar row via its Notch card; a section name ("Tentang") finds its rows */ }
#[test] fn find_ignores_case_and_extra_spaces() { assert_eq!(find(&ix, "  NOTCH  lebar "), find(&ix, "notch lebar")); assert!(!find(&ix, "notch lebar").is_empty()); }
#[test] fn find_matches_the_other_language_and_shows_the_shown_one() { /* Lang::Id index, "lyrics" finds the entry whose shown.label is text(Lang::Id, <Lirik di notch key>) */ }
#[test] fn label_matches_rank_above_description_matches() { /* first result's shown.label contains the word; a desc-only match comes after */ }
#[test] fn blank_or_unknown_query_finds_nothing() { assert!(find(&ix, "").is_empty()); assert!(find(&ix, "   ").is_empty()); assert!(find(&ix, "zzqx").is_empty()); }
#[test] fn index_has_the_sticky_page_rows() { assert!(ix.iter().any(|e| e.sticky && e.section == Section::Widgets)); }
#[test] fn index_is_clean_whatever_the_window_shows() { /* State with arrange_edit Some and tile_form Some gives the same index as a clean one */ }
#[test] fn hit_names_the_place_and_marks_the_match() { /* hit(font_entry, "fo").place == "Tampilan › Island"; mark == Some(0..2) */ }
```

Fill each body with concrete `Key`-based assertions (no hard-coded strings except the query words above).

- [ ] **Step 2: Run, expect compile failure** — `cargo test --locked settings_search::`
- [ ] **Step 3: Implement** `build_index`, `find`, `hit`.
- [ ] **Step 4: Run, expect PASS** — `cargo test --locked settings_search::`
- [ ] **Step 5: Commit** `feat(settings): search index and matching`

### Task 4: Sidebar field and results page (layout)

Runs after Task 2 (same file); can run alongside Task 3 (different file).

**Files:**
- Modify: `src/ui/settings_layout.rs` (`sidebar`, `NAV_Y`, `Field`, `Hit`, `hit_tip`, `layout_in`, new `search_page`)

**Interfaces:**
- Consumes: `SearchView`, `SearchHit` (Task 2); `Key::Search*`, `search_count`, `search_empty` (Task 1).
- Produces:
  - `Field::Search` (index 4; the window's `field_text` grows to 5), always in `Layout.fields` at the sidebar field rect (x `NAV_X`, w `NAV_W`, h 32, top 64). `NAV_Y` becomes 108. `Layout.search_glyph: Rect` (16 dip, left inside the field), `Hit::SearchClear` with a ✕ rect at the field's right only when the query is not empty.
  - `Hit::SearchResult(usize)` per result row; `hit_tip` gives the field tip / clear tip.
  - `Layout.marks: Vec<(usize, std::ops::Range<usize>)>`: text index in `texts` and the byte range drawn emphasised.
  - `Layout.selected_row: Option<Rect>`: the selected result row's rect (drawn with the hover fill).
  - With `State.search = Some(v)`: title = `search_count(lang, v.hits.len())`. When `v.hits` is empty: no card, a centred `search_empty` line with `SearchEmptyHint` under it. Otherwise one card, a row per hit (label + desc left, place right in Font::Desc secondary, place truncated before the label), dividers, then the `SearchKeys` footnote. No section content and no section fields. Viewport/scroll as other pages, using `v.scroll`.
  - `pub fn search_scroll_for(l: &Layout, selected: usize, scroll: f32) -> f32`: the smallest scroll change that keeps result `selected` inside the viewport.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn the_search_field_sits_above_the_nav_and_the_nav_still_fits() { /* both langs: field rect below the logo, nav[0].pill.y >= field.bottom + 8, last nav pill bottom <= CLIENT_H - 16 */ }
#[test] fn searching_lays_out_results_not_the_section() { /* search Some with 3 hits: 3 Hit::SearchResult controls, title == search_count(lang, 3), no section eyebrows */ }
#[test] fn searching_lays_out_no_section_fields() { /* Section::Integrations + search Some: fields == [Field::Search] only */ }
#[test] fn an_empty_result_shows_the_empty_lines() { /* texts contain search_empty(lang, q) and SearchEmptyHint; no card */ }
#[test] fn results_page_scrolls_and_keeps_the_selected_row_in_view() { /* 40 hits at 720x520: scroll_max > 0; search_scroll_for(l, 39, 0.0) puts row 39 inside the viewport */ }
#[test] fn result_labels_and_places_fit_their_rows() { /* Estimate widths of label <= its rect w for a long label, place rect does not overlap label rect */ }
#[test] fn the_match_mark_points_into_the_label_text() { /* hit with mark 0..2: marks[0] names the text whose string is the label, range 0..2 */ }
```

- [ ] **Step 2: Run, expect failures** — `cargo test --locked settings_layout::`
- [ ] **Step 3: Implement** the field, the nav shift, the results/empty page, `search_scroll_for`; update the existing nav-position tests to the new `NAV_Y` (do not delete them).
- [ ] **Step 4: Run the whole crate, expect PASS** — `cargo test --locked`
- [ ] **Step 5: Commit** `feat(settings): search field and results page layout`

### Task 5: Window wiring

Runs after Tasks 3 and 4.

**Files:**
- Modify: `src/ui/settings.rs` (state fields, `state()`, EDIT creation like `ID_TILE_NAME`, the EDIT subclass key handling, `on_key`, `on_click`, `switch_section`, timers, drawing of `search_glyph`, `marks`, `selected_row`, the ring, `run_demo`)

**Interfaces:**
- Consumes: `build_index`, `find`, `hit` (Task 3); `Field::Search`, `Hit::SearchResult`, `Hit::SearchClear`, `search_scroll_for`, `scroll_to_row`, `Layout.search_rows` (Tasks 2, 4).
- Produces (window-private): `ID_SEARCH: i32 = 105`; `TIMER_SEARCH_RING: usize = 6`, 1200 ms one-shot; window fields `search: Option<SearchView>`, `search_index: Option<Vec<Entry>>`, `ring: Option<(Section, bool /*sticky*/, usize /*order*/)>`; `fn open_result(&mut self, i: usize)`; `fn leave_section_state(&mut self, to: Section)` (the cleanup half of `switch_section`, run also when `to == self.section`).

Behaviour (spec sections "Keyboard and pointer", "Searching is an overlay", "Opening a result"):
- `EN_CHANGE` on the search EDIT: trimmed empty → `search = None` (section shown again exactly as it was). Else build `search_index` if `None`, `search = Some(SearchView { query, hits: find(..).map(hit), selected: 0, scroll: 0 })`. Invalidate `search_index` whenever the window's model is updated (the existing sync path), recomputing hits if searching.
- Ctrl+F (in `on_key` and in every EDIT's subclass): `SetFocus` the search EDIT and select all (`EM_SETSEL 0, -1`); stop a hotkey recording first.
- In the search EDIT: Down/Up move `selected` (clamped) and adjust `scroll` with `search_scroll_for`; Enter opens `selected`; Esc with text clears it (`SetWindowTextW` empty), Esc when empty posts `WM_CLOSE` as today.
- Click `Hit::SearchResult(i)` opens it; `Hit::SearchClear` clears; a sidebar section click while searching clears and switches (same section: just clears).
- `open_result(i)`: clear the field, `leave_section_state(entry.section)`, set section (with the nav tween and content fade as `switch_section` does), `sticky_page = entry.sticky` for Widgets, lay out at scroll 0, `scroll = scroll_to_row(&l, entry.order)`, `ring = Some(..)`, `SetTimer(TIMER_SEARCH_RING, 1200)`, `SetFocus(self.hwnd)`. The ring rect is `layout.search_rows[order].rect` of the live layout; drawn as a 1.5 dip accent stroke, radius `CONTROL_RADIUS`. Ring cleared by its timer, any click, wheel, or section change.
- While `search` is Some, the sidebar draws no selected pill; section EDITs hide (they are not in `layout.fields`) and keep their text.
- Draw `search_glyph` with `Icon::Search`, the clear ✕, `selected_row` with the hover fill, and `marks` emphasised (bold via the text layout's range weight if texts are drawn through `IDWriteTextLayout`; otherwise accent colour for the range).
- `run_demo`: an argument `search:<query>` opens Settings with the field filled (e.g. `cargo run -- --settings search:notch`).

- [ ] **Step 1: Write the failing tests** for the pure helpers you add in `settings.rs` (e.g. `fn search_key(view: &mut SearchView, key: u16) -> SearchKey` deciding Move/Open/Clear/Close) — `search_keys_move_open_clear_and_close` with: Down from 0 of 3 → selected 1; Up at 0 stays 0; Down at last stays last; Enter → Open(selected); Esc with query → Clear; Esc with empty query → Close.
- [ ] **Step 2: Run, expect failure** — `cargo test --locked settings::tests::search_keys`
- [ ] **Step 3: Implement** the wiring above.
- [ ] **Step 4: Run the whole crate, expect PASS** — `cargo test --locked`; then `cargo build --locked`.
- [ ] **Step 5: Manual check in the debug demo** (`cargo run -- --settings search:notch`, and plain `--settings`), Indonesian and English (`DI_LANG` as `demo_lang_from_env` reads it):
  - field under the logo, nav fits at 720x520; Ctrl+F focuses; typing filters live; ↑ ↓ Enter; Esc clears then closes;
  - open "Lirik di notch" from Panel: lands on Fitur, row in view, ring ~1.2 s;
  - open a Catatan tempel row: the sub-page opens;
  - open Fitur's Susun editor, type a query, Esc: editor still open, same scroll; same with the own-shortcut form's typed text on Panel;
  - "lyrics" in Indonesian finds Lirik; "zzqx" shows the empty lines.
- [ ] **Step 6: Commit** `feat(settings): search in the Settings window`
