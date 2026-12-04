# Image to text (OCR) in the screenshot flow — design

Date: 2026-12-04. Status: approved by the owner 2026-12-04.

## Intent

The owner wants "image to text": read the text inside a picked part of the
screen and get it as plain text. Instead of a new hotkey, it lives inside the
screenshot flow the owner already uses (owner's choice): one new button,
**Ambil teks / Get text**, in both screenshot modes.

## Goals

- A button "Ambil teks" in the editor toolbar (default mode, `src/shot_edit/`)
  and in the bar of the on-screen mode "Langsung di layar" (`src/capture/inline.rs`).
- Click it: the text of the image goes to the clipboard as plain text and a
  short card shows in the notch ("Teks disalin · 3 baris" plus the first lines).
- Fully local and offline: Windows' own OCR (`Windows.Media.Ocr`), no network,
  no bundled model.

## Non-goals

- No new global hotkey, no Settings row.
- No OCR from shelf cards, clipboard images or image files (possible later).
- No text editing window ("Lihat semua"), no "Salin lagi" chip. Like every
  other copy the island makes itself (search result, captions), the text is
  not added to the clipboard history.
- No translation, no layout/table reconstruction.

## Anti-goals

- Text the user pixelated must never come back through OCR (privacy).
- The UI thread must never wait on OCR.
- No crash or silent nothing when Windows has no OCR language.

## Approach

One sensible way: Windows OCR through the `windows` crate (0.62.2), which
already is a dependency. Rejected: bundling Tesseract (adds many MB to the exe,
see `exe-size` note, and needs language data files); a cloud OCR API (breaks
the local/offline principle).

## Design

- **Which pixels.** The same flattened image that "Salin" would copy (the
  base shot with the annotations drawn in, pixelate included), so hidden text
  stays hidden. Format is the existing `capture::Shot` (BGRA, top-down).
- **Engine.** On a worker thread (MTA, like the other WinRT/COM workers):
  `OcrEngine::TryCreateFromUserProfileLanguages()`, and if that gives none,
  the first of `OcrEngine::AvailableRecognizerLanguages()`. BGRA → `SoftwareBitmap`
  (Bgra8, premultiplied or ignore alpha), scaled down to fit
  `OcrEngine::MaxImageDimension` if needed, then `RecognizeAsync` with a
  deadline (pattern: `join_by!` in `src/google/http.rs`). Result text = the
  `OcrResult.Lines` joined with a line break, trimmed.
  Indonesian has no Windows OCR pack; the English engine reads Indonesian
  (Latin letters) fine, so no language setting is needed.
- **Inline mode.** "Ambil teks" sits next to "Salin" in the bar. Clicking it
  closes the overlay like "Salin" does, then OCR runs and the card shows.
- **Editor.** "Ambil teks" sits in the right group before "Salin". The editor
  stays open; the notch card is the only feedback (planning call: the result
  comes back on a worker, the editor's status line is not involved).
- **Shortcut.** `Ctrl+Shift+C` in both modes (my call; `T` is the Text tool),
  shown in the tooltip.
- **Clipboard.** The worker hands the outcome to the island (`App`), which
  writes the text with `clipboard::win::write(self.hwnd, CF_UNICODETEXT)` and
  sets `clip.own_sequence`, the way the island's other text copies do, so no
  second copy notice fires.
- **Notch card.** A new timed notice: title "Teks disalin · N baris", body the
  first ~2 lines, cut with "…". No buttons.
- **Edge cases.**
  - No text found: card "Tidak ada teks di gambar ini"; clipboard unchanged.
  - No OCR language on Windows: card "OCR Windows belum terpasang" with a
    hint to add a language in Windows Settings; clipboard unchanged.
  - OCR error or timeout: card "Gagal membaca teks, coba lagi".
- **Strings.** Indonesian and English in `src/i18n.rs`, short enough for the
  existing fit test.
- **Cargo features.** Add the WinRT features the OCR path needs
  (`Media_Ocr`, `Graphics_Imaging`, `Globalization`); measure the exe size
  change and log it in the `exe-size` note.

## Left to the builder

- Exact button widths/icon, notice duration (follow the clipboard notice),
  timeout value, and how the flattened image is obtained in each mode.
- Tests: pure parts (line joining, preview cut, button order/layout, tooltips,
  i18n fit, the language fallback choice). The WinRT call itself is checked by
  hand in the real app.
