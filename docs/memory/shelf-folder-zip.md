---
tags: [decision, shelf, phone, zip]
date: 2026-12-02
---

# Shelf folders on the phone page: a zip built while streaming

Spec: `docs/superpowers/specs/2026-11-26-shelf-folder-zip-design.md`. Extends [[shelf-phone]].

- **Bug:** a folder card never showed on the link page's *Dari laptop* tab. The cause sat in
  two places: `sync_plan` in `app_phone.rs` dropped `ShelfKind::Folder` cards, and
  `Handle::share` / `check_shared` took regular files only. Both had to change; tests that
  call `handle.share` directly passed while the app still filtered folders (caught by the
  final review).
- **Why a zip:** a browser cannot save a folder; the File System Access API needs HTTPS and
  the link is plain HTTP. Owner picked one zip over many single downloads (2026-11-26).
- **`phone/zip_stream.rs`:** `plan(root)` walks once (DirEntry metadata, no per-file open;
  links/junctions skipped; `MAX_FILES` 20,000 → `Planned::TooMany`), entries sorted, no root
  prefix, empty dirs kept. Stored (method 0), flags bit 3 (data descriptor, CRC known only
  after reading) + bit 11 (UTF-8). `len()` is exact up front (one `layout()` shared with
  `write`), so the response has a Content-Length. ZIP64 per entry from `zip64_at`
  (0xFFFFFFFF, tests lower it). Own CRC-32 (no new crate). Tests check it with `read_zip`, a strict reader in the test module
  (see below), not with `tar.exe`.
- **Server:** decides per request: regular file → the old path untouched; plain folder →
  `<name>.zip`, `kind:"folder"`, `application/zip`, `Accept-Ranges: none`, no ETag, Range
  ignored (always 200, no resume); view/thumb 404; too many → listed `big:true`, download 500.
  A file inside that vanishes, is locked or changes size cuts the stream short (never a wrong
  byte). A shared file replaced by a folder of the same path is now served as a zip.
- **Cost:** `/api/files` walks each shared folder on every call (the page only refetches on
  `rev` change and while a Save waits); a big network folder can still be slow.
- **Not done:** a folder dropped on the page from a laptop is still skipped (page.html drop).
- **Tests do not use `tar` (2026-12-02):** Windows' bsdtar 3.8.9 (libarchive 3.8.9) skips every
  zip entry with a Unicode name ("empty or unreadable filename"), also in zips made by
  `Compress-Archive`, so three tests went red on an updated PC though they passed at v5.6.3.
  `read_zip` reads like an extractor (end record → ZIP64 locator/end record → central dir →
  local headers) and checks flags (bit 11 on every entry), sizes, offsets back to back, CRC
  against central record and descriptor, no trailing bytes; `the_reader_rejects_a_broken_archive`
  proves it is strict. Picked over .NET via PowerShell (still a machine tool, slow start) and the
  `zip` crate (big dev-dependency). Risk: a reader can share a writer's misreading of the spec,
  hence the manual check below.
- **Interop checked by hand (2026-12-02, Windows 11 26200):** a writer zip with Unicode file and
  folder names (plain and all-ZIP64) extracts byte for byte with Explorer "Extract all"
  (`Shell.Application` `CopyHere`) and .NET `ZipFile` (PowerShell 5.1); system `tar` extracts the
  ASCII ones (plain and ZIP64) but fails on the Unicode ones. Still not tried with a real phone.
- **Known, left as is:** with bit 3 set, APPNOTE 4.4.4 wants the local header's sizes zeroed;
  the writer zeroes the CRC but writes the real sizes (and `read_zip` expects that). Explorer,
  .NET and tar accept it. Java's `ZipInputStream` refuses a stored entry with bit 3 whatever
  the sizes say, so a Java-based unzipper on a phone could choke on these zips.
