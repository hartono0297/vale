//! Measuring the backdrop under Kaca widgets. Each host owns one desk: it
//! grabs once per monitor for the widgets due, keeps each widget's look (and,
//! in classic mode, its blurred backdrop cut to its window) and says which
//! widgets must be drawn again. Nothing here runs without a trigger.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::{D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1RenderTarget};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDNEXT, GWL_EXSTYLE, GetTopWindow, GetWindow, GetWindowLongPtrW, GetWindowRect, IsIconic, IsWindowVisible,
    WS_EX_LAYERED, WS_EX_TRANSPARENT,
};
use windows::core::Interface;

use crate::arrange_overlay::Canvas;
use crate::capture::Rect;
use crate::capture::win::Frozen;
use crate::theme::{Accent, Palette};
use crate::ui::glass::{self, Backdrop, Extremes, GLASS_BLUR_DEFAULT};
use crate::ui::glass_fade::{FADE_MS, fade_t};
use crate::widgets::kaca::{self, KacaBackdrop, KacaLook, Why};
use crate::widgets::sticky::{self, DipRect, Tones};

/// A shown Kaca widget the host hands to `measure`. Every rect is physical
/// px in virtual-screen coordinates.
pub struct KacaTarget {
    pub id: String,
    pub hwnd: HWND,
    /// The paper (the look is measured over it).
    pub paper_px: Rect,
    /// The whole window (the classic backdrop is cut to it).
    pub window_px: Rect,
    /// Physical px per dip on the widget's monitor.
    pub scale: f32,
    /// A window above overlaps the paper: it is not measured.
    pub covered: bool,
}

/// A grab of a screen rect with the given windows left out of it.
pub type Grab = fn(Rect, &[HWND]) -> Option<Frozen>;
/// The monitor (px) a window rect is on.
pub type MonitorOf = fn(Rect) -> Rect;
/// The top-level windows, top first, each with its rect (px) when it shows.
pub type ZOrder = Vec<(isize, Option<Rect>)>;
/// One pass over the z-order (`z_order`).
pub type Walk = fn() -> ZOrder;

/// The notch's dead-band: a re-measure redraws only past these.
const TINT_BAND: f32 = 0.02;
const WORST_BAND: f32 = 0.08;

/// Every classic backdrop cut in this process gets its own generation (the
/// painters cache the uploaded bitmap by it), across both hosts.
static GENERATION: AtomicU64 = AtomicU64::new(1);

fn next_generation() -> u64 {
    GENERATION.fetch_add(1, Ordering::Relaxed)
}

thread_local! {
    /// Per widget window of both hosts: px from its window rect in to its
    /// paper (left, top, right, bottom). The shadow margin round a note is
    /// transparent, so a neighbour covers a Kaca paper only with its own.
    static PAPER_INSET: RefCell<HashMap<isize, (i32, i32, i32, i32)>> = RefCell::new(HashMap::new());
}

/// Says where the paper of widget window `hwnd` is inside it (set by each
/// draw), or forgets it (`None`, when the window goes).
pub fn set_inset(hwnd: HWND, inset: Option<(i32, i32, i32, i32)>) {
    PAPER_INSET.with(|m| {
        let mut m = m.borrow_mut();
        match inset {
            Some(v) => m.insert(hwnd.0 as isize, v),
            None => m.remove(&(hwnd.0 as isize)),
        };
    });
}

/// What of window `h` (at `r`) can hide a backdrop: a widget's paper, any
/// other window whole.
pub fn apparent(h: isize, r: Rect) -> Rect {
    match PAPER_INSET.with(|m| m.borrow().get(&h).copied()) {
        Some((l, t, rr, b)) => Rect::new(r.x + l, r.y + t, (r.w - l - rr).max(0), (r.h - t - b).max(0)),
        None => r,
    }
}

#[derive(Default)]
struct Entry {
    /// `None` until the first measure that grabbed.
    look: Option<KacaLook>,
    /// What the look was made from, so a surface change re-runs it.
    extremes: Option<Extremes>,
    /// The last measure that tried a grab.
    last: Option<Instant>,
    backdrop: Option<KacaBackdrop>,
    /// A polarity flip fading: the look before it and when it began.
    fade: Option<(KacaLook, Instant)>,
    /// The windows over or under the paper at the last 1 s check.
    around: Option<Vec<(isize, Rect)>>,
    /// They changed, or it was covered or the grab failed, since the last
    /// measure: the next 1 s check measures it.
    pending: bool,
    /// Grabs that failed since the last one that worked or the last real
    /// trigger: one retry, then it waits for a real trigger.
    fails: u8,
}

/// The looks and classic backdrops of one host's Kaca widgets.
pub struct KacaDesk {
    entries: HashMap<String, Entry>,
    fallback: bool,
    live: bool,
    animate: bool,
    /// The island surface the smoke tints with (the looks are made for it).
    smoke: u32,
    grab: Grab,
    monitor_of: MonitorOf,
    walk: Walk,
}

/// The monitor holding the middle of `r`.
fn monitor_of(r: Rect) -> Rect {
    crate::capture::win::monitor_at((r.x + r.w / 2, r.y + r.h / 2)).0
}

/// Tests never read the screen.
#[cfg(test)]
fn no_grab(_: Rect, _: &[HWND]) -> Option<Frozen> {
    None
}

/// Tests see no windows.
#[cfg(test)]
fn no_windows() -> ZOrder {
    Vec::new()
}

impl KacaDesk {
    pub fn new() -> KacaDesk {
        #[cfg(not(test))]
        let grab: Grab = crate::capture::win::grab_region_hiding;
        #[cfg(test)]
        let grab: Grab = no_grab;
        KacaDesk::with_grab(grab, monitor_of)
    }

    pub fn with_grab(grab: Grab, monitor_of: MonitorOf) -> KacaDesk {
        #[cfg(not(test))]
        let walk: Walk = z_order;
        #[cfg(test)]
        let walk: Walk = no_windows;
        let t = crate::theme::current();
        KacaDesk {
            entries: HashMap::new(),
            fallback: false,
            live: false,
            animate: true,
            smoke: crate::theme::island(t.accent, t.surface).surface,
            grab,
            monitor_of,
            walk,
        }
    }

    #[cfg(test)]
    pub fn set_walk(&mut self, walk: Walk) {
        self.walk = walk;
    }

    /// The z-order now: one pass serves every widget of a check.
    pub fn z_order(&self) -> ZOrder {
        (self.walk)()
    }

    /// The island surface changed: every look is made again from what was
    /// measured, with no grab (the smoke's tint and so the text depend on
    /// it). The ids whose look changed.
    pub fn set_smoke(&mut self, smoke: u32) -> Vec<String> {
        if smoke == self.smoke {
            return Vec::new();
        }
        self.smoke = smoke;
        let mut out = Vec::new();
        for (id, e) in &mut self.entries {
            if let (Some(ex), Some(old)) = (e.extremes, e.look) {
                let new = kaca::look_from(ex, smoke, Some(old.polarity));
                if new != old {
                    e.look = Some(new);
                    out.push(id.clone());
                }
            }
        }
        out
    }

    /// Transparency off, high contrast or battery saver: Kaca draws as a
    /// solid paper and nothing is grabbed. True if it changed.
    pub fn set_fallback(&mut self, fallback: bool) -> bool {
        let changed = self.fallback != fallback;
        self.fallback = fallback;
        changed
    }

    /// Whether Kaca draws as a solid paper now (`set_fallback`).
    pub fn fallback(&self) -> bool {
        self.fallback
    }

    /// The windows present through composition: no backdrop is cut.
    pub fn set_live(&mut self, live: bool) {
        self.live = live;
    }

    /// Whether a polarity flip fades (otherwise it is instant).
    pub fn set_animate(&mut self, animate: bool) {
        self.animate = animate;
    }

    /// Whether widget `id` was ever handed to `measure` (and not forgotten).
    pub fn knows(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    pub fn forget(&mut self, id: &str) {
        self.entries.remove(id);
    }

    /// Every widget the desk knows.
    pub fn ids(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    /// The 1 s check saw `sig` round widget `id` (`look_around`): a change
    /// leaves it pending a `Why::WindowsChanged` measure until one runs.
    /// Whether it is pending. The first look only remembers it.
    pub fn note_around(&mut self, id: &str, sig: Vec<(isize, Rect)>) -> bool {
        let Some(e) = self.entries.get_mut(id) else { return false };
        if e.around.as_ref().is_some_and(|a| *a != sig) {
            e.pending = true;
            e.fails = 0;
        }
        e.around = Some(sig);
        e.pending
    }

    /// Measures the targets that are due for `why`: one grab per monitor
    /// over their windows, padded for the blur, with them left out of it. A
    /// failed grab keeps the old look and backdrop. The ids whose look moved
    /// past the dead-band or whose backdrop was cut again.
    pub fn measure(&mut self, why: Why, targets: &[KacaTarget], now: Instant) -> Vec<String> {
        let mut groups: Vec<(Rect, Vec<&KacaTarget>)> = Vec::new();
        for t in targets {
            let e = self.entries.entry(t.id.clone()).or_default();
            if self.fallback {
                continue;
            }
            if why != Why::WindowsChanged {
                e.fails = 0;
            }
            if !kaca::measure_due(why, e.last, now, t.covered) {
                // Covered: the 1 s check measures it once it is not.
                e.pending |= t.covered;
                continue;
            }
            let m = (self.monitor_of)(t.window_px);
            match groups.iter_mut().find(|g| g.0 == m) {
                Some(g) => g.1.push(t),
                None => groups.push((m, vec![t])),
            }
        }
        let (blur, saturate) = glass::snapshot_grade(self.live, GLASS_BLUR_DEFAULT);
        let pad = glass::pad(blur);
        let mut changed = Vec::new();
        for (monitor, group) in groups {
            let u = group.iter().skip(1).fold(group[0].window_px, |u, t| union(u, t.window_px));
            let area = Rect::new(u.x - pad, u.y - pad, u.w + 2 * pad, u.h + 2 * pad).intersect(&monitor);
            let hide: Vec<HWND> = group.iter().map(|t| t.hwnd).collect();
            let shot = if area.is_empty() { None } else { (self.grab)(area, &hide) };
            // A failed grab stays pending once: the 1 s check tries again
            // after the gap. A second failure (a locked session, the secure
            // desktop) waits for a real trigger.
            for t in &group {
                if let Some(e) = self.entries.get_mut(&t.id) {
                    e.last = Some(now);
                    e.fails = if shot.is_none() { e.fails.saturating_add(1) } else { 0 };
                    e.pending = shot.is_none() && e.fails < 2;
                }
            }
            let Some(f) = shot else { continue };
            let b = glass::build_backdrop_graded(f.bgra(), f.w(), f.h(), f.origin, blur, 0, saturate);
            for t in group {
                let p = t.paper_px;
                let ex = glass::extremes_within(&b, (p.x, p.y, p.right(), p.bottom()));
                let cut = if self.live { None } else { cut(&b, t.window_px, t.scale) };
                if self.settle(&t.id, ex, cut, now) {
                    changed.push(t.id.clone());
                }
            }
        }
        changed
    }

    /// Widget `id` measured `ex` (and `cut`, in classic mode): whether it
    /// must be drawn again.
    fn settle(&mut self, id: &str, ex: Extremes, cut: Option<KacaBackdrop>, now: Instant) -> bool {
        let (smoke, animate) = (self.smoke, self.animate);
        let Some(e) = self.entries.get_mut(id) else { return false };
        e.extremes = Some(ex);
        let recut = cut.is_some();
        if cut.is_some() {
            e.backdrop = cut;
        }
        let new = kaca::look_from(ex, smoke, e.look.map(|l| l.polarity));
        let moved = e.look.is_none_or(|old| past_band(old, new));
        if moved {
            if let Some(old) = e.look
                && old.polarity != new.polarity
            {
                e.fade = animate.then_some((old, now));
            }
            e.look = Some(new);
        }
        moved || recut
    }

    /// The tones widget `id` is drawn in and its classic backdrop: a solid
    /// paper while in fallback or in classic mode with no backdrop yet.
    pub fn paint_for(&self, id: &str, island: &Palette, accent: Accent) -> (Tones, Option<&KacaBackdrop>) {
        let e = self.entries.get(id);
        let look = self.look(id);
        let backdrop = e.and_then(|e| e.backdrop.as_ref()).filter(|_| !self.live && !self.fallback);
        (self.tones_of(&look, backdrop.is_some(), island, accent), backdrop)
    }

    fn tones_of(&self, look: &KacaLook, backdrop: bool, island: &Palette, accent: Accent) -> Tones {
        if self.fallback || (!self.live && !backdrop) {
            sticky::tones(kaca::solid_paper(look.polarity), island, accent)
        } else {
            kaca::kaca_tones(look, island, accent)
        }
    }

    /// Widget `id`'s look (smoke at the cap before its first measure).
    pub fn look(&self, id: &str) -> KacaLook {
        self.entries.get(id).and_then(|e| e.look).unwrap_or_else(kaca::unmeasured)
    }

    /// While a polarity flip of `id` fades: the tones before it, whether they
    /// were dark (`kaca::is_dark`), and how far the new look is in (0..1).
    pub fn fade_for(&self, id: &str, island: &Palette, accent: Accent, now: Instant) -> Option<(Tones, bool, f32)> {
        let e = self.entries.get(id)?;
        let (old, start) = e.fade?;
        let t = fade_t(now.saturating_duration_since(start));
        if self.fallback || t >= 1.0 {
            return None;
        }
        let backdrop = e.backdrop.is_some() && !self.live;
        Some((self.tones_of(&old, backdrop, island, accent), kaca::is_dark(&old), t))
    }

    /// Whether a flip is still fading (the owner keeps its frame clock on).
    pub fn moving(&self, now: Instant) -> bool {
        !self.fallback
            && self.entries.values().any(|e| {
                e.fade.is_some_and(|(_, s)| now.saturating_duration_since(s).as_millis() < u128::from(FADE_MS))
            })
    }
}

/// Whether `new` differs from the drawn `old` past the notch's dead-band.
fn past_band(old: KacaLook, new: KacaLook) -> bool {
    let lum = |l: KacaLook| l.worst.map(glass::luminance);
    old.polarity != new.polarity
        || (old.tint - new.tint).abs() > TINT_BAND
        || match (lum(old), lum(new)) {
            (Some(a), Some(b)) => (a - b).abs() > WORST_BAND,
            (a, b) => a.is_some() != b.is_some(),
        }
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}

/// The part of backdrop `b` under window `win`, as dip from the window's
/// top-left at `scale`. `None` when it misses.
fn cut(b: &Backdrop, win: Rect, scale: f32) -> Option<KacaBackdrop> {
    let step = (b.step.round() as i32).max(1);
    let span = |lo: i32, hi: i32, origin: i32, n: u32| {
        let a = (lo - origin).div_euclid(step).clamp(0, n as i32);
        let z = (hi - origin + step - 1).div_euclid(step).clamp(0, n as i32);
        (a, z)
    };
    let (x0, x1) = span(win.x, win.right(), b.origin.0, b.w);
    let (y0, y1) = span(win.y, win.bottom(), b.origin.1, b.h);
    if x0 >= x1 || y0 >= y1 || b.bgra.len() < (b.w * b.h * 4) as usize {
        return None;
    }
    let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for y in y0..y1 {
        let row = ((y as u32 * b.w + x0 as u32) * 4) as usize;
        bgra.extend_from_slice(&b.bgra[row..row + (w * 4) as usize]);
    }
    let dip = |v: i32| v as f32 / scale;
    Some(KacaBackdrop {
        w,
        h,
        bgra,
        dest: DipRect::new(
            dip(b.origin.0 + x0 * step - win.x),
            dip(b.origin.1 + y0 * step - win.y),
            dip((x1 - x0) * step),
            dip((y1 - y0) * step),
        ),
        generation: next_generation(),
    })
}

/// What the 1 s check makes of the windows round a paper: covered when one
/// above overlaps it, and the signature, every overlapping window above or
/// below with its rect (a pinned widget follows what moves under it). The
/// `island`'s window is left out: it is mostly transparent.
pub fn look_around(
    paper: Rect,
    island: isize,
    above: &[(isize, Rect)],
    below: &[(isize, Rect)],
) -> (bool, Vec<(isize, Rect)>) {
    let over = |r: &Rect| !paper.intersect(r).is_empty();
    let rects: Vec<Rect> = above.iter().filter(|(h, _)| *h != island).map(|(_, r)| *r).collect();
    let covered = kaca::covered(paper, &rects);
    let sig = above.iter().chain(below).filter(|(h, r)| *h != island && over(r)).copied().collect();
    (covered, sig)
}

/// Whether a window above (other than the `island`) covers `paper`, and
/// the signature of the windows round it (`look_around`), for the widget
/// window `hwnd` in `order`.
pub fn around(order: &[(isize, Option<Rect>)], hwnd: HWND, island: HWND, paper: Rect) -> (bool, Vec<(isize, Rect)>) {
    let (above, below) = split(order, hwnd.0 as isize);
    look_around(paper, island.0 as isize, &above, &below)
}

/// The windows that show above and below `hwnd` in `order`, as much of each
/// as can hide a backdrop (`apparent`). Nothing round a window not in it.
fn split(order: &[(isize, Option<Rect>)], hwnd: isize) -> (Vec<(isize, Rect)>, Vec<(isize, Rect)>) {
    let Some(at) = order.iter().position(|(h, _)| *h == hwnd) else {
        return (Vec::new(), Vec::new());
    };
    let shown = |part: &[(isize, Option<Rect>)]| part.iter().filter_map(|(h, r)| r.map(|r| (*h, apparent(*h, r)))).collect();
    (shown(&order[..at]), shown(&order[at + 1..]))
}

/// Every top-level window, top first, with its rect when it shows: visible,
/// not cloaked, not minimised, not a click-through overlay (px, the visible
/// frame).
#[cfg_attr(test, allow(dead_code))]
pub fn z_order() -> ZOrder {
    let mut out = Vec::new();
    let mut at = unsafe { GetTopWindow(None) };
    while let Ok(h) = at {
        if h.is_invalid() {
            break;
        }
        out.push((h.0 as isize, shown_rect(h)));
        at = unsafe { GetWindow(h, GW_HWNDNEXT) };
    }
    out
}

/// A layered window that lets clicks through (`WS_EX_TRANSPARENT`): a GPU or
/// game overlay, a screen dimmer. It does not count as over a widget.
fn click_through(ex_style: u32) -> bool {
    let both = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
    ex_style & both == both
}

#[cfg_attr(test, allow(dead_code))]
fn shown_rect(hwnd: HWND) -> Option<Rect> {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        if click_through(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32) {
            return None;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32).is_ok()
            && cloaked != 0
        {
            return None;
        }
        let mut r = RECT::default();
        let framed = DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32);
        if framed.is_err() {
            GetWindowRect(hwnd, &mut r).ok()?;
        }
        Some(Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top))
    }
}

/// What `f` draws on `canvas` cleared to transparent, with no window:
/// premultiplied BGRA, top-down. `None` when GDI or Direct2D fails.
pub(crate) fn render(canvas: &Canvas, f: impl FnOnce(&Canvas)) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GdiFlush, SelectObject,
    };
    let size = canvas.size();
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size.0,
            biHeight: -size.1,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let previous = SelectObject(dc, dib.into());
        let (rt, _, _) = canvas.parts();
        let bounds = RECT { left: 0, top: 0, right: size.0, bottom: size.1 };
        let mut out = None;
        if rt.BindDC(dc, &bounds).is_ok() {
            rt.BeginDraw();
            rt.Clear(Some(&crate::shot_edit::gfx::color(0, 0.0)));
            f(canvas);
            if rt.EndDraw(None, None).is_ok() {
                let _ = GdiFlush();
                out = Some(std::slice::from_raw_parts(bits as *const u8, (size.0 * size.1 * 4) as usize).to_vec());
            }
        }
        SelectObject(dc, previous);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(dc);
        out
    }
}

/// Draws `px` (premultiplied BGRA the canvas's size) as the whole frame, on
/// a canvas cleared to transparent.
pub(crate) fn draw_pixels(canvas: &Canvas, px: &[u8]) {
    let (w, h) = canvas.size();
    let (rt, _, _) = canvas.parts();
    let Ok(rt) = rt.cast::<ID2D1RenderTarget>() else { return };
    if let Ok(bmp) = crate::shot_edit::gfx::bitmap(&rt, w as u32, h as u32, px) {
        let dest = D2D_RECT_F { left: 0.0, top: 0.0, right: w as f32, bottom: h as f32 };
        unsafe { rt.DrawBitmap(&bmp, Some(&dest), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None) };
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use super::*;
    use crate::theme::{Surface, island};
    use crate::ui::glass::Polarity;
    use crate::widgets::kaca::{kaca_tones, look_from, solid_paper};
    use crate::widgets::sticky::{self, Paper};

    thread_local! {
        static GRABS: Cell<usize> = const { Cell::new(0) };
        static AREA: Cell<Option<Rect>> = const { Cell::new(None) };
        static GREY: Cell<u8> = const { Cell::new(255) };
    }

    fn grabs() -> usize {
        GRABS.with(Cell::get)
    }

    /// A frame of `r` whose pixel at virtual (x, y) is the grey `at` gives.
    fn frame(r: Rect, at: impl Fn(i32, i32) -> u8) -> Frozen {
        let mut bgra = Vec::with_capacity((r.w * r.h * 4) as usize);
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let g = at(x, y);
                bgra.extend_from_slice(&[g, g, g, 255]);
            }
        }
        Frozen::new(r.w as u32, r.h as u32, (r.x, r.y), bgra)
    }

    fn counted(r: Rect) {
        GRABS.with(|c| c.set(c.get() + 1));
        AREA.with(|a| a.set(Some(r)));
    }

    fn grab_grey(r: Rect, _: &[HWND]) -> Option<Frozen> {
        counted(r);
        let g = GREY.with(Cell::get);
        Some(frame(r, |_, _| g))
    }

    /// The left monitor's left half black, the rest white.
    fn grab_halves(r: Rect, _: &[HWND]) -> Option<Frozen> {
        counted(r);
        Some(frame(r, |x, _| if x < -960 { 0 } else { 255 }))
    }

    /// Black left of x 240, the grey right of it.
    fn grab_split(r: Rect, _: &[HWND]) -> Option<Frozen> {
        counted(r);
        let g = GREY.with(Cell::get);
        Some(frame(r, |x, _| if x < 240 { 0 } else { g }))
    }

    fn grab_none(r: Rect, _: &[HWND]) -> Option<Frozen> {
        counted(r);
        None
    }

    fn primary(_: Rect) -> Rect {
        Rect::new(0, 0, 1920, 1080)
    }

    fn left_monitor(_: Rect) -> Rect {
        Rect::new(-1920, -200, 1920, 1080)
    }

    fn pal() -> Palette {
        island(Accent::Sage, Surface::Espresso)
    }

    fn desk(grab: Grab) -> KacaDesk {
        GRABS.with(|c| c.set(0));
        let mut d = KacaDesk::with_grab(grab, primary);
        d.set_smoke(pal().surface);
        d
    }

    fn grey(g: u8) {
        GREY.with(|c| c.set(g));
    }

    /// A 280 x 248 px window at (x, y) with a 240 x 208 paper 20 px in.
    fn target(id: &str, x: i32, y: i32) -> KacaTarget {
        KacaTarget {
            id: id.to_owned(),
            hwnd: HWND(std::ptr::null_mut()),
            paper_px: Rect::new(x + 20, y + 20, 240, 208),
            window_px: Rect::new(x, y, 280, 248),
            scale: 1.0,
            covered: false,
        }
    }

    fn polarity(d: &KacaDesk, id: &str) -> Polarity {
        let t = d.paint_for(id, &pal(), Accent::Sage).0;
        if t.glass.expect("glass tones").tint_rgb == Polarity::Frost.tint_rgb(pal().surface) {
            Polarity::Frost
        } else {
            Polarity::Smoke
        }
    }

    #[test]
    fn covered_target_keeps_last_look() {
        let mut d = desk(grab_grey);
        let now = Instant::now();
        grey(255);
        assert_eq!(d.measure(Why::Shown, &[target("a", 100, 100)], now), vec!["a".to_owned()]);
        assert_eq!(polarity(&d, "a"), Polarity::Frost);
        let before = d.paint_for("a", &pal(), Accent::Sage).0;
        // Covered: a dark window over it is never measured.
        grey(0);
        let covered = KacaTarget { covered: true, ..target("a", 100, 100) };
        for why in [Why::Shown, Why::MoveEnd, Why::Settings, Why::Display] {
            assert!(d.measure(why, std::slice::from_ref(&covered), now + Duration::from_secs(9)).is_empty());
        }
        assert_eq!(grabs(), 1, "no grab while covered");
        assert_eq!(d.paint_for("a", &pal(), Accent::Sage).0, before);
    }

    #[test]
    fn failed_grab_keeps_look_and_backdrop() {
        let mut d = desk(grab_grey);
        let now = Instant::now();
        grey(255);
        d.measure(Why::Shown, &[target("a", 100, 100)], now);
        let (tones, b) = d.paint_for("a", &pal(), Accent::Sage);
        let generation = b.expect("a classic backdrop").generation;
        d.grab = grab_none;
        assert!(d.measure(Why::MoveEnd, &[target("a", 100, 100)], now).is_empty());
        assert_eq!(grabs(), 2, "it did try");
        let (after, b) = d.paint_for("a", &pal(), Accent::Sage);
        assert_eq!(after, tones);
        assert_eq!(b.map(|b| b.generation), Some(generation));
    }

    #[test]
    fn fallback_paints_solid_paper() {
        let mut d = desk(grab_grey);
        let now = Instant::now();
        grey(255);
        d.measure(Why::Shown, &[target("light", 100, 100)], now);
        grey(0);
        d.measure(Why::Shown, &[target("dark", 600, 100)], now);
        assert!(d.set_fallback(true));
        assert!(!d.set_fallback(true), "no change the second time");
        let p = pal();
        let (t, b) = d.paint_for("light", &p, Accent::Sage);
        assert_eq!(t, sticky::tones(Paper::Krem, &p, Accent::Sage));
        assert!(b.is_none());
        let (t, b) = d.paint_for("dark", &p, Accent::Sage);
        assert_eq!(t, sticky::tones(Paper::Gelap, &p, Accent::Sage));
        assert!(b.is_none());
        // No grabs under the fallback.
        assert!(d.measure(Why::Settings, &[target("light", 100, 100)], now).is_empty());
        assert_eq!(grabs(), 2);
        assert!(d.set_fallback(false));
        assert!(d.paint_for("light", &p, Accent::Sage).0.glass.is_some());
    }

    #[test]
    fn classic_without_backdrop_paints_solid() {
        let d = desk(grab_grey);
        let p = pal();
        // Never measured: smoke, so Gelap.
        let (t, b) = d.paint_for("new", &p, Accent::Sage);
        assert_eq!(t, sticky::tones(solid_paper(Polarity::Smoke), &p, Accent::Sage));
        assert!(b.is_none());
        // Live mode has no backdrop and draws glass.
        let mut d = desk(grab_grey);
        d.set_live(true);
        let (t, b) = d.paint_for("new", &p, Accent::Sage);
        assert!(t.glass.is_some());
        assert!(b.is_none());
    }

    #[test]
    fn second_monitor_rects_map_right() {
        GRABS.with(|c| c.set(0));
        let mut d = KacaDesk::with_grab(grab_halves, left_monitor);
        d.set_smoke(pal().surface);
        // At scale 1.5 on a monitor at (-1920, -200): one note in the black
        // half, one in the white half, both away from the middle.
        let at = |id: &str, x: i32| KacaTarget {
            scale: 1.5,
            ..target(id, x, -100)
        };
        let (black, white) = (at("black", -1800), at("white", -600));
        let changed = d.measure(Why::Display, &[black, white], Instant::now());
        assert_eq!(changed.len(), 2);
        assert_eq!(grabs(), 1);
        let area = AREA.with(Cell::get).expect("grabbed");
        let monitor = left_monitor(area);
        assert_eq!(area.intersect(&monitor), area, "the grab stays on the monitor");
        assert_eq!(polarity(&d, "black"), Polarity::Smoke);
        assert_eq!(polarity(&d, "white"), Polarity::Frost);
        // The backdrop covers the window, in dip at 1.5.
        let b = d.paint_for("black", &pal(), Accent::Sage).1.expect("backdrop");
        assert!(b.dest.x <= 0.0 && b.dest.y <= 0.0, "{:?}", b.dest);
        assert!(b.dest.right() >= 280.0 / 1.5 && b.dest.bottom() >= 248.0 / 1.5, "{:?}", b.dest);
        assert!(b.dest.w <= 280.0 / 1.5 + 4.0, "{:?}", b.dest);
        assert!(b.bgra.chunks(4).all(|p| p[0] < 128), "the black note's own pixels");
    }

    #[test]
    fn one_grab_per_monitor() {
        let mut d = desk(grab_grey);
        grey(255);
        let changed = d.measure(Why::Shown, &[target("a", 100, 100), target("b", 900, 500)], Instant::now());
        assert_eq!(changed.len(), 2);
        assert_eq!(grabs(), 1);
    }

    #[test]
    fn backdrop_generations_are_process_wide() {
        let (mut a, mut b) = (desk(grab_grey), desk(grab_grey));
        grey(200);
        let now = Instant::now();
        a.measure(Why::Shown, &[target("x", 100, 100)], now);
        b.measure(Why::Shown, &[target("x", 100, 100)], now);
        let ga = a.paint_for("x", &pal(), Accent::Sage).1.expect("a").generation;
        let gb = b.paint_for("x", &pal(), Accent::Sage).1.expect("b").generation;
        assert_ne!(ga, gb);
        a.measure(Why::MoveEnd, &[target("x", 100, 100)], now);
        let again = a.paint_for("x", &pal(), Accent::Sage).1.expect("a").generation;
        assert!(again != ga && again != gb, "a re-cut is a new generation");
    }

    #[test]
    fn small_change_is_not_a_change() {
        // Two greys close together whose tints differ by at most 0.02, with
        // the same polarity and nearly the same worst pixel.
        let smoke = pal().surface;
        let flat = |g: u8| {
            let c = u32::from(g) * 0x010101;
            crate::ui::glass::Extremes { darkest: c, lightest: c }
        };
        let (g0, g1) = (0..=200u8)
            .flat_map(|g| (1..=8u8).map(move |k| (g, g + k)))
            .find(|&(a, b)| {
                let la = look_from(flat(a), smoke, None);
                let lb = look_from(flat(b), smoke, Some(la.polarity));
                let d = (la.tint - lb.tint).abs();
                let lum = |l: crate::widgets::kaca::KacaLook| crate::ui::glass::luminance(l.worst.unwrap_or(0));
                la.polarity == lb.polarity && d > 0.0 && d <= 0.02 && (lum(la) - lum(lb)).abs() <= 0.08
            })
            .expect("a pair of greys");
        let mut d = desk(grab_grey);
        d.set_live(true);
        let now = Instant::now();
        grey(g0);
        assert_eq!(d.measure(Why::Shown, &[target("a", 100, 100)], now).len(), 1);
        grey(g1);
        assert!(d.measure(Why::MoveEnd, &[target("a", 100, 100)], now).is_empty());
        let flipped = if polarity(&d, "a") == Polarity::Smoke { (255, Polarity::Frost) } else { (0, Polarity::Smoke) };
        grey(flipped.0);
        assert_eq!(d.measure(Why::MoveEnd, &[target("a", 100, 100)], now), vec!["a".to_owned()]);
        assert_eq!(polarity(&d, "a"), flipped.1);
    }

    #[test]
    fn a_flip_fades_only_with_animation() {
        for animate in [true, false] {
            let mut d = desk(grab_grey);
            d.set_live(true);
            d.set_animate(animate);
            let now = Instant::now();
            grey(0);
            d.measure(Why::Shown, &[target("a", 100, 100)], now);
            assert!(d.fade_for("a", &pal(), Accent::Sage, now).is_none(), "the first look does not fade");
            grey(255);
            d.measure(Why::MoveEnd, &[target("a", 100, 100)], now);
            let fade = d.fade_for("a", &pal(), Accent::Sage, now + Duration::from_millis(60));
            assert_eq!(fade.is_some(), animate);
            assert_eq!(d.moving(now + Duration::from_millis(60)), animate);
            if let Some((old, dark, t)) = fade {
                assert!(t > 0.0 && t < 1.0);
                assert!(dark, "it was smoke");
                assert_eq!(old.title, Polarity::Smoke.ink());
            }
            assert!(d.fade_for("a", &pal(), Accent::Sage, now + Duration::from_millis(400)).is_none());
            assert!(!d.moving(now + Duration::from_millis(400)));
        }
    }

    #[test]
    fn surface_change_reruns_the_look_without_a_grab() {
        let plum = island(Accent::Sage, Surface::Plum);
        let now = Instant::now();
        // Black beside a grey that is smoke on both surfaces, with a tint
        // that depends on the surface (it is judged on the grey).
        let split = |g: u8| crate::ui::glass::Extremes { darkest: 0, lightest: u32::from(g) * 0x010101 };
        let g = (0..=255u8)
            .find(|&g| {
                let a = look_from(split(g), pal().surface, None);
                let b = look_from(split(g), plum.surface, None);
                a.polarity == Polarity::Smoke && b.polarity == Polarity::Smoke && b != a
            })
            .expect("a grey whose smoke look follows the surface");
        grey(g);
        let mut d = desk(grab_split);
        d.set_live(true);
        d.measure(Why::Shown, &[target("a", 100, 100)], now);
        let on_espresso = d.paint_for("a", &pal(), Accent::Sage).0;
        let n = grabs();
        assert_eq!(d.set_smoke(plum.surface), vec!["a".to_owned()]);
        assert_eq!(grabs(), n, "no grab");
        let rerun = d.paint_for("a", &plum, Accent::Sage).0;
        // The same as measuring on Plum to begin with.
        let mut fresh = desk(grab_split);
        fresh.set_live(true);
        fresh.set_smoke(plum.surface);
        fresh.measure(Why::Shown, &[target("a", 100, 100)], now);
        assert_eq!(rerun, fresh.paint_for("a", &plum, Accent::Sage).0);
        assert_ne!(rerun, on_espresso);
        assert_eq!(rerun, kaca_tones(&look_from(split(g), plum.surface, Some(Polarity::Smoke)), &plum, Accent::Sage));
        assert!(d.set_smoke(plum.surface).is_empty(), "no change the second time");
    }

    #[test]
    fn the_signature_follows_overlapping_windows_above_and_below() {
        let paper = Rect::new(100, 100, 240, 208);
        let over = (1, Rect::new(300, 150, 100, 100));
        let away = (2, Rect::new(800, 800, 100, 100));
        let under = (3, Rect::new(50, 50, 120, 120));
        let (covered, sig) = look_around(paper, 0, &[away], &[under]);
        assert!(!covered, "only a window above covers");
        assert_eq!(sig, vec![under]);
        let (covered, sig) = look_around(paper, 0, &[over, away], &[]);
        assert!(covered);
        assert_eq!(sig, vec![over]);
        // A window below that moves changes it; one that does not overlap does not.
        let moved = (3, Rect::new(60, 50, 120, 120));
        assert_ne!(look_around(paper, 0, &[], &[under]).1, look_around(paper, 0, &[], &[moved]).1);
        let far = (4, Rect::new(900, 900, 50, 50));
        let farther = (4, Rect::new(950, 900, 50, 50));
        assert_eq!(look_around(paper, 0, &[], &[under, far]).1, look_around(paper, 0, &[], &[under, farther]).1);
    }

    #[test]
    fn the_island_never_covers() {
        // The island's window is mostly transparent: over the paper it
        // neither covers it nor counts in the signature.
        let paper = Rect::new(1024, 96, 240, 208);
        let island = (7, Rect::new(650, 0, 620, 330));
        let (covered, sig) = look_around(paper, 7, &[island], &[]);
        assert!(!covered);
        assert!(sig.is_empty());
        let other = (8, Rect::new(650, 0, 620, 330));
        assert!(look_around(paper, 7, &[island, other], &[]).0, "any other window still covers");
    }

    #[test]
    fn a_widget_covered_at_its_trigger_is_measured_once_uncovered() {
        let mut d = desk(grab_grey);
        grey(255);
        let now = Instant::now();
        let sig = vec![(5, Rect::new(0, 0, 50, 50))];
        let covered = KacaTarget { covered: true, ..target("a", 100, 100) };
        assert!(d.measure(Why::Shown, std::slice::from_ref(&covered), now).is_empty());
        assert_eq!(grabs(), 0);
        // Still covered: the checks keep it pending but do not measure it.
        for k in 1..4 {
            let at = now + Duration::from_secs(k);
            assert!(d.note_around("a", sig.clone()), "pending while covered");
            d.measure(Why::WindowsChanged, std::slice::from_ref(&covered), at);
        }
        assert_eq!(grabs(), 0);
        // Uncovered, the signature unchanged: the next check measures it once.
        let at = now + Duration::from_secs(4);
        assert!(d.note_around("a", sig.clone()));
        assert_eq!(d.measure(Why::WindowsChanged, &[target("a", 100, 100)], at), vec!["a".to_owned()]);
        assert_eq!(grabs(), 1);
        for _ in 0..4 {
            assert!(!d.note_around("a", sig.clone()), "measured: no longer pending");
        }
        assert_eq!(grabs(), 1);
    }

    #[test]
    fn a_failed_grab_is_retried_by_the_next_check() {
        let mut d = desk(grab_none);
        let now = Instant::now();
        let sig = Vec::new();
        assert!(d.measure(Why::Shown, &[target("a", 100, 100)], now).is_empty());
        assert_eq!(grabs(), 1);
        assert!(d.note_around("a", sig.clone()), "the failed grab left it pending");
        // The retry keeps the gap after the try that failed.
        d.measure(Why::WindowsChanged, &[target("a", 100, 100)], now + Duration::from_secs(1));
        assert_eq!(grabs(), 1);
        d.grab = grab_grey;
        grey(255);
        assert!(d.note_around("a", sig.clone()));
        let changed = d.measure(Why::WindowsChanged, &[target("a", 100, 100)], now + Duration::from_secs(2));
        assert_eq!(changed, vec!["a".to_owned()]);
        assert_eq!(grabs(), 2);
        assert!(!d.note_around("a", sig), "measured: no longer pending");
    }

    #[test]
    fn a_neighbour_covers_only_through_its_paper() {
        let paper = Rect::new(100, 100, 240, 208);
        // A note above with 20 px of shadow margin round its paper: its
        // window reaches 10 px into this paper, its paper stops 10 px short.
        set_inset(HWND(4242 as *mut _), Some((20, 20, 20, 20)));
        let near = Rect::new(330, 100, 280, 248);
        assert!(!look_around(paper, 0, &[(4242, apparent(4242, near))], &[]).0);
        // 30 px further left its paper overlaps.
        let over = Rect::new(300, 100, 280, 248);
        assert!(look_around(paper, 0, &[(4242, apparent(4242, over))], &[]).0);
        // Any other window counts whole.
        assert!(look_around(paper, 0, &[(4243, apparent(4243, near))], &[]).0);
        set_inset(HWND(4242 as *mut _), None);
        assert_eq!(apparent(4242, near), near, "cleared with its window");
    }

    #[test]
    fn one_z_order_splits_round_each_widget() {
        let r = |x: i32| Rect::new(x, 0, 10, 10);
        // Top first: 1 shows, 2 does not, the widget 5, then 3.
        let order = vec![(1, Some(r(1))), (2, None), (5, Some(r(5))), (3, Some(r(3)))];
        assert_eq!(split(&order, 5), (vec![(1, r(1))], vec![(3, r(3))]));
        assert_eq!(split(&order, 1), (vec![], vec![(5, r(5)), (3, r(3))]));
        assert_eq!(split(&order, 9), (vec![], vec![]), "a window not in it has nothing round it");
    }

    #[test]
    fn a_click_through_overlay_hides_nothing() {
        use windows::Win32::UI::WindowsAndMessaging::{WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT};
        assert!(click_through(WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_TOPMOST.0));
        assert!(!click_through(WS_EX_LAYERED.0), "a layered window that takes clicks");
        assert!(!click_through(WS_EX_TRANSPARENT.0), "transparent alone is not see-through");
        assert!(!click_through(0));
    }

    #[test]
    fn a_grab_that_keeps_failing_waits_for_a_real_trigger() {
        let mut d = desk(grab_none);
        let now = Instant::now();
        let at = |s: u64| now + Duration::from_secs(s);
        let t = [target("a", 100, 100)];
        let sig = Vec::new();
        d.measure(Why::Shown, &t, now);
        assert!(d.note_around("a", sig.clone()), "one retry");
        d.measure(Why::WindowsChanged, &t, at(2));
        assert_eq!(grabs(), 2);
        for _ in 0..10 {
            assert!(!d.note_around("a", sig.clone()), "then it waits");
        }
        // A changed signature is a real trigger: a try and one retry.
        let moved = vec![(9, Rect::new(0, 0, 400, 400))];
        assert!(d.note_around("a", moved.clone()));
        d.measure(Why::WindowsChanged, &t, at(4));
        assert!(d.note_around("a", moved.clone()), "its retry");
        d.measure(Why::WindowsChanged, &t, at(6));
        assert_eq!(grabs(), 4);
        assert!(!d.note_around("a", moved.clone()));
        // So is a settings change.
        d.measure(Why::Settings, &t, at(7));
        assert_eq!(grabs(), 5);
        assert!(d.note_around("a", moved), "one retry after it");
    }
}
