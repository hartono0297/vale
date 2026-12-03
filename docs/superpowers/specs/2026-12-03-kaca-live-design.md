# Kaca live: the glass follows the screen behind it at once

## Why

The owner, about Kaca after "Kaca bening" shipped: the transparency lags.
It "follows the background with a delay". Kaca is a snapshot: the island
photographs the screen behind it on a morph, on a window change under it
(checked once a second, at most every 2 s), or on a display change. Content
that changes inside the same window (scrolling, video, a wallpaper slideshow)
is never picked up until the notch moves. The owner asked whether it can be
truly translucent and seamless, and chose the spike. After the spike passed,
they said "Ya, lanjut", then "u atur ja terbaiknya gimana" (decide the best
way yourself) and left. Every call below that is not quoted is mine.

## The spike (2026-12-03, throwaway)

A separate program (`scratchpad/glass-spike`) showed:

- **Live blur.** A top-most, never-activated popup gets live blur from a
  `Windows.UI.Composition` `HostBackdropBrush` on a `DesktopWindowTarget`,
  with `DWMWA_USE_HOSTBACKDROPBRUSH` (17) set on the window. A window behind
  it changed colour and showed through within 120 ms. Moving it dragged the
  blur along live.
- **It stays on.** The blur stays on while another window is active.
- **Smooth shape.** A geometric clip gives smooth, anti-aliased rounded
  corners. A morph between pill and panel stays smooth.
- **Direct2D text.** Text drawn with Direct2D into a
  `CompositionDrawingSurface` shows on top of the blur.
- **CPU.** 0.02% of the CPU while morphing every frame; 0.18% with
  `SetWindowRgn` per frame.
- **Region.** `SetWindowRgn` makes the parts outside the region click
  through, and it also clips what is drawn (binary, no anti-aliasing).
- **Layered still works.** `WS_EX_LAYERED` +
  `SetLayeredWindowAttributes(255, LWA_ALPHA)` on that window still renders
  the composition content. Adding `WS_EX_TRANSPARENT` makes the whole window
  click through.
- **Fixed blur.** The blur strength is Windows' own (strong, like Start) and
  cannot be tuned.

## Goals

1. **Live.** When Kaca shows and Windows allows transparency, the glass shows
   the screen behind it live: every change behind the island shows within a
   frame or two, with no capture.
2. **Unchanged otherwise.** Everything else about the island stays as it is:
   - the pixels it draws (text, icons, tint, rim, sheen, the polarity rules);
   - its shape and corners;
   - its animation;
   - where clicks land (every drawn pixel takes clicks, nothing else does);
   - click-through during play;
   - "Di belakang jendela";
   - DPI and monitor moves;
   - being left out of Vale's own captures.
3. **Polarity.** Smoke or frost still follows the backdrop as today. It is
   still measured from a snapshot, so it may lag 1–3 s; the glass itself does
   not.

## Non-goals

- Live polarity (it needs pixels Windows does not hand out).
- Changing other Vale windows (cards, popovers, Settings, Studio).
- Tuning Windows' blur strength.

## Anti-goals (a failure even if it works)

- Any frame where the island is invisible, flickers, or shows a hard jagged
  edge where it was smooth before.
- Clicks landing on empty space around the notch, or falling through drawn
  pixels.
- Vale failing to start, or showing nothing, on a machine where composition
  is unavailable.
- CPU at idle above today's (0).

## Approaches

1. **One window, new presentation (chosen).** The island window keeps
   `WS_EX_LAYERED` but uses `SetLayeredWindowAttributes(255)` instead of
   `UpdateLayeredWindow`, gets `WS_EX_NOREDIRECTIONBITMAP`, and hosts a
   composition tree:
   - **root:** opacity = the frame's opacity;
   - **backdrop:** a sprite whose brush is a `CompositionMaskBrush`
     (source = `HostBackdropBrush`, mask = a surface brush on a mask surface).
     It shows only where glass shows;
   - **content:** a sprite over the backdrop whose brush is a surface brush
     on a `CompositionDrawingSurface`. The renderer's finished pixels are
     uploaded into it, dirty rect only when the plan is dirty.

   The pixel pipeline (Direct2D on a WIC bitmap, then a DIB) is untouched.
   Only `present` changes. Hit testing moves from ULW's per-pixel alpha to a
   window region built from the same alpha. Click-through keeps using
   `WS_EX_TRANSPARENT`, which still works because the window stays layered.
   - **Pros:** pixel-exact sync between glass and content (one commit); one
     window, so z-order, "Di belakang jendela" and capture exclusion are
     unchanged.
   - **Cons:** the present path, hit testing and device-loss handling are new.
2. **A second glass window under the island.** The ULW island stays as it is.
   A composition-only window, owned by it and placed under it, shows the live
   blur clipped to the shape.
   - **Pros:** smallest change.
   - **Cons:** two windows commit separately, so the glass edge can trail the
     notch by a frame during a morph (a visible ghost edge, which is an
     anti-goal). Two windows to keep in z-order, on the same monitor and
     DPI, and out of captures.
3. **Accent blur (`SetWindowCompositionAttribute`).** Spiked earlier and
   rejected: square corners.

## Design

### Two modes, chosen at window creation

`IslandWindow::create` tries live mode first:

- create the window with `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW |
  WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP`;
- `SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA)`;
- `DWMWA_USE_HOSTBACKDROPBRUSH = TRUE`;
- build the composition tree.

If any step fails, it destroys that window and creates today's layered ULW
window: **classic mode**. In classic mode everything behaves exactly as it
does today, including the snapshot-painted glass. The mode is fixed for the
window's life and logged once (`vale: island presents with composition` /
`... classic (reason)`).

### Live mode, presenting

The compositor needs a `DispatcherQueue` on the UI thread
(`CreateDispatcherQueueController`, `DQTYPE_THREAD_CURRENT`, `DQTAT_COM_NONE`),
created once before the window. Vale's normal message loop pumps it.

**A Direct3D 11 device** (BGRA support, hardware, falling back to WARP) gives
an `ID2D1Device` for the `CompositionGraphicsDevice`. On `BeginDraw` failing
with device removed, rebuild the D3D/D2D device and call
`ICompositionGraphicsDeviceInterop::SetRenderingDevice`. Then redraw in full.

**The content surface** is the window's pixel size. It is resized
(`CompositionDrawingSurface::Resize`) when the window size changes (tall CLI
panel). For each presented frame:

1. Copy the dirty rows (all rows for a full plan) from the DIB the renderer
   already fills into a persistent `ID2D1Bitmap1` on the composition device
   (`CopyFromMemory` with the dirty rect).
2. `BeginDraw` the surface with that rect, clear it to transparent, draw the
   bitmap at that rect, `EndDraw`.

The surface keeps the pixels outside the rect, as ULW kept them.

**Opacity.** Root visual opacity = the frame's opacity, where ULW used
`SourceConstantAlpha`. Opacity 0 also empties the region, so the window is
invisible and click-through, as now.

**Window size and position** are applied with `SetWindowPos` (ULW used to do
it), only when they change.

### Live mode, the glass

`Frame.glass` and `GlassFrame` stay as they are. In live mode, `paint_glass`
skips the opaque backdrop layer. That area stays transparent in the content
bitmap. The solid at `1 - share`, the tint, the rim and the sheen paint over
it exactly as today, now composited by DWM over the live backdrop sprite. The
maths is the same as painting them over the snapshot.

**The mask.** It is painted with the same Direct2D geometry `paint_glass`
fills the backdrop with, in white on transparent, so its anti-aliased edge
matches the content's edge pixel for pixel. It goes into the mask surface
only when that geometry (or the scale or window size) changes, and to empty
when no glass shows. With no glass, the backdrop sprite is hidden
(`IsVisible = false`).

**The snapshot stays, for measuring only.** `capture_backdrop` and its
triggers stay. The snapshot still feeds `sync_glass_extremes`: polarity, tint
need, `glass_ink` and the worst pixels. In live mode it is never painted. The
renderer is told the mode, so a backdrop it holds is used for measuring only.

**Its blur.** In live mode the snapshot is blurred at a fixed radius close to
Windows' blur (my call: the current default, 20), so the measured extremes
resemble what shows. The Buram setting has no visible effect in live mode, so
Settings hides the Buram row while the island presents live. A non-working
control is worse than none. It shows again in classic mode. The config value
is kept.

**Fallbacks are as today.** When the backdrop cannot show, the island draws
Solid with the existing reasons (`glass_policy::Env::fallback()`):
transparency effects off, high contrast, battery saver, capture failed. That
includes the case where Windows would grey the host backdrop. In live mode a
failed snapshot no longer blocks the glass. It only freezes polarity at its
last value, or smoke if there was none. The glass still shows live.

### Live mode, hit testing

**The alpha rule.** ULW let clicks through wherever a pixel's alpha is 0.
Live mode keeps that rule with a window region:

- **The region.** It is the union of horizontal runs of pixels with
  alpha > 0, built from the DIB after each presented frame, grown by 1 px
  (sideways and down a row).
- **Union with the last frame.** It is also unioned with the previous frame's
  region, so a region applied a frame before the composition commit lands
  never clips a growing shape.
- **Applied only on change.** `SetWindowRgn` runs only when the runs differ
  from the last ones applied.
- **Cost.** The runs are rebuilt only for the rows a presented frame touched
  (dirty plan) or all rows (full plan). This is cheap enough that idle stays
  at 0 work (no frames, no region).

**Why grow and union.** The region also clips drawing, and it is binary.
Growing it by 1 px keeps anti-aliased edge pixels inside it. The union with
the last frame covers a one-frame lag during morphs.

**What is lost.** Clicks within about 1 px of a drawn edge, or on the last
frame's area during a morph, land on the island. That is invisible in use.

**Unchanged.** Click-through (`set_click_through`, `WS_EX_TRANSPARENT`)
behaves the same: the window stays layered, and the spike showed
`WS_EX_TRANSPARENT` click-through works there.

### What else must keep working (the builder verifies each)

- **"Di belakang jendela".** `HWND_BOTTOM` and `raise` are plain
  `SetWindowPos`; they work on any window.
- **Captures.** `WDA_EXCLUDEFROMCAPTURE` toggling around `grab_region` and
  screen recording's exclusion work for any top-level window. The capture of
  the backdrop must not see the island's own composition content.
- **DPI, display and monitor changes.** On these, the surface size, the
  region and the mask are rebuilt and the next frame is full.
- **Debug modes.** `--demo` and the other debug modes present through the
  same `Renderer::draw` path. Debug sheets that draw full-window pictures use
  the same present path.

## Constraints

- Windows 11 x64 only (the project's floor), Rust 2024, `windows` 0.62 with
  the needed features added (`UI_Composition`, `UI_Composition_Desktop`,
  `System`, `Graphics_DirectX`, `Win32_System_WinRT`,
  `Win32_System_WinRT_Composition`, `Win32_Graphics_Direct3D`,
  `Win32_Graphics_Direct3D11`, `Foundation_Numerics` or `windows-numerics`).
- `cargo test --locked` green.
- No new crates beyond `windows` features.

## Tests

The composition calls themselves cannot be unit-tested headless. Every
decision around them is a pure function with tests:

- the alpha runs from BGRA rows, plus grow and union;
- the region-changed check;
- the dirty-rows-to-update-rect mapping;
- the mode decision and its log line;
- `paint_glass` skipping the backdrop layer in live mode, which a pixel test
  shows: the backdrop area has alpha = the solid + tint coverage, not 1;
- the mask painting the same geometry;
- the Settings Buram row hidden only in live mode;
- the snapshot measuring at the fixed blur in live mode.

The owner's eye checks the rest (listed in the memory note).

## Left to the builder

- Module layout (a new `ui/compose.rs` or similar for the composition tree
  and device).
- Exact error handling inside setup, as long as any failure means classic
  mode.
- How the persistent upload bitmap is sized and recreated.

## Calls made after the builder check

The owner left the decisions to me ("u atur ja terbaiknya gimana"). These are
my calls. Each says what it costs if it is wrong.

### 1. Stale polarity over live glass

**Problem.** With live glass, the text colours can go stale over content that
changes inside the same window, such as a page scrolled from dark to white.

**Call.** In live mode, the glass tick also captures every `MIN_GAP` (2 s)
while glass shows, is settled, is shown and not away, even when nothing under
the island changed. So polarity and tint catch up within about 3 s. In
classic mode the tick stays as it is.

**Cost if wrong:** one small capture every 2 s while Kaca is visible. That is
about 7–14 ms of waiting on the UI thread, almost no CPU, and only while
settled. The anti-goal "idle CPU above today's" is read as "no frames and no
work while nothing shows". Kaca at rest now does this small periodic
capture, which is accepted as the price of readable text.

### 2. Composition lost at runtime

**Call.** Vale does not switch to classic at runtime: that would need a new
window.

- **Device removed.** `BeginDraw` failing with device removed rebuilds the
  D3D/D2D device, calls `SetRenderingDevice`, and redraws in full.
- **Any other failure.** Any other error while presenting drops the
  composition tree and rebuilds it on the same window: the target, visuals
  and surfaces, with the old target dropped first. Then it redraws in full.
- **Retries.** If the rebuild fails, the next frame tries again, at most
  once a second, logging the first failure.

**Cost if wrong:** in that rare case (DWM gone for a while) the island is
invisible until a rebuild succeeds.

### 3. Saturation

**Call.** The live glass is Windows' own blur without the 1.5× saturation
boost. No effect brush is written.

In live mode the measuring snapshot is graded at saturation 1.0 and blurred
at the fixed radius (`GLASS_BLUR_DEFAULT`, 20), so the measured extremes
resemble what shows.

**Cost if wrong:** the glass is a little less colourful than the snapshot
glass was.

### 4. Corrections to the text above

**Where the backdrop is painted.** It is painted by `paint_backdrop`, called
from `paint_island_inner` with the geometry from `glass_island`, not by
`paint_glass`. The live-mode skip and the mask belong there. The mask is
filled with that same `glass_island` geometry.

**A failed snapshot does not block the glass in live mode.** In live mode:

- `capture_failed` does not make `Env::fallback()` true;
- `Renderer::glass_of`, `island_fill_at` and the dirty signature do not
  require a backdrop;
- with no snapshot measured yet, the glass is smoke at `TINT_CAP` (0.75), the
  safe choice over any backdrop;
- Settings shows no capture-failed reason.

In classic mode all of this stays as today.

### 5. The region after a shrink

**Problem.** The union with the last frame's region would linger at rest.

**Call.** When the applied region is wider than the current frame's own
region, a one-shot timer (32 ms) applies the current frame's region alone.
The timer is cancelled by the next present.

**Cost if wrong:** none visible. For 32 ms after the last frame of a shrink,
a click just outside the new edge still lands on the island.

### 6. Feature list

`Graphics_DirectX`, `Win32_System_WinRT`, `Win32_Graphics_Direct3D`,
`Win32_Graphics_Direct3D11` and `windows-numerics` are already in
`Cargo.toml`. Only the missing features are added.
