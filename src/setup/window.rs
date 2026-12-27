//! The setup window: a borderless Win32 window drawn with Direct2D from what
//! `layout` and `motion` return. It paints on input, a resize, a DPI change,
//! and while an animation runs (a frame clock that exists only then); a
//! one-shot timer turns the happy face back.
//!
//! State lives in this module's `thread_local!` (`WIN`). The window
//! procedure never calls into `App`: what the user did goes to the island as
//! `setup::Event`s (`post_event`), after the state is no longer borrowed.

use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_FLAT,
    D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_DASH, D2D1_DASH_STYLE_SOLID,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS,
    D2D1_LINE_JOIN_ROUND, D2D1_PRESENT_OPTIONS_IMMEDIATELY, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE, D2D1CreateFactory,
    ID2D1Factory, ID2D1HwndRenderTarget, ID2D1Layer, ID2D1PathGeometry, ID2D1RenderTarget,
    ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_WEIGHT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromRect, PAINTSTRUCT, ScreenToClient,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DROPSHADOW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, HTCAPTION,
    HTCLIENT, IDC_ARROW, IsIconic, KillTimer, LoadCursorW, LoadIconW, PostMessageW,
    RegisterClassExW, SIZE_MINIMIZED, SIZE_RESTORED, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE,
    SWP_NOZORDER, SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW, ShowWindow,
    WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_PAINT,
    WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_EX_APPWINDOW, WS_MINIMIZEBOX, WS_POPUP,
    WS_SYSMENU,
};
use windows::core::{Error, HSTRING, PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use super::desk;
use super::layout::{self, Hit, Ink, Layout, Rect, Screen, State, TITLE_H, WIN_H, WIN_W};
use super::motion::{self, Frame, Motion};
use super::{Event, OpenArgs, effective_dpi, place, post_event};
use crate::app::client_animations_on;
use crate::config::{Style, UiFont};
use crate::i18n::{self, Key, text};
use crate::shortcuts::page_icon;
use crate::theme::{CatAccessory, Coat, Mascot, Surface, WindowPalette};
use crate::ui::cat_style::CatLook;
use crate::ui::fonts::{Face, Role};
use crate::ui::frame_clock::{FrameClock, WM_APP_FRAME};
use crate::ui::icons::IconSet;
use crate::ui::mascot3d;
use crate::ui::robot::{Expr, Pose, RobotPainter};
use crate::ui::settings_controls::{mix, primary_fill, tag_colors};
use crate::ui::settings_window::Rc;

const CLASS: PCWSTR = w!("ValeSetup");
/// One-shot timer id (window-local) that reverts the mascot's happy face to idle.
const TIMER_FACE: usize = 1;
/// Max cached notch geometries (fill, dark outline, focus ring, plus spare slots).
const NOTCH_GEOM_CAP: usize = 6;

/// The desk behind the notch and the card (the mockup's `--desk`).
const DESK_LIGHT: u32 = 0xE8DED1;
const DESK_DARK: u32 = 0x120E0B;
/// The card's soft shadow colour (`rgba(23,18,15)` in the mockup).
const SHADOW: u32 = 0x17120F;
/// The shape pictures' wallpaper (the mockup's `--wall`).
const WALL: u32 = 0x55606B;
/// The text on the desk notch and the island-coloured tip badges (the mockup's `--isl-tx`).
const ISLAND_TEXT: u32 = 0xF4EDE4;
/// The close button's hover, as on Windows' own caption.
const CLOSE_HOVER: u32 = 0xE81123;

/// A weight the UI font has embedded: headings 600, other bold text 500.
fn weight(size: f32, bold: bool) -> u16 {
    match (bold, size >= 18.0) {
        (false, _) => 400,
        (true, true) => 600,
        (true, false) => 500,
    }
}

/// The text formats of the UI font and the widths measured with them, so
/// `layout` measures exactly what is drawn.
struct Fonts {
    dwrite: IDWriteFactory,
    face: Face,
    formats: RefCell<HashMap<(u32, u16), IDWriteTextFormat>>,
    widths: RefCell<HashMap<(String, u32, bool), f32>>,
}

impl Fonts {
    fn new(ui: UiFont) -> Result<Fonts> {
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let face = Face::for_role_in(&dwrite, Role::Text, ui);
        Ok(Fonts {
            dwrite,
            face,
            formats: RefCell::new(HashMap::new()),
            widths: RefCell::new(HashMap::new()),
        })
    }

    /// One line, centred vertically in its box, cut with an ellipsis.
    fn format(&self, size: f32, bold: bool) -> Result<IDWriteTextFormat> {
        let key = ((size * 4.0).round() as u32, weight(size, bold));
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        let format = self.face.format(&self.dwrite, DWRITE_FONT_WEIGHT(i32::from(key.1)), size)?;
        unsafe {
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let ellipsis = self.dwrite.CreateEllipsisTrimmingSign(&format)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            format.SetTrimming(&trimming, &ellipsis)?;
        }
        self.formats.borrow_mut().insert(key, format.clone());
        Ok(format)
    }

    fn layout(&self, s: &str, size: f32, bold: bool, w: f32, h: f32) -> Result<IDWriteTextLayout> {
        let wide: Vec<u16> = s.encode_utf16().collect();
        let format = self.format(size, bold)?;
        unsafe { self.dwrite.CreateTextLayout(&wide, &format, w.max(0.0), h.max(0.0)) }
    }

    /// `s` on one line, in dip.
    fn width(&self, s: &str, size: f32, bold: bool) -> f32 {
        let key = (s.to_owned(), (size * 4.0).round() as u32, bold);
        if let Some(w) = self.widths.borrow().get(&key) {
            return *w;
        }
        let w = self
            .layout(s, size, bold, 4096.0, 64.0)
            .ok()
            .and_then(|l| unsafe {
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&mut m).ok()?;
                Some(m.widthIncludingTrailingWhitespace.ceil())
            })
            // Generous when DirectWrite fails, so the layout still fits.
            .unwrap_or_else(|| s.chars().count() as f32 * size * 0.7);
        self.widths.borrow_mut().insert(key, w);
        w
    }

    fn lay_out(&self, s: &State) -> Layout {
        layout::layout(s, &|t, size, bold| self.width(t, size, bold))
    }
}

struct Target {
    rt: ID2D1HwndRenderTarget,
    brush: ID2D1SolidColorBrush,
    layer: ID2D1Layer,
}

fn fbits(v: f32) -> u32 {
    if v == 0.0 { 0 } else { v.to_bits() }
}

/// Rounds a remaining duration up to whole milliseconds (at least 1 ms) for
/// `SetTimer`, so the timer never fires slightly before the deadline.
fn ceil_ms(d: Duration) -> u32 {
    let ms = d.as_millis() + u128::from(d.subsec_nanos() % 1_000_000 != 0);
    ms.clamp(1, u128::from(u32::MAX)) as u32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FaceTimerOp {
    Keep,
    Set(u32),
    Kill,
}

/// Decides whether `TIMER_FACE` needs `SetTimer`, `KillTimer`, or nothing,
/// avoiding redundant timer syscalls on every frame of an animation.
fn face_timer_op(
    armed: Option<Instant>,
    want_rem: Option<Duration>,
    now: Instant,
) -> (Option<Instant>, FaceTimerOp) {
    match want_rem {
        None => match armed {
            Some(_) => (None, FaceTimerOp::Kill),
            None => (None, FaceTimerOp::Keep),
        },
        Some(rem) => {
            let want = now + rem;
            let same = armed.is_some_and(|prev| {
                prev.max(want).saturating_duration_since(prev.min(want)) < Duration::from_millis(1)
            });
            if same {
                (armed, FaceTimerOp::Keep)
            } else {
                (Some(want), FaceTimerOp::Set(ceil_ms(rem)))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct NotchGeomKey([u32; 6]);

impl NotchGeomKey {
    fn new(r: Rect, top_r: f32, bot_r: f32) -> Self {
        Self([fbits(r.x), fbits(r.y), fbits(r.w), fbits(r.h), fbits(top_r), fbits(bot_r)])
    }
}

/// Small LRU cache of device-independent notch path geometries, keyed on rect
/// and corner radii, so 60 fps animations that leave the notch still do not
/// rebuild the fill, dark outline and focus ring each frame.
struct NotchGeomCache {
    entries: Vec<(NotchGeomKey, ID2D1PathGeometry)>,
}

impl NotchGeomCache {
    fn new() -> Self {
        Self { entries: Vec::with_capacity(NOTCH_GEOM_CAP) }
    }

    fn get(
        &mut self,
        d2d: &ID2D1Factory,
        r: Rect,
        top_r: f32,
        bot_r: f32,
    ) -> Result<ID2D1PathGeometry> {
        let key = NotchGeomKey::new(r, top_r, bot_r);
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            if pos + 1 < self.entries.len() {
                let item = self.entries.remove(pos);
                self.entries.push(item);
            }
            return Ok(self.entries.last().expect("present").1.clone());
        }
        let geom = notch_geometry(d2d, r, top_r, bot_r)?;
        if self.entries.len() >= NOTCH_GEOM_CAP {
            self.entries.remove(0);
        }
        self.entries.push((key, geom.clone()));
        Ok(geom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum TextAlign {
    Leading,
    Center,
    Trailing,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct TextKey {
    text: String,
    size: u32,
    bold: bool,
    w: u32,
    h: u32,
    align: TextAlign,
}

/// Per-`Layout` cache of DirectWrite text layouts (cleared whenever `set_state`
/// builds a new `Layout`), avoiding 20-40 `CreateTextLayout` calls every frame.
struct TextLayoutCache {
    entries: HashMap<TextKey, IDWriteTextLayout>,
}

impl TextLayoutCache {
    fn new() -> Self {
        Self { entries: HashMap::new() }
    }

    fn clear(&mut self) {
        self.entries.clear();
    }

    fn get(
        &mut self,
        fonts: &Fonts,
        text: &str,
        size: f32,
        bold: bool,
        w: f32,
        h: f32,
        align: TextAlign,
    ) -> Result<IDWriteTextLayout> {
        let key = TextKey {
            text: text.to_owned(),
            size: (size * 4.0).round() as u32,
            bold,
            w: fbits(w),
            h: fbits(h),
            align,
        };
        if let Some(tl) = self.entries.get(&key) {
            return Ok(tl.clone());
        }
        let tl = fonts.layout(text, size, bold, w, h)?;
        match align {
            TextAlign::Leading => {}
            TextAlign::Center => unsafe {
                let _ = tl.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            },
            TextAlign::Trailing => unsafe {
                let _ = tl.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
            },
        }
        self.entries.insert(key, tl.clone());
        Ok(tl)
    }
}

/// Starts the opening animations for `s` when the window first appears.
fn opening_motion(s: &State, on: bool, now: Instant) -> Motion {
    let mut motion = Motion::new(on);
    let cur = still_frame(s);
    for a in motion::changes(None, s, &cur) {
        motion.start(a, now);
    }
    motion
}

struct Win {
    hwnd: HWND,
    island: Option<HWND>,
    state: State,
    layout: Layout,
    motion: Motion,
    clock: Option<FrameClock>,
    /// Deadline currently armed on `TIMER_FACE`, if any.
    face_due: Option<Instant>,
    dpi: u32,
    fonts: Fonts,
    d2d: ID2D1Factory,
    robot: RobotPainter,
    icons: IconSet,
    dash: ID2D1StrokeStyle,
    round: ID2D1StrokeStyle,
    target: Option<Target>,
    notch_geoms: RefCell<NotchGeomCache>,
    text_layouts: RefCell<TextLayoutCache>,
    p: WindowPalette,
    /// The island's surface and the mascots' coats: the island's fill for
    /// the desk notch, the shape pictures and the tip badges follows the mascot picked.
    surface: Surface,
    look: CatLook,
    /// Frames lost in a row (`paint` retries a few times).
    lost: u8,
    /// `TrackMouseEvent` is armed for the next `WM_MOUSELEAVE`.
    tracking: bool,
}

thread_local! {
    static WIN: RefCell<Option<Win>> = const { RefCell::new(None) };
}

/// Runs `f` on the open window, unless a handler up the stack holds it.
fn with<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    WIN.with(|cell| {
        let mut slot = cell.try_borrow_mut().ok()?;
        slot.as_mut().map(f)
    })
}

pub(super) fn mascot_changed() {
    with(Win::mascot_changed);
}

pub(super) fn hwnd() -> Option<HWND> {
    WIN.with(|cell| cell.try_borrow().ok().and_then(|w| w.as_ref().map(|w| w.hwnd)))
}

fn coat_of(look: CatLook) -> Coat {
    Coat::from_parts(look.mascot, look.color, look.falk, look.octopus, look.corgi)
}

fn register() -> bool {
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return false;
    };
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DROPSHADOW,
        lpfnWndProc: Some(proc),
        hInstance: module.into(),
        // `assets/icon.ico` (resource 1), for the taskbar and Alt+Tab.
        hIcon: unsafe { LoadIconW(Some(module.into()), PCWSTR(1 as _)) }.unwrap_or_default(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        lpszClassName: CLASS,
        ..Default::default()
    };
    unsafe {
        if RegisterClassExW(&wc) == 0 {
            return Error::from_thread().code() == ERROR_CLASS_ALREADY_EXISTS.to_hresult();
        }
    }
    true
}

pub(super) fn open(args: OpenArgs) -> bool {
    if let Some(hwnd) = hwnd() {
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
        return true;
    }
    if !register() {
        return false;
    }
    let r = place(args.area, args.dpi, args.notch_bottom);
    let title = HSTRING::from(text(args.lang, Key::SetupTitle));
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return false;
    };
    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WS_EX_APPWINDOW,
            CLASS,
            &title,
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
            r.left,
            r.top,
            r.width(),
            r.height(),
            None,
            None,
            Some(module.into()),
            None,
        )
    }) else {
        return false;
    };
    let Some(win) = Win::new(hwnd, args) else {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return false;
    };
    WIN.with(|cell| *cell.borrow_mut() = Some(win));
    unsafe {
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            size_of_val(&round) as u32,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    with(|w| w.sync(Instant::now()));
    true
}

pub(super) fn close() {
    let Some(win) = WIN.with(|cell| cell.try_borrow_mut().ok().and_then(|mut w| w.take())) else {
        return;
    };
    let hwnd = win.hwnd;
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_FACE);
    }
    // The frame clock and Direct2D objects go before their window.
    drop(win);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

/// Sends `events` to the island (the demo prints them) and closes the window
/// after `Close` or `Finish`. Called with the state no longer borrowed.
fn deliver(island: Option<HWND>, events: Vec<Event>) {
    let ends = events.iter().any(|e| matches!(e, Event::Close | Event::Finish));
    for e in events {
        match island {
            Some(island) => post_event(island, e),
            #[cfg(debug_assertions)]
            None => println!("setup-demo: {e:?}"),
            #[cfg(not(debug_assertions))]
            None => {}
        }
    }
    if ends {
        close();
    }
}

fn lparam_xy(lparam: LPARAM) -> (i32, i32) {
    (i32::from(lparam.0 as i16), i32::from((lparam.0 >> 16) as i16))
}

impl Win {
    fn new(hwnd: HWND, args: OpenArgs) -> Option<Win> {
        let d2d: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.ok()?;
        let dash = unsafe {
            d2d.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_FLAT,
                    endCap: D2D1_CAP_STYLE_FLAT,
                    dashStyle: D2D1_DASH_STYLE_DASH,
                    miterLimit: 10.0,
                    ..Default::default()
                },
                None,
            )
        }
        .ok()?;
        let round = unsafe {
            d2d.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 10.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )
        }
        .ok()?;
        let fonts = Fonts::new(args.font).ok()?;
        let p = crate::theme::window_for(
            args.accent,
            args.surface,
            args.window_theme,
            crate::theme::read_system_light(),
        );
        let state = State::new(args.screen, args.choices, args.pages, args.lang, args.first_run);
        let layout = fonts.lay_out(&state);
        let motion = opening_motion(&state, client_animations_on(), Instant::now());
        Some(Win {
            hwnd,
            island: args.island,
            layout,
            state,
            motion,
            clock: None,
            face_due: None,
            dpi: effective_dpi(args.area, args.dpi),
            robot: RobotPainter::new(&d2d).ok()?,
            icons: IconSet::new(&d2d).ok()?,
            fonts,
            d2d,
            dash,
            round,
            target: None,
            notch_geoms: RefCell::new(NotchGeomCache::new()),
            text_layouts: RefCell::new(TextLayoutCache::new()),
            p,
            surface: args.surface,
            look: CatLook {
                accessory: CatAccessory::None,
                ..args.look
            },
            tracking: false,
            lost: 0,
        })
    }

    fn dip(&self, x: i32, y: i32) -> (f32, f32) {
        let k = 96.0 / self.dpi as f32;
        (x as f32 * k, y as f32 * k)
    }

    /// Keeps the frame clock alive only while an animation moves and the
    /// window is not minimised, and updates the one-shot happy-face timer only
    /// when its due time changes.
    fn sync(&mut self, now: Instant) {
        self.motion.prune(now);
        let iconic = unsafe { IsIconic(self.hwnd).as_bool() };
        let want_clock = !iconic && self.motion.moving(now);
        if want_clock && self.clock.is_none() {
            self.clock = Some(FrameClock::start(self.hwnd.0 as isize));
        } else if !want_clock {
            self.clock = None;
        }
        let (due, op) = face_timer_op(self.face_due, self.motion.face_revert_in(now), now);
        self.face_due = due;
        match op {
            FaceTimerOp::Keep => {}
            FaceTimerOp::Set(ms) => unsafe {
                SetTimer(Some(self.hwnd), TIMER_FACE, ms, None);
            },
            FaceTimerOp::Kill => unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_FACE);
            },
        }
    }

    /// Takes `next`, starts any animations for what changed, and draws again.
    fn set_state(&mut self, next: State) {
        if next == self.state {
            return;
        }
        let now = Instant::now();
        let cur = self.motion.frame(&self.state, now);
        let anims = motion::changes(Some(&self.state), &next, &cur);
        let stop_arrow = next.tried && !self.state.tried;
        if next.lang != self.state.lang {
            let title = HSTRING::from(text(next.lang, Key::SetupTitle));
            unsafe {
                let _ = SetWindowTextW(self.hwnd, &title);
            }
        }
        self.state = next;
        self.layout = self.fonts.lay_out(&self.state);
        self.text_layouts.borrow_mut().clear();
        if stop_arrow {
            self.motion.stop_arrow();
        }
        for a in anims {
            self.motion.start(a, now);
        }
        self.sync(now);
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// The mascots' look or their shapes changed (`mascot3d`).
    fn mascot_changed(&mut self) {
        self.look.style = mascot3d::shown();
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        self.sync(now);
        if let Some(clock) = &self.clock {
            clock.ack();
        }
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn face_timer(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_FACE);
        }
        self.face_due = None;
        self.sync(Instant::now());
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn setting_change(&mut self) {
        let on = client_animations_on();
        if on == self.motion.on() {
            return;
        }
        let now = Instant::now();
        self.motion.set_on(on);
        self.sync(now);
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn notch_geom(&self, r: Rect, top_r: f32, bot_r: f32) -> Result<ID2D1PathGeometry> {
        self.notch_geoms.borrow_mut().get(&self.d2d, r, top_r, bot_r)
    }

    fn text_layout(
        &self,
        text: &str,
        size: f32,
        bold: bool,
        w: f32,
        h: f32,
        align: TextAlign,
    ) -> Result<IDWriteTextLayout> {
        self.text_layouts.borrow_mut().get(&self.fonts, text, size, bold, w, h, align)
    }

    fn pointer_move(&mut self, x: i32, y: i32) {
        if !self.tracking {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            self.tracking = unsafe { TrackMouseEvent(&mut t) }.is_ok();
        }
        let (x, y) = self.dip(x, y);
        let hover = layout::hit_at(&self.layout, x, y);
        self.set_state(layout::hover(&self.state, hover));
    }

    fn pointer_leave(&mut self) {
        self.tracking = false;
        self.set_state(layout::hover(&self.state, None));
    }

    /// A press shows on its hit; the click comes on the release over it. A
    /// mouse click hides the keyboard focus ring.
    fn button_down(&mut self, x: i32, y: i32) {
        let (x, y) = self.dip(x, y);
        let pressed = layout::hit_at(&self.layout, x, y);
        unsafe {
            SetCapture(self.hwnd);
        }
        self.set_state(State {
            pressed,
            focus: None,
            ..self.state.clone()
        });
    }

    fn button_up(&mut self, x: i32, y: i32) -> Vec<Event> {
        unsafe {
            let _ = ReleaseCapture();
        }
        let (x, y) = self.dip(x, y);
        let pressed = self.state.pressed;
        let clicked = pressed.is_some() && pressed == layout::hit_at(&self.layout, x, y);
        let (mut s, events) = layout::release(&self.state, &self.layout, pressed, x, y);
        if clicked {
            s.hover = layout::hit_at(&self.fonts.lay_out(&s), x, y);
        }
        self.set_state(s);
        events
    }

    fn key(&mut self, vk: u16, repeat: bool) -> Vec<Event> {
        let shift = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
        let (s, events) = layout::key(&self.state, &self.layout, vk, shift, repeat);
        self.set_state(s);
        events
    }

    /// The title bar drags the window, except on its buttons.
    fn caption_at(&self, x: i32, y: i32) -> bool {
        let mut pt = POINT { x, y };
        unsafe {
            let _ = ScreenToClient(self.hwnd, &mut pt);
        }
        let (x, y) = self.dip(pt.x, pt.y);
        y < TITLE_H && layout::hit_at(&self.layout, x, y).is_none()
    }

    /// On a monitor of `dpi`: the window keeps fitting its work area (the
    /// same cap as `place`), near where Windows suggests.
    fn set_dpi(&mut self, dpi: u32, suggested: &RECT) {
        let work = unsafe {
            let monitor = MonitorFromRect(suggested, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(monitor, &mut info);
            info.rcWork
        };
        let area = Rc { left: work.left, top: work.top, right: work.right, bottom: work.bottom };
        self.dpi = effective_dpi(area, dpi);
        self.target = None;
        let px = |dip: f32| (dip * self.dpi as f32 / 96.0).round() as i32;
        let (w, h) = (px(WIN_W), px(WIN_H));
        let left = suggested.left.min(area.right - w).max(area.left);
        let top = suggested.top.min(area.bottom - h).max(area.top);
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, left, top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn resize(&self, w: u32, h: u32) {
        if let Some(t) = &self.target {
            unsafe {
                let _ = t.rt.Resize(&D2D_SIZE_U { width: w, height: h });
            }
        }
    }

    fn ensure_target(&mut self) -> Result<()> {
        if self.target.is_some() {
            return Ok(());
        }
        let mut rc = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut rc)? };
        let dpi = self.dpi as f32;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: dpi,
            dpiY: dpi,
            ..Default::default()
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd: self.hwnd,
            pixelSize: D2D_SIZE_U {
                width: (rc.right - rc.left).max(1) as u32,
                height: (rc.bottom - rc.top).max(1) as u32,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY,
        };
        unsafe {
            let rt = self.d2d.CreateHwndRenderTarget(&props, &hwnd_props)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
            let brush = rt.CreateSolidColorBrush(&color(0, 1.0), None)?;
            let layer = rt.CreateLayer(None)?;
            self.target = Some(Target { rt, brush, layer });
        }
        Ok(())
    }

    /// Draws one frame. A lost target is dropped and remade on the next one.
    fn paint(&mut self) {
        if self.ensure_target().is_err() {
            return;
        }
        let frame = self.motion.frame(&self.state, Instant::now());
        let t = self.target.as_ref().expect("ensured");
        let rt: &ID2D1RenderTarget = &t.rt;
        let painter = Painter { win: self, rt, brush: &t.brush, layer: &t.layer };
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&color(self.p.card, 1.0)));
        }
        painter.frame(&frame);
        if unsafe { rt.EndDraw(None, None) }.is_ok() {
            self.lost = 0;
            return;
        }
        // Made again on the next paint, a few times in a row at most.
        self.target = None;
        if self.lost < 3 {
            self.lost += 1;
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }
}

fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let c = |shift: u32| ((rgb >> shift) & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F { r: c(16), g: c(8), b: c(0), a }
}

fn d2d(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}

fn grow(r: Rect, by: f32) -> Rect {
    Rect { x: r.x - by, y: r.y - by, w: r.w + 2.0 * by, h: r.h + 2.0 * by }
}

/// The corner radius a hit is drawn with.
fn radius(hit: Hit) -> f32 {
    match hit {
        Hit::Lang(_) | Hit::Close | Hit::Peek => 6.0,
        Hit::Notch => 16.0,
        Hit::Vale | Hit::Own => 12.0,
        Hit::Shape(_) | Hit::Mascot(_) | Hit::Open(_) => 10.0,
        Hit::Feature(_) | Hit::SkipRest | Hit::Back | Hit::Next | Hit::Change | Hit::Start => 8.0,
    }
}

/// A primary button's fill: Settings' (`primary_fill`), a step toward the
/// text on hover and two when pressed, so its label stays at 4.5:1.
fn primary(p: &WindowPalette, hover: bool, pressed: bool) -> u32 {
    let base = primary_fill(p);
    match (hover, pressed) {
        (true, true) => mix(base, p.text, 0.2),
        (true, false) => mix(base, p.text, 0.1),
        _ => base,
    }
}

fn ink_rgb(p: &WindowPalette, ink: Ink) -> u32 {
    match ink {
        Ink::Text => p.text,
        Ink::Sec => p.secondary,
        Ink::Tag => tag_colors(p).0,
        Ink::OnAccent => p.on_accent,
        Ink::OnIsland => ISLAND_TEXT,
    }
}

/// The island's fill for the mascot picked (`None`: no mascot), in its coat
/// from `look`.
fn island_rgb(surface: Surface, look: CatLook, mascot: Option<Mascot>) -> u32 {
    let look = CatLook { mascot: mascot.unwrap_or(look.mascot), ..look };
    surface.resolve(coat_of(look), mascot.is_some()).rgb()
}

/// A resting frame built from `s` (no running animations).
fn still_frame(s: &State) -> Frame {
    let pill = if s.choices.style == Style::Pill { 1.0 } else { 0.0 };
    let open = if s.open { 1.0 } else { 0.0 };
    Frame::still(pill, open, Expr::Idle)
}

/// Geometry parameters `(rect, top_radius, bottom_radius)` for the 2 dip
/// `Hit::Notch` focus ring (outer edge 4 dip outside `r`, centreline 3 dip
/// outside). Square top corners stay square so the desk clip hides the top
/// edge instead of rounding into the notch.
fn notch_ring(r: Rect, top_r: f32, bot_r: f32) -> (Rect, f32, f32) {
    (grow(r, 3.0), if top_r > 0.0 { top_r + 3.0 } else { 0.0 }, bot_r + 3.0)
}

/// Rounded rect with independent top and bottom corner radii, for the desk
/// notch and its morph between Notch and Pill.
fn notch_geometry(
    d2d: &ID2D1Factory,
    r: Rect,
    top_r: f32,
    bot_r: f32,
) -> Result<ID2D1PathGeometry> {
    let max_r = (r.w * 0.5).min(r.h * 0.5).max(0.0);
    let tr = top_r.clamp(0.0, max_r);
    let br = bot_r.clamp(0.0, max_r);
    let arc = |to: Vector2, rad: f32| D2D1_ARC_SEGMENT {
        point: to,
        size: D2D_SIZE_F { width: rad, height: rad },
        rotationAngle: 0.0,
        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
        arcSize: D2D1_ARC_SIZE_SMALL,
    };
    unsafe {
        let geom = d2d.CreatePathGeometry()?;
        let sink = geom.Open()?;
        sink.BeginFigure(Vector2::new(r.x + tr, r.y), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(Vector2::new(r.right() - tr, r.y));
        if tr > 0.0 {
            sink.AddArc(&arc(Vector2::new(r.right(), r.y + tr), tr));
        }
        if r.bottom() - br > r.y + tr {
            sink.AddLine(Vector2::new(r.right(), r.bottom() - br));
        }
        if br > 0.0 {
            sink.AddArc(&arc(Vector2::new(r.right() - br, r.bottom()), br));
        }
        sink.AddLine(Vector2::new(r.x + br, r.bottom()));
        if br > 0.0 {
            sink.AddArc(&arc(Vector2::new(r.x, r.bottom() - br), br));
        }
        if r.bottom() - br > r.y + tr {
            sink.AddLine(Vector2::new(r.x, r.y + tr));
        }
        if tr > 0.0 {
            sink.AddArc(&arc(Vector2::new(r.x + tr, r.y), tr));
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(geom)
    }
}

struct Painter<'a> {
    win: &'a Win,
    rt: &'a ID2D1RenderTarget,
    brush: &'a ID2D1SolidColorBrush,
    layer: &'a ID2D1Layer,
}

impl Painter<'_> {
    fn set(&self, rgb: u32, a: f32) {
        unsafe { self.brush.SetColor(&color(rgb, a)) };
    }

    /// `0xRRGGBBAA`.
    fn set_rgba(&self, rgba: u32) {
        self.set(rgba >> 8, (rgba & 0xFF) as f32 / 255.0);
    }

    fn fill(&self, r: Rect, radius: f32, rgb: u32, a: f32) {
        self.set(rgb, a);
        self.fill_brush(r, radius);
    }

    fn fill_brush(&self, r: Rect, radius: f32) {
        let radius = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        let rr = D2D1_ROUNDED_RECT { rect: d2d(r), radiusX: radius, radiusY: radius };
        unsafe { self.rt.FillRoundedRectangle(&rr, self.brush) };
    }

    /// A line of `width` just inside `r`, in the brush's colour.
    fn outline(&self, r: Rect, radius: f32, width: f32) {
        let half = width / 2.0;
        let inner = grow(r, -half);
        let radius = (radius - half).min(inner.w / 2.0).min(inner.h / 2.0).max(0.0);
        let rr = D2D1_ROUNDED_RECT { rect: d2d(inner), radiusX: radius, radiusY: radius };
        unsafe { self.rt.DrawRoundedRectangle(&rr, self.brush, width, None) };
    }

    fn circle(&self, cx: f32, cy: f32, radius: f32) -> D2D1_ELLIPSE {
        D2D1_ELLIPSE { point: Vector2::new(cx, cy), radiusX: radius, radiusY: radius }
    }

    fn line(&self, a: (f32, f32), b: (f32, f32), width: f32) {
        unsafe {
            self.rt
                .DrawLine(Vector2::new(a.0, a.1), Vector2::new(b.0, b.1), self.brush, width, None)
        };
    }

    fn line_round(&self, a: (f32, f32), b: (f32, f32), width: f32) {
        unsafe {
            self.rt.DrawLine(
                Vector2::new(a.0, a.1),
                Vector2::new(b.0, b.1),
                self.brush,
                width,
                &self.win.round,
            )
        };
    }

    fn island(&self) -> u32 {
        island_rgb(self.win.surface, self.win.look, self.win.state.choices.mascot)
    }

    fn is_title_hit(hit: Hit) -> bool {
        matches!(hit, Hit::Lang(_) | Hit::Close)
    }

    fn frame(&self, f: &Frame) {
        let w = self.win;
        let (p, l, s) = (&w.p, &w.layout, &w.state);

        // 1. Title bar (cleared to `p.card` by `Win::paint`).
        self.set_rgba(p.border);
        self.line((0.0, TITLE_H - 0.5), (WIN_W, TITLE_H - 0.5), 1.0);
        self.fill(l.seg, 8.0, p.button, 1.0);
        for (hit, r) in l.hits.iter().filter(|(h, _)| Self::is_title_hit(*h)) {
            self.hit(*hit, *r, s);
        }
        for (hit, r) in l.icons.iter().filter(|(h, _)| Self::is_title_hit(*h)) {
            self.icon(*hit, *r, s);
        }
        for t in l.texts.iter().filter(|t| t.rect.y < TITLE_H) {
            self.text(t);
        }

        // 2. Desk background.
        let desk_rect = Rect { x: 0.0, y: TITLE_H, w: WIN_W, h: WIN_H - TITLE_H };
        self.fill(desk_rect, 0.0, if p.light { DESK_LIGHT } else { DESK_DARK }, 1.0);

        // 3. Faint decorative windows on the desk.
        for dw in desk::windows() {
            self.fill(dw, 8.0, p.card, 0.55);
            self.set_rgba(p.border);
            self.outline(dw, 8.0, 1.0);
            self.fill_brush(Rect { x: dw.x + 10.0, y: dw.y + 9.0, w: dw.w * 0.4, h: 6.0 }, 3.0);
        }

        // 4. Up arrow on Welcome before the try.
        if let Some(ar) = l.arrow {
            let sx = ar.w / 20.0;
            let sy = ar.h / 20.0;
            let y0 = ar.y + f.arrow_dy;
            let tip = (ar.x + 10.0 * sx, y0 + 4.5 * sy);
            self.set(tag_colors(p).0, 1.0);
            self.line_round((ar.x + 10.0 * sx, y0 + 16.0 * sy), tip, 2.0);
            self.line_round((ar.x + 5.0 * sx, y0 + 9.5 * sy), tip, 2.0);
            self.line_round(tip, (ar.x + 15.0 * sx, y0 + 9.5 * sy), 2.0);
        }

        // 5. Desk notch (shape, mascot, clock, and panel tiles).
        let vis = layout::visible(s);
        let notch_r = desk::notch_rect(f.pill, f.open, desk::rows(vis.len()));
        let (top_r, bot_r) = desk::notch_radii(f.pill, f.open, notch_r);
        if let Ok(geom) = w.notch_geom(notch_r, top_r, bot_r) {
            self.set(self.island(), 1.0);
            unsafe { self.rt.FillGeometry(&geom, self.brush, None) };
        }
        if !p.light {
            let inner = grow(notch_r, -0.5);
            if let Ok(geom) =
                w.notch_geom(inner, (top_r - 0.5).max(0.0), (bot_r - 0.5).max(0.0))
            {
                let clip = Rect { y: TITLE_H + 1.0, h: desk_rect.h - 1.0, ..desk_rect };
                unsafe { self.rt.PushAxisAlignedClip(&d2d(clip), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
                self.set(ISLAND_TEXT, 0.24);
                unsafe { self.rt.DrawGeometry(&geom, self.brush, 1.0, None) };
                unsafe { self.rt.PopAxisAlignedClip() };
            }
        }
        unsafe { self.rt.PushAxisAlignedClip(&d2d(notch_r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        if let Some(mascot) = s.choices.mascot {
            let look = CatLook { mascot, ..w.look };
            w.robot.paint(
                self.rt,
                self.brush,
                desk::mascot_rect(notch_r),
                f.expr,
                f.pose,
                1.0,
                look,
            );
        }
        let clk = desk::clock_rect(notch_r);
        if let Ok(tl) = w.text_layout("09.41", 13.0, true, clk.w, clk.h, TextAlign::Trailing) {
            unsafe {
                self.set(ISLAND_TEXT, 1.0);
                self.rt.DrawTextLayout(
                    Vector2::new(clk.x, clk.y),
                    &tl,
                    self.brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
        if f.tiles_alpha > 0.0 {
            let a = f.tiles_alpha.clamp(0.0, 1.0);
            for (i, &page) in vis.iter().enumerate() {
                let tile = desk::tile_rect(notch_r, i);
                let pop_scale = f.pops.iter().find(|(pg, _)| *pg == page).map(|&(_, sc)| sc);
                let mut before = Matrix3x2::identity();
                if let Some(scale) = pop_scale {
                    let cx = tile.x + tile.w * 0.5;
                    let cy = tile.y + tile.h * 0.5;
                    unsafe {
                        self.rt.GetTransform(&mut before);
                        self.rt.SetTransform(
                            &(Matrix3x2::scale_around(scale, scale, Vector2::new(cx, cy)) * before),
                        );
                    }
                }
                self.fill(tile, 10.0, ISLAND_TEXT, 0.08 * a);
                let _ = w.icons.draw(
                    self.rt,
                    self.brush,
                    page_icon(page),
                    tile,
                    tile.h * 0.5,
                    ISLAND_TEXT,
                    a,
                    None,
                );
                if pop_scale.is_some() {
                    unsafe { self.rt.SetTransform(&before) };
                }
            }
        }
        unsafe { self.rt.PopAxisAlignedClip() };

        // 6. Floating card shadow, fill and outline.
        self.set(SHADOW, 0.025);
        for i in 1..=8 {
            let d = i as f32;
            let mut sh = grow(l.card, d);
            sh.y += d * 1.25;
            self.fill_brush(sh, desk::CARD_R + d);
        }
        self.fill(l.card, desk::CARD_R, p.card, 1.0);
        self.set_rgba(p.border);
        self.outline(l.card, desk::CARD_R, 1.0);

        // 7. Card content, translated by `f.card_dy` and faded by `f.card_alpha`.
        let use_layer = f.card_alpha < 0.999;
        let use_shift = f.card_dy.abs() > 1e-4;
        if use_layer {
            let params = D2D1_LAYER_PARAMETERS {
                contentBounds: d2d(l.card),
                geometricMask: ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: f.card_alpha.clamp(0.0, 1.0),
                opacityBrush: ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            unsafe { self.rt.PushLayer(&params, self.layer) };
        } else if use_shift {
            unsafe { self.rt.PushAxisAlignedClip(&d2d(l.card), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        }
        let mut before = Matrix3x2::identity();
        if use_shift {
            unsafe {
                self.rt.GetTransform(&mut before);
                self.rt.SetTransform(&(Matrix3x2::translation(0.0, f.card_dy) * before));
            }
        }

        for (r, on) in &l.dots {
            self.fill(*r, r.h / 2.0, if *on { p.accent } else { p.button_hover }, 1.0);
        }
        for c in &l.chips {
            self.fill(*c, 8.0, p.card, 1.0);
            self.set_rgba(p.border);
            self.outline(*c, 8.0, 1.0);
        }
        for b in &l.badges {
            self.fill(*b, 7.0, self.island(), 1.0);
            // On a dark card the island's fill nearly vanishes: a hairline.
            if !p.light {
                self.set_rgba(p.border);
                self.outline(*b, 7.0, 1.0);
            }
        }
        for (hit, r) in l.hits.iter().filter(|(h, _)| !Self::is_title_hit(*h) && *h != Hit::Notch) {
            self.hit(*hit, *r, s);
        }
        for (hit, r) in l.icons.iter().filter(|(h, _)| !Self::is_title_hit(*h)) {
            self.icon(*hit, *r, s);
        }
        for t in l.texts.iter().filter(|t| t.rect.y >= TITLE_H) {
            self.text(t);
        }
        if let Some(t) = &l.count {
            if let Some((from, progress)) = f.count {
                let pt = progress.clamp(0.0, 1.0);
                let old = layout::Text { text: i18n::setup_feat_short(s.lang, from), ..t.clone() };
                unsafe { self.rt.PushAxisAlignedClip(&d2d(t.rect), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
                self.text_at(&old, -8.0 * pt, 1.0 - pt);
                self.text_at(t, 8.0 * (1.0 - pt), pt);
                unsafe { self.rt.PopAxisAlignedClip() };
            } else {
                self.text(t);
            }
        }
        if let Some(t) = &l.try_line {
            let a = f.try_alpha.clamp(0.0, 1.0);
            if s.try_ok {
                let x0 = t.rect.x - 22.0;
                let cy = t.rect.y + t.rect.h / 2.0;
                self.set(ink_rgb(p, Ink::Tag), a);
                self.line_round((x0 + 2.5, cy + 0.5), (x0 + 6.0, cy + 4.0), 2.0);
                self.line_round((x0 + 6.0, cy + 4.0), (x0 + 13.0, cy - 4.0), 2.0);
            }
            self.text_at(t, 0.0, a);
        }

        // 8. Link hover underline (both SkipRest and Peek live inside the card).
        if let Some(hit @ (Hit::SkipRest | Hit::Peek)) = s.hover {
            self.underline(l, hit);
        }

        // 9a. Focus ring for card hits (moves and fades with the card).
        if let Some((hit, r)) = s.focus.and_then(|fh| l.hits.iter().find(|(h, _)| *h == fh))
            && !Self::is_title_hit(*hit)
            && *hit != Hit::Notch
        {
            self.set(p.accent, 1.0);
            self.outline(grow(*r, 4.0), radius(*hit) + 4.0, 2.0);
        }

        if use_shift {
            unsafe { self.rt.SetTransform(&before) };
        }
        if use_layer {
            unsafe { self.rt.PopLayer() };
        } else if use_shift {
            unsafe { self.rt.PopAxisAlignedClip() };
        }

        // 9b. Focus ring for title bar hits and the desk notch.
        if let Some((hit, r)) = s.focus.and_then(|fh| l.hits.iter().find(|(h, _)| *h == fh)) {
            if *hit == Hit::Notch {
                let (ring_r, ring_top, ring_bot) = notch_ring(notch_r, top_r, bot_r);
                if let Ok(geom) = w.notch_geom(ring_r, ring_top, ring_bot) {
                    unsafe { self.rt.PushAxisAlignedClip(&d2d(desk_rect), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
                    self.set(p.accent, 1.0);
                    unsafe { self.rt.DrawGeometry(&geom, self.brush, 2.0, None) };
                    unsafe { self.rt.PopAxisAlignedClip() };
                }
            } else if Self::is_title_hit(*hit) {
                self.set(p.accent, 1.0);
                self.outline(grow(*r, 4.0), radius(*hit) + 4.0, 2.0);
            }
        }
    }

    /// A hit's fill and border.
    fn hit(&self, hit: Hit, r: Rect, s: &State) {
        let p = &self.win.p;
        let hover = s.hover == Some(hit);
        let pressed = hover && s.pressed == Some(hit);
        let selected = layout::selected(s, hit);
        let rad = radius(hit);
        match hit {
            Hit::Lang(_) => {
                if selected {
                    self.fill(r, rad, p.card, 1.0);
                } else if hover {
                    self.fill(r, rad, p.button_hover, 1.0);
                }
            }
            Hit::Close => {
                if hover {
                    self.fill(r, rad, CLOSE_HOVER, if pressed { 0.8 } else { 1.0 });
                }
            }
            Hit::Vale | Hit::Own => {
                if pressed {
                    self.set_rgba(p.selection);
                    self.fill_brush(r, rad);
                } else if hover {
                    self.fill(r, rad, p.hover, 1.0);
                }
                match (hit, hover) {
                    (Hit::Vale, _) => self.set(p.accent, 1.0),
                    (_, true) => self.set(p.accent, 0.45),
                    _ => self.set_rgba(p.border),
                }
                self.outline(r, rad, 2.0);
            }
            Hit::Shape(_) | Hit::Mascot(_) | Hit::Open(_) => {
                if selected {
                    self.set_rgba(p.selection);
                    self.fill_brush(r, rad);
                } else if hover {
                    self.fill(r, rad, p.hover, 1.0);
                }
                if selected {
                    self.set(p.accent, 1.0);
                } else {
                    self.set_rgba(p.border);
                }
                self.outline(r, rad, 2.0);
            }
            Hit::Feature(_) => {
                if selected {
                    self.set_rgba(p.selection);
                    self.fill_brush(r, rad);
                } else if hover {
                    self.fill(r, rad, p.hover, 1.0);
                }
                if selected {
                    self.set(p.accent, 1.0);
                } else {
                    self.set_rgba(p.border);
                }
                self.outline(r, rad, 1.0);
            }
            Hit::Next | Hit::Start => self.fill(r, rad, primary(p, hover, pressed), 1.0),
            Hit::Back | Hit::Change => {
                self.fill(r, rad, if hover { p.button_hover } else { p.button }, 1.0);
            }
            Hit::SkipRest | Hit::Peek | Hit::Notch => {}
        }
    }

    /// What a hit draws besides its text.
    fn icon(&self, hit: Hit, r: Rect, s: &State) {
        let p = &self.win.p;
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        match hit {
            Hit::Close => {
                let ink = if s.hover == Some(Hit::Close) { 0xFFFFFF } else { p.secondary };
                self.set(ink, 1.0);
                let k = 5.0;
                self.line((cx - k, cy - k), (cx + k, cy + k), 1.2);
                self.line((cx - k, cy + k), (cx + k, cy - k), 1.2);
            }
            Hit::Shape(style) => {
                self.fill(r, 6.0, WALL, 1.0);
                let (w, h) = (96.0, 22.0);
                let x = cx - w / 2.0;
                self.set(self.island(), 1.0);
                match style {
                    crate::config::Style::Notch => unsafe {
                        // Only the bottom corners round: the top ones go
                        // above the picture and are clipped.
                        self.rt.PushAxisAlignedClip(&d2d(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                        self.fill_brush(Rect { x, y: r.y - 9.0, w, h: h + 9.0 }, 9.0);
                        self.rt.PopAxisAlignedClip();
                    },
                    crate::config::Style::Pill => {
                        self.fill_brush(Rect { x, y: r.y + 8.0, w, h }, h / 2.0);
                    }
                }
            }
            Hit::Mascot(Some(mascot)) => {
                let look = CatLook { mascot, ..self.win.look };
                let fill = Surface::Auto.resolve(coat_of(look), true).rgb();
                self.fill(r, 10.0, fill, 1.0);
                let area = grow(r, -6.0);
                self.win
                    .robot
                    .paint(self.rt, self.brush, area, Expr::Idle, Pose::default(), 1.0, look);
            }
            Hit::Mascot(None) => {
                self.set(p.secondary, 1.0);
                let e = self.circle(cx, cy, r.w / 2.0 - 7.0);
                unsafe { self.rt.DrawEllipse(&e, self.brush, 1.5, &self.win.dash) };
            }
            Hit::Feature(_) => {
                if layout::selected(s, hit) {
                    self.fill(r, 4.0, p.accent, 1.0);
                    self.set(p.on_accent, 1.0);
                    self.line_round((r.x + 3.5, cy + 0.5), (r.x + 6.5, cy + 3.5), 2.0);
                    self.line_round((r.x + 6.5, cy + 3.5), (r.x + 12.5, cy - 3.5), 2.0);
                } else {
                    self.set(p.secondary, 1.0);
                    self.outline(r, 4.0, 2.0);
                }
            }
            Hit::Open(_) => {
                let rad = r.w / 2.0;
                if layout::selected(s, hit) {
                    self.set(p.accent, 1.0);
                    unsafe { self.rt.FillEllipse(&self.circle(cx, cy, rad), self.brush) };
                    self.set(p.card, 1.0);
                    unsafe { self.rt.FillEllipse(&self.circle(cx, cy, rad - 5.0), self.brush) };
                } else {
                    self.set(p.secondary, 1.0);
                    unsafe { self.rt.DrawEllipse(&self.circle(cx, cy, rad - 1.0), self.brush, 2.0, None) };
                }
            }
            _ => {}
        }
    }

    fn text(&self, t: &layout::Text) {
        self.text_at(t, 0.0, 1.0);
    }

    fn text_at(&self, t: &layout::Text, dy: f32, alpha: f32) {
        if alpha <= 0.0 {
            return;
        }
        let align = if t.center { TextAlign::Center } else { TextAlign::Leading };
        let Ok(tl) = self.win.text_layout(&t.text, t.size, t.bold, t.rect.w, t.rect.h, align)
        else {
            return;
        };
        self.set(ink_rgb(&self.win.p, t.ink), alpha);
        unsafe {
            self.rt.DrawTextLayout(
                Vector2::new(t.rect.x, t.rect.y + dy),
                &tl,
                self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
    }

    /// The link button's hover: its label underlined.
    fn underline(&self, l: &Layout, hit: Hit) {
        let Some((_, r)) = l.hits.iter().find(|(h, _)| *h == hit) else {
            return;
        };
        let Some(t) = l.texts.iter().find(|t| r.contains(t.rect.x + 1.0, t.rect.y + 1.0)) else {
            return;
        };
        let w = self.win.fonts.width(&t.text, t.size, t.bold).min(t.rect.w);
        let x = t.rect.x + (t.rect.w - w) / 2.0;
        let y = t.rect.y + t.rect.h / 2.0 + t.size * 0.62;
        self.set(self.win.p.text, 1.0);
        self.line((x, y), (x + w, y), 1.0);
    }
}

/// Never calls into `App`.
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let island = || with(|w| w.island).flatten();
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            unsafe { BeginPaint(hwnd, &mut ps) };
            with(|w| w.paint());
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            return LRESULT(0);
        }
        WM_SIZE => {
            let (w, h) = ((lparam.0 & 0xFFFF) as u32, ((lparam.0 >> 16) & 0xFFFF) as u32);
            with(|win| {
                win.resize(w, h);
                if wparam.0 == SIZE_MINIMIZED as usize || wparam.0 == SIZE_RESTORED as usize {
                    win.sync(Instant::now());
                }
            });
        }
        WM_NCHITTEST => {
            let hit = unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            let (x, y) = lparam_xy(lparam);
            if hit.0 == HTCLIENT as isize && with(|w| w.caption_at(x, y)) == Some(true) {
                return LRESULT(HTCAPTION as isize);
            }
            return hit;
        }
        // The window does not maximize.
        WM_NCLBUTTONDBLCLK => return LRESULT(0),
        WM_MOUSEMOVE => {
            let (x, y) = lparam_xy(lparam);
            with(|w| w.pointer_move(x, y));
            return LRESULT(0);
        }
        // A press cut short (Alt+Tab, the Win key) shows no longer.
        WM_CAPTURECHANGED => {
            with(|w| w.set_state(State { pressed: None, ..w.state.clone() }));
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            with(|w| w.pointer_leave());
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            with(|w| w.button_down(x, y));
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_xy(lparam);
            if let Some(events) = with(|w| w.button_up(x, y)) {
                deliver(island(), events);
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            // Bit 30: the key was already down (an auto-repeat).
            let repeat = lparam.0 & (1 << 30) != 0;
            if let Some(events) = with(|w| w.key(wparam.0 as u16, repeat)) {
                deliver(island(), events);
            }
            return LRESULT(0);
        }
        // Alt+F4 and the taskbar's "Close window": the same as the close button.
        WM_CLOSE => {
            if let Some(events) = with(|w| layout::click(&w.state, Hit::Close).1) {
                deliver(island(), events);
            }
            return LRESULT(0);
        }
        WM_APP_FRAME => {
            if with(|w| w.tick()).is_none() && WIN.with(|cell| cell.try_borrow_mut().is_err()) {
                unsafe {
                    let _ = PostMessageW(Some(hwnd), WM_APP_FRAME, WPARAM(0), LPARAM(0));
                }
            }
            return LRESULT(0);
        }
        WM_TIMER => {
            if wparam.0 == TIMER_FACE {
                with(|w| w.face_timer());
                return LRESULT(0);
            }
        }
        WM_SETTINGCHANGE => {
            with(|w| w.setting_change());
        }
        WM_DPICHANGED => {
            let rect = unsafe { &*(lparam.0 as *const RECT) };
            with(|w| w.set_dpi((wparam.0 & 0xFFFF) as u32, rect));
            return LRESULT(0);
        }
        // `close` takes the state out before it destroys the window, so a
        // state still here means someone else destroyed it: the island hears
        // `Close`, as for the close button.
        WM_DESTROY => {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_FACE);
            }
            let gone = WIN.with(|cell| {
                let mut slot = cell.try_borrow_mut().ok()?;
                if slot.as_ref().is_some_and(|w| w.hwnd == hwnd) { slot.take() } else { None }
            });
            if let Some(win) = gone {
                let island = win.island;
                drop(win);
                deliver(island, vec![Event::Close]);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Measures one screen with the real font (tried, pill, all features ticked,
/// first run): card top, open panel bottom, widest text over its box, and the
/// number of distinct summary chip rows.
#[cfg_attr(not(debug_assertions), allow(dead_code))]
fn measure_card(
    fonts: &Fonts,
    screen: Screen,
    lang: crate::i18n::Lang,
    mascot: Option<Mascot>,
    open_mode: crate::config::OpenMode,
) -> (f32, f32, f32, usize) {
    use super::choices::{Choices, pickable};
    use crate::config::Style;
    let all: Vec<crate::model::Page> = pickable().collect();
    let mut s = State::new(
        screen,
        Choices { style: Style::Pill, mascot, ticked: all, open_mode },
        crate::pages::PanelPages::fresh(),
        lang,
        true,
    );
    s.tried = true;
    let l = fonts.lay_out(&s);
    let panel_bottom = super::desk::notch_rect(
        1.0,
        1.0,
        super::desk::rows(layout::visible(&s).len()),
    )
    .bottom();
    let over = l
        .texts
        .iter()
        .chain(l.count.iter())
        .chain(l.try_line.iter())
        .map(|t| fonts.width(&t.text, t.size, t.bold) - t.rect.w)
        .fold(f32::MIN, f32::max);
    let mut ys: Vec<i32> = l.chips.iter().map(|c| c.y.round() as i32).collect();
    ys.sort_unstable();
    ys.dedup();
    (l.card.y, panel_bottom, over, ys.len())
}

/// Per screen and language, with the real font (tried, pill, all features
/// ticked, first run): the card's top, the open panel's bottom, and the
/// widest text over its box.
#[cfg_attr(not(debug_assertions), allow(dead_code))]
fn card_numbers(fonts: &Fonts) -> Vec<(Screen, crate::i18n::Lang, f32, f32, f32)> {
    use crate::config::OpenMode;
    use crate::i18n::Lang;
    let mut out = Vec::new();
    for screen in [Screen::Welcome, Screen::Shape, Screen::Mascot, Screen::Features, Screen::Open, Screen::Done] {
        for lang in [Lang::Id, Lang::En] {
            let (card_top, panel_bottom, over, _) = measure_card(fonts, screen, lang, Some(Mascot::Cat), OpenMode::Hover);
            out.push((screen, lang, card_top, panel_bottom, over));
        }
    }
    out
}

/// `--setup [light|dark] [id|en] [0-5]`: the window alone on the primary
/// monitor (no island: the events are printed), Vale's choices, a first run.
/// It first prints the card numbers measured with the real font.
#[cfg(debug_assertions)]
pub fn run_demo(args: &[String]) {
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, MSG, TranslateMessage,
    };

    use crate::config::Config;
    use crate::i18n::{self, Lang};
    use crate::pages::PanelPages;
    use crate::theme::WindowTheme;

    let mut window_theme = WindowTheme::default();
    let mut lang = i18n::lang();
    let mut screen = Screen::Welcome;
    for a in args {
        match a.as_str() {
            "light" => window_theme = WindowTheme::Light,
            "dark" => window_theme = WindowTheme::Dark,
            "0" => screen = Screen::Welcome,
            "1" => screen = Screen::Shape,
            "2" => screen = Screen::Mascot,
            "3" => screen = Screen::Features,
            "4" => screen = Screen::Open,
            "5" => screen = Screen::Done,
            other => lang = Lang::from_code(other).unwrap_or(lang),
        }
    }
    let cfg = Config::default();
    if let Ok(fonts) = Fonts::new(cfg.font) {
        for (screen, lang, card_top, panel_bottom, over) in card_numbers(&fonts) {
            println!(
                "setup-check: {screen:?} {lang:?}: card top {card_top:.1}, panel bottom {panel_bottom:.1} (gap {:.1}), widest text over its box {over:.1}",
                card_top - panel_bottom
            );
        }
    }
    let (area, dpi) = unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let (mut dx, mut dy) = (96, 96);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err() {
            dx = 96;
        }
        let w = info.rcWork;
        (
            crate::ui::settings_window::Rc { left: w.left, top: w.top, right: w.right, bottom: w.bottom },
            dx,
        )
    };
    let notch_bottom = area.top + (32.0 * dpi as f32 / 96.0).round() as i32;
    let opened = super::open(OpenArgs {
        island: None,
        choices: super::choices::Choices::vale(),
        pages: PanelPages::fresh(),
        lang,
        first_run: true,
        font: cfg.font,
        accent: cfg.accent,
        surface: cfg.surface,
        window_theme,
        look: CatLook::default(),
        area,
        dpi,
        notch_bottom,
        screen,
    });
    if !opened {
        eprintln!("setup-demo: the window could not be made");
        return;
    }
    let mut msg = MSG::default();
    while super::is_open() && unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Accent, WindowTheme, window_for};
    use crate::widgets::sticky::contrast;

    /// `rgba` (`0xRRGGBBAA`) over the opaque `base`.
    fn over(base: u32, rgba: u32) -> u32 {
        mix(base, rgba >> 8, (rgba & 0xFF) as f32 / 255.0)
    }

    /// Every label on what it sits on reaches 4.5:1 for every accent, in
    /// light, warm dark and Terminal dark: the primary buttons at rest,
    /// hovered and pressed, the tag on the Vale card at rest, hovered and
    /// pressed, ID | EN on the track, a tile's text on its hover and its
    /// selection, and secondary text on the card and summary chips.
    #[test]
    fn setup_colours_read_in_every_window() {
        for accent in Accent::ALL {
            for (surface, mode) in [
                (Surface::Espresso, WindowTheme::Light),
                (Surface::Espresso, WindowTheme::Dark),
                (Surface::Terminal, WindowTheme::Dark),
            ] {
                let p = window_for(*accent, surface, mode, false);
                let what = format!("{accent:?} {surface:?} {mode:?}");
                let selection = over(p.card, p.selection);
                let pairs = [
                    ("primary", Ink::OnAccent, primary(&p, false, false)),
                    ("primary hover", Ink::OnAccent, primary(&p, true, false)),
                    ("primary pressed", Ink::OnAccent, primary(&p, true, true)),
                    ("tag", Ink::Tag, p.card),
                    ("tag hover", Ink::Tag, p.hover),
                    ("tag pressed", Ink::Tag, selection),
                    ("segment", Ink::Text, p.button),
                    ("segment hover", Ink::Text, p.button_hover),
                    ("tile hover", Ink::Text, p.hover),
                    ("tile chosen", Ink::Text, selection),
                    ("body", Ink::Sec, p.card),
                ];
                for (name, ink, fill) in pairs {
                    let r = contrast(ink_rgb(&p, ink), fill);
                    assert!(r >= 4.5, "{what}: {name} {r:.2}");
                }
            }
        }
    }

    /// The shape pictures and tip badges follow the mascot picked in the
    /// setup, and "Tanpa maskot".
    #[test]
    fn the_island_colour_follows_the_chosen_mascot() {
        let look = CatLook::default();
        let corgi = CatLook { mascot: Mascot::Corgi, ..look };
        assert_eq!(
            island_rgb(Surface::Auto, look, Some(Mascot::Corgi)),
            Surface::Auto.resolve(coat_of(corgi), true).rgb()
        );
        assert_eq!(
            island_rgb(Surface::Auto, look, None),
            Surface::Auto.resolve(coat_of(look), false).rgb()
        );
    }

    #[test]
    fn the_still_frame_follows_the_state() {
        let s = State::new(
            Screen::Features,
            super::super::choices::Choices::vale(),
            crate::pages::PanelPages::fresh(),
            crate::i18n::Lang::Id,
            true,
        );
        assert_eq!(still_frame(&s), Frame::still(0.0, 1.0, Expr::Idle));
    }

    #[test]
    fn the_notch_focus_ring_keeps_square_top_corners_in_notch_style() {
        let closed = desk::notch_rect(0.0, 0.0, 2);
        let (tr, br) = desk::notch_radii(0.0, 0.0, closed);
        assert_eq!(notch_ring(closed, tr, br), (grow(closed, 3.0), 0.0, br + 3.0));

        let pill = desk::notch_rect(1.0, 0.0, 2);
        let (tr, br) = desk::notch_radii(1.0, 0.0, pill);
        assert_eq!(notch_ring(pill, tr, br), (grow(pill, 3.0), tr + 3.0, br + 3.0));

        let mid = desk::notch_rect(0.5, 0.0, 2);
        let (tr, br) = desk::notch_radii(0.5, 0.0, mid);
        assert!(tr > 0.0);
        assert_eq!(notch_ring(mid, tr, br), (grow(mid, 3.0), tr + 3.0, br + 3.0));
    }

    /// The desk text and decoration colours across every accent and window
    /// palette: the arrow and notch focus ring on the desk (3:1), the try line
    /// (prompt in secondary ink and confirmed in tag ink) on the card (4.5:1),
    /// and the clock on the island for every mascot and for no mascot (4.5:1).
    #[test]
    fn desk_colours_read() {
        let mascots = [
            Some(Mascot::Cat),
            Some(Mascot::Falk),
            Some(Mascot::Octopus),
            Some(Mascot::Corgi),
            None,
        ];
        for accent in Accent::ALL {
            for (surface, mode) in [
                (Surface::Espresso, WindowTheme::Light),
                (Surface::Espresso, WindowTheme::Dark),
                (Surface::Terminal, WindowTheme::Dark),
            ] {
                let p = window_for(*accent, surface, mode, false);
                let what = format!("{accent:?} {surface:?} {mode:?}");
                let desk = if p.light { DESK_LIGHT } else { DESK_DARK };
                assert!(contrast(tag_colors(&p).0, desk) >= 3.0, "{what}: arrow on desk");
                assert!(contrast(p.accent, desk) >= 3.0, "{what}: notch focus ring on desk");
                assert!(contrast(ink_rgb(&p, Ink::Sec), p.card) >= 4.5, "{what}: try line");
                assert!(contrast(ink_rgb(&p, Ink::Tag), p.card) >= 4.5, "{what}: try ok line");
            }
        }
        for surface in [Surface::Auto, Surface::Espresso, Surface::Terminal] {
            for mascot in mascots {
                let isl = island_rgb(surface, CatLook::default(), mascot);
                assert!(
                    contrast(ISLAND_TEXT, isl) >= 4.5,
                    "{surface:?} {mascot:?}: clock on the island"
                );
            }
        }
    }

    /// The real DirectWrite font (DM Sans, or JetBrains Mono): on every screen
    /// with Vale's and the longest mascot/open-mode names, the card clears an
    /// open 3-row pill panel by at least 8 dip, summary chips use at most two
    /// rows, and no line is cut.
    #[test]
    fn the_real_font_fits_every_card() {
        use crate::config::OpenMode;
        use crate::i18n::Lang;
        let screens = [Screen::Welcome, Screen::Shape, Screen::Mascot, Screen::Features, Screen::Open, Screen::Done];
        let mascots = [Some(Mascot::Cat), Some(Mascot::Falk), None];
        let modes = [OpenMode::Hover, OpenMode::HoverStay];
        for ui in [UiFont::Sans, UiFont::Mono] {
            let fonts = Fonts::new(ui).expect("DirectWrite");
            eprintln!("{ui:?} in {}", fonts.face.family);
            for screen in screens {
                for lang in [Lang::Id, Lang::En] {
                    for mascot in mascots {
                        for open_mode in modes {
                            let (card_top, panel_bottom, over, chip_rows) =
                                measure_card(&fonts, screen, lang, mascot, open_mode);
                            let what = format!("{ui:?} {screen:?} {lang:?} {mascot:?} {open_mode:?}");
                            assert!(
                                card_top >= panel_bottom + 8.0,
                                "{what}: card {card_top} panel {panel_bottom}"
                            );
                            assert!(over <= 0.5, "{what}: a line {over} too wide");
                            assert!(chip_rows <= 2, "{what}: summary chips took {chip_rows} rows");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_window_opening_on_welcome_moves_then_rests() {
        let s = State::new(
            Screen::Welcome,
            super::super::choices::Choices::vale(),
            crate::pages::PanelPages::fresh(),
            crate::i18n::Lang::Id,
            true,
        );
        let t0 = std::time::Instant::now();
        let m = opening_motion(&s, true, t0);
        assert!(m.moving(t0));
        assert!(!m.moving(t0 + std::time::Duration::from_millis(motion::ARROW_DELAY_MS + motion::ARROW_MS)));
        assert!(!opening_motion(&s, false, t0).moving(t0));
    }

    #[test]
    fn face_timer_delay_rounds_up_to_whole_milliseconds() {
        assert_eq!(ceil_ms(Duration::ZERO), 1);
        assert_eq!(ceil_ms(Duration::from_nanos(1)), 1);
        assert_eq!(ceil_ms(Duration::from_millis(1)), 1);
        assert_eq!(ceil_ms(Duration::from_nanos(1_000_001)), 2);
        assert_eq!(ceil_ms(Duration::from_millis(1399) + Duration::from_nanos(500_000)), 1400);
        assert_eq!(ceil_ms(Duration::from_millis(1400)), 1400);
    }

    #[test]
    fn face_timer_only_updates_when_the_due_time_changes() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;

        // Idle: no KillTimer.
        let (due, op) = face_timer_op(None, None, t0);
        assert_eq!((due, op), (None, FaceTimerOp::Keep));

        // First hold arms the timer once.
        let (due, op) = face_timer_op(due, Some(ms(1400)), t0);
        assert_eq!(op, FaceTimerOp::Set(1400));
        assert_eq!(due, Some(t0 + ms(1400)));

        // Subsequent frames for the same hold do not re-arm SetTimer (even with sub-ms jitter).
        let (due2, op) = face_timer_op(due, Some(ms(1384)), t0 + ms(16));
        assert_eq!((due2, op), (due, FaceTimerOp::Keep));
        let (due3, op) = face_timer_op(due2, Some(ms(1368) + Duration::from_nanos(100)), t0 + ms(32));
        assert_eq!((due3, op), (due, FaceTimerOp::Keep));

        // A new reaction extends the due time and re-arms once.
        let (due, op) = face_timer_op(due3, Some(ms(1400)), t0 + ms(500));
        assert_eq!(op, FaceTimerOp::Set(1400));
        assert_eq!(due, Some(t0 + ms(1900)));

        // Expiry kills the timer once; further idle frames are no-ops.
        let (due, op) = face_timer_op(due, None, t0 + ms(1900));
        assert_eq!((due, op), (None, FaceTimerOp::Kill));
        let (due, op) = face_timer_op(due, None, t0 + ms(1916));
        assert_eq!((due, op), (None, FaceTimerOp::Keep));

        // Clearing face_due on an early WM_TIMER fire re-arms for the remainder.
        let (due, op) = face_timer_op(None, Some(Duration::from_micros(500)), t0 + ms(1899));
        assert_eq!(op, FaceTimerOp::Set(1));
        assert!(due.is_some());
    }

    #[test]
    fn notch_geometry_cache_reuses_and_bounds_entries() {
        let d2d: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.expect("d2d");
        let mut cache = NotchGeomCache::new();
        let r = desk::notch_rect(0.0, 0.0, 2);
        let g1 = cache.get(&d2d, r, 0.0, 16.0).expect("geom");
        let g2 = cache.get(&d2d, r, -0.0, 16.0).expect("geom");
        assert_eq!(g1, g2);
        assert_eq!(cache.entries.len(), 1);
        for i in 1..=NOTCH_GEOM_CAP + 3 {
            let shifted = Rect { x: r.x + i as f32, ..r };
            let _ = cache.get(&d2d, shifted, 0.0, 16.0).expect("geom");
        }
        assert_eq!(cache.entries.len(), NOTCH_GEOM_CAP);
    }

    #[test]
    fn text_layout_cache_reuses_and_clears() {
        let fonts = Fonts::new(UiFont::Sans).expect("DirectWrite");
        let mut cache = TextLayoutCache::new();
        let a = cache.get(&fonts, "09.41", 13.0, true, 60.0, 42.0, TextAlign::Trailing).expect("tl");
        let b = cache.get(&fonts, "09.41", 13.0, true, 60.0, 42.0, TextAlign::Trailing).expect("tl");
        assert_eq!(a, b);
        let c = cache.get(&fonts, "09.41", 13.0, true, 60.0, 42.0, TextAlign::Center).expect("tl");
        assert_ne!(a, c);
        assert_eq!(cache.entries.len(), 2);
        cache.clear();
        assert!(cache.entries.is_empty());
    }
}
