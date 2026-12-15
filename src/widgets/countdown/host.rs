//! The countdown cards on the desktop: one layered `ValeCountdown` popup per
//! card (`WS_EX_TOOLWINDOW`: no taskbar button, not in Alt+Tab), modelled on
//! the sticky note host (`widgets/host.rs`) without its editing: the same
//! desktop layer or topmost, the same fullscreen rule, a drag anywhere with
//! `snap`, per-monitor place (`place`), the "···" menu with a two-click
//! delete. State is thread-local, one host per message loop.
//!
//! Power: the island's 1 s tick hands in the labels and a card is drawn again
//! only when its label changed. The one timer, `TIMER_FADE` on the card's own
//! window, runs only while the "···" fades in or out.

use std::cell::RefCell;
use std::time::Instant;

use windows::Win32::Foundation::{COLORREF, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_APP, AppendMenuW, CS_DBLCLKS, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, GWL_EXSTYLE, GWLP_HWNDPARENT, GWLP_USERDATA, GetCursorPos, GetShellWindow, GetWindowLongPtrW,
    HWND_BOTTOM, HWND_TOPMOST, IDC_ARROW, IsWindowVisible, IDC_HAND, IDC_SIZEALL, KillTimer, LWA_ALPHA, LoadCursorW,
    MA_NOACTIVATE, MF_CHECKED, MF_SEPARATOR, MF_STRING, PostMessageW, RegisterClassExW, SW_HIDE,
    SW_SHOWNA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetCursor, SetForegroundWindow,
    SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WINDOWPOS, WM_CAPTURECHANGED, WM_DESTROY, WM_DPICHANGED,
    WM_ERASEBKGND, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_NULL, WM_RBUTTONUP, WM_SETCURSOR, WM_SYSCOMMAND, WM_TIMER, WM_WINDOWPOSCHANGING, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, Interface, PCWSTR, w};

use crate::arrange_overlay::Canvas;
use crate::capture::Rect;
use crate::config::UiFont;
use crate::i18n::{Key, Lang, text};
use crate::notch_monitor::Display;
use crate::theme;
use crate::widgets::countdown::label::Label;
use crate::widgets::countdown::model::Countdown;
use crate::widgets::countdown::paint::{self, MARGIN};
use crate::widgets::countdown::{CARD_H, CARD_W, MAX_COUNTDOWNS, WM_APP_COUNTDOWN};
use crate::widgets::kaca::Why;
use crate::widgets::kaca_desk::{self, KacaDesk, KacaTarget};
use crate::widgets::kaca_live::{self, Presenter, Shape};
use crate::widgets::paint::{RADIUS, Res};
use crate::widgets::place;
use crate::widgets::prefs::{FullscreenRule, WidgetLayer, WidgetPrefs};
use crate::widgets::snap::{clamp_rect, snap_move_for};
use crate::widgets::sticky::{self, DipRect, Paper, Tones};

const CLASS: PCWSTR = w!("ValeCountdown");
/// The "···" fade, on the card's own window while it runs.
const TIMER_FADE: usize = 1;
const FADE_MS: f32 = 120.0;
const FRAME_MS: u32 = 16;
/// A press becomes a drag after this many px (`|dx| + |dy|`).
const DRAG_PX: i32 = 4;
/// A window is shown only outside the tests.
const ON_SCREEN: bool = !cfg!(test);
const SC_KEYMENU: usize = 0xF100;
/// Private to the card windows: run the Kaca measure a drag queued, outside
/// its borrow of the state.
const WM_KACA: u32 = WM_APP + 1;

const CMD_EDIT: usize = 1;
const CMD_PIN: usize = 2;
const CMD_DELETE: usize = 3;

// ------------------------------------------------------------------ API types

/// What the user did to a card, for the owner.
#[derive(Clone, Debug, PartialEq)]
pub enum CountdownEvent {
    /// A drag ended: the card's new place (dip in the area of `monitor`).
    Placed { id: String, monitor: String, x: f32, y: f32 },
    Pinned { id: String, on: bool },
    /// "Ubah..." or a double click: the owner opens the editor.
    Edit { id: String },
    /// The second click on "Hapus".
    Delete { id: String },
}

/// What `sync` is given.
pub struct Ctx<'a> {
    /// The cards in order, each with what it says now.
    pub cards: &'a [(Countdown, Label)],
    /// The sticky notes (monitor path, saved rect): a card snaps to them.
    pub notes: &'a [(String, DipRect)],
    pub prefs: WidgetPrefs,
    pub displays: &'a [Display],
    pub lang: Lang,
    pub font: UiFont,
    /// The "···" fades (Motion Full); otherwise it is instant.
    pub animate: bool,
}

/// Where card `c` shows on `displays`: the display, the card's rect (px,
/// desktop coordinates, without the shadow margin) and whether its own
/// monitor is gone (then the primary, clamped, and the saved place is left
/// alone). `None` without a display.
pub fn card_place(c: &Countdown, displays: &[Display]) -> Option<(usize, Rect, bool)> {
    let (i, fallback) = place::resolve(&c.monitor, displays)?;
    let d = &displays[i];
    let rel = clamp_rect(c.rect(), &place::area_dip(d));
    Some((i, place::to_px(&rel, &place::area_px(d), place::scale_of(d.monitor.dpi)), fallback))
}

// ------------------------------------------------------------------ state

fn elapsed_ms(t: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(t).as_secs_f32() * 1000.0
}

struct Drag {
    /// The pointer and the card's rect (px) at the press.
    from: (i32, i32),
    start: Rect,
    /// The saved place at the press: a drag that ends there is no move.
    place: (String, f32, f32),
    moved: bool,
    /// The press was on the shown "···": a click there opens the menu.
    on_dots: bool,
}

struct Card {
    hwnd: HWND,
    c: Countdown,
    label: Label,
    /// What it was drawn in: a theme change shows as different tones.
    tones: Option<Tones>,
    display: usize,
    scale: f32,
    /// The card on the desktop (px), without the margin.
    rect: Rect,
    canvas: Option<Canvas>,
    /// The window is `WS_EX_NOREDIRECTIONBITMAP`: a Kaca card presents
    /// through composition (`present`), not `UpdateLayeredWindow`.
    live: bool,
    /// The live window's presenter, made with its first frame.
    present: Option<Presenter>,
    shown: bool,
    /// Hidden over a fullscreen app.
    away: bool,
    /// Above windows while its editor is open.
    lifted: bool,
    /// "Hapus" was clicked once.
    armed: bool,
    hover: bool,
    tracking: bool,
    /// The "···" fade: from, to, start.
    dots: (f32, f32, Instant),
    drag: Option<Drag>,
    dirty: bool,
    /// The last frame was a Kaca polarity crossfade: `TIMER_FADE` draws the
    /// next one (and the last, once it is over).
    kaca_fading: bool,
}

impl Card {
    fn dots_now(&self, now: Instant) -> f32 {
        let (from, to, start) = self.dots;
        if !self.fading(now) {
            return to;
        }
        from + (to - from) * (elapsed_ms(start, now) / FADE_MS)
    }

    fn fading(&self, now: Instant) -> bool {
        self.dots.0 != self.dots.1 && elapsed_ms(self.dots.2, now) < FADE_MS
    }

    /// The window's top-left (px): the card less its margin.
    fn origin(&self) -> (i32, i32) {
        let m = (MARGIN * self.scale).round() as i32;
        (self.rect.x - m, self.rect.y - m)
    }
}

struct State {
    owner: HWND,
    res: Option<Res>,
    font: UiFont,
    lang: Lang,
    animate: bool,
    prefs: WidgetPrefs,
    displays: Vec<Display>,
    notes: Vec<(String, DipRect)>,
    cards: Vec<Card>,
    events: Vec<CountdownEvent>,
    posted: bool,
    /// How many times a card was drawn (the tests count redraws).
    draws: usize,
    /// The Kaca cards' looks and classic backdrops; taken out while it grabs.
    desk: Option<KacaDesk>,
    /// Kaca cards whose drag ended: measured once the handler is done.
    kaca_moved: Vec<String>,
    /// Composition failed for a Kaca card: from then on they present classic.
    live_failed: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        guard.as_mut().map(f)
    })
}

fn idx_of(s: &State, hwnd: HWND) -> Option<usize> {
    s.cards.iter().position(|c| c.hwnd == hwnd)
}

/// Queues `ev` and tells the owner once per batch.
fn push(s: &mut State, ev: CountdownEvent) {
    s.events.push(ev);
    if !s.posted && !s.owner.is_invalid() {
        s.posted = true;
        unsafe {
            let _ = PostMessageW(Some(s.owner), WM_APP_COUNTDOWN, WPARAM(0), LPARAM(0));
        }
    }
}

/// Above ordinary windows: pinned, the Top layer, or lifted.
fn above_windows(prefs: &WidgetPrefs, pinned: bool, lifted: bool) -> bool {
    pinned || lifted || prefs.layer == WidgetLayer::Top
}

fn tones_now(c: &Countdown) -> Tones {
    let t = theme::current();
    sticky::tones(c.paper, &theme::island(t.accent, t.surface), t.accent)
}

// ------------------------------------------------------------------ the facade

/// The countdown cards of one message loop.
pub struct CountdownHost {
    _private: (),
}

impl CountdownHost {
    /// A host whose events are announced to `owner` with `WM_APP_COUNTDOWN`.
    pub fn new(owner: HWND) -> CountdownHost {
        STATE.with(|cell| {
            *cell.borrow_mut() = Some(State {
                owner,
                res: None,
                font: UiFont::Sans,
                lang: Lang::Id,
                animate: true,
                prefs: WidgetPrefs::default(),
                displays: Vec::new(),
                notes: Vec::new(),
                cards: Vec::new(),
                events: Vec::new(),
                posted: false,
                draws: 0,
                desk: None,
                kaca_moved: Vec::new(),
                live_failed: false,
            });
        });
        CountdownHost { _private: () }
    }

    /// Brings the windows to `ctx`: one per card, made, moved, drawn again
    /// when something it shows changed, put in its layer, shown or hidden.
    pub fn sync(&mut self, ctx: &Ctx) {
        sync(ctx);
    }

    /// The 1 s tick's labels: only a card whose label changed is drawn.
    pub fn set_labels(&mut self, labels: &[(String, Label)]) {
        let _ = with(|s| {
            for (id, l) in labels {
                if let Some(card) = s.cards.iter_mut().find(|c| c.c.id == *id)
                    && card.label != *l
                {
                    card.label = l.clone();
                    card.dirty = true;
                }
            }
            flush_dirty(s);
        });
    }

    /// The sticky notes moved, were resized or tucked: a drag snaps to where
    /// they are now. Nothing moves or is drawn.
    pub fn set_notes(&mut self, notes: &[(String, DipRect)]) {
        let _ = with(|s| s.notes = notes.to_vec());
    }

    /// What the user did since the last call.
    pub fn drain(&mut self) -> Vec<CountdownEvent> {
        with(|s| {
            s.posted = false;
            std::mem::take(&mut s.events)
        })
        .unwrap_or_default()
    }

    /// Card `id` sits above windows while its editor is open (`on`).
    pub fn lift(&mut self, id: &str, on: bool) {
        let i = with(|s| {
            let i = s.cards.iter().position(|c| c.c.id == id)?;
            s.cards[i].lifted = on;
            Some(i)
        })
        .flatten();
        if let Some(i) = i {
            apply_z(i);
        }
    }

    /// Card `id` on the desktop (px, without its shadow margin).
    pub fn card_rect_px(&self, id: &str) -> Option<Rect> {
        with(|s| s.cards.iter().find(|c| c.c.id == id).map(|c| c.rect)).flatten()
    }

    /// The 1 s tick: with "Saat layar penuh: Sembunyikan", the cards above
    /// windows hide while a fullscreen app covers their monitor.
    /// `is_fullscreen` is asked once per such monitor, with one of its cards;
    /// with none eligible nothing is asked.
    pub fn fullscreen_tick(&mut self, mut is_fullscreen: impl FnMut(HWND) -> bool) {
        let probes: Vec<(usize, HWND)> = with(|s| {
            if !s.prefs.show || s.prefs.fullscreen != FullscreenRule::Hide {
                return Vec::new();
            }
            let mut seen: Vec<(usize, HWND)> = Vec::new();
            for c in &s.cards {
                if above_windows(&s.prefs, c.c.pinned, c.lifted) && !seen.iter().any(|(d, _)| *d == c.display) {
                    seen.push((c.display, c.hwnd));
                }
            }
            seen
        })
        .unwrap_or_default();
        let answers: Vec<(usize, bool)> = probes.into_iter().map(|(d, h)| (d, is_fullscreen(h))).collect();
        let _ = with(|s| {
            for c in &mut s.cards {
                let eligible = s.prefs.show
                    && s.prefs.fullscreen == FullscreenRule::Hide
                    && above_windows(&s.prefs, c.c.pinned, c.lifted);
                c.away = eligible && answers.iter().any(|(d, fs)| *d == c.display && *fs);
            }
        });
        let n = with(|s| s.cards.len()).unwrap_or(0);
        for i in 0..n {
            apply_visibility(i);
        }
    }

    /// The 1 s system tick: for each shown Kaca card, the windows over or
    /// under it (one pass over the z-order for all of them); a change
    /// measures it (`Why::WindowsChanged`, at most once per `MIN_GAP`). With
    /// no Kaca card shown this does nothing at all.
    pub fn kaca_tick(&mut self, now: Instant) {
        let due: Vec<KacaTarget> = with(|s| {
            let State { cards, desk, owner, .. } = s;
            let Some(desk) = desk.as_mut() else { return Vec::new() };
            let shown: Vec<&Card> = cards.iter().filter(|c| measurable(c)).collect();
            if shown.is_empty() {
                return Vec::new();
            }
            let order = desk.z_order();
            shown
                .into_iter()
                .filter_map(|c| {
                    let (t, sig) = kaca_target(c, *owner, &order);
                    desk.note_around(&t.id, sig).then_some(t)
                })
                .collect()
        })
        .unwrap_or_default();
        measure_targets(Why::WindowsChanged, due, now);
    }

    /// Transparency effects, high contrast or battery saver turned, or the
    /// wallpaper changed: Kaca follows the solid `fallback`, and every Kaca
    /// card is measured again (`Why::Settings`).
    pub fn kaca_system_changed(&mut self, fallback: bool) {
        let _ = with(|s| {
            if s.desk.get_or_insert_with(KacaDesk::new).set_fallback(fallback) {
                for c in &mut s.cards {
                    if c.c.paper == Paper::Kaca {
                        c.dirty = true;
                    }
                }
                flush_dirty(s);
            }
        });
        kaca_measure(Why::Settings, |_| true, Instant::now());
    }

    /// A display or DPI change: every Kaca card is measured again.
    pub fn kaca_display_changed(&mut self) {
        kaca_measure(Why::Display, |_| true, Instant::now());
    }

    /// The shell restarted: the desktop layer's owner is a new window.
    pub fn on_taskbar_created(&mut self) {
        let n = with(|s| s.cards.len()).unwrap_or(0);
        for i in 0..n {
            apply_z(i);
        }
    }

    #[cfg(any(test, debug_assertions))]
    pub fn count(&self) -> usize {
        with(|s| s.cards.len()).unwrap_or(0)
    }

    #[cfg(test)]
    fn draws(&self) -> usize {
        with(|s| s.draws).unwrap_or(0)
    }

    /// Destroys every window and lets go of the Direct2D objects, before the
    /// loop ends.
    pub fn shutdown(&mut self) {
        let hwnds: Vec<HWND> = with(|s| s.cards.drain(..).map(|c| c.hwnd).collect()).unwrap_or_default();
        for h in hwnds {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
        STATE.with(|cell| {
            if let Ok(mut guard) = cell.try_borrow_mut() {
                *guard = None;
            }
        });
    }
}

// ------------------------------------------------------------------ sync

fn sync(ctx: &Ctx) {
    let wanted: Vec<&(Countdown, Label)> = ctx.cards.iter().take(MAX_COUNTDOWNS).collect();
    let gone: Vec<HWND> = with(|s| {
        let (keep, gone): (Vec<Card>, Vec<Card>) = std::mem::take(&mut s.cards)
            .into_iter()
            .partition(|c| wanted.iter().any(|(w, _)| w.id == c.c.id));
        s.cards = keep;
        gone.into_iter().map(|c| c.hwnd).collect()
    })
    .unwrap_or_default();
    for hwnd in gone {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
    let have: Vec<String> = with(|s| s.cards.iter().map(|c| c.c.id.clone()).collect()).unwrap_or_default();
    let mut fresh: Vec<(String, HWND)> = Vec::new();
    for (c, _) in &wanted {
        if !have.contains(&c.id)
            && let Some(hwnd) = create_window(with(|s| wants_live(s, c.paper)).unwrap_or(false))
        {
            fresh.push((c.id.clone(), hwnd));
        }
    }
    let _ = with(|s| {
        let restyle = s.font != ctx.font || s.lang != ctx.lang;
        if s.font != ctx.font
            && let Some(res) = &mut s.res
        {
            res.set_font(ctx.font);
        }
        s.font = ctx.font;
        s.lang = ctx.lang;
        s.animate = ctx.animate;
        s.prefs = ctx.prefs;
        s.displays = ctx.displays.to_vec();
        s.notes = ctx.notes.to_vec();
        let mut cards: Vec<Card> = Vec::with_capacity(wanted.len());
        for (c, l) in &wanted {
            let card = match s.cards.iter().position(|k| k.c.id == c.id) {
                Some(i) => Some(s.cards.swap_remove(i)),
                None => fresh.iter().find(|(id, _)| *id == c.id).map(|(_, hwnd)| blank(*hwnd, c, l)),
            };
            let Some(mut card) = card else { continue };
            if card.c != *c || card.label != *l || restyle {
                card.dirty = true;
            }
            card.c = c.clone();
            card.label = l.clone();
            cards.push(card);
        }
        s.cards = cards;
        for i in 0..s.cards.len() {
            relayout(s, i);
        }
    });
    let n = with(|s| s.cards.len()).unwrap_or(0);
    for i in 0..n {
        apply_z(i);
        apply_visibility(i);
    }
    let _ = with(|s| {
        // A surface change makes the Kaca looks again from what was measured.
        if let Some(desk) = &mut s.desk {
            let t = theme::current();
            let changed = desk.set_smoke(theme::island(t.accent, t.surface).surface);
            for c in &mut s.cards {
                if changed.contains(&c.c.id) {
                    c.dirty = true;
                }
            }
        }
        flush_dirty(s);
    });
    // A Kaca card shown, made or switched to Kaca (the editor's result) is
    // measured.
    kaca_refresh();
}

fn blank(hwnd: HWND, c: &Countdown, l: &Label) -> Card {
    Card {
        hwnd,
        c: c.clone(),
        label: l.clone(),
        tones: None,
        display: 0,
        scale: 1.0,
        rect: Rect::new(0, 0, 0, 0),
        canvas: None,
        live: no_redirection(hwnd),
        present: None,
        shown: false,
        away: false,
        lifted: false,
        armed: false,
        hover: false,
        tracking: false,
        dots: (0.0, 0.0, Instant::now()),
        drag: None,
        dirty: true,
        kaca_fading: false,
    }
}

/// Card `i` placed from its saved monitor and place on the displays now, and
/// its tones from the theme now; anything different is drawn again.
fn relayout(s: &mut State, i: usize) {
    let card = &mut s.cards[i];
    if card.drag.as_ref().is_some_and(|d| d.moved) {
        return;
    }
    let tones = Some(tones_now(&card.c));
    if card.tones != tones {
        card.tones = tones;
        card.dirty = true;
    }
    let Some((display, rect, _)) = card_place(&card.c, &s.displays) else {
        return;
    };
    let scale = place::scale_of(s.displays[display].monitor.dpi);
    if card.rect != rect || card.scale != scale || card.display != display {
        card.rect = rect;
        card.scale = scale;
        card.display = display;
        card.dirty = true;
    }
}

fn apply_visibility(i: usize) {
    let todo = with(|s| {
        let show = s.prefs.show && !s.cards[i].away;
        let card = &mut s.cards[i];
        if card.shown == show {
            return None;
        }
        card.shown = show;
        // A hidden live card lets go of the shared device; shown again, it
        // is drawn before the window shows.
        if card.live && !show {
            card.present = None;
        }
        if card.live && show {
            draw(s, i);
        }
        Some((s.cards[i].hwnd, show))
    })
    .flatten();
    if let Some((hwnd, show)) = todo
        && (ON_SCREEN || !show)
    {
        unsafe {
            let _ = ShowWindow(hwnd, if show { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

/// Where a card goes in the z-order.
#[derive(Debug, PartialEq)]
enum Z {
    /// The desktop layer, under every window.
    Bottom,
    /// Above ordinary windows.
    Topmost,
    /// Above ordinary windows, directly under the island (itself topmost).
    UnderIsland,
}

/// The place for a card (the sticky notes' rule): `top` above windows at
/// all, `lift_only` because of a lift alone (not pinned, not the Top layer),
/// `island_on_top` the island a visible topmost window. A card lifted for its
/// editor must not cover the island and its panel; the island's own place is
/// never changed.
fn z_place(top: bool, lift_only: bool, island_on_top: bool) -> Z {
    match (top, lift_only && island_on_top) {
        (false, _) => Z::Bottom,
        (true, true) => Z::UnderIsland,
        (true, false) => Z::Topmost,
    }
}

/// The layer: the desktop one (owned by the shell's window, at the bottom)
/// or topmost. The mode goes in the window's user data for
/// `WM_WINDOWPOSCHANGING`, which cannot borrow the state.
fn apply_z(i: usize) {
    let todo = with(|s| {
        let c = &s.cards[i];
        let lift_only = c.lifted && !above_windows(&s.prefs, c.c.pinned, false);
        (c.hwnd, above_windows(&s.prefs, c.c.pinned, c.lifted), lift_only, s.owner)
    });
    let Some((hwnd, top, lift_only, island)) = todo else { return };
    let island_on_top = lift_only
        && !island.is_invalid()
        && unsafe {
            IsWindowVisible(island).as_bool()
                && GetWindowLongPtrW(island, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0
        };
    let after = match z_place(top, lift_only, island_on_top) {
        Z::Bottom => HWND_BOTTOM,
        Z::Topmost => HWND_TOPMOST,
        Z::UnderIsland => island,
    };
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, if top { 2 } else { 1 });
        let owner = if top { 0 } else { GetShellWindow().0 as isize };
        SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner);
        let _ = SetWindowPos(hwnd, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

fn register_class() -> bool {
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return false;
    };
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default();
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(wnd_proc),
        hInstance: module.into(),
        hCursor: cursor,
        lpszClassName: CLASS,
        ..Default::default()
    };
    unsafe {
        if RegisterClassExW(&wc) == 0 {
            return windows::core::Error::from_thread().code() == ERROR_CLASS_ALREADY_EXISTS.to_hresult();
        }
    }
    true
}

/// A card window; `live` makes it present through composition (Kaca).
fn create_window(live: bool) -> Option<HWND> {
    if !register_class() {
        return None;
    }
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    let ex = if live {
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP
    } else {
        WS_EX_LAYERED | WS_EX_TOOLWINDOW
    };
    let hwnd = unsafe {
        CreateWindowExW(
            ex,
            CLASS,
            w!("Vale countdown"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(module.into()),
            None,
        )
    }
    .ok()?;
    if live {
        // Layered at one alpha, like the island's live window: the region
        // takes the clicks. None before the first frame.
        if unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) }.is_err() {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return None;
        }
        kaca_live::clear_region(hwnd);
    }
    Some(hwnd)
}

/// Whether `hwnd` was made to present through composition.
fn no_redirection(hwnd: HWND) -> bool {
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    ex & WS_EX_NOREDIRECTIONBITMAP.0 != 0
}

/// Whether a card on `paper` presents through composition now: Kaca not in
/// the solid fallback, nothing forcing classic, composition not failed.
fn wants_live(s: &State, paper: Paper) -> bool {
    let kaca = paper == Paper::Kaca && !s.desk.as_ref().is_some_and(KacaDesk::fallback);
    let force = kaca_live::force_classic();
    if kaca && force {
        kaca_live::log_classic("DI_FORCE_CLASSIC=1");
    }
    kaca_live::present_mode(kaca, force, s.live_failed) == kaca_live::Mode::Live
}

// ------------------------------------------------------------------ drawing

/// A card whose paper, fallback or composition calls for the other mode
/// gets its window made again once the handler is done (`kaca_swap`). One
/// being dragged waits: the drag's end asks again.
fn swap_if_due(s: &State, i: usize) {
    let c = &s.cards[i];
    if c.drag.is_none() && wants_live(s, c.c.paper) != c.live {
        unsafe {
            let _ = PostMessageW(Some(c.hwnd), WM_KACA, WPARAM(0), LPARAM(0));
        }
    }
}

fn flush_dirty(s: &mut State) {
    for i in 0..s.cards.len() {
        if s.cards[i].dirty {
            draw(s, i);
        }
    }
}

fn draw(s: &mut State, i: usize) {
    s.cards[i].dirty = false;
    s.cards[i].kaca_fading = false;
    s.draws += 1;
    if s.cards[i].rect.w <= 0 {
        return;
    }
    if s.res.is_none() {
        s.res = Res::new(s.font).ok();
    }
    swap_if_due(s, i);
    // A live card that does not show keeps no presenter, so the shared
    // device goes with the last one shown; showing it again draws it.
    if s.cards[i].live && (!s.cards[i].shown || s.cards[i].away) {
        s.cards[i].present = None;
        s.cards[i].dirty = true;
        return;
    }
    let live_ok = !kaca_live::force_classic() && !s.live_failed;
    let State { res, cards, lang, desk, live_failed, .. } = s;
    let Some(res) = res.as_ref() else { return };
    let card = &mut cards[i];
    let k = card.scale;
    let size = (
        ((CARD_W + 2.0 * MARGIN) * k).round() as i32,
        ((CARD_H + 2.0 * MARGIN) * k).round() as i32,
    );
    if card.canvas.as_ref().is_none_or(|c| c.size() != size) {
        card.canvas = Canvas::with_gfx(res.gfx.clone(), size).ok();
    }
    let now = Instant::now();
    // Kaca: the look its backdrop gave (or a solid paper), the classic
    // backdrop, and the look it is fading from after a polarity flip.
    let kaca = card.c.paper == Paper::Kaca;
    let desk = desk.get_or_insert_with(KacaDesk::new);
    desk.set_live(live_ok);
    let desk: &KacaDesk = desk;
    let t = theme::current();
    let island = theme::island(t.accent, t.surface);
    let (tones, backdrop) = if kaca {
        desk.paint_for(&card.c.id, &island, t.accent)
    } else {
        (card.tones.unwrap_or_else(|| tones_now(&card.c)), None)
    };
    let fade = kaca.then(|| desk.fade_for(&card.c.id, &island, t.accent, now)).flatten();
    card.kaca_fading = fade.is_some();
    let dots = card.dots_now(now);
    let origin = card.origin();
    let Some(canvas) = &card.canvas else { return };
    let draw_in = |cv: &Canvas, tones: &Tones| {
        let (rt, brush, _) = cv.parts();
        if let Ok(rt) = rt.cast::<ID2D1RenderTarget>() {
            paint::draw(&rt, brush, res, &card.c, &card.label, *lang, tones, dots, k, backdrop);
        }
    };
    // A flip crossfades: the old look and the new drawn on their own and
    // blended, as the notch does.
    let blended = fade.and_then(|(old, _, t)| {
        let a = kaca_desk::render(canvas, |cv| draw_in(cv, &old))?;
        let b = kaca_desk::render(canvas, |cv| draw_in(cv, &tones))?;
        let mut out = vec![0u8; b.len()];
        crate::ui::glass_fade::blend_premul(&a, &b, t, &mut out);
        Some(out)
    });
    let paint_into = |cv: &Canvas| match &blended {
        Some(px) => kaca_desk::draw_pixels(cv, px),
        None => draw_in(cv, &tones),
    };
    // The card's paper for the neighbours measuring past this window.
    let m = MARGIN * k;
    let edge = m.round() as i32;
    kaca_desk::set_inset(card.hwnd, Some((edge, edge, edge, edge)));
    if !card.live {
        let _ = canvas.paint_with(card.hwnd, origin, 0.0, 255, paint_into);
        return;
    }
    // Live: drawn into the canvas alone, then handed to composition with
    // the glass cut to the card.
    if canvas.draw(0.0, paint_into).is_err() {
        return;
    }
    let size = canvas.size();
    let shapes = if tones.glass.is_some() {
        vec![Shape { x: m, y: m, w: CARD_W * k, h: CARD_H * k, radius_px: RADIUS * k, tilt_deg: 0.0 }]
    } else {
        Vec::new()
    };
    let shown = match &mut card.present {
        Some(p) => p.show(card.hwnd, origin, size, canvas.pixels(), 1.0, &shapes),
        None => Presenter::new(card.hwnd, size)
            .and_then(|p| card.present.insert(p).show(card.hwnd, origin, size, canvas.pixels(), 1.0, &shapes)),
    };
    if let Err(error) = shown {
        // Every Kaca card goes classic (`kaca_swap`).
        kaca_live::log_classic(&error.to_string());
        *live_failed = true;
        card.present = None;
        unsafe {
            let _ = PostMessageW(Some(card.hwnd), WM_KACA, WPARAM(0), LPARAM(0));
        }
    }
}

// ------------------------------------------------------------------ Kaca

/// A Kaca card that can be measured: shown and placed.
fn measurable(c: &Card) -> bool {
    c.c.paper == Paper::Kaca && c.shown && !c.away && c.rect.w > 0
}

/// Card `c` as a measuring target, and the windows over or under it (the
/// 1 s check's signature), the `island` left out.
fn kaca_target(c: &Card, island: HWND, order: &[(isize, Option<Rect>)]) -> (KacaTarget, Vec<(isize, Rect)>) {
    let k = c.scale;
    let (ox, oy) = c.origin();
    let size = (((CARD_W + 2.0 * MARGIN) * k).round() as i32, ((CARD_H + 2.0 * MARGIN) * k).round() as i32);
    let window_px = Rect::new(ox, oy, size.0, size.1);
    let (covered, sig) = kaca_desk::around(order, c.hwnd, island, c.rect);
    let target = KacaTarget {
        id: c.c.id.clone(),
        hwnd: c.hwnd,
        paper_px: c.rect,
        window_px,
        scale: k,
        covered,
    };
    (target, sig)
}

/// `WM_KACA`: the windows to make again in the other mode, then the cards
/// whose drag ended are measured.
fn kaca_run() {
    kaca_swap();
    let moved = with(|s| std::mem::take(&mut s.kaca_moved)).unwrap_or_default();
    if !moved.is_empty() {
        kaca_measure(Why::MoveEnd, |c| moved.contains(&c.c.id), Instant::now());
    }
}

/// Makes the window of every card that should present the other way now
/// again (its paper went to or from Kaca, the solid fallback turned,
/// composition failed): `WS_EX_NOREDIRECTIONBITMAP` cannot change on a
/// window. The card keeps its place and layer. A card being dragged waits
/// for the drag to end.
fn kaca_swap() {
    let todo: Vec<(HWND, bool)> = with(|s| {
        s.cards
            .iter()
            .filter(|c| c.drag.is_none() && wants_live(s, c.c.paper) != c.live)
            .map(|c| (c.hwnd, !c.live))
            .collect()
    })
    .unwrap_or_default();
    let mut classic = false;
    for (old, live) in todo {
        let Some(new) = create_window(live) else { continue };
        let found = with(|s| {
            let i = idx_of(s, old)?;
            let c = &mut s.cards[i];
            c.hwnd = new;
            c.live = live;
            c.present = None;
            c.tracking = false;
            c.dirty = true;
            let now = Instant::now();
            let fading = c.fading(now) || c.kaca_fading || s.desk.as_ref().is_some_and(|d| d.moving(now));
            Some((i, c.shown, fading))
        })
        .flatten();
        let Some((i, shown, fading)) = found else {
            unsafe {
                let _ = DestroyWindow(new);
            }
            continue;
        };
        classic |= !live;
        // Its layer, then right under the old window in it. A fade or dots
        // ease runs on on the new window (the old one's timer dies with it).
        apply_z(i);
        unsafe {
            let _ = SetWindowPos(new, Some(old), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            if fading {
                SetTimer(Some(new), TIMER_FADE, FRAME_MS, None);
            }
        }
        // The first frame before it shows.
        let _ = with(flush_dirty);
        unsafe {
            if shown && ON_SCREEN {
                let _ = ShowWindow(new, SW_SHOWNA);
            }
            let _ = DestroyWindow(old);
        }
    }
    // A classic Kaca card shows its snapshot backdrop.
    if classic {
        kaca_measure(Why::Settings, |c| !c.live, Instant::now());
    }
}

/// The desk follows the cards: what is no longer a shown Kaca card is
/// forgotten, and one shown (or switched to Kaca) is measured.
fn kaca_refresh() {
    let fresh: Vec<String> = with(|s| {
        let State { cards, desk, .. } = s;
        let shown: Vec<&str> = cards.iter().filter(|c| measurable(c)).map(|c| c.c.id.as_str()).collect();
        if shown.is_empty() && desk.is_none() {
            return Vec::new();
        }
        let desk = desk.get_or_insert_with(KacaDesk::new);
        for id in desk.ids() {
            if !shown.contains(&id.as_str()) {
                desk.forget(&id);
            }
        }
        shown.into_iter().filter(|id| !desk.knows(id)).map(str::to_owned).collect()
    })
    .unwrap_or_default();
    if !fresh.is_empty() {
        kaca_measure(Why::Shown, |c| fresh.contains(&c.c.id), Instant::now());
    }
}

/// Measures the shown Kaca cards `pick` says yes to, for `why`.
fn kaca_measure(why: Why, pick: impl Fn(&Card) -> bool, now: Instant) {
    let targets = with(|s| {
        let State { cards, desk, owner, .. } = s;
        let picked: Vec<&Card> = cards.iter().filter(|c| measurable(c) && pick(c)).collect();
        if picked.is_empty() {
            return Vec::new();
        }
        let order = desk.get_or_insert_with(KacaDesk::new).z_order();
        picked.into_iter().map(|c| kaca_target(c, *owner, &order).0).collect()
    })
    .unwrap_or_default();
    measure_targets(why, targets, now);
}

/// Measures `targets` for `why`. The desk is out of the state while it
/// grabs. A flip that fades runs the card's `TIMER_FADE` until it is over.
fn measure_targets(why: Why, targets: Vec<KacaTarget>, now: Instant) {
    if targets.is_empty() {
        return;
    }
    let job = with(|s| {
        let mut desk = s.desk.take().unwrap_or_else(KacaDesk::new);
        desk.set_animate(s.animate);
        desk.set_live(!kaca_live::force_classic() && !s.live_failed);
        desk
    });
    let Some(mut desk) = job else { return };
    let changed = desk.measure(why, &targets, now);
    let fading = desk.moving(now);
    let _ = with(|s| {
        s.desk = Some(desk);
        for c in &mut s.cards {
            if changed.contains(&c.c.id) {
                c.dirty = true;
                if fading {
                    unsafe {
                        SetTimer(Some(c.hwnd), TIMER_FADE, FRAME_MS, None);
                    }
                }
            }
        }
        flush_dirty(s);
    });
}

// ------------------------------------------------------------------ messages

fn lo(l: LPARAM) -> i32 {
    (l.0 & 0xFFFF) as i16 as i32
}

fn hi(l: LPARAM) -> i32 {
    ((l.0 >> 16) & 0xFFFF) as i16 as i32
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // Whatever asks for another place in the z-order, a card on the
        // desktop layer stays at the bottom.
        WM_WINDOWPOSCHANGING => {
            let mode = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
            let wp = lparam.0 as *mut WINDOWPOS;
            if mode == 1 && !wp.is_null() {
                let wp = unsafe { &mut *wp };
                if wp.flags.0 & SWP_NOZORDER.0 == 0 {
                    wp.hwndInsertAfter = HWND_BOTTOM;
                }
            }
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        // A card never takes the keyboard: the user's app stays active.
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SYSCOMMAND if wparam.0 & 0xFFF0 == SC_KEYMENU => return LRESULT(0),
        WM_SETCURSOR => {
            set_cursor(hwnd);
            return LRESULT(1);
        }
        WM_MOUSEMOVE => {
            mouse_move(hwnd, lo(lparam), hi(lparam));
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            mouse_leave(hwnd);
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            left_down(hwnd, lo(lparam), hi(lparam));
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            left_up(hwnd, lo(lparam), hi(lparam));
            return LRESULT(0);
        }
        WM_LBUTTONDBLCLK => {
            unsafe {
                let _ = ReleaseCapture();
            }
            let _ = with(|s| {
                let i = idx_of(s, hwnd)?;
                s.cards[i].drag = None;
                swap_if_due(s, i);
                s.cards[i].armed = false;
                let id = s.cards[i].c.id.clone();
                push(s, CountdownEvent::Edit { id });
                Some(())
            });
            return LRESULT(0);
        }
        WM_CAPTURECHANGED => {
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            let _ = with(|s| {
                let i = idx_of(s, hwnd)?;
                let (ox, oy) = s.cards[i].origin();
                end_drag(s, i, (pt.x - ox, pt.y - oy));
                Some(())
            });
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            menu(hwnd, pt);
            return LRESULT(0);
        }
        WM_TIMER if wparam.0 == TIMER_FADE => {
            let done = with(|s| {
                let i = idx_of(s, hwnd)?;
                draw(s, i);
                Some(!s.cards[i].fading(Instant::now()) && !s.cards[i].kaca_fading)
            })
            .flatten()
            .unwrap_or(true);
            if done {
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_FADE);
                }
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            // Placed again from the monitors' DPI, not Windows' suggestion.
            let displays = crate::arrange_win::displays();
            let _ = with(|s| {
                s.displays = displays;
                for i in 0..s.cards.len() {
                    relayout(s, i);
                }
                flush_dirty(s);
            });
            return LRESULT(0);
        }
        WM_KACA => {
            kaca_run();
            return LRESULT(0);
        }
        kaca_live::WM_KACA_REDRAW => {
            // The shared device's GPU was replaced: this window's surfaces
            // are empty.
            let _ = with(|s| {
                let i = idx_of(s, hwnd)?;
                s.cards[i].dirty = true;
                draw(s, i);
                Some(())
            });
            return LRESULT(0);
        }
        WM_DESTROY => {
            kaca_desk::set_inset(hwnd, None);
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_FADE);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// A client point (px) as dip on the card.
fn card_dip(c: &Card, x: i32, y: i32) -> (f32, f32) {
    (x as f32 / c.scale - MARGIN, y as f32 / c.scale - MARGIN)
}

/// The shown "···" is under client point (x, y).
fn on_dots(c: &Card, x: i32, y: i32) -> bool {
    let (dx, dy) = card_dip(c, x, y);
    let d = paint::layout().dots;
    c.hover && dx >= d.x && dx < d.right() && dy >= d.y && dy < d.bottom()
}

fn set_cursor(hwnd: HWND) {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    let cursor = with(|s| {
        let c = &s.cards[idx_of(s, hwnd)?];
        let (ox, oy) = c.origin();
        Some(if on_dots(c, pt.x - ox, pt.y - oy) {
            IDC_HAND
        } else if s.prefs.lock {
            IDC_ARROW
        } else {
            IDC_SIZEALL
        })
    })
    .flatten()
    .unwrap_or(IDC_ARROW);
    unsafe {
        if let Ok(c) = LoadCursorW(None, cursor) {
            SetCursor(Some(c));
        }
    }
}

/// The "···" fades toward `to` (instantly without animation); the card's
/// own timer runs only while it moves.
fn fade_dots(s: &mut State, i: usize, to: f32) {
    let now = Instant::now();
    let animate = s.animate;
    let c = &mut s.cards[i];
    if c.dots.1 == to {
        return;
    }
    let from = if animate { c.dots_now(now) } else { to };
    c.dots = (from, to, now);
    c.dirty = true;
    if animate {
        unsafe {
            SetTimer(Some(c.hwnd), TIMER_FADE, FRAME_MS, None);
        }
    }
}

fn mouse_move(hwnd: HWND, x: i32, y: i32) {
    let alt = unsafe { GetKeyState(i32::from(VK_MENU.0)) } < 0;
    let track = with(|s| {
        let i = idx_of(s, hwnd)?;
        let track = !s.cards[i].tracking;
        s.cards[i].tracking = true;
        if !s.cards[i].hover {
            s.cards[i].hover = true;
            fade_dots(s, i, 1.0);
        }
        let (ox, oy) = s.cards[i].origin();
        drag_to(s, i, (ox + x, oy + y), alt);
        flush_dirty(s);
        Some(track)
    })
    .flatten()
    .unwrap_or(false);
    if track {
        let mut tme = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        unsafe {
            let _ = TrackMouseEvent(&mut tme);
        }
    }
}

fn mouse_leave(hwnd: HWND) {
    let _ = with(|s| {
        let i = idx_of(s, hwnd)?;
        s.cards[i].tracking = false;
        s.cards[i].hover = false;
        if s.cards[i].drag.is_none() {
            fade_dots(s, i, 0.0);
        }
        flush_dirty(s);
        Some(())
    });
}

fn left_down(hwnd: HWND, x: i32, y: i32) {
    let pressed = with(|s| {
        let i = idx_of(s, hwnd)?;
        let c = &mut s.cards[i];
        let (ox, oy) = c.origin();
        let on_dots = on_dots(c, x, y);
        // Any press but one on the "···" is another action: no delete armed.
        if !on_dots {
            c.armed = false;
        }
        c.drag = Some(Drag {
            from: (ox + x, oy + y),
            start: c.rect,
            place: (c.c.monitor.clone(), c.c.x, c.c.y),
            moved: false,
            on_dots,
        });
        Some(())
    })
    .is_some_and(|p| p.is_some());
    if pressed {
        unsafe {
            SetCapture(hwnd);
        }
    }
}

/// The pointer is at `cursor` (desktop px) while card `i` is pressed: from
/// 4 px on (and not locked) the card follows, snapped on the display under
/// its centre against the other cards and the sticky notes there.
fn drag_to(s: &mut State, i: usize, cursor: (i32, i32), alt: bool) {
    let Some(d) = &s.cards[i].drag else { return };
    let (dx, dy) = (cursor.0 - d.from.0, cursor.1 - d.from.1);
    if s.prefs.lock || (!d.moved && dx.abs() + dy.abs() < DRAG_PX) {
        return;
    }
    let start = d.start;
    let desired = Rect::new(start.x + dx, start.y + dy, start.w, start.h);
    let Some(di) = place::display_at(&s.displays, (desired.x + desired.w / 2, desired.y + desired.h / 2))
    else {
        return;
    };
    let disp = &s.displays[di];
    let scale = place::scale_of(disp.monitor.dpi);
    let area_px = place::area_px(disp);
    let area = place::snap_area(disp);
    let rel = place::to_dip(&desired, &area_px, scale);
    let mut others: Vec<DipRect> = s
        .cards
        .iter()
        .enumerate()
        .filter(|(j, c)| *j != i && c.display == di)
        .map(|(_, c)| place::to_dip(&c.rect, &area_px, scale))
        .collect();
    others.extend(
        s.notes
            .iter()
            .filter(|(path, _)| place::resolve(path, &s.displays).is_some_and(|(d, _)| d == di))
            .map(|(_, r)| *r),
    );
    let want = DipRect::new(rel.x, rel.y, CARD_W, CARD_H);
    let r = snap_move_for(want, &area, &others, alt, false).rect;
    let path = place::path_to_save(disp);
    let rect = place::to_px(&r, &area_px, scale);
    let c = &mut s.cards[i];
    if let Some(d) = &mut c.drag {
        d.moved = true;
    }
    c.armed = false;
    c.c.monitor = path;
    c.c.x = r.x;
    c.c.y = r.y;
    let rescaled = c.scale != scale || c.display != di;
    c.rect = rect;
    c.scale = scale;
    c.display = di;
    if rescaled {
        c.dirty = true;
    } else if !c.dirty
        && let Some(canvas) = &c.canvas
    {
        // Only the place changed: the same picture, elsewhere.
        let origin = c.origin();
        match &mut c.present {
            Some(p) if c.live => p.move_to(c.hwnd, origin, canvas.size()),
            _ => {
                let _ = canvas.present(c.hwnd, origin, 255);
            }
        }
    }
}

/// The press on card `i` ends with the pointer at client point `at`: a drag
/// that left the card somewhere else sends one `Placed`, and the "···"
/// fades when the pointer is no longer over the card. Returns the press.
fn end_drag(s: &mut State, i: usize, at: (i32, i32)) -> Option<Drag> {
    let d = s.cards[i].drag.take()?;
    swap_if_due(s, i);
    let c = &s.cards[i].c;
    if d.moved && d.place != (c.monitor.clone(), c.x, c.y) {
        let ev = CountdownEvent::Placed { id: c.id.clone(), monitor: c.monitor.clone(), x: c.x, y: c.y };
        push(s, ev);
    }
    let c = &s.cards[i].c;
    if d.moved && c.paper == Paper::Kaca {
        s.kaca_moved.push(c.id.clone());
        unsafe {
            let _ = PostMessageW(Some(s.cards[i].hwnd), WM_KACA, WPARAM(0), LPARAM(0));
        }
    }
    let (x, y) = card_dip(&s.cards[i], at.0, at.1);
    if !(0.0..CARD_W).contains(&x) || !(0.0..CARD_H).contains(&y) {
        s.cards[i].hover = false;
        fade_dots(s, i, 0.0);
    }
    Some(d)
}

fn left_up(hwnd: HWND, x: i32, y: i32) {
    let alt = unsafe { GetKeyState(i32::from(VK_MENU.0)) } < 0;
    let click_dots = with(|s| {
        let i = idx_of(s, hwnd)?;
        let (ox, oy) = s.cards[i].origin();
        drag_to(s, i, (ox + x, oy + y), alt);
        // The window may have moved: the point against where it is now.
        let (nx, ny) = s.cards[i].origin();
        let d = end_drag(s, i, (ox + x - nx, oy + y - ny))?;
        flush_dirty(s);
        Some(!d.moved && d.on_dots && on_dots(&s.cards[i], ox + x - nx, oy + y - ny))
    })
    .flatten()
    .unwrap_or(false);
    unsafe {
        let _ = ReleaseCapture();
    }
    if click_dots {
        let mut pt = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        menu(hwnd, pt);
    }
}

/// `(lang, pinned, armed)` for the menu of card `hwnd`; none when it is not a
/// card or its editor is open (`lifted`).
fn menu_state(s: &State, hwnd: HWND) -> Option<(Lang, bool, bool)> {
    let c = &s.cards[idx_of(s, hwnd)?];
    (!c.lifted).then_some((s.lang, c.c.pinned, c.armed))
}

/// The "···" menu (also the right click) at `at`: Ubah..., Sematkan di
/// atas jendela (checked when pinned), Hapus (armed: "Klik lagi untuk hapus").
/// Not on a card whose editor is open: the menu takes the foreground, which
/// would close the editor as Batal.
fn menu(hwnd: HWND, at: POINT) {
    let Some((lang, pinned, armed)) = with(|s| menu_state(s, hwnd)).flatten() else {
        return;
    };
    let h = |k: Key| HSTRING::from(text(lang, k));
    let cmd = unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(m, MF_STRING, CMD_EDIT, &h(Key::CountdownEdit));
        let pin_flags = if pinned { MF_STRING | MF_CHECKED } else { MF_STRING };
        let _ = AppendMenuW(m, pin_flags, CMD_PIN, &h(Key::CountdownPin));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        let delete = if armed { Key::CountdownDeleteArmed } else { Key::CountdownDelete };
        let _ = AppendMenuW(m, MF_STRING, CMD_DELETE, &h(delete));
        // Without the foreground the menu would not close on a click elsewhere.
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
        chosen.0 as usize
    };
    menu_command(hwnd, cmd);
}

/// What a menu choice does. A dismissed menu (0) changes nothing; any other
/// choice than "Hapus" disarms it.
fn menu_command(hwnd: HWND, cmd: usize) {
    let pin = with(|s| {
        let i = idx_of(s, hwnd)?;
        let id = s.cards[i].c.id.clone();
        if cmd != 0 && cmd != CMD_DELETE {
            s.cards[i].armed = false;
        }
        match cmd {
            CMD_EDIT => push(s, CountdownEvent::Edit { id }),
            CMD_PIN => {
                let on = !s.cards[i].c.pinned;
                s.cards[i].c.pinned = on;
                push(s, CountdownEvent::Pinned { id, on });
                return Some(i);
            }
            CMD_DELETE if s.cards[i].armed => push(s, CountdownEvent::Delete { id }),
            CMD_DELETE => s.cards[i].armed = true,
            _ => {}
        }
        None
    })
    .flatten();
    if let Some(i) = pin {
        apply_z(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrange::Monitor;
    use crate::widgets::countdown::label::Phase;
    use chrono::NaiveDate;
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;

    fn display(path: &str, x: i32, primary: bool, dpi: u32) -> Display {
        Display {
            monitor: Monitor {
                device: format!(r"\.\{path}"),
                rect: Rect::new(x, 0, 1920, 1080),
                work: Rect::new(x, 0, 1920, 1040),
                dpi,
            },
            hmonitor: 1,
            primary,
            path: path.to_owned(),
            name: String::new(),
            number: 1,
        }
    }

    fn card(id: &str, path: &str, x: f32, y: f32) -> Countdown {
        let today = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        Countdown {
            monitor: path.to_owned(),
            x,
            y,
            title: "Rilis".into(),
            ..Countdown::fresh(id.to_owned(), today)
        }
    }

    fn label(n: &str) -> Label {
        Label {
            number: n.to_owned(),
            unit: "hari lagi".into(),
            footer: "Rab, 23 Des 2026".into(),
            phase: Phase::Ahead,
        }
    }

    fn ctx<'a>(cards: &'a [(Countdown, Label)], displays: &'a [Display]) -> Ctx<'a> {
        Ctx {
            cards,
            notes: &[],
            // Hidden windows: nothing appears on the tester's desktop.
            prefs: WidgetPrefs {
                show: false,
                ..WidgetPrefs::default()
            },
            displays,
            lang: Lang::Id,
            font: UiFont::Sans,
            animate: false,
        }
    }

    fn inside(r: &Rect, area: &Rect) -> bool {
        r.x >= area.x && r.y >= area.y && r.x + r.w <= area.x + area.w && r.y + r.h <= area.y + area.h
    }

    #[test]
    fn card_place_falls_back_without_rewrite() {
        let displays = vec![display("A", 0, false, 96), display("B", 1920, true, 144)];
        let c = card("c1", "Gone", 300.0, 200.0);
        let before = c.clone();
        let (d, rect, fallback) = card_place(&c, &displays).expect("a place");
        assert_eq!(d, 1, "the primary");
        assert!(fallback);
        assert!(inside(&rect, &place::area_px(&displays[1])), "{rect:?}");
        // At the primary's 150 %: the card is 300 x 252 px.
        assert_eq!((rect.w, rect.h), (300, 252));
        assert_eq!(c, before, "the saved place is not rewritten");
        // Its own monitor: no fallback.
        let mine = card("c2", "A", 300.0, 200.0);
        let (d, rect, fallback) = card_place(&mine, &displays).unwrap();
        assert_eq!((d, fallback), (0, false));
        assert_eq!((rect.x, rect.y, rect.w, rect.h), (300, 200, 200, 168));
        assert!(card_place(&mine, &[]).is_none());
    }

    #[test]
    fn card_place_clamps_inside_area() {
        let displays = vec![display("A", 0, true, 96)];
        let area = place::area_px(&displays[0]);
        for (x, y) in [(5000.0, 4000.0), (-900.0, -700.0), (1900.0, 10.0)] {
            let c = card("c1", "A", x, y);
            let (_, rect, _) = card_place(&c, &displays).unwrap();
            assert!(inside(&rect, &area), "({x}, {y}) -> {rect:?}");
            assert_eq!((rect.w, rect.h), (200, 168));
        }
    }

    fn visible(id: &str) -> bool {
        let hwnd = with(|s| s.cards.iter().find(|c| c.c.id == id).map(|c| c.hwnd))
            .flatten()
            .expect("a window");
        unsafe { IsWindowVisible(hwnd).as_bool() }
    }

    #[test]
    fn sync_makes_hidden_windows_per_card() {
        let displays = vec![display("A", 0, true, 96)];
        let two = vec![
            (card("c1", "A", 24.0, 48.0), label("12")),
            (card("c2", "A", 300.0, 48.0), label("3")),
        ];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&two, &displays));
        assert_eq!(host.count(), 2);
        assert!(!visible("c1") && !visible("c2"), "no window on screen");
        assert_eq!(host.card_rect_px("c2").map(|r| (r.x, r.y)), Some((300, 48)));
        let one = vec![two[1].clone()];
        host.sync(&ctx(&one, &displays));
        assert_eq!(host.count(), 1);
        assert!(host.card_rect_px("c1").is_none());
        assert!(!visible("c2"));
        host.shutdown();
        assert_eq!(host.count(), 0);
    }

    #[test]
    fn a_swap_waits_for_the_drag_and_is_asked_once() {
        use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW};
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 24.0, 48.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&cards, &displays));
        let hwnd = with(|s| {
            let c = &mut s.cards[0];
            c.drag = Some(Drag { from: (0, 0), start: c.rect, place: (String::new(), 0.0, 0.0), moved: false, on_dots: false });
            c.c.paper = Paper::Kaca;
            c.hwnd
        })
        .unwrap();
        let posted = || {
            let mut n = 0;
            let mut msg = MSG::default();
            while unsafe { PeekMessageW(&mut msg, Some(hwnd), WM_KACA, WM_KACA, PM_REMOVE) }.as_bool() {
                n += 1;
            }
            n
        };
        for _ in 0..3 {
            let _ = with(|s| {
                s.cards[0].dirty = true;
                flush_dirty(s);
            });
        }
        assert_eq!(posted(), 0, "no swap asked for while it is dragged");
        let _ = with(|s| end_drag(s, 0, (0, 0)));
        assert_eq!(posted(), 1, "the drag's end asks for it");
        host.shutdown();
    }

    #[test]
    fn a_swap_keeps_the_dots_easing() {
        if kaca_live::device().is_err() {
            eprintln!("live kaca: skipped, no composition here");
            return;
        }
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 24.0, 48.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&cards, &displays));
        // The dots easing in on the hover when the paper turns Kaca.
        let old = with(|s| {
            s.animate = true;
            fade_dots(s, 0, 1.0);
            s.cards[0].c.paper = Paper::Kaca;
            s.cards[0].hwnd
        })
        .unwrap();
        kaca_run();
        let new = with(|s| s.cards[0].hwnd).unwrap();
        assert_ne!(new, old, "made again");
        assert!(unsafe { KillTimer(Some(new), TIMER_FADE) }.is_ok(), "the ease runs on the new window");
        // Nothing easing: no timer on the window made again.
        let _ = with(|s| {
            s.cards[0].dots = (1.0, 1.0, Instant::now());
            s.cards[0].c.paper = Paper::Krem;
        });
        kaca_run();
        let last = with(|s| s.cards[0].hwnd).unwrap();
        assert_ne!(last, new);
        assert!(unsafe { KillTimer(Some(last), TIMER_FADE) }.is_err(), "no timer to run");
        host.shutdown();
    }

    #[test]
    fn set_labels_redraws_only_changed() {
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![
            (card("c1", "A", 24.0, 48.0), label("12")),
            (card("c2", "A", 300.0, 48.0), label("3")),
        ];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&cards, &displays));
        let after_sync = host.draws();
        let same: Vec<(String, Label)> =
            cards.iter().map(|(c, l)| (c.id.clone(), l.clone())).collect();
        host.set_labels(&same);
        host.set_labels(&same);
        assert_eq!(host.draws(), after_sync, "the same labels draw nothing");
        let changed = vec![("c1".to_owned(), label("11")), ("c2".to_owned(), label("3"))];
        host.set_labels(&changed);
        assert_eq!(host.draws(), after_sync + 1, "only the changed card");
        // A sync with nothing new draws nothing either.
        let synced = vec![(cards[0].0.clone(), label("11")), cards[1].clone()];
        host.sync(&ctx(&synced, &displays));
        assert_eq!(host.draws(), after_sync + 1);
        host.shutdown();
    }

    #[test]
    fn set_notes_takes_the_notes_without_drawing() {
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 24.0, 48.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&cards, &displays));
        let after_sync = host.draws();
        let notes = vec![("A".to_owned(), DipRect::new(500.0, 40.0, 240.0, 208.0))];
        host.set_notes(&notes);
        assert_eq!(with(|s| s.notes.clone()).unwrap(), notes, "a drag snaps to these now");
        assert_eq!(host.draws(), after_sync, "nothing is drawn");
        host.shutdown();
    }

    #[test]
    fn the_menu_deletes_on_the_second_click_and_another_action_disarms() {
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 24.0, 48.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&cards, &displays));
        let hwnd = with(|s| s.cards[0].hwnd).unwrap();
        menu_command(hwnd, CMD_DELETE);
        assert!(host.drain().is_empty(), "the first click only arms");
        assert!(with(|s| s.cards[0].armed).unwrap());
        menu_command(hwnd, CMD_PIN);
        assert_eq!(host.drain(), vec![CountdownEvent::Pinned { id: "c1".into(), on: true }]);
        assert!(!with(|s| s.cards[0].armed).unwrap(), "another action disarms");
        menu_command(hwnd, CMD_DELETE);
        menu_command(hwnd, CMD_DELETE);
        assert_eq!(host.drain(), vec![CountdownEvent::Delete { id: "c1".into() }]);
        menu_command(hwnd, CMD_EDIT);
        assert_eq!(host.drain(), vec![CountdownEvent::Edit { id: "c1".into() }]);
        host.shutdown();
    }

    #[test]
    fn no_menu_on_the_card_whose_editor_is_open() {
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 24.0, 48.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&cards, &displays));
        let hwnd = with(|s| s.cards[0].hwnd).unwrap();
        assert!(with(|s| menu_state(s, hwnd)).flatten().is_some());
        host.lift("c1", true);
        assert!(with(|s| menu_state(s, hwnd)).flatten().is_none(), "editor open: no menu");
        host.lift("c1", false);
        assert!(with(|s| menu_state(s, hwnd)).flatten().is_some(), "editor closed: menu again");
        host.shutdown();
    }

    #[test]
    fn a_drag_snaps_and_ends_with_one_placed_on_its_monitor() {
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 400.0, 200.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&cards, &displays));
        let hwnd = with(|s| s.cards[0].hwnd).unwrap();
        // A desktop point as the window's client point now: the window
        // follows the drag, so its messages carry points relative to where
        // it is.
        let client = |(sx, sy): (i32, i32)| {
            let (ox, oy) = with(|s| s.cards[0].origin()).unwrap();
            (sx - ox, sy - oy)
        };
        let press = (452, 280);
        let (x, y) = client(press);
        left_down(hwnd, x, y);
        let (x, y) = client((press.0 + 2, press.1));
        mouse_move(hwnd, x, y);
        assert!(with(|s| s.cards[0].drag.as_ref().is_some_and(|d| !d.moved)).unwrap(), "under 4 px");
        let to = (press.0 + 43, press.1 + 1);
        let (x, y) = client(to);
        mouse_move(hwnd, x, y);
        let (x, y) = client(to);
        left_up(hwnd, x, y);
        let events = host.drain();
        assert_eq!(events.len(), 1, "{events:?}");
        let CountdownEvent::Placed { id, monitor, x: px, y: py } = &events[0] else {
            panic!("{events:?}");
        };
        assert_eq!((id.as_str(), monitor.as_str()), ("c1", "A"));
        // 443 snaps to the 8 dip grid: 440; 201 to 200.
        assert_eq!((*px, *py), (440.0, 200.0));
        assert_eq!(host.card_rect_px("c1").map(|r| (r.x, r.y)), Some((440, 200)));
        host.shutdown();
    }

    #[test]
    fn a_locked_card_does_not_move() {
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 400.0, 200.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        let mut c = ctx(&cards, &displays);
        c.prefs.lock = true;
        host.sync(&c);
        let hwnd = with(|s| s.cards[0].hwnd).unwrap();
        left_down(hwnd, 60, 80);
        mouse_move(hwnd, 160, 80);
        left_up(hwnd, 160, 80);
        assert!(host.drain().is_empty());
        assert_eq!(host.card_rect_px("c1").map(|r| (r.x, r.y)), Some((400, 200)));
        host.shutdown();
    }

    #[test]
    fn layer_pin_and_lift_pick_topmost() {
        let desktop = WidgetPrefs::default();
        assert!(!above_windows(&desktop, false, false));
        assert!(above_windows(&desktop, true, false), "pinned");
        assert!(above_windows(&desktop, false, true), "lifted");
        let top = WidgetPrefs { layer: WidgetLayer::Top, ..desktop };
        assert!(above_windows(&top, false, false));
    }

    #[test]
    fn a_lift_alone_goes_under_a_topmost_island() {
        assert_eq!(z_place(false, false, true), Z::Bottom);
        assert_eq!(z_place(true, false, true), Z::Topmost, "pinned or the Top layer");
        assert_eq!(z_place(true, true, true), Z::UnderIsland);
        assert_eq!(z_place(true, true, false), Z::Topmost, "the island stays behind windows");
    }

    fn client_of(s: (i32, i32)) -> (i32, i32) {
        let (ox, oy) = with(|st| st.cards[0].origin()).unwrap();
        (s.0 - ox, s.1 - oy)
    }

    #[test]
    fn a_drag_back_to_where_it_began_sends_no_placed() {
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 400.0, 200.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&cards, &displays));
        let hwnd = with(|s| s.cards[0].hwnd).unwrap();
        let press = (452, 280);
        let (x, y) = client_of(press);
        left_down(hwnd, x, y);
        let (x, y) = client_of((press.0 + 43, press.1));
        mouse_move(hwnd, x, y);
        assert_eq!(host.card_rect_px("c1").map(|r| r.x), Some(440), "it moved");
        let (x, y) = client_of(press);
        mouse_move(hwnd, x, y);
        let (x, y) = client_of(press);
        left_up(hwnd, x, y);
        assert!(host.drain().is_empty(), "back where it began");
        assert_eq!(host.card_rect_px("c1").map(|r| (r.x, r.y)), Some((400, 200)));
        host.shutdown();
    }

    #[test]
    fn a_press_off_the_dots_disarms_the_delete() {
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 400.0, 200.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        host.sync(&ctx(&cards, &displays));
        let hwnd = with(|s| s.cards[0].hwnd).unwrap();
        // The pointer over the card shows the dots.
        mouse_move(hwnd, 60, 80);
        menu_command(hwnd, CMD_DELETE);
        // A press on the shown dots keeps it armed (it opens the menu).
        let d = paint::layout().dots;
        let on = (((MARGIN + d.x + d.w / 2.0) as i32), ((MARGIN + d.y + d.h / 2.0) as i32));
        left_down(hwnd, on.0, on.1);
        assert!(with(|s| s.cards[0].armed).unwrap(), "a press on the dots");
        let _ = with(|s| s.cards[0].drag = None);
        left_down(hwnd, 60, 80);
        left_up(hwnd, 60, 80);
        assert!(!with(|s| s.cards[0].armed).unwrap(), "a press elsewhere disarms");
        assert!(host.drain().is_empty());
        host.shutdown();
    }

    #[test]
    fn the_dots_fade_out_when_a_drag_ends_off_the_card() {
        let displays = vec![display("A", 0, true, 96)];
        let cards = vec![(card("c1", "A", 400.0, 200.0), label("12"))];
        let mut host = CountdownHost::new(HWND::default());
        // Locked: the card stays while the pointer leaves it.
        let mut c = ctx(&cards, &displays);
        c.prefs.lock = true;
        host.sync(&c);
        let hwnd = with(|s| s.cards[0].hwnd).unwrap();
        left_down(hwnd, 60, 80);
        mouse_move(hwnd, 60, 80);
        assert_eq!(with(|s| s.cards[0].dots.1).unwrap(), 1.0, "shown while over it");
        mouse_move(hwnd, 600, 80);
        left_up(hwnd, 600, 80);
        let (hover, to) = with(|s| (s.cards[0].hover, s.cards[0].dots.1)).unwrap();
        assert!(!hover);
        assert_eq!(to, 0.0, "the dots go");
        // Released over the card, they stay.
        left_down(hwnd, 60, 80);
        mouse_move(hwnd, 60, 80);
        left_up(hwnd, 60, 80);
        assert_eq!(with(|s| s.cards[0].dots.1).unwrap(), 1.0);
        host.shutdown();
    }

    #[test]
    fn fullscreen_hides_only_cards_above_windows() {
        let displays = vec![display("A", 0, true, 96)];
        let mut pinned = card("c2", "A", 300.0, 48.0);
        pinned.pinned = true;
        let cards = vec![(card("c1", "A", 24.0, 48.0), label("12")), (pinned, label("3"))];
        let mut host = CountdownHost::new(HWND::default());
        let mut c = ctx(&cards, &displays);
        // `show` on: in tests `ON_SCREEN` keeps the windows hidden anyway.
        c.prefs.show = true;
        host.sync(&c);
        assert!(!visible("c1") && !visible("c2"));
        let mut asked = 0;
        host.fullscreen_tick(|_| {
            asked += 1;
            true
        });
        assert_eq!(asked, 1, "one probe for the one monitor with a pinned card");
        let away: Vec<bool> = with(|s| s.cards.iter().map(|c| c.away).collect()).unwrap();
        assert_eq!(away, vec![false, true]);
        host.shutdown();
    }
}
