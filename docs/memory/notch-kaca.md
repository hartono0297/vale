---
tags: [decision, notch, rendering, settings, capture, gotcha]
date: 2026-12-03
---

# Isi notch: Kaca (clear glass, smoke or frost)

The owner asked for a glassmorphism island. After seven mockup rounds
(`docs/design/notch-kaca.html`) they picked direction **C v3, light glass**.
Spec: `docs/superpowers/specs/2026-12-02-notch-kaca-design.md`; plan:
`docs/superpowers/plans/2026-12-02-notch-kaca.md`.

**Kaca bening (2026-12-03).** On their own PC the owner found it read as a
cream plate. The left and right edges showed red and blue, and each panel
text got a sticker-like plate. They picked mockup A, "Ikut latar"
(`docs/design/notch-kaca-bening.html`). Spec:
`docs/superpowers/specs/2026-12-03-kaca-bening-design.md`; plan:
`docs/superpowers/plans/2026-12-03-kaca-bening.md`. The sections below
describe the result.

This is a third value of
"Isi notch" beside Solid and Tembus. See [[notch-size-and-fill]] and
[[notch-colour-style]].

## How it is built (and why not Windows' own blur)

The glass is not live. It is a snapshot blur.

**Capture.** On a real change only, the island hides itself from capture
(`WDA_EXCLUDEFROMCAPTURE`, then `DwmFlush`) and BitBlts the area behind its
target shape. The capture is clipped to the island's monitor.

**Blur.** The capture is downscaled 4× and box-blurred 3 times on the CPU.
Then it is graded: saturation ×1.5, brightness ×1.0. The old ×2 and ×1.12 washed the wallpaper out. The pure maths are in
`ui/glass.rs`.

**Paint.** The renderer paints the result in this order, every layer through
the island's own anti-aliased geometry:

1. the backdrop (opaque);
2. the solid fill at `1 - share`;
3. the tint in the polarity's colour: the island surface (smoke) or
   #FFFBF5 (frost);
4. a 1 dip white rim (0.28 smoke, 0.6 frost) and a bottom sheen (up to 0.06
   smoke, 0.12 frost).

The red and blue the owner saw were deliberate pink and cyan "refraction"
fringes. They are gone, in the island and in the Settings preview.

There is no drop shadow. Every pixel above alpha 0 on the layered window
takes clicks.

**Measured on the owner's PC** (Ryzen 5 5600X, 2026-12-02):

- 7–14 ms per capture, most of it waiting one DWM frame;
- 0 at idle.

**Accent blur (`SetWindowCompositionAttribute`) was spiked and rejected.**
It does work on a ULW layered window, but it fills the whole window
rectangle. The corners come out square, even with a rounded `SetWindowRgn`.
Square corners were the owner's main complaint across the mockups.

DirectComposition with system Acrylic was rejected without a spike: it
needs a renderer rewrite and cannot be tuned to C.

## Rules that matter

**Corners.** Glass shapes have no concave shoulders (`glass_shoulder`), and
the hit test follows the drawn shape.

**When it captures.** Only on these triggers, never because of a blink, paw,
EQ or clock redraw (`ui/glass_policy.rs`):

- a morph, over the union of the old and new shapes, skipped when the
  backdrop still covers the area and nothing under the island changed;
- a missing backdrop;
- the 1 s `TIMER_SYSTEM` check that the windows under the island changed,
  at most once per 2 s and only while the island is in front;
- a display or DPI change;
- the behind-mode raise, fired after `set_front`.

**Polarity** (`ui/glass.rs`, pure and tested):

- **Smoke:** a dark tint in the island surface colour, with the island's own
  dark palette (cream text).
- **Frost:** a white tint with `glass_palette` (INK text).
- **Least tint:** `need` is the least alpha at which the polarity's ink
  reaches 4.8:1 on the worst pixel under the shape: the lightest pixel for
  smoke, the darkest for frost. On the panel, text on a raised fill also
  needs 4.5:1. Floors are 0.12 smoke and 0.15 frost, the cap is 0.75, and
  the slider is a minimum.
- **Which one:** `decide` takes the lower raw need over the small state's
  area (the panel's under PanelNotices). A tie is frost. The held polarity
  flips only when the other needs at least 0.10 less (`FLIP_GAP`).
- **When it re-decides:** only for a new capture while the island is at
  rest, or when nothing is held (`glass_decides` in `app.rs`). It never
  re-decides because a small state changed shape, and the panel keeps the
  polarity of the open.
- **Reset:** a fill, part, surface, display or DPI change.
- **Cost per frame:** the tints are cached per (extremes, polarity, slider,
  surface), so `draw_frame` runs no loop when nothing changed.
  `extremes_within` is one pass over an sRGB lookup table.

**Panel text: no plates.** `loose_plate` is gone. Text and icons sit
straight on the glass, and `glass_ink` judges each glyph against two
colours: the tinted worst pixel and the opposite extreme (`glass_far`).
`plate_fill` records what each fill really comes out as over what is under
it.

Raised fills are thin glass, with a hairline edge so buttons, tiles and the
lit Hari/Minggu/Bulan segment stay visible on a white or black backdrop:

| | fill | hairline |
|---|---|---|
| smoke | white 0.08 (`raised_hi` 0.12) | white 0.16 |
| frost | #FFFBF5 0.30 | INK 0.12 |

The audit test `every_panel_text_reads_on_the_glass` covers every page and
populated case × both polarities × black, white and half-and-half
backdrops. The ignored `dump_glass_pages` writes PNGs to `DI_GLASS_SHOTS`.

On the glass panel `dot_off` becomes `secondary`, and the inactive page
dots go through `glass_ink` at 3:1 (`dot_ink`). The island's own `dot_off`
was close to invisible on smoke, at 1.1:1 in the owner's live check.

**Small states** (notch, lyric, notices): `small_palette(.., behind, ink)`
turns any colour that fails into the polarity's ink.

**Morph.** The tint blends between the small and panel values by the panel
share. Plates and the panel palette stay on while panel content is drawn.

**Mascots.** A coat under 3:1 on the glass gets a 1 dip edge at 0.55 in the
polarity's ink (INK on frost, cream on smoke) instead of the dark halo.

**Jadi muka and the eyes pill** are always Solid. Under Face, Kaca acts as
Solid everywhere, with no captures.

**Fallback.** Kaca draws as Solid while any of these holds:

- Windows transparency effects are off;
- high contrast is on;
- battery saver is on (`GUID_POWER_SAVING_STATUS` notification);
- the last capture failed. A fill or part change, or the next trigger,
  retries it.

**Screen recording.** `grab_region` leaves an island that is already
excluded alone, and restores exactly the affinity it read. If the affinity
cannot be read, it gives up and returns `None`.

## Config and Settings

Config fields, island-owned and exported:

- `notch_fill` gains `Glass`;
- `glass_part`: `All` (default) or `PanelNotices`;
- `glass_tint`: 0..=80, default 0, extra tint over the least that reads;
- `glass_blur`: 8..=48, default 20;
- `glass_rev`: not exported. A file below 2, or with an odd value, gets
  tint 0 and blur 20 once. That cleared the owner's test values of 80 and
  48. Settings import reads parts with rev 2, so imported values hold.

The Notch card has 8 rows: Bagian kaca, Kepekatan kaca and Buram are enabled
only on Kaca and not under Face. The preview paints glass over a fixed
sample backdrop and never captures.

Demo: `$env:DI_NOTCH_FILL="glass"` with `--demo`, which exists only in
**debug builds**. Optional: `DI_GLASS_PART=panel`, `DI_GLASS_TINT`,
`DI_GLASS_BLUR`; `DI_DEMO_STEP=notch:media` for the Notch style.

## Gotchas

- The backdrop is stale while video plays or the user scrolls inside the
  same window. That is an accepted non-goal.
- Each capture hides the island for about one frame from third-party
  recorders such as OBS.
- The work was split into parallel subagents. A PreToolUse hook blocks
  writes to other worktrees from a session, so parallel implementers shared
  one worktree and each ran its tests in a private `git archive` snapshot
  with its own `CARGO_TARGET_DIR`.

## Owner hand checks still open

- Mixed-height monitors: no black band at the top of the glass.
- Kaca bening:
  - smoke on the closed notch and the panel over their own wallpaper;
  - frost over a white window;
  - the hairline edges;
  - the dimmed text (other-month days, disabled rows), which is drawn
    near full strength on the thinnest tint;
  - a polarity swap on the last frame of a panel open after the backdrop
    changed.
- The Settings preview, now smoke or frost by its sample backdrop.
- Battery saver on a laptop: Windows 11 Energy Saver may not raise
  `GUID_POWER_SAVING_STATUS`; the 30 s battery tick is the backup.
- Album-art text and the lyric on glass.
