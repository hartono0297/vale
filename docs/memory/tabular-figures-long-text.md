---
tags: [gotcha, directwrite, text, performance]
date: 2026-12-10
---

# Tabular figures freeze on long, number-heavy text

`fonts::text_layout` calls `SetTypography` once per run of digits. Over a long
text with many runs the cost grows quadratically, on the UI thread. 60,000
characters of `1,1,1,…` took 5.4 s to wrap in a debug build (DM Sans, 520 px), and
58 ms without the typography.

- `Renderer::layout` therefore makes a plain layout for the two preview formats of
  [[clipboard-preview]] (`Fonts::is_clip_preview`). Any other view that lays out a
  whole document needs the same.
- Skip it for measuring, wrapping **and** drawing together. Digits have other
  widths with `tnum`, so lines wrapped one way and drawn the other wrap twice.
- A test text of one repeated letter does not show this. Use digits.
