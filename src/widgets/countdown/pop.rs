//! The countdown editor: one layered `ValeCountdownEdit` popup beside a card,
//! in the style of the reminder entry (`widgets/remind_pop.rs`): the title
//! field, Tanggal / Bulan / Tahun steppers, the "Pakai jam" switch that shows
//! Jam / Menit steppers (the popover grows), seven paper swatches, Batal and
//! Simpan. All the stepping is `entry::Draft`; this file draws and routes.
//!
//! The title is the project's hidden-EDIT pattern (`widgets/list_win.rs`): a
//! 1 x 1 px child EDIT that answers `WM_NCHITTEST` with `HTTRANSPARENT` and
//! paints nothing gives the IME, paste and undo; the popover draws the text,
//! the selection and a steady caret itself.
//!
//! Enter is Simpan; Esc, Batal, a click elsewhere and deactivation are Batal.
//! The result is queued and announced to the owner with `WM_APP_COUNTDOWN`,
//! once until drained. Nothing runs while it is closed.

use std::cell::{Cell, RefCell};

use chrono::{Datelike, Local, Timelike};
use windows::Win32::Foundation::{ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_ROUNDED_RECT,
    ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_HIT_TEST_METRICS, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    IDWriteTextLayout,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, ValidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{EM_GETSEL, EM_LIMITTEXT, EM_SETSEL, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_A, VK_CONTROL,
    VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DLGC_WANTALLKEYS, DefWindowProcW, DestroyCaret, DestroyWindow, ES_AUTOHSCROLL,
    GetWindowTextLengthW, GetWindowTextW, HMENU, IDC_ARROW, IDC_IBEAM, LoadCursorW, PostMessageW,
    RegisterClassExW, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetCursor,
    SetWindowPos, SetWindowTextW, ShowWindow, WA_INACTIVE, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_ACTIVATE, WM_CHAR, WM_CLEAR, WM_CLOSE, WM_COMMAND, WM_CUT, WM_DESTROY, WM_ERASEBKGND,
    WM_GETDLGCODE, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_STARTCOMPOSITION, WM_KEYDOWN,
    WM_KILLFOCUS, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY, WM_NCHITTEST,
    WM_NCPAINT, WM_PAINT, WM_PASTE, WM_SETCURSOR, WM_SETFOCUS, WM_UNDO, WNDCLASSEXW, WS_CHILD,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, Interface, PCWSTR, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::arrange_overlay::{Canvas, take_foreground};
use crate::capture::Rect as Px;
use crate::config::UiFont;
use crate::i18n::{self, Key, Lang, text};
use crate::shot_edit::gfx::color;
use crate::theme;
use crate::ui::geometry::Rect;
use crate::widgets::countdown::entry::Draft;
use crate::widgets::countdown::model::clip_title;
use crate::widgets::countdown::{TITLE_MAX, WM_APP_COUNTDOWN};
use crate::widgets::edit;
use crate::widgets::list;
use crate::widgets::paint::{Res, hit_index, settle_index};
use crate::widgets::sticky::{self, Paper};

const CLASS: PCWSTR = w!("ValeCountdownEdit");
const W: f32 = 300.0;
const PAD: f32 = 14.0;
const CAP_H: f32 = 18.0;
const FIELD_H: f32 = 34.0;
const ROW_H: f32 = 34.0;
const ARROW: f32 = 22.0;
const COL_GAP: f32 = 6.0;
const SWATCH: f32 = 24.0;
const BTN_H: f32 = 32.0;
const FIELD_PT: f32 = 13.0;
/// How far the title's text starts inside its field, and stops before its end.
const FIELD_TEXT_X: f32 = 10.0;
const SUBCLASS_ID: usize = 11;
const ID_TITLE: isize = 302;
/// A window is on screen only outside the tests.
const ON_SCREEN: bool = !cfg!(test);
const HTCLIENT: isize = 1;
const HTTRANSPARENT: isize = -1;
const EN_CHANGE: u32 = 0x0300;

/// What the editor ended with, for the owner.
#[derive(Clone, Debug, PartialEq)]
pub enum PopResult {
    Saved { id: String, draft: Draft },
    Cancelled { id: String },
}

/// What the pointer can act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Title,
    DayPrev,
    DayNext,
    MonthPrev,
    MonthNext,
    YearPrev,
    YearNext,
    UseTime,
    HourPrev,
    HourNext,
    MinPrev,
    MinNext,
    Paper(usize),
    Cancel,
    Save,
}

/// A stepper the wheel works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Day,
    Month,
    Year,
    Hour,
    Minute,
}

// ------------------------------------------------------------------ layout

/// Every part of the popover, in dip. The time row is there only while
/// "Pakai jam" is on, and the parts under it move down.
#[derive(Clone, Copy, Debug)]
struct Layout {
    h: f32,
    title_cap: Rect,
    field: Rect,
    date_cap: [Rect; 3],
    /// The day, month and year steppers: an arrow either end of the value.
    date: [Rect; 3],
    preview: Rect,
    switch_row: Rect,
    switch: Rect,
    time: Option<([Rect; 2], [Rect; 2])>,
    colour_cap: Rect,
    swatches: [Rect; 7],
    cancel: Rect,
    save: Rect,
}

fn cols<const N: usize>(y: f32, h: f32) -> [Rect; N] {
    let inner = W - 2.0 * PAD;
    let w = (inner - COL_GAP * (N as f32 - 1.0)) / N as f32;
    std::array::from_fn(|i| Rect { x: PAD + i as f32 * (w + COL_GAP), y, w, h })
}

fn layout(with_time: bool) -> Layout {
    let inner = W - 2.0 * PAD;
    let mut y = PAD;
    let title_cap = Rect { x: PAD, y, w: inner, h: CAP_H };
    y += CAP_H;
    let field = Rect { x: PAD, y, w: inner, h: FIELD_H };
    y += FIELD_H + 10.0;
    let date_cap = cols::<3>(y, CAP_H);
    y += CAP_H;
    let date = cols::<3>(y, ROW_H);
    y += ROW_H;
    let preview = Rect { x: PAD, y, w: inner, h: 20.0 };
    y += 20.0 + 6.0;
    let switch_row = Rect { x: PAD, y, w: inner, h: 32.0 };
    let switch = Rect { x: W - PAD - 36.0, y: y + 6.0, w: 36.0, h: 20.0 };
    y += 32.0 + 6.0;
    let time = with_time.then(|| {
        let caps = cols::<2>(y, CAP_H);
        let steppers = cols::<2>(y + CAP_H, ROW_H);
        y += CAP_H + ROW_H + 6.0;
        (caps, steppers)
    });
    let colour_cap = Rect { x: PAD, y, w: inner, h: CAP_H };
    y += CAP_H;
    let step = (inner - SWATCH) / 6.0;
    let swatches =
        std::array::from_fn(|i| Rect { x: PAD + i as f32 * step, y: y + 3.0, w: SWATCH, h: SWATCH });
    y += 30.0 + 14.0;
    let [cancel, save] = cols::<2>(y, BTN_H);
    y += BTN_H + PAD;
    Layout {
        h: y,
        title_cap,
        field,
        date_cap,
        date,
        preview,
        switch_row,
        switch,
        time,
        colour_cap,
        swatches,
        cancel,
        save,
    }
}

fn prev_of(block: Rect) -> Rect {
    Rect { x: block.x, y: block.y + (block.h - ARROW) / 2.0, w: ARROW, h: ARROW }
}

fn next_of(block: Rect) -> Rect {
    Rect { x: block.x + block.w - ARROW, ..prev_of(block) }
}

fn value_of(block: Rect) -> Rect {
    Rect { x: block.x + ARROW, w: block.w - 2.0 * ARROW, ..block }
}

/// The steppers' arrows with what they do.
fn arrows(lay: &Layout) -> Vec<(Rect, Item)> {
    let mut v = vec![
        (prev_of(lay.date[0]), Item::DayPrev),
        (next_of(lay.date[0]), Item::DayNext),
        (prev_of(lay.date[1]), Item::MonthPrev),
        (next_of(lay.date[1]), Item::MonthNext),
        (prev_of(lay.date[2]), Item::YearPrev),
        (next_of(lay.date[2]), Item::YearNext),
    ];
    if let Some((_, t)) = lay.time {
        v.extend([
            (prev_of(t[0]), Item::HourPrev),
            (next_of(t[0]), Item::HourNext),
            (prev_of(t[1]), Item::MinPrev),
            (next_of(t[1]), Item::MinNext),
        ]);
    }
    v
}

fn item_at(lay: &Layout, x: f32, y: f32) -> Option<Item> {
    if lay.field.contains(x, y) {
        return Some(Item::Title);
    }
    if let Some((_, item)) = arrows(lay).into_iter().find(|(r, _)| r.contains(x, y)) {
        return Some(item);
    }
    if lay.switch_row.contains(x, y) {
        return Some(Item::UseTime);
    }
    if let Some(i) = lay.swatches.iter().position(|r| r.contains(x, y)) {
        return Some(Item::Paper(i));
    }
    if lay.cancel.contains(x, y) {
        return Some(Item::Cancel);
    }
    lay.save.contains(x, y).then_some(Item::Save)
}

/// The field under a point, for the wheel: its whole stepper.
fn field_at(lay: &Layout, x: f32, y: f32) -> Option<Field> {
    let date = [Field::Day, Field::Month, Field::Year];
    if let Some(i) = lay.date.iter().position(|r| r.contains(x, y)) {
        return Some(date[i]);
    }
    let (_, t) = lay.time?;
    let time = [Field::Hour, Field::Minute];
    t.iter().position(|r| r.contains(x, y)).map(|i| time[i])
}

/// `d` after a click on `item` (the title, Batal and Simpan change nothing).
fn stepped(d: &mut Draft, item: Item, this_year: i32) {
    match item {
        Item::DayPrev => d.step_day(-1),
        Item::DayNext => d.step_day(1),
        Item::MonthPrev => d.step_month(-1),
        Item::MonthNext => d.step_month(1),
        Item::YearPrev => d.step_year(-1, this_year),
        Item::YearNext => d.step_year(1, this_year),
        Item::UseTime => d.set_use_time(d.time.is_none()),
        Item::HourPrev => d.step_hour(-1),
        Item::HourNext => d.step_hour(1),
        Item::MinPrev => d.step_minute(-1),
        Item::MinNext => d.step_minute(1),
        Item::Paper(i) => d.paper = Paper::ALL[i.min(Paper::ALL.len() - 1)],
        Item::Title | Item::Cancel | Item::Save => {}
    }
}

/// `d` after the wheel turned over `field` by `notches` (up is later).
fn wheeled(d: &mut Draft, field: Field, notches: i32, this_year: i32) {
    match field {
        Field::Day => d.step_day(notches),
        Field::Month => d.step_month(notches),
        Field::Year => d.step_year(notches, this_year),
        Field::Hour => d.step_hour(notches),
        Field::Minute => d.step_minute(notches),
    }
}

/// Whole notches in `delta` plus what was kept in `rest` (120 a notch), so a
/// touchpad's small deltas add up to a step; turning the other way drops what
/// was kept.
fn wheel_steps(rest: &mut i32, delta: i32) -> i32 {
    if rest.signum() * delta.signum() < 0 {
        *rest = 0;
    }
    *rest += delta;
    let notches = *rest / 120;
    *rest -= notches * 120;
    notches
}

/// The popover's top-left (px) beside the card `beside`: right of it, else
/// left, else below; always inside `work`.
fn place(beside: Px, work: Px, size: (i32, i32), gap: i32) -> (i32, i32) {
    let (w, h) = size;
    let (x, y) = if beside.right() + gap + w <= work.right() {
        (beside.right() + gap, beside.y)
    } else if beside.x - gap - w >= work.x {
        (beside.x - gap - w, beside.y)
    } else {
        (beside.x, beside.bottom() + gap)
    };
    (
        x.clamp(work.x, (work.right() - w).max(work.x)),
        y.clamp(work.y, (work.bottom() - h).max(work.y)),
    )
}

/// The month's short name: "Des", "Dec".
fn month_name(lang: Lang, d: chrono::NaiveDate) -> String {
    let s = i18n::short_date(lang, d);
    s.split_once(' ').map_or(s.clone(), |(_, m)| m.to_owned())
}

// ------------------------------------------------------------------ events

thread_local! {
    static EVENTS: RefCell<Vec<PopResult>> = const { RefCell::new(Vec::new()) };
    static POSTED: Cell<bool> = const { Cell::new(false) };
    static OWNER: Cell<isize> = const { Cell::new(0) };
    static POP: RefCell<Option<Pop>> = const { RefCell::new(None) };
}

/// Queues `r` and tells the owner once (`WM_APP_COUNTDOWN`).
fn push(r: PopResult) {
    EVENTS.with(|e| e.borrow_mut().push(r));
    if !POSTED.with(|p| p.replace(true)) {
        let owner = OWNER.with(Cell::get);
        if owner != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(owner as *mut _)), WM_APP_COUNTDOWN, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// What the editor ended with since the last call.
pub fn drain() -> Vec<PopResult> {
    POSTED.with(|p| p.set(false));
    EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()))
}

// ------------------------------------------------------------------ state

struct Pop {
    hwnd: HWND,
    edit: HWND,
    id: String,
    /// The card (px) and the work area of its monitor, for a re-place when
    /// the popover grows or shrinks.
    beside: Px,
    work: Px,
    scale: f32,
    origin: (i32, i32),
    draft: Draft,
    this_year: i32,
    lang: Lang,
    res: Res,
    canvas: Option<Canvas>,
    hover: Option<Item>,
    tracking: bool,
    /// The EDIT's selection (start, end), UTF-16 units of the title.
    sel: (usize, usize),
    focused: bool,
    /// How far the title is scrolled sideways, dip.
    scroll_x: f32,
    /// Set by Simpan; anything else that closes it is Batal.
    result: Option<PopResult>,
    closing: bool,
    /// What the wheel turned short of a whole notch (a touchpad), `wheel_steps`.
    wheel_rest: i32,
}

fn with<R>(f: impl FnOnce(&mut Pop) -> R) -> Option<R> {
    POP.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        guard.as_mut().map(f)
    })
}

#[cfg(test)]
pub fn is_open() -> bool {
    POP.with(|cell| cell.try_borrow().map(|p| p.is_some()).unwrap_or(true))
}

fn lay_of(p: &Pop) -> Layout {
    layout(p.draft.time.is_some())
}

// ------------------------------------------------------------------ window

fn register() -> bool {
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return false;
    };
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default();
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(pop_proc),
        hInstance: module.into(),
        hCursor: cursor,
        lpszClassName: CLASS,
        ..Default::default()
    };
    unsafe {
        if RegisterClassExW(&wc) == 0 {
            return windows::core::Error::from_thread().code()
                == ERROR_CLASS_ALREADY_EXISTS.to_hresult();
        }
    }
    true
}

/// The work area and DPI of the monitor holding `pt` (px).
fn monitor_at(pt: (i32, i32)) -> (Px, u32) {
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: pt.0, y: pt.1 }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let work = if GetMonitorInfoW(monitor, &mut info).as_bool() {
            let r = info.rcWork;
            Px::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
        } else {
            Px::new(0, 0, 1920, 1040)
        };
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err() {
            dx = 96;
        }
        (work, dx.max(96))
    }
}

#[cfg(test)]
thread_local! {
    /// Makes the next window creation fail, for the tests.
    static FAIL_OPEN: Cell<bool> = const { Cell::new(false) };
}

#[cfg(test)]
fn open_fails() -> bool {
    FAIL_OPEN.with(Cell::get)
}

#[cfg(not(test))]
fn open_fails() -> bool {
    false
}

/// Opens the editor for the countdown `id` beside its card (`beside_px`),
/// holding `draft`. One at a time: an editor open for another countdown is
/// closed first (Batal); one already open for `id` stays as it is and comes
/// to the front, with no result. Every other open ends in one result, even
/// when the window cannot be made (Batal at once).
pub fn open(owner: HWND, id: &str, beside_px: Px, draft: Draft, lang: Lang, font: UiFont) {
    OWNER.with(|o| o.set(owner.0 as isize));
    if let Some((h, e)) = with(|p| (p.id == id).then_some((p.hwnd, p.edit))).flatten() {
        if ON_SCREEN {
            take_foreground(h);
        }
        unsafe {
            let _ = SetFocus(Some(e));
        }
        return;
    }
    close();
    if !make(id, beside_px, draft, lang, font) {
        push(PopResult::Cancelled { id: id.to_owned() });
    }
}

/// Makes the window and its EDIT. False when no window was made (nothing
/// pushed yet); a window that goes again pushes its own result.
fn make(id: &str, beside_px: Px, mut draft: Draft, lang: Lang, font: UiFont) -> bool {
    if open_fails() || !register() {
        return false;
    }
    // The title holds at most `TITLE_MAX` characters from the start: a longer
    // one would make `title_changed` put it back on every EN_CHANGE, forever.
    draft.title = clip_title(&draft.title);
    let Ok(res) = Res::new(font) else { return false };
    let (work, dpi) = monitor_at((beside_px.x + beside_px.w / 2, beside_px.y + beside_px.h / 2));
    let scale = list::scale_of(dpi);
    let size = list::size_px(W, layout(draft.time.is_some()).h, scale);
    let origin = place(beside_px, work, size, (8.0 * scale).round() as i32);
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return false;
    };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            w!("Vale countdown"),
            WS_POPUP,
            origin.0,
            origin.1,
            size.0,
            size.1,
            None,
            None,
            Some(module.into()),
            None,
        )
    };
    let Ok(hwnd) = hwnd else { return false };
    let canvas = Canvas::with_gfx(res.gfx.clone(), size).ok();
    let title = draft.title.clone();
    POP.with(|cell| {
        *cell.borrow_mut() = Some(Pop {
            hwnd,
            edit: HWND::default(),
            id: id.to_owned(),
            beside: beside_px,
            work,
            scale,
            origin,
            draft,
            this_year: Local::now().year(),
            lang,
            res,
            canvas,
            hover: None,
            tracking: false,
            sel: (0, 0),
            focused: false,
            scroll_x: 0.0,
            result: None,
            closing: false,
            wheel_rest: 0,
        });
    });
    redraw();
    if ON_SCREEN {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        take_foreground(hwnd);
    }
    // The EDIT comes last, once the window is up and drawn (made earlier, it
    // painted a white box over the bitmap: `sticky-note-list`'s gotcha).
    let Some(edit_hwnd) = create_edit(hwnd, scale) else {
        // The window goes and pushes Batal itself.
        close();
        return true;
    };
    let _ = with(|p| p.edit = edit_hwnd);
    unsafe {
        let _ = SetWindowTextW(edit_hwnd, &HSTRING::from(title.as_str()));
        let end = title.encode_utf16().count();
        SendMessageW(edit_hwnd, EM_SETSEL, Some(WPARAM(end)), Some(LPARAM(end as isize)));
        let _ = SetFocus(Some(edit_hwnd));
    }
    title_changed();
    true
}

/// The title EDIT's place (px, client): one pixel at the field's text
/// origin, where the IME's composition window is placed from.
fn edit_rect(scale: f32) -> (i32, i32, i32, i32) {
    let f = layout(false).field;
    (((f.x + FIELD_TEXT_X) * scale).round() as i32, (f.y * scale).round() as i32, 1, 1)
}

fn create_edit(parent: HWND, scale: f32) -> Option<HWND> {
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    let (x, y, w, h) = edit_rect(scale);
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            x,
            y,
            w,
            h,
            Some(parent),
            Some(HMENU(ID_TITLE as *mut _)),
            Some(module.into()),
            None,
        )
    }
    .ok()?;
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(edit_proc), SUBCLASS_ID, 0);
        // UTF-16 units: room for `TITLE_MAX` characters of any kind; the
        // characters past it are refused in `title_changed`.
        SendMessageW(hwnd, EM_LIMITTEXT, Some(WPARAM(TITLE_MAX * 2)), Some(LPARAM(0)));
    }
    Some(hwnd)
}

/// Closes the editor as Batal (nothing if it is closed).
pub fn close() {
    let _ = with(|p| p.closing = true);
    let hwnd = POP.with(|cell| cell.try_borrow().ok().and_then(|p| p.as_ref().map(|p| p.hwnd)));
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}

/// Asks the window to close itself (from inside a handler): `WM_CLOSE`.
fn post_close() {
    let hwnd = POP.with(|cell| cell.try_borrow().ok().and_then(|p| p.as_ref().map(|p| p.hwnd)));
    if let Some(h) = hwnd {
        unsafe {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

/// Simpan: the draft is the result; the window closes (posted).
fn save() {
    let _ = with(|p| {
        p.result = Some(PopResult::Saved { id: p.id.clone(), draft: p.draft.clone() });
    });
    post_close();
}

/// The switch changed the height: the window is re-placed at its new size.
fn resize() {
    let todo = with(|p| {
        let size = list::size_px(W, lay_of(p).h, p.scale);
        let origin = place(p.beside, p.work, size, (8.0 * p.scale).round() as i32);
        p.origin = origin;
        p.canvas = Canvas::with_gfx(p.res.gfx.clone(), size).ok();
        (p.hwnd, origin, size)
    });
    if let Some((h, origin, size)) = todo {
        unsafe {
            let _ = SetWindowPos(h, None, origin.0, origin.1, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

// ------------------------------------------------------------------ the title

fn edit_text(edit: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(edit) }.max(0) as usize;
    let mut buf = vec![0u16; len + 1];
    let n = unsafe { GetWindowTextW(edit, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n.min(len)])
}

fn edit_selection(edit: HWND) -> (usize, usize) {
    let (mut a, mut b) = (0u32, 0u32);
    unsafe {
        SendMessageW(
            edit,
            EM_GETSEL,
            Some(WPARAM(&mut a as *mut u32 as usize)),
            Some(LPARAM(&mut b as *mut u32 as isize)),
        );
    }
    (a as usize, b as usize)
}

/// The title after `now` replaced `prev` (selection `sel`, UTF-16 units),
/// when `now` has more than `TITLE_MAX` characters: the insert at the
/// selection keeps only its first characters that fit, and the caret goes
/// after them (a typed character on a full title is refused, the caret
/// stays). An edit that is no insert at the selection brings `prev` and its
/// selection back. `None` when `now` fits.
fn fit_insert(prev: &str, sel: (usize, usize), now: &str) -> Option<(String, (usize, usize))> {
    if now.chars().count() <= TITLE_MAX {
        return None;
    }
    let p: Vec<u16> = prev.encode_utf16().collect();
    let n: Vec<u16> = now.encode_utf16().collect();
    let (a, b) = (sel.0.min(sel.1).min(p.len()), sel.0.max(sel.1).min(p.len()));
    let tail = p.len() - b;
    if n.len() < a + tail || n[..a] != p[..a] || n[n.len() - tail..] != p[b..] {
        return Some((prev.to_owned(), sel));
    }
    let (head, rest) = (String::from_utf16_lossy(&p[..a]), String::from_utf16_lossy(&p[b..]));
    let room = TITLE_MAX.saturating_sub(head.chars().count() + rest.chars().count());
    let added: String = String::from_utf16_lossy(&n[a..n.len() - tail]).chars().take(room).collect();
    let caret = a + added.encode_utf16().count();
    Some((format!("{head}{added}{rest}"), (caret, caret)))
}

/// Reads the EDIT into the draft. A text past `TITLE_MAX` characters (a
/// paste, or a key on a full title) is put back as `fit_insert` says.
fn title_changed() {
    let over = with(|p| {
        let t = edit_text(p.edit);
        if let Some((fixed, sel)) = fit_insert(&p.draft.title, p.sel, &t) {
            p.draft.title = fixed.clone();
            p.sel = sel;
            return Some((p.edit, fixed, sel));
        }
        p.sel = edit_selection(p.edit);
        p.draft.title = t;
        None
    })
    .flatten();
    if let Some((e, fixed, (a, b))) = over {
        unsafe {
            let _ = SetWindowTextW(e, &HSTRING::from(fixed.as_str()));
            SendMessageW(e, EM_SETSEL, Some(WPARAM(a)), Some(LPARAM(b as isize)));
        }
        let _ = with(|p| p.sel = edit_selection(p.edit));
    }
    redraw();
}

/// The title laid out in one line.
fn title_layout(res: &Res, s: &str) -> Option<IDWriteTextLayout> {
    let l = res.layout(s, FIELD_PT, 400, 10_000.0).ok()?;
    unsafe {
        let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    }
    Some(l)
}

fn caret_x(layout: &IDWriteTextLayout, index: usize) -> f32 {
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let mut m = DWRITE_HIT_TEST_METRICS::default();
    if unsafe { layout.HitTestTextPosition(index as u32, false, &mut x, &mut y, &mut m) }.is_ok() {
        x
    } else {
        0.0
    }
}

/// The index in `s` at `x` dip from the start of its text.
fn index_at(res: &Res, s: &str, x: f32) -> usize {
    let Some(layout) = title_layout(res, s) else {
        return 0;
    };
    let units: Vec<u16> = s.encode_utf16().collect();
    let (mut trailing, mut inside) = (windows::core::BOOL(0), windows::core::BOOL(0));
    let mut m = DWRITE_HIT_TEST_METRICS::default();
    if unsafe { layout.HitTestPoint(x.max(0.0), 1.0, &mut trailing, &mut inside, &mut m) }.is_err() {
        return units.len();
    }
    settle_index(&units, hit_index(m.textPosition, m.length, trailing.as_bool())).min(units.len())
}

// ------------------------------------------------------------------ drawing

fn rr(r: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h },
        radiusX: radius,
        radiusY: radius,
    }
}

fn redraw() {
    let _ = with(paint);
}

fn paint(p: &mut Pop) {
    let pal = theme::current_window();
    let t = theme::current();
    let island = theme::island(t.accent, t.surface);
    let k = p.scale;
    let lay = lay_of(p);
    let field = lay.field;
    let view_w = field.w - 2.0 * FIELD_TEXT_X;
    let t_layout = title_layout(&p.res, &p.draft.title);
    // The EDIT reports (start, end): the caret is at the end.
    let caret_at = t_layout.as_ref().map_or(0.0, |l| caret_x(l, p.sel.1));
    p.scroll_x = list::follow_caret(p.scroll_x, caret_at, view_w);
    edit::place_ime(p.edit, ((caret_at - p.scroll_x) * k).round() as i32, 0);
    let Pop { hwnd, origin, res, canvas, draft, lang, hover, sel, focused, scroll_x, .. } = &*p;
    let Some(canvas) = canvas else { return };
    let (lang, hover) = (*lang, *hover);
    let _ = canvas.paint_with(*hwnd, *origin, 0.0, 255, |c| {
        let (rt, brush, _) = c.parts();
        let Ok(rt) = rt.cast::<ID2D1RenderTarget>() else {
            return;
        };
        let set = |rgb: u32, a: f32| unsafe { brush.SetColor(&color(rgb, a)) };
        let set_rgba = |rgba: u32, mul: f32| unsafe {
            brush.SetColor(&color(rgba >> 8, (rgba & 0xFF) as f32 / 255.0 * mul))
        };
        let fill = |r: Rect, radius: f32| unsafe { rt.FillRoundedRectangle(&rr(r, radius), brush) };
        let stroke = |r: Rect, radius: f32, w: f32| unsafe {
            rt.DrawRoundedRectangle(&rr(r, radius), brush, w, None)
        };
        let label = |s: &str, r: Rect, size: f32, weight: u16, ink: u32, center: bool| {
            let Ok(l) = res.layout(s, size, weight, r.w) else { return };
            unsafe {
                let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                let _ = l.SetMaxHeight(r.h);
                let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                if center {
                    let _ = l.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                }
                if let Ok(sign) = res.gfx.dwrite.CreateEllipsisTrimmingSign(&l) {
                    let trimming = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = l.SetTrimming(&trimming, &sign);
                }
                brush.SetColor(&color(ink, 1.0));
                rt.DrawTextLayout(Vector2::new(r.x, r.y), &l, brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
            }
        };
        let caption = |s: &str, r: Rect, center: bool| label(s, r, 11.5, 500, pal.secondary, center);
        unsafe { rt.SetTransform(&Matrix3x2::scale(k, k)) };

        // The plate, with a hairline.
        let whole = Rect { x: 0.5, y: 0.5, w: W - 1.0, h: lay.h - 1.0 };
        set(pal.popover, 1.0);
        fill(whole, 12.0);
        set_rgba(pal.border, 2.0);
        stroke(whole, 12.0, 1.0);

        // Judul: the field, its text (or the placeholder), selection and caret.
        caption(text(lang, Key::CountdownTitle), lay.title_cap, false);
        set(pal.field, 1.0);
        fill(field, 8.0);
        if *focused {
            set(pal.accent, 0.9);
            let ring = Rect { x: field.x + 0.75, y: field.y + 0.75, w: field.w - 1.5, h: field.h - 1.5 };
            stroke(ring, 7.5, 1.5);
        } else {
            set_rgba(pal.border, 2.0);
            stroke(Rect { x: field.x + 0.5, y: field.y + 0.5, w: field.w - 1.0, h: field.h - 1.0 }, 7.5, 1.0);
        }
        let text_box = Rect { x: field.x + FIELD_TEXT_X, y: field.y, w: view_w, h: field.h };
        if draft.title.is_empty() {
            label(text(lang, Key::CountdownName), text_box, FIELD_PT, 400, pal.tertiary, false);
        } else if let Some(q) = &t_layout {
            unsafe {
                rt.PushAxisAlignedClip(
                    &D2D_RECT_F {
                        left: text_box.x,
                        top: text_box.y,
                        right: text_box.x + text_box.w,
                        bottom: text_box.y + text_box.h,
                    },
                    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                );
                let _ = q.SetMaxHeight(text_box.h);
                let _ = q.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            }
            let ox = text_box.x - scroll_x;
            if sel.0 != sel.1 {
                let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
                let mut count = 0u32;
                let _ = unsafe { q.HitTestTextRange(a as u32, (b - a) as u32, 0.0, 0.0, None, &mut count) };
                let mut metrics = vec![DWRITE_HIT_TEST_METRICS::default(); count as usize];
                if unsafe {
                    q.HitTestTextRange(a as u32, (b - a) as u32, 0.0, 0.0, Some(&mut metrics), &mut count)
                }
                .is_ok()
                {
                    set_rgba(pal.selection, 1.0);
                    for m in metrics.iter().take(count as usize) {
                        fill(Rect { x: ox + m.left, y: text_box.y + m.top, w: m.width, h: m.height }, 2.0);
                    }
                }
            }
            set(pal.text, 1.0);
            unsafe { rt.DrawTextLayout(Vector2::new(ox, text_box.y), q, brush, D2D1_DRAW_TEXT_OPTIONS_CLIP) };
            unsafe { rt.PopAxisAlignedClip() };
        }
        // The caret: steady, only with the keyboard and no selection.
        if *focused && sel.0 == sel.1 {
            let x = text_box.x + caret_at - scroll_x;
            set(pal.text, 1.0);
            unsafe {
                rt.FillRectangle(
                    &D2D_RECT_F {
                        left: x,
                        top: field.y + 9.0,
                        right: x + 1.5,
                        bottom: field.y + field.h - 9.0,
                    },
                    brush,
                );
            }
        }

        // A stepper: an arrow either side of its value.
        let stepper = |block: Rect, value: &str, prev: Item, next: Item| {
            for (r, item, glyph) in [(prev_of(block), prev, "\u{2039}"), (next_of(block), next, "\u{203A}")] {
                set(if hover == Some(item) { pal.button_hover } else { pal.button }, 1.0);
                fill(r, 7.0);
                label(glyph, r, 15.0, 500, pal.text, true);
            }
            label(value, value_of(block), 14.0, 600, pal.text, true);
        };

        // Tanggal / Bulan / Tahun, and the whole date under them.
        let date_keys = [Key::CountdownDay, Key::CountdownMonth, Key::CountdownYear];
        for (r, key) in lay.date_cap.iter().zip(date_keys) {
            caption(text(lang, key), *r, true);
        }
        stepper(lay.date[0], &draft.date.day().to_string(), Item::DayPrev, Item::DayNext);
        stepper(lay.date[1], &month_name(lang, draft.date), Item::MonthPrev, Item::MonthNext);
        stepper(lay.date[2], &draft.date.year().to_string(), Item::YearPrev, Item::YearNext);
        caption(&i18n::editor_date(lang, draft.date), lay.preview, true);

        // Pakai jam, and the switch.
        let sw = lay.switch_row;
        if hover == Some(Item::UseTime) {
            set(pal.hover, 1.0);
            fill(Rect { x: sw.x - 6.0, w: sw.w + 12.0, ..sw }, 8.0);
        }
        label(text(lang, Key::CountdownUseTime), Rect { w: sw.w - 48.0, ..sw }, 13.0, 500, pal.text, false);
        let on = draft.time.is_some();
        let s = lay.switch;
        set(if on { pal.accent } else { pal.button_hover }, 1.0);
        fill(s, s.h / 2.0);
        let knob_x = if on { s.x + s.w - s.h / 2.0 } else { s.x + s.h / 2.0 };
        set(if on { pal.on_accent } else { pal.text }, 1.0);
        unsafe {
            rt.FillEllipse(
                &D2D1_ELLIPSE { point: Vector2::new(knob_x, s.y + s.h / 2.0), radiusX: 7.0, radiusY: 7.0 },
                brush,
            );
        }

        // Jam / Menit, while the switch is on.
        if let (Some((caps, steppers)), Some(time)) = (lay.time, draft.time) {
            caption(text(lang, Key::CountdownHour), caps[0], true);
            caption(text(lang, Key::CountdownMinute), caps[1], true);
            stepper(steppers[0], &format!("{:02}", time.hour()), Item::HourPrev, Item::HourNext);
            stepper(steppers[1], &format!("{:02}", time.minute()), Item::MinPrev, Item::MinNext);
        }

        // Warna: the seven papers, the chosen one ringed.
        caption(text(lang, Key::CountdownColour), lay.colour_cap, false);
        for (i, (r, paper)) in lay.swatches.iter().zip(Paper::ALL).enumerate() {
            let centre = Vector2::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
            let ell = |rad: f32| D2D1_ELLIPSE { point: centre, radiusX: rad, radiusY: rad };
            if paper == Paper::Kaca {
                crate::widgets::art::draw_kaca_swatch(&rt, brush, *r);
                if hover == Some(Item::Paper(i)) {
                    set(pal.text, 0.45);
                    unsafe { rt.DrawEllipse(&ell(r.w / 2.0 - 0.5), brush, 1.0, None) };
                }
            } else {
                set(sticky::tones(paper, &island, t.accent).fill, 1.0);
                unsafe { rt.FillEllipse(&ell(r.w / 2.0), brush) };
                set(pal.text, if hover == Some(Item::Paper(i)) { 0.45 } else { 0.22 });
                unsafe { rt.DrawEllipse(&ell(r.w / 2.0 - 0.5), brush, 1.0, None) };
            }
            if draft.paper == paper {
                set(pal.accent, 1.0);
                unsafe { rt.DrawEllipse(&ell(r.w / 2.0 + 3.0), brush, 2.0, None) };
            }
        }

        // Batal and Simpan (always enabled: a past date is allowed).
        set(if hover == Some(Item::Cancel) { pal.button_hover } else { pal.button }, 1.0);
        fill(lay.cancel, 9.0);
        label(text(lang, Key::Cancel), lay.cancel, 12.5, 500, pal.text, true);
        set(pal.accent, if hover == Some(Item::Save) { 0.88 } else { 1.0 });
        fill(lay.save, 9.0);
        label(text(lang, Key::Save), lay.save, 12.5, 600, pal.on_accent, true);
        unsafe { rt.SetTransform(&Matrix3x2::identity()) };
    });
}

// ------------------------------------------------------------------ messages

fn xy(l: LPARAM) -> (i32, i32) {
    ((l.0 & 0xFFFF) as i16 as i32, ((l.0 >> 16) & 0xFFFF) as i16 as i32)
}

fn to_dip(p: &Pop, x: i32, y: i32) -> (f32, f32) {
    (x as f32 / p.scale, y as f32 / p.scale)
}

/// A press at client (`x`, `y`) px.
fn left_down(x: i32, y: i32) {
    enum Act {
        Nothing,
        Redraw,
        Resize,
        Caret(HWND, usize),
        Cancel,
        Save,
    }
    let act = with(|p| {
        let (dx, dy) = to_dip(p, x, y);
        let lay = lay_of(p);
        match item_at(&lay, dx, dy) {
            None => Act::Nothing,
            Some(Item::Cancel) => Act::Cancel,
            Some(Item::Save) => Act::Save,
            Some(Item::Title) => {
                let at = dx - lay.field.x - FIELD_TEXT_X + p.scroll_x;
                Act::Caret(p.edit, index_at(&p.res, &p.draft.title, at))
            }
            Some(item) => {
                stepped(&mut p.draft, item, p.this_year);
                if item == Item::UseTime { Act::Resize } else { Act::Redraw }
            }
        }
    })
    .unwrap_or(Act::Nothing);
    match act {
        Act::Nothing => {}
        Act::Redraw => redraw(),
        Act::Resize => {
            resize();
            redraw();
        }
        Act::Caret(e, at) => {
            unsafe {
                let _ = SetFocus(Some(e));
                SendMessageW(e, EM_SETSEL, Some(WPARAM(at)), Some(LPARAM(at as isize)));
            }
            title_changed();
        }
        Act::Cancel => close(),
        Act::Save => save(),
    }
}

/// What the title EDIT's subclass tells the popover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditKey {
    Escape,
    Enter,
    /// The text or the selection may have changed.
    Changed,
    Focus(bool),
}

/// Handles `key`; true when the popover took it (the EDIT must not see it).
fn edit_key(key: EditKey) -> bool {
    match key {
        EditKey::Escape => {
            post_close();
            true
        }
        EditKey::Enter => {
            save();
            true
        }
        EditKey::Changed => {
            title_changed();
            false
        }
        EditKey::Focus(on) => {
            let _ = with(|p| p.focused = on);
            title_changed();
            false
        }
    }
}

unsafe extern "system" fn pop_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            let (x, y) = xy(lparam);
            let changed = with(|p| {
                if !p.tracking {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    p.tracking = unsafe { TrackMouseEvent(&mut track) }.is_ok();
                }
                let (dx, dy) = to_dip(p, x, y);
                let item = item_at(&lay_of(p), dx, dy);
                let changed = p.hover != item;
                p.hover = item;
                changed
            })
            .unwrap_or(false);
            if changed {
                redraw();
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            let changed = with(|p| {
                p.tracking = false;
                p.hover.take().is_some()
            })
            .unwrap_or(false);
            if changed {
                redraw();
            }
            return LRESULT(0);
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as isize == HTCLIENT {
                let over_title = with(|p| p.hover == Some(Item::Title)).unwrap_or(false);
                unsafe {
                    if let Ok(c) = LoadCursorW(None, if over_title { IDC_IBEAM } else { IDC_ARROW }) {
                        SetCursor(Some(c));
                    }
                }
                return LRESULT(1);
            }
        }
        WM_LBUTTONDOWN => {
            let (x, y) = xy(lparam);
            left_down(x, y);
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            // The wheel's point is in screen px.
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let (sx, sy) = xy(lparam);
            let changed = with(|p| {
                let notches = wheel_steps(&mut p.wheel_rest, delta);
                let (dx, dy) = to_dip(p, sx - p.origin.0, sy - p.origin.1);
                let field = field_at(&lay_of(p), dx, dy).filter(|_| notches != 0);
                if let Some(field) = field {
                    wheeled(&mut p.draft, field, notches, p.this_year);
                }
                field.is_some()
            })
            .unwrap_or(false);
            if changed {
                redraw();
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let key = (wparam.0 & 0xFFFF) as u16;
            if key == VK_ESCAPE.0 {
                post_close();
            } else if key == VK_RETURN.0 {
                save();
            }
            return LRESULT(0);
        }
        // The title's text changed.
        WM_COMMAND => {
            if ((wparam.0 >> 16) & 0xFFFF) as u32 == EN_CHANGE {
                title_changed();
            }
            return LRESULT(0);
        }
        WM_SETFOCUS => {
            // The keyboard belongs to the title.
            if let Some(e) = with(|p| p.edit) {
                unsafe {
                    let _ = SetFocus(Some(e));
                }
            }
            return LRESULT(0);
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE && !with(|p| p.closing).unwrap_or(true) {
                post_close();
            }
            return LRESULT(0);
        }
        WM_CLOSE => {
            close();
            return LRESULT(0);
        }
        WM_DESTROY => {
            let gone = POP.with(|cell| cell.try_borrow_mut().ok().and_then(|mut p| p.take()));
            if let Some(p) = gone {
                push(p.result.unwrap_or(PopResult::Cancelled { id: p.id }));
            }
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

// ------------------------------------------------------------------ the EDIT's subclass

fn ctrl_down() -> bool {
    unsafe { GetKeyState(i32::from(VK_CONTROL.0)) < 0 }
}

unsafe extern "system" fn edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        // Never hit: every press goes through it to the popover.
        WM_NCHITTEST => return LRESULT(HTTRANSPARENT),
        // Never drawn: a layered window's children can still paint over its
        // bitmap, so the EDIT paints nothing at all.
        WM_PAINT => {
            unsafe {
                let _ = ValidateRect(Some(hwnd), None);
            }
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCPAINT => return LRESULT(0),
        WM_GETDLGCODE => {
            let code = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            return LRESULT(code.0 | DLGC_WANTALLKEYS as isize);
        }
        WM_KEYDOWN => {
            let key = (wparam.0 & 0xFFFF) as u16;
            let mine = match key {
                k if k == VK_ESCAPE.0 => Some(EditKey::Escape),
                k if k == VK_RETURN.0 => Some(EditKey::Enter),
                _ => None,
            };
            if let Some(k) = mine
                && edit_key(k)
            {
                return LRESULT(0);
            }
            if key == VK_A.0 && ctrl_down() {
                unsafe {
                    SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                }
                edit_key(EditKey::Changed);
                return LRESULT(0);
            }
            let r = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            edit_key(EditKey::Changed);
            return r;
        }
        WM_CHAR => {
            // Esc, Enter, Tab and Ctrl+A are handled on the key down: their
            // characters must not beep or type.
            let ch = (wparam.0 & 0xFFFF) as u16;
            if matches!(ch, 0x1B | 0x0D | 0x09 | 0x01) {
                return LRESULT(0);
            }
            let r = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            edit_key(EditKey::Changed);
            return r;
        }
        WM_PASTE | WM_CUT | WM_CLEAR | WM_UNDO | WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION
        | WM_IME_ENDCOMPOSITION => {
            let r = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            edit_key(EditKey::Changed);
            return r;
        }
        WM_SETFOCUS => {
            let r = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            // The EDIT's own caret is not wanted: the popover draws a steady one.
            unsafe {
                let _ = DestroyCaret();
            }
            edit_key(EditKey::Focus(true));
            return r;
        }
        WM_KILLFOCUS => {
            let r = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            edit_key(EditKey::Focus(false));
            return r;
        }
        WM_MOUSEWHEEL => {
            // The popover's steppers take the wheel.
            if let Some(h) = with(|p| p.hwnd) {
                unsafe {
                    SendMessageW(h, msg, Some(wparam), Some(lparam));
                }
            }
            return LRESULT(0);
        }
        WM_NCDESTROY => unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(edit_proc), SUBCLASS_ID);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetWindowLongPtrW, GWL_EXSTYLE, IsWindowVisible, MSG, PM_REMOVE,
        PeekMessageW,
    };

    #[test]
    fn seven_swatches_fit() {
        for with_time in [false, true] {
            let rects = layout(with_time).swatches;
            assert_eq!(rects.len(), 7);
            for r in &rects {
                assert!(r.x >= PAD && r.x + r.w <= W - PAD + 0.01, "{r:?}");
            }
            for pair in rects.windows(2) {
                assert!(pair[1].x - (pair[0].x + pair[0].w) >= 6.0, "{pair:?}");
            }
        }
    }

    fn draft() -> Draft {
        Draft {
            title: "Rilis".into(),
            date: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
            time: None,
            paper: Paper::Krem,
        }
    }

    fn pump() {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }

    const CARD: Px = Px::new(400, 300, 216, 184);

    #[test]
    fn every_part_fits_inside_the_plate_and_clear_of_the_others() {
        for with_time in [false, true] {
            let lay = layout(with_time);
            let mut rects = vec![lay.field, lay.switch_row, lay.cancel, lay.save];
            rects.extend(lay.date);
            rects.extend(lay.swatches);
            if let Some((caps, steppers)) = lay.time {
                rects.extend(caps);
                rects.extend(steppers);
            }
            rects.extend(lay.date_cap);
            rects.extend([lay.title_cap, lay.preview, lay.colour_cap]);
            for r in &rects {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= W && r.y + r.h <= lay.h, "{r:?}");
            }
            for (i, a) in rects.iter().enumerate() {
                for b in &rects[i + 1..] {
                    let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                    assert!(apart, "{a:?} overlaps {b:?}");
                }
            }
            // A value has room for "2026" between its arrows.
            assert!(value_of(lay.date[2]).w >= 36.0);
            let (s, row) = (lay.switch, lay.switch_row);
            assert!(s.x >= row.x && s.x + s.w <= row.x + row.w && s.y >= row.y && s.y + s.h <= row.y + row.h);
        }
        // The switch grows the popover by the time row.
        assert!(layout(true).h > layout(false).h);
        assert!(layout(false).time.is_none());
    }

    #[test]
    fn clicks_and_the_wheel_step_through_the_draft() {
        let lay = layout(false);
        let at = |r: Rect| item_at(&lay, r.x + 2.0, r.y + 2.0);
        assert_eq!(at(lay.field), Some(Item::Title));
        assert_eq!(at(next_of(lay.date[1])), Some(Item::MonthNext));
        assert_eq!(at(lay.switch), Some(Item::UseTime));
        assert_eq!(at(lay.swatches[2]), Some(Item::Paper(2)));
        assert_eq!(at(lay.cancel), Some(Item::Cancel));
        assert_eq!(at(lay.save), Some(Item::Save));
        assert_eq!(item_at(&lay, 2.0, 2.0), None);
        let mut d = draft();
        stepped(&mut d, Item::DayNext, 2026);
        stepped(&mut d, Item::MonthNext, 2026);
        stepped(&mut d, Item::YearPrev, 2026);
        assert_eq!(d.date, NaiveDate::from_ymd_opt(2025, 1, 24).unwrap());
        stepped(&mut d, Item::Paper(2), 2026);
        assert_eq!(d.paper, Paper::Sage);
        stepped(&mut d, Item::UseTime, 2026);
        assert_eq!(d.time, NaiveTime::from_hms_opt(9, 0, 0));
        // With the time on, its steppers are there and the wheel works on them.
        let lay = layout(true);
        let (_, t) = lay.time.unwrap();
        assert_eq!(item_at(&lay, next_of(t[0]).x + 2.0, next_of(t[0]).y + 2.0), Some(Item::HourNext));
        assert_eq!(field_at(&lay, t[1].x + t[1].w / 2.0, t[1].y + 4.0), Some(Field::Minute));
        wheeled(&mut d, Field::Minute, 2, 2026);
        wheeled(&mut d, Field::Hour, -1, 2026);
        assert_eq!(d.time, NaiveTime::from_hms_opt(8, 10, 0));
        assert_eq!(field_at(&lay, lay.date[0].x + 30.0, lay.date[0].y + 4.0), Some(Field::Day));
        assert_eq!(field_at(&layout(false), t[1].x + 30.0, t[1].y + 4.0), None);
        stepped(&mut d, Item::UseTime, 2026);
        assert_eq!(d.time, None);
    }

    #[test]
    fn it_goes_right_of_the_card_else_left_else_below_and_stays_inside() {
        let work = Px::new(0, 0, 1920, 1040);
        let size = (300, 360);
        assert_eq!(place(CARD, work, size, 8), (624, 300), "right");
        let at_right = Px::new(1700, 300, 216, 184);
        assert_eq!(place(at_right, work, size, 8), (1700 - 8 - 300, 300), "left");
        let narrow = Px::new(0, 0, 600, 1040);
        assert_eq!(place(Px::new(150, 100, 216, 184), narrow, size, 8), (150, 292), "below");
        // Low on the screen: pulled up inside the work area.
        assert_eq!(place(Px::new(400, 900, 216, 184), work, size, 8), (624, 1040 - 360));
        // A second monitor left of the primary.
        let left = Px::new(-1920, 0, 1920, 1040);
        assert_eq!(place(Px::new(-300, 50, 216, 184), left, size, 8), (-300 - 8 - 300, 50));
    }

    #[test]
    fn a_hidden_popover_saves_with_enter_and_cancels_with_escape() {
        open(HWND::default(), "c1", CARD, draft(), Lang::Id, UiFont::Sans);
        assert!(is_open());
        let (h, e) = with(|p| (p.hwnd, p.edit)).unwrap();
        unsafe {
            assert!(!IsWindowVisible(h).as_bool(), "never on screen in a test");
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let want = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST).0;
            assert_eq!(ex & want, want);
        }
        assert_eq!(edit_text(e), "Rilis", "the EDIT holds the title");
        // The EDIT is transparent to the pointer.
        let r = unsafe { SendMessageW(e, WM_NCHITTEST, None, None) };
        assert_eq!(r.0, HTTRANSPARENT);
        // Typing a new title, a click on a swatch, then Enter.
        unsafe {
            let _ = SetWindowTextW(e, &HSTRING::from("Libur"));
        }
        edit_key(EditKey::Changed);
        let _ = with(|p| stepped(&mut p.draft, Item::Paper(4), p.this_year));
        assert!(edit_key(EditKey::Enter));
        assert!(is_open(), "the close is posted");
        pump();
        assert!(!is_open());
        let mut want = draft();
        want.title = "Libur".into();
        want.paper = Paper::Laut;
        assert_eq!(drain(), [PopResult::Saved { id: "c1".into(), draft: want }]);

        // Esc is Batal.
        open(HWND::default(), "c2", CARD, draft(), Lang::En, UiFont::Sans);
        assert!(edit_key(EditKey::Escape));
        pump();
        assert!(!is_open());
        assert_eq!(drain(), [PopResult::Cancelled { id: "c2".into() }]);
        close();
        assert!(drain().is_empty(), "closing a closed editor is nothing");
    }

    #[test]
    fn a_title_over_forty_is_cut_when_it_opens() {
        let long = "abcdef".repeat(10);
        open(HWND::default(), "c", CARD, Draft { title: long.clone(), ..draft() }, Lang::Id, UiFont::Sans);
        let e = with(|p| p.edit).unwrap();
        assert_eq!(edit_text(e), long[..40]);
        assert!(edit_key(EditKey::Enter));
        pump();
        let want = Draft { title: long[..40].to_owned(), ..draft() };
        assert_eq!(drain(), [PopResult::Saved { id: "c".into(), draft: want }]);
    }

    #[test]
    fn a_second_open_cancels_the_first_and_close_is_batal() {
        open(HWND::default(), "a", CARD, draft(), Lang::Id, UiFont::Sans);
        open(HWND::default(), "b", CARD, draft(), Lang::Id, UiFont::Sans);
        assert_eq!(drain(), [PopResult::Cancelled { id: "a".into() }]);
        assert_eq!(with(|p| p.id.clone()).as_deref(), Some("b"));
        close();
        assert!(!is_open());
        assert_eq!(drain(), [PopResult::Cancelled { id: "b".into() }]);
    }

    #[test]
    fn a_long_paste_is_cut_at_forty_whole_characters() {
        open(HWND::default(), "c", CARD, draft(), Lang::Id, UiFont::Sans);
        let e = with(|p| p.edit).unwrap();
        // The whole title selected, then a paste over it.
        unsafe {
            SendMessageW(e, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        edit_key(EditKey::Changed);
        let long = "\u{1F600}".repeat(50);
        unsafe {
            let _ = SetWindowTextW(e, &HSTRING::from(long.as_str()));
        }
        edit_key(EditKey::Changed);
        let title = with(|p| p.draft.title.clone()).unwrap();
        assert_eq!(title.chars().count(), TITLE_MAX);
        assert!(title.chars().all(|c| c == '\u{1F600}'));
        assert_eq!(edit_text(e), title, "the EDIT holds the cut text");
        close();
        drain();
    }

    #[test]
    fn a_character_past_forty_is_refused_and_the_caret_stays() {
        let full = "abcdefghij".repeat(4);
        open(HWND::default(), "c", CARD, Draft { title: full.clone(), ..draft() }, Lang::Id, UiFont::Sans);
        let e = with(|p| p.edit).unwrap();
        unsafe {
            SendMessageW(e, EM_SETSEL, Some(WPARAM(5)), Some(LPARAM(5)));
        }
        edit_key(EditKey::Changed);
        // "x" typed after the fifth character (the EDIT tells the popover at
        // once, through EN_CHANGE).
        let typed = format!("{}x{}", &full[..5], &full[5..]);
        unsafe {
            let _ = SetWindowTextW(e, &HSTRING::from(typed.as_str()));
        }
        edit_key(EditKey::Changed);
        assert_eq!(edit_text(e), full, "the last character is kept");
        assert_eq!(edit_selection(e), (5, 5), "the caret stays where it was");
        assert_eq!(with(|p| (p.draft.title.clone(), p.sel)).unwrap(), (full, (5, 5)));
        close();
        drain();
    }

    #[test]
    fn an_insert_keeps_only_what_fits() {
        let e = "\u{1F600}";
        // Fits: nothing to do.
        assert_eq!(fit_insert("Rilis", (5, 5), "Rilis 6"), None);
        // Full: the insert is refused, the selection stays.
        let full = "a".repeat(40);
        let typed = format!("aaaaax{}", "a".repeat(35));
        assert_eq!(fit_insert(&full, (5, 5), &typed), Some((full.clone(), (5, 5))));
        // A paste in the middle keeps its first characters that fit.
        let prev = format!("{}{}", "a".repeat(30), "b".repeat(5));
        let pasted = format!("{}{}{}", "a".repeat(30), e.repeat(20), "b".repeat(5));
        let want = format!("{}{}{}", "a".repeat(30), e.repeat(5), "b".repeat(5));
        assert_eq!(fit_insert(&prev, (30, 30), &pasted), Some((want, (40, 40))));
        // Over a selection: the selected text goes, the paste takes its room.
        let pasted = "z".repeat(60);
        assert_eq!(fit_insert("Rilis", (0, 5), &pasted), Some(("z".repeat(40), (40, 40))));
        // An edit that is no insert at the selection: the old text comes back.
        assert_eq!(
            fit_insert("Rilis", (2, 2), &"q".repeat(41)),
            Some(("Rilis".to_owned(), (2, 2)))
        );
    }

    #[test]
    fn a_failed_open_still_ends_with_cancelled() {
        FAIL_OPEN.with(|f| f.set(true));
        open(HWND::default(), "x", CARD, draft(), Lang::Id, UiFont::Sans);
        FAIL_OPEN.with(|f| f.set(false));
        assert!(!is_open());
        assert_eq!(drain(), [PopResult::Cancelled { id: "x".into() }]);
        // An open editor is cancelled, then the failed one.
        open(HWND::default(), "a", CARD, draft(), Lang::Id, UiFont::Sans);
        FAIL_OPEN.with(|f| f.set(true));
        open(HWND::default(), "b", CARD, draft(), Lang::Id, UiFont::Sans);
        FAIL_OPEN.with(|f| f.set(false));
        assert_eq!(
            drain(),
            [PopResult::Cancelled { id: "a".into() }, PopResult::Cancelled { id: "b".into() }]
        );
    }

    #[test]
    fn opening_the_open_countdown_again_keeps_its_editor() {
        open(HWND::default(), "a", CARD, draft(), Lang::Id, UiFont::Sans);
        let _ = with(|p| stepped(&mut p.draft, Item::DayNext, p.this_year));
        let first = with(|p| p.hwnd).unwrap();
        open(HWND::default(), "a", CARD, draft(), Lang::Id, UiFont::Sans);
        assert!(drain().is_empty(), "no result for a card whose editor stays");
        assert_eq!(with(|p| p.hwnd), Some(first), "the same window");
        assert_eq!(with(|p| p.draft.date.day()), Some(24), "what was changed stays");
        close();
        assert_eq!(drain(), [PopResult::Cancelled { id: "a".into() }]);
    }

    #[test]
    fn small_wheel_deltas_add_up_to_a_step() {
        let mut rest = 0;
        assert_eq!(wheel_steps(&mut rest, 40), 0);
        assert_eq!(wheel_steps(&mut rest, 40), 0);
        assert_eq!(wheel_steps(&mut rest, 40), 1);
        assert_eq!(rest, 0);
        assert_eq!(wheel_steps(&mut rest, 240), 2);
        assert_eq!(wheel_steps(&mut rest, 100), 0);
        // Turning back drops what was kept the other way.
        assert_eq!(wheel_steps(&mut rest, -60), 0);
        assert_eq!(wheel_steps(&mut rest, -60), -1);
        assert_eq!(wheel_steps(&mut rest, -130), -1);
        assert_eq!(rest, -10);
    }

    #[test]
    fn the_switch_grows_the_window_and_a_deactivation_is_posted() {
        open(HWND::default(), "c", CARD, draft(), Lang::Id, UiFont::Sans);
        let h = with(|p| p.hwnd).unwrap();
        let height = || unsafe {
            let mut r = windows::Win32::Foundation::RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(h, &mut r);
            r.bottom - r.top
        };
        let before = height();
        let sw = layout(false).switch;
        let scale = with(|p| p.scale).unwrap();
        left_down(((sw.x + 4.0) * scale) as i32, ((sw.y + 4.0) * scale) as i32);
        assert!(with(|p| p.draft.time.is_some()).unwrap());
        assert!(height() > before);
        unsafe {
            SendMessageW(h, WM_ACTIVATE, Some(WPARAM(WA_INACTIVE as usize)), Some(LPARAM(0)));
        }
        assert!(is_open(), "the close is posted");
        pump();
        assert!(!is_open());
        assert_eq!(drain(), [PopResult::Cancelled { id: "c".into() }]);
    }
}
