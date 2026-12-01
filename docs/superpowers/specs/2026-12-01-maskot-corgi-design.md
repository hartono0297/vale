---
tags: [spec, mascot, corgi, painter, settings, play, site]
date: 2026-12-01
---

# A fourth notch mascot: the corgi

## Intent

Vale's notch has three mascots: the cat, the falk (cockatiel) and the sitting
octopus. The owner asked for a dog. A draft with a husky, a pomeranian and a
shiba (`docs/design/maskot-anjing.html`, 2026-11-24) was set aside: the owner
asked for a **corgi** instead, then had it redesigned three times until it was
cute enough. The corgi joins the app as a fourth mascot with everything the
others have (coats, eleven faces, accessories, peek face, Face notch colour,
its own motion and its own stories) and joins the landing page's hero picker.

The corgi must feel like the same family: the 64-unit grid, flat colours, no
outlines, gradients or shading, the shared pill eyes at (24, 40) / (40, 40),
and the same motion and power rules ([[bata-idle-power-budget]]).

**The reference drawing is `docs/design/maskot-corgi.html`.** Its JS holds every
coordinate, colour and timing in this document; where this text and the sheet
disagree, the sheet wins for geometry and this text wins for behaviour. The
exploration that led to it is `docs/design/maskot-corgi-v3.html` (shape B
"Anak anjing" with palette 2 "Cerah" was chosen).

## Goals

1. Settings → Maskot offers a fourth tile, **Corgi**, after Gurita. The cat
   stays the default; nothing changes for anyone who does not pick the corgi.
2. The corgi is drawn by the same painter path as the others
   (`RobotPainter::paint`, `CatLook`) everywhere the notch mascot shows: the
   compact views, the 40 px notice badge, the Settings preview, tiles and chips.
3. Every face (`Expr::ALL`, 11) has a corgi version. Pointer look, blink,
   hover lift, alert bounce, dance, typing and sleep behave as for the others
   and run on the same timers.
4. Four coats, with the island surface `Auto` following them.
5. A corgi-only motion: **kibas telinga** (ear flap) on a fresh happy notice.
6. The shrunk notch (peek) shows the corgi's mini face, and the **Jadi muka**
   notch colour turns the notch into the corgi's face.
7. A new accessory for every mascot: **Bandana**. The corgi wears all eleven.
8. Three corgi stories around the island: **Zoomies**, **Ambil angka**,
   **Pantat di lubang**, with a new side-view body.
9. The landing page's hero picker gets the corgi (coats, eyes, Plain /
   Gradient / Face), and the Mascots playground card shows four mascots.

## Non-goals

- No husky, pomeranian or shiba. That draft is history.
- The logo, exe icon, tray icon and sticky-note peek stay the cat (as for falk
  and octopus, [[maskot-falk-gurita]] "Stays the cat").
- No release, no version bump, no What's new entry (the owner releases).
- The corgi is not the default mascot, in the app or on the site.
- The cat-only site interactions (ear twitch, wish, walking cat, sleeping-cat
  egg, go-to-top tail) stay cat-only.

## Anti-goals (would be a failure even if it works)

- A corgi that reads as a cat or a fox at notch size (26 dip). Every coat is
  checked by eye at real size: the falk's grey coat once read as a beard.
- A new timer, thread or a frame clock that runs at idle. The ear flap, the
  wave and the stories use the frame clock only while they last.
- A pop: a story that jumps at its start, end or wind-down, or a moment where
  two corgi heads show at once.
- Any existing mascot, coat or accessory changing by a pixel. The cat's seven
  accessories stay byte-for-byte (the literal-copy test stays green).

## Constraints

- Rust 2024, Win32 + Direct2D, Windows 11 x64. `cargo test --locked` green.
  Never `cargo fmt` the repo ([[repo-not-rustfmt-clean]]).
- Config stays lenient: an unknown mascot or coat name falls back to the
  default, and new keys go through the settings-transfer allowlist.
- Light-card swatch edge rule, pale-coat peek edge rule, Face clock ink 4.5:1,
  Gradient caps (cream 5:1, caption 4.5:1), as for the existing coats
  ([[notch-colour-style]], [[peek-mascot-face]]).
- Site: no em dashes under `site/`, `scripts/check-site.py` passes, the
  contrast sweep has zero failures, Download stays above the fold at 375x667,
  390x844, 1280x800 and 1366x768 ([[site-landing]]).

## Approaches considered

1. **Two phases**: corgi face + Bandana + site first (stories shown as
   "menyusul"), merged and pushed; body and stories second.
2. **One go, built in parallel (chosen by the owner)**: everything ships in
   one merge to `main`, but the work runs in parallel tracks so it does not
   take twice as long.
3. **Face only**: no stories for now. Fastest, but not what was asked.

The owner chose 2. How it runs:

- An integration branch `corgi` is cut from `main`. A small **foundation**
  lands on it first, sequentially: `Mascot::Corgi`, `CorgiColor`, `Coat::Corgi`,
  `Surface::resolve`, config field + lenient parse + `merge_owned` + transfer
  allowlist, `CatLook.corgi`, the colour table, i18n keys, the three `Story`
  variants (not yet in `ready()`), `CatAccessory::Bandana` (appended last), and
  minimal arms everywhere the compiler forces one (a placeholder painter is
  fine) so the tree builds and tests pass.
- Then four tracks run in parallel, each in its own worktree branched from
  the foundation, each touching its own files as far as possible:
  - **A. Corgi in the app**: head painter, faces, ear model, ear flap, wave,
    typing paws, peek face, Face notch, anchors, halo box, clamp outlines,
    Settings tile and swatches, demo env var and sheets.
  - **B. Bandana**: the piece for every mascot (cat, falk, octopus, corgi),
    face-notch placement, Settings accessory rows, clamp tuning.
  - **C. Landing page**: `site/` and `scripts/check-site.py` only.
  - **D. Body and stories**: `src/ui/play/art/corgi.rs`, then the three story
    modules (these three can run in parallel once the art exists), trigger
    and demo wiring.
- Tracks merge back into `corgi` one at a time (A first: B and D sit on its
  anchors and head), then `corgi` merges into `main`, `cargo test --locked`,
  docs, push. `main` never holds half a corgi, even if another session pushes
  in the meantime.

## The design (decided with the owner)

### Look: shape B "Anak anjing"

- **Head**: round with full cheeks, widest low:
  `M7 44Q7 26.5 32 26.5Q57 26.5 57 44Q57 51 51 55Q44 58.5 32 58.5Q20 58.5 13 55Q7 51 7 44Z`.
- **Ears**, fused behind the head in the coat colour (curved paths, round
  joins): the **left ear stands**; the **right ear folds** at about y 16 and
  its tip hangs outward, the folded flap a little darker (coat mixed 14 % to
  black). The folded ear stays folded in every face, including Alert. Both
  ears have a lighter inner ear (`inner` colour). Paths in the sheet
  (`EAR_L`, `IN_L`, `EAR_R`, `FLAP`, `IN_R`), pivots (19, 31) and (45, 31).
- **White marks**: a wide blaze between the eyes running into a bridge to the
  nose, two puffy cheeks and the chin (`WHITE` in the sheet), clipped to the
  head.
- **Nose** (small, round, coat's `nose` colour) and a small **"w" mouth**
  (1.2-unit stroke) under it, always on. The corgi is the only mascot with a
  mouth; the owner accepted that as its trait.
- **Blush**: two cheek ovals, the coat mixed 50 % toward #E8607A.
- **Tongue** (#E8818F) on Happy, below the mouth.
- Eyes: the shared pills, espresso (#17120F) on every coat.

### Coats (palette "Cerah")

| Coat (stored name / label) | Head | Inner ear | White | Auto surface | Note |
|---|---|---|---|---|---|
| `Jeruk` / Jeruk (default) | #F5873A | #FFC2A2 | #FFFAF3 | Night | |
| `Karamel` / Karamel | #DB9450 | #F6C99E | #FFF8EE | Sea | |
| `Merle` / Merle biru | #A9B4C6 | #EFC3C9 | #FFFAF3 | Night | dark patches #4A5168 on head and body; the right ear is the patch colour |
| `Krem` / Krem | #EEC68C | #FFC4B4 | #FFFBF4 | Plum | replaces "Hitam & jeruk", which the owner found scary |

Nose and mouth #33231C on all four. Krem on Plum measured 9.42:1; espresso
eyes on Merle 8.88:1.

### Faces and ears

The corgi's ears carry the mood (like the falk's crest), from `face.ears`
plus a few corgi tweaks, as drawn in the sheet's `EARS` table: Alert stretches
the ears up (+4), Sleep turns both outward 24°, Sad 32°, Happy 6°, Idle 0.
Dancing: ears bounce with the beat; the head nods. Every other face mark (z's,
notes, thought dots, heart) sits at the shared places.

- **Wave** (greeting): the Wave face (heart, tilt -7) plus one front paw with
  a white sock swinging three times in 900 ms, then holding, like the falk's
  and octopus's greeting wave.
- **Typing**: the cat's laptop and two white paws taking turns, as for the cat.
- **Ear twitch on blink** (builder's call, from the sheet): while the eyes are
  shut in a blink, the standing left ear turns out about 10°, and snaps back
  when they open. It rides the existing blink timer (`TIMER_BLINK`, shut and
  open), no easing and no frame clock, so idle power is unchanged. Not on the
  site (its ear twitch stays cat-only).
- **Ear flap (kibas telinga)**: on a fresh Happy notice (the same trigger as
  the falk hop), both ears flap outward three times in about 600 ms. Frame
  clock only while it lasts, no new timer. The existing `mascot != Mascot::Cat`
  rules in `Beats` must become explicit lists so the corgi gets the flap and
  its own wave without running the clock for motions it does not draw.

### Peek (mengecil jadi mata) and Jadi muka

- **Peek**: the pill takes the coat's head colour, espresso eyes, and the face
  marks slide with the look: the white blaze + muzzle, the nose and the blush
  dots. Merle's patches are coat marks (fixed). The mouth is left out at this
  size. Pale coats get the 1 dip surface edge if the existing pale rule says so.
  Ears cannot show (the pill touches the screen edge).
- **Jadi muka**: the notch fills with the coat colour; the blaze runs up to the
  notch top, the muzzle mound, blush, nose and mouth sit as in the sheet's
  `faceMarks`; Merle's patches fixed. All four coats take espresso clock ink.

### Accessories

- The corgi wears all eleven accessories through its own `anchors`:
  top (32, 26.5), tie (32, 58), headphone (7, 57, 42, 14.5). Hats sit between
  the ears; the folded ear may be covered by a hat, which is fine.
- **Bandana** (new, appended last to `CatAccessory`, label "Bandana" in both
  languages): a raspberry neckerchief (#D23F6A, three #F07A9A dots) knotted
  under the chin at each mascot's `tie` anchor, as drawn in the sheet. It shows
  wherever the bow tie shows, including the Jadi muka notch.
- Settings accessory tiles: 11 tiles must not leave an orphan last row; rows
  of at most 6 when narrow (6 + 5), one row when it fits.

### Settings

Fourth mascot tile "Corgi" (40 px idle face on its Auto surface), four coat
swatches (the head colour; Merle's swatch shows a patch), light-card edges.
Mouse-only like the other swatches. While the stories are not ready the
existing "Animasi untuk maskot ini menyusul." text shows by itself.

### Body and stories

The **side-view body** is drawn in the head's grid, facing right, feet on
y 74, as built in the sheet's `rig` / `body` / `headFollow`:

- A soft bean torso with a round rump, a fluffy tail stub, white trousers,
  belly and chest all clipped to the body outline (nothing pokes out under the
  chin: the owner caught a "lump" there once).
- Four legs, two segments each (7.5 + 7.5, 8-unit round stroke), white sock on
  the lower half, far legs shaded 20 %.
- Trot: diagonal pairs (near front with far rear), a leg swinging forward
  bends its knee, the body bounces twice per stride, the tail wags, the head
  counter-bobs and the ears bounce a little late. Still: slow breathing.
- Turning: the body scales through 0 under the head over about 240 ms; the
  head stays front-facing (the app's own head painter).
- Appearing: the body grows from under the chin (0.35 → 1 with a small
  overshoot); the figure's head sits exactly where the slot head was, so there
  is never more than one head.
- Poses: sploot (chest down first, then the rump, hind legs straight back),
  play bow (front down, rump up and wiggling), sit (rump down, hind legs
  folded), and the stuck-in-a-hole rump with paddling hind legs.

The three stories (timelines and storyboards in the sheet):

| Story | Clock | Greeting | Length | Beats |
|---|---|---|---|---|
| **Zoomies** | not needed | yes (`warm`) | 8.6 s | room; body appears; trot right, stop before the clock, turn (island tilts), back, faster, sploot with a dent in the island, panting, walk home, body goes, regroup |
| **Ambil angka** | needed | | 8.6 s | room; last digit wiggles, flies left and bounces on the floor; alert look; body appears; play bow with wiggle; pounce and carry the digit (lying in the mouth, dark edge); stop before the clock and toss it back, it lands crooked; head tilt (Think); one bark (Alert), the digit jumps straight; happy wiggle and ear flap; walk home; regroup |
| **Pantat di lubang** | not needed | | 7.6 s | room; head sinks through the floor; rump with tail stub and paddling hind legs hangs out under the lip, wiggles, the lip dents; a kick stretches the lip; pop, gone; head rises happy with tongue and ear flap; regroup |

The sheet's Zoomies (9.4 s) and Ambil angka (10.0 s) are compressed to 8.6 s
to match the other stories (7.4-8.6 s): shorten the walks, keep the beats.
Stories follow every existing rule ([[mascot-play]]): room first, hidden parts
cut away (never covered), rest at both ends, wind-down by time, the contract
macro, placement from `Stage.room()`, both island styles (Notch and Pill), two
stories with the clock off, no new timer.

### Landing page

- Hero: a fourth pick button "Corgi"; four coat chips (keys `jeruk`,
  `karamel`, `merle`, `krem`, Merle's chip two-tone); sprite symbols
  `corgi-idle|happy|sleep` and a hero body `g.m-corgi` drawn from the app's
  64-grid paths ×4, with the folded ear; the shared pill eyes (`.ey-pill`);
  `GLANCE`, `HERO_LABELS`, poke words in `SAYS` (no emoji, e.g. "wuf!",
  "arf", "hai!", "boop"); `faceFill`, Gradient tints and Face marks
  (`.fm-corgi`), the `.face-patch` `:not()` list; `.u-corgi` in every notch
  icon including the typing card.
- Mascots card: four slots ("Four mascots, thirteen short stories" or close,
  no em dash), a corgi peek and story slot. The corgi's slot plays a
  sprite-only gesture like the other three (builder's call): the `corgi-happy`
  head flaps its ears and does a small hop, built with Web Animations from the
  head sprites. The site does not get the side-view body. On phones the four
  slots may sit 2 x 2.
- The pick row may wrap on the narrowest phones only if Download stays above
  the fold at 375x667; otherwise tighten the pick padding below 20em.
- `check-site.py` constants updated; contrast sweep with the corgi states
  (Plain and Face x 4 coats, Gradient caption per tint) at zero failures.

## Left to the builder

- Code structure: where the corgi's paths, ear model and body live (a
  `corgi` section in `mascot.rs` and `play/art/corgi.rs` are the obvious
  homes), new `PeekMark` variants or dots, new `Pose` fields.
- Clamp tuning forced by the existing geometry tests, recorded in the memory
  note as was done for the octopus (headphone band, nightcap tip).
- Story timelines at 8.6 s, exact easing, and how each story reads in the
  Pill style (the sheet only shows Notch).
- Demo scenes (`maskot-corgi`, `DI_CORGI_COLOR`, story scenes) and how the
  all-colours demo sheet fits 15 coats.
- Site SVG markup details, CSS names and phone spacing within the rules above.

## Done means

- Merged into `main` through the Superpowers flow, `cargo test --locked`
  green on `main`, `scripts/check-site.py` green, the site contrast sweep at
  zero failures, `main` pushed.
- Memory: a new note `docs/memory/maskot-corgi.md` linked from the index, and
  updates to [[cat-accessories]] (Bandana), [[maskot-falk-gurita]] (config
  fields), [[mascot-play]] (13 stories), [[site-landing]] (four mascots). README
  mentions four mascots.
- No stop for the owner to look before the push (owner's decision,
  2026-12-01): when the tests and checks are green, `corgi` merges into `main`
  and `main` is pushed. Looking at real size moves to the hand-check list.
- The report lists what the owner checks by hand on the real island (each
  coat at 28 and 44 dip, solid and see-through, the ear flap on a real
  "Claude selesai", the greeting wave, the stories, Settings in both themes,
  the site on a phone).
