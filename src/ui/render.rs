use windows::Win32::Foundation::{COLORREF, D2DERR_RECREATE_TARGET, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_FILL_MODE_ALTERNATE,
    D2D1_FILL_MODE_WINDING,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_ROUND,
    D2D1_ELLIPSE,
    D2D1_COMBINE_MODE_UNION, D2D1_DASH_STYLE_DASH, D2D1_DASH_STYLE_SOLID, D2D1_DRAW_TEXT_OPTIONS,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_LAYER_OPTIONS_NONE,
    D2D1_LAYER_PARAMETERS, D2D1_LINE_JOIN_ROUND, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory,
    ID2D1Bitmap, ID2D1Brush, ID2D1Factory, ID2D1Geometry, ID2D1Layer, ID2D1PathGeometry,
    ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_HIT_TEST_METRICS, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
    IDWriteTextLayout, IDWriteTypography,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    GdiFlush, HGDIOBJ, SelectObject,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICBitmapSource,
    IWICImagingFactory, WICBitmapCacheOnLoad, WICBitmapDitherTypeNone, WICBitmapInterpolationMode,
    WICBitmapInterpolationModeFant, WICBitmapInterpolationModeHighQualityCubic, WICBitmapLockRead,
    WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::WindowsAndMessaging::{
    ULW_ALPHA, UPDATELAYEREDWINDOWINFO, UpdateLayeredWindow, UpdateLayeredWindowIndirect,
};
use windows::core::{Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};

use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime};

use super::cat_style::CatLook;
use super::dirty::{self, Drawn, Plan, ViewKind};
use super::dock::{DockFrame, DockZone};
use super::fonts::{self, Face, Role};
use super::geometry::{
    BAR_COUNT, BAR_GAP, BAR_W, HitRegions, IdleLayout, LYRIC_FADE_W, NOTICE_CLOSE_DISC, NOTICE_CLOSE_GLYPH,
    NoticeLayout, Rect, SHOT_BUTTON_PAD, SHOT_THUMB_RADIUS, ShapeRect, Under, badge_letter,
    badge_style, compact_layout, compact_layout_robot, corner_radius, equalizer_heights,
    idle_layout_lead, lyric_layout, lyric_layout_robot, lyric_overflow, notice_action,
    notice_action_w, notice_actions_layout, notice_actions_layout_with, notice_chip_widths,
    notice_close_rect, notice_close_regions, notice_layout_with, reminder_done_regions, shot_fit,
    TOAST_DOT_RING, face_toast_dot, shot_layout, shot_regions, toast_dot,
    toast_eyebrow, toast_notice_layout_with,
    rec_saved_regions, sticky_reminder_regions, toast_slot_parts, update_offer_regions,
};
use super::icons::{Icon, IconSet};
use super::mascot3d::{self, figures};
use super::motion::{StripFrame, Transit};
use super::geometry::{
    NOTCH_H_MAX, ShapeKind, face_area, face_content_wearing, face_idle_layout, face_scale, glass_shoulder,
    panel_kind, shape_for,
};
use super::glass::{self, Backdrop};
use super::glass_fade;
use super::notch_colour::{self, CLOSED_T, PANEL_T, TOP_STOP};
use super::panel_layout::Region;
use super::peek_face::{peek_face, peek_fill};
use super::play::shape::{Deform, outline, rigid, top_corners, turn_about};
use super::play::state::{Beat, spread_offsets};
use super::play::stories::{
    Draw, HEAD_PIVOT, Layer, MascotShot, PAINT_ORDER, Part, Pass, Shot, Slot, group_matrix, head_matrix,
    path_box, whistle_arcs,
};
use super::robot::{
    Expr, EyesPose, GLASS_EDGE_ALPHA, GRID, Pose, RobotPainter, eyes_area, eyes_centre, eyes_offset_in,
    face_pose_in, face_unit,
};
use super::shelf_motion::ShelfMotion;
use super::live_mask::{Mask, upload_rect};
use super::window::IslandWindow;
use crate::audio::MixerRow;
use crate::calendar::CalendarSnapshot;
use crate::clean::{CleanCat, CleanMode, ScanResult};
use crate::cli::{Output, Shell};
use crate::cli_panel::{Echoes, RunState};
use crate::clipboard::Clip;
use crate::clipboard::image::Thumb;
use crate::config::{NotchStyle, NotesView, Style, UiFont};
use crate::devices::{Device, Veto};
use crate::i18n::{self, Key};
use crate::lyrics::{self, ShownLine};
use crate::model::{CalView, Hit, MediaInfo, Notice, NoticeKind, Page, Timeline, View};
use crate::mole::{GroupSize, MoleGroup, MoleOpts, MoleReport, PreviewSummary};
use crate::notes::Note;
use crate::notif::NotifEntry;
use crate::pomodoro::{Phase, PomoStatus, Pomodoro};
use crate::reminders::Reminder;
use crate::search::SearchResult;
use crate::search_details::Detail;
use crate::shelf::ShelfCard;
use crate::shelf_thumbs::{PreviewState, ShelfThumbs};
use crate::state::{MolePhase, notice_closable, notice_kind_closable};
use crate::system::SystemSample;
use crate::theme::{self, Accent, Palette, radius};
use crate::tiles::Tile;

// Page drawing lives in its own file; as a child module it shares the
// renderer's private state and helpers.
#[path = "render_panel.rs"]
mod panel;
pub use panel::arrange_paint::{
    ArrangeCardView, ArrangeNameView, ArrangeSavedView, ArrangeView, ArrangeWindowView,
};

const SECONDARY_ALPHA: f32 = 0.7;
/// Decoded album art kept at once: the notch crop, the Music page cover
/// and its blurred copy.
const ART_SLOTS: usize = 3;
/// Shown for an instrumental gap and before the first lyric line.
const LYRIC_REST: &str = "\u{266A}";
/// How far a lyric line rises while it crossfades into the next.
const LYRIC_RISE: f32 = 5.0;
/// Layout width for measuring one line: wider than any line drawn.
const MEASURE_W: f32 = 4096.0;

/// The REC view's data for one frame: built at draw time (the levels change
/// many times a second and live outside the state).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecFrame {
    pub elapsed: std::time::Duration,
    pub paused: bool,
    pub sources: crate::model::RecSources,
    /// Peak levels, 0 to 1.
    pub mic: f32,
    pub system: f32,
    /// Which sources are muted, `[mic, system]`.
    pub muted: [bool; 2],
    /// The source whose level group the pointer is on (its pill shows).
    pub hot: Option<crate::recorder::Source>,
    /// A screen recording: "Layar" after the clock, the mic's group only.
    pub screen: bool,
    /// A screen recording whose video is zoomed: the level, shown after the
    /// clock instead of "Layar".
    pub zoom: Option<f64>,
}

/// The shelf's image preview for one frame: the card's file name (the
/// title), what the decode gives so far and the card's key (the bitmap
/// cache's key).
#[derive(Clone, Copy)]
pub struct ShelfPreviewView<'a> {
    pub name: &'a str,
    pub state: &'a PreviewState,
    pub key: &'a str,
}

/// Everything a frame draws besides the shape: the view and the data behind it.
pub struct Frame<'a> {
    pub view: &'a View,
    pub media: Option<&'a MediaInfo>,
    pub pomodoro: &'a Pomodoro,
    /// The recording, while the view is `RecordCompact`.
    pub rec: Option<RecFrame>,
    /// The newest caption text: the REC view's line while a recording runs,
    /// the whole `CaptionCompact` view otherwise. `None` when none shows.
    pub caption: Option<&'a str>,
    /// Drives the pomodoro countdown and the equalizer animation.
    pub now: Instant,
    /// The local date the island's state is on (today markers, note times).
    pub today: NaiveDate,
    /// The panel page drawn while the view is `Panel`.
    pub page: Page,
    /// The Claude waiting notice shown as a strip at the top of the panel.
    pub strip: Option<&'a Notice>,
    pub cal_view: CalView,
    pub cal_anchor: NaiveDate,
    pub cal_selected: NaiveDate,
    pub calendar: &'a CalendarSnapshot,
    /// The Mixer's rows; `None` without an output device (or before the
    /// first reading).
    pub mixer: Option<&'a [MixerRow]>,
    /// The file shelf's cards.
    pub shelf: &'a [ShelfCard],
    /// The decoded thumbnails of the shelf's image cards, by card key.
    pub shelf_thumbs: &'a ShelfThumbs,
    /// Files are being dragged over the island: the shelf's drop zone lights.
    pub shelf_drag: bool,
    /// Cards coming in, going out or changing slot, as of `now` (empty at
    /// rest). `shelf` is the final list.
    pub shelf_motion: &'a ShelfMotion,
    /// The phone link over the shelf: its stage and what it draws.
    pub phone: Option<&'a super::phone_view::PhoneView<'a>>,
    /// A phone session runs (the shelf's "HP" pill takes its "on" tint).
    pub phone_on: bool,
    /// The shelf's image preview, while it takes the Shelf page over.
    pub shelf_preview: Option<ShelfPreviewView<'a>>,
    /// The Devices page.
    pub devices: DevicesView<'a>,
    /// The Rekam page.
    pub record: RecordView<'a>,
    pub notes: &'a [Note],
    pub notes_view: NotesView,
    pub notes_scroll: f32,
    /// Upcoming (not done) reminders, earliest first.
    pub reminders: &'a [Reminder],
    pub reminders_page: usize,
    /// Day view: chunk of the day's events ("+N lagi" clicks).
    pub day_page: usize,
    /// Non-zero during a page slide, 0 at rest: the page is drawn shifted
    /// right by `page_slide × panel width` (panel widths, at most
    /// `motion::SLIDE_MAX` away). Positive = it came in from the right
    /// (scrolled to a later page).
    pub page_slide: f32,
    /// The pages a slide moves out that show this frame, each with its x in
    /// panel widths (`motion::SlideStrip::visible`).
    pub page_trail: [Option<(Page, f32)>; 2],
    /// The page a cross-fade comes from, drawn under the new one.
    pub page_from: Option<Page>,
    /// The pages the dots show ("Halaman panel"), in order.
    pub pages: Vec<Page>,
    /// The dots' morph into the icon dock and each icon's magnification.
    pub dock: DockFrame,
    /// The tiles the Pintasan page shows, in order.
    pub tiles: Vec<Tile>,
    /// Island colours (surface and accent).
    pub palette: Palette,
    /// The notch cat's colour and accessory (Settings -> Kucing).
    pub cat: CatLook,
    /// "Warna notch" as drawn (`notch_colour::effective_style`): Plain is
    /// the solid surface as always, Gradient fades toward `notch_tint` at
    /// the bottom.
    pub notch_style: NotchStyle,
    /// The colour a Gradient fill leans toward (`notch_colour::tint`).
    pub notch_tint: u32,
    /// The surface fill's alpha this frame (`notch_fill`): 1 for a solid
    /// island and always for the open panel; less for a see-through closed
    /// island, blended with the morph.
    pub fill_alpha: f32,
    /// How strong the dark text shadow is (`notch_fill::legibility`): 0 on a
    /// solid fill, rising as it thins.
    pub legibility: f32,
    /// "HH:MM" drawn while the view is `Idle`; `None` when the clock is off.
    pub clock: Option<String>,
    /// How far the idle shape has grown on its left (`geometry::typing_lead`,
    /// 0 to `TYPING_LEAD`): the robot and clock are centred in the rest.
    pub idle_lead: f32,
    /// The line drawn while the view is `MediaLyric`.
    pub lyric: Option<ShownLine<'a>>,
    /// How far a line too long for its box is scrolled left
    /// (`geometry::lyric_scroll_offset`); 0 while it holds or fits.
    pub lyric_scroll: f32,
    /// The fading-out line's scroll, frozen when the line changed.
    pub lyric_prev_scroll: f32,
    /// "Lirik di notch" is on: the Musik page's button is lit.
    pub lyrics_on: bool,
    /// The floating lyrics card is open: the Musik page's round button next
    /// to "Lirik" is outlined in the accent.
    pub lyrics_card_open: bool,
    /// The volume the wheel is turning (0..1): a plate shows it for a moment.
    pub volume: Option<f32>,
    /// The CLI page.
    pub cli: CliView<'a>,
    /// The Clipboard page.
    pub clip: ClipView<'a>,
    /// The Notifikasi page.
    pub notif: NotifView<'a>,
    /// The quick search (only drawn on `Page::Search`).
    pub search: SearchView<'a>,
    /// The Susun page and its notice.
    pub arrange: ArrangeView<'a>,
    /// Where the playing track is: the notch's progress line and the Music
    /// page's bar. `None` without a timeline or a known length.
    pub progress: Option<Progress>,
    /// Bata in the compact island or in place of a notice's badge; `None`
    /// when it is off or the view has none (the panel, other apps' notices).
    pub robot: Option<RobotFrame>,
    /// The closed island is shrunk to the eyes (`ShapeKind::Eyes`): the pill
    /// holds only the mascot's face (its two open eyes and marks), whatever the view or `robot`.
    pub eyes: bool,
    /// How far the island's fill has turned into the mascot's face colour
    /// (0 = the notch surface, 1 = the face); eased with the shrink morph.
    pub peek_mix: f32,
    /// Where the shrunk notch's eyes look and whether they are shut; only
    /// read with `eyes`. The default is centred and open.
    pub eyes_pose: EyesPose,
    /// The compact view's equalizer bar heights from the real sound
    /// (`geometry::audio_bar_heights`); `None` draws the sine of
    /// `equalizer_heights`, as paused media and the demos do.
    pub eq_heights: Option<[f32; BAR_COUNT]>,
    /// The morph between the eyes and the notch is running: the cat fades in
    /// with the rest of the content instead of staying at full strength as
    /// it does when one compact view replaces another.
    pub robot_fades: bool,
    /// The System page's readings; `None` draws it without numbers.
    pub system: Option<&'a SystemView<'a>>,
    /// The cleaner, while it shows over the System page.
    pub cleaner: Option<&'a CleanerView<'a>>,
    /// The screenshot preview's picture and size, while it shows.
    pub shot: Option<ShotView<'a>>,
    /// The copied image's thumbnail for a `ClipPreview` notice; `None` for
    /// text and files, or when the entry is gone (then the Clipboard badge).
    pub clip_notice: Option<ClipNoticeView<'a>>,
    /// The saved video's thumbnail for a `RecSaved` notice that names it;
    /// `None` for an audio recording, or when no frame could be read (then
    /// Bata or the badge).
    pub video_notice: Option<VideoThumbView<'a>>,
    /// The app's logo for a notice made from a real Windows toast; `None` for
    /// every other notice, or when no logo is known (then the letter badge).
    pub toast_logo: Option<ToastLogoView<'a>>,
    /// How much of a busy toast's slot the closed island has grown by this
    /// frame (0 to `geometry::TOAST_SLOT_EXTRA`, the animated shape's width
    /// over the one without the slot); 0 draws the compact views as ever.
    pub toast_slot_w: f32,
    /// The busy toast whose small logo sits beside the compact view.
    pub toast_slot: Option<ToastBadgeView<'a>>,
    /// The unread dot on the closed island: a busy toast came and went unseen.
    pub toast_dot: bool,
    /// The logo (or letter tile) of the toast the panel's strip shows.
    pub strip_badge: Option<ToastBadgeView<'a>>,
    /// The strip arriving or leaving the open panel (`motion::StripMotion`);
    /// `None` at rest.
    pub strip_motion: Option<StripFrame>,
    /// The ✕ of a timed full notice, while it shows or fades; `None` when it
    /// is not shown (alpha 0), which also leaves its click region out.
    pub notice_close: Option<NoticeCloseView>,
    /// What transitions add to this frame (`ui::motion`); all at rest by
    /// default.
    pub transit: Transit,
    /// Something moves outside the shape or the shape itself is morphing (a
    /// panel opening or closing, a hover lift, a rise, a slide, a reveal, a
    /// fade, a strip): the whole surface is redrawn and presented, not just
    /// what the shape covers (`ui::dirty`).
    pub full_redraw: bool,
    /// A play runs: the island is drawn from its deformed outline and the
    /// mascot and the clock move apart. `None` (always, at rest) draws the
    /// island as ever, and costs nothing.
    pub play: Option<PlayFrame>,
    /// Kaca: how far the island is glass this frame and how it is tinted.
    /// `None` (Solid, Tembus, Jadi muka, the fallback) draws as ever.
    pub glass: Option<GlassFrame>,
    /// Kaca: a polarity flip crossfading, as the glass it fades from and how
    /// far it is (`glass_fade::fade_t`). Below 1 the island is painted with
    /// both and the pixels blended; `None` or 1 draws `glass` alone.
    pub glass_fade: Option<(GlassFrame, f32)>,
}

pub use super::glass::GlassFrame;

/// What a running play asks of the renderer this frame: how the island is
/// deformed, where the play stands (`Beat::spread` moves the mascot and the
/// clock, `Beat::t` is the story's own time) and what happens to each
/// character of the clock.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayFrame {
    pub deform: Deform,
    pub beat: Beat,
    /// One per character of the clock (`%H:%M`). All `IDENTITY` draws the
    /// clock as the one run it is at rest.
    pub digits: [DigitFx; 5],
    /// What the mascot's slot shows: the app's head as ever, the story's
    /// head in its place, or nothing.
    pub slot: Slot,
    /// How much of its see-through halo a story head in the slot keeps.
    pub halo: f32,
    /// What the story draws behind, on and in front of the island, each part
    /// in its layer (`PAINT_ORDER`).
    pub parts: Vec<Part>,
}

/// A picture of a story's 3D figures, drawn in place of the parts of `cut`.
struct StoryPicture<'a> {
    cut: figures::Cut<'a>,
    picture: mascot3d::Picture,
}

impl PlayFrame {
    /// The story's `shot` at `beat`.
    pub fn of(shot: Shot, beat: Beat) -> Self {
        Self {
            deform: shot.deform,
            beat,
            digits: shot.digits,
            slot: shot.slot,
            halo: shot.halo,
            parts: shot.parts,
        }
    }
}

/// What a play does to one character of the clock: shifted by `dx`, `dy`
/// (dip), turned by `rot_deg` and scaled by `scale` (its width by `scale_x`
/// more) about the character's own centre, drawn at `alpha` of the clock's
/// own, and `ch` drawn in its cell in place of the clock's own character.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DigitFx {
    pub dx: f32,
    pub dy: f32,
    pub rot_deg: f32,
    pub scale: f32,
    pub scale_x: f32,
    pub alpha: f32,
    pub ch: Option<char>,
}

impl DigitFx {
    /// Leaves the character where and as the layout puts it.
    pub const IDENTITY: DigitFx = DigitFx {
        dx: 0.0,
        dy: 0.0,
        rot_deg: 0.0,
        scale: 1.0,
        scale_x: 1.0,
        alpha: 1.0,
        ch: None,
    };
}

/// A character's own move under `fx`, about the centre `c` of its cell.
fn digit_matrix(fx: &DigitFx, c: (f32, f32)) -> Matrix3x2 {
    Matrix3x2::scale_around(fx.scale * fx.scale_x, fx.scale, Vector2::new(c.0, c.1))
        * turn_about(fx.rot_deg, c, (fx.dx, fx.dy))
}

/// Whether any character needs a place of its own. When none does, the clock
/// stays the single run it is at rest.
pub fn per_character_wanted(fx: &[DigitFx]) -> bool {
    fx.iter().any(|f| *f != DigitFx::IDENTITY)
}

/// How far a played Notch's shoulder runs into the body (dip).
const SHOULDER_TUCK: f32 = 3.0;

/// A digit prop's outline: its glyph in the island's colour this far off in
/// eight directions (dip), under the glyph itself.
const PROP_OUTLINE: [(f32, f32); 8] = [
    (-0.7, 0.0),
    (0.7, 0.0),
    (0.0, -0.7),
    (0.0, 0.7),
    (-0.5, -0.5),
    (0.5, -0.5),
    (-0.5, 0.5),
    (0.5, 0.5),
];
/// The whistle arcs' stroke (dip).
const WHISTLE_W: f32 = 0.85;

/// The play this frame draws. Only the idle island plays, and never the one
/// shrunk to the eyes; any other frame keeps the island's own shape.
fn playing<'a>(play: Option<&'a PlayFrame>, view: &View, eyes: bool) -> Option<&'a PlayFrame> {
    play.filter(|_| *view == View::Idle && !eyes)
}

/// `PAINT_ORDER` cut at the island's fill: the steps below it, and the
/// steps over the island's content (the slot head and the rest of the view),
/// the played clock among them.
fn layer_runs() -> (&'static [Pass], &'static [Pass]) {
    let order: &'static [Pass] = &PAINT_ORDER;
    let fill = order.iter().position(|p| *p == Pass::Fill).unwrap_or(0);
    (&order[..fill], &order[fill + 1..])
}

/// What a story's drawables are placed by: the played clock (its box and
/// its time) for a digit, the app's pose under a story's head.
struct Placing<'a> {
    clock: Option<(Rect, &'a str)>,
    pose: Option<Pose>,
    /// Only the flat signs of its heads: a 3D picture has the rest.
    signs: bool,
}

/// The idle layout as a play puts it: the mascot and the clock pushed to the
/// island's ends by the beat's spread. Untouched without a play.
fn play_layout(layout: IdleLayout, shape: ShapeRect, play: Option<&PlayFrame>) -> IdleLayout {
    match play {
        Some(p) => spread_offsets(layout, shape, p.beat.spread),
        None => layout,
    }
}

/// The notice's ✕ this frame: its fade and whether the pointer is on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoticeCloseView {
    pub alpha: f32,
    pub hot: bool,
}

/// What a copy preview draws in its badge spot (`NoticeKind::ClipPreview`):
/// the history entry's thumbnail, cover-cropped to the badge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipNoticeView<'a> {
    /// The history entry's id (the notice's `id`, and the bitmap cache's key).
    pub id: u64,
    pub thumb: &'a Thumb,
}

/// What a saved video's notice draws in its badge spot
/// (`NoticeKind::RecSaved` with a `thumb`): the video's thumbnail,
/// cover-cropped to the badge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoThumbView<'a> {
    /// The thumbnail's id (the notice's `thumb`, and the bitmap cache's key).
    pub id: u64,
    pub thumb: &'a Thumb,
}

/// The thumbnail a notice of `kind` draws: `view` when it is the saved
/// video the notice names, else none (an audio recording, another video,
/// any other notice).
pub fn video_thumb_for<'a>(
    kind: &NoticeKind,
    view: Option<VideoThumbView<'a>>,
) -> Option<VideoThumbView<'a>> {
    match kind {
        NoticeKind::RecSaved {
            thumb: Some(id), ..
        } => view.filter(|v| v.id == *id),
        _ => None,
    }
}

/// The picture in a notice's badge spot, when the notice names one.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NoticeThumb<'a> {
    /// A copied image (`NoticeKind::ClipPreview`).
    Clip(ClipNoticeView<'a>),
    /// A saved video (`NoticeKind::RecSaved`).
    Video(VideoThumbView<'a>),
}

impl<'a> NoticeThumb<'a> {
    /// The picture the notice of `kind` names among the frame's two.
    fn of(
        kind: &NoticeKind,
        clip: Option<ClipNoticeView<'a>>,
        video: Option<VideoThumbView<'a>>,
    ) -> Option<Self> {
        match (kind, clip) {
            (NoticeKind::ClipPreview { id }, Some(view)) if view.id == *id => {
                Some(Self::Clip(view))
            }
            _ => video_thumb_for(kind, video).map(Self::Video),
        }
    }
}

/// A busy toast's small badge (the slot beside a compact view, the panel's
/// strip): the app's logo when one is known, else a letter tile of `source`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastBadgeView<'a> {
    pub source: &'a str,
    pub logo: Option<ToastLogoView<'a>>,
}

/// What a toast notice draws in its badge (`NoticeKind::App` with `toast`):
/// the app's logo, contained, over the badge plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastLogoView<'a> {
    /// The logo key (`notif::logo_key`), also the bitmap cache's key.
    pub key: &'a str,
    pub thumb: &'a Thumb,
}

/// What the screenshot preview draws (`NoticeKind::Screenshot`): its
/// thumbnail (at most 460 × 272, the box at 2×), the size in pixels and
/// the file's size (the bitmap's until its file is found).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotView<'a> {
    pub id: u64,
    pub thumb: &'a Thumb,
    pub w: u32,
    pub h: u32,
    pub bytes: u64,
}

/// What the cleaner shows: its mode, the ticks and the armed button (the
/// reducer's), the last scan and what runs (the app's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CleanerView<'a> {
    pub mode: CleanMode,
    /// By `CleanCat::index`.
    pub checked: [bool; 7],
    /// The button (either mode's) is armed: "Yakin? Hapus …".
    pub armed: bool,
    /// The last scan; `None` before the first one ends.
    pub scan: Option<&'a ScanResult>,
    pub scanning: bool,
    /// The own mode's clean runs: rows and button take no clicks.
    pub busy: bool,
    pub mole: MoleView<'a>,
}

/// The Mole mode: where it stands and its options (the reducer's), what
/// was found, read and measured (the app's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoleView<'a> {
    pub phase: MolePhase,
    pub opts: MoleOpts,
    /// The preview's log shows in place of the groups.
    pub show_log: bool,
    /// The Mole found: its version, and whether it is the tested 1.30.x.
    pub version: Option<&'a str>,
    pub tested: bool,
    /// The last dry-run that finished well, read into groups.
    pub summary: Option<&'a PreviewSummary>,
    /// Mole's log, newest last.
    pub log: &'a std::collections::VecDeque<String>,
    /// The last clean's measured result.
    pub report: Option<&'a MoleReport>,
    /// How many lines the log is scrolled up from the newest; 0 follows.
    pub scroll: usize,
}

/// A Mole group's size column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupShown {
    /// "memindai…": Mole looks or previews.
    Scanning,
    Bytes(u64),
    /// "lihat log": nothing readable (never a guess).
    SeeLog,
}

/// A row's size column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowSize {
    /// "—": not measured (no scan yet, or a folder that cannot be read).
    Unknown,
    /// "memindai…".
    Scanning,
    Bytes(u64),
}

impl CleanerView<'_> {
    pub fn size(&self, cat: CleanCat) -> RowSize {
        if self.scanning {
            return RowSize::Scanning;
        }
        match self.scan.map(|s| s.cats[cat.index()]) {
            Some(c) if c.measured => RowSize::Bytes(c.bytes),
            _ => RowSize::Unknown,
        }
    }

    /// The measured size of the ticked rows.
    pub fn picked_bytes(&self) -> u64 {
        CleanCat::ALL
            .into_iter()
            .filter(|c| self.checked[c.index()])
            .filter_map(|c| match self.size(c) {
                RowSize::Bytes(b) => Some(b),
                _ => None,
            })
            .sum()
    }

    /// The button takes a click: something ticked, nothing running.
    pub fn go_live(&self) -> bool {
        !self.scanning
            && !self.busy
            && self.mole.phase != MolePhase::Running
            && self.checked.iter().any(|c| *c)
    }

    /// Mole mode: what shows and what takes a click, by the phase.
    pub fn mole_look(&self) -> crate::ui::panel_layout::MoleLook {
        use crate::ui::panel_layout::{MoleBody, MoleLook};
        let m = &self.mole;
        let running = m.phase == MolePhase::Running;
        let body = match m.phase {
            MolePhase::Missing => MoleBody::Card,
            MolePhase::Running => MoleBody::Log { result: false },
            MolePhase::Finished { .. } => MoleBody::Log { result: true },
            MolePhase::Previewed { .. } if m.show_log => MoleBody::Log { result: false },
            _ => MoleBody::Rows,
        };
        let previewed = matches!(m.phase, MolePhase::Previewed { .. });
        let ready = m.phase
            == MolePhase::Previewed {
                opts: m.opts,
                ok: true,
            };
        let unreadable = MoleGroup::ALL
            .map(|g| previewed && body == MoleBody::Rows && self.group(g) == GroupShown::SeeLog);
        MoleLook {
            body,
            seg_live: !self.busy && !running,
            opts_live: !running && body != MoleBody::Card,
            protect: matches!(
                m.phase,
                MolePhase::Scanning(_) | MolePhase::Previewed { .. } | MolePhase::Finished { .. }
            ),
            go: (ready && !self.busy) || matches!(m.phase, MolePhase::Finished { .. }),
            unreadable,
            log_toggle: previewed && m.show_log,
        }
    }

    /// A Mole group's size: read from the preview, "lihat log" when it
    /// could not be (or the preview failed), "memindai…" before.
    pub fn group(&self, g: MoleGroup) -> GroupShown {
        match self.mole.phase {
            MolePhase::Previewed { ok: false, .. } => GroupShown::SeeLog,
            MolePhase::Previewed { ok: true, .. } => {
                match self.mole.summary.map(|s| s.groups[g.index()]) {
                    Some(GroupSize::Bytes(b)) => GroupShown::Bytes(b),
                    _ => GroupShown::SeeLog,
                }
            }
            _ => GroupShown::Scanning,
        }
    }
}

/// What the System page shows.
pub struct SystemView<'a> {
    /// The last page sample; `None` before the first (dashes, not zeros).
    pub sample: Option<&'a SystemSample>,
    /// The figures as they glide to that sample; `None` draws the sample's.
    pub eased: Option<&'a crate::system::Figures>,
    /// The CPU line's points, oldest first (`system::CpuHistory`).
    pub history: &'a [f32],
    /// The warning limits: a drive under `disk_warn_gb` free or RAM over
    /// `ram_warn_percent` draws its meter in ochre.
    pub disk_warn_gb: u32,
    pub ram_warn_percent: u8,
}

/// The robot's face and pose for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RobotFrame {
    pub expr: Expr,
    pub pose: Pose,
}

/// Which of the demo's cat sheets `draw_robot_sheet` draws.
#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetKind {
    Faces,
    /// The four coats; the `Surface` is the one chosen (`DI_SURFACE`),
    /// unresolved: `Auto` gives each coat its own, any other is every coat's.
    Colors(crate::theme::Surface),
    /// Every coat of the three mascots, the surface chosen as in `Colors`.
    AllColors(crate::theme::Surface),
    Accessories,
    /// The falk's hop, the octopus's flush, the coiled sleep, the greeting wave.
    Extras,
}

/// The playback position within a track of known length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub position_ms: u64,
    pub end_ms: u64,
}

impl Progress {
    /// The position at `now` (frozen while paused, clamped to the end);
    /// `None` without a timeline or when the player reports no length.
    pub fn at(timeline: Option<&Timeline>, playing: bool, now: Instant) -> Option<Self> {
        let t = timeline.filter(|t| t.end_ms > 0)?;
        Some(Self {
            position_ms: lyrics::position_at(t, playing, now),
            end_ms: t.end_ms,
        })
    }

    /// How far through the track, 0..=1; `None` when the length is unknown.
    pub fn fraction(&self) -> Option<f32> {
        (self.end_ms > 0)
            .then(|| (self.position_ms as f64 / self.end_ms as f64).clamp(0.0, 1.0) as f32)
    }
}

/// The compact media's progress line: its full track and the played part.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LineRects {
    track: Rect,
    fill: Rect,
}

/// The notch's progress line is this thick,
const PROGRESS_LINE_H: f32 = 2.0;
/// this far above the shape's bottom edge,
const PROGRESS_LINE_BOTTOM: f32 = 3.0;
/// and its ends this far inside the rounded corners at that height.
const PROGRESS_LINE_MARGIN: f32 = 3.0;

/// The progress line along the compact shape's bottom edge, its ends where
/// the rounded corners leave room at the line's height (so it never leaves
/// the shape); the fill is `fraction` of the track. `None` when the length
/// is unknown or the shape too narrow.
fn compact_progress(style: Style, s: ShapeRect, progress: Progress) -> Option<LineRects> {
    let fraction = progress.fraction()?;
    let r = corner_radius(style, s);
    let bottom = s.y + s.h - PROGRESS_LINE_BOTTOM;
    // The line's lowest point against the bottom corners' circles.
    let dy = (bottom - (s.y + s.h - r)).max(0.0);
    let dx = (r * r - dy * dy).max(0.0).sqrt();
    let inset = r - dx + PROGRESS_LINE_MARGIN;
    let w = s.w - 2.0 * inset;
    if w <= 0.0 {
        return None;
    }
    let track = Rect {
        x: s.x + inset,
        y: bottom - PROGRESS_LINE_H,
        w,
        h: PROGRESS_LINE_H,
    };
    let fill = Rect {
        w: w * fraction,
        ..track
    };
    Some(LineRects { track, fill })
}

/// What the CLI page shows.
pub struct CliView<'a> {
    /// Everything printed so far (echoed commands included).
    pub output: &'a Output,
    /// Which of those lines are echoed commands.
    pub echoes: &'a Echoes,
    /// Lines scrolled up from the newest.
    pub scroll: usize,
    /// The header chip: idle, running since, or how the last run ended.
    pub run: RunState,
    pub shell: Shell,
    /// Where commands run.
    pub cwd: &'a str,
    /// The hidden EDIT's text and selection (UTF-16 offsets, start ≤ end;
    /// the caret is at the end).
    pub input: &'a str,
    pub selection: (usize, usize),
    /// The input has the keyboard: caret, focus ring and the lock banner.
    pub focused: bool,
    /// Earlier commands starting with the input, newest first, and the
    /// highlighted one.
    pub suggestions: Vec<&'a str>,
    pub selected: usize,
    /// The enlarged panel.
    pub tall: bool,
    /// The folder came from the last active Explorer window: the accent
    /// "dari Explorer" chip shows before it.
    pub from_explorer: bool,
    /// The folder menu, while it is open.
    pub menu: Option<&'a FolderMenuView>,
}

/// What the Devices page shows: the drives as last listed, which are being
/// ejected, the refusals, the card expanded and how far the list is scrolled.
pub struct DevicesView<'a> {
    pub list: &'a [Device],
    pub ejecting: &'a std::collections::HashSet<String>,
    pub vetoes: &'a std::collections::HashMap<String, Veto>,
    /// The key of the device whose details show.
    pub expanded: Option<&'a str>,
    pub scroll: f32,
}

/// What the Rekam page shows besides the recording itself (`Frame::rec`):
/// its tab, the sources chosen while none runs, and the tab's newest
/// recordings.
pub struct RecordView<'a> {
    pub sources: crate::model::RecSources,
    pub recent: &'a [crate::model::RecEntry],
    /// The names of the devices the sources use, `[mic, system]`.
    pub devices: &'a [String; 2],
    /// "Audio" or "Layar": what `recent` lists and the big button starts.
    pub tab: crate::model::RecKind,
    /// The trash was clicked once: the card asks "Buang video ini?".
    pub discard_armed: bool,
    /// Live captions are on: the "Caption langsung" switch shows it.
    pub captions_on: bool,
    /// How many recordings the tab's folder lists in all (`RecScan::total`):
    /// the page's "N lagi di folder" counts the ones not shown.
    pub total: usize,
    /// The chosen device of a source is not there, `[mic, system]`: its
    /// device line says so in ochre.
    pub missing: [bool; 2],
    /// The screen recording's size and rate, "1080p · 30 fps", for the idle
    /// Layar tab's "Kualitas" row.
    pub quality: String,
    /// The mic mute hotkey's text ("Ctrl+Alt+M"), shown beside "Dibisukan";
    /// `None` when unbound.
    pub mute_hotkey: Option<String>,
    /// The tab's record hotkey's text (Ctrl+Alt+R on Audio, the screen one on
    /// Layar) for the empty list's hint; `None` when unbound.
    pub start_hotkey: Option<String>,
    /// The local date: the list's "Hari ini" and "Kemarin".
    pub today: chrono::NaiveDate,
}

/// What the quick search shows.
pub struct SearchView<'a> {
    /// The field's text and selection (UTF-16 offsets).
    pub query: &'a str,
    pub selection: (usize, usize),
    /// The field has the keyboard: caret and focus ring.
    pub focused: bool,
    pub results: &'a [SearchResult],
    /// The highlighted row (Enter runs it).
    pub selected: usize,
    /// What the details worker found for the rows (icons, counts, sizes), by
    /// path. A row without an entry shows its glyph.
    pub details: &'a std::collections::HashMap<std::path::PathBuf, Detail>,
    /// The first walk of the user's folders is still running.
    pub indexing: bool,
}

/// The Clipboard page's preview for one frame: the card's id (the bitmap
/// cache's key), its header title and what the body shows.
#[derive(Clone, Copy)]
pub struct ClipPreviewView<'a> {
    pub id: u64,
    pub title: &'a str,
    pub body: ClipPreviewBody<'a>,
}

/// What a Clipboard picture preview draws in its body.
#[derive(Clone, Copy)]
pub struct ClipPicture<'a> {
    pub state: &'a PreviewState,
    /// The picture at its real size, when that is more than `state` holds.
    pub full: Option<&'a Arc<Thumb>>,
    /// The part the enlarged view looks at; `None`: the whole picture, fitted.
    pub zoom: Option<(f32, f32)>,
    /// A click enlarges it, or shows it whole again.
    pub clickable: bool,
}

/// What the Clipboard preview draws in its body.
#[derive(Clone, Copy)]
pub enum ClipPreviewBody<'a> {
    Image(ClipPicture<'a>),
    Text {
        text: &'a str,
        mono: bool,
        scroll: usize,
    },
}

/// What the Clipboard page shows.
pub struct ClipView<'a> {
    /// "Riwayat clipboard" is on.
    pub enabled: bool,
    /// The entries matching the search, newest first.
    pub items: Vec<&'a Clip>,
    /// All entries, for "Cari di N item…".
    pub total: usize,
    /// The search field's text and selection (UTF-16 offsets).
    pub query: &'a str,
    pub selection: (usize, usize),
    /// The search field has the keyboard: caret and focus ring.
    pub focused: bool,
    /// The selected card (an entry id): accent ring and its buttons.
    pub selected: Option<u64>,
    /// Rows of cards scrolled.
    pub scroll: usize,
    /// "Now" for the cards' "2 mnt lalu": the clock, or the demo's fixed time.
    pub now: NaiveDateTime,
    /// "Hapus semua" shows: history on, no search, an entry not pinned.
    pub clearable: bool,
    /// "Hapus semua" was pressed once and now reads "Yakin?".
    pub armed: bool,
    /// The open card preview, if any.
    pub preview: Option<ClipPreviewView<'a>>,
}

impl ClipView<'_> {
    /// Nothing on the page: history on but empty (the demo's base).
    #[cfg(debug_assertions)]
    pub fn empty(now: NaiveDateTime) -> ClipView<'static> {
        ClipView {
            enabled: true,
            items: Vec::new(),
            total: 0,
            query: "",
            selection: (0, 0),
            focused: false,
            selected: None,
            scroll: 0,
            now,
            clearable: false,
            armed: false,
            preview: None,
        }
    }
}

/// What the Notifikasi page shows.
pub struct NotifView<'a> {
    /// The entries, newest first.
    pub items: &'a [NotifEntry],
    /// App logos by logo key (`NotifEntry::logo_key`).
    pub logos: &'a std::collections::HashMap<String, Thumb>,
    /// The selected row (an entry id): highlight and its buttons.
    pub selected: Option<u64>,
    /// Rows scrolled.
    pub scroll: usize,
    /// "Jumlah maksimal", for "n / max".
    pub cap: u32,
    /// "Simpan notifikasi" is on (off: a note under the header).
    pub record: bool,
    /// "Jeda" is on.
    pub paused: bool,
    /// The listener has no access: the message and its button replace the list.
    pub no_access: bool,
    /// "Hapus semua" waits for its second click ("Yakin?").
    pub armed: bool,
    /// "Now" for the times: the clock, or the demo's fixed time.
    pub now: DateTime<Local>,
}

/// What the open folder menu lists, top to bottom (`cli_folders::menu_items`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FolderMenuView {
    pub items: Vec<crate::cli_folders::MenuItem>,
}

/// Draws the island into an offscreen premultiplied DIB and pushes it to the
/// window: with `UpdateLayeredWindow` in classic mode, through `Live` in live
/// mode. Pixels outside the shape stay alpha 0, so they are invisible and
/// click-through (live mode keeps them out of the window region).
pub struct Renderer {
    d2d: ID2D1Factory,
    wic: IWICImagingFactory,
    /// The shared DirectWrite factory: text layouts are made per draw.
    dwrite: IDWriteFactory,
    /// Tabular figures, applied to every line of text.
    tabular: IDWriteTypography,
    fonts: Fonts,
    /// The UI typeface `fonts` was built for; display tracking follows it.
    ui_font: UiFont,
    /// Studio icon geometries, built on `d2d`.
    icons: IconSet,
    /// Bata's face strokes, built on `d2d`.
    robot: RobotPainter,
    /// `set_mascot_alpha`.
    mascot_alpha: f32,
    surface: Option<Surface>,
    target: Option<Target>,
    /// Most recently used first; at most `ART_SLOTS`.
    art: Vec<CachedArt>,
    regions: HitRegions,
    scale: f32,
    /// The faint drag margin is drawn (`App::on_halo_poll`).
    halo: bool,
    /// Round caps for the pomodoro progress arcs.
    round_cap: ID2D1StrokeStyle,
    /// A dashed outline (the shelf's drop zone).
    dashed: ID2D1StrokeStyle,
    /// Origin of the equalizer animation's clock.
    epoch: Instant,
    /// The palette of the frame being drawn.
    palette: Palette,
    /// Where the last frame drew the CLI input's caret, in logical px; the
    /// IME's composition window goes there.
    cli_caret: std::cell::Cell<Option<Rect>>,
    /// The same for the Clipboard search field.
    clip_caret: std::cell::Cell<Option<Rect>>,
    /// And for the quick search's field.
    search_caret: std::cell::Cell<Option<Rect>>,
    /// Clipboard thumbnails as bitmaps of the current target, by entry id;
    /// entries no longer drawn are dropped each frame.
    clip_thumbs: std::cell::RefCell<Vec<(u64, ID2D1Bitmap)>>,
    /// The shelf's card thumbnails as bitmaps of the current target, by card
    /// key and decode: at most `SHELF_THUMB_CACHE`, the oldest dropped.
    shelf_thumbs: std::cell::RefCell<Vec<(String, Arc<Thumb>, ID2D1Bitmap)>>,
    /// The shelf preview's image as a bitmap of the current target, by card
    /// key and decode: one, replaced when either changes.
    shelf_preview_bm: std::cell::RefCell<Option<(String, Arc<Thumb>, ID2D1Bitmap)>>,
    /// The Clipboard text preview's wrapped lines, cached by card id, mono
    /// flag, UI font and column width bits.
    clip_preview_lines: std::cell::RefCell<Option<((u64, bool, UiFont, u32), std::rc::Rc<Vec<String>>)>>,
    /// App logos of the Notifikasi page as bitmaps of the current target, by
    /// logo key; keys no longer drawn are dropped each frame.
    notif_logos: std::cell::RefCell<Vec<(String, ID2D1Bitmap)>>,
    /// The quick search's shell icons as bitmaps of the current target, by
    /// path; paths no longer shown are dropped each frame.
    search_icons: std::cell::RefCell<Vec<(std::path::PathBuf, ID2D1Bitmap)>>,
    /// Susun's pick list icons as bitmaps of the current target, by exe key.
    arrange_icons: std::cell::RefCell<Vec<(String, ID2D1Bitmap)>>,
    /// The screenshot preview's thumbnail as a bitmap, by screenshot id.
    shot_thumb: std::cell::RefCell<Option<(u64, ID2D1Bitmap)>>,
    /// The saved video's thumbnail as a bitmap of the current target, by
    /// its id: one entry, replaced by the next video's.
    video_thumb: std::cell::RefCell<Option<(u64, ID2D1Bitmap)>>,
    /// While a compact view's content fades in with its morph, Bata is not
    /// part of the fade: `paint_robot` (or `paint_face_held`, for the face
    /// notch's face) keeps where it goes here, and `paint_island` draws it at
    /// full alpha once the faded layer is popped.
    robot_later: std::cell::Cell<Option<Option<Held>>>,
    /// Jadi muka: the closed compact view being painted draws the face in
    /// place of the head; `None` for every other view and style.
    face: std::cell::Cell<Option<FaceCtx>>,
    /// The last face painted, so it can fade out where it was while the fill
    /// turns from the face into a Gradasi view (a notice, the panel); read
    /// only during that morph.
    face_last: std::cell::Cell<Option<FaceShot>>,
    /// The idle face notch's clock box beside `face_last`, so the shrink to
    /// the eyes fades it where it was.
    face_clock: std::cell::Cell<Option<Rect>>,
    /// The island's outline for the face's mask and edge, kept for the
    /// (style, shape) it was built for.
    face_outline: std::cell::RefCell<Option<(OutlineKey, ID2D1Geometry)>>,
    /// Jadi muka's line on the outline this frame (its colour, width and
    /// alpha, `paint_face_edge`), gone back over the edge pieces once they
    /// are painted; `None` where the island draws none.
    face_line: std::cell::Cell<Option<(u32, f32, f32)>>,
    /// The dark shadow strength (0..1) the compact views', notices' and
    /// the panel's text, icons, equalizer, lyric and Bata are drawn with
    /// (`Frame::legibility`); 0 everywhere else.
    legible: std::cell::Cell<f32>,
    /// The fill alpha of the panel being painted on a see-through island
    /// (`with_panel_fill`), which its raised and track fills are drawn at a
    /// share of (`set_color`); 1 everywhere else.
    see_through: std::cell::Cell<f32>,
    /// What the see-through panel's text is judged against while it is
    /// painted: the panel's lightest fill colour and the alpha it rests at
    /// (`with_panel_fill`); `None` everywhere else.
    ink_ground: std::cell::Cell<Option<(u32, f32)>>,
    /// `notch_fill::see_through_ink` results for that panel (`panel_ink`).
    ink_memo: std::cell::RefCell<InkMemo>,
    /// The cat's colour and accessory for this frame (`Frame::cat`).
    cat: std::cell::Cell<CatLook>,
    /// The Gradasi `paint_island` filled the island with this frame (the
    /// colours as painted: blended with the face and the panel's), for the
    /// marks drawn on the fill that check their contrast against it (the
    /// compact REC dot's ring, the mascot's halo); `None` on a plain fill and
    /// outside `paint_island`.
    notch_grad: std::cell::Cell<Option<NotchGrad>>,
    /// The closed island's content is being painted: the mascot's halo
    /// checks `notch_grad` (never the panel's mascot).
    notch_halo: std::cell::Cell<bool>,
    /// What the island's glass shows under the mascot on this frame: the
    /// tint over the worst backdrop pixel, the small state's or the panel's;
    /// `None` off glass. A coat that does not read on it gets a thin edge in
    /// the polarity's ink there, not the halo.
    glass_behind: std::cell::Cell<Option<u32>>,
    /// The panel's glass over the far end of what a backdrop can be (black
    /// under smoke, white under frost): with `glass_behind`, the two ends
    /// every glyph on the panel must read against.
    glass_far: std::cell::Cell<Option<u32>>,
    /// The polarity of the glass content is drawn on this frame; `None` off
    /// glass.
    glass_polarity: std::cell::Cell<Option<glass::Polarity>>,
    /// A story's share of the mascot's halo (`paint_story_mascot`), 1
    /// otherwise; Gradasi's halo is scaled by it like the see-through one.
    halo_scale: std::cell::Cell<f32>,
    /// Gradasi's bottom colours for the (surface, tint, accent) they were
    /// worked out for.
    bottoms: std::cell::Cell<Option<((u32, u32, u32), Bottoms)>>,
    /// The Notifikasi time column's width (`notif_time_w`) for the language
    /// and year it was measured for; `set_ui_font` clears it.
    notif_time_cache: std::cell::Cell<Option<(crate::i18n::Lang, i32, f32)>>,
    /// The compact pomodoro's countdown box (`pomo_compact_time_w`);
    /// `set_ui_font` clears it.
    pomo_time_cache: std::cell::Cell<Option<f32>>,
    /// The signature of the frame on the surface now, set only after a
    /// successful present; `None` makes the next frame a full redraw
    /// (`invalidate`).
    last: Option<Drawn>,
    /// Kaca's blurred backdrop (`set_backdrop`); glass draws only while one
    /// is held.
    backdrop: Option<Arc<Backdrop>>,
    /// `backdrop` as a bitmap of the current target, by its generation:
    /// made on first use, dropped with the target and by `set_backdrop`.
    backdrop_bm: std::cell::RefCell<Option<(u64, ID2D1Bitmap)>>,
    /// The window's top-left in physical screen px (`draw`), where the
    /// backdrop is lined up from.
    win_origin: (i32, i32),
    /// How far the island being painted is glass (`glass_share`): its
    /// geometry loses that much of the Notch's shoulders. 0 off glass.
    glass_share: std::cell::Cell<f32>,
    /// The open panel is drawn on glass (Kaca): raised fills turn to thin
    /// glass and text is judged against what is painted under it.
    plates_on: std::cell::Cell<bool>,
    /// The palette the island was painted with before glass turned it light
    /// (`paint_island`): the CLI's terminal stays dark and keeps its colours.
    dark_palette: std::cell::Cell<Option<Palette>>,
    /// The next `fill_round` is a raised fill on glass, at this share of its
    /// full strength: it gets a hairline, faded by it, and counts as a
    /// plate.
    raised_next: std::cell::Cell<Option<f32>>,
    /// The fills the panel has drawn so far (page space), each with the
    /// colours it comes out as over the glass's two ends (`plate_bg`): what
    /// the text on it reads against.
    plated: std::cell::RefCell<Vec<(Rect, [u32; 2])>>,
    /// The glass painted in place of `Frame::glass`: a crossfade's old
    /// glass, for its first paint only (`paint_fade`).
    fade_glass: Option<GlassFrame>,
    /// A crossfade's old pixels (rows packed), kept between fades so a
    /// fade frame allocates nothing.
    fade_px: Vec<u8>,
    /// Test only: every text and icon the panel drew, as its ink bounds,
    /// colour, alpha and whether it is an icon.
    #[cfg(test)]
    text_log: std::cell::RefCell<Vec<(Rect, u32, f32, bool)>>,
    /// Test only: every fill the panel counted as a plate, as its bounds on
    /// the surface, whether it was a raised fill and its alpha.
    #[cfg(test)]
    plate_log: std::cell::RefCell<Vec<(Rect, bool, f32)>>,
    /// The WIC bitmap's pixels as they were before the debug self-check's
    /// full redraw, written back after it; reused between frames.
    #[cfg(debug_assertions)]
    check_saved: Vec<u8>,
    /// The window is presented live (`IslandWindow::is_live`), read at the
    /// start of each draw: the compositor blurs what is behind the glass, so
    /// the snapshot backdrop is neither needed nor painted.
    live: bool,
    /// Live: which pixels of the frame on the window are drawn (alpha above
    /// 0); the click region is grown from it.
    mask: Option<Mask>,
    /// Live: `mask` grown by a pixel, kept so the next frame does not grow
    /// the previous mask again. Set and cleared with `mask`.
    grown: Option<Mask>,
    /// Live: the click region the window has now (`next_region`); `None`
    /// before the first one or after one failed to apply.
    applied: Option<Mask>,
    /// Live: the opacity of the frame on the window.
    live_opacity: f32,
    /// Live: what the glass mask on the window was drawn for; `None` while
    /// the glass is hidden.
    glass_mask_key: Option<MaskKey>,
    /// Live: a present failed, so the window's glass mask may not be the one
    /// `glass_mask_key` says; the next frame sends (or hides) it anyway.
    mask_stale: bool,
    /// Live: the geometry this frame's glass was painted through, and its
    /// key, noted by `paint_island_inner` for the glass mask.
    glass_drawn: Option<(MaskKey, ID2D1Geometry)>,
    /// The software target the glass mask is filled on, made once per size.
    mask_target: Option<MaskTarget>,
    /// Live: when presenting last failed and the composition tree could not
    /// be rebuilt; the next try waits `LIVE_RETRY` from then.
    live_broken: Option<Instant>,
    /// A live presenting failure was logged. Only the first of each failure
    /// run is, on purpose: a tree that stays broken is retried every
    /// `LIVE_RETRY`, and logging each try would fill the log. A successful
    /// present ends the run.
    live_logged: bool,
    /// Live: the rect the last frame uploaded and whether it sent the glass
    /// mask too, for the cost log (`DI_GLASS_COST`).
    pub last_upload: Option<((i32, i32, i32, i32), bool)>,
}

/// What a glass mask was drawn for: the same key draws the same mask. A
/// played (mascot) outline changes every frame, so a key with `played` never
/// matches.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MaskKey {
    style: Style,
    /// The shape's x, y, w, h and radius, as bits.
    shape: [u32; 5],
    /// The Notch's shoulder depth, as bits (it follows the glass share).
    shoulder: u32,
    played: bool,
    scale: u32,
    size: SIZE,
}

impl MaskKey {
    fn matches(self, other: Option<MaskKey>) -> bool {
        !self.played && other == Some(self)
    }
}

/// The glass mask's own target: a software target on a WIC bitmap, like
/// `Target`, with one white brush.
struct MaskTarget {
    rt: ID2D1RenderTarget,
    bitmap: IWICBitmap,
    size: SIZE,
    brush: ID2D1SolidColorBrush,
}

/// What a live present does to the glass mask on the window.
enum GlassMask {
    /// Leave it: it was drawn for this frame's key.
    Same,
    /// Draw this one (full-window premultiplied BGRA).
    Show(Vec<u8>),
    /// Hide the glass.
    Hide,
}

/// How long a broken composition tree waits before the next rebuild, in ms
/// (the app's retry timer waits as long).
pub const LIVE_RETRY_MS: u32 = 1_000;
const LIVE_RETRY: std::time::Duration = std::time::Duration::from_millis(LIVE_RETRY_MS as u64);

/// This frame's drawn-pixel mask (alpha above 0) from the full frame
/// `bgra` (`w` x `h`): on a dirty plan only the uploaded rows (`rect`'s top
/// to bottom) are read again over `prev`; otherwise, or when `prev` is
/// another size, the whole frame is.
fn frame_mask(
    prev: Option<&Mask>,
    bgra: &[u8],
    (w, h): (u32, u32),
    plan: Plan,
    rect: (i32, i32, i32, i32),
) -> Mask {
    match (prev, plan) {
        (Some(m), Plan::Dirty(_)) if m.size() == (w, h) => {
            let mut m = m.clone();
            m.update_rows(bgra, rect.1.max(0) as u32, rect.3.max(0) as u32);
            m
        }
        _ => Mask::from_bgra(bgra, w, h),
    }
}

/// The click region a live frame puts on the window: this frame's drawn
/// pixels and the previous frame's, each already grown by a pixel
/// (`Mask::grown`), so a pixel drawn in either keeps taking clicks while the
/// compositor catches up. Nothing at opacity 0, which is invisible and
/// click-through.
fn next_region(prev_grown: Option<&Mask>, this_grown: &Mask, opacity: f32) -> Mask {
    if opacity <= 0.0 {
        return Mask::empty(this_grown.size().0, this_grown.size().1);
    }
    match prev_grown {
        Some(prev) if prev.size() == this_grown.size() => this_grown.union(prev),
        _ => this_grown.clone(),
    }
}

struct Fonts {
    /// Notice titles, the compact pomodoro's countdown: DM Sans 12.5 medium.
    title: IDWriteTextFormat,
    /// Body text: DM Sans 12.
    secondary: IDWriteTextFormat,
    /// Event, note and reminder titles: DM Sans 12 medium.
    body_medium: IDWriteTextFormat,
    /// A notice badge's letter.
    badge: IDWriteTextFormat,
    /// The idle clock: DM Sans 600 16.
    clock: IDWriteTextFormat,
    /// The lyric line in the notch: DM Sans 600 16.
    lyric: IDWriteTextFormat,
    /// The rest sign of an instrumental gap, larger than the words.
    lyric_rest: IDWriteTextFormat,
    /// Page titles ("Oktober 2026", "Pomodoro", "Notes"): DM Sans 600 20.
    heading: IDWriteTextFormat,
    /// Captions: DM Sans 10.5.
    small: IDWriteTextFormat,
    small_center: IDWriteTextFormat,
    small_center_bold: IDWriteTextFormat,
    /// Hour labels, group headings, weekday names: DM Sans 9.5.
    micro: IDWriteTextFormat,
    micro_center: IDWriteTextFormat,
    /// The Music page's elapsed and total times: DM Sans 10.
    track_time: IDWriteTextFormat,
    track_time_right: IDWriteTextFormat,
    /// Week view chips: title and time.
    chip_title: IDWriteTextFormat,
    chip_time: IDWriteTextFormat,
    /// Month grid days, and today's in bold: DM Sans 11.5.
    cell: IDWriteTextFormat,
    cell_bold: IDWriteTextFormat,
    /// Week view day numbers: DM Sans 15 medium.
    day_number: IDWriteTextFormat,
    /// Tile labels, times, small buttons: DM Sans 11.
    eleven: IDWriteTextFormat,
    eleven_center: IDWriteTextFormat,
    button: IDWriteTextFormat,
    button_center: IDWriteTextFormat,
    /// The compact media title: DM Sans 12.
    compact: IDWriteTextFormat,
    /// A note card's text under its title: wraps, trimmed at the bottom.
    snippet: IDWriteTextFormat,
    body_center: IDWriteTextFormat,
    body_right: IDWriteTextFormat,
    /// The pomodoro countdown: DM Sans 600 48.
    big_time: IDWriteTextFormat,
    /// The media page's title (DM Sans 600 28) and artist.
    song: IDWriteTextFormat,
    artist: IDWriteTextFormat,
    /// The CLI's output and input: DM Mono 11, else Cascadia Mono or Consolas.
    mono: IDWriteTextFormat,
    /// The CLI's suggestions: the matched part in DM Mono 11 medium.
    mono_medium: IDWriteTextFormat,
    /// The CLI's folder chip: DM Mono 10.5; a folder too long is cut in the
    /// middle, keeping its last part (path ellipsis).
    chip_mono: IDWriteTextFormat,
    /// The CLI's shell chip: DM Mono 10.5.
    mono_small: IDWriteTextFormat,
    /// The CLI's Stop button: DM Sans 10.5 medium.
    small_medium: IDWriteTextFormat,
    /// The System page's CPU figure: DM Sans 600 30, centred.
    sys_big: IDWriteTextFormat,
    /// A meter's name ("RAM", "Disk C:"): DM Sans 600 11.5.
    meter_name: IDWriteTextFormat,
    /// A meter's figures: DM Sans 11, right-aligned.
    eleven_right: IDWriteTextFormat,
    /// A process row's CPU and memory: DM Sans 10.5, right-aligned.
    small_right: IDWriteTextFormat,
    /// A cleaner row's name: DM Sans 11.5.
    row_name: IDWriteTextFormat,
    /// A cleaner row's size: DM Sans 600 11.5, right-aligned.
    row_size: IDWriteTextFormat,
    /// Mole's log: DM Mono 9.5.
    mono_log: IDWriteTextFormat,
    /// A Clipboard card's value, two lines: DM Sans 11, links and code in
    /// DM Mono 10.5.
    clip_value: IDWriteTextFormat,
    clip_mono: IDWriteTextFormat,
    /// The Clipboard preview's wrapped text: prose (12) and code (11), uniform
    /// 16 / 12 line spacing, no trimming.
    clip_preview_text: IDWriteTextFormat,
    clip_preview_mono: IDWriteTextFormat,
    /// A Clipboard card's kind label (uppercase): DM Sans 9 medium.
    clip_kind: IDWriteTextFormat,
    /// The search field: DM Sans 11.5.
    clip_search: IDWriteTextFormat,
    /// The Rekam page: a tab, "Rekam" and the discard's question (DM Sans
    /// 11.5 medium, centred), a source's name (the same, leading), and the
    /// Layar tab's hint (DM Sans 10.5, centred, two lines).
    rec_center: IDWriteTextFormat,
    rec_name: IDWriteTextFormat,
    rec_hint: IDWriteTextFormat,
}

/// Device-dependent drawing state; rebuilt if Direct2D reports the target lost
/// and with the surface. A software target on a WIC bitmap the size of the
/// surface: the bitmap keeps the last frame's pixels, so a dirty frame draws
/// only inside its clip, and only the dirty rows are copied to the DIB.
struct Target {
    rt: ID2D1RenderTarget,
    /// What `rt` draws on (32 bpp premultiplied BGRA).
    bitmap: IWICBitmap,
    /// The surface size `bitmap` was made for.
    size: SIZE,
    brush: ID2D1SolidColorBrush,
    /// Clips panel content to the rounded shape.
    layer: ID2D1Layer,
    /// An opacity layer inside the first (a page fading in, compact content
    /// fading with its morph). A layer cannot be pushed twice at once.
    layer2: ID2D1Layer,
    /// A story's fading figure, inside either of the others (`push_fade`).
    /// Figures never nest, so one is enough.
    fade: ID2D1Layer,
    /// A `Draw::Clipped`'s clip, inside any of the others. Clipped parts
    /// never nest.
    clip: ID2D1Layer,
    /// Gradasi's brush and what it was made for (top, bottom, alpha bits,
    /// the shape's y and height bits): remade only when one changes.
    gradient: std::cell::RefCell<Option<([u32; 5], ID2D1Brush)>>,
}

/// 32-bpp top-down DIB selected into a memory DC; the layered window is
/// updated from it. The render target draws on its own WIC bitmap and the
/// finished rows are copied here (`Renderer::copy_to_surface`).
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    size: SIZE,
    /// The DIB's pixels (`size.cx * size.cy` BGRA, stride `size.cx * 4`).
    bits: *mut std::ffi::c_void,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Album art decoded at the size it is drawn (`pixels` on the short side),
/// keyed by byte length and the first 64 bytes so a new track's thumbnail is
/// noticed without hashing the whole image every frame. Drawing it is then a
/// near 1:1 copy, which matters while the equalizer redraws ~30 times a second.
/// `bitmap` is `None` when decoding failed, so bad bytes are not retried.
struct CachedArt<B = ID2D1Bitmap> {
    key: ArtKey,
    pixels: u32,
    kind: ArtKind,
    bitmap: Option<B>,
}

type ArtKey = (usize, Vec<u8>);

fn art_key(bytes: &[u8]) -> ArtKey {
    (bytes.len(), bytes[..bytes.len().min(64)].to_vec())
}

/// The cached decode of `key` at `pixels` and `kind` (`Some(None)`: it failed before),
/// moved to the front as most recently used.
fn art_lookup<B: Clone>(
    cache: &mut Vec<CachedArt<B>>,
    key: &ArtKey,
    pixels: u32,
    kind: ArtKind,
) -> Option<Option<B>> {
    let i = cache
        .iter()
        .position(|a| &a.key == key && a.pixels == pixels && a.kind == kind)?;
    let hit = cache.remove(i);
    let bitmap = hit.bitmap.clone();
    cache.insert(0, hit);
    Some(bitmap)
}

/// Adds a decode in front, dropping other tracks' art (never drawn again)
/// and the least recently used entry beyond `ART_SLOTS`.
fn art_store<B>(
    cache: &mut Vec<CachedArt<B>>,
    key: ArtKey,
    pixels: u32,
    kind: ArtKind,
    bitmap: Option<B>,
) {
    cache.retain(|a| a.key == key && (a.pixels != pixels || a.kind != kind));
    cache.truncate(ART_SLOTS - 1);
    cache.insert(
        0,
        CachedArt {
            key,
            pixels,
            kind,
            bitmap,
        },
    );
}

/// Short side of the blurred copy behind a whole cover, in px, whatever the box or DPI.
const BLUR_SIDE: u32 = 48;
/// Box radius of the copy's three blur passes: about 14 dip once stretched over a 196 dip cover.
const BLUR_RADIUS: u32 = 3;
/// Brightness the copy keeps, so the picture stands out over it.
const BLUR_DIM: f32 = 0.5;
/// No art decode grows past this on its long side: a 1 x 20000 sliver is a few KB as a PNG.
const ART_DECODE_MAX: u32 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtKind {
    /// Cropped to fill its square (the compact view).
    Crop,
    /// Cropped, or whole when `shows_whole` (the Music page).
    Fit,
    /// The blurred, dimmed copy behind a whole picture.
    Blurred,
}

/// Wide or tall enough (past 1.3:1) to show whole on the Music page instead of cropping.
fn shows_whole(w: u32, h: u32) -> bool {
    let (long, short) = (w.max(h) as u64, w.min(h) as u64);
    short > 0 && long * 10 > short * 13
}

/// Target decode size in px for a `w` x `h` image in a `pixels` square.
fn art_decode_size(w: u32, h: u32, pixels: u32, whole: bool) -> (u32, u32) {
    let (long, short) = (w.max(h).max(1), w.min(h).max(1));
    let fill = if whole && shows_whole(w, h) { long } else { short };
    let k = (pixels as f32 / fill as f32).min(ART_DECODE_MAX as f32 / long as f32);
    let side = |n: u32| ((n as f32 * k).round() as u32).max(1);
    (side(w), side(h))
}

/// WIC scaler for `from` -> `to`: Fant shrinks, cubic enlarges.
/// D2D's linear stretch of a small thumbnail is what made the cover look soft.
fn art_scaler(from: (u32, u32), to: (u32, u32)) -> Option<WICBitmapInterpolationMode> {
    if from == to {
        None
    } else if (to.0 as u64) * (to.1 as u64) < (from.0 as u64) * (from.1 as u64) {
        Some(WICBitmapInterpolationModeFant)
    } else {
        Some(WICBitmapInterpolationModeHighQualityCubic)
    }
}

/// A Fit decode's short side fills the box unless it chose the whole picture.
fn drawn_whole(px: (u32, u32), pixels: u32) -> bool {
    px.0.min(px.1) < pixels
}

/// Largest rect of shape `w` x `h` that fits inside `area`, centred and
/// snapped on the letterboxed axis so linear sampling never blurs a 1:1 decode.
fn whole_rect(area: Rect, w: f32, h: f32, scale: f32) -> Rect {
    let (w, h) = (w.max(1.0), h.max(1.0));
    let (kx, ky) = (area.w / w, area.h / h);
    let snap = |v: f32| (v * scale).round() / scale;
    if kx < ky {
        let rh = h * kx;
        Rect { x: area.x, y: snap(area.y + (area.h - rh) / 2.0), w: area.w, h: rh }
    } else if ky < kx {
        let rw = w * ky;
        Rect { x: snap(area.x + (area.w - rw) / 2.0), y: area.y, w: rw, h: area.h }
    } else {
        area
    }
}

/// Brush transform that cover-fills `area` with a `w` x `h` bitmap, centred.
fn cover_transform(area: Rect, w: f32, h: f32) -> Matrix3x2 {
    let (w, h) = (w.max(1.0), h.max(1.0));
    let k = (area.w / w).max(area.h / h);
    Matrix3x2 {
        M11: k,
        M12: 0.0,
        M21: 0.0,
        M22: k,
        M31: area.x + (area.w - w * k) / 2.0,
        M32: area.y + (area.h - h * k) / 2.0,
    }
}

/// Blurs, dims and makes opaque the BGRA copy drawn behind a whole cover.
fn blurred_copy(bgra: &mut [u8], w: u32, h: u32) {
    glass::box_blur3(bgra, w, h, BLUR_RADIUS);
    glass::grade(bgra, 1.0, BLUR_DIM);
    // The colour is premultiplied, so a transparent picture reads as over black.
    for p in bgra.chunks_exact_mut(4) {
        p[3] = 255;
    }
}

/// The columns of the accessories sheet: each one's cell in `card` and
/// the face size drawn in it (56, or the cell's width when that is less,
/// so the columns stand apart).
#[cfg(debug_assertions)]
fn accessory_sheet_columns(card: Rect, n: usize) -> Vec<(Rect, f32)> {
    let col = (card.w - 24.0) / n as f32;
    (0..n)
        .map(|c| {
            let cell = Rect {
                x: card.x + 12.0 + c as f32 * col + 3.0,
                y: card.y + 14.0,
                w: col - 6.0,
                h: card.h - 28.0,
            };
            (cell, 56.0f32.min(cell.w))
        })
        .collect()
}

impl Renderer {
    /// Needs COM initialized on the calling thread (for WIC).
    pub fn new() -> Result<Self> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let fonts = Fonts::new(&dwrite, UiFont::Sans)?;
            let icons = IconSet::new(&d2d)?;
            let robot = RobotPainter::new(&d2d)?;
            let tabular = fonts::tabular_figures(&dwrite)?;
            let round_cap = d2d.CreateStrokeStyle(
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
            )?;
            let dashed = d2d.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 10.0,
                    dashStyle: D2D1_DASH_STYLE_DASH,
                    dashOffset: 0.0,
                },
                None,
            )?;
            Ok(Self {
                d2d,
                wic,
                dwrite,
                tabular,
                fonts,
                ui_font: UiFont::Sans,
                icons,
                robot,
                mascot_alpha: 1.0,
                surface: None,
                target: None,
                art: Vec::new(),
                regions: HitRegions::default(),
                scale: 1.0,
                halo: false,
                round_cap,
                dashed,
                epoch: Instant::now(),
                // A placeholder until the first paint sets the configured
                // palette; a concrete surface, since Auto never reaches island().
                palette: theme::island(Accent::default(), theme::Surface::Espresso),
                cli_caret: std::cell::Cell::new(None),
                clip_caret: std::cell::Cell::new(None),
                search_caret: std::cell::Cell::new(None),
                clip_thumbs: std::cell::RefCell::new(Vec::new()),
                shelf_thumbs: std::cell::RefCell::new(Vec::new()),
                shelf_preview_bm: std::cell::RefCell::new(None),
                clip_preview_lines: std::cell::RefCell::new(None),
                notif_logos: std::cell::RefCell::new(Vec::new()),
                search_icons: std::cell::RefCell::new(Vec::new()),
                arrange_icons: std::cell::RefCell::new(Vec::new()),
                shot_thumb: std::cell::RefCell::new(None),
                video_thumb: std::cell::RefCell::new(None),
                robot_later: std::cell::Cell::new(None),
                face: std::cell::Cell::new(None),
                face_last: std::cell::Cell::new(None),
                face_clock: std::cell::Cell::new(None),
                face_outline: std::cell::RefCell::new(None),
                face_line: std::cell::Cell::new(None),
                legible: std::cell::Cell::new(0.0),
                see_through: std::cell::Cell::new(1.0),
                ink_ground: std::cell::Cell::new(None),
                ink_memo: std::cell::RefCell::new(InkMemo::default()),
                notch_grad: std::cell::Cell::new(None),
                notch_halo: std::cell::Cell::new(false),
                glass_behind: std::cell::Cell::new(None),
                glass_far: std::cell::Cell::new(None),
                glass_polarity: std::cell::Cell::new(None),
                halo_scale: std::cell::Cell::new(1.0),
                bottoms: std::cell::Cell::new(None),
                cat: std::cell::Cell::new(CatLook::default()),
                notif_time_cache: std::cell::Cell::new(None),
                pomo_time_cache: std::cell::Cell::new(None),
                last: None,
                backdrop: None,
                backdrop_bm: std::cell::RefCell::new(None),
                win_origin: (0, 0),
                glass_share: std::cell::Cell::new(0.0),
                plates_on: std::cell::Cell::new(false),
                dark_palette: std::cell::Cell::new(None),
                raised_next: std::cell::Cell::new(None),
                plated: std::cell::RefCell::new(Vec::new()),
                fade_glass: None,
                fade_px: Vec::new(),
                #[cfg(test)]
                text_log: std::cell::RefCell::new(Vec::new()),
                #[cfg(test)]
                plate_log: std::cell::RefCell::new(Vec::new()),
                #[cfg(debug_assertions)]
                check_saved: Vec::new(),
                live: false,
                mask: None,
                applied: None,
                live_opacity: 0.0,
                glass_mask_key: None,
                mask_stale: false,
                glass_drawn: None,
                mask_target: None,
                live_broken: None,
                grown: None,
                live_logged: false,
                last_upload: None,
            })
        }
    }

    /// The UI typeface the text formats are made in.
    pub fn ui_font(&self) -> UiFont {
        self.ui_font
    }

    /// Switches the UI typeface (Settings -> Tampilan -> Island -> Font).
    /// Rebuilds the text formats only when the font changed, and remembers it
    /// for the display tracking. The caller redraws (and re-measures anything
    /// it sized from a text width, such as the lyric notch).
    pub fn set_ui_font(&mut self, ui: UiFont) -> Result<()> {
        if ui == self.ui_font {
            return Ok(());
        }
        self.fonts = Fonts::new(&self.dwrite, ui)?;
        self.ui_font = ui;
        self.invalidate();
        // Widths measured in the old font.
        self.notif_time_cache.set(None);
        self.pomo_time_cache.set(None);
        Ok(())
    }

    /// The next frame redraws and presents the whole surface (what is on it
    /// can no longer be trusted: the target was rebuilt, the surface, the
    /// font or the halo changed, the window moved).
    pub fn invalidate(&mut self) {
        self.last = None;
    }

    /// The mascot's opacity from the next frame on (`mascot3d::fade`).
    pub fn set_mascot_alpha(&mut self, alpha: f32) {
        self.mascot_alpha = alpha;
    }

    /// Holds Kaca's backdrop (`None` drops it): the bitmap made from the old
    /// one goes, and the next frame is drawn in full.
    pub fn set_backdrop(&mut self, b: Option<Arc<Backdrop>>) {
        self.backdrop = b;
        *self.backdrop_bm.borrow_mut() = None;
        self.invalidate();
    }

    /// Renders one frame. `shape` is in logical pixels; `opacity` 0 clears
    /// every pixel so the window is fully invisible and click-through.
    /// Only what changed since the last presented frame is redrawn and
    /// presented when `ui::dirty` says the pixels would be the same.
    pub fn draw(
        &mut self,
        win: &IslandWindow,
        style: Style,
        shape: ShapeRect,
        frame: &Frame,
        opacity: f32,
    ) -> Result<()> {
        let opacity = opacity.clamp(0.0, 1.0);
        self.live = win.is_live();
        self.palette = frame.palette;
        let origin = win.origin();
        self.win_origin = (origin.x, origin.y);
        self.cat.set(frame.cat);
        self.scale = win.scale();
        self.regions = HitRegions::default();
        self.cli_caret.set(None);
        self.clip_caret.set(None);
        self.search_caret.set(None);
        self.ensure_surface(win.size())?;
        // Taken: it is only set again once this frame is on the screen, so a
        // failed frame leaves the next one a full redraw.
        let prev = self.last.take();
        let cur = self.signature(win.size(), win.origin(), style, shape, frame, opacity);
        let plan = dirty::plan(prev.as_ref(), &cur);
        let plan = self.paint_to_surface(style, shape, frame, opacity, plan)?;
        if self.present(win, opacity, plan)? {
            self.last = Some(cur);
        }
        #[cfg(debug_assertions)]
        if let Plan::Dirty(rect) = plan
            && dirty_check_on()
        {
            self.verify_dirty(style, shape, frame, opacity, rect);
        }
        Ok(())
    }

    /// The glass this frame draws, with the usable backdrop held: `None`
    /// off glass, at share 0, or in classic mode without a usable backdrop
    /// (then the island draws as Solid). Live mode needs none: the
    /// compositor blurs what is behind. Its share and tints are cut to 0..=1.
    fn glass_of(&self, frame: &Frame) -> Option<(GlassFrame, Option<&Backdrop>)> {
        let g = self.fade_glass.or(frame.glass)?;
        let usable = |b: &&Backdrop| {
            b.w > 0 && b.h > 0 && b.bgra.len() == b.w as usize * b.h as usize * 4
        };
        let b = self.backdrop.as_deref().filter(usable);
        let unit = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        let share = unit(g.share);
        (share > 0.0 && (self.live || b.is_some())).then_some((
            GlassFrame { share, tint: unit(g.tint), panel_tint: unit(g.panel_tint), ..g },
            b,
        ))
    }

    /// Drops the render target and everything made on it: Direct2D bitmaps
    /// belong to their target, so the caches go too (the next draw uploads
    /// again). The target is tied to the surface size and rebuilt with it.
    fn drop_target(&mut self) {
        self.target = None;
        self.art.clear();
        self.clip_thumbs.borrow_mut().clear();
        self.shelf_thumbs.borrow_mut().clear();
        *self.shelf_preview_bm.borrow_mut() = None;
        self.notif_logos.borrow_mut().clear();
        self.search_icons.borrow_mut().clear();
        self.arrange_icons.borrow_mut().clear();
        self.shot_thumb.borrow_mut().take();
        self.video_thumb.borrow_mut().take();
        self.backdrop_bm.borrow_mut().take();
        self.regions = HitRegions::default();
    }

    /// What this frame is, for `dirty::plan`.
    fn signature(
        &self,
        size: SIZE,
        origin: POINT,
        style: Style,
        shape: ShapeRect,
        frame: &Frame,
        opacity: f32,
    ) -> Drawn {
        let kind = ViewKind::of(frame.view);
        let t = &frame.transit;
        // What the renderer can see for itself: the panel, and any transition
        // that moves content past the shape.
        let force_full = frame.full_redraw
            || kind == ViewKind::Panel
            || t.reveal.is_some()
            || t.page_fade.is_some()
            || t.leaving.is_some()
            || t.content_alpha < 1.0
            || frame.page_slide != 0.0
            || frame.strip_motion.is_some()
            || frame.robot_fades;
        let bounds = dirty::painted_bounds(style, shape, kind, frame.eyes, self.halo)
            .map(|r| dirty::to_device(r, self.scale, dirty::margin_px(self.scale)));
        let glass = self.glass_of(frame);
        Drawn {
            size: (size.cx, size.cy),
            scale: self.scale,
            origin: (origin.x, origin.y),
            opacity,
            fill_alpha: frame.fill_alpha,
            peek_mix: frame.peek_mix,
            legibility: frame.legibility,
            palette: frame.palette,
            ui_font: self.ui_font,
            cat: frame.cat,
            notch_style: frame.notch_style,
            notch_tint: frame.notch_tint,
            // Live glass paints no snapshot, so a new one changes no pixel.
            glass_gen: match glass {
                Some((_, Some(b))) if !self.live => b.generation,
                _ => 0,
            },
            glass_share: glass.map_or(0.0, |(g, _)| g.share),
            style,
            halo: self.halo,
            force_full,
            play: frame.play.is_some(),
            bounds,
        }
    }

    /// Pushes the drawn surface to the layered window at `opacity`: all of it
    /// for `Plan::Full`, only the dirty rect for `Plan::Dirty` (the surface
    /// size has not changed then, which a dirty rect needs). Returns whether
    /// the frame may be remembered as presented: false after a failed dirty
    /// update, which falls back to the full one at once. Live mode presents
    /// through `present_live` instead.
    fn present(&mut self, win: &IslandWindow, opacity: f32, plan: Plan) -> Result<bool> {
        if self.live {
            return self.present_live(win, opacity, plan);
        }
        let surface = self
            .surface
            .as_ref()
            .expect("surface ensured by the caller");
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (opacity * 255.0).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let origin = win.origin();
        let source = POINT { x: 0, y: 0 };
        if let Plan::Dirty(rect) = plan {
            let dirty = RECT {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            };
            let info = UPDATELAYEREDWINDOWINFO {
                cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                hdcDst: HDC::default(),
                pptDst: &origin,
                psize: &surface.size,
                hdcSrc: surface.dc,
                pptSrc: &source,
                crKey: COLORREF(0),
                pblend: &blend,
                dwFlags: ULW_ALPHA,
                prcDirty: &dirty,
            };
            if unsafe { UpdateLayeredWindowIndirect(win.hwnd(), &info) }.as_bool() {
                return Ok(true);
            }
            // Falls back to the full update below; a call that always fails
            // would make the dirty rect quietly do nothing, so say it once.
            #[cfg(debug_assertions)]
            {
                static WARNED: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    eprintln!(
                        "vale: UpdateLayeredWindowIndirect failed ({}), presenting in full",
                        std::io::Error::last_os_error()
                    );
                }
            }
        }
        unsafe {
            UpdateLayeredWindow(
                win.hwnd(),
                None,
                Some(&origin),
                Some(&surface.size),
                Some(surface.dc),
                Some(&source),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }?;
        Ok(matches!(plan, Plan::Full))
    }

    /// Live: uploads what `plan` redrew to the composition surface at
    /// `opacity`, cuts the glass to this frame's island in the same commit,
    /// and fits the click region to the drawn pixels (`next_region`).
    /// Returns whether the frame may be remembered as presented: false while
    /// the composition tree is broken, so the next frame is drawn in full.
    fn present_live(&mut self, win: &IslandWindow, opacity: f32, plan: Plan) -> Result<bool> {
        let size = self.surface.as_ref().expect("surface ensured by the caller").size;
        let (w, h) = (size.cx.max(0) as u32, size.cy.max(0) as u32);
        // A broken tree waiting out `LIVE_RETRY` shows nothing, so the mask
        // is not even filled; the app's retry timer draws again after it.
        if self.live_waiting(Instant::now()) {
            self.live_down(win, (w, h));
            return Ok(false);
        }
        let glass = self.glass_mask_step()?;
        let surface = self.surface.as_ref().expect("surface ensured by the caller");
        // SAFETY: the DIB holds `w * h` BGRA pixels and lives as long as
        // `surface`, which nothing below replaces; only this thread writes
        // it, and not while the slice is read.
        let bgra = unsafe {
            std::slice::from_raw_parts(surface.bits as *const u8, w as usize * h as usize * 4)
        };
        let dirty = match plan {
            Plan::Dirty(r) => Some((r.left, r.top, r.right, r.bottom)),
            Plan::Full => None,
        };
        let rect = upload_rect(dirty, size.cx, size.cy);
        self.last_upload = Some((rect, matches!(glass, GlassMask::Show(_))));
        if !self.show_live(win, bgra, size, rect, opacity, &glass) {
            self.live_down(win, (w, h));
            return Ok(false);
        }
        self.glass_mask_sent();
        // The drawn pixels: only the uploaded rows changed on a dirty frame.
        let prev = self.mask.take();
        let prev_grown = self.grown.take();
        let this = frame_mask(prev.as_ref(), bgra, (w, h), plan, rect);
        let this_grown = this.grown();
        let next = next_region(prev_grown.as_ref(), &this_grown, opacity);
        self.mask = Some(this);
        self.grown = Some(this_grown);
        self.live_opacity = opacity;
        self.apply_region(win, next);
        Ok(true)
    }

    /// A broken composition tree still waits out `LIVE_RETRY` at `now`.
    fn live_waiting(&self, now: Instant) -> bool {
        self.live_broken
            .is_some_and(|at| now.duration_since(at) < LIVE_RETRY)
    }

    /// Live: the composition tree is broken, so nothing shows; the app arms
    /// its retry timer and keeps the frame from counting as drawn.
    pub fn live_pending(&self) -> bool {
        self.live && self.live_broken.is_some()
    }

    /// A live frame did not reach the window. Whatever the window shows now,
    /// the next sending puts the glass mask right; with the tree broken the
    /// island is invisible, so it takes no clicks either (the window region
    /// needs no composition tree).
    fn live_down(&mut self, win: &IslandWindow, (w, h): (u32, u32)) {
        self.mask_stale = true;
        if self.live_broken.is_some() {
            self.apply_region(win, Mask::empty(w, h));
        }
    }

    /// The glass mask step's change reached the window: it now matches this
    /// frame's island (or is hidden).
    fn glass_mask_sent(&mut self) {
        self.glass_mask_key = self.glass_drawn.take().map(|(key, _)| key);
        self.mask_stale = false;
    }

    /// What this frame does to the glass mask: drawn again when the island
    /// it is cut to changed (or a failure left it unsure), hidden once when
    /// the glass goes.
    fn glass_mask_step(&mut self) -> Result<GlassMask> {
        let Some((key, island)) = self.glass_drawn.clone() else {
            let shown = self.glass_mask_key.is_some() || self.mask_stale;
            return Ok(if shown { GlassMask::Hide } else { GlassMask::Same });
        };
        if !self.mask_stale && key.matches(self.glass_mask_key) {
            return Ok(GlassMask::Same);
        }
        self.glass_mask_px(&island, key.size).map(GlassMask::Show)
    }

    /// Sends the frame and the glass mask to `Live`. Any failure other than
    /// a lost device (which `Live` mends itself) drops the composition tree
    /// and builds it again on the same window, then sends again: the new
    /// surface takes the whole frame. A tree that cannot be rebuilt is tried
    /// again on a later frame, at most once per `LIVE_RETRY`. True when the
    /// frame is on the window.
    fn show_live(
        &mut self,
        win: &IslandWindow,
        bgra: &[u8],
        size: SIZE,
        rect: (i32, i32, i32, i32),
        opacity: f32,
        glass: &GlassMask,
    ) -> bool {
        let Some(mut live) = win.live() else {
            return false;
        };
        let now = Instant::now();
        let send = |live: &mut super::live::Live| -> Result<()> {
            live.present(bgra, size, rect, opacity)?;
            match glass {
                GlassMask::Same => Ok(()),
                GlassMask::Show(mask) => live.set_mask(Some(mask)),
                GlassMask::Hide => live.set_mask(None),
            }
        };
        let sent = match self.live_broken {
            Some(_) => live.rebuild(win.hwnd()).and_then(|()| send(&mut live)),
            None => send(&mut live).or_else(|error| {
                self.log_live(&error);
                live.rebuild(win.hwnd()).and_then(|()| send(&mut live))
            }),
        };
        match sent {
            Ok(()) => {
                self.live_broken = None;
                self.live_logged = false;
                true
            }
            Err(error) => {
                self.log_live(&error);
                self.live_broken = Some(now);
                false
            }
        }
    }

    /// Logs the first live presenting failure of a run only: a broken tree
    /// retried every second would fill the log.
    fn log_live(&mut self, error: &windows::core::Error) {
        if !std::mem::replace(&mut self.live_logged, true) {
            eprintln!("vale: live present failed, rebuilding: {error}");
        }
    }

    /// Puts `next` on the window as its click region, unless it is there.
    fn apply_region(&mut self, win: &IslandWindow, next: Mask) {
        if self.applied.as_ref() == Some(&next) {
            return;
        }
        // A region that failed to apply is tried again by the next frame.
        self.applied = win.set_region(Some(&next.rects())).then_some(next);
    }

    /// The click region once nothing moves: this frame's own, alone. None
    /// while the tree is broken, which keeps the region empty.
    fn settled(&self) -> Option<Mask> {
        if self.live_broken.is_some() {
            return None;
        }
        self.grown.as_ref().map(|g| next_region(None, g, self.live_opacity))
    }

    /// Live: the region on the window is wider than the frame's own (the
    /// last frame of a shrink keeps the one before it), so `settle_region`
    /// should run soon.
    pub fn region_settle_due(&self) -> bool {
        self.settled().is_some_and(|s| self.applied.as_ref() != Some(&s))
    }

    /// Live: narrows the click region to the frame on the window alone
    /// (nothing at opacity 0); the app runs it a moment after the last frame.
    pub fn settle_region(&mut self, win: &IslandWindow) {
        if let Some(next) = self.settled() {
            self.apply_region(win, next);
        }
    }

    /// The glass mask for `island` on a window of `size`: the geometry filled
    /// white, anti-aliased like the glass painted through it, as packed
    /// premultiplied BGRA rows.
    fn glass_mask_px(&mut self, island: &ID2D1Geometry, size: SIZE) -> Result<Vec<u8>> {
        if !self.mask_target.as_ref().is_some_and(|t| t.size == size) {
            self.mask_target = None;
            let (bitmap, rt) = self.wic_target(size)?;
            let brush = unsafe { rt.CreateSolidColorBrush(&color(0xFFFFFF, 1.0), None) }?;
            self.mask_target = Some(MaskTarget { rt, bitmap, size, brush });
        }
        let t = self.mask_target.as_ref().expect("mask target ensured above");
        let drawn = unsafe {
            t.rt.SetDpi(96.0 * self.scale, 96.0 * self.scale);
            t.rt.BeginDraw();
            t.rt.Clear(Some(&color(0, 0.0)));
            t.rt.FillGeometry(island, &t.brush, None);
            t.rt.EndDraw(None, None)
        };
        if let Err(error) = drawn {
            // A lost target is made again by the next frame.
            self.mask_target = None;
            return Err(error);
        }
        read_bitmap(&t.bitmap, size)
    }

    /// `--demo-robot`'s sheet (studio-robot.html page 2): the ten faces at
    /// 48 px with their names, then a blink, the notch sizes (48, 32, 26,
    /// 20 px) and three faces at 26 px, on a dark card filling the window.
    #[cfg(debug_assertions)]
    pub fn draw_robot_sheet(
        &mut self,
        win: &IslandWindow,
        palette: Palette,
        kind: SheetKind,
        look: CatLook,
    ) -> Result<()> {
        self.palette = palette;
        self.scale = win.scale();
        self.live = win.is_live();
        // No island, so no glass: a live window hides it.
        self.glass_drawn = None;
        self.regions = HitRegions::default();
        self.invalidate();
        self.ensure_surface(win.size())?;
        let size = self.surface.as_ref().expect("surface ensured above").size;
        self.ensure_target(size)?;
        let target = self.target.as_ref().expect("target ensured above");
        unsafe {
            target.rt.SetDpi(96.0 * self.scale, 96.0 * self.scale);
            target.rt.BeginDraw();
            target.rt.Clear(Some(&color(0, 0.0)));
        }
        self.cat.set(look);
        match kind {
            SheetKind::Faces => self.paint_robot_sheet(),
            SheetKind::Colors(surface) => self.paint_colors_sheet(surface, look),
            SheetKind::AllColors(surface) => self.paint_all_colors_sheet(surface, look),
            SheetKind::Accessories => self.paint_accessories_sheet(look),
            SheetKind::Extras => self.paint_extras_sheet(look),
        }
        let target = self.target.as_ref().expect("target ensured above");
        unsafe { target.rt.EndDraw(None, None) }?;
        self.copy_to_surface(Plan::Full)?;
        self.present(win, 1.0, Plan::Full).map(|_| ())
    }

    /// `maskot-warna`: every coat of the four mascots, eight to a row, each
    /// on the surface `chosen` gives it, with three faces.
    #[cfg(debug_assertions)]
    fn paint_all_colors_sheet(&self, chosen: crate::theme::Surface, base: CatLook) {
        use super::robot::Expr;
        use crate::theme::{Coat, Mascot};
        let card = Rect {
            x: 20.0,
            y: 8.0,
            w: 580.0,
            h: 440.0,
        };
        self.set_color(self.palette.surface, 1.0);
        self.fill_round(card, radius::PANEL);
        let coats: Vec<Coat> = Mascot::ALL.iter().copied().flat_map(Coat::all_of).collect();
        let per_row = coats.len().div_ceil(2);
        let col = (card.w - 24.0) / per_row as f32;
        let row_h = (card.h - 24.0) / 2.0;
        let faces = [Expr::Idle, Expr::Happy, Expr::Sleep];
        for (i, coat) in coats.iter().copied().enumerate() {
            let (row, c) = (i / per_row, i % per_row);
            let surface = chosen.resolve(coat, true);
            let pal = theme::island(Accent::default(), surface);
            let cell = Rect {
                x: card.x + 12.0 + c as f32 * col + 3.0,
                y: card.y + 12.0 + row as f32 * row_h + 3.0,
                w: col - 6.0,
                h: row_h - 6.0,
            };
            self.set_color(pal.surface, 1.0);
            self.fill_round(cell, radius::NOTICE / 1.5);
            self.cat.set(coat_look(coat, base));
            for (r, expr) in faces.into_iter().enumerate() {
                let size = 44.0;
                let area = Rect {
                    x: cell.x + (cell.w - size) / 2.0,
                    y: cell.y + 8.0 + r as f32 * 52.0,
                    w: size,
                    h: size,
                };
                self.paint_robot(
                    area,
                    RobotFrame {
                        expr,
                        pose: Pose::default(),
                    },
                );
            }
            let label = Rect {
                y: cell.bottom() - 20.0,
                h: 16.0,
                ..cell
            };
            self.text_colored(
                coat_name(coat),
                &self.fonts.small_center,
                label,
                pal.secondary,
                1.0,
            );
        }
        self.cat.set(base);
    }

    /// `maskot-ekstra`: the falk at the top of its hop, the octopus flushed,
    /// the octopus asleep (coiled), the falk and the octopus waving at the
    /// top of the swing, the corgi's ear flap at its widest and the corgi
    /// waving, in the chosen coats on the demo's palette, four to a row.
    #[cfg(debug_assertions)]
    fn paint_extras_sheet(&self, base: CatLook) {
        use super::robot::{Expr, FLAP_DEG, HOP_PX};
        use crate::theme::Mascot;
        let card = Rect {
            x: 20.0,
            y: 8.0,
            w: 580.0,
            h: 440.0,
        };
        let pal = self.palette;
        self.set_color(pal.surface, 1.0);
        self.fill_round(card, radius::PANEL);
        let wave = Pose {
            waving: true,
            wave: 1.0,
            ..Pose::default()
        };
        let cells: [(Mascot, Expr, Pose, &str); 7] = [
            (
                Mascot::Falk,
                Expr::Happy,
                Pose {
                    hop_px: HOP_PX,
                    ..Pose::default()
                },
                "falk hop",
            ),
            (
                Mascot::Octopus,
                Expr::Happy,
                Pose {
                    flush: 1.0,
                    ..Pose::default()
                },
                "octopus flush",
            ),
            (Mascot::Octopus, Expr::Sleep, Pose::default(), "octopus sleep"),
            (Mascot::Falk, Expr::Wave, wave, "falk wave"),
            (Mascot::Octopus, Expr::Wave, wave, "octopus wave"),
            (
                Mascot::Corgi,
                Expr::Happy,
                Pose {
                    ear_flap: FLAP_DEG,
                    ..Pose::default()
                },
                "corgi ear flap",
            ),
            (Mascot::Corgi, Expr::Wave, wave, "corgi wave"),
        ];
        let col = (card.w - 24.0) / 4.0;
        let row_h = (card.h - 24.0) / 2.0;
        for (i, (mascot, expr, pose, label)) in cells.into_iter().enumerate() {
            let (row, c) = (i / 4, i % 4);
            let cell = Rect {
                x: card.x + 12.0 + c as f32 * col + 4.0,
                y: card.y + 12.0 + row as f32 * row_h + 4.0,
                w: col - 8.0,
                h: row_h - 8.0,
            };
            self.set_color(pal.raised, 1.0);
            self.fill_round(cell, radius::NOTICE / 1.5);
            self.cat.set(CatLook { mascot, ..base });
            let size = 96.0;
            let area = Rect {
                x: cell.x + (cell.w - size) / 2.0,
                y: cell.y + 20.0,
                w: size,
                h: size,
            };
            self.paint_robot(area, RobotFrame { expr, pose });
            let text = Rect {
                y: cell.bottom() - 28.0,
                h: 18.0,
                ..cell
            };
            self.text_colored(label, &self.fonts.small_center, text, pal.secondary, 1.0);
        }
        self.cat.set(base);
    }

    /// `bata-colors`: the chosen mascot's own coats, each on the surface
    /// `chosen` gives it (`Auto`: the one the coat asks for; any other
    /// surface: that one for every coat), as the faces of the idle island and
    /// at the notch's 26 px.
    #[cfg(debug_assertions)]
    fn paint_colors_sheet(&self, chosen: crate::theme::Surface, base: CatLook) {
        use super::geometry::ROBOT_COMPACT;
        use super::robot::Expr;
        let card = Rect {
            x: 20.0,
            y: 8.0,
            w: 580.0,
            h: 440.0,
        };
        self.set_color(self.palette.surface, 1.0);
        self.fill_round(card, radius::PANEL);
        let coats = crate::theme::Coat::all_of(base.mascot);
        let col = (card.w - 40.0) / coats.len() as f32;
        let faces = [Expr::Idle, Expr::Happy, Expr::Sleep, Expr::Alert];
        for (c, coat) in coats.iter().copied().enumerate() {
            let surface = chosen.resolve(coat, true);
            let pal = theme::island(Accent::default(), surface);
            let look = coat_look(coat, base);
            let cell = Rect {
                x: card.x + 20.0 + c as f32 * col + 4.0,
                y: card.y + 16.0,
                w: col - 8.0,
                h: card.h - 32.0,
            };
            self.set_color(pal.surface, 1.0);
            self.fill_round(cell, radius::NOTICE / 1.5);
            self.cat.set(look);
            for (row, expr) in faces.into_iter().enumerate() {
                let size = 64.0;
                let area = Rect {
                    x: cell.x + (cell.w - size) / 2.0,
                    y: cell.y + 12.0 + row as f32 * 84.0,
                    w: size,
                    h: size,
                };
                self.paint_robot(
                    area,
                    RobotFrame {
                        expr,
                        pose: Pose::default(),
                    },
                );
            }
            // The notch's own size, idle and blinking.
            for (i, blink) in [false, true].into_iter().enumerate() {
                let area = Rect {
                    x: cell.x + cell.w / 2.0 - 34.0 + i as f32 * 42.0,
                    y: cell.y + 12.0 + 4.0 * 84.0 + 4.0,
                    w: ROBOT_COMPACT,
                    h: ROBOT_COMPACT,
                };
                let pose = Pose {
                    blink,
                    ..Pose::default()
                };
                self.paint_robot(
                    area,
                    RobotFrame {
                        expr: Expr::Idle,
                        pose,
                    },
                );
            }
            let label = Rect {
                y: cell.bottom() - 28.0,
                h: 18.0,
                ..cell
            };
            let name = format!("{} / {}", coat_name(coat), surface.name());
            self.text_colored(&name, &self.fonts.small_center, label, pal.secondary, 1.0);
        }
        self.cat.set(base);
    }

    /// `bata-accessories`: every accessory, eleven columns, on the chosen
    /// mascot (`DI_MASCOT`) in its coat (`DI_CAT_COLOR`), on the demo's palette (`self.palette`: `DI_SURFACE`,
    /// `DI_ACCENT`, `Auto` following the coat), the idle, sad (ears turned),
    /// alert (ears up) and sleeping faces, and at the notch's 26 px.
    #[cfg(debug_assertions)]
    fn paint_accessories_sheet(&self, base: CatLook) {
        use super::geometry::ROBOT_COMPACT;
        use super::robot::Expr;
        use crate::theme::CatAccessory;
        let card = Rect {
            x: 20.0,
            y: 8.0,
            w: 580.0,
            h: 440.0,
        };
        let pal = self.palette;
        self.set_color(pal.surface, 1.0);
        self.fill_round(card, radius::PANEL);
        let faces = [Expr::Idle, Expr::Sad, Expr::Alert, Expr::Sleep, Expr::Happy];
        let columns = accessory_sheet_columns(card, CatAccessory::ALL.len());
        for (accessory, (cell, size)) in CatAccessory::ALL.iter().copied().zip(columns) {
            self.set_color(pal.raised, 1.0);
            self.fill_round(cell, radius::NOTICE / 1.5);
            self.cat.set(CatLook { accessory, ..base });
            for (row, expr) in faces.into_iter().enumerate() {
                let area = Rect {
                    x: cell.x + (cell.w - size) / 2.0,
                    y: cell.y + 10.0 + row as f32 * 66.0,
                    w: size,
                    h: size,
                };
                self.paint_robot(
                    area,
                    RobotFrame {
                        expr,
                        pose: Pose::default(),
                    },
                );
            }
            let area = Rect {
                x: cell.x + (cell.w - ROBOT_COMPACT) / 2.0,
                y: cell.y + 10.0 + 5.0 * 66.0 + 6.0,
                w: ROBOT_COMPACT,
                h: ROBOT_COMPACT,
            };
            self.paint_robot(
                area,
                RobotFrame {
                    expr: Expr::Idle,
                    pose: Pose::default(),
                },
            );
            let label = Rect {
                y: cell.bottom() - 26.0,
                h: 18.0,
                ..cell
            };
            self.text_colored(
                accessory.name(),
                &self.fonts.small_center,
                label,
                pal.secondary,
                1.0,
            );
        }
    }

    #[cfg(debug_assertions)]
    fn paint_robot_sheet(&self) {
        use super::geometry::ROBOT_COMPACT;
        use super::robot::Expr;
        let card = Rect {
            x: 20.0,
            y: 8.0,
            w: 580.0,
            h: 440.0,
        };
        self.set_color(self.palette.surface, 1.0);
        self.fill_round(card, radius::PANEL);
        let title = Rect {
            x: card.x + 24.0,
            y: card.y + 14.0,
            w: 300.0,
            h: 28.0,
        };
        let lang = i18n::lang();
        let name = i18n::text(lang, i18n::Key::SourceVale);
        self.text(name, &self.fonts.heading, title, 1.0);
        let pose = Pose::default();
        // Seven to a row: the fourteen faces fit the two rows the sizes row
        // leaves room for.
        let col = (card.w - 40.0) / 7.0;
        for (i, expr) in Expr::ALL.into_iter().enumerate() {
            let (row, c) = (i / 7, i % 7);
            let x = card.x + 20.0 + c as f32 * col;
            let y = card.y + 56.0 + row as f32 * 118.0;
            let cell = Rect {
                x: x + 4.0,
                y,
                w: col - 8.0,
                h: 108.0,
            };
            self.set_color(self.palette.raised, 1.0);
            self.fill_round(cell, radius::NOTICE / 1.5);
            let size = 56.0;
            // The typing cat sits at the cell's right: its laptop reaches
            // about 24 px left of the cat's square, so it needs that room
            // and must not touch the neighbour.
            let x = if expr == Expr::Typing {
                cell.x + cell.w - size - 1.0
            } else {
                cell.x + (cell.w - size) / 2.0
            };
            let area = Rect {
                x,
                y: cell.y + 14.0,
                w: size,
                h: size,
            };
            self.paint_robot(area, RobotFrame { expr, pose });
            let label = Rect {
                y: cell.y + 80.0,
                h: 18.0,
                ..cell
            };
            let name = i18n::text(lang, expr.key());
            self.text(name, &self.fonts.small_center, label, 1.0);
        }
        // Sizes: a blink, 48 → 20 px, then three faces at the notch's 26 px.
        let base = card.y + 56.0 + 2.0 * 118.0 + 70.0;
        let face = |expr: Expr| i18n::text(lang, expr.key());
        let blinking = i18n::text(lang, i18n::Key::ExprBlink);
        let items: [(Expr, bool, f32, &str); 8] = [
            (Expr::Idle, true, 48.0, blinking),
            (Expr::Idle, false, 48.0, "48 px"),
            (Expr::Idle, false, 32.0, "32 px"),
            (Expr::Idle, false, ROBOT_COMPACT, "26 px"),
            (Expr::Idle, false, 20.0, "20 px"),
            (Expr::Happy, false, ROBOT_COMPACT, face(Expr::Happy)),
            (Expr::Alert, false, ROBOT_COMPACT, face(Expr::Alert)),
            (Expr::Sleep, false, ROBOT_COMPACT, face(Expr::Sleep)),
        ];
        let step = (card.w - 40.0) / items.len() as f32;
        for (i, (expr, blink, size, label)) in items.into_iter().enumerate() {
            let cx = card.x + 20.0 + step * (i as f32 + 0.5);
            let area = Rect {
                x: cx - size / 2.0,
                y: base - size,
                w: size,
                h: size,
            };
            let pose = Pose {
                blink,
                ..Pose::default()
            };
            self.paint_robot(area, RobotFrame { expr, pose });
            let text = Rect {
                x: cx - step / 2.0,
                y: base + 8.0,
                w: step,
                h: 16.0,
            };
            self.text_colored(
                label,
                &self.fonts.small_center,
                text,
                self.palette.secondary,
                1.0,
            );
        }
    }

    /// The drag margin shows from the next frame on.
    pub fn set_halo(&mut self, on: bool) {
        if on != self.halo {
            self.invalidate();
        }
        self.halo = on;
    }

    /// The island the last frame drew, in client physical pixels: (left,
    /// top, right, bottom).
    pub fn island_px(&self) -> Option<(f32, f32, f32, f32)> {
        let (_, s) = self.regions.shape?;
        let k = self.scale;
        Some((s.x * k, s.y * k, (s.x + s.w) * k, (s.y + s.h) * k))
    }

    /// The dock's hover zone on the last panel frame, `None` on a page
    /// without dots.
    pub fn dock_zone(&self) -> Option<&DockZone> {
        self.regions.dock.as_ref()
    }

    /// A client point in physical pixels, in dip (the layouts' unit).
    pub fn to_dip(&self, x: f32, y: f32) -> (f32, f32) {
        (x / self.scale, y / self.scale)
    }

    /// Maps a client point in physical pixels to what the last frame drew there.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<Hit> {
        self.regions.hit(x / self.scale, y / self.scale)
    }

    /// Where the last frame put the panel region of `hit`, dip from the
    /// window's top-left; `None` when it drew none.
    pub fn region_of(&self, hit: &Hit) -> Option<Rect> {
        self.regions.regions.iter().find(|r| r.hit == *hit).map(|r| r.rect)
    }

    /// Whether a client point in physical pixels is on `hit`'s first region
    /// (`region_of`), not on another region the same hit has.
    pub fn on_first_region(&self, hit: &Hit, x: f32, y: f32) -> bool {
        self.region_of(hit)
            .is_some_and(|r| r.contains(x / self.scale, y / self.scale))
    }

    /// What a client point in physical pixels is over: a drawn island pixel
    /// (shoulders and anti-aliased edge included), only the drag margin, or
    /// nothing.
    pub fn under(&self, x: f32, y: f32) -> Under {
        self.regions.under(x / self.scale, y / self.scale)
    }

    /// Whether the wheel at this client point (physical pixels) scrolls the
    /// CLI output rather than the pages.
    pub fn over_cli_output(&self, x: f32, y: f32) -> bool {
        self.regions.over_cli_output(x / self.scale, y / self.scale)
    }

    /// The level a press at client x `x` (physical pixels) gives Mixer row
    /// `row`'s slider; `None` when the page shows no such slider.
    pub fn mixer_level_at(&self, row: usize, x: f32) -> Option<f32> {
        let track = self.regions.mixer_tracks.get(row)?;
        Some(crate::audio::slider_level(track.x, track.w, x / self.scale))
    }

    /// The lines that fit the cleaner's Mole log when this client point
    /// (physical pixels) is over it, where the wheel scrolls it; `None`
    /// elsewhere.
    pub fn over_mole_log(&self, x: f32, y: f32) -> Option<usize> {
        let area = self.regions.mole_log?;
        area.contains(x / self.scale, y / self.scale)
            .then(|| crate::ui::panel_layout::mole_log_rows(area))
    }

    /// Whether this client point (physical pixels) is on the Music page's
    /// cover, where the wheel turns the volume.
    pub fn over_media_art(&self, x: f32, y: f32) -> bool {
        self.regions
            .media_art
            .is_some_and(|r| r.contains(x / self.scale, y / self.scale))
    }

    /// Whether this client point (physical pixels) is over the list of the
    /// Perangkat, Susun or Notes page, where the wheel scrolls it while it
    /// overflows.
    pub fn over_devices_list(&self, x: f32, y: f32) -> bool {
        self.regions
            .devices_list
            .is_some_and(|r| r.contains(x / self.scale, y / self.scale))
    }

    /// Whether the wheel at this client point (physical pixels) scrolls the
    /// Clipboard cards rather than the pages.
    pub fn over_clip_list(&self, x: f32, y: f32) -> bool {
        self.regions
            .clip_list
            .is_some_and(|r| r.contains(x / self.scale, y / self.scale))
    }

    /// Whether this client point (physical pixels) is over the Clipboard
    /// preview's body (the picture or the text), where the wheel never turns
    /// the page.
    pub fn over_clip_preview(&self, x: f32, y: f32) -> bool {
        self.regions
            .clip_preview
            .is_some_and(|r| r.contains(x / self.scale, y / self.scale))
    }

    /// `(rows, total)` of the text preview the last settled frame drew; `None`
    /// for a picture preview or any other view.
    pub fn clip_preview_span(&self) -> Option<(usize, usize)> {
        self.regions.clip_preview_span
    }

    /// Frees the preview's big bitmap and wrapped lines.
    pub fn drop_clip_preview(&self) {
        *self.shelf_preview_bm.borrow_mut() = None;
        *self.clip_preview_lines.borrow_mut() = None;
    }

    /// Whether the wheel at this client point (physical pixels) scrolls the
    /// Notifikasi rows rather than the pages.
    pub fn over_notif_list(&self, x: f32, y: f32) -> bool {
        self.regions
            .notif_list
            .is_some_and(|r| r.contains(x / self.scale, y / self.scale))
    }

    /// The Clipboard search caret the last frame drew, in client physical pixels.
    pub fn clip_caret(&self) -> Option<RECT> {
        self.caret_px(self.clip_caret.get()?)
    }

    /// The quick search caret the last frame drew, in client physical pixels.
    pub fn search_caret(&self) -> Option<RECT> {
        self.caret_px(self.search_caret.get()?)
    }

    /// The CLI caret the last frame drew, in client physical pixels.
    pub fn cli_caret(&self) -> Option<RECT> {
        self.caret_px(self.cli_caret.get()?)
    }

    fn caret_px(&self, r: Rect) -> Option<RECT> {
        let px = |v: f32| (v * self.scale).round() as i32;
        Some(RECT {
            left: px(r.x),
            top: px(r.y),
            right: px(r.right()),
            bottom: px(r.bottom()),
        })
    }

    fn ensure_surface(&mut self, size: SIZE) -> Result<()> {
        if self.surface.as_ref().is_some_and(|s| s.size == size) {
            return Ok(());
        }
        self.surface = None;
        // The new surface is empty, and the target (and every bitmap made on
        // it) was sized for the old one; so was the live drawn-pixel mask.
        self.drop_target();
        self.invalidate();
        self.mask = None;
        self.grown = None;
        self.surface = Some(Self::make_surface(size)?);
        Ok(())
    }

    /// A 32-bpp top-down DIB of `size` in a memory DC.
    fn make_surface(size: SIZE) -> Result<Surface> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                // Negative height: top-down rows.
                biHeight: -size.cy,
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
            let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                Ok(bitmap) => bitmap,
                Err(error) => {
                    let _ = DeleteDC(dc);
                    return Err(error);
                }
            };
            let previous = SelectObject(dc, bitmap.into());
            Ok(Surface {
                dc,
                bitmap,
                previous,
                size,
                bits,
            })
        }
    }

    /// The render target for a surface of `size`, made once per size: a
    /// software target on a WIC bitmap of that size. (A DC render target
    /// would copy the whole bound DC rect in and out of its buffer on every
    /// frame, whatever clip is pushed.)
    fn ensure_target(&mut self, size: SIZE) -> Result<()> {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return Ok(());
        }
        if self.target.is_some() {
            self.drop_target();
        }
        let (bitmap, rt) = self.wic_target(size)?;
        unsafe {
            // Layered windows cannot use ClearType: it has no alpha channel.
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = rt.CreateSolidColorBrush(&color(self.palette.text, 1.0), None)?;
            let layer = rt.CreateLayer(None)?;
            let layer2 = rt.CreateLayer(None)?;
            let fade = rt.CreateLayer(None)?;
            let clip = rt.CreateLayer(None)?;
            self.target = Some(Target {
                rt,
                bitmap,
                size,
                brush,
                layer,
                layer2,
                fade,
                clip,
                gradient: std::cell::RefCell::new(None),
            });
        }
        Ok(())
    }

    /// A software render target on a new 32 bpp premultiplied BGRA WIC
    /// bitmap of `size`. Software rendering: the canvas is tiny and GDI-bound
    /// anyway, and it keeps GPU drivers out of the idle working set.
    fn wic_target(&self, size: SIZE) -> Result<(IWICBitmap, ID2D1RenderTarget)> {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            ..Default::default()
        };
        unsafe {
            let bitmap = self.wic.CreateBitmap(
                size.cx as u32,
                size.cy as u32,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )?;
            let rt = self.d2d.CreateWicBitmapRenderTarget(&bitmap, &props)?;
            Ok((bitmap, rt))
        }
    }

    /// Paints the frame and puts the rows `plan` redrew on the DIB the window
    /// is updated from. Returns the plan carried out: a rebuilt target or a
    /// polarity crossfade (`Frame::glass_fade`) redraws all of it. A failure
    /// leaves `last` empty, so the next frame is drawn in full.
    fn paint_to_surface(
        &mut self,
        style: Style,
        shape: ShapeRect,
        frame: &Frame,
        opacity: f32,
        plan: Plan,
    ) -> Result<Plan> {
        if let Some((old, t)) = frame.glass_fade.filter(|&(_, t)| t < 1.0) {
            return self.paint_fade(style, shape, frame, opacity, old, t, plan);
        }
        let plan = self.paint_mended(style, shape, frame, opacity, plan)?;
        self.copy_to_surface(plan)?;
        Ok(plan)
    }

    /// `paint`, with a lost target rebuilt once and the frame drawn on it in
    /// full; a second failure is reported. Returns the plan painted.
    fn paint_mended(
        &mut self,
        style: Style,
        shape: ShapeRect,
        frame: &Frame,
        opacity: f32,
        plan: Plan,
    ) -> Result<Plan> {
        match self.paint(style, shape, frame, opacity, plan) {
            Err(error) if error.code() == D2DERR_RECREATE_TARGET => {
                self.drop_target();
                self.paint(style, shape, frame, opacity, Plan::Full)?;
                Ok(Plan::Full)
            }
            painted => painted.map(|()| plan),
        }
    }

    /// A polarity crossfade at `t` (below 1): the island is painted with the
    /// `old` glass and those pixels kept, painted again with the frame's own
    /// glass, and the two are blended by `t` onto the DIB. Premultiplied
    /// pixels blend byte by byte. Each paint starts afresh (`paint_island`
    /// resets what glass leaves on the renderer), and the hit regions and
    /// carets are the second paint's. The shape is the same for both, so the
    /// live region and glass mask come out as for a plain frame. Both paints
    /// keep to `plan`: the glass and the ink change only inside the island,
    /// and outside a dirty rect both keep the same old pixels, which blend
    /// to themselves. A closed notch then repaints and uploads its own rect,
    /// not the whole surface, for each of the fade's frames.
    #[allow(clippy::too_many_arguments)]
    fn paint_fade(
        &mut self,
        style: Style,
        shape: ShapeRect,
        frame: &Frame,
        opacity: f32,
        old: GlassFrame,
        t: f32,
        plan: Plan,
    ) -> Result<Plan> {
        let size = self.surface.as_ref().expect("surface ensured by draw").size;
        let row = size.cx.max(0) as usize * 4;
        let rows = size.cy.max(0) as usize;
        if row == 0 || rows == 0 {
            let plan = self.paint_mended(style, shape, frame, opacity, Plan::Full)?;
            self.copy_to_surface(plan)?;
            return Ok(Plan::Full);
        }
        self.fade_glass = Some(old);
        let painted = self.paint_mended(style, shape, frame, opacity, plan);
        self.fade_glass = None;
        // A target rebuilt by the first paint holds only what it painted.
        let plan = painted?;
        // Only the rect the paints redrew is kept and blended.
        let area = match plan {
            Plan::Dirty(rect) => dirty::clamp(rect, (size.cx, size.cy)),
            Plan::Full => dirty::RectI { left: 0, top: 0, right: size.cx, bottom: size.cy },
        };
        let (x0, x1) = (area.left.max(0) as usize * 4, area.right.max(0) as usize * 4);
        let ys = area.top.max(0) as usize..area.bottom.max(0) as usize;
        let mut old_px = std::mem::take(&mut self.fade_px);
        old_px.resize(row * rows, 0);
        let kept = self.lock_rows(size, WICBitmapLockRead, |src, stride| {
            for y in ys.clone() {
                old_px[y * row + x0..y * row + x1].copy_from_slice(&src[y * stride + x0..y * stride + x1]);
            }
        });
        // What the first paint noted is not this frame's.
        self.regions = HitRegions::default();
        self.cli_caret.set(None);
        self.clip_caret.set(None);
        self.search_caret.set(None);
        let mut shown = plan;
        let blended = kept
            .and_then(|()| self.paint_mended(style, shape, frame, opacity, plan))
            .and_then(|painted| {
                if painted != plan {
                    // Rebuilt by the second paint: the old pixels are not
                    // this target's, so the new frame shows whole.
                    shown = painted;
                    return self.copy_to_surface(painted);
                }
                self.blend_to_surface(&old_px, t, area)
            });
        self.fade_px = old_px;
        blended.map(|()| shown)
    }

    /// Blends `old` (rows packed, the whole surface) toward what the target
    /// holds now by `t`, onto the DIB, inside `area` only.
    fn blend_to_surface(&self, old: &[u8], t: f32, area: dirty::RectI) -> Result<()> {
        let surface = self.surface.as_ref().expect("surface ensured by draw");
        let size = surface.size;
        let row = size.cx.max(0) as usize * 4;
        let rows = size.cy.max(0) as usize;
        unsafe {
            // As in `copy_to_surface`: no batched GDI call may still be
            // pending on the DIB.
            let _ = GdiFlush();
        }
        // SAFETY: the DIB holds `size.cx * size.cy` BGRA pixels and lives as
        // long as `surface`; nothing else reads or writes it meanwhile.
        let dst = unsafe { std::slice::from_raw_parts_mut(surface.bits as *mut u8, row * rows) };
        let (x0, x1) = (area.left.max(0) as usize * 4, area.right.max(0) as usize * 4);
        self.lock_rows(size, WICBitmapLockRead, |src, stride| {
            for y in area.top.max(0) as usize..area.bottom.max(0) as usize {
                let (at, from) = (y * row, y * stride);
                glass_fade::blend_premul(&old[at + x0..at + x1], &src[from + x0..from + x1], t, &mut dst[at + x0..at + x1]);
            }
        })
    }

    fn paint(
        &mut self,
        style: Style,
        shape: ShapeRect,
        frame: &Frame,
        opacity: f32,
        plan: Plan,
    ) -> Result<()> {
        let size = self.surface.as_ref().expect("surface ensured by draw").size;
        self.paint_on(size, style, shape, frame, opacity, plan)
    }

    /// Draws the frame on the target's WIC bitmap (`size` is the surface's).
    /// A `Dirty` plan clears and draws only inside its rect: an aliased clip
    /// on whole physical pixels (an antialiased edge would blend the old
    /// pixels with the new ones), and the bitmap keeps the previous frame
    /// outside it. The island is painted in full either way, so the hit
    /// regions are rebuilt as ever.
    fn paint_on(
        &mut self,
        size: SIZE,
        style: Style,
        shape: ShapeRect,
        frame: &Frame,
        opacity: f32,
        plan: Plan,
    ) -> Result<()> {
        self.ensure_target(size)?;
        // Noted again by the island's paint when its glass shows.
        self.glass_drawn = None;
        let target = self.target.as_ref().expect("target ensured above");
        let rt = &target.rt;
        unsafe {
            // Draw in logical pixels; the target scales to the window's DPI.
            rt.SetDpi(96.0 * self.scale, 96.0 * self.scale);
            rt.BeginDraw();
            if let Plan::Dirty(rect) = plan {
                rt.PushAxisAlignedClip(
                    &d2d_rect(dirty::to_dip(rect, self.scale)),
                    D2D1_ANTIALIAS_MODE_ALIASED,
                );
            }
            rt.Clear(Some(&color(0, 0.0)));
        }
        let painted = if opacity > 0.0 {
            self.paint_island(style, shape, frame)
        } else {
            Ok(())
        };
        // EndDraw always runs so a failed frame never leaves the target mid-draw;
        // its error (e.g. a lost target) takes precedence.
        let rt = &self.target.as_ref().expect("target ensured above").rt;
        if matches!(plan, Plan::Dirty(_)) {
            unsafe { rt.PopAxisAlignedClip() };
        }
        unsafe { rt.EndDraw(None, None) }.and(painted)
    }

    /// Copies the rows `plan` redrew from the WIC bitmap to the DIB the
    /// window is updated from: the whole surface for `Full`, the dirty rect
    /// for `Dirty`. Never called between BeginDraw and EndDraw (the lock
    /// would fail), and the lock is released before it returns.
    fn copy_to_surface(&self, plan: Plan) -> Result<()> {
        let surface = self.surface.as_ref().expect("surface ensured by draw");
        let target = self.target.as_ref().expect("target ensured by paint");
        let size = (surface.size.cx, surface.size.cy);
        let rect = match plan {
            Plan::Dirty(rect) => dirty::clamp(rect, size),
            Plan::Full => dirty::RectI {
                left: 0,
                top: 0,
                right: size.0,
                bottom: size.1,
            },
        };
        if rect.is_empty() {
            return Ok(());
        }
        unsafe {
            // Nothing draws on the DIB through GDI any more; this only makes
            // sure no batched call is still pending on it.
            let _ = GdiFlush();
            let area = WICRect {
                X: rect.left,
                Y: rect.top,
                Width: rect.right - rect.left,
                Height: rect.bottom - rect.top,
            };
            let lock = target.bitmap.Lock(&area, WICBitmapLockRead.0 as u32)?;
            let stride = lock.GetStride()? as usize;
            let mut len = 0u32;
            let mut data = std::ptr::null_mut();
            lock.GetDataPointer(&mut len, &mut data)?;
            // SAFETY: the lock keeps `len` bytes at `data` alive until it is
            // dropped at the end of this block; the DIB holds `size.0 * size.1`
            // BGRA pixels, alive as long as `surface`.
            let src = std::slice::from_raw_parts(data as *const u8, len as usize);
            let dst = std::slice::from_raw_parts_mut(
                surface.bits as *mut u8,
                size.0 as usize * size.1 as usize * 4,
            );
            if !copy_rect(src, stride, dst, size.0 as usize * 4, rect) {
                return Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_FAIL,
                ));
            }
        }
        Ok(())
    }

    /// `DI_DIRTY_CHECK=1` (debug builds): redraws the frame in full on the
    /// same target and compares it with the DIB just presented; the first
    /// pixel that differs is reported on stderr. The WIC bitmap is put back
    /// as it was (the presented frame) so the next dirty frame starts from it.
    #[cfg(debug_assertions)]
    fn verify_dirty(
        &mut self,
        style: Style,
        shape: ShapeRect,
        frame: &Frame,
        opacity: f32,
        rect: dirty::RectI,
    ) {
        let Some(size) = self.surface.as_ref().map(|s| s.size) else {
            return;
        };
        let row = size.cx as usize * 4;
        let len = row * size.cy as usize;
        // (a) What the dirty path left on the bitmap.
        let mut saved = std::mem::take(&mut self.check_saved);
        saved.resize(len, 0);
        let read = self.lock_rows(size, WICBitmapLockRead, |src, stride| {
            for (y, line) in saved.chunks_exact_mut(row).enumerate() {
                line.copy_from_slice(&src[y * stride..y * stride + row]);
            }
        });
        if let Err(error) = read {
            eprintln!("vale: dirty check lock failed: {error}");
            self.check_saved = saved;
            return;
        }
        // (b) The same frame in full, with the real hit regions kept.
        let regions = std::mem::take(&mut self.regions);
        let painted = self.paint_on(size, style, shape, frame, opacity, Plan::Full);
        self.regions = regions;
        // (c) Compare it with what was presented, row by row.
        let mut first: Option<(usize, [u8; 4], [u8; 4])> = None;
        match painted {
            Err(error) => eprintln!("vale: dirty check draw failed: {error}"),
            Ok(()) => {
                let shown = self.surface.as_ref().map_or(std::ptr::null(), |s| s.bits as *const u8);
                let compared = self.lock_rows(size, WICBitmapLockRead, |full, stride| {
                    // SAFETY: the DIB is `len` bytes (32 bpp, stride `row`), alive here.
                    let shown = unsafe { std::slice::from_raw_parts(shown, len) };
                    for y in 0..size.cy as usize {
                        let a = &shown[y * row..(y + 1) * row];
                        let b = &full[y * stride..y * stride + row];
                        if let Some(i) = a.iter().zip(b).position(|(p, q)| p != q) {
                            let px = i / 4;
                            let quad = |s: &[u8]| [s[px * 4], s[px * 4 + 1], s[px * 4 + 2], s[px * 4 + 3]];
                            first = Some((y * size.cx as usize + px, quad(a), quad(b)));
                            break;
                        }
                    }
                });
                match compared {
                    Err(error) => eprintln!("vale: dirty check lock failed: {error}"),
                    Ok(()) => {
                        // A sign of life: the self-check really compared dirty frames.
                        static COMPARED: std::sync::atomic::AtomicU64 =
                            std::sync::atomic::AtomicU64::new(0);
                        let n = COMPARED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                        if n == 1 || n % 500 == 0 {
                            eprintln!("vale: dirty check: {n} dirty frames compared");
                        }
                        if let Some((at, a, b)) = first {
                            let (x, y) = (at % size.cx as usize, at / size.cx as usize);
                            eprintln!(
                                "vale: dirty mismatch at {x},{y} (rect {},{},{},{}) presented {a:02x?} full {b:02x?}",
                                rect.left, rect.top, rect.right, rect.bottom,
                            );
                        }
                    }
                }
            }
        }
        // (d) Back to the presented frame, for the next dirty draw to start from.
        let written = self.lock_rows_mut(size, |dst, stride| {
            for (y, line) in saved.chunks_exact(row).enumerate() {
                dst[y * stride..y * stride + row].copy_from_slice(line);
            }
        });
        if let Err(error) = written {
            eprintln!("vale: dirty check restore failed: {error}");
            // The bitmap is unknown now: the next frame redraws everything.
            self.invalidate();
        }
        self.check_saved = saved;
    }

    /// Locks the whole WIC bitmap and hands `f` its bytes and stride; the lock
    /// is released before this returns.
    fn lock_rows(
        &self,
        size: SIZE,
        flags: windows::Win32::Graphics::Imaging::WICBitmapLockFlags,
        f: impl FnOnce(&[u8], usize),
    ) -> Result<()> {
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            let area = WICRect {
                X: 0,
                Y: 0,
                Width: size.cx,
                Height: size.cy,
            };
            let lock = target.bitmap.Lock(&area, flags.0 as u32)?;
            let stride = lock.GetStride()? as usize;
            let mut len = 0u32;
            let mut data = std::ptr::null_mut();
            lock.GetDataPointer(&mut len, &mut data)?;
            f(std::slice::from_raw_parts(data as *const u8, len as usize), stride);
        }
        Ok(())
    }

    /// The same for writing.
    #[cfg(debug_assertions)]
    fn lock_rows_mut(&self, size: SIZE, f: impl FnOnce(&mut [u8], usize)) -> Result<()> {
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            let area = WICRect {
                X: 0,
                Y: 0,
                Width: size.cx,
                Height: size.cy,
            };
            let flags = windows::Win32::Graphics::Imaging::WICBitmapLockWrite.0 as u32;
            let lock = target.bitmap.Lock(&area, flags)?;
            let stride = lock.GetStride()? as usize;
            let mut len = 0u32;
            let mut data = std::ptr::null_mut();
            lock.GetDataPointer(&mut len, &mut data)?;
            f(std::slice::from_raw_parts_mut(data, len as usize), stride);
        }
        Ok(())
    }

    /// How the island's shape is filled for `frame` at rest: the open
    /// panel's fill for the panel, a notice's for a notice, the closed
    /// island's for every other view (Jadi muka's face, solid, on its closed
    /// compact views and the eyes' pill). `paint_island` asks
    /// `island_fill_at` with the morph's shares instead.
    #[cfg(test)]
    pub fn island_fill(&self, frame: &Frame) -> IslandFill {
        self.island_fill_at(frame, Shares::at_rest(frame))
    }

    /// `island_fill` with a gradient's bottom blended by `shares` (a notice's
    /// over the closed view's, the panel's over both) while one view morphs
    /// into another; under Jadi muka the whole fill blends from the face by
    /// `shares.face` (a cross-fade on the fill morph, as the shrink to the
    /// eyes blends to it) and is the face, solid, once that share is all.
    fn island_fill_at(&self, frame: &Frame, shares: Shares) -> IslandFill {
        let surface = self.palette.surface;
        // Kaca: the solid fill fades out as the glass comes in over it.
        let glass = self.glass_of(frame).map_or(0.0, |(g, _)| g.share);
        let alpha = frame.fill_alpha.clamp(0.0, 1.0) * (1.0 - glass);
        // How far the fill is the face: shrunk (or shrinking) to the eyes,
        // and under Jadi muka its closed compact views.
        let share = match frame.notch_style {
            NotchStyle::Face => shares.face,
            NotchStyle::Plain | NotchStyle::Gradient => frame.peek_mix,
        };
        // Blending to the face colour (`peek_fill`): 1.0 alpha unless the
        // island is see-through.
        let face = (share > 0.0).then(|| peek_face(frame.cat, surface).fill);
        match frame.notch_style {
            NotchStyle::Plain => {
                let (rgb, alpha) = match face {
                    Some(face) => peek_fill(surface, alpha, face, frame.peek_mix),
                    None => (surface, alpha),
                };
                IslandFill::Solid { rgb, alpha }
            }
            // Jadi muka's face: always solid, whatever "Isi notch" says.
            NotchStyle::Face if share >= 1.0 => IslandFill::Solid {
                rgb: notch_colour::face_fill(frame.cat, surface),
                alpha: 1.0,
            },
            NotchStyle::Gradient | NotchStyle::Face => {
                let b = self.bottoms(frame);
                let bottom = mix(self.closed_bottom(frame, shares.notice), b.panel, shares.panel);
                match face {
                    Some(face) => {
                        let (top, alpha) = peek_fill(surface, alpha, face, share);
                        let bottom = mix(bottom, face, share);
                        IslandFill::Gradient { top, bottom, alpha }
                    }
                    None => IslandFill::Gradient {
                        top: surface,
                        bottom,
                        alpha,
                    },
                }
            }
        }
    }

    /// Kaca's backdrop, whole, through the island's own anti-aliased
    /// geometry (`island`): it goes down before the solid fill, which fades
    /// out over it, so the island stays one opaque pane all through the
    /// morph and the desktop never shows through.
    fn paint_backdrop(&self, island: &ID2D1Geometry) -> Result<()> {
        let Some(b) = self.backdrop.as_deref() else {
            return Ok(());
        };
        let Some(bitmap) = self.backdrop_bitmap(b)? else {
            return Ok(());
        };
        let target = self.target.as_ref().expect("target ensured by paint");
        let (k, dx, dy) = backdrop_brush_transform(b, self.win_origin, self.scale);
        unsafe {
            let brush = target.rt.CreateBitmapBrush(&bitmap, None, None)?;
            brush.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: dx, M32: dy });
            target.rt.FillGeometry(island, &brush, None);
        }
        Ok(())
    }

    /// Glass content: frost draws on the light glass palette and smoke on
    /// the island's own, the dark one `paint_island` noted (the palette on
    /// entry when none was noted). While panel content is drawn
    /// that palette goes on the panel as it is; otherwise the small states
    /// get it checked against the tint as drawn over the worst pixel under
    /// their shape. Returns the palette for the caller to put in place.
    fn light_glass(&self, g: GlassFrame, panel: bool) -> Palette {
        let p = g.polarity;
        let rgb = p.tint_rgb(g.smoke);
        let own = match p {
            glass::Polarity::Frost => theme::glass_palette(g.accent),
            // Not `self.palette`: a second call in the same paint would find
            // the light palette the first one put in place.
            glass::Polarity::Smoke => self.dark_palette.get().unwrap_or(self.palette),
        };
        let behind = mix(g.small_worst, rgb, g.tint);
        let under = if panel { mix(g.panel_worst, rgb, g.panel_tint) } else { behind };
        let far = match p {
            glass::Polarity::Smoke => 0x000000,
            glass::Polarity::Frost => 0xFFFFFF,
        };
        let far = mix(far, rgb, if panel { g.panel_tint } else { g.tint });
        self.plates_on.set(panel);
        self.glass_polarity.set(Some(p));
        self.glass_behind.set(Some(under));
        self.glass_far.set(Some(far));
        if panel {
            // dot_off is a quiet mark on the solid island, so over glass it
            // all but vanishes. The caption colour already reads there.
            Palette { dot_off: own.secondary, ..own }
        } else {
            glass::small_palette(own, behind, p.ink())
        }
    }

    /// Kaca's layers over the (fading) solid fill, every one filled or
    /// stroked through `island`, the island's own anti-aliased geometry,
    /// never a rectangle, so nothing shows past a rounded corner: the tint
    /// in the polarity's colour, the white rim (fading out toward a Notch's
    /// top edge, all round on a Pill) and the bottom sheen, each by `share`.
    /// No shadow outside the shape.
    fn paint_glass(
        &self,
        style: Style,
        shape: ShapeRect,
        island: &ID2D1Geometry,
        g: GlassFrame,
    ) -> Result<()> {
        let target = self.target.as_ref().expect("target ensured by paint");
        let r = shape_rect(shape);
        let share = g.share;
        let rim = g.polarity.rim() * share;
        let at = |x: f32, y: f32| Vector2::new(x, y);
        unsafe {
            target.brush.SetColor(&color(g.polarity.tint_rgb(g.smoke), g.tint * share));
            target.rt.FillGeometry(island, &target.brush, None);
            // The rim: twice as wide under the island's mask, so 1 dip of it
            // is left inside.
            let fading;
            let brush: &ID2D1Brush = match style {
                Style::Notch => {
                    let stops = glass::rim_stops(rim);
                    fading = self.glass_gradient(at(0.0, r.y), at(0.0, r.bottom()), 0xFFFFFF, &stops)?;
                    &fading
                }
                Style::Pill => {
                    target.brush.SetColor(&color(0xFFFFFF, rim));
                    &target.brush
                }
            };
            self.push_mask(island, 1.0);
            target.rt.DrawGeometry(island, brush, 2.0 * glass::RIM_W, None);
            target.rt.PopLayer();
            let sheen_top = r.bottom() - glass::SHEEN_H;
            let sheen = self.glass_gradient(
                at(0.0, sheen_top),
                at(0.0, r.bottom()),
                0xFFFFFF,
                &[(0.0, 0.0), (1.0, g.polarity.sheen() * share)],
            )?;
            target.rt.FillGeometry(island, &sheen, None);
        }
        Ok(())
    }

    /// A linear gradient of `rgb` from `from` to `to`, at each stop's
    /// (position, alpha), clamped past both ends.
    fn glass_gradient(&self, from: Vector2, to: Vector2, rgb: u32, stops: &[(f32, f32)]) -> Result<ID2D1Brush> {
        let target = self.target.as_ref().expect("target ensured by paint");
        let stops: Vec<D2D1_GRADIENT_STOP> = stops
            .iter()
            .map(|&(position, alpha)| D2D1_GRADIENT_STOP { position, color: color(rgb, alpha) })
            .collect();
        unsafe {
            let stops = target.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            target
                .rt
                .CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: from, endPoint: to },
                    None,
                    &stops,
                )?
                .cast()
        }
    }

    /// The backdrop as a bitmap of this target, made once per backdrop
    /// (`set_backdrop` and `drop_target` drop it).
    fn backdrop_bitmap(&self, b: &Backdrop) -> Result<Option<ID2D1Bitmap>> {
        if let Some((generation, bitmap)) = self.backdrop_bm.borrow().as_ref()
            && *generation == b.generation
        {
            return Ok(Some(bitmap.clone()));
        }
        let bitmap = self.bgra_bitmap(b.w, b.h, &b.bgra)?;
        *self.backdrop_bm.borrow_mut() = bitmap.clone().map(|bm| (b.generation, bm));
        Ok(bitmap)
    }

    /// Gradasi's bottom colours for this frame's surface, tint and accent,
    /// worked out once for each of them.
    fn bottoms(&self, frame: &Frame) -> Bottoms {
        let (surface, tint, accent) = (self.palette.surface, frame.notch_tint, self.palette.accent);
        let key = (surface, tint, accent);
        if let Some((k, b)) = self.bottoms.get()
            && k == key
        {
            return b;
        }
        let b = Bottoms {
            closed: notch_colour::bottom(surface, tint, CLOSED_T, None),
            notice: notch_colour::bottom(surface, tint, CLOSED_T, Some(accent)),
            panel: notch_colour::bottom(surface, tint, PANEL_T, Some(accent)),
        };
        self.bottoms.set(Some((key, b)));
        b
    }

    /// The closed island's bottom colour, `notice` of the way from a closed
    /// view's to a notice's (which also keeps the accent at 3:1).
    fn closed_bottom(&self, frame: &Frame, notice: f32) -> u32 {
        let b = self.bottoms(frame);
        mix(b.closed, b.notice, notice)
    }

    /// The palette the closed island's content is drawn with at rest: under
    /// Gradasi an accent under 3:1 on the bottom colour takes the text colour.
    #[cfg(test)]
    fn content_palette(&self, frame: &Frame) -> Palette {
        let shares = Shares::at_rest(frame);
        self.content_palette_on(frame, self.closed_bottom(frame, shares.notice), shares.face)
    }

    /// `content_palette` on the closed bottom colour `closed`, the fill
    /// `face` of the way to Jadi muka's face (the face's ink until cream
    /// reads on the blend, `notch_colour::crossfade_palette`).
    fn content_palette_on(&self, frame: &Frame, closed: u32, face: f32) -> Palette {
        match frame.notch_style {
            NotchStyle::Plain => self.palette,
            NotchStyle::Gradient => notch_colour::gradient_palette(self.palette, closed),
            NotchStyle::Face => {
                let fill = notch_colour::face_fill(frame.cat, self.palette.surface);
                notch_colour::crossfade_palette(self.palette, fill, closed, face)
            }
        }
    }

    /// Gradasi's brush over `r`'s height: `top` down to `TOP_STOP`, then to
    /// `bottom` at the bottom edge, every stop at `alpha`. Kept on the target
    /// and made again only when one of them changes.
    fn island_gradient(&self, r: Rect, top: u32, bottom: u32, alpha: f32) -> Result<ID2D1Brush> {
        let target = self.target.as_ref().expect("target ensured by paint");
        let key = [top, bottom, alpha.to_bits(), r.y.to_bits(), r.h.to_bits()];
        if let Some((k, brush)) = target.gradient.borrow().as_ref()
            && *k == key
        {
            return Ok(brush.clone());
        }
        let stops = [(0.0, top), (TOP_STOP, top), (1.0, bottom)].map(|(position, rgb)| {
            D2D1_GRADIENT_STOP {
                position,
                color: color(rgb, alpha),
            }
        });
        let brush: ID2D1Brush = unsafe {
            let stops = target.rt.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            target
                .rt
                .CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: Vector2::new(0.0, r.y),
                        endPoint: Vector2::new(0.0, r.bottom()),
                    },
                    None,
                    &stops,
                )?
                .cast()?
        };
        *target.gradient.borrow_mut() = Some((key, brush.clone()));
        Ok(brush)
    }

    /// How strong the mascot's thin dark edge is: the see-through one
    /// (`legible`), or under Gradasi a coat under 3:1 on the island's bottom
    /// colour gets it in full, scaled by a story's share (`halo_scale`).
    fn halo_strength(&self) -> f32 {
        // On light glass the dark halo gives way to the thin edge.
        if self.glass_behind.get().is_some() {
            return 0.0;
        }
        let look = self.cat.get();
        let on_tint = self.notch_halo.get()
            && self.notch_grad.get().is_some_and(|g| {
                // The Black cat has its rim in the flat look only.
                let rim = look.rim().is_some() && !look.style.is_3d();
                notch_colour::needs_halo(look.drawn_head_rgb(), g.bottom, rim)
            });
        if on_tint {
            self.halo_scale.get()
        } else {
            self.legible.get()
        }
    }

    /// Whether a `mark` drawn on the island's fill at `y` (the compact REC
    /// dot) needs a ring in the text colour on this frame's Gradasi.
    fn mark_needs_ring(&self, mark: u32, y: f32) -> bool {
        self.notch_grad
            .get()
            .is_some_and(|g| notch_colour::needs_ring(mark, g.at(y)))
    }

    /// A REC level group's colour at height `y` on Jadi muka's face: the
    /// face's ink where it would be under 3:1 on the fill there
    /// (`notch_colour::readable_mark`); as given on every other view and
    /// style.
    pub(super) fn level_tint(&self, rgb: u32, y: f32) -> u32 {
        match (self.face.get(), self.notch_grad.get()) {
            (Some(_), Some(g)) => notch_colour::readable_mark(rgb, g.at(y), self.palette.text),
            _ => rgb,
        }
    }

    /// Paints the island; what it noted for the marks over its Gradasi goes
    /// with it, so nothing painted after it sees this frame's fill.
    fn paint_island(&mut self, style: Style, shape: ShapeRect, frame: &Frame) -> Result<()> {
        // Glass turns the palette light for what it paints; a second paint
        // of the frame (a rebuilt target, the dirty check) starts dark again.
        let palette = self.palette;
        self.dark_palette.set(Some(palette));
        let painted = self.paint_island_inner(style, shape, frame);
        self.palette = palette;
        self.plates_on.set(false);
        self.raised_next.set(None);
        self.face.set(None);
        self.notch_grad.set(None);
        self.notch_halo.set(false);
        self.glass_behind.set(None);
        self.glass_far.set(None);
        self.glass_polarity.set(None);
        self.halo_scale.set(1.0);
        painted
    }

    fn paint_island_inner(&mut self, style: Style, shape: ShapeRect, frame: &Frame) -> Result<()> {
        self.notch_grad.set(None);
        self.notch_halo.set(false);
        self.halo_scale.set(1.0);
        // Kaca: how far the island is glass. Its geometry loses that much of
        // the shoulders, and over half way its content is drawn light.
        let glass = self.glass_of(frame).map(|(g, _)| g);
        self.glass_share.set(glass.map_or(0.0, |g| g.share));
        let view = frame.view;
        let radius = corner_radius(style, shape);
        // A play draws the island from its deformed outline. Built before
        // anything is pushed, so a failure here leaves nothing to undo.
        let play = playing(frame.play.as_ref(), view, frame.eyes);
        let played = match play {
            Some(p) => Some(self.island_geometry(style, shape, Some(&p.deform))?),
            None => None,
        };
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            // A nearly invisible margin around and above the small island:
            // Windows only offers a drag to the pixels a layered window
            // draws, and the top edge of the screen is where one aims.
            if self.halo && !frame.eyes && !matches!(view, View::Panel(_) | View::Hidden) {
                let r = shape_rect(shape);
                let halo = Rect {
                    x: r.x - dirty::HALO_SIDE,
                    y: 0.0,
                    w: r.w + 2.0 * dirty::HALO_SIDE,
                    h: r.bottom() + dirty::HALO_BELOW,
                };
                target.brush.SetColor(&color(0x000000, HALO_ALPHA));
                target.rt.FillRectangle(&d2d_rect(halo), &target.brush);
                self.regions.halo = Some(halo);
            }
        }
        let solids = play.map_or(Vec::new(), |p| self.story_pictures(p, played.as_ref(), frame.cat));
        // A story's layers below the island's fill (`PAINT_ORDER`).
        let (behind, over) = layer_runs();
        if let (Some(p), Some(island)) = (play, &played) {
            let alpha = frame.transit.content_alpha.clamp(0.0, 1.0);
            for &pass in behind {
                self.paint_parts(pass, island, shape, frame, p, &solids, alpha);
            }
        }
        let face_style = frame.notch_style == NotchStyle::Face;
        let shares = Shares {
            notice: notice_share(shape),
            panel: panel_share(style, shape, frame),
            // Jadi muka's face turns in and out with the fill morph, as the
            // shrink's does (`App::peek_mix` heads for 1 on its views).
            face: if face_style { frame.peek_mix.clamp(0.0, 1.0) } else { 0.0 },
        };
        // The tint follows the panel's share of the morph: the small
        // states' closed, the panel's open, blended while it opens or closes.
        let glass = glass.map(|g| GlassFrame { tint: glass::blend_tint(g.tint, g.panel_tint, shares.panel), ..g });
        let light = glass.filter(|g| g.share > 0.5);
        // Panel content is drawn: the open panel, or the closing one fading
        // out (`leaving`) under the view that follows.
        let panel_drawn = matches!(view, View::Panel(_)) || frame.transit.leaving.is_some();
        let fill = self.island_fill_at(frame, shares);
        // The marks judged on the fill (the REC dot's ring) judge Jadi muka's
        // solid face too.
        let grad = match fill {
            IslandFill::Solid { rgb, .. } if face_style => NotchGrad::of(
                IslandFill::Gradient { top: rgb, bottom: rgb, alpha: 1.0 },
                shape_rect(shape),
            ),
            _ => NotchGrad::of(fill, shape_rect(shape)),
        };
        // Marks on light glass are not judged on the dark fill under it.
        self.notch_grad.set(grad.filter(|_| light.is_none()));
        // Glass: the island's geometry for its layers, and the backdrop
        // laid down whole before the fill that fades out over it.
        let glass_island = match glass {
            Some(_) => Some(match &played {
                Some(p) => p.clone(),
                None => self.shape_geometry(style, shape)?,
            }),
            None => None,
        };
        // Live: the compositor's blur shows through what the glass leaves
        // see-through, cut by a mask of this same geometry, so the snapshot
        // stays out and the mask's edge is this one.
        if let Some(island) = &glass_island {
            if self.live {
                let key = MaskKey {
                    style,
                    shape: [shape.x, shape.y, shape.w, shape.h, shape.radius].map(f32::to_bits),
                    shoulder: self.shoulder(shape).to_bits(),
                    played: played.is_some(),
                    scale: self.scale.to_bits(),
                    size: target.size,
                };
                self.glass_drawn = Some((key, island.clone()));
            } else {
                self.paint_backdrop(island)?;
            }
        }
        let gradient;
        unsafe {
            // Plain: the one solid brush, as ever. Gradasi: a vertical
            // gradient over the shape's height, made for this frame.
            let brush: &ID2D1Brush = match fill {
                IslandFill::Solid { rgb, alpha } => {
                    target.brush.SetColor(&color(rgb, alpha));
                    &target.brush
                }
                IslandFill::Gradient { top, bottom, alpha } => {
                    gradient = self.island_gradient(shape_rect(shape), top, bottom, alpha)?;
                    &gradient
                }
            };
            // The fill goes down first and the content over it, play or not.
            // Nothing a story draws leans on this fill being opaque, since it
            // can be see-through: behind is clipped to `outside_island`,
            // inside to the island's own geometry.
            match (&played, style) {
                (Some(island), _) => target.rt.FillGeometry(island, brush, None),
                (None, Style::Pill) => target.rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: d2d_rect(shape_rect(shape)),
                        radiusX: radius,
                        radiusY: radius,
                    },
                    brush,
                ),
                (None, Style::Notch) => {
                    let path = self.notch_path(shape, radius, self.shoulder(shape))?;
                    target.rt.FillGeometry(&path, brush, None);
                }
            }
        }
        if let (Some(g), Some(island)) = (glass, &glass_island) {
            self.paint_glass(style, shape, island, g)?;
            if let Some(g) = light {
                self.palette = self.light_glass(g, panel_drawn);
            }
        }
        let shows_face = notch_colour::shows_face(frame.notch_style, view);
        // Jadi muka just left (the mascot off, another style) where the
        // island stays: its face fades out with the fill as `peek_mix` heads
        // back to 0 (`face_last`, still there, is only ever set under it).
        let leaving_face = !face_style && !frame.eyes && frame.peek_mix > 0.0;
        // No face drawn this frame, none to fade out of it later: hidden,
        // another style settled, or a Gradasi view settled.
        if *view == View::Hidden
            || (!face_style && !leaving_face)
            || (face_style && !shows_face && !frame.eyes && shares.face <= 0.0)
        {
            self.forget_face();
        }
        if *view == View::Hidden {
            return Ok(());
        }
        self.face_line.set(None);
        if face_style && shares.face > 0.0 {
            // Jadi muka's edge on the island's outline, with the fill: the
            // same line on the notch, through the shrink and on the pill.
            self.paint_face_edge(style, shape, played.as_ref(), shares.face);
            // Turning from the face into a Gradasi view: the face fades out
            // where it was as the fill leaves it.
            if !shows_face
                && !frame.eyes
                && let Some(last) = self.face_last.get()
            {
                let at = face_place(last, self.cat.get().accessory);
                let pieces = (last.ctx.kind, shares.face);
                let (clock, robot) = (last.clock_left, last.robot);
                self.paint_face_placed(style, shape, at, clock, robot, shares.face, pieces);
            }
        } else if leaving_face && let Some(last) = self.face_last.get() {
            // Out of Jadi muka where the island stays: the face fades out
            // where it was, with the fill.
            let share = frame.peek_mix.min(1.0);
            let at = face_place(last, self.cat.get().accessory);
            let pieces = (last.ctx.kind, share);
            let (clock, robot) = (last.clock_left, last.robot);
            self.paint_face_placed(style, shape, at, clock, robot, share, pieces);
        }
        self.regions.shape = Some((style, shape));
        self.regions.glass_share = self.glass_share.get();
        // Never a robot in the panel.
        if let View::Panel(_) = view {
            return self.paint_panel(style, shape, frame);
        }
        // Shrunk to the eyes: the pill and the mascot's face, nothing else. Its
        // pixels are all the island draws, so a click anywhere else reaches
        // the window below.
        if frame.eyes {
            if face_style {
                self.paint_face_to_pill(style, shape, frame);
            } else {
                let alpha = frame.transit.content_alpha;
                self.paint_eyes_pill(style, shape, alpha, frame.eyes_pose, true);
            }
            return Ok(());
        }
        // The content stays inside the island: a play's deformed outline cuts
        // the mascot where the Pill's rounded end curves away.
        match &played {
            Some(island) => self.push_mask(island, 1.0),
            None => unsafe {
                target.rt.PushAxisAlignedClip(
                    &d2d_rect(shape_rect(shape)),
                    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                );
            },
        }
        // The panel that is closing fades out as its shape shrinks, while the
        // compact view or notice that follows fades in with the morph.
        let leaving = match frame.transit.leaving {
            Some(page) => self.paint_leaving_panel(style, shape, frame, page),
            None => Ok(()),
        };
        // The closing panel kept its plates; the view that follows sits on
        // the glass itself.
        if let Some(g) = light
            && panel_drawn
            && !matches!(view, View::Panel(_))
        {
            self.palette = self.light_glass(g, false);
        }
        // Gradasi: the view's marks are checked against the closed bottom
        // colour (an accent under 3:1 turns to the text colour, a mascot
        // under 3:1 gets its halo, the REC dot its ring). Restored once the
        // content is drawn; the panel closing above keeps its own palette.
        let base = self.palette;
        if frame.notch_style != NotchStyle::Plain && light.is_none() {
            self.notch_halo.set(true);
            let closed = self.closed_bottom(frame, shares.notice);
            self.palette = self.content_palette_on(frame, closed, shares.face);
        }
        // Jadi muka: a closed compact view draws the face for the head.
        self.face.set(shows_face.then(|| FaceCtx {
            style,
            shape,
            kind: notch_colour::face_kind(view).unwrap_or(ShapeKind::Idle),
        }));
        // The compact views and notices carry the shadow (the panel
        // closing out of them set its own); Jadi muka's solid face needs
        // none.
        // No shadow on light glass: its text is dark.
        let legibility = if light.is_some() { 0.0 } else { frame.legibility.clamp(0.0, 1.0) };
        self.legible.set(legibility * (1.0 - shares.face));
        let content_alpha = frame.transit.content_alpha.clamp(0.0, 1.0);
        let faded = content_alpha < 1.0;
        // Between Jadi muka's face and a Gradasi view the head comes in (or
        // the face does) with the content: it is not in the view before.
        let crossing = face_style
            && !frame.eyes
            && if shows_face { shares.face < 1.0 } else { shares.face > 0.0 };
        // Back from the eyes' pill: Jadi muka's face grows out of the pill's
        // (`face_to_pill`, run backwards) instead of fading in.
        let from_pill = face_style && shows_face && frame.robot_fades;
        if faded {
            self.push_opacity(content_alpha);
            // Bata shows in the view before and after: he stays, only what
            // pops in fades.
            if (!frame.robot_fades || from_pill) && !crossing {
                self.robot_later.set(Some(None));
            }
        }
        let robot = frame.robot;
        // A busy toast's logo beside a compact view: the view is laid out on
        // what the slot leaves of the shape, so nothing under it moves.
        let slot = match view {
            View::MediaCompact
            | View::MediaLyric
            | View::PomodoroCompact
            | View::RecordCompact
            | View::ScreenCountdown(_)
                if frame.toast_slot_w > 0.0 =>
            {
                Some(toast_slot_parts(shape, shape.w - frame.toast_slot_w))
            }
            _ => None,
        };
        let body = slot.map_or(shape, |(content, _, _)| content);
        let content = match view {
            View::MediaCompact => frame.media.map_or(Ok(()), |m| {
                let eq = frame.eq_heights.filter(|_| m.playing);
                self.paint_compact(style, body, m, frame.now, frame.progress, robot, eq)
            }),
            View::MediaLyric => {
                let scroll = (frame.lyric_scroll, frame.lyric_prev_scroll);
                self.paint_lyric(body, frame.lyric.as_ref(), scroll, robot);
                Ok(())
            }
            View::PomodoroCompact => self.paint_pomodoro_compact(body, frame),
            View::RecordCompact => self.paint_record_compact(body, frame),
            View::CaptionCompact => self.paint_caption_compact(body, frame),
            View::ScreenCountdown(n) => {
                self.paint_screen_countdown(body, frame, *n);
                Ok(())
            }
            // A pomodoro notice shows while the next phase waits (Ready).
            View::Notice(notice) => match (&notice.kind, frame.shot) {
                (NoticeKind::Screenshot { shot, .. }, Some(view)) if view.id == *shot => {
                    self.paint_shot(shape, notice, view, robot)
                }
                (NoticeKind::Arranged { save }, _) => {
                    self.paint_arranged(shape, notice, *save, &frame.arrange, robot)
                }
                (NoticeKind::UpdateAvailable { .. } | NoticeKind::StickyReminder { .. }, _) => {
                    self.paint_update_offer(shape, notice, robot)
                }
                _ => self.paint_notice(
                    shape,
                    notice,
                    frame.pomodoro,
                    robot,
                    NoticeThumb::of(&notice.kind, frame.clip_notice, frame.video_notice),
                    frame.toast_logo,
                    frame.notice_close,
                ),
            },
            // Jadi muka: the face and the clock centred as one group.
            View::Idle if self.face.get().is_some() => {
                let (area, clock) =
                    face_idle_layout(shape, frame.clock.is_some(), self.cat.get().accessory);
                if let Some(r) = robot {
                    self.paint_face_at(area, clock.map(|c| c.x), r);
                }
                // Where the clock was, for the shrink to the eyes to fade it.
                self.face_clock.set(clock);
                // A play winding down paints its clock itself (`Pass::Clock`).
                if let (None, Some(area), Some(time)) = (play, clock, &frame.clock) {
                    let asleep = robot.is_some_and(|r| r.expr == Expr::Sleep);
                    let dim = if asleep { 0.6 } else { 1.0 };
                    self.paint_clock(style, shape, None, time, area, dim);
                }
                Ok(())
            }
            View::Idle => {
                // Without the clock or the robot, idle is the empty shape.
                let l = idle_layout_lead(
                    shape,
                    robot.is_some(),
                    frame.clock.is_some(),
                    frame.idle_lead,
                );
                let l = play_layout(l, shape, play);
                if let (Some(area), Some(r)) = (l.robot, robot) {
                    match play.map_or(Slot::App, |p| p.slot) {
                        Slot::App => self.paint_robot(area, r),
                        Slot::Story(m) => self.paint_story_mascot(area, r, &m, play.map_or(1.0, |p| p.halo)),
                        Slot::Empty => {}
                    }
                }
                // A play paints its clock over its inside parts, below.
                if let (None, Some(area), Some(time)) = (play, l.clock, &frame.clock) {
                    // A sleeping Bata dims the clock beside it, as in the design.
                    let asleep = robot.is_some_and(|r| r.expr == Expr::Sleep);
                    self.paint_clock(
                        style,
                        shape,
                        play,
                        time,
                        area,
                        if asleep { 0.6 } else { 1.0 },
                    );
                }
                Ok(())
            }
            // The panel returned above.
            View::Panel(_) | View::Hidden => Ok(()),
        };
        if faded {
            let target = self.target.as_ref().expect("target ensured by paint");
            unsafe { target.rt.PopLayer() };
            match self.robot_later.take() {
                Some(Some(Held::Head(area, r))) => self.paint_robot(area, r),
                Some(Some(Held::Face(shot))) if from_pill => {
                    self.paint_face_from_pill(shot, content_alpha, frame);
                }
                Some(Some(Held::Face(shot))) => self.paint_face_shot(shot),
                _ => {}
            }
        }
        self.palette = base;
        self.notch_halo.set(false);
        self.face.set(None);
        // The busy toast's logo, at the slot's alpha, over the island's own
        // fill: no shadow on it.
        self.legible.set(0.0);
        let slot_drawn = match (slot, frame.toast_slot) {
            (Some((_, logo, alpha)), Some(badge)) if alpha > 0.0 => {
                self.paint_slot_logo(logo, alpha * content_alpha, badge)?;
                if alpha >= 1.0 {
                    // The whole right end takes the click and the peek: the
                    // logo is small. Only once it has settled.
                    let r = shape_rect(shape);
                    let x = logo.x - 4.0;
                    self.regions.regions.push(Region {
                        rect: Rect {
                            x,
                            y: r.y,
                            w: r.right() - x,
                            h: r.h,
                        },
                        hit: Hit::ToastSlot,
                    });
                }
                true
            }
            _ => false,
        };
        // The unread dot, in the brand terracotta, on the closed views only
        // (ringed where Gradasi's bottom or Jadi muka's face would hide it;
        // moved in past Jadi muka's right earcup).
        if frame.toast_dot
            && !slot_drawn
            && matches!(
                view,
                View::Idle
                    | View::MediaCompact
                    | View::MediaLyric
                    | View::PomodoroCompact
                    | View::RecordCompact
                    | View::ScreenCountdown(_)
            )
        {
            let cups = shows_face && self.cat.get().accessory == crate::theme::CatAccessory::Headphone;
            let ((cx, cy), r) = if cups {
                // At the face's own size where it was drawn, else its largest.
                let accessory = self.cat.get().accessory;
                let scale = self
                    .face_last
                    .get()
                    .map_or(super::robot::FACE_SCALE, |s| face_place(s, accessory).1);
                let kind = notch_colour::face_kind(view).unwrap_or(ShapeKind::Idle);
                face_toast_dot(shape, face_unit(scale), kind)
            } else {
                toast_dot(shape)
            };
            self.set_color(super::robot::TERRACOTTA, content_alpha);
            self.fill_round(
                Rect {
                    x: cx - r,
                    y: cy - r,
                    w: r * 2.0,
                    h: r * 2.0,
                },
                r,
            );
            // Polos has no gradient to check against (`mark_needs_ring`).
            if frame.notch_style != NotchStyle::Plain
                && self.mark_needs_ring(super::robot::TERRACOTTA, cy + r)
            {
                // The ink of the fill as painted, mid cross-fade too.
                let closed = self.closed_bottom(frame, shares.notice);
                let ink = self.content_palette_on(frame, closed, shares.face).text;
                let ring = TOAST_DOT_RING;
                self.stroke_circle((cx, cy), r + ring / 2.0, ring, ink, content_alpha);
            }
        }
        // The volume plate is its own near-opaque surface.
        self.legible.set(0.0);
        if let (Some(level), View::MediaCompact | View::MediaLyric) = (frame.volume, view) {
            let r = shape_rect(shape);
            let h = crate::ui::panel_layout::VOLUME_HUD_H
                .min(r.h - 8.0)
                .max(16.0);
            self.paint_volume(
                Rect {
                    x: r.x + 6.0,
                    y: r.y + (r.h - h) / 2.0,
                    w: r.w - 12.0,
                    h,
                },
                level,
                // Over the song's title: opaque enough to hide it.
                0.97,
            );
        }
        self.legible.set(0.0);
        let target = self.target.as_ref().expect("target ensured by paint");
        if played.is_some() {
            unsafe { target.rt.PopLayer() };
        } else {
            unsafe { target.rt.PopAxisAlignedClip() };
        }
        // A story's layers over the island's content, each with its own
        // clip, and the played clock in its place among them.
        if let (Some(p), Some(island)) = (play, &played) {
            for &pass in over {
                match pass {
                    Pass::Clock => {
                        self.paint_played_clock(style, shape, frame, p, island, content_alpha)
                    }
                    _ => self.paint_parts(pass, island, shape, frame, p, &solids, content_alpha),
                }
            }
        }
        leaving.and(content)
    }

    /// The mascot as a story moves it: the head's pivot (`HEAD_PIVOT` on its
    /// grid) moved from its place in `area`, the head turned and scaled
    /// about it, with the story's face. The painter draws it as ever, so the
    /// coat and the accessory come along. Inside the island's clip, like the
    /// resting mascot.
    ///
    /// Its see-through edge at `halo` of its strength. It leaves the
    /// strength lowered: nothing after the slot head in the view reads it,
    /// and a head held back for a fade is painted with it. Head and halo fade
    /// together by the shot's `alpha`.
    fn paint_story_mascot(&self, area: Rect, robot: RobotFrame, m: &MascotShot, halo: f32) {
        self.legible.set(self.legible.get() * halo.clamp(0.0, 1.0));
        self.halo_scale.set(self.halo_scale.get() * halo.clamp(0.0, 1.0));
        let k = area.w / GRID;
        let pivot = (area.x + HEAD_PIVOT.0 * k, area.y + HEAD_PIVOT.1 * k);
        let own = Matrix3x2::scale_around(m.sx, m.sy, Vector2::new(pivot.0, pivot.1))
            * turn_about(m.rot_deg, pivot, (m.dx, m.dy));
        let rt = &self.target.as_ref().expect("target ensured by paint").rt;
        let mut before = Matrix3x2::identity();
        unsafe {
            rt.GetTransform(&mut before);
            rt.SetTransform(&(own * before));
        }
        let frame = RobotFrame {
            expr: m.expr,
            pose: m.pose(robot.pose),
        };
        if m.alpha >= 1.0 {
            self.paint_robot(area, frame);
        } else if m.alpha > 0.0 {
            // Head and halo fade as one; a faded story head is never held back.
            // Its halo and the typing laptop reach past the head's ink: no bound.
            self.push_fade(m.alpha, None);
            self.paint_robot_at(area, frame, 1.0);
            unsafe { rt.PopLayer() };
        }
        unsafe { rt.SetTransform(&before) };
    }

    /// The parts of `play` in the layer of `pass`, at `alpha`, with that
    /// layer's clip: `Back` to the window without the played `island`,
    /// `Dark` to the island, `Wrap` to the island (and its rect); `Inside`
    /// and `Front` are unclipped. Built for the frame, only while a play
    /// runs; a part that fails to build is left out. In a 3D look the
    /// mascot's own parts are the pictures `solids` in their place.
    #[allow(clippy::too_many_arguments)]
    fn paint_parts(
        &self,
        pass: Pass,
        island: &ID2D1Geometry,
        shape: ShapeRect,
        frame: &Frame,
        play: &PlayFrame,
        solids: &[StoryPicture],
        alpha: f32,
    ) {
        let mut parts = play.parts.iter().enumerate().filter(|(_, p)| p.layer.pass() == pass).peekable();
        if parts.peek().is_none() {
            return;
        }
        // No see-through shadow on a story's own art (a head in the back
        // layer), whatever the last view left.
        self.legible.set(0.0);
        let l = idle_layout_lead(
            shape,
            frame.robot.is_some(),
            frame.clock.is_some(),
            frame.idle_lead,
        );
        let at = Placing {
            clock: play_layout(l, shape, Some(play)).clock.zip(frame.clock.as_deref()),
            pose: frame.robot.map(|r| r.pose),
            signs: false,
        };
        let unit = super::geometry::ROBOT_COMPACT / GRID;
        let outside;
        let mask = match pass {
            Pass::Back => {
                let Ok(o) = self.outside_island(island) else {
                    return;
                };
                outside = o;
                Some(&outside)
            }
            Pass::Dark | Pass::Wrap => Some(island),
            _ => None,
        };
        if let Some(m) = mask {
            self.push_mask(m, 1.0);
        }
        let target = self.target.as_ref().expect("target ensured by paint");
        for (i, part) in parts {
            let cut = match part.layer {
                Layer::Wrap(cut) => cut,
                _ => None,
            };
            if let Some(r) = cut {
                unsafe {
                    target.rt.PushAxisAlignedClip(
                        &d2d_rect(r),
                        D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    )
                };
            }
            if !frame.cat.style.is_3d() || !figures::solid(&part.draw) {
                self.paint_part(part, alpha, unit, &at);
            } else if let Some(s) = solids.iter().find(|s| s.cut.parts[0] == i) {
                self.paint_story_picture(s, alpha);
                // A head's flat signs are not in its picture.
                for &i in &s.cut.parts {
                    let p = &play.parts[i];
                    self.paint_draw(&p.draw, p.alpha * alpha, unit, &Placing { signs: true, ..at });
                }
            }
            if cut.is_some() {
                unsafe { target.rt.PopAxisAlignedClip() };
            }
        }
        if mask.is_some() {
            unsafe { target.rt.PopLayer() };
        }
    }

    /// The pictures of the mascot's own parts of `play` in a 3D look; none
    /// in Datar, or while the engine cannot draw.
    fn story_pictures<'a>(&self, play: &'a PlayFrame, island: Option<&ID2D1Geometry>, look: CatLook) -> Vec<StoryPicture<'a>> {
        if !look.style.is_3d() {
            return Vec::new();
        }
        let Some(Ok(b)) = island.map(|i| unsafe { i.GetBounds(None) }) else {
            return Vec::new();
        };
        let face = Rect { x: b.left, y: b.top, w: b.right - b.left, h: b.bottom - b.top };
        let cuts = figures::pictures(&play.parts, face, self.scale);
        if cuts.is_empty() {
            return Vec::new();
        }
        let pictures = mascot3d::figures(&figures::shotlist(&cuts, look, self.scale)).unwrap_or_default();
        cuts.into_iter().zip(pictures).map(|(cut, picture)| StoryPicture { cut, picture }).collect()
    }

    fn paint_story_picture(&self, s: &StoryPicture, alpha: f32) {
        let target = self.target.as_ref().expect("target ensured by paint");
        let clipped = s.cut.clip.is_some();
        if s.cut.clip.is_some_and(|clip| !self.push_clip(clip)) {
            return;
        }
        let size = D2D_SIZE_U { width: s.picture.w, height: s.picture.h };
        let (r, k) = (s.cut.rect, self.scale);
        let to = d2d_rect(Rect { w: size.width as f32 / k, h: size.height as f32 / k, ..r });
        unsafe {
            if let Ok(bitmap) = super::robot::picture_bitmap(&target.rt, &s.picture.bgra, size) {
                let a = s.cut.alpha * alpha * self.mascot_alpha;
                target.rt.DrawBitmap(&bitmap, Some(&to), a, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
            if clipped {
                target.rt.PopLayer();
            }
        }
    }

    /// `part` at its alpha times `alpha`. A figure (a group, a head) that
    /// fades goes through one opacity layer, so where its pieces overlap it
    /// is no darker than elsewhere.
    fn paint_part(&self, part: &Part, alpha: f32, unit: f32, at: &Placing) {
        let alpha = part.alpha * alpha;
        if alpha <= 0.0 {
            return;
        }
        let figure = matches!(
            part.draw,
            Draw::Group { .. } | Draw::Head { .. } | Draw::Clipped { .. }
        );
        if figure && alpha < 1.0 {
            self.push_fade(alpha, Some(part.draw.bounds()));
            self.paint_draw(&part.draw, 1.0, unit, at);
            let target = self.target.as_ref().expect("target ensured by paint");
            unsafe { target.rt.PopLayer() };
            return;
        }
        self.paint_draw(&part.draw, alpha, unit, at);
    }

    /// Everything drawn until `PopLayer` at `opacity`, on the target's own
    /// fade layer: it nests in whatever is already pushed (a mask, the
    /// view's fade). `ink` is the box the content stays in, in the current
    /// user space: the layer is only that big (a layer on the software
    /// target is an intermediate bitmap), with a margin for antialiasing.
    /// `None`: no bound.
    fn push_fade(&self, opacity: f32, ink: Option<Rect>) {
        let target = self.target.as_ref().expect("target ensured by paint");
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: layer_bounds(ink),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe { target.rt.PushLayer(&params, &target.fade) };
    }

    /// A play's clock, over its inside parts (`PAINT_ORDER`): in the played
    /// island's clip, at the view's fade `alpha`, with the see-through
    /// shadow the clock has at rest.
    fn paint_played_clock(
        &self,
        style: Style,
        shape: ShapeRect,
        frame: &Frame,
        play: &PlayFrame,
        island: &ID2D1Geometry,
        alpha: f32,
    ) {
        let l = idle_layout_lead(
            shape,
            frame.robot.is_some(),
            frame.clock.is_some(),
            frame.idle_lead,
        );
        let clock = play_layout(l, shape, Some(play)).clock;
        let (Some(area), Some(time)) = (clock, &frame.clock) else {
            return;
        };
        // A sleeping Bata dims the clock beside it, as at rest.
        let asleep = frame.robot.is_some_and(|r| r.expr == Expr::Sleep);
        self.push_mask(island, 1.0);
        let faded = alpha < 1.0;
        if faded {
            self.push_opacity(alpha);
        }
        self.legible.set(frame.legibility.clamp(0.0, 1.0));
        let dim = if asleep { 0.6 } else { 1.0 };
        self.paint_clock(style, shape, Some(play), time, area, dim);
        self.legible.set(0.0);
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            if faded {
                target.rt.PopLayer();
            }
            target.rt.PopLayer();
        }
    }

    /// One drawable at `alpha`, a head being `unit` dip (or group grid units)
    /// per grid unit of its own.
    fn paint_draw(&self, draw: &Draw, alpha: f32, unit: f32, at: &Placing) {
        let target = self.target.as_ref().expect("target ensured by paint");
        let path = |segs: &[super::robot::Seg]| super::robot::path(&self.d2d, segs).ok();
        match draw {
            Draw::Fill { path: segs, rgb } => {
                // Nonzero, as the mockup's SVG fills.
                let filled = super::robot::path_filled(&self.d2d, segs, D2D1_FILL_MODE_WINDING);
                if let Ok(p) = filled {
                    self.set_color(*rgb, alpha);
                    unsafe { target.rt.FillGeometry(&p, &target.brush, None) };
                }
            }
            Draw::Tint { path: segs, rgb, alpha: a } => {
                let filled = super::robot::path_filled(&self.d2d, segs, D2D1_FILL_MODE_WINDING);
                if let Ok(p) = filled {
                    self.set_color(*rgb, alpha * a);
                    unsafe { target.rt.FillGeometry(&p, &target.brush, None) };
                }
            }
            Draw::Stroke { path: segs, rgb, width } => {
                if let Some(p) = path(segs) {
                    self.set_color(*rgb, alpha);
                    unsafe {
                        target
                            .rt
                            .DrawGeometry(&p, &target.brush, *width, &self.round_cap)
                    };
                }
            }
            Draw::Ellipse { c, r, rgb } => {
                self.set_color(*rgb, alpha);
                unsafe {
                    target.rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: Vector2::new(c.0, c.1),
                            radiusX: r.0,
                            radiusY: r.1,
                        },
                        &target.brush,
                    )
                };
            }
            Draw::Head { at: pivot, shot } => {
                let Some(base) = at.pose else {
                    return;
                };
                let area = Rect {
                    x: pivot.0 - HEAD_PIVOT.0 * unit,
                    y: pivot.1 - HEAD_PIVOT.1 * unit,
                    w: GRID * unit,
                    h: GRID * unit,
                };
                let robot = RobotFrame {
                    expr: shot.expr,
                    pose: shot.pose(base),
                };
                self.with_transform(head_matrix(*pivot, shot), || {
                    if at.signs {
                        let a = alpha * self.mascot_alpha;
                        self.robot.paint_signs(&target.rt, &target.brush, area, robot.expr, robot.pose, a, self.cat.get());
                    } else {
                        self.paint_robot_at(area, robot, alpha)
                    }
                });
            }
            Draw::Digit { index, at: to, rot_deg, home } => {
                if let Some((area, time)) = at.clock {
                    let place = |c: (f32, f32)| turn_about(*rot_deg, c, (to.0 - home.0, to.1 - home.1));
                    self.paint_digit_prop(time, area, *index, None, place, alpha);
                }
            }
            Draw::ClockChar { index, fx, .. } => {
                if let Some((area, time)) = at.clock {
                    let place = |c: (f32, f32)| digit_matrix(fx, c);
                    self.paint_digit_prop(time, area, *index, fx.ch, place, alpha * fx.alpha);
                }
            }
            Draw::Whistle { at: c } => self.paint_whistle(*c, alpha),
            Draw::Group {
                at: to,
                rot_deg,
                scale,
                pivot,
                items,
            } => {
                self.with_transform(group_matrix(*to, *rot_deg, *scale, *pivot), || {
                    for item in items {
                        self.paint_draw(item, alpha, 1.0, at);
                    }
                });
            }
            Draw::Clipped { clip, items } => {
                if !self.push_clip(clip) {
                    return;
                }
                for item in items {
                    self.paint_draw(item, alpha, unit, at);
                }
                unsafe { target.rt.PopLayer() };
            }
            // Drawn with its neighbours as one picture (`story_pictures`).
            Draw::Solid { .. } => {}
        }
    }

    /// Cuts everything until `PopLayer` to `clip`; false, with nothing
    /// pushed, if it cannot be built.
    fn push_clip(&self, clip: &[super::robot::Seg]) -> bool {
        // Its own layer: the back layer's mask and a figure's fade may
        // already be pushed on the shared ones.
        let target = self.target.as_ref().expect("target ensured by paint");
        let mask = super::robot::path_filled(&self.d2d, clip, D2D1_FILL_MODE_WINDING)
            .and_then(|m| m.cast::<ID2D1Geometry>());
        let Ok(mask) = mask else {
            return false;
        };
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: layer_bounds(Some(path_box(clip, 0.0))),
            geometricMask: ManuallyDrop::new(Some(mask)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe { target.rt.PushLayer(&params, &target.clip) };
        // The layer keeps its own reference while pushed.
        drop(ManuallyDrop::into_inner(params.geometricMask));
        true
    }

    /// `paint` with `m` applied before the transform already set.
    fn with_transform(&self, m: Matrix3x2, paint: impl FnOnce()) {
        let rt = &self.target.as_ref().expect("target ensured by paint").rt;
        let mut before = Matrix3x2::identity();
        unsafe {
            rt.GetTransform(&mut before);
            rt.SetTransform(&(m * before));
        }
        paint();
        unsafe { rt.SetTransform(&before) };
    }

    /// Character `index` of the clock `time` (laid out in `area`, as the
    /// clock is; `ch` in its place if given), moved by what `place` makes of
    /// its cell's centre, over an outline in the island's colour so it reads
    /// on the mascot and off the island.
    fn paint_digit_prop(
        &self,
        time: &str,
        area: Rect,
        index: usize,
        ch: Option<char>,
        place: impl FnOnce((f32, f32)) -> Matrix3x2,
        alpha: f32,
    ) {
        let wide: Vec<u16> = time.encode_utf16().collect();
        let Ok(line) = self.layout(&wide, &self.fonts.clock, area.w, area.h) else {
            return;
        };
        let Some((one, origin, c)) = self.clock_char(&line, &wide, index, area, ch) else {
            return;
        };
        let target = self.target.as_ref().expect("target ensured by paint");
        let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        let mut before = Matrix3x2::identity();
        unsafe {
            target.rt.GetTransform(&mut before);
            target.rt.SetTransform(&(place(c) * before));
            target.brush.SetColor(&color(self.palette.surface, alpha));
            for (dx, dy) in PROP_OUTLINE {
                let moved = Vector2::new(origin.X + dx, origin.Y + dy);
                target.rt.DrawTextLayout(moved, &one, &target.brush, options);
            }
            target.brush.SetColor(&color(self.palette.text, alpha));
            target.rt.DrawTextLayout(origin, &one, &target.brush, options);
            target.rt.SetTransform(&before);
        }
    }

    /// The three whistle arcs at `at` (`stories::whistle_arcs`), in the text
    /// colour. Built for the frame: they show for about a second.
    fn paint_whistle(&self, at: (f32, f32), alpha: f32) {
        let target = self.target.as_ref().expect("target ensured by paint");
        for (start, chord, radius, share) in whistle_arcs(at) {
            let arc = || -> Result<ID2D1PathGeometry> {
                unsafe {
                    let path = self.d2d.CreatePathGeometry()?;
                    let sink = path.Open()?;
                    sink.BeginFigure(Vector2::new(start.0, start.1), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: Vector2::new(start.0, start.1 + chord),
                        size: D2D_SIZE_F { width: radius, height: radius },
                        rotationAngle: 0.0,
                        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                        arcSize: D2D1_ARC_SIZE_SMALL,
                    });
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    sink.Close()?;
                    Ok(path)
                }
            };
            let Ok(path) = arc() else {
                continue;
            };
            self.set_color(self.palette.text, alpha * share);
            unsafe {
                target
                    .rt
                    .DrawGeometry(&path, &target.brush, WHISTLE_W, &self.round_cap)
            };
        }
    }

    /// The chosen mascot's mini face on the shrunk notch's place (its top,
    /// `geometry::EYES_H` tall, however far the morph has come), fading in
    /// with `content_alpha`: the coat marks and the edge line fixed to the
    /// island's outline (the current shape's, so they follow a morph that is
    /// not over), then the eyes and the face marks sliding by `pose`'s look
    /// (cut back so all of them stay inside `shape`) and shutting for its
    /// blink, as the mascot's two level lines.
    ///
    /// `edge` false leaves the edge line to the island (Jadi muka draws it
    /// with the fill, so it does not fade with the content).
    fn paint_eyes_pill(
        &self,
        style: Style,
        shape: ShapeRect,
        content_alpha: f32,
        pose: EyesPose,
        edge: bool,
    ) {
        let target = self.target.as_ref().expect("target ensured by paint");
        let alpha = content_alpha.clamp(0.0, 1.0);
        let mut face = peek_face(self.cat.get(), self.palette.surface);
        if !edge {
            face.edge = None;
        }
        let (cx, cy) = eyes_centre(shape);
        let (dx, dy) = eyes_offset_in(style, shape, pose.dx_dip, pose.dy_dip, &face.face_marks);
        if !face.coat_marks.is_empty() || !face.fur.is_empty() || face.edge.is_some() {
            if let Ok(outline) = self.shape_geometry(style, shape) {
                self.push_mask(&outline, 1.0);
                self.robot.paint_peek_marks(
                    &target.rt,
                    &target.brush,
                    eyes_area((cx, cy)),
                    alpha,
                    &face.coat_marks,
                );
                // The corgi's white slides with the eyes and runs off the
                // pill: the outline cuts it.
                self.robot.paint_peek_marks(
                    &target.rt,
                    &target.brush,
                    eyes_area((cx + dx, cy + dy)),
                    alpha,
                    &face.fur,
                );
                if let Some(edge) = face.edge {
                    // Twice the line's width, half of it outside the mask:
                    // exactly 1 dip is left inside.
                    self.set_color(edge, alpha);
                    unsafe { target.rt.DrawGeometry(&outline, &target.brush, 2.0, None) };
                }
                unsafe { target.rt.PopLayer() };
            }
        }
        // Only the eyes and face marks sit under the shape's box: the coat
        // marks, the fur (slid with the eyes) and the edge above run under
        // the outline mask alone, so the Notch's shoulders (outside the box)
        // keep their line.
        unsafe {
            target.rt.PushAxisAlignedClip(
                &d2d_rect(shape_rect(shape)),
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
        let area = eyes_area((cx + dx, cy + dy));
        self.robot
            .paint_eyes(&target.rt, &target.brush, area, alpha, pose.blink, &face);
        unsafe { target.rt.PopAxisAlignedClip() };
    }

    /// Everything drawn until `PopLayer` is at `opacity`: a second layer, so
    /// it may sit inside the panel's own mask layer.
    fn push_opacity(&self, opacity: f32) {
        let target = self.target.as_ref().expect("target ensured by paint");
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: D2D_RECT_F {
                left: -f32::MAX,
                top: -f32::MAX,
                right: f32::MAX,
                bottom: f32::MAX,
            },
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe { target.rt.PushLayer(&params, &target.layer2) };
    }

    /// Jadi muka's line on the island's outline (the played one while a
    /// story winds down), at `alpha`: the pale faces' 1 dip surface-colour
    /// edge, the Black cat's 1.5 dip rim (`peek_face`'s `edge`). Stroked twice
    /// as wide under the outline's mask, so that much is left inside. The
    /// top runs along the screen edge, out of sight.
    fn paint_face_edge(
        &self,
        style: Style,
        shape: ShapeRect,
        played: Option<&ID2D1Geometry>,
        alpha: f32,
    ) {
        let look = self.cat.get();
        let Some(edge) = peek_face(look, self.palette.surface).edge else {
            return;
        };
        let width = if look.rim().is_some() { 1.5 } else { 1.0 };
        self.face_line.set(Some((edge, width, alpha)));
        let outline = match played {
            Some(g) => g.clone(),
            None => match self.island_outline(style, shape) {
                Ok(g) => g,
                Err(_) => return,
            },
        };
        let target = self.target.as_ref().expect("target ensured by paint");
        // Unbounded: the Notch's shoulders reach past the shape's box.
        self.push_face_mask(&outline, None);
        self.stroke_face_edge(&outline, alpha);
        unsafe { target.rt.PopLayer() };
    }

    /// This frame's Jadi muka line (`face_line`, set by `paint_face_edge`)
    /// along `outline`, at most `alpha`, stroked twice as wide, inside a mask
    /// of that outline the caller has pushed. Nothing where the island draws
    /// none.
    fn stroke_face_edge(&self, outline: &ID2D1Geometry, alpha: f32) {
        let Some((edge, width, line_alpha)) = self.face_line.get() else {
            return;
        };
        let alpha = alpha.min(line_alpha);
        let target = self.target.as_ref().expect("target ensured by paint");
        self.set_color(edge, alpha);
        unsafe { target.rt.DrawGeometry(outline, &target.brush, 2.0 * width, None) };
    }

    /// `shape_geometry`, kept while the (style, shape) stays: at rest the
    /// face's mask and edge reuse one geometry frame after frame.
    fn island_outline(&self, style: Style, shape: ShapeRect) -> Result<ID2D1Geometry> {
        let key = (
            style,
            [shape.x, shape.y, shape.w, shape.h, shape.radius].map(f32::to_bits),
        );
        if let Some((k, g)) = self.face_outline.borrow().as_ref()
            && *k == key
        {
            return Ok(g.clone());
        }
        let g = self.shape_geometry(style, shape)?;
        *self.face_outline.borrow_mut() = Some((key, g.clone()));
        Ok(g)
    }

    /// Jadi muka's face on the idle notch in `area` (`face_idle_layout`),
    /// left of `clock_left`, for `robot`'s expression and pose.
    fn paint_face_at(&self, area: Rect, clock_left: Option<f32>, robot: RobotFrame) {
        let Some(ctx) = self.face.get() else {
            return;
        };
        self.paint_face_held(FaceShot {
            ctx,
            area,
            clock_left,
            robot,
        });
    }

    /// The mascot of a narrow closed view: under Jadi muka the face, left of
    /// `content_left` (the title, the lyric line, the ring, the REC dot, the
    /// caption mark, laid out in `face_content`), in the room the face-mode
    /// shape leaves there (`face_area`); otherwise the head in `slot`.
    fn paint_mascot(&self, slot: Rect, robot: RobotFrame, content_left: f32) {
        match self.face.get() {
            Some(ctx) => {
                self.face_clock.set(None);
                self.paint_face_held(FaceShot {
                    ctx,
                    area: face_area(shape_rect(ctx.shape), Some(content_left)),
                    clock_left: Some(content_left),
                    robot,
                });
            }
            None => self.paint_robot(slot, robot),
        }
    }

    /// `shot` now, or held back with the head while the content fades in
    /// (`robot_later`).
    fn paint_face_held(&self, shot: FaceShot) {
        if self.robot_later.get().is_some() {
            self.robot_later.set(Some(Some(Held::Face(shot))));
            return;
        }
        self.paint_face_shot(shot);
    }

    /// The face of `shot` where its view puts it, in full; remembered as the
    /// face a morph out of the view starts from (`face_last`).
    fn paint_face_shot(&self, shot: FaceShot) {
        let at = face_place(shot, self.cat.get().accessory);
        let FaceShot { ctx, clock_left, robot, .. } = shot;
        let pieces = (ctx.kind, 1.0);
        self.paint_face_placed(ctx.style, ctx.shape, at, clock_left, robot, 1.0, pieces);
        self.face_last.set(Some(shot));
    }

    /// One face centred on `at.0` at scale `at.1`, cut to the outline of
    /// `clip` (the island this frame): its look cut back inside `clip` and
    /// left of `clock_left` (`face_pose_in`), the coat and face marks
    /// (`paint_face`) at `alpha`, and the accessory as the face wears it in a
    /// `pieces.0` view (`face_pieces`) at `pieces.1`.
    #[allow(clippy::too_many_arguments)]
    fn paint_face_placed(
        &self,
        style: Style,
        clip: ShapeRect,
        (centre, scale): ((f32, f32), f32),
        clock_left: Option<f32>,
        robot: RobotFrame,
        alpha: f32,
        (kind, pieces_alpha): (ShapeKind, f32),
    ) {
        if scale.is_nan() || scale <= 0.0 || (alpha <= 0.0 && pieces_alpha <= 0.0) {
            return;
        }
        let look = self.cat.get();
        let pose = face_pose_in(
            style, clip, kind, clock_left, centre, scale, robot.expr, look, robot.pose,
        );
        let Ok(outline) = self.island_outline(style, clip) else {
            return;
        };
        let target = self.target.as_ref().expect("target ensured by paint");
        // The calico's patches are larger than the notch.
        self.push_face_mask(&outline, Some(shape_rect(clip)));
        if alpha > 0.0 {
            let _ = self
                .robot
                .paint_face(&target.rt, &target.brush, centre, scale, robot.expr, &pose, look, alpha);
        }
        if pieces_alpha > 0.0 {
            let unit = face_unit(scale);
            let rect = shape_rect(clip);
            let pieces = super::cat_style::face_pieces(look.accessory, kind, rect, centre, unit);
            let _ = self
                .robot
                .paint_face_pieces(&target.rt, &target.brush, &pieces, scale, &pose, look, pieces_alpha);
            // The edge pieces run over the outline: its line goes back on
            // top of them, as the pale faces' edge and the Black cat's rim.
            if pieces.iter().any(|p| p.anchor.hugs_edge()) {
                self.stroke_face_edge(&outline, pieces_alpha);
            }
        }
        unsafe { target.rt.PopLayer() };
    }

    /// Jadi muka shrinking to the eyes' pill, the content's fade `k` of the
    /// way (`frame.transit.content_alpha`, the morph's own progress): the
    /// face slides from where its view had it to the pill's centre and
    /// scales to the pill's size, its accessory and the idle clock fading
    /// out, then hands over to the pill's own marks (`face_to_pill`). With
    /// no face to start from (a notice or the panel shrank), the pill fades
    /// in as ever. Once there, nothing is left to fade out of it later.
    fn paint_face_to_pill(&self, style: Style, shape: ShapeRect, frame: &Frame) {
        let k = frame.transit.content_alpha.clamp(0.0, 1.0);
        let from = self.face_last.get().filter(|_| k < 1.0);
        let pill_alpha = match from {
            Some(last) => {
                let place = face_place(last, self.cat.get().accessory);
                let m = face_to_pill(place, eyes_centre(shape), k);
                if let (Some(area), Some(time)) = (self.face_clock.get(), &frame.clock) {
                    let target = self.target.as_ref().expect("target ensured by paint");
                    let r = d2d_rect(shape_rect(shape));
                    unsafe { target.rt.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
                    self.paint_clock(style, shape, None, time, area, m.pieces);
                    unsafe { target.rt.PopAxisAlignedClip() };
                }
                let robot = RobotFrame {
                    pose: Pose {
                        blink: frame.eyes_pose.blink,
                        ..last.robot.pose
                    },
                    ..last.robot
                };
                let pieces = (last.ctx.kind, m.pieces);
                let at = (m.centre, m.scale);
                self.paint_face_placed(style, shape, at, None, robot, m.marks, pieces);
                m.pill
            }
            None => k,
        };
        self.paint_eyes_pill(style, shape, pill_alpha, frame.eyes_pose, false);
        if k >= 1.0 {
            self.forget_face();
        }
    }

    /// Jadi muka coming back from the eyes' pill into `shot`'s view, the
    /// content's fade `k` of the way: `paint_face_to_pill` run backwards, the
    /// face growing out of the pill's place into its own.
    fn paint_face_from_pill(&self, shot: FaceShot, k: f32, frame: &Frame) {
        let FaceShot { ctx, clock_left, robot, .. } = shot;
        let place = face_place(shot, self.cat.get().accessory);
        let m = face_to_pill(place, eyes_centre(ctx.shape), 1.0 - k.clamp(0.0, 1.0));
        self.paint_eyes_pill(ctx.style, ctx.shape, m.pill, frame.eyes_pose, false);
        let (at, pieces) = ((m.centre, m.scale), (ctx.kind, m.pieces));
        self.paint_face_placed(ctx.style, ctx.shape, at, clock_left, robot, m.marks, pieces);
        self.face_last.set(Some(shot));
    }

    /// No face drawn: nothing to fade out of this frame later.
    fn forget_face(&self) {
        self.face_last.set(None);
        self.face_clock.set(None);
    }

    /// Everything drawn until `PopLayer` is cut to `outline`, on the
    /// target's clip layer: it nests in the content's clip and fade layers
    /// (and a story's mask) as a `Draw::Clipped` does. `ink` bounds the layer
    /// (`push_fade`); `None`: no bound.
    fn push_face_mask(&self, outline: &ID2D1Geometry, ink: Option<Rect>) {
        let target = self.target.as_ref().expect("target ensured by paint");
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: layer_bounds(ink),
            geometricMask: ManuallyDrop::new(Some(outline.clone())),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe { target.rt.PushLayer(&params, &target.clip) };
        // The layer keeps its own reference while pushed.
        drop(ManuallyDrop::into_inner(params.geometricMask));
    }

    /// The shape a narrow closed view lays its content out in: under Jadi
    /// muka the face-mode `shape` less the face's room and, with the
    /// earcups, the right earcup's and unread dot's (`face_content_wearing`),
    /// else `shape` itself.
    pub(super) fn face_content(&self, shape: ShapeRect) -> ShapeRect {
        match self.face.get() {
            Some(ctx) => face_content_wearing(shape, ctx.kind, self.cat.get().accessory),
            None => shape,
        }
    }

    /// Bata filling the square `area`.
    fn paint_robot(&self, area: Rect, robot: RobotFrame) {
        if self.robot_later.get().is_some() {
            self.robot_later.set(Some(Some(Held::Head(area, robot))));
            return;
        }
        self.paint_robot_at(area, robot, 1.0);
    }

    /// `paint_robot` at `alpha`, now (a story's head is never held back for
    /// a fade).
    fn paint_robot_at(&self, area: Rect, robot: RobotFrame, alpha: f32) {
        let target = self.target.as_ref().expect("target ensured by paint");
        // A coat that would not read gets a thin edge round its silhouette
        // (the painters stroke it): on glass in the polarity's ink, on a
        // see-through island or under Gradasi (`halo_strength`) in black,
        // fading with the opacity and a story's share.
        let look = self.cat.get();
        let strength = self.halo_strength();
        let edge = match (self.glass_behind.get(), self.glass_polarity.get()) {
            (Some(behind), Some(p)) if notch_colour::needs_glass_edge(look.drawn_head_rgb(), behind) => {
                Some((p.ink(), GLASS_EDGE_ALPHA))
            }
            _ if strength > 0.0 => Some((0x000000, GLASS_EDGE_ALPHA * strength)),
            _ => None,
        };
        self.robot.set_edge(edge);
        self.robot.paint(
            &target.rt,
            &target.brush,
            area,
            robot.expr,
            robot.pose,
            alpha * self.mascot_alpha,
            look,
        );
        self.robot.set_edge(None);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_compact(
        &mut self,
        style: Style,
        shape: ShapeRect,
        media: &MediaInfo,
        now: Instant,
        progress: Option<Progress>,
        robot: Option<RobotFrame>,
        eq: Option<[f32; BAR_COUNT]>,
    ) -> Result<()> {
        // Jadi muka lays the title out where it is without the face's room.
        let content = self.face_content(shape);
        let layout = match robot {
            Some(_) => compact_layout_robot(content),
            None => compact_layout(content),
        };
        if let Some(line) = progress.and_then(|p| compact_progress(style, shape, p)) {
            let radius = PROGRESS_LINE_H / 2.0;
            self.set_color(self.palette.track, 1.0);
            self.fill_round(line.track, radius);
            if line.fill.w > 0.0 {
                self.set_color(self.palette.accent, 1.0);
                self.fill_round(line.fill, radius);
            }
        }
        // The robot takes the album art's place, as in the design.
        match robot {
            // The face nods instead of singing notes.
            Some(r) if self.face.get().is_some() => self.paint_mascot(layout.art, r, layout.text.x),
            Some(r) => self.paint_robot(layout.art, note_placed(r, layout.art, shape)),
            None => self.paint_art(layout.art, radius::ART, media.art.as_deref(), false)?,
        }
        // The song, as in the design; the artist when the player gives no title.
        let label = if media.title.is_empty() {
            &media.artist
        } else {
            &media.title
        };
        let target = self.target.as_ref().expect("target ensured by paint");
        self.text(label, &self.fonts.compact, layout.text, 1.0);
        // Every bar's frequency × 10 s is a whole number of cycles, so the
        // clock can wrap at 10 s without a jump and stays precise for f32.
        let t = (now.saturating_duration_since(self.epoch).as_secs_f64() % 10.0) as f32;
        let heights = eq.unwrap_or_else(|| equalizer_heights(t, media.playing));
        unsafe { target.brush.SetColor(&color(self.palette.accent, 1.0)) };
        for (i, h) in heights.into_iter().enumerate() {
            let bar = Rect {
                x: layout.bars.x + i as f32 * (BAR_W + BAR_GAP),
                y: layout.bars.bottom() - h,
                w: BAR_W,
                h,
            };
            self.shadow_bar(bar, 1.0);
            unsafe { target.brush.SetColor(&color(self.palette.accent, 1.0)) };
            self.fill_round(bar, 1.0);
        }
        Ok(())
    }

    /// How wide the lyric line `text` is drawn, in logical px; `None` for an
    /// empty or blank line, which shows the rest sign instead. Measured
    /// through the same layout as the draw (tabular figures, tracking).
    pub fn lyric_text_width(&self, text: &str) -> Option<f32> {
        (!text.trim().is_empty()).then(|| self.text_width(text, &self.fonts.lyric))
    }

    /// The current lyric line: centred when it fits its box (the notch is
    /// sized to it), else from the box's left edge, shifted left by its
    /// `scroll` and faded at the right. While lines change, the old one
    /// fades out rising and the new one fades in from below.
    fn paint_lyric(
        &self,
        shape: ShapeRect,
        lyric: Option<&ShownLine>,
        (scroll, prev_scroll): (f32, f32),
        robot: Option<RobotFrame>,
    ) {
        let content = self.face_content(shape);
        let area = match robot {
            Some(r) => {
                let (slot, area) = lyric_layout_robot(content);
                match self.face.get() {
                    Some(_) => self.paint_mascot(slot, r, area.x),
                    None => self.paint_robot(slot, note_placed(r, slot, shape)),
                }
                area
            }
            None => lyric_layout(content),
        };
        let Some(lyric) = lyric else { return };
        let t = lyric.fade.clamp(0.0, 1.0);
        // Smoothstep: the lines settle gently instead of stopping dead.
        let eased = t * t * (3.0 - 2.0 * t);
        if let Some(prev) = lyric.prev.filter(|_| t < 1.0) {
            let up = Rect {
                y: area.y - LYRIC_RISE * eased,
                ..area
            };
            self.lyric_line(prev, up, area, prev_scroll, 1.0 - t);
        }
        let rising = Rect {
            y: area.y + LYRIC_RISE * (1.0 - eased),
            ..area
        };
        self.lyric_line(lyric.text, rising, area, scroll, t);
    }

    /// One lyric line in `area` (`clip`: the box at rest, which the rising
    /// line may leave vertically). Never trimmed: a line wider than its box
    /// is laid out whole, clipped to the box and faded at the right.
    fn lyric_line(&self, text: &str, area: Rect, clip: Rect, scroll: f32, alpha: f32) {
        if text.trim().is_empty() {
            self.text(LYRIC_REST, &self.fonts.lyric_rest, area, alpha * 0.85);
            return;
        }
        if area.w <= 0.0 {
            return;
        }
        let target = self.target.as_ref().expect("target ensured by paint");
        let wide: Vec<u16> = text.encode_utf16().collect();
        // As wide as `text_width` measures, so the draw matches the measure.
        let Ok(layout) = self.layout(&wide, &self.fonts.lyric, MEASURE_W, area.h) else {
            return;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if unsafe { layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING) }.is_err()
            || unsafe { layout.GetMetrics(&mut metrics) }.is_err()
        {
            return;
        }
        let text_w = metrics.widthIncludingTrailingWhitespace;
        let (ink, options) = (self.palette.text, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        if !lyric_overflow(text_w, area.w) {
            // Centred; a box held wider than the line (hysteresis) centres it too.
            let x = area.x + (area.w - text_w) / 2.0;
            self.text_legible(Vector2::new(x, area.y), &layout, options, ink, alpha);
            return;
        }
        // How much of the line is still hidden past the box sets how strong
        // the fade is: full while a fade's width or more is, none once the
        // end has come into the box.
        let hidden = area.x - scroll + text_w - area.right();
        let fade = (hidden / LYRIC_FADE_W).clamp(0.0, 1.0);
        let opacity = (fade > 0.0).then(|| self.fade_brush(clip, fade)).flatten();
        let params = D2D1_LAYER_PARAMETERS {
            // The box across, the shape (clipped outside) up and down.
            contentBounds: D2D_RECT_F {
                left: clip.x,
                top: clip.y - LYRIC_RISE * 2.0,
                right: clip.right(),
                bottom: clip.bottom() + LYRIC_RISE * 2.0,
            },
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(opacity),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe { target.rt.PushLayer(&params, &target.layer) };
        self.text_legible(
            Vector2::new(area.x - scroll, area.y),
            &layout,
            options,
            ink,
            alpha,
        );
        unsafe { target.rt.PopLayer() };
        // The layer kept its own reference while pushed.
        drop(ManuallyDrop::into_inner(params.opacityBrush));
    }

    /// An opacity brush over `area`: opaque, then over the last
    /// `LYRIC_FADE_W` px down to `1 - strength` at the right edge.
    fn fade_brush(&self, area: Rect, strength: f32) -> Option<ID2D1Brush> {
        let target = self.target.as_ref().expect("target ensured by paint");
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: color(0, 1.0),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: color(0, 1.0 - strength),
            },
        ];
        unsafe {
            let stops = target
                .rt
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .ok()?;
            let brush = target
                .rt
                .CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: Vector2::new(area.right() - LYRIC_FADE_W, area.y),
                        endPoint: Vector2::new(area.right(), area.y),
                    },
                    None,
                    &stops,
                )
                .ok()?;
            brush.cast().ok()
        }
    }

    /// Badge, title over body, and the chip naming what a click does
    /// (`notice_action`): a reminder is then done, a pomodoro phase waiting
    /// to start starts (in that phase's colour).
    fn paint_notice(
        &mut self,
        shape: ShapeRect,
        notice: &Notice,
        pomo: &Pomodoro,
        robot: Option<RobotFrame>,
        thumb: Option<NoticeThumb>,
        toast_logo: Option<ToastLogoView>,
        close: Option<NoticeCloseView>,
    ) -> Result<()> {
        let p = self.palette;
        let next = pomo.phase();
        // A closable notice always leaves the ✕'s room at its right end,
        // shown or not, so nothing moves when the pointer arrives.
        let closable = notice_closable(notice);
        let action = notice_action(&notice.kind, pomo.status()).map(|key| {
            let fill = match notice.kind {
                NoticeKind::Pomodoro => p.phase(next),
                _ => p.accent,
            };
            (key, fill, p.on_accent)
        });
        let action_w = action.map(|_| notice_action_w(&notice.kind));
        // A notice made from a real toast adds the app's name above the title.
        let toast = match &notice.kind {
            NoticeKind::App {
                toast: Some(origin),
                ..
            } => Some(origin),
            _ => None,
        };
        let (layout, eyebrow) = match toast {
            Some(_) => {
                let l = toast_notice_layout_with(shape, action_w, closable);
                (
                    NoticeLayout {
                        badge: l.badge,
                        title: l.title,
                        body: l.body,
                        action: l.action,
                    },
                    Some(l.eyebrow),
                )
            }
            None => (notice_layout_with(shape, action_w, closable), None),
        };
        let badge = badge_style(notice, &p, next);
        // A copied image or a saved video: its thumbnail takes the badge
        // spot, never Bata.
        let thumb_drawn = match thumb {
            Some(NoticeThumb::Clip(view)) => self.paint_clip_notice_thumb(layout.badge, view)?,
            Some(NoticeThumb::Video(view)) => self.paint_video_notice_thumb(layout.badge, view)?,
            None => false,
        };
        match robot {
            _ if thumb_drawn => {}
            // The island's own notices: Bata (40 px) instead of the badge.
            Some(r) => self.paint_robot(layout.badge, r),
            None => {
                self.set_color(badge.fill, badge.alpha);
                self.fill_round(layout.badge, radius::BADGE);
                let logo_drawn = match toast_logo {
                    Some(view) if toast.is_some() => self.paint_toast_logo(layout.badge, view)?,
                    _ => false,
                };
                // The badge has its own fill: no shadow on what it holds.
                self.solid_ink(|| match badge.icon {
                    _ if logo_drawn => {}
                    // Line only: the duotone would vanish on a tint of its own colour.
                    Some(icon) => self.icon_colored(icon, layout.badge, 20.0, badge.ink, 1.0, None),
                    None => {
                        let letter = badge_letter(&notice.source);
                        self.text_colored(&letter, &self.fonts.badge, layout.badge, badge.ink, 1.0);
                    }
                });
            }
        }
        if let (Some(origin), Some(area)) = (toast, eyebrow) {
            let line = toast_eyebrow(&notice.source, origin.site.as_deref());
            self.text_colored(&line, &self.fonts.micro, area, p.secondary, 1.0);
        }
        self.text(&notice.title, &self.fonts.title, layout.title, 1.0);
        self.text_colored(
            &notice.body,
            &self.fonts.small,
            layout.body,
            p.secondary,
            1.0,
        );
        if let (Some(chip), Some((key, fill, ink))) = (layout.action, action) {
            self.set_color(fill, 1.0);
            self.fill_round(chip, chip.h / 2.0);
            let label = i18n::tr(key);
            self.solid_ink(|| {
                self.text_colored(label, &self.fonts.button_center, chip, ink, 1.0);
            });
            // The due reminder's "Selesai" is its own hit: the rect just
            // painted, so drawing and hit-testing cannot drift.
            if matches!(notice.kind, NoticeKind::Reminder { .. }) {
                self.regions.regions = reminder_done_regions(chip);
            }
            // So are the saved recording's chips.
            if let NoticeKind::RecSaved { offer, .. } = notice.kind {
                self.regions.regions = rec_saved_regions(chip, offer);
            }
        }
        if closable && let Some(close) = close.filter(|c| c.alpha > 0.0) {
            self.paint_notice_close(shape, close);
        }
        Ok(())
    }

    /// The notice's ✕: a `NOTICE_CLOSE_DISC` circle on `raised` (`raised_hi`
    /// while the pointer is on it) with the glyph in the text colour, both at
    /// the fade's alpha. Its click region is registered here, only because it
    /// is painted, so drawing and hit testing cannot drift.
    fn paint_notice_close(&mut self, shape: ShapeRect, close: NoticeCloseView) {
        let p = self.palette;
        let hit = notice_close_rect(shape);
        let alpha = close.alpha.clamp(0.0, 1.0);
        let disc = Rect {
            x: hit.x + (hit.w - NOTICE_CLOSE_DISC) / 2.0,
            y: hit.y + (hit.h - NOTICE_CLOSE_DISC) / 2.0,
            w: NOTICE_CLOSE_DISC,
            h: NOTICE_CLOSE_DISC,
        };
        self.set_color(if close.hot { p.raised_hi } else { p.raised }, alpha);
        self.fill_round(disc, NOTICE_CLOSE_DISC / 2.0);
        self.solid_ink(|| {
            self.icon_colored(Icon::X, disc, NOTICE_CLOSE_GLYPH, p.text, alpha, None);
        });
        self.regions.regions.extend(notice_close_regions(hit));
    }

    /// The update offer: the badge (or Bata), the title over the body, and two
    /// chips at the right, "Nanti" (quiet) then "Update" (accent). Both are
    /// hit regions (`Hit::UpdateLater`, `Hit::UpdateNow`); the text stops
    /// short of them. A sticky note's reminder is the same shape with
    /// "Tunda 10 mnt" and "Buka" (`Hit::StickySnooze`, `Hit::StickyOpen`).
    fn paint_update_offer(
        &mut self,
        shape: ShapeRect,
        notice: &Notice,
        robot: Option<RobotFrame>,
    ) -> Result<()> {
        let p = self.palette;
        let widths = notice_chip_widths(&notice.kind, PomoStatus::Idle);
        let (layout, chips) = notice_actions_layout(shape, &widths);
        let badge = badge_style(notice, &p, Phase::Focus);
        match robot {
            Some(r) => self.paint_robot(layout.badge, r),
            None => {
                self.set_color(badge.fill, badge.alpha);
                self.fill_round(layout.badge, radius::BADGE);
                self.solid_ink(|| {
                    if let Some(icon) = badge.icon {
                        self.icon_colored(icon, layout.badge, 20.0, badge.ink, 1.0, None);
                    }
                });
            }
        }
        self.text(&notice.title, &self.fonts.title, layout.title, 1.0);
        self.text_colored(
            &notice.body,
            &self.fonts.small,
            layout.body,
            p.secondary,
            1.0,
        );
        let &[later, update] = chips.as_slice() else {
            return Ok(());
        };
        let chip = |rect: Rect, key: Key, fill: u32, ink: u32| {
            self.set_color(fill, 1.0);
            self.fill_round(rect, rect.h / 2.0);
            self.solid_ink(|| {
                self.text_colored(
                    i18n::text(i18n::lang(), key),
                    &self.fonts.button_center,
                    rect,
                    ink,
                    1.0,
                );
            });
        };
        if matches!(notice.kind, NoticeKind::StickyReminder { .. }) {
            chip(later, Key::StickySnooze, p.raised_hi, p.text);
            chip(update, Key::Open, p.accent, p.on_accent);
            self.regions.regions = sticky_reminder_regions(later, update);
            return Ok(());
        }
        chip(later, Key::UpdateLater, p.raised_hi, p.text);
        chip(update, Key::UpdateButton, p.accent, p.on_accent);
        self.regions.regions = update_offer_regions(later, update);
        Ok(())
    }

    /// A busy toast's logo (or its letter tile) in the slot square `area`,
    /// at `alpha`: the whole picture contained and rounded like the notice's
    /// badge, scaled to the slot's size.
    fn paint_slot_logo(&self, area: Rect, alpha: f32, badge: ToastBadgeView) -> Result<()> {
        let faded = alpha < 1.0;
        if faded {
            self.push_opacity(alpha.clamp(0.0, 1.0));
        }
        let painted = self.paint_toast_badge(area, badge);
        if faded {
            let target = self.target.as_ref().expect("target ensured by paint");
            unsafe { target.rt.PopLayer() };
        }
        painted
    }

    /// The badge in `area` (a 20 or 16 dip square): the logo contained with
    /// the notice badge's corner scaled to `area`, or the letter tile
    /// (`notif::tile`) when there is no logo or its pixels are unreadable.
    pub(super) fn paint_toast_badge(&self, area: Rect, badge: ToastBadgeView) -> Result<()> {
        // `radius::BADGE` is for the notice's 40 dip badge.
        let corner = radius::BADGE * area.w / super::geometry::ROBOT_NOTICE;
        if let Some(view) = badge.logo
            && let Some(bitmap) = self.notif_logo(view.key, view.thumb)?
        {
            let target = self.target.as_ref().expect("target ensured by paint");
            unsafe {
                let D2D_SIZE_F { width, height } = bitmap.GetSize();
                let placed = shot_fit(area, width, height);
                let k = placed.w / width.max(1.0);
                let transform = Matrix3x2 {
                    M11: k,
                    M12: 0.0,
                    M21: 0.0,
                    M22: k,
                    M31: placed.x,
                    M32: placed.y,
                };
                let brush = target.rt.CreateBitmapBrush(&bitmap, None, None)?;
                brush.SetTransform(&transform);
                let brush: ID2D1Brush = brush.cast()?;
                let r = corner.min(placed.w / 2.0).min(placed.h / 2.0);
                target.rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: d2d_rect(placed),
                        radiusX: r,
                        radiusY: r,
                    },
                    &brush,
                );
            }
            return Ok(());
        }
        self.set_color(crate::notif::tile::tile_color(badge.source), 1.0);
        self.fill_round(area, corner);
        let letter = crate::notif::tile::tile_letter(badge.source);
        self.solid_ink(|| {
            self.text_colored(
                &letter,
                &self.fonts.small_center_bold,
                area,
                self.palette.text,
                1.0,
            );
        });
        Ok(())
    }

    /// A toast's app logo inside the badge: contained (the whole picture,
    /// centred) with rounded corners, over the plate the caller filled. Its
    /// bitmap is the Notifikasi page's cache entry (`notif_logos`), capped so
    /// many apps between page paints cannot grow it. False when the pixels
    /// are unreadable: the caller draws the letter.
    fn paint_toast_logo(&self, area: Rect, view: ToastLogoView) -> Result<bool> {
        /// Bitmaps the cache keeps once the notch added one.
        const KEEP: usize = 16;
        let Some(bitmap) = self.notif_logo(view.key, view.thumb)? else {
            return Ok(false);
        };
        {
            let mut cache = self.notif_logos.borrow_mut();
            while cache.len() > KEEP {
                cache.remove(0);
            }
        }
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            let D2D_SIZE_F { width, height } = bitmap.GetSize();
            let placed = shot_fit(area, width, height);
            let k = placed.w / width.max(1.0);
            let transform = Matrix3x2 {
                M11: k,
                M12: 0.0,
                M21: 0.0,
                M22: k,
                M31: placed.x,
                M32: placed.y,
            };
            let brush = target.rt.CreateBitmapBrush(&bitmap, None, None)?;
            brush.SetTransform(&transform);
            let brush: ID2D1Brush = brush.cast()?;
            let r = radius::BADGE.min(placed.w / 2.0).min(placed.h / 2.0);
            target.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: d2d_rect(placed),
                    radiusX: r,
                    radiusY: r,
                },
                &brush,
            );
        }
        Ok(true)
    }

    /// A copied image's thumbnail in the notice's badge spot: cover-cropped
    /// (the short side fills the square, the long one is centred) with the
    /// badge's rounded corners. Its bitmap is the Clipboard page's cache entry
    /// (`clip_thumbs`), kept to a few so copies without the panel ever opening
    /// do not pile up.
    /// False when the pixels are unreadable: the caller draws the badge.
    fn paint_clip_notice_thumb(&self, area: Rect, view: ClipNoticeView) -> Result<bool> {
        /// Bitmaps the cache keeps after a notice (the page refills what it needs).
        const KEEP: usize = 8;
        let Some(bitmap) = self.clip_thumb(view.id, view.thumb)? else {
            return Ok(false);
        };
        {
            let mut cache = self.clip_thumbs.borrow_mut();
            while cache.len() > KEEP {
                cache.remove(0);
            }
        }
        self.fill_badge_cover(area, &bitmap)?;
        Ok(true)
    }

    /// A saved video's thumbnail in the notice's badge spot, cover-cropped
    /// like a copied image's. Its bitmap is made once per video and kept
    /// until the next one's (`video_thumb`).
    /// False when the pixels are unreadable: the caller draws Bata or the
    /// badge.
    fn paint_video_notice_thumb(&self, area: Rect, view: VideoThumbView) -> Result<bool> {
        let cached = self
            .video_thumb
            .borrow()
            .as_ref()
            .filter(|(id, _)| *id == view.id)
            .map(|(_, b)| b.clone());
        let bitmap = match cached {
            Some(bitmap) => bitmap,
            None => {
                let Some(bitmap) = self.thumb_bitmap(view.thumb)? else {
                    return Ok(false);
                };
                *self.video_thumb.borrow_mut() = Some((view.id, bitmap.clone()));
                bitmap
            }
        };
        self.fill_badge_cover(area, &bitmap)?;
        Ok(true)
    }

    /// `bitmap` cover-cropped into the badge spot `area` (the short side
    /// fills the square, the long one is centred) with the badge's rounded
    /// corners.
    fn fill_badge_cover(&self, area: Rect, bitmap: &ID2D1Bitmap) -> Result<()> {
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            let D2D_SIZE_F { width, height } = bitmap.GetSize();
            let k = (area.w / width.max(1.0)).max(area.h / height.max(1.0));
            let transform = Matrix3x2 {
                M11: k,
                M12: 0.0,
                M21: 0.0,
                M22: k,
                M31: area.x + (area.w - width * k) / 2.0,
                M32: area.y + (area.h - height * k) / 2.0,
            };
            let brush = target.rt.CreateBitmapBrush(bitmap, None, None)?;
            brush.SetTransform(&transform);
            let brush: ID2D1Brush = brush.cast()?;
            target.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: d2d_rect(area),
                    radiusX: radius::BADGE,
                    radiusY: radius::BADGE,
                },
                &brush,
            );
        }
        Ok(())
    }

    /// The screenshot preview (keputusan-v3.1 p6): the thumbnail at the
    /// left (a click opens the file), Bata or the Camera badge with the
    /// title and two meta lines, and Salin lagi / Simpan / Hapus stacked
    /// at the right. Its targets go in the hit regions.
    fn paint_shot(
        &mut self,
        shape: ShapeRect,
        notice: &Notice,
        view: ShotView,
        robot: Option<RobotFrame>,
    ) -> Result<()> {
        let p = self.palette;
        let lang = i18n::lang();
        let l = shot_layout(shape);
        // The picture, whole, on a raised tile (`.shot`).
        self.set_color(p.raised, 1.0);
        self.fill_round(l.thumb, SHOT_THUMB_RADIUS);
        if let Some(bitmap) = self.shot_bitmap(view.id, view.thumb)? {
            let target = self.target.as_ref().expect("target ensured by paint");
            unsafe {
                let D2D_SIZE_F { width, height } = bitmap.GetSize();
                let fit = shot_fit(l.thumb, width, height);
                let k = fit.w / width.max(1.0);
                let transform = Matrix3x2 {
                    M11: k,
                    M12: 0.0,
                    M21: 0.0,
                    M22: k,
                    M31: fit.x,
                    M32: fit.y,
                };
                let brush = target.rt.CreateBitmapBrush(&bitmap, None, None)?;
                brush.SetTransform(&transform);
                let brush: ID2D1Brush = brush.cast()?;
                let r = SHOT_THUMB_RADIUS.min(fit.w / 2.0).min(fit.h / 2.0);
                target.rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: d2d_rect(fit),
                        radiusX: r,
                        radiusY: r,
                    },
                    &brush,
                );
            }
        }
        match robot {
            Some(r) => self.paint_robot(l.robot, r),
            None => {
                let badge = badge_style(notice, &p, crate::pomodoro::Phase::Focus);
                self.set_color(badge.fill, badge.alpha);
                self.fill_round(l.robot, radius::BADGE * l.robot.w / 40.0);
                if let Some(icon) = badge.icon {
                    self.solid_ink(|| {
                        self.icon_colored(icon, l.robot, 14.0, badge.ink, 1.0, None);
                    });
                }
            }
        }
        self.text(&notice.title, &self.fonts.title, l.title, 1.0);
        let size = i18n::shot_size(lang, view.w, view.h, view.bytes);
        self.text_colored(&size, &self.fonts.small, l.meta[0], p.secondary, 1.0);
        let note = i18n::text(lang, i18n::Key::ShotCopiedNote);
        self.text_colored(note, &self.fonts.small, l.meta[1], p.secondary, 1.0);
        // `.act`, `.act.pri` and `.act.dng`.
        let buttons = [
            (Icon::Copy, i18n::Key::ShotCopyAgain, p.raised, 1.0, p.text),
            (
                Icon::Download,
                i18n::Key::ShotKeep,
                p.accent,
                1.0,
                p.on_accent,
            ),
            (
                Icon::Trash,
                i18n::Key::ShotDelete,
                theme::SOFT_RED,
                0.14,
                theme::SOFT_RED,
            ),
        ];
        for (r, (icon, key, fill, alpha, ink)) in l.buttons.into_iter().zip(buttons) {
            self.set_color(fill, alpha);
            self.fill_round(r, r.h / 2.0);
            let glyph = Rect {
                x: r.x + SHOT_BUTTON_PAD,
                w: 13.0,
                ..r
            };
            let label = Rect {
                x: glyph.right() + 6.0,
                w: (r.right() - glyph.right() - 6.0 - SHOT_BUTTON_PAD).max(0.0),
                ..r
            };
            // The buttons keep their own fills.
            self.solid_ink(|| {
                self.icon_colored(icon, glyph, 13.0, ink, 1.0, None);
                self.text_colored(i18n::text(lang, key), &self.fonts.button, label, ink, 1.0);
            });
        }
        self.regions.regions = shot_regions(&l, view.id);
        Ok(())
    }

    /// The preview's thumbnail as a bitmap of this target, made once per
    /// screenshot.
    fn shot_bitmap(&self, id: u64, thumb: &Thumb) -> Result<Option<ID2D1Bitmap>> {
        if let Some((cached, b)) = self.shot_thumb.borrow().as_ref()
            && *cached == id
        {
            return Ok(Some(b.clone()));
        }
        let bitmap = self.thumb_bitmap(thumb)?;
        *self.shot_thumb.borrow_mut() = bitmap.clone().map(|b| (id, b));
        Ok(bitmap)
    }

    /// `thumb`'s opaque BGRA pixels as a bitmap of this target; `None` for
    /// an empty or malformed one.
    fn thumb_bitmap(&self, thumb: &Thumb) -> Result<Option<ID2D1Bitmap>> {
        self.bgra_bitmap(thumb.w, thumb.h, &thumb.bgra)
    }

    /// `w` x `h` opaque BGRA pixels as a bitmap of this target, one pixel to
    /// a dip; `None` for an empty or malformed buffer.
    fn bgra_bitmap(&self, w: u32, h: u32, bgra: &[u8]) -> Result<Option<ID2D1Bitmap>> {
        if w == 0 || h == 0 || bgra.len() != (w * h * 4) as usize {
            return Ok(None);
        }
        let target = self.target.as_ref().expect("target ensured by paint");
        use windows::Win32::Graphics::Direct2D::Common::{D2D_SIZE_U, D2D1_PIXEL_FORMAT};
        let props = windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let bitmap = unsafe {
            target.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: w,
                    height: h,
                },
                Some(bgra.as_ptr().cast()),
                w * 4,
                &props,
            )?
        };
        Ok(Some(bitmap))
    }

    /// Album art in a rounded square; a music-note tile when absent or undecodable.
    /// `whole` (the Music page): a wide or tall picture shows whole over a blurred
    /// copy of itself; otherwise the art is cropped to fill the square.
    fn paint_art(
        &mut self,
        area: Rect,
        radius: f32,
        bytes: Option<&[u8]>,
        whole: bool,
    ) -> Result<()> {
        let pixels = (area.w.min(area.h) * self.scale).ceil().max(1.0) as u32;
        let kind = if whole { ArtKind::Fit } else { ArtKind::Crop };
        let bitmap = match bytes {
            Some(bytes) => self.art_bitmap(bytes, pixels, kind)?,
            None => None,
        };
        let (Some(bytes), Some(bitmap)) = (bytes, bitmap) else {
            self.set_color(self.palette.placeholder, 1.0);
            self.fill_round(area, radius);
            self.solid_ink(|| self.icon(Icon::Music, area, 16.0, SECONDARY_ALPHA, true));
            return Ok(());
        };
        let D2D_SIZE_F { width, height } = unsafe { bitmap.GetSize() };
        let px = unsafe { bitmap.GetPixelSize() };
        let rounded = D2D1_ROUNDED_RECT {
            rect: d2d_rect(area),
            radiusX: radius,
            radiusY: radius,
        };
        if !(whole && drawn_whole((px.width, px.height), pixels)) {
            let brush = self.art_brush(&bitmap, &cover_transform(area, width, height))?;
            let target = self.target.as_ref().expect("target ensured by paint");
            unsafe { target.rt.FillRoundedRectangle(&rounded, &brush) };
            return Ok(());
        }
        match self.art_bitmap(bytes, BLUR_SIDE, ArtKind::Blurred)? {
            Some(copy) => {
                let D2D_SIZE_F {
                    width: cw,
                    height: ch,
                } = unsafe { copy.GetSize() };
                let brush = self.art_brush(&copy, &cover_transform(area, cw, ch))?;
                let target = self.target.as_ref().expect("target ensured by paint");
                unsafe { target.rt.FillRoundedRectangle(&rounded, &brush) };
            }
            None => {
                self.set_color(self.palette.placeholder, 1.0);
                self.fill_round(area, radius);
            }
        }
        let at = whole_rect(area, width, height, self.scale);
        // Made before the clip goes on, so no `?` can return with the clip still pushed.
        let brush = self.art_brush(&bitmap, &cover_transform(at, width, height))?;
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            // The rounded fill clipped to the picture: inside the corners, never smeared past its edges.
            target
                .rt
                .PushAxisAlignedClip(&d2d_rect(at), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            target.rt.FillRoundedRectangle(&rounded, &brush);
            target.rt.PopAxisAlignedClip();
        }
        Ok(())
    }

    /// Places `bitmap` via `transform` so `FillRoundedRectangle` clips to the corners.
    fn art_brush(&self, bitmap: &ID2D1Bitmap, transform: &Matrix3x2) -> Result<ID2D1Brush> {
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            let brush = target.rt.CreateBitmapBrush(bitmap, None, None)?;
            brush.SetTransform(transform);
            brush.cast()
        }
    }

    /// The cached bitmap for these bytes at `pixels` device px and `kind`,
    /// decoding only when the art, size, kind or DPI changed.
    fn art_bitmap(
        &mut self,
        bytes: &[u8],
        pixels: u32,
        kind: ArtKind,
    ) -> Result<Option<ID2D1Bitmap>> {
        let key = art_key(bytes);
        if let Some(bitmap) = art_lookup(&mut self.art, &key, pixels, kind) {
            return Ok(bitmap);
        }
        let bitmap = self.decode_art(bytes, pixels, kind).ok();
        art_store(&mut self.art, key, pixels, kind, bitmap.clone());
        Ok(bitmap)
    }

    fn decode_art(&self, bytes: &[u8], pixels: u32, kind: ArtKind) -> Result<ID2D1Bitmap> {
        let target = self.target.as_ref().expect("target ensured by paint");
        unsafe {
            // The stream borrows `bytes`; everything reading it is done before returning.
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = self.wic.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0u32, 0u32);
            frame.GetSize(&mut w, &mut h)?;
            let (tw, th) = art_decode_size(w, h, pixels, kind == ArtKind::Fit);
            let source: IWICBitmapSource = match art_scaler((w, h), (tw, th)) {
                Some(mode) => {
                    let scaler = self.wic.CreateBitmapScaler()?;
                    scaler.Initialize(&frame, tw, th, mode)?;
                    scaler.cast()?
                }
                None => frame.cast()?,
            };
            let converter = self.wic.CreateFormatConverter()?;
            converter.Initialize(
                &source,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )?;
            if kind == ArtKind::Blurred {
                let mut px = vec![0u8; (tw * th * 4) as usize];
                converter.CopyPixels(std::ptr::null(), tw * 4, &mut px)?;
                blurred_copy(&mut px, tw, th);
                return self
                    .bgra_bitmap(tw, th, &px)?
                    .ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL));
            }
            target.rt.CreateBitmapFromWicBitmap(&converter, None)
        }
    }

    /// Notch outline: square top corners extended by inward-curved shoulders,
    /// rounded bottom corners.
    /// `shoulder` is their depth (`glass_shoulder`); at 0 the top corners
    /// are plain square ones.
    fn notch_path(&self, s: ShapeRect, r: f32, shoulder: f32) -> Result<ID2D1PathGeometry> {
        let (left, right, top, bottom) = (s.x, s.x + s.w, s.y, s.y + s.h);
        let arc = |x: f32, y: f32, radius: f32, sweep: D2D1_SWEEP_DIRECTION| D2D1_ARC_SEGMENT {
            point: Vector2::new(x, y),
            size: D2D_SIZE_F {
                width: radius,
                height: radius,
            },
            rotationAngle: 0.0,
            sweepDirection: sweep,
            arcSize: D2D1_ARC_SIZE_SMALL,
        };
        let (cw, ccw) = (
            D2D1_SWEEP_DIRECTION_CLOCKWISE,
            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
        );
        unsafe {
            let path = self.d2d.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(Vector2::new(left - shoulder, top), D2D1_FIGURE_BEGIN_FILLED);
            if shoulder > 0.0 {
                sink.AddArc(&arc(left, top + shoulder, shoulder, cw));
            }
            sink.AddLine(Vector2::new(left, bottom - r));
            sink.AddArc(&arc(left + r, bottom, r, ccw));
            sink.AddLine(Vector2::new(right - r, bottom));
            sink.AddArc(&arc(right, bottom - r, r, ccw));
            sink.AddLine(Vector2::new(right, top + shoulder));
            if shoulder > 0.0 {
                sink.AddArc(&arc(right + shoulder, top, shoulder, cw));
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            Ok(path)
        }
    }

    /// The shape's outline as a geometry (for clipping panel content), with
    /// the shoulders the island being painted has (`glass_share`).
    fn shape_geometry(&self, style: Style, s: ShapeRect) -> Result<ID2D1Geometry> {
        let radius = corner_radius(style, s);
        match style {
            Style::Pill => unsafe {
                self.d2d
                    .CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                        rect: d2d_rect(shape_rect(s)),
                        radiusX: radius,
                        radiusY: radius,
                    })?
                    .cast()
            },
            Style::Notch => self.notch_path(s, radius, self.shoulder(s))?.cast(),
        }
    }

    /// A play's island as a closed path: `pts` (`play::outline`) joined by
    /// straight lines, the last back to the first. A swinging Notch has two
    /// more points than a resting one (its extension above the screen edge),
    /// so the list's length is not fixed.
    ///
    /// The Notch is that body plus the two shoulders `notch_path` draws. They
    /// join the body to the screen edge, which never swings: they sit on the
    /// edge, meet the body's sides where `d` puts them (`top_corners`, which
    /// follows a swung side), and never turn. At rest the union is the
    /// resting island, so nothing pops when a play starts or ends.
    fn played_path(
        &self,
        style: Style,
        s: ShapeRect,
        d: &Deform,
        pts: &[(f32, f32)],
    ) -> Result<ID2D1PathGeometry> {
        let at = |&(x, y): &(f32, f32)| Vector2::new(x, y);
        let body = unsafe {
            let path = self.d2d.CreatePathGeometry()?;
            let sink = path.Open()?;
            if let Some((first, rest)) = pts.split_first() {
                let rest: Vec<Vector2> = rest.iter().map(at).collect();
                sink.BeginFigure(at(first), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLines(&rest);
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            }
            sink.Close()?;
            path
        };
        let shoulder = self.shoulder(s);
        if style != Style::Notch || shoulder <= 0.0 {
            return Ok(body);
        }
        let (left, right) = top_corners(s, d);
        let left = self.shoulder_path(s.y, left, -1.0, shoulder)?;
        let right = self.shoulder_path(s.y, right, 1.0, shoulder)?;
        self.union(&self.union(&body, &left)?, &right)
    }

    /// One shoulder of the Notch: the fillet from the screen edge (`y`) at
    /// `out` x `shoulder` beside the body's top corner `x` down to the side
    /// (`out` is -1 on the left, 1 on the right), built as `notch_path`
    /// builds it. It runs `SHOULDER_TUCK` into the body, so a swinging body
    /// whose side leans off `x` leaves no sliver between them.
    fn shoulder_path(&self, y: f32, x: f32, out: f32, shoulder: f32) -> Result<ID2D1PathGeometry> {
        let tucked = x - out * SHOULDER_TUCK;
        let arc = |to: Vector2| D2D1_ARC_SEGMENT {
            point: to,
            size: D2D_SIZE_F { width: shoulder, height: shoulder },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        };
        unsafe {
            let path = self.d2d.CreatePathGeometry()?;
            let sink = path.Open()?;
            if out < 0.0 {
                sink.BeginFigure(Vector2::new(x - shoulder, y), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddArc(&arc(Vector2::new(x, y + shoulder)));
                sink.AddLine(Vector2::new(tucked, y + shoulder));
                sink.AddLine(Vector2::new(tucked, y));
            } else {
                sink.BeginFigure(Vector2::new(tucked, y), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLine(Vector2::new(tucked, y + shoulder));
                sink.AddLine(Vector2::new(x, y + shoulder));
                sink.AddArc(&arc(Vector2::new(x + shoulder, y)));
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            Ok(path)
        }
    }

    /// The Notch's shoulder depth for `s` on the island being painted: less
    /// by how far it is glass (`glass_shoulder`).
    fn shoulder(&self, s: ShapeRect) -> f32 {
        glass_shoulder(s, self.glass_share.get())
    }

    /// The area `a` and `b` cover together, as one path.
    fn union(&self, a: &ID2D1PathGeometry, b: &ID2D1PathGeometry) -> Result<ID2D1PathGeometry> {
        unsafe {
            let path = self.d2d.CreatePathGeometry()?;
            let sink = path.Open()?;
            // Fine enough to keep the shoulders' arcs as round as the resting
            // island's.
            a.CombineWithGeometry(b, D2D1_COMBINE_MODE_UNION, None, 0.02, &sink)?;
            sink.Close()?;
            Ok(path)
        }
    }

    /// The island as a geometry: a play's deformed island when `play` is
    /// given, the resting shape otherwise.
    fn island_geometry(
        &self,
        style: Style,
        s: ShapeRect,
        play: Option<&Deform>,
    ) -> Result<ID2D1Geometry> {
        match play {
            Some(d) => self
                .played_path(style, s, d, &outline(style, s, d))?
                .cast(),
            None => self.shape_geometry(style, s),
        }
    }

    /// The window without `island`: what is drawn behind the island is
    /// clipped to it, so the island's own fill never has to hide anything.
    fn outside_island(&self, island: &ID2D1Geometry) -> Result<ID2D1Geometry> {
        let size = self.target.as_ref().expect("target ensured by paint").size;
        let window = Rect {
            x: 0.0,
            y: 0.0,
            w: size.cx as f32 / self.scale,
            h: size.cy as f32 / self.scale,
        };
        self.cut_out(window, island)
    }

    /// `window` with `island` cut out: the alternate fill rule counts the
    /// island's inside twice, so it is left empty.
    fn cut_out(&self, window: Rect, island: &ID2D1Geometry) -> Result<ID2D1Geometry> {
        unsafe {
            let window = self.d2d.CreateRectangleGeometry(&d2d_rect(window))?;
            let group = self.d2d.CreateGeometryGroup(
                D2D1_FILL_MODE_ALTERNATE,
                &[Some(window.cast()?), Some(island.clone())],
            )?;
            group.cast()
        }
    }

    /// Fills a rounded rect with the shared brush's current color.
    fn fill_round(&self, r: Rect, radius: f32) {
        let target = self.target.as_ref().expect("target ensured by paint");
        if self.plates_on.get() {
            self.hold_raised(r);
        }
        unsafe {
            target.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: d2d_rect(r),
                    radiusX: radius,
                    radiusY: radius,
                },
                &target.brush,
            );
        }
        // The see-through panel notes its fills too, for the text on them.
        if self.plates_on.get() || self.ink_ground.get().is_some() {
            self.plate_fill(r, radius);
        }
    }

    /// Smoke glass panel only, before a raised fill of `r`: each raised fill
    /// lightens what the light ink reads on, and the tint only allows for
    /// one. One stacked on a tile or a wash is drawn only as strong as keeps
    /// white text on it at `RAISED_SMOKE_HOLD` over the worst pixel, so it
    /// may fade to nothing there; on a darker backdrop it is drawn in full.
    fn hold_raised(&self, r: Rect) {
        if self.raised_next.get().is_none() || self.glass_polarity.get() != Some(glass::Polarity::Smoke) {
            return;
        }
        let target = self.target.as_ref().expect("target ensured by paint");
        let mut c = unsafe { target.brush.GetColor() };
        let rgb = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u32);
        let rgb = rgb[0] << 16 | rgb[1] << 8 | rgb[2];
        let under = self.plate_bg(r)[0];
        let holds = |a: f32| notch_colour::contrast(0xFFFFFF, mix(under, rgb, a)) >= RAISED_SMOKE_HOLD;
        if holds(c.a) {
            return;
        }
        let (mut lo, mut hi) = (0.0, c.a);
        if holds(lo) {
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                if holds(mid) { lo = mid } else { hi = mid }
            }
        }
        c.a = lo;
        unsafe { target.brush.SetColor(&c) };
    }

    /// Glass panel only, after a rounded fill of `r`: a raised fill (from
    /// `set_raised`) gets its 1 dip hairline. Every fill is
    /// noted with the colours it comes out as over what is under it, which
    /// the text on it reads against; a wash too faint to see is not, but a
    /// raised fill is however far it has faded (its label fades with it).
    fn plate_fill(&self, r: Rect, radius: f32) {
        let target = self.target.as_ref().expect("target ensured by paint");
        let c = unsafe { target.brush.GetColor() };
        let alpha = c.a * unsafe { target.brush.GetOpacity() };
        let raised = self.raised_next.take();
        if let Some(rel) = raised
            && r.w > 2.0
            && r.h > 2.0
        {
            // A 1 dip hairline just inside the edge, so the fill keeps its
            // shape where the glass behind is as light (frost) or as close
            // (smoke) as the fill itself. It fades with the fill's look, not
            // with what `hold_raised` held back.
            let (edge, edge_alpha) = match self.glass_polarity.get() {
                Some(glass::Polarity::Smoke) => RAISED_EDGE_SMOKE,
                _ => RAISED_EDGE_FROST,
            };
            let inner = Rect { x: r.x + 0.5, y: r.y + 0.5, w: r.w - 1.0, h: r.h - 1.0 };
            unsafe {
                target.brush.SetColor(&color(edge, edge_alpha * rel));
                target.rt.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: d2d_rect(inner),
                        radiusX: (radius - 0.5).max(0.0),
                        radiusY: (radius - 0.5).max(0.0),
                    },
                    &target.brush,
                    1.0,
                    None,
                );
                target.brush.SetColor(&c);
            }
        }
        if raised.is_some() || alpha >= GLASS_WASH_MIN {
            let rgb = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u32);
            let rgb = rgb[0] << 16 | rgb[1] << 8 | rgb[2];
            // The see-through panel's text is judged at the fill the panel
            // rests at, not the morphing one: a thinned fill as it will rest.
            let alpha = match self.ink_ground.get() {
                Some((_, rest)) if self.thinned(rgb) && self.see_through.get() > 0.0 => {
                    alpha / self.see_through.get() * rest
                }
                _ => alpha,
            };
            let bg = self.plate_bg(r).map(|under| mix(under, rgb, alpha.clamp(0.0, 1.0)));
            self.plated.borrow_mut().push((r, bg));
            #[cfg(test)]
            self.plate_log.borrow_mut().push((self.on_screen(r), raised.is_some(), alpha));
        }
    }

    /// What a glyph in `bounds` reads against on the glass panel, over the
    /// worst backdrop pixel the tint was made for and over the far end: the
    /// fill drawn under it, else the panel's bare glass. On the see-through
    /// panel the bare panel over a white wallpaper.
    fn plate_bg(&self, bounds: Rect) -> [u32; 2] {
        self.plated
            .borrow()
            .iter()
            .rev()
            .find(|(p, _)| {
                bounds.x >= p.x - 0.01
                    && bounds.right() <= p.right() + 0.01
                    && bounds.y >= p.y - 0.01
                    && bounds.bottom() <= p.bottom() + 0.01
            })
            .map_or_else(
                || {
                    let bare = self.ink_ground.get().map_or(self.palette.surface, |(base, rest)| {
                        super::notch_fill::see_through_worst(base, rest)
                    });
                    let behind = self.glass_behind.get().unwrap_or(bare);
                    [behind, self.glass_far.get().unwrap_or(behind)]
                },
                |(_, bg)| *bg,
            )
    }

    /// `rgb` as drawn at `alpha` over what is under `bounds` on the glass
    /// panel: kept when it reaches `need` (4.5 for text, 3 for marks) against
    /// it over both ends of the backdrop. Else it is pulled toward the
    /// polarity's ink (or the other ink, or white, whichever reads) only as
    /// far as it takes; a dimmed look that still falls short is lifted toward
    /// full strength. Off glass, as given.
    fn glass_ink(&self, rgb: u32, alpha: f32, bounds: Rect, need: f32) -> (u32, f32) {
        if !self.plates_on.get() {
            return (rgb, alpha);
        }
        let bgs = self.plate_bg(bounds);
        // A dimmed look (0.6 to 0.75) is lifted to 0.75 at once; a fade
        // below 0.6 is left to run its course.
        let a = if (0.6..GLASS_DIM_FLOOR).contains(&alpha) { GLASS_DIM_FLOOR } else { alpha };
        let a = a.clamp(0.0, 1.0);
        // A little over the bar, for the antialiased edges of thin strokes.
        let need = need + GLASS_INK_HEADROOM;
        let worst = |c: u32, a: f32| {
            bgs.iter()
                .map(|&bg| notch_colour::contrast(mix(bg, c, a), bg))
                .fold(f32::MAX, f32::min)
        };
        if worst(rgb, a) >= need {
            return (rgb, a);
        }
        let own = self.glass_polarity.get().map_or(notch_colour::INK, |p| p.ink());
        let other = if own == notch_colour::INK { notch_colour::CREAM } else { notch_colour::INK };
        let candidates = [own, other, 0xFFFFFF];
        let toward = candidates
            .into_iter()
            .find(|&c| worst(c, 1.0) >= need)
            .unwrap_or_else(|| {
                candidates
                    .into_iter()
                    .max_by(|&x, &y| worst(x, 1.0).total_cmp(&worst(y, 1.0)))
                    .unwrap_or(own)
            });
        // A fade keeps its alpha; a look that is meant to be seen may be
        // lifted to full strength in steps of 0.05.
        let lifts = if a >= 0.6 { ((1.0 - a) / 0.05).ceil() as usize } else { 0 };
        for step in 0..=lifts {
            let a = (a + step as f32 * 0.05).min(1.0);
            let pulled = (0..=20).map(|i| mix(rgb, toward, i as f32 / 20.0)).find(|&c| worst(c, a) >= need);
            if let Some(ink) = pulled {
                return (ink, a);
            }
        }
        (toward, if a >= 0.6 { 1.0 } else { a })
    }

    /// A Studio icon `size` px square centred in `area`, in the text colour;
    /// `duo` adds the accent's duotone fill.
    fn icon(&self, icon: Icon, area: Rect, size: f32, alpha: f32, duo: bool) {
        let accent = duo.then_some(self.palette.accent);
        self.icon_colored(icon, area, size, self.palette.text, alpha, accent);
    }

    fn icon_colored(
        &self,
        icon: Icon,
        area: Rect,
        size: f32,
        ink: u32,
        alpha: f32,
        accent: Option<u32>,
    ) {
        let (mut ink, mut alpha) = (ink, alpha);
        // The glass panel and the see-through one judge each icon against
        // what is under it; the tests log every icon, solid ones too.
        let see_through = !self.plates_on.get() && self.ink_ground.get().is_some();
        if self.plates_on.get() || see_through || cfg!(test) {
            let bounds = Rect {
                x: area.x + (area.w - size) / 2.0,
                y: area.y + (area.h - size) / 2.0,
                w: size,
                h: size,
            };
            if self.plates_on.get() {
                (ink, alpha) = self.glass_ink(ink, alpha, bounds, 3.0);
            } else if see_through {
                (ink, alpha) = self.panel_ink(ink, alpha, bounds, 3.0);
            }
            #[cfg(test)]
            self.text_log.borrow_mut().push((self.on_screen(bounds), ink, alpha, true));
        }
        let target = self.target.as_ref().expect("target ensured by paint");
        // On a see-through island: the same glyph in black, a pixel lower
        // and (fainter) a pixel to each side.
        let strength = self.legible.get();
        if strength > 0.0 {
            for (dx, dy, weight) in [
                (-1.0, 0.0, SHADOW_OUTLINE),
                (1.0, 0.0, SHADOW_OUTLINE),
                (0.0, 1.0, SHADOW_DROP),
            ] {
                let moved = Rect {
                    x: area.x + dx,
                    y: area.y + dy,
                    ..area
                };
                let _ = self.icons.draw(
                    &target.rt,
                    &target.brush,
                    icon,
                    moved,
                    size,
                    0x000000,
                    weight * strength * alpha,
                    None,
                );
            }
        }
        // Like text, a failed icon is skipped; a lost target surfaces at EndDraw.
        let _ = self.icons.draw(
            &target.rt,
            &target.brush,
            icon,
            area,
            size,
            ink,
            alpha,
            accent,
        );
    }

    fn text(&self, text: &str, format: &IDWriteTextFormat, area: Rect, alpha: f32) {
        self.text_colored(text, format, area, self.palette.text, alpha);
    }

    /// The idle clock in `area`. Without a play it is the one run it always
    /// was, nothing else. A play draws it on the island's rigid motion (it
    /// turns with the island it sits on), as one run, or one character at a
    /// time when a character has something of its own to do.
    fn paint_clock(
        &self,
        style: Style,
        shape: ShapeRect,
        play: Option<&PlayFrame>,
        time: &str,
        area: Rect,
        alpha: f32,
    ) {
        let Some(p) = play else {
            return self.text(time, &self.fonts.clock, area, alpha);
        };
        let rt = &self.target.as_ref().expect("target ensured by paint").rt;
        let mut before = Matrix3x2::identity();
        unsafe {
            rt.GetTransform(&mut before);
            rt.SetTransform(&(rigid(style, shape, &p.deform) * before));
        }
        // Nothing between the set and the restore returns early.
        if per_character_wanted(&p.digits) {
            self.clock_per_character(time, area, alpha, &p.digits);
        } else {
            self.text(time, &self.fonts.clock, area, alpha);
        }
        unsafe { rt.SetTransform(&before) };
    }

    /// `time` one character at a time, each at the place the whole line's own
    /// layout gives it (`HitTestTextPosition`: the tracking and the kerning
    /// are the layout's, not a constant of ours), under its own `DigitFx`.
    /// A character turns and scales about the centre of its cell. Drawn on
    /// top of the current transform, which the caller sets and restores.
    fn clock_per_character(&self, time: &str, area: Rect, alpha: f32, digits: &[DigitFx; 5]) {
        if time.is_empty() || area.w <= 0.0 {
            return;
        }
        let wide: Vec<u16> = time.encode_utf16().collect();
        let Ok(line) = self.layout(&wide, &self.fonts.clock, area.w, area.h) else {
            return;
        };
        let rt = &self.target.as_ref().expect("target ensured by paint").rt;
        let mut before = Matrix3x2::identity();
        unsafe { rt.GetTransform(&mut before) };
        for (i, fx) in digits.iter().enumerate().take(wide.len()) {
            let Some((one, origin, c)) = self.clock_char(&line, &wide, i, area, fx.ch) else {
                continue;
            };
            unsafe { rt.SetTransform(&(digit_matrix(fx, c) * before)) };
            // No CLIP: it would cut a character at its own layout box, which a
            // character scaled past it (the regrow's overshoot) overhangs.
            self.text_legible(
                origin,
                &one,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                self.palette.text,
                (alpha * fx.alpha).clamp(0.0, 1.0),
            );
        }
        unsafe { rt.SetTransform(&before) };
    }

    /// Character `i` of `wide` where `line` (`wide` laid out in `area`) puts
    /// it: the character (or `ch` in its place) in a layout of its own, with
    /// the line's tracking, tabular figures and height, the point to draw that
    /// from (its left edge at the cell's x), and the centre of its cell.
    /// `None` when DirectWrite cannot place it.
    fn clock_char(
        &self,
        line: &IDWriteTextLayout,
        wide: &[u16],
        i: usize,
        area: Rect,
        ch: Option<char>,
    ) -> Option<(IDWriteTextLayout, Vector2, (f32, f32))> {
        if i >= wide.len() {
            return None;
        }
        let (mut x, mut y) = (0.0, 0.0);
        let mut cell = DWRITE_HIT_TEST_METRICS::default();
        unsafe { line.HitTestTextPosition(i as u32, false, &mut x, &mut y, &mut cell) }.ok()?;
        let mut buf = [0u16; 2];
        let text = match ch {
            Some(c) => &*c.encode_utf16(&mut buf),
            None => &wide[i..=i],
        };
        let one = self.layout(text, &self.fonts.clock, area.w, area.h).ok()?;
        unsafe {
            let _ = one.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
        }
        let c = (
            area.x + cell.left + cell.width / 2.0,
            area.y + cell.top + cell.height / 2.0,
        );
        Some((one, Vector2::new(area.x + x, area.y), c))
    }

    /// Text in the palette's secondary colour (captions, times, labels).
    fn text2(&self, text: &str, format: &IDWriteTextFormat, area: Rect) {
        self.text_colored(text, format, area, self.palette.secondary, 1.0);
    }

    /// Sets the shared brush for the fills that follow. On a see-through
    /// panel the palette's raised and track fills take its fill alpha
    /// (`see_through`), so a tile is no opaque plate on it.
    fn set_color(&self, rgb: u32, alpha: f32) {
        let target = self.target.as_ref().expect("target ensured by paint");
        // Any fill in those colours is thinned there: a mark meant to stay
        // opaque on the panel takes another colour.
        let alpha = if self.thinned(rgb) { alpha * self.see_through.get() } else { alpha };
        unsafe { target.brush.SetColor(&color(rgb, alpha)) };
        self.raised_next.set(None);
    }

    /// Whether `rgb` is one of the palette's raised or track fills, which the
    /// see-through panel draws at its fill alpha (`set_color`).
    fn thinned(&self, rgb: u32) -> bool {
        let p = &self.palette;
        [p.raised, p.raised_hi, p.track, p.column].contains(&rgb)
    }

    /// Sets what the see-through panel's text is judged against
    /// (`ink_ground`); the remembered inks go when it or the palette changes.
    fn set_ink_ground(&self, ground: Option<(u32, f32)>) {
        self.ink_ground.set(ground);
        if let Some((base, rest)) = ground {
            let stamp = Some((self.palette, base, rest.to_bits()));
            let mut memo = self.ink_memo.borrow_mut();
            if memo.stamp != stamp {
                memo.map.clear();
                memo.stamp = stamp;
            }
        }
    }

    /// `rgb` at `alpha` over `bounds` on the see-through panel, made to read
    /// to `bar` there (`notch_fill::see_through_ink`, remembered for the
    /// panel); as given anywhere else.
    fn panel_ink(&self, rgb: u32, alpha: f32, bounds: Rect, bar: f32) -> (u32, f32) {
        if self.ink_ground.get().is_none() {
            return (rgb, alpha);
        }
        let under = self.plate_bg(bounds)[0];
        let key = (rgb, alpha.to_bits(), under, bar.to_bits());
        if let Some(&hit) = self.ink_memo.borrow().map.get(&key) {
            return hit;
        }
        let out = super::notch_fill::see_through_ink(rgb, alpha, self.palette.text, self.palette.surface, under, bar);
        let mut memo = self.ink_memo.borrow_mut();
        // A long fade adds a key per frame: start over now and then.
        if memo.map.len() >= INK_MEMO_MAX {
            memo.map.clear();
        }
        memo.map.insert(key, out);
        out
    }

    /// Test only: `r` as the target's translation puts it on the surface.
    #[cfg(test)]
    fn on_screen(&self, r: Rect) -> Rect {
        let mut m = Matrix3x2::identity();
        unsafe { self.target.as_ref().expect("target ensured by paint").rt.GetTransform(&mut m) };
        Rect { x: r.x + m.M31, y: r.y + m.M32, ..r }
    }

    /// The palette for the CLI's terminal, which is dark on every surface: on
    /// the glass panel the island's own (dark) one, not the light panel's.
    fn term_palette(&self) -> Palette {
        match self.dark_palette.get() {
            Some(dark) if self.plates_on.get() => dark,
            _ => self.palette,
        }
    }

    /// `set_color` for a raised fill (`palette.raised`, `raised_hi`) at
    /// `alpha`. On the glass panel it is thin glass instead, the polarity's
    /// raised fill at that alpha times `alpha` (`raised_hi` a touch stronger
    /// on smoke), and the `fill_round` that follows adds the hairline.
    fn set_raised(&self, rgb: u32, alpha: f32) {
        let polarity = self.glass_polarity.get().filter(|_| self.plates_on.get());
        let Some(polarity) = polarity else {
            self.set_color(rgb, alpha);
            return;
        };
        let (glass_rgb, mut glass_alpha) = polarity.raised();
        if polarity == glass::Polarity::Smoke && rgb == self.palette.raised_hi && rgb != self.palette.raised {
            glass_alpha = glass::RAISED_HI_SMOKE;
        }
        self.set_color(glass_rgb, glass_alpha * alpha);
        self.raised_next.set(Some(alpha.clamp(0.0, 1.0)));
    }

    /// `set_color` for a fill that may be a raised one (a button or chip whose
    /// look names its fill): routed through `set_raised` when it is.
    fn set_fill(&self, rgb: u32, alpha: f32) {
        if rgb == self.palette.raised || rgb == self.palette.raised_hi {
            self.set_raised(rgb, alpha);
        } else {
            self.set_color(rgb, alpha);
        }
    }

    /// A chip's fill, `rgb` at `alpha` over `r`, as `set_fill` draws it. On
    /// frost glass a faint tinted wash would darken what the dark ink reads
    /// on past what the tint allows for, so it goes over the frost raised
    /// fill there.
    fn fill_wash(&self, rgb: u32, alpha: f32, r: Rect, radius: f32) {
        let raised = rgb == self.palette.raised || rgb == self.palette.raised_hi;
        let frost = self.plates_on.get() && self.glass_polarity.get() == Some(glass::Polarity::Frost);
        if frost && !raised && alpha < 0.6 {
            self.set_raised(self.palette.raised, 1.0);
            self.fill_round(r, radius);
        }
        self.set_fill(rgb, alpha);
        self.fill_round(r, radius);
    }

    /// `text` in `format` laid out in a `w` × `h` box: tabular figures on its
    /// digits (except for the Clipboard preview's body formats, where per-run
    /// typography freezes on number-heavy 64 KB clips) and, for a display
    /// format, the display tracking. Both `text_width` and `text_colored` go
    /// through here, so what is measured is what is drawn.
    fn layout(
        &self,
        text: &[u16],
        format: &IDWriteTextFormat,
        w: f32,
        h: f32,
    ) -> Result<IDWriteTextLayout> {
        if self.fonts.is_clip_preview(format) {
            return unsafe {
                self.dwrite
                    .CreateTextLayout(text, format, w.max(0.0), h.max(0.0))
            };
        }
        let layout = fonts::text_layout(&self.dwrite, text, format, w, h, &self.tabular)?;
        if self.fonts.is_display(format) {
            let size = unsafe { format.GetFontSize() };
            fonts::apply_tracking_in(&layout, text.len() as u32, size, self.ui_font)?;
        }
        Ok(layout)
    }

    /// `text` fits on one line of a notice of `kind` (with its chip, if
    /// any): its title (`title`) or its body, measured as it is drawn.
    pub fn notice_text_fits(&self, kind: &NoticeKind, title: bool, text: &str) -> bool {
        let s = super::geometry::shape_for(Style::Pill, super::geometry::ShapeKind::Notice);
        // A closable notice keeps the ✕'s room, shown or not.
        let (l, _) = notice_actions_layout_with(
            s,
            &notice_chip_widths(kind, PomoStatus::Idle),
            notice_kind_closable(kind),
        );
        let (format, area) = if title {
            (&self.fonts.title, l.title)
        } else {
            (&self.fonts.small, l.body)
        };
        self.text_width(text, format) <= area.w
    }

    /// How wide `text` is drawn in `format` on one line, in logical px.
    fn text_width(&self, text: &str, format: &IDWriteTextFormat) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let Ok(layout) = self.layout(&wide, format, MEASURE_W, 64.0) else {
            return 0.0;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        match unsafe { layout.GetMetrics(&mut metrics) } {
            Ok(()) => metrics.widthIncludingTrailingWhitespace,
            Err(_) => 0.0,
        }
    }

    /// One line of text in `area`, trimmed with an ellipsis when too long and
    /// clipped to it, with tabular figures (a layout, since `DrawText` cannot
    /// carry OpenType features).
    fn text_colored(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        area: Rect,
        rgb: u32,
        alpha: f32,
    ) {
        if text.is_empty() || area.w <= 0.0 {
            return;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let Ok(layout) = self.layout(&wide, format, area.w, area.h) else {
            return;
        };
        let (mut rgb, mut alpha) = (rgb, alpha);
        // The glass panel and the see-through one judge each text against
        // what is under it; the tests log every text, solid ones too.
        let see_through = !self.plates_on.get() && self.ink_ground.get().is_some();
        if self.plates_on.get() || see_through || cfg!(test) {
            let mut m = DWRITE_TEXT_METRICS::default();
            if unsafe { layout.GetMetrics(&mut m) }.is_ok() {
                let ink = Rect {
                    x: area.x + m.left,
                    y: area.y + m.top,
                    w: m.width.min(area.w - m.left).max(0.0),
                    h: m.height.min(area.h - m.top).max(0.0),
                };
                if self.plates_on.get() {
                    (rgb, alpha) = self.glass_ink(rgb, alpha, ink, 4.5);
                } else if see_through {
                    // Grey and accent text lifted to read over a white
                    // wallpaper as it reads on the solid panel.
                    (rgb, alpha) = self.panel_ink(rgb, alpha, ink, super::notch_fill::INK_TEXT);
                }
                #[cfg(test)]
                self.text_log.borrow_mut().push((self.on_screen(ink), rgb, alpha, false));
            }
        }
        self.text_legible(
            Vector2::new(area.x, area.y),
            &layout,
            D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            rgb,
            alpha,
        );
    }

    /// Draws `layout` at `origin` in `rgb`. On a see-through island
    /// (`legible` > 0) a dark shadow goes under it first, so it reads on a
    /// light wallpaper: a 1 px black outline in four directions at 0.35 and
    /// the text again one px lower at 0.55, both scaled by the strength and
    /// the text's own alpha. With `legible` 0 (a solid island, glass)
    /// it is the one plain draw, as before.
    fn text_legible(
        &self,
        origin: Vector2,
        layout: &IDWriteTextLayout,
        options: D2D1_DRAW_TEXT_OPTIONS,
        rgb: u32,
        alpha: f32,
    ) {
        let target = self.target.as_ref().expect("target ensured by paint");
        let strength = self.legible.get();
        unsafe {
            if strength > 0.0 {
                target
                    .brush
                    .SetColor(&color(0x000000, SHADOW_OUTLINE * strength * alpha));
                for (dx, dy) in SHADOW_DIRS {
                    let at = Vector2::new(origin.X + dx, origin.Y + dy);
                    target.rt.DrawTextLayout(at, layout, &target.brush, options);
                }
                target
                    .brush
                    .SetColor(&color(0x000000, SHADOW_DROP * strength * alpha));
                let at = Vector2::new(origin.X, origin.Y + 1.0);
                target.rt.DrawTextLayout(at, layout, &target.brush, options);
            }
            target.brush.SetColor(&color(rgb, alpha));
            target
                .rt
                .DrawTextLayout(origin, layout, &target.brush, options);
        }
    }

    /// `f` with the shadow off: a chip, a badge or a button that has a fill
    /// of its own, which the text on it needs no help from.
    fn solid_ink<R>(&self, f: impl FnOnce() -> R) -> R {
        let held = self.legible.replace(0.0);
        let out = f();
        self.legible.set(held);
        out
    }

    /// A dark copy of `bar` (the equalizer's bars) one px lower, when the
    /// island is see-through.
    fn shadow_bar(&self, bar: Rect, radius: f32) {
        let strength = self.legible.get();
        if strength <= 0.0 {
            return;
        }
        self.set_color(0x000000, SHADOW_DROP * strength);
        self.fill_round(
            Rect {
                y: bar.y + 1.0,
                ..bar
            },
            radius,
        );
    }
}

/// On the glass panel a look dimmed to 0.6..0.75 is drawn at 0.75, which the
/// polarity's ink still reads at; a fade below 0.6 is left to run its course.
const GLASS_DIM_FLOOR: f32 = 0.75;
/// The hairline just inside a raised fill's edge on the glass panel, as
/// (colour, alpha at full strength), on smoke and on frost.
const RAISED_EDGE_SMOKE: (u32, f32) = (0xFFFFFF, 0.16);
const RAISED_EDGE_FROST: (u32, f32) = (notch_colour::INK, 0.12);
/// The contrast white text keeps on a raised fill stacked on another fill
/// on the smoke glass panel, over the worst pixel (`hold_raised`).
const RAISED_SMOKE_HOLD: f32 = 4.6;
/// The least alpha a fill on the glass panel needs before the text on it is
/// judged against it rather than against the bare glass.
const GLASS_WASH_MIN: f32 = 0.02;
/// Contrast kept over the bar when pulling a glyph colour toward one that
/// reads on the glass. The tint is solved for `glass::GLASS_TARGET` (4.8) on
/// bare glass, so the 4.9 bar this makes for text pulls the ink a little
/// further only on the thinnest tints.
const GLASS_INK_HEADROOM: f32 = 0.4;
/// How strong an inactive page dot is drawn on the glass panel, before
/// `glass_ink` raises it to 2:1 where it would fall short.
const GLASS_DOT_OFF: f32 = 0.55;
/// The share of the lit page dot's contrast an inactive one may reach.
const GLASS_DOT_HIERARCHY: f32 = 0.85;

/// How dark the shadow under a see-through island's text is at full strength:
/// the 1 px outline and the drop copy a pixel lower.
const SHADOW_OUTLINE: f32 = 0.35;
const SHADOW_DROP: f32 = 0.55;
const SHADOW_DIRS: [(f32, f32); 4] = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];

impl Fonts {
    /// `format` is one of the display formats (DM Sans 600, or JetBrains Mono
    /// 600), which are tracked by `fonts::display_tracking_em` (Sans only).
    fn is_display(&self, format: &IDWriteTextFormat) -> bool {
        [
            &self.clock,
            &self.lyric,
            &self.heading,
            &self.big_time,
            &self.song,
            &self.sys_big,
        ]
        .contains(&format)
    }

    /// `format` is one of the Clipboard preview's body formats, which skip
    /// per-digit-run typography so number-heavy 64 KB clips stay responsive.
    fn is_clip_preview(&self, format: &IDWriteTextFormat) -> bool {
        format == &self.clip_preview_text || format == &self.clip_preview_mono
    }

    fn new(dwrite: &IDWriteFactory, ui: UiFont) -> Result<Self> {
        // DM Sans (display: 600, tracked) or JetBrains Mono (display: 600, not
        // tracked) and DM Mono for code when embedded, else Segoe UI Variable
        // and Cascadia Mono / Consolas.
        let text = Face::for_role_in(dwrite, Role::Text, ui);
        let display = Face::for_role_in(dwrite, Role::Display, ui);
        let mono = Face::for_role(dwrite, Role::Mono);
        let sizes = DisplaySizes::of(ui);
        let line = |face: &Face, weight, size| line_format(dwrite, face, weight, size);
        let aligned = |face: &Face, weight, size, align: DWRITE_TEXT_ALIGNMENT| -> Result<_> {
            let format = line_format(dwrite, face, weight, size)?;
            unsafe { format.SetTextAlignment(align)? };
            Ok(format)
        };
        let centered =
            |face: &Face, weight, size| aligned(face, weight, size, DWRITE_TEXT_ALIGNMENT_CENTER);
        let (normal, medium, semi) = (
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
        );
        // Studio scale: body 12, captions 10.5, code 11; display only from 16 px.
        let (body, caption) = (12.0, 10.5);
        let snippet = text.format(dwrite, normal, caption)?;
        unsafe {
            snippet.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
            snippet.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
            snippet.SetLineSpacing(
                windows::Win32::Graphics::DirectWrite::DWRITE_LINE_SPACING_METHOD_UNIFORM,
                15.0,
                12.0,
            )?;
            let ellipsis = dwrite.CreateEllipsisTrimmingSign(&snippet)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            snippet.SetTrimming(&trimming, &ellipsis)?;
        }
        // A Clipboard card's value: two lines at the design's 1.35, cut with "…".
        let wrapped = |face: &Face, size: f32| -> Result<IDWriteTextFormat> {
            let format = face.format(dwrite, normal, size)?;
            unsafe {
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
                format.SetLineSpacing(
                    windows::Win32::Graphics::DirectWrite::DWRITE_LINE_SPACING_METHOD_UNIFORM,
                    (size * 1.35).round(),
                    (size * 1.08).round(),
                )?;
                let ellipsis = dwrite.CreateEllipsisTrimmingSign(&format)?;
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                format.SetTrimming(&trimming, &ellipsis)?;
            }
            Ok(format)
        };
        let clip_value = wrapped(&text, 11.0)?;
        let rec_hint = wrapped(&text, caption)?;
        unsafe {
            rec_hint.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            rec_hint.SetLineSpacing(
                windows::Win32::Graphics::DirectWrite::DWRITE_LINE_SPACING_METHOD_UNIFORM,
                14.0,
                11.0,
            )?;
        }
        let clip_mono = wrapped(&mono, 10.5)?;
        let clip_preview_fmt = |face: &Face, size: f32| -> Result<IDWriteTextFormat> {
            let format = face.format(dwrite, normal, size)?;
            unsafe {
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
                format.SetLineSpacing(
                    windows::Win32::Graphics::DirectWrite::DWRITE_LINE_SPACING_METHOD_UNIFORM,
                    super::panel_layout::CLIP_TEXT_LINE_H,
                    12.0,
                )?;
            }
            Ok(format)
        };
        let clip_preview_text = clip_preview_fmt(&text, 12.0)?;
        let clip_preview_mono = clip_preview_fmt(&mono, 11.0)?;
        let chip_mono = line(&mono, normal, caption)?;
        unsafe {
            let ellipsis = dwrite.CreateEllipsisTrimmingSign(&chip_mono)?;
            // Trimmed in the middle, keeping what follows the last `\`.
            let path = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: u32::from('\\'),
                delimiterCount: 1,
            };
            chip_mono.SetTrimming(&path, &ellipsis)?;
        }
        Ok(Self {
            title: line(&text, medium, 12.5)?,
            secondary: line(&text, normal, body)?,
            body_medium: line(&text, medium, body)?,
            badge: centered(&text, semi, 16.0)?,
            clock: centered(&display, semi, sizes.clock)?,
            lyric: centered(&display, semi, sizes.lyric)?,
            lyric_rest: centered(&text, normal, 19.0)?,
            heading: line(&display, semi, sizes.heading)?,
            small: line(&text, normal, caption)?,
            small_center: centered(&text, normal, caption)?,
            small_center_bold: centered(&text, semi, caption)?,
            micro: line(&text, normal, 9.5)?,
            micro_center: centered(&text, normal, 9.5)?,
            track_time: line(&text, normal, 10.0)?,
            track_time_right: aligned(&text, normal, 10.0, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            chip_title: line(&text, medium, 9.5)?,
            chip_time: line(&text, normal, 9.0)?,
            cell: centered(&text, normal, 11.5)?,
            cell_bold: centered(&text, semi, 11.5)?,
            day_number: centered(&text, medium, 15.0)?,
            eleven: line(&text, normal, 11.0)?,
            eleven_center: centered(&text, normal, 11.0)?,
            button: line(&text, medium, 11.0)?,
            button_center: centered(&text, medium, 11.0)?,
            compact: line(&text, normal, body)?,
            snippet,
            body_center: centered(&text, normal, body)?,
            body_right: aligned(&text, normal, body, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            big_time: centered(&display, semi, sizes.big_time)?,
            song: line(&display, semi, sizes.song)?,
            artist: line(&text, normal, 12.5)?,
            mono: line(&mono, normal, 11.0)?,
            mono_medium: line(&mono, medium, 11.0)?,
            chip_mono,
            mono_small: line(&mono, normal, caption)?,
            small_medium: line(&text, medium, caption)?,
            sys_big: centered(&display, semi, sizes.sys_big)?,
            meter_name: line(&text, semi, 11.5)?,
            eleven_right: aligned(&text, normal, 11.0, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            small_right: aligned(&text, normal, caption, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            row_name: line(&text, normal, 11.5)?,
            row_size: aligned(&text, semi, 11.5, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            mono_log: line(&mono, normal, 9.5)?,
            clip_value,
            clip_mono,
            clip_preview_text,
            clip_preview_mono,
            clip_kind: line(&text, medium, 9.0)?,
            clip_search: line(&text, normal, 11.5)?,
            rec_center: centered(&text, medium, 11.5)?,
            rec_name: line(&text, medium, 11.5)?,
            rec_hint,
        })
    }
}

/// JetBrains Mono 600 sizes (px) of the displays in boxes sized from DM Sans
/// widths; measured with the real embedded font, see `DisplaySizes`.
pub(super) const MONO_CLOCK: f32 = 14.5;
pub(super) const MONO_BIG_TIME: f32 = 46.5;

/// The display formats' font sizes for a UI typeface. The layout constants
/// are font-agnostic and the Sans sizes are the design's; JetBrains Mono is
/// wider (0.6 em a character), so the displays that sit in a box sized from
/// DM Sans widths get a Mono size measured with the real embedded font: the
/// largest 0.5 px step that fits with its ink inside (`CLOCK_W`, the
/// pomodoro ring's time box). `display_text_fits_its_boxes` pins them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DisplaySizes {
    /// The idle clock "00:00" in `CLOCK_W`.
    clock: f32,
    /// The lyric line in the notch (sized live from its measured width).
    lyric: f32,
    /// Page titles (the boxes are measured live or wider than any title).
    heading: f32,
    /// The pomodoro countdown "100:00" in the ring.
    big_time: f32,
    /// The media page's title.
    song: f32,
    /// The System page's CPU figure in its ring.
    sys_big: f32,
}

impl DisplaySizes {
    const SANS: DisplaySizes = DisplaySizes {
        clock: 16.0,
        lyric: 16.0,
        heading: 20.0,
        big_time: 48.0,
        song: 28.0,
        sys_big: 30.0,
    };
    const MONO: DisplaySizes = DisplaySizes {
        clock: MONO_CLOCK,
        lyric: 16.0,
        heading: 20.0,
        big_time: MONO_BIG_TIME,
        song: 28.0,
        sys_big: 30.0,
    };

    fn of(ui: UiFont) -> Self {
        match ui {
            UiFont::Sans => Self::SANS,
            UiFont::Mono => Self::MONO,
        }
    }
}

/// Single line, vertically centered, never wrapping, trimmed per character with "…".
fn line_format(
    dwrite: &IDWriteFactory,
    face: &Face,
    weight: DWRITE_FONT_WEIGHT,
    size: f32,
) -> Result<IDWriteTextFormat> {
    let format = face.format(dwrite, weight, size)?;
    unsafe {
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let ellipsis = dwrite.CreateEllipsisTrimmingSign(&format)?;
        let trimming = DWRITE_TRIMMING {
            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            delimiter: 0,
            delimiterCount: 0,
        };
        format.SetTrimming(&trimming, &ellipsis)?;
        Ok(format)
    }
}

/// The margin's opacity: enough to count as a pixel the window owns (8-bit
/// alpha 3), too little to see.
const HALO_ALPHA: f32 = 0.012;
// How far the margin reaches beside and below the island: `dirty::HALO_SIDE`
// and `dirty::HALO_BELOW`, which the dirty rect needs too.

/// Copies `rect` (whole pixels, 4 bytes each) from `src`, whose first byte is
/// the rect's top-left pixel and whose rows are `src_stride` apart (a WIC lock
/// of that rect), into `dst`, a whole surface with rows `dst_stride` apart.
/// Pixels outside the rect are not touched. False, nothing copied, when
/// either slice is too short for the rect.
fn copy_rect(
    src: &[u8],
    src_stride: usize,
    dst: &mut [u8],
    dst_stride: usize,
    rect: dirty::RectI,
) -> bool {
    if rect.is_empty() || rect.left < 0 || rect.top < 0 {
        return false;
    }
    let (left, top) = (rect.left as usize, rect.top as usize);
    let width = (rect.right - rect.left) as usize * 4;
    let rows = (rect.bottom - rect.top) as usize;
    let src_end = (rows - 1) * src_stride + width;
    let dst_end = (top + rows - 1) * dst_stride + left * 4 + width;
    if width > src_stride || width > dst_stride || src.len() < src_end || dst.len() < dst_end {
        return false;
    }
    for row in 0..rows {
        let from = &src[row * src_stride..row * src_stride + width];
        let at = (top + row) * dst_stride + left * 4;
        dst[at..at + width].copy_from_slice(from);
    }
    true
}

/// All of `bitmap` (`size`, 32 bpp) as packed BGRA rows, `size.cx * 4` apart.
fn read_bitmap(bitmap: &IWICBitmap, size: SIZE) -> Result<Vec<u8>> {
    let rect = dirty::RectI { left: 0, top: 0, right: size.cx, bottom: size.cy };
    let mut out = vec![0u8; size.cx.max(0) as usize * size.cy.max(0) as usize * 4];
    if rect.is_empty() {
        return Ok(out);
    }
    let area = WICRect { X: 0, Y: 0, Width: size.cx, Height: size.cy };
    unsafe {
        let lock = bitmap.Lock(&area, WICBitmapLockRead.0 as u32)?;
        let stride = lock.GetStride()? as usize;
        let (mut len, mut data) = (0u32, std::ptr::null_mut());
        lock.GetDataPointer(&mut len, &mut data)?;
        // SAFETY: the lock keeps `len` bytes at `data` alive until it drops
        // at the end of this block.
        let src = std::slice::from_raw_parts(data as *const u8, len as usize);
        if !copy_rect(src, stride, &mut out, size.cx as usize * 4, rect) {
            return Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL));
        }
    }
    Ok(out)
}

/// `DI_DIRTY_CHECK=1` turns the dirty-rect self-check on (debug builds only).
#[cfg(debug_assertions)]
fn dirty_check_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("DI_DIRTY_CHECK").is_ok_and(|v| v == "1"))
}

fn shape_rect(s: ShapeRect) -> Rect {
    Rect {
        x: s.x,
        y: s.y,
        w: s.w,
        h: s.h,
    }
}

/// `r` with a dancing note kept inside `shape` (the compact content is
/// clipped to it): the room above the note decides how far it may rise
/// (`robot::with_note_lift`). Any other pose comes back as it is.
fn note_placed(r: RobotFrame, area: Rect, shape: ShapeRect) -> RobotFrame {
    RobotFrame {
        pose: super::robot::with_note_lift(r.pose, r.expr, area, shape.y),
        ..r
    }
}

fn d2d_rect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

/// The `contentBounds` of a layer holding ink inside `ink`: grown by
/// `LAYER_MARGIN` for the antialiased edge, or unbounded for `None`. The
/// software target makes an intermediate bitmap of the bounds on every push.
fn layer_bounds(ink: Option<Rect>) -> D2D_RECT_F {
    let Some(r) = ink else {
        return D2D_RECT_F {
            left: -f32::MAX,
            top: -f32::MAX,
            right: f32::MAX,
            bottom: f32::MAX,
        };
    };
    D2D_RECT_F {
        left: r.x - LAYER_MARGIN,
        top: r.y - LAYER_MARGIN,
        right: r.right() + LAYER_MARGIN,
        bottom: r.bottom() + LAYER_MARGIN,
    }
}

/// Dip a layer's bounds keep clear of the ink it holds.
const LAYER_MARGIN: f32 = 2.0;

/// `a` moved `t` of the way to `b`, channel by channel (0xRRGGBB): the
/// tinted text on tinted fills (event blocks) without new colours.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xFF) as f32, ((b >> shift) & 0xFF) as f32);
        ((x + (y - x) * t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// How the island's shape is filled (`Renderer::island_fill`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IslandFill {
    /// One colour: Polos, as ever.
    Solid { rgb: u32, alpha: f32 },
    /// Gradasi: `top` from the top edge to `TOP_STOP` of the height, then
    /// blending to `bottom` at the bottom edge, every stop at `alpha`.
    Gradient { top: u32, bottom: u32, alpha: f32 },
}

/// The closed island's Gradasi, in logical px: the shape's top `y` and
/// height `h`, and its two colours.
#[derive(Clone, Copy, Debug, PartialEq)]
struct NotchGrad {
    y: f32,
    h: f32,
    top: u32,
    bottom: u32,
}

impl NotchGrad {
    /// The Gradasi of `fill` over `r`; `None` for a solid fill.
    fn of(fill: IslandFill, r: Rect) -> Option<NotchGrad> {
        match fill {
            IslandFill::Solid { .. } => None,
            IslandFill::Gradient { top, bottom, .. } => Some(NotchGrad {
                y: r.y,
                h: r.h,
                top,
                bottom,
            }),
        }
    }

    /// The fill's colour at `y`, as the brush paints it.
    fn at(&self, y: f32) -> u32 {
        let p = if self.h > 0.0 {
            ((y - self.y) / self.h).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if p <= TOP_STOP {
            self.top
        } else {
            mix(self.top, self.bottom, (p - TOP_STOP) / (1.0 - TOP_STOP))
        }
    }
}

/// The see-through panel's remembered inks (`Renderer::panel_ink`): each
/// (colour, alpha bits, what it reads on, bar bits) to the ink drawn, for the
/// `stamp` (palette, base colour, resting alpha bits) they were made for.
#[derive(Default)]
struct InkMemo {
    stamp: Option<(Palette, u32, u32)>,
    map: std::collections::HashMap<(u32, u32, u32, u32), (u32, f32)>,
}

/// How many inks `InkMemo` keeps before it starts over.
const INK_MEMO_MAX: usize = 1024;

/// Gradasi's three bottom colours (`notch_colour::bottom`): a closed view's,
/// a notice's (the accent kept at 3:1) and the open panel's.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bottoms {
    closed: u32,
    notice: u32,
    panel: u32,
}

/// How far the island's Gradasi bottom has turned into a notice's and into
/// the open panel's, and under Jadi muka how far the whole fill is the face
/// (each 0..=1).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shares {
    notice: f32,
    panel: f32,
    face: f32,
}

impl Shares {
    /// `frame`'s view settled: all its own. Jadi muka's face is the fill of
    /// its closed compact views and of the eyes' pill.
    #[cfg(test)]
    fn at_rest(frame: &Frame) -> Shares {
        let view = frame.view;
        let face = frame.notch_style == NotchStyle::Face
            && (frame.eyes || notch_colour::shows_face(frame.notch_style, view));
        Shares {
            notice: if matches!(view, View::Notice(_)) { 1.0 } else { 0.0 },
            panel: if matches!(view, View::Panel(_)) { 1.0 } else { 0.0 },
            face: if face { 1.0 } else { 0.0 },
        }
    }
}

/// The (style, shape bits) an island outline was built for.
type OutlineKey = (Style, [u32; 5]);

/// What a closed compact view's content needs to draw Jadi muka's face in
/// place of the head: the island's style and shape this frame (the Face-mode
/// shape, `geometry::with_face_extra`) and the view's kind
/// (`notch_colour::face_kind`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct FaceCtx {
    style: Style,
    shape: ShapeRect,
    kind: ShapeKind,
}

/// One face as painted: where (`ctx`), its box (`face_area`,
/// `face_idle_layout`; the eyes on its centre), the left of what sits right
/// of it, and the mascot's expression and pose.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FaceShot {
    ctx: FaceCtx,
    area: Rect,
    clock_left: Option<f32>,
    robot: RobotFrame,
}

/// The mascot a fading view holds back (`Renderer::robot_later`): the head
/// in its square, or the face notch's face.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Head(Rect, RobotFrame),
    Face(FaceShot),
}

/// Where `shot`'s face sits: its box's centre (the eyes) and the scale its
/// box gives a face wearing `accessory` (`face_scale`).
fn face_place(shot: FaceShot, accessory: crate::theme::CatAccessory) -> ((f32, f32), f32) {
    let a = shot.area;
    ((a.x + a.w / 2.0, a.y + a.h / 2.0), face_scale(a, accessory))
}

/// The last share of the shrink to the eyes over which Jadi muka's face
/// hands over to the pill's own marks (at the pill's place and size by
/// then, so the two nearly coincide).
const FACE_HANDOVER: f32 = 0.2;

/// Jadi muka's face `k` of the way (0..=1) from its notch place `from`
/// (centre, scale) to the eyes' pill centred on `pill` at scale 1. Run
/// backwards (`1 - k`) for the way back.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FaceMorph {
    centre: (f32, f32),
    scale: f32,
    /// The face marks' alpha: full until the handover, then out.
    marks: f32,
    /// The accessory's (and the idle clock's) alpha: out with the morph.
    pieces: f32,
    /// The pill's own marks: in over the handover.
    pill: f32,
}

fn face_to_pill(from: ((f32, f32), f32), pill: (f32, f32), k: f32) -> FaceMorph {
    let k = if k.is_nan() { 0.0 } else { k.clamp(0.0, 1.0) };
    let ((x, y), scale) = from;
    let lerp = |a: f32, b: f32| a + (b - a) * k;
    // The handover: the pill's marks come in exactly as the face's go.
    let marks = ((1.0 - k) / FACE_HANDOVER).clamp(0.0, 1.0);
    FaceMorph {
        centre: (lerp(x, pill.0), lerp(y, pill.1)),
        scale: lerp(scale, 1.0),
        marks,
        pieces: 1.0 - k,
        pill: 1.0 - marks,
    }
}

/// How far the island's fill is a notice's rather than a closed view's: the
/// shape's height between the tallest closed view (`NOTCH_H_MAX`) and a
/// notice's, which the morph eases as it does the fill. The panel is past
/// both (`panel_share` takes over there).
fn notice_share(shape: ShapeRect) -> f32 {
    let closed = NOTCH_H_MAX as f32;
    let notice = shape_for(Style::Notch, ShapeKind::Notice).h;
    ((shape.h - closed) / (notice - closed)).clamp(0.0, 1.0)
}

/// How far the island's fill is the open panel's (0 a closed view, 1 the
/// panel): while the panel opens or closes, the shape's height between the
/// closed view's (`fade_floor_h`) and the smallest panel's, which the morph
/// eases as it does the fill. A panel at least as tall as the smallest one
/// is all panel, so a panel resizing into another stays the panel's.
fn panel_share(style: Style, shape: ShapeRect, frame: &Frame) -> f32 {
    let page = match (frame.view, frame.transit.leaving) {
        (View::Panel(_), _) => frame.page,
        (_, Some(page)) => page,
        _ => return 0.0,
    };
    let rest = shape_for(
        style,
        panel_kind(
            page,
            frame.cli.tall,
            frame.cleaner.is_some(),
            frame.clip.preview.is_some(),
        ),
    );
    let full = rest.h.min(shape_for(style, ShapeKind::Panel).h);
    if shape.h >= full {
        return 1.0;
    }
    let floor = frame.transit.fade_floor_h;
    if full <= floor {
        return if matches!(frame.view, View::Panel(_)) { 1.0 } else { 0.0 };
    }
    ((shape.h - floor) / (full - floor)).clamp(0.0, 1.0)
}

/// Kaca's backdrop brush transform `(k, dx, dy)`: backdrop pixel `bx` sits
/// at window dip `dx + bx * k` (and the same for y), for a window whose
/// top-left is `win_origin` in physical screen px at `scale`.
pub fn backdrop_brush_transform(b: &Backdrop, win_origin: (i32, i32), scale: f32) -> (f32, f32, f32) {
    let k = b.step / scale;
    let dx = (b.origin.0 - win_origin.0) as f32 / scale;
    let dy = (b.origin.1 - win_origin.1) as f32 / scale;
    (k, dx, dy)
}

/// 0xRRGGBB plus alpha as a Direct2D color (straight alpha; Direct2D premultiplies).
fn color(rgb: u32, alpha: f32) -> D2D1_COLOR_F {
    let channel = |shift: u32| ((rgb >> shift) & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: alpha,
    }
}

/// `base` with the mascot and coat of `coat`.
#[cfg(debug_assertions)]
fn coat_look(coat: crate::theme::Coat, base: CatLook) -> CatLook {
    use crate::theme::{Coat, Mascot};
    match coat {
        Coat::Cat(color) => CatLook {
            mascot: Mascot::Cat,
            color,
            ..base
        },
        Coat::Falk(falk) => CatLook {
            mascot: Mascot::Falk,
            falk,
            ..base
        },
        Coat::Octopus(octopus) => CatLook {
            mascot: Mascot::Octopus,
            octopus,
            ..base
        },
        Coat::Corgi(corgi) => CatLook {
            mascot: Mascot::Corgi,
            corgi,
            ..base
        },
    }
}

/// The coat's own name: "Terracotta", "Lutino", "Coral".
#[cfg(debug_assertions)]
fn coat_name(coat: crate::theme::Coat) -> &'static str {
    use crate::theme::Coat;
    match coat {
        Coat::Cat(c) => c.name(),
        Coat::Falk(f) => f.name(),
        Coat::Octopus(o) => o.name(),
        Coat::Corgi(c) => c.name(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_thumb_view_matches_only_its_notice() {
        use crate::model::TranscriptOffer;
        let thumb = Thumb {
            w: 2,
            h: 1,
            bgra: vec![0; 8],
        };
        let view = Some(VideoThumbView {
            id: 7,
            thumb: &thumb,
        });
        let saved = |thumb| NoticeKind::RecSaved {
            path: r"C:\v\a.mp4".into(),
            offer: TranscriptOffer::None,
            thumb,
        };
        assert_eq!(video_thumb_for(&saved(Some(7)), view), view);
        assert_eq!(video_thumb_for(&saved(Some(8)), view), None, "another video");
        assert_eq!(video_thumb_for(&saved(None), view), None, "an audio recording");
        assert_eq!(video_thumb_for(&NoticeKind::ClipPreview { id: 7 }, view), None);
        assert_eq!(video_thumb_for(&saved(Some(7)), None), None, "the thumbnail is gone");
    }

    #[test]
    fn mix_blends_each_channel() {
        assert_eq!(mix(0x000000, 0xFFFFFF, 0.0), 0x000000);
        assert_eq!(mix(0x000000, 0xFFFFFF, 1.0), 0xFFFFFF);
        assert_eq!(mix(0xE2683C, 0xF4EDE4, 0.5), 0xEBAB90);
        assert_eq!(mix(0x102030, 0x102030, 0.7), 0x102030);
        assert_eq!(mix(0x00FF00, 0xFF0000, 2.0), 0xFF0000, "clamped");
    }

    fn progress(position_ms: u64, end_ms: u64) -> Progress {
        Progress {
            position_ms,
            end_ms,
        }
    }

    #[test]
    fn progress_follows_the_timeline() {
        let t0 = Instant::now();
        let t = Timeline {
            position_ms: 102_000,
            end_ms: 238_000,
            updated: t0,
            rate: 1.0,
        };
        let later = t0 + std::time::Duration::from_millis(1_500);
        assert_eq!(
            Progress::at(Some(&t), true, later),
            Some(progress(103_500, 238_000))
        );
        assert_eq!(
            Progress::at(Some(&t), false, later),
            Some(progress(102_000, 238_000)),
            "frozen while paused"
        );
        let unknown = Timeline { end_ms: 0, ..t };
        assert_eq!(Progress::at(Some(&unknown), true, later), None);
        assert_eq!(Progress::at(None, true, later), None);
        assert_eq!(progress(500, 0).fraction(), None);
        assert_eq!(progress(300_000, 238_000).fraction(), Some(1.0), "clamped");
    }

    #[test]
    fn compact_progress_line_stays_inside_the_shape() {
        use super::super::geometry::{ShapeKind, shape_contains, shape_for};
        for style in [Style::Pill, Style::Notch] {
            let s = shape_for(style, ShapeKind::MediaCompact);
            let line = |pos| compact_progress(style, s, progress(pos, 1_000)).unwrap();

            let empty = line(0);
            assert_eq!(empty.fill.w, 0.0);
            let half = line(500);
            assert!((half.fill.w - half.track.w / 2.0).abs() < 0.01);
            let full = line(1_000);
            assert_eq!(full.fill, full.track);
            assert_eq!(compact_progress(style, s, progress(500, 0)), None);

            let t = full.track;
            assert_eq!(t.h, PROGRESS_LINE_H);
            // Along the bottom edge, under the art, centred, most of the width.
            assert!((t.bottom() - (s.y + s.h - PROGRESS_LINE_BOTTOM)).abs() < 0.01);
            assert!(t.y >= compact_layout(s).art.bottom(), "{style:?} {t:?}");
            assert!(((t.x - s.x) - (s.x + s.w - t.right())).abs() < 0.01);
            assert!(t.w >= s.w * 0.8, "{style:?} {t:?}");
            // Clear of the rounded corners at both ends.
            for (x, y) in [
                (t.x, t.y),
                (t.x, t.bottom()),
                (t.right() - 0.01, t.y),
                (t.right() - 0.01, t.bottom()),
            ] {
                assert!(shape_contains(style, s, x, y), "{style:?} ({x}, {y})");
            }
        }
    }

    fn sizes(cache: &[CachedArt<u32>]) -> Vec<(usize, u32)> {
        cache.iter().map(|a| (a.key.0, a.pixels)).collect()
    }

    #[test]
    fn art_is_cached_per_drawn_size() {
        let mut cache: Vec<CachedArt<u32>> = Vec::new();
        let track = art_key(&[1; 100]);
        assert_eq!(art_lookup(&mut cache, &track, 36, ArtKind::Crop), None);
        art_store(&mut cache, track.clone(), 36, ArtKind::Crop, Some(1));
        art_store(&mut cache, track.clone(), 128, ArtKind::Fit, Some(2));
        art_store(&mut cache, track.clone(), BLUR_SIDE, ArtKind::Blurred, Some(3));
        // The notch, the Music page picture and its blurred copy all stay decoded: no decode per frame.
        assert_eq!(art_lookup(&mut cache, &track, 36, ArtKind::Crop), Some(Some(1)));
        assert_eq!(art_lookup(&mut cache, &track, 128, ArtKind::Fit), Some(Some(2)));
        assert_eq!(art_lookup(&mut cache, &track, BLUR_SIDE, ArtKind::Blurred), Some(Some(3)));
        assert_eq!(art_lookup(&mut cache, &track, 128, ArtKind::Crop), None, "same size, other kind");
        assert_eq!(sizes(&cache), [(100, BLUR_SIDE), (100, 128), (100, 36)], "most recent first");
        // A fourth entry (a DPI change) evicts the least recently used one.
        art_store(&mut cache, track.clone(), 54, ArtKind::Crop, Some(4));
        assert_eq!(sizes(&cache), [(100, 54), (100, BLUR_SIDE), (100, 128)]);
        // A failed decode is remembered, so bad bytes are not retried.
        let bad = art_key(&[9; 10]);
        art_store(&mut cache, bad.clone(), 36, ArtKind::Crop, None);
        assert_eq!(art_lookup(&mut cache, &bad, 36, ArtKind::Crop), Some(None));
        // A new track drops the old one's art.
        assert_eq!(sizes(&cache), [(10, 36)]);
    }

    /// A `w` x `h` surface whose pixel (x, y) bytes are all `1 + (x + y * w)
    /// mod 250` (never 0), rows `stride` bytes apart.
    fn surface_with_stride(w: usize, h: usize, stride: usize) -> Vec<u8> {
        let mut v = vec![0u8; stride * h];
        for y in 0..h {
            for x in 0..w {
                let b = (1 + (x + y * w) % 250) as u8;
                v[y * stride + x * 4..y * stride + x * 4 + 4].fill(b);
            }
        }
        v
    }

    /// What a WIC lock of `rect` hands out: the bytes from the rect's top-left.
    fn lock_of(full: &[u8], stride: usize, rect: dirty::RectI) -> &[u8] {
        &full[rect.top as usize * stride + rect.left as usize * 4..]
    }

    fn check_copy(rect: dirty::RectI) {
        let (w, h) = (10usize, 7usize);
        // The source rows are padded (stride larger than the width).
        let src_stride = w * 4 + 12;
        let src = surface_with_stride(w, h, src_stride);
        let mut dst = vec![0xEEu8; w * 4 * h];
        assert!(copy_rect(lock_of(&src, src_stride, rect), src_stride, &mut dst, w * 4, rect));
        for y in 0..h {
            for x in 0..w {
                let inside = (rect.left as usize..rect.right as usize).contains(&x)
                    && (rect.top as usize..rect.bottom as usize).contains(&y);
                let got = &dst[y * w * 4 + x * 4..y * w * 4 + x * 4 + 4];
                if inside {
                    let want = &src[y * src_stride + x * 4..y * src_stride + x * 4 + 4];
                    assert_eq!(got, want, "pixel {x},{y} inside {rect:?}");
                } else {
                    assert_eq!(got, [0xEE; 4], "pixel {x},{y} outside {rect:?} touched");
                }
            }
        }
    }

    #[test]
    fn copy_rect_in_the_middle() {
        check_copy(dirty::RectI { left: 3, top: 2, right: 8, bottom: 5 });
    }

    #[test]
    fn copy_rect_at_the_edges() {
        check_copy(dirty::RectI { left: 0, top: 0, right: 4, bottom: 3 });
        check_copy(dirty::RectI { left: 6, top: 4, right: 10, bottom: 7 });
        check_copy(dirty::RectI { left: 0, top: 6, right: 10, bottom: 7 });
        check_copy(dirty::RectI { left: 9, top: 0, right: 10, bottom: 7 });
    }

    #[test]
    fn copy_rect_over_the_full_surface() {
        check_copy(dirty::RectI { left: 0, top: 0, right: 10, bottom: 7 });
    }

    #[test]
    fn copy_rect_refuses_short_buffers() {
        let rect = dirty::RectI { left: 2, top: 1, right: 6, bottom: 4 };
        let mut dst = vec![0u8; 10 * 4 * 7];
        // A source one byte short of (rows - 1) * stride + row bytes.
        let src = vec![1u8; 2 * 56 + 16 - 1];
        assert!(!copy_rect(&src, 56, &mut dst, 40, rect));
        assert!(dst.iter().all(|&b| b == 0), "nothing copied");
        // A destination too small for the rect.
        let src = vec![1u8; 2 * 56 + 16];
        // Needs (1 + 2) * 40 + 2 * 4 + 16 = 144 bytes.
        let mut small = vec![0u8; 143];
        assert!(!copy_rect(&src, 56, &mut small, 40, rect));
        // An empty rect is not a copy.
        let none = dirty::RectI { left: 3, top: 3, right: 3, bottom: 5 };
        assert!(!copy_rect(&src, 56, &mut dst, 40, none));
    }

    // The play's painting needs a window and a surface, which a test has
    // not; what it decides and the geometry it clips with need neither.
    use crate::config::Style;
    use crate::ui::geometry::idle_layout_lead;
    use crate::ui::play::shape::Dent;
    use crate::ui::play::testing::shape;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    const SIZES: [(f32, f32); 2] = [(160.0, 28.0), (300.0, 44.0)];

    fn renderer() -> Renderer {
        // Each test runs on its own thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Renderer::new().expect("a renderer needs only COM, no window")
    }

    fn contains(g: &ID2D1Geometry, x: f32, y: f32) -> bool {
        unsafe { g.FillContainsPoint(Vector2::new(x, y), None, 0.1) }
            .expect("contains")
            .as_bool()
    }

    /// A deep dent pulled up into the middle of the lip, plus a squeeze.
    fn dented() -> Deform {
        Deform {
            dents: vec![Dent { u: 0.5, depth: -0.25, width: 0.6 }],
            squeeze: 0.06,
            ..Deform::default()
        }
    }

    #[test]
    fn a_pulled_in_or_shifted_notch_leaves_no_ledge_at_its_shoulder() {
        // The shoulder's foot is where the body's side is: just above it and
        // just below it the island's left edge is in the same place.
        let r = renderer();
        for (w, h) in [(160.0, 28.0), (190.0, 34.0), (300.0, 44.0)] {
            let s = shape(Style::Notch, w, h);
            let foot = s.y + crate::ui::geometry::shoulder_depth(s);
            for d in [
                Deform { bulge_left: -2.2, squeeze: 0.018, ..Deform::default() },
                Deform { jolt: 1.6, ..Deform::default() },
                Deform { jolt: -1.6, ..Deform::default() },
            ] {
                let island = r.island_geometry(Style::Notch, s, Some(&d)).unwrap();
                let edge = |y: f32| (0..800).map(|i| s.x - 6.0 + i as f32 * 0.025).find(|&x| contains(&island, x, y)).unwrap_or(f32::NAN);
                let (above, below) = (edge(foot - 0.4), edge(foot + 0.4));
                assert!((above - below).abs() < 0.5, "{w}x{h} {d:?}: {above} above the foot, {below} below");
            }
        }
    }

    #[test]
    fn a_rocking_notch_leaves_no_ledge_at_its_shoulder() {
        // Petak umpet's pounce rocks the Notch about the screen edge by up to
        // 2.4 degrees: on the side that swings in, the body's side must meet
        // the static shoulder's foot, with no step between them.
        let r = renderer();
        for (w, h) in [(160.0, 28.0), (190.0, 34.0), (300.0, 44.0)] {
            let s = shape(Style::Notch, w, h);
            let foot = s.y + crate::ui::geometry::shoulder_depth(s);
            for swing_deg in [-2.6, -1.2, 1.2, 2.6] {
                let d = Deform { swing_deg, ..Deform::default() };
                let island = r.island_geometry(Style::Notch, s, Some(&d)).unwrap();
                let left = |y: f32| (0..1200).map(|i| s.x - 10.0 + i as f32 * 0.025).find(|&x| contains(&island, x, y)).unwrap_or(f32::NAN);
                let right = |y: f32| (0..1200).map(|i| s.x + s.w + 10.0 - i as f32 * 0.025).find(|&x| contains(&island, x, y)).unwrap_or(f32::NAN);
                for (side, edge) in [("left", &left as &dyn Fn(f32) -> f32), ("right", &right)] {
                    let (above, below) = (edge(foot - 0.4), edge(foot + 0.4));
                    assert!((above - below).abs() < 0.2, "{w}x{h} swing {swing_deg} {side}: {above} above the foot, {below} below");
                }
            }
        }
    }

    fn play_frame(spread: f32) -> PlayFrame {
        PlayFrame {
            deform: Deform::default(),
            beat: Beat { spread, alpha: 1.0, t: 0.0, cut_at: None },
            digits: [DigitFx::IDENTITY; 5],
            slot: Slot::App,
            halo: 1.0,
            parts: Vec::new(),
        }
    }

    #[test]
    fn a_played_island_is_the_deformed_outline_and_not_the_resting_shape() {
        let r = renderer();
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let s = shape(style, w, h);
                let cx = s.x + s.w / 2.0;
                let played = r.island_geometry(style, s, Some(&dented())).unwrap();
                let rest = r.island_geometry(style, s, None).unwrap();
                let case = format!("{style:?} {w}x{h}");
                // Just above the lip's middle: inside the resting island,
                // and in the hole the dent pulled up.
                let dent_hole = (cx, s.y + s.h - 1.0);
                assert!(contains(&rest, dent_hole.0, dent_hole.1), "{case}: rest");
                assert!(!contains(&played, dent_hole.0, dent_hole.1), "{case}: dent");
                // The path is filled, not hollow, and the dent stays near the lip.
                assert!(contains(&played, cx, s.y + 3.0), "{case}: body");
                assert!(contains(&played, s.x + 0.2 * s.w, s.y + s.h - 4.0), "{case}: off the dent");
                // And it ends at the outline.
                assert!(!contains(&played, cx, s.y + s.h + 3.0), "{case}: below");
                assert!(!contains(&played, s.x - 20.0, s.y + s.h / 2.0), "{case}: beside");
            }
        }
    }

    /// Whether `p` lies within `band` of `g`'s outline.
    fn near_edge(g: &ID2D1Geometry, p: Vector2, band: f32) -> bool {
        unsafe { g.StrokeContainsPoint(p, band, None::<&ID2D1StrokeStyle>, None, 0.05) }
            .expect("stroke")
            .as_bool()
    }

    #[test]
    fn a_play_at_rest_covers_exactly_what_the_resting_island_does() {
        // Every play starts and ends at rest, and the renderer swaps one path
        // builder for the other at those moments: any area on which they
        // differ is a pop. Compared on a grid across the island and the
        // Notch's shoulders; a point within a tenth of a dip of either
        // outline is left out (the played one is a polyline, 0.04 off at most).
        let r = renderer();
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in [(160.0, 28.0), (190.0, 34.0), (300.0, 44.0)] {
                let s = shape(style, w, h);
                let played = r.island_geometry(style, s, Some(&Deform::default())).unwrap();
                let rest = r.island_geometry(style, s, None).unwrap();
                let reach = crate::ui::geometry::shoulder_depth(s) + 4.0;
                let (mut seen, mut wrong) = (0, Vec::new());
                let mut y = s.y - 3.0 + 0.13;
                while y < s.y + s.h + 3.0 {
                    let mut x = s.x - reach + 0.07;
                    while x < s.x + s.w + reach {
                        let p = Vector2::new(x, y);
                        if !near_edge(&rest, p, 0.2) && !near_edge(&played, p, 0.2) {
                            seen += 1;
                            if contains(&rest, x, y) != contains(&played, x, y) {
                                wrong.push((x, y));
                            }
                        }
                        x += 0.4;
                    }
                    y += 0.4;
                }
                let case = format!("{style:?} {w}x{h}");
                assert!(seen > 1000, "{case}: only {seen} points compared");
                assert!(wrong.is_empty(), "{case}: {} of {seen} differ, first {:?}", wrong.len(), &wrong[..wrong.len().min(5)]);
            }
        }
    }

    #[test]
    fn a_swinging_notch_grows_no_wedge_on_its_low_side() {
        // The screen edge does not swing, so neither do the shoulders joining
        // the body to it. Joined to the rotated body instead, the low corner
        // (below the edge by w/2 * sin(swing)) drew a tooth outside the side
        // line, inside the triangle (extension point, shoulder point, corner).
        let r = renderer();
        for (w, h) in [(190.0, 34.0), (300.0, 44.0)] {
            for swing_deg in [-12.0, -3.4, 3.4, 12.0] {
                let s = shape(Style::Notch, w, h);
                let sh = crate::ui::geometry::shoulder_depth(s);
                let deform = Deform { swing_deg, ..Deform::default() };
                let pts = outline(Style::Notch, s, &deform);
                let n = pts.len();
                let island = r.island_geometry(Style::Notch, s, Some(&deform)).unwrap();
                // Only the body, for telling it from a wedge.
                let body = r.played_path(Style::Pill, s, &Deform::default(), &pts).unwrap().cast().unwrap();
                let unit = |from: (f32, f32), to: (f32, f32)| {
                    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                    let len = dx.hypot(dy);
                    (dx / len, dy / len)
                };
                let (down_l, down_r) = (unit(pts[0], pts[1]), unit(pts[n - 1], pts[n - 2]));
                // The corner that swung below the edge.
                let (corner, ext, out, edge, side) = if pts[1].1 > pts[n - 2].1 {
                    (pts[1], pts[0], (-down_l.1, down_l.0), s.x, -1.0)
                } else {
                    (pts[n - 2], pts[n - 1], (down_r.1, -down_r.0), s.x + s.w, 1.0)
                };
                let outer = (corner.0 + out.0 * sh, corner.1 + out.1 * sh);
                let mut seen = 0;
                for i in 1..9 {
                    for j in 1..9 {
                        let (a, b) = (i as f32 / 10.0, j as f32 / 10.0);
                        if a + b > 0.9 {
                            continue;
                        }
                        let x = corner.0 + a * (outer.0 - corner.0) + b * (ext.0 - corner.0);
                        let y = corner.1 + a * (outer.1 - corner.1) + b * (ext.1 - corner.1);
                        // Below the edge, outside the side line, and neither under
                        // the shoulder at rest (outside the circle of radius sh
                        // about (edge -+ sh, sh), near it too) nor in the body.
                        let (cx, cy) = (edge + side * sh, s.y + sh);
                        let away = (x - edge) * side;
                        let in_fillet = away <= sh && y <= s.y + sh && (x - cx).hypot(y - cy) >= sh - 0.5;
                        if y < 1.0 || away < 0.3 || in_fillet || contains(&body, x, y) {
                            continue;
                        }
                        seen += 1;
                        assert!(!contains(&island, x, y), "{w}x{h} swing {swing_deg}: wedge at ({x:.1}, {y:.1})");
                    }
                }
                assert!(seen > 5, "{w}x{h} swing {swing_deg}: only {seen} points in the wedge");
            }
        }
    }

    #[test]
    fn the_notchs_shoulders_follow_a_squeeze_and_flare_to_the_screen_edge() {
        let r = renderer();
        let s = shape(Style::Notch, 190.0, 34.0);
        let sh = crate::ui::geometry::shoulder_depth(s);
        let deform = Deform { squeeze: 0.1, ..Deform::default() };
        let pts = outline(Style::Notch, s, &deform);
        let played = r.island_geometry(Style::Notch, s, Some(&deform)).unwrap();
        let (left, right) = (pts[0].0, pts[pts.len() - 1].0);
        assert!(left > s.x + 5.0, "the premise: the body is squeezed in");
        for (edge, out) in [(left, -1.0), (right, 1.0)] {
            // Out on the flare, up at the edge: inside. Out on it but lower
            // down, where the fillet has curved back to the side: outside.
            assert!(contains(&played, edge + out * 3.0, 0.5), "flare at {edge}");
            assert!(!contains(&played, edge + out * 3.0, 8.0), "below the flare at {edge}");
            assert!(!contains(&played, edge + out * (sh + 2.0), 0.5), "past the flare at {edge}");
            assert!(contains(&played, edge - out * 3.0, 8.0), "the body at {edge}");
        }
    }

    #[test]
    fn a_swinging_notch_still_fills_the_screen_edge_from_end_to_end() {
        // The outline holds extra points above the edge when it swings; a path
        // that stopped at the usual count would leave a hole there.
        let r = renderer();
        for swing_deg in [-12.0, 12.0] {
            let s = shape(Style::Notch, 190.0, 34.0);
            let deform = Deform { swing_deg, ..Deform::default() };
            let pts = outline(Style::Notch, s, &deform);
            assert!(pts.len() > crate::ui::play::shape::OUTLINE_PTS, "the premise");
            let played = r.island_geometry(Style::Notch, s, Some(&deform)).unwrap();
            for x in [s.x + 3.0, s.x + s.w / 2.0, s.x + s.w - 3.0] {
                assert!(contains(&played, x, 0.5), "swing {swing_deg}, x {x}");
            }
            // The shoulders stay on the screen edge, where they rest.
            for out in [-1.0, 1.0] {
                let x = if out < 0.0 { s.x } else { s.x + s.w } + out * 3.0;
                assert!(contains(&played, x, 0.5), "swing {swing_deg}: the flare at {x}");
            }
        }
    }

    #[test]
    fn outside_the_island_is_the_window_less_the_island_as_it_is_deformed() {
        let r = renderer();
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let s = shape(style, w, h);
                let cx = s.x + s.w / 2.0;
                let window = Rect { x: s.x - 40.0, y: 0.0, w: s.w + 80.0, h: 150.0 };
                let pts = outline(style, s, &dented());
                let island = r.island_geometry(style, s, Some(&dented())).unwrap();
                let out = r.cut_out(window, &island).unwrap();
                let case = format!("{style:?} {w}x{h}");
                assert!(!contains(&out, cx, s.y + 3.0), "{case}: inside the island");
                assert!(contains(&out, cx, s.y + s.h + 3.0), "{case}: below it");
                assert!(contains(&out, s.x - 20.0, s.y + s.h / 2.0), "{case}: beside it");
                // The dent opens the clip up where the resting island was.
                assert!(contains(&out, cx, s.y + s.h - 1.0), "{case}: in the dent");
                // And nothing beyond the window.
                assert!(!contains(&out, s.x - 60.0, 20.0), "{case}: outside the window");
                // However the outline winds: the same outline listed the other
                // way round leaves the same island out.
                let backwards: Vec<_> = pts.iter().rev().copied().collect();
                let island = r.played_path(style, s, &dented(), &backwards).unwrap().cast().unwrap();
                let out = r.cut_out(window, &island).unwrap();
                assert!(!contains(&out, cx, s.y + 3.0), "{case}: wound the other way");
                // At rest it is the resting shape that is left out.
                let rest = r.island_geometry(style, s, None).unwrap();
                let out = r.cut_out(window, &rest).unwrap();
                assert!(!contains(&out, cx, s.y + s.h - 1.0), "{case}: rest");
            }
        }
    }

    #[test]
    fn only_the_idle_island_plays() {
        let p = play_frame(1.0);
        assert!(playing(Some(&p), &View::Idle, false).is_some());
        assert!(playing(None, &View::Idle, false).is_none(), "no play, no play");
        assert!(playing(Some(&p), &View::Idle, true).is_none(), "shrunk to the eyes");
        assert!(playing(Some(&p), &View::MediaCompact, false).is_none());
        assert!(playing(Some(&p), &View::Hidden, false).is_none());
    }

    #[test]
    fn a_play_moves_the_mascot_and_the_clock_apart_by_its_spread() {
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let s = shape(style, w, h);
                let rest = idle_layout_lead(s, true, true, 0.0);
                let at = |spread: f32| play_layout(rest, s, Some(&play_frame(spread)));
                let case = format!("{style:?} {w}x{h}");
                assert_eq!(play_layout(rest, s, None), rest, "{case}: no play");
                assert_eq!(at(0.0), rest, "{case}: no spread");
                let (half, full) = (at(0.5), at(1.0));
                let (rest_robot, rest_clock) = (rest.robot.unwrap(), rest.clock.unwrap());
                assert!(full.robot.unwrap().x < rest_robot.x, "{case}: the mascot goes left");
                assert!(full.clock.unwrap().x > rest_clock.x, "{case}: the clock goes right");
                // The spread is the beat's, not a fixed one.
                assert!(half.robot.unwrap().x < rest_robot.x, "{case}");
                assert!(half.robot.unwrap().x > full.robot.unwrap().x, "{case}");
                assert!(half.clock.unwrap().x > rest_clock.x, "{case}");
                assert!(half.clock.unwrap().x < full.clock.unwrap().x, "{case}");
                // Both stay inside the island's width.
                assert!(full.robot.unwrap().x >= s.x, "{case}");
                assert!(full.clock.unwrap().right() <= s.x + s.w, "{case}");
            }
        }
    }

    /// A `Frame` of nothing: the idle island with every list empty, running
    /// `play` if given, for `f` to look at (its views borrow locals).
    fn with_frame<R>(play: Option<PlayFrame>, f: impl FnOnce(&Frame) -> R) -> R {
        with_frame_clock(play, None, f)
    }

    /// `with_frame` with the idle clock showing `clock`.
    fn with_frame_clock<R>(
        play: Option<PlayFrame>,
        clock: Option<String>,
        f: impl FnOnce(&Frame) -> R,
    ) -> R {
        with_frame_all(play, clock, None, 1.0, f)
    }

    /// `with_frame_clock` with the mascot `robot` and the island's fill at
    /// `fill_alpha`.
    fn with_frame_all<R>(
        play: Option<PlayFrame>,
        clock: Option<String>,
        robot: Option<RobotFrame>,
        fill_alpha: f32,
        f: impl FnOnce(&Frame) -> R,
    ) -> R {
        with_frame_tweaked(play, clock, robot, fill_alpha, |_| {}, f)
    }

    /// `with_frame_all` with `tweak` applied to the frame before `f` sees it.
    fn with_frame_tweaked<R>(
        play: Option<PlayFrame>,
        clock: Option<String>,
        robot: Option<RobotFrame>,
        fill_alpha: f32,
        tweak: impl FnOnce(&mut Frame),
        f: impl FnOnce(&Frame) -> R,
    ) -> R {
        use crate::calendar::CalStatus;
        let today = NaiveDate::from_ymd_opt(2026, 11, 14).unwrap();
        let now = today.and_hms_opt(12, 0, 0).unwrap();
        let (output, echoes) = (Output::default(), Echoes::default());
        let (set, vetoes) = (Default::default(), Default::default());
        let rec_devices = [String::new(), String::new()];
        let (details, logos) = (Default::default(), Default::default());
        let mut frame = Frame {
            view: &View::Idle,
            media: None,
            pomodoro: &Pomodoro::new(Default::default()),
            rec: None,
            caption: None,
            now: Instant::now(),
            today,
            page: Page::ALL[0],
            strip: None,
            cal_view: CalView::Month,
            cal_anchor: today,
            cal_selected: today,
            calendar: &CalendarSnapshot::empty(CalStatus::Ok, today),
            mixer: None,
            shelf: &[],
            shelf_drag: false,
            shelf_motion: &ShelfMotion::default(),
            shelf_thumbs: &ShelfThumbs::default(),
            shelf_preview: None,
            phone: None,
            phone_on: false,
            devices: DevicesView {
                list: &[],
                ejecting: &set,
                vetoes: &vetoes,
                expanded: None,
                scroll: 0.0,
            },
            record: RecordView {
                sources: crate::model::RecSources { mic: true, system: false },
                recent: &[],
                devices: &rec_devices,
                tab: crate::model::RecKind::Audio,
                discard_armed: false,
                captions_on: false,
                total: 0,
                missing: [false; 2],
                quality: String::new(),
                mute_hotkey: None,
                start_hotkey: None,
                today,
            },
            notes: &[],
            notes_view: NotesView::Cards,
            notes_scroll: 0.0,
            reminders: &[],
            reminders_page: 0,
            day_page: 0,
            page_slide: 0.0,
            page_trail: [None, None],
            page_from: None,
            pages: Vec::new(),
            dock: DockFrame::default(),
            tiles: Vec::new(),
            palette: theme::island(Accent::default(), theme::Surface::Espresso),
            cat: CatLook::default(),
            notch_style: NotchStyle::Plain,
            notch_tint: Accent::default().rgb(),
            fill_alpha,
            legibility: 0.0,
            clock,
            idle_lead: 0.0,
            lyric: None,
            lyric_scroll: 0.0,
            lyric_prev_scroll: 0.0,
            lyrics_on: false,
            lyrics_card_open: false,
            volume: None,
            cli: CliView {
                output: &output,
                echoes: &echoes,
                scroll: 0,
                run: Default::default(),
                shell: Default::default(),
                cwd: "",
                input: "",
                selection: (0, 0),
                focused: false,
                suggestions: Vec::new(),
                selected: 0,
                tall: false,
                from_explorer: false,
                menu: None,
            },
            clip: ClipView::empty(now),
            notif: NotifView {
                items: &[],
                logos: &logos,
                selected: None,
                scroll: 0,
                cap: 0,
                record: false,
                paused: false,
                no_access: false,
                armed: false,
                now: Local::now(),
            },
            search: SearchView {
                query: "",
                selection: (0, 0),
                focused: false,
                results: &[],
                selected: 0,
                details: &details,
                indexing: false,
            },
            arrange: Default::default(),
            progress: None,
            robot,
            eyes: false,
            peek_mix: 0.0,
            eyes_pose: Default::default(),
            eq_heights: None,
            robot_fades: false,
            system: None,
            cleaner: None,
            shot: None,
            clip_notice: None,
            video_notice: None,
            toast_logo: None,
            toast_slot_w: 0.0,
            toast_slot: None,
            toast_dot: false,
            strip_badge: None,
            strip_motion: None,
            notice_close: None,
            transit: Transit::default(),
            full_redraw: false,
            play,
            glass: None,
            glass_fade: None,
        };
        tweak(&mut frame);
        f(&frame)
    }

    /// Terracotta on Espresso, the terracotta cat's tint, drawn in `style`
    /// as `view`.
    fn notch_styled(style: NotchStyle, view: &'static View) -> impl FnOnce(&mut Frame) {
        move |frame| {
            frame.view = view;
            frame.palette = theme::island(Accent::Terracotta, theme::Surface::Espresso);
            frame.notch_style = style;
            frame.notch_tint = 0xE2683C;
        }
    }

    /// `view` for a `&'static` frame field.
    fn leak(view: View) -> &'static View {
        Box::leak(Box::new(view))
    }

    /// What `island_fill` gives for `frame`, with the renderer on the
    /// frame's palette (as `draw` sets it).
    fn fill_of(r: &mut Renderer, frame: &Frame) -> IslandFill {
        r.palette = frame.palette;
        r.island_fill(frame)
    }

    fn a_notice() -> View {
        View::Notice(Notice {
            key: "n".into(),
            source: "Vale".into(),
            title: "Title".into(),
            body: "Body".into(),
            kind: NoticeKind::ClaudeWaiting {
                session_id: "s".into(),
            },
        })
    }

    #[test]
    fn a_plain_frame_fills_exactly_as_before() {
        let mut r = renderer();
        for fill in [1.0, 0.42] {
            let got = with_frame_all(None, None, None, fill, |frame| fill_of(&mut r, frame));
            let surface = r.palette.surface;
            assert_eq!(got, IslandFill::Solid { rgb: surface, alpha: fill });
        }
        // The shrunk pill still blends to the face as `peek_fill` says.
        let got = with_frame_tweaked(None, None, None, 0.42, |f| f.peek_mix = 0.5, |frame| {
            fill_of(&mut r, frame)
        });
        let face = peek_face(CatLook::default(), r.palette.surface).fill;
        let (rgb, alpha) = peek_fill(r.palette.surface, 0.42, face, 0.5);
        assert_eq!(got, IslandFill::Solid { rgb, alpha });
    }

    #[test]
    fn gradient_fill_uses_the_surface_on_top_and_the_capped_bottom() {
        use super::super::notch_colour::{CLOSED_T, PANEL_T, bottom};
        let mut r = renderer();
        let (surface, tint) = (0x17120F, 0xE2683C);
        let accent = Accent::Terracotta.rgb();
        let fill = |r: &mut Renderer, style, view| {
            with_frame_tweaked(None, None, None, 1.0, notch_styled(style, view), |frame| {
                fill_of(r, frame)
            })
        };
        assert_eq!(
            fill(&mut r, NotchStyle::Gradient, leak(View::Idle)),
            IslandFill::Gradient {
                top: surface,
                bottom: bottom(surface, tint, CLOSED_T, None),
                alpha: 1.0,
            }
        );
        assert_eq!(
            fill(&mut r, NotchStyle::Gradient, leak(View::Panel(Page::Media))),
            IslandFill::Gradient {
                top: surface,
                bottom: bottom(surface, tint, PANEL_T, Some(accent)),
                alpha: 1.0,
            }
        );
        assert_eq!(
            fill(&mut r, NotchStyle::Gradient, leak(a_notice())),
            IslandFill::Gradient {
                top: surface,
                bottom: bottom(surface, tint, CLOSED_T, Some(accent)),
                alpha: 1.0,
            }
        );
        // Jadi muka leaves a notice to Gradasi.
        assert_eq!(
            fill(&mut r, NotchStyle::Face, leak(a_notice())),
            fill(&mut r, NotchStyle::Gradient, leak(a_notice()))
        );
    }

    #[test]
    fn gradient_stops_carry_the_see_through_alpha() {
        let mut r = renderer();
        let see_through =
            crate::ui::notch_fill::fill_alpha(crate::config::NotchFill::Transparent, 30);
        assert!(see_through < 1.0);
        let got = with_frame_tweaked(
            None,
            None,
            None,
            see_through,
            notch_styled(NotchStyle::Gradient, leak(View::Idle)),
            |frame| fill_of(&mut r, frame),
        );
        let IslandFill::Gradient { alpha, .. } = got else {
            panic!("{got:?}");
        };
        assert_eq!(alpha, see_through);
    }

    #[test]
    fn a_gradient_shrinking_to_the_eyes_ends_on_the_face() {
        let mut r = renderer();
        let got = with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            |f| {
                notch_styled(NotchStyle::Gradient, leak(View::Idle))(f);
                f.peek_mix = 1.0;
            },
            |frame| fill_of(&mut r, frame),
        );
        let face = peek_face(CatLook::default(), 0x17120F).fill;
        assert_eq!(got, IslandFill::Gradient { top: face, bottom: face, alpha: 1.0 });
    }

    #[test]
    fn the_gradient_is_painted_from_the_surface_down_to_the_bottom() {
        let mut r = renderer();
        let s = shape(Style::Notch, 190.0, 34.0);
        let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 4.0);
        let (px, want) = with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            notch_styled(NotchStyle::Gradient, leak(View::Idle)),
            |frame| {
                let want = fill_of(&mut r, frame);
                let px = painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap());
                (px, want)
            },
        );
        let IslandFill::Gradient { top, bottom, .. } = want else {
            panic!("{want:?}");
        };
        let x = ((s.x + s.w / 2.0) * r.scale) as usize;
        let rgb_at = |y: usize| {
            let i = (y * px.w + x) * 4;
            let b = &px.bgra[i..i + 4];
            (b[3], u32::from(b[2]) << 16 | u32::from(b[1]) << 8 | u32::from(b[0]))
        };
        let near = |a: u32, b: u32| {
            [16, 8, 0]
                .iter()
                .all(|sh| ((a >> sh) & 0xFF).abs_diff((b >> sh) & 0xFF) <= 2)
        };
        let first = (0..px.h).find(|&y| rgb_at(y).0 == 255).expect("an opaque top row");
        let last = (0..px.h).rev().find(|&y| rgb_at(y).0 == 255).expect("an opaque bottom row");
        assert!(near(rgb_at(first).1, top), "{:06X} vs {top:06X}", rgb_at(first).1);
        assert!(near(rgb_at(last).1, bottom), "{:06X} vs {bottom:06X}", rgb_at(last).1);
    }

    #[test]
    fn the_gradient_colour_at_a_height_is_the_brush_s() {
        let g = NotchGrad { y: 10.0, h: 40.0, top: 0x000000, bottom: 0xC8C8C8 };
        assert_eq!(g.at(0.0), 0x000000);
        assert_eq!(g.at(10.0 + 40.0 * TOP_STOP), 0x000000);
        assert_eq!(g.at(10.0 + 40.0 * (TOP_STOP + 1.0) / 2.0), 0x646464);
        assert_eq!(g.at(50.0), 0xC8C8C8);
        assert_eq!(g.at(90.0), 0xC8C8C8);
    }

    #[test]
    fn the_fill_turns_into_the_panel_s_with_the_shape() {
        use super::super::geometry::ShapeKind;
        let rest = shape_for(Style::Notch, panel_kind(Page::ALL[0], false, false, false));
        let floor = 34.0;
        let at = |view: &'static View, leaving: Option<Page>, h: f32| {
            with_frame_tweaked(
                None,
                None,
                None,
                1.0,
                |f| {
                    f.view = view;
                    f.transit.leaving = leaving;
                    f.transit.fade_floor_h = floor;
                },
                |frame| panel_share(Style::Notch, ShapeRect { h, ..rest }, frame),
            )
        };
        let panel = leak(View::Panel(Page::ALL[0]));
        assert_eq!(at(panel, None, rest.h), 1.0);
        assert_eq!(at(panel, None, floor), 0.0);
        let half = floor + (rest.h - floor) / 2.0;
        assert!((at(panel, None, half) - 0.5).abs() < 1e-4);
        // Closing: the same share on the way down.
        let idle = leak(View::Idle);
        assert_eq!(at(idle, Some(Page::ALL[0]), rest.h), 1.0);
        assert!((at(idle, Some(Page::ALL[0]), half) - 0.5).abs() < 1e-4);
        assert_eq!(at(idle, None, half), 0.0);
        let compact = shape_for(Style::Notch, ShapeKind::MediaCompact);
        assert_eq!(at(idle, None, compact.h), 0.0);
    }

    #[test]
    fn a_panel_resizing_into_another_stays_the_panel_s() {
        // Panel (290) into the enlarged CLI (440): the morph keeps the
        // content at 1 with a floor far under the closed views
        // (`floor_for_alpha(290, 440, 1.0)`), which must not read as closing.
        let tall = shape_for(Style::Notch, ShapeKind::PanelTall);
        let small = shape_for(Style::Notch, ShapeKind::Panel);
        let floor = (small.h - 0.7 * tall.h) / 0.3;
        let at = |h: f32, floor: f32| {
            with_frame_tweaked(
                None,
                None,
                None,
                1.0,
                |f| {
                    f.view = leak(View::Panel(Page::Cli));
                    f.page = Page::Cli;
                    f.cli.tall = true;
                    f.transit.fade_floor_h = floor;
                },
                |frame| panel_share(Style::Notch, ShapeRect { h, ..tall }, frame),
            )
        };
        for h in [small.h, (small.h + tall.h) / 2.0, tall.h] {
            assert_eq!(at(h, floor), 1.0, "{h}");
        }
        // Opening the tall one from the closed island: all panel by the
        // smallest panel's height, never a jump.
        assert_eq!(at(34.0, 34.0), 0.0);
        assert!((at(34.0 + (small.h - 34.0) / 2.0, 34.0) - 0.5).abs() < 1e-4);
        assert_eq!(at(small.h, 34.0), 1.0);
    }

    #[test]
    fn the_bottom_turns_into_a_notice_s_with_the_shape() {
        let closed = NOTCH_H_MAX as f32;
        let notice = shape_for(Style::Notch, ShapeKind::Notice).h;
        let s = |h: f32| notice_share(ShapeRect { h, ..shape(Style::Notch, 190.0, 34.0) });
        assert_eq!(s(28.0), 0.0);
        assert_eq!(s(closed), 0.0);
        assert!((s((closed + notice) / 2.0) - 0.5).abs() < 1e-4);
        assert_eq!(s(notice), 1.0);
        assert_eq!(s(shape_for(Style::Notch, ShapeKind::NoticeShot).h), 1.0);
        // Halfway, the bottom is halfway between the two caps.
        let mut r = renderer();
        let got = with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            notch_styled(NotchStyle::Gradient, leak(a_notice())),
            |frame| {
                r.palette = frame.palette;
                let b = r.bottoms(frame);
                let half = Shares { notice: 0.5, panel: 0.0, face: 0.0 };
                (r.island_fill_at(frame, half), mix(b.closed, b.notice, 0.5))
            },
        );
        let IslandFill::Gradient { bottom, .. } = got.0 else {
            panic!("{:?}", got.0);
        };
        assert_eq!(bottom, got.1);
    }

    #[test]
    fn the_bottoms_follow_the_palette_and_the_tint() {
        use super::super::notch_colour::bottom;
        let mut r = renderer();
        for (accent, tint) in [
            (Accent::Terracotta, 0xE2683C),
            (Accent::Sage, 0xE2683C),
            (Accent::Sage, 0xF6D04A),
        ] {
            let b = with_frame_tweaked(
                None,
                None,
                None,
                1.0,
                |f| {
                    notch_styled(NotchStyle::Gradient, leak(View::Idle))(f);
                    f.palette = theme::island(accent, theme::Surface::Espresso);
                    f.notch_tint = tint;
                },
                |frame| {
                    r.palette = frame.palette;
                    r.bottoms(frame)
                },
            );
            let (s, a) = (r.palette.surface, r.palette.accent);
            assert_eq!(
                b,
                Bottoms {
                    closed: bottom(s, tint, CLOSED_T, None),
                    notice: bottom(s, tint, CLOSED_T, Some(a)),
                    panel: bottom(s, tint, PANEL_T, Some(a)),
                },
                "{accent:?} {tint:06X}"
            );
        }
    }

    #[test]
    fn the_gradient_brush_is_made_again_only_when_it_changes() {
        let mut r = renderer();
        r.ensure_target(SIZE { cx: 16, cy: 16 }).unwrap();
        let rect = Rect { x: 0.0, y: 0.0, w: 190.0, h: 34.0 };
        let raw = |r: &Renderer, rect: Rect, alpha: f32| {
            r.island_gradient(rect, 0x17120F, 0x723923, alpha).unwrap().as_raw()
        };
        let first = raw(&r, rect, 1.0);
        assert_eq!(raw(&r, rect, 1.0), first);
        assert_ne!(raw(&r, rect, 0.5), first);
        assert_ne!(raw(&r, Rect { h: 40.0, ..rect }, 0.5), raw(&r, rect, 0.5));
    }

    #[test]
    fn the_halo_on_gradasi_follows_the_story_s_share() {
        let r = renderer();
        let look = CatLook::default();
        r.cat.set(look);
        r.legible.set(0.2);
        // A bottom the coat does not read on.
        let grad = NotchGrad { y: 0.0, h: 34.0, top: 0x17120F, bottom: look.head_rgb() };
        r.notch_grad.set(Some(grad));
        assert_eq!(r.halo_strength(), 0.2, "only the closed content's mascot");
        r.notch_halo.set(true);
        assert_eq!(r.halo_strength(), 1.0);
        r.halo_scale.set(0.5);
        assert_eq!(r.halo_strength(), 0.5);
        // A bottom it reads on: the see-through halo as ever.
        r.notch_grad.set(Some(NotchGrad { bottom: 0x17120F, ..grad }));
        assert_eq!(r.halo_strength(), 0.2);
    }

    #[test]
    fn rec_marks_get_a_ring_only_where_the_gradasi_hides_them() {
        let r = renderer();
        let red = theme::REC_RED;
        assert!(!r.mark_needs_ring(red, 40.0), "plain");
        let grad = NotchGrad { y: 0.0, h: 40.0, top: 0x17120F, bottom: red };
        r.notch_grad.set(Some(grad));
        assert!(r.mark_needs_ring(red, 40.0));
        assert!(!r.mark_needs_ring(red, 5.0), "on the dark top");
        r.notch_grad.set(Some(NotchGrad { bottom: 0x17120F, ..grad }));
        assert!(!r.mark_needs_ring(red, 40.0));
    }

    #[test]
    fn marks_are_judged_on_the_colours_as_painted() {
        // Shrunk to the eyes, the gradient has blended to the face: that is
        // what the marks check against, not the bottom before the blend.
        let mut r = renderer();
        let fill = with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            |f| {
                notch_styled(NotchStyle::Gradient, leak(View::Idle))(f);
                f.peek_mix = 1.0;
            },
            |frame| fill_of(&mut r, frame),
        );
        let face = peek_face(CatLook::default(), 0x17120F).fill;
        let rect = Rect { x: 0.0, y: 0.0, w: 34.0, h: 14.0 };
        let grad = NotchGrad::of(fill, rect).expect("a gradient");
        assert_eq!((grad.top, grad.bottom), (face, face));
        assert_eq!(NotchGrad::of(IslandFill::Solid { rgb: 1, alpha: 1.0 }, rect), None);
    }

    #[test]
    fn nothing_after_the_island_sees_its_gradasi() {
        let mut r = renderer();
        let s = shape(Style::Notch, 190.0, 34.0);
        let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 4.0);
        for view in [leak(View::Idle), leak(View::Panel(Page::ALL[0]))] {
            with_frame_tweaked(
                None,
                None,
                None,
                1.0,
                notch_styled(NotchStyle::Gradient, view),
                |frame| {
                    r.palette = frame.palette;
                    painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
                },
            );
            assert_eq!(r.notch_grad.get(), None);
            assert!(!r.notch_halo.get());
            assert_eq!(r.halo_scale.get(), 1.0);
            assert_eq!(r.palette, theme::island(Accent::Terracotta, theme::Surface::Espresso));
        }
    }

    #[test]
    fn gradient_marks_switch_to_text_under_3_to_1() {
        let mut r = renderer();
        let accent = Accent::Terracotta.rgb();
        let palette = with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            |f| {
                notch_styled(NotchStyle::Gradient, leak(View::MediaCompact))(f);
                f.notch_tint = accent;
            },
            |frame| {
                r.palette = frame.palette;
                r.content_palette(frame)
            },
        );
        assert_eq!(palette.accent, palette.text);
        // Plain keeps the palette as it is.
        let plain = with_frame_all(None, None, None, 1.0, |frame| {
            r.palette = frame.palette;
            r.content_palette(frame)
        });
        assert_eq!(plain, r.palette);
    }

    /// The closed compact views Jadi muka draws as the face.
    fn face_views() -> Vec<View> {
        vec![
            View::Idle,
            View::MediaCompact,
            View::MediaLyric,
            View::PomodoroCompact,
            View::RecordCompact,
            View::CaptionCompact,
            View::ScreenCountdown(3),
        ]
    }

    #[test]
    fn a_face_view_fills_with_the_face_colour() {
        let mut r = renderer();
        let face = notch_colour::face_fill(CatLook::default(), 0x17120F);
        // Whatever the see-through setting: Jadi muka is always solid.
        for view in face_views() {
            for fill in [1.0, 0.42] {
                let got = with_frame_tweaked(
                    None,
                    None,
                    None,
                    fill,
                    notch_styled(NotchStyle::Face, leak(view.clone())),
                    |frame| fill_of(&mut r, frame),
                );
                assert_eq!(got, IslandFill::Solid { rgb: face, alpha: 1.0 }, "{view:?} {fill}");
            }
        }
        // Shrunk to the eyes: the same fill, only the shape shrinks.
        let got = with_frame_tweaked(
            None,
            None,
            None,
            0.42,
            |f| {
                notch_styled(NotchStyle::Face, leak(View::Idle))(f);
                f.eyes = true;
                f.peek_mix = 1.0;
            },
            |frame| fill_of(&mut r, frame),
        );
        assert_eq!(got, IslandFill::Solid { rgb: face, alpha: 1.0 });
    }

    #[test]
    fn face_is_only_for_closed_compact_views() {
        let mut r = renderer();
        for view in [a_notice(), View::Panel(Page::Media)] {
            let fill = |r: &mut Renderer, style| {
                let tweak = notch_styled(style, leak(view.clone()));
                with_frame_tweaked(None, None, None, 1.0, tweak, |frame| fill_of(r, frame))
            };
            let got = fill(&mut r, NotchStyle::Face);
            assert!(matches!(got, IslandFill::Gradient { .. }), "{view:?}");
            assert_eq!(got, fill(&mut r, NotchStyle::Gradient), "{view:?}");
        }
    }

    #[test]
    fn the_fill_cross_fades_between_the_face_and_a_gradasi_view() {
        // A notice coming in over the face (or leaving it): the stops blend
        // from the face colour by the face's share, as the shrink does.
        let mut r = renderer();
        let (fill, b) = with_frame_tweaked(
            None,
            None,
            None,
            0.42,
            notch_styled(NotchStyle::Face, leak(a_notice())),
            |frame| {
                r.palette = frame.palette;
                let half = Shares { notice: 1.0, panel: 0.0, face: 0.5 };
                (r.island_fill_at(frame, half), r.bottoms(frame))
            },
        );
        let face = notch_colour::face_fill(CatLook::default(), 0x17120F);
        let (top, alpha) = peek_fill(0x17120F, 0.42, face, 0.5);
        assert_eq!(fill, IslandFill::Gradient { top, bottom: mix(b.notice, face, 0.5), alpha });
    }

    #[test]
    fn the_face_palette_is_used_on_closed_views_only() {
        use crate::theme::{FalkColor, Mascot};
        use notch_colour::{CREAM, INK};
        let lutino = CatLook {
            mascot: Mascot::Falk,
            falk: FalkColor::Lutino,
            ..CatLook::default()
        };
        let mut r = renderer();
        let text = |r: &mut Renderer, view: View| {
            with_frame_tweaked(
                None,
                None,
                None,
                1.0,
                |f| {
                    notch_styled(NotchStyle::Face, leak(view))(f);
                    f.cat = lutino;
                    f.notch_tint = notch_colour::tint(lutino, true, f.palette.accent);
                },
                |frame| {
                    r.palette = frame.palette;
                    r.content_palette(frame).text
                },
            )
        };
        for view in face_views() {
            assert_eq!(text(&mut r, view.clone()), INK, "{view:?}");
        }
        assert_eq!(text(&mut r, a_notice()), CREAM);
    }

    #[test]
    fn a_face_notch_paints_the_face_and_no_head() {
        use crate::ui::geometry::{face_idle_layout, face_scale, idle_layout};
        use crate::ui::robot::{FaceBoxKind, face_boxes};
        let mut r = renderer();
        let s = shape(Style::Notch, 190.0, 34.0);
        let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 4.0);
        let look = CatLook::default();
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let face = notch_colour::face_fill(look, 0x17120F);
        let px = with_frame_tweaked(
            None,
            Some("12:34".into()),
            Some(robot),
            1.0,
            |f| {
                notch_styled(NotchStyle::Face, leak(View::Idle))(f);
                // As the app sends it on a face view (`peek_mix_target`).
                f.peek_mix = 1.0;
            },
            |frame| {
                r.palette = frame.palette;
                r.cat.set(frame.cat);
                painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
            },
        );
        let k = r.scale;
        let rgb = |x: f32, y: f32| {
            let i = (((y * k) as usize) * px.w + (x * k) as usize) * 4;
            let b = &px.bgra[i..i + 4];
            u32::from(b[2]) << 16 | u32::from(b[1]) << 8 | u32::from(b[0])
        };
        let near = |a: u32, b: u32| {
            [16, 8, 0]
                .iter()
                .all(|sh| ((a >> sh) & 0xFF).abs_diff((b >> sh) & 0xFF) <= 3)
        };
        // The fill is the face colour, out to the notch's right end.
        let right = rgb(s.x + s.w - 12.0, s.y + 3.0);
        assert!(near(right, face), "{right:06X} vs {face:06X}");
        // Where the head sat beside the clock, only the face's own marks.
        let head = idle_layout(s, true, true).robot.expect("the head's slot");
        let (area, _) = face_idle_layout(s, true, look.accessory);
        let centre = (area.x + area.w / 2.0, area.y + area.h / 2.0);
        let scale = face_scale(area, look.accessory);
        let marks: Vec<_> = face_boxes(look, Expr::Idle, false, centre, scale, (0.0, 0.0), 0.0)
            .into_iter()
            .filter(|b| b.kind == FaceBoxKind::Mark)
            .collect();
        let in_mark = |x: f32, y: f32| {
            marks
                .iter()
                .any(|b| x >= b.l - 1.5 && x <= b.r + 1.5 && y >= b.t - 1.5 && y <= b.b + 1.5)
        };
        let (mut eye, mut checked) = (false, 0);
        let mut y = head.y + 0.25;
        while y < head.bottom() {
            let mut x = head.x + 0.25;
            while x < head.right() {
                let c = rgb(x, y);
                if in_mark(x, y) {
                    eye |= near(c, look.eye_rgb());
                } else {
                    checked += 1;
                    assert!(near(c, face), "head ink {c:06X} at ({x}, {y})");
                }
                x += 0.5;
            }
            y += 0.5;
        }
        assert!(checked > 100, "the slot was looked at");
        assert!(eye, "the face's eyes are drawn");
    }

    /// Every coat of every mascot.
    fn every_coat() -> Vec<CatLook> {
        use crate::theme::{Coat, Mascot};
        Mascot::ALL
            .iter()
            .flat_map(|m| Coat::all_of(*m))
            .map(|c| coat_look(c, CatLook::default()))
            .collect()
    }

    /// A Face frame of `view` for `look`, as the app sends it on a face view
    /// (`peek_mix` 1).
    fn face_frame(view: View, look: CatLook) -> impl FnOnce(&mut Frame) {
        move |f| {
            notch_styled(NotchStyle::Face, leak(view))(f);
            f.cat = look;
            f.notch_tint = notch_colour::tint(look, true, f.palette.accent);
            f.peek_mix = 1.0;
        }
    }

    /// The pixel's colour at dip (x, y) and how opaque it is.
    fn rgb_at(px: &Px, scale: f32, x: f32, y: f32) -> u32 {
        let i = (((y * scale) as usize) * px.w + (x * scale) as usize) * 4;
        let b = &px.bgra[i..i + 4];
        u32::from(b[2]) << 16 | u32::from(b[1]) << 8 | u32::from(b[0])
    }

    fn near_rgb(a: u32, b: u32, within: u8) -> bool {
        [16, 8, 0]
            .iter()
            .all(|sh| (((a >> sh) & 0xFF) as u8).abs_diff(((b >> sh) & 0xFF) as u8) <= within)
    }

    #[test]
    fn the_face_slides_and_scales_into_the_pill() {
        let (notch, pill) = (((100.0, 17.0), 1.6), (140.0, 7.0));
        let at = |k| face_to_pill(notch, pill, k);
        let start = FaceMorph {
            centre: (100.0, 17.0),
            scale: 1.6,
            marks: 1.0,
            pieces: 1.0,
            pill: 0.0,
        };
        assert_eq!(at(0.0), start);
        let end = FaceMorph {
            centre: pill,
            scale: 1.0,
            marks: 0.0,
            pieces: 0.0,
            pill: 1.0,
        };
        assert_eq!(at(1.0), end);
        let half = at(0.5);
        assert_eq!((half.centre, half.marks, half.pill), ((120.0, 12.0), 1.0, 0.0));
        assert!((half.scale - 1.3).abs() < 1e-5 && (half.pieces - 0.5).abs() < 1e-5);
        // The handover: the face's marks out as the pill's come in, there.
        let late = at(1.0 - FACE_HANDOVER / 2.0);
        assert!((late.marks - 0.5).abs() < 1e-4 && (late.pill - 0.5).abs() < 1e-4, "{late:?}");
        // Never past either end.
        assert_eq!(at(-1.0), at(0.0));
        assert_eq!(at(2.0), at(1.0));
        assert_eq!(at(f32::NAN), at(0.0));
    }

    #[test]
    fn the_face_shrinks_into_the_pill_and_leaves_nothing_once_there() {
        use crate::ui::geometry::{NotchSize, shape_sized};
        let look = CatLook::default();
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let idle = shape(Style::Notch, 190.0, 34.0);
        let pill = shape_sized(Style::Notch, NotchSize::DEFAULT, ShapeKind::Eyes);
        let mid = crate::ui::geometry::lerp_shape(idle, pill, 0.5);
        let dip = (crate::ui::geometry::WINDOW_W, idle.y + idle.h + 4.0);
        let paint = |r: &mut Renderer, view: View, s: ShapeRect, tweak: &dyn Fn(&mut Frame)| {
            with_frame_tweaked(None, Some("12:34".into()), Some(robot), 1.0, |f| {
                face_frame(view, look)(f);
                tweak(f);
            }, |frame| {
                r.palette = frame.palette;
                r.cat.set(frame.cat);
                painted(r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
            })
        };
        let shrinking = |k: f32| move |f: &mut Frame| {
            f.eyes = true;
            f.transit.content_alpha = k;
        };
        // From the notch: halfway, the face is drawn (not only the pill).
        let mut r = renderer();
        paint(&mut r, View::Idle, idle, &|_| {});
        assert!(r.face_last.get().is_some());
        let morphing = paint(&mut r, View::Idle, mid, &shrinking(0.5));
        let mut fresh = renderer();
        let pill_only = paint(&mut fresh, View::Idle, mid, &shrinking(0.5));
        assert!(gap(&morphing, &pill_only).1 > 20, "the face slides in the shrink");
        assert!(r.face_last.get().is_some(), "still on its way");
        // There: only the pill, and nothing left to fade out later.
        let there = paint(&mut r, View::Idle, pill, &shrinking(1.0));
        assert!(r.face_last.get().is_none());
        let pill_alone = paint(&mut fresh, View::Idle, pill, &shrinking(1.0));
        assert_eq!(gap(&there, &pill_alone), (0, 0));
    }

    #[test]
    fn the_shrunk_corgi_shows_its_muzzle_inside_the_pill_only() {
        use crate::theme::{CorgiColor, Mascot};
        use crate::ui::geometry::{NotchSize, shape_sized};
        let look = CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Jeruk, ..CatLook::default() };
        let pill = shape_sized(Style::Notch, NotchSize::DEFAULT, ShapeKind::Eyes);
        let dip = (crate::ui::geometry::WINDOW_W, pill.y + pill.h + 4.0);
        let mut r = renderer();
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let px = with_frame_tweaked(None, Some("12:34".into()), Some(robot), 1.0, |f| {
            f.cat = look;
            f.eyes = true;
            f.peek_mix = 1.0;
            f.transit.content_alpha = 1.0;
        }, |frame| {
            r.palette = frame.palette;
            r.cat.set(frame.cat);
            painted(&mut r, dip, |r| r.paint_island(Style::Notch, pill, frame).unwrap())
        });
        let k = r.scale;
        let cx = pill.x + pill.w / 2.0;
        // The muzzle: right of the nose, 1.5 dip above the pill's bottom edge.
        assert!(near_rgb(rgb_at(&px, k, cx + 3.0, pill.y + 12.5), 0xFFFAF3, 8));
        // The cheeks run off the bottom: clipped, nothing white under the pill.
        assert!(!near_rgb(rgb_at(&px, k, cx + 3.0, pill.y + pill.h + 1.5), 0xFFFAF3, 40));
    }

    /// Jadi muka's edge pieces (earcups, scarf, hats) move with the face's
    /// full look, glance and nod without cutting it, so they run past the
    /// island's outline: the outline clips them. Nowhere the island leaves
    /// bare (the face wearing nothing) does a worn piece paint a pixel.
    #[test]
    fn edge_pieces_never_paint_outside_the_island() {
        use crate::theme::CatAccessory;
        use crate::ui::robot::NOD_MAX_DIP;
        let poses = [
            (Expr::Idle, Pose { nod_dip: NOD_MAX_DIP, ..Pose::default().looking(-1.0) }),
            (Expr::Idle, Pose { nod_dip: NOD_MAX_DIP, ..Pose::default().looking(1.0) }),
            (Expr::Typing, Pose::default().glancing(1.0, 1.0)),
            (Expr::Typing, Pose::default().glancing(-1.0, -1.0)),
        ];
        let worn = [
            CatAccessory::Scarf,
            CatAccessory::Headphone,
            CatAccessory::Nightcap,
            CatAccessory::Crown,
            CatAccessory::Sailor,
        ];
        let mut checked = 0;
        for style in [Style::Pill, Style::Notch] {
            for (w, h) in [(190.0, 34.0), (160.0, 28.0)] {
                let s = shape(style, w, h);
                let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 8.0);
                for (expr, pose) in poses {
                    let robot = RobotFrame { expr, pose };
                    let paint = |accessory| {
                        let mut r = renderer();
                        let look = CatLook { accessory, ..CatLook::default() };
                        with_frame_tweaked(None, Some("12:34".into()), Some(robot), 1.0, face_frame(View::Idle, look), |frame| {
                            r.palette = frame.palette;
                            r.cat.set(frame.cat);
                            painted(&mut r, dip, |r| r.paint_island(style, s, frame).unwrap())
                        })
                    };
                    let bare = paint(CatAccessory::None);
                    for accessory in worn {
                        let px = paint(accessory);
                        assert!(gap(&px, &bare).1 > 0, "{style:?} {w}x{h} {accessory:?}: nothing worn shows");
                        let outside = bare
                            .bgra
                            .chunks(4)
                            .zip(px.bgra.chunks(4))
                            .filter(|(b, p)| b[3] == 0 && p[3] != 0)
                            .count();
                        assert_eq!(outside, 0, "{style:?} {w}x{h} {accessory:?} {expr:?} {pose:?}: painted outside");
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, 2 * 2 * 4 * 5);
    }

    /// The scarf's band runs over the island's sides, under the outline's
    /// line: the pale face's 1 dip edge and the Black cat's 1.5 dip rim go
    /// back on top of it, so the line holds where the band meets the side.
    #[test]
    fn the_face_edge_shows_over_the_scarf() {
        use crate::theme::{CatAccessory, CatColor};
        use crate::ui::cat_style::face_pieces;
        use crate::ui::geometry::shape_contains;
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let mut checked = 0;
        for style in [Style::Pill, Style::Notch] {
            let s = shape(style, 190.0, 34.0);
            let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 4.0);
            for (color, inset) in [(CatColor::White, 0.5), (CatColor::Black, 0.75)] {
                let look = CatLook { color, accessory: CatAccessory::Scarf, ..CatLook::default() };
                let mut r = renderer();
                let (px, edge) = with_frame_tweaked(None, Some("12:34".into()), Some(robot), 1.0, face_frame(View::Idle, look), |frame| {
                    r.palette = frame.palette;
                    r.cat.set(frame.cat);
                    let px = painted(&mut r, dip, |r| r.paint_island(style, s, frame).unwrap());
                    (px, peek_face(look, frame.palette.surface).edge.expect("an edge"))
                });
                // Where the band meets each side: its middle line.
                let (area, _) = face_idle_layout(s, true, CatAccessory::Scarf);
                let unit = face_unit(face_scale(area, CatAccessory::Scarf));
                let eyes = (area.x + area.w / 2.0, area.y + area.h / 2.0);
                let band = face_pieces(CatAccessory::Scarf, ShapeKind::Idle, shape_rect(s), eyes, unit)
                    .pop()
                    .expect("the band");
                let c = band.corners((0.0, 0.0), 0.0);
                let (t, b) = c.iter().fold((f32::MAX, f32::MIN), |a, &(_, y)| (a.0.min(y), a.1.max(y)));
                let y = (t + b) / 2.0;
                let steps = (0..4000).map(|i| s.x + i as f32 * 0.05);
                let left = steps.clone().find(|&x| shape_contains(style, s, x, y)).expect("the left side");
                let right = steps.rev().find(|&x| shape_contains(style, s, x, y)).expect("the right side");
                for x in [left + inset, right - inset] {
                    // The pixel may straddle the outline: its colour without
                    // the coverage (the target is premultiplied).
                    let i = (((y * r.scale) as usize) * px.w + (x * r.scale) as usize) * 4;
                    let a = f32::from(px.bgra[i + 3]).max(1.0) / 255.0;
                    let ch = |k: usize| ((f32::from(px.bgra[i + k]) / a).round() as u32).min(255);
                    let got = ch(2) << 16 | ch(1) << 8 | ch(0);
                    assert!(a > 0.5, "{style:?} {color:?} at ({x}, {y}): coverage {a}");
                    assert!(near_rgb(got, edge, 48), "{style:?} {color:?} at ({x}, {y}): #{got:06X} vs edge #{edge:06X}");
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 8);
    }

    #[test]
    fn the_face_edge_holds_through_the_shrink() {
        use crate::theme::{CatColor, MascotLook};
        use crate::ui::geometry::{NotchSize, shape_sized};
        // A pale face: its surface-colour edge is the fill's, so it does not
        // dip while the pill's content fades in.
        let look = CatLook { color: CatColor::White, ..CatLook::default() };
        let pill = shape_sized(Style::Notch, NotchSize::DEFAULT, ShapeKind::Eyes);
        let dip = (crate::ui::geometry::WINDOW_W, pill.y + pill.h + 4.0);
        for k in [0.0, 0.5, 1.0] {
            let mut r = renderer();
            let (px, surface) = with_frame_tweaked(None, None, None, 1.0, |f| {
                face_frame(View::Idle, look)(f);
                f.eyes = true;
                f.transit.content_alpha = k;
            }, |frame| {
                r.palette = frame.palette;
                r.cat.set(frame.cat);
                let px =
                    painted(&mut r, dip, |r| r.paint_island(Style::Notch, pill, frame).unwrap());
                (px, frame.palette.surface)
            });
            let c = rgb_at(&px, r.scale, pill.x + pill.w / 2.0, pill.y + pill.h - 0.5);
            assert!(near_rgb(c, surface, 24), "k {k}: {c:06X} vs {surface:06X}");
        }
    }

    #[test]
    fn no_face_fades_out_of_a_pill_or_a_hidden_island() {
        use crate::ui::geometry::{NotchSize, shape_sized};
        let look = CatLook::default();
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let idle = shape(Style::Notch, 190.0, 34.0);
        let pill = shape_sized(Style::Notch, NotchSize::DEFAULT, ShapeKind::Eyes);
        let notice = shape_for(Style::Notch, ShapeKind::Notice);
        let half = crate::ui::geometry::lerp_shape(pill, notice, 0.5);
        let dip = (crate::ui::geometry::WINDOW_W, notice.y + notice.h + 4.0);
        let paint = |r: &mut Renderer, view: View, s: ShapeRect, tweak: &dyn Fn(&mut Frame)| {
            with_frame_tweaked(None, None, Some(robot), 1.0, |f| {
                face_frame(view, look)(f);
                tweak(f);
            }, |frame| {
                r.palette = frame.palette;
                r.cat.set(frame.cat);
                painted(r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
            })
        };
        // Halfway into a notice, the fill half the face's.
        let into_notice = |f: &mut Frame| {
            f.peek_mix = 0.5;
            f.transit.content_alpha = 0.5;
        };
        let mut fresh = renderer();
        let clean = paint(&mut fresh, a_notice(), half, &into_notice);
        // Straight from the face notch, its face does fade out there.
        let mut r = renderer();
        paint(&mut r, View::Idle, idle, &|_| {});
        let from_face = paint(&mut r, a_notice(), half, &into_notice);
        assert!(gap(&from_face, &clean).1 > 0, "the control: a face fades out");
        // From the settled pill, or from hidden: nothing of the old face.
        let settled_pill = |f: &mut Frame| f.eyes = true;
        for (name, view, s, tweak) in [
            ("eyes", View::Idle, pill, &settled_pill as &dyn Fn(&mut Frame)),
            ("hidden", View::Hidden, idle, &|_: &mut Frame| {}),
        ] {
            let mut r = renderer();
            paint(&mut r, View::Idle, idle, &|_| {});
            paint(&mut r, view, s, tweak);
            assert!(r.face_last.get().is_none(), "{name}");
            let after = paint(&mut r, a_notice(), half, &into_notice);
            assert_eq!(gap(&after, &clean), (0, 0), "{name}: a ghost face");
        }
    }

    /// Out of Jadi muka where the island stays (the mascot turned off, Polos
    /// or Gradasi chosen): the face fades out with the fill over the morph,
    /// then nothing of it is left.
    #[test]
    fn leaving_face_fades_the_face_out_with_the_fill() {
        let look = CatLook::default();
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let idle = shape(Style::Notch, 190.0, 34.0);
        let dip = (crate::ui::geometry::WINDOW_W, idle.y + idle.h + 4.0);
        let paint = |r: &mut Renderer, style: NotchStyle, mix: f32| {
            with_frame_tweaked(None, Some("12:34".into()), Some(robot), 1.0, |f| {
                face_frame(View::Idle, look)(f);
                f.notch_style = style;
                f.peek_mix = mix;
            }, |frame| {
                r.palette = frame.palette;
                r.cat.set(frame.cat);
                painted(r, dip, |r| r.paint_island(Style::Notch, idle, frame).unwrap())
            })
        };
        for style in [NotchStyle::Plain, NotchStyle::Gradient] {
            let mut r = renderer();
            paint(&mut r, NotchStyle::Face, 1.0);
            assert!(r.face_last.get().is_some());
            // Half way: the face is still there, fading.
            let half = paint(&mut r, style, 0.5);
            assert!(r.face_last.get().is_some(), "{style:?}: still fading");
            let mut fresh = renderer();
            let clean = paint(&mut fresh, style, 0.5);
            assert!(gap(&half, &clean).1 > 0, "{style:?}: the face fades out");
            // The fill back: nothing left, and no ghost later.
            let done = paint(&mut r, style, 0.0);
            assert!(r.face_last.get().is_none(), "{style:?}");
            assert_eq!(gap(&done, &paint(&mut fresh, style, 0.0)), (0, 0), "{style:?}");
            let later = paint(&mut r, style, 0.5);
            assert_eq!(gap(&later, &paint(&mut fresh, style, 0.5)), (0, 0), "{style:?}");
        }
    }

    /// The unread dot gets its ring where it would not read on Gradasi's
    /// bottom, as on Jadi muka's face; never on Polos.
    #[test]
    fn the_unread_dot_is_ringed_on_gradasi_where_it_would_not_read() {
        use crate::ui::robot::TERRACOTTA;
        let s = shape(Style::Notch, 190.0, 34.0);
        let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 4.0);
        let ((cx, cy), dot_r) = toast_dot(s);
        // The shipped surfaces are too dark for this at the dot's height: a
        // mid olive surface, where terracotta holds under 3:1.
        let styled = |style: NotchStyle| {
            move |f: &mut Frame| {
                notch_styled(style, leak(View::Idle))(f);
                f.palette.surface = 0x6E5C26;
                f.notch_tint = 0xFFFFFF;
            }
        };
        let paint = |style: NotchStyle, dot: bool| {
            let mut r = renderer();
            let px = with_frame_tweaked(None, None, None, 1.0, |f| {
                styled(style)(f);
                f.toast_dot = dot;
            }, |frame| {
                r.palette = frame.palette;
                r.cat.set(frame.cat);
                painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
            });
            (px, r.scale)
        };
        // The case: terracotta under 3:1 on this Gradasi's bottom.
        let mut r = renderer();
        let tweak = styled(NotchStyle::Gradient);
        let fill = with_frame_tweaked(None, None, None, 1.0, tweak, |f| fill_of(&mut r, f));
        let g = NotchGrad::of(fill, shape_rect(s)).expect("a gradient");
        assert!(notch_colour::needs_ring(TERRACOTTA, g.at(cy + dot_r)));
        let ink = notch_colour::gradient_palette(r.palette, g.bottom).text;
        // On the ring, just outside the dot.
        let (x, y) = (cx + dot_r + TOAST_DOT_RING / 2.0, cy);
        let (ringed, k) = paint(NotchStyle::Gradient, true);
        let (bare, _) = paint(NotchStyle::Gradient, false);
        let c = rgb_at(&ringed, k, x, y);
        assert!(near_rgb(c, ink, 48), "{c:06X} vs ink {ink:06X}");
        assert!(!near_rgb(c, rgb_at(&bare, k, x, y), 48));
        // Polos: no ring.
        let (plain, _) = paint(NotchStyle::Plain, true);
        let (plain_bare, _) = paint(NotchStyle::Plain, false);
        let (c, under) = (rgb_at(&plain, k, x + 0.5, y), rgb_at(&plain_bare, k, x + 0.5, y));
        assert!(near_rgb(c, under, 24), "{c:06X} vs {under:06X}");
    }

    #[test]
    fn rec_levels_read_on_every_face() {
        let base = theme::island(Accent::Terracotta, theme::Surface::Espresso);
        let mut swapped = 0;
        for look in every_coat() {
            let fill = notch_colour::face_fill(look, base.surface);
            let p = notch_colour::face_palette(base, fill);
            for level in [panel::REC_MIC_TINT, p.sage] {
                let got = notch_colour::readable_mark(level, fill, p.text);
                assert!(notch_colour::contrast(got, fill) >= 3.0, "{look:?} {level:06X}");
                swapped += usize::from(got != level);
            }
        }
        assert!(swapped > 0, "the cream mic tint melts into some face");
        // The renderer asks only on Jadi muka's face views.
        let mut r = renderer();
        r.palette = base;
        let white_cat = CatLook {
            color: crate::theme::CatColor::White,
            ..CatLook::default()
        };
        let white = notch_colour::face_fill(white_cat, base.surface);
        r.notch_grad.set(Some(NotchGrad { y: 0.0, h: 34.0, top: white, bottom: white }));
        assert_eq!(r.level_tint(panel::REC_MIC_TINT, 17.0), panel::REC_MIC_TINT, "not a face view");
        r.face.set(Some(FaceCtx {
            style: Style::Notch,
            shape: shape(Style::Notch, 190.0, 34.0),
            kind: ShapeKind::RecordCompact,
        }));
        assert_eq!(r.level_tint(panel::REC_MIC_TINT, 17.0), base.text);
    }

    #[test]
    fn the_countdown_ring_is_ringed_where_the_face_hides_it() {
        use crate::theme::{Mascot, OctopusColor};
        use crate::ui::geometry::{face_content, shape_with_robot_sized, with_face_extra, NotchSize};
        use crate::ui::panel_layout::record_compact_layout;
        let red = CatLook {
            mascot: Mascot::Octopus,
            octopus: OctopusColor::Red,
            ..CatLook::default()
        };
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let kind = ShapeKind::RecordCompact;
        let plain = shape_with_robot_sized(Style::Notch, NotchSize::DEFAULT, kind, true);
        let s = with_face_extra(plain, ShapeKind::RecordCompact);
        let l = record_compact_layout(face_content(s, ShapeKind::RecordCompact), true, false);
        let ((cx, cy), rad) = l.dot;
        let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 4.0);
        let mut r = renderer();
        let tweak = face_frame(View::ScreenCountdown(3), red);
        let px = with_frame_tweaked(None, None, Some(robot), 1.0, tweak, |frame| {
            r.palette = frame.palette;
            r.cat.set(frame.cat);
            painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
        });
        let fill = notch_colour::face_fill(red, r.palette.surface);
        let ink = notch_colour::face_palette(r.palette, fill).text;
        let c = rgb_at(&px, r.scale, cx + rad + 0.75, cy);
        assert!(near_rgb(c, ink, 40), "{c:06X} vs {ink:06X}");
    }

    #[test]
    fn a_frame_with_a_play_is_signed_as_one() {
        // The dirty test builds its `Drawn` by hand; this is the one that
        // asks the renderer's own signature, so a play that fell back to the
        // dirty-rect path (a signature that forgot it) is caught.
        let r = renderer();
        let s = shape(Style::Notch, 190.0, 34.0);
        let sign = |play| {
            with_frame(play, |frame| {
                r.signature(SIZE { cx: 640, cy: 200 }, POINT { x: 0, y: 0 }, Style::Notch, s, frame, 1.0)
            })
        };
        let rest = sign(None);
        let playing = sign(Some(play_frame(1.0)));
        assert!(!rest.play);
        assert!(playing.play);
        // Without the play the same two frames are a dirty redraw.
        assert!(matches!(dirty::plan(Some(&rest), &rest.clone()), Plan::Dirty(_)));
        for (prev, cur) in [(&rest, &playing), (&playing, &playing), (&playing, &rest)] {
            assert_eq!(dirty::plan(Some(prev), cur), Plan::Full);
        }
    }

    /// A backdrop of one colour, `n` x `n` backdrop px from the screen's
    /// top-left (the brush clamps past its edge), as `build_backdrop` leaves it.
    fn flat_backdrop(rgb: u32, n: u32, generation: u64) -> Backdrop {
        let px = [rgb as u8, (rgb >> 8) as u8, (rgb >> 16) as u8, 255];
        Backdrop {
            w: n,
            h: n,
            bgra: px.repeat((n * n) as usize),
            origin: (0, 0),
            step: 4.0,
            darkest: rgb,
            lightest: rgb,
            generation,
        }
    }

    /// The Espresso surface, the smoke tint the glass test frames carry.
    const TEST_SMOKE: u32 = 0x17120F;

    /// The frame on frost glass: `share` of the way, tinted `tint` both
    /// closed and open, over a black worst pixel.
    fn on_glass(share: f32, tint: f32) -> GlassFrame {
        GlassFrame {
            share,
            polarity: glass::Polarity::Frost,
            tint,
            panel_tint: tint,
            small_worst: 0x000000,
            panel_worst: 0x000000,
            smoke: TEST_SMOKE,
            accent: Accent::Terracotta,
        }
    }

    /// `on_glass` on smoke glass, over a white worst pixel.
    fn on_smoke(share: f32, tint: f32) -> GlassFrame {
        GlassFrame {
            polarity: glass::Polarity::Smoke,
            small_worst: 0xFFFFFF,
            panel_worst: 0xFFFFFF,
            ..on_glass(share, tint)
        }
    }

    /// The island in `style` over `s` (no content: `View::Hidden`) on a red
    /// backdrop at `scale`, with `glass`.
    fn glass_painted(style: Style, s: ShapeRect, scale: f32, glass: Option<GlassFrame>) -> Px {
        glass_painted_on(0xFF0000, style, s, scale, glass)
    }

    /// `glass_painted` over a backdrop of `rgb`.
    fn glass_painted_on(rgb: u32, style: Style, s: ShapeRect, scale: f32, glass: Option<GlassFrame>) -> Px {
        glass_painted_with(false, rgb, style, s, scale, glass).0
    }

    /// `glass_painted_on` in live mode or classic, with the renderer it was
    /// painted by (what the paint noted for the glass mask stays on it).
    fn glass_painted_with(
        live: bool,
        rgb: u32,
        style: Style,
        s: ShapeRect,
        scale: f32,
        glass: Option<GlassFrame>,
    ) -> (Px, Renderer) {
        let mut r = renderer();
        r.live = live;
        r.scale = scale;
        r.set_backdrop(Some(Arc::new(flat_backdrop(rgb, 8, 1))));
        let dip = glass_dip(s);
        let px = with_frame_tweaked(None, None, None, 1.0, |f| {
            f.view = leak(View::Hidden);
            f.glass = glass;
        }, |frame| {
            r.palette = frame.palette;
            painted(&mut r, dip, |r| r.paint_island(style, s, frame).unwrap())
        });
        (px, r)
    }

    /// The canvas `glass_painted` paints `s` on, in dip.
    fn glass_dip(s: ShapeRect) -> (f32, f32) {
        (s.x + s.w + 24.0, s.y + s.h + 24.0)
    }

    #[test]
    fn live_glass_leaves_the_backdrop_out() {
        let s = shape_for(Style::Notch, ShapeKind::Panel);
        let (share, tint) = (0.6, 0.3);
        let centre = |px: &Px| px.alpha((s.x + s.w / 2.0) as usize, (s.y + s.h / 2.0) as usize);
        let (live, _) = glass_painted_with(true, 0xFFFFFF, Style::Notch, s, 1.0, Some(on_glass(share, tint)));
        // The solid fill fades to 1 - share and the tint (tint x share) lies
        // over it; the compositor's blur shows through what is left.
        let want = (1.0 - share * (1.0 - tint * share)) * 255.0;
        let got = centre(&live);
        assert!(got < 255.0 && (got - want).abs() <= 2.0, "alpha {got} vs {want}");
        // Classic still lays the snapshot down opaque under the glass.
        let (classic, _) = glass_painted_with(false, 0xFFFFFF, Style::Notch, s, 1.0, Some(on_glass(share, tint)));
        assert_eq!(centre(&classic), 255.0);
    }

    #[test]
    fn live_glass_draws_without_a_backdrop() {
        let mut r = renderer();
        r.set_backdrop(None);
        let on = |share: f32| move |f: &mut Frame| f.glass = Some(on_glass(share, 0.2));
        with_frame_tweaked(None, None, None, 1.0, on(1.0), |frame| {
            r.live = true;
            assert!(r.glass_of(frame).is_some_and(|(g, b)| g.share == 1.0 && b.is_none()));
            r.live = false;
            assert!(r.glass_of(frame).is_none());
        });
        // Live still needs the frame's glass and a share above 0.
        r.live = true;
        with_frame_tweaked(None, None, None, 1.0, on(0.0), |frame| assert!(r.glass_of(frame).is_none()));
        with_frame_tweaked(None, None, None, 1.0, |_| {}, |frame| assert!(r.glass_of(frame).is_none()));
    }

    #[test]
    fn live_glass_leaves_the_backdrop_out_of_the_signature() {
        let mut r = renderer();
        r.set_backdrop(Some(Arc::new(flat_backdrop(0xFFFFFF, 8, 7))));
        let s = shape_for(Style::Notch, ShapeKind::Panel);
        let size = SIZE { cx: 100, cy: 50 };
        with_frame_tweaked(None, None, None, 1.0, |f| f.glass = Some(on_glass(1.0, 0.2)), |frame| {
            let gen_of = |r: &Renderer| r.signature(size, POINT::default(), Style::Notch, s, frame, 1.0).glass_gen;
            assert_eq!(gen_of(&r), 7);
            r.live = true;
            assert_eq!(gen_of(&r), 0);
        });
    }

    #[test]
    fn glass_mask_matches_the_island_edge() {
        let s = shape_for(Style::Notch, ShapeKind::Idle);
        let scale = 1.25;
        // Half glass: the shoulders are half there, the edge most at risk.
        let (glass, mut r) =
            glass_painted_with(true, 0xFFFFFF, Style::Notch, s, scale, Some(on_glass(0.5, 0.2)));
        let (key, island) = r.glass_drawn.clone().expect("live glass notes its island");
        assert_eq!(key.size, SIZE { cx: glass.w as i32, cy: glass.h as i32 });
        let mask = r.glass_mask_px(&island, key.size).unwrap();
        let opaque = painted(&mut r, glass_dip(s), |r| unsafe {
            let t = r.target.as_ref().unwrap();
            t.brush.SetColor(&color(0xFFFFFF, 1.0));
            t.rt.FillGeometry(&island, &t.brush, None);
        });
        let on = |bgra: &[u8]| bgra.chunks(4).map(|p| p[3] > 0).collect::<Vec<bool>>();
        assert_eq!(mask.len(), opaque.bgra.len());
        assert!(on(&mask) == on(&opaque.bgra), "the mask covers what the island's geometry does");
        // Nothing the glass painted falls outside the mask, and the mask
        // keeps the anti-aliased edge rather than a hard one.
        assert!(on(&glass.bgra).iter().zip(on(&mask)).all(|(g, m)| !g || m));
        assert!(mask.chunks(4).any(|p| p[3] > 0 && p[3] < 255));
        // The shoulders are in it: just outside the shape at the top.
        let at = |x: f32, y: f32| mask[(((y * scale) as usize) * glass.w + (x * scale) as usize) * 4 + 3];
        assert!(at(s.x - 1.0, s.y + 0.5) > 0);
    }

    /// A `w` x `h` mask on over `rects` (left, top, right, bottom).
    fn mask_of(w: u32, h: u32, rects: &[(u32, u32, u32, u32)]) -> Mask {
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for &(l, t, r, b) in rects {
            for y in t..b {
                for x in l..r {
                    bgra[((y * w + x) * 4 + 3) as usize] = 255;
                }
            }
        }
        Mask::from_bgra(&bgra, w, h)
    }

    #[test]
    fn a_shrink_keeps_the_union_until_it_settles() {
        let big = mask_of(20, 10, &[(2, 0, 18, 8)]);
        let small = mask_of(20, 10, &[(6, 0, 14, 4)]);
        let next = next_region(Some(&big.grown()), &small.grown(), 1.0);
        assert_eq!(next, small.grown().union(&big.grown()));
        assert!(next.contains(&big));
        // Settled, the small frame's own region alone.
        assert_eq!(next_region(None, &small.grown(), 1.0), small.grown());
        let mut r = renderer();
        assert!(!r.region_settle_due(), "nothing presented live yet");
        r.mask = Some(small.clone());
        r.grown = Some(small.grown());
        r.live_opacity = 1.0;
        r.applied = Some(next);
        assert!(r.region_settle_due());
        assert_eq!(r.settled(), Some(small.grown()));
        r.applied = Some(small.grown());
        assert!(!r.region_settle_due());
    }

    #[test]
    fn opacity_zero_takes_no_clicks() {
        let m = mask_of(20, 10, &[(2, 0, 18, 8)]);
        assert!(next_region(Some(&m.grown()), &m.grown(), 0.0).is_empty());
        assert!(next_region(None, &m.grown(), 0.0).is_empty());
        let mut r = renderer();
        r.grown = Some(m.grown());
        r.mask = Some(m);
        r.live_opacity = 0.0;
        r.applied = Some(Mask::empty(20, 10));
        assert!(!r.region_settle_due());
    }

    #[test]
    fn an_unchanged_frame_keeps_the_region() {
        let m = mask_of(20, 10, &[(2, 0, 18, 8)]);
        let applied = next_region(None, &m.grown(), 1.0);
        assert_eq!(next_region(Some(&m.grown()), &m.grown(), 1.0), applied);
    }

    /// A renderer with `glass_drawn` noted for the Notch idle shape at 1.25
    /// on a canvas of `size`, `played` or not.
    fn noted_glass(r: &mut Renderer, size: SIZE, played: bool) -> MaskKey {
        let s = shape_for(Style::Notch, ShapeKind::Idle);
        let island = r.shape_geometry(Style::Notch, s).unwrap();
        let key = MaskKey {
            style: Style::Notch,
            shape: [s.x, s.y, s.w, s.h, s.radius].map(f32::to_bits),
            shoulder: r.shoulder(s).to_bits(),
            played,
            scale: r.scale.to_bits(),
            size,
        };
        r.glass_drawn = Some((key, island));
        key
    }

    fn step_name(step: &GlassMask) -> &'static str {
        match step {
            GlassMask::Same => "same",
            GlassMask::Show(_) => "show",
            GlassMask::Hide => "hide",
        }
    }

    #[test]
    fn glass_mask_is_sent_when_the_island_changes_and_hidden_once() {
        let mut r = renderer();
        r.scale = 1.25;
        let size = SIZE { cx: 300, cy: 60 };
        // Nothing shown, nothing drawn: nothing to do.
        assert_eq!(step_name(&r.glass_mask_step().unwrap()), "same");
        // Glass appears: the mask is drawn, at the window's size, with the
        // island in it.
        let key = noted_glass(&mut r, size, false);
        let GlassMask::Show(px) = r.glass_mask_step().unwrap() else { panic!("a new island shows") };
        assert_eq!(px.len(), 300 * 60 * 4);
        assert!(px.chunks(4).any(|p| p[3] == 255));
        r.glass_mask_sent();
        assert_eq!(r.glass_mask_key, Some(key));
        // The same island next frame: left as it is.
        noted_glass(&mut r, size, false);
        assert_eq!(step_name(&r.glass_mask_step().unwrap()), "same");
        r.glass_mask_sent();
        // Another size is another island.
        noted_glass(&mut r, SIZE { cx: 320, cy: 60 }, false);
        assert_eq!(step_name(&r.glass_mask_step().unwrap()), "show");
        r.glass_mask_sent();
        // Glass goes: hidden once, then left alone.
        assert_eq!(step_name(&r.glass_mask_step().unwrap()), "hide");
        r.glass_mask_sent();
        assert_eq!(r.glass_mask_key, None);
        assert_eq!(step_name(&r.glass_mask_step().unwrap()), "same");
    }

    #[test]
    fn a_played_island_and_a_failed_present_always_resend_the_mask() {
        let mut r = renderer();
        r.scale = 1.0;
        let size = SIZE { cx: 300, cy: 60 };
        // A mascot's outline moves every frame: never left as it is.
        for _ in 0..2 {
            noted_glass(&mut r, size, true);
            assert_eq!(step_name(&r.glass_mask_step().unwrap()), "show");
            r.glass_mask_sent();
        }
        // A resting island after a failed present: sent again although the
        // key matches.
        noted_glass(&mut r, size, false);
        r.glass_mask_step().unwrap();
        r.glass_mask_sent();
        noted_glass(&mut r, size, false);
        r.mask_stale = true;
        assert_eq!(step_name(&r.glass_mask_step().unwrap()), "show");
        r.glass_mask_sent();
        assert!(!r.mask_stale);
        // Without glass, a failure hides it again, even with no key kept.
        r.glass_drawn = None;
        r.glass_mask_key = None;
        r.mask_stale = true;
        assert_eq!(step_name(&r.glass_mask_step().unwrap()), "hide");
    }

    #[test]
    fn a_dirty_frame_reads_only_the_uploaded_rows_into_the_mask() {
        let (w, h) = (6u32, 4u32);
        let frame = |on: &[(u32, u32)]| {
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            for &(x, y) in on {
                bgra[((y * w + x) * 4 + 3) as usize] = 255;
            }
            bgra
        };
        let before = Mask::from_bgra(&frame(&[(0, 0), (0, 1), (0, 3)]), w, h);
        // Every row changed in the new frame, but only rows 1..3 were uploaded.
        let after = frame(&[(5, 0), (5, 1), (5, 2), (5, 3)]);
        let dirty = Plan::Dirty(dirty::RectI { left: 2, top: 1, right: 6, bottom: 3 });
        let rect = upload_rect(Some((2, 1, 6, 3)), w as i32, h as i32);
        let got = frame_mask(Some(&before), &after, (w, h), dirty, rect);
        assert_eq!(got.rects(), vec![(0, 0, 1, 1), (5, 1, 6, 3), (0, 3, 1, 4)]);
        // A full plan, or a previous mask of another size, reads it all.
        let whole = Mask::from_bgra(&after, w, h);
        assert_eq!(frame_mask(Some(&before), &after, (w, h), Plan::Full, (0, 0, 6, 4)), whole);
        let other = Mask::empty(3, 3);
        assert_eq!(frame_mask(Some(&other), &after, (w, h), dirty, rect), whole);
        assert_eq!(frame_mask(None, &after, (w, h), dirty, rect), whole);
    }

    #[test]
    fn a_broken_tree_waits_and_keeps_the_region_empty() {
        let mut r = renderer();
        r.live = true;
        assert!(!r.live_pending());
        let now = Instant::now();
        r.live_broken = Some(now);
        assert!(r.live_pending() && r.live_waiting(now));
        assert!(!r.live_waiting(now + LIVE_RETRY));
        // The region was emptied: no settle brings the old one back.
        let m = mask_of(20, 10, &[(2, 0, 18, 8)]);
        r.grown = Some(m.grown());
        r.mask = Some(m);
        r.live_opacity = 1.0;
        r.applied = Some(Mask::empty(20, 10));
        assert!(!r.region_settle_due());
        r.live_broken = None;
        assert!(r.region_settle_due());
    }

    #[test]
    fn backdrop_brush_lines_up_with_the_screen() {
        let b = Backdrop { w: 10, h: 10, bgra: vec![0; 400], origin: (1000, 0), step: 4.0, darkest: 0, lightest: 0, generation: 1 };
        assert_eq!(backdrop_brush_transform(&b, (1000, 0), 1.0), (4.0, 0.0, 0.0));
        assert_eq!(backdrop_brush_transform(&b, (900, 0), 1.25), (3.2, 80.0, 0.0));
        let b2 = Backdrop { origin: (-1920, 10), ..b };
        assert_eq!(backdrop_brush_transform(&b2, (-2000, 0), 1.0), (4.0, 80.0, 10.0));
    }

    #[test]
    fn glass_corners_are_clean() {
        use crate::ui::geometry::island_contains;
        for style in [Style::Notch, Style::Pill] {
            let s = shape_for(style, ShapeKind::Panel);
            for scale in [1.0, 1.25, 1.5] {
                let px = glass_painted(style, s, scale, Some(on_glass(1.0, 0.2)));
                // Something was drawn: the middle is opaque.
                let (mx, my) = ((s.x + s.w / 2.0) * scale, (s.y + s.h / 2.0) * scale);
                assert_eq!(px.alpha(mx as usize, my as usize), 255.0, "{style:?} at {scale}");
                // Every pixel whose centre is over 1 dip outside the
                // shoulderless shape is untouched: no square of backdrop or
                // tint past a rounded corner, no shoulder.
                let mut corner = 0;
                for y in 0..px.h {
                    for x in 0..px.w {
                        let (cx, cy) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
                        if island_contains(style, s, cx, cy, 1.0, 1.0) {
                            continue;
                        }
                        let a = px.alpha(x, y);
                        assert_eq!(a, 0.0, "{style:?} at {scale}: alpha {a} at dip ({cx}, {cy})");
                        corner += usize::from(cx < s.x + 30.0 && cy > s.y + s.h - 30.0 && cy < s.y + s.h);
                    }
                }
                assert!(corner > 50, "the bottom-left corner was looked at");
                // 1 dip diagonally past the bottom-left arc, and the shoulder.
                let r = corner_radius(style, s);
                let k = std::f32::consts::FRAC_1_SQRT_2 * (r + 1.5);
                let (x, y) = (s.x + r - k, s.y + s.h - r + k);
                assert_eq!(px.alpha((x * scale) as usize, (y * scale) as usize), 0.0);
                if style == Style::Notch {
                    let (x, y) = (s.x - 2.0, s.y + 0.5);
                    assert_eq!(px.alpha((x * scale) as usize, (y * scale) as usize), 0.0);
                }
            }
        }
    }

    #[test]
    fn glass_panel_shows_the_backdrop_through_the_tint() {
        let s = shape_for(Style::Notch, ShapeKind::Panel);
        let px = glass_painted(Style::Notch, s, 1.0, Some(on_glass(1.0, 0.2)));
        let want = mix(0xFF0000, glass::FROST_RGB, 0.2);
        let got = rgb_at(&px, 1.0, s.x + s.w / 2.0, s.y + s.h / 2.0);
        assert!(near_rgb(got, want, 12), "{got:06X} vs {want:06X}");
        // Half way: the solid fill and the glass share the pixel.
        let half = glass_painted(Style::Notch, s, 1.0, Some(on_glass(0.5, 0.2)));
        let got = rgb_at(&half, 1.0, s.x + s.w / 2.0, s.y + s.h / 2.0);
        assert!(!near_rgb(got, want, 12), "{got:06X}");
        // Without glass the island is drawn as ever, shoulders and all.
        let solid = glass_painted(Style::Notch, s, 1.0, None);
        assert_eq!(solid.alpha((s.x - 2.0) as usize, (s.y + 0.5) as usize), 255.0);
        let surface = theme::island(Accent::default(), theme::Surface::Espresso).surface;
        let got = rgb_at(&solid, 1.0, s.x + s.w / 2.0, s.y + s.h / 2.0);
        assert!(near_rgb(got, surface, 1), "{got:06X}");
    }

    /// `v` for a `&'static` frame field (tests only).
    fn leaked<T>(v: T) -> &'static T {
        Box::leak(Box::new(v))
    }

    /// A backdrop of `left` left of screen x `split` (physical px) and
    /// `right` from there on, as wide as any panel reaches; its extremes are
    /// the two colours.
    fn halves_backdrop(left: u32, right: u32, split: f32) -> Backdrop {
        let step = 4.0;
        let cut = (split / step).round() as u32;
        let px = |rgb: u32| [rgb as u8, (rgb >> 8) as u8, (rgb >> 16) as u8, 255];
        let bgra: Vec<u8> = (0..512u32).flat_map(|x| px(if x < cut { left } else { right })).collect();
        let e = glass::extremes(&bgra);
        Backdrop {
            w: 512,
            h: 1,
            darkest: e.darkest,
            lightest: e.lightest,
            bgra,
            origin: (0, 0),
            step,
            generation: 1,
        }
    }

    /// The worst backdrops a glass panel meets: all black, all white, and
    /// white on its left half with black on its right.
    #[derive(Clone, Copy, Debug)]
    enum Behind {
        Black,
        White,
        Halves,
        /// A mid olive, the owner's wallpaper.
        Olive,
    }

    impl Behind {
        const ALL: [Behind; 3] = [Behind::Black, Behind::White, Behind::Halves];

        fn backdrop(self, s: ShapeRect) -> Backdrop {
            match self {
                Behind::Black => flat_backdrop(0x000000, 8, 1),
                Behind::White => flat_backdrop(0xFFFFFF, 8, 1),
                Behind::Halves => halves_backdrop(0xFFFFFF, 0x000000, s.x + s.w / 2.0),
                Behind::Olive => flat_backdrop(0x756D58, 8, 1),
            }
        }
    }

    /// The panel `page` with `tweak` applied, painted on `polarity` glass at
    /// rest over `behind`, with the tints `glass::frame` makes for that
    /// backdrop's own extremes: the renderer after the paint and the pixels.
    fn glass_panel_paint(
        page: Page,
        polarity: glass::Polarity,
        behind: Behind,
        tweak: &dyn Fn(&mut Frame),
    ) -> (Renderer, Px) {
        let s = shape_for(Style::Notch, panel_kind(page, false, false, false));
        let mut r = renderer();
        let b = behind.backdrop(s);
        let e = glass::Extremes { darkest: b.darkest, lightest: b.lightest };
        r.set_backdrop(Some(Arc::new(b)));
        let dip = (s.x + s.w + 24.0, s.y + s.h + 24.0);
        let glass = glass::frame(1.0, false, 0, polarity, Some(e), Some(e), TEST_SMOKE, Accent::default());
        let px = with_frame_tweaked(None, None, None, 1.0, |f| {
            f.view = leak(View::Panel(page));
            f.page = page;
            f.glass = glass;
            tweak(f);
        }, |frame| {
            r.palette = frame.palette;
            painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
        });
        (r, px)
    }

    /// The panel `page` on `polarity` glass over `behind` with `tweak`
    /// applied: how many texts and icons it drew, those under their bar
    /// against the pixel painted beside them (4.5:1 text, 3:1 icons, in the
    /// colour as drawn at its alpha), and how many were too faint (alpha
    /// under 0.6, a disabled or fading look) to judge.
    fn glass_panel_audit(
        page: Page,
        polarity: glass::Polarity,
        behind: Behind,
        tweak: &dyn Fn(&mut Frame),
    ) -> (usize, Vec<String>, usize) {
        let (r, px) = glass_panel_paint(page, polarity, behind, tweak);
        let log = r.text_log.borrow().clone();
        let (mut checked, mut faint, mut bad) = (0, 0, Vec::new());
        for (bounds, rgb, alpha, icon) in log {
            let (x, y) = (bounds.x - 2.0, bounds.y + bounds.h / 2.0);
            if x < 0.0 || y < 0.0 || bounds.w < 1.0 || x as usize >= px.w || y as usize >= px.h {
                continue;
            }
            if alpha < 0.6 {
                faint += 1;
                continue;
            }
            // Not on the island (a page slid out past its edge, clipped away).
            if px.alpha(x as usize, y as usize) < 250.0 {
                continue;
            }
            let sample = rgb_at(&px, 1.0, x, y);
            checked += 1;
            let drawn = mix(sample, rgb, alpha);
            let (c, need) = (notch_colour::contrast(drawn, sample), if icon { 3.0 } else { 4.5 });
            if c < need {
                let what = if icon { "icon" } else { "text" };
                bad.push(format!(
                    "{page:?} {polarity:?} {behind:?}: {what} {rgb:06X} at {alpha} on {sample:06X} = {c:.2} at {bounds:?}"
                ));
            }
        }
        (checked, bad, faint)
    }

    /// The panel pages with data in them: a name, the page and what fills it.
    /// Not reached: the media page's album art (a decoded image the
    /// fixture would need) and the lyric (drawn in the notch, not the panel).
    fn populated_panel_cases() -> Vec<(&'static str, Page, Box<dyn Fn(&mut Frame)>)> {
        use crate::calendar::{CalEvent, CalStatus, CalendarSnapshot, EventTime};
        use crate::clipboard::{Clip, ClipData, ClipKind};
        use crate::devices::{Bus, Device, DeviceKind, Partition, Veto, VetoKind};
        use crate::notif::NotifEntry;
        use crate::pomodoro::{PomoSettings, Pomodoro};
        use crate::ui::phone_view::{CodeView, PhoneView, QrView, RecvView, RowStatus, RowView, Warn};
        use chrono::TimeZone;
        let today = NaiveDate::from_ymd_opt(2026, 11, 14).unwrap();
        let at = |h: u32, m: u32| {
            let t = today.and_hms_opt(h, m, 0).unwrap();
            EventTime::At(Local.from_local_datetime(&t).earliest().unwrap())
        };
        let p = theme::island(Accent::default(), theme::Surface::Espresso);
        let ev = |id: &str, title: &str, start, end, color| CalEvent {
            id: id.into(),
            calendar_id: "primary".into(),
            title: title.into(),
            start,
            end,
            description: String::new(),
            color,
            editable: true,
        };
        let pc = |id: &str, title: &str, start, end| CalEvent {
            calendar_id: crate::calendar::LOCAL_CALENDAR.into(),
            ..ev(id, title, start, end, None)
        };
        let snapshot = leaked(CalendarSnapshot {
            status: CalStatus::Ok,
            events: vec![
                ev("a", "Pameran arsitektur Jakarta", EventTime::AllDay(today), EventTime::AllDay(today + chrono::Days::new(3)), Some(p.sage)),
                ev("b", "Ulang tahun Rani", EventTime::AllDay(today), EventTime::AllDay(today + chrono::Days::new(1)), Some(p.plum)),
                ev("c", "Kopi pagi dengan tim", at(7, 0), at(7, 45), Some(p.plum)),
                ev("d", "Rapat koordinasi MEP", at(13, 0), at(14, 0), Some(p.ochre)),
                ev("e", "Review desain klien", at(16, 0), at(17, 30), None),
                pc("f", "Servis motor", at(9, 0), at(10, 0)),
                pc("g", "Arisan keluarga", EventTime::AllDay(today - chrono::Days::new(1)), EventTime::AllDay(today)),
            ],
            from: today - chrono::Days::new(40),
            to: today + chrono::Days::new(40),
            fetched_at: None,
        });
        let no_login = leaked(CalendarSnapshot { status: CalStatus::NeedsLogin, ..snapshot.clone() });
        let pc_band = leaked(CalendarSnapshot {
            events: vec![pc("h", "Arisan keluarga", EventTime::AllDay(today), EventTime::AllDay(today + chrono::Days::new(1)))],
            ..snapshot.clone()
        });
        let media = leaked(MediaInfo {
            title: "Senja di Kemang".into(),
            artist: "Studio Ruang".into(),
            playing: true,
            art: None,
            source_app: "Spotify.exe".into(),
            session_key: 0,
            can_seek: false,
        });
        let clip = |id, kind, pinned, data| Clip { id, kind, data, pinned, at: 1_700_000_000 };
        let clips = leaked(vec![
            clip(1, ClipKind::Text, true, ClipData::Text("Kisi-kisi kayu vertikal jarak 8 cm".into())),
            clip(2, ClipKind::Link, false, ClipData::Text("https://example.com/proyek".into())),
            clip(3, ClipKind::Code, false, ClipData::Text("let x = foo(1, 2);".into())),
            clip(4, ClipKind::Color, false, ClipData::Text("#E2683C".into())),
            clip(5, ClipKind::Text, false, ClipData::Text("Rapat jam 3".into())),
        ]);
        let clip_view = move |armed: bool| {
            move |f: &mut Frame| {
                f.clip = ClipView {
                    enabled: true,
                    items: clips.iter().collect(),
                    total: clips.len(),
                    query: "",
                    selection: (0, 0),
                    focused: false,
                    selected: Some(2),
                    scroll: 0,
                    now: today.and_hms_opt(12, 0, 0).unwrap(),
                    clearable: true,
                    armed,
                    preview: None,
                };
            }
        };
        let notes = leaked(vec![
            Note { id: "n1".into(), text: "Ide fasad\nKisi-kisi kayu vertikal.".into(), updated: 1_700_000_000, sticky: None },
            Note {
                id: "n2".into(),
                text: "Daftar material\nBata ekspos, kaca low-e.".into(),
                updated: 1_700_000_100,
                sticky: Some(crate::widgets::sticky::Sticky {
                    images: vec!["a.png".into(), "b.png".into()],
                    ..Default::default()
                }),
            },
            Note { id: "n3".into(), text: String::new(), updated: 1_700_000_200, sticky: Some(Default::default()) },
            Note {
                id: "n4".into(),
                text: "Judul catatan yang sangat panjang sekali untuk menguji pemotongan di tampilan Daftar dan Ringkas\nPotongan isi catatan yang juga cukup panjang untuk diuji.".into(),
                updated: 1_700_000_300,
                sticky: None,
            },
        ]);
        let reminders = leaked(vec![crate::reminders::Reminder {
            id: "r1".into(),
            text: "Kirim revisi gambar".into(),
            due_unix: 1_800_000_000,
            repeat: Default::default(),
            done: false,
            days: Vec::new(),
        }]);
        let notifs = leaked(vec![
            NotifEntry {
                id: 1,
                at: 1_700_000_000,
                read: false,
                source: "WhatsApp".into(),
                app_id: None,
                title: "Rani".into(),
                body: "Jadi makan siang?".into(),
                site: None,
            },
            NotifEntry {
                id: 2,
                at: 1_700_000_050,
                read: true,
                source: "Chrome".into(),
                app_id: None,
                title: "Unduhan selesai".into(),
                body: "laporan.pdf".into(),
                site: Some("example.com".into()),
            },
        ]);
        let devices = leaked(vec![
            Device {
                key: "A".into(),
                name: "SanDisk Ultra".into(),
                model: "SanDisk Ultra".into(),
                kind: DeviceKind::Usb,
                bus: Bus::Usb3,
                partitions: vec![Partition {
                    letter: 'E',
                    label: "SANDISK".into(),
                    fs: "exFAT".into(),
                    total: 57 << 30,
                    free: Some(38 << 30),
                }],
            },
            Device {
                key: "B".into(),
                name: "WD Elements".into(),
                model: "WD Elements 2621".into(),
                kind: DeviceKind::Hdd,
                bus: Bus::Usb3,
                partitions: vec![Partition {
                    letter: 'F',
                    label: "Proyek".into(),
                    fs: "NTFS".into(),
                    total: 500 << 30,
                    free: Some(150 << 30),
                }],
            },
        ]);
        let none = leaked(std::collections::HashSet::new());
        let vetoes = leaked(std::collections::HashMap::from([(
            "B".to_owned(),
            Veto { kind: VetoKind::WindowsApp, name: "Excel (Laporan.xlsx)".into() },
        )]));
        let busy = leaked(std::collections::HashSet::from(["A".to_owned()]));
        let pomo = |paused: bool| {
            let mut pm = Pomodoro::new(PomoSettings::default());
            let now = Instant::now();
            pm.skip(now);
            pm.skip(now);
            pm.start_pause(now.checked_sub(std::time::Duration::from_secs(378)).unwrap_or(now));
            if paused {
                pm.start_pause(now);
            }
            leaked(pm)
        };
        let (running, paused) = (pomo(false), pomo(true));
        let mut out = crate::cli::Output::default();
        let mut echoes = crate::cli_panel::Echoes::default();
        for (cmd, lines) in [
            ("git status", vec!["On branch main"]),
            ("cargo build", vec!["error: could not compile", "[exit 101]"]),
            ("ls", vec!["a.txt", "[exit 0]"]),
        ] {
            echoes.mark(&out);
            out.push(crate::cli::echo_line(cmd));
            for l in lines {
                out.push(l.to_owned());
            }
        }
        let (out, echoes) = (leaked(out), leaked(echoes));
        let cli = move |run: crate::cli_panel::RunState| {
            move |f: &mut Frame| {
                f.cli.output = out;
                f.cli.echoes = echoes;
                f.cli.run = run;
                f.cli.cwd = "D:\\Proyek\\Rumah";
            }
        };
        let ended = |code| crate::cli_panel::RunState::Ended {
            code,
            killed: false,
            took: std::time::Duration::from_secs(3),
        };
        let qr = leaked(crate::phone::qr::make("http://192.168.18.42:47390/s/AbCdEf").expect("a QR"));
        let rows = leaked(
            [
                ("IMG_0531.png", RowStatus::Done),
                ("VID_2026.mp4", RowStatus::Receiving(62)),
                ("scan.pdf", RowStatus::Failed),
                ("foto.png", RowStatus::Cancelled),
            ]
            .map(|(name, status)| RowView {
                name: name.into(),
                size: 5 << 20,
                kind: crate::shelf::ShelfKind::Image,
                status,
            }),
        );
        let phone = move |stage, qr_view: QrView<'static>| {
            move |f: &mut Frame| {
                f.phone = Some(leaked(PhoneView {
                    stage,
                    qr: qr_view,
                    recv: RecvView { rows, chip: "Android", files: 2, bytes: 10 << 20 },
                    net: crate::config::PhoneNet::Wifi,
                    switch_live: true,
                }));
            }
        };
        let code = |remaining, public| {
            QrView::Code(CodeView {
                qr,
                network: "Rumah-5G",
                addr: "192.168.18.42:47390",
                remaining,
                public,
                joined: "Tersambung: Android",
                tailnet: false,
                copied: false,
            })
        };
        let mole = |phase, report: Option<&'static crate::mole::MoleReport>| {
            move |f: &mut Frame| {
                let opts = crate::mole::MoleOpts::default();
                f.cleaner = Some(leaked(CleanerView {
                    mode: crate::clean::CleanMode::Mole,
                    checked: [false; 7],
                    armed: false,
                    scan: None,
                    scanning: false,
                    busy: false,
                    mole: MoleView {
                        phase,
                        opts,
                        show_log: false,
                        version: Some("1.30.0"),
                        tested: true,
                        summary: None,
                        log: leaked(Default::default()),
                        report,
                        scroll: 0,
                    },
                }));
            }
        };
        let failed = leaked(crate::mole::MoleReport {
            run: crate::mole::CleanRun { exit: Some(1), admin: crate::clean::AdminOutcome::NotAsked },
            freed: 400 << 20,
            drive: Some(('C', 47 << 30, 49 << 30)),
        });
        let done = leaked(crate::mole::MoleReport {
            run: crate::mole::CleanRun { exit: Some(0), admin: crate::clean::AdminOutcome::NotAsked },
            freed: 2 << 30,
            drive: Some(('C', 47 << 30, 49 << 30)),
        });
        let dev = move |ejecting: &'static std::collections::HashSet<String>, expanded: Option<&'static str>| {
            move |f: &mut Frame| {
                f.devices = DevicesView { list: devices, ejecting, vetoes, expanded, scroll: 0.0 };
            }
        };
        vec![
            ("media", Page::Media, Box::new(move |f: &mut Frame| { f.media = Some(media); f.lyrics_on = true; })),
            ("calendar month", Page::Calendar, Box::new(move |f: &mut Frame| f.calendar = snapshot)),
            ("calendar day", Page::Calendar, Box::new(move |f: &mut Frame| { f.calendar = snapshot; f.cal_view = CalView::Day; })),
            ("calendar week", Page::Calendar, Box::new(move |f: &mut Frame| { f.calendar = snapshot; f.cal_view = CalView::Week; })),
            ("calendar day pc band", Page::Calendar, Box::new(move |f: &mut Frame| { f.calendar = pc_band; f.cal_view = CalView::Day; })),
            ("calendar no login", Page::Calendar, Box::new(move |f: &mut Frame| f.calendar = no_login)),
            ("pomodoro running", Page::Pomodoro, Box::new(move |f: &mut Frame| f.pomodoro = running)),
            ("pomodoro paused", Page::Pomodoro, Box::new(move |f: &mut Frame| f.pomodoro = paused)),
            ("reminders", Page::Reminders, Box::new(move |f: &mut Frame| f.reminders = reminders)),
            ("notes", Page::Notes, Box::new(move |f: &mut Frame| f.notes = notes)),
            ("notes list", Page::Notes, Box::new(move |f: &mut Frame| { f.notes = notes; f.notes_view = NotesView::List; })),
            ("notes compact", Page::Notes, Box::new(move |f: &mut Frame| { f.notes = notes; f.notes_view = NotesView::Compact; })),
            ("clipboard", Page::Clipboard, Box::new(clip_view(false))),
            ("clipboard armed", Page::Clipboard, Box::new(clip_view(true))),
            ("notifications", Page::Notifications, Box::new(move |f: &mut Frame| f.notif.items = notifs)),
            ("notifications armed", Page::Notifications, Box::new(move |f: &mut Frame| { f.notif.items = notifs; f.notif.armed = true; })),
            ("devices veto", Page::Devices, Box::new(dev(none, None))),
            ("devices ejecting and expanded", Page::Devices, Box::new(dev(busy, Some("B")))),
            ("cli ok", Page::Cli, Box::new(cli(ended(Some(0))))),
            ("cli failed", Page::Cli, Box::new(cli(ended(Some(1))))),
            ("cli running", Page::Cli, Box::new(cli(crate::cli_panel::RunState::Running { since: Instant::now() }))),
            ("phone code", Page::Shelf, Box::new(phone(crate::model::PhoneStage::Qr, code(Some(200), false)))),
            ("phone code public", Page::Shelf, Box::new(phone(crate::model::PhoneStage::Qr, code(Some(200), true)))),
            ("phone code expired", Page::Shelf, Box::new(phone(crate::model::PhoneStage::Qr, code(None, false)))),
            ("phone no network", Page::Shelf, Box::new(phone(crate::model::PhoneStage::Qr, QrView::Warning(Warn::NoLan)))),
            ("phone receive", Page::Shelf, Box::new(phone(crate::model::PhoneStage::Receiving, code(Some(200), false)))),
            ("mole failed", Page::System, Box::new(mole(MolePhase::Finished { ok: false }, Some(failed)))),
            ("page slide", Page::Notes, Box::new(move |f: &mut Frame| {
                clip_view(false)(f);
                f.notes = notes;
                f.page_slide = 0.5;
                f.page_trail = [Some((Page::Clipboard, -0.5)), None];
            })),
            ("mole done", Page::System, Box::new(mole(MolePhase::Finished { ok: true }, Some(done)))),
        ]
    }

    #[test]
    fn a_faded_raised_fill_fades_its_edge_and_stays_a_plate() {
        // Each over a glass its ink reads on, so nothing holds the fill back.
        for (polarity, behind, fill, edge) in [
            (glass::Polarity::Frost, 0x808080, glass::RAISED_FROST.1, RAISED_EDGE_FROST.1),
            (glass::Polarity::Smoke, 0x2A2624, glass::RAISED_SMOKE.1, RAISED_EDGE_SMOKE.1),
        ] {
            let mut r = renderer();
            r.palette = theme::glass_palette(Accent::Terracotta);
            r.plates_on.set(true);
            r.glass_polarity.set(Some(polarity));
            r.glass_behind.set(Some(behind));
            let card = Rect { x: 10.0, y: 10.0, w: 120.0, h: 30.0 };
            let mut at = |a: f32| {
                r.plated.borrow_mut().clear();
                let px = painted(&mut r, (140.0, 50.0), |r| {
                    r.set_raised(r.palette.raised, a);
                    r.fill_round(card, 8.0);
                    // A label on the fill adds no plate of its own, faded or not.
                    let inner = Rect { x: 20.0, y: 16.0, w: 60.0, h: 18.0 };
                    r.text_colored("Hapus", &r.fonts.small, inner, r.palette.text, a);
                });
                let plates = r.plated.borrow().len();
                (px.alpha(70, 10), px.alpha(110, 28), plates)
            };
            let (full, body, full_plates) = at(1.0);
            let (dim, _, dim_plates) = at(0.25);
            assert_eq!((full_plates, dim_plates), (1, 1), "{polarity:?}: the fill is the one plate at any alpha");
            // The body is the thin raised fill; the top row adds the hairline
            // over it, and both fade to a quarter at 0.25.
            let want = |a: f32| 255.0 * (1.0 - (1.0 - fill * a) * (1.0 - edge * a));
            assert!((body - 255.0 * fill).abs() <= 2.0, "{polarity:?} body: {body}");
            assert!((full - want(1.0)).abs() <= 3.0, "{polarity:?} full: {full} vs {}", want(1.0));
            assert!((dim - want(0.25)).abs() <= 3.0, "{polarity:?} dim: {dim} vs {}", want(0.25));
        }
    }

    #[test]
    fn a_raised_fill_stacked_on_smoke_keeps_white_text_reading() {
        // A lit segment (`raised_hi`) on its track (`raised`): over the
        // tightest smoke glass the stack is held back so white still reads
        // on it, over a dark glass it is drawn in full.
        let stacked = |behind: u32| {
            let mut r = renderer();
            r.palette = theme::island(Accent::default(), theme::Surface::Espresso);
            r.plates_on.set(true);
            r.glass_polarity.set(Some(glass::Polarity::Smoke));
            r.glass_behind.set(Some(behind));
            let px = painted(&mut r, (140.0, 50.0), |r| {
                r.set_color(behind, 1.0);
                r.fill_round(Rect { x: 0.0, y: 0.0, w: 140.0, h: 50.0 }, 0.0);
                r.plated.borrow_mut().clear();
                r.set_raised(r.palette.raised, 1.0);
                r.fill_round(Rect { x: 10.0, y: 10.0, w: 120.0, h: 30.0 }, 8.0);
                r.set_raised(r.palette.raised_hi, 1.0);
                r.fill_round(Rect { x: 14.0, y: 14.0, w: 60.0, h: 22.0 }, 6.0);
            });
            rgb_at(&px, 1.0, 40.0, 30.0)
        };
        let tight = stacked(0x615E5C);
        let c = notch_colour::contrast(0xFFFFFF, tight);
        assert!(c >= 4.5, "white on the stack over the tightest smoke: {c:.2} on {tight:06X}");
        let dark = 0x1A1614;
        let full = mix(mix(dark, 0xFFFFFF, glass::RAISED_SMOKE.1), 0xFFFFFF, glass::RAISED_HI_SMOKE);
        assert!(near_rgb(stacked(dark), full, 3), "{:06X} vs {full:06X}", stacked(dark));
    }

    #[test]
    fn raised_fills_keep_their_edge_where_the_glass_is_light() {
        // The Calendar's view selector over white, on both polarities: the
        // track's edge stands out from the bare glass beside it, and the lit
        // view's edge from the track around it, by 8 levels or more.
        let apart = |a: u32, b: u32| [16, 8, 0].iter().any(|sh| ((a >> sh) & 0xFF).abs_diff((b >> sh) & 0xFF) >= 8);
        for polarity in POLARITIES {
            let (r, px) = glass_panel_paint(Page::Calendar, polarity, Behind::White, &|_| {});
            let raised: Vec<Rect> = r.plate_log.borrow().iter().filter(|(_, raised, _)| *raised).map(|(p, ..)| *p).collect();
            let inside = |a: &Rect, b: &Rect| a.x >= b.x && a.right() <= b.right() && a.y >= b.y && a.bottom() <= b.bottom();
            let (track, lit) = raised
                .iter()
                .flat_map(|t| raised.iter().filter(move |l| l.w < t.w / 2.0 && inside(l, t)).map(move |l| (*t, *l)))
                .next()
                .unwrap_or_else(|| panic!("{polarity:?}: no lit view in a track"));
            let y = track.y + track.h / 2.0;
            let (edge, glass) = (rgb_at(&px, 1.0, track.x + 0.5, y), rgb_at(&px, 1.0, track.x - 3.0, y));
            assert!(apart(edge, glass), "{polarity:?}: the track's edge {edge:06X} on the glass {glass:06X}");
            let y = lit.y + lit.h / 2.0;
            let (edge, track_px) = (rgb_at(&px, 1.0, lit.x + 0.5, y), rgb_at(&px, 1.0, lit.x - 2.0, y));
            assert!(apart(edge, track_px), "{polarity:?}: the lit view's edge {edge:06X} on the track {track_px:06X}");
        }
    }

    #[test]
    fn raised_fills_have_no_top_line_on_glass() {
        // A raised tile's top row is only the hairline over the fill, the
        // same as the middle of its left edge: no white line along the top.
        let near = |a: u32, b: u32| (0..3).all(|i| ((a >> (8 * i)) & 0xFF).abs_diff((b >> (8 * i)) & 0xFF) <= 2);
        let mut checked = 0;
        for polarity in POLARITIES {
            for behind in [Behind::White, Behind::Black] {
                let (r, px) = glass_panel_paint(Page::Calendar, polarity, behind, &|_| {});
                let raised: Vec<Rect> = r.plate_log.borrow().iter().filter(|(_, raised, _)| *raised).map(|(p, ..)| *p).collect();
                let covers = |o: &Rect, x: f32, y: f32| x >= o.x - 1.0 && x <= o.right() + 1.0 && y >= o.y - 1.0 && y <= o.bottom() + 1.0;
                for t in raised.iter().filter(|t| t.w > 12.0 && t.h > 8.0) {
                    let ((tx, ty), (sx, sy)) = ((t.x + t.w / 2.0, t.y), (t.x, t.y + t.h / 2.0));
                    if raised.iter().any(|o| o != t && (covers(o, tx, ty) || covers(o, sx, sy))) {
                        continue;
                    }
                    let (top, side) = (rgb_at(&px, 1.0, tx, ty), rgb_at(&px, 1.0, sx, sy));
                    assert!(near(top, side), "{polarity:?} over {behind:?}: top {top:06X} vs side {side:06X} at {t:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked >= 4, "only {checked} tiles looked at");
    }

    #[test]
    fn glass_panel_dots_read_on_the_glass() {
        // The inactive page dots take the caption colour on both polarities,
        // over the backdrop that is worst for each (smoke over white, frost
        // over black) and over the owner's case, Sage smoke over a mid olive.
        // They reach 2:1 against the glass, no more than that, and the lit dot
        // stands out more than any of them: a pager's hierarchy.
        let cases = [
            (glass::Polarity::Smoke, Behind::White, Accent::default()),
            (glass::Polarity::Frost, Behind::Black, Accent::default()),
            (glass::Polarity::Smoke, Behind::Olive, Accent::Sage),
        ];
        for (polarity, behind, accent) in cases {
            let page = Page::Calendar;
            let shown = Page::ALL.to_vec();
            let (r, px) = glass_panel_paint(page, polarity, behind, &|f| {
                f.pages = Page::ALL.to_vec();
                f.palette = theme::island(accent, theme::Surface::Espresso);
            });
            let s = shape_for(Style::Notch, panel_kind(page, false, false, false));
            // The paint puts the palette back when it is done, so ask for the
            // panel palette the same frame makes.
            let b = behind.backdrop(s);
            let e = glass::Extremes { darkest: b.darkest, lightest: b.lightest };
            let g = glass::frame(1.0, false, 0, polarity, Some(e), Some(e), TEST_SMOKE, accent).unwrap();
            let in_force = r.light_glass(g, true);
            assert_eq!(in_force.dot_off, in_force.secondary, "{polarity:?}: dot_off is the caption colour");
            let (dots, active) = crate::ui::panel_layout::page_dots(s, &shown, page);
            let contrast_of = |dot: &Rect| {
                let (cy, cx) = (dot.y + dot.h / 2.0, dot.x + dot.w / 2.0);
                let (ink, glass_beside) = (rgb_at(&px, 1.0, cx, cy), rgb_at(&px, 1.0, dot.x - 3.0, cy));
                (notch_colour::contrast(ink, glass_beside), ink, glass_beside)
            };
            let (lit, lit_ink, _) = contrast_of(&dots[active.expect("a lit dot")]);
            for (i, dot) in dots.iter().enumerate().filter(|(i, _)| Some(*i) != active) {
                let (c, ink, beside) = contrast_of(dot);
                let tag = format!("{polarity:?} {accent:?} over {behind:?}: dot {i} {ink:06X} on {beside:06X} = {c:.2}");
                // Where the accent itself reads under 2:1 the inactive dot
                // gives way to it, so the floor follows.
                assert!(c >= 2.0f32.min(lit * 0.85) - 0.05, "{tag}");
                assert!(c < lit, "{tag}, lit {lit_ink:06X} = {lit:.2}");
            }
        }
    }

    #[test]
    fn the_panel_pages_fill_raised_through_the_plate_route() {
        // A raised fill set with `set_color` would be an opaque block on glass.
        for (name, src) in [
            ("render_panel.rs", include_str!("render_panel.rs")),
            ("render_arrange.rs", include_str!("render_arrange.rs")),
        ] {
            for (n, line) in src.lines().enumerate() {
                let code = line.trim_start();
                if code.starts_with("//") {
                    continue;
                }
                let bad = code.contains("set_color(p.raised") || code.contains("set_color(self.palette.raised");
                assert!(!bad, "{name}:{}: {code}", n + 1);
            }
        }
    }

    /// Every panel case the glass tests paint: each page empty, then each
    /// populated case, as (name, page, tweak).
    fn every_panel_case() -> Vec<(String, Page, Box<dyn Fn(&mut Frame)>)> {
        let empty = Page::ALL.map(|page| (String::from("empty"), page, Box::new(|_: &mut Frame| {}) as Box<dyn Fn(&mut Frame)>));
        let populated = populated_panel_cases().into_iter().map(|(name, page, tweak)| (name.to_owned(), page, tweak));
        empty.into_iter().chain(populated).collect()
    }

    const POLARITIES: [glass::Polarity; 2] = [glass::Polarity::Smoke, glass::Polarity::Frost];

    #[test]
    fn every_panel_text_reads_on_the_glass() {
        // Smoke and frost, over black, white and a white-and-black split, at
        // the tint the app would draw for that backdrop: each text and icon
        // the panel draws reads on the glass or the fill under it, empty
        // pages and pages with data in them alike.
        let (mut checked, mut bad, mut cases) = (0, Vec::new(), 0);
        for (name, page, tweak) in every_panel_case() {
            for polarity in POLARITIES {
                for behind in Behind::ALL {
                    let (n, b, _) = glass_panel_audit(page, polarity, behind, &*tweak);
                    assert!(name == "empty" || n > 0, "{name} drew nothing");
                    checked += n;
                    bad.extend(b.into_iter().map(|m| format!("[{name}] {m}")));
                }
            }
            cases += 1;
        }
        assert!(cases > 35, "{cases} cases");
        assert!(checked > 1000, "only {checked} were looked at");
        assert!(bad.is_empty(), "{} of {checked} under their bar:\n{}", bad.len(), bad.join("\n"));
    }

    #[test]
    fn no_text_gets_a_plate_of_its_own() {
        // Every fill the glass panel judges text against is a raised fill or
        // a fill the page draws itself, never a rect grown round a run of
        // text or an icon (6 across, 2 down).
        for (name, page, tweak) in every_panel_case() {
            for polarity in POLARITIES {
                let (r, _) = glass_panel_paint(page, polarity, Behind::Black, &*tweak);
                let glyphs = r.text_log.borrow().clone();
                for (plate, raised, alpha) in r.plate_log.borrow().iter().copied() {
                    assert!(raised || alpha >= GLASS_WASH_MIN, "[{name}] {page:?} {polarity:?}: a faint fill at {plate:?}");
                    let hugs = glyphs.iter().any(|(g, ..)| {
                        (plate.y - (g.y - 2.0)).abs() < 0.01
                            && (plate.h - (g.h + 4.0)).abs() < 0.01
                            && plate.x >= g.x - 6.01
                            && plate.x <= g.x
                            && plate.right() <= g.right() + 6.01
                            && plate.right() >= g.right()
                    });
                    assert!(!hugs, "[{name}] {page:?} {polarity:?}: a plate round a glyph at {plate:?}");
                }
            }
        }
    }

    /// The panel `page` with `tweak` applied on a see-through island: its
    /// fill at `fill`, with the shadow the app draws for it. The renderer
    /// after the paint and the pixels as painted (not yet over a backdrop).
    fn see_through_panel_paint(page: Page, fill: f32, tweak: &dyn Fn(&mut Frame)) -> (Renderer, Px) {
        let s = shape_for(Style::Notch, panel_kind(page, false, false, false));
        let mut r = renderer();
        let dip = (s.x + s.w + 24.0, s.y + s.h + 24.0);
        let px = with_frame_tweaked(None, None, None, fill, |f| {
            f.view = leak(View::Panel(page));
            f.page = page;
            f.legibility = crate::ui::notch_fill::legibility(fill);
            tweak(f);
        }, |frame| {
            r.palette = frame.palette;
            painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
        });
        (r, px)
    }

    #[test]
    fn a_pc_event_carries_the_icon_only_beside_google() {
        use crate::calendar::{CalEvent, CalStatus, EventTime, LOCAL_CALENDAR};
        use chrono::TimeZone;
        let today = NaiveDate::from_ymd_opt(2026, 11, 14).unwrap();
        let at = |h: u32| {
            let t = today.and_hms_opt(h, 0, 0).unwrap();
            EventTime::At(Local.from_local_datetime(&t).earliest().unwrap())
        };
        let whole_day = (EventTime::AllDay(today), EventTime::AllDay(today + chrono::Days::new(1)));
        let paint = |view, (start, end): &(EventTime, EventTime), calendar_id: &str, status| {
            let event = CalEvent {
                id: "e".into(),
                calendar_id: calendar_id.into(),
                title: "Servis motor".into(),
                start: start.clone(),
                end: end.clone(),
                description: String::new(),
                color: None,
                editable: true,
            };
            let calendar = leaked(CalendarSnapshot {
                events: vec![event],
                ..CalendarSnapshot::empty(status, today)
            });
            let (r, px) = see_through_panel_paint(Page::Calendar, 1.0, &|f| {
                f.calendar = calendar;
                f.cal_view = view;
            });
            (r, px, &calendar.events)
        };
        let icons = |r: &Renderer| r.text_log.borrow().iter().filter(|t| t.3).count();
        for view in [CalView::Day, CalView::Week, CalView::Month] {
            for when in [(at(16), at(17)), whole_day.clone()] {
                let (google, google_px, _) = paint(view, &when, "a", CalStatus::Ok);
                let (pc, pc_px, _) = paint(view, &when, LOCAL_CALENDAR, CalStatus::Ok);
                let (alone, ..) = paint(view, &when, LOCAL_CALENDAR, CalStatus::NeedsLogin);
                assert_eq!(icons(&pc), icons(&google) + 1, "{view:?} {when:?}");
                assert!(gap(&pc_px, &google_px).1 > 0, "{view:?} {when:?}");
                assert_eq!(icons(&alone), icons(&google), "{view:?} {when:?}: no Google");
            }
        }

        // The month list's icon, right after the time.
        let s = shape_for(Style::Notch, panel_kind(Page::Calendar, false, false, false));
        let inked = |status| {
            let (r, px, events) = paint(CalView::Month, &(at(16), at(17)), LOCAL_CALENDAR, status);
            let l = crate::ui::panel_layout::calendar_layout(
                s, CalView::Month, today, today, events, &status, 0, false, 0.0, None,
            );
            let row = l.rows[0].1;
            let line = Rect { x: row.x + 12.0, y: row.y + 16.0, w: row.w - 12.0, h: 14.0 };
            let log = r.text_log.borrow();
            let time = log.iter().find(|t| !t.3 && t.0.x >= line.x && t.0.y >= line.y - 1.0);
            let time = time.expect("the time").0;
            let m = panel::mark_rect(time.right(), line);
            assert_eq!((m.x, m.w, m.h), (time.right() + 5.0, 11.0, 11.0));
            let ground = rgb_at(&px, 1.0, m.x, m.y);
            let (x0, y0) = (m.x.ceil() as usize, m.y.ceil() as usize);
            (y0..y0 + 10).any(|y| (x0..x0 + 10).any(|x| rgb_at(&px, 1.0, x as f32, y as f32) != ground))
        };
        assert!(inked(CalStatus::Ok));
        assert!(!inked(CalStatus::NeedsLogin));
    }

    #[test]
    fn a_narrow_day_block_keeps_its_title_over_the_icon() {
        use crate::calendar::{CalEvent, CalStatus, EventTime, LOCAL_CALENDAR};
        use chrono::TimeZone;
        let today = NaiveDate::from_ymd_opt(2026, 11, 14).unwrap();
        let at = |h: u32| {
            let t = today.and_hms_opt(h, 0, 0).unwrap();
            EventTime::At(Local.from_local_datetime(&t).earliest().unwrap())
        };
        // `n` events at the same hour, so they share the width in lanes.
        let icons = |n: usize, calendar_id: &str| {
            let event = |i: usize| CalEvent {
                id: format!("e{i}"),
                calendar_id: calendar_id.into(),
                title: "Servis motor".into(),
                start: at(10),
                end: at(11),
                description: String::new(),
                color: None,
                editable: true,
            };
            let calendar = leaked(CalendarSnapshot {
                events: (0..n).map(event).collect(),
                ..CalendarSnapshot::empty(CalStatus::Ok, today)
            });
            let (r, _) = see_through_panel_paint(Page::Calendar, 1.0, &|f| {
                f.calendar = calendar;
                f.cal_view = CalView::Day;
            });
            r.text_log.borrow().iter().filter(|t| t.3).count()
        };
        assert_eq!(icons(2, LOCAL_CALENDAR), icons(2, "a") + 2, "wide lanes");
        assert_eq!(icons(100, LOCAL_CALENDAR), icons(100, "a"), "44 dip lanes");
    }

    /// `px` (premultiplied) laid over a flat `rgb` backdrop.
    fn over(px: &Px, rgb: u32) -> Px {
        let bg = [rgb & 0xFF, (rgb >> 8) & 0xFF, (rgb >> 16) & 0xFF];
        let bgra = px
            .bgra
            .chunks(4)
            .flat_map(|p| {
                let a = u32::from(p[3]);
                let ch = |i: usize| (u32::from(p[i]) + bg[i] * (255 - a) / 255).min(255) as u8;
                [ch(0), ch(1), ch(2), 255]
            })
            .collect();
        Px { w: px.w, h: px.h, bgra }
    }

    /// Every panel case see-through at `fill` over white against the same
    /// case on the solid panel: how many texts were judged, and those that
    /// read at 4.5:1 on the solid panel but not see-through (against the
    /// pixel beside them). Looks dimmed on purpose (other-month days, the
    /// terminal's quiet lines, a disabled row) are under 4.5:1 on the solid
    /// panel too, so they are left out.
    fn see_through_panel_audit(fill: f32, look: &dyn Fn(&mut Frame)) -> (usize, Vec<String>) {
        let (mut checked, mut bad) = (0, Vec::new());
        for (name, page, tweak) in every_panel_case() {
            let tweak = |f: &mut Frame| {
                look(f);
                tweak(f);
            };
            let (solid_r, solid) = see_through_panel_paint(page, 1.0, &tweak);
            let (r, raw) = see_through_panel_paint(page, fill, &tweak);
            let px = over(&raw, 0xFFFFFF);
            let (solid_log, log) = (solid_r.text_log.borrow().clone(), r.text_log.borrow().clone());
            assert_eq!(solid_log.len(), log.len(), "[{name}] the same texts both ways");
            // How `rgb` at `alpha` reads beside `bounds` on `px`, or `None`
            // off the island (`least` alpha) or off the canvas.
            let reads = |px: &Px, island: &Px, least: f32, (bounds, rgb, alpha): (Rect, u32, f32)| {
                let (x, y) = (bounds.x - 2.0, bounds.y + bounds.h / 2.0);
                if x < 0.0 || y < 0.0 || bounds.w < 1.0 || x as usize >= px.w || y as usize >= px.h {
                    return None;
                }
                if island.alpha(x as usize, y as usize) < least {
                    return None;
                }
                let sample = rgb_at(px, 1.0, x, y);
                Some((notch_colour::contrast(mix(sample, rgb, alpha), sample), sample))
            };
            for (&(sb, srgb, sa, icon), &(b, rgb, a, _)) in solid_log.iter().zip(&log) {
                // A fade under 0.6 (a disabled row's 0.5) keeps its alpha, as
                // on the glass panel (`glass_panel_audit`).
                if icon || sa < 0.6 {
                    continue;
                }
                let Some((was, _)) = reads(&solid, &solid, 252.0, (sb, srgb, sa)) else {
                    continue;
                };
                let Some((c, sample)) = reads(&px, &raw, fill * 255.0 - 3.0, (b, rgb, a)) else {
                    continue;
                };
                if was < 4.5 {
                    continue;
                }
                checked += 1;
                if c < 4.5 {
                    bad.push(format!("[{name}] {page:?}: {rgb:06X} at {a} on {sample:06X} = {c:.2} (solid {was:.2}) at {b:?}"));
                }
            }
        }
        (checked, bad)
    }

    #[test]
    fn see_through_panel_text_reads_on_white() {
        // Tembus at its floor over a white wallpaper, the worst case: every
        // text that reads at 4.5:1 on the solid panel, on every page, still
        // does. Polos, and Gradasi (its lighter bottom, its own floor) in
        // Ochre and with the Krem corgi's tint.
        for (name, fill, look) in see_through_looks() {
            let (checked, bad) = see_through_panel_audit(fill, &*look);
            assert!(checked > 300, "{name}: only {checked} were looked at");
            assert!(bad.is_empty(), "{name}: {} of {checked} under 4.5:1:\n{}", bad.len(), bad.join("\n"));
        }
    }

    /// The looks the see-through audit paints, each with its floor: Polos,
    /// Gradasi in Ochre, and Gradasi with the Krem corgi's tint on Plum.
    fn see_through_looks() -> Vec<(&'static str, f32, Box<dyn Fn(&mut Frame)>)> {
        use crate::theme::{CorgiColor, Mascot};
        use crate::ui::notch_fill::{PANEL_FLOOR, PANEL_FLOOR_GRADIENT};
        let krem = CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Krem, ..CatLook::default() };
        vec![
            ("polos", PANEL_FLOOR, Box::new(|_: &mut Frame| {})),
            ("gradasi ochre", PANEL_FLOOR_GRADIENT, Box::new(|f: &mut Frame| {
                f.notch_style = NotchStyle::Gradient;
                f.palette = theme::island(Accent::Ochre, theme::Surface::Espresso);
                f.notch_tint = Accent::Ochre.rgb();
            })),
            ("gradasi krem", PANEL_FLOOR_GRADIENT, Box::new(move |f: &mut Frame| {
                f.notch_style = NotchStyle::Gradient;
                f.palette = theme::island(Accent::default(), theme::Surface::Plum);
                f.cat = krem;
                f.notch_tint = notch_colour::tint(krem, true, f.palette.accent);
            })),
        ]
    }

    #[test]
    fn see_through_panel_ink_holds_through_the_morph() {
        // Opening from a 30 % notch the fill runs from 0.3 up to the floor:
        // every text and icon keeps the colour and alpha it rests with, on
        // the bare panel, on tiles and on washes alike. No flash.
        use crate::model::Shortcut;
        use crate::tiles::Tile;
        let cases = populated_panel_cases();
        let find = |n: &str| &cases.iter().find(|(name, ..)| *name == n).expect("a case").2;
        let tiles = vec![Tile::Builtin(Shortcut::Screenshot), Tile::Builtin(Shortcut::Calculator)];
        let shortcuts = move |f: &mut Frame| f.tiles = tiles.clone();
        let pages: [(Page, &dyn Fn(&mut Frame)); 4] = [
            (Page::Calendar, &**find("calendar month")),
            (Page::Calendar, &**find("calendar day")),
            (Page::Media, &**find("media")),
            (Page::Shortcuts, &shortcuts),
        ];
        for (name, rest, look) in see_through_looks() {
            for (page, tweak) in pages {
                let inks = |fill: f32| {
                    let (r, _) = see_through_panel_paint(page, fill, &|f| {
                        look(f);
                        tweak(f);
                    });
                    let log = r.text_log.borrow().iter().map(|&(_, rgb, a, icon)| (rgb, a.to_bits(), icon)).collect::<Vec<_>>();
                    log
                };
                let at_rest = inks(rest);
                assert!(!at_rest.is_empty());
                for fill in [0.3, 0.5] {
                    assert_eq!(inks(fill), at_rest, "{name} {page:?} at {fill}");
                }
            }
        }
    }

    #[test]
    fn see_through_panel_tiles_are_not_opaque() {
        // A Pintasan tile on a red wallpaper: the red shows through it on
        // Tembus, where the solid panel's tile is the raised colour alone.
        use crate::model::Shortcut;
        use crate::tiles::Tile;
        let tiles = vec![Tile::Builtin(Shortcut::Screenshot), Tile::Builtin(Shortcut::Calculator)];
        let s = shape_for(Style::Notch, panel_kind(Page::Shortcuts, false, false, false));
        let tile = crate::ui::panel_layout::shortcuts_layout(s, false, &tiles).tiles[0].1;
        // Inside the tile, clear of its glyph and label.
        let (x, y) = (tile.x + 5.0, tile.y + tile.h / 2.0);
        let red = |fill: f32| {
            let (_, raw) = see_through_panel_paint(Page::Shortcuts, fill, &|f| f.tiles = tiles.clone());
            rgb_at(&over(&raw, 0xFF0000), 1.0, x, y) >> 16
        };
        let (solid, see) = (red(1.0), red(crate::ui::notch_fill::PANEL_FLOOR));
        assert!(see >= solid + 5, "the tile's red: {see} see-through vs {solid} solid");
    }

    /// Writes Pintasan, Kalender and Musik on Tembus 30 % over a light and a
    /// dark wallpaper, Kalender under Gradasi Ochre over the light one, and
    /// Kalender part-way through opening (fill 0.45) and closing (fill 0.5),
    /// as PNGs into the folder `DI_SEE_THROUGH_SHOTS` names, to look at by
    /// eye. Nothing without it.
    #[test]
    #[ignore]
    fn dump_see_through_pages() {
        use crate::config::NotchFill;
        use crate::model::Shortcut;
        use crate::tiles::Tile;
        use crate::ui::notch_fill::{legibility, panel_fill_alpha};
        let Ok(dir) = std::env::var("DI_SEE_THROUGH_SHOTS") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let panel = panel_fill_alpha(NotchFill::Transparent, 30, false);
        let tiles = vec![
            Tile::Builtin(Shortcut::Screenshot),
            Tile::Builtin(Shortcut::Clipboard),
            Tile::Builtin(Shortcut::Search),
            Tile::Builtin(Shortcut::Calculator),
        ];
        let cases = populated_panel_cases();
        let find = |n: &str| &cases.iter().find(|(name, ..)| *name == n).expect("a case").2;
        let calendar = find("calendar month");
        let shortcuts = move |f: &mut Frame| f.tiles = tiles.clone();
        let pages: [(&str, Page, &dyn Fn(&mut Frame)); 3] = [
            ("shortcuts", Page::Shortcuts, &shortcuts),
            ("calendar", Page::Calendar, &**calendar),
            ("music", Page::Media, &**find("media")),
        ];
        let write = |file: String, px: &Px| {
            let png = crate::screenshot::win::encode_png(px.w as u32, px.h as u32, &px.bgra).expect("a PNG");
            std::fs::write(dir.join(file), png).unwrap();
        };
        let (light, dark) = (0xE9E4DA, 0x26303A);
        for (behind, rgb) in [("light", light), ("dark", dark)] {
            for (name, page, tweak) in pages {
                let (_, raw) = see_through_panel_paint(page, panel, tweak);
                write(format!("{name}-{behind}.png"), &over(&raw, rgb));
            }
        }
        let looks = see_through_looks();
        let ochre = &looks.iter().find(|(name, ..)| *name == "gradasi ochre").expect("ochre").2;
        let gradient = panel_fill_alpha(NotchFill::Transparent, 30, true);
        let (_, raw) = see_through_panel_paint(Page::Calendar, gradient, &|f| {
            ochre(f);
            calendar(f);
        });
        write("calendar-gradasi-ochre-light.png".into(), &over(&raw, light));
        // Mid-morph, the shape 80 % of the way between the notch and the
        // panel: opening at fill 0.45, closing at fill 0.5. The text keeps
        // the colours it rests with.
        let rest = shape_for(Style::Notch, panel_kind(Page::Calendar, false, false, false));
        let idle = shape_for(Style::Notch, ShapeKind::Idle);
        let lerp = |a: f32, b: f32| a + (b - a) * 0.8;
        let shape = ShapeRect { x: lerp(idle.x, rest.x), w: lerp(idle.w, rest.w), h: lerp(idle.h, rest.h), ..rest };
        for (name, fill, closing) in [("opening", 0.45, false), ("closing", 0.5, true)] {
            let mut r = renderer();
            let dip = (rest.x + rest.w + 24.0, rest.y + rest.h + 24.0);
            let raw = with_frame_tweaked(None, None, None, fill, |f| {
                calendar(f);
                f.page = Page::Calendar;
                f.legibility = legibility(fill);
                f.transit.fade_floor_h = idle.h;
                if closing {
                    f.view = leak(View::Idle);
                    f.transit.leaving = Some(Page::Calendar);
                    f.transit.content_alpha = 0.3;
                } else {
                    f.view = leak(View::Panel(Page::Calendar));
                }
            }, |frame| {
                r.palette = frame.palette;
                painted(&mut r, dip, |r| r.paint_island(Style::Notch, shape, frame).unwrap())
            });
            write(format!("calendar-{name}-light.png"), &over(&raw, light));
        }
    }

    /// Writes every panel case on both polarities over each worst backdrop as
    /// `<page>-<case>-<polarity>-<backdrop>.png` into the folder
    /// `DI_GLASS_SHOTS` names, to look at by eye. Nothing without it.
    #[test]
    #[ignore]
    fn dump_glass_pages() {
        let Ok(dir) = std::env::var("DI_GLASS_SHOTS") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, page, tweak) in every_panel_case() {
            for polarity in POLARITIES {
                for behind in Behind::ALL {
                    let (_, px) = glass_panel_paint(page, polarity, behind, &*tweak);
                    let png = crate::screenshot::win::encode_png(px.w as u32, px.h as u32, &px.bgra).expect("a PNG");
                    let file = format!("{page:?}-{name}-{polarity:?}-{behind:?}.png").replace(' ', "_").to_lowercase();
                    std::fs::write(dir.join(file), png).unwrap();
                }
            }
        }
    }

    #[test]
    fn the_island_stays_opaque_while_it_morphs_into_glass() {
        // An opaque solid fill fading into glass over a red backdrop: the
        // backdrop goes down whole first, so no desktop shows through.
        for style in [Style::Notch, Style::Pill] {
            let s = shape_for(style, ShapeKind::Panel);
            for share in [0.25, 0.5, 0.75] {
                let px = glass_painted(style, s, 1.0, Some(on_glass(share, 0.2)));
                let a = px.alpha((s.x + s.w / 2.0) as usize, (s.y + s.h / 2.0) as usize);
                assert!(a >= 254.0, "{style:?} at share {share}: alpha {a}");
            }
        }
    }

    #[test]
    fn glass_rim_fades_toward_the_top_and_the_sheen_lifts_the_bottom() {
        let s = shape_for(Style::Notch, ShapeKind::Panel);
        let px = glass_painted(Style::Notch, s, 1.0, Some(on_glass(1.0, 0.2)));
        let body = mix(0xFF0000, glass::FROST_RGB, 0.2);
        let green = |c: u32| (c >> 8) & 0xFF;
        // The rim along the right side: white low down, none near the top.
        let side = |y: f32| rgb_at(&px, 1.0, s.x + s.w - 0.5, y);
        let (low_side, top_side) = (side(s.y + s.h * 0.6), side(s.y + 2.0));
        assert!(green(low_side) > green(top_side) + 50, "{low_side:06X} vs {top_side:06X}");
        // The sheen: lighter just above the bottom edge than mid-panel, if
        // only a little.
        let low = rgb_at(&px, 1.0, s.x + s.w / 2.0, s.y + s.h - 3.0);
        assert!(green(low) >= green(body) + 8, "{low:06X} vs {body:06X}");
    }

    #[test]
    fn glass_has_no_coloured_fringes() {
        // Over a neutral grey nothing tints the side edges pink or cyan:
        // every pixel within 3 dip of either side keeps red and blue together.
        let s = shape_for(Style::Notch, ShapeKind::Panel);
        for g in [on_glass(1.0, 0.2), on_smoke(1.0, 0.2)] {
            let px = glass_painted_on(0x808080, Style::Notch, s, 1.0, Some(g));
            let mut seen = 0;
            for i in 0..6 {
                let dx = 0.25 + i as f32 * 0.5;
                for x in [s.x + dx, s.x + s.w - dx] {
                    let mut y = s.y + 1.0;
                    while y < s.y + s.h - 1.0 {
                        let c = rgb_at(&px, 1.0, x, y);
                        let (red, blue) = ((c >> 16 & 0xFF) as i32, (c & 0xFF) as i32);
                        assert!((red - blue).abs() <= 12, "{:?}: {c:06X} at ({x}, {y})", g.polarity);
                        seen += 1;
                        y += 2.0;
                    }
                }
            }
            assert!(seen > 100, "{seen} looked at");
        }
    }

    #[test]
    fn smoke_tints_with_the_surface_and_frost_with_white() {
        let s = shape_for(Style::Notch, ShapeKind::Panel);
        let t = 0.3;
        for (g, rgb) in [(on_smoke(1.0, t), TEST_SMOKE), (on_glass(1.0, t), 0xFFFBF5)] {
            let px = glass_painted_on(0x808080, Style::Notch, s, 1.0, Some(g));
            let got = rgb_at(&px, 1.0, s.x + s.w / 2.0, s.y + s.h / 2.0);
            let want = mix(0x808080, rgb, t);
            assert!(near_rgb(got, want, 6), "{:?}: {got:06X} vs {want:06X}", g.polarity);
        }
    }

    #[test]
    fn a_new_backdrop_forces_a_full_redraw() {
        let mut r = renderer();
        let s = shape(Style::Notch, 190.0, 34.0);
        let sign = |r: &Renderer| {
            with_frame_tweaked(None, None, None, 1.0, |f| f.glass = Some(on_glass(1.0, 0.3)), |frame| {
                r.signature(SIZE { cx: 640, cy: 200 }, POINT { x: 0, y: 0 }, Style::Notch, s, frame, 1.0)
            })
        };
        r.set_backdrop(Some(Arc::new(flat_backdrop(0x336699, 4, 1))));
        let first = sign(&r);
        assert_eq!((first.glass_gen, first.glass_share), (1, 1.0));
        // The same backdrop again is a dirty redraw.
        assert!(matches!(dirty::plan(Some(&first), &first.clone()), Plan::Dirty(_)));
        r.set_backdrop(Some(Arc::new(flat_backdrop(0x336699, 4, 2))));
        let second = sign(&r);
        assert_eq!(second.glass_gen, 2);
        assert_eq!(dirty::plan(Some(&first), &second), Plan::Full);
        // Without a backdrop the frame is not glass at all.
        r.set_backdrop(None);
        let none = sign(&r);
        assert_eq!((none.glass_gen, none.glass_share), (0, 0.0));
    }

    #[test]
    fn glass_turns_the_palette_by_polarity() {
        let palette_on_view = |view: View, glass: Option<GlassFrame>| {
            let kind = if matches!(view, View::Panel(_)) { ShapeKind::Panel } else { ShapeKind::Idle };
            let s = shape_for(Style::Notch, kind);
            let mut r = renderer();
            r.set_backdrop(Some(Arc::new(flat_backdrop(0x000000, 4, 1))));
            with_frame_tweaked(None, None, None, 1.0, |f| {
                f.view = leak(view);
                f.glass = glass;
            }, |frame| {
                r.palette = frame.palette;
                let dip = (s.x + s.w + 4.0, s.y + s.h + 4.0);
                painted(&mut r, dip, |r| r.paint_island_inner(Style::Notch, s, frame).unwrap());
                r.palette
            })
        };
        let palette_on = |glass: Option<GlassFrame>| palette_on_view(View::Idle, glass);
        let panel = theme::glass_palette(Accent::Terracotta);
        let dark = theme::island(Accent::default(), theme::Surface::Espresso);
        let clipboard = View::Panel(Page::Clipboard);
        // Frost: the light glass palette; smoke keeps the island's own. Both
        // take the caption colour for dot_off, which reads on the glass.
        let on_panel = |p: Palette| Palette { dot_off: p.secondary, ..p };
        assert_eq!(palette_on_view(clipboard.clone(), Some(on_glass(1.0, 0.2))), on_panel(panel));
        assert_eq!(palette_on_view(clipboard, Some(on_smoke(1.0, 0.2))), on_panel(dark));
        // Small states fall back to the polarity's ink over the tinted worst pixel.
        let small = palette_on(Some(on_glass(0.8, 0.55)));
        let behind = mix(0x000000, glass::FROST_RGB, 0.55);
        assert_eq!(small, glass::small_palette(panel, behind, notch_colour::INK));
        let small = palette_on(Some(on_smoke(0.8, 0.55)));
        let behind = mix(0xFFFFFF, TEST_SMOKE, 0.55);
        assert_eq!(small, glass::small_palette(dark, behind, notch_colour::CREAM));
        // Up to half way the island is still the dark one.
        assert_eq!(palette_on(Some(on_glass(0.5, 0.2))), dark);
        assert_eq!(palette_on(None), dark);
    }

    /// The glass tint and the plates follow how far the panel is open, both
    /// ways: no jump on the first frame of an open or a close.
    #[test]
    fn glass_tint_and_plates_follow_the_panel_through_the_morph() {
        let page = Page::Clipboard;
        let s = shape_for(Style::Notch, panel_kind(page, false, false, false));
        let idle = shape_for(Style::Notch, ShapeKind::Idle);
        let g = GlassFrame { tint: 0.55, panel_tint: 0.15, ..on_glass(1.0, 0.15) };
        // The island `h` tall with the panel open (`View::Panel`) or closing
        // (`leaving`, the idle view under it not yet faded in): the colour
        // 6 dip in from its left edge half way down, and the plates drawn.
        let paint = |closing: bool, h: f32| {
            let mut r = renderer();
            r.set_backdrop(Some(Arc::new(flat_backdrop(0xFF0000, 8, 1))));
            let shape = ShapeRect { h, ..s };
            let dip = (s.x + s.w + 24.0, s.y + s.h + 24.0);
            with_frame_tweaked(None, None, None, 1.0, |f| {
                f.page = page;
                f.glass = Some(g);
                f.transit.fade_floor_h = idle.h;
                f.transit.content_alpha = 0.0;
                if closing {
                    f.view = leak(View::Idle);
                    f.transit.leaving = Some(page);
                } else {
                    f.view = leak(View::Panel(page));
                }
            }, |frame| {
                r.palette = frame.palette;
                let px = painted(&mut r, dip, |r| r.paint_island(Style::Notch, shape, frame).unwrap());
                (rgb_at(&px, 1.0, s.x + 6.0, shape.y + shape.h / 2.0), r.plate_log.borrow().len())
            })
        };
        let red = 0xFF0000;
        let frost = glass::FROST_RGB;
        let (panel, small) = (mix(red, frost, 0.15), mix(red, frost, 0.55));
        let (open, open_plates) = paint(false, s.h);
        assert!(near_rgb(open, panel, 12), "open: {open:06X} vs {panel:06X}");
        assert!(open_plates > 0, "the open panel sits on plates");
        // The first frame of the close: still the panel's tint and plates.
        let (closing, closing_plates) = paint(true, s.h);
        assert!(near_rgb(closing, panel, 12), "close start: {closing:06X} vs {panel:06X}");
        assert_eq!(closing_plates, open_plates, "the closing panel keeps its plates");
        // Half way the tint is between the two.
        let mid_h = idle.h + (s.h - idle.h) / 2.0;
        let (half, _) = paint(true, mid_h);
        let between = mix(red, frost, 0.35);
        assert!(near_rgb(half, between, 12), "half: {half:06X} vs {between:06X}");
        // The close's end and the open's start: the small states' tint.
        let (end, _) = paint(true, idle.h);
        assert!(near_rgb(end, small, 12), "close end: {end:06X} vs {small:06X}");
        let (start, _) = paint(false, idle.h);
        assert!(near_rgb(start, small, 12), "open start: {start:06X} vs {small:06X}");
    }

    /// A mascot of `look` in a 40 dip square at (20, 4) over `bg`, painted
    /// with `glass` as the (glass colour, polarity) under it; the grey level of
    /// each dip along a row through the head's left half (the eyes are right
    /// of it), from 8 dip left of the square.
    fn head_row(look: CatLook, glass: Option<(u32, glass::Polarity)>, bg: u32) -> Vec<u32> {
        let mut r = renderer();
        r.cat.set(look);
        r.glass_behind.set(glass.map(|(behind, _)| behind));
        r.glass_polarity.set(glass.map(|(_, p)| p));
        let area = Rect { x: 20.0, y: 4.0, w: 40.0, h: 40.0 };
        let px = painted(&mut r, (80.0, 48.0), |r| {
            r.set_color(bg, 1.0);
            let target = r.target.as_ref().unwrap();
            unsafe { target.rt.FillRectangle(&d2d_rect(Rect { x: 0.0, y: 0.0, w: 80.0, h: 48.0 }), &target.brush) };
            let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
            r.paint_robot_at(area, robot, 1.0);
        });
        let y = area.y + area.h * 0.62;
        (0..20)
            .map(|i| rgb_at(&px, r.scale, area.x - 8.0 + i as f32, y))
            .map(|c| ((c >> 16 & 0xFF) + (c >> 8 & 0xFF) + (c & 0xFF)) / 3)
            .collect()
    }

    /// A mascot of `look` in a 40 dip square at (20, 4) on a see-through
    /// island (white at `fill` alpha), with the see-through halo at `legible`
    /// and, if given, the Gradasi bottom the coat sits on.
    fn halo_shot(look: CatLook, expr: Expr, legible: f32, gradasi: Option<u32>) -> Px {
        let mut r = renderer();
        r.cat.set(look);
        r.legible.set(legible);
        if let Some(bottom) = gradasi {
            r.notch_grad.set(Some(NotchGrad { y: 0.0, h: 48.0, top: 0x17120F, bottom }));
            r.notch_halo.set(true);
        }
        let area = Rect { x: 20.0, y: 4.0, w: 40.0, h: 40.0 };
        painted(&mut r, (80.0, 48.0), |r| {
            r.set_color(0xFFFFFF, HALO_FILL);
            let target = r.target.as_ref().unwrap();
            unsafe { target.rt.FillRectangle(&d2d_rect(Rect { x: 0.0, y: 0.0, w: 80.0, h: 48.0 }), &target.brush) };
            r.paint_robot_at(area, RobotFrame { expr, pose: Pose::default() }, 1.0);
        })
    }

    const HALO_FILL: f32 = 0.3;

    /// Where the island's fill alone shows in `shot` and how far (px) it is
    /// from the nearest pixel the mascot itself covers (`bare`, no halo).
    fn outside_the_mascot(bare: &Px) -> Vec<(usize, usize, f32)> {
        let fill = 255.0 * HALO_FILL;
        let inside: Vec<(usize, usize)> = (0..bare.h)
            .flat_map(|y| (0..bare.w).map(move |x| (x, y)))
            .filter(|&(x, y)| (bare.alpha(x, y) - fill).abs() > 2.0)
            .collect();
        assert!(inside.len() > 100, "the mascot is drawn");
        (0..bare.h)
            .flat_map(|y| (0..bare.w).map(move |x| (x, y)))
            .filter(|&(x, y)| (bare.alpha(x, y) - fill).abs() <= 2.0)
            .map(|(x, y)| {
                let d = inside
                    .iter()
                    .map(|&(ix, iy)| (ix as f32 - x as f32).hypot(iy as f32 - y as f32))
                    .fold(f32::MAX, f32::min);
                (x, y, d)
            })
            .collect()
    }

    /// The mascots and expressions the see-through halo is checked on.
    fn halo_cases() -> Vec<(CatLook, Expr)> {
        use crate::theme::Mascot;
        let corgi = CatLook { mascot: Mascot::Corgi, ..CatLook::default() };
        vec![
            (corgi, Expr::Idle),
            (CatLook::default(), Expr::Idle),
            (CatLook::default(), Expr::Typing),
        ]
    }

    /// No box: far from the mascot's own outline the fill is as bare as ever.
    fn assert_no_box(look: CatLook, expr: Expr, legible: f32, gradasi: Option<u32>) {
        let bare = halo_shot(look, expr, 0.0, None);
        let shot = halo_shot(look, expr, legible, gradasi);
        let fill = 255.0 * HALO_FILL;
        let mut far = 0;
        for (x, y, d) in outside_the_mascot(&bare) {
            if d >= 2.5 {
                far += 1;
                assert!((shot.alpha(x, y) - fill).abs() <= 2.0, "{:?} {expr:?}: dark at ({x}, {y}), {d} px out: {}", look.mascot, shot.alpha(x, y));
            }
        }
        assert!(far > 500, "{far} pixels looked at");
    }

    /// An edge: right along the outline something darker than the fill.
    fn assert_edge(look: CatLook, expr: Expr, legible: f32, gradasi: Option<u32>) -> f32 {
        let bare = halo_shot(look, expr, 0.0, None);
        let shot = halo_shot(look, expr, legible, gradasi);
        let fill = 255.0 * HALO_FILL;
        let darkest = outside_the_mascot(&bare)
            .into_iter()
            .filter(|&(_, _, d)| d <= 1.5)
            .map(|(x, y, _)| shot.alpha(x, y) - fill)
            .fold(0.0, f32::max);
        assert!(darkest > 12.0, "{:?} {expr:?}: no edge, darkest +{darkest}", look.mascot);
        darkest
    }

    /// Writes the corgi, the cat and the typing cat on a 30 % see-through
    /// island over a light and a dark backdrop as `<mascot>-<expr>-<backdrop>.png`
    /// into the folder `DI_MASCOT_SHOTS` names, 6 px to the dip, to look at
    /// by eye. Nothing without it.
    #[test]
    #[ignore]
    fn dump_see_through_mascots() {
        let Ok(dir) = std::env::var("DI_MASCOT_SHOTS") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (look, expr) in halo_cases() {
            for (name, backdrop) in [("light", 0xEDEDED), ("dark", 0x303840)] {
                let mut r = renderer();
                r.scale = 6.0;
                r.cat.set(look);
                r.legible.set(1.0);
                let area = Rect { x: 8.0, y: 2.0, w: 40.0, h: 40.0 };
                let px = painted(&mut r, (56.0, 44.0), |r| {
                    let all = d2d_rect(Rect { x: 0.0, y: 0.0, w: 56.0, h: 44.0 });
                    r.set_color(backdrop, 1.0);
                    let target = r.target.as_ref().unwrap();
                    unsafe { target.rt.FillRectangle(&all, &target.brush) };
                    r.set_color(0x17120F, HALO_FILL);
                    let target = r.target.as_ref().unwrap();
                    unsafe { target.rt.FillRectangle(&all, &target.brush) };
                    r.paint_robot_at(area, RobotFrame { expr, pose: Pose::default() }, 1.0);
                });
                let png = crate::screenshot::win::encode_png(px.w as u32, px.h as u32, &px.bgra).expect("a PNG");
                std::fs::write(dir.join(format!("{:?}-{expr:?}-{name}.png", look.mascot).to_lowercase()), png).unwrap();
            }
        }
    }

    #[test]
    fn see_through_mascot_has_no_box() {
        for (look, expr) in halo_cases() {
            assert_no_box(look, expr, 1.0, None);
        }
    }

    #[test]
    fn see_through_mascot_gets_an_edge() {
        for (look, expr) in halo_cases() {
            assert_edge(look, expr, 1.0, None);
        }
    }

    #[test]
    fn edge_fades_with_the_opacity() {
        for (look, expr) in halo_cases() {
            // Half the strength, about half the edge (none at all at 0, as
            // `halo_shot`'s bare shots show).
            let (full, half) = (assert_edge(look, expr, 1.0, None), assert_edge(look, expr, 0.5, None));
            assert!(half < full * 0.75, "{:?} {expr:?}: {half} vs {full}", look.mascot);
        }
    }

    #[test]
    fn gradient_light_coat_gets_an_edge_not_a_box() {
        use crate::theme::{CorgiColor, Mascot};
        let look = CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Krem, ..CatLook::default() };
        assert!(notch_colour::needs_halo(look.head_rgb(), look.head_rgb(), look.rim().is_some()));
        assert_no_box(look, Expr::Idle, 0.0, Some(look.head_rgb()));
        assert_edge(look, Expr::Idle, 0.0, Some(look.head_rgb()));
    }

    #[test]
    fn a_pale_corgi_gets_a_dark_edge_on_light_glass_only() {
        use crate::theme::{CorgiColor, Mascot};
        let look = CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Krem, ..CatLook::default() };
        let behind = mix(0xFFFFFF, glass::FROST_RGB, 0.25);
        let darkest = |glass| head_row(look, glass, 0xFFFFFF).into_iter().min().unwrap();
        let edged = darkest(Some((behind, glass::Polarity::Frost)));
        let bare = darkest(None);
        assert!(edged < 0x98, "an ink edge darker than the glass: {edged:02X}");
        assert!(bare > 0xB8, "no edge off glass: {bare:02X}");
    }

    #[test]
    fn a_dark_coat_gets_a_cream_edge_on_smoke() {
        // The darkest coat that takes the glass edge: the Black cat draws its
        // own rim instead, and no corgi is black. Jeruk is under 3:1 on a
        // mid-grey smoke, where cream reads.
        use crate::theme::{CorgiColor, Mascot};
        let look = CatLook { mascot: Mascot::Corgi, corgi: CorgiColor::Jeruk, ..CatLook::default() };
        let behind = 0x606060;
        assert!(notch_colour::needs_glass_edge(look.head_rgb(), behind));
        let edged = head_row(look, Some((behind, glass::Polarity::Smoke)), behind);
        let bare = head_row(look, None, behind);
        // Somewhere left of the head the edge lifts the smoke toward cream.
        let lift = edged.iter().zip(&bare).map(|(&e, &b)| e as i32 - b as i32).max().unwrap();
        assert!(lift > 0x30, "a light edge round the coat: {lift} over {edged:02X?} vs {bare:02X?}");
    }

    /// Draws `shot` until the 3D shapes it asks for are ready; `None` without
    /// a graphics card.
    fn once_ready<T>(mut shot: impl FnMut() -> T) -> Option<T> {
        use crate::ui::mascot3d::{Status, status};
        let start = std::time::Instant::now();
        loop {
            shot();
            match status() {
                Status::Ready => return Some(shot()),
                Status::Unsupported => {
                    eprintln!("skipped: no hardware GPU");
                    return None;
                }
                _ => assert!(start.elapsed().as_secs() < 60, "the shapes never came"),
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn a_3d_coat_gets_the_glass_edge_its_own_colour_needs() {
        use crate::theme::MascotLook;
        // On white frost the flat terracotta reads (3.3:1) and goes without;
        // both 3D ones are paler and do not.
        let behind = mix(0xFFFFFF, glass::FROST_RGB, 0.25);
        assert!(!notch_colour::needs_glass_edge(CatLook::default().head_rgb(), behind));
        for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
            let look = CatLook { style, ..CatLook::default() };
            let row = |glass| head_row(look, glass, behind);
            let Some(edged) = once_ready(|| row(Some((behind, glass::Polarity::Frost)))) else { return };
            let drop = edged.iter().zip(&row(None)).map(|(&e, &b)| b as i32 - e as i32).max().unwrap();
            assert!(drop > 0x10, "{style:?}: a dark edge round the coat: {drop}");
        }
    }

    #[test]
    fn a_3d_black_cat_has_no_rim_to_save_it_on_gradasi() {
        // The flat one draws its own rim; in 3D it has none.
        use crate::theme::{CatColor, MascotLook};
        let look = CatLook { color: CatColor::Black, style: MascotLook::LampuTidur, ..CatLook::default() };
        let bottom = 0x5A5068;
        let Some(edged) = once_ready(|| halo_shot(look, Expr::Idle, 0.0, Some(bottom))) else { return };
        assert!(gap(&edged, &halo_shot(look, Expr::Idle, 0.0, None)).0 > 0x30, "a dark edge round the coat");
    }

    #[test]
    fn glass_text_has_no_shadow() {
        let s = shape_for(Style::Notch, ShapeKind::Idle);
        let clock = |glass: Option<GlassFrame>, legibility: f32| {
            let mut r = renderer();
            r.set_backdrop(Some(Arc::new(flat_backdrop(0x808080, 4, 1))));
            with_frame_tweaked(None, Some("12:34".into()), None, 1.0, |f| {
                f.glass = glass;
                f.legibility = legibility;
            }, |frame| {
                r.palette = frame.palette;
                let dip = (s.x + s.w + 4.0, s.y + s.h + 4.0);
                painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
            })
        };
        // The shadow shows off glass (so the check below can see one)...
        assert!(gap(&clock(None, 0.0), &clock(None, 1.0)).0 > 8);
        // ...and none on glass, whatever the frame asks.
        let g = Some(on_glass(1.0, 0.3));
        assert_eq!(gap(&clock(g, 0.0), &clock(g, 1.0)), (0, 0));
    }

    /// The idle island with its clock on glass over mid grey, as the DIB
    /// holds it after `paint_to_surface`: `glass`, crossfaded from `fade`.
    fn fade_painted(glass: GlassFrame, fade: Option<(GlassFrame, f32)>) -> (Px, Plan) {
        fade_painted_via(glass, fade, false)
    }

    /// `fade_painted`, but with `direct` the crossfade goes through
    /// `paint_fade` and its blend whatever its `t` (`paint_to_surface`
    /// paints a fade at 1 as the new glass alone).
    fn fade_painted_via(glass: GlassFrame, fade: Option<(GlassFrame, f32)>, direct: bool) -> (Px, Plan) {
        let s = shape_for(Style::Notch, ShapeKind::Idle);
        let mut r = renderer();
        r.set_backdrop(Some(Arc::new(flat_backdrop(0x808080, 4, 1))));
        let size = SIZE { cx: (s.x + s.w + 4.0).ceil() as i32, cy: (s.y + s.h + 4.0).ceil() as i32 };
        r.ensure_surface(size).unwrap();
        with_frame_tweaked(None, Some("12:34".into()), None, 1.0, |f| {
            f.glass = Some(glass);
            f.glass_fade = fade;
        }, |frame| {
            r.palette = frame.palette;
            let plan = match frame.glass_fade.filter(|_| direct) {
                Some((old, t)) => r.paint_fade(Style::Notch, s, frame, 1.0, old, t, Plan::Full).unwrap(),
                None => r.paint_to_surface(Style::Notch, s, frame, 1.0, Plan::Full).unwrap(),
            };
            let surface = r.surface.as_ref().unwrap();
            let (w, h) = (size.cx as usize, size.cy as usize);
            // SAFETY: the DIB holds `w * h` BGRA pixels while `surface` lives.
            let bgra = unsafe { std::slice::from_raw_parts(surface.bits as *const u8, w * h * 4) }.to_vec();
            (Px { w, h, bgra }, plan)
        })
    }

    #[test]
    fn a_polarity_fade_blends_the_old_glass_into_the_new() {
        let (old, new) = (on_smoke(1.0, 0.5), on_glass(1.0, 0.3));
        let (old_px, _) = fade_painted(old, None);
        let (new_px, _) = fade_painted(new, None);
        // The two ends are each frame alone.
        assert_eq!(gap(&fade_painted(new, Some((old, 0.0))).0, &old_px), (0, 0));
        assert!(gap(&fade_painted(new, Some((old, 1.0))).0, &new_px).0 <= 1);
        // The blend itself at its ends: all old at 0, all new at 1.
        assert_eq!(gap(&fade_painted_via(new, Some((old, 0.0)), true).0, &old_px), (0, 0));
        assert_eq!(gap(&fade_painted_via(new, Some((old, 1.0)), true).0, &new_px), (0, 0));
        // Half way every byte lies between the two, and on the ink (the
        // pixel they differ most on) and the tint (the island's middle,
        // left of the clock) strictly so.
        let (mid, _) = fade_painted(new, Some((old, 0.5)));
        for ((&a, &b), &m) in old_px.bgra.iter().zip(&new_px.bgra).zip(&mid.bgra) {
            assert!(m >= a.min(b).saturating_sub(1) && m <= a.max(b).saturating_add(1), "{m} not within {a}..{b}");
        }
        let byte_gap = |i: usize| old_px.bgra[i].abs_diff(new_px.bgra[i]);
        let ink = (0..old_px.bgra.len()).max_by_key(|&i| byte_gap(i)).unwrap();
        let s = shape_for(Style::Notch, ShapeKind::Idle);
        let tint = ((s.y + s.h / 2.0) as usize * old_px.w + (s.x + 6.0) as usize) * 4 + 1;
        for (what, i) in [("ink", ink), ("tint", tint)] {
            let (a, b, m) = (old_px.bgra[i], new_px.bgra[i], mid.bgra[i]);
            assert!(byte_gap(i) > 20, "{what}: the two frames differ there ({a} vs {b})");
            assert!(m > a.min(b) && m < a.max(b), "{what}: {m} strictly within {a}..{b}");
        }
    }

    #[test]
    fn a_closed_fade_frame_is_drawn_in_its_rect() {
        let s = shape_for(Style::Notch, ShapeKind::Idle);
        let r = renderer();
        let sign = |fade: Option<(GlassFrame, f32)>| {
            with_frame_tweaked(None, None, None, 1.0, |f| {
                f.glass = Some(on_glass(1.0, 0.3));
                f.glass_fade = fade;
            }, |frame| r.signature(SIZE { cx: 640, cy: 200 }, POINT { x: 0, y: 0 }, Style::Notch, s, frame, 1.0))
        };
        let rest = sign(None);
        let Plan::Dirty(rect) = dirty::plan(Some(&rest), &rest.clone()) else {
            panic!("a closed frame at rest is drawn in its rect");
        };
        // A fade paints the same island twice, so it keeps to the same rect,
        // and so does the frame after it.
        let fading = sign(Some((on_smoke(1.0, 0.5), 0.4)));
        assert_eq!(dirty::plan(Some(&rest), &fading), Plan::Dirty(rect));
        assert_eq!(dirty::plan(Some(&fading), &fading.clone()), Plan::Dirty(rect));
        assert_eq!(dirty::plan(Some(&fading), &rest), Plan::Dirty(rect));
    }

    #[test]
    fn a_dirty_fade_blends_only_its_rect_and_keeps_the_rest() {
        let s = shape_for(Style::Notch, ShapeKind::Idle);
        let (old, new) = (on_smoke(1.0, 0.5), on_glass(1.0, 0.3));
        let mut r = renderer();
        r.set_backdrop(Some(Arc::new(flat_backdrop(0x808080, 4, 1))));
        let size = SIZE { cx: (s.x + s.w + 40.0).ceil() as i32, cy: (s.y + s.h + 20.0).ceil() as i32 };
        r.ensure_surface(size).unwrap();
        let (w, h) = (size.cx as usize, size.cy as usize);
        let dib = |r: &Renderer| {
            let surface = r.surface.as_ref().unwrap();
            // SAFETY: the DIB holds `w * h` BGRA pixels while `surface` lives.
            unsafe { std::slice::from_raw_parts(surface.bits as *const u8, w * h * 4) }.to_vec()
        };
        let paint = |r: &mut Renderer, fade: Option<(GlassFrame, f32)>, plan: Plan| {
            with_frame_tweaked(None, Some("12:34".into()), None, 1.0, |f| {
                f.glass = Some(new);
                f.glass_fade = fade;
            }, |frame| {
                r.palette = frame.palette;
                r.paint_to_surface(Style::Notch, s, frame, 1.0, plan).unwrap()
            })
        };
        // The whole surface once with the new glass, then a fade frame in a
        // rect that holds the island but not the right-hand strip.
        paint(&mut r, None, Plan::Full);
        let before = dib(&r);
        let rect = dirty::RectI { left: 0, top: 0, right: (s.x + s.w + 2.0).ceil() as i32, bottom: h as i32 };
        assert!((rect.right as usize) < w);
        let plan = paint(&mut r, Some((old, 0.5)), Plan::Dirty(rect));
        assert_eq!(plan, Plan::Dirty(rect));
        let mid = dib(&r);
        let outside = |px: &[u8]| -> Vec<u8> {
            px.chunks_exact(w * 4).flat_map(|row| row[rect.right as usize * 4..].to_vec()).collect()
        };
        assert_eq!(outside(&mid), outside(&before), "outside the rect nothing moves");
        assert_ne!(mid, before, "inside it the old glass shows half way");
        // At its end the fade leaves exactly the new frame.
        paint(&mut r, Some((old, 1.0)), Plan::Dirty(rect));
        assert_eq!(gap(&Px { w, h, bgra: dib(&r) }, &Px { w, h, bgra: before }), (0, 0));
    }

    #[test]
    fn identity_digit_effects_mean_the_plain_clock_path() {
        assert!(!per_character_wanted(&[DigitFx::IDENTITY; 5]));
        let mut fx = [DigitFx::IDENTITY; 5];
        fx[0].dy = 3.0;
        assert!(per_character_wanted(&fx));
        // Each field alone wakes the per-character path.
        let wakes = |f: fn(&mut DigitFx)| {
            let mut fx = [DigitFx::IDENTITY; 5];
            f(&mut fx[4]);
            per_character_wanted(&fx)
        };
        assert!(wakes(|d| d.dx = 1.0));
        assert!(wakes(|d| d.rot_deg = 1.0));
        assert!(wakes(|d| d.scale = 1.1));
        assert!(wakes(|d| d.alpha = 0.5));
        assert!(wakes(|d| d.scale_x = 0.8));
        assert!(wakes(|d| d.ch = Some('2')));
    }

    /// The pixels of a target `dip` big (premultiplied BGRA, rows packed).
    struct Px {
        w: usize,
        h: usize,
        bgra: Vec<u8>,
    }

    impl Px {
        fn alpha(&self, x: usize, y: usize) -> f32 {
            f32::from(self.bgra[(y * self.w + x) * 4 + 3])
        }

        /// The alpha-weighted centre of the ink, in px, and its total weight.
        fn centre(&self) -> ((f32, f32), f32) {
            let (mut sx, mut sy, mut sum) = (0.0, 0.0, 0.0);
            for y in 0..self.h {
                for x in 0..self.w {
                    let a = self.alpha(x, y);
                    (sx, sy, sum) = (sx + a * (x as f32 + 0.5), sy + a * (y as f32 + 0.5), sum + a);
                }
            }
            ((sx / sum, sy / sum), sum)
        }

        /// The ink's width in px: its first to its last column with any alpha.
        fn ink_width(&self) -> usize {
            let col = |x: usize| (0..self.h).any(|y| self.alpha(x, y) > 8.0);
            let first = (0..self.w).find(|&x| col(x)).unwrap_or(0);
            let last = (0..self.w).rev().find(|&x| col(x)).unwrap_or(0);
            last + 1 - first
        }
    }

    /// How far apart two renderings are: the largest gap in any channel of
    /// any pixel, and how many pixels have a channel more than `LOUD` apart.
    const LOUD: u8 = 40;
    /// Two renderings of the same clock agree to this many levels (of 255) in
    /// every channel of every pixel. They measure 0 here; the 2 only keeps a
    /// rasteriser's rounding from failing the test, and is far under what the
    /// smallest drift tried (a quarter pixel) gives.
    const IDENTICAL_WITHIN: u8 = 2;
    fn gap(a: &Px, b: &Px) -> (u8, usize) {
        assert_eq!((a.w, a.h), (b.w, b.h));
        let (mut worst, mut loud) = (0, 0);
        for (p, q) in a.bgra.chunks(4).zip(b.bgra.chunks(4)) {
            let d = p.iter().zip(q).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
            worst = worst.max(d);
            loud += usize::from(d > LOUD);
        }
        (worst, loud)
    }

    /// What `draw` paints on a fresh, transparent target of `dip` (logical
    /// px) at the renderer's scale.
    fn painted(r: &mut Renderer, dip: (f32, f32), draw: impl FnOnce(&mut Renderer)) -> Px {
        let size = SIZE {
            cx: (dip.0 * r.scale).ceil() as i32,
            cy: (dip.1 * r.scale).ceil() as i32,
        };
        r.ensure_target(size).unwrap();
        let rt = r.target.as_ref().unwrap().rt.clone();
        unsafe {
            rt.SetDpi(96.0 * r.scale, 96.0 * r.scale);
            rt.BeginDraw();
            rt.Clear(Some(&color(0, 0.0)));
        }
        draw(r);
        unsafe { rt.EndDraw(None, None) }.unwrap();
        let (w, h) = (size.cx as usize, size.cy as usize);
        let area = WICRect { X: 0, Y: 0, Width: size.cx, Height: size.cy };
        let lock = unsafe { r.target.as_ref().unwrap().bitmap.Lock(&area, WICBitmapLockRead.0 as u32) }.unwrap();
        let stride = unsafe { lock.GetStride() }.unwrap() as usize;
        let (mut len, mut data) = (0u32, std::ptr::null_mut());
        unsafe { lock.GetDataPointer(&mut len, &mut data) }.unwrap();
        let rows = unsafe { std::slice::from_raw_parts(data as *const u8, len as usize) };
        let bgra = (0..h).flat_map(|y| rows[y * stride..y * stride + w * 4].iter().copied()).collect();
        Px { w, h, bgra }
    }

    const CLOCK_BOX: (f32, f32) = (80.0, 40.0);
    const TIMES: [&str; 3] = ["14:32", "00:00", "08:51"];

    fn clock_area(w: f32) -> Rect {
        Rect { x: 8.0, y: 2.0, w, h: 36.0 }
    }

    /// The one run the resting clock is, and the same time one character at a
    /// time with `fx`.
    fn plain_and_split(r: &mut Renderer, time: &str, area: Rect, fx: [DigitFx; 5]) -> (Px, Px) {
        let plain = painted(r, CLOCK_BOX, |r| r.text(time, &r.fonts.clock, area, 1.0));
        let split = painted(r, CLOCK_BOX, |r| r.clock_per_character(time, area, 1.0, &fx));
        (plain, split)
    }

    #[test]
    fn the_clock_drawn_per_character_is_the_plain_clock_to_the_pixel() {
        // The risk of the per-character path is a jump the moment it takes
        // over: if the digits' places differ from the layout's own tracking
        // and kerning, they hop. Tracked text, a narrow box and a wide one (the
        // clock is centred in it), both typefaces and the scales a display
        // has. A digit off by a pixel, or by less, cannot pass: see the drift
        // checks below, which also fix the tolerance.
        let mut r = renderer();
        for ui in [UiFont::Sans, UiFont::Mono] {
            r.set_ui_font(ui).unwrap();
            for scale in [1.0, 1.25, 1.5, 2.0] {
                r.scale = scale;
                for time in TIMES {
                    for w in [44.0, 61.0] {
                        let case = format!("{ui:?} x{scale} {time} in {w}");
                        let area = clock_area(w);
                        let (plain, split) = plain_and_split(&mut r, time, area, [DigitFx::IDENTITY; 5]);
                        assert!(plain.centre().1 > 500.0, "{case}: the plain clock drew nothing");
                        let (worst, loud) = gap(&plain, &split);
                        assert!(
                            worst <= IDENTICAL_WITHIN && loud == 0,
                            "{case}: the two renderings differ by {worst} (loud pixels {loud})"
                        );
                        // Every digit a quarter pixel off, and a whole pixel off,
                        // is plainly not the same: far above the 2 levels
                        // allowed, with over fifty loud pixels (a quarter pixel
                        // measures 100 and more, a whole one 200 and more).
                        for px in [0.25, 1.0] {
                            let drift = DigitFx { dx: px / scale, ..DigitFx::IDENTITY };
                            let (_, drifted) = plain_and_split(&mut r, time, area, [drift; 5]);
                            let (worst, loud) = gap(&plain, &drifted);
                            assert!(
                                worst > 64 && loud > 50,
                                "{case}: digits {px} px off still pass ({worst}, loud {loud})"
                            );
                        }
                        // And one digit alone, half a pixel off, whichever it is.
                        for i in 0..5 {
                            let mut fx = [DigitFx::IDENTITY; 5];
                            fx[i].dx = 0.5 / scale;
                            let (_, one) = plain_and_split(&mut r, time, area, fx);
                            let (worst, loud) = gap(&plain, &one);
                            assert!(
                                worst > 64 && loud > 4,
                                "{case}: digit {i} half a pixel off still passes ({worst}, loud {loud})"
                            );
                        }
                    }
                }
            }
        }
    }

    /// The clock `time` drawn as `paint_clock` draws it on a target big
    /// enough for the island of `s`.
    fn island_clock(
        r: &mut Renderer,
        style: Style,
        s: ShapeRect,
        play: Option<&PlayFrame>,
        area: Rect,
    ) -> Px {
        painted(r, (s.x + s.w + 24.0, s.y + s.h + 24.0), |r| {
            r.paint_clock(style, s, play, "14:32", area, 1.0)
        })
    }

    /// `fx` on character `i` alone, the rest drawn at alpha 0.
    fn only(r: &mut Renderer, i: usize, fx: DigitFx) -> Px {
        let mut all = [DigitFx { alpha: 0.0, ..DigitFx::IDENTITY }; 5];
        all[i] = fx;
        painted(r, CLOCK_BOX, |r| {
            r.clock_per_character("14:32", clock_area(44.0), 1.0, &all)
        })
    }

    #[test]
    fn each_digits_effect_lands_on_that_digit_alone() {
        // The five characters drawn one at a time (the others invisible) add
        // up to the whole clock, so every one sits at its own place and
        // takes the effect of its own index.
        let mut r = renderer();
        let area = clock_area(44.0);
        let whole = painted(&mut r, CLOCK_BOX, |r| r.text("14:32", &r.fonts.clock, area, 1.0));
        let parts: Vec<Px> = (0..5).map(|i| only(&mut r, i, DigitFx::IDENTITY)).collect();
        let mut sum = Px { w: whole.w, h: whole.h, bgra: vec![0; whole.bgra.len()] };
        for part in &parts {
            assert!(part.centre().1 > 100.0, "a character drew nothing");
            for (t, p) in sum.bgra.iter_mut().zip(&part.bgra) {
                *t = t.saturating_add(*p);
            }
        }
        let (worst, loud) = gap(&whole, &sum);
        assert!(
            worst <= IDENTICAL_WITHIN + 1 && loud == 0,
            "the five parts are not the whole: {worst}, loud {loud}"
        );
        // And they are five different places, left to right.
        let xs: Vec<f32> = parts.iter().map(|p| p.centre().0.0).collect();
        assert!(xs.windows(2).all(|w| w[1] > w[0] + 3.0), "not left to right: {xs:?}");
    }

    #[test]
    fn a_digit_moves_turns_and_scales_about_its_own_centre() {
        let mut r = renderer();
        // The colon is left out of the turn and the scale: its ink sits well off
        // its cell's centre (the line's middle), so it legitimately travels.
        for i in [0, 1, 3, 4] {
            let case = format!("character {i}");
            let rest = only(&mut r, i, DigitFx::IDENTITY);
            let ((x0, y0), ink0) = rest.centre();
            let moved = only(&mut r, i, DigitFx { dx: 3.0, dy: -2.0, ..DigitFx::IDENTITY });
            let ((x, y), ink) = moved.centre();
            assert!(
                (x - x0 - 3.0).abs() < 0.15 && (y - y0 + 2.0).abs() < 0.15,
                "{case}: moved to ({x}, {y}) from ({x0}, {y0})"
            );
            assert!((ink - ink0).abs() < ink0 * 0.02, "{case}: moving changed the ink");
            // About its own centre the ink stays put (a glyph's ink is off its
            // cell's centre by a pixel at most); about the origin it would
            // fly off by tens.
            let turned = only(&mut r, i, DigitFx { rot_deg: 25.0, ..DigitFx::IDENTITY });
            let ((x, y), _) = turned.centre();
            assert!(
                (x - x0).abs() < 1.0 && (y - y0).abs() < 1.0,
                "{case}: turned about a point far from itself: ({x}, {y}) from ({x0}, {y0})"
            );
            let big = only(&mut r, i, DigitFx { scale: 2.0, ..DigitFx::IDENTITY });
            let ((x, y), _) = big.centre();
            assert!(
                (x - x0).abs() < 2.0 && (y - y0).abs() < 2.0,
                "{case}: scaled about a point far from itself: ({x}, {y}) from ({x0}, {y0})"
            );
            assert!(
                big.ink_width() as f32 > rest.ink_width() as f32 * 1.5,
                "{case}: not scaled up ({} px from {})",
                big.ink_width(),
                rest.ink_width()
            );
            let faint = only(&mut r, i, DigitFx { alpha: 0.5, ..DigitFx::IDENTITY });
            assert!((faint.centre().1 / ink0 - 0.5).abs() < 0.03, "{case}: not half as strong");
        }
    }

    #[test]
    fn a_clock_character_part_is_drawn_in_the_clocks_own_cell() {
        // A story's clock character (the pillow over the cat) sits where the
        // clock draws that character, under the same effect: no hop when it
        // takes over from the clock or hands back.
        let mut r = renderer();
        let placing = Placing { clock: Some((clock_area(44.0), "14:32")), pose: None, signs: false };
        for fx in [
            DigitFx::IDENTITY,
            DigitFx { ch: Some('5'), ..DigitFx::IDENTITY },
            DigitFx { dx: 3.0, dy: -2.0, rot_deg: 12.0, scale: 1.3, scale_x: 0.8, ..DigitFx::IDENTITY },
        ] {
            let part = Draw::ClockChar { index: 4, fx, near: (0.0, 0.0) };
            let drawn = painted(&mut r, CLOCK_BOX, |r| r.paint_draw(&part, 1.0, 1.0, &placing));
            let clock = only(&mut r, 4, fx);
            let ((x, y), ink) = drawn.centre();
            let ((x0, y0), ink0) = clock.centre();
            // The outline shifts the weighted centre by under half a pixel
            // (see `a_digit_prop_lands_where_the_clock_would_move_that_digit`).
            assert!((x - x0).abs() < 0.6 && (y - y0).abs() < 0.6, "{fx:?}: at ({x}, {y}), the clock's at ({x0}, {y0})");
            // Its outline in the island's colour adds ink round it.
            assert!(ink > ink0 * 1.2, "{fx:?}: no outline ({ink} from {ink0})");
        }
    }

    #[test]
    fn a_digit_squashed_keeps_its_centre_and_height() {
        let mut r = renderer();
        for i in [0, 1, 3, 4] {
            let rest = only(&mut r, i, DigitFx::IDENTITY);
            let ((x0, y0), _) = rest.centre();
            let squashed = only(&mut r, i, DigitFx { scale_x: 0.5, ..DigitFx::IDENTITY });
            let ((x, y), _) = squashed.centre();
            assert!((x - x0).abs() < 1.0 && (y - y0).abs() < 0.3, "character {i}: ({x}, {y}) from ({x0}, {y0})");
            let (w0, w) = (rest.ink_width() as f32, squashed.ink_width() as f32);
            assert!(w < w0 * 0.7 && w > w0 * 0.3, "character {i}: {w} px wide from {w0}");
            // As tall as before: the squash is the width alone.
            let tall = |p: &Px| (0..p.h).filter(|&y| (0..p.w).any(|x| p.alpha(x, y) > 8.0)).count();
            assert!(tall(&squashed).abs_diff(tall(&rest)) <= 1, "character {i}: {} rows from {}", tall(&squashed), tall(&rest));
        }
    }

    #[test]
    fn a_digit_drawn_as_another_character_is_that_character_in_its_cell() {
        // The minute swapped in place: a character drawn as another is the
        // clock showing that other one, to the pixel, in both typefaces and
        // at the scales a display has; its own character is plainly not.
        let mut r = renderer();
        let area = clock_area(44.0);
        for ui in [UiFont::Sans, UiFont::Mono] {
            r.set_ui_font(ui).unwrap();
            for scale in [1.0, 1.25, 1.5, 2.0] {
                r.scale = scale;
                for (time, i, ch, shown) in [("14:01", 4, '2', "14:02"), ("08:59", 3, '0', "08:09"), ("23:48", 0, '1', "13:48")] {
                    let case = format!("{ui:?} x{scale} {time} [{i}] as {ch}");
                    let mut fx = [DigitFx::IDENTITY; 5];
                    fx[i].ch = Some(ch);
                    let swapped = painted(&mut r, CLOCK_BOX, |r| r.clock_per_character(time, area, 1.0, &fx));
                    let other = painted(&mut r, CLOCK_BOX, |r| r.text(shown, &r.fonts.clock, area, 1.0));
                    let (worst, loud) = gap(&other, &swapped);
                    assert!(worst <= IDENTICAL_WITHIN && loud == 0, "{case}: differs from {shown} by {worst} (loud {loud})");
                    let own = painted(&mut r, CLOCK_BOX, |r| r.text(time, &r.fonts.clock, area, 1.0));
                    let (worst, loud) = gap(&own, &swapped);
                    assert!(worst > 64 && loud > 4, "{case}: still {time} ({worst}, loud {loud})");
                }
            }
        }
    }

    fn at_rest() -> PlayFrame {
        play_frame(1.0)
    }

    /// A part of `layer` filling the whole window in `GREEN`.
    fn flood(layer: Layer) -> Part {
        use crate::ui::robot::Seg::{Close, Line, Move};
        let (w, h) = (crate::ui::geometry::WINDOW_W + 10.0, crate::ui::geometry::WINDOW_H + 10.0);
        Part {
            layer,
            draw: Draw::Fill {
                path: vec![Move(-10.0, -10.0), Line(w, -10.0), Line(w, h), Line(-10.0, h), Close],
                rgb: GREEN,
            },
            alpha: 1.0,
        }
    }

    const GREEN: u32 = 0x00FF00;

    /// Where a point of the window sits against a played island, a dip and a
    /// half clear of its antialiased edge either way.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Side {
        In,
        Out,
        Edge,
    }

    /// One layer case over the real `paint_island`, for both styles and a
    /// solid and a see-through fill, on a dented island: `check` gets the
    /// window with `parts` and without, each sampled point of the window (its
    /// pixel and its dip) and where it sits.
    fn layer_case(parts: Vec<Part>, check: impl Fn(&str, &Px, &Px, (usize, usize), (f32, f32), Side)) {
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            for fill in [1.0, 0.42] {
                let s = shape(style, 190.0, 34.0);
                let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 30.0);
                let play = |parts: Vec<Part>| PlayFrame { deform: dented(), parts, ..play_frame(1.0) };
                let draw = |r: &mut Renderer, parts: Vec<Part>| {
                    with_frame_all(Some(play(parts)), None, None, fill, |frame| {
                        painted(r, dip, |r| r.paint_island(style, s, frame).unwrap())
                    })
                };
                let with = draw(&mut r, parts.clone());
                let without = draw(&mut r, Vec::new());
                let island = r.island_geometry(style, s, Some(&dented())).unwrap();
                let k = r.scale;
                let case = format!("{style:?} fill {fill}");
                let around = [(0.0, 0.0), (-1.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)];
                let mut y = 1.0;
                while y < dip.1 - 1.0 {
                    let mut x = 1.0;
                    while x < dip.0 - 1.0 {
                        let inside = around.iter().filter(|(dx, dy)| contains(&island, x + dx, y + dy)).count();
                        let side = match inside {
                            5 => Side::In,
                            0 => Side::Out,
                            _ => Side::Edge,
                        };
                        let px = (((x * k) as usize).min(with.w - 1), ((y * k) as usize).min(with.h - 1));
                        check(&case, &with, &without, px, (x, y), side);
                        x += 2.5;
                    }
                    y += 2.5;
                }
            }
        }
    }

    fn pixel(p: &Px, (x, y): (usize, usize)) -> [u8; 4] {
        let i = (y * p.w + x) * 4;
        [p.bgra[i], p.bgra[i + 1], p.bgra[i + 2], p.bgra[i + 3]]
    }

    /// The part's full green, opaque.
    fn green(p: [u8; 4]) -> bool {
        p[0] < 6 && p[1] > 249 && p[2] < 6 && p[3] > 249
    }

    /// The same pixel in both renderings, give or take a rasteriser's rounding.
    fn same(a: [u8; 4], b: [u8; 4]) -> bool {
        a.iter().zip(b).all(|(p, q)| p.abs_diff(q) <= IDENTICAL_WITHIN)
    }

    #[test]
    fn a_back_part_never_shows_inside_the_island() {
        // Behind the island is cut away, never covered: with a see-through
        // fill nothing of it may show through.
        layer_case(vec![flood(Layer::Back)], |case, with, without, px, at, side| match side {
            Side::In => assert!(same(pixel(with, px), pixel(without, px)), "{case} {at:?}: {:?} shows inside", pixel(with, px)),
            Side::Out => assert!(green(pixel(with, px)), "{case} {at:?}: {:?} outside", pixel(with, px)),
            Side::Edge => {}
        });
    }

    #[test]
    fn a_dark_part_never_shows_outside_the_island() {
        layer_case(vec![flood(Layer::Dark)], |case, with, without, px, at, side| match side {
            Side::In => assert!(green(pixel(with, px)), "{case} {at:?}: {:?} inside", pixel(with, px)),
            Side::Out => assert!(same(pixel(with, px), pixel(without, px)), "{case} {at:?}: {:?} shows outside", pixel(with, px)),
            Side::Edge => {}
        });
    }

    #[test]
    fn a_wrap_part_is_cut_to_its_rect_and_the_island() {
        // The left half of the window, from far above to far below.
        let mid = crate::ui::geometry::WINDOW_W / 2.0;
        let cut = Rect { x: -10.0, y: -10.0, w: mid + 10.0, h: 400.0 };
        layer_case(vec![flood(Layer::Wrap(Some(cut)))], |case, with, without, px, at, side| {
            let (p, q) = (pixel(with, px), pixel(without, px));
            match side {
                Side::In if at.0 < mid - 1.5 => assert!(green(p), "{case} {at:?}: {p:?} inside the rect"),
                Side::In if at.0 > mid + 1.5 => assert!(same(p, q), "{case} {at:?}: {p:?} shows past the rect"),
                Side::Out => assert!(same(p, q), "{case} {at:?}: {p:?} shows outside the island"),
                _ => {}
            }
        });
        // Without a rect it is the island alone.
        layer_case(vec![flood(Layer::Wrap(None))], |case, with, without, px, at, side| match side {
            Side::In => assert!(green(pixel(with, px)), "{case} {at:?}: {:?} inside", pixel(with, px)),
            Side::Out => assert!(same(pixel(with, px), pixel(without, px)), "{case} {at:?}: {:?} shows outside", pixel(with, px)),
            Side::Edge => {}
        });
    }

    #[test]
    fn a_front_part_shows_everywhere() {
        layer_case(vec![flood(Layer::Front)], |case, with, _, px, at, _| {
            assert!(green(pixel(with, px)), "{case} {at:?}: {:?}", pixel(with, px));
        });
    }

    #[test]
    fn an_inside_part_shows_inside_and_outside_the_island() {
        // Unclipped: a limb that hangs out of the island's dark reads below it.
        layer_case(vec![flood(Layer::Inside)], |case, with, _, px, at, _| {
            assert!(green(pixel(with, px)), "{case} {at:?}: {:?}", pixel(with, px));
        });
    }

    #[test]
    fn a_fill_fills_where_its_figures_overlap() {
        // The mockup's SVG fills are nonzero: two overlapping figures of one
        // path, drawn the same way round, leave no hole where they cross.
        use crate::ui::robot::Seg::{Close, Line, Move};
        let rect = |x: f32, y: f32| [Move(x, y), Line(x + 20.0, y), Line(x + 20.0, y + 10.0), Line(x, y + 10.0), Close];
        let mut r = renderer();
        let s = shape(Style::Pill, 190.0, 34.0);
        let below = s.y + s.h + 20.0;
        let path: Vec<_> = rect(100.0, below).into_iter().chain(rect(110.0, below)).collect();
        let part = Part { layer: Layer::Front, draw: Draw::Fill { path, rgb: GREEN }, alpha: 1.0 };
        let play = PlayFrame { parts: vec![part], ..play_frame(1.0) };
        let px = with_frame_all(Some(play), None, None, 1.0, |frame| {
            painted(&mut r, (crate::ui::geometry::WINDOW_W, below + 20.0), |r| r.paint_island(Style::Pill, s, frame).unwrap())
        });
        let k = r.scale;
        let at = |x: f32| ((x * k) as usize, ((below + 5.0) * k) as usize);
        assert!(green(pixel(&px, at(105.0))), "{:?}", pixel(&px, at(105.0)));
        assert!(green(pixel(&px, at(115.0))), "a hole where they overlap: {:?}", pixel(&px, at(115.0)));
    }

    #[test]
    fn a_tint_darkens_what_is_under_it_instead_of_covering_it() {
        // The limb's shade band is translucent black: over red it leaves half
        // red, over a blue stripe a darker blue (not the body's colour).
        use crate::ui::robot::Seg::{Close, Line, Move};
        let rect = |x: f32, y: f32, w: f32| vec![Move(x, y), Line(x + w, y), Line(x + w, y + 10.0), Line(x, y + 10.0), Close];
        let mut r = renderer();
        let s = shape(Style::Pill, 190.0, 34.0);
        let below = s.y + s.h + 20.0;
        let part = |draw| Part { layer: Layer::Front, draw, alpha: 1.0 };
        let parts = vec![
            part(Draw::Fill { path: rect(100.0, below, 60.0), rgb: 0xFF0000 }),
            part(Draw::Fill { path: rect(130.0, below, 10.0), rgb: 0x0000FF }),
            part(Draw::Tint { path: rect(100.0, below, 60.0), rgb: 0x000000, alpha: 0.5 }),
        ];
        let play = PlayFrame { parts, ..play_frame(1.0) };
        let px = with_frame_all(Some(play), None, None, 1.0, |frame| {
            painted(&mut r, (crate::ui::geometry::WINDOW_W, below + 20.0), |r| r.paint_island(Style::Pill, s, frame).unwrap())
        });
        let k = r.scale;
        let at = |x: f32| pixel(&px, ((x * k) as usize, ((below + 5.0) * k) as usize));
        let red = at(110.0);
        assert!(red[2].abs_diff(128) <= 3 && red[0] < 3 && red[1] < 3, "red half dark: {red:?}");
        let blue = at(135.0);
        assert!(blue[0].abs_diff(128) <= 3 && blue[2] < 3, "blue darkened, not replaced: {blue:?}");
    }

    #[test]
    fn an_inside_part_paints_under_the_clock() {
        // The mockup paints its inside layer before the clock: where an
        // inside part and a digit overlap, the digit's ink wins.
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            for fill in [1.0, 0.42] {
                let s = shape(style, 190.0, 34.0);
                let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 10.0);
                let draw = |r: &mut Renderer, clock: bool, parts: Vec<Part>| {
                    let clock = clock.then(|| "14:32".to_owned());
                    let play = PlayFrame { parts, ..play_frame(1.0) };
                    with_frame_all(Some(play), clock, None, fill, |frame| {
                        painted(r, dip, |r| r.paint_island(style, s, frame).unwrap())
                    })
                };
                let none = draw(&mut r, false, Vec::new());
                let clock = draw(&mut r, true, Vec::new());
                let with = draw(&mut r, true, vec![flood(Layer::Inside)]);
                let case = format!("{style:?} fill {fill}");
                let diff = |i: usize| (0..4).map(|c| clock.bgra[i * 4 + c].abs_diff(none.bgra[i * 4 + c])).max().unwrap();
                let n = clock.w * clock.h;
                let most = (0..n).map(diff).max().unwrap();
                // The digits' fully inked pixels: the same whatever is under them.
                let core: Vec<usize> = (0..n).filter(|&i| diff(i) + 3 >= most).collect();
                assert!(most > 100 && core.len() >= 10, "{case}: the clock drew too little ({most}, {})", core.len());
                for i in core {
                    let at = (i % clock.w, i / clock.w);
                    assert!(same(pixel(&with, at), pixel(&clock, at)), "{case} {at:?}: {:?} over the digit's {:?}", pixel(&with, at), pixel(&clock, at));
                }
                // And the part is drawn, where no digit is: the island's left end.
                let k = r.scale;
                let left = (((s.x + 12.0) * k) as usize, ((s.y + s.h / 2.0) * k) as usize);
                assert!(green(pixel(&with, left)), "{case}: {:?}", pixel(&with, left));
                // Unclipped: it shows below the island too.
                let below = (((s.x + s.w / 2.0) * k) as usize, ((s.y + s.h + 5.0) * k) as usize);
                assert!(green(pixel(&with, below)), "{case}: clipped below the island: {:?}", pixel(&with, below));
            }
        }
    }

    #[test]
    fn a_fading_group_does_not_darken_where_its_pieces_overlap() {
        // Two overlapping opaque fills in one group at half alpha: one
        // opacity for the whole figure, so the overlap is as faint as the rest.
        use crate::ui::robot::Seg::{Close, Line, Move};
        let rect = |x: f32| Draw::Fill {
            path: vec![Move(x, 0.0), Line(x + 20.0, 0.0), Line(x + 20.0, 10.0), Line(x, 10.0), Close],
            rgb: GREEN,
        };
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            let s = shape(style, 190.0, 34.0);
            let below = s.y + s.h + 20.0;
            let group = Draw::Group {
                at: (100.0, below),
                rot_deg: 0.0,
                scale: (1.0, 1.0),
                pivot: (0.0, 0.0),
                items: vec![rect(0.0), rect(10.0)],
            };
            let play = PlayFrame { parts: vec![Part { layer: Layer::Front, draw: group, alpha: 0.5 }], ..play_frame(1.0) };
            let px = with_frame_all(Some(play), None, None, 1.0, |frame| {
                painted(&mut r, (crate::ui::geometry::WINDOW_W, below + 20.0), |r| r.paint_island(style, s, frame).unwrap())
            });
            let k = r.scale;
            let at = |x: f32| (((100.0 + x) * k) as usize, ((below + 5.0) * k) as usize);
            let (one, both) = (pixel(&px, at(5.0)), pixel(&px, at(15.0)));
            assert!((120..=135).contains(&one[3]), "{style:?}: not half: {one:?}");
            assert!(same(one, both), "{style:?}: the overlap {both:?} is darker than {one:?}");
        }
    }

    #[test]
    fn a_fading_clipped_figure_does_not_darken_where_its_pieces_overlap() {
        // The same, for a part that is a `Clipped` (a bat cut to the window,
        // the Peluk pulau's mantle): one fade layer round the clip's own.
        use crate::ui::robot::Seg::{Close, Line, Move};
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            let s = shape(style, 190.0, 34.0);
            let below = s.y + s.h + 20.0;
            let rect = |x: f32, w: f32| vec![Move(x, below), Line(x + w, below), Line(x + w, below + 10.0), Line(x, below + 10.0), Close];
            let fill = |x: f32| Draw::Fill { path: rect(x, 20.0), rgb: GREEN };
            let clipped = Draw::Clipped { clip: rect(100.0, 60.0), items: vec![fill(100.0), fill(110.0)] };
            let play = PlayFrame { parts: vec![Part { layer: Layer::Front, draw: clipped, alpha: 0.5 }], ..play_frame(1.0) };
            let px = with_frame_all(Some(play), None, None, 1.0, |frame| {
                painted(&mut r, (crate::ui::geometry::WINDOW_W, below + 20.0), |r| r.paint_island(style, s, frame).unwrap())
            });
            let k = r.scale;
            let at = |x: f32| ((x * k) as usize, ((below + 5.0) * k) as usize);
            let (one, both) = (pixel(&px, at(105.0)), pixel(&px, at(115.0)));
            assert!((120..=135).contains(&one[3]), "{style:?}: not half: {one:?}");
            assert!(same(one, both), "{style:?}: the overlap {both:?} is darker than {one:?}");
        }
    }

    #[test]
    fn a_fading_figure_loses_no_ink_to_its_layer_bounds() {
        // A fade layer is only as big as the figure's bounds. Faded to half,
        // every pixel must be halfway between the island without the figure
        // and with it at full: nothing at its edge is cut off. A turned and
        // scaled Calico cat (patches cut to its body), a fat stroke with
        // round caps, a bare clipped stroke and every mascot's head, turned
        // and stretched.
        use crate::theme::{CatAccessory, CatColor, Mascot};
        use crate::ui::mascot::CrestPose;
        use crate::ui::play::art::cat::{CatPose, Paw, Tail, cat_at};
        use crate::ui::robot::Seg::{Close, Line, Move};
        let mut r = renderer();
        let k = r.scale;
        let robot = Some(RobotFrame { expr: Expr::Idle, pose: Pose::default() });
        let s = shape(Style::Pill, 190.0, 34.0);
        let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 90.0);
        let at = (s.x + s.w + 30.0, s.y + s.h + 50.0);
        let cat_look = CatLook { mascot: Mascot::Cat, color: CatColor::Calico, accessory: CatAccessory::Bow, ..CatLook::default() };
        let pose = CatPose {
            dk: 0.0,
            rise: Some(1.0),
            head: (0.0, 0.0, 0.0),
            face: MascotShot::REST,
            paws: [Paw::default(), Paw { dx: 1.5, dy: -6.0, lift: 0.8, sq: 0.0 }],
            tail: Some(Tail::default()),
        };
        let stroke = vec![Move(0.0, 0.0), Line(30.0, 14.0)];
        let mut cases = vec![
            ("cat", cat_at(at, 25.0, 1.2, 0.9, &pose, cat_look)),
            (
                "stroke",
                Draw::Group { at, rot_deg: 30.0, scale: (1.0, 2.0), pivot: (0.0, 0.0), items: vec![Draw::Stroke { path: stroke.clone(), rgb: GREEN, width: 9.0 }] },
            ),
            (
                "clipped stroke",
                Draw::Clipped {
                    clip: vec![Move(at.0 - 5.0, at.1 - 5.0), Line(at.0 + 20.0, at.1 - 5.0), Line(at.0 + 20.0, at.1 + 30.0), Line(at.0 - 5.0, at.1 + 30.0), Close],
                    items: vec![Draw::Stroke { path: stroke.iter().map(|g| match *g { Move(x, y) => Move(x + at.0, y + at.1), Line(x, y) => Line(x + at.0, y + at.1), o => o }).collect(), rgb: GREEN, width: 40.0 }],
                },
            ),
        ];
        let shot = MascotShot {
            rot_deg: 20.0,
            sx: 1.3,
            sy: 0.8,
            crest: CrestPose { rot_deg: 10.0, scale: 1.75 },
            expr: Expr::Happy,
            ..MascotShot::REST
        };
        cases.push(("head", Draw::Head { at, shot }));
        for (name, draw) in cases {
            for &mascot in Mascot::ALL {
                r.cat.set(CatLook { mascot, ..cat_look });
                let paint = |r: &mut Renderer, alpha: Option<f32>| {
                    let parts = alpha.map(|a| Part { layer: Layer::Front, draw: draw.clone(), alpha: a }).into_iter().collect();
                    let play = PlayFrame { parts, ..play_frame(1.0) };
                    with_frame_all(Some(play), None, robot, 1.0, |frame| {
                        painted(r, dip, |r| r.paint_island(Style::Pill, s, frame).unwrap())
                    })
                };
                let (none, full, half) = (paint(&mut r, None), paint(&mut r, Some(1.0)), paint(&mut r, Some(0.5)));
                let (mut worst, mut ink) = (0, 0);
                for i in 0..none.bgra.len() {
                    let want = (none.bgra[i] as f32 + full.bgra[i] as f32) / 2.0;
                    worst = worst.max((half.bgra[i] as f32 - want).abs().ceil() as u32);
                    ink += usize::from(full.bgra[i] != none.bgra[i]);
                }
                assert!(ink > 100 * (k as usize), "{name} {mascot:?}: the figure drew nothing ({ink})");
                assert!(worst <= 3, "{name} {mascot:?}: faded ink off by {worst} from half of the full figure's");
            }
        }
    }

    #[test]
    fn a_clip_whose_box_holds_the_ink_changes_no_pixel() {
        // A `Clipped` layer is only its clip's box big: with a clip that
        // holds a turned fat stroke, the part is the stroke alone, pixel
        // for pixel.
        use crate::ui::robot::Seg::{Close, Line, Move};
        let mut r = renderer();
        let s = shape(Style::Pill, 190.0, 34.0);
        let below = s.y + s.h + 20.0;
        let stroke = Draw::Stroke { path: vec![Move(100.0, below), Line(140.0, below + 20.0)], rgb: GREEN, width: 9.0 };
        let clip = vec![Move(90.0, below - 10.0), Line(150.0, below - 10.0), Line(150.0, below + 30.0), Line(90.0, below + 30.0), Close];
        let paint = |r: &mut Renderer, draw: Draw| {
            let play = PlayFrame { parts: vec![Part { layer: Layer::Front, draw, alpha: 1.0 }], ..play_frame(1.0) };
            with_frame_all(Some(play), None, None, 1.0, |frame| {
                painted(r, (crate::ui::geometry::WINDOW_W, below + 40.0), |r| r.paint_island(Style::Pill, s, frame).unwrap())
            })
        };
        let bare = paint(&mut r, stroke.clone());
        let clipped = paint(&mut r, Draw::Clipped { clip, items: vec![stroke] });
        assert!(bare.bgra.iter().zip(&clipped.bgra).all(|(a, b)| a.abs_diff(*b) <= 1), "the clip cut the stroke");
    }

    #[test]
    fn an_empty_slot_paints_no_mascot_and_the_app_slot_its_own() {
        // The terracotta cat's head (0xE2683C) in the slot: painted for the
        // app's slot, gone from an empty one.
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            for fill in [1.0, 0.42] {
                let s = shape(style, 190.0, 34.0);
                let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 10.0);
                let robot = Some(RobotFrame { expr: Expr::Idle, pose: Pose::default() });
                let fur = |r: &mut Renderer, slot: Slot| {
                    let play = PlayFrame { slot, ..play_frame(1.0) };
                    let px = with_frame_all(Some(play), None, robot, fill, |frame| {
                        painted(r, dip, |r| r.paint_island(style, s, frame).unwrap())
                    });
                    let mut n = 0;
                    for y in 0..px.h {
                        for x in 0..px.w {
                            let [blue, green, red, alpha] = pixel(&px, (x, y));
                            if alpha > 200 && red > 190 && (80..130).contains(&green) && blue < 90 {
                                n += 1;
                            }
                        }
                    }
                    n
                };
                let case = format!("{style:?} fill {fill}");
                assert!(fur(&mut r, Slot::App) > 50, "{case}: the app's head");
                assert!(fur(&mut r, Slot::Story(MascotShot::REST)) > 50, "{case}: the story's head");
                assert_eq!(fur(&mut r, Slot::Empty), 0, "{case}: an empty slot");
            }
        }
    }

    #[test]
    fn a_story_slot_head_wears_the_halo_the_shot_gives_it() {
        // On a see-through island the slot head has a dark halo; a story
        // fades it (`PlayFrame::halo`) where its own figure, which has none,
        // takes over.
        let mut r = renderer();
        let s = shape(Style::Pill, 190.0, 34.0);
        let area = Rect { x: s.x + 20.0, y: s.y + 4.0, w: 26.0, h: 26.0 };
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let ink = |r: &mut Renderer, legible: f32, halo: f32| {
            let px = painted(r, (s.x + 80.0, s.y + 40.0), |r| {
                r.legible.set(legible);
                r.paint_story_mascot(area, robot, &MascotShot::REST, halo);
            });
            let mut sum = 0u64;
            for y in 0..px.h {
                for x in 0..px.w {
                    sum += pixel(&px, (x, y))[3] as u64;
                }
            }
            sum
        };
        let (none, half, full) = (ink(&mut r, 1.0, 0.0), ink(&mut r, 1.0, 0.5), ink(&mut r, 1.0, 1.0));
        assert!(full > half && half > none, "{none} {half} {full}");
        // With nothing to make legible there is no halo to fade.
        assert_eq!(ink(&mut r, 0.0, 1.0), none);
    }

    #[test]
    fn a_story_slot_head_fades_with_its_halo_as_one() {
        // A story fades the slot head by its shot's alpha (Petak umpet's
        // dive into the dark): head and halo together, through one layer.
        let mut r = renderer();
        let s = shape(Style::Pill, 190.0, 34.0);
        let area = Rect { x: s.x + 20.0, y: s.y + 4.0, w: 26.0, h: 26.0 };
        let robot = RobotFrame { expr: Expr::Idle, pose: Pose::default() };
        let ink = |r: &mut Renderer, legible: f32, alpha: f32| {
            let px = painted(r, (s.x + 80.0, s.y + 40.0), |r| {
                r.legible.set(legible);
                r.paint_story_mascot(area, robot, &MascotShot { alpha, ..MascotShot::REST }, 1.0);
            });
            let mut sum = 0u64;
            for y in 0..px.h {
                for x in 0..px.w {
                    sum += pixel(&px, (x, y))[3] as u64;
                }
            }
            sum
        };
        for legible in [0.0, 1.0] {
            let (none, half, full) = (ink(&mut r, legible, 0.0), ink(&mut r, legible, 0.5), ink(&mut r, legible, 1.0));
            assert_eq!(none, 0, "legible {legible}: nothing at alpha 0");
            let ratio = half as f64 / full as f64;
            assert!((ratio - 0.5).abs() < 0.03, "legible {legible}: half is {ratio} of full ({half} of {full})");
        }
    }

    #[test]
    fn a_head_part_carries_its_accessory() {
        // The falk with the bow, its head out under the island: the bow's
        // raspberry wings (0xD23F6A) come along, inside the head's box, as
        // the slot head carries them.
        use crate::theme::{CatAccessory, Mascot};
        use crate::ui::mascot::CrestPose;
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            for fill in [1.0, 0.42] {
                let s = shape(style, 190.0, 34.0);
                let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 80.0);
                let shot = MascotShot {
                    dx: 0.0,
                    dy: 0.0,
                    rot_deg: 20.0,
                    sx: 1.2,
                    sy: 1.2,
                    expr: Expr::Idle,
                    crest: CrestPose { rot_deg: 10.0, scale: 1.0 },
                    glance: (0.0, 0.0),
                    blink: false,
                    beak_open: false,
                    bare_octopus: false,
                    flush: 0.0,
                    alpha: 1.0,
                    ear_flap: 0.0,
                };
                let head = Draw::Head { at: (s.x + s.w / 2.0, s.y + s.h + 45.0), shot };
                let b = head.bounds();
                let part = Part { layer: Layer::Front, draw: head, alpha: 1.0 };
                let robot = Some(RobotFrame { expr: Expr::Idle, pose: Pose::default() });
                let k = r.scale;
                let raspberry = |r: &mut Renderer, accessory: CatAccessory| {
                    r.cat.set(CatLook { mascot: Mascot::Falk, accessory, ..CatLook::default() });
                    let play = PlayFrame { parts: vec![part.clone()], ..play_frame(1.0) };
                    let px = with_frame_all(Some(play), None, robot, fill, |frame| {
                        painted(r, dip, |r| r.paint_island(style, s, frame).unwrap())
                    });
                    let (mut inside, mut outside) = (0, 0);
                    for y in 0..px.h {
                        for x in 0..px.w {
                            let [blue, green, red, alpha] = pixel(&px, (x, y));
                            let (dx, dy) = (x as f32 / k, y as f32 / k);
                            // The slot head in the island wears the bow too.
                            let island = dy < s.y + s.h + 2.0;
                            if !island && alpha > 240 && red > 180 && green < 100 && (70..140).contains(&blue) {
                                if dx >= b.x && dx <= b.x + b.w && dy >= b.y && dy <= b.y + b.h {
                                    inside += 1;
                                } else {
                                    outside += 1;
                                }
                            }
                        }
                    }
                    (inside, outside)
                };
                let case = format!("{style:?} fill {fill}");
                let (with, stray) = raspberry(&mut r, CatAccessory::Bow);
                assert!(with > 10, "{case}: the bow did not come along ({with} px)");
                assert_eq!(stray, 0, "{case}: the bow left the head's box");
                assert_eq!(raspberry(&mut r, CatAccessory::None), (0, 0), "{case}: raspberry without the bow");
            }
        }
    }

    #[test]
    fn a_head_part_stays_inside_its_bounds() {
        // Every mascot with every accessory, startled with its crest shot up
        // and turned, at a story's sizes: no ink outside `Draw::bounds`, so a
        // story's window test holds for what is really drawn.
        use crate::theme::{CatAccessory, Mascot};
        use crate::ui::mascot::CrestPose;
        let mut r = renderer();
        let k = r.scale;
        let robot = Some(RobotFrame { expr: Expr::Idle, pose: Pose::default() });
        let s = shape(Style::Pill, 160.0, 28.0);
        for &mascot in Mascot::ALL {
            for &accessory in CatAccessory::ALL {
                r.cat.set(CatLook { mascot, accessory, ..CatLook::default() });
                for (expr, crest, flap) in [(Expr::Idle, 1.0, 0.0), (Expr::Alert, 1.75, 26.0), (Expr::Happy, 0.7, -16.0)] {
                    for (rot_deg, size) in [(0.0, 1.0), (35.0, 0.86), (-80.0, 1.3), (180.0, 1.0)] {
                        let shot = MascotShot {
                            dx: 0.0,
                            dy: 0.0,
                            rot_deg,
                            sx: size,
                            sy: size,
                            expr,
                            crest: CrestPose { rot_deg: 10.0, scale: crest },
                            glance: (2.4, 0.66),
                            blink: false,
                            beak_open: true,
                            bare_octopus: false,
                            flush: 0.0,
                            alpha: 1.0,
                            ear_flap: flap,
                        };
                        let head = Draw::Head { at: (90.0, 110.0), shot };
                        let b = head.bounds();
                        let play = PlayFrame { parts: vec![Part { layer: Layer::Front, draw: head, alpha: 1.0 }], ..play_frame(1.0) };
                        let draw = |r: &mut Renderer, play: PlayFrame| {
                            with_frame_all(Some(play), None, robot, 1.0, |frame| {
                                painted(r, (crate::ui::geometry::WINDOW_W, 160.0), |r| r.paint_island(Style::Pill, s, frame).unwrap())
                            })
                        };
                        let (with, without) = (draw(&mut r, play), draw(&mut r, play_frame(1.0)));
                        let mut ink = 0;
                        for y in 0..with.h {
                            for x in 0..with.w {
                                if pixel(&with, (x, y)) == pixel(&without, (x, y)) {
                                    continue;
                                }
                                ink += 1;
                                let (dx, dy) = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
                                let off = dx < b.x - 0.5 || dx > b.x + b.w + 0.5 || dy < b.y - 0.5 || dy > b.y + b.h + 0.5;
                                assert!(!off, "{mascot:?} {accessory:?} {expr:?} {rot_deg} {size}: ink at ({dx}, {dy}) outside {b:?}");
                            }
                        }
                        assert!(ink > 100, "{mascot:?} {accessory:?}: the head drew nothing");
                    }
                }
            }
        }
        // Upright, three times the slot's size so a pixel is under one grid
        // unit, every face but the typing laptop, the crest at rest and
        // startled (1.75): the ink's extremes on the grid (each pixel's far
        // edge), against `HEAD_INK` less its margin.
        use crate::ui::play::stories::HEAD_INK;
        let unit = 3.0 * crate::ui::geometry::ROBOT_COMPACT / crate::ui::robot::GRID;
        let at = (200.0, 100.0);
        let (mut l, mut t, mut rt, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &mascot in Mascot::ALL {
            for &accessory in CatAccessory::ALL {
                r.cat.set(CatLook { mascot, accessory, ..CatLook::default() });
                let draw = |r: &mut Renderer, play: PlayFrame| {
                    with_frame_all(Some(play), None, robot, 1.0, |frame| {
                        painted(r, (crate::ui::geometry::WINDOW_W, 160.0), |r| r.paint_island(Style::Pill, s, frame).unwrap())
                    })
                };
                let without = draw(&mut r, play_frame(1.0));
                let faces = Expr::ALL.into_iter().filter(|e| *e != Expr::Typing);
                for (expr, crest) in faces.flat_map(|e| [(e, 1.0), (e, 1.75)]) {
                    let shot = MascotShot {
                        dx: 0.0,
                        dy: 0.0,
                        rot_deg: 0.0,
                        sx: 3.0,
                        sy: 3.0,
                        expr,
                        crest: CrestPose { rot_deg: 10.0, scale: crest },
                        glance: (2.4, 0.66),
                        blink: false,
                        beak_open: true,
                        bare_octopus: false,
                        flush: 0.0,
                        alpha: 1.0,
                        ear_flap: 0.0,
                    };
                    let head = Draw::Head { at, shot };
                    let with = draw(&mut r, PlayFrame { parts: vec![Part { layer: Layer::Front, draw: head, alpha: 1.0 }], ..play_frame(1.0) });
                    for y in 0..with.h {
                        for x in 0..with.w {
                            if pixel(&with, (x, y)) != pixel(&without, (x, y)) {
                                let gx = |e: f32| HEAD_PIVOT.0 + ((x as f32 + e) / k - at.0) / unit;
                                let gy = |e: f32| HEAD_PIVOT.1 + ((y as f32 + e) / k - at.1) / unit;
                                (l, t, rt, b) = (l.min(gx(0.0)), t.min(gy(0.0)), rt.max(gx(1.0)), b.max(gy(1.0)));
                            }
                        }
                    }
                }
            }
        }
        let (bl, bt, br, bb) = HEAD_INK;
        assert!(bl <= l - 2.0 && bt <= t - 2.0 && br >= rt + 2.0 && bb >= b + 2.0, "ink {l} {t} {rt} {b} in {HEAD_INK:?}");
    }

    #[test]
    fn a_clipped_part_shows_only_inside_its_clip() {
        // A bar cut to its left half, inside a group scaled 2x: the clip
        // moves with the group's transform, in front and in the back layer
        // (which already has its own clip pushed).
        use crate::ui::robot::Seg::{Close, Line, Move};
        let rect = |w: f32, h: f32| vec![Move(0.0, 0.0), Line(w, 0.0), Line(w, h), Line(0.0, h), Close];
        let mut r = renderer();
        let s = shape(Style::Pill, 190.0, 34.0);
        let below = s.y + s.h + 20.0;
        for layer in [Layer::Front, Layer::Back] {
            let group = Draw::Group {
                at: (100.0, below),
                rot_deg: 0.0,
                scale: (2.0, 2.0),
                pivot: (0.0, 0.0),
                items: vec![Draw::Clipped { clip: rect(10.0, 5.0), items: vec![Draw::Fill { path: rect(20.0, 5.0), rgb: GREEN }] }],
            };
            let play = PlayFrame { parts: vec![Part { layer, draw: group, alpha: 1.0 }], ..play_frame(1.0) };
            let draw = |r: &mut Renderer, play: PlayFrame| {
                with_frame_all(Some(play), None, None, 1.0, |frame| {
                    painted(r, (crate::ui::geometry::WINDOW_W, below + 20.0), |r| r.paint_island(Style::Pill, s, frame).unwrap())
                })
            };
            let (with, without) = (draw(&mut r, play), draw(&mut r, play_frame(1.0)));
            let k = r.scale;
            let at = |x: f32| ((x * k) as usize, ((below + 5.0) * k) as usize);
            assert!(green(pixel(&with, at(110.0))), "{layer:?}: {:?} inside the clip", pixel(&with, at(110.0)));
            assert!(same(pixel(&with, at(130.0)), pixel(&without, at(130.0))), "{layer:?}: {:?} past the clip", pixel(&with, at(130.0)));
        }
    }

    #[test]
    fn the_accessories_sheet_has_eleven_columns_apart() {
        use crate::theme::CatAccessory;
        let card = Rect { x: 20.0, y: 8.0, w: 580.0, h: 440.0 };
        let cols = accessory_sheet_columns(card, CatAccessory::ALL.len());
        assert_eq!(cols.len(), 11);
        for (cell, size) in &cols {
            assert_eq!(*size, 56.0f32.min(cell.w));
            assert!(*size >= 40.0 && cell.w >= crate::ui::geometry::ROBOT_COMPACT, "{cell:?}");
            assert!(cell.x >= card.x && cell.right() <= card.right() && cell.bottom() <= card.bottom());
        }
        for pair in cols.windows(2) {
            assert!(pair[0].0.right() < pair[1].0.x, "{:?} / {:?}", pair[0].0, pair[1].0);
        }
    }

    #[test]
    fn a_seated_cat_carries_its_accessory_outside_the_island() {
        // The cat sitting beside the island in the back layer, with the bow:
        // its head comes from the app's painter, so the raspberry bow
        // (0xD23F6A) comes along; and no ink leaves the figure's bounds.
        use crate::theme::{CatAccessory, CatColor, Mascot};
        use crate::ui::mascot::CrestPose;
        use crate::ui::play::art::cat::{CatPose, Paw, Tail, cat_at};
        let mut r = renderer();
        let k = r.scale;
        let robot = Some(RobotFrame { expr: Expr::Idle, pose: Pose::default() });
        for style in [Style::Notch, Style::Pill] {
            for color in [CatColor::Terracotta, CatColor::Calico, CatColor::Black] {
                let s = shape(style, 190.0, 34.0);
                let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 80.0);
                let pose = CatPose {
                    dk: 0.0,
                    rise: Some(1.0),
                    head: (0.0, 0.0, 0.0),
                    face: MascotShot {
                        dx: 0.0,
                        dy: 0.0,
                        rot_deg: 0.0,
                        sx: 1.0,
                        sy: 1.0,
                        expr: Expr::Idle,
                        crest: CrestPose { rot_deg: 0.0, scale: 1.0 },
                        glance: (0.0, 0.0),
                        blink: false,
                        beak_open: false,
                        bare_octopus: false,
                        flush: 0.0,
                        alpha: 1.0,
                        ear_flap: 0.0,
                    },
                    paws: [Paw::default(), Paw { dx: 1.5, dy: -6.0, lift: 0.8, sq: 0.0 }],
                    tail: Some(Tail::default()),
                };
                let paint = |r: &mut Renderer, accessory: CatAccessory, cat: bool| {
                    let look = CatLook { mascot: Mascot::Cat, color, accessory, ..CatLook::default() };
                    r.cat.set(look);
                    let fig = cat_at((s.x + s.w + 30.0, s.y + s.h + 40.0), 0.0, 1.0, 1.0, &pose, look);
                    let b = fig.bounds();
                    let parts = if cat { vec![Part { layer: Layer::Back, draw: fig, alpha: 1.0 }] } else { Vec::new() };
                    let play = PlayFrame { parts, ..play_frame(0.0) };
                    let px = with_frame_all(Some(play), None, robot, 1.0, |frame| {
                        painted(r, dip, |r| r.paint_island(style, s, frame).unwrap())
                    });
                    (px, b)
                };
                let case = format!("{style:?} {color:?}");
                for accessory in [CatAccessory::Bow, CatAccessory::None] {
                    let ((with, b), (without, _)) = (paint(&mut r, accessory, true), paint(&mut r, accessory, false));
                    let (mut bow, mut ink) = (0, 0);
                    for y in 0..with.h {
                        for x in 0..with.w {
                            let p = pixel(&with, (x, y));
                            if p == pixel(&without, (x, y)) {
                                continue;
                            }
                            ink += 1;
                            let (dx, dy) = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
                            let off = dx < b.x - 0.5 || dx > b.x + b.w + 0.5 || dy < b.y - 0.5 || dy > b.y + b.h + 0.5;
                            assert!(!off, "{case} {accessory:?}: ink at ({dx}, {dy}) outside {b:?}");
                            let [blue, green, red, alpha] = p;
                            if alpha > 240 && red > 180 && green < 100 && (70..140).contains(&blue) {
                                bow += 1;
                            }
                        }
                    }
                    assert!(ink > 300, "{case}: the cat drew too little ({ink} px)");
                    match accessory {
                        CatAccessory::Bow => assert!(bow > 10, "{case}: the bow did not come along ({bow} px)"),
                        _ => assert_eq!(bow, 0, "{case}: raspberry without the bow"),
                    }
                }
            }
        }
    }

    #[test]
    fn a_falk_with_open_wings_carries_its_accessory_outside_the_island() {
        // The bird beside the island, wings open, upright and hanging upside
        // down, with the bow: its head comes from the app's painter, so the
        // raspberry bow (0xD23F6A) comes along; and no ink leaves the
        // figure's bounds.
        use crate::theme::{CatAccessory, FalkColor, Mascot};
        use crate::ui::mascot::CrestPose;
        use crate::ui::play::art::falk::{BirdPose, WingPose, bird, bird_at};
        let mut r = renderer();
        let k = r.scale;
        let robot = Some(RobotFrame { expr: Expr::Idle, pose: Pose::default() });
        let open = WingPose::SPREAD;
        let pose = BirdPose {
            wl: open,
            wr: open,
            wl_before: WingPose::mix(open, WingPose::FOLD, 0.2),
            wr_before: open,
            wl_front: false,
            wr_front: true,
            face: MascotShot {
                dx: 0.0,
                dy: 0.0,
                rot_deg: 0.0,
                sx: 1.0,
                sy: 1.0,
                expr: Expr::Idle,
                crest: CrestPose { rot_deg: 10.0, scale: 1.0 },
                glance: (0.0, 0.0),
                blink: false,
                beak_open: false,
                bare_octopus: false,
                flush: 0.0,
                alpha: 1.0,
                ear_flap: 0.0,
            },
            tail_rot: 0.0,
            tail_spread: 0.0,
            tuck: false,
        };
        for style in [Style::Notch, Style::Pill] {
            for (color, rot) in [(FalkColor::Lutino, 0.0), (FalkColor::Grey, 180.0), (FalkColor::WhiteFace, 30.0)] {
                let s = shape(style, 190.0, 34.0);
                let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 110.0);
                let paint = |r: &mut Renderer, accessory: CatAccessory, falk: bool| {
                    let look = CatLook { mascot: Mascot::Falk, falk: color, accessory, ..CatLook::default() };
                    r.cat.set(look);
                    let fig = bird_at((s.x + s.w + 60.0, s.y + s.h + 55.0), rot, 1.0, 1.0, vec![bird(&pose, look)]);
                    let b = fig.bounds();
                    let parts = if falk { vec![Part { layer: Layer::Back, draw: fig, alpha: 1.0 }] } else { Vec::new() };
                    let play = PlayFrame { parts, ..play_frame(0.0) };
                    let px = with_frame_all(Some(play), None, robot, 1.0, |frame| {
                        painted(r, dip, |r| r.paint_island(style, s, frame).unwrap())
                    });
                    (px, b)
                };
                let case = format!("{style:?} {color:?} {rot}");
                for accessory in [CatAccessory::Bow, CatAccessory::None] {
                    let ((with, b), (without, _)) = (paint(&mut r, accessory, true), paint(&mut r, accessory, false));
                    let (mut bow, mut ink) = (0, 0);
                    for y in 0..with.h {
                        for x in 0..with.w {
                            let p = pixel(&with, (x, y));
                            if p == pixel(&without, (x, y)) {
                                continue;
                            }
                            ink += 1;
                            let (dx, dy) = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
                            let off = dx < b.x - 0.5 || dx > b.x + b.w + 0.5 || dy < b.y - 0.5 || dy > b.y + b.h + 0.5;
                            assert!(!off, "{case} {accessory:?}: ink at ({dx}, {dy}) outside {b:?}");
                            let [blue, green, red, alpha] = p;
                            if alpha > 240 && red > 180 && green < 100 && (70..140).contains(&blue) {
                                bow += 1;
                            }
                        }
                    }
                    assert!(ink > 1000, "{case}: the falk drew too little ({ink} px)");
                    // The falk's bow is small at the slot's size: 10 px at 1x.
                    match accessory {
                        CatAccessory::Bow => assert!(bow > 5, "{case}: the bow did not come along ({bow} px)"),
                        _ => assert_eq!(bow, 0, "{case}: raspberry without the bow"),
                    }
                }
            }
        }
    }

    #[test]
    fn the_stories_digit_table_is_within_its_slack_of_the_clock() {
        use crate::ui::play::stories::{DIGIT_X, NEAR_SLACK};
        // A story aims at a clock character by `DIGIT_X` from the clock box's
        // centre; DirectWrite places it. Both typefaces, every time and both
        // box widths: the table is no further off than the bounds allow
        // (`NEAR_SLACK`). It cannot be within a pixel of both: DM Sans puts
        // the characters at -15.6, -6.4, 0, 6.4, 15.6 and JetBrains Mono at
        // -17.4, -8.7, 0, 8.7, 17.4, so a carried digit is placed from its
        // home (`Draw::Digit`'s `home`), not from the table.
        let mut r = renderer();
        for ui in [UiFont::Sans, UiFont::Mono] {
            r.set_ui_font(ui).unwrap();
            for scale in [1.0, 1.5, 2.0] {
                r.scale = scale;
                for time in TIMES {
                    for w in [44.0, 61.0] {
                        let area = clock_area(w);
                        let wide: Vec<u16> = time.encode_utf16().collect();
                        let line = r.layout(&wide, &r.fonts.clock, area.w, area.h).unwrap();
                        for (i, want) in DIGIT_X.iter().enumerate() {
                            let (_, _, c) = r.clock_char(&line, &wide, i, area, None).unwrap();
                            let (dx, dy) = (c.0 - (area.x + area.w / 2.0) - want, c.1 - (area.y + area.h / 2.0));
                            assert!(dx.abs() <= NEAR_SLACK && dy.abs() <= NEAR_SLACK, "{ui:?} x{scale} {time} in {w}, character {i}: off by ({dx}, {dy})");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_carried_digit_starts_where_the_clock_draws_it() {
        use crate::ui::play::stories::DIGIT_X;
        // A story reckons a character's home by `DIGIT_X`, off DirectWrite's
        // by up to 1.8 dip; a digit it carries is placed from where the clock
        // really draws it, so at its reckoned home it covers the clock's own
        // character exactly, in either typeface, at any scale.
        let mut r = renderer();
        let area = clock_area(44.0);
        let placing = Placing { clock: Some((area, "14:32")), pose: None, signs: false };
        for ui in [UiFont::Sans, UiFont::Mono] {
            r.set_ui_font(ui).unwrap();
            for scale in [1.0, 1.5, 2.0] {
                r.scale = scale;
                for (i, x) in DIGIT_X.iter().enumerate() {
                    let home = (area.x + area.w / 2.0 + x, area.y + area.h / 2.0);
                    for (dx, dy) in [(0.0, 0.0), (-6.0, 6.0)] {
                        let own = only(&mut r, i, DigitFx { dx, dy, ..DigitFx::IDENTITY });
                        let part = Draw::Digit { index: i, at: (home.0 + dx, home.1 + dy), rot_deg: 0.0, home };
                        let prop = painted(&mut r, CLOCK_BOX, |r| r.paint_draw(&part, 1.0, 1.0, &placing));
                        let (((ox, oy), _), ((px, py), ink)) = (own.centre(), prop.centre());
                        assert!(ink > 50.0, "{ui:?} x{scale} {i}: the prop drew nothing");
                        let k = r.scale;
                        assert!((ox - px).abs() < 0.6 * k && (oy - py).abs() < 0.6 * k, "{ui:?} x{scale} {i} ({dx}, {dy}): {ox},{oy} vs {px},{py}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_digit_prop_lands_where_the_clock_would_move_that_digit() {
        // The stolen digit hangs from the beak by its cell's centre: drawn as
        // a prop at a point, it covers what the clock's own character moved
        // to that point covers (its outline spreads evenly round it).
        let mut r = renderer();
        let area = clock_area(44.0);
        let wide: Vec<u16> = "14:32".encode_utf16().collect();
        let line = r.layout(&wide, &r.fonts.clock, area.w, area.h).unwrap();
        let (_, _, c) = r.clock_char(&line, &wide, 4, area, None).unwrap();
        let placing = Placing { clock: Some((area, "14:32")), pose: None, signs: false };
        for (dx, dy) in [(0.0, 0.0), (-20.0, 6.0)] {
            let moved = only(&mut r, 4, DigitFx { dx, dy, ..DigitFx::IDENTITY });
            let part = Draw::Digit { index: 4, at: (c.0 + dx, c.1 + dy), rot_deg: 0.0, home: c };
            let prop = painted(&mut r, CLOCK_BOX, |r| r.paint_draw(&part, 1.0, 1.0, &placing));
            let ((mx, my), _) = moved.centre();
            let ((px, py), ink) = prop.centre();
            assert!(ink > 100.0, "the prop drew nothing");
            // The outline shifts the ink's weighted centre a little (0.4 px
            // measured); a wrong origin would be off by the cell's margins,
            // several px.
            let k = r.scale;
            assert!((mx - px).abs() < 0.6 * k && (my - py).abs() < 0.6 * k, "({dx}, {dy}): {mx},{my} vs {px},{py}");
        }
    }

    fn turned() -> PlayFrame {
        PlayFrame {
            deform: Deform {
                swing_deg: 4.0,
                tilt_deg: 3.0,
                shift: (2.0, 3.0),
                ..Deform::default()
            },
            ..at_rest()
        }
    }

    fn apply(m: &Matrix3x2, (x, y): (f32, f32)) -> (f32, f32) {
        (x * m.M11 + y * m.M21 + m.M31, x * m.M12 + y * m.M22 + m.M32)
    }

    fn clock_area_of(style: Style, w: f32, h: f32, play: &PlayFrame) -> (ShapeRect, Rect) {
        let s = shape(style, w, h);
        let l = play_layout(idle_layout_lead(s, true, true, 0.0), s, Some(play));
        (s, l.clock.unwrap())
    }

    #[test]
    fn a_play_with_no_digit_effect_and_no_motion_draws_the_resting_clock_to_the_pixel() {
        // No play at all is the same call as ever; a play that has done
        // nothing yet must not change a pixel of the clock either.
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let (s, area) = clock_area_of(style, w, h, &at_rest());
                let plain = painted(&mut r, (s.x + s.w + 24.0, s.y + s.h + 24.0), |r| {
                    r.text("14:32", &r.fonts.clock, area, 1.0)
                });
                for play in [None, Some(at_rest())] {
                    let drawn = island_clock(&mut r, style, s, play.as_ref(), area);
                    assert_eq!(
                        gap(&plain, &drawn),
                        (0, 0),
                        "{style:?} {w}x{h} play {}",
                        play.is_some()
                    );
                }
            }
        }
    }

    #[test]
    fn the_clock_turns_with_the_island_it_sits_on_even_when_no_digit_moves() {
        // `Kelelawar` tilts the Pill and moves no digit; the clock must go
        // with it.
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            for (w, h) in SIZES {
                let play = turned();
                let (s, area) = clock_area_of(style, w, h, &play);
                let rest = island_clock(&mut r, style, s, None, area);
                let drawn = island_clock(&mut r, style, s, Some(&play), area);
                let (c0, c1) = (rest.centre().0, drawn.centre().0);
                let want = apply(&rigid(style, s, &play.deform), c0);
                let case = format!("{style:?} {w}x{h}");
                assert!(
                    (c1.0 - c0.0).hypot(c1.1 - c0.1) > 2.0,
                    "{case}: the clock did not move with the island"
                );
                // Within a dip: a clock drawn upright sits on a whole pixel
                // baseline and a turned one does not, which is up to half a
                // pixel on its own. The exact comparison follows.
                assert!(
                    (c1.0 - want.0).abs() < 1.0 && (c1.1 - want.1).abs() < 1.0,
                    "{case}: the clock is at {c1:?}, the island's motion puts it at {want:?}"
                );
                // Exactly: the plain run drawn under the island's own matrix.
                let by_hand = painted(&mut r, (s.x + s.w + 24.0, s.y + s.h + 24.0), |r| {
                    let rt = &r.target.as_ref().unwrap().rt;
                    unsafe { rt.SetTransform(&rigid(style, s, &play.deform)) };
                    r.text("14:32", &r.fonts.clock, area, 1.0);
                    unsafe { rt.SetTransform(&Matrix3x2::identity()) };
                });
                assert_eq!(gap(&by_hand, &drawn), (0, 0), "{case}: not drawn under the island's matrix");
            }
        }
    }

    #[test]
    fn the_per_character_clock_goes_with_the_island_too() {
        // One digit barely faded wakes the per-character path; under the same
        // island motion it must land where the single run does.
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            let mut play = turned();
            let (s, area) = clock_area_of(style, 190.0, 34.0, &play);
            let run = island_clock(&mut r, style, s, Some(&play), area);
            play.digits[0].alpha = 0.999;
            assert!(per_character_wanted(&play.digits), "the premise");
            let split = island_clock(&mut r, style, s, Some(&play), area);
            let (worst, loud) = gap(&run, &split);
            assert!(worst <= IDENTICAL_WITHIN && loud == 0, "{style:?}: {worst}, loud {loud}");
        }
    }

    #[test]
    fn a_digits_own_effect_comes_first_and_the_islands_motion_after_it() {
        // A digit pushed along the clock's line, on an island turned a lot:
        // it has moved along the island's own line, not the screen's. The
        // other way round the digit lands about 2.6 dip off.
        let mut r = renderer();
        for style in [Style::Notch, Style::Pill] {
            let mut play = at_rest();
            for fx in play.digits.iter_mut() {
                fx.alpha = 0.0;
            }
            play.digits[3] = DigitFx { dx: 10.0, ..DigitFx::IDENTITY };
            let (s, area) = clock_area_of(style, 190.0, 34.0, &play);
            let upright = island_clock(&mut r, style, s, Some(&play), area).centre().0;
            play.deform = Deform { swing_deg: 15.0, ..Deform::default() };
            let tilted = island_clock(&mut r, style, s, Some(&play), area).centre().0;
            let want = apply(&rigid(style, s, &play.deform), upright);
            assert!(
                (tilted.0 - want.0).abs() < 1.0 && (tilted.1 - want.1).abs() < 1.0,
                "{style:?}: the digit is at {tilted:?}, the island's motion puts it at {want:?}"
            );
        }
    }

    #[test]
    fn the_clock_leaves_the_transform_as_it_found_it() {
        let mut r = renderer();
        let mut wakes = turned();
        wakes.digits[1].dy = -3.0;
        for play in [None, Some(turned()), Some(wakes)] {
            let (s, area) = clock_area_of(Style::Pill, 190.0, 34.0, &turned());
            let mut after = Matrix3x2 { M11: 0.0, M12: 0.0, M21: 0.0, M22: 0.0, M31: 0.0, M32: 0.0 };
            painted(&mut r, (s.x + s.w + 24.0, s.y + s.h + 24.0), |r| {
                r.paint_clock(Style::Pill, s, play.as_ref(), "14:32", area, 1.0);
                unsafe { r.target.as_ref().unwrap().rt.GetTransform(&mut after) };
            });
            assert_eq!(after, Matrix3x2::identity(), "play {}", play.is_some());
        }
    }

    #[test]
    fn clip_preview_paints_and_reports_its_body() {
        let mut r = renderer();
        let view: &'static View = leak(View::Panel(Page::Clipboard));
        let text: &'static str = Box::leak(
            (1..=100)
                .map(|i| format!("Line {i} of the clipboard preview"))
                .collect::<Vec<_>>()
                .join("\n")
                .into_boxed_str(),
        );
        let s_tall = shape_for(Style::Pill, ShapeKind::PanelTall);
        let s_panel = shape_for(Style::Pill, ShapeKind::Panel);
        let dip = (s_tall.x + s_tall.w + 24.0, s_tall.y + s_tall.h + 24.0);
        let body = crate::ui::panel_layout::clip_preview_layout(s_tall, false, Some((100, 0)));
        let want_rows = body.text.as_ref().expect("text layout").rows;
        let cx = (body.frame.image.x + body.frame.image.w / 2.0) * r.scale;
        let cy = (body.frame.image.y + body.frame.image.h / 2.0) * r.scale;

        let px0 = with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            |f| {
                f.view = view;
                f.page = Page::Clipboard;
                f.clip.preview = Some(ClipPreviewView {
                    id: 1,
                    title: "Teks · 3100 karakter",
                    body: ClipPreviewBody::Text {
                        text,
                        mono: false,
                        scroll: 0,
                    },
                });
            },
            |frame| {
                r.palette = frame.palette;
                painted(&mut r, dip, |r| r.paint_island(Style::Pill, s_tall, frame).unwrap())
            },
        );
        assert!(r.over_clip_preview(cx, cy));
        assert!(!r.over_clip_list(cx, cy));
        assert_eq!(r.clip_preview_span(), Some((want_rows, 100)));

        let px10 = with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            |f| {
                f.view = view;
                f.page = Page::Clipboard;
                f.clip.preview = Some(ClipPreviewView {
                    id: 1,
                    title: "Teks · 3100 karakter",
                    body: ClipPreviewBody::Text {
                        text,
                        mono: false,
                        scroll: 10,
                    },
                });
            },
            |frame| {
                r.palette = frame.palette;
                painted(&mut r, dip, |r| r.paint_island(Style::Pill, s_tall, frame).unwrap())
            },
        );
        assert_ne!(px0.bgra, px10.bgra, "scrolling the text preview must change painted pixels");

        let img_state: &'static PreviewState = Box::leak(Box::new(PreviewState::Ready(Arc::new(
            Thumb {
                w: 4,
                h: 4,
                bgra: vec![255; 64],
            },
        ))));
        with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            |f| {
                f.view = view;
                f.page = Page::Clipboard;
                f.clip.preview = Some(ClipPreviewView {
                    id: 2,
                    title: "Screenshot · 1920 × 1080",
                    body: ClipPreviewBody::Image(ClipPicture {
                        state: img_state,
                        full: None,
                        zoom: None,
                        clickable: false,
                    }),
                });
            },
            |frame| {
                r.palette = frame.palette;
                painted(&mut r, dip, |r| r.paint_island(Style::Pill, s_tall, frame).unwrap());
            },
        );
        assert!(r.over_clip_preview(cx, cy));
        assert!(!r.over_clip_list(cx, cy));
        assert_eq!(r.clip_preview_span(), None);

        with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            |f| {
                f.view = view;
                f.page = Page::Clipboard;
            },
            |frame| {
                r.palette = frame.palette;
                painted(&mut r, dip, |r| r.paint_island(Style::Pill, s_panel, frame).unwrap());
            },
        );
        assert!(!r.over_clip_preview(cx, cy));
        assert_eq!(r.clip_preview_span(), None);

        r.drop_clip_preview();
        assert!(r.shelf_preview_bm.borrow().is_none());
        assert!(r.clip_preview_lines.borrow().is_none());
    }

    #[test]
    fn clip_zoom_paints_the_part_looked_at() {
        let mut r = renderer();
        let view: &'static View = leak(View::Panel(Page::Clipboard));
        let s_tall = shape_for(Style::Pill, ShapeKind::PanelTall);
        let dip = (s_tall.x + s_tall.w + 24.0, s_tall.y + s_tall.h + 24.0);
        let body = crate::ui::panel_layout::clip_preview_layout(s_tall, false, None).frame.image;
        let centre = (
            ((body.x + body.w / 2.0) * r.scale) as usize,
            ((body.y + body.h / 2.0) * r.scale) as usize,
        );
        let left_outside = (
            ((body.x - 4.0) * r.scale) as usize,
            ((body.y + body.h / 2.0) * r.scale) as usize,
        );

        let mut full_bgra = Vec::with_capacity(1600 * 100 * 4);
        for _ in 0..100 {
            for x in 0..1600 {
                if x < 800 {
                    full_bgra.extend_from_slice(&[255, 0, 0, 255]);
                } else {
                    full_bgra.extend_from_slice(&[0, 0, 255, 255]);
                }
            }
        }
        let full: &'static Arc<Thumb> = Box::leak(Box::new(Arc::new(Thumb {
            w: 1600,
            h: 100,
            bgra: full_bgra,
        })));
        let mut green_bgra = Vec::with_capacity(4 * 4 * 4);
        for _ in 0..16 {
            green_bgra.extend_from_slice(&[0, 255, 0, 255]);
        }
        let state: &'static PreviewState = Box::leak(Box::new(PreviewState::Ready(Arc::new(
            Thumb {
                w: 4,
                h: 4,
                bgra: green_bgra,
            },
        ))));

        let mut draw = |zoom: Option<(f32, f32)>| {
            with_frame_tweaked(
                None,
                None,
                None,
                1.0,
                |f| {
                    f.view = view;
                    f.page = Page::Clipboard;
                    f.clip.preview = Some(ClipPreviewView {
                        id: 42,
                        title: "Screenshot · 1600 × 100",
                        body: ClipPreviewBody::Image(ClipPicture {
                            state,
                            full: Some(full),
                            zoom,
                            clickable: true,
                        }),
                    });
                },
                |frame| {
                    r.palette = frame.palette;
                    painted(&mut r, dip, |r| r.paint_island(Style::Pill, s_tall, frame).unwrap())
                },
            )
        };

        let left = draw(Some((0.0, 0.0)));
        let right = draw(Some((1.0, 0.0)));
        let whole = draw(None);

        let blue = |p: [u8; 4]| p[0] > 249 && p[1] < 6 && p[2] < 6 && p[3] > 249;
        let red = |p: [u8; 4]| p[0] < 6 && p[1] < 6 && p[2] > 249 && p[3] > 249;
        assert!(blue(pixel(&left, centre)), "left zoom centre: {:?}", pixel(&left, centre));
        assert!(red(pixel(&right, centre)), "right zoom centre: {:?}", pixel(&right, centre));
        assert!(green(pixel(&whole, centre)), "whole centre: {:?}", pixel(&whole, centre));
        assert!(
            same(pixel(&left, left_outside), pixel(&whole, left_outside)),
            "left zoom leaked outside body: {:?} vs {:?}",
            pixel(&left, left_outside),
            pixel(&whole, left_outside),
        );
        assert!(
            same(pixel(&right, left_outside), pixel(&whole, left_outside)),
            "right zoom leaked outside body: {:?} vs {:?}",
            pixel(&right, left_outside),
            pixel(&whole, left_outside),
        );
    }

    #[test]
    fn clip_zoom_hint_fits_for_every_font_and_language() {
        let mut r = renderer();
        let title = "Screenshot · 1920 × 1080";
        for ui in [UiFont::Sans, UiFont::Mono] {
            r.set_ui_font(ui).expect("set ui font");
            for style in [Style::Pill, Style::Notch] {
                let s = shape_for(style, ShapeKind::PanelTall);
                let area = crate::ui::panel_layout::clip_preview_layout(s, false, None)
                    .frame
                    .title;
                let tw = r.text_width(title, &r.fonts.heading).ceil();
                for lang in [i18n::Lang::Id, i18n::Lang::En] {
                    for key in [Key::ClipZoomIn, Key::ClipZoomOut] {
                        let hint = i18n::text(lang, key);
                        let hw_raw = r.text_width(hint, &r.fonts.small);
                        let (title_box, hint_box) =
                            panel::clip_zoom_head_boxes(area, tw, hw_raw.ceil());
                        let tag = format!("{ui:?} {style:?} {lang:?} {key:?}");
                        assert!(hint_box.w >= hw_raw, "{tag}: {hint_box:?} < {hw_raw}");
                        assert!(
                            hint_box.x >= area.x && hint_box.right() <= area.right(),
                            "{tag}: {hint_box:?} outside {area:?}"
                        );
                        assert!(
                            hint_box.x >= title_box.right() + 10.0 - 1e-4,
                            "{tag}: {title_box:?} overlaps {hint_box:?}"
                        );
                        assert!(title_box.w > 0.0, "{tag}: empty title box");
                    }
                }
            }
        }
    }

    #[test]
    fn art_shows_whole_only_past_1_3() {
        assert!(shows_whole(150, 84), "Chrome's 16:9 video frame");
        assert!(shows_whole(84, 150), "a tall one too");
        assert!(shows_whole(480, 360), "4:3");
        assert!(shows_whole(131, 100));
        assert!(!shows_whole(130, 100), "exactly 1.3 stays cropped");
        assert!(!shows_whole(240, 192), "the demo cover (1.25) stays cropped");
        assert!(!shows_whole(150, 150));
        assert!(!shows_whole(0, 0));
    }

    #[test]
    fn art_decode_size_fills_the_box() {
        // Cropped: the short side fills the box.
        assert_eq!(art_decode_size(150, 84, 196, false), (350, 196));
        assert_eq!(art_decode_size(240, 192, 196, true), (245, 196), "near-square stays cropped");
        assert_eq!(art_decode_size(150, 150, 196, true), (196, 196));
        // Whole: the long side fills it.
        assert_eq!(art_decode_size(150, 84, 196, true), (196, 110));
        assert_eq!(art_decode_size(84, 150, 196, true), (110, 196));
        // The blurred copy.
        assert_eq!(art_decode_size(150, 84, BLUR_SIDE, false), (86, 48));
    }

    #[test]
    fn art_decode_size_never_grows_past_the_cap() {
        assert_eq!(art_decode_size(1, 20000, 22, false), (1, ART_DECODE_MAX));
        assert_eq!(art_decode_size(20000, 1, BLUR_SIDE, false), (ART_DECODE_MAX, 1));
        assert_eq!(art_decode_size(4000, 4000, 196, true), (196, 196), "shrinking is not capped");
    }

    #[test]
    fn art_scaler_enlarges_with_cubic_and_shrinks_with_fant() {
        assert_eq!(art_scaler((150, 84), (150, 84)), None);
        assert_eq!(art_scaler((640, 640), (196, 196)), Some(WICBitmapInterpolationModeFant));
        assert_eq!(art_scaler((150, 84), (196, 110)), Some(WICBitmapInterpolationModeHighQualityCubic));
        assert_eq!(art_scaler((150, 150), (196, 196)), Some(WICBitmapInterpolationModeHighQualityCubic));
    }

    #[test]
    fn art_drawn_whole_matches_the_decode() {
        for pixels in [22, 196, 245, 294] {
            for (w, h) in [
                (150, 84), (84, 150), (150, 150), (240, 192), (130, 100), (131, 100),
                (480, 360), (1280, 720), (64, 64), (1, 3), (3, 1), (1, 1),
            ] {
                let size = art_decode_size(w, h, pixels, true);
                assert_eq!(drawn_whole(size, pixels), shows_whole(w, h), "{w}x{h} in {pixels}");
            }
        }
    }

    #[test]
    fn art_whole_rect_centres_the_picture() {
        let square = Rect { x: 10.0, y: 20.0, w: 196.0, h: 196.0 };
        assert_eq!(whole_rect(square, 196.0, 110.0, 1.0), Rect { x: 10.0, y: 63.0, w: 196.0, h: 110.0 });
        assert_eq!(whole_rect(square, 110.0, 196.0, 1.0), Rect { x: 53.0, y: 20.0, w: 110.0, h: 196.0 });
        // A bitmap measured in other units is scaled to fit, as large as it can.
        let r = whole_rect(Rect { x: 0.0, y: 0.0, w: 150.0, h: 150.0 }, 196.0, 110.0, 1.0);
        assert!((r.w - 150.0).abs() < 0.01 && (r.h - 150.0 * 110.0 / 196.0).abs() < 0.01, "{r:?}");
        assert!((r.y - (150.0 - r.h) / 2.0).abs() <= 0.5, "{r:?}");
    }

    #[test]
    fn art_whole_rect_snaps_origin_to_device_pixels() {
        let box_196 = Rect { x: 0.0, y: 0.0, w: 196.0, h: 196.0 };
        let whole_px = |v: f32, scale: f32| ((v * scale) - (v * scale).round()).abs() < 0.001;
        let wide = whole_rect(box_196, 150.0, 84.0, 1.0);
        assert!(whole_px(wide.x, 1.0) && whole_px(wide.y, 1.0), "{wide:?}");
        let tall_raw = whole_rect(box_196, 84.0, 150.0, 1.5);
        assert!(whole_px(tall_raw.x, 1.5) && whole_px(tall_raw.y, 1.5), "{tall_raw:?}");
        let (dw, dh) = art_decode_size(84, 150, (196.0 * 1.5) as u32, true);
        let tall = whole_rect(box_196, dw as f32, dh as f32, 1.5);
        assert!(whole_px(tall.x, 1.5) && whole_px(tall.y, 1.5), "{tall:?}");
        // Only the letterboxed axis snaps; the filled axis stays at the area's origin.
        let wide_shifted = whole_rect(Rect { x: 10.25, y: 20.0, w: 196.0, h: 196.0 }, 150.0, 84.0, 1.0);
        assert_eq!(wide_shifted.x, 10.25);
        assert!(whole_px(wide_shifted.y, 1.0), "{wide_shifted:?}");
        let tall_shifted = whole_rect(Rect { x: 20.0, y: 10.25, w: 196.0, h: 196.0 }, 84.0, 150.0, 1.5);
        assert_eq!(tall_shifted.y, 10.25);
        assert!(whole_px(tall_shifted.x, 1.5), "{tall_shifted:?}");
    }

    #[test]
    fn art_cover_transform_crops_the_long_side() {
        let m = cover_transform(Rect { x: 0.0, y: 0.0, w: 196.0, h: 196.0 }, 350.0, 196.0);
        assert_eq!((m.M11, m.M22, m.M31, m.M32), (1.0, 1.0, -77.0, 0.0));
        let m = cover_transform(Rect { x: 5.0, y: 5.0, w: 98.0, h: 98.0 }, 48.0, 86.0);
        assert!((m.M11 - 98.0 / 48.0).abs() < 1e-4 && (m.M31 - 5.0).abs() < 1e-4);
    }

    #[test]
    fn art_blur_dims_and_makes_opaque() {
        // A flat picture stays flat, at half brightness.
        let mut flat = [200u8, 100, 50, 255].repeat(20 * 10);
        blurred_copy(&mut flat, 20, 10);
        assert!(flat.chunks_exact(4).all(|p| p == [100, 50, 25, 255]), "{:?}", &flat[..4]);
        // A transparent picture reads as over black, and opaque.
        let mut clear = vec![0u8; 8 * 8 * 4];
        blurred_copy(&mut clear, 8, 8);
        assert!(clear.chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
        // One white column spreads sideways and is dimmed.
        let (w, h) = (21u32, 5u32);
        let mut line = [0u8, 0, 0, 255].repeat((w * h) as usize);
        for y in 0..h {
            let o = ((y * w + 10) * 4) as usize;
            line[o..o + 3].copy_from_slice(&[255, 255, 255]);
        }
        blurred_copy(&mut line, w, h);
        let at = |x: u32| line[((2 * w + x) * 4) as usize];
        assert!(at(10) > 0 && at(10) < 128, "{}", at(10));
        assert!(at(7) > 0, "three pixels away it is still lit");
        assert_eq!(at(0), 0, "ten pixels away the blur does not reach");
    }

    /// A `w` x `h` PNG: green columns left of x 30, blue from `w - 30`, red between.
    fn banded_png(w: u32, h: u32) -> Vec<u8> {
        let mut bgra: Vec<u8> = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..h {
            for x in 0..w {
                bgra.extend_from_slice(match x {
                    x if x < 30 => &[0, 255, 0, 255],
                    x if x >= w - 30 => &[255, 0, 0, 255],
                    _ => &[0, 0, 255, 255],
                });
            }
        }
        crate::screenshot::win::encode_png(w, h, &bgra).expect("a PNG in memory")
    }

    #[test]
    fn art_paint_whole_shows_the_left_edge_over_a_dark_band() {
        let mut r = renderer();
        let png = banded_png(160, 90);
        let area = Rect { x: 0.0, y: 0.0, w: 196.0, h: 196.0 };
        let px = painted(&mut r, (196.0, 196.0), |r| {
            r.paint_art(area, radius::COVER, Some(&png), true).unwrap()
        });
        // The whole frame: the green left band at the cover's left edge, the blue one at the right.
        let left = rgb_at(&px, 1.0, 4.0, 98.0);
        assert!(near_rgb(left, 0x00FF00, 24), "{left:06X}");
        assert!(near_rgb(rgb_at(&px, 1.0, 192.0, 98.0), 0x0000FF, 24));
        // Above the frame: the blurred copy of the red middle at half brightness, opaque.
        let band = rgb_at(&px, 1.0, 98.0, 20.0);
        assert!(near_rgb(band, 0x800000, 16), "{band:06X}");
        assert_eq!(px.alpha(98, 20), 255.0);
    }

    #[test]
    fn art_paint_crop_still_crops_a_wide_picture() {
        let mut r = renderer();
        let png = banded_png(160, 90);
        let area = Rect { x: 0.0, y: 0.0, w: 44.0, h: 44.0 };
        let px = painted(&mut r, (44.0, 44.0), |r| {
            r.paint_art(area, radius::ART, Some(&png), false).unwrap()
        });
        // The middle fills the square: red at the left edge and at the top, full brightness.
        assert!(near_rgb(rgb_at(&px, 1.0, 2.0, 22.0), 0xFF0000, 24));
        assert!(near_rgb(rgb_at(&px, 1.0, 22.0, 3.0), 0xFF0000, 24));
    }

    #[test]
    fn art_paint_whole_lets_a_square_cover_fill_the_square() {
        let mut r = renderer();
        let png = banded_png(96, 96);
        let area = Rect { x: 0.0, y: 0.0, w: 196.0, h: 196.0 };
        let px = painted(&mut r, (196.0, 196.0), |r| {
            r.paint_art(area, radius::COVER, Some(&png), true).unwrap()
        });
        // No band: the picture itself reaches the top and the left edge.
        assert!(near_rgb(rgb_at(&px, 1.0, 98.0, 4.0), 0xFF0000, 24));
        assert!(near_rgb(rgb_at(&px, 1.0, 4.0, 98.0), 0x00FF00, 24));
    }

    #[test]
    fn art_paint_whole_holds_at_150_percent_in_a_smaller_box() {
        let mut r = renderer();
        r.scale = 1.5;
        let png = banded_png(160, 90);
        let area = Rect { x: 0.0, y: 0.0, w: 150.0, h: 150.0 };
        let px = painted(&mut r, (150.0, 150.0), |r| {
            r.paint_art(area, radius::COVER, Some(&png), true).unwrap()
        });
        assert!(near_rgb(rgb_at(&px, 1.5, 3.0, 75.0), 0x00FF00, 24), "whole: the left band at the left edge");
        assert!(near_rgb(rgb_at(&px, 1.5, 75.0, 12.0), 0x800000, 16), "the dimmed copy above it");
    }

    #[test]
    fn art_music_page_shows_a_wide_cover_whole() {
        let mut r = renderer();
        let view = leak(View::Panel(Page::Media));
        let media = leaked(MediaInfo {
            title: "Video".into(),
            artist: "Channel".into(),
            playing: true,
            art: Some(banded_png(160, 90)),
            source_app: "chrome.exe".into(),
            session_key: 0,
            can_seek: false,
        });
        let s = shape_for(Style::Pill, ShapeKind::Panel);
        let dip = (s.x + s.w + 24.0, s.y + s.h + 24.0);
        let art = crate::ui::panel_layout::media_panel_layout(s, false).art;
        let px = with_frame_tweaked(
            None,
            None,
            None,
            1.0,
            |f| {
                f.view = view;
                f.page = Page::Media;
                f.media = Some(media);
            },
            |frame| {
                r.palette = frame.palette;
                painted(&mut r, dip, |r| r.paint_island(Style::Pill, s, frame).unwrap())
            },
        );
        // Whole frame: the green left band sits at the cover's left edge (cropped would be red).
        let left = rgb_at(&px, 1.0, art.x + 4.0, art.y + art.h / 2.0);
        assert!(near_rgb(left, 0x00FF00, 24), "{left:06X}");
    }

    /// Every mascot in both 3D looks on the closed island, a row each: Solid,
    /// Tembus over a light wallpaper, frost and smoke glass, Jadi muka and the
    /// shrunk pill, as `target/mascot3d/island-<percent>.png`.
    #[test]
    #[ignore = "writes picture sheets to target/mascot3d"]
    fn mascot3d_island_sheet() {
        use crate::theme::{CatAccessory, Mascot, MascotLook};
        use crate::ui::geometry::{EYES_H, EYES_W};
        use crate::ui::mascot3d::{Status, status};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/mascot3d");
        std::fs::create_dir_all(&dir).unwrap();
        let robot = Some(RobotFrame { expr: Expr::Idle, pose: Pose::default() });
        for scale in [1.0f32, 2.0] {
            let mut r = renderer();
            r.scale = scale;
            // One cell: the island and a little of what is round it.
            let (cw, ch) = ((214.0 * scale) as usize, (56.0 * scale) as usize);
            let mut rows = Vec::new();
            for (mascot, accessory) in Mascot::ALL.iter().zip([CatAccessory::None, CatAccessory::Scarf, CatAccessory::Crown, CatAccessory::Glasses]) {
                for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
                    let look = CatLook { mascot: *mascot, accessory, style, ..CatLook::default() };
                    let mut cell = |s: ShapeRect, fill: f32, behind: u32, glass: Option<GlassFrame>, tweak: &dyn Fn(&mut Frame)| {
                        r.set_backdrop(glass.is_some().then(|| Arc::new(flat_backdrop(behind, 8, 1))));
                        let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 24.0);
                        let px = with_frame_tweaked(None, Some("14:32".into()), robot, fill, |f| {
                            f.cat = look;
                            f.glass = glass;
                            tweak(f);
                        }, |frame| {
                            r.palette = frame.palette;
                            r.cat.set(frame.cat);
                            painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
                        });
                        let px = over(&px, behind);
                        let x0 = ((s.x + s.w / 2.0 - 107.0) * scale) as usize;
                        let mut out = Vec::new();
                        for y in 0..ch.min(px.h) {
                            let at = (y * px.w + x0) * 4;
                            out.extend_from_slice(&px.bgra[at..at + cw * 4]);
                        }
                        out.resize(cw * ch * 4, 0x40);
                        out
                    };
                    let s = shape(Style::Notch, 190.0, 34.0);
                    let eyes = shape(Style::Notch, EYES_W, EYES_H);
                    let mut ready = 0;
                    let row = loop {
                        let row = [
                            cell(s, 1.0, 0x26303A, None, &|_| {}),
                            cell(s, 0.3, 0xE9E4DA, None, &|_| {}),
                            cell(s, 1.0, 0xE9E4DA, Some(GlassFrame { small_worst: 0xE9E4DA, ..on_glass(1.0, 0.25) }), &|_| {}),
                            cell(s, 1.0, 0x26303A, Some(GlassFrame { small_worst: 0x26303A, ..on_smoke(1.0, 0.3) }), &|_| {}),
                            cell(s, 1.0, 0x26303A, None, &|f| face_frame(View::Idle, look)(f)),
                            cell(eyes, 1.0, 0x26303A, None, &|f| (f.eyes, f.peek_mix) = (true, 1.0)),
                        ];
                        match status() {
                            // The first ready row may have begun without the shapes.
                            Status::Ready if ready > 0 => break row,
                            Status::Ready => ready += 1,
                            Status::Unsupported => return eprintln!("skipped: no hardware GPU"),
                            _ => std::thread::sleep(std::time::Duration::from_millis(10)),
                        }
                    };
                    rows.push(row);
                }
            }
            let mut sheet = Vec::new();
            for row in &rows {
                for y in 0..ch {
                    for cell in row {
                        sheet.extend_from_slice(&cell[y * cw * 4..(y + 1) * cw * 4]);
                    }
                }
            }
            let (w, h) = ((cw * rows[0].len()) as u32, (ch * rows.len()) as u32);
            let png = crate::screenshot::win::encode_png(w, h, &sheet).expect("a PNG");
            std::fs::write(dir.join(format!("island-{}.png", scale * 100.0)), png).unwrap();
        }
    }

    thread_local! {
        /// How long the last `story_frame` painted, without what it does with
        /// the pixels.
        static PAINTING: std::cell::Cell<std::time::Duration> = const { std::cell::Cell::new(std::time::Duration::ZERO) };
    }

    /// The idle island with `story` at `beat` as the app paints it, `behind` it
    /// one colour, cut to `crop` dip; `None` while the 3D shapes are not ready.
    #[allow(clippy::too_many_arguments)]
    fn story_frame(
        r: &mut Renderer,
        story: crate::ui::play::trigger::Story,
        look: CatLook,
        (style, w, h): (Style, f32, f32),
        beat: Beat,
        clock: bool,
        fill: f32,
        behind: u32,
        crop: Rect,
    ) -> Option<Px> {
        use crate::ui::play::stories;
        let stage = stories::Stage::idle(style, shape(style, w, h), beat, look, clock);
        shot_frame(r, stories::shot(story, &stage), look, (style, w, h), beat, clock, fill, behind, crop)
    }

    /// `story_frame` of any `shot`.
    #[allow(clippy::too_many_arguments)]
    fn shot_frame(
        r: &mut Renderer,
        shot: Shot,
        look: CatLook,
        (style, w, h): (Style, f32, f32),
        beat: Beat,
        clock: bool,
        fill: f32,
        behind: u32,
        crop: Rect,
    ) -> Option<Px> {
        use crate::ui::mascot3d::{Status, status};
        let s = shape(style, w, h);
        let play = PlayFrame::of(shot, beat);
        let robot = Some(RobotFrame { expr: Expr::Idle, pose: Pose::default() });
        r.cat.set(look);
        let clock = clock.then(|| "14:01".to_owned());
        let px = with_frame_tweaked(Some(play), clock, robot, fill, |f| f.cat = look, |frame| {
            painted(r, (crate::ui::geometry::WINDOW_W, crop.y + crop.h), |r| {
                let from = Instant::now();
                r.paint_island(style, s, frame).unwrap();
                // Direct2D draws most of it only now.
                unsafe { r.target.as_ref().unwrap().rt.Flush(None, None) }.unwrap();
                PAINTING.set(from.elapsed());
            })
        });
        // A moment without a mascot asks for nothing.
        if look.style.is_3d() && !matches!(status(), Status::Ready | Status::Off) {
            return None;
        }
        let px = over(&px, behind);
        let at = |v: f32| (v * r.scale).round() as usize;
        let (x, y, cw, ch) = (at(crop.x), at(crop.y), at(crop.w), at(crop.h));
        let rows = (y..y + ch).flat_map(|j| &px.bgra[(j * px.w + x) * 4..(j * px.w + x + cw) * 4]);
        Some(Px { w: cw, h: ch, bgra: rows.copied().collect() })
    }

    /// Energy Saver or a panel in the middle of a 3D story: everything fades
    /// by a frame's step, and the slot's head comes back solid, in every
    /// frame it shows in.
    #[test]
    fn a_3d_story_cut_short_eases_home() {
        use crate::theme::{Mascot, MascotLook};
        use crate::ui::play::stories::{self, Slot, Stage, fades_by_frames, ready_in, wind_down_frames};
        use crate::ui::play::trigger::{ALL, Story};
        let size = (Style::Notch, 190.0, 34.0);
        let one = |story: Story| {
            let mut r = renderer();
            for (part, style) in [(0.3, MascotLook::BuluAsli), (0.5, MascotLook::LampuTidur), (0.7, MascotLook::BuluAsli)] {
                let look = CatLook { mascot: story.mascot(), style, ..CatLook::default() };
                let stage = |beat| Stage::idle(size.0, shape(size.0, size.1, size.2), beat, look, true);
                let frames = wind_down_frames(story, story.secs() * part, 0.0, |beat| stories::shot(story, &stage(beat)));
                if let Err(why) = fades_by_frames(&frames) {
                    panic!("{story:?} {style:?} cut at {part}: {why}");
                }
                for (ms, beat, shot) in &frames {
                    let alpha = match shot.slot {
                        Slot::App => 1.0,
                        Slot::Story(m) => m.alpha,
                        Slot::Empty => 0.0,
                    };
                    if alpha < 0.3 {
                        continue;
                    }
                    let mut slot = stage(*beat).room().robot.expect("a slot");
                    // Where a head that walks is.
                    if let Slot::Story(m) = shot.slot {
                        (slot.x, slot.y) = (slot.x + m.dx, (slot.y + m.dy).max(0.0));
                    }
                    let mut paint = |look| story_frame(&mut r, story, look, size, *beat, true, 1.0, 0x5B6470, slot);
                    let flat = paint(CatLook { style: MascotLook::Datar, ..look }).expect("flat");
                    // Too little of a head still down in the floor to tell by:
                    // the rest is the island and what is behind it.
                    let (island, behind) = (&flat.bgra[..3], [0x70, 0x64, 0x5B]);
                    let head = flat.bgra.chunks_exact(4).filter(|px| px[..3] != *island && px[..3] != behind).count();
                    if head * 8 < flat.w * flat.h {
                        continue;
                    }
                    let Some(solid) = once_ready(|| paint(look)) else { return };
                    let solid = solid.expect("drawn when ready");
                    // The shading of a solid head takes more colours; an empty
                    // slot has fewer.
                    let colours = |px: &Px| px.bgra.chunks_exact(4).collect::<std::collections::HashSet<_>>().len();
                    let (a, b) = (colours(&solid), colours(&flat));
                    assert!(a > b, "{story:?} {style:?} cut at {part} +{ms} ms: {a} colours, flat {b}");
                }
            }
        };
        std::thread::scope(|s| {
            for &m in Mascot::ALL {
                s.spawn(move || ALL.into_iter().filter(|s| s.mascot() == m && ready_in(*s, MascotLook::BuluAsli)).for_each(one));
            }
        });
    }

    /// The signs beside a story's head (thinking dots, a note, z, a heart)
    /// are the flat ones in the 3D looks too.
    #[test]
    fn a_3d_storys_head_keeps_its_signs() {
        use crate::theme::MascotLook;
        use crate::ui::play::stories::{self, Slot, Stage, ready_in};
        use crate::ui::play::trigger::{ALL, Story};
        let size = (Style::Notch, 190.0, 34.0);
        let crop = Rect { x: crate::ui::geometry::WINDOW_W / 2.0 - 150.0, y: 0.0, w: 300.0, h: 130.0 };
        fn heads(draw: &mut Draw, f: &mut dyn FnMut(&mut Expr)) {
            match draw {
                Draw::Head { shot, .. } => f(&mut shot.expr),
                Draw::Group { items, .. } | Draw::Clipped { items, .. } => items.iter_mut().for_each(|d| heads(d, f)),
                _ => {}
            }
        }
        fn faces(shot: &mut Shot, f: &mut dyn FnMut(&mut Expr)) {
            if let Slot::Story(m) = &mut shot.slot {
                f(&mut m.expr);
            }
            shot.parts.iter_mut().for_each(|p| heads(&mut p.draw, f));
        }
        let one = |story: Story| {
            let mut r = renderer();
            r.scale = 2.0;
            let flat = CatLook { mascot: story.mascot(), style: MascotLook::Datar, ..CatLook::default() };
            let at = |t: f32| {
                let beat = Beat { spread: 1.0, alpha: 1.0, t, cut_at: None };
                (beat, stories::shot(story, &Stage::idle(size.0, shape(size.0, size.1, size.2), beat, flat, true)))
            };
            // The middle moment of each face with a sign.
            let mut signed: Vec<(Expr, Vec<f32>)> = Vec::new();
            for t in (0..(story.secs() * 20.0) as u32).map(|i| i as f32 / 20.0) {
                faces(&mut at(t).1, &mut |e| {
                    if matches!(e, Expr::Music | Expr::Sing | Expr::Think | Expr::Sleep | Expr::Wave) {
                        match signed.iter_mut().find(|(s, _)| s == e) {
                            Some((_, ts)) => ts.push(t),
                            None => signed.push((*e, vec![t])),
                        }
                    }
                });
            }
            for (expr, ts) in signed {
                let (beat, shot) = at(ts[ts.len() / 2]);
                let mut paint = |shot, look| shot_frame(&mut r, shot, look, size, beat, true, 1.0, 0x5B6470, crop);
                let with = paint(shot.clone(), flat).expect("flat");
                let mut plain = shot;
                faces(&mut plain, &mut |e| *e = Expr::Idle);
                let without = paint(plain, flat).expect("flat");
                // The cream of the sign on what is there without it.
                let cream = |px: &[u8]| px[..3].iter().zip([0xE4u8, 0xED, 0xF4]).all(|(a, b)| a.abs_diff(b) < 40);
                let signs: Vec<usize> = (0..with.w * with.h).map(|i| i * 4).filter(|&i| cream(&with.bgra[i..]) && !cream(&without.bgra[i..])).collect();
                assert!(!signs.is_empty(), "{story:?} {expr:?} at {} s: no sign to look for", beat.t);
                for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
                    let look = CatLook { style, ..flat };
                    let stage = Stage::idle(size.0, shape(size.0, size.1, size.2), beat, look, true);
                    let Some(solid) = once_ready(|| paint(stories::shot(story, &stage), look)) else { return };
                    let solid = solid.expect("drawn when ready");
                    let kept = signs.iter().filter(|&&i| cream(&solid.bgra[i..])).count();
                    assert_eq!(kept, signs.len(), "{story:?} {style:?} {expr:?} at {} s", beat.t);
                }
            }
        };
        std::thread::scope(|s| {
            let all: Vec<_> = ALL.into_iter().filter(|s| ready_in(*s, MascotLook::BuluAsli)).map(|story| (story, s.spawn(move || one(story)))).collect();
            let lost: Vec<_> = all.into_iter().filter_map(|(story, t)| t.join().is_err().then_some(story)).collect();
            assert!(lost.is_empty(), "{lost:?} lose a sign");
        });
    }

    /// Every frame of the 3D stories, 20 a second at 200%, in the three looks,
    /// as `target/mascot3d/stories/<story>-<look>/0000.png` and up.
    /// `VALE_STORY=SyalEkor` writes that story alone.
    #[test]
    #[ignore = "writes pictures to target/mascot3d/stories"]
    fn mascot3d_story_frames() {
        use crate::theme::MascotLook;
        use crate::ui::mascot3d::{Status, status};
        use crate::ui::play::{state::Play, stories::ready_in, trigger::ALL};
        let only = std::env::var("VALE_STORY").ok();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/mascot3d/stories");
        let crop = Rect { x: crate::ui::geometry::WINDOW_W / 2.0 - 150.0, y: 0.0, w: 300.0, h: 130.0 };
        let write = &|story: crate::ui::play::trigger::Story, style: MascotLook, file: &str| {
            let dir = dir.join(format!("{story:?}-{file}"));
            std::fs::create_dir_all(&dir).unwrap();
            let look = CatLook { mascot: story.mascot(), style, ..CatLook::default() };
            let mut r = renderer();
            r.scale = 2.0;
            let start = Instant::now();
            let mut i = 0;
            while i as f32 / 20.0 <= story.secs() {
                let beat = Play::start(story, start).beat(start + std::time::Duration::from_secs_f32(i as f32 / 20.0));
                let Some(px) = story_frame(&mut r, story, look, (Style::Notch, 190.0, 34.0), beat, true, 1.0, 0x5B6470, crop) else {
                    assert_ne!(status(), Status::Unsupported);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    continue;
                };
                let png = crate::screenshot::win::encode_png(px.w as u32, px.h as u32, &px.bgra).expect("a PNG");
                std::fs::write(dir.join(format!("{i:04}.png")), png).unwrap();
                i += 1;
            }
        };
        for story in ALL {
            if !ready_in(story, MascotLook::BuluAsli) || only.as_ref().is_some_and(|o| *o != format!("{story:?}")) {
                continue;
            }
            std::thread::scope(|s| {
                for (style, file) in [(MascotLook::Datar, "datar"), (MascotLook::BuluAsli, "bulu"), (MascotLook::LampuTidur, "lampu")] {
                    s.spawn(move || write(story, style, file));
                }
            });
        }
    }

    /// A whole frame of each story at 100% and 200% in the three looks,
    /// painted as the app paints it, 20 moments a second. Run it as `mascot3d_speed`.
    #[test]
    #[ignore = "measures; run alone in release"]
    fn mascot3d_story_frame_speed() {
        use crate::theme::MascotLook;
        use crate::ui::play::{state::Play, stories::ready_in, trigger::ALL};
        println!("{:<13} {:<10} {:>5} {:>7} {:>7} {:>7}", "whole frame", "look", "scale", "median", "p95", "most");
        let crop = Rect { x: 0.0, y: 0.0, w: 1.0, h: 130.0 };
        for story in ALL.into_iter().filter(|s| ready_in(*s, MascotLook::BuluAsli)) {
            for (style, scale) in [MascotLook::Datar, MascotLook::BuluAsli, MascotLook::LampuTidur].into_iter().flat_map(|l| [(l, 1.0), (l, 2.0)]) {
                let look = CatLook { mascot: story.mascot(), style, ..CatLook::default() };
                let mut r = renderer();
                r.scale = scale;
                let start = Instant::now();
                let mut took = Vec::new();
                for i in 0..(story.secs() * 20.0) as u32 {
                    let beat = Play::start(story, start).beat(start + std::time::Duration::from_secs_f32(i as f32 / 20.0));
                    let mut paint = || {
                        let px = story_frame(&mut r, story, look, (Style::Notch, 190.0, 34.0), beat, true, 1.0, 0x5B6470, crop);
                        px.map(|_| PAINTING.get().as_secs_f64() * 1000.0)
                    };
                    // The flat look never gets the 3D shapes ready.
                    if i == 0 && style.is_3d() && once_ready(&mut paint).is_none() {
                        return;
                    }
                    took.push(paint().expect("ready"));
                }
                took.sort_by(f64::total_cmp);
                let at = |k: usize| took[k * (took.len() - 1) / 100];
                println!("{:<13} {:<10} {:>4}% {:>7.2} {:>7.2} {:>7.2}", format!("{story:?}"), style.name(), scale * 100.0, at(50), at(95), at(100));
            }
        }
    }

    /// Eight moments of every 3D story in the three looks, on the Pill, at
    /// 100%, without the clock, on Tembus and in other coats, as
    /// `target/mascot3d/stories/<story>-<case>.png`. `VALE_STORY` as above.
    #[test]
    #[ignore = "writes pictures to target/mascot3d/stories"]
    fn mascot3d_story_cases() {
        use crate::theme::{CatAccessory, CatColor, MascotLook, OctopusColor};
        use crate::ui::mascot3d::{Status, status};
        use crate::ui::play::{state::Play, stories::ready_in, trigger::ALL};
        let only = std::env::var("VALE_STORY").ok();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/mascot3d/stories");
        std::fs::create_dir_all(&dir).unwrap();
        let crop = Rect { x: crate::ui::geometry::WINDOW_W / 2.0 - 120.0, y: 0.0, w: 240.0, h: 110.0 };
        let plain = CatLook::default();
        let other = CatLook { color: CatColor::Calico, octopus: OctopusColor::Blue, accessory: CatAccessory::Scarf, ..plain };
        let dark = CatLook { color: CatColor::Black, octopus: OctopusColor::Purple, accessory: CatAccessory::Headphone, ..plain };
        let start = Instant::now();
        for story in ALL {
            if !ready_in(story, MascotLook::BuluAsli) || only.as_ref().is_some_and(|o| *o != format!("{story:?}")) {
                continue;
            }
            for (case, style, scale, clock, fill, look) in [
                ("pill", Style::Pill, 2.0, true, 1.0, plain),
                ("noclock", Style::Notch, 2.0, false, 1.0, plain),
                ("notch-100", Style::Notch, 1.0, true, 1.0, plain),
                ("pill-100", Style::Pill, 1.0, false, 1.0, plain),
                ("tembus", Style::Notch, 2.0, true, 0.4, plain),
                ("coat", Style::Notch, 2.0, true, 1.0, other),
                ("dark", Style::Pill, 2.0, true, 1.0, dark),
            ] {
                let clock = clock || story.needs_clock();
                let mut r = renderer();
                r.scale = scale;
                let mut sheet = Vec::new();
                for look3 in [MascotLook::Datar, MascotLook::BuluAsli, MascotLook::LampuTidur] {
                    let look = CatLook { mascot: story.mascot(), style: look3, ..look };
                    let cells: Vec<Px> = (1..=8)
                        .map(|i| loop {
                            let t = std::time::Duration::from_secs_f32(story.secs() * i as f32 / 9.0);
                            let beat = Play::start(story, start).beat(start + t);
                            if let Some(px) = story_frame(&mut r, story, look, (style, 190.0, 34.0), beat, clock, fill, 0x8FA6B8, crop) {
                                break px;
                            }
                            assert_ne!(status(), Status::Unsupported);
                            std::thread::sleep(std::time::Duration::from_millis(10));
                        })
                        .collect();
                    // Two rows of four.
                    for row in cells.chunks(4) {
                        for y in 0..row[0].h {
                            row.iter().for_each(|c| sheet.extend_from_slice(&c.bgra[y * c.w * 4..(y + 1) * c.w * 4]));
                        }
                    }
                }
                let w = (4.0 * crop.w * scale) as u32;
                let png = crate::screenshot::win::encode_png(w, sheet.len() as u32 / 4 / w, &sheet).expect("a PNG");
                std::fs::write(dir.join(format!("{story:?}-{case}.png")), png).unwrap();
            }
        }
    }

    /// The flat mascots as they were before the 3D looks, kept as raw pixels
    /// in `target/mascot-baseline`: every coat, face and blink, every
    /// accessory and every story, byte for byte. `VALE_BASELINE=write` writes
    /// them, else they are read and compared.
    #[test]
    #[ignore = "needs target/mascot-baseline, written on this PC"]
    fn datar_is_unchanged() {
        use crate::theme::{CatAccessory, CatColor, CorgiColor, FalkColor, Mascot, OctopusColor};
        use crate::ui::play::state::Play;
        use crate::ui::play::stories;
        use crate::ui::play::trigger::Story;

        let write = std::env::var("VALE_BASELINE").is_ok_and(|v| v == "write");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/mascot-baseline");
        if write {
            std::fs::create_dir_all(&dir).unwrap();
        } else {
            assert!(dir.is_dir(), "no baseline: run with VALE_BASELINE=write on the commit before the change");
        }
        let check = |case: String, px: &Px| {
            let file = dir.join(format!("{case}.bgra"));
            if write {
                std::fs::write(&file, &px.bgra).unwrap();
            } else {
                let was = std::fs::read(&file).unwrap_or_else(|e| panic!("{case}: {e}"));
                assert!(was == px.bgra, "{case} differs from the baseline");
            }
        };

        let cat = CatLook::default();
        let mut coats = Vec::new();
        coats.extend(CatColor::ALL.iter().map(|&c| (c.name(), CatLook { color: c, ..cat })));
        coats.extend(FalkColor::ALL.iter().map(|&c| (c.name(), CatLook { mascot: Mascot::Falk, falk: c, ..cat })));
        coats.extend(OctopusColor::ALL.iter().map(|&c| (c.name(), CatLook { mascot: Mascot::Octopus, octopus: c, ..cat })));
        coats.extend(CorgiColor::ALL.iter().map(|&c| (c.name(), CatLook { mascot: Mascot::Corgi, corgi: c, ..cat })));

        let mut r = renderer();
        r.scale = 1.0;
        for size in [26.0f32, 96.0] {
            // Room for the extras beside the head.
            let pad = (size * 0.3).ceil();
            let area = Rect { x: pad, y: pad, w: size, h: size };
            let mut head = |look: CatLook, expr: Expr, blink: bool| {
                painted(&mut r, (size + 2.0 * pad, size + 2.0 * pad), |r| {
                    let rt: ID2D1RenderTarget = r.target.as_ref().unwrap().rt.cast().unwrap();
                    let brush = unsafe { rt.CreateSolidColorBrush(&color(0, 1.0), None) }.unwrap();
                    r.robot.paint(&rt, &brush, area, expr, Pose { blink, ..Pose::default() }, 1.0, look);
                })
            };
            for &(coat, look) in &coats {
                let mascot = look.mascot.name();
                for expr in Expr::ALL {
                    for blink in [false, true] {
                        check(format!("{mascot}-{coat}-{expr:?}-{blink}-{size}"), &head(look, expr, blink));
                    }
                }
            }
            for &mascot in Mascot::ALL {
                for &accessory in CatAccessory::ALL {
                    let look = CatLook { mascot, accessory, ..cat };
                    let case = format!("{}-wears-{}-{size}", mascot.name(), accessory.name());
                    check(case, &head(look, Expr::Idle, false));
                }
            }
        }

        const STORIES: [Story; 13] = [
            Story::PetakUmpet,
            Story::BantalAngka,
            Story::PianoEkor,
            Story::SyalEkor,
            Story::PenasaranJam,
            Story::PelukPulau,
            Story::Bungee,
            Story::Kelelawar,
            Story::MalingAngka,
            Story::TerbangKeliling,
            Story::Zoomies,
            Story::AmbilAngka,
            Story::PantatLubang,
        ];
        let s = shape(Style::Notch, 190.0, 34.0);
        let dip = (crate::ui::geometry::WINDOW_W, s.y + s.h + 120.0);
        let robot = Some(RobotFrame { expr: Expr::Idle, pose: Pose::default() });
        let start = Instant::now();
        for story in STORIES {
            let look = CatLook { mascot: story.mascot(), ..cat };
            r.cat.set(look);
            for i in 0..20 {
                let t = story.secs() * i as f32 / 19.0;
                let beat = Play::start(story, start).beat(start + std::time::Duration::from_secs_f32(t));
                let stage = stories::Stage::idle(Style::Notch, s, beat, look, true);
                let play = PlayFrame::of(stories::shot(story, &stage), beat);
                let px = with_frame_all(Some(play), Some("14:01".into()), robot, 1.0, |frame| {
                    painted(&mut r, dip, |r| r.paint_island(Style::Notch, s, frame).unwrap())
                });
                check(format!("{story:?}-{i:02}"), &px);
            }
        }
    }
}
