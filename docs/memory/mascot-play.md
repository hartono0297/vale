---
tags: [decision, mascot, animation, island, power]
date: 2026-11-18
---

# Mascot stories around the island

Owner request (2026-11-13): the mascot leaves the notch and wraps a tail,
tentacles or wings round it. Eight mockup rounds; the approved reference is
`docs/design/maskot-notch-v3.html` (Notch/Pill switch, `#sheet=<id>:t1,t2`
hook; serve it over http, a `file:` page loses the hash). Spec
`docs/superpowers/specs/2026-11-13-animasi-maskot-notch-design.md`, plan
`docs/superpowers/plans/2026-11-13-animasi-maskot-notch.md` (part 1) and
`docs/superpowers/plans/2026-11-14-animasi-maskot-notch-part-2.md` (part 2).

- **Engine** in `src/ui/play/`: `rim` (a point on the island's edge by arc
  length, both styles), `Deform` (dents, squeeze, swing, shift, tilt; `is_rest`),
  `Beat` (spread, alpha, t), `trigger` (presets, `pool`, `pick`, never the
  last story unless the pool has one), `gate` (permanent / transient /
  idle-moment gates, `flips!` keeps them complete), `stories/` (one module per
  story returning a `Shot`: deform, `DigitFx` per clock character, the mascot
  pose and its parts). Thirteen stories: cat Syal ekor, Petak umpet, Bantal angka,
  Piano ekor; octopus Penasaran jam, Peluk pulau, Bungee; falk Kelelawar,
  Maling angka, Terbang keliling; corgi Zoomies, Ambil angka, Pantat di
  lubang (2026-12-02, below). Every mascot keeps two stories with the
  clock off.
- **When**: `Config::mascot_play` (Sering, Sesekali default, Jarang, Hanya
  sapaan, Mati; Settings → Maskot → Otomatis). Idle moments need 15-300 s at
  the PC without typing, a cooldown, the plain idle view, no typing face
  (Claude/CLI/mole working), motion Full, no Energy Saver. Also on the hour
  (`Config::mascot_hours`, own timer, see [[mascot-hour-schedule]]) and after a
  greeting. Settings → Maskot → Otomatis has a short line and an ⓘ button
  (`Hit::MascotPlayInfo`, window state only, closed by default) that lists the
  five presets; their minutes come from `trigger::wait_range` and `cooldown`,
  so the text cannot drift. Right-click → "Mainkan maskot" plays
  one any time the island could show it (it closes an open panel first with
  `Event::PanelShut`, then waits for the morph via `pending: Option<Moment>`).
- **Ends**: only a press on the idle island (`play_press`, from the
  island's own `WM_L/R/MBUTTONDOWN`) or a permanent gate flipping (a panel or
  notice by any path, fullscreen, recording, lock, Energy Saver, the shape or
  mascot changing, the clock jumping). Since 2026-11-15 the pointer, keys,
  the wheel and clicks elsewhere never end it ([[play-ends-on-notch-press]]).
  Always eased home over 200 ms (`WIND_DOWN`), instantly only when motion is
  not wanted or the mascot changes.
- **Layers** (the mockup's `compose`, one `PAINT_ORDER`): Back (clipped to
  window minus the played island, even-odd, before the fill), the fill, Dark
  (clipped to the island), Inside (loose), the clock, Wrap (island ∩ rect),
  Front (loose). A hidden part is cut away, never covered, so a see-through
  fill shows nothing behind. Parts are pure `Draw`s (Fill nonzero, Tint,
  Stroke, Ellipse, Head through the app's own painter, Digit, ClockChar,
  Whistle, Group, Clipped); a fading Group/Head/Clipped goes through one
  opacity layer sized to its ink.
- **Art** in `src/ui/play/art/`: `tube` (the mockup's limb/tube helpers, 64-unit
  grid), `cat` (seated body, legs, paws, tail; Calico patches, Black rim),
  `octopus` (long arms with suckers, the bare mantle via `bare_octopus`),
  `falk` (wings with lagging primaries, body), `corgi` (the side-view body,
  below). Colours come from each coat's
  head colour so every coat matches; the head and its accessory are always
  the app's painter.
- **Stories place by the renderer's real layout** (`Stage` + `stage.room()`),
  never a hard-coded one: a clock-off island once put two heads 13 dip apart.
  `Slot { App, Story, Empty }`; `Shot.halo`; `MascotShot.alpha`.
- **No pops** (the contract macro tests every story): rest at both ends; a
  wind-down holds the timeline at `min(t, beat.cut_at)` and paces every fade
  by wind-down TIME (`kept`, ≤ 0.15 per 60 Hz frame). `beat.alpha` follows a
  cubic ease, so a fade keyed on an alpha band is crossed in one frame — the
  gotcha that made every story pop until P23. The slot head and a figure's
  head never add up past one mascot (one complementary crossfade).
- **Carried digits** are placed from the clock character's measured home
  (`Draw::Digit.home`); `DIGIT_X` (one table) only aims, up to 1.6 dip off.
- **Power**: two one-shot timers, `TIMER_MASCOT_PLAY` (19, idle stories) and
  `TIMER_MASCOT_HOUR` (36, the hour), each armed only while a story could
  start (the hour one only while the durable gates hold, see
  [[mascot-hour-schedule]]); the frame clock only while a play runs; a play forces a Full
  redraw. Nothing runs at idle ([[bata-idle-power-budget]]).
- **Notch shoulders** stay fillets on the screen edge; `top_corners` puts
  their feet where the drawn outline crosses (it follows squeeze, swing,
  stretch, bulge and the island-only `jolt`), so no ledge shows. `Deform`
  also has `stretch` (height: Notch from the edge, Pill about its centre) and
  `bulge_left`; the clock follows only `rigid` (swing, shift, tilt).

## The corgi's three stories (2026-12-02)

Part of [[maskot-corgi]]. Modules `stories/zoomies.rs`, `ambil_angka.rs`,
`pantat_lubang.rs`, all dispatched from `stories::shot()` and in `ready()`;
the sheet is `docs/design/maskot-corgi.html`.

| Story | Clock | Length | Notes |
|---|---|---|---|
| Zoomies | not needed | 8.6 s | the greeting's story (`Story::warm(Corgi)`); laps along the island, the island tilts at the turn, sploot dents it |
| Ambil angka | needed | 8.6 s | the last digit flies off, the corgi fetches it and tosses it back crooked, one bark straightens it |
| Pantat di lubang | not needed | 7.6 s | the head sinks through the floor, the rump with the tail stub paddles under the lip, a kick, pop, the head rises happy |

- The sheet's Zoomies (9.4 s) and Ambil angka (10.0 s) were cut to 8.6 s to
  match the other stories (7.4 to 8.6 s); the walks are shorter, the beats are kept.
- Clock rules: only Ambil angka is in `needs_clock`, so with the clock off the
  corgi keeps two stories (Zoomies, Pantat di lubang), like every mascot.
- **Side-view body** (`art/corgi.rs`): drawn in the head's grid, facing
  right, feet on `FLOOR_Y` 74. A bean torso, rump, tail stub, white trousers,
  belly and chest, all clipped to the body outline (`body_clip`); four
  two-segment legs with white socks, far legs shaded. Trot in diagonal
  pairs, a bounce twice per stride, the head counter-bobs. Poses: sploot,
  play bow, sit, and the stuck rump (`rump`). Turning scales the body
  through 0 under a front-facing head (about 240 ms).
- **One head at a time**: `corgi_cast::cast` puts the figure's head exactly
  where the slot head was and crossfades once, the body grows from the chin
  (`grow_scale`, 0.35 to 1). Lanes (`corgi_cast::lane`) come from
  `Stage.room()`, never a hard-coded layout, and are `None` without room for
  the mascot.
- Same rules as every story: room first, hidden parts cut away, rest at
  both ends, wind-down by time, `story_contract_tests!` on all three, both
  island styles, no new timer. Ear flap in Ambil angka and Pantat di lubang
  uses `MascotShot.ear_flap`.
- Two seams in `corgi_cast` were judged not visible by the whole-branch
  review: the in-slot overlay ignores a rigid island motion, but no corgi
  story moves the island while the figure is in its slot; a wind-down after
  the takeover fades the figure in place while the slot head fades in at
  home (alphas sum to one, about 120 ms), the same rule Kelelawar uses.
- Pill style was checked by tests and numbers (island never moves except
  Zoomies' swing and the dents), not by eye.
- Demo scenes: `bata-play-zoomies-turn`, `bata-play-zoomies-sploot`,
  `bata-play-ambil-bow`, `bata-play-ambil-carry`, `bata-play-pantat-wiggle`,
  `bata-play-pantat-kick`, `bata-play-corgi-body`.

The owner approved all thirteen on 2026-12-29, in the 3D looks on their own PC.
Not verified live: the right-click path in each open mode, typing during a
play, a mascot or style change mid-play. See [[play-click-through]],
[[maskot-falk-gurita]], [[maskot-corgi]], [[native-menu-holds-panel]].

## In 3D (2026-12-29)

In a 3D look ([[maskot-3d]]) the same thirteen stories play with the same
beats, layers, clips and endings; only the art differs. The art functions take
the whole `CatLook` and return `Draw::Solid { piece, bounds }` instead of
paths. `mascot3d::figures::pictures` puts neighbouring solids of one layer,
clip and strength into one picture; a clock digit between two of them starts a
new one, so a digit held by a paw stays between body and paw. `ready_in(story,
look)` says whether a story has its figures, and the contract macro fails for
one that has none. `story_contract_tests!` also checks that the 3D story keeps
the flat one's timeline. A story starts only once the 3D mascot is ready, and
its end gives the memory of its large targets back (`mascot3d::end_play`).
