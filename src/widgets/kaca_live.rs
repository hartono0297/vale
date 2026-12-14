//! Kaca widgets presented through composition: one shared device for every
//! Kaca note and card window of the thread, the paper's alpha mask that cuts
//! the live blur to the paper, and the rule for which windows go live.
//!
//! A live window is `WS_EX_NOREDIRECTIONBITMAP`: its pixels go to a
//! composition surface over Windows' live blur (`ui/live.rs`), and a window
//! region from the pixel alpha keeps the shadow and the empty margin
//! click-through, as `UpdateLayeredWindow`'s per-pixel alpha did.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, RGN_OR, SetWindowRgn};
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};
use windows::core::Result;

use crate::capture::Rect;
use crate::ui::live::{self, Live, LiveDevice};
use crate::ui::live_mask::Mask;

/// How a widget window presents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// `UpdateLayeredWindow`, as every widget did before Kaca.
    Layered,
    /// Composition: the live blur under the window's pixels.
    Live,
}

thread_local! {
    /// The device every live widget window of the thread shares. Weak: the
    /// windows own it, so it goes with the last one.
    static DEVICE: RefCell<Weak<LiveDevice>> = RefCell::new(Weak::new());
    /// The classic fallback was logged once already.
    static LOGGED: Cell<bool> = const { Cell::new(false) };
}

/// The shared device, made on first use; gone once the last window drops it.
pub fn device() -> Result<Rc<LiveDevice>> {
    if let Some(dev) = DEVICE.with(|d| d.borrow().upgrade()) {
        return Ok(dev);
    }
    live::ensure_dispatcher_queue()?;
    let dev = Rc::new(LiveDevice::new()?);
    DEVICE.with(|d| *d.borrow_mut() = Rc::downgrade(&dev));
    Ok(dev)
}

/// Whether the shared device exists now.
#[cfg(test)]
pub fn alive() -> bool {
    DEVICE.with(|d| d.borrow().strong_count() > 0)
}

/// `DI_FORCE_CLASSIC=1`: every widget presents layered.
pub fn force_classic() -> bool {
    std::env::var("DI_FORCE_CLASSIC").as_deref() == Ok("1")
}

/// Says once per run on stderr why a Kaca widget presents classic.
pub fn log_classic(reason: &str) {
    if !LOGGED.with(|l| l.replace(true)) {
        eprintln!("vale: widget kaca classic ({reason})");
    }
}

/// Live only for a Kaca widget, when nothing forces classic and composition
/// has not failed.
pub fn present_mode(kaca: bool, force_classic: bool, live_failed: bool) -> Mode {
    if kaca && !force_classic && !live_failed { Mode::Live } else { Mode::Layered }
}

/// The alpha mask of the paper (premultiplied BGRA, top-down, `size_px`):
/// `paper_px` with corners of `radius_px`, leaned `tilt_deg` about its centre
/// (the painter's `art::tilt_transform`), its edge anti-aliased. The hosts
/// cut several pieces at once (`shapes_mask`).
#[cfg_attr(not(test), allow(dead_code))]
pub fn paper_mask(size_px: (i32, i32), paper_px: Rect, radius_px: f32, tilt_deg: f32) -> Vec<u8> {
    let (w, h) = (size_px.0.max(0) as usize, size_px.1.max(0) as usize);
    let mut out = vec![0u8; w * h * 4];
    fill_paper(&mut out, size_px, &Shape { paper_px, radius_px, tilt_deg });
    out
}

/// One piece of glass on a window: a rounded rect in window px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub paper_px: Rect,
    pub radius_px: f32,
    pub tilt_deg: f32,
}

/// The mask of every shape together.
pub fn shapes_mask(size_px: (i32, i32), shapes: &[Shape]) -> Vec<u8> {
    let (w, h) = (size_px.0.max(0) as usize, size_px.1.max(0) as usize);
    let mut out = vec![0u8; w * h * 4];
    for shape in shapes {
        fill_paper(&mut out, size_px, shape);
    }
    out
}

/// Adds `shape` to `out`: each pixel keeps the larger coverage.
fn fill_paper(out: &mut [u8], size_px: (i32, i32), shape: &Shape) {
    let p = shape.paper_px;
    if p.w <= 0 || p.h <= 0 {
        return;
    }
    let (hw, hh) = (p.w as f32 / 2.0, p.h as f32 / 2.0);
    let (cx, cy) = (p.x as f32 + hw, p.y as f32 + hh);
    let r = shape.radius_px.clamp(0.0, hw.min(hh));
    let (sin, cos) = shape.tilt_deg.to_radians().sin_cos();
    // Only the rows and columns the leaned paper can reach.
    let reach = hw.hypot(hh) + 1.0;
    let span = |c: f32, n: i32| ((c - reach).floor().max(0.0) as i32, ((c + reach).ceil() as i32).min(n));
    let (x0, x1) = span(cx, size_px.0);
    let (y0, y1) = span(cy, size_px.1);
    for y in y0..y1 {
        for x in x0..x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            // Back into the paper's own frame (the lean undone).
            let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
            let (qx, qy) = (u.abs() - (hw - r), v.abs() - (hh - r));
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            let a = ((0.5 - d).clamp(0.0, 1.0) * 255.0).round() as u8;
            let i = (y as usize * size_px.0 as usize + x as usize) * 4;
            if a > out[i + 3] {
                out[i..i + 4].copy_from_slice(&[a; 4]);
            }
        }
    }
}

/// Limits `hwnd` to `rects` (client px): clicks outside fall through. True
/// when the region was applied.
fn set_region(hwnd: HWND, rects: &[(i32, i32, i32, i32)]) -> bool {
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        let mut ok = !region.is_invalid();
        for &(l, t, r, b) in rects {
            let rect = CreateRectRgn(l, t, r, b);
            ok &= !rect.is_invalid() && CombineRgn(Some(region), Some(region), Some(rect), RGN_OR).0 != 0;
            let _ = DeleteObject(rect.into());
        }
        // The system owns the region once SetWindowRgn succeeds. No redraw:
        // nothing draws through GDI on a no-redirection window.
        if !ok || SetWindowRgn(hwnd, Some(region), false) == 0 {
            let _ = DeleteObject(region.into());
            return false;
        }
        true
    }
}

/// An empty click region: nothing takes clicks before the first frame.
pub fn clear_region(hwnd: HWND) {
    let _ = set_region(hwnd, &[]);
}

/// One live widget window: its `Live` on the shared device, where the window
/// is, the glass it was cut to and the click region it has.
pub struct Presenter {
    live: Live,
    placed: Option<((i32, i32), (i32, i32))>,
    glass: Option<((i32, i32), Vec<Shape>)>,
    region: Option<Mask>,
}

impl Presenter {
    /// Composes onto `hwnd` (made `WS_EX_NOREDIRECTIONBITMAP`) with the
    /// shared device.
    pub fn new(hwnd: HWND, size: (i32, i32)) -> Result<Presenter> {
        let live = Live::with_device(hwnd, SIZE { cx: size.0, cy: size.1 }, device()?)?;
        Ok(Presenter { live, placed: None, glass: None, region: None })
    }

    /// Shows `bgra` (premultiplied, top-down, `size`) at `origin` (desktop
    /// px) at `opacity`, the live blur cut to `shapes` (none: no glass). A
    /// failed present rebuilds the tree once before it gives up.
    pub fn show(
        &mut self,
        hwnd: HWND,
        origin: (i32, i32),
        size: (i32, i32),
        bgra: &[u8],
        opacity: f32,
        shapes: &[Shape],
    ) -> Result<()> {
        let px = SIZE { cx: size.0, cy: size.1 };
        let whole = (0, 0, size.0, size.1);
        if let Err(error) = self.live.present(bgra, px, whole, opacity) {
            self.live.rebuild(hwnd).map_err(|_| error)?;
            self.glass = None;
            self.live.present(bgra, px, whole, opacity)?;
        }
        let glass = (size, shapes.to_vec());
        if self.glass.as_ref() != Some(&glass) {
            if shapes.is_empty() {
                self.live.set_mask(None)?;
            } else {
                self.live.set_mask(Some(&shapes_mask(size, shapes)))?;
            }
            self.glass = Some(glass);
        }
        self.move_to(hwnd, origin, size);
        let region = Mask::from_bgra(bgra, size.0 as u32, size.1 as u32);
        if self.region.as_ref() != Some(&region) {
            // A region that failed is tried again by the next frame.
            self.region = set_region(hwnd, &region.rects()).then_some(region);
        }
        Ok(())
    }

    /// The window goes to `origin` at `size` (desktop px), showing the same.
    pub fn move_to(&mut self, hwnd: HWND, origin: (i32, i32), size: (i32, i32)) {
        if self.placed == Some((origin, size)) {
            return;
        }
        let moved = unsafe {
            SetWindowPos(hwnd, None, origin.0, origin.1, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE)
        };
        if moved.is_ok() {
            self.placed = Some((origin, size));
        }
    }

    /// The whole window's opacity (Tembus pandang), without drawing.
    pub fn set_opacity(&mut self, opacity: f32) {
        self.live.set_opacity(opacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(mask: &[u8], w: i32, x: i32, y: i32) -> u8 {
        mask[((y * w + x) * 4 + 3) as usize]
    }

    #[test]
    fn one_device_for_all_windows() {
        let a = match device() {
            Ok(d) => d,
            Err(e) => {
                // CI runners have no DWM composition.
                eprintln!("kaca_live: skipped, no composition here: {e}");
                return;
            }
        };
        let b = device().unwrap();
        assert!(Rc::ptr_eq(&a, &b), "one device for both windows");
        drop((a, b));
        assert!(!alive(), "the last window gone, the device is gone");
        let c = device().unwrap();
        assert!(alive());
        drop(c);
    }

    #[test]
    fn mask_is_the_paper() {
        // A 200x168 window, the paper inside a 10 px shadow margin.
        let (w, h) = (200, 168);
        let paper = Rect::new(10, 10, 180, 148);
        let mask = paper_mask((w, h), paper, 10.0, 0.0);
        assert_eq!(mask.len(), (w * h * 4) as usize);
        assert_eq!(alpha(&mask, w, 100, 84), 255, "the middle");
        assert_eq!(alpha(&mask, w, 10, 10), 0, "the outer corner pixel");
        assert_eq!(alpha(&mask, w, 189, 157), 0, "the far corner pixel");
        assert_eq!(alpha(&mask, w, 4, 84), 0, "the shadow margin");
        assert_eq!(alpha(&mask, w, 100, 163), 0, "the shadow margin below");
        assert_eq!(alpha(&mask, w, 10, 84), 255, "the straight edge is in");
        // Premultiplied: every channel is the alpha.
        let i = ((84 * w + 100) * 4) as usize;
        assert_eq!(&mask[i..i + 4], &[255, 255, 255, 255]);
        // Leaned, the corner moves: the straight edge's middle stays in.
        let leaned = paper_mask((w, h), paper, 10.0, 3.0);
        assert_eq!(alpha(&leaned, w, 100, 84), 255);
        assert_ne!(leaned, mask);
    }

    #[test]
    fn present_mode_rules() {
        use Mode::{Layered, Live};
        let table = [
            ((false, false, false), Layered),
            ((false, true, false), Layered),
            ((false, false, true), Layered),
            ((true, false, false), Live),
            ((true, true, false), Layered),
            ((true, false, true), Layered),
            ((true, true, true), Layered),
        ];
        for ((kaca, force, failed), want) in table {
            assert_eq!(present_mode(kaca, force, failed), want, "{kaca} {force} {failed}");
        }
    }
}
