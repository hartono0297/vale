//! The Win32 side of the capture: freezing the screen and listing the
//! windows. The process is PerMonitorV2 (app.manifest), so every number
//! here is a physical pixel.
//!
//! Nothing runs until the Screenshot tile starts a capture; nothing is
//! kept after the overlay closes.

use std::ffi::c_void;
use std::sync::Arc;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmFlush, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap,
    CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC,
    GetDIBits, GetMonitorInfoW, HALFTONE, HDC, HGDIOBJ, HMONITOR, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromPoint, ReleaseDC, SRCCOPY, SelectObject, SetBrushOrgEx,
    SetStretchBltMode, StretchBlt,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClassNameW, GetSystemMetrics, GetWindowDisplayAffinity,
    GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_HIDE,
    SW_SHOWNOACTIVATE, SetWindowDisplayAffinity, ShowWindow, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    WINDOW_DISPLAY_AFFINITY, WS_EX_TRANSPARENT,
};
use windows::core::BOOL;

use super::{Candidate, Rect, Shot};

/// The whole desktop at one moment, in memory only.
pub struct Frozen {
    /// Where the frame's top-left pixel sits in the virtual screen.
    pub origin: (i32, i32),
    /// The pixels: `w * h * 4` bytes, top-down, alpha 255. Behind an `Arc`
    /// so the inline capture can hand the same frame to the annotation
    /// painter (a `&Shot`) and to the export without copying 100+ MB.
    pub shot: Arc<Shot>,
}

impl Frozen {
    pub fn new(w: u32, h: u32, origin: (i32, i32), bgra: Vec<u8>) -> Frozen {
        Frozen {
            origin,
            shot: Arc::new(Shot { w, h, bgra }),
        }
    }

    pub fn w(&self) -> u32 {
        self.shot.w
    }

    pub fn h(&self) -> u32 {
        self.shot.h
    }

    pub fn bgra(&self) -> &[u8] {
        &self.shot.bgra
    }

    pub fn rect(&self) -> Rect {
        Rect::new(
            self.origin.0,
            self.origin.1,
            self.shot.w as i32,
            self.shot.h as i32,
        )
    }

    pub fn stride(&self) -> usize {
        self.shot.w as usize * 4
    }
}

/// The virtual screen: every monitor together.
pub fn virtual_screen() -> Rect {
    unsafe {
        Rect::new(
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}

/// The monitor holding (or nearest to) `pt`, and its DPI.
pub fn monitor_at(pt: (i32, i32)) -> (Rect, u32) {
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: pt.0, y: pt.1 }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let rect = if GetMonitorInfoW(monitor, &mut info).as_bool() {
            let r = info.rcMonitor;
            Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
        } else {
            virtual_screen()
        };
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err() {
            dx = 96;
        }
        (rect, dx.max(96))
    }
}

/// Every monitor: its `HMONITOR` (as a number) and its rectangle in physical
/// pixels, virtual-screen coordinates.
pub fn monitors() -> Vec<(isize, Rect)> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, rect: *mut RECT, lparam: LPARAM) -> BOOL {
        let list = unsafe { &mut *(lparam.0 as *mut Vec<(isize, Rect)>) };
        if let Some(r) = unsafe { rect.as_ref() } {
            list.push((
                m.0 as isize,
                Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top),
            ));
        }
        true.into()
    }
    let mut list: Vec<(isize, Rect)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM((&raw mut list) as isize));
    }
    list
}

/// The text of a window's title bar (empty when it has none or is gone).
pub fn window_title(hwnd: isize) -> String {
    let mut text = [0u16; 256];
    let n = unsafe { GetWindowTextW(HWND(hwnd as *mut c_void), &mut text) }.max(0) as usize;
    String::from_utf16_lossy(&text[..n.min(text.len())])
}

/// The window classes kept out of the frozen frame: the island
/// (`ui::window`), which also wears the halo margin and moves behind other
/// windows for "Di belakang jendela"; neither is a window of its own.
/// Vale's other windows (Settings, the calendar and notes editor, a
/// screenshot editor) stay in the picture like any app's, so they can be
/// captured; they are only left out as snap targets (`top_windows`).
const KEPT_OUT: &[&str] = &["ValeWindow", crate::identify_overlay::CLASS_NAME];

fn is_kept_out(class: &str) -> bool {
    KEPT_OUT.contains(&class)
}

/// The class name of `hwnd` (cut at 32 characters, longer than any of ours).
unsafe fn class_of(hwnd: HWND) -> String {
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(hwnd, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..n.min(name.len())])
}

/// The island's windows of this process that are on screen (`KEPT_OUT`).
fn own_windows() -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == unsafe { GetCurrentProcessId() }
            && unsafe { IsWindowVisible(hwnd) }.as_bool()
            && is_kept_out(&unsafe { class_of(hwnd) })
        {
            list.push(hwnd);
        }
        true.into()
    }
    let mut list: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM((&raw mut list) as isize));
    }
    list
}

/// Keeps the island (`KEPT_OUT`) out of a screen grab for as long
/// as it lives: `WDA_EXCLUDEFROMCAPTURE` on each, restored to what it was
/// when this drops. A window that refuses is hidden instead and shown again.
struct OutOfTheShot {
    excluded: Vec<(HWND, u32)>,
    hidden: Vec<HWND>,
}

impl OutOfTheShot {
    fn new() -> OutOfTheShot {
        let mut guard = OutOfTheShot {
            excluded: Vec::new(),
            hidden: Vec::new(),
        };
        for hwnd in own_windows() {
            let mut before = 0u32;
            unsafe {
                let _ = GetWindowDisplayAffinity(hwnd, &mut before);
                if SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok() {
                    guard.excluded.push((hwnd, before));
                } else {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    guard.hidden.push(hwnd);
                }
            }
        }
        if !guard.excluded.is_empty() || !guard.hidden.is_empty() {
            // The compositor takes the change on its next frame.
            unsafe {
                let _ = DwmFlush();
            }
            if !guard.hidden.is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
        }
        guard
    }
}

impl Drop for OutOfTheShot {
    fn drop(&mut self) {
        unsafe {
            for (hwnd, before) in &self.excluded {
                let _ = SetWindowDisplayAffinity(*hwnd, WINDOW_DISPLAY_AFFINITY(*before));
            }
            for hwnd in &self.hidden {
                let _ = ShowWindow(*hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
}

/// Copies the whole virtual screen into memory (GDI `BitBlt` with
/// `CAPTUREBLT`, so layered windows come along), with the island left out
/// (`KEPT_OUT`). `None` when GDI could not make the bitmap.
pub fn grab_virtual_screen() -> Option<Frozen> {
    let area = virtual_screen();
    if area.is_empty() {
        return None;
    }
    let (w, h) = (area.w as usize, area.h as usize);
    let mut bgra = vec![0u8; w * h * 4];
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, area.w, area.h);
        let mut ok = !mem.is_invalid() && !bitmap.is_invalid();
        if ok {
            let old = SelectObject(mem, HGDIOBJ(bitmap.0));
            {
                let _hidden = OutOfTheShot::new();
                ok = BitBlt(
                    mem,
                    0,
                    0,
                    area.w,
                    area.h,
                    Some(screen),
                    area.x,
                    area.y,
                    SRCCOPY | CAPTUREBLT,
                )
                .is_ok();
            }
            // The bitmap must be out of the DC for GetDIBits.
            SelectObject(mem, old);
            if ok {
                let mut info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: area.w,
                        // Negative: top-down rows.
                        biHeight: -area.h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let lines = GetDIBits(
                    mem,
                    bitmap,
                    0,
                    area.h as u32,
                    Some(bgra.as_mut_ptr().cast::<c_void>()),
                    &mut info,
                    DIB_RGB_COLORS,
                );
                ok = lines == area.h;
            }
        }
        if !bitmap.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
        }
        if !mem.is_invalid() {
            let _ = DeleteDC(mem);
        }
        ReleaseDC(None, screen);
        if !ok {
            return None;
        }
    }
    // The screen has no alpha; make every pixel opaque.
    for px in bgra.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    Some(Frozen::new(
        area.w as u32,
        area.h as u32,
        (area.x, area.y),
        bgra,
    ))
}

/// The affinity to put back after a region grab: exactly what the window had
/// (it may already be excluded during a screen recording).
fn affinity_after(before: u32) -> u32 {
    before
}

/// A window with the affinity `before` must be excluded for a region grab:
/// one already excluded (Vale's own screen recording sets it) is left as it
/// is, with no extra DWM frame to wait for and nothing to put back.
fn must_exclude(before: u32) -> bool {
    before != WDA_EXCLUDEFROMCAPTURE.0
}

/// Copies `rect` (clipped to the virtual screen; the glass clips it to the
/// island's monitor first) with `hide` left out of the shot, for the glass
/// backdrop. `hide`'s display affinity is restored to what it was. `None`
/// when the affinity cannot be read or set (the window is never hidden
/// instead: it would flash) or GDI fails.
pub fn grab_region(rect: Rect, hide: HWND) -> Option<Frozen> {
    grab_region_hiding(rect, &[hide])
}

/// Runs `grab` with each of `hide` excluded from capture: one already
/// excluded is left alone, the others are set, then one compositor frame
/// (`flush`) lets it hold. Every window that was set is put back to exactly
/// what `read` gave, whatever `grab` returns. `None`, with nothing touched,
/// when an affinity cannot be read; `None` when one cannot be set (those
/// already set are put back).
fn with_hidden<T>(
    hide: &[HWND],
    read: impl Fn(HWND) -> Option<u32>,
    mut set: impl FnMut(HWND, u32) -> bool,
    flush: impl FnOnce(),
    grab: impl FnOnce() -> Option<T>,
) -> Option<T> {
    let before: Vec<u32> = hide.iter().map(|&h| read(h)).collect::<Option<_>>()?;
    let mut excluded = Vec::new();
    let mut refused = false;
    for (&h, &b) in hide.iter().zip(&before) {
        if must_exclude(b) {
            if !set(h, WDA_EXCLUDEFROMCAPTURE.0) {
                refused = true;
                break;
            }
            excluded.push((h, b));
        }
    }
    let out = if refused {
        None
    } else {
        if !excluded.is_empty() {
            flush();
        }
        grab()
    };
    for (h, b) in excluded {
        set(h, affinity_after(b));
    }
    out
}

/// `grab_region` with several windows left out of the shot (the Kaca
/// widgets due on one monitor), each restored to what it was.
pub fn grab_region_hiding(rect: Rect, hide: &[HWND]) -> Option<Frozen> {
    let area = rect.intersect(&virtual_screen());
    if area.is_empty() {
        return None;
    }
    let (w, h) = (area.w as usize, area.h as usize);
    let mut bgra = vec![0u8; w * h * 4];
    let hide: Vec<HWND> = hide.iter().copied().filter(|h| !h.is_invalid()).collect();
    with_hidden(
        &hide,
        |h| {
            let mut now = 0u32;
            unsafe { GetWindowDisplayAffinity(h, &mut now) }.ok().map(|()| now)
        },
        |h, v| unsafe { SetWindowDisplayAffinity(h, WINDOW_DISPLAY_AFFINITY(v)) }.is_ok(),
        || unsafe {
            let _ = DwmFlush();
        },
        || unsafe { blit_region(area, &mut bgra) }.then_some(()),
    )?;
    for px in bgra.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    Some(Frozen::new(
        area.w as u32,
        area.h as u32,
        (area.x, area.y),
        bgra,
    ))
}

/// Whether `hwnd` is excluded from screen capture now; `None` when its
/// affinity cannot be read.
pub fn excluded(hwnd: HWND) -> Option<bool> {
    let mut now = 0u32;
    unsafe { GetWindowDisplayAffinity(hwnd, &mut now) }.ok()?;
    Some(now == WDA_EXCLUDEFROMCAPTURE.0)
}

/// Excludes `hwnd` from screen capture (`on`) or shows it there again.
/// True when Windows took it. The compositor applies it on its next frame
/// (`wait_for_compositor`).
pub fn set_excluded(hwnd: HWND, on: bool) -> bool {
    let affinity = if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    unsafe { SetWindowDisplayAffinity(hwnd, affinity) }.is_ok()
}

/// Waits for the compositor's next frame (`DwmFlush`), so an affinity
/// just set holds for the grab after it.
pub fn wait_for_compositor() {
    unsafe {
        let _ = DwmFlush();
    }
}

/// The size of a `grab_measure` of `area` at `step`: whole steps only, like
/// `glass::downscale`, at least 1 x 1. The source it reads is this times
/// `step`, from `area`'s top-left.
fn measure_size(area: Rect, step: u32) -> (i32, i32) {
    let step = step.max(1) as i32;
    ((area.w / step).max(1), (area.h / step).max(1))
}

/// The source extent a `grab_measure` of `area` at `step` reads: the
/// `measure_size` times `step`, clamped to `area` (an area narrower or
/// shorter than one step is read whole, never past its edge). `None` for
/// an empty area.
fn measure_source(area: Rect, step: u32) -> Option<(i32, i32)> {
    if area.w <= 0 || area.h <= 0 {
        return None;
    }
    let step_px = step.max(1) as i32;
    let (w, h) = measure_size(area, step);
    Some(((w * step_px).min(area.w), (h * step_px).min(area.h)))
}

/// Copies `rect` (clipped to the virtual screen) shrunk by `step` on the
/// screen DC (`StretchBlt` HALFTONE, which averages each block), for live
/// glass's measuring. Each pixel of the result stands for `step` x `step`
/// screen pixels from the area's top-left, so its `Frozen::origin` and
/// `step` place it for `glass::build_measure`.
///
/// It leaves the display affinity alone and waits for no DWM frame: call
/// it only while the island is excluded from capture, or it measures itself.
/// `None` when GDI fails.
pub fn grab_measure(rect: Rect, step: u32) -> Option<Frozen> {
    let area = rect.intersect(&virtual_screen());
    if area.is_empty() {
        return None;
    }
    let (src_w, src_h) = measure_source(area, step)?;
    let (w, h) = measure_size(area, step);
    let mut bgra = vec![0u8; w as usize * h as usize * 4];
    let ok = unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let mut ok = !mem.is_invalid() && !bitmap.is_invalid();
        if ok {
            let old = SelectObject(mem, HGDIOBJ(bitmap.0));
            // HALFTONE averages the source block; it wants the brush origin
            // set after the mode.
            SetStretchBltMode(mem, HALFTONE);
            let _ = SetBrushOrgEx(mem, 0, 0, None);
            ok = StretchBlt(
                mem,
                0,
                0,
                w,
                h,
                Some(screen),
                area.x,
                area.y,
                src_w,
                src_h,
                SRCCOPY | CAPTUREBLT,
            )
            .as_bool();
            SelectObject(mem, old);
            if ok {
                let mut info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let lines = GetDIBits(
                    mem,
                    bitmap,
                    0,
                    h as u32,
                    Some(bgra.as_mut_ptr().cast::<c_void>()),
                    &mut info,
                    DIB_RGB_COLORS,
                );
                ok = lines == h;
            }
        }
        if !bitmap.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
        }
        if !mem.is_invalid() {
            let _ = DeleteDC(mem);
        }
        ReleaseDC(None, screen);
        ok
    };
    if !ok {
        return None;
    }
    for px in bgra.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    Some(Frozen::new(w as u32, h as u32, (area.x, area.y), bgra))
}

/// `BitBlt` of `area` into `bgra` (top-down, 32-bit).
unsafe fn blit_region(area: Rect, bgra: &mut [u8]) -> bool {
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return false;
        }
        let mem = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, area.w, area.h);
        let mut ok = !mem.is_invalid() && !bitmap.is_invalid();
        if ok {
            let old = SelectObject(mem, HGDIOBJ(bitmap.0));
            ok = BitBlt(
                mem,
                0,
                0,
                area.w,
                area.h,
                Some(screen),
                area.x,
                area.y,
                SRCCOPY | CAPTUREBLT,
            )
            .is_ok();
            SelectObject(mem, old);
            if ok {
                let mut info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: area.w,
                        biHeight: -area.h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let lines = GetDIBits(
                    mem,
                    bitmap,
                    0,
                    area.h as u32,
                    Some(bgra.as_mut_ptr().cast::<c_void>()),
                    &mut info,
                    DIB_RGB_COLORS,
                );
                ok = lines == area.h;
            }
        }
        if !bitmap.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
        }
        if !mem.is_invalid() {
            let _ = DeleteDC(mem);
        }
        ReleaseDC(None, screen);
        ok
    }
}

/// A top-level window worth snapping to.
#[derive(Clone, Copy, Debug)]
pub struct TopWindow {
    /// Kept as a number so it can go to a worker thread.
    pub hwnd: isize,
    pub rect: Rect,
    /// 0 is the frontmost.
    pub z: u32,
}

impl TopWindow {
    pub fn candidate(&self) -> Candidate {
        Candidate {
            rect: self.rect,
            z: self.z,
            depth: 0,
        }
    }
}

/// The visible top-level windows in z-order, frontmost first. Skipped:
/// invisible, minimised, cloaked (another virtual desktop, a suspended
/// app), zero-size, click-through (`WS_EX_TRANSPARENT`), the desktop
/// itself, and this process's own. Each rect is the visible frame
/// (`DWMWA_EXTENDED_FRAME_BOUNDS`, without the invisible resize border),
/// kept inside the virtual screen.
pub fn top_windows(bounds: Rect) -> Vec<TopWindow> {
    struct Walk {
        bounds: Rect,
        pid: u32,
        out: Vec<TopWindow>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let walk = unsafe { &mut *(lparam.0 as *mut Walk) };
        if let Some(rect) = unsafe { snappable(hwnd, walk.pid, walk.bounds) } {
            let z = walk.out.len() as u32;
            walk.out.push(TopWindow {
                hwnd: hwnd.0 as isize,
                rect,
                z,
            });
        }
        true.into()
    }
    let mut walk = Walk {
        bounds,
        pid: unsafe { GetCurrentProcessId() },
        out: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM((&raw mut walk) as isize));
    }
    walk.out
}

/// True when `hwnd` belongs to the process `pid`. Vale's own windows are
/// never snap targets, and never recording targets either: while a screen
/// recording runs they are excluded from capture, so a recording of one
/// would be empty.
fn owned_by(hwnd: HWND, pid: u32) -> bool {
    let mut owner = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner)) };
    owner == pid
}

/// The window's frame inside `bounds`, or `None` when it is not something
/// to snap to.
unsafe fn snappable(hwnd: HWND, own_pid: u32, bounds: Rect) -> Option<Rect> {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        if owned_by(hwnd, own_pid) {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return None;
        }
        if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 {
            return None;
        }
        if is_desktop_class(&class_of(hwnd)) {
            return None;
        }
        let mut frame = RECT::default();
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut frame).cast(),
            size_of::<RECT>() as u32,
        )
        .ok()?;
        let rect = Rect::new(
            frame.left,
            frame.top,
            frame.right - frame.left,
            frame.bottom - frame.top,
        )
        .intersect(&bounds);
        (!rect.is_empty()).then_some(rect)
    }
}

/// The desktop's own windows cover the whole screen and would swallow every
/// click on the wallpaper.
fn is_desktop_class(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_the_affinity_it_found() {
        assert_eq!(
            affinity_after(WDA_EXCLUDEFROMCAPTURE.0),
            WDA_EXCLUDEFROMCAPTURE.0
        );
        assert_eq!(affinity_after(WDA_NONE.0), WDA_NONE.0);
    }

    #[test]
    fn an_excluded_window_is_left_as_it_is() {
        assert!(!must_exclude(WDA_EXCLUDEFROMCAPTURE.0));
        assert!(must_exclude(WDA_NONE.0));
    }

    #[test]
    fn affinity_restored_after_failed_grab() {
        use std::cell::RefCell;
        let (a, b) = (HWND(1 as *mut c_void), HWND(2 as *mut c_void));
        let read = [(a, WDA_EXCLUDEFROMCAPTURE.0), (b, WDA_NONE.0)];
        let now = RefCell::new(read.to_vec());
        let sets = RefCell::new(Vec::new());
        let flushed = RefCell::new(0);
        let got: Option<()> = with_hidden(
            &[a, b],
            |h| now.borrow().iter().find(|(w, _)| *w == h).map(|(_, v)| *v),
            |h, v| {
                sets.borrow_mut().push((h, v));
                if let Some(slot) = now.borrow_mut().iter_mut().find(|(w, _)| *w == h) {
                    slot.1 = v;
                }
                true
            },
            || *flushed.borrow_mut() += 1,
            // GDI failed half-way.
            || None,
        );
        assert!(got.is_none());
        // Only the window that was not excluded is set, and put back.
        assert_eq!(*sets.borrow(), vec![(b, WDA_EXCLUDEFROMCAPTURE.0), (b, WDA_NONE.0)]);
        assert_eq!(*now.borrow(), read.to_vec(), "both end exactly as read");
        assert_eq!(*flushed.borrow(), 1, "one DWM frame for the change");
        // A window whose affinity cannot be read: nothing is touched.
        let sets = RefCell::new(Vec::new());
        let got = with_hidden(
            &[b, a],
            |h| (h == b).then_some(WDA_NONE.0),
            |h, v| {
                sets.borrow_mut().push((h, v));
                true
            },
            || {},
            || Some(()),
        );
        assert!(got.is_none());
        assert!(sets.borrow().is_empty());
        // Every window already excluded: no change and no frame to wait for.
        let mut waited = false;
        let got = with_hidden(&[a], |_| Some(WDA_EXCLUDEFROMCAPTURE.0), |_, _| true, || waited = true, || Some(7));
        assert_eq!(got, Some(7));
        assert!(!waited);
    }

    #[test]
    #[ignore = "needs a desktop"]
    fn grabs_a_small_region_opaque() {
        let f = grab_region(Rect::new(0, 0, 64, 32), HWND::default()).expect("grab");
        assert_eq!((f.w(), f.h()), (64, 32));
        assert!(f.bgra().chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn a_measure_grab_keeps_whole_steps() {
        assert_eq!(measure_size(Rect::new(10, 0, 870, 620), 4), (217, 155));
        assert_eq!(measure_size(Rect::new(0, 0, 8, 8), 4), (2, 2));
        // Never empty, and a step of 0 reads as 1.
        assert_eq!(measure_size(Rect::new(0, 0, 3, 2), 4), (1, 1));
        assert_eq!(measure_size(Rect::new(0, 0, 5, 6), 0), (5, 6));
    }

    #[test]
    fn a_measure_never_reads_past_its_area() {
        // Whole steps, as the size says.
        assert_eq!(measure_source(Rect::new(10, 0, 870, 620), 4), Some((868, 620)));
        assert_eq!(measure_source(Rect::new(0, 0, 5, 6), 0), Some((5, 6)));
        // Narrower or shorter than one step: the area itself, not a step.
        assert_eq!(measure_source(Rect::new(0, 0, 3, 2), 4), Some((3, 2)));
        assert_eq!(measure_source(Rect::new(0, 0, 9, 3), 4), Some((8, 3)));
        // Nothing to read.
        assert_eq!(measure_source(Rect::new(0, 0, 0, 6), 4), None);
        assert_eq!(measure_source(Rect::new(0, 0, 6, 0), 4), None);
    }

    #[test]
    #[ignore = "needs a desktop"]
    fn grabs_a_measure_shrunk_and_opaque() {
        let f = grab_measure(Rect::new(0, 0, 64, 32), 4).expect("grab");
        assert_eq!((f.w(), f.h(), f.origin), (16, 8, (0, 0)));
        assert!(f.bgra().chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn the_desktop_is_not_something_to_snap_to() {
        assert!(is_desktop_class("Progman"));
        assert!(is_desktop_class("WorkerW"));
        assert!(!is_desktop_class("Shell_TrayWnd"));
        assert!(!is_desktop_class("CabinetWClass"));
    }

    /// A message-only window: never on screen.
    fn message_window() -> HWND {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
        };
        use windows::core::w;
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Catatan rapat"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .expect("a message-only window")
    }

    #[test]
    fn a_window_of_this_process_is_never_a_target() {
        use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
        let hwnd = message_window();
        let own = unsafe { GetCurrentProcessId() };
        // The rule `snappable` applies: this process's window is ours,
        // and only for our own pid.
        assert!(owned_by(hwnd, own));
        assert!(!owned_by(hwnd, own.wrapping_add(4)));
        // And the list Jendela picks from holds no window of this process,
        // whichever of them are on screen right now.
        let listed = top_windows(virtual_screen());
        assert!(
            listed
                .iter()
                .all(|w| !owned_by(HWND(w.hwnd as *mut c_void), own))
        );
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }

    #[test]
    fn a_window_title_is_read_as_text() {
        use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
        let hwnd = message_window();
        assert_eq!(window_title(hwnd.0 as isize), "Catatan rapat");
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        assert_eq!(window_title(hwnd.0 as isize), "", "a window that is gone");
    }

    #[test]
    fn every_monitor_is_listed_inside_the_virtual_screen() {
        let screen = virtual_screen();
        for (handle, rect) in monitors() {
            assert_ne!(handle, 0);
            assert!(!rect.is_empty());
            assert_eq!(rect.intersect(&screen), rect, "{rect:?} in {screen:?}");
        }
    }

    #[test]
    fn only_the_island_is_kept_out_of_the_shot() {
        assert!(is_kept_out("ValeWindow"));
        // Vale's own Settings and editors can be captured.
        assert!(!is_kept_out("ValeSettings"));
        assert!(!is_kept_out("ValeEditor"));
        assert!(!is_kept_out("ValeEditorPopover"));
        assert!(!is_kept_out("ValeShotEditor"));
        assert!(!is_kept_out("Notepad"));
    }

    #[test]
    fn a_frozen_frame_knows_its_place() {
        let f = Frozen::new(4, 2, (-10, 5), vec![0; 32]);
        assert_eq!(f.rect(), Rect::new(-10, 5, 4, 2));
        assert_eq!(f.stride(), 16);
        // The painter borrows the same pixels, no copy.
        assert!(std::ptr::eq(
            f.shot.bgra.as_ptr(),
            f.shot.clone().bgra.as_ptr()
        ));
        assert_eq!((f.shot.w, f.shot.h), (4, 2));
    }
}
