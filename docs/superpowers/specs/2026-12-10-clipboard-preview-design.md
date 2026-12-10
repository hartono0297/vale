---
tags: [spec, clipboard, preview, image, text]
date: 2026-12-10
---

# Clipboard: preview a card (design)

Owner's words: "gw mau setiap image di clipboard, bisa di click kanan terus
preview", then "kalau image, mau liat preview image dlu, dan kalau text mau bisa
liat preview text dulu". The owner picked approach B below ("ikutin saran u") and
approved this design with its mockup on 2026-12-10.
Everything marked *my call* was proposed, not asked for.

## Intent

See what a Clipboard card holds before using it, without pasting it anywhere.
Right-click a card, pick the preview, and the panel shows the whole picture or
the whole text.

## Approaches considered

- A. Inside the panel at its normal size (560 x 290), exactly like the File
  shelf's preview. Simplest, but a full-screen screenshot is only about
  380 x 215 and a text shows about 14 lines.
- **B. Inside the panel, which grows to the tall size (560 x 440) while the
  preview is open (picked).** The shape exists already (`ShapeKind::PanelTall`,
  the enlarged CLI page). A 16:9 picture is about 520 x 290, a text about 24
  lines. Slightly more work than A.
- C. A window of its own. As large as the screen, but a new window with its own
  placement, fullscreen, capture and theme rules: too heavy for "look first".

## Which cards

| Card | Right-click |
|---|---|
| Image (screenshot or copied picture) | "Pratinjau gambar" / "Preview image" |
| Files: exactly one file, an image by its extension, still there (*my call*) | "Pratinjau gambar" |
| Text, Link, Code | "Pratinjau teks" / "Preview text" |
| Colour, several files, a folder, any other file (*my call*) | as today: selects the card, no menu |

The right-click still selects the card first. Its buttons (pin, plain text,
delete), a left click (copies) and a drag out are unchanged.

## What shows

```
(‹)  Screenshot · 1920 × 1080      ⚙
     the picture, or the whole text
```

- **Title.** Image: the card's own line ("Screenshot · 1920 × 1080"). Only the
  thumbnail left: the existing "Screenshot · pratinjau kecil, aslinya tidak
  tersimpan". File: its name. Text: "Teks · 1234 karakter", "Tautan".
- **Image.** Contained, centred, never above 1:1, opaque like the card's
  thumbnail. "Memuat…" until it is ready, "Tidak bisa menampilkan gambar" when a
  file does not decode.
- **Every image card opens.** A raw or packed original is shown at up to
  1024 px. With no original (after a restart, or past the 16 MB budget), or one
  that will not unpack, the kept thumbnail (at most 184 x 128) shows, and the
  title says so.
- **Text.** All of it, exactly as copied (line breaks and indentation kept), long
  lines and long words wrapped, code in the mono font. The wheel scrolls it, with
  the cards' thin scrollbar when it does not fit.

## Closing

- The back button, or Esc while the search field has the keyboard (the first Esc
  closes only the preview). The panel goes back to its normal size and the cards
  are where they were (search, scroll, selection).
- It also ends when the page changes, the panel closes, or its card leaves the
  history (deleted, cleared, cleared on lock, pushed out by the cap). Typing in
  the search field ends it too, so the results are seen.
- With the search field focused, Up, Down, PageUp and PageDown scroll the text
  (nothing on a picture) and Enter copies the previewed card (*my call*: the cards
  they would move through are not on screen).
- **A click or a wheel notch on the picture or the text never closes it or turns
  the page** (*my call*, unlike the shelf, where a click on the picture closes).
  The panel shrinks on close: with the pointer in its lower part the pointer
  would end up outside and the whole panel would go.
- The panel is held open while the menu is (`Event::MenuOpen`), as on the shelf.

## Constraints

- No decode, unpack or file read on the UI thread; one short-lived worker per
  preview, no timer ([[bata-idle-power-budget]]).
- The large pixels live only while the preview is open (and its closing fade).
- Nothing is written to disk or logged, and the history does not change: no move
  to the front, no save, the packed original stays packed
  ([[clipboard-privacy]]).
- The shelf's preview looks and behaves as it does now. Its painting, loading and
  failed texts, bitmap cache and menu helper are reused, not copied.

## Not in this change

- Keeping full-size originals on disk so old pictures stay sharp after a restart.
- Zoom, pan, selecting text, or a copy button inside the preview (go back and
  click the card, as today).
- A tall preview on the shelf.

## Done means

Right-clicking any image card, and any text, link or code card, offers the
preview; it opens tall, shows the content above, and closes by the rules above.
Focused tests cover the menu targets, the panel size, the closing rules, the
text's scroll range and the DIB scaling; demo scenes `clipboard-preview-image`,
`clipboard-preview-small`, `clipboard-preview-text` and `clipboard-preview-code`
show the looks. By hand: a real right-click on a fresh screenshot, an older one,
one from before a restart, an image file copied in Explorer, and a long text.

## Left to the builder

Names of the new events and fields, the text's exact line height and paddings,
and lines per wheel notch (follow the CLI output).
