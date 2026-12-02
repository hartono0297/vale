//! A folder as one stored (uncompressed) zip, streamed to any `Write`. The
//! size is known before a byte is sent (`ZipPlan::len`), so a download can
//! announce its Content-Length: every entry is stored, and the CRC, known
//! only after the file is read, goes in a data descriptor after the data.
//! ZIP64 records are used per entry when a size or an offset reaches
//! `zip64_at`, and for the end record when needed.

use super::files::open_shared;
use chrono::{DateTime, Datelike, Local, Timelike};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Files counted (folders do not count) before a folder is refused.
pub const MAX_FILES: usize = 20_000;

const CHUNK: usize = 64 * 1024;
const FLAGS_DIR: u16 = 1 << 11;
const FLAGS_FILE: u16 = (1 << 3) | (1 << 11);
const ZIP64_AT: u64 = 0xFFFF_FFFF;

pub enum Planned {
    Zip(ZipPlan),
    TooMany,
}

struct Entry {
    /// Relative path with `/`; a folder ends with `/`.
    rel: String,
    path: PathBuf,
    size: u64,
    mtime: Option<SystemTime>,
}

impl Entry {
    fn is_dir(&self) -> bool {
        self.rel.ends_with('/')
    }
}

pub struct ZipPlan {
    entries: Vec<Entry>,
    /// A size or an offset from here on is written as ZIP64.
    zip64_at: u64,
}

/// Where everything lands, from the planned sizes.
struct Layout {
    offsets: Vec<u64>,
    zip64: Vec<bool>,
    cd_offset: u64,
    cd_size: u64,
    end64: bool,
    total: u64,
}

/// Running CRC-32/IEEE: start from `0`, feed the rest as it comes.
pub fn crc32(seed: u32, bytes: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    });
    let mut c = !seed;
    for &b in bytes {
        c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

/// `None` when `root` is not a plain folder or cannot be read.
pub fn plan(root: &Path) -> Option<Planned> {
    plan_with_cap(root, MAX_FILES)
}

fn plan_with_cap(root: &Path, cap: usize) -> Option<Planned> {
    let m = fs::symlink_metadata(root).ok()?;
    if m.file_type().is_symlink() || !m.is_dir() {
        return None;
    }
    let mut entries = Vec::new();
    let mut files = 0usize;
    let mut stack = vec![(root.to_path_buf(), String::new())];
    let mut first = true;
    while let Some((dir, prefix)) = stack.pop() {
        let read = match fs::read_dir(&dir) {
            Ok(r) => r,
            // The root must be readable; a subfolder that is not is skipped.
            Err(_) if first => return None,
            Err(_) => continue,
        };
        first = false;
        for item in read.flatten() {
            let path = item.path();
            // The directory entry carries the type (reparse tag included) from
            // the listing itself: no extra handle per item.
            let Ok(kind) = item.file_type() else { continue };
            if kind.is_symlink() {
                continue;
            }
            let Ok(meta) = item.metadata() else { continue };
            let rel = format!("{prefix}{}", item.file_name().to_string_lossy());
            // A name that does not fit the zip's 16-bit length is left out.
            if rel.len() >= usize::from(u16::MAX) {
                continue;
            }
            if kind.is_dir() {
                let rel = format!("{rel}/");
                stack.push((path.clone(), rel.clone()));
                entries.push(Entry { rel, path, size: 0, mtime: meta.modified().ok() });
            } else if kind.is_file() {
                files += 1;
                if files > cap {
                    return Some(Planned::TooMany);
                }
                entries.push(Entry { rel, path, size: meta.len(), mtime: meta.modified().ok() });
            }
        }
    }
    entries.sort_by(|a, b| a.rel.cmp(&b.rel));
    Some(Planned::Zip(ZipPlan { entries, zip64_at: ZIP64_AT }))
}

/// DOS `(time, date)` in local time, never before 1980.
fn dos_time(t: Option<SystemTime>) -> (u16, u16) {
    let Some(t) = t else { return (0, 0x21) };
    let d = DateTime::<Local>::from(t);
    if d.year() < 1980 {
        return (0, 0x21);
    }
    let year = (d.year() - 1980).min(127) as u16;
    let time = (d.hour() as u16) << 11 | (d.minute() as u16) << 5 | (d.second() as u16 / 2);
    let date = year << 9 | (d.month() as u16) << 5 | d.day() as u16;
    (time, date)
}

fn u16le(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn u64le(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn local_header(e: &Entry, zip64: bool) -> Vec<u8> {
    let (time, date) = dos_time(e.mtime);
    let mut v = Vec::new();
    u32le(&mut v, 0x0403_4b50);
    u16le(&mut v, if zip64 { 45 } else { 20 });
    u16le(&mut v, if e.is_dir() { FLAGS_DIR } else { FLAGS_FILE });
    u16le(&mut v, 0);
    u16le(&mut v, time);
    u16le(&mut v, date);
    u32le(&mut v, 0);
    let small = if zip64 { 0xFFFF_FFFF } else { e.size as u32 };
    u32le(&mut v, small);
    u32le(&mut v, small);
    u16le(&mut v, e.rel.len() as u16);
    u16le(&mut v, if zip64 { 20 } else { 0 });
    v.extend_from_slice(e.rel.as_bytes());
    if zip64 {
        u16le(&mut v, 1);
        u16le(&mut v, 16);
        u64le(&mut v, e.size);
        u64le(&mut v, e.size);
    }
    v
}

fn descriptor(e: &Entry, zip64: bool, crc: u32) -> Vec<u8> {
    let mut v = Vec::new();
    u32le(&mut v, 0x0807_4b50);
    u32le(&mut v, crc);
    if zip64 {
        u64le(&mut v, e.size);
        u64le(&mut v, e.size);
    } else {
        u32le(&mut v, e.size as u32);
        u32le(&mut v, e.size as u32);
    }
    v
}

fn central_header(e: &Entry, zip64: bool, crc: u32, offset: u64) -> Vec<u8> {
    let (time, date) = dos_time(e.mtime);
    let mut v = Vec::new();
    u32le(&mut v, 0x0201_4b50);
    u16le(&mut v, 45);
    u16le(&mut v, if zip64 { 45 } else { 20 });
    u16le(&mut v, if e.is_dir() { FLAGS_DIR } else { FLAGS_FILE });
    u16le(&mut v, 0);
    u16le(&mut v, time);
    u16le(&mut v, date);
    u32le(&mut v, crc);
    let small = if zip64 { 0xFFFF_FFFF } else { e.size as u32 };
    u32le(&mut v, small);
    u32le(&mut v, small);
    u16le(&mut v, e.rel.len() as u16);
    u16le(&mut v, if zip64 { 28 } else { 0 });
    u16le(&mut v, 0);
    u16le(&mut v, 0);
    u16le(&mut v, 0);
    u32le(&mut v, if e.is_dir() { 0x10 } else { 0 });
    u32le(&mut v, if zip64 { 0xFFFF_FFFF } else { offset as u32 });
    v.extend_from_slice(e.rel.as_bytes());
    if zip64 {
        u16le(&mut v, 1);
        u16le(&mut v, 24);
        u64le(&mut v, e.size);
        u64le(&mut v, e.size);
        u64le(&mut v, offset);
    }
    v
}

fn end_records(l: &Layout, count: usize) -> Vec<u8> {
    let mut v = Vec::new();
    if l.end64 {
        u32le(&mut v, 0x0606_4b50);
        u64le(&mut v, 44);
        u16le(&mut v, 45);
        u16le(&mut v, 45);
        u32le(&mut v, 0);
        u32le(&mut v, 0);
        u64le(&mut v, count as u64);
        u64le(&mut v, count as u64);
        u64le(&mut v, l.cd_size);
        u64le(&mut v, l.cd_offset);
        u32le(&mut v, 0x0706_4b50);
        u32le(&mut v, 0);
        u64le(&mut v, l.cd_offset + l.cd_size);
        u32le(&mut v, 1);
    }
    u32le(&mut v, 0x0605_4b50);
    u16le(&mut v, 0);
    u16le(&mut v, 0);
    // With the ZIP64 end record present, readers take the real values from it.
    let n = if l.end64 { 0xFFFF } else { count as u16 };
    u16le(&mut v, n);
    u16le(&mut v, n);
    u32le(&mut v, if l.end64 { 0xFFFF_FFFF } else { l.cd_size as u32 });
    u32le(&mut v, if l.end64 { 0xFFFF_FFFF } else { l.cd_offset as u32 });
    u16le(&mut v, 0);
    v
}

impl ZipPlan {
    fn layout(&self) -> Layout {
        let at = self.zip64_at;
        let (mut off, mut cd_size) = (0u64, 0u64);
        let mut offsets = Vec::with_capacity(self.entries.len());
        let mut zip64 = Vec::with_capacity(self.entries.len());
        for e in &self.entries {
            let z = e.size >= at || off >= at;
            offsets.push(off);
            zip64.push(z);
            let name = e.rel.len() as u64;
            off += 30 + name + if z { 20 } else { 0 } + e.size;
            if !e.is_dir() {
                off += if z { 24 } else { 16 };
            }
            cd_size += 46 + name + if z { 28 } else { 0 };
        }
        let end64 = zip64.iter().any(|z| *z)
            || off >= at
            || cd_size >= at
            || self.entries.len() >= 0xFFFF;
        let total = off + cd_size + if end64 { 56 + 20 } else { 0 } + 22;
        Layout { offsets, zip64, cd_offset: off, cd_size, end64, total }
    }

    /// The exact size of the zip `write` produces.
    pub fn len(&self) -> u64 {
        self.layout().total
    }

    /// The latest modified time among the entries.
    pub fn newest(&self) -> Option<SystemTime> {
        self.entries.iter().filter_map(|e| e.mtime).max()
    }

    /// `true` only when all `len()` bytes were written. `keep_going` is asked
    /// before each header and each 64 KiB chunk; `false` stops the write.
    pub fn write(&self, out: &mut dyn Write, keep_going: &mut dyn FnMut() -> bool) -> bool {
        matches!(self.write_all(out, keep_going), Ok(true))
    }

    fn write_all(&self, out: &mut dyn Write, keep_going: &mut dyn FnMut() -> bool) -> io::Result<bool> {
        let l = self.layout();
        let mut written = 0u64;
        let mut crcs = Vec::with_capacity(self.entries.len());
        let mut buf = vec![0u8; CHUNK];
        for (e, &z) in self.entries.iter().zip(&l.zip64) {
            if !keep_going() {
                return Ok(false);
            }
            let head = local_header(e, z);
            out.write_all(&head)?;
            written += head.len() as u64;
            let mut crc = 0u32;
            if !e.is_dir() {
                let Ok(opened) = open_shared(&e.path) else { return Ok(false) };
                if opened.len != e.size {
                    return Ok(false);
                }
                let mut file = opened.file;
                let mut left = e.size;
                while left > 0 {
                    if !keep_going() {
                        return Ok(false);
                    }
                    let want = left.min(CHUNK as u64) as usize;
                    let n = file.read(&mut buf[..want])?;
                    if n == 0 {
                        return Ok(false);
                    }
                    crc = crc32(crc, &buf[..n]);
                    out.write_all(&buf[..n])?;
                    left -= n as u64;
                    written += n as u64;
                }
                let d = descriptor(e, z, crc);
                out.write_all(&d)?;
                written += d.len() as u64;
            }
            crcs.push(crc);
        }
        for (i, e) in self.entries.iter().enumerate() {
            let c = central_header(e, l.zip64[i], crcs[i], l.offsets[i]);
            out.write_all(&c)?;
            written += c.len() as u64;
        }
        let end = end_records(&l, self.entries.len());
        out.write_all(&end)?;
        written += end.len() as u64;
        out.flush()?;
        Ok(written == l.total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phone::files::tests::temp_dir;
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    const UNI: &str = "Laporan ü 日本.txt";

    fn pattern(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 7 % 251) as u8).collect()
    }

    fn make_tree(root: &Path) {
        fs::write(root.join("a.txt"), "hello").unwrap();
        fs::create_dir_all(root.join("sub").join("empty")).unwrap();
        fs::write(root.join("sub").join("b.bin"), pattern(100 * 1024)).unwrap();
        fs::write(root.join(UNI), "unicode").unwrap();
    }

    fn zip_of(root: &Path, tweak: impl FnOnce(&mut ZipPlan)) -> (Vec<u8>, u64) {
        let Some(Planned::Zip(mut p)) = plan(root) else { panic!("not planned") };
        tweak(&mut p);
        let mut buf = Vec::new();
        assert!(p.write(&mut buf, &mut || true));
        (buf, p.len())
    }

    /// One entry read back from an archive.
    struct Item {
        name: String,
        /// `None` for a folder.
        data: Option<Vec<u8>>,
        /// Written with ZIP64 records.
        zip64: bool,
    }

    /// Little-endian reads that panic past the end of the archive.
    struct At<'a>(&'a [u8]);

    impl At<'_> {
        fn bytes(&self, at: u64, n: u64) -> &[u8] {
            let (a, n) = (usize::try_from(at).unwrap(), usize::try_from(n).unwrap());
            self.0.get(a..a.checked_add(n).unwrap()).unwrap_or_else(|| panic!("read past the end at {at}"))
        }
        fn u16(&self, at: u64) -> u16 {
            u16::from_le_bytes(self.bytes(at, 2).try_into().unwrap())
        }
        fn u32(&self, at: u64) -> u32 {
            u32::from_le_bytes(self.bytes(at, 4).try_into().unwrap())
        }
        fn u64(&self, at: u64) -> u64 {
            u64::from_le_bytes(self.bytes(at, 8).try_into().unwrap())
        }
    }

    /// Reads an archive the way an extractor does (end record, ZIP64 end
    /// record, central directory, then each local entry) and checks every
    /// field this writer sets, strictly, from the zip spec (APPNOTE 6.3).
    /// Returns the entries in archive order. Panics on anything off. Written
    /// so the tests do not depend on the machine's `tar`, whose bsdtar 3.8.9
    /// skips Unicode names in any zip.
    fn read_zip(buf: &[u8]) -> Vec<Item> {
        let z = At(buf);
        let len = buf.len() as u64;
        // The end record has no comment, so it is the last 22 bytes.
        let eocd = len.checked_sub(22).expect("too short for an end record");
        assert_eq!(z.u32(eocd), 0x0605_4b50, "end record signature");
        assert_eq!((z.u16(eocd + 4), z.u16(eocd + 6)), (0, 0), "disk numbers");
        assert_eq!(z.u16(eocd + 20), 0, "comment length");
        let (n16, cd_size32, cd_off32) = (z.u16(eocd + 10), z.u32(eocd + 12), z.u32(eocd + 16));
        assert_eq!(z.u16(eocd + 8), n16, "entries on this disk");
        let has64 = eocd >= 20 && z.u32(eocd - 20) == 0x0706_4b50;
        let (count, cd_size, cd_off, cd_end) = if has64 {
            let loc = eocd - 20;
            assert_eq!(z.u32(loc + 4), 0, "locator disk");
            assert_eq!(z.u32(loc + 16), 1, "locator disk count");
            let e64 = z.u64(loc + 8);
            assert_eq!(e64 + 56, loc, "ZIP64 end record sits right before the locator");
            assert_eq!(z.u32(e64), 0x0606_4b50, "ZIP64 end record signature");
            assert_eq!(z.u64(e64 + 4), 44, "ZIP64 end record size");
            assert_eq!((z.u16(e64 + 12), z.u16(e64 + 14)), (45, 45), "ZIP64 end record versions");
            assert_eq!((z.u32(e64 + 16), z.u32(e64 + 20)), (0, 0), "ZIP64 end record disks");
            assert_eq!(z.u64(e64 + 24), z.u64(e64 + 32), "ZIP64 entry counts");
            assert_eq!((n16, cd_size32, cd_off32), (0xFFFF, 0xFFFF_FFFF, 0xFFFF_FFFF), "end record defers to ZIP64");
            (z.u64(e64 + 32), z.u64(e64 + 40), z.u64(e64 + 48), e64)
        } else {
            (u64::from(n16), u64::from(cd_size32), u64::from(cd_off32), eocd)
        };
        assert_eq!(cd_off + cd_size, cd_end, "central directory ends where the end records start");

        let mut out = Vec::new();
        let (mut c, mut next_local) = (cd_off, 0u64);
        for _ in 0..count {
            assert_eq!(z.u32(c), 0x0201_4b50, "central header signature at {c}");
            let name_len = u64::from(z.u16(c + 28));
            let name = String::from_utf8(z.bytes(c + 46, name_len).to_vec()).expect("UTF-8 name");
            let dir = name.ends_with('/');
            let flags = z.u16(c + 8);
            assert_eq!(flags, if dir { FLAGS_DIR } else { FLAGS_FILE }, "{name}: flags (bit 11 UTF-8, bit 3 on files)");
            assert_eq!(z.u16(c + 10), 0, "{name}: stored");
            let (crc, small_c, small_u) = (z.u32(c + 16), z.u32(c + 20), z.u32(c + 24));
            let extra_len = u64::from(z.u16(c + 30));
            assert_eq!((z.u16(c + 32), z.u16(c + 34), z.u16(c + 36)), (0, 0, 0), "{name}: comment, disk, internal attrs");
            assert_eq!(z.u32(c + 38), if dir { 0x10 } else { 0 }, "{name}: external attrs");
            let small_off = z.u32(c + 42);
            let zip64 = small_c == 0xFFFF_FFFF;
            assert_eq!(z.u16(c + 4), 45, "{name}: version made by");
            assert_eq!(z.u16(c + 6), if zip64 { 45 } else { 20 }, "{name}: version needed");
            let (size, offset) = if zip64 {
                assert_eq!((small_u, small_off), (0xFFFF_FFFF, 0xFFFF_FFFF), "{name}: all ZIP64 fields deferred");
                assert_eq!(extra_len, 28, "{name}: central extra length");
                let x = c + 46 + name_len;
                assert_eq!((z.u16(x), z.u16(x + 2)), (1, 24), "{name}: central ZIP64 extra header");
                assert_eq!(z.u64(x + 4), z.u64(x + 12), "{name}: ZIP64 sizes");
                (z.u64(x + 4), z.u64(x + 20))
            } else {
                assert_eq!(extra_len, 0, "{name}: no central extra");
                assert_eq!(small_c, small_u, "{name}: sizes");
                (u64::from(small_c), u64::from(small_off))
            };
            assert_eq!(offset, next_local, "{name}: entries are back to back");

            // The local header must agree with the central one.
            let l = offset;
            assert_eq!(z.u32(l), 0x0403_4b50, "{name}: local header signature");
            assert_eq!(z.u16(l + 4), z.u16(c + 6), "{name}: local version needed");
            assert_eq!(z.u16(l + 6), flags, "{name}: local flags");
            assert_eq!(z.u16(l + 8), 0, "{name}: local method");
            assert_eq!(z.bytes(l + 10, 4), z.bytes(c + 12, 4), "{name}: local time and date");
            let (time, date) = (z.u16(c + 12), z.u16(c + 14));
            assert!(time >> 11 < 24 && (time >> 5) & 0x3F < 60 && time & 0x1F < 30, "{name}: DOS time {time:#x}");
            assert!((1..=12).contains(&((date >> 5) & 0xF)) && (1..=31).contains(&(date & 0x1F)), "{name}: DOS date {date:#x}");
            assert_eq!(z.u32(l + 14), 0, "{name}: local CRC waits for the descriptor");
            let small = if zip64 { 0xFFFF_FFFF } else { size as u32 };
            assert_eq!((z.u32(l + 18), z.u32(l + 22)), (small, small), "{name}: local sizes");
            assert_eq!(u64::from(z.u16(l + 26)), name_len, "{name}: local name length");
            let local_extra = u64::from(z.u16(l + 28));
            assert_eq!(z.bytes(l + 30, name_len), name.as_bytes(), "{name}: local name");
            let mut p = l + 30 + name_len;
            if zip64 {
                assert_eq!(local_extra, 20, "{name}: local extra length");
                assert_eq!((z.u16(p), z.u16(p + 2)), (1, 16), "{name}: local ZIP64 extra header");
                assert_eq!((z.u64(p + 4), z.u64(p + 12)), (size, size), "{name}: local ZIP64 sizes");
            } else {
                assert_eq!(local_extra, 0, "{name}: no local extra");
            }
            p += local_extra;
            let data = z.bytes(p, size).to_vec();
            p += size;
            assert_eq!(crc32(0, &data), crc, "{name}: CRC");
            if dir {
                assert_eq!(size, 0, "{name}: a folder holds no data");
                out.push(Item { name, data: None, zip64 });
            } else {
                assert_eq!(z.u32(p), 0x0807_4b50, "{name}: descriptor signature");
                assert_eq!(z.u32(p + 4), crc, "{name}: descriptor CRC");
                if zip64 {
                    assert_eq!((z.u64(p + 8), z.u64(p + 16)), (size, size), "{name}: descriptor sizes");
                    p += 24;
                } else {
                    assert_eq!((u64::from(z.u32(p + 8)), u64::from(z.u32(p + 12))), (size, size), "{name}: descriptor sizes");
                    p += 16;
                }
                out.push(Item { name, data: Some(data), zip64 });
            }
            next_local = p;
            c += 46 + name_len + extra_len;
        }
        assert_eq!(next_local, cd_off, "the last entry ends where the central directory starts");
        assert_eq!(c, cd_end, "central directory size");
        assert!(has64 || out.iter().all(|i| !i.zip64), "a ZIP64 entry needs the ZIP64 end record");
        out
    }

    /// The archive holds exactly the `make_tree` tree, byte for byte, with
    /// no folder for the root itself. Returns the names written as ZIP64.
    fn assert_extracts_like(root: &Path, buf: &[u8]) -> Vec<String> {
        let entries = read_zip(buf);
        let mut names: Vec<&str> = entries.iter().map(|i| i.name.as_str()).collect();
        names.sort_unstable();
        let mut want = vec!["a.txt", "sub/", "sub/b.bin", "sub/empty/", UNI];
        want.sort_unstable();
        assert_eq!(names, want);
        for Item { name, data, .. } in &entries {
            match data {
                Some(d) => assert_eq!(&fs::read(root.join(name)).unwrap(), d, "{name}"),
                None => assert!(root.join(name).is_dir(), "{name}"),
            }
        }
        let mut zip64: Vec<String> = entries.into_iter().filter(|i| i.zip64).map(|i| i.name).collect();
        zip64.sort_unstable();
        zip64
    }

    #[test]
    fn the_reader_rejects_a_broken_archive() {
        let root = temp_dir("zip-broken");
        make_tree(&root);
        let (buf, _) = zip_of(&root, |_| {});
        assert_eq!(read_zip(&buf).len(), 5);
        let find = |sig: u32, name: &str| -> usize {
            let pat = sig.to_le_bytes();
            (0..buf.len() - 4)
                .find(|&i| {
                    buf[i..i + 4] == pat && {
                        let skip = if sig == 0x0201_4b50 { 46 } else { 30 };
                        buf.get(i + skip..i + skip + name.len()) == Some(name.as_bytes())
                    }
                })
                .expect("header")
        };
        let central = find(0x0201_4b50, "a.txt");
        let local = find(0x0403_4b50, "a.txt");
        let broken = |at: usize, bit: u8| {
            let mut bad = buf.clone();
            bad[at] ^= bit;
            std::panic::catch_unwind(|| read_zip(&bad)).is_err()
        };
        assert!(broken(central + 16, 1), "central CRC");
        assert!(broken(local + 30, 1), "local name");
        assert!(broken(central + 42, 1), "central offset");
        // Bit 11 of the flags is bit 3 of their high byte.
        assert!(broken(central + 9, 0x08), "UTF-8 flag");
        // a.txt holds 5 bytes, so its descriptor starts 5 bytes past the name.
        assert!(broken(local + 30 + 5 + 5 + 8, 1), "descriptor size");
        let mut longer = buf.clone();
        longer.push(0);
        assert!(std::panic::catch_unwind(|| read_zip(&longer)).is_err(), "a trailing byte");

        let (buf64, _) = zip_of(&root, |p| p.zip64_at = 1);
        assert_eq!(read_zip(&buf64).len(), 5);
        let e64 = buf64.len() - 22 - 20 - 56;
        assert_eq!(buf64[e64..e64 + 4], 0x0606_4b50u32.to_le_bytes());
        for (at, what) in [(e64 + 32, "ZIP64 entry count"), (e64 + 40, "ZIP64 central size"), (e64 + 48, "ZIP64 central offset")] {
            let mut bad = buf64.clone();
            bad[at] ^= 1;
            assert!(std::panic::catch_unwind(|| read_zip(&bad)).is_err(), "{what}");
        }
    }

    #[test]
    fn crc32_matches_the_check_value() {
        assert_eq!(crc32(0, b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(crc32(0, b"1234"), b"56789"), 0xCBF4_3926);
    }

    #[test]
    fn a_zip_extracts_to_the_same_tree() {
        let root = temp_dir("zip-tree");
        make_tree(&root);
        let (buf, len) = zip_of(&root, |_| {});
        assert_eq!(buf.len() as u64, len);
        assert!(assert_extracts_like(&root, &buf).is_empty(), "no ZIP64 in a small archive");
    }

    #[test]
    fn an_empty_folder_is_a_valid_zip() {
        let root = temp_dir("zip-empty");
        let (buf, len) = zip_of(&root, |_| {});
        assert_eq!(buf.len() as u64, len);
        assert!(read_zip(&buf).is_empty());
    }

    #[test]
    fn zip64_records_extract_too() {
        let root = temp_dir("zip-64");
        make_tree(&root);
        let (buf, len) = zip_of(&root, |p| p.zip64_at = 1);
        assert_eq!(buf.len() as u64, len);
        // The first entry, a file, sits at offset 0 but its size reaches 1;
        // every later one starts past offset 1.
        assert_eq!(assert_extracts_like(&root, &buf).len(), 5);
    }

    #[test]
    fn zip64_and_plain_entries_mix_in_one_archive() {
        let root = temp_dir("zip-mixed");
        make_tree(&root);
        // b.bin (100 KiB) crosses the threshold by its size, and sub/empty/,
        // written after it, by its offset; the entries before it do not.
        let (buf, len) = zip_of(&root, |p| p.zip64_at = 50 * 1024);
        assert_eq!(buf.len() as u64, len);
        assert_eq!(assert_extracts_like(&root, &buf), ["sub/b.bin", "sub/empty/"]);
    }

    #[test]
    fn a_file_that_changes_size_cuts_the_stream() {
        let root = temp_dir("zip-grow");
        make_tree(&root);
        let Some(Planned::Zip(p)) = plan(&root) else { panic!() };
        let mut f = fs::OpenOptions::new().append(true).open(root.join("a.txt")).unwrap();
        f.write_all(b" more").unwrap();
        drop(f);
        assert!(!p.write(&mut Vec::new(), &mut || true));
    }

    #[test]
    fn keep_going_false_stops_the_write() {
        let root = temp_dir("zip-stop");
        make_tree(&root);
        let Some(Planned::Zip(p)) = plan(&root) else { panic!() };
        let mut buf = Vec::new();
        let mut calls = 0;
        assert!(!p.write(&mut buf, &mut || {
            calls += 1;
            calls < 4
        }));
        assert!((buf.len() as u64) < p.len());
    }

    #[test]
    fn links_inside_are_skipped() {
        let root = temp_dir("zip-link");
        make_tree(&root);
        let link = root.join("sub").join("loop");
        let made = std::os::windows::fs::symlink_dir(&root, &link).is_ok()
            || std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(&root)
                .creation_flags(CREATE_NO_WINDOW.0)
                .output()
                .is_ok_and(|o| o.status.success());
        if !made || !link.exists() {
            return;
        }
        let Some(Planned::Zip(p)) = plan(&root) else { panic!() };
        assert!(p.entries.iter().all(|e| !e.rel.contains("loop")));
        assert!(p.entries.iter().any(|e| e.rel == "sub/b.bin"));
        let _ = fs::remove_dir(&link);
    }

    #[test]
    fn too_many_files_is_reported() {
        let root = temp_dir("zip-many");
        for n in 0..3 {
            fs::write(root.join(format!("{n}.txt")), "x").unwrap();
        }
        assert!(matches!(plan_with_cap(&root, 2), Some(Planned::TooMany)));
        assert!(matches!(plan_with_cap(&root, 3), Some(Planned::Zip(_))));
    }

    #[test]
    fn a_file_or_missing_path_is_not_planned() {
        let root = temp_dir("zip-none");
        let file = root.join("f.txt");
        fs::write(&file, "x").unwrap();
        assert!(plan(&file).is_none());
        assert!(plan(&root.join("missing")).is_none());
    }
}
