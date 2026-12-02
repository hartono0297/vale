# Part B: Bandana

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this part task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Master plan: [../2026-12-01-maskot-corgi.md](../2026-12-01-maskot-corgi.md) (contract, global constraints, merge protocol).

**Goal:** The new accessory Bandana (a raspberry neckerchief #D23F6A with three #F07A9A dots, knotted under the chin) is worn by all four mascots, shows on the Jadi muka notch wherever the bow tie shows, has its Settings tile in rows of at most six (6 + 5 when narrow, one row when the eleven fit), and gets a column on the demo accessories sheet. Every clamp family stays green on all four mascots.

**Branch:** `corgi-b`, worktree `.claude/worktrees/corgi-b`, cut from the foundation commit on `corgi`.

**Depends on:** Part 0 (foundation): `CatAccessory::Bandana` (last, stored name `Bandana`), `Key::AccBandana` ("Bandana" / "Bandana"), `Mascot::Corgi` with `anchors(Mascot::Corgi)` tie (32, 58), and placeholder arms (empty pieces) wherever a match on `CatAccessory` is exhaustive.

**Interfaces produced:**

- `src/ui/cat_style.rs`:
  - `pub(crate) fn bandana_fit(m: Mascot) -> ((f32, f32), f32)`: the knot (grid units) and the drop (how far the point hangs below the knot; the sheet's is 10). Pinned: Cat ((32, 51.5), 10), Falk ((32, 52.5), 9), Octopus ((32, 45.5), 8.5), Corgi ((32, 55.5), 6).
  - `fn bandana_pieces(knot: (f32, f32), drop: f32, dot_r: f32) -> Vec<Piece>` (private): the sheet's shape scaled down by `drop / BANDANA_DROP`, then the three dots.
  - Private consts `BANDANA_DROP = 10.0`, `BANDANA_DOT_R = 0.9`, `BANDANA_EDGE = 1.4`, `FACE_BANDANA_K = 0.36`, `FACE_BANDANA_DY = 6.4`, `FACE_BANDANA_DOT_R = 1.6`.
  - `pieces(m, CatAccessory::Bandana)` is never empty: one raspberry `Piece::Shape` and three knot-pink `Piece::Dot`s, every one on `Anchor::Head`.
  - `face_wears(CatAccessory::Bandana, kind) == face_wears(CatAccessory::Bowtie, kind)` for every `kind`; `face_half(CatAccessory::Bandana) == (FACE_HALF_W, FACE_HALF_H_TIE)`; `face_pieces(CatAccessory::Bandana, ..)` gives four `FaceAnchor::Face` pieces under the eyes (the dots `inner`).
- `src/ui/settings_layout.rs`: `ACC_PER_ROW = 6`.
- `src/ui/render.rs` (debug only): `#[cfg(debug_assertions)] fn accessory_sheet_columns(card: Rect, n: usize) -> Vec<(Rect, f32)>`: each column's cell and the face size drawn in it.

## Before you start

- Read `docs/memory/index.md` and the notes [[cat-accessories]], [[maskot-falk-gurita]], [[notch-colour-style]] (the face-notch accessories part), [[settings-spacing]], [[parallel-worktrees-shared-target]], [[test-tmp-leak]].
- Read `docs/design/maskot-corgi.html`, first script block, `accessory('bandana', a)`: the shape is `M x-15 y-2.5 Q x y+1.5 x+15 y-2.5 L x+2 y+8.5 Q x y+10 x-2 y+8.5 Z`, fill and 1.4 round stroke #D23F6A, then dots r 0.9 #F07A9A at (x-5, y+1.5), (x+4, y+2.5), (x, y+5.5), with (x, y) the tie anchor.
- Line numbers below are as of commit `1bffca3`; the foundation shifts them by a few lines. Find each place by the named function.
- While building, run only the focused filters given in each task; the full suite runs once, in Task B.5.

## Why the bandana does not hang the sheet's full 10 units on every mascot (tuning record)

The sheet draws the bandana below a head on a tall canvas. In the app the mascot sits in the idle island's 26 px slot, and at the smallest notch (28 px tall) the deepest grid point that survives the dance's 1.5 dip nod is about 62.8. The deepest accessory point every clamp family already passes is the cat scarf's tail, box bottom 62.3 (61.5 plus its 1.6 edge / 2). So the bandana's box (the tip's control point plus its 0.7 half stroke) stays at or above **62.2** on every mascot, and its point is shortened (the whole shape scaled vertically about the knot) where the tie sits low:

| Mascot | contract tie | knot | drop | box (l, t, r, b) |
|---|---|---|---|---|
| Cat | (32, 51.5) | (32, 51.5) | 10 (the sheet) | (16.3, 48.3, 47.7, 62.2) |
| Falk | (32, 52.5) | (32, 52.5) | 9 | (16.3, 49.55, 47.7, 62.2) |
| Octopus | (32, 45.5) | (32, 45.5) | 8.5 | (16.3, 42.675, 47.7, 54.7) |
| Corgi | (32, 58) | (32, 55.5), lifted 2.5 | 6 | (16.3, 53.3, 47.7, 62.2) |

- **Octopus 8.5:** `stories::BARE_OCTOPUS_INK` (bottom 56.5, measured from the scarf) must hold the bare mantle's ink with every face; the sad and sleep faces bob the head 1.5 down. At drop 8.5 the tip's ink reaches 45.5 + 9.25 x 0.85 + 0.7 + 1.5 = 55.56, inside 56.5. `BARE_OCTOPUS_INK` is not changed (it is track D's story geometry).
- **Corgi lift 2.5, drop 6:** at the contract tie (32, 58) the point could hang only 3.5 units, a flat strip. Lifted to 55.5, the top edge's middle (55.2, 54.5 with its stroke) clears the happy tongue's bottom (54.6) and the point hangs 6 units over the chin. This is the one place the bandana is not knotted exactly at the tie anchor; the owner checks it on the demo (Task B.5).

## Task B.1: Bandana pieces on all four mascots

**Files:**
- Modify: `src/ui/cat_style.rs`: `pieces` (320-334: doc and the `new_pieces` arm), `new_pieces` (336-429: doc and a `Bandana` arm before `_ => vec![]`), new consts and fns after `NIGHTCAP_TIP_OCTOPUS` (431), `cat_pieces` "Not the cat's seven" arm (583-587: must list `Bandana`); tests `every_accessory_has_pieces_on_the_right_anchor` (2215-2263), `old_pieces` empty arm (2477-2482), `every_mascot_wears_every_accessory` (2675-2689), new tests inserted right after it (before `caps_sit_on_each_mascots_top`, 2691).
- Modify: `src/theme.rs` tests `accessories_keep_their_order_and_names` (905-912) and the count at 959.
- Modify: `src/ui/mascot.rs` tests: new test right after `every_mascot_paints_every_face_and_accessory` (880-890).

**Interfaces:**
- Consumes: `CatAccessory::Bandana`, `Mascot::Corgi`, `anchors(m).tie`, `RASPBERRY` (0xD23F6A) and `BOW_KNOT` (0xF07A9A) (already in `cat_style.rs`, 190-191), `piece_bounds`, test helpers `painter()`, `contains()`, `bounds_of()`, mascot.rs `render`, `px`, `assert_near`.
- Produces: `pub(crate) fn bandana_fit(m: Mascot) -> ((f32, f32), f32)`, `fn bandana_pieces(knot: (f32, f32), drop: f32, dot_r: f32) -> Vec<Piece>`, `pieces(m, CatAccessory::Bandana)` for every mascot.

- [ ] **Step 1: Write the failing tests**

In `src/ui/cat_style.rs` tests (inserted after `every_mascot_wears_every_accessory`), with `const BANDANA_FLOOR: f32 = 62.2;` at the top of the inserted block (doc: the deepest a bandana's box may reach: a hair above the cat scarf tail's 62.3, which every clamp family passes):

`the_cats_bandana_is_the_sheets_neckerchief`: the sheet's piece at the cat's tie (32, 51.5), exactly:
```rust
use Seg::{Close, Line, Move, Quad};
let dot = |cx, cy| (Anchor::Head, Piece::Dot { cx, cy, r: 0.9, tone: Tone::Fixed(0xF07A9A) });
assert_eq!(
    pieces(Mascot::Cat, CatAccessory::Bandana),
    vec![
        (
            Anchor::Head,
            Piece::Shape {
                segs: vec![
                    Move(17.0, 49.0),
                    Quad(32.0, 53.0, 47.0, 49.0),
                    Line(34.0, 60.0),
                    Quad(32.0, 61.5, 30.0, 60.0),
                    Close,
                ],
                fill: Tone::Fixed(0xD23F6A),
                edge: Some(1.4),
            },
        ),
        dot(27.0, 53.0),
        dot(36.0, 54.0),
        dot(32.0, 57.0),
    ]
);
```

`every_bandana_hangs_under_the_chin_above_the_floor`:
```rust
let fits: Vec<_> = Mascot::ALL.iter().map(|m| bandana_fit(*m)).collect();
assert_eq!(fits, [((32.0, 51.5), 10.0), ((32.0, 52.5), 9.0), ((32.0, 45.5), 8.5), ((32.0, 55.5), 6.0)]);
let want_top = [48.3, 49.55, 42.675, 53.3];
let want_bottom = [62.2, 62.2, 54.7, 62.2];
let p = painter();
for (i, &m) in Mascot::ALL.iter().enumerate() {
    let ((kx, ky), drop) = bandana_fit(m);
    let tie = anchors(m).tie;
    assert_eq!(kx, tie.0, "{m:?}");
    assert!(ky <= tie.1 && drop >= 6.0 && drop <= 10.0, "{m:?}");
    let v = pieces(m, CatAccessory::Bandana);
    assert_eq!(v.len(), 4, "{m:?}");
    assert!(v.iter().all(|(a, _)| *a == Anchor::Head), "{m:?}");
    assert!(matches!(v[0].1, Piece::Shape { fill: Tone::Fixed(0xD23F6A), edge: Some(e), .. } if e == 1.4));
    let (l, t, r, b) = bounds_of(&v);
    assert!((l - 16.3).abs() < 1e-3 && (r - 47.7).abs() < 1e-3, "{m:?}: {l}..{r}");
    assert!((t - want_top[i]).abs() < 1e-3, "{m:?}: top {t}");
    assert!((b - want_bottom[i]).abs() < 1e-3 && b <= BANDANA_FLOOR + 1e-3, "{m:?}: bottom {b}");
    // The three dots lie wholly on the cloth, however short the point.
    let built = p.extras(m, CatAccessory::Bandana);
    let cloth = built[0].geom.as_ref().expect("the shape's path");
    for (_, piece) in &v[1..] {
        let Piece::Dot { cx, cy, r, tone } = *piece else { panic!("{m:?}: {piece:?}") };
        assert_eq!((r, tone), (0.9, Tone::Fixed(0xF07A9A)), "{m:?}");
        for (x, y) in [(cx - r, cy), (cx + r, cy), (cx, cy - r), (cx, cy + r)] {
            assert!(contains(cloth, x, y), "{m:?}: dot edge ({x}, {y}) off the cloth");
        }
    }
}
```

Edit the existing tests so they read exactly (if the foundation already made a line read so, leave it):
- `every_accessory_has_pieces_on_the_right_anchor`: `assert_eq!(CatAccessory::ALL.len(), 11);` and the `Anchor::Head` list `[CatAccessory::Nightcap, CatAccessory::Scarf, CatAccessory::Crown, CatAccessory::Bandana]`. The `for &a in &CatAccessory::ALL[1..]` loop has no Bandana exception (remove one if the foundation added it).
- `every_mascot_wears_every_accessory`: the assertion is `assert_eq!(p.is_empty(), *acc == CatAccessory::None, "{m:?} {acc:?}");` with no Bandana exception.
- `old_pieces`: the empty arm is `CatAccessory::None | CatAccessory::Headphone | CatAccessory::Sailor | CatAccessory::Bowtie | CatAccessory::Bandana => vec![]` (the one line `| CatAccessory::Bandana` added after `| CatAccessory::Bowtie`, keeping the existing one-variant-per-line layout); every other line of `old_pieces` stays byte-for-byte. `the_cats_accessories_are_unchanged` keeps `ALL[..7]`.

In `src/theme.rs`: `accessories_keep_their_order_and_names` expects `["None", "Glasses", "Bow", "Nightcap", "Scarf", "Flower", "Crown", "Headphone", "Sailor", "Bowtie", "Bandana"]` and also asserts `assert_eq!(CatAccessory::from_name("Bandana"), Some(CatAccessory::Bandana));`; line 959 reads `assert_eq!(CatAccessory::ALL.len(), 11);`.

In `src/ui/mascot.rs` tests, `the_bandana_is_painted_under_every_chin` (64 px, one px per grid unit, the software WIC helper `render`):
```rust
use crate::ui::cat_style::bandana_fit;
for &m in Mascot::ALL {
    let ((_, ky), _) = bandana_fit(m);
    let row = (ky + 2.0) as u32;
    let with = render(CatLook { mascot: m, accessory: CatAccessory::Bandana, ..CatLook::default() }, Expr::Idle, Pose::default());
    let without = render(CatLook { mascot: m, ..CatLook::default() }, Expr::Idle, Pose::default());
    assert_near(px(&with, 32, row), 0xD23F6A);
    assert_ne!(px(&without, 32, row), px(&with, 32, row), "{m:?}");
}
```
(The pixel (32, knot + 2) sits on the cloth, clear of the three dots, for every drop in the table.)

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked -- bandana every_mascot_wears_every_accessory every_accessory_has_pieces accessories_keep_their_order`
Expected: FAIL. First as a compile error (`bandana_fit` is missing); once it exists as a stub, `the_cats_bandana_is_the_sheets_neckerchief`, `every_bandana_hangs_under_the_chin_above_the_floor`, `the_bandana_is_painted_under_every_chin`, `every_mascot_wears_every_accessory` and `every_accessory_has_pieces_on_the_right_anchor` fail on the empty Bandana.

- [ ] **Step 3: Implement**

In `src/ui/cat_style.rs`, after `NIGHTCAP_TIP_OCTOPUS`:
- `const BANDANA_DROP: f32 = 10.0;` (the sheet's point, below the knot), `const BANDANA_DOT_R: f32 = 0.9;`, `const BANDANA_EDGE: f32 = 1.4;`, each with a one-line doc.
- `pub(crate) fn bandana_fit(m: Mascot) -> ((f32, f32), f32)`: `let (x, y) = anchors(m).tie;` then an exhaustive `match m` giving (lift, drop): Cat (0.0, 10.0), Falk (0.0, 9.0), Octopus (0.0, 8.5), Corgi (2.5, 6.0); returns `((x, y - lift), drop)`. Its doc carries the tuning record above in three lines (box at or above 62.2, the cat scarf's tail depth; octopus held by `BARE_OCTOPUS_INK`; corgi lifted off the contract tie).
- `fn bandana_pieces((x, y): (f32, f32), drop: f32, dot_r: f32) -> Vec<Piece>`: `let s = drop / BANDANA_DROP;` the shape `Move(x - 15.0, y - 2.5 * s)`, `Quad(x, y + 1.5 * s, x + 15.0, y - 2.5 * s)`, `Line(x + 2.0, y + 8.5 * s)`, `Quad(x, y + 10.0 * s, x - 2.0, y + 8.5 * s)`, `Close`, `fill: fixed(RASPBERRY)`, `edge: Some(BANDANA_EDGE)`; then `Piece::Dot`s r `dot_r`, `fixed(BOW_KNOT)`, at `(x - 5.0, y + 1.5 * s)`, `(x + 4.0, y + 2.5 * s)`, `(x, y + 5.5 * s)`, in that order.
- `pieces`: the arm becomes `CatAccessory::Headphone | CatAccessory::Sailor | CatAccessory::Bowtie | CatAccessory::Bandana => new_pieces(m, accessory)`; doc: "all four wear the headphone, the sailor cap, the bow tie and the bandana".
- `new_pieces`: doc "Headphone, sailor cap, bow tie and bandana, from `anchors(m)`"; new arm `CatAccessory::Bandana => { let (knot, drop) = bandana_fit(m); bandana_pieces(knot, drop, BANDANA_DOT_R).into_iter().map(head).collect() }`.
- `cat_pieces`: its empty arm lists `| CatAccessory::Bandana` (the foundation's placeholder may already); `mascot_pieces` keeps its wildcard.

- [ ] **Step 4: Run them to see them pass**

Run: `cargo test --locked -- bandana every_mascot_wears_every_accessory every_accessory_has_pieces accessories_keep_their_order the_cats_accessories_are_unchanged accessory_paths_are_built_once`
Expected: PASS.

- [ ] **Step 5: Run the clamp families (the bandana on all four mascots)**

Run: `cargo test --locked -- stays_in no_accessory_covers_a_faces_cream_extras carries_its_accessory a_head_part every_mascot_paints_every_face_and_accessory the_accessory_does_not_change_the_face caps_sit_on_each_mascots_top`
(`stays_in` covers the notice badge, the dancing, looking and typing idle-island families and the bare octopus's ink box.)
Expected: PASS.

If one fails on `Bandana`, tune only `bandana_fit` and only in steps of 0.5: lower that mascot's drop (the corgi: raise its lift once its drop is 6.0); for `a_bare_octopus_stays_inside_its_ink_box_with_every_face_and_accessory`, lower the octopus's drop. Never change `anchors()`, `BARE_OCTOPUS_INK`, `HEAD_INK` or another accessory. Re-run Step 4 and Step 5, update the pinned `fits`, `want_top` and `want_bottom` in `every_bandana_hangs_under_the_chin_above_the_floor` and the `bandana_fit` doc, and name the change in the commit message.

- [ ] **Step 6: Commit**

```
git add src/ui/cat_style.rs src/ui/mascot.rs src/theme.rs
git commit -m "feat(mascot): bandana on every mascot, fitted to the idle island

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

## Task B.2: Bandana on the Jadi muka notch

**Files:**
- Modify: `src/ui/cat_style.rs`: face consts (857-878: `FACE_HALF_H_TIE` doc, three new consts after `FACE_TIE_DY`), `face_half` (1048-1058), `face_wears` (1085-1101), `face_pieces` (1103-1247: doc bullet and a `Bandana` arm after the `Bowtie` arm); new test inserted after `the_face_eyes_box_holds_every_eye` (2100-2122).
- Modify: `src/ui/geometry.rs`: the comment in `every_face_accessory_stays_inside_the_notch` (2721-2722) only.

**Interfaces:**
- Consumes: `bandana_pieces`, `BANDANA_DROP`, `anchors(Mascot::Cat).tie`, `FacePiece`, `FaceAnchor::Face`, test helper `idle_face`.
- Produces: `face_wears(Bandana, k) == face_wears(Bowtie, k)`; `face_half(Bandana) == (FACE_HALF_W, FACE_HALF_H_TIE)`; `face_pieces(Bandana, ..)`: four pieces, `FaceAnchor::Face`, origin (32, 51.5), `k = FACE_BANDANA_K * unit`, `at = (eyes.0, eyes.1 + FACE_BANDANA_DY * unit)`.

Placement, in face grid units from the eyes' centre: the bow tie's box runs 5.19 to 9.81 down. The bandana at k 0.36 with its knot 6.4 down runs 6.4 - 3.2 x 0.36 = 5.248 to 6.4 + 10.7 x 0.36 = 10.252 down and 15.7 x 0.36 = 5.652 across: no higher than the bow tie (clear of the eyes, whose lowest mark ends 5.0 down) and inside `FACE_HALF_H_TIE` (10.5), so the face keeps `FACE_SCALE` on 190 x 34 and the bow tie's scale everywhere else. The dots grow to r 1.6 (cloth units) so they read at about 1.5 dip across; each still lies on the cloth.

- [ ] **Step 1: Write the failing test**

`the_face_bandana_hangs_under_the_eyes_like_the_bow_tie` (cat_style tests):
```rust
use crate::config::Style;
use crate::ui::geometry::NotchSize;
for kind in [ShapeKind::Idle, ShapeKind::MediaCompact, ShapeKind::MediaLyric, ShapeKind::PomodoroCompact, ShapeKind::RecordCompact] {
    assert!(face_wears(CatAccessory::Bandana, kind), "{kind:?}");
    assert_eq!(face_wears(CatAccessory::Bandana, kind), face_wears(CatAccessory::Bowtie, kind));
}
assert_eq!(face_half(CatAccessory::Bandana), (FACE_HALF_W, FACE_HALF_H_TIE));
assert_eq!(face_half(CatAccessory::Bandana), face_half(CatAccessory::Bowtie));
let (shape, eyes, unit) = idle_face(Style::Notch, NotchSize::DEFAULT, CatAccessory::Bandana);
let v = face_pieces(CatAccessory::Bandana, ShapeKind::Idle, shape, eyes, unit);
assert_eq!(v.len(), 4);
for p in &v {
    assert_eq!(p.anchor, FaceAnchor::Face);
    assert_eq!(p.origin, (32.0, 51.5));
    assert!((p.k - 0.36 * unit).abs() < 1e-5);
    assert!((p.at.0 - eyes.0).abs() < 1e-4 && (p.at.1 - (eyes.1 + 6.4 * unit)).abs() < 1e-4);
}
let look = CatLook { accessory: CatAccessory::Bandana, ..CatLook::default() };
assert!(!v[0].inner && v[0].main_rgb(look) == 0xD23F6A);
for p in &v[1..] {
    assert!(p.inner && p.main_rgb(look) == 0xF07A9A);
    assert!(matches!(p.piece, Piece::Dot { r, .. } if r == 1.6));
}
// In face grid units below the eyes' centre: no higher than the bow tie,
// inside the bow tie's box.
let down = |p: &FacePiece, k: f32, dy: f32| {
    let (l, t, r, b) = piece_bounds(&p.piece);
    ((t - p.origin.1) * k + dy, (b - p.origin.1) * k + dy, (r - l) / 2.0 * k)
};
let (top, bottom, half) = down(&v[0], 0.36, 6.4);
let tie = face_pieces(CatAccessory::Bowtie, ShapeKind::Idle, shape, eyes, unit);
let tie_top = tie.iter().map(|p| down(p, 0.55, 7.5).0).fold(f32::MAX, f32::min);
assert!(top >= tie_top - 1e-4, "{top} above the bow tie's {tie_top}");
assert!(bottom <= FACE_HALF_H_TIE && bottom > 10.0, "{bottom}");
assert!((half - 5.652).abs() < 1e-3, "{half}");
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test --locked the_face_bandana_hangs_under_the_eyes_like_the_bow_tie`
Expected: FAIL (`face_pieces` gives the foundation's empty Vec, and `face_half` gives `FACE_HALF_H`).

- [ ] **Step 3: Implement**

- Consts after `FACE_TIE_DY`: `const FACE_BANDANA_K: f32 = 0.36;`, `const FACE_BANDANA_DY: f32 = 6.4;`, `const FACE_BANDANA_DOT_R: f32 = 1.6;`, documented as "the bandana under the eyes: its size against the head's, how far below the eye line its knot sits (grid units), its dots' radius (cloth units, so they read)". `FACE_HALF_H_TIE` doc: "The same down with the bow tie (it reaches 9.8) or the bandana (10.3) under the eyes."
- `face_half`: `CatAccessory::Bowtie | CatAccessory::Bandana => (FACE_HALF_W, FACE_HALF_H_TIE)`.
- `face_wears`: add `| CatAccessory::Bandana` after `| CatAccessory::Bowtie`; doc: "the glasses, the bow tie, the bandana, the earcups and the hats' brims". Remove any Bandana exclusion the foundation put in it.
- `face_pieces`: doc bullet "- Bow tie, bandana: small, under the eyes."; arm (replacing the foundation's placeholder):
  ```rust
  CatAccessory::Bandana => {
      let at = (eyes.0, eyes.1 + FACE_BANDANA_DY * unit);
      let knot = anchors(Mascot::Cat).tie;
      bandana_pieces(knot, BANDANA_DROP, FACE_BANDANA_DOT_R)
          .into_iter()
          .map(|p| {
              let dot = matches!(p, Piece::Dot { .. });
              make(p, knot, FACE_BANDANA_K * unit, 0.0, at, FaceAnchor::Face, dot)
          })
          .collect()
  }
  ```
- `src/ui/geometry.rs` 2721-2722, comment only: "The narrow views wear the glasses, the bow tie, the bandana, the earcups and the hats' brims, never the corner pieces or the scarf."

- [ ] **Step 4: Run it and the face families to see them pass**

Run: `cargo test --locked -- the_face_bandana_hangs_under_the_eyes_like_the_bow_tie face_pieces_hold_3_to_1_or_have_an_edge every_face_accessory_stays_inside_the_notch every_worn_piece_moves_with_the_eyes the_face_and_its_pieces_stay_inside_when_they_move the_idle_face_and_clock_are_centred_and_full_size_on_the_default_notch edge_pieces_never_paint_outside_the_island lyric_fit_in_face_mode the_face_content_trim`
Expected: PASS. If `face_pieces_hold_3_to_1_or_have_an_edge` fails it is the edge rule, not the bandana: report it, do not add a fixed edge.

- [ ] **Step 5: Commit**

```
git add src/ui/cat_style.rs src/ui/geometry.rs
git commit -m "feat(face): bandana under the eyes on the face notch, wherever the bow tie shows

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

## Task B.3: Eleven accessory tiles in Settings (6 + 5)

**Files:**
- Modify: `src/ui/settings_layout.rs`: `ACC_PER_ROW` (3720-3725, value and doc), `cat_page` comment (3757); tests `the_kucing_card_has_color_backdrop_and_accessory_rows` (12582-12619), `the_maskot_page_offers_three_mascots_and_their_coats` (only lines 12729 and 12759-12771: the accessory count and rows); new test inserted after the latter (ends ~12782).
- Modify: `src/ui/settings_controls.rs` tests: new test after `a_faded_cat_fades_as_one_piece` (2533-2562).

**Interfaces:**
- Consumes: `accessory_per_row(width: f32, n: usize) -> usize`, test helpers `layout_for`, `accessory_tiles`, `states()`, `render_cat`; `accessory_key`, `Key::AccBandana` (foundation).
- Produces: `ACC_PER_ROW = 6`.

Widths: at the minimum client (720) the tile span is 680 - 224 = 456 px; eleven tiles need 11 x 54 + 10 x 8 = 674, so they wrap: six per row leaves 26.4 px between tiles (five left 46.5). The capped 760 column gives a span of 728: one row. Two rows when narrow, as on `main` today, so the page height does not change.

- [ ] **Step 1: Write the failing test**

`eleven_accessory_tiles_wrap_six_then_five` (settings_layout tests):
```rust
assert_eq!(CatAccessory::ALL.len(), 11);
assert_eq!(accessory_per_row(456.0, 11), 6);
assert_eq!(accessory_per_row(673.0, 11), 6);
assert_eq!(accessory_per_row(674.0, 11), 11);
assert_eq!(accessory_per_row(728.0, 11), 11);
for lang in [Lang::Id, Lang::En] {
    for (w, h, want) in [(CLIENT_W, CLIENT_H, vec![6, 5]), (1400.0, 900.0, vec![11])] {
        let s = State { lang, robot: true, cat_accessory: CatAccessory::Bandana, ..states()[0].clone() };
        let l = layout_for(s, Section::Cat, w, h);
        let acc = accessory_tiles(&l);
        let order: Vec<CatAccessory> = acc.iter().map(|(v, _)| *v).collect();
        assert_eq!(order, CatAccessory::ALL);
        let mut rows: Vec<f32> = acc.iter().map(|(_, r)| r.y).collect();
        rows.dedup();
        let counts: Vec<usize> = rows.iter().map(|y| acc.iter().filter(|(_, r)| r.y == *y).count()).collect();
        assert_eq!(counts, want, "{lang:?} {w}");
        if want.len() > 1 {
            assert_eq!(acc[6].1.x, acc[0].1.x, "the columns line up");
        }
        // The chosen one is named "Bandana" in both languages.
        assert_eq!(text(lang, accessory_key(CatAccessory::Bandana)), "Bandana");
        assert!(l.texts.iter().any(|t| t.text == "Bandana"), "{lang:?}");
    }
}
```

Edit the existing tests:
- `the_kucing_card_has_color_backdrop_and_accessory_rows`: comment "a tile for each of the eleven, Tanpa first, the chosen one marked, in rows of six inside the card"; `tiles.chunks(5)` becomes `tiles.chunks(6)` (binding `five` renamed `six`); `tiles[5]` becomes `tiles[6]` in both places (12617, 12619).
- `the_maskot_page_offers_three_mascots_and_their_coats` (track A renames and edits its top; touch only these lines): `assert_eq!(accessory_tiles(&l).len(), 11);`; comment "rows of at most six where eleven do not fit, one row where they do"; `<= 5` becomes `<= 6`.

`the_bandana_tile_shows_the_neckerchief_on_every_mascot` (settings_controls tests; `render_cat` is the tile's own `Painter::cat` on the software WIC target):
```rust
let near = |px: &[u8]| {
    let (b, g, r) = (px[0] as i32, px[1] as i32, px[2] as i32);
    (r - 0xD2).abs() <= 6 && (g - 0x3F).abs() <= 6 && (b - 0x6A).abs() <= 6
};
for &mascot in Mascot::ALL {
    let with = render_cat(1.0, CatLook { mascot, accessory: CatAccessory::Bandana, ..CatLook::default() }, 0x2A2140);
    let without = render_cat(1.0, CatLook { mascot, ..CatLook::default() }, 0x2A2140);
    assert!(with.chunks(4).filter(|p| near(p)).count() > 20, "{mascot:?}");
    assert_eq!(without.chunks(4).filter(|p| near(p)).count(), 0, "{mascot:?}");
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked -- eleven_accessory_tiles_wrap_six_then_five the_kucing_card_has_color_backdrop_and_accessory_rows the_maskot_page_offers the_bandana_tile_shows_the_neckerchief_on_every_mascot`
Expected: FAIL: `accessory_per_row(456.0, 11)` is 5, and at 720 the rows are 5 + 5 + 1. `the_bandana_tile_shows_the_neckerchief_on_every_mascot` already passes (Task B.1 paints the bandana; the tile draws the mascot through the same painter); it pins the tile icon. If the foundation already set `ACC_PER_ROW` to 6, the new test passes at once; keep it as the pin and go on.

- [ ] **Step 3: Implement**

`const ACC_PER_ROW: usize = 6;` with the doc "below it they wrap into rows of `ACC_PER_ROW`: eleven make 6 + 5, no orphan last tile". `cat_page` comment: "The accessories wrap when the eleven do not fit the card's width." If the foundation changed any Kucing-page height or scroll test for a third row of tiles, set it back to `main`'s value (two rows).

- [ ] **Step 4: Run them to see them pass**

Run: `cargo test --locked -- eleven_accessory_tiles_wrap_six_then_five the_kucing_card_has_color_backdrop_and_accessory_rows the_maskot_page_offers the_bandana_tile_shows_the_neckerchief_on_every_mascot settings_layout::`
Expected: PASS.

- [ ] **Step 5: Commit**

```
git add src/ui/settings_layout.rs src/ui/settings_controls.rs
git commit -m "feat(settings): eleven accessory tiles in rows of six, the bandana tile

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

## Task B.4: Eleven columns on the demo accessories sheet

**Files:**
- Modify: `src/ui/render.rs`: `paint_accessories_sheet` (1851-1906) and a new debug-only helper right above it; new test in `mod tests` directly before `a_seated_cat_carries_its_accessory_outside_the_island` (~8694).

**Interfaces:**
- Consumes: `CatAccessory::ALL`, `ROBOT_COMPACT`.
- Produces: `#[cfg(debug_assertions)] fn accessory_sheet_columns(card: Rect, n: usize) -> Vec<(Rect, f32)>`.

With ten columns the 56 px faces were already wider than their 49.6 px cells; with eleven the cells are 44.5 px. The faces are drawn at the cell's width when it is under 56, so the eleven columns stand apart.

- [ ] **Step 1: Write the failing test**

`the_accessories_sheet_has_eleven_columns_apart`:
```rust
use crate::theme::CatAccessory;
let card = Rect { x: 20.0, y: 8.0, w: 580.0, h: 440.0 };
let cols = accessory_sheet_columns(card, CatAccessory::ALL.len());
assert_eq!(cols.len(), 11);
for (cell, size) in &cols {
    assert_eq!(*size, 56.0f32.min(cell.w));
    assert!(*size >= 40.0 && cell.w >= crate::ui::geometry::ROBOT_COMPACT, "{cell:?}");
    assert!(cell.x >= card.x && cell.right() <= card.right() && cell.bottom() <= card.bottom());
}
for pair in cols.windows(2) {
    assert!(pair[0].0.right() < pair[1].0.x, "{:?} / {:?}", pair[0].0, pair[1].0);
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test --locked the_accessories_sheet_has_eleven_columns_apart`
Expected: FAIL (does not compile: `accessory_sheet_columns` is missing).

- [ ] **Step 3: Implement**

`accessory_sheet_columns`: `let col = (card.w - 24.0) / n as f32;` cell `c` is `Rect { x: card.x + 12.0 + c as f32 * col + 3.0, y: card.y + 14.0, w: col - 6.0, h: card.h - 28.0 }` with size `56.0f32.min(col - 6.0)` (the cell's geometry is what `paint_accessories_sheet` uses today). `paint_accessories_sheet` iterates `CatAccessory::ALL.iter().copied().zip(accessory_sheet_columns(card, CatAccessory::ALL.len()))` and draws the five faces at that size (rows still 66 apart), the 26 px one unchanged. Doc: "`bata-accessories`: every accessory on the chosen mascot (`DI_MASCOT`) in its coat, ... eleven columns".

- [ ] **Step 4: Run it to see it pass**

Run: `cargo test --locked the_accessories_sheet_has_eleven_columns_apart` and `cargo build --locked`
Expected: PASS; the build is clean (no warning from the debug-only helper).

- [ ] **Step 5: Commit**

```
git add src/ui/render.rs
git commit -m "chore(demo): accessories sheet holds eleven columns

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

## Task B.5: Full suite, clean up, hand back

**Files:** none changed unless the full run finds something.

- [ ] **Step 1: Run the whole suite**

Run: `cargo test --locked`
Expected: PASS (the `Z:\no\such\drive` probe in `app::record` may fail on a PC with a Z: drive; that is the environment, [[test-tmp-leak]]).

- [ ] **Step 2: Delete the test leftovers**

Run: `rm -rf target/test-tmp` in this worktree (only folders whose `<pid>` is not running if another session shares the target dir).

- [ ] **Step 3: Commit any fix**

If Step 1 needed a fix, commit those paths only:
```
git add <the fixed paths>
git commit -m "fix(mascot): <what the full run found>

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```
If the tree is clean, there is nothing to commit; say so.

- [ ] **Step 4: Hand back to the integrator**

Report: the commits; the `bandana_fit` table as committed (and any 0.5 step tuning from B.1 Step 5); and what the owner checks by hand in the demo: `$env:DI_CAT_ACCESSORY='Bandana'` with `DI_MASCOT` = Cat, Falk, Octopus, Corgi on `--demo-robot bata-accessories` (legible at 26 px, the corgi's lifted knot), and Face style (Jadi muka) with the bandana under the eyes on a Terracotta cat and a corgi coat.

## After track A merges into `corgi` (integrator)

Track A owns `anchors(Mascot::Corgi)` and the corgi's face marks. After A, before B is merged (or right after), re-run:

`cargo test --locked -- bandana stays_in no_accessory_covers_a_faces_cream_extras a_head_part carries_its_accessory every_face_accessory_stays_inside_the_notch the_face_and_its_pieces_stay_inside_when_they_move face_pieces_hold_3_to_1_or_have_an_edge the_bandana_tile_shows`

- If A moved the corgi's tie, `every_bandana_hangs_under_the_chin_above_the_floor` fails on its pinned `fits` by design: set the corgi's lift in `bandana_fit` so its knot is back at y 55.5 (lift = tie y - 55.5), or re-tune with B.1 Step 5's rule, and update the pinned values.
- `face_pieces_hold_3_to_1_or_have_an_edge` then also covers the corgi's four face fills (the raspberry cloth on Jeruk gets the 1 dip edge by the existing rule).

## Self-review

- Spec coverage: piece for every mascot from `anchors(m).tie` (B.1), shown wherever the bow tie shows incl. Jadi muka (B.2), Settings 6 + 5 / one row (B.3), tile icon (B.3), label "Bandana" both languages (B.3 asserts the foundation's key), demo sheet (B.4), clamp families on four mascots with the tuning recorded (B.1 Step 5, tuning record), cat's seven byte-for-byte (B.1: one variant added to the empty arm only).
- No new timer, no new thread, no config key: the bandana is data in `pieces` / `face_pieces`, built once in `extras` like the others.
- Names used across tasks: `bandana_fit`, `bandana_pieces`, `BANDANA_DROP`, `BANDANA_DOT_R`, `BANDANA_EDGE`, `FACE_BANDANA_K`, `FACE_BANDANA_DY`, `FACE_BANDANA_DOT_R`, `ACC_PER_ROW`, `accessory_sheet_columns`.
