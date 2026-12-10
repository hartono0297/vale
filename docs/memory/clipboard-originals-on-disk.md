---
tags: [decision, clipboard, image, privacy, dpapi]
date: 2026-12-10
---

# Clipboard: image originals on disk

Before this, originals lived in memory only and every restart left an image card
with its 184 x 128 thumbnail, so the [[clipboard-preview]] was useless for it. The
owner agreed to store them after asking what it costs (10 cards are about 1 MB).
Code: `src/clipboard/originals.rs`, driven by the save in `persist.rs`. Spec:
`docs/superpowers/specs/2026-12-10-clipboard-sharp-preview-design.md`.

## Decisions

- **One DPAPI-sealed file per picture** in `clipboard-images\`, written once and
  named by size and fingerprint. DPAPI took 1.7 s for 16 MB, so one file rewritten
  on every copy was out. `clipboard-history.bin` is still DICB v1.
- **Same life as the history** ([[clipboard-privacy]]): only with "Simpan setelah
  restart" on, and a file goes with its card. With the setting off nothing looks
  at the folder.
- **20 MB in all**: pinned first, then newest. A picture that does not fit does not
  push smaller ones out.
- **Read back only for a preview (worker), a copy or a drag (UI thread)**, through
  `bring_back`, so old cards paste and drag at full size.

## Gotchas

- **Only short work runs under the `WRITING` lock**: the history and the sweep,
  then, after packing without the lock, the removals and writes. Packing a 4K
  picture takes seconds; with the lock held, a "Hapus semua" waited behind it and
  was lost when Vale quit.
- **A quit finishes a save that is still running** (`persist::unfinished`), not only
  one that is still due.
- **The newest image stays raw in memory**, so one that does not fit would be packed
  again on every save. `COSTS` remembers what a refused original costs.
- **The startup sweep is skipped when the history file cannot be read**, or one
  failed read would delete every original. It does run for a valid empty history:
  that is what a clear cut short leaves.
- Image cards that were there when this version was installed stay small: the old
  version never saved their originals.

## Open

`site/privacy.html` still says "Full-size images stay in memory only". Pushing
`site/` publishes the live page, so change it together with the release that ships
this: the history row, a `clipboard-images\` row, and "Last updated".

Listed in [[index]].
