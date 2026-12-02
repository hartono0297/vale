# Notch kaca (light glass island)

Date: 2026-12-02. Status: draft for the owner's approval.

## Intent

The owner wants the island's inside to be glass ("glassmorphism"). After seven
mockup rounds (`docs/design/notch-kaca.html`, section C "Kaca terang", version 3)
they picked **C: light glass**. The approved look is a cream-tinted, clearly
see-through pane with strong blur and boosted colour, a white rim, and text
in dark ink on frosted plates. Then they handed the "how" to me ("u atur
terbaiknya gimana").

The look in the mockup is the target. A Windows build that looks like a
grey pill, a box with round corners drawn on top, or unreadable text has
failed even if it technically blurs.

## Goals

- A third value for **Isi notch**: Solid | Tembus | **Kaca**.
- Under Kaca, the open panel and the notices are light glass. Optionally, the
  closed views are glass too ("Bagian kaca", below).
- Text stays readable on any background: 4.5:1 for text and 3:1 for marks,
  computed for the worst case (pure black behind the glass).
- Corners stay round and clean at the real scale. No square blur poking out
  anywhere (see Anti-goals).
- Zero cost at idle. No new timer or thread.

## Non-goals

- Live glass. The backdrop is a snapshot, refreshed on existing redraws. Video
  or scrolling behind the panel is followed late, and that is accepted.
- A dark glass variant (directions A and B in the mockup). Not built.
- Glass on other Vale windows: Settings, editors, lyrics card, widgets.
- Changes to Solid or Tembus.

## Anti-goals (failure even if it works)

- **Square corners.** The owner rejected three mockup rounds over this:
  - a box around the notch;
  - box-like ends left and right;
  - square blur at the bottom corners.

  Any blur, tint, rim or shadow outside the rounded shape fails.
- **Concave shoulders on glass.** Lit by glass, the notch's inward top
  "shoulders" read as box corners. Glass shapes have none. Solid keeps them.
- **Text that drops below 4.5:1** on a white window or a black wallpaper.
- **A continuous cost.** No polling timer, no capture loop, no work while
  nothing changes. See the memory note on the idle power budget.
- **Glass everywhere** (antislop R-10). Glass is the island's accent. Plates,
  buttons and rows inside it are frosted plates, not more glass layers with
  their own captures.

## Approaches considered (measured on the owner's PC, 2026-12-02)

Machine: Ryzen 5 5600X, 2560×1440. The measurements came from a throwaway C#
benchmark and are not in the repo. Per-run numbers are median, with p95 in
brackets.

1. **Own snapshot blur (chosen).** Hide the island from capture, BitBlt the
   area behind it, downscale 4×, blur on the CPU, then draw the result inside
   the island's own geometry.

   | Area (px) | Capture | Downscale + blur | Total |
   |---|---|---|---|
   | 600×300 | 6.3 ms | 0.6 ms | 6.9 ms (10.4) |
   | 900×450 | 9.7 ms | 1.5 ms | 11.2 ms (14.7) |
   | 1200×600 | 9.1 ms | 2.5 ms | 13.8 ms (22.0) |

   - Hiding with `WDA_EXCLUDEFROMCAPTURE`, then `DwmFlush`, capture and
     restore: 14.3 ms (17.1). The window leaked into the capture in 0 of 60
     runs. Most of that time is waiting for one DWM frame, not CPU work.
   - Blurring at full resolution instead costs 15–26 ms, hence the downscale.
   - Idle cost is 0.
   - Exact rounded shape, adjustable tint and blur, and the tint can adapt to
     the backdrop.
   - Not live.
2. **Accent blur** (`SetWindowCompositionAttribute`, ACCENT 3/4,
   undocumented). Live, and 0 ms in Vale (DWM does the work on the GPU,
   which was not measured).
   - **The blur fills the whole window rectangle**, square corners included.
     A rounded `SetWindowRgn` did not change that on this layered window.
     Evidence: the spike captures, sent to the owner.
   - The blur strength is fixed, so the Buram slider would be impossible.
   - The API may break with a Windows update.
   - Rejected: it hits the first anti-goal.
3. **DirectComposition with the system backdrop (Acrylic).** Live and
   documented, but it means rewriting the island renderer (`ui/render.rs`,
   ~390 KB). From the Windows docs (not tried):
   - the backdrop fills the window rectangle;
   - corners are limited to the system's small radius;
   - tint and blur are not adjustable to C's values.

   Rejected for risk and for not meeting the look.

## Behaviour

### Settings (Tampilan → Notch card)

These rows follow the existing pattern: a row stays visible and is disabled
when it does not apply, like "Opasitas" today. Strings are in Indonesian
and English.

| Row | Control | Values | Default | Enabled when |
|---|---|---|---|---|
| Isi notch | segmented | Solid, Tembus, Kaca | Solid (unchanged) | not Jadi muka (as today) |
| Opasitas | slider | as today | as today | Tembus |
| Bagian kaca | segmented | Panel & notifikasi, Semua | **Semua** | Kaca |
| Kepekatan kaca | slider, Bening ↔ Pekat | 15–80 % | **20 %** | Kaca |
| Buram | slider, Halus ↔ Kuat | 8–48 | **36** | Kaca |

- **Descriptions (copy to write in both languages):**
  - Kaca. The panel and notices become light glass. Under "Panel &
    notifikasi", the closed notch stays solid.
  - Kepekatan. It sets the panel's tint. The notch, lyric and notices set
    their own tint so text stays readable.
  - When Kaca falls back (below), the row says Kaca turns Solid by itself
    while battery saver is on or Windows transparency effects are off.
- **Defaults:**
  - "Semua" is the default because the closed glass notch is what the owner
    approved in the mockup.
  - 20 % and 36 are C v3's values.

### Config (island-owned, exported, in `merge_owned` like `notch_opacity`)

- **`notch_fill`** gains `Glass`. The existing rule that any unknown name reads
  as `Solid` means an older Vale reading a newer config falls back safely.
- **New fields:**
  - `glass_part`: `"PanelNotices"` or `"All"`, default `All`.
  - `glass_tint`: 15..=80, default 20.
  - `glass_blur`: 8..=48, default 36.
- **Reading old values:** the deserializers are lenient. A non-number reads as
  the default, and a value out of range is clamped. This matches
  `notch_opacity`.

### Which views are glass

| View | Semua | Panel & notifikasi |
|---|---|---|
| Open panel (every page) | glass | glass |
| Notices (all kinds) | glass | glass |
| Closed idle, music compact, lyric, timer, recording strips | glass | solid |
| The shrunk eyes pill (`ShapeKind::Eyes`) | solid face colour, as today | solid face colour |

- **Jadi muka.** Under Jadi muka, Kaca draws as **Solid everywhere**, the panel
  and notices included. This matches the row's own description ("Jadi muka is
  always solid"), and the fill row is disabled there, so the user could not
  switch Kaca off. A config holding Kaca and Face is therefore plain Solid,
  with no captures.
- **Gradasi.** Under Kaca, the Gradasi notch style draws as plain glass,
  because glass replaces the gradient fill. The Warna notch row stays as it is.
- **Warna dasar** (island surface) stays enabled. It colours whatever is
  still solid: the closed notch under "Panel & notifikasi", the eyes pill,
  Jadi muka, and the fallback.
- **The Settings preview** (the Notch card's live preview) draws the glass
  over a fixed built-in sample backdrop, a soft colour gradient. It uses the
  same glass painter, reacts to the tint and blur sliders, and never
  captures the screen.

### What the glass looks like (from C v3)

Values are in DIPs at 100 % and scale with DPI.

- **Body.** The blurred backdrop, with saturation ×2 and brightness ×1.12,
  under a cream tint (#F4EDE4) at the tint alpha (next section).
- **Rim:**
  - a 1 px inner white line at 0.7;
  - a soft white sheen along the inside bottom edge;
  - a faint pink fringe on the inner left and cyan on the inner right
    (C v3: `inset 3px 0 4px -3px rgba(255,150,190,.55)` and the cyan twin).
- **Top edge.** The rim fades out toward the top edge, so the island still
  "hangs" from the screen edge with no line along the top.
- **No drop shadow outside the shape** (decided 2026-12-02, a change from C v3).
  On this layered window, every pixel above alpha 0 takes the pointer. The
  drag halo only exists while the button is down (`app.rs:5355`), so a shadow
  would be a new 20–40 DIP strip below the panel that blocks clicks on the
  windows under it. Depth comes from the rim and the bottom sheen instead.
- **Shape.** No concave shoulders. During a morph between solid (with
  shoulders) and glass, the shoulders shrink to 0 with the fill blend.
- **Pill style** (`PILL_TOP`, all four corners rounded) is supported. The rim
  runs all the way round, with no top fade, because the pill does not hang
  from the edge.
- **Corners.** Every layer (body, tint, rim, shadow) is clipped by the same
  anti-aliased rounded geometry. Nothing is drawn as a rectangle and then
  masked.

### Tint and readability

- **Small states** (closed views, lyric, notices). There is no plate: text sits
  on the glass, so the tint has to carry the contrast. The tint is
  `max(glass_tint, adaptive)`:
  - **Adaptive** is the smallest alpha from 0.25 upward, in steps of 0.05,
    for which INK #17120F reaches at least 4.8:1 against the cream tint over
    the **darkest** pixel of the blurred backdrop inside the shape.
  - It is capped at 0.55, which gives 4.9:1 over pure black (from the mockup
    math). It is computed once per capture.
- **Panel.** The tint is `glass_tint` and does not adapt, so the panel stays
  glassy.
  - Every text and icon in a glass panel sits on a **frosted plate**: #FFFBF5
    (C v3's plate colour) at **0.72**, with a 1 px top highlight of white at
    0.8. The plate is not blurred again: the glass under it already is.
  - Rows, cards, buttons, chips and the song info, which already have a
    raised fill, become the plate.
  - Loose text (a page title, captions between rows) gets a text-sized plate:
    padding about 6×2 DIP and radius 6.
  - Worst case over black, computed (builder check, 2026-12-02):

    | Panel tint | Ink | Caption #4A4038 | Accent #80301A |
    |---|---|---|---|
    | 15 % (slider minimum) | 10.1:1 | 5.5:1 | 4.85:1 |
    | 20 % (default) | 10.5:1 | 5.7:1 | 5.0:1 |

    A cream #F4EDE4 plate at 0.70 fails the accent (4.2–4.3:1). That is why
    the plate is whiter and denser.
- **Light island palette** for glass, a new `Palette` value:
  - text INK #17120F, secondary #4A4038;
  - the accent is the accent's dark shade holding 4.5:1 on the worst-case
    plate (Terracotta → #80301A);
  - `on_accent` is cream;
  - status colours are darkened until they hold 3:1 as marks.

  Tests assert these ratios for every accent.
- **Mascots** keep their colours. No edge for pale coats exists today: the
  Black cat's rim is the only one, and the pale-head halo
  (`notch_colour::needs_halo`) is dark and made for dark fills. On glass, pale
  heads (for example the corgi's Krem, a white cat) get a new thin dark edge
  that holds 3:1 against the light tint. Its exact form is the builder's call:
  a new rim, or the halo reused.

### Backdrop capture

- **When.** The capture never runs on a timer of its own, and **never because
  of an ordinary redraw**: blink, typing paws, EQ ticks and the clock do not
  count, so an idle glass notch captures nothing. A capture runs only on a
  real change behind or in the island:
  1. When a morph starts toward a glass shape. The capture covers the
     target shape's bounds.
  2. When the existing 1 s `TIMER_SYSTEM` tick sees, while glass is showing,
     that **what is under the island changed**. The tick runs a cheap check
     (microseconds, no capture): the foreground window, or the top-level
     window under a few sample points of the island's rect, or that window's
     rect differs from the last capture's. At most one capture per 2 s.
  3. On `WM_DISPLAYCHANGE` / `WM_DPICHANGED`.
  4. When "Di belakang jendela" raises the island.
- **Accepted:**
  - Content that changes inside the same window, such as a video playing or
    scrolling behind the panel, stays stale until one of the triggers fires.
    See Non-goals.
  - Each capture hides the island from third-party recorders (OBS, a Teams
    share) for about one frame. Captures only happen on real changes, so
    that is rare. During Vale's own screen recording the island is already
    excluded, so nothing toggles.
- **How:**
  - Set `WDA_EXCLUDEFROMCAPTURE` on the island, unless it is already set:
    screen recording sets it, and then it stays.
  - `DwmFlush`, then BitBlt the target rect plus a blur margin, clipped to
    the island's monitor, in physical pixels.
  - Restore the affinity it had.
  - Downscale 4×, then a 3-pass box blur sized from `glass_blur`, then
    saturate and brighten.
  - Keep only the small blurred image, about 100 KB for a panel.
  - Drop it once nothing glass is showing.
- **Results:**
  - The island stays in the user's screenshots and recordings. It is hidden
    from capture for about 15 ms per refresh.
  - The first frame of a morph into glass can be one frame late, because the
    capture blocks the UI thread for about 15 ms. Accepted.
  - The idle budget holds: a closed glass notch with nothing changing
    captures nothing. The dirty-rect path treats a new backdrop as a Full
    redraw.

### Fallback to Solid

Kaca draws as Solid, without changing the saved setting, while any of these
holds:

- Windows transparency effects are off (`HKCU\...\Themes\Personalize`
  `EnableTransparency = 0`);
- battery saver is on;
- high contrast is on;
- the last capture failed.

How each one is re-checked:

- Transparency and high contrast: on `WM_SETTINGCHANGE` (`app.rs:11087`).
- Battery saver: a new `RegisterPowerSettingNotification` for
  `GUID_POWER_SAVING_STATUS`, which delivers a `WM_POWERBROADCAST` with no
  timer. It follows the existing `GUID_CONSOLE_DISPLAY_STATE` registration
  (`app.rs:812`). Today energy saver is only polled every 30 s
  (`TIMER_BATTERY`), and that is too slow here.
- A failed capture is retried on the next trigger.

### Code facts the builder check found (to handle in the plan)

- `config.rs:3148-3151` tests that `"Glass"` reads as Solid. Rewrite it.
- `notch_fill.rs:4-5` and `app.rs:4876-4880` hard-code "the panel is always
  solid". Kaca changes that, and Tembus keeps it.

### Demo

`--demo` can show the glass scenes over whatever is on screen. A way to force
Kaca in demo, such as an env var like the other demo overrides, is the
builder's call.

## Constraints

- Rust 2024, Windows 11 x64, `cargo test --locked`. Never run `cargo fmt`.
- No new timers or threads (the idle power budget).
- Draw through the existing D2D/WIC path and `UpdateLayeredWindow`. No
  renderer rewrite.
- Pure logic goes in pure functions with unit tests, as `notch_fill.rs` and
  `notch_colour.rs` do today: the tint pick, the contrast, the blur maths, the
  refresh rule, the fallback rule and the config parsing.

## Left to the builder

- Module names and where the capture lives. Reusing `capture/win.rs` helpers
  is fine.
- How the blurred image reaches D2D (a bitmap brush on the island geometry, or
  similar), as long as the corners anti-alias with the shape.
- The exact plate mapping per panel page, following the rule "every glyph
  and icon in a glass panel sits on a plate".
- The 2 s minimum between captures (1–3 s is fine), the exact sample points
  of the "what is under the island" check, and the blur radius mapping from
  `glass_blur`.
- How the shoulders shrink during a morph.

## Done means

- `cargo test --locked` is green on main.
- **Live check by the agent:**
  - every panel page, a notice, the closed notch and the lyric on Kaca;
  - over a light window, a dark wallpaper and a colourful wallpaper;
  - corners magnified at real scale, with no square anywhere;
  - text readable;
  - Task Manager shows no CPU while idle with the glass notch;
  - PrtSc still shows the island.
- **Owner hand checks:** looks like the mockup on their screens, battery saver
  fallback on a laptop, and Windows transparency off.
