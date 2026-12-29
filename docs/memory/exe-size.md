---
tags: [decision, build, size]
date: 2026-11-02
---

# Exe size: what was measured, what was trimmed

Measured with `cargo build --release --locked` (profile: `opt-level = "s"`,
lto, 1 codegen unit, `panic = abort`, strip). The shipped v3.5.0 exe is
2,479,104 bytes; the same source built in this worktree is 2,479,616 (the
embedded path of the PDB moves it by up to 512 bytes, so compare builds made
in folders of the same name length).

## Where the bytes are (2,441,728 after the icon change)

| Section | Bytes | What |
|---|---|---|
| `.text` | 1,909,760 | code: `vale` 1,000 KiB, `std` 572 KiB, serde_core/serde_json/chrono ~40 KiB each, hashbrown 32, `windows` 17 |
| `.rdata` | 275,456 | strings (i18n), tables |
| `.rsrc` | 208,384 | fonts 189 KB ([[studio-font-sources]]), icon 12.5 KB, manifest |
| `.pdata` | 37,376 | unwind tables |

`cargo bloat` (installed with `cargo install cargo-bloat`, needs
`CARGO_PROFILE_RELEASE_STRIP=false` and its own `CARGO_TARGET_DIR` to see
symbols): the biggest functions are `Renderer::paint_page` 55 KiB,
`app::run` 49, `App::apply` 30, `Renderer::page_layout` 27, `mole::serve` 26,
`std` process spawn 23. 3,000+ functions under 8 KiB make up 70 % of `.text`:
no single thing to cut.

## Tried

| Change | Exe bytes | Kept |
|---|---|---|
| baseline (v3.5.0 source) | 2,479,616 | |
| `opt-level = "z"` for everything | 2,153,472 (-326,144, -13 %) | **no**, see below |
| dependencies only at `z`, `vale` at `s` | 2,484,736 (+5 KB) | no |
| icon: small sizes as PNG frames, identical pixels | 2,441,728 (-37,888) | **yes** |
| `windows` features: drop `Win32_System_Com_StructuredStorage`, `Win32_System_WinRT`, `Foundation_Collections`, `ApplicationModel` (the only ones with no direct path in `src`) | did not compile (`STGMEDIUM`/`IDataObject::GetData`, `UserNotification::AppInfo`, screenshot frames need them) | no |
| fonts | untouched | see below |

- **`z` is an owner option, not applied.** It saves about 326 KB (about 2.12 MB
  with the new icon, derived not built) but the island
  animates the panel and the notch with per-frame drawing code, and no release
  demo can run inside the workflow to show the frame times are equal. Try it
  by hand (`opt-level = "z"` in `[profile.release]`), watch the page slides
  and the lyric scroll, then decide.
  **Decided 2026-10-30: the owner keeps `"s"`.** Don't propose `z` again
  unless size becomes a real problem.
- **Icon.** `scripts/make-icon.ps1` now writes PNG payloads at every size (it
  wrote 32 bpp DIBs below 128 px). Same nine sizes, 50,457 -> 12,573 bytes.
  `src/ui/icon_frames.rs` decodes every frame through WIC and compares an
  FNV-1a hash of the BGRA pixels with the hashes taken from the v3.5.0 icon, and
  loads the embedded icon with `LoadIconWithScaleDown` at 10 sizes. The
  regenerated `logo-256.png` came out byte-identical, so the script is
  deterministic.
- **Fonts left alone.** The subset is already ASCII, Latin-1, Latin Extended-A
  and the symbols; by table, `glyf` is 21-27 KB of each 35-39 KB file, the
  rest is hinting, kerning (`GPOS` 12.7 KB in DM Sans) and a 0.9 KB `name`
  table the loader reads. Dropping layout features (`liga`, `calt`, `ccmp`) or
  hinting changes rendering; nothing else is worth the risk. New guard
  `src/ui/font_coverage.rs`: parses the `cmap` of the embedded TTFs, pins the
  count of mapped code points in the subset per font (DM Sans 325, DM Mono
  316), checks the symbols the UI draws (`·`, `×`, `÷`, `°`, `±`, `§`, `–`,
  `—`, `…`, `›`, `→`, `↑`, `↓`, `−`, quotes, `•`, `€`, `™`, `%`) and scans every
  non-test, non-comment character in `src/**` against DM Sans. "Non-test"
  means each `#[cfg(test)]` item is cut out by brace depth (not the file from
  the first `#[cfg(test)]` on: i18n.rs and mole.rs have test-only helpers near
  the top), and files declared `#[cfg(test)] mod x;` are skipped. Characters
  matched but never drawn (U+201B in `ps_quote`) go in `NOT_DRAWN`.
  Characters already outside the fonts, drawn through DirectWrite's system
  fallback today, are listed in `SYSTEM_FALLBACK` (`↗`, `↳`, `≤`, `▸`, `♪`,
  box drawing, `✓`, `●`). DM Sans has no `✓` and DM Mono has no arrows; that
  is how the source families are, not a loss from subsetting.
- **No dead code** to remove: the release and test builds are warning-free
  (rustc's `dead_code` covers a binary crate), and nothing else is proven
  unused by grep.
- **Not tried on purpose:** UPX, removing features, font swaps, dependency swaps
  (`serde_json/preserve_order` pulls `indexmap`, 5 KiB), static CRT (changes
  the redistributable story), `build-std` (needs nightly).

## Equalizer capture (2026-10-31)

[[eq-follow-audio]] added about 31 KB (2,508,288 -> 2,539,008 bytes, +1.2 %):
the analyzer, the WASAPI client and the Settings row. No new crate and no new
`windows` feature.

## The typing cat (2026-11-01)

[[cat-types-while-working]] (the laptop, paws, glance, typing shape and
`TIMER_TYPING`) took the release exe from 2,816,000 to 2,821,120 bytes
(+5,120, +0.18 %). Both were built with `cargo build --release --locked` in
two folders of the same name length (`main` from `git archive`, and the
branch), each with its own `CARGO_TARGET_DIR`, so the running island's exe was
never touched. No new crate and no new `windows` feature.

## JetBrains Mono for the UI font option (2026-11-02)

[[ui-font-option]] embeds JetBrains Mono 400/500/600 (RCDATA 208-210). Built
with `cargo build --release --locked` in two folders of the same name length
(`main` from `git archive`, and the branch), each with its own
`CARGO_TARGET_DIR`, so the running island's exe was never touched:

| | Exe bytes |
|---|---|
| `main` (v3.12.0) | 2,913,792 |
| branch | 3,040,768 (+126,976, +4.4 %) |

Fonts total (`assets/fonts/*.ttf`): 321,880 bytes, 314.3 KB, up from 193,740
(189 KB): DM Sans 3 x 39.3 KB, DM Mono 35.3 + 35.9 KB, JetBrains Mono 41.8 +
41.5 + 41.9 KB. The budget is 370 KB (`LIMIT` in `VerifyPy`), so JetBrains
Mono keeps its hinting; if a later font does not fit, drop hinting for that
family only before touching the limit. The ligatures (`calt`, `liga`, `dlig`)
are already dropped from the subset ([[studio-font-sources]]). No new crate
and no new `windows` feature; the code added is the font selection, the
Mono sizes and the Settings row.

## The lyrics card (2026-11-04)

[[lyrics-card]] (its window, pure layout and colour modules, the sixth hotkey row,
the Musik button, `MediaCommand::Seek` and `can_seek`) took the release exe from
3,186,688 to 3,233,280 bytes (+46,592, +1.46 %). Built with `cargo build
--release --locked` from `git archive` of `main` and from the branch, each in its
own `CARGO_TARGET_DIR` (folder names of different length, so up to 512 bytes of
the difference is the PDB path). No new crate and no new `windows` feature.

## The phone link, phase 1 (2026-11-04)

[[shelf-phone]] (the local HTTP server, the page, the QR code, the four views
and their drawing, the video icon, the format-control and UTF-16 name rules)
took the release exe from 3,235,328 to 3,351,040 bytes (+115,712, +3.6 %),
measured on the fix-up branch's last code commit merged onto `main` f83dbf0
(which already has the lyrics card; the first count, 3,186,688 to 3,299,840,
was made before it and before the review fixes). Built with
`cargo build --release --locked` in two folders of the same path length
(`base` and `head`, both from `git archive`), each with its own
`CARGO_TARGET_DIR`, so the running island's exe was never touched; no
warning in either. A folder name of a different length moves the exe by up
to 512 bytes (the embedded PDB path), so only same-length folders compare.
The new parts: `qrcodegen` 1.8.0 (one crate, no
dependency), four `windows` features (`Win32_NetworkManagement_IpHelper`,
`Win32_NetworkManagement_Ndis`, `Win32_Networking_WinSock`,
`Win32_Networking_NetworkListManager`), about 14 KB of page text, the
Indonesian and English strings and the layout and paint code. No HTTP crate
and no thread pool.

## The phone link, phase 2 (2026-11-04)

[[shelf-phone]] phase 2 (shared set, Range, WIC thumbnails, the file routes, the page's
second tab, the send view and its strings) took the release exe from 3,463,168 to
3,505,664 bytes (+42,496, +1.23 %). Built with `cargo build --release --locked` from
`git archive` of `main` (c1fa7a7) and of the branch head, in two folders of the same path
length (`base` and `head`), each with its own `CARGO_TARGET_DIR`; no warning in either. No
new crate and no new `windows` feature (WIC was already enabled); the page grew from
14 KB to 24 KB of text.

## Idle RAM and CPU

Not measured. The release exe is single-instance and reads real user data, and
the owner's Vale must keep running; the debug `--demo` process says little
about release. The changes here (a smaller icon resource) do not touch runtime
code. Idle budget stays as in [[bata-idle-power-budget]].

Listed in [[index]].

## Desktop widgets, phase 1 (2026-11-04)

`cargo build --release --locked`, same toolchain, before (main at 3.17.0) and
after:

| Build | Bytes |
|---|---|
| `main` (3.17.0) | 3,186,688 |
| branch (widgets phase 1) | 3,294,720 (+108,032, +3.4 %) |

No new crate and no new `windows` feature: the host, the drawing, the
checklist, snap and placement maths, the colour popover, the Settings page and
the extra strings. `--demo-widgets` is debug-only and not in the release exe.

After the finish merge with the lyrics card (`cargo build --release --locked`, 0 warnings) `vale.exe` is 3,346,944 bytes; the part from the lyrics card is on [[lyrics-card]].

## The phone link, simplified (v3.19, 2026-11-04)

[[shelf-phone]] lost the approval (code, pairing cookie, rejections), the Kirim ke HP
tick view and its drawing, and gained the Public warning, the shelf sync with its loop
guard and the token's auto-rotation. The release exe went from 3,510,272 (`main`
81babbc, v3.18.0) to 3,488,256 bytes (-22,016, -0.63 %). Built with `cargo build
--release --locked` in two folders of the same path length (`base` and `head`, both
from `git archive`), each with its own `CARGO_TARGET_DIR`, so the running island's exe was
never touched; no warning in either. No new crate and no new `windows` feature.

## The sticky note list (2026-11-05)

[[sticky-note-list]]: the list window, its pure rules, the hidden-EDIT search,
the header's list button, the eighth hotkey row, the tray item, `NotesStore::restore`
and the strings (both languages). `cargo build --release --locked`, 0 warnings, the
same toolchain, built from `git archive` of the base and from this branch, each with
its own `CARGO_TARGET_DIR` (the two folders do not have the same path length, so the
embedded PDB path moves either exe by up to 512 bytes):

| Build | Bytes |
|---|---|
| `main` (9cfa869, 3.20.0 plus docs) | 3,632,128 |
| branch (sticky note list) | 3,686,400 (+54,272, +1.5 %) |

No new crate and no new `windows` feature (`MonitorFromPoint`, `GetDpiForMonitor`,
the EDIT and DirectWrite calls were already in use). `--demo-note-list` is debug-only
and not in the release exe.

## Format toolbar and images (2026-11-05)

[[widgets]], "Format toolbar and images": the rich-text runs, the bar and its popup,
bullets, up to four images (WIC import, decode, drawing), the clipboard format,
the phone page's formatting and the strings (both languages). `cargo build
--release --locked`, 0 warnings, built in this worktree (its path is not the same
length as the folders of the earlier entries, so the embedded PDB path moves the
exe by up to 512 bytes):

| Build | Bytes |
|---|---|
| sticky note list (entry above, 3.20.0 plus the list) | 3,686,400 |
| this branch (format toolbar and images) | 3,810,816 (+124,416, +3.4 %) |

No new crate and no new `windows` feature (WIC, `IFileOpenDialog`, the clipboard,
`DragQueryFileW` and Direct2D bitmap brushes were all in use already). The demo's
two gradient PNGs are generated at run time in debug builds only: no image is
bundled, so the exe grew by code and strings alone.

## Dirty-rect present and the EQ skip (2026-11-06)

[[bata-idle-power-budget]], "Dirty-rect present and the EQ skip": `ui/dirty.rs` (pure
plan, bounds and `EqKey`, with its tests), the renderer's dirty clip and
`UpdateLayeredWindowIndirect` present, the app's `full_redraw` flags and
`draw_eq_tick`. The self-check (`DI_DIRTY_CHECK`) and the demo's `DI_HALO` are
debug-only. `cargo build --release --locked`, 0 warnings. Both exes were built
from clean copies of the sources in scratchpad folders (the embedded PDB path
moves either exe by up to 512 bytes), `main` at 996b646 (5.0.0) against this
branch:

| Build | Bytes |
|---|---|
| `main` (996b646, 5.0.0) | 3,830,784 |
| this branch (dirty rect and EQ skip) | 3,841,536 (+10,752, +0.3 %) |

No new crate and no new `windows` feature (`UpdateLayeredWindowIndirect` and
`UPDATELAYEREDWINDOWINFO` are in `Win32_UI_WindowsAndMessaging`, already on). The
growth is the planner, the clip and the key; the self-check compiles out.

## Island on a WIC bitmap target (2026-11-06)

[[bata-idle-power-budget]], "The WIC bitmap target", and [[d2d-dc-target-full-copy]]: the island
draws on a persistent software WIC bitmap target and copies the dirty rows into
the DIB, no `BindDC` per frame. `cargo build --release --locked`, 0 warnings. Both
exes were built from clean `git archive` copies of the sources in two scratchpad
folders of the same path length (the embedded PDB path moves an exe by up to 512
bytes), `main` at fcf5dd7 against this branch:

| Build | Bytes |
|---|---|
| `main` (fcf5dd7) | 3,851,264 |
| this branch (WIC target) | 3,852,800 (+1,536, +0.04 %) |

No new crate and no new `windows` feature (WIC and Direct2D were on already).

## Audio recording, phase 1 (2026-11-07)

[[recording-audio]]: `main` at f0df4bd, `cargo build --release --locked`, 0
warnings, against the installed 5.1.0 release exe (built by CI in another path,
so up to 512 bytes of noise):

| Build | Bytes |
|---|---|
| 5.1.0 release | 3,856,384 |
| `main` with recording | 3,979,264 (+122,880, +3.2 %) |

No new crate. New `windows` features for WASAPI capture and Media Foundation;
Media Foundation is loaded at run time ([[media-foundation-dynamic-load]]), so
it adds no import.

## Recording controls (2026-11-08)

[[recording-controls]]: `main` at 10e45b5 against `main` at 09a0ee5 (phase 1),
both built in the main checkout, `cargo build --release --locked`, 0 warnings:

| Build | Bytes |
|---|---|
| 09a0ee5 (phase 1) | 3,979,264 |
| 10e45b5 (mute, devices, echo) | 4,016,640 (+37,376, +0.9 %) |

One new `windows` feature (`Win32_Devices_FunctionDiscovery`, for the device
friendly name key); no new crate.

## Notch mute and the themed dropdown (2026-11-08)

[[notch-rec-mute]], [[menu-pop]]: `main` at 53652f6 against b19d860, both
built in the main checkout, `cargo build --release --locked`, 0 warnings:

| Build | Bytes |
|---|---|
| b19d860 (recording controls) | 4,016,640 |
| 53652f6 (notch mute, `menu_pop`) | 4,034,560 (+17,920, +0.4 %) |

No new crate and no new `windows` feature.

## Transcript, phase 2 (2026-11-09)

[[transcript]]: the transcript branch (head 3bf0853) against `main` at 53652f6,
`cargo build --release --locked`, 0 warnings:

| Build | Bytes |
|---|---|
| 53652f6 (notch mute, `menu_pop`) | 4,034,560 |
| 3bf0853 (transcript), worktree path | 4,297,728 (+263,168, +257 KiB, +6.5 %) |
| 3bf0853 (transcript), main checkout | 4,297,216 (+262,656, +256.5 KiB, +6.5 %) |
| 4a6294d (transcript polish), main checkout | 4,299,776 (+2,560 on 3bf0853) |

The spec's "a few tens of KB" was not reachable: the transcript core, window,
player and Settings card are all new code. The worktree path was longer than
main's, which moves the size by at most 512 bytes. Nothing trimmed yet.

## Screen recording, phase 3 (2026-11-11)

`cargo build --release --locked`, 0 warnings, built in the `screen-rec`
worktree (a longer path than main's, so up to 512 bytes of the difference are
the path):

| Build | Bytes |
|---|---|
| 4a6294d (transcript polish), main checkout | 4,299,776 |
| ce67e90 (screen recording), worktree path | 4,461,056 (+161,280, +157.5 KiB, +3.75 %) |

Graphics Capture, the D3D11 compositor, the H.264 encoder, the picker and the
controller are all new code; no new crate. Nothing trimmed. See [[screen-recording]].

## Screen recording, phase 4: zoom and cursor effects (2026-11-11)

`cargo build --release --locked` in the `phase4-zoom` worktree:

| Build | Bytes |
|---|---|
| ce67e90 (screen recording, phase 3), worktree path | 4,461,056 |
| 79c6f68 (zoom, wheel hook, cursor highlight), worktree path | 4,469,760 (+8,704, +8.5 KiB) |

The zoom camera and ripples were already in phase 3; phase 4 added the wheel
hook thread, the highlight brush, two settings and a hotkey row. See
[[screen-recording]].

## Live captions, phase 5 (2026-11-11)

`cargo build --release --locked`, 0 warnings, `main` at 9ea1132 (`git archive`
into a scratch folder, its own `CARGO_TARGET_DIR`, build 4m37s) against the
`captions` worktree at 54377fa (3m10s):

| Build | Bytes |
|---|---|
| 9ea1132 (main), scratch path | 4,469,760 |
| 54377fa (live captions), worktree path | 4,557,824 (+88,064, +86 KiB, +1.97 %) |

The embedded PDB path differs (the scratch `target\release\deps` is 129
characters, the worktree's 71), so up to 512 bytes of the difference are the
path. New code: `caption_card/`, `captions/`, `app_captions.rs`, `ui/card_surface.rs`, plus
edits for the notch line, the Rekam switch, the Settings card and strings. No
change to `Cargo.toml`, `Cargo.lock` or `assets` (checked with git diff). Nothing trimmed. See [[transcript]].

## Screen recording quality choice (2026-11-12)

`cargo build --release --locked`, 0 warnings, `main` at ad08324 (v5.2.0, `git
archive` into a scratch folder with its own target) against the `rec-quality`
worktree at 3d43146:

| Build | Bytes |
|---|---|
| ad08324 (v5.2.0), scratch path | 4,558,848 |
| 3d43146 (video quality), worktree path | 4,562,944 (+4,096, +4 KiB) |

The PDB paths differ in length again (scratch longer), so the real growth may be
a few hundred bytes more. New: `VideoQuality`, the shorter-side cap and the
estimate in `screenrec/plan.rs`, one Settings row, two strings. No change to
`Cargo.toml`, `Cargo.lock` or `assets`. See [[recording-quality]].

## Clipboard image drag-out (2026-11-12)

`cargo build --release --locked`, 0 warnings, `feat/clip-drag` worktree at
c5cf3b0 (on v5.2.0, before main's video-quality merge) against ad08324:

| Build | Bytes |
|---|---|
| ad08324 (v5.2.0), scratch path | 4,558,848 |
| c5cf3b0 (clip drag-out), worktree path | 4,566,528 (+7,680, +7.5 KiB) |

PDB path lengths differ (scratch longer). New: `clipboard/drag.rs`, the
`encode_png` split in `pack.rs`, the press/drag/timer wiring in `app_clip.rs`,
one string. No change to `Cargo.toml`, `Cargo.lock` or `assets`. See
[[clipboard-drag-out]].

## Falk and sitting-octopus mascots (2026-11-13)

`cargo build --release --locked`, 0 warnings, both in worktrees with
six-letter folder names (`.claude/worktrees/maskot`, `.claude/worktrees/mainsz`):

| Build | Bytes |
|---|---|
| 83f1e6e (main before the merge) | 4,590,592 |
| 2bd6866 (feat/maskot with main merged) | 4,618,752 (+28,160, +27.5 KiB, +0.61 %) |

New: `src/ui/mascot.rs` (the falk and octopus geometry and painters), the
per-mascot accessories in `cat_style.rs`, the Settings Maskot row and coat
swatches, hop / wave / flush in `robot.rs`, i18n strings, demo scenes (debug
only, not in the release exe). No change to `Cargo.toml`, `Cargo.lock` or
`assets`. See [[maskot-falk-gurita]].

## Phone link over Tailscale (2026-11-13)

`cargo build --release --locked`, 0 warnings, both in the
`.claude/worktrees/phone-tailscale` worktree:

| Build | Bytes |
|---|---|
| 7c05e68 (main before the merge, v5.3.0 code) | 4,690,944 |
| 53c866b (feat/phone-tailscale, same tree as merge a6bed3e) | 4,695,040 (+4,096, +4 KiB, +0.09 %) |

New: `pick_tailscale` / `is_tailnet` / `peer_allowed` in `phone/net.rs`,
`detect_tailscale`, the `phone_net` config key, the header switch (`phone_seg`,
`paint_segment` shared with the cleaner), six strings. No change to `Cargo.toml`,
`Cargo.lock` or `assets`. See [[shelf-phone]].

## Export and import settings (2026-11-13)

`cargo build --release --locked`, 0 warnings, in the
`.claude/worktrees/config-transfer` worktree:

| Build | Bytes |
|---|---|
| 53c866b (phone link over Tailscale, same code as e648697) | 4,695,040 |
| 4f16e2d (feat/config-transfer, same tree as merge ffc51cf) | 4,750,336 (+55,296, +54 KiB, +1.18 %) |

New: `src/config_transfer.rs` (classification, format, merge, file helpers),
`src/app_transfer.rs`, the save and open file dialogs, the Tentang card, about
twenty strings. No change to `Cargo.toml`, `Cargo.lock` or `assets`. See
[[settings-transfer]].

## Shelf image preview (2026-11-14)

[[shelf-image-preview]] (WIC decode, thumbnail cache, the preview view, the
right-click item, the strings): the exe size was not measured. The release build
(fat LTO) takes over an hour on this PC, so it is measured at release time. No new
crate and no new `windows` feature were added (WIC was already enabled); the demo
scenes are debug-only and not in the release exe.

## Mascot face in the shrunk notch (2026-11-15)

[[peek-mascot-face]]: `cargo build --release --locked` at c30d178 in the
`.claude/worktrees/mata-maskot` worktree gave 4,934,144 bytes against
4,930,048 for `main` at ee01688 in the main checkout (+4,096, about +4 KiB;
the folder name lengths differ, so up to 512 bytes of that is the PDB path).
No new crate or `windows` feature.

## Warna notch: Polos, Gradasi, Jadi muka (2026-11-17)

[[notch-colour-style]]: `cargo build --release --locked` on `main` at e0c7738 in
the main checkout gave 4,997,120 bytes against 4,948,480 for the v5.5.2
release asset (+48,640, about +47.5 KiB; the release workflow builds in another
folder, so up to 512 bytes of that is the PDB path). The colour module, the
gradient fill, the mark-only face painter and its accessory pieces, and their
settings row. No new crate or `windows` feature.
Accessories following the face (2641ff8, 2026-11-18): 4,998,656 bytes, +1,536 over
e0c7738 in the same folder.

## Tanda tangan (2026-11-21)

[[tanda-tangan]]: `cargo build --release --locked` on the feature branch tip gave 6,028,800 bytes against the 5,009,920 baseline measured on `main` at 9271d1c (+1,018,880, about +995 KiB, +20.3 %). In the spike lopdf alone was about 712 KB (with its encryption code) and `Data_Pdf` about 57 KB; the rest is the window, the writer, the maker and the Office driver. New crate: `lopdf` 0.47 (default features off); `miniz_oxide` moved to 0.9 to share lopdf's copy; one new `windows` feature (`Data_Pdf`). The owner's cap was +1.3 MB (1,363,148). `--demo-sign` is debug-only.

## Sign: text formatting (2026-11-21)

[[sign-text-format]]: `format-teks` branch, `cargo build --release --locked` gave 6,062,080 bytes against 6,028,800 on `main` bc3a7af (+33,280, about +32.5 KiB, +0.55 %). No new crate and no new `windows` feature; PDF fonts are the base-14 ones, nothing embedded. Still under the Tanda tangan module cap (6,373,068).

## Sign: typed-signature fonts (2026-11-23)

[[sign-typed-fonts]]: `cargo build --release --locked` on the branch (merged with `main` e391e17) gave 6,282,752 bytes against 6,064,128 on `main` e391e17 (+218,624, about +213.5 KiB, +3.6 %). The four sign fonts are 216,292 bytes of it (no hinting); no new crate, no new `windows` feature. Still under the Tanda tangan module cap (6,373,068), about 90 KB left.

## Shipped release sizes

The `vale.exe` asset of each GitHub release (built by the release workflow,
checksum checked against `vale.exe.sha256` at release time):

| Release | Bytes |
|---|---|
| v5.2.0 (ad08324) | 4,559,360 |
| v5.3.0 (55a50a2) | 4,698,112 (+138,752 over v5.2.0: video quality, clipboard drag-out, settings spacing, one recordings folder, Rekam redesign, falk and octopus mascots, tooltips) |
| v5.3.1 (443f208) | 4,759,040 (+60,928: Tailscale phone link, settings export and import) |
| v5.5.0 (1ac63bd) | 4,937,728 (+178,688: mascot stories parts 1 and 2, What's new, shelf image preview, clipboard Clear all, fresh-install layout) |
| v5.5.1 (05c6b78) | 4,942,336 (+4,608: mascot-story fix, the mascot's mini face in the shrunk notch) |
| v5.5.2 (9710214) | 4,948,480 (+6,144: phone link copy button, drop onto the phone page, laptop naming) |
| v5.5.5 (6a74e35) | 5,007,360 (+58,880: notch colour Polos, Gradasi, Jadi muka; v5.5.3 and v5.5.4 were skipped) |
| v5.5.6 (e9d0c59) | 5,016,064 (+8,704: mascot plays on the hour, info button) |
| v5.5.7 (9271d1c) | 5,017,088 (+1,024: transcript CPU retry, Face notch and lyric fixes) |
| v5.6.0 (684f272) | 6,072,320 (+1,055,232: document signing with lopdf and Windows.Data.Pdf, text formatting, screenshot rotate in the editor and in place) |
| v5.6.1 (3fda6a7) | 6,072,320 (+0: falk Grey coat becomes Kuning, colour data only) |
| v5.6.2 (2828e48) | 6,292,992 (+220,672: four bundled handwriting fonts for typed signatures, ink on placed marks, notch kept on top) |
| v5.6.3 (024542d) | 6,313,984 (+20,992: shelf folders as a streamed zip on the phone link, sticky resize from every edge) |
| v5.6.4 (028f21a) | 6,322,688 (+8,704: sleep reminder, sticky peek follows the mascot, sticky notes settings page) |
| v5.7.0 (0e4d281) | 6,360,576 (+37,888: the corgi, a fourth mascot with three stories; Bandana for every mascot) |
| v5.8.0 (cd88499) | 6,479,872 (+119,296: Kaca, the glass notch fill: snapshot and live composition glass, two more `windows` crate features) |

## Image to text (2026-12-04)

`cargo build --release --locked`, same target dir, [[image-to-text]]:

| Build | Bytes |
|---|---|
| c1cb2c7 (main before the merge) | 6,509,568 |
| f730685 (after the merge) | 6,526,976 (+17,408, +17.0 KiB, +0.27 %) |

Three new `windows` crate features (`Media_Ocr`, `Graphics_Imaging`,
`Globalization`); no new crate.

## Dependency update (2026-12-09)

`cargo build --release --locked`, same target dir, [[dependency-updates]]
(33 crates by `cargo update`, `lopdf` 0.48, which drops `rand`, `rand_core`
and `chacha20`):

| Build | Bytes |
|---|---|
| f730685 (main before, built 2026-12-04) | 6,526,976 |
| c44f2cc (worktree `dep-update`) | 6,529,024 (+2,048, +0.03 %) |

## Clipboard preview (2026-12-10)

`cargo build --release --locked`, same target dir, [[clipboard-preview]]:

| Build | Bytes |
|---|---|
| c44f2cc (the code on `main` before) | 6,529,024 |
| 8d91f4e (after the merge) | 6,541,312 (+12,288, +12.0 KiB, +0.19 %) |

No new crate or `windows` feature.

## Clipboard originals and zoom (2026-12-10)

`cargo build --release --locked`, same target dir, [[clipboard-originals-on-disk]]:

| Build | Bytes |
|---|---|
| 8d91f4e (the code on `main` before) | 6,541,312 |
| 91ca0af (after the merge) | 6,569,984 (+28,672, +28.0 KiB, +0.44 %) |

No new crate or `windows` feature.

## Countdown widget (2026-12-13)

`cargo build --release --locked`, same target dir, [[countdown-widget]]:

| Build | Bytes |
|---|---|
| ba84ba8 (the code on `main` before; 91ca0af's code plus the 5.9.1 version bump) | 6,569,984 |
| 82a8730 (after the merge) | 6,648,320 (+78,336, +76.5 KiB, +1.19 %) |

No new crate or `windows` feature.

## Kaca widget paper (2026-12-14)

`cargo build --release --locked`, same target dir, [[kaca-widget]]:

| Build | Bytes |
|---|---|
| 5ea3351 (the code on `main` before; 82a8730's code) | 6,648,320 |
| bb2fe29 (after the merge) | 6,721,536 (+73,216, +71.5 KiB, +1.10 %) |

No new crate or `windows` feature.

## First-run setup (2026-12-15)

`cargo build --release --locked` by the final reviewer on the branch at f1aaccf
(before the last small fixes), [[first-run-setup]]; main was not rebuilt, so the
base is the Kaca entry above:

| Build | Bytes |
|---|---|
| bb2fe29 (Kaca merge) | 6,721,536 |
| f1aaccf (setup branch) | 6,779,392 (+57,856, +56.5 KiB, +0.86 %) |

No new crate or `windows` feature.

## Setup v3 "Coba langsung" (2026-12-16)

`cargo build --release --locked` by the final reviewer on the v3 branch
(before its last small fixes), [[first-run-setup]]; the delta also holds main's
code commits since f1aaccf (3dcb48e, 8365ad8):

| Build | Bytes |
|---|---|
| f1aaccf (setup branch) | 6,779,392 |
| setup-ui branch (v3) | 6,807,552 (+28,160, +27.5 KiB, +0.42 %) |

No new crate or `windows` feature.

## Notes views (2026-12-17)

`cargo build --release --locked` by the final reviewer on the notes-view branch
at af1774c (before its last small fix), [[notes-view]]; main was not rebuilt, so
the delta may also hold setup v3's last small fixes:

| Build | Bytes |
|---|---|
| setup-ui branch (v3) | 6,807,552 |
| af1774c (notes-view branch) | 6,816,256 (+8,704, +8.5 KiB, +0.13 %) |

No new crate or `windows` feature.

## Music cover whole (2026-12-18)

`cargo build --release --locked` by the final reviewer on the music-art branch
at 2034f03 (before its last small fix), [[music-cover-whole]]; the folder name
is one character shorter than notes-view's, so up to 512 bytes of the delta
may be the PDB path:

| Build | Bytes |
|---|---|
| af1774c (notes-view branch) | 6,816,256 |
| 2034f03 (music-art branch) | 6,819,840 (+3,584, +3.5 KiB, +0.05 %) |

No new crate or `windows` feature.

## Calendar events on this PC (2026-12-25)

`cargo build --release --locked` by the final reviewer on the cal-local branch
at 66b10bb (before its last text fix), [[local-calendar-events]]; same folder
name length as music-art; the delta also holds the 5.11.1 What's new entry:

| Build | Bytes |
|---|---|
| 2034f03 (music-art branch) | 6,819,840 |
| 66b10bb (cal-local branch) | 6,853,632 (+33,792, +33.0 KiB, +0.50 %) |

No new crate or `windows` feature.

## 3D mascots (2026-12-29)

`cargo build --release --locked` in the maskot-3d worktree at a219377,
[[maskot-3d]]; the base is the released exe:

| Build | Bytes |
|---|---|
| v5.12.0 (GitHub release) | 6,844,928 |
| a219377 (maskot-3d branch) | 7,342,592 (+497,664, +486.0 KiB, +7.27 %) |
| v5.13.0 (GitHub release) | 7,332,352 (+487,424, +476.0 KiB, +7.12 %) |

No new crate. One new `windows` feature, `Win32_Graphics_Direct3D_Fxc`, which
only the tests use; Direct3D 11 was already in for the screen recording. The
compiled shaders are 190 KB of it. The limit agreed on was 1.5 MB.
