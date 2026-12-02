---
tags: [decision, mascot, corgi, painter, settings, geometry, power, play, site]
date: 2026-12-02
---

# A fourth notch mascot: the corgi

Owner request: a dog. A first draft with a husky, a pomeranian and a shiba
(`docs/design/maskot-anjing.html`, 2026-11-24) was set aside; the owner asked
for a **corgi** instead. Spec:
`docs/superpowers/specs/2026-12-01-maskot-corgi-design.md`, plan:
`docs/superpowers/plans/2026-12-01-maskot-corgi.md`. The reference drawing is
`docs/design/maskot-corgi.html` (geometry, colours, timings); the exploration
is `maskot-corgi-v3.html`. The corgi has everything the other three have
(coats, faces, accessories, peek face, Face notch colour, its own motion, its
own stories) and is on the landing page's hero picker. The cat stays the
default, in the app and on the site.

## What the owner decided on the way

- The corgi was redesigned three times until it was cute enough. Kept: shape
  B "Anak anjing" (round head, full cheeks, widest low) with palette 2
  "Cerah".
- **Krem** replaced "Hitam & jeruk": the owner found the black-and-orange
  coat scary.
- The body motion (trot, bounce, tail, ears) was redone once in the sheet.
- A "lump" showed under the chin on the side-view body: every body part is
  now clipped to the body outline, so nothing pokes out under the chin.
- The corgi is the only mascot with a mouth (a small "w" under the nose,
  always on); the owner accepted that as its trait.
- One build in parallel, merged into `main` as one piece, no stop to look
  before the push (owner, 2026-12-01). Looking at real size is the hand-check
  list below.

## How it is built

- Config: `mascot` gains `Corgi` (last), `corgi_color` (`Jeruk` default,
  `Karamel`, `Merle`, `Krem`), lenient, island-owned, exported as
  `"corgi_color"`. A downgrade to an older Vale reading `"mascot": "Corgi"`
  falls back to the cat and keeps the other fields.
- Coats: `Jeruk` (Auto surface Night), `Karamel` (Sea), `Merle` (Night; dark
  patches on head and body, the right ear is the patch colour), `Krem`
  (Plum). Labels Jeruk, Karamel, Merle biru, Krem. `mascot::corgi_ink` gives
  head, inner ear, white, nose, patch, blush and the folded flap per coat. The
  notch tint is the head colour, as for the octopus ([[notch-colour-style]]).
- Head: `CORGI_HEAD` path, ears fused behind it in the coat colour. The left
  ear stands, the **right ear folds** (its flap a little darker) and stays
  folded in every face. White blaze, bridge, cheeks and chin are clipped to
  the head with a Direct2D layer whose geometric mask follows the transform in
  force when it is pushed (pinned by a test that renders an offset head).
- Ear model: `corgi_ears(expr, pose)` and `corgi_ear_xf` (shared by painter
  and clamp outline). The ears carry the mood: Alert up 4, Happy 6 degrees
  out, Sad 32, Sleep 24, and for the sleep reminder Drowsy 12, Yawn 12, Doze
  19 ([[sleep-reminder]], proportional to the falk's crest droop).
- Fourteen faces (`Expr::ALL`), not the eleven of the spec: `main` added
  Drowsy, Yawn and Doze before the merge. On Yawn the "w" mouth is replaced by
  the shared yawning mouth drawn `CORGI_YAWN_DY` (4.1) lower, inside the
  muzzle's transform, so it never overlaps the nose; while the yawn is shut
  (`pose.yawn` 0) the "w" mouth is back (`corgi_w_mouth`). No tongue on Yawn.
- Motion, all on the frame clock only while it lasts, no new timer:
  - **Ear flap** (kibas telinga) on a fresh Happy notice, same trigger as the
    falk hop: both ears out three times, `FLAP_MS` 600, `FLAP_DEG` 26.
  - **Wave paw**: the greeting's Wave face plus one white-socked front paw,
    three swings in 900 ms, then it holds, like the falk and octopus waves.
  - **Typing**: the cat's laptop and two white paws taking turns.
  - **Blink twitch**: while the eyes are shut, the standing left ear turns out
    `CORGI_TWITCH_DEG` (10). It rides `TIMER_BLINK` (shut and open), no
    easing, no frame clock. Only on the faces whose ears stand (Idle, Focus,
    Alert, Think, Typing).
  - `Brain` rules that said `mascot != Mascot::Cat` are now explicit lists
    (`draws_wave`, hop for the falk, flap for the corgi, flush for the
    octopus), so no mascot runs the clock for a motion it does not draw.
- Tongue: out on Happy, or as a story says (`pose.tongue`). `Pose.tongue` is
  only set by tests today; the painter reads it as a hook for stories.
- Peek (mengecil jadi mata): the pill takes the head colour; the white blaze
  with muzzle, the nose and the blush slide with the look (`PeekMark::CorgiFur`,
  `CorgiNose`, `CorgiMouth`), Merle's patches are fixed, no mouth at this
  size. Every coat gets the 1 dip surface edge ([[peek-mascot-face]]).
- Jadi muka: the notch fills with the head colour, the blaze runs up to the
  notch top, with muzzle, blush, nose and "w" mouth; all four coats take
  espresso clock ink; Merle's patches are fixed and cut by the notch edge
  ([[notch-colour-style]]).
- Accessories: the corgi wears all eleven on its own anchors (top (32, 26.5),
  left (17, 28), right (47, 28), band (52, 57), tie (32, 58), headphone
  (7, 57, 42, 16.4)). Accessory pieces on the ear anchors do not follow the
  corgi's ears (they use the cat's ear data); the ear bases barely move.
  [[cat-accessories]].
- Body and stories: the side-view body in `src/ui/play/art/corgi.rs`, the
  three stories and `corgi_cast` in `src/ui/play/stories/`. See
  [[mascot-play]].
- Site: [[site-landing]]. The corgi is not the logo, exe icon, tray icon or
  sticky-note peek ([[maskot-falk-gurita]] "Stays the cat").

## Geometry the tests forced

- Headphone height 16.4, not the sheet's 14.5: 14.5 overlaps the Music note's
  dot and fails `no_accessory_covers_a_faces_cream_extras`; 16.4 is the cat's
  value.
- `CORGI_TUCK` 0.04 grid units per degree an ear is turned out, the ear
  translated toward the head after its turn (0 at rest and when turned in).
  Forced by `the_looking_cat_stays_in_the_idle_island`: the Sad flap reached
  the clock by 0.36 px on a 160 x 28 Pill with the look at 1. It was the only
  fix that kept the sheet's ear angles. Cost: turned-out ears move up to 1.28
  units on Sad (about 0.5 dip at notch size), corgi only. Painter and outline
  share it. Sad now clears the clock by 0.15 px.
- `CORGI_YAWN_DY` 4.1 (an owner ruling, not a clamp): the yawning mouth sits
  below the nose.
- Bandana: the sheet's neckerchief does not fit the 28 dip island at the
  corgi's tie anchor, so `bandana_fit` lifts the corgi's knot to (32, 55.5)
  and shortens the drop to 6. Falk drop 9, octopus 8.5, cat 10. The corgi lift
  is tied to the tie y 58: if the tie moves, set lift = tie.y - 55.5.
  [[cat-accessories]].
- No tuning was needed for `CORGI_DANCE_DEG` 6, `FLAP_DEG` 26,
  `CORGI_TWITCH_DEG` 10, the anchors, the mini blush (r 2.2) or `CORGI_MINI_DY`
  (-2.4).

## Power ([[bata-idle-power-budget]])

No new timer, id or thread. The ear flap and the wave run the frame clock only
while they last (`Brain::moving` is false for the corgi once `FLAP_MS` is
over, and false for the cat after a happy notice). The blink twitch rides the
existing blink timer. The stories use the frame clock like every story.

## Demo

`DI_MASCOT=corgi`, `DI_CORGI_COLOR` (`jeruk`, `karamel`, `merle`, `krem`),
`--demo-robot maskot-corgi` (the fourteen faces), `maskot-warna` (every coat
of the four, 15 in all, two rows), `maskot-ekstra` (adds the ear flap and the
corgi wave), `bata-accessories` (eleven columns), and the story scenes
`bata-play-zoomies-turn`, `-zoomies-sploot`, `-ambil-bow`, `-ambil-carry`,
`-pantat-wiggle`, `-pantat-kick` and `bata-play-corgi-body`.

## Verified and not verified

Tests: `cargo test --locked` on the merged `corgi` branch: 5167 passed, 3
failed, 26 ignored. The 3 are `phone::zip_stream` tests that shell out to
`tar` and fail on the dev PC (untouched code, to be checked on `main`).
`python -I scripts/check-site.py`: 0 problems. Site contrast sweep: 32 runs, 0
failures. Release build compiles. No exe size was measured for this work, so
[[exe-size]] has no corgi entry.

Nothing was looked at on a real screen; the demo sheets were not run in the
app. Owner's hand checks on the real island:

- Each coat at 28 and 44 dip, solid and see-through.
- The ear flap on a real "Claude selesai", the blink twitch, the greeting
  wave, typing, the yawn at notch size.
- **Wave paw**: it is coat on coat and mostly blends into the head; only its
  white sock reads beside the cheek.
- **Jadi muka with the Bandana or the Dasi kupu-kupu**: both sit under the
  eyes, over the corgi's compact nose and mouth (`face_pieces` is the same for
  every mascot), so they hide the mouth. Neither track moved them.
- **`CORGI_TUCK`**: look at the Sad face's ear fold at notch size.
- The three stories in both island styles (Pill was only checked by numbers).
- Settings in both themes (four tiles, Merle's patch dot), the peek pill on a
  white title bar, and the tongue's tip touching the bandana (about 0.5 px).
- The site on a real phone (corgi pick, each coat in Face, the card's ear
  flap, Merle's cut patch at 320 px).

Related: [[maskot-falk-gurita]], [[cat-accessories]], [[mascot-play]],
[[peek-mascot-face]], [[notch-colour-style]], [[site-landing]],
[[repo-not-rustfmt-clean]]

Listed in [[index]].
