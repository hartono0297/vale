# Kaca for sticky notes and countdown cards: design

Date: 2026-12-14. The owner approved this in the chat. Mockup:
`docs/design/kaca-widget.html` (option A over light, dark and busy wallpapers,
next to Krem, plus the seventh swatch).

## Intent

The owner asked for "a glass background option for the countdown widget, and
the same for sticky notes" ("biar ada theme glass"). The notch already has
Kaca ([[notch-kaca]]). The desktop widgets should get the same look: a live
blur of whatever is behind the widget, a tint that follows the backdrop, and
text that stays readable.

## Decisions the owner made

1. **Look A, "ikut latar".** The glass is light (frost, dark ink) over a light
   backdrop and dark (smoke, cream text) over a dark one, like the notch. Over
   a busy backdrop the tint gets denser until the text reads. B (always
   frost) and C (always smoke) were rejected.
2. **"Ikutin cara notch".** The glass is Windows' live blur (composition
   `HostBackdropBrush`, as in the notch's live mode). When composition is not
   available, it falls back to a snapshot blur (the notch's classic mode). A
   blurred copy of the wallpaper was offered and rejected.
3. **Kaca widgets stay in screenshots.** The notch keeps itself out of
   captures so it can measure the backdrop four times a second. The widgets
   must not do that: they stay in PrtScn, Snipping Tool, recordings and screen
   sharing. Because of that, polarity (frost or smoke) is measured only when
   something changed and may follow 1 to 2 s late. The blur itself is live.

## Goals

- A seventh paper, **Kaca**, in `sticky::Paper`, after Gelap. It is chosen per
  note and per card, wherever a paper is chosen today: the note's colour
  popover swatches, the note's right-click "Kertas" menu, and the countdown
  editor's swatches.
- A Kaca note or card shows the live blur of what is behind it, cut to the
  rounded paper shape (`paint::RADIUS`), with the notch's tint, rim and
  least-tint rules.
- Every text tone on Kaca keeps 4.5:1, and the accent keeps 3:1, against the
  measured backdrop, as on the notch (`ui/glass.rs`: `need`, `decide`,
  `glass_ink`).
- It works on both layers (desktop and "Di atas jendela" / pinned) and on
  every monitor and DPI.

## Non-goals

- No new settings rows. The notch's Kepekatan kaca and Buram do not apply to
  widgets. The tint is the least that reads; the blur is Windows' own in live
  mode and the notch's default 20 in classic mode.
- No glass on the popovers (colour popover, countdown editor, reminder
  popover, rich-text bar) or on the note list window.
- No change to the notch's Kaca.

## Anti-goals

- **Not out of captures.** A Kaca widget never keeps `WDA_EXCLUDEFROMCAPTURE`.
  It may set it on its own window only for the moment of a measuring grab and
  must restore exactly what it read, as `grab_region` does.
- **No cost when nobody uses Kaca.** With no Kaca widget shown, there is no
  composition device, no new timer and no measuring. Idle with Kaca shown has
  no repeating timer of its own; it rides the existing 1 s `TIMER_SYSTEM`
  tick ([[bata-idle-power-budget]]).
- **One device, not one per widget.** All Kaca widget windows share one
  D3D/D2D device and one `Compositor`, on the UI thread. Up to 20 notes and
  10 cards must not mean 30 devices.
- **No change to how non-Kaca notes and cards look or behave**, and no change
  to how they are presented (they keep `UpdateLayeredWindow`).

## How it works

### Paper

- `Paper::Kaca`, name "Kaca", read leniently like the others (`from_name`).
  An old Vale that reads "Kaca" falls back to its default paper. That is
  accepted.
- `Paper::ALL` grows to 7. Every user of it has to be checked:
  - the colour popover (`widgets/pop.rs`, 292 dip wide, six 24 dip swatches);
  - the countdown editor (`countdown/pop.rs`, `swatches: [Rect; 6]`);
  - the paper menu (`CMD_PAPER` 1..=7, under `CMD_PIN` 20);
  - the phone note page;
  - the note list;
  - tests that loop over every paper.
- **The Kaca swatch** is a glass disc: a light, cool gradient with a hairline,
  as in the mockup. It must read as "glass", not as a seventh colour.
- **Tones are not fixed.** `tones(Kaca, ..)` depends on the current polarity
  and the measured backdrop:
  - frost gives the pastel ink set (INK, `glass_palette`);
  - smoke gives the island's dark palette.
  - No Gelap accent strip.
  - Everything that asks "is this a dark paper?" must follow the polarity:
    `dark_paper` in `host.rs`, `styles.rs` (highlighter and text colours),
    `pop.rs`.
- **Places with no backdrop draw Kaca as a fixed tone:**
  - the note list row: frost tone (#FFFBF5 with INK);
  - the phone page: frost tone;
  - the Settings gallery preview: frost tone;
  - the swatch: the glass disc.
  These are my calls; see the end.

### Presenting (live)

- A widget window whose paper is Kaca presents through composition, the way
  the island's `ui/live.rs` does:
  - a backdrop sprite with `HostBackdropBrush` through the AlphaMask effect,
    masked to the paper shape (the rounded rect, rotated when tilted);
  - the window's pixels in a drawing surface over it.
  The shadow margin, the cat peek, tape, pin and stamps stay in the content
  pixels, outside or over the mask.
- `ui/live.rs` today makes its own device per `Live`. The widgets need a
  shared device and compositor with one tree per window. Sharing it with the
  island's own `Live` is allowed if that is simple.
- **Clicks.** A no-redirection window has no per-pixel alpha hit test. Use a
  window region from the pixel alpha, as `ui/live_mask.rs` does, so the shadow
  and empty margin stay click-through exactly as they are today.
- **Switching.** When a widget switches paper to or from Kaca, its window is
  re-created in the other mode. `WS_EX_NOREDIRECTIONBITMAP` cannot be changed
  on a live window. The note keeps its place, z-order and keyboard.
- **The device lives only while it is needed.** Create it when the first Kaca
  widget shows. Drop it when none is left.
- **Tembus pandang** (the note's 100/80/60/40 %) keeps working on Kaca: the
  root visual's opacity is the window alpha, eased as today.
- **Drag, resize, roll, tuck, stacks, tilt:** the live backdrop follows by
  itself. The mask and the region are re-sent when the shape changes.

### Polarity: measuring the backdrop

- Measuring uses the notch's maths (`glass::need`, `decide`, `FLIP_GAP`,
  floors 0.12 / 0.15, cap 0.75), per widget over its paper rect.
- **A grab** follows the notch's classic capture:
  - it briefly sets `WDA_EXCLUDEFROMCAPTURE` on the widget windows it
    measures, on the UI thread that owns them;
  - it waits one DWM frame (`DwmFlush`);
  - it grabs the rects downscaled 4× (`StretchBlt` HALFTONE);
  - it restores the affinity it read.
  Several widgets due at once share one grab per monitor. On the owner's PC a
  classic capture costs 7–14 ms, almost all of it the DWM wait.
- **Triggers, never a repeating timer:**
  - the widget is shown, or switched to Kaca;
  - a drag, resize, roll or untuck ends;
  - the wallpaper changes (`WM_SETTINGCHANGE` `SPI_SETDESKWALLPAPER`,
    slideshow included);
  - a display or DPI change;
  - on the existing 1 s tick, the set of windows above or below a Kaca widget
    changed. At most once per 2 s per widget (`glass_policy::MIN_GAP`).
- **Covered widgets.** A widget on the desktop layer that other windows cover
  is not measured: the grab would see the covering window, not its backdrop.
  It keeps its last polarity and is measured when it is uncovered (Win+D,
  windows minimised or moved away). A pinned widget is above everything and
  is always measurable.
- **Before the first measurement** a Kaca widget is smoke at the 0.75 cap, as
  the notch's `glass::unmeasured`.
- **A flip** crossfades over 180 ms (`glass_fade`). Small tint moves follow
  the notch's dead-band and easing rules. Redraw only when they say so.

### Classic fallback

- **When composition setup fails** (or `DI_FORCE_CLASSIC=1`), a Kaca widget
  stays a ULW layered window:
  - it paints an opaque snapshot backdrop under the tint: the notch's classic
    capture, 4× downscale, 3-pass box blur at 20, grade 1.5/1.0;
  - it re-captures on the same triggers as measuring above;
  - the measuring grab and the backdrop capture are the same grab.
- The backdrop is stale while what is behind changes between triggers (video,
  scrolling). That is accepted, as on the notch.

### Solid fallback

- Kaca draws as a solid paper while any of these holds (the notch's
  `glass_policy` conditions):
  - Windows transparency effects are off;
  - high contrast is on;
  - battery saver is on.
- Under the solid fallback:
  - the last polarity picks the paper: frost draws as Krem, smoke as Gelap;
  - no composition device and no grabs.
  It comes back by itself when the condition ends.

### Demos

- `--demo-widgets` gets one Kaca note.
- `--demo-countdown` gets one Kaca card.

## Tests (focused filters only)

Coding workers run only `cargo test --locked <filter>` for what they touch.

- `Paper` and `Paper::ALL`:
  - the name round trip, and the lenient read of "Kaca";
  - the menu id range stays under `CMD_PIN`;
  - the swatch layouts fit seven, in both languages, in both popovers.
- `tones` for Kaca in both polarities: 4.5:1 text and 3:1 accent over black,
  white and half-and-half backdrops on all six surfaces, like the notch's
  audits.
- The polarity follow rules: triggers, covered widgets skipped, the 2 s gap,
  and the first-measure default. Write them as pure functions.
- The affinity is restored after a grab, exactly as read.
- The solid fallback mapping (frost to Krem, smoke to Gelap).
- The phone page and the note list draw Kaca with a fixed frost tone.

## Hand checks (owner)

- Live blur behind a Kaca note on the desktop layer: wallpaper and icons, and
  Win+D.
- A pinned Kaca note over a moving window.
- Polarity following when the wallpaper changes, and a dragged note crossing
  from a light area to a dark one.
- Kaca notes and cards appear in PrtScn and Snipping Tool.
- CPU and memory with 0, 1 and 10 Kaca widgets.
- Battery saver and transparency off show the solid fallback.

## Left to the builder

- **Whether `HostBackdropBrush` works on a `HWND_BOTTOM` window owned by
  Progman.** The notch spike proved only a topmost popup. Spike this first. If
  the desktop layer gets no live backdrop, stop and report: do not silently
  switch Kaca to classic there.
- **Whether a Kaca note keeps its live backdrop while it is the active window
  with the keyboard.** Spike this first too.
- How to share the device with the island's `Live`.
- The exact shape of the shared compositor and the per-window trees.

## My calls (not asked)

- The fixed frost tone on the phone page, the note list and the gallery
  preview.
- Solid fallback: frost becomes Krem, smoke becomes Gelap.
- No new settings rows. The notch's tint and blur settings do not apply.
- Tembus pandang keeps working on Kaca.
- Popovers stay solid.
- A Kaca note or card has no drop shadow, like the notch: a dark shadow
  would show through the glass. The 1 dip rim marks its edge.
