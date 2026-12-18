# Music cover: whole picture Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Inside Orca, one Orca coding worker runs each task (AGENTS.md, "The Orca flow").

**Goal:** On the Music page a wide or tall cover (a YouTube video frame from Chrome, 150 x 84 px) shows whole over a blurred, darkened copy of itself instead of being cropped and stretched 2.3 times; a cover smaller than its box is enlarged with cubic; the lyrics card thumbnail is cropped instead of stretched.

**Architecture:** The island's art decode and drawing stay in `src/ui/render.rs` (`paint_art`, `art_bitmap`, `decode_art`, the `CachedArt` cache). Pure helpers decide sizes, shapes and the scaler, and get unit tests; the WIC and Direct2D calls are covered by offscreen render tests (`painted`). The lyrics card keeps its own decode in `src/lyrics_card/window.rs` and only gains a centre-square crop for its thumbnail.

**Tech Stack:** Rust 2024, `windows` 0.62 (Direct2D on a software WIC render target; WIC decoder, scaler, clipper, format converter). No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-18-music-cover-whole-design.md`

## Global Constraints

- Windows 11 x64 only. `windows` 0.62 as in `Cargo.toml`: everything used here is in the features already enabled (`Win32_Graphics_Imaging`, `Win32_Graphics_Direct2D`); `Cargo.toml` and `Cargo.lock` do not change.
- Values from the spec, exactly: whole when the long side is more than 1.3 times the short side, checked as `long * 10 > short * 13`; `BLUR_SIDE = 48`; blur `glass::box_blur3` with radius 3; dim with `glass::grade(.., 1.0, 0.5)`; blurred copy alpha 255; `ART_DECODE_MAX = 1024`; `ART_SLOTS = 3`; kinds `Crop`, `Fit`, `Blurred`; enlarge with `WICBitmapInterpolationModeHighQualityCubic`, shrink with `WICBitmapInterpolationModeFant`; the compact view passes `whole = false`, the Music page `whole = true`.
- Tests: run only the `cargo test --locked <filter>` commands this plan names. Never the full suite (about 15 minutes). Tests never touch `%APPDATA%`, the real clipboard or the real media session, and never show a window.
- Never run `cargo fmt` (the repo is not rustfmt-clean). Format new code by hand like the code around it.
- Never stop the user's running Vale (`vale.exe`). Do not touch `%APPDATA%\Vale`.
- Comments: one short line that says why, two only when the second is a new fact. No em dash characters anywhere.
- Commit messages in the repo's style (`fix(music): ...`), at least one commit per task.

## Review Focus

1. A sliver thumbnail (a 1 x 20000 PNG is a few KB, well under the 2 MB cap): enlarging must not turn it into a huge bitmap. Task 1, `art_decode_size_never_grows_past_the_cap`.
2. 150 % DPI and a cover smaller than 196 dip (`media_panel_layout` takes `COVER.min(bottom - top)`, so a strip above the page shrinks it): the whole picture still fits and the blurred copy still frames it. Task 1, `art_paint_whole_holds_at_150_percent_in_a_smaller_box`.
3. A transparent PNG thumbnail: the blurred copy is opaque (as over black), so the panel never shows through the cover. Task 1, `art_blur_dims_and_makes_opaque`.
4. A tall (9:16) picture: whole and centred sideways on the Music page; its middle square in the lyrics card. Task 1, `art_decode_size_fills_the_box` and `art_whole_rect_centres_the_picture`; Task 2, `thumb_centre_square_of_wide_tall_and_square`.
5. A picture right on the line: 130 x 100 stays cropped, 131 x 100 goes whole, and a decode and its draw agree (never decoded for a crop and drawn whole). Task 1, `art_shows_whole_only_past_1_3` and `art_drawn_whole_matches_the_decode`. Known and fine: at about 450 % scale and up, a near-square cover whose cropped decode would pass 1024 px is capped, so it shows whole over a thin blurred band instead of cropped.

## Order

Task 1 and Task 2 touch different files and use nothing of each other: run them in parallel.

---

### Task 1: Whole cover over a blurred copy, cubic enlarging (`src/ui/render.rs`)

**Files:**
- Modify: `src/ui/render.rs`
  - WIC imports, lines 37-42: add `WICBitmapInterpolationMode` and `WICBitmapInterpolationModeHighQualityCubic`.
  - `ART_SLOTS`, lines 130-131: 2 becomes 3.
  - The art cache, lines 1477-1523 (`CachedArt`, `art_lookup`, `art_store`): a `kind` field and parameter; the new helpers go right after `art_store`.
  - `paint_compact`, line 4856: pass `false`.
  - `paint_art`, `art_bitmap`, `decode_art`, lines 5578-5667.
  - Tests: `art_is_cached_per_drawn_size`, lines 7313-7333; new tests at the end of `mod tests`.
- Modify: `src/ui/render_panel.rs`, line 5494 (`paint_media`): pass `true`.

**Interfaces:**
- Consumes: `glass::box_blur3(bgra: &mut [u8], w: u32, h: u32, r: u32)` and `glass::grade(bgra: &mut [u8], saturate: f32, brighten: f32)` (`src/ui/glass.rs:451`, `:468`; `glass` is already imported in render.rs); `Renderer::bgra_bitmap(&self, w: u32, h: u32, bgra: &[u8]) -> Result<Option<ID2D1Bitmap>>` (render.rs:5550); in tests `renderer()`, `painted()`, `rgb_at()`, `near_rgb()`, `Px::alpha()` (render.rs `mod tests`) and `crate::screenshot::win::encode_png(w: u32, h: u32, bgra: &[u8]) -> Option<Vec<u8>>` (needs COM on the thread; `renderer()` starts it).
- Produces (private to `ui::render`; nothing outside this task uses them):
  - `const BLUR_SIDE: u32 = 48;` `const BLUR_RADIUS: u32 = 3;` `const BLUR_DIM: f32 = 0.5;` `const ART_DECODE_MAX: u32 = 1024;` `const ART_SLOTS: usize = 3;`
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum ArtKind { Crop, Fit, Blurred }`
  - `fn shows_whole(w: u32, h: u32) -> bool`
  - `fn art_decode_size(w: u32, h: u32, pixels: u32, whole: bool) -> (u32, u32)`
  - `fn art_scaler(from: (u32, u32), to: (u32, u32)) -> Option<WICBitmapInterpolationMode>`
  - `fn drawn_whole(px: (u32, u32), pixels: u32) -> bool`
  - `fn whole_rect(area: Rect, w: f32, h: f32) -> Rect`
  - `fn cover_transform(area: Rect, w: f32, h: f32) -> Matrix3x2`
  - `fn blurred_copy(bgra: &mut [u8], w: u32, h: u32)`
  - `fn art_lookup<B: Clone>(cache: &mut Vec<CachedArt<B>>, key: &ArtKey, pixels: u32, kind: ArtKind) -> Option<Option<B>>`
  - `fn art_store<B>(cache: &mut Vec<CachedArt<B>>, key: ArtKey, pixels: u32, kind: ArtKind, bitmap: Option<B>)`
  - `Renderer::paint_art(&mut self, area: Rect, radius: f32, bytes: Option<&[u8]>, whole: bool) -> Result<()>`
  - `Renderer::art_bitmap(&mut self, bytes: &[u8], pixels: u32, kind: ArtKind) -> Result<Option<ID2D1Bitmap>>`
  - `Renderer::decode_art(&self, bytes: &[u8], pixels: u32, kind: ArtKind) -> Result<ID2D1Bitmap>`
  - `Renderer::art_brush(&self, bitmap: &ID2D1Bitmap, transform: &Matrix3x2) -> Result<ID2D1Brush>`

- [ ] **Step 1: Write the failing tests for the helpers**

Add at the end of `mod tests` in `src/ui/render.rs`:

```rust
    #[test]
    fn art_shows_whole_only_past_1_3() {
        assert!(shows_whole(150, 84), "Chrome's 16:9 video frame");
        assert!(shows_whole(84, 150), "a tall one too");
        assert!(shows_whole(480, 360), "4:3");
        assert!(shows_whole(131, 100));
        assert!(!shows_whole(130, 100), "exactly 1.3 stays cropped");
        assert!(!shows_whole(240, 192), "the demo cover (1.25) stays cropped");
        assert!(!shows_whole(150, 150));
        assert!(!shows_whole(0, 0));
    }

    #[test]
    fn art_decode_size_fills_the_box() {
        // Cropped: the short side fills the box.
        assert_eq!(art_decode_size(150, 84, 196, false), (350, 196));
        assert_eq!(art_decode_size(240, 192, 196, true), (245, 196), "near-square stays cropped");
        assert_eq!(art_decode_size(150, 150, 196, true), (196, 196));
        // Whole: the long side fills it.
        assert_eq!(art_decode_size(150, 84, 196, true), (196, 110));
        assert_eq!(art_decode_size(84, 150, 196, true), (110, 196));
        // The blurred copy.
        assert_eq!(art_decode_size(150, 84, BLUR_SIDE, false), (86, 48));
    }

    #[test]
    fn art_decode_size_never_grows_past_the_cap() {
        assert_eq!(art_decode_size(1, 20000, 22, false), (1, ART_DECODE_MAX));
        assert_eq!(art_decode_size(20000, 1, BLUR_SIDE, false), (ART_DECODE_MAX, 1));
        assert_eq!(art_decode_size(4000, 4000, 196, true), (196, 196), "shrinking is not capped");
    }

    #[test]
    fn art_scaler_enlarges_with_cubic_and_shrinks_with_fant() {
        assert_eq!(art_scaler((150, 84), (150, 84)), None);
        assert_eq!(art_scaler((640, 640), (196, 196)), Some(WICBitmapInterpolationModeFant));
        assert_eq!(art_scaler((150, 84), (196, 110)), Some(WICBitmapInterpolationModeHighQualityCubic));
        assert_eq!(art_scaler((150, 150), (196, 196)), Some(WICBitmapInterpolationModeHighQualityCubic));
    }

    #[test]
    fn art_drawn_whole_matches_the_decode() {
        for pixels in [22, 196, 245, 294] {
            for (w, h) in [
                (150, 84), (84, 150), (150, 150), (240, 192), (130, 100), (131, 100),
                (480, 360), (1280, 720), (64, 64), (1, 3), (3, 1), (1, 1),
            ] {
                let size = art_decode_size(w, h, pixels, true);
                assert_eq!(drawn_whole(size, pixels), shows_whole(w, h), "{w}x{h} in {pixels}");
            }
        }
    }

    #[test]
    fn art_whole_rect_centres_the_picture() {
        let square = Rect { x: 10.0, y: 20.0, w: 196.0, h: 196.0 };
        assert_eq!(whole_rect(square, 196.0, 110.0), Rect { x: 10.0, y: 63.0, w: 196.0, h: 110.0 });
        assert_eq!(whole_rect(square, 110.0, 196.0), Rect { x: 53.0, y: 20.0, w: 110.0, h: 196.0 });
        // A bitmap measured in other units is scaled to fit, as large as it can.
        let r = whole_rect(Rect { x: 0.0, y: 0.0, w: 150.0, h: 150.0 }, 196.0, 110.0);
        assert!((r.w - 150.0).abs() < 0.01 && (r.h - 150.0 * 110.0 / 196.0).abs() < 0.01, "{r:?}");
        assert!((r.y - (150.0 - r.h) / 2.0).abs() < 0.01, "{r:?}");
    }

    #[test]
    fn art_cover_transform_crops_the_long_side() {
        let m = cover_transform(Rect { x: 0.0, y: 0.0, w: 196.0, h: 196.0 }, 350.0, 196.0);
        assert_eq!((m.M11, m.M22, m.M31, m.M32), (1.0, 1.0, -77.0, 0.0));
        let m = cover_transform(Rect { x: 5.0, y: 5.0, w: 98.0, h: 98.0 }, 48.0, 86.0);
        assert!((m.M11 - 98.0 / 48.0).abs() < 1e-4 && (m.M31 - 5.0).abs() < 1e-4);
    }

    #[test]
    fn art_blur_dims_and_makes_opaque() {
        // A flat picture stays flat, at half brightness.
        let mut flat = [200u8, 100, 50, 255].repeat(20 * 10);
        blurred_copy(&mut flat, 20, 10);
        assert!(flat.chunks_exact(4).all(|p| p == [100, 50, 25, 255]), "{:?}", &flat[..4]);
        // A transparent picture reads as over black, and opaque.
        let mut clear = vec![0u8; 8 * 8 * 4];
        blurred_copy(&mut clear, 8, 8);
        assert!(clear.chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
        // One white column spreads sideways and is dimmed.
        let (w, h) = (21u32, 5u32);
        let mut line = [0u8, 0, 0, 255].repeat((w * h) as usize);
        for y in 0..h {
            let o = ((y * w + 10) * 4) as usize;
            line[o..o + 3].copy_from_slice(&[255, 255, 255]);
        }
        blurred_copy(&mut line, w, h);
        let at = |x: u32| line[((2 * w + x) * 4) as usize];
        assert!(at(10) > 0 && at(10) < 128, "{}", at(10));
        assert!(at(7) > 0, "three pixels away it is still lit");
        assert_eq!(at(0), 0, "ten pixels away the blur does not reach");
    }
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --locked ui::render::tests::art_`
Expected: FAIL to compile, `cannot find function shows_whole` (and the other new names).

- [ ] **Step 3: Implement the helpers**

In `src/ui/render.rs`: add `WICBitmapInterpolationMode` and `WICBitmapInterpolationModeHighQualityCubic` to the `windows::Win32::Graphics::Imaging` import, then put the constants, `ArtKind` and the helpers after `art_store` (about line 1523). Doc comments for the constants and the enum variants:

```rust
/// Short side of the blurred copy behind a whole cover, in px, whatever the box or DPI.
const BLUR_SIDE: u32 = 48;
/// Box radius of the copy's three blur passes: about 14 dip once stretched over a 196 dip cover.
const BLUR_RADIUS: u32 = 3;
/// Brightness the copy keeps, so the picture stands out over it.
const BLUR_DIM: f32 = 0.5;
/// No art decode grows past this on its long side: a 1 x 20000 sliver is a few KB as a PNG.
const ART_DECODE_MAX: u32 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtKind {
    /// Cropped to fill its square (the compact view).
    Crop,
    /// Cropped, or whole when `shows_whole` (the Music page).
    Fit,
    /// The blurred, dimmed copy behind a whole picture.
    Blurred,
}
```

- `shows_whole(w, h)`: `long * 10 > short * 13` in `u64`; false when the short side is 0.
- `art_decode_size(w, h, pixels, whole)`, this body (the cap is the part the tests pin):

```rust
    let (long, short) = (w.max(h).max(1), w.min(h).max(1));
    let fill = if whole && shows_whole(w, h) { long } else { short };
    let k = (pixels as f32 / fill as f32).min(ART_DECODE_MAX as f32 / long as f32);
    let side = |n: u32| ((n as f32 * k).round() as u32).max(1);
    (side(w), side(h))
```

- `art_scaler(from, to)`: `None` when equal; `WICBitmapInterpolationModeFant` when `to` has fewer pixels (`to.0 as u64 * to.1 as u64` against `from`); else `WICBitmapInterpolationModeHighQualityCubic`. Doc line: D2D's linear stretch of a small thumbnail is what made the cover look soft.
- `drawn_whole(px, pixels)`: `px.0.min(px.1) < pixels`. Doc line: a Fit decode's short side fills the box unless it chose the whole picture.
- `whole_rect(area, w, h)`: scale `k = min(area.w / w, area.h / h)` (w and h floored at 1.0), centred in `area`.
- `cover_transform(area, w, h)`: `k = max(area.w / w, area.h / h)` (w and h floored at 1.0), `M11 = M22 = k`, `M31 = area.x + (area.w - w * k) / 2`, `M32 = area.y + (area.h - h * k) / 2`, zero shear. It is the maths `paint_art` has inline today (lines 5593-5602).
- `blurred_copy(bgra, w, h)`: `glass::box_blur3(bgra, w, h, BLUR_RADIUS)`, `glass::grade(bgra, 1.0, BLUR_DIM)`, then every alpha byte to 255 (the colour is premultiplied, so a transparent picture reads as over black).

- [ ] **Step 4: Run them and see them pass**

Run: `cargo test --locked ui::render::tests::art_`
Expected: PASS, the 8 new tests and `art_is_cached_per_drawn_size`.

- [ ] **Step 5: Change the cache test to three kinds**

Replace the body of `art_is_cached_per_drawn_size` (lines 7314-7333) with:

```rust
        let mut cache: Vec<CachedArt<u32>> = Vec::new();
        let track = art_key(&[1; 100]);
        assert_eq!(art_lookup(&mut cache, &track, 36, ArtKind::Crop), None);
        art_store(&mut cache, track.clone(), 36, ArtKind::Crop, Some(1));
        art_store(&mut cache, track.clone(), 128, ArtKind::Fit, Some(2));
        art_store(&mut cache, track.clone(), BLUR_SIDE, ArtKind::Blurred, Some(3));
        // The notch, the Music page picture and its blurred copy all stay decoded: no decode per frame.
        assert_eq!(art_lookup(&mut cache, &track, 36, ArtKind::Crop), Some(Some(1)));
        assert_eq!(art_lookup(&mut cache, &track, 128, ArtKind::Fit), Some(Some(2)));
        assert_eq!(art_lookup(&mut cache, &track, BLUR_SIDE, ArtKind::Blurred), Some(Some(3)));
        assert_eq!(art_lookup(&mut cache, &track, 128, ArtKind::Crop), None, "same size, other kind");
        assert_eq!(sizes(&cache), [(100, BLUR_SIDE), (100, 128), (100, 36)], "most recent first");
        // A fourth entry (a DPI change) evicts the least recently used one.
        art_store(&mut cache, track.clone(), 54, ArtKind::Crop, Some(4));
        assert_eq!(sizes(&cache), [(100, 54), (100, BLUR_SIDE), (100, 128)]);
        // A failed decode is remembered, so bad bytes are not retried.
        let bad = art_key(&[9; 10]);
        art_store(&mut cache, bad.clone(), 36, ArtKind::Crop, None);
        assert_eq!(art_lookup(&mut cache, &bad, 36, ArtKind::Crop), Some(None));
        // A new track drops the old one's art.
        assert_eq!(sizes(&cache), [(10, 36)]);
```

- [ ] **Step 6: Run it and see it fail**

Run: `cargo test --locked ui::render::tests::art_is_cached`
Expected: FAIL to compile, `art_lookup` / `art_store` take fewer arguments.

- [ ] **Step 7: Give the cache a kind**

`CachedArt` gets a `kind: ArtKind` field. `art_lookup(cache, key, pixels, kind)` matches key, pixels and kind. `art_store(cache, key, pixels, kind, bitmap)` keeps the entries of the same key whose `(pixels, kind)` differs, truncates to `ART_SLOTS - 1`, inserts in front. `ART_SLOTS` becomes 3; its doc line: one per kind and size drawn (the notch's crop, the Music page picture and its blurred copy). Until Step 10, `art_bitmap` passes `ArtKind::Crop` so the crate compiles.

Run: `cargo test --locked ui::render::tests::art_`
Expected: PASS (9 tests).

- [ ] **Step 8: Write the failing paint tests**

Add at the end of `mod tests`:

```rust
    /// A `w` x `h` PNG: green columns left of x 30, blue from `w - 30`, red between.
    fn banded_png(w: u32, h: u32) -> Vec<u8> {
        let mut bgra: Vec<u8> = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..h {
            for x in 0..w {
                bgra.extend_from_slice(match x {
                    x if x < 30 => &[0, 255, 0, 255],
                    x if x >= w - 30 => &[255, 0, 0, 255],
                    _ => &[0, 0, 255, 255],
                });
            }
        }
        crate::screenshot::win::encode_png(w, h, &bgra).expect("a PNG in memory")
    }

    #[test]
    fn art_paint_whole_shows_the_left_edge_over_a_dark_band() {
        let mut r = renderer();
        let png = banded_png(160, 90);
        let area = Rect { x: 0.0, y: 0.0, w: 196.0, h: 196.0 };
        let px = painted(&mut r, (196.0, 196.0), |r| {
            r.paint_art(area, radius::COVER, Some(&png), true).unwrap()
        });
        // The whole frame: the green left band at the cover's left edge, the blue one at the right.
        let left = rgb_at(&px, 1.0, 4.0, 98.0);
        assert!(near_rgb(left, 0x00FF00, 24), "{left:06X}");
        assert!(near_rgb(rgb_at(&px, 1.0, 192.0, 98.0), 0x0000FF, 24));
        // Above the frame: the blurred copy of the red middle at half brightness, opaque.
        let band = rgb_at(&px, 1.0, 98.0, 20.0);
        assert!(near_rgb(band, 0x800000, 16), "{band:06X}");
        assert_eq!(px.alpha(98, 20), 255.0);
    }

    #[test]
    fn art_paint_crop_still_crops_a_wide_picture() {
        let mut r = renderer();
        let png = banded_png(160, 90);
        let area = Rect { x: 0.0, y: 0.0, w: 44.0, h: 44.0 };
        let px = painted(&mut r, (44.0, 44.0), |r| {
            r.paint_art(area, radius::ART, Some(&png), false).unwrap()
        });
        // The middle fills the square: red at the left edge and at the top, full brightness.
        assert!(near_rgb(rgb_at(&px, 1.0, 2.0, 22.0), 0xFF0000, 24));
        assert!(near_rgb(rgb_at(&px, 1.0, 22.0, 3.0), 0xFF0000, 24));
    }

    #[test]
    fn art_paint_whole_lets_a_square_cover_fill_the_square() {
        let mut r = renderer();
        let png = banded_png(96, 96);
        let area = Rect { x: 0.0, y: 0.0, w: 196.0, h: 196.0 };
        let px = painted(&mut r, (196.0, 196.0), |r| {
            r.paint_art(area, radius::COVER, Some(&png), true).unwrap()
        });
        // No band: the picture itself reaches the top and the left edge.
        assert!(near_rgb(rgb_at(&px, 1.0, 98.0, 4.0), 0xFF0000, 24));
        assert!(near_rgb(rgb_at(&px, 1.0, 4.0, 98.0), 0x00FF00, 24));
    }

    #[test]
    fn art_paint_whole_holds_at_150_percent_in_a_smaller_box() {
        let mut r = renderer();
        r.scale = 1.5;
        let png = banded_png(160, 90);
        let area = Rect { x: 0.0, y: 0.0, w: 150.0, h: 150.0 };
        let px = painted(&mut r, (150.0, 150.0), |r| {
            r.paint_art(area, radius::COVER, Some(&png), true).unwrap()
        });
        assert!(near_rgb(rgb_at(&px, 1.5, 3.0, 75.0), 0x00FF00, 24), "whole: the left band at the left edge");
        assert!(near_rgb(rgb_at(&px, 1.5, 75.0, 12.0), 0x800000, 16), "the dimmed copy above it");
    }
```

- [ ] **Step 9: Run them and see them fail**

Run: `cargo test --locked ui::render::tests::art_paint`
Expected: FAIL to compile, `paint_art` takes 3 arguments but 4 were supplied.

- [ ] **Step 10: Decode per kind and paint the whole picture**

`art_bitmap(&mut self, bytes, pixels, kind)` now takes the box in device px and a kind: cache lookup with `(key, pixels, kind)`, else `self.decode_art(bytes, pixels, kind).ok()`, then store.

`decode_art(&self, bytes, pixels, kind)`: after `frame.GetSize`, the target size is `art_decode_size(w, h, pixels, kind == ArtKind::Fit)`; `art_scaler((w, h), (tw, th))` picks the scaler (`None`: the frame as is); the PBGRA converter stays as it is. For `ArtKind::Blurred`: `converter.CopyPixels(std::ptr::null(), tw * 4, &mut px)` into a `vec![0u8; (tw * th * 4) as usize]`, `blurred_copy(&mut px, tw, th)`, then `self.bgra_bitmap(tw, th, &px)?`, a `None` there becoming `Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))` (the way render.rs:6857 makes one). The other kinds keep `CreateBitmapFromWicBitmap(&converter, None)`.

`art_brush(&self, bitmap, transform)`: `CreateBitmapBrush(bitmap, None, None)`, `SetTransform(transform)`, `cast()` to `ID2D1Brush`.

`paint_art(&mut self, area, radius, bytes, whole)`, this shape (the placeholder branch is today's, unchanged):

```rust
    /// Album art in a rounded square; a music-note tile when absent or undecodable.
    /// `whole` (the Music page): a wide or tall picture shows whole over a blurred
    /// copy of itself; otherwise the art is cropped to fill the square.
    fn paint_art(&mut self, area: Rect, radius: f32, bytes: Option<&[u8]>, whole: bool) -> Result<()> {
        let pixels = (area.w.min(area.h) * self.scale).ceil().max(1.0) as u32;
        let kind = if whole { ArtKind::Fit } else { ArtKind::Crop };
        let bitmap = match bytes {
            Some(bytes) => self.art_bitmap(bytes, pixels, kind)?,
            None => None,
        };
        let (Some(bytes), Some(bitmap)) = (bytes, bitmap) else {
            // today's placeholder: placeholder colour, fill_round, the Music icon
            return Ok(());
        };
        let D2D_SIZE_F { width, height } = unsafe { bitmap.GetSize() };
        let px = unsafe { bitmap.GetPixelSize() };
        let rounded = D2D1_ROUNDED_RECT { rect: d2d_rect(area), radiusX: radius, radiusY: radius };
        if !(whole && drawn_whole((px.width, px.height), pixels)) {
            let brush = self.art_brush(&bitmap, &cover_transform(area, width, height))?;
            let target = self.target.as_ref().expect("target ensured by paint");
            unsafe { target.rt.FillRoundedRectangle(&rounded, &brush) };
            return Ok(());
        }
        match self.art_bitmap(bytes, BLUR_SIDE, ArtKind::Blurred)? {
            Some(copy) => {
                let D2D_SIZE_F { width: cw, height: ch } = unsafe { copy.GetSize() };
                let brush = self.art_brush(&copy, &cover_transform(area, cw, ch))?;
                let target = self.target.as_ref().expect("target ensured by paint");
                unsafe { target.rt.FillRoundedRectangle(&rounded, &brush) };
            }
            None => {
                self.set_color(self.palette.placeholder, 1.0);
                self.fill_round(area, radius);
            }
        }
        let at = whole_rect(area, width, height);
        // Made before the clip goes on, so no `?` can return with the clip still pushed.
        let brush = self.art_brush(&bitmap, &cover_transform(at, width, height))?;
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            // The rounded fill clipped to the picture: inside the corners, never smeared past its edges.
            target.rt.PushAxisAlignedClip(&d2d_rect(at), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            target.rt.FillRoundedRectangle(&rounded, &brush);
            target.rt.PopAxisAlignedClip();
        }
        Ok(())
    }
```

Callers: `src/ui/render.rs:4856` becomes `None => self.paint_art(layout.art, radius::ART, media.art.as_deref(), false)?,` and `src/ui/render_panel.rs:5494` becomes `self.paint_art(l.art, radius::COVER, media.and_then(|m| m.art.as_deref()), true)?;`. Remove the inline transform maths the old `paint_art` had (it is `cover_transform` now).

- [ ] **Step 11: Run the art tests and see them pass**

Run: `cargo test --locked ui::render::tests::art_`
Expected: PASS, 13 tests (8 helpers, the cache, 4 paint).

- [ ] **Step 12: Run the renderer's own tests**

They paint the compact view and the panel pages, which call `paint_art`.
Run: `cargo test --locked ui::render::`
Expected: PASS, no failures.

- [ ] **Step 13: Commit**

```bash
git add src/ui/render.rs src/ui/render_panel.rs
git commit -m "fix(music): show a wide cover whole over a blurred copy"
```

---

### Task 2: Lyrics card thumbnail cropped, not stretched (`src/lyrics_card/window.rs`)

**Files:**
- Modify: `src/lyrics_card/window.rs`
  - WIC imports, lines 30-34: add `WICRect`.
  - `decode_pixels`, lines 92-125, and `decode_art`, lines 128-137.
  - Tests: at the end of `mod tests` (starts at line 1616).

**Interfaces:**
- Consumes: `crate::screenshot::win::encode_png(w: u32, h: u32, bgra: &[u8]) -> Option<Vec<u8>>` (tests only; needs COM on the thread).
- Produces (private; nothing outside this task uses them): `fn centre_square(w: u32, h: u32) -> (u32, u32, u32)` returning `(x, y, side)`; `decode_pixels(wic: &IWICImagingFactory, bytes: &[u8], side: u32, premultiplied: bool, crop: bool) -> Option<Vec<u8>>`.

- [ ] **Step 1: Write the failing tests**

Add at the end of `mod tests` in `src/lyrics_card/window.rs`:

```rust
    /// A `w` x `h` PNG: green columns left of x 30, red from there on.
    fn green_left_png(w: u32, h: u32) -> Vec<u8> {
        let mut bgra: Vec<u8> = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..h {
            for x in 0..w {
                bgra.extend_from_slice(if x < 30 { &[0, 255, 0, 255] } else { &[0, 0, 255, 255] });
            }
        }
        crate::screenshot::win::encode_png(w, h, &bgra).expect("a PNG in memory")
    }

    #[test]
    fn thumb_centre_square_of_wide_tall_and_square() {
        assert_eq!(centre_square(150, 84), (33, 0, 84));
        assert_eq!(centre_square(84, 150), (0, 33, 84));
        assert_eq!(centre_square(128, 128), (0, 0, 128));
        assert_eq!(centre_square(3, 2), (0, 0, 2));
    }

    #[test]
    fn thumb_of_a_wide_cover_is_cropped_not_stretched() {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // Chrome's 150 x 84 video frame: its middle square starts at x 33, right of the green band.
        let art = decode_art(&green_left_png(150, 84)).expect("decodes");
        let thumb_left = &art.thumb[(64 * THUMB_SIDE * 4) as usize..][..4];
        assert!(thumb_left[2] > 200 && thumb_left[1] < 40, "the left edge is red: {thumb_left:?}");
        // The colour sample still reads the whole picture, green band included.
        let small_left = &art.small[(8 * SMALL_SIDE * 4) as usize..][..4];
        assert!(small_left[1] > 200 && small_left[2] < 40, "{small_left:?}");
    }
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --locked lyrics_card::window::tests::thumb_`
Expected: FAIL to compile, `cannot find function centre_square`.

- [ ] **Step 3: Crop the thumbnail to its centre square**

- `centre_square(w, h)`: `side = w.min(h)`, `x = (w - side) / 2`, `y = (h - side) / 2`.
- `decode_pixels` gains `crop: bool`. With `crop`: read the frame's size, take `centre_square`, make a clipper (`wic.CreateBitmapClipper()`, `clipper.Initialize(&frame, &WICRect { X: x as i32, Y: y as i32, Width: side as i32, Height: side as i32 })`) and scale the clipper instead of the frame; without it, scale the frame as today. Scaler (Fant), converter and `CopyPixels` stay as they are: the thumbnail is drawn at 30 dip, far below its 128 px, so the spec's cubic enlarging (render.rs) is not needed here. Doc line: with `crop`, the centre square is taken first, so a wide picture is not stretched.
- `decode_art`: `small: decode_pixels(&wic, bytes, SMALL_SIDE, false, false)?` and `thumb: decode_pixels(&wic, bytes, THUMB_SIDE, true, true)?`.

- [ ] **Step 4: Run them and see them pass**

Run: `cargo test --locked lyrics_card::window::tests::thumb_`
Expected: PASS, 2 tests.

Then the lyrics card's own tests:
Run: `cargo test --locked lyrics_card::`
Expected: PASS, no failures.

- [ ] **Step 5: Commit**

```bash
git add src/lyrics_card/window.rs
git commit -m "fix(lyrics-card): crop the cover thumbnail instead of stretching it"
```

---

## After both tasks (the finisher)

- On the branch with both tasks merged: `cargo test --locked -- ui::render:: lyrics_card::`, expected PASS.
- Owner hand check: a YouTube video playing in Chrome, open the Music page: the whole frame shows over its blurred copy and looks less blurry than before; a Spotify or YouTube Music song cover still fills the square; the notch art and the lyrics card thumbnail look right.
- Memory (AGENTS.md step 5): one note, `docs/memory/music-cover-whole.md` (`tags: [decision, media]`, `date: 2026-12-18`): Chrome's 150 px artwork cap and the measured 150 x 84 PNG video frame, the 1.3 rule, the blurred copy (48 px, radius 3, half brightness), cubic enlarging and the 1024 px cap, the lyrics card crop, and how the thumbnail was measured (a read-only GSMTC PowerShell probe; PowerShell cannot cast the thumbnail stream, so it calls `AsStreamForRead` through reflection). Link it from the index under Decisions, with `[[media-session-priority]]`, `[[lyrics-card]]` and `[[d2d-bitmaps-vs-pixels]]`; add the change's measured exe size to `[[exe-size]]`.
