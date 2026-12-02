# Zip tests without the system `tar` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The zip_stream tests verify the written archive with a strict in-test reader instead of `tar`.

**Architecture:** A `read_zip(buf: &[u8]) -> Vec<(String, Option<Vec<u8>>)>` helper inside `mod tests` of `src/phone/zip_stream.rs` (name, `None` for a folder, `Some(data)` for a file). It panics with a clear message on any spec violation. `assert_extracts_like` compares its result to the source tree.

**Tech Stack:** Rust 2024, std only.

**Spec:** `docs/superpowers/specs/2026-12-02-zip-test-reader-design.md`

## Global Constraints

- No new crate (no dev-dependency either).
- The writer (non-test code in `zip_stream.rs`) does not change.
- No test in `zip_stream.rs` spawns `tar`.

## Review Focus

- A reader too lenient to catch a writer bug: it must reject a wrong CRC, a local/central mismatch, a bad offset, a missing UTF-8 flag and trailing bytes. Pinned by `the_reader_rejects_a_broken_archive` (flip one CRC byte, one name byte in the local header, one offset byte; each panics).
- ZIP64 end record vs plain end record: `zip64_records_extract_too` (all ZIP64) and the mixed test must both pass the end-record checks.
- An empty folder archive (only end record): `an_empty_folder_is_a_valid_zip` reads back zero entries.

---

### Task 1: In-test reader replaces `tar`

**Files:**
- Modify: `src/phone/zip_stream.rs` (tests module only)

- [ ] **Step 1: Write the failing test** `the_reader_rejects_a_broken_archive`: build the `make_tree` zip, check `read_zip` accepts it, then for each corruption (CRC byte in the central record of `a.txt`, a name byte in its local header, the low byte of a central offset) assert `std::panic::catch_unwind(|| read_zip(&bad)).is_err()`.
- [ ] **Step 2: Run** `cargo test --locked zip_stream` - fails to compile (`read_zip` missing).
- [ ] **Step 3: Implement `read_zip`.** End record found by scanning back from the end (comment length must be 0, record at `len-22`). If the locator signature `0x07064b50` sits at `len-22-20`, read the ZIP64 end record it points to (signature, size 44, version 45, disks 0, counts, cd size/offset) and use its values; the plain end record must then hold 0xFFFF / 0xFFFFFFFF. Walk the central directory: signature, flags (bit 11 always, bit 3 on files), method 0, ZIP64 extra (id 1, size 24) exactly when the small fields are 0xFFFFFFFF. For each entry, check the local header at its offset: signature, same flags, method, time/date, name, extra (id 1, size 16) when ZIP64, CRC field 0; data follows; files then carry a descriptor (`0x08074b50`, CRC, sizes 8 or 4 bytes each). CRC from `crc32` must match central and descriptor. Entries must be contiguous from offset 0 up to the central directory; the central directory must end exactly at the ZIP64 end record or the end record, and the archive must end right after the end record. Names decode as UTF-8 (`String::from_utf8`).
- [ ] **Step 4: Swap the callers.** `assert_extracts_like(root, buf)` reads entries and asserts: names set equals `{"a.txt", "sub/", "sub/b.bin", "sub/empty/", UNI}`; each file's data equals `fs::read(root.join(rel))`; folders have no data; no name starts with the root's folder name. `an_empty_folder_is_a_valid_zip` asserts `read_zip(&buf).is_empty()`. Remove `tar()` and its `CommandExt`/`CREATE_NO_WINDOW` use only if `links_inside_are_skipped` no longer needs them (it does: keep the imports).
- [ ] **Step 5: Run** `cargo test --locked zip_stream` - all pass; then `cargo test --locked` - all pass.
- [ ] **Step 6: Commit** `test(zip): read the shelf zip back in-test instead of tar`.

### Task 2: Interop check and memory

- [ ] Extract one Unicode-name zip from the writer with .NET `ZipFile` and with Explorer (`Shell.Application` `CopyHere`), and an ASCII one with `tar`; record results in `docs/memory/shelf-folder-zip.md`.
