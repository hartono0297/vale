---
tags: [spec, mascot, 3d, rendering, settings, power]
date: 2026-12-27
status: approved by the user 2026-12-27, built 2026-12-29
---

# 3D mascots

Brainstormed with the user from 2026-12-26 to 2026-12-27. Visual reference:
`docs/design/maskot-3d.html` (offline page, open it in a browser). Builds on
[[mascot-play]], [[maskot-corgi]], [[maskot-falk-gurita]], [[cat-accessories]],
[[peek-mascot-face]], [[notch-colour-style]], [[notch-kaca]],
[[bata-idle-power-budget]], [[exe-size]], [[settings-structure]].

## Intent

The user asked to redesign all the mascots with real 3D rendering, naming
procedural instancing, PBR textures, planar reflections, emissive bloom,
volumetric light and colour grading, and to see it first. After seeing three
looks they kept two and asked for them as an option in Settings, so the
mascots people already know do not disappear.

The rule behind every choice below is the user's: "harusnya kalau lagi pilih
datar, ya animasinya datar, kalau 3D ya 3D dong". One look at a time, in every
place the mascot appears.

## Decided with the user

- Two 3D looks: **Bulu asli** (real fur, daylight) and **Lampu tidur** (soft
  glowing body, dim light). The vinyl toy look is dropped.
- They are an **option in Settings**. The flat mascots stay and stay the
  default.
- **One look everywhere.** With Datar everything is exactly as today. With a 3D
  look the thirteen stories are 3D too, from the first public release.
- Asked more than once whether a shape, face or motion on the page should
  change, the user named none. **The page is therefore the reference** for
  shapes, coats, faces and the everyday motions. They can still object.

Following from their rule, confirmed with this document: the ten
**accessories** are 3D in the 3D looks.

**Confirmed by approving this document (2026-12-27):** the way it is drawn
(approach 1), one Gaya choice for all four mascots, the fallback for a PC that
cannot draw 3D, and everything marked *(my call)*.

## Goals

1. Cat, cockatiel, octopus and corgi in both 3D looks: every coat, all 14 faces
   plus the blink, every everyday motion, all ten accessories, all thirteen
   stories.
2. The user's six techniques, each where it can be seen:

   | Technique | Notch, notices, cards, setup, stories | Settings preview |
   |---|---|---|
   | Procedural instancing (fur, feathers, suckers) | yes | yes |
   | PBR textures | yes, reads mostly as gloss | yes |
   | Emissive bloom | yes, very thin | yes |
   | Colour grading | yes | yes |
   | Planar reflection | no floor there | yes |
   | Volumetric light | no room; a rim light instead | yes |

3. Smooth: 60 fps on this PC's Intel UHD, stories included.
4. An idle 3D mascot costs what an idle flat one costs: no GPU work.

## Non-goals

- Changing the flat mascots, their stories or their code paths' output.
- New stories, faces, coats, accessories or motions.
- 3D for the app icon, tray icon, logo and website. They keep the logo they
  have today. (The old brick robot is no longer drawn anywhere in Vale.)
- An idle breathing motion. The page has it on its big stage only; in Vale it
  would keep the GPU awake.
- A Gaya step in first-run setup *(my call: setup stays at four steps)*.

## Anti-goals

These make it a failure even if it works:

- A mascot that switches between 3D and flat while a 3D look is chosen.
- Any difference, cost or new thread for someone who stays on Datar, other than
  a larger exe.
- A notch that stutters because of the mascot.
- A public release with some stories missing.

## Constraints

- Windows 11 x64, Rust edition 2024, the `windows` crate already in use. No new
  crate.
- The renderer draws with **software** Direct2D into a WIC bitmap
  (`src/ui/render.rs`, `struct Target`), so a 3D picture must be copied back from
  the GPU to be drawn there.
- Shaders are compiled ahead of time and checked in as DXBC next to their HLSL.
  `build.rs` and CI need no shader compiler.
- Tests never touch `%APPDATA%`, the real clipboard or the network and never
  show windows. CI has no GPU: tests that need one skip themselves.
- Never `cargo fmt`. Focused `cargo test --locked <filter>` per task.

## Approaches considered

| | How | Trade-off |
|---|---|---|
| **1. Live on the graphics card** (recommended) | Direct3D 11 draws the mascot offscreen at the size needed; the existing painter places the picture | Any pose, size and scale, needs a GPU |
| 2. Pictures rendered beforehand | Every frame shipped as an image | About 25 MB at 100% scale alone; cannot follow the pointer, the free poses or the stories, which bend with the island and clock |
| 3. Live on the processor | Same drawing without a GPU | 24 to 44 ms for one notch picture (measured with WARP); 60 fps needs under 16.7 |

Approach 1 is the only one that can do the stories. The approval request said so
in plain words and the user approved it.

## The design

### The setting

- `Config::mascot_look: MascotLook { Datar, BuluAsli, LampuTidur }`, default
  `Datar`, made with `named_enum!`, read leniently like `corgi_color`, carried
  by `merge_owned` and listed in `config_transfer::EXPORTED`.
- Settings, Maskot: a row **Gaya** with a segmented control *Datar*, *Bulu asli*,
  *Lampu tidur* (English: *Flat*, *Real fur*, *Night light*), under the Maskot
  row. One choice for all four mascots *(my call)*. The preview above it shows
  the result; searchable like every row.
- Switching: the old look stays until the new one is ready, then every place
  changes in the same repaint. If it takes over 300 ms the row's description
  says "Menyiapkan..." / "Preparing...".

### The engine

A new module `src/ui/mascot3d/`, one instance on the UI thread shared by the
island, Settings, setup and sticky notes.

- **Shapes** are the page's sculpts: distance functions turned into a mesh when
  first needed, on a worker thread, one mascot at a time. (The page's JavaScript
  takes 148 to 346 ms per mascot.)
- **A picture** is asked for with mascot, coat, look, face, pose, accessory,
  pixel size and stage on/off, and comes back as premultiplied BGRA.
- **Cache:** the last picture per place is kept with its request. An unchanged
  request does no GPU work. This is what makes idle free.
- **Lifetime:** nothing exists while Datar is chosen: no device, shader, mesh,
  texture, timer or thread. Choosing Datar releases everything.
- **At start with a 3D look** the mascot's place is empty until the picture is
  ready (expected under 0.6 s), then it fades in. It never shows flat first.
- **Which GPU:** the power-saving one. On this PC opening the Radeon takes
  855 ms against 105 to 220 ms for the Intel, and would wake it.

### Where it is drawn

`RobotPainter` stays the only way to draw a mascot. With a 3D look it places the
engine's picture instead of the vector art, with the same area, lift, tilt,
squash, hop, nod and opacity. So every caller follows: notch, notices, cards,
panel, Susun, setup stage, sticky-note peek and Settings.

- **Kaca and Tembus:** today's thin edge round the mascot (`set_edge`) is made
  from the picture's outline, same colour and strength, so it stays readable on
  any background.
- **Settings:** preview with floor, reflection and light cone; mascot and
  accessory tiles are still 3D pictures that appear as they are ready; colour
  dots use the 3D coat colours.
- **Setup and sticky-note peek** follow the chosen look. Setup is flat on a new
  PC, because the default is Datar.

### Faces, coats, everyday motions

As on the page: the faces and the blink, all coats of the four mascots, and
blink, pointer look, alert, hop, flap, wave, dance, typing on the laptop and
the octopus's red flush. Timing and curves come from today's code
(`robot.rs`, `mascot.rs`), so 3D and flat move alike.

The page shows nine of the 14 faces (Idle, Happy, Alert, Think, Music, Sad,
Sleep, Wave, Typing). The other five are derived from the flat ones: Focus,
Sing, Drowsy, Yawn and Doze. The user sees those in the first build.

### Accessories

Ten: glasses, bow, nightcap, scarf, flower, crown, headphones, sailor cap, bow
tie, bandana. Same silhouette, colour and position per mascot as today
(`cat_style.rs`, `FaceAnchor`), modelled in 3D, lit and shadowed with the
mascot. **They are not on the page yet**; the user sees them in the first build
on this PC and can ask for changes there.

### Mini face and Jadi muka

Here the notch itself is the face, so there is no body to make 3D. In a 3D look
their colours and eyes follow it so the change does not jump: the fill and the
cheeks, beak, blaze and nose take the 3D coat's colours, and the eyes get the 3D
eyes' warm lower glow and white highlight. Places, sizes and movement stay.
Today's contrast rules stay enforced by tests (clock ink 4.5:1, heart 3:1).

### Signs

Hearts, music notes and the z of sleep are signs, not body parts. They stay
flat. Clock digits stay Vale's own text, also when a mascot carries one.

### The thirteen stories

Same stories, beats, lengths, triggers and endings ([[mascot-play]]). Only the
art changes: a story describes its figure once, and the engine draws it as one
or two pictures (behind the island, in front of it) that go into today's layers
(`Layer::{Back, Dark, Inside, Wrap, Front}`), clipped as today. The island's own
bending is untouched.

| Mascot | Stories | New shapes |
|---|---|---|
| Cat | Syal ekor, Petak umpet, Bantal angka, Piano ekor | seated body, paws, long tail |
| Octopus | Penasaran jam, Peluk pulau, Bungee | long arms with suckers, bare mantle |
| Corgi | Zoomies, Ambil angka, Pantat di lubang | side-view body with gait, rump |
| Cockatiel | Kelelawar, Maling angka, Terbang keliling | body, folding wings, tail plumes |

The page shows Syal ekor in 3D. The other twelve have no 3D preview; the user
sees each mascot's stories in a build on this PC when that part is done.

A story without its 3D version yet does not play in a 3D look. That state only
exists in builds before the release.

### Speed

Measured with the page's engine on this PC (i7-10510U, Intel UHD, median, GPU
finished; reading the picture back adds 0.64 to 0.70 ms):

| Picture | 100% scale | 200% scale |
|---|---|---|
| Idle mascot | 1.6 to 3.2 ms | 2.5 to 5.5 ms |
| Everyday motion | 2.0 to 3.6 ms | 3.4 to 6.1 ms |
| Syal ekor | 2.4 to 3.5 ms | 4.0 to 6.0 ms |
| Two island-wide pictures, full smoothing | 5.9 to 10.2 ms | 15.0 to 22.3 ms |
| Two island-wide pictures, half smoothing | 3.3 to 5.9 ms | 6.2 to 10.4 ms |

The last two rows are a deliberate worst case for a story in front of and behind
the island: 210 x 76 dip, everything drawn twice, nothing shared. Full smoothing
at 200% does not fit in a 16.7 ms frame, and in the finished stories half looks
the same at 100, 125 and 150% too, enlarged six times and in motion. So
**stories use half smoothing at every scale** *(my call)*. The everyday mascot
uses it only where its head is wider than 39 px, which for the one in the notch
is above 150%: on a smaller head the fur flickers more as it moves.

**The limit:** on this Intel UHD at 200% scale, all 3D work of a story frame
including the copy back takes at most **10 ms median and 13 ms at the 95th
percentile**, and the whole frame stays under 16.7 ms.

**Proved early:** Peluk pulau (behind, inside and wrapped in front) is built as
a rough probe in the first task, before any other story. If it misses the limit,
take these steps in order and measure after each: share one shadow pass between
the two pictures; crop each picture to its limbs; thinner fur and no bloom
during stories; draw the mascot at 30 fps while the island moves at 60. If it
still misses, stop and ask the user. Never swap to flat.

**Result (2026-12-29).** Every story keeps the limit of 10 and 13 ms but one:
Peluk pulau in Lampu tidur takes 10.9 ms median and 13.8 ms at the 95th
percentile. At 100% the four heaviest stories run at 57 to 60 fps in the app.
**At 200% the whole frame misses 16.7 ms in the two stories that go round the
island:** Peluk pulau and Terbang keliling run at 50 to 56 fps there, with 22
to 47% of their frames late. The user was told and approved all thirteen.

### Slow or missing graphics card

- **No hardware GPU** (some virtual machines and Remote Desktop sessions), or
  the device fails twice: the whole choice falls back to Datar everywhere for
  this session, never a mix. The saved choice stays, and Gaya's description says
  "PC ini tidak bisa menggambar 3D sekarang, jadi maskotnya datar." /
  "This PC can't draw 3D right now, so the mascot is flat."
- **Remote Desktop with a hardware GPU** keeps 3D.
- **A slower GPU:** when the 3D work of the last 30 animated frames averages
  over 10 ms, Vale goes one step down for the session: half smoothing, then
  30 fps for the mascot. What a story draws does not count: it has half
  smoothing already and a new picture in every frame.
- **The card is lost in the middle of a story** (a driver update, say): the
  figure is left out until the next card is open, then it fades in. The
  everyday mascot keeps its last picture meanwhile. Accepted as rare.

### Battery and motion settings

Unchanged rules, same gates: with Energy Saver, Animasi set to Hemat or Mati, or
Windows animations off, the 3D mascot is a still picture that changes with its
face, and no story plays. On battery without Energy Saver it moves as today.

### Budgets

| | Datar | A 3D look |
|---|---|---|
| Exe size | at most 1.5 MB more than 5.12.0 (6.84 MB) | same file |
| Private memory | no change | at most 30 MB more |
| GPU work when idle | none | none |

The size estimate before stories and accessories is under 1 MB: shaders are
163 KB. The Direct3D probe used 14 to 18 MB.

**Measured (2026-12-29),** the running app at 100%, private memory:

| | 5.12.0 | Datar | A 3D look |
|---|---|---|---|
| Exe size | 6,844,928 bytes | 7,342,592 bytes | same file |
| At rest | 31 to 32 MB | 31 to 33 MB | 47 to 54 MB |
| During a story | not measured | 36 MB | 66 MB |
| After five stories | not measured | 38 to 42 MB | 55 to 57 MB |
| GPU work when idle | none | none | none |

## Order and release

1. Base: engine, four mascots, faces, coats, motions, accessories, the speed
   probe; then every place in Vale and the setting. Ends in a build the user can
   install on this PC and look at.
2. Stories, lightest first: cat, octopus, corgi, cockatiel.
3. Closing: measurements, docs, final review.

The work stays on the branch `hartono0297/maskot-3d` until all thirteen stories
are 3D, so `main` can still be released for other things. Only then is it merged.

## Testing

- **Without a GPU:** config reading and transfer, Settings layout, pose mapping,
  mesh sanity (closed, inside its box), cache keys, fallback choice, mini-face
  colours and contrast, story figures (rest at both ends, no jump over the
  existing limit per frame).
- **Datar is unchanged:** a test draws every mascot, coat, face, accessory and
  sampled story frame in Datar and compares it byte for byte with pictures
  taken on the same PC before the first change.
- **With a GPU, skipped otherwise:** a picture is not empty, its alpha is valid
  and its size is right.
- **By eye:** `--demo-robot` sheets in each look, next to the page.
- **Speed:** one ignored test prints the table above for Vale's own engine, run
  alone.

## Left to the builder

File split inside `mascot3d`, buffer layouts, the mesh format, how the page's
shaders are divided, and exact fur counts, as long as the pictures match the
page and the budgets hold.
