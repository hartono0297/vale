//! `clipboard-images`: one DPAPI-sealed file per image card beside
//! `clipboard-history.bin`, holding its PNG-packed original DIB (see `pack`).
//! Files are written once, kept within `DISK_BUDGET` (pinned first, then
//! newest), removed with their card or when persistence is off, and read back
//! on demand. Any I/O or format failure falls back to the card's thumbnail.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::w;

use super::pack;
use super::store::{Clip, ClipImage, History, MAX_IMAGE_BYTES, Original, Packed, PngLayout};
use crate::dpapi;

/// Maximum total size on disk of all sealed original files combined.
pub const DISK_BUDGET: u64 = 20 * 1024 * 1024;

const MAGIC: &[u8; 4] = b"VCIO";
const VERSION: u16 = 1;

/// Remembered costs of originals that did not fit the budget (or `u64::MAX`
/// when not packable), keyed by their full file path so later saves skip them
/// without packing until room is made or the card is swept.
static COSTS: LazyLock<Mutex<HashMap<PathBuf, u64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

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
        0 => {
            let (w, h) = (r.u32()?, r.u32()?);
            if w == 0 || h == 0 {
                return None;
            }
            PngLayout::Bgra { w, h }
        }
        1 => {
            let (stride, h) = (r.u32()?, r.u32()?);
            if stride == 0 || h == 0 {
                return None;
            }
            PngLayout::Gray { stride, h }
        }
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

fn seal_plain(mut plain: Vec<u8>) -> Option<Vec<u8>> {
    let sealed = dpapi::protect(&plain, w!("Vale clipboard image")).ok();
    dpapi::wipe(&mut plain);
    sealed
}

fn known_cost(path: &Path) -> Option<u64> {
    COSTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(path)
        .copied()
}

fn write_sealed(dir: &Path, path: &Path, sealed: &[u8]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = path.with_extension("bin.tmp");
    let res = (|| -> io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(sealed)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = res {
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
    read_within(path, DISK_BUDGET)
}

fn read_within(path: &Path, limit: u64) -> Option<Packed> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let sealed = std::fs::read(path).ok()?;
    let mut plain = dpapi::unprotect(&sealed).ok()?;
    let packed = decode(&plain);
    dpapi::wipe(&mut plain);
    packed
}

/// What a save will change in `clipboard-images`: files removed first, then
/// sealed originals written, plus costs remembered for originals that did not fit.
pub(super) struct Plan {
    remove: Vec<PathBuf>,
    write: Vec<(PathBuf, Vec<u8>)>,
    remember: Vec<(PathBuf, u64)>,
}

impl Plan {
    pub(super) fn is_empty(&self) -> bool {
        self.remove.is_empty() && self.write.is_empty() && self.remember.is_empty()
    }
}

/// `dir` follows `items`: files without a card go, originals not yet there are written.
#[cfg(test)]
pub fn sync(dir: &Path, items: &[Clip]) {
    sync_within(dir, items, DISK_BUDGET);
}

#[cfg(test)]
fn sync_within(dir: &Path, items: &[Clip], budget: u64) {
    sweep(dir, items);
    if let Some(p) = plan(dir, items, budget, || true) {
        apply(dir, p);
    }
}

/// Works out which files stay, go and come without mutating disk; stops and
/// returns `None` when `still_current` turns false between cards.
pub(super) fn plan(
    dir: &Path,
    items: &[Clip],
    budget: u64,
    still_current: impl Fn() -> bool,
) -> Option<Plan> {
    plan_with(dir, items, budget, still_current, |_| {})
}

fn plan_with(
    dir: &Path,
    items: &[Clip],
    budget: u64,
    still_current: impl Fn() -> bool,
    mut on_work: impl FnMut(&Path),
) -> Option<Plan> {
    let mut images: Vec<&Clip> = items.iter().filter(|c| c.image().is_some()).collect();
    // Pinned cards first, otherwise newest first (`items` is newest first).
    images.sort_by_key(|c| !c.pinned);

    let mut used = 0u64;
    let mut seen = HashSet::new();
    let mut com: Option<Com> = None;
    let mut out = Plan {
        remove: Vec::new(),
        write: Vec::new(),
        remember: Vec::new(),
    };

    for clip in images {
        if !still_current() {
            return None;
        }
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
                out.remove.push(path);
            } else {
                used += cost;
            }
            continue;
        }

        let Some(full) = &img.full else {
            continue;
        };
        if let Some(known) = known_cost(&path) {
            let blocked = match known {
                u64::MAX => matches!(full, Original::Raw(_)),
                cost => used.saturating_add(cost) > budget,
            };
            if blocked {
                continue;
            }
        }

        let sealed = match full {
            Original::Packed(p) => {
                if used.saturating_add(p.bytes() as u64) > budget {
                    continue;
                }
                on_work(&path);
                let Some(plain) = encode(p) else {
                    continue;
                };
                let Some(sealed) = seal_plain(plain) else {
                    continue;
                };
                sealed
            }
            Original::Raw(raw) => {
                on_work(&path);
                com.get_or_insert_with(Com::join);
                let Some(packed) = pack::pack(raw) else {
                    out.remember.push((path, u64::MAX));
                    continue;
                };
                let lower = packed.bytes() as u64;
                if used.saturating_add(lower) > budget {
                    out.remember.push((path, lower));
                    continue;
                }
                let Some(plain) = encode(&packed) else {
                    out.remember.push((path, u64::MAX));
                    continue;
                };
                let Some(sealed) = seal_plain(plain) else {
                    continue;
                };
                sealed
            }
        };

        let cost = sealed.len() as u64;
        if used.saturating_add(cost) > budget {
            out.remember.push((path, cost));
            continue;
        }
        used += cost;
        out.write.push((path, sealed));
    }

    Some(out)
}

/// Removes displaced files first, then writes new sealed files and updates remembered costs.
pub(super) fn apply(dir: &Path, plan: Plan) {
    apply_with(dir, plan, write_sealed);
}

fn apply_with(
    dir: &Path,
    plan: Plan,
    mut write: impl FnMut(&Path, &Path, &[u8]) -> io::Result<()>,
) {
    for path in plan.remove {
        let _ = std::fs::remove_file(&path);
    }
    let mut written = Vec::new();
    for (path, sealed) in plan.write {
        if write(dir, &path, &sealed).is_ok() {
            written.push(path);
        }
    }
    if !written.is_empty() || !plan.remember.is_empty() {
        let mut costs = COSTS.lock().unwrap_or_else(|e| e.into_inner());
        for path in written {
            costs.remove(&path);
        }
        for (path, cost) in plan.remember {
            costs.insert(path, cost);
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
    {
        let mut costs = COSTS.lock().unwrap_or_else(|e| e.into_inner());
        costs.retain(|path, _| {
            path.parent() != Some(dir) || path.file_name().is_some_and(|n| keep.contains(n))
        });
    }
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
    {
        let mut costs = COSTS.lock().unwrap_or_else(|e| e.into_inner());
        costs.retain(|path, _| path.parent() != Some(dir));
    }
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
        let mut extra = valid.clone();
        extra.push(0);
        let sealed_extra = dpapi::protect(&extra, w!("t")).unwrap();
        std::fs::write(&path, sealed_extra).unwrap();
        assert!(read(&path).is_none());

        // Sealed, with a zero layout dimension (width/stride or height).
        for range in [7..11, 11..15] {
            let mut zero = valid.clone();
            zero[range].copy_from_slice(&0u32.to_le_bytes());
            let sealed_zero = dpapi::protect(&zero, w!("t")).unwrap();
            std::fs::write(&path, sealed_zero).unwrap();
            assert!(read(&path).is_none());
        }

        // A valid sealed file is refused when its length passes the limit, accepted at the limit.
        let valid_path = dir.join("valid.bin");
        let sealed_valid = dpapi::protect(&valid, w!("Vale clipboard image")).unwrap();
        std::fs::write(&valid_path, &sealed_valid).unwrap();
        let len = sealed_valid.len() as u64;
        assert!(read_within(&valid_path, len - 1).is_none());
        assert_eq!(read_within(&valid_path, len), Some(packed));

        // File larger than DISK_BUDGET is refused before reading.
        let big = dir.join("too-big.bin");
        std::fs::File::create(&big)
            .unwrap()
            .set_len(DISK_BUDGET + 1)
            .unwrap();
        assert!(read(&big).is_none());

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

    #[test]
    fn clip_originals_skips_unfitting_until_room() {
        let dir_measure = temp_dir("skip-measure");
        let dir = temp_dir("skip-main");
        let mut h = History::new(50);

        // A (pinned, small), B (raw noisy, fits alone), C (packed, bytes > remaining).
        ingest(&mut h, dib_snap(dib24(32, 20)), 1);
        let id_a = h.items()[0].id;
        h.set_pinned(id_a, true);

        ingest(&mut h, dib_snap(noisy_dib24(64, 64)), 2);
        let id_c = h.items()[0].id;

        ingest(&mut h, dib_snap(noisy_dib24(60, 60)), 3);
        let id_b = h.items()[0].id;

        // Pack C so it is Original::Packed while B stays Original::Raw.
        {
            let _com = Com::join();
            let jobs = h.pack_jobs();
            for job in jobs {
                if job.id == id_c {
                    let packed = pack::pack(&job.raw).expect("pack C");
                    assert!(h.set_packed(job.id, job.fingerprint, Some(Arc::new(packed))));
                }
            }
        }
        assert!(h.get(id_c).unwrap().image().unwrap().packed().is_some());
        assert!(h.get(id_b).unwrap().image().unwrap().raw().is_some());

        // Add an unpackable raw image card D (corrupt raw bytes).
        let mut bad_clip = h.get(id_b).unwrap().clone();
        bad_clip.id = 999;
        if let crate::clipboard::store::ClipData::Image(img) = &mut bad_clip.data {
            img.fingerprint ^= 0xDEAD_BEEF;
            img.full = Some(Original::Raw(Arc::new(b"not a dib".to_vec())));
        }

        // Measure A and B sealed sizes.
        sync_within(&dir_measure, h.items(), DISK_BUDGET);
        let sa = std::fs::metadata(file(&dir_measure, h.get(id_a).unwrap().image().unwrap()))
            .unwrap()
            .len();
        let sb = std::fs::metadata(file(&dir_measure, h.get(id_b).unwrap().image().unwrap()))
            .unwrap()
            .len();
        let path_a = file(&dir, h.get(id_a).unwrap().image().unwrap());
        let path_b = file(&dir, h.get(id_b).unwrap().image().unwrap());
        let path_c = file(&dir, h.get(id_c).unwrap().image().unwrap());
        let path_d = file(&dir, bad_clip.image().unwrap());

        // Budget fits B alone (+ margin), not A + B, and C's packed bytes > budget - sa.
        let budget = sb + 64;
        assert!(sa + sb > budget);
        let c_packed_bytes = h.get(id_c).unwrap().image().unwrap().packed().unwrap().bytes() as u64;
        assert!(sa + c_packed_bytes > budget);

        let mut items = h.items().to_vec();
        items.push(bad_clip.clone());

        // First sync: A written, B packed once and remembered, C skipped before sealing, D fails pack once.
        let mut worked = Vec::new();
        sweep(&dir, &items);
        let p1 = plan_with(&dir, &items, budget, || true, |p| worked.push(p.to_path_buf()))
            .expect("plan 1");
        apply(&dir, p1);
        assert!(path_a.exists());
        assert!(!path_b.exists());
        assert!(!path_c.exists());
        assert!(!path_d.exists());
        assert!(worked.contains(&path_a));
        assert!(worked.contains(&path_b));
        assert!(!worked.contains(&path_c), "Packed card skipped before sealing");
        assert!(worked.contains(&path_d));

        // Second sync: nothing is packed or sealed again.
        worked.clear();
        sweep(&dir, &items);
        let p2 = plan_with(&dir, &items, budget, || true, |p| worked.push(p.to_path_buf()))
            .expect("plan 2");
        apply(&dir, p2);
        assert!(worked.is_empty(), "repeated work: {worked:?}");
        assert!(path_a.exists());
        assert!(!path_b.exists());

        // Delete A (pinned): room opens up, B is now written, D stays skipped.
        items.retain(|c| c.id != id_a);
        worked.clear();
        sweep(&dir, &items);
        let p3 = plan_with(&dir, &items, budget, || true, |p| worked.push(p.to_path_buf()))
            .expect("plan 3");
        apply(&dir, p3);
        assert!(!path_a.exists());
        assert!(path_b.exists());
        assert!(worked.contains(&path_b));
        assert!(!worked.contains(&path_d), "unpackable card stays skipped");

        // Deleting all cards forgets remembered entries for this dir.
        sweep(&dir, &[]);
        {
            let costs = COSTS.lock().unwrap_or_else(|e| e.into_inner());
            assert!(
                !costs.keys().any(|k| k.parent() == Some(dir.as_path())),
                "stale cost entries left after sweep"
            );
        }

        let _ = std::fs::remove_dir_all(&dir_measure);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_originals_removes_displaced_before_writing() {
        let dir = temp_dir("remove-before-write");
        let mut h = History::new(50);

        let dib_a = noisy_dib24(60, 60);
        ingest(&mut h, dib_snap(dib_a.clone()), 1);
        let id_a = h.items()[0].id;
        sync_within(&dir, h.items(), DISK_BUDGET);
        let path_a = file(&dir, h.get(id_a).unwrap().image().unwrap());
        let sa = std::fs::metadata(&path_a).unwrap().len();
        assert!(path_a.exists());

        // Newer card B (different fingerprint, same order of size) displaces A.
        let mut dib_b = dib_a;
        dib_b[40] ^= 0x55;
        ingest(&mut h, dib_snap(dib_b), 2);
        let id_b = h.items()[0].id;
        let path_b = file(&dir, h.get(id_b).unwrap().image().unwrap());

        let budget = sa + 128;
        let p = plan(&dir, h.items(), budget, || true).expect("plan");
        assert_eq!(p.remove, vec![path_a.clone()]);
        assert_eq!(p.write.len(), 1);
        assert_eq!(p.write[0].0, path_b);
        // Planning alone has not touched disk.
        assert!(path_a.exists());
        assert!(!path_b.exists());

        let mut checked = false;
        apply_with(&dir, p, |d, path, sealed| {
            checked = true;
            assert!(!path_a.exists(), "displaced file still present during write");
            let on_disk: u64 = std::fs::read_dir(d)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| e.metadata().ok().map(|m| m.len()))
                .sum();
            assert!(
                on_disk + sealed.len() as u64 <= budget,
                "disk total {on_disk} + {} exceeds budget {budget}",
                sealed.len()
            );
            write_sealed(d, path, sealed)
        });
        assert!(checked);
        assert!(!path_a.exists());
        assert!(path_b.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_originals_packed_overrides_remembered_unpackable() {
        let dir = temp_dir("packed-overrides-max");
        let mut h = History::new(50);
        let raw = dib24(40, 24);
        ingest(&mut h, dib_snap(raw.clone()), 1);

        let packed = {
            let _com = Com::join();
            pack::pack(&raw).expect("pack")
        };

        // First make the card's Raw original fail to pack so u64::MAX is remembered.
        let mut items = h.items().to_vec();
        let path = file(&dir, items[0].image().unwrap());
        if let crate::clipboard::store::ClipData::Image(img) = &mut items[0].data {
            img.full = Some(Original::Raw(Arc::new(b"not a dib".to_vec())));
        }
        sync_within(&dir, &items, DISK_BUDGET);
        assert!(!path.exists());
        assert_eq!(known_cost(&path), Some(u64::MAX));

        // Still Raw: stays blocked without re-packing.
        let mut worked = Vec::new();
        let p = plan_with(&dir, &items, DISK_BUDGET, || true, |p| {
            worked.push(p.to_path_buf());
        })
        .expect("plan raw");
        apply(&dir, p);
        assert!(worked.is_empty());
        assert!(!path.exists());

        // Background packer supplies a Packed original: u64::MAX must not block it.
        if let crate::clipboard::store::ClipData::Image(img) = &mut items[0].data {
            img.full = Some(Original::Packed(Arc::new(packed.clone())));
        }
        sync_within(&dir, &items, DISK_BUDGET);
        assert!(path.exists());
        assert_eq!(read(&path), Some(packed));
        assert_eq!(known_cost(&path), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_originals_oversized_foreign_file_does_not_block_real_original() {
        let dir = temp_dir("foreign-oversized");
        let mut h = History::new(50);
        ingest(&mut h, dib_snap(dib24(32, 20)), 1);
        let img = h.items()[0].image().unwrap();
        let path = file(&dir, img);

        // Place a foreign oversized file at the card's path (over budget).
        let budget = 4096;
        std::fs::write(&path, vec![0xAAu8; (budget + 100) as usize]).unwrap();

        // First sync removes the oversized file without remembering its bogus length.
        sync_within(&dir, h.items(), budget);
        assert!(!path.exists());
        assert_eq!(known_cost(&path), None);

        // Next sync writes the real original, which fits comfortably in the budget.
        sync_within(&dir, h.items(), budget);
        assert!(path.exists());
        assert!(read(&path).is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
