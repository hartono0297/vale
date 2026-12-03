# Kaca seamless: text and tint follow the backdrop at once, smoothly

## Why

After Kaca live shipped, the owner tested it and said:

> "masih ada delay, ketika berubah warna gelap ke terang, apa lagi untuk
> text nya, dari gelap ke terang ataupun terang ke gelap. bisa ga dibikin
> lebih seemless"

The glass is live. The delay is in the **tint strength and polarity**, that
is, smoke with cream text or frost with dark text. These are measured from a
snapshot taken every 2 s (5 s on the panel), and they switch in one frame
when they change.

The owner was offered a choice:

- hiding the island from all screen captures while Kaca shows, which allows
  measuring 4–5 times a second off the UI thread;
- keeping it visible in captures, with about 1 s of lag.

They chose **"Sembunyikan"** (hide).

## Goals

1. **Fast.** While live glass shows, the backdrop under the island is
   measured about every 250 ms. Polarity and tint follow a change behind the
   island within about 0.3 s, plus the fade.
2. **Smooth.** Changes are never a hard cut:
   - A **polarity flip** (smoke ↔ frost) crossfades the whole island content
     (tint, text, icons, fills) over 180 ms, eased.
   - A **change of tint strength** within one polarity eases toward its new
     value over about 180 ms.
3. **Hidden from captures.** While live glass shows, the island window keeps
   `WDA_EXCLUDEFROMCAPTURE`, so it does not appear in screenshots or
   recordings (Snipping Tool, PrtScn, OBS, screen sharing). When glass stops
   showing, it shows in captures again. This covers Kaca off, classic mode, a
   fallback to Solid, Jadi muka, and the part set to panel-only while the
   island is closed.
4. **No hitch.** Measuring never stalls the UI thread by a DWM frame. No
   `DwmFlush` happens per measurement, except once when the exclusion had to
   be (re)applied.

## Non-goals

- Per-pixel adaptive text (GPU blend effects). That needs text split from
  the content layer, which is a renderer rewrite.
- Changing classic mode. It stays exactly as today.

## Anti-goals

- **Flicker:** polarity flapping when the backdrop sits near the threshold.
  The 0.10 hysteresis stays, and a flip also needs 400 ms since the last
  flip.
- **Mid-transition text that cannot be read for longer than the fade.**
- **Idle CPU** with the panel open or the notch closed more than about twice
  classic's (measured 47–78 ms per 10 s).
- **A morph** that flips polarity mid-way. Decisions wait until the island is
  settled, as today.

## Design (my calls, the owner chose the capture trade-off)

### Exclusion

In live mode, while `glass_wanted && shown && !fallback`, the app makes sure
the island's display affinity is `WDA_EXCLUDEFROMCAPTURE`.

- **Each measure tick checks it.** One `GetWindowDisplayAffinity` call. If
  it is not set, the tick sets it and does one `DwmFlush` before that
  measurement.
- **Vale's screen recording.** The Excluder skips windows that already have
  an affinity, and it may put `WDA_NONE` back when a recording that started
  first ends. The per-tick check re-asserts the exclusion.
- **When glass stops showing**, the app restores `WDA_NONE`, unless Vale's
  own screen recording is running. In that case the Excluder owns the
  affinity and the app leaves it alone. The recording state is known in
  `app.rs`.

### Measuring

- **The timer.** A repeating 250 ms timer, `TIMER_GLASS_MEASURE`, runs while
  live glass shows, the island is in front, and the screen is not away.
- **The grab.** A grab that assumes the exclusion is already set (no affinity
  toggle and no flush), then the measuring grade. This replaces the periodic
  2 s / 5 s tick in live mode.
- **The other capture triggers stay as they are:** morph, missing, display,
  raise, and windows under the island changing.
- **Cost.** It must stay cheap. Shrink the capture early, for example with a
  `StretchBlt` (HALFTONE) to 1/4 or 1/8 before the blur, or take the
  extremes from a smaller blur, as long as the extremes stay close to the
  current grade's.
  - Budget: under 2 ms of UI-thread time per tick for the panel area at
    scale 1.25.
  - The builder measures it and may move the grab to a worker thread if the
    budget cannot be met on the UI thread. A worker owns no UI state; it
    posts the extremes back.

### Deciding

- **When.** Each new measurement while the island is settled re-decides
  polarity (`decide`, `FLIP_GAP` 0.10), plus a minimum dwell of 400 ms
  between flips.
- **Which area.** Over the small state's area when closed, and over the
  panel's area while the panel is settled open. Today the panel keeps the
  polarity it opened with; it now follows its own backdrop once settled.
- **The tint need** is recomputed from each measurement.

### Smoothing

**Polarity flip.**

- The frame carries a fade: the old `GlassFrame`, the new one, and
  `t ∈ [0,1]` over 180 ms with ease-out.
- The renderer paints the island twice, once per `GlassFrame`, into two
  buffers, and blends the premultiplied pixels by `t`. During the fade
  every frame is Full. The window region and glass mask come from the blended
  pixels as usual.
- A new flip during a fade starts from the current blend. The simplest
  correct handling: treat the currently shown frame (old at `1-t`) as
  "old", or snap the fade to its end before starting the next one. The
  builder picks one and says which.

**Tint strength.** The tints used to paint (`tint`, `panel_tint`) move toward
the measured targets with exponential easing, a time constant of about
60 ms (about 180 ms to 95%). The app keeps redrawing while they differ by
more than 0.005.

**Animation frames** are drawn by the existing animation tick. No new
always-on timer is added: frames run only during a fade or easing.

### Settings

The Kaca fill description gains a short note in Indonesian and English that
while Kaca is on, the notch is hidden from screenshots and screen recordings.
The text is plain and short, run through the antislop copy rules.

## Tests

Pure and unit-tested:

- the fade timing and easing function;
- the blend of two premultiplied buffers;
- the tint easing step;
- the measure cadence gate;
- the dwell gate;
- the affinity decision (set, restore, leave alone during recording).

A renderer test checks that a fade at `t = 0` equals the old frame's pixels,
that `t = 1` equals the new one's, and that `t = 0.5` lies between them.

Live check on the owner's PC:

- scroll a page from dark to light behind the closed notch and behind the
  open panel; the text follows within about half a second, with a fade;
- PrtScn and the Snipping Tool do not show the notch while Kaca shows, and
  show it with Kaca off;
- idle CPU is within the budget.

## Left to the builder

The thread for the grab, the exact downscale, and the fade data structure.
