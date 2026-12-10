//! Rules and picture loading for right-click Clipboard card previews.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use crate::i18n::{self, Lang};
use crate::shelf::{self, ShelfKind};
use crate::shelf_thumb::{self, PREVIEW_SIDE};

use super::image::Thumb;
use super::kinds::ClipKind;
use super::originals;
use super::pack;
use super::store::{Clip, ClipData, Original, Packed};

/// The long side of the picture kept for the enlarged view, in pixels.
pub const FULL_SIDE: u32 = 4096;

#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    /// At most `PREVIEW_SIDE`: the whole picture, fitted.
    pub fit: Arc<Thumb>,
    /// At most `FULL_SIDE`, only when that is more than `fit`.
    pub full: Option<Arc<Thumb>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    Image,
    Text,
}

/// What a right-click on `clip` can preview; `file_there(path)`: it is a file that exists.
pub fn kind(clip: &Clip, file_there: impl Fn(&Path) -> bool) -> Option<PreviewKind> {
    match (&clip.kind, &clip.data) {
        (ClipKind::Image, ClipData::Image(_)) => Some(PreviewKind::Image),
        (ClipKind::Text | ClipKind::Link | ClipKind::Code, ClipData::Text(_)) => {
            Some(PreviewKind::Text)
        }
        (ClipKind::Files, ClipData::Files(paths)) => {
            let [path] = paths.as_slice() else {
                return None;
            };
            (shelf::kind_of(path, false) == ShelfKind::Image && file_there(path))
                .then_some(PreviewKind::Image)
        }
        _ => None,
    }
}

/// What the worker has to load.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Original(Original),
    /// A sealed file of `originals`.
    Saved(PathBuf),
    File(PathBuf),
}

/// `None` for a text, and for an image with no original in memory or in
/// `originals` (its thumbnail is all there is). Runs on the UI thread: only
/// checks whether the saved file exists.
pub fn source(clip: &Clip, originals: Option<&Path>) -> Option<Source> {
    match &clip.data {
        ClipData::Image(img) => {
            if let Some(full) = img.full.clone() {
                return Some(Source::Original(full));
            }
            let path = originals::file(originals?, img);
            path.is_file().then_some(Source::Saved(path))
        }
        ClipData::Files(paths) => match paths.as_slice() {
            [path] => Some(Source::File(path.clone())),
            _ => None,
        },
        ClipData::Text(_) => None,
    }
}

fn load_pair(decode: impl Fn(u32) -> Option<Thumb>) -> Option<Loaded> {
    let fit = decode(PREVIEW_SIDE)?;
    let full = (fit.w.max(fit.h) == PREVIEW_SIDE)
        .then(|| decode(FULL_SIDE))
        .flatten()
        .filter(|full| full.w > fit.w || full.h > fit.h)
        .map(Arc::new);
    Some(Loaded {
        fit: Arc::new(fit),
        full,
    })
}

fn load_packed(packed: &Packed) -> Option<Loaded> {
    let joined = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let loaded = pack::unpack(packed)
        .as_deref()
        .and_then(|dib| load_pair(|side| shelf_thumb::from_dib(dib, side)));
    if joined {
        unsafe { CoUninitialize() };
    }
    loaded
}

/// Runs on the worker. Joins COM for the call.
pub fn load(source: &Source) -> Option<Loaded> {
    match source {
        Source::File(path) => load_pair(|side| shelf_thumb::decode(path, side)),
        Source::Original(Original::Raw(dib)) => load_pair(|side| shelf_thumb::from_dib(dib, side)),
        Source::Original(Original::Packed(packed)) => load_packed(packed),
        Source::Saved(path) => {
            let packed = originals::read(path)?;
            load_packed(&packed)
        }
    }
}

/// `small`: only the kept thumbnail shows.
pub fn title(lang: Lang, clip: &Clip, small: bool) -> String {
    match &clip.data {
        ClipData::Image(img) if small => i18n::clip_small_title(lang, img.screenshot),
        ClipData::Image(img) => {
            i18n::clip_image_meta(lang, img.screenshot, img.width, img.height)
        }
        ClipData::Files(paths) => paths
            .first()
            .map(|p| shelf::display_name(p))
            .unwrap_or_default(),
        ClipData::Text(t) => i18n::clip_text_meta(lang, clip.kind, t.chars().count()),
    }
}

/// The text scrolled by `lines` (positive: down), kept in `0..=total - rows`.
pub fn scroll_by(scroll: usize, lines: i32, rows: usize, total: usize) -> usize {
    let max = total.saturating_sub(rows);
    let next = if lines >= 0 {
        scroll.saturating_add(lines as usize)
    } else {
        scroll.saturating_sub(lines.unsigned_abs() as usize)
    };
    next.min(max)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

    use super::*;
    use crate::clipboard::image::{Thumb, tests::dib24};
    use crate::clipboard::kinds::ClipKind;
    use crate::clipboard::pack;
    use crate::clipboard::store::{Clip, ClipData, ClipImage, Original, PackState, Packed, PngLayout};
    use crate::i18n::{self, Lang};

    struct Com;
    impl Com {
        fn new() -> Com {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            Com
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    fn text_clip(kind: ClipKind, body: &str) -> Clip {
        Clip {
            id: 1,
            kind,
            data: ClipData::Text(body.to_owned()),
            pinned: false,
            at: 0,
        }
    }

    fn files_clip(paths: &[&str]) -> Clip {
        Clip {
            id: 2,
            kind: ClipKind::Files,
            data: ClipData::Files(paths.iter().map(PathBuf::from).collect()),
            pinned: false,
            at: 0,
        }
    }

    fn image_clip(screenshot: bool, w: u32, h: u32, full: Option<Original>) -> Clip {
        Clip {
            id: 3,
            kind: ClipKind::Image,
            data: ClipData::Image(ClipImage {
                width: w,
                height: h,
                thumb: Thumb {
                    w: 1,
                    h: 1,
                    bgra: vec![0, 0, 0, 255],
                },
                fingerprint: 42,
                screenshot,
                full,
                pack: PackState::Idle,
            }),
            pinned: false,
            at: 0,
        }
    }

    #[test]
    fn clip_preview_kind_by_card() {
        let img = image_clip(true, 100, 100, None);
        assert_eq!(kind(&img, |_| true), Some(PreviewKind::Image));

        assert_eq!(kind(&text_clip(ClipKind::Text, "hi"), |_| true), Some(PreviewKind::Text));
        assert_eq!(
            kind(&text_clip(ClipKind::Link, "https://example.com"), |_| true),
            Some(PreviewKind::Text)
        );
        assert_eq!(
            kind(&text_clip(ClipKind::Code, "fn main() {}"), |_| true),
            Some(PreviewKind::Text)
        );
        assert_eq!(kind(&text_clip(ClipKind::Color, "#ff00aa"), |_| true), None);

        let one_png = files_clip(&[r"C:\pics\a.PNG"]);
        assert_eq!(kind(&one_png, |_| true), Some(PreviewKind::Image));
        assert_eq!(kind(&one_png, |_| false), None);

        assert_eq!(kind(&files_clip(&[r"C:\docs\a.pdf"]), |_| true), None);
        assert_eq!(
            kind(&files_clip(&[r"C:\pics\a.png", r"C:\pics\b.png"]), |_| true),
            None
        );
        assert_eq!(kind(&files_clip(&[]), |_| true), None);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join(format!("clip-preview-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn clip_preview_source_by_card() {
        let dir = temp_dir("source");
        let raw = Original::Raw(Arc::new(vec![1, 2, 3]));
        let raw_clip = image_clip(true, 10, 10, Some(raw.clone()));
        assert_eq!(source(&raw_clip, Some(&dir)), Some(Source::Original(raw.clone())));
        assert_eq!(source(&raw_clip, None), Some(Source::Original(raw)));

        let packed = Original::Packed(Arc::new(Packed {
            head: vec![0; 40],
            png: vec![1, 2, 3],
            tail: Vec::new(),
            raw_len: 44,
            layout: PngLayout::Bgra { w: 1, h: 1 },
        }));
        let packed_clip = image_clip(false, 1, 1, Some(packed.clone()));
        assert_eq!(source(&packed_clip, Some(&dir)), Some(Source::Original(packed)));

        let thumb_only = image_clip(true, 10, 10, None);
        assert_eq!(source(&thumb_only, Some(&dir)), None);

        // When a sealed original file exists for the card, source points to it
        // only when persistence gave an originals folder.
        let saved_path = crate::clipboard::originals::file(&dir, thumb_only.image().unwrap());
        std::fs::write(&saved_path, b"sealed").unwrap();
        assert_eq!(source(&thumb_only, Some(&dir)), Some(Source::Saved(saved_path)));
        assert_eq!(source(&thumb_only, None), None);
        // A card with an original in memory still prefers Source::Original over disk.
        let with_orig = image_clip(true, 10, 10, Some(Original::Raw(Arc::new(vec![9]))));
        assert_eq!(
            source(&with_orig, Some(&dir)),
            Some(Source::Original(Original::Raw(Arc::new(vec![9]))))
        );

        let one_file = files_clip(&[r"C:\pics\a.PNG"]);
        assert_eq!(
            source(&one_file, Some(&dir)),
            Some(Source::File(PathBuf::from(r"C:\pics\a.PNG")))
        );

        let text = text_clip(ClipKind::Text, "halo");
        assert_eq!(source(&text, Some(&dir)), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_preview_loads_raw_and_packed_alike() {
        let raw = dib24(300, 200);
        let packed = {
            let _com = Com::new();
            pack::pack(&raw).expect("pack")
        };

        let from_raw = load(&Source::Original(Original::Raw(Arc::new(raw)))).expect("from raw");
        let from_packed =
            load(&Source::Original(Original::Packed(Arc::new(packed.clone())))).expect("from packed");
        assert_eq!((from_raw.fit.w, from_raw.fit.h), (300, 200));
        assert!(from_raw.full.is_none());
        assert_eq!(from_raw, from_packed);

        let bad = Packed {
            png: vec![1, 2, 3],
            ..packed
        };
        assert!(load(&Source::Original(Original::Packed(Arc::new(bad)))).is_none());
    }

    #[test]
    fn clip_preview_loads_the_real_size_too() {
        let wide = load(&Source::Original(Original::Raw(Arc::new(dib24(2000, 100)))))
            .expect("wide");
        assert_eq!((wide.fit.w, wide.fit.h), (1024, 51));
        let full = wide.full.expect("full size for 2000x100");
        assert_eq!((full.w, full.h), (2000, 100));

        let small = load(&Source::Original(Original::Raw(Arc::new(dib24(300, 200)))))
            .expect("small");
        assert_eq!((small.fit.w, small.fit.h), (300, 200));
        assert!(small.full.is_none());

        let exact = load(&Source::Original(Original::Raw(Arc::new(dib24(1024, 10)))))
            .expect("exact 1024");
        assert_eq!((exact.fit.w, exact.fit.h), (1024, 10));
        assert!(exact.full.is_none());

        let huge = load(&Source::Original(Original::Raw(Arc::new(dib24(5000, 10)))))
            .expect("huge");
        assert_eq!(huge.fit.w, PREVIEW_SIDE);
        let huge_full = huge.full.expect("full size capped at FULL_SIDE");
        assert_eq!(huge_full.w, FULL_SIDE);
    }

    #[test]
    fn clip_preview_loads_a_saved_original() {
        use crate::clipboard::originals;
        use crate::clipboard::store::{ClipSnapshot, History, ingest};

        let dir = temp_dir("saved");
        let raw = dib24(1600, 100);
        let mut h = History::new(50);
        ingest(
            &mut h,
            ClipSnapshot {
                dib: Some(raw.clone()),
                only_bitmaps: true,
                ..ClipSnapshot::default()
            },
            1,
        );
        originals::sync(&dir, h.items());
        let path = originals::file(&dir, h.items()[0].image().unwrap());

        let from_saved = load(&Source::Saved(path)).expect("load saved");
        let from_raw = load(&Source::Original(Original::Raw(Arc::new(raw)))).expect("load raw");
        assert_eq!(from_saved, from_raw);

        let bad_path = dir.join("garbage.bin");
        std::fs::write(&bad_path, b"garbage").unwrap();
        assert!(load(&Source::Saved(bad_path)).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_preview_titles() {
        let shot = image_clip(true, 1920, 1080, None);
        assert_eq!(title(Lang::Id, &shot, false), "Screenshot · 1920 × 1080");
        assert_eq!(title(Lang::Id, &shot, true), i18n::clip_small_title(Lang::Id, true));

        let file = files_clip(&[r"C:\pics\a.PNG"]);
        assert_eq!(title(Lang::Id, &file, false), "a.PNG");

        let text = text_clip(ClipKind::Text, "halo");
        assert_eq!(title(Lang::Id, &text, false), "Teks · 4 karakter");
        assert_eq!(
            title(Lang::Id, &text, false),
            i18n::clip_text_meta(Lang::Id, ClipKind::Text, 4)
        );

        let link = text_clip(ClipKind::Link, "https://example.com");
        assert_eq!(title(Lang::Id, &link, false), "Tautan");
        assert_eq!(
            title(Lang::Id, &link, false),
            i18n::clip_text_meta(Lang::Id, ClipKind::Link, 19)
        );
    }

    #[test]
    fn clip_preview_scroll_stays_in_range() {
        assert_eq!(scroll_by(0, 3, 23, 100), 3);
        assert_eq!(scroll_by(1, -3, 23, 100), 0);
        assert_eq!(scroll_by(76, 3, 23, 100), 77);
        assert_eq!(scroll_by(5, 3, 23, 10), 0);
    }
}
