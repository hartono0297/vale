---
tags: [decision, onboarding, setup, settings]
date: 2026-12-15
---

# First-run setup ("Setup Vale")

A first install opens a small **Setup Vale** window under the notch: **Pakai
setelan Vale** (one click) or **Atur sendiri** (four steps: shape, mascot,
features, open mode), each choice applied live to the real notch. It runs again
from the tray (**Setup ulang…**) and Settings → Umum → Dasar (**Setup awal**,
button **Jalankan**). Spec, plan and mockup:
`docs/superpowers/specs/2026-12-15-setup-awal-design.md`,
`docs/superpowers/plans/2026-12-15-setup-awal.md`, `docs/design/setup-awal.html`.
The owner asked for it because Settings and the panel's show/hide pages were
"terlalu kompleks buat user pertama kali".

## Decisions

- **Its own window, not a Settings mode.** `src/setup/`: pure `choices.rs`
  (what a choice means for the config) and `layout.rs` (screens, hits, keys), a
  Win32/Direct2D `window.rs`, `mod.rs` (API, events). The window never calls
  `App`: it posts a boxed `setup::Event` with `WM_APP_SETUP` (WM_APP + 104,
  pinned by a test), and the island turns it into the same `SettingsAction`s
  Settings sends, through `on_settings_action`. So a choice is saved at once and
  an open Settings window follows ([[settings-structure]]).
- **"Vale's setup"** = Notch, mascot on and Cat, the `PanelPages::fresh()`
  shown/hidden state, Hover ([[fresh-install-layout]], [[open-mode]]). It never
  changes the language.
- **When it shows** (`setup::first_run_due`): `onboarding_done` false and the
  config either missing (`config::Loaded::Fresh`) or saved by this version
  already (`whats_new_seen == update::CURRENT`, read before `update_start`
  stamps it). So a crash mid first-run shows it again, while an update or a
  corrupt file never does ([[whats-new]]).
- **First-run language** comes from the Windows UI language (primary 0x21 is
  Indonesian, anything else English), only when the config was missing.
- **Close (✕, Esc, Alt+F4) means "as it was"**: style, mascot on/off and kind,
  pages, tiles and open mode go back to a snapshot. A first run's snapshot is
  `Config::fresh()`; a run again takes the config at open; a second open while
  it is open keeps the first snapshot and only brings the window forward.
  Quitting Vale during a run again applies the same restore (`setup_quit`); a
  first run is left as is and shows again next start.
- **End of a first run** (Finish or Close): `finish_onboarding`, then the
  Windows notification-access prompt, then the Do Not Disturb hint, once.
- **Pages and tiles** ([[panel-pages]]): Pintasan is forced shown, except when
  every tick equals the snapshot (so a user who hid it gets exactly their list
  back). A newly ticked page goes after the last shown one. Only pages whose
  tick changed touch the tiles, every off before any on, and no room (12 tiles)
  means no tile. Custom tiles are never touched.
- **No locked Pintasan row** on the features screen (it would run past the
  footer); the subtitle says Pintasan is always there.
- The Indonesian copy says **Pengaturan**, not "Settings":
  `i18n::tests::no_key_leaks_the_other_language` rejects the English word.
- **Look**: 640x620 dip; `effective_dpi` shrinks it on a work area under
  620 dip (1920x1080 at 175 %). Buttons and the tag use Settings'
  `primary_fill` / `tag_colors` (test `setup_colours_read_in_every_window`).
  `layout()` measures with a bold flag, because bold DM Sans is about 6 % wider;
  a real-font test keeps the footer clear.
- Settings → Umum is 12 px past 720x520 with the third Dasar row, so it scrolls
  now, like Tombol pintas ([[settings-spacing]] leaves no 12 px to trim).

## v3 "Coba langsung" (2026-12-16)

After trying the first version the owner found it "kurang menarik, dan kurang
interactive". A first redesign round (v2: a mascot stage, a mini monitor, a
polished form) was rejected; of the second round they picked **F**. Spec, plan
and mockup: `docs/superpowers/specs/2026-12-16-setup-awal-v3-design.md`,
`docs/superpowers/plans/2026-12-16-setup-awal-v3.md`,
`docs/design/setup-awal-v3.html` (D and E in that file and all of
`setup-awal-v2.html` are rejected, kept as a record).

- The window body is a **desk** with a live **desk notch** (mascot and a
  "09.41" clock) and a floating **card** for the question. Screen 0 asks the
  user to point at the notch first; the panel opens, then come the two choices
  (`tried` in `State` keeps that until the window closes). Every pick shows on
  the desk notch at once (shape morph, mascot reaction, tiles in and out), and
  step 4 makes the desk notch behave in the chosen open mode until the user has
  tried it. Every try has a keyboard path.
- Only the look and use changed: `choices.rs`, the island side, the snapshot
  and first-run rules are untouched from the first version.
- New pure modules: `desk.rs` (geometry) and `motion.rs` (the timeline:
  `changes(old, new)` starts animations, `frame(now)` samples them,
  `moving(now)` says whether to keep ticking). Greet and React share one mascot
  slot; the open animation carries where the tiles were, so a reversed open or
  close never flashes them; the hint arrow stops once the user has tried.
- `window.rs` runs a `FrameClock` only while `moving()` is true and the window
  is not minimised, plus a one-shot face timer for the happy hold (rounded up
  so it never fires early). With Windows' "Animation effects" off nothing
  moves and the end state shows at once; turning it off mid-motion stops
  everything.
- At 60 fps on the software target the window caches the notch path geometry
  (LRU of 6) and the text layouts (cleared in `set_state`).
- No idle animation by decision: the mascot is still at rest (no blink).
- Feature chip labels are 12 px, because "Notifications" in JetBrains Mono did
  not fit 13 px.
- The code was the first Vale change written by Gemini 4 Neon coding workers
  (Orca), each task reviewed by Claude Opus 5.5.

## Gotchas

- A debug build never stamps `whats_new_seen`, so there a crash mid first-run
  with a saved file does not show the setup again. Release builds do.
- `--setup [light|dark] [id|en] [0-5]` (debug only) opens the window alone, no
  island; its events are printed.

## Accepted (not fixed)

- After a crash mid first-run the window starts from Vale's choices, while the
  notch keeps the pre-crash picks until the first click.
- Closing a run again also undoes Settings changes made to the same fields
  while the setup was open.
- An old user who never answered the access prompt, started the new version
  once and quit before answering sees the setup at the next start.
- The island panel (topmost) can sit over the setup's title after Hover & stay
  or Click; a language change in Settings does not reach an open setup window;
  the window comes forward with a plain `SetForegroundWindow`, like Settings.

## Open

Hand checks by the owner: a real first run on a clean profile, the notch
changing while choosing, the access prompt after **Mulai pakai Vale**, the
window in front at the first start, a second monitor, 150 % DPI and a short
screen, the hover underline on the "untuk sisanya" link, dragging by the title.
Size: +57,856 bytes ([[exe-size]]).

For v3 also: the hover feel at 100 % and 150 % DPI, no CPU use at rest in Task
Manager, switching Animation effects while the window is open, both themes, a
short screen, and smoothness at 200 % on a weak CPU (the software target
repaints the whole window per frame; if it stutters, invalidate only the part
that moves). Size: +28,160 bytes ([[exe-size]]).
