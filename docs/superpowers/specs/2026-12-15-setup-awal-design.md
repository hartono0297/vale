---
tags: [spec, onboarding, setup, settings]
date: 2026-12-15
---

# First-run setup ("Setup Vale")

Mockup: `docs/design/setup-awal.html` (clickable; `#0`..`#5` opens a screen).
Approved content: the owner clicked through the mockup and said "gas kan, kasih
yang terbaik" (go, make it the best).

## Why

The owner's words: Settings and the show/hide of the panel pages are "terlalu
kompleks buat user pertama kali" (too complex for someone who just installed
Vale). A first install should start with a short setup that offers, on its
first screen, **Pakai setelan Vale** (Vale's own setup) or **Atur sendiri**
(set it up myself), and is easy to get through.

## Goals

- A new user is never dropped into Settings to make Vale usable.
- One click gives Vale's setup; "Atur sendiri" is four short steps, each
  already filled with Vale's choice, so "Lanjut" alone also works.
- Each choice shows at once on the real notch at the top of the screen, so the
  user learns where Vale lives while choosing.
- The setup can be run again later.

## Non-goals

- No new settings. Accent, surface, notch size, Kaca, autostart, hotkeys and
  everything else stay in Settings only.
- No change to Settings itself beyond one row (below).
- No change to `Config::default()` or `Config::fresh()`.

## Anti-goals (a failure even if it works)

- An update (or an import via "Pindah ke PC lain") shows the setup.
- The setup cannot be closed, or closing it leaves a half-chosen state.
- The setup looks like Settings (a sidebar, dense rows): it must stay calm and
  large, like the mockup.
- A choice in the setup wipes the user's own tiles or page order on a re-run.

## Approaches

| | Approach | Trade-off |
|---|---|---|
| **A (picked)** | A standalone window module (`src/setup/`: `mod.rs`, pure `layout.rs`, Win32/Direct2D `window.rs`), the pattern of `lyrics_card` and `caption_card`. It posts what the user did to the island; the island applies it through the existing `on_settings_action` paths. | New drawing code for a few controls, but isolated, fully testable layout, and the real notch is the preview for free. |
| B | A "setup mode" of the Settings window (sidebar hidden), like `sticky_page`. | Reuses controls, but grows `settings.rs` (6.9k lines) and `settings_layout.rs` (15.5k) further and still feels like Settings. |
| C | Setup inside the island's panel. | The panel (about 560x290) cannot hold 15 features; hover-to-open fights the setup itself. |

The owner left the how to me ("kasih yang terbaik"); A is my pick.

## What the user sees

One window, title "Setup Vale" / "Vale setup", 640x620 dip, not
resizable, centred horizontally on the notch's monitor and placed just under
the notch. Light or dark by `window_theme` like Settings (`WindowPalette`),
DM Sans or the chosen UI font, the user's accent. Title bar: the window name,
an ID | EN segmented control, and the close button. Esc = close.

Screens and copy are the mockup's (Indonesian and English strings are in the
mockup's `T` table; put them in `i18n.rs`). Summary:

0. **Sambutan**: "Halo, ini Vale." + "Vale tinggal di atas layar. Mau langsung
   pakai, atau atur dulu?" Two large choices:
   - **Pakai setelan Vale** (tag "Disarankan", accent border): "Notch, maskot
     kucing, panel terbuka saat kursor lewat. Bisa diubah kapan saja di
     Settings." Goes to screen 5 with Vale's choices applied.
   - **Atur sendiri**: "Pilih bentuk, maskot, fitur dan cara buka. 4 langkah
     singkat." Goes to step 1.
1. **Bentuk notch**: two tiles, Notch ("Menempel di atas") and Pill
   ("Melayang"), each with a small picture.
2. **Teman di notch**: five tiles, Kucing, Falk, Gurita, Corgi, Tanpa maskot.
   The four mascots are drawn with the real mascot painter (as Settings →
   Maskot draws them), in their current coat, still (no animation).
3. **Fitur yang dipakai**: subtitle says Pintasan is always there and that
   unticked features stay available in Settings → Panel. Two groups of
   checkboxes, each a name and a one-line description: **Sering dipakai**
   (Kalender, Pengingat, Catatan, Pomodoro, Musik, Clipboard, Notifikasi, Rak
   berkas) and **Lainnya** (Rekam, Mixer, Sistem, Perangkat, CLI, Susun). It
   must fit the window without scrolling (two columns, descriptions of at
   most 24 characters; a layout test holds it at both languages).
4. **Cara membuka panel**: three radio rows, Hover, Hover & tetap, Klik, each
   with its one-line description.
5. **Siap** ("Vale siap dipakai"): a summary (Bentuk, Maskot, Fitur "n fitur di
   panel", Cara buka, Bahasa), four tips (open the panel, tip text follows the
   open mode; right-click the tray icon for Settings; "Setup ulang" in the tray
   or Settings → Umum; Windows will ask for notification access next, only on
   the first run), buttons **Ubah pilihan** (to step 1) and **Mulai pakai
   Vale** (primary, finishes).

Steps 1-4 show "Langkah n dari 4", step dots, and the buttons **Pakai setelan
Vale untuk sisanya** (applies Vale's choice for this and later steps, goes to
5), **Kembali** and **Lanjut**. Keyboard: Tab order follows the screen,
Enter/Space activate, arrows move within a radio group, a visible focus ring.

## Behaviour

### What a choice does

Every choice is applied at once (the live preview) through the same island
code Settings uses, so it is also saved at once:

| Choice | Applied as |
|---|---|
| Language | `SettingsAction::Lang` |
| Bentuk | `SettingsAction::Style` |
| Maskot | `SettingsAction::Robot(true)` + `SettingsAction::Mascot(m)`; Tanpa maskot is `Robot(false)` (the mascot kind is kept) |
| Fitur | `SettingsAction::PanelPages` and `SettingsAction::ShortcutTiles`, computed as below |
| Cara buka | `SettingsAction::OpenMode` |

**Vale's setup** (button on screen 0, "…untuk sisanya", and the meaning of
"default") is: Notch, mascot on and Cat, the `Config::fresh()` page shown/hidden
state, Hover. It never touches the language.

**Pages.** Pintasan is always shown and cannot be unticked. A ticked page is
shown, an unticked one hidden. Pages keep their current order; a page newly
ticked is moved to the end of the shown pages. The ticks start from the current
config (on a first run that is `Config::fresh()`: the Sering group ticked,
Lainnya not).

**Tiles.** Only pages whose tick changed in this run touch the tiles: unticking
a page turns its built-in page tile off (`on: false`), ticking one turns its
tile on, or adds it at the end when it has none and the page has room (12 max;
no room = no tile, no error). Custom tiles and every other tile are never
touched. (So on a first run Rekam and Mixer keep their `fresh()` tiles while
their pages stay hidden, exactly like today.)

### Closing

The close button and Esc mean **"leave it as it was"**: the five choices go
back to what they were when the setup opened (snapshot taken at open), the
language stays as chosen. On a first run "as it was" is `Config::fresh()`,
i.e. Vale's setup, as the mockup says. Closing on any screen, also screen 5,
counts as finishing (below). Clicking **Mulai pakai Vale** keeps the choices
and finishes.

### When it shows

- **First run**: at startup, when `config.onboarding_done` is false and the
  config did not come from a corrupt or unreadable file (`OnDisk::Invalid`).
  `onboarding_done` has existed since the first config (2026-10-25) and every
  user past a first run has it true, so an update never shows the setup; an
  import sets it true (`config_transfer`). A start after a crash mid-setup
  (file written by the live choices, `onboarding_done` still false) shows it
  again. A corrupt file keeps today's behaviour (no setup).
- The first-run language starts from the Windows display language: Indonesian
  gives ID, anything else EN (applied with `SettingsAction::Lang` when the
  window opens). On a re-run the toggle shows the current language.
- **Re-run**: tray menu item **Setup ulang…** / **Run setup again…** (near
  Settings), and Settings → Umum → Dasar, a row **Setup awal** / **First-run
  setup** with a button **Jalankan** / **Run**. A re-run opens on screen 0 with
  the current choices preselected; it never shows the notification tip and
  never re-runs the notification prompt. If the window is already open, it is
  brought forward.
- **Finishing a first run** sets `onboarding_done = true` and saves, then runs
  what today runs at first start: the Windows notification-access prompt, then
  the Do Not Disturb hint (`request_access_then_onboard` /
  `onboard_if_needed`). While the first-run setup is open, that flow waits.
  On later starts the access check runs as today.

### What's new

Unchanged: a fresh install stays silent (`whats_new::start_action` with
`fresh = !onboarding_done`, read at startup, before the setup ends).

## Constraints

- Windows 11 x64, Rust 2024, Win32 + Direct2D like the other windows. No new
  dependencies.
- The setup window never calls into `App`; it posts messages to the island
  (`WM_APP_SETUP`, as `WM_APP_LYRICS_CARD` does) and the island answers with
  state it needs. Pick a free `WM_APP + n`.
- No timers or threads at idle; it only draws on input (the power budget in
  `bata-idle-power-budget`).
- Tests never open a window and never touch `%APPDATA%`; coding workers run
  only focused `cargo test --locked <filter>` runs.
- Every new string in both languages in `i18n.rs`; the Settings row joins the
  Settings search like every row (`settings-search`).
- A debug way to look at it without a clean profile, like `--settings`:
  `--setup [light|dark] [id|en] [0-5]` opens the window alone (no island; the
  choices go nowhere) on the given screen.

## Left to the builder

- Exact sizes and spacing inside the window, following `settings-spacing`
  and the mockup.
- Where the tray item sits in the menu and its exact code shape (`MenuCmd`).
- How the window gets the current mascot coats and font (a small model struct
  passed at open, like the lyrics card's).
- How the start reports `OnDisk::Invalid` to the startup code (for example
  `config::load` returning whether the file was corrupt).

## Not verified live (to check by hand later)

A real first run on a clean profile (`%APPDATA%\Vale` absent), the real notch
changing while choosing, the notification prompt after "Mulai pakai Vale", and
the window on a second monitor and at 150 % DPI.

Also: the island panel (topmost, about 290 dip tall) can sit over the setup
window's title once the user picks "Hover and stay" or "Click"; a language
changed in Settings while the setup is open does not reach the setup window;
the setup window, opened at a first start or from the background, comes to the
front and not behind other windows.
