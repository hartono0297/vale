# Zip tests without the system `tar` (short design)

## Why
Three tests in `src/phone/zip_stream.rs` (`a_zip_extracts_to_the_same_tree`,
`zip64_records_extract_too`, `zip64_and_plain_entries_mix_in_one_archive`) shell out to
`tar -xf`. Windows now ships bsdtar 3.8.9, which skips a zip entry with a Unicode name
("empty or unreadable filename"), even in a zip made by PowerShell's `Compress-Archive`.
The writer is not at fault, but `cargo test --locked` on `main` is red.

## Goal
The tests check the same thing as before (the zip holds the same tree: every file byte for
byte, the empty folder, no root prefix, the Unicode name, ZIP64 records) without depending
on any tool installed on the machine.

Non-goals: no change to the writer or the server. No new crate. No release.

## Approaches
1. **Own strict reader in the test module (picked).** Reads like a real extractor: end
   record, then the ZIP64 locator and end record when present, then the central directory,
   then each local header. Checks: signatures, the UTF-8 flag on every entry, local and
   central fields agree, sizes, the CRC recomputed from the data and matched against the
   central record and the data descriptor, offsets, the end records' counts and sizes, and
   that the archive has no stray bytes. Fast, deterministic, no dependency.
   Risk: it can share a misreading of the spec with the writer. Covered by writing it from
   APPNOTE, strictly, and by a one-time manual interop check recorded in the memory note.
2. **.NET `ZipFile` through PowerShell.** A real third-party extractor that honours the UTF-8
   flag, but still a machine tool that an update can change, and it adds ~1-2 s of
   PowerShell start-up per test.
3. **The `zip` crate as a dev-dependency.** Independent and trustworthy, but a large
   dependency tree for three tests; the project keeps dependencies minimal.

`an_empty_folder_is_a_valid_zip` (`tar -tf`) moves to the reader too, so no test in the
module calls `tar` any more.

## Done
`cargo test --locked` green on `main`; memory note `docs/memory/shelf-folder-zip.md`
updated with the reason and the interop results (tar ASCII, .NET and Explorer "Extract all"
with a Unicode name).
