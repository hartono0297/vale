# Clipboard Preview Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Inside Orca, the orchestrator runs one worker per task instead (see the owner's ORCA.md).

**Goal:** Right-click a Clipboard card and see its whole picture or whole text in the panel, which grows to 560 x 440 while the preview is open.

**Architecture:** The reducer (`state.rs`) owns *whether* a preview is open (`clip_preview: Option<u64>`, the card's id) and so the panel's size and every closing rule. `App` (`app_clip.rs`) owns *what* it shows (`ClipPreview`: an owned title plus a picture state or a text copy), filled by one short-lived worker for pictures. The renderer draws it with the File shelf's preview header, image painting, texts and bitmap cache, plus a new line-by-line text view.

**Tech Stack:** Rust 2024, `windows` crate (Direct2D, DirectWrite, WIC). No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-10-clipboard-preview-design.md`

## Global Constraints

- No decode, unpack or file read on the UI thread; one short-lived worker per preview, no timer.
- Large pixels live only while the preview is open and during its closing fade.
- Nothing is written to disk or logged; the history does not change (no bump, no save, no `set_raw`).
- The File shelf's preview must look and behave exactly as now.
- Menu texts: "Pratinjau gambar" / "Preview image" (existing `Key::ShelfPreview`), "Pratinjau teks" / "Preview text" (new).
- Preview pictures are at most 1024 px on the long side (`shelf_thumb::PREVIEW_SIDE`), never enlarged, opaque.
- Comments and names in English, in the style of the file around them. No em dashes in UI text.
- Every new test has `clip_preview` in its name, so `cargo test --locked clip_preview` runs them all. Run only the filters a task names, never the full suite (about 15 minutes).
- Tests open no window and write only under the existing test temp helpers.
- Line numbers are those of commit `61238fe`; search by name if they moved.

## Review Focus

1. A minified 60 KB text with no spaces or line breaks: every character is reachable by scrolling, nothing runs past the box. (Task 3, `clip_preview_lines_keep_every_character`)
2. Text with CRLF, blank lines, tabs, indentation and emoji shows exactly as copied. (Task 3, same test)
3. The previewed card leaves the history while open (cap, "Hapus riwayat", lock): the panel goes back to normal size and its cards take clicks again. (Task 4, `clip_preview_ends_when_its_card_is_gone`)
4. A packed original that will not unpack shows the kept thumbnail and the "pratinjau kecil" title, not an error. (Task 4, `clip_preview_falls_back_to_the_thumbnail`)
5. An image file deleted after it was copied: no preview menu. (Task 1, `clip_preview_kind_by_card`)

## Order

| Task | Needs | May run beside |
|---|---|---|
| 1 Pictures and rules | none | 2 |
| 2 State and panel size | none | 1 |
| 3 Drawing | 2 | 1 |
| 4 Menu, worker, input | 1, 2, 3 | none |

Items no code uses yet give dead-code warnings until Task 4. Do not add `allow`s; Task 4 ends with none left.

---

### Task 1: Preview pictures and rules

**Files (only these):**
- Create: `src/clipboard/preview.rs`
- Modify: `src/clipboard/mod.rs` (`pub mod preview;`, module doc)
- Modify: `src/shelf_thumb.rs`

**Interfaces:**
- Consumes (existing): `clipboard::drag::png_pixels`, `clipboard::pack::unpack`, `clipboard::store::{Original, ClipImage}`, `shelf::{kind_of, ShelfKind}`, `i18n::{clip_image_meta, clip_image_small, clip_text_meta}`.
- Produces:

```rust
// src/shelf_thumb.rs
/// A packed DIB scaled to `max_side` on its long side (never enlarged), opaque.
pub fn from_dib(dib: &[u8], max_side: u32) -> Option<Thumb>

// src/clipboard/preview.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind { Image, Text }
/// What a right-click on `clip` can preview; `file_there(path)`: it is a file that exists.
pub fn kind(clip: &Clip, file_there: impl Fn(&Path) -> bool) -> Option<PreviewKind>
/// What the worker has to load.
#[derive(Clone, Debug, PartialEq)]
pub enum Source { Original(Original), File(PathBuf) }
/// `None` for a text, and for an image with no original (its thumbnail is all there is).
pub fn source(clip: &Clip) -> Option<Source>
/// Runs on the worker. Joins COM for the call.
pub fn load(source: &Source) -> Option<Thumb>
/// `small`: only the kept thumbnail shows.
pub fn title(lang: Lang, clip: &Clip, small: bool) -> String
/// The text scrolled by `lines` (positive: down), kept in `0..=total - rows`.
pub fn scroll_by(scroll: usize, lines: i32, rows: usize, total: usize) -> usize
```

- [ ] **Step 1: Write the failing tests.** In `shelf_thumb::tests` (build DIBs with `crate::clipboard::image::tests::dib24` and a local 32 bpp one):

```rust
#[test]
fn clip_preview_from_dib_scales_and_keeps_the_picture() {
    let t = from_dib(&dib24(2048, 1024), PREVIEW_SIDE).unwrap();
    assert_eq!((t.w, t.h), (1024, 512));
    assert_eq!(&t.bgra[..4], &[255, 0, 0, 255]);                 // left is blue
    assert_eq!(&t.bgra[t.bgra.len() - 4..], &[0, 0, 255, 255]);  // right is red
    let small = from_dib(&dib24(50, 40), PREVIEW_SIDE).unwrap();
    assert_eq!((small.w, small.h), (50, 40));
    assert!(from_dib(b"garbage", PREVIEW_SIDE).is_none());
}
```
  and `clip_preview_from_dib_is_upright_and_opaque`: a 1 x 2 bottom-up 32 bpp DIB, top pixel `[1, 2, 3, 0]`, bottom `[9, 8, 7, 128]`, comes out as `[1, 2, 3, 255, 9, 8, 7, 255]`.

  In `clipboard::preview::tests`:
  - `clip_preview_kind_by_card`: Image -> `Some(Image)`; Text, Link, Code -> `Some(Text)`; Color -> `None`; Files `[a.PNG]` there -> `Some(Image)`, not there -> `None`; `[a.pdf]` -> `None`; `[a.png, b.png]` -> `None`; `[]` -> `None`.
  - `clip_preview_source_by_card`: image with `Original::Raw` or `Packed` -> that `Source::Original`; image with `full: None` -> `None`; one file -> `Source::File(path)`; text -> `None`.
  - `clip_preview_loads_raw_and_packed_alike`: `load` of `Raw(dib24(300, 200))` equals `load` of its `pack::pack` result, size (300, 200); a `Packed` whose `png` is `vec![1, 2, 3]` -> `None`. (COM for `pack` as in `pack.rs` tests.)
  - `clip_preview_titles`: `Lang::Id`: "Screenshot · 1920 × 1080"; `small` -> equals `i18n::clip_image_small(Lang::Id, true)`; file -> "a.PNG"; text "halo" -> "Teks · 4 karakter"; link -> "Tautan" (compare with `clip_text_meta`).
  - `clip_preview_scroll_stays_in_range`: `scroll_by(0, 3, 23, 100) == 3`; `(1, -3, 23, 100) == 0`; `(76, 3, 23, 100) == 77`; `(5, 3, 23, 10) == 0`.

- [ ] **Step 2: Run** `cargo test --locked clip_preview`. Expected: does not compile (missing functions).

- [ ] **Step 3: Implement.** In `shelf_thumb.rs` move everything in `decode_file` after the source is made (size check, scaler, converter, `CopyPixels`) into `unsafe fn scaled(wic: &IWICImagingFactory, source: &IWICBitmapSource, max_side: u32) -> Option<Thumb>`, used by both. `from_dib` takes `png_pixels` rows into `CreateBitmapFromMemory`, as `GUID_WICPixelFormat32bppBGR` for 32 bpp (alpha ignored, so opaque like the card's thumbnail) or `GUID_WICPixelFormat24bppBGR`, and joins COM as `decode` does. `load` of a file is `shelf_thumb::decode(path, PREVIEW_SIDE)`.

- [ ] **Step 4: Run** `cargo test --locked clip_preview` and `cargo test --locked shelf_thumb`. Expected: PASS.

- [ ] **Step 5: Commit** `feat(clipboard): preview pictures and which cards have one`

---

### Task 2: Open state and the tall panel

**Files (only these):**
- Modify: `src/model.rs`, `src/state.rs`, `src/ui/geometry.rs`, `src/ui/motion.rs`, `src/ui/panel_tips.rs`
- Modify: `src/ui/render.rs`, `src/ui/render_panel.rs` (the types below and `panel_kind` calls)
- Modify: `src/ui/demo.rs`, `src/app.rs`, `src/app_clip.rs` (new fields at existing literals and calls only)

**Interfaces:**
- Produces:

```rust
// model.rs
Event::ClipPreview(Option<u64>)   // open on card id, or close
Hit::ClipPreviewBack
// state.rs
pub fn clip_preview(&self) -> Option<u64>
ShownPanel { .., pub clip_preview: Option<u64> }
// geometry.rs: Page::Clipboard with clip_preview -> ShapeKind::PanelTall
pub fn panel_kind(page: Page, cli_tall: bool, cleaner: bool, clip_preview: bool) -> ShapeKind
// motion.rs
SubView { .., pub clip_preview: bool }
// render.rs
#[derive(Clone, Copy)]
pub struct ClipPreviewView<'a> { pub id: u64, pub title: &'a str, pub body: ClipPreviewBody<'a> }
#[derive(Clone, Copy)]
pub enum ClipPreviewBody<'a> {
    Image(&'a PreviewState),                                  // shelf_thumbs::PreviewState
    Text { text: &'a str, mono: bool, scroll: usize },        // scroll in lines
}
ClipView { .., pub preview: Option<ClipPreviewView<'a>> }
```

- [ ] **Step 1: Write the failing tests.** In `state::tests` (helpers `st`, `open_on`, `leave`):

```rust
#[test]
fn clip_preview_opens_on_the_clipboard_page_only_and_back_closes_it() {
    let t0 = Instant::now();
    let mut s = st();
    open_on(&mut s, Page::Notes, t0);
    s.apply(Event::ClipPreview(Some(7)), t0);
    assert_eq!(s.clip_preview(), None);
    open_on(&mut s, Page::Clipboard, t0);
    s.apply(Event::ClipPreview(Some(7)), t0);
    assert_eq!(s.clip_preview(), Some(7));
    assert!(s.apply(Event::Click(Hit::ClipPreviewBack), t0).is_empty());
    assert_eq!(s.clip_preview(), None);
    assert_eq!(s.view(), View::Panel(Page::Clipboard));
}
```
  - `clip_preview_ends_with_the_page_and_the_panel`: open, `Event::PageFlick { next: true }` -> `None`, and still `None` back on the page; open again, `leave` -> `None`.
  - `clip_preview_keeps_the_closing_panel_tall`: `shown_panel()` taken while open has `clip_preview: Some(7)`; after `leave`, `panel_kind(shown.page, shown.cli_tall, shown.cleaner.is_some(), shown.clip_preview.is_some()) == ShapeKind::PanelTall`.

  In `geometry::tests`, `clip_preview_panel_is_tall`: `(Page::Clipboard, false, false, true)` -> `PanelTall`; `(Page::Clipboard, true, true, false)` -> `Panel`; `(Page::Notes, false, false, true)` -> `Panel`.
  In `motion::tests`, `clip_preview_reveals_over_the_clipboard_page_and_nowhere_else`: as `the_shelf_preview_reveals_over_the_shelf_and_nowhere_else`, for `Page::Clipboard`.
  In `panel_tips::tests`, `clip_preview_back_has_the_back_tip`: the tip of `Hit::ClipPreviewBack` equals that of `Hit::ShelfPreviewBack`.

- [ ] **Step 2: Run** `cargo test --locked clip_preview`. Expected: does not compile.

- [ ] **Step 3: Implement the reducer.** `Event::ClipPreview(id)` sets `id` only while `view() == View::Panel(Page::Clipboard)`. End it next to the `cli_menu` rule (`state.rs` about line 1220: another page, or the panel not open). `Hit::ClipPreviewBack` clears it, guarded by the Clipboard page like the other `Hit::Clip*`.

- [ ] **Step 4: Thread the size through.** Every `panel_kind` call gets the fourth argument: `App::panel_kind` from `state.clip_preview().is_some()`, `panel_rest_h` from `shown.clip_preview.is_some()`, the three renderer calls (`render.rs` 7030, `render_panel.rs` 493 and 531) from `frame.clip.preview.is_some()`, existing tests `false`. `panel_snap` fills `SubView.clip_preview`. Every `ClipView` literal gets `preview: None` (Task 4 fills the app's).

- [ ] **Step 5: Run** `cargo test --locked clip_preview`, `cargo test --locked motion::`, `cargo test --locked panel_tips`, `cargo test --locked closing_panel` and `cargo test --locked the_shown_panel`. Expected: PASS.

- [ ] **Step 6: Commit** `feat(clipboard): preview state and the tall panel`

---

### Task 3: Drawing the preview

**Files (only these):**
- Modify: `src/ui/panel_layout.rs`, `src/ui/render.rs`, `src/ui/render_panel.rs`, `src/ui/geometry.rs` (`HitRegions`), `src/ui/demo.rs`

**Interfaces:**
- Consumes: Task 2's `ClipPreviewView`, `ClipPreviewBody`, `ClipView.preview`, `Hit::ClipPreviewBack`; existing `shelf_preview_layout`, `paint_shelf_preview`, `ShelfPreviewView`.
- Produces:

```rust
// panel_layout.rs
pub const CLIP_TEXT_LINE_H: f32 = 16.0;
#[derive(Clone, Debug, PartialEq)]
pub struct ClipTextLayout { pub rows: usize, pub total: usize, pub scroll: usize, pub scrollbar: Option<Rect> }
#[derive(Clone, Debug, PartialEq)]
pub struct ClipPreviewLayout { pub frame: ShelfPreviewLayout, pub text: Option<ClipTextLayout> }
/// `text`: the wrapped line count and the wanted scroll (clamped here); `None` for a picture.
pub fn clip_preview_layout(s: ShapeRect, strip: bool, text: Option<(usize, usize)>) -> ClipPreviewLayout
PageLayout::ClipPreview(ClipPreviewLayout)
// render.rs, on Renderer, for Task 4
pub fn over_clip_preview(&self, x: f32, y: f32) -> bool          // physical px, over the body
pub fn clip_preview_span(&self) -> Option<(usize, usize)>        // (rows, total) of the text last drawn
pub fn drop_clip_preview(&self)                                  // frees the big bitmap and the wrapped lines
```

- [ ] **Step 1: Write the failing layout tests** in `panel_layout::tests`, for Pill and Notch, strip on and off, shape `PanelTall`:
  - `clip_preview_layout_scrolls_a_long_text`: `text: Some((100, 999))` gives `rows == (image.h / 16.0).floor()`, `scroll == 100 - rows`, and a scrollbar `CLIP_SCROLLBAR_W` wide, right of `frame.image`, its bottom at `frame.image.bottom()` (within 0.5). `Some((3, 5))` gives scroll 0 and no scrollbar. `None` gives `text: None`. Without the strip, `rows >= 22`.
  - `clip_preview_takes_clicks_on_its_back_button_only`: the regions of `PageLayout::ClipPreview`, without those every page has (Settings, dots), are exactly `[Hit::ClipPreviewBack]`.
  - Add the preview (picture, short text, long text) to the list of all layouts (about line 5430) and to the `drawn` match (about line 8369), so the shared no-overlap and inside-the-panel tests cover it.

- [ ] **Step 2: Write the failing text test** in `render_panel::tests` (renderer set up as in `the_preview_strings_hold_their_boxes_in_both_fonts`). `clip_preview_lines_keep_every_character`, in both UI fonts, prose and mono, at the width of `frame.image`:
  - `"a\r\n\r\n\tb  c\n    d \u{1F600}\n"` gives the lines `["a", "", "\tb  c", "    d \u{1F600}", ""]`.
  - 60,000 times `'x'`: more than 100 lines, joined they equal the input, and each measures at most the box width + 0.5.
  - `""` gives at most one, empty, line.

- [ ] **Step 3: Run** `cargo test --locked clip_preview`. Expected: does not compile.

- [ ] **Step 4: Implement the layout.** Split the arithmetic of `clip_scrollbar` into a helper over total rows, shown rows and scroll that both use; the cards' scrollbar must not change.

- [ ] **Step 5: Implement the text.** Two new formats beside `clip_value`: the text face at 12 and the mono face at 11, both `DWRITE_WORD_WRAPPING_WRAP`, uniform spacing 16 / 12, no trimming. `fn clip_preview_lines(&self, id: u64, text: &str, mono: bool, w: f32) -> Rc<Vec<String>>` wraps the whole text once with a layout, cuts its UTF-16 at each `DWRITE_LINE_METRICS` (`length` minus `newlineLength`; the two-step call is in `card_surface.rs::first_baseline`), and caches the result by id, `mono`, UI font and `w`. Only the visible lines are drawn, each with `text_colored` in a box 4 px wider than the column, so a line never wraps twice. If the long word does not break, use `DWRITE_WORD_WRAPPING_EMERGENCY_BREAK`.

- [ ] **Step 6: Implement the page.** `Page::Clipboard if page == frame.page && frame.clip.preview.is_some()` lays out `ClipPreview`. A picture is painted by `paint_shelf_preview` with `ShelfPreviewView { name: title, state, key: &format!("clip:{id}") }`; a text by its back button, `heading(title)`, lines in `p.text`, and the scrollbar as the cards' (secondary, 0.55). `HitRegions` gets the body rect and the span, set on every settled frame and `None` on any other layout; `clip_list` is `None` while the preview shows.

- [ ] **Step 7: Add a paint test** `clip_preview_paints_and_reports_its_body` in `render.rs` tests (helpers `with_frame_tweaked`, `painted`): a 100-line text preview on `PanelTall` makes `over_clip_preview` true at the body's centre, `over_clip_list` false there, and `clip_preview_span()` `Some((rows, 100))`; a picture preview gives `None` for the span; after a frame without preview, `over_clip_preview` is false.

- [ ] **Step 8: Demo scenes** on `ShapeKind::PanelTall`, listed in the module doc: `clipboard-preview-image` (1024 x 576 `demo_gradient`, "Screenshot · 1920 × 1080"), `clipboard-preview-small` (184 x 104, the "pratinjau kecil" title), `clipboard-preview-text` (about 40 lines, scrolled 5) and `clipboard-preview-code` (10 indented lines).

- [ ] **Step 9: Run** `cargo test --locked clip_preview`, `cargo test --locked panel_layout`, `cargo test --locked the_preview_strings` and `cargo test --locked every_panel_text`. Expected: PASS. Look at the four scenes with `--demo` (how: the header of `demo.rs`), Pill and Notch, and say in the report what was seen or that the screen was locked.

- [ ] **Step 10: Commit** `feat(clipboard): draw the picture and text preview`

---

### Task 4: Menu, worker and input

**Files (only these):**
- Modify: `src/app_clip.rs`, `src/app.rs`
- Modify: `src/model.rs`, `src/state.rs` (one event, ignored by the reducer)
- Modify: `src/i18n.rs` (`ClipPreviewTextMenu => "Pratinjau teks", "Preview text"`)

**Interfaces:**
- Consumes: everything Tasks 1 to 3 produce; existing `tray::card_menu`, `Event::MenuOpen`, `shelf::{probe, Probe}`.
- Produces:

```rust
// model.rs, handled everywhere `ShelfDecoded` is (drain's list, App's match, the reducer's ignore arm)
Event::ClipPreviewReady { id: u64, thumb: Option<Arc<Thumb>> }
// app_clip.rs
pub(super) struct ClipPreview { pub id: u64, pub title: String, pub body: PreviewBody }
pub(super) enum PreviewBody { Image(PreviewState), Text { text: String, mono: bool, scroll: usize } }
impl ClipPreview {
    /// The preview as it opens, and what the worker must load (`None`: nothing, it is complete).
    fn open(clip: &Clip, kind: PreviewKind, lang: Lang) -> (ClipPreview, Option<Source>)
    /// The worker's answer; `clip` is the card now.
    fn answer(&mut self, id: u64, thumb: Option<Arc<Thumb>>, clip: Option<&Clip>, lang: Lang)
}
ClipState { .., pub preview: Option<ClipPreview> }
/// The open preview's card is no longer in the history.
fn preview_gone(open: Option<u64>, history: &History) -> bool
/// The card Enter copies: the previewed one, else the selected one.
fn enter_target(open: Option<u64>, items: &[&Clip], chosen: Option<u64>) -> Option<u64>
```

- [ ] **Step 1: Write the failing tests** in `app_clip` tests (helpers `text`, `image`, `ingest`):
  - `clip_preview_opens_by_kind`: an image with an original is `Loading` with a source, title "... · W × H"; with `full: None` it is `Ready` with the card's thumbnail, no source and the small title; code has `mono: true`, scroll 0 and the text unchanged (leading spaces and final newline kept).
  - `clip_preview_falls_back_to_the_thumbnail`: `answer(id, None, Some(image clip))` -> `Ready` with its thumbnail and the small title; for a Files clip or `clip: None` -> `Failed`; another id, or a second answer, changes nothing.
  - `clip_preview_ends_when_its_card_is_gone`: `preview_gone(Some(id), &h)` is false, then true after `h.delete(id)`; `preview_gone(None, &h)` is false.
  - `clip_preview_enter_copies_the_previewed_card`: `enter_target(Some(a), items, Some(b)) == Some(a)`; `enter_target(None, ..)` equals `effective(..)`.
  - In `i18n::tests`, `clip_preview_menu_text`: both strings, exactly.

- [ ] **Step 2: Run** `cargo test --locked clip_preview`. Expected: does not compile.

- [ ] **Step 3: Menu.** A right-click on a card selects it as now; then `RightClick::ClipMenu(id)` when `preview::kind(clip, |p| shelf::probe(p) == Probe::File)` is `Some`, else `Done`. `open_clip_card_menu(hwnd, id)` is modelled on `open_shelf_card_menu`: `MENU_OPEN` guard, `MenuOpen(true)`, `tray::card_menu` with the one label, then open the preview *before* `MenuOpen(false)`. The kind is worked out again after the menu: a card that went meanwhile opens nothing.

- [ ] **Step 4: Open and load.** `App::clip_preview_open(id, kind)` stores `ClipState.preview`, applies `Event::ClipPreview(Some(id))`, then hands the `Source` to one `"clip-preview"` thread that runs `preview::load` and posts `ClipPreviewReady` (pattern: `shelf_decode`). A thread that cannot start is answered with `None`. The answer redraws through `redraw_clip`.

- [ ] **Step 5: Show.** The frame's `ClipView.preview` comes from `ClipState.preview` when its id is the one in `leaving.clip_preview` (a closing panel) or else in `state.clip_preview()`. It must be `Some` whenever the reducer's is: otherwise the drawn and the wanted panel sizes differ and the page never takes clicks.

- [ ] **Step 6: End and free.**
  - At the start of `refresh`, beside `sync_lyrics`: if `preview_gone`, apply `Event::ClipPreview(None)`. `redraw_clip` calls `refresh` instead of `draw` in that case, so the panel also shrinks. `clip_on_lock` calls `redraw_clip` after it cleared.
  - At the end of `refresh`, and in the frame step right after `self.leaving = None`: when neither the state, `leaving` nor `closed_panel` has a `clip_preview`, take `ClipState.preview`; only if there was one, call `renderer.drop_clip_preview()` (the shelf shares that bitmap slot).

- [ ] **Step 7: Wheel and keys.**
  - `on_wheel`, before the `over_clips` branch: over the preview's body on the Clipboard page the notch is always spent; a text scrolls `WHEEL_LINES` per notch, computed as for the CLI output but with the sign turned (a notch away from the user goes up), through `preview::scroll_by` and `clip_preview_span`.
  - `on_clip_key` with a preview open: Escape applies `Event::ClipPreview(None)` and nothing else; Up and Down scroll one line, PageUp and PageDown `rows` lines; Enter uses `enter_target`.
  - `on_clip_changed`: when the typed text really changed, the preview ends. `clip_hover` does nothing while a preview is open.

- [ ] **Step 8: Run** `cargo test --locked clip_preview`, `cargo test --locked app::clip`, `cargo test --locked shelf_menu` and `cargo check --release --locked`. Expected: PASS, and no new warning.

- [ ] **Step 9: Commit** `feat(clipboard): right-click a card to preview its picture or text`

---

## After the tasks (orchestrator, per AGENTS.md)

- Memory: a note `clipboard-preview` linked from the index, `[[clipboard-history]]` and `[[shelf-image-preview]]`; README's Clipboard row mentions the right-click.
- By hand, owner: right-click a fresh screenshot, an older one, one from before a restart, an image file copied in Explorer, a long text, some code; close with the back button and with Esc; leave the island while a preview is open.
