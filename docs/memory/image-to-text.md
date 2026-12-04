---
tags: [decision, screenshot, ocr, clipboard, privacy]
date: 2026-12-04
---

# Ambil teks (Get text): image to text from a screenshot

Reads the text in a screenshot with Windows' own OCR and puts it on the
clipboard. Part of [[screenshot-snap]], spec in
`docs/superpowers/specs/2026-12-04-image-to-text-design.md`.

- **Where.** An "Ambil teks / Get text" button in the editor toolbar (before
  Salin) and in the On screen bar (after Salin); Ctrl+Shift+C in both. No
  global hotkey and no setting: the owner wants it as part of the screenshot
  flow only. See [[hotkeys]].
- **Engine.** `Windows.Media.Ocr`, offline. The language comes from the user
  profile languages, else the first installed OCR language; none gives "OCR
  Windows belum terpasang". Windows has no Indonesian OCR pack, but the
  English engine reads Indonesian (Latin letters) fine.
- **Rejected.** Bundled Tesseract (exe size, data files) and cloud OCR (breaks
  the offline principle). Size: [[exe-size]].
- **Privacy.** OCR reads `render_bgra(base, doc)`, the picture with its
  annotations, so text the user pixelated never comes back.
- **Worker.** Thread `vale-ocr`, MTA COM, 10 s deadline (the `join_by!`
  pattern). One read at a time (`READING` flag): a held Ctrl+Shift+C and double
  clicks are ignored while one runs. Release is `panic = "abort"`, so its
  `catch_unwind` only guards debug and test builds.
- **Clipboard.** The island writes the text as its own copy
  (`clip.own_sequence`), like search and captions: no second copy notice, and
  not added to the clipboard history ([[clipboard-history]]).
- **Cards.** "Teks disalin · N baris" with the first line; separate cards for
  empty, no language and failure. A busy clipboard shows the failure card.
- **Gotcha: the card after the On screen overlay.** Right after the overlay
  closes, the island's 1 s fullscreen poll can still say fullscreen (the
  overlay is Vale's own topmost window) and the reducer drops `Copied` notices
  while fullscreen. Fix: `on_shot_text` calls `fullscreen_now()` first, and
  `state.rs` holds the "shot-text" card (`held_text_copy`, at most
  `HELD_COPY_MAX` 5 s) until `Fullscreen(false)`.
- **Open follow-up.** The editor's minimum client width grew from about 995 to
  about 1100 logical px with the extra button. Work areas of about 1000-1095
  logical px (for example 1366 px at 125 %) clip Tutup.
- **Cargo.** `windows` features added: `Media_Ocr`, `Graphics_Imaging`,
  `Globalization`. No new crate.
- **Test filter gotcha.** The module of `src/app_shot.rs` is `app::shot::`, not
  `app_shot::`.
