# First-run setup ("Setup Vale") Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Inside Orca, Orca coding workers run each task instead (AGENTS.md). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A first install opens a small "Setup Vale" window that offers Vale's own setup in one click or four short steps (shape, mascot, features, open mode), applied live to the real notch; it can be run again from the tray and Settings → Umum.

**Architecture:** A new crate module `src/setup/` in the pattern of `src/lyrics_card/`: pure `choices.rs` (what a choice means for the config) and `layout.rs` (screens, geometry, hits, clicks, keys), a Win32/Direct2D `window.rs`, and `mod.rs` (API, events). The window never calls `App`: it posts boxed `setup::Event`s with `WM_APP_SETUP`; the island turns them into existing `SettingsAction`s through `on_settings_action`, so every choice is applied and saved the way Settings does it.

**Tech Stack:** Rust 2024, `windows` crate (Win32, Direct2D, DirectWrite), existing `ui::robot::RobotPainter`, `theme::WindowPalette`, `i18n`.

**Spec:** `docs/superpowers/specs/2026-12-15-setup-awal-design.md`. Mockup with the copy: `docs/design/setup-awal.html` (its `T` table).

## Global Constraints

- Windows 11 x64 only; no new dependencies.
- Tests never open a window and never touch `%APPDATA%` (use `TempDir` as `config.rs` tests do).
- Workers run only the focused `cargo test --locked <filter>` named in their task, never the full suite.
- Every user-facing string in `src/i18n.rs`, Indonesian and English. No em dash in any string.
- The setup window never calls into `App`; it posts `WM_APP_SETUP` with a `Box<setup::Event>` in `lparam`.
- No timer or thread at idle in the setup window; it draws only on input, resize or DPI change.
- `Config::default()` and `Config::fresh()` do not change.
- "Vale's setup" = `Style::Notch`, mascot on and `Mascot::Cat`, the `PanelPages::fresh()` shown/hidden state, `OpenMode::Hover`. It never changes the language.
- Window 640x620 dip, not resizable, light/dark by `config.window_theme` like Settings, the UI font from `config.font`, accent from the theme.

## Review Focus

1. A re-run by a user with their own page order and custom tiles, closed with ✕: pages and tiles must come back exactly (test `closing_restores_the_base_lists`, Task 1).
2. Ticking a "Lainnya" page while 12 tiles are already shown: the page shows, no tile is added, nothing fails (test `a_full_tile_page_takes_no_new_tile`, Task 1).
3. Unticking every feature: Pintasan stays shown, the panel is never empty (test `pintasan_is_always_shown`, Task 1).
4. Vale quits or crashes mid first-run: the setup shows again next start; an existing user (onboarding done) never sees it, nor does a corrupt file (test `first_run_due_cases`, Task 1).
5. "Setup ulang" pressed while the setup is already open: the window comes forward and the snapshot taken at the first open is kept (test `a_second_open_keeps_the_first_base`, Task 1; window side in Task 3 step 3).

---

### Task 1: Setup foundation: load kind, choices, events, strings

**Files:**
- Modify: `src/config.rs` (next to `load` / `load_at`, ~1229-1241; tests module)
- Create: `src/setup/mod.rs`, `src/setup/choices.rs`
- Modify: `src/main.rs` (add `mod setup;` beside `mod lyrics_card;`)
- Modify: `src/i18n.rs` (all keys for Tasks 2-5)

**Interfaces:**
- Produces (config.rs):
  - `pub enum Loaded { Fresh, File, Corrupt }` (`Copy, Debug, PartialEq, Eq`)
  - `pub fn load_with_kind() -> (Config, Loaded)`; `load()` stays and returns `.0`. Private `load_at_with_kind(path) -> (Config, Loaded)`: `Missing` → `(Config::fresh(), Fresh)`, `Valid` → `(c, File)`, `Invalid` → `(Config::default(), Corrupt)`.
- Produces (setup/choices.rs, all `pub`):
  - `const OFTEN: [Page; 8]` = Calendar, Reminders, Notes, Pomodoro, Media, Clipboard, Notifications, Shelf; `const MORE: [Page; 6]` = Record, Mixer, System, Devices, Cli, Arrange; `fn pickable() -> impl Iterator<Item = Page>` (OFTEN then MORE).
  - `#[derive(Clone, Debug, PartialEq, Eq)] struct Choices { style: Style, mascot: Option<Mascot>, ticked: Vec<Page>, open_mode: OpenMode }` (`ticked` always in `pickable()` order; `None` = no mascot).
  - `Choices::of(config: &Config) -> Choices`, `Choices::vale() -> Choices`, `Choices::vale_from(&self, step: Step) -> Choices` (keeps the choices of the steps before `step`, Vale's for `step` and after), `Choices::toggle(&mut self, page: Page)`.
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)] enum Step { Shape = 1, Mascot = 2, Features = 3, Open = 4 }`.
  - `fn page_tile(page: Page) -> Shortcut` (`Page::Clipboard` → `Shortcut::Clipboard`, every other page → `Shortcut::Go(page)`).
  - `fn pages_for(base: &PanelPages, ticked: &[Page]) -> PanelPages`
  - `fn tiles_for(base_pages: &PanelPages, base_tiles: &ShortcutTiles, ticked: &[Page]) -> ShortcutTiles`
  - `#[derive(Clone, Debug)] struct Base { choices: Choices, pages: PanelPages, tiles: ShortcutTiles }`, `Base::of(config: &Config) -> Base`.
  - `#[derive(Clone, Debug)] struct Run { base: Base, first_run: bool }`, `fn start(existing: Option<Run>, config: &Config, first_run: bool) -> Run` (returns `existing` unchanged when `Some`).
  - `fn actions_for(config: &Config, base: &Base, choices: &Choices) -> Vec<crate::ui::settings::Action>`: only what differs from `config`, in this order: `Style`, `Robot`, `Mascot`, `PanelPages`, `ShortcutTiles`, `OpenMode`. `mascot: None` → `Robot(false)` only; `Some(m)` → `Robot(true)` when off, `Mascot(m)` when different.
- Produces (setup/mod.rs, all `pub`):
  - `const WM_APP_SETUP: u32 = WM_APP + n` (pick a free `n`; grep `WM_APP +` for the ones taken).
  - `#[derive(Clone, Debug, PartialEq)] enum Event { Apply(Choices), Lang(Lang), Close, Finish }`
  - `unsafe fn take_event(lparam: LPARAM) -> Option<Event>` (like `settings::take_action`) and `fn post_event(island: HWND, event: Event)`.
  - `fn first_run_due(onboarding_done: bool, loaded: Loaded) -> bool` = `!onboarding_done && loaded != Loaded::Corrupt`.
  - `fn lang_for_langid(langid: u16) -> Lang` (primary language `langid & 0x3ff == 0x21` → `Id`, else `En`) and `fn system_lang() -> Lang` (`GetUserDefaultUILanguage`, feature `Win32_Globalization` is already on).
- Produces (i18n.rs keys; copy from the mockup's `T` table unless given here): `SetupTitle`, `SetupHello`, `SetupHelloSub`, `SetupValeTitle`, `SetupRecommended`, `SetupValeDesc`, `SetupOwnTitle`, `SetupOwnDesc`, `SetupStepOf` ("Langkah {n} dari 4" / "Step {n} of 4"), `SetupBack`, `SetupNext`, `SetupSkipRest`, `SetupShapeTitle`, `SetupShapeSub`, `SetupNotchDesc`, `SetupPillDesc`, `SetupMascotTitle`, `SetupMascotSub`, `SetupNoMascot`, `SetupFeaturesTitle`, `SetupFeaturesSub` ("Pintasan selalu ada. Yang dicentang tampil di panel; yang lain bisa dinyalakan nanti di Settings → Panel." / "Shortcuts is always there. Ticked ones show on the panel; turn the rest on later in Settings → Panel."), `SetupOften`, `SetupMore`, one `SetupFeat<Page>` description per pickable page (table below), `SetupOpenTitle`, `SetupOpenSub`, `SetupHoverDesc`, `SetupStayDesc`, `SetupClickDesc`, `SetupDoneTitle`, `SetupDoneSub`, `SetupSumShape`, `SetupSumMascot`, `SetupSumFeatures`, `SetupSumOpen`, `SetupSumLang`, `SetupFeatCount` ("{n} fitur di panel" / "{n} features on the panel"), `SetupTipHover`, `SetupTipClick`, `SetupTipTray`, `SetupTipAgain`, `SetupTipAccess`, `SetupChange`, `SetupStart`, `SetupLangName` ("Indonesia" / "English"), `SetupRow` ("Setup awal" / "First-run setup"), `SetupRowDesc` ("Pilih lagi bentuk, maskot, fitur dan cara buka" / "Pick the shape, mascot, features and open mode again"), `SetupRun` ("Jalankan" / "Run"), `MenuSetup` ("Setup ulang…" / "Run setup again…"). Reuse existing keys for names: `StyleNotch`, `StylePill`, `MascotCat`/`MascotFalk`/`MascotOctopus`/`MascotCorgi`, `Page*`, `OpenModeHover`/`OpenModeStay`/`OpenModeClick`.

Feature descriptions (at most 24 characters each, ID / EN): Kalender "Jadwal dan acara" / "Your schedule"; Pengingat "Muncul saat waktunya" / "Pops up when due"; Catatan "Tulis cepat" / "Quick notes"; Pomodoro "Timer fokus" / "Focus timer"; Musik "Lagu dan lirik" / "Songs and lyrics"; Clipboard "Riwayat salinan" / "Copy history"; Notifikasi "Riwayat notifikasi" / "Notification history"; Rak berkas "Simpan file sebentar" / "Park files for later"; Rekam "Rekam rapat dan layar" / "Record meetings, screen"; Mixer "Volume tiap aplikasi" / "Volume per app"; Sistem "CPU, RAM dan disk" / "CPU, RAM and disk"; Perangkat "Flashdisk dan disk" / "Flash drives, disks"; CLI "Terminal kecil" / "A small terminal"; Susun "Atur posisi jendela" / "Arrange windows".

- [ ] **Step 1: Write the failing tests**

In `config.rs` tests: `load_kind_tells_fresh_file_and_corrupt`: no file → `Fresh` and `Config::fresh()`; `"{}"` → `File`; `"{ nope"` → `Corrupt` and `Config::default()`.

In `setup/choices.rs` tests (and `setup/mod.rs` tests):
```rust
#[test] fn vale_is_the_fresh_layout() {
    assert_eq!(Choices::of(&Config::fresh()), Choices::vale());
    assert_eq!(Choices::vale().ticked, OFTEN.to_vec());
}
#[test] fn pintasan_is_always_shown() {
    let p = pages_for(&PanelPages::fresh(), &[]);
    assert_eq!(p.visible(), vec![Page::Shortcuts]);
}
#[test] fn a_newly_ticked_page_goes_to_the_end_of_the_shown_ones() {
    let p = pages_for(&PanelPages::fresh(), &[Page::Calendar, Page::Mixer]);
    assert_eq!(p.visible(), vec![Page::Shortcuts, Page::Calendar, Page::Mixer]);
}
#[test] fn unticking_turns_the_page_tile_off_and_leaves_custom_tiles() { /* base with a custom tile; untick Calendar → Go(Calendar) off, custom unchanged */ }
#[test] fn a_full_tile_page_takes_no_new_tile() { /* 12 shown tiles, tick System → System page on, tiles == base */ }
#[test] fn closing_restores_the_base_lists() {
    // base: a config with its own page order and a custom tile
    let b = Base::of(&cfg);
    assert_eq!(pages_for(&b.pages, &b.choices.ticked), b.pages);
    assert_eq!(tiles_for(&b.pages, &b.tiles, &b.choices.ticked), b.tiles);
    assert!(actions_for(&cfg, &b, &b.choices).is_empty());
}
#[test] fn actions_for_sends_only_what_changed() { /* Pill only → [Style(Pill)]; None mascot on → [Robot(false)]; Some(Falk) while off → [Robot(true), Mascot(Falk)] */ }
#[test] fn vale_from_keeps_earlier_steps() { /* Pill + Falk, vale_from(Features) → Pill, Falk, OFTEN, Hover */ }
#[test] fn a_second_open_keeps_the_first_base() { /* start(Some(run), other_cfg, false).base == run.base */ }
#[test] fn first_run_due_cases() {
    assert!(first_run_due(false, Loaded::Fresh));
    assert!(first_run_due(false, Loaded::File));   // crash mid-setup
    assert!(!first_run_due(false, Loaded::Corrupt));
    assert!(!first_run_due(true, Loaded::File));   // every existing user
}
#[test] fn langid_picks_indonesian_or_english() {
    assert_eq!(lang_for_langid(0x0421), Lang::Id);
    assert_eq!(lang_for_langid(0x0409), Lang::En);
}
#[test] fn take_event_round_trips() { /* post into a Box, take it back */ }
```
In `i18n.rs` tests: `setup_feature_descriptions_are_short`: every `SetupFeat*` text in both languages has at most 24 chars.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked setup::` and `cargo test --locked config::tests::load_kind` and `cargo test --locked i18n::tests::setup_`
Expected: compile errors / FAIL (items not defined).

- [ ] **Step 3: Implement** the items above. `pages_for`: start from `base`, set every pickable page's state to "in `ticked`", `Shortcuts` on; pages that are on now but off in `base` are moved (in `pickable()` order) to just after the last shown page. `tiles_for`: for each pickable page whose tick differs from `base_pages.is_on(page)`, find `page_tile(page)` in `base_tiles.entries()` and `set_on(i, ticked)`; ignore a `false` return. The i18n keys follow the existing `Key => "id", "en";` table.

- [ ] **Step 4: Run them to see them pass** (same commands). Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/config.rs src/setup src/main.rs src/i18n.rs
git commit -m "feat(setup): choices, load kind, events and strings for the first-run setup"
```

---

### Task 2: Setup layout (pure): screens, hits, clicks, keys

**Files:**
- Create: `src/setup/layout.rs` (+ `pub mod layout;` in `src/setup/mod.rs`)

**Interfaces:**
- Consumes: Task 1 `Choices`, `Step`, `Event`, `OFTEN`, `MORE`, keys.
- Produces (all `pub`):
  - `const WIN_W: f32 = 640.0; const WIN_H: f32 = 620.0;` (dip)
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum Screen { Welcome, Shape, Mascot, Features, Open, Done }`
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum Hit { Lang(Lang), Close, Vale, Own, Shape(Style), Mascot(Option<Mascot>), Feature(Page), Open(OpenMode), SkipRest, Back, Next, Change, Start }`
  - `#[derive(Clone, Debug, PartialEq)] struct State { screen: Screen, choices: Choices, lang: Lang, first_run: bool, hover: Option<Hit>, pressed: Option<Hit>, focus: Option<Hit> }`
  - `struct Layout { pub hits: Vec<(Hit, Rect)>, /* plus whatever the painter needs: text runs, groups, tips */ }` with `Rect` from `crate::ui::geometry` (or the one settings uses).
  - `fn layout(s: &State, measure: &dyn Fn(&str, f32) -> f32) -> Layout` (text width for a string at a size, in dip).
  - `fn hit_at(l: &Layout, x: f32, y: f32) -> Option<Hit>`
  - `fn click(s: &State, hit: Hit) -> (State, Vec<Event>)`
  - `fn key(s: &State, l: &Layout, vk: u16, shift: bool) -> (State, Vec<Event>)` (Tab/Shift+Tab move `focus` through `l.hits` in order and wrap; Enter/Space = `click(focus)`; Left/Right/Up/Down move within the focused radio group and select; Esc = `click(Close)`).
  - `fn tips(s: &State) -> Vec<Key>`: `SetupTipHover` or `SetupTipClick` (Click mode), `SetupTipTray`, `SetupTipAgain`, then `SetupTipAccess` only when `first_run`.

Click rules: `Vale` → choices `vale()`, screen `Done`, `[Apply]`; `Own` → `Shape`; `Shape/Mascot/Feature/Open(..)` → change the choice, `[Apply]`; `SkipRest` → `vale_from(step of this screen)`, `Done`, `[Apply]`; `Back` (Shape → Welcome, else previous); `Next` (Open → Done); `Change` → `Shape`; `Start` → `[Finish]`; `Close` → `[Close]`; `Lang(l)` → `lang = l`, `[Lang(l)]`. An `Apply` carries the whole new `Choices`.

Geometry (follow the mockup and `settings-spacing`): title bar 44 dip (name left; ID|EN segmented + close right); content padding 28; footer 76 with the step dots left and the buttons right; Features in two columns, rows 40 dip, groups "Sering dipakai" (4 rows) and "Lainnya" (3 rows); Mascot five tiles in one row; Shape two tiles; Open three rows.

- [ ] **Step 1: Write the failing tests** (in `layout.rs`, `measure = |t, size| t.chars().count() as f32 * size * 0.55`):
  - `welcome_offers_vale_first_then_own`: hits on Welcome in order start with `Lang(Id)`, `Lang(En)`, `Close`, `Vale`, `Own`; `Vale`'s rect is above `Own`'s.
  - `vale_goes_to_done_and_applies`: `click(Vale)` → `Done`, events `[Apply(Choices::vale())]`.
  - `own_walks_the_four_steps`: Own, Next×4 reaches `Done`; Back from `Shape` → `Welcome`.
  - `skip_rest_keeps_earlier_choices`: on Features after picking Pill: `SkipRest` → `Done`, choices == `vale_from(Step::Features)` of the current choices.
  - `every_hit_is_inside_the_window`: every screen, both languages, every hit rect inside `0..WIN_W` x `0..WIN_H`, no two hit rects overlap.
  - `features_fit_without_scrolling`: on Features, both languages, every `Feature(_)` rect bottom ≤ the footer's top; exactly 14 feature hits; no `Feature(Page::Shortcuts)`.
  - `tab_follows_the_screen_and_esc_closes`: Tab from `None` focuses the first hit; Shift+Tab from the first wraps to the last; Esc → `[Close]`.
  - `arrows_move_within_the_mascot_group`: focus `Mascot(Some(Cat))`, Right → focus and choice `Mascot(Some(Falk))`, `[Apply]`.
  - `tips_follow_open_mode_and_first_run`: Click mode → first tip `SetupTipClick`; `first_run == false` → no `SetupTipAccess`.

- [ ] **Step 2: Run to see them fail.** Run: `cargo test --locked setup::layout`. Expected: FAIL (not defined).

- [ ] **Step 3: Implement** `layout`, `hit_at`, `click`, `key`, `tips` in `src/setup/layout.rs`.

- [ ] **Step 4: Run to see them pass.** Run: `cargo test --locked setup::`. Expected: PASS (Task 1 tests too).

- [ ] **Step 5: Commit**

```bash
git add src/setup
git commit -m "feat(setup): pure layout, clicks and keyboard for the setup window"
```

---

### Task 3: Setup window (Win32 + Direct2D) and `--setup` demo

**Files:**
- Create: `src/setup/window.rs` (+ `mod window;` and the open API in `src/setup/mod.rs`)
- Modify: `src/main.rs` (`opens_windows` list ~line 103-121 and the arg match ~line 359: `#[cfg(debug_assertions)] Some("--setup")`)

**Interfaces:**
- Consumes: Task 2 `layout`, `hit_at`, `click`, `key`, `tips`, `WIN_W/H`; Task 1 `Event`, `post_event`, keys.
- Produces (`setup/mod.rs`, `pub`):
  - `struct OpenArgs { island: Option<HWND> /* None in the demo: events are dropped */, choices: Choices, lang: Lang, first_run: bool, font: UiFont, accent: Accent, surface: Surface, window_theme: WindowTheme, look: CatLook /* coats; accessory None */, area: Rc /* the notch monitor's work area, px */, dpi: u32, notch_bottom: i32 /* px */, screen: Screen }`
  - `fn open(args: OpenArgs) -> bool` (when already open: restore, bring forward, return true, ignore `args`), `fn close()`, `fn hwnd() -> Option<HWND>`, `fn is_open() -> bool`.
  - `fn place(area: Rc, dpi: u32, notch_bottom: i32) -> Rc` (pure: `WIN_W x WIN_H` dip at `dpi`, centred horizontally in `area`, top = `notch_bottom + 24 dip`, clamped inside `area`).
  - `#[cfg(debug_assertions)] fn run_demo(args: &[String])`: `light|dark`, `id|en`, a digit `0`-`5` for the screen; opens with `island: None`, `first_run: true`, `Choices::vale()`, the primary monitor, and runs a message loop until the window closes.

Drawing: palette `theme::window_for(accent, surface, window_theme, theme::read_system_light())` like Settings; DM Sans / JetBrains Mono per `font`; mascot faces with a `RobotPainter` exactly as `Gfx::mascot_tile` does (`src/ui/settings_controls.rs:1522`: tile fill `Surface::Auto.resolve(coat, true)`, `Expr::Idle`, `Pose::default()`, accessory `None`), "Tanpa maskot" a dashed circle; Shape tiles a small notch / pill on a wall colour; selected tiles and checkboxes in the accent, a 2 dip accent focus ring on `focus`. Events: every `click`/`key` result's events go to `post_event(island, e)` when `island` is `Some`. After `Close` or `Finish` the window destroys itself. Esc and the close button both give `Close`; `WM_CLOSE` (Alt+F4) also gives `Close`. Handle `WM_DPICHANGED` (use the suggested rect). No timers.

- [ ] **Step 1: Write the failing test** (`setup/mod.rs`): `place_centres_under_the_notch`: `area = 0,0..1920,1040`, dpi 96, `notch_bottom = 32` → `left = 640, top = 56, width 640, height 620`; dpi 144 → width 960, height 930 clamped inside `area` (top ≥ 0, bottom ≤ 1040).
- [ ] **Step 2: Run to see it fail.** Run: `cargo test --locked setup::tests::place`. Expected: FAIL.
- [ ] **Step 3: Implement** `place`, `window.rs` (follow `src/lyrics_card/window.rs` for class registration, the render target, DPI and the thread-local window state), `open`/`close`/`hwnd`/`is_open`, `run_demo`, and the `--setup` arg in `main.rs`. `open` when already open must not replace the window's state (Review Focus 5).
- [ ] **Step 4: Run the tests.** Run: `cargo test --locked setup::`. Expected: PASS. Then `cargo build --locked` (debug) and, if it builds in reasonable time, `cargo run --locked -- --setup light id 0`, then `3`, then `dark en 5`: look at each and click through Welcome → Own → Next ×4 → Start. Report what was seen; if the build was not run, say so.
- [ ] **Step 5: Commit**

```bash
git add src/setup src/main.rs
git commit -m "feat(setup): the setup window and the --setup demo"
```

---

### Task 4: Island integration: first-run start, live apply, close, finish

**Files:**
- Modify: `src/app.rs`: startup (`config::load()` at ~565 → `load_with_kind()`, `request_access_then_onboard(hwnd)` at ~933), `struct App` (~1141), the window procedure's `WM_APP_*` arms (~12755), `onboard_if_needed` (~11498), `finish_onboarding` (~8672).

**Interfaces:**
- Consumes: Task 1 `Loaded`, `load_with_kind`, `first_run_due`, `system_lang`, `Run`, `start`, `actions_for`, `Event`, `take_event`, `WM_APP_SETUP`; Task 3 `OpenArgs`, `open`, `is_open`.
- Produces (app.rs): `fn open_setup(hwnd: HWND, first_run: bool)` (module-level, called outside `with_app`, like `open_settings`), used by Task 5.

App state: `setup_run: Option<setup::choices::Run>` and `dnd_hint_due: bool`.

Behaviour:
- Startup: `let (config, loaded) = config::load_with_kind();`. Where `request_access_then_onboard(hwnd)` runs today: if `setup::first_run_due(config.onboarding_done, loaded)` → `open_setup(hwnd, true)`; else set `dnd_hint_due = !onboarding_done` and call `request_access_then_onboard(hwnd)` as today.
- `open_setup(hwnd, first_run)`: in `with_app`: `run = setup::choices::start(app.setup_run.take(), &app.config, first_run)`; on a first run, when `setup::system_lang() != config.language`, `on_settings_action(Lang(..))`; build `OpenArgs` from the config, the theme, the notch display (`notch_monitor` / the displays the lyrics card uses) and `run.base.choices`, `screen: Welcome`. Then, outside `with_app`, `setup::open(args)`.
- `WM_APP_SETUP` → `take_event` → `deliver_setup_event(hwnd, e)`:
  - `Apply(c)`: for each `a` in `actions_for(&app.config, &run.base, &c)` → `app.on_settings_action(a)`.
  - `Lang(l)`: `on_settings_action(Lang(l))`.
  - `Close`: apply `actions_for(&config, &base, &base.choices)`, then end the run.
  - `Finish`: end the run.
  - End the run: `setup_run = None`; when it was a first run: `finish_onboarding()`, `dnd_hint_due = true`, then (outside `with_app`) `request_access_then_onboard(hwnd)`.
- `onboard_if_needed`: condition becomes `app.dnd_hint_due`; it shows the hint, clears `dnd_hint_due` and calls `finish_onboarding()` (unchanged otherwise).
- Shutdown: close the setup window with the island (`setup::close()` where the lyrics card is released).

- [ ] **Step 1: Write the failing test** (in `app.rs` tests if a pure helper is extracted, else in `setup::choices`): `deliver_order_for_a_first_run_finish` on a pure `fn end_actions(first_run: bool) -> (bool /*finish onboarding*/, bool /*dnd due*/, bool /*ask access*/)` returning `(true, true, true)` for a first run and `(false, false, false)` for a re-run.
- [ ] **Step 2: Run to see it fail.** Run: `cargo test --locked end_actions`. Expected: FAIL.
- [ ] **Step 3: Implement** the behaviour above.
- [ ] **Step 4: Run the tests.** Run: `cargo test --locked end_actions` and `cargo test --locked setup::` and `cargo test --locked whats_new::` (unchanged fresh-install silence). Expected: PASS. Then `cargo build --locked`.
- [ ] **Step 5: Commit**

```bash
git add src/app.rs src/setup
git commit -m "feat(setup): open the setup on a first run and apply its choices live"
```

---

### Task 5: Run it again: tray item and Settings → Umum row

**Files:**
- Modify: `src/ui/tray.rs` (`MenuCmd` ~71, `COMMANDS` ~102, the menu build ~332)
- Modify: `src/ui/settings_layout.rs` (`Hit` enum ~675, `general` ~4606: the Dasar card gets a third row), `src/ui/settings.rs` (`Action` ~128 and the hit → action map ~3439)
- Modify: `src/app.rs` (`MenuCmd` dispatch ~11828, `deliver_settings_action` ~11879, `on_settings_action`)

**Interfaces:**
- Consumes: Task 4 `open_setup(hwnd, false)`; Task 1 keys `MenuSetup`, `SetupRow`, `SetupRowDesc`, `SetupRun`.
- Produces: `MenuCmd::Setup` (right after `MenuCmd::Settings` in `COMMANDS` and in the menu), `Hit::RunSetup`, `Action::RunSetup`.

Behaviour: the tray item and the Settings button both call `open_setup(hwnd, false)` outside `with_app` (in `deliver_settings_action`, `RunSetup` is special-cased like `DndHelp`; `on_settings_action` gets an empty arm). The row is a `row_text` row (label `SetupRow`, description `SetupRowDesc`, a secondary button `SetupRun`), so Settings search indexes it with no list to update. If Umum no longer fits 720x520, Umum joins the scrolling sections and the viewport tests are updated to say so.

- [ ] **Step 1: Write the failing tests:**
  - `tray.rs`: `setup_item_follows_settings`: `COMMANDS[1] == MenuCmd::Setup` and its label is `MenuSetup`.
  - `settings_layout.rs`: `umum_has_the_setup_row`: the General layout's hits contain `Hit::RunSetup`, and its rect is inside the Dasar card (after the autostart row).
  - `settings_search.rs`: `search_finds_the_setup_row`: `find(&build_index(..), "setup")` returns the `SetupRow` entry in Umum (both languages), using the helpers the existing search tests use.
- [ ] **Step 2: Run to see them fail.** Run: `cargo test --locked setup_item_follows_settings`, `cargo test --locked umum_has_the_setup_row`, `cargo test --locked search_finds_the_setup_row`. Expected: FAIL.
- [ ] **Step 3: Implement** the item, the row, the action and the two dispatch points.
- [ ] **Step 4: Run the tests.** The three above plus `cargo test --locked settings_layout::` (Umum's card and viewport tests) and `cargo test --locked tray::`. Expected: PASS.
- [ ] **Step 5: Commit**

```bash
git add src/ui/tray.rs src/ui/settings_layout.rs src/ui/settings.rs src/ui/settings_search.rs src/app.rs
git commit -m "feat(setup): run the setup again from the tray and Settings → Umum"
```

---

## Order and dependencies

Task 1 → Task 2 → Task 3 → Task 4 → Task 5. Each needs the one before it (types, then layout, then the window's `open`, then `open_setup`), so they run one after another.

## Left for the finish (AGENTS.md step 5, not a coding task)

A memory note (`docs/memory/first-run-setup.md`, linked from the index, and `fresh-install-layout.md` / `whats-new.md` pointing to it) and README "First run" updated; the hand checks from the spec's "Not verified live".
