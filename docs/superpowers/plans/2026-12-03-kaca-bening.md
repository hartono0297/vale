# Kaca bening Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make Kaca clear glass. It follows the backdrop: smoke with cream
text on dark, frost with INK text on light, each at its least tint. It has no
coloured fringes and no plate behind each text run on the panel.

**Architecture:** The pure maths live in `src/ui/glass.rs`:

- the backdrop's extremes;
- the polarity decision with hysteresis;
- the least tint per polarity.

`App` (and the debug demo) caches the extremes per backdrop generation and
rect, holds the polarity, and hands `GlassFrame` to the renderer.

The renderer paints the tint in the polarity's colour and switches palette
by polarity. It drops `loose_plate`, and judges glyphs against the real
tinted backdrop instead of a black-behind worst plate.

**Tech Stack:** Rust 2024, `windows` crate (Direct2D, DirectWrite, WIC),
serde_json config. Tests are `#[cfg(test)]` modules, run with
`cargo test --locked`.

**Spec:** `docs/superpowers/specs/2026-12-03-kaca-bening-design.md` (read it,
including "Calls made after the builder check").

## Global Constraints

- **Fringes.** Delete `FRINGE_W`, `FRINGE_LEFT` and `FRINGE_RIGHT`, and every
  pink or cyan edge gradient in the renderer and the Settings preview.
- **Grade.** `SATURATE` 1.5 (was 2.0) and `BRIGHTEN` 1.0 (was 1.12).
- **Slider ranges.**
  - `GLASS_TINT_MIN` 0 (was 15), `GLASS_TINT_DEFAULT` 0 (was 20),
    `GLASS_TINT_MAX` 80.
  - `GLASS_BLUR_DEFAULT` 20 (was 36), range 8..=48.
- **Targets.**
  - Bare glass: the polarity's ink reaches **4.8:1** against the worst pixel
    under the tint.
  - Panel text on a raised fill over the tint: **4.5:1**.
  - On the panel, every glyph reaches 4.5:1 for text and 3:1 for icons.
- **Floors and cap.** Smoke floor 0.12, frost floor 0.15, `TINT_CAP` 0.75.
- **Polarity colours.**
  - Smoke: tint = the island surface's rgb, ink CREAM #F4EDE4.
  - Frost: tint #FFFBF5, ink INK #17120F.
- **Raised fills on glass.**
  - Smoke: white at 0.08 (`raised_hi` 0.12), top highlight white 0.22.
  - Frost: #FFFBF5 at 0.30, top highlight white 0.85.
- **Rim and sheen.**
  - Rim: white 1 dip at 0.28 smoke / 0.6 frost.
  - Sheen: white over the bottom 14 dip, from 0 to 0.06 smoke / 0.12 frost.
- **Polarity rule.**
  - It is decided by raw `need` (before floor or slider) over the first glass
    shape. Tie → Frost.
  - The held polarity flips only when the other needs ≥ 0.10 less.
  - The panel keeps the decided polarity.
- **Final tints.**
  - `small = max(need_small, floor, slider)`;
  - `panel = max(need_panel_with_tile, floor, slider)`.
- **Config.** A `glass_rev` marker (absent = 1). Below 2: set `glass_tint` 0
  and `glass_blur` 20, then `glass_rev` 2. A fresh config is 2.
- **Unchanged.** Jadi muka, the eyes pill, the fallbacks, the capture
  triggers and the Settings row count (8).
- **Comments.** Comments follow the house style: plain sentences that say
  why. No em dashes in user-visible text.

## Review Focus

- **Hysteresis.** Polarity must not flicker across captures over the same
  wallpaper. Test: the hysteresis keeps a held polarity when the other is
  0.09 cheaper and flips at 0.10 (Task 1).
- **Mixed backdrop.** A white window and dark wallpaper under one panel:
  every glyph still passes. Test: the Task 3 audit runs a two-colour backdrop
  (#FFFFFF and #000000 halves) on both polarities.
- **Owner's saved 80 / 48.** These must not survive. Test: `glass_rev`
  migration (Task 1).
- **Morph polarity.** The polarity must not change between the closed notch
  and the panel in one open. Test: `GlassFrame` carries one polarity and the
  render test for the morph tint uses it (Task 2).
- **Smoke mascot edge.** A dark coat on smoke gets a cream edge, not an
  invisible INK one. Test in Task 2.

---

### Task 1: Glass maths and config

**Files:**
- Modify: `src/ui/glass.rs` (constants, `Backdrop`, new items, tests)
- Modify: `src/config.rs` (`glass_rev`, migration in `try_parse`, docs on
  `glass_tint` and `glass_blur`, tests)
- Modify: `src/config_transfer.rs` only if its tests demand that every field
  is listed or excluded (treat `glass_rev` like other internal markers)

**Interfaces:**
- Produces (in `ui::glass`):
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Polarity { Smoke, Frost }`
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Extremes { pub darkest: u32, pub lightest: u32 }`
  - `pub const SMOKE_FLOOR: f32 = 0.12; pub const FROST_FLOOR: f32 = 0.15; pub const TINT_CAP: f32 = 0.75; pub const GLASS_TARGET: f32 = 4.8; pub const TILE_TARGET: f32 = 4.5; pub const FROST_RGB: u32 = 0xFFFBF5; pub const FLIP_GAP: f32 = 0.10;`
  - `pub const RAISED_SMOKE: (u32, f32) = (0xFFFFFF, 0.08); pub const RAISED_HI_SMOKE: f32 = 0.12; pub const RAISED_FROST: (u32, f32) = (0xFFFBF5, 0.30);`
  - `pub const RIM_SMOKE: f32 = 0.28; pub const RIM_FROST: f32 = 0.6; pub const SHEEN_SMOKE: f32 = 0.06; pub const SHEEN_FROST: f32 = 0.12;`
  - `impl Polarity { pub fn ink(self) -> u32 /* CREAM | INK */; pub fn tint_rgb(self, smoke: u32) -> u32 /* smoke | FROST_RGB */; pub fn floor(self) -> f32; pub fn rim(self) -> f32; pub fn sheen(self) -> f32; pub fn raised(self) -> (u32, f32) }`
  - `pub fn worst(p: Polarity, e: Extremes) -> u32`: lightest for Smoke,
    darkest for Frost.
  - `pub fn need(p: Polarity, e: Extremes, smoke: u32, tile: bool) -> f32`:
    the least alpha in 0.01 steps, 0..=`TINT_CAP`, with which
    `contrast(p.ink(), mix(worst, tint_rgb, a)) >= GLASS_TARGET`. When
    `tile`, it must also give `>= TILE_TARGET` against
    `mix(mix(worst, tint_rgb, a), p.raised().0, p.raised().1)`. Returns
    `TINT_CAP` when nothing passes.
  - `pub fn decide(on: Extremes, smoke: u32, held: Option<Polarity>) -> Polarity`:
    the lower raw `need(.., tile=false)`. A tie is Frost. With `held`, keep
    it unless the other's need is at least `FLIP_GAP` lower.
  - `pub fn tint(p: Polarity, e: Extremes, smoke: u32, tile: bool, slider: u8) -> f32`
    = `max(need, p.floor(), slider/100)`.
  - `pub fn extremes_within(b: &Backdrop, rect: ScreenRect) -> Extremes`:
    replaces `darkest_within`, with the same span and fallback rules. It
    falls back to `Extremes { darkest: b.darkest, lightest: b.lightest }`.
  - `Backdrop` gains `pub lightest: u32`, set by `build_backdrop` (new
    `lightest(bgra)` beside `darkest`).
- Keep `GlassFrame`, `frame`, `small_tint`, `worst_plate`, `small_palette`,
  `darkest_within` and the `FRINGE_*` constants in place for now (Task 2 and
  Task 3 remove them), so the crate still builds.

- [ ] **Step 1: Write failing tests in `glass.rs`.**
  - `need_reaches_the_target_on_both_polarities`: over a grid of extremes
    (each of 0x000000, 0x2B2B2B, 0x756D58, 0xA9BC9F, 0xC6E4FF, 0xFFFFFF as
    darkest and lightest with darkest ≤ lightest by luminance), for each
    polarity with `a = need(..)` below `TINT_CAP`, assert contrast ≥ 4.8 on
    `worst`. When a > 0, `a - 0.01` fails.
  - `need_with_tile_holds_4_5_on_the_raised_fill`: smoke over
    `Extremes{darkest:0x52482A, lightest:0xA3BF94}` with
    `need(.., tile=true) >= need(.., tile=false)` and a ratio ≥ 4.5 on the
    tile colour.
  - `smoke_is_clear_on_black_and_frost_on_white`:
    - `need(Smoke, black, 0x17120F, false) == 0.0`;
    - `need(Frost, white, .., false) == 0.0`;
    - `decide(black, ..)` is Smoke and `decide(white, ..)` is Frost;
    - `decide(Extremes{darkest:0x796D4D, lightest:0x7F704F}, 0x17120F, None)`
      is Smoke.
  - `decide_holds_until_the_other_is_a_tenth_cheaper`: build extremes where
    the needs differ by 0.09 and by 0.10, with `held = Some(the costlier)`.
    It is kept at 0.09 and flipped at 0.10.
  - `tint_has_floors_and_the_slider_is_a_minimum`:
    - `tint(Smoke, black, .., false, 0) == 0.12`;
    - `tint(Frost, white, .., false, 0) == 0.15`;
    - `tint(Frost, white, .., false, 40) == 0.40`.
  - `extremes_within_reads_inside_the_rect_only`: a backdrop with a black
    border margin and a grey middle gives the middle for a middle rect.
  - `build_backdrop_records_the_lightest`.
  - `the_grade_keeps_colour_without_brightening`: a mid grey stays the same
    grey through `grade(.., SATURATE, BRIGHTEN)`.
  - Update `blur_radius_maps_the_slider` and any test that pins
    `GLASS_TINT_MIN` 15.
- [ ] **Step 2: Write failing config tests in `config.rs`.**
  - `glass_rev_resets_the_test_values_once`:
    - `{"notch_fill":"Glass","glass_tint":80,"glass_blur":48}` parses to tint
      0, blur 20, `glass_rev` 2;
    - the same with `"glass_rev":2` keeps 80 and 48.
  - `a_fresh_config_is_rev_2_with_clear_defaults`: `Config::default()` has
    `glass_rev == 2`, `glass_tint == 0` and `glass_blur == 20`.
  - Update the existing clamp test: `glass_tint: 3` now stays 3, not 15.
- [ ] **Step 3: Run them.**
  `cargo test --locked glass` then `cargo test --locked config`. They fail.
- [ ] **Step 4: Implement.**
  - The items above, the constants and `lightest`.
  - `migrate_glass(&mut serde_json::Value)` called in `try_parse` after
    `migrate_hotkeys`.
  - `pub glass_rev: u8` on `Config`, default 2.
  - Fix the doc comments that say "15..=80, default 20" and
    "default 36".
- [ ] **Step 5: Run `cargo test --locked`.** All pass, including the
  settings tests that use `GLASS_TINT_MIN`.
- [ ] **Step 6: Commit** `feat(glass): polarity maths, clear grade and a one-time reset of Kaca's test values`.

### Task 2: Frame, wiring and the glass paint

**Files:**
- Modify: `src/ui/glass.rs`: reshape `GlassFrame`, new `frame`, generalise
  `small_palette`; delete `small_tint`, `darkest_within` and the
  `SMALL_*` constants that nothing uses.
- Modify: `src/app.rs`: `sync_glass_dark` becomes `sync_glass_extremes`,
  plus the held polarity and the `glass::frame` call near 8215.
- Modify: `src/ui/demo.rs`: the same wiring near 3874.
- Modify: `src/ui/render.rs`: `paint_glass`, `light_glass`, the mascot edge
  call near 4235, the test helpers `on_glass` and `flat_backdrop`, and the
  existing glass tests.
- Modify: `src/ui/robot.rs`: `set_edge(Option<u32>)` and the edge colour.

**Interfaces:**
- Consumes: Task 1's `Polarity`, `Extremes`, `decide`, `tint`, `worst` and
  `extremes_within`.
- Produces:
  ```rust
  pub struct GlassFrame {
      pub share: f32,
      pub polarity: Polarity,
      pub tint: f32,          // small states
      pub panel_tint: f32,
      pub small_worst: u32,   // worst(polarity, small extremes)
      pub panel_worst: u32,   // worst(polarity, panel extremes), small_worst when unknown
      pub smoke: u32,         // the island surface rgb, the smoke tint colour
      pub accent: Accent,
  }
  pub fn frame(share: f32, face: bool, glass_tint: u8, polarity: Polarity,
               small: Option<Extremes>, panel: Option<Extremes>,
               smoke: u32, accent: Accent) -> Option<GlassFrame>
  pub fn small_palette(panel: Palette, behind: u32, ink: u32) -> Palette
  ```
  `frame` gives `None` at share ≤ 0 or for a face.
  - Small extremes `None` (no backdrop yet): `tint = polarity.floor().max(slider)`,
    `small_worst = 0x000000` for Frost or `0xFFFFFF` for Smoke.
  - Panel `None`: the panel uses the small values, with
    `panel_tint = tint(.., tile=true)` over the small extremes when they
    are known.
- `App` gains `glass_polarity: Option<Polarity>`. It is set by
  `glass::decide` whenever the extremes it decides on change, and reset to
  `None` by a fill or part change and by a display or DPI change.
- **Which extremes decide:**
  - `glass_part == All`: the small rect's;
  - `PanelNotices`: the panel rect's (or the small rect's when no panel is
    known; it is a notice).
- The panel rect is `self.anim.to` while the drawn or target view is a
  `View::Panel`, otherwise unknown.
- The cache key is (generation, rect), as before. Each of the two rects is
  read only when it changes.
- `smoke` is `theme::island_palette(&self.config).surface`.

- [ ] **Step 1: Update and write failing render tests in `render.rs`.**
  - `on_glass(share, tint)` builds a Frost frame (small_worst and
    panel_worst 0x000000, smoke 0x17120F). Add `on_smoke(share, tint)`
    (worst 0xFFFFFF).
  - `glass_has_no_coloured_fringes` replaces the fringe assertions in
    `glass_rim_fades_toward_the_top_and_the_sheen_lifts_the_bottom`. Over a
    #808080 backdrop, Frost and Smoke at share 1: inside 3 dip of the left
    and right edges, |R−B| ≤ 12 for every sampled pixel. Keep the rim-fade
    and sheen assertions (the sheen is weaker: green rises ≥ 8 over the body
    on Frost).
  - `smoke_tints_with_the_surface_and_frost_with_white`: centre pixel over a
    #808080 backdrop is `mix(0x808080, smoke, t)` on Smoke and
    `mix(0x808080, 0xFFFBF5, t)` on Frost, within 6.
  - `glass_turns_the_palette_by_polarity`: Frost panel →
    `theme::glass_palette(accent)`. Smoke panel → the dark island palette.
    Small Smoke → `small_palette(dark, mix(0xFFFFFF, 0x17120F, tint), CREAM)`.
  - `glass_tint_and_plates_follow_the_panel_through_the_morph`: keep it,
    using the new fields and the Frost tint colour.
  - `a_dark_coat_gets_a_cream_edge_on_smoke`: a black corgi or cat coat over
    a smoke behind gets a light edge. The existing pale-corgi test still gets
    an INK edge on frost.
- [ ] **Step 2: Run `cargo test --locked render`.** It fails to compile or
  fails.
- [ ] **Step 3: Implement in `glass.rs`.** `GlassFrame`, `frame` and
  `small_palette(.., ink)`: failing colours fall back to `ink`.
- [ ] **Step 4: Implement `paint_glass`.**
  - The tint is `g.polarity.tint_rgb(g.smoke)` at `g.tint * share`.
  - The rim is `g.polarity.rim() * share`; the Notch keeps `rim_stops`.
  - The sheen is up to `g.polarity.sheen() * share`.
  - No fringes.
- [ ] **Step 5: Implement `light_glass`.**
  - `behind = mix(g.small_worst, tint_rgb, g.tint)`.
  - The panel palette is Frost → `glass_palette(accent)` or Smoke → the dark
    palette (`self.dark_palette` / the palette on entry). Small states get
    `small_palette(that, behind, polarity.ink())`.
  - `glass_behind` is `behind` for small states. For the panel it is
    `mix(g.panel_worst, tint_rgb, g.panel_tint)`. Add a field `glass_tile`
    with the raised fill over it, for Task 3.
  - `needs_glass_edge` keeps its 3:1 rule. The edge colour passed to
    `robot.set_edge` is `Some(polarity.ink())` when needed, else `None`. The
    robot draws that colour at 0.55.
- [ ] **Step 6: Wire `app.rs` and `demo.rs`** as in Interfaces. Delete
  `darkest_within` and `small_tint` callers. The Settings preview still
  calls the old helpers: leave `small_tint` and the `FRINGE_*` constants
  until Task 4 if removing them breaks `settings_controls.rs`.
- [ ] **Step 7: Run `cargo test --locked`.** All pass.
- [ ] **Step 8: Commit** `feat(glass): smoke or frost by the backdrop, no fringes`.

### Task 3: Panel text straight on the glass

**Files:**
- Modify: `src/ui/render.rs`:
  - `loose_plate` (delete) and its calls in `text_colored` and
    `icon_colored`;
  - `raised_alpha`, `set_raised`, `plate_fill`, `plate_bg` and
    `worst_plate` users;
  - `glass_panel_audit`, `every_panel_text_sits_on_a_plate_over_black`,
    `a_faded_raised_fill_fades_its_highlight_and_stays_a_plate`.
- Modify: `src/ui/render_panel.rs` and `src/ui/render_arrange.rs` only where
  the audit finds a page failing or crowding.
- Modify: `src/ui/glass.rs`: delete `worst_plate`, `PLATE_RGB` and
  `PLATE_ALPHA` once nothing uses them.
- Modify: `src/theme.rs`: the accent test that uses `worst_plate()` (near
  line 779). Its bar becomes each accent's `glass_rgb()` reaching 4.5:1 for
  `light_ink` on the button. On frost glass the text on the accent is
  `on_accent`. Keep the spirit: the glass accent holds on the frost raised
  fill over black at the frost cap 0.75.

**Interfaces:**
- Consumes: `GlassFrame` and `glass_behind` / `glass_tile` from Task 2, and
  `Polarity::raised()`.
- Produces: no new public items.

- [ ] **Step 1: Write the failing audit.** Turn `glass_panel_audit(page, tweak)`
  into `glass_panel_audit(page, polarity, backdrop, tweak)`.
  - `backdrop` is one of:
    - `flat_backdrop(0x000000)`;
    - `flat_backdrop(0xFFFFFF)`;
    - `halves_backdrop(0xFFFFFF, 0x000000)` (new helper: left half white,
      right half black; `darkest`/`lightest` set).
  - The `GlassFrame` is built from `glass::frame` with the backdrop's real
    extremes for both small and panel, so the tint is what the app would
    draw.
  - It keeps sampling the real painted pixel beside each logged glyph.
  - Rename the test to `every_panel_text_reads_on_the_glass`. It runs every
    `Page::ALL` and every `populated_panel_cases()` × {Smoke, Frost} ×
    the 3 backdrops, and asserts no glyph is under 4.5 (text) or 3.0 (icon).
- [ ] **Step 2: Write the no-plate test.**
  `no_text_gets_a_plate_of_its_own`: for every page with plates on,
  `r.plated` holds only rects drawn through `set_raised` (or a fill at
  alpha ≥ 0.6 that a page draws itself), never one sized to a logged glyph
  grown by 6×2.
- [ ] **Step 3: Write the PNG dump.** `#[test] #[ignore] fn dump_glass_pages()`
  writes `<page>-<case>-<polarity>-<backdrop>.png` for the same matrix into
  `std::env::var("DI_GLASS_SHOTS")`, via `crate::screenshot::win::encode_png`
  on the painted `Px`. It does nothing when the variable is unset.
- [ ] **Step 4: Run them.** `cargo test --locked every_panel_text_reads_on_the_glass no_text_gets_a_plate`.
  They fail.
- [ ] **Step 5: Implement.**
  - Delete `loose_plate`.
  - `set_raised` on glass draws `polarity.raised()` at that alpha × the
    caller's alpha (`raised_hi` uses `RAISED_HI_SMOKE` on smoke). The
    highlight is 0.22 × rel on smoke, 0.85 × rel on frost.
  - `plate_fill` records `(rect, glass_tile)` for raised fills and
    `(rect, rgb)` for other fills at alpha ≥ 0.6.
  - `plate_bg` falls back to the panel's `glass_behind`.
  - `glass_ink` stays the safety net.
- [ ] **Step 6: Run the audit and fix each failure.** Fix it at its page: a
  fill colour or alpha, a text colour from the palette, or spacing. Never
  add a plate behind text.
- [ ] **Step 7: Dump the PNGs and look.** Run
  `DI_GLASS_SHOTS=<scratch dir> cargo test --locked dump_glass_pages -- --ignored`
  and open the PNGs. Fix crowding or clipping (titles against buttons or
  the panel edge, the Calendar's ‹ ›).
- [ ] **Step 8: Run `cargo test --locked`.** All pass.
- [ ] **Step 9: Commit** `fix(glass): panel text sits on the glass, no plate per text run`.

### Task 4: Settings preview

**Files:**
- Modify: `src/ui/settings_controls.rs`: `glass_paint`, `glass_island` and
  `GlassPaint`.
- Modify: `src/ui/glass.rs`: delete `small_tint`, the `FRINGE_*` constants
  and any glass item left without users.
- Test: `settings_controls.rs` tests module, or the nearest one that paints
  the preview.

**Interfaces:**
- Consumes: `glass::{decide, tint, worst, extremes_within, small_palette, Polarity}`.

- [ ] **Step 1: Write the failing test.** `preview_glass_follows_the_sample_backdrop`:
  `glass_paint` for the sample backdrop returns the polarity
  `decide(Extremes{darkest, lightest}, island surface, None)` gives. Its
  palette is `small_palette(..)` with that polarity's ink. Pinning which
  polarity results is fine.
- [ ] **Step 2: Write the failing fringe test.** `preview_has_no_fringes`:
  the painted preview's edge pixels show no pink or cyan cast.
- [ ] **Step 3: Implement.** `GlassPaint` gains `polarity` and `smoke`. The
  island paints tint, rim and sheen like `paint_glass`, with no fringes.
- [ ] **Step 4: Run `cargo test --locked`.** All pass, with no dead-code
  warnings for glass items.
- [ ] **Step 5: Commit** `fix(settings): the Kaca preview follows the new glass`.

### Task 5: Live audit, docs and install (main session)

- [ ] Release build; run `--demo` with `DI_NOTCH_FILL=glass` and
  `DI_DEMO_STEP=<scene>` over the real wallpaper for:
  - the panel pages;
  - closed, media, lyric, notice and toast.

  Screenshot each with `CopyFromScreen` and look at them.
- [ ] Open `--settings` and look at the Notch card preview.
- [ ] Whole-branch review (most capable model), fix findings, merge into
  `main`, `cargo test --locked` on main.
- [ ] Update `docs/memory/notch-kaca.md`, the index line and `README.md`;
  commit "docs: update memory and README"; push `main`.
- [ ] Install the release build over
  `%LOCALAPPDATA%\Programs\Vale\vale.exe`: back it up first, stop Vale,
  copy, start.
- [ ] Clean up the worktree and branches.
