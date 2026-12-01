# Corgi mascot, part D: body and stories

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The corgi's side-view body (bean torso, rump, tail stub, clipped whites, two-segment legs with socks, trot, poses, turning, growing, the hanging rump) and its three stories, Zoomies, Ambil angka and Pantat di lubang, in the pool, in both island styles, with demo scenes.

**Branch:** `corgi-d`, cut from the foundation commit on `corgi` (worktree under `.claude/worktrees/`).

**Depends on:** part 0 (foundation). Consumes its `Mascot::Corgi`, `CorgiColor` (with `ALL`), `CatLook.corgi`, `CorgiInk` / `corgi_ink`, `Story::{Zoomies, AmbilAngka, PantatLubang}` (`mascot`, `needs_clock` only `AmbilAngka`, `secs` 8.6 / 8.6 / 7.6, `warm(Corgi) = Zoomies`), `ALL: [Story; 13]`, the placeholder `shot()` arm and the foundation's corgi skips in the story tests. The corgi head is the app painter's (`Draw::Head`); nothing here reads its pixels.

**Reference:** `docs/design/maskot-corgi.html` (`rig`, `headFollow`, `body`, `stageSvg`, `path`, the three `at(t)`). Sheet units: the stage is in dip with the head grid at `S = 26/64`, which is exactly the app's `ROBOT_COMPACT / GRID`, so every sheet dip offset applies as is. Sheet times are ms; this plan uses seconds.

## Interfaces produced

```rust
// src/ui/play/stories/mod.rs
pub struct MascotShot { /* .., */ pub flush: f32, pub ear_flap: f32, pub alpha: f32 }
// ear_flap: extra outward turn of the corgi's ears, degrees, both ears (negative folds them
// back); the other mascots ignore it. REST: 0.0. near_rest counts it.
// MascotShot::pose(base) sets  ear_flap: base.ear_flap + self.ear_flap
pub mod zoomies; pub mod ambil_angka; pub mod pantat_lubang;   // pub fn shot(stage: &Stage) -> Shot
mod corgi_cast;                                                // shared staging, see below
// ready(): + Story::Zoomies | Story::AmbilAngka | Story::PantatLubang
// shot():  the three dispatch to their modules

// src/ui/robot.rs
pub struct Pose { /* .., */ pub bare_octopus: bool, pub ear_flap: f32 }   // MERGE POINT with A

// src/ui/play/art/corgi.rs   (pure: pose and coat in, Draws out, the head's 64-unit grid,
//                             facing right, feet on FLOOR_Y)
pub const FLOOR_Y: f32 = 74.0;
pub const HEAD_DX: f32 = 4.0;                 // the figure's head sits 4 units right of its origin, x face
pub const GROW_PIVOT: (f32, f32) = (34.0, 60.0);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyPose { pub phase: f32, pub gait: f32, pub speed: f32, pub sploot: f32, pub bow: f32,
                      pub sit: f32, pub wiggle: f32, pub wag: bool, pub t: f32 }
impl BodyPose { pub const STAND: BodyPose; }  // all 0 / false but speed 0.6
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig { pub bob: f32, pub front_drop: f32, pub rear_drop: f32, pub f_p: f32, pub r_p: f32, pub tilt_deg: f32 }
pub fn rig(p: &BodyPose) -> Rig;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow { pub dy: f32, pub flap: f32 }
pub fn head_follow(p: &BodyPose) -> Follow;
pub fn torso() -> Vec<Seg>;
pub fn body_clip() -> Vec<Seg>;               // torso + rump circle, both figures wound the same way
pub fn body(p: &BodyPose, ink: CorgiInk) -> Vec<Draw>;          // 9 items, see Task D.3
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure { pub face: f32, pub grow: f32, pub pose: BodyPose, pub head_dy: f32, pub head: MascotShot }
pub fn grow_scale(grow: f32) -> f32;
pub fn head_point(f: &Figure) -> (f32, f32);
pub fn mouth_point(f: &Figure) -> (f32, f32);
pub fn figure_items(f: &Figure, ink: CorgiInk) -> (Draw /* body */, Draw /* head */);
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RumpPose { pub wig: f32, pub paddle: f32, pub kick: f32 }
pub fn rump(p: &RumpPose, ink: CorgiInk) -> Vec<Draw>;

// src/ui/play/stories/corgi_cast.rs   (child of stories, so it uses super::kept)
pub(super) fn seg(t: f32, a: f32, b: f32) -> f32;              // the sheet's quadratic in-out segment
pub(super) struct Lane { pub unit: f32, pub left: f32, pub right: f32, pub rest: (f32, f32), pub top: f32, pub floor: f32 }
pub(super) fn lane(style: Style, s: ShapeRect, room: IdleLayout) -> Option<Lane>;
pub(super) struct Walk { pub x: f32, pub face: f32, pub gait: f32, pub phase: f32 }
pub(super) fn walk(t: f32, stops: &[(f32, f32, f32)], stride: f32) -> Walk;
pub(super) struct Cast { pub show: f32, pub x: f32, pub lift: f32, pub fig: Figure }
pub(super) struct Cue { pub head: (f32, f32), pub mouth: (f32, f32), pub turn: f32 }
pub(super) fn cast(out: &mut Shot, lane: &Lane, m: &Matrix3x2, a: f32, c: &Cast, ink: CorgiInk) -> Cue;

// src/ui/demo.rs
DemoPlay::Zoomies(f32), DemoPlay::AmbilAngka(f32), DemoPlay::PantatLubang(f32), DemoPlay::CorgiBody
// scenes bata-play-zoomies-turn (1.85), bata-play-zoomies-sploot (5.5), bata-play-ambil-bow (2.55),
// bata-play-ambil-carry (3.8), bata-play-pantat-wiggle (3.0), bata-play-pantat-kick (4.75),
// bata-play-corgi-body
```

## How each story reads (both styles)

| Story | Clock | Notch | Pill |
|---|---|---|---|
| Zoomies | on or off | The island swings about the screen edge's middle at each turn (`swing_deg`), the sploot dents the lip. Without the clock the right stop is the island's right end. | The same `swing_deg`, which the Pill turns about its centre: it sways at each turn. The figure rides the turn through `rigid`. |
| Ambil angka | needed | As the sheet. | The same: the digit's flight and the toss stay inside the floating Pill; the tossed arc may rise past its top (the Inside layer is loose, as a toss should be). |
| Pantat di lubang | on or off | As the sheet. | The same: the head sinks through the Pill's floor (cut by the island clip), the rump hangs under the floating Pill, cut where the island is and clipped above the island's top so nothing shows over it. |

The island never moves while a slot head shows (the slot head is not drawn under `rigid`): Zoomies swings only while the figure has the slot (slot `Empty`); Pantat never moves the island, it only dents it.

## Rules every corgi story keeps

- Timeline at `t = min(beat.t, beat.cut_at)`; `Shot::rest` at `t <= 0`, `t >= secs` and `alpha == 0`.
- Placement only from `stage.room()` (via `lane`) and the island `ShapeRect`; no hard-coded window positions.
- Fades by wind-down time (`kept`), never by alpha bands: island `kept(a, 0.0, 0.58)`, figure `kept(a, 0.15, 0.73)`, face `kept(a, 0.4, 1.0)`, slot-head moves `kept(a, 0.0, 0.7)`, digits and the rump `kept(a, 0.0, 0.6)`.
- One mascot: the figure takes the slot over in place (`SHOW_IN`, its head fading in over the identical slot head, then `Slot::Empty`), hands it back in place (`SHOW_OUT`); the body grows only after `SHOW_IN` and is gone before `SHOW_OUT`.
- No new timer or thread; nothing here runs outside a play.

## Parallel safety

Tasks D.1 to D.9 run in order on `corgi-d`. Then three lanes run in parallel, each in its own worktree branched from the D.9 commit, each touching **only its own file**:

| Lane | Tasks | Only file touched |
|---|---|---|
| Z | D.10, D.11 | `src/ui/play/stories/zoomies.rs` |
| A | D.12, D.13 | `src/ui/play/stories/ambil_angka.rs` |
| P | D.14, D.15 | `src/ui/play/stories/pantat_lubang.rs` |

D.8 creates the three files as stubs and wires `mod` lines, `shot()` and the demo before the split, so no lane edits `stories/mod.rs`, `trigger.rs`, `demo.rs` or `art/corgi.rs`. If a lane needs an art or cast change, it stops and the change lands on `corgi-d` first (then the lanes rebase). Lanes merge back into `corgi-d` in any order (no overlapping hunks), then D.16 (`ready()`, the silent tests) and D.17 run on `corgi-d`.

Shared files and the hunks part D adds (for the integrator merging into `corgi` after A and B):

- `src/ui/play/stories/mod.rs`: `MascotShot` (field, `REST`, `pose`), `near_rest`'s `off` list, four test literals (D.1); `mod` lines and `shot()` arms (D.8); `ready()`, `every_story_is_ready`, removal of `the_corgi_stories_rest_until_their_timelines_land` (D.16).
- `src/ui/robot.rs`: one `Pose` field (D.1). **Merge point with A.**
- `src/ui/render.rs`: five `MascotShot` test literals and the head-bounds loop (D.1). **Merge point with A** (see "Conflicts").
- `src/ui/demo.rs`: two `MascotShot` literals (D.1); `DemoPlay`, `demo_play` arms, scenes, `SCENES` length, look match, header doc, one test (D.9). **Merge point with A** (A adds `maskot-corgi`; the `SCENES` length is the sum).
- `src/ui/play/art/{cat,falk,octopus}.rs`, `stories/maling_angka.rs`: test or fixture literals (D.1).
- `src/ui/play/trigger.rs` tests and `src/ui/settings_layout.rs:8771` (D.16).

---

### Task D.1: The corgi's ear flap reaches the head from a story

**Files:**
- Modify: `src/ui/play/stories/mod.rs` (line numbers at `1bffca3`; the foundation shifts them a little): `MascotShot` field after `flush` (`:485-487`), `REST` (`:496-510`), `pose` (`:513-524`), `near_rest` `off` array (`:833-836`); test literals `:1417-1431`, `:1444-1458`, `:1470-1484`, `:1515-1529`; new tests in `mod tests`.
- Modify: `src/ui/robot.rs` `Pose` (`:176-232`): one field after `bare_octopus`.
- Modify (add `ear_flap: 0.0,` after the `flush` line of each full literal): `src/ui/play/stories/maling_angka.rs:172-174` and `:478-480`; `src/ui/play/art/cat.rs:383-385`; `src/ui/play/art/falk.rs:380-382`; `src/ui/play/art/octopus.rs:113-115`; `src/ui/render.rs:8511`, `:8580`, `:8640`, `:8724`, `:8804`; `src/ui/demo.rs:1183`, `:1322`, `:1356`. Plus any further full literal the compiler names (note its file:line in the commit message).
- Modify: `src/ui/render.rs` `a_head_part_stays_inside_its_bounds` (`:8566`): the `(expr, crest)` loop.

**Interfaces:**
- Consumes: `MascotShot`, `Pose`, `near_rest`, `at_rest`.
- Produces: `MascotShot.ear_flap: f32` (REST 0.0); `Pose.ear_flap: f32` (Default 0.0); `MascotShot::pose` maps `ear_flap: base.ear_flap + self.ear_flap`.

- [ ] **Step 1: Write the failing tests** in `stories/mod.rs` `mod tests`:

```rust
#[test]
fn a_shots_ear_flap_adds_to_the_apps_and_rest_has_none() {
    assert_eq!(MascotShot::REST.ear_flap, 0.0);
    assert_eq!(MascotShot::REST.pose(Pose::default()).ear_flap, 0.0);
    let flap = MascotShot { ear_flap: 22.0, ..MascotShot::REST };
    assert_eq!(flap.pose(Pose::default()).ear_flap, 22.0);
    // The app's own flap (a happy notice) stays under the story's.
    let base = Pose { ear_flap: 5.0, lift_px: 2.0, ..Pose::default() };
    assert_eq!(flap.pose(base).ear_flap, 27.0);
    // Nothing else of the pose changes.
    assert_eq!(Pose { ear_flap: 0.0, ..flap.pose(base) }, Pose { ear_flap: 0.0, ..MascotShot::REST.pose(base) });
}

#[test]
fn a_flapping_slot_head_is_not_at_rest() {
    let s = crate::ui::play::testing::shape(Style::Notch, 190.0, 34.0);
    let rest = Shot::rest(Style::Notch, s);
    let flap = |v: f32| Shot { slot: Slot::Story(MascotShot { ear_flap: v, ..MascotShot::REST }), ..rest.clone() };
    assert!(near_rest(&flap(2e-3), 1e-3).is_err());
    assert!(near_rest(&flap(5e-4), 1e-3).is_ok());
    assert!(at_rest(Style::Notch, &flap(0.0)).is_ok());
    assert!(at_rest(Style::Notch, &flap(1.0)).is_err());
}
```

- [ ] **Step 2: Run** `cargo test --locked ear_flap` and `cargo test --locked a_flapping_slot_head`. Expected: FAIL to compile (`ear_flap` / `ear_flap` unknown).

- [ ] **Step 3: Implement.**
  - `robot.rs` `Pose`, after `bare_octopus`: `/// The corgi's ears turned outward this many degrees more than its face turns them (both ears; negative folds them back): a story's flap. The other mascots ignore it.` `pub ear_flap: f32,`
  - `MascotShot`, after `flush`: `/// The corgi's ears flapped outward this many degrees more (both ears, negative folds them back), added to the app's own. The other mascots ignore it.` `pub ear_flap: f32,`; `REST` gets `ear_flap: 0.0,`; `pose` gets `ear_flap: base.ear_flap + self.ear_flap,`.
  - `near_rest`: append `m.ear_flap` to the `off` array.
  - Every full literal listed above: `ear_flap: 0.0,` after its `flush` line.
  - `a_head_part_stays_inside_its_bounds`: the loop becomes `for (expr, crest, flap) in [(Expr::Idle, 1.0, 0.0), (Expr::Alert, 1.75, 26.0), (Expr::Happy, 0.7, -16.0)]` and the literal gets `ear_flap: flap,` (the stories flap up to 22 outward and fold up to 16 back; the others ignore it, so their cases are unchanged).

- [ ] **Step 4: Run** `cargo test --locked ear_flap`, `cargo test --locked a_flapping_slot_head`, `cargo test --locked a_head_part_stays_inside_its_bounds`, `cargo test --locked stories`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/mod.rs src/ui/robot.rs src/ui/play/stories/maling_angka.rs src/ui/play/art/cat.rs src/ui/play/art/falk.rs src/ui/play/art/octopus.rs src/ui/render.rs src/ui/demo.rs
git commit -m "feat(play): a story can flap the corgi's ears (MascotShot.ear_flap)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.2: The body rig: bounce, breathing, poses and the head that follows

**Files:**
- Create: `src/ui/play/art/corgi.rs` (module doc, consts, `BodyPose`, `Rig`, `rig`, `Follow`, `head_follow`, tests).
- Modify: `src/ui/play/art/mod.rs:5-8` add `pub mod corgi;` and "the corgi's side-view body" to the module doc.

**Interfaces:**
- Consumes: nothing new.
- Produces: `FLOOR_Y`, `HEAD_DX`, `GROW_PIVOT`, `BodyPose` (+ `STAND`), `Rig`, `rig`, `Follow`, `head_follow` as in "Interfaces produced".

The sheet's `moving` becomes `gait` (0 still, 1 trotting) so a walk can ease the legs in and out instead of snapping them (`walk` gives it, Task D.6). At `gait` 0 or 1 every value is the sheet's.

- [ ] **Step 1: Write the failing tests** (`mod tests` in `corgi.rs`, with `fn close(a: f32, b: f32) { assert!((a - b).abs() < 1e-4, "{a} != {b}") }`):

```rust
#[test]
fn standing_still_it_breathes_and_the_head_follows_half() {
    let p = BodyPose { t: 0.7 * std::f32::consts::FRAC_PI_2, ..BodyPose::STAND };
    let r = rig(&p);
    close(r.bob, 0.35);
    close(r.front_drop, 0.0);
    close(r.rear_drop, 0.0);
    let h = head_follow(&p);
    close(h.dy, 0.175);
    close(h.flap, 0.0);
}

#[test]
fn trotting_it_bounces_twice_a_stride_and_the_ears_swing_late() {
    let p = BodyPose { phase: std::f32::consts::FRAC_PI_2, gait: 1.0, speed: 1.0, ..BodyPose::STAND };
    close(rig(&p).bob, -1.7);
    let h = head_follow(&p);
    close(h.dy, -0.504_586);
    close(h.flap, -3.894_183);
    // Half in, half the bounce and half the breath (0 at t 0).
    close(rig(&BodyPose { gait: 0.5, ..p }).bob, -0.85);
}

#[test]
fn the_poses_drop_the_chest_and_the_rump() {
    let drops = |p: BodyPose| { let r = rig(&p); (r.front_drop, r.rear_drop) };
    // Sploot: the chest first, then the rump.
    let (f, r) = drops(BodyPose { sploot: 0.3, ..BodyPose::STAND });
    close(f, 3.5); close(r, 0.0);
    let (f, r) = drops(BodyPose { sploot: 1.0, ..BodyPose::STAND });
    close(f, 7.0); close(r, 6.0);
    // Play bow: front down, rump up. Sit: rump down.
    let (f, r) = drops(BodyPose { bow: 1.0, ..BodyPose::STAND });
    close(f, 7.0); close(r, -3.0);
    let (f, r) = drops(BodyPose { sit: 1.0, ..BodyPose::STAND });
    close(f, 0.0); close(r, 6.0);
    close(rig(&BodyPose { sploot: 1.0, ..BodyPose::STAND }).tilt_deg, 0.924_045);
    close(rig(&BodyPose { bow: 1.0, ..BodyPose::STAND }).tilt_deg, 9.162_347);
    // The head goes down with the chest.
    close(head_follow(&BodyPose { sploot: 1.0, ..BodyPose::STAND }).dy, 5.95);
}
```

- [ ] **Step 2: Run** `cargo test --locked art::corgi`. Expected: FAIL to compile (module missing).

- [ ] **Step 3: Implement** in `corgi.rs` (doc: ported from `docs/design/maskot-corgi.html` `rig`, `headFollow`, `body`; pure; the head is `Draw::Head`). `BodyPose::STAND = BodyPose { phase: 0.0, gait: 0.0, speed: 0.6, sploot: 0.0, bow: 0.0, sit: 0.0, wiggle: 0.0, wag: false, t: 0.0 }` (`t` in seconds). `rig`:
  - `f_p = (sploot / 0.6).clamp(0, 1)`, `r_p = ((sploot - 0.35) / 0.65).clamp(0, 1)`
  - `bob = gait * -(0.6 + 1.1 * speed) * phase.sin().abs() + (1 - gait) * 0.35 * (t / 0.7).sin()`
  - `front_drop = 7 f_p + 7 bow`, `rear_drop = 6 r_p + 6 sit - 3 bow`, `tilt_deg = (front_drop - rear_drop).atan2(62).to_degrees()`

  `head_follow`: `dy = 0.85 front_drop + gait * (0.55 bob + 0.6 sin(2 phase - 0.8)) + (1 - gait) * 0.5 bob`; `flap = gait * (4 + 6 speed) * sin(2 phase + 0.4)`. Mark items `#[cfg_attr(not(test), allow(dead_code))]` until the stories use them.

- [ ] **Step 4: Run** `cargo test --locked art::corgi`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/art/corgi.rs src/ui/play/art/mod.rs
git commit -m "feat(play): the corgi body rig (bounce, breathing, sploot, bow, sit)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.3: The side-view body: torso, rump, tail stub, whites, legs

**Files:**
- Modify: `src/ui/play/art/corgi.rs` (add `torso`, `body_clip`, `body`, private `leg`, `gait_of`, `ccw_circle`; tests).

**Interfaces:**
- Consumes: `rig` (D.2); `crate::ui::play::stories::{Draw, circle_segs}`; `crate::ui::mascot::{CorgiInk, corgi_ink, mix}`; `crate::theme::CorgiColor`; `crate::ui::robot::Seg`.
- Produces: `torso() -> Vec<Seg>`, `body_clip() -> Vec<Seg>`, `body(p: &BodyPose, ink: CorgiInk) -> Vec<Draw>`.

`body` returns nine `Draw`s, bottom first: `[0]` far rear upper, `[1]` far rear sock, `[2]` far front upper, `[3]` far front sock, `[4]` the torso `Group`, `[5]` near rear upper, `[6]` near rear sock, `[7]` near front upper, `[8]` near front sock.

- [ ] **Step 1: Write the failing tests:**

```rust
/// The last point of a stroke: a sock's foot.
fn end(d: &Draw) -> (f32, f32) {
    let Draw::Stroke { path, .. } = d else { panic!("{d:?}") };
    match path.last() { Some(Seg::Line(x, y)) => (*x, *y), other => panic!("{other:?}") }
}
fn near(p: (f32, f32), q: (f32, f32)) { assert!((p.0 - q.0).abs() < 1e-3 && (p.1 - q.1).abs() < 1e-3, "{p:?} != {q:?}") }
/// Every fill colour, groups and clips opened.
fn fills(d: &Draw, out: &mut Vec<u32>) {
    match d {
        Draw::Fill { rgb, .. } | Draw::Ellipse { rgb, .. } => out.push(*rgb),
        Draw::Group { items, .. } | Draw::Clipped { items, .. } => items.iter().for_each(|i| fills(i, out)),
        _ => {}
    }
}
/// Twice the signed area of each figure of `path` by its end points.
fn areas(path: &[Seg]) -> Vec<f32> { /* shoelace over Move/Line/Quad/Cubic end points, one value per figure */ }

#[test]
fn standing_the_feet_rest_on_the_floor() {
    let b = body(&BodyPose::STAND, corgi_ink(CorgiColor::Jeruk));
    assert_eq!(b.len(), 9);
    assert!(matches!(b[4], Draw::Group { .. }));
    for i in [1, 3, 6, 8] {
        let r = b[i].bounds();
        assert!((r.y + r.h - FLOOR_Y).abs() < 1e-3, "leg {i}: {r:?}");
    }
}

#[test]
fn the_trot_moves_the_legs_in_diagonal_pairs() {
    let p = BodyPose { phase: std::f32::consts::FRAC_PI_2, gait: 1.0, speed: 0.6, ..BodyPose::STAND };
    let b = body(&p, corgi_ink(CorgiColor::Jeruk));
    // Near front with far rear (back), near rear with far front (forward).
    near(end(&b[8]), (18.236_84, 67.128_79));
    near(end(&b[1]), (-21.763_16, 67.128_79));
    near(end(&b[6]), (-16.236_84, 67.128_79));
    near(end(&b[3]), (39.763_16, 67.128_79));
}

#[test]
fn a_leg_swinging_forward_bends_its_knee() {
    let p = BodyPose { phase: std::f32::consts::PI, gait: 1.0, speed: 0.6, ..BodyPose::STAND };
    let b = body(&p, corgi_ink(CorgiColor::Jeruk));
    let Draw::Stroke { path, .. } = &b[7] else { panic!() };
    assert!(matches!(path[1], Seg::Line(x, y) if (x - 25.0).abs() < 1e-3 && (y - 62.5).abs() < 1e-3), "{path:?}");
    near(end(&b[8]), (19.426_41, 67.518_48));
    near(end(&b[3]), (33.0, 70.0));
}

#[test]
fn the_far_legs_are_shaded_and_every_leg_has_a_white_sock() {
    let ink = corgi_ink(CorgiColor::Karamel);
    let b = body(&BodyPose::STAND, ink);
    let rgb = |d: &Draw| match d { Draw::Stroke { rgb, width, .. } => { assert_eq!(*width, 8.0); *rgb } _ => panic!("{d:?}") };
    assert_eq!([rgb(&b[0]), rgb(&b[2])], [mix(ink.head, 0, 0.2); 2]);
    assert_eq!([rgb(&b[1]), rgb(&b[3])], [mix(ink.white, 0, 0.12); 2]);
    assert_eq!([rgb(&b[5]), rgb(&b[7])], [ink.head; 2]);
    assert_eq!([rgb(&b[6]), rgb(&b[8])], [ink.white; 2]);
}

#[test]
fn the_body_wears_every_coat() {
    for c in CorgiColor::ALL.iter().copied() {
        let ink = corgi_ink(c);
        let mut rgb = Vec::new();
        body(&BodyPose::STAND, ink).iter().for_each(|d| fills(d, &mut rgb));
        assert!(rgb.contains(&ink.head) && rgb.contains(&ink.white), "{c:?}: {rgb:x?}");
        assert_eq!(ink.patch.is_some_and(|p| rgb.contains(&p)), ink.patch.is_some(), "{c:?}");
    }
}

#[test]
fn the_whites_and_the_patches_are_cut_to_the_body() {
    // Both figures of the clip turn the same way, so nonzero fills their overlap.
    let a = areas(&body_clip());
    assert_eq!(a.len(), 2);
    assert!(a[0] * a[1] > 0.0, "{a:?}");
    // Every clipped group in the torso is cut by exactly that clip.
    let b = body(&BodyPose::STAND, corgi_ink(CorgiColor::Merle));
    let mut clips = 0;
    fn walk(d: &Draw, n: &mut usize) {
        match d {
            Draw::Clipped { clip, .. } => { assert_eq!(*clip, body_clip()); *n += 1 }
            Draw::Group { items, .. } => items.iter().for_each(|i| walk(i, n)),
            _ => {}
        }
    }
    walk(&b[4], &mut clips);
    assert_eq!(clips, 2, "the Merle patches and the whites");
}

#[test]
fn nothing_pokes_out_under_the_chin() {
    let p = crate::ui::play::stories::path_box(&torso(), 0.0);
    assert!(p.x + p.w <= 45.0 + 1e-4, "{p:?}");
    for pose in [BodyPose::STAND, BodyPose { sploot: 1.0, ..BodyPose::STAND }] {
        let r = body(&pose, corgi_ink(CorgiColor::Jeruk))[4].bounds();
        assert!(r.x + r.w <= 46.0, "{pose:?}: {r:?}");
    }
}
```

(`path_box` is `pub(crate)` in `stories/mod.rs`; `Draw::bounds` of a `Group` measures its items at unit 1, which is the grid here.)

- [ ] **Step 2: Run** `cargo test --locked art::corgi`. Expected: FAIL to compile (`body`, `torso`, `body_clip` missing).

- [ ] **Step 3: Implement** (values from the sheet's `body`):
  - `torso()`: `Move(38, 41)`, `Cubic(22, 37, -6, 37, -20, 40)`, `Cubic(-30, 42, -34, 50, -32, 58)`, `Cubic(-30, 65, -22, 67, -14, 67)`, `Cubic(0, 68, 18, 68, 30, 67)`, `Cubic(39, 66, 45, 61, 45, 53)`, `Cubic(45, 47, 42, 43, 38, 41)`, `Close`.
  - `ccw_circle(c, r)`: `circle_segs(c, r)` with every point's y mirrored about `c.1` (`y -> 2 c.1 - y`), which reverses its turn. `body_clip()`: `torso()` then `ccw_circle((-24, 52), 14)` (the torso turns the other way from `circle_segs`; the test pins it).
  - `gait_of(r: &Rig-inputs, off)`: `A = 16 + 18 speed`, `B = 30 + 30 speed`; `(gait * A * sin(phase + off), gait * B * max(0, -cos(phase + off)))`. Near front and far rear take `off = 0`, far front and near rear `off = PI`.
  - `leg(x0, y0, a, b, col, sock) -> [Draw; 2]`: `ra = a.to_radians()`, `rb = (a + b).to_radians()`; knee `(x0 - 7.5 sin ra, y0 + 7.5 cos ra)`, foot `(knee.x - 7.5 sin rb, knee.y + 7.5 cos rb)`, mid = halfway knee to foot; `Stroke { [Move(x0, y0), Line(knee), Line(mid)], col, 8.0 }`, `Stroke { [Move(mid), Line(foot)], sock, 8.0 }`.
  - Pose on the gait: `front_a(a) = a - 80 f_p - 42 bow`; `rear_a(a) = a + 88 r_p - 58 sit`; `rear_b(b) = b (1 - r_p) + 118 sit`; front knee `b (1 - f_p)`. Hips: `y_f = 55 + bob + front_drop`, `y_r = 55 + bob + rear_drop`. Far legs at x -15 (rear) and 33 (front), colours `mix(head, 0x000000, 0.2)` / `mix(white, 0x000000, 0.12)`; near legs at x -23 (rear) and 25 (front), `head` / `white`.
  - Torso `[4]`: `ty = bob + (front_drop + rear_drop) / 2 - 3`; `breath = (1 - gait) * 0.012 * sin(t / 0.65)`; `wag_deg = if wag { 22 sin(t / 0.085) } else { lerp(6 sin(t / 0.4), 22 sin(t / 0.085), gait) }`. `Group { at: (8, 56 + ty), rot_deg: tilt_deg, scale: (1, 1), pivot: (8, 56), items: [Group { at: (8, 62), rot_deg: 0, scale: (1, 1 + breath), pivot: (8, 62), items: inner }] }` where `inner` is, in order: the rump `Group { at: (-14, 60), rot_deg: 7 wiggle, scale (1, 1), pivot (-14, 60), items: [Group { at: (-35, 46), rot_deg: wag_deg, pivot (-35, 46), items: [Ellipse (-39, 43.5) r (5.6, 4.6) head] }, Ellipse (-24, 52) r (14, 14) head] }`; `Fill { torso(), head }`; for Merle `Clipped { body_clip(), [Ellipse (-10, 44) r (9, 5), Ellipse (-28, 53) r (5, 4), Ellipse (13, 43) r (5, 3)] in patch }`; `Clipped { body_clip(), [Ellipse (-29, 61) r (8.5, 6.5), Ellipse (8, 67) r (24, 4), Ellipse (38, 58) r (10, 9)] in white }`.

- [ ] **Step 4: Run** `cargo test --locked art::corgi`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/art/corgi.rs
git commit -m "feat(play): the corgi side-view body (legs with socks, trot, clipped whites)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.4: The figure: body turning under a front-facing head, growing from under the chin

**Files:**
- Modify: `src/ui/play/art/corgi.rs` (`Figure`, `grow_scale`, `head_point`, `mouth_point`, `figure_items`; tests).

**Interfaces:**
- Consumes: `body`, `head_follow`, `MascotShot`.
- Produces: `Figure`, `grow_scale`, `head_point`, `mouth_point`, `figure_items` as in "Interfaces produced".

- [ ] **Step 1: Write the failing tests:**

```rust
fn fig(face: f32, grow: f32, pose: BodyPose) -> Figure {
    Figure { face, grow, pose, head_dy: 0.0, head: MascotShot { glance: (2.5, 0.0), ear_flap: 5.0, ..MascotShot::REST } }
}

#[test]
fn the_body_grows_from_under_the_chin_with_a_small_overshoot() {
    assert!((grow_scale(0.0) - 0.35).abs() < 1e-5);
    assert_eq!(grow_scale(1.0), 1.0);
    assert!((grow_scale(0.5) - 1.016_25).abs() < 1e-5);
    assert!((0..=1000).all(|i| grow_scale(i as f32 / 1000.0) <= 1.035));
    let (b, _) = figure_items(&fig(1.0, 0.0, BodyPose::STAND), corgi_ink(CorgiColor::Jeruk));
    let Draw::Group { items, .. } = &b else { panic!() };
    assert!(matches!(items[0], Draw::Group { at, pivot, scale, .. } if at == GROW_PIVOT && pivot == GROW_PIVOT && (scale.0 - 0.35).abs() < 1e-5 && scale.0 == scale.1));
}

#[test]
fn the_body_turns_under_a_front_facing_head() {
    for (face, x) in [(1.0, 36.0), (0.0, 32.0), (-1.0, 28.0), (-0.5, 30.0)] {
        let (b, h) = figure_items(&fig(face, 1.0, BodyPose::STAND), corgi_ink(CorgiColor::Jeruk));
        assert!(matches!(b, Draw::Group { at, pivot, scale, rot_deg, .. } if at == (32.0, 0.0) && pivot == (32.0, 0.0) && scale == (face, 1.0) && rot_deg == 0.0), "{face}");
        let Draw::Head { at, shot } = h else { panic!() };
        assert!((at.0 - x).abs() < 1e-5 && (at.1 - 40.0).abs() < 1e-5, "{face}: {at:?}");
        // Never turned: the head stays the app's front-facing one; its look turns with the body.
        assert_eq!(shot.rot_deg, 0.0);
        assert!((shot.glance.0 - 2.5 * face).abs() < 1e-5, "{face}: {:?}", shot.glance);
    }
}

#[test]
fn the_head_follows_the_trot_and_its_ears_swing() {
    let p = BodyPose { phase: std::f32::consts::FRAC_PI_2, gait: 1.0, speed: 1.0, ..BodyPose::STAND };
    let f = fig(1.0, 1.0, p);
    let (_, h) = figure_items(&f, corgi_ink(CorgiColor::Jeruk));
    let Draw::Head { at, shot } = h else { panic!() };
    assert!((at.1 - (40.0 - 0.504_586)).abs() < 1e-4, "{at:?}");
    assert!((shot.ear_flap - (5.0 - 3.894_183)).abs() < 1e-4, "{}", shot.ear_flap);
    assert_eq!(head_point(&f), at);
}

#[test]
fn the_mouth_is_right_of_the_nose_where_it_carries_a_digit() {
    assert_eq!(mouth_point(&fig(1.0, 1.0, BodyPose::STAND)), (54.0, 54.0));
    assert_eq!(mouth_point(&fig(-1.0, 1.0, BodyPose::STAND)), (10.0, 54.0));
    let lifted = Figure { head_dy: -2.0, ..fig(1.0, 1.0, BodyPose::STAND) };
    assert_eq!(mouth_point(&lifted), (54.0, 52.0));
}
```

- [ ] **Step 2: Run** `cargo test --locked art::corgi`. Expected: FAIL to compile.

- [ ] **Step 3: Implement.**
  - `grow_scale(g)`: `if g >= 1 { 1 } else { 0.35 + 0.65 * (1 + 2.2 (g - 1)^3 + 1.2 (g - 1)^2) }` (the sheet's).
  - `head_point(f) = (32 + HEAD_DX * f.face, 40 + head_follow(&f.pose).dy + f.head_dy)`; `mouth_point(f) = (32 + 22 * f.face, 54 + head_follow(&f.pose).dy + f.head_dy)` (a clock digit lying in the mouth, its centre right of the nose).
  - `figure_items(f, ink)`: body = `Group { at: (32, 0), rot_deg: 0, scale: (f.face, 1), pivot: (32, 0), items: [Group { at: GROW_PIVOT, rot_deg: 0, scale: (gs, gs), pivot: GROW_PIVOT, items: body(&f.pose, ink) }] }` with `gs = grow_scale(f.grow)`; head = `Draw::Head { at: head_point(f), shot: MascotShot { ear_flap: f.head.ear_flap + head_follow(&f.pose).flap, glance: (f.head.glance.0.abs() * f.face, f.head.glance.1), ..f.head } }`. The body's own fade (`clamp(2 grow)`) is the caller's part alpha, not here.

- [ ] **Step 4: Run** `cargo test --locked art::corgi`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/art/corgi.rs
git commit -m "feat(play): the corgi figure turns under its head and grows from the chin

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.5: The rump stuck in a hole, with paddling hind legs

**Files:**
- Modify: `src/ui/play/art/corgi.rs` (`RumpPose`, `rump`, private `round_rect`; tests).

**Interfaces:**
- Consumes: `CorgiInk`.
- Produces: `RumpPose { wig, paddle, kick }`, `rump(p, ink) -> Vec<Draw>` on its own grid (origin at the rump's top centre, legs down), as the sheet's `front` group draws it before its `translate/scale/rotate`.

`rump` items in order: `[0]` left leg `Group`, `[1]` right leg `Group`, `[2]` back `Fill` (rounded rect x -15, y -4, 30 x 20, r 6), `[3]`, `[4]` haunches (`Ellipse` (-10, 20) and (10, 20), r 13.5), Merle only: two patches ((9, 16) r (7, 5), (-8, 5) r (4, 3)), then the whites ((-9, 27) and (9, 27), r (8, 6.5)), last the tail `Group`.

- [ ] **Step 1: Write the failing tests:**

```rust
fn leg_of(d: &Draw) -> (f32, &Vec<Draw>) {
    let Draw::Group { rot_deg, items, .. } = d else { panic!("{d:?}") };
    (*rot_deg, items)
}

#[test]
fn the_hind_legs_paddle_in_turns() {
    let ink = corgi_ink(CorgiColor::Jeruk);
    let r = rump(&RumpPose { paddle: std::f32::consts::FRAC_PI_2, ..RumpPose::default() }, ink);
    assert!((leg_of(&r[0]).0 - 34.0).abs() < 1e-4 && (leg_of(&r[1]).0 + 34.0).abs() < 1e-4);
    let r = rump(&RumpPose::default(), ink);
    assert!((leg_of(&r[0]).0 - 14.0).abs() < 1e-4 && (leg_of(&r[1]).0 + 14.0).abs() < 1e-4);
    // Each leg turns about its hip, (x, 22).
    assert!(matches!(r[0], Draw::Group { at, pivot, .. } if at == (-17.0, 22.0) && pivot == (-17.0, 22.0)));
    assert!(matches!(r[1], Draw::Group { at, pivot, .. } if at == (17.0, 22.0) && pivot == (17.0, 22.0)));
}

#[test]
fn a_kick_stretches_the_legs_by_five() {
    let ink = corgi_ink(CorgiColor::Jeruk);
    let bottom = |k: f32| { let r = rump(&RumpPose { kick: k, ..RumpPose::default() }, ink); let (_, items) = leg_of(&r[0]); let b = items[0].bounds(); b.y + b.h };
    assert!((bottom(1.0) - bottom(0.0) - 5.0).abs() < 1e-4);
    assert!((bottom(0.0) - 40.0).abs() < 1e-4, "a leg is the sheet's 20-unit rect from y 20");
}

#[test]
fn the_tail_stub_wags_with_the_wiggle() {
    let ink = corgi_ink(CorgiColor::Jeruk);
    for (wig, rot, cy) in [(0.0, 0.0, 33.5), (1.0, 30.0, 35.0), (-0.5, -15.0, 34.25)] {
        let r = rump(&RumpPose { wig, ..RumpPose::default() }, ink);
        let Draw::Group { rot_deg, pivot, items, .. } = r.last().unwrap() else { panic!() };
        assert!((rot_deg - rot).abs() < 1e-4 && *pivot == (0.0, 30.0), "{wig}");
        assert!(matches!(items[0], Draw::Ellipse { c, .. } if (c.1 - cy).abs() < 1e-4), "{wig}");
    }
}

#[test]
fn the_rump_wears_every_coat() {
    for c in CorgiColor::ALL.iter().copied() {
        let ink = corgi_ink(c);
        let mut rgb = Vec::new();
        rump(&RumpPose::default(), ink).iter().for_each(|d| fills(d, &mut rgb));
        assert!(rgb.contains(&ink.head) && rgb.contains(&ink.white), "{c:?}");
        assert_eq!(ink.patch.is_some_and(|p| rgb.contains(&p)), ink.patch.is_some(), "{c:?}");
    }
}
```

- [ ] **Step 2: Run** `cargo test --locked art::corgi`. Expected: FAIL to compile.

- [ ] **Step 3: Implement** (the sheet's `lubang` `front`): leg angles `14 + 20 sin(paddle)` (left, x -17) and `-14 + 20 sin(paddle + PI)` (right, x 17); a leg is `Group { at: (x, 22), rot_deg: angle, scale (1, 1), pivot (x, 22), items: [Stroke { [Move(x, 24), Line(x, 36 + 5 kick)], head, 8.0 }, Ellipse { c: (x, 36.5 + 5 kick), r: (4.0, 3.5), white }] }` (the sheet's rx-4 rect as a round-capped stroke, its rx-3.5 sock as an ellipse). `round_rect(x, y, w, h, r)`: `Move(x + r, y)`, `Line(x + w - r, y)`, `Quad(x + w, y, x + w, y + r)`, `Line(x + w, y + h - r)`, `Quad(x + w, y + h, x + w - r, y + h)`, `Line(x + r, y + h)`, `Quad(x, y + h, x, y + h - r)`, `Line(x, y + r)`, `Quad(x, y, x + r, y)`, `Close`. Tail: `Group { at: (0, 30), rot_deg: 30 wig, scale (1, 1), pivot (0, 30), items: [Ellipse { c: (0, 33.5 + 1.5 |wig|), r: (4.6, 3.8), head }] }`. The `rotate(wig * 8)` of the whole rump is the story's group.

- [ ] **Step 4: Run** `cargo test --locked art::corgi`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/art/corgi.rs
git commit -m "feat(play): the corgi rump stuck in a hole, hind legs paddling

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.6: Walking stops and the lane on the island

**Files:**
- Create: `src/ui/play/stories/corgi_cast.rs` (doc, `seg`, `ease2`, `Lane`, `lane`, `Walk`, `walk`; tests).
- Modify: `src/ui/play/stories/mod.rs:5-14` add `mod corgi_cast;` (private, between `bungee` and `kelelawar`).

**Interfaces:**
- Consumes: `Style`, `ShapeRect`, `IdleLayout`, `corner_radius`, `ROBOT_COMPACT`, `GRID`, `FLOOR_Y`, `HEAD_PIVOT`.
- Produces: `seg`, `Lane`, `lane`, `Walk`, `walk` as in "Interfaces produced".

`lane` (all window dip; `r = corner_radius(style, s)`, `unit = slot.w / GRID`):
- `left = s.x + r + 11` (the rump and tail clear the island's left corner, the feet on the flat lip: the sheet's 82 on a 55..245 notch);
- `right = clock.x - 50` with the clock, else `s.x + s.w - r - 37`. Turned to face left at the right stop, the body mirrors about the head (grid x 32) and the tail reaches 44.9 dip right of the origin: with the clock it stays 5 dip short of the clock box (the sheet's 146 grazes it); without, it mirrors the left stop's clearance of the island's corner. Facing right there, the head's front is 25 dip short of the clock;
- `rest = (slot.x + 32 unit, slot.y + 40 unit)` (the room's slot head pivot); `top = slot.y`; `floor = s.y + s.h - FLOOR_Y * unit` (feet on the lip). A figure's origin y goes from `top` (the head exactly where the slot head is) to `floor` as its body grows.

`walk(t, stops, stride)`: the sheet's `path` with `ease2` (quadratic in-out), facing turned over `min(0.24, tb - ta)` by `fa * cos(PI * u)` where a stop holds x and changes facing, phase `dist / stride * TAU` (distance so far, so the legs never jump), and `gait = (6 * min(p, 1 - p)).min(1)` inside a moving segment (0 on holds, before the first stop and after the last).

- [ ] **Step 1: Write the failing tests:**

```rust
fn close(a: f32, b: f32) { assert!((a - b).abs() < 1e-3, "{a} != {b}") }

#[test]
fn seg_is_the_sheets_eased_segment() {
    close(seg(0.5, 0.0, 1.0), 0.5);
    close(seg(0.25, 0.0, 1.0), 0.125);
    assert_eq!((seg(-1.0, 0.0, 1.0), seg(3.0, 0.0, 1.0)), (0.0, 1.0));
}

#[test]
fn a_walk_eases_between_stops_and_turns_in_place() {
    let stops = [(0.0, 10.0, 1.0), (1.0, 30.0, 1.0), (1.24, 30.0, -1.0), (2.0, 10.0, -1.0)];
    let w = |t| walk(t, &stops, 7.0);
    let a = w(-1.0);
    assert_eq!((a.x, a.face, a.gait, a.phase), (10.0, 1.0, 0.0, 0.0));
    let b = w(0.5);
    close(b.x, 20.0); close(b.gait, 1.0); close(b.phase, 10.0 / 7.0 * std::f32::consts::TAU);
    close(w(0.05).gait, 0.3);
    let c = w(1.0);
    close(c.x, 30.0); close(c.face, 1.0); close(c.gait, 0.0);
    close(w(1.12).face, 0.0);
    close(w(1.24).face, -1.0);
    let d = w(3.0);
    close(d.x, 10.0); close(d.face, -1.0); close(d.gait, 0.0); close(d.phase, 40.0 / 7.0 * std::f32::consts::TAU);
    // The legs never jump: the phase runs on across a stop.
    assert!((w(1.0 - 1e-4).phase - w(1.0).phase).abs() < 0.01);
}

fn room(style: Style, w: f32, h: f32, clock: bool) -> (ShapeRect, IdleLayout) {
    let s = crate::ui::play::testing::shape(style, w, h);
    (s, crate::ui::play::state::spread_offsets(crate::ui::geometry::idle_layout_lead(s, true, clock, 0.0), s, 1.0))
}

#[test]
fn the_lane_runs_from_the_left_corner_to_short_of_the_clock() {
    let (s, r) = room(Style::Notch, 190.0, 34.0, true);
    let l = lane(Style::Notch, s, r).unwrap();
    close(l.unit, 0.406_25); close(l.left, 242.0); close(l.right, 299.0);
    close(l.rest.0, 240.0); close(l.rest.1, 20.25); close(l.top, 4.0); close(l.floor, 3.9375);
    let (s, r) = room(Style::Notch, 190.0, 34.0, false);
    close(lane(Style::Notch, s, r).unwrap().right, 352.0);
    let (s, r) = room(Style::Pill, 160.0, 28.0, true);
    let l = lane(Style::Pill, s, r).unwrap();
    close(l.left, 255.0); close(l.right, 288.0); close(l.rest.0, 251.0); close(l.rest.1, 25.25);
    close(l.top, 9.0); close(l.floor, 5.9375);
    // Room to run at every size.
    for style in [Style::Notch, Style::Pill] {
        for (w, h) in crate::ui::play::stories::CONTRACT_SIZES {
            for clock in [true, false] {
                let (s, r) = room(style, w, h, clock);
                let l = lane(style, s, r).unwrap();
                assert!(l.right - l.left >= 29.0, "{style:?} {w}x{h} clock={clock}: {} {}", l.left, l.right);
            }
        }
    }
}
```

- [ ] **Step 2: Run** `cargo test --locked corgi_cast`. Expected: FAIL to compile.

- [ ] **Step 3: Implement** as specified above. `ease2(p) = if p < 0.5 { 2p^2 } else { 1 - (-2p + 2)^2 / 2 }`; `seg(t, a, b) = ease2(((t - a) / (b - a)).clamp(0, 1))`. `lane` returns `None` without `room.robot`. `#[cfg_attr(not(test), allow(dead_code))]` on items until D.11.

- [ ] **Step 4: Run** `cargo test --locked corgi_cast`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/corgi_cast.rs src/ui/play/stories/mod.rs
git commit -m "feat(play): corgi walking stops and its lane on the island

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.7: Casting the figure: the slot hand-over, the island's motion, the wind-down

**Files:**
- Modify: `src/ui/play/stories/corgi_cast.rs` (`Cast`, `Cue`, `cast`; tests).

**Interfaces:**
- Consumes: `kept`, `Shot`, `Slot`, `Part`, `Layer`, `Draw`, `MascotShot`, `figure_items`, `head_point`, `mouth_point`, `Figure`, `Lane`, `Matrix3x2`.
- Produces: `Cast`, `Cue`, `cast(out, lane, m, a, c, ink) -> Cue`.

`cast` (one rule for both figure stories; `u = lane.unit`, `fig_k = kept(a, 0.15, 0.73)`, `ease = kept(a, 0.4, 1.0)`, `move_k = kept(a, 0.0, 0.7)`, `shown = c.show * fig_k`, `out.halo = 1 - shown`):
- The face: `h = c.fig.head` with `glance = (|g.0| * face * ease, g.1 * ease)`, `ear_flap * ease`, `rot_deg * ease`, `expr` kept while `ease > 0.5` else `Expr::Idle`, `blink` only while `a >= 1`.
- **In the slot** (`c.show < 1`; the body is not grown, `debug_assert!(c.fig.grow <= 0.0)`): `hp = (32 + HEAD_DX * face, 40)`; `dx = (c.x + hp.0 * u - lane.rest.0) * move_k`; `out.slot = Slot::Story(MascotShot { dx, dy: 0, alpha: 1, ..h })`; if `shown > 0`, one `Part { Layer::Dark, Group { at: (lane.rest.0 + dx - hp.0 * u, lane.rest.1 - 40 u), rot_deg: 0, scale: (u, u), pivot: (0, 0), items: [Draw::Head { at: hp, shot: MascotShot { dx: 0, dy: 0, alpha: 1, ..h } }] }, alpha: shown }`. Cue: `head` = the slot pivot, `mouth = head + ((22 - HEAD_DX) * face * u, 14 u)`, `turn` 0.
- **Taken over** (`c.show >= 1`): slot `Empty` while `1 - fig_k <= 0`, else `Slot::Story(MascotShot { alpha: 1 - fig_k, ..MascotShot::REST })` (back at rest in its place). Origin `o = (c.x, lerp(lane.top, lane.floor, grow.clamp(0, 1)) + c.lift)` through `m` (`world = m * o`, `turn = m.M12.atan2(m.M11).to_degrees()`). `(body, head) = figure_items(&Figure { head: h, ..c.fig }, ink)`; if `grow > 0`, `Part { Layer::Dark, Group { at: world, rot_deg: turn, scale: (u, u), pivot: (0, 0), items: [body] }, alpha: shown * (2 grow).clamp(0, 1) }`; then `Part { Layer::Dark, Group { same, items: [head] }, alpha: shown }`. Cue: `head`, `mouth` = `world` plus `head_point` / `mouth_point` times `u` turned by `turn`.

- [ ] **Step 1: Write the failing tests** (lane of Notch 190 x 34 with the clock, `u = 0.40625`; `standing = Figure { face: 1.0, grow, pose: BodyPose::STAND, head_dy: 0.0, head: MascotShot::REST }`; helper `head_at(shot) -> Vec<((f32, f32), f32)>` walking groups like `figure_heads`):

```rust
#[test]
fn in_its_slot_the_figure_is_the_slot_head() {
    let (l, s) = lane_190();
    let mut out = Shot::rest(Style::Notch, s);
    let cue = cast(&mut out, &l, &Matrix3x2::identity(), 1.0, &Cast { show: 0.5, x: l.left, lift: 0.0, fig: standing(0.0) }, corgi_ink(CorgiColor::Jeruk));
    let Slot::Story(m) = out.slot else { panic!("{:?}", out.slot) };
    close(m.dx, 16.625); assert_eq!((m.dy, m.alpha), (0.0, 1.0));
    assert_eq!(out.parts.len(), 1);
    assert_eq!((out.parts[0].layer, out.parts[0].alpha, out.halo), (Layer::Dark, 0.5, 0.5));
    let heads = head_at(&out);
    close(heads[0].0.0, 256.625); close(heads[0].0.1, 20.25);
    assert_eq!(cue.head, heads[0].0);
}

#[test]
fn taken_over_the_slot_is_empty_and_the_body_stands_on_the_lip() {
    let (l, s) = lane_190();
    let mut out = Shot::rest(Style::Notch, s);
    let cue = cast(&mut out, &l, &Matrix3x2::identity(), 1.0, &Cast { show: 1.0, x: l.left, lift: 0.0, fig: standing(1.0) }, corgi_ink(CorgiColor::Jeruk));
    assert_eq!((out.slot, out.halo), (Slot::Empty, 0.0));
    assert_eq!(out.parts.iter().map(|p| p.alpha).collect::<Vec<_>>(), [1.0, 1.0]);
    close(cue.head.0, 256.625); close(cue.head.1, 20.1875);
    close(cue.mouth.0, 263.9375); close(cue.mouth.1, 25.875);
    let b = out.parts[0].draw.bounds();
    close(b.y + b.h, 34.0);
    // Half grown, the body is half faded in.
    let mut half = Shot::rest(Style::Notch, s);
    cast(&mut half, &l, &Matrix3x2::identity(), 1.0, &Cast { show: 1.0, x: l.left, lift: 0.0, fig: standing(0.25) }, corgi_ink(CorgiColor::Jeruk));
    assert_eq!(half.parts[0].alpha, 0.5);
}

#[test]
fn the_figure_rides_the_islands_swing() {
    let (l, s) = lane_190();
    let mut out = Shot::rest(Style::Notch, s);
    out.deform.swing_deg = 2.0;
    let m = crate::ui::play::shape::rigid(Style::Notch, s, &out.deform);
    let cue = cast(&mut out, &l, &m, 1.0, &Cast { show: 1.0, x: l.left, lift: 0.0, fig: standing(1.0) }, corgi_ink(CorgiColor::Jeruk));
    close(cue.turn, 2.0);
    let (x, y) = (256.625, 20.1875);
    close(cue.head.0, x * m.M11 + y * m.M21 + m.M31);
    close(cue.head.1, x * m.M12 + y * m.M22 + m.M32);
    assert!(out.parts.iter().all(|p| matches!(p.draw, Draw::Group { rot_deg, .. } if (rot_deg - 2.0).abs() < 1e-4)));
}

#[test]
fn a_wind_down_hands_the_figure_back_through_the_slot_as_one_corgi() {
    let (l, s) = lane_190();
    for alpha in [1.0, 0.9, 0.6, 0.3, 0.1] {
        for show in [0.5, 1.0] {
            let mut out = Shot::rest(Style::Notch, s);
            let grow = if show < 1.0 { 0.0 } else { 1.0 };
            let face = MascotShot { expr: Expr::Happy, ear_flap: 20.0, glance: (2.5, 0.0), ..MascotShot::REST };
            cast(&mut out, &l, &Matrix3x2::identity(), alpha, &Cast { show, x: l.left, lift: 0.0, fig: Figure { head: face, ..standing(grow) } }, corgi_ink(CorgiColor::Jeruk));
            let slot = match out.slot { Slot::Story(m) => m.alpha, Slot::Empty => 0.0, Slot::App => 1.0 };
            let fig = head_at(&out).iter().map(|h| h.1).fold(0.0, f32::max);
            if show >= 1.0 {
                assert!((slot + fig - 1.0).abs() < 1e-4, "alpha {alpha}: {slot} + {fig}");
                if let Slot::Story(m) = out.slot { assert_eq!(MascotShot { alpha: 1.0, ..m }, MascotShot::REST) }
            } else {
                assert_eq!(slot, 1.0);
            }
        }
    }
}
```

- [ ] **Step 2: Run** `cargo test --locked corgi_cast`. Expected: FAIL to compile.

- [ ] **Step 3: Implement** `cast` as specified.

- [ ] **Step 4: Run** `cargo test --locked corgi_cast`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/corgi_cast.rs
git commit -m "feat(play): cast the corgi figure over its slot head, one corgi at a time

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.8: The three story modules, dispatched

**Files:**
- Create: `src/ui/play/stories/zoomies.rs`, `ambil_angka.rs`, `pantat_lubang.rs`, each a doc line and `pub fn shot(stage: &Stage) -> Shot { Shot::rest(stage.style, stage.shape) }` (the lanes replace the body).
- Modify: `src/ui/play/stories/mod.rs:5-14` add `pub mod ambil_angka;`, `pub mod pantat_lubang;`, `pub mod zoomies;` in alphabetical order; `shot()` (`:562-577`, the foundation's placeholder arm) becomes three arms `Story::Zoomies => zoomies::shot(stage)`, `Story::AmbilAngka => ambil_angka::shot(stage)`, `Story::PantatLubang => pantat_lubang::shot(stage)`.

**Interfaces:**
- Consumes: `Stage`, `Shot`.
- Produces: `zoomies::shot`, `ambil_angka::shot`, `pantat_lubang::shot` (stubs).

- [ ] **Step 1: Write the failing test** in `stories/mod.rs` `mod tests`:

```rust
#[test]
fn the_corgi_stories_are_their_modules() {
    let look = CatLook { mascot: Mascot::Corgi, ..Default::default() };
    let s = crate::ui::play::testing::shape(Style::Notch, 190.0, 34.0);
    for t in [0.5, 3.0, 6.0] {
        let st = Stage::idle(Style::Notch, s, Beat { spread: 1.0, alpha: 1.0, t, cut_at: None }, look, true);
        assert_eq!(shot(Story::Zoomies, &st), zoomies::shot(&st));
        assert_eq!(shot(Story::AmbilAngka, &st), ambil_angka::shot(&st));
        assert_eq!(shot(Story::PantatLubang, &st), pantat_lubang::shot(&st));
    }
}
```

- [ ] **Step 2: Run** `cargo test --locked the_corgi_stories_are_their_modules`. Expected: FAIL to compile.

- [ ] **Step 3: Implement** the stubs and the arms.

- [ ] **Step 4: Run** `cargo test --locked stories`. Expected: PASS (the foundation's `the_corgi_stories_rest_until_their_timelines_land` still passes: the stubs rest).

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/mod.rs src/ui/play/stories/zoomies.rs src/ui/play/stories/ambil_angka.rs src/ui/play/stories/pantat_lubang.rs
git commit -m "feat(play): the corgi stories' modules, dispatched from shot()

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.9: Demo scenes for the corgi body and stories

**Files:**
- Modify: `src/ui/demo.rs`: header doc (the play scenes list near `:120-146`), `DemoPlay` (`:595-646`, four variants after `FalkHang`), `demo_play` (`:1243-1356`, four arms after `TerbangKeliling`), `SCENES` length (`:1594`, +7) and seven entries after `bata-play-falk-hang` (`:2350-2353`), the look match (`:3359-3385`, one arm), a test after `the_falk_scenes_draw_the_bird_out_of_its_slot_in_the_window` (`:6004-6045`).

**Interfaces:**
- Consumes: `stories::shot`, `art::corgi::{figure_items, Figure, BodyPose}`, `corgi_ink`, `CatLook.corgi` (from `DI_CORGI_COLOR`, foundation).
- Produces: `DemoPlay::{Zoomies(f32), AmbilAngka(f32), PantatLubang(f32), CorgiBody}`; scenes as listed in "Interfaces produced".

- [ ] **Step 1: Write the failing test:**

```rust
#[test]
fn the_corgi_body_scene_draws_the_corgi_beside_the_island() {
    use crate::theme::CorgiColor;
    use crate::ui::geometry::{WINDOW_H, WINDOW_W};
    use crate::ui::play::testing::shape;
    for name in ["bata-play-zoomies-turn", "bata-play-zoomies-sploot", "bata-play-ambil-bow", "bata-play-ambil-carry", "bata-play-pantat-wiggle", "bata-play-pantat-kick", "bata-play-corgi-body"] {
        assert!(SCENES.iter().any(|s| s.name == name), "{name}");
    }
    for style in [Style::Notch, Style::Pill] {
        for (w, h) in [(160.0, 28.0), (190.0, 34.0), (300.0, 44.0)] {
            let s = shape(style, w, h);
            for coat in CorgiColor::ALL {
                let cat = CatLook { mascot: Mascot::Corgi, corgi: *coat, ..CatLook::default() };
                let frame = demo_play(DemoPlay::CorgiBody, style, s, cat, idle_layout_lead(s, true, true, 0.0), Some('2'));
                let case = format!("{style:?} {w}x{h} {coat:?}");
                // The body and its head, behind the island, beside its right end.
                assert_eq!(frame.parts.len(), 2, "{case}");
                assert!(frame.parts.iter().all(|p| p.layer == Layer::Back), "{case}");
                for p in &frame.parts {
                    let b = p.draw.bounds();
                    assert!(b.x >= s.x + s.w && b.x + b.w <= WINDOW_W && b.y + b.h <= WINDOW_H, "{case}: {b:?}");
                }
            }
        }
    }
}
```

- [ ] **Step 2: Run** `cargo test --locked the_corgi_body_scene`. Expected: FAIL to compile.

- [ ] **Step 3: Implement.**
  - Variants (docs as the others: "The corgi's Zoomies at this many seconds, always with the corgi", likewise; `CorgiBody`: "The corgi standing beside the island's right end, below its lip, always the corgi").
  - `demo_play` story arms exactly as `Kelelawar(t)` with `Mascot::Corgi` and the story. `CorgiBody`: `beat` with `spread: 0.0`; `let u = ROBOT_COMPACT / GRID;` `let f = Figure { face: 1.0, grow: 1.0, pose: BodyPose::STAND, head_dy: 0.0, head: MascotShot::REST };` `let (body, head) = figure_items(&f, corgi_ink(cat.corgi));` origin `(shape.x + shape.w + 20.0, shape.y + shape.h + 6.0)`; two `Part { Layer::Back, Draw::Group { at: origin, rot_deg: 0, scale: (u, u), pivot: (0, 0), items: vec![body] / vec![head] }, alpha: 1.0 }` on `Shot::rest`.
  - Scenes: `DemoPlay::Zoomies(1.85)` "bata-play-zoomies-turn", `Zoomies(5.5)` "bata-play-zoomies-sploot", `AmbilAngka(2.55)` "bata-play-ambil-bow", `AmbilAngka(3.8)` "bata-play-ambil-carry", `PantatLubang(3.0)` "bata-play-pantat-wiggle", `PantatLubang(4.75)` "bata-play-pantat-kick", `CorgiBody` "bata-play-corgi-body", each `..bata(name, ShapeKind::Idle, View0::Idle, Expr::Idle)`; `SCENES: [Scene; N + 7]`.
  - Look match: `DemoPlay::CorgiBody | DemoPlay::Zoomies(_) | DemoPlay::AmbilAngka(_) | DemoPlay::PantatLubang(_) => CatLook { mascot: Mascot::Corgi, ..cat },`.
  - Header doc: one bullet per story naming its two moments, and `bata-play-corgi-body` (coat from `DI_CORGI_COLOR`, `DI_CAT_ACCESSORY` as above). Until the lanes land, the story scenes show the island at rest.

- [ ] **Step 4: Run** `cargo test --locked demo`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/demo.rs
git commit -m "feat(demo): corgi body and story scenes

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.10: Zoomies timeline (lane Z)

**Files:**
- Modify: `src/ui/play/stories/zoomies.rs` only (module doc, consts and timeline fns; tests).

**Interfaces:**
- Consumes: `kf`, `Ease`, `bump`, `blinks`, `lerp`, `MascotShot`, `Expr`, `corgi_cast::{seg, Lane}`.
- Produces (private): `SHOW_IN = (0.45, 0.6)`, `SHOW_OUT = (7.8, 7.95)`, `STRIDE = 7.0`, `scoot(t)`, `show(t)`, `grow(t)`, `stops(l: &Lane) -> [(f32, f32, f32); 11]`, `speed(t)`, `sploot(t)`, `swing(t)`, `pant(t)`, `face(t) -> MascotShot`.

The sheet's 9.4 s compressed to 8.6 s (shorter runs and panting, every beat kept; the sheet's 200 ms regroup is the app's own wind-down after `secs`). `L = l.left`, `R = l.right`, `N = L + 0.094 (R - L)`, `M = L + 0.47 (R - L)`:

| Value | Keys (s) |
|---|---|
| `scoot` | `kf (0.0, 0, Lin) (0.45, 1, Io) (7.95, 1, Lin) (8.4, 0, Io)` |
| `show` | `kf (0.45, 0, Lin) (0.6, 1, Lin) (7.8, 1, Lin) (7.95, 0, Lin)` |
| `grow` | `seg(t, 0.6, 0.9).min(1 - seg(t, 7.45, 7.75))` |
| `stops` | `(0.6, L, 1) (0.95, L, 1) (1.75, R, 1) (1.99, R, -1) (2.75, N, -1) (2.99, N, 1) (3.6, R, 1) (3.84, R, -1) (4.4, M, -1) (6.6, M, -1) (7.4, L, -1)` |
| `speed` | `0.5` before 1.75, `0.7` before 2.99, `1.0` before 6.6, then `0.2` (changes only at stops) |
| `sploot` | `seg(t, 4.4, 4.8).min(1 - seg(t, 6.25, 6.55))` |
| `swing` (deg) | `1.8 bump(t, 1.75, 0.5) - 1.8 bump(t, 2.75, 0.5) + 2.16 bump(t, 3.6, 0.5)` |
| `pant` (head dy, grid) | `0.8 sin(TAU 3.6 (t - 4.9)) * seg(t, 4.9, 5.0).min(1 - seg(t, 6.2, 6.3))` on 4.9..6.3, else 0 |
| `face.expr` | `Happy` on [0.95, 4.4), [4.9, 6.3), [6.6, 7.4); else `Idle` |
| `face.ear_flap` | `-6 * seg(t, 0.95, 1.1).min(1 - seg(t, 4.25, 4.4))` (ears back while running) |
| `face.glance` | `(2.5 * seg(t, 0.25, 0.45).min(1 - seg(t, 7.95, 8.35)), 0)` |
| `face.blink` | `blinks(t, &[5.72]) > 0.25` |

- [ ] **Step 1: Write the failing tests:**

```rust
fn close(a: f32, b: f32) { assert!((a - b).abs() < 1e-3, "{a} != {b}") }

fn lane_190() -> Lane { /* lane(Notch, 190 x 34 with the clock, spread 1): left 242, right 299 */ }

#[test]
fn the_stops_fit_the_lane_and_every_turn_takes_240_ms() {
    let l = lane_190();
    let s = stops(&l);
    assert_eq!((s[0].1, s[2].1, s[4].1, s[8].1, s[10].1), (l.left, l.right, l.left + 0.094 * 57.0, l.left + 0.47 * 57.0, l.left));
    for w in s.windows(2) {
        if w[0].1 == w[1].1 && w[0].2 != w[1].2 { close(w[1].0 - w[0].0, 0.24) }
    }
    assert_eq!((s[0].0, s[10].0), (0.6, 7.4));
}

#[test]
fn the_island_swings_at_each_turn_and_rests_between() {
    assert_eq!(swing(1.0), 0.0);
    close(swing(2.0), 1.8);
    close(swing(3.0), -1.8);
    close(swing(3.85), 2.16);
    assert_eq!(swing(4.2), 0.0);
}

#[test]
fn it_runs_faster_then_walks_home() {
    assert_eq!([speed(1.0), speed(2.0), speed(3.2), speed(7.0)], [0.5, 0.7, 1.0, 0.2]);
}

#[test]
fn the_sploot_comes_down_pants_and_gets_up() {
    assert_eq!((sploot(4.3), sploot(5.5), sploot(6.6)), (0.0, 1.0, 0.0));
    close(pant(5.5), 0.675_462);
    assert_eq!((pant(4.8), pant(6.4)), (0.0, 0.0));
}

#[test]
fn the_body_shows_only_between_the_hand_overs() {
    assert_eq!((show(0.3), show(0.6), show(7.0), show(8.0)), (0.0, 1.0, 1.0, 0.0));
    assert_eq!((grow(0.55), grow(0.9), grow(7.0), grow(7.8)), (0.0, 1.0, 1.0, 0.0));
    close(grow(0.75), 0.5);
    // Grown only once the figure has the slot, gone before it hands it back.
    assert!(grow(SHOW_IN.1) == 0.0 && grow(SHOW_OUT.0) == 0.0);
}

#[test]
fn the_faces_are_the_sheets_in_the_apps_expressions() {
    assert_eq!([face(1.2).expr, face(4.6).expr, face(5.5).expr, face(7.6).expr], [Expr::Happy, Expr::Idle, Expr::Happy, Expr::Idle]);
    close(face(2.0).ear_flap, -6.0);
    assert!(face(5.72).blink && !face(5.0).blink);
    assert_eq!(face(1.0).glance, (2.5, 0.0));
    assert_eq!(face(0.0005), MascotShot { glance: face(0.0005).glance, ..MascotShot::REST });
    assert_eq!(face(8.5), MascotShot::REST);
}
```

- [ ] **Step 2: Run** `cargo test --locked zoomies`. Expected: FAIL to compile.

- [ ] **Step 3: Implement** the table (module doc: the corgi's "Zoomies", the beats from the spec, timeline from `docs/design/maskot-corgi.html` story `zoomies` compressed to 8.6 s). `#[cfg_attr(not(test), allow(dead_code))]` until D.11.

- [ ] **Step 4: Run** `cargo test --locked zoomies`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/zoomies.rs
git commit -m "feat(play): the Zoomies timeline at 8.6 s

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.11: Zoomies on the island (lane Z)

**Files:**
- Modify: `src/ui/play/stories/zoomies.rs` only (`shot`; tests incl. `story_contract_tests!`).

**Interfaces:**
- Consumes: D.10's fns; `corgi_cast::{lane, walk, cast, Cast}`; `art::corgi::{Figure, BodyPose}`; `corgi_ink`; `rigid`, `lip_dent`; `island_box`, `kept`.
- Produces: `pub fn shot(stage: &Stage) -> Shot`.

`shot`:
1. `t = min(beat.t, cut_at)`, `a = alpha.clamp(0, 1)`; rest at `t <= 0`, `t >= Story::Zoomies.secs()`, `a == 0`, or no lane.
2. `settle = kept(a, 0.0, 0.58)`; `out.deform.swing_deg = swing(t) * settle`.
3. `w = walk(t, &stops(&lane), STRIDE)`; `x = lerp(lane.rest.0 - (32 + HEAD_DX * w.face) * u, w.x, scoot(t))` (the head scoots from its slot to the start and back home, facing as the walk does).
4. `m = rigid(style, s, &out.deform)`; `fig = Figure { face: w.face, grow: grow(t), pose: BodyPose { phase: w.phase, gait: w.gait, speed: speed(t), sploot: sploot(t), wag: (4.9..6.3).contains(&t), t, ..BodyPose::STAND }, head_dy: pant(t), head: face(t) }`; `cue = cast(&mut out, &lane, &m, a, &Cast { show: show(t), x, lift: 0.0, fig }, corgi_ink(look.corgi))`.
5. If `sploot(t) > 0`: `out.deform.dents.push(lip_dent(style, s, cue.head.0, 7.5, 1.4 * sploot(t) * settle))`.
6. `out.island = island_box(style, s, &out.deform)`.

- [ ] **Step 1: Write the failing tests** (helpers as in `kelelawar.rs`'s tests: `SIZES = CONTRACT_SIZES`, `playing(t)`, `stage(style, w, h, beat, clock)` with `Mascot::Corgi`, `at(style, w, h, t)` playing with the clock, `rest_pivot(&st)`; plus `heads(shot) -> Vec<((f32, f32), f32)>`, each figure head's window pivot and part alpha, walked through groups as `figure_heads` does, and `fills` as in `art::corgi`'s tests). D.13 and D.15 use the same helpers:

```rust
crate::ui::play::stories::story_contract_tests!(Story::Zoomies, shot);

#[test]
fn the_corgi_hands_over_in_its_slot_and_back() {
    for style in [Style::Notch, Style::Pill] {
        for (w, h) in SIZES {
            for clock in [true, false] {
                for t in [0.5, 0.55, 7.85, 7.9] {
                    let st = stage(style, w, h, playing(t), clock);
                    let shot = shot(&st);
                    let case = format!("{style:?} {w}x{h} clock={clock} t={t}");
                    let Slot::Story(m) = shot.slot else { panic!("{case}: {:?}", shot.slot) };
                    assert_eq!(m.alpha, 1.0, "{case}");
                    let hs = heads(&shot);
                    assert_eq!(hs.len(), 1, "{case}");
                    let slot = (rest_pivot(&st).0 + m.dx, rest_pivot(&st).1 + m.dy);
                    assert!((hs[0].0.0 - slot.0).abs() < 1e-3 && (hs[0].0.1 - slot.1).abs() < 1e-3, "{case}");
                    assert!(hs[0].1 > 0.0 && hs[0].1 < 1.0 && (shot.halo - (1.0 - hs[0].1)).abs() < 1e-6, "{case}");
                }
                for t in [0.7, 2.0, 5.5, 7.6] {
                    assert_eq!(shot(&stage(style, w, h, playing(t), clock)).slot, Slot::Empty, "{style:?} {w}x{h} t={t}");
                }
                let end = shot(&stage(style, w, h, playing(8.5), clock));
                assert!(matches!(end.slot, Slot::Story(m) if m == MascotShot::REST) && end.parts.is_empty(), "{style:?} {w}x{h}");
            }
        }
    }
}

#[test]
fn it_never_runs_into_the_clock_or_off_the_island() {
    for style in [Style::Notch, Style::Pill] {
        for (w, h) in SIZES {
            let st = stage(style, w, h, playing(1.0), true);
            let clock = st.room().clock.unwrap();
            let s = st.shape;
            let mut t = 0.0;
            while t < Story::Zoomies.secs() {
                for p in at(style, w, h, t).parts {
                    let b = p.draw.bounds();
                    assert!(b.x + b.w < clock.x - 2.0 && b.x >= s.x, "{style:?} {w}x{h} t={t}: {b:?}");
                }
                t += 0.02;
            }
        }
    }
}

#[test]
fn without_the_clock_it_runs_to_the_islands_end() {
    let st = stage(Style::Notch, 190.0, 34.0, playing(1.8), false);
    let s = st.shape;
    let right = shot(&st).parts.iter().map(|p| { let b = p.draw.bounds(); b.x + b.w }).fold(0.0, f32::max);
    assert!(right > s.x + s.w - 40.0 && right < s.x + s.w - 4.0, "{right}");
}

#[test]
fn the_island_swings_only_while_the_figure_has_the_slot() {
    for style in [Style::Notch, Style::Pill] {
        let mut most = 0.0f32;
        let mut t = 0.0;
        while t < Story::Zoomies.secs() {
            let shot = at(style, 190.0, 34.0, t);
            if shot.deform.swing_deg != 0.0 { assert_eq!(shot.slot, Slot::Empty, "{style:?} t={t}") }
            most = most.max(shot.deform.swing_deg.abs());
            t += 0.01;
        }
        assert!(most > 2.0 && most <= 2.16 + 1e-4, "{style:?}: {most}");
    }
}

#[test]
fn the_feet_stand_on_the_lip_and_the_sploot_dents_it() {
    for style in [Style::Notch, Style::Pill] {
        for (w, h) in SIZES {
            let s = shape(style, w, h);
            // Grown and standing at the start stop.
            let stand = at(style, w, h, 0.92);
            let b = stand.parts[0].draw.bounds();
            assert!((b.y + b.h - (s.y + s.h)).abs() < 0.5, "{style:?} {w}x{h}: {b:?}");
            assert!(stand.deform.dents.is_empty());
            let flat = at(style, w, h, 5.5);
            assert_eq!(flat.deform.dents.len(), 1, "{style:?} {w}x{h}");
            assert!(flat.deform.dents[0].depth > 0.0);
        }
    }
}

#[test]
fn a_wind_down_brings_the_corgi_home_through_its_slot() {
    for style in [Style::Notch, Style::Pill] {
        for cut in [0.3, 0.5, 1.2, 2.0, 5.5, 7.0, 7.85] {
            let frames = wind_down_frames(Story::Zoomies, cut, 0.0, |beat| shot(&stage(style, 190.0, 34.0, beat, true)));
            let mut last = None;
            for (ms, beat, shot) in &frames {
                let case = format!("{style:?} cut {cut} +{ms:.1} ms (alpha {})", beat.alpha);
                let slot = match shot.slot { Slot::Story(m) => m.alpha, Slot::Empty => 0.0, Slot::App => 1.0 };
                if let Some(l) = last { assert!((slot - l).abs() <= FRAME_FADE + 1e-4, "{case}: {l} to {slot}") }
                last = Some(slot);
                // One corgi at a time is the contract macro's test; here the slot head
                // only comes back by a frame's fade and the island settles.
                if beat.alpha < 0.25 { assert!(is_rest(style, &shot.deform), "{case}: {:?}", shot.deform) }
            }
            let (_, beat, end) = frames.last().unwrap();
            assert_eq!(beat.alpha, 0.0);
            assert_eq!(*end, Shot::rest(style, shape(style, 190.0, 34.0)), "{style:?} cut {cut}");
        }
    }
}

#[test]
fn the_body_wears_the_corgi_coat() {
    for coat in CorgiColor::ALL.iter().copied() {
        let look = CatLook { mascot: Mascot::Corgi, corgi: coat, ..CatLook::default() };
        let st = Stage { look, ..stage(Style::Pill, 190.0, 34.0, playing(3.0), true) };
        let mut rgb = Vec::new();
        shot(&st).parts.iter().for_each(|p| fills(&p.draw, &mut rgb));
        let ink = corgi_ink(coat);
        assert!(rgb.contains(&ink.head) && rgb.contains(&ink.white), "{coat:?}: {rgb:x?}");
        assert_eq!(ink.patch.is_some_and(|p| rgb.contains(&p)), ink.patch.is_some(), "{coat:?}");
    }
}
```

- [ ] **Step 2: Run** `cargo test --locked zoomies`. Expected: FAIL (the stub rests: the hand-over, swing, dent and coat tests fail; the contract tests pass on rest).

- [ ] **Step 3: Implement** `shot` as listed. Remove the D.10 `dead_code` allowances.

- [ ] **Step 4: Run** `cargo test --locked zoomies`. Expected: PASS, the contract tests included.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/zoomies.rs
git commit -m "feat(play): Zoomies, the corgi runs laps inside the island

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.12: Ambil angka timeline and the digit's path (lane A)

**Files:**
- Modify: `src/ui/play/stories/ambil_angka.rs` only (module doc, consts and timeline fns; tests).

**Interfaces:**
- Consumes: `kf`, `Ease`, `bump`, `blinks`, `lerp`, `DigitFx`, `MascotShot`, `Expr`, `corgi_cast::{seg, Lane}`, `FLOOR_Y`.
- Produces (private): `STOLEN = 4`, `SHOW_IN = (1.65, 1.8)`, `SHOW_OUT = (7.85, 8.0)`, `STRIDE = 9.0`, `scoot`, `show`, `grow`, `land_x(l: &Lane) -> f32`, `stops(l: &Lane, land: f32) -> [(f32, f32, f32); 8]`, `bow`, `wiggle`, `hop`, `flap`, `tilt`, `face(t, look_x: f32) -> MascotShot`, `enum Loose { Clock(DigitFx), Away { at: (f32, f32), rot: f32 } }`, `digit(t, home, land, mouth, turn) -> Loose`.

The sheet's 10.0 s compressed to 8.6 s: the carry walk 1.4 to 1.0 s, the think and the happy wiggle a little shorter, the walk home 1.2 to 0.75 s.

`land_x(l) = l.left + (0.675 (l.right - l.left)).clamp(30, 54)`; `P = land_x - 54 u` (so the mouth reaches the lying digit at the end of the pounce); the digit lies at `land = (land_x, s.y + s.h - (FLOOR_Y - 54) u)`, the mouth's own height. `home = (clock.x + clock.w / 2 + DIGIT_X[4], s.y + s.h / 2)`.

| Value | Keys (s) |
|---|---|
| `scoot` | `kf (0.0, 0, Lin) (0.45, 1, Io) (8.0, 1, Lin) (8.45, 0, Io)` |
| `show` | `kf (1.65, 0, Lin) (1.8, 1, Lin) (7.85, 1, Lin) (8.0, 0, Lin)` |
| `grow` | `seg(t, 1.8, 2.1).min(1 - seg(t, 7.55, 7.85))` |
| `stops` | `(1.8, L, 1) (2.8, L, 1) (3.2, P, 1) (3.4, P, 1) (4.4, R, 1) (6.5, R, 1) (6.74, R, -1) (7.5, L, -1)`, speed 0.4 |
| `bow` | `seg(t, 2.2, 2.4).min(1 - seg(t, 2.7, 2.85))` |
| `wiggle` | `sin(t / 0.055) * env`, env `seg(t, 2.3, 2.4).min(1 - seg(t, 2.7, 2.8))` on [2.3, 2.8], `seg(t, 5.75, 5.85).min(1 - seg(t, 6.5, 6.6))` on [5.75, 6.6], else 0; `wag` while env > 0 |
| `hop` (dip, the whole figure) | `-6 bump(t, 2.8, 0.4)` |
| `flap` | `22 |sin((t - 5.75) / 0.6 * 3 PI)|` on [5.75, 6.35], else 0 |
| `tilt` (`rot_deg`) | `9 * seg(t, 4.9, 5.05).min(1 - seg(t, 5.3, 5.45))` |
| `face.expr` | `Alert` [1.0, 2.1); `Happy` [2.25, 2.8); `Think` [4.9, 5.4); `Alert` [5.4, 5.75); `Happy` [5.75, 6.6); else `Idle` |
| `face.glance` | `(w1 * 4 * look_x.clamp(-1, 1) + w2 * 2.5, w1)`, `w1 = seg(t, 0.95, 1.05).min(1 - seg(t, 2.1, 2.3))`, `w2 = seg(t, 2.1, 2.3).min(1 - seg(t, 8.0, 8.4))`; `look_x` = (digit x - head x) / 30, from the shot |
| `face.blink` | `blinks(t, &[3.95]) > 0.25` |

`digit(t, home, land, mouth, turn)`:

| t | Result |
|---|---|
| < 0.5 or >= 5.75 | `Clock(IDENTITY)` |
| [0.5, 0.9) | `Clock { rot_deg: 12 sin((t - 0.5) / 0.4 * 3 PI) }` (wiggles) |
| [0.9, 1.7) | `p = (t - 0.9) / 0.8`: `Away { at: (lerp(home.x, land.x, ease2(p)), lerp(home.y, land.y, p) - 14 sin(PI p)), rot: 90 (1.2 p).min(1) }` (flies left) |
| [1.7, 2.1) | `Away { at: (land.x, land.y - 3 sin(PI (t - 1.7) / 0.4)), rot: 90 }` (bounces) |
| [2.1, 3.2) | `Away { at: land, rot: 90 }` |
| [3.2, 4.4) | `Away { at: lerp(land, mouth, seg(t, 3.2, 3.35)), rot: 90 + turn }` (picked up, carried) |
| [4.4, 4.9) | `p = (t - 4.4) / 0.5`: `Away { at: lerp(mouth, home, p) - (0, 10 sin(PI p)), rot: lerp(90, 18, p) }` (tossed back) |
| [4.9, 5.45) | `Clock { rot_deg: 18 }` (landed crooked) |
| [5.45, 5.75) | `p = (t - 5.45) / 0.3`: `Clock { dy: -4 sin(PI p), rot_deg: 18 (1 - ease2(p)) }` (the bark straightens it) |

(`ease2` is `corgi_cast`'s; make it `pub(super)` there if the lane needs it, which is an art/cast change: land it on `corgi-d` first, per "Parallel safety". Or use `seg(p, 0.0, 1.0)`, which is the same value, and touch nothing.)

- [ ] **Step 1: Write the failing tests:**

```rust
const HOME: (f32, f32) = (388.2, 17.0);
const LAND: (f32, f32) = (280.475, 25.875);
const MOUTH: (f32, f32) = (330.0, 25.875);

fn away(l: Loose) -> ((f32, f32), f32) { match l { Loose::Away { at, rot } => (at, rot), other => panic!("{other:?}") } }
fn clock(l: Loose) -> DigitFx { match l { Loose::Clock(fx) => fx, other => panic!("{other:?}") } }

#[test]
fn the_digit_wiggles_flies_left_and_lands_lying_down() {
    let d = |t| digit(t, HOME, LAND, MOUTH, 0.0);
    assert_eq!(clock(d(0.3)), DigitFx::IDENTITY);
    close(clock(d(0.7)).rot_deg, -12.0);
    let (at, rot) = away(d(1.3));
    close(at.0, (HOME.0 + LAND.0) / 2.0); close(rot, 54.0);
    let (at, rot) = away(d(1.9));
    close(at.1, LAND.1 - 3.0); close(rot, 90.0);
    assert_eq!(away(d(2.5)), (LAND, 90.0));
}

#[test]
fn it_is_picked_up_carried_and_tossed_back_crooked() {
    let d = |t| digit(t, HOME, LAND, MOUTH, 1.5);
    assert_eq!(away(d(3.2)).0, LAND);
    assert_eq!(away(d(3.4)), (MOUTH, 91.5));
    let (at, rot) = away(d(4.65));
    close(at.0, (MOUTH.0 + HOME.0) / 2.0); close(at.1, (MOUTH.1 + HOME.1) / 2.0 - 10.0); close(rot, 54.0);
    assert_eq!(clock(d(5.0)), DigitFx { rot_deg: 18.0, ..DigitFx::IDENTITY });
    let fx = clock(d(5.6));
    close(fx.dy, -4.0); close(fx.rot_deg, 9.0);
    assert_eq!(clock(d(5.8)), DigitFx::IDENTITY);
}

#[test]
fn the_digit_lands_where_the_pounce_ends() {
    let l = lane_190();
    close(land_x(&l), 280.475);
    let s = stops(&l, land_x(&l));
    close(s[2].1 + 54.0 * l.unit, land_x(&l));
    // At the smallest island it still lands clear of the head.
    let small = lane_of(Style::Notch, 160.0, 28.0);
    close(land_x(&small) - small.left, 30.0);
}

#[test]
fn the_beats_are_the_sheets() {
    assert_eq!((bow(2.5), bow(3.0)), (1.0, 0.0));
    close(hop(3.0), -6.0);
    close(flap(5.85), 22.0);
    close(tilt(5.2), 9.0);
    assert_eq!(wiggle(2.0), 0.0);
    let e = |t| face(t, 0.5).expr;
    assert_eq!([e(1.5), e(2.6), e(3.8), e(5.1), e(5.6), e(6.0), e(7.0)],
        [Expr::Alert, Expr::Happy, Expr::Idle, Expr::Think, Expr::Alert, Expr::Happy, Expr::Idle]);
    close(face(1.5, 0.5).glance.0, 2.0); close(face(1.5, 0.5).glance.1, 1.0);
    close(face(3.0, 0.5).glance.0, 2.5);
    assert!(face(3.95, 0.0).blink);
    assert_eq!(face(8.5, 0.0), MascotShot::REST);
}
```

- [ ] **Step 2: Run** `cargo test --locked ambil_angka`. Expected: FAIL to compile.

- [ ] **Step 3: Implement** the tables (module doc: the corgi's "Ambil angka", spec beats, sheet story `ambil` compressed to 8.6 s; needs the clock). `face` sets `rot_deg: tilt(t)` and `ear_flap: flap(t)`.

- [ ] **Step 4: Run** `cargo test --locked ambil_angka`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/ambil_angka.rs
git commit -m "feat(play): the Ambil angka timeline and the fetched digit's path

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.13: Ambil angka on the island (lane A)

**Files:**
- Modify: `src/ui/play/stories/ambil_angka.rs` only (`shot`; tests incl. `story_contract_tests!`).

**Interfaces:**
- Consumes: D.12's fns; `corgi_cast::{lane, walk, cast, Cast}`; `Figure`, `BodyPose`; `corgi_ink`; `DIGIT_X`, `toward_rest`, `kept`, `island_box`; `Draw::Digit`.
- Produces: `pub fn shot(stage: &Stage) -> Shot`.

`shot`: as Zoomies steps 1, 3, 4 (no swing, no dent: `m` is the identity), with `room.clock` required (rest without it), `w = walk(t, &stops(&lane, land_x(&lane)), STRIDE)`, `Cast { show: show(t), x, lift: hop(t), fig: Figure { face: w.face, grow: grow(t), pose: BodyPose { phase: w.phase, gait: w.gait, speed: 0.4, bow: bow(t), wiggle: wiggle(t), wag: wiggle(t) != 0.0, t, ..STAND }, head_dy: 0.0, head: face(t, look_x) } }` where `look_x = (digit_x - head_x) / 30`: `digit_x` from `digit(t, home, land, (0.0, 0.0), 0.0)` (before 3.2 s the digit's place does not depend on the mouth; `home.x` while it is a `Clock`), `head_x = x + (32 + HEAD_DX) * u`. Then `cast`, then `digit(t, home, land, cue.mouth, cue.turn)` for what is drawn. Then the digit, with `dk = kept(a, 0.0, 0.6)`:
- `Loose::Clock(fx)` → `out.digits[STOLEN] = toward_rest(fx, dk)`.
- `Loose::Away { at, rot }` → `out.digits[STOLEN] = DigitFx { scale: 1 - dk, alpha: 1 - dk, ..IDENTITY }` (hidden while it plays; cut short, the clock regrows its own as the loose one fades) and `Part { Layer::Inside, Draw::Digit { index: STOLEN, at, rot_deg: rot, home }, alpha: dk }`.

- [ ] **Step 1: Write the failing tests:**

```rust
crate::ui::play::stories::story_contract_tests!(Story::AmbilAngka, shot);

#[test]
fn the_digit_is_carried_in_the_mouth_and_its_place_is_empty() {
    for style in [Style::Notch, Style::Pill] {
        for (w, h) in SIZES {
            let shot = at(style, w, h, 3.8);
            let digits: Vec<_> = shot.parts.iter().filter(|p| matches!(p.draw, Draw::Digit { .. })).collect();
            assert_eq!(digits.len(), 1, "{style:?} {w}x{h}");
            let Draw::Digit { index, at: d, rot_deg, .. } = digits[0].draw else { unreachable!() };
            assert_eq!((index, digits[0].layer), (STOLEN, Layer::Inside));
            assert!((rot_deg - 90.0).abs() < 1e-3);
            // Right of the nose: 18 units right of the head's pivot and 14 below it.
            let (hp, _) = heads(&shot)[0];
            let u = ROBOT_COMPACT / GRID;
            assert!((d.0 - (hp.0 + 18.0 * u)).abs() < 1e-3 && (d.1 - (hp.1 + 14.0 * u)).abs() < 1e-3, "{style:?} {w}x{h}: {d:?} {hp:?}");
            assert_eq!(shot.digits[STOLEN].alpha, 0.0);
        }
    }
}

#[test]
fn it_flies_and_lands_on_the_floor_inside_the_island() {
    for style in [Style::Notch, Style::Pill] {
        for (w, h) in SIZES {
            let s = shape(style, w, h);
            let lying = at(style, w, h, 2.5);
            let Some(Draw::Digit { at: d, .. }) = lying.parts.iter().map(|p| &p.draw).find(|d| matches!(d, Draw::Digit { .. })) else { panic!() };
            assert!((d.1 - (s.y + s.h - 20.0 * ROBOT_COMPACT / GRID)).abs() < 1e-3, "{style:?} {w}x{h}: {d:?}");
            assert!(d.0 > s.x + 20.0 && d.0 < s.x + s.w - 40.0, "{style:?} {w}x{h}: {d:?}");
        }
    }
}

#[test]
fn it_comes_back_crooked_and_the_bark_straightens_it() {
    for style in [Style::Notch, Style::Pill] {
        let crooked = at(style, 190.0, 34.0, 5.2);
        assert!(crooked.parts.iter().all(|p| !matches!(p.draw, Draw::Digit { .. })));
        assert_eq!(crooked.digits[STOLEN], DigitFx { rot_deg: 18.0, ..DigitFx::IDENTITY });
        assert_eq!(at(style, 190.0, 34.0, 5.8).digits, [DigitFx::IDENTITY; 5]);
    }
}

#[test]
fn a_cut_while_carried_fades_it_and_the_clock_regrows_its_own() {
    for style in [Style::Notch, Style::Pill] {
        let frames = wind_down_frames(Story::AmbilAngka, 3.8, 0.0, |beat| shot(&stage(style, 190.0, 34.0, beat, true)));
        let mut last_loose = 1.0;
        for (ms, _, shot) in &frames {
            let loose = shot.parts.iter().filter(|p| matches!(p.draw, Draw::Digit { .. })).map(|p| p.alpha).fold(0.0, f32::max);
            assert!(last_loose - loose <= FRAME_FADE + 1e-4, "+{ms}: {last_loose} to {loose}");
            assert!((shot.digits[STOLEN].alpha - (1.0 - loose)).abs() < 1e-4, "+{ms}");
            last_loose = loose;
        }
        assert_eq!(frames.last().unwrap().2, Shot::rest(style, shape(style, 190.0, 34.0)));
    }
}

// Also, as in Zoomies (same bodies, `Story::AmbilAngka`, the clock always on):
// the_corgi_hands_over_in_its_slot_and_back (t 1.7 / 1.75 / 7.9 / 7.95; Empty at 2.0, 4.0, 6.0, 7.6; rest at 8.5),
// it_never_runs_into_the_clock_or_off_the_island (Layer::Dark parts only: the digit itself flies from the clock), a_wind_down_brings_the_corgi_home_through_its_slot
// (cuts 0.7, 1.3, 1.75, 2.5, 3.8, 5.2, 6.0, 7.9), the_body_wears_the_corgi_coat (t 2.5),
// and the island never moves: `assert_eq!(at(style, w, h, t).deform.swing_deg, 0.0)` and no dents, every 0.02 s.
```

- [ ] **Step 2: Run** `cargo test --locked ambil_angka`. Expected: FAIL (the stub rests).

- [ ] **Step 3: Implement** `shot`.

- [ ] **Step 4: Run** `cargo test --locked ambil_angka`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/ambil_angka.rs
git commit -m "feat(play): Ambil angka, the corgi fetches the clock's last digit

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.14: Pantat di lubang timeline (lane P)

**Files:**
- Modify: `src/ui/play/stories/pantat_lubang.rs` only (module doc, consts and timeline fns; tests).

**Interfaces:**
- Consumes: `kf`, `Ease`, `blinks`, `MascotShot`, `Expr`, `corgi_cast::seg`, `RumpPose`.
- Produces (private): `HOLE = 29.0` (the hole's centre is `s.x + corner_radius + HOLE`: the sheet's room head + 22 + 13, the rump over the flat lip), `scoot`, `sink`, `out_k`, `wig`, `kick`, `flap`, `face(t) -> MascotShot`, `rump_pose(t) -> RumpPose`.

Same length as the sheet (7.6 s); only the slot head's scoot (to the hole and back) is added.

| Value | Keys (s) |
|---|---|
| `scoot` | `kf (0.0, 0, Lin) (0.45, 1, Io) (6.9, 1, Lin) (7.35, 0, Io)` |
| `sink` | `seg(t, 0.5, 1.0).min(1 - seg(t, 5.6, 6.2))`; the head's `dy = (s.h + 1) sink` puts its ear tips under the lip at every height |
| `out_k` | `seg(t, 1.2, 1.55).min(1 - seg(t, 5.0, 5.2))` |
| `wig` | `sin(t / 0.11) * seg(t, 1.8, 2.0).min(1 - seg(t, 4.3, 4.5))` (the sheet's on/off wiggle, eased in and out) |
| `kick` | `bump(t, 4.5, 0.5)` |
| `rump_pose` | `RumpPose { wig: wig(t), paddle: t / 0.09, kick: kick(t) }` |
| `flap` | `22 |sin((t - 6.2) / 0.6 * 3 PI)|` on [6.2, 6.8], else 0 |
| `face.expr` | `Alert` [0.3, 1.0); `Happy` [5.6, 6.9) (tongue out, track A); else `Idle` |
| `face.glance` | `(0, 1.5 * seg(t, 0.3, 0.5).min(1 - seg(t, 0.9, 1.1)))` (eyes down at the floor before it dives) |
| `face.blink` | `blinks(t, &[7.1]) > 0.25` |

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn the_head_dives_the_rump_hangs_and_pops_back() {
    close(sink(0.75), 0.5); assert_eq!((sink(3.0), sink(6.5)), (1.0, 0.0));
    close(out_k(1.375), 0.5); assert_eq!((out_k(1.0), out_k(3.0), out_k(5.3)), (0.0, 1.0, 0.0));
    close(out_k(5.1), 0.5);
    assert_eq!((wig(1.5), wig(4.6)), (0.0, 0.0));
    close(wig(3.0), (3.0f32 / 0.11).sin());
    close(kick(4.75), 1.0);
    close(rump_pose(2.7).paddle, 30.0);
}

#[test]
fn the_faces_are_the_sheets() {
    assert_eq!([face(0.6).expr, face(3.0).expr, face(6.0).expr, face(7.0).expr], [Expr::Alert, Expr::Idle, Expr::Happy, Expr::Idle]);
    close(face(6.3).ear_flap, 22.0);
    close(face(0.7).glance.1, 1.5);
    assert!(face(7.1).blink);
    assert_eq!(face(7.5), MascotShot::REST);
    assert_eq!((scoot(3.0), scoot(7.4)), (1.0, 0.0));
}
```

- [ ] **Step 2: Run** `cargo test --locked pantat_lubang`. Expected: FAIL to compile.

- [ ] **Step 3: Implement** the table (module doc: the corgi's "Pantat di lubang", spec beats, sheet story `lubang`; plays with the clock on or off).

- [ ] **Step 4: Run** `cargo test --locked pantat_lubang`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/pantat_lubang.rs
git commit -m "feat(play): the Pantat di lubang timeline

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.15: Pantat di lubang on the island (lane P)

**Files:**
- Modify: `src/ui/play/stories/pantat_lubang.rs` only (`shot`, private `below(y)`; tests incl. `story_contract_tests!`).

**Interfaces:**
- Consumes: D.14's fns; `art::corgi::rump`; `corgi_ink`; `corner_radius`; `lip_dent`; `kept`, `island_box`; `WINDOW_W`, `WINDOW_H`.
- Produces: `pub fn shot(stage: &Stage) -> Shot`.

`shot` (rest as the others; `rest` = the room's slot pivot, `u = slot.w / GRID`):
1. `ax = s.x + corner_radius(style, s) + HOLE`; `move_k = kept(a, 0.0, 0.7)`, `ease = kept(a, 0.4, 1.0)`; `f = face(t)`.
2. `out.slot = Slot::Story(MascotShot { dx: (ax - rest.0) * scoot(t) * move_k, dy: (s.h + 1) * sink(t) * move_k, glance: (f.glance.0 * ease, f.glance.1 * ease), ear_flap: f.ear_flap * ease, expr: if ease > 0.5 { f.expr } else { Expr::Idle }, blink: f.blink && a >= 1.0, ..MascotShot::REST })`. The halo stays 1.
3. If `out_k(t) > 0`: `sc = 1.5 u`, `oy = s.y + s.h - 3 - 44 sc (1 - out_k(t))`; `Part { Layer::Back, Draw::Clipped { clip: below(s.y), items: [Draw::Group { at: (ax, oy), rot_deg: 8 wig(t), scale: (sc, sc), pivot: (0, 0), items: rump(&rump_pose(t), ink) }] }, alpha: kept(a, 0.0, 0.6) }`; `depth = 2.2 kick(t) + 0.9 out_k(t) |wig(t)|`; if `depth > 0`, `out.deform.dents.push(lip_dent(style, s, ax, 7.5, depth * kept(a, 0.0, 0.58)))`.
4. `out.island = island_box(style, s, &out.deform)`.

`below(y)` is the window from `y` down (kelelawar's `below_top`): with the Back layer cutting the island away, nothing of the rump shows above a floating Pill.

- [ ] **Step 1: Write the failing tests:**

```rust
crate::ui::play::stories::story_contract_tests!(Story::PantatLubang, shot);

#[test]
fn the_head_sinks_through_the_floor_and_comes_back_happy() {
    for style in [Style::Notch, Style::Pill] {
        for (w, h) in SIZES {
            for clock in [true, false] {
                let st = stage(style, w, h, playing(3.0), clock);
                let Slot::Story(m) = shot(&st).slot else { panic!() };
                let s = st.shape;
                assert!((m.dy - (s.h + 1.0)).abs() < 1e-3, "{style:?} {w}x{h}");
                // Centred over the hole.
                assert!((st.room().robot.map(|r| r.x + 32.0 * r.w / GRID).unwrap() + m.dx - (s.x + corner_radius(style, s) + HOLE)).abs() < 1e-3);
                let Slot::Story(back) = shot(&stage(style, w, h, playing(6.5), clock)).slot else { panic!() };
                assert_eq!((back.dy, back.expr), (0.0, Expr::Happy), "{style:?} {w}x{h}");
            }
        }
    }
}

#[test]
fn the_rump_hangs_under_the_lip_only_while_it_is_out() {
    for style in [Style::Notch, Style::Pill] {
        for (w, h) in SIZES {
            let s = shape(style, w, h);
            let r = corner_radius(style, s);
            let mut t = 0.0;
            while t < Story::PantatLubang.secs() {
                let back: Vec<_> = at(style, w, h, t).parts.into_iter().filter(|p| p.layer == Layer::Back).collect();
                assert_eq!(back.len(), usize::from(out_k(t) > 0.0), "{style:?} {w}x{h} t={t}");
                for p in back {
                    let b = p.draw.bounds();
                    // Never above the island's top, over the flat of the lip, at most 30 below it.
                    assert!(b.y >= s.y - 1e-3 && b.y + b.h <= s.y + s.h + 30.0, "{style:?} {w}x{h} t={t}: {b:?}");
                    assert!(b.x >= s.x + r - 2.0 && b.x + b.w <= s.x + s.w - r, "{style:?} {w}x{h} t={t}: {b:?}");
                }
                t += 0.02;
            }
        }
    }
}

#[test]
fn the_lip_dents_with_the_wiggle_and_stretches_with_the_kick() {
    for style in [Style::Notch, Style::Pill] {
        let depth = |t: f32| at(style, 190.0, 34.0, t).deform.dents.first().map_or(0.0, |d| d.depth);
        assert_eq!(depth(1.0), 0.0);
        assert!(depth(4.75) > depth(3.0) && depth(3.0) >= 0.0, "{style:?}");
        assert_eq!(depth(5.4), 0.0);
        // Nothing else moves the island: the slot head shows all along.
        let mut t = 0.0;
        while t < Story::PantatLubang.secs() {
            let d = at(style, 190.0, 34.0, t).deform;
            assert!(d.swing_deg == 0.0 && d.shift == (0.0, 0.0) && d.tilt_deg == 0.0, "{style:?} t={t}");
            t += 0.02;
        }
    }
}

#[test]
fn a_wind_down_lifts_the_head_home_and_fades_the_rump() {
    for style in [Style::Notch, Style::Pill] {
        for cut in [0.4, 0.8, 1.4, 3.0, 4.75, 6.3] {
            let frames = wind_down_frames(Story::PantatLubang, cut, 0.0, |beat| shot(&stage(style, 190.0, 34.0, beat, true)));
            for (ms, beat, shot) in &frames {
                assert!(matches!(shot.slot, Slot::Story(m) if m.alpha == 1.0), "{style:?} cut {cut} +{ms}");
                if beat.alpha < 0.25 { assert!(is_rest(style, &shot.deform), "{style:?} cut {cut} +{ms}") }
            }
            assert_eq!(frames.last().unwrap().2, Shot::rest(style, shape(style, 190.0, 34.0)), "{style:?} cut {cut}");
        }
    }
}

#[test]
fn the_rump_wears_the_corgi_coat() {
    for coat in CorgiColor::ALL.iter().copied() {
        let look = CatLook { mascot: Mascot::Corgi, corgi: coat, ..CatLook::default() };
        let st = Stage { look, ..stage(Style::Pill, 190.0, 34.0, playing(3.0), false) };
        let mut rgb = Vec::new();
        shot(&st).parts.iter().for_each(|p| fills(&p.draw, &mut rgb));
        let ink = corgi_ink(coat);
        assert!(rgb.contains(&ink.head) && rgb.contains(&ink.white), "{coat:?}");
        assert_eq!(ink.patch.is_some_and(|p| rgb.contains(&p)), ink.patch.is_some(), "{coat:?}");
    }
}
```

- [ ] **Step 2: Run** `cargo test --locked pantat_lubang`. Expected: FAIL (the stub rests).

- [ ] **Step 3: Implement** `shot`.

- [ ] **Step 4: Run** `cargo test --locked pantat_lubang`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/pantat_lubang.rs
git commit -m "feat(play): Pantat di lubang, the corgi stuck in the island's floor

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.16: The corgi stories join the pool (on `corgi-d`, after the three lanes merge)

**Files:**
- Modify: `src/ui/play/stories/mod.rs`: `ready()` (`:33-47`), `every_story_is_ready` (`:1232-1244`: remove the foundation's `.filter(|s| s.mascot() != Mascot::Corgi)`, comment "All thirteen"), delete the foundation's `the_corgi_stories_rest_until_their_timelines_land`.
- Modify: `src/ui/play/trigger.rs` tests: the foundation's `the_corgi_owns_three_stories_that_wait_for_their_timelines` (rename `the_corgi_owns_three_stories_two_without_the_clock`, flip its pool loop); `[Mascot::Cat, Mascot::Falk, Mascot::Octopus]` at `:234, :245, :255, :264, :275, :321, :341` become `Mascot::ALL.iter().copied()` (or `*Mascot::ALL`); `the_hour_prefers_a_clock_story_and_the_greeting_a_warm_one` (`:345-370`) gains two asserts; `has_ready_says_whether_the_pool_has_a_story` gains one.
- Modify: `src/ui/settings_layout.rs:8771` `[Mascot::Cat, Mascot::Octopus, Mascot::Falk]` gains `Mascot::Corgi`.

**Interfaces:**
- Consumes: the three `shot`s.
- Produces: `ready(Story::Zoomies | Story::AmbilAngka | Story::PantatLubang) == true`; `pool(Mascot::Corgi, true) == [Zoomies, AmbilAngka, PantatLubang]`, `pool(Mascot::Corgi, false) == [Zoomies, PantatLubang]`.

- [ ] **Step 1: Write the failing tests** (the edits above, then in `trigger.rs`):

```rust
#[test]
fn the_corgi_owns_three_stories_two_without_the_clock() {
    let corgi = [Story::Zoomies, Story::AmbilAngka, Story::PantatLubang];
    assert!(corgi.iter().all(|s| s.mascot() == Mascot::Corgi));
    assert_eq!(pool(Mascot::Corgi, true), corgi.to_vec());
    assert_eq!(pool(Mascot::Corgi, false), vec![Story::Zoomies, Story::PantatLubang]);
    assert_eq!(corgi.map(Story::secs), [8.6, 8.6, 7.6]);
    assert!(has_ready(Mascot::Corgi, true) && has_ready(Mascot::Corgi, false));
}
```

and in `the_hour_prefers_a_clock_story_and_the_greeting_a_warm_one`, inside the `roll` loop:

```rust
assert_eq!(pick(Mascot::Corgi, false, None, Moment::Greeting, roll), Story::Zoomies);
assert_eq!(pick(Mascot::Corgi, true, None, Moment::Hour, roll), Story::AmbilAngka);
```

and `assert!(has_ready(Mascot::Corgi, false));` at the end of `has_ready_says_whether_the_pool_has_a_story`.

- [ ] **Step 2: Run** `cargo test --locked trigger`, `cargo test --locked every_story_is_ready`, `cargo test --locked mascot_play_row_is_offered_to_every_mascot`. Expected: FAIL (`ready` still leaves the three out).

- [ ] **Step 3: Implement:** add `| Story::Zoomies | Story::AmbilAngka | Story::PantatLubang` to `ready()`.

- [ ] **Step 4: Run** the three filters again, then `cargo test --locked play` and `cargo test --locked settings_layout`. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/play/stories/mod.rs src/ui/play/trigger.rs src/ui/settings_layout.rs
git commit -m "feat(play): the corgi's three stories join the pool

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task D.17: Track D green

**Files:** none beyond fixes the run demands.

- [ ] **Step 1: Run** `cargo test --locked` on `corgi-d`. Expected: PASS (on a PC with a `Z:` drive the `app::record` probe of `Z:\no\such\drive` fails; that is the environment).
- [ ] **Step 2:** `cargo build --release --locked` (no warnings from the new modules: every `dead_code` allowance is gone or still needed).
- [ ] **Step 3:** Delete the leaked temp files: `rm -rf target/test-tmp` ([[test-tmp-leak]]).
- [ ] **Step 4: Commit** only if a fix was needed:

```bash
git add -A src
git commit -m "test(play): track D green

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

Hand back to the integrator: the commits, and the hand checks for the owner (each story in both styles at 160 x 28, 190 x 34 and 300 x 44, with the clock on and off where it plays; each coat; the carried digit's size in the mouth; the demo scenes `bata-play-zoomies-*`, `bata-play-ambil-*`, `bata-play-pantat-*`, `bata-play-corgi-body` with `DI_CORGI_COLOR`).

## Conflicts and merge points (with the contract and track A)

1. **`Pose.ear_flap` (robot.rs).** The master contract names no pose input for the corgi's ears. Part D adds `Pose.ear_flap: f32` (degrees, both ears outward, added to the face's own turn) and `MascotShot.ear_flap` that feeds it. Track A's corgi painter must read `Pose.ear_flap` and add it to each ear's outward turn (left ear `-`, right ear `+`, about the pivots (19, 31) and (45, 31), the sheet's `flap`). If A adds its own field for the happy-notice kibas, the integrator keeps one field named `ear_flap` and points both at it (A's `Beats` writes it, D's `MascotShot::pose` adds to it).
2. **`render.rs` `a_head_part_stays_inside_its_bounds`.** D tests the corgi with flaps of 26 and -16 degrees. Once A's painter reads the flap, if the folded ear's tip at 26 degrees leaves `HEAD_INK` (`-9, -19, 73, 68`), grow `HEAD_INK` (A's measure in the same test gives the number) rather than shrinking the stories' flap.
3. **Faces the stories rely on:** `Expr::Happy` shows the tongue, `Expr::Think`, `Expr::Alert` raise the ears, at the corgi's grid; D never draws a tongue or ears itself.
4. **`demo.rs`:** A adds `maskot-corgi`, D adds seven scenes: the `SCENES` length is the foundation's plus both; the header doc gets both bullets.
5. **`settings_layout.rs`:** D only adds `Mascot::Corgi` to the array at `:8771`. If A adds a test asserting the corgi shows "Animasi untuk maskot ini menyusul." (`Key::MascotPlayComing`), D's merge flips it: the corgi has ready stories once D lands.
6. **Full `MascotShot` literals A adds** (if any): each needs `ear_flap: 0.0`.
