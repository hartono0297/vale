---
tags: [decision, media, render, gotcha]
date: 2026-12-18
---

# Music cover: a wide picture shows whole

The owner (2026-12-18): the Music page cover looked "burik, seperti terzoom".
Spec `docs/superpowers/specs/2026-12-18-music-cover-whole-design.md`, plan
beside it.

## Why it looked bad

- **Chrome sends a small picture.** A YouTube video in Chrome hands the media
  session a **150 x 84 px PNG** (16:9). Chromium caps the artwork it gives
  Windows at 150 px (`kDesiredImageSize = 150` in its
  `system_media_controls_notifier.cc`, downloaded with `max_bitmap_size` = that
  size). Vale cannot get a bigger one: the session carries no address of the
  original, and fetching one online would tell a third party what the user
  watches.
- **Vale cropped and stretched it.** The 196 dip Music cover cover-cropped the
  frame to its middle 84 x 84 ("zoomed") and D2D's linear brush stretched that
  2.3 times ("burik"). Not a regression: both date from the first renderer
  (2026-10-25).
- **How it was measured:** a read-only GSMTC probe in PowerShell while the
  video played. PowerShell cannot cast the thumbnail stream, so the probe calls
  `AsStreamForRead` through reflection.

## What it does now

- **Music page:** a picture whose long side is more than 1.3 times its short
  side (checked as `long * 10 > short * 13`, so 130 x 100 stays cropped) shows
  whole, centred, over a blurred and darkened copy of itself (decoded at 48 px
  short side, `glass::box_blur3` radius 3, `glass::grade(.., 1.0, 0.5)`,
  forced opaque). Covers up to 1.3:1 (album art, the demo's 240 x 192) still
  fill the square. The owner picked this from a mockup with the real
  thumbnail, over one flat colour or a cover in the picture's shape.
- **Every art decode that enlarges** uses WIC high-quality cubic to the exact
  drawn size; shrinking stays Fant. No decode grows past 1024 px on its long
  side (`ART_DECODE_MAX`): a 1 x 20000 sliver PNG is only a few KB.
- **The art cache** keys on a kind (`Crop` for the notch, `Fit` and `Blurred`
  for the Music page); `ART_SLOTS` is 3 so one track's three bitmaps stay
  together.
- **The compact notch** still crops (a whole 16:9 frame would be a sliver at
  22 dip).
- **The lyrics card thumbnail** is cropped to its centre square (a WIC clipper)
  before scaling, instead of being squashed; its colour sample still reads the
  whole picture. See [[lyrics-card]].

## Gotchas

- **Snap only the letterboxed side.** A 1:1 decode drawn at a fractional device
  pixel is blurred by half a pixel by the linear brush, so `whole_rect` rounds
  the gap side's origin to device pixels. Snapping the side the picture fills
  too would move it off the area's edge when that edge is itself fractional
  (150 %), showing a sliver of the blurred copy. See [[d2d-bitmaps-vs-pixels]].
- **Pin the call sites.** The paint tests call `paint_art` directly and the
  demo art is under 1.3:1, so `art_music_page_shows_a_wide_cover_whole`
  paints the real Music page with a 160 x 90 picture to catch a swapped
  `whole` flag.

Related: [[media-session-priority]], [[exe-size]].
