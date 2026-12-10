---
tags: [spec, clipboard, preview, image, privacy]
date: 2026-12-10
---

# Clipboard: a preview you can read (design)

Owner's words: "kecil banget, bahkan preview jadi kyk ga guna. coba benerin",
with a photo of a very wide screenshot drawn at a third of the panel. Follows
`2026-12-10-clipboard-preview-design.md` and reverses its "Not in this change"
on keeping originals and on zoom. The owner approved approach B below on
2026-12-10 ("ok boleh"), after asking what it costs in storage; the disk limit
went from 64 MB to 20 MB for that reason. *My call* marks what was not discussed.

## Intent

Right-clicking a picture card shows something readable, also after a restart.

## Why it fails today

1. Originals live in memory only. After a restart, or past the 16 MB memory
   budget, a 184 x 128 thumbnail is all there is.
2. The panel's body is about 520 px wide and the owner's screen is 1920 x 1080 at
   100 %. Of the owner's last 300 screenshot files, 209 shrink to fit and 86
   shrink below half size: sharp, but still hard to read.

## Approaches

- A. Only keep the originals. Less work; wide pictures stay unreadable.
- **B. Keep the originals on disk and let a click enlarge the picture (picked).**
- C. A window of its own. The most room, by far the most work.

## Originals on disk

- Each image card's original goes to its own file in `clipboard-images\`, next to
  `clipboard-history.bin`: the lossless PNG form memory already uses, sealed with
  DPAPI for the current user. The history file does not change (DICB v1), so old
  histories load and a downgrade loses nothing.
- One file per picture, written once. DPAPI took 1.7 s for 16 MB here, so a single
  file rewritten on every copy is out.
- Same rules as the history: only with "Simpan setelah restart" on; turning it
  off removes the folder. A picture's file goes with its card: delete, the item
  cap, "Hapus semua", and the lock with "Hapus saat layar dikunci". Pinned cards
  keep theirs. Copies a password manager marks private never get a card, so never
  a file. Files whose card is gone are also removed at startup (*my call*).
- **At most 20 MB on disk.** Pinned pictures first (*my call*), then the newest;
  what does not fit has only its thumbnail, as today. The owner keeps 10 items and
  the last 300 screenshots average 87 KB (largest 753 KB): about 1 MB, 8 MB at
  worst.
- Read back only when needed: preview, copy, drag out. So copying or dragging an
  old card gives the real size again, not the thumbnail.

## The preview

- Opens as now, the whole picture fitted. **A click enlarges it to its real
  size** (one picture pixel per screen pixel) and moving the pointer over it shows
  the other parts; the edges are reached a little before the panel's edge. A
  second click shows it whole again.
- **A very wide or very tall picture opens enlarged**, at its top left: one that
  overflows the body in exactly one direction and would shrink below half.
- A picture that already shows at its real size or larger takes no click.
- Real size stops at 4096 px on the long side (*my call*, memory).
- Title: "Screenshot · 1676 × 317 · klik: perbesar", enlarged "… · klik: utuh"
  (English "click: enlarge", "click: whole"). No hint when a click does nothing.
- Only the thumbnail left: "Screenshot · pratinjau kecil" / "small preview". The
  copy and drag notices keep their longer text.

## Must not change

The File shelf's preview, the text preview, how the preview closes, the wheel
over a picture (does nothing), and no decode, pack or file write on the UI thread
for the preview or the save (copy and drag unpack there already; they now may also
read that one file).

## Old cards

A card whose original is already gone stays small, and so will every image card
present when this version is installed: the running version has not saved them.
Matching cards to files in Pictures\Screenshots was checked and left out: Vale's own
captures are not saved there by default, and the newest file is from 7 December.

## Accepted

- With "Simpan setelah restart" off, pictures past the memory budget stay small.
- An older Vale does not know the folder: a card deleted there leaves its sealed
  file until a newer Vale starts.
- Vale killed within a second or two of a copy may lose that original.

## Done means

A screenshot taken in the new version is sharp in the preview after Vale restarts,
copies and drags at full size, and a wide one can be read. Focused tests cover the
files' rules, the limit, the zoom geometry and the fallbacks.
