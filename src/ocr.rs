//! "Ambil teks": reads the text in a screenshot with the Windows OCR engine.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::ERROR_TIMEOUT;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{Error, Result};

use crate::capture::Shot;
use crate::shot_edit::Annotation;
use crate::shot_edit::export::render_bgra;

/// Waits on a WinRT async operation until `deadline` (an `Option<Instant>`);
/// past it the operation is cancelled and the result is `ERROR_TIMEOUT`.
/// Use inside a function returning `Result`.
macro_rules! join_by {
    ($op:expr, $deadline:expr) => {{
        let op = $op;
        match $deadline {
            None => op.join(),
            Some(deadline) => {
                let left = deadline.saturating_duration_since(Instant::now());
                let (done, finished) = mpsc::channel();
                op.when(move |_| {
                    let _ = done.send(());
                })?;
                if let Err(RecvTimeoutError::Timeout) = finished.recv_timeout(left) {
                    let _ = op.Cancel();
                    Err(Error::from(ERROR_TIMEOUT.to_hresult()))
                } else {
                    op.GetResults()
                }
            }
        }
    }};
}

/// How long one recognition may take before it is given up.
const DEADLINE: Duration = Duration::from_secs(10);

/// What a read found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OcrOutcome {
    Text { text: String, lines: usize },
    /// The picture has no readable text.
    Empty,
    /// Windows has no OCR language installed.
    NoLanguage,
    Failed,
}

type TextSink = Box<dyn Fn(OcrOutcome) + Send>;
static TEXT_SINK: Mutex<Option<TextSink>> = Mutex::new(None);

/// Where a finished read is told: `App` sets it at startup. Unset in the demo
/// processes.
pub fn set_text_sink(sink: impl Fn(OcrOutcome) + Send + 'static) {
    if let Ok(mut slot) = TEXT_SINK.lock() {
        *slot = Some(Box::new(sink));
    }
}

#[allow(dead_code)]
pub fn clear_text_sink() {
    if let Ok(mut slot) = TEXT_SINK.lock() {
        *slot = None;
    }
}

/// A read finished. Does nothing while no sink is set. Callable from any thread.
pub(crate) fn tell_text(outcome: OcrOutcome) {
    if let Ok(slot) = TEXT_SINK.lock()
        && let Some(sink) = slot.as_ref()
    {
        sink(outcome);
    }
}

/// A read is running: another request meanwhile (a held key, a double click)
/// is ignored.
static READING: AtomicBool = AtomicBool::new(false);

/// True when this caller won the right to read.
fn begin(flag: &AtomicBool) -> bool {
    flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_ok()
}

/// Reads the picture as it is drawn (marks and pixelation included) on a
/// worker thread and tells the sink. Ignored while a read is running.
pub fn spawn_read(base: Arc<Shot>, doc: Vec<Annotation>) {
    if !begin(&READING) {
        return;
    }
    let spawned = std::thread::Builder::new().name("vale-ocr".into()).spawn(move || {
        let inited = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        // Only guards debug and test builds: release is `panic = "abort"`.
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            match input_pixels(&base, &doc) {
                Some(bgra) => read_text(base.w, base.h, &bgra),
                None => OcrOutcome::Failed,
            }
        }));
        if inited {
            unsafe { CoUninitialize() };
        }
        READING.store(false, Ordering::Release);
        tell_text(read.unwrap_or(OcrOutcome::Failed));
    });
    if spawned.is_err() {
        READING.store(false, Ordering::Release);
        tell_text(OcrOutcome::Failed);
    }
}

/// The bytes the engine reads: the rendered picture, not the bare base.
fn input_pixels(base: &Shot, doc: &[Annotation]) -> Option<Vec<u8>> {
    render_bgra(base, doc)
}

pub(crate) fn outcome_from_lines(lines: &[String]) -> OcrOutcome {
    let kept: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    if kept.is_empty() {
        return OcrOutcome::Empty;
    }
    OcrOutcome::Text { text: kept.join("\n"), lines: kept.len() }
}

/// `w` x `h` scaled down, keeping its shape, until the longer side is at most
/// `max`. Never below 1.
pub(crate) fn fit_within(w: u32, h: u32, max: u32) -> (u32, u32) {
    let long = w.max(h);
    if long <= max {
        return (w, h);
    }
    let scale = |v: u32| ((v as u64 * max as u64 / long as u64) as u32).max(1);
    (scale(w), scale(h))
}

/// Nearest-neighbour copy of a BGRA picture at the size `to`.
pub(crate) fn shrink_bgra(w: u32, h: u32, bgra: &[u8], to: (u32, u32)) -> Vec<u8> {
    let (tw, th) = to;
    let mut out = Vec::with_capacity(tw as usize * th as usize * 4);
    for y in 0..th {
        let sy = (y as u64 * h as u64 / th as u64) as usize;
        for x in 0..tw {
            let sx = (x as u64 * w as u64 / tw as u64) as usize;
            let i = (sy * w as usize + sx) * 4;
            out.extend_from_slice(&bgra[i..i + 4]);
        }
    }
    out
}

fn engine() -> Option<OcrEngine> {
    if let Ok(e) = OcrEngine::TryCreateFromUserProfileLanguages() {
        return Some(e);
    }
    let langs = OcrEngine::AvailableRecognizerLanguages().ok()?;
    let first: Language = langs.into_iter().next()?;
    OcrEngine::TryCreateFromLanguage(&first).ok()
}

/// Blocking; COM must already be initialised on this thread.
pub(crate) fn read_text(w: u32, h: u32, bgra: &[u8]) -> OcrOutcome {
    let Some(engine) = engine() else {
        return OcrOutcome::NoLanguage;
    };
    match recognise(&engine, w, h, bgra) {
        Ok(lines) => outcome_from_lines(&lines),
        Err(e) => {
            eprintln!("vale: the text could not be read: {e}");
            OcrOutcome::Failed
        }
    }
}

fn recognise(engine: &OcrEngine, w: u32, h: u32, bgra: &[u8]) -> Result<Vec<String>> {
    if w == 0 || h == 0 || bgra.len() != w as usize * h as usize * 4 {
        return Err(Error::from(windows::Win32::Foundation::E_INVALIDARG));
    }
    let (tw, th) = fit_within(w, h, OcrEngine::MaxImageDimension()?);
    let small;
    let px = if (tw, th) == (w, h) {
        bgra
    } else {
        small = shrink_bgra(w, h, bgra, (tw, th));
        &small
    };
    let writer = DataWriter::new()?;
    writer.WriteBytes(px)?;
    let buf = writer.DetachBuffer()?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buf,
        BitmapPixelFormat::Bgra8,
        tw as i32,
        th as i32,
        BitmapAlphaMode::Premultiplied,
    )?;
    let deadline = Some(Instant::now() + DEADLINE);
    let result = join_by!(engine.RecognizeAsync(&bitmap)?, deadline)?;
    let mut out = Vec::new();
    for line in result.Lines()? {
        out.push(line.Text()?.to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::Shot;
    use crate::shot_edit::{Annotation, FRect, export::render_bgra};

    fn com_mta() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    }

    #[test]
    fn lines_join_with_a_break_and_count() {
        let l = vec!["Rapat Kamis".to_string(), " jam 10 ".to_string()];
        assert_eq!(
            outcome_from_lines(&l),
            OcrOutcome::Text { text: "Rapat Kamis\njam 10".into(), lines: 2 }
        );
    }
    #[test]
    fn blank_lines_make_an_empty_outcome() {
        assert_eq!(outcome_from_lines(&[]), OcrOutcome::Empty);
        assert_eq!(outcome_from_lines(&["  ".into(), "".into()]), OcrOutcome::Empty);
    }
    #[test]
    fn a_huge_picture_is_shrunk_to_fit_the_engine() {
        assert_eq!(fit_within(800, 600, 2600), (800, 600));
        assert_eq!(fit_within(5200, 1000, 2600), (2600, 500));
        assert_eq!(fit_within(1000, 7800, 2600), (333, 2600));
        let src: Vec<u8> = (0..8u8).flat_map(|i| [i; 4]).collect();
        assert_eq!(shrink_bgra(4, 2, &src, (2, 1)), [0, 0, 0, 0, 2, 2, 2, 2]);
    }
    #[test]
    fn only_one_read_runs_at_a_time() {
        let flag = AtomicBool::new(false);
        assert!(begin(&flag));
        assert!(!begin(&flag));
        flag.store(false, Ordering::Release);
        assert!(begin(&flag));
    }
    #[test]
    fn telling_without_a_sink_does_nothing() {
        clear_text_sink();
        tell_text(OcrOutcome::Empty);
    }
    #[test]
    fn a_blank_picture_reads_as_empty_or_no_language() {
        com_mta();
        let out = read_text(200, 60, &[255u8; 200 * 60 * 4]);
        assert!(matches!(out, OcrOutcome::Empty | OcrOutcome::NoLanguage), "{out:?}");
    }
    #[test]
    fn the_ocr_input_is_the_rendered_picture() {
        com_mta();
        let mut bgra = Vec::new();
        for _ in 0..40 {
            for x in 0..40 {
                let v = if x % 2 == 0 { 0 } else { 255 };
                bgra.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let base = Shot { w: 40, h: 40, bgra };
        let doc = vec![Annotation::Pixelate { r: FRect { x: 0.0, y: 0.0, w: 40.0, h: 40.0 } }];
        let got = input_pixels(&base, &doc).unwrap();
        assert_eq!(Some(got.clone()), render_bgra(&base, &doc));
        assert_ne!(got, base.bgra);
    }
}
