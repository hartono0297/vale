# Part A: Corgi in the app

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this part task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Master plan: [../2026-12-01-maskot-corgi.md](../2026-12-01-maskot-corgi.md) (contract, global constraints, review focus, merge protocol).

**Goal:** The corgi is drawn for real everywhere the notch mascot shows (head, ears with the folded right ear, white marks, nose, "w" mouth, blush, tongue, Merle patches, wave paw, typing paws), its ears carry the mood, flap on a fresh happy notice and twitch on a blink, and it has its peek face, Jadi muka face, notch tint, Settings tile and swatches, and demo sheets.

**Branch:** `corgi-a`, worktree `.claude/worktrees/corgi-a`, cut from the foundation commit on `corgi`.

**Depends on:** Part 0 (foundation): `Mascot::Corgi`, `CorgiColor { Jeruk, Karamel, Merle, Krem }`, `Coat::Corgi`, `CatLook.corgi`, `mascot::CorgiInk` / `corgi_ink`, `anchors(Mascot::Corgi)` (top, tie, hp per the contract; left, right, band copied from the falk), the i18n keys, and placeholder arms wherever a match on `Mascot` or `Coat` is exhaustive (painter, `body_outline`, `mascot_box`, `peek_face`, `tint`, `coat_swatch`, `coat_look`, ...).

**Interfaces produced** (tracks B and D may rely on these exact names):

- `src/ui/robot.rs`
  - `Pose` gains `pub ear_flap: f32` (the corgi's ears turned this many degrees further outward, on top of the face's ear pose; negative turns them in; 0 at rest; every other mascot ignores it) and `pub tongue: Option<bool>` (a story's say on the corgi's tongue whatever the face; `None` leaves it to the face: out on Happy). Both `Default` 0.0 / `None`. **Track D asks the head painter for an ear flap or an ear bounce by setting `pose.ear_flap` (the sheet's `headFollow().flap` goes there as is), and for panting by toggling `pose.tongue`; it threads both through its own `MascotShot` fields.**
  - `pub const FLAP_MS: u64 = 600;` `pub const FLAP_DEG: f32 = 26.0;` `pub fn flap_angle(elapsed: Duration) -> f32` (`FLAP_DEG * |sin(3 pi ms / FLAP_MS)|`, 0 from `FLAP_MS` on).
  - `pub enum FaceBoxKind` gains `Fur` (slides with the look, runs off the outline and is clipped by it, never clamped: the corgi's white).
  - `pub fn face_notch_marks(look: CatLook) -> Vec<PeekMark>`: the marks Jadi muka slides with the look (`peek_face(look, 0).face_marks`, plus the corgi's mouth).
  - `Brain::pose` / `Brain::moving` read explicit per-mascot lists: hop Falk, flush Octopus, wave Falk + Octopus + Corgi, ear flap Corgi.
- `src/ui/mascot.rs`
  - `pub struct CorgiEars { pub up: f32, pub left_deg: f32, pub right_deg: f32 }` (outward degrees per ear; `up` stretches both from their pivot by `1 + up / 26`).
  - `pub fn corgi_ears(expr: Expr, pose: &Pose) -> CorgiEars`.
  - `pub fn corgi_ear_xf(left: bool, ears: CorgiEars) -> Matrix3x2` (grid to grid, the painter's and the outline's one transform).
  - `pub fn tongue_out(expr: Expr, pose: &Pose) -> bool`.
  - `pub fn corgi_outline(expr: Expr, pose: &Pose) -> Vec<(f32, f32)>` (head, both ears and the flap with their 2.5 stroke, the wave paw on `Expr::Wave`).
  - `pub(crate) const CORGI_HEAD: &[Seg]`, `pub const CORGI_PIVOTS: [(f32, f32); 2] = [(19.0, 31.0), (45.0, 31.0)]`, `pub const CORGI_MINI_DY: f32 = -2.4`.
  - `mascot_box(Mascot::Corgi, ..)` is the box of `corgi_outline`.
- `src/ui/peek_face.rs`: `PeekFace` gains `pub fur: Vec<PeekMark>`; `PeekMark` gains `CorgiFur { rgb: u32 }`, `CorgiNose { rgb: u32 }`, `CorgiMouth { rgb: u32 }`. Every coat's `peek_face(..).fur` is empty except the corgi's.
- `src/ui/cat_style.rs`: `anchors(Mascot::Corgi)` final: top (32, 26.5), tie (32, 58), hp (7, 57, 42, 16.4) as the foundation set it, **left (17, 28), right (47, 28), band (52, 57)**, eye_lift 0. Track B keeps knotting the bandana from `tie` (its `bandana_fit(Corgi)` lift is its own).

## Before you start

- Read `docs/memory/index.md` and the notes [[maskot-falk-gurita]], [[peek-mascot-face]], [[notch-colour-style]], [[cat-accessories]], [[bata-idle-power-budget]], [[notch-peek-eyes]], [[parallel-worktrees-shared-target]], [[test-tmp-leak]].
- Read `docs/design/maskot-corgi.html`, the second script block (`window.CORGI`): every path, oval, colour and the `EARS` / `BOB` tables below come from it. The sheet's `head()` draws ears, head, marks clipped to the head, blush, white, eyes, tongue, mouth, nose; the app keeps that order.
- Line numbers below are as of commit `1bffca3`; the foundation shifts them by a few lines. Find each place by the named function.
- The foundation already provides `CORGI_HEAD`, `MascotShape::CorgiHead`, a placeholder `corgi_outline` and a placeholder `paint_corgi_body(rt, brush, coat, world, alpha)` in `mascot.rs`, and sets `anchors(Mascot::Corgi).hp` to (7, 57, 42, 16.4). Reuse those names: Task A.2 keeps the foundation's `CORGI_HEAD` (check its segments against the list below) and replaces `corgi_outline`'s body; Task A.3 widens `paint_corgi_body`'s signature and updates its one call site in `RobotPainter::paint`. Do not define any of them a second time.
- While building, run only the focused filters given in each task; the full suite runs once, in Task A.11.
- Never `cargo fmt`. Format new code by hand like its neighbours.

## Decisions taken in this part (the spec leaves them to the builder)

1. **The ear model is the sheet's `EARS` table, keyed by face**, not the cat's `face.ears`: Alert up 4; Sleep 24 deg out; Sad 32 deg out; Happy 6 deg out; every other face 0. On top: the dance bounce `6 * |sin(beat)|` deg on Music and Sing while dancing (the sheet's "Mendengar" `flap: 6 * b`), `pose.ear_flap`, and the blink twitch.
2. **The twitch** is `+10 deg` on the left ear only while `pose.blink` is set and the face's ears stand: Idle, Focus, Alert, Think, Typing. Sad blinks too, but its ears already droop 32 deg; a further 10 is not "the standing ear turns out". `pose.blink` is set and cleared by `TIMER_BLINK` (shut, then open), so the twitch needs no field, easing or clock.
3. **The ear flap** reuses `Brain.hop` (stamped on a fresh Happy notice for every mascot) with a Corgi filter and its own length: three outward beats of 26 deg in 600 ms (the sheet's `26 * |sin|`, compressed from its 780 ms to the spec's "about 600").
4. **The white marks, blush and Merle patches are clipped to the head by a layer** (`PushLayer` with the head as its geometric mask, no layer object: Windows 8+ lets Direct2D manage it), so the face group can slide 0.7 of the eyes' slide (the sheet's `fx * 0.7`) without poking out, and nothing is rebuilt per frame. The app's eye slide is 4 dip, which is up to 9.8 grid units on the 26 dip head, so an unclipped blush would leave the head.
5. **One mini face for the peek pill and Jadi muka** (as for the other three mascots, `paint_face` uses `peek_face`'s marks). It has to fit the 34 x 14 pill with the full look (4 dip across, 1.5 down: every clamped mark's bottom at most y 46.875) and `FACE_HALF_H` 8 on the face notch, so: the muzzle oval, nose and mouth sit `CORGI_MINI_DY` (-2.4) higher than on the head; the blush is two dots at the falk cheeks' places, (18.75, 44) and (45.25, 44), r 2.2; the white (`CorgiFur`) is the head's blaze plus a strip up to y 14 (it runs off the screen edge, like the sheet's `faceMarks` rect), the moved muzzle, the two cheeks and the chin, and is clipped by the island outline instead of clamped. The mouth shows on Jadi muka only (the spec leaves it out of the peek). No tongue on Jadi muka (the spec's Jadi muka list has none, and it would not fit a 28 dip notch).
6. **The corgi gets the 1 dip surface edge on every coat**, in the peek and on Jadi muka: its white muzzle and cheeks reach the pill's and the notch's bottom edge, which is exactly what the pale rule guards (a face melting into a white title bar). The coats themselves are not pale.
7. **The wave paw** shows on the Wave face whether or not the greeting is swinging (like the octopus's raised arm): centre (55, 45), turned `-18 + 22 * wave` deg about (55, 51) (`wave` 0 when not waving), in the head's transform (it tilts with the Wave face's -7).
8. **Typing**: the cat's laptop and its two paw ellipses (`PAWS`, rx 3.8, ry 2.4) in the corgi's white, no outline.
9. **Anchors**: flower at the left ear's base (17, 28), bow at the folded ear's base (47, 28), scarf band (52, 57) under the mouth (the mouth ends at 51.8). Tune only if a clamp family fails (Task A.5).

## Task A.1: Ear flap timing and explicit motion lists in `Brain`

**Files:**
- Modify: `src/ui/robot.rs`: `Pose` (178-232: two fields at the end), animation consts (2160-2175: after `FLUSH_MS`), `flap_angle` after `flush_amount` (2269-2276), `Brain::pose` (2801-2840), `Brain::moving` (2842-2854), docs of `Brain.hop` (2627-2628) and `observe` (2756-2760).
- Test: `src/ui/robot.rs` `mod tests`, after `the_greeting_waves_three_times_then_holds` (~3975-3990).

**Interfaces:**
- Consumes: `Mascot::Corgi`, `Brain.hop` / `Brain.wave` stamps, `Spot`, `NoticeSort`, `DayPeriod`.
- Produces: `Pose.ear_flap: f32`, `Pose.tongue: Option<bool>`, `FLAP_MS`, `FLAP_DEG`, `flap_angle(Duration) -> f32`; `Brain::pose(..).ear_flap`; `Brain::moving` true for the corgi only while `FLAP_MS` lasts.

- [ ] **Step 1: Write the failing tests**

```rust
    #[test]
    fn the_ear_flap_is_three_beats_in_600_ms() {
        assert_eq!((FLAP_MS, FLAP_DEG), (600, 26.0));
        let at = |ms| flap_angle(Duration::from_millis(ms));
        assert_eq!(at(0), 0.0);
        assert!((at(100) - 26.0).abs() < 1e-3);
        assert!(at(200).abs() < 1e-3);
        assert!((at(300) - 26.0).abs() < 1e-3);
        assert!((at(500) - 26.0).abs() < 1e-3);
        assert_eq!(at(600), 0.0);
        assert_eq!(at(5_000), 0.0);
        assert!((0..600).all(|ms| (0.0..=FLAP_DEG).contains(&at(ms))));
    }

    /// Review focus: switching mascot while a happy notice's flap runs. The
    /// clock runs only for a mascot that draws the motion, only while it lasts.
    #[test]
    fn the_corgi_flaps_its_ears_once_per_happy_notice() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let mut b = Brain::new(t0);
        let n = Spot::Notice(NoticeSort::ClaudeDone);
        b.observe(Some(Expr::Happy), Some(1), t0, true);
        let flap = |b: &Brain, at: u64, m| b.pose(n, t0 + ms(at), true, false, m).ear_flap;
        assert!((flap(&b, 100, Mascot::Corgi) - FLAP_DEG).abs() < 1e-3);
        assert!(flap(&b, 200, Mascot::Corgi).abs() < 1e-3);
        assert_eq!(flap(&b, 600, Mascot::Corgi), 0.0);
        for m in [Mascot::Cat, Mascot::Falk, Mascot::Octopus] {
            assert_eq!(flap(&b, 100, m), 0.0, "{m:?}");
        }
        assert_eq!(b.pose(n, t0 + ms(200), true, false, Mascot::Corgi).hop_px, 0.0, "the corgi does not hop");
        assert!(b.moving(n, t0 + ms(599), true, Mascot::Corgi));
        assert!(!b.moving(n, t0 + ms(600), true, Mascot::Corgi));
        assert!(!b.moving(n, t0 + ms(100), true, Mascot::Cat));
        assert!(!b.moving(n, t0 + ms(100), true, Mascot::Octopus));
        assert!(!b.moving(n, t0 + ms(450), true, Mascot::Falk), "the falk's hop ended at 400");
        // Motion not Full: no flap, no clock.
        assert_eq!(b.pose(n, t0 + ms(100), false, false, Mascot::Corgi).ear_flap, 0.0);
        assert!(!b.moving(n, t0 + ms(100), false, Mascot::Corgi));
        // The same notice again does not restart it; a new one does.
        let t1 = t0 + Duration::from_secs(2);
        b.observe(Some(Expr::Happy), Some(1), t1, true);
        assert!(!b.moving(n, t1 + ms(100), true, Mascot::Corgi));
        b.observe(Some(Expr::Happy), Some(2), t1, true);
        assert!(b.moving(n, t1 + ms(100), true, Mascot::Corgi));
        assert!((b.pose(n, t1 + ms(100), true, false, Mascot::Corgi).ear_flap - FLAP_DEG).abs() < 1e-3);
    }

    /// Review focus: switching mascot while a greeting wave runs.
    #[test]
    fn the_wave_runs_the_clock_only_for_the_mascots_that_draw_it() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let mut b = Brain::new(t0);
        let g = Spot::Notice(NoticeSort::Greeting(DayPeriod::Morning));
        b.observe(Some(Expr::Wave), Some(3), t0, true);
        for m in [Mascot::Falk, Mascot::Octopus, Mascot::Corgi] {
            let p = b.pose(g, t0 + ms(75), true, false, m);
            assert!(p.waving && (p.wave - 1.0).abs() < 1e-3, "{m:?}");
            assert!(b.moving(g, t0 + ms(100), true, m), "{m:?}");
            assert!(!b.moving(g, t0 + ms(WAVE_MS), true, m), "{m:?}");
            assert_eq!(p.ear_flap, 0.0, "{m:?}: a wave is no flap");
        }
        assert!(!b.pose(g, t0 + ms(75), true, false, Mascot::Cat).waving);
        assert!(!b.moving(g, t0 + ms(100), true, Mascot::Cat));
    }
```

- [ ] **Step 2: Run them, expect compile errors**

Run: `cargo test --locked -- the_ear_flap_is_three_beats_in_600_ms the_corgi_flaps_its_ears_once_per_happy_notice the_wave_runs_the_clock_only_for_the_mascots_that_draw_it`
Expected: FAIL to compile (`FLAP_MS`, `FLAP_DEG`, `flap_angle`, `Pose.ear_flap` unknown).

- [ ] **Step 3: Implement**

- `Pose`, after `bare_octopus`:
  ```rust
      /// The corgi's ears turned this many degrees further outward, on top of
      /// the face's own pose (`mascot::corgi_ears`): the happy notice's flap,
      /// a story's ear bounce. Negative turns them in. The other mascots
      /// ignore it.
      pub ear_flap: f32,
      /// A story's say on the corgi's tongue, whatever the face: `Some(out)`
      /// overrides it, `None` leaves it to the face (out on Happy).
      pub tongue: Option<bool>,
  ```
- Consts after `FLUSH_MS`: `/// The corgi's ear flap on a "done" notice: three outward beats of \`FLAP_DEG\` in \`FLAP_MS\`.` `pub const FLAP_MS: u64 = 600;` `pub const FLAP_DEG: f32 = 26.0;`
- `pub fn flap_angle(elapsed: Duration) -> f32`: `ms >= FLAP_MS` gives 0; else `FLAP_DEG * (3.0 * PI * ms / FLAP_MS).sin().abs()`.
- A private `fn draws_wave(m: Mascot) -> bool { matches!(m, Mascot::Falk | Mascot::Octopus | Mascot::Corgi) }` next to `Brain::pose`, with a doc that the list is explicit so a new mascot runs no clock for a motion it does not paint. `Brain::pose`: `let waves = draws_wave(mascot);` and `ear_flap: self.hop.filter(|_| mascot == Mascot::Corgi).map_or(0.0, |at| flap_angle(since(at)))`. `Brain::moving`: `|| (draws_wave(mascot) && within(self.wave, WAVE_MS))` and `|| (mascot == Mascot::Corgi && within(self.hop, FLAP_MS))`; the hop line keeps `mascot == Mascot::Falk`.
- Docs: `hop` is "A fresh Happy notice began: the falk's hop, the corgi's ear flap"; `pose`'s and `moving`'s docs list the corgi's flap.

- [ ] **Step 4: Run** the three tests plus `cargo test --locked -- robot::tests::` and expect PASS (the falk, octopus and greeting tests unchanged).

- [ ] **Step 5: Commit**

```
git add src/ui/robot.rs
git commit -F- <<'EOF'
feat(corgi): ear flap timing and explicit motion lists in Brain

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

## Task A.2: The corgi's geometry, ear model and outline (pure)

**Files:**
- Modify: `src/ui/mascot.rs`: module doc (1-10), imports (12-22), a new `// ---------- the corgi ----------` section after the octopus's (after `octopus_outline`, ~395, before `// ---------- the halo ----------`).
- Test: `src/ui/mascot.rs` `mod tests`, after `the_octopus_outline_holds_the_mantle_and_the_curls` (~943-948).

**Interfaces:**
- Consumes: `Seg`, `Expr`, `Pose` (with A.1's fields), `sample` (mascot.rs 164), `Matrix3x2`, `Vector2`.
- Produces: the consts and fns below, all `pub` unless noted. `CORGI_HEAD` and `corgi_outline` exist already (foundation): keep the const if its segments equal the list below, and replace `corgi_outline`'s placeholder body.

Data, literal from the sheet (`Seg` lists in the order of the SVG commands):

```rust
pub(crate) const CORGI_HEAD: &[Seg] = &[
    Seg::Move(7.0, 44.0), Seg::Quad(7.0, 26.5, 32.0, 26.5), Seg::Quad(57.0, 26.5, 57.0, 44.0),
    Seg::Quad(57.0, 51.0, 51.0, 55.0), Seg::Quad(44.0, 58.5, 32.0, 58.5),
    Seg::Quad(20.0, 58.5, 13.0, 55.0), Seg::Quad(7.0, 51.0, 7.0, 44.0), Seg::Close,
];
const CORGI_EAR_L: &[Seg] = &[Seg::Move(10.0, 38.0), Seg::Cubic(7.0, 28.0, 8.0, 15.0, 12.0, 9.5),
    Seg::Quad(14.5, 6.5, 17.2, 9.2), Seg::Cubic(22.5, 14.5, 26.5, 20.0, 29.0, 28.0), Seg::Close];
const CORGI_IN_L: &[Seg] = &[Seg::Move(13.6, 32.5), Seg::Cubic(11.5, 26.0, 11.8, 17.5, 13.8, 14.0),
    Seg::Quad(15.0, 12.4, 16.4, 13.8), Seg::Cubic(20.0, 17.5, 23.0, 22.0, 24.6, 28.0), Seg::Close];
const CORGI_EAR_R: &[Seg] = &[Seg::Move(54.0, 38.0), Seg::Cubic(57.0, 28.0, 56.6, 21.0, 55.4, 16.6),
    Seg::Line(48.6, 13.6), Seg::Cubic(44.0, 18.0, 38.0, 22.0, 35.0, 28.0), Seg::Close];
const CORGI_FLAP: &[Seg] = &[Seg::Move(55.4, 16.6), Seg::Line(48.6, 13.6),
    Seg::Cubic(52.0, 11.6, 57.5, 13.0, 61.8, 19.8), Seg::Quad(63.4, 22.6, 61.0, 23.4),
    Seg::Cubic(59.0, 23.4, 57.4, 20.0, 55.4, 16.6), Seg::Close];
const CORGI_IN_R: &[Seg] = &[Seg::Move(50.4, 32.5), Seg::Cubic(52.5, 26.0, 52.6, 21.5, 52.0, 18.6),
    Seg::Line(48.6, 17.0), Seg::Cubic(45.6, 20.6, 41.4, 23.6, 39.4, 28.0), Seg::Close];
const CORGI_BLAZE: &[Seg] = &[Seg::Move(29.0, 26.0), Seg::Quad(32.0, 24.6, 35.0, 26.0), Seg::Line(35.4, 40.0),
    Seg::Quad(34.0, 44.6, 32.0, 44.6), Seg::Quad(30.0, 44.6, 28.6, 40.0), Seg::Close];
const CORGI_NOSE: &[Seg] = &[Seg::Move(29.7, 46.2), Seg::Quad(32.0, 45.1, 34.3, 46.2),
    Seg::Quad(34.5, 48.0, 32.0, 49.0), Seg::Quad(29.5, 48.0, 29.7, 46.2), Seg::Close];
const CORGI_TONGUE: &[Seg] = &[Seg::Move(30.9, 51.4), Seg::Quad(32.0, 51.1, 33.1, 51.4),
    Seg::Quad(33.4, 54.4, 32.0, 54.6), Seg::Quad(30.6, 54.4, 30.9, 51.4), Seg::Close];
/// Open figures: `path` draws them as lines, never filled.
const CORGI_MOUTH: &[Seg] = &[Seg::Move(32.0, 48.8), Seg::Line(32.0, 50.4),
    Seg::Move(29.3, 50.2), Seg::Quad(30.65, 52.0, 32.0, 50.4), Seg::Quad(33.35, 52.0, 34.7, 50.2)];
pub const CORGI_PIVOTS: [(f32, f32); 2] = [(19.0, 31.0), (45.0, 31.0)];
pub const CORGI_EAR_STROKE: f32 = 2.5;
pub const CORGI_MOUTH_W: f32 = 1.2;
pub const CORGI_TONGUE_RGB: u32 = 0xE8818F;
/// The white ovals under the blaze: muzzle, two cheeks, chin (cx, cy, rx, ry).
pub const CORGI_WHITE: [(f32, f32, f32, f32); 4] =
    [(32.0, 47.6, 5.0, 4.5), (25.2, 53.0, 7.4, 7.4), (38.8, 53.0, 7.4, 7.4), (32.0, 59.5, 17.0, 4.5)];
pub const CORGI_BLUSH: [(f32, f32, f32, f32); 2] = [(13.6, 49.2, 3.8, 2.4), (50.4, 49.2, 3.8, 2.4)];
/// Merle's patches on the head: cx, cy, rx, ry, turn (deg).
pub const CORGI_PATCHES: [(f32, f32, f32, f32, f32); 3] =
    [(15.0, 33.0, 6.5, 4.6, -20.0), (49.0, 37.0, 3.6, 2.8, 0.0), (44.5, 30.5, 2.4, 1.8, 0.0)];
/// The face group (white, blush, nose, mouth, tongue) slides this share of
/// the eyes' slide across and down (the sheet's `fx * 0.7`, `fy * 0.5`).
pub const CORGI_MUZZLE_SLIDE: (f32, f32) = (0.7, 0.5);
/// The wave paw: centre, radii, the sock (cx, cy, rx, ry), the turn's pivot,
/// its turn at rest and per unit of swing (deg).
pub const CORGI_PAW: (f32, f32, f32, f32) = (55.0, 45.0, 4.6, 6.4);
pub const CORGI_SOCK: (f32, f32, f32, f32) = (55.0, 41.8, 4.2, 3.2);
pub const CORGI_PAW_PIVOT: (f32, f32) = (55.0, 51.0);
pub const CORGI_PAW_TURN: (f32, f32) = (-18.0, 22.0);
pub const CORGI_TWITCH_DEG: f32 = 10.0;
pub const CORGI_DANCE_DEG: f32 = 6.0;
// The mini face (peek pill and Jadi muka), decision 5.
pub const CORGI_MINI_DY: f32 = -2.4;
/// The blaze's strip up past the pill's and the notch's top: x, y, w, h.
pub const CORGI_STRIP: (f32, f32, f32, f32) = (29.2, 14.0, 5.6, 16.0);
pub const CORGI_MINI_BLUSH: [(f32, f32); 2] = [(18.75, 44.0), (45.25, 44.0)];
pub const CORGI_MINI_BLUSH_R: f32 = 2.2;
/// Merle's patches on the mini face, as dots (the sheet's `faceMarks` ovals).
pub const CORGI_MINI_PATCHES: [(f32, f32, f32); 3] = [(13.0, 33.0, 5.0), (51.0, 36.0, 3.5), (-8.0, 45.0, 4.2)];
```

- [ ] **Step 1: Write the failing tests**

```rust
    #[test]
    fn the_corgi_ears_carry_the_mood() {
        use std::f32::consts::FRAC_PI_2;
        let p = Pose::default();
        let e = |x| corgi_ears(x, &p);
        let ears = |up, l, r| CorgiEars { up, left_deg: l, right_deg: r };
        assert_eq!(e(Expr::Idle), ears(0.0, 0.0, 0.0));
        assert_eq!(e(Expr::Alert), ears(4.0, 0.0, 0.0));
        assert_eq!(e(Expr::Sleep), ears(0.0, 24.0, 24.0));
        assert_eq!(e(Expr::Sad), ears(0.0, 32.0, 32.0));
        assert_eq!(e(Expr::Happy), ears(0.0, 6.0, 6.0));
        for x in [Expr::Focus, Expr::Music, Expr::Sing, Expr::Think, Expr::Wave, Expr::Typing] {
            assert_eq!(e(x), e(Expr::Idle), "{x:?}");
        }
        // The dance bounces both ears out with the beat, on Music and Sing only.
        let dancing = Pose { dancing: true, beat: FRAC_PI_2, ..p };
        assert_eq!(corgi_ears(Expr::Music, &dancing), ears(0.0, 6.0, 6.0));
        assert_eq!(corgi_ears(Expr::Sing, &Pose { beat: -FRAC_PI_2, ..dancing }), ears(0.0, 6.0, 6.0));
        assert_eq!(corgi_ears(Expr::Idle, &dancing), e(Expr::Idle));
        // The flap and a story's bounce add to both ears, either way.
        assert_eq!(corgi_ears(Expr::Happy, &Pose { ear_flap: 26.0, ..p }), ears(0.0, 32.0, 32.0));
        assert_eq!(corgi_ears(Expr::Idle, &Pose { ear_flap: -5.0, ..p }), ears(0.0, -5.0, -5.0));
        // The twitch: the standing left ear only, only while shut.
        let shut = Pose { blink: true, ..p };
        for x in [Expr::Idle, Expr::Focus, Expr::Alert, Expr::Think, Expr::Typing] {
            let (o, s) = (e(x), corgi_ears(x, &shut));
            assert_eq!(s, CorgiEars { left_deg: o.left_deg + 10.0, ..o }, "{x:?}");
        }
        for x in [Expr::Sad, Expr::Sleep, Expr::Happy, Expr::Music, Expr::Sing, Expr::Wave] {
            assert_eq!(corgi_ears(x, &shut), e(x), "{x:?}");
        }
    }

    #[test]
    fn the_ear_transform_stretches_and_turns_about_the_pivot() {
        let at = |m: Matrix3x2, (x, y): (f32, f32)| (x * m.M11 + y * m.M21 + m.M31, x * m.M12 + y * m.M22 + m.M32);
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
        let rest = CorgiEars { up: 0.0, left_deg: 0.0, right_deg: 0.0 };
        for left in [true, false] {
            let pivot = CORGI_PIVOTS[usize::from(!left)];
            assert!(near(at(corgi_ear_xf(left, rest), (14.5, 6.5)), (14.5, 6.5)));
            assert!(near(at(corgi_ear_xf(left, CorgiEars { up: 4.0, ..rest }), pivot), pivot));
        }
        // Up 4 stretches by 1 + 4/26 from the pivot's y.
        let up = at(corgi_ear_xf(true, CorgiEars { up: 4.0, ..rest }), (19.0, 5.0));
        assert!(near(up, (19.0, 31.0 - 26.0 * (1.0 + 4.0 / 26.0))));
        // Outward: the left tip goes left, the right flap's tip goes right and down.
        let l = at(corgi_ear_xf(true, CorgiEars { left_deg: 10.0, ..rest }), (14.5, 6.5));
        assert!(near(l, (10.314, 7.654)), "{l:?}");
        let r = at(corgi_ear_xf(false, CorgiEars { right_deg: 32.0, ..rest }), (63.4, 22.6));
        assert!(near(r, (65.055, 33.627)), "{r:?}");
    }

    #[test]
    fn the_tongue_is_out_on_happy_unless_a_story_says_otherwise() {
        let p = Pose::default();
        assert!(tongue_out(Expr::Happy, &p));
        for x in Expr::ALL.into_iter().filter(|x| *x != Expr::Happy) {
            assert!(!tongue_out(x, &p), "{x:?}");
        }
        assert!(tongue_out(Expr::Idle, &Pose { tongue: Some(true), ..p }));
        assert!(!tongue_out(Expr::Happy, &Pose { tongue: Some(false), ..p }));
    }

    #[test]
    fn the_corgi_outline_holds_the_head_the_ears_and_the_paw() {
        let b = |x, p: &Pose| {
            corgi_outline(x, p).iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, q| {
                (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
            })
        };
        let p = Pose::default();
        let idle = b(Expr::Idle, &p);
        assert!((idle.0 - 7.0).abs() < 0.3, "the head's left: {idle:?}");
        assert!(idle.1 > 6.0 && idle.1 < 7.5, "the ear tips with their stroke: {idle:?}");
        assert!(idle.2 > 63.0 && idle.2 < 64.5, "the folded flap: {idle:?}");
        assert!((idle.3 - 58.5).abs() < 1e-3, "the chin: {idle:?}");
        assert!(b(Expr::Alert, &p).1 < 4.0, "the Alert ears stand taller");
        let sad = b(Expr::Sad, &p);
        assert!(sad.0 < 1.5 && sad.2 > 65.5 && sad.2 < 67.0, "{sad:?}");
        assert_eq!(b(Expr::Happy, &Pose { ear_flap: FLAP_DEG, ..p }), sad, "a flapping happy corgi reaches as far as a sad one");
        // The wave paw stays left of x 61 at every swing.
        for wave in [-1.0, 0.0, 1.0] {
            let w = b(Expr::Wave, &Pose { waving: true, wave, ..p });
            assert!(w.2 < 64.5, "{wave}: {w:?}");
            assert!(corgi_outline(Expr::Wave, &Pose { waving: true, wave, ..p }).len() > corgi_outline(Expr::Idle, &p).len());
        }
    }
```

(`FLAP_DEG` comes from `crate::ui::robot`; add it to the test module's `use`.)

- [ ] **Step 2: Run them, expect compile errors**

Run: `cargo test --locked -- the_corgi_ears_carry_the_mood the_ear_transform_stretches_and_turns_about_the_pivot the_tongue_is_out_on_happy the_corgi_outline_holds`
Expected: FAIL to compile (`CorgiEars`, `corgi_ears`, `corgi_ear_xf`, `tongue_out`, `corgi_outline` unknown).

- [ ] **Step 3: Implement**

- `#[derive(Clone, Copy, Debug, PartialEq)] pub struct CorgiEars { pub up: f32, pub left_deg: f32, pub right_deg: f32 }`.
- `pub fn corgi_ears(expr: Expr, pose: &Pose) -> CorgiEars`: `(up, rot)` from the table (Alert (4, 0), Sleep (0, 24), Sad (0, 32), Happy (0, 6), else (0, 0)); `let dance = if pose.dancing && matches!(expr, Expr::Music | Expr::Sing) { CORGI_DANCE_DEG * pose.beat.sin().abs() } else { 0.0 };` `let both = rot + dance + pose.ear_flap;` `let twitch = if pose.blink && matches!(expr, Expr::Idle | Expr::Focus | Expr::Alert | Expr::Think | Expr::Typing) { CORGI_TWITCH_DEG } else { 0.0 };` result `{ up, left_deg: both + twitch, right_deg: both }`. Doc: decisions 1 and 2.
- `pub fn corgi_ear_xf(left: bool, ears: CorgiEars) -> Matrix3x2`: `let (px, py) = CORGI_PIVOTS[usize::from(!left)]; let turn = if left { -ears.left_deg } else { ears.right_deg };` `Matrix3x2::translation(0.0, -py) * Matrix3x2::scale(1.0, 1.0 + ears.up / 26.0) * Matrix3x2::translation(0.0, py) * Matrix3x2::rotation_around(turn, Vector2::new(px, py))`. Doc: the sheet's `rotate(r piv) translate(0 py) scale(1 s) translate(0 -py)`, positive degrees clockwise as in SVG and Direct2D.
- `pub fn tongue_out(expr: Expr, pose: &Pose) -> bool { pose.tongue.unwrap_or(expr == Expr::Happy) }`.
- `pub fn corgi_outline(expr: Expr, pose: &Pose) -> Vec<(f32, f32)>`: `sample(CORGI_HEAD, 16, ..)`; for `CORGI_EAR_L` (left) and `CORGI_EAR_R`, `CORGI_FLAP` (right) sample 12 steps, map each point by `corgi_ear_xf(left, corgi_ears(expr, pose))`, push 8 points round it at `CORGI_EAR_STROKE / 2.0`; on `Expr::Wave` push 16 points of the paw ellipse `CORGI_PAW` turned by `corgi_paw_turn(pose)` about `CORGI_PAW_PIVOT`. Mark it `#[cfg_attr(not(test), allow(dead_code))]` only if the release build warns (it is read by `mascot_box` from Task A.4 on).
- `pub fn corgi_paw_turn(pose: &Pose) -> f32 { CORGI_PAW_TURN.0 + CORGI_PAW_TURN.1 * if pose.waving { pose.wave } else { 0.0 } }`.
- A private `fn apply(m: &Matrix3x2, (x, y): (f32, f32)) -> (f32, f32)` (row-vector, as Direct2D) shared by the outline.
- Module doc: one paragraph for the corgi (paint order, decision 4).

- [ ] **Step 4: Run** the four tests, expect PASS.

- [ ] **Step 5: Commit**

```
git add src/ui/mascot.rs
git commit -F- <<'EOF'
feat(corgi): head and ear geometry, ear model and outline

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

## Task A.3: The corgi painter

**Files:**
- Modify: `src/ui/mascot.rs`: `MascotShape` (430-461: new variants and their `segments`), `mascot_path` (473-489: make it `pub(super)`), new `impl RobotPainter` fns after `paint_octopus_body` (~631).
- Modify: `src/ui/robot.rs` `RobotPainter::paint` (1309-1536): the foundation's `Mascot::Corgi` arm in steps 1-3 (1394-1456), a new step after the falk's beak (1506-1509), the wave paw before step 5 (1510), the typing paws in step 6 (1512-1533); the doc above `paint` (1298-1308).
- Test: `src/ui/mascot.rs` `mod tests`: new tests after `the_octopus_paints_low_eyes_arms_and_flush` (~870); extend `the_cat_ignores_the_other_mascots_pose_fields` (872-878), `still_paths_are_built_once_and_moving_arms_are_not_kept` (892-913), `the_octopus_marks_are_espresso_and_nothing_wears_the_black_cats_rim` (915-925: `[Mascot::Falk, Mascot::Octopus]` becomes `[Mascot::Falk, Mascot::Octopus, Mascot::Corgi]`).

**Interfaces:**
- Consumes: `corgi_ink(c) -> CorgiInk { head, inner, white, nose, patch, blush, fold }`, `CatLook.corgi`, A.2's data and `corgi_ears`, `corgi_ear_xf`, `tongue_out`, `corgi_paw_turn`, `mix`, `PAWS`, `solid`.
- Produces (all `pub(super)` on `RobotPainter`, in `mascot.rs`):
  - `fn paint_corgi_body(&self, rt: &ID2D1RenderTarget, brush: &ID2D1SolidColorBrush, coat: CorgiColor, expr: Expr, pose: &Pose, (world, muzzle): (&Matrix3x2, &Matrix3x2), alpha: f32)` (the foundation's placeholder `paint_corgi_body(rt, brush, coat, world, alpha)` widened in place): ears, head, then under the head's mask the Merle patches (in `world`), the blush and the white (in `muzzle`).
  - `fn paint_corgi_face(&self, rt, brush, coat: CorgiColor, expr: Expr, pose: &Pose, muzzle: &Matrix3x2, alpha: f32)`: tongue, mouth, nose (after the eyes, like the falk's beak).
  - `fn paint_corgi_paw(&self, rt, brush, coat: CorgiColor, pose: &Pose, world: &Matrix3x2, alpha: f32)` and `fn paint_corgi_paws(&self, rt, brush, coat: CorgiColor, paw_lift: [f32; 2], fixed: &Matrix3x2, alpha: f32)`.
  - `fn mascot_path(&self, shape: MascotShape) -> Option<ID2D1Geometry>` becomes `pub(super)` (Task A.6 reads it from `robot.rs`).
  - `MascotShape` gains (beside the foundation's `CorgiHead`) `CorgiEarL, CorgiInL, CorgiEarR, CorgiFlap, CorgiInR, CorgiBlaze, CorgiNose, CorgiMouth, CorgiTongue`.

The muzzle transform, built in `paint` next to `marks` and `eyes` (1386-1393), from the same `slide`:
`let muzzle = Matrix3x2::translation(CORGI_MUZZLE_SLIDE.0 * slide, CORGI_MUZZLE_SLIDE.1 * (face.eye_shift.1 + pose.glance_y)) * world;`

- [ ] **Step 1: Write the failing tests** (in `mascot.rs` tests; `fn corgi(c: CorgiColor) -> CatLook { CatLook { mascot: Mascot::Corgi, corgi: c, ..CatLook::default() } }` next to `falk` / `octopus`; `fn region_eq(a: &[u32], b: &[u32], xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) -> bool` comparing those pixels)

```rust
    #[test]
    fn the_corgi_paints_its_coat_ears_and_face() {
        let ink = corgi_ink(CorgiColor::Jeruk);
        let img = render(corgi(CorgiColor::Jeruk), Expr::Idle, Pose::default());
        assert_near(px(&img, 10, 22), 0xF5873A); // the standing ear, outside its inner
        assert_near(px(&img, 16, 20), 0xFFC2A2); // the left inner ear
        assert_near(px(&img, 53, 30), 0xF5873A); // the right ear, beside the head
        assert_near(px(&img, 47, 24), 0xFFC2A2); // the right inner ear
        assert_near(px(&img, 58, 18), ink.fold); // the folded flap, a little darker
        assert_near(px(&img, 18, 45), 0xF5873A); // the head
        assert_near(px(&img, 32, 33), 0xFFFAF3); // the blaze
        assert_near(px(&img, 35, 48), 0xFFFAF3); // the muzzle
        assert_near(px(&img, 32, 52), 0xFFFAF3); // the cheeks under the mouth, no tongue
        assert_near(px(&img, 24, 40), 0x17120F); // an eye
        assert_near(px(&img, 32, 47), 0x33231C); // the nose
        assert_near(px(&img, 13, 49), ink.blush); // a blush, the coat 50 % toward #E8607A
        assert_eq!(ink.blush, 0xEF745A);
        // The tongue is 2.2 units wide, so no pixel is all tongue: pink, not white.
        let pink = |t: u32| (t >> 16) > 0xC0 && (t >> 8 & 0xFF) < 0xB0;
        let happy = render(corgi(CorgiColor::Jeruk), Expr::Happy, Pose::default());
        assert!(pink(px(&happy, 32, 52)), "#{:06X}", px(&happy, 32, 52));
        let story = render(corgi(CorgiColor::Jeruk), Expr::Idle, Pose { tongue: Some(true), ..Pose::default() });
        assert!(pink(px(&story, 32, 52)));
        let shut = render(corgi(CorgiColor::Jeruk), Expr::Happy, Pose { tongue: Some(false), ..Pose::default() });
        assert_near(px(&shut, 32, 52), 0xFFFAF3);
    }

    #[test]
    fn the_merle_corgi_has_its_patches_and_a_dark_ear() {
        let img = render(corgi(CorgiColor::Merle), Expr::Idle, Pose::default());
        assert_near(px(&img, 15, 33), 0x4A5168); // the big patch over the left eye's corner
        assert_near(px(&img, 49, 37), 0x4A5168); // the small patch on the right cheek
        assert_near(px(&img, 53, 30), 0x4A5168); // the right ear is the patch colour
        assert_near(px(&img, 47, 24), 0x948494); // its inner ear: patch 45 % toward #EFC3C9
        assert_near(px(&img, 16, 20), 0xEFC3C9); // the left inner ear
        assert_near(px(&img, 10, 22), 0xA9B4C6); // the left ear is the coat
        assert_near(px(&img, 58, 18), corgi_ink(CorgiColor::Merle).fold);
    }

    #[test]
    fn the_folded_ear_stays_folded_in_every_face() {
        for c in [CorgiColor::Jeruk, CorgiColor::Merle] {
            let fold = corgi_ink(c).fold;
            for e in Expr::ALL {
                let img = render(corgi(c), e, Pose::default());
                let n = img.iter().filter(|&&p| [16, 8, 0].iter().all(|s| ((p >> s) & 0xFF).abs_diff((fold >> s) & 0xFF) <= 6)).count();
                assert!(n > 10, "{c:?} {e:?}: {n} fold pixels");
            }
        }
    }

    #[test]
    fn the_white_and_the_blush_slide_inside_the_head() {
        let look = corgi(CorgiColor::Jeruk);
        // 12 dip of eye slide at one px per unit: the face group slides 8.4.
        let far = render(look, Expr::Idle, Pose { eye_dx_dip: 12.0, ..Pose::default() });
        assert_near(px(&far, 58, 49), 0x000000); // the blush would be here, past the head's edge
        assert_near(px(&far, 22, 49), corgi_ink(CorgiColor::Jeruk).blush); // it moved
        assert_near(px(&far, 13, 49), 0xF5873A);
    }

    #[test]
    fn the_left_ear_twitches_while_the_eyes_are_shut() {
        let look = corgi(CorgiColor::Jeruk);
        let shut = Pose { blink: true, ..Pose::default() };
        let (open, closed) = (render(look, Expr::Idle, Pose::default()), render(look, Expr::Idle, shut));
        assert!(!region_eq(&open, &closed, 0..30, 0..26), "the left ear turned");
        assert!(region_eq(&open, &closed, 34..64, 0..26), "the right ear did not");
        // Sad's ears already droop: no twitch.
        assert!(region_eq(&render(look, Expr::Sad, Pose::default()), &render(look, Expr::Sad, shut), 0..64, 0..26));
    }

    #[test]
    fn the_ears_flap_and_the_paw_waves() {
        let look = corgi(CorgiColor::Karamel);
        let flap = Pose { ear_flap: crate::ui::robot::FLAP_DEG, ..Pose::default() };
        assert!(!region_eq(&render(look, Expr::Happy, Pose::default()), &render(look, Expr::Happy, flap), 0..64, 0..30));
        let wave = |w: f32| render(look, Expr::Wave, Pose { waving: true, wave: w, ..Pose::default() });
        assert_ne!(wave(-1.0), wave(1.0), "the paw swings");
        let idle = render(look, Expr::Idle, Pose::default());
        let ink = corgi_ink(CorgiColor::Karamel);
        let white = |p: u32| [16, 8, 0].iter().all(|s| ((p >> s) & 0xFF).abs_diff((ink.white >> s) & 0xFF) <= 6);
        assert!(wave(0.0).iter().zip(&idle).any(|(w, i)| w != i && white(*w)), "a white sock on the paw");
    }
```

Extend the existing tests:

```rust
    // the_cat_ignores_the_other_mascots_pose_fields: the corgi's fields too.
        let busy = Pose { flush: 1.0, hop_px: 0.0, waving: true, wave: 1.0, beat: 1.0, ear_flap: 26.0, tongue: Some(true), ..Pose::default() };
    // and, new lines at its end: the falk and the octopus ignore them as well.
        for look in [falk(FalkColor::Lutino), octopus(OctopusColor::Coral)] {
            let corgi_only = Pose { ear_flap: 26.0, tongue: Some(true), ..Pose::default() };
            assert_eq!(render(look, Expr::Idle, Pose::default()), render(look, Expr::Idle, corgi_only));
        }

    // still_paths_are_built_once_and_moving_arms_are_not_kept: before `let once`,
        for c in [CorgiColor::Jeruk, CorgiColor::Merle] {
            for e in [Expr::Typing, Expr::Happy, Expr::Wave] {
                render_on(&p, corgi(c), e, Pose::default());
            }
        }
    // and after `let once`, nothing new for a coat, a flap, a twitch, a look or a swing:
        for c in [CorgiColor::Krem, CorgiColor::Karamel] {
            let busy = Pose { ear_flap: 20.0, blink: true, eye_dx_dip: 4.0, waving: true, wave: 0.5, ..Pose::default() };
            for e in [Expr::Typing, Expr::Happy, Expr::Wave] {
                render_on(&p, corgi(c), e, busy);
            }
        }
```

- [ ] **Step 2: Run them, expect FAIL**

Run: `cargo test --locked -- mascot::tests::`
Expected: the six new tests FAIL on the placeholder's pixels (and `still_paths_are_built_once...` may pass already); the extended tests compile.

- [ ] **Step 3: Implement**

- `MascotShape::segments`: each new variant returns its const (`CorgiHead` -> `CORGI_HEAD`, ..., `CorgiMouth` -> `CORGI_MOUTH`).
- `paint_corgi_body`, in order (decision 4; sheet `head()`):
  1. For the left ear (`CorgiEarL`, `CorgiInL`) and the right ear (`CorgiEarR`, `CorgiInR`, `CorgiFlap`): `rt.SetTransform(&(corgi_ear_xf(left, ears) * *world))` with `ears = corgi_ears(expr, pose)`; fill the ear and stroke it `CORGI_EAR_STROKE` with `self.round` in its outer colour (left `ink.head`, right `ink.patch.unwrap_or(ink.head)`); fill the inner ear (left `ink.inner`, right `ink.patch.map_or(ink.inner, |p| mix(p, ink.inner, 0.45))`); on the right, fill and stroke the flap in `ink.fold`.
  2. `world`: fill `CorgiHead` in `ink.head`.
  3. `world`: `rt.PushLayer(&D2D1_LAYER_PARAMETERS { contentBounds: <infinite, as render.rs push_opacity>, geometricMask: ManuallyDrop::new(Some(head)), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: 1.0, opacityBrush: ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS_NONE }, None)`; drop the mask's `ManuallyDrop` after the push as `render.rs` `push_face_mask` does. The mask is in the transform in force at the push (`world`). Then: Merle only, each `CORGI_PATCHES` oval in `ink.patch` with `Matrix3x2::rotation_around(turn, (cx, cy)) * world`; then `muzzle`: the two `CORGI_BLUSH` ovals in `ink.blush`; the white in `ink.white`: `CorgiBlaze` and the four `CORGI_WHITE` ovals. `rt.PopLayer()`.
- `paint_corgi_face` (`muzzle`): if `tongue_out(expr, pose)` fill `CorgiTongue` in `CORGI_TONGUE_RGB`; stroke `CorgiMouth` `CORGI_MOUTH_W` round in `ink.nose`; fill `CorgiNose` in `ink.nose`.
- `paint_corgi_paw` (only called on `Expr::Wave`): `Matrix3x2::rotation_around(corgi_paw_turn(pose), CORGI_PAW_PIVOT) * world`; the `CORGI_PAW` oval in `ink.head`, then the `CORGI_SOCK` oval in `ink.white`.
- `paint_corgi_paws` (`fixed`): for each `PAWS[i]` the ellipse `(x, y - paw_lift[i], PAW_RX, PAW_RY)` in `ink.white` (make `PAW_RX`, `PAW_RY` `pub(super)` in `robot.rs` 2459-2460).
- `robot.rs` `paint`: compute `muzzle` beside `marks`; replace the foundation's corgi placeholder in the `match look.mascot` with `Mascot::Corgi => self.paint_corgi_body(rt, brush, look.corgi, expr, &pose, (&world, &muzzle), alpha)`; after the falk's beak: `if look.mascot == Mascot::Corgi { self.paint_corgi_face(rt, brush, look.corgi, expr, &pose, &muzzle, alpha); if expr == Expr::Wave { self.paint_corgi_paw(rt, brush, look.corgi, &pose, &world, alpha); } }`; in step 6: `if typing && look.mascot == Mascot::Corgi { self.paint_corgi_paws(rt, brush, look.corgi, pose.paw_lift, &fixed, alpha); }`. Update `paint`'s doc: "The falk, the octopus and the corgi paint their own body in place of the first three (`mascot`)".

- [ ] **Step 4: Run** `cargo test --locked -- mascot::tests::` and expect PASS (including `every_mascot_paints_every_face_and_accessory`).

- [ ] **Step 5: Commit**

```
git add src/ui/mascot.rs src/ui/robot.rs
git commit -F- <<'EOF'
feat(corgi): paint the corgi head, ears, marks, wave paw and typing paws

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

## Task A.4: Halo box and clamp outline

**Files:**
- Modify: `src/ui/mascot.rs` `mascot_box` (399-426: doc and the `Mascot::Corgi` arm the foundation stubbed).
- Modify: `src/ui/geometry.rs` tests: `body_outline` (1938-1979: doc and the `Mascot::Corgi` arm), `every_mascot_stays_in_the_notice_badge` (2095-2150: a flap loop beside `hops`), the idle-island family at 2392-2400 (`body_outline(m, &f, expr, &Pose::default(), 0.0)` becomes `&Pose { blink, ..Pose::default() }` so the twitch is checked).
- Test: `src/ui/mascot.rs` `mod tests`: `the_halo_box_holds_each_mascot` (927-940) gains the corgi; new `the_corgi_ink_stays_inside_its_outline`.

**Interfaces:**
- Consumes: `corgi_outline`, `FLAP_DEG`, `render_in`, `ink` (mascot.rs 999).
- Produces: `mascot_box(Mascot::Corgi, area, expr, pose)` = `corgi_outline(expr, pose)`'s box scaled into `area`, corner radius `HEAD.4 * k`; `body_outline(Mascot::Corgi, ..)` = `corgi_outline(expr, pose)`.

- [ ] **Step 1: Write the failing tests**

```rust
    // In the_halo_box_holds_each_mascot, before its end:
        let o = corgi_outline(Expr::Idle, &p);
        let (l, t, r, b) = o.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, q| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1)));
        let (c, cr) = mascot_box(Mascot::Corgi, area, Expr::Idle, &p);
        for (got, want) in [(c.x, 10.0 + l / 2.0), (c.y, t / 2.0), (c.x + c.w, 10.0 + r / 2.0), (c.y + c.h, b / 2.0), (cr, 8.5)] {
            assert!((got - want).abs() < 1e-4, "{got} {want}");
        }
        assert!(c.y < 4.0, "the ears are inside: {}", c.y);
        let (alert, _) = mascot_box(Mascot::Corgi, area, Expr::Alert, &p);
        assert!(alert.y < c.y, "the Alert ears stand taller");

    #[test]
    fn the_corgi_ink_stays_inside_its_outline() {
        // What the clamp tests read is what is painted: the outline's box
        // holds every pixel of ink, and is no more than 1.5 units looser.
        let p = painter();
        let (canvas, at) = (192, 64.0);
        let poses = [
            Pose::default(),
            Pose { blink: true, ..Pose::default() },
            Pose { ear_flap: crate::ui::robot::FLAP_DEG, ..Pose::default() },
        ];
        // Faces with nothing floating beside the head (no z's, notes, dots, heart, laptop).
        for c in [CorgiColor::Jeruk, CorgiColor::Merle] {
            for e in [Expr::Idle, Expr::Happy, Expr::Focus, Expr::Alert, Expr::Sad] {
                for pose in poses {
                    let o = corgi_outline(e, &pose);
                    let ob = o.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, q| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1)));
                    let face_bob = crate::ui::robot::face(e, false).bob;
                    let i = ink(&render_in(&p, corgi(c), e, pose, canvas, at), canvas, at);
                    let ob = (ob.0, ob.1 + face_bob, ob.2, ob.3 + face_bob);
                    assert!(i.0 >= ob.0 - 1.0 && i.1 >= ob.1 - 1.0 && i.2 <= ob.2 + 1.0 && i.3 <= ob.3 + 1.0, "{c:?} {e:?} {pose:?}: ink {i:?} leaves {ob:?}");
                    let slack = (i.0 - ob.0).max(i.1 - ob.1).max(ob.2 - i.2).max(ob.3 - i.3);
                    assert!(slack <= 1.5, "{c:?} {e:?}: ink {i:?} against {ob:?}");
                }
            }
        }
    }
```

In `geometry.rs`, `every_mascot_stays_in_the_notice_badge`: beside `let hops`, add `let flaps: &[f32] = if m == Mascot::Corgi { &[0.0, FLAP_DEG] } else { &[0.0] };`, loop `for &flap in flaps` inside `for &hop in hops`, and put `ear_flap: flap` in the `Pose`; the message names `flap {flap}`. Import `FLAP_DEG`.

- [ ] **Step 2: Run**

Run: `cargo test --locked -- the_halo_box_holds_each_mascot the_corgi_ink_stays_inside_its_outline every_mascot_stays_in_the_notice_badge robot_and_content_share_every_compact_shape geometry::tests::`
Expected: FAIL (`mascot_box` and `body_outline` are the foundation's stubs).

- [ ] **Step 3: Implement**

- `mascot_box`: `Mascot::Corgi => { let o = corgi_outline(expr, pose); <fold min/max over o> }`. Doc: "The corgi: its head, both ears at their pose (the flap and the twitch included) and the wave paw."
- `body_outline`: `Mascot::Corgi => corgi_outline(expr, pose)`; its doc names the corgi's head, ears and paw.

- [ ] **Step 4: Run** the filter of Step 2 and expect PASS. If a clamp family fails on the corgi body, do not move the clamp: find the failing face and size in the message, and tune in this order, recording each change in the commit body: (a) `CORGI_DANCE_DEG` down in steps of 1 (dance only); (b) `FLAP_DEG` down in steps of 2 (badge only); (c) `CORGI_TWITCH_DEG` down in steps of 2 (blink only). The Sad and Sleep table values are the owner's drawing and stay.

- [ ] **Step 5: Commit**

```
git add src/ui/mascot.rs src/ui/geometry.rs
git commit -F- <<'EOF'
feat(corgi): halo box and clamp outline with ears, flap, twitch and paw

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

## Task A.5: The corgi's accessory anchors

**Files:**
- Modify: `src/ui/cat_style.rs` `anchors` (the foundation's `Mascot::Corgi` arm, after the octopus's at ~253-262): `left`, `right`, `band`, and a comment per tuned value.
- Test: `src/ui/cat_style.rs` `mod tests`: `caps_sit_on_each_mascots_top` (2692-2702) gains the corgi's anchor pin.

**Interfaces:**
- Consumes: the contract's `top`, `tie` and the foundation's `hp` (7, 57, 42, 16.4; raised from 14.5 for `no_accessory_covers_a_faces_cream_extras`). Do not change them.
- Produces: `anchors(Mascot::Corgi)` = top (32, 26.5), left (17, 28), right (47, 28), band (52, 57), tie (32, 58), hp (7, 57, 42, 16.4), eye_lift 0.

- [ ] **Step 1: Write the failing test** (append to `caps_sit_on_each_mascots_top`)

```rust
        let c = anchors(Mascot::Corgi);
        assert_eq!((c.top, c.tie, c.hp, c.eye_lift), ((32.0, 26.5), (32.0, 58.0), (7.0, 57.0, 42.0, 16.4), 0.0));
        // The flower and the bow at the ears' bases, the scarf under the mouth.
        assert_eq!((c.left, c.right, c.band), ((17.0, 28.0), (47.0, 28.0), (52.0, 57.0)));
```

- [ ] **Step 2: Run** `cargo test --locked -- caps_sit_on_each_mascots_top` and expect FAIL (the falk's (20, 29), (44, 29), (48.5, 53.5)).

- [ ] **Step 3: Implement** the three values in the corgi arm.

- [ ] **Step 4: Run** `cargo test --locked -- cat_style::tests:: geometry::tests:: mascot::tests::` and expect PASS (the accessory clamp families in `geometry.rs` iterate `Mascot::ALL`: idle island, notice badge, dance, typing, every size 160 x 28 to 300 x 44, look -1..1). If one fails for Flower, Bow or Scarf on the corgi, move only that anchor 0.5 at a time toward the head's centre (flower right/down, bow left/down, band up, never above 51.5) until green, and write the final value and the failing family in the commit body (the integrator moves it into the memory note).

- [ ] **Step 5: Commit**

```
git add src/ui/cat_style.rs
git commit -F- <<'EOF'
feat(corgi): flower, bow and scarf anchors

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

## Task A.6: The corgi's peek face (mengecil jadi mata)

**Files:**
- Modify: `src/ui/peek_face.rs`: `PeekMark` (11-18: three variants), `PeekFace` (20-30: `fur`), `peek_face` (100-146: `plain` gets `fur: Vec::new()`, the corgi arm replaces the foundation's stub), `mark_boxes` (148-179: three arms).
- Modify: `src/ui/robot.rs` `fill_marks` (1783-1814: the corgi arms delegate).
- Modify: `src/ui/mascot.rs`: `pub(super) unsafe fn fill_corgi_mark(&self, rt: &ID2D1RenderTarget, brush: &ID2D1SolidColorBrush, alpha: f32, mark: PeekMark)` after `paint_corgi_paws`.
- Modify: `src/ui/render.rs` `paint_eyes_pill` (3545-3593): slide computed first; the fur painted under the outline mask, after the coat marks, before the edge.
- Test: `src/ui/peek_face.rs` tests: `every_coat_has_the_approved_face` (251-305), `the_accessory_does_not_change_the_face` (307-316: `for mascot in [Mascot::Cat, Mascot::Falk, Mascot::Octopus]` becomes `for &mascot in Mascot::ALL`), new tests after `the_coat_marks_paint_in_place` (427-437). `src/ui/geometry.rs`: `the_shrunk_eyes_stay_inside_the_pill` (~3499-3600: `looks`), new test after `the_falk_looks_a_little_less_far` (~3620-3650). `src/ui/render.rs` tests: new test after `the_face_shrinks_into_the_pill_and_leaves_nothing_once_there` (~7291-7325).

**Interfaces:**
- Consumes: `corgi_ink`, A.2's mini consts, `mascot_path` (A.3), `eyes_offset_in`, `eyes_area`.
- Produces: `PeekMark::CorgiFur { rgb }` (box `(15.0, 14.0, 49.0, 64.0)`), `PeekMark::CorgiNose { rgb }` (box `(29.5, 42.7, 34.5, 46.6)`), `PeekMark::CorgiMouth { rgb }` (box `(28.7, 45.8, 35.3, 50.2)`, the stroke's half width included); `PeekFace.fur`.

The corgi's peek face (decisions 5, 6):

```rust
        Mascot::Corgi => {
            let ink = corgi_ink(look.corgi);
            let coat_marks = ink.patch.map_or(Vec::new(), |p| CORGI_MINI_PATCHES.iter().map(|&(cx, cy, r)| dot(cx, cy, r, p)).collect());
            let mut face_marks: Vec<PeekMark> = CORGI_MINI_BLUSH.iter().map(|&(cx, cy)| dot(cx, cy, CORGI_MINI_BLUSH_R, ink.blush)).collect();
            face_marks.push(PeekMark::CorgiNose { rgb: ink.nose });
            PeekFace { face_marks, coat_marks, fur: vec![PeekMark::CorgiFur { rgb: ink.white }], ..plain(ink.head, look.eye_rgb(), Some(surface)) }
        }
```

- [ ] **Step 1: Write the failing tests**

```rust
    // every_coat_has_the_approved_face, before its end:
        for &corgi in CorgiColor::ALL {
            let f = peek_face(CatLook { corgi, ..look(Mascot::Corgi) }, SURFACE);
            let ink = corgi_ink(corgi);
            eq(&f, ink.head, EYES_DARK, Some(SURFACE));
            assert_eq!(f.face_marks, vec![dot(18.75, 44.0, 2.2, ink.blush), dot(45.25, 44.0, 2.2, ink.blush), PeekMark::CorgiNose { rgb: 0x33231C }]);
            assert_eq!(f.fur, vec![PeekMark::CorgiFur { rgb: ink.white }]);
            let patches = if corgi == CorgiColor::Merle {
                vec![dot(13.0, 33.0, 5.0, 0x4A5168), dot(51.0, 36.0, 3.5, 0x4A5168), dot(-8.0, 45.0, 4.2, 0x4A5168)]
            } else {
                vec![]
            };
            assert_eq!(f.coat_marks, patches, "{corgi:?}");
        }
        // Nobody else has fur.
        for m in [Mascot::Cat, Mascot::Falk, Mascot::Octopus] {
            assert!(peek_face(look(m), SURFACE).fur.is_empty());
        }

    #[test]
    fn the_corgi_mark_boxes_fit_the_pill_with_the_full_look_down() {
        let b = mark_boxes(&[PeekMark::CorgiNose { rgb: 0 }, PeekMark::CorgiMouth { rgb: 0 }, PeekMark::CorgiFur { rgb: 0 }]);
        let near = |a: (f32, f32, f32, f32), w: (f32, f32, f32, f32)| [a.0 - w.0, a.1 - w.1, a.2 - w.2, a.3 - w.3].iter().all(|d| d.abs() < 1e-3);
        assert!(near(b[0], (29.5, 42.7, 34.5, 46.6)), "{:?}", b[0]);
        assert!(near(b[1], (28.7, 45.8, 35.3, 50.2)), "{:?}", b[1]);
        assert!(near(b[2], (15.0, 14.0, 49.0, 64.0)), "{:?}", b[2]);
        // The pill's bottom is grid 48.75; the look goes 1.5 dip (1.875 units) down.
        assert!(b[0].3 + 1.5 / 0.8 <= 48.75);
    }

    #[test]
    fn the_shrunk_corgi_paints_its_mini_face() {
        let jeruk = CatLook { corgi: CorgiColor::Jeruk, ..look(Mascot::Corgi) };
        let img = eyes_of(jeruk, false);
        assert_near(px(&img, 24, 40), EYES_DARK);
        assert_near(px(&img, 18, 44), corgi_ink(CorgiColor::Jeruk).blush);
        assert_near(px(&img, 32, 44), 0x33231C); // the nose, 2.4 higher than on the head
        let face = peek_face(jeruk, SURFACE);
        let fur = render(|painter, rt, brush| {
            painter.paint_peek_marks(rt, brush, Rect { x: 0.0, y: 0.0, w: 64.0, h: 64.0 }, 1.0, &face.fur);
        });
        assert_near(px(&fur, 32, 20), 0xFFFAF3); // the strip up to the edge
        assert_near(px(&fur, 32, 33), 0xFFFAF3); // the blaze
        assert_near(px(&fur, 35, 46), 0xFFFAF3); // the muzzle, moved up
        assert_near(px(&fur, 40, 47), 0xFFFAF3); // a cheek
        assert_near(px(&fur, 20, 30), 0x000000); // nothing beside the blaze
    }
```

In `geometry.rs`, `the_shrunk_eyes_stay_inside_the_pill`: extend `looks` with the four corgi coats (`CatLook { mascot: Mascot::Corgi, corgi: c, ..CatLook::default() }` for `c` in `CorgiColor::ALL`), and its comment ("the blush and nose on the corgi"). New test:

```rust
    #[test]
    fn the_corgi_looks_nearly_as_far_as_the_cat() {
        use crate::pointer_watch::{EYES_LOOK_DOWN_DIP, EYES_LOOK_X_DIP};
        use crate::theme::{CorgiColor, Mascot};
        use crate::ui::cat_style::CatLook;
        use crate::ui::peek_face::peek_face;
        use crate::ui::robot::eyes_offset_in;
        let look = CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Jeruk, ..CatLook::default() };
        let marks = peek_face(look, 0).face_marks;
        for style in [Style::Pill, Style::Notch] {
            let pill = shape_sized(style, NotchSize::DEFAULT, ShapeKind::Eyes);
            let (x, _) = eyes_offset_in(style, pill, EYES_LOOK_X_DIP, 0.0, &marks);
            assert!(x >= 3.0 && x <= EYES_LOOK_X_DIP, "{style:?} {x}");
            let (_, y) = eyes_offset_in(style, pill, 0.0, EYES_LOOK_DOWN_DIP, &marks);
            assert!(y >= 1.4, "{style:?} {y}");
        }
    }
```

In `render.rs` tests, modelled on `the_face_shrinks_into_the_pill_and_leaves_nothing_once_there` (same `with_frame_tweaked`, `painted`, `rgb_at` helpers, Plain notch style):

```rust
    #[test]
    fn the_shrunk_corgi_shows_its_muzzle_inside_the_pill_only() {
        use crate::theme::{CorgiColor, Mascot};
        use crate::ui::geometry::{NotchSize, shape_sized};
        let look = CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Jeruk, ..CatLook::default() };
        let pill = shape_sized(Style::Notch, NotchSize::DEFAULT, ShapeKind::Eyes);
        let dip = (crate::ui::geometry::WINDOW_W, pill.y + pill.h + 4.0);
        let mut r = renderer();
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let px = with_frame_tweaked(None, Some("12:34".into()), Some(robot), 1.0, |f| {
            f.cat = look;
            f.eyes = true;
            f.peek_mix = 1.0;
            f.transit.content_alpha = 1.0;
        }, |frame| {
            r.palette = frame.palette;
            r.cat.set(frame.cat);
            painted(&mut r, dip, |r| r.paint_island(Style::Notch, pill, frame).unwrap())
        });
        let k = r.scale;
        let cx = pill.x + pill.w / 2.0;
        // The muzzle: right of the nose, 1.5 dip above the pill's bottom edge.
        assert!(near_rgb(rgb_at(&px, k, cx + 3.0, pill.y + 12.5), 0xFFFAF3, 8));
        // The cheeks run off the bottom: clipped, nothing white under the pill.
        assert!(!near_rgb(rgb_at(&px, k, cx + 3.0, pill.y + pill.h + 1.5), 0xFFFAF3, 40));
    }
```

- [ ] **Step 2: Run**

Run: `cargo test --locked -- peek_face::tests:: the_shrunk_eyes_stay_inside_the_pill the_corgi_looks_nearly_as_far_as_the_cat the_shrunk_corgi_shows_its_muzzle_inside_the_pill_only`
Expected: FAIL to compile (`PeekMark::CorgiNose`, `PeekFace.fur` unknown).

- [ ] **Step 3: Implement**

- `PeekMark` variants with docs: `CorgiFur` "The corgi's white: the blaze with its strip up past the top edge, the muzzle, the cheeks and the chin. Runs off the pill and the notch; painted under the island outline's mask and never clamped (`PeekFace::fur`)." `CorgiNose` "The corgi's nose, `CORGI_MINI_DY` higher than on the head." `CorgiMouth` "The corgi's "w" mouth, as high as the nose moved; Jadi muka only."
- `PeekFace.fur` with doc "Slide with the look like `face_marks`, but run off the edge: painted under the island outline's mask, never part of the clamp (the corgi's white)."
- `mark_boxes`: the three literal boxes from the Interfaces line, each as a `const` in `peek_face.rs` with a one-line doc of how it was measured (control points, mouth stroke 0.6 each side).
- `fill_marks` (robot.rs): `PeekMark::CorgiFur { .. } | PeekMark::CorgiNose { .. } | PeekMark::CorgiMouth { .. } => self.fill_corgi_mark(rt, brush, alpha, *mark)`.
- `fill_corgi_mark` (mascot.rs): reads the current transform `t`; `CorgiFur`: `FillRectangle` of `CORGI_STRIP`, `CorgiBlaze`, the chin and cheek ovals of `CORGI_WHITE` as they are, and the muzzle oval `(32, 47.6 + CORGI_MINI_DY, 5, 4.5)`; `CorgiNose`: `CorgiNose` path under `Matrix3x2::translation(0.0, CORGI_MINI_DY) * t`; `CorgiMouth`: `CorgiMouth` path stroked `CORGI_MOUTH_W` round under the same; restore `t`.
- `paint_eyes_pill` (render.rs): move `let (dx, dy) = eyes_offset_in(..)` above the mask block; the block runs when `!face.coat_marks.is_empty() || !face.fur.is_empty() || face.edge.is_some()`; after the coat marks: `self.robot.paint_peek_marks(&target.rt, &target.brush, eyes_area((cx + dx, cy + dy)), alpha, &face.fur);` then the edge. Update the comment: "the coat marks, the fur (slid with the eyes) and the edge run under the outline mask alone".

- [ ] **Step 4: Run** the filter of Step 2 and expect PASS. If `the_shrunk_eyes_stay_inside_the_pill` fails on the corgi's blush at the pill's rounded ends, lower `CORGI_MINI_BLUSH_R` by 0.2 (not below 1.8) and update the expected dots; record it in the commit body.

- [ ] **Step 5: Commit**

```
git add src/ui/peek_face.rs src/ui/robot.rs src/ui/mascot.rs src/ui/render.rs src/ui/geometry.rs
git commit -F- <<'EOF'
feat(corgi): the shrunk notch shows the corgi's mini face

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

## Task A.7: Jadi muka for the corgi

**Files:**
- Modify: `src/ui/robot.rs`: `FaceBoxKind` (855-865: `Fur`), `face_coat` (877-898: corgi arm), new `face_notch_marks` after `face_coat`, `face_boxes` (908-941: fur and `face_notch_marks`), `paint_face` (1657-1768: fur after the coat marks, `face_notch_marks` for the face marks; doc).
- Modify: `src/ui/cat_style.rs` `colours_under_box` (1003-1020: the fur counts where it reaches the piece).
- Modify: `src/ui/geometry.rs` tests: `face_looks` (2527-2543: the Merle corgi), the two containment loops that skip `FaceBoxKind::Patch` (2601, 2898) skip `FaceBoxKind::Fur` too (the clock check stays for both).
- Test: `src/ui/peek_face.rs` tests (its `render` helper): new `the_corgi_face_notch_paints_blaze_nose_and_mouth`. `src/ui/cat_style.rs` tests: new `a_piece_on_the_corgis_white_is_edged_against_it` after `a_piece_on_a_calico_patch_is_edged_against_the_patch` (2066-2098).

**Interfaces:**
- Consumes: A.6's `PeekFace.fur`, `PeekMark::CorgiMouth`, `mark_boxes`.
- Produces: `FaceBoxKind::Fur`; `pub fn face_notch_marks(look: CatLook) -> Vec<PeekMark>`; `face_coat(corgi)` = Merle's mini patches as `FaceBoxKind::Patch`.

- [ ] **Step 1: Write the failing tests**

```rust
    // peek_face.rs tests
    #[test]
    fn the_corgi_face_notch_paints_blaze_nose_and_mouth() {
        use crate::ui::robot::{Expr, Pose};
        let face = |c| {
            let look = CatLook { corgi: c, ..look(Mascot::Corgi) };
            // Scale 1.25: one grid unit per px, the eyes' centre at (32, 40).
            render(|painter, rt, brush| {
                painter.paint_face(rt, brush, (32.0, 40.0), 1.25, Expr::Idle, &Pose::default(), look, 1.0).unwrap();
            })
        };
        let img = face(CorgiColor::Jeruk);
        assert_near(px(&img, 32, 20), 0xFFFAF3); // the blaze runs up to the top
        assert_near(px(&img, 24, 40), EYES_DARK);
        assert_near(px(&img, 32, 44), 0x33231C); // the nose
        assert_near(px(&img, 18, 44), corgi_ink(CorgiColor::Jeruk).blush);
        assert_near(px(&img, 35, 46), 0xFFFAF3); // the muzzle beside the mouth
        assert!((px(&img, 32, 47) >> 16) < 0xC0, "the mouth's stem darkens the muzzle");
        let merle = face(CorgiColor::Merle);
        assert_near(px(&merle, 13, 33), 0x4A5168); // a patch, fixed to the face
    }

    // cat_style.rs tests
    #[test]
    fn a_piece_on_the_corgis_white_is_edged_against_it() {
        use crate::theme::CorgiColor;
        let corgi = CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Jeruk, ..CatLook::default() };
        let white = crate::ui::mascot::corgi_ink(CorgiColor::Jeruk).white;
        // The Sailor brim runs along the top edge over the blaze's strip.
        let (shape, eyes, unit) = idle_face(crate::config::Style::Notch, crate::ui::geometry::NotchSize::DEFAULT, CatAccessory::Sailor);
        let brim = face_pieces(CatAccessory::Sailor, ShapeKind::Idle, shape, eyes, unit);
        assert!(brim.iter().filter(|p| !p.inner).any(|p| p.colours_under(corgi).contains(&white)));
        // An earcup at the notch's end does not reach it.
        let (shape, eyes, unit) = idle_face(crate::config::Style::Notch, crate::ui::geometry::NotchSize::DEFAULT, CatAccessory::Headphone);
        let cups = face_pieces(CatAccessory::Headphone, ShapeKind::Idle, shape, eyes, unit);
        assert!(cups.iter().filter(|p| !p.inner).all(|p| !p.colours_under(corgi).contains(&white)));
    }
```

- [ ] **Step 2: Run**

Run: `cargo test --locked -- the_corgi_face_notch_paints_blaze_nose_and_mouth a_piece_on_the_corgis_white_is_edged_against_it the_face_stays_inside_every_compact_notch every_face_accessory_stays_inside_the_notch face_pieces_hold_3_to_1_or_have_an_edge`
Expected: the two new tests FAIL (no fur, no mouth on the face; `colours_under` has no white); the containment tests FAIL on the corgi's fur boxes once `face_looks` has the corgi.

- [ ] **Step 3: Implement**

- `FaceBoxKind::Fur` with doc "Slides with the look and runs off the outline, which clips it; never clamped (the corgi's white)."
- `face_coat`: `Mascot::Corgi => peek_face(look, 0).coat_marks.into_iter().map(|m| (m, FaceBoxKind::Patch)).collect()`; doc names Merle's patches.
- `pub fn face_notch_marks(look: CatLook) -> Vec<PeekMark>`: `let mut v = peek_face(look, 0).face_marks; if look.mascot == Mascot::Corgi { v.push(PeekMark::CorgiMouth { rgb: corgi_ink(look.corgi).nose }); } v`. Doc: "the mouth shows on the face notch only".
- `face_boxes`: `mark_boxes(&face_notch_marks(look))` in place of `peek_face(look, 0).face_marks`; then `for b in mark_boxes(&peek_face(look, 0).fur) { push(b, slide, FaceBoxKind::Fur); }`.
- `paint_face`: after the coat marks, `rt.SetTransform(&marks); self.fill_marks(rt, brush, alpha, &face.fur);` then `self.fill_marks(rt, brush, alpha, &face_notch_marks(look));` in place of `&face.face_marks`. Doc: "the coat's marks fixed to the face (calico patches, octopus spots, Merle's patches), the corgi's white, the cheeks, beak, blush, nose and mouth, then ...".
- `colours_under_box`: after the patches, `for (i, m) in peek_face(look, 0).fur.iter().enumerate()` take `mark_boxes(&[*m])[0]` placed like the patches (`ex + (x - 32) * u`, `ey + (y - 40) * u`) and push the mark's `rgb` when its box overlaps `(l, t, r, b)`. Doc: "and the corgi's white where its box reaches".
- `geometry.rs`: `face_looks` gets `CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Merle, ..CatLook::default() }` and its doc "Merle's patches, the corgi's white and mouth"; the two `if b.kind == FaceBoxKind::Patch { continue; }` become `if matches!(b.kind, FaceBoxKind::Patch | FaceBoxKind::Fur) { continue; }`, placed after the clock check (move the clock assertion above the `continue`).

- [ ] **Step 4: Run** the filter of Step 2 plus `cargo test --locked -- render::tests:: cat_style::tests::` and expect PASS. If `the_face_stays_inside_every_compact_notch` fails on the corgi mouth at a 28 dip notch, raise the mini face by changing `CORGI_MINI_DY` in steps of -0.2 (not past -3.2), update the boxes in `peek_face.rs` and their tests, and record the value in the commit body.

- [ ] **Step 5: Commit**

```
git add src/ui/robot.rs src/ui/cat_style.rs src/ui/geometry.rs src/ui/peek_face.rs
git commit -F- <<'EOF'
feat(corgi): Jadi muka with the blaze to the top, nose, mouth and blush

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

## Task A.8: Notch tint (Gradasi)

**Files:**
- Modify: `src/ui/notch_colour.rs` `tint` (52-70: the corgi arm the foundation stubbed).
- Test: `src/ui/notch_colour.rs` tests `there_are_eleven_coats_and_six_surfaces` (225-229) and `the_tint_table_matches_the_spec` (231-260).

**Interfaces:**
- Consumes: `corgi_ink`.
- Produces: `tint(corgi look, true, _)` = `corgi_ink(look.corgi).head`.

- [ ] **Step 1: Write the failing test**

```rust
    // the_tint_table_matches_the_spec, after the octopus loop:
        let corgi = |c| CatLook { mascot: Mascot::Corgi, corgi: c, ..CatLook::default() };
        assert_eq!(on(corgi(CorgiColor::Jeruk)), 0xF5873A);
        assert_eq!(on(corgi(CorgiColor::Karamel)), 0xDB9450);
        assert_eq!(on(corgi(CorgiColor::Merle)), 0xA9B4C6);
        assert_eq!(on(corgi(CorgiColor::Krem)), 0xEEC68C);
    // there_are_eleven_coats_and_six_surfaces: rename to there_are_fifteen_coats_and_six_surfaces, assert 15.
```

- [ ] **Step 2: Run** `cargo test --locked -- notch_colour::tests::` and expect FAIL on the corgi tints.

- [ ] **Step 3: Implement** `Mascot::Corgi => corgi_ink(look.corgi).head`; the doc's colour list names "the corgi its head colour".

- [ ] **Step 4: Run** `cargo test --locked -- notch_colour::tests::` and expect PASS: the existing sweeps (every coat x six surfaces x both caps; every face fill at 4.5:1 ink) now include the four corgi coats. All four take espresso ink (measured: Jeruk 7.5:1, Karamel 7.5:1, Merle 8.9:1, Krem 11.7:1).

- [ ] **Step 5: Commit**

```
git add src/ui/notch_colour.rs
git commit -F- <<'EOF'
feat(corgi): Gradasi tint per corgi coat

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

## Task A.9: Settings: the fourth tile, corgi swatches, picking a corgi coat

**Files:**
- Modify: `src/ui/settings_controls.rs`: `CoatDot` (68-76: `patch`), `falk_dot` (78-90: `patch: None`), new `corgi_dot` after it, `coat_swatch` (1341-1357: the corgi arm and the patch circle).
- Modify, only if the foundation has not wired a corgi coat click: `src/ui/settings.rs` (`Action` ~191, `apply` ~665, Hit -> Action ~2798, the Hit list ~3196, the island-applied list ~5011), `src/ui/settings_layout.rs` (`Hit` ~457, `coat_hit` 2819-2825, `State` ~1547 `corgi_color`), `src/app.rs` (`SettingsAction` handling ~7379). Copy the `OctopusColor` lines at each place.
- Test: `src/ui/settings_controls.rs` tests after `falk_coat_dots_keep_lutino_and_white_face_and_set_kuning_apart` (2436-2451); `src/ui/settings_layout.rs` `the_maskot_page_offers_three_mascots_and_their_coats` (12696-12718 only: track B edits lines 12729 and 12759-12771 of the same test, so keep the name and touch nothing below 12718); `src/ui/settings.rs` `picking_a_mascot_keeps_each_coat` (5396-5407).

**Interfaces:**
- Consumes: `corgi_ink`, `Coat::Corgi`, `CorgiColor`.
- Produces: `CoatDot { rgb, centre, patch: Option<(u32, f32, f32, f32)> }` (patch colour, centre offset x and y and radius, each a fraction of the dot's radius); `fn corgi_dot(c: CorgiColor) -> CoatDot` (head colour; Merle a patch `(0x4A5168, 0.32, -0.28, 0.42)`).

- [ ] **Step 1: Write the failing tests**

```rust
    // settings_controls.rs
    #[test]
    fn corgi_coat_dots_are_the_head_colour_and_merle_shows_a_patch() {
        use crate::theme::CorgiColor;
        use crate::ui::notch_colour::contrast;
        for (c, rgb) in [(CorgiColor::Jeruk, 0xF5873A), (CorgiColor::Karamel, 0xDB9450), (CorgiColor::Krem, 0xEEC68C)] {
            assert_eq!(corgi_dot(c), CoatDot { rgb, centre: None, patch: None });
        }
        let m = corgi_dot(CorgiColor::Merle);
        assert_eq!(m, CoatDot { rgb: 0xA9B4C6, centre: None, patch: Some((0x4A5168, 0.32, -0.28, 0.42)) });
        let (_, dx, dy, r) = m.patch.unwrap();
        assert!((dx * dx + dy * dy).sqrt() + r < 0.9, "the patch stays inside the dot and its hairline");
        assert!(contrast(0x4A5168, 0xA9B4C6) >= 3.0, "the patch reads on the coat");
        // At the 22 px swatch the patch is at least 4 px across.
        assert!(crate::ui::settings_layout::SWATCH * r >= 4.0);
    }

    // settings_layout.rs, the_maskot_page_offers_three_mascots_and_their_coats:
    //   State gains `corgi_color: CorgiColor::Merle,` beside `octopus_color`;
    //   `assert_eq!(tiles.len(), 3);` becomes `assert_eq!(tiles.len(), 4);`
    //   the `want` match gains `Mascot::Corgi => 4,`.

    // settings.rs, picking_a_mascot_keeps_each_coat, at its end:
        m.apply(Action::CorgiColor(CorgiColor::Merle));
        m.apply(Action::Mascot(Mascot::Corgi));
        assert_eq!(m.coat(), Coat::Corgi(CorgiColor::Merle));
        m.apply(Action::Mascot(Mascot::Octopus));
        assert_eq!(m.coat(), Coat::Octopus(OctopusColor::Red));
        m.apply(Action::Mascot(Mascot::Corgi));
        assert_eq!(m.coat(), Coat::Corgi(CorgiColor::Merle), "the corgi keeps its own coat");
```

- [ ] **Step 2: Run**

Run: `cargo test --locked -- corgi_coat_dots_are_the_head_colour the_maskot_page_offers picking_a_mascot_keeps_each_coat`
Expected: FAIL to compile (`corgi_dot`, `CoatDot.patch`; `Action::CorgiColor` if the foundation did not add it).

- [ ] **Step 3: Implement**

- `CoatDot.patch` with doc; `falk_dot` and the octopus arm get `patch: None`.
- `fn corgi_dot(c: theme::CorgiColor) -> CoatDot { let ink = super::mascot::corgi_ink(c); CoatDot { rgb: ink.head, centre: None, patch: ink.patch.map(|p| (p, 0.32, -0.28, 0.42)) } }` with a doc ("Merle's dot shows one of its patches, top right, like the head").
- `coat_swatch`: `Coat::Corgi(c) => corgi_dot(c)`; after the centre: `if let Some((rgb, dx, dy, k)) = dot.patch { let r = r.w / 2.0; self.circle(cx + dx * r, cy + dy * r, r * k, rgb, 1.0); }`; the hairline `coat_edge` stays last (light card: full `secondary`, so every corgi swatch has its edge).
- If `Action::CorgiColor` does not exist: add `CorgiColor(CorgiColor)` to `Action`, `Hit`, `SettingsAction` and each list, copying the `OctopusColor` lines (`apply` sets `self.corgi_color`; `coat_hit` maps `Coat::Corgi(c) => Hit::CorgiColor(c)`; the app writes `config.corgi_color` and repaints, as for the octopus).

- [ ] **Step 4: Run** `cargo test --locked -- settings_controls::tests:: settings_layout::tests:: settings::tests::` and expect PASS (four mascot tiles at 54 + 10 dip fit the card at 720 x 520 and 1400 x 900 with no overlap, the corgi's four swatches, the click maps).

- [ ] **Step 5: Commit**

```
git add src/ui/settings_controls.rs src/ui/settings_layout.rs src/ui/settings.rs src/app.rs
git commit -F- <<'EOF'
feat(corgi): Settings tile, coat swatches with Merle's patch, coat click

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

(Leave out `src/app.rs` and `src/ui/settings.rs` from `git add` if they did not change.)

## Task A.10: Demo: `DI_CORGI_COLOR`, `maskot-corgi`, all coats, extras

**Files:**
- Modify: `src/ui/demo.rs`: module doc (57-146: `DI_CORGI_COLOR`, `maskot-corgi`, the extras sheet's two corgi cells), `demo_look` (2697-2708: read `DI_CORGI_COLOR` if the foundation did not), `SCENES` (after `maskot-gurita`, ~2213).
- Modify: `src/ui/render.rs` (debug only): `paint_all_colors_sheet` (1631-1695: `Mascot::ALL`, eight per row), `paint_extras_sheet` (1697-1760: two corgi cells, four columns).
- Test: `src/ui/demo.rs` `demo_look_reads_the_mascot_env` (5939-5965) and a new `maskot_corgi_is_a_faces_sheet` after it.

**Interfaces:**
- Consumes: `CorgiColor::from_name`, `Sheet::FacesOf`, `FLAP_DEG`.
- Produces: `DI_CORGI_COLOR` (`jeruk`, `karamel`, `merle`, `krem`; unknown or missing is Jeruk); scene `maskot-corgi` (`Sheet::FacesOf(Mascot::Corgi)`).

- [ ] **Step 1: Write the failing tests**

```rust
    // demo_look_reads_the_mascot_env, before the "Unknown or missing" block:
        let look = demo_look(env(&[("DI_MASCOT", "corgi"), ("DI_CORGI_COLOR", "merle")]));
        assert_eq!(look, CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Merle, ..CatLook::default() });
    // and in the unknown block: ("DI_CORGI_COLOR", "husky") still gives CatLook::default().

    #[test]
    fn maskot_corgi_is_a_faces_sheet() {
        let s = SCENES.iter().find(|s| s.name == "maskot-corgi").expect("the scene");
        assert!(matches!(s.sheet, Sheet::FacesOf(Mascot::Corgi)));
        let at = |name| SCENES.iter().position(|s| s.name == name).unwrap();
        assert_eq!(at("maskot-corgi"), at("maskot-gurita") + 1);
    }
```

- [ ] **Step 2: Run** `cargo test --locked -- demo_look_reads_the_mascot_env maskot_corgi_is_a_faces_sheet` and expect FAIL (no scene; `DI_CORGI_COLOR` unread if the foundation left the default).

- [ ] **Step 3: Implement**

- `demo_look`: `corgi: CorgiColor::from_name(&get("DI_CORGI_COLOR")).unwrap_or_default(),` and its doc lists the variable.
- `SCENES`: `Scene { name: "maskot-corgi", sheet: Sheet::FacesOf(Mascot::Corgi), ..BASE },` right after `maskot-gurita`.
- `paint_all_colors_sheet`: `Mascot::ALL.iter().copied().flat_map(Coat::all_of)` (15 coats); `let per_row = coats.len().div_ceil(2);` (8); rows stay 2 and the three faces keep their size; doc "every coat of the four mascots, eight to a row".
- `paint_extras_sheet`: cells become `[(..); 7]`: the five as they are, then `(Mascot::Corgi, Expr::Happy, Pose { ear_flap: FLAP_DEG, ..Pose::default() }, "corgi ear flap")` and `(Mascot::Corgi, Expr::Wave, wave, "corgi wave")`; four columns (`col = (card.w - 24.0) / 4.0`, `(row, c) = (i / 4, i % 4)`); doc names the two corgi cells.
- Module doc: `DI_MASCOT` gains `corgi`; `DI_CORGI_COLOR`; `--demo-robot` also runs `maskot-corgi`; `maskot-warna` shows the four mascots' 15 coats; `maskot-ekstra` gains the corgi's ear flap and wave.

- [ ] **Step 4: Run** `cargo test --locked -- demo::tests:: render::tests::` and expect PASS. Then look at the sheets once (debug build, no test): `$env:DI_MASCOT='corgi'; $env:DI_CORGI_COLOR='merle'; cargo run -- --demo-robot` with `DI_DEMO_STEP=maskot-corgi`, `maskot-warna`, `maskot-ekstra`, `peek-eyes`, and `DI_NOTCH_STYLE=face` on `bata-kosong`; stop any installed copy first (`Stop-Process -Name vale, dynamic-island`). Note anything that reads wrong in the hand-back report; do not tune by eye here.

- [ ] **Step 5: Commit**

```
git add src/ui/demo.rs src/ui/render.rs
git commit -F- <<'EOF'
feat(corgi): demo scene, all-coats sheet and extras cells for the corgi

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

## Task A.11: Full suite and clean up

**Files:** none new; `target/test-tmp` removed.

- [ ] **Step 1: Run** `cargo test --locked` (the whole suite, once). Expected: PASS, test count about 40 above the foundation's.
- [ ] **Step 2: Fix** anything red with `superpowers:systematic-debugging`; a clamp failure is tuned only by the rules in Tasks A.4, A.5, A.6 and A.7, each tuned value written in that commit body.
- [ ] **Step 3: Clean up** `Remove-Item -Recurse -Force target/test-tmp` ([[test-tmp-leak]]); `git status` shows nothing but committed work.
- [ ] **Step 4: Commit** only if Step 2 changed files:

```
git add <changed files>
git commit -F- <<'EOF'
fix(corgi): <what the full suite caught>

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

- [ ] **Step 5: Hand back** to the integrator: the commits, every tuned value (anchors, flap, twitch, dance, mini face) with the test that forced it, and the hand-check list below.

## Hand-check list for the owner (from this part)

- Each coat at 28 and 44 dip, solid and see-through: the folded ear reads as a puppy ear, not a fox; the blush and the white at notch size; Jeruk and Karamel side by side in Settings (both read at 1.0:1 luminance, only the hue differs).
- The ear flap on a real "Claude selesai", the greeting wave paw, the blink twitch on the idle notch.
- The peek pill on a white title bar (the surface edge under the white muzzle) and Jadi muka with the bow tie or bandana over the mini nose and mouth (the tie sits where the mouth is on every mascot's face notch).
- Settings in both themes: four mascot tiles, Merle's patch dot.
