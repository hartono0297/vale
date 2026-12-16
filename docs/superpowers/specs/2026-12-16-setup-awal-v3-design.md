---
tags: [spec, onboarding, setup, motion]
date: 2026-12-16
---

# Setup Vale v3: "Coba langsung"

Mockup: `docs/design/setup-awal-v3.html`, direction **F** (clickable; `#F0` to
`#F5` opens a screen, add `d` for dark and `r` for animations off). The
direction D and E screens in that file and the whole of
`docs/design/setup-awal-v2.html` are rejected alternatives, kept only as a
record.

Builds on `docs/superpowers/specs/2026-12-15-setup-awal-design.md` (the
shipped setup). Everything that spec says about **what a choice does**, **closing**,
**when it shows**, **what's new** and the re-run entry points stays as it is.
This spec changes only how the window looks, moves and is used.

## Why

The owner tried the shipped setup: "OK sih, tapi UI introductionya kurang
menarik, dan kurang interactive" (it works, but the introduction is not
attractive and not interactive enough), and asked for transitions or
animation. A first round (v2: a mascot stage, a mini monitor, a polished
version of today's layout) was rejected ("masih kurang suka"). Of the second
round the owner picked F: "ya ida gas yang F".

F turns the setup from a form into a try-out: the window is a small desk with
Vale's notch on it, and each step is done on that notch. The user learns how
to use Vale (point at the notch, the panel opens) while choosing.

## Goals

- The first screen asks the user to point at the notch, and the panel really
  opens. Only then come the two choices (Vale's setup or set it up yourself).
- Every choice shows at once on the notch in the window: the shape morphs, the
  mascot reacts, feature tiles enter and leave the panel.
- On the "Cara buka" step the notch in the window behaves in the chosen open
  mode, and the window confirms once the user has tried it.
- Motion is short, one-shot, and answers what the user did. Nothing moves at
  rest.

## Non-goals

- No change to the choices, their rules, what they apply to the real notch, the
  snapshot and restore on close, first-run detection, the re-run entry points,
  or `choices.rs`.
- No idle animation: no blinking, no looking at the pointer, no breathing.
  The mascot is still at rest.
- No detection of the real notch at the top of the screen. The real notch keeps
  changing live as today (`Event::Apply`), but the try-out happens on the notch
  drawn inside the window.
- No new settings, no new dependency, no web view.

## Anti-goals (a failure even if it works)

- A frame timer or any timer that keeps running while nothing moves
  (`bata-idle-power-budget`).
- Motion that ignores Windows' "Animation effects" setting.
- A step that only a mouse user can finish. Every try-out has a keyboard path.
- The window looking like a form again: rows of controls filling the window
  with the notch as a small picture.
- Losing what earlier reviews fixed: contrast (`primary_fill`, `tag_colors`,
  4.5:1 text), short screens (`effective_dpi`), keyboard (Tab, Enter, Space,
  arrows, Esc, focus ring), both languages, Close restores the snapshot.

## Approaches

| | Approach | Trade-off |
|---|---|---|
| D | Ngobrol: the mascot asks each question in chat bubbles, answers are chips in a dock. | Warm, but needs wrapped bubbles and a scrolling log, and still a form underneath. Rejected. |
| E | Pilih karakter: a dark stage with one big subject and arrows, like a game's character select. | Bold, but close to v2's rejected stage idea. Rejected. |
| **F (picked)** | Coba langsung: a desk with the notch, a floating card for the question, choices tried on the notch. | Most interactive and teaches the product; needs a drawn mini notch with hover tracking and a small animation clock. |

All three keep the current module split (`layout.rs` pure, `window.rs` Win32
and Direct2D) and the 640x620 window.

## What the user sees

The window keeps its size, title bar (name, ID | EN, close), placement and
`effective_dpi`. Below the title bar the whole body is a **desk**:

- The desk fill is `desk` (light `#E8DED1`, dark `#120E0B`). Two faint window
  outlines (fill: the card at about 55 %, 1 dip hairline) sit on it so it reads
  as a screen. They are decoration, not hits.
- At the top centre of the desk hangs the **desk notch**, the "lg" size of the
  mockup: about 230x42 dip closed, about 340 dip wide open. Its fill is the
  island colour the window already uses (`Painter::island()`, it follows the
  mascot's surface); in dark theme it gets the 1 dip light edge the mockup
  uses (`isl-edge`). Inside: the mascot on the left (drawn by
  `RobotPainter`, as the tiles already are), the clock text "09.41" on the
  right. On screen 0 it shows the choices the window opened with: Vale's on a
  first run, the user's own on a re-run. Open, it becomes the **panel**: a
  grid of five columns of tiles, one per page the panel will show, in the
  panel's order: `pages_for(base, ticked).visible()`, each drawn with the
  page's icon (`shortcuts::page_icon`, the `ui::icons` painter). The feature
  counter and the Done summary count the same list, so the tiles, "n fitur"
  and the summary always agree. (My call.)
  - Notch: hangs from the desk's top edge, bottom corners round.
  - Pill: 8 dip lower, fully round.
- At the bottom floats the **card**: 20 dip from the sides, 14 dip from the
  bottom, the card colour, 14 dip corners, a soft shadow (it is the one
  raised element: it floats over the desk). The card holds the screen's
  question and controls. Its height follows its content; the desk notch and
  an open panel never overlap it.

### The screens

Copy is the mockup's (direction F). New strings go into `i18n.rs` in both
languages; the English below is my proposal, to be checked by the owner while
reading.

0. **Halo** before the try:
   - Card: "Halo, ini Vale." / "Hi, this is Vale." and "Vale tinggal di notch
     di atas layar. Coba arahkan kursor ke sana." / "Vale lives in the notch
     at the top of the screen. Point at it." and a link-style button
     "Buka panel dengan keyboard" / "Open the panel with the keyboard".
   - A small up arrow in the tag colour under the notch nudges twice, then
     stays still.
   - The mascot greets once (see Motion).
   - Pointing at the notch (or Enter or Space on it, or the link) opens the
     panel and switches the card to the next state. Leaving the notch closes
     the panel again. Before the try, pointing at the notch and clicking it
     both open it, whatever the open mode: this is the introduction, not the
     open-mode step.
   - The window always opens here, on a first run and on a re-run. Once the
     user has tried, the window remembers it (a `tried` flag in `State`) until
     it closes: **Kembali** from step 1, **Ubah pilihan** and a language
     switch come back to the "after" state below, never to the try again.
     (My call.)
0. **Halo** after the try: card "Itu panelnya." / "That's the panel." and
   "Isinya fitur yang kamu pilih. Mau pakai setelan Vale, atau atur sendiri?"
   / "It holds the features you picked. Use Vale's setup, or set it up
   yourself?" (not "setelan ini": on a re-run the notch shows the user's own
   setup, which is not what **Pakai setelan Vale** applies), then the two choices side by side, as today: **Pakai setelan
   Vale** (tag Disarankan, "Notch, kucing, 9 fitur, terbuka saat kursor
   lewat.") and **Atur sendiri** ("Bentuk, maskot, fitur dan cara buka. 4
   langkah."). Same events as today (`Hit::Vale`, `Hit::Own`). The two strings
   that name defaults ("kucing", "9 fitur") must come from Vale's setup, not
   be typed twice.
1. **Bentuk notch**: "Lihat notch di atas ikut berubah." / "Watch the notch
   above change." Two options (Notch, Pill) with the small shape picture. The
   desk notch morphs.
2. **Teman di notch**: "Pilih satu, lalu klik maskotnya di notch untuk
   menyapa." / "Pick one, then click it on the notch to say hi." Five tiles as
   today. The desk notch shows the pick; clicking the mascot on the desk notch
   (or Enter or Space on the notch) plays its reaction again.
3. **Fitur di panel**: "Pintasan selalu ada. Panel di atas ikut berubah saat
   kamu mencentang." / "Shortcuts is always there. The panel above changes as
   you tick." The panel stays open on this screen. Fourteen checkboxes in four
   columns, name only (the one-line descriptions are dropped here; they stay
   in `i18n.rs` only if something else uses them). The counter ("9 fitur") sits
   in the card's footer.
4. **Cara membuka panel**: three options with their one-line descriptions.
   Under them a try line:
   - Hover: "Coba: arahkan kursor ke notch, lalu pergi."
   - Hover & tetap: "Coba: arahkan kursor ke notch, lalu klik di luar untuk
     menutup."
   - Klik: "Coba: klik notch, lalu klik di luar."
   - When the user has opened and then closed the panel in that mode, the line
     becomes "Berhasil. Begitu cara bukanya." / "That's it. That's how it
     opens." in the tag colour, with a check mark. Picking another mode resets
     it. Trying is never required: Lanjut always works.
5. **Vale siap dipakai**: "Notch di atas sudah memakai setelanmu." / "The
   notch above now uses your setup." The summary (Bentuk, Maskot, Fitur, Cara
   buka, Bahasa) as a compact row of five label-and-value chips that wraps to
   at most two lines (as in the mockup's direction E Done screen), the tips as
   today (`layout::tips`), **Ubah pilihan** and **Mulai pakai Vale**. The
   compact summary is what leaves room for an open panel of three rows above
   the card (a layout test holds it at both languages, first run with all four
   tips, 15 pages, pill). (My call: the tips stay, the notification tip
   matters on a first run.) The desk notch is closed and shows the
   final setup and behaves in the chosen open mode.

Steps 1-4 keep the step dots (in the card's top right), **Kembali**, **Pakai
setelan Vale untuk sisanya** and **Lanjut**, with today's meaning.

### How the desk notch behaves

| Screen | Pointer enters | Pointer leaves | Click on notch | Click on desk outside |
|---|---|---|---|---|
| 0 before the try | opens, card moves on | closes | opens, card moves on | nothing |
| 0 after, 5 | per the chosen open mode | per mode | per mode | per mode |
| 1, 2 | nothing | nothing | 2: mascot reacts | nothing |
| 3 | panel stays open | stays open | nothing | nothing |
| 4 | per the chosen mode, and counts the try | per mode | per mode | per mode |

"Per mode": Hover opens on enter and closes on leave; Hover & tetap opens on
enter and closes on a click outside the notch; Klik opens on a click on the
notch and closes on a click outside. The card is not "outside".

### Keyboard

- The desk notch is a focus stop (with the focus ring) on screens 0, 2, 4 and 5,
  between the title bar and the card. Enter or Space on it toggles the panel
  as a click would, and on screen 0 before the try it opens the panel. On 2 it
  plays the mascot's reaction. Toggling with the keyboard counts as a try on
  screen 4.
- Everything else as today: Tab order follows the screen, Enter and Space
  activate, arrows move within a radio group, Esc closes and restores.

## Motion

The window gets a frame clock (`ui::frame_clock::FrameClock`, as the other
windows use it): started when an animation begins, stopped in the frame where
the last one ends. At rest the window only paints on input.

| What | How | Time |
|---|---|---|
| Card content between screens | slides up 12 dip and fades in | 220 ms |
| Desk notch notch ↔ pill | top offset and corner radius ease | 220 ms |
| Desk notch open ↔ closed | width and height ease, tiles fade in 160 ms after 80 ms | 220 ms |
| Tile added by a tick | scales from 0.3 to 1 with a small overshoot | 220 ms |
| Tile removed | removed, the others take their new places at once | 0 |
| Feature counter | the new number rolls in | 160 ms |
| Mascot greeting on screen 0 | Falk, Octopus, Corgi: `Expr::Wave` with `wave_swing`; Cat: `Expr::Happy` with `bounce_offset` (the cat has no waving arm) | `WAVE_MS` / 2 x `BOUNCE_MS` |
| Mascot reaction on pick, on a click on it, and on screen 5 | `Expr::Happy` with its own move: Cat bounce (`bounce_offset`), Falk hop (`hop_offset`), Octopus flush (`flush_amount`), Corgi ear flap (`flap_angle`) | the existing `*_MS` |
| Happy face after a reaction | stays `Happy`, then back to `Idle` | 1400 ms total |
| Up arrow on screen 0 | nudges up 6 dip and back, twice, starting 600 ms after the screen shows | 1000 ms |
| Try line change | fades in | 160 ms |

The reaction helpers and their durations are the ones the island already
uses in `ui::robot`; nothing is copied.

**Animations off.** Read Windows' "Animation effects" (`SPI_GETCLIENTAREAANIMATION`,
the same read as `client_animations_on` in `app.rs`) when the window opens and
again on `WM_SETTINGCHANGE`. Off: every row above jumps to its end state in
one paint, the up arrow does not nudge, the frame clock never starts. The
mascot's face still changes to Happy and back after 1400 ms; that revert uses
a one-shot timer (`SetTimer`, killed when it fires or the window closes), not
the frame clock.

## Constraints

- Win32 + Direct2D + DirectWrite, the current `src/setup/` split: geometry,
  hits, key handling and the animation timeline are pure and tested in
  `layout.rs` (or a new pure `motion.rs` next to it); `window.rs` only reads
  the clock, paints and routes input.
- No new dependency. Reuse `RobotPainter`, `ui::icons`, `shortcuts::page_icon`,
  `FrameClock`, `effective_dpi`, `WindowPalette`, `primary_fill`, `tag_colors`.
- Contrast: all text 4.5:1 on what it sits on, in both themes; the measured
  pairs from the mockup are: secondary on card 5.07 light, 5.86 dark; tag on
  card 6.03 light, 6.22 dark; secondary2 on the selected wash 5.29 light; on-accent
  on `primary_fill` 5.25 light, 5.56 dark. The try line and counter use the
  tag colour.
- Every string in both languages; long English strings must still fit the card
  (a layout test at both languages, like today's).
- Tests never open a window and never touch `%APPDATA%`. Coding workers run
  only focused `cargo test --locked <filter>` runs. Never `cargo fmt`. Never
  stop or start the user's running Vale.
- `--setup [light|dark] [id|en] [0-5]` keeps working and shows the new design.

## Left to the builder

- Exact sizes inside the card and the desk, following the mockup and
  `settings-spacing`.
- The easing curves (the mockup uses `cubic-bezier(.3,.7,.2,1)` for moves and a
  small overshoot for tile pops).
- How the animation state is held (start instants per animation, or one
  timeline struct), as long as "is anything moving" is a pure, tested function.
- Whether the old per-screen layout code is replaced in place or the new
  layout lives beside it during the change (the end state has only the new
  one).
- The faint desk windows' exact size and placement.

## Not verified live (to check by hand later)

The real feel of the hover try at 100 % and 150 % DPI, the frame clock
stopping at rest (Task Manager shows no CPU while the window sits still), the
"Animation effects" switch changing behaviour while the window is open, and
both themes on a real screen.
