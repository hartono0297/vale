---
tags: [decision, clipboard, preview, image, text]
date: 2026-12-10
---

# Clipboard: right-click a card to preview it

Specs: `docs/superpowers/specs/2026-12-10-clipboard-preview-design.md` and, for
the originals on disk and the enlarged view,
`2026-12-10-clipboard-sharp-preview-design.md`. Builds on
[[clipboard-history]] and reuses the drawing, texts, menu helper and bitmap slot
of [[shelf-image-preview]]. Code: `src/clipboard/preview.rs` (which cards, what
to load, titles, scroll range), `src/app_clip.rs` (menu, worker, keys, wheel),
`clip_preview` in `src/state.rs` (open or not), `paint_clip_preview` in
`src/ui/render_panel.rs`.

## Decisions

- **Pictures and texts.** Image cards and a card with exactly one existing image
  file get "Pratinjau gambar"; text, link and code cards get "Pratinjau teks". A
  colour, several files, a folder or any other file has no menu.
- **The panel grows to `PanelTall` (560 x 440)** while the preview is open. The
  owner picked this over the shelf's normal-size preview (a full-screen shot would
  be about 380 x 215) and over a window of its own.
- **Every image card opens.** Its original comes from memory, else from its
  sealed file ([[clipboard-originals-on-disk]]). With neither, only the thumbnail
  (at most 184 x 128) is left and the title says "pratinjau kecil".
- **A click enlarges the picture to its real size** (one picture pixel per screen
  pixel), the pointer moves it, a second click shows it whole. Geometry is the
  pure `src/ui/clip_zoom.rs`; `App` keeps the zoom in `ClipPreview`. The first
  version only fitted the picture, and the owner called it "kecil banget": of 300
  real screenshots 86 shrank below half size in the 520 px wide body. A wide strip
  opens enlarged for the same reason.
- **The click hint is its own text beside the title** (`clip_zoom_head_boxes`), so
  a long title is cut and the hint never is. It is the only sign that the picture
  takes a click.
- **A click or a wheel notch on the content never closes it or turns the page**,
  unlike the shelf: the panel shrinks on close, so a pointer in its lower part
  would end up outside and the whole panel would go.
- **The reducer owns whether it is open, `App` owns what it shows.** `App` stores
  the content before it applies `Event::ClipPreview(Some(id))`. `ClipView.preview`
  must be `Some` whenever the reducer's is: otherwise the wanted and the drawn
  panel sizes differ and the page takes no clicks.
- A transparent image file keeps its transparency, as on the shelf; clipboard
  bitmaps are opaque, as on their cards.

## Gotchas

- **The rule that ends the preview runs after the linger is armed** in
  `IslandState::apply`. Beside the `cli_menu` rule it came too early: in
  `OpenMode::Hover` the pointer is on the menu and off the island, so closing the
  menu ended the preview it had just opened.
- **The preview has no hit regions while the panel grows.** `clip_preview_wheel`
  spends the notch during that motion, or it would turn the page.
- **Its two text formats skip the tabular figures**: [[tabular-figures-long-text]].
- `drop_clip_preview` also empties the shelf preview's bitmap slot, so it is
  called only when a Clipboard preview was held.

## Accepted

A sideways touchpad flick turns the page and ends the preview. A timed notice over
the panel hides it and it comes back after. When an app goes fullscreen the short
fade shows the cards. Whether a picture takes a click is worked out when it loads,
not again when the display scale or the notice strip changes.
