# Notes page: scroll and three views Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> Inside Orca (`ORCA_CLI_COMMAND` set), each task below is one Orca coding worker on its own worktree, as `AGENTS.md` and `~/.claude/ORCA.md` say.

**Goal:** The panel's Notes page scrolls by pixels instead of paging with "+N lagi", and shows the notes as Kartu, Daftar or Ringkas, picked with a remembered icon switch.

**Architecture:** The view is a config setting (`notes_view`) mirrored in `IslandState` like `clean_mode`, set by a new `Hit::NotesView`. The layout places every note for the chosen view at a dip scroll offset and clips it to the list rect, the way the Perangkat page does. `App` keeps the scroll, turns wheel notches into it with the existing `wheel_scroll`, and resets it when the page comes into view, on a view switch and after the editor saves.

**Tech Stack:** Rust 2024, Win32, Direct2D and DirectWrite through the `windows` crate. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-17-notes-view-design.md` (read it with this plan; the mockup is `docs/design/notes-view.html`).

## Global Constraints

- Rust 2024, Win32 + Direct2D/DirectWrite, Windows 11 x64 only; no new dependency, no web view.
- Layout in dip; the renderer's scale handles DPI.
- Both languages (id, en), every surface and accent, the Kaca glass. Copy exactly as the spec's Copy table.
- Motion follows the Windows "show animations" setting through the existing reveal; scrolling is not animated.
- Nothing runs at idle: no timer, no frame clock, no poll. The wheel redraws only when the scroll changed.
- Text reads at least 4.5:1: the time and the picture count are drawn in full `secondary` in every view.
- Tests never open a window, never touch `%APPDATA%`, never touch the real clipboard.
- Run only focused `cargo test --locked <filter>` runs, plus `cargo build --locked` where a step says so. Never `cargo fmt`. Never `cargo run`, and never stop or start the owner's running Vale.
- No em dash in any user-facing text (a tips test checks the tips).
- Comments say why, in the file's own style; no comment that only repeats the code.

## Review Focus

1. The list shrinks while scrolled down (a note deleted, an empty note unpinned): the end of the list shows with no blank space, and the first notch up moves at once. Tests: Task 3 `notes_scroll_moves_the_items_up_and_clamps_past_the_end`, Task 5 `notes_wheel_step_scrolls_spends_ends_and_passes_when_it_fits`.
2. The waiting strip comes over the Notes page: the list starts below the header under the strip, and no note takes a click above the list. Test: Task 3 `notes_under_the_strip_start_below_it_and_take_no_clicks_above_the_list`.
3. A card scrolled half under the header: "+ Baru" and the switch keep their clicks, the card's visible part still opens it, and a pin scrolled out of view takes no click. Test: Task 3 `notes_regions_are_clipped_to_the_list_and_never_take_the_header_s_clicks`.
4. Long titles and notes with pictures in Daftar and Ringkas: the text, the picture mark, the time and the pin never overlap or leave the row or tile. Test: Task 3 `notes_row_and_tile_parts_stay_inside_and_apart`.
5. A very long list (200 notes): the thumb stays at least 24 dip and the last note is reachable at the end. Test: Task 3 `notes_thumb_follows_the_scroll_and_keeps_24_dip_for_200_notes`.

## Task order

| Task | Depends on | Runs beside |
|---|---|---|
| 1. The remembered view | none | 2 |
| 2. The three view icons | none | 1 |
| 3. The scrolling layout and the switch | 1, 2 | none |
| 4. The Daftar and Ringkas painters, demo scenes | 3 | 5 |
| 5. The wheel and the scroll resets | 3 | 4 |

Tasks that run side by side touch different files. A fresh worktree builds the dependencies once; that first build is slow.

---

### Task 1: The remembered view

**Files:**
- Modify: `src/config.rs` (the enum beside `OpenMode`, the field beside `clean_mode` near line 140, `Default` near line 906, `merge_owned` near line 1097, the `round_trips_through_json` literal near line 1536, a new test)
- Modify: `src/config_transfer.rs` (`EXPORTED`, a new test)
- Modify: `src/model.rs` (`Hit` near `NotesMore` at line 785, `Event` near `CleanModeSetting` at line 613, `Effect` near `SaveCleanMode` at line 1174)
- Modify: `src/state.rs` (field, init, event arm near line 1073, click arm near line 2266, getter, a new test)
- Modify: `src/ui/motion.rs` (`SubView`, `reveal_dir`, the test helper `sub()`, a new test)
- Modify: `src/app.rs` (`panel_snap` near line 3364, startup near line 870, the effect arm near line 3227)
- Modify: `src/ui/panel_tips.rs` (`has_tip`, `tip_for`, `page_hits()`, a new test)
- Modify: `src/i18n.rs` (six keys: names after `NotesEmpty` near line 242, tip lines after `TipNoteUnstickAbout` near line 1715)

**Interfaces:**
- Consumes: nothing new.
- Produces:
  - `crate::config::NotesView` from `crate::theme::named_enum! { NotesView { Cards, List, Compact } }`: default `Cards`, `ALL == [Cards, List, Compact]` (the switch's order), `name()`, `from_name()`.
  - `Config.notes_view: NotesView`, key `"notes_view"`, exported.
  - `Hit::NotesView(NotesView)`, `Event::NotesViewSetting(NotesView)`, `Effect::SaveNotesView(NotesView)`.
  - `IslandState::notes_view(&self) -> NotesView`.
  - `SubView.notes_view: NotesView`; a change on `Page::Notes` reveals with `RevealDir::Fade`.
  - Keys `Key::NotesViewCards`, `Key::NotesViewList`, `Key::NotesViewCompact`, `Key::TipNotesViewCardsAbout`, `Key::TipNotesViewListAbout`, `Key::TipNotesViewCompactAbout`.
  - `notes_page` and `Hit::NotesMore` stay untouched here; Task 3 removes them.

- [ ] **Step 1: Write the failing tests**

In `src/config.rs` tests:

```rust
#[test]
fn notes_view_defaults_to_cards_and_belongs_to_the_island() {
    assert_eq!(Config::default().notes_view, NotesView::Cards);
    // An older config without it loads the default.
    assert_eq!(parse(r#"{"style":"Notch"}"#).notes_view, NotesView::Cards);
    // By name, any case; a typo is the default.
    assert_eq!(parse(r#"{"notes_view":"list"}"#).notes_view, NotesView::List);
    assert_eq!(parse(r#"{"notes_view":"COMPACT"}"#).notes_view, NotesView::Compact);
    assert_eq!(parse(r#"{"notes_view":"Grid"}"#).notes_view, NotesView::Cards);
    let json = serde_json::to_string(&parse(r#"{"notes_view":"List"}"#)).unwrap();
    assert!(json.contains(r#""notes_view":"List""#), "{json}");
    // The island's own: a save keeps it over what the file says.
    let mem = Config { notes_view: NotesView::Compact, ..Config::default() };
    assert_eq!(merge_owned(Config::default(), &mem).notes_view, NotesView::Compact);
}
```

In `src/config_transfer.rs` tests:

```rust
#[test]
fn the_notes_view_goes_with_the_export() {
    assert!(EXPORTED.contains(&"notes_view"));
    assert!(!LEFT_OUT.contains(&"notes_view"));
}
```

In `src/state.rs` tests:

```rust
#[test]
fn notes_view_is_picked_by_its_button_and_saved_once() {
    let t0 = Instant::now();
    let mut s = st();
    assert_eq!(s.notes_view(), NotesView::Cards);
    open_on(&mut s, Page::Notes, t0);
    assert_eq!(
        s.apply(Event::Click(Hit::NotesView(NotesView::List)), t0),
        vec![Effect::SaveNotesView(NotesView::List)]
    );
    assert_eq!(s.notes_view(), NotesView::List);
    // The view already shown: nothing to save.
    assert!(s.apply(Event::Click(Hit::NotesView(NotesView::List)), t0).is_empty());
    // At startup the saved view is set without a save.
    let mut fresh = st();
    assert!(fresh.apply(Event::NotesViewSetting(NotesView::Compact), t0).is_empty());
    assert_eq!(fresh.notes_view(), NotesView::Compact);
}
```

In `src/ui/motion.rs` tests (add `notes_view: NotesView::Cards` to `sub()`):

```rust
#[test]
fn a_notes_view_change_fades_in_place_on_the_notes_page_only() {
    let with = |notes_view| SubView { notes_view, ..sub() };
    let (cards, list) = (with(NotesView::Cards), with(NotesView::List));
    assert_eq!(reveal_dir(&cards, &list, Page::Notes), Some(RevealDir::Fade));
    assert_eq!(reveal_dir(&list, &cards, Page::Notes), Some(RevealDir::Fade));
    assert_eq!(reveal_dir(&cards, &cards, Page::Notes), None);
    assert_eq!(reveal_dir(&cards, &list, Page::Reminders), None);
}
```

In `src/ui/panel_tips.rs` tests (also add `Hit::NotesView(NotesView::Cards)`, `Hit::NotesView(NotesView::List)` and `Hit::NotesView(NotesView::Compact)` to `page_hits()`, so the em-dash and gate tests cover them):

```rust
#[test]
fn the_notes_view_buttons_name_their_view_in_both_languages() {
    let expect = [
        (Lang::Id, NotesView::Cards, "Kartu", "Judul, dua baris isi dan waktu, dua kolom."),
        (Lang::Id, NotesView::List, "Daftar", "Satu catatan per baris."),
        (Lang::Id, NotesView::Compact, "Ringkas", "Judul dan waktu saja, tiga kolom."),
        (Lang::En, NotesView::Cards, "Cards", "Title, two lines and the time, in two columns."),
        (Lang::En, NotesView::List, "List", "One note per line."),
        (Lang::En, NotesView::Compact, "Compact", "Title and time only, in three columns."),
    ];
    for (lang, view, name, about) in expect {
        i18n::set_lang(lang);
        let hit = Hit::NotesView(view);
        assert!(has_tip(&hit), "{view:?}");
        let tip = tip_for(&hit, &ctx(false)).expect("a tip");
        assert_eq!(tip.name.as_deref(), Some(name));
        assert_eq!(tip.about.as_deref(), Some(about));
    }
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test --locked notes_view`
Expected: does not compile (`NotesView`, `Hit::NotesView`, `Event::NotesViewSetting`, `Effect::SaveNotesView` not found).

- [ ] **Step 3: Add `NotesView`, the config field, the export key and the model variants**

`named_enum!` in `src/config.rs` with a doc comment saying it is the Notes page's view, picked on the page, the last one used remembered. Field `pub notes_view: NotesView` with a doc comment like `clean_mode`'s; `Default` gives `NotesView::Cards`; `merge_owned` copies `notes_view: mem.notes_view` and its doc comment lists it among the island's own settings; the `round_trips_through_json` literal gets `notes_view: NotesView::List`. `"notes_view"` goes in `EXPORTED` after `"clean_mode"`. `src/model.rs` imports `NotesView` with `OpenMode`.

- [ ] **Step 4: Handle the view in `IslandState`, `SubView` and `App`**

`IslandState` gets `notes_view: NotesView` (init `Cards`); `Event::NotesViewSetting(v)` sets it; `Hit::NotesView(v)` sets it and pushes `Effect::SaveNotesView(v)` unless it is already `v`; the getter returns it. `SubView` gets `notes_view`; `reveal_dir` on `Page::Notes` returns `Some(RevealDir::Fade)` when it differs, else keeps today's `notes_page` rule. `App::panel_snap` fills `notes_view: s.notes_view()`. At startup, after `CleanModeSetting`, apply `Event::NotesViewSetting(app.config.notes_view)`. The effect arm sets `self.config.notes_view` and calls `self.save_config()`, as `SaveCleanMode` does.

- [ ] **Step 5: Add the keys and the tips**

The six keys with the spec's exact copy:

| Key | id | en |
|---|---|---|
| `NotesViewCards` | Kartu | Cards |
| `NotesViewList` | Daftar | List |
| `NotesViewCompact` | Ringkas | Compact |
| `TipNotesViewCardsAbout` | Judul, dua baris isi dan waktu, dua kolom. | Title, two lines and the time, in two columns. |
| `TipNotesViewListAbout` | Satu catatan per baris. | One note per line. |
| `TipNotesViewCompactAbout` | Judul dan waktu saja, tiga kolom. | Title and time only, in three columns. |

`has_tip` lists `Hit::NotesView(_)`; `tip_for` returns `Tip::named(name).about(about)` for each view.

- [ ] **Step 6: Run the tests to see them pass**

Run: `cargo test --locked notes_view` then `cargo test --locked every_config_key_is_classified` then `cargo test --locked every_key_has_text_in_both_languages` then `cargo test --locked panel_tips`
Expected: all PASS.

- [ ] **Step 7: Commit**

```bash
git add src/config.rs src/config_transfer.rs src/model.rs src/state.rs src/ui/motion.rs src/app.rs src/ui/panel_tips.rs src/i18n.rs
git commit -m "feat(notes): remember the Notes page view"
```

---

### Task 2: The three view icons

**Files:**
- Modify: `src/ui/icons.rs` (three variants after `Monitor`, `Icon::ALL` becomes `[Icon; 87]`, their parts after `Icon::Monitor =>`, a new test)

**Interfaces:**
- Consumes: nothing.
- Produces: `Icon::ViewCards`, `Icon::ViewList`, `Icon::ViewCompact`, line only.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn the_notes_view_icons_are_line_only_with_their_parts() {
    assert_eq!(Icon::ViewCards.parts().len(), 4);
    assert_eq!(Icon::ViewList.parts().len(), 1);
    assert_eq!(Icon::ViewCompact.parts().len(), 6);
    for icon in [Icon::ViewCards, Icon::ViewList, Icon::ViewCompact] {
        assert!(icon.parts().iter().all(|p| p.layer() == Layer::Stroke), "{icon:?}");
    }
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test --locked icons::`
Expected: does not compile (no `ViewCards`).

- [ ] **Step 3: Add the icons with the spec's shapes**

Doc comments name them as the Notes page's view switch (Kartu, Daftar, Ringkas), line only, and say why `ViewCompact`'s rects are tiny: the fixed 1.5 dip stroke fills them into solid tiles on purpose.

```rust
Icon::ViewCards => &[
    Part::Rect(3.0, 4.0, 6.75, 5.75, 1.5),
    Part::Rect(14.25, 4.0, 6.75, 5.75, 1.5),
    Part::Rect(3.0, 14.25, 6.75, 5.75, 1.5),
    Part::Rect(14.25, 14.25, 6.75, 5.75, 1.5),
],
Icon::ViewList => &[Part::Path("M4 6h1M4 12h1M4 18h1M9 6h11M9 12h11M9 18h11")],
Icon::ViewCompact => &[
    Part::Rect(4.3, 7.3, 2.4, 2.4, 0.6),
    Part::Rect(10.8, 7.3, 2.4, 2.4, 0.6),
    Part::Rect(17.3, 7.3, 2.4, 2.4, 0.6),
    Part::Rect(4.3, 14.3, 2.4, 2.4, 0.6),
    Part::Rect(10.8, 14.3, 2.4, 2.4, 0.6),
    Part::Rect(17.3, 14.3, 2.4, 2.4, 0.6),
],
```

- [ ] **Step 4: Run the icon tests to see them pass**

Run: `cargo test --locked icons::`
Expected: PASS, including `all_is_in_declaration_order`, `every_icon_parses` and `every_point_lies_on_the_grid`.

- [ ] **Step 5: Commit**

```bash
git add src/ui/icons.rs
git commit -m "feat(icons): add the Notes view switch icons"
```

---

### Task 3: The scrolling layout and the switch

**Files:**
- Modify: `src/ui/panel_layout.rs` (the Notes layout near line 2106, `PageLayout::Notes` near line 892, the `regions` arm near line 4883, tests: the regions test near line 7347, `all_layouts` near line 5435, the drawn-rects arm near line 8458, new tests)
- Modify: `src/ui/render_panel.rs` (the layout call near line 880, the dispatch near line 1041, `regions.devices_list` near line 759, `paint_notes` near line 5256, `NOTE_TIME_ALPHA` near line 194)
- Modify: `src/ui/render.rs` (`Frame.notes_page` near line 215, the test `Frame` near line 7818)
- Modify: `src/app.rs` (the frame near line 9184, `panel_snap`, the test helper `shown()` near line 13424)
- Modify: `src/state.rs` (remove `notes_page`; three linger tests)
- Modify: `src/ui/motion.rs` (remove `notes_page`)
- Modify: `src/model.rs` (remove `Hit::NotesMore`)
- Modify: `src/ui/demo.rs` (the frame near line 3738)

**Interfaces:**
- Consumes: `NotesView`, `Hit::NotesView`, `IslandState::notes_view()` (Task 1); `Icon::ViewCards`, `Icon::ViewList`, `Icon::ViewCompact` (Task 2).
- Produces:
  - `pub struct NotesLayout { pub view: NotesView, pub header: Rect, pub switch: Rect, pub view_buttons: [(NotesView, Rect); 3], pub new_button: Rect, pub list: Rect, pub items: Vec<(String, Rect)>, pub scroll: f32, pub max_scroll: f32, pub scrollbar: Option<Rect> }` (Clone, Debug, PartialEq). `items` holds only the notes whose rect overlaps `list` by more than zero, already shifted by `scroll`; `scroll` is the one used, clamped to `0..=max_scroll`. `new_button` is `list_header`'s, unchanged.
  - `pub fn notes_layout(s: ShapeRect, notes: &[Note], view: NotesView, scroll: f32, strip: bool) -> NotesLayout`
  - `pub fn notes_max_scroll(s: ShapeRect, strip: bool, view: NotesView, count: usize) -> f32`
  - `pub fn note_pin_rect(view: NotesView, item: Rect) -> Rect` (replaces `note_pin_rect(card)`)
  - `pub struct NoteRowParts { pub text: Rect, pub images: (Rect, Rect), pub time: Rect, pub pin: Rect }` and `pub fn note_row_parts(row: Rect) -> NoteRowParts`
  - `pub fn note_tile_parts(tile: Rect) -> (Rect, Rect, Rect)` (title, time, pin)
  - `PageLayout::Notes(NotesLayout)`; `ListLayout` stays for Pengingat.
  - `Frame.notes_view: NotesView` and `Frame.notes_scroll: f32` (the app passes `0.0` until Task 5).
  - The Notes list rect is in `regions.devices_list`, so `Renderer::over_devices_list` answers for it.
  - `fn paint_note_card(&self, note: &Note, card: Rect, lang: Lang, today: NaiveDate)` in `render_panel.rs`.

Geometry the tests pin (the list is `left(s)..right(s)` wide, from `header.bottom() + LIST_TOP_GAP` down to `content_bottom(s)`, 226 dip tall without the strip):

| View | Columns | Item height | Gap (both ways) | Item width |
|---|---|---|---|---|
| Cards | 2 | 92 | 9 | `(list.w - 9) / 2` |
| List | 1 | 34 | 0 | `list.w` |
| Compact | 3 | 44 | 8 | `(list.w - 16) / 3` |

Item `i` sits at column `i % cols`, row `i / cols`; content height is `rows × h + (rows - 1) × gap` (0 for no notes); `max_scroll = max(0, content - list.h)`. The switch: buttons 30 × 22 dip; track 94 × 22 (`SEG_PAD` 2 each side) ending 8 dip left of `new_button`; the header ends 8 dip left of the track. The thumb: as `devices_layout`'s, at `list.right() + 6`, `CLIP_SCROLLBAR_W` wide, `list.h² / (list.h + max)` tall clamped between 24 and `list.h`. Pins: Cards `(r.right() - 27, r.y + 5)`, List `(r.right() - 22, r.y + 6)`, Compact `(r.right() - 27, r.y + 11)`, all 22 × 22. Row parts: `pin` as above; `time = (pin.x - 6 - 84, row.y, 84, row.h)`; `text = (row.x + 2, row.y, time.x - 10 - (row.x + 2), row.h)`; `images.1` (the count) `= (text.right() - 8, row.y, 8, row.h)`; `images.0` (the icon) `= (images.1.x - 3 - 12, row.y + (row.h - 12) / 2, 12, 12)`; 8 dip is enough for the count because a note holds at most `MAX_IMAGES` (4) pictures. Tile parts: title `(x + 11, y + 6, w - 44, 17)`, time `(x + 11, y + 24, w - 44, 13)`, pin as above.

- [ ] **Step 1: Write the failing layout tests**

In `src/ui/panel_layout.rs` tests (`panel`, `notes` and `regions` are the module's existing helpers):

```rust
#[test]
fn notes_cards_scroll_in_two_columns_and_the_third_row_peeks() {
    for style in [Style::Pill, Style::Notch] {
        let s = panel(style);
        let l = notes_layout(s, &notes(30), NotesView::Cards, 0.0, false);
        assert_eq!(l.list, rect(left(s), l.header.bottom() + 6.0, right(s) - left(s), 226.0));
        let w = (l.list.w - 9.0) / 2.0;
        assert_eq!(l.items.len(), 6, "two rows whole, the third in part");
        assert_eq!(l.items[0], ("n0".to_string(), rect(l.list.x, l.list.y, w, 92.0)));
        assert_eq!(l.items[1].1, rect(l.list.x + w + 9.0, l.list.y, w, 92.0));
        assert_eq!(l.items[4].1.y, l.list.y + 202.0);
        assert_eq!(l.max_scroll, 15.0 * 92.0 + 14.0 * 9.0 - 226.0);
    }
}

#[test]
fn notes_list_rows_are_34_dip_and_the_seventh_peeks() {
    let s = panel(Style::Pill);
    let l = notes_layout(s, &notes(30), NotesView::List, 0.0, false);
    assert_eq!(l.items.len(), 7);
    assert_eq!(l.items[6].1, rect(l.list.x, l.list.y + 204.0, l.list.w, 34.0));
    assert_eq!(l.max_scroll, 30.0 * 34.0 - 226.0);
}

#[test]
fn notes_compact_tiles_are_three_across_and_twelve_show_whole() {
    let s = panel(Style::Pill);
    let l = notes_layout(s, &notes(30), NotesView::Compact, 0.0, false);
    let w = (l.list.w - 16.0) / 3.0;
    assert_eq!(l.items.len(), 15, "four rows whole, the fifth in part");
    assert_eq!(l.items[2].1, rect(l.list.x + 2.0 * (w + 8.0), l.list.y, w, 44.0));
    assert_eq!(l.items[12].1.y, l.list.y + 208.0);
    assert_eq!(l.max_scroll, 10.0 * 44.0 + 9.0 * 8.0 - 226.0);
}

#[test]
fn notes_that_fit_have_no_scroll_and_no_thumb() {
    let s = panel(Style::Pill);
    let cases = [(NotesView::Cards, 4), (NotesView::List, 6), (NotesView::Compact, 12), (NotesView::Cards, 0)];
    for (view, n) in cases {
        let l = notes_layout(s, &notes(n), view, 50.0, false);
        assert_eq!((l.max_scroll, l.scroll, l.scrollbar), (0.0, 0.0, None), "{view:?} {n}");
        assert_eq!(l.items.len(), n);
    }
}

#[test]
fn notes_scroll_moves_the_items_up_and_clamps_past_the_end() {
    let s = panel(Style::Pill);
    let l = notes_layout(s, &notes(30), NotesView::List, 40.0, false);
    assert_eq!(l.scroll, 40.0);
    assert_eq!(l.items[0], ("n1".to_string(), rect(l.list.x, l.list.y - 6.0, l.list.w, 34.0)));
    // A list that shrank under a stale scroll shows its end, no blank space.
    let end = notes_layout(s, &notes(9), NotesView::List, 10_000.0, false);
    assert_eq!(end.scroll, end.max_scroll);
    assert_eq!(end.items.last().unwrap().1.bottom(), end.list.bottom());
    assert_eq!(notes_layout(s, &notes(9), NotesView::List, -5.0, false).scroll, 0.0);
}

#[test]
fn notes_max_scroll_matches_the_layout() {
    let s = panel(Style::Notch);
    for strip in [false, true] {
        for view in NotesView::ALL.iter().copied() {
            for n in [0, 1, 3, 13, 30] {
                let laid = notes_layout(s, &notes(n), view, 0.0, strip).max_scroll;
                assert_eq!(notes_max_scroll(s, strip, view, n), laid, "{view:?} {n} {strip}");
            }
        }
    }
}

#[test]
fn notes_thumb_follows_the_scroll_and_keeps_24_dip_for_200_notes() {
    let s = panel(Style::Pill);
    let top = notes_layout(s, &notes(200), NotesView::List, 0.0, false);
    let bar = top.scrollbar.expect("it overflows");
    assert_eq!((bar.x, bar.y, bar.w, bar.h), (top.list.right() + 6.0, top.list.y, 3.0, 24.0));
    let mid = notes_layout(s, &notes(200), NotesView::List, top.max_scroll / 2.0, false);
    assert_eq!(mid.scrollbar.unwrap().y, mid.list.y + (mid.list.h - 24.0) / 2.0);
    let end = notes_layout(s, &notes(200), NotesView::List, f32::MAX, false);
    assert_eq!(end.scrollbar.unwrap().bottom(), end.list.bottom());
    assert_eq!(end.items.last().unwrap().0, "n199");
}

#[test]
fn notes_switch_sits_left_of_new_with_three_30_dip_buttons() {
    let s = panel(Style::Pill);
    for (n, strip) in [(0, false), (3, false), (3, true)] {
        let l = notes_layout(s, &notes(n), NotesView::List, 0.0, strip);
        assert_eq!(l.new_button, list_header(s, strip).1, "+ Baru stays where it was");
        let order: Vec<NotesView> = l.view_buttons.iter().map(|(v, _)| *v).collect();
        assert_eq!(order, [NotesView::Cards, NotesView::List, NotesView::Compact]);
        assert_eq!(l.switch, rect(l.new_button.x - 8.0 - 94.0, l.new_button.y, 94.0, 22.0));
        for (i, (_, r)) in l.view_buttons.iter().enumerate() {
            assert_eq!(*r, rect(l.switch.x + 2.0 + i as f32 * 30.0, l.switch.y, 30.0, 22.0));
        }
        assert_eq!(l.header.right(), l.switch.x - 8.0);
        // The switch takes clicks with no notes too.
        let regs = regions(s, &PageLayout::Notes(l), strip);
        for view in NotesView::ALL.iter().copied() {
            assert!(regs.iter().any(|r| r.hit == Hit::NotesView(view)), "{view:?} {n}");
        }
    }
}

#[test]
fn notes_regions_are_clipped_to_the_list_and_never_take_the_header_s_clicks() {
    let s = panel(Style::Pill);
    // 50 dip down: the first row of cards straddles the list's top edge.
    let l = notes_layout(s, &notes(30), NotesView::Cards, 50.0, false);
    let (list, new_button, buttons) = (l.list, l.new_button, l.view_buttons);
    let regs = regions(s, &PageLayout::Notes(l), false);
    let hit_at = |x: f32, y: f32| regs.iter().find(|r| r.rect.contains(x, y)).map(|r| r.hit.clone());
    for r in regs.iter().filter(|r| matches!(r.hit, Hit::NoteOpen(_) | Hit::NoteSticky(_))) {
        assert!(r.rect.y >= list.y && r.rect.bottom() <= list.bottom(), "{r:?}");
    }
    assert_eq!(hit_at(new_button.x + 30.0, new_button.y + 11.0), Some(Hit::NoteNew));
    for (view, r) in buttons {
        assert_eq!(hit_at(r.x + 15.0, r.y + 11.0), Some(Hit::NotesView(view)));
    }
    // The card's visible half still opens it; its pin, scrolled away, is gone.
    assert_eq!(hit_at(list.x + 40.0, list.y + 10.0), Some(Hit::NoteOpen("n0".into())));
    assert!(!regs.iter().any(|r| r.hit == Hit::NoteSticky("n0".into())));
    // 15 dip down the pin is half out: it takes clicks on its visible 12 dip only.
    let l = notes_layout(s, &notes(30), NotesView::Cards, 15.0, false);
    let (list, card) = (l.list, l.items[0].1);
    let regs = regions(s, &PageLayout::Notes(l), false);
    let pin = regs.iter().find(|r| r.hit == Hit::NoteSticky("n0".into())).expect("the pin");
    assert_eq!(pin.rect, rect(card.right() - 27.0, list.y, 22.0, 12.0));
}

#[test]
fn notes_under_the_strip_start_below_it_and_take_no_clicks_above_the_list() {
    let s = panel(Style::Pill);
    let l = notes_layout(s, &notes(30), NotesView::List, 0.0, true);
    assert!(l.list.y > waiting_strip(s).bottom());
    let plain = notes_layout(s, &notes(30), NotesView::List, 0.0, false);
    assert_eq!(l.list.bottom(), plain.list.bottom());
    let list = l.list;
    for r in regions(s, &PageLayout::Notes(l), true) {
        if matches!(r.hit, Hit::NoteOpen(_) | Hit::NoteSticky(_)) {
            assert!(r.rect.y >= list.y, "{r:?}");
        }
    }
}

#[test]
fn notes_pin_rects_per_view() {
    let card = rect(100.0, 50.0, 255.5, 92.0);
    assert_eq!(note_pin_rect(NotesView::Cards, card), rect(card.right() - 27.0, 55.0, 22.0, 22.0));
    let row = rect(20.0, 50.0, 520.0, 34.0);
    assert_eq!(note_pin_rect(NotesView::List, row), rect(518.0, 56.0, 22.0, 22.0));
    let tile = rect(20.0, 50.0, 168.0, 44.0);
    assert_eq!(note_pin_rect(NotesView::Compact, tile), rect(161.0, 61.0, 22.0, 22.0));
}

#[test]
fn notes_row_and_tile_parts_stay_inside_and_apart() {
    let row = rect(20.0, 42.0, 520.0, 34.0);
    let p = note_row_parts(row);
    for part in [p.text, p.images.0, p.images.1, p.time, p.pin] {
        assert!(
            part.x >= row.x && part.right() <= row.right() && part.y >= row.y && part.bottom() <= row.bottom(),
            "{part:?}"
        );
    }
    assert_eq!(p.pin, note_pin_rect(NotesView::List, row));
    assert_eq!(p.time, rect(428.0, 42.0, 84.0, 34.0));
    assert_eq!(p.text, rect(22.0, 42.0, 396.0, 34.0));
    assert_eq!(p.images, (rect(395.0, 53.0, 12.0, 12.0), rect(410.0, 42.0, 8.0, 34.0)));
    let tile = rect(20.0, 42.0, 168.0, 44.0);
    let (title, time, pin) = note_tile_parts(tile);
    assert_eq!(title, rect(31.0, 48.0, 124.0, 17.0));
    assert_eq!(time, rect(31.0, 66.0, 124.0, 13.0));
    assert_eq!(pin, note_pin_rect(NotesView::Compact, tile));
    assert!(title.right() <= pin.x);
}
```

Update the existing tests in the same file: the regions test near line 7347 builds `notes_layout(s, &notes(30), NotesView::Cards, 0.0, false)` and expects `Hit::NoteNew`, `Hit::NoteOpen("n0".into())`, `Hit::NoteSticky("n0".into())` and `Hit::NotesView(NotesView::Cards)`; `all_layouts` pushes every view in `NotesView::ALL` for `(n, scroll)` in `[(0, 0.0), (3, 0.0), (30, 0.0), (30, 300.0)]` (Pengingat keeps its own loop); the drawn-rects test gives Notes its own arm with `header`, `switch`, `new_button`, `list`, the three `view_buttons` and `scrollbar` (the items are clipped, like Perangkat's cards, so they stay out).

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test --locked panel_layout`
Expected: does not compile (`notes_layout` takes a page, no `NotesLayout`, no `note_row_parts`).

- [ ] **Step 3: Implement the layout and the regions**

`NotesLayout`, `notes_layout`, `notes_max_scroll`, `note_pin_rect(view, item)`, `NoteRowParts`, `note_row_parts`, `note_tile_parts` with the geometry above; one private helper gives `(columns, item height, gap)` per view so the layout and `notes_max_scroll` share it (Cards reuse `NOTE_COLUMNS`, `NOTE_GAP` and `NOTE_MAX_H`). `regions` for `PageLayout::Notes`: the three `view_buttons` as `Hit::NotesView(view)`, `new_button` as `Hit::NoteNew`, then per item the pin before the item, both cut with `clipped(_, l.list)` and skipped when `None`. `NOTE_ROWS` goes; `chunk`, `MORE_H`, `LIST_MORE_GAP` and `LIST_MORE_W` stay (the Calendar day stack and Pengingat use them). `note_images_rects(card)` stays for the cards.

The layout tests cannot run yet: the crate builds only once Steps 4 and 5 are done too.

- [ ] **Step 4: Wire the frame and paint the page**

`Frame.notes_page` becomes `notes_view: NotesView` and `notes_scroll: f32`; the renderer calls `notes_layout(s, frame.notes, frame.notes_view, frame.notes_scroll, strip)`. `App` fills `notes_view: state.notes_view()` and `notes_scroll: 0.0`; `demo.rs` and the test frame in `render.rs` fill `NotesView::Cards` and `0.0`. `regions.devices_list` gets `PageLayout::Notes(l) => Some(l.list)`. `paint_notes(&self, l: &NotesLayout, notes: &[Note], today: NaiveDate)`:
- the heading and "+ Baru" as today;
- the switch drawn like the Calendar selector near line 4797 (`raised` track at `radius::CONTROL`, the active button's `raised_hi` plate `inset(r, 0.0, SEG_PAD)` at `radius::SEGMENT`), each button's icon at 14 dip in `p.text` when active, `p.secondary` otherwise, no duotone;
- no notes: the empty text as `paint_empty_hint` draws it (`text2`, `fonts.secondary`), but across the list's width, `Rect { y: l.list.y + 2.0, h: 20.0, ..l.list }`, so the header, now narrower, does not cut it (`paint_empty_hint` stays for Pengingat);
- the items clipped to `l.list` with `PushAxisAlignedClip` / `PopAxisAlignedClip`, as `paint_devices` does;
- each item drawn by `paint_note_card` (today's card code moved into it, with `note_pin_rect(NotesView::Cards, card)`), for every view until Task 4 adds the other painters;
- the time and the picture count at alpha 1.0 (`NOTE_TIME_ALPHA` goes);
- the thumb after the clip, as `paint_devices` draws it (`p.secondary` at 0.55).

- [ ] **Step 5: Remove the paging**

`Hit::NotesMore`, `IslandState.notes_page` (field, init, the reset on close, `ShownPanel.notes_page`, the getter, the click arm), `SubView.notes_page` (its `reveal_dir` rule becomes only the Fade of Task 1) and their uses in `panel_snap`, the frame, the `shown()` test helper and `motion`'s `sub()` all go. Delete `notes_more_advances_and_resets_on_close`. Three linger tests click `Hit::NotesMore` as a neutral in-panel click: `a_click_in_the_panel_arms_or_refreshes_the_linger`, `a_collapse_beats_the_linger` and `a_closed_panel_is_never_reopened_by_what_arms_the_linger`. They click `Hit::RemindersMore` instead.

- [ ] **Step 6: Build and run the touched tests**

Run: `cargo build --locked` then `cargo test --locked panel_layout` then `cargo test --locked linger` then `cargo test --locked motion` then `cargo test --locked render_panel` then `cargo test --locked notes_view`
Expected: the build succeeds with no new warnings; all PASS, the new layout tests of Step 1 included.

- [ ] **Step 7: Commit**

```bash
git add src/ui/panel_layout.rs src/ui/render_panel.rs src/ui/render.rs src/app.rs src/state.rs src/ui/motion.rs src/model.rs src/ui/demo.rs
git commit -m "feat(notes): scroll the Notes page and add the view switch"
```

---

### Task 4: The Daftar and Ringkas painters, demo scenes

**Files:**
- Modify: `src/ui/render_panel.rs` (`paint_notes`' item loop, two new painters)
- Modify: `src/theme.rs` (`radius::NOTE_TILE`)
- Modify: `src/ui/demo.rs` (`Scene` near line 448, `BASE` near line 864, the scene list near line 2002, the frame near line 3738, `demo_notes` near line 5506)

**Interfaces:**
- Consumes: `NotesLayout`, `note_pin_rect`, `note_row_parts`, `note_tile_parts`, `paint_note_card` (Task 3); the icons (Task 2).
- Produces: `fn paint_note_row(&self, note: &Note, row: Rect, lang: Lang, today: NaiveDate)`, `fn paint_note_tile(&self, note: &Note, tile: Rect, lang: Lang, today: NaiveDate)`, `radius::NOTE_TILE: f32 = 12.0`, Scene fields `notes_view: NotesView` and `notes_scroll: f32`.

- [ ] **Step 1: Write the failing test**

In `src/ui/demo.rs` tests:

```rust
#[test]
fn the_notes_scenes_show_every_view() {
    let named = |name: &str| SCENES.iter().find(|s| s.name == name).copied().expect(name);
    assert_eq!(named("notes-30-list").notes_view, NotesView::List);
    assert_eq!(named("notes-30-compact").notes_view, NotesView::Compact);
    assert_eq!(named("notes-6-list").notes_view, NotesView::List);
    let scrolled = named("notes-30-scrolled");
    assert_eq!((scrolled.notes_view, scrolled.notes_scroll), (NotesView::Cards, 150.0));
    let strip = named("notes-30-strip");
    assert!(strip.strip && strip.notes == 30);
    let pictures = demo_notes(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap())[3]
        .sticky
        .as_ref()
        .map_or(0, |s| s.images.len());
    assert_eq!(pictures, 2, "Daftar shows a picture mark");
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test --locked the_notes_scenes_show_every_view`
Expected: does not compile (no `notes_view` on `Scene`).

- [ ] **Step 3: Add the scenes**

`Scene` gets `notes_view` and `notes_scroll` (`BASE`: `NotesView::Cards`, `0.0`) and the frame passes them. Five new scenes after `notes-30`, so `SCENES` becomes `[Scene; 267]`: `notes-30-list` (30 notes, List), `notes-30-compact` (30, Compact), `notes-30-scrolled` (30, Cards, scroll 150), `notes-30-strip` (30, List, `strip: true`), `notes-6-list` (6, List). The fourth note of `demo_notes` gets `sticky: Some(Sticky { images: vec!["demo-1.png".into(), "demo-2.png".into()], ..Sticky::default() })`; its pin turns accent in `notes-4` and `notes-6` too, which shows both pin states.

- [ ] **Step 4: Run it to see it pass**

Run: `cargo test --locked the_notes_scenes_show_every_view`
Expected: PASS.

- [ ] **Step 5: Paint Daftar and Ringkas**

`paint_notes` picks the painter by `l.view`: Cards `paint_note_card`, List `paint_note_row`, Compact `paint_note_tile`. A shared helper gives a note's time label (today's `note_time_label` call), so the three painters do not repeat it.
- `paint_note_row`: a 1 dip hairline in `p.column` along the row's foot, as `paint_reminders` draws its rows; in `note_row_parts(row).text`, the title (`first_line`, `fonts.body_medium`, `p.text`; "Catatan kosong" from `Key::StickyEmpty` in `p.secondary` for an empty note) as wide as it measures (`text_width`) but at most 55 % of the text rect, then 10 dip, then `note_snippet` in `fonts.secondary`, `p.secondary`, to the end of the text rect, or to 10 dip before `images.0` when the note has pictures; the picture icon (`Icon::Image`, 12 dip) and its count (`fonts.small`), both `p.secondary`; the time in `fonts.small_right`, `p.secondary`; the pin as on a card (`Icon::StickyNote`, 14 dip, `p.accent` while the note is on the desktop).
- `paint_note_tile`: `raised` fill at `radius::NOTE_TILE`; the title as above in the tile title rect; the time in `fonts.micro`, `p.secondary`; the pin. No text line and no picture mark.

- [ ] **Step 6: Build and run the touched tests**

Run: `cargo build --locked` then `cargo test --locked render_panel` then `cargo test --locked the_notes_scenes_show_every_view`
Expected: the build succeeds with no new warnings; all PASS.

- [ ] **Step 7: Commit**

```bash
git add src/ui/render_panel.rs src/theme.rs src/ui/demo.rs
git commit -m "feat(notes): draw the Daftar rows and the Ringkas tiles"
```

---

### Task 5: The wheel and the scroll resets

**Files:**
- Create: `src/app_notes.rs`
- Modify: `src/app.rs` (the module list near line 171, the `App` field and its init near line 802, `sync_timers` near line 5875, `on_wheel` after the Perangkat branch near line 7948, the `SaveNotesView` arm, `save_note` near line 4540, the frame's `notes_scroll`)

**Interfaces:**
- Consumes: `notes_max_scroll` (Task 3), `devices_page::wheel_scroll` (existing, `pub(super)`), `Renderer::over_devices_list` (covers Notes since Task 3), `IslandState::notes_view()` (Task 1).
- Produces:
  - `#[path = "app_notes.rs"] mod notes_page;`
  - `pub(super) struct NotesListState { pub(super) scroll: f32, pub(super) shown: bool }` (`Default`), App field `notes_list: NotesListState`.
  - `pub(super) fn notes_wheel_step(scroll: f32, delta: i32, max: f32) -> Option<f32>`: `None` when `max <= 0` (the page turns), else `Some(wheel_scroll(scroll.clamp(0.0, max), delta, max))`.
  - `impl App`: `pub(super) fn notes_wheel(&mut self, delta: i32) -> bool`, `pub(super) fn sync_notes(&mut self)`.

- [ ] **Step 1: Write the failing test**

In `src/app_notes.rs`:

```rust
#[test]
fn notes_wheel_step_scrolls_spends_ends_and_passes_when_it_fits() {
    // Everything fits: the notch is not the list's, the page turns.
    assert_eq!(notes_wheel_step(0.0, -120, 0.0), None);
    // A notch toward the user goes 40 dip down the list.
    assert_eq!(notes_wheel_step(0.0, -120, 300.0), Some(40.0));
    // A touchpad's small delta moves in proportion.
    assert_eq!(notes_wheel_step(0.0, -30, 300.0), Some(10.0));
    // At either end the notch is spent: same place, still the list's.
    assert_eq!(notes_wheel_step(0.0, 120, 300.0), Some(0.0));
    assert_eq!(notes_wheel_step(300.0, -120, 300.0), Some(300.0));
    // A stale scroll past a list that shrank moves on the first notch up.
    assert_eq!(notes_wheel_step(900.0, 120, 300.0), Some(260.0));
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test --locked notes_wheel_step`
Expected: does not compile (no `app_notes.rs` module).

- [ ] **Step 3: Add the module, the state and `notes_wheel_step`**

The module doc says what it holds (the Notes page's scroll and when it goes back to the top) and its power rule (no timer; the wheel redraws only on a change).

- [ ] **Step 4: Run it to see it pass**

Run: `cargo test --locked notes_wheel_step`
Expected: PASS.

- [ ] **Step 5: Wire the wheel and the resets**

Mirror `app_devices.rs`:
- `notes_page_shown()`: `self.state.page() == Page::Notes && self.state.panel_is_open() && !self.state.fullscreen()`.
- The max: `notes_max_scroll(shape_for(self.config.style, ShapeKind::Panel), self.state.waiting_strip().is_some(), self.state.notes_view(), self.notes.list().len())`, the same strip test as `devices_geometry`.
- `notes_wheel(delta)`: `notes_wheel_step` with the stored scroll; `None` returns `false`; `Some(next)` stores it, redraws only when it changed and `!self.animating()`, and returns `true`.
- `sync_notes()`: when the page becomes shown (`shown` was false), the scroll goes to 0; then `shown` follows. Called beside `self.sync_devices()` in `sync_timers`.
- `on_wheel`: after the Perangkat branch, `over_devices && self.state.view() == View::Panel(Page::Notes) && self.notes_wheel(delta)` with a comment like its neighbours'.
- `Effect::SaveNotesView`: also sets the scroll to 0.
- `save_note`: after a real change (past the `note_changed` guard), sets the scroll to 0.
- The frame passes `notes_scroll: self.notes_list.scroll`.

- [ ] **Step 6: Build and run the touched tests**

Run: `cargo build --locked` then `cargo test --locked notes_wheel_step` then `cargo test --locked note_card_menu_target`
Expected: the build succeeds with no new warnings; all PASS.

- [ ] **Step 7: Commit**

```bash
git add src/app_notes.rs src/app.rs
git commit -m "feat(notes): scroll the notes with the wheel and reset to the top"
```

---

## After the last task

The final review covers the whole branch. The finish (merge into `main`, `cargo test --locked` there, the docs from the spec's "Docs at finish", push, cleanup) follows `AGENTS.md`.

The owner checks by hand, with Vale built from `main` (no worker starts it):
- each view with 30 notes, the wheel and a touchpad over the list, the ends, and the page turning over the header and the dots;
- the switch's tips in both languages, the fade on a switch, and no fade with Windows animations off;
- the Kaca glass and another surface; 150 % display scale;
- that the view is the same after a restart.
