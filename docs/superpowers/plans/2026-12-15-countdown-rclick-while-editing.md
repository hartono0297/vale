# Countdown: no card menu while its editor is open — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Inside Orca, an Orca coding worker runs the task instead.

**Goal:** A right click or "···" on a countdown card whose editor is open does nothing, so the editor (and an unsaved (+) card) is not lost.

**Architecture:** The countdown host already marks the card being edited as `lifted` (`CountdownHost::lift`, on while its editor is open). The card menu (`menu` in `src/widgets/countdown/host.rs`) reads its data through one `with` lookup; that lookup moves into a small pure helper that returns `None` for a lifted card, so `menu` returns before `SetForegroundWindow` and `TrackPopupMenu`.

**Tech Stack:** Rust 2024, `windows` crate (Win32), unit tests in `#[cfg(test)]` modules.

**Spec:** `docs/superpowers/specs/2026-12-15-countdown-rclick-while-editing-design.md`

## Global Constraints

- Windows 11 x64 only; build/test with `--locked`.
- Run only the focused filter `cargo test --locked widgets::countdown::host`, never the full suite (~15 min).
- Touch only `src/widgets/countdown/host.rs` plus the two docs below; `pop.rs` and `app_countdown.rs` do not change.

## Review Focus

- Right click on **another** card while an editor is open: the menu still opens and the editor closes as Batal (unchanged; the helper only looks at the clicked card's own `lifted`).
- After Simpan or Batal the app calls `lift(id, false)`, so the menu works again: covered by the test's last assertion.
- "···" left click goes through the same `menu` function (`left_up` → `menu`), so it is covered by the same early return; no separate change.
- `armed` (Hapus armed) is left as it is on a skipped menu; no state changes when the menu is skipped.

---

### Task 1: Skip the card menu on a lifted card

**Files:**
- Modify: `src/widgets/countdown/host.rs` (`fn menu`, ~line 1409; tests module at the end)
- Modify: `docs/memory/countdown-widget.md` ("Open" section), `docs/superpowers/specs/2026-12-11-countdown-widget-design.md` (Batal/Simpan bullet, ~line 130)

**Interfaces:**
- Produces: `fn menu_state(s: &State, hwnd: HWND) -> Option<(Lang, bool, bool)>` in `host.rs` — `(lang, pinned, armed)` of the card, `None` when the window is not a card or the card is `lifted`.

- [ ] **Step 1: Write the failing test** in the `tests` module of `host.rs`, next to `the_menu_deletes_on_the_second_click_and_another_action_disarms`:

```rust
#[test]
fn no_menu_on_the_card_whose_editor_is_open() {
    let displays = vec![display("A", 0, true, 96)];
    let cards = vec![(card("c1", "A", 24.0, 48.0), label("12"))];
    let mut host = CountdownHost::new(HWND::default());
    host.sync(&ctx(&cards, &displays));
    let hwnd = with(|s| s.cards[0].hwnd).unwrap();
    assert!(with(|s| menu_state(s, hwnd)).flatten().is_some());
    host.lift("c1", true);
    assert!(with(|s| menu_state(s, hwnd)).flatten().is_none(), "editor open: no menu");
    host.lift("c1", false);
    assert!(with(|s| menu_state(s, hwnd)).flatten().is_some(), "editor closed: menu again");
    host.shutdown();
}
```

- [ ] **Step 2: Run it and see it fail**

Run: `cargo test --locked widgets::countdown::host::tests::no_menu_on_the_card_whose_editor_is_open`
Expected: compile error, `menu_state` not found.

- [ ] **Step 3: Implement `menu_state`** above `fn menu`, and make `menu` use it: `let Some((lang, pinned, armed)) = with(|s| menu_state(s, hwnd)).flatten() else { return; };`. Update `menu`'s doc comment with one line: not on a card whose editor is open (the menu takes the foreground, which would close the editor as Batal).

- [ ] **Step 4: Run the host tests**

Run: `cargo test --locked widgets::countdown::host`
Expected: all pass, including the new test and `the_menu_deletes_on_the_second_click_and_another_action_disarms`.

- [ ] **Step 5: Update the docs**
  - `docs/memory/countdown-widget.md`: replace the "Open" bullet "By the spec's 'a click elsewhere is Batal'…" with a "Decisions" bullet: a right click or "···" on the card whose editor is open does nothing (the menu would take the foreground and close the editor as Batal, losing a (+) card); on another card it is still Batal. Bump `date:` to 2026-12-15.
  - `docs/superpowers/specs/2026-12-11-countdown-widget-design.md`, the Batal/Simpan bullet: add "(a right click or ··· on the card being edited does nothing, see `2026-12-15-countdown-rclick-while-editing-design.md`)".

- [ ] **Step 6: Commit**

```bash
git add src/widgets/countdown/host.rs docs/memory/countdown-widget.md docs/superpowers/specs/2026-12-11-countdown-widget-design.md
git commit -m "fix(countdown): no card menu while its editor is open"
```

**Hand check (owner, after merge):** (+) a countdown; while its editor is open, right click the new card, then click its "···": the editor and the card stay. Right click another card: the editor closes as Batal.
