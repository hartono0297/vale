# Countdown: no card menu while that card's editor is open

## Why

A right click on a countdown card whose editor is open closes the editor as
Batal, so a (+) card that was never saved vanishes. The owner wants that
fixed (2026-12-15). The cause: the card menu (`host.rs` `menu`) calls
`SetForegroundWindow` on the card, the editor gets `WA_INACTIVE` and closes as
Batal (`pop.rs` `WM_ACTIVATE`). The "···" button opens the same menu, so it
loses the draft the same way.

## Behaviour

- While a card's editor is open, a right click on **that** card and a click
  on **its** "···" do nothing: no menu, the editor stays open and keeps its
  draft and focus.
- Unchanged: left click, drag and double click on that card (they never
  closed the editor); a right click or "···" on **another** card (still a
  click elsewhere, so Batal); Esc, Batal, a click outside, deactivation.
- Once the editor closes (Simpan or Batal), the card's menu works again.

## Approaches

1. **Skip the menu on the card being edited** (picked, the owner left the
   call to us). The host already marks that card `lifted` for exactly as long
   as its editor is open (`CountdownHost::lift`), so `menu` returns early for
   a lifted card. Smallest change; the menu's items (Ubah, Sematkan, Hapus)
   are of no use mid-edit since Batal and Simpan are in the editor.
2. Show the menu and keep the editor open: the editor would have to ignore
   this one deactivation and take focus back, and Hapus mid-edit would need
   its own handling. Fragile, more code.
3. Show the menu, close the editor, keep the (+) card as if saved: saves
   defaults the user never accepted, and changes what Batal means.

## Done when

- A focused unit test in `widgets::countdown::host` shows a lifted card gets
  no menu and an unlifted one does.
- `docs/memory/countdown-widget.md`'s "Open" item about this is resolved, and
  the spec `2026-12-11-countdown-widget-design.md` notes the exception.
- Hand check (owner): (+) a countdown, right click the new card and click its
  "···" while the editor is open: the editor stays, the card stays.
