# Clipboard Sharp Preview Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Inside Orca, the orchestrator runs one worker per task instead (see the owner's ORCA.md).

**Goal:** Image cards keep their original across restarts, and a click in the preview enlarges the picture to its real size.

**Architecture:** A new `clipboard/originals.rs` mirrors the image cards' originals as one DPAPI-sealed file each, driven by the existing history save (`persist::run_write`), and reads one back on demand. A new pure `ui/clip_zoom.rs` holds the zoom geometry; the renderer draws from it and `App` keeps the zoom state. No change to `ClipImage` or the DICB v1 file.

**Tech Stack:** Rust 2024, `windows` crate (WIC, DPAPI, Direct2D). No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-10-clipboard-sharp-preview-design.md`

## Global Constraints

- Disk limit: 20 MB (`20 * 1024 * 1024`) of sealed files. Folder: `clipboard-images` beside `clipboard-history.bin`.
- Files exist only while "Simpan setelah restart" is on, and only for cards in the history.
- `clipboard-history.bin` stays DICB v1, byte for byte the same format.
- The preview's load and the history save never pack, decode or write on the UI thread (the save at shutdown does, as now).
- Real size: one picture pixel per physical screen pixel; at most 4096 px on the long side.
- UI text, exactly: "klik: perbesar" / "click: enlarge", "klik: utuh" / "click: whole", "pratinjau kecil" / "small preview".
- The File shelf's preview and the Clipboard text preview look and behave as now.
- Tests never touch `%APPDATA%` or the real clipboard; files go under `target/test-tmp/` (see `persist.rs` `temp_dir`).
- Run only the filters a task names, never the full suite (about 15 minutes).
- Comments and names in English, in the style of the file around them.
- Search by name; line numbers drift.

## Review Focus

1. A card deleted, cleared or pushed out by the cap leaves no file behind, even when Vale stopped before the cleanup. (Task 1, `clip_originals_go_with_their_card`, `clip_originals_startup_sweeps_strays`)
2. A damaged or unreadable image file: the preview, a copy and a drag fall back to the thumbnail, no crash. (Task 1, `clip_originals_damage_is_none`; Task 3, `clip_preview_saved_original_that_is_damaged_falls_back`)
3. A picture larger than the limit does not push the smaller ones out. (Task 1, `clip_originals_stay_within_the_limit`)
4. 125 % and 150 % display scale: real size is in screen pixels, and a picture that already fits offers no click. (Task 2, `clip_zoom_counts_screen_pixels`)
5. The pointer on the back button or the title does not move the enlarged picture. (Task 3, `clip_zoom_follows_the_pointer_over_the_picture_only`)

## Order

| Task | Needs | May run beside |
|---|---|---|
| 1 Originals on disk | none | 2 |
| 2 Zoom view | none | 1 |
| 3 Wiring | 1 and 2 merged | none |

Tasks 1 and 2 share no file. Items nothing uses yet give dead-code warnings until Task 3: add no `allow`; Task 3 ends with none left.

---

### Task 1: Originals on disk

**Files (only these):**
- Create: `src/clipboard/originals.rs`
- Modify: `src/clipboard/mod.rs`, `src/clipboard/persist.rs`, `src/clipboard/store.rs`

**Interfaces:**
- Consumes (existing): `pack::pack(&[u8]) -> Option<Packed>`, `dpapi::{protect, unprotect, wipe}`, `store::{Clip, ClipImage, Original, Packed, PngLayout, MAX_IMAGE_BYTES}`.
- Produces:

```rust
// src/clipboard/originals.rs
pub const DISK_BUDGET: u64 = 20 * 1024 * 1024;
/// `clipboard-images` beside the history file `history`.
pub fn dir_for(history: &Path) -> PathBuf
/// Where `img`'s original is kept in `dir`: "{width}x{height}-{fingerprint:016x}.bin".
pub fn file(dir: &Path, img: &ClipImage) -> PathBuf
/// The original sealed in `path`; `None` when missing, not ours or damaged.
pub fn read(path: &Path) -> Option<Packed>
/// `dir` follows `items`: files without a card go, originals not yet there are written.
pub fn sync(dir: &Path, items: &[Clip])
/// Files in `dir` that belong to no image of `items` go.
pub fn sweep(dir: &Path, items: &[Clip])
pub fn remove_all(dir: &Path)
/// Card `id` gets its original back in memory from `dir` when it has none. True when it did.
pub fn bring_back(history: &mut History, id: u64, dir: &Path) -> bool

// src/clipboard/store.rs, impl History
/// Entry `id`'s original read back from disk, set only when it is an image with
/// none. The budget is not applied here (it is about to be pasted or dragged).
pub fn set_saved(&mut self, id: u64, packed: Packed) -> bool
```

- [ ] **Step 1: Write the failing tests** in `originals::tests`. Build cards with `store::ingest` of `ClipSnapshot { dib: Some(dib24(w, h)), only_bitmaps: true, .. }`. Put the limit in `fn sync_within(dir, items, budget: u64)` so tests can pass a small one; `sync` calls it with `DISK_BUDGET`.
  - `clip_originals_round_trip`: after `sync`, `pack::unpack(&read(&file(dir, img)).unwrap())` equals the raw DIB, for a card holding `Raw` and for one holding `Packed`; the file does not contain the bytes `\x89PNG` (sealed); no `.tmp` is left.
  - `clip_originals_are_written_once`: a second `sync` with the same cards, after setting one's `full` to `None`, leaves the file's bytes unchanged.
  - `clip_originals_go_with_their_card`: three cards synced, one deleted from the history, one pinned, then `clear_unpinned`: after each `sync` exactly the files of the cards still there exist.
  - `clip_originals_stay_within_the_limit`: cards oldest to newest A (pinned), B, C (far larger than the rest), D. With a budget that fits A + B + D but not C: A, B and D are kept, C is not. With a budget that fits only two small ones: A and D.
  - `clip_originals_damage_is_none`: `read` of a missing file, of `b"garbage"`, of a sealed but truncated plaintext, and of one whose `raw_len` says more than `MAX_IMAGE_BYTES` is `None`.
  - `clip_originals_bring_back`: with `full: None` and the file there, `bring_back` is true and `packed()` is `Some`; false for a text card, an unknown id, a card that has an original, and a missing file (`full` stays `None`).

  In `persist::tests`:
  - `clip_originals_follow_the_history_file`: `run_write(&path, Write::Save(items))` writes the history and the image's file; `start_items(&path, true)` returns the cards and keeps the file; `run_write(&path, Write::Remove)` removes the history and the folder; with both recreated, so does `start_items(&path, false)`.
  - `clip_originals_startup_sweeps_strays`: an extra `1x1-0000000000000000.bin` and a `x.bin.tmp` in the folder are gone after `start_items(&path, true)`; the card's own file stays.

- [ ] **Step 2: Run** `cargo test --locked clip_originals`. Expected: does not compile (missing module).

- [ ] **Step 3: Implement `originals.rs`.**
  - Plaintext, little endian: `b"VCIO"`, version `u16` = 1, layout `u8` (0 `Bgra { w, h }`, 1 `Gray { stride, h }`), its two `u32`, `raw_len` `u32`, then `head`, `tail`, `png`, each a `u32` length and its bytes, and nothing after. Wipe the plaintext after sealing and after reading, as `persist` does. Seal with `w!("Vale clipboard image")`. Write to `.bin.tmp`, then rename.
  - `sync_within`: `sweep` first (a removed card's file goes before anything slow), then the image cards, pinned first and otherwise newest first (a stable sort). Each costs its file's length if the file exists, else the sealed length of its original (`Raw` is packed here; no original, or one that does not pack: skip it). Past the budget: remove its file if there is one and go on with the next card. All I/O errors are ignored: that card only loses sharpness.
  - Join COM around the packing as `preview::load` does (`CoInitializeEx` MTA, uninitialize only when it succeeded).

- [ ] **Step 4: Hook it into `persist.rs`.** In `run_write`: `Save` calls `save_to` first and then `sync(&dir_for(path), &items)`; `Remove` also calls `remove_all`. In `start_items`, with `persist` on: load, then `sweep`. Update the module docs of `persist.rs` and `mod.rs`, and the "memory only, never saved" comments on `Original`, `ClipImage` and `FULL_BUDGET` in `store.rs`.

- [ ] **Step 5: Run** `cargo test --locked clip_originals` and `cargo test --locked clipboard::`. Expected: PASS.

- [ ] **Step 6: Commit** `feat(clipboard): keep image originals on disk, sealed`

---

### Task 2: Zoom view

**Files (only these):**
- Create: `src/ui/clip_zoom.rs`
- Modify: `src/ui/mod.rs`, `src/ui/panel_layout.rs`, `src/ui/panel_tips.rs`, `src/ui/render.rs`, `src/ui/render_panel.rs`, `src/ui/demo.rs`, `src/model.rs`, `src/state.rs`, `src/i18n.rs`
- Modify: `src/app_clip.rs`: only what the new types need to compile (`ClipPreview::view` passes `full: None, zoom: None, clickable: false`; an empty `ClipAction::PreviewZoom` arm)

**Interfaces:**
- Produces:

```rust
// src/ui/clip_zoom.rs (pure). `px`: the picture's size in pixels; `scale`: physical
// pixels per logical px; `body`: the preview's image box, logical px.
/// At its real size the picture is larger than `body` in some direction.
pub fn can_zoom(px: (u32, u32), scale: f32, body: Rect) -> bool
/// It overflows in exactly one direction and fitting it would go below half its real size.
pub fn opens_zoomed(px: (u32, u32), scale: f32, body: Rect) -> bool
/// Which part a pointer at (x, y) (logical px) looks at: 0..=1 each way, the
/// outer tenth of the box on each side already being the end.
pub fn look_at(body: Rect, x: f32, y: f32) -> (f32, f32)
/// Where the enlarged picture is drawn: real size, the part `look` in `body`,
/// centred in a direction that fits, its origin on a whole physical pixel.
pub fn place(px: (u32, u32), scale: f32, body: Rect, look: (f32, f32)) -> Rect

// src/ui/render.rs
#[derive(Clone, Copy)]
pub struct ClipPicture<'a> {
    pub state: &'a PreviewState,
    /// The picture at its real size, when that is more than `state` holds.
    pub full: Option<&'a Arc<Thumb>>,
    /// The part the enlarged view looks at; `None`: the whole picture, fitted.
    pub zoom: Option<(f32, f32)>,
    /// A click enlarges it, or shows it whole again.
    pub clickable: bool,
}
// ClipPreviewBody::Image(&PreviewState) becomes ClipPreviewBody::Image(ClipPicture<'a>)

// src/ui/panel_layout.rs: ClipPreviewLayout gains `pub clickable: bool`
// (clip_preview_layout sets false; page_layout in render_panel.rs sets it from the view)
// src/model.rs: Hit::ClipPreviewImage, ClipAction::PreviewZoom
// src/i18n.rs: Key::ClipZoomIn, Key::ClipZoomOut, Key::ClipSmallTitle, and
/// "Screenshot · pratinjau kecil": the preview's title for a card with only its thumbnail.
pub fn clip_small_title(lang: Lang, screenshot: bool) -> String
```

- [ ] **Step 1: Write the failing tests.** With `body = Rect { x: 20.0, y: 60.0, w: 520.0, h: 350.0 }`, in `clip_zoom::tests`:

```rust
#[test]
fn clip_zoom_only_when_the_real_size_overflows() {
    assert!(can_zoom((1920, 1080), 1.0, BODY));
    assert!(can_zoom((638, 28), 1.0, BODY));
    assert!(!can_zoom((520, 350), 1.0, BODY));
    assert!(!can_zoom((184, 104), 1.0, BODY));
}
#[test]
fn clip_zoom_counts_screen_pixels() {
    assert!(can_zoom((700, 300), 1.0, BODY));
    assert!(!can_zoom((700, 300), 1.5, BODY));
    assert_eq!(place((1500, 1050), 1.5, BODY, (0.0, 0.0)).w, 1000.0);
}
#[test]
fn clip_zoom_opens_enlarged_for_strips_only() {
    assert!(opens_zoomed((1676, 317), 1.0, BODY)); // the owner's kind of shot
    assert!(opens_zoomed((400, 3000), 1.0, BODY));
    assert!(!opens_zoomed((638, 28), 1.0, BODY)); // fits at 0.8
    assert!(!opens_zoomed((1920, 1080), 1.0, BODY)); // overflows both ways
    assert!(!opens_zoomed((300, 200), 1.0, BODY));
}
#[test]
fn clip_zoom_reaches_every_edge() {
    assert_eq!(look_at(BODY, 70.0, 90.0), (0.0, 0.0));   // inside the outer tenth
    assert_eq!(look_at(BODY, 490.0, 380.0), (1.0, 1.0));
    assert_eq!(look_at(BODY, 0.0, 999.0), (0.0, 1.0));   // outside: clamped
    let a = place((1676, 317), 1.0, BODY, (0.0, 0.0));
    assert_eq!((a.x, a.w, a.h), (20.0, 1676.0, 317.0));
    assert!((a.y - 76.5).abs() <= 0.5);                  // fits in height: centred
    let b = place((1676, 317), 1.0, BODY, (1.0, 1.0));
    assert_eq!((b.right(), b.y), (540.0, a.y));
}
```
  Others:
  - `panel_layout::tests::clip_zoom_picture_takes_a_click_only_when_clickable`: as `clip_preview_takes_clicks_on_its_back_button_only`, with `clickable` set: `[Hit::ClipPreviewBack, Hit::ClipPreviewImage]`. The existing test stays as it is.
  - `state::tests::clip_zoom_click_keeps_the_preview_open`: with a preview open, `Event::Click(Hit::ClipPreviewImage)` returns `[Effect::Clip(ClipAction::PreviewZoom)]` and `clip_preview()` stays `Some`; off the Clipboard page it returns nothing.
  - `render::tests::clip_zoom_paints_the_part_looked_at`: set up as `clip_preview_paints_and_reports_its_body`. A 1600 x 100 opaque `full`, left half pure blue, right half pure red, `state` `Ready` with a 4 x 4 green thumb. The pixel at the body's centre is blue with `zoom: Some((0.0, 0.0))`, red with `Some((1.0, 0.0))`, green with `None`; with a zoom, a pixel 4 px left of the body equals the same pixel with `None` (the picture is clipped).
  - `i18n::tests::clip_zoom_texts`: the three strings in both languages as in Global Constraints; `clip_small_title(Lang::Id, true) == "Screenshot · pratinjau kecil"`, `(Lang::En, false) == "Image · small preview"`.
  - `panel_tips`: `Hit::ClipPreviewImage` joins the hits without a tip, beside `Hit::ShelfPreviewImage`.

- [ ] **Step 2: Run** `cargo test --locked clip_zoom`. Expected: does not compile.

- [ ] **Step 3: Implement.** In `paint_clip_preview`:
  - The heading is the title, plus " · " and `ClipZoomOut` when zoomed or `ClipZoomIn` when not, only when `clickable`.
  - With `zoom` and a `Ready` state: back button, heading, then `full` (else the `Ready` thumb) at `place(..)` with `self.scale`, inside `PushAxisAlignedClip(body)`. Get its bitmap from `shelf_preview_bitmap` (its cache already tells two decodes of one card apart).
  - Otherwise `paint_shelf_preview` as now, unchanged.
  - `regions()` adds `Hit::ClipPreviewImage` on `l.frame.image` when `clickable`.

- [ ] **Step 4: Demo.** New scene `clipboard-preview-strip` (`ClipDemo::PreviewStrip`, `PanelTall`): a 1676 x 317 `demo_gradient` as `full`, its 1024 px version as `state`, `zoom: Some((0.0, 0.0))`, clickable. `PreviewImage` becomes clickable with no zoom; `PreviewSmall` uses `clip_small_title`.

- [ ] **Step 5: Run** `cargo test --locked clip_zoom`, `cargo test --locked clip_preview`, `cargo test --locked shelf_preview`, `cargo test --locked panel_tips` and `cargo test --locked ui::demo`. Expected: PASS.

- [ ] **Step 6: Commit** `feat(clipboard): draw an enlarged preview picture`

---

### Task 3: Wiring

**Files (only these):**
- Modify: `src/clipboard/preview.rs`, `src/app_clip.rs`, `src/app.rs`, `src/model.rs`, `src/state.rs` (the event's pattern only, if needed)

**Interfaces:**
- Consumes: everything under "Produces" in Tasks 1 and 2.
- Produces:

```rust
// src/clipboard/preview.rs
/// The long side of the picture kept for the enlarged view, in pixels.
pub const FULL_SIDE: u32 = 4096;
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    /// At most `PREVIEW_SIDE`: the whole picture, fitted.
    pub fit: Arc<Thumb>,
    /// At most `FULL_SIDE`, only when that is more than `fit`.
    pub full: Option<Arc<Thumb>>,
}
// enum Source gains Saved(PathBuf): a sealed file of `originals`
pub fn source(clip: &Clip, originals: &Path) -> Option<Source>
pub fn load(source: &Source) -> Option<Loaded>

// src/model.rs
Event::ClipPreviewReady { id: u64, loaded: Option<Loaded> }

// src/app_clip.rs
// PreviewBody::Image becomes a struct variant:
Image { state: PreviewState, full: Option<Arc<Thumb>>, zoom: Option<(f32, f32)>, clickable: bool }
```

- [ ] **Step 1: Write the failing tests.** In `preview::tests`:
  - `clip_preview_source_by_card` (extend): an image with no original gives `Source::Saved(path)` when `originals::file(dir, img)` exists, `None` when it does not; one with an original still gives `Source::Original`.
  - `clip_preview_loads_the_real_size_too`: `dib24(2000, 100)` loads `fit` 1024 x 51 and `full` 2000 x 100; `dib24(300, 200)` and `dib24(1024, 10)` have `full: None`; `dib24(5000, 10)` has `full` 4096 wide.
  - `clip_preview_loads_a_saved_original`: a card synced to a test folder: `load(&Source::Saved(path)) == load(&Source::Original(raw))`; a garbage file gives `None`.
  - `clip_preview_titles`: the small title is now `i18n::clip_small_title`.

  In `app_clip::tests`:
  - `clip_preview_saved_original_that_is_damaged_falls_back`: opened from `Source::Saved`, answered with `None`: the card's thumbnail, the small title, not clickable, no zoom.
  - `clip_zoom_opens_strips_enlarged`: answers of 1676 x 317, 1920 x 1080 and 300 x 200 with body 520 x 350 at scale 1.0 give (`zoom`, `clickable`) = (`Some((0.0, 0.0))`, true), (`None`, true), (`None`, false).
  - `clip_zoom_toggles_at_the_pointer`: toggling a clickable picture with the pointer at the body's centre gives `Some` of about (0.5, 0.5) (within 0.001), again gives `None`; one that is not clickable, a loading one and a text stay as they are.
  - `clip_zoom_follows_the_pointer_over_the_picture_only`: a move over the body changes `zoom` and reports a redraw; a move outside the body, or with `zoom: None`, changes nothing and reports none.
  - Update the existing `clip_preview_opens_by_kind` and `clip_preview_falls_back_to_the_thumbnail` to the new types and title.

- [ ] **Step 2: Run** `cargo test --locked clip_preview`. Expected: does not compile.

- [ ] **Step 3: Implement `preview.rs`.** Unpack a `Packed` or `Saved` original once for both sizes. Make `full` only when `fit`'s long side is `PREVIEW_SIDE`, and drop it when it is no larger than `fit`. Files go through `shelf_thumb::decode` the same way.

- [ ] **Step 4: Implement the preview side of `app_clip.rs`.**
  - Pure methods on `ClipPreview`, which the tests use: `answer(&mut self, id, loaded: Option<Loaded>, clip: Option<&Clip>, lang, body: Rect, scale: f32)`, `toggle_zoom(&mut self, body: Rect, at: (f32, f32))`, `follow(&mut self, body: Rect, at: (f32, f32)) -> bool` (true: redraw). The size used for `can_zoom` and `opens_zoomed` is `full`'s, else the shown thumb's. Points are logical px.
  - `App::clip_preview_body(&self) -> Rect`: `shelf_preview_layout(shape_for(style, ShapeKind::PanelTall), strip).image`, as `clip_rows` gets its shape. Scale: `self.gesture_scale()`.
  - `clip_hover`: with a preview open, run `pointer_moved` and then `follow`, redrawing only when it says so. No card is selected, as now.
  - `ClipAction::PreviewZoom`: `toggle_zoom` at `self.clip.pointer` (its redraw is the one at the end of `perform_clip`).

- [ ] **Step 5: Copy and drag at full size.** Call `originals::bring_back(&mut self.clip.history, id, &originals::dir_for(&persist::path()))` at the start of `copy_clip` (not for `plain`) and of `clip_drag_file`. Everything after it already handles a `Packed` original, including one that does not unpack.

- [ ] **Step 6: Run** `cargo test --locked clip_preview`, `cargo test --locked clip_zoom`, `cargo test --locked clip_originals`, `cargo test --locked app_clip` and `cargo test --locked clipboard::`. Expected: PASS. Then `cargo build --release --locked`: no new warnings.

- [ ] **Step 7: Commit** `feat(clipboard): sharp previews after a restart, click to enlarge`

---

## Finish (orchestrator, with the project's docs step)

- `docs/guide.md`: the Clipboard paragraph ("A picture from before a restart…", "A card restored after a restart only has its small preview…"), and the data table: `clipboard-history.bin` holds no full-size images, new row `clipboard-images\` (sealed originals, 20 MB, only with *Keep after restart*).
- `README.md` privacy paragraph: image originals are in the encrypted clipboard files too.
- Memory: `clipboard-preview`, `clipboard-history` ("a restored image copies back at thumbnail size" is no longer true), `clipboard-privacy`, and their index lines.
- The owner checks by hand: take a wide screenshot, restart Vale, preview it (readable, follows the mouse, click shows it whole), paste it somewhere (full size), delete the card (its file goes from `%APPDATA%\Vale\clipboard-images` within about 2 seconds). Image cards from before the install stay small.
