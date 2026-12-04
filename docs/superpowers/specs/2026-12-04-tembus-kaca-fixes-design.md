# Tembus and Kaca fixes: mascot shadow, see-through panel, top lines

Date: 2026-12-04. Mockup: `docs/design/tembus-panel.html`.

## Why

The owner reported three things after v5.8.0:

1. On a see-through (Tembus) notch the mascot sits on a dark rounded box
   ("kenapa mascot ada bayangan gitu"). Screenshot: the corgi on a
   brown-grey wallpaper, a dark box behind its head and a small light
   speck below it.
2. With Tembus on, the panel and notices should be see-through too.
3. On Kaca, every shortcut tile has a white line along its top, "jelek
   banget", and many other menus show the same line.

The owner was shown the mockup and said "u atur terbaiknya gimana": the
calls below are mine.

## Terms

- **Tembus**: `NotchFill::Transparent` (EN "See-through"), the notch drawn
  at the Opasitas slider's alpha (`notch_opacity`).
- **Kaca**: `NotchFill::Glass`.

## 1. Mascot shadow on Tembus

**Cause.** `Renderer::paint_robot_at` (`src/ui/render.rs`) fills a dark
rounded box (`mascot::mascot_box`, two layers at 0.10 and 0.18 ×
`halo_strength`) behind the mascot whenever the island is see-through
(`legible > 0`). It is there on purpose, so the face reads on a light
wallpaper. Under Gradasi the same box is drawn for a coat under 3:1 on
the bottom colour.

**Change.** No box. In its place, the mascot gets a thin dark edge along
its own silhouette, the way the clock digits get a thin dark outline. The
glass edge already exists for this (`RobotPainter::set_edge`,
`glass_edge`: 1 dip, stroked under the coat). It gains an alpha:

- Tembus: black, at `GLASS_EDGE_ALPHA` (0.55) × `halo_strength`, so it
  fades out with the text shadow as the opacity rises toward 0.85.
- Gradasi, a coat under 3:1 on the bottom colour: the same black edge at
  full strength × `halo_scale` (my call: the same box, the same fix).
- Kaca: unchanged (the polarity's ink at 0.55 when the coat needs it).
- The typing cat's laptop loses its box too (my call). It has its own
  dark lid colours, so it reads without it; the builder checks it in the
  demo shot.
- Stories (`paint_story_mascot`) keep scaling the strength by their
  `halo` share, now for the edge.

**The speck below the head.** Not found in code. The builder checks it in
a `--demo` shot (`DI_NOTCH_FILL=transparent`, corgi). If Vale draws it,
fix it; if it is the wallpaper, say so.

## 2. See-through panel on Tembus

**Today.** `App::view_fill` returns 1.0 for `View::Panel`; the compact
views and the notices already follow the slider. Notices need no change.

**Change.** On Tembus the panel's fill is the slider's alpha, but never
under a floor: `max(fill_alpha, PANEL_FLOOR)`. Solid and Kaca are
unchanged (the Kaca panel is glass already).

- `PANEL_FLOOR` is 0.65 unless the audit below needs more: the lowest
  value, in 0.05 steps and at least 0.65, at which the panel's `text` and
  `secondary` colours reach 4.5:1 over a white backdrop, with the shadow
  the panel draws. A pure function in `src/ui/notch_fill.rs`
  (`panel_fill_alpha`), tested.
- **Text.** The panel text gets the same see-through shadow as the notch
  (`legibility(alpha)`; at 0.65 it is light). Chips, badges and buttons
  with a fill of their own keep switching it off (`solid_ink`).
- **Raised fills.** Tiles, buttons, segments and tracks drawn in the
  panel palette's own fill colours (`raised`, `raised_hi`, and any other
  surface-family fill the builder finds) are drawn at their alpha × the
  panel's fill alpha, so they do not become opaque plates on a
  see-through panel. Images (album art, app icons) and accent colours
  stay as they are.
- **Morph.** Unchanged rules: opening follows the morph, closing into a
  thinner fill waits for the last 30 % (`morph_fill`). The panel at 0.65
  closing into a 0.30 notch goes through the same path.
- **Settings.** No new control. If any Settings text says the panel stays
  solid on Tembus, it is updated (in `src/i18n.rs`, which another session
  is editing: merge with care).

## 3. Top line on Kaca

**Cause.** `Renderer::plate_fill` (`src/ui/render.rs`) gives every raised
fill on the glass panel a white 1 px highlight along its top edge
(`RAISED_LIGHT_SMOKE` 0.22, `RAISED_LIGHT_FROST` 0.85). It is shared, so
every page shows it: Pintasan, Kalender, Musik, Mixer, Perangkat, the
segments, the notice buttons.

**Change.** Remove the highlight and its two constants. Keep the 1 dip
hairline round the whole fill (`RAISED_EDGE_*`), which keeps tiles
visible where the glass is as light as the fill.

The builder dumps every glass page before and after
(`dump_glass_pages`, `DI_GLASS_SHOTS`) and looks for any other line
along a top edge. The track hairlines between rows (`rec_hairline`) are
row separators on every fill, not this bug, and stay.

## Approaches considered

- Mascot: (a) drop the halo with nothing in its place: the cream corgi
  vanishes on a white wallpaper; (b) a soft blurred shadow under the
  silhouette: costs a Direct2D effect per frame on the software
  renderer; (c) the thin silhouette edge, reusing the glass edge. Picked
  (c).
- Panel: (A) the slider's alpha as is (30 % default): unreadable on a
  light wallpaper; (B) the slider with a 0.65 floor; (C) a second
  Opasitas slider for the panel: more Settings for little gain. Picked
  (B).
- Top line: remove it, or make it fainter. Picked remove: the owner
  called it ugly, and the hairline already does the job.

## Non-goals

- No change to Solid, to Kaca's glass, or to the notices.
- No new Settings rows.

## Done when

- Tembus: no dark box behind any mascot; the thin edge is there and
  fades with the opacity; the mascot reads on a white backdrop.
- Tembus: the panel shows the backdrop through it at
  `max(slider, floor)`, its text reads at 4.5:1 over white, tiles are not
  opaque plates.
- Kaca: no white line along the top of any raised fill on any page
  (before and after shots compared).
- `cargo test --locked` green (except the known Z: drive test).
