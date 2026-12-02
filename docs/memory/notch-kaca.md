---
tags: [decision, notch, rendering, settings, capture, gotcha]
date: 2026-12-02
---

# Isi notch: Kaca (light glass)

The owner asked for a glassmorphism island. After seven mockup rounds
(`docs/design/notch-kaca.html`) they picked direction **C v3, light glass**.
Spec: `docs/superpowers/specs/2026-12-02-notch-kaca-design.md`; plan:
`docs/superpowers/plans/2026-12-02-notch-kaca.md`. This is a third value of
"Isi notch" beside Solid and Tembus. See [[notch-size-and-fill]] and
[[notch-colour-style]].

## How it is built (and why not Windows' own blur)

The glass is not live. It is a snapshot blur.

**Capture.** On a real change only, the island hides itself from capture
(`WDA_EXCLUDEFROMCAPTURE`, then `DwmFlush`) and BitBlts the area behind its
target shape. The capture is clipped to the island's monitor.

**Blur.** The capture is downscaled 4× and box-blurred 3 times on the CPU.
Then it is graded: saturation ×2, brightness ×1.12. The pure maths are in
`ui/glass.rs`.

**Paint.** The renderer paints the result in this order, every layer through
the island's own anti-aliased geometry:

1. the backdrop (opaque);
2. the solid fill at `1 - share`;
3. a cream #F4EDE4 tint;
4. a 1 dip white rim, a bottom sheen, and pink and cyan side fringes.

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

**Panel text.** It sits on frosted plates: #FFFBF5 at 0.72 with a white top
highlight. Raised fills become the plate, and loose text gets a text-sized
plate automatically in `text_colored` and `icon_colored`. `glass_ink`
darkens any colour until it reaches 4.5:1 for text and 3:1 for icons on the
worst plate.

**Small states** (notch, lyric, notices) have no plate:

- The tint is `max(slider, adaptive)`. Adaptive runs from 0.25 to a 0.55 cap,
  so that ink reaches 4.8:1 over the darkest pixel inside the shape.
- `small_palette` turns any colour that fails into INK. Over black only INK
  passes.

**Morph.** The tint blends between the small and panel values by the panel
share. Plates and the panel palette stay on while panel content is drawn.

**Mascots.** Pale coats get a 1 dip INK edge at 0.55 on glass instead of the
dark halo.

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
- `glass_tint`: 15..=80, default 20;
- `glass_blur`: 8..=48, default 36.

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
- The tint blend on panel open and close over a dark wallpaper.
- The Settings preview's sheen and fringes.
- Battery saver on a laptop: Windows 11 Energy Saver may not raise
  `GUID_POWER_SAVING_STATUS`; the 30 s battery tick is the backup.
- Album-art text and the lyric on glass.
