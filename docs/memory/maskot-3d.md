---
tags: [decision, mascot, 3d, rendering, direct3d, power, gotcha]
date: 2026-12-29
---

# The mascots in 3D

The owner (2026-12-26) asked for all mascots redrawn with real 3D rendering
(instancing, PBR textures, reflections, bloom, volumetric light, colour
grading), saw three looks and kept two, then: "bisa ga jadiin optional 3D
version di setting? jadi yang default nya ga hilang". Spec
`docs/superpowers/specs/2026-12-27-maskot-3d-design.md`, plan
`docs/superpowers/plans/2026-12-27-maskot-3d.md`, mockup
`docs/design/maskot-3d.html`. The mockup's script is the source of the shapes,
coats and poses; the numbers in the code are ported from it.

## Decisions

- **An option, Settings → Maskot → Gaya** (`Config::mascot_look`): Datar (the
  default), Bulu asli, Lampu tidur. One choice for all four mascots.
- **One look at a time, everywhere** ("kalau lagi pilih datar, ya animasinya
  datar, kalau 3D ya 3D dong"): notch, notices, cards, panel, setup, sticky
  note peek, Settings, ten accessories, thirteen stories. Hearts, notes, the z
  of sleep and the clock digits stay flat: they are signs, not body.
- **Datar pays nothing.** No device, shape, thread or timer exists with it.
- **Never a mix.** A PC without a usable graphics card, or whose card fails
  twice in a row, shows Datar everywhere until Vale restarts; the choice stays
  in the config and the row says why.
- **Drawn live on the graphics card.** Pictures made beforehand would be 25 MB
  and could not follow the pointer or the stories; the processor needs 24 to
  44 ms for one picture. The card with the lowest power is used: opening the
  Radeon of the owner's PC took 855 ms, the Intel 105 to 220 ms.

## How a picture comes about

- `src/ui/mascot3d/`: `mod.rs` (the engine, one on the UI thread: cache,
  workers, pace), `scene.rs` (what a picture holds, pure data), `shape.rs`
  (sculpted distance functions to meshes, fur and feathers as instances),
  `coat.rs`, `pose.rs` (today's `Expr` and `Pose` in 3D), `accessory.rs`,
  `figures/` (the bodies the stories need), `gpu.rs` (Direct3D 11) and
  `shaders/`.
- `RobotPainter::paint` is still the only way to draw a mascot. In a 3D look it
  asks `mascot3d::picture` for premultiplied BGRA and places that where the
  paths went. The island's own target stays software Direct2D in a WIC bitmap
  ([[bata-idle-power-budget]]), so every picture is read back from the card.
- **The cache makes idle free**: an unchanged request does no graphics work.
- **Slow work runs on a worker**: opening the card, making shapes, giving
  memory back. It posts `WM_APP_MASCOT3D` (`WM_APP + 105`); until then the old
  look or the last picture stays. `release` waits for every worker before the
  process ends.
- **Stories** ([[mascot-play]]) keep their beats, layers and clips; the art
  functions return `Draw::Solid` pieces and `figures::pictures` groups them.
- **`mascot3d::tidy`** leaves only what the island draws. Settings, the setup
  window and the end of a story call it. The card is away meanwhile, 0.1 s at
  least, and every place shows a picture it has kept.
- **Smoothing** (`ss`, samples each way per pixel): stories 2; the everyday
  head 4 while it is at most 39 px wide (in the notch: up to 150 % scale),
  else 2. When 30 moving pictures average over 10 ms, it goes to 2, then to
  every second frame, for the session. Stories do not count for that.

## Numbers (2026-12-29, i7-10510U, Intel UHD, 100 % scale, cat on Kaca)

| | 5.12.0 | Datar | 3D looks |
|---|---|---|---|
| Exe | 6,844,928 bytes | 7,342,592 | same file |
| Private memory at rest | 31 to 32 MB | 31 to 33 | 47 to 54 |
| After five stories | not measured | 38 to 42 | 55 to 57 |
| Graphics card at rest | 0 % | 0 % | 0 % |
| Graphics card, looking after the pointer | 3.3 % | 3.5 % | 17 % |
| Heaviest stories | not measured | 58 to 59 fps | 57 to 60 fps |

At 200 % the two stories that go round the island (Peluk pulau, Terbang
keliling) run at 50 to 56 fps. Drawing the next frame's 3D ahead of time is the
idea left for that.

## By hand

- **A shader changed:** `cargo test --locked compile_mascot_shaders -- --ignored`
  writes the `.dxbc` files and `hashes.txt`; the build and CI need no compiler.
  `compiled_shaders_match_their_source` fails when this was forgotten.
- **Datar must not change:** `cargo test --locked datar_is_unchanged -- --ignored`
  compares every flat coat, face, accessory and story byte for byte with
  `target/mascot-baseline`. `VALE_BASELINE=write` makes a new one; do that on a
  commit whose Datar is known to be right.
- **Pictures to look at**, in `target/mascot3d`: the ignored tests
  `mascot3d_sheet`, `mascot3d_island_sheet`, `mascot3d_settings_sheet`,
  `mascot3d_story_cases` and `mascot3d_story_frames` (`VALE_STORY=SyalEkor` for
  one story).
- **Speed**, alone on the PC, from Git Bash:
  `cargo test --locked --release --config 'profile.release.debug-assertions=true' --config 'profile.release.package."*".debug-assertions=false' mascot3d_story_speed -- --ignored --nocapture`.
  A plain `--release` test build does not compile.

## Gotchas

- **State left by the pass before.** Culling switched on for a limb stayed on
  for the passes over the whole picture; their triangle was dropped and the
  picture from before showed (made in 933f36e, fixed in 740e843). Every pass
  sets the state it needs.
- **Two branches that both changed a shader:** take both `.hlsl` changes, then
  compile. Never merge `.dxbc` or `hashes.txt` by hand.
- **Tidy after the frame, not before.** Tidying at the end of a story took the
  card away before the first frame without the story was drawn. A story cut
  short in a squash had no kept picture of the resting head, so the mascot
  blinked (made in a219377, fixed in ca01247: `end_frame` says when).
- **Freed is not given back.** The driver keeps dropped targets until
  `IDXGIDevice3::Trim`, and a trim within the first three draws frees nothing.
- **An everyday mascot and a story drawn in turn** at a large scale rebuild
  each other's targets every frame, about 25 ms a pair.
- **The exe's name picks the card.** A measuring copy called `main.exe` ran on
  the Radeon, because the AMD driver goes by the name.
- **Trial builds are installed in place**, never started from a worktree: Vale
  writes the path of its own exe into the start-with-Windows key.
- **Tests never use a drive letter that may be real.** One wrote a folder to
  `Z:`, a network share on the owner's PC (e9c3930).
- **Driver hangs.** On 2026-12-27 the Intel driver of 2021 (30.0.101.1218) hung
  19 times in two hours (`LiveKernelEvent` 141 in the Application log), at least
  7 of them under the engine's own tests. None since the driver of December
  2026 (31.0.101.2146). The cause was never proven.

## Known and accepted

A notice or a sticky note peek that needs the mascot at a size not kept yet,
in the 0.1 s the card is away after a story, stays empty for that moment, and
the island's mascot with it. Both fade in when the card is back.

## Not checked

A real loss of the graphics card, two monitors with different scales, a real
200 % screen, other graphics cards than the Intel UHD, the row Gaya with the
keyboard only, the cockatiel's `Grey` and `WhiteFace` coats inside the stories.

See [[maskot-corgi]], [[maskot-falk-gurita]], [[cat-accessories]],
[[peek-mascot-face]], [[exe-size]], [[settings-structure]].
