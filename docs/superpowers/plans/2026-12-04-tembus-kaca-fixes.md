# Tembus and Kaca fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove the white top line on Kaca's raised fills, replace the mascot's dark box on Tembus with a thin silhouette edge, and make the panel see-through on Tembus.

**Architecture:** All three are renderer changes in `src/ui/render.rs`, plus `src/ui/robot.rs` (edge alpha), `src/ui/notch_fill.rs` (panel floor, pure) and `src/app.rs` (`view_fill`). The tasks run one after another: every one touches `render.rs`.

**Tech Stack:** Rust 2024, Win32 + Direct2D (`windows` crate), tests as `#[cfg(test)]` modules in `src/**`.

**Spec:** `docs/superpowers/specs/2026-12-04-tembus-kaca-fixes-design.md`

## Global Constraints

- Test: `cargo test --locked` with `CARGO_TARGET_DIR=C:\Users\hartono\AppData\Local\vale-target-kaca-fixes`. The test `app::record::tests::a_folder_is_writable_only_when_a_file_can_be_made_in_it` always fails on this PC (Z: drive) and is not a regression.
- Solid and Kaca's glass draw exactly as before, except the removed top line (Task 1).
- Notices do not change (they already follow the slider).
- No new Settings rows. `src/i18n.rs`, `src/ui/settings_layout.rs` and `src/ui/render.rs` are also being edited by another session: keep edits small and local.
- Read the spec's sections for your task before starting; read `docs/memory/notch-kaca.md` and `docs/memory/notch-size-and-fill.md` for context.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. A Tembus panel over a pure white backdrop at the slider's 0 %: the panel's `text` and `secondary` still reach 4.5:1 (the floor holds). Task 3's audit test.
2. Closing a Tembus panel into a 30 % notch: the panel content keeps a fill under it until the last 30 % of the morph, then the notch fill. Task 3's morph test.
3. Gradasi with a light coat (corgi Krem) on a light bottom colour: no box, an edge appears. Task 2.
4. A story play (mascot head moving, `paint_story_mascot`) on Tembus: the edge scales with the story's `halo` share and leaves no box. Task 2.
5. A frost Kaca panel over a white backdrop: tiles stay visible through the hairline once the top line is gone. Task 1 keeps `raised_fills_keep_their_edge_where_the_glass_is_light` green.

---

### Task 1: No top line on Kaca's raised fills

**Model:** sonnet.

**Files:**
- Modify: `src/ui/render.rs` (`Renderer::plate_fill`, the constants `RAISED_LIGHT_SMOKE` / `RAISED_LIGHT_FROST`, doc comments that mention the "top highlight", including `set_raised`'s)
- Test: `src/ui/render.rs` test module

**Interfaces:** none.

- [ ] **Step 1: Shots before.** Run `DI_GLASS_SHOTS=<scratch>/before cargo test --locked dump_glass_pages -- --ignored` and keep the folder.

- [ ] **Step 2: Write the failing test** `raised_fills_have_no_top_line_on_glass`: paint a glass panel case with a raised tile (smoke and frost, `glass_panel_paint`, a white and a black backdrop). For the tile's rect `r`, the pixel at (`r.x + r.w/2`, `r.y`) (the top row, middle) equals, within 2 per channel, the pixel at (`r.x`, `r.y + r.h/2`), the middle of the left edge (both are only hairline over the fill). Today the top-middle is brighter by the highlight.

- [ ] **Step 3: Run it.** `cargo test --locked raised_fills_have_no_top_line_on_glass`. Expected: FAIL.

- [ ] **Step 4: Remove the highlight block** in `plate_fill` (the second `if let Some(rel) = raised` that fills a 1 px line with `RAISED_LIGHT_*`), the two constants, and the words "top highlight" from the doc comments. The hairline block stays.

- [ ] **Step 5: Run the test module.** `cargo test --locked ui::render`. Expected: PASS, including `raised_fills_keep_their_edge_where_the_glass_is_light` and `every_panel_text_reads_on_the_glass`.

- [ ] **Step 6: Shots after** into `<scratch>/after`. Open a few pairs (shortcuts, calendar, music, mixer, devices, a notice with buttons; smoke and frost) and confirm no white line along any top edge. Note in the report any other top-edge line found and its source; fix it only if it is glass-only and not a row separator (`rec_hairline` stays).

- [ ] **Step 7: Commit** `fix(glass): no white line along the top of raised fills`.

### Task 2: A thin edge instead of the mascot's box

**Model:** sonnet.

**Files:**
- Modify: `src/ui/robot.rs` (`edge`, `set_edge`, `glass_edge`)
- Modify: `src/ui/render.rs` (`Renderer::paint_robot_at`, `halo_strength` doc, `paint_story_mascot` doc)
- Modify: `src/ui/mascot.rs` only if `mascot_box` becomes unused outside tests (then `#[cfg_attr(not(test), allow(dead_code))]` or remove it with its tests; prefer removal if nothing reads it)
- Test: `src/ui/render.rs`, `src/ui/robot.rs` test modules

**Interfaces:**
- Produces: `RobotPainter::set_edge(&self, edge: Option<(u32, f32)>)` — colour and alpha. `glass_edge(&self, world) -> Option<(u32, f32, f32)>` returns that alpha in place of `GLASS_EDGE_ALPHA`. The Kaca caller passes `(p.ink(), GLASS_EDGE_ALPHA)`.

- [ ] **Step 1: Write the failing tests** in `render.rs`:
  - `see_through_mascot_has_no_box`: paint the idle notch with the corgi (`with_frame_all`, a `RobotFrame`, `fill_alpha` = `fill_alpha(Transparent, 30)`) over a white backdrop. A pixel inside the old `mascot_box` grown by 1.5 dip but outside the corgi's silhouette (a corner of the box) has alpha equal to the fill's alone (no added dark). Today it is darker.
  - `see_through_mascot_gets_an_edge`: same frame; somewhere just outside the head's left edge at mid-height (within 1 px of the silhouette) a pixel is darker than the bare fill.
  - `edge_fades_with_the_opacity`: at `fill_alpha` 0.9 (legibility 0) neither box nor edge is drawn: the painted pixels equal a Solid-free paint with `legibility` 0.
  - `gradient_light_coat_gets_an_edge_not_a_box`: Gradasi with a coat that `notch_colour::needs_halo` flags; same two assertions as above.

- [ ] **Step 2: Run them.** Expected: the box tests FAIL, the edge tests FAIL.

- [ ] **Step 3: Implement.** In `paint_robot_at`: delete the box fill (and the laptop union); compute the edge as
  - Kaca: as today, `(p.ink(), GLASS_EDGE_ALPHA)` when `needs_glass_edge`;
  - else if `halo_strength() > 0`: `(0x000000, GLASS_EDGE_ALPHA * halo_strength() * alpha)`;
  - else `None`.
  Change `set_edge` / `glass_edge` per Interfaces and update the three call sites in `mascot.rs` and the one in `robot.rs` to use the returned alpha (they already take it from the tuple).

- [ ] **Step 4: Run** `cargo test --locked ui::`. Expected: PASS. Fix or replace tests that asserted the box (e.g. in `render.rs` around `halo_scale`, `mascot.rs` `the_halo_box_holds_each_mascot`) so they assert the new behaviour; do not just delete coverage.

- [ ] **Step 5: Look at it.** Debug build, `$env:DI_NOTCH_FILL="transparent"; $env:DI_NOTCH_OPACITY="30"` with `cargo run -- --demo` and the corgi (set the mascot in the demo the way `docs/memory` describes, or a scene that shows it); also the typing cat. Screenshot over a light and a dark wallpaper. Check the small light speck below the head in the owner's screenshot: if Vale draws it, find the painter and report it (fix it if it is part of this halo); if it is the wallpaper, say so.

- [ ] **Step 6: Commit** `fix(mascot): a thin edge instead of the dark box on see-through`.

### Task 3: See-through panel on Tembus

**Model:** opus.

**Files:**
- Modify: `src/ui/notch_fill.rs` (new `panel_fill_alpha`, `PANEL_FLOOR`, module doc "Scope")
- Modify: `src/app.rs` (`App::view_fill`)
- Modify: `src/ui/render.rs` (legibility for panel content; raised fills × panel alpha), `src/ui/render_panel.rs` only where a panel fill uses a surface-family colour without `set_raised` / `set_fill`
- Modify: `src/i18n.rs` only if a string says the panel stays solid on Tembus
- Test: `src/ui/notch_fill.rs`, `src/ui/render.rs`, `src/app.rs` test modules

**Interfaces:**
- Produces: `pub const PANEL_FLOOR: f32` and `pub fn panel_fill_alpha(fill: NotchFill, opacity_pct: u8) -> f32` in `notch_fill.rs`: Solid and Glass → 1.0; Transparent → `fill_alpha(..).max(PANEL_FLOOR)`.

- [ ] **Step 1: Write the failing tests**
  - `notch_fill.rs` `panel_keeps_a_floor_on_see_through`: `panel_fill_alpha(Solid, 30) == 1.0`, `panel_fill_alpha(Glass, 30) == 1.0`, `panel_fill_alpha(Transparent, 0) == PANEL_FLOOR`, `panel_fill_alpha(Transparent, 90) == 0.9`, `PANEL_FLOOR >= 0.65`.
  - `app.rs`: `view_fill(View::Panel(..))` on Tembus 30 % equals `panel_fill_alpha(Transparent, 30)` (use the test App helpers the module already has; if `view_fill` cannot be reached without a window, move its match into a free function `fill_for_view(view, fill, pct)` and test that).
  - `render.rs` `see_through_panel_text_reads_on_white`: for every case in `every_panel_case()`, paint the panel with `fill_alpha = PANEL_FLOOR` and `legibility = legibility(PANEL_FLOOR)` over a white backdrop; every text run logged in `text_log` reaches 4.5:1 against the composited pixel behind it (model on `every_panel_text_reads_on_the_glass`). Raise `PANEL_FLOOR` in 0.05 steps until it passes; record the final value in the report.
  - `render.rs` `see_through_panel_tiles_are_not_opaque`: on a red backdrop at `PANEL_FLOOR`, the centre of a raised tile on the Shortcuts page has some red in it (its red channel above a solid paint's by at least 10).
  - `app.rs` or `notch_fill.rs` `panel_closing_into_see_through_notch_waits`: `morph_fill(PANEL_FLOOR, 0.3, 0.5) == PANEL_FLOOR` and `morph_fill(PANEL_FLOOR, 0.3, 1.0) == 0.3`.

- [ ] **Step 2: Run them.** Expected: FAIL (missing function, panel at 1.0, opaque tiles).

- [ ] **Step 3: Implement**
  - `panel_fill_alpha` and `PANEL_FLOOR` (start at 0.65); `view_fill` returns it for `View::Panel(_)`.
  - Panel content carries the see-through shadow: set `legible` to `frame.legibility` (not glass) around the panel content painter as the compact painter does; chips and buttons with their own fill keep `solid_ink`. Remove or reword the comment "never the panel" near `legible.set` in `paint_island_inner`.
  - Raised and other surface-family fills in panel content are drawn at their alpha × the panel's `frame.fill_alpha` when the island is not glass (in `set_raised` / `set_fill`, keyed on a `Cell` the panel painter sets, so the compact views are untouched). Album art and app icons stay opaque.
  - Update `notch_fill.rs`'s module doc ("the open panel always draws solid").

- [ ] **Step 4: Run** `cargo test --locked`. Expected: all green except the known Z: test.

- [ ] **Step 5: Look at it.** Debug build `--demo` with `DI_NOTCH_FILL=transparent`, `DI_NOTCH_OPACITY=30`, open the panel (Shortcuts, Calendar, Music) over a light and a dark wallpaper; screenshot. Confirm the backdrop shows through, the text reads, tiles are not solid plates, the open and close morphs do not pop.

- [ ] **Step 6: Commit** `feat(notch): the panel is see-through on Tembus too`.

### Task 4: Docs

**Model:** haiku (done by the controller after merge, per AGENTS.md step 5).

- Update `docs/memory/notch-size-and-fill.md` (panel on Tembus, `PANEL_FLOOR`, mascot edge), `docs/memory/notch-kaca.md` (no top highlight; mascot edge colour/alpha now passed in), the index lines for both, and `README.md` if it says the panel stays solid.
