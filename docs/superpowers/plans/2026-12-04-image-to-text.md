# Image to text (OCR) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An "Ambil teks / Get text" button in the screenshot editor and in the on-screen ("Langsung di layar") capture bar that reads the picture's text with Windows OCR, puts it on the clipboard and shows a notch card.

**Architecture:** A new module `src/ocr.rs` renders the picture with its annotations (`shot_edit::export::render_bgra`, so pixelated text stays hidden), runs `Windows.Media.Ocr` on a worker thread and hands an `OcrOutcome` to a sink. `App` registers the sink (like `shot_edit::set_saved_sink`), receives `Event::ShotText`, writes the text to the clipboard as an island-own copy and raises the notice. The inline bar and the editor toolbar each get one button that calls `ocr::spawn_read`.

**Tech Stack:** Rust 2024, crate `windows` 0.62.2 (WinRT `Media_Ocr`, `Graphics_Imaging`, `Globalization`, existing `Storage_Streams`), Win32/Direct2D.

**Spec:** `docs/superpowers/specs/2026-12-04-image-to-text-design.md`

## Global Constraints

- Local/offline only: Windows' own OCR, no network, no bundled model.
- No new global hotkey, no Settings row; no OCR from shelf, clipboard images or files.
- OCR reads the flattened picture (`render_bgra(base, doc)`), never the bare base.
- The UI thread never waits on OCR; the WinRT call runs on a worker with COM initialised MTA and a 10 s deadline.
- Copy, both languages (`src/i18n.rs` `keys!`, must pass the existing fit test):
  - button: "Ambil teks" / "Get text"; tooltip adds " (Ctrl+Shift+C)"
  - success title: "Teks disalin · N baris" / "Text copied · N lines" (1 → "1 line"; Indonesian has no plural)
  - empty: "Tidak ada teks di gambar ini" / "No text in this picture"
  - no OCR language: title "OCR Windows belum terpasang" / "Windows OCR isn't installed", body "Tambah bahasa di Pengaturan Windows" / "Add a language in Windows Settings"
  - failure: "Gagal membaca teks, coba lagi" / "Couldn't read the text, try again"
- Shortcut `Ctrl+Shift+C` in both modes (plain `Ctrl+C` stays Salin).
- Builds: `CARGO_TARGET_DIR=C:\Users\hartono\AppData\Local\vale-target-image-to-text`. Tests: run focused filters (`cargo test --locked <module>::`), not the 15-minute full suite, until the final merge check.

## Review Focus

1. Text the user pixelated before clicking "Ambil teks" must not appear in the result → `spawn_read` must take `(base, doc)` and render; Task 1 pins it with `the_ocr_input_is_the_rendered_picture`.
2. A crop larger than `OcrEngine::MaxImageDimension` (wide multi-monitor drag) must still be read, not fail → Task 1 `a_huge_picture_is_shrunk_to_fit_the_engine`.
3. A tiny crop or one with only whitespace/blank pixels must say "Tidak ada teks", not "Gagal" → Task 1 `blank_lines_make_an_empty_outcome` and `a_blank_picture_reads_as_empty_or_no_language`.
4. The clipboard is busy when the text arrives → the failure card, clipboard untouched → Task 2 `text_notice` test for the busy case.
5. Demo processes (`--demo`, no sink set) must not crash or write the clipboard → Task 1 `telling_without_a_sink_does_nothing`.

---

### Task 1: `src/ocr.rs` — OCR worker, outcome and sink

**Files:**
- Create: `src/ocr.rs`
- Modify: `src/main.rs` (add `mod ocr;` in alphabetical order), `Cargo.toml` (`[dependencies.windows]` features: add `"Media_Ocr"`, `"Graphics_Imaging"`, `"Globalization"`)

**Interfaces:**
- Consumes: `capture::Shot { w: u32, h: u32, bgra: Vec<u8> }`, `shot_edit::Annotation`, `shot_edit::export::render_bgra(&Shot, &[Annotation]) -> Option<Vec<u8>>` (needs COM on the thread).
- Produces:
  - `#[derive(Clone, Debug, PartialEq, Eq)] pub enum OcrOutcome { Text { text: String, lines: usize }, Empty, NoLanguage, Failed }`
  - `pub fn set_text_sink(sink: impl Fn(OcrOutcome) + Send + 'static)`, `pub fn clear_text_sink()`, `pub(crate) fn tell_text(outcome: OcrOutcome)` (no-op without a sink)
  - `pub fn spawn_read(base: Arc<Shot>, doc: Vec<Annotation>)` — spawns a named thread `"vale-ocr"`: `CoInitializeEx(COINIT_MULTITHREADED)`, render, `read_text`, `tell_text`.
  - `pub(crate) fn read_text(w: u32, h: u32, bgra: &[u8]) -> OcrOutcome` (blocking, COM already initialised)
  - pure: `pub(crate) fn outcome_from_lines(lines: &[String]) -> OcrOutcome`, `pub(crate) fn fit_within(w: u32, h: u32, max: u32) -> (u32, u32)`, `pub(crate) fn shrink_bgra(w: u32, h: u32, bgra: &[u8], to: (u32, u32)) -> Vec<u8>`

- [ ] **Step 1: Write the failing tests** in `src/ocr.rs` `#[cfg(test)] mod tests`:

```rust
#[test]
fn lines_join_with_a_break_and_count() {
    let l = vec!["Rapat Kamis".to_string(), " jam 10 ".to_string()];
    assert_eq!(outcome_from_lines(&l), OcrOutcome::Text { text: "Rapat Kamis\njam 10".into(), lines: 2 });
}
#[test]
fn blank_lines_make_an_empty_outcome() {
    assert_eq!(outcome_from_lines(&[]), OcrOutcome::Empty);
    assert_eq!(outcome_from_lines(&["  ".into(), "".into()]), OcrOutcome::Empty);
}
#[test]
fn a_huge_picture_is_shrunk_to_fit_the_engine() {
    assert_eq!(fit_within(800, 600, 2600), (800, 600));
    assert_eq!(fit_within(5200, 1000, 2600), (2600, 500));
    assert_eq!(fit_within(1000, 7800, 2600), (333, 2600));
    let px = shrink_bgra(4, 2, &[7u8; 32], (2, 1));
    assert_eq!(px.len(), 2 * 1 * 4);
}
#[test]
fn telling_without_a_sink_does_nothing() {
    clear_text_sink();
    tell_text(OcrOutcome::Empty); // must not panic
}
#[test]
fn a_blank_picture_reads_as_empty_or_no_language() {
    // Real WinRT call: a white 200x60 picture has no text. NoLanguage only
    // where Windows has no OCR language at all.
    com_mta(); // test helper: CoInitializeEx(None, COINIT_MULTITHREADED)
    let out = read_text(200, 60, &[255u8; 200 * 60 * 4]);
    assert!(matches!(out, OcrOutcome::Empty | OcrOutcome::NoLanguage), "{out:?}");
}
#[test]
fn the_ocr_input_is_the_rendered_picture() {
    // Pins Review Focus 1: the bytes read are render_bgra(base, doc), not base.
    // Factor the render step as `fn input_pixels(base: &Shot, doc: &[Annotation]) -> Option<Vec<u8>>`
    // and assert it equals render_bgra for a base with one Pixelate annotation
    // and differs from base.bgra.
}
```

(Fill the last test with a 40x40 base of alternating black/white columns and one `Annotation::Pixelate` over the whole picture; use the Pixelate variant as declared in `src/shot_edit/mod.rs`.)

- [ ] **Step 2: Run to see them fail**

Run: `cargo test --locked ocr::` — Expected: compile errors (module/functions missing).

- [ ] **Step 3: Implement** in `src/ocr.rs`:
  - Sink: `static TEXT_SINK: Mutex<Option<Box<dyn Fn(OcrOutcome) + Send>>>`, same shape as `SAVED_SINK` in `src/shot_edit/mod.rs:945-968`.
  - `fit_within`: keep aspect, scale so the longer side is ≤ `max`, round down, never 0. `shrink_bgra`: nearest-neighbour.
  - `read_text`: engine = `OcrEngine::TryCreateFromUserProfileLanguages()`, else the first of `OcrEngine::AvailableRecognizerLanguages()` via `TryCreateFromLanguage`; no engine → `NoLanguage`. Shrink to `fit_within(w, h, OcrEngine::MaxImageDimension()?)`. Bytes → `IBuffer` with `Storage::Streams::DataWriter` (`WriteBytes`, `DetachBuffer`) → `SoftwareBitmap::CreateCopyWithAlphaFromBuffer(buf, BitmapPixelFormat::Bgra8, w, h, BitmapAlphaMode::Premultiplied)`. `RecognizeAsync` joined with a 10 s deadline (copy the `join_by!` pattern from `src/google/http.rs:23-43`). Lines → `outcome_from_lines`. Any WinRT error → `Failed`.
  - `spawn_read`: thread as in Interfaces; render failure → `tell_text(Failed)`.

- [ ] **Step 4: Run tests** — `cargo test --locked ocr::` → all PASS. Also `cargo build --release --locked` → OK; note `target/release/vale.exe` size before and after for the exe-size note.

- [ ] **Step 5: Commit** — `git add src/ocr.rs src/main.rs Cargo.toml` → `feat(ocr): Windows OCR worker with outcome sink`

---

### Task 2: island side — event, notice, clipboard write, strings

**Files:**
- Modify: `src/model.rs` (`Event::ShotText { outcome: crate::ocr::OcrOutcome }` next to `ShotFileSaved`), `src/state.rs` (add `Event::ShotText { .. }` to the ignored-event arm at ~:1036), `src/app.rs` (register the sink next to `set_saved_sink` at ~:622; dispatch `Event::ShotText` next to `ShotFileSaved` at ~:1972), `src/app_shot.rs` (notice builder + handler), `src/i18n.rs` (all keys of this feature, incl. the buttons used by Tasks 3-4)

**Interfaces:**
- Consumes: `ocr::OcrOutcome`, `ocr::set_text_sink`.
- Produces (used by Tasks 3 and 4):
  - i18n keys `ShotGetText` ("Ambil teks", "Get text"), `ShotTextCopied` ("Teks disalin", "Text copied"), `ShotTextNone`, `ShotTextNoLang`, `ShotTextNoLangHint`, `ShotTextFailed` (copy in Global Constraints)
  - `pub fn shot_text_lines(lang: Lang, n: usize) -> String` in `i18n.rs`: Id `"{n} baris"`, En `"1 line"` / `"{n} lines"`
  - in `app_shot.rs`: `pub(crate) fn text_notice(outcome: &OcrOutcome, copied: bool) -> Notice` and `App::on_shot_text(&mut self, outcome: OcrOutcome, now: Instant)`

- [ ] **Step 1: Write failing tests** in `app_shot.rs` tests (set the language with the module's existing test helper):

```rust
#[test]
fn read_text_says_copied_with_the_line_count_and_first_line() {
    let n = text_notice(&OcrOutcome::Text { text: "Rapat Kamis\njam 10".into(), lines: 2 }, true);
    assert_eq!(n.title, "Teks disalin · 2 baris");
    assert_eq!(n.body, "Rapat Kamis");
    assert_eq!(n.kind, NoticeKind::Copied);
}
#[test]
fn a_busy_clipboard_turns_read_text_into_the_failure() {
    let n = text_notice(&OcrOutcome::Text { text: "a".into(), lines: 1 }, false);
    assert_eq!(n.title, "Gagal membaca teks, coba lagi");
    assert_eq!(n.kind, NoticeKind::ShotSaved { path: None });
}
#[test]
fn empty_and_missing_language_say_so() {
    assert_eq!(text_notice(&OcrOutcome::Empty, false).title, "Tidak ada teks di gambar ini");
    let n = text_notice(&OcrOutcome::NoLanguage, false);
    assert_eq!((n.title.as_str(), n.body.as_str()), ("OCR Windows belum terpasang", "Tambah bahasa di Pengaturan Windows"));
}
```

And in `i18n.rs` tests: `shot_text_lines(Lang::En, 1) == "1 line"`, `(Lang::En, 3) == "3 lines"`, `(Lang::Id, 3) == "3 baris"`.

- [ ] **Step 2: Run to see them fail** — `cargo test --locked app_shot::` and `cargo test --locked i18n::` → compile errors.

- [ ] **Step 3: Implement.**
  - `text_notice`: key `"shot-text"`, source `tr(Key::ShotTitle)`. Success (`Text` and `copied`): title `"{ShotTextCopied} · {shot_text_lines}"`, body = first line, kind `Copied`. Every other case: kind `ShotSaved { path: None }` (longer duration, click dismisses), body empty except NoLanguage's hint.
  - `on_shot_text`: for `Text`, `win::write(self.hwnd, &[(CF_UNICODETEXT, win::utf16z(&text))])`; on `Some(seq)` set `self.clip.own_sequence = Some(seq)` (pattern: `src/app_captions.rs:745-767`); then `self.apply(Event::Notice(text_notice(&outcome, copied)), now)`.

- [ ] **Step 4: Run tests** — `cargo test --locked app_shot::`, `cargo test --locked i18n::` (includes the both-languages fit test), `cargo test --locked state::` → PASS.

- [ ] **Step 5: Commit** — `feat(ocr): copy read text and show the notch card`

---

### Task 3: on-screen capture bar button (runs parallel with Task 4)

**Files:**
- Modify: `src/capture/inline.rs`, `src/capture/overlay.rs` (only these)

**Interfaces:**
- Consumes: `Key::ShotGetText`, `ocr::spawn_read(Arc<Shot>, Vec<Annotation>)`.
- Produces: `Btn::Text`, `FinishKind::Text`, `BarLabels.text: f32`.

- [ ] **Step 1: Write failing tests** (update the existing ones in `inline.rs`):
  - bar order test (~:1180): `assert_eq!(order, [Btn::Copy, Btn::Text, Btn::Save, Btn::OpenEditor, Btn::Close]);`
  - tooltip tests (~:2034/2041): `tip(Btn::Text)` is `Some("Get text (Ctrl+Shift+C)")` / `Some("Ambil teks (Ctrl+Shift+C)")`
  - `assert!(FinishKind::Text.keeps_picture()); assert!(!finish_copies(FinishKind::Text, true));`

- [ ] **Step 2: Run to see them fail** — `cargo test --locked capture::` → FAIL.

- [ ] **Step 3: Implement.** `Btn::Text` after Copy in `bar_layout`; measure its label where the other `BarLabels` are measured; paint like the other text buttons; `Ctrl+Shift+C` → finish `Text` (plain `Ctrl+C` unchanged). In `overlay.rs` `finish_inline`: `FinishKind::Text` keeps the picture like Save; after the window is destroyed, if `!demo` call `crate::ocr::spawn_read(Arc::new(shot), doc)`. Demo: nothing.

- [ ] **Step 4: Run tests** — `cargo test --locked capture::` → PASS.

- [ ] **Step 5: Commit** — `feat(ocr): Ambil teks in the on-screen capture bar`

---

### Task 4: editor toolbar button (runs parallel with Task 3)

**Files:**
- Modify: `src/shot_edit/window.rs` (only this)

**Interfaces:**
- Consumes: `Key::ShotGetText`, `ocr::spawn_read`.
- Produces: `Hit::Text`; `Labels` becomes `[f32; 6]` with index 5 = "Ambil teks".

- [ ] **Step 1: Write failing tests** (in the layout tests at ~:2581+):
  - the right group from the edge in is Close, Save, Copy, Text: `Text`'s rect ends left of `Copy`'s with the same 8·ui gap, and does not overlap `left_end` at the editor's minimum width.
  - `tip(Hit::Text)` is `Some("Ambil teks (Ctrl+Shift+C)")` in Id.

- [ ] **Step 2: Run to see them fail** — `cargo test --locked shot_edit::` → FAIL.

- [ ] **Step 3: Implement.** Add `Hit::Text` to the right group after `Copy`; tooltip arm; paint arm like Copy; `do_hit` → `do_text(hwnd)`: demo → `say(e, tr(Key::EditDemoNoClipboard), Tone::Hint)`; else clone `e.base` and `e.session.doc` and call `crate::ocr::spawn_read`. Keys: `0x43` with Shift → `Hit::Text`, without → `Hit::Copy`. If the minimum window width no longer fits both groups, raise the minimum.

- [ ] **Step 4: Run tests** — `cargo test --locked shot_edit::` → PASS.

- [ ] **Step 5: Commit** — `feat(ocr): Ambil teks in the screenshot editor`

---

### Task 5: hand check and docs (controller)

- [ ] `cargo build --release --locked`, run `target/.../vale.exe`: PrtSc → editor → Ambil teks on a text window → paste in Notepad; switch Settings → Setelah capture → Langsung di layar → same; pixelate a word first → it is not in the pasted text. (Owner verifies on their screen.)
- [ ] Log the exe size change in `docs/memory/exe-size.md`; add `docs/memory/image-to-text.md` (OCR choice, flattened input, island-own copy, no history) and link it in `docs/memory/index.md`; README feature line.
