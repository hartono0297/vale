---
tags: [feature, widgets, countdown, rendering, capture, decision, gotcha]
date: 2026-12-14
---

# Kaca paper for sticky notes and countdown cards

The owner asked for a glass background for the countdown cards and the sticky
notes. `Paper::Kaca` is the seventh paper, after Gelap, chosen wherever a paper
is chosen (colour popover, "Kertas" menu, countdown editor). Spec
`docs/superpowers/specs/2026-12-14-kaca-widget-design.md`, plan
`docs/superpowers/plans/2026-12-14-kaca-widget.md`, mockup
`docs/design/kaca-widget.html`. It reuses the notch's maths
([[notch-kaca]]) and lives in `widgets/kaca.rs` (pure look and tones),
`widgets/kaca_desk.rs` (measuring, one per host) and `widgets/kaca_live.rs`
(shared device, presenter, mask).

## Decisions the owner made

- **Look A, "ikut latar":** frost with dark ink over a light backdrop, smoke
  with cream text over a dark one, the tint the least that reads. Always-frost
  and always-smoke were rejected.
- **"Ikutin cara notch":** the blur is Windows' live `HostBackdropBrush`. The
  snapshot blur (the notch's classic mode) is the fallback.
- **Kaca widgets stay in screenshots and recordings.** Unlike the notch, they
  are never kept out of captures. So polarity is measured only on triggers,
  and may follow 1 to 2 s late. The blur itself is live.

## How it works (the parts the code does not say)

- **Presenting.** A Kaca window is made with `WS_EX_NOREDIRECTIONBITMAP` and
  presents through composition. That style cannot change on a live window, so
  switching paper to or from Kaca destroys and re-creates the window
  (`kaca_swap` on `WM_KACA`). It keeps the rect, layer, pin, lift, stack, tuck,
  keyboard, selection and pending style. The colour popover reopens on the new
  window; the reminder popover closes.
- **One device.** `ui/live.rs` was split into a shareable `LiveDevice`. Every
  Kaca window shares it through a thread-local `Weak`, so it goes with the last
  Presenter. A hidden or away (fullscreen) Kaca window drops its Presenter too.
  The island keeps its own device through `Live::new`. Memory of the debug demo:
  21.3 MB with no Kaca widget, 35.4 MB with one and 38.3 MB with three.
- **Device loss.** `SetRenderingDevice` on a shared device wipes every drawing
  surface, not only the one that noticed. After a newer device generation, the
  window that recovered posts `WM_KACA_REDRAW` (`WM_APP + 40`) to every other
  live window.
- **Measuring.** Triggers: shown or switched to Kaca, the end of a drag,
  resize, roll or untuck, settings, display change, battery saver, and on the
  existing 1 s `TIMER_SYSTEM` tick a changed signature of the windows above
  **or below** the paper (below as well, or a pinned note never follows what
  moves under it). There is one z-order walk per tick per host, shared by every
  widget, and a gap of at least 2 s (`MIN_GAP`).
  - A covered widget is never grabbed, but it is marked pending, so it is
    measured once when uncovered.
  - A failed grab retries once, then waits for a real trigger.
  - There is one grab per monitor, and it hides only the Kaca windows.
- **What counts as covering.**
  - The island's own window never counts (it is mostly transparent).
  - Click-through layered overlays (`WS_EX_LAYERED | WS_EX_TRANSPARENT`, such
    as GPU and game overlays) do not count.
  - A Vale note or card counts only by its paper, through a per-hwnd paper
    inset (`set_inset`). Without it, a snapped neighbour's transparent shadow
    margin covered the Kaca note forever.
- **The island surface.** The desk keeps each widget's measured extremes, so a
  change of the island surface re-runs the look without a grab (`set_smoke`).
- **Contrast.**
  - Before the first measure, smoke is judged over white and frost over black,
    so the tones read on any backdrop.
  - The ruling starts at the pastel or Gelap alpha and is weakened in 0.01
    steps until the ink keeps 4.5:1 on it. Garis, Kotak and Titik are often
    fainter on Kaca (about 0.03 to 0.06).
  - The secondary and done tones, the accent and the rich-text colours
    (`kaca::text_rgb`) are pulled toward the ink until they read on both the
    fill and the ruling.
- **Painting.** There is no drop shadow. The tint and the 1 dip rim come from
  `GlassFill`, never from `Tones.fill` (that is only the colour the text was
  judged on).
  - Stack peek edges are cut to outside the glass paper.
  - A tucked tab is glass too.
  - The classic backdrop bitmap cache is keyed by render target and
    generation (one process-wide counter, LRU of 8).
- **Fallbacks.**
  - Classic: when composition fails, or with `DI_FORCE_CLASSIC=1`, read once.
  - Solid: with transparency effects off, high contrast or battery saver,
    frost draws as Krem and smoke as Gelap.
- **Fixed frost tone** (0xFFFBF5 with the pastel ink) where there is no
  backdrop: the note list, the phone page, stack peek edges, the gallery
  preview. The swatch is a glass disc (`art::draw_kaca_swatch`).

## Spike result

`HostBackdropBrush` shows the live blur on a Progman-owned `HWND_BOTTOM` window
(the desktop layer), and keeps it while that window is active with the
keyboard. The owner saw it too. The spike branch was never merged. On its
first run, after such a window took the foreground following Win+D, a second
Win+D left 3 windows minimised; on a second run it restored them all, so this
is not reliable either way.

## Gotcha

In the tests, the first top-level window a thread made did not become topmost
with `SetWindowPos(HWND_TOPMOST)` (it returned Ok). This was observed on this
PC, not a documented rule. The test makes a throwaway window first. In the app
the island is always made first.

## Known and accepted

- The far backdrop extreme is picked by raw luminance (inherited from the
  notch). About 0.6 % of random chromatic pairs miss 4.5:1 there.
- A burst of `WM_SETTINGCHANGE` re-measures with no gap.
- The island's opaque expanded panel can be read into a measure.
- A desktop-layer swap lands under the other desktop notes.
- `live_failed` never resets until restart.
- A failed affinity restore in `with_hidden` is ignored (inherited).

## Open

- Shipped in 5.10.0 (2026-12-14) with its What's new points. No new file, so
  the privacy page did not change for it.
- Owner hand checks:
  - the live blur on the desktop and with Win+D;
  - a pinned note over a moving window;
  - the wallpaper change, and dragging across light and dark;
  - the 180 ms flip fade;
  - coloured text over a mid-grey wallpaper;
  - Krem → Kaca → Krem → Kaca while typing, tucked, stacked and pinned;
  - picking Kaca while editing a lifted note keeps the lift;
  - PrtScn, Snipping Tool and a Vale recording show Kaca widgets, and none
    stays out of captures afterwards;
  - transparency off, high contrast and battery saver;
  - a second monitor at another DPI, left of or above the primary;
  - CPU and memory with 0, 1 and 10 Kaca widgets, and a GPU overlay running;
  - a one-frame flash on a swap.
