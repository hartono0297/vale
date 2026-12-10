//! Rules and picture loading for right-click Clipboard card previews.

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use crate::i18n::{self, Lang};
use crate::shelf::{self, ShelfKind};
use crate::shelf_thumb::{self, PREVIEW_SIDE};

use super::image::Thumb;
use super::kinds::ClipKind;
use super::pack;
use super::store::{Clip, ClipData, Original};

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
    File(PathBuf),
}

/// `None` for a text, and for an image with no original (its thumbnail is all there is).
pub fn source(clip: &Clip) -> Option<Source> {
    match &clip.data {
        ClipData::Image(img) => img.full.clone().map(Source::Original),
        ClipData::Files(paths) => match paths.as_slice() {
            [path] => Some(Source::File(path.clone())),
            _ => None,
        },
        ClipData::Text(_) => None,
    }
}

/// Runs on the worker. Joins COM for the call.
pub fn load(source: &Source) -> Option<Thumb> {
    match source {
        Source::File(path) => shelf_thumb::decode(path, PREVIEW_SIDE),
        Source::Original(Original::Raw(dib)) => shelf_thumb::from_dib(dib, PREVIEW_SIDE),
        Source::Original(Original::Packed(packed)) => {
            let joined = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            let dib = pack::unpack(packed);
            let thumb = dib
                .as_deref()
                .and_then(|d| shelf_thumb::from_dib(d, PREVIEW_SIDE));
            if joined {
                unsafe { CoUninitialize() };
            }
            thumb
        }
    }
}

/// `small`: only the kept thumbnail shows.
pub fn title(lang: Lang, clip: &Clip, small: bool) -> String {
    match &clip.data {
        ClipData::Image(img) if small => i18n::clip_image_small(lang, img.screenshot),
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

    #[test]
    fn clip_preview_source_by_card() {
        let raw = Original::Raw(Arc::new(vec![1, 2, 3]));
        let raw_clip = image_clip(true, 10, 10, Some(raw.clone()));
        assert_eq!(source(&raw_clip), Some(Source::Original(raw)));

        let packed = Original::Packed(Arc::new(Packed {
            head: vec![0; 40],
            png: vec![1, 2, 3],
            tail: Vec::new(),
            raw_len: 44,
            layout: PngLayout::Bgra { w: 1, h: 1 },
        }));
        let packed_clip = image_clip(false, 1, 1, Some(packed.clone()));
        assert_eq!(source(&packed_clip), Some(Source::Original(packed)));

        let thumb_only = image_clip(true, 10, 10, None);
        assert_eq!(source(&thumb_only), None);

        let one_file = files_clip(&[r"C:\pics\a.PNG"]);
        assert_eq!(source(&one_file), Some(Source::File(PathBuf::from(r"C:\pics\a.PNG"))));

        let text = text_clip(ClipKind::Text, "halo");
        assert_eq!(source(&text), None);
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
        assert_eq!((from_raw.w, from_raw.h), (300, 200));
        assert_eq!(from_raw, from_packed);

        let bad = Packed {
            png: vec![1, 2, 3],
            ..packed
        };
        assert!(load(&Source::Original(Original::Packed(Arc::new(bad)))).is_none());
    }

    #[test]
    fn clip_preview_titles() {
        let shot = image_clip(true, 1920, 1080, None);
        assert_eq!(title(Lang::Id, &shot, false), "Screenshot · 1920 × 1080");
        assert_eq!(title(Lang::Id, &shot, true), i18n::clip_image_small(Lang::Id, true));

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
