---
date: 2026-12-03
tags: [spec, notch, glass, rendering]
---

# Kaca bening: clear glass that follows the backdrop

Follow-up to `2026-12-02-notch-kaca-design.md` (Kaca, light glass, merged in
`b4fc916`). Mockup: `docs/design/notch-kaca-bening.html`, renders in
`docs/design/screens-kaca-bening/`.

## Why

The owner tested Kaca on their own PC, over a dark olive wallpaper with a moon.
They reported three things:

1. **Red and blue edges.** "kenapa kiri kanan ada kyk warna merah dan biru".
   These are the pink `FRINGE_LEFT` (#FF96BE at 0.55) and cyan `FRINGE_RIGHT`
   (#6EC8FF at 0.6). Kaca draws them on purpose, 3 dip inside each side edge,
   as a refraction effect. To the owner they read as a bug.
2. **Not glass.** "masih belum terlihat seperti glass, mau lebih seperti
   transparant glass". The island reads as a cream plate. The causes:
   - their Kepekatan kaca is at 80, the maximum. The panel's #E0D6C4 matches
     the graded wallpaper under cream at 0.80;
   - at the default of 20, the small states still rise to cream 0.55, because
     dark INK text must reach 4.8:1 on the darkest pixel;
   - every raised fill is a plate, #FFFBF5 at 0.72;
   - the backdrop is brightened ×1.12 and gets a white bottom sheen at 0.7
     over 14 dip.
3. **Text plates.** "font2 jadi kacau gini". Every loose text or icon run on
   the glass panel gets its own cream plate (`loose_plate`): each day number,
   each title, "FOCUS". The page reads as stickers, and the plates crowd the
   ‹ › buttons and the panel edge. The owner asked for every menu to be
   checked, not only the pages in the screenshots.

The owner saw three rows in the mockup and picked **A, "Ikut latar"**.

## Goals

- **Edges.** No coloured fringes. The edge is a thin neutral white rim.
- **See-through.** The blurred wallpaper is clearly visible behind the notch
  and the panel, on dark, light and mixed backdrops.
- **Polarity follows the backdrop:**
  - **smoke** on a dark backdrop: a dark tint with the island's own dark
    palette (cream text);
  - **frost** on a light one: a white tint with the light glass palette (INK
    text).
- **Thinnest tint that still reads.** The tint is the least alpha with which
  the polarity's text reaches its target on the worst backdrop pixel under
  the shape.
- **No text plates.** Text sits straight on the glass. Raised fills (buttons,
  tiles, chips) stay as thin translucent fills, because they are the
  control's shape.
- **Contrast everywhere.** All text reaches 4.5:1 and marks 3:1, on every
  panel page and in every small state.

## Non-goals

- Live blur, Accent blur and DirectComposition stay rejected for the reasons
  in the first spec. The capture triggers stay as they are.
- Jadi muka, the eyes pill and the fallbacks (transparency off, high
  contrast, battery saver, failed capture) are unchanged.
- No new setting. Bagian kaca, Kepekatan kaca and Buram stay, and Settings
  keeps 8 rows on the Notch card.

## Anti-goals

- **No polarity flicker.** The polarity must not flip between captures over
  the same wallpaper, or on every panel open and close.
- **No gaps in the audit.** No page may lose readability. A page that reads
  worse than in solid mode is a failure, even if the formula passes.
- **No plates through the back door.** No plate per text run may come back
  under another name.

## Approaches considered

- **A. Follow the backdrop (picked).** Smoke or frost by the backdrop, each at
  its least tint. It is the clearest glass on every wallpaper: 12 % on the
  owner's notch, near 0 on black, 15 % on white. The cost is a second
  polarity to draw and test, and it leaves "always light" behind.
- **B. Always frost, thinner.** Simpler, but on a very dark wallpaper it needs
  51 % white, which is milky. That is the look the owner complained about.
- **C. Fixed thin tint plus text scrims.** Rejected: scrims under every text
  are the sticker look the owner reported.

## Design

### Backdrop grade and blur

`SATURATE` drops 2.0 → 1.5 and `BRIGHTEN` drops 1.12 → 1.0, so the glass
shows the wallpaper's own colour, not a washed-out version of it.
`GLASS_BLUR_DEFAULT` drops 36 → 20 so that shapes behind still read. The
range stays 8..=48.

### Polarity and tint (`ui/glass.rs`, pure, unit-tested)

- `extremes_within(b, rect) -> (darkest, lightest)` replaces
  `darkest_within`, using the same span and margin rules. The lightest pixel
  is the one with the highest relative luminance.
- `Polarity { Smoke, Frost }`, with these tints and inks:

  | | tint colour | ink | target |
  |---|---|---|---|
  | Smoke | the island's `surface.rgb()` (Espresso #17120F, Night #151C2E, …) | CREAM #F4EDE4 | 4.8:1 against the tint over the **lightest** pixel |
  | Frost | #FFFBF5 | INK #17120F | 4.8:1 against the tint over the **darkest** pixel |

- `need(polarity, extremes, tile) -> f32`: the least alpha, in 0.01 steps
  from 0 up to `TINT_CAP` 0.75, at which the polarity's ink reaches its
  target on the worst pixel.
  - For the panel the worst case includes a raised fill over the tint (see
    Panel fills). Both inks are checked against both extremes; only the
    target extreme matters per polarity.
  - Above the cap the result is the cap, and `glass_ink` is the last
    resort.
- **Floors:** smoke 0.12 and frost 0.15. Without a floor the glass reads as
  no island at all.
- **The slider:** `tint = max(need + floor rule, slider)`. The slider is
  extra frost or smoke, never less than `need`. `GLASS_TINT_MIN` drops
  15 → 0 and `GLASS_TINT_DEFAULT` drops 20 → 0, max still 80. Saved values
  are reset once (see "Calls made after the builder check" no. 5).
- **Which polarity:**
  - It is decided on the **small state's area**, the shape that is on screen
    most of the time. It is the one with the lower `need`.
  - **Hysteresis:** the polarity held from the last decision (on the `App`,
    per monitor, reset by a fill change) only flips when the other polarity
    needs at least 0.10 less.
  - The panel **keeps the small state's polarity**. Its tint is that
    polarity's `need` over the panel's own area with tiles. This is what the
    owner saw and picked in the mockup: on their wallpaper the notch is smoke
    12 % and the panel smoke 53 %.
  - **Tie:** frost, the shipped look.
- **Morph:** the tint still blends small → panel by the panel share
  (`blend_tint`). The polarity is one for both, so nothing jumps.

### The frame (`GlassFrame`)

`GlassFrame` gains `polarity`. It carries `tint` (small), `panel_tint`, and
the worst backdrop colour per state that the tint was made for:
`small_worst` and `panel_worst`. Those replace `darkest`. `glass::frame`
takes the extremes of the small rect and, when known, of the panel rect.

On the app side, `sync_glass_dark` becomes `sync_glass_extremes` and caches
both rects' extremes by backdrop generation and rect:

- the small rect, as today;
- the panel rect: `anim.to` when the morph heads for a panel, else the
  panel's resting shape while the panel is drawn. Before any panel is known,
  the panel tint is the small tint.

### Paint (`render.rs`, `paint_glass`)

Layers, every one through the island's own anti-aliased geometry as before:

1. the backdrop (opaque);
2. the solid fill at `1 - share`;
3. the tint in the polarity's colour at `tint × share`;
4. the rim: white, 1 dip, alpha **0.28 smoke / 0.6 frost**. On a Notch it
   still fades toward the top edge (`rim_stops`);
5. the sheen: white over the bottom 14 dip, from 0 up to **0.06 smoke /
   0.12 frost**. It was 0.7.

`FRINGE_*` and the two fringe gradients are deleted, in the renderer and in
the Settings preview.

### Palette per polarity

- **Frost:** today's `theme::glass_palette(accent)`, both on the panel and in
  the small states (`small_palette`).
- **Smoke:** the island's own palette (`island_palette`, the one
  `dark_palette` already holds). Its text is cream and its accent is
  `accent.rgb()` on `accent.ink()`.
- **Small states:** `small_palette(palette, behind, ink)`. Colours that fail
  against `behind` fall back to the polarity's ink (CREAM on smoke, INK on
  frost), not always INK.

### Panel fills: no text plates

- `loose_plate` is deleted. `text_colored` and `icon_colored` on glass only
  call `glass_ink`.
- **Raised fills** (`set_raised`, `raised_alpha`) become thin glass:
  - frost: #FFFBF5 at **0.30**;
  - smoke: white at **0.08** (`raised_hi` 0.12);
  - the 1 dip top highlight stays (white 0.85 × rel on frost, 0.22 × rel on
    smoke).
- **What text reads against** (`plate_bg`): the raised fill under it, over
  the panel's tinted worst pixel, or else the tinted worst pixel itself. It
  replaces `worst_plate()`, which assumed black behind and a 0.72 plate.
  Each panel paint computes the two colours from the frame: `glass_bg` and
  `glass_tile_bg`.
- **`glass_ink` stays the safety net:** text that fails is pulled toward the
  polarity's ink only as far as it takes. Secondary text on the thinnest
  tint therefore sits close to the primary. The mockup found this:
  #CFC3B5 secondary fails at 3.37:1 on smoke.
- **Other opaque fills** (track, column, placeholder, rings) stay as their
  palette draws them. The audit decides any page-specific change. Any change
  is to a fill colour or alpha, never a plate behind text.

### Mascot on glass

`needs_glass_edge(head, behind)` keeps its 3:1 rule. The edge colour becomes
the polarity's ink: INK on frost as today, CREAM at 0.55 on smoke.
`halo_strength` stays 0 on glass.

### Settings preview (`settings_controls.rs`)

The preview runs the same `glass::frame` maths over `sample_backdrop`, which
is mid-dark teal to orange. It draws whichever polarity that gives, with no
fringes. It still never captures.

## Contrast numbers (from the mockup, checked with the antislop tool)

| Pair | Ratio |
|---|---|
| Smoke notch, cream on the lightest olive under 12 % | 4.91 |
| Smoke panel, cream on a tile over the moon under 53 % | 4.53 |
| Frost notch, INK on the darkest olive under 26 % | 4.82 |
| Frost, INK on black under 51 % | 4.92 |
| Sage `glass_rgb` button with #FFFBF5 text | 7.75 |
| Sage `rgb` button with INK text (smoke) | 9.54 |

The unit tests cover the general rule (below), not these samples.

## Tests (TDD, `cargo test --locked`)

- **`glass.rs`:**
  - `need` reaches target on both polarities over a grid of extremes;
  - the floors and the cap hold;
  - the slider is a minimum;
  - the hysteresis keeps the polarity under a 0.09 gap and flips at 0.10;
  - `extremes_within` returns the darkest and lightest inside, ignoring the
    margin;
  - the grade constants are applied.
- **No fringes:** a render test asserts no pink or cyan pixel inside the
  shape over a grey backdrop.
- **Every panel page × both polarities × worst backdrops (black, white,
  mixed):** every logged glyph (`text_log`) reaches 4.5:1 for text and 3:1
  for icons against its real background. That background is the fill under
  it over the tinted worst pixel, not `worst_plate`.
- **No plates:** with plates on, a page paint fills no rect sized to a text
  run. Simplest form: `loose_plate` is gone, and `plated` only holds raised
  fills.
- **Config:** a tint of 0 is accepted and the default is 0; the blur default
  is 20. Old values of 15..80 load unchanged.

## Audit (part of done)

Done means a screenshot of each of these with Kaca on, both polarities (a
dark and a light window behind), from debug `--demo` with
`DI_NOTCH_FILL=glass`:

- every panel page;
- the small states: closed, media, lyric, notices, toast strip, Claude
  notice, pomodoro and recording compact;
- the Settings window, every tab, with the Notch card preview.

List every place where text crowds, clips or reads badly and fix it in this
pass. The Settings window itself is not glass. It is checked for the preview
and for regressions only.

## Calls made after the builder check

The owner said to proceed on my judgement, so these are my calls:

1. **Targets.** Bare glass needs 4.8:1, the same as `SMALL_TARGET`. Text on
   a raised fill over the tint needs 4.5:1. `need` for the panel is the least
   alpha that meets both. This is what gave the mockup's 53 %. On frost the
   tile only lightens what is behind INK, so its check never binds.
2. **Polarity uses the raw `need`,** before the floor and the slider. The
   final tints are:
   - `small = max(need_small, floor, slider)`;
   - `panel = max(need_panel, floor, slider)`.

   The slider raises both, as it always did.
3. **Which area decides the polarity.** It is the first glass shape on
   screen. With Bagian kaca = All, that is the small state's area. With
   PanelNotices the small state is solid, so the panel's or notice's own
   area decides when it is drawn.
4. **Page changes.** The panel tint follows the drawn panel rect. A page of
   another size is a morph, which recaptures and blends anyway, so the tint
   change rides on the morph. There is no separate hold.
5. **One-time reset.** Kaca is unreleased and the owner's saved values (tint
   80, blur 48) are test values. A config marker `glass_rev` (absent = 1)
   resets `glass_tint` to 0 and `glass_blur` to 20 once on load when it is
   below 2, then saves 2. Later edits stick.

## What is left to the builder

- Exact names, and where the polarity hysteresis state lives on `App`.
- How the demo sets a known backdrop behind the island for the audit (a
  plain window, or a `DI_GLASS_BACKDROP` debug override). Either is fine if
  it stays debug-only.
- The 0.01 step loop or a closed-form solve for `need`.
