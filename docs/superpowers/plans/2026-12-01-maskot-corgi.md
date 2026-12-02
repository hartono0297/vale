# Corgi mascot Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add the corgi as Vale's fourth notch mascot (coats, eleven faces, ear flap, peek face, Face notch, Bandana for every mascot, three stories) and add it to the landing page's mascot picker.

**Architecture:** A small foundation on an integration branch `corgi` adds every shared name (enum variants, config field, colours, labels, story variants, accessory variant) with placeholder arms so the tree builds. Four tracks then run in parallel worktrees branched from the foundation: A (corgi painter, faces, peek, Face, Settings, demo), B (Bandana for all mascots), C (landing page), D (side-view body art and three stories). Tracks merge back into `corgi` one at a time (A, B, D, C), then `corgi` merges into `main`.

**Tech Stack:** Rust 2024, Win32, Direct2D / DirectWrite (windows crate), static HTML/CSS/JS for `site/`, Python 3 for `scripts/check-site.py`.

**Spec:** `docs/superpowers/specs/2026-12-01-maskot-corgi-design.md`. Reference drawing (geometry, colours, timings): `docs/design/maskot-corgi.html` (the `CORGI` script block and the story `at()` functions).

**Track files** (each a self-contained list of tasks for one worktree):

| Part | File | Branch | Depends on |
|---|---|---|---|
| 0. Foundation | [2026-12-01-maskot-corgi/0-foundation.md](2026-12-01-maskot-corgi/0-foundation.md) | `corgi` (integration) | `main` |
| A. Corgi in the app | [2026-12-01-maskot-corgi/a-painter.md](2026-12-01-maskot-corgi/a-painter.md) | `corgi-a` | 0 |
| B. Bandana | [2026-12-01-maskot-corgi/b-bandana.md](2026-12-01-maskot-corgi/b-bandana.md) | `corgi-b` | 0 |
| C. Landing page | [2026-12-01-maskot-corgi/c-site.md](2026-12-01-maskot-corgi/c-site.md) | `corgi-c` | 0 (site only) |
| D. Body and stories | [2026-12-01-maskot-corgi/d-stories.md](2026-12-01-maskot-corgi/d-stories.md) | `corgi-d` | 0 |

## Shared interface contract (fixed by this plan; every track uses these exact names)

- `theme.rs`: `Mascot::Corgi` (stored name `Corgi`, last variant). `named_enum! CorgiColor { Jeruk, Karamel, Merle, Krem }`, default `Jeruk`. `Coat::Corgi(CorgiColor)`. `Coat::from_parts(mascot, cat, falk, octopus, corgi: CorgiColor)` (5 arguments). `Surface::resolve`: Jeruk → Night, Karamel → Sea, Merle → Night, Krem → Plum.
- `theme.rs`: `CatAccessory::Bandana` appended after `Bowtie` (stored name `Bandana`).
- `config.rs`: `pub corgi_color: CorgiColor` (lenient, island-owned, copied in `merge_owned`), exported by `config_transfer.rs` as `"corgi_color"`.
- `ui/cat_style.rs`: `CatLook.corgi: CorgiColor`. `anchors(Mascot::Corgi)` = top (32, 26.5), tie (32, 58), hp (7, 57, 42, 16.4) (14.5 from the spec overlaps the Music note's dot and fails `no_accessory_covers_a_faces_cream_extras`; 16.4 is the cat's value), eye_lift 0; `left` / `right` / `band` copied from the falk's until track A tunes them.
- `ui/mascot.rs`: `pub struct CorgiInk { pub head: u32, pub inner: u32, pub white: u32, pub nose: u32, pub patch: Option<u32>, pub blush: u32, pub fold: u32 }` and `pub fn corgi_ink(c: CorgiColor) -> CorgiInk`. Values per coat from the spec table; nose 0x33231C on all; `blush` = head mixed 50 % toward 0xE8607A; `fold` = (patch or head) mixed 14 % toward black. Merle `patch` = Some(0x4A5168), the others None.
- Notch colour: `notch_colour::tint` for a corgi coat is its `head` colour (Jeruk 0xF5873A, Karamel 0xDB9450, Merle 0xA9B4C6, Krem 0xEEC68C), as for the octopus; the site's Gradient and Face use the same four values.
- `i18n.rs`: `Key::MascotCorgi` ("Corgi" / "Corgi"), `Key::CorgiColorJeruk` ("Jeruk" / "Orange"), `Key::CorgiColorKaramel` ("Karamel" / "Caramel"), `Key::CorgiColorMerle` ("Merle biru" / "Blue merle"), `Key::CorgiColorKrem` ("Krem" / "Cream"), `Key::AccBandana` ("Bandana" / "Bandana").
- `ui/play/trigger.rs`: `Story::Zoomies`, `Story::AmbilAngka`, `Story::PantatLubang` (mascot Corgi; only `AmbilAngka` needs the clock; `secs` 8.6, 8.6, 7.6; `warm(Mascot::Corgi)` = `Zoomies`). They stay out of `stories::ready()` until track D. Modules: `ui/play/stories/zoomies.rs`, `ambil_angka.rs`, `pantat_lubang.rs`; art: `ui/play/art/corgi.rs`.
- Demo: `DI_CORGI_COLOR` (`jeruk`, `karamel`, `merle`, `krem`), scene `--demo-robot maskot-corgi`.
- Site: mascot key `corgi`, coat keys `jeruk`, `karamel`, `merle`, `krem`, sprite symbols `corgi-idle|happy|sleep`, hero body `g.m-corgi`, notch use `u-corgi`, face marks `g.fm-corgi`, card slot `.ms[data-m=corgi]`.

## Reconciliation notes (read before starting a track)

- The foundation already sets `ACC_PER_ROW = 6` and updates the Maskot page row test to `[6, 5]` narrow / `[11]` wide (foundation Task 0.5). Track B's Task B.3 then only adds the Bandana tile-icon test and verifies the rows; skip its `ACC_PER_ROW` edit if the value is already 6.
- The foundation's Bandana placeholder is the bow tie's three pieces in raspberry (`the_bandana_placeholder_is_the_bow_tie_in_raspberry`); track B replaces it and deletes that test.
- The bandana from the sheet does not fit the 28 dip island at the corgi's tie anchor; track B shortens it (`bandana_fit`: corgi knot (32, 55.5), drop 6; falk drop 9; octopus drop 8.5; cat drop 10). This is a geometry fit forced by the clamp tests, recorded in the memory note.
- Temporary test exceptions each track must remove are listed in `0-foundation.md` (section "Temporary test exceptions"). Track A also turns the `mascot != Mascot::Cat` rules in `Beats` into explicit lists; until A merges, the corgi placeholder runs the greeting wave's frame clock without a paw (acceptable on the integration branch only).
- Shared pose fields `Pose.ear_flap: f32` (degrees), `Pose.tongue: Option<bool>` and `MascotShot.ear_flap: f32` land in foundation Task 0.4b. Track A's Task A.1 and track D's Task D.1 skip adding them (they only write and read them). Track D's file uses the name `ear_flap` everywhere (its earlier draft said `ear_flap_deg`).
- The happy-notice tongue and A's `tongue_out(expr, pose)` read `pose.tongue`; D's panting is a head bob with a steady Happy face and does not need it.
- Track A widens `paint_corgi_body` to `(rt, brush, coat, expr, pose, (world, muzzle), alpha)`; the foundation's placeholder only has to exist under that name.
- Settings / demo / tint steps in track A that the foundation already did are skipped (A marks them foundation-conditional).
- Known open point for the hand-check list: on the corgi's Jadi muka notch, the bow tie and the bandana sit under the eyes over the corgi's compact nose and mouth (`face_pieces` is the same for every mascot). Neither track moves them; the report lists it for the owner.
- Corgi blush / fold colours are pinned in foundation Task 0.1; if a channel is off by one against Rust's float maths, fix the pinned value, not the formula.

## Global Constraints

- `cargo test --locked` green after every task; never `cargo fmt` the repo (format new code by hand).
- Cat stays the default mascot, in the app and on the site.
- No new timer, timer id or thread; the frame clock runs only while a motion or story lasts.
- Existing mascots, coats and accessories do not change by a pixel; the cat's seven accessory pieces stay byte-for-byte (literal-copy test).
- Config stays lenient: unknown names fall back to defaults; every new config key is classified in `config_transfer.rs`.
- Every coat swatch has a visible edge on the light Settings card; Face clock ink 4.5:1; Gradient caps cream 5:1 and caption 4.5:1.
- Stories: room first (200 ms), hidden parts cut away never covered, rest at both ends, wind-down by time, `story_contract_tests!`, placement from `Stage.room()`, both island styles, never two heads at once.
- Site: no U+2014 under `site/`; `python scripts/check-site.py` passes; contrast sweep zero failures; Download above the fold at 375x667, 390x844, 1280x800, 1366x768.
- Tests spawn no visible windows; delete `target/test-tmp` after a full run ([[test-tmp-leak]]).
- No version bump, no What's new entry, no release.
- Do not commit `AGENTS.md`; leave `docs/design/rak-hp.html` and `docs/design/screens/` alone.

## Review Focus

- **A corgi stored in config with an older Vale reading it** (a downgrade): `"mascot": "Corgi"` must fall back to the cat, not reset the whole config. Pinned in foundation Task 0.2 (unknown mascot / coat / accessory names fall back, other fields kept) and Task 0.4 (`{"mascot":"Corgi",...}` reads back as Corgi, an unknown `corgi_color` falls back to Jeruk).
- **Switching mascot while a happy notice's ear flap or a greeting wave is running**: the frame clock must stop when the motion ends and must not run for a mascot that does not draw it. Pinned in track A's `Beats` task (`moving()` false for Cat after a fresh Happy notice; false for Corgi once `FLAP_MS` is over).
- **Every accessory on the corgi at the smallest and largest notch (160 x 28, 300 x 44), look -1..1, with and without the clock**: nothing leaves the idle island. Covered by the existing clamp families iterating `Mascot::ALL`; track A records any geometry tuning.
- **A story cut short on its first or last frame** (a notice arrives, the mascot changes mid-play): no pop, no two heads. Covered by `story_contract_tests!` for each corgi story in track D.
- **The site picker on a 280 px phone with the corgi chosen and Face style on**: no horizontal overflow, Download above the fold at 375x667, Face ink contrast per coat. Pinned in track C's measurement task.

## Merge protocol

1. Foundation on `corgi`, `cargo test --locked` green, commit.
2. Worktrees for A, B, C, D from the foundation commit (`.claude/worktrees/`), built in parallel; each runs focused tests while building and the full suite once before handing back ([[parallel-worktrees-shared-target]]).
3. Merge into `corgi` in this order, full `cargo test --locked` after each: A, B, D, C. Resolve conflicts in the integration worktree, never by editing a track's branch.
4. Whole-branch review of `corgi` (most capable model), fix findings.
5. Merge `corgi` into `main` locally, `cargo test --locked` on `main`, `python scripts/check-site.py`, then docs (memory note, index, README) as "docs: update memory and README", push `main`, clean up worktrees and branches.

## Amendment (2026-12-02, after merging main v5.6.4)

`main` added three faces for the sleep reminder: `Expr::Drowsy`, `Expr::Yawn`, `Expr::Doze` (`Expr::ALL` has 14), and `Pose.yawn: Option<f32>`. Every "eleven faces" in the spec and the tracks now means fourteen. Track A adds them to the corgi: ears turned out Drowsy 12°, Yawn 12°, Doze 19° (Sleep 24°); on Yawn the corgi's "w" mouth is hidden and the shared `YAWN_MOUTH` face mark shows (offset below the corgi's nose if they overlap; record the offset); no tongue on Yawn. The foundation's exhaustive matches on `Expr` (if any) cover the three too. Plan line numbers predate this merge; find code by name.
