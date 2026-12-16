---
tags: [plan, onboarding, setup, motion]
date: 2026-12-16
---

# Setup Vale v3 "Coba langsung" Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Inside Orca, one Orca coding worker per task (AGENTS.md, "The Orca flow").

**Goal:** Turn the setup window into a small desk with Vale's notch on it: every choice shows at once on that notch, the user tries opening the panel, and short one-shot animations answer what they did.

**Architecture:** Everything that decides stays pure and tested: `desk.rs` (geometry of the desk notch and the card), `motion.rs` (the animation timeline and what each state change starts), `layout.rs` (screens inside the floating card, hits, and the desk notch's behaviour). `window.rs` only reads the clock, paints the `Frame` that `motion` returns and routes input. A `FrameClock` runs only while `Motion::moving` is true.

**Tech Stack:** Rust 2024, Win32, Direct2D, DirectWrite (`windows` crate already in the tree). No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-16-setup-awal-v3-design.md` (read it first). Mockup: `docs/design/setup-awal-v3.html`, direction F (`#F0` to `#F5`, add `d` for dark, `r` for animations off). The shipped spec it builds on: `docs/superpowers/specs/2026-12-15-setup-awal-design.md`.

## Global Constraints

- Win32 + Direct2D + DirectWrite only. No web view, no new crate, no `Cargo.toml` change.
- Window stays 640 x 620 dip (`WIN_W`, `WIN_H`), title bar `TITLE_H` 44, placement and `effective_dpi` unchanged.
- Nothing in `src/setup/choices.rs` changes. `Event`, `WM_APP_SETUP`, `post_event`, `OpenArgs`, `open`, `close`, `first_run_due` keep their behaviour.
- Close and Esc still send `Event::Close` (the island restores the snapshot). Every choice still sends `Event::Apply` as today.
- Contrast: every text 4.5:1 on what it sits on, light and dark (`setup_colours_read_in_every_window` must stay green). Keep `primary_fill`, `tag_colors`.
- Keyboard: Tab and Shift+Tab follow the screen, Enter and Space activate (a held key acts once), arrows move inside a radio group, Esc closes, a visible focus ring on every focus stop.
- Every new string in both languages (`i18n.rs`).
- Motion is one-shot. No timer and no frame clock while nothing moves. Windows "Animation effects" off means no motion at all.
- Tests never open a window and never touch `%APPDATA%`. Workers run only the focused filters named in their task (`cargo test --locked <filter>`), never the full suite.
- Never run `cargo fmt`. Never stop or start the user's running Vale. Workers do not launch the app; the live look is checked by the owner by hand (see "Manual check").
- No em dash in code comments or copy.

## Review Focus

1. The pointer leaves the whole window (not only the notch) while the panel is open in Hover mode: the panel closes, and on step 4 it counts as a try. Pinned in Task 4 (`leaving_the_window_counts_as_leaving_the_notch`).
2. The user flips Notch and Pill (or ticks and unticks) faster than an animation lasts: the shape continues from where it is, it never jumps back. Pinned in Task 5 (`a_reversed_morph_starts_where_the_shape_is`).
3. "Animation effects" is switched off while something moves: everything jumps to its end state and the frame clock stops. Pinned in Task 3 (`turning_motion_off_stops_everything`) and wired in Task 7.
4. A re-run with Pintasan hidden, all 14 features ticked and the pill shape: the open panel has 3 rows, still clears the card, and the tiles, the counter and the summary give the same number. Pinned in Task 4 (`every_card_clears_an_open_panel`, `tiles_counter_and_summary_count_the_same_pages`).
5. A keyboard-only user on step 4 in Hover mode (which a mouse opens by hovering): Enter on the notch opens, Enter again closes, and the line says "Berhasil". Pinned in Task 4 (`step_four_confirms_a_try_in_each_mode`).

---

## File map

| File | Change | Task |
|---|---|---|
| `src/i18n.rs` | new setup keys and two format fns, changed setup values, later removal of keys no code uses | 1, 4 |
| `src/setup/desk.rs` | **new**, pure: desk notch, tiles, card and decoration geometry | 2 |
| `src/setup/motion.rs` | **new**, pure: easing, `Anim`, `Motion`, `Frame`, mascot poses (Task 3); `changes` and `Motion::frame` (Task 5) | 3, 5 |
| `src/setup/mod.rs` | `pub mod desk; pub mod motion;` and the module doc lines | 2, 3 |
| `src/setup/layout.rs` | State fields, `Hit::Notch` and `Hit::Peek`, card layout per screen, desk notch behaviour, tests | 4 |
| `src/setup/window.rs` | compile fixes only in Task 4; desk and card paint, icons, input routing (Task 6); motion, frame clock, timers, settings change (Task 7) | 4, 6, 7 |
| `src/app.rs` | `client_animations_on` becomes `pub(crate)` (one word) | 7 |

## Order and dependencies

| Task | Depends on | Can run with |
|---|---|---|
| 1 i18n copy | none | 2, 3 |
| 2 desk geometry | none | 1, 3 |
| 3 motion core | none | 1, 2 |
| 4 layout F | 1, 2 | none |
| 5 motion from state | 3, 4 | 6 |
| 6 window paint and input | 3, 4 | 5 |
| 7 window motion | 5, 6 | none |

Each task leaves the crate compiling and its filter green.

---

### Task 1: The copy (i18n)

**Files:**
- Modify: `src/i18n.rs` (the "first-run setup window" block near line 1792, `setup_feat_count` near line 1865, the `#[cfg(test)]` module)

**Interfaces:**
- Produces: keys `SetupPeek`, `SetupPanelTitle`, `SetupPanelSub`, `SetupTryHover`, `SetupTryStay`, `SetupTryClick`, `SetupTryDone`; functions `pub fn setup_vale_short(lang: Lang, style: &str, mascot: &str, n: usize) -> String` and `pub fn setup_feat_short(lang: Lang, n: usize) -> String`. Changed values of existing keys (below). No key is removed in this task (Task 4 removes the ones it stops using).

- [ ] **Step 1: Write the failing test** (in `i18n.rs`'s test module)

```rust
#[test]
fn setup_v3_copy_in_both_languages() {
    assert_eq!(setup_vale_short(Lang::Id, "Notch", "Kucing", 9), "Notch, kucing, 9 fitur, terbuka saat kursor lewat.");
    assert_eq!(setup_vale_short(Lang::En, "Notch", "Cat", 9), "Notch, cat, 9 features, opens when the pointer passes.");
    assert_eq!(setup_feat_short(Lang::Id, 9), "9 fitur");
    assert_eq!(setup_feat_short(Lang::En, 1), "1 feature");
    assert_eq!(setup_feat_short(Lang::En, 15), "15 features");
    assert_eq!(text(Lang::Id, Key::SetupPanelTitle), "Itu panelnya.");
    assert_eq!(text(Lang::Id, Key::SetupTryDone), "Berhasil. Begitu cara bukanya.");
    assert_eq!(text(Lang::En, Key::SetupTryDone), "That's it. That's how it opens.");
    assert_eq!(text(Lang::Id, Key::SetupFeaturesTitle), "Fitur di panel");
    assert_eq!(text(Lang::Id, Key::SetupDoneSub), "Notch di atas sudah memakai setelanmu.");
}
```

- [ ] **Step 2: Run it and see it fail**

Run: `cargo test --locked i18n::tests::setup_v3_copy`
Expected: compile error, `setup_vale_short` and the new keys do not exist.

- [ ] **Step 3: Add and change the strings**

New keys, `Indonesian`, `English` (the English is the owner-approved proposal from the spec):

| Key | Indonesian | English |
|---|---|---|
| `SetupPeek` | Buka panel dengan keyboard | Open the panel with the keyboard |
| `SetupPanelTitle` | Itu panelnya. | That's the panel. |
| `SetupPanelSub` | Isinya fitur yang kamu pilih. Mau pakai setelan Vale, atau atur sendiri? | It holds the features you picked. Use Vale's setup, or set it up yourself? |
| `SetupTryHover` | Coba: arahkan kursor ke notch, lalu pergi. | Try it: point at the notch, then move away. |
| `SetupTryStay` | Coba: arahkan kursor ke notch, lalu klik di luar untuk menutup. | Try it: point at the notch, then click outside to close it. |
| `SetupTryClick` | Coba: klik notch, lalu klik di luar. | Try it: click the notch, then click outside. |
| `SetupTryDone` | Berhasil. Begitu cara bukanya. | That's it. That's how it opens. |

Changed values:

| Key | Indonesian | English |
|---|---|---|
| `SetupHelloSub` | Vale tinggal di notch di atas layar. Coba arahkan kursor ke sana. | Vale lives in the notch at the top of the screen. Point at it. |
| `SetupOwnDesc` | Bentuk, maskot, fitur dan cara buka. 4 langkah. | Shape, mascot, features and how it opens. 4 steps. |
| `SetupShapeSub` | Lihat notch di atas ikut berubah. | Watch the notch above change. |
| `SetupNotchDesc` | Menempel di tepi atas layar | Hangs from the top edge |
| `SetupPillDesc` | Melayang sedikit di bawah tepi atas | Floats just below the top edge |
| `SetupMascotSub` | Pilih satu, lalu klik maskotnya di notch untuk menyapa. | Pick one, then click it on the notch to say hi. |
| `SetupFeaturesTitle` | Fitur di panel | Features on the panel |
| `SetupFeaturesSub` | Pintasan selalu ada. Panel di atas ikut berubah saat kamu mencentang. | Shortcuts is always there. The panel above changes as you tick. |
| `SetupDoneSub` | Notch di atas sudah memakai setelanmu. | The notch above now uses your setup. |

`setup_vale_short`: Indonesian `"{style}, {mascot lowercased}, {n} fitur, terbuka saat kursor lewat."`, English `"{style}, {mascot lowercased}, {n} feature(s), opens when the pointer passes."` (singular at 1, as `setup_feat_count`). Doc comment: the Vale option's line on screen 0; the caller passes Vale's own shape, mascot and page count so the defaults are never typed twice. `setup_feat_short`: `"{n} fitur"`, `"{n} feature"` / `"{n} features"`.

- [ ] **Step 4: Run it and see it pass**

Run: `cargo test --locked i18n::`
Expected: all `i18n` tests PASS.

- [ ] **Step 5: Commit**

```bash
git add src/i18n.rs
git commit -m "feat(setup): v3 copy: the try-out, the panel and the short Vale line"
```

---

### Task 2: Desk geometry (pure)

**Files:**
- Create: `src/setup/desk.rs`
- Modify: `src/setup/mod.rs` (add `pub mod desk;` and a doc line "`desk`: pure geometry of the desk, its notch and the card")

**Interfaces:**
- Consumes: `layout::{Rect, WIN_W, WIN_H, TITLE_H}` (`Rect` is `ui::geometry::Rect`: `x, y, w, h`, `right()`, `bottom()`, `contains`).
- Produces (all `pub`):
  - `const NOTCH_W: f32 = 230.0`, `NOTCH_H: f32 = 42.0`, `OPEN_W: f32 = 340.0`, `PILL_DY: f32 = 8.0`, `TILE: f32 = 36.0`, `TILE_GAP: f32 = 6.0`, `COLS: usize = 5`
  - `const CARD_SIDE: f32 = 20.0`, `CARD_BOTTOM: f32 = 14.0`, `CARD_PAD_X: f32 = 18.0`, `CARD_PAD_TOP: f32 = 16.0`, `CARD_PAD_BOTTOM: f32 = 14.0`, `CARD_R: f32 = 14.0`
  - `fn rows(pages: usize) -> usize`: `max(1, ceil(pages / 5))`
  - `fn notch_rect(pill: f32, open: f32, rows: usize) -> Rect`: centred on `WIN_W / 2`; `y = TITLE_H + PILL_DY * pill`; `w = lerp(NOTCH_W, OPEN_W, open)`; `h = NOTCH_H + open * (rows * (TILE + TILE_GAP) + 10)`. `pill` and `open` are 0 to 1, so the same function serves the hit rect at rest (0 or 1) and the painted rect mid-animation.
  - `fn notch_radii(pill: f32, open: f32, r: Rect) -> (f32, f32)`: `(top, bottom)`. Notch: top 0, bottom `lerp(16, 22, open)`. Pill: both `lerp(r.h / 2 at closed, 22, open)`, i.e. fully round closed. Mixed by `pill`.
  - `fn tile_rect(notch: Rect, i: usize) -> Rect`: column `i % 5`, row `i / 5`; `w = (notch.w - 20 - 4 * TILE_GAP) / 5`, `h = TILE`; `x = notch.x + 10 + col * (w + TILE_GAP)`, `y = notch.y + NOTCH_H + 2 + row * (TILE + TILE_GAP)`.
  - `fn mascot_rect(notch: Rect) -> Rect`: `(notch.x + 10, notch.y + 4, 34, 34)`.
  - `fn clock_rect(notch: Rect) -> Rect`: right-aligned text box, `x = notch.right() - 14 - 60`, `y = notch.y`, `w = 60`, `h = NOTCH_H`.
  - `fn arrow_rect() -> Rect`: `(WIN_W / 2 - 9, TITLE_H + 58, 18, 18)`.
  - `fn windows() -> [Rect; 2]`: the faint desk windows `(28, TITLE_H + 96, 250, 170)` and `(WIN_W - 34 - 210, TITLE_H + 120, 210, 140)`.
  - `fn card_rect(h: f32) -> Rect`: `(CARD_SIDE, WIN_H - CARD_BOTTOM - h, WIN_W - 2 * CARD_SIDE, h)`.

Tile size 36 (the mockup's lg uses 42) is a planner's call: with 42 a 3-row pill panel would reach the Done card. Recorded in the spec's "Left to the builder" (exact sizes).

- [ ] **Step 1: Write the failing tests** (in `desk.rs`)

```rust
#[test]
fn the_closed_notch_hangs_centred_from_the_desk() {
    let r = notch_rect(0.0, 0.0, 2);
    assert_eq!((r.x, r.y, r.w, r.h), (205.0, TITLE_H, 230.0, 42.0));
    assert_eq!(notch_rect(1.0, 0.0, 2).y, TITLE_H + 8.0);
    assert_eq!(notch_radii(0.0, 0.0, r), (0.0, 16.0));
    assert_eq!(notch_radii(1.0, 0.0, r), (21.0, 21.0));
}

#[test]
fn the_open_panel_grows_by_its_rows() {
    let r = notch_rect(0.0, 1.0, 2);
    assert_eq!((r.x, r.w, r.h), (150.0, 340.0, 42.0 + 2.0 * 42.0 + 10.0));
    assert_eq!(notch_rect(1.0, 1.0, 3).bottom(), TITLE_H + 8.0 + 42.0 + 3.0 * 42.0 + 10.0);
    let half = notch_rect(0.0, 0.5, 2);
    assert!(half.w > 230.0 && half.w < 340.0);
    assert_eq!([rows(0), rows(5), rows(6), rows(15)], [1, 1, 2, 3]);
}

#[test]
fn tiles_fill_five_columns_inside_the_panel() {
    let r = notch_rect(0.0, 1.0, 3);
    let tiles: Vec<Rect> = (0..15).map(|i| tile_rect(r, i)).collect();
    assert_eq!(tiles[0].y, tiles[4].y);
    assert!(tiles[5].y > tiles[4].y);
    for t in &tiles {
        assert!(t.x >= r.x && t.right() <= r.right() + 0.01 && t.bottom() <= r.bottom(), "{t:?}");
    }
}

#[test]
fn the_card_floats_above_the_bottom() {
    let c = card_rect(300.0);
    assert_eq!((c.x, c.w, c.bottom()), (20.0, 600.0, WIN_H - 14.0));
    assert!(arrow_rect().y > notch_rect(1.0, 0.0, 1).bottom());
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --locked setup::desk::`
Expected: compile error, `desk` functions missing.

- [ ] **Step 3: Implement the constants and functions listed under Interfaces**

- [ ] **Step 4: Run them and see them pass**

Run: `cargo test --locked setup::desk::`
Expected: 4 PASS.

- [ ] **Step 5: Commit**

```bash
git add src/setup/desk.rs src/setup/mod.rs
git commit -m "feat(setup): desk geometry for the notch, its panel and the card"
```

---

### Task 3: Motion core (pure)

**Files:**
- Create: `src/setup/motion.rs`
- Modify: `src/setup/mod.rs` (add `pub mod motion;` and a doc line "`motion`: pure animation timeline; `window` samples it")

**Interfaces:**
- Consumes: `crate::ui::robot::{Expr, Pose, bounce_offset, hop_offset, wave_swing, flush_amount, flap_angle, BOUNCE_MS, BOUNCES, HOP_MS, WAVE_MS, FLUSH_MS, FLAP_MS}`, `crate::theme::Mascot`, `crate::model::Page`.
- Produces (all `pub`):
  - Timings in ms, from the spec's Motion table: `CARD_MS = 220`, `CARD_SLIDE: f32 = 12.0`, `MORPH_MS = 220`, `OPEN_MS = 220`, `TILES_DELAY_MS = 80`, `TILES_MS = 160`, `POP_MS = 220`, `COUNT_MS = 160`, `HAPPY_MS = 1400`, `ARROW_DELAY_MS = 600`, `ARROW_MS = 1000`, `ARROW_PX: f32 = 6.0`, `TRY_MS = 160` (all `u64` except the two `f32`).
  - `enum Anim { Card, Morph { from: f32 }, Open { from: f32 }, Pop(Page), Count { from: usize }, Greet(Mascot), React(Mascot), Arrow, Try }` (`Clone, Copy, Debug, PartialEq`).
  - `fn duration(a: Anim) -> Duration`: Card, Morph, Open (`OPEN_MS.max(TILES_DELAY_MS + TILES_MS)`), Pop, Count, Try as named; `Greet(Cat)` = `BOUNCE_MS * BOUNCES`; `Greet(other)` = `WAVE_MS`; `React(Cat)` = `BOUNCE_MS * BOUNCES`, `React(Falk)` = `HOP_MS`, `React(Octopus)` = `FLUSH_MS`, `React(Corgi)` = `FLAP_MS`; `Arrow` = `ARROW_DELAY_MS + ARROW_MS`.
  - `fn ease(t: f32) -> f32`: ease-out cubic `1 - (1 - t)^3`, `t` clamped to 0..1 (stands in for the mockup's `cubic-bezier(.3,.7,.2,1)`).
  - `fn pop(t: f32) -> f32`: scale 0.3 at 0, 1 at 1, a small overshoot (back-out, peak between 1.0 and 1.15).
  - `fn arrow_dy(elapsed: Duration) -> f32`: 0 before `ARROW_DELAY_MS`; then two nudges, each up `ARROW_PX` and back over `ARROW_MS / 2` (`-ARROW_PX * sin(pi * t)` per half, negative is up); 0 after.
  - `fn greet_pose(m: Mascot, elapsed: Duration) -> (Expr, Pose)`: Cat `(Expr::Happy, Pose { bounce_px: bounce_offset(e), .. })`; others `(Expr::Wave, Pose { waving: true, wave: wave_swing(e).unwrap_or(0.0), .. })`.
  - `fn react_pose(m: Mascot, elapsed: Duration) -> Pose`: Cat `bounce_px = bounce_offset`, Falk `hop_px = hop_offset`, Octopus `flush = flush_amount`, Corgi `ear_flap = flap_angle`.
  - `struct Frame { pub pill: f32, pub open: f32, pub tiles_alpha: f32, pub pops: Vec<(Page, f32)>, pub card_dy: f32, pub card_alpha: f32, pub count: Option<(usize, f32)>, pub arrow_dy: f32, pub try_alpha: f32, pub expr: Expr, pub pose: Pose }` (`Clone, Debug, PartialEq`). `count` is `(previous number, roll progress 0..1)`.
  - `fn Frame::still(pill: f32, open: f32, expr: Expr) -> Frame`: everything at rest (`tiles_alpha = open`, `card_alpha = 1`, `try_alpha = 1`, others 0, empty, `None`, `Pose::default()`).
  - `struct Motion { on: bool, running: Vec<(Anim, Instant)>, happy_until: Option<Instant> }` with:
    - `fn new(on: bool) -> Motion`, `fn on(&self) -> bool`
    - `fn set_on(&mut self, on: bool)`: off drops every running animation (the happy face stays).
    - `fn start(&mut self, a: Anim, now: Instant)`: a running animation of the same kind (same variant; `Pop` per page) is replaced. `React(_)` and `Greet(Mascot::Cat)` set `happy_until = now + HAPPY_MS`. When off, nothing is added to `running`, but `React(_)` still sets `happy_until` (the spec: the face still changes with animations off; the greeting does not).
    - `fn moving(&self, now: Instant) -> bool`: any running animation younger than its `duration`. The happy hold does not count.
    - `fn prune(&mut self, now: Instant)`: drops finished animations and an expired `happy_until`.
    - `fn happy(&self, now: Instant) -> bool`
    - `fn face_revert_in(&self, now: Instant) -> Option<Duration>`: time left on the happy hold, for the window's one-shot timer.

- [ ] **Step 1: Write the failing tests** (in `motion.rs`)

```rust
fn ms(n: u64) -> Duration { Duration::from_millis(n) }

#[test]
fn curves_start_and_end_where_they_should() {
    assert_eq!((ease(0.0), ease(1.0)), (0.0, 1.0));
    assert!(ease(0.5) > 0.5);
    let samples: Vec<f32> = (0..=100).map(|i| ease(i as f32 / 100.0)).collect();
    assert!(samples.windows(2).all(|w| w[1] >= w[0]));
    assert!((pop(0.0) - 0.3).abs() < 1e-4 && (pop(1.0) - 1.0).abs() < 1e-4);
    let peak = (0..=100).map(|i| pop(i as f32 / 100.0)).fold(0.0, f32::max);
    assert!(peak > 1.0 && peak < 1.15, "{peak}");
}

#[test]
fn an_animation_moves_for_its_duration_then_stops() {
    let t0 = Instant::now();
    let mut m = Motion::new(true);
    m.start(Anim::Card, t0);
    assert!(m.moving(t0 + ms(100)));
    assert!(!m.moving(t0 + ms(CARD_MS)));
    m.start(Anim::Card, t0 + ms(100));
    assert_eq!(m.running.len(), 1);
    assert!(m.moving(t0 + ms(300)));
    m.start(Anim::Arrow, t0);
    assert!(m.moving(t0 + ms(1500)) && !m.moving(t0 + ms(1600)));
}

#[test]
fn turning_motion_off_stops_everything() {
    let t0 = Instant::now();
    let mut m = Motion::new(true);
    m.start(Anim::Open { from: 0.0 }, t0);
    m.set_on(false);
    assert!(!m.moving(t0));
    let mut off = Motion::new(false);
    off.start(Anim::Card, t0);
    off.start(Anim::React(Mascot::Corgi), t0);
    assert!(!off.moving(t0));
    assert!(off.happy(t0 + ms(1399)) && !off.happy(t0 + ms(HAPPY_MS)));
    assert_eq!(off.face_revert_in(t0), Some(ms(HAPPY_MS)));
}

#[test]
fn the_mascots_greet_and_react_with_the_islands_moves() {
    let e = ms(100);
    let (expr, pose) = greet_pose(Mascot::Cat, e);
    assert_eq!((expr, pose.bounce_px), (Expr::Happy, bounce_offset(e)));
    let (expr, pose) = greet_pose(Mascot::Falk, e);
    assert_eq!((expr, pose.waving, pose.wave), (Expr::Wave, true, wave_swing(e).unwrap()));
    assert_eq!(react_pose(Mascot::Falk, e).hop_px, hop_offset(e));
    assert_eq!(react_pose(Mascot::Octopus, e).flush, flush_amount(e));
    assert_eq!(react_pose(Mascot::Corgi, e).ear_flap, flap_angle(e));
    assert_eq!(duration(Anim::React(Mascot::Cat)), ms(BOUNCE_MS * BOUNCES));
}

#[test]
fn the_arrow_waits_then_nudges_twice() {
    assert_eq!(arrow_dy(ms(0)), 0.0);
    assert_eq!(arrow_dy(ms(ARROW_DELAY_MS - 1)), 0.0);
    assert!((arrow_dy(ms(ARROW_DELAY_MS + ARROW_MS / 4)) + ARROW_PX).abs() < 0.01);
    assert!(arrow_dy(ms(ARROW_DELAY_MS + 3 * ARROW_MS / 4)) < -5.9);
    assert_eq!(arrow_dy(ms(ARROW_DELAY_MS + ARROW_MS)), 0.0);
}

#[test]
fn a_still_frame_is_at_rest() {
    let f = Frame::still(1.0, 0.0, Expr::Idle);
    assert_eq!((f.pill, f.open, f.tiles_alpha, f.card_alpha, f.card_dy, f.try_alpha, f.arrow_dy), (1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0));
    assert!(f.pops.is_empty() && f.count.is_none());
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --locked setup::motion::`
Expected: compile error, `motion` items missing.

- [ ] **Step 3: Implement the items listed under Interfaces**

- [ ] **Step 4: Run them and see them pass**

Run: `cargo test --locked setup::motion::`
Expected: 6 PASS.

- [ ] **Step 5: Commit**

```bash
git add src/setup/motion.rs src/setup/mod.rs
git commit -m "feat(setup): a pure one-shot animation timeline for the setup window"
```

---

### Task 4: Layout F: the card, the desk notch's behaviour

The biggest task. Replace the per-screen full-window layout with the desk-and-card layout, in place (the end state has only the new layout).

**Files:**
- Modify: `src/setup/layout.rs` (State, Hit, Layout, Builder screens, `click`, `key`, new `hover`, `release`, `desk_mode`, tests)
- Modify: `src/i18n.rs`: remove the keys no code uses after this task: `SetupValeDesc`, `SetupStepOf`, `SetupOften`, `SetupMore`, `SetupOpenSub`, and the 14 `SetupFeat*` keys (check each with a grep first; keep any still used elsewhere).
- Modify: `src/setup/window.rs`, compile fixes only: `radius()` arms for `Hit::Notch` (16) and `Hit::Peek` (6); `hit()` arm drawing nothing for both; drop the `l.panel` fill (the field goes); `footer_numbers` and `the_real_font_keeps_the_footer_clear` rewritten to the card (below). No other window change: the new look comes in Task 6.

**Interfaces:**
- Consumes: Task 1 keys and `i18n::{setup_vale_short, setup_feat_short, setup_feat_count}`; Task 2 `desk::{notch_rect, rows, card_rect, arrow_rect, CARD_PAD_X, CARD_PAD_TOP, CARD_PAD_BOTTOM}`; `choices::{Choices, pages_for, OFTEN, MORE, Step}`.
- Produces (later tasks rely on these exact names):
  - `State` gains `pub tried: bool` (screen 0's try is done; stays until the window closes), `pub open: bool` (the desk notch's panel is open), `pub intro: bool` (the open panel came from the introduction), `pub try_ok: bool` (step 4's try succeeded), `pub pokes: u8` (wrapping count of "say hi again" clicks on screen 2). `State::new` sets all to `false` / `0`, except `open = screen == Screen::Features`.
  - `Hit::Notch` (the desk notch, a focus stop on Welcome, Mascot, Open, Done) and `Hit::Peek` (the "Buka panel dengan keyboard" link on Welcome before the try).
  - `Layout` loses `panel`, gains `pub card: Rect`, `pub notch: Rect` (the desk notch at rest: `desk::notch_rect(style is Pill as 0/1, open as 0/1, rows(visible pages))`), `pub arrow: Option<Rect>` (Welcome before the try), `pub chips: Vec<Rect>` (Done summary chips), `pub count: Option<Text>` (step 3 counter, kept out of `texts`), `pub try_line: Option<Text>` (step 4, kept out of `texts`). `badges` (tip badges) and `dots` stay.
  - `pub fn desk_mode(s: &State) -> Option<OpenMode>`: `Some(s.choices.open_mode)` on Welcome after the try, Open and Done; `None` elsewhere.
  - `pub fn visible(s: &State) -> Vec<Page>`: `pages_for(&s.pages, &s.choices.ticked).visible()`; the one list for tiles, counter and summary.
  - `pub fn hover(s: &State, to: Option<Hit>) -> State`: sets `hover`, and applies the desk notch's enter and leave rules (below) when `to` and the old `hover` differ on `Hit::Notch`.
  - `pub fn release(s: &State, l: &Layout, pressed: Option<Hit>, x: f32, y: f32) -> (State, Vec<Event>)`: `pressed` equal to the hit at `(x, y)` is a `click`; no pressed hit and no hit at `(x, y)`, below `TITLE_H` and outside `l.card` is a click outside (below); anything else changes nothing but `pressed = None`.
  - `click`, `key`, `hit_at`, `tips`, `selected`, `layout` keep their signatures.

**The desk notch's rules** (the spec's table; `mode = desk_mode(s)`):

| Event | Effect |
|---|---|
| enter (hover to `Notch`) | Welcome and not `tried`: `open, intro, tried = true`. Else `mode` is Hover or HoverStay: `open = true`. |
| leave (hover from `Notch`) | `open` and (`intro` or `mode == Hover`): `open = false`, `intro = false`, and on Open `try_ok = true`. |
| `click(Notch)` | Welcome and not `tried`: as enter. Mascot with a mascot: `pokes += 1`. `mode == Click` and closed: `open = true`. Else nothing. |
| Enter or Space on `Notch` | Welcome and not `tried`: as enter. Mascot: `pokes += 1`. `mode` is some: toggle `open`; a close on Open sets `try_ok`. |
| click outside | `open` and (`intro` or `mode` is HoverStay or Click): close as on leave. |
| `click(Peek)` | as enter on Welcome. |
| screen changes | `open = (new screen == Features)`, `intro = false`, `try_ok = false`. `tried` stays. |
| `click(Open(mode))` | as today, plus `open = false`, `try_ok = false`. |

A panel the introduction opened closes on leave or a click outside whatever the mode (the spec: "Leaving the notch closes the panel again"); from then on screen 0 follows the mode. (Planner's call, written into the plan because the spec's table does not cover a re-run user whose mode is Click.)

**The card per screen** (left aligned; `CARD_PAD_X` inside; height from content, placed by `desk::card_rect(h)`; head = title 22 px bold, the four step dots at the head's right on steps 1-4, sub 14 px `Ink::Sec`):

| Screen | Content, top to bottom | Hits in Tab order after the title bar |
|---|---|---|
| Welcome, not tried | `SetupHello`, `SetupHelloSub`, link `SetupPeek` (as `SkipRest` looks: `Ink::Sec`, no fill) | `Notch`, `Peek` |
| Welcome, tried | `SetupPanelTitle`, `SetupPanelSub`, two options side by side: Vale (title, `SetupRecommended` tag, `setup_vale_short(lang, style name of Choices::vale(), mascot name of Choices::vale(), visible pages of Choices::vale() on s.pages)`), Own (`SetupOwnTitle`, `SetupOwnDesc`) | `Notch`, `Vale`, `Own` |
| Shape | head, two options side by side (picture icon, name, desc) | `Shape(Notch)`, `Shape(Pill)`, footer |
| Mascot | head, five tiles (face icon 44, name) | `Notch`, five `Mascot`, footer |
| Features | head, 14 feature chips in 4 columns (`OFTEN` then `MORE`), chip 36 high, 6 apart, name 13 px, checkbox 16 at the chip's right (in `icons`); `count` = `setup_feat_short(lang, visible.len())`, `Ink::Tag` | 14 `Feature`, footer |
| Open | head (no sub), three options side by side (name 15 bold, desc 13 `Ink::Sec`); `try_line` = `SetupTry{Hover,Stay,Click}` in `Ink::Sec`, or when `try_ok` `SetupTryDone` in `Ink::Tag` bold, its text starting 22 dip in for the check mark | `Notch`, three `Open`, footer |
| Done | `SetupDoneTitle`, `SetupDoneSub`, five summary chips (label 13 `Ink::Sec` + value 13 bold, `setup_feat_count` for features), wrapping to at most two lines; then `tips(s)` with 22 dip badges and 13 px text | `Notch`, `Change`, `Start` |

Footer inside the card, buttons 40 high: steps 1-4 `Back` and `SkipRest` at the left, `Next` at the right, the counter (step 3) right of `SkipRest` and left of `Next`; Done `Change` left, `Start` right. Tab order left to right. Remove `FOOT_H` and `FOOT_Y` if nothing uses them after the change.

- [ ] **Step 1: Rewrite the tests first.** Keep and adapt: `welcome_offers_vale_first_then_own` (on a tried Welcome: `Lang(Id)`, `Lang(En)`, `Close`, `Notch`, `Vale`, `Own`, and Vale left of Own), `vale_goes_to_done_and_applies`, `own_walks_the_four_steps`, `skip_rest_keeps_earlier_choices`, `the_recommended_tag_clears_its_bold_title` (on a tried Welcome), `the_language_labels_and_the_tag_use_their_inks`, `a_hovered_or_chosen_tile_draws_its_description_in_text_ink` (drop the Features part: chips have no description), `the_active_language_is_not_sent_again`, `features_fit_without_scrolling` (14 chips inside the card), `tab_follows_the_screen_and_esc_closes` (first focus stops: `Lang(Id)`, `Lang(En)`, `Close`, `Notch`, `Peek`), `a_held_key_acts_once`, `the_summary_counts_the_pages_the_panel_will_show`, `arrows_move_within_the_mascot_group`, `tips_follow_open_mode_and_first_run`. Replace `every_hit_is_inside_the_window`, `body_fits` and `every_screen_fits_a_wider_font` with the card checks below. Add:

```rust
fn tried(screen: Screen) -> State { State { tried: true, ..state(screen) } }
fn in_card(l: &Layout, r: Rect) -> bool { r.x >= l.card.x && r.y >= l.card.y && r.right() <= l.card.right() && r.bottom() <= l.card.bottom() }
/// A point on the desk: below the title bar, outside the card and the notch.
fn desk_point(l: &Layout) -> (f32, f32) { (8.0, l.card.y - 8.0) }

#[test]
fn welcome_asks_to_try_the_notch_first() {
    let s = state(Screen::Welcome);
    let l = lay(&s);
    assert_eq!(hits(&s), vec![Hit::Lang(Lang::Id), Hit::Lang(Lang::En), Hit::Close, Hit::Notch, Hit::Peek]);
    assert!(l.arrow.is_some());
    assert_eq!(rect(&l, Hit::Notch), l.notch);
}

#[test]
fn pointing_at_the_notch_opens_it_and_moves_the_card_on() {
    let s = hover(&state(Screen::Welcome), Some(Hit::Notch));
    assert!(s.open && s.intro && s.tried);
    assert!(hits(&s).contains(&Hit::Vale) && lay(&s).arrow.is_none());
    let s = hover(&s, None);
    assert!(!s.open && s.tried);
}

#[test]
fn the_keyboard_opens_the_notch_too() {
    let (s, events) = click(&state(Screen::Welcome), Hit::Peek);
    assert!(s.open && s.tried && events.is_empty());
    let f = State { focus: Some(Hit::Notch), ..state(Screen::Welcome) };
    let (s, _) = key(&f, &lay(&f), VK_RETURN.0, false, false);
    assert!(s.open && s.tried);
}

#[test]
fn coming_back_to_welcome_skips_the_try() {
    let s = click(&tried(Screen::Welcome), Hit::Own).0;
    let back = click(&s, Hit::Back).0;
    assert_eq!(back.screen, Screen::Welcome);
    assert!(back.tried && hits(&back).contains(&Hit::Vale));
    let en = click(&back, Hit::Lang(Lang::En)).0;
    assert!(en.tried);
    let before = click(&state(Screen::Welcome), Hit::Lang(Lang::En)).0;
    assert!(!before.tried && hits(&before).contains(&Hit::Peek));
}

#[test]
fn the_desk_notch_follows_the_open_mode() {
    for mode in [OpenMode::Hover, OpenMode::HoverStay, OpenMode::Click] {
        let mut s = state(Screen::Done);
        s.choices.open_mode = mode;
        let l = lay(&s);
        let (dx, dy) = desk_point(&l);
        let entered = hover(&s, Some(Hit::Notch));
        assert_eq!(entered.open, mode != OpenMode::Click, "{mode:?}");
        let left = hover(&entered, None);
        assert_eq!(left.open, mode == OpenMode::HoverStay, "{mode:?}");
        let clicked = click(&entered, Hit::Notch).0;
        assert!(clicked.open, "{mode:?}");
        let outside = release(&clicked, &lay(&clicked), None, dx, dy).0;
        assert_eq!(outside.open, mode == OpenMode::Hover && clicked.open, "{mode:?}");
    }
}

#[test]
fn the_card_is_not_outside() {
    let mut s = state(Screen::Done);
    s.choices.open_mode = OpenMode::HoverStay;
    let s = hover(&s, Some(Hit::Notch));
    let l = lay(&s);
    let inside_card = (l.card.x + 4.0, l.card.y + 4.0);
    assert!(hit_at(&l, inside_card.0, inside_card.1).is_none());
    assert!(release(&s, &l, None, inside_card.0, inside_card.1).0.open);
}

#[test]
fn step_four_confirms_a_try_in_each_mode() {
    let at = |mode| { let mut s = state(Screen::Open); s.choices.open_mode = mode; s };
    let s = hover(&hover(&at(OpenMode::Hover), Some(Hit::Notch)), None);
    assert!(s.try_ok);
    let s = hover(&at(OpenMode::HoverStay), Some(Hit::Notch));
    let (dx, dy) = desk_point(&lay(&s));
    assert!(release(&s, &lay(&s), None, dx, dy).0.try_ok);
    let s = click(&at(OpenMode::Click), Hit::Notch).0;
    assert!(s.open && release(&s, &lay(&s), None, dx, dy).0.try_ok);
    let k = State { focus: Some(Hit::Notch), ..at(OpenMode::Hover) };
    let once = key(&k, &lay(&k), VK_RETURN.0, false, false).0;
    assert!(once.open && !once.try_ok);
    let twice = key(&once, &lay(&once), VK_RETURN.0, false, false).0;
    assert!(!twice.open && twice.try_ok);
    let (picked, _) = click(&twice, Hit::Open(OpenMode::Click));
    assert!(!picked.try_ok && !picked.open);
    assert_eq!(click(&at(OpenMode::Hover), Hit::Next).0.screen, Screen::Done);
}

#[test]
fn leaving_the_window_counts_as_leaving_the_notch() {
    let s = hover(&state(Screen::Open), Some(Hit::Notch));
    let gone = hover(&s, None);
    assert!(!gone.open && gone.try_ok);
}

#[test]
fn the_try_line_names_the_mode_then_confirms() {
    let s = state(Screen::Open);
    assert_eq!(lay(&s).try_line.unwrap().text, text(Lang::Id, Key::SetupTryHover));
    let ok = State { try_ok: true, ..s };
    let line = lay(&ok).try_line.unwrap();
    assert_eq!((line.text.as_str(), line.ink), (text(Lang::Id, Key::SetupTryDone), Ink::Tag));
}

#[test]
fn features_keep_the_panel_open_and_ignore_the_pointer() {
    let s = click(&state(Screen::Mascot), Hit::Next).0;
    assert!(s.open);
    assert!(!hits(&s).contains(&Hit::Notch));
    assert!(!click(&s, Hit::Next).0.open);
    assert!(!hits(&state(Screen::Shape)).contains(&Hit::Notch));
}

#[test]
fn clicking_the_notch_on_the_mascot_step_says_hi() {
    let s = state(Screen::Mascot);
    assert_eq!(click(&s, Hit::Notch).0.pokes, 1);
    let none = click(&s, Hit::Mascot(None)).0;
    assert_eq!(click(&none, Hit::Notch).0.pokes, 0);
}

#[test]
fn tiles_counter_and_summary_count_the_same_pages() {
    // Pintasan hidden in the saved pages, every feature ticked: 15 pages.
    let mut saved = PanelPages::fresh().to_saved();
    saved.iter_mut().find(|e| e.page == crate::pages::page_name(Page::Shortcuts)).unwrap().on = false;
    let pages = PanelPages::from_saved(&saved);
    let all: Vec<Page> = super::super::choices::pickable().collect();
    let s = State { pages, choices: Choices { ticked: all, ..Choices::vale() }, ..state(Screen::Features) };
    let n = visible(&s).len();
    assert_eq!(lay(&s).count.unwrap().text, i18n::setup_feat_short(Lang::Id, n));
    assert_eq!(lay(&s).notch, crate::setup::desk::notch_rect(0.0, 1.0, crate::setup::desk::rows(n)));
    let done = State { screen: Screen::Done, ..s };
    let want = i18n::setup_feat_count(Lang::Id, n);
    assert!(lay(&done).texts.iter().any(|t| t.text == want));
}

#[test]
fn the_vale_option_names_vales_own_defaults() {
    let mut s = tried(Screen::Welcome);
    s.choices = Choices { style: Style::Pill, mascot: None, ..Choices::vale() };
    let vale = Choices::vale();
    let n = visible(&State { choices: vale.clone(), ..s.clone() }).len();
    let want = i18n::setup_vale_short(Lang::Id, text(Lang::Id, Key::StyleNotch), text(Lang::Id, Key::MascotCat), n);
    assert!(lay(&s).texts.iter().any(|t| t.text == want), "{:?}", lay(&s).texts);
}

/// Both languages, a first run (four tips), 15 pages, the pill, a narrow and
/// a wide font: every card sits 14 dip above the bottom, holds all its hits
/// and texts, and stays clear of the panel open above it.
#[test]
fn every_card_clears_an_open_panel() {
    let wide = |t: &str, size: f32, bold: bool| measure(t, size, bold) / 0.55 * 0.7;
    let fonts: [&dyn Fn(&str, f32, bool) -> f32; 2] = [&measure, &wide];
    let all: Vec<Page> = super::super::choices::pickable().collect();
    for screen in SCREENS {
        for lang in [Lang::Id, Lang::En] {
            for m in fonts {
                let mut s = State { lang, tried: true, ..state(screen) };
                s.choices = Choices { style: Style::Pill, ticked: all.clone(), ..Choices::vale() };
                let l = layout(&s, m);
                let what = format!("{screen:?} {lang:?}");
                assert_eq!(l.card.bottom(), WIN_H - 14.0, "{what}");
                let open = crate::setup::desk::notch_rect(1.0, 1.0, crate::setup::desk::rows(visible(&s).len()));
                assert!(l.card.y >= open.bottom() + 8.0, "{what}: card {} panel {}", l.card.y, open.bottom());
                for (hit, r) in l.hits.iter().filter(|(h, _)| !matches!(h, Hit::Lang(_) | Hit::Close | Hit::Notch)) {
                    assert!(in_card(&l, *r), "{what} {hit:?} {r:?}");
                }
                for t in l.texts.iter().filter(|t| t.rect.y >= TITLE_H) {
                    assert!(in_card(&l, t.rect), "{what} {:?} {:?}", t.text, t.rect);
                }
            }
        }
    }
}

#[test]
fn no_two_hits_overlap() {
    for screen in SCREENS {
        for lang in [Lang::Id, Lang::En] {
            for s in [State { lang, ..state(screen) }, State { lang, ..tried(screen) }] {
                let l = lay(&s);
                for (i, (a, ra)) in l.hits.iter().enumerate() {
                    for (b, rb) in &l.hits[i + 1..] {
                        let apart = ra.right() <= rb.x || rb.right() <= ra.x || ra.bottom() <= rb.y || rb.bottom() <= ra.y;
                        assert!(apart, "{screen:?} {lang:?} {a:?} overlaps {b:?}");
                    }
                }
                if let Some(c) = &l.count {
                    let next = rect(&l, Hit::Next);
                    let skip = rect(&l, Hit::SkipRest);
                    assert!(c.rect.x >= skip.right() && c.rect.right() <= next.x, "{lang:?} counter {:?}", c.rect);
                }
            }
        }
    }
}
```

Window test rewrite (in `window.rs`, still DirectWrite only): `footer_numbers` becomes `card_numbers(fonts) -> Vec<(Screen, Lang, f32 /*card top*/, f32 /*open panel bottom*/, f32 /*widest text over its box*/)>` over every screen, both languages, tried, pill, all features ticked, first run; `the_real_font_keeps_the_footer_clear` becomes `the_real_font_fits_every_card`: `card_top >= panel_bottom + 8` and `over <= 0.5` for `UiFont::Sans` and `UiFont::Mono`. `run_demo` prints these numbers instead of the footer ones.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --locked setup::layout::`
Expected: compile errors for the new names, then failures.

- [ ] **Step 3: Implement State, Hit, Layout, the screens, the rules and the window compile fixes as specified above.** Feature chips: if the real-font test reports a cut name, drop the chip text to 12 px before anything else. If the Done card misses the open panel by a few dip (`every_card_clears_an_open_panel` or the real-font check, most likely with the wide or the Mono font in English), tighten in this order: the gap between tips 6 to 4, the gap under the sub 10 to 6, summary chips 30 to 28 high. Never drop a tip and never shrink the panel tiles below 36.

- [ ] **Step 4: Run them and see them pass**

Run: `cargo test --locked setup::layout::` then `cargo test --locked setup::window::` then `cargo test --locked i18n::`
Expected: all PASS (window tests include the contrast test and the real-font card test).

- [ ] **Step 5: Commit**

```bash
git add src/setup/layout.rs src/setup/window.rs src/i18n.rs
git commit -m "feat(setup): the desk-and-card layout and the desk notch's try-out rules"
```

---

### Task 5: Motion from state changes (pure)

**Files:**
- Modify: `src/setup/motion.rs`

**Interfaces:**
- Consumes: Task 3 items; Task 4 `State` (with `tried`, `open`, `try_ok`, `pokes`), `layout::{Screen, visible}`, `config::Style`.
- Produces:
  - `pub fn changes(old: Option<&State>, new: &State, cur: &Frame) -> Vec<Anim>`, where `old = None` means the window just opened and `cur` is the frame showing at that instant (`Motion::frame(old, now)`).
  - `impl Motion { pub fn frame(&self, s: &State, now: Instant) -> Frame }`.

`changes` rules (one `Anim` each; `m` is `new.choices.mascot`, skipped when `None`):

| Condition | Anim |
|---|---|
| `old` is None, or the screen changed, and new is Welcome not `tried` | `Greet(m)`, `Arrow` |
| `old` is None or the screen changed, and new is Done | `React(m)` |
| `old` is Some and (screen changed, or `tried` changed on Welcome) | `Card` |
| style changed | `Morph { from: cur.pill }` |
| `open` changed | `Open { from: cur.open }` |
| new is open and a visible page is new (not in old's `visible`) | `Pop(page)` per page |
| on Features, the visible count changed | `Count { from: old count }` |
| on Mascot, the mascot changed to `Some` | `React(m)` |
| `pokes` changed | `React(m)` |
| on Open, `try_ok` or the open mode changed | `Try` |

`frame` (targets from `s`; `e` = elapsed of that running animation; at rest every value is `Frame::still`'s):

- `pill`: target 1 for Pill, else 0; under `Morph { from }`: `from + (target - from) * ease(e / MORPH_MS)`.
- `open`: target `s.open` as 0/1; under `Open { from }` the same interpolation over `OPEN_MS`. `tiles_alpha`: opening, 0 until `TILES_DELAY_MS`, then `(e - delay) / TILES_MS`; closing, equal to `open`; at rest, the target.
- `pops`: `(page, pop(e / POP_MS))` per running `Pop`.
- `card_dy = CARD_SLIDE * (1 - ease(t))`, `card_alpha = ease(t)` under `Card`.
- `count = Some((from, e / COUNT_MS))` under `Count`.
- `arrow_dy = arrow_dy(e)` under `Arrow`.
- `try_alpha = e / TRY_MS` under `Try`.
- `expr, pose`: under `Greet(m)` `greet_pose(m, e)`; under `React(m)` `(Expr::Happy, react_pose(m, e))`; else `Expr::Happy` while `happy(now)`, else `Expr::Idle`, `Pose::default()`.
- With motion off, `running` is empty, so `frame` is the still frame (plus the happy face).

- [ ] **Step 1: Write the failing tests**

```rust
use crate::setup::layout::{Hit, Screen, State, click, hover};
fn st(screen: Screen) -> State { State::new(screen, Choices::vale(), PanelPages::fresh(), Lang::Id, true) }

#[test]
fn opening_on_welcome_greets_and_points_up() {
    let s = st(Screen::Welcome);
    let a = changes(None, &s, &Frame::still(0.0, 0.0, Expr::Idle));
    assert!(a.contains(&Anim::Greet(Mascot::Cat)) && a.contains(&Anim::Arrow), "{a:?}");
}

#[test]
fn each_change_starts_its_own_animation() {
    let still = Frame::still(0.0, 0.0, Expr::Idle);
    let shape = st(Screen::Shape);
    let pill = click(&shape, Hit::Shape(Style::Pill)).0;
    assert_eq!(changes(Some(&shape), &pill, &still), vec![Anim::Morph { from: 0.0 }]);
    let feats = State { open: true, ..st(Screen::Features) };
    let ticked = click(&feats, Hit::Feature(Page::Mixer)).0;
    let a = changes(Some(&feats), &ticked, &Frame::still(0.0, 1.0, Expr::Idle));
    assert!(a.contains(&Anim::Pop(Page::Mixer)) && a.contains(&Anim::Count { from: 9 }), "{a:?}");
    let back = changes(Some(&ticked), &feats, &Frame::still(0.0, 1.0, Expr::Idle));
    assert!(!back.iter().any(|x| matches!(x, Anim::Pop(_))), "{back:?}");
    let falk = click(&st(Screen::Mascot), Hit::Mascot(Some(Mascot::Falk))).0;
    assert!(changes(Some(&st(Screen::Mascot)), &falk, &still).contains(&Anim::React(Mascot::Falk)));
    let none = click(&st(Screen::Mascot), Hit::Mascot(None)).0;
    assert!(changes(Some(&st(Screen::Mascot)), &none, &still).is_empty());
    let open = st(Screen::Open);
    let tried = hover(&hover(&open, Some(Hit::Notch)), None);
    assert!(changes(Some(&open), &tried, &still).contains(&Anim::Try));
    let done = click(&open, Hit::Next).0;
    let a = changes(Some(&open), &done, &still);
    assert!(a.contains(&Anim::Card) && a.contains(&Anim::React(Mascot::Cat)), "{a:?}");
}

#[test]
fn a_reversed_morph_starts_where_the_shape_is() {
    let t0 = Instant::now();
    let shape = st(Screen::Shape);
    let pill = click(&shape, Hit::Shape(Style::Pill)).0;
    let mut m = Motion::new(true);
    for a in changes(Some(&shape), &pill, &m.frame(&shape, t0)) { m.start(a, t0); }
    let mid = t0 + Duration::from_millis(110);
    let before = m.frame(&pill, mid);
    assert!(before.pill > 0.0 && before.pill < 1.0);
    for a in changes(Some(&pill), &shape, &before) { m.start(a, mid); }
    assert!((m.frame(&shape, mid).pill - before.pill).abs() < 1e-3);
    assert_eq!(m.frame(&shape, mid + Duration::from_millis(MORPH_MS)).pill, 0.0);
}

#[test]
fn tiles_wait_for_the_panel_to_open() {
    let t0 = Instant::now();
    let s = st(Screen::Done);
    let opened = State { open: true, ..s.clone() };
    let mut m = Motion::new(true);
    for a in changes(Some(&s), &opened, &m.frame(&s, t0)) { m.start(a, t0); }
    assert_eq!(m.frame(&opened, t0 + Duration::from_millis(60)).tiles_alpha, 0.0);
    assert_eq!(m.frame(&opened, t0 + Duration::from_millis(400)), Frame::still(0.0, 1.0, Expr::Idle));
}

#[test]
fn without_motion_every_frame_is_still() {
    let t0 = Instant::now();
    let shape = st(Screen::Shape);
    let pill = click(&shape, Hit::Shape(Style::Pill)).0;
    let mut m = Motion::new(false);
    for a in changes(Some(&shape), &pill, &m.frame(&shape, t0)) { m.start(a, t0); }
    assert_eq!(m.frame(&pill, t0), Frame::still(1.0, 0.0, Expr::Idle));
    assert!(!m.moving(t0));
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --locked setup::motion::`
Expected: compile error, `changes` and `Motion::frame` missing.

- [ ] **Step 3: Implement `changes` and `Motion::frame` as specified**

- [ ] **Step 4: Run them and see them pass**

Run: `cargo test --locked setup::motion::`
Expected: all PASS (Task 3's six and these five).

- [ ] **Step 5: Commit**

```bash
git add src/setup/motion.rs
git commit -m "feat(setup): animations started by what the user changed"
```

---

### Task 6: Window: paint the desk and the card, route the input

Static paint (no motion yet): the window paints `Frame::still(..)` built from the state. Task 7 swaps in the moving frame.

**Files:**
- Modify: `src/setup/window.rs`

**Interfaces:**
- Consumes: Task 2 `desk::*`; Task 3 `motion::Frame` (`Frame::still`); Task 4 `layout::{hover, release, visible, Layout.card, .notch, .arrow, .chips, .count, .try_line}`, `Hit::{Notch, Peek}`; `crate::ui::icons::IconSet` (`IconSet::new(&d2d)`, `draw(rt, brush, icon, area, size, ink, ink_alpha, accent)`); `crate::shortcuts::page_icon(Page) -> Icon`; `RobotPainter::paint(rt, brush, area, expr, pose, alpha, look)`.
- Produces: `Painter::frame(&self, f: &Frame)` (paint from a frame, so Task 7 only changes where the frame comes from); `fn still_frame(s: &State) -> Frame` (pill from the style, open from `s.open`, `Expr::Idle`).

Paint order and values:

1. Clear with `p.card` (the title bar), the title hairline, the ID | EN track, as today.
2. Desk: fill `(0, TITLE_H, WIN_W, WIN_H - TITLE_H)` with `const DESK_LIGHT: u32 = 0xE8DED1` when `p.light`, else `DESK_DARK: u32 = 0x120E0B`.
3. `desk::windows()`: fill `p.card` at alpha 0.55, radius 8, 1 dip `p.border` outline, a 6 dip bar `(x + 10, y + 9, 40 % of w)` in `p.border`.
4. The arrow (`l.arrow`) moved by `f.arrow_dy`: an up chevron and stem, 2 dip, round caps, in `tag_colors(p).0`.
5. The desk notch: `r = desk::notch_rect(f.pill, f.open, desk::rows(visible.len()))`, `(top, bottom) = desk::notch_radii(...)`, filled with `Painter::island()`. Different top and bottom radii: a rounded rect with the bottom radius, plus a rounded rect over its top half with the top radius (valid because `bottom <= h / 2`). Dark windows: a 1 dip outline `ISLAND_TEXT` at alpha 0.24. Inside, clipped to `r`: the mascot in `desk::mascot_rect(r)` (`robot.paint` with `f.expr`, `f.pose`; nothing when the mascot is `None`), "09.41" 13 px medium `ISLAND_TEXT` right-aligned in `desk::clock_rect(r)`, and when `f.tiles_alpha > 0` the tiles: `desk::tile_rect(r, i)` per visible page, fill `ISLAND_TEXT` at alpha `0.08 * tiles_alpha`, radius 10, the page icon `icons.draw(.., page_icon(page), tile, tile.h * 0.5, ISLAND_TEXT, tiles_alpha, None)`; a page in `f.pops` is scaled by its value around the tile's centre.
6. The card: a soft shadow of 8 stacked rounded rects (each 2 dip larger, moved 1.25 dip further down, `0x17120F` at alpha 0.025), then `p.card` fill, radius `desk::CARD_R`, 1 dip `p.border` outline. Direct2D effects are not used (the window has an `ID2D1HwndRenderTarget`).
7. Card content (every hit, icon and text inside `l.card`), under a translation of `f.card_dy` and a layer of opacity `f.card_alpha` clipped to the card. Title bar hits and texts are drawn outside that layer.
   - Option hits (`Vale`, `Own`, `Shape`, `Mascot`, `Open`) as today. `Feature` chips: hover `p.hover`, ticked `p.selection` fill and `p.accent` 1 dip border, else `p.border`; their checkbox as today's.
   - `l.chips`: `p.card` fill, `p.border` 1 dip, radius 8. `l.badges`: as today, 22 dip.
   - `l.count` with `f.count`: rolling from the previous number (`setup_feat_short(lang, from)`) moving up and out while the new one comes in from 8 dip below, clipped to its rect; at rest the plain text.
   - `l.try_line` at alpha `f.try_alpha`; when `s.try_ok`, a check mark (two strokes as the feature checkbox's, `Ink::Tag`) in its first 22 dip.
8. Underline on hover for `SkipRest` and `Peek`.
9. Focus ring: as today; for `Hit::Notch` around `l.notch` grown by 4, radius = its bottom radius + 4.

Input:
- `pointer_move`: `self.set_state(layout::hover(&self.state, hit_at(..)))`.
- `pointer_leave`: `layout::hover(&self.state, None)`.
- `button_up`: `layout::release(&s, &self.layout, pressed, x, y)` replaces the hand-written match; after a click the hover is set from the new layout as today (a plain field set, no enter or leave rules).

- [ ] **Step 1: Write the failing tests** (in `window.rs` tests; pure helpers only)

```rust
#[test]
fn the_still_frame_follows_the_state() {
    let s = State::new(Screen::Features, super::super::choices::Choices::vale(), crate::pages::PanelPages::fresh(), crate::i18n::Lang::Id, true);
    assert_eq!(still_frame(&s), Frame::still(0.0, 1.0, Expr::Idle));
}

/// The desk text and decoration colours: the arrow and the try line in the
/// tag colour on the card and the desk, the clock on the island.
#[test]
fn desk_colours_read() {
    for (surface, mode) in [(Surface::Espresso, WindowTheme::Light), (Surface::Espresso, WindowTheme::Dark)] {
        let p = window_for(Accent::ALL[0], surface, mode, false);
        let desk = if p.light { DESK_LIGHT } else { DESK_DARK };
        assert!(contrast(tag_colors(&p).0, desk) >= 3.0, "{mode:?} arrow on desk");
        assert!(contrast(ink_rgb(&p, Ink::Sec), p.card) >= 4.5, "{mode:?} try line");
        let isl = island_rgb(Surface::Auto, CatLook::default(), Some(Mascot::Cat));
        assert!(contrast(ISLAND_TEXT, isl) >= 4.5, "clock on the island");
    }
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --locked setup::window::`
Expected: compile error, `still_frame` and `DESK_LIGHT` missing.

- [ ] **Step 3: Implement the paint and the input routing above**

- [ ] **Step 4: Run them and see them pass**

Run: `cargo test --locked setup::`
Expected: all `setup` tests PASS (layout, desk, motion, window, mod).

- [ ] **Step 5: Commit**

```bash
git add src/setup/window.rs
git commit -m "feat(setup): paint the desk, its notch and the floating card"
```

---

### Task 7: Window: motion, frame clock, timers, "Animation effects"

**Files:**
- Modify: `src/setup/window.rs`
- Modify: `src/app.rs` (`fn client_animations_on` becomes `pub(crate) fn client_animations_on`; nothing else)

**Interfaces:**
- Consumes: Task 5 `motion::{changes, Motion::frame}`, Task 3 `Motion::{new, set_on, start, moving, prune, face_revert_in}`; `crate::ui::frame_clock::{FrameClock, WM_APP_FRAME}`; `crate::app::client_animations_on() -> bool`.
- Produces: nothing new for other tasks.

Win gains `motion: Motion`, `clock: Option<FrameClock>`. Pattern to copy: `src/caption_card/window.rs` (`sync_clock`, `WM_APP_FRAME`).

- `Win::new`: `motion = Motion::new(client_animations_on())`; then for each `changes(None, &state, &still_frame(&state))` `motion.start(a, now)`. The first `sync` runs after the window exists (in `open`, after `WIN` is set).
- `set_state(next)`: `now = Instant::now()`; `cur = self.motion.frame(&self.state, now)`; `anims = changes(Some(&self.state), &next, &cur)`; take `next` as today; start each anim; `self.sync(now)`.
- `fn sync(&mut self, now)`: `prune`; start the `FrameClock` when `moving(now)` and none runs, drop it when not moving; `SetTimer(TIMER_FACE, face_revert_in(now))` when it is `Some`, else `KillTimer(TIMER_FACE)`. `const TIMER_FACE: usize = 1`.
- `WM_APP_FRAME`: `clock.ack()`, `sync(now)`, `InvalidateRect`.
- `WM_TIMER` with `TIMER_FACE`: `KillTimer`, `sync(now)`, `InvalidateRect`.
- `WM_SETTINGCHANGE`: `motion.set_on(client_animations_on())`, `sync(now)`, `InvalidateRect`, then `DefWindowProcW`.
- `paint`: `Painter::frame(&self.motion.frame(&self.state, Instant::now()))` in place of `still_frame`.
- `close()` and `WM_DESTROY`: `KillTimer(TIMER_FACE)` before the window goes; the clock goes with `Win` (its `Drop` stops and joins the thread).
- Update the module doc (lines 1-3): the window paints on input, a resize, a DPI change, and while an animation runs (a frame clock that exists only then); a one-shot timer turns the happy face back.

- [ ] **Step 1: Write the failing test** (pure part of the wiring: what the window starts on open)

```rust
#[test]
fn a_window_opening_on_welcome_moves_then_rests() {
    let s = State::new(Screen::Welcome, super::super::choices::Choices::vale(), crate::pages::PanelPages::fresh(), crate::i18n::Lang::Id, true);
    let t0 = std::time::Instant::now();
    let m = opening_motion(&s, true, t0);
    assert!(m.moving(t0));
    assert!(!m.moving(t0 + std::time::Duration::from_millis(motion::ARROW_DELAY_MS + motion::ARROW_MS)));
    assert!(!opening_motion(&s, false, t0).moving(t0));
}
```

with `fn opening_motion(s: &State, on: bool, now: Instant) -> Motion` (the `Win::new` part above, pulled out so it is testable).

- [ ] **Step 2: Run it and see it fail**

Run: `cargo test --locked setup::window::tests::a_window_opening`
Expected: compile error, `opening_motion` missing.

- [ ] **Step 3: Implement the wiring above**

- [ ] **Step 4: Run the setup filter**

Run: `cargo test --locked setup::`
Expected: all PASS.

- [ ] **Step 5: Build in release to catch warnings the debug build hides**

Run: `cargo build --release --locked`
Expected: builds with no new warning in `src/setup/` or `src/app.rs`.

- [ ] **Step 6: Commit**

```bash
git add src/setup/window.rs src/app.rs
git commit -m "feat(setup): one-shot motion with a frame clock only while it moves"
```

---

## Manual check (owner, after the merge)

Not run by workers. With the user's own Vale left alone, `cargo run -- --setup light id 0`, then `dark`, `en`, and screens `0` to `5`:

- Screen 0: the cat greets once, the arrow nudges twice, pointing at the notch opens the panel and the card moves on; leaving closes it.
- Each step changes the notch at once; tiles pop in on a tick; the counter rolls.
- Step 4: each mode's try ends in "Berhasil".
- Task Manager: no CPU while the window sits still.
- Windows Settings → Accessibility → Visual effects → Animation effects off while the window is open: changes jump, nothing moves; the mascot's face still turns happy and back.
- 100 % and 150 % DPI, and a short screen (`effective_dpi`).
