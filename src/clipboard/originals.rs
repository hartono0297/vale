//! `clipboard-images`: one DPAPI-sealed file per image card beside
//! `clipboard-history.bin`, holding its PNG-packed original DIB (see `pack`).
//! Files are written once, kept within `DISK_BUDGET` (pinned first, then
//! newest), removed with their card or when persistence is off, and read back
//! on demand. Any I/O or format failure falls back to the card's thumbnail.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::w;

use super::pack;
use super::store::{Clip, ClipImage, History, MAX_IMAGE_BYTES, Original, Packed, PngLayout};
use crate::dpapi;

/// Maximum total size on disk of all sealed original files combined.
pub const DISK_BUDGET: u64 = 20 * 1024 * 1024;

const MAGIC: &[u8; 4] = b"VCIO";
const VERSION: u16 = 1;

/// `clipboard-images` beside the history file `history`.
pub fn dir_for(history: &Path) -> PathBuf {
    history.with_file_name("clipboard-images")
}

/// Where `img`'s original is kept in `dir`: "{width}x{height}-{fingerprint:016x}.bin".
pub fn file(dir: &Path, img: &ClipImage) -> PathBuf {
    dir.join(file_name(img))
}

fn file_name(img: &ClipImage) -> OsString {
    OsString::from(format!(
        "{}x{}-{:016x}.bin",
        img.width, img.height, img.fingerprint
    ))
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.u32()? as usize;
        if n > MAX_IMAGE_BYTES {
            return None;
        }
        Some(self.take(n)?.to_vec())
    }
}

fn encode(packed: &Packed) -> Option<Vec<u8>> {
    if packed.raw_len > MAX_IMAGE_BYTES {
        return None;
    }
    let raw_len = u32::try_from(packed.raw_len).ok()?;
    let head_len = u32::try_from(packed.head.len()).ok()?;
    let tail_len = u32::try_from(packed.tail.len()).ok()?;
    let png_len = u32::try_from(packed.png.len()).ok()?;
    let mut out = Vec::with_capacity(
        4 + 2 + 1 + 4 + 4 + 4 + 12 + packed.head.len() + packed.tail.len() + packed.png.len(),
    );
    out.extend(MAGIC);
    out.extend(VERSION.to_le_bytes());
    match packed.layout {
        PngLayout::Bgra { w, h } => {
            out.push(0);
            out.extend(w.to_le_bytes());
            out.extend(h.to_le_bytes());
        }
        PngLayout::Gray { stride, h } => {
            out.push(1);
            out.extend(stride.to_le_bytes());
            out.extend(h.to_le_bytes());
        }
    }
    out.extend(raw_len.to_le_bytes());
    out.extend(head_len.to_le_bytes());
    out.extend(&packed.head);
    out.extend(tail_len.to_le_bytes());
    out.extend(&packed.tail);
    out.extend(png_len.to_le_bytes());
    out.extend(&packed.png);
    Some(out)
}

fn decode(plain: &[u8]) -> Option<Packed> {
    let mut r = Reader { b: plain, i: 0 };
    if r.take(4)? != MAGIC || r.u16()? != VERSION {
        return None;
    }
    let layout = match r.u8()? {
        0 => PngLayout::Bgra {
            w: r.u32()?,
            h: r.u32()?,
        },
        1 => PngLayout::Gray {
            stride: r.u32()?,
            h: r.u32()?,
        },
        _ => return None,
    };
    let raw_len = r.u32()? as usize;
    if raw_len > MAX_IMAGE_BYTES {
        return None;
    }
    let head = r.bytes()?;
    let tail = r.bytes()?;
    let png = r.bytes()?;
    (r.i == plain.len()).then_some(Packed {
        head,
        png,
        tail,
        raw_len,
        layout,
    })
}

fn seal(packed: &Packed) -> Option<Vec<u8>> {
    let mut plain = encode(packed)?;
    let sealed = dpapi::protect(&plain, w!("Vale clipboard image")).ok();
    dpapi::wipe(&mut plain);
    sealed
}

fn write_sealed(dir: &Path, path: &Path, sealed: &[u8]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = path.with_extension("bin.tmp");
    if let Err(e) = std::fs::write(&tmp, sealed).and_then(|()| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

struct Com {
    joined: bool,
}

impl Com {
    fn join() -> Self {
        let joined = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        Self { joined }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.joined {
            unsafe { CoUninitialize() };
        }
    }
}

/// The original sealed in `path`; `None` when missing, not ours or damaged.
pub fn read(path: &Path) -> Option<Packed> {
    let sealed = std::fs::read(path).ok()?;
    let mut plain = dpapi::unprotect(&sealed).ok()?;
    let packed = decode(&plain);
    dpapi::wipe(&mut plain);
    packed
}

/// `dir` follows `items`: files without a card go, originals not yet there are written.
pub fn sync(dir: &Path, items: &[Clip]) {
    sync_within(dir, items, DISK_BUDGET);
}

fn sync_within(dir: &Path, items: &[Clip], budget: u64) {
    sweep(dir, items);
    let mut images: Vec<&Clip> = items.iter().filter(|c| c.image().is_some()).collect();
    // Pinned cards first, otherwise newest first (`items` is newest first).
    images.sort_by_key(|c| !c.pinned);

    let mut used = 0u64;
    let mut seen = HashSet::new();
    let mut com: Option<Com> = None;

    for clip in images {
        let Some(img) = clip.image() else {
            continue;
        };
        let name = file_name(img);
        if !seen.insert(name.clone()) {
            continue;
        }
        let path = dir.join(&name);

        if let Ok(meta) = std::fs::metadata(&path)
            && meta.is_file()
        {
            let cost = meta.len();
            if used.saturating_add(cost) > budget {
                let _ = std::fs::remove_file(&path);
            } else {
                used += cost;
            }
            continue;
        }

        let sealed = match &img.full {
            None => continue,
            Some(Original::Packed(p)) => seal(p),
            Some(Original::Raw(raw)) => {
                com.get_or_insert_with(Com::join);
                pack::pack(raw).as_ref().and_then(seal)
            }
        };
        let Some(sealed) = sealed else {
            continue;
        };
        let cost = sealed.len() as u64;
        if used.saturating_add(cost) > budget {
            continue;
        }
        if write_sealed(dir, &path, &sealed).is_ok() {
            used += cost;
        }
    }
}

/// Files in `dir` that belong to no image of `items` go.
pub fn sweep(dir: &Path, items: &[Clip]) {
    let keep: HashSet<OsString> = items
        .iter()
        .filter_map(Clip::image)
        .map(file_name)
        .collect();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if !keep.contains(&entry.file_name()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub fn remove_all(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

/// Card `id` gets its original back in memory from `dir` when it has none. True when it did.
pub fn bring_back(history: &mut History, id: u64, dir: &Path) -> bool {
    let Some(img) = history.get(id).and_then(Clip::image) else {
        return false;
    };
    if img.has_original() {
        return false;
    }
    let path = file(dir, img);
    let Some(packed) = read(&path) else {
        return false;
    };
    history.set_saved(id, packed)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use windows::core::w;

    use super::*;
    use crate::clipboard::image::{self, tests::dib24};
    use crate::clipboard::pack;
    use crate::clipboard::store::{ClipSnapshot, History, MAX_IMAGE_BYTES, ingest};
    use crate::dpapi;

    /// A fresh folder under target/, never %APPDATA%.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join(format!("clip-originals-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn dib_snap(dib: Vec<u8>) -> ClipSnapshot {
        ClipSnapshot {
            dib: Some(dib),
            only_bitmaps: true,
            ..ClipSnapshot::default()
        }
    }

    /// A 24 bpp DIB with incompressible pixel noise so its PNG is large.
    fn noisy_dib24(w: u32, h: u32) -> Vec<u8> {
        let mut dib = dib24(w, h);
        for (i, b) in dib[40..].iter_mut().enumerate() {
            *b = (i.wrapping_mul(2654435761) >> 11) as u8;
        }
        dib
    }

    fn file_names(dir: &Path) -> BTreeSet<String> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return BTreeSet::new();
        };
        entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn name_of(dir: &Path, img: &ClipImage) -> String {
        file(dir, img)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn clip_originals_round_trip() {
        let dir = temp_dir("round-trip");
        let mut h = History::new(50);

        let raw_packed_dib = dib24(48, 32);
        ingest(&mut h, dib_snap(raw_packed_dib.clone()), 1);
        let id_packed = h.items()[0].id;

        // A 32 bpp DIB too, so both PngLayout::Bgra and PngLayout::Gray round-trip.
        let thumb = h.items()[0].image().unwrap().thumb.clone();
        let raw_32_dib = image::dib_from_thumb(&thumb);
        ingest(&mut h, dib_snap(raw_32_dib.clone()), 2);
        let id_raw = h.items()[0].id;

        // Pack the older card while keeping the newest raw.
        {
            let _com = Com::join();
            let jobs = h.pack_jobs();
            assert_eq!(jobs.len(), 1);
            assert_eq!(jobs[0].id, id_packed);
            let packed = pack::pack(&jobs[0].raw).expect("pack");
            assert!(h.set_packed(jobs[0].id, jobs[0].fingerprint, Some(Arc::new(packed))));
        }
        assert!(h.get(id_packed).unwrap().image().unwrap().packed().is_some());
        assert!(h.get(id_raw).unwrap().image().unwrap().raw().is_some());

        // sync joins COM itself for the raw card.
        sync(&dir, h.items());

        let _com = Com::join();
        for (id, expected) in [(id_packed, &raw_packed_dib), (id_raw, &raw_32_dib)] {
            let img = h.get(id).unwrap().image().unwrap();
            let path = file(&dir, img);
            let sealed = std::fs::read(&path).expect("original file written");
            assert!(
                !sealed.windows(4).any(|w| w == b"\x89PNG"),
                "original stored unsealed"
            );
            let loaded = read(&path).expect("reads back");
            assert_eq!(pack::unpack(&loaded).as_deref(), Some(expected.as_slice()));
        }

        let names = file_names(&dir);
        assert_eq!(names.len(), 2);
        assert!(!names.iter().any(|n| n.ends_with(".tmp")));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_originals_are_written_once() {
        let dir = temp_dir("written-once");
        let mut h = History::new(50);
        ingest(&mut h, dib_snap(dib24(32, 20)), 1);
        let id_a = h.items()[0].id;
        ingest(&mut h, dib_snap(dib24(40, 20)), 2);
        let id_b = h.items()[0].id;

        sync(&dir, h.items());
        let path_a = file(&dir, h.get(id_a).unwrap().image().unwrap());
        let path_b = file(&dir, h.get(id_b).unwrap().image().unwrap());
        let bytes_a = std::fs::read(&path_a).unwrap();
        let bytes_b = std::fs::read(&path_b).unwrap();

        h.forget_original(id_a);
        assert!(!h.get(id_a).unwrap().image().unwrap().has_original());

        sync(&dir, h.items());
        assert_eq!(std::fs::read(&path_a).unwrap(), bytes_a);
        assert_eq!(std::fs::read(&path_b).unwrap(), bytes_b);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_originals_go_with_their_card() {
        let dir = temp_dir("go-with-card");
        let mut h = History::new(50);
        ingest(&mut h, dib_snap(dib24(30, 20)), 1);
        let id_a = h.items()[0].id;
        ingest(&mut h, dib_snap(dib24(34, 20)), 2);
        let id_b = h.items()[0].id;
        ingest(&mut h, dib_snap(dib24(38, 20)), 3);
        let id_c = h.items()[0].id;

        let name_a = name_of(&dir, h.get(id_a).unwrap().image().unwrap());
        let name_b = name_of(&dir, h.get(id_b).unwrap().image().unwrap());
        let name_c = name_of(&dir, h.get(id_c).unwrap().image().unwrap());

        sync(&dir, h.items());
        assert_eq!(
            file_names(&dir),
            BTreeSet::from([name_a.clone(), name_b.clone(), name_c.clone()])
        );

        assert!(h.delete(id_b));
        sync(&dir, h.items());
        assert_eq!(
            file_names(&dir),
            BTreeSet::from([name_a.clone(), name_c.clone()])
        );

        assert!(h.set_pinned(id_a, true));
        assert!(h.clear_unpinned());
        sync(&dir, h.items());
        assert_eq!(file_names(&dir), BTreeSet::from([name_a]));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_originals_stay_within_the_limit() {
        let dir_all = temp_dir("limit-all");
        let dir_abd = temp_dir("limit-abd");
        let mut h = History::new(50);

        // Oldest to newest: A (pinned), B, C (far larger), D.
        ingest(&mut h, dib_snap(dib24(32, 20)), 1);
        let id_a = h.items()[0].id;
        h.set_pinned(id_a, true);
        ingest(&mut h, dib_snap(dib24(36, 20)), 2);
        let id_b = h.items()[0].id;
        ingest(&mut h, dib_snap(noisy_dib24(128, 128)), 3);
        let id_c = h.items()[0].id;
        ingest(&mut h, dib_snap(dib24(40, 20)), 4);
        let id_d = h.items()[0].id;

        // Measure each card's sealed file length.
        sync_within(&dir_all, h.items(), DISK_BUDGET);
        let size = |id: u64| {
            let img = h.get(id).unwrap().image().unwrap();
            std::fs::metadata(file(&dir_all, img)).unwrap().len()
        };
        let (sa, sb, sc, sd) = (size(id_a), size(id_b), size(id_c), size(id_d));
        assert!(sc > sa + sb + sd, "C must be far larger than A + B + D");

        let name = |id: u64| name_of(&dir_abd, h.get(id).unwrap().image().unwrap());
        let (na, nb, nd) = (name(id_a), name(id_b), name(id_d));

        // Budget fits A + B + D, not C: A, B and D are kept, C is not.
        let budget_abd = sa + sb + sd;
        sync_within(&dir_abd, h.items(), budget_abd);
        assert_eq!(
            file_names(&dir_abd),
            BTreeSet::from([na.clone(), nb.clone(), nd.clone()])
        );
        // An existing file over budget is removed too.
        sync_within(&dir_all, h.items(), budget_abd);
        assert_eq!(
            file_names(&dir_all),
            BTreeSet::from([na.clone(), nb, nd.clone()])
        );

        // Budget fits only two small ones: A (pinned) and D (newest).
        let budget_two = sa + sd;
        assert!(budget_two < budget_abd);
        sync_within(&dir_abd, h.items(), budget_two);
        assert_eq!(file_names(&dir_abd), BTreeSet::from([na, nd]));

        let _ = std::fs::remove_dir_all(&dir_all);
        let _ = std::fs::remove_dir_all(&dir_abd);
    }

    #[test]
    fn clip_originals_damage_is_none() {
        let dir = temp_dir("damage");
        assert!(read(&dir.join("missing.bin")).is_none());

        let path = dir.join("bad.bin");
        std::fs::write(&path, b"garbage").unwrap();
        assert!(read(&path).is_none());

        // Build a valid plaintext so we can damage it before sealing.
        let packed = {
            let _com = Com::join();
            pack::pack(&dib24(16, 12)).expect("pack")
        };
        let valid = encode(&packed).expect("encode");

        // Sealed, but truncated plaintext.
        let truncated = dpapi::protect(&valid[..valid.len() - 5], w!("t")).unwrap();
        std::fs::write(&path, truncated).unwrap();
        assert!(read(&path).is_none());

        // Sealed, with raw_len > MAX_IMAGE_BYTES (offset 15..19 in VCIO v1).
        let mut huge = valid.clone();
        huge[15..19].copy_from_slice(&((MAX_IMAGE_BYTES as u32) + 1).to_le_bytes());
        let sealed_huge = dpapi::protect(&huge, w!("t")).unwrap();
        std::fs::write(&path, sealed_huge).unwrap();
        assert!(read(&path).is_none());

        // Sealed, with trailing bytes.
        let mut extra = valid;
        extra.push(0);
        let sealed_extra = dpapi::protect(&extra, w!("t")).unwrap();
        std::fs::write(&path, sealed_extra).unwrap();
        assert!(read(&path).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_originals_bring_back() {
        let dir = temp_dir("bring-back");
        let mut h = History::new(50);

        ingest(
            &mut h,
            ClipSnapshot {
                text: Some("hello".into()),
                ..ClipSnapshot::default()
            },
            1,
        );
        let id_text = h.items()[0].id;

        ingest(&mut h, dib_snap(dib24(24, 16)), 2);
        let id_missing = h.items()[0].id;
        ingest(&mut h, dib_snap(dib24(32, 16)), 3);
        let id_saved = h.items()[0].id;
        ingest(&mut h, dib_snap(dib24(40, 16)), 4);
        let id_has_orig = h.items()[0].id;

        sync(&dir, h.items());

        let missing_path = file(&dir, h.get(id_missing).unwrap().image().unwrap());
        std::fs::remove_file(&missing_path).unwrap();
        h.forget_original(id_missing);
        h.forget_original(id_saved);

        assert!(bring_back(&mut h, id_saved, &dir));
        assert!(h.get(id_saved).unwrap().image().unwrap().packed().is_some());

        // Already has an original now.
        assert!(!bring_back(&mut h, id_saved, &dir));
        // Text card, unknown id, card with raw original, missing file.
        assert!(!bring_back(&mut h, id_text, &dir));
        assert!(!bring_back(&mut h, 99_999, &dir));
        assert!(!bring_back(&mut h, id_has_orig, &dir));
        assert!(!bring_back(&mut h, id_missing, &dir));
        assert!(!h.get(id_missing).unwrap().image().unwrap().has_original());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
