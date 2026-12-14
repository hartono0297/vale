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

**Kaca live (2026-12-03).** The owner said the glass "follows the background
with a delay" and asked for seamless translucent glass. A spike proved that
Windows' own live blur works on a never-active top-most popup with smooth
corners. The owner said "Ya, lanjut" and left the calls to me. Spec:
`docs/superpowers/specs/2026-12-03-kaca-live-design.md`; plan:
`docs/superpowers/plans/2026-12-03-kaca-live.md`.

This is a third value of
"Isi notch" beside Solid and Tembus. See [[notch-size-and-fill]] and
[[notch-colour-style]].

## How it is built: live mode (composition)

The island presents in one of two modes, chosen once when its window is
created (`IslandWindow::create`, `vale: island presents ...` on stderr).

**Live (the normal case).**

- **The window.** It stays `WS_EX_LAYERED`, but with
  `SetLayeredWindowAttributes(255)` instead of `UpdateLayeredWindow`. It is
  also `WS_EX_NOREDIRECTIONBITMAP`, with `DWMWA_USE_HOSTBACKDROPBRUSH` (17).
- **The composition tree** (`ui/live.rs`), built on a `DesktopWindowTarget`:
  - a root visual, whose opacity is the frame's opacity;
  - a backdrop sprite: `HostBackdropBrush` through an AlphaMask effect brush
    with a mask surface. `CompositionMaskBrush` rejects a host backdrop
    source with E_INVALIDARG, which is why the effect is used;
  - a content sprite on a `CompositionDrawingSurface`.
- **Pixels.** The Direct2D pixels are painted exactly as before. Only the
  dirty rect is uploaded, clipped to it.
- **Mask.** The renderer fills the glass mask with the same `glass_island`
  geometry, so the edges match pixel for pixel. It is re-sent only when the
  shape key changes, and every frame of a mascot play.
- **Live glass.** The opaque snapshot layer is skipped (`paint_backdrop`).
  The solid, tint, rim and sheen paint over Windows' live blur.
- **Clicks.** A window region replaces ULW's per-pixel alpha
  (`ui/live_mask.rs`). It is this frame's alpha>0 mask unioned with the last
  one, each grown 1 px. A 32 ms settle timer (id 71) then narrows it to this
  frame's. Click-through during plays still works through
  `WS_EX_TRANSPARENT`, because the window stays layered.
- **Hidden child EDITs.** The CLI, search and notification inputs do not
  paint on a no-redirection window.
- **Failures.** Device loss is mended inside `Live`. Any other present
  failure rebuilds the tree. A broken tree empties the region and retries
  through timer 72, at most once a second.
- **Snapshot.** It is still taken, but only to measure polarity and tint.
  Its grade is blur 20 and saturation 1.0 (`snapshot_grade`), close to what
  Windows shows. Before the first snapshot, live glass is smoke at the 0.75
  cap (`glass::unmeasured`).

### Kaca seamless (2026-12-03)

The owner tested live glass and said the text and tint still lagged
("masih ada delay ... bisa ga dibikin lebih seemless"). Spec:
`docs/superpowers/specs/2026-12-03-kaca-seamless-design.md`; plan:
`docs/superpowers/plans/2026-12-03-kaca-seamless.md`.

- **Hidden from captures (the owner's choice, "Sembunyikan").** While live
  glass shows, the island keeps `WDA_EXCLUDEFROMCAPTURE`, so it stays out of
  screenshots and recordings (PrtScn, Snipping Tool, OBS, screen sharing).
  That makes a measuring grab cheap: no affinity toggle and no `DwmFlush`
  per grab.
  - The affinity is checked on every tick and restored to `WDA_NONE` when
    glass stops showing, unless Vale's own recording (the Excluder) owns
    it.
  - The rule is `affinity_action`; an epoch drops results taken under
    another exclusion.
  - Settings says so under the Kaca description, only for the "everything"
    part.
- **Measuring.** Timer `TIMER_GLASS_MEASURE` runs every 250 ms closed and
  every 500 ms with the panel open.
  - Each grab runs on a worker thread (`GlassMeasurer`, `WM_APP+102`): a
    `StretchBlt` HALFTONE grab downscaled by 4 (`grab_measure`), then
    `build_measure`. It stays within 0.02 luminance of a capture.
  - At most two measure threads exist.
  - Stale results are dropped (rect, morph, epoch, actual affinity
    re-read).
  - If no measurement lands for 2 s, the old periodic capture takes over.
- **Deciding.** Polarity re-decides on each measurement while settled,
  with the 0.10 gap plus a 400 ms dwell (`FLIP_DWELL`). The open panel
  decides over its own area.
- **Dead-band.** A measurement redraws only when one of these holds:
  - polarity flips;
  - a tint target moves by more than 0.02;
  - a worst-pixel colour moves by more than 0.08 relative luminance;
  - the held ink over the new worst pixel would drop under 4.5:1
    (`HELD_INK_MIN`).
- **Smoothing** (both modes):
  - Tint jumps above 0.08 (`EASE_JUMP`) ease with τ 60 ms; smaller steps
    snap.
  - A polarity flip crossfades over 180 ms: the renderer paints the old and
    the new `GlassFrame` and blends them (`glass_fade.rs`, integer blend).
  - Lone fade frames are drawn at 30 fps (`FADE_FRAME_MS`).
  - The closed notch fades only its dirty rect.
- **Test aid.** `DI_GLASS_CAPTURABLE=1` skips the exclusion so screenshots
  show the island. The measure grab toggles the affinity instead.

**CPU after seamless** (release, 30 s windows, live vs classic; the "fast"
backdrop is a synthetic window flipping dark and light):

| backdrop | live closed | live open | classic |
|---|---|---|---|
| static | 0.6–1.0 % | 0.8–1.2 % | 0.3–0.6 % |
| slow-moving | 1.9 % | 3.8 % | 0.3–0.5 % |
| fast, flipping | 3.4 % | 5.2 % | 0.3–0.6 % |

A full panel paint costs about 40–50 ms on the software renderer; that is
why the panel measures at half the rate.

**Measured on the owner's PC, release build** (2026-12-03, live vs classic):

| | live | classic |
|---|---|---|
| CPU, closed notch idle, per 10 s | 47–78 ms | 78 ms |
| CPU, open panel, per 10 s | 47–63 ms | 47 ms |
| private memory | 68–71 MB | 24–26 MB |
| working set | about 92–96 MB | 49–59 MB |

The extra memory is the hardware D3D11 device and its driver.

**Classic** (`DI_FORCE_CLASSIC=1`, or if composition setup fails). The
half-made window is discarded with `DefWindowProc` swapped in, so the app's
`WM_DESTROY` does not quit. In classic mode everything below is exactly the
old snapshot glass.

## The snapshot (classic glass, and measuring in live)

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

DirectComposition was first rejected without a spike as a renderer rewrite.
The Kaca live spike showed it did not need one: only `present` changes.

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
lit Hari/Minggu/Bulan segment stay visible on a white or black backdrop. The
white 1 px top highlight they also had was removed on 2026-12-04 (the owner:
"jelek banget"); `raised_fills_have_no_top_line_on_glass` guards it:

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
polarity's ink (INK on frost, cream on smoke). Since 2026-12-04 the same edge,
in black, replaces the dark box on Tembus too ([[notch-size-and-fill]]).

**Jadi muka and the eyes pill** are always Solid. Under Face, Kaca acts as
Solid everywhere, with no captures.

**Fallback.** Kaca draws as Solid while any of these holds:

- Windows transparency effects are off;
- high contrast is on;
- battery saver is on (`GUID_POWER_SAVING_STATUS` notification);
- the last capture failed. A fill or part change, or the next trigger,
  retries it. This applies to classic only: in live mode a failed capture
  only freezes polarity.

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
only on Kaca and not under Face. While the island presents live, the Buram
row is absent, because Windows sets the blur and a slider that does nothing
is worse than none. The preview then uses blur 20 and saturation 1.0. The preview paints glass over a fixed
sample backdrop and never captures.

Demo: `$env:DI_NOTCH_FILL="glass"` with `--demo`, which exists only in
**debug builds**. Optional: `DI_GLASS_PART=panel`, `DI_GLASS_TINT`,
`DI_GLASS_BLUR`; `DI_DEMO_STEP=notch:media` for the Notch style.

## Gotchas

- **Classic:** the backdrop is stale while video plays or the user scrolls
  inside the same window. That is an accepted non-goal there. **Live:** the
  glass itself is never stale. Since Kaca seamless, polarity follows
  within about 0.25–0.65 s (measure tick plus the dwell), with a 180 ms
  fade.
- **Seamless: palette colours have no headroom.** `small_palette` keeps
  text at about 4.5:1 for the worst pixel it was drawn for. Within the
  0.08 band a secondary colour can drift to about 3.8:1 until the next
  redraw; only the polarity's ink is guarded (`HELD_INK_MIN`).
- **Live: no device-replaced handler.** After a GPU reset or DWM restart
  while idle, the island can stay blank until the next frame (the clock
  minute at most), and its region still takes clicks.
- **Live: scripted clicks.** A synthetic click with no hold (down and up in
  the same instant) can slip past the 40 ms outside-click poll, so the panel
  stays open. A real 90 ms click closes it. Classic shows the same race.
- Each capture hides the island for about one frame from third-party
  recorders such as OBS.
- The work was split into parallel subagents. A PreToolUse hook blocks
  writes to other worktrees from a session, so parallel implementers shared
  one worktree and each ran its tests in a private `git archive` snapshot
  with its own `CARGO_TARGET_DIR`.

## Owner hand checks still open

- Kaca live:
  - the tall CLI panel;
  - a DPI or monitor move;
  - "Di belakang jendela";
  - click-through while the mascot plays;
  - the halo drag margin;
  - Vale's own screenshot leaving the island out;
  - no flicker of the glass when the 2 s measuring capture toggles display
    affinity;
  - a light window behind the panel turning it frost within about 0.5 s,
    with a fade;
  - PrtScn and the Snipping Tool leave the notch out with Kaca on, and
    show it with Kaca off;
  - a Vale screen recording started before and after Kaca shows: the notch
    stays out of the recording and the exclusion comes back after it.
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
- Solid fills that still use the notch palette's navy on smoke:
  - the Pomodoro ring track;
  - the album-art box on Musik;
  - the Mixer slider rails.

  They read fine but look less like glass. This was noted in the live check
  on 2026-12-03 and has not been decided yet.

## The widgets' Kaca (2026-12-14)

Sticky notes and countdown cards got a Kaca paper with the same maths
([[kaca-widget]]). `ui/live.rs` now has a shareable `LiveDevice`; the island
still makes its own through `Live::new`, and its behaviour did not change.
