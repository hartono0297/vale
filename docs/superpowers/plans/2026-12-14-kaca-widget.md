# Kaca for sticky notes and countdown cards: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Inside Orca, one coding worker per task (AGENTS.md, "The Orca flow").

**Goal:** A seventh paper, Kaca, for sticky notes and countdown cards. It shows
a live blur of what is behind the widget, its frost or smoke tint follows the
backdrop, and the widget stays in screenshots.

**Architecture:** `Paper::Kaca` goes into `sticky.rs`, with a fixed frost tone
wherever there is no backdrop.

- A pure module `widgets/kaca.rs` turns a measured backdrop into a `KacaLook`
  and `Tones`, using the notch's `ui/glass.rs` maths, and holds the measuring
  rules.
- `widgets/kaca_desk.rs` grabs and measures. Each host owns one.
- Both painters draw a glass fill (tint, rim, no shadow) over an optional
  classic backdrop.
- Last, Kaca windows present through a shared composition device
  (`ui/live.rs`, split into a shareable `LiveDevice`).

**Tech Stack:** Rust 2024, `windows` 0.62 (Win32 + Windows.UI.Composition),
Direct2D / DirectWrite, Windows 11 x64.

**Spec:** `docs/superpowers/specs/2026-12-14-kaca-widget-design.md` (read it
first). Background: `docs/memory/notch-kaca.md`, `docs/memory/widgets.md`,
`docs/memory/countdown-widget.md`, `docs/memory/bata-idle-power-budget.md`.

## Global Constraints

- **Paper.** The new paper is `Paper::Kaca`, name `"Kaca"`, label "Kaca" /
  "Glass". It comes last in `Paper::ALL`, after Gelap.
- **Captures.**
  - A Kaca widget never keeps `WDA_EXCLUDEFROMCAPTURE`. It sets it only around
    one grab and restores exactly the affinity it read.
  - Never touch a window whose affinity is already `WDA_EXCLUDEFROMCAPTURE`
    (Vale's recording).
- **Timers and idle.**
  - No new repeating timer.
  - Measuring runs only on triggers. The 1 s check rides the existing
    `TIMER_SYSTEM` tick.
  - With no Kaca widget shown there is no device, no grab and no work.
- **Measuring rules.**
  - The gap between "windows changed" measures is at least 2 s per widget
    (`glass_policy::MIN_GAP`).
  - A widget whose paper rect any window above it overlaps, even partly, is
    not measured. It keeps its last look.
- **Tint and contrast.**
  - The tint uses the notch's numbers: floors 0.12 smoke and 0.15 frost, cap
    0.75 (`glass::TINT_CAP`), slider 0, `glass::FLIP_GAP` 0.10, frost colour
    `glass::FROST_RGB` 0xFFFBF5.
  - Before the first measurement: smoke at 0.75.
  - Every text tone on Kaca reaches at least 4.5:1, and the accent at least
    3:1.
- **Classic and fallback.**
  - Classic blur is 20 (`GLASS_BLUR_DEFAULT`), graded by
    `glass::snapshot_grade(live, 20)`.
  - The solid fallback is used while transparency effects are off, high
    contrast is on, or battery saver is on. Then frost draws as Krem and smoke
    as Gelap.
  - A classic window with no backdrop yet also draws solid.
- **Fixed frost tone.**
  - The note list, the phone page, stack peek edges and the popover swatch
    colour use `tones(Kaca, ..)`, the fixed frost tone: fill 0xFFFBF5, the
    pastel ink set.
  - The swatch itself is drawn as a glass disc.
- **Presentation.** Non-Kaca notes and cards keep `UpdateLayeredWindow`, and
  their look does not change. The notch's Kaca does not change.
- **Tests.** Run only the focused `cargo test --locked <filter>` for what you
  touch, never the full suite.

## Review Focus

1. **Typing in a live Kaca note.** The keyboard, the caret, IME and the
   rich-text bar work exactly as on Krem. The hidden EDIT never paints, so a
   no-redirection window must not change that. Test in Task 5.
2. **Switching paper back and forth** (Krem → Kaca → Krem → Kaca) keeps the
   note's place, z-order, stack and tuck. When nothing is Kaca, the shared
   device is gone. Test in Task 5.
3. **A second monitor with another DPI, or one left of or above the primary
   (negative coordinates).** The grab rect and the per-widget extremes come
   from the right physical pixels. Test in Task 4.
4. **A grab that fails half-way** (GDI error) still puts the affinity back to
   what it read. The widget stays in screenshots. Test in Task 4.
5. **A widget covered by a window, then dragged or uncovered.**
   - While covered, it is never measured.
   - Once uncovered (the 1 s check sees the change), it is measured once.
   Test in Task 2 (rules) and Task 4 (wiring).

## Task order and dependencies

| Task | Depends on | Merge |
|---|---|---|
| 0. Spike: live backdrop on the desktop layer | none | **never merged**; the result is a gate for Task 5 |
| 1. `Paper::Kaca` with a fixed frost tone | none | yes |
| 2. Pure Kaca look, tones and measuring rules | 1 | yes |
| 3. Painting the glass fill | 2 | yes |
| 4. Measuring and classic backdrop in both hosts | 3 | yes |
| 5. Live presentation | 4, and Task 0's gate ("owner saw the live blur on the desktop layer and on an active window") | yes |

Tasks 0 and 1 run in parallel. After Task 4 the feature works fully in classic
mode.

---

### Task 0: Spike (throwaway)

**Goal:** Answer the two open questions in the spec's "Left to the builder"
before Task 5 is built:

1. Does `HostBackdropBrush` show the live blur on an `HWND_BOTTOM` window
   owned by Progman (the sticky desktop layer)?
2. Does it keep showing while that window is the active window with the
   keyboard?

**Files:** anything on the spike branch. Nothing is merged.

- [ ] **Step 1:** Add a debug-only flag `--demo-kaca-spike` (in `src/main.rs`,
  next to `--demo-countdown`). It opens two 240×200 windows, built the way
  `ui/live.rs` builds the island (`WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP |
  WS_EX_TOOLWINDOW`, `Live::new`, a rounded-rect mask with radius 10, a 30 %
  white content fill):
  - **A:** desktop layer, owned by Progman, `HWND_BOTTOM`, forced bottom in
    `WM_WINDOWPOSCHANGING` (as `widgets/host.rs` does);
  - **B:** the same, but it calls `SetForegroundWindow` on itself and holds
    the keyboard with a focused hidden EDIT.
- [ ] **Step 2:** `cargo build`. Run it on this PC and press Win+D. Grab the
  screen over both windows with a plain `BitBlt` from the screen DC. That grab
  does include DWM's backdrop. Save PNGs to the scratchpad. Record whether
  each shows the blurred wallpaper or a plain or black fill.
- [ ] **Step 3:** Report with `worker_done`:
  - the two answers, with the PNG paths;
  - the exact command for the owner to see it by hand:
    `cargo run -- --demo-kaca-spike`, then Win+D.
  Do not merge. If either answer is "no", say so plainly. The spec forbids
  switching Kaca to classic silently; the owner decides.

---

### Task 1: `Paper::Kaca` with a fixed frost tone

**Files:**
- Modify: `src/widgets/sticky.rs`
  - the `Paper` enum, `ALL` (now `[Paper; 7]`), `name`, `label_key`;
  - `pastel`: `Paper::Kaca => Some(glass::FROST_RGB)`.
- Modify: `src/i18n.rs` (next to `PaperGelap`): `PaperKaca => "Kaca",
  "Glass";`.
- Modify: `src/widgets/art.rs`: new `pub fn draw_kaca_swatch(rt:
  &ID2D1RenderTarget, brush: &ID2D1SolidColorBrush, r: Rect)`. It draws a glass
  disc: a light, cool radial fill (0xFFFFFF to 0xD6E2EE), a white 0.9 crescent
  at the top left, and a 1 dip hairline of `INK` at 0.25. That is the mockup's
  swatch.
- Modify: `src/widgets/pop.rs`. In `swatch_rect`, the gap becomes
  `(W - 2*PAD - 7*SWATCH) / 6`. The header comment says seven. Draw Kaca with
  `draw_kaca_swatch`.
- Modify: `src/widgets/countdown/pop.rs`. `swatches: [Rect; 7]`, and the step
  becomes `(inner - SWATCH) / 6.0`. Draw Kaca with `draw_kaca_swatch`.
- Check, change only if a test fails:
  - the paper menu in `src/widgets/host.rs` (`CMD_PAPER`, which loops over
    `ALL`);
  - `src/widgets/list_win.rs`;
  - `src/phone/note_page.rs`;
  - `src/widgets/styles.rs`.

**Interfaces:**
- Produces:
  - `Paper::Kaca`;
  - `Paper::ALL: [Paper; 7]`;
  - `Key::PaperKaca`;
  - `art::draw_kaca_swatch`;
  - `tones(Paper::Kaca, ..)`, which is the fixed frost tone (pastel rules over
    0xFFFBF5).

- [ ] **Step 1: Write the failing tests** in `sticky.rs`:
  - `kaca_name_round_trips`: `Paper::from_name(" kaca ") ==
    Some(Paper::Kaca)`, and `Paper::Kaca.name() == "Kaca"`.
  - `lenient_reads_kaca`: a sticky object with `"paper": "Kaca"` reads as
    `Paper::Kaca`.
  - `kaca_is_last_paper`: `Paper::ALL.len() == 7` and
    `Paper::ALL[6] == Paper::Kaca`.
  - `kaca_fixed_tone_is_frost`: `tones(Paper::Kaca, ..).fill == 0xFFFBF5` and
    `.title == INK`.

  In `host.rs` tests:
  - `paper_menu_ids_stay_below_pin`:
    `CMD_PAPER + Paper::ALL.len() - 1 < CMD_PIN`.

  In both popovers:
  - `seven_swatches_fit` (`pop.rs` and `countdown/pop.rs`). Every swatch rect
    lies inside `PAD..W-PAD`. Gaps are at least 6 dip. Rects do not overlap.
- [ ] **Step 2: Run the tests and see them fail.** Run `cargo test --locked
  widgets::sticky`. Expected: FAIL, because `Kaca` is not defined.
- [ ] **Step 3: Implement** the list under Files.
- [ ] **Step 4: Run the tests.** Run `cargo test --locked widgets::` and
  `cargo test --locked phone::note_page`. Expected: PASS.

  The existing every-paper contrast tests (`art.rs`, `countdown/paint.rs`,
  `styles.rs`, `note_page.rs`) now include Kaca's fixed tone. They must pass
  unchanged.
- [ ] **Step 5: Commit.** Message: `feat(widgets): Kaca paper with a fixed
  frost tone`.

---

### Task 2: Pure Kaca look, tones and measuring rules

**Files:**
- Create: `src/widgets/kaca.rs` (pure, no Win32), and register it in
  `src/widgets/mod.rs`.
- Modify: `src/widgets/sticky.rs`. Add `pub glass: Option<GlassFill>` to
  `Tones`. It is `None` in both arms of `tones()`.

**Interfaces:**
- Consumes:
  - `glass::{Polarity, Extremes, need, decide, tint, TINT_CAP, FROST_RGB,
    FLIP_GAP}`;
  - `glass_policy::MIN_GAP`;
  - `sticky::{Tones, Paper, INK, blend, contrast}`;
  - `theme::Palette`;
  - `Accent`.
- Produces, in `widgets::kaca`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassFill { pub tint_rgb: u32, pub tint_pct: u8, pub rim_pct: u8 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KacaLook { pub polarity: Polarity, pub tint: f32, pub worst: Option<u32> }

pub fn unmeasured() -> KacaLook;                       // Smoke, TINT_CAP, worst None
pub fn look_from(e: Extremes, smoke: u32, held: Option<Polarity>) -> KacaLook;
pub fn kaca_tones(look: &KacaLook, island: &Palette, accent: Accent) -> Tones;
pub fn is_dark(look: &KacaLook) -> bool;               // Smoke
pub fn solid_paper(p: Polarity) -> Paper;              // Frost→Krem, Smoke→Gelap

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why { Shown, MoveEnd, Settings, Display, WindowsChanged }
pub fn measure_due(why: Why, last: Option<Instant>, now: Instant, covered: bool) -> bool;
pub fn covered(paper: Rect, above: &[Rect]) -> bool;   // any overlap with positive area
```

`look_from` uses `decide(e, smoke, held)`, then `tint(p, e, smoke, false, 0)`.
`worst` comes from `glass::worst`.

`kaca_tones`:
- `fill` is the opaque colour the text is judged on: `mix(worst, tint_rgb,
  tint)`, or `tint_rgb` over black (smoke) or white (frost) when `worst` is
  `None`.
- `glass = Some(GlassFill { tint_rgb: p.tint_rgb(island.surface), tint_pct:
  round(tint*100), rim_pct: round(p.rim()*100) })`.
- `title` and `body` are `p.ink()`.
- `secondary` and `done` start as `blend(ink, fill, 0.82 / 0.74)` and are
  pulled toward the ink until they reach 4.5:1.
- `accent`: on frost the pastel rule (`blend(INK, accent.light_rgb(), 0.22)`),
  on smoke `island.accent`. Pull it toward the ink until it reaches 3:1.
- `strip` is `None`.
- `line` follows the pastel or Gelap ruling alpha, by polarity.

`measure_due`:
- `false` when `covered`;
- for `WindowsChanged`, `true` only when `last` is `None` or at least `MIN_GAP`
  ago;
- `true` for every other `Why`.

- [ ] **Step 1: Write the failing tests** in `kaca.rs`:
  - `unmeasured_is_smoke_at_cap`.
  - `kaca_text_reads_on_any_backdrop`. Backdrops: black, white, half
    (0x000000 / 0xFFFFFF), mid grey 0x808080, and saturated red 0xE03131 with
    white. Held `None`, `Some(Smoke)`, `Some(Frost)`. All six surfaces from
    `theme`. Every accent. Assert that `title`, `body`, `secondary` and `done`
    reach at least 4.5:1, and `accent` at least 3:1, against `fill` **and**
    against the tinted far extreme. The far extreme is `mix(other,
    tint_rgb, tint)`, where `other` is the extreme that is not `worst`.
  - `light_backdrop_is_frost_dark_is_smoke`. `look_from` over all-white
    (0xF8F8F8 both) gives Frost. Over all-black (0x101010 both) it gives
    Smoke.
  - `held_polarity_needs_flip_gap`. This mirrors `glass::decide`'s rule: a
    backdrop where the other polarity is cheaper by less than 0.10 keeps the
    held one.
  - `solid_paper_maps`: Frost→Krem, Smoke→Gelap.
  - `covered_widget_is_never_due`. For every `Why`, `measure_due(.., covered:
    true) == false`.
  - `windows_changed_waits_two_seconds`. A `WindowsChanged` 1.9 s after
    `last` gives `false`, at 2.0 s gives `true`. `MoveEnd` at 0.1 s gives
    `true`.
  - `covered_needs_real_overlap`. Rects that only touch at an edge are not
    covered. One pixel of overlap is covered.
- [ ] **Step 2: Run the tests and see them fail.** Run `cargo test --locked
  widgets::kaca`. Expected: FAIL, because the module is missing.
- [ ] **Step 3: Implement** as specified. Add `glass: None` to `tones()`.
- [ ] **Step 4: Run the tests.** Run `cargo test --locked widgets::kaca` and
  `cargo test --locked widgets::sticky`. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `feat(widgets): Kaca look and tones from a
  measured backdrop`.

---

### Task 3: Painting the glass fill

**Files:**
- Modify: `src/widgets/paint.rs`. Add `Scene.backdrop: Option<&'a
  KacaBackdrop>`. In `draw`, around lines 1336-1366 ("A soft shadow, then the
  paper"), branch on `t.glass`.
- Modify: `src/widgets/countdown/paint.rs`. `draw` gets `backdrop:
  Option<&KacaBackdrop>`. Around lines 163-175, make the same branch.
- Modify: `src/widgets/kaca.rs`. Add:

```rust
/// A classic-mode backdrop already cut to one window: opaque BGRA, top-down,
/// covering `dest` (dip, in the window's unrotated drawing space).
pub struct KacaBackdrop { pub w: u32, pub h: u32, pub bgra: Vec<u8>, pub dest: DipRect, pub generation: u64 }
```

**Interfaces:**
- Consumes `Tones.glass` and `GlassFill` from Task 2.
- Produces:
  - `paint::Scene.backdrop`;
  - the countdown `draw(.., backdrop)` parameter;
  - `kaca::KacaBackdrop`.
- Every existing caller passes `None`, and hosts keep compiling.

**What the glass branch draws** (`tones.glass` is `Some(g)`):
- **No drop shadow.**
- **The backdrop, if present.** Draw it into `dest`, clipped to the paper's
  rounded rect (radius `RADIUS`) through a layer with that geometry, so it
  follows the tilt transform. Cache the D2D bitmap by `generation`. Keep the
  pixels, not the D2D bitmap ([[d2d-bitmaps-vs-pixels]]).
- **The tint.** A rounded rect in `g.tint_rgb` at `g.tint_pct / 100`.
- **The rim.** A 1 dip white stroke at `g.rim_pct / 100`, inset 0.5 dip.
- Everything after the paper is drawn as today with `tones`.
- **Stack peek edges** keep their opaque fill from `tones(sheet paper)`. For a
  Kaca sheet that is the fixed frost tone, from Task 1.

- [ ] **Step 1: Write the failing tests.** These are real offscreen renders,
  in the style of the existing real-layout tests in `paint.rs`. Use a `Canvas`
  and read its pixels back.
  - `kaca_note_has_no_shadow_and_a_see_through_paper`. Draw a Kaca scene with
    tint 0.40, no backdrop, on a cleared transparent canvas. A pixel in the
    shadow band (3 dip outside the paper) has alpha 0. A pixel in the paper
    middle, away from text, has alpha about 0.40×255 (±3).
  - `kaca_backdrop_shows_through_the_tint`. Use a solid 0x3366CC backdrop
    over the window. The paper middle pixel is opaque, with colour
    `mix(0x3366CC, tint_rgb, tint)` (±3 per channel).
  - `kaca_backdrop_is_clipped_to_the_paper`. A corner pixel just outside the
    rounded corner has alpha 0 with a backdrop present.
  - `countdown_kaca_card_has_no_shadow`. The countdown painter version of the
    first test.
  - `krem_note_unchanged`. A Krem scene renders the same pixels as before the
    change. Compare against a render with `glass: None` at one sample point in
    the shadow and one in the paper.
- [ ] **Step 2: Run the tests and see them fail.** Run `cargo test --locked
  widgets::paint` and `cargo test --locked widgets::countdown::paint`.
  Expected: FAIL.
- [ ] **Step 3: Implement** the glass branch in both painters.
- [ ] **Step 4: Run the same tests.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `feat(widgets): paint Kaca as tint and rim
  over an optional backdrop`.

---

### Task 4: Measuring and classic backdrop in both hosts

After this task the feature works end to end in classic mode. Windows still
present through `UpdateLayeredWindow`, with the blurred snapshot painted in.

**Files:**
- Modify: `src/capture/win.rs`. Add `pub fn grab_region_hiding(rect: Rect,
  hide: &[HWND]) -> Option<Frozen>`, and make `grab_region(rect, hide)` call
  it with `&[hide]`. It reads each window's affinity:
  - one already at `WDA_EXCLUDEFROMCAPTURE` is left alone;
  - the others are set to `WDA_EXCLUDEFROMCAPTURE`;
  - one `DwmFlush`;
  - one grab;
  - each window is restored to exactly what it read, on every return path.
- Create: `src/widgets/kaca_desk.rs`. One per host, owned by `WidgetHost` and
  by `CountdownHost`.

```rust
pub struct KacaTarget { pub id: String, pub hwnd: HWND, pub paper_px: Rect, pub window_px: Rect, pub scale: f32, pub covered: bool }
pub struct KacaDesk { /* per id: look, last measure, backdrop; env */ }
impl KacaDesk {
    pub fn new() -> KacaDesk;
    pub fn set_fallback(&mut self, fallback: bool) -> bool;          // true if it changed
    pub fn set_live(&mut self, live: bool);                          // Task 5 sets true per window; classic until then
    pub fn measure(&mut self, why: Why, targets: &[KacaTarget], now: Instant) -> Vec<String>; // ids whose look or backdrop changed
    pub fn paint_for(&self, id: &str, island: &Palette, accent: Accent) -> (Tones, Option<&KacaBackdrop>);
    pub fn forget(&mut self, id: &str);
}
```

  `measure` works like this:
  - It keeps the targets that are `measure_due`.
  - It groups them by monitor and grabs the union of their `window_px`,
    padded by `glass::pad(20)` and clipped to the monitor, hiding all of them.
    Only Kaca windows are hidden.
  - It builds the backdrop with `glass::build_backdrop_graded(.., 20, ..,
    saturate)`, where `saturate` comes from `snapshot_grade(live, 20)`.
  - Per target, `extremes_within(paper_px)` feeds `look_from(.., held: last
    polarity)`. In classic mode it also cuts a `KacaBackdrop` to `window_px`,
    converted to dip by `scale`.
  - A failed grab keeps the old look and backdrop.
  - Dead-band (the notch's numbers). An id counts as changed only when:
    - the polarity flips;
    - the tint moves by more than 0.02;
    - the worst pixel's luminance moves by more than 0.08;
    - or, in classic mode, the backdrop was re-cut.
  - A polarity flip fades over 180 ms. The host draws the old and the new
    look and blends them with `ui/glass_fade.rs`'s integer blend on the
    FrameClock, counted in `moving()`. The flip is instant when animations are
    off.

  `paint_for` returns:
  - `tones(solid_paper(polarity))` and no backdrop, while in fallback, or in
    classic mode with no backdrop yet;
  - otherwise `kaca_tones(look)` and the backdrop (none in live mode).
- Modify: `src/widgets/host.rs` and `src/widgets/countdown/host.rs`:
  - Where tones are built (`host.rs:1934`, `countdown/host.rs:218`
    `tones_now`), Kaca goes through `desk.paint_for`, and the backdrop goes
    into the scene.
  - `dark_paper` (`host.rs:2068`, `3494`) uses `kaca::is_dark` for Kaca.
  - The places that check `== Paper::Gelap` (`pop.rs:495`, `styles.rs:1130`)
    follow the same rule wherever they draw on a live note.
  - **Triggers:**
    - `Why::Shown`: when a Kaca window is created, or its paper becomes Kaca
      (`set_paper` at `host.rs:4005`, and the card editor's result).
    - `Why::MoveEnd`: at `finish_drag` (`host.rs:4674`) and
      `countdown/host.rs` `end_drag`, and at the end of a resize, roll or
      untuck.
  - **The 1 s check:** a new `pub fn kaca_tick(&mut self, now: Instant)` on
    both hosts.
    - For each shown Kaca widget, it walks the windows above it in z-order
      (`GetWindow(GW_HWNDPREV)`). It skips invisible, cloaked
      (`DWMWA_CLOAKED`) and minimised windows.
    - From those it builds `covered`, and a signature of (hwnd, rect) for the
      ones that overlap.
    - A changed signature is `Why::WindowsChanged`.
    - The tick does nothing at all when no widget is Kaca.
  - `pub fn kaca_system_changed(&mut self, fallback: bool)` remeasures every
    target with `Why::Settings`. `pub fn kaca_display_changed(&mut self)` does
    the same with `Why::Display`.
  - On delete or unstick, call `desk.forget(id)`.
- Modify: `src/app.rs` and `src/app_widgets.rs`:
  - The `TIMER_SYSTEM` arm (`app.rs:6872`) calls both hosts' `kaca_tick`.
  - `widgets_restyle` (`app_widgets.rs:155`, already called on every
    `WM_SETTINGCHANGE`) calls `kaca_system_changed(self.glass_env.fallback())`.
    It uses only the transparency, high-contrast and saver parts:
    `capture_failed` and `live` belong to the island.
  - `reposition()` (`app.rs:11990`, `WM_DISPLAYCHANGE` / `WM_DPICHANGED`)
    calls `kaca_display_changed`.
  - The battery saver notification that sets `glass_env.saver` calls
    `kaca_system_changed` too.
- Modify: `src/widgets/demo.rs` (one Kaca note with a checklist) and
  `src/widgets/countdown/demo.rs` (one Kaca card).

**Interfaces:**
- Consumes Tasks 2 and 3.
- Produces:
  - `KacaDesk` with the API above;
  - `capture::win::grab_region_hiding`;
  - `kaca_tick`, `kaca_system_changed` and `kaca_display_changed` on both
    hosts.

- [ ] **Step 1: Write the failing tests:**
  - `capture::win`:
    - `affinity_restored_after_failed_grab`. Use the pure `must_exclude` /
      `affinity_after` helpers, extended to a list. A list with one window
      already excluded and one not: only the second is set, and both end
      exactly as read. Factor the GDI failure path so the restore runs on it,
      and test the factored restore plan.
  - `widgets::kaca_desk`. Feed `measure` a fake grab: factor the grab behind a
    `fn(Rect, &[HWND]) -> Option<Frozen>` field that tests replace.
    - `covered_target_keeps_last_look`.
    - `failed_grab_keeps_look_and_backdrop`.
    - `fallback_paints_solid_paper`. Frost gives Krem tones, smoke gives
      Gelap. No backdrop.
    - `classic_without_backdrop_paints_solid`.
    - `second_monitor_rects_map_right`. The monitor is at (-1920, -200),
      scale 1.5. A target's extremes come from its own pixels of a synthetic
      half-black, half-white grab.
    - `one_grab_per_monitor`. Two targets on one monitor make one grab call.
    - `small_change_is_not_a_change`. A re-measure whose tint moves 0.01 and
      whose polarity holds returns no id. A flip returns the id.
  - `widgets::host`, a real-window test like the existing ones:
    - `kaca_tick_is_free_without_kaca`. With no Kaca note, `kaca_tick` never
      calls the grab.
- [ ] **Step 2: Run the tests and see them fail.** Run `cargo test --locked
  widgets::kaca_desk` and `cargo test --locked capture::win`. Expected: FAIL.
- [ ] **Step 3: Implement** as above.
- [ ] **Step 4: Run the tests.** Run `cargo test --locked widgets::` and
  `cargo test --locked capture::win`. Expected: PASS.

  Then run `cargo run -- --demo-widgets reset` and `cargo run --
  --demo-countdown reset` (debug). Capture each Kaca window with a screen
  `BitBlt`, not `PrintWindow`. Check that the blur and the text show, and save
  the PNGs to the scratchpad for the report.
- [ ] **Step 5: Commit.** Message: `feat(widgets): measure Kaca backdrops and
  paint the classic blur`.

---

### Task 5: Live presentation

**Starts only after Task 0's gate is resolved "yes".** If the owner said
Kaca may stay classic on the desktop layer, the coordinator changes this task
before it starts.

**Files:**
- Modify: `src/ui/live.rs`. Split the device out:

```rust
pub struct LiveDevice { /* Gpu, Compositor, CompositionGraphicsDevice */ }
impl LiveDevice { pub fn new() -> Result<LiveDevice>; }
impl Live {
    pub fn new(hwnd: HWND, size: SIZE) -> Result<Live>;                       // unchanged behaviour: its own device
    pub fn with_device(hwnd: HWND, size: SIZE, dev: Rc<LiveDevice>) -> Result<Live>;
    pub fn set_opacity(&mut self, opacity: f32);                               // root visual only, no upload
}
```

  The island keeps calling `Live::new`. Its behaviour does not change.
- Create: `src/widgets/kaca_live.rs`:
  - `pub fn device() -> Result<Rc<LiveDevice>>`. A thread-local `Weak`
    creates it on first use. When the last `Rc` drops, the device is gone.
  - `pub fn paper_mask(size_px: (i32, i32), paper_px: Rect, radius_px: f32,
    tilt_deg: f32) -> Vec<u8>`. It renders the alpha mask of the paper shape.
  - `pub fn present_mode(kaca: bool, force_classic: bool, live_failed: bool)
    -> Mode` (`Mode::{Layered, Live}`).
- Modify: `src/widgets/host.rs` and `src/widgets/countdown/host.rs`:
  - **Window creation.** `create_window` gets a `live: bool` and adds
    `WS_EX_NOREDIRECTIONBITMAP` when it is true.
  - **Present state.** Each window keeps `present: Option<Live>`.
  - **Presenting.**
    - Draw into the `Canvas` as today.
    - In live mode, hand the canvas pixels to `Live::present`. Add a
      `Canvas::pixels(&self) -> &[u8]` accessor in `arrange_overlay.rs`.
    - Send `paper_mask` through `set_mask` when the shape key changes (size,
      roll, tilt).
    - Set the window region from pixel alpha, the way `ui/live_mask.rs` does
      for the island. Reuse its function.
    - `present_alpha` (Tembus pandang) calls `set_opacity`.
  - **Switching to or from Kaca** destroys and re-creates the window in the
    other mode. It keeps:
    - its rect and z-order (layer, pinned, lifted, under the island);
    - its stack and tuck;
    - the keyboard, if it had it.
  - **Live failures.** `DI_FORCE_CLASSIC=1`, or a failed `with_device`, makes
    the window classic. Log once to stderr: `vale: widget kaca classic
    (<reason>)`.
  - **The desk** gets `set_live(true)` for live windows. They get no
    `KacaBackdrop`, only measuring.

**Interfaces:**
- Consumes Task 4's `KacaDesk`.
- Produces `LiveDevice`, `Live::with_device`, `Live::set_opacity`, and the
  `kaca_live` functions above.

- [ ] **Step 1: Write the failing tests:**
  - `widgets::kaca_live`:
    - `one_device_for_all_windows`. Two `device()` calls return the same
      `Rc`. After both drop, a new call makes a new one: the `Weak` upgrade
      fails between.
    - `mask_is_the_paper`. At 200×168 with radius 10: the middle is 255, the
      outer corner pixel is 0, and the shadow margin is 0.
    - `present_mode_rules`. Covers the table of `present_mode`.
  - `widgets::host`, real windows:
    - `typing_in_a_live_kaca_note`. A Kaca note gets the keyboard. Typed text
      reaches the store, and the caret index moves (Review Focus 1).
    - `paper_switch_keeps_place`. Switch Krem → Kaca → Krem → Kaca. The window
      rect and the stack position are unchanged. After switching the last
      Kaca away, `kaca_live::device()` makes a fresh device (Review Focus 2).
- [ ] **Step 2: Run the tests and see them fail.** Run `cargo test --locked
  widgets::kaca_live`. Expected: FAIL.
- [ ] **Step 3: Implement** as above.
- [ ] **Step 4: Run the tests.** Run `cargo test --locked widgets::` and
  `cargo test --locked ui::live`. Expected: PASS.

  Then run `--demo-widgets` and `--demo-countdown` (debug) and press Win+D.
  Grab the screen with `BitBlt` and save PNGs of the live blur. With
  `DI_FORCE_CLASSIC=1` it must look like Task 4's PNGs. Measure the process
  private memory with 0 and with 3 Kaca widgets and put both numbers in the
  report.
- [ ] **Step 5: Commit.** Message: `feat(widgets): present Kaca widgets
  through live composition`.

---

## Hand checks for the owner (after the last merge)

Copied from the spec:
- the live blur on the desktop and Win+D;
- a pinned note over a moving window;
- the wallpaper change, and dragging across light and dark;
- PrtScn and Snipping Tool show the Kaca widgets;
- CPU and memory with 0, 1 and 10 Kaca widgets;
- battery saver and transparency off.
