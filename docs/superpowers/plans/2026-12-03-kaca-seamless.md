# Kaca seamless Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** In live mode, Kaca's polarity and tint follow the backdrop within
about 0.3 s, and change with a smooth fade instead of a cut. The island stays
out of screen captures while live glass shows.

**Architecture:**

- **Exclusion.** While live glass shows, the island keeps
  `WDA_EXCLUDEFROMCAPTURE`. That makes a cheap grab possible: no affinity
  toggle, no `DwmFlush`.
- **Measuring.** A 250 ms measure timer takes a downscaled grab and
  re-decides polarity (with a dwell) while settled.
- **Smoothing.** The app eases the tints, and crossfades a polarity flip:
  the renderer paints both `GlassFrame`s and blends them.

**Tech Stack:** Rust 2024, Win32 GDI (`StretchBlt`), Direct2D, existing
glass modules.

**Spec:** `docs/superpowers/specs/2026-12-03-kaca-seamless-design.md`.

**Background:**

- `docs/memory/notch-kaca.md`: the live mode, the snapshot, polarity and
  the rules.
- Code in this branch:
  - `src/ui/glass.rs`: `Polarity`, `Extremes`, `need`, `decide`, `FLIP_GAP`,
    `TINT_CAP`, `GlassFrame`, `frame_of`, `unmeasured`, `snapshot_grade`,
    `build_backdrop_graded`, `extremes_within`, `Tints`/`TintKey`.
  - `src/ui/glass_policy.rs`: `Env`, `should_capture`, `MIN_GAP`,
    `LIVE_PANEL_GAP`, `Trigger`.
  - `src/app.rs`:
    - `capture_backdrop`, `glass_tick`, `glass_tick_due`;
    - `sync_glass_extremes` (`glass_rects`, `glass_decides`,
      `forget_glass_polarity`);
    - `draw_frame`, which builds the `GlassFrame`;
    - `TIMER_*` consts; 71 and 72 are taken.
  - `src/capture/win.rs`: `grab_region`, `blit_region`, `must_exclude`.
  - `src/screenrec/exclude.rs`: the Excluder. It skips windows whose
    affinity is not `WDA_NONE`, and restores `WDA_NONE` on the windows it
    set when recording stops.
  - `src/ui/render.rs`: `Renderer::draw`, `paint`, `copy_to_surface`,
    `present_live`, and the `painted`/`glass_painted` test helpers.

## Global Constraints

- **Classic mode stays exactly as today**, including its capture tick, the
  affinity toggle per grab, and no exclusion. The tint easing and the
  polarity crossfade (`GlassSmooth`) apply in both modes, classic included:
  one smoothing path, intended.
- **Exclusion.** In live mode, while live glass shows (`glass_wanted &&
  shown && !fallback`; panel-only part while the island is closed counts as
  not showing), the island's affinity is `WDA_EXCLUDEFROMCAPTURE`.
  - It is checked on each measure tick.
  - If it is not set, the tick sets it and does one `DwmFlush` before that
    grab.
  - When live glass stops showing, it is restored to `WDA_NONE`, unless
    Vale's screen recording is active. Then it is left alone.
- **Measure tick.**
  - Every 250 ms (`MEASURE_MS`) while live glass shows, the island is in
    front, and the screen is not away. It replaces the live 2 s / 5 s
    periodic tick; the other triggers stay.
  - Each grab is downscaled early. Budget: under 2 ms of UI-thread time per
    tick for the panel area at scale 1.25, measured and reported. A worker
    thread is allowed if the budget can't be met; it posts extremes back
    and owns no UI state.
- **Deciding.**
  - Polarity re-decides on each new measurement while settled. `FLIP_GAP`
    0.10 stays, and a flip needs 400 ms (`FLIP_DWELL`) since the last flip.
  - Over the small state's area when closed, over the panel's area while
    the panel is settled open.
  - Never mid-morph.
- **Fade.**
  - A polarity flip crossfades over 180 ms (`FADE_MS`) with ease-out cubic.
  - The renderer paints the island with the old and the new `GlassFrame`
    and blends premultiplied BGRA by `t`. During a fade every frame is Full.
  - A new flip mid-fade snaps the running fade to its end, then starts.
- **Tint easing.** Painted tints move toward their targets with exponential
  easing, τ = 60 ms. They snap when within 0.005. Frames are drawn only while
  easing or fading; no always-on timer.
- **Settings copy.** In both Indonesian and English, short and plain, run
  through the antislop copywriting rules: while Kaca is on, the notch is
  hidden from screenshots and screen recordings.
- **Build and tests.** `cargo test --locked` green; no new crates.
- **Every commit** ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Backdrop flapping around the threshold** (a striped page scrolling
   past). There must be no flip faster than every 400 ms, and the hysteresis
   must hold. Tests: the dwell gate (Task 1) and its use (Task 2).
2. **A Vale screen recording started before or after Kaca shows.** The
   exclusion must be re-asserted after the recording ends, and never
   restored to `WDA_NONE` while recording. Test: `affinity_action` (Task 1).
3. **A flip during a morph or a fade.** No mid-morph flip; a mid-fade flip
   snaps. Tests: Task 2 (gate), Task 3 (fade snap).
4. **Panel open over a half-dark, half-light backdrop.** The decision uses
   the panel area, and one polarity results. Test: Task 2 (area choice).
5. **Idle with glass shown.** Only the 250 ms grab runs; no redraw unless
   the frame changed. Test: the measure gate (Task 1), plus the CPU number
   from the live check.

---

### Task 1: Pure helpers (fade, blend, easing, dwell, cadence, affinity)

**Files:**
- Create: `src/ui/glass_fade.rs` (register in `src/ui/mod.rs`).
- Modify: `src/ui/glass_policy.rs`.

**Produces:**
- `glass_fade.rs`:
  - `pub const FADE_MS: u64 = 180;`
  - `pub fn fade_t(elapsed: Duration) -> f32`: ease-out cubic of
    `elapsed / FADE_MS`, clamped 0..=1.
  - `pub fn blend_premul(a: &[u8], b: &[u8], t: f32, out: &mut [u8])`:
    per-byte `a + (b - a) * t`, rounded. Lengths must match;
    `debug_assert`.
  - `pub fn ease_toward(current: f32, target: f32, dt: Duration) -> f32`:
    `target + (current - target) * exp(-dt / 60 ms)`, snapping to `target`
    when within 0.005.
  - `pub fn easing(current: f32, target: f32) -> bool`: `(current - target).abs() > 0.005`.
- `glass_policy.rs`:
  - `pub const MEASURE_MS: u32 = 250;`
  - `pub const FLIP_DWELL: Duration = Duration::from_millis(400);`
  - `pub fn flip_allowed(last_flip: Option<Instant>, now: Instant) -> bool`
  - `pub fn measure_due(live: bool, glass_shows: bool, front: bool, away: bool) -> bool`
  - `pub enum AffinityAction { Exclude, Restore, Leave }`, with
    `pub fn affinity_action(live_glass_shows: bool, recording: bool, excluded_now: bool) -> AffinityAction`:
    - showing and not excluded gives `Exclude`;
    - showing and excluded gives `Leave`;
    - not showing, not recording and excluded gives `Restore`;
    - otherwise `Leave`.

- [ ] **Step 1: Tests first.**
  - `fade_t`: 0 → 0; ≥ 180 ms → 1; 90 ms > 0.5 (ease-out); monotonic.
  - `blend_premul`: t = 0 equals `a`, t = 1 equals `b`, t = 0.5 is the
    midpoint (±1).
  - `ease_toward`: after 180 ms covers at least 0.95 of the gap; snaps
    inside 0.005; with dt 0 stays put.
  - `flip_allowed`: None → true; 399 ms → false; 400 ms → true.
  - `measure_due`: the truth table.
  - `affinity_action`: all 8 cases.
- [ ] **Step 2:** Run them and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Green, plus the full `cargo test --locked`.
- [ ] **Step 5:** Commit `feat(glass): helpers for seamless glass: fade, easing, dwell, cadence, affinity`.

### Task 2: Exclusion, the 250 ms measure grab, deciding while settled

**Files:**
- Modify: `src/capture/win.rs`, `src/ui/glass.rs` (if a measuring builder
  is needed), `src/app.rs`, `src/ui/demo.rs` (mirror what applies).

**Consumes:** Task 1.

**Produces:**
- `capture::win::grab_measure(rect: Rect, step: u32) -> Option<Frozen>`.
  - It does not touch affinity.
  - It reads `rect` from the screen DC downscaled by `step`, with
    `StretchBlt` HALFTONE (`SetStretchBltMode` HALFTONE, plus `SetBrushOrgEx`).
  - It returns a `Frozen` whose pixels are `step`-sized. The caller passes
    the right origin and step to the builder, so `Backdrop.step` stays
    correct for `extremes_within`.
  - It must not be called unless the island is excluded.
- **Measuring builder.** If `build_backdrop_graded` assumes a full-resolution
  shot (DOWNSCALE 4), add
  `glass::build_measure(shot, w, h, origin, prescaled_step, blur, generation, saturate) -> Backdrop`.
  It skips or adjusts its own downscale so the result's step and blur reach
  match today's live grade. Test that its extremes stay within 0.02
  luminance of `build_backdrop_graded`'s on a synthetic gradient and on a
  half-black, half-white shot.
- **App.**
  - Track `glass_excluded: bool`. Each measure tick and each change of
    showing calls `affinity_action`. Use the recording-active flag the app
    already has; find it.
  - `TIMER_GLASS_MEASURE` (a free id, `MEASURE_MS`) is armed while
    `measure_due(...)`, and killed otherwise.
  - On a tick:
    1. Ensure the exclusion; on Exclude, `DwmFlush` once.
    2. `grab_measure` of the glass rect (the small state's rect when closed,
       the panel's when the panel shows).
    3. Build the measurement and set it as the app's backdrop (a new
       generation). Do not call `renderer.set_backdrop` in live mode if the
       renderer does not need it. Check: in live mode the renderer never
       paints it, so skip it to avoid invalidating frames.
    4. Call `sync_glass_extremes`.
  - Redraw only if the resulting `GlassFrame` changed.
  - The live periodic (2 s / 5 s) tick is replaced by this. The
    window-change, morph, missing, display and raise triggers stay as they
    are; in live mode they may also use the cheap grab once excluded.
- **Deciding** (`glass_decides`, `sync_glass_extremes`):
  - Polarity re-decides on a new measurement while settled, only if
    `flip_allowed(last_flip, now)`. Record `last_flip` when polarity
    changes.
  - The area is the small rect when closed, and the panel rect when the
    panel is settled open. That replaces "the panel keeps the polarity of
    the open" in live mode only; classic keeps today's rule.
  - Pure-test the area choice and the dwell gate's use, by extracting a
    helper if needed.
- **Cost report.** Measure the UI-thread time of one tick for the panel
  area at the owner's scale (time it with `Instant` in a release build
  through a debug log line behind an env var, or a unit benchmark). Put the
  number in the report. If it is over 2 ms, move the grab and build to a
  worker thread that posts the result (`PostMessage` with a new `WM_APP`
  id) and owns no UI state.

- [ ] **Step 1:** Write the failing tests for the measuring builder and the
  decision helpers.
- [ ] **Step 2:** Run them and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Green, plus the full suite. Then a live smoke check with
  `scratchpad/live-check.ps1` (it stops the installed Vale, runs the worktree
  build and restarts the installed copy). Also take one PrtScn-style
  `CopyFromScreen` of the notch area while Kaca shows; the notch must be
  absent.
- [ ] **Step 5:** Commit `feat(glass): measure the backdrop every 250 ms while live glass shows`.

### Task 3: Smoothing: tint easing and the polarity crossfade

**Files:** Modify `src/app.rs`, `src/ui/render.rs`, `src/ui/demo.rs`.

**Consumes:** Task 1 (`fade_t`, `blend_premul`, `ease_toward`, `easing`),
Task 2 (decisions).

**Produces:**
- **App easing.** The app keeps the painted tints (`shown_tint`,
  `shown_panel_tint`). Each `draw_frame` eases them toward the targets that
  `frame_of` or `unmeasured` gives, with `ease_toward` over the real time
  since the last frame. While `easing(..)` holds, the app asks for another
  frame (the existing animation-tick path). The `GlassFrame` passed to the
  renderer carries the eased tints. Classic is the same: easing applies in
  both modes. This is harmless and keeps one path. Say so in the report.
- **App fade.** When the `GlassFrame` polarity differs from the last drawn
  frame's (and glass showed in both), the app starts a fade from the
  last-drawn `GlassFrame`. A flip while a fade runs snaps it first.
  `Frame` gains `glass_fade: Option<(GlassFrame, f32)>`, holding the old
  frame and `t = fade_t(elapsed)`. The app keeps requesting frames until
  `t` reaches 1, then clears it.
- **Renderer.** When `frame.glass_fade` is `Some((old, t))` and `t < 1`:
  - paint the frame with `old` into the target and copy it to a scratch
    buffer;
  - paint it again with `frame.glass` (new);
  - `blend_premul(old_px, new_px, t)` into the DIB.
  - The plan is Full. `force_full` includes `glass_fade.is_some()`.
  - Region and mask follow as usual. The mask geometry is the same for both,
    since polarity does not change the shape.
- **Tests (render.rs):**
  - the fade at `t = 0` equals painting `old` alone;
  - `t = 1` equals `new` alone (within 1);
  - `t = 0.5` lies between them on the text pixel and the tint pixel;
  - a fade frame plans Full.
- **Tests (app.rs, pure):**
  - the fade start and snap decision, as a pure helper;
  - the easing request (redraw while `easing`).

- [ ] **Step 1:** Write the failing tests.
- [ ] **Step 2:** Run them and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Green, plus the full suite. Live smoke: open the panel
  over the wallpaper, drag a white window behind it. Grab frames every
  45 ms; the text should go from cream to dark through intermediate frames,
  not in one cut.
- [ ] **Step 5:** Commit `feat(glass): ease the tint and crossfade a polarity flip`.

### Task 4: Settings note

**Files:**
- Modify: `src/i18n.rs` (the new key, in id and en), `src/ui/settings_layout.rs`
  (where the Kaca fill description is shown; it is wrapped as `fill_lines`
  in `notch_card`), and the tests there.

**Produces:** The Kaca fill description gains one short sentence, shown only
when the island presents live (`s.glass_live`) and Kaca is the fill:

- Indonesian, the proposed text: "Selama Kaca aktif, notch tidak ikut di
  screenshot dan rekaman layar."
- English: "While Kaca is on, the notch stays out of screenshots and screen
  recordings."

Run them through the antislop copywriting checklist; keep them that short.

- **Tests:** the sentence appears with `glass_live` and the Glass fill;
  absent in classic or for other fills; the card height follows the wrapped
  lines.

- [ ] **Step 1:** Write the failing tests.
- [ ] **Step 2:** Run them and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Green, plus the full suite.
- [ ] **Step 5:** Commit `feat(settings): say Kaca keeps the notch out of captures`.

### After the tasks (controller)

- The final whole-branch review on the most capable model, then one fix wave.
- A live check on this PC:
  - scroll dark to light behind the notch and the panel, with frame grabs;
  - PrtScn with Kaca on and off;
  - idle CPU, closed and open, live against classic.
- Merge into `main`, run `cargo test --locked` on `main`, update the docs
  (`notch-kaca.md`, the README Kaca sentence: hidden from captures), push,
  install, clean up.
