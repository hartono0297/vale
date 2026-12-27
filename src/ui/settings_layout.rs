//! Layout of the settings window in logical pixels (96 DPI): where each card,
//! text and control of a section goes, and what a click on it means. Pure,
//! so it is tested in both languages; `settings.rs` only draws what it says.
//!
//! Text widths come from a `Measure`: DirectWrite in the window, a
//! deliberately generous estimate in tests. Controls are sized to their
//! labels and pushed to the right edge of their card; row labels take the
//! space left over, so the tests check that the labels fit with the estimate.

use super::notch_colour::effective_style;
use crate::arrange::{ArrangeSettings, Dir, MAX_TEMPLATES, Node};
use crate::calendar::CalStatus;
use crate::claude::install::HookState;
use crate::cli::Shell;
use crate::cli_folders::CliStart;
use crate::clipboard::store::{ITEMS_STEP, MAX_ITEMS, MIN_ITEMS};
use crate::config::{
    AfterCapture, ClipboardSettings, DISK_WARN_RANGE, GlassPart, NotchFill, NotchMonitor, NotchStyle,
    NotifSettings, OpenMode, RAM_WARN_RANGE, SHOT_SECS_RANGE, ScreenshotSettings, ShotIgnore,
    ShotTool, Style, ToastStyle, UiFont,
};
use crate::hotkey::{Hotkey, HotkeyId, Hotkeys};
use crate::i18n::{
    Key, Lang, short_date, text, tr_offer, tr_progress, tr_used, update_available, update_downloading,
    update_installed, version_label, video_estimate_line,
};
use crate::model::{Page, PomoField};
use crate::notif::store::{CAP_STEP, MAX_CAP as NOTIF_MAX, MIN_CAP as NOTIF_MIN};
use crate::pages::PanelPages;
use crate::pomodoro::{self, PomoSettings};
use crate::theme::{
    Accent, CatAccessory, CatColor, Coat, CorgiColor, FalkColor, Mascot, MascotLook, MascotPlay,
    OctopusColor, Surface, WindowTheme,
};
use crate::tiles::{CustomKind, MAX_CUSTOM, MAX_SHOWN, ShortcutTiles, Tile, TileGroup, group};
use crate::ui::glass::{
    GLASS_BLUR_MAX, GLASS_BLUR_MIN, GLASS_TINT_MAX, GLASS_TINT_MIN,
};
use crate::ui::geometry::{
    NOTCH_H_DEFAULT, NOTCH_H_MAX, NOTCH_H_MIN, NOTCH_W_DEFAULT, NOTCH_W_MAX, NOTCH_W_MIN,
};
use crate::ui::icons::Icon;
use crate::ui::settings::TransferView;
use crate::ui::tooltip::{KeyHint, Tip};
use crate::ui::robot::{Motion, SLEEP_MAX, SLEEP_MIN};
use crate::model::RecSources;
use crate::recorder::Source;
use crate::screenrec::plan::{estimate_mib_per_minute, output_size};
use crate::recorder::prefs::{RecordingPrefs, VideoQuality, folder_label as rec_folder_label};
use crate::captions::prefs::CaptionPrefs;
use crate::transcribe::catalog::{self, ENGINE, MODELS, Model, VAD, mb};
use crate::transcribe::download::Progress;
use crate::transcribe::prefs::{TrLang, TranscriptPrefs};
use crate::widgets::prefs::{FullscreenRule, WidgetLayer, WidgetPrefs};
use crate::widgets::sticky::can_add;

pub use super::geometry::Rect;

/// The smallest client area the window can have (the window's minimum
/// track size); a bigger window lays out against its real client size
/// (`layout_in`).
pub const CLIENT_W: f32 = 720.0;
pub const CLIENT_H: f32 = 520.0;
/// The content column stops growing here and is centred in the space beside
/// the sidebar.
const MAX_CONTENT_W: f32 = 760.0;
pub const SIDEBAR_W: f32 = 184.0;
const PAD: f32 = 24.0;
const CARD_GAP: f32 = 12.0;
pub const ROW_H: f32 = 52.0;

// Studio radius scale (docs/design/studio-ui.html): card 14, control 10
// (segmented track, sidebar item, text field), the segment inside a track 8,
// and chips, buttons, toggles and stepper buttons fully rounded. `FULL` is
// clamped to half the shape's height when drawn.
pub const CARD_RADIUS: f32 = 14.0;
pub const CONTROL_RADIUS: f32 = 10.0;
pub const SEGMENT_RADIUS: f32 = 8.0;
pub const FULL_RADIUS: f32 = 999.0;

/// Horizontal padding inside a card.
const INSET: f32 = 16.0;
/// The column at the minimum client size (what the tests measure against).
#[cfg(test)]
const CONTENT_X: f32 = SIDEBAR_W + PAD;
#[cfg(test)]
const CONTENT_W: f32 = CLIENT_W - CONTENT_X - PAD;
const TITLE_Y: f32 = 20.0;
const TITLE_H: f32 = 32.0;
const FIRST_CARD_Y: f32 = TITLE_Y + TITLE_H + 16.0;
/// A section taller than the window scrolls under the title, from here down.
pub const VIEW_TOP: f32 = TITLE_Y + TITLE_H + 8.0;
/// One wheel notch scrolls one row.
const WHEEL_STEP: f32 = ROW_H;
/// The fade at the top of a scrolled section's viewport: from under the
/// title down to where a section's first title rests.
pub const SCROLL_FADE_H: f32 = FIRST_CARD_Y - VIEW_TOP;
/// The scrollbar thumb at the content's right edge.
const SCROLLBAR_W: f32 = 3.0;
/// Segmented controls and steppers.
pub const CONTROL_H: f32 = 28.0;
pub const BUTTON_H: f32 = 30.0;
/// Inner padding of a segmented control's track.
const SEG_PAD: f32 = 2.0;
const SEG_TEXT_PAD: f32 = 14.0;
const SEG_MIN_W: f32 = 64.0;
/// Segments share one width unless that makes the control wider than this.
const SEG_EQUAL_MAX: f32 = 280.0;
pub const TOGGLE_W: f32 = 40.0;
pub const TOGGLE_H: f32 = 22.0;
pub const SWATCH: f32 = 22.0;
const SWATCH_GAP: f32 = 10.0;
/// Swatches take clicks a little outside the circle; the selection ring
/// (a 2 px gap and a 1.5 px line) stays inside this margin.
const SWATCH_SLOP: f32 = 4.0;
pub const SWATCH_RING_GAP: f32 = 2.0;
pub const SWATCH_RING_W: f32 = 1.5;
pub const STEP_BUTTON: f32 = 28.0;
const STEP_VALUE_W: f32 = 64.0;
const BUTTON_PAD: f32 = 16.0;
const BUTTON_MIN_W: f32 = 64.0;
/// An icon-only button (the About links).
const ICON_BUTTON: f32 = 32.0;
pub const EXTERNAL_GLYPH: f32 = 16.0;
const LINK_PAD: f32 = 8.0;
/// Space taken by the glyph after a link's label.
pub const LINK_GLYPH_W: f32 = 18.0;
const GAP: f32 = 8.0;
/// A description that wraps: each further line adds this to its row.
const DESC_LINE_H: f32 = 14.0;
/// The space after a What's new point that has a "Buka" link.
const LINK_POINT_GAP: f32 = 6.0;
/// The space before a linked point that follows an unlinked line, so the taller link clears it.
const LINK_LEAD_GAP: f32 = 4.0;
/// The height of a What's new "Buka" link.
const WHATS_NEW_LINK_H: f32 = 20.0;
const LOGO: f32 = 28.0;
const NAV_X: f32 = 10.0;
const NAV_W: f32 = SIDEBAR_W - 2.0 * NAV_X;
const NAV_Y: f32 = 108.0;
/// The sidebar search field, under the logo.
const SEARCH_Y: f32 = 64.0;
const SEARCH_H: f32 = 32.0;
const NAV_H: f32 = 36.0;
const NAV_GAP: f32 = 2.0;
const PREVIEW_H: f32 = 112.0;
const FIELD_ROW_H: f32 = 44.0;
/// A text field is as tall as the buttons beside it.
const FIELD_H: f32 = BUTTON_H;
/// The uppercase label above a card (Integrations).
const EYEBROW_H: f32 = 18.0;
const EYEBROW_GAP: f32 = 8.0;
/// From what is above a section title (a card, a note, a header) to the
/// title: twice the gap between two cards, so a title reads with the card
/// under it.
const GROUP_GAP: f32 = 24.0;
/// Above and below a card's footnote (a static line under a divider).
const NOTE_PAD: f32 = 12.0;
/// Under a block that hangs below a row's text (the accessory tiles, the
/// monitor map and its list).
const BLOCK_PAD: f32 = 16.0;

/// A footnote of `lines` description lines: `NOTE_PAD`, the lines, `NOTE_PAD`.
fn note_h(lines: usize) -> f32 {
    2.0 * NOTE_PAD + 16.0 + lines.saturating_sub(1) as f32 * DESC_LINE_H
}
/// A status chip: dot, gap, text, with this padding on each side.
pub const CHIP_H: f32 = 20.0;
const CHIP_PAD: f32 = 8.0;
pub const DOT: f32 = 6.0;
const DOT_GAP: f32 = 5.0;
const ABOUT_LOGO: f32 = 64.0;
const BATTERY_RANGE: (u8, u8, u8) = (5, 50, 5);
/// The first row of a list card: its count and "Kembalikan bawaan".
const HEADER_H: f32 = 48.0;
/// A sub-header inside a card ("Tersembunyi", a group of "Tersedia").
const SUBHEAD_H: f32 = 32.0;
/// The drag handle's column: a row's label starts after it.
const GRIP_W: f32 = 28.0;
/// A page's Dock icon in the pages card, and where it and the name start
/// (from the card's left edge): icon, 10 dip gap, name.
const PAGE_ICON: f32 = 18.0;
const PAGE_ICON_X: f32 = GRIP_W + 6.0;
const PAGE_NAME_X: f32 = PAGE_ICON_X + PAGE_ICON + 10.0;
/// Padding above the own-shortcut form's first row.
const FORM_PAD: f32 = 6.0;

pub const REPO_URL: &str = "https://github.com/hartono0297/vale";
pub const GUIDE_URL: &str = "https://github.com/hartono0297/vale#setup-google-calendar";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// Umum: language, autostart, the warnings.
    General,
    /// Tampilan: the island's look (style, colours, the notch, the window).
    Appearance,
    /// Kucing: the cat's colour, accessory, motion and greeting.
    Cat,
    /// Panel: how it opens, its pages, its shortcut tiles.
    Panel,
    /// Widget: how the desktop widgets behave, and the gallery to add them.
    Widgets,
    Clipboard,
    /// Tombol pintas: the global hotkeys, each recorded by pressing it.
    Hotkeys,
    /// Fitur: the pomodoro, music, the CLI, devices, the cleaner.
    Features,
    Integrations,
    About,
}

impl Section {
    pub const ALL: [Section; 10] = [
        Section::General,
        Section::Appearance,
        Section::Cat,
        Section::Panel,
        Section::Widgets,
        Section::Clipboard,
        Section::Hotkeys,
        Section::Features,
        Section::Integrations,
        Section::About,
    ];

    pub fn key(self) -> Key {
        match self {
            Section::General => Key::SecGeneral,
            Section::Appearance => Key::SecAppearance,
            Section::Cat => Key::SecCat,
            Section::Panel => Key::SecPanel,
            Section::Widgets => Key::SecWidgets,
            Section::Clipboard => Key::SecClipboard,
            Section::Hotkeys => Key::SecHotkeys,
            Section::Features => Key::SecFeatures,
            Section::Integrations => Key::SecIntegrations,
            Section::About => Key::SecAbout,
        }
    }

    /// The section's icon in the sidebar.
    pub fn icon(self) -> Icon {
        match self {
            Section::General => Icon::Gear,
            Section::Appearance => Icon::Palette,
            Section::Cat => Icon::Cat,
            Section::Panel => Icon::Grid,
            Section::Widgets => Icon::Widgets,
            Section::Clipboard => Icon::Clipboard,
            Section::Hotkeys => Icon::Keyboard,
            Section::Features => Icon::Sparkle,
            Section::Integrations => Icon::Link,
            Section::About => Icon::Info,
        }
    }

    pub fn index(self) -> usize {
        Section::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    /// "appearance", "general", ... (also accepts the Indonesian names), for
    /// the debug `--settings` mode. "pomodoro" (a section before v3.8) is
    /// Features now.
    #[cfg(any(test, debug_assertions))]
    pub fn from_name(name: &str) -> Option<Section> {
        match name.trim().to_ascii_lowercase().as_str() {
            "general" | "umum" => Some(Section::General),
            "appearance" | "tampilan" => Some(Section::Appearance),
            "cat" | "kucing" | "mascot" | "maskot" => Some(Section::Cat),
            "panel" => Some(Section::Panel),
            "widgets" | "widget" => Some(Section::Widgets),
            "clipboard" => Some(Section::Clipboard),
            // "shortcuts" is not here: the tiles are "Pintasan".
            "hotkeys" | "tombol-pintas" | "tombolpintas" | "shortcut-keys" => {
                Some(Section::Hotkeys)
            }
            "features" | "fitur" | "pomodoro" => Some(Section::Features),
            "integrations" | "integrasi" => Some(Section::Integrations),
            "about" | "tentang" => Some(Section::About),
            _ => None,
        }
    }
}

/// The face the Kucing page's preview shows, chosen with its chips: window
/// state only, never saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CatFace {
    #[default]
    Idle,
    Happy,
    Blink,
    Sleep,
    Wave,
}

impl CatFace {
    pub const ALL: [CatFace; 5] = [
        CatFace::Idle,
        CatFace::Happy,
        CatFace::Blink,
        CatFace::Sleep,
        CatFace::Wave,
    ];

    pub fn key(self) -> Key {
        match self {
            CatFace::Idle => Key::ExprIdle,
            CatFace::Happy => Key::ExprHappy,
            CatFace::Blink => Key::ExprBlink,
            CatFace::Sleep => Key::ExprSleep,
            CatFace::Wave => Key::ExprWave,
        }
    }

    /// The face, and whether its eyes are shut for a blink.
    pub fn expr(self) -> (super::robot::Expr, bool) {
        use super::robot::Expr;
        match self {
            CatFace::Idle => (Expr::Idle, false),
            CatFace::Happy => (Expr::Happy, false),
            CatFace::Blink => (Expr::Idle, true),
            CatFace::Sleep => (Expr::Sleep, false),
            CatFace::Wave => (Expr::Wave, false),
        }
    }
}

/// Text styles; `settings.rs` maps each to a DirectWrite format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Font {
    Brand,
    Nav,
    Title,
    Label,
    Desc,
    Control,
    Value,
    AboutName,
    AboutVersion,
    /// The uppercase label above a card ("GOOGLE CALENDAR").
    Eyebrow,
}

impl Font {
    pub const ALL: [Font; 10] = [
        Font::Brand,
        Font::Nav,
        Font::Title,
        Font::Label,
        Font::Desc,
        Font::Control,
        Font::Value,
        Font::AboutName,
        Font::AboutVersion,
        Font::Eyebrow,
    ];

    /// Studio scale: the display style (DM Sans 600 upright, tight
    /// tracking) at 20 for titles and the About name and 16 for the brand,
    /// DM Sans 12 for text and 10.5 for descriptions.
    pub fn size(self) -> f32 {
        match self {
            Font::Brand => 16.0,
            Font::Title | Font::AboutName => 20.0,
            Font::Nav | Font::Label | Font::Control | Font::Value | Font::AboutVersion => 12.0,
            Font::Desc | Font::Eyebrow => 10.5,
        }
    }

    /// The display style: DM Sans 600 upright with tight (negative)
    /// tracking. The renderer reads this to pick the tracking; the face and
    /// weight are the same DM Sans as the body text.
    pub fn display(self) -> bool {
        matches!(self, Font::Brand | Font::Title | Font::AboutName)
    }

    /// CSS-style weight: 400, 500 or 600 (the weights embedded).
    pub fn weight(self) -> u16 {
        match self {
            Font::Brand | Font::Title | Font::AboutName | Font::Eyebrow => 600,
            Font::Label => 500,
            Font::Nav | Font::Desc | Font::Control | Font::Value | Font::AboutVersion => 400,
        }
    }

    /// Numbers line up (tabular figures): the stepper values.
    pub fn tabular(self) -> bool {
        self == Font::Value
    }
}

pub trait Measure {
    /// Width of `text` on one line in `font`, in logical pixels.
    fn width(&self, text: &str, font: Font) -> f32;
}

/// A generous width estimate (wider than DM Sans or the Segoe UI Variable
/// fallback draw nearly any text, the display style included), so a layout
/// that fits with it also fits on screen.
pub struct Estimate;

impl Measure for Estimate {
    fn width(&self, text: &str, font: Font) -> f32 {
        let per_char = if font == Font::Eyebrow {
            // All capitals.
            0.8
        } else if font.weight() >= 500 {
            // Medium and semibold, the display style included. Measured
            // from DMSans-600.ttf with the display style's -2.5% tracking,
            // the titles and brand take 0.45 to 0.57 em per character, and
            // the Segoe UI Variable Display semibold fallback is about as
            // wide; 0.66 leaves over 15% for wide letters (m, w) and
            // rounding.
            0.66
        } else {
            0.62
        };
        text.chars().count() as f32 * font.size() * per_char
    }
}

/// The tip of a control that has one: the icon-only buttons, the drag handle
/// and the swatches. The steppers say it with their row, the accent swatches
/// with the row's description, so those have none. The monitor map is not
/// here: its hit is shared with the list (see `monitor_tip`).
pub fn hit_tip(hit: &Hit) -> Option<Tip> {
    match hit {
        Hit::PageMove(_, d) | Hit::TileMove(_, d) => Some(Tip::named(if *d < 0 {
            Key::TipMoveUp
        } else {
            Key::TipMoveDown
        })),
        Hit::PageGrip(_) | Hit::TileGrip(_) => Some(Tip::named(Key::TipDragReorder)),
        Hit::HotkeyReset(id) => Some(Tip::named(Key::TipResetDefault).about_str(
            crate::i18n::reset_to(crate::i18n::lang(), id.default().map(|h| h.to_string())),
        )),
        Hit::WidgetAdd => Some(Tip::named(Key::StickyNew).key(KeyHint::Hotkey(HotkeyId::StickyNote))),
        Hit::WidgetCard => Some(Tip::named(Key::StickySettingsTip)),
        Hit::CountdownAdd => Some(Tip::named(Key::CountdownNew)),
        Hit::WidgetBack => Some(Tip::named(Key::SecWidgets)),
        Hit::SearchField => Some(Tip::named(Key::SearchTip)),
        Hit::SearchClear => Some(Tip::named(Key::SearchClear)),
        Hit::Repo => Some(Tip::named(Key::TipOpenBrowser)),
        Hit::Surface(v) => Some(Tip::named(surface_key(*v))),
        Hit::CatColor(v) => Some(Tip::named(cat_color_key(*v))),
        Hit::CatAccessory(v) => Some(Tip::named(accessory_key(*v))),
        Hit::MascotPlayInfo(open) => Some(Tip::named(if *open {
            Key::TipPlayInfoHide
        } else {
            Key::TipPlayInfoShow
        })),
        _ => None,
    }
}

/// The tip of a rectangle of the monitor map: the entry's name in the list.
pub fn monitor_tip(m: &MonitorRow) -> Tip {
    Tip::name_str(crate::i18n::monitor_entry(m.number, &m.name))
}

/// What a click on a control does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Nav(Section),
    Style(Style),
    Accent(Accent),
    Surface(Surface),
    /// Settings → Maskot: "Maskot" (a tile), "Gaya", "Warna" (the chosen
    /// mascot's coat) and "Aksesori" (a tile).
    Mascot(Mascot),
    MascotLook(MascotLook),
    CatColor(CatColor),
    FalkColor(FalkColor),
    OctopusColor(OctopusColor),
    CorgiColor(CorgiColor),
    CatAccessory(CatAccessory),
    /// "Ikuti kursor" and "Mengecil jadi mata".
    CatFollow,
    CatDance,
    NotchPeek,
    /// "Ubah" beside "Latar: ...": goes to Tampilan.
    CatBackdrop,
    /// "Buka" beside a point of the What's new card: `entry` indexes
    /// `whats_new::ENTRIES`, `point` the entry's points.
    WhatsNewGo { entry: usize, point: usize },
    /// A chip of the preview: which face it shows (window state).
    CatFace(CatFace),
    /// A slider: the press and the drag are handled by the window (a press
    /// jumps there, a drag follows), not as a click.
    Slider(SliderId),
    /// "Ukuran bawaan": 190 x 34 again.
    NotchReset,
    /// "Isi notch": Solid or Tembus.
    NotchFill(NotchFill),
    /// "Bagian kaca": Semua or Panel & notifikasi.
    GlassPart(GlassPart),
    /// "Warna notch": Polos, Gradasi or Jadi muka.
    NotchStyle(NotchStyle),
    /// "Monitor": a radio entry or a rectangle of the map.
    NotchMonitor(MonitorPick),
    /// "Tandai": numbers every screen for two seconds.
    NotchIdentify,
    /// "Font": DM Sans or JetBrains Mono.
    UiFont(UiFont),
    WindowMode(WindowTheme),
    Lang(Lang),
    Autostart,
    IdleClock,
    /// "Equalizer ikut irama".
    EqFollowAudio,
    /// "Di belakang jendela".
    StayBehind,
    Lyrics,
    /// "Mode buka": Hover, Hover & tetap or Klik.
    OpenMode(OpenMode),
    /// Settings -> Widget: "Tampilkan widget", "Lapisan", "Saat layar penuh",
    /// "Kunci posisi" and "Kucing ngintip".
    WidgetsShow,
    WidgetsLayer(WidgetLayer),
    WidgetsFullscreen(FullscreenRule),
    WidgetsLock,
    WidgetsPeek,
    WidgetsTilt,
    WidgetsClipFill,
    /// The (+) of a gallery card: one new empty sticky note.
    WidgetAdd,
    /// The gallery's card: opens the Catatan tempel page.
    WidgetCard,
    /// The (+) of the countdown's gallery card: one new countdown.
    CountdownAdd,
    /// The back button of the Catatan tempel page.
    WidgetBack,
    /// The magnifier in the sidebar search field (focuses the field).
    SearchField,
    /// The ✕ in the search field: clears the query.
    SearchClear,
    /// A row of the search results, by its place in the list.
    SearchResult(usize),
    /// Settings -> Tombol pintas: a row's field (click to record, again to
    /// cancel), its reset button, and "Kembalikan semua".
    HotkeyField(HotkeyId),
    HotkeyReset(HotkeyId),
    HotkeysResetAll,
    /// "Notifikasi perangkat": the plug-in and safe-to-remove notices.
    DeviceNotices,
    /// Fitur -> Rekaman: the sources choice, "Buka" (the folder in Explorer)
    /// and "Ganti" (the folder picker).
    RecSources(RecSources),
    RecFolderOpen,
    RecFolderChange,
    /// Fitur -> Rekam layar: the video quality (the size cap).
    VideoQuality(VideoQuality),
    /// Fitur -> Rekam layar: a frame rate (30 or 60).
    VideoFps(u32),
    /// Fitur -> Rekam layar: the cursor highlight and click ripples switches.
    CursorHighlight,
    ClickRipples,
    /// Fitur -> Rekaman: "Ganti" on the mic row or the PC audio row, which
    /// opens the device menu.
    RecDevice(Source),
    /// Fitur -> Rekaman: the mic echo cancellation switch.
    RecEchoCancel,
    /// Fitur -> Transkrip: the switch, the first-run offer's "Unduh" and
    /// "Pilih model lain", a model row's radio, "Unduh" and "Hapus" (by its
    /// place in `catalog::MODELS`), "Batal" of the running download, the
    /// language, the auto switch and "Buka folder".
    TranscriptEnabled,
    TranscriptOfferDownload,
    TranscriptOfferOther,
    TranscriptModel(usize),
    TranscriptDownload(usize),
    TranscriptCancel,
    TranscriptDelete(usize),
    TranscriptLang(TrLang),
    TranscriptAuto,
    TranscriptFolder,
    /// Fitur -> Caption langsung: the "Mic juga", "Caption di notch" and
    /// "Tetap jalan pakai baterai" switches.
    CaptionMic,
    CaptionNotch,
    CaptionBattery,
    /// Settings -> Fitur -> Susun: "+ Template baru", a
    /// template's "Ubah" and "Hapus", a saved arrangement's "Ganti nama"
    /// and "Hapus" (by place in their lists), and the editor's "Belah"
    /// buttons, "Gabung", "Simpan" and "Batal".
    ArrangeTemplateNew,
    ArrangeTemplateEdit(usize),
    ArrangeTemplateDelete(usize),
    ArrangeSavedRename(usize),
    ArrangeSavedDelete(usize),
    ArrangeSplit(Dir),
    ArrangeMerge,
    ArrangeEditorSave,
    ArrangeEditorCancel,
    /// "Folder awal CLI": Ikuti Explorer or Folder terakhir.
    CliStart(CliStart),
    Shell(Shell),
    /// "Maskot di notch".
    Robot,
    /// "Animasi": Penuh, Hemat, Mati.
    Motion(Motion),
    /// "Tidur setelah", one step down (−1) or up.
    RobotSleep(i32),
    /// "Animasi maskot otomatis".
    MascotPlay(MascotPlay),
    /// The info button on that row; true while the explanation is open.
    MascotPlayInfo(bool),
    /// "Tiap jam": every N hours, 0 for off.
    MascotHours(u8),
    /// "Sapaan".
    Greeting,
    /// "Pengingat tidur", the second row of the Sapaan card.
    SleepReminder,
    /// Settings → Clipboard: "Riwayat clipboard", "Jumlah item" (−1 / +1),
    /// "Simpan setelah restart", "Hapus saat layar dikunci",
    /// "Notifikasi salinan", "Disalin" for every copy, and "Hapus riwayat".
    ClipEnabled,
    ClipItems(i32),
    ClipPersist,
    ClipClearOnLock,
    ClipNotice,
    ClipFeedbackAll,
    ClipClear,
    /// Settings → Fitur → Notifikasi: "Simpan notifikasi", "Jumlah maksimal"
    /// (−1 / +1), "Simpan setelah restart", the remove button of an excluded
    /// app (its place in the list), "Tambah" and "Hapus riwayat notifikasi".
    NotifRecord,
    NotifItems(i32),
    NotifPersist,
    NotifMutedRemove(usize),
    NotifMutedAdd,
    NotifClear,
    /// Settings → Clipboard → Screenshot: "Preview di notch", "Jika
    /// diabaikan" (Simpan / Hapus) and "Lama tampil" (−1 / +1).
    ShotPreview,
    ShotIgnore(ShotIgnore),
    ShotSecs(i32),
    /// "Alat screenshot" (Vale / Snipping Tool).
    ShotTool(ShotTool),
    /// "Setelah capture" (Jendela editor / Langsung di layar).
    ShotAfterCapture(AfterCapture),
    /// "Salin otomatis": Vale's own capture is copied by itself.
    ShotAutoCopy,
    /// "Notifikasi saat notch dipakai" (Ringkas / Penuh).
    NotifToastStyle(ToastStyle),
    Battery(i32),
    /// "Peringatan disk" / "Peringatan RAM", one step down (−1) or up.
    DiskWarn(i32),
    RamWarn(i32),
    /// "Lindungi cache Cargo & Autodesk di Mole".
    MoleProtect,
    /// "Halaman panel": a page's "Sembunyikan" / "Tampilkan", and its up
    /// (−1) / down (+1) buttons among the pages shown.
    PageOn(Page),
    PageMove(Page, i32),
    /// The drag handle of a shown page, and "Kembalikan bawaan".
    PageGrip(Page),
    PageReset,
    /// "Pintasan": a tile's "Sembunyikan" / "+ Tambah", its up (−1) / down
    /// (+1) buttons among the tiles shown, and "Hapus" (a custom tile), by
    /// its place in the list.
    TileOn(usize),
    TileMove(usize, i32),
    TileRemove(usize),
    /// The drag handle of a shown tile, and "Kembalikan bawaan".
    TileGrip(usize),
    TileReset,
    /// "+ Pintasan sendiri": opens the form; its Jenis segments, "Pilih…",
    /// "Batal" and "Tambah".
    TileFormOpen,
    TileFormKind(CustomKind),
    TileBrowse,
    TileFormCancel,
    TileFormAdd,
    DndHelp,
    /// "Setup awal"'s "Jalankan": opens the setup window again.
    RunSetup,
    Pomo(PomoField, i32),
    GoogleSave,
    GoogleConnect,
    GoogleDisconnect,
    GoogleGuide,
    /// "Lanjutan: pakai Client ID sendiri", opening or closing the fields.
    GoogleAdvanced,
    HooksInstall,
    HooksRemove,
    Repo,
    /// The Pembaruan row's button: checks, or installs a known update.
    UpdateCheck,
    /// "Cek pembaruan otomatis".
    UpdateAuto,
    DataFolder,
    /// Tentang → "Pindah ke PC lain": "Ekspor…", "Impor…", and on a checked
    /// file "Batal" and "Impor & mulai ulang".
    ConfigExport,
    ConfigImport,
    ConfigImportCancel,
    ConfigImportConfirm,
}

/// What a click in the Monitor list or map picks: Monitor utama, or the
/// connected monitor at this place in `State::monitors`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorPick {
    Primary,
    Entry(u8),
}

/// One connected monitor as the Settings window knows it (physical px).
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorRow {
    /// 1-based place, left to right then top to bottom.
    pub number: usize,
    /// The friendly name, or "Monitor N".
    pub name: String,
    pub w: i32,
    pub h: i32,
    /// Where it sits on the desktop (the map keeps the arrangement).
    pub rect: crate::arrange::Rect,
    pub primary: bool,
    /// The device path the choice is saved by; empty when unknown.
    pub path: String,
    /// Has a path, so it can be chosen.
    pub selectable: bool,
}

impl MonitorRow {
    pub fn from_display(d: &crate::notch_monitor::Display) -> Self {
        MonitorRow {
            number: d.number,
            name: crate::notch_monitor::display_name(d),
            w: d.monitor.rect.w,
            h: d.monitor.rect.h,
            rect: d.monitor.rect,
            primary: d.primary,
            path: d.path.clone(),
            selectable: d.selectable(),
        }
    }
}

/// What the Tentang → Pembaruan row says and offers.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum UpdateRow {
    /// Nothing known: the installed version, and "Cek sekarang".
    #[default]
    Idle,
    /// A check is running.
    Checking,
    /// A newer version (X.Y.Z) is known: "Update".
    Available(String),
    /// The download is at this percent.
    Downloading(u8),
}

/// Which slider (Tampilan -> Notch).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(clippy::enum_variant_names)]
pub enum SliderId {
    NotchWidth,
    NotchHeight,
    NotchOpacity,
    /// "Kepekatan kaca", 15 to 80 %.
    GlassTint,
    /// "Buram", 8 to 48.
    GlassBlur,
    /// "Jarak antar ubin", 0 to 24 px.
    ArrangeGap,
}

impl SliderId {
    /// The slider's (min, max).
    pub fn range(self) -> (i32, i32) {
        match self {
            SliderId::NotchWidth => (NOTCH_W_MIN as i32, NOTCH_W_MAX as i32),
            SliderId::NotchHeight => (NOTCH_H_MIN as i32, NOTCH_H_MAX as i32),
            SliderId::NotchOpacity => (0, 100),
            SliderId::GlassTint => (GLASS_TINT_MIN as i32, GLASS_TINT_MAX as i32),
            SliderId::GlassBlur => (GLASS_BLUR_MIN as i32, GLASS_BLUR_MAX as i32),
            SliderId::ArrangeGap => (0, crate::arrange::GAP_MAX as i32),
        }
    }
}

/// The thumb's diameter; the track's hit area is this tall.
pub const SLIDER_THUMB: f32 = 16.0;
/// The slider's track length, and the value label after it.
const SLIDER_W: f32 = 120.0;
const SLIDER_VALUE_W: f32 = 56.0;

/// The value a press at `x` on a slider `track` wide means: the thumb's
/// centre runs from half a thumb in from the track's left to the same from
/// its right, so `x` there gives `min` and `max`; outside it clamps.
pub fn slider_value(track: Rect, x: f32, min: i32, max: i32) -> i32 {
    let span = (track.w - SLIDER_THUMB).max(1.0);
    let t = ((x - track.x - SLIDER_THUMB / 2.0) / span).clamp(0.0, 1.0);
    (min as f32 + t * (max - min) as f32).round() as i32
}

/// Where the thumb's centre is for `value` (the inverse of `slider_value`).
pub fn slider_x(track: Rect, value: i32, min: i32, max: i32) -> f32 {
    let span = (track.w - SLIDER_THUMB).max(1.0);
    let range = (max - min).max(1) as f32;
    let t = ((value - min) as f32 / range).clamp(0.0, 1.0);
    track.x + SLIDER_THUMB / 2.0 + t * span
}

/// Colour role of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Primary,
    Secondary,
    Good,
    Warn,
    Bad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub rect: Rect,
    pub text: String,
    pub font: Font,
    pub tone: Tone,
    pub align: Align,
}

/// Which segmented control: animations follow it across layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Style,
    /// The Kucing preview's expression chips.
    CatFace,
    NotchFill,
    /// Tampilan -> Notch -> Bagian kaca.
    GlassPart,
    /// Tampilan -> Island -> Warna notch.
    NotchStyle,
    /// Tampilan -> Island -> Font.
    Font,
    Window,
    Lang,
    OpenMode,
    CliStart,
    Shell,
    Motion,
    /// Maskot -> Gaya.
    MascotLook,
    MascotPlay,
    MascotHours,
    ShotIgnore,
    /// The own-shortcut form's Jenis.
    TileKind,
    ShotTool,
    /// Clipboard -> Screenshot -> Setelah capture.
    ShotAfterCapture,
    NotifToastStyle,
    /// Widget -> Lapisan and Saat layar penuh.
    WidgetLayer,
    WidgetFullscreen,
    /// Fitur -> Rekaman -> Sumber suara.
    RecSources,
    /// Fitur -> Rekam layar -> Kualitas video.
    VideoQuality,
    /// Fitur -> Rekam layar -> Gambar per detik.
    VideoFps,
    /// Fitur -> Transkrip -> Bahasa.
    TranscriptLang,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub hit: Hit,
    pub rect: Rect,
    pub label: String,
    /// Off: this one segment is faded and takes no click.
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    /// The second click of "Putuskan": confirm in red.
    Confirm,
    /// Accent text without a fill, followed by an "open" glyph.
    Link,
    /// Like `Link`, but it opens a part of the page in place: a chevron
    /// (right while closed, down while open, the bool) instead of the glyph.
    Disclosure(bool),
    /// Only the "open" glyph; the label names it but is not drawn.
    External,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub hit: Hit,
    pub rect: Rect,
    pub label: String,
    pub kind: ButtonKind,
    pub enabled: bool,
}

/// A native text field the window places over the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    ClientId,
    ClientSecret,
    /// The own-shortcut form's Nama and Target.
    TileName,
    TileTarget,
    /// The sidebar's search field (on every page).
    Search,
}

impl Field {
    /// Where the window keeps the field's text.
    pub fn index(self) -> usize {
        match self {
            Field::ClientId => 0,
            Field::ClientSecret => 1,
            Field::TileName => 2,
            Field::TileTarget => 3,
            Field::Search => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    /// Off (`enabled` false): faded, no clicks.
    Segmented {
        group: Group,
        track: Rect,
        items: Vec<Segment>,
        selected: usize,
        enabled: bool,
    },
    Toggle {
        hit: Hit,
        rect: Rect,
        on: bool,
        enabled: bool,
    },
    /// `−  value  +`; a side is `None` at the end of the range or while locked.
    Stepper {
        minus: (Rect, Option<Hit>),
        plus: (Rect, Option<Hit>),
        value: Text,
        enabled: bool,
    },
    Swatches {
        items: Vec<(Accent, Rect)>,
        selected: Accent,
    },
    /// "Warna dasar": Ikuti kucing first, then the five surfaces. Off
    /// (`enabled` false): faded, no clicks.
    SurfaceSwatches {
        items: Vec<(Surface, Rect)>,
        selected: Surface,
        enabled: bool,
    },
    /// "Maskot": a tile for each, the mascot on its own Auto surface.
    MascotTiles {
        items: Vec<(Mascot, Rect)>,
        selected: Mascot,
        enabled: bool,
    },
    /// "Warna": the chosen mascot's coats (the cat's four, the falk's three,
    /// the octopus's four).
    CoatSwatches {
        items: Vec<(Coat, Rect)>,
        selected: Coat,
        enabled: bool,
    },
    /// "Aksesori": a tile for each, the chosen mascot wearing it.
    AccessoryTiles {
        items: Vec<(CatAccessory, Rect)>,
        selected: CatAccessory,
        enabled: bool,
    },
    /// A track with a round thumb; `track` is the hit area (the thumb's
    /// height), the line is drawn through its middle. Off (`enabled` false):
    /// faded, no clicks.
    Slider {
        id: SliderId,
        track: Rect,
        value: i32,
        min: i32,
        max: i32,
        enabled: bool,
    },
    Button(Button),
    /// A round button with only an icon (the lists' up and down chevrons),
    /// or with `bare` just the icon (a row's drag handle).
    IconButton {
        hit: Hit,
        rect: Rect,
        icon: Icon,
        enabled: bool,
        bare: bool,
    },
    /// A hotkey row's field: the combo as key caps (empty: "Tidak ada"), or
    /// the recording prompt while `recording`. A click starts or cancels the
    /// recording.
    HotkeyField {
        hit: Hit,
        rect: Rect,
        caps: Vec<String>,
        recording: bool,
    },
    /// Susun's layouts as a miniature: the tiles of `rects` in `rect`. With
    /// `canvas` it is the editor's big one (the selected tile lit, the
    /// dividers draggable by the window's pointer handling, not as hits).
    Mini {
        rect: Rect,
        rects: Vec<crate::arrange::NRect>,
        selected: Option<usize>,
        canvas: bool,
    },
    /// "Monitor": every screen's rectangle scaled to fit `rect`, keeping the
    /// arrangement. `lit` is the item the notch is on now. A rectangle takes a
    /// click when its monitor can be chosen.
    MonitorMap {
        rect: Rect,
        items: Vec<MapItem>,
        lit: Option<usize>,
    },
    /// One radio entry of the Monitor list: `hit` is `None` for the entry of a
    /// monitor that is not connected (it shows the choice, takes no click).
    Radio {
        hit: Option<Hit>,
        rect: Rect,
        selected: bool,
    },
    /// A rectangle that takes a click and draws nothing of its own (a
    /// gallery card; its look is `Layout::tiles`).
    Area { hit: Hit, rect: Rect },
}

/// One screen in the map.
#[derive(Clone, Debug, PartialEq)]
pub struct MapItem {
    /// The place in `State::monitors`.
    pub index: usize,
    pub rect: Rect,
    pub number: usize,
    pub selectable: bool,
}

impl Control {
    /// Everything clickable in the control, with the area that takes the click.
    pub fn hits(&self) -> Vec<(Hit, Rect)> {
        match self {
            Control::Segmented { enabled: false, .. } | Control::Toggle { enabled: false, .. } => {
                Vec::new()
            }
            Control::Segmented { items, .. } => items
                .iter()
                .filter(|s| s.enabled)
                .map(|s| (s.hit, s.rect))
                .collect(),
            Control::Toggle { hit, rect, .. } => vec![(*hit, *rect)],
            Control::Stepper { minus, plus, .. } => [minus, plus]
                .into_iter()
                .filter_map(|(rect, hit)| hit.map(|h| (h, *rect)))
                .collect(),
            Control::Swatches { items, .. } => items
                .iter()
                .map(|(a, r)| (Hit::Accent(*a), inflate(*r, SWATCH_SLOP)))
                .collect(),
            Control::SurfaceSwatches { enabled: false, .. }
            | Control::MascotTiles { enabled: false, .. }
            | Control::CoatSwatches { enabled: false, .. }
            | Control::AccessoryTiles { enabled: false, .. } => Vec::new(),
            Control::SurfaceSwatches { items, .. } => items
                .iter()
                .map(|(v, r)| (Hit::Surface(*v), inflate(*r, SWATCH_SLOP)))
                .collect(),
            Control::MascotTiles { items, .. } => {
                items.iter().map(|(v, r)| (Hit::Mascot(*v), *r)).collect()
            }
            Control::CoatSwatches { items, .. } => items
                .iter()
                .map(|(v, r)| (coat_hit(*v), inflate(*r, SWATCH_SLOP)))
                .collect(),
            Control::AccessoryTiles { items, .. } => items
                .iter()
                .map(|(v, r)| (Hit::CatAccessory(*v), *r))
                .collect(),
            Control::Slider {
                id,
                track,
                enabled: true,
                ..
            } => vec![(Hit::Slider(*id), *track)],
            Control::Slider { .. } => Vec::new(),
            Control::Button(b) if b.enabled => vec![(b.hit, b.rect)],
            Control::Button(_) => Vec::new(),
            Control::IconButton {
                hit,
                rect,
                enabled: true,
                ..
            } => vec![(*hit, *rect)],
            Control::IconButton { .. } => Vec::new(),
            Control::HotkeyField { hit, rect, .. } => vec![(*hit, *rect)],
            Control::Mini { .. } => Vec::new(),
            Control::MonitorMap { items, .. } => items
                .iter()
                .filter(|i| i.selectable)
                .map(|i| (Hit::NotchMonitor(MonitorPick::Entry(i.index as u8)), i.rect))
                .collect(),
            Control::Radio {
                hit: Some(hit),
                rect,
                ..
            } => vec![(*hit, *rect)],
            Control::Radio { hit: None, .. } => Vec::new(),
            Control::Area { hit, rect } => vec![(*hit, *rect)],
        }
    }

    /// Moves the control `dy` down (a scrolled section).
    fn shift(&mut self, dy: f32) {
        let down = |r: &mut Rect| r.y += dy;
        match self {
            Control::Segmented { track, items, .. } => {
                down(track);
                for s in items {
                    down(&mut s.rect);
                }
            }
            Control::Toggle { rect, .. } => down(rect),
            Control::Stepper {
                minus, plus, value, ..
            } => {
                down(&mut minus.0);
                down(&mut plus.0);
                down(&mut value.rect);
            }
            Control::Swatches { items, .. } => {
                for (_, r) in items {
                    down(r);
                }
            }
            Control::SurfaceSwatches { items, .. } => {
                for (_, r) in items {
                    down(r);
                }
            }
            Control::MascotTiles { items, .. } => {
                for (_, r) in items {
                    down(r);
                }
            }
            Control::CoatSwatches { items, .. } => {
                for (_, r) in items {
                    down(r);
                }
            }
            Control::AccessoryTiles { items, .. } => {
                for (_, r) in items {
                    down(r);
                }
            }
            Control::Slider { track, .. } => down(track),
            Control::Button(b) => down(&mut b.rect),
            Control::IconButton { rect, .. } => down(rect),
            Control::HotkeyField { rect, .. } => down(rect),
            Control::Mini { rect, .. } => down(rect),
            Control::MonitorMap { rect, items, .. } => {
                down(rect);
                for i in items {
                    down(&mut i.rect);
                }
            }
            Control::Radio { rect, .. } => down(rect),
            Control::Area { rect, .. } => down(rect),
        }
    }

    /// The area the control draws in.
    #[cfg(test)]
    pub fn bounds(&self) -> Rect {
        match self {
            Control::Segmented { track, .. } => *track,
            Control::Toggle { rect, .. } => *rect,
            Control::Stepper { minus, plus, .. } => union(minus.0, plus.0),
            Control::Swatches { items, .. } => items
                .iter()
                .map(|(_, r)| inflate(*r, SWATCH_SLOP))
                .reduce(union)
                .unwrap_or_default(),
            Control::SurfaceSwatches { items, .. } => items
                .iter()
                .map(|(_, r)| inflate(*r, SWATCH_SLOP))
                .reduce(union)
                .unwrap_or_default(),
            Control::MascotTiles { items, .. } => items
                .iter()
                .map(|(_, r)| *r)
                .reduce(union)
                .unwrap_or_default(),
            Control::CoatSwatches { items, .. } => items
                .iter()
                .map(|(_, r)| inflate(*r, SWATCH_SLOP))
                .reduce(union)
                .unwrap_or_default(),
            Control::AccessoryTiles { items, .. } => items
                .iter()
                .map(|(_, r)| *r)
                .reduce(union)
                .unwrap_or_default(),
            Control::Slider { track, .. } => *track,
            Control::Button(b) => b.rect,
            Control::IconButton { rect, .. } => *rect,
            Control::HotkeyField { rect, .. } => *rect,
            Control::Mini { rect, .. } => *rect,
            Control::MonitorMap { rect, .. } => *rect,
            // Only the dot: the label and the note are texts of the layout
            // laid over the rest of the row, which only takes the click.
            Control::Radio { rect, .. } => Rect {
                w: RADIO_DOT_W.min(rect.w),
                ..*rect
            },
            Control::Area { rect, .. } => *rect,
        }
    }
}

/// A fully rounded status chip: a dot and a short text in the tone's colour
/// on a faint wash of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub rect: Rect,
    pub dot: Rect,
    pub label: Text,
}

/// A decorative icon in a row: never a hit target and not in the focus
/// order. `quiet` draws it dimmed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub rect: Rect,
    pub icon: Icon,
    pub tone: Tone,
    pub quiet: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Nav {
    pub section: Section,
    pub pill: Rect,
    pub glyph: Rect,
    pub label: Text,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub logo: Rect,
    pub brand: Option<Text>,
    pub nav: Vec<Nav>,
    pub title: Option<Text>,
    pub cards: Vec<Rect>,
    /// 1 px lines between the rows of a card.
    pub dividers: Vec<Rect>,
    pub texts: Vec<Text>,
    pub controls: Vec<Control>,
    /// Status chips (Integrations).
    pub chips: Vec<Chip>,
    /// Decorative icons (the pages card), drawn under the texts.
    pub glyphs: Vec<Glyph>,
    /// The live island preview (Appearance).
    pub preview: Option<Rect>,
    /// The cat's preview card (Kucing): the cat on its surface and the idle
    /// notch at real size.
    pub cat_preview: Option<Rect>,
    /// The large logo (About).
    pub about_logo: Option<Rect>,
    /// Info glyph before a note (Pomodoro while locked).
    pub note_glyph: Option<Rect>,
    /// Rounded field backgrounds; the native edit sits inside.
    pub fields: Vec<(Field, Rect)>,
    /// Susun's template editor canvas, while the editor is open.
    pub canvas: Option<Rect>,
    /// The accent row's description, which names the swatch under the pointer.
    pub accent_desc: Option<usize>,
    /// A section taller than the window: the area its content scrolls in
    /// (clipped to it, clicks only inside it), how far it can scroll, and
    /// the scroll applied.
    pub viewport: Option<Rect>,
    pub scroll_max: f32,
    pub scroll: f32,
    /// The rows of the lists that can be reordered, each with its drag
    /// handle's hit, in the order they are drawn.
    pub rows: Vec<ReorderRow>,
    /// The row held by a drag, drawn raised over the others.
    pub lifted: Option<Rect>,
    /// The widget gallery's cards (Widget).
    pub tiles: Vec<WidgetTile>,
    /// Where a card that can be opened directly starts: the top of its
    /// eyebrow, scrolled like the rest (`card_scroll`).
    pub card_tops: Vec<(CardId, f32)>,
    /// Small labels on an accent wash ("disarankan"): the rect is the pill.
    pub tags: Vec<Text>,
    /// Progress bars (a model download): the track and how much is filled.
    pub bars: Vec<Bar>,
    /// Every setting row as drawn, in order, for the search.
    pub search_rows: Vec<RowEntry>,
    /// The magnifier inside the sidebar search field.
    pub search_glyph: Rect,
    /// The ✕ at the field's right, only while the query is not empty.
    pub search_clear: Option<Rect>,
    /// Texts (by place in `texts`) with the byte range drawn emphasised.
    pub marks: Vec<(usize, std::ops::Range<usize>)>,
    /// The selected result row, drawn with the hover fill.
    pub selected_row: Option<Rect>,
}

/// One setting row as drawn: its card's title (as written, not uppercased),
/// label, description (lines joined with " "; none for a chip or no desc)
/// and the row's rect (card x/w, row top, row height), scrolled with the content.
#[derive(Clone, Debug, PartialEq)]
pub struct RowEntry {
    pub card: Option<String>,
    pub label: String,
    pub desc: Option<String>,
    pub rect: Rect,
}

/// One result as the results page shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    pub label: String,
    pub desc: Option<String>,
    pub place: String,
    /// Byte range in `label`.
    pub mark: Option<std::ops::Range<usize>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchView {
    pub query: String,
    pub hits: Vec<SearchHit>,
    pub selected: usize,
    pub scroll: f32,
}

/// A card Settings can be opened at (`settings::open_card`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardId {
    Transcript,
    WhatsNew,
}

impl CardId {
    /// The section the card is in.
    pub fn section(self) -> Section {
        match self {
            CardId::Transcript => Section::Features,
            CardId::WhatsNew => Section::About,
        }
    }
}

/// A thin progress bar: `rect` is the whole track, `fill` 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub rect: Rect,
    pub fill: f32,
}

/// What Fitur -> Transkrip shows, as the island has it. Indices are places
/// in `catalog::MODELS`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TranscriptView {
    pub prefs: TranscriptPrefs,
    /// A hardware GPU: the suggested model and "Pakai GPU".
    pub gpu: bool,
    /// Each model's file is on disk (`tr_installed` also needs the engine).
    pub installed: [bool; 2],
    pub engine_installed: bool,
    /// The model being downloaded and how far it is.
    pub download: Option<(usize, Progress)>,
    /// The model whose last download failed, and why in plain words.
    pub download_error: Option<(usize, String)>,
    /// The model of the transcript being made now (it cannot be deleted).
    pub in_use: Option<usize>,
    /// Bytes the engine and the models take on disk.
    pub used_bytes: u64,
    /// Why transcripts cannot run (the Visual C++ runtime is missing).
    pub problem: Option<String>,
}

/// One card of the widget gallery: its plate and the still picture in it (a
/// click on the notes' card opens their settings page).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidgetTile {
    pub kind: WidgetKind,
    pub rect: Rect,
    pub preview: Rect,
}

/// Which widget a gallery card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetKind {
    Sticky,
    Countdown,
}

/// A list the owner reorders: by dragging a handle or with the buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Pages,
    Tiles,
}

/// One row of a reorderable list: where it is, and the hit of its handle.
#[derive(Clone, Debug, PartialEq)]
pub struct ReorderRow {
    pub list: List,
    pub grip: Hit,
    pub rect: Rect,
}

/// A drag in progress: the row picked up (its place among the rows shown),
/// the place it would drop at, and where its top is (in unscrolled layout
/// pixels, following the pointer).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragView {
    pub list: List,
    pub from: usize,
    pub to: usize,
    pub top: f32,
}

/// The own-shortcut form while it is open: the kind chosen and what is
/// wrong with the last try.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileForm {
    pub kind: CustomKind,
    pub error: Option<Key>,
}

/// The row slot a dragged row dropped with its centre at `y` takes: the last
/// row whose top is at or above `y` (the first one when `y` is above them
/// all). `row_tops` are the tops of the rows, in order.
pub fn drop_index(y: f32, row_tops: &[f32]) -> usize {
    row_tops.iter().rposition(|top| *top <= y).unwrap_or(0)
}

/// How near the viewport's top or bottom edge a dragged row's pointer starts
/// to scroll the content.
pub const DRAG_SCROLL_ZONE: f32 = 48.0;
/// The slowest auto-scroll (at the zone's inner boundary), in rows a second.
const DRAG_SCROLL_MIN_ROWS: f32 = 2.0;
/// The fastest (at the edge and beyond it), in rows a second.
const DRAG_SCROLL_MAX_ROWS: f32 = 12.0;

/// The speed, in px a second, at which the content scrolls while a row is
/// dragged with the pointer at client `y` over the viewport `view_top` to
/// `view_bottom`: negative scrolls up. Zero in the middle; inside the zone at
/// either edge it grows from 2 rows a second to 12 at the edge, and past the
/// edge it stays at 12. In a viewport shorter than two zones the nearer edge
/// decides.
pub fn drag_scroll_speed(y: f32, view_top: f32, view_bottom: f32) -> f32 {
    let from_top = y - view_top;
    let from_bottom = view_bottom - y;
    let (d, sign) = if from_top <= from_bottom {
        (from_top, -1.0)
    } else {
        (from_bottom, 1.0)
    };
    if d >= DRAG_SCROLL_ZONE {
        return 0.0;
    }
    let depth = (1.0 - d.max(0.0) / DRAG_SCROLL_ZONE).clamp(0.0, 1.0);
    let rows = DRAG_SCROLL_MIN_ROWS + (DRAG_SCROLL_MAX_ROWS - DRAG_SCROLL_MIN_ROWS) * depth;
    sign * ROW_H * rows
}

/// The rows' places as they are drawn during a drag: the row held leaves
/// its place and takes the one it would drop at.
fn display_order(n: usize, drag: Option<&DragView>) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    if let Some(d) = drag
        && d.from < n
    {
        let held = order.remove(d.from);
        order.insert(d.to.min(n - 1), held);
    }
    order
}

impl Layout {
    /// Every clickable area: sidebar rows, then the section's controls (cut
    /// to the viewport of a scrolled section, so nothing hidden takes clicks).
    pub fn hits(&self) -> Vec<(Hit, Rect)> {
        let nav = self.nav.iter().map(|n| (Hit::Nav(n.section), n.pill));
        // The whole field but the ✕, so its padding focuses the edit too.
        let mut field = self
            .fields
            .iter()
            .find(|(f, _)| *f == Field::Search)
            .map_or(self.search_glyph, |(_, r)| *r);
        if let Some(x) = self.search_clear {
            field.w = x.x - field.x;
        }
        let search = self
            .search_clear
            .map(|r| (Hit::SearchClear, r))
            .into_iter()
            .chain([(Hit::SearchField, field)]);
        let nav = nav.chain(search);
        let view = self.viewport;
        let controls = self
            .controls
            .iter()
            .flat_map(Control::hits)
            .filter_map(move |(h, r)| match view {
                Some(v) => clip(r, v).map(|r| (h, r)),
                None => Some((h, r)),
            });
        nav.chain(controls).collect()
    }

    /// The strip at the viewport's top where scrolled content fades out
    /// under the title instead of being cut: only once the section has
    /// scrolled, so nothing is dimmed at its top.
    pub fn top_fade(&self) -> Option<Rect> {
        let v = self.viewport.filter(|_| self.scroll > 0.0)?;
        Some(Rect {
            h: SCROLL_FADE_H,
            ..v
        })
    }

    /// The scrollbar thumb of a scrolled section.
    pub fn scrollbar(&self) -> Option<Rect> {
        let v = self.viewport.filter(|_| self.scroll_max > 0.0)?;
        let content = v.h + self.scroll_max;
        let h = (v.h * v.h / content).max(24.0);
        let y = v.y + (v.h - h) * (self.scroll / self.scroll_max);
        Some(Rect {
            x: v.right() - SCROLLBAR_W - 5.0,
            y: y + 4.0,
            w: SCROLLBAR_W,
            h: h - 8.0,
        })
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits()
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(h, _)| h)
    }

    /// The control's hit under a point with the area it takes (cut to the
    /// viewport), and whether it is a rectangle of the monitor map.
    pub fn hit_area(&self, x: f32, y: f32) -> Option<(Hit, Rect, bool)> {
        let view = self.viewport;
        self.controls.iter().find_map(|c| {
            let map = matches!(c, Control::MonitorMap { .. });
            c.hits().into_iter().find_map(|(h, r)| {
                let r = match view {
                    Some(v) => clip(r, v)?,
                    None => r,
                };
                r.contains(x, y).then_some((h, r, map))
            })
        })
    }

    /// The segmented control of `group`, if this section has one.
    #[cfg(test)]
    pub fn segmented(&self, group: Group) -> Option<(&Rect, &[Segment], usize)> {
        self.controls.iter().find_map(|c| match c {
            Control::Segmented {
                group: g,
                track,
                items,
                selected,
                ..
            } if *g == group => Some((track, items.as_slice(), *selected)),
            _ => None,
        })
    }
}

/// Google Calendar as the settings window shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoogleState {
    pub status: CalStatus,
    /// The fields differ from the saved config.
    pub dirty: bool,
    /// The Client ID field has text.
    pub has_id: bool,
    /// "Putuskan" was clicked once and waits for the second click.
    pub confirm: bool,
    /// This build carries Vale's own Google client: one click signs in.
    pub built_in: bool,
    /// "Lanjutan" is open: the user's own Client ID and secret show.
    pub advanced: bool,
}

impl State<'_> {
    /// The chosen mascot's own coat.
    pub fn coat(&self) -> Coat {
        Coat::from_parts(
            self.mascot,
            self.cat_color,
            self.falk_color,
            self.octopus_color,
            self.corgi_color,
        )
    }
}

/// What "Gaya" says under its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookNote {
    None,
    /// The 3D look is still being made.
    Preparing,
    /// This PC cannot draw 3D now.
    Unsupported,
}

/// Everything a layout depends on besides the section.
#[derive(Clone, Debug, PartialEq)]
pub struct State<'a> {
    pub lang: Lang,
    pub style: Style,
    pub accent: Accent,
    pub surface: Surface,
    /// The UI typeface (Tampilan -> Island -> Font).
    pub font: UiFont,
    pub window: WindowTheme,
    /// The closed island's size and background (Tampilan -> Notch).
    pub notch_width: u32,
    pub notch_height: u32,
    pub notch_fill: NotchFill,
    pub notch_opacity: u8,
    /// Kaca: which parts are glass, the panel's tint (15..=80) and the blur
    /// (8..=48).
    pub glass_part: GlassPart,
    pub glass_tint: u8,
    pub glass_blur: u8,
    /// Kaca is drawing as Solid right now (battery saver, Windows
    /// transparency off, high contrast or a failed capture): the Isi notch
    /// row says so.
    pub glass_fallback: bool,
    /// Kaca is presented live: the blur is fixed, so there is no Buram row.
    pub glass_live: bool,
    /// "Warna notch" as stored (Face stays Face while the mascot is off).
    pub notch_style: NotchStyle,
    /// "Monitor": the saved choice and the screens connected now.
    pub notch_monitor: NotchMonitor,
    pub monitors: &'a [MonitorRow],
    /// The idle island shows the clock.
    pub idle_clock: bool,
    pub eq_follow_audio: bool,
    /// "Di belakang jendela" (experimental).
    pub stay_behind: bool,
    /// The cat in the notch, how it moves, when it sleeps, the greeting.
    pub robot: bool,
    pub robot_motion: Motion,
    pub robot_sleep: u32,
    pub mascot_play: MascotPlay,
    /// The presets' explanation is open (window state, not saved).
    pub play_info_open: bool,
    /// "Tiap jam": every N hours, 0 for off.
    pub mascot_hours: u8,
    pub greeting: bool,
    pub sleep_reminder: bool,
    /// The cat's coat and accessory, "Ikuti kursor" and "Mengecil jadi mata".
    pub cat_color: CatColor,
    pub mascot: Mascot,
    /// "Gaya": the chosen one, the one drawn now (`mascot3d::shown`) and what
    /// its row has to say.
    pub mascot_look: MascotLook,
    pub look_shown: MascotLook,
    pub look_note: LookNote,
    pub falk_color: FalkColor,
    pub octopus_color: OctopusColor,
    pub corgi_color: CorgiColor,
    pub cat_accessory: CatAccessory,
    pub cat_follow: bool,
    pub notch_peek: bool,
    pub cat_dance: bool,
    /// The face the Kucing preview shows (window state, not saved).
    pub cat_face: CatFace,
    /// How far a section taller than the window is scrolled (clamped).
    pub scroll: f32,
    /// The search results page (None = not searching).
    pub search: Option<SearchView>,
    /// Synced lyrics in the notch.
    pub lyrics: bool,
    /// The CLI page's shell.
    pub shell: Shell,
    /// Where the CLI page starts when it opens.
    pub cli_start: CliStart,
    /// How the pointer opens the panel.
    pub open_mode: OpenMode,
    /// The plug-in and safe-to-remove notices.
    pub device_notices: bool,
    /// Fitur -> Rekaman: the sources, the devices and the folder.
    pub recording: RecordingPrefs,
    /// What the mic row and the PC audio row show (`rec_device_label`).
    pub rec_devices: [String; 2],
    /// The hotkeys, and by `HotkeyId::index` whether a set one could not
    /// be registered (taken by another app, or the PrtSc hook failed).
    pub hotkeys: Hotkeys,
    pub hotkey_failed: [bool; HotkeyId::ALL.len()],
    /// Settings -> Widget: the widgets' settings and how many sticky notes
    /// are on the desktop.
    pub widgets: WidgetPrefs,
    pub sticky_count: usize,
    /// How many countdowns are on the desktop.
    pub countdown_count: usize,
    /// Settings -> Widget shows the Catatan tempel page instead of the gallery.
    pub sticky_page: bool,
    /// The row being recorded, and why the last combo typed was refused
    /// (window state, not saved).
    pub hotkey_recording: Option<HotkeyId>,
    pub hotkey_error: Option<(HotkeyId, RejectMsg)>,
    /// Susun's settings, and the template editor while it is open.
    pub arrange: ArrangeSettings,
    pub arrange_edit: Option<EditView>,
    pub autostart: bool,
    pub battery_threshold: u8,
    pub has_battery: bool,
    /// The System page's warnings: GB free and percent used.
    pub disk_warn_gb: u32,
    pub ram_warn_percent: u8,
    /// Mole's whitelist gets the Cargo and Autodesk caches before its
    /// first preview.
    pub mole_protect: bool,
    pub pomodoro: PomoSettings,
    /// A phase runs or is paused: the steppers are off.
    pub pomodoro_locked: bool,
    pub google: GoogleState,
    /// A short message beside the Google buttons.
    pub google_note: Option<(&'a str, Tone)>,
    /// Settings → Fitur → Notifikasi, the excluded apps (`muted_apps`) and
    /// whether "Hapus riwayat notifikasi" waits for its second click.
    pub notif: NotifSettings,
    pub muted: Vec<String>,
    pub notif_confirm: bool,
    /// "Hapus riwayat" was clicked once and waits for the second click.
    pub clip_confirm: bool,
    /// `None` when Claude Code's settings could not be read.
    pub hooks: Option<HookState>,
    /// The outcome of the last hook button, shown instead of the status.
    pub hook_note: Option<(&'a str, Tone)>,
    /// Settings → Clipboard.
    pub clip: ClipboardSettings,
    /// Settings → Clipboard → Screenshot.
    pub shot: ScreenshotSettings,
    /// "Halaman panel": the pages' order and which the wheel shows.
    pub pages: PanelPages,
    /// "Pintasan": the tiles' order, which show, and the custom ones.
    pub tiles: ShortcutTiles,
    /// A drag on one of the two lists, and the own-shortcut form.
    pub drag: Option<DragView>,
    pub tile_form: Option<TileForm>,
    /// A message after the last tile added (it is off: the page is full).
    pub tile_note: Option<Key>,
    pub version: &'a str,
    /// "Cek pembaruan otomatis", and the Pembaruan row's state.
    pub update_auto: bool,
    pub update_row: UpdateRow,
    /// The data folder in use, as `data_dir::label` names it.
    pub data_dir: &'a str,
    /// Tentang → "Pindah ke PC lain": what the card shows.
    pub transfer: TransferView,
    /// Fitur -> Transkrip, and whether "Pilih model lain" was clicked
    /// (window state: the model list shows instead of the offer).
    pub transcript: TranscriptView,
    pub transcript_choose: bool,
    /// The model row whose "Hapus" waits for its second click.
    pub transcript_confirm: Option<usize>,
    /// Fitur -> Caption langsung.
    pub captions: CaptionPrefs,
}

pub fn accent_key(a: Accent) -> Key {
    match a {
        Accent::Terracotta => Key::AccentTerracotta,
        Accent::Sage => Key::AccentSage,
        Accent::Ochre => Key::AccentOchre,
        Accent::Clay => Key::AccentClay,
        Accent::Olive => Key::AccentOlive,
        Accent::Plum => Key::AccentPlum,
    }
}

pub fn status_key(s: CalStatus) -> (Key, Tone) {
    match s {
        CalStatus::NotConfigured => (Key::StatusNotConfigured, Tone::Secondary),
        CalStatus::NeedsLogin => (Key::StatusNeedsLogin, Tone::Warn),
        CalStatus::Reconnect => (Key::StatusReconnect, Tone::Warn),
        CalStatus::Ok => (Key::StatusConnected, Tone::Good),
        CalStatus::Offline => (Key::StatusOffline, Tone::Secondary),
    }
}

/// The Google card's status chip: `status_key`, but without Vale's client and
/// without a Client ID typed the next step is the user's, not "not set up".
fn google_status_key(g: &GoogleState) -> (Key, Tone) {
    match status_key(g.status) {
        (Key::StatusNotConfigured, tone) if !g.built_in && !g.has_id => {
            (Key::StatusNeedsClientId, tone)
        }
        other => other,
    }
}

/// The value a stepper shows: "25 mnt", "4", "20%".
pub fn pomo_value(lang: Lang, field: PomoField, v: u32) -> String {
    match field {
        PomoField::Sessions => v.to_string(),
        _ => format!("{v} {}", text(lang, Key::MinutesShort)),
    }
}

pub fn pomo_get(p: &PomoSettings, field: PomoField) -> u32 {
    match field {
        PomoField::Focus => p.focus_min,
        PomoField::ShortBreak => p.short_break_min,
        PomoField::LongBreak => p.long_break_min,
        PomoField::Sessions => p.sessions,
    }
}

/// The battery threshold one step up (`dir > 0`) or down, kept in 5–50.
pub fn battery_step(threshold: u8, dir: i32) -> u8 {
    let (min, max, step) = BATTERY_RANGE;
    let stepped = if dir > 0 {
        threshold.saturating_add(step)
    } else {
        threshold.saturating_sub(step)
    };
    // A hand-edited value off the 5 % grid snaps onto it.
    (stepped / step * step).clamp(min, max)
}

/// One step of `(min, max, step)` up (`dir > 0`) or down, snapped onto the
/// step's grid (from `min`) and kept in range.
fn grid_step(v: u32, dir: i32, (min, max, step): (u32, u32, u32)) -> u32 {
    let v = v.clamp(min, max);
    let on_grid = min + (v - min) / step * step;
    let stepped = if dir > 0 {
        on_grid + step
    } else if on_grid < v {
        on_grid
    } else {
        on_grid.saturating_sub(step)
    };
    stepped.clamp(min, max)
}

/// The disk warning one step up or down: 5–100 GB by 5.
pub fn disk_warn_step(gb: u32, dir: i32) -> u32 {
    grid_step(gb, dir, DISK_WARN_RANGE)
}

/// The RAM warning one step up or down: 70–98 %.
pub fn ram_warn_step(percent: u8, dir: i32) -> u8 {
    let (min, max, step) = RAM_WARN_RANGE;
    let range = (u32::from(min), u32::from(max), u32::from(step));
    grid_step(u32::from(percent), dir, range) as u8
}

/// "10 GB": the disk warning stepper's value.
pub fn disk_warn_value(gb: u32) -> String {
    format!("{gb} GB")
}

/// The scroll after `wheel` (raw delta, +120 per notch away from the user,
/// which scrolls up) from `scroll`, kept in 0..=`max`.
pub fn scroll_by(scroll: f32, wheel: i32, max: f32) -> f32 {
    (scroll - wheel as f32 / 120.0 * WHEEL_STEP).clamp(0.0, max.max(0.0))
}

/// The part of `r` inside `v`, if any.
fn clip(r: Rect, v: Rect) -> Option<Rect> {
    let x = r.x.max(v.x);
    let y = r.y.max(v.y);
    let right = r.right().min(v.right());
    let bottom = r.bottom().min(v.bottom());
    (right > x && bottom > y).then_some(Rect {
        x,
        y,
        w: right - x,
        h: bottom - y,
    })
}

fn inflate(r: Rect, by: f32) -> Rect {
    Rect {
        x: r.x - by,
        y: r.y - by,
        w: r.w + 2.0 * by,
        h: r.h + 2.0 * by,
    }
}

#[cfg(test)]
fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect {
        x,
        y,
        w: a.right().max(b.right()) - x,
        h: a.bottom().max(b.bottom()) - y,
    }
}

struct Builder<'a> {
    m: &'a dyn Measure,
    lang: Lang,
    l: Layout,
    /// Top of the next card.
    y: f32,
    /// The column for this window size.
    g: Geom,
    /// The title of the card being filled, and of the next one (set by
    /// `eyebrow`, taken by `card`), as written.
    card_title: Option<String>,
    next_title: Option<String>,
}

/// Where the content column goes for one window size, worked out once per
/// layout. At the minimum client size this is `CONTENT_X` and `CONTENT_W`.
#[derive(Clone, Copy, Debug)]
struct Geom {
    client_w: f32,
    client_h: f32,
    content_x: f32,
    content_w: f32,
    /// Where controls end inside a card.
    right: f32,
}

impl Geom {
    fn new((w, h): (f32, f32)) -> Self {
        let client_w = w.max(CLIENT_W);
        let client_h = h.max(CLIENT_H);
        let avail = client_w - SIDEBAR_W - 2.0 * PAD;
        let content_w = avail.min(MAX_CONTENT_W);
        let content_x = SIDEBAR_W + PAD + ((avail - content_w) / 2.0).round();
        Geom {
            client_w,
            client_h,
            content_x,
            content_w,
            right: content_x + content_w - INSET,
        }
    }
}

impl Builder<'_> {
    fn t(&self, key: Key) -> String {
        text(self.lang, key).to_owned()
    }

    fn w(&self, s: &str, font: Font) -> f32 {
        self.m.width(s, font)
    }

    fn card(&mut self, h: f32) -> Rect {
        let r = Rect {
            x: self.g.content_x,
            y: self.y,
            w: self.g.content_w,
            h,
        };
        self.l.cards.push(r);
        self.card_title = self.next_title.take();
        self.y += h + CARD_GAP;
        r
    }

    /// A hairline across the whole card, between two rows.
    fn divider(&mut self, card: Rect, y: f32) {
        self.l.dividers.push(Rect {
            x: card.x + 1.0,
            y: y - 0.5,
            w: card.w - 2.0,
            h: 1.0,
        });
    }

    /// An uppercase label above the next card, in the space it takes:
    /// `GROUP_GAP` under what is above it (the content above leaves
    /// `CARD_GAP`), `EYEBROW_GAP` over its card. Returns its top.
    fn eyebrow(&mut self, key: Key, w: f32) -> f32 {
        if self.y > FIRST_CARD_Y + 0.5 {
            self.y += GROUP_GAP - CARD_GAP;
        }
        let top = self.y;
        let rect = Rect {
            x: self.g.content_x + 2.0,
            y: self.y,
            w,
            h: EYEBROW_H,
        };
        self.next_title = Some(text(self.lang, key).to_owned());
        let label = text(self.lang, key).to_uppercase();
        self.text(rect, label, Font::Eyebrow, Tone::Secondary, Align::Left);
        self.y += EYEBROW_H + EYEBROW_GAP;
        top
    }

    /// A status chip starting at `x`, centred on `cy`, at most `max_w` wide.
    fn chip(&mut self, x: f32, cy: f32, label: String, tone: Tone, max_w: f32) {
        let text_w = self.w(&label, Font::Desc);
        let w = (2.0 * CHIP_PAD + DOT + DOT_GAP + text_w).min(max_w.max(0.0));
        let rect = Rect {
            x,
            y: cy - CHIP_H / 2.0,
            w,
            h: CHIP_H,
        };
        let dot = Rect {
            x: x + CHIP_PAD,
            y: cy - DOT / 2.0,
            w: DOT,
            h: DOT,
        };
        let text_x = dot.right() + DOT_GAP;
        let label = Text {
            rect: Rect {
                x: text_x,
                y: rect.y,
                w: (rect.right() - CHIP_PAD - text_x).max(0.0),
                h: CHIP_H,
            },
            text: label,
            font: Font::Desc,
            tone,
            align: Align::Left,
        };
        self.l.chips.push(Chip { rect, dot, label });
    }

    fn text(&mut self, rect: Rect, s: String, font: Font, tone: Tone, align: Align) -> usize {
        self.l.texts.push(Text {
            rect,
            text: s,
            font,
            tone,
            align,
        });
        self.l.texts.len() - 1
    }

    /// Notes a setting row for the search: `h` tall under `y`, across `card`.
    fn record_row(&mut self, card: Rect, y: f32, h: f32, label: &str, desc: Option<&str>) {
        self.l.search_rows.push(RowEntry {
            card: self.card_title.clone(),
            label: label.to_owned(),
            desc: desc.map(str::to_owned),
            rect: Rect {
                x: card.x,
                y,
                w: card.w,
                h,
            },
        });
    }

    /// A row's label and description, left of `control_x`. With `chip`, the
    /// description is a status chip in its tone. Returns the description's
    /// index in `texts` (none for a chip).
    fn row_text(
        &mut self,
        card: Rect,
        y: f32,
        label: String,
        desc: Option<(String, Tone)>,
        chip: bool,
        control_x: f32,
    ) -> Option<usize> {
        let x = card.x + INSET;
        let w = row_text_w(card, control_x);
        self.record_row(card, y, ROW_H, &label, desc.as_ref().filter(|_| !chip).map(|d| d.0.as_str()));
        let Some((desc, tone)) = desc else {
            let rect = Rect {
                x,
                y: y + 16.0,
                w,
                h: 20.0,
            };
            self.text(rect, label, Font::Label, Tone::Primary, Align::Left);
            return None;
        };
        if chip {
            let label_rect = Rect {
                x,
                y: y + 5.0,
                w,
                h: 20.0,
            };
            self.text(label_rect, label, Font::Label, Tone::Primary, Align::Left);
            self.chip(x, y + 25.0 + CHIP_H / 2.0, desc, tone, w);
            return None;
        }
        let label_rect = Rect {
            x,
            y: y + 7.0,
            w,
            h: 20.0,
        };
        self.text(label_rect, label, Font::Label, Tone::Primary, Align::Left);
        let desc_rect = Rect {
            x,
            y: y + 28.0,
            w,
            h: 16.0,
        };
        Some(self.text(desc_rect, desc, Font::Desc, tone, Align::Left))
    }

    /// `row_text` with a description already broken into `lines` (`wrap`):
    /// each line one `DESC_LINE_H` under the last, in a row
    /// `wrapped_row_h(lines.len())` tall.
    fn row_text_lines(
        &mut self,
        card: Rect,
        y: f32,
        label: String,
        lines: Vec<String>,
        tone: Tone,
        control_x: f32,
    ) {
        let x = card.x + INSET;
        let w = row_text_w(card, control_x);
        self.record_row(card, y, wrapped_row_h(lines.len()), &label, Some(&lines.join(" ")));
        let label_rect = Rect {
            x,
            y: y + 7.0,
            w,
            h: 20.0,
        };
        self.text(label_rect, label, Font::Label, Tone::Primary, Align::Left);
        for (i, line) in lines.into_iter().enumerate() {
            let rect = Rect {
                x,
                y: y + 28.0 + i as f32 * DESC_LINE_H,
                w,
                h: 16.0,
            };
            self.text(rect, line, Font::Desc, tone, Align::Left);
        }
    }

    /// A description on one line when it fits in `w`, else broken at its
    /// " · " (the parts read as separate lines).
    fn split_desc(&self, line: String, w: f32) -> Vec<String> {
        if self.w(&line, Font::Desc) <= w {
            vec![line]
        } else {
            line.split(" · ").map(str::to_owned).collect()
        }
    }

    /// `s` broken at spaces into lines no wider than `w` in `font`; a word
    /// wider than `w` keeps a line of its own.
    fn wrap(&self, s: &str, font: Font, w: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in s.split_whitespace() {
            match lines.last_mut() {
                Some(line) if self.w(&format!("{line} {word}"), font) <= w => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.to_owned()),
            }
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }

    /// `prefix` and a file `name` in one line no wider than `w`: a name too
    /// long loses its middle to an ellipsis, and keeps its start and ending
    /// (the extension).
    fn fit_name(&self, prefix: &str, name: &str, w: f32) -> String {
        let chars: Vec<char> = name.chars().collect();
        let line = |head: usize, tail: usize| {
            let start: String = chars[..head].iter().collect();
            let end: String = chars[chars.len() - tail..].iter().collect();
            format!("{prefix}{start}\u{2026}{end}")
        };
        let whole = format!("{prefix}{name}");
        if self.w(&whole, Font::Desc) <= w {
            return whole;
        }
        let tail = chars.len().min(8);
        for head in (0..=chars.len() - tail).rev() {
            let cut = line(head, tail);
            if self.w(&cut, Font::Desc) <= w {
                return cut;
            }
        }
        line(0, tail)
    }

    /// The width a segmented control of `items` takes (see `segmented_if`).
    fn segmented_w(&self, items: &[(Hit, String)]) -> f32 {
        self.segment_widths(items).iter().sum::<f32>() + 2.0 * SEG_PAD
    }

    /// Each segment's width: all the widest one's, unless that runs past
    /// `SEG_EQUAL_MAX`; then each its own.
    fn segment_widths(&self, items: &[(Hit, String)]) -> Vec<f32> {
        let natural: Vec<f32> = items
            .iter()
            .map(|(_, s)| (self.w(s, Font::Control) + 2.0 * SEG_TEXT_PAD).max(SEG_MIN_W))
            .collect();
        let widest = natural.iter().copied().fold(0.0, f32::max);
        let equal = widest * items.len() as f32 + 2.0 * SEG_PAD <= SEG_EQUAL_MAX;
        if equal {
            vec![widest; items.len()]
        } else {
            natural
        }
    }

    /// A segmented control right-aligned at `right`, centered on `cy`.
    fn segmented(
        &mut self,
        group: Group,
        right: f32,
        cy: f32,
        items: Vec<(Hit, String)>,
        selected: usize,
    ) -> f32 {
        self.segmented_if(group, right, cy, items, selected, true)
    }

    /// `segmented`, faded and taking no clicks unless `enabled`.
    fn segmented_if(
        &mut self,
        group: Group,
        right: f32,
        cy: f32,
        items: Vec<(Hit, String)>,
        selected: usize,
        enabled: bool,
    ) -> f32 {
        self.segmented_each(group, right, cy, items, selected, enabled, &[])
    }

    /// `segmented_if`, and the items whose index holds `false` in `on` are
    /// faded and take no click either (indexes past `on` stay on).
    #[allow(clippy::too_many_arguments)]
    fn segmented_each(
        &mut self,
        group: Group,
        right: f32,
        cy: f32,
        items: Vec<(Hit, String)>,
        selected: usize,
        enabled: bool,
        on: &[bool],
    ) -> f32 {
        let widths = self.segment_widths(&items);
        let total = widths.iter().sum::<f32>() + 2.0 * SEG_PAD;
        let track = Rect {
            x: right - total,
            y: cy - CONTROL_H / 2.0,
            w: total,
            h: CONTROL_H,
        };
        let mut x = track.x + SEG_PAD;
        let segs = items
            .into_iter()
            .zip(widths)
            .enumerate()
            .map(|(i, ((hit, label), w))| {
                let rect = Rect {
                    x,
                    y: track.y + SEG_PAD,
                    w,
                    h: CONTROL_H - 2.0 * SEG_PAD,
                };
                x += w;
                Segment {
                    hit,
                    rect,
                    label,
                    enabled: on.get(i).copied().unwrap_or(true),
                }
            })
            .collect();
        self.l.controls.push(Control::Segmented {
            group,
            track,
            items: segs,
            selected,
            enabled,
        });
        track.x
    }

    fn toggle(&mut self, hit: Hit, right: f32, cy: f32, on: bool) -> f32 {
        self.toggle_if(hit, right, cy, on, true)
    }

    fn toggle_if(&mut self, hit: Hit, right: f32, cy: f32, on: bool, enabled: bool) -> f32 {
        let rect = Rect {
            x: right - TOGGLE_W,
            y: cy - TOGGLE_H / 2.0,
            w: TOGGLE_W,
            h: TOGGLE_H,
        };
        self.l.controls.push(Control::Toggle {
            hit,
            rect,
            on,
            enabled,
        });
        rect.x
    }

    /// A slider right-aligned at `right` (the value label at its end, centred
    /// on `cy`). Returns the track's left edge.
    fn slider(
        &mut self,
        right: f32,
        cy: f32,
        id: SliderId,
        value: i32,
        label: String,
        enabled: bool,
    ) -> f32 {
        let (min, max) = id.range();
        let value = value.clamp(min, max);
        let value_rect = Rect {
            x: right - SLIDER_VALUE_W,
            y: cy - CONTROL_H / 2.0,
            w: SLIDER_VALUE_W,
            h: CONTROL_H,
        };
        let track = Rect {
            x: value_rect.x - GAP - SLIDER_W,
            y: cy - SLIDER_THUMB / 2.0,
            w: SLIDER_W,
            h: SLIDER_THUMB,
        };
        let tone = if enabled {
            Tone::Primary
        } else {
            Tone::Secondary
        };
        self.text(value_rect, label, Font::Value, tone, Align::Center);
        self.l.controls.push(Control::Slider {
            id,
            track,
            value,
            min,
            max,
            enabled,
        });
        track.x
    }

    #[allow(clippy::too_many_arguments)]
    fn stepper(
        &mut self,
        right: f32,
        cy: f32,
        value: String,
        down: Hit,
        up: Hit,
        can: (bool, bool),
        enabled: bool,
    ) -> f32 {
        let total = 2.0 * STEP_BUTTON + STEP_VALUE_W;
        let y = cy - STEP_BUTTON / 2.0;
        let x = right - total;
        let button = |x| Rect {
            x,
            y,
            w: STEP_BUTTON,
            h: STEP_BUTTON,
        };
        let value = Text {
            rect: Rect {
                x: x + STEP_BUTTON,
                y,
                w: STEP_VALUE_W,
                h: STEP_BUTTON,
            },
            text: value,
            font: Font::Value,
            tone: Tone::Primary,
            align: Align::Center,
        };
        self.l.controls.push(Control::Stepper {
            minus: (button(x), (enabled && can.0).then_some(down)),
            plus: (
                button(right - STEP_BUTTON),
                (enabled && can.1).then_some(up),
            ),
            value,
            enabled,
        });
        x
    }

    /// A round chevron button right-aligned at `right`, centered on `cy`.
    /// Returns its left edge.
    fn icon_button(&mut self, right: f32, cy: f32, hit: Hit, icon: Icon, enabled: bool) -> f32 {
        let rect = Rect {
            x: right - STEP_BUTTON,
            y: cy - STEP_BUTTON / 2.0,
            w: STEP_BUTTON,
            h: STEP_BUTTON,
        };
        self.l.controls.push(Control::IconButton {
            hit,
            rect,
            icon,
            enabled,
            bare: false,
        });
        rect.x
    }

    /// A decorative icon: no control, so no hit region and no focus stop.
    fn glyph(&mut self, rect: Rect, icon: Icon, tone: Tone, quiet: bool) {
        self.l.glyphs.push(Glyph {
            rect,
            icon,
            tone,
            quiet,
        });
    }

    /// A row's drag handle, in the column at the left of `card`.
    fn grip(&mut self, card: Rect, cy: f32, hit: Hit) {
        let rect = Rect {
            x: card.x + 8.0,
            y: cy - STEP_BUTTON / 2.0,
            w: GRIP_W - 4.0,
            h: STEP_BUTTON,
        };
        self.l.controls.push(Control::IconButton {
            hit,
            rect,
            icon: Icon::Grip,
            enabled: true,
            bare: true,
        });
    }

    /// The first row of a list card: `title` (the count) and the button
    /// that puts the list back to its defaults.
    fn list_header(&mut self, card: Rect, title: String, reset: Hit, enabled: bool) {
        let cy = card.y + HEADER_H / 2.0;
        let label = self.t(Key::ListRestore);
        let w = self.button_w(&[&label], ButtonKind::Secondary);
        let item = (reset, label, ButtonKind::Secondary, enabled, w);
        let x = self.buttons(self.g.right, cy, vec![item]);
        let rect = Rect {
            x: card.x + INSET,
            y: cy - 10.0,
            w: row_text_w(card, x),
            h: 20.0,
        };
        self.text(rect, title, Font::Label, Tone::Primary, Align::Left);
    }

    /// A small uppercase title across a card at `y`, with a hairline above
    /// it unless it opens the card.
    fn sub_header(&mut self, card: Rect, y: f32, label: String, line: bool) {
        if line {
            self.divider(card, y);
        }
        let rect = Rect {
            x: card.x + INSET,
            y: y + (SUBHEAD_H - EYEBROW_H) / 2.0 + 2.0,
            w: card.w - 2.0 * INSET,
            h: EYEBROW_H,
        };
        self.text(
            rect,
            label.to_uppercase(),
            Font::Eyebrow,
            Tone::Secondary,
            Align::Left,
        );
    }

    fn button_w(&self, labels: &[&str], kind: ButtonKind) -> f32 {
        let widest = labels
            .iter()
            .map(|s| self.w(s, Font::Control))
            .fold(0.0, f32::max);
        match kind {
            ButtonKind::Link | ButtonKind::Disclosure(_) => widest + 2.0 * LINK_PAD + LINK_GLYPH_W,
            ButtonKind::External => ICON_BUTTON,
            _ => (widest + 2.0 * BUTTON_PAD).max(BUTTON_MIN_W),
        }
    }

    /// Buttons right-aligned at `right` in the order given, centered on `cy`.
    /// Each is `(hit, label, kind, enabled, width)`. Returns the left edge.
    fn buttons(
        &mut self,
        right: f32,
        cy: f32,
        items: Vec<(Hit, String, ButtonKind, bool, f32)>,
    ) -> f32 {
        let total: f32 =
            items.iter().map(|i| i.4).sum::<f32>() + GAP * (items.len().max(1) - 1) as f32;
        let mut x = right - total;
        let left = x;
        for (hit, label, kind, enabled, w) in items {
            let h = match kind {
                ButtonKind::Link | ButtonKind::Disclosure(_) => CONTROL_H,
                ButtonKind::External => ICON_BUTTON,
                _ => BUTTON_H,
            };
            self.l.controls.push(Control::Button(Button {
                hit,
                rect: Rect {
                    x,
                    y: cy - h / 2.0,
                    w,
                    h,
                },
                label,
                kind,
                enabled,
            }));
            x += w + GAP;
        }
        left
    }

    fn sidebar(&mut self, clearable: bool) {
        self.l.logo = Rect {
            x: NAV_X + 8.0,
            y: 22.0,
            w: LOGO,
            h: LOGO,
        };
        let brand_x = self.l.logo.right() + 8.0;
        self.l.brand = Some(Text {
            // No fill or divider marks the sidebar's edge, so the brand may
            // run into the gutter, up to half a gap before the content
            // column. DM Sans 600 draws "Vale" at 16 px about
            // 40 px wide; the estimate is well inside what the sidebar has.
            rect: Rect {
                x: brand_x,
                y: 22.0,
                w: SIDEBAR_W + PAD - GAP / 2.0 - brand_x,
                h: LOGO,
            },
            text: "Vale".into(),
            font: Font::Brand,
            tone: Tone::Primary,
            align: Align::Left,
        });
        let field = search_field_rect();
        self.l.search_glyph = Rect {
            x: field.x + 10.0,
            y: field.y + (field.h - 16.0) / 2.0,
            w: 16.0,
            h: 16.0,
        };
        self.l.search_clear = clearable.then(|| Rect {
            x: field.right() - 4.0 - 24.0,
            y: field.y + (field.h - 24.0) / 2.0,
            w: 24.0,
            h: 24.0,
        });
        for (i, s) in Section::ALL.into_iter().enumerate() {
            let pill = Rect {
                x: NAV_X,
                y: NAV_Y + i as f32 * (NAV_H + NAV_GAP),
                w: NAV_W,
                h: NAV_H,
            };
            let glyph = Rect {
                x: pill.x + 10.0,
                y: pill.y,
                w: 24.0,
                h: NAV_H,
            };
            let label_x = glyph.right() + 8.0;
            let label = Text {
                rect: Rect {
                    x: label_x,
                    y: pill.y,
                    w: pill.right() - 8.0 - label_x,
                    h: NAV_H,
                },
                text: self.t(s.key()),
                font: Font::Nav,
                tone: Tone::Primary,
                align: Align::Left,
            };
            self.l.nav.push(Nav {
                section: s,
                pill,
                glyph,
                label,
            });
        }
    }
}

/// The whole window for `section` at the minimum client size (what the
/// tests lay out against; the window uses `layout_in`).
#[cfg(test)]
pub fn layout(section: Section, s: &State, m: &dyn Measure) -> Layout {
    layout_in(section, s, m, (CLIENT_W, CLIENT_H))
}

/// The whole window for `section` in a client area of `client` logical
/// pixels (never smaller than `CLIENT_W` x `CLIENT_H`).
pub fn layout_in(section: Section, s: &State, m: &dyn Measure, client: (f32, f32)) -> Layout {
    let g = Geom::new(client);
    let mut b = Builder {
        m,
        lang: s.lang,
        l: Layout::default(),
        y: FIRST_CARD_Y,
        g,
        card_title: None,
        next_title: None,
    };
    b.sidebar(s.search.as_ref().is_some_and(|v| !v.query.is_empty()));
    let title = match &s.search {
        Some(v) => crate::i18n::search_count(s.lang, v.hits.len()),
        None => b.t(section.key()),
    };
    b.l.title = Some(Text {
        rect: Rect {
            x: b.g.content_x,
            y: TITLE_Y,
            w: b.g.content_w,
            h: TITLE_H,
        },
        text: title,
        font: Font::Title,
        tone: Tone::Primary,
        align: Align::Left,
    });
    if let Some(v) = &s.search {
        search_page(&mut b, v);
        scroll(&mut b.l, v.scroll, g);
        // The sidebar field never scrolls with the content.
        b.l.fields.insert(0, (Field::Search, search_field_rect()));
        return b.l;
    }
    match section {
        Section::General => general(&mut b, s),
        Section::Appearance => appearance(&mut b, s),
        Section::Cat => cat_page(&mut b, s),
        Section::Panel => panel_page(&mut b, s),
        Section::Widgets => widgets_page(&mut b, s),
        Section::Clipboard => clipboard_page(&mut b, s),
        Section::Hotkeys => hotkeys_page(&mut b, s),
        Section::Features => features_page(&mut b, s),
        Section::Integrations => integrations(&mut b, s),
        Section::About => about(&mut b, s),
    }
    scroll(&mut b.l, s.scroll, g);
    b.l.fields.insert(0, (Field::Search, search_field_rect()));
    b.l
}

fn search_field_rect() -> Rect {
    Rect {
        x: NAV_X,
        y: SEARCH_Y,
        w: NAV_W,
        h: SEARCH_H,
    }
}

/// The results page: one card with a row per hit (label and description
/// left, where it is on the right), then the keys footnote; or, with no
/// hit, the empty lines centred.
fn search_page(b: &mut Builder, v: &SearchView) {
    let lang = b.lang;
    if v.hits.is_empty() {
        let mut line = |y: f32, h: f32, s: String, font: Font, tone: Tone| {
            let rect = Rect {
                x: b.g.content_x,
                y,
                w: b.g.content_w,
                h,
            };
            b.text(rect, s, font, tone, Align::Center);
        };
        let y = FIRST_CARD_Y + 40.0;
        line(
            y,
            24.0,
            crate::i18n::search_empty(lang, &v.query),
            Font::Label,
            Tone::Primary,
        );
        line(
            y + 28.0,
            16.0,
            text(lang, Key::SettingsSearchEmptyHint).to_owned(),
            Font::Desc,
            Tone::Secondary,
        );
        return;
    }
    let heights: Vec<f32> = v
        .hits
        .iter()
        .map(|h| if h.desc.is_some() { ROW_H } else { FIELD_ROW_H })
        .collect();
    let card = b.card(heights.iter().sum());
    let inner = card.w - 2.0 * INSET;
    let x = card.x + INSET;
    let mut y = card.y;
    for (i, (h, row_h)) in v.hits.iter().zip(&heights).enumerate() {
        if i > 0 {
            b.divider(card, y);
        }
        let row = Rect {
            x: card.x,
            y,
            w: card.w,
            h: *row_h,
        };
        b.l.controls.push(Control::Area {
            hit: Hit::SearchResult(i),
            rect: row,
        });
        if i == v.selected {
            b.l.selected_row = Some(row);
        }
        // The place gives way first: it takes what the label leaves.
        let label_need = b.w(&h.label, Font::Label).min(inner);
        let place_w = b
            .w(&h.place, Font::Desc)
            .min((inner - label_need - GAP).max(0.0));
        let label_w = if place_w > 0.0 { inner - place_w - GAP } else { inner };
        let label_y = if h.desc.is_some() { y + 7.0 } else { y + 12.0 };
        let label = b.text(
            Rect {
                x,
                y: label_y,
                w: label_w,
                h: 20.0,
            },
            h.label.clone(),
            Font::Label,
            Tone::Primary,
            Align::Left,
        );
        if let Some(range) = &h.mark {
            b.l.marks.push((label, range.clone()));
        }
        if place_w > 0.0 {
            b.text(
                Rect {
                    x: x + inner - place_w,
                    y: label_y + 2.0,
                    w: place_w,
                    h: 16.0,
                },
                h.place.clone(),
                Font::Desc,
                Tone::Secondary,
                Align::Left,
            );
        }
        if let Some(desc) = &h.desc {
            b.text(
                Rect {
                    x,
                    y: y + 28.0,
                    w: inner,
                    h: 16.0,
                },
                desc.clone(),
                Font::Desc,
                Tone::Secondary,
                Align::Left,
            );
        }
        y += row_h;
    }
    let foot = Rect {
        x: card.x + 2.0,
        y: b.y,
        w: card.w - 4.0,
        h: 16.0,
    };
    b.text(
        foot,
        text(lang, Key::SearchKeys).to_owned(),
        Font::Desc,
        Tone::Secondary,
        Align::Left,
    );
}

/// The scroll that keeps result `selected` inside the viewport of `l` (laid
/// out at `scroll`): `scroll` itself when the row is already in view, else
/// the nearest edge.
pub fn search_scroll_for(l: &Layout, selected: usize, scroll: f32) -> f32 {
    let Some(v) = l.viewport else {
        return scroll;
    };
    let Some(row) = l.controls.iter().find_map(|c| match c {
        Control::Area {
            hit: Hit::SearchResult(i),
            rect,
        } if *i == selected => Some(*rect),
        _ => None,
    }) else {
        return scroll;
    };
    let top = row.y + l.scroll;
    let bottom = top + row.h;
    let wanted = if top - scroll < v.y {
        top - v.y
    } else if bottom - scroll > v.bottom() {
        bottom - v.bottom()
    } else {
        scroll
    };
    wanted.clamp(0.0, l.scroll_max)
}

/// A section whose cards run past the window's bottom margin scrolls: its
/// content (not the sidebar or title) moves up by `scroll`, kept in range,
/// inside a viewport from `VIEW_TOP` to the window's bottom.
fn scroll(l: &mut Layout, scroll: f32, g: Geom) {
    // A note under the last card counts too.
    let bottom = l
        .cards
        .iter()
        .map(Rect::bottom)
        .chain(l.texts.iter().map(|t| t.rect.bottom()))
        .fold(0.0, f32::max);
    let max = (bottom - (g.client_h - PAD)).max(0.0);
    if max <= 0.0 {
        return;
    }
    let dy = -scroll.clamp(0.0, max);
    l.viewport = Some(Rect {
        x: SIDEBAR_W,
        y: VIEW_TOP,
        w: g.client_w - SIDEBAR_W,
        h: g.client_h - VIEW_TOP,
    });
    l.scroll_max = max;
    l.scroll = -dy;
    let down = |r: &mut Rect| r.y += dy;
    for r in l.cards.iter_mut().chain(l.dividers.iter_mut()) {
        down(r);
    }
    for t in &mut l.texts {
        down(&mut t.rect);
    }
    for c in &mut l.controls {
        c.shift(dy);
    }
    for c in &mut l.chips {
        down(&mut c.rect);
        down(&mut c.dot);
        down(&mut c.label.rect);
    }
    for (_, r) in &mut l.fields {
        down(r);
    }
    for g in &mut l.glyphs {
        down(&mut g.rect);
    }
    for r in &mut l.rows {
        down(&mut r.rect);
    }
    for t in &mut l.tiles {
        down(&mut t.rect);
        down(&mut t.preview);
    }
    for t in &mut l.tags {
        down(&mut t.rect);
    }
    for bar in &mut l.bars {
        down(&mut bar.rect);
    }
    for (_, top) in &mut l.card_tops {
        *top += dy;
    }
    for r in &mut l.search_rows {
        down(&mut r.rect);
    }
    for r in [
        &mut l.preview,
        &mut l.cat_preview,
        &mut l.about_logo,
        &mut l.note_glyph,
        &mut l.lifted,
        &mut l.selected_row,
    ]
    .into_iter()
    .flatten()
    {
        down(r);
    }
}

fn index_of<T: PartialEq>(all: &[T], v: &T) -> usize {
    all.iter().position(|x| x == v).unwrap_or(0)
}

/// An uppercase title over the card that follows (the whole content width).
fn titled(b: &mut Builder, key: Key) {
    b.eyebrow(key, b.g.content_w - 4.0);
}

/// Tampilan: the preview, then the cards "Island", "Notch" and "Jendela".
fn appearance(b: &mut Builder, s: &State) {
    let preview = b.card(PREVIEW_H);
    b.l.preview = Some(preview);
    titled(b, Key::GroupIsland);
    let card = b.card(7.0 * ROW_H);
    let rows: [f32; 7] = std::array::from_fn(|i| card.y + i as f32 * ROW_H);
    let cy = |y: f32| y + ROW_H / 2.0;

    let styles = [
        (Style::Pill, Key::StylePill),
        (Style::Notch, Key::StyleNotch),
    ];
    let items = styles
        .iter()
        .map(|(v, k)| (Hit::Style(*v), b.t(*k)))
        .collect();
    let selected = index_of(&[Style::Pill, Style::Notch], &s.style);
    let x = b.segmented(Group::Style, b.g.right, cy(rows[0]), items, selected);
    let desc = Some((b.t(Key::IslandStyleDesc), Tone::Secondary));
    b.row_text(card, rows[0], b.t(Key::IslandStyle), desc, false, x);

    let total = Accent::ALL.len() as f32 * SWATCH + (Accent::ALL.len() - 1) as f32 * SWATCH_GAP;
    let x0 = b.g.right - total;
    let items = Accent::ALL
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let r = Rect {
                x: x0 + i as f32 * (SWATCH + SWATCH_GAP),
                y: cy(rows[1]) - SWATCH / 2.0,
                w: SWATCH,
                h: SWATCH,
            };
            (*a, r)
        })
        .collect();
    b.l.controls.push(Control::Swatches {
        items,
        selected: s.accent,
    });
    let desc = Some((b.t(accent_key(s.accent)), Tone::Secondary));
    b.l.accent_desc = b.row_text(
        card,
        rows[1],
        b.t(Key::AccentColor),
        desc,
        false,
        x0 - SWATCH_SLOP,
    );
    b.divider(card, rows[1]);

    // "Warna dasar": Ikuti kucing first, then the five fills, as swatches;
    // the row's description is the chosen name (and what Auto gives now).
    let n = Surface::ALL.len() as f32;
    let total = n * SWATCH + (n - 1.0) * SWATCH_GAP;
    let x0 = b.g.right - total;
    let items = Surface::ALL
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let r = Rect {
                x: x0 + i as f32 * (SWATCH + SWATCH_GAP),
                y: cy(rows[2]) - SWATCH / 2.0,
                w: SWATCH,
                h: SWATCH,
            };
            (*v, r)
        })
        .collect();
    b.l.controls.push(Control::SurfaceSwatches {
        items,
        selected: s.surface,
        enabled: true,
    });
    let name = surface_label(b.lang, s.surface, s.coat(), s.robot);
    let desc = Some((name, Tone::Secondary));
    b.row_text(
        card,
        rows[2],
        b.t(Key::IslandSurface),
        desc,
        false,
        x0 - SWATCH_SLOP,
    );
    b.divider(card, rows[2]);

    // "Warna notch": Polos, Gradasi or Jadi muka. Jadi muka is the mascot's
    // face, so with the mascot off it is faded and takes no click.
    let items = NotchStyle::ALL
        .iter()
        .map(|v| (Hit::NotchStyle(*v), b.t(notch_style_key(*v))))
        .collect();
    let x = b.segmented_each(
        Group::NotchStyle,
        b.g.right,
        cy(rows[3]),
        items,
        index_of(NotchStyle::ALL, &s.notch_style),
        true,
        &[true, true, s.robot],
    );
    let desc = Some((notch_style_desc(b.lang, s), Tone::Secondary));
    b.row_text(card, rows[3], b.t(Key::NotchStyle), desc, false, x);
    b.divider(card, rows[3]);

    // "Font": the typeface of the notch, the panel and this window. Separate
    // from the surface; no presets.
    let items = [
        (UiFont::Sans, Key::UiFontSans),
        (UiFont::Mono, Key::UiFontMono),
    ]
    .iter()
    .map(|(v, k)| (Hit::UiFont(*v), b.t(*k)))
    .collect();
    let x = b.segmented(
        Group::Font,
        b.g.right,
        cy(rows[4]),
        items,
        index_of(UiFont::ALL, &s.font),
    );
    let desc = Some((b.t(Key::UiFontDesc), Tone::Secondary));
    b.row_text(card, rows[4], b.t(Key::UiFont), desc, false, x);
    b.divider(card, rows[4]);

    let x = b.toggle(Hit::IdleClock, b.g.right, cy(rows[5]), s.idle_clock);
    let desc = Some((b.t(Key::IdleClockDesc), Tone::Secondary));
    b.row_text(card, rows[5], b.t(Key::IdleClock), desc, false, x);
    b.divider(card, rows[5]);

    let x = b.toggle(
        Hit::EqFollowAudio,
        b.g.right,
        cy(rows[6]),
        s.eq_follow_audio,
    );
    let desc = Some((b.t(Key::EqFollowAudioDesc), Tone::Secondary));
    b.row_text(card, rows[6], b.t(Key::EqFollowAudio), desc, false, x);
    b.divider(card, rows[6]);

    notch_card(b, s);

    titled(b, Key::GroupWindow);
    let card = b.card(ROW_H);
    let modes = [
        (WindowTheme::System, Key::ModeSystem),
        (WindowTheme::Dark, Key::ModeDark),
        (WindowTheme::Light, Key::ModeLight),
    ];
    let items = modes
        .iter()
        .map(|(v, k)| (Hit::WindowMode(*v), b.t(*k)))
        .collect();
    let x = b.segmented(
        Group::Window,
        b.g.right,
        card.y + ROW_H / 2.0,
        items,
        index_of(WindowTheme::ALL, &s.window),
    );
    let desc = Some((b.t(Key::WindowModeDesc), Tone::Secondary));
    b.row_text(card, card.y, b.t(Key::WindowMode), desc, false, x);
}

pub fn notch_style_key(v: NotchStyle) -> Key {
    match v {
        NotchStyle::Plain => Key::NotchStylePlain,
        NotchStyle::Gradient => Key::NotchStyleGradient,
        NotchStyle::Face => Key::NotchStyleFace,
    }
}

/// Under "Warna notch": Polos says what it is; the others say where the
/// colour comes from ("Gradasi · dari Terakota", or the accent name with
/// the mascot off). Only a stored Jadi muka with the mascot off says that
/// it needs the mascot.
fn notch_style_desc(lang: Lang, s: &State) -> String {
    let name = text(lang, notch_style_key(s.notch_style));
    match s.notch_style {
        NotchStyle::Face if !s.robot => text(lang, Key::NotchStyleNeedsMascot).to_owned(),
        NotchStyle::Plain => text(lang, Key::NotchStylePlainDesc).to_owned(),
        _ => {
            let from = if s.robot {
                text(lang, coat_key(s.coat()))
            } else {
                text(lang, accent_key(s.accent))
            };
            format!("{name} · {} {from}", text(lang, Key::NotchStyleFrom))
        }
    }
}

/// The name of a surface choice: "Espresso", ...; Ikuti kucing says what it
/// gives for the cat now ("Ikuti kucing · Laut").
pub fn surface_label(lang: Lang, surface: Surface, coat: Coat, robot: bool) -> String {
    let name = |v: Surface| text(lang, surface_key(v));
    match surface {
        Surface::Auto => format!("{} · {}", name(surface), name(surface.resolve(coat, robot))),
        v => name(v).to_owned(),
    }
}

pub fn surface_key(v: Surface) -> Key {
    match v {
        Surface::Auto => Key::SurfaceAuto,
        Surface::Espresso => Key::SurfaceEspresso,
        Surface::Graphite => Key::SurfaceGraphite,
        Surface::Sea => Key::SurfaceSea,
        Surface::Night => Key::SurfaceNight,
        Surface::Plum => Key::SurfacePlum,
        Surface::Terminal => Key::SurfaceTerminal,
    }
}

pub fn cat_color_key(v: CatColor) -> Key {
    match v {
        CatColor::Terracotta => Key::CatColorTerracotta,
        CatColor::Calico => Key::CatColorCalico,
        CatColor::White => Key::CatColorWhite,
        CatColor::Black => Key::CatColorBlack,
    }
}

pub fn mascot_key(v: Mascot) -> Key {
    match v {
        Mascot::Cat => Key::MascotCat,
        Mascot::Falk => Key::MascotFalk,
        Mascot::Octopus => Key::MascotOctopus,
        Mascot::Corgi => Key::MascotCorgi,
    }
}

/// A coat's name: the cat's, the falk's, the octopus's or the corgi's.
pub fn coat_key(v: Coat) -> Key {
    match v {
        Coat::Cat(c) => cat_color_key(c),
        Coat::Falk(FalkColor::Lutino) => Key::FalkColorLutino,
        Coat::Falk(FalkColor::Grey) => Key::FalkColorGrey,
        Coat::Falk(FalkColor::WhiteFace) => Key::FalkColorWhiteFace,
        Coat::Octopus(OctopusColor::Coral) => Key::OctopusColorCoral,
        Coat::Octopus(OctopusColor::Red) => Key::OctopusColorRed,
        Coat::Octopus(OctopusColor::Purple) => Key::OctopusColorPurple,
        Coat::Octopus(OctopusColor::Blue) => Key::OctopusColorBlue,
        Coat::Corgi(CorgiColor::Jeruk) => Key::CorgiColorJeruk,
        Coat::Corgi(CorgiColor::Karamel) => Key::CorgiColorKaramel,
        Coat::Corgi(CorgiColor::Merle) => Key::CorgiColorMerle,
        Coat::Corgi(CorgiColor::Krem) => Key::CorgiColorKrem,
    }
}

/// What a click on a coat's swatch picks.
pub fn coat_hit(v: Coat) -> Hit {
    match v {
        Coat::Cat(c) => Hit::CatColor(c),
        Coat::Falk(c) => Hit::FalkColor(c),
        Coat::Octopus(c) => Hit::OctopusColor(c),
        Coat::Corgi(c) => Hit::CorgiColor(c),
    }
}

pub fn accessory_key(v: CatAccessory) -> Key {
    match v {
        CatAccessory::None => Key::AccNone,
        CatAccessory::Glasses => Key::AccGlasses,
        CatAccessory::Bow => Key::AccBow,
        CatAccessory::Nightcap => Key::AccNightcap,
        CatAccessory::Scarf => Key::AccScarf,
        CatAccessory::Flower => Key::AccFlower,
        CatAccessory::Crown => Key::AccCrown,
        CatAccessory::Headphone => Key::AccHeadphone,
        CatAccessory::Sailor => Key::AccSailor,
        CatAccessory::Bowtie => Key::AccBowtie,
        CatAccessory::Bandana => Key::AccBandana,
    }
}

/// "190 px": a size slider's value.
pub fn px_value(px: u32) -> String {
    format!("{px} px")
}

/// "30 %": the opacity slider's value.
pub fn percent_value(pct: u8) -> String {
    format!("{pct} %")
}

/// "36": the blur slider's value, a bare number.
pub fn plain_value(n: u8) -> String {
    n.to_string()
}

/// The monitor map's height, and the gap under it.
pub const MONITOR_MAP_H: f32 = 96.0;
const MONITOR_MAP_GAP: f32 = 8.0;
/// Space between two rectangles of the map.
const MONITOR_MAP_SPACE: f32 = 4.0;
/// One entry of the Monitor list, and the muted line for a single monitor.
pub const RADIO_H: f32 = 32.0;
const RADIO_NOTE_H: f32 = 24.0;
/// The radio dot's column at the left of an entry, and the padding under the list.
const RADIO_DOT_W: f32 = 30.0;
/// The last radio's label line (20 high, centred in `RADIO_H`) ends
/// `BLOCK_PAD` above the block's bottom.
const MONITOR_BLOCK_PAD: f32 = BLOCK_PAD - (RADIO_H - 20.0) / 2.0;

/// The choice a click on `pick` makes, or `None` when it changes nothing: the
/// monitor is not there, has no device path, or is the choice already.
pub fn monitor_choice(
    pick: MonitorPick,
    monitors: &[MonitorRow],
    current: &NotchMonitor,
) -> Option<NotchMonitor> {
    let want = match pick {
        MonitorPick::Primary => NotchMonitor::Primary,
        MonitorPick::Entry(i) => {
            let m = monitors.get(usize::from(i)).filter(|m| m.selectable)?;
            NotchMonitor::Chosen {
                path: m.path.clone(),
                name: m.name.clone(),
            }
        }
    };
    // Choosing the connected monitor the saved path already names is no change
    // (the saved name may differ in case only).
    let same = match (&want, current) {
        (NotchMonitor::Chosen { path: a, .. }, NotchMonitor::Chosen { path: b, .. }) => {
            crate::notch_monitor::same_path(a, b)
        }
        _ => want == *current,
    };
    (!same).then_some(want)
}

/// One line of the Monitor radio list.
#[derive(Clone, Debug, PartialEq)]
struct MonitorEntry {
    label: String,
    /// The muted text after the label.
    note: String,
    /// `None`: a saved monitor that is not connected, or one with no device
    /// path (listed, not clickable).
    pick: Option<MonitorPick>,
    selected: bool,
    /// Drawn in the secondary colour: it cannot be chosen.
    muted: bool,
    /// The note is a warning ("tidak terhubung").
    warn: bool,
}

/// The place in `monitors` of the connected monitor the saved choice names.
fn chosen_monitor(choice: &NotchMonitor, monitors: &[MonitorRow]) -> Option<usize> {
    match choice {
        NotchMonitor::Primary => None,
        NotchMonitor::Chosen { path, .. } => monitors
            .iter()
            .position(|m| m.selectable && crate::notch_monitor::same_path(&m.path, path)),
    }
}

/// The Monitor list: "Monitor utama", each connected monitor, and the saved
/// one when it is not connected (selected, not clickable).
fn monitor_entries(lang: Lang, s: &State) -> Vec<MonitorEntry> {
    let primary_n = s
        .monitors
        .iter()
        .find(|m| m.primary)
        .or(s.monitors.first())
        .map(|m| m.number);
    let chosen = chosen_monitor(&s.notch_monitor, s.monitors);
    let mut out = vec![MonitorEntry {
        label: text(lang, Key::MonitorPrimary).to_owned(),
        note: primary_n.map_or(String::new(), |n| crate::i18n::monitor_now(lang, n)),
        pick: Some(MonitorPick::Primary),
        selected: s.notch_monitor == NotchMonitor::Primary,
        muted: false,
        warn: false,
    }];
    for (i, m) in s.monitors.iter().enumerate() {
        out.push(MonitorEntry {
            label: crate::i18n::monitor_entry(m.number, &m.name),
            note: crate::i18n::monitor_size(lang, m.w, m.h, m.primary),
            pick: m.selectable.then_some(MonitorPick::Entry(i as u8)),
            selected: chosen == Some(i),
            muted: !m.selectable,
            warn: false,
        });
    }
    if let NotchMonitor::Chosen { name, .. } = &s.notch_monitor
        && chosen.is_none()
    {
        out.push(MonitorEntry {
            label: if name.trim().is_empty() {
                text(lang, Key::MonitorChoice).to_owned()
            } else {
                name.clone()
            },
            note: text(lang, Key::MonitorNotConnected).to_owned(),
            pick: None,
            selected: true,
            muted: true,
            warn: true,
        });
    }
    out
}

/// The height of the Monitor block at the top of the Notch card: the header
/// row, the map (with monitors listed), the `entries` and the single-monitor note.
fn monitor_block_h(s: &State, entries: usize) -> f32 {
    let map = if s.monitors.is_empty() {
        0.0
    } else {
        MONITOR_MAP_H + MONITOR_MAP_GAP
    };
    let note = if s.monitors.len() == 1 {
        RADIO_NOTE_H
    } else {
        0.0
    };
    ROW_H + map + entries as f32 * RADIO_H + note + MONITOR_BLOCK_PAD
}

/// Each monitor's rectangle (physical px) scaled to fit `area` and centred in
/// it, keeping the real arrangement, with `MONITOR_MAP_SPACE` between
/// neighbours.
pub fn map_rects(monitors: &[crate::arrange::Rect], area: Rect) -> Vec<Rect> {
    let Some(first) = monitors.first() else {
        return Vec::new();
    };
    let (mut left, mut top, mut right, mut bottom) =
        (first.x, first.y, first.right(), first.bottom());
    for m in monitors {
        left = left.min(m.x);
        top = top.min(m.y);
        right = right.max(m.right());
        bottom = bottom.max(m.bottom());
    }
    let (bw, bh) = (((right - left).max(1)) as f32, ((bottom - top).max(1)) as f32);
    let scale = (area.w / bw).min(area.h / bh);
    let (ox, oy) = (
        area.x + (area.w - bw * scale) / 2.0,
        area.y + (area.h - bh * scale) / 2.0,
    );
    let half = MONITOR_MAP_SPACE / 2.0;
    monitors
        .iter()
        .map(|m| Rect {
            x: ox + (m.x - left) as f32 * scale + half,
            y: oy + (m.y - top) as f32 * scale + half,
            w: (m.w as f32 * scale - MONITOR_MAP_SPACE).max(2.0),
            h: (m.h as f32 * scale - MONITOR_MAP_SPACE).max(2.0),
        })
        .collect()
}

/// The top of the Notch card: "Monitor" with "Tandai", the map of the screens
/// and the radio list.
fn monitor_block(b: &mut Builder, card: Rect, s: &State, entries: &[MonitorEntry]) {
    let identify = b.t(Key::MonitorIdentify);
    let w = b.button_w(&[&identify], ButtonKind::Secondary);
    let x = b.buttons(
        b.g.right,
        card.y + ROW_H / 2.0,
        vec![(
            Hit::NotchIdentify,
            identify,
            ButtonKind::Secondary,
            true,
            w,
        )],
    );
    let desc = Some((b.t(Key::MonitorChoiceDesc), Tone::Secondary));
    b.row_text(card, card.y, b.t(Key::MonitorChoice), desc, false, x);
    let mut y = card.y + ROW_H;

    if !s.monitors.is_empty() {
        let area = Rect {
            x: card.x + INSET,
            y,
            w: card.w - 2.0 * INSET,
            h: MONITOR_MAP_H,
        };
        let rects: Vec<crate::arrange::Rect> = s.monitors.iter().map(|m| m.rect).collect();
        let items: Vec<MapItem> = map_rects(&rects, area)
            .into_iter()
            .zip(s.monitors)
            .enumerate()
            .map(|(index, (rect, m))| MapItem {
                index,
                rect,
                number: m.number,
                selectable: m.selectable,
            })
            .collect();
        let list: Vec<(&str, bool)> = s
            .monitors
            .iter()
            .map(|m| (m.path.as_str(), m.primary))
            .collect();
        let lit = crate::notch_monitor::resolve_paths(&s.notch_monitor, &list);
        b.l.controls.push(Control::MonitorMap {
            rect: area,
            items,
            lit,
        });
        y += MONITOR_MAP_H + MONITOR_MAP_GAP;
    }

    let row_x = card.x + 8.0;
    let row_w = card.w - 16.0;
    for e in entries {
        let rect = Rect {
            x: row_x,
            y,
            w: row_w,
            h: RADIO_H,
        };
        b.l.controls.push(Control::Radio {
            hit: e.pick.map(Hit::NotchMonitor),
            rect,
            selected: e.selected,
        });
        let label_x = rect.x + RADIO_DOT_W;
        let room = rect.right() - 10.0 - label_x;
        let label_w = (b.w(&e.label, Font::Control) + 2.0).min(room.max(0.0));
        let tone = if e.muted {
            Tone::Secondary
        } else {
            Tone::Primary
        };
        let label_rect = Rect {
            x: label_x,
            y,
            w: label_w,
            h: RADIO_H,
        };
        b.text(label_rect, e.label.clone(), Font::Control, tone, Align::Left);
        if !e.note.is_empty() {
            let note_x = label_x + label_w + 8.0;
            let note_rect = Rect {
                x: note_x,
                y,
                w: (rect.right() - 10.0 - note_x).max(0.0),
                h: RADIO_H,
            };
            let note_tone = if e.warn { Tone::Warn } else { Tone::Secondary };
            b.text(note_rect, e.note.clone(), Font::Desc, note_tone, Align::Left);
        }
        y += RADIO_H;
    }
    if s.monitors.len() == 1 {
        let rect = Rect {
            x: row_x + RADIO_DOT_W,
            y,
            w: (row_w - RADIO_DOT_W - 10.0).max(0.0),
            h: RADIO_NOTE_H,
        };
        let note = b.t(Key::MonitorOnlyOne);
        b.text(rect, note, Font::Desc, Tone::Secondary, Align::Left);
    }
}

/// The closed island's size and background: width and height sliders, a
/// reset to 190 x 34, "Solid", "Tembus" or "Kaca", and then the rows each
/// fill owns: Opasitas (Tembus), Bagian kaca, Kepekatan kaca and Buram (Kaca,
/// except live, where the blur is fixed and the row is gone).
/// A row that does not apply fades and takes no clicks, and under Jadi muka
/// (always solid) every row below Isi notch does.
fn notch_card(b: &mut Builder, s: &State) {
    titled(b, Key::GroupNotch);
    let entries = monitor_entries(b.lang, s);
    let block = monitor_block_h(s, entries.len());
    let face = effective_style(s.notch_style, s.robot) == NotchStyle::Face;
    let glass = s.notch_fill == NotchFill::Glass;
    let desc_key = if face {
        Key::NotchFillFaceDesc
    } else if glass && s.glass_fallback {
        Key::NotchFillGlassOff
    } else if glass {
        Key::NotchFillGlassDesc
    } else {
        Key::NotchFillDesc
    };
    let fill_items: Vec<(Hit, String)> = [
        (NotchFill::Solid, Key::NotchFillSolid),
        (NotchFill::Transparent, Key::NotchFillTransparent),
        (NotchFill::Glass, Key::NotchFillGlass),
    ]
    .iter()
    .map(|(v, k)| (Hit::NotchFill(*v), b.t(*k)))
    .collect();
    // The two long descriptions break into lines that fit beside their
    // control, and their rows grow by the extra lines.
    let probe = Rect {
        x: b.g.content_x,
        y: 0.0,
        w: b.g.content_w,
        h: 0.0,
    };
    // Live Kaca is kept out of screenshots and recordings; say so once, only
    // when the fill is Kaca on everything (with the panel and notices alone
    // the closed notch is captured), the island shows live and Jadi muka is
    // not on. Joined as the card's other two-sentence descriptions are, with
    // no full stop at the end.
    let mut fill_desc = b.t(desc_key);
    if glass && s.glass_part == GlassPart::All && s.glass_live && !face && !s.glass_fallback {
        fill_desc = format!("{fill_desc}. {}", b.t(Key::NotchFillGlassHidden));
    }
    let fill_lines = b.wrap(
        &fill_desc,
        Font::Desc,
        row_text_w(probe, b.g.right - b.segmented_w(&fill_items)),
    );
    let slider_x = b.g.right - SLIDER_VALUE_W - GAP - SLIDER_W;
    let tint_lines = b.wrap(&b.t(Key::GlassTintDesc), Font::Desc, row_text_w(probe, slider_x));
    // Live Kaca blurs by a fixed amount: a Buram slider would do nothing, so
    // its row is not there and takes no height.
    let buram = !s.glass_live;
    let heights = [
        ROW_H,
        ROW_H,
        ROW_H,
        wrapped_row_h(fill_lines.len()),
        ROW_H,
        ROW_H,
        wrapped_row_h(tint_lines.len()),
        if buram { ROW_H } else { 0.0 },
    ];
    let card = b.card(block + heights.iter().sum::<f32>());
    monitor_block(b, card, s, &entries);
    let mut rows = [card.y + block; 8];
    for i in 1..8 {
        rows[i] = rows[i - 1] + heights[i - 1];
    }
    let cy = |i: usize| rows[i] + heights[i] / 2.0;
    b.divider(card, rows[0]);

    let x = b.slider(
        b.g.right,
        cy(0),
        SliderId::NotchWidth,
        s.notch_width as i32,
        px_value(s.notch_width),
        true,
    );
    b.row_text(card, rows[0], b.t(Key::NotchWidth), None, false, x);

    let x = b.slider(
        b.g.right,
        cy(1),
        SliderId::NotchHeight,
        s.notch_height as i32,
        px_value(s.notch_height),
        true,
    );
    b.row_text(card, rows[1], b.t(Key::NotchHeight), None, false, x);
    b.divider(card, rows[1]);

    let changed = (s.notch_width, s.notch_height) != (NOTCH_W_DEFAULT, NOTCH_H_DEFAULT);
    let reset = b.t(Key::NotchReset);
    let w = b.button_w(&[&reset], ButtonKind::Secondary);
    let x = b.buttons(
        b.g.right,
        cy(2),
        vec![(Hit::NotchReset, reset, ButtonKind::Secondary, changed, w)],
    );
    b.row_text(card, rows[2], b.t(Key::NotchDefaultSize), None, false, x);
    b.divider(card, rows[2]);

    // Jadi muka is always solid: the fill rows fade and take no clicks.
    let x = b.segmented_if(
        Group::NotchFill,
        b.g.right,
        cy(3),
        fill_items,
        index_of(NotchFill::ALL, &s.notch_fill),
        !face,
    );
    b.row_text_lines(card, rows[3], b.t(Key::NotchFill), fill_lines, Tone::Secondary, x);
    b.divider(card, rows[3]);

    let x = b.slider(
        b.g.right,
        cy(4),
        SliderId::NotchOpacity,
        i32::from(s.notch_opacity),
        percent_value(s.notch_opacity),
        s.notch_fill == NotchFill::Transparent && !face,
    );
    b.row_text(card, rows[4], b.t(Key::NotchOpacity), None, false, x);
    b.divider(card, rows[4]);

    let glass_on = glass && !face;
    let items = [
        (GlassPart::All, Key::GlassPartAll),
        (GlassPart::PanelNotices, Key::GlassPartPanel),
    ]
    .iter()
    .map(|(v, k)| (Hit::GlassPart(*v), b.t(*k)))
    .collect();
    let x = b.segmented_if(
        Group::GlassPart,
        b.g.right,
        cy(5),
        items,
        index_of(GlassPart::ALL, &s.glass_part),
        glass_on,
    );
    b.row_text(card, rows[5], b.t(Key::GlassPart), None, false, x);
    b.divider(card, rows[5]);

    let x = b.slider(
        b.g.right,
        cy(6),
        SliderId::GlassTint,
        i32::from(s.glass_tint),
        percent_value(s.glass_tint),
        glass_on,
    );
    b.row_text_lines(card, rows[6], b.t(Key::GlassTint), tint_lines, Tone::Secondary, x);
    b.divider(card, rows[6]);

    if buram {
        let x = b.slider(
            b.g.right,
            cy(7),
            SliderId::GlassBlur,
            i32::from(s.glass_blur),
            plain_value(s.glass_blur),
            glass_on,
        );
        b.row_text(card, rows[7], b.t(Key::GlassBlur), None, false, x);
        b.divider(card, rows[7]);
    }
}

fn page_key(p: Page) -> Key {
    match p {
        Page::Calendar => Key::PageCalendar,
        Page::Pomodoro => Key::PagePomodoro,
        Page::Record => Key::PageRecord,
        Page::Reminders => Key::PageReminders,
        Page::Notes => Key::PageNotes,
        Page::Media => Key::PageMedia,
        Page::Mixer => Key::PageMixer,
        Page::Shelf => Key::PageShelf,
        Page::Search => Key::SearchTitle,
        Page::Clipboard => Key::PageClipboard,
        Page::Notifications => Key::PageNotifications,
        Page::System => Key::PageSystem,
        Page::Cli => Key::PageCli,
        Page::Shortcuts => Key::PageShortcuts,
        Page::Devices => Key::PageDevices,
        Page::Arrange => Key::PageArrange,
    }
}

/// "Halaman panel": the pages shown come first, in the owner's order, each
/// with a drag handle, up and down buttons and "Sembunyikan"; under
/// "Tersembunyi" come the others, each with "Tampilkan". The last page still
/// shown cannot be hidden. The header counts them and restores the defaults.
fn pages_card(b: &mut Builder, s: &State) {
    b.eyebrow(Key::PanelPages, b.g.content_w - 4.0);
    let shown = s.pages.visible();
    let hidden: Vec<Page> = s
        .pages
        .entries()
        .iter()
        .filter(|(_, on)| !on)
        .map(|(p, _)| *p)
        .collect();
    let (n, total) = (shown.len(), s.pages.entries().len());
    let extra = if hidden.is_empty() {
        0.0
    } else {
        SUBHEAD_H + hidden.len() as f32 * ROW_H
    };
    let card = b.card(HEADER_H + n as f32 * ROW_H + extra);
    let title = format!("{}: {n}/{total}", b.t(Key::PagesShown));
    let changed = s.pages != PanelPages::default();
    b.list_header(card, title, Hit::PageReset, changed);

    let top = card.y + HEADER_H;
    let drag = s.drag.filter(|d| d.list == List::Pages);
    let hide = b.t(Key::ListHide);
    // `row_text` starts a name INSET right of its card's edge.
    let text_card = Rect {
        x: card.x + PAGE_NAME_X - INSET,
        w: card.w - (PAGE_NAME_X - INSET),
        ..card
    };
    let glyph_at = |cy: f32| Rect {
        x: card.x + PAGE_ICON_X,
        y: cy - PAGE_ICON / 2.0,
        w: PAGE_ICON,
        h: PAGE_ICON,
    };
    for (slot, item) in display_order(n, drag.as_ref()).into_iter().enumerate() {
        let page = shown[item];
        let held = drag.filter(|d| d.from == item);
        let y = held.map_or(top + slot as f32 * ROW_H, |d| d.top);
        let cy = y + ROW_H / 2.0;
        b.divider(card, top + slot as f32 * ROW_H);
        if held.is_some() {
            b.l.lifted = Some(lifted_rect(card, y));
        }
        b.l.rows.push(ReorderRow {
            list: List::Pages,
            grip: Hit::PageGrip(page),
            rect: Rect {
                x: card.x,
                y,
                w: card.w,
                h: ROW_H,
            },
        });
        b.grip(card, cy, Hit::PageGrip(page));
        b.glyph(
            glyph_at(cy),
            crate::shortcuts::page_icon(page),
            Tone::Secondary,
            false,
        );
        let x = b.icon_button(
            b.g.right,
            cy,
            Hit::PageMove(page, 1),
            Icon::ChevD,
            item + 1 < n,
        );
        let x = b.icon_button(x - 4.0, cy, Hit::PageMove(page, -1), Icon::ChevU, item > 0);
        let locked = n == 1;
        let w = b.button_w(&[&hide], ButtonKind::Secondary);
        let button = (
            Hit::PageOn(page),
            hide.clone(),
            ButtonKind::Secondary,
            !locked,
            w,
        );
        let x = b.buttons(x - GAP, cy, vec![button]);
        let desc = locked.then(|| (b.t(Key::PagesLastShown), Tone::Secondary));
        b.row_text(text_card, y, b.t(page_key(page)), desc, false, x);
    }

    if !hidden.is_empty() {
        let y0 = top + n as f32 * ROW_H;
        b.sub_header(card, y0, b.t(Key::PagesHidden), true);
        let show = b.t(Key::ListShow);
        let w = b.button_w(&[&show], ButtonKind::Secondary);
        for (i, page) in hidden.iter().enumerate() {
            let y = y0 + SUBHEAD_H + i as f32 * ROW_H;
            if i > 0 {
                b.divider(card, y);
            }
            let button = (
                Hit::PageOn(*page),
                show.clone(),
                ButtonKind::Secondary,
                true,
                w,
            );
            let x = b.buttons(b.g.right, y + ROW_H / 2.0, vec![button]);
            b.glyph(
                glyph_at(y + ROW_H / 2.0),
                crate::shortcuts::page_icon(*page),
                Tone::Secondary,
                true,
            );
            b.row_text(text_card, y, b.t(page_key(*page)), None, false, x);
        }
    }
}

/// The raised plate under the row a drag holds, with its top at `y`.
fn lifted_rect(card: Rect, y: f32) -> Rect {
    Rect {
        x: card.x + 4.0,
        y,
        w: card.w - 8.0,
        h: ROW_H,
    }
}

/// A custom tile's target as a description: its kind, then the path or
/// address, cut short with "…" to fit `max_w`.
fn tile_target(b: &Builder, lang: Lang, kind: CustomKind, target: &str, max_w: f32) -> String {
    let kind = match kind {
        CustomKind::App => Key::TileKindApp,
        CustomKind::Folder => Key::TileKindFolder,
        CustomKind::Url => Key::TileKindUrl,
    };
    let head = format!("{} · ", text(lang, kind));
    let mut chars: Vec<char> = target.chars().collect();
    loop {
        let shown: String = chars.iter().collect();
        let line = format!("{head}{shown}");
        if chars.len() == target.chars().count() && b.w(&line, Font::Desc) <= max_w {
            return line;
        }
        if chars.is_empty() || b.w(&format!("{line}…"), Font::Desc) <= max_w {
            return format!("{line}…");
        }
        chars.pop();
    }
}

/// "Pintasan": the tiles shown come first, in the owner's order, each with
/// a drag handle, up and down buttons, "Sembunyikan" and (an own tile)
/// "Hapus"; the header counts them against the twelve the page takes and
/// restores the defaults. Under "Tersedia" are the tiles that are off, by
/// group, each with "+ Tambah" (off while twelve show), and the form that
/// makes a tile of the owner's own. The last tile still shown cannot be
/// hidden; a tile on past the twelfth (a list edited by hand) says it does
/// not show.
fn tiles_card(b: &mut Builder, s: &State) {
    b.eyebrow(Key::Shortcuts, b.g.content_w - 4.0);
    let entries = s.tiles.entries();
    let on_idx: Vec<usize> = (0..entries.len()).filter(|i| entries[*i].1).collect();
    let n = on_idx.len();
    let card = b.card(HEADER_H + n as f32 * ROW_H);
    let title = format!("{}: {}/{MAX_SHOWN}", b.t(Key::TilesShown), n.min(MAX_SHOWN));
    let mut defaults = s.tiles.clone();
    defaults.reset();
    b.list_header(card, title, Hit::TileReset, defaults != s.tiles);

    let top = card.y + HEADER_H;
    let drag = s.drag.filter(|d| d.list == List::Tiles);
    let (hide, delete) = (b.t(Key::ListHide), b.t(Key::Delete));
    let text_card = Rect {
        x: card.x + GRIP_W,
        w: card.w - GRIP_W,
        ..card
    };
    for (slot, item) in display_order(n, drag.as_ref()).into_iter().enumerate() {
        let i = on_idx[item];
        let held = drag.filter(|d| d.from == item);
        let y = held.map_or(top + slot as f32 * ROW_H, |d| d.top);
        let cy = y + ROW_H / 2.0;
        b.divider(card, top + slot as f32 * ROW_H);
        if held.is_some() {
            b.l.lifted = Some(lifted_rect(card, y));
        }
        b.l.rows.push(ReorderRow {
            list: List::Tiles,
            grip: Hit::TileGrip(i),
            rect: Rect {
                x: card.x,
                y,
                w: card.w,
                h: ROW_H,
            },
        });
        b.grip(card, cy, Hit::TileGrip(i));
        let x = b.icon_button(
            b.g.right,
            cy,
            Hit::TileMove(i, 1),
            Icon::ChevD,
            item + 1 < n,
        );
        let x = b.icon_button(x - 4.0, cy, Hit::TileMove(i, -1), Icon::ChevU, item > 0);
        let locked = n == 1;
        let w = b.button_w(&[&hide], ButtonKind::Secondary);
        let button = (
            Hit::TileOn(i),
            hide.clone(),
            ButtonKind::Secondary,
            !locked,
            w,
        );
        let mut x = b.buttons(x - GAP, cy, vec![button]);
        let note = if s.tiles.beyond_limit(i) {
            Some(Key::TileNotShown)
        } else if locked {
            Some(Key::TilesLastShown)
        } else {
            None
        };
        let note = note.map(|k| (b.t(k), Tone::Secondary));
        let (label, desc) = match &entries[i].0 {
            Tile::Builtin(sc) => (b.t(crate::shortcuts::label(*sc)), note),
            Tile::Custom(c) => {
                let w = b.button_w(&[&delete], ButtonKind::Secondary);
                let item = (
                    Hit::TileRemove(i),
                    delete.clone(),
                    ButtonKind::Secondary,
                    true,
                    w,
                );
                x = b.buttons(x - GAP, cy, vec![item]);
                // Why it does not show matters more than where it points.
                let desc = note.unwrap_or_else(|| {
                    let max_w = row_text_w(text_card, x);
                    (
                        tile_target(b, s.lang, c.kind, &c.target, max_w),
                        Tone::Secondary,
                    )
                });
                (c.label.clone(), Some(desc))
            }
        };
        b.row_text(text_card, y, label, desc, false, x);
    }

    available_card(b, s);
}

/// "Tersedia": the tiles that are off, grouped, and the own-shortcut form.
fn available_card(b: &mut Builder, s: &State) {
    let entries = s.tiles.entries();
    let full = s.tiles.full();
    let groups: Vec<(TileGroup, Vec<usize>)> = TileGroup::ALL
        .iter()
        .map(|g| {
            let items: Vec<usize> = (0..entries.len())
                .filter(|i| !entries[*i].1 && group(&entries[*i].0) == *g)
                .collect();
            (*g, items)
        })
        .filter(|(_, items)| !items.is_empty())
        .collect();
    let list_h: f32 = groups
        .iter()
        .map(|(_, items)| SUBHEAD_H + items.len() as f32 * ROW_H)
        .sum();

    // The row that opens the form, or the form itself: heights first.
    let probe = Rect {
        x: b.g.content_x,
        y: 0.0,
        w: b.g.content_w,
        h: 0.0,
    };
    let can_open = s.tiles.customs() < MAX_CUSTOM;
    let open_label = b.t(Key::TileAddOwn);
    let open_w = b.button_w(&[&open_label], ButtonKind::Secondary);
    let desc_key = if can_open {
        Key::TileOwnDesc
    } else {
        Key::TileOwnFull
    };
    let mut desc_lines = vec![b.t(desc_key)];
    if let Some(k) = s.tile_note.filter(|_| can_open) {
        desc_lines.extend(b.wrap(&b.t(k), Font::Desc, row_text_w(probe, b.g.right - open_w)));
    }
    let error_lines = s
        .tile_form
        .and_then(|f| f.error)
        .map(|k| b.wrap(&b.t(k), Font::Desc, b.g.right - b.g.content_x - INSET))
        .unwrap_or_default();
    let error_h = if error_lines.is_empty() {
        0.0
    } else {
        error_lines.len() as f32 * DESC_LINE_H + 8.0
    };
    let tail_h = match s.tile_form {
        Some(_) => FORM_PAD + 3.0 * FIELD_ROW_H + error_h + ROW_H,
        None => wrapped_row_h(desc_lines.len()),
    };

    b.eyebrow(Key::TilesAvailable, b.g.content_w - 4.0);
    let card = b.card(list_h + tail_h);
    let (add, delete) = (b.t(Key::TileAdd), b.t(Key::Delete));
    let add_w = b.button_w(&[&add], ButtonKind::Secondary);
    let delete_w = b.button_w(&[&delete], ButtonKind::Secondary);
    let mut y = card.y;
    for (g, items) in groups {
        let key = match g {
            TileGroup::Pages => Key::TileGroupPages,
            TileGroup::Windows => Key::TileGroupWindows,
            TileGroup::Vale => Key::TileGroupVale,
            TileGroup::Own => Key::TileGroupOwn,
        };
        b.sub_header(card, y, b.t(key), y > card.y);
        y += SUBHEAD_H;
        for (k, i) in items.into_iter().enumerate() {
            let cy = y + ROW_H / 2.0;
            if k > 0 {
                b.divider(card, y);
            }
            let button = (
                Hit::TileOn(i),
                add.clone(),
                ButtonKind::Secondary,
                !full,
                add_w,
            );
            let mut x = b.buttons(b.g.right, cy, vec![button]);
            let note = full.then(|| (b.t(Key::TilePageFull), Tone::Secondary));
            let (label, desc) = match &entries[i].0 {
                Tile::Builtin(sc) => (b.t(crate::shortcuts::label(*sc)), note),
                Tile::Custom(c) => {
                    let item = (
                        Hit::TileRemove(i),
                        delete.clone(),
                        ButtonKind::Secondary,
                        true,
                        delete_w,
                    );
                    x = b.buttons(x - GAP, cy, vec![item]);
                    let desc = note.unwrap_or_else(|| {
                        let max_w = row_text_w(card, x);
                        (
                            tile_target(b, s.lang, c.kind, &c.target, max_w),
                            Tone::Secondary,
                        )
                    });
                    (c.label.clone(), Some(desc))
                }
            };
            b.row_text(card, y, label, desc, false, x);
            y += ROW_H;
        }
    }
    if y > card.y {
        b.divider(card, y);
    }
    match s.tile_form {
        None => {
            let button = (
                Hit::TileFormOpen,
                open_label,
                ButtonKind::Secondary,
                can_open,
                open_w,
            );
            let cy = y + tail_h / 2.0;
            let x = b.buttons(b.g.right, cy, vec![button]);
            let label = b.t(Key::TileGroupOwn);
            b.row_text_lines(card, y, label, desc_lines, Tone::Secondary, x);
        }
        Some(form) => tile_form(b, card, y, form, &error_lines),
    }
}

/// The own-shortcut form, from `y` down: Nama, Jenis, Target (with "Pilih…"
/// for an app or a folder), the message about the last try, "Batal" and
/// "Tambah".
fn tile_form(b: &mut Builder, card: Rect, y: f32, form: TileForm, error: &[String]) {
    let labels = [
        b.t(Key::TileFormName),
        b.t(Key::TileFormKind),
        b.t(Key::TileFormTarget),
    ];
    let label_w = labels
        .iter()
        .map(|l| b.w(l, Font::Label))
        .fold(0.0, f32::max);
    let field_x = card.x + INSET + label_w + 2.0 * GAP;
    let top = y + FORM_PAD;
    let row = |i: usize| top + i as f32 * FIELD_ROW_H;
    for (i, label) in labels.into_iter().enumerate() {
        let rect = Rect {
            x: card.x + INSET,
            y: row(i) + (FIELD_ROW_H - 20.0) / 2.0,
            w: label_w + GAP,
            h: 20.0,
        };
        b.text(rect, label, Font::Label, Tone::Primary, Align::Left);
    }
    let field = |i: usize, right: f32| Rect {
        x: field_x,
        y: row(i) + (FIELD_ROW_H - FIELD_H) / 2.0,
        w: right - field_x,
        h: FIELD_H,
    };
    b.l.fields.push((Field::TileName, field(0, b.g.right)));

    let kinds = [
        (CustomKind::App, Key::TileKindApp),
        (CustomKind::Folder, Key::TileKindFolder),
        (CustomKind::Url, Key::TileKindWeb),
    ];
    let items = kinds
        .iter()
        .map(|(k, key)| (Hit::TileFormKind(*k), b.t(*key)))
        .collect();
    let selected = index_of(&CustomKind::ALL, &form.kind);
    let kind_cy = row(1) + FIELD_ROW_H / 2.0;
    b.segmented(Group::TileKind, b.g.right, kind_cy, items, selected);

    let mut right = b.g.right;
    if form.kind != CustomKind::Url {
        let label = b.t(Key::TileBrowse);
        let w = b.button_w(&[&label], ButtonKind::Secondary);
        let button = (Hit::TileBrowse, label, ButtonKind::Secondary, true, w);
        right = b.buttons(b.g.right, row(2) + FIELD_ROW_H / 2.0, vec![button]) - GAP;
    }
    b.l.fields.push((Field::TileTarget, field(2, right)));

    let mut y = row(3);
    if !error.is_empty() {
        for (i, line) in error.iter().enumerate() {
            let rect = Rect {
                x: card.x + INSET,
                y: y + 2.0 + i as f32 * DESC_LINE_H,
                w: b.g.right - card.x - INSET,
                h: 16.0,
            };
            b.text(rect, line.clone(), Font::Desc, Tone::Bad, Align::Left);
        }
        y += error.len() as f32 * DESC_LINE_H + 8.0;
    }
    let (cancel, add) = (b.t(Key::Cancel), b.t(Key::TileFormAdd));
    let items = vec![
        (
            Hit::TileFormCancel,
            cancel.clone(),
            ButtonKind::Secondary,
            true,
            b.button_w(&[&cancel], ButtonKind::Secondary),
        ),
        (
            Hit::TileFormAdd,
            add.clone(),
            ButtonKind::Primary,
            true,
            b.button_w(&[&add], ButtonKind::Primary),
        ),
    ];
    b.buttons(b.g.right, y + ROW_H / 2.0, items);
}

/// The width left for a row's label and description, left of `control_x`.
fn row_text_w(card: Rect, control_x: f32) -> f32 {
    (control_x - 2.0 * GAP - (card.x + INSET)).max(0.0)
}

/// A row whose description takes `lines` lines.
fn wrapped_row_h(lines: usize) -> f32 {
    ROW_H + lines.saturating_sub(1) as f32 * DESC_LINE_H
}

/// "10 mnt", "10 min": the sleep stepper's value.
pub fn sleep_value(lang: Lang, minutes: u32) -> String {
    format!("{minutes} {}", text(lang, Key::MinutesShort))
}

/// The height of the Kucing preview card: the cat's tile and the idle notch
/// above, the expression chips under them.
pub const CAT_PREVIEW_H: f32 = 158.0;
/// The cat's tile in the preview (the cat about 64 px on it).
pub const CAT_TILE: f32 = 96.0;
/// The tiles of the "Maskot" and "Aksesori" rows.
const ACC_TILE: f32 = 54.0;
/// The "Aksesori" row with one row of tiles under its label (the block
/// rule: `BLOCK_PAD` under it); each further row of tiles adds
/// `ACC_TILE + ACC_ROW_GAP`.
const ACC_ROW_H: f32 = ROW_H + ACC_TILE + BLOCK_PAD;
const ACC_ROW_GAP: f32 = BLOCK_PAD;
/// The least room between two accessory tiles in one row; below it they
/// wrap into rows of `ACC_PER_ROW`: eleven make 6 + 5, no orphan last tile.
const ACC_GAP_MIN: f32 = GAP;
const ACC_PER_ROW: usize = 6;
/// The "Maskot" row: its tiles with 12 px above and below.
const MASCOT_ROW_H: f32 = ACC_TILE + 24.0;

/// How many accessory tiles share a row `width` wide: all `n` when they fit
/// with `ACC_GAP_MIN` between them, else `ACC_PER_ROW`.
fn accessory_per_row(width: f32, n: usize) -> usize {
    let fits = n as f32 * ACC_TILE + n.saturating_sub(1) as f32 * ACC_GAP_MIN <= width;
    if fits { n } else { n.min(ACC_PER_ROW) }
}

/// Maskot: the preview, then the cards "Maskot", "Gerak" and "Sapaan". While
/// the mascot is off the rows that need it fade and take no clicks;
/// "Mengecil jadi mata" does not need it (the eyes show without it).
fn cat_page(b: &mut Builder, s: &State) {
    let preview = b.card(CAT_PREVIEW_H);
    b.l.cat_preview = Some(preview);
    let items: Vec<(Hit, String)> = CatFace::ALL
        .iter()
        .map(|f| (Hit::CatFace(*f), b.t(f.key())))
        .collect();
    let selected = index_of(&CatFace::ALL, &s.cat_face);
    b.segmented(
        Group::CatFace,
        b.g.right,
        preview.bottom() - 12.0 - CONTROL_H / 2.0,
        items,
        selected,
    );

    let on = s.robot;
    titled(b, Key::GroupCat);
    // The accessories wrap when the eleven do not fit the card's width.
    let tiles = CatAccessory::ALL;
    let span = b.g.right - (b.g.content_x + INSET);
    let per_row = accessory_per_row(span, tiles.len());
    let acc_rows = tiles.len().div_ceil(per_row);
    let acc_h = ACC_ROW_H + (acc_rows - 1) as f32 * (ACC_TILE + ACC_ROW_GAP);
    // "Gaya": what the mascots are drawn as, or why they are flat.
    let looks: Vec<(Hit, String)> = [
        (MascotLook::Datar, Key::MascotLookFlat),
        (MascotLook::BuluAsli, Key::MascotLookFur),
        (MascotLook::LampuTidur, Key::MascotLookLamp),
    ]
    .iter()
    .map(|(v, k)| (Hit::MascotLook(*v), b.t(*k)))
    .collect();
    let looks_w = b.segment_widths(&looks).iter().sum::<f32>() + 2.0 * SEG_PAD;
    let note = match s.look_note {
        LookNote::None => Key::MascotLookDesc,
        LookNote::Preparing => Key::MascotLookPreparing,
        LookNote::Unsupported => Key::MascotLookUnsupported,
    };
    let look_desc = b.wrap(&b.t(note), Font::Desc, span - looks_w - 2.0 * GAP);
    let look_h = wrapped_row_h(look_desc.len());
    let card = b.card(MASCOT_ROW_H + look_h + 3.0 * ROW_H + acc_h);
    let look_y = card.y + MASCOT_ROW_H;
    let rows = [
        card.y,
        look_y + look_h,
        look_y + look_h + ROW_H,
        look_y + look_h + 2.0 * ROW_H,
        look_y + look_h + 3.0 * ROW_H,
    ];
    let cy = |y: f32| y + ROW_H / 2.0;

    // "Maskot": a tile for each, the chosen one's name as the description.
    let n = Mascot::ALL.len() as f32;
    let x0 = b.g.right - (n * ACC_TILE + (n - 1.0) * SWATCH_GAP);
    let items = Mascot::ALL
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let r = Rect {
                x: x0 + i as f32 * (ACC_TILE + SWATCH_GAP),
                y: rows[0] + (MASCOT_ROW_H - ACC_TILE) / 2.0,
                w: ACC_TILE,
                h: ACC_TILE,
            };
            (*v, r)
        })
        .collect();
    b.l.controls.push(Control::MascotTiles {
        items,
        selected: s.mascot,
        enabled: on,
    });
    let desc = Some((b.t(mascot_key(s.mascot)), Tone::Secondary));
    let text_y = rows[0] + (MASCOT_ROW_H - ROW_H) / 2.0;
    b.row_text(card, text_y, b.t(Key::MascotLabel), desc, false, x0);

    let selected = index_of(MascotLook::ALL, &s.mascot_look);
    let x = b.segmented_if(Group::MascotLook, b.g.right, look_y + look_h / 2.0, looks, selected, on);
    b.row_text_lines(card, look_y, b.t(Key::MascotLookLabel), look_desc, Tone::Secondary, x);
    b.divider(card, look_y);

    let x = b.toggle(Hit::Robot, b.g.right, cy(rows[1]), on);
    let desc = Some((b.t(Key::RobotInNotchDesc), Tone::Secondary));
    b.row_text(card, rows[1], b.t(Key::RobotInNotch), desc, false, x);
    b.divider(card, rows[1]);

    // "Warna": the chosen mascot's coats; the chosen one's name is the
    // description.
    let coats = Coat::all_of(s.mascot);
    let n = coats.len() as f32;
    let x0 = b.g.right - (n * SWATCH + (n - 1.0) * SWATCH_GAP);
    let items = coats
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let r = Rect {
                x: x0 + i as f32 * (SWATCH + SWATCH_GAP),
                y: cy(rows[2]) - SWATCH / 2.0,
                w: SWATCH,
                h: SWATCH,
            };
            (*v, r)
        })
        .collect();
    b.l.controls.push(Control::CoatSwatches {
        items,
        selected: s.coat(),
        enabled: on,
    });
    let desc = Some((b.t(coat_key(s.coat())), Tone::Secondary));
    b.row_text(
        card,
        rows[2],
        b.t(Key::CatColorLabel),
        desc,
        false,
        x0 - SWATCH_SLOP,
    );
    b.divider(card, rows[2]);

    // "Latar: <name>" and "Ubah": the picker lives in Tampilan.
    let change = b.t(Key::CatBackdropChange);
    let w = b.button_w(&[&change], ButtonKind::Secondary);
    let item = (Hit::CatBackdrop, change, ButtonKind::Secondary, on, w);
    let x = b.buttons(b.g.right, cy(rows[3]), vec![item]);
    let shown = s.surface.resolve(s.coat(), s.robot);
    let label = format!(
        "{}: {}",
        b.t(Key::CatBackdrop),
        text(b.lang, surface_key(shown))
    );
    let desc = (s.surface == Surface::Auto).then(|| (b.t(Key::SurfaceAuto), Tone::Secondary));
    b.row_text(card, rows[3], label, desc, false, x);
    b.divider(card, rows[3]);

    // "Aksesori": the chosen one's name, and the tiles below it, spread over
    // the card's width in rows of `per_row`.
    let name = b.t(accessory_key(s.cat_accessory));
    b.row_text(
        card,
        rows[4],
        b.t(Key::CatAccessoryLabel),
        Some((name, Tone::Secondary)),
        false,
        b.g.right,
    );
    let cols = per_row as f32;
    let gap = (span - cols * ACC_TILE) / (cols - 1.0).max(1.0);
    let items = tiles
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let (row, col) = ((i / per_row) as f32, (i % per_row) as f32);
            let r = Rect {
                x: card.x + INSET + col * (ACC_TILE + gap),
                y: rows[4] + ROW_H + row * (ACC_TILE + ACC_ROW_GAP),
                w: ACC_TILE,
                h: ACC_TILE,
            };
            (*v, r)
        })
        .collect();
    b.l.controls.push(Control::AccessoryTiles {
        items,
        selected: s.cat_accessory,
        enabled: on,
    });
    b.divider(card, rows[4]);

    mascot_play_card(b, s);
    cat_motion_card(b, s);

    titled(b, Key::GroupGreeting);
    let line = crate::i18n::greeting_periods_line(b.lang);
    let periods = b.wrap(&line, Font::Desc, b.g.content_w - 2.0 * INSET);
    let n_lines = periods.len();
    let card = b.card(2.0 * ROW_H + note_h(n_lines));
    let x = b.toggle_if(Hit::Greeting, b.g.right, cy(card.y), s.greeting, on);
    let desc = Some((b.t(Key::MorningGreetingDesc), Tone::Secondary));
    b.row_text(card, card.y, b.t(Key::CatGreeting), desc, false, x);
    b.divider(card, card.y + ROW_H);
    for (i, line) in periods.into_iter().enumerate() {
        let rect = Rect {
            x: card.x + INSET,
            y: card.y + ROW_H + NOTE_PAD + i as f32 * DESC_LINE_H,
            w: b.g.content_w - 2.0 * INSET,
            h: 16.0,
        };
        b.text(rect, line, Font::Desc, Tone::Secondary, Align::Left);
    }
    let y = card.y + ROW_H + note_h(n_lines);
    b.divider(card, y);
    let x = b.toggle_if(Hit::SleepReminder, b.g.right, cy(y), s.sleep_reminder, on);
    let desc = Some((b.t(Key::SleepReminderDesc), Tone::Secondary));
    b.row_text(card, y, b.t(Key::SleepReminder), desc, false, x);
}

/// "Otomatis": "Animasi maskot otomatis" with an info button at its right,
/// its description beside the button and the five segments in a block under
/// it; the button opens what each preset does (the active one brighter) and
/// when any of them may start, under the segments. Under a
/// divider, "Tiap jam" the same way, with the hours it plays at. A mascot
/// with no ready story (whatever the clock) gets the rows dimmed and says so.
fn mascot_play_card(b: &mut Builder, s: &State) {
    mascot_play_card_for(b, s, crate::ui::play::trigger::has_ready(s.mascot, true, s.look_shown));
}

/// `mascot_play_card` for a mascot that has a ready story or not (`ready`).
fn mascot_play_card_for(b: &mut Builder, s: &State, ready: bool) {
    let items: Vec<(Hit, String)> = MASCOT_PLAY_ORDER
        .iter()
        .map(|v| (Hit::MascotPlay(*v), b.t(mascot_play_key(*v))))
        .collect();
    let desc_key = if ready {
        Key::MascotPlayDesc
    } else {
        Key::MascotPlayComing
    };
    let w = b.g.content_w - 2.0 * INSET;
    // The label and description end before the info button at the right.
    let desc_w = w - PLAY_INFO - 2.0 * GAP;
    let desc = b.wrap(&b.t(desc_key), Font::Desc, desc_w);
    let head = wrapped_row_h(desc.len());
    // While the explanation is open: each preset's lines with its tone,
    // then the rule.
    let mut list: Vec<(String, Tone)> = Vec::new();
    let mut rule = Vec::new();
    if s.play_info_open {
        for v in MASCOT_PLAY_ORDER {
            let tone = if v == s.mascot_play {
                Tone::Primary
            } else {
                Tone::Secondary
            };
            let info = crate::i18n::mascot_play_info(b.lang, v);
            list.extend(b.wrap(&info, Font::Desc, w).into_iter().map(|l| (l, tone)));
        }
        rule = b.wrap(&b.t(Key::MascotPlayRule), Font::Desc, w);
    }
    let hours_items: Vec<(Hit, String)> = MASCOT_HOURS_ORDER
        .iter()
        .map(|v| (Hit::MascotHours(*v), crate::i18n::hours_label(b.lang, *v)))
        .collect();
    let hours_desc = b.wrap(&b.t(Key::MascotHoursDesc), Font::Desc, w);
    let hours_head = wrapped_row_h(hours_desc.len());
    let hours_line = b.wrap(&crate::i18n::hours_line(b.lang, s.mascot_hours), Font::Desc, w);
    // First row: the segments, and the list and the rule under them when
    // open.
    let list_top = head + CONTROL_H + GAP;
    let rule_top = list_top + list.len() as f32 * DESC_LINE_H + GAP;
    let first_h = if s.play_info_open {
        rule_top + rule.len() as f32 * DESC_LINE_H + BLOCK_PAD
    } else {
        head + CONTROL_H + BLOCK_PAD
    };
    let line_top = hours_head + CONTROL_H + GAP;
    let second_h = line_top + hours_line.len() as f32 * DESC_LINE_H + BLOCK_PAD;
    titled(b, Key::GroupMascotPlay);
    let card = b.card(first_h + second_h);
    let text_end = card.right() - INSET + 2.0 * GAP;
    // The info button at the row's right edge, centred on the label's line.
    let info = Rect {
        x: card.right() - INSET - PLAY_INFO,
        y: card.y + 17.0 - PLAY_INFO / 2.0,
        w: PLAY_INFO,
        h: PLAY_INFO,
    };
    b.l.controls.push(Control::IconButton {
        hit: Hit::MascotPlayInfo(s.play_info_open),
        rect: info,
        icon: Icon::Info,
        enabled: true,
        bare: true,
    });
    b.row_text_lines(
        card,
        card.y,
        b.t(Key::MascotPlayLabel),
        desc,
        Tone::Secondary,
        info.x,
    );
    let left = card.x + INSET;
    let selected = index_of(&MASCOT_PLAY_ORDER, &s.mascot_play);
    let right = left + b.segmented_w(&items);
    let cy = card.y + head + CONTROL_H / 2.0;
    b.segmented_if(Group::MascotPlay, right, cy, items, selected, s.robot && ready);
    let line = |i: usize, top: f32| Rect {
        x: left,
        y: card.y + top + i as f32 * DESC_LINE_H,
        w,
        h: 16.0,
    };
    for (i, (t, tone)) in list.into_iter().enumerate() {
        b.text(line(i, list_top), t, Font::Desc, tone, Align::Left);
    }
    for (i, t) in rule.into_iter().enumerate() {
        b.text(line(i, rule_top), t, Font::Desc, Tone::Secondary, Align::Left);
    }

    // "Tiap jam": dimmed with the first row, and with the preset Mati.
    let y = card.y + first_h;
    b.divider(card, y);
    b.row_text_lines(
        card,
        y,
        b.t(Key::MascotHours),
        hours_desc,
        Tone::Secondary,
        text_end,
    );
    let selected = index_of(&MASCOT_HOURS_ORDER, &s.mascot_hours);
    let right = left + b.segmented_w(&hours_items);
    let cy = y + hours_head + CONTROL_H / 2.0;
    let on = s.robot && ready && s.mascot_play != MascotPlay::Mati;
    b.segmented_if(Group::MascotHours, right, cy, hours_items, selected, on);
    let hours_tone = if on { Tone::Primary } else { Tone::Secondary };
    for (i, t) in hours_line.into_iter().enumerate() {
        b.text(line(i, first_h + line_top), t, Font::Desc, hours_tone, Align::Left);
    }
}

/// The click area of the info button on "Animasi maskot otomatis" (its glyph
/// is drawn 16 px, like the drag handle's).
const PLAY_INFO: f32 = 24.0;

/// "Tiap jam": off, then every 1, 2, 3, 4 and 6 hours.
pub const MASCOT_HOURS_ORDER: [u8; 6] = crate::ui::play::trigger::HOUR_STEPS;

/// Frequent to rare, then greeting only and off (the enum starts at the
/// default, so its own order is not the display order).
pub const MASCOT_PLAY_ORDER: [MascotPlay; 5] = [
    MascotPlay::Sering,
    MascotPlay::Sesekali,
    MascotPlay::Jarang,
    MascotPlay::Sapaan,
    MascotPlay::Mati,
];

fn mascot_play_key(v: MascotPlay) -> Key {
    match v {
        MascotPlay::Sering => Key::PlayOften,
        MascotPlay::Sesekali => Key::PlaySometimes,
        MascotPlay::Jarang => Key::PlayRarely,
        MascotPlay::Sapaan => Key::PlayGreeting,
        MascotPlay::Mati => Key::PlayOff,
    }
}

/// "Gerak": Animasi, Tidur setelah, Ikuti kursor and Mengecil jadi mata. The
/// Animasi description wraps beside its three segments (the design's full
/// sentence) and that row grows by a line.
fn cat_motion_card(b: &mut Builder, s: &State) {
    let modes = [
        (Motion::Full, Key::MotionFull),
        (Motion::Saver, Key::MotionSaver),
        (Motion::Off, Key::MotionOff),
    ];
    let items: Vec<(Hit, String)> = modes
        .iter()
        .map(|(v, k)| (Hit::Motion(*v), b.t(*k)))
        .collect();
    let probe = Rect {
        x: b.g.content_x,
        y: 0.0,
        w: b.g.content_w,
        h: 0.0,
    };
    let desc_w = row_text_w(probe, b.g.right - b.segmented_w(&items));
    let motion_desc = b.wrap(&b.t(Key::RobotMotionDesc), Font::Desc, desc_w);
    let motion_h = wrapped_row_h(motion_desc.len());

    titled(b, Key::GroupMotion);
    let card = b.card(4.0 * ROW_H + motion_h);
    let heights = [motion_h, ROW_H, ROW_H, ROW_H, ROW_H];
    let mut rows = [card.y; 5];
    for i in 1..5 {
        rows[i] = rows[i - 1] + heights[i - 1];
    }
    let cy = |i: usize| rows[i] + heights[i] / 2.0;
    let on = s.robot;

    let selected = index_of(Motion::ALL, &s.robot_motion);
    let x = b.segmented_if(Group::Motion, b.g.right, cy(0), items, selected, on);
    let label = b.t(Key::RobotMotion);
    b.row_text_lines(card, rows[0], label, motion_desc, Tone::Secondary, x);

    let m = s.robot_sleep;
    let x = b.stepper(
        b.g.right,
        cy(1),
        sleep_value(b.lang, m),
        Hit::RobotSleep(-1),
        Hit::RobotSleep(1),
        (m > SLEEP_MIN, m < SLEEP_MAX),
        on && s.robot_motion != Motion::Off,
    );
    let desc = Some((b.t(Key::RobotSleepDesc), Tone::Secondary));
    b.row_text(card, rows[1], b.t(Key::RobotSleep), desc, false, x);
    b.divider(card, rows[1]);

    let x = b.toggle_if(Hit::CatFollow, b.g.right, cy(2), s.cat_follow, on);
    let desc = Some((b.t(Key::CatFollowDesc), Tone::Secondary));
    b.row_text(card, rows[2], b.t(Key::CatFollow), desc, false, x);
    b.divider(card, rows[2]);

    let x = b.toggle_if(Hit::CatDance, b.g.right, cy(3), s.cat_dance, on);
    let desc = Some((b.t(Key::CatDanceDesc), Tone::Secondary));
    b.row_text(card, rows[3], b.t(Key::CatDance), desc, false, x);
    b.divider(card, rows[3]);

    // The eyes need stay-behind off, not the cat.
    let x = b.toggle_if(
        Hit::NotchPeek,
        b.g.right,
        cy(4),
        s.notch_peek,
        !s.stay_behind,
    );
    let desc = if s.stay_behind {
        b.t(Key::CatPeekBehind)
    } else {
        b.t(Key::CatPeekDesc)
    };
    b.row_text(
        card,
        rows[4],
        b.t(Key::CatPeek),
        Some((desc, Tone::Secondary)),
        false,
        x,
    );
    b.divider(card, rows[4]);
}

/// Umum: "Dasar" (language, autostart, the setup again) and "Peringatan"
/// (battery, disk and RAM, and how to turn off Windows' pop-ups). The search
/// hotkey lives in the Tombol pintas section.
fn general(b: &mut Builder, s: &State) {
    titled(b, Key::GroupBasics);
    let card = b.card(3.0 * ROW_H);
    let rows = [card.y, card.y + ROW_H, card.y + 2.0 * ROW_H];
    let cy = |y: f32| y + ROW_H / 2.0;

    let items = vec![
        (Hit::Lang(Lang::Id), b.t(Key::LangIndonesian)),
        (Hit::Lang(Lang::En), b.t(Key::LangEnglish)),
    ];
    let selected = usize::from(s.lang == Lang::En);
    let x = b.segmented(Group::Lang, b.g.right, cy(rows[0]), items, selected);
    let desc = Some((b.t(Key::LanguageDesc), Tone::Secondary));
    b.row_text(card, rows[0], b.t(Key::Language), desc, false, x);

    let x = b.toggle(Hit::Autostart, b.g.right, cy(rows[1]), s.autostart);
    let desc = Some((b.t(Key::AutostartDesc), Tone::Secondary));
    b.row_text(card, rows[1], b.t(Key::Autostart), desc, false, x);
    b.divider(card, rows[1]);

    let label = b.t(Key::SetupRun);
    let w = b.button_w(&[&label], ButtonKind::Secondary);
    let item = (Hit::RunSetup, label, ButtonKind::Secondary, true, w);
    let x = b.buttons(b.g.right, cy(rows[2]), vec![item]);
    let desc = Some((b.t(Key::SetupRowDesc), Tone::Secondary));
    b.row_text(card, rows[2], b.t(Key::SetupRow), desc, false, x);
    b.divider(card, rows[2]);

    titled(b, Key::GroupAlerts);
    warnings_card(b, s);
}

/// "Peringatan" (its title is `general`'s): the battery, disk and RAM
/// steppers and the Windows pop-ups help. The battery stepper is off on a PC
/// without one.
fn warnings_card(b: &mut Builder, s: &State) {
    let card = b.card(4.0 * ROW_H);
    let rows: [f32; 4] = std::array::from_fn(|i| card.y + i as f32 * ROW_H);
    let cy = |y: f32| y + ROW_H / 2.0;

    let (min, max, _) = BATTERY_RANGE;
    let t = s.battery_threshold;
    let x = b.stepper(
        b.g.right,
        cy(rows[0]),
        format!("{t}%"),
        Hit::Battery(-1),
        Hit::Battery(1),
        (t > min, t < max),
        s.has_battery,
    );
    let desc = if s.has_battery {
        (b.t(Key::BatteryAlertDesc), Tone::Secondary)
    } else {
        (b.t(Key::NoBattery), Tone::Secondary)
    };
    b.row_text(card, rows[0], b.t(Key::BatteryAlert), Some(desc), false, x);

    let (min, max, _) = DISK_WARN_RANGE;
    let gb = s.disk_warn_gb;
    let x = b.stepper(
        b.g.right,
        cy(rows[1]),
        disk_warn_value(gb),
        Hit::DiskWarn(-1),
        Hit::DiskWarn(1),
        (gb > min, gb < max),
        true,
    );
    let desc = Some((b.t(Key::DiskAlertDesc), Tone::Secondary));
    b.row_text(card, rows[1], b.t(Key::DiskAlert), desc, false, x);
    b.divider(card, rows[1]);

    let (min, max, _) = RAM_WARN_RANGE;
    let pct = s.ram_warn_percent;
    let x = b.stepper(
        b.g.right,
        cy(rows[2]),
        format!("{pct}%"),
        Hit::RamWarn(-1),
        Hit::RamWarn(1),
        (pct > min, pct < max),
        true,
    );
    let desc = Some((b.t(Key::RamAlertDesc), Tone::Secondary));
    b.row_text(card, rows[2], b.t(Key::RamAlert), desc, false, x);
    b.divider(card, rows[2]);

    let label = b.t(Key::ShowHow);
    let w = b.button_w(&[&label], ButtonKind::Secondary);
    let item = (Hit::DndHelp, label, ButtonKind::Secondary, true, w);
    let x = b.buttons(b.g.right, cy(rows[3]), vec![item]);
    let desc = Some((b.t(Key::PopupsHelpDesc), Tone::Secondary));
    b.row_text(card, rows[3], b.t(Key::PopupsHelp), desc, false, x);
    b.divider(card, rows[3]);
}

/// Panel: "Perilaku" (Mode buka, Di belakang jendela), then the lists "Halaman
/// panel", "Pintasan" and "Tersedia".
fn panel_page(b: &mut Builder, s: &State) {
    titled(b, Key::GroupBehavior);
    let card = b.card(2.0 * ROW_H);
    let rows = [card.y, card.y + ROW_H];
    let cy = |y: f32| y + ROW_H / 2.0;

    let items = vec![
        (Hit::OpenMode(OpenMode::Hover), b.t(Key::OpenModeHover)),
        (Hit::OpenMode(OpenMode::HoverStay), b.t(Key::OpenModeStay)),
        (Hit::OpenMode(OpenMode::Click), b.t(Key::OpenModeClick)),
    ];
    let selected = index_of(OpenMode::ALL, &s.open_mode);
    let x = b.segmented(Group::OpenMode, b.g.right, cy(rows[0]), items, selected);
    let desc = Some((b.t(Key::OpenModeDesc), Tone::Secondary));
    b.row_text(card, rows[0], b.t(Key::OpenModeSetting), desc, false, x);

    let x = b.toggle(Hit::StayBehind, b.g.right, cy(rows[1]), s.stay_behind);
    let desc = Some((b.t(Key::StayBehindDesc), Tone::Secondary));
    b.row_text(card, rows[1], b.t(Key::StayBehind), desc, false, x);
    b.divider(card, rows[1]);

    pages_card(b, s);
    tiles_card(b, s);
}

/// The gallery's tile: its picture, and the room under it for the title and
/// the description (two lines at most) beside the (+).
const TILE_PREVIEW_H: f32 = 92.0;
const TILE_H: f32 = 190.0;
const TILE_PAD: f32 = 12.0;

/// Widget: the gallery, or the Catatan tempel page once its card is opened.
fn widgets_page(b: &mut Builder, s: &State) {
    if s.sticky_page {
        sticky_settings_page(b, s);
    } else {
        widgets_gallery_page(b, s);
    }
}

/// The gallery: the "Tampilkan widget" switch, then "Galeri" with a card
/// for each widget, the sticky notes and the countdowns.
fn widgets_gallery_page(b: &mut Builder, s: &State) {
    let card = b.card(ROW_H);
    let x = b.toggle(Hit::WidgetsShow, b.g.right, card.y + ROW_H / 2.0, s.widgets.show);
    let desc = Some((b.t(Key::WidgetsShowDesc), Tone::Secondary));
    b.row_text(card, card.y, b.t(Key::WidgetsShow), desc, false, x);

    // The gallery: its eyebrow with how many are on the desktop at the right.
    let eyebrow_y = b.eyebrow(Key::GroupWidgetsGallery, b.g.content_w - 4.0);
    let count = crate::widgets::sticky::on_desktop_label(b.lang, s.sticky_count + s.countdown_count);
    let count_w = b.w(&count, Font::Desc);
    let count_rect = Rect {
        x: b.g.content_x + b.g.content_w - 2.0 - count_w,
        y: eyebrow_y,
        w: count_w,
        h: EYEBROW_H,
    };
    b.text(count_rect, count, Font::Desc, Tone::Secondary, Align::Left);
    // Two cards side by side.
    let grid = b.card(TILE_H + 2.0 * TILE_PAD);
    let first = Rect {
        x: grid.x + TILE_PAD,
        y: grid.y + TILE_PAD,
        w: (grid.w - 3.0 * TILE_PAD) / 2.0,
        h: TILE_H,
    };
    let second = Rect {
        x: first.right() + TILE_PAD,
        ..first
    };
    widget_tile(b, first, s);
    countdown_tile(b, second, s);
}

/// Catatan tempel: a header with the back button and the (+), then "Posisi",
/// "Tampilan" and "Catatan baru".
fn sticky_settings_page(b: &mut Builder, s: &State) {
    let p = s.widgets;
    let n = s.sticky_count;

    let head = b.card(ROW_H);
    let cy = head.y + ROW_H / 2.0;
    let back_right = head.x + INSET + STEP_BUTTON;
    b.icon_button(back_right, cy, Hit::WidgetBack, Icon::Back, true);
    let can = can_add(n);
    let plus_x = b.icon_button(head.right() - INSET, cy, Hit::WidgetAdd, Icon::Plus, can);
    let desc = if can {
        (crate::widgets::sticky::on_desktop_label(b.lang, n), Tone::Secondary)
    } else {
        (b.t(Key::StickyMax), Tone::Warn)
    };
    let text_card = Rect {
        x: head.x + STEP_BUTTON + 10.0,
        w: head.w - STEP_BUTTON - 10.0,
        ..head
    };
    b.row_text(text_card, head.y, b.t(Key::StickyName), Some(desc), false, plus_x);

    let layer_items = vec![
        (Hit::WidgetsLayer(WidgetLayer::Desktop), b.t(Key::WidgetsLayerDesktop)),
        (Hit::WidgetsLayer(WidgetLayer::Top), b.t(Key::WidgetsLayerTop)),
    ];
    let full_items = vec![
        (Hit::WidgetsFullscreen(FullscreenRule::Hide), b.t(Key::WidgetsHide)),
        (Hit::WidgetsFullscreen(FullscreenRule::Keep), b.t(Key::WidgetsKeep)),
    ];
    // The two segmented rows may need a second line for their description.
    let probe = Rect {
        x: b.g.content_x,
        y: 0.0,
        w: b.g.content_w,
        h: 0.0,
    };
    let wrapped = |b: &Builder, items: &[(Hit, String)], key: Key| {
        let w = row_text_w(probe, b.g.right - b.segmented_w(items));
        b.wrap(&b.t(key), Font::Desc, w)
    };
    let layer_desc = wrapped(b, &layer_items, Key::WidgetsLayerDesc);
    let full_desc = wrapped(b, &full_items, Key::WidgetsFullscreenDesc);
    let layer_h = wrapped_row_h(layer_desc.len());
    let full_h = wrapped_row_h(full_desc.len());

    titled(b, Key::GroupStickyPlace);
    let card = b.card(layer_h + full_h + ROW_H);
    let (y1, y2, y3) = (card.y, card.y + layer_h, card.y + layer_h + full_h);

    let selected = index_of(&WidgetLayer::ALL, &p.layer);
    let x = b.segmented(Group::WidgetLayer, b.g.right, y1 + layer_h / 2.0, layer_items, selected);
    b.row_text_lines(card, y1, b.t(Key::WidgetsLayer), layer_desc, Tone::Secondary, x);

    let selected = index_of(&FullscreenRule::ALL, &p.fullscreen);
    let x = b.segmented(Group::WidgetFullscreen, b.g.right, y2 + full_h / 2.0, full_items, selected);
    b.divider(card, y2);
    b.row_text_lines(card, y2, b.t(Key::WidgetsFullscreen), full_desc, Tone::Secondary, x);

    b.divider(card, y3);
    let x = b.toggle(Hit::WidgetsLock, b.g.right, y3 + ROW_H / 2.0, p.lock);
    let desc = Some((b.t(Key::WidgetsLockDesc), Tone::Secondary));
    b.row_text(card, y3, b.t(Key::WidgetsLock), desc, false, x);

    titled(b, Key::GroupStickyLook);
    let card = b.card(2.0 * ROW_H);
    let x = b.toggle(Hit::WidgetsTilt, b.g.right, card.y + ROW_H / 2.0, p.tilt);
    let desc = Some((b.t(Key::WidgetsTiltDesc), Tone::Secondary));
    b.row_text(card, card.y, b.t(Key::WidgetsTilt), desc, false, x);
    let y = card.y + ROW_H;
    b.divider(card, y);
    let x = b.toggle(Hit::WidgetsPeek, b.g.right, y + ROW_H / 2.0, p.cat_peek);
    let desc = Some((b.t(Key::WidgetsPeekDesc), Tone::Secondary));
    b.row_text(card, y, b.t(Key::WidgetsPeek), desc, false, x);

    titled(b, Key::GroupStickyNew);
    let card = b.card(ROW_H);
    let x = b.toggle(Hit::WidgetsClipFill, b.g.right, card.y + ROW_H / 2.0, p.clip_fill);
    let desc = Some((b.t(Key::WidgetsClipFillDesc), Tone::Secondary));
    b.row_text(card, card.y, b.t(Key::WidgetsClipFill), desc, false, x);
}

/// A gallery card's picture, inside its plate.
fn tile_preview(rect: Rect) -> Rect {
    Rect {
        x: rect.x + 8.0,
        y: rect.y + 8.0,
        w: rect.w - 16.0,
        h: TILE_PREVIEW_H,
    }
}

/// The sticky notes' card: the first cell of the grid.
fn widget_tile(b: &mut Builder, rect: Rect, s: &State) {
    let preview = tile_preview(rect);
    b.l.tiles.push(WidgetTile {
        kind: WidgetKind::Sticky,
        rect,
        preview,
    });
    let room_right = rect.right() - 12.0 - STEP_BUTTON - 8.0;
    let title_y = preview.bottom() + 8.0;
    let title = Rect {
        x: rect.x + 12.0,
        y: title_y,
        w: (room_right - rect.x - 12.0).max(0.0),
        h: 20.0,
    };
    b.text(title, b.t(Key::StickyName), Font::Label, Tone::Primary, Align::Left);
    let can = can_add(s.sticky_count);
    let desc = if can {
        b.t(Key::StickyDesc)
    } else {
        b.t(Key::StickyMax)
    };
    let tone = if can { Tone::Secondary } else { Tone::Warn };
    for (i, line) in b.wrap(&desc, Font::Desc, title.w).into_iter().take(2).enumerate() {
        let r = Rect {
            x: title.x,
            y: title_y + 22.0 + i as f32 * DESC_LINE_H,
            w: title.w,
            h: 16.0,
        };
        b.text(r, line, Font::Desc, tone, Align::Left);
    }
    // What a click on the card does, under the description.
    let link = Rect {
        x: title.x,
        y: title_y + 22.0 + 2.0 * DESC_LINE_H + 2.0,
        w: title.w,
        h: 16.0,
    };
    b.text(link, b.t(Key::StickySettingsLink), Font::Desc, Tone::Secondary, Align::Left);
    // The count on the picture, when there is one.
    if s.sticky_count > 0 {
        let label = s.sticky_count.to_string();
        let cx = preview.right() - 8.0;
        let chip_w = 2.0 * CHIP_PAD + DOT + DOT_GAP + b.w(&label, Font::Desc);
        b.chip(cx - chip_w, preview.y + 14.0, label, Tone::Primary, chip_w);
    }
    // The (+), above the card's own click area so it wins.
    let plus_cy = rect.bottom() - 12.0 - STEP_BUTTON / 2.0;
    b.icon_button(rect.right() - 12.0, plus_cy, Hit::WidgetAdd, Icon::Plus, can);
    b.l.controls.push(Control::Area {
        hit: Hit::WidgetCard,
        rect,
    });
}

/// The countdowns' card: its picture, "Hitung mundur", how many are on the
/// desktop (or the cap in warn) and its own (+). The card itself has no click.
fn countdown_tile(b: &mut Builder, rect: Rect, s: &State) {
    use crate::widgets::countdown::{can_add, label::on_desktop};
    let preview = tile_preview(rect);
    b.l.tiles.push(WidgetTile {
        kind: WidgetKind::Countdown,
        rect,
        preview,
    });
    let room_right = rect.right() - 12.0 - STEP_BUTTON - 8.0;
    let title_y = preview.bottom() + 8.0;
    let title = Rect {
        x: rect.x + 12.0,
        y: title_y,
        w: (room_right - rect.x - 12.0).max(0.0),
        h: 20.0,
    };
    b.text(title, b.t(Key::CountdownName), Font::Label, Tone::Primary, Align::Left);
    let can = can_add(s.countdown_count);
    let (desc, tone) = if can {
        (on_desktop(b.lang, s.countdown_count), Tone::Secondary)
    } else {
        (b.t(Key::CountdownMax), Tone::Warn)
    };
    for (i, line) in b.wrap(&desc, Font::Desc, title.w).into_iter().take(2).enumerate() {
        let r = Rect {
            x: title.x,
            y: title_y + 22.0 + i as f32 * DESC_LINE_H,
            w: title.w,
            h: 16.0,
        };
        b.text(r, line, Font::Desc, tone, Align::Left);
    }
    let plus_cy = rect.bottom() - 12.0 - STEP_BUTTON / 2.0;
    b.icon_button(rect.right() - 12.0, plus_cy, Hit::CountdownAdd, Icon::Plus, can);
}

/// Fitur: "Pomodoro" (its four steppers and the running note), "Musik",
/// "Notifikasi",
/// "CLI", "Perangkat" and "Pembersih".
fn features_page(b: &mut Builder, s: &State) {
    // The template editor takes the whole page while it is open.
    if let Some(e) = &s.arrange_edit {
        arrange_editor(b, e);
        return;
    }
    titled(b, Key::GroupPomodoro);
    let card = b.card(4.0 * ROW_H);
    let fields = [
        (PomoField::Focus, Key::Focus, Key::FocusDesc),
        (PomoField::ShortBreak, Key::Break, Key::BreakDesc),
        (PomoField::LongBreak, Key::LongBreak, Key::LongBreakDesc),
        (PomoField::Sessions, Key::Sessions, Key::SessionsDesc),
    ];
    for (i, (field, label, desc)) in fields.into_iter().enumerate() {
        let y = card.y + i as f32 * ROW_H;
        let v = pomo_get(&s.pomodoro, field);
        let (min, max, _) = pomodoro::range(field);
        let x = b.stepper(
            b.g.right,
            y + ROW_H / 2.0,
            pomo_value(b.lang, field, v),
            Hit::Pomo(field, -1),
            Hit::Pomo(field, 1),
            (v > min, v < max),
            !s.pomodoro_locked,
        );
        let desc = Some((b.t(desc), Tone::Secondary));
        b.row_text(card, y, b.t(label), desc, false, x);
        if i > 0 {
            b.divider(card, y);
        }
    }
    if s.pomodoro_locked {
        let y = card.bottom() + 12.0;
        b.l.note_glyph = Some(Rect {
            x: b.g.content_x + 4.0,
            y,
            w: 16.0,
            h: 18.0,
        });
        let rect = Rect {
            x: b.g.content_x + 26.0,
            y,
            w: b.g.content_w - 26.0,
            h: 18.0,
        };
        let note = b.t(Key::PomodoroLocked);
        b.text(rect, note, Font::Desc, Tone::Secondary, Align::Left);
        // The next title clears the note.
        b.y = y + 18.0 + CARD_GAP;
    }

    titled(b, Key::GroupMusic);
    let card = b.card(ROW_H);
    // The description doubles as the privacy note.
    let x = b.toggle(Hit::Lyrics, b.g.right, card.y + ROW_H / 2.0, s.lyrics);
    let desc = Some((b.t(Key::LyricsInNotchDesc), Tone::Secondary));
    b.row_text(card, card.y, b.t(Key::LyricsInNotch), desc, false, x);

    arrange_card(b, s);
    notifications_card(b, s);

    titled(b, Key::GroupCli);
    let card = b.card(2.0 * ROW_H);
    let rows = [card.y, card.y + ROW_H];
    let cy = |y: f32| y + ROW_H / 2.0;
    // Just before the shell, as in keputusan-v3.1.html.
    let items = vec![
        (
            Hit::CliStart(CliStart::Explorer),
            b.t(Key::CliStartExplorer),
        ),
        (Hit::CliStart(CliStart::Last), b.t(Key::CliStartLast)),
    ];
    let selected = index_of(&CliStart::ALL, &s.cli_start);
    let x = b.segmented(Group::CliStart, b.g.right, cy(rows[0]), items, selected);
    let desc = Some((b.t(Key::CliStartFolderDesc), Tone::Secondary));
    b.row_text(card, rows[0], b.t(Key::CliStartFolder), desc, false, x);

    let items = vec![
        (Hit::Shell(Shell::PowerShell), b.t(Key::ShellPowerShell)),
        (Hit::Shell(Shell::Cmd), b.t(Key::ShellCmd)),
    ];
    let selected = index_of(&Shell::ALL, &s.shell);
    let x = b.segmented(Group::Shell, b.g.right, cy(rows[1]), items, selected);
    let desc = Some((b.t(Key::ShellCliDesc), Tone::Secondary));
    b.row_text(card, rows[1], b.t(Key::ShellCli), desc, false, x);
    b.divider(card, rows[1]);

    devices_card(b, s);
    recording_card(b, s);
    screen_card(b, s);
    transcript_card(b, s);
    captions_card(b, s);

    titled(b, Key::GroupCleaner);
    let card = b.card(ROW_H);
    let x = b.toggle(
        Hit::MoleProtect,
        b.g.right,
        card.y + ROW_H / 2.0,
        s.mole_protect,
    );
    let desc = Some((b.t(Key::MoleProtectSettingDesc), Tone::Secondary));
    b.row_text(card, card.y, b.t(Key::MoleProtectSetting), desc, false, x);
}

/// "Jumlah maksimal" of the notification history one step (10) up or down,
/// kept in 10–200; a hand-edited value off the grid snaps onto it.
pub fn notif_items_step(n: u32, dir: i32) -> u32 {
    let step = CAP_STEP;
    let stepped = if dir > 0 {
        n.saturating_add(step)
    } else {
        n.saturating_sub(step)
    };
    (stepped / step * step).clamp(NOTIF_MIN, NOTIF_MAX)
}

/// "Notifikasi" (the Notifikasi page): "Simpan notifikasi", "Jumlah
/// maksimal", "Simpan setelah restart", the excluded apps (a row each with
/// its remove button, then a field and "Tambah"), and "Hapus riwayat
/// notifikasi" with two clicks.
fn notifications_card(b: &mut Builder, s: &State) {
    b.eyebrow(Key::SecNotifications, b.g.content_w - 4.0);
    let c = s.notif;
    let shown = s.muted.len().max(1);
    let card = b.card((7 + shown) as f32 * ROW_H);
    // Row 0 is "Notifikasi saat notch dipakai"; the numbers below count
    // from the history rows that follow it.
    let style_y = card.y;
    let row = |i: usize| card.y + (i + 1) as f32 * ROW_H;
    let cy = |y: f32| y + ROW_H / 2.0;
    let on = c.record;

    let items = vec![
        (
            Hit::NotifToastStyle(ToastStyle::Compact),
            b.t(Key::NotifToastCompact),
        ),
        (
            Hit::NotifToastStyle(ToastStyle::Full),
            b.t(Key::NotifToastFull),
        ),
    ];
    let selected = index_of(ToastStyle::ALL, &c.toast_style);
    let x = b.segmented(Group::NotifToastStyle, b.g.right, cy(style_y), items, selected);
    let desc = Some((b.t(Key::NotifToastStyleDesc), Tone::Secondary));
    b.row_text(card, style_y, b.t(Key::NotifToastStyle), desc, false, x);
    b.divider(card, row(0));

    let x = b.toggle(Hit::NotifRecord, b.g.right, cy(row(0)), on);
    let desc = Some((b.t(Key::NotifRecordDesc), Tone::Secondary));
    b.row_text(card, row(0), b.t(Key::NotifRecord), desc, false, x);

    let n = c.max_items;
    let x = b.stepper(
        b.g.right,
        cy(row(1)),
        n.to_string(),
        Hit::NotifItems(-1),
        Hit::NotifItems(1),
        (n > NOTIF_MIN, n < NOTIF_MAX),
        true,
    );
    let desc = Some((b.t(Key::NotifMaxDesc), Tone::Secondary));
    b.row_text(card, row(1), b.t(Key::NotifMax), desc, false, x);
    b.divider(card, row(1));

    let x = b.toggle(Hit::NotifPersist, b.g.right, cy(row(2)), c.persist);
    let desc = Some((b.t(Key::NotifPersistDesc), Tone::Secondary));
    b.row_text(card, row(2), b.t(Key::NotifPersist), desc, false, x);
    b.divider(card, row(2));

    // The excluded apps: the title row, a row each, then the add row.
    let desc = Some((b.t(Key::NotifMutedDesc), Tone::Secondary));
    b.row_text(card, row(3), b.t(Key::NotifMuted), desc, false, b.g.right);
    b.divider(card, row(3));
    let delete = b.t(Key::Delete);
    let delete_w = b.button_w(&[&delete], ButtonKind::Secondary);
    if s.muted.is_empty() {
        b.divider(card, row(4));
        let rect = Rect {
            x: card.x + INSET,
            y: row(4) + 16.0,
            w: b.g.right - card.x - INSET,
            h: 20.0,
        };
        b.text(
            rect,
            b.t(Key::NotifMutedNone),
            Font::Desc,
            Tone::Secondary,
            Align::Left,
        );
    }
    for (i, name) in s.muted.iter().enumerate() {
        let y = row(4 + i);
        b.divider(card, y);
        let item = (
            Hit::NotifMutedRemove(i),
            delete.clone(),
            ButtonKind::Secondary,
            true,
            delete_w,
        );
        let x = b.buttons(b.g.right, cy(y), vec![item]);
        b.row_text(card, y, name.clone(), None, false, x);
    }
    let add_y = row(4 + shown);
    b.divider(card, add_y);
    let add = b.t(Key::NotifMutedAdd);
    let w = b.button_w(&[&add], ButtonKind::Secondary);
    let item = (Hit::NotifMutedAdd, add, ButtonKind::Secondary, true, w);
    let x = b.buttons(b.g.right, cy(add_y), vec![item]);
    let field_x = card.x + INSET;
    b.l.fields.push((
        Field::TileName,
        Rect {
            x: field_x,
            y: cy(add_y) - FIELD_H / 2.0,
            w: x - GAP - field_x,
            h: FIELD_H,
        },
    ));

    // Two clicks, as "Hapus riwayat" of the clipboard.
    let clear_y = row(5 + shown);
    b.divider(card, clear_y);
    let (label, sure) = (b.t(Key::ClipClearButton), b.t(Key::ConfirmShort));
    let w = b.button_w(&[&label, &sure], ButtonKind::Secondary);
    let item = if s.notif_confirm {
        (Hit::NotifClear, sure, ButtonKind::Confirm, true, w)
    } else {
        (Hit::NotifClear, label, ButtonKind::Secondary, true, w)
    };
    let x = b.buttons(b.g.right, cy(clear_y), vec![item]);
    let desc = Some((b.t(Key::NotifClearHistoryDesc), Tone::Secondary));
    b.row_text(card, clear_y, b.t(Key::NotifClearHistory), desc, false, x);
}

/// What the Susun card shows of the template editor while it is open (the
/// window keeps the tree and the selection; the layout only draws them).
#[derive(Clone, Debug, PartialEq)]
pub struct EditView {
    /// Renaming a saved arrangement: only the name field.
    pub rename: bool,
    pub root: Node,
    pub selected: usize,
    /// The Nama field holds a name of 1 to 24 characters.
    pub name_ok: bool,
}

impl EditView {
    /// Whether "Belah" in `dir` is allowed for the selected tile.
    pub fn can_split(&self, dir: Dir) -> bool {
        let mut probe = self.root.clone();
        probe.split(self.selected, dir)
    }

    /// "Gabung" needs more than one tile.
    pub fn can_merge(&self) -> bool {
        self.root.leaves() > 1
    }
}

/// How close (px) a press must be to a divider to take it.
const DIVIDER_SLOP: f32 = 6.0;

/// What a press on the editor's canvas takes.
#[derive(Clone, Debug, PartialEq)]
pub enum CanvasPress {
    /// A divider, by its path from the root.
    Divider(Vec<bool>),
    /// A tile, by its number.
    Tile(usize),
}

/// The tile or divider at `(x, y)` on `canvas` showing `root`: a divider
/// within `DIVIDER_SLOP` wins over the tile under it.
pub fn canvas_press(root: &Node, canvas: Rect, x: f32, y: f32) -> Option<CanvasPress> {
    if !canvas.contains(x, y) {
        return None;
    }
    let (fx, fy) = ((x - canvas.x) / canvas.w, (y - canvas.y) / canvas.h);
    let near = root
        .dividers()
        .into_iter()
        .filter_map(|d| {
            // Along the divider's own extent, and across it within the slop.
            let (across, along, size_across, lo, hi) = match d.dir {
                Dir::Cols => (fx, fy, canvas.w, d.region.y, d.region.bottom()),
                Dir::Rows => (fy, fx, canvas.h, d.region.x, d.region.right()),
            };
            let dist = (across - d.pos).abs() * size_across;
            (dist <= DIVIDER_SLOP && along >= lo && along <= hi).then_some((dist, d.path))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, path)) = near {
        return Some(CanvasPress::Divider(path));
    }
    root.to_rects()
        .iter()
        .position(|r| fx >= r.x && fx < r.right() && fy >= r.y && fy < r.bottom())
        .map(CanvasPress::Tile)
}

/// Drags the divider at `path` to the pointer at `(x, y)` on `canvas`: the
/// ratio inside its region, snapped and clamped by `Node::set_ratio`.
pub fn canvas_drag(root: &mut Node, canvas: Rect, path: &[bool], x: f32, y: f32) -> bool {
    let Some(d) = root.dividers().into_iter().find(|d| d.path == path) else {
        return false;
    };
    let (pos, start, size) = match d.dir {
        Dir::Cols => ((x - canvas.x) / canvas.w, d.region.x, d.region.w),
        Dir::Rows => ((y - canvas.y) / canvas.h, d.region.y, d.region.h),
    };
    size > 0.0 && root.set_ratio(path, (pos - start) / size)
}

const MINI_W: f32 = 48.0;
const MINI_H: f32 = 27.0;

/// A mini preview control for `node` at `(x, cy)`'s left edge.
fn mini(b: &mut Builder, x: f32, cy: f32, node: &Node) {
    let rect = Rect {
        x,
        y: cy - MINI_H / 2.0,
        w: MINI_W,
        h: MINI_H,
    };
    b.l.controls.push(Control::Mini {
        rect,
        rects: node.to_rects(),
        selected: None,
        canvas: false,
    });
}

/// Fitur -> Susun: the gap, the user's templates and the saved
/// arrangements. (The hotkey is in the Tombol pintas section.)
fn arrange_card(b: &mut Builder, s: &State) {
    b.eyebrow(Key::PageArrange, b.g.content_w - 4.0);
    let a = &s.arrange;
    let rows = 1 + 1 + a.templates.len().max(1) + 1 + a.saved.len().max(1);
    let card = b.card(rows as f32 * ROW_H);
    let row = |i: usize| card.y + i as f32 * ROW_H;
    let cy = |y: f32| y + ROW_H / 2.0;

    let x = b.slider(
        b.g.right,
        cy(row(0)),
        SliderId::ArrangeGap,
        a.gap as i32,
        format!("{} px", a.gap),
        true,
    );
    let desc = Some((b.t(Key::ArrangeGapDesc), Tone::Secondary));
    b.row_text(card, row(0), b.t(Key::ArrangeGap), desc, false, x);

    // My templates: the title row with "+ Template baru", then a row each.
    let full = a.templates.len() >= MAX_TEMPLATES;
    let add = b.t(Key::ArrangeNewTemplate);
    let w = b.button_w(&[&add], ButtonKind::Secondary);
    let item = (
        Hit::ArrangeTemplateNew,
        add,
        ButtonKind::Secondary,
        !full,
        w,
    );
    let x = b.buttons(b.g.right, cy(row(1)), vec![item]);
    let desc = full.then(|| (b.t(Key::ArrangeTemplatesFull), Tone::Secondary));
    b.row_text(card, row(1), b.t(Key::ArrangeMyTemplates), desc, false, x);
    b.divider(card, row(1));
    let (edit, delete) = (b.t(Key::ArrangeEdit), b.t(Key::ArrangeDelete));
    let (edit_w, delete_w) = (b.button_w(&[&edit], ButtonKind::Secondary), b.button_w(&[&delete], ButtonKind::Secondary));
    if a.templates.is_empty() {
        b.divider(card, row(2));
        let rect = Rect {
            x: card.x + INSET,
            y: row(2) + 16.0,
            w: b.g.right - card.x - INSET,
            h: 20.0,
        };
        b.text(
            rect,
            b.t(Key::ArrangeNoTemplates),
            Font::Desc,
            Tone::Secondary,
            Align::Left,
        );
    }
    for (i, t) in a.templates.iter().enumerate() {
        let y = row(2 + i);
        b.divider(card, y);
        let items = vec![
            (
                Hit::ArrangeTemplateEdit(i),
                edit.clone(),
                ButtonKind::Secondary,
                true,
                edit_w,
            ),
            (
                Hit::ArrangeTemplateDelete(i),
                delete.clone(),
                ButtonKind::Secondary,
                true,
                delete_w,
            ),
        ];
        let x = b.buttons(b.g.right, cy(y), items);
        mini(b, x - GAP - MINI_W, cy(y), &t.root);
        b.row_text(card, y, t.name.clone(), None, false, x - GAP - MINI_W);
    }

    // Saved arrangements: the title row, then a row each.
    let head = row(2 + a.templates.len().max(1));
    b.divider(card, head);
    b.row_text(
        card,
        head,
        b.t(Key::ArrangeSavedList),
        None,
        false,
        b.g.right,
    );
    let rename = b.t(Key::ArrangeRename);
    let rename_w = b.button_w(&[&rename], ButtonKind::Secondary);
    if a.saved.is_empty() {
        b.divider(card, head + ROW_H);
        let rect = Rect {
            x: card.x + INSET,
            y: head + ROW_H + 16.0,
            w: b.g.right - card.x - INSET,
            h: 20.0,
        };
        b.text(
            rect,
            b.t(Key::ArrangeNoSaved),
            Font::Desc,
            Tone::Secondary,
            Align::Left,
        );
    }
    for (i, saved) in a.saved.iter().enumerate() {
        let y = head + (i + 1) as f32 * ROW_H;
        b.divider(card, y);
        let items = vec![
            (
                Hit::ArrangeSavedRename(i),
                rename.clone(),
                ButtonKind::Secondary,
                true,
                rename_w,
            ),
            (
                Hit::ArrangeSavedDelete(i),
                delete.clone(),
                ButtonKind::Secondary,
                true,
                delete_w,
            ),
        ];
        let x = b.buttons(b.g.right, cy(y), items);
        mini(b, x - GAP - MINI_W, cy(y), &saved.layout.node());
        b.row_text(card, y, saved.name.clone(), None, false, x - GAP - MINI_W);
    }
}

/// The template editor (or the rename field) in place of the Fitur page:
/// a 16:9 canvas with the tiles, the split and merge buttons, the Nama
/// field, Simpan and Batal.
fn arrange_editor(b: &mut Builder, e: &EditView) {
    b.eyebrow(Key::PageArrange, b.g.content_w - 4.0);
    let canvas_w = (b.g.content_w - 2.0 * INSET).min(400.0);
    let canvas_h = (canvas_w * 9.0 / 16.0).round();
    let top_h = if e.rename { 0.0 } else { canvas_h + 2.0 * 12.0 };
    let tool_h = if e.rename { 0.0 } else { ROW_H };
    let card = b.card(top_h + tool_h + 2.0 * ROW_H);
    let cy = |y: f32| y + ROW_H / 2.0;
    let mut y = card.y;
    if !e.rename {
        let canvas = Rect {
            x: card.x + (card.w - canvas_w) / 2.0,
            y: card.y + 12.0,
            w: canvas_w,
            h: canvas_h,
        };
        b.l.canvas = Some(canvas);
        b.l.controls.push(Control::Mini {
            rect: canvas,
            rects: e.root.to_rects(),
            selected: Some(e.selected),
            canvas: true,
        });
        y = card.y + top_h;
        b.divider(card, y);
        let (cols, rows, merge) = (
            b.t(Key::ArrangeSplitCols),
            b.t(Key::ArrangeSplitRows),
            b.t(Key::ArrangeMerge),
        );
        let w = b.button_w(&[&cols, &rows, &merge], ButtonKind::Secondary);
        let items = vec![
            (
                Hit::ArrangeSplit(Dir::Cols),
                cols,
                ButtonKind::Secondary,
                e.can_split(Dir::Cols),
                w,
            ),
            (
                Hit::ArrangeSplit(Dir::Rows),
                rows,
                ButtonKind::Secondary,
                e.can_split(Dir::Rows),
                w,
            ),
            (
                Hit::ArrangeMerge,
                merge,
                ButtonKind::Secondary,
                e.can_merge(),
                w,
            ),
        ];
        b.buttons(b.g.right, cy(y), items);
        y += ROW_H;
        b.divider(card, y);
    }
    // Nama: the field takes the row.
    let label = b.t(Key::ArrangeFieldName);
    let label_w = b.w(&label, Font::Control) + 12.0;
    let label_rect = Rect {
        x: card.x + INSET,
        y: cy(y) - 10.0,
        w: label_w,
        h: 20.0,
    };
    b.text(label_rect, label, Font::Control, Tone::Primary, Align::Left);
    let field_x = label_rect.right() + 4.0;
    b.l.fields.push((
        Field::TileName,
        Rect {
            x: field_x,
            y: cy(y) - FIELD_H / 2.0,
            w: b.g.right - field_x,
            h: FIELD_H,
        },
    ));
    y += ROW_H;
    b.divider(card, y);
    let (save, cancel) = (b.t(Key::ArrangeSaveButton), b.t(Key::ArrangeCancel));
    let (save_w, cancel_w) = (
        b.button_w(&[&save], ButtonKind::Primary),
        b.button_w(&[&cancel], ButtonKind::Secondary),
    );
    let items = vec![
        (
            Hit::ArrangeEditorSave,
            save,
            ButtonKind::Primary,
            e.name_ok,
            save_w,
        ),
        (
            Hit::ArrangeEditorCancel,
            cancel,
            ButtonKind::Secondary,
            true,
            cancel_w,
        ),
    ];
    b.buttons(b.g.right, cy(y), items);
}

/// "Perangkat" (the Devices page): the plug-in and safe-to-remove notices.
/// (The page's hotkey is in the Tombol pintas section.)
fn devices_card(b: &mut Builder, s: &State) {
    b.eyebrow(Key::PageDevices, b.g.content_w - 4.0);
    let card = b.card(ROW_H);
    let cy = card.y + ROW_H / 2.0;

    let x = b.toggle(Hit::DeviceNotices, b.g.right, cy, s.device_notices);
    let desc = Some((b.t(Key::DeviceNoticesDesc), Tone::Secondary));
    b.row_text(card, card.y, b.t(Key::DeviceNotices), desc, false, x);
}

/// The sources a Rekaman segment stands for, in the control's order.
pub const REC_CHOICES: [RecSources; 3] = [
    RecSources {
        mic: true,
        system: false,
    },
    RecSources {
        mic: false,
        system: true,
    },
    RecSources {
        mic: true,
        system: true,
    },
];

/// How the folder shows when none is chosen.
pub const REC_DEFAULT_FOLDER: &str = r"Documents\Vale\Rekaman";

/// The choices of "Kualitas video", in the control's order.
pub const VIDEO_QUALITY_CHOICES: [VideoQuality; 4] = VideoQuality::ALL;

/// The frame rates of "Gambar per detik", in the control's order.
pub const VIDEO_FPS_CHOICES: [u32; 2] = [30, 60];

/// What a device row shows: the chosen device's name (`name`, `None` when
/// Windows no longer knows it), or "Ikuti Windows" with the default's name
/// when no device is chosen.
pub fn rec_device_label(
    lang: Lang,
    chosen: bool,
    name: Option<&str>,
    default: Option<&str>,
) -> String {
    match (chosen, name, default) {
        (true, Some(name), _) => name.to_owned(),
        (true, None, _) => text(lang, Key::RecDeviceGone).to_owned(),
        (false, _, Some(d)) => format!("{} ({d})", text(lang, Key::RecFollowWindows)),
        (false, _, None) => text(lang, Key::RecFollowWindows).to_owned(),
    }
}

/// "Rekaman" (Fitur): which sound is recorded, the mic and the PC audio
/// device, and the one folder under which Audio and Video go. (The hotkey is
/// in the Tombol pintas section.)
fn recording_card(b: &mut Builder, s: &State) {
    titled(b, Key::RecSettingsTitle);
    let (open, change) = (b.t(Key::RecSettingsOpen), b.t(Key::RecSettingsChange));
    let (open_w, change_w) = (
        b.button_w(&[&open], ButtonKind::Secondary),
        b.button_w(&[&change], ButtonKind::Secondary),
    );
    // The folder and what it holds keep to one line when they fit beside
    // the buttons, else they break at their " \u{b7} " and the row grows.
    let folder = s
        .recording
        .folder
        .as_deref()
        .map_or_else(|| REC_DEFAULT_FOLDER.to_owned(), rec_folder_label);
    let line = format!("{folder} \u{b7} {}", b.t(Key::RecSettingsFolderSubs));
    let probe = Rect {
        x: b.g.content_x,
        y: 0.0,
        w: b.g.content_w,
        h: 0.0,
    };
    let control_x = b.g.right - (open_w + change_w + GAP);
    let folder_lines = b.split_desc(line, row_text_w(probe, control_x));
    let folder_h = wrapped_row_h(folder_lines.len());
    let card = b.card(4.0 * ROW_H + folder_h);
    let rows: [f32; 5] = std::array::from_fn(|i| card.y + i as f32 * ROW_H);
    let cy = |y: f32| y + ROW_H / 2.0;
    let items = vec![
        (Hit::RecSources(REC_CHOICES[0]), b.t(Key::RecSourceMic)),
        (Hit::RecSources(REC_CHOICES[1]), b.t(Key::RecSourceSystem)),
        (Hit::RecSources(REC_CHOICES[2]), b.t(Key::RecSourceBoth)),
    ];
    let selected = index_of(&REC_CHOICES, &s.recording.sources);
    let x = b.segmented(Group::RecSources, b.g.right, cy(rows[0]), items, selected);
    let desc = Some((b.t(Key::RecSettingsSourcesDesc), Tone::Secondary));
    b.row_text(card, rows[0], b.t(Key::RecSettingsSources), desc, false, x);
    b.divider(card, rows[1]);

    let change = b.t(Key::RecSettingsChange);
    let change_w = b.button_w(&[&change], ButtonKind::Secondary);
    for (i, (source, title)) in [
        (Source::Mic, Key::RecSourceMic),
        (Source::System, Key::RecDeviceFrom),
    ]
    .into_iter()
    .enumerate()
    {
        let row = rows[1 + i];
        let x = b.buttons(
            b.g.right,
            cy(row),
            vec![(
                Hit::RecDevice(source),
                change.clone(),
                ButtonKind::Secondary,
                true,
                change_w,
            )],
        );
        let desc = Some((s.rec_devices[source.index()].clone(), Tone::Secondary));
        b.row_text(card, row, b.t(title), desc, false, x);
        b.divider(card, rows[2 + i]);
    }

    let x = b.toggle(Hit::RecEchoCancel, b.g.right, cy(rows[3]), s.recording.echo_cancel);
    let desc = Some((b.t(Key::RecEchoCancelDesc), Tone::Secondary));
    b.row_text(card, rows[3], b.t(Key::RecEchoCancel), desc, false, x);
    b.divider(card, rows[4]);

    let x = b.buttons(
        b.g.right,
        rows[4] + folder_h / 2.0,
        vec![
            (Hit::RecFolderOpen, open, ButtonKind::Secondary, true, open_w),
            (Hit::RecFolderChange, change, ButtonKind::Secondary, true, change_w),
        ],
    );
    b.row_text_lines(card, rows[4], b.t(Key::RecSettingsFolder), folder_lines, Tone::Secondary, x);
}

/// The size a recording takes on the primary monitor, else the first row of
/// the list, else a 1920x1080 stand-in (no list yet).
fn estimate_source(monitors: &[MonitorRow]) -> (u32, u32) {
    monitors
        .iter()
        .find(|m| m.primary)
        .or(monitors.first())
        .map_or((1920, 1080), |m| (m.w.max(1) as u32, m.h.max(1) as u32))
}

/// "Rekam layar" (Fitur): the size cap of a screen recording with what it
/// comes to in pixels and MB a minute, its frame rate, and the cursor
/// highlight and click ripples switches. (The hotkey is in the Tombol pintas
/// section; the videos go to the Rekaman folder.)
fn screen_card(b: &mut Builder, s: &State) {
    titled(b, Key::ScreenSettingsTitle);
    let quality = s.recording.video_quality;
    let original = b.t(Key::ScreenSettingsQualityOriginal);
    let items = VIDEO_QUALITY_CHOICES
        .map(|q| {
            let label = match q {
                VideoQuality::Original => original.clone(),
                VideoQuality::P1440 => "1440p".to_owned(),
                VideoQuality::P1080 => "1080p".to_owned(),
                VideoQuality::P720 => "720p".to_owned(),
            };
            (Hit::VideoQuality(q), label)
        })
        .to_vec();
    let selected = index_of(&VIDEO_QUALITY_CHOICES, &quality);
    let src = estimate_source(s.monitors);
    let (w, h) = output_size(src.0, src.1, quality.max_short());
    let mib = estimate_mib_per_minute(w, h, s.recording.video_fps);
    // The estimate keeps to one line when it fits beside the choices, else
    // it wraps and the row grows (a 3-digit figure in English at the
    // minimum window).
    let probe = Rect {
        x: b.g.content_x,
        y: 0.0,
        w: b.g.content_w,
        h: 0.0,
    };
    let desc_w = row_text_w(probe, b.g.right - b.segmented_w(&items));
    let line = video_estimate_line(b.lang, w, h, mib);
    // Wrapped, it breaks at its " · ": the size, then the rate.
    let estimate = b.split_desc(line, desc_w);
    let quality_h = wrapped_row_h(estimate.len());

    let card = b.card(3.0 * ROW_H + quality_h);
    let heights = [quality_h, ROW_H, ROW_H, ROW_H];
    let mut rows = [card.y; 4];
    for i in 1..4 {
        rows[i] = rows[i - 1] + heights[i - 1];
    }
    let cy = |y: f32| y + ROW_H / 2.0;
    let x = b.segmented(
        Group::VideoQuality,
        b.g.right,
        rows[0] + quality_h / 2.0,
        items,
        selected,
    );
    let label = b.t(Key::ScreenSettingsQuality);
    b.row_text_lines(card, rows[0], label, estimate, Tone::Secondary, x);
    b.divider(card, rows[1]);

    let items = VIDEO_FPS_CHOICES
        .map(|fps| (Hit::VideoFps(fps), fps.to_string()))
        .to_vec();
    let selected = index_of(&VIDEO_FPS_CHOICES, &s.recording.video_fps);
    let x = b.segmented(Group::VideoFps, b.g.right, cy(rows[1]), items, selected);
    let desc = Some((b.t(Key::ScreenSettingsFpsDesc), Tone::Secondary));
    b.row_text(card, rows[1], b.t(Key::ScreenSettingsFps), desc, false, x);
    b.divider(card, rows[2]);

    let switches = [
        (
            Hit::CursorHighlight,
            s.recording.cursor_highlight,
            Key::ScreenSettingsHighlight,
            Key::ScreenSettingsHighlightDesc,
        ),
        (
            Hit::ClickRipples,
            s.recording.click_ripples,
            Key::ScreenSettingsRipples,
            Key::ScreenSettingsRipplesDesc,
        ),
    ];
    for (i, (hit, on, title, desc)) in switches.into_iter().enumerate() {
        let row = rows[2 + i];
        let x = b.toggle(hit, b.g.right, cy(row), on);
        let desc = Some((b.t(desc), Tone::Secondary));
        b.row_text(card, row, b.t(title), desc, false, x);
        if i + 1 < switches.len() {
            b.divider(card, rows[3 + i]);
        }
    }
}

/// "Caption langsung" (Fitur, after Transkrip): three switches, then a line
/// saying whose model it uses. The captions themselves start from the hotkey,
/// the tray or the Rekam page, never from here.
fn captions_card(b: &mut Builder, s: &State) {
    titled(b, Key::CapCardTitle);
    let card = b.card(3.0 * ROW_H + note_h(1));
    let p = &s.captions;
    let switches = [
        (Hit::CaptionMic, p.mic, Key::CapMicRow, Some(Key::CapMicRowDesc)),
        (Hit::CaptionNotch, p.notch, Key::CapNotchRow, Some(Key::CapNotchRowDesc)),
        (Hit::CaptionBattery, p.on_battery, Key::CapBatteryRow, None),
    ];
    for (i, (hit, on, title, desc)) in switches.into_iter().enumerate() {
        let row = card.y + i as f32 * ROW_H;
        let x = b.toggle(hit, b.g.right, row + ROW_H / 2.0, on);
        let desc = desc.map(|d| (b.t(d), Tone::Secondary));
        b.row_text(card, row, b.t(title), desc, false, x);
        b.divider(card, row + ROW_H);
    }
    let rect = Rect {
        x: card.x + INSET,
        y: card.y + 3.0 * ROW_H + NOTE_PAD,
        w: card.w - 2.0 * INSET,
        h: 16.0,
    };
    b.text(rect, b.t(Key::CapModelNote), Font::Desc, Tone::Secondary, Align::Left);
}

/// The languages of Transkrip's Bahasa, in the control's order.
pub const TR_LANG_CHOICES: [TrLang; 3] = [TrLang::Id, TrLang::En, TrLang::Auto];

/// The first-run offer's sizes: the model with the engine and the voice
/// model, and those two alone, in whole MB.
pub fn offer_mb(model: &Model) -> (u64, u64) {
    let engine = ENGINE.asset.size + VAD.size;
    (mb(model.asset.size + engine), mb(engine))
}

/// Model `i` counts as installed: its file and the engine are on disk. A
/// model without the engine (a new engine version, a cleaned folder) shows
/// Unduh, which fetches only the engine.
pub fn tr_installed(v: &TranscriptView, i: usize) -> bool {
    v.engine_installed && v.installed[i]
}

/// Whether "Bikin transkrip otomatis" takes clicks, and its description:
/// it waits for the switch, then for a model on disk.
pub fn auto_row(v: &TranscriptView) -> (bool, Key) {
    if !v.prefs.enabled {
        (false, Key::TrAutoNeedsOn)
    } else if !(0..MODELS.len()).any(|i| tr_installed(v, i)) {
        (false, Key::TrAutoNeedsModel)
    } else {
        (true, Key::TrAutoDesc)
    }
}

/// The scroll that puts row `order` of an unscrolled layout one `ROW_H` below
/// `VIEW_TOP`, clamped to 0..=scroll_max (0 when the section does not scroll).
pub fn scroll_to_row(l: &Layout, order: usize) -> f32 {
    l.search_rows.get(order).map_or(0.0, |r| {
        (r.rect.y + l.scroll - VIEW_TOP - ROW_H).clamp(0.0, l.scroll_max)
    })
}

/// The scroll that puts `card`'s eyebrow where the first card of a section
/// starts, kept in range (the end of the section stops it). 0 when the
/// layout has no such card.
pub fn card_scroll(l: &Layout, card: CardId) -> f32 {
    l.card_tops
        .iter()
        .find(|(c, _)| *c == card)
        .map_or(0.0, |(_, top)| {
            (top + l.scroll - FIRST_CARD_Y).clamp(0.0, l.scroll_max)
        })
}

/// A model row: the space above the name, the name's line, a note line,
/// the bar under the notes while it downloads, and the space under it all.
const TR_PAD: f32 = 10.0;
const TR_NAME_H: f32 = 20.0;
const TR_BAR_H: f32 = 3.0;
const TR_BAR_GAP: f32 = 4.0;
/// A line of the offer's question (Label).
const TR_LINE_H: f32 = 18.0;
/// The "disarankan" tag: its height and the room each side of its word.
const TAG_H: f32 = 18.0;
const TAG_PAD: f32 = 6.0;
/// Where the radio dot's column starts inside the card.
const TR_RADIO_X: f32 = 8.0;

/// The bottom of `lines` description lines that start under a model's name.
fn tr_notes_bottom(y: f32, lines: usize) -> f32 {
    y + TR_PAD + TR_NAME_H + (lines.max(1) - 1) as f32 * DESC_LINE_H + 16.0
}

/// A model row's height for `lines` lines of note, with the download bar.
fn tr_model_row_h(lines: usize, bar: bool) -> f32 {
    let notes = tr_notes_bottom(0.0, lines);
    let bar = if bar { TR_BAR_GAP + TR_BAR_H } else { 0.0 };
    notes + bar + TR_PAD
}

/// The columns of the model rows, the same in every row: the text (name,
/// tag, note, bar) after the radio, the size or progress right-aligned to
/// `status_right`, and the buttons.
struct TrCols {
    text_x: f32,
    text_w: f32,
    status_right: f32,
    button_w: f32,
}

fn tr_cols(b: &Builder, card: Rect) -> TrCols {
    let button_w = [Key::TrDownload, Key::TrCancel, Key::TrDelete, Key::ConfirmShort]
        .map(|k| b.button_w(&[&b.t(k)], ButtonKind::Secondary))
        .into_iter()
        .fold(0.0, f32::max);
    // Wide enough for whatever the column may say, so it does not move
    // when a download starts or a model lands.
    let mut says: Vec<String> = vec![b.t(Key::TrInstalled), b.t(Key::TrInUse)];
    for m in &MODELS {
        let total = offer_mb(m).0;
        says.push(format!("{} MB", mb(m.asset.size)));
        says.push(tr_progress(total, total));
    }
    let status_w = says
        .iter()
        .map(|s| b.w(s, Font::Desc))
        .fold(0.0, f32::max);
    let button_x = b.g.right - button_w;
    let status_right = button_x - GAP;
    let text_x = card.x + TR_RADIO_X + RADIO_DOT_W;
    TrCols {
        text_x,
        text_w: (status_right - status_w - GAP - text_x).max(0.0),
        status_right,
        button_w,
    }
}

/// A model's one-line note in the list, by its key.
fn tr_note_key(model: &Model) -> Key {
    match model.key {
        "whisper-small" => Key::TrNoteSmall,
        _ => Key::TrNoteTurbo,
    }
}

/// What a model row shows under its name: its note, or why its last
/// download failed (in the error colour).
fn tr_note(b: &Builder, v: &TranscriptView, i: usize, w: f32) -> (Vec<String>, Tone) {
    match &v.download_error {
        Some((e, why)) if *e == i => (b.wrap(why, Font::Desc, w), Tone::Bad),
        _ => {
            let key = tr_note_key(&MODELS[i]);
            (b.wrap(&b.t(key), Font::Desc, w), Tone::Secondary)
        }
    }
}

/// "Transkrip" (Fitur): the switch; while it is on, either the offer of
/// the model for this PC (nothing on disk yet) or a row per model, then
/// Bahasa, the auto switch, a problem if there is one, and where it runs
/// with the space used and "Buka folder".
fn transcript_card(b: &mut Builder, s: &State) {
    let v = &s.transcript;
    let top = b.eyebrow(Key::TrCardTitle, b.g.content_w - 4.0);
    b.l.card_tops.push((CardId::Transcript, top));
    let probe = Rect {
        x: b.g.content_x,
        y: 0.0,
        w: b.g.content_w,
        h: 0.0,
    };
    let toggle_x = b.g.right - TOGGLE_W;
    let enable_lines = b.wrap(&b.t(Key::TrEnableDesc), Font::Desc, row_text_w(probe, toggle_x));
    let enable_h = wrapped_row_h(enable_lines.len());
    let inner_w = b.g.right - (probe.x + INSET);

    // Everything below the switch, measured first: the card takes its height.
    let on = v.prefs.enabled;
    let offer = on
        && !v.engine_installed
        && !v.installed.contains(&true)
        && v.download.is_none()
        && !s.transcript_choose;
    // The model chosen before, else the one for this PC.
    let offered = v.prefs.model_for(v.gpu);
    let (offer_lines, offer_error) = if offer {
        let (total, engine) = offer_mb(offered);
        let question = tr_offer(b.lang, offered.name, total, engine);
        // A first download that failed sends the card back here: say why.
        let error = v
            .download_error
            .as_ref()
            .map(|(_, why)| b.wrap(why, Font::Desc, inner_w))
            .unwrap_or_default();
        (b.wrap(&question, Font::Label, inner_w), error)
    } else {
        (Vec::new(), Vec::new())
    };
    let cols = tr_cols(b, probe);
    let notes: Vec<(Vec<String>, Tone)> = (0..MODELS.len())
        .map(|i| tr_note(b, v, i, cols.text_w))
        .collect();
    let downloading = |i: usize| v.download.filter(|(d, _)| *d == i).map(|(_, p)| p);
    let problem_lines = v
        .problem
        .as_deref()
        .map(|p| b.wrap(p, Font::Desc, inner_w))
        .unwrap_or_default();
    let offer_h = 14.0
        + offer_lines.len() as f32 * TR_LINE_H
        + tr_offer_error_h(offer_error.len())
        + 10.0
        + BUTTON_H
        + 14.0;
    let rows_h: f32 = (0..MODELS.len())
        .map(|i| tr_model_row_h(notes[i].0.len(), downloading(i).is_some()))
        .sum();
    let problem_h = if problem_lines.is_empty() {
        0.0
    } else {
        26.0 + problem_lines.len() as f32 * DESC_LINE_H
    };
    let body_h = if !on {
        0.0
    } else if offer {
        offer_h + 3.0 * ROW_H + problem_h
    } else {
        rows_h + 3.0 * ROW_H + problem_h
    };
    let card = b.card(enable_h + body_h);

    let x = b.toggle(Hit::TranscriptEnabled, b.g.right, card.y + enable_h / 2.0, on);
    let label = b.t(Key::TrEnable);
    b.row_text_lines(card, card.y, label, enable_lines, Tone::Secondary, x);
    if !on {
        return;
    }
    let mut y = card.y + enable_h;
    b.divider(card, y);
    if offer {
        tr_offer_block(b, card, y, offer_lines, offer_error);
        y += offer_h;
    } else {
        for (i, (lines, tone)) in notes.into_iter().enumerate() {
            let h = tr_model_row_h(lines.len(), downloading(i).is_some());
            if i > 0 {
                b.divider(card, y);
            }
            tr_model_row(b, card, &cols, y, h, v, i, s.transcript_confirm, (lines, tone));
            y += h;
        }
    }

    // Bahasa.
    b.divider(card, y);
    let items = TR_LANG_CHOICES
        .iter()
        .zip([Key::TrLangId, Key::TrLangEn, Key::TrLangAuto])
        .map(|(l, k)| (Hit::TranscriptLang(*l), b.t(k)))
        .collect();
    let selected = index_of(&TR_LANG_CHOICES, &v.prefs.language);
    let cy = y + ROW_H / 2.0;
    let x = b.segmented(Group::TranscriptLang, b.g.right, cy, items, selected);
    b.row_text(card, y, b.t(Key::TrLanguage), None, false, x);
    y += ROW_H;

    // Bikin transkrip otomatis: greyed with the reason until it can work.
    b.divider(card, y);
    let (enabled, desc) = auto_row(v);
    let x = b.toggle_if(
        Hit::TranscriptAuto,
        b.g.right,
        y + ROW_H / 2.0,
        v.prefs.auto,
        enabled,
    );
    let desc = Some((b.t(desc), Tone::Secondary));
    b.row_text(card, y, b.t(Key::TrAuto), desc, false, x);
    y += ROW_H;

    if !problem_lines.is_empty() {
        b.divider(card, y);
        for (i, line) in problem_lines.into_iter().enumerate() {
            let rect = Rect {
                x: card.x + INSET,
                y: y + 12.0 + i as f32 * DESC_LINE_H,
                w: inner_w,
                h: 16.0,
            };
            b.text(rect, line, Font::Desc, Tone::Bad, Align::Left);
        }
        y += problem_h;
    }

    // Where it runs and the space used, with Buka folder.
    b.divider(card, y);
    let open = b.t(Key::RecOpenFolder);
    let w = b.button_w(&[&open], ButtonKind::Secondary);
    let cy = y + ROW_H / 2.0;
    let item = (Hit::TranscriptFolder, open, ButtonKind::Secondary, true, w);
    let x = b.buttons(b.g.right, cy, vec![item]);
    let place = if v.gpu {
        Key::TrWhereGpu
    } else {
        Key::TrWhereCpu
    };
    let line = format!("{} \u{b7} {}", b.t(place), tr_used(b.lang, mb(v.used_bytes)));
    let rect = Rect {
        x: card.x + INSET,
        y: cy - 8.0,
        w: row_text_w(card, x),
        h: 16.0,
    };
    b.text(rect, line, Font::Desc, Tone::Secondary, Align::Left);
}

/// The room the reason of a failed first download takes under the offer's
/// question: `lines` lines of description and a little space above them.
fn tr_offer_error_h(lines: usize) -> f32 {
    if lines == 0 {
        0.0
    } else {
        4.0 + lines as f32 * DESC_LINE_H + 2.0
    }
}

/// The first-run offer: the question across the card, the reason its last
/// download failed (in the error colour) when it did, then "Unduh" and
/// "Pilih model lain" under it at the right.
fn tr_offer_block(b: &mut Builder, card: Rect, y: f32, lines: Vec<String>, error: Vec<String>) {
    let w = b.g.right - (card.x + INSET);
    let n = lines.len();
    for (i, line) in lines.into_iter().enumerate() {
        let rect = Rect {
            x: card.x + INSET,
            y: y + 14.0 + i as f32 * TR_LINE_H,
            w,
            h: TR_LINE_H,
        };
        b.text(rect, line, Font::Label, Tone::Primary, Align::Left);
    }
    let error_y = y + 14.0 + n as f32 * TR_LINE_H + 4.0;
    let error_h = tr_offer_error_h(error.len());
    for (i, line) in error.into_iter().enumerate() {
        let rect = Rect {
            x: card.x + INSET,
            y: error_y + i as f32 * DESC_LINE_H,
            w,
            h: 16.0,
        };
        b.text(rect, line, Font::Desc, Tone::Bad, Align::Left);
    }
    let (get, other) = (b.t(Key::TrDownload), b.t(Key::TrOther));
    let get_w = b.button_w(&[&get], ButtonKind::Primary);
    let other_w = b.button_w(&[&other], ButtonKind::Secondary);
    let cy = y + 14.0 + n as f32 * TR_LINE_H + error_h + 10.0 + BUTTON_H / 2.0;
    b.buttons(
        b.g.right,
        cy,
        vec![
            (Hit::TranscriptOfferDownload, get, ButtonKind::Primary, true, get_w),
            (Hit::TranscriptOfferOther, other, ButtonKind::Secondary, true, other_w),
        ],
    );
}

/// One model of the list: the radio (the row up to the size column takes
/// the click), the name with "disarankan" on the model for this PC, its
/// note (or why its download failed), and at the right the size over
/// "Terpasang" / "Sedang dipakai" with Hapus, the size with Unduh, or the
/// progress with Batal and a bar under the note.
#[allow(clippy::too_many_arguments)]
fn tr_model_row(
    b: &mut Builder,
    card: Rect,
    c: &TrCols,
    y: f32,
    h: f32,
    v: &TranscriptView,
    i: usize,
    armed: Option<usize>,
    (lines, tone): (Vec<String>, Tone),
) {
    let model = &MODELS[i];
    let active = v.prefs.model_for(v.gpu).key == model.key;
    let progress = v.download.filter(|(d, _)| *d == i).map(|(_, p)| p);
    let cy = y + h / 2.0;
    let size = format!("{} MB", mb(model.asset.size));
    // The right side first: the radio's click stops before it.
    let (top, under, button) = match progress {
        Some(p) => (
            tr_progress(mb(p.done), mb(p.total)),
            None,
            (Hit::TranscriptCancel, Key::TrCancel, ButtonKind::Secondary, true),
        ),
        None if tr_installed(v, i) => {
            let in_use = v.in_use == Some(i);
            let note = if in_use { Key::TrInUse } else { Key::TrInstalled };
            // "Hapus" waits for its second click: "Yakin?" in the confirm red.
            let sure = armed == Some(i) && !in_use;
            let delete = if sure {
                (Hit::TranscriptDelete(i), Key::ConfirmShort, ButtonKind::Confirm, true)
            } else {
                (Hit::TranscriptDelete(i), Key::TrDelete, ButtonKind::Secondary, !in_use)
            };
            (size, Some(note), delete)
        }
        // The active model without its file: the one Unduh in the accent.
        None => {
            let kind = if active {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            };
            let free = v.download.is_none();
            (size, None, (Hit::TranscriptDownload(i), Key::TrDownload, kind, free))
        }
    };
    let (hit, key, kind, enabled) = button;
    b.buttons(b.g.right, cy, vec![(hit, b.t(key), kind, enabled, c.button_w)]);
    let status = |b: &mut Builder, s: String, y: f32, h: f32| {
        let w = b.w(&s, Font::Desc);
        let rect = Rect {
            x: c.status_right - w,
            y,
            w,
            h,
        };
        b.text(rect, s, Font::Desc, Tone::Secondary, Align::Left);
    };
    status(b, top, y + TR_PAD, TR_NAME_H);
    if let Some(key) = under {
        let s = b.t(key);
        status(b, s, y + TR_PAD + TR_NAME_H, 16.0);
    }

    let radio_x = card.x + TR_RADIO_X;
    b.l.controls.push(Control::Radio {
        hit: Some(Hit::TranscriptModel(i)),
        rect: Rect {
            x: radio_x,
            y: y + 4.0,
            w: c.text_x + c.text_w - radio_x,
            h: h - 8.0,
        },
        selected: active,
    });
    let name_w = b.w(model.name, Font::Label);
    let name = Rect {
        x: c.text_x,
        y: y + TR_PAD,
        w: name_w.min(c.text_w),
        h: TR_NAME_H,
    };
    b.text(name, model.name.to_owned(), Font::Label, Tone::Primary, Align::Left);
    if catalog::default_model(v.gpu).key == model.key {
        let word = b.t(Key::TrSuggested);
        let w = b.w(&word, Font::Desc) + 2.0 * TAG_PAD;
        let rect = Rect {
            x: name.right() + TAG_PAD,
            y: name.y + (TR_NAME_H - TAG_H) / 2.0,
            w,
            h: TAG_H,
        };
        b.l.tags.push(Text {
            rect,
            text: word,
            font: Font::Desc,
            tone: Tone::Primary,
            align: Align::Center,
        });
    }
    let n = lines.len();
    for (k, line) in lines.into_iter().enumerate() {
        let rect = Rect {
            x: c.text_x,
            y: y + TR_PAD + TR_NAME_H + k as f32 * DESC_LINE_H,
            w: c.text_w,
            h: 16.0,
        };
        b.text(rect, line, Font::Desc, tone, Align::Left);
    }
    if let Some(p) = progress {
        let fill = if p.total == 0 {
            0.0
        } else {
            (p.done.min(p.total) as f64 / p.total as f64) as f32
        };
        b.l.bars.push(Bar {
            rect: Rect {
                x: c.text_x,
                y: tr_notes_bottom(y, n) + TR_BAR_GAP,
                w: c.text_w,
                h: TR_BAR_H,
            },
            fill,
        });
    }
}

/// "Jumlah item" one step (10) up or down, kept in 10–200; a hand-edited
/// value off the grid snaps onto it.
pub fn clip_items_step(n: u32, dir: i32) -> u32 {
    let stepped = if dir > 0 {
        n.saturating_add(ITEMS_STEP)
    } else {
        n.saturating_sub(ITEMS_STEP)
    };
    (stepped / ITEMS_STEP * ITEMS_STEP).clamp(MIN_ITEMS, MAX_ITEMS)
}

/// Settings → Clipboard after keputusan-v3.1.html §5 (`settingsWin`), with a
/// clear button; its hotkey lives in the Tombol pintas section. With the
/// history off the other rows fade and take no clicks.
fn clipboard_page(b: &mut Builder, s: &State) {
    let c = s.clip;
    titled(b, Key::GroupHistory);
    let card = b.card(7.0 * ROW_H);
    let rows: [f32; 7] = std::array::from_fn(|i| card.y + i as f32 * ROW_H);
    let cy = |y: f32| y + ROW_H / 2.0;
    let on = c.enabled;

    let x = b.toggle(Hit::ClipEnabled, b.g.right, cy(rows[0]), on);
    let desc = Some((b.t(Key::ClipHistoryDesc), Tone::Secondary));
    b.row_text(card, rows[0], b.t(Key::ClipHistory), desc, false, x);

    let n = c.max_items;
    let x = b.stepper(
        b.g.right,
        cy(rows[1]),
        n.to_string(),
        Hit::ClipItems(-1),
        Hit::ClipItems(1),
        (n > MIN_ITEMS, n < MAX_ITEMS),
        on,
    );
    let desc = Some((b.t(Key::ClipItemsDesc), Tone::Secondary));
    b.row_text(card, rows[1], b.t(Key::ClipItems), desc, false, x);
    b.divider(card, rows[1]);

    let x = b.toggle_if(Hit::ClipPersist, b.g.right, cy(rows[2]), c.persist, on);
    let desc = Some((b.t(Key::ClipPersistDesc), Tone::Secondary));
    b.row_text(card, rows[2], b.t(Key::ClipPersist), desc, false, x);
    b.divider(card, rows[2]);

    let x = b.toggle_if(
        Hit::ClipClearOnLock,
        b.g.right,
        cy(rows[3]),
        c.clear_on_lock,
        on,
    );
    let desc = Some((b.t(Key::ClipClearOnLockDesc), Tone::Secondary));
    b.row_text(card, rows[3], b.t(Key::ClipClearOnLock), desc, false, x);
    b.divider(card, rows[3]);

    // The copy preview needs a history entry to show: faded with it off.
    let x = b.toggle_if(Hit::ClipNotice, b.g.right, cy(rows[4]), c.copy_notice, on);
    let desc = Some((b.t(Key::ClipCopyNoticeDesc), Tone::Secondary));
    b.row_text(card, rows[4], b.t(Key::ClipCopyNotice), desc, false, x);
    b.divider(card, rows[4]);

    // While the preview is on it says what "Disalin" would, for the same
    // copies: this row fades and tells so.
    let x = b.toggle_if(
        Hit::ClipFeedbackAll,
        b.g.right,
        cy(rows[5]),
        c.copied_feedback_all,
        on && !c.copy_notice,
    );
    let desc = if c.copy_notice {
        b.t(Key::ClipFeedbackAllReplaced)
    } else {
        b.t(Key::ClipFeedbackAllDesc)
    };
    b.row_text(
        card,
        rows[5],
        b.t(Key::ClipFeedbackAll),
        Some((desc, Tone::Secondary)),
        false,
        x,
    );
    b.divider(card, rows[5]);

    // Two clicks, as "Putuskan": the first arms it for a few seconds.
    let (label, sure) = (b.t(Key::ClipClearButton), b.t(Key::ConfirmShort));
    let w = b.button_w(&[&label, &sure], ButtonKind::Secondary);
    let item = if s.clip_confirm {
        (Hit::ClipClear, sure, ButtonKind::Confirm, true, w)
    } else {
        (Hit::ClipClear, label, ButtonKind::Secondary, true, w)
    };
    let x = b.buttons(b.g.right, cy(rows[6]), vec![item]);
    let desc = Some((b.t(Key::ClipClearDesc), Tone::Secondary));
    b.row_text(card, rows[6], b.t(Key::ClipClear), desc, false, x);
    b.divider(card, rows[6]);

    screenshot_card(b, s);
}

/// The narrowest and widest a hotkey field gets (it is measured from what it
/// shows in between).
pub const HOTKEY_FIELD_MIN_W: f32 = 150.0;
pub const HOTKEY_FIELD_MAX_W: f32 = 260.0;
/// The key caps inside a field: their height, the padding inside one, the
/// gap that holds the "+" between two, and the field's own side padding.
pub const HOTKEY_CAP_H: f32 = 20.0;
pub const HOTKEY_CAP_PAD: f32 = 7.0;
pub const HOTKEY_PLUS_W: f32 = 14.0;
pub const HOTKEY_FIELD_PAD: f32 = 6.0;
/// The room round plain text in a field ("Tidak ada", the recording prompt).
const HOTKEY_TEXT_PAD: f32 = 14.0;

/// Why the combo just typed was refused (window state, shown in red under the
/// row's name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectMsg {
    Reserved,
    NeedsModifier,
    /// Another row already has it.
    UsedBy(HotkeyId),
}

/// The name of a hotkey row.
pub fn hotkey_row_key(id: HotkeyId) -> Key {
    match id {
        HotkeyId::Search => Key::HotkeyRowSearch,
        HotkeyId::Clipboard => Key::HotkeyRowClipboard,
        HotkeyId::Devices => Key::HotkeyRowDevices,
        HotkeyId::Arrange => Key::HotkeyRowArrange,
        HotkeyId::Screenshot => Key::HotkeyRowScreenshot,
        HotkeyId::LyricsCard => Key::HotkeyRowLyricsCard,
        HotkeyId::StickyNote => Key::StickyNew,
        HotkeyId::StickyList => Key::StickyList,
        HotkeyId::Record => Key::HotkeyRowRecord,
        HotkeyId::RecordMute => Key::HotkeyRowRecordMute,
        HotkeyId::RecordScreen => Key::HotkeyRowRecordScreen,
        HotkeyId::RecordZoom => Key::HotkeyRowRecordZoom,
        HotkeyId::Captions => Key::HotkeyRowCaptions,
    }
}

fn hotkey_row_desc_key(id: HotkeyId) -> Key {
    match id {
        HotkeyId::Search => Key::HotkeyRowSearchDesc,
        HotkeyId::Clipboard => Key::HotkeyRowClipboardDesc,
        HotkeyId::Devices => Key::HotkeyRowDevicesDesc,
        HotkeyId::Arrange => Key::HotkeyRowArrangeDesc,
        HotkeyId::Screenshot => Key::HotkeyRowScreenshotDesc,
        HotkeyId::LyricsCard => Key::HotkeyRowLyricsCardDesc,
        HotkeyId::StickyNote => Key::StickyNewDesc,
        HotkeyId::StickyList => Key::StickyListDesc,
        HotkeyId::Record => Key::HotkeyRowRecordDesc,
        HotkeyId::RecordMute => Key::HotkeyRowRecordMuteDesc,
        HotkeyId::RecordScreen => Key::HotkeyRowRecordScreenDesc,
        HotkeyId::RecordZoom => Key::HotkeyRowRecordZoomDesc,
        HotkeyId::Captions => Key::HotkeyRowCaptionsDesc,
    }
}

/// The text of a refused combo in `lang`.
pub fn reject_text(lang: Lang, msg: RejectMsg) -> String {
    match msg {
        RejectMsg::Reserved => text(lang, Key::HotkeyReserved).to_owned(),
        RejectMsg::NeedsModifier => text(lang, Key::HotkeyNeedsModifier).to_owned(),
        RejectMsg::UsedBy(id) => crate::i18n::hotkey_used_by(lang, text(lang, hotkey_row_key(id))),
    }
}

/// How wide the key caps of a combo draw: a cap each (its text and padding),
/// a gap for the "+" between, and the field's side padding.
pub fn hotkey_caps_w(m: &dyn Measure, caps: &[String]) -> f32 {
    let caps_w: f32 = caps
        .iter()
        .map(|c| m.width(c, Font::Control) + 2.0 * HOTKEY_CAP_PAD)
        .sum();
    2.0 * HOTKEY_FIELD_PAD + caps_w + caps.len().saturating_sub(1) as f32 * HOTKEY_PLUS_W
}

/// How much of a row the name and the description keep at least: the longest
/// description measures about this with the generous estimate.
const HOTKEY_TEXT_ROOM: f32 = 210.0;

/// The widest a field may be in a card `card_w` wide: `HOTKEY_FIELD_MAX_W`,
/// less when that would leave the row's text less than `HOTKEY_TEXT_ROOM`
/// (at the minimum window), never below `HOTKEY_FIELD_MIN_W`.
pub fn hotkey_max_w(card_w: f32) -> f32 {
    let fixed = 2.0 * INSET + STEP_BUTTON + 3.0 * GAP;
    (card_w - fixed - HOTKEY_TEXT_ROOM).clamp(HOTKEY_FIELD_MIN_W, HOTKEY_FIELD_MAX_W)
}

/// A hotkey field's width: from what it shows (the caps, "Tidak ada" or the
/// recording prompt), kept between `HOTKEY_FIELD_MIN_W` and `hotkey_max_w`.
fn hotkey_field_w(b: &Builder, caps: &[String], recording: bool) -> f32 {
    let content = if recording {
        b.w(&b.t(Key::HotkeyRecording), Font::Control) + 2.0 * HOTKEY_TEXT_PAD
    } else if caps.is_empty() {
        b.w(&b.t(Key::HotkeyNone), Font::Control) + 2.0 * HOTKEY_TEXT_PAD
    } else {
        hotkey_caps_w(b.m, caps)
    };
    content.clamp(HOTKEY_FIELD_MIN_W, hotkey_max_w(b.g.content_w))
}

/// Tombol pintas: one card, a header (the hint and "Kembalikan semua") and a
/// row for each of the six hotkeys: its name and description (red when the last combo was
/// refused, or the one set is taken), the field that records it and its own
/// reset button.
fn hotkeys_page(b: &mut Builder, s: &State) {
    titled(b, Key::GroupHotkeys);
    let card = b.card(HEADER_H + HotkeyId::ALL.len() as f32 * ROW_H);

    // The header, laid out like a list's.
    let cy = card.y + HEADER_H / 2.0;
    let label = b.t(Key::HotkeysResetAll);
    let w = b.button_w(&[&label], ButtonKind::Secondary);
    let item = (
        Hit::HotkeysResetAll,
        label,
        ButtonKind::Secondary,
        !s.hotkeys.all_default(),
        w,
    );
    let x = b.buttons(b.g.right, cy, vec![item]);
    let rect = Rect {
        x: card.x + INSET,
        y: cy - 8.0,
        w: row_text_w(card, x),
        h: 16.0,
    };
    let hint = b.t(Key::HotkeysHint);
    b.text(rect, hint, Font::Desc, Tone::Secondary, Align::Left);

    for (i, id) in HotkeyId::ALL.into_iter().enumerate() {
        let y = card.y + HEADER_H + i as f32 * ROW_H;
        b.divider(card, y);
        let cy = y + ROW_H / 2.0;
        let value = s.hotkeys.get(id);
        let at_default = s.hotkeys.is_default(id);
        let left = b.icon_button(
            b.g.right,
            cy,
            Hit::HotkeyReset(id),
            Icon::Reset,
            !at_default,
        );
        let caps = value.map(|h: Hotkey| h.caps()).unwrap_or_default();
        let recording = s.hotkey_recording == Some(id);
        let w = hotkey_field_w(b, &caps, recording);
        let field = Rect {
            x: left - GAP - w,
            y: cy - CONTROL_H / 2.0,
            w,
            h: CONTROL_H,
        };
        b.l.controls.push(Control::HotkeyField {
            hit: Hit::HotkeyField(id),
            rect: field,
            caps,
            recording,
        });
        let desc = match s.hotkey_error {
            Some((who, msg)) if who == id => (reject_text(b.lang, msg), Tone::Bad),
            _ if value.is_some() && s.hotkey_failed[id.index()] => {
                (b.t(Key::HotkeyTaken), Tone::Bad)
            }
            _ => (b.t(hotkey_row_desc_key(id)), Tone::Secondary),
        };
        b.row_text(card, y, b.t(hotkey_row_key(id)), Some(desc), false, field.x);
    }
}

/// "Lama tampil" one step (2 s) up or down, kept in `SHOT_SECS_RANGE`; a
/// hand-edited value off the grid snaps onto it.
pub fn shot_secs_step(n: u32, dir: i32) -> u32 {
    let (min, max, step) = SHOT_SECS_RANGE;
    let stepped = if dir > 0 {
        n.saturating_add(step)
    } else {
        n.saturating_sub(step)
    };
    (stepped / step * step).clamp(min, max)
}

/// The screenshot preview (keputusan-v3.1.html p6, its `settingsWin`
/// "Screenshot") in a second card under the history's seven rows, named by
/// an eyebrow; the section scrolls to reach it. With the preview off the
/// other two rows fade and take no clicks. Simpan is the default.
fn screenshot_card(b: &mut Builder, s: &State) {
    let c = s.shot;
    b.eyebrow(Key::SecScreenshot, b.g.content_w - 4.0);
    let card = b.card(6.0 * ROW_H);
    let rows: [f32; 6] = std::array::from_fn(|i| card.y + i as f32 * ROW_H);
    let cy = |y: f32| y + ROW_H / 2.0;
    let on = c.preview;

    // The tool comes first and never fades: it decides how a screenshot is
    // taken, the preview only what the notch does with a new one.
    let items = vec![
        (Hit::ShotTool(ShotTool::Vale), b.t(Key::ShotToolVale)),
        (Hit::ShotTool(ShotTool::Windows), b.t(Key::ShotToolWindows)),
    ];
    let selected = index_of(ShotTool::ALL, &c.tool);
    let x = b.segmented(Group::ShotTool, b.g.right, cy(rows[0]), items, selected);
    let desc = Some((b.t(Key::ShotToolDesc), Tone::Secondary));
    b.row_text(card, rows[0], b.t(Key::ShotToolSetting), desc, false, x);

    // What follows the pick of Vale's own capture: the editor window or
    // drawing on the screen. Never faded: it has nothing to do with the
    // preview.
    let items = vec![
        (
            Hit::ShotAfterCapture(AfterCapture::Editor),
            b.t(Key::ShotAfterEditor),
        ),
        (
            Hit::ShotAfterCapture(AfterCapture::Inline),
            b.t(Key::ShotAfterInline),
        ),
    ];
    let selected = index_of(AfterCapture::ALL, &c.after_capture);
    let x = b.segmented(
        Group::ShotAfterCapture,
        b.g.right,
        cy(rows[1]),
        items,
        selected,
    );
    let desc = Some((b.t(Key::ShotAfterCaptureDesc), Tone::Secondary));
    b.row_text(
        card,
        rows[1],
        b.t(Key::ShotAfterCaptureSetting),
        desc,
        false,
        x,
    );
    b.divider(card, rows[1]);

    // Auto-copy of Vale's own capture: never faded (it has nothing to do
    // with the preview).
    let x = b.toggle(Hit::ShotAutoCopy, b.g.right, cy(rows[2]), c.auto_copy);
    let desc = Some((b.t(Key::ShotAutoCopyDesc), Tone::Secondary));
    b.row_text(card, rows[2], b.t(Key::ShotAutoCopySetting), desc, false, x);
    b.divider(card, rows[2]);

    // (The key that starts Vale's capture is in the Tombol pintas section.)
    let x = b.toggle(Hit::ShotPreview, b.g.right, cy(rows[3]), on);
    b.row_text(card, rows[3], b.t(Key::ShotPreviewSetting), None, false, x);
    b.divider(card, rows[3]);

    let items = vec![
        (Hit::ShotIgnore(ShotIgnore::Keep), b.t(Key::ShotKeep)),
        (Hit::ShotIgnore(ShotIgnore::Delete), b.t(Key::ShotDelete)),
    ];
    let selected = index_of(ShotIgnore::ALL, &c.on_ignore);
    let x = b.segmented_if(
        Group::ShotIgnore,
        b.g.right,
        cy(rows[4]),
        items,
        selected,
        on,
    );
    let desc = Some((b.t(Key::ShotIgnoreDesc), Tone::Secondary));
    b.row_text(card, rows[4], b.t(Key::ShotIgnoreSetting), desc, false, x);
    b.divider(card, rows[4]);

    let (min, max, _) = SHOT_SECS_RANGE;
    let n = c.show_secs;
    let x = b.stepper(
        b.g.right,
        cy(rows[5]),
        crate::i18n::seconds_short(b.lang, n),
        Hit::ShotSecs(-1),
        Hit::ShotSecs(1),
        (n > min, n < max),
        on,
    );
    b.row_text(card, rows[5], b.t(Key::ShotShowFor), None, false, x);
    b.divider(card, rows[5]);
}

fn integrations(b: &mut Builder, s: &State) {
    let g = s.google;
    // Above the card: its name, and the setup guide on the right.
    let guide = b.t(Key::SetupGuide);
    let w = b.button_w(&[&guide], ButtonKind::Link);
    let item = (Hit::GoogleGuide, guide, ButtonKind::Link, true, w);
    let x = b.buttons(
        b.g.content_x + b.g.content_w + LINK_PAD,
        b.y + EYEBROW_H / 2.0,
        vec![item],
    );
    b.eyebrow(Key::GoogleCalendar, x - GAP - b.g.content_x - 2.0);
    // With Vale's own client the card is one button; the user's own Client
    // ID and secret wait under "Lanjutan".
    // An own ID in the field keeps them open: it is the one a login uses.
    let fields = !g.built_in || g.advanced || g.has_id;
    let card = b.card(if fields {
        6.0 + 2.0 * FIELD_ROW_H + ROW_H
    } else {
        ROW_H
    });

    // Client ID and secret: label column, then the field.
    let top = card.y + 6.0;
    if fields {
        let labels = [b.t(Key::ClientId), b.t(Key::ClientSecret)];
        let label_w = labels
            .iter()
            .map(|l| b.w(l, Font::Label))
            .fold(0.0, f32::max);
        let field_x = card.x + INSET + label_w + 2.0 * GAP;
        for (i, (field, label)) in [Field::ClientId, Field::ClientSecret]
            .into_iter()
            .zip(labels)
            .enumerate()
        {
            let y = top + i as f32 * FIELD_ROW_H;
            let rect = Rect {
                x: card.x + INSET,
                y: y + (FIELD_ROW_H - 20.0) / 2.0,
                w: label_w + GAP,
                h: 20.0,
            };
            b.text(rect, label, Font::Label, Tone::Primary, Align::Left);
            b.l.fields.push((
                field,
                Rect {
                    x: field_x,
                    y: y + (FIELD_ROW_H - FIELD_H) / 2.0,
                    w: b.g.right - field_x,
                    h: FIELD_H,
                },
            ));
        }
    }
    let buttons_y = if fields {
        top + 2.0 * FIELD_ROW_H
    } else {
        card.y
    };

    // Buttons, with the status chip (or a short message) on their left.
    let (save, connect) = (b.t(Key::Save), b.t(Key::Connect));
    let sign_in = b.t(Key::SignInGoogle);
    let (disconnect, sure) = (b.t(Key::Disconnect), b.t(Key::ConfirmShort));
    // A login to forget: connected, offline, or one Google stopped accepting.
    let can_disconnect = matches!(
        g.status,
        CalStatus::Ok | CalStatus::Offline | CalStatus::Reconnect
    );
    let needs_login = matches!(g.status, CalStatus::NeedsLogin | CalStatus::Reconnect);
    let kind = |primary: bool| {
        if primary {
            ButtonKind::Primary
        } else {
            ButtonKind::Secondary
        }
    };
    // A client to log in with (Vale's, or a typed Client ID), and not
    // connected already.
    let has_client = g.built_in || (g.has_id && (g.status != CalStatus::NotConfigured || g.dirty));
    let can_connect = has_client && g.status != CalStatus::Ok;
    let mut items = Vec::new();
    if fields {
        items.push((
            Hit::GoogleSave,
            save.clone(),
            kind(g.dirty),
            g.dirty,
            b.button_w(&[&save], ButtonKind::Secondary),
        ));
    }
    let connect = if fields { connect } else { sign_in };
    items.push((
        Hit::GoogleConnect,
        connect.clone(),
        kind(!g.dirty && can_connect && needs_login),
        can_connect,
        b.button_w(&[&connect], ButtonKind::Secondary),
    ));
    items.push((
        Hit::GoogleDisconnect,
        if g.confirm {
            sure.clone()
        } else {
            disconnect.clone()
        },
        if g.confirm {
            ButtonKind::Confirm
        } else {
            ButtonKind::Secondary
        },
        can_disconnect,
        b.button_w(&[&disconnect, &sure], ButtonKind::Secondary),
    ));
    let row_cy = buttons_y + ROW_H / 2.0;
    let x = b.buttons(b.g.right, row_cy, items);
    let left_w = (x - 2.0 * GAP - card.x - INSET).max(0.0);
    match s.google_note {
        // A message after a click stands in for the status for a few seconds.
        Some((note, tone)) => {
            let rect = Rect {
                x: card.x + INSET,
                y: row_cy - 9.0,
                w: left_w,
                h: 18.0,
            };
            b.text(rect, note.to_owned(), Font::Desc, tone, Align::Left);
        }
        None => {
            let (key, tone) = google_status_key(&g);
            b.chip(card.x + INSET, row_cy, b.t(key), tone, left_w);
        }
    }
    if g.built_in && !g.has_id {
        // Under the card, on the left: the way to the user's own client.
        let advanced = b.t(Key::GoogleAdvanced);
        let kind = ButtonKind::Disclosure(g.advanced);
        let w = b.button_w(&[&advanced], kind);
        let top = card.y + card.h + 4.0;
        let item = (Hit::GoogleAdvanced, advanced, kind, true, w);
        b.buttons(b.g.content_x + w, top + CONTROL_H / 2.0, vec![item]);
        b.y = top + CONTROL_H + CARD_GAP;
    }

    // Claude Code hooks.
    b.eyebrow(Key::ClaudeCode, b.g.content_w - 2.0);
    let card = b.card(ROW_H);
    let (install, remove) = (b.t(Key::InstallHooks), b.t(Key::RemoveHooks));
    // Unreadable settings (`None`): both stay on, so a click reports why.
    let complete = s.hooks.is_some_and(|h| h.complete);
    let any = s.hooks.is_none_or(|h| h.any);
    let items = vec![
        (
            Hit::HooksInstall,
            install.clone(),
            kind(!complete),
            !complete,
            b.button_w(&[&install], ButtonKind::Secondary),
        ),
        (
            Hit::HooksRemove,
            remove.clone(),
            ButtonKind::Secondary,
            any,
            b.button_w(&[&remove], ButtonKind::Secondary),
        ),
    ];
    let x = b.buttons(b.g.right, card.y + ROW_H / 2.0, items);
    let desc = match s.hook_note {
        Some((note, tone)) => (note.to_owned(), tone),
        None => match s.hooks {
            Some(h) if h.complete => (b.t(Key::HooksOn), Tone::Good),
            Some(_) => (b.t(Key::HooksOff), Tone::Secondary),
            None => (b.t(Key::HooksUnknown), Tone::Warn),
        },
    };
    b.row_text(card, card.y, b.t(Key::ClaudeCode), Some(desc), true, x);
}

fn about(b: &mut Builder, s: &State) {
    // The logo with the name, version and tagline beside it.
    let top = FIRST_CARD_Y + 2.0;
    b.l.about_logo = Some(Rect {
        x: b.g.content_x + 2.0,
        y: top,
        w: ABOUT_LOGO,
        h: ABOUT_LOGO,
    });
    let text_x = b.g.content_x + 2.0 + ABOUT_LOGO + 16.0;
    let text_w = b.g.content_x + b.g.content_w - text_x;
    let line = |y, h| Rect {
        x: text_x,
        y,
        w: text_w,
        h,
    };
    b.text(
        line(top + 2.0, 26.0),
        "Vale".into(),
        Font::AboutName,
        Tone::Primary,
        Align::Left,
    );
    let version = version_label(b.lang, s.version);
    b.text(
        line(top + 28.0, 18.0),
        version,
        Font::AboutVersion,
        Tone::Secondary,
        Align::Left,
    );
    let tagline = b.t(Key::AboutTagline);
    b.text(
        line(top + 46.0, 18.0),
        tagline,
        Font::AboutVersion,
        Tone::Secondary,
        Align::Left,
    );
    b.y = top + ABOUT_LOGO + CARD_GAP;
    titled(b, Key::GroupLinks);

    let card = b.card(4.0 * ROW_H);
    let row_y = |i: usize| card.y + i as f32 * ROW_H;
    // The source page opens from a bare "open" glyph; the update row and the
    // data folder have a button.
    let repo = (
        Hit::Repo,
        Key::SourceCode,
        "github.com/hartono0297/vale".to_owned(),
        Key::OpenGithub,
        ButtonKind::External,
    );
    let data = (
        Hit::DataFolder,
        Key::DataFolder,
        s.data_dir.to_owned(),
        Key::OpenDataFolder,
        ButtonKind::Secondary,
    );
    for (i, (hit, label, desc, button, kind)) in [(0, repo), (3, data)] {
        let y = row_y(i);
        let button = b.t(button);
        let w = b.button_w(&[&button], kind);
        let item = (hit, button, kind, true, w);
        // The glyph, not its larger click area, ends at the content edge.
        let right = if kind == ButtonKind::External {
            b.g.right + (ICON_BUTTON - EXTERNAL_GLYPH) / 2.0
        } else {
            b.g.right
        };
        let x = b.buttons(right, y + ROW_H / 2.0, vec![item]);
        b.row_text(card, y, b.t(label), Some((desc, Tone::Secondary)), false, x);
        if i > 0 {
            b.divider(card, y);
        }
    }

    // Pembaruan: what is known about an update, and the button for the next
    // step (check, install, or nothing while one runs).
    let (desc, button, enabled) = update_row_texts(b, s);
    let y = row_y(1);
    let w = b.button_w(&[&button], ButtonKind::Secondary);
    let item = (Hit::UpdateCheck, button, ButtonKind::Secondary, enabled, w);
    let x = b.buttons(b.g.right, y + ROW_H / 2.0, vec![item]);
    b.row_text(
        card,
        y,
        b.t(Key::Updates),
        Some((desc, Tone::Secondary)),
        false,
        x,
    );
    b.divider(card, y);

    let y = row_y(2);
    let x = b.toggle(Hit::UpdateAuto, b.g.right, y + ROW_H / 2.0, s.update_auto);
    let desc = Some((b.t(Key::UpdateAutoDesc), Tone::Secondary));
    b.row_text(card, y, b.t(Key::UpdateAuto), desc, false, x);
    b.divider(card, y);

    whats_new_card(b);
    titled(b, Key::GroupMoveSettings);
    move_card(b, s);
}

/// "Apa yang baru": the points of the latest versions, one row per version
/// (the version over its wrapped points). The "Diperbarui" notice opens
/// Settings here (`CardId::WhatsNew`).
fn whats_new_card(b: &mut Builder) {
    let top = b.eyebrow(Key::GroupWhatsNew, b.g.content_w - 4.0);
    b.l.card_tops.push((CardId::WhatsNew, top));
    let probe = Rect {
        x: b.g.content_x,
        y: 0.0,
        w: b.g.content_w,
        h: 0.0,
    };
    let text_w = row_text_w(probe, b.g.right);
    let open = b.t(Key::WhatsNewOpen);
    let link_w = b.button_w(&[&open], ButtonKind::Disclosure(false));
    // Text beside the link keeps the usual text-to-control gap.
    let linked_w = row_text_w(probe, b.g.right - link_w);
    // Per version: its lines with their offset under the first line, the
    // offset of each linked point's first line, and the row's height.
    struct Row {
        version: &'static str,
        lines: Vec<(String, f32, f32)>,
        links: Vec<(usize, f32)>,
        label_w: f32,
        h: f32,
    }
    let rows: Vec<Row> = crate::whats_new::latest(3)
        .iter()
        .map(|e| {
            let mut lines = Vec::new();
            let mut links = Vec::new();
            let mut off = 0.0;
            let mut after_link = false;
            for (i, p) in crate::whats_new::points(e, b.lang).iter().enumerate() {
                let linked = e.go.iter().any(|(at, _)| *at == i);
                let w = if linked { linked_w } else { text_w };
                if linked {
                    // The link is taller than a line: keep it off the line above.
                    if off > 0.0 && !after_link {
                        off += LINK_LEAD_GAP;
                    }
                    links.push((i, off));
                }
                after_link = linked;
                for line in b.wrap(&format!("\u{2022} {p}"), Font::Desc, w) {
                    lines.push((line, off, w));
                    off += DESC_LINE_H;
                }
                if linked {
                    off += LINK_POINT_GAP;
                }
            }
            Row {
                version: e.version,
                h: ROW_H + (off - DESC_LINE_H).max(0.0),
                label_w: if e.go.iter().any(|(at, _)| *at == 0) {
                    linked_w
                } else {
                    text_w
                },
                lines,
                links,
            }
        })
        .collect();
    let card = b.card(rows.iter().map(|r| r.h).sum());
    let mut y = card.y;
    for (entry, row) in rows.into_iter().enumerate() {
        if y > card.y {
            b.divider(card, y);
        }
        let x = card.x + INSET;
        let joined = row.lines.iter().map(|l| l.0.as_str()).collect::<Vec<_>>().join(" ");
        b.record_row(card, y, row.h, row.version, Some(&joined));
        // The offsets (7 / 20 / 28 / 16) must stay in step with `row_text_lines`.
        let label_rect = Rect { x, y: y + 7.0, w: row.label_w, h: 20.0 };
        b.text(label_rect, row.version.to_owned(), Font::Label, Tone::Primary, Align::Left);
        for (line, off, w) in row.lines {
            let rect = Rect { x, y: y + 28.0 + off, w, h: 16.0 };
            b.text(rect, line, Font::Desc, Tone::Secondary, Align::Left);
        }
        for (point, off) in row.links {
            b.l.controls.push(Control::Button(Button {
                hit: Hit::WhatsNewGo { entry, point },
                rect: Rect {
                    x: b.g.right - link_w,
                    y: y + 28.0 + off + 8.0 - WHATS_NEW_LINK_H / 2.0,
                    w: link_w,
                    h: WHATS_NEW_LINK_H,
                },
                label: open.clone(),
                kind: ButtonKind::Disclosure(false),
                enabled: true,
            }));
        }
        y += row.h;
    }
}

/// Where a What's new point's "Buka" link leads.
pub fn whats_new_target(entry: usize, point: usize) -> Option<crate::whats_new::Go> {
    let e = crate::whats_new::ENTRIES.get(entry)?;
    e.go.iter().find(|(at, _)| *at == point).map(|(_, go)| *go)
}

/// The index in `search_rows` of the first row labelled `label`.
pub fn row_order(l: &Layout, label: &str) -> Option<usize> {
    l.search_rows.iter().position(|r| r.label == label)
}

/// "Pindah ke PC lain": the export row, and the import row that turns into
/// "Batal" / "Impor & mulai ulang" once a checked file waits. Each row's text
/// wraps beside its buttons and the row grows to fit, like the other wrapping
/// rows.
fn move_card(b: &mut Builder, s: &State) {
    let pending = matches!(s.transfer, TransferView::Pending { .. });
    let button = |hit, key, kind| {
        let label = b.t(key);
        let w = b.button_w(&[&label], kind);
        (hit, label, kind, true, w)
    };
    let export = button(Hit::ConfigExport, Key::TransferExportButton, ButtonKind::Secondary);
    let import = if pending {
        vec![
            button(Hit::ConfigImportCancel, Key::Cancel, ButtonKind::Secondary),
            button(Hit::ConfigImportConfirm, Key::TransferConfirm, ButtonKind::Primary),
        ]
    } else {
        vec![button(Hit::ConfigImport, Key::TransferImportButton, ButtonKind::Secondary)]
    };
    let width_of = |items: &[(Hit, String, ButtonKind, bool, f32)]| {
        items.iter().map(|i| i.4).sum::<f32>() + GAP * (items.len().max(1) - 1) as f32
    };
    let probe = Rect {
        x: b.g.content_x,
        y: 0.0,
        w: b.g.content_w,
        h: 0.0,
    };
    let text_w = |items: &[(Hit, String, ButtonKind, bool, f32)]| {
        row_text_w(probe, b.g.right - width_of(items))
    };

    let (export_desc, export_tone) = match &s.transfer {
        // A file waiting does not change this row: it shows what it does.
        TransferView::Exported(name) if !pending => (
            b.fit_name(&format!("{}: ", b.t(Key::TransferSaved)), name, text_w(&[export.clone()])),
            Tone::Secondary,
        ),
        TransferView::ExportFailed => (b.t(Key::TransferExportFailed), Tone::Bad),
        _ => (b.t(Key::TransferExportDesc), Tone::Secondary),
    };
    let (import_desc, import_tone) = match &s.transfer {
        // A refusal (a recording runs) takes the place of the "from" line.
        TransferView::Pending { refusal: Some(why), .. } => (why.clone(), Tone::Bad),
        TransferView::Pending { app_version, date, .. } => {
            let from = b.t(Key::TransferFromVale);
            let head = match date {
                Some(d) => format!("{from} {app_version}, {}", short_date(b.lang, *d)),
                None => format!("{from} {app_version}"),
            };
            (format!("{head}. {}", b.t(Key::TransferPendingNote)), Tone::Secondary)
        }
        TransferView::Refused(why) => (why.clone(), Tone::Bad),
        _ => (b.t(Key::TransferImportDesc), Tone::Secondary),
    };
    let export_lines = b.wrap(&export_desc, Font::Desc, text_w(&[export.clone()]));
    let import_lines = b.wrap(&import_desc, Font::Desc, text_w(&import));
    let (export_h, import_h) = (
        wrapped_row_h(export_lines.len()),
        wrapped_row_h(import_lines.len()),
    );

    let card = b.card(export_h + import_h);
    let import_y = card.y + export_h;
    b.divider(card, import_y);
    for (y, h, items, label, lines, tone) in [
        (card.y, export_h, vec![export], Key::TransferExport, export_lines, export_tone),
        (import_y, import_h, import, Key::TransferImport, import_lines, import_tone),
    ] {
        let x = b.buttons(b.g.right, y + h / 2.0, items);
        b.row_text_lines(card, y, b.t(label), lines, tone, x);
    }
}

/// The Pembaruan row's description, button label and whether the button works.
fn update_row_texts(b: &Builder, s: &State) -> (String, String, bool) {
    match &s.update_row {
        UpdateRow::Idle => (
            update_installed(b.lang, s.version),
            b.t(Key::UpdateCheckNow),
            true,
        ),
        UpdateRow::Checking => (b.t(Key::UpdateChecking), b.t(Key::UpdateCheckNow), false),
        UpdateRow::Available(version) => (
            update_available(b.lang, version),
            b.t(Key::UpdateButton),
            true,
        ),
        UpdateRow::Downloading(pct) => (
            update_downloading(b.lang, *pct),
            b.t(Key::UpdateButton),
            false,
        ),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Every row set, with the longest combos the field has to hold.
    fn long_hotkeys() -> Hotkeys {
        let hk = |t: &str| crate::hotkey::parse(t).unwrap();
        Hotkeys {
            search: hk("Win+Ctrl+Alt+Shift+PageDown"),
            clipboard: hk("Win+Ctrl+Alt+Shift+NumMultiply"),
            devices: hk("Ctrl+Alt+F13"),
            arrange: hk("Win+Alt+S"),
            screenshot: hk("Ctrl+PrtSc"),
            lyrics_card: hk("Win+Ctrl+Alt+Shift+PageUp"),
            sticky_note: hk("Win+Ctrl+Alt+Shift+End"),
            sticky_list: hk("Win+Ctrl+Alt+Shift+Home"),
            record: hk("Win+Ctrl+Alt+Shift+Insert"),
            record_mute: hk("Win+Ctrl+Alt+Shift+Delete"),
            record_screen: hk("Win+Ctrl+Alt+Shift+NumSubtract"),
            record_zoom: hk("Win+Ctrl+Alt+Shift+NumAdd"),
            captions: hk("Win+Ctrl+Alt+Shift+NumDivide"),
        }
    }

    fn row(number: usize, x: i32, primary: bool, name: &str, path: &str) -> MonitorRow {
        MonitorRow {
            number,
            name: name.into(),
            w: 1920,
            h: 1080,
            rect: crate::arrange::Rect::new(x, 0, 1920, 1080),
            primary,
            path: path.into(),
            selectable: !path.is_empty(),
        }
    }

    /// Three screens side by side, the middle one primary, two with the same
    /// friendly name; and the one used to look at a single monitor.
    fn three() -> &'static [MonitorRow] {
        static LIST: std::sync::OnceLock<Vec<MonitorRow>> = std::sync::OnceLock::new();
        LIST.get_or_init(|| {
            vec![
                row(1, -1920, false, "DELL U2415", r"\\?\DISPLAY#DEL#1"),
                row(2, 0, true, "LG 27UL850", r"\\?\DISPLAY#GSM#2"),
                row(3, 1920, false, "DELL U2415", r"\\?\DISPLAY#DEL#3"),
            ]
        })
    }

    fn one() -> &'static [MonitorRow] {
        static LIST: std::sync::OnceLock<Vec<MonitorRow>> = std::sync::OnceLock::new();
        LIST.get_or_init(|| vec![row(1, 0, true, "Generic PnP Monitor", r"\\?\DISPLAY#X#1")])
    }

    fn states() -> Vec<State<'static>> {
        let mut out = Vec::new();
        for lang in [Lang::Id, Lang::En] {
            for (status, dirty, has_id, confirm, built_in, advanced) in [
                (CalStatus::NotConfigured, false, false, false, false, false),
                (CalStatus::NotConfigured, true, true, false, false, false),
                (CalStatus::NeedsLogin, false, true, false, false, false),
                (CalStatus::Reconnect, true, true, false, false, false),
                (CalStatus::Ok, false, true, false, false, false),
                (CalStatus::Ok, false, true, true, false, false),
                (CalStatus::Offline, false, true, false, false, false),
                // A build with Vale's own Google client.
                (CalStatus::NeedsLogin, false, false, false, true, false),
                (CalStatus::Ok, false, false, true, true, false),
                (CalStatus::Reconnect, true, true, false, true, true),
            ] {
                for (hooks, locked, battery) in [
                    (Some((true, true)), false, true),
                    (Some((false, true)), false, true),
                    (Some((false, false)), true, false),
                    (None, true, true),
                ] {
                    let hooks = hooks.map(|(complete, any)| HookState { complete, any });
                    // Every mascot in turn, so each page is checked with all three.
                    let mascot = Mascot::ALL[out.len() % Mascot::ALL.len()];
                    out.push(State {
                        lang,
                        style: Style::Notch,
                        accent: Accent::Ochre,
                        surface: Surface::Graphite,
                        font: if locked { UiFont::Mono } else { UiFont::Sans },
                        window: WindowTheme::System,
                        notch_width: if locked { NOTCH_W_MAX } else { NOTCH_W_MIN },
                        notch_height: if locked { NOTCH_H_MAX } else { NOTCH_H_MIN },
                        notch_fill: if locked {
                            NotchFill::Transparent
                        } else {
                            NotchFill::Solid
                        },
                        notch_opacity: if locked { 0 } else { 100 },
                        glass_part: GlassPart::ALL[out.len() % GlassPart::ALL.len()],
                        glass_tint: if locked { GLASS_TINT_MAX } else { GLASS_TINT_MIN },
                        glass_blur: if locked { GLASS_BLUR_MAX } else { GLASS_BLUR_MIN },
                        glass_fallback: locked,
                        glass_live: out.len() % 3 == 2,
                        notch_style: NotchStyle::ALL[out.len() % NotchStyle::ALL.len()],
                        // Locked: three screens and a saved one that is gone;
                        // otherwise the primary with no list.
                        notch_monitor: if locked {
                            NotchMonitor::Chosen {
                                path: r"\\?\DISPLAY#GONE#9".into(),
                                name: "Samsung Odyssey G7 (Wide)".into(),
                            }
                        } else {
                            NotchMonitor::Primary
                        },
                        monitors: if locked { three() } else { &[] },
                        idle_clock: locked,
                        eq_follow_audio: !locked,
                        stay_behind: !locked,
                        robot: !locked,
                        robot_motion: if locked { Motion::Off } else { Motion::Saver },
                        robot_sleep: if locked { 60 } else { 1 },
                        mascot_play: if locked {
                            MascotPlay::Mati
                        } else {
                            MascotPlay::Sesekali
                        },
                        play_info_open: false,
                        mascot_hours: if locked { 0 } else { 1 },
                        greeting: locked,
                        sleep_reminder: locked,
                        mascot,
                        falk_color: if locked {
                            FalkColor::WhiteFace
                        } else {
                            FalkColor::Lutino
                        },
                        octopus_color: if locked {
                            OctopusColor::Purple
                        } else {
                            OctopusColor::Coral
                        },
                        corgi_color: if locked {
                            CorgiColor::Krem
                        } else {
                            CorgiColor::Jeruk
                        },
                        mascot_look: if locked { MascotLook::LampuTidur } else { MascotLook::Datar },
                        look_shown: MascotLook::Datar,
                        look_note: if locked { LookNote::Unsupported } else { LookNote::None },
                        cat_color: if locked {
                            CatColor::Black
                        } else {
                            CatColor::Calico
                        },
                        cat_accessory: if locked {
                            CatAccessory::Crown
                        } else {
                            CatAccessory::Glasses
                        },
                        cat_follow: !locked,
                        notch_peek: locked,
                        cat_dance: !locked,
                        cat_face: if locked {
                            CatFace::Sleep
                        } else {
                            CatFace::Idle
                        },
                        scroll: 0.0,
                        search: None,
                        lyrics: !locked,
                        shell: if locked {
                            Shell::Cmd
                        } else {
                            Shell::PowerShell
                        },
                        cli_start: if locked {
                            CliStart::Last
                        } else {
                            CliStart::Explorer
                        },
                        open_mode: if locked {
                            OpenMode::Click
                        } else {
                            OpenMode::Hover
                        },
                        device_notices: !locked,
                        recording: RecordingPrefs::default(),
                        rec_devices: [String::new(), String::new()],
                        // Locked: every row set, the longest combos, taken,
                        // one being recorded and one refused. Otherwise the
                        // defaults.
                        hotkeys: if locked {
                            long_hotkeys()
                        } else {
                            Hotkeys::default()
                        },
                        hotkey_failed: [locked; HotkeyId::ALL.len()],
                        widgets: if locked {
                            WidgetPrefs {
                                show: false,
                                layer: WidgetLayer::Top,
                                fullscreen: FullscreenRule::Keep,
                                lock: true,
                                cat_peek: false,
                                tilt: false,
                                clip_fill: true,
                            }
                        } else {
                            WidgetPrefs::default()
                        },
                        sticky_count: if locked { 20 } else { 0 },
                        countdown_count: if locked { 10 } else { 0 },
                        sticky_page: false,
                        hotkey_recording: locked.then_some(HotkeyId::Devices),
                        hotkey_error: locked.then_some((
                            HotkeyId::Clipboard,
                            RejectMsg::UsedBy(HotkeyId::Screenshot),
                        )),
                        arrange: ArrangeSettings::default(),
                        arrange_edit: None,
                        autostart: true,
                        battery_threshold: 50,
                        has_battery: battery,
                        disk_warn_gb: if locked { 100 } else { 5 },
                        ram_warn_percent: if locked { 98 } else { 70 },
                        mole_protect: !locked,
                        pomodoro: PomoSettings {
                            focus_min: 120,
                            short_break_min: 30,
                            long_break_min: 60,
                            sessions: 12,
                        },
                        pomodoro_locked: locked,
                        google: GoogleState {
                            status,
                            dirty,
                            has_id,
                            confirm,
                            built_in,
                            advanced,
                        },
                        google_note: None,
                        notif: NotifSettings {
                            record: !locked,
                            max_items: if locked { NOTIF_MAX } else { NOTIF_MIN },
                            persist: locked,
                            paused: false,
                            toast_style: if locked {
                                ToastStyle::Full
                            } else {
                                ToastStyle::Compact
                            },
                        },
                        muted: if locked {
                            vec![
                                "Claude".to_owned(),
                                "Orca".to_owned(),
                                "Microsoft Teams (work or school)".to_owned(),
                            ]
                        } else {
                            Vec::new()
                        },
                        notif_confirm: !locked,
                        clip_confirm: !locked,
                        hooks,
                        hook_note: None,
                        clip: ClipboardSettings {
                            enabled: !locked,
                            max_items: if locked { MAX_ITEMS } else { MIN_ITEMS },
                            ..ClipboardSettings::default()
                        },
                        shot: ScreenshotSettings {
                            preview: !locked,
                            on_ignore: if locked {
                                ShotIgnore::Delete
                            } else {
                                ShotIgnore::Keep
                            },
                            show_secs: if locked { 30 } else { 4 },
                            tool: if locked {
                                ShotTool::Windows
                            } else {
                                ShotTool::Vale
                            },
                            auto_copy: !locked,
                            after_capture: if locked {
                                AfterCapture::Inline
                            } else {
                                AfterCapture::Editor
                            },
                        },
                        pages: if locked {
                            let mut p = PanelPages::default();
                            p.toggle(Page::Cli);
                            p.move_to(Page::Shortcuts, 0);
                            p
                        } else {
                            PanelPages::default()
                        },
                        tiles: if locked {
                            let mut t = ShortcutTiles::default();
                            t.toggle(7);
                            let own = crate::tiles::CustomTile::new(
                                "Gmail",
                                CustomKind::Url,
                                "https://mail.google.com",
                            );
                            t.add(own.expect("valid"));
                            // Full, and two past the twelfth (added by
                            // hand): both notes show.
                            for i in 0..5 {
                                let own = crate::tiles::CustomTile::new(
                                    &format!("Proyek {i}"),
                                    CustomKind::Folder,
                                    r"D:\Proyek\sebuah folder dengan nama yang panjang",
                                );
                                t.add(own.expect("valid"));
                            }
                            // One own tile that is off: the page is full.
                            let last = t.entries().len() - 1;
                            t.toggle(last);
                            t
                        } else {
                            ShortcutTiles::default()
                        },
                        drag: None,
                        tile_form: None,
                        tile_note: None,
                        version: "2.1.0",
                        update_auto: true,
                        update_row: UpdateRow::Idle,
                        data_dir: r"%APPDATA%\Vale",
                        transfer: TransferView::Idle,
                        transcript: TranscriptView::default(),
                        transcript_choose: false,
                        transcript_confirm: None,
                        captions: CaptionPrefs::default(),
                    });
                }
            }
        }
        // Every fixed message beside the buttons, in both languages.
        let notes = [
            Key::Saved,
            Key::CheckBrowser,
            Key::Disconnected,
            Key::HooksOn,
            Key::HooksAlready,
            Key::HooksRemoved,
            Key::HooksNone,
        ];
        let base = out[0].clone();
        for lang in [Lang::Id, Lang::En] {
            for key in notes {
                out.push(State {
                    lang,
                    google_note: Some((text(lang, key), Tone::Good)),
                    hook_note: Some((text(lang, key), Tone::Good)),
                    ..base.clone()
                });
            }
        }
        // The own-shortcut form open on each kind with each message, the
        // note after a tile added off, and a row in hand on each list: with
        // the default lists and with the long, full ones.
        for base in [out[0].clone(), out[2].clone()] {
            for lang in [Lang::Id, Lang::En] {
                for kind in CustomKind::ALL {
                    for error in [
                        None,
                        Some(Key::TileErrName),
                        Some(Key::TileErrPath),
                        Some(Key::TileErrUrl),
                        Some(Key::TileOwnFull),
                    ] {
                        out.push(State {
                            lang,
                            tile_form: Some(TileForm { kind, error }),
                            ..base.clone()
                        });
                    }
                }
                out.push(State {
                    lang,
                    tile_note: Some(Key::TileAddedOff),
                    ..base.clone()
                });
                for list in [List::Pages, List::Tiles] {
                    out.push(State {
                        lang,
                        drag: Some(held_row(
                            &State {
                                lang,
                                ..base.clone()
                            },
                            list,
                            1,
                            3,
                        )),
                        ..base.clone()
                    });
                }
            }
        }
        // The Tombol pintas rows: each refusal under each row, and each row
        // being recorded.
        for base in [out[0].clone(), out[2].clone()] {
            for lang in [Lang::Id, Lang::En] {
                for id in HotkeyId::ALL {
                    for msg in [
                        RejectMsg::Reserved,
                        RejectMsg::NeedsModifier,
                        RejectMsg::UsedBy(HotkeyId::Clipboard),
                        RejectMsg::UsedBy(HotkeyId::Screenshot),
                    ] {
                        out.push(State {
                            lang,
                            hotkey_recording: None,
                            hotkey_error: Some((id, msg)),
                            ..base.clone()
                        });
                    }
                    out.push(State {
                        lang,
                        hotkey_recording: Some(id),
                        hotkey_error: None,
                        ..base.clone()
                    });
                }
            }
        }
        // Every state of the Transkrip card, in both languages.
        let base = out[0].clone();
        for lang in [Lang::Id, Lang::En] {
            for (view, choose) in tr_views() {
                out.push(State {
                    lang,
                    transcript: view,
                    transcript_choose: choose,
                    ..base.clone()
                });
            }
        }
        out
    }

    /// The Transkrip card in each of its states (`DI_TRANSCRIPT`'s, plus a
    /// failed download, a model in use, nothing on a PC without a GPU, and
    /// the engine there without a model).
    fn tr_views() -> Vec<(TranscriptView, bool)> {
        let on = TranscriptPrefs {
            enabled: true,
            ..TranscriptPrefs::default()
        };
        let base = TranscriptView {
            prefs: on.clone(),
            gpu: true,
            ..TranscriptView::default()
        };
        let installed = TranscriptView {
            installed: [true, false],
            engine_installed: true,
            used_bytes: 610_000_000,
            ..base.clone()
        };
        vec![
            (TranscriptView::default(), false),
            (base.clone(), false),
            // The first download failed: the offer says why.
            (
                TranscriptView {
                    download_error: Some((0, text(Lang::Id, Key::TrWhyChecksum).to_owned())),
                    ..base.clone()
                },
                false,
            ),
            (
                TranscriptView {
                    gpu: false,
                    ..base.clone()
                },
                false,
            ),
            (base.clone(), true),
            (
                TranscriptView {
                    engine_installed: true,
                    ..base.clone()
                },
                false,
            ),
            (
                TranscriptView {
                    download: Some((0, Progress { done: 220_000_000, total: 555_360_000 })),
                    ..base.clone()
                },
                false,
            ),
            (installed.clone(), false),
            (
                TranscriptView {
                    installed: [true, true],
                    in_use: Some(0),
                    ..installed.clone()
                },
                false,
            ),
            (
                TranscriptView {
                    download_error: Some((1, text(Lang::Id, Key::TrWhyChecksum).to_owned())),
                    problem: Some(text(Lang::Id, Key::TrWhyRuntime).to_owned()),
                    ..installed.clone()
                },
                false,
            ),
        ]
    }

    /// A drag of the row at place `from` of `list`, with the pointer a little
    /// into the place `to` (the layout's own rows say where they are).
    fn held_row(s: &State, list: List, from: usize, to: usize) -> DragView {
        let l = layout(Section::Panel, s, &Estimate);
        let tops: Vec<f32> = l
            .rows
            .iter()
            .filter(|r| r.list == list)
            .map(|r| r.rect.y)
            .collect();
        let top = tops[to] + 8.0;
        assert_eq!(drop_index(top + ROW_H / 2.0, &tops), to);
        DragView {
            list,
            from,
            to,
            top,
        }
    }

    /// Every section and state, each scrolled to the top and to the bottom.
    fn all_layouts() -> Vec<(Section, Lang, Layout)> {
        let mut out = Vec::new();
        for s in states() {
            for section in Section::ALL {
                for scroll in [0.0, f32::MAX] {
                    let s = State {
                        scroll,
                        ..s.clone()
                    };
                    out.push((section, s.lang, layout(section, &s, &Estimate)));
                }
            }
        }
        out
    }

    /// The window, or for a scrolled section its whole content as if the
    /// window were tall enough (at this scroll).
    fn canvas(l: &Layout) -> Rect {
        Rect {
            y: -l.scroll,
            h: CLIENT_H + l.scroll_max,
            ..CLIENT
        }
    }

    fn overlaps(a: Rect, b: Rect) -> bool {
        a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    }

    fn inside(inner: Rect, outer: Rect) -> bool {
        inner.x >= outer.x - 0.01
            && inner.y >= outer.y - 0.01
            && inner.right() <= outer.right() + 0.01
            && inner.bottom() <= outer.bottom() + 0.01
    }

    const CLIENT: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: CLIENT_W,
        h: CLIENT_H,
    };

    #[test]
    fn hit_regions_never_overlap() {
        for (section, lang, l) in all_layouts() {
            let hits = l.hits();
            for (i, (ha, a)) in hits.iter().enumerate() {
                for (hb, b) in &hits[i + 1..] {
                    // The gallery card holds its own (+), which wins the click.
                    if matches!((ha, hb), (Hit::WidgetAdd, Hit::WidgetCard) | (Hit::WidgetCard, Hit::WidgetAdd)) {
                        continue;
                    }
                    assert!(
                        !overlaps(*a, *b),
                        "{section:?} {lang:?}: {ha:?} overlaps {hb:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn controls_and_fields_sit_inside_their_cards() {
        let content = Rect {
            x: CONTENT_X,
            y: 0.0,
            w: CONTENT_W + LINK_PAD,
            h: CLIENT_H,
        };
        for (section, lang, l) in all_layouts() {
            for c in &l.controls {
                let bounds = c.bounds();
                // The setup guide link sits on the line above its card.
                if let Control::Button(b) = c
                    && matches!(b.kind, ButtonKind::Link | ButtonKind::Disclosure(_))
                    && !matches!(b.hit, Hit::WhatsNewGo { .. })
                {
                    assert!(inside(bounds, content), "{section:?} {lang:?}: {c:?}");
                    assert!(l.cards.iter().all(|card| !overlaps(bounds, *card)));
                    continue;
                }
                assert!(
                    l.cards.iter().any(|card| inside(bounds, *card)),
                    "{section:?} {lang:?}: {c:?} outside every card"
                );
            }
            for chip in &l.chips {
                assert!(
                    l.cards.iter().any(|card| inside(chip.rect, *card)),
                    "{section:?} {lang:?}: {chip:?}"
                );
                assert!(inside(chip.dot, chip.rect) && inside(chip.label.rect, chip.rect));
            }
            // The sidebar search field is in no card.
            for (f, r) in l.fields.iter().filter(|(f, _)| *f != Field::Search) {
                assert!(
                    l.cards.iter().any(|card| inside(*r, *card)),
                    "{section:?} {lang:?}: {f:?}"
                );
            }
            for g in &l.glyphs {
                assert!(
                    l.cards.iter().any(|card| inside(g.rect, *card)),
                    "{section:?} {lang:?}: {g:?} outside every card"
                );
            }
            let marks = l.tags.iter().map(|t| t.rect).chain(l.bars.iter().map(|b| b.rect));
            for r in marks {
                assert!(
                    l.cards.iter().any(|card| inside(r, *card)),
                    "{section:?} {lang:?}: {r:?} outside every card"
                );
            }
            for card in &l.cards {
                assert!(inside(*card, canvas(&l)), "{section:?}: card {card:?}");
                assert!(card.x >= SIDEBAR_W + PAD - 0.01);
            }
            for n in &l.nav {
                assert!(n.pill.right() <= SIDEBAR_W, "{n:?}");
            }
        }
    }

    #[test]
    fn controls_do_not_overlap_each_other_or_texts() {
        for (section, lang, l) in all_layouts() {
            assert_no_overlaps(section, lang, &l);
        }
    }

    /// No control, field, chip, glyph, tag or bar covers another or a text.
    fn assert_no_overlaps(section: Section, lang: Lang, l: &Layout) {
        {
            let mut boxes: Vec<(String, Rect)> = l
                .controls
                .iter()
                // A gallery card's click area lies under its own texts and (+).
                .filter(|c| !matches!(c, Control::Area { .. }))
                .map(|c| (format!("{c:?}"), c.bounds()))
                .collect();
            boxes.extend(l.fields.iter().map(|(f, r)| (format!("{f:?}"), *r)));
            boxes.extend(l.chips.iter().map(|c| (format!("{c:?}"), c.rect)));
            boxes.extend(l.glyphs.iter().map(|g| (format!("{g:?}"), g.rect)));
            boxes.extend(l.tags.iter().map(|t| (format!("{t:?}"), t.rect)));
            boxes.extend(l.bars.iter().map(|b| (format!("{b:?}"), b.rect)));
            for (i, (na, a)) in boxes.iter().enumerate() {
                for (nb, b) in &boxes[i + 1..] {
                    assert!(!overlaps(*a, *b), "{section:?} {lang:?}: {na} / {nb}");
                }
                for t in &l.texts {
                    assert!(
                        !overlaps(*a, t.rect),
                        "{section:?} {lang:?}: {na} covers {:?}",
                        t.text
                    );
                }
            }
        }
    }

    /// Every text fits its box with the generous estimate, in both languages.
    #[test]
    fn texts_fit_in_both_languages() {
        let m = Estimate;
        for (section, lang, l) in all_layouts() {
            let mut texts: Vec<&Text> = l.texts.iter().collect();
            texts.extend(l.title.iter());
            texts.extend(l.brand.iter());
            texts.extend(l.nav.iter().map(|n| &n.label));
            texts.extend(l.chips.iter().map(|c| &c.label));
            texts.extend(l.tags.iter());
            for c in &l.controls {
                if let Control::Stepper { value, .. } = c {
                    texts.push(value);
                }
            }
            for t in texts {
                let w = m.width(&t.text, t.font);
                assert!(
                    w <= t.rect.w + 0.01,
                    "{section:?} {lang:?}: {:?} needs {w:.0} px, has {:.0}",
                    t.text,
                    t.rect.w
                );
                assert!(t.rect.h >= t.font.size(), "{:?} too short", t.text);
                assert!(inside(t.rect, canvas(&l)), "{:?}", t.text);
            }
            for c in &l.controls {
                let labels: Vec<(&str, Rect, f32)> = match c {
                    Control::Segmented { items, .. } => items
                        .iter()
                        .map(|s| (s.label.as_str(), s.rect, 0.0))
                        .collect(),
                    Control::Button(b)
                        if matches!(b.kind, ButtonKind::Link | ButtonKind::Disclosure(_)) =>
                    {
                        vec![(b.label.as_str(), b.rect, LINK_GLYPH_W)]
                    }
                    // The label is not drawn.
                    Control::Button(b) if b.kind == ButtonKind::External => Vec::new(),
                    Control::Button(b) => vec![(b.label.as_str(), b.rect, 0.0)],
                    _ => Vec::new(),
                };
                for (label, rect, extra) in labels {
                    let w = m.width(label, Font::Control) + extra;
                    assert!(w <= rect.w, "{section:?} {lang:?}: {label:?}");
                }
            }
            // The accent description names any swatch under the pointer.
            if let Some(i) = l.accent_desc {
                for a in Accent::ALL {
                    let name = text(lang, accent_key(*a));
                    assert!(m.width(name, Font::Desc) <= l.texts[i].rect.w);
                }
            }
        }
    }

    /// The sections that overflow the window and so scroll, whatever the
    /// state: Umum (the "Setup awal" row: 12 px past the margin at the
    /// minimum size), Tampilan (three cards and the preview), Kucing, Panel (the two
    /// lists), Clipboard (history and screenshot), Tombol pintas (the header
    /// and eight rows, past the margin at the minimum size) and Fitur
    /// (five cards), and Tentang (the logo, "Tautan" and "Pindah ke PC lain":
    /// 50 px past the margin at the minimum size).
    const SCROLLING: [Section; 8] = [
        Section::General,
        Section::Appearance,
        Section::Cat,
        Section::Panel,
        Section::Clipboard,
        Section::Hotkeys,
        Section::Features,
        Section::About,
    ];

    /// Every section fits the window's height. `SCROLLING` ones scroll by
    /// exactly what they lack and then the last card meets the bottom margin;
    /// the rest (Integrasi) never scroll.
    #[test]
    fn everything_fits_in_the_window_height() {
        for (section, lang, l) in all_layouts() {
            let bottom = l
                .cards
                .iter()
                .map(Rect::bottom)
                .chain(l.texts.iter().map(|t| t.rect.bottom()))
                .fold(0.0, f32::max);
            let unscrolled = bottom + l.scroll;
            assert!(
                unscrolled - l.scroll_max <= CLIENT_H - PAD + 0.01,
                "{section:?} {lang:?}: {bottom}"
            );
            if SCROLLING.contains(&section) {
                assert!(l.scroll_max > 0.0 && l.viewport.is_some(), "{section:?}");
                // Scrolled to the end, the last card ends at the margin.
                if l.scroll == l.scroll_max {
                    assert!(
                        (bottom - (CLIENT_H - PAD)).abs() < 0.01,
                        "{section:?} {lang:?}: {bottom}"
                    );
                }
            } else {
                assert_eq!((l.scroll_max, l.viewport), (0.0, None), "{section:?}");
            }
        }
    }

    #[test]
    fn exactly_the_overflowing_sections_get_a_viewport() {
        let base = states()[0].clone();
        for lang in [Lang::Id, Lang::En] {
            let state = State {
                lang,
                ..base.clone()
            };
            let scrolling: Vec<Section> = Section::ALL
                .into_iter()
                .filter(|s| layout(*s, &state, &Estimate).viewport.is_some())
                .collect();
            assert_eq!(scrolling, SCROLLING, "{lang:?}");
            // Integrasi never scrolls, whatever the state (Google, a
            // recording, a refused combo, taken hotkeys).
            for s in states() {
                let l = layout(Section::Integrations, &s, &Estimate);
                assert!(l.viewport.is_none());
            }
        }
    }

    /// The layouts of every section and state at `client`, each scrolled to
    /// the top and to the end.
    fn layouts_in(client: (f32, f32)) -> Vec<(Section, Lang, Layout)> {
        let mut out = Vec::new();
        for s in states() {
            for section in Section::ALL {
                for scroll in [0.0, f32::MAX] {
                    let s = State {
                        scroll,
                        ..s.clone()
                    };
                    out.push((section, s.lang, layout_in(section, &s, &Estimate, client)));
                }
            }
        }
        out
    }

    #[test]
    fn layout_in_at_the_minimum_size_is_the_layout() {
        for s in states() {
            for section in Section::ALL {
                for scroll in [0.0, 100.0, f32::MAX] {
                    let s = State {
                        scroll,
                        ..s.clone()
                    };
                    let want = layout(section, &s, &Estimate);
                    assert_eq!(
                        layout_in(section, &s, &Estimate, (CLIENT_W, CLIENT_H)),
                        want,
                        "{section:?}"
                    );
                    // Smaller than the minimum is the minimum.
                    assert_eq!(layout_in(section, &s, &Estimate, (10.0, 10.0)), want);
                }
            }
        }
    }

    #[test]
    fn the_column_at_the_minimum_size_is_where_it_always_was() {
        let g = Geom::new((CLIENT_W, CLIENT_H));
        assert_eq!(
            (g.content_x, g.content_w, g.right),
            (208.0, 488.0, CONTENT_X + CONTENT_W - INSET)
        );
        assert_eq!((CONTENT_X, CONTENT_W), (208.0, 488.0));
    }

    #[test]
    fn a_wide_window_centres_a_column_capped_at_760() {
        let client = (1400.0, 900.0);
        let g = Geom::new(client);
        let want_x = SIDEBAR_W + PAD + ((1400.0 - SIDEBAR_W - 2.0 * PAD - 760.0) / 2.0).round();
        assert_eq!((g.content_x, g.content_w), (want_x, 760.0));
        // The sidebar depends on the language only.
        let min_of = |lang: Lang| {
            let s = states().into_iter().find(|s| s.lang == lang).unwrap();
            layout(Section::General, &s, &Estimate)
        };
        let min = [min_of(Lang::Id), min_of(Lang::En)];
        for (section, lang, l) in layouts_in(client) {
            let min = &min[usize::from(lang == Lang::En)];
            for card in &l.cards {
                assert_eq!((card.x, card.w), (g.content_x, 760.0), "{section:?}");
            }
            let lo = g.content_x - 0.01;
            let hi = g.content_x + 760.0 + 0.01;
            let within = |r: Rect, what: &str| {
                assert!(
                    r.x >= lo && r.right() <= hi,
                    "{section:?} {lang:?}: {what} {r:?} leaves the column"
                );
            };
            for c in &l.controls {
                let bounds = c.bounds();
                // The setup guide link sits just past the column's edge.
                let link = matches!(
                    c,
                    Control::Button(b) if matches!(b.kind, ButtonKind::Link | ButtonKind::Disclosure(_))
                );
                if link {
                    assert!(bounds.x >= lo && bounds.right() <= hi + LINK_PAD, "{c:?}");
                } else {
                    within(bounds, &format!("{c:?}"));
                }
            }
            for t in &l.texts {
                within(t.rect, &t.text);
            }
            for (f, r) in l.fields.iter().filter(|(f, _)| *f != Field::Search) {
                within(*r, &format!("{f:?}"));
            }
            for chip in &l.chips {
                within(chip.rect, "chip");
            }
            for g in &l.glyphs {
                within(g.rect, &format!("{g:?}"));
            }
            for r in l.preview.iter().chain(&l.cat_preview).chain(&l.about_logo) {
                within(*r, "picture");
            }
            // The sidebar does not move; the title follows the column.
            assert_eq!(l.logo, min.logo);
            assert_eq!(l.brand, min.brand);
            assert_eq!(l.nav, min.nav);
            assert_eq!(l.search_glyph, min.search_glyph);
            assert_eq!(l.fields[0], min.fields[0]);
            let title = l.title.as_ref().expect("a title");
            assert_eq!((title.rect.x, title.rect.w), (g.content_x, 760.0));
        }
    }

    #[test]
    fn a_window_a_little_wider_has_an_uncapped_column_from_the_same_start() {
        let client = (900.0, 520.0);
        for (section, _, l) in layouts_in(client) {
            for card in &l.cards {
                assert_eq!(
                    (card.x, card.w),
                    (208.0, 900.0 - 184.0 - 48.0),
                    "{section:?}"
                );
            }
            let title = l.title.as_ref().expect("a title");
            assert_eq!((title.rect.x, title.rect.w), (208.0, 668.0));
        }
        // Controls end at the card's inner edge.
        let g = Geom::new(client);
        assert_eq!(g.right, 208.0 + 668.0 - INSET);
    }

    #[test]
    fn a_tall_window_needs_no_viewport() {
        for (section, lang, l) in layouts_in((720.0, 3100.0)) {
            assert_eq!(
                (l.scroll_max, l.scroll, l.viewport),
                (0.0, 0.0, None),
                "{section:?} {lang:?}"
            );
            assert_eq!(l.scrollbar(), None);
        }
    }

    #[test]
    fn a_window_between_scrolls_by_what_it_lacks() {
        let client = (720.0, 700.0);
        let mut scrolled = 0;
        for (section, lang, l) in layouts_in(client) {
            let bottom = l
                .cards
                .iter()
                .map(Rect::bottom)
                .chain(l.texts.iter().map(|t| t.rect.bottom()))
                .fold(0.0, f32::max);
            assert!(
                bottom + l.scroll - l.scroll_max <= client.1 - PAD + 0.01,
                "{section:?} {lang:?}"
            );
            let Some(v) = l.viewport else {
                assert_eq!(l.scroll_max, 0.0, "{section:?}");
                continue;
            };
            scrolled += 1;
            assert_eq!(
                (v.x, v.y, v.w, v.h),
                (
                    SIDEBAR_W,
                    VIEW_TOP,
                    client.0 - SIDEBAR_W,
                    client.1 - VIEW_TOP
                )
            );
            assert!(l.scroll_max > 0.0);
            if l.scroll == l.scroll_max {
                assert!(
                    (bottom - (client.1 - PAD)).abs() < 0.01,
                    "{section:?} {lang:?}: {bottom}"
                );
            }
        }
        assert!(scrolled > 0, "some section still scrolls at 700");
    }

    #[test]
    fn a_taller_window_keeps_the_scroll_in_its_smaller_range() {
        let state = |scroll| State {
            scroll,
            ..states()[0].clone()
        };
        let at = |client: (f32, f32), scroll| {
            layout_in(Section::Features, &state(scroll), &Estimate, client)
        };
        let small = at((CLIENT_W, CLIENT_H), 100_000.0);
        let taller = at((CLIENT_W, 800.0), 100_000.0);
        assert!(small.scroll_max > taller.scroll_max && taller.scroll_max > 0.0);
        assert_eq!(small.scroll, small.scroll_max);
        assert_eq!(taller.scroll, taller.scroll_max);
        // The same distance from the end: 280 px more window, 280 less scroll.
        assert!((small.scroll_max - taller.scroll_max - 280.0).abs() < 0.01);
        assert_eq!(at((CLIENT_W, 5000.0), 100_000.0).scroll, 0.0);
    }

    #[test]
    fn the_scrollbar_sits_at_the_windows_right_edge() {
        for client in [(CLIENT_W, CLIENT_H), (1400.0, 520.0), (1000.0, 600.0)] {
            let s = State {
                scroll: 100.0,
                ..states()[0].clone()
            };
            let l = layout_in(Section::Appearance, &s, &Estimate, client);
            let bar = l.scrollbar().expect("Tampilan scrolls");
            assert_eq!(bar.right() + 5.0, client.0, "{client:?}");
            let v = l.viewport.expect("a viewport");
            assert!(bar.y >= v.y && bar.bottom() <= v.bottom());
        }
    }

    #[test]
    fn hits_stay_clipped_to_the_viewport_in_a_wide_window() {
        for (section, _, l) in layouts_in((1400.0, 600.0)) {
            let Some(v) = l.viewport else {
                continue;
            };
            for (hit, r) in l.hits() {
                if matches!(hit, Hit::Nav(_) | Hit::SearchField | Hit::SearchClear) {
                    continue;
                }
                assert!(inside(r, v), "{section:?}: {hit:?} {r:?} leaves {v:?}");
            }
        }
    }

    #[test]
    fn appearance_scrolls_and_clicks_follow() {
        let base = states()[0].clone();
        let window_hits = |l: &Layout| -> Vec<Hit> {
            l.hits()
                .into_iter()
                .map(|(h, _)| h)
                .filter(|h| matches!(h, Hit::WindowMode(_)))
                .collect()
        };
        let top = layout(Section::Appearance, &base, &Estimate);
        let view = top.viewport.expect("viewport");
        assert_eq!(top.scroll, 0.0);
        // At the top the Island card is in view and Jendela is far below:
        // nothing under the window takes a click.
        assert_eq!(window_hits(&top), []);
        let peeking: Vec<Hit> = top
            .hits()
            .into_iter()
            .map(|(h, _)| h)
            .filter(|h| matches!(h, Hit::Slider(_) | Hit::NotchReset | Hit::NotchFill(_)))
            .collect();
        // The Island card's sixth row (the clock toggle) now ends the visible
        // part: the seventh (the equalizer toggle) and the Notch card start
        // below the window.
        assert_eq!(peeking, []);
        assert!(top.hits().iter().any(|(h, _)| *h == Hit::IdleClock));
        assert!(!top.hits().iter().any(|(h, _)| *h == Hit::EqFollowAudio));
        for (_, r) in top.hits() {
            assert!(r.bottom() <= CLIENT_H + 0.01, "{r:?}");
        }
        // Scrolled to the end: Jendela's three modes, where they are drawn,
        // and the Island card's rows went up under the title: clipped.
        let end = State {
            scroll: 1e6,
            ..base.clone()
        };
        let l = layout(Section::Appearance, &end, &Estimate);
        assert_eq!(l.scroll, l.scroll_max);
        assert_eq!(window_hits(&l).len(), 3);
        let style_hits: Vec<Rect> = l
            .hits()
            .into_iter()
            .filter(|(h, _)| matches!(h, Hit::Style(_)))
            .map(|(_, r)| r)
            .collect();
        assert!(style_hits.iter().all(|r| r.y >= view.y));
        // The wheel: a notch is a row, kept in range.
        assert_eq!(scroll_by(0.0, -120, 100.0), ROW_H);
        assert_eq!(scroll_by(0.0, 120, 100.0), 0.0);
        assert_eq!(scroll_by(90.0, -240, 100.0), 100.0);
        assert!(l.scrollbar().is_some() && top.scrollbar().is_some());
        // The sections that fit have no scrollbar.
        for section in [Section::Integrations] {
            assert!(layout(section, &base, &Estimate).scrollbar().is_none());
        }
    }

    #[test]
    fn the_island_card_has_the_base_color_swatches_and_the_cards_are_titled() {
        for lang in [Lang::Id, Lang::En] {
            for surface in Surface::ALL.iter().copied() {
                let s = State {
                    lang,
                    surface,
                    cat_color: CatColor::Calico,
                    robot: true,
                    ..states()[0].clone()
                };
                let l = layout(Section::Appearance, &s, &Estimate);
                let (items, selected) = l
                    .controls
                    .iter()
                    .find_map(|c| match c {
                        Control::SurfaceSwatches {
                            items, selected, ..
                        } => Some((items.clone(), *selected)),
                        _ => None,
                    })
                    .expect("the base color swatches");
                // Ikuti kucing first, then the six fills.
                let order: Vec<Surface> = items.iter().map(|(v, _)| *v).collect();
                assert_eq!(
                    order,
                    [
                        Surface::Auto,
                        Surface::Espresso,
                        Surface::Graphite,
                        Surface::Sea,
                        Surface::Night,
                        Surface::Plum,
                        Surface::Terminal
                    ]
                );
                assert_eq!(selected, surface);
                // Each takes a click as its own choice; the chosen name is
                // the row's description (Auto says what it gives).
                for (v, r) in &items {
                    assert_eq!(
                        l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0),
                        Some(Hit::Surface(*v)),
                        "{v:?}"
                    );
                }
                let name = surface_label(lang, surface, Coat::Cat(CatColor::Calico), true);
                assert!(l.texts.iter().any(|t| t.text == name), "{name}");
                // Seven swatches plus the hit slop leave "Warna dasar" and its
                // description room to the left, at the 720x520 minimum.
                assert_eq!(items.len(), 7);
                let first = items.iter().map(|(_, r)| r.x).fold(f32::MAX, f32::min);
                let last = items.iter().map(|(_, r)| r.right()).fold(0.0, f32::max);
                let card = l.cards[1];
                assert!(last + SWATCH_SLOP <= card.right(), "{lang:?} {surface:?}");
                for want in [text(lang, Key::IslandSurface), name.as_str()] {
                    let t = l.texts.iter().find(|t| t.text == want).expect("text");
                    assert!(t.rect.w > 0.0, "{want}");
                    assert!(
                        t.rect.right() <= first - SWATCH_SLOP + 0.01,
                        "{lang:?} {want}: {} vs {}",
                        t.rect.right(),
                        first - SWATCH_SLOP
                    );
                }
                if surface == Surface::Auto {
                    assert_eq!(
                        name,
                        format!(
                            "{} · {}",
                            text(lang, Key::SurfaceAuto),
                            text(lang, Key::SurfaceSea)
                        )
                    );
                }
                // The old segmented picker and the old label are gone.
                assert!(
                    l.texts
                        .iter()
                        .all(|t| t.text != text(lang, Key::IslandSurfaceDesc))
                );
                // Three titled cards under the preview: Island, Notch, Jendela.
                for key in [Key::GroupIsland, Key::GroupNotch, Key::GroupWindow] {
                    assert!(
                        l.texts
                            .iter()
                            .any(|t| t.text == text(lang, key).to_uppercase()),
                        "{lang:?} {key:?}"
                    );
                }
                assert_eq!(l.cards.len(), 4, "preview + 3 cards");
            }
        }
        // Names and the cat colours' keys differ by language.
        assert_eq!(
            surface_label(Lang::Id, Surface::Sea, Coat::Cat(CatColor::Terracotta), true),
            "Laut"
        );
        assert_eq!(
            surface_label(Lang::En, Surface::Auto, Coat::Cat(CatColor::Black), false),
            "Match mascot · Espresso"
        );
    }

    #[test]
    fn umum_has_the_setup_row() {
        for lang in [Lang::Id, Lang::En] {
            let state = State {
                lang,
                ..states()[0].clone()
            };
            let l = layout(Section::General, &state, &Estimate);
            let hits = l.hits();
            let (_, setup) = hits
                .iter()
                .find(|(h, _)| *h == Hit::RunSetup)
                .expect("the setup button");
            let (_, autostart) = hits
                .iter()
                .find(|(h, _)| *h == Hit::Autostart)
                .expect("the autostart toggle");
            let dasar = l.cards[0];
            assert!(
                setup.x >= dasar.x
                    && setup.right() <= dasar.right()
                    && setup.y >= dasar.y
                    && setup.bottom() <= dasar.bottom(),
                "{lang:?}: {setup:?} in {dasar:?}"
            );
            assert!(setup.y >= autostart.bottom(), "{lang:?}: after autostart");
            assert!(
                l.texts.iter().any(|t| t.text == text(lang, Key::SetupRow)),
                "{lang:?}"
            );
        }
    }

    #[test]
    fn umum_has_basics_and_alerts() {
        for lang in [Lang::Id, Lang::En] {
            let base = State {
                lang,
                disk_warn_gb: 10,
                ram_warn_percent: 90,
                has_battery: true,
                ..states()[0].clone()
            };
            let l = layout(Section::General, &base, &Estimate);
            // "Dasar" and "Peringatan", each under its title.
            assert_eq!(l.cards.len(), 2);
            // Three rows, language, autostart and "Setup awal": the search
            // hotkey moved to Tombol pintas.
            assert_eq!(l.cards[0].h, 3.0 * ROW_H);
            assert_eq!(l.cards[1].h, 4.0 * ROW_H);
            for key in [Key::GroupBasics, Key::GroupAlerts] {
                assert!(
                    l.texts
                        .iter()
                        .any(|t| t.text == text(lang, key).to_uppercase()),
                    "{lang:?} {key:?}"
                );
            }
            // Nothing else moved in: Mode buka, stay-behind, lyrics, CLI,
            // devices and the Mole row live in Panel and Fitur now.
            let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
            assert!(!hits.iter().any(|h| matches!(
                h,
                Hit::OpenMode(_)
                    | Hit::StayBehind
                    | Hit::Lyrics
                    | Hit::CliStart(_)
                    | Hit::Shell(_)
                    | Hit::DeviceNotices
                    | Hit::MoleProtect
            )));
            // Dasar: language and autostart, in that order, and no hotkey.
            let order: Vec<Hit> = l
                .controls
                .iter()
                .filter_map(|c| match c {
                    Control::Segmented { items, .. } => items.first().map(|i| i.hit),
                    Control::Toggle { hit, .. } => Some(*hit),
                    _ => None,
                })
                .collect();
            assert_eq!(order, [Hit::Lang(Lang::Id), Hit::Autostart]);
            assert!(
                !hits
                    .iter()
                    .any(|h| matches!(h, Hit::HotkeyField(_) | Hit::HotkeyReset(_)))
            );
            // Peringatan: the three steppers (battery, disk, RAM) and the help button.
            let steppers: Vec<Hit> = l
                .controls
                .iter()
                .filter_map(|c| match c {
                    Control::Stepper { minus, plus, .. } => minus.1.or(plus.1),
                    _ => None,
                })
                .collect();
            assert_eq!(
                steppers,
                [Hit::Battery(-1), Hit::DiskWarn(-1), Hit::RamWarn(-1)]
            );
            assert!(hits.contains(&Hit::DndHelp));
            for key in [
                Key::Language,
                Key::Autostart,
                Key::BatteryAlert,
                Key::DiskAlert,
                Key::RamAlert,
                Key::PopupsHelp,
                Key::ShowHow,
            ] {
                let want = text(lang, key);
                let shown = l.texts.iter().any(|t| t.text == want)
                    || l.controls
                        .iter()
                        .any(|c| matches!(c, Control::Button(b) if b.label == want));
                assert!(shown, "{lang:?} {key:?}");
            }
        }
    }

    #[test]
    fn the_battery_stepper_is_off_on_a_pc_without_one() {
        for lang in [Lang::Id, Lang::En] {
            let battery_hits = |has_battery: bool, threshold: u8| -> Vec<Hit> {
                let s = State {
                    lang,
                    has_battery,
                    battery_threshold: threshold,
                    ..states()[0].clone()
                };
                layout(Section::General, &s, &Estimate)
                    .hits()
                    .into_iter()
                    .map(|(h, _)| h)
                    .filter(|h| matches!(h, Hit::Battery(_)))
                    .collect()
            };
            assert_eq!(battery_hits(true, 20), [Hit::Battery(-1), Hit::Battery(1)]);
            assert_eq!(battery_hits(true, 50), [Hit::Battery(-1)]);
            assert_eq!(battery_hits(false, 20), [], "no battery: no clicks");
            let s = State {
                lang,
                has_battery: false,
                ..states()[0].clone()
            };
            let l = layout(Section::General, &s, &Estimate);
            assert!(l.texts.iter().any(|t| t.text == text(lang, Key::NoBattery)));
        }
    }

    #[test]
    fn clipboard_scrolls_to_the_screenshot_card() {
        let shot_hits = |l: &Layout| -> Vec<Hit> {
            l.hits()
                .into_iter()
                .map(|(h, _)| h)
                .filter(|h| {
                    matches!(
                        h,
                        Hit::ShotPreview
                            | Hit::ShotIgnore(_)
                            | Hit::ShotSecs(_)
                            | Hit::ShotAutoCopy
                            | Hit::ShotAfterCapture(_)
                    )
                })
                .collect()
        };
        for lang in [Lang::Id, Lang::En] {
            let base = State {
                lang,
                shot: ScreenshotSettings::default(),
                ..states()[0].clone()
            };
            let top = layout(Section::Clipboard, &base, &Estimate);
            assert!(top.viewport.is_some() && top.scrollbar().is_some());
            assert_eq!(top.cards.len(), 2, "the screenshot has its own card");
            for (_, r) in top.hits() {
                assert!(r.bottom() <= CLIENT_H + 0.01, "{r:?}");
            }
            let end = State {
                scroll: 1e6,
                ..base.clone()
            };
            let l = layout(Section::Clipboard, &end, &Estimate);
            assert_eq!(l.scroll, l.scroll_max);
            assert!((l.cards[1].bottom() - (CLIENT_H - PAD)).abs() < 0.01);
            assert_eq!(
                shot_hits(&l),
                [
                    Hit::ShotAfterCapture(AfterCapture::Editor),
                    Hit::ShotAfterCapture(AfterCapture::Inline),
                    Hit::ShotAutoCopy,
                    Hit::ShotPreview,
                    Hit::ShotIgnore(ShotIgnore::Keep),
                    Hit::ShotIgnore(ShotIgnore::Delete),
                    Hit::ShotSecs(-1),
                    Hit::ShotSecs(1),
                ]
            );
            // The defaults: Simpan chosen, 8 s.
            let chosen = l.controls.iter().find_map(|c| match c {
                Control::Segmented {
                    group, selected, ..
                } if *group == Group::ShotIgnore => Some(*selected),
                _ => None,
            });
            assert_eq!(chosen, Some(0), "Simpan");
            let secs = l.controls.iter().find_map(|c| match c {
                Control::Stepper { minus, value, .. }
                    if matches!(minus.1, Some(Hit::ShotSecs(_))) =>
                {
                    Some(value.text.clone())
                }
                _ => None,
            });
            assert_eq!(secs, Some(crate::i18n::seconds_short(lang, 8)));
            for key in [
                Key::ShotAfterCaptureSetting,
                Key::ShotAfterCaptureDesc,
                Key::ShotAutoCopySetting,
                Key::ShotAutoCopyDesc,
                Key::ShotPreviewSetting,
                Key::ShotIgnoreSetting,
                Key::ShotIgnoreDesc,
                Key::ShotShowFor,
            ] {
                assert!(
                    l.texts.iter().any(|t| t.text == text(lang, key)),
                    "{lang:?} {key:?}"
                );
            }
            assert!(
                l.texts
                    .iter()
                    .any(|t| t.text == text(lang, Key::SecScreenshot).to_uppercase())
            );
            // The preview off: only its toggle takes clicks.
            let off = State {
                shot: ScreenshotSettings {
                    preview: false,
                    ..ScreenshotSettings::default()
                },
                ..end
            };
            let l = layout(Section::Clipboard, &off, &Estimate);
            // Auto-copy is not the preview's: it keeps its click.
            assert_eq!(
                shot_hits(&l),
                [
                    Hit::ShotAfterCapture(AfterCapture::Editor),
                    Hit::ShotAfterCapture(AfterCapture::Inline),
                    Hit::ShotAutoCopy,
                    Hit::ShotPreview
                ]
            );
            let auto = l.controls.iter().find_map(|c| match c {
                Control::Toggle {
                    hit, on, enabled, ..
                } if *hit == Hit::ShotAutoCopy => Some((*on, *enabled)),
                _ => None,
            });
            assert_eq!(auto, Some((true, true)), "on by default, never faded");
        }
    }

    #[test]
    fn the_after_capture_row_follows_the_tool_and_never_fades() {
        for lang in [Lang::Id, Lang::En] {
            for (value, selected) in [(AfterCapture::Editor, 0), (AfterCapture::Inline, 1)] {
                // The preview off too: the row is not the preview's.
                for preview in [true, false] {
                    let s = State {
                        lang,
                        scroll: 1e6,
                        shot: ScreenshotSettings {
                            after_capture: value,
                            preview,
                            ..ScreenshotSettings::default()
                        },
                        ..states()[0].clone()
                    };
                    let l = layout(Section::Clipboard, &s, &Estimate);
                    let row = l.controls.iter().find_map(|c| match c {
                        Control::Segmented {
                            group,
                            selected,
                            items,
                            ..
                        } if *group == Group::ShotAfterCapture => {
                            Some((*selected, items.iter().map(|i| i.hit).collect::<Vec<_>>()))
                        }
                        _ => None,
                    });
                    let (got, hits) = row.expect("the After capture row");
                    assert_eq!(got, selected, "{lang:?} {value:?}");
                    assert_eq!(
                        hits,
                        [
                            Hit::ShotAfterCapture(AfterCapture::Editor),
                            Hit::ShotAfterCapture(AfterCapture::Inline)
                        ]
                    );
                    // Its hits take clicks whatever the preview says.
                    let live: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
                    assert!(live.contains(&Hit::ShotAfterCapture(AfterCapture::Inline)));
                    // The row sits right under the tool's (one row apart).
                    let y_of = |group: Group| {
                        l.controls.iter().find_map(|c| match c {
                            Control::Segmented {
                                group: g, items, ..
                            } if *g == group => items.first().map(|i| i.rect.y),
                            _ => None,
                        })
                    };
                    if let (Some(tool), Some(after)) =
                        (y_of(Group::ShotTool), y_of(Group::ShotAfterCapture))
                    {
                        assert!((after - tool - ROW_H).abs() < 0.01, "{tool} {after}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_clipboard_cards_lost_their_hotkey_and_prtsc_rows() {
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                lang,
                scroll: 1e6,
                ..states()[0].clone()
            };
            let l = layout(Section::Clipboard, &s, &Estimate);
            // Riwayat: seven rows (the hotkey row is gone); Screenshot: tool,
            // after capture, auto-copy, preview, on-ignore, seconds (the
            // PrtSc row is gone).
            assert_eq!(l.cards.len(), 2);
            assert_eq!(l.cards[0].h, 7.0 * ROW_H);
            assert_eq!(l.cards[1].h, 6.0 * ROW_H);
            let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
            assert!(
                !hits
                    .iter()
                    .any(|h| matches!(h, Hit::HotkeyField(_) | Hit::HotkeyReset(_)))
            );
            let order: Vec<Hit> = l
                .controls
                .iter()
                .filter_map(|c| match c {
                    Control::Toggle { hit, .. } => Some(*hit),
                    Control::Stepper { minus, plus, .. } => minus.1.or(plus.1),
                    Control::Button(b) => Some(b.hit),
                    Control::Segmented { items, .. } => items.first().map(|i| i.hit),
                    _ => None,
                })
                .collect();
            // The rest keep their order: history rows, then the screenshot's.
            assert_eq!(
                order,
                [
                    Hit::ClipEnabled,
                    Hit::ClipItems(1),
                    Hit::ClipPersist,
                    Hit::ClipClearOnLock,
                    Hit::ClipNotice,
                    Hit::ClipFeedbackAll,
                    Hit::ClipClear,
                    Hit::ShotTool(ShotTool::Vale),
                    Hit::ShotAfterCapture(AfterCapture::Editor),
                    Hit::ShotAutoCopy,
                    Hit::ShotPreview,
                    Hit::ShotIgnore(ShotIgnore::Keep),
                    Hit::ShotSecs(1),
                ],
                "{lang:?}"
            );
            // Every row of both cards is one ROW_H apart (no row grew).
            assert!((l.cards[1].bottom() - (CLIENT_H - PAD)).abs() < 0.01);
        }
    }

    /// The Tombol pintas fields of a layout, in the order they are drawn.
    fn hotkey_fields(l: &Layout) -> Vec<(Hit, Rect, Vec<String>, bool)> {
        l.controls
            .iter()
            .filter_map(|c| match c {
                Control::HotkeyField {
                    hit,
                    rect,
                    caps,
                    recording,
                } => Some((*hit, *rect, caps.clone(), *recording)),
                _ => None,
            })
            .collect()
    }

    fn hotkey_base(lang: Lang) -> State<'static> {
        State {
            lang,
            hotkeys: Hotkeys::default(),
            hotkey_failed: [false; HotkeyId::ALL.len()],
            hotkey_recording: None,
            hotkey_error: None,
            scroll: 0.0,
            ..states()[0].clone()
        }
    }

    #[test]
    fn tombol_pintas_sits_after_clipboard_with_a_header_and_eight_rows() {
        assert_eq!(
            Section::ALL,
            [
                Section::General,
                Section::Appearance,
                Section::Cat,
                Section::Panel,
                Section::Widgets,
                Section::Clipboard,
                Section::Hotkeys,
                Section::Features,
                Section::Integrations,
                Section::About,
            ]
        );
        assert_eq!(Section::Hotkeys.icon(), Icon::Keyboard);
        for lang in [Lang::Id, Lang::En] {
            let s = hotkey_base(lang);
            let l = layout(Section::Hotkeys, &s, &Estimate);
            // Thirteen rows overflow the minimum size, so the section
            // scrolls (and fits in a taller window).
            assert!(l.viewport.is_some() && l.scroll_max > 0.0, "{lang:?}");
            let tall = layout_in(Section::Hotkeys, &s, &Estimate, (CLIENT_W, 880.0));
            assert!(tall.viewport.is_none() && tall.scroll_max == 0.0, "{lang:?}");
            // One card of the header and a row per hotkey, under its eyebrow.
            assert_eq!(l.cards.len(), 1);
            let card = l.cards[0];
            assert_eq!(card.h, HEADER_H + 13.0 * ROW_H);
            assert!(
                l.texts
                    .iter()
                    .any(|t| t.text == text(lang, Key::GroupHotkeys).to_uppercase()),
                "{lang:?}"
            );
            assert_eq!(l.title.as_ref().unwrap().text, text(lang, Key::SecHotkeys));
            // The hint on the left, "Kembalikan semua" on the right, in the
            // header.
            let header_bottom = card.y + HEADER_H;
            let hint = l
                .texts
                .iter()
                .find(|t| t.text == text(lang, Key::HotkeysHint))
                .expect("the hint");
            assert!(hint.rect.bottom() <= header_bottom && hint.rect.x < card.x + 40.0);
            let reset_all = l
                .controls
                .iter()
                .find_map(|c| match c {
                    Control::Button(b) if b.hit == Hit::HotkeysResetAll => Some(b),
                    _ => None,
                })
                .expect("Kembalikan semua");
            assert_eq!(reset_all.label, text(lang, Key::HotkeysResetAll));
            assert_eq!(reset_all.kind, ButtonKind::Secondary);
            assert!(reset_all.rect.bottom() <= header_bottom);
            assert!(reset_all.rect.x > hint.rect.x, "on the right");
            // All at their defaults: nothing to reset.
            assert!(!reset_all.enabled);
            let fields = hotkey_fields(&l);
            let ids: Vec<Hit> = fields.iter().map(|f| f.0).collect();
            assert_eq!(
                ids,
                HotkeyId::ALL.map(Hit::HotkeyField).to_vec(),
                "the rows are in ALL order"
            );
            for (i, (_, rect, caps, recording)) in fields.iter().enumerate() {
                let row_top = header_bottom + i as f32 * ROW_H;
                assert!(rect.y >= row_top && rect.bottom() <= row_top + ROW_H);
                assert!(!recording);
                assert!((HOTKEY_FIELD_MIN_W..=HOTKEY_FIELD_MAX_W).contains(&rect.w));
                let id = HotkeyId::ALL[i];
                assert_eq!(
                    *caps,
                    s.hotkeys.get(id).map(|h| h.caps()).unwrap_or_default()
                );
                // Its reset button sits to the right of the field, off at the default.
                let reset = l
                    .controls
                    .iter()
                    .find_map(|c| match c {
                        Control::IconButton {
                            hit,
                            rect: r,
                            icon,
                            enabled,
                            ..
                        } if *hit == Hit::HotkeyReset(id) => Some((*r, *icon, *enabled)),
                        _ => None,
                    })
                    .expect("a reset button");
                assert!(reset.0.x >= rect.right() && reset.1 == Icon::Reset);
                assert!(!reset.2);
                // The name and the description.
                let name = text(lang, hotkey_row_key(id));
                let desc = text(lang, hotkey_row_desc_key(id));
                for want in [name, desc] {
                    assert!(
                        l.texts.iter().any(|t| t.text == want
                            && t.rect.y >= row_top
                            && t.rect.bottom() <= row_top + ROW_H),
                        "{lang:?} {want}"
                    );
                }
            }
            // One divider on the top edge of every row, the first under the header.
            for i in 0..5 {
                let y = header_bottom + i as f32 * ROW_H;
                assert!(
                    l.dividers.iter().any(|d| (d.y + 0.5 - y).abs() < 0.01),
                    "{lang:?} row {i}"
                );
            }
        }
    }

    #[test]
    fn a_hotkey_field_shows_its_caps_none_or_the_prompt_and_its_row_follows_the_state() {
        for lang in [Lang::Id, Lang::En] {
            let mut s = hotkey_base(lang);
            s.hotkeys.set(
                HotkeyId::Clipboard,
                crate::hotkey::parse("Win+Alt+V").unwrap(),
            );
            let l = layout(Section::Hotkeys, &s, &Estimate);
            let f = hotkey_fields(&l);
            assert_eq!(f[0].2, ["Ctrl", "Alt", "Space"]);
            assert_eq!(f[1].2, ["Win", "Alt", "V"]);
            assert!(f[2].2.is_empty() && f[3].2.is_empty(), "off: no caps");
            assert_eq!(f[4].2, ["PrtSc"]);
            assert_eq!(f[5].2, ["Ctrl", "Alt", "L"], "the lyrics card");
            assert!(f[6].2.is_empty(), "the sticky note row has no combo by default");
            // A changed row can be reset; the others cannot.
            let enabled =
                |l: &Layout, id: HotkeyId| l.hits().iter().any(|(h, _)| *h == Hit::HotkeyReset(id));
            assert!(enabled(&l, HotkeyId::Clipboard));
            assert!(!enabled(&l, HotkeyId::Search));
            assert!(l.hits().iter().any(|(h, _)| *h == Hit::HotkeysResetAll));
            // Every field takes a click (in a window tall enough for all twelve rows).
            let tall = layout_in(Section::Hotkeys, &s, &Estimate, (CLIENT_W, 800.0));
            for id in HotkeyId::ALL {
                assert!(tall.hits().iter().any(|(h, _)| *h == Hit::HotkeyField(id)));
            }
            // Recording: the flag on that field only.
            let rec = State {
                hotkey_recording: Some(HotkeyId::Devices),
                ..s.clone()
            };
            let f = hotkey_fields(&layout(Section::Hotkeys, &rec, &Estimate));
            assert_eq!(
                f.iter().map(|x| x.3).collect::<Vec<_>>(),
                [false, false, true, false, false, false, false, false, false, false, false, false, false]
            );
            // The description: red for a refusal on that row, red for a taken
            // one that is set, otherwise secondary.
            let tone_of =
                |l: &Layout, want: &str| l.texts.iter().find(|t| t.text == want).map(|t| t.tone);
            let desc = |id| text(lang, hotkey_row_desc_key(id));
            assert_eq!(tone_of(&l, desc(HotkeyId::Arrange)), Some(Tone::Secondary));
            let err = State {
                hotkey_error: Some((HotkeyId::Arrange, RejectMsg::UsedBy(HotkeyId::Clipboard))),
                ..s.clone()
            };
            let l = layout(Section::Hotkeys, &err, &Estimate);
            let msg = reject_text(lang, RejectMsg::UsedBy(HotkeyId::Clipboard));
            assert_eq!(tone_of(&l, &msg), Some(Tone::Bad));
            assert!(msg.contains(text(lang, Key::HotkeyRowClipboard)), "{msg}");
            assert_eq!(tone_of(&l, desc(HotkeyId::Arrange)), None, "replaced");
            assert_eq!(tone_of(&l, desc(HotkeyId::Devices)), Some(Tone::Secondary));
            for (msg, key) in [
                (RejectMsg::Reserved, Key::HotkeyReserved),
                (RejectMsg::NeedsModifier, Key::HotkeyNeedsModifier),
            ] {
                let s = State {
                    hotkey_error: Some((HotkeyId::Search, msg)),
                    ..s.clone()
                };
                let l = layout(Section::Hotkeys, &s, &Estimate);
                assert_eq!(tone_of(&l, text(lang, key)), Some(Tone::Bad));
            }
            // A set row taken by another app is red; an off one never is.
            let taken = State {
                hotkey_failed: [true; HotkeyId::ALL.len()],
                ..s.clone()
            };
            let l = layout(Section::Hotkeys, &taken, &Estimate);
            let reds: Vec<&Text> = l.texts.iter().filter(|t| t.tone == Tone::Bad).collect();
            assert_eq!(
                reds.len(),
                9,
                "search, clipboard, screenshot, the lyrics card, the recorder, its mute, the \
                 screen recorder, its zoom and the captions are set"
            );
            assert!(reds.iter().all(|t| t.text == text(lang, Key::HotkeyTaken)));
        }
    }

    #[test]
    fn the_hotkey_fields_stay_between_the_widths_and_inside_the_card_for_every_combo() {
        let longest = crate::hotkey::parse("Win+Ctrl+Alt+Shift+NumMultiply").unwrap();
        let shortest = crate::hotkey::parse("F13").unwrap();
        for lang in [Lang::Id, Lang::En] {
            for value in [longest, shortest, None] {
                for recording in [None, Some(HotkeyId::Search)] {
                    let mut s = hotkey_base(lang);
                    s.hotkeys.set(HotkeyId::Search, value);
                    s.hotkey_recording = recording;
                    let l = layout(Section::Hotkeys, &s, &Estimate);
                    let f = &hotkey_fields(&l)[0];
                    assert!(
                        (HOTKEY_FIELD_MIN_W..=hotkey_max_w(l.cards[0].w)).contains(&f.1.w),
                        "{lang:?} {value:?}: {}",
                        f.1.w
                    );
                    assert!(inside(f.1, l.cards[0]));
                    // The label column keeps room: the description fits.
                    for t in &l.texts {
                        let w = Estimate.width(&t.text, t.font);
                        assert!(
                            w <= t.rect.w + 0.01,
                            "{lang:?} {:?} {w} > {}",
                            t.text,
                            t.rect.w
                        );
                    }
                }
            }
        }
        // Content decides the width between the limits: a short combo gets the
        // minimum, the longest the maximum (its caps do not all fit then). A
        // wide window allows 260; the minimum window less, so the row's text
        // keeps its room.
        let w_of = |v, client| {
            let mut s = hotkey_base(Lang::En);
            s.hotkeys.set(HotkeyId::Search, v);
            hotkey_fields(&layout_in(Section::Hotkeys, &s, &Estimate, client))[0]
                .1
                .w
        };
        assert_eq!(w_of(shortest, (CLIENT_W, CLIENT_H)), HOTKEY_FIELD_MIN_W);
        assert_eq!(w_of(longest, (1400.0, 900.0)), HOTKEY_FIELD_MAX_W);
        let at_minimum = w_of(longest, (CLIENT_W, CLIENT_H));
        assert!(at_minimum < HOTKEY_FIELD_MAX_W && at_minimum > HOTKEY_FIELD_MIN_W);
        assert_eq!(at_minimum, hotkey_max_w(CONTENT_W));
        let caps = longest.unwrap().caps();
        assert!(hotkey_caps_w(&Estimate, &caps) > HOTKEY_FIELD_MAX_W);
        let small = crate::hotkey::parse("Ctrl+Alt+V").unwrap().unwrap().caps();
        assert!(hotkey_caps_w(&Estimate, &small) <= HOTKEY_FIELD_MAX_W);
    }

    #[test]
    fn hotkey_hits_and_names() {
        assert_eq!(Section::from_name("hotkeys"), Some(Section::Hotkeys));
        assert_eq!(Section::from_name("Tombol-Pintas"), Some(Section::Hotkeys));
        assert_eq!(Section::from_name("tombolpintas"), Some(Section::Hotkeys));
        assert_eq!(Section::from_name("shortcut-keys"), Some(Section::Hotkeys));
        // "shortcuts" is not taken: the tiles are Pintasan.
        assert_eq!(Section::from_name("shortcuts"), None);
        for lang in [Lang::Id, Lang::En] {
            assert_eq!(
                reject_text(lang, RejectMsg::UsedBy(HotkeyId::Arrange)),
                crate::i18n::hotkey_used_by(lang, text(lang, Key::HotkeyRowArrange))
            );
        }
        assert_eq!(
            reject_text(Lang::Id, RejectMsg::UsedBy(HotkeyId::Devices)),
            "Sudah dipakai Buka Perangkat"
        );
        assert_eq!(
            reject_text(Lang::En, RejectMsg::UsedBy(HotkeyId::Devices)),
            "Already used by Open Devices"
        );
        assert_eq!(
            reject_text(Lang::Id, RejectMsg::Reserved),
            "Dipakai Windows"
        );
        assert_eq!(
            reject_text(Lang::En, RejectMsg::Reserved),
            "Reserved by Windows"
        );
        assert_eq!(
            reject_text(Lang::Id, RejectMsg::NeedsModifier),
            "Tambahkan Ctrl, Alt, atau Win"
        );
        assert_eq!(
            reject_text(Lang::En, RejectMsg::NeedsModifier),
            "Add Ctrl, Alt or Win"
        );
    }

    /// The Clipboard section's toggle for `hit`: (on, enabled), and its row's
    /// y so the order of the rows can be checked.
    fn clip_toggle(l: &Layout, hit: Hit) -> Option<(bool, bool, f32)> {
        l.controls.iter().find_map(|c| match c {
            Control::Toggle {
                hit: h,
                rect,
                on,
                enabled,
            } if *h == hit => Some((*on, *enabled, rect.y)),
            _ => None,
        })
    }

    #[test]
    fn the_copy_notice_row_sits_above_disalin_and_follows_the_history() {
        for lang in [Lang::Id, Lang::En] {
            let state = |clip: ClipboardSettings| State {
                lang,
                clip,
                ..states()[0].clone()
            };
            let defaults = ClipboardSettings::default();
            let l = layout(Section::Clipboard, &state(defaults), &Estimate);
            // Present, on by default, directly above the "Disalin" row.
            let (on, enabled, y) = clip_toggle(&l, Hit::ClipNotice).expect("the row");
            assert!(on && enabled, "{lang:?}");
            let (_, _, feedback_y) = clip_toggle(&l, Hit::ClipFeedbackAll).expect("Disalin row");
            assert!((feedback_y - y - ROW_H).abs() < 0.01, "{lang:?}");
            for key in [Key::ClipCopyNotice, Key::ClipCopyNoticeDesc] {
                assert!(
                    l.texts.iter().any(|t| t.text == text(lang, key)),
                    "{lang:?} {key:?}"
                );
            }
            // The preview says what "Disalin" would: that row fades, with a
            // desc that tells so, and takes no click.
            let (_, feedback_on, _) = clip_toggle(&l, Hit::ClipFeedbackAll).unwrap();
            assert!(!feedback_on, "{lang:?}");
            assert!(
                l.texts
                    .iter()
                    .any(|t| t.text == text(lang, Key::ClipFeedbackAllReplaced))
            );
            assert!(!l.hits().iter().any(|(h, _)| *h == Hit::ClipFeedbackAll));
            assert!(l.hits().iter().any(|(h, _)| *h == Hit::ClipNotice));
            // The preview off: "Disalin" is a choice again.
            let off = ClipboardSettings {
                copy_notice: false,
                ..defaults
            };
            let l = layout(Section::Clipboard, &state(off), &Estimate);
            let (on, enabled, _) = clip_toggle(&l, Hit::ClipNotice).unwrap();
            assert!(!on && enabled);
            assert!(clip_toggle(&l, Hit::ClipFeedbackAll).unwrap().1);
            assert!(
                l.texts
                    .iter()
                    .any(|t| t.text == text(lang, Key::ClipFeedbackAllDesc))
            );
            // The history off: the new row fades and takes no clicks too.
            let history_off = ClipboardSettings {
                enabled: false,
                ..defaults
            };
            let l = layout(Section::Clipboard, &state(history_off), &Estimate);
            let (on, enabled, _) = clip_toggle(&l, Hit::ClipNotice).unwrap();
            assert!(on && !enabled, "{lang:?}: faded, its value kept");
            assert!(!l.hits().iter().any(|(h, _)| *h == Hit::ClipNotice));
            // Only "Riwayat clipboard" itself still answers.
            assert!(l.hits().iter().any(|(h, _)| *h == Hit::ClipEnabled));
        }
    }

    #[test]
    fn shot_seconds_step_by_two_within_range() {
        assert_eq!(shot_secs_step(8, 1), 10);
        assert_eq!(shot_secs_step(8, -1), 6);
        assert_eq!(shot_secs_step(4, -1), 4);
        assert_eq!(shot_secs_step(30, 1), 30);
        // Off the grid: snapped onto it.
        assert_eq!(shot_secs_step(9, 1), 10);
        assert_eq!(shot_secs_step(9, -1), 6);
    }

    #[test]
    fn warning_steps_stay_on_their_grid() {
        assert_eq!(disk_warn_step(10, 1), 15);
        assert_eq!(disk_warn_step(10, -1), 5);
        assert_eq!(disk_warn_step(5, -1), 5);
        assert_eq!(disk_warn_step(100, 1), 100);
        // A hand-set value off the grid snaps onto it.
        assert_eq!(disk_warn_step(12, 1), 15);
        assert_eq!(disk_warn_step(12, -1), 10);
        assert_eq!(disk_warn_step(500, -1), 95);
        assert_eq!(ram_warn_step(90, 1), 91);
        assert_eq!(ram_warn_step(90, -1), 89);
        assert_eq!(ram_warn_step(98, 1), 98);
        assert_eq!(ram_warn_step(70, -1), 70);
        assert_eq!(ram_warn_step(40, 1), 71);
        assert_eq!(disk_warn_value(10), "10 GB");
    }

    #[test]
    fn robot_rows_follow_the_setting() {
        for lang in [Lang::Id, Lang::En] {
            let on = State {
                lang,
                robot: true,
                robot_motion: Motion::Saver,
                robot_sleep: 10,
                greeting: false,
                // The eyes need stay-behind off (see the Kucing test below).
                stay_behind: false,
                ..states()[0].clone()
            };
            let on = State {
                scroll: robot_card_scroll(&on),
                ..on
            };
            let l = layout(Section::Cat, &on, &Estimate);
            let (_, items, selected) = l.segmented(Group::Motion).expect("Animasi");
            assert_eq!(items[selected].hit, Hit::Motion(Motion::Saver));
            let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
            let want: Vec<&str> = [Key::MotionFull, Key::MotionSaver, Key::MotionOff]
                .iter()
                .map(|k| text(lang, *k))
                .collect();
            assert_eq!(labels, want);
            let value = l.controls.iter().find_map(|c| match c {
                Control::Stepper { minus, value, .. } if minus.1 == Some(Hit::RobotSleep(-1)) => {
                    Some(value.text.clone())
                }
                _ => None,
            });
            assert_eq!(value.as_deref(), Some(sleep_value(lang, 10).as_str()));
            // A wrapped description is its lines in order, joined by spaces.
            let shown = l
                .texts
                .iter()
                .map(|t| t.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            for key in [
                Key::RobotInNotch,
                Key::RobotInNotchDesc,
                Key::RobotMotion,
                Key::RobotMotionDesc,
                Key::RobotSleep,
                Key::RobotSleepDesc,
                Key::CatGreeting,
                Key::MorningGreetingDesc,
            ] {
                assert!(shown.contains(text(lang, key)), "{key:?}");
            }
            // Off: only the main toggle still takes clicks.
            let off = State {
                robot: false,
                ..on.clone()
            };
            let hit_list =
                |l: &Layout| -> Vec<Hit> { l.hits().into_iter().map(|(h, _)| h).collect() };
            let l = layout(Section::Cat, &off, &Estimate);
            let hits = hit_list(&l);
            assert!(hits.contains(&Hit::Robot));
            // The cat's own rows fade and take no clicks: the coat, the
            // backdrop's "Ubah" and the accessories...
            assert!(!hits.iter().any(|h| matches!(
                h,
                Hit::CatColor(_) | Hit::CatAccessory(_) | Hit::CatBackdrop
            )));
            // ...and Gerak's and Sapaan's, scrolled into view. "Mengecil jadi
            // mata" does not need the cat (the eyes show without it).
            let end = State {
                scroll: 1e6,
                ..off.clone()
            };
            let l = layout(Section::Cat, &end, &Estimate);
            let hits = hit_list(&l);
            assert!(!hits.iter().any(|h| matches!(
                h,
                Hit::Motion(_)
                    | Hit::RobotSleep(_)
                    | Hit::Greeting
                    | Hit::SleepReminder
                    | Hit::CatFollow
                    | Hit::CatDance
            )));
            assert!(hits.contains(&Hit::NotchPeek));
            // With it on they all take clicks (Gerak's row one row above the
            // end, the rest scrolled to the end).
            let l = layout(Section::Cat, &on, &Estimate);
            let l = layout(
                Section::Cat,
                &State {
                    scroll: l.scroll_max - ROW_H,
                    ..on.clone()
                },
                &Estimate,
            );
            assert!(hit_list(&l).contains(&Hit::Motion(Motion::Full)));
            let l = layout(
                Section::Cat,
                &State {
                    scroll: 1e6,
                    ..on.clone()
                },
                &Estimate,
            );
            let hits = hit_list(&l);
            for hit in [
                Hit::Greeting,
                Hit::SleepReminder,
                Hit::CatFollow,
                Hit::CatDance,
            ] {
                assert!(hits.contains(&hit), "{hit:?}");
            }
            // Mati: no sleep timer, so no sleep setting.
            let still = State {
                robot_motion: Motion::Off,
                scroll: 1e6,
                ..on.clone()
            };
            let l = layout(Section::Cat, &still, &Estimate);
            assert!(
                !l.hits()
                    .iter()
                    .any(|(h, _)| matches!(h, Hit::RobotSleep(_)))
            );
        }
        assert_eq!(sleep_value(Lang::Id, 10), "10 mnt");
        assert_eq!(sleep_value(Lang::En, 10), "10 min");
    }

    /// "Animasi maskot otomatis": five segments in the order frequent, rare,
    /// greeting only, off (not the enum's own order), under their
    /// description, and dimmed with the mascot off.
    #[test]
    fn mascot_play_row_has_its_own_order() {
        use crate::theme::MascotPlay as P;
        assert_eq!(
            MASCOT_PLAY_ORDER,
            [P::Sering, P::Sesekali, P::Jarang, P::Sapaan, P::Mati]
        );
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                lang,
                robot: true,
                mascot_play: P::Jarang,
                mascot: Mascot::Falk,
                scroll: 1e6,
                ..states()[0].clone()
            };
            let l = layout(Section::Cat, &s, &Estimate);
            let (track, items, selected) = l.segmented(Group::MascotPlay).expect("the row");
            let hits: Vec<Hit> = items.iter().map(|i| i.hit).collect();
            let want: Vec<Hit> = MASCOT_PLAY_ORDER
                .iter()
                .map(|v| Hit::MascotPlay(*v))
                .collect();
            assert_eq!(hits, want);
            assert_eq!(items[selected].hit, Hit::MascotPlay(P::Jarang));
            let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
            let keys = [
                Key::PlayOften,
                Key::PlaySometimes,
                Key::PlayRarely,
                Key::PlayGreeting,
                Key::PlayOff,
            ];
            assert_eq!(labels, keys.map(|k| text(lang, k)));
            if lang == Lang::Id {
                assert_eq!(
                    labels,
                    ["Sering", "Sesekali", "Jarang", "Hanya sapaan", "Mati"]
                );
            }
            let label = l
                .texts
                .iter()
                .position(|t| t.text == text(lang, Key::MascotPlayLabel))
                .expect("label");
            let top = l.texts[label].rect.y;
            let lines: Vec<_> = l.texts[label + 1..]
                .iter()
                .filter(|t| t.rect.y > top && t.rect.y < track.y)
                .collect();
            let desc = lines
                .iter()
                .map(|t| t.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            assert_eq!(desc, text(lang, Key::MascotPlayDesc));
            for t in &lines {
                assert!(t.rect.bottom() <= track.y, "{:?}", t.text);
            }
            // A block under the text, inside the card.
            assert_eq!(track.h, CONTROL_H);
            assert!(
                l.cards
                    .iter()
                    .any(|c| c.y <= track.y && track.bottom() <= c.bottom())
            );
            let off = State {
                robot: false,
                ..s.clone()
            };
            let l = layout(Section::Cat, &off, &Estimate);
            assert!(
                !l.hits()
                    .iter()
                    .any(|(h, _)| matches!(h, Hit::MascotPlay(_)))
            );
        }
    }

    /// The "Otomatis" row in `l`: its description, line by line joined, and
    /// whether its segments take clicks.
    fn mascot_play_row(l: &Layout, lang: Lang) -> (String, bool) {
        let (track, _, _) = l.segmented(Group::MascotPlay).expect("the row");
        let label = l
            .texts
            .iter()
            .position(|t| t.text == text(lang, Key::MascotPlayLabel))
            .expect("label");
        let top = l.texts[label].rect.y;
        let desc = l.texts[label + 1..]
            .iter()
            .filter(|t| t.rect.y > top && t.rect.y < track.y)
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let enabled = l.controls.iter().any(|c| {
            matches!(c, Control::Segmented { group: Group::MascotPlay, enabled: true, .. })
        });
        (desc, enabled)
    }

    /// A mascot with no ready story gets the row dimmed and an honest line
    /// instead of the promise; one with a ready story gets both. Every
    /// mascot has one now, so the card is laid out for a mascot without.
    #[test]
    fn mascot_play_row_is_dimmed_for_a_mascot_with_no_ready_story() {
        for lang in [Lang::Id, Lang::En] {
            for ready in [false, true] {
                let s = State { lang, robot: true, ..states()[0].clone() };
                let mut b = Builder {
                    m: &Estimate,
                    lang,
                    l: Layout::default(),
                    y: FIRST_CARD_Y,
                    g: Geom::new((CLIENT_W, CLIENT_H)),
                    card_title: None,
                    next_title: None,
                };
                mascot_play_card_for(&mut b, &s, ready);
                let (desc, enabled) = mascot_play_row(&b.l, lang);
                assert_eq!(enabled, ready, "{lang:?} ready={ready}");
                let key = if ready { Key::MascotPlayDesc } else { Key::MascotPlayComing };
                assert_eq!(desc, text(lang, key), "{lang:?} ready={ready}");
            }
        }
        assert_eq!(text(Lang::Id, Key::MascotPlayComing), "Animasi untuk maskot ini menyusul.");
        assert_eq!(text(Lang::En, Key::MascotPlayComing), "Animations for this mascot are coming.");
    }

    /// Every mascot has a ready story, so the page offers each the whole row,
    /// the clock off too.
    #[test]
    fn mascot_play_row_is_offered_to_every_mascot() {
        use crate::theme::MascotPlay as P;
        for lang in [Lang::Id, Lang::En] {
            for mascot in [Mascot::Cat, Mascot::Octopus, Mascot::Falk, Mascot::Corgi] {
                let s = State {
                    lang,
                    robot: true,
                    mascot,
                    idle_clock: false,
                    mascot_play: P::Sesekali,
                    scroll: 1e6,
                    ..states()[0].clone()
                };
                assert!(crate::ui::play::trigger::has_ready(mascot, true, MascotLook::Datar), "{mascot:?}");
                let (desc, enabled) = mascot_play_row(&layout(Section::Cat, &s, &Estimate), lang);
                assert!(enabled, "{lang:?} {mascot:?}");
                assert_eq!(desc, text(lang, Key::MascotPlayDesc), "{lang:?} {mascot:?}");
            }
        }
    }

    /// The "Otomatis" card alone, as `mascot_play_card_for` lays it out at
    /// the minimum window size.
    fn mascot_play_card_alone(s: &State, ready: bool) -> Layout {
        let mut b = Builder {
            m: &Estimate,
            lang: s.lang,
            l: Layout::default(),
            y: FIRST_CARD_Y,
            g: Geom::new((CLIENT_W, CLIENT_H)),
            card_title: None,
            next_title: None,
        };
        mascot_play_card_for(&mut b, s, ready);
        b.l
    }

    /// "Tiap jam": six segments, Mati then 1, 2, 3, 4 and 6 hours, the
    /// state's step selected.
    #[test]
    fn mascot_hours_row_has_its_own_order() {
        use crate::theme::MascotPlay as P;
        assert_eq!(MASCOT_HOURS_ORDER, crate::ui::play::trigger::HOUR_STEPS);
        for lang in [Lang::Id, Lang::En] {
            for step in MASCOT_HOURS_ORDER {
                let s = State {
                    lang,
                    robot: true,
                    mascot_play: P::Sesekali,
                    mascot_hours: step,
                    mascot: Mascot::Falk,
                    scroll: 1e6,
                    ..states()[0].clone()
                };
                let l = layout(Section::Cat, &s, &Estimate);
                let (_, items, selected) = l.segmented(Group::MascotHours).expect("the row");
                let hits: Vec<Hit> = items.iter().map(|i| i.hit).collect();
                assert_eq!(hits, MASCOT_HOURS_ORDER.map(Hit::MascotHours));
                assert_eq!(items[selected].hit, Hit::MascotHours(step), "{lang:?} {step}");
                let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
                let want = MASCOT_HOURS_ORDER.map(|v| crate::i18n::hours_label(lang, v));
                assert_eq!(labels, want);
            }
        }
    }

    /// The hours row takes clicks only while the first row does and the
    /// preset is not Mati.
    #[test]
    fn mascot_hours_row_is_dimmed_with_preset_mati_a_mascot_with_no_story_or_the_mascot_off() {
        for lang in [Lang::Id, Lang::En] {
            for preset in MASCOT_PLAY_ORDER {
                for ready in [false, true] {
                    for robot in [false, true] {
                        let s = State {
                            lang,
                            robot,
                            mascot_play: preset,
                            ..states()[0].clone()
                        };
                        let l = mascot_play_card_alone(&s, ready);
                        let want = robot && ready && preset != MascotPlay::Mati;
                        let found = l.controls.iter().any(|c| {
                            matches!(
                                c,
                                Control::Segmented { group: Group::MascotHours, enabled, .. }
                                    if *enabled == want
                            )
                        });
                        assert!(found, "{lang:?} {preset:?} ready={ready} robot={robot}");
                    }
                }
            }
        }
    }

    /// The texts of the explanation: each preset's line and the rule.
    fn play_info_texts(lang: Lang) -> Vec<String> {
        let mut all: Vec<String> = MASCOT_PLAY_ORDER
            .iter()
            .map(|p| crate::i18n::mascot_play_info(lang, *p))
            .collect();
        all.push(text(lang, Key::MascotPlayRule).to_owned());
        all
    }

    /// Closed (the default) the card has the info button at the first row's
    /// right edge and none of the explanation; open it is taller and the
    /// button says so.
    #[test]
    fn the_play_info_is_closed_by_default_and_opens_under_the_segments() {
        assert!(!states().iter().any(|s| s.play_info_open));
        for lang in [Lang::Id, Lang::En] {
            let closed = State {
                lang,
                robot: true,
                ..states()[0].clone()
            };
            let open = State {
                play_info_open: true,
                ..closed.clone()
            };
            let (lc, lo) = (
                mascot_play_card_alone(&closed, true),
                mascot_play_card_alone(&open, true),
            );
            let info = play_info_texts(lang);
            // Each explanation's first line would start it.
            for line in &info {
                let first = |l: &Layout| l.texts.iter().any(|t| !t.text.is_empty() && line.starts_with(t.text.as_str()));
                assert!(!first(&lc), "{lang:?} closed: {line}");
                assert!(first(&lo), "{lang:?} open: {line}");
            }
            assert!(lc.cards[0].h < lo.cards[0].h, "{lang:?}");
            // The hours row stays: its segments and its sentence.
            assert!(lc.segmented(Group::MascotHours).is_some());
            assert!(lc.texts.iter().any(|t| t.text == crate::i18n::hours_line(lang, closed.mascot_hours)));
            for (l, was_open) in [(&lc, false), (&lo, true)] {
                let button = l
                    .controls
                    .iter()
                    .find_map(|c| match c {
                        Control::IconButton { hit: Hit::MascotPlayInfo(o), rect, icon, .. } => {
                            Some((*o, *rect, *icon))
                        }
                        _ => None,
                    })
                    .expect("the info button");
                assert_eq!(button.0, was_open, "{lang:?}");
                assert_eq!(button.2, Icon::Info);
                let label = l
                    .texts
                    .iter()
                    .find(|t| t.text == text(lang, Key::MascotPlayLabel))
                    .expect("label");
                let (_, r, _) = button;
                // At the row's right edge, past the label's text, on its line.
                assert!(r.x >= label.rect.right(), "{lang:?}");
                assert_eq!(r.right(), l.cards[0].right() - INSET, "{lang:?}");
                assert!(r.y <= label.rect.y + label.rect.h / 2.0 && label.rect.y + label.rect.h / 2.0 <= r.bottom());
                assert!(r.right() <= l.cards[0].right() && r.y >= l.cards[0].y);
            }
        }
    }

    /// Open, both segmented rows, the preset list, the rule and the hours
    /// line stay inside the card in both languages at the minimum width; the
    /// list names every preset, the active one brighter.
    #[test]
    fn the_play_card_stays_inside_the_card_in_both_languages() {
        for lang in [Lang::Id, Lang::En] {
            for preset in MASCOT_PLAY_ORDER {
                for step in MASCOT_HOURS_ORDER {
                    let s = State {
                        lang,
                        robot: true,
                        mascot_play: preset,
                        mascot_hours: step,
                        play_info_open: true,
                        ..states()[0].clone()
                    };
                    let l = mascot_play_card_alone(&s, true);
                    assert_eq!(l.cards.len(), 1);
                    let card = l.cards[0];
                    let what = format!("{lang:?} {preset:?} {step}");
                    for group in [Group::MascotPlay, Group::MascotHours] {
                        let (track, items, _) = l.segmented(group).expect("the row");
                        assert!(track.right() <= card.right(), "{what} {group:?}");
                        assert!(track.bottom() <= card.bottom(), "{what} {group:?}");
                        for i in items {
                            assert!(i.rect.right() <= card.right(), "{what} {:?}", i.label);
                        }
                    }
                    for t in &l.texts {
                        let end = t.rect.x + Estimate.width(&t.text, t.font);
                        assert!(end <= card.right(), "{what} {:?}", t.text);
                        assert!(t.rect.right() <= card.right(), "{what} {:?}", t.text);
                        assert!(t.rect.bottom() <= card.bottom(), "{what} {:?}", t.text);
                    }
                    // The list under the first row: each preset's lines in
                    // order, the active one in the primary tone.
                    let (first, _, _) = l.segmented(Group::MascotPlay).unwrap();
                    let (hours, _, _) = l.segmented(Group::MascotHours).unwrap();
                    let mut under = l
                        .texts
                        .iter()
                        .filter(|t| t.rect.y > first.bottom() && t.rect.y < hours.y);
                    let mut read = |want: &str, tone: Tone| {
                        let mut got = String::new();
                        while got.len() < want.len() {
                            let t = under.next().unwrap_or_else(|| panic!("{what}: {want}"));
                            assert_eq!(t.tone, tone, "{what} {:?}", t.text);
                            if !got.is_empty() {
                                got.push(' ');
                            }
                            got.push_str(&t.text);
                        }
                        assert_eq!(got, want, "{what}");
                    };
                    for p in MASCOT_PLAY_ORDER {
                        let tone = if p == preset { Tone::Primary } else { Tone::Secondary };
                        read(&crate::i18n::mascot_play_info(lang, p), tone);
                    }
                    read(text(lang, Key::MascotPlayRule), Tone::Secondary);
                    let next = under.next().expect("the hours row's label");
                    assert_eq!(next.text, text(lang, Key::MascotHours), "{what}");
                    // The live line under the hours row: primary while the row
                    // is on, secondary once it is dimmed (preset Mati).
                    let live_tone = if preset == MascotPlay::Mati { Tone::Secondary } else { Tone::Primary };
                    let live: Vec<&Text> = l.texts.iter().filter(|t| t.rect.y > hours.bottom()).collect();
                    let line = live.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ");
                    assert_eq!(line, crate::i18n::hours_line(lang, step), "{what}");
                    assert!(live.iter().all(|t| t.tone == live_tone), "{what}");
                }
            }
        }
    }

    /// The design's full "Hemat: tanpa kedip dan gerak, ekspresi tetap"
    /// wraps beside the segments; its row grows by the extra line and the
    /// rows under it follow, clear of the segmented control.
    #[test]
    fn motion_description_wraps_beside_the_segments() {
        assert_eq!(
            text(Lang::Id, Key::RobotMotionDesc),
            "Hemat: tanpa kedip dan gerak, ekspresi tetap"
        );
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                lang,
                robot: true,
                scroll: 1e6,
                ..states()[0].clone()
            };
            let l = layout(Section::Cat, &s, &Estimate);
            let label = l
                .texts
                .iter()
                .position(|t| t.text == text(lang, Key::RobotMotion))
                .expect("Animasi label");
            let sleep = l
                .texts
                .iter()
                .position(|t| t.text == text(lang, Key::RobotSleep))
                .expect("sleep label");
            let lines = &l.texts[label + 1..sleep];
            assert_eq!(
                lines
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
                text(lang, Key::RobotMotionDesc)
            );
            let (track, _, _) = l.segmented(Group::Motion).expect("segments");
            for t in lines {
                assert!(t.rect.right() + 2.0 * GAP <= track.x + 0.01, "{:?}", t.text);
            }
            // The sleep row starts below the last line, with the usual gap.
            let last = lines.last().expect("a line");
            let sleep_label = &l.texts[sleep];
            assert!(sleep_label.rect.y - last.rect.bottom() >= 15.0 - 0.01);
            assert_eq!(
                last.rect.y - lines[0].rect.y,
                (lines.len() - 1) as f32 * DESC_LINE_H
            );
        }
        let b = Builder {
            m: &Estimate,
            lang: Lang::Id,
            l: Layout::default(),
            y: 0.0,
            g: Geom::new((CLIENT_W, CLIENT_H)),
            card_title: None,
            next_title: None,
        };
        assert_eq!(b.wrap("a b", Font::Desc, 1.0), ["a", "b"]);
        assert_eq!(b.wrap("a b", Font::Desc, 100.0), ["a b"]);
        assert_eq!(b.wrap("", Font::Desc, 100.0), [""]);
        assert_eq!(wrapped_row_h(1), ROW_H);
        assert_eq!(wrapped_row_h(2), ROW_H + DESC_LINE_H);
    }

    #[test]
    fn hits_follow_state() {
        let s = &states()[0];
        let l = layout(Section::Appearance, s, &Estimate);
        let (_, items, selected) = l.segmented(Group::Style).unwrap();
        assert_eq!(items[selected].hit, Hit::Style(Style::Notch));
        let r = items[0].rect;
        assert_eq!(
            l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0),
            Some(Hit::Style(Style::Pill))
        );
        // Nav rows switch sections.
        let nav = &l.nav[Section::Integrations.index()];
        assert_eq!(
            l.hit(nav.pill.x + 4.0, nav.pill.y + 4.0),
            Some(Hit::Nav(Section::Integrations))
        );
        // Locked steppers take no clicks; at the end of a range one side is off.
        let locked = State {
            pomodoro_locked: true,
            ..s.clone()
        };
        let l = layout(Section::Features, &locked, &Estimate);
        assert!(!l.hits().iter().any(|(h, _)| matches!(h, Hit::Pomo(..))));
        assert!(l.note_glyph.is_some());
        let free = State {
            pomodoro_locked: false,
            ..s.clone()
        };
        let l = layout(Section::Features, &free, &Estimate);
        let pomo: Vec<Hit> = l
            .hits()
            .into_iter()
            .map(|(h, _)| h)
            .filter(|h| matches!(h, Hit::Pomo(..)))
            .collect();
        // Every value is at its maximum: only the minus buttons work.
        assert_eq!(pomo.len(), 4);
        assert!(pomo.iter().all(|h| matches!(h, Hit::Pomo(_, -1))));
    }

    #[test]
    fn google_buttons_follow_the_status() {
        let base = states()[0].clone();
        let enabled = |g: GoogleState| -> Vec<Hit> {
            let s = State {
                google: g,
                ..base.clone()
            };
            let l = layout(Section::Integrations, &s, &Estimate);
            l.hits()
                .into_iter()
                .map(|(h, _)| h)
                .filter(|h| {
                    matches!(
                        h,
                        Hit::GoogleSave | Hit::GoogleConnect | Hit::GoogleDisconnect
                    )
                })
                .collect()
        };
        let g = |status, dirty, has_id| GoogleState {
            status,
            dirty,
            has_id,
            confirm: false,
            built_in: false,
            advanced: false,
        };
        assert!(enabled(g(CalStatus::NotConfigured, false, false)).is_empty());
        assert_eq!(
            enabled(g(CalStatus::NotConfigured, true, true)),
            [Hit::GoogleSave, Hit::GoogleConnect]
        );
        assert_eq!(
            enabled(g(CalStatus::NeedsLogin, false, true)),
            [Hit::GoogleConnect]
        );
        // Connected: nothing to connect, only to forget.
        assert_eq!(
            enabled(g(CalStatus::Ok, false, true)),
            [Hit::GoogleDisconnect]
        );
        // A refused login can be redone or forgotten.
        assert_eq!(
            enabled(g(CalStatus::Reconnect, false, true)),
            [Hit::GoogleConnect, Hit::GoogleDisconnect]
        );
        assert_eq!(
            enabled(g(CalStatus::Offline, false, true)),
            [Hit::GoogleConnect, Hit::GoogleDisconnect]
        );
    }

    #[test]
    fn built_in_client_offers_one_click_sign_in() {
        let base = states()[0].clone();
        let at = |google: GoogleState| {
            let s = State {
                google,
                ..base.clone()
            };
            layout(Section::Integrations, &s, &Estimate)
        };
        let button = |l: &Layout, hit: Hit| {
            l.controls.iter().find_map(|c| match c {
                Control::Button(b) if b.hit == hit => Some(b.clone()),
                _ => None,
            })
        };
        let g = GoogleState {
            status: CalStatus::NeedsLogin,
            dirty: false,
            has_id: false,
            confirm: false,
            built_in: true,
            advanced: false,
        };
        // One click: no fields, "Masuk dengan Google" as the main button.
        let simple = at(g);
        assert!(simple.fields.iter().all(|(f, _)| *f == Field::Search));
        let sign_in = button(&simple, Hit::GoogleConnect).expect("sign-in button");
        assert_eq!(
            (sign_in.label.as_str(), sign_in.kind, sign_in.enabled),
            ("Masuk dengan Google", ButtonKind::Primary, true)
        );
        assert!(button(&simple, Hit::GoogleSave).is_none());
        // Connected: nothing to sign in to, only to forget.
        let ok = at(GoogleState {
            status: CalStatus::Ok,
            ..g
        });
        assert!(!button(&ok, Hit::GoogleConnect).unwrap().enabled);
        assert!(button(&ok, Hit::GoogleDisconnect).unwrap().enabled);
        // "Lanjutan" opens the own-client fields, as without a built-in client.
        // It opens in place, so a chevron, not the "open" glyph of a link.
        let link = button(&simple, Hit::GoogleAdvanced).expect("advanced link");
        assert_eq!(link.kind, ButtonKind::Disclosure(false));
        let open = at(GoogleState {
            advanced: true,
            ..g
        });
        assert_eq!(open.fields.len(), 3); // two fields and the sidebar search
        assert!(button(&open, Hit::GoogleSave).is_some());
        assert_eq!(
            button(&open, Hit::GoogleAdvanced).map(|b| b.kind),
            Some(ButtonKind::Disclosure(true)),
            "closes again"
        );
        // Without a built-in client: the fields, and no "Lanjutan".
        let plain = at(GoogleState {
            built_in: false,
            ..g
        });
        assert_eq!(plain.fields.len(), 3);
        assert!(button(&plain, Hit::GoogleAdvanced).is_none());
        // An own Client ID wins over Vale's: while one is filled in, its
        // fields and "Hubungkan" show, never "Masuk dengan Google".
        let own = at(GoogleState { has_id: true, ..g });
        assert_eq!(own.fields.len(), 3);
        assert_eq!(button(&own, Hit::GoogleConnect).unwrap().label, "Hubungkan");
    }

    #[test]
    fn clearing_the_clipboard_history_asks_once_more() {
        let base = states()[0].clone();
        let clear = |clip_confirm: bool| {
            let s = State {
                clip_confirm,
                ..base.clone()
            };
            let l = layout(Section::Clipboard, &s, &Estimate);
            l.controls
                .iter()
                .find_map(|c| match c {
                    Control::Button(b) if b.hit == Hit::ClipClear => {
                        Some((b.label.clone(), b.kind))
                    }
                    _ => None,
                })
                .expect("clear button")
        };
        assert_eq!(clear(false).1, ButtonKind::Secondary);
        // The first click arms it, as "Putuskan" does: "Yakin?" in red.
        assert_eq!(clear(true), ("Yakin?".to_string(), ButtonKind::Confirm));
    }

    #[test]
    fn hook_buttons_follow_what_is_installed() {
        let base = states()[0].clone();
        // Buttons in drawing order (left to right) with whether they take clicks.
        let buttons = |hooks: Option<HookState>| -> Vec<(Hit, bool)> {
            let s = State {
                hooks,
                ..base.clone()
            };
            let l = layout(Section::Integrations, &s, &Estimate);
            let mut out: Vec<(f32, Hit, bool)> = l
                .controls
                .iter()
                .filter_map(|c| match c {
                    Control::Button(b) if matches!(b.hit, Hit::HooksInstall | Hit::HooksRemove) => {
                        Some((b.rect.x, b.hit, b.enabled))
                    }
                    _ => None,
                })
                .collect();
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
            out.into_iter().map(|(_, h, e)| (h, e)).collect()
        };
        let state = |complete, any| Some(HookState { complete, any });
        assert_eq!(
            buttons(state(true, true)),
            [(Hit::HooksInstall, false), (Hit::HooksRemove, true)]
        );
        assert_eq!(
            buttons(state(false, true)),
            [(Hit::HooksInstall, true), (Hit::HooksRemove, true)],
            "a partial install can be completed or removed"
        );
        assert_eq!(
            buttons(state(false, false)),
            [(Hit::HooksInstall, true), (Hit::HooksRemove, false)]
        );
        // Unreadable settings: both stay clickable, so a click says why.
        assert_eq!(
            buttons(None),
            [(Hit::HooksInstall, true), (Hit::HooksRemove, true)]
        );
    }

    /// The scroll that brings the Kucing card (the cat's own rows) to the top
    /// of the viewport.
    fn robot_card_scroll(s: &State) -> f32 {
        let top = State {
            scroll: 0.0,
            ..s.clone()
        };
        let l = layout(Section::Cat, &top, &Estimate);
        let view = l.viewport.expect("viewport");
        let toggle = l
            .controls
            .iter()
            .find_map(|c| match c {
                Control::Toggle {
                    hit: Hit::Robot,
                    rect,
                    ..
                } => Some(*rect),
                _ => None,
            })
            .expect("robot toggle");
        let card_top = toggle.y + toggle.h / 2.0 - ROW_H / 2.0;
        card_top - view.y
    }

    /// Every button and handle of a layout: its hit, its label (empty for an
    /// icon) and whether it takes clicks, in drawing order.
    fn buttons_of(l: &Layout) -> Vec<(Hit, String, bool)> {
        l.controls
            .iter()
            .filter_map(|c| match c {
                Control::Button(b) => Some((b.hit, b.label.clone(), b.enabled)),
                Control::IconButton { hit, enabled, .. } => Some((*hit, String::new(), *enabled)),
                _ => None,
            })
            .collect()
    }

    fn button(all: &[(Hit, String, bool)], hit: Hit) -> &(Hit, String, bool) {
        all.iter()
            .find(|b| b.0 == hit)
            .unwrap_or_else(|| panic!("no {hit:?}"))
    }

    #[test]
    fn panel_pages_card_lists_the_shown_pages_first_with_a_handle_and_buttons() {
        for s in states().iter().take(8) {
            let l = layout(Section::Panel, s, &Estimate);
            let all = buttons_of(&l);
            let shown = s.pages.visible();
            let hidden: Vec<Page> = s
                .pages
                .entries()
                .iter()
                .filter(|(_, on)| !on)
                .map(|(p, _)| *p)
                .collect();
            // A handle per shown page, in its order, and the rows follow it.
            let grips: Vec<Hit> = all
                .iter()
                .map(|b| b.0)
                .filter(|h| matches!(h, Hit::PageGrip(_)))
                .collect();
            let want: Vec<Hit> = shown.iter().map(|p| Hit::PageGrip(*p)).collect();
            assert_eq!(grips, want);
            let rows: Vec<Hit> = l
                .rows
                .iter()
                .filter(|r| r.list == List::Pages)
                .map(|r| r.grip)
                .collect();
            assert_eq!(rows, want);
            // Up (−1) and down (+1) among the pages shown: none past the ends.
            for (i, p) in shown.iter().enumerate() {
                assert_eq!(button(&all, Hit::PageMove(*p, -1)).2, i > 0, "{p:?}");
                assert_eq!(
                    button(&all, Hit::PageMove(*p, 1)).2,
                    i + 1 < shown.len(),
                    "{p:?}"
                );
            }
            // "Sembunyikan" on the shown pages (the last one cannot), then
            // "Tampilkan" on the hidden ones.
            let toggles: Vec<(Hit, bool)> = all
                .iter()
                .filter(|b| matches!(b.0, Hit::PageOn(_)))
                .map(|b| (b.0, b.2))
                .collect();
            let want: Vec<(Hit, bool)> = shown
                .iter()
                .map(|p| (Hit::PageOn(*p), shown.len() > 1))
                .chain(hidden.iter().map(|p| (Hit::PageOn(*p), true)))
                .collect();
            assert_eq!(toggles, want);
            for b in &all {
                if let Hit::PageOn(p) = b.0 {
                    let key = if shown.contains(&p) {
                        Key::ListHide
                    } else {
                        Key::ListShow
                    };
                    assert_eq!(b.1, text(s.lang, key), "{p:?}");
                }
            }
            // "Kembalikan bawaan" is on only when something differs.
            let reset = button(&all, Hit::PageReset);
            assert_eq!(reset.1, text(s.lang, Key::ListRestore));
            assert_eq!(reset.2, s.pages != PanelPages::default());
            // The count, and "Tersembunyi" only with hidden pages.
            let count = format!(
                "{}: {}/{}",
                text(s.lang, Key::PagesShown),
                shown.len(),
                s.pages.entries().len()
            );
            assert!(l.texts.iter().any(|t| t.text == count), "{count}");
            let title = text(s.lang, Key::PagesHidden).to_uppercase();
            assert_eq!(l.texts.iter().any(|t| t.text == title), !hidden.is_empty());
        }
    }

    #[test]
    fn panel_pages_card_draws_each_pages_dock_icon_in_its_row() {
        let mut moved = PanelPages::default();
        moved.toggle(Page::Clipboard);
        moved.toggle(Page::Devices);
        moved.toggle(Page::Cli);
        moved.move_to(Page::Shortcuts, 0);
        let mut cases: Vec<State> = states().into_iter().take(8).collect();
        for lang in [Lang::Id, Lang::En] {
            cases.push(State {
                pages: moved.clone(),
                lang,
                ..states()[0].clone()
            });
        }
        let mut saw_hidden = false;
        for s in &cases {
            let l = layout(Section::Panel, s, &Estimate);
            let shown = s.pages.visible();
            let hidden: Vec<Page> = s
                .pages
                .entries()
                .iter()
                .filter(|(_, on)| !on)
                .map(|(p, _)| *p)
                .collect();
            saw_hidden |= !hidden.is_empty();
            let order: Vec<Page> = shown.iter().chain(hidden.iter()).copied().collect();
            assert_eq!(l.glyphs.len(), s.pages.entries().len());
            let icons: Vec<Icon> = l.glyphs.iter().map(|g| g.icon).collect();
            let want: Vec<Icon> = order
                .iter()
                .map(|p| crate::shortcuts::page_icon(*p))
                .collect();
            assert_eq!(icons, want);
            let x0 = l.glyphs[0].rect.x;
            let mut name_x = None;
            for (i, (g, page)) in l.glyphs.iter().zip(&order).enumerate() {
                let is_shown = i < shown.len();
                assert_eq!(g.quiet, !is_shown, "{page:?}");
                assert_eq!(g.tone, Tone::Secondary);
                assert_eq!(g.rect.x, x0, "one icon column");
                assert_eq!((g.rect.w, g.rect.h), (PAGE_ICON, PAGE_ICON));
                let cy = g.rect.y + g.rect.h / 2.0;
                let name = text(s.lang, page_key(*page));
                let t = l
                    .texts
                    .iter()
                    .find(|t| {
                        t.text == name && (t.rect.y + t.rect.h / 2.0 - cy).abs() < ROW_H / 2.0
                    })
                    .unwrap_or_else(|| panic!("no name for {page:?}"));
                assert!(g.rect.x + g.rect.w <= t.rect.x, "{page:?} icon before name");
                assert_eq!(*name_x.get_or_insert(t.rect.x), t.rect.x, "names line up");
                let card = l
                    .cards
                    .iter()
                    .find(|c| {
                        g.rect.x >= c.x
                            && g.rect.right() <= c.right()
                            && g.rect.y >= c.y
                            && g.rect.bottom() <= c.bottom()
                    })
                    .expect("inside a card");
                assert_eq!(t.rect.x, card.x + PAGE_NAME_X);
                if is_shown {
                    let row = l
                        .rows
                        .iter()
                        .find(|r| r.grip == Hit::PageGrip(*page))
                        .expect("a row per shown page");
                    assert!(g.rect.y >= row.rect.y && g.rect.bottom() <= row.rect.bottom());
                    let grip = l
                        .controls
                        .iter()
                        .find_map(|c| match c {
                            Control::IconButton { hit, rect, .. }
                                if *hit == Hit::PageGrip(*page) =>
                            {
                                Some(*rect)
                            }
                            _ => None,
                        })
                        .expect("a grip");
                    assert!(g.rect.x >= grip.x + grip.w, "right of the handle");
                } else {
                    assert!(g.rect.y >= card.y && g.rect.bottom() <= card.bottom());
                    assert!((cy - (t.rect.y + t.rect.h / 2.0)).abs() <= ROW_H / 2.0);
                }
            }
            // Decoration only: no control carries a glyph's rect or icon.
            for c in &l.controls {
                if let Control::IconButton { icon, rect, .. } = c {
                    assert!(!icons.contains(icon), "{icon:?}");
                    assert!(l.glyphs.iter().all(|g| g.rect != *rect));
                }
            }
        }
        assert!(saw_hidden, "a case with hidden pages");
    }

    #[test]
    fn the_icon_of_a_held_page_rides_the_lifted_row() {
        let base = states()[0].clone();
        let shown = base.pages.visible();
        let icons: Vec<Icon> = shown
            .iter()
            .map(|p| crate::shortcuts::page_icon(*p))
            .collect();
        for (i, a) in icons.iter().enumerate() {
            assert!(!icons[i + 1..].contains(a), "one icon per page");
        }
        let drag = held_row(&base, List::Pages, 1, 3);
        let l = layout(
            Section::Panel,
            &State {
                drag: Some(drag),
                ..base.clone()
            },
            &Estimate,
        );
        let lifted = l.lifted.expect("the held row is raised");
        let held = icons[1];
        let g = l.glyphs.iter().find(|g| g.icon == held).expect("its icon");
        assert!(g.rect.y >= lifted.y && g.rect.bottom() <= lifted.bottom());
    }

    #[test]
    fn the_last_page_still_shown_cannot_be_hidden() {
        let mut pages = PanelPages::default();
        for p in &Page::ALL[1..] {
            pages.toggle(*p);
        }
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                pages: pages.clone(),
                lang,
                ..states()[0].clone()
            };
            let l = layout(Section::Panel, &s, &Estimate);
            let all = buttons_of(&l);
            assert!(!button(&all, Hit::PageOn(Page::Calendar)).2, "locked on");
            for p in &Page::ALL[1..] {
                assert!(button(&all, Hit::PageOn(*p)).2, "{p:?} can come back");
            }
            // The reason sits under its name, and nothing can move.
            let why = text(lang, Key::PagesLastShown);
            assert!(l.texts.iter().any(|t| t.text == why));
            assert!(!button(&all, Hit::PageMove(Page::Calendar, 1)).2);
            assert!(!button(&all, Hit::PageMove(Page::Calendar, -1)).2);
        }
    }

    #[test]
    fn pintasan_card_lists_the_shown_tiles_then_the_rest_under_available() {
        for s in states().iter().take(8) {
            let l = layout(Section::Panel, s, &Estimate);
            let all = buttons_of(&l);
            let entries = s.tiles.entries();
            let on: Vec<usize> = (0..entries.len()).filter(|i| entries[*i].1).collect();
            let off: Vec<usize> = (0..entries.len()).filter(|i| !entries[*i].1).collect();
            let grips: Vec<Hit> = all
                .iter()
                .map(|b| b.0)
                .filter(|h| matches!(h, Hit::TileGrip(_)))
                .collect();
            let want: Vec<Hit> = on.iter().map(|i| Hit::TileGrip(*i)).collect();
            assert_eq!(grips, want);
            // "Hapus" on every own tile, shown or not, and on no other.
            let mut removes: Vec<Hit> = all
                .iter()
                .map(|b| b.0)
                .filter(|h| matches!(h, Hit::TileRemove(_)))
                .collect();
            removes.sort_by_key(|h| match h {
                Hit::TileRemove(i) => *i,
                _ => 0,
            });
            let own: Vec<Hit> = (0..entries.len())
                .filter(|i| matches!(entries[*i].0, Tile::Custom(_)))
                .map(Hit::TileRemove)
                .collect();
            assert_eq!(removes, own);
            // Shown: "Sembunyikan", but not the last one. Off: "+ Tambah",
            // not while twelve show.
            for i in &on {
                let b = button(&all, Hit::TileOn(*i));
                assert_eq!(b.1, text(s.lang, Key::ListHide));
                assert_eq!(b.2, on.len() > 1);
            }
            for i in &off {
                let b = button(&all, Hit::TileOn(*i));
                assert_eq!(b.1, text(s.lang, Key::TileAdd));
                assert_eq!(b.2, !s.tiles.full(), "{i}");
            }
            if s.tiles.full() {
                let full = text(s.lang, Key::TilePageFull);
                assert!(l.texts.iter().any(|t| t.text == full));
            }
            // The count against the twelve the page takes.
            let count = format!("{}: {}/12", text(s.lang, Key::TilesShown), on.len().min(12));
            assert!(l.texts.iter().any(|t| t.text == count), "{count}");
            // "Kembalikan bawaan" only when it would change something.
            let mut reset = s.tiles.clone();
            reset.reset();
            assert_eq!(button(&all, Hit::TileReset).2, reset != s.tiles);
            // The form opens while there is room for another own tile.
            let open = button(&all, Hit::TileFormOpen);
            assert_eq!(open.1, text(s.lang, Key::TileAddOwn));
            assert_eq!(open.2, s.tiles.customs() < MAX_CUSTOM);
            // Each group of the available tiles has its title.
            for g in TileGroup::ALL {
                let has = off.iter().any(|i| group(&entries[*i].0) == g);
                let key = match g {
                    TileGroup::Pages => Key::TileGroupPages,
                    TileGroup::Windows => Key::TileGroupWindows,
                    TileGroup::Vale => Key::TileGroupVale,
                    TileGroup::Own => Key::TileGroupOwn,
                };
                let title = text(s.lang, key).to_uppercase();
                let drawn = l
                    .texts
                    .iter()
                    .any(|t| t.text == title && t.font == Font::Eyebrow);
                assert_eq!(drawn, has, "{g:?}");
            }
        }
    }

    #[test]
    fn the_own_shortcut_form_asks_for_a_path_only_for_an_app_or_a_folder() {
        for lang in [Lang::Id, Lang::En] {
            for kind in CustomKind::ALL {
                let s = State {
                    lang,
                    tile_form: Some(TileForm { kind, error: None }),
                    ..states()[0].clone()
                };
                let l = layout(Section::Panel, &s, &Estimate);
                let all = buttons_of(&l);
                let field = |f: Field| {
                    l.fields
                        .iter()
                        .find(|(x, _)| *x == f)
                        .map(|(_, r)| *r)
                        .unwrap_or_else(|| panic!("{f:?}"))
                };
                let (name, target) = (field(Field::TileName), field(Field::TileTarget));
                assert!(target.y > name.y);
                assert!(target.x == name.x);
                // "Pilih…" takes room from the Target field, not for a web
                // address.
                let browse = all.iter().any(|b| b.0 == Hit::TileBrowse);
                assert_eq!(browse, kind != CustomKind::Url, "{kind:?}");
                if browse {
                    assert!(target.right() < name.right());
                } else {
                    assert_eq!(target.right(), name.right());
                }
                // Jenis: Aplikasi | Folder | Web, the kind chosen selected.
                let (_, items, selected) = l.segmented(Group::TileKind).expect("Jenis");
                let hits: Vec<Hit> = items.iter().map(|i| i.hit).collect();
                let want: Vec<Hit> = CustomKind::ALL
                    .iter()
                    .map(|k| Hit::TileFormKind(*k))
                    .collect();
                assert_eq!(hits, want);
                assert_eq!(items[selected].hit, Hit::TileFormKind(kind));
                assert_eq!(items[2].label, text(lang, Key::TileKindWeb));
                // "Batal" and "Tambah", and no "+ Pintasan sendiri" meanwhile.
                assert_eq!(button(&all, Hit::TileFormCancel).1, text(lang, Key::Cancel));
                assert_eq!(
                    button(&all, Hit::TileFormAdd).1,
                    text(lang, Key::TileFormAdd)
                );
                assert!(all.iter().all(|b| b.0 != Hit::TileFormOpen));
            }
            // Closed: no fields, the button to open it.
            let s = State {
                lang,
                ..states()[0].clone()
            };
            let l = layout(Section::Panel, &s, &Estimate);
            assert!(l.fields.iter().all(|(f, _)| *f == Field::Search));
            assert!(buttons_of(&l).iter().any(|b| b.0 == Hit::TileFormOpen));
        }
    }

    #[test]
    fn the_form_says_what_is_wrong_under_its_fields_in_red() {
        for lang in [Lang::Id, Lang::En] {
            let keys = [
                Key::TileErrName,
                Key::TileErrPath,
                Key::TileErrUrl,
                Key::TileOwnFull,
            ];
            for key in keys {
                let ok = State {
                    lang,
                    tile_form: Some(TileForm {
                        kind: CustomKind::App,
                        error: None,
                    }),
                    ..states()[0].clone()
                };
                let bad = State {
                    tile_form: Some(TileForm {
                        kind: CustomKind::App,
                        error: Some(key),
                    }),
                    ..ok.clone()
                };
                let (l0, l1) = (
                    layout(Section::Panel, &ok, &Estimate),
                    layout(Section::Panel, &bad, &Estimate),
                );
                let red: Vec<&Text> = l1.texts.iter().filter(|t| t.tone == Tone::Bad).collect();
                assert!(!red.is_empty(), "{key:?}");
                let joined: Vec<&str> = red.iter().map(|t| t.text.as_str()).collect();
                assert_eq!(joined.join(" "), text(lang, key));
                assert!(l0.texts.iter().all(|t| t.tone != Tone::Bad));
                // The card grows by the message; the fields stay put.
                let (c0, c1) = (l0.cards.last().unwrap(), l1.cards.last().unwrap());
                assert!(c1.h > c0.h);
                assert_eq!(l0.fields, l1.fields);
            }
        }
    }

    #[test]
    fn a_tile_added_off_says_why_beside_its_button() {
        let base = states()[0].clone();
        let l0 = layout(Section::Panel, &base, &Estimate);
        let s = State {
            tile_note: Some(Key::TileAddedOff),
            ..base
        };
        let l = layout(Section::Panel, &s, &Estimate);
        let note = text(s.lang, Key::TileAddedOff);
        let lines: Vec<&str> = l
            .texts
            .iter()
            .map(|t| t.text.as_str())
            .filter(|t| t.chars().count() > 4 && note.contains(t))
            .collect();
        assert_eq!(lines.join(" "), note);
        assert!(l.cards.last().unwrap().h > l0.cards.last().unwrap().h);
    }

    #[test]
    fn a_drag_follows_the_pointer_while_the_other_rows_make_room() {
        for list in [List::Pages, List::Tiles] {
            let base = states()[0].clone();
            let l0 = layout(Section::Panel, &base, &Estimate);
            let rows0: Vec<&ReorderRow> = l0.rows.iter().filter(|r| r.list == list).collect();
            let tops: Vec<f32> = rows0.iter().map(|r| r.rect.y).collect();
            assert!(tops.windows(2).all(|w| w[1] - w[0] == ROW_H));
            assert!(l0.lifted.is_none());

            let drag = held_row(&base, list, 1, 3);
            let l = layout(
                Section::Panel,
                &State {
                    drag: Some(drag),
                    ..base.clone()
                },
                &Estimate,
            );
            let rows: Vec<&ReorderRow> = l.rows.iter().filter(|r| r.list == list).collect();
            assert_eq!(rows.len(), rows0.len());
            let y_of = |hit: Hit| rows.iter().find(|r| r.grip == hit).unwrap().rect.y;
            // The row in hand is under the pointer; the ones it passed move
            // up a place; the rest stay.
            assert_eq!(y_of(rows0[1].grip), drag.top);
            assert_eq!(y_of(rows0[0].grip), tops[0]);
            assert_eq!(y_of(rows0[2].grip), tops[1]);
            assert_eq!(y_of(rows0[3].grip), tops[2]);
            assert_eq!(y_of(rows0[4].grip), tops[4]);
            let lifted = l.lifted.expect("the held row is raised");
            assert_eq!(lifted.y, drag.top);
            assert_eq!(lifted.h, ROW_H);
            // Nothing grows or shrinks.
            assert_eq!(l.cards, l0.cards);
            assert!(buttons_of(&l).len() == buttons_of(&l0).len());
        }
    }

    #[test]
    fn drop_index_takes_the_row_the_pointer_is_in() {
        let tops = [100.0, 152.0, 204.0, 256.0];
        assert_eq!(drop_index(0.0, &tops), 0, "above the list");
        assert_eq!(drop_index(100.0, &tops), 0);
        assert_eq!(drop_index(151.9, &tops), 0);
        assert_eq!(drop_index(152.0, &tops), 1);
        assert_eq!(drop_index(230.0, &tops), 2);
        assert_eq!(drop_index(256.0, &tops), 3);
        assert_eq!(drop_index(900.0, &tops), 3, "below the list");
        assert_eq!(drop_index(10.0, &[]), 0);
    }

    #[test]
    fn drag_scroll_speed_is_zero_in_the_middle_and_grows_toward_the_edges() {
        let (top, bottom) = (60.0, 520.0);
        assert_eq!(drag_scroll_speed(290.0, top, bottom), 0.0);
        assert_eq!(drag_scroll_speed(top + DRAG_SCROLL_ZONE, top, bottom), 0.0);
        assert_eq!(
            drag_scroll_speed(bottom - DRAG_SCROLL_ZONE, top, bottom),
            0.0
        );
        // The slowest speed, just inside the zone: about 2 rows a second.
        let slow = drag_scroll_speed(top + DRAG_SCROLL_ZONE - 0.01, top, bottom);
        assert!((slow / ROW_H + 2.0).abs() < 0.01, "{slow}");
        let slow = drag_scroll_speed(bottom - DRAG_SCROLL_ZONE + 0.01, top, bottom);
        assert!((slow / ROW_H - 2.0).abs() < 0.01, "{slow}");
        // The fastest at the edge and beyond: 12 rows a second.
        for y in [top, top - 1.0, top - 500.0] {
            assert_eq!(drag_scroll_speed(y, top, bottom), -12.0 * ROW_H, "{y}");
        }
        for y in [bottom, bottom + 1.0, bottom + 500.0] {
            assert_eq!(drag_scroll_speed(y, top, bottom), 12.0 * ROW_H, "{y}");
        }
        // The sign: up near the top, down near the bottom.
        assert!(drag_scroll_speed(top + 10.0, top, bottom) < 0.0);
        assert!(drag_scroll_speed(bottom - 10.0, top, bottom) > 0.0);
    }

    #[test]
    fn drag_scroll_speed_is_monotonic_and_symmetric() {
        let (top, bottom) = (60.0, 520.0);
        let mut last = 0.0_f32;
        for i in 0..=480 {
            let d = DRAG_SCROLL_ZONE - 0.01 - i as f32 * 0.1;
            let up = -drag_scroll_speed(top + d, top, bottom);
            let down = drag_scroll_speed(bottom - d, top, bottom);
            assert!((up - down).abs() < 0.001, "symmetric at {d}");
            assert!(up >= last - 0.001, "monotonic at {d}: {up} < {last}");
            last = up;
        }
    }

    #[test]
    fn drag_scroll_speed_in_a_short_viewport_follows_the_nearer_edge() {
        // 60 px tall: every point is inside both zones.
        let (top, bottom) = (100.0, 160.0);
        assert!(drag_scroll_speed(120.0, top, bottom) < 0.0);
        assert!(drag_scroll_speed(140.0, top, bottom) > 0.0);
        assert_eq!(
            drag_scroll_speed(120.0, top, bottom),
            -drag_scroll_speed(140.0, top, bottom)
        );
    }

    #[test]
    fn display_order_moves_the_row_held_to_where_it_would_drop() {
        let drag = |from, to| DragView {
            list: List::Pages,
            from,
            to,
            top: 0.0,
        };
        assert_eq!(display_order(5, None), [0, 1, 2, 3, 4]);
        assert_eq!(display_order(5, Some(&drag(1, 3))), [0, 2, 3, 1, 4]);
        assert_eq!(display_order(5, Some(&drag(3, 0))), [3, 0, 1, 2, 4]);
        assert_eq!(display_order(5, Some(&drag(2, 2))), [0, 1, 2, 3, 4]);
        assert_eq!(
            display_order(5, Some(&drag(0, 9))),
            [1, 2, 3, 4, 0],
            "clamped"
        );
        assert_eq!(
            display_order(3, Some(&drag(7, 0))),
            [0, 1, 2],
            "no such row"
        );
    }

    /// Tentang with `view` on the transfer card.
    fn about_with(lang: Lang, view: TransferView) -> Layout {
        let s = State {
            lang,
            transfer: view,
            ..states()[0].clone()
        };
        layout(Section::About, &s, &Estimate)
    }

    fn pending(version: &str, date: Option<(i32, u32, u32)>, refusal: Option<&str>) -> TransferView {
        TransferView::Pending {
            app_version: version.into(),
            date: date.map(|(y, m, d)| chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap()),
            refusal: refusal.map(Into::into),
        }
    }

    fn button_rect(l: &Layout, hit: Hit) -> Option<(Rect, ButtonKind)> {
        l.controls.iter().find_map(|c| match c {
            Control::Button(b) if b.hit == hit => Some((b.rect, b.kind)),
            _ => None,
        })
    }

    #[test]
    fn card_ids_know_their_section() {
        assert_eq!(CardId::Transcript.section(), Section::Features);
        assert_eq!(CardId::WhatsNew.section(), Section::About);
    }

    #[test]
    fn about_has_the_whats_new_card() {
        for lang in [Lang::Id, Lang::En] {
            let l = about_with(lang, TransferView::Idle);
            let title = text(lang, Key::GroupWhatsNew).to_uppercase();
            assert!(l.texts.iter().any(|t| t.text == title), "{lang:?} title");
            assert!(l.card_tops.iter().any(|(c, _)| *c == CardId::WhatsNew), "{lang:?} card top");
            // Between "Tautan" and "Pindah ke PC lain", one row per entry.
            let n = crate::whats_new::latest(3).len();
            let (links, card, moved) = (
                &l.cards[l.cards.len() - 3],
                &l.cards[l.cards.len() - 2],
                l.cards.last().unwrap(),
            );
            assert!(card.y > links.bottom() && card.bottom() < moved.y, "{lang:?} order");
            let inside = |y: f32| y > card.y && y < card.bottom();
            assert_eq!(l.dividers.iter().filter(|d| inside(d.y)).count(), n - 1, "{lang:?}");
            for e in crate::whats_new::latest(3) {
                assert!(l.texts.iter().any(|t| t.text == e.version), "{lang:?} {}", e.version);
            }
        }
    }

    #[test]
    fn whats_new_card_text_stays_inside_the_card() {
        for lang in [Lang::Id, Lang::En] {
            let l = about_with(lang, TransferView::Idle);
            let card = &l.cards[l.cards.len() - 2];
            let in_card = l
                .texts
                .iter()
                .filter(|t| t.rect.y >= card.y && t.rect.bottom() <= card.bottom())
                .collect::<Vec<_>>();
            assert!(!in_card.is_empty(), "{lang:?}");
            for t in in_card {
                assert!(
                    t.rect.x >= card.x && t.rect.right() <= card.right(),
                    "{lang:?} {:?} sticks out of the card",
                    t.text
                );
            }
            // A row's text ends before the next row's hairline (the card's
            // bottom for the last one).
            let mut edges: Vec<f32> = l.dividers.iter().map(|d| d.y).filter(|y| *y > card.y && *y < card.bottom()).collect();
            edges.push(card.bottom());
            edges.sort_by(f32::total_cmp);
            for t in l.texts.iter().filter(|t| t.rect.y >= card.y && t.rect.bottom() <= card.bottom() + ROW_H) {
                if t.rect.y >= card.bottom() {
                    continue;
                }
                let edge = edges.iter().copied().find(|e| *e > t.rect.y).unwrap();
                assert!(t.rect.bottom() <= edge + 1.0, "{lang:?} {:?} runs into the next row", t.text);
            }
        }
    }

    #[test]
    fn whats_new_card_scrolls_into_view() {
        let l = about_with(Lang::Id, TransferView::Idle);
        let scroll = card_scroll(&l, CardId::WhatsNew);
        assert!((0.0..=l.scroll_max).contains(&scroll), "{scroll}");
    }

    #[test]
    fn every_whats_new_target_resolves() {
        for lang in [Lang::Id, Lang::En] {
            for e in crate::whats_new::ENTRIES {
                for (i, go) in e.go {
                    let s = State {
                        sticky_page: go.sticky,
                        ..base_for(lang)
                    };
                    let l = layout(go.section, &s, &Estimate);
                    let o = row_order(&l, text(lang, go.row))
                        .unwrap_or_else(|| panic!("{lang:?} {} point {i}: no row {:?}", e.version, go.row));
                    let n = l.search_rows.iter().filter(|r| r.label == text(lang, go.row)).count();
                    assert_eq!(n, 1, "{lang:?} {} point {i}: label is not unique", e.version);
                    let r = l.search_rows[o].rect;
                    match l.viewport {
                        Some(v) => {
                            let to = scroll_to_row(&l, o);
                            assert!(
                                r.y - to >= v.y && r.y - to + r.h <= v.y + v.h,
                                "{lang:?} {} point {i} is outside the viewport",
                                e.version
                            );
                        }
                        None => assert!(
                            inside(r, canvas(&l)),
                            "{lang:?} {} point {i} is outside the window",
                            e.version
                        ),
                    }
                }
            }
        }
    }

    #[test]
    fn latest_is_a_prefix_of_entries() {
        let a: Vec<_> = crate::whats_new::latest(3).iter().map(|e| e.version).collect();
        let b: Vec<_> = crate::whats_new::ENTRIES[..3].iter().map(|e| e.version).collect();
        assert_eq!(a, b);
    }

    #[test]
    fn whats_new_card_has_one_link_per_go() {
        for lang in [Lang::Id, Lang::En] {
            let l = about_with(lang, TransferView::Idle);
            let want: Vec<(Hit, String, bool)> = crate::whats_new::latest(3)
                .iter()
                .enumerate()
                .flat_map(|(entry, e)| {
                    e.go.iter().map(move |(point, _)| {
                        (Hit::WhatsNewGo { entry, point: *point }, text(lang, Key::WhatsNewOpen).to_owned(), true)
                    })
                })
                .collect();
            let got: Vec<_> = buttons_of(&l)
                .into_iter()
                .filter(|b| matches!(b.0, Hit::WhatsNewGo { .. }))
                .collect();
            assert_eq!(got, want, "{lang:?}");
            for (entry, e) in crate::whats_new::latest(3).iter().enumerate() {
                for (point, go) in e.go {
                    assert_eq!(whats_new_target(entry, *point), Some(*go));
                }
            }
            assert_eq!(whats_new_target(0, 99), None);
        }
    }

    fn whats_new_links(l: &Layout) -> Vec<Rect> {
        l.controls
            .iter()
            .filter_map(|c| match c {
                Control::Button(b) if matches!(b.hit, Hit::WhatsNewGo { .. }) => Some(b.rect),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn whats_new_link_sits_right_of_its_text() {
        for lang in [Lang::Id, Lang::En] {
            let l = about_with(lang, TransferView::Idle);
            let card = l.cards[l.cards.len() - 2];
            for link in whats_new_links(&l) {
                assert!(
                    link.x >= card.x && link.right() <= card.right() && link.y >= card.y && link.bottom() <= card.bottom(),
                    "{lang:?} link outside the card"
                );
                let mid = link.y + link.h / 2.0;
                for t in l.texts.iter().filter(|t| t.rect.y <= mid && mid <= t.rect.bottom() && t.rect.x < link.x) {
                    assert!(
                        t.rect.right() <= link.x - GAP + 0.5,
                        "{lang:?} {:?} runs into the link",
                        t.text
                    );
                }
            }
        }
    }

    #[test]
    fn whats_new_links_do_not_overlap() {
        for lang in [Lang::Id, Lang::En] {
            let links = whats_new_links(&about_with(lang, TransferView::Idle));
            for (i, a) in links.iter().enumerate() {
                for b in &links[i + 1..] {
                    let apart = a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                    assert!(apart, "{lang:?} {a:?} overlaps {b:?}");
                }
            }
        }
    }

    #[test]
    fn about_has_the_move_card_with_two_rows() {
        for lang in [Lang::Id, Lang::En] {
            let l = about_with(lang, TransferView::Idle);
            let title = text(lang, Key::GroupMoveSettings).to_uppercase();
            assert!(l.texts.iter().any(|t| t.text == title), "{lang:?} title");
            // Under "Tautan" and "Apa yang baru", two rows with a hairline between.
            let (links, card) = (&l.cards[l.cards.len() - 3], l.cards.last().unwrap());
            assert_eq!(links.h, 4.0 * ROW_H);
            assert_eq!(card.h, 2.0 * ROW_H);
            assert!(card.y > links.bottom());
            assert!(
                l.dividers
                    .iter()
                    .any(|d| (d.y + 0.5 - (card.y + ROW_H)).abs() < 0.01),
                "{lang:?} divider"
            );
            let (export, kind) = button_rect(&l, Hit::ConfigExport).expect("Ekspor");
            let (import, _) = button_rect(&l, Hit::ConfigImport).expect("Impor");
            assert_eq!(kind, ButtonKind::Secondary);
            assert!(export.y < import.y);
            assert!(export.y > card.y && export.bottom() < card.y + ROW_H);
            assert!(import.y > card.y + ROW_H && import.bottom() < card.bottom());
            assert!(button_rect(&l, Hit::ConfigImportConfirm).is_none());
            assert!(button_rect(&l, Hit::ConfigImportCancel).is_none());
            let label = |hit| {
                buttons_of(&l)
                    .into_iter()
                    .find(|b| b.0 == hit)
                    .map(|b| b.1)
                    .unwrap()
            };
            assert_eq!(label(Hit::ConfigExport), text(lang, Key::TransferExportButton));
            assert_eq!(label(Hit::ConfigImport), text(lang, Key::TransferImportButton));
        }
    }

    #[test]
    fn the_move_card_describes_what_happened() {
        let texts = |l: &Layout| -> Vec<(String, Tone)> {
            l.texts.iter().map(|t| (t.text.clone(), t.tone)).collect()
        };
        let has = |l: &Layout, what: &str, tone: Tone| texts(l).contains(&(what.to_owned(), tone));
        let l = about_with(Lang::Id, TransferView::Idle);
        assert!(has(&l, "Simpan pengaturan umum ke satu file", Tone::Secondary));
        assert!(has(&l, "Ganti pengaturan di PC ini dengan isi file", Tone::Secondary));
        let l = about_with(Lang::En, TransferView::Exported("vale.json".into()));
        assert!(has(&l, "Saved: vale.json", Tone::Secondary));
        assert!(!has(&l, "Save the general settings to one file", Tone::Secondary));
        let l = about_with(Lang::Id, TransferView::ExportFailed);
        assert!(has(&l, "Gagal menyimpan", Tone::Bad));
        let l = about_with(Lang::En, TransferView::Refused("This is not a Vale settings file.".into()));
        assert!(has(&l, "This is not a Vale settings file.", Tone::Bad));
        assert!(!has(&l, "Replace this PC's settings with a file", Tone::Secondary));
        // A pending file: the export row is idle again, the import row asks.
        let l = about_with(Lang::En, pending("1.4.0", Some((2026, 10, 25)), None));
        assert!(has(&l, "Save the general settings to one file", Tone::Secondary));
        let all = texts(&l).into_iter().map(|t| t.0).collect::<Vec<_>>().join(" ");
        assert!(
            all.contains("From Vale 1.4.0, 25 Oct. The general settings are replaced"),
            "{all}"
        );
        let l = about_with(Lang::Id, pending("1.4.0", None, None));
        let all = texts(&l).into_iter().map(|t| t.0).collect::<Vec<_>>().join(" ");
        assert!(all.contains("Dari Vale 1.4.0. Pengaturan umum diganti"), "{all}");
    }

    #[test]
    fn pending_import_shows_confirm_and_cancel() {
        for lang in [Lang::Id, Lang::En] {
            let l = about_with(lang, pending("1.4.0", Some((2026, 10, 25)), None));
            assert!(button_rect(&l, Hit::ConfigImport).is_none());
            let (cancel, ck) = button_rect(&l, Hit::ConfigImportCancel).expect("Batal");
            let (confirm, fk) = button_rect(&l, Hit::ConfigImportConfirm).expect("Impor & mulai ulang");
            assert_eq!((ck, fk), (ButtonKind::Secondary, ButtonKind::Primary));
            assert!(cancel.right() < confirm.x, "confirm is the right-most");
            let content_right = l.cards.last().unwrap().right();
            assert!(confirm.right() <= content_right);
            let label = |hit| buttons_of(&l).into_iter().find(|b| b.0 == hit).unwrap().1;
            assert_eq!(label(Hit::ConfigImportCancel), text(lang, Key::Cancel));
            assert_eq!(label(Hit::ConfigImportConfirm), text(lang, Key::TransferConfirm));
            // The pending row grows to fit the wrapped description.
            let card = l.cards.last().unwrap();
            assert!(card.h > 2.0 * ROW_H, "{lang:?} row grows: {}", card.h);
            let (_, export) = (0, button_rect(&l, Hit::ConfigExport).unwrap().0);
            assert!(export.bottom() < card.y + ROW_H);
        }
    }

    #[test]
    fn a_refusal_while_pending_replaces_the_from_sentence_and_keeps_both_buttons() {
        for lang in [Lang::Id, Lang::En] {
            let why = "Hentikan rekaman dulu";
            let l = about_with(lang, pending("1.4.0", None, Some(why)));
            let shown = l.texts.iter().find(|t| t.text == why).expect("the refusal");
            assert_eq!(shown.tone, Tone::Bad);
            assert!(!l.texts.iter().any(|t| t.text.contains(text(lang, Key::TransferFromVale))));
            assert!(button_rect(&l, Hit::ConfigImportCancel).is_some());
            assert!(button_rect(&l, Hit::ConfigImportConfirm).is_some());
        }
    }

    #[test]
    fn long_confirm_text_fits_in_the_row_at_720() {
        let views = [
            pending("10.20.30-beta.12", Some((2026, 12, 28)), None),
            pending("1.0.0", None, Some("Hentikan rekaman dulu sebelum mengganti pengaturan")),
            TransferView::Exported("vale-settings-2026-12-28-final-copy-2.json".into()),
            TransferView::Refused("File ini dibuat oleh Vale yang lebih baru; perbarui Vale dulu".into()),
        ];
        for lang in [Lang::Id, Lang::En] {
            for view in &views {
                let l = about_with(lang, view.clone());
                let card = *l.cards.last().unwrap();
                let buttons: Vec<Rect> = l
                    .controls
                    .iter()
                    .filter_map(|c| match c {
                        Control::Button(b)
                            if matches!(
                                b.hit,
                                Hit::ConfigExport
                                    | Hit::ConfigImport
                                    | Hit::ConfigImportCancel
                                    | Hit::ConfigImportConfirm
                            ) =>
                        {
                            Some(b.rect)
                        }
                        _ => None,
                    })
                    .collect();
                // Every text from the card's top down: nothing follows the
                // card, so one that spills past its bottom is still checked.
                let checked: Vec<&Text> = l.texts.iter().filter(|t| t.rect.y >= card.y).collect();
                assert!(checked.len() >= 4, "{lang:?}: {} texts", checked.len());
                let export = button_rect(&l, Hit::ConfigExport).unwrap().0;
                let row1_bottom = card.y + 2.0 * (export.y + export.h / 2.0 - card.y);
                for t in checked {
                    let w = Estimate.width(&t.text, t.font);
                    assert!(w <= t.rect.w + 0.01, "{lang:?} {:?}: {w} > {}", t.text, t.rect.w);
                    assert!(t.rect.x >= card.x && t.rect.right() <= card.right(), "{lang:?} {:?}", t.text);
                    assert!(t.rect.bottom() <= card.bottom() + 0.01, "{lang:?} {:?} spills", t.text);
                    // Inside one of the two rows, never across the hairline.
                    let inside_one = t.rect.bottom() <= row1_bottom + 0.01 || t.rect.y >= row1_bottom - 0.01;
                    assert!(inside_one, "{lang:?} {:?} crosses the rows", t.text);
                    // Text never runs under a button of its own row.
                    for b in buttons.iter().filter(|b| b.y < t.rect.bottom() && b.bottom() > t.rect.y) {
                        assert!(t.rect.right() <= b.x, "{lang:?} {:?}", t.text);
                    }
                }
                for b in &buttons {
                    assert!(b.x >= card.x && b.right() <= card.right() && b.y >= card.y && b.bottom() <= card.bottom());
                }
            }
        }
    }

    #[test]
    fn tentang_has_four_rows_the_update_row_and_the_auto_toggle_and_scrolls_for_the_move_card() {
        for lang in [Lang::Id, Lang::En] {
            let base = State {
                lang,
                ..states()[0].clone()
            };
            let l = layout(Section::About, &base, &Estimate);
            assert_eq!(l.scroll, 0.0);
            let all = buttons_of(&l);
            for hit in [Hit::Repo, Hit::UpdateCheck, Hit::DataFolder] {
                assert!(all.iter().any(|b| b.0 == hit), "{hit:?}");
            }
            assert!(
                !all.iter().any(|b| b.0 == Hit::UpdateAuto),
                "the auto row is a toggle, not a button"
            );
            // Four rows: Kode sumber, Pembaruan, the toggle, Folder data.
            let card = &l.cards[l.cards.len() - 3];
            assert_eq!(card.h, 4.0 * ROW_H);
            let toggle = l.controls.iter().find_map(|c| match c {
                Control::Toggle { hit, rect, on, .. } if *hit == Hit::UpdateAuto => {
                    Some((*rect, *on))
                }
                _ => None,
            });
            let (rect, on) = toggle.expect("the auto-update toggle");
            assert_eq!(on, base.update_auto);
            assert!(rect.y > card.y + 2.0 * ROW_H && rect.y < card.y + 3.0 * ROW_H);
            let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
            assert_eq!(l.hit(cx, cy), Some(Hit::UpdateAuto));
            // The Tautan card itself fits; the move card under it is what
            // makes Tentang scroll at the minimum size.
            assert!(card.bottom() + CARD_GAP <= CLIENT_H);
        }
    }

    #[test]
    fn the_update_row_says_what_is_known_and_offers_the_next_step() {
        let desc_and_button = |lang, row: UpdateRow| {
            let s = State {
                lang,
                update_row: row,
                ..states()[0].clone()
            };
            let l = layout(Section::About, &s, &Estimate);
            let (_, label, enabled) = button(&buttons_of(&l), Hit::UpdateCheck).clone();
            // A disabled button takes no click: its hit is not listed.
            let clickable = l.hits().iter().any(|(h, _)| *h == Hit::UpdateCheck);
            assert_eq!(clickable, enabled);
            let texts: Vec<String> = l.texts.iter().map(|t| t.text.clone()).collect();
            (texts, label, enabled)
        };
        let has = |texts: &[String], what: &str| texts.iter().any(|t| t == what);
        let (t, label, on) = desc_and_button(Lang::Id, UpdateRow::Idle);
        assert!(has(&t, &format!("Versi terpasang {}", "2.1.0")));
        assert_eq!((label.as_str(), on), ("Cek sekarang", true));
        let (t, label, on) = desc_and_button(Lang::En, UpdateRow::Idle);
        assert!(has(&t, "Installed version 2.1.0"));
        assert_eq!((label.as_str(), on), ("Check now", true));
        let (t, label, on) = desc_and_button(Lang::Id, UpdateRow::Checking);
        assert!(has(&t, "Memeriksa\u{2026}"));
        assert_eq!((label.as_str(), on), ("Cek sekarang", false));
        let (t, _, on) = desc_and_button(Lang::En, UpdateRow::Checking);
        assert!(has(&t, "Checking\u{2026}"));
        assert!(!on);
        let (t, label, on) = desc_and_button(Lang::Id, UpdateRow::Available("9.9.9".into()));
        assert!(has(&t, "Vale 9.9.9 tersedia"));
        assert_eq!((label.as_str(), on), ("Update", true));
        let (t, _, _) = desc_and_button(Lang::En, UpdateRow::Available("9.9.9".into()));
        assert!(has(&t, "Vale 9.9.9 is available"));
        let (t, label, on) = desc_and_button(Lang::Id, UpdateRow::Downloading(42));
        assert!(has(&t, "Mengunduh pembaruan\u{2026} 42%"));
        assert_eq!((label.as_str(), on), ("Update", false));
        let (t, _, on) = desc_and_button(Lang::En, UpdateRow::Downloading(7));
        assert!(has(&t, "Downloading update\u{2026} 7%"));
        assert!(!on);
    }

    /// "Warna notch" sits in the Island card right after "Warna dasar":
    /// seven rows, swatches at 2, the notch colour at 3, then Font, Jam, EQ.
    #[test]
    fn the_island_card_has_warna_notch_after_warna_dasar() {
        for lang in [Lang::Id, Lang::En] {
            for style in NotchStyle::ALL.iter().copied() {
                let s = State {
                    lang,
                    notch_style: style,
                    robot: true,
                    ..states()[0].clone()
                };
                let l = layout(Section::Appearance, &s, &Estimate);
                let card = l.cards[1];
                assert_eq!(card.h, 7.0 * ROW_H);
                let row_of = |y: f32| ((y - card.y) / ROW_H).floor() as usize;
                let (track, segs, selected) =
                    l.segmented(Group::NotchStyle).expect("the Warna notch row");
                assert_eq!(row_of(track.y + track.h / 2.0), 3);
                assert_eq!(NotchStyle::ALL[selected], style);
                let hits: Vec<Hit> = segs.iter().map(|s| s.hit).collect();
                assert_eq!(
                    hits,
                    [
                        Hit::NotchStyle(NotchStyle::Plain),
                        Hit::NotchStyle(NotchStyle::Gradient),
                        Hit::NotchStyle(NotchStyle::Face)
                    ]
                );
                let label = l
                    .texts
                    .iter()
                    .find(|t| t.text == text(lang, Key::NotchStyle))
                    .expect("the label");
                assert_eq!(row_of(label.rect.y), 3);
                let swatches = l.controls.iter().find_map(|c| match c {
                    Control::SurfaceSwatches { items, .. } => Some(items[0].1),
                    _ => None,
                });
                assert_eq!(row_of(swatches.expect("swatches").y), 2);
                // Every segment takes its click while the mascot is on.
                for seg in segs {
                    let (cx, cy) = (seg.rect.x + seg.rect.w / 2.0, seg.rect.y + seg.rect.h / 2.0);
                    assert_eq!(l.hit(cx, cy), Some(seg.hit));
                }
            }
        }
    }

    #[test]
    fn the_description_says_where_the_colour_comes_from() {
        let desc = |lang, style, robot| {
            let s = State {
                lang,
                notch_style: style,
                robot,
                mascot: Mascot::Cat,
                cat_color: CatColor::Terracotta,
                accent: Accent::Ochre,
                ..states()[0].clone()
            };
            let l = layout(Section::Appearance, &s, &Estimate);
            let want = [
                "Gelap seperti bezel",
                "Dark like the bezel",
                "Gradasi \u{b7} dari Terakota",
                "Gradient \u{b7} from Terracotta",
                "Gradasi \u{b7} dari Oker",
                "Gradient \u{b7} from Ochre",
                "Jadi muka \u{b7} dari Terakota",
                "Face \u{b7} from Terracotta",
                "Nyalakan maskot dulu",
                "Turn the mascot on first",
            ];
            l.texts
                .iter()
                .find(|t| want.contains(&t.text.as_str()))
                .map(|t| t.text.clone())
        };
        let g = NotchStyle::Gradient;
        assert_eq!(desc(Lang::Id, NotchStyle::Plain, true).unwrap(), "Gelap seperti bezel");
        assert_eq!(desc(Lang::En, NotchStyle::Plain, true).unwrap(), "Dark like the bezel");
        assert_eq!(desc(Lang::Id, g, true).unwrap(), "Gradasi \u{b7} dari Terakota");
        assert_eq!(desc(Lang::En, g, true).unwrap(), "Gradient \u{b7} from Terracotta");
        let f = NotchStyle::Face;
        assert_eq!(desc(Lang::Id, f, true).unwrap(), "Jadi muka \u{b7} dari Terakota");
        assert_eq!(desc(Lang::En, f, true).unwrap(), "Face \u{b7} from Terracotta");
        // Mascot off: Polos keeps its text, Gradasi names the accent, and only
        // a stored Jadi muka asks for the mascot.
        let p = NotchStyle::Plain;
        assert_eq!(desc(Lang::Id, p, false).unwrap(), "Gelap seperti bezel");
        assert_eq!(desc(Lang::En, p, false).unwrap(), "Dark like the bezel");
        assert_eq!(desc(Lang::Id, g, false).unwrap(), "Gradasi \u{b7} dari Oker");
        assert_eq!(desc(Lang::En, g, false).unwrap(), "Gradient \u{b7} from Ochre");
        assert_eq!(desc(Lang::Id, f, false).unwrap(), "Nyalakan maskot dulu");
        assert_eq!(desc(Lang::En, f, false).unwrap(), "Turn the mascot on first");
    }

    /// Jadi muka is the mascot's face: with the mascot off its segment is
    /// faded and takes no click; Polos and Gradasi stay clickable.
    #[test]
    fn the_face_segment_is_faded_without_the_mascot() {
        for lang in [Lang::Id, Lang::En] {
            for style in NotchStyle::ALL.iter().copied() {
                let s = State {
                    lang,
                    notch_style: style,
                    robot: false,
                    ..states()[0].clone()
                };
                let l = layout(Section::Appearance, &s, &Estimate);
                let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
                assert!(!hits.contains(&Hit::NotchStyle(NotchStyle::Face)));
                assert!(hits.contains(&Hit::NotchStyle(NotchStyle::Plain)));
                assert!(hits.contains(&Hit::NotchStyle(NotchStyle::Gradient)));
                let (_, segs, _) = l.segmented(Group::NotchStyle).expect("row");
                let off: Vec<bool> = segs.iter().map(|s| !s.enabled).collect();
                assert_eq!(off, [false, false, true]);
                // Only a stored Jadi muka says it needs the mascot; Polos and
                // Gradasi keep their own descriptions.
                let note = text(lang, Key::NotchStyleNeedsMascot);
                let has_note = l.texts.iter().any(|t| t.text == note);
                assert_eq!(has_note, style == NotchStyle::Face, "{style:?}");
                let plain = text(lang, Key::NotchStylePlainDesc);
                let has_plain = l.texts.iter().any(|t| t.text == plain);
                assert_eq!(has_plain, style == NotchStyle::Plain, "{style:?}");
            }
        }
    }

    /// Jadi muka is always solid: Isi notch and Opasitas fade under it.
    #[test]
    fn the_fill_rows_fade_under_face() {
        for lang in [Lang::Id, Lang::En] {
            let on = |style, robot| {
                let s = State {
                    lang,
                    notch_style: style,
                    notch_fill: NotchFill::Transparent,
                    robot,
                    scroll: 1e6,
                    ..states()[0].clone()
                };
                let l = layout(Section::Appearance, &s, &Estimate);
                let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
                let face_note = l
                    .texts
                    .iter()
                    .any(|t| t.text == text(lang, Key::NotchFillFaceDesc));
                (hits, face_note)
            };
            let fill = |h: &[Hit]| h.iter().any(|h| matches!(h, Hit::NotchFill(_)));
            let opacity = |h: &[Hit]| h.contains(&Hit::Slider(SliderId::NotchOpacity));
            let (hits, note) = on(NotchStyle::Face, true);
            assert!(!fill(&hits) && !opacity(&hits));
            assert!(note);
            // Gradasi, and Jadi muka with the mascot off (drawn as Gradasi),
            // leave both alone.
            for (style, robot) in [(NotchStyle::Gradient, true), (NotchStyle::Face, false)] {
                let (hits, note) = on(style, robot);
                assert!(fill(&hits) && opacity(&hits), "{style:?} {robot}");
                assert!(!note);
            }
        }
    }

    #[test]
    fn notch_style_labels_differ_by_language() {
        for key in [
            Key::NotchStyle,
            Key::NotchStylePlain,
            Key::NotchStyleGradient,
            Key::NotchStyleFace,
            Key::NotchStylePlainDesc,
            Key::NotchStyleFrom,
            Key::NotchStyleNeedsMascot,
            Key::NotchFillFaceDesc,
        ] {
            assert_ne!(text(Lang::Id, key), text(Lang::En, key), "{key:?}");
        }
        assert_eq!(text(Lang::Id, Key::NotchStyle), "Warna notch");
        assert_eq!(text(Lang::En, Key::NotchStyle), "Notch colour");
        assert_eq!(text(Lang::En, Key::NotchStyleFace), "Face");
    }

    /// "Font" is the Island card's fourth row after the style and the accent:
    /// right after "Warna notch" and before "Jam saat kosong"; the card has
    /// seven rows now.
    #[test]
    fn the_island_card_has_a_font_row_after_the_notch_colour() {
        for lang in [Lang::Id, Lang::En] {
            for font in UiFont::ALL.iter().copied() {
                let s = State {
                    lang,
                    font,
                    ..states()[0].clone()
                };
                let l = layout(Section::Appearance, &s, &Estimate);
                let card = l.cards[1];
                assert_eq!(card.h, 7.0 * ROW_H);
                let row_of = |y: f32| ((y - card.y) / ROW_H).floor() as usize;
                let (track, segs, selected) = l.segmented(Group::Font).expect("the Font row");
                assert_eq!(row_of(track.y + track.h / 2.0), 4);
                assert_eq!(selected, usize::from(font == UiFont::Mono));
                let hits: Vec<Hit> = segs.iter().map(|s| s.hit).collect();
                assert_eq!(
                    hits,
                    [Hit::UiFont(UiFont::Sans), Hit::UiFont(UiFont::Mono)]
                );
                let labels: Vec<&str> = segs.iter().map(|s| s.label.as_str()).collect();
                assert_eq!(labels, ["DM Sans", "JetBrains Mono"]);
                // The label and its description sit in the same row.
                let label = l
                    .texts
                    .iter()
                    .find(|t| t.text == text(lang, Key::UiFont))
                    .expect("the label");
                assert_eq!(row_of(label.rect.y), 4);
                assert!(l.texts.iter().any(|t| t.text == text(lang, Key::UiFontDesc)));
                // The swatches are two rows up (Warna notch sits between), the
                // clock toggle and the equalizer toggle one and two rows down.
                let swatches = l.controls.iter().find_map(|c| match c {
                    Control::SurfaceSwatches { items, .. } => Some(items[0].1),
                    _ => None,
                });
                assert_eq!(row_of(swatches.expect("swatches").y), 2);
                let toggle_row = |hit: Hit| {
                    l.controls
                        .iter()
                        .find_map(|c| match c {
                            Control::Toggle { hit: h, rect, .. } if *h == hit => {
                                Some(row_of(rect.y))
                            }
                            _ => None,
                        })
                        .expect("toggle")
                };
                assert_eq!(toggle_row(Hit::IdleClock), 5);
                assert_eq!(toggle_row(Hit::EqFollowAudio), 6);
                // A click on each segment hits it.
                for seg in segs {
                    let (cx, cy) = (seg.rect.x + seg.rect.w / 2.0, seg.rect.y + seg.rect.h / 2.0);
                    assert_eq!(l.hit(cx, cy), Some(seg.hit));
                }
            }
        }
    }

    /// JetBrains Mono is 0.6 em per character, under the Estimate's 0.62 and
    /// 0.66 factors, so the layout tests that fit with the Estimate hold for
    /// Mono too: every label the sections show (ID and EN), measured in every
    /// `Font` style with the real embedded JetBrains Mono through the
    /// window's own measure, is at most the Estimate. (Texts of one or two
    /// characters are left out: the window's measure rounds a width up to a
    /// whole pixel, which is more than the Estimate's margin on so little.)
    #[test]
    fn real_jetbrains_mono_is_within_the_estimate() {
        use crate::ui::fonts;
        use crate::ui::settings_controls::Gfx;
        use std::collections::HashSet;
        use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory};
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let dwrite: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.expect("factory");
        if !fonts::embedded(&dwrite).loaded.jetbrains_mono {
            eprintln!("skipped: JetBrains Mono is not in this binary");
            return;
        }
        let mut gfx = Gfx::new(UiFont::Sans).expect("gfx");
        gfx.set_font(UiFont::Mono).expect("mono");
        let mut seen: HashSet<(String, Font)> = HashSet::new();
        let mut brand: Vec<Text> = Vec::new();
        for (_, _, l) in all_layouts() {
            let mut texts: Vec<&Text> = l.texts.iter().collect();
            texts.extend(l.title.iter());
            texts.extend(l.brand.iter());
            texts.extend(l.nav.iter().map(|n| &n.label));
            texts.extend(l.chips.iter().map(|c| &c.label));
            for c in &l.controls {
                match c {
                    Control::Segmented { items, .. } => {
                        for s in items {
                            seen.insert((s.label.clone(), Font::Control));
                        }
                    }
                    Control::Button(b) => {
                        seen.insert((b.label.clone(), Font::Control));
                    }
                    _ => {}
                }
            }
            for t in texts {
                seen.insert((t.text.clone(), t.font));
            }
            brand.extend(l.brand.iter().cloned());
        }
        for font in Font::ALL {
            assert!(
                seen.iter().any(|(_, f)| *f == font),
                "no label in {font:?} to measure"
            );
        }
        for (s, font) in &seen {
            if s.chars().count() < 3 {
                continue;
            }
            let (real, est) = (gfx.width(s, *font), Estimate.width(s, *font));
            assert!(real <= est, "{s:?} in {font:?}: {real} px, the Estimate {est}");
        }
        // The sidebar's brand rect holds "Vale" in Mono 16 px 600.
        assert!(!brand.is_empty());
        let vale = gfx.width("Vale", Font::Brand);
        for b in &brand {
            assert!(vale <= b.rect.w, "Vale is {vale} px in a {} px brand box", b.rect.w);
        }
        // The option's own labels fit the Font row's segments in both fonts.
        for label in ["DM Sans", "JetBrains Mono"] {
            let (real, est) = (gfx.width(label, Font::Control), Estimate.width(label, Font::Control));
            assert!(real <= est, "{label:?}: {real} vs {est}");
        }
    }

    #[test]
    fn idle_clock_toggle_shows_the_setting() {
        for on in [true, false] {
            let s = State {
                idle_clock: on,
                ..states()[0].clone()
            };
            let l = layout(Section::Appearance, &s, &Estimate);
            let toggle = l.controls.iter().find_map(|c| match c {
                Control::Toggle { hit, rect, on, .. } if *hit == Hit::IdleClock => {
                    Some((*rect, *on))
                }
                _ => None,
            });
            let (rect, shown) = toggle.expect("idle clock toggle in Appearance");
            assert_eq!(shown, on);
            let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
            assert_eq!(l.hit(cx, cy), Some(Hit::IdleClock));
        }
    }

    #[test]
    fn eq_follow_audio_toggle_shows_the_setting() {
        for on in [true, false] {
            let s = State {
                eq_follow_audio: on,
                ..states()[0].clone()
            };
            let l = layout_in(Section::Appearance, &s, &Estimate, TALL);
            let toggle = l.controls.iter().find_map(|c| match c {
                Control::Toggle { hit, rect, on, .. } if *hit == Hit::EqFollowAudio => {
                    Some((*rect, *on))
                }
                _ => None,
            });
            let (rect, shown) = toggle.expect("equalizer toggle in Appearance");
            assert_eq!(shown, on);
            let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
            assert_eq!(l.hit(cx, cy), Some(Hit::EqFollowAudio));
            // It sits in the Island card, right under "Jam saat kosong".
            let clock = l.controls.iter().find_map(|c| match c {
                Control::Toggle { hit, rect, .. } if *hit == Hit::IdleClock => Some(*rect),
                _ => None,
            });
            assert!((rect.y - clock.expect("idle clock toggle").y - ROW_H).abs() < 0.01);
        }
    }

    #[test]
    fn lyrics_toggle_in_general_with_privacy_note() {
        for lang in [Lang::Id, Lang::En] {
            for on in [true, false] {
                let s = State {
                    lang,
                    lyrics: on,
                    ..states()[0].clone()
                };
                let l = layout(Section::Features, &s, &Estimate);
                let toggle = l.controls.iter().find_map(|c| match c {
                    Control::Toggle { hit, rect, on, .. } if *hit == Hit::Lyrics => {
                        Some((*rect, *on))
                    }
                    _ => None,
                });
                let (rect, shown) = toggle.expect("lyrics toggle in Fitur");
                assert_eq!(shown, on);
                let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
                assert_eq!(l.hit(cx, cy), Some(Hit::Lyrics));
                for key in [Key::LyricsInNotch, Key::LyricsInNotchDesc] {
                    assert!(
                        l.texts.iter().any(|t| t.text == text(lang, key)),
                        "{lang:?} {key:?}"
                    );
                }
            }
        }
        // Not in Umum or Tampilan.
        let l = layout(Section::Appearance, &states()[0], &Estimate);
        assert!(!l.hits().iter().any(|(h, _)| *h == Hit::Lyrics));
    }

    #[test]
    fn the_cli_card_holds_the_start_folder_just_above_the_shell() {
        for lang in [Lang::Id, Lang::En] {
            for (start, shell) in [
                (CliStart::Explorer, Shell::PowerShell),
                (CliStart::Last, Shell::Cmd),
            ] {
                let mut s = State {
                    lang,
                    cli_start: start,
                    shell,
                    ..states()[0].clone()
                };
                // The cards under it (Perangkat, Rekaman, Pembersih) are tall
                // now: scrolled so that the CLI card is the one in view.
                let at_top = layout(Section::Features, &s, &Estimate);
                let (top, _, _) = at_top.segmented(Group::CliStart).expect("Folder awal CLI");
                s.scroll = top.y - 160.0;
                let l = layout(Section::Features, &s, &Estimate);
                let (track, items, selected) =
                    l.segmented(Group::CliStart).expect("Folder awal CLI");
                assert_eq!(items[selected].hit, Hit::CliStart(start));
                let hits: Vec<Hit> = items.iter().map(|i| i.hit).collect();
                assert_eq!(
                    hits,
                    [
                        Hit::CliStart(CliStart::Explorer),
                        Hit::CliStart(CliStart::Last)
                    ]
                );
                let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
                assert_eq!(
                    labels,
                    [
                        text(lang, Key::CliStartExplorer),
                        text(lang, Key::CliStartLast)
                    ]
                );
                let r = items[1].rect;
                assert_eq!(
                    l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0),
                    Some(Hit::CliStart(CliStart::Last))
                );
                // One row above the shell, in a card of their own under "CLI".
                let (shell_track, shell_items, shell_selected) =
                    l.segmented(Group::Shell).expect("Shell CLI");
                assert_eq!(shell_track.y - track.y, ROW_H);
                assert_eq!(shell_items[shell_selected].hit, Hit::Shell(shell));
                let hits: Vec<Hit> = shell_items.iter().map(|i| i.hit).collect();
                assert_eq!(
                    hits,
                    [Hit::Shell(Shell::PowerShell), Hit::Shell(Shell::Cmd)]
                );
                let r = shell_items[1].rect;
                assert_eq!(
                    l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0),
                    Some(Hit::Shell(Shell::Cmd))
                );
                let card = l
                    .cards
                    .iter()
                    .find(|c| c.contains(track.x, track.y))
                    .expect("their card");
                assert_eq!(card.h, 2.0 * ROW_H);
                for key in [
                    Key::CliStartFolder,
                    Key::CliStartFolderDesc,
                    Key::ShellCli,
                    Key::ShellCliDesc,
                ] {
                    assert!(
                        l.texts.iter().any(|t| t.text == text(lang, key)),
                        "{lang:?} {key:?}"
                    );
                }
                assert!(
                    l.texts
                        .iter()
                        .any(|t| t.text == text(lang, Key::GroupCli).to_uppercase())
                );
            }
        }
        // Not in the other sections.
        for section in [Section::Appearance, Section::General, Section::Panel] {
            let l = layout(section, &states()[0], &Estimate);
            assert!(l.segmented(Group::Shell).is_none());
            assert!(l.segmented(Group::CliStart).is_none());
        }
    }

    #[test]
    fn no_divider_sits_on_a_cards_top_edge() {
        for lang in [Lang::Id, Lang::En] {
            for section in Section::ALL {
                let s = State {
                    lang,
                    ..states()[0].clone()
                };
                let l = layout(section, &s, &Estimate);
                for card in &l.cards {
                    for d in &l.dividers {
                        assert!(
                            (d.y + 0.5 - card.y).abs() > 0.01,
                            "{section:?}: a divider on the top edge of the card at y={}",
                            card.y
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_recording_card_has_the_sources_choice_and_a_folder_row_with_two_buttons() {
        for lang in [Lang::Id, Lang::En] {
            for (i, want) in REC_CHOICES.iter().enumerate() {
                let s = State {
                    lang,
                    recording: RecordingPrefs {
                        sources: *want,
                        folder: Some(std::path::PathBuf::from(r"D:\Audio\Rapat")),
                        consent_shown: true,
                        ..RecordingPrefs::default()
                    },
                    rec_devices: ["Mikrofon A".to_owned(), "Speaker B".to_owned()],
                    scroll: 1e6,
                    ..states()[0].clone()
                };
                // Scrolled so the whole card shows: the cards under it are
                // taller than the viewport's rest.
                let end = layout(Section::Features, &s, &Estimate);
                let top = end.cards[end.cards.len() - 5].y - EYEBROW_H - EYEBROW_GAP;
                let view = end.viewport.expect("Fitur scrolls");
                let s = State { scroll: end.scroll - (view.y - top), ..s };
                let l = layout(Section::Features, &s, &Estimate);
                let (_, items, selected) = l.segmented(Group::RecSources).expect("Sumber suara");
                assert_eq!(selected, i);
                assert_eq!(
                    items.iter().map(|s| s.hit).collect::<Vec<_>>(),
                    REC_CHOICES.map(Hit::RecSources)
                );
                assert_eq!(
                    items.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(),
                    [
                        text(lang, Key::RecSourceMic),
                        text(lang, Key::RecSourceSystem),
                        text(lang, Key::RecSourceBoth)
                    ]
                );
                // Its own five-row card under its label, before "Rekam
                // layar", "Transkrip" and "Pembersih".
                let card = l.cards[l.cards.len() - 5];
                assert!(l.texts.iter().any(|t| t.text == text(lang, Key::RecSettingsTitle).to_uppercase()));
                // The folder shows parent and name, then what it holds, on
                // one line when it fits.
                let said = format!("Audio\\Rapat \u{b7} {}", text(lang, Key::RecSettingsFolderSubs));
                assert!(l.texts.iter().any(|t| t.text == said), "{lang:?} {said}");
                assert_eq!(card.h, 5.0 * ROW_H, "{lang:?}");
                let hits = l.hits();
                let (open, change) = (
                    hits.iter().find(|(h, _)| *h == Hit::RecFolderOpen).expect("Buka").1,
                    hits.iter().find(|(h, _)| *h == Hit::RecFolderChange).expect("Ganti").1,
                );
                assert!(open.right() <= change.x, "Buka left of Ganti");
                assert!(open.y >= card.y + 4.0 * ROW_H && change.bottom() <= card.bottom());
                // The two device rows: a "Ganti" each, named after the
                // source, showing what the state says, between the sources
                // row and the folder row.
                for (i, (source, title, shown)) in [
                    (Source::Mic, Key::RecSourceMic, "Mikrofon A"),
                    (Source::System, Key::RecDeviceFrom, "Speaker B"),
                ]
                .into_iter()
                .enumerate()
                {
                    assert!(l.texts.iter().any(|t| t.text == text(lang, title)), "{lang:?} {i}");
                    assert!(l.texts.iter().any(|t| t.text == shown), "{lang:?} {shown}");
                    let r = hits
                        .iter()
                        .find(|(h, _)| *h == Hit::RecDevice(source))
                        .expect("a Ganti per device row")
                        .1;
                    let top = card.y + (1 + i) as f32 * ROW_H;
                    let bottom = top + ROW_H;
                    assert!(r.y >= top && r.bottom() <= bottom, "{lang:?} {i}");
                    assert!(r.right() <= card.right());
                }
            }
        }
        // No folder chosen: the default's label, and the same subfolders.
        let s = State { scroll: 1e6, ..states()[0].clone() };
        let l = layout(Section::Features, &s, &Estimate);
        let said = format!("{REC_DEFAULT_FOLDER} \u{b7} {}", text(s.lang, Key::RecSettingsFolderSubs));
        assert!(l.texts.iter().any(|t| t.text == said), "{said}");
    }

    #[test]
    fn the_folder_row_breaks_at_its_dot_only_when_one_line_does_not_fit() {
        for lang in [Lang::Id, Lang::En] {
            let sub = text(lang, Key::RecSettingsFolderSubs);
            let short = std::path::PathBuf::from(r"D:\Video\Kerja");
            let long = std::path::PathBuf::from(format!(r"D:\{}", "Rekaman Rapat Mingguan".repeat(8)));
            for (folder, wraps) in [(short, false), (long, true)] {
                let s = State {
                    lang,
                    recording: RecordingPrefs { folder: Some(folder.clone()), ..RecordingPrefs::default() },
                    scroll: 1e6,
                    ..states()[0].clone()
                };
                // Scrolled so the whole card shows.
                let end = layout(Section::Features, &s, &Estimate);
                let top = end.cards[end.cards.len() - 5].y - EYEBROW_H - EYEBROW_GAP;
                let view = end.viewport.expect("Fitur scrolls");
                let s = State { scroll: end.scroll - (view.y - top), ..s };
                let l = layout(Section::Features, &s, &Estimate);
                let card = l.cards[l.cards.len() - 5];
                let label = rec_folder_label(&folder);
                if wraps {
                    assert_eq!(card.h, 4.0 * ROW_H + wrapped_row_h(2), "{lang:?}");
                    assert!(l.texts.iter().any(|t| t.text == label), "{lang:?} first line");
                    assert!(l.texts.iter().any(|t| t.text == sub), "{lang:?} second line");
                } else {
                    assert_eq!(card.h, 5.0 * ROW_H, "{lang:?}");
                    assert!(l.texts.iter().any(|t| t.text == format!("{label} \u{b7} {sub}")), "{lang:?}");
                }
                // The buttons sit in the folder row, whatever its height.
                let open = l.hits().iter().find(|(h, _)| *h == Hit::RecFolderOpen).unwrap().1;
                assert!(open.y >= card.y + 4.0 * ROW_H && open.bottom() <= card.bottom(), "{lang:?}");
            }
        }
    }

    #[test]
    fn the_captions_card_lists_its_three_switches() {
        for lang in [Lang::Id, Lang::En] {
            for (mic, notch, battery) in [(false, false, false), (true, true, true)] {
                let mut s = State {
                    lang,
                    captions: CaptionPrefs {
                        mic,
                        notch,
                        on_battery: battery,
                        ..CaptionPrefs::default()
                    },
                    ..states()[0].clone()
                };
                let top = layout(Section::Features, &s, &Estimate);
                // Right after "Transkrip", before "Pembersih".
                s.scroll = top.cards[top.cards.len() - 2].y - FIRST_CARD_Y;
                let l = layout(Section::Features, &s, &Estimate);
                let card = l.cards[l.cards.len() - 2];
                let hits: Vec<(Hit, Rect)> = l
                    .hits()
                    .into_iter()
                    .filter(|(h, _)| {
                        matches!(h, Hit::CaptionMic | Hit::CaptionNotch | Hit::CaptionBattery)
                    })
                    .collect();
                assert_eq!(
                    hits.iter().map(|(h, _)| *h).collect::<Vec<_>>(),
                    [Hit::CaptionMic, Hit::CaptionNotch, Hit::CaptionBattery],
                    "{lang:?}"
                );
                // One switch per row, inside the card, in order.
                for (i, (_, r)) in hits.iter().enumerate() {
                    let row = card.y + i as f32 * ROW_H;
                    assert!(r.y >= row && r.bottom() <= row + ROW_H, "{lang:?} {i}");
                    assert!(r.right() <= card.right(), "{lang:?} {i}");
                }
                // The three rows, then the line about the model.
                assert!(card.h > 3.0 * ROW_H && card.h < 4.0 * ROW_H, "{lang:?}");
                for key in [
                    Key::CapCardTitle,
                    Key::CapMicRow,
                    Key::CapMicRowDesc,
                    Key::CapNotchRow,
                    Key::CapNotchRowDesc,
                    Key::CapBatteryRow,
                    Key::CapModelNote,
                ] {
                    let want = text(lang, key);
                    assert!(
                        l.texts
                            .iter()
                            .any(|t| t.text == want || t.text == want.to_uppercase()),
                        "{lang:?} {key:?}"
                    );
                }
                let on: Vec<bool> = l
                    .controls
                    .iter()
                    .filter_map(|c| match c {
                        Control::Toggle {
                            hit: Hit::CaptionMic | Hit::CaptionNotch | Hit::CaptionBattery,
                            on,
                            ..
                        } => Some(*on),
                        _ => None,
                    })
                    .collect();
                assert_eq!(on, [mic, notch, battery], "{lang:?}");
            }
        }
    }

    /// A monitor of `w`x`h`, primary or not, for the estimate.
    fn sized(w: i32, h: i32, primary: bool) -> MonitorRow {
        MonitorRow {
            w,
            h,
            rect: crate::arrange::Rect::new(0, 0, w, h),
            ..row(1, 0, primary, "Layar", "p")
        }
    }

    /// Fitur scrolled to the "Rekam layar" card.
    fn screen_layout(s: &State) -> Layout {
        let mut s = s.clone();
        s.scroll = 0.0;
        let top = layout(Section::Features, &s, &Estimate);
        s.scroll = top.cards[top.cards.len() - 4].y - FIRST_CARD_Y;
        layout(Section::Features, &s, &Estimate)
    }

    #[test]
    fn the_screen_card_has_quality_fps_and_the_two_switches_and_no_folder_row() {
        for lang in [Lang::Id, Lang::En] {
            for (i, fps) in VIDEO_FPS_CHOICES.into_iter().enumerate() {
                let s = State {
                    lang,
                    recording: RecordingPrefs {
                        video_fps: fps,
                        ..RecordingPrefs::default()
                    },
                    scroll: 0.0,
                    ..states()[0].clone()
                };
                let l = screen_layout(&s);
                let (_, items, selected) = l.segmented(Group::VideoFps).expect("Gambar per detik");
                assert_eq!(selected, i, "{lang:?} {fps}");
                assert_eq!(
                    items.iter().map(|s| s.hit).collect::<Vec<_>>(),
                    [Hit::VideoFps(30), Hit::VideoFps(60)]
                );
                assert_eq!(
                    items.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(),
                    ["30", "60"]
                );
                // Its own four-row card under its label, right after
                // "Rekaman", before "Transkrip" and "Pembersih".
                let card = l.cards[l.cards.len() - 4];
                assert_eq!(card.h, 4.0 * ROW_H);
                for key in [
                    Key::ScreenSettingsQuality,
                    Key::ScreenSettingsFps,
                    Key::ScreenSettingsFpsDesc,
                ] {
                    assert!(l.texts.iter().any(|t| t.text == text(lang, key)), "{lang:?} {key:?}");
                }
                let title = text(lang, Key::ScreenSettingsTitle).to_uppercase();
                assert!(l.texts.iter().any(|t| t.text == title), "{lang:?}");
                // The frame rate is in row 1, under the quality row.
                for seg in items {
                    assert!(
                        seg.rect.y >= card.y + ROW_H && seg.rect.bottom() <= card.y + 2.0 * ROW_H
                    );
                }
                // The videos go to the Rekaman folder: no folder row, no
                // "Buka" or "Ganti" on this card.
                let hits = l.hits();
                assert!(
                    !hits.iter().any(|(h, r)| {
                        matches!(h, Hit::RecFolderOpen | Hit::RecFolderChange)
                            && r.y < card.bottom()
                            && r.bottom() > card.y
                    }),
                    "{lang:?}"
                );
                // Nothing under the second switch: the card ends there.
                assert!(card.bottom() <= card.y + 4.0 * ROW_H, "{lang:?}");
                // The two switches sit in rows 2 and 3, under the frame rate.
                let toggle = |hit: Hit| {
                    hits.iter().find(|(h, _)| *h == hit).expect("a switch").1
                };
                let (hl, rp) = (toggle(Hit::CursorHighlight), toggle(Hit::ClickRipples));
                assert!(hl.y >= card.y + 2.0 * ROW_H && hl.bottom() <= card.y + 3.0 * ROW_H);
                assert!(rp.y >= card.y + 3.0 * ROW_H && rp.bottom() <= card.y + 4.0 * ROW_H);
                assert!(hl.right() <= card.right() && rp.right() <= card.right());
                for key in [
                    Key::ScreenSettingsHighlight,
                    Key::ScreenSettingsHighlightDesc,
                    Key::ScreenSettingsRipples,
                    Key::ScreenSettingsRipplesDesc,
                ] {
                    assert!(l.texts.iter().any(|t| t.text == text(lang, key)), "{lang:?} {key:?}");
                }
            }
        }
        // 30 selected by default.
        let s = State { scroll: 1e6, ..states()[0].clone() };
        let l = layout(Section::Features, &s, &Estimate);
        assert_eq!(l.segmented(Group::VideoFps).expect("Gambar per detik").2, 0);
    }

    #[test]
    fn the_quality_row_has_four_choices_and_an_estimate() {
        use crate::recorder::prefs::VideoQuality::{Original, P720, P1080, P1440};
        for lang in [Lang::Id, Lang::En] {
            for q in VIDEO_QUALITY_CHOICES {
                let s = State {
                    lang,
                    recording: RecordingPrefs { video_quality: q, ..RecordingPrefs::default() },
                    ..states()[0].clone()
                };
                let l = screen_layout(&s);
                let (_, items, selected) =
                    l.segmented(Group::VideoQuality).expect("Kualitas video");
                assert_eq!(
                    items.iter().map(|s| s.hit).collect::<Vec<_>>(),
                    VIDEO_QUALITY_CHOICES.map(Hit::VideoQuality)
                );
                let original = if lang == Lang::Id { "Asli" } else { "Original" };
                assert_eq!(
                    items.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(),
                    [original, "1440p", "1080p", "720p"]
                );
                assert_eq!(items[selected].hit, Hit::VideoQuality(q), "{lang:?} {q:?}");
                // It is the card's first row.
                let card = l.cards[l.cards.len() - 4];
                for seg in items {
                    assert!(seg.rect.y >= card.y && seg.rect.bottom() <= card.y + ROW_H);
                }
            }
        }
        // The estimate follows the primary monitor, the choice and the rate.
        let line = |monitors: &[MonitorRow], q, fps| {
            let s = State {
                recording: RecordingPrefs {
                    video_quality: q,
                    video_fps: fps,
                    ..RecordingPrefs::default()
                },
                monitors,
                ..states()[0].clone()
            };
            let l = screen_layout(&s);
            let card = l.cards[l.cards.len() - 4];
            let lines = estimate_lines(&l, card);
            assert_eq!(lines.len(), 1, "one line at these sizes");
            lines[0].text.clone()
        };
        let monitors = [sized(1920, 1080, false), sized(2560, 1440, true)];
        assert_eq!(line(&monitors, P1080, 30), "1920×1080 · ± 36 MB/menit");
        assert_eq!(line(&monitors, P720, 30), "1280×720 · ± 17 MB/menit");
        assert_eq!(line(&monitors, P1440, 30), "2560×1440 · ± 64 MB/menit");
        assert_eq!(line(&monitors, Original, 30), "2560×1440 · ± 64 MB/menit");
        assert_eq!(line(&monitors, Original, 60), "2560×1440 · ± 127 MB/menit");
        // No monitor list: a 1920x1080 screen.
        assert_eq!(line(&[], Original, 30), "1920×1080 · ± 36 MB/menit");
        // No primary flag: the first one.
        let none = [sized(1920, 1080, false), sized(2560, 1440, false)];
        assert_eq!(line(&none, Original, 30), "1920×1080 · ± 36 MB/menit");
    }

    /// The quality row's description lines: the `Font::Desc` texts between the
    /// card's top and its first divider.
    fn estimate_lines(l: &Layout, card: Rect) -> Vec<&Text> {
        let end = l.dividers.iter().map(|d| d.y).find(|y| *y > card.y).expect("a divider");
        l.texts
            .iter()
            .filter(|t| t.font == Font::Desc && t.rect.y >= card.y && t.rect.y < end)
            .collect()
    }

    #[test]
    fn the_quality_row_texts_fit_left_of_its_choices() {
        // `layout` is the 720x520 minimum window.
        for lang in [Lang::Id, Lang::En] {
            for (w, h) in [(4096, 2304), (2560, 1440), (1920, 1080)] {
                let monitors = [sized(w, h, true)];
                for fps in VIDEO_FPS_CHOICES {
                    for q in VIDEO_QUALITY_CHOICES {
                        let s = State {
                            lang,
                            recording: RecordingPrefs {
                                video_quality: q,
                                video_fps: fps,
                                ..RecordingPrefs::default()
                            },
                            monitors: &monitors,
                            ..states()[0].clone()
                        };
                        let l = screen_layout(&s);
                        let card = l.cards[l.cards.len() - 4];
                        let tag = format!("{lang:?} {w}x{h} {fps} {q:?}");
                        let (_, items, _) = l.segmented(Group::VideoQuality).expect("Kualitas");
                        let first = items[0].rect.x;
                        let lines = estimate_lines(&l, card);
                        assert!(!lines.is_empty(), "{tag}");
                        for t in lines.iter().copied().chain(l.texts.iter().filter(|t| {
                            t.text == text(lang, Key::ScreenSettingsQuality)
                        })) {
                            let need = Estimate.width(&t.text, t.font);
                            assert!(need <= t.rect.w, "{tag}: {:?} needs {need:.0}, has {:.0}", t.text, t.rect.w);
                            assert!(t.rect.right() <= first, "{tag}: {:?}", t.text);
                        }
                        // The lines read as the estimate and stay inside the row.
                        let said = lines.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ");
                        assert!(said.contains('×') && said.contains("MB/"), "{tag}: {said}");
                        // Wrapped, it breaks at the separator: size, then rate.
                        let texts: Vec<&str> = lines.iter().map(|t| t.text.as_str()).collect();
                        match texts.as_slice() {
                            [one] => assert!(one.contains(" · ± "), "{tag}: {one}"),
                            [size, rate] => {
                                assert!(size.contains('×') && !size.contains(' '), "{tag}: {size}");
                                assert!(rate.starts_with("± ") && rate.contains(" MB/"), "{tag}: {rate}");
                            }
                            _ => panic!("{tag}: {texts:?}"),
                        }
                        if (lang, w, fps, q) == (Lang::En, 2560, 60, VideoQuality::Original) {
                            assert_eq!(texts, ["2560×1440", "± 127 MB/min"], "{tag}");
                        }
                        let row_h = wrapped_row_h(lines.len());
                        assert_eq!(card.h, 3.0 * ROW_H + row_h, "{tag}");
                        for t in &lines {
                            assert!(t.rect.bottom() <= card.y + row_h, "{tag}: {:?}", t.text);
                        }
                        // Every control stays inside the card; the quality
                        // choices are centred on their (taller) row.
                        for (hit, rect) in l.hits() {
                            if matches!(
                                hit,
                                Hit::VideoQuality(_)
                                    | Hit::VideoFps(_)
                                    | Hit::CursorHighlight
                                    | Hit::ClickRipples
                            ) {
                                assert!(
                                    rect.x >= card.x
                                        && rect.right() <= card.right()
                                        && rect.y >= card.y
                                        && rect.bottom() <= card.bottom(),
                                    "{tag}: {hit:?}"
                                );
                            }
                        }
                        let seg = items[0].rect;
                        assert!(seg.y >= card.y && seg.bottom() <= card.y + row_h, "{tag}");
                        // The rows after it follow it down.
                        let hits = l.hits();
                        let fps_seg = hits.iter().find(|(h, _)| *h == Hit::VideoFps(30)).unwrap().1;
                        assert!(
                            fps_seg.y >= card.y + row_h && fps_seg.bottom() <= card.y + row_h + ROW_H,
                            "{tag}"
                        );
                        let ripples = hits.iter().find(|(h, _)| *h == Hit::ClickRipples).unwrap().1;
                        assert!(ripples.y >= card.y + row_h + 2.0 * ROW_H, "{tag}");
                    }
                }
            }
        }
        // A short line stays one line; the owner's 1440p at 60 fps in English wraps.
        let one = |lang, w, h, fps, q| {
            let monitors = [sized(w, h, true)];
            let s = State {
                lang,
                recording: RecordingPrefs {
                    video_quality: q,
                    video_fps: fps,
                    ..RecordingPrefs::default()
                },
                monitors: &monitors,
                ..states()[0].clone()
            };
            let l = screen_layout(&s);
            let card = l.cards[l.cards.len() - 4];
            (estimate_lines(&l, card).len(), card.h)
        };
        use crate::recorder::prefs::VideoQuality::{Original, P1080};
        assert_eq!(one(Lang::En, 2560, 1440, 30, P1080), (1, 4.0 * ROW_H));
        assert_eq!(one(Lang::Id, 1920, 1080, 30, Original), (1, 4.0 * ROW_H));
        let (lines, h) = one(Lang::En, 2560, 1440, 60, Original);
        assert_eq!((lines, h), (2, 3.0 * ROW_H + wrapped_row_h(2)));
    }

    /// Fitur laid out with the Transkrip card in `view`.
    fn tr_layout(lang: Lang, view: TranscriptView, choose: bool) -> Layout {
        let s = State {
            lang,
            transcript: view,
            transcript_choose: choose,
            ..states()[0].clone()
        };
        layout(Section::Features, &s, &Estimate)
    }

    /// The card's clickable hits, scrolled or not (the viewport is ignored).
    fn tr_hits(l: &Layout) -> Vec<Hit> {
        l.controls
            .iter()
            .flat_map(Control::hits)
            .map(|(h, _)| h)
            .filter(|h| {
                matches!(
                    h,
                    Hit::TranscriptEnabled
                        | Hit::TranscriptOfferDownload
                        | Hit::TranscriptOfferOther
                        | Hit::TranscriptModel(_)
                        | Hit::TranscriptDownload(_)
                        | Hit::TranscriptCancel
                        | Hit::TranscriptDelete(_)
                        | Hit::TranscriptLang(_)
                        | Hit::TranscriptAuto
                        | Hit::TranscriptFolder
                )
            })
            .collect()
    }

    fn tr_button(l: &Layout, hit: Hit) -> Option<&Button> {
        l.controls.iter().find_map(|c| match c {
            Control::Button(b) if b.hit == hit => Some(b),
            _ => None,
        })
    }

    #[test]
    fn the_armed_delete_says_sure_in_red() {
        use Hit::TranscriptDelete;
        for lang in [Lang::Id, Lang::En] {
            let both = TranscriptView { installed: [true, true], engine_installed: true, ..tr_on() };
            let at = |view: TranscriptView, armed: Option<usize>| {
                let s = State { lang, transcript: view, transcript_confirm: armed, ..states()[0].clone() };
                layout(Section::Features, &s, &Estimate)
            };
            let calm = at(both.clone(), None);
            let armed = at(both.clone(), Some(0));
            let sure = tr_button(&armed, TranscriptDelete(0)).unwrap();
            assert_eq!(sure.label, text(lang, Key::ConfirmShort)); // "Yakin?" / "Sure?"
            assert_eq!(sure.kind, ButtonKind::Confirm);
            assert!(sure.enabled);
            // Same place and width as "Hapus": nothing moves.
            assert_eq!(sure.rect, tr_button(&calm, TranscriptDelete(0)).unwrap().rect);
            let other = tr_button(&armed, TranscriptDelete(1)).unwrap();
            assert_eq!((other.label.as_str(), other.kind), (text(lang, Key::TrDelete), ButtonKind::Secondary));
            // A model in use is never armed.
            let busy = at(TranscriptView { in_use: Some(0), ..both }, Some(0));
            let off = tr_button(&busy, TranscriptDelete(0)).unwrap();
            assert_eq!((off.label.as_str(), off.kind, off.enabled), (text(lang, Key::TrDelete), ButtonKind::Secondary, false));
        }
    }

    fn tr_on() -> TranscriptView {
        TranscriptView {
            prefs: TranscriptPrefs {
                enabled: true,
                ..TranscriptPrefs::default()
            },
            gpu: true,
            ..TranscriptView::default()
        }
    }

    const TR_LANGS: [Hit; 3] = [
        Hit::TranscriptLang(TrLang::Id),
        Hit::TranscriptLang(TrLang::En),
        Hit::TranscriptLang(TrLang::Auto),
    ];

    #[test]
    fn the_transcript_card_rows_follow_its_state() {
        use Hit::{
            TranscriptAuto, TranscriptCancel, TranscriptDelete, TranscriptDownload, TranscriptEnabled,
            TranscriptFolder, TranscriptModel, TranscriptOfferDownload, TranscriptOfferOther,
        };
        for lang in [Lang::Id, Lang::En] {
            // Off: the switch only, in its own titled card before Pembersih.
            let l = tr_layout(lang, TranscriptView::default(), false);
            assert_eq!(tr_hits(&l), [TranscriptEnabled], "{lang:?}");
            let title = text(lang, Key::TrCardTitle).to_uppercase();
            assert!(l.texts.iter().any(|t| t.text == title));
            assert!(l.texts.iter().any(|t| t.text == text(lang, Key::TrEnable)));
            assert!(l.cards[l.cards.len() - 3].h < ROW_H + 2.0 * DESC_LINE_H);

            // On, nothing installed: the offer, Bahasa, auto greyed, footer.
            let l = tr_layout(lang, tr_on(), false);
            let mut want = vec![TranscriptEnabled, TranscriptOfferDownload, TranscriptOfferOther];
            want.extend(TR_LANGS);
            want.push(TranscriptFolder);
            assert_eq!(tr_hits(&l), want, "{lang:?} offer");
            let (get, other) = (
                tr_button(&l, TranscriptOfferDownload).unwrap(),
                tr_button(&l, TranscriptOfferOther).unwrap(),
            );
            assert_eq!((get.kind, other.kind), (ButtonKind::Primary, ButtonKind::Secondary));
            assert_eq!(get.label, text(lang, Key::TrDownload));
            assert_eq!(other.label, text(lang, Key::TrOther));
            assert!(l.texts.iter().any(|t| t.text == text(lang, Key::TrAuto)));
            assert!(l.texts.iter().any(|t| t.text == text(lang, Key::TrLanguage)));
            assert!(!l.texts.iter().any(|t| t.tone == Tone::Bad), "{lang:?}: no error yet");

            // The first download failed: the offer stays (Unduh tries again)
            // and says why under its question, in the error colour.
            let failed = TranscriptView {
                download_error: Some((0, text(lang, Key::TrWhyNoNetwork).to_owned())),
                ..tr_on()
            };
            let l = tr_layout(lang, failed, false);
            let mut want = vec![TranscriptEnabled, TranscriptOfferDownload, TranscriptOfferOther];
            want.extend(TR_LANGS);
            want.push(TranscriptFolder);
            assert_eq!(tr_hits(&l), want, "{lang:?} failed offer");
            let why = text(lang, Key::TrWhyNoNetwork);
            let why = l.texts.iter().find(|t| t.text == why).expect("the reason");
            assert_eq!(why.tone, Tone::Bad);
            let offer = tr_offer(lang, MODELS[0].name, 555, 19);
            let question = l
                .texts
                .iter()
                .filter(|t| t.font == Font::Label && offer.contains(t.text.as_str()))
                .map(|t| t.rect.bottom())
                .fold(0.0, f32::max);
            let get = tr_button(&l, TranscriptOfferDownload).unwrap();
            assert!(question > 0.0 && why.rect.y >= question && why.rect.bottom() <= get.rect.y);

            // "Pilih model lain", or the engine already there: the list, a
            // row per model with Unduh.
            let engine = TranscriptView {
                engine_installed: true,
                ..tr_on()
            };
            for (view, choose) in [(tr_on(), true), (engine, false)] {
                let l = tr_layout(lang, view, choose);
                let mut want = vec![
                    TranscriptEnabled,
                    TranscriptDownload(0),
                    TranscriptModel(0),
                    TranscriptDownload(1),
                    TranscriptModel(1),
                ];
                want.extend(TR_LANGS);
                want.push(TranscriptFolder);
                assert_eq!(tr_hits(&l), want, "{lang:?} list");
                for m in MODELS {
                    assert!(l.texts.iter().any(|t| t.text == m.name), "{}", m.name);
                }
                // The suggested model (turbo with a GPU) carries the tag, on
                // its name's line.
                assert_eq!(l.tags.len(), 1);
                assert_eq!(l.tags[0].text, text(lang, Key::TrSuggested));
                let turbo = l.texts.iter().find(|t| t.text == MODELS[0].name).unwrap();
                let mid = |r: Rect| r.y + r.h / 2.0;
                assert!((mid(l.tags[0].rect) - mid(turbo.rect)).abs() < 1.0);
                for size in ["536 MB", "172 MB"] {
                    assert!(l.texts.iter().any(|t| t.text == size), "{size}");
                }
                for key in [Key::TrNoteTurbo, Key::TrNoteSmall] {
                    let first = text(lang, key).split_whitespace().next().unwrap();
                    assert!(l.texts.iter().any(|t| t.text.starts_with(first)), "{key:?}");
                }
            }
            // A download running shows the list too, with Batal.
            let downloading = TranscriptView {
                download: Some((1, Progress { done: 0, total: 191_000_000 })),
                ..tr_on()
            };
            let l = tr_layout(lang, downloading, false);
            assert!(tr_hits(&l).contains(&TranscriptCancel), "{lang:?}");

            // Installed: Terpasang with Hapus; the other one can be fetched;
            // auto takes clicks.
            let installed = TranscriptView {
                installed: [true, false],
                engine_installed: true,
                ..tr_on()
            };
            let l = tr_layout(lang, installed, false);
            let mut want = vec![
                TranscriptEnabled,
                TranscriptDelete(0),
                TranscriptModel(0),
                TranscriptDownload(1),
                TranscriptModel(1),
            ];
            want.extend(TR_LANGS);
            want.extend([TranscriptAuto, TranscriptFolder]);
            assert_eq!(tr_hits(&l), want, "{lang:?} installed");
            assert!(l.texts.iter().any(|t| t.text == text(lang, Key::TrInstalled)));
            let delete = tr_button(&l, TranscriptDelete(0)).unwrap();
            assert_eq!(delete.label, text(lang, Key::TrDelete));
            // The radio of the active model (turbo, the default here) is on.
            let on: Vec<bool> = l
                .controls
                .iter()
                .filter_map(|c| match c {
                    Control::Radio {
                        hit: Some(Hit::TranscriptModel(_)),
                        selected,
                        ..
                    } => Some(*selected),
                    _ => None,
                })
                .collect();
            assert_eq!(on, [true, false]);

            // The footer: where it runs and the space used, and Buka folder.
            let gpu = TranscriptView {
                used_bytes: 610_000_000,
                ..tr_on()
            };
            let cpu = TranscriptView {
                gpu: false,
                ..gpu.clone()
            };
            for (view, key) in [(gpu, Key::TrWhereGpu), (cpu, Key::TrWhereCpu)] {
                let l = tr_layout(lang, view, false);
                let line = format!("{} \u{b7} {}", text(lang, key), tr_used(lang, 610));
                assert!(l.texts.iter().any(|t| t.text == line), "{line}");
                let open = tr_button(&l, TranscriptFolder).unwrap();
                assert_eq!(open.label, text(lang, Key::RecOpenFolder));
            }

            // A failed download says why under the name, and a problem shows
            // in the error colour above the footer.
            let failed = TranscriptView {
                engine_installed: true,
                download_error: Some((1, text(lang, Key::TrWhyNoNetwork).to_owned())),
                problem: Some(text(lang, Key::TrWhyDiskFull).to_owned()),
                ..tr_on()
            };
            let l = tr_layout(lang, failed, false);
            let why = text(lang, Key::TrWhyNoNetwork);
            let why = l.texts.iter().find(|t| t.text == why).unwrap();
            assert_eq!(why.tone, Tone::Bad);
            let small = l.texts.iter().find(|t| t.text == MODELS[1].name).unwrap();
            assert!(why.rect.y > small.rect.y && why.rect.y < small.rect.bottom() + 20.0);
            let problem = text(lang, Key::TrWhyDiskFull);
            let problem = l.texts.iter().find(|t| t.text == problem).unwrap();
            assert_eq!(problem.tone, Tone::Bad);
            let folder = tr_button(&l, TranscriptFolder).unwrap();
            assert!(problem.rect.bottom() <= folder.rect.y);
        }
    }

    #[test]
    fn the_offer_names_the_real_sizes() {
        assert_eq!(
            tr_offer(Lang::Id, "Whisper large-v3-turbo", 555, 19),
            "Unduh Whisper large-v3-turbo (555 MB, termasuk mesin 19 MB)?"
        );
        assert_eq!(
            tr_offer(Lang::En, "Whisper small", 191, 19),
            "Download Whisper small (191 MB, including the 19 MB engine)?"
        );
        assert_eq!(offer_mb(&MODELS[0]), (555, 19));
        assert_eq!(offer_mb(&MODELS[1]), (191, 19));
        // A model chosen earlier is the one offered, whatever the GPU.
        let saved = TranscriptView {
            prefs: TranscriptPrefs {
                model: Some("whisper-small".into()),
                ..tr_on().prefs
            },
            ..tr_on()
        };
        let l = tr_layout(Lang::Id, saved, false);
        let offer = tr_offer(Lang::Id, "Whisper small", 191, 19);
        let shown: Vec<&str> = l
            .texts
            .iter()
            .filter(|t| t.font == Font::Label && offer.contains(t.text.as_str()))
            .map(|t| t.text.as_str())
            .collect();
        assert_eq!(shown.join(" "), offer);
        // Each model's note goes by its key.
        assert_eq!(tr_note_key(&MODELS[0]), Key::TrNoteTurbo);
        assert_eq!(tr_note_key(&MODELS[1]), Key::TrNoteSmall);
        // The card offers the model for this PC, with its real sum.
        for (gpu, model, total) in [(true, &MODELS[0], 555), (false, &MODELS[1], 191)] {
            let view = TranscriptView { gpu, ..tr_on() };
            let l = tr_layout(Lang::Id, view, false);
            let offer = tr_offer(Lang::Id, model.name, total, 19);
            let shown: Vec<&str> = l
                .texts
                .iter()
                .filter(|t| t.font == Font::Label && offer.contains(t.text.as_str()))
                .map(|t| t.text.as_str())
                .collect();
            assert_eq!(shown.join(" "), offer, "{gpu}");
        }
    }

    #[test]
    fn delete_is_off_for_the_model_in_use() {
        let view = TranscriptView {
            installed: [true, true],
            engine_installed: true,
            in_use: Some(0),
            ..tr_on()
        };
        for lang in [Lang::Id, Lang::En] {
            let l = tr_layout(lang, view.clone(), false);
            let hits = tr_hits(&l);
            assert!(!hits.contains(&Hit::TranscriptDelete(0)));
            assert!(hits.contains(&Hit::TranscriptDelete(1)));
            assert!(!tr_button(&l, Hit::TranscriptDelete(0)).unwrap().enabled);
            assert!(l.texts.iter().any(|t| t.text == text(lang, Key::TrInUse)));
            let installed = text(lang, Key::TrInstalled);
            assert_eq!(l.texts.iter().filter(|t| t.text == installed).count(), 1);
        }
    }

    #[test]
    fn a_model_without_the_engine_offers_unduh_not_hapus() {
        let view = TranscriptView {
            installed: [false, true],
            engine_installed: false,
            ..tr_on()
        };
        assert!(!tr_installed(&view, 1));
        for lang in [Lang::Id, Lang::En] {
            let l = tr_layout(lang, view.clone(), false);
            let hits = tr_hits(&l);
            // The rows show (not the first-time offer), the model's row with Unduh.
            assert!(hits.contains(&Hit::TranscriptModel(1)));
            assert!(tr_button(&l, Hit::TranscriptDownload(1)).unwrap().enabled);
            assert!(tr_button(&l, Hit::TranscriptDelete(1)).is_none());
            assert!(!l.texts.iter().any(|t| t.text == text(lang, Key::TrInstalled)));
        }
        // With the engine back, it is installed again.
        let back = TranscriptView {
            engine_installed: true,
            ..view
        };
        assert!(tr_installed(&back, 1));
        let l = tr_layout(Lang::Id, back, false);
        assert!(tr_button(&l, Hit::TranscriptDelete(1)).is_some());
    }

    #[test]
    fn other_downloads_wait_for_the_running_one() {
        let view = TranscriptView {
            download: Some((1, Progress { done: 10_000_000, total: 191_000_000 })),
            ..tr_on()
        };
        let l = tr_layout(Lang::Id, view, false);
        let hits = tr_hits(&l);
        assert!(!hits.contains(&Hit::TranscriptDownload(0)));
        assert!(!tr_button(&l, Hit::TranscriptDownload(0)).unwrap().enabled);
        assert!(tr_button(&l, Hit::TranscriptDownload(1)).is_none());
        assert!(hits.contains(&Hit::TranscriptCancel));
        // Picking a model still works while one downloads.
        assert!(hits.contains(&Hit::TranscriptModel(0)) && hits.contains(&Hit::TranscriptModel(1)));
    }

    #[test]
    fn auto_is_greyed_when_off_or_without_a_model() {
        let off = TranscriptView::default();
        assert_eq!(auto_row(&off), (false, Key::TrAutoNeedsOn));
        let installed_off = TranscriptView {
            installed: [false, true],
            ..TranscriptView::default()
        };
        assert_eq!(auto_row(&installed_off), (false, Key::TrAutoNeedsOn));
        assert_eq!(auto_row(&tr_on()), (false, Key::TrAutoNeedsModel));
        let ready = TranscriptView {
            installed: [false, true],
            engine_installed: true,
            ..tr_on()
        };
        assert_eq!(auto_row(&ready), (true, Key::TrAutoDesc));
        let no_engine = TranscriptView {
            engine_installed: false,
            ..ready.clone()
        };
        assert_eq!(auto_row(&no_engine), (false, Key::TrAutoNeedsModel));
        // In the card: faded with its note, or on with its description.
        for (view, enabled, key) in [
            (tr_on(), false, Key::TrAutoNeedsModel),
            (ready, true, Key::TrAutoDesc),
        ] {
            let l = tr_layout(Lang::Id, view, false);
            let toggle = l.controls.iter().find_map(|c| match c {
                Control::Toggle {
                    hit: Hit::TranscriptAuto,
                    enabled,
                    on,
                    ..
                } => Some((*enabled, *on)),
                _ => None,
            });
            assert_eq!(toggle, Some((enabled, true)));
            assert!(l.texts.iter().any(|t| t.text == text(Lang::Id, key)), "{key:?}");
        }
    }

    #[test]
    fn a_download_shows_its_progress_and_cancel() {
        let view = TranscriptView {
            download: Some((0, Progress { done: 220_000_000, total: 555_360_000 })),
            ..tr_on()
        };
        assert_eq!(tr_progress(220, 555), "220 / 555 MB");
        for lang in [Lang::Id, Lang::En] {
            let l = tr_layout(lang, view.clone(), false);
            assert!(l.texts.iter().any(|t| t.text == "220 / 555 MB"), "{lang:?}");
            let cancel = tr_button(&l, Hit::TranscriptCancel).unwrap();
            assert_eq!(cancel.label, text(lang, Key::TrCancel));
            assert!(cancel.enabled);
            assert_eq!(l.bars.len(), 1);
            let bar = l.bars[0];
            assert_eq!(bar.rect.h, 3.0);
            assert!((bar.fill - 220.0 / 555.36).abs() < 0.001, "{}", bar.fill);
            // Under turbo's name, not in the other row, left of the buttons.
            let turbo = l.texts.iter().find(|t| t.text == MODELS[0].name).unwrap();
            let small = l.texts.iter().find(|t| t.text == MODELS[1].name).unwrap();
            assert!(bar.rect.y > turbo.rect.bottom() && bar.rect.bottom() < small.rect.y);
            assert!(bar.rect.right() < cancel.rect.x);
        }
    }

    #[test]
    fn the_transcript_card_can_be_scrolled_to() {
        let eyebrow_y = |l: &Layout| {
            let title = text(Lang::Id, Key::TrCardTitle).to_uppercase();
            l.texts.iter().find(|t| t.text == title).unwrap().rect.y
        };
        let installed = TranscriptView {
            installed: [true, true],
            engine_installed: true,
            ..tr_on()
        };
        let top = tr_layout(Lang::Id, installed.clone(), false);
        let scroll = card_scroll(&top, CardId::Transcript);
        assert!(scroll > 0.0 && scroll < top.scroll_max, "{scroll} of {}", top.scroll_max);
        let s = State {
            transcript: installed,
            scroll,
            ..states()[0].clone()
        };
        let l = layout(Section::Features, &s, &Estimate);
        assert!((eyebrow_y(&l) - FIRST_CARD_Y).abs() < 0.01, "{}", eyebrow_y(&l));
        assert_eq!(card_scroll(&l, CardId::Transcript), scroll, "the same from any scroll");
        assert_eq!(l.card_tops.len(), 1);
        assert!((l.card_tops[0].1 - FIRST_CARD_Y).abs() < 0.01);
        // Off, the card is short: in a window where the cards under it fit,
        // the end of the section stops the scroll.
        let off = State {
            transcript: TranscriptView::default(),
            ..states()[0].clone()
        };
        let off = layout_in(Section::Features, &off, &Estimate, (CLIENT_W, 600.0));
        assert!(off.scroll_max > 0.0);
        assert_eq!(card_scroll(&off, CardId::Transcript), off.scroll_max);
        // Not on this page: nothing to scroll to.
        let general = layout(Section::General, &states()[0], &Estimate);
        assert_eq!(card_scroll(&general, CardId::Transcript), 0.0);
    }

    #[test]
    fn a_device_row_names_the_choice_or_follows_windows_with_the_default() {
        assert_eq!(
            rec_device_label(Lang::Id, false, None, Some("Speakers")),
            "Ikuti Windows (Speakers)"
        );
        assert_eq!(
            rec_device_label(Lang::En, false, None, Some("Speakers")),
            "Follow Windows (Speakers)"
        );
        assert_eq!(rec_device_label(Lang::En, false, None, None), "Follow Windows");
        assert_eq!(rec_device_label(Lang::Id, true, Some("Headset"), Some("Speakers")), "Headset");
        // A chosen device Windows no longer knows says so, not "Ikuti Windows".
        assert_eq!(rec_device_label(Lang::Id, true, None, Some("Speakers")), "Perangkat tidak ada");
        assert_eq!(rec_device_label(Lang::En, true, None, None), "Device not found");
    }

    #[test]
    fn the_devices_card_is_one_row_with_the_notice_toggle_and_no_divider() {
        for lang in [Lang::Id, Lang::En] {
            for on in [true, false] {
                let mut s = State {
                    lang,
                    device_notices: on,
                    ..states()[0].clone()
                };
                // Scrolled so the card shows (the cards after it are taller
                // than the window).
                let top = layout(Section::Features, &s, &Estimate);
                s.scroll = top.cards[top.cards.len() - 6].y - FIRST_CARD_Y;
                let l = layout(Section::Features, &s, &Estimate);
                // Its own card under its label, before "Rekaman",
                // "Rekam layar", "Transkrip" and "Pembersih": one row.
                let card = l.cards[l.cards.len() - 6];
                assert_eq!(card.h, ROW_H);
                assert!(
                    l.texts
                        .iter()
                        .any(|t| t.text == text(lang, Key::PageDevices).to_uppercase())
                );
                for key in [Key::DeviceNotices, Key::DeviceNoticesDesc] {
                    assert!(l.texts.iter().any(|t| t.text == text(lang, key)), "{key:?}");
                }
                let toggle = l.controls.iter().find_map(|c| match c {
                    Control::Toggle {
                        hit: Hit::DeviceNotices,
                        on,
                        rect,
                        ..
                    } => Some((*on, *rect)),
                    _ => None,
                });
                let (shown_on, rect) = toggle.expect("the notices toggle");
                assert_eq!(shown_on, on);
                assert!(rect.y >= card.y && rect.bottom() <= card.bottom());
                assert_eq!(
                    l.hit(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0),
                    Some(Hit::DeviceNotices)
                );
                // No hotkey control and no divider inside the card.
                assert!(!l.hits().iter().any(|(h, r)| matches!(
                    h,
                    Hit::HotkeyField(_) | Hit::HotkeyReset(_)
                ) && inside(*r, card)));
                let dividers = l
                    .dividers
                    .iter()
                    .filter(|d| d.y >= card.y - 1.0 && d.y <= card.bottom() + 1.0)
                    .count();
                assert_eq!(dividers, 0, "{lang:?}");
            }
        }
    }

    fn susun_state(templates: usize, saved: usize) -> State<'static> {
        let node = crate::arrange::BuiltIn::Main2.node();
        let mut arrange = ArrangeSettings::default();
        for i in 0..templates {
            arrange.templates.push(
                crate::arrange::CustomTemplate::new(
                    &format!("t{i}"),
                    &format!("T{i}"),
                    node.clone(),
                )
                .unwrap(),
            );
        }
        for i in 0..saved {
            arrange.saved.push(
                crate::arrange::SavedArrangement::new(
                    &format!("S{i}"),
                    crate::arrange::LayoutRef::BuiltIn(crate::arrange::BuiltIn::Cols2),
                    crate::arrange::SavedMonitor {
                        device: "D".into(),
                        rect: crate::arrange::Rect::new(0, 0, 10, 10),
                    },
                    vec![None, None],
                )
                .unwrap(),
            );
        }
        State {
            arrange,
            scroll: 0.0,
            ..states()[0].clone()
        }
    }

    #[test]
    fn fitur_has_a_titled_susun_card_that_opens_with_the_gap() {
        for lang in [Lang::Id, Lang::En] {
            for (templates, saved) in [(0, 0), (2, 3)] {
                let mut s = susun_state(templates, saved);
                s.lang = lang;
                s.scroll = 1e6;
                let l = layout(Section::Features, &s, &Estimate);
                assert!(
                    l.texts
                        .iter()
                        .any(|t| t.text == text(lang, Key::PageArrange).to_uppercase()),
                    "the eyebrow"
                );
                // The card: the gap, the templates' title row, the templates,
                // the saved title row and the saved (an empty list keeps one
                // row for its note).
                let rows = 1 + 1 + templates.max(1) + 1 + saved.max(1);
                let card = l
                    .cards
                    .iter()
                    .copied()
                    .find(|c| (c.h - rows as f32 * ROW_H).abs() < 0.01)
                    .expect("the Susun card");
                // The gap row is the first row, with nothing above it: no
                // hotkey control, no divider on its top edge.
                let gap = l
                    .controls
                    .iter()
                    .find_map(|c| match c {
                        Control::Slider {
                            id: SliderId::ArrangeGap,
                            track,
                            ..
                        } => Some(*track),
                        _ => None,
                    })
                    .expect("the gap slider");
                assert!(
                    gap.y >= card.y && gap.bottom() <= card.y + ROW_H,
                    "{lang:?}"
                );
                assert!(
                    l.hits()
                        .iter()
                        .all(|(h, _)| !matches!(h, Hit::HotkeyField(_) | Hit::HotkeyReset(_)))
                );
                assert!(
                    l.dividers.iter().all(|d| (d.y + 0.5 - card.y).abs() > 0.01),
                    "no divider on the card's top edge"
                );
                // The first divider in the card is above the templates' title.
                let first = l
                    .dividers
                    .iter()
                    .filter(|d| d.y > card.y && d.y < card.bottom())
                    .map(|d| d.y + 0.5)
                    .fold(f32::MAX, f32::min);
                assert!((first - (card.y + ROW_H)).abs() < 0.01, "{lang:?}");
            }
        }
        assert_eq!(SliderId::ArrangeGap.range(), (0, 24));
    }

    #[test]
    fn the_gap_slider_shows_pixels_and_follows_the_setting() {
        let mut s = susun_state(0, 0);
        s.arrange.gap = 16;
        s.scroll = 1e6;
        let l = layout(Section::Features, &s, &Estimate);
        assert!(l.texts.iter().any(|t| t.text == "16 px"));
        let value = l.controls.iter().find_map(|c| match c {
            Control::Slider {
                id: SliderId::ArrangeGap,
                value,
                ..
            } => Some(*value),
            _ => None,
        });
        assert_eq!(value, Some(16));
    }

    #[test]
    fn susun_lists_each_template_and_saved_arrangement_with_its_buttons() {
        let mut s = susun_state(2, 3);
        s.scroll = 1e6;
        let l = layout(Section::Features, &s, &Estimate);
        let all = buttons_of(&l);
        for i in 0..2 {
            assert!(button(&all, Hit::ArrangeTemplateEdit(i)).2);
            assert!(button(&all, Hit::ArrangeTemplateDelete(i)).2);
        }
        for i in 0..3 {
            assert!(button(&all, Hit::ArrangeSavedRename(i)).2);
            assert!(button(&all, Hit::ArrangeSavedDelete(i)).2);
        }
        assert!(all.iter().all(|b| b.0 != Hit::ArrangeTemplateEdit(2)));
        // One miniature per row.
        let minis = l
            .controls
            .iter()
            .filter(|c| matches!(c, Control::Mini { canvas: false, .. }))
            .count();
        assert_eq!(minis, 5);
        assert!(button(&all, Hit::ArrangeTemplateNew).2, "room for more");
    }

    #[test]
    fn the_new_template_button_is_off_at_twelve_and_says_so() {
        for lang in [Lang::Id, Lang::En] {
            let mut s = susun_state(12, 0);
            s.lang = lang;
            s.scroll = 1e6;
            let l = layout(Section::Features, &s, &Estimate);
            let all = buttons_of(&l);
            assert!(!button(&all, Hit::ArrangeTemplateNew).2);
            assert!(
                l.texts
                    .iter()
                    .any(|t| t.text == text(lang, Key::ArrangeTemplatesFull))
            );
        }
    }

    #[test]
    fn fitur_with_the_susun_card_still_scrolls_to_its_end_and_fits() {
        for (templates, saved) in [(0, 0), (12, 12)] {
            let mut s = susun_state(templates, saved);
            s.scroll = f32::MAX;
            let l = layout(Section::Features, &s, &Estimate);
            let view = l.viewport.expect("Fitur scrolls");
            assert!(l.scroll_max > 0.0 && l.scroll <= l.scroll_max);
            let last = l.cards.last().expect("a card");
            assert!(last.bottom() <= view.bottom() + 0.5, "the end is reachable");
            for c in &l.controls {
                let b = c.bounds();
                assert!(b.x >= CONTENT_X - 1.0 && b.right() <= CONTENT_X + CONTENT_W + 1.0);
            }
        }
    }

    fn editor_state(
        root: crate::arrange::Node,
        selected: usize,
        name: bool,
        rename: bool,
    ) -> State<'static> {
        State {
            arrange_edit: Some(EditView {
                rename,
                root,
                selected,
                name_ok: name,
            }),
            ..susun_state(1, 1)
        }
    }

    #[test]
    fn the_editor_has_a_sixteen_nine_canvas_and_its_buttons() {
        let one = crate::arrange::Node::Leaf;
        let l = layout(
            Section::Features,
            &editor_state(one, 0, false, false),
            &Estimate,
        );
        let canvas = l.canvas.expect("a canvas");
        assert!((canvas.w / canvas.h - 16.0 / 9.0).abs() < 0.02);
        assert!(l.fields.iter().any(|(f, _)| *f == Field::TileName), "Nama");
        let all = buttons_of(&l);
        // One tile: both splits are fine, merge is not; no name: no Simpan.
        assert!(button(&all, Hit::ArrangeSplit(Dir::Cols)).2);
        assert!(button(&all, Hit::ArrangeSplit(Dir::Rows)).2);
        assert!(!button(&all, Hit::ArrangeMerge).2, "disabled with one tile");
        assert!(!button(&all, Hit::ArrangeEditorSave).2, "no valid name");
        assert!(button(&all, Hit::ArrangeEditorCancel).2);
        // The rest of Fitur is not there while it is open.
        assert!(l.segmented(Group::Shell).is_none());
        // With a name: Simpan is on.
        let l = layout(
            Section::Features,
            &editor_state(crate::arrange::Node::Leaf, 0, true, false),
            &Estimate,
        );
        assert!(button(&buttons_of(&l), Hit::ArrangeEditorSave).2);
    }

    #[test]
    fn the_editor_disables_a_split_the_model_refuses_and_merge_needs_two_tiles() {
        // Six tiles: no split at all.
        let mut full = crate::arrange::Node::Leaf;
        for _ in 0..5 {
            let at = (0..full.leaves())
                .find(|i| full.clone().split(*i, Dir::Rows) || full.clone().split(*i, Dir::Cols));
            let at = at.expect("room for another");
            let dir = if full.clone().split(at, Dir::Rows) {
                Dir::Rows
            } else {
                Dir::Cols
            };
            full.split(at, dir);
        }
        assert_eq!(full.leaves(), 6);
        let l = layout(
            Section::Features,
            &editor_state(full, 0, true, false),
            &Estimate,
        );
        let all = buttons_of(&l);
        assert!(!button(&all, Hit::ArrangeSplit(Dir::Cols)).2);
        assert!(!button(&all, Hit::ArrangeSplit(Dir::Rows)).2);
        assert!(button(&all, Hit::ArrangeMerge).2);
        // A tile 0.25 wide cannot be split side by side, only top to bottom.
        let mut narrow = crate::arrange::Node::Leaf;
        narrow.split(0, Dir::Cols);
        narrow.split(0, Dir::Cols);
        let l = layout(
            Section::Features,
            &editor_state(narrow, 0, true, false),
            &Estimate,
        );
        let all = buttons_of(&l);
        assert!(!button(&all, Hit::ArrangeSplit(Dir::Cols)).2);
        assert!(button(&all, Hit::ArrangeSplit(Dir::Rows)).2);
    }

    #[test]
    fn renaming_shows_only_the_name_field() {
        let l = layout(
            Section::Features,
            &editor_state(crate::arrange::Node::Leaf, 0, true, true),
            &Estimate,
        );
        assert!(l.canvas.is_none());
        assert!(l.fields.iter().any(|(f, _)| *f == Field::TileName));
        let all = buttons_of(&l);
        assert!(
            all.iter()
                .all(|b| !matches!(b.0, Hit::ArrangeSplit(_) | Hit::ArrangeMerge))
        );
        assert!(button(&all, Hit::ArrangeEditorSave).2);
    }

    #[test]
    fn a_press_on_the_canvas_takes_a_divider_near_it_else_the_tile() {
        let canvas = Rect {
            x: 100.0,
            y: 50.0,
            w: 320.0,
            h: 180.0,
        };
        let mut root = crate::arrange::Node::Leaf;
        root.split(0, Dir::Cols);
        // The divider is at the middle: x = 100 + 160.
        assert_eq!(
            canvas_press(&root, canvas, 262.0, 100.0),
            Some(CanvasPress::Divider(vec![]))
        );
        assert_eq!(
            canvas_press(&root, canvas, 150.0, 100.0),
            Some(CanvasPress::Tile(0))
        );
        assert_eq!(
            canvas_press(&root, canvas, 400.0, 200.0),
            Some(CanvasPress::Tile(1))
        );
        assert_eq!(canvas_press(&root, canvas, 50.0, 100.0), None, "outside");
        // A divider inside the right half only spans that half.
        root.split(1, Dir::Rows);
        let mid = 50.0 + 90.0;
        assert_eq!(
            canvas_press(&root, canvas, 350.0, mid + 2.0),
            Some(CanvasPress::Divider(vec![true]))
        );
        assert_eq!(
            canvas_press(&root, canvas, 150.0, mid),
            Some(CanvasPress::Tile(0)),
            "the left half has no such divider"
        );
    }

    #[test]
    fn dragging_a_divider_snaps_and_keeps_every_tile_at_fifteen_percent() {
        let canvas = Rect {
            x: 0.0,
            y: 0.0,
            w: 320.0,
            h: 180.0,
        };
        let mut root = crate::arrange::Node::Leaf;
        root.split(0, Dir::Cols);
        // To 30 % of the width: 96 px.
        assert!(canvas_drag(&mut root, canvas, &[], 96.0, 10.0));
        assert!((root.to_rects()[0].w - 0.3).abs() < 1e-3);
        // To 31 %: snapped to 30 %.
        assert!(canvas_drag(&mut root, canvas, &[], 99.0, 10.0));
        assert!((root.to_rects()[0].w - 0.3).abs() < 1e-3);
        // Past the left edge: stops at 15 %; past the right: at 85 %.
        assert!(canvas_drag(&mut root, canvas, &[], -50.0, 10.0));
        assert!((root.to_rects()[0].w - 0.15).abs() < 1e-3);
        assert!(canvas_drag(&mut root, canvas, &[], 900.0, 10.0));
        assert!((root.to_rects()[1].w - 0.15).abs() < 1e-3);
        assert!(root.is_valid());
        assert!(
            !canvas_drag(&mut root, canvas, &[true], 10.0, 10.0),
            "no such divider"
        );
        // A rows divider follows the pointer's y.
        let mut rows = crate::arrange::Node::Leaf;
        rows.split(0, Dir::Rows);
        assert!(canvas_drag(&mut rows, canvas, &[], 10.0, 45.0));
        assert!((rows.to_rects()[0].h - 0.25).abs() < 1e-3);
    }

    #[test]
    fn studio_radius_scale() {
        assert_eq!(
            (CARD_RADIUS, CONTROL_RADIUS, SEGMENT_RADIUS),
            (14.0, 10.0, 8.0)
        );
        // Fully rounded: wider than half of any chip, button or toggle.
        assert!(FULL_RADIUS >= CHIP_H.max(BUTTON_H).max(TOGGLE_H).max(STEP_BUTTON) / 2.0);
        // The segment and its track keep the same gap all round.
        assert_eq!(CONTROL_RADIUS - SEGMENT_RADIUS, SEG_PAD);
    }

    #[test]
    fn integrations_show_the_status_as_chips() {
        let base = states()[0].clone();
        for status in [
            CalStatus::NotConfigured,
            CalStatus::NeedsLogin,
            CalStatus::Reconnect,
            CalStatus::Ok,
            CalStatus::Offline,
        ] {
            let s = State {
                google: GoogleState {
                    status,
                    ..base.google
                },
                hooks: Some(HookState {
                    complete: true,
                    any: true,
                }),
                ..base.clone()
            };
            let l = layout(Section::Integrations, &s, &Estimate);
            let (key, tone) = google_status_key(&s.google);
            let chips: Vec<(&str, Tone)> = l
                .chips
                .iter()
                .map(|c| (c.label.text.as_str(), c.label.tone))
                .collect();
            assert_eq!(
                chips,
                [
                    (text(s.lang, key), tone),
                    (text(s.lang, Key::HooksOn), Tone::Good)
                ]
            );
            // A message after a click stands in for the Google status.
            let noted = State {
                google_note: Some(("Tersimpan", Tone::Good)),
                ..s.clone()
            };
            let l = layout(Section::Integrations, &noted, &Estimate);
            assert_eq!(l.chips.len(), 1);
            assert!(l.texts.iter().any(|t| t.text == "Tersimpan"));
        }
        // Without Vale's client and without an ID, "not set up" asks for one.
        let bare = GoogleState {
            status: CalStatus::NotConfigured,
            built_in: false,
            has_id: false,
            ..base.google
        };
        assert_eq!(google_status_key(&bare).0, Key::StatusNeedsClientId);
        let with_id = GoogleState {
            has_id: true,
            ..bare
        };
        assert_eq!(google_status_key(&with_id).0, Key::StatusNotConfigured);
        let built_in = GoogleState {
            built_in: true,
            ..bare
        };
        assert_eq!(google_status_key(&built_in).0, Key::StatusNotConfigured);
        // Each card has its uppercase name above it.
        let l = layout(Section::Integrations, &base, &Estimate);
        for key in [Key::GoogleCalendar, Key::ClaudeCode] {
            let name = text(base.lang, key).to_uppercase();
            let label = l.texts.iter().find(|t| t.text == name).expect("eyebrow");
            assert_eq!(label.font, Font::Eyebrow);
            assert!(l.cards.iter().any(|c| c.y > label.rect.bottom()));
        }
    }

    #[test]
    fn battery_steps_by_five_within_range() {
        assert_eq!(battery_step(20, 1), 25);
        assert_eq!(battery_step(20, -1), 15);
        assert_eq!(battery_step(50, 1), 50);
        assert_eq!(battery_step(5, -1), 5);
        // Off-grid hand edits snap.
        assert_eq!(battery_step(22, 1), 25);
        assert_eq!(battery_step(22, -1), 15);
        assert_eq!(battery_step(90, -1), 50);
    }

    #[test]
    fn section_names() {
        assert_eq!(Section::from_name("Integrasi"), Some(Section::Integrations));
        assert_eq!(Section::from_name("about"), Some(Section::About));
        assert_eq!(Section::from_name("x"), None);
        for s in Section::ALL {
            assert_eq!(Section::ALL[s.index()], s);
        }
        // The ten sections, in the sidebar's order.
        assert_eq!(
            Section::ALL,
            [
                Section::General,
                Section::Appearance,
                Section::Cat,
                Section::Panel,
                Section::Widgets,
                Section::Clipboard,
                Section::Hotkeys,
                Section::Features,
                Section::Integrations,
                Section::About,
            ]
        );
        for (name, want) in [
            ("umum", Section::General),
            ("general", Section::General),
            ("tampilan", Section::Appearance),
            ("appearance", Section::Appearance),
            ("kucing", Section::Cat),
            ("cat", Section::Cat),
            ("maskot", Section::Cat),
            ("mascot", Section::Cat),
            ("panel", Section::Panel),
            ("widgets", Section::Widgets),
            ("widget", Section::Widgets),
            (" Widget ", Section::Widgets),
            ("clipboard", Section::Clipboard),
            ("hotkeys", Section::Hotkeys),
            ("tombol-pintas", Section::Hotkeys),
            ("fitur", Section::Features),
            ("features", Section::Features),
            // A section before v3.8: Pomodoro lives in Fitur now.
            ("pomodoro", Section::Features),
            ("integrasi", Section::Integrations),
            ("tentang", Section::About),
        ] {
            assert_eq!(Section::from_name(name), Some(want), "{name}");
        }
        // The sidebar names, in both languages.
        for (lang, names) in [
            (
                Lang::Id,
                [
                    "Umum",
                    "Tampilan",
                    "Maskot",
                    "Panel",
                    "Widget",
                    "Clipboard",
                    "Tombol pintas",
                    "Fitur",
                    "Integrasi",
                    "Tentang",
                ],
            ),
            (
                Lang::En,
                [
                    "General",
                    "Appearance",
                    "Mascot",
                    "Panel",
                    "Widgets",
                    "Clipboard",
                    "Hotkeys",
                    "Features",
                    "Integrations",
                    "About",
                ],
            ),
        ] {
            let got: Vec<&str> = Section::ALL.iter().map(|s| text(lang, s.key())).collect();
            assert_eq!(got, names, "{lang:?}");
        }
        // Each has its own icon; the Kucing one is the new cat outline.
        assert_eq!(Section::Cat.icon(), Icon::Cat);
        let mut icons: Vec<Icon> = Section::ALL.iter().map(|s| s.icon()).collect();
        icons.dedup();
        assert_eq!(icons.len(), 10);
        assert_eq!(Section::Widgets.icon(), Icon::Widgets);
    }

    #[test]
    fn the_sidebar_fits_ten_sections_at_the_minimum_height() {
        let l = layout(Section::General, &states()[0], &Estimate);
        assert_eq!(l.nav.len(), 10);
        let last = l.nav.last().unwrap();
        assert!(last.pill.bottom() <= CLIENT_H - 12.0, "{:?}", last.pill);
        assert_eq!(l.nav[Section::Widgets.index()].section, Section::Widgets);
        assert_eq!(Section::Widgets.index(), 4, "right after Panel");
    }

    /// A window tall enough to show the whole Widget section.
    const TALL: (f32, f32) = (CLIENT_W, 900.0);

    fn widgets_state(lang: Lang, count: usize) -> State<'static> {
        State {
            lang,
            widgets: WidgetPrefs::default(),
            sticky_count: count,
            sticky_page: false,
            scroll: 0.0,
            ..states()[0].clone()
        }
    }

    fn sticky_page(lang: Lang, count: usize) -> State<'static> {
        State {
            sticky_page: true,
            ..widgets_state(lang, count)
        }
    }

    fn plus_of(l: &Layout) -> (Rect, bool) {
        l.controls
            .iter()
            .find_map(|c| match c {
                Control::IconButton { hit: Hit::WidgetAdd, rect, enabled, .. } => Some((*rect, *enabled)),
                _ => None,
            })
            .expect("the +")
    }

    #[test]
    fn widget_page_has_the_show_switch_and_the_gallery_only() {
        for lang in [Lang::Id, Lang::En] {
            let l = layout_in(Section::Widgets, &widgets_state(lang, 0), &Estimate, TALL);
            assert_eq!(l.cards.len(), 2, "{lang:?}");
            let has = |t: &str| l.texts.iter().any(|x| x.text == t);
            assert!(has(text(lang, Key::WidgetsShow)) && has(text(lang, Key::StickyName)));
            assert!(has(&text(lang, Key::GroupWidgetsGallery).to_uppercase()));
            for key in [Key::WidgetsLayer, Key::WidgetsFullscreen, Key::WidgetsLock, Key::WidgetsPeek, Key::WidgetsTilt, Key::WidgetsClipFill] {
                assert!(!has(text(lang, key)), "{lang:?} {key:?} moved to the sticky page");
            }
            assert_eq!(l.title.as_ref().unwrap().text, text(lang, Key::SecWidgets));
            let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
            assert!(hits.contains(&Hit::WidgetsShow) && hits.contains(&Hit::WidgetAdd));
            // The card opens the page at any count, 0 included.
            assert_eq!(l.tiles.len(), 2);
            let tile = l.tiles[0].rect;
            assert_eq!(l.hit(tile.x + 20.0, tile.y + 20.0), Some(Hit::WidgetCard));
            assert!(l.chips.is_empty());
            // "0 di desktop" at the gallery's right.
            let count = crate::widgets::sticky::on_desktop_label(lang, 0);
            let c = l.texts.iter().find(|x| x.text == count).expect("the count");
            let eyebrow = l
                .texts
                .iter()
                .find(|x| x.text == text(lang, Key::GroupWidgetsGallery).to_uppercase())
                .unwrap();
            assert!(c.rect.x > eyebrow.rect.x + 40.0 && (c.rect.y - eyebrow.rect.y).abs() < 0.5);
        }
    }

    #[test]
    fn gallery_tile_says_it_opens_the_settings() {
        for lang in [Lang::Id, Lang::En] {
            for count in [0, 20] {
                let l = layout_in(Section::Widgets, &widgets_state(lang, count), &Estimate, TALL);
                let tile = l.tiles[0].rect;
                let link = l
                    .texts
                    .iter()
                    .find(|t| t.text == text(lang, Key::StickySettingsLink))
                    .unwrap_or_else(|| panic!("{lang:?} the link"));
                assert!(inside(link.rect, tile), "{lang:?} {:?} in {tile:?}", link.rect);
                let (plus, _) = plus_of(&l);
                assert!(!overlaps(link.rect, plus), "{lang:?} {:?} vs {plus:?}", link.rect);
                // The description (the cap's reason too) stays whole above it.
                for t in l.texts.iter().filter(|t| t.rect.x >= tile.x && t.rect.right() <= tile.right() && t.rect.y > tile.y + 100.0 && t.text != link.text) {
                    assert!(t.rect.bottom() <= link.rect.y + 0.5 || t.rect.right() <= link.rect.x || t.rect.x >= link.rect.right(), "{lang:?} {:?} over {:?}", t.rect, link.rect);
                    assert!(t.rect.bottom() <= tile.bottom(), "{lang:?} {:?}", t.rect);
                }
            }
        }
    }

    #[test]
    fn gallery_tile_shows_the_count_and_its_plus_adds() {
        for lang in [Lang::Id, Lang::En] {
            let l = layout_in(Section::Widgets, &widgets_state(lang, 3), &Estimate, TALL);
            let (plus, enabled) = plus_of(&l);
            assert!(enabled, "enabled below the cap");
            assert_eq!(l.hit(plus.x + 4.0, plus.y + 4.0), Some(Hit::WidgetAdd));
            assert!(l.chips.iter().any(|c| c.label.text == "3"), "{lang:?}");
        }
    }

    fn countdown_plus_of(l: &Layout) -> (Rect, bool) {
        l.controls
            .iter()
            .find_map(|c| match c {
                Control::IconButton { hit: Hit::CountdownAdd, rect, enabled, .. } => Some((*rect, *enabled)),
                _ => None,
            })
            .expect("the countdown +")
    }

    #[test]
    fn widget_gallery_has_two_cards() {
        for lang in [Lang::Id, Lang::En] {
            let l = layout_in(Section::Widgets, &widgets_state(lang, 0), &Estimate, TALL);
            assert_eq!(l.tiles.len(), 2, "{lang:?}");
            let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
            assert_eq!(hits.iter().filter(|h| **h == Hit::WidgetAdd).count(), 1, "{lang:?}");
            assert_eq!(hits.iter().filter(|h| **h == Hit::CountdownAdd).count(), 1, "{lang:?}");
            let has = |t: &str| l.texts.iter().any(|x| x.text == t);
            assert!(has(text(lang, Key::CountdownName)), "{lang:?}");
            // Side by side, and the countdown card has no click of its own.
            let (a, b) = (l.tiles[0].rect, l.tiles[1].rect);
            let desc = crate::widgets::countdown::label::on_desktop(lang, 0);
            assert!(l.texts.iter().any(|t| t.text == desc && inside(t.rect, b)), "{lang:?} {desc:?}");
            assert!((a.y - b.y).abs() < 0.01 && a.right() <= b.x, "{a:?} {b:?}");
            assert_ne!(l.hit(b.x + 20.0, b.y + 20.0), Some(Hit::WidgetCard));
            let (plus, enabled) = countdown_plus_of(&l);
            assert!(enabled && inside(plus, b), "{plus:?} in {b:?}");
            assert_eq!(l.hit(plus.x + 4.0, plus.y + 4.0), Some(Hit::CountdownAdd));
        }
    }

    #[test]
    fn countdown_plus_disabled_at_ten() {
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                countdown_count: crate::widgets::countdown::MAX_COUNTDOWNS,
                ..widgets_state(lang, 0)
            };
            let l = layout_in(Section::Widgets, &s, &Estimate, TALL);
            let (rect, enabled) = countdown_plus_of(&l);
            assert!(!enabled, "{lang:?}");
            assert_ne!(l.hit(rect.x + 4.0, rect.y + 4.0), Some(Hit::CountdownAdd), "no click");
            let max = text(lang, Key::CountdownMax);
            assert!(l.texts.iter().any(|t| t.text == max && t.tone == Tone::Warn), "{lang:?}");
            // The notes' (+) is still on.
            assert!(plus_of(&l).1, "{lang:?}");
        }
    }

    #[test]
    fn gallery_count_is_the_total() {
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                countdown_count: 1,
                ..widgets_state(lang, 3)
            };
            let l = layout_in(Section::Widgets, &s, &Estimate, TALL);
            let total = crate::widgets::sticky::on_desktop_label(lang, 4);
            let eyebrow = l
                .texts
                .iter()
                .find(|x| x.text == text(lang, Key::GroupWidgetsGallery).to_uppercase())
                .unwrap();
            let c = l.texts.iter().find(|x| x.text == total).unwrap_or_else(|| panic!("{lang:?} {total:?}"));
            assert!((c.rect.y - eyebrow.rect.y).abs() < 0.5, "{lang:?}");
        }
    }

    #[test]
    fn gallery_fits_at_min_size() {
        for lang in [Lang::Id, Lang::En] {
            for (notes, countdowns) in [(0, 0), (3, 1), (20, 10)] {
                let s = State {
                    countdown_count: countdowns,
                    ..widgets_state(lang, notes)
                };
                let l = layout(Section::Widgets, &s, &Estimate);
                assert_eq!(l.tiles.len(), 2, "{lang:?}");
                let grid = l.cards[1];
                let (a, b) = (l.tiles[0].rect, l.tiles[1].rect);
                assert!(!overlaps(a, b), "{lang:?} {a:?} {b:?}");
                for t in [a, b] {
                    assert!(inside(t, grid), "{lang:?} {t:?} in {grid:?}");
                    assert!(t.x > grid.x && t.right() < grid.right() && t.y > grid.y && t.bottom() < grid.bottom(), "{lang:?} {t:?} touches {grid:?}");
                }
                // Each tile's words stay on its plate.
                for t in &l.texts {
                    if t.rect.y > grid.y && t.rect.bottom() < grid.bottom() {
                        assert!(inside(t.rect, a) || inside(t.rect, b), "{lang:?} {:?} {:?}", t.text, t.rect);
                    }
                }
            }
        }
    }

    #[test]
    fn sticky_page_has_back_add_and_three_groups() {
        for lang in [Lang::Id, Lang::En] {
            let l = layout_in(Section::Widgets, &sticky_page(lang, 3), &Estimate, TALL);
            assert_eq!(l.cards.len(), 4, "{lang:?}");
            let has = |t: &str| l.texts.iter().any(|x| x.text == t);
            for key in [Key::GroupStickyPlace, Key::GroupStickyLook, Key::GroupStickyNew] {
                assert!(has(&text(lang, key).to_uppercase()), "{lang:?} {key:?}");
            }
            for key in [Key::StickyName, Key::WidgetsLayer, Key::WidgetsFullscreen, Key::WidgetsLock, Key::WidgetsPeek, Key::WidgetsTilt, Key::WidgetsClipFill] {
                assert!(has(text(lang, key)), "{lang:?} {key:?}");
            }
            assert!(has(&crate::widgets::sticky::on_desktop_label(lang, 3)));
            assert!(!has(text(lang, Key::WidgetsShow)) && l.tiles.is_empty());
            let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
            for h in [Hit::WidgetBack, Hit::WidgetAdd, Hit::WidgetsLock, Hit::WidgetsPeek, Hit::WidgetsTilt, Hit::WidgetsClipFill] {
                assert!(hits.contains(&h), "{lang:?} {h:?}");
            }
            assert_eq!(hits.iter().filter(|h| **h == Hit::WidgetAdd).count(), 1, "one (+) for the template menu");
            // Back left of the title, (+) at the right edge of the header card.
            let back = l
                .controls
                .iter()
                .find_map(|c| match c {
                    Control::IconButton { hit: Hit::WidgetBack, rect, .. } => Some(*rect),
                    _ => None,
                })
                .unwrap();
            let name = l.texts.iter().find(|t| t.text == text(lang, Key::StickyName)).unwrap();
            assert!(back.right() <= name.rect.x, "{back:?} {:?}", name.rect);
            let (plus, _) = plus_of(&l);
            assert!(plus.right() <= l.cards[0].right() && plus.right() > l.cards[0].right() - 20.0);
            // Posisi above Tampilan above Catatan baru.
            let y = |key: Key| {
                l.texts
                    .iter()
                    .find(|t| t.text == text(lang, key).to_uppercase())
                    .unwrap()
                    .rect
                    .y
            };
            assert!(y(Key::GroupStickyPlace) < y(Key::GroupStickyLook) && y(Key::GroupStickyLook) < y(Key::GroupStickyNew));
        }
    }

    #[test]
    fn sticky_page_fits_or_scrolls_at_the_minimum_and_never_overlaps() {
        for lang in [Lang::Id, Lang::En] {
            let s = sticky_page(lang, 3);
            let min = layout(Section::Widgets, &s, &Estimate);
            // Too tall for the minimum window, so it scrolls there (not at TALL).
            assert!(min.viewport.is_some() && min.scroll_max > 0.0, "{lang:?} fits at the minimum");
            let l = layout_in(Section::Widgets, &s, &Estimate, TALL);
            assert!(l.viewport.is_none() && l.scroll_max == 0.0, "{lang:?} scrolls at TALL");
            let last = l.cards.last().unwrap();
            assert!(last.bottom() <= 900.0 - PAD + 0.01, "{lang:?} {last:?}");
            let hits = l.hits();
            for (i, (ha, a)) in hits.iter().enumerate() {
                for (hb, b) in &hits[i + 1..] {
                    if matches!((ha, hb), (Hit::WidgetAdd, Hit::WidgetCard) | (Hit::WidgetCard, Hit::WidgetAdd)) {
                        continue;
                    }
                    assert!(!overlaps(*a, *b), "{lang:?}: {ha:?} overlaps {hb:?}");
                }
            }
        }
    }

    #[test]
    fn sticky_page_plus_is_off_at_the_cap_with_the_reason() {
        for lang in [Lang::Id, Lang::En] {
            let l = layout_in(Section::Widgets, &sticky_page(lang, 20), &Estimate, TALL);
            let (rect, enabled) = plus_of(&l);
            assert!(!enabled);
            assert_ne!(l.hit(rect.x + 4.0, rect.y + 4.0), Some(Hit::WidgetAdd), "no click");
            let reason = text(lang, Key::StickyMax);
            let said: String = l
                .texts
                .iter()
                .filter(|t| t.tone == Tone::Warn)
                .map(|t| t.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            for w in reason.split(' ') {
                assert!(said.contains(w), "{lang:?}: {said:?} lacks {w:?}");
            }
        }
    }

    #[test]
    fn sticky_page_controls_show_the_saved_choices() {
        let prefs = WidgetPrefs {
            show: false,
            layer: WidgetLayer::Top,
            fullscreen: FullscreenRule::Keep,
            lock: true,
            cat_peek: false,
            tilt: true,
            clip_fill: true,
        };
        let on = |l: &Layout, hit: Hit| {
            l.controls.iter().find_map(|c| match c {
                Control::Toggle { hit: h, on, .. } if *h == hit => Some(*on),
                _ => None,
            })
        };
        let gallery = State {
            widgets: prefs,
            ..widgets_state(Lang::En, 1)
        };
        let l = layout_in(Section::Widgets, &gallery, &Estimate, TALL);
        assert_eq!(on(&l, Hit::WidgetsShow), Some(false));
        let s = State {
            sticky_page: true,
            ..gallery
        };
        let l = layout_in(Section::Widgets, &s, &Estimate, TALL);
        let (_, layer, sel) = l.segmented(Group::WidgetLayer).unwrap();
        assert_eq!(layer[sel].hit, Hit::WidgetsLayer(WidgetLayer::Top));
        assert_eq!(layer[0].hit, Hit::WidgetsLayer(WidgetLayer::Desktop));
        let (_, full, sel) = l.segmented(Group::WidgetFullscreen).unwrap();
        assert_eq!(full[sel].hit, Hit::WidgetsFullscreen(FullscreenRule::Keep));
        assert_eq!(full[0].hit, Hit::WidgetsFullscreen(FullscreenRule::Hide));
        assert_eq!(on(&l, Hit::WidgetsLock), Some(true));
        assert_eq!(on(&l, Hit::WidgetsPeek), Some(false));
        assert_eq!(on(&l, Hit::WidgetsTilt), Some(true));
        assert_eq!(on(&l, Hit::WidgetsClipFill), Some(true));
    }

    #[test]
    fn widget_gallery_page_fits_at_the_minimum_size() {
        let l = layout(Section::Widgets, &widgets_state(Lang::Id, 2), &Estimate);
        assert!(l.viewport.is_none() && l.scroll_max == 0.0);
    }

    #[test]
    fn kucing_has_the_preview_and_four_titled_cards() {
        for lang in [Lang::Id, Lang::En] {
            for cat_face in CatFace::ALL {
                let s = State {
                    lang,
                    robot: true,
                    cat_face,
                    ..states()[0].clone()
                };
                let l = layout(Section::Cat, &s, &Estimate);
                // The preview, then Kucing, Otomatis, Gerak and Sapaan.
                assert_eq!(l.cards.len(), 5);
                let preview = l.cat_preview.expect("the preview card");
                assert_eq!((preview, l.cards[0]), (l.cards[0], preview));
                assert_eq!(preview.h, CAT_PREVIEW_H);
                assert!(l.preview.is_none(), "Tampilan's own preview is not here");
                for key in [
                    Key::GroupCat,
                    Key::GroupMascotPlay,
                    Key::GroupMotion,
                    Key::GroupGreeting,
                ] {
                    assert!(
                        l.texts
                            .iter()
                            .any(|t| t.text == text(lang, key).to_uppercase()),
                        "{lang:?} {key:?}"
                    );
                }
                // The chips: Diam, Senang, Kedip, Tidur, Menyapa; the face shown
                // is the selected one, and a click on one is a `CatFace` hit.
                let (track, items, selected) = l.segmented(Group::CatFace).expect("the chips");
                let faces: Vec<Hit> = items.iter().map(|i| i.hit).collect();
                let want: Vec<Hit> = CatFace::ALL.iter().map(|f| Hit::CatFace(*f)).collect();
                assert_eq!(faces, want);
                assert_eq!(items[selected].hit, Hit::CatFace(cat_face));
                let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
                let names: Vec<&str> = CatFace::ALL.iter().map(|f| text(lang, f.key())).collect();
                assert_eq!(labels, names);
                // Under the cat's tile and the notch, inside the preview card.
                assert!(
                    track.y >= preview.y + 12.0 + CAT_TILE && track.bottom() < preview.bottom()
                );
                assert!(track.x >= preview.x && track.right() <= preview.right());
                let r = items[1].rect;
                assert_eq!(
                    l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0),
                    Some(Hit::CatFace(CatFace::Happy))
                );
            }
        }
        // The faces the chips show: Blink is the idle face with its eyes shut.
        assert_eq!(CatFace::Blink.expr(), (crate::ui::robot::Expr::Idle, true));
        assert_eq!(CatFace::Sleep.expr().0, crate::ui::robot::Expr::Sleep);
        assert_eq!(CatFace::Wave.expr().0, crate::ui::robot::Expr::Wave);
    }

    #[test]
    fn the_kucing_card_has_color_backdrop_and_accessory_rows() {
        for lang in [Lang::Id, Lang::En] {
            for (color, accessory) in [
                (CatColor::Terracotta, CatAccessory::None),
                (CatColor::Calico, CatAccessory::Glasses),
                (CatColor::Black, CatAccessory::Crown),
            ] {
                let s = State {
                    lang,
                    robot: true,
                    cat_color: color,
                    cat_accessory: accessory,
                    surface: Surface::Auto,
                    ..states()[0].clone()
                };
                let l = layout(Section::Cat, &s, &Estimate);
                // "Warna": four swatches, the coat's name as the description.
                let (items, selected) = l
                    .controls
                    .iter()
                    .find_map(|c| match c {
                        Control::CoatSwatches {
                            items, selected, ..
                        } => Some((items.clone(), *selected)),
                        _ => None,
                    })
                    .expect("coat swatches");
                let order: Vec<Coat> = items.iter().map(|(v, _)| *v).collect();
                assert_eq!(order, Coat::all_of(Mascot::Cat));
                assert_eq!(selected, Coat::Cat(color));
                for (v, r) in &items {
                    assert_eq!(l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0), Some(coat_hit(*v)));
                }
                assert!(
                    l.texts
                        .iter()
                        .any(|t| t.text == text(lang, cat_color_key(color)))
                );
                // "Latar: <name>" with "Ubah", which goes to Tampilan: there is
                // no second surface picker on this page.
                let shown = Surface::Auto.resolve(Coat::Cat(color), true);
                let line = format!(
                    "{}: {}",
                    text(lang, Key::CatBackdrop),
                    text(lang, surface_key(shown))
                );
                assert!(l.texts.iter().any(|t| t.text == line), "{lang:?} {line}");
                let all = buttons_of(&l);
                let change = button(&all, Hit::CatBackdrop);
                assert_eq!(change.1, text(lang, Key::CatBackdropChange));
                assert!(change.2, "Ubah takes clicks while the cat is on");
                assert!(
                    !l.controls
                        .iter()
                        .any(|c| matches!(c, Control::SurfaceSwatches { .. })),
                    "the base color is picked in Tampilan only"
                );
                // "Aksesori": a tile for each of the eleven, Tanpa first, the
                // chosen one marked, in rows of six inside the card.
                let (tiles, chosen) = l
                    .controls
                    .iter()
                    .find_map(|c| match c {
                        Control::AccessoryTiles {
                            items, selected, ..
                        } => Some((items.clone(), *selected)),
                        _ => None,
                    })
                    .expect("accessory tiles");
                let order: Vec<CatAccessory> = tiles.iter().map(|(v, _)| *v).collect();
                assert_eq!(order, CatAccessory::ALL);
                assert_eq!(order[0], CatAccessory::None);
                assert_eq!(chosen, accessory);
                let card = l.cards[1];
                // The second row is under the fold at the minimum height; a
                // tall window shows (and clicks) them all.
                let tall = layout_in(Section::Cat, &s, &Estimate, TALL);
                for (v, r) in &tiles {
                    assert!(inside(*r, card), "{v:?} {r:?}");
                    assert_eq!(
                        tall.hit(r.x + r.w / 2.0, r.y + r.h / 2.0),
                        Some(Hit::CatAccessory(*v))
                    );
                }
                for (row, six) in tiles.chunks(ACC_PER_ROW).enumerate() {
                    for (_, r) in six {
                        assert_eq!(r.y, six[0].1.y, "row {row}");
                    }
                    for pair in six.windows(2) {
                        assert!(pair[0].1.right() < pair[1].1.x, "apart");
                    }
                }
                assert!(tiles[6].1.y >= tiles[0].1.bottom() + 12.0, "the second row below");
                // The columns line up.
                assert_eq!(tiles[6].1.x, tiles[0].1.x);
                assert!(
                    l.texts
                        .iter()
                        .any(|t| t.text == text(lang, accessory_key(accessory)))
                );
                // Off: the cat's rows fade and take no clicks.
                let off = State { robot: false, ..s };
                let l = layout(Section::Cat, &off, &Estimate);
                let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
                assert!(!hits.iter().any(|h| matches!(
                    h,
                    Hit::CatColor(_) | Hit::CatAccessory(_) | Hit::CatBackdrop
                )));
                assert!(hits.contains(&Hit::Robot));
            }
        }
    }

    fn layout_for(s: State<'static>, section: Section, w: f32, h: f32) -> Layout {
        layout_in(section, &s, &Estimate, (w, h))
    }

    /// The "Maskot" row's tiles, and the one chosen.
    fn mascot_tiles(l: &Layout) -> Vec<(Mascot, Rect)> {
        l.controls
            .iter()
            .find_map(|c| match c {
                Control::MascotTiles { items, .. } => Some(items.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    fn coat_swatches(l: &Layout) -> Vec<(Coat, Rect)> {
        l.controls
            .iter()
            .find_map(|c| match c {
                Control::CoatSwatches { items, .. } => Some(items.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    fn accessory_tiles(l: &Layout) -> Vec<(CatAccessory, Rect)> {
        l.controls
            .iter()
            .find_map(|c| match c {
                Control::AccessoryTiles { items, .. } => Some(items.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// No two controls' areas meet.
    fn assert_no_overlap(controls: &[Control]) {
        for (i, a) in controls.iter().enumerate() {
            for b in &controls[i + 1..] {
                assert!(!overlaps(a.bounds(), b.bounds()), "{a:?} / {b:?}");
            }
        }
    }

    /// Every control, and every tile and swatch on its own, inside a card.
    fn assert_inside_cards(l: &Layout) {
        let within = |r: Rect| l.cards.iter().any(|card| inside(r, *card));
        for c in &l.controls {
            assert!(within(c.bounds()), "{c:?} outside every card");
        }
        for (_, r) in mascot_tiles(l) {
            assert!(within(r), "{r:?}");
        }
        for (_, r) in accessory_tiles(l) {
            assert!(within(r), "{r:?}");
        }
    }

    #[test]
    fn the_maskot_page_offers_every_mascot_and_its_coats() {
        for lang in [Lang::Id, Lang::En] {
            for m in Mascot::ALL {
                for (w, h) in [(CLIENT_W, CLIENT_H), (1400.0, 900.0)] {
                    let s = State {
                        lang,
                        robot: true,
                        mascot: *m,
                        falk_color: FalkColor::Grey,
                        octopus_color: OctopusColor::Blue,
                        corgi_color: CorgiColor::Merle,
                        ..states()[0].clone()
                    };
                    let l = layout_for(s.clone(), Section::Cat, w, h);
                    let tiles = mascot_tiles(&l);
                    assert_eq!(tiles.len(), Mascot::ALL.len());
                    let order: Vec<Mascot> = tiles.iter().map(|(v, _)| *v).collect();
                    assert_eq!(order, Mascot::ALL);
                    let want = match m {
                        Mascot::Cat => 4,
                        Mascot::Falk => 3,
                        Mascot::Octopus => 4,
                        Mascot::Corgi => 4,
                    };
                    let coats = coat_swatches(&l);
                    assert_eq!(coats.len(), want, "{m:?}");
                    // Only the chosen mascot's coats, its own chosen one marked.
                    let shown: Vec<Coat> = coats.iter().map(|(c, _)| *c).collect();
                    assert_eq!(shown, Coat::all_of(*m));
                    let selected = l.controls.iter().find_map(|c| match c {
                        Control::CoatSwatches { selected, .. } => Some(*selected),
                        _ => None,
                    });
                    assert_eq!(selected, Some(s.coat()));
                    assert_eq!(accessory_tiles(&l).len(), 11);
                    assert_no_overlap(&l.controls);
                    assert_inside_cards(&l);
                    // A click on a tile picks that mascot, on a swatch that coat.
                    for (v, r) in &tiles {
                        assert_eq!(r.w, ACC_TILE);
                        assert_eq!(
                            l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0),
                            Some(Hit::Mascot(*v))
                        );
                    }
                    for (c, r) in &coats {
                        assert_eq!(l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0), Some(coat_hit(*c)));
                    }
                    // "Maskot" names the chosen one, "Warna" its coat.
                    let says = |t: &str| l.texts.iter().any(|x| x.text == t);
                    assert!(says(text(lang, Key::MascotLabel)));
                    assert!(says(text(lang, mascot_key(*m))), "{lang:?} {m:?}");
                    assert!(says(text(lang, coat_key(s.coat()))), "{lang:?} {m:?}");
                    // The mascot row comes first, above "Maskot di notch".
                    let robot = l
                        .controls
                        .iter()
                        .find_map(|c| match c {
                            Control::Toggle { hit: Hit::Robot, rect, .. } => Some(*rect),
                            _ => None,
                        })
                        .expect("the toggle");
                    assert!(tiles[0].1.bottom() < robot.y);
                    // The accessories: eleven tiles, 6 + 5 where they do not
                    // fit one row, never an orphan.
                    let acc = accessory_tiles(&l);
                    let mut rows: Vec<f32> = acc.iter().map(|(_, r)| r.y).collect();
                    rows.dedup();
                    let per_row: Vec<usize> =
                        rows.iter().map(|y| acc.iter().filter(|(_, r)| r.y == *y).count()).collect();
                    if w == CLIENT_W {
                        assert_eq!(per_row, [6, 5]);
                    } else {
                        assert_eq!(per_row, [11]);
                    }
                    // Off: the tiles fade and take no clicks.
                    let off = layout_for(State { robot: false, ..s }, Section::Cat, w, h);
                    let picks = off.hits().into_iter().filter(|(h, _)| {
                        matches!(
                            h,
                            Hit::Mascot(_)
                                | Hit::FalkColor(_)
                                | Hit::OctopusColor(_)
                                | Hit::CorgiColor(_)
                        )
                    });
                    assert_eq!(picks.count(), 0);
                }
            }
        }
    }

    /// The description lines of the "Gaya" row, and its label's rect.
    fn look_row(l: &Layout, lang: Lang) -> (Vec<Text>, Rect) {
        let robot = toggle_rect(l, Hit::Robot);
        let at = l.texts.iter().position(|t| t.text == text(lang, Key::MascotLookLabel)).expect("Gaya");
        let label = l.texts[at].rect;
        let next = robot.y - (ROW_H - robot.h) / 2.0;
        let lines = l.texts[at + 1..].iter().take_while(|t| t.rect.y > label.y && t.rect.y < next).cloned();
        (lines.collect(), label)
    }

    fn toggle_rect(l: &Layout, want: Hit) -> Rect {
        l.controls
            .iter()
            .find_map(|c| match c {
                Control::Toggle { hit, rect, .. } if *hit == want => Some(*rect),
                _ => None,
            })
            .expect("the toggle")
    }

    #[test]
    fn gaya_sits_between_maskot_and_maskot_di_notch() {
        let order = [MascotLook::Datar, MascotLook::BuluAsli, MascotLook::LampuTidur];
        for lang in [Lang::Id, Lang::En] {
            for (w, h) in [(CLIENT_W, CLIENT_H), (1400.0, 900.0)] {
                for (i, look) in order.into_iter().enumerate() {
                    let s = State { lang, robot: true, mascot_look: look, ..states()[0].clone() };
                    let l = layout_for(s.clone(), Section::Cat, w, h);
                    let (track, items, selected) = l.segmented(Group::MascotLook).expect("the row");
                    assert_eq!(items.iter().map(|i| i.hit).collect::<Vec<_>>(), order.map(Hit::MascotLook));
                    assert_eq!(selected, i);
                    let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
                    let want = [Key::MascotLookFlat, Key::MascotLookFur, Key::MascotLookLamp];
                    assert_eq!(labels, want.map(|k| text(lang, k)));
                    // Under the mascots, above "Maskot di notch".
                    assert!(track.y > mascot_tiles(&l)[0].1.bottom());
                    assert!(track.bottom() < toggle_rect(&l, Hit::Robot).y);
                    let (desc, label) = look_row(&l, lang);
                    assert!(label.right() < track.x);
                    let says: Vec<&str> = desc.iter().map(|t| t.text.as_str()).collect();
                    assert_eq!(says.join(" "), text(lang, Key::MascotLookDesc));
                    assert_no_overlap(&l.controls);
                    assert_inside_cards(&l);
                    let r = items[2].rect;
                    assert_eq!(l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0), Some(Hit::MascotLook(MascotLook::LampuTidur)));
                    // Off with the mascot, as "Warna" is.
                    let off = layout_for(State { robot: false, ..s }, Section::Cat, w, h);
                    assert!(off.hits().iter().all(|(h, _)| !matches!(h, Hit::MascotLook(_))));
                }
            }
        }
    }

    #[test]
    fn gaya_says_what_the_3d_look_waits_for() {
        for lang in [Lang::Id, Lang::En] {
            for (w, h) in [(CLIENT_W, CLIENT_H), (1400.0, 900.0)] {
                for (note, key) in [
                    (LookNote::None, Key::MascotLookDesc),
                    (LookNote::Preparing, Key::MascotLookPreparing),
                    (LookNote::Unsupported, Key::MascotLookUnsupported),
                ] {
                    let s = State {
                        lang,
                        robot: true,
                        mascot_look: MascotLook::BuluAsli,
                        look_note: note,
                        ..states()[0].clone()
                    };
                    let l = layout_for(s, Section::Cat, w, h);
                    let track = *l.segmented(Group::MascotLook).expect("the row").0;
                    let (desc, _) = look_row(&l, lang);
                    let says: Vec<&str> = desc.iter().map(|t| t.text.as_str()).collect();
                    assert_eq!(says.join(" "), text(lang, key), "{lang:?} {w}");
                    // Every line left of the segments and as wide as it needs.
                    for t in &desc {
                        assert!(t.rect.right() < track.x, "{t:?}");
                        assert!(Estimate.width(&t.text, t.font) <= t.rect.w, "{t:?}");
                    }
                    assert_no_overlap(&l.controls);
                    assert_inside_cards(&l);
                }
            }
        }
    }

    /// No story is made for the 3D looks yet: "Otomatis" says so.
    #[test]
    fn a_3d_look_dims_the_story_rows() {
        for lang in [Lang::Id, Lang::En] {
            for (look_shown, key) in [
                (MascotLook::Datar, Key::MascotPlayDesc),
                (MascotLook::BuluAsli, Key::MascotPlayComing),
                (MascotLook::LampuTidur, Key::MascotPlayComing),
            ] {
                let s = State { lang, robot: true, look_shown, scroll: 1e6, ..states()[0].clone() };
                let (desc, enabled) = mascot_play_row(&layout(Section::Cat, &s, &Estimate), lang);
                assert_eq!((desc.as_str(), enabled), (text(lang, key), look_shown == MascotLook::Datar));
            }
        }
    }

    #[test]
    fn eleven_accessory_tiles_wrap_six_then_five() {
        assert_eq!(CatAccessory::ALL.len(), 11);
        assert_eq!(accessory_per_row(456.0, 11), 6);
        assert_eq!(accessory_per_row(673.0, 11), 6);
        assert_eq!(accessory_per_row(674.0, 11), 11);
        assert_eq!(accessory_per_row(728.0, 11), 11);
        for lang in [Lang::Id, Lang::En] {
            for (w, h, want) in [(CLIENT_W, CLIENT_H, vec![6, 5]), (1400.0, 900.0, vec![11])] {
                let s = State { lang, robot: true, cat_accessory: CatAccessory::Bandana, ..states()[0].clone() };
                let l = layout_for(s, Section::Cat, w, h);
                let acc = accessory_tiles(&l);
                let order: Vec<CatAccessory> = acc.iter().map(|(v, _)| *v).collect();
                assert_eq!(order, CatAccessory::ALL);
                let mut rows: Vec<f32> = acc.iter().map(|(_, r)| r.y).collect();
                rows.dedup();
                let counts: Vec<usize> = rows.iter().map(|y| acc.iter().filter(|(_, r)| r.y == *y).count()).collect();
                assert_eq!(counts, want, "{lang:?} {w}");
                if want.len() > 1 {
                    assert_eq!(acc[6].1.x, acc[0].1.x, "the columns line up");
                }
                // The chosen one is named "Bandana" in both languages.
                assert_eq!(text(lang, accessory_key(CatAccessory::Bandana)), "Bandana");
                assert!(l.texts.iter().any(|t| t.text == "Bandana"), "{lang:?}");
            }
        }
    }

    #[test]
    fn gerak_and_sapaan_rows_follow_their_settings() {
        for lang in [Lang::Id, Lang::En] {
            for (follow, peek, behind) in [
                (true, true, false),
                (false, false, false),
                (true, false, true),
            ] {
                let s = State {
                    lang,
                    robot: true,
                    cat_follow: follow,
                    notch_peek: peek,
                    stay_behind: behind,
                    greeting: true,
                    sleep_reminder: true,
                    scroll: 1e6,
                    ..states()[0].clone()
                };
                let l = layout(Section::Cat, &s, &Estimate);
                let toggle = |hit: Hit| {
                    l.controls.iter().find_map(|c| match c {
                        Control::Toggle {
                            hit: h,
                            on,
                            enabled,
                            ..
                        } if *h == hit => Some((*on, *enabled)),
                        _ => None,
                    })
                };
                assert_eq!(toggle(Hit::CatFollow), Some((follow, true)));
                // "Mengecil jadi mata" is off while "Di belakang jendela" is
                // on, and says so; it keeps its value.
                assert_eq!(toggle(Hit::NotchPeek), Some((peek, !behind)));
                let says = |key: Key| l.texts.iter().any(|t| t.text == text(lang, key));
                assert_eq!(says(Key::CatPeekBehind), behind, "{lang:?}");
                assert_eq!(says(Key::CatPeekDesc), !behind, "{lang:?}");
                assert_eq!(l.hits().iter().any(|(h, _)| *h == Hit::NotchPeek), !behind);
                // Sapaan: the toggle, then the five periods as one wrapped
                // static line under it, inside the last card.
                assert_eq!(toggle(Hit::Greeting), Some((true, true)));
                // "Pengingat tidur": a second toggle row under the periods
                // note, with its own description.
                let card = *l.cards.last().unwrap();
                assert_eq!(toggle(Hit::SleepReminder), Some((true, true)));
                let label = text(lang, Key::SleepReminder);
                let row = l.texts.iter().find(|t| t.text == label).unwrap();
                assert!(inside(row.rect, card));
                assert!(row.rect.y >= card.y + ROW_H);
                assert!(says(Key::SleepReminderDesc), "{lang:?}");
                let periods = crate::i18n::greeting_periods_line(lang);
                let lines: Vec<&Text> = l
                    .texts
                    .iter()
                    .filter(|t| {
                        inside(t.rect, card)
                            && t.rect.y >= card.y + ROW_H
                            && t.rect.y < row.rect.y
                            && periods.contains(t.text.as_str())
                    })
                    .collect();
                assert!(!lines.is_empty());
                assert!(lines.iter().all(|t| t.rect.bottom() <= row.rect.y));
                assert_eq!(
                    lines
                        .iter()
                        .map(|t| t.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" "),
                    periods
                );
                for t in &lines {
                    assert!(Estimate.width(&t.text, t.font) <= t.rect.w, "{:?}", t.text);
                }
            }
        }
        // The five periods and their titles, built from the greeting code.
        assert_eq!(
            crate::i18n::greeting_periods_line(Lang::Id),
            "Pagi 04-10 Selamat pagi · Siang 11-14 Selamat siang · Sore 15-17 Selamat sore · Malam 18-23 Selamat malam · Dini hari 00-03 Masih begadang?"
        );
        assert_eq!(
            crate::i18n::greeting_periods_line(Lang::En),
            "Morning 04-10 Good morning · Noon 11-14 Good afternoon · Afternoon 15-17 Good afternoon · Evening 18-23 Good evening · Late night 00-03 Up late?"
        );
    }

    #[test]
    fn the_notification_card_starts_with_the_toast_style_and_everything_moves_one_row_down() {
        for lang in [Lang::Id, Lang::En] {
            for style in ToastStyle::ALL {
                let mut s = State {
                    lang,
                    ..states()[0].clone()
                };
                s.notif.toast_style = *style;
                let l = layout(Section::Features, &s, &Estimate);
                let (track, items, selected) = l
                    .segmented(Group::NotifToastStyle)
                    .expect("Notifikasi saat notch dipakai");
                assert_eq!(items.len(), 2);
                assert_eq!(items[0].hit, Hit::NotifToastStyle(ToastStyle::Compact));
                assert_eq!(items[1].hit, Hit::NotifToastStyle(ToastStyle::Full));
                assert_eq!(items[selected].hit, Hit::NotifToastStyle(*style));
                // Its label and note are the card's first texts.
                let label = text(lang, Key::NotifToastStyle);
                let row = l
                    .texts
                    .iter()
                    .find(|t| t.text == label)
                    .expect("the row's label");
                let record = l
                    .texts
                    .iter()
                    .find(|t| t.text == text(lang, Key::NotifRecord))
                    .expect("Simpan notifikasi");
                assert!(row.rect.y < record.rect.y, "the new row is first");
                assert!((record.rect.y - row.rect.y - ROW_H).abs() < 0.5, "one row down");
                assert!(track.y > row.rect.y - ROW_H && track.bottom() < record.rect.y + ROW_H);
                // The toggle that was first is still there, one row lower.
                assert!(l.controls.iter().any(|c| matches!(
                    c,
                    Control::Toggle { hit: Hit::NotifRecord, on, .. } if *on == s.notif.record
                )));
                // A divider sits between the new row and the old first.
                assert!(l.dividers.iter().any(|d| {
                    d.y > row.rect.y && d.y < record.rect.y && d.w > 100.0
                }));
            }
        }
    }

    #[test]
    fn panel_holds_the_open_mode_stay_behind_and_the_lists() {
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                lang,
                ..states()[0].clone()
            };
            let l = layout(Section::Panel, &s, &Estimate);
            for key in [
                Key::GroupBehavior,
                Key::PanelPages,
                Key::Shortcuts,
                Key::TilesAvailable,
            ] {
                assert!(
                    l.texts
                        .iter()
                        .any(|t| t.text == text(lang, key).to_uppercase()),
                    "{lang:?} {key:?}"
                );
            }
            let (_, items, selected) = l.segmented(Group::OpenMode).expect("Mode buka");
            assert_eq!(items[selected].hit, Hit::OpenMode(s.open_mode));
            assert!(l.controls.iter().any(|c| matches!(
                c,
                Control::Toggle {
                    hit: Hit::StayBehind,
                    on,
                    ..
                } if *on == s.stay_behind
            )));
            // The two lists' handles live here, not in Tampilan.
            assert!(!l.rows.is_empty());
            let l = layout(Section::Appearance, &s, &Estimate);
            assert!(l.rows.is_empty());
        }
    }

    #[test]
    fn every_card_of_every_section_has_a_title_but_the_previews() {
        // Each card sits under an uppercase eyebrow, so no card is bare; the
        // two previews (Tampilan, Kucing) and Tentang's logo are pictures.
        for lang in [Lang::Id, Lang::En] {
            for section in Section::ALL {
                let s = State {
                    lang,
                    ..states()[0].clone()
                };
                let l = layout(section, &s, &Estimate);
                let eyebrows: Vec<&Text> =
                    l.texts.iter().filter(|t| t.font == Font::Eyebrow).collect();
                for card in &l.cards {
                    if l.preview == Some(*card) || l.cat_preview == Some(*card) {
                        continue;
                    }
                    // The Widget gallery opens with the "Tampilkan widget" card, no eyebrow.
                    if section == Section::Widgets && *card == l.cards[0] {
                        continue;
                    }
                    // A card's title is the eyebrow just above it, or (a list
                    // card's own sub-heading) one inside it.
                    let titled = eyebrows.iter().any(|t| {
                        t.rect.bottom() <= card.y + 0.01
                            && card.y - t.rect.bottom() <= EYEBROW_GAP + 0.01
                    });
                    assert!(titled, "{section:?} {lang:?}: bare card {card:?}");
                }
            }
        }
    }

    fn track() -> Rect {
        Rect {
            x: 100.0,
            y: 50.0,
            w: SLIDER_W,
            h: SLIDER_THUMB,
        }
    }

    #[test]
    fn slider_value_and_x_round_trip() {
        for id in [
            SliderId::NotchWidth,
            SliderId::NotchHeight,
            SliderId::NotchOpacity,
            SliderId::GlassTint,
            SliderId::GlassBlur,
        ] {
            let (min, max) = id.range();
            for v in min..=max {
                let x = slider_x(track(), v, min, max);
                assert_eq!(slider_value(track(), x, min, max), v, "{id:?} {v}");
            }
        }
    }

    #[test]
    fn slider_ends_and_clamping() {
        let t = track();
        let (min, max) = SliderId::NotchWidth.range();
        // The thumb's centre runs half a thumb in from each end.
        assert_eq!(slider_x(t, min, min, max), t.x + SLIDER_THUMB / 2.0);
        assert_eq!(slider_x(t, max, min, max), t.right() - SLIDER_THUMB / 2.0);
        // A press past either end gives the end; the middle gives the middle.
        assert_eq!(slider_value(t, t.x - 50.0, min, max), min);
        assert_eq!(slider_value(t, t.right() + 50.0, min, max), max);
        assert_eq!(slider_value(t, t.x + t.w / 2.0, 0, 100), 50);
        // Values outside the range pin to the ends.
        assert_eq!(slider_x(t, min - 10, min, max), slider_x(t, min, min, max));
        assert_eq!(slider_x(t, max + 10, min, max), slider_x(t, max, min, max));
        // A one-px step of the pointer never moves a value by more than the
        // range allows over the track.
        assert!(slider_value(t, t.x + 60.0, min, max) <= max);
    }

    #[test]
    fn the_notch_card_sits_between_the_first_card_and_batas() {
        for lang in [Lang::Id, Lang::En] {
            let base = State {
                lang,
                notch_width: 190,
                notch_height: 34,
                notch_fill: NotchFill::Solid,
                notch_opacity: 30,
                robot: true,
                ..states()[0].clone()
            };
            let l = layout(Section::Appearance, &base, &Estimate);
            // Preview, the Island card, then Notch, then Jendela.
            let notch = l.cards[2];
            let (window, _, _) = l.segmented(Group::Window).expect("Mode jendela");
            assert!(notch.bottom() < window.y && l.cards[1].bottom() < notch.y);
            assert_eq!(l.cards.len(), 4);
            // The Monitor block (header row, "Monitor utama", padding) on top
            // of the eight rows, each long description adding its extra lines.
            let bare = ROW_H + RADIO_H + MONITOR_BLOCK_PAD + 8.0 * ROW_H;
            assert_eq!(monitor_block_h(&base, 1) + 8.0 * ROW_H, bare);
            let extra = (notch.h - bare) / DESC_LINE_H;
            assert!(extra >= 0.0 && (extra - extra.round()).abs() < 1e-3, "{extra}");
            // Both sliders and the opacity one, in the card, with their labels.
            let sliders: Vec<(SliderId, Rect, i32, bool)> = l
                .controls
                .iter()
                .filter_map(|c| match c {
                    Control::Slider {
                        id,
                        track,
                        value,
                        enabled,
                        ..
                    } => Some((*id, *track, *value, *enabled)),
                    _ => None,
                })
                .collect();
            let ids: Vec<SliderId> = sliders.iter().map(|s| s.0).collect();
            assert_eq!(
                ids,
                [
                    SliderId::NotchWidth,
                    SliderId::NotchHeight,
                    SliderId::NotchOpacity,
                    SliderId::GlassTint,
                    SliderId::GlassBlur
                ]
            );
            for (_, track, _, _) in &sliders {
                assert!(track.y >= notch.y && track.bottom() <= notch.bottom());
                assert!(track.right() < notch.right());
            }
            assert_eq!(
                sliders.iter().map(|s| s.2).collect::<Vec<_>>(),
                [190, 34, 30, 0, 8]
            );
            // The opacity slider is off while the background is solid, and
            // takes no press.
            assert!(!sliders[2].3);
            let hits = l.hits();
            let has = |h: Hit| hits.iter().any(|(x, _)| *x == h);
            assert!(!has(Hit::Slider(SliderId::NotchOpacity)));
            // At the default size Reset is off.
            let all = buttons_of(&l);
            assert!(!button(&all, Hit::NotchReset).2);
            assert_eq!(button(&all, Hit::NotchReset).1, text(lang, Key::NotchReset));
            // The labels read in both languages.
            let labels: Vec<&str> = l.texts.iter().map(|t| t.text.as_str()).collect();
            for key in [
                Key::NotchWidth,
                Key::NotchHeight,
                Key::NotchDefaultSize,
                Key::NotchFill,
                Key::NotchFillDesc,
                Key::NotchOpacity,
            ] {
                assert!(labels.contains(&text(lang, key)), "{lang:?} {key:?}");
            }
            assert!(labels.contains(&"190 px") && labels.contains(&"34 px"));
            assert!(labels.contains(&"30 %"));

            // Transparent with another size: the opacity slider takes
            // presses, Reset too, and the values show.
            let on = State {
                notch_width: 240,
                notch_height: 40,
                notch_fill: NotchFill::Transparent,
                notch_opacity: 0,
                ..base.clone()
            };
            // The opacity row is below the first screenful: scroll to it
            // (the Notch card's top goes just under the title).
            let flat = layout(Section::Appearance, &on, &Estimate);
            let at = State {
                scroll: flat.cards[2].y - VIEW_TOP - 8.0,
                ..on.clone()
            };
            let l = layout(Section::Appearance, &at, &Estimate);
            let controls: Vec<(Hit, bool)> = l
                .controls
                .iter()
                .filter_map(|c| match c {
                    Control::Slider { id, enabled, .. } => Some((Hit::Slider(*id), *enabled)),
                    _ => None,
                })
                .collect();
            assert!(controls.iter().all(|c| matches!(c.0, Hit::Slider(_))));
            assert!(controls.contains(&(Hit::Slider(SliderId::NotchOpacity), true)));
            let all = buttons_of(&l);
            assert!(button(&all, Hit::NotchReset).2);
        }
    }

    #[test]
    fn the_background_choice_follows_the_setting() {
        for fill in NotchFill::ALL {
            let s = State {
                notch_fill: *fill,
                ..states()[0].clone()
            };
            let l = layout(Section::Appearance, &s, &Estimate);
            let selected = l
                .controls
                .iter()
                .find_map(|c| match c {
                    Control::Segmented {
                        group: Group::NotchFill,
                        items,
                        selected,
                        ..
                    } => Some((items.iter().map(|i| i.hit).collect::<Vec<_>>(), *selected)),
                    _ => None,
                })
                .expect("the background segments");
            assert_eq!(
                selected.0,
                [
                    Hit::NotchFill(NotchFill::Solid),
                    Hit::NotchFill(NotchFill::Transparent),
                    Hit::NotchFill(NotchFill::Glass)
                ]
            );
            assert_eq!(NotchFill::ALL[selected.1], *fill);
        }
    }

    #[test]
    fn glass_sliders_use_their_ranges() {
        assert_eq!(SliderId::GlassTint.range(), (0, 80));
        assert_eq!(SliderId::GlassBlur.range(), (8, 48));
    }

    /// The Notch card's glass controls in a layout: the part segments, their
    /// card-level enable flag, the two sliders' enable flags, and every text.
    fn glass_rows(s: &State) -> (Vec<Segment>, bool, Vec<(SliderId, bool)>, Vec<String>) {
        let l = layout(Section::Appearance, s, &Estimate);
        let part = l.controls.iter().find_map(|c| match c {
            Control::Segmented {
                group: Group::GlassPart,
                items,
                enabled,
                ..
            } => Some((items.clone(), *enabled)),
            _ => None,
        });
        let (items, part_on) = part.expect("the glass part segments");
        let sliders = l
            .controls
            .iter()
            .filter_map(|c| match c {
                Control::Slider { id, enabled, .. }
                    if matches!(id, SliderId::GlassTint | SliderId::GlassBlur) =>
                {
                    Some((*id, *enabled))
                }
                _ => None,
            })
            .collect();
        let texts = l.texts.iter().map(|t| t.text.clone()).collect();
        (items, part_on, sliders, texts)
    }

    #[test]
    fn notch_card_has_three_fills_and_glass_rows_enable_only_on_kaca() {
        assert_eq!(NotchFill::ALL.len(), 3);
        for lang in [Lang::Id, Lang::En] {
            let base = State {
                lang,
                notch_style: NotchStyle::Plain,
                glass_tint: 20,
                glass_blur: 36,
                glass_live: false,
                ..states()[0].clone()
            };
            // A long description is laid out as consecutive lines.
            let has = |texts: &[String], key: Key| texts.join(" ").contains(text(lang, key));
            // Solid: the glass rows exist and are off.
            let solid = State { notch_fill: NotchFill::Solid, ..base.clone() };
            let (items, on, sliders, texts) = glass_rows(&solid);
            assert_eq!(
                items.iter().map(|i| i.hit).collect::<Vec<_>>(),
                [Hit::GlassPart(GlassPart::All), Hit::GlassPart(GlassPart::PanelNotices)]
            );
            assert!(!on);
            assert_eq!(
                sliders,
                [(SliderId::GlassTint, false), (SliderId::GlassBlur, false)]
            );
            assert!(has(&texts, Key::NotchFillDesc));
            assert!(has(&texts, Key::GlassPart));
            assert!(has(&texts, Key::GlassTintDesc));
            assert!(texts.iter().any(|t| t == "36"));
            assert!(texts.iter().any(|t| t == "20 %"));

            // Kaca: they are on, Opasitas is off, the glass copy shows.
            let glass = State { notch_fill: NotchFill::Glass, ..base.clone() };
            let (_, on, sliders, texts) = glass_rows(&glass);
            assert!(on);
            assert_eq!(
                sliders,
                [(SliderId::GlassTint, true), (SliderId::GlassBlur, true)]
            );
            assert!(has(&texts, Key::NotchFillGlassDesc));
            assert!(!has(&texts, Key::NotchFillDesc));
            let l = layout(Section::Appearance, &glass, &Estimate);
            assert!(l.controls.iter().any(|c| matches!(
                c,
                Control::Slider { id: SliderId::NotchOpacity, enabled: false, .. }
            )));

            // Live Kaca blurs by a fixed amount: no Buram row, a card one
            // row shorter, and the rest as in classic.
            let card_h = |s: &State| {
                let l = layout(Section::Appearance, s, &Estimate);
                let card = l.cards.iter().find(|c| {
                    l.controls.iter().any(|k| {
                        matches!(k, Control::Slider { id: SliderId::GlassTint, track, .. }
                            if track.y > c.y && track.y < c.y + c.h)
                    })
                });
                card.expect("the notch card").h
            };
            let live = State { glass_live: true, glass_part: GlassPart::All, ..glass.clone() };
            let (_, on, sliders, texts) = glass_rows(&live);
            assert!(on);
            assert_eq!(sliders, [(SliderId::GlassTint, true)]);
            assert!(!has(&texts, Key::GlassBlur));
            assert!(!texts.iter().any(|t| t == "36"));
            let l = layout(Section::Appearance, &live, &Estimate);
            let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
            assert!(!hits.contains(&Hit::Slider(SliderId::GlassBlur)));
            let (_, _, classic, texts) = glass_rows(&glass);
            assert_eq!(classic.len(), 2);
            assert!(has(&texts, Key::GlassBlur));

            // The capture note shows only for live Kaca, and the card grows
            // with the lines it wraps to.
            let note = Key::NotchFillGlassHidden;
            let (_, _, _, classic_texts) = glass_rows(&glass);
            assert!(!has(&classic_texts, note));
            let (_, _, _, live_texts) = glass_rows(&live);
            assert!(has(&live_texts, note));
            let (_, _, _, solid_texts) = glass_rows(&State { glass_live: true, ..solid.clone() });
            assert!(!has(&solid_texts, note));
            let (_, _, _, face_texts) = glass_rows(&State {
                notch_style: NotchStyle::Face,
                robot: true,
                glass_live: true,
                ..glass.clone()
            });
            assert!(!has(&face_texts, note));
            let (_, _, _, off_texts) =
                glass_rows(&State { glass_fallback: true, glass_live: true, ..glass.clone() });
            assert!(!has(&off_texts, note));
            // Glass on the panel and notices only: the closed notch is
            // captured, so the note would be untrue.
            let (_, _, _, panel_texts) =
                glass_rows(&State { glass_part: GlassPart::PanelNotices, ..live.clone() });
            assert!(!has(&panel_texts, note));
            // Joined like the card's other descriptions: no trailing period.
            let joined = live_texts.join(" ");
            assert!(!joined.contains(&format!("{}.", text(lang, note))), "{joined}");
            // The note wraps to extra description lines; the card grows by
            // whole lines on top of the missing Buram row.
            let step = wrapped_row_h(2) - wrapped_row_h(1);
            let grown = card_h(&live) + ROW_H - card_h(&glass);
            assert!(grown > 0.0 && (grown / step).fract() == 0.0, "{grown} vs {step}");

            // Kaca with the fallback active says it turns solid.
            let off = State { glass_fallback: true, ..glass.clone() };
            let (_, _, _, texts) = glass_rows(&off);
            assert!(has(&texts, Key::NotchFillGlassOff));
            assert!(!has(&texts, Key::NotchFillGlassDesc));

            // Kaca under Jadi muka: everything under Isi notch is off.
            let face = State {
                notch_style: NotchStyle::Face,
                robot: true,
                ..glass.clone()
            };
            let (_, on, sliders, texts) = glass_rows(&face);
            assert!(!on);
            assert!(sliders.iter().all(|(_, e)| !e));
            assert!(has(&texts, Key::NotchFillFaceDesc));
            let l = layout(Section::Appearance, &face, &Estimate);
            let hits: Vec<Hit> = l.hits().into_iter().map(|(h, _)| h).collect();
            assert!(!hits.iter().any(|h| matches!(h, Hit::GlassPart(_) | Hit::NotchFill(_))));
            assert!(!hits.contains(&Hit::Slider(SliderId::GlassTint)));
            assert!(!hits.contains(&Hit::Slider(SliderId::GlassBlur)));
        }
    }

    #[test]
    fn glass_copy_is_verbatim_in_both_languages() {
        assert_eq!(text(Lang::Id, Key::NotchFillGlass), "Kaca");
        assert_eq!(text(Lang::En, Key::NotchFillGlass), "Glass");
        assert_eq!(text(Lang::En, Key::GlassPart), "Glass on");
        assert_eq!(text(Lang::En, Key::GlassPartPanel), "Panel & notices");
        assert_eq!(text(Lang::Id, Key::GlassBlur), "Buram");
        assert_eq!(
            text(Lang::Id, Key::NotchFillGlassOff),
            "Sementara solid: penghemat baterai, kontras tinggi, atau transparansi Windows mati"
        );
        assert_eq!(
            text(Lang::En, Key::NotchFillGlassOff),
            "Solid for now: battery saver, high contrast, or Windows transparency is off"
        );
        assert_eq!(
            text(Lang::Id, Key::NotchFillGlassHidden),
            "Selama Kaca aktif, notch tidak ikut di screenshot dan rekaman layar"
        );
        assert_eq!(
            text(Lang::En, Key::NotchFillGlassHidden),
            "While Kaca is on, the notch stays out of screenshots and screen recordings"
        );
        for key in [
            Key::NotchFillGlassHidden,
            Key::NotchFillGlass,
            Key::NotchFillGlassDesc,
            Key::NotchFillGlassOff,
            Key::GlassPart,
            Key::GlassPartPanel,
            Key::GlassTint,
            Key::GlassTintDesc,
            Key::GlassBlur,
        ] {
            assert_ne!(text(Lang::Id, key), text(Lang::En, key), "{key:?}");
            for lang in [Lang::Id, Lang::En] {
                assert!(!text(lang, key).contains('\u{2014}'), "{key:?}");
            }
        }
    }

    #[test]
    fn labels_of_the_notch_card_differ_by_language() {
        for key in [
            Key::NotchWidth,
            Key::NotchHeight,
            Key::NotchFill,
            Key::NotchFillTransparent,
            Key::NotchOpacity,
        ] {
            assert_ne!(text(Lang::Id, key), text(Lang::En, key), "{key:?}");
        }
        // "Isi notch": Solid | Tembus.
        assert_eq!(text(Lang::Id, Key::NotchFill), "Isi notch");
        assert_eq!(text(Lang::Id, Key::NotchFillSolid), "Solid");
        assert_eq!(text(Lang::Id, Key::NotchFillTransparent), "Tembus");
        assert_eq!(text(Lang::En, Key::NotchFill), "Notch fill");
        assert_eq!(text(Lang::En, Key::NotchFillTransparent), "See-through");
        assert_eq!(text(Lang::Id, Key::NotchOpacity), "Opasitas");
    }

    #[test]
    fn every_row_is_recorded_with_its_card_title() {
        for lang in [Lang::Id, Lang::En] {
            let s = base_for(lang);
            let l = layout(Section::Appearance, &s, &Estimate);
            let font = l
                .search_rows
                .iter()
                .find(|r| r.label == text(lang, Key::UiFont))
                .unwrap();
            assert_eq!(font.card.as_deref(), Some(text(lang, Key::GroupIsland)));
            assert!(l.search_rows.iter().all(|r| !r.label.is_empty()));
        }
    }

    #[test]
    fn search_rows_scroll_with_the_content() {
        let mut s = base_for(Lang::Id);
        let top = layout(Section::Features, &s, &Estimate).search_rows[0].rect.y;
        s.scroll = 40.0;
        assert_eq!(
            layout(Section::Features, &s, &Estimate).search_rows[0].rect.y,
            top - 40.0
        );
    }

    #[test]
    fn scroll_to_row_brings_a_far_row_into_the_viewport() {
        let s = base_for(Lang::Id);
        let l = layout(Section::Features, &s, &Estimate);
        let last = l.search_rows.len() - 1;
        let to = scroll_to_row(&l, last);
        assert!(to > 0.0 && to <= l.scroll_max);
        let v = l.viewport.unwrap();
        let r = l.search_rows[last].rect;
        assert!(r.y - to >= v.y && r.y - to + r.h <= v.y + v.h);
        assert_eq!(scroll_to_row(&layout(Section::General, &s, &Estimate), 0), 0.0);
    }

    pub(crate) fn base_for(lang: Lang) -> State<'static> {
        State {
            lang,
            notch_monitor: NotchMonitor::Primary,
            monitors: &[],
            ..states()[0].clone()
        }
    }

    fn hit_of(label: &str, desc: Option<&str>, place: &str) -> SearchHit {
        SearchHit {
            label: label.into(),
            desc: desc.map(str::to_owned),
            place: place.into(),
            mark: None,
        }
    }

    fn searching(lang: Lang, hits: Vec<SearchHit>, query: &str) -> State<'static> {
        State {
            search: Some(SearchView {
                query: query.into(),
                hits,
                ..SearchView::default()
            }),
            ..base_for(lang)
        }
    }

    fn many_hits(n: usize) -> Vec<SearchHit> {
        (0..n)
            .map(|i| hit_of(&format!("Setting {i}"), Some("A description"), "Umum"))
            .collect()
    }

    #[test]
    fn the_search_field_sits_above_the_nav_and_the_nav_still_fits() {
        for lang in [Lang::Id, Lang::En] {
            let l = layout(Section::General, &base_for(lang), &Estimate);
            let (_, field) = l
                .fields
                .iter()
                .find(|(f, _)| *f == Field::Search)
                .copied()
                .expect("the search field");
            assert!(field.y >= l.logo.bottom(), "{field:?} under the logo");
            assert_eq!((field.x, field.w, field.h), (NAV_X, NAV_W, 32.0));
            assert!(l.nav[0].pill.y >= field.bottom() + 8.0, "{lang:?}");
            let last = l.nav.last().unwrap();
            assert!(last.pill.bottom() <= CLIENT_H - 16.0, "{:?}", last.pill);
            assert!(inside(l.search_glyph, field));
            assert_eq!(l.search_glyph.w, 16.0);
            assert!(l.search_clear.is_none(), "no ✕ without a query");
            // The padding around the glyph focuses the field too.
            assert_eq!(l.hit(field.x + 2.0, field.y + 2.0), Some(Hit::SearchField));
            assert_eq!(
                l.hit(field.right() - 2.0, field.y + field.h / 2.0),
                Some(Hit::SearchField)
            );
        }
    }

    #[test]
    fn a_query_adds_the_clear_button_in_the_field() {
        let s = searching(Lang::En, many_hits(1), "notch");
        let l = layout(Section::General, &s, &Estimate);
        let field = l.fields[0].1;
        let x = l.search_clear.expect("the ✕");
        assert!(inside(x, field));
        assert!(!overlaps(x, l.search_glyph));
        assert_eq!(l.hit(x.x + 2.0, x.y + 2.0), Some(Hit::SearchClear));
        assert_eq!(l.hit(field.x + 2.0, field.y + 2.0), Some(Hit::SearchField));
        assert_eq!(
            l.hit(x.x - 2.0, x.y + 12.0),
            Some(Hit::SearchField),
            "left of the ✕"
        );
    }

    #[test]
    fn the_search_hits_have_tips() {
        for lang in [Lang::Id, Lang::En] {
            crate::i18n::set_lang(lang);
            assert_eq!(
                hit_tip(&Hit::SearchClear).unwrap().name.as_deref(),
                Some(text(lang, Key::SearchClear))
            );
        }
    }

    #[test]
    fn searching_lays_out_results_not_the_section() {
        for lang in [Lang::Id, Lang::En] {
            let s = searching(lang, many_hits(3), "set");
            let l = layout(Section::Integrations, &s, &Estimate);
            let n = l
                .controls
                .iter()
                .flat_map(Control::hits)
                .filter(|(h, _)| matches!(h, Hit::SearchResult(_)))
                .count();
            assert_eq!(n, 3);
            assert_eq!(l.title.as_ref().unwrap().text, crate::i18n::search_count(lang, 3));
            assert!(!l.texts.iter().any(|t| t.font == Font::Eyebrow));
            assert_eq!(l.cards.len(), 1);
            assert!(l.texts.iter().any(|t| t.text == text(lang, Key::SearchKeys)));
        }
    }

    #[test]
    fn searching_lays_out_no_section_fields() {
        let s = searching(Lang::En, many_hits(2), "x");
        let l = layout(Section::Integrations, &s, &Estimate);
        let fields: Vec<Field> = l.fields.iter().map(|(f, _)| *f).collect();
        assert_eq!(fields, vec![Field::Search]);
    }

    #[test]
    fn an_empty_result_shows_the_empty_lines() {
        for lang in [Lang::Id, Lang::En] {
            let s = searching(lang, Vec::new(), "zzz");
            let l = layout(Section::General, &s, &Estimate);
            assert!(l.cards.is_empty());
            let t = |k: &str| l.texts.iter().any(|t| t.text == k && t.align == Align::Center);
            assert!(t(&crate::i18n::search_empty(lang, "zzz")));
            assert!(t(text(lang, Key::SettingsSearchEmptyHint)));
            assert_eq!(l.title.as_ref().unwrap().text, crate::i18n::search_count(lang, 0));
        }
    }

    #[test]
    fn results_page_scrolls_and_keeps_the_selected_row_in_view() {
        let s = searching(Lang::En, many_hits(40), "set");
        let l = layout(Section::General, &s, &Estimate);
        assert!(l.scroll_max > 0.0);
        let v = l.viewport.unwrap();
        let sc = search_scroll_for(&l, 39, 0.0);
        assert!(sc > 0.0 && sc <= l.scroll_max);
        let scrolled = layout(
            Section::General,
            &State {
                search: Some(SearchView {
                    scroll: sc,
                    selected: 39,
                    ..s.search.clone().unwrap()
                }),
                ..s.clone()
            },
            &Estimate,
        );
        let row = scrolled.selected_row.expect("selected row");
        assert!(row.y >= v.y - 0.01 && row.bottom() <= v.bottom() + 0.01, "{row:?} {v:?}");
        // Already visible: nothing moves.
        assert_eq!(search_scroll_for(&l, 0, 0.0), 0.0);
        // Back up from the bottom: the smallest move puts row 0 at the top.
        let top = search_scroll_for(&scrolled, 0, sc);
        assert!(top < sc);
    }

    #[test]
    fn result_labels_and_places_fit_their_rows() {
        let hits = vec![
            hit_of(
                "A fairly long setting label",
                Some("With a description"),
                "Integrasi \u{b7} Google Kalender \u{b7} Lanjutan",
            ),
            hit_of("Short", None, "Umum"),
        ];
        for lang in [Lang::Id, Lang::En] {
            let s = searching(lang, hits.clone(), "set");
            let l = layout(Section::General, &s, &Estimate);
            let card = l.cards[0];
            for h in &hits {
                let label = l.texts.iter().find(|t| t.text == h.label).unwrap();
                let place = l.texts.iter().find(|t| t.text == h.place).unwrap();
                assert!(Estimate.width(&label.text, label.font) <= label.rect.w + 0.01);
                assert!(!overlaps(label.rect, place.rect), "{label:?} {place:?}");
                assert!(place.rect.right() <= card.right() - INSET + 0.01);
                assert!(inside(label.rect, card));
            }
        }
    }

    #[test]
    fn the_match_mark_points_into_the_label_text() {
        let mut h = hit_of("Notch size", None, "Tampilan");
        h.mark = Some(0..5);
        let s = searching(Lang::En, vec![h], "notch");
        let l = layout(Section::General, &s, &Estimate);
        let (i, range) = l.marks[0].clone();
        assert_eq!(l.texts[i].text, "Notch size");
        assert_eq!(range, 0..5);
    }

    fn radios(l: &Layout) -> Vec<(Option<Hit>, Rect, bool)> {
        l.controls
            .iter()
            .filter_map(|c| match c {
                Control::Radio {
                    hit,
                    rect,
                    selected,
                } => Some((*hit, *rect, *selected)),
                _ => None,
            })
            .collect()
    }

    fn map_of(l: &Layout) -> Option<(Rect, &[MapItem], Option<usize>)> {
        l.controls.iter().find_map(|c| match c {
            Control::MonitorMap { rect, items, lit } => Some((*rect, items.as_slice(), *lit)),
            _ => None,
        })
    }

    fn has_text(l: &Layout, s: &str) -> bool {
        l.texts.iter().any(|t| t.text == s)
    }

    #[test]
    fn the_notch_card_opens_with_the_monitor_row_and_identify() {
        for lang in [Lang::Id, Lang::En] {
            let s = base_for(lang);
            let l = layout(Section::Appearance, &s, &Estimate);
            let card = l.cards[2];
            let label = l
                .texts
                .iter()
                .find(|t| t.text == text(lang, Key::MonitorChoice))
                .expect("the Monitor label");
            let desc = l
                .texts
                .iter()
                .find(|t| t.text == text(lang, Key::MonitorChoiceDesc))
                .expect("its description");
            assert!(label.rect.y >= card.y && label.rect.y < card.y + ROW_H);
            assert!(desc.rect.y > label.rect.y);
            let all = buttons_of(&l);
            let identify = button(&all, Hit::NotchIdentify);
            assert_eq!(identify.1, text(lang, Key::MonitorIdentify));
            assert!(identify.2, "Tandai always works");
            // The width slider is the first of the old rows, under the block.
            let width = l
                .texts
                .iter()
                .find(|t| t.text == text(lang, Key::NotchWidth))
                .unwrap();
            assert!(width.rect.y >= card.y + monitor_block_h(&s, 1));
            // A divider separates the block from the rows.
            assert!(l.dividers.iter().any(|d| {
                (d.y - (card.y + monitor_block_h(&s, 1))).abs() < 1.0 && d.w > 100.0
            }));
            // Nothing sticks out of the card.
            for (_, r, _) in radios(&l) {
                assert!(r.y >= card.y && r.bottom() <= card.bottom());
                assert!(r.x >= card.x && r.right() <= card.right());
            }
        }
    }

    #[test]
    fn with_no_list_the_card_offers_only_monitor_utama() {
        let l = layout(Section::Appearance, &base_for(Lang::Id), &Estimate);
        assert!(map_of(&l).is_none());
        let r = radios(&l);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].0, Some(Hit::NotchMonitor(MonitorPick::Primary)));
        assert!(r[0].2);
        assert!(!has_text(&l, text(Lang::Id, Key::MonitorOnlyOne)));
    }

    #[test]
    fn one_monitor_shows_the_note_and_two_entries() {
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                monitors: one(),
                ..base_for(lang)
            };
            let l = layout(Section::Appearance, &s, &Estimate);
            assert!(has_text(&l, text(lang, Key::MonitorOnlyOne)));
            let r = radios(&l);
            assert_eq!(r.len(), 2);
            let (_, items, lit) = map_of(&l).expect("the map");
            assert_eq!(items.len(), 1);
            assert_eq!(lit, Some(0));
            // Primary is the choice: only its entry is selected.
            assert_eq!(r.iter().map(|x| x.2).collect::<Vec<_>>(), [true, false]);
            assert!(l.cards[2].h >= monitor_block_h(&s, 2) + 8.0 * ROW_H);
            // The entry says what it is: "1 · name" and the size, primary tagged.
            assert!(has_text(&l, "1 \u{b7} Generic PnP Monitor"));
            let size = text(lang, Key::MonitorPrimaryTag);
            assert!(has_text(&l, &format!("1920\u{d7}1080, {size}")));
            assert!(has_text(&l, &crate::i18n::monitor_now(lang, 1)));
        }
    }

    #[test]
    fn three_monitors_give_a_map_of_three_and_four_entries() {
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                monitors: three(),
                ..base_for(lang)
            };
            let l = layout(Section::Appearance, &s, &Estimate);
            let (area, items, lit) = map_of(&l).expect("the map");
            assert_eq!(items.len(), 3);
            assert_eq!(lit, Some(1), "the primary one is lit");
            let r = radios(&l);
            assert_eq!(r.len(), 4);
            assert!(!has_text(&l, text(lang, Key::MonitorOnlyOne)));
            // The real arrangement: left to right, same size, inside the area.
            assert!(items[0].rect.x < items[1].rect.x && items[1].rect.x < items[2].rect.x);
            for i in items {
                assert!(i.rect.x >= area.x && i.rect.right() <= area.right());
                assert!(i.rect.y >= area.y && i.rect.bottom() <= area.bottom());
            }
            assert!((items[0].rect.w - items[2].rect.w).abs() < 0.01);
            // Only the primary is tagged; the map carries the numbers.
            let tag = format!(", {}", text(lang, Key::MonitorPrimaryTag));
            let tagged = l.texts.iter().filter(|t| t.text.ends_with(&tag)).count();
            assert_eq!(tagged, 1);
            for (i, m) in three().iter().enumerate() {
                assert_eq!(items[i].number, m.number);
                assert_eq!(items[i].index, i);
            }
            // Two screens share a friendly name; both are listed, by number.
            assert!(has_text(&l, "1 \u{b7} DELL U2415"));
            assert!(has_text(&l, "3 \u{b7} DELL U2415"));
            // The first entry is Monitor utama with the primary's number.
            assert!(has_text(&l, text(lang, Key::MonitorPrimary)));
            assert!(has_text(&l, &crate::i18n::monitor_now(lang, 2)));
        }
    }

    #[test]
    fn the_chosen_monitor_is_the_selected_entry_and_the_lit_rectangle() {
        let s = State {
            monitors: three(),
            notch_monitor: NotchMonitor::Chosen {
                path: r"\\?\display#del#3".into(),
                name: "DELL U2415".into(),
            },
            ..base_for(Lang::Id)
        };
        let l = layout(Section::Appearance, &s, &Estimate);
        let r = radios(&l);
        assert_eq!(
            r.iter().map(|x| x.2).collect::<Vec<_>>(),
            [false, false, false, true]
        );
        assert_eq!(map_of(&l).unwrap().2, Some(2));
    }

    #[test]
    fn a_disconnected_saved_monitor_is_listed_selected_and_not_clickable() {
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                monitors: three(),
                notch_monitor: NotchMonitor::Chosen {
                    path: r"\\?\DISPLAY#GONE#9".into(),
                    name: "Samsung Odyssey G7".into(),
                },
                ..base_for(lang)
            };
            let l = layout(Section::Appearance, &s, &Estimate);
            let r = radios(&l);
            assert_eq!(r.len(), 5, "Monitor utama, three screens, the saved one");
            let last = r.last().unwrap();
            assert!(last.2, "it stays selected");
            assert_eq!(last.0, None, "and takes no click");
            assert_eq!(r.iter().filter(|x| x.2).count(), 1);
            assert!(has_text(&l, "Samsung Odyssey G7"));
            assert!(has_text(&l, text(lang, Key::MonitorNotConnected)));
            // No hit anywhere in its row, and the island is on the primary.
            let hits = Control::Radio {
                hit: last.0,
                rect: last.1,
                selected: true,
            }
            .hits();
            assert!(hits.is_empty());
            assert_eq!(map_of(&l).unwrap().2, Some(1));
            assert!(l.cards[2].h >= monitor_block_h(&s, 5) + 8.0 * ROW_H);
        }
        // With no list at all the saved monitor is still shown.
        let s = State {
            notch_monitor: NotchMonitor::Chosen {
                path: "p".into(),
                name: String::new(),
            },
            ..base_for(Lang::En)
        };
        let l = layout(Section::Appearance, &s, &Estimate);
        let r = radios(&l);
        assert_eq!(r.len(), 2);
        assert!(has_text(&l, text(Lang::En, Key::MonitorChoice)));
    }

    #[test]
    fn a_monitor_without_a_path_is_listed_but_takes_no_click() {
        let mut list = three().to_vec();
        list[0].path.clear();
        list[0].selectable = false;
        let list: &'static [MonitorRow] = Box::leak(list.into_boxed_slice());
        let s = State {
            monitors: list,
            ..base_for(Lang::Id)
        };
        let l = layout(Section::Appearance, &s, &Estimate);
        let r = radios(&l);
        assert_eq!(r.len(), 4);
        assert_eq!(r[1].0, None);
        assert!(r[2].0.is_some() && r[3].0.is_some());
        let (_, items, _) = map_of(&l).unwrap();
        let c = Control::MonitorMap {
            rect: Rect::default(),
            items: items.to_vec(),
            lit: None,
        };
        let hits: Vec<Hit> = c.hits().into_iter().map(|h| h.0).collect();
        assert_eq!(
            hits,
            [
                Hit::NotchMonitor(MonitorPick::Entry(1)),
                Hit::NotchMonitor(MonitorPick::Entry(2))
            ]
        );
    }

    #[test]
    fn the_map_and_the_list_hits_pick_the_right_index() {
        let s = State {
            monitors: three(),
            ..base_for(Lang::Id)
        };
        let l = layout(Section::Appearance, &s, &Estimate);
        let (_, items, _) = map_of(&l).unwrap();
        let map = l
            .controls
            .iter()
            .find(|c| matches!(c, Control::MonitorMap { .. }))
            .unwrap();
        for (i, item) in items.iter().enumerate() {
            let centre = (item.rect.x + item.rect.w / 2.0, item.rect.y + item.rect.h / 2.0);
            let hit = map
                .hits()
                .into_iter()
                .find(|(_, r)| r.contains(centre.0, centre.1))
                .map(|h| h.0);
            assert_eq!(hit, Some(Hit::NotchMonitor(MonitorPick::Entry(i as u8))));
        }
        // The list: Monitor utama, then each screen by its place.
        let hits: Vec<Option<Hit>> = radios(&l).iter().map(|r| r.0).collect();
        assert_eq!(
            hits,
            [
                Some(Hit::NotchMonitor(MonitorPick::Primary)),
                Some(Hit::NotchMonitor(MonitorPick::Entry(0))),
                Some(Hit::NotchMonitor(MonitorPick::Entry(1))),
                Some(Hit::NotchMonitor(MonitorPick::Entry(2))),
            ]
        );
        // A click means a choice by device path; the primary is Primary.
        let none = NotchMonitor::Primary;
        assert_eq!(
            monitor_choice(MonitorPick::Entry(2), three(), &none),
            Some(NotchMonitor::Chosen {
                path: r"\\?\DISPLAY#DEL#3".into(),
                name: "DELL U2415".into()
            })
        );
        assert_eq!(monitor_choice(MonitorPick::Primary, three(), &none), None);
        let chosen = NotchMonitor::Chosen {
            path: r"\\?\DISPLAY#DEL#3".into(),
            name: "DELL U2415".into(),
        };
        assert_eq!(
            monitor_choice(MonitorPick::Primary, three(), &chosen),
            Some(NotchMonitor::Primary)
        );
        // The same monitor again, or one that is not there: no change.
        assert_eq!(monitor_choice(MonitorPick::Entry(2), three(), &chosen), None);
        assert_eq!(monitor_choice(MonitorPick::Entry(9), three(), &none), None);
        let mut unnamed = three().to_vec();
        unnamed[0].selectable = false;
        assert_eq!(monitor_choice(MonitorPick::Entry(0), &unnamed, &none), None);
    }

    #[test]
    fn the_map_keeps_the_arrangement_and_fits_its_area() {
        use crate::arrange::Rect as P;
        let area = Rect {
            x: 10.0,
            y: 20.0,
            w: 600.0,
            h: MONITOR_MAP_H,
        };
        // A tall monitor to the right of a wide one, lower: the map keeps it.
        let monitors = [
            P::new(0, 0, 2560, 1440),
            P::new(2560, 300, 1080, 1920),
        ];
        let r = map_rects(&monitors, area);
        assert_eq!(r.len(), 2);
        for m in &r {
            assert!(m.x >= area.x && m.right() <= area.right() + 0.01);
            assert!(m.y >= area.y && m.bottom() <= area.bottom() + 0.01);
        }
        assert!(r[1].x > r[0].right() - 0.01, "side by side");
        assert!(r[1].y > r[0].y, "the right one hangs lower");
        // The scale is shared: the pixel ratio of the widths holds.
        let ratio = (r[0].w + MONITOR_MAP_SPACE) / (r[1].w + MONITOR_MAP_SPACE);
        assert!((ratio - 2560.0 / 1080.0).abs() < 0.01);
        // A small gap, not touching.
        assert!(r[1].x - r[0].right() >= MONITOR_MAP_SPACE - 0.01);
        // One screen fills the height; none gives none.
        let one = map_rects(&[P::new(0, 0, 1920, 1080)], area);
        assert!((one[0].h + MONITOR_MAP_SPACE - MONITOR_MAP_H).abs() < 0.01);
        assert!(map_rects(&[], area).is_empty());
        // It shifts with a scrolled section like any control.
        let mut c = Control::MonitorMap {
            rect: area,
            items: vec![MapItem {
                index: 0,
                rect: one[0],
                number: 1,
                selectable: true,
            }],
            lit: Some(0),
        };
        c.shift(-30.0);
        assert_eq!(c.bounds().y, area.y - 30.0);
    }

    #[test]
    fn labels_of_the_monitor_row_differ_by_language() {
        for key in [
            Key::MonitorChoiceDesc,
            Key::MonitorIdentify,
            Key::MonitorPrimary,
            Key::MonitorPrimaryTag,
            Key::MonitorNotConnected,
            Key::MonitorOnlyOne,
        ] {
            assert_ne!(text(Lang::Id, key), text(Lang::En, key), "{key:?}");
        }
        assert_eq!(text(Lang::Id, Key::MonitorChoice), "Monitor");
        assert_eq!(text(Lang::Id, Key::MonitorChoiceDesc), "Layar tempat notch muncul");
        assert_eq!(text(Lang::En, Key::MonitorChoiceDesc), "Screen the notch shows on");
        assert_eq!(text(Lang::Id, Key::MonitorIdentify), "Tandai");
        assert_eq!(text(Lang::En, Key::MonitorIdentify), "Identify");
        assert_eq!(text(Lang::Id, Key::MonitorPrimary), "Monitor utama");
        assert_eq!(text(Lang::En, Key::MonitorPrimary), "Primary monitor");
        assert_eq!(text(Lang::Id, Key::MonitorNotConnected), "tidak terhubung");
        assert_eq!(text(Lang::En, Key::MonitorNotConnected), "not connected");
        assert_eq!(text(Lang::Id, Key::MonitorOnlyOne), "Cuma satu monitor terdeteksi");
        assert_eq!(text(Lang::En, Key::MonitorOnlyOne), "Only one monitor detected");
        assert_eq!(crate::i18n::monitor_now(Lang::Id, 2), "sekarang: 2");
        assert_eq!(crate::i18n::monitor_now(Lang::En, 2), "now: 2");
        assert_eq!(
            crate::i18n::monitor_size(Lang::Id, 2560, 1440, true),
            "2560\u{d7}1440, utama"
        );
        assert_eq!(
            crate::i18n::monitor_size(Lang::En, 2560, 1440, true),
            "2560\u{d7}1440, primary"
        );
        assert_eq!(crate::i18n::monitor_size(Lang::En, 1920, 1080, false), "1920\u{d7}1080");
    }

    #[test]
    fn the_monitor_block_fits_every_state_in_both_languages() {
        // The estimate is wider than the font draws: every text of the block
        // stays inside its row.
        for s in states() {
            let l = layout(Section::Appearance, &s, &Estimate);
            let card = l.cards[2];
            for (_, r, _) in radios(&l) {
                for t in l.texts.iter().filter(|t| {
                    t.rect.y >= r.y && t.rect.bottom() <= r.bottom() + 0.01 && t.rect.x >= r.x
                }) {
                    assert!(t.rect.right() <= r.right() + 0.01, "{:?}", t.text);
                }
            }
            assert!(card.h > 5.0 * ROW_H);
        }
    }

    #[test]
    fn the_widest_island_fits_the_preview_screen() {
        use crate::config::Style;
        use crate::ui::geometry::{NotchSize, ShapeKind, shape_with_robot_sized};
        // The preview's "screen" is the card less 12 px each side
        // (`preview` in settings_controls.rs); a see-through island adds a
        // checker strip 24 px wider than it on each side.
        let screen_w = CONTENT_W - 24.0;
        for style in [Style::Pill, Style::Notch] {
            for kind in [ShapeKind::MediaCompact, ShapeKind::Idle] {
                let widest = NotchSize::from_px(300, 44);
                let w = shape_with_robot_sized(style, widest, kind, true).w;
                assert!(w + 48.0 <= screen_w, "{style:?} {kind:?} {w} in {screen_w}");
            }
        }
    }

    // ---- One spacing rule and one button size (2026-11-12) ----

    /// The usual states, plus two templates, two saved arrangements and two
    /// muted apps, the own-shortcut form open, and the template editor: every
    /// list and field Settings can show.
    fn full_states() -> Vec<State<'static>> {
        let mut out = states();
        for lang in [Lang::Id, Lang::En] {
            let mut s = susun_state(2, 2);
            s.lang = lang;
            s.muted = vec!["Claude".into(), "Orca".into()];
            out.push(s.clone());
            out.push(State {
                tile_form: Some(TileForm {
                    kind: CustomKind::Url,
                    error: None,
                }),
                ..s.clone()
            });
            let mut e = editor_state(crate::arrange::Node::Leaf, 0, true, false);
            e.lang = lang;
            out.push(e);
        }
        out
    }

    /// `f` for every section of every `full_states` state, at the minimum
    /// size and at a wide one.
    fn every_layout(f: impl Fn(Section, &State, &Layout)) {
        for s in full_states() {
            for section in Section::ALL {
                for client in [(CLIENT_W, CLIENT_H), (1200.0, 900.0)] {
                    let l = layout_in(section, &s, &Estimate, client);
                    f(section, &s, &l);
                }
            }
        }
    }

    #[test]
    fn every_text_button_has_one_size() {
        every_layout(|section, s, l| {
            let mut widths: Vec<(String, f32)> = Vec::new();
            for c in &l.controls {
                let Control::Button(b) = c else { continue };
                if !matches!(
                    b.kind,
                    ButtonKind::Primary | ButtonKind::Secondary | ButtonKind::Confirm
                ) {
                    continue;
                }
                let ctx = format!("{section:?} {:?} {:?} {}", s.lang, b.label, b.rect.w);
                assert_eq!(b.rect.h, BUTTON_H, "{ctx}");
                assert!(b.rect.w >= BUTTON_MIN_W - 0.01, "{ctx}");
                let own = (Estimate.width(&b.label, Font::Control) + 2.0 * BUTTON_PAD)
                    .max(BUTTON_MIN_W);
                // A button that swaps its label (two clicks) or stands in a
                // column or group takes the widest label's width; every
                // other one is its own label's.
                let shared = matches!(
                    b.hit,
                    Hit::NotifClear
                        | Hit::ClipClear
                        | Hit::GoogleDisconnect
                        | Hit::ArrangeSplit(_)
                        | Hit::ArrangeMerge
                        | Hit::TranscriptDownload(_)
                        | Hit::TranscriptCancel
                        | Hit::TranscriptDelete(_)
                );
                if shared {
                    assert!(b.rect.w + 0.01 >= own, "{ctx}");
                    continue;
                }
                assert!((b.rect.w - own).abs() < 0.01, "{ctx}");
                match widths.iter().find(|(l, _)| *l == b.label) {
                    Some((_, w)) => assert_eq!(*w, b.rect.w, "{ctx}"),
                    None => widths.push((b.label.clone(), b.rect.w)),
                }
            }
        });
    }

    #[test]
    fn full_states_have_no_overlaps() {
        let long = "Aplikasi dengan nama yang panjang sekali untuk dicoba".to_owned();
        every_layout(|section, s, l| assert_no_overlaps(section, s.lang, l));
        for lang in [Lang::Id, Lang::En] {
            let mut s = susun_state(2, 2);
            s.lang = lang;
            s.muted = vec![long.clone(), "Orca".into()];
            for i in 0..2 {
                s.arrange.templates[i].name = format!("{long} {i}");
                s.arrange.saved[i].name = format!("{long} {i}");
            }
            for scroll in [0.0, f32::MAX] {
                let s = State { scroll, ..s.clone() };
                let l = layout(Section::Features, &s, &Estimate);
                assert_no_overlaps(Section::Features, lang, &l);
            }
        }
    }

    #[test]
    fn fields_are_as_tall_as_buttons() {
        every_layout(|section, s, l| {
            for (field, r) in l.fields.iter().filter(|(f, _)| *f != Field::Search) {
                assert_eq!(r.h, BUTTON_H, "{section:?} {:?} {field:?}", s.lang);
            }
        });
    }

    #[test]
    fn card_lists_have_a_divider_per_row() {
        for lang in [Lang::Id, Lang::En] {
            for n in [0usize, 2] {
                let mut s = susun_state(n, n);
                s.lang = lang;
                s.muted = (0..n).map(|i| format!("App {i}")).collect();
                let l = layout(Section::Features, &s, &Estimate);
                let mut rows: Vec<String> = Vec::new();
                if n == 0 {
                    for k in [Key::ArrangeNoTemplates, Key::ArrangeNoSaved, Key::NotifMutedNone] {
                        rows.push(text(lang, k).to_owned());
                    }
                } else {
                    rows.extend((0..n).map(|i| format!("T{i}")));
                    rows.extend((0..n).map(|i| format!("S{i}")));
                    rows.extend(s.muted.iter().cloned());
                }
                for row in rows {
                    let t = l
                        .texts
                        .iter()
                        .find(|t| t.text == row)
                        .unwrap_or_else(|| panic!("{lang:?}: no {row:?}"));
                    // A label-only row puts its text 16 below the row's top.
                    let top = t.rect.y - 16.0;
                    assert!(
                        l.dividers.iter().any(|d| (d.y + 0.5 - top).abs() < 1.0),
                        "{lang:?} {n}: no divider above {row:?}"
                    );
                }
                // The cards keep their height in rows.
                let susun = (1 + 1 + n.max(1) + 1 + n.max(1)) as f32 * ROW_H;
                let notif = (7 + n.max(1)) as f32 * ROW_H;
                assert!(l.cards.iter().any(|c| (c.h - susun).abs() < 0.01), "{lang:?} {n}");
                assert!(l.cards.iter().any(|c| (c.h - notif).abs() < 0.01), "{lang:?} {n}");
            }
        }
    }

    #[test]
    fn section_titles_sit_with_their_card() {
        for s in states() {
            let s = State { scroll: 0.0, ..s };
            for section in Section::ALL {
                let l = layout(section, &s, &Estimate);
                let ctx = format!("{section:?} {:?}", s.lang);
                let eyebrows: Vec<&Text> = l
                    .texts
                    .iter()
                    .filter(|t| t.font == Font::Eyebrow && (t.rect.x - (CONTENT_X + 2.0)).abs() < 0.01)
                    .collect();
                for (i, e) in eyebrows.iter().enumerate() {
                    let below = l
                        .cards
                        .iter()
                        .filter(|c| c.y >= e.rect.bottom() - 0.01)
                        .map(|c| c.y)
                        .fold(f32::MAX, f32::min);
                    assert!(
                        (below - (e.rect.bottom() + EYEBROW_GAP)).abs() < 0.01,
                        "{ctx}: {:?} is {} above its card",
                        e.text,
                        below - e.rect.bottom()
                    );
                    // What is above it: cards, texts and controls of the
                    // column (not the page title).
                    let mut above: Vec<f32> = l.cards.iter().map(|c| c.bottom()).collect();
                    above.extend(
                        l.texts
                            .iter()
                            .filter(|t| t.rect.x >= CONTENT_X - 0.01)
                            .map(|t| t.rect.bottom()),
                    );
                    above.extend(l.controls.iter().map(|c| c.bounds().bottom()));
                    above.extend(l.about_logo.iter().map(|r| r.bottom()));
                    let above = above
                        .into_iter()
                        .filter(|b| *b <= e.rect.y + 0.01)
                        .fold(f32::MIN, f32::max);
                    if i == 0 && above < FIRST_CARD_Y - 0.01 {
                        assert_eq!(e.rect.y, FIRST_CARD_Y, "{ctx}: {:?}", e.text);
                    } else {
                        assert!(
                            (e.rect.y - above - GROUP_GAP).abs() < 0.01,
                            "{ctx}: {:?} is {} below what is above it",
                            e.text,
                            e.rect.y - above
                        );
                    }
                }
                // What sits on an eyebrow's line follows it.
                if section == Section::Widgets {
                    let gallery = text(s.lang, Key::GroupWidgetsGallery).to_uppercase();
                    let e = eyebrows.iter().find(|t| t.text == gallery).expect("gallery");
                    let count = crate::widgets::sticky::on_desktop_label(s.lang, s.sticky_count + s.countdown_count);
                    let c = l.texts.iter().find(|t| t.text == count).expect("count");
                    assert_eq!(c.rect.y, e.rect.y, "{ctx}");
                }
                if section == Section::Integrations {
                    let google = text(s.lang, Key::GoogleCalendar).to_uppercase();
                    let e = eyebrows.iter().find(|t| t.text == google).expect("google");
                    let guide = l
                        .controls
                        .iter()
                        .find_map(|c| match c {
                            Control::Button(b) if b.hit == Hit::GoogleGuide => Some(b.rect),
                            _ => None,
                        })
                        .expect("guide");
                    assert!((guide.y + guide.h / 2.0 - (e.rect.y + e.rect.h / 2.0)).abs() < 0.01);
                }
            }
        }
    }

    #[test]
    fn footnotes_and_blocks_share_padding() {
        let divider_at = |l: &Layout, y: f32| l.dividers.iter().any(|d| (d.y + 0.5 - y).abs() < 0.01);
        for lang in [Lang::Id, Lang::En] {
            let s = State {
                lang,
                robot: true,
                scroll: 0.0,
                monitors: three(),
                ..states()[0].clone()
            };
            // Kucing: the Sapaan periods line under its toggle, then the
            // sleep row, then the accessory tiles.
            let l = layout(Section::Cat, &s, &Estimate);
            let card = *l.cards.last().unwrap();
            let periods = crate::i18n::greeting_periods_line(lang);
            let lines: Vec<&Text> = l
                .texts
                .iter()
                .filter(|t| {
                    inside(t.rect, card)
                        && t.rect.y >= card.y + ROW_H
                        && periods.contains(t.text.as_str())
                })
                .collect();
            assert!(divider_at(&l, card.y + ROW_H), "{lang:?}");
            assert_eq!(lines[0].rect.y, card.y + ROW_H + NOTE_PAD, "{lang:?}");
            let last = lines.last().unwrap().rect;
            assert!(divider_at(&l, last.bottom() + NOTE_PAD), "{lang:?}");
            assert_eq!(card.bottom(), last.bottom() + NOTE_PAD + ROW_H, "{lang:?}");
            let tiles = l
                .controls
                .iter()
                .find_map(|c| match c {
                    // The last tile: eleven tiles may wrap into two rows.
                    Control::AccessoryTiles { items, .. } => items.last().map(|i| i.1),
                    _ => None,
                })
                .expect("tiles");
            let card = l.cards.iter().find(|c| inside(tiles, **c)).expect("its card");
            assert_eq!(card.bottom(), tiles.bottom() + BLOCK_PAD, "{lang:?}");

            // Fitur: the Live captions model note.
            let l = layout(Section::Features, &s, &Estimate);
            let note = text(lang, Key::CapModelNote);
            let t = l.texts.iter().find(|t| t.text == note).expect("note").rect;
            let card = l.cards.iter().find(|c| inside(t, **c)).expect("its card");
            assert!(divider_at(&l, t.y - NOTE_PAD), "{lang:?}");
            assert_eq!(card.bottom(), t.bottom() + NOTE_PAD, "{lang:?}");

            // Tampilan: the monitor list ends BLOCK_PAD under the last
            // radio's label line (20 high, centred in its row).
            let l = layout(Section::Appearance, &s, &Estimate);
            let last = l
                .controls
                .iter()
                .filter_map(|c| match c {
                    Control::Radio { rect, .. } => Some(*rect),
                    _ => None,
                })
                .last()
                .expect("radios");
            let line_bottom = last.y + (RADIO_H + 20.0) / 2.0;
            assert!(divider_at(&l, line_bottom + BLOCK_PAD), "{lang:?}");
        }
    }

    #[test]
    fn the_top_fades_only_while_scrolled() {
        let at = |section: Section, scroll: f32| {
            let s = State {
                scroll,
                ..states()[0].clone()
            };
            layout(section, &s, &Estimate)
        };
        assert_eq!(at(Section::Features, 0.0).top_fade(), None);
        let l = at(Section::Features, 100.0);
        let v = l.viewport.expect("Fitur scrolls");
        assert_eq!(
            l.top_fade(),
            Some(Rect {
                x: v.x,
                y: VIEW_TOP,
                w: v.w,
                h: SCROLL_FADE_H,
            })
        );
        // It ends where a section's first title rests, so a card jumped to
        // (its title at `FIRST_CARD_Y`) is never dimmed.
        assert_eq!(VIEW_TOP + SCROLL_FADE_H, FIRST_CARD_Y);
        for scroll in [0.0, 100.0, 1e6] {
            assert_eq!(at(Section::Integrations, scroll).top_fade(), None);
        }
    }

    mod tips {
        use super::*;
        use crate::ui::tooltip::KeyHint;

        const LANGS: [Lang; 2] = [Lang::Id, Lang::En];

        fn with_tip() -> Vec<Hit> {
            vec![
                Hit::PageMove(Page::Calendar, -1),
                Hit::PageMove(Page::Calendar, 1),
                Hit::TileMove(0, -1),
                Hit::TileMove(0, 1),
                Hit::PageGrip(Page::Calendar),
                Hit::TileGrip(0),
                Hit::HotkeyReset(HotkeyId::Search),
                Hit::WidgetAdd,
                Hit::WidgetCard,
                Hit::CountdownAdd,
                Hit::WidgetBack,
                Hit::Repo,
                Hit::Surface(Surface::Plum),
                Hit::CatColor(CatColor::Calico),
                Hit::CatAccessory(CatAccessory::Bow),
                Hit::MascotPlayInfo(false),
                Hit::MascotPlayInfo(true),
            ]
        }

        #[test]
        fn the_play_info_button_says_whether_it_shows_or_hides() {
            for (lang, show, hide) in [
                (Lang::Id, "Lihat penjelasan", "Sembunyikan penjelasan"),
                (Lang::En, "Show what these mean", "Hide the explanation"),
            ] {
                crate::i18n::set_lang(lang);
                let name = |open| hit_tip(&Hit::MascotPlayInfo(open)).unwrap().name;
                assert_eq!(name(false).as_deref(), Some(show), "{lang:?}");
                assert_eq!(name(true).as_deref(), Some(hide), "{lang:?}");
            }
        }

        #[test]
        fn the_icon_only_controls_have_a_tip_in_both_languages() {
            for lang in LANGS {
                crate::i18n::set_lang(lang);
                for hit in with_tip() {
                    let tip = hit_tip(&hit).unwrap_or_else(|| panic!("{hit:?}"));
                    assert!(
                        tip.name.as_deref().is_some_and(|n| !n.is_empty()),
                        "{lang:?} {hit:?}"
                    );
                }
            }
        }

        #[test]
        fn steppers_and_accent_swatches_have_none() {
            for hit in [
                Hit::ClipItems(1),
                Hit::ClipItems(-1),
                Hit::NotifItems(1),
                Hit::Battery(-1),
                Hit::DiskWarn(1),
                Hit::RobotSleep(-1),
                Hit::Accent(Accent::Terracotta),
                Hit::Nav(Section::Panel),
                Hit::Autostart,
            ] {
                assert!(hit_tip(&hit).is_none(), "{hit:?}");
            }
        }

        #[test]
        fn a_hotkey_reset_says_what_it_becomes() {
            for lang in LANGS {
                crate::i18n::set_lang(lang);
                let about = hit_tip(&Hit::HotkeyReset(HotkeyId::LyricsCard))
                    .unwrap()
                    .about
                    .unwrap();
                assert!(about.contains("Ctrl+Alt+L"), "{about}");
                let none = hit_tip(&Hit::HotkeyReset(HotkeyId::Clipboard))
                    .unwrap()
                    .about
                    .unwrap();
                assert_eq!(none, text(lang, Key::TipResetNone));
                assert!(!none.contains("Ctrl"));
            }
            assert_eq!(
                crate::i18n::reset_to(Lang::En, Some("Ctrl+Alt+L".into())),
                "Becomes Ctrl+Alt+L."
            );
            assert_eq!(
                crate::i18n::reset_to(Lang::Id, Some("Ctrl+Alt+L".into())),
                "Jadi Ctrl+Alt+L."
            );
        }

        #[test]
        fn the_new_note_plus_shows_its_hotkey() {
            let tip = hit_tip(&Hit::WidgetAdd).unwrap();
            assert_eq!(tip.keys, [KeyHint::Hotkey(HotkeyId::StickyNote)]);
        }

        #[test]
        fn up_and_down_and_the_grip_have_their_own_names() {
            for lang in LANGS {
                crate::i18n::set_lang(lang);
                let up = hit_tip(&Hit::PageMove(Page::Calendar, -1)).unwrap().name;
                let down = hit_tip(&Hit::PageMove(Page::Calendar, 1)).unwrap().name;
                let tile_up = hit_tip(&Hit::TileMove(2, -1)).unwrap().name;
                let grip = hit_tip(&Hit::PageGrip(Page::Calendar)).unwrap().name;
                assert_ne!(up, down);
                assert_eq!(up, tile_up);
                assert_ne!(up, grip);
            }
        }

        #[test]
        fn swatches_use_the_names_the_rows_already_have() {
            for lang in LANGS {
                crate::i18n::set_lang(lang);
                assert_eq!(
                    hit_tip(&Hit::Surface(Surface::Sea)).unwrap().name.as_deref(),
                    Some(text(lang, surface_key(Surface::Sea)))
                );
                assert_eq!(
                    hit_tip(&Hit::CatColor(CatColor::Black)).unwrap().name.as_deref(),
                    Some(text(lang, cat_color_key(CatColor::Black)))
                );
                assert_eq!(
                    hit_tip(&Hit::CatAccessory(CatAccessory::Crown)).unwrap().name.as_deref(),
                    Some(text(lang, accessory_key(CatAccessory::Crown)))
                );
            }
        }

        #[test]
        fn a_monitor_map_entry_is_named_like_its_list_entry() {
            let m = row(2, 1920, false, "LG 27UL", "p2");
            let tip = monitor_tip(&m);
            assert_eq!(tip.name.as_deref(), Some("2 \u{b7} LG 27UL"));
            assert!(tip.about.is_none());
        }

        #[test]
        fn no_tip_text_has_an_em_dash() {
            for lang in LANGS {
                crate::i18n::set_lang(lang);
                for hit in with_tip() {
                    let tip = hit_tip(&hit).unwrap();
                    for s in tip.name.iter().chain(tip.about.iter()) {
                        assert!(!s.contains('\u{2014}'), "{lang:?} {hit:?}: {s}");
                    }
                }
            }
        }
    }
}
