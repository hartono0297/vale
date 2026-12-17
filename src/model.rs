use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::NaiveDate;

use crate::arrange::ArrangeEvent;
use crate::audio::MixerRow;
use crate::calendar::CalendarSnapshot;
use crate::clean::{CleanCat, CleanEvent, CleanMode};
use crate::cli::CliEvent;
use crate::clipboard::image::Thumb;
use crate::clipboard::preview::Loaded;
use crate::config::{NotesView, OpenMode, PhoneNet, ToastStyle};
use crate::devices::DevicesEvent;
use crate::greeting::DayPeriod;
use crate::lyrics::LyricsFound;
use crate::mole::{MoleEvent, MoleOpt, MoleOpts};
use crate::pages::PanelPages;
use crate::pomodoro::PomoSettings;
use crate::screenshot::{FileCandidate, FileOutcome};
use crate::search::AppEntry;
use crate::search_details::Detail;
use crate::search_files::FileEntry;
use crate::system::SystemSample;
use crate::tiles::{CustomTile, ShortcutTiles};
use crate::update::UpdateEvent;

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    /// Identifies the notice for de-duplication and tests; not shown to the user.
    pub key: String,
    pub source: String,
    pub title: String,
    pub body: String,
    pub kind: NoticeKind,
}

/// A Windows toast as the poller caught it, before anything decides where it
/// goes (`notif::route_toast`): the notch notice it makes, when it was
/// caught, and the app's logo the first time this run it was seen.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub notice: Notice,
    /// Unix seconds.
    pub at: i64,
    /// The logo key (`notif::logo_key`) and the picture, at most 48 x 48.
    pub logo: Option<(String, Thumb)>,
    /// Caught by the first read after the poller was paused (locked screen,
    /// display off): it goes to the history by the usual rules but never to
    /// the notch.
    pub quiet: bool,
}

/// What a notice made from a real Windows toast carries
/// (`sources::notifications::to_notice` only).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToastOrigin {
    /// The web site of a browser notification, when Windows gave it
    /// ("web.telegram.org").
    pub site: Option<String>,
}

/// `Notice::key` of a copy preview of an image: its badge spot is the
/// thumbnail, never Bata.
pub const CLIP_IMAGE_KEY: &str = "clip-preview-image";
/// `Notice::key` of a copy preview of text or files.
pub const CLIP_PREVIEW_KEY: &str = "clip-preview";

#[derive(Clone, Debug, PartialEq)]
pub enum NoticeKind {
    App {
        app_id: Option<String>,
        /// Set only by `sources::notifications::to_notice`: this notice comes
        /// from a real Windows toast, so the notch shows the app's logo and
        /// name. Island-owned App notices carry `None`.
        toast: Option<ToastOrigin>,
    },
    ClaudeDone {
        session_id: String,
    },
    /// Sticky: stays until the same session shows activity or finishes.
    ClaudeWaiting {
        session_id: String,
    },
    BatteryLow,
    /// A pomodoro phase ended; clicking it starts the next phase.
    Pomodoro,
    /// Sticky like `ClaudeWaiting`: a reminder whose time came. Clicking it
    /// marks it done (or moves a repeating one to its next time).
    Reminder {
        id: String,
    },
    /// The cat's greeting for a part of the day (`period` picks its face and
    /// words): events and reminders, from Bata. Shows `GREETING_DURATION`,
    /// never in fullscreen.
    Greeting {
        period: DayPeriod,
    },
    /// The mascot's nudge to bed at `hour` (1 to 4, by the clock): it gets
    /// sleepier each hour. Shows `SLEEP_REMINDER_DURATION`, never in fullscreen.
    SleepReminder {
        hour: u8,
    },
    /// A fixed drive below the disk limit, or RAM above its limit for a
    /// minute (`system::WarnMonitor`). Clicking it opens the panel on the
    /// System page.
    SystemLow,
    /// The cleaner finished: what it freed, measured on the drive (Bata
    /// happy). Temporary; a click only dismisses it.
    CleanDone,
    /// A Mole clean finished: the free space the island measured (Bata
    /// happy, a "Log" chip). A click opens the cleaner on Mole's log.
    MoleDone,
    /// A Mole clean failed or stopped (Bata low, "Log"). Sticky like a
    /// reminder: it stays until clicked, which opens Mole's log.
    MoleFailed,
    /// "Disalin": an entry was copied from the island (or, with the setting,
    /// any copy). Short (`COPIED_DURATION`); a newer one replaces it.
    Copied,
    /// A copy made in another app: a preview of what is now in the history
    /// (entry `id`: text lines, an image thumbnail or the files), with a
    /// "Riwayat" chip. Lasts `CLIP_NOTICE_DURATION`; only the latest is kept
    /// (it replaces a `Copied` too). A click opens the Clipboard page.
    ClipPreview {
        id: u64,
    },
    /// The big screenshot preview (`ShapeKind::NoticeShot`): its thumbnail,
    /// size and Salin lagi / Simpan / Hapus. `shot` names `App`'s screenshot
    /// state; it shows `secs` from when it becomes current (never expiring
    /// under the pointer), and only a true full-time expiry with
    /// `delete_if_ignored` ("Jika diabaikan: Hapus") asks to delete.
    Screenshot {
        shot: u64,
        secs: u32,
        delete_if_ignored: bool,
    },
    /// "Disimpan · Pictures\Screenshots · klik untuk buka" after a save (Bata
    /// happy). `path` is the saved file: a click on the body reveals it in
    /// Explorer (`Effect::RevealFile`). `None` when there is no file ("Belum
    /// ada file", "Gagal menyimpan"): a click only dismisses.
    ShotSaved {
        path: Option<PathBuf>,
    },
    /// "Dihapus · clipboard dikosongkan" after Hapus (Bata idle).
    ShotDeleted,
    /// A flash drive or disk was plugged in: "Buka" opens Explorer on its
    /// first drive letter.
    DevicePlugged {
        letter: char,
    },
    /// Vale's Eject finished: "Aman dicabut". Temporary; a click dismisses.
    DeviceSafe,
    /// Susun arranged the windows: "Tersusun · n jendela", with "Batalkan"
    /// and (after a pick, not a saved run) "Simpan…". Lasts about 3 s, held
    /// under the pointer and while the name field is up.
    Arranged {
        save: ArrangeSave,
    },
    /// "Vale 3.11.0 tersedia" with the chips "Update" and "Nanti" (`version`
    /// is X.Y.Z). Sticky (one slot, any version): it stays until "Update"
    /// installs it, "Nanti" sets it aside, or the install starts elsewhere.
    UpdateAvailable {
        version: String,
    },
    /// "Mengunduh pembaruan… 42%": one at a time, replaced in place as the
    /// percent moves, gone 15 s after the last one.
    UpdateProgress {
        pct: u8,
    },
    /// "Update gagal: <alasan>" with the chip "Lihat rilis" (the releases
    /// page). A click opens it.
    UpdateFailed,
    /// "Vale sudah versi terbaru", "Diperbarui ke X.Y.Z", the debug-build
    /// note: temporary, a click dismisses.
    UpdateInfo,
    /// "Diperbarui ke X.Y.Z · klik untuk lihat apa yang baru" after a version
    /// change: a click on the body opens Settings at the "Apa yang baru"
    /// card (`Effect::OpenWhatsNew`).
    WhatsNew,
    /// A sticky note's reminder went off: the note's title over its time,
    /// with the chips "Tunda 10 mnt" and "Buka". Sticky like `Reminder` (one
    /// slot per note `id`, hidden in fullscreen, no close button); a click on
    /// the body is "Buka".
    StickyReminder {
        id: String,
    },
    /// A countdown card arrived: its title over "Hari ini!" or "Sekarang ·
    /// 17.00" (Bata happy). Shown once per countdown `id`; an ordinary timed
    /// notice with the close button, a click only dismisses it.
    Countdown {
        id: String,
    },
    /// "Rekaman tersimpan · 42 mnt · klik untuk buka" (Bata happy), and
    /// "Video tersimpan" for a screen recording. A click on the body shows
    /// `path` in Explorer (`Effect::RevealFile`). `offer` adds one chip:
    /// "Transkrip" queues a transcript, "Pengaturan" opens the Transkrip
    /// card of Settings (`Hit::RecTranscribeChip`,
    /// `Hit::RecTranscriptSetup`); neither reveals the file. `thumb` names
    /// the saved video's thumbnail in `App`'s screen recording state; an
    /// audio recording has none.
    RecSaved {
        path: PathBuf,
        offer: TranscriptOffer,
        thumb: Option<u64>,
    },
    /// "Rekaman gagal" with the reason (Bata sad). A click dismisses, or,
    /// with `reveal` (the audio kept in a `.m4a.part`), shows that file in
    /// Explorer (`Effect::RevealFile`).
    RecFailed {
        reveal: Option<PathBuf>,
    },
    /// Windows refused the mic. A click opens its privacy page
    /// (`Effect::RecMicSettings`).
    RecMicDenied,
    /// Windows refused to write in the recordings folder `dir` (Controlled
    /// folder access). A click opens the recordings folder picker
    /// (`Effect::RecPickFolder`).
    RecFolderBlocked {
        dir: PathBuf,
    },
    /// A short word about a recording: the one-time "ask everyone first" and
    /// a source that dropped out. A click dismisses.
    RecInfo,
    /// "Transkrip siap" (Bata happy). A click opens the transcript window of
    /// `audio` (`Effect::OpenTranscript`).
    TranscriptReady {
        audio: PathBuf,
    },
    /// "Transkrip gagal" with the reason (Bata sad). A click opens the
    /// transcript window of `audio`, which says it again.
    TranscriptFailed {
        audio: PathBuf,
    },
    /// A short word about transcripts (the model is ready, a download
    /// failed, saved as a note, "belum nyala"). A click dismisses.
    TranscriptInfo,
    /// The "Bikin transkrip" word of `audio`. Like `TranscriptInfo` (a click
    /// dismisses, no action), but it carries the audio so the queue can drop
    /// it when that transcript ends before the word ever showed.
    TranscriptStarting {
        audio: PathBuf,
    },
    /// The same kind of word, but a click opens Settings at the Transkrip
    /// card (`Effect::OpenTranscriptSettings`).
    TranscriptSettings,
}

/// What the "Rekaman tersimpan" notice offers about a transcript.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TranscriptOffer {
    /// Nothing: transcripts are off, or the recording is not worth one.
    None,
    /// The chip "Transkrip" queues one.
    Transcribe,
    /// The chip "Pengaturan": the transcript still needs setting up.
    Setup,
}

/// The transcript mark of a row in the Rekam page's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowTranscript {
    /// Transcripts are off: the pill says so and a click explains.
    Off,
    /// None yet: the pill "Transkrip" queues one.
    None,
    /// In the queue ("Antre").
    Queued,
    /// Held while a recording runs ("Menunggu").
    Waiting,
    /// Running, 0 to 100 percent.
    Running(u8),
    /// Done: the pill opens the transcript.
    Done,
    /// Failed: the pill opens the transcript window, which says why.
    Failed,
}

/// What the Arranged notice offers beside "Batalkan".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangeSave {
    /// A saved arrangement ran: undo only.
    None,
    /// "Simpan…".
    Offer,
    /// Twelve are saved already: "Simpan…" is off and says the list is full.
    Full,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub art: Option<Vec<u8>>,
    /// The shown session's AppUserModelId. Browser tabs share one, so it is
    /// a label for the log, not a way to find the session.
    pub source_app: String,
    /// An id the watcher gives the shown session, 0 when unknown (demo,
    /// tests). Transport commands go to the session with this key.
    pub session_key: u64,
    /// The shown session lets a seek through (`IsPlaybackPositionEnabled`);
    /// false when unknown or unreadable. The lyrics card shows its click-to-
    /// seek affordance only with it.
    pub can_seek: bool,
}

/// Where the current track's playback was at a known moment, from the media
/// session's timeline. While it plays, the position at `now` is `position_ms
/// + (now − updated) × rate` (`lyrics::position_at`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    pub position_ms: u64,
    /// The track's length; 0 when the player does not report one.
    pub end_ms: u64,
    /// When `position_ms` was true.
    pub updated: Instant,
    /// The playback rate (1.0 normally; a player may play faster or slower).
    pub rate: f32,
}

/// Which sources an audio recording takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecSources {
    pub mic: bool,
    pub system: bool,
}

/// One finished recording in the Rekam page's list.
#[derive(Clone, Debug, PartialEq)]
pub struct RecEntry {
    pub path: PathBuf,
    /// The sidecar's title, or the time the recording started when it has none.
    pub title: String,
    /// When it started, local time (the page groups the list by its day).
    pub started_at: chrono::NaiveDateTime,
    pub duration: Duration,
    /// A `.m4a.part` a crash left: the page says "belum selesai" instead of
    /// a length (it still plays, and a click still shows it).
    pub unfinished: bool,
    /// A video recorded without sound: nothing in it to transcribe.
    pub silent: bool,
    /// The row's transcript pill.
    pub transcript: RowTranscript,
}

impl RecEntry {
    /// Whether the row shows its transcript pill: not a recording still
    /// being written, and not a silent video (unless a transcript of it was
    /// asked for anyway, which the pill then follows).
    pub fn has_pill(&self) -> bool {
        let nothing_asked = matches!(self.transcript, RowTranscript::None | RowTranscript::Off);
        !self.unfinished && !(self.silent && nothing_asked)
    }
}

/// The two kinds of recording. Only one runs at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecKind {
    /// Sound only, to an `.m4a`.
    #[default]
    Audio,
    /// The screen, to an `.mp4`.
    Screen,
}

/// What reaches `App` about a screen recording, tagged in `Event::Screen`
/// with the session it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenNote {
    /// The start thread is done; `App` joins it for the recorder.
    Started,
    /// The capture ended by itself (the window closed, the display went).
    Ended,
    /// The stop thread is done.
    Stopped,
    /// The word of the audio recorder feeding the video's track.
    Audio(crate::recorder::RecEvent),
}

/// What reaches `App` about a recording, tagged in `Event::Rec` with the
/// session it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecNote {
    /// The writer thread's word.
    Recorder(crate::recorder::RecEvent),
    /// The start thread is done; `App` joins it for the recorder.
    Started,
    /// The stop thread is done (the writer's word came before).
    Stopped,
}

/// A recording in progress, as the notch and the Rekam page show it. The
/// levels are not here: they change many times a second and ride the frame.
#[derive(Clone, Debug, PartialEq)]
pub struct RecStatus {
    pub kind: RecKind,
    pub started: Instant,
    /// The paused spans already over.
    pub paused_total: Duration,
    /// When the pause now running began.
    pub paused_since: Option<Instant>,
    pub sources: RecSources,
    /// Which sources are muted, `[mic, system]`.
    pub muted: [bool; 2],
    /// A screen recording whose video is zoomed in: the level (the notch
    /// shows it). `None` for audio, and for a video at 1x.
    pub zoom: Option<f64>,
}

impl RecStatus {
    /// The recorded time at `now`: the time since the start without the
    /// paused spans, and frozen while paused.
    pub fn elapsed(&self, now: Instant) -> Duration {
        let until = self.paused_since.unwrap_or(now).max(self.started);
        until
            .saturating_duration_since(self.started)
            .saturating_sub(self.paused_total)
    }

    pub fn paused(&self) -> bool {
        self.paused_since.is_some()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The recording (audio or screen, `RecStatus::kind`) started, paused,
    /// resumed or ended (`None`); the notch shows `View::RecordCompact`
    /// while one runs.
    RecStatus(Option<RecStatus>),
    /// The newest recordings found in the folder (at most `RECENT_LIMIT`;
    /// the page shows fewer) and how many the folder holds in all.
    RecRecent(Vec<RecEntry>, usize),
    /// The same list with the queue's transcript marks over it, put on show
    /// again after a mark changed (`App` keeps the unmarked scan apart).
    RecMarks(Vec<RecEntry>),
    /// What a recording's threads reported, with the session number they
    /// belong to (`App` handles it; the reducer ignores it).
    Rec(u64, RecNote),
    /// The same for a screen recording's threads.
    Screen(u64, ScreenNote),
    /// The 3-2-1 before a screen recording: the number to show, `None` when
    /// it ends (the recording starts, or Esc cancelled it). The notch shows
    /// `View::ScreenCountdown` meanwhile.
    ScreenCountdown(Option<u8>),
    /// The newest screen recordings found in the video folder, for the
    /// Rekam page's Layar tab, and how many the folder holds in all.
    VideoRecent(Vec<RecEntry>, usize),
    /// The same list with the queue's transcript marks over it.
    VideoMarks(Vec<RecEntry>),
    /// What a transcript job's thread reported, with the job id (`App`
    /// handles it; the reducer ignores it).
    Transcribe(u64, crate::transcribe::runner::Event),
    /// What a model download reported, with the download id (the same).
    TranscribeDownload(u64, crate::transcribe::download::Event),
    /// What a caption worker's thread reported, with the worker id (the
    /// same).
    Captions(u64, crate::captions::worker::Event),
    /// The newest caption text for the notch; `None` clears it (captions
    /// off, "Caption di notch" off, or eight seconds of silence).
    CaptionLine(Option<String>),
    /// `None` means no media session is active.
    Media(Option<MediaInfo>),
    /// The session's timeline (seek, track change, play/pause); `None` when
    /// it reports none. Sent apart from `Media` so a seek never resends art.
    MediaTimeline(Option<Timeline>),
    /// Synced lyrics for the current track exist (`App` decides); the
    /// compact media view may show them.
    LyricsReady(bool),
    /// The "Lirik di notch" setting, at startup and when the settings window
    /// changes it.
    LyricsSetting(bool),
    /// A lookup by the lyrics worker finished; `App` keeps it, the reducer
    /// ignores it.
    Lyrics(LyricsFound),
    Notice(Notice),
    /// A fresh Windows toast from the poller (never muted or filtered
    /// there). `App` routes it: the notch (`Notice`) and the Notifikasi
    /// history; the reducer ignores it.
    Toast(Toast),
    /// A worker of the self-update (`update.rs`): a check, the download's
    /// progress or its end. `App` handles it; the reducer ignores it.
    Update(UpdateEvent),
    ClaudeActivity {
        session_id: String,
    },
    Fullscreen(bool),
    Hover(bool),
    Click(Hit),
    /// Raw `WM_MOUSEWHEEL` delta: +120 per notch away from the user.
    Wheel(i32),
    /// A sideways flick (a touchpad's two-finger swipe, a tilt wheel) over
    /// the open panel: exactly one page, right (`next`) or left, in the
    /// order and with the skips of the vertical wheel. `App` makes the flick
    /// (one per scroll) and decides where it counts; the reducer applies the
    /// wheel's own rules (the sticky reminder's peek, never the search).
    PageFlick {
        next: bool,
    },
    /// A note, event or reminder editor window opened (true) or closed (false).
    EditorOpen(bool),
    /// One of Vale's own dropdowns (`menu_pop`) opened from the panel (true)
    /// or went (false). It holds the panel open like an editor.
    MenuOpen(bool),
    /// The local date rolled over.
    Today(NaiveDate),
    /// The reminder was edited, deleted or dismissed elsewhere: its sticky
    /// notice goes.
    ReminderCleared(String),
    /// A sticky note's reminder was snoozed, cleared, opened or its note
    /// went: its sticky notice goes.
    StickyReminderCleared(String),
    /// A check found no newer release (the one offered was pulled): `App`
    /// forgot it, so the sticky update offer goes too.
    UpdateWithdrawn,
    /// The CLI page's input has the keyboard (true) or lost it: like an open
    /// editor, it keeps the panel open meanwhile.
    CliFocus(bool),
    /// The Clipboard page's search field has the keyboard (true) or lost it;
    /// it keeps the panel open like the CLI input.
    ClipFocus(bool),
    /// The Notifikasi page's hidden input has the keyboard (true) or lost
    /// it; it keeps the panel open like the CLI input.
    NotifFocus(bool),
    /// The optional global hotkey: opens the panel on the Clipboard page
    /// (without taking the foreground), or closes it when it shows that.
    ClipHotkey,
    /// The hotkey's panel was not visited in time: it closes.
    ClipHoldEnd,
    /// The quick search's hotkey: opens it over the page shown (and takes the
    /// keyboard for its field), or closes it when it is open.
    SearchHotkey,
    /// The tray's "Cari…": the quick search opens, or, when it is open
    /// already, its field takes the keyboard again (never a close).
    SearchOpen,
    /// The quick search closes: Esc, Enter on a result, the keyboard leaving.
    SearchClose,
    /// The Start Menu's apps, indexed on a background thread. `App` keeps
    /// them; the reducer has no use for them.
    SearchIndex(Vec<AppEntry>),
    /// The names under the user's Desktop, Documents, Downloads, Pictures,
    /// Videos and Music, walked on a background thread. `App` keeps them; the
    /// reducer has no use for them.
    SearchFiles(Vec<FileEntry>),
    /// What the details worker found for one result row (its icon, a
    /// folder's count, an app's size). `generation` is the request's; `App`
    /// keeps it, the reducer has no use for it.
    SearchDetail {
        generation: u64,
        key: PathBuf,
        detail: Detail,
    },
    /// Enter in the search field copied an entry: the panel closes like
    /// after a shortcut, and the keyboard goes back.
    ClipCommit,
    /// Open the Clipboard page's preview on this card id, or close it.
    ClipPreview(Option<u64>),
    /// Scroll the CLI output `lines` up (negative: down), at most `max` lines
    /// above the newest: the wheel over the output, PageUp and PageDown.
    CliScroll {
        lines: i32,
        max: usize,
    },
    /// This many new output lines arrived; a view scrolled up stays on the
    /// lines it shows.
    CliOutput(usize),
    /// Scroll Mole's log `lines` up (negative: down), at most `max` lines
    /// above the newest: the wheel over the log while the cleaner shows it.
    MoleLogScroll {
        lines: i32,
        max: usize,
    },
    /// This many new Mole log lines arrived; a view scrolled up stays on the
    /// lines it shows.
    MoleLogLines(usize),
    /// A calendar sync result; `App` keeps it, the reducer ignores it.
    Calendar(CalendarSnapshot),
    /// Output or the end of a CLI command; `App` keeps it, the reducer ignores it.
    Cli(CliEvent),
    /// The open File Explorer folders, the last active first, from the
    /// reader `request` started; `App` keeps them, the reducer ignores them.
    ExplorerFolders {
        request: u64,
        folders: Vec<PathBuf>,
    },
    /// A reading from the system sampler (`system::Sampler`); `App` keeps
    /// it, the reducer ignores it.
    SystemSample(SystemSample),
    /// A scan or a clean from the cleaner thread (`clean::Cleaner`); `App`
    /// keeps it, the reducer ignores it.
    Clean(CleanEvent),
    /// The clean the panel asked for is over: its rows take clicks again.
    CleanFinished,
    /// The scan `Effect::OpenCleaner` asked for could not reach the cleaner
    /// thread: nothing is measured, so the next showing asks again.
    CleanScanFailed,
    /// From the Mole thread (`mole::MoleWorker`); `App` keeps it and tells
    /// the reducer what it needs below.
    Mole(MoleEvent),
    /// Mole was looked for after `Effect::MoleDetect`: found or not.
    MoleFound(bool),
    /// A dry-run with these options ended; `ok` when it finished well (a
    /// `mole::Preview` exists for them).
    MolePreviewed {
        opts: MoleOpts,
        ok: bool,
    },
    /// The confirmed Mole clean ended (`ok`: everything ran well).
    MoleFinished {
        ok: bool,
    },
    /// The cleaner's remembered mode (`clean_mode`), at startup.
    CleanModeSetting(CleanMode),
    /// The Notes page's remembered view (`notes_view`), at startup.
    NotesViewSetting(NotesView),
    /// "Mode buka" (startup and the settings window).
    OpenMode(OpenMode),
    /// "Notifikasi saat notch dipakai" (startup, the settings window and a
    /// hand edit): Full turns a tucked toast into the full notice at once.
    ToastStyle(ToastStyle),
    /// The pointer is on the busy toast's own spot (its strip, its logo slot,
    /// or the peeked full toast), or left it. Drives the peek and the strip's
    /// hold.
    ToastPointer(bool),
    /// The pointer is on a source's level group of the REC view on the closed
    /// notch (`Hit::RecMuteCompact`), or left it. While it is there the hover
    /// opens no panel; moving onto the rest of the notch does.
    RecMuteHot(Option<crate::recorder::Source>),
    /// A mouse button went down outside the island while the panel was kept
    /// open: it closes.
    Dismiss,
    /// "Mainkan maskot" in the menu: an open panel shuts (the pointer may be
    /// on it), so the play runs around the closed island.
    PanelShut,
    /// "Halaman panel", at startup and when the settings window changes it.
    PanelPages(PanelPages),
    /// "Pintasan", at startup and when the settings window changes it.
    ShortcutTiles(ShortcutTiles),
    /// The Mixer's rows as the audio thread read them (`None`: no output
    /// device), with the number of the scan that asked. `App` keeps them,
    /// the reducer ignores it.
    Audio(u64, Option<Vec<MixerRow>>),
    /// The drive scanner's answer (`devices_win::Devices`); `App` keeps it,
    /// the reducer ignores it.
    Devices(DevicesEvent),
    /// A mover or icon worker of Susun (`arrange_win`); `App` keeps it, the
    /// reducer ignores it.
    Arrange(ArrangeEvent),
    /// The optional Devices hotkey: opens the panel on the Devices page
    /// (without taking the foreground), or closes it when it shows that.
    DevicesHotkey,
    /// The optional Susun hotkey: opens the panel on the Susun page at the
    /// template step (without taking the foreground), or closes it when it
    /// shows that.
    ArrangeHotkey,
    /// The pick step is running (true) or over (false): it keeps the panel
    /// open whatever the open mode is and a click outside does not close it.
    ArrangePick(bool),
    /// The Arranged notice's name field is up (true) or gone: the notice
    /// waits for it.
    ArrangeNaming(bool),
    /// The PrtSc key (when Settings lets Vale have it): Vale's own capture
    /// starts once an open panel has collapsed. A press with an overlay up
    /// is dropped by `App`, which knows the overlay.
    PrintScreen,
    /// The pointer asks row `index` of the Mixer for this level (0..=1).
    MixerLevel(usize, f32),
    /// Files are being dragged over the island (`true`: it opens on the
    /// shelf) or the drag left without a drop (`false`).
    ShelfDrag(bool),
    /// The same, as the OLE drop target reports it: `App` lights the drop
    /// zone, passes `true` on as `ShelfDrag(true)` and ends `false` a
    /// moment later (a drag that strays off the island and back keeps it).
    ShelfDragOver(bool),
    /// Files were dropped on the island. `App` puts them on the shelf, the
    /// reducer ignores it.
    ShelfDrop(Vec<std::path::PathBuf>),
    /// `App` put dropped files on the shelf. The panel opens on it and stays
    /// (a drop latches it like a click): the drag is over, so what held the
    /// panel for the drag ends, and the drop's own visit does not close it.
    ShelfDropped,
    /// "Tanda tangani" was picked on shelf card `i`: the panel collapses and
    /// `Effect::ShelfSign(i)` follows, as a click on the card does for
    /// `ShelfOpen`.
    ShelfSign(usize),
    /// The pointer left the island with the drop's visit still on and the
    /// dwell never fired (so no `Hover(false)` follows): the visit is over.
    /// `App` sends it when the reducer says `shelf_drop_here()`.
    ShelfDropLeft,
    /// The phone link told something (`phone::PhoneEvent`). `App` keeps all of
    /// it; the reducer only hears `PhoneAttention` and `PhoneStage`.
    /// What the phone link said, with the number of the session that said it
    /// (`App` ignores a session that is no longer the current one).
    Phone(u64, crate::phone::PhoneEvent),
    /// The phone link needs the owner now (files start to arrive): the panel opens on the shelf at that stage and
    /// stays, latched like a drop (`ShelfDropped`). Not in fullscreen.
    PhoneAttention(PhoneStage),
    /// `App` sets (or clears) the phone stage on the open shelf; it opens
    /// nothing.
    PhoneStage(Option<PhoneStage>),
    /// A folder check for screenshot `shot` ended: the Screenshots folder
    /// and the file that matched, if any. `App` keeps it, the reducer
    /// ignores it.
    ShotFolder {
        shot: u64,
        dir: Option<PathBuf>,
        found: Option<FileCandidate>,
    },
    /// "Simpan" for screenshot `shot` ended: the saved file's path, `None`
    /// when it failed. `written` is true when Simpan wrote that PNG itself,
    /// false when Windows' own file was found ("Sudah tersimpan"). `App`
    /// raises the notice; the reducer ignores it.
    ShotSaveDone {
        shot: u64,
        path: Option<PathBuf>,
        written: bool,
    },
    /// A save finished in the inline capture or the editor: the saved file,
    /// `None` when the write failed. `App` raises the "Disimpan" notice (or
    /// "Gagal menyimpan"); the reducer ignores it.
    ShotFileSaved {
        path: Option<PathBuf>,
    },
    /// The "Ambil teks" read finished: what the OCR worker found. `App` puts
    /// the text on the clipboard and raises the notice; the reducer ignores it.
    ShotText {
        outcome: crate::ocr::OcrOutcome,
    },
    /// "Hapus" ran for `shot`: what became of the file, and whether the
    /// clipboard was emptied. `App` raises the notice; the reducer ignores it.
    ShotRecycled {
        shot: u64,
        file: FileOutcome,
        emptied: bool,
    },
    Tick,
    /// A worker packed (or failed to pack) the original of clipboard entry
    /// `id` (`fingerprint` is the image's, to catch a replaced entry). `App`
    /// keeps it; the reducer ignores it.
    ClipPacked {
        id: u64,
        fingerprint: u64,
        packed: Option<std::sync::Arc<crate::clipboard::store::Packed>>,
    },
    /// A worker decoded (or failed to decode) the image of shelf card `key`,
    /// for its card (`preview` false) or the large preview. `App` keeps it;
    /// the reducer ignores it.
    ShelfDecoded {
        key: String,
        preview: bool,
        thumb: Option<std::sync::Arc<Thumb>>,
    },
    /// A worker loaded (or failed to load) the preview picture of clipboard
    /// card `id`. `App` keeps it; the reducer ignores it.
    ClipPreviewReady {
        id: u64,
        loaded: Option<Loaded>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Body,
    Prev,
    PlayPause,
    Next,
    CalPrev,
    CalNext,
    CalViewSel(CalView),
    CalDate(NaiveDate),
    /// Google event id.
    CalEvent(String),
    /// "+N lagi" on a day in the month or week view.
    CalMore(NaiveDate),
    CalAdd,
    CalConnect,
    PomoStartPause,
    PomoReset,
    PomoSkip,
    /// From the settings window; the panel page has no steppers.
    PomoAdjust(PomoField, i32),
    NoteNew,
    /// Note id.
    NoteOpen(String),
    /// The pin on a note's card: put it on the desktop, or take it off.
    NoteSticky(String),
    /// The Notes page's view switch: Kartu, Daftar or Ringkas.
    NotesView(NotesView),
    NotesMore,
    ReminderNew,
    /// Reminder id.
    ReminderOpen(String),
    RemindersMore,
    /// The Musik page's "Lirik" button: lyrics in the notch on or off.
    LyricsToggle,
    /// The Musik page's round button left of "Lirik": opens or closes the
    /// floating lyrics card. Only there while the lyrics setting is on.
    LyricsCard,
    /// The strip at the top of the open panel: the newest Claude waiting or
    /// due reminder notice.
    Strip,
    /// The due-reminder notice's "Selesai" chip (the closed notch only; the
    /// strip keeps `Hit::Strip`): marks it done.
    ReminderDone,
    /// The update offer's "Update" chip (notice or strip): install now.
    UpdateNow,
    /// The update offer's "Nanti" chip (notice or strip): clear the offer; the
    /// next check offers again.
    UpdateLater,
    /// The sticky note reminder's "Tunda 10 mnt" chip (notice or strip).
    StickySnooze,
    /// The sticky note reminder's "Buka" chip (notice or strip).
    StickyOpen,
    /// The panel header's Settings button, at the top right of every page:
    /// opens Vale's Settings window.
    OpenSettings,
    /// The small logo beside a compact view that stands for a busy toast.
    ToastSlot,
    /// The ✕ at the right end of a timed full notice: closes it, opens nothing.
    NoticeClose,
    /// A recorded source's level group on the REC view of the closed notch:
    /// a click mutes or unmutes it and opens nothing.
    RecMuteCompact(crate::recorder::Source),
    /// A result row of the quick search (its place in the list).
    SearchResult(usize),
    /// The back button left of the quick search's field: closes it, as Esc.
    SearchBack,
    /// A built-in tile on the Pintasan page.
    Shortcut(Shortcut),
    /// A page icon of the open panel's dock (the page dots, hovered).
    PanelPage(Page),
    /// A custom tile: its place in the tiles the page shows.
    CustomTile(usize),
    /// The Mixer page: a row's slider (the press itself is `App`'s, which
    /// knows where the pointer is) and its speaker icon, by the row's place.
    MixerSlider(usize),
    MixerMute(usize),
    /// The shelf: a card (opens the file), its X, and "Kosongkan", by the
    /// card's place on the shelf.
    ShelfCard(usize),
    ShelfRemove(usize),
    ShelfClear,
    /// The shelf's "HP" pill (opens the phone link), and the phone link's
    /// own controls while its view shows: its back button, "Buat QR baru",
    /// the small QR button of the receiving view, Batal and Selesai.
    ShelfPhone,
    PhoneBack,
    PhoneNewQr,
    /// The Wi-Fi | Tailscale switch of the QR view: the segment picked.
    PhoneNet(PhoneNet),
    /// The copy icon on the QR view's network card.
    PhoneCopyLink,
    PhoneShowQr,
    PhoneCancel,
    PhoneDone,
    /// The shelf's image preview: its back button and the image itself.
    ShelfPreviewBack,
    ShelfPreviewImage,
    /// The Devices page, by the card's place in the list as last drawn:
    /// "Eject" (and "Coba lagi", which asks the same again), the folder
    /// button, the info button, and "Eject semua".
    DeviceEject(usize),
    DeviceOpen(usize),
    DeviceDetail(usize),
    DeviceRetry(usize),
    DevicesEjectAll,
    /// The Rekam page: the big button (start or stop), pause or resume, the
    /// source control, a recent recording (by its place in the list) and
    /// "Buka folder". The button, the list and the folder are those of the
    /// page's tab (`Hit::RecTab`): audio or screen recordings.
    RecToggle,
    RecPause,
    /// A source's mute button, only while recording.
    RecMute(crate::recorder::Source),
    /// A source's device name: opens the device menu (idle or recording).
    RecDevice(crate::recorder::Source),
    /// A source's switch while idle: the sources with that one flipped.
    RecSources(RecSources),
    RecOpen(usize),
    RecFolder,
    /// The "Caption langsung" switch under the card of the Rekam page, on
    /// both tabs.
    RecCaptions,
    /// The chip "Transkrip" of the "Rekaman tersimpan" notice.
    RecTranscribeChip,
    /// The chip "Pengaturan" of the same notice.
    RecTranscriptSetup,
    /// The transcript pill of a row in the Rekam list.
    RecTranscript(usize),
    /// "Transkrip file lain..." on the Rekam page.
    RecPickFile,
    /// The "Audio" / "Layar" switch of the Rekam page, only while nothing
    /// records.
    RecTab(RecKind),
    /// The trash button beside a running screen recording: the first click
    /// arms it ("Buang video ini?"); "Buang" under the question discards it.
    ScreenDiscard,
    /// "Simpan" under the armed discard's question: the recording goes on.
    ScreenDiscardKeep,
    /// The idle Layar tab's "Kualitas" row: opens the video quality menu.
    RecQuality,
    /// Susun, template step: a monitor chip, a template card (built-ins
    /// first, then the user's) and a saved arrangement's play button, by
    /// place. Pick step: a window row by place in the list, and "Lewati
    /// ubin". The Arranged notice's "Batalkan" and "Simpan…".
    ArrangeMonitor(usize),
    ArrangeCard(usize),
    ArrangePlay(usize),
    ArrangeWindow(usize),
    ArrangeSkip,
    ArrangeUndo,
    ArrangeSave,
    /// The CLI page's terminal: the input takes the keyboard.
    CliInput,
    /// The CLI header's Stop button (the same as Ctrl+C).
    CliStop,
    /// The CLI header's enlarge / shrink button.
    CliExpand,
    /// The CLI header's folder chip (or the "dari Explorer" chip): opens or
    /// closes the folder menu.
    CliFolder,
    /// A folder row of the menu: the CLI moves there. `favorite`: the row is
    /// under Favorit (a right-click on it unstars it).
    CliFolderPick {
        path: PathBuf,
        favorite: bool,
    },
    /// A row's star: `on` stars the folder, off unstars it.
    CliFolderStar {
        path: PathBuf,
        on: bool,
    },
    /// Anywhere on the page outside the open menu: it closes.
    CliMenuDismiss,
    /// A drive's meter on the System page: Explorer opens on it.
    SystemDrive(char),
    /// A busiest-process row on the System page: Task Manager opens.
    SystemProcess,
    /// The System page's "Bersihkan" button: the cleaner opens over the
    /// page and scans.
    SystemClean,
    /// The cleaner's back button: the System page again.
    CleanBack,
    /// A cleaner row: its category ticked or not.
    CleanToggle(CleanCat),
    /// The cleaner's main button: the first click arms it ("Yakin?"), a
    /// second one within `CLEAN_CONFIRM` cleans.
    CleanGo,
    /// The cleaner's mode segment: "Pilih sendiri" or "Otomatis · Mole".
    CleanMode(CleanMode),
    /// "+ Sistem (admin)" or "+ Media game > 90 hari": a new preview runs.
    MoleOpt(MoleOpt),
    /// "Jalankan Mole": arms ("Yakin? Hapus permanen"); a second click
    /// within `CLEAN_CONFIRM`, after a preview with these options, cleans.
    /// After a run: "Pratinjau lagi".
    MoleGo,
    /// "Lindungi folder…": Mole's whitelist in a visible window.
    MoleProtect,
    /// "Cara memasang ↗": Mole's README in the browser.
    MoleInstall,
    /// "lihat log" (an unreadable group) or the log shown: the preview's
    /// log in place of the groups, and back.
    MoleShowLog,
    /// The Clipboard page's search field: it takes the keyboard.
    ClipSearch,
    /// The Notifikasi page: a row (entry id: opens its app), the selected
    /// row's "Buka", "Kecualikan app ini" and X, the header's "Jeda" and
    /// "Hapus semua", the list's background or the title (the page takes the
    /// keyboard) and the no-access "Buka pengaturan".
    NotifRow(u64),
    NotifOpen(u64),
    NotifMute(u64),
    NotifRemove(u64),
    NotifPause,
    NotifClear,
    NotifFocus,
    NotifSettings,
    /// A Clipboard card (entry id): copied again.
    ClipCard(u64),
    /// The selected card's buttons: pin or unpin, copy as plain text, delete.
    ClipPin(u64),
    ClipPlain(u64),
    ClipDelete(u64),
    /// "Hapus semua" on the Clipboard page.
    ClipClear,
    /// The Clipboard preview's back button: returns to the cards.
    ClipPreviewBack,
    /// The Clipboard preview's picture: enlarges it, or shows it whole again.
    ClipPreviewImage,
    /// The screenshot preview's buttons and its thumbnail (screenshot id):
    /// "Salin lagi", "Simpan", "Hapus", and opening the file.
    ShotCopy(u64),
    ShotKeep(u64),
    ShotDelete(u64),
    ShotOpen(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum MediaCommand {
    Prev,
    /// Explicit, from the state the island shows: never a blind toggle.
    Play,
    Pause,
    Next,
    /// Jump to this position (milliseconds from the track's start): the
    /// lyrics card's click on a line.
    Seek(u64),
}

/// What the island knows about a caught toast when the user opens it: enough
/// to go to where it came from (`sources::notif_open`).
#[derive(Clone, Debug, PartialEq)]
pub struct OpenTarget {
    /// The app's AppUserModelID, when Windows told it.
    pub app_id: Option<String>,
    /// The app's display name.
    pub source: String,
    /// The web site of a browser notification, when Windows gave it.
    pub site: Option<String>,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Bring forward where a caught toast came from.
    OpenTarget(OpenTarget),
    /// A Claude notice was clicked: bring forward the Claude Code session it
    /// came from (`sources::claude_open`). Nothing happens when the hook sent
    /// no origin; it never starts anything.
    OpenClaudeSession { session_id: String },
    Media(MediaCommand),
    PlaySound,
    SavePomodoro(PomoSettings),
    ConnectGoogle,
    /// Fetch events for `[from, to)`.
    RefreshCalendar {
        from: NaiveDate,
        to: NaiveDate,
    },
    /// `None` opens an empty editor for a new note.
    OpenNoteEditor(Option<String>),
    /// Note id: stick it to the desktop, or unstick it (a desktop sticky note).
    ToggleNoteSticky(String),
    /// `event_id: None` creates a new event on `date`.
    OpenEventEditor {
        event_id: Option<String>,
        date: NaiveDate,
    },
    /// `None` opens an empty editor for a new reminder.
    OpenReminderEditor(Option<String>),
    /// A due reminder's notice was clicked: done, or on to its next time.
    ReminderDone(String),
    /// A sticky note's "Tunda 10 mnt": remind again in ten minutes.
    StickySnooze(String),
    /// A sticky note's "Buka" (or a click on the notice): the note takes the
    /// keyboard and its reminder is cleared.
    StickyOpen(String),
    /// The Musik page's lyric button changed the setting; save it.
    SaveLyrics(bool),
    /// The Musik page's lyrics card button: open or close the card (`App`
    /// applies `lyrics_card::card_next`).
    ToggleLyricsCard,
    /// Run a shortcut once the panel has collapsed.
    RunShortcut(Shortcut),
    /// Vale's own capture, whatever the "Alat screenshot" choice is (the
    /// PrtSc key), once the panel has collapsed.
    RunCapture,
    /// The same for a custom tile.
    RunCustom(CustomTile),
    /// Set the Mixer row's level / toggle its mute; `App` knows the rows.
    MixerLevel(usize, f32),
    MixerMute(usize),
    /// Show the saved screenshot in Explorer (`sources::reveal`): its folder
    /// opens with the file selected. `App` runs it on a worker.
    RevealFile(PathBuf),
    /// Open shelf card `i`'s file / take it off / empty the shelf; `App`
    /// keeps the shelf.
    ShelfOpen(usize),
    /// Open the signing window on shelf card `i`'s file, once the panel is
    /// out of the way (like `ShelfOpen`).
    ShelfSign(usize),
    ShelfRemove(usize),
    ShelfClear,
    /// The phone link, as the hits of the same names; `App` keeps the server.
    /// `PhoneStart` is the "HP" pill (a session starts if none runs and the
    /// view shows), `PhoneBack` stops it only if no phone ever connected.
    PhoneStart,
    PhoneNewQr,
    /// Run the phone link on this network (saved, and the session restarts).
    PhoneNet(PhoneNet),
    /// Put the phone link on the clipboard.
    PhoneCopyLink,
    PhoneCancel,
    PhoneStop,
    PhoneBack,
    /// The shelf's image preview closes (its back button or the image was
    /// clicked); `App` keeps the preview.
    ShelfPreviewClose,
    /// Devices page: eject card `i`'s device / open Explorer on its first
    /// drive (the panel has collapsed) / expand or fold its details / eject
    /// every listed device. `App` keeps the list.
    DeviceEject(usize),
    DeviceOpen(usize),
    DeviceDetail(usize),
    DevicesEjectAll,
    /// The Rekam page's buttons, for `App`: start or stop the recording,
    /// pause or resume it, choose the sources (never sent while recording),
    /// show a finished recording in Explorer, open the recordings folder
    /// (the panel has collapsed).
    RecToggle,
    RecPause,
    /// Mute or unmute one source of the running recording.
    RecMute(crate::recorder::Source),
    /// Open the device menu of a source.
    RecDevice(crate::recorder::Source),
    /// Open the video quality menu of the Layar tab.
    RecQualityMenu,
    RecSources(RecSources),
    RecReveal(PathBuf),
    RecOpenFolder,
    /// Turn live captions on or off (the Rekam page's switch).
    CaptionToggle,
    /// Queue a transcript of this recording.
    TranscribeQueue(PathBuf),
    /// Open the transcript window of this recording.
    OpenTranscript(PathBuf),
    /// Settings, at the Transkrip card.
    OpenTranscriptSettings,
    /// Settings, at the "Apa yang baru" card of Tentang.
    OpenWhatsNew,
    /// The file picker for a transcript of any audio or video file, opening
    /// in the folder of that kind of recording.
    RecPickFile(RecKind),
    /// The row pill's explanation that transcripts are off.
    TranscriptOff,
    /// The mic notice's click: Windows' microphone privacy page.
    RecMicSettings,
    /// The blocked-folder notice's click: the recordings folder picker.
    RecPickFolder,
    /// The Layar tab's big button, the screen hotkey and the tray: pick
    /// what to record, cancel the countdown or stop, by where it stands.
    ScreenToggle,
    /// Stop the screen recording and throw its files away.
    ScreenDiscard,
    /// Open the video folder (the panel has collapsed).
    VideoOpenFolder,
    /// Susun, as the hits of the same names.
    ArrangeMonitor(usize),
    ArrangeCard(usize),
    ArrangePlay(usize),
    ArrangeWindow(usize),
    ArrangeSkip,
    ArrangeUndo,
    ArrangeSave,
    /// Give the CLI input the keyboard (the island activates for it).
    FocusCliInput,
    /// The CLI input lets go of the keyboard; the window that had it
    /// before gets it back.
    ReleaseCliFocus,
    /// End the running command (Stop, Ctrl+C).
    StopCli,
    /// A folder picked in the menu: the CLI moves there (not while a
    /// command runs).
    CliChangeFolder(PathBuf),
    /// Star (`on`) or unstar a folder in the menu.
    CliFavorite {
        path: PathBuf,
        on: bool,
    },
    /// Explorer on this drive's root, once the panel has collapsed.
    OpenDrive(char),
    /// The cleaner opened: measure the categories.
    OpenCleaner,
    /// Clean these categories. Only after a confirmed second click.
    CleanDelete(Vec<CleanCat>),
    /// Remember the cleaner's mode (`clean_mode`).
    SaveCleanMode(CleanMode),
    /// Remember the Notes page's view (`notes_view`).
    SaveNotesView(NotesView),
    /// Look for Mole (`Event::MoleFound` answers).
    MoleDetect,
    /// Mole's dry-run with these options; one running stops first.
    MolePreview(MoleOpts),
    /// Stop a running dry-run (the cleaner closed or its mode changed).
    MoleStopPreview,
    /// The confirmed Mole clean, with the options of the finished preview.
    /// Only on the armed button's second click.
    MoleClean(MoleOpts),
    /// `clean --whitelist` in a visible window.
    MoleWhitelist,
    /// Mole's README in the browser.
    OpenMoleInstall,
    /// Give the Clipboard search field the keyboard (the island activates).
    FocusClipSearch,
    /// The search field lets go; the window that had the keyboard gets it
    /// back.
    ReleaseClipFocus,
    /// Give the Notifikasi page's hidden input the keyboard (the island
    /// activates).
    FocusNotifInput,
    /// The page lets go; the window that had the keyboard gets it back.
    ReleaseNotifFocus,
    /// Something to do with a notification entry or the page's header.
    Notif(NotifAction),
    /// Give the quick search's field the keyboard (the island activates).
    FocusSearch,
    /// The quick search is gone: the keyboard goes back.
    ReleaseSearchFocus,
    /// Run result `n` of the quick search's list, then close it.
    SearchRun(usize),
    /// Something to do with a history entry.
    Clip(ClipAction),
    /// Something to do with the screenshot on preview.
    Shot(ShotAction),
    /// Open Vale's own Settings window (the panel header's Settings button).
    OpenSettings,
    /// The "Update" chip of the update notice: download, verify and swap in
    /// the release `App` knows.
    InstallUpdate,
    /// The failed update's chip: the releases page in the browser.
    OpenReleases,
}

/// What the screenshot preview asks for (screenshot id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotAction {
    /// "Salin lagi": the image onto the clipboard again; the file stays.
    Copy(u64),
    /// "Simpan": the file stays; "Disimpan" shows.
    Keep(u64),
    /// "Hapus" clicked: the file to the Recycle Bin, the clipboard emptied
    /// if it still holds the image, its history card gone.
    Delete(u64),
    /// The preview ran its full time untouched and was raised with "Jika
    /// diabaikan: Hapus". `App` deletes as for `Delete` only if that is
    /// still the setting now; otherwise the file is kept (Simpan).
    DeleteIgnored(u64),
    /// The thumbnail: the file in its default app.
    Open(u64),
}

/// What a Notifikasi row, its buttons or the header ask for (entry id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifAction {
    /// Mark read and, when the entry knows its app, bring that app forward.
    Open(u64),
    /// "Kecualikan app ini": the entry's app joins `muted_apps`.
    Mute(u64),
    /// The X: out of Vale's list only (never the Windows Action Center).
    Remove(u64),
    /// "Jeda".
    TogglePause,
    /// The confirmed "Hapus semua".
    ClearAll,
    /// The no-access button: Windows' notification privacy page.
    OpenSettings,
}

/// What a Clipboard card's click or button asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipAction {
    /// Onto the clipboard in its own form.
    Copy(u64),
    /// Onto the clipboard as text only (not for an image).
    CopyPlain(u64),
    /// Pin or unpin.
    TogglePin(u64),
    Delete(u64),
    /// Every entry not pinned.
    ClearUnpinned,
    /// Enlarge the previewed picture, or show it whole again.
    PreviewZoom,
}

/// A Pomodoro setting the settings window's steppers can change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PomoField {
    Focus,
    ShortBreak,
    LongBreak,
    Sessions,
}

/// What the phone link shows over the Shelf page: the QR code (or why there
/// is none) and the files arriving. Like the cleaner over System it is not a
/// page: it comes with its own back button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneStage {
    Qr,
    Receiving,
}

/// Panel pages, in scroll order: Kalender, Pomodoro, Pengingat, Catatan,
/// Rekam, Musik, Mixer, Clipboard, Rak, Sistem, Perangkat, then CLI and Pintasan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Calendar,
    Pomodoro,
    /// Rekam: start and stop an audio recording, and the last recordings.
    Record,
    Reminders,
    Notes,
    Media,
    /// Mixer: the volume of the system and of each app playing sound.
    Mixer,
    /// The clipboard history.
    Clipboard,
    /// Notifikasi: the Windows toasts the island caught.
    Notifications,
    /// The file shelf: files left on the island to take out later.
    Shelf,
    /// Sistem: CPU, RAM, disks and the busiest processes.
    System,
    /// Perangkat: flash drives and external disks, with Eject.
    Devices,
    Cli,
    /// Susun: arranges the open windows into a tile layout.
    Arrange,
    /// Pintasan, the right-most page.
    Shortcuts,
    /// The quick search. Not one of `ALL`: only its hotkey opens it, the
    /// wheel never reaches it, and the page it came over comes back when it
    /// closes.
    Search,
}

impl Page {
    pub const ALL: [Page; 15] = [
        Page::Calendar,
        Page::Pomodoro,
        Page::Record,
        Page::Reminders,
        Page::Notes,
        Page::Media,
        Page::Mixer,
        Page::Clipboard,
        Page::Notifications,
        Page::Shelf,
        Page::System,
        Page::Devices,
        Page::Cli,
        Page::Arrange,
        Page::Shortcuts,
    ];
}

/// The Pintasan page's tiles, in reading order (two rows of four).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Screenshot,
    Clipboard,
    Search,
    Emoji,
    Explorer,
    Calculator,
    TaskManager,
    WindowsSettings,
    Lock,
    /// Jumps straight to a panel page (never Search or Shortcuts).
    Go(Page),
}

impl Shortcut {
    pub const ALL: [Shortcut; 22] = [
        Shortcut::Screenshot,
        Shortcut::Clipboard,
        Shortcut::Search,
        Shortcut::Emoji,
        Shortcut::Explorer,
        Shortcut::Calculator,
        Shortcut::TaskManager,
        Shortcut::WindowsSettings,
        Shortcut::Lock,
        Shortcut::Go(Page::Calendar),
        Shortcut::Go(Page::Pomodoro),
        Shortcut::Go(Page::Reminders),
        Shortcut::Go(Page::Notes),
        Shortcut::Go(Page::Media),
        Shortcut::Go(Page::Mixer),
        Shortcut::Go(Page::Notifications),
        Shortcut::Go(Page::Shelf),
        Shortcut::Go(Page::System),
        Shortcut::Go(Page::Devices),
        Shortcut::Go(Page::Cli),
        Shortcut::Go(Page::Arrange),
        // New tiles join at the end (off by default).
        Shortcut::Go(Page::Record),
    ];

    /// Whether a fresh install shows this tile: the original nine, the
    /// Shelf and Devices (11 tiles). The other page tiles (Susun
    /// included) are there to add.
    pub fn default_on(self) -> bool {
        !matches!(self, Shortcut::Go(p) if !matches!(p, Page::Shelf | Page::Devices))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalView {
    Day,
    Week,
    Month,
}

#[derive(Clone, Debug, PartialEq)]
pub enum View {
    /// Only in fullscreen.
    Hidden,
    /// The empty black shape.
    Idle,
    MediaCompact,
    /// The compact media view showing the current synced lyric line.
    MediaLyric,
    PomodoroCompact,
    /// A recording runs: the red dot, the clock and the level bars.
    RecordCompact,
    /// Live captions: the newest line in the closed notch.
    CaptionCompact,
    /// The 3-2-1 before a screen recording, with the number to show. It
    /// outranks the panel and opens nothing.
    ScreenCountdown(u8),
    Panel(Page),
    Notice(Notice),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(started: Instant) -> RecStatus {
        RecStatus {
            kind: RecKind::Audio,
            started,
            paused_total: Duration::ZERO,
            paused_since: None,
            sources: RecSources {
                mic: true,
                system: true,
            },
            muted: [false; 2],
            zoom: None,
        }
    }

    #[test]
    fn elapsed_counts_from_the_start() {
        let t0 = Instant::now();
        let s = status(t0);
        assert_eq!(s.elapsed(t0), Duration::ZERO);
        assert_eq!(s.elapsed(t0 + Duration::from_secs(75)), Duration::from_secs(75));
    }

    #[test]
    fn elapsed_leaves_out_paused_spans() {
        let t0 = Instant::now();
        let mut s = status(t0);
        s.paused_total = Duration::from_secs(20);
        assert_eq!(s.elapsed(t0 + Duration::from_secs(100)), Duration::from_secs(80));
    }

    #[test]
    fn elapsed_freezes_while_paused() {
        let t0 = Instant::now();
        let mut s = status(t0);
        s.paused_total = Duration::from_secs(5);
        s.paused_since = Some(t0 + Duration::from_secs(60));
        assert!(s.paused());
        assert_eq!(s.elapsed(t0 + Duration::from_secs(60)), Duration::from_secs(55));
        assert_eq!(s.elapsed(t0 + Duration::from_secs(600)), Duration::from_secs(55));
    }

    #[test]
    fn elapsed_never_goes_negative() {
        let t0 = Instant::now();
        let mut s = status(t0 + Duration::from_secs(10));
        assert_eq!(s.elapsed(t0), Duration::ZERO);
        s.paused_total = Duration::from_secs(99);
        assert_eq!(s.elapsed(t0 + Duration::from_secs(20)), Duration::ZERO);
    }
}
