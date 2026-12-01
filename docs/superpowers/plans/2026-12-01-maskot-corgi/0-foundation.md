# Corgi mascot, part 0: Foundation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Master plan (contract, constraints, review focus, merge protocol): [../2026-12-01-maskot-corgi.md](../2026-12-01-maskot-corgi.md). Spec: `docs/superpowers/specs/2026-12-01-maskot-corgi-design.md`.

**Goal:** Add every shared corgi and Bandana name from the contract, with placeholder arms where art is missing, so tracks A, B, C and D can branch from a tree that builds and passes `cargo test --locked`.

**Branch:** `corgi` (integration), in the worktree `.claude/worktrees/corgi`, cut from `main` (at or after `1bffca3`).

**Depends on:** `main`.

**Placeholder vs real.** Real (tracks keep them as they are): every enum variant, config field and transfer key, `corgi_ink` values, `CORGI_HEAD`, `Surface::resolve` arms, i18n keys, the Settings and demo plumbing, the story variants and their `mascot` / `needs_clock` / `secs` / `warm`, `ACC_PER_ROW = 6`. Placeholder (a track replaces each, and the test that pins it): the corgi painter (head fill only, track A), `corgi_outline` and `mascot_box(Corgi)` (head only, no ears, track A), `peek_face(Corgi)` (plain fill, no marks, track A), the corgi `anchors` `left` / `right` / `band` (the falk's, track A), the Bandana pieces (the bow tie's geometry in raspberry, track B), the three stories' `shot` (rest, track D).

## Interfaces produced

```rust
// src/theme.rs
named_enum! { Mascot { Cat, Falk, Octopus, Corgi } }                 // stored "Corgi"
named_enum! { CorgiColor { Jeruk, Karamel, Merle, Krem } }           // default Jeruk
named_enum! { CatAccessory { None, Glasses, Bow, Nightcap, Scarf, Flower, Crown, Headphone, Sailor, Bowtie, Bandana } }
pub enum Coat { Cat(CatColor), Falk(FalkColor), Octopus(OctopusColor), Corgi(CorgiColor) }
impl Coat {
    pub fn from_parts(mascot: Mascot, cat: CatColor, falk: FalkColor, octopus: OctopusColor, corgi: CorgiColor) -> Coat;
    pub fn all_of(mascot: Mascot) -> Vec<Coat>;                       // Corgi: Jeruk, Karamel, Merle, Krem
}
// Surface::Auto.resolve(Coat::Corgi(c), true): Jeruk -> Night, Karamel -> Sea, Merle -> Night, Krem -> Plum

// src/config.rs
pub corgi_color: CorgiColor            // lenient (fn corgi_color), Default Jeruk, copied in merge_owned
// src/config_transfer.rs: EXPORTED contains "corgi_color" (after "octopus_color")

// src/ui/cat_style.rs
pub struct CatLook { pub mascot: Mascot, pub color: CatColor, pub falk: FalkColor,
                     pub octopus: OctopusColor, pub corgi: CorgiColor, pub accessory: CatAccessory }
// CatLook::of fills corgi from cfg.corgi_color; head_rgb() of a corgi = corgi_ink(corgi).head
// anchors(Mascot::Corgi) == Anchors { top: (32.0, 26.5), left: (20.0, 29.0), right: (44.0, 29.0),
//     band: (48.5, 53.5), tie: (32.0, 58.0), hp: (7.0, 57.0, 42.0, 16.4), eye_lift: 0.0 }
const BANDANA_DOT: u32 = 0xF07A9A;     // private; RASPBERRY (0xD23F6A) already exists
// pieces(m, CatAccessory::Bandana): PLACEHOLDER, the bow tie's three pieces at anchors(m).tie,
//     wings RASPBERRY, knot BANDANA_DOT. face_wears / face_half / face_pieces treat Bandana as Bowtie.

// src/ui/mascot.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorgiInk { pub head: u32, pub inner: u32, pub white: u32, pub nose: u32,
                      pub patch: Option<u32>, pub blush: u32, pub fold: u32 }
pub fn corgi_ink(c: CorgiColor) -> CorgiInk;
pub const CORGI_HEAD: &[Seg];                                        // the spec's head path
pub fn corgi_outline(expr: Expr, pose: &Pose) -> Vec<(f32, f32)>;    // PLACEHOLDER: head samples only
// MascotShape::CorgiHead (cached path of CORGI_HEAD)
impl RobotPainter {
    pub(super) fn paint_corgi_body(&self, rt: &ID2D1RenderTarget, brush: &ID2D1SolidColorBrush,
        coat: CorgiColor, world: &Matrix3x2, alpha: f32);            // PLACEHOLDER: head fill
}
// mascot_box(Mascot::Corgi, ..): PLACEHOLDER x 7..57, y 26.5..58.5

// src/ui/notch_colour.rs: tint(Corgi) = corgi_ink(look.corgi).head
// src/ui/peek_face.rs: peek_face(Corgi) = PLACEHOLDER plain(head, look.eye_rgb(), None)

// src/i18n.rs
Key::MascotCorgi, Key::CorgiColorJeruk, Key::CorgiColorKaramel, Key::CorgiColorMerle,
Key::CorgiColorKrem, Key::AccBandana

// src/ui/play/trigger.rs
pub enum Story { /* the ten */, Zoomies, AmbilAngka, PantatLubang }   // mascot() Corgi
pub(crate) const ALL: [Story; 13];
// needs_clock: AmbilAngka only of the three; secs 8.6, 8.6, 7.6; warm(Mascot::Corgi) = Zoomies
// src/ui/play/stories/mod.rs: ready() unchanged (the three stay out);
//     shot(Zoomies | AmbilAngka | PantatLubang, stage) = PLACEHOLDER Shot::rest(stage.style, stage.shape)

// Settings
settings_layout::Hit::CorgiColor(CorgiColor);  settings::Action::CorgiColor(CorgiColor)  // = SettingsAction
settings::Model { .., pub corgi_color: CorgiColor, .. };  settings_layout::State { .., pub corgi_color: CorgiColor, .. }
// coat_key(Coat::Corgi(c)) -> Key::CorgiColor*, coat_hit(Coat::Corgi(c)) -> Hit::CorgiColor(c),
// mascot_key(Mascot::Corgi) -> Key::MascotCorgi, accessory_key(Bandana) -> Key::AccBandana
// ACC_PER_ROW = 6 (11 tiles: 6 + 5 when narrow, one row when they fit)

// Demo: DI_CORGI_COLOR (jeruk, karamel, merle, krem) -> CatLook.corgi in demo_look
```

## Gotchas (from the memory notes)

- Never run `cargo fmt` ([[repo-not-rustfmt-clean]]); format new lines by hand like the code around them.
- After every full `cargo test --locked`, `rm -rf target/test-tmp` ([[test-tmp-leak]]). The `app::record` test that probes `Z:\no\such\drive` fails on a PC with a Z: drive; that is the environment, not this change.
- Painter tests render through WIC, never a window ([[test-spawns-no-window]]).
- Append enum variants, never reorder (stored names, `named_enum!` index order).
- Every compile error in a task is an exhaustive `match` the task must answer. The tasks name every site found at `1bffca3`; if the compiler names one more, put the corgi (or Bandana) arm next to the octopus (or Bowtie) arm with the value this plan gives for the same function, and note the file:line in the commit message.

## Left to the tracks (silent sites the foundation does not break)

- **Track A:** `robot.rs:2819` `waves = mascot != Mascot::Cat` and `robot.rs:2852` in `moving()` (until A, the corgi gets the greeting wave's `waving` and frame clock while its placeholder draws no paw); `robot.rs:1517` paws `look.mascot == Mascot::Cat`; `robot.rs:883` `face_coat` wildcard (Merle patches); `peek_face(Corgi)` marks and the pale edge; `mascot_box` / `corgi_outline` ears; `anchors(Corgi)` `left` / `right` / `band`; the Scarf branch `m == Mascot::Falk` (`cat_style.rs:552`) and Nightcap tip (`:518`); `settings_controls.rs:1347` Merle swatch patch; `render.rs:1644` `paint_all_colors_sheet` `[Cat, Falk, Octopus]` (and its 2 rows for 15 coats); `settings_layout.rs:8650, 8816` (Falk-only rows); demo scene `maskot-corgi`.
- **Track B:** real Bandana pieces for every mascot and on the face notch (replaces `the_bandana_placeholder_is_the_bow_tie_in_raspberry`); clamp tuning. The Settings accessory rows are done here (Task 0.5) because adding the eleventh tile breaks the Maskot page test; track B only checks them.
- **Track D:** `stories::ready()` gains the three; `shot()` dispatches to `zoomies.rs`, `ambil_angka.rs`, `pantat_lubang.rs`; remove the `Mascot::Corgi` skip in `every_story_is_ready` and the test `the_corgi_stories_rest_until_their_timelines_land`; flip the pool assertions in `the_corgi_owns_three_stories_that_wait_for_their_timelines`; the hardcoded `[Mascot::Cat, Mascot::Falk, Mascot::Octopus]` arrays in `trigger.rs` tests (`:234, :245, :255, :264, :275, :321, :341`) become `Mascot::ALL`; `settings_layout.rs:8771` `[Cat, Octopus, Falk]` gains `Corgi` (it asserts `has_ready`).

---

### Task 0.1: Corgi coats and head shape as data

**Files:**
- Modify: `src/theme.rs:135-146` (new `named_enum!` after `OctopusColor`)
- Modify: `src/ui/mascot.rs:19` (import), after `octopus_rgb` (`:344-351`): `CorgiInk`, `corgi_ink`, `CORGI_HEAD`
- Test: `src/theme.rs` tests (`:673`), `src/ui/mascot.rs` tests (`:635`)

**Interfaces:**
- Consumes: `named_enum!`, `mix` (`mascot.rs`), `sample` (`mascot.rs:164`), `Seg`.
- Produces: `CorgiColor`, `CorgiInk`, `corgi_ink(c: CorgiColor) -> CorgiInk`, `CORGI_HEAD: &[Seg]`.

- [ ] **Step 1: Write the failing tests**

In `theme.rs` tests:

```rust
#[test]
fn corgi_coats_keep_their_stored_names() {
    let names: Vec<_> = CorgiColor::ALL.iter().map(|c| c.name()).collect();
    assert_eq!(names, ["Jeruk", "Karamel", "Merle", "Krem"]);
    assert_eq!(CorgiColor::default(), CorgiColor::Jeruk);
    assert_eq!(CorgiColor::from_name("merle"), Some(CorgiColor::Merle));
    assert_eq!(CorgiColor::from_name("Pudel"), None);
}
```

In `mascot.rs` tests:

```rust
#[test]
fn corgi_coats_are_the_specs() {
    use CorgiColor::*;
    let ink = |head, inner, white, patch: Option<u32>| CorgiInk {
        head,
        inner,
        white,
        nose: 0x33231C,
        patch,
        blush: mix(head, 0xE8607A, 0.5),
        fold: mix(patch.unwrap_or(head), 0x000000, 0.14),
    };
    assert_eq!(corgi_ink(Jeruk), ink(0xF5873A, 0xFFC2A2, 0xFFFAF3, None));
    assert_eq!(corgi_ink(Karamel), ink(0xDB9450, 0xF6C99E, 0xFFF8EE, None));
    assert_eq!(corgi_ink(Merle), ink(0xA9B4C6, 0xEFC3C9, 0xFFFAF3, Some(0x4A5168)));
    assert_eq!(corgi_ink(Krem), ink(0xEEC68C, 0xFFC4B4, 0xFFFBF4, None));
    // The two mixes, pinned: (blush, folded ear flap) per coat.
    let mixed = [Jeruk, Karamel, Merle, Krem].map(|c| (corgi_ink(c).blush, corgi_ink(c).fold));
    assert_eq!(
        mixed,
        [(0xEF745A, 0xD37432), (0xE27A65, 0xBC7F45), (0xC98AA0, 0x404659), (0xEB9383, 0xCDAA78)]
    );
}

#[test]
fn the_corgi_head_is_round_and_widest_low() {
    let mut pts = Vec::new();
    sample(CORGI_HEAD, 16, &mut pts);
    let (l, t, r, b) = pts.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, p| {
        (a.0.min(p.0), a.1.min(p.1), a.2.max(p.0), a.3.max(p.1))
    });
    assert!((l - 7.0).abs() < 0.01 && (r - 57.0).abs() < 0.01, "{l}..{r}");
    assert!((t - 26.5).abs() < 0.01 && (b - 58.5).abs() < 0.01, "{t}..{b}");
}
```

- [ ] **Step 2: Run** `cargo test --locked corgi` . Expected: FAIL to compile (`cannot find type CorgiColor`, `cannot find function corgi_ink`, `cannot find value CORGI_HEAD`).
- [ ] **Step 3: Implement**
  - `theme.rs`, after `OctopusColor`: `named_enum! { /// The corgi's coat. Stored names; the labels are i18n keys ("Merle" shows as "Merle biru"). CorgiColor { Jeruk, Karamel, Merle, Krem } }`.
  - `mascot.rs`: `use crate::theme::{CorgiColor, FalkColor, Mascot, OctopusColor};`. `CorgiInk` exactly as in "Interfaces produced", with `#[cfg_attr(not(test), allow(dead_code))]` and a doc line saying track A paints `inner`, `white`, `nose`, `patch`, `blush` and `fold`. `corgi_ink` returns per coat: head / inner / white from the spec table (Jeruk `0xF5873A / 0xFFC2A2 / 0xFFFAF3`, Karamel `0xDB9450 / 0xF6C99E / 0xFFF8EE`, Merle `0xA9B4C6 / 0xEFC3C9 / 0xFFFAF3`, Krem `0xEEC68C / 0xFFC4B4 / 0xFFFBF4`), `nose: 0x33231C`, `patch: Some(0x4A5168)` for Merle only, `blush: mix(head, 0xE8607A, 0.5)`, `fold: mix(patch.unwrap_or(head), 0x000000, 0.14)`.
  - `CORGI_HEAD` (the spec's `M7 44Q7 26.5 32 26.5Q57 26.5 57 44Q57 51 51 55Q44 58.5 32 58.5Q20 58.5 13 55Q7 51 7 44Z`):
    ```rust
    pub const CORGI_HEAD: &[Seg] = &[
        Seg::Move(7.0, 44.0),
        Seg::Quad(7.0, 26.5, 32.0, 26.5),
        Seg::Quad(57.0, 26.5, 57.0, 44.0),
        Seg::Quad(57.0, 51.0, 51.0, 55.0),
        Seg::Quad(44.0, 58.5, 32.0, 58.5),
        Seg::Quad(20.0, 58.5, 13.0, 55.0),
        Seg::Quad(7.0, 51.0, 7.0, 44.0),
        Seg::Close,
    ];
    ```
    (Unused outside tests until Task 0.4: give it `#[cfg_attr(not(test), allow(dead_code))]` here and drop the attribute in Task 0.4.)
- [ ] **Step 4: Run** `cargo test --locked corgi`. Expected: PASS (3 tests). Then `cargo test --locked` green; `rm -rf target/test-tmp`.
- [ ] **Step 5: Commit**
  ```
  git add src/theme.rs src/ui/mascot.rs
  git commit -m "feat(corgi): corgi coats and head shape as data

  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
  ```

---

### Task 0.2: The corgi coat in config and settings transfer

**Files:**
- Modify: `src/config.rs:13-15` (import), `:231-235` (field after `octopus_color`), `:553-559` (reader after `octopus_color`), `:859-861` (`Default`), `:1016-1018` (`merge_owned`)
- Modify: `src/config_transfer.rs:63` (`EXPORTED`, after `"octopus_color"`)
- Test: `src/config.rs` tests (`round_trips_through_json` literal `:1428-1431` and merge assertion `:1536-1540`; two new tests after `mascot_keys_are_lenient_and_default_to_the_cat` `:3279`), `src/config_transfer.rs` tests

**Interfaces:**
- Consumes: `CorgiColor` (Task 0.1).
- Produces: `Config.corgi_color: CorgiColor`; `fn corgi_color<'de, D: Deserializer<'de>>(d: D) -> Result<CorgiColor, D::Error>` (private, `cat_color`'s shape); `"corgi_color"` in `EXPORTED`.

- [ ] **Step 1: Write the failing tests**

In `config.rs` tests (add `CorgiColor` to the test module's theme import if it does not come through `use super::*`):

```rust
#[test]
fn the_corgi_coat_is_lenient_and_belongs_to_the_island() {
    assert_eq!(Config::default().corgi_color, CorgiColor::Jeruk);
    for (json, want) in [
        (r#"{"corgi_color":"Merle"}"#, CorgiColor::Merle),
        (r#"{"corgi_color":"krem"}"#, CorgiColor::Krem),
        (r#"{"corgi_color":"Pudel"}"#, CorgiColor::Jeruk),
        (r#"{"corgi_color":3}"#, CorgiColor::Jeruk),
        (r#"{"corgi_color":null}"#, CorgiColor::Jeruk),
        (r#"{}"#, CorgiColor::Jeruk),
    ] {
        assert_eq!(parse(json).corgi_color, want, "{json}");
    }
    let mem = Config { corgi_color: CorgiColor::Karamel, ..Config::default() };
    assert_eq!(merge_owned(Config::default(), &mem).corgi_color, CorgiColor::Karamel);
    let json = serde_json::to_string(&mem).unwrap();
    assert!(json.contains(r#""corgi_color":"Karamel""#), "{json}");
}

/// Review focus (downgrade): a config this version writes with the corgi,
/// read by a Vale that does not know "Corgi", "Bandana" or "corgi_color".
/// That reader reads unknown names leniently, field by field, as this one
/// does, so names this version does not know stand in for them: the
/// mascot falls back to the cat, the accessory to none, and nothing else
/// resets.
#[test]
fn a_mascot_or_coat_this_version_does_not_know_falls_back_alone() {
    let c = parse(
        r#"{"mascot":"Dachshund","corgi_color":"Pudel","cat_accessory":"Kalung",
            "cat_color":"Calico","falk_color":"Grey","octopus_color":"Blue",
            "notch_width":250,"accent":"Plum"}"#,
    );
    assert_eq!(
        (c.mascot, c.corgi_color, c.cat_accessory),
        (Mascot::Cat, CorgiColor::Jeruk, CatAccessory::None)
    );
    assert_eq!(
        (c.cat_color, c.falk_color, c.octopus_color),
        (CatColor::Calico, FalkColor::Grey, OctopusColor::Blue)
    );
    assert_eq!((c.notch_width, c.accent), (250, Accent::Plum));
}
```

In `round_trips_through_json`: add `corgi_color: CorgiColor::Merle,` after `octopus_color: OctopusColor::Blue,` and extend the merge assertion to `(merged.mascot, merged.falk_color, merged.octopus_color, merged.corgi_color)` == `(Mascot::Octopus, FalkColor::Grey, OctopusColor::Blue, CorgiColor::Merle)`.

In `config_transfer.rs` tests:

```rust
#[test]
fn the_corgi_coat_travels_with_the_mascot() {
    let cfg = Config { corgi_color: crate::theme::CorgiColor::Merle, ..Config::default() };
    assert_eq!(general_settings(&cfg)["corgi_color"], "Merle");
}
```

- [ ] **Step 2: Run** `cargo test --locked corgi_co` then `cargo test --locked does_not_know_falls_back`. Expected: FAIL to compile (`no field corgi_color on Config`).
- [ ] **Step 3: Implement**
  - Field after `octopus_color`: doc `/// The corgi's coat. A bad value reads as Jeruk.`, `#[serde(default, deserialize_with = "corgi_color")] pub corgi_color: CorgiColor,`.
  - Reader `corgi_color` after `octopus_color` (`:553-559`), same body with `CorgiColor::from_name`; doc `/// A corgi coat name; anything else is Jeruk.`
  - `Default`: `corgi_color: CorgiColor::Jeruk,` after `octopus_color`. `merge_owned`: `corgi_color: mem.corgi_color,` after `octopus_color`.
  - `config_transfer.rs` `EXPORTED`: `"corgi_color",` after `"octopus_color",`.
- [ ] **Step 4: Run** the two filters again. Expected: PASS; `cargo test --locked every_config_key_is_classified` PASS. Then `cargo test --locked` green; `rm -rf target/test-tmp`.
- [ ] **Step 5: Commit**
  ```
  git add src/config.rs src/config_transfer.rs
  git commit -m "feat(corgi): corgi_color in config, lenient, island-owned, exported

  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
  ```

---

### Task 0.3: The corgi coat in the look, Settings actions and the demo

**Files:**
- Modify: `src/ui/cat_style.rs:21` (import), `:44-51` (`CatLook`), `:81-89` (`CatLook::of`)
- Modify: `src/ui/settings.rs:105` (import), `:186-192` (`Action`), `:606-611` (`Model` field), `:659-668` (`Model::apply`), `:706-711` (`from_config`), `:1855-1860` (`state()`), `:2281-2287` (preview look), `:2795-2799` (Hit to Action), `:3193-3197` ("current choice again"), `:5008-5012` (island-applied list)
- Modify: `src/ui/settings_layout.rs:32` (import), `:452-458` (`Hit`), `:1546-1548` (`State` field), test `states()` literal `:6663-6672`
- Modify: `src/app.rs:7379-7383` (`SettingsAction::CorgiColor` arm)
- Modify: `src/ui/demo.rs:65-72` (header doc), `:2698-2709` (`demo_look`)
- Test: `src/ui/cat_style.rs` tests, `src/ui/settings.rs` tests (`:5396`), `src/ui/demo.rs` `demo_look_reads_the_mascot_env` (`:5938-5967`), `src/ui/dirty.rs:501-502`

**Interfaces:**
- Consumes: `CorgiColor` (0.1), `Config.corgi_color` (0.2).
- Produces: `CatLook.corgi: CorgiColor`; `Action::CorgiColor(CorgiColor)` (the app's `SettingsAction::CorgiColor`); `Hit::CorgiColor(CorgiColor)`; `Model.corgi_color`, `State.corgi_color`; `DI_CORGI_COLOR`.

- [ ] **Step 1: Write the failing tests**

`cat_style.rs` tests:

```rust
#[test]
fn the_look_carries_the_corgi_coat() {
    use crate::theme::CorgiColor;
    let cfg = Config { corgi_color: CorgiColor::Merle, ..Config::default() };
    assert_eq!(CatLook::of(&cfg).corgi, CorgiColor::Merle);
    assert_eq!(CatLook::default().corgi, CorgiColor::Jeruk);
}
```

`settings.rs` tests:

```rust
#[test]
fn picking_a_corgi_coat_keeps_the_other_coats() {
    let cfg = crate::config::Config {
        corgi_color: CorgiColor::Krem,
        falk_color: FalkColor::Grey,
        ..crate::config::Config::default()
    };
    let mut m = Model::from_config(&cfg);
    assert_eq!(m.corgi_color, CorgiColor::Krem);
    assert!(m.apply(Action::CorgiColor(CorgiColor::Merle)));
    assert_eq!(
        (m.corgi_color, m.falk_color, m.cat_color, m.mascot),
        (CorgiColor::Merle, FalkColor::Grey, CatColor::Terracotta, Mascot::Cat)
    );
}
```

`demo.rs` `demo_look_reads_the_mascot_env`: add `("DI_CORGI_COLOR", "merle")` to the second env list and `assert_eq!(look.corgi, CorgiColor::Merle);`; add `("DI_CORGI_COLOR", "pudel")` to the "unknown" list (it must still equal `CatLook::default()`).

`dirty.rs:502`: add `Box::new(|d| d.cat.corgi = crate::theme::CorgiColor::Merle),` (a corgi coat change redraws in full).

- [ ] **Step 2: Run** `cargo test --locked the_look_carries_the_corgi_coat` and `cargo test --locked picking_a_corgi_coat`. Expected: FAIL to compile (`no field corgi on CatLook`, `no variant CorgiColor on Action`).
- [ ] **Step 3: Implement**
  - `CatLook`: `pub corgi: CorgiColor,` after `octopus`; `CatLook::of`: `corgi: cfg.corgi_color,`. The other full `CatLook { .. }` literals: `demo_look` (`corgi: CorgiColor::from_name(&get("DI_CORGI_COLOR")).unwrap_or_default(),` after `octopus`) and the Settings preview look (`corgi: self.model.corgi_color,`). Doc of `demo_look` and the module header (`:65-72`) name `DI_CORGI_COLOR=merle` (`jeruk`, `karamel`, `merle`, `krem`) next to `DI_OCTOPUS_COLOR`.
  - `settings.rs`: `Action::CorgiColor(CorgiColor)` after `OctopusColor` (doc above it now says "shared by all four"); `Model.corgi_color: CorgiColor` after `octopus_color`; `apply`: `Action::CorgiColor(v) => self.corgi_color = v,`; `from_config`: `corgi_color: cfg.corgi_color,`; `state()`: `corgi_color: m.corgi_color,`; click: `Hit::CorgiColor(v) if v != m.corgi_color => post(Action::CorgiColor(v)),` after the octopus line; `| Hit::CorgiColor(_)` after `| Hit::OctopusColor(_)` (`:3196`); `| Action::CorgiColor(_)` after `| Action::OctopusColor(_)` (`:5011`).
  - `settings_layout.rs`: `Hit::CorgiColor(CorgiColor)` after `OctopusColor`; `State.corgi_color: CorgiColor` after `octopus_color`; `states()` literal: `corgi_color: if locked { CorgiColor::Krem } else { CorgiColor::Jeruk },` after `octopus_color`.
  - `app.rs`, after the `OctopusColor` arm: `SettingsAction::CorgiColor(color) => { self.config.corgi_color = color; self.save_config(); self.draw(now); }`.
  - Any other exhaustive match on `Hit` or `Action` the compiler names: `CorgiColor` next to `OctopusColor` in the same arm.
  - Imports: `CorgiColor` from `crate::theme` wherever these lines name it (`cat_style.rs`, `settings.rs`, `settings_layout.rs`, `demo.rs`, and the test modules that use it).
  - `CatLook.corgi` is read only by tests until Task 0.4 (`head_rgb`); a dead-code warning in the release build until then is expected.
- [ ] **Step 4: Run** the two filters, then `cargo test --locked demo_look_reads_the_mascot_env` and `cargo test --locked plan_is_full_when_any_signature_field_differs`. Expected: PASS. Then `cargo test --locked` green; `rm -rf target/test-tmp`.
- [ ] **Step 5: Commit**
  ```
  git add src/ui/cat_style.rs src/ui/settings.rs src/ui/settings_layout.rs src/app.rs src/ui/demo.rs src/ui/dirty.rs
  git commit -m "feat(corgi): corgi coat in the look, Settings actions and DI_CORGI_COLOR

  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
  ```

---

### Task 0.4: Mascot::Corgi with its coat, a placeholder head and its story slots

One task because the compiler couples it: `Coat::from_parts(Mascot::Corgi, ..)` needs `Coat::Corgi`, every exhaustive `match` on `Mascot` and `Coat` needs an arm, and `Story::warm(Mascot::Corgi)` needs a corgi story whose `mascot()` is `Mascot::Corgi`.

**Files:**
- Modify: `src/theme.rs:122-125` (`Mascot`), `:149-184` (`Coat`, `of`, `from_parts`, `all_of`), `:243-266` (`resolve` and its doc)
- Modify: `src/ui/cat_style.rs:92-104` (`head_rgb`), `:230-263` (`anchors`)
- Modify: `src/ui/mascot.rs` (`corgi_outline` after `octopus_outline` `:375`; `mascot_box` `:405-426`; `MascotShape` `:432-461`; `paint_corgi_body` after `paint_octopus_body` `:588`)
- Modify: `src/ui/robot.rs:1394-1456` (paint dispatch)
- Modify: `src/ui/notch_colour.rs:53-70` (`tint`), `src/ui/peek_face.rs:102-146` (`peek_face`)
- Modify: `src/ui/settings_layout.rs:2796-2824` (`mascot_key`, `coat_key`, `coat_hit`), `src/ui/settings_controls.rs:1343-1347` (`coat_swatch`), `:1371` (`mascot_tile`), `src/ui/settings.rs:653` and `src/ui/settings_layout.rs:1505` (`coat()`), `src/ui/demo.rs:2983`, `src/ui/render.rs:5864-5894` (`coat_look`, `coat_name`)
- Modify: `src/i18n.rs:1299` and `:1306` (keys)
- Modify: `src/ui/play/trigger.rs:26-92`, `src/ui/play/stories/mod.rs:561-577` (`shot`)
- Test: `src/theme.rs:861-903`, `src/config.rs` tests, `src/ui/cat_style.rs` (`every_coat` `:1936-1949`, count `:1985`, `accessory_paths_are_built_once` `:2466-2475`), `src/ui/mascot.rs` tests (`:915-922` and new), `src/ui/geometry.rs:1941-1979` (`body_outline`), `src/ui/notch_colour.rs:191-260`, `src/ui/peek_face.rs:270-311`, `src/i18n.rs:5325-5357`, `src/ui/settings.rs:5396-5408`, `src/ui/settings_layout.rs:12696-12782`, `src/ui/play/trigger.rs:300-322, :473-522`, `src/ui/play/stories/mod.rs:1233-1244`

**Interfaces:**
- Consumes: Tasks 0.1 to 0.3.
- Produces: `Mascot::Corgi`, `Coat::Corgi`, `Coat::from_parts` (5 args), the `resolve` arms, `anchors(Mascot::Corgi)`, `corgi_outline`, `MascotShape::CorgiHead`, `paint_corgi_body`, the corgi arms of `mascot_box` / `tint` / `peek_face` / `coat_look`, `Key::MascotCorgi` and the four `Key::CorgiColor*`, `Story::{Zoomies, AmbilAngka, PantatLubang}`, `ALL: [Story; 13]` (all as in "Interfaces produced").

- [ ] **Step 1: Write the failing tests**

`theme.rs`: in `each_mascot_has_its_own_coat` use five arguments and the corgi:

```rust
let (cat, falk, oct, corgi) = (CatColor::Black, FalkColor::Grey, OctopusColor::Blue, CorgiColor::Merle);
assert_eq!(Coat::from_parts(Mascot::Cat, cat, falk, oct, corgi), Cat(cat));
assert_eq!(Coat::from_parts(Mascot::Falk, cat, falk, oct, corgi), Falk(falk));
assert_eq!(Coat::from_parts(Mascot::Octopus, cat, falk, oct, corgi), Octopus(oct));
assert_eq!(Coat::from_parts(Mascot::Corgi, cat, falk, oct, corgi), Corgi(corgi));
assert_eq!(counts.collect::<Vec<_>>(), [4, 3, 4, 4]);
// the `own` match gains `| (Mascot::Corgi, Corgi(_))`
let names: Vec<_> = Mascot::ALL.iter().map(|m| m.name()).collect();
assert_eq!(names, ["Cat", "Falk", "Octopus", "Corgi"]);
```

and in `auto_follows_every_mascots_coat` add to `cases`:

```rust
(Corgi(CorgiColor::Jeruk), Surface::Night),
(Corgi(CorgiColor::Karamel), Surface::Sea),
(Corgi(CorgiColor::Merle), Surface::Night),
(Corgi(CorgiColor::Krem), Surface::Plum),
```

`config.rs` (the review focus, the other half: this version reads its own corgi whole):

```rust
#[test]
fn a_corgi_config_reads_back_whole() {
    use crate::theme::Coat;
    let c = parse(
        r#"{"mascot":"Corgi","corgi_color":"Merle","cat_color":"Calico","falk_color":"Grey","notch_width":250}"#,
    );
    assert_eq!((c.mascot, Coat::of(&c)), (Mascot::Corgi, Coat::Corgi(CorgiColor::Merle)));
    assert_eq!((c.cat_color, c.falk_color, c.notch_width), (CatColor::Calico, FalkColor::Grey, 250));
    let c = parse(r#"{"mascot":"corgi","corgi_color":"Pudel"}"#);
    assert_eq!(Coat::of(&c), Coat::Corgi(CorgiColor::Jeruk));
}
```

`cat_style.rs`:

```rust
#[test]
fn the_corgi_wears_things_on_its_own_anchors() {
    use crate::theme::CorgiColor;
    assert_eq!(
        anchors(Mascot::Corgi),
        Anchors {
            top: (32.0, 26.5),
            left: (20.0, 29.0),
            right: (44.0, 29.0),
            band: (48.5, 53.5),
            tie: (32.0, 58.0),
            hp: (7.0, 57.0, 42.0, 16.4),
            eye_lift: 0.0,
        }
    );
    let look = CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Krem, ..CatLook::default() };
    assert_eq!((look.head_rgb(), look.eye_rgb(), look.rim()), (0xEEC68C, 0x17120F, None));
}
```

Silent counts this task breaks: `every_coat` (`:1936`) gains `crate::theme::Coat::Corgi(x) => l.corgi = x`, and `assert_eq!(coats.len(), 11)` (`:1985`) becomes `15`; `accessory_paths_are_built_once` `27` becomes `36` (four mascots times nine accessories).

`mascot.rs` (add `fn corgi(c: CorgiColor) -> CatLook { CatLook { mascot: Mascot::Corgi, corgi: c, ..CatLook::default() } }` next to `falk` / `octopus`):

```rust
/// Foundation placeholder: the head in the coat and the shared eyes, the
/// halo box the head's. Track A replaces this test with the real painter's.
#[test]
fn the_corgi_placeholder_paints_its_head_in_the_coat() {
    let img = render(corgi(CorgiColor::Jeruk), Expr::Idle, Pose::default());
    assert_near(px(&img, 32, 52), 0xF5873A);
    assert_near(px(&img, 12, 44), 0xF5873A);
    assert_near(px(&img, 24, 40), 0x17120F); // an eye
    let merle = render(corgi(CorgiColor::Merle), Expr::Idle, Pose::default());
    assert_near(px(&merle, 32, 52), 0xA9B4C6);
    let area = Rect { x: 0.0, y: 0.0, w: 64.0, h: 64.0 };
    let (b, _) = mascot_box(Mascot::Corgi, area, Expr::Idle, &Pose::default());
    assert_eq!((b.x, b.y, b.w, b.h), (7.0, 26.5, 50.0, 32.0));
}
```

and `the_octopus_marks_are_espresso_and_nothing_wears_the_black_cats_rim` (`:919`) loops `Mascot::ALL.iter().copied().filter(|m| *m != Mascot::Cat)` instead of `[Mascot::Falk, Mascot::Octopus]`.

`notch_colour.rs`: `looks()` gains `Coat::Corgi(x) => l.corgi = x`; `there_are_eleven_coats_and_six_surfaces` becomes `there_are_fifteen_coats_and_six_surfaces` with `15`; `the_tint_table_matches_the_spec` adds:

```rust
for c in CorgiColor::ALL {
    let l = CatLook { mascot: Mascot::Corgi, corgi: *c, ..CatLook::default() };
    assert_eq!(on(l), crate::ui::mascot::corgi_ink(*c).head);
}
```

`peek_face.rs`: in the per-coat test add (placeholder, track A replaces it):

```rust
for &corgi in CorgiColor::ALL {
    let f = peek_face(CatLook { corgi, ..look(Mascot::Corgi) }, SURFACE);
    eq(&f, corgi_ink(corgi).head, EYES_DARK, None);
    assert!(f.face_marks.is_empty() && f.coat_marks.is_empty());
}
```

and `the_accessory_does_not_change_the_face` (`:309`) loops `Mascot::ALL`.

`i18n.rs` `the_labels_say_maskot`:

```rust
assert_eq!(both(Key::MascotCorgi), ["Corgi", "Corgi"]);
assert_eq!(both(Key::CorgiColorJeruk), ["Jeruk", "Orange"]);
assert_eq!(both(Key::CorgiColorKaramel), ["Karamel", "Caramel"]);
assert_eq!(both(Key::CorgiColorMerle), ["Merle biru", "Blue merle"]);
assert_eq!(both(Key::CorgiColorKrem), ["Krem", "Cream"]);
```

`settings.rs` `picking_a_mascot_keeps_each_coat`, at the end:

```rust
m.apply(Action::CorgiColor(CorgiColor::Merle));
m.apply(Action::Mascot(Mascot::Corgi));
assert_eq!(m.coat(), Coat::Corgi(CorgiColor::Merle));
m.apply(Action::Mascot(Mascot::Octopus));
assert_eq!(m.coat(), Coat::Octopus(OctopusColor::Red));
```

`settings_layout.rs` `the_maskot_page_offers_three_mascots_and_their_coats`, renamed `the_maskot_page_offers_every_mascot_and_its_coats`: `assert_eq!(tiles.len(), Mascot::ALL.len());`, `Mascot::Corgi => 4` in `want`, `corgi_color: CorgiColor::Merle,` in the `State` literal, and `Hit::CorgiColor(_)` in the "Off" `matches!`.

`trigger.rs`:

```rust
#[test]
fn the_corgi_owns_three_stories_that_wait_for_their_timelines() {
    let corgi = [Story::Zoomies, Story::AmbilAngka, Story::PantatLubang];
    assert!(corgi.iter().all(|s| s.mascot() == Mascot::Corgi));
    assert_eq!(owned(Mascot::Corgi, true), corgi.to_vec());
    assert_eq!(owned(Mascot::Corgi, false), vec![Story::Zoomies, Story::PantatLubang]);
    assert_eq!(corgi.map(Story::secs), [8.6, 8.6, 7.6]);
    assert_eq!(Story::warm(Mascot::Corgi), Story::Zoomies);
    // Not ready until track D: no pool, so the corgi never plays yet.
    for clock_on in [true, false] {
        assert!(pool(Mascot::Corgi, clock_on).is_empty(), "clock_on={clock_on}");
        assert!(!has_ready(Mascot::Corgi, clock_on), "clock_on={clock_on}");
    }
}
```

and, broken by the new variants: `each_story_lasts_as_long_as_the_mockup` expects `[7.8, 8.6, 8.4, 8.4, 7.6, 7.8, 7.4, 7.6, 7.8, 7.9, 8.6, 8.6, 7.6]`; `all_holds_every_story_once` gains `Story::Zoomies => 10, Story::AmbilAngka => 11, Story::PantatLubang => 12` and `[0; 13]` / `[1; 13]`; `the_clock_stories_are_exactly_the_four_with_digits` becomes `the_clock_stories_are_exactly_the_five_with_digits`, filters `ALL` instead of its local list and expects `[Story::BantalAngka, Story::PianoEkor, Story::PenasaranJam, Story::MalingAngka, Story::AmbilAngka]`.

`stories/mod.rs`: `every_story_is_ready` iterates `crate::ui::play::trigger::ALL.into_iter().filter(|s| s.mascot() != Mascot::Corgi)` (comment: track D removes the filter; the comment "All ten" becomes "All but the corgi's three"), and:

```rust
/// Foundation placeholder: track D gives each its timeline and removes this.
#[test]
fn the_corgi_stories_rest_until_their_timelines_land() {
    let look = CatLook { mascot: Mascot::Corgi, ..Default::default() };
    for style in [Style::Pill, Style::Notch] {
        let s = crate::ui::play::testing::shape(style, 190.0, 34.0);
        for story in [Story::Zoomies, Story::AmbilAngka, Story::PantatLubang] {
            assert!(!ready(story), "{story:?}");
            let beat = Beat { spread: 1.0, alpha: 1.0, t: story.secs() / 2.0, cut_at: None };
            assert_eq!(shot(story, &Stage::idle(style, s, beat, look, true)), Shot::rest(style, s));
        }
    }
}
```

- [ ] **Step 2: Run** `cargo test --locked corgi`. Expected: FAIL to compile (`no variant Corgi in Mascot`, `no variant Corgi in Coat`, `no variant Zoomies`, `this function takes 4 arguments but 5 were supplied`).
- [ ] **Step 3: Implement**
  - `theme.rs`: `Mascot { Cat, Falk, Octopus, Corgi }`; `Coat::Corgi(CorgiColor)`; `from_parts(mascot, cat, falk, octopus, corgi: CorgiColor)` with `Mascot::Corgi => Coat::Corgi(corgi)`; `Coat::of` passes `cfg.corgi_color`; `all_of(Mascot::Corgi)` maps `CorgiColor::ALL`; `resolve` arms `Coat::Corgi(CorgiColor::Jeruk) => Surface::Night`, `Karamel => Surface::Sea`, `Merle => Surface::Night`, `Krem => Surface::Plum`, and the doc lists them.
  - Other `from_parts` callers pass the corgi coat: `settings.rs:653` `self.corgi_color`, `settings_layout.rs:1505` `self.corgi_color`, `settings_controls.rs:1371` `s.cat.corgi`, `demo.rs:2983` `cat.corgi`.
  - `cat_style.rs`: `head_rgb` `Mascot::Corgi => return mascot::corgi_ink(self.corgi).head,`; `anchors` `Mascot::Corgi => Anchors { .. }` with exactly the test's values, a comment that `left` / `right` / `band` are the falk's until track A places them, and that `hp`'s band top is 16.4, not the spec's 14.5 (see "Contract note" below). Docs that say "the falk and the octopus" / "three" about every mascot say "every mascot other than the cat" / "four" where touched.
  - `mascot.rs`: `corgi_outline(_expr, _pose)` = `sample(CORGI_HEAD, 16, ..)` with `#[cfg_attr(not(test), allow(dead_code))]` and a doc saying the ears join it in track A; `mascot_box`: `Mascot::Corgi => (7.0, 26.5, 57.0, 58.5),` (doc: head only until track A adds the ears at their highest); `MascotShape::CorgiHead` with `segments()` `CORGI_HEAD.to_vec()`; `paint_corgi_body` sets `world`, colour `solid(corgi_ink(coat).head, alpha)` and fills `self.mascot_path(MascotShape::CorgiHead)`. Remove the `dead_code` attribute from `CORGI_HEAD`. Update the module doc's first line to name the corgi.
  - `robot.rs` paint: `Mascot::Corgi => { self.paint_corgi_body(rt, brush, look.corgi, &world, alpha); }` after the octopus arm (steps 4 to 6 run unchanged: shared eyes, accessories; no paws).
  - `geometry.rs` `body_outline`: import `corgi_outline`; `Mascot::Corgi => corgi_outline(expr, pose),`.
  - `notch_colour.rs` `tint`: `Mascot::Corgi => corgi_ink(look.corgi).head,`. `peek_face.rs`: `Mascot::Corgi => plain(corgi_ink(look.corgi).head, look.eye_rgb(), None),` with a comment that track A adds the blaze, nose and blush marks, Merle's patches and the pale edge.
  - `i18n.rs`: after `MascotOctopus`: `MascotCorgi => "Corgi", "Corgi";`; after `OctopusColorBlue`: `CorgiColorJeruk => "Jeruk", "Orange";`, `CorgiColorKaramel => "Karamel", "Caramel";`, `CorgiColorMerle => "Merle biru", "Blue merle";`, `CorgiColorKrem => "Krem", "Cream";`.
  - `settings_layout.rs`: `mascot_key` `Mascot::Corgi => Key::MascotCorgi`; `coat_key` four `Coat::Corgi(CorgiColor::X) => Key::CorgiColorX` arms; `coat_hit` `Coat::Corgi(c) => Hit::CorgiColor(c)`. `settings_controls.rs` `coat_swatch`: `Coat::Corgi(c) => CoatDot { rgb: super::mascot::corgi_ink(c).head, centre: None },`.
  - `render.rs` (`#[cfg(debug_assertions)]`): `coat_look` `Coat::Corgi(corgi) => CatLook { mascot: Mascot::Corgi, corgi, ..base }`; `coat_name` `Coat::Corgi(c) => c.name()`.
  - `trigger.rs`: append `Zoomies, AmbilAngka, PantatLubang` to `Story`; `mascot()` `Self::Zoomies | Self::AmbilAngka | Self::PantatLubang => Mascot::Corgi`; `needs_clock` adds `| Self::AmbilAngka`; `secs` `Self::Zoomies | Self::AmbilAngka => 8.6`, `Self::PantatLubang => 7.6`; `warm` `Mascot::Corgi => Self::Zoomies`; `ALL: [Story; 13]` with the three appended.
  - `stories/mod.rs` `shot`: `Story::Zoomies | Story::AmbilAngka | Story::PantatLubang => Shot::rest(stage.style, stage.shape),` with a comment that track D dispatches to their modules. `ready()` unchanged.
  - Any other exhaustive match on `Mascot`, `Coat` or `Story` the compiler names: the corgi arm next to the octopus arm, its value from this list for the same function.
- [ ] **Step 4: Run** `cargo test --locked corgi`, then `cargo test --locked theme::`, `cargo test --locked cat_style::`, `cargo test --locked ui::play`, `cargo test --locked settings`, `cargo test --locked geometry::`. Expected: PASS. Then `cargo test --locked` green; `rm -rf target/test-tmp`. A failure in a clamp, contrast or ink test that names `Corgi` is a placeholder value of this task: stop and report the test and value, do not loosen the test.
- [ ] **Step 5: Commit**
  ```
  git add src/theme.rs src/config.rs src/ui/cat_style.rs src/ui/mascot.rs src/ui/robot.rs src/ui/geometry.rs src/ui/notch_colour.rs src/ui/peek_face.rs src/i18n.rs src/ui/settings.rs src/ui/settings_layout.rs src/ui/settings_controls.rs src/ui/demo.rs src/ui/render.rs src/ui/play/trigger.rs src/ui/play/stories/mod.rs
  git commit -m "feat(corgi): Mascot::Corgi with its coats, a placeholder head and three story slots

  The corgi's headphone band top is 16.4 (the cat's), not the spec's 14.5:
  at 14.5 its box covers the Music note's dot at (55.4, 13) and
  no_accessory_covers_a_faces_cream_extras fails.

  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
  ```

**Contract note (hp):** the contract and spec give the corgi's headphone `hp` as (7, 57, 42, 14.5). With x1 = 57, the band's box (control points plus half the 2.6 stroke) spans x 5.7..58.3 and reaches y 13.2, which overlaps the Music note dot's box (x 53.5..57.3, y 11.1..14.9) in `no_accessory_covers_a_faces_cream_extras`, a test that loops `Mascot::ALL`. The cat hit the same wall at 16 and uses 16.4; the octopus pulls its band in, which does not help here because the box is a rectangle. The foundation uses 16.4; track A may revisit only with a change that keeps that test as it is.

---

### Task 0.4b: Shared pose fields for the corgi's ears and tongue

Both track A (the painter, `Beats`) and track D (stories) need these. They land here once so the parallel tracks do not add the same field twice.

**Files:**
- Modify: `src/ui/robot.rs` (`Pose`, ~:178-232): add `pub ear_flap: f32` (degrees the corgi's ears turn further outward on top of the face's ear pose; negative turns them in; 0 at rest; other mascots ignore it) and `pub tongue: Option<bool>` (a story's say on the corgi's tongue; `None` leaves it to the face). `Default` 0.0 / `None`.
- Modify: `src/ui/play/stories/mod.rs` (`MascotShot`, ~:467-510): add `pub ear_flap: f32` (REST 0.0, counted by `near_rest`); `MascotShot::pose(base)` sets `ear_flap: base.ear_flap + self.ear_flap`.
- Modify every full `MascotShot` literal: `stories/mod.rs` (:496-510 REST, :1428, :1455, :1481, :1526), `stories/maling_angka.rs` (:172, :478), `art/cat.rs` (:383), `art/falk.rs` (:380), `art/octopus.rs` (:113), `ui/render.rs` (:8510, :8579, :8639, :8723, :8803), `ui/demo.rs` (:1182, :1310-1323, :1344-1358): `ear_flap: 0.0`.

**Interfaces:**
- Produces: `Pose.ear_flap: f32`, `Pose.tongue: Option<bool>`, `MascotShot.ear_flap: f32`. Track A writes `Pose.ear_flap` from `Beats` and reads both in the corgi painter; track D sets `MascotShot.ear_flap` and maps it through `MascotShot::pose`. Neither track adds these fields again.

- [ ] **Step 1: Write the failing test** `a_shot_adds_its_ear_flap_to_the_pose` in `stories/mod.rs` tests: `let base = Pose { ear_flap: 4.0, ..Pose::default() }; let s = MascotShot { ear_flap: 10.0, ..REST };` then `assert_eq!(s.pose(&base).ear_flap, 14.0); assert_eq!(REST.ear_flap, 0.0); assert!(!MascotShot { ear_flap: 1.0, ..REST }.near_rest());` and `assert_eq!(Pose::default().tongue, None);`
- [ ] **Step 2: Run** `cargo test --locked a_shot_adds_its_ear_flap_to_the_pose`. Expected: FAIL to compile (`ear_flap` unknown).
- [ ] **Step 3: Implement** the three fields, the `pose` mapping and the literal sites above (the compiler lists any missed literal).
- [ ] **Step 4: Run** `cargo test --locked a_shot_adds_its_ear_flap_to_the_pose` then `cargo test --locked play::`. Expected: PASS.
- [ ] **Step 5: Commit** `git add src/ui/robot.rs src/ui/play src/ui/render.rs src/ui/demo.rs` with message "feat(corgi): shared ear flap and tongue pose fields" ending with "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>".

### Task 0.5: Bandana as an accessory slot (placeholder pieces)

**Files:**
- Modify: `src/theme.rs:117-120` (`CatAccessory`)
- Modify: `src/ui/cat_style.rs:190` area (`BANDANA_DOT`), `:325-334` (`pieces`), `:402-426` (`new_pieces` Bowtie arm), `:583-587` (`cat_pieces` "Not the cat's seven"), `:1053-1058` (`face_half`), `:1090-1101` (`face_wears`), `:1149-1158` (`face_pieces` Bowtie arm)
- Modify: `src/ui/settings_layout.rs:2827-2840` (`accessory_key`), `:3720-3734` (`ACC_PER_ROW` and its docs)
- Modify: `src/i18n.rs:1319` (key)
- Test: `src/theme.rs:905-912, :959`, `src/ui/cat_style.rs` (`:2216-2218`, `:2466-2475`, `old_pieces` `:2478-2482`, new test), `src/ui/settings_layout.rs:12729, :12757-12768`, `src/i18n.rs:5352`

**Interfaces:**
- Consumes: `RASPBERRY` (`cat_style.rs:190`), `new_pieces`' Bowtie geometry, `Mascot::ALL` (Task 0.4).
- Produces: `CatAccessory::Bandana` (stored `Bandana`); `pieces(m, Bandana)` placeholder; `face_wears(Bandana, kind) == face_wears(Bowtie, kind)`; `face_half(Bandana) == face_half(Bowtie)`; `Key::AccBandana`; `ACC_PER_ROW = 6`.

- [ ] **Step 1: Write the failing tests**

`theme.rs`: `accessories_keep_their_order_and_names` expects `[.., "Sailor", "Bowtie", "Bandana"]`; `assert_eq!(CatAccessory::ALL.len(), 11);` (`:959`).

`cat_style.rs`:

```rust
/// Foundation placeholder: track B draws the real neckerchief and replaces
/// this test.
#[test]
fn the_bandana_placeholder_is_the_bow_tie_in_raspberry() {
    for &m in Mascot::ALL {
        let b = pieces(m, CatAccessory::Bandana);
        assert_eq!(bounds_of(&b), bounds_of(&pieces(m, CatAccessory::Bowtie)), "{m:?}");
        assert!(b.iter().all(|(a, _)| *a == Anchor::Head), "{m:?}");
        assert!(
            b.iter().any(|(_, p)| matches!(p, Piece::Shape { fill: Tone::Fixed(RASPBERRY), .. })),
            "{m:?}"
        );
    }
    assert_eq!(face_half(CatAccessory::Bandana), face_half(CatAccessory::Bowtie));
    assert!(face_wears(CatAccessory::Bandana, ShapeKind::MediaLyric));
    assert_eq!(CatAccessory::from_name("bandana"), Some(CatAccessory::Bandana));
}
```

Silent counts this task breaks: `every_accessory_has_pieces_on_the_right_anchor` `ALL.len()` `10` becomes `11`; `accessory_paths_are_built_once` `36` becomes `40`.

`settings_layout.rs` `the_maskot_page_offers_every_mascot_and_its_coats`: `accessory_tiles(&l).len()` is `11`, and the row check becomes (replacing `rows.len()` and the `<= 5` loop):

```rust
// Eleven tiles: 6 + 5 where they do not fit one row, never an orphan.
let per_row: Vec<usize> =
    rows.iter().map(|y| acc.iter().filter(|(_, r)| r.y == *y).count()).collect();
if w == CLIENT_W {
    assert_eq!(per_row, [6, 5]);
} else {
    assert_eq!(per_row, [11]);
}
```

`i18n.rs` `the_labels_say_maskot`: `assert_eq!(both(Key::AccBandana), ["Bandana", "Bandana"]);`.

- [ ] **Step 2: Run** `cargo test --locked bandana` and `cargo test --locked accessories_keep_their_order_and_names`. Expected: FAIL to compile (`no variant Bandana`).
- [ ] **Step 3: Implement**
  - `theme.rs`: append `Bandana` after `Bowtie`.
  - `cat_style.rs`: `const BANDANA_DOT: u32 = 0xF07A9A;` next to `RASPBERRY` (doc: the bandana's dots; the cloth is `RASPBERRY`). `pieces`: `CatAccessory::Headphone | CatAccessory::Sailor | CatAccessory::Bowtie | CatAccessory::Bandana => new_pieces(m, accessory)`. `new_pieces`: the Bowtie arm becomes `CatAccessory::Bowtie | CatAccessory::Bandana`, with `let (cloth, knot) = if accessory == CatAccessory::Bandana { (RASPBERRY, BANDANA_DOT) } else { (NAVY, TIE_KNOT) };` used for the wings' `fill` and the knot's `tone` (the Bowtie's pieces stay identical; comment: placeholder until track B). `cat_pieces` and the test's `old_pieces`: `| CatAccessory::Bandana` in the "Not the cat's seven" arm. `face_half`: `CatAccessory::Bowtie | CatAccessory::Bandana => (FACE_HALF_W, FACE_HALF_H_TIE)`. `face_wears`: `| CatAccessory::Bandana` after `Bowtie` (the spec: it shows wherever the bow tie shows), doc names it. `face_pieces`: `CatAccessory::Bowtie | CatAccessory::Bandana => { .. }` (same body; `head(accessory)` gives each its own colours).
  - `settings_layout.rs`: `accessory_key` `CatAccessory::Bandana => Key::AccBandana`; `const ACC_PER_ROW: usize = 6;`; the comments at `:3722-3723`, `:3729-3730` and `:3757` ("the ten") say eleven tiles wrap into rows of at most six (6 + 5). At `CLIENT_W` the span is 456 dip and six tiles need 364; at 1400 dip the span is 728 and eleven need 674, so both cases hold.
  - `i18n.rs`: `AccBandana => "Bandana", "Bandana";` after `AccBowtie`.
- [ ] **Step 4: Run** `cargo test --locked bandana`, `cargo test --locked cat_style::`, `cargo test --locked the_maskot_page_offers_every_mascot_and_its_coats`, `cargo test --locked geometry::`. Expected: PASS. Then `cargo test --locked` green; `rm -rf target/test-tmp`.
- [ ] **Step 5: Commit**
  ```
  git add src/theme.rs src/ui/cat_style.rs src/ui/settings_layout.rs src/i18n.rs
  git commit -m "feat(corgi): Bandana accessory slot with placeholder pieces, accessory rows of six

  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
  ```

---

### Task 0.6: Foundation green

**Files:** none planned (only a fix a failing step names).

- [ ] **Step 1: Run** `cargo test --locked` on `corgi`. Expected: every test passes (the Z: drive `app::record` probe excepted on a PC with a Z: drive; report it if so).
- [ ] **Step 2: Run** `cargo build --release --locked`. Expected: builds; no warning names a corgi or Bandana item (`CorgiColor`, `CorgiInk`, `corgi_*`, `CORGI_HEAD`, `Bandana`, `BANDANA_DOT`, the three stories).
- [ ] **Step 3: Clean up:** `rm -rf target/test-tmp`.
- [ ] **Step 4: Commit** only if Step 1 or 2 needed a fix (a count or array a step missed, in the file the failure names):
  ```
  git add <the fixed files>
  git commit -m "test(corgi): foundation counts for four mascots and eleven accessories

  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
  ```
  Then report the foundation commit (`git rev-parse HEAD`) for the four tracks to branch from.
