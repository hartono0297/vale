# Notch Kaca (light glass) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a third "Isi notch" value, Kaca. It draws the panel, the notices and
(optionally) the closed island as light glass: a blurred snapshot of the screen
behind it, a cream tint, a white rim, and dark ink on frosted plates.

**Architecture:**

- **Capture.** On real changes only, the island hides itself from capture, BitBlts
  the area behind its target shape, downscales 4×, box-blurs and grades it on the
  CPU, and keeps a small `Backdrop`.
- **Paint.** The renderer fills the island's own (shoulder-less) geometry with a
  bitmap brush of that backdrop, then the tint and the rim. The panel's content
  uses a light palette on plates.
- **Rules.** Everything decidable (blur, tint, palettes, when to capture, when to
  fall back) is a pure function with unit tests.

**Tech Stack:** Rust 2024, `windows` 0.62 (GDI BitBlt, DWM, Direct2D on a WIC
software target, `UpdateLayeredWindow`). No new crates and no new `windows`
features.

**Spec:** `docs/superpowers/specs/2026-12-02-notch-kaca-design.md` (read it
first; this plan argues from it). Approved mockup: `docs/design/notch-kaca.html`,
section C.

## Global Constraints

- **Commands.** `cargo test --locked` must stay green. Never run `cargo fmt`.
  Windows 11 x64 only.
- **No new timers or threads.** A capture runs only on the triggers in Task 4, and
  never from a blink, paw, EQ or clock redraw.
- **Corners.** Every glass layer (backdrop, tint, rim) is clipped by the same
  anti-aliased island geometry. Nothing is drawn as a rectangle and then masked.
  Glass shapes have no concave shoulders.
- **No drop shadow** outside the shape.
- **Contrast.** Text 4.5:1 and marks 3:1, computed in the worst case (pure black
  behind).
  - Panel plate: #FFFBF5 at 0.72 over the panel tint.
  - Small glass states (closed views, lyric, notices): tint
    `max(glass_tint/100, adaptive)`. "Adaptive" is the smallest of 0.25, 0.30 … 0.55
    for which INK #17120F reaches 4.8:1 over `mix(darkest, CREAM, a)`.
- **Small-state palette (plan-level rule, from the computation below).** In the
  worst case only INK passes on small glass: caption 2.7:1, accent 2.4:1, status
  colours about 1.2:1. So the small-state palette keeps a colour only if it passes
  against the actual tint-over-darkest colour, and otherwise uses INK. On light
  and colourful backdrops the colours survive.
- **Jadi muka** (effective style Face): Kaca behaves exactly like Solid everywhere,
  with no captures. The eyes pill is always solid.
- **Fallback.** Kaca draws as Solid while any of these holds: transparency effects
  off, high contrast on, battery saver on, or the last capture failed.
- **User strings** in Indonesian and English via `src/i18n.rs` `keys!`. No em
  dashes in copy.
- **Config values:**
  - `glass_part`: `All` (default) or `PanelNotices`;
  - `glass_tint`: 15..=80, default 20;
  - `glass_blur`: 8..=48, default 36.

  Out-of-range numbers clamp. A non-number reads as the default.
- **Ownership.** The new fields are island-owned and go through `merge_owned`
  like `notch_opacity`.
- **Files to leave alone.** Do not commit `AGENTS.md`. Leave the untracked
  `docs/design/rak-hp.html` and `docs/design/screens/` alone.

## Review Focus

1. **Multi-monitor and DPI.** On a second monitor, or at 125 %/150 %, the backdrop
   lines up exactly with what is behind the island, with no offset or scale
   drift. Task 6 pins this with `backdrop_brush_transform` tests at scale 1.25 and
   with a negative screen origin.
2. **Screen recording.** While Vale records the screen, the island is already
   excluded. A glass capture must restore the affinity it found, not `WDA_NONE`.
   Task 5 test `restores_the_affinity_it_found`.
3. **Fallback flip mid-panel.** Battery saver turning on while the glass panel is
   open draws Solid on the next frame, with no capture and no stale bitmap.
   Task 4 test `fallback_wins_over_part`, and the Task 9 live check.
4. **Shoulder-less hit area.** With glass the visible shape has no shoulders, so
   hover and click near the top corners follow the drawn shape. Task 6 test
   `glass_hit_follows_shoulderless_shape`.
5. **Kaca saved with Jadi muka.** It loads as Solid behaviour (no capture, solid
   panel). Task 4 test `face_style_is_never_glass`.

---

## Task order and parallel batches

| Batch | Tasks (parallel inside a batch, each in its own worktree) | Model |
|---|---|---|
| 1 | Task 1 (config) | haiku |
| 2 | Task 2 (glass maths), Task 3 (glass palettes), Task 4 (glass policy) | sonnet, sonnet, haiku |
| 3 | Task 5 (capture + system reads), Task 6 (renderer glass body), Task 10 (Settings) | sonnet, opus, sonnet |
| 4 | Task 7 (panel plates), Task 8 (pale mascot edge) | sonnet, sonnet |
| 5 | Task 9 (App wiring) | opus |
| 6 | Task 11 (demo) | haiku |
| 7 | Live verification (controller) | n/a |

Batch 3 tasks touch disjoint files except two shared spots:

- Task 6 adds `Frame` fields; Task 10 adds `Action` arms in `app.rs`.
- Merge Task 6 first, then Task 10, and resolve any `app.rs` conflict by hand.

---

### Task 1: Config values for Kaca

**Files:**
- Modify: `src/config.rs`:
  - the `NotchFill` enum, ~581;
  - the struct fields, ~58-66, with the doc "The open panel is always solid";
  - the lenient deserializers next to `notch_opacity`, ~782;
  - `Default`, ~842;
  - `merge_owned`, ~1006;
  - the fixtures, ~1419 and ~3265;
  - the tests, ~3100-3152.
- Create: `src/ui/glass.rs`, holding only the constants below for now. Add
  `pub mod glass;` in `src/ui/mod.rs`.

**Interfaces:**
- Produces:
  - `NotchFill { Solid, Transparent, Glass }`. Serialized name `"Glass"`.
  - `named_enum! GlassPart { All, PanelNotices }`, defined in `config.rs` next to
    `NotchFill`, default `All`.
  - `Config.glass_part: GlassPart`, `Config.glass_tint: u8`, `Config.glass_blur: u8`.
  - In `src/ui/glass.rs`:
    - `pub const GLASS_TINT_MIN: u8 = 15; GLASS_TINT_MAX: u8 = 80; GLASS_TINT_DEFAULT: u8 = 20;`
    - `pub const GLASS_BLUR_MIN: u8 = 8; GLASS_BLUR_MAX: u8 = 48; GLASS_BLUR_DEFAULT: u8 = 36;`

- [ ] **Step 1: Write the failing tests** (in config.rs's test module).

```rust
#[test]
fn glass_reads_and_round_trips() {
    assert_eq!(parse(r#"{"notch_fill":"Glass"}"#).notch_fill, NotchFill::Glass);
    assert_eq!(parse(r#"{"notch_fill":"Kabut"}"#).notch_fill, NotchFill::Solid);
    let c = parse(r#"{"notch_fill":"Glass","glass_part":"PanelNotices","glass_tint":35,"glass_blur":20}"#);
    assert_eq!((c.glass_part, c.glass_tint, c.glass_blur), (GlassPart::PanelNotices, 35, 20));
    let back = parse(&serde_json::to_string(&c).unwrap());
    assert_eq!((back.notch_fill, back.glass_part, back.glass_tint, back.glass_blur), (NotchFill::Glass, GlassPart::PanelNotices, 35, 20));
}

#[test]
fn glass_values_default_clamp_and_tolerate_junk() {
    let old = parse("{}");
    assert_eq!((old.glass_part, old.glass_tint, old.glass_blur), (GlassPart::All, 20, 36));
    let c = parse(r#"{"glass_tint":3,"glass_blur":99}"#);
    assert_eq!((c.glass_tint, c.glass_blur), (15, 48));
    let c = parse(r#"{"glass_tint":"x","glass_blur":null,"glass_part":"Nope"}"#);
    assert_eq!((c.glass_tint, c.glass_blur, c.glass_part), (20, 36, GlassPart::All));
    assert_eq!(parse(r#"{"glass_tint":22.6}"#).glass_tint, 23);
}
```

Also replace the old assertion `parse(r#"{"notch_fill":"Glass"}"#).notch_fill == NotchFill::Solid`
(~3150) with the first line above. Then add the new fields to the full fixture
(~1419: `glass_part: GlassPart::PanelNotices, glass_tint: 40, glass_blur: 12`) and
assert in the merge test (~3265) that they come from `mem`, as `notch_opacity` does.

- [ ] **Step 2: Run `cargo test --locked glass_`.** Expected: compile errors or FAIL.
- [ ] **Step 3: Implement.**
  - Add the variant, the enum, the fields, and `fn glass_tint` / `fn glass_blur`
    deserializers that copy the `notch_opacity` pattern with their own range and
    default.
  - Update `Default` and `merge_owned`.
  - Rewrite the doc on `notch_fill`: "Kaca: the panel is glass too; Solid and
    Tembus: the open panel is always solid."
  - Then fix every exhaustive `match` on `NotchFill` the compiler reports, with the
    smallest correct arm:
    - `notch_fill::fill_alpha`: `Glass => 1.0`. Glass is painted as its own layer
      over a solid fill (Task 6).
    - `settings.rs` ~2105: becomes `index_of`-style over `NotchFill::ALL`.
- [ ] **Step 4: Run `cargo test --locked`.** Expected: all PASS.
- [ ] **Step 5: Commit** `feat(config): Kaca notch fill, glass part, tint and blur`.

---

### Task 2: Glass maths (blur pipeline and small-state tint)

**Files:** Modify `src/ui/glass.rs`, with tests in a `#[cfg(test)] mod tests` in the
same file.

**Interfaces:**
- Consumes:
  - `notch_colour::{contrast, CREAM, INK}`;
  - `mascot::mix(a: u32, b: u32, t: f32) -> u32` (the same `mix` `notch_colour`
    imports).
- Produces (all `pub`, in `ui::glass`):
  - Constants:
    - `DOWNSCALE: u32 = 4`
    - `SATURATE: f32 = 2.0`, `BRIGHTEN: f32 = 1.12`
    - `SMALL_FLOOR: f32 = 0.25`, `SMALL_CAP: f32 = 0.55`, `SMALL_STEP: f32 = 0.05`, `SMALL_TARGET: f32 = 4.8`
    - `PLATE_RGB: u32 = 0xFFFBF5`, `PLATE_ALPHA: f32 = 0.72`
  - `fn blur_radius(glass_blur: u8) -> u32`: `max(1, round(glass_blur / 4))`
    (36 → 9, 8 → 2, 48 → 12). The value is per pass, in downscaled pixels.
  - `fn downscale(bgra: &[u8], w: u32, h: u32, f: u32) -> (u32, u32, Vec<u8>)`. A box
    average; the output is `w/f × h/f`, alpha 255.
  - `fn box_blur3(bgra: &mut [u8], w: u32, h: u32, r: u32)`. Three passes of a
    horizontal plus vertical running-sum box with radius `r`, edges clamped; alpha
    untouched.
  - `fn grade(bgra: &mut [u8], saturate: f32, brighten: f32)`. Per pixel: luma
    `Y = 0.2126R + 0.7152G + 0.0722B`, then `c' = Y + (c - Y) * saturate`, then
    `c'' = c' * brighten`, clamped to 0..=255.
  - `fn darkest(bgra: &[u8]) -> u32`. The `0xRRGGBB` of the pixel with the lowest
    relative luminance.
  - `fn small_tint(darkest: u32, glass_tint: u8) -> f32`. The result is
    `max(glass_tint / 100, a)`. Here `a` is the first value in 0.25, 0.30, …, 0.55
    for which `contrast(INK, mix(darkest, CREAM, a)) >= 4.8`, or 0.55 if none.
  - `pub struct Backdrop { pub w: u32, pub h: u32, pub bgra: Vec<u8>, pub origin: (i32, i32), pub step: f32, pub darkest: u32, pub generation: u64 }`.
    - `origin` is the physical screen pixel of the capture's top-left.
    - `step` is physical pixels per backdrop pixel, equal to `DOWNSCALE as f32`.
  - `fn build_backdrop(shot: &[u8], w: u32, h: u32, origin: (i32, i32), glass_blur: u8, generation: u64) -> Backdrop`.
    It runs downscale(4), then `box_blur3(blur_radius(glass_blur))`, then
    `grade(SATURATE, BRIGHTEN)`, then `darkest`.

- [ ] **Step 1: Write the failing tests.**

```rust
#[test] fn blur_radius_maps_the_slider() {
    assert_eq!((blur_radius(8), blur_radius(36), blur_radius(48)), (2, 9, 12));
}
#[test] fn downscale_averages_blocks() {
    // 8x4 image: left 4x4 black, right 4x4 white, factor 4 -> 2x1: black, white.
    let mut px = vec![0u8; 8 * 4 * 4];
    for y in 0..4 { for x in 4..8 { let o = (y * 8 + x) * 4; px[o..o + 3].copy_from_slice(&[255, 255, 255]); } }
    let (w, h, out) = downscale(&px, 8, 4, 4);
    assert_eq!((w, h), (2, 1));
    assert_eq!(&out[0..4], &[0, 0, 0, 255]);
    assert_eq!(&out[4..8], &[255, 255, 255, 255]);
}
#[test] fn blur_keeps_a_flat_image_flat_and_spreads_an_edge() {
    let mut flat = [90u8, 120, 200, 255].repeat(20 * 10);
    box_blur3(&mut flat, 20, 10, 3);
    assert!(flat.chunks(4).all(|p| p == [90, 120, 200, 255]));
    let mut edge = vec![0u8; 20 * 1 * 4];
    for x in 10..20 { edge[x * 4..x * 4 + 4].copy_from_slice(&[255, 255, 255, 255]); }
    box_blur3(&mut edge, 20, 1, 3);
    assert!(edge[9 * 4] > 0 && edge[9 * 4] < 255, "edge got soft");
    assert_eq!(edge[0], 0); assert_eq!(edge[19 * 4], 255);
}
#[test] fn grade_saturates_and_brightens_but_keeps_grey_grey() {
    let mut grey = vec![100u8, 100, 100, 255];
    grade(&mut grey, 2.0, 1.12);
    assert_eq!(&grey[..3], &[112, 112, 112]);
    let mut red = vec![40u8, 40, 200, 255]; // BGRA: a reddish pixel
    grade(&mut red, 2.0, 1.0);
    assert!(red[2] > 200 && red[0] < 40);
}
#[test] fn small_tint_follows_the_backdrop() {
    assert!((small_tint(0x000000, 15) - 0.55).abs() < 1e-6, "black needs the cap");
    assert!((small_tint(0xFFFFFF, 15) - 0.25).abs() < 1e-6, "white needs only the floor");
    assert!((small_tint(0xFFFFFF, 60) - 0.60).abs() < 1e-6, "the slider wins when higher");
    let a = small_tint(0x163848, 20);
    assert!(contrast(INK, mix(0x163848, CREAM, a)) >= 4.8 || (a - 0.55).abs() < 1e-6);
}
#[test] fn backdrop_records_its_darkest_pixel() {
    let mut px = [200u8, 200, 200, 255].repeat(16 * 16);
    for y in 0..8 { for x in 0..8 { let o = (y * 16 + x) * 4; px[o..o + 3].copy_from_slice(&[0, 0, 0]); } }
    let b = build_backdrop(&px, 16, 16, (100, 0), 8, 7);
    assert_eq!((b.w, b.h, b.origin, b.generation), (4, 4, (100, 0), 7));
    assert!(notch_colour_luma(b.darkest) < notch_colour_luma(0xC8C8C8));
}
```

`notch_colour_luma` above means: compare with `contrast(b.darkest, 0x000000)` against
`contrast(0xC8C8C8, 0x000000)`. Write it that way.

- [ ] **Step 2: Run `cargo test --locked glass::`.** Expected: FAIL.
- [ ] **Step 3: Implement** the functions above. Note the BGRA byte order in every
  function.
- [ ] **Step 4: Run `cargo test --locked glass::`.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(glass): backdrop blur pipeline and small-state tint`.

---

### Task 3: Glass palettes

**Files:** Modify `src/theme.rs` (next to `island`, ~423) and `src/ui/glass.rs` (the
small palette). The tests live in each file.

**Interfaces:**
- Consumes:
  - from Task 2: `glass::{PLATE_RGB, PLATE_ALPHA, GLASS_TINT_MIN}`;
  - `notch_colour::{contrast, CREAM, INK}`, `mix`.
- Produces:
  - **`impl Accent { pub fn glass_rgb(self) -> u32 }`.** Terracotta → `0x80301A`. Each
    other accent gets a dark shade of its hue that holds 4.5:1 on the worst plate.
    Pick the values so the test passes.
  - **`pub fn glass_palette(accent: Accent) -> Palette`**, the panel palette:
    - `surface: 0xF4EDE4`
    - `raised: 0xFFFBF5`, `raised_hi: 0xFFFFFF`
    - `track`, `column`, `placeholder`, `dot_off`: cream-family steps of your
      choice; `dot_off` holds 3:1 on the plate
    - `text: 0x17120F`, `secondary: 0x4A4038`
    - `accent: accent.glass_rgb()`, `on_accent: 0xFFFBF5`
    - `sage`, `ochre`, `plum`: dark shades holding 3:1 on the worst plate
  - **`pub fn worst_plate() -> u32`** in `ui::glass`:
    `mix(mix(0x000000, CREAM, GLASS_TINT_MIN as f32 / 100.0), PLATE_RGB, PLATE_ALPHA)`.
  - **`pub fn small_palette(panel: Palette, behind: u32) -> Palette`** in `ui::glass`:
    - `text` and `secondary` are kept if their contrast against `behind` is at
      least 4.5, else INK.
    - `accent`, `sage`, `ochre`, `plum` and `dot_off` are kept if at least 3.0,
      else INK.
    - `on_accent` stays.
    - The surface fields become `behind`.

- [ ] **Step 1: Write the failing tests.**

```rust
// theme.rs
#[test]
fn glass_palette_reads_on_the_worst_plate() {
    let plate = crate::ui::glass::worst_plate();
    for accent in Accent::ALL {
        let p = glass_palette(*accent);
        assert!(contrast(p.text, plate) >= 4.5);
        assert!(contrast(p.secondary, plate) >= 4.5, "{accent:?} caption");
        assert!(contrast(p.accent, plate) >= 4.5, "{accent:?} accent as text");
        assert!(contrast(p.on_accent, p.accent) >= 4.5, "{accent:?} text on accent fill");
        for (name, mark) in [("sage", p.sage), ("ochre", p.ochre), ("plum", p.plum), ("dot_off", p.dot_off)] {
            assert!(contrast(mark, plate) >= 3.0, "{accent:?} {name}");
        }
    }
    assert_eq!(Accent::Terracotta.glass_rgb(), 0x80301A);
}
// glass.rs
#[test]
fn small_palette_falls_back_to_ink_over_black_and_keeps_colour_over_light() {
    let panel = crate::theme::glass_palette(crate::theme::Accent::Terracotta);
    let dark = mix(0x000000, CREAM, 0.55);
    let p = small_palette(panel, dark);
    assert_eq!((p.text, p.secondary, p.accent), (INK, INK, INK));
    let light = mix(0xFFFFFF, CREAM, 0.25);
    let p = small_palette(panel, light);
    assert_eq!((p.secondary, p.accent), (panel.secondary, panel.accent));
}
```

- [ ] **Step 2: Run `cargo test --locked glass_palette small_palette`.** Expected: FAIL.
- [ ] **Step 3: Implement**, choosing the per-accent and status shades so the test
  passes. Keep each hue recognizable.
- [ ] **Step 4: Run `cargo test --locked`.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(theme): light glass palettes`.

---

### Task 4: Glass policy (which views, when to capture, when to fall back)

**Files:** Create `src/ui/glass_policy.rs` with its tests, and add `pub mod glass_policy;`.
Pure code only.

**Interfaces:**
- Consumes: `config::{NotchFill, GlassPart}`.
- Produces:
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Slot { Panel, Notice, Closed, Eyes }`
    - `Closed` covers idle, the media compact, the lyric, the timer and the
      recording strips. `Notice` covers both notice kinds.
  - `pub fn is_glass(fill: NotchFill, part: GlassPart, face_style: bool, fallback: bool, slot: Slot) -> bool`
  - `#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub struct Env { pub transparency_off: bool, pub high_contrast: bool, pub saver: bool, pub capture_failed: bool }`
    with `pub fn fallback(self) -> bool`, true if any field is true.
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Trigger { Morph, Missing, Tick, Display, Raise }`
    - `Missing` means glass is showing and there is no backdrop.
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)] pub struct Under { pub foreground: isize, pub below: [(isize, (i32, i32, i32, i32)); 3] }`
    - `below` holds the first three visible, non-cloaked, non-Vale top-level
      windows under the island that intersect its rect, as (hwnd, rect). Unused
      slots are `(0, (0, 0, 0, 0))`.
  - `pub const MIN_GAP: std::time::Duration = std::time::Duration::from_secs(2);`
  - `pub fn should_capture(trigger: Trigger, last: Option<std::time::Instant>, now: std::time::Instant, under_changed: bool) -> bool`
    - `Morph`, `Missing`, `Display` and `Raise` return true.
    - `Tick` returns `under_changed && last.map_or(true, |t| now - t >= MIN_GAP)`.

- [ ] **Step 1: Write the failing tests.**

```rust
#[test] fn semua_makes_everything_glass_but_the_eyes() {
    for slot in [Slot::Panel, Slot::Notice, Slot::Closed] {
        assert!(is_glass(NotchFill::Glass, GlassPart::All, false, false, slot), "{slot:?}");
    }
    assert!(!is_glass(NotchFill::Glass, GlassPart::All, false, false, Slot::Eyes));
}
#[test] fn panel_and_notices_keeps_the_closed_notch_solid() {
    assert!(is_glass(NotchFill::Glass, GlassPart::PanelNotices, false, false, Slot::Panel));
    assert!(is_glass(NotchFill::Glass, GlassPart::PanelNotices, false, false, Slot::Notice));
    assert!(!is_glass(NotchFill::Glass, GlassPart::PanelNotices, false, false, Slot::Closed));
}
#[test] fn face_style_is_never_glass() {
    for slot in [Slot::Panel, Slot::Notice, Slot::Closed, Slot::Eyes] {
        assert!(!is_glass(NotchFill::Glass, GlassPart::All, true, false, slot));
    }
}
#[test] fn fallback_wins_over_part() {
    assert!(!is_glass(NotchFill::Glass, GlassPart::All, false, true, Slot::Panel));
    assert!(Env { saver: true, ..Env::default() }.fallback());
    assert!(!Env::default().fallback());
}
#[test] fn solid_and_tembus_are_never_glass() {
    for fill in [NotchFill::Solid, NotchFill::Transparent] {
        assert!(!is_glass(fill, GlassPart::All, false, false, Slot::Panel));
    }
}
#[test] fn ticks_capture_only_on_a_real_change_and_not_too_often() {
    let t0 = std::time::Instant::now();
    let soon = t0 + std::time::Duration::from_millis(500);
    let later = t0 + MIN_GAP;
    assert!(!should_capture(Trigger::Tick, Some(t0), later, false), "nothing changed");
    assert!(!should_capture(Trigger::Tick, Some(t0), soon, true), "too soon");
    assert!(should_capture(Trigger::Tick, Some(t0), later, true));
    assert!(should_capture(Trigger::Tick, None, soon, true));
    for t in [Trigger::Morph, Trigger::Missing, Trigger::Display, Trigger::Raise] {
        assert!(should_capture(t, Some(t0), soon, false), "{t:?}");
    }
}
```

- [ ] **Step 2: Run `cargo test --locked glass_policy`.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test --locked glass_policy`.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(glass): view, capture and fallback rules`.

---

### Task 5: Region capture and system reads

**Files:**
- Modify: `src/capture/win.rs`. Make the affinity guard reusable for one window,
  and add a region grab next to `grab_virtual_screen`, ~234.
- Create: `src/sources/glass_env.rs` (registered in `src/sources/mod.rs`).

**Interfaces:**
- Consumes: `capture::{Rect, Frozen}`, `glass_policy::Under`.
- Produces:
  - `pub fn grab_region(rect: Rect, hide: HWND) -> Option<Frozen>` in `capture::win`:
    1. Save `hide`'s affinity with `GetWindowDisplayAffinity`.
    2. Set `WDA_EXCLUDEFROMCAPTURE`, then `DwmFlush`.
    3. `BitBlt` `rect`, clipped to `virtual_screen()`, with `SRCCOPY | CAPTUREBLT`.
       Read it with `GetDIBits`, top-down, 32-bit, alpha forced to 255.
    4. Restore the saved affinity, even on error.
    5. If `SetWindowDisplayAffinity` fails, return `None`. Never fall back to
       `ShowWindow(SW_HIDE)` here: it would flash the island.
  - `fn affinity_after(before: u32) -> u32`: a pure helper returning the value to
    restore, which is `before`. It exists so the restore rule has a test.
  - In `sources::glass_env`:
    - `pub fn transparency_on() -> bool`: `RegGetValueW` like `theme::read_system_light`
      (theme.rs:673), value `EnableTransparency`; missing or error reads as true.
    - `pub fn high_contrast_on() -> bool`: `SystemParametersInfoW(SPI_GETHIGHCONTRAST)`
      with `HIGHCONTRASTW`, then `HCF_HIGHCONTRASTON`.
    - `pub fn under_island(island: HWND, rect: (i32, i32, i32, i32)) -> Under`:
      - `GetForegroundWindow`;
      - then walk `GetWindow(island, GW_HWNDNEXT)` down the z-order;
      - skip invisible windows, cloaked ones (`DWMWA_CLOAKED`) and windows of
        this process;
      - keep the first three whose `DWMWA_EXTENDED_FRAME_BOUNDS` intersects `rect`;
      - stop after 64 windows.

- [ ] **Step 1: Write the failing tests.**

```rust
// capture/win.rs
#[test] fn restores_the_affinity_it_found() {
    assert_eq!(affinity_after(WDA_EXCLUDEFROMCAPTURE.0), WDA_EXCLUDEFROMCAPTURE.0);
    assert_eq!(affinity_after(WDA_NONE.0), WDA_NONE.0);
}
#[test] #[ignore = "needs a desktop"] fn grabs_a_small_region_opaque() {
    let f = grab_region(Rect::new(0, 0, 64, 32), HWND::default()).expect("grab");
    assert_eq!((f.w(), f.h()), (64, 32));
    assert!(f.bgra().chunks(4).all(|p| p[3] == 255));
}
// sources/glass_env.rs
#[test] #[ignore = "reads the live system"] fn system_reads_do_not_panic() {
    let _ = (transparency_on(), high_contrast_on());
}
```

- [ ] **Step 2: Run `cargo test --locked restores_the_affinity`.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --locked`, then
  `cargo test --locked -- --ignored grabs_a_small_region system_reads`.
  Expected: PASS on this desktop.
- [ ] **Step 5: Commit** `feat(capture): region grab for the glass backdrop, system reads`.

---

### Task 6: Renderer glass body (backdrop, tint, rim, no shoulders)

**Files:**
- Modify `src/ui/render.rs`:
  - the `Frame` fields, ~168-342;
  - `IslandFill`, ~5687;
  - `island_fill_at`, ~2544;
  - `paint_island_inner`, ~2721-2811;
  - `notch_path`, ~4811;
  - `shape_geometry`, ~4846;
  - `signature`, ~1496;
  - the test Frame builders, ~6629 and ~6734.
- Modify `src/ui/dirty.rs` (`Drawn`, ~165, and the `same` list, ~217).
- Modify `src/ui/geometry.rs` (`shoulder_depth` users, `island_contains`, ~621).
- Modify `src/app.rs` and `src/ui/demo.rs` only to fill the new `Frame` fields
  with "no glass" (`glass: None`).

**Interfaces:**
- Consumes:
  - `glass::{Backdrop, PLATE_RGB, PLATE_ALPHA}`;
  - `glass::small_palette`, `theme::glass_palette`.
- Produces:
  - `pub struct GlassFrame { pub share: f32, pub tint: f32, pub panel: bool, pub pill: bool }`
    in `render.rs`.
    - `share` is how far the fill is glass, 0..=1, and morphs like the fill.
    - `tint` is the cream alpha.
    - `panel` selects plates and the panel palette.
  - `Frame.glass: Option<GlassFrame>`.
  - `Renderer::set_backdrop(&mut self, b: Option<std::sync::Arc<Backdrop>>)`.
    It stores the backdrop, drops the cached D2D bitmap and calls `invalidate()`.
    The D2D bitmap is created lazily per `Target`, like `thumb_bitmap`, and
    rebuilt after `drop_target`.
  - `pub fn backdrop_brush_transform(b: &Backdrop, win_origin: (i32, i32), scale: f32) -> (f32, f32, f32)`,
    returning `(k, dx, dy)`. It maps backdrop pixels to window DIPs:
    `x_dip = (b.origin.0 - win_origin.0) as f32 / scale + bx * b.step / scale`,
    and the same for y.
  - `geometry::glass_shoulder(s: ShapeRect, share: f32) -> f32 = shoulder_depth(s) * (1.0 - share)`.
    - `notch_path(s, r)` gains the shoulder as a parameter:
      `notch_path(s, r, shoulder: f32)`.
    - `island_contains` gains `share: f32`.
  - `Drawn` gains `glass_gen: u64` (the backdrop generation, 0 without glass) and
    `glass_share: f32`. Both go in the `same` list, so a new backdrop forces a Full
    redraw.
- **Paint order** inside the island geometry (shoulder from `glass_shoulder`). All of
  these are `FillGeometry` / `DrawGeometry` on the one geometry or an inset copy,
  never rectangles:
  1. The solid fill at `alpha * (1 - share)`.
  2. The backdrop bitmap brush at opacity `share`.
  3. CREAM at `tint * share`.
  4. The rim: a 1 DIP inner stroke, white at `0.7 * share`.
     - Notch style: a vertical linear gradient from transparent at the top 18 % to
       full by 45 %. Pill style: full all round.
  5. A bottom sheen: an inner 14 DIP band fading up from white at `0.7 * share`.
  6. Fringes: a 3 DIP inner band on the left in `#FF96BE` at `0.55 * share`, and on
     the right in `#6EC8FF` at `0.6 * share`.
- **Palette.**
  - When `share > 0.5`, `self.palette` becomes `glass_palette(accent)` for a panel.
    Otherwise it becomes `small_palette(glass_palette(accent), mix(backdrop.darkest, CREAM, tint))`.
  - No text shadow on glass: `legibility` is 0.

- [ ] **Step 1: Write the failing tests** (render.rs test module, using the existing
  pixel helpers `rgb_at` / `near_rgb`).

```rust
#[test] fn backdrop_brush_lines_up_with_the_screen() {
    let b = Backdrop { w: 10, h: 10, bgra: vec![0; 400], origin: (1000, 0), step: 4.0, darkest: 0, generation: 1 };
    assert_eq!(backdrop_brush_transform(&b, (1000, 0), 1.0), (4.0, 0.0, 0.0));
    assert_eq!(backdrop_brush_transform(&b, (900, 0), 1.25), (3.2, 80.0, 0.0));
    let b2 = Backdrop { origin: (-1920, 10), ..b };
    assert_eq!(backdrop_brush_transform(&b2, (-2000, 0), 1.0), (4.0, 80.0, 10.0));
}
#[test] fn glass_hit_follows_shoulderless_shape() {
    let s = shape_for(Style::Notch, ShapeKind::Panel);
    let shoulder_x = s.x - SHOULDER / 2.0;
    assert!(island_contains(Style::Notch, s, shoulder_x, 2.0, 0.0, 0.0));
    assert!(!island_contains(Style::Notch, s, shoulder_x, 2.0, 0.0, 1.0));
}
#[test] fn glass_corners_are_clean() {
    // Draw a glass Panel over a backdrop of pure red at share 1. Just outside the
    // rounded bottom-left corner (1 DIP diagonal past the arc) the pixel's alpha
    // is 0: no square of backdrop or tint.
}
#[test] fn glass_panel_shows_the_backdrop_through_the_tint() {
    // A red backdrop, tint 0.20, a panel at share 1: a pixel mid-panel, away from
    // content, is near mix(red-graded, CREAM, 0.20) within 12 per channel.
}
#[test] fn a_new_backdrop_forces_a_full_redraw() {
    // Two signatures that differ only in glass_gen give Plan::Full.
}
```

Write the bodies of the last three with the existing helpers that draw a `Frame`
to pixels (see the tests near render.rs:7386).

- [ ] **Step 2: Run `cargo test --locked glass`.** Expected: FAIL.
- [ ] **Step 3: Implement** per the interfaces and paint order above.
- [ ] **Step 4: Run `cargo test --locked`.** Expected: PASS, including the existing
  shoulder, dirty and fill tests, unchanged when `glass` is `None`.
- [ ] **Step 5: Commit** `feat(render): glass island body with backdrop, tint and rim`.

---

### Task 7: Panel plates (every glyph on a plate)

**Files:** Modify `src/ui/render.rs` (the text helpers, ~5085-5300) and
`src/ui/render_panel.rs` (every page's loose text). The tests go in `render.rs`.

**Interfaces:**
- Consumes: `GlassFrame.panel`, `glass::{PLATE_RGB, PLATE_ALPHA}`, `glass_palette`.
- Produces:
  - **Raised fills.** In a glass panel, every fill drawn with `palette.raised` or
    `raised_hi` (rows, cards, buttons, chips, song info) uses alpha `PLATE_ALPHA`,
    plus a 1 DIP top highlight of white at 0.8. The route is one helper,
    `fn raised_alpha(&self) -> f32`, which is 1.0 off glass. Use it wherever
    those colours are filled.
  - **Loose text.** `fn loose_plate(&self, ink: Rect)` fills a plate of
    `ink.inflate(6, 2)` with radius 6. Call it before every text draw whose area
    has no raised fill under it, page by page.
  - A test-only text log: under `#[cfg(test)]`, each text helper pushes
    `(ink_bounds: Rect, rgb: u32)`. Ink bounds come from the layout metrics.

- [ ] **Step 1: Write the failing test.**

```rust
#[test]
fn every_panel_text_sits_on_a_plate_over_black() {
    // For each panel page reachable in tests (the same list the existing panel
    // render tests use): draw with glass share 1, tint 0.15, an all-black backdrop.
    // For every logged (bounds, rgb): sample the pixel at
    // (bounds.x - 2, bounds.y + bounds.h / 2), which is inside the plate padding
    // and outside the glyphs, and assert contrast(rgb, sample) >= 4.5.
}
```

- [ ] **Step 2: Run `cargo test --locked every_panel_text`.** Expected: FAIL.
- [ ] **Step 3: Implement.** Go through `render_panel.rs` page by page until the
  test passes.
- [ ] **Step 4: Run `cargo test --locked`.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(render): frosted plates for text on the glass panel`.

---

### Task 8: Pale mascot edge on glass

**Files:** Modify `src/ui/notch_colour.rs` (~184) and the mascot draw call that uses
`needs_halo` (`src/ui/render.rs`, ~3915-3944).

**Interfaces:**
- Consumes: `GlassFrame`, the `Frame` that is now on glass.
- Produces: `pub fn needs_glass_edge(head: u32, behind: u32) -> bool`, which is
  `contrast(head, behind) < 3.0`. On glass, `behind` is
  `mix(backdrop.darkest, CREAM, tint)` for small states and `worst_plate()` on the
  panel. When true, the head outline gets a 1 DIP stroke in `INK` at 0.55 alpha
  instead of the dark-fill halo.

- [ ] **Step 1: Write the failing test.**

```rust
#[test] fn pale_heads_get_an_edge_on_light_glass_and_dark_ones_do_not() {
    let behind = mix(0xFFFFFF, CREAM, 0.25);
    assert!(needs_glass_edge(0xF2E6D8, behind)); // corgi Krem-like
    assert!(!needs_glass_edge(0x2B2522, behind)); // a black cat
}
```

Also add a render test: a corgi Krem notch on glass over white, where a pixel on
the head's outer edge is darker than the glass beside it.

- [ ] **Step 2: Run it.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test --locked`.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(mascot): thin edge for pale coats on glass`.

---

### Task 9: App wiring (glass share, captures, fallback signals)

**Files:** Modify `src/app.rs`:
- `view_fill` / `sync_fill` / `fill_at`, ~4870-4910;
- the `refresh` retarget, ~4534-4620;
- the `on_timer` `TIMER_SYSTEM` arm, ~6075;
- `reposition`, ~10326;
- `WM_SETTINGCHANGE`, ~11087;
- the power registration, ~804-819, plus `WM_DESTROY`, ~11112;
- the `WM_POWERBROADCAST` arm, ~10765;
- `draw_frame`, ~7843-8060;
- `eq_key`, ~8182;
- the "Di belakang jendela" raise.

**Interfaces:**
- Consumes:
  - Tasks 2 and 4 (`build_backdrop`, `is_glass`, `Env`, `Trigger`, `Under`,
    `should_capture`, `small_tint`);
  - Task 5 (`grab_region`, `glass_env::*`);
  - Task 6 (`GlassFrame`, `Renderer::set_backdrop`, `glass_shoulder`).
- Produces (App fields and methods):
  - `glass: (f32, f32)`: a from/to share pair that morphs with `notch_fill::morph_fill`,
    exactly like `fill`.
  - `backdrop: Option<Arc<Backdrop>>`, `glass_gen: u64`, `last_capture: Option<Instant>`,
    `under: Under`, `glass_env: glass_policy::Env`.
  - `static SAVER_NOTIFY: Cell<isize>`.
  - `fn slot_of(view: &View, eyes: bool) -> glass_policy::Slot`.
  - `fn view_glass(&self, view: &View) -> bool`. It calls `is_glass` with
    `notch_style() == Face` and `glass_env.fallback()`.
  - `fn capture_backdrop(&mut self, shape: ShapeRect, trigger: Trigger)`.
    - It computes the screen rect, `screen_origin + shape * scale`, padded by
      `3 * blur_radius * DOWNSCALE` physical px.
    - It calls `grab_region(rect, win.hwnd())`, then `build_backdrop`, then
      `renderer.set_backdrop`.
    - It sets `last_capture`, `under` and `glass_env.capture_failed`.
  - `fn glass_tick(&mut self)` is called from `TIMER_SYSTEM` while glass is
    showing. It compares `under_island(..)` with `self.under`, then
    `should_capture(Tick, ..)`.
- **Rules:**
  - **Morph.** At the `retarget` point, set `glass.1 = view_glass(target view)` as 1.0
    or 0.0. If it is 1.0, `capture_backdrop(to, Trigger::Morph)` before the new
    `Anim`.
  - **Missing.** In `draw_frame`, if `glass_at(now) > 0` and `backdrop` is `None`,
    `capture_backdrop(shape, Trigger::Missing)` once.
  - **Leaving glass.** Once the glass share settles at 0, drop the backdrop:
    `set_backdrop(None)`.
  - **Frame.** `draw_frame` sets
    `glass: (share > 0).then(|| GlassFrame { share, tint, panel: view is Panel, pill: style == Pill })`.
    - `tint` is `glass_tint / 100` for the panel and `small_tint(backdrop.darkest, glass_tint)`
      otherwise.
    - With glass, `fill_alpha` stays 1.0 under the glass layer for the panel, and
      `view_fill` for the rest. `legibility` is 0.
  - **eq_key.** Gains `glass_gen`.
  - **Fallback signals.**
    - `WM_SETTINGCHANGE` refreshes `transparency_off` and `high_contrast`.
    - Register `GUID_POWER_SAVING_STATUS` like `GUID_CONSOLE_DISPLAY_STATE`, and
      unregister it on destroy. Add a parse helper next to `display_off_from`:
      `unsafe fn saver_from(lparam: LPARAM) -> Option<bool>` (DWORD, 0 or 1).
      Set `glass_env.saver` from it and call `on_fill_changed()`.
    - At startup, seed `glass_env.saver` from `energy_saver_on()` and
      `transparency_off` / `high_contrast` from `glass_env`.
  - **Display.** `reposition()` triggers `Trigger::Display` if glass is showing.
  - **Raise.** The behind-mode raise triggers `Trigger::Raise`.

- [ ] **Step 1: Write the failing tests** (app.rs test module; follow the existing
  `Anim` and fill tests ~11472-11560 and ~13966).

```rust
#[test] fn saver_status_parses_on_and_off() {
    // Build a POWERBROADCAST_SETTING for GUID_POWER_SAVING_STATUS with Data[0] = 1
    // and = 0; saver_from returns Some(true) and Some(false). Another GUID gives None.
}
#[test] fn glass_share_opens_with_the_morph_and_closes_late() {
    // Using notch_fill::morph_fill on glass (0 -> 1) and (1 -> 0) at t = 0.5:
    // opening is halfway, closing is still 1 (it waits for the last 30 %).
}
#[test] fn slot_of_maps_views() {
    // Panel(_) -> Panel, Notice -> Notice, Idle / MediaCompact / lyric -> Closed,
    // eyes -> Eyes.
}
```

- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement** the fields, methods and rules above.
- [ ] **Step 4: Run `cargo test --locked`.** Expected: PASS. Then
  `cargo build --release --locked`.
- [ ] **Step 5: Commit** `feat(app): glass captures, share morph and fallback signals`.

---

### Task 10: Settings rows and preview

**Files:**
- Modify `src/ui/settings_layout.rs`:
  - `Hit`, ~449; `SliderId` and `range`, ~727-747; `Group`, ~799;
  - `State`, ~1534;
  - `notch_card`, ~3146-3227;
  - the tests ~10440-10481 and ~13190-13379.
- Modify `src/ui/settings.rs`:
  - the Actions, ~143; the Model, ~583 and ~700; the mirrors, ~1652 and ~1864;
  - the segment index, ~2105; the slider fns, ~2455-2500; the clicks, ~3065 and
    ~3249; `apply`, ~5027;
  - the preview Scene, ~2325.
- Modify `src/ui/settings_controls.rs` (`Scene`, ~105; `preview`, ~1739;
  `fill_island`, ~1908).
- Modify `src/i18n.rs` (~505-517) and `src/app.rs` (the `SettingsAction` arms,
  ~7348).

**Interfaces:**
- Consumes: Task 1 (`GlassPart`, the ranges), Task 2 (`build_backdrop`), Task 3
  (`glass_palette`).
- Produces:
  - `Hit::GlassPart(GlassPart)`, `Group::GlassPart`, `SliderId::GlassTint => (15, 80)`,
    `SliderId::GlassBlur => (8, 48)`.
  - `Action::GlassPart(GlassPart)`, `Action::GlassTint { pct: u8, commit: bool }`,
    `Action::GlassBlur { value: u8, commit: bool }`.
    - App arms set the config, call `on_fill_changed()`, and save on commit.
    - A blur change also sets `backdrop = None`, so it recaptures with the new
      radius.
  - **Keys** (Indonesian, English):
    - `NotchFillGlass => "Kaca", "Glass";`
    - `NotchFillGlassDesc => "Panel dan notifikasi jadi kaca terang", "The panel and notices turn to light glass";`
    - `NotchFillGlassOff => "Jadi solid saat penghemat baterai atau transparansi Windows mati", "Turns solid while battery saver is on or Windows transparency is off";`
    - `GlassPart => "Bagian kaca", "Glass on";`
    - `GlassPartAll => "Semua", "Everything";`
    - `GlassPartPanel => "Panel & notifikasi", "Panel & notices";`
    - `GlassTint => "Kepekatan kaca", "Glass tint";`
    - `GlassTintDesc => "Buat panel. Notch dan notifikasi mengatur sendiri biar teks tetap kebaca", "For the panel. The notch and notices set their own so text stays readable";`
    - `GlassBlur => "Buram", "Blur";`
  - **Notch card:** 8 rows (`block + 8.0 * ROW_H`, `[f32; 8]`):
    1. width
    2. height
    3. reset
    4. Isi notch (3 segments; desc `NotchFillFaceDesc` under Face, else
       `NotchFillGlassOff` when Kaca and the fallback is active, else
       `NotchFillGlassDesc` when Kaca, else `NotchFillDesc`)
    5. Opasitas (enabled: Tembus and not Face)
    6. Bagian kaca (enabled: Kaca and not Face)
    7. Kepekatan kaca with `GlassTintDesc` (same enable)
    8. Buram (same enable), with the value shown as `"{n}"`
  - **Preview.**
    - `Scene` gains `glass: Option<(u8 /*tint*/, u8 /*blur*/)>`.
    - `glass::sample_backdrop(w: u32, h: u32) -> Vec<u8>` (pure, in glass.rs) is a
      fixed soft diagonal gradient from `#2C8C88` to `#E2683C`, with a light blob.
    - The preview builds it at the preview's pixel size through `build_backdrop`,
      caches it by (size, blur), and fills the preview island with it plus the
      tint and rim. It reuses Task 6's paint routine if that is reachable from
      `settings_controls`; otherwise it uses the same steps with the painter's
      own target. It never captures the screen.
  - The Settings model needs the fallback state, to show `NotchFillGlassOff`. Pass
    `glass_fallback: bool` through `Model` from App, as the other live values are.

- [ ] **Step 1: Write the failing tests** (settings_layout.rs, next to the existing
  notch card tests ~13332).

```rust
#[test] fn notch_card_has_three_fills_and_glass_rows_enable_only_on_kaca() {
    // NotchFill::ALL has 3 entries and the segmented control lists them in order.
    // With Solid: the GlassPart segments and GlassTint/GlassBlur sliders exist but are disabled.
    // With Glass: they are enabled; Opasitas is disabled.
    // With Glass + Face: everything below Isi notch is disabled.
}
#[test] fn glass_sliders_use_their_ranges() {
    assert_eq!(SliderId::GlassTint.range(), (15, 80));
    assert_eq!(SliderId::GlassBlur.range(), (8, 48));
}
#[test] fn sample_backdrop_is_opaque_and_varied() {
    let px = crate::ui::glass::sample_backdrop(64, 32);
    assert_eq!(px.len(), 64 * 32 * 4);
    assert!(px.chunks(4).all(|p| p[3] == 255));
    assert_ne!(&px[0..3], &px[(64 * 32 - 1) * 4..(64 * 32 - 1) * 4 + 3]);
}
```

Update the existing tests that hard-code 5 rows or 2 fills.

- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test --locked`.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(settings): Kaca rows and glass preview`.

---

### Task 11: Demo

**Files:** Modify `src/ui/demo.rs` (`scene_fill`, ~4917; the Frame build, ~3633 and
~3791).

**Interfaces:** Consumes Tasks 2, 6 and 9 (`capture_backdrop` logic or `grab_region`
+ `build_backdrop`).

- [ ] **Step 1: Write the failing test.**

```rust
#[test] fn demo_reads_glass_from_the_env_value() {
    assert_eq!(demo_fill_name(Some("glass")), NotchFill::Glass);
    assert_eq!(demo_fill_name(Some("Transparent")), NotchFill::Transparent);
    assert_eq!(demo_fill_name(None), NotchFill::Solid);
}
```

`demo_fill_name(v: Option<&str>) -> NotchFill` is a new pure helper used by
`scene_fill`.

- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
  - With `DI_NOTCH_FILL=glass` the demo builds `GlassFrame`s (panel scenes
    included) from one `grab_region` of the area under the island, taken at demo
    start and on each scene change.
  - `DI_GLASS_PART=panel` selects `PanelNotices`.
- [ ] **Step 4: Run `cargo test --locked`.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(demo): glass scenes via DI_NOTCH_FILL=glass`.

---

## Live verification (controller, after all merges)

1. **Build and run.** `Stop-Process -Name vale, dynamic-island -ErrorAction SilentlyContinue`,
   then `cargo run --release` with Kaca and Semua set in Settings.
2. **Backgrounds and views.** Over a white window, a dark wallpaper and a
   colourful wallpaper, look at:
   - the closed notch, a lyric, a notice;
   - each panel page.

   At each one, screenshot and magnify the corners 4× (as in the mockup checks).
   There must be no square anywhere and no shoulders.
3. **Text.** It reads everywhere. Spot-check one caption with the contrast script.
4. **Idle.** Leave the island closed and idle for 60 s with the mascot on.
   Task Manager shows Vale at 0 % most of the time, and a debug counter (or a log
   under `DI_GLASS_LOG=1`, if added) shows 0 captures.
5. **Screenshot.** PrtSc (Vale's capture) and the Snipping Tool still show the
   island.
6. **Fallback.** Turn off Settings → Personalization → Transparency effects: the
   island turns solid at once. Turn it back on: glass returns.
7. **Jadi muka.** Switch to Jadi muka: everything is solid, and the rows are
   disabled.
