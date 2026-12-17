use std::collections::VecDeque;
use std::time::{Duration, Instant};

use chrono::{Days, Months, NaiveDate};

use crate::calendar::range_for;
use crate::clean::{CleanCat, CleanMode};
use crate::config::{NotesView, OpenMode, ToastStyle};
use crate::i18n::{self, Key, text};
use crate::lyrics;
use crate::model::{
    ArrangeSave, CalView, ClipAction, Effect, Event, Hit, MediaCommand, MediaInfo, Notice,
    NoticeKind, NotifAction, OpenTarget, Page, PhoneStage, RecEntry, RecKind, RecStatus,
    RowTranscript, Shortcut, ShotAction, Timeline, TranscriptOffer, View,
};
use crate::mole::MoleOpts;
use crate::pages::PanelPages;
use crate::recorder::Source;
use crate::pomodoro::{Phase, PhaseDone, PomoSettings, PomoStatus, Pomodoro};
use crate::tiles::{ShortcutTiles, Tile};
use crate::ui::geometry::ANIM_MS;

/// How long the panel stays open after the user did something in it (an
/// editor closing, a click, a page turned) once nothing else holds it.
pub const ACTIVITY_LINGER: Duration = Duration::from_secs(4);

/// How long each temporary notice stays on screen, counted from when it becomes current.
/// How long a held "Teks disalin" card stays worth showing.
const HELD_COPY_MAX: Duration = Duration::from_secs(5);
pub const NOTICE_DURATION: Duration = Duration::from_secs(5);
/// The morning greeting goes a little sooner.
pub const GREETING_DURATION: Duration = Duration::from_secs(4);
/// The sleep reminder stays long enough to read the nudge.
pub const SLEEP_REMINDER_DURATION: Duration = Duration::from_secs(6);
/// "Disalin" is only a confirmation.
pub const COPIED_DURATION: Duration = Duration::from_millis(1500);
/// The copy preview (text lines, a thumbnail) needs a little more to be read.
pub const CLIP_NOTICE_DURATION: Duration = Duration::from_secs(3);

/// The Arranged notice: long enough to reach "Batalkan".
pub const ARRANGE_NOTICE_DURATION: Duration = Duration::from_secs(3);

/// "Update gagal: ...": long enough to reach "Lihat rilis". (The offer
/// "Vale X.Y.Z tersedia" is sticky and has no time.)
pub const UPDATE_NOTICE_DURATION: Duration = Duration::from_secs(8);
/// The download's percent stays this long after its last update, so a
/// stalled download fades instead of showing a frozen number.
pub const UPDATE_PROGRESS_DURATION: Duration = Duration::from_secs(15);

/// "Disimpan" and "Dihapus" after a screenshot's button.
pub const SHOT_DONE_DURATION: Duration = Duration::from_millis(2500);
/// The screenshot preview never expires under the pointer; once it leaves,
/// at least this much more, so a click is never beaten by the timeout.
pub const SHOT_LEAVE_GRACE: Duration = Duration::from_secs(2);

/// How long `notice` stays once it is current.
fn duration_of(notice: &Notice) -> Duration {
    match notice.kind {
        NoticeKind::Greeting { .. } => GREETING_DURATION,
        NoticeKind::SleepReminder { .. } => SLEEP_REMINDER_DURATION,
        NoticeKind::Copied => COPIED_DURATION,
        NoticeKind::ClipPreview { .. } => CLIP_NOTICE_DURATION,
        NoticeKind::Screenshot { secs, .. } => Duration::from_secs(u64::from(secs)),
        NoticeKind::ShotSaved { .. } | NoticeKind::ShotDeleted => SHOT_DONE_DURATION,
        NoticeKind::Arranged { .. } => ARRANGE_NOTICE_DURATION,
        NoticeKind::UpdateFailed | NoticeKind::WhatsNew => UPDATE_NOTICE_DURATION,
        NoticeKind::UpdateProgress { .. } => UPDATE_PROGRESS_DURATION,
        _ => NOTICE_DURATION,
    }
}

/// The screenshot id of a preview notice.
fn shot_of(notice: &Notice) -> Option<u64> {
    match notice.kind {
        NoticeKind::Screenshot { shot, .. } => Some(shot),
        _ => None,
    }
}

/// The copy preview (`ClipPreview`) in `notice`.
fn is_clip_preview(notice: &Notice) -> bool {
    matches!(notice.kind, NoticeKind::ClipPreview { .. })
}

/// A timed notice that shows a ✕ in its full form: every kind except the ones
/// with buttons of their own (the screenshot and copy previews, Arranged) and
/// the sticky ones (a reminder, Claude waiting, a failed Mole run, the update
/// offer), which stay until acted on even when one is shown briefly as the
/// current notice in fullscreen (docs/memory/notice-close.md).
pub fn notice_closable(n: &Notice) -> bool {
    notice_kind_closable(&n.kind)
}

/// `notice_closable` by kind (the renderer's text-fit check has only the kind).
pub fn notice_kind_closable(kind: &NoticeKind) -> bool {
    !matches!(
        kind,
        NoticeKind::Screenshot { .. }
            | NoticeKind::ClipPreview { .. }
            | NoticeKind::Arranged { .. }
            | NoticeKind::Reminder { .. }
            | NoticeKind::ClaudeWaiting { .. }
            | NoticeKind::MoleFailed
            | NoticeKind::UpdateAvailable { .. }
            | NoticeKind::StickyReminder { .. }
    )
}

/// A notice the pointer can act on: a button or a click target. Hover must
/// not open the panel over it (the notice would shrink into a strip under the
/// pointer), and its expiry waits while the pointer is on it. Claude waiting
/// and a failed Mole run stay until clicked but only inform: hover still opens
/// the panel over them, or it could not be opened at all.
fn notice_has_action(notice: &Notice) -> bool {
    matches!(
        notice.kind,
        NoticeKind::Reminder { .. }
            | NoticeKind::StickyReminder { .. }
            | NoticeKind::MoleDone
            | NoticeKind::SystemLow
            | NoticeKind::Pomodoro
            | NoticeKind::Screenshot { .. }
            | NoticeKind::DevicePlugged { .. }
            | NoticeKind::ClipPreview { .. }
            | NoticeKind::Arranged { .. }
            | NoticeKind::UpdateFailed
            | NoticeKind::WhatsNew
            | NoticeKind::ShotSaved { path: Some(_) }
            | NoticeKind::RecSaved { .. }
            | NoticeKind::RecMicDenied
            | NoticeKind::RecFolderBlocked { .. }
            | NoticeKind::RecFailed { reveal: Some(_) }
            | NoticeKind::TranscriptReady { .. }
            | NoticeKind::TranscriptFailed { .. }
            | NoticeKind::TranscriptSettings
            | NoticeKind::App {
                app_id: Some(_),
                ..
            }
    )
}

/// A sticky notice with buttons of its own (a reminder's Selesai, the update
/// offer's Update and Nanti): hover is kept off for the first visit after it
/// appeared (`reminder_seen`). Claude waiting and a failed Mole run only
/// inform and never block.
fn sticky_has_buttons(notice: &Notice) -> bool {
    matches!(
        notice.kind,
        NoticeKind::Reminder { .. }
            | NoticeKind::UpdateAvailable { .. }
            | NoticeKind::StickyReminder { .. }
    )
}

/// A sticky note's reminder notice.
fn is_sticky_reminder(notice: &Notice) -> bool {
    matches!(notice.kind, NoticeKind::StickyReminder { .. })
}

/// The update offer ("Vale X.Y.Z tersedia").
fn is_update_offer(notice: &Notice) -> bool {
    matches!(notice.kind, NoticeKind::UpdateAvailable { .. })
}

/// The download's percent notice.
fn is_update_progress(notice: &Notice) -> bool {
    matches!(notice.kind, NoticeKind::UpdateProgress { .. })
}

/// After hover opens the panel, its media buttons ignore clicks until the
/// opening animation (`ANIM_MS`) has finished and this much longer: a pointer
/// on its way to a browser tab must not land on play/pause as the panel
/// grows under it.
pub const MEDIA_HOVER_GUARD: Duration = Duration::from_millis(ANIM_MS + 300);

/// How long the cleaner's armed button ("Yakin? Hapus …") waits for the
/// second click before it turns back.
pub const CLEAN_CONFIRM: Duration = Duration::from_secs(4);

/// How long a scan (own mode) or a Mole preview stays good while the cleaner
/// is kept: once the cleaner shows again after this long (nothing running)
/// it looks again. No timer: the age is only judged when it comes back.
pub const CLEAN_SCAN_STALE: Duration = Duration::from_secs(300);

/// What the open panel shows that closing it resets: the CLI's size and
/// folder menu, the notes, reminders and day pages, the strip. The cleaner
/// is here too, though the state keeps it past a close (it is only on the
/// System page): this is what the panel drew, cleaner or not.
/// `App` keeps it from before the event that closed the panel, so the
/// closing panel fades out as it was, not as the reset left it
/// (`docs/memory/panel-linger-and-motion.md`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShownPanel {
    pub page: Page,
    pub cleaner: Option<CleanerUi>,
    pub mole: MolePhase,
    pub cli_tall: bool,
    pub cli_menu: bool,
    pub clip_preview: Option<u64>,
    pub notes_page: usize,
    pub reminders_page: usize,
    pub day_page: usize,
    pub strip: Option<Notice>,
}

/// The cleaner over the System page: its mode, which rows are ticked and
/// whether its button is armed. Opened by "Bersihkan"; it keeps its place
/// across a close of the panel and every page change, and goes only with
/// its back button or once a finished clean's result has been seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CleanerUi {
    pub mode: CleanMode,
    /// By `CleanCat::index`.
    pub checked: [bool; 7],
    /// The first click armed the button (either mode's) until then; a
    /// second click before it cleans. Anything else disarms it.
    pub armed_until: Option<Instant>,
    /// Mole mode: the preview's log shows in place of the groups.
    pub mole_log: bool,
}

impl CleanerUi {
    fn new(mode: CleanMode) -> Self {
        Self {
            mode,
            checked: CleanCat::ALL.map(CleanCat::checked_at_start),
            armed_until: None,
            mole_log: false,
        }
    }

    pub fn armed(&self) -> bool {
        self.armed_until.is_some()
    }

    /// The ticked categories, in row order.
    pub fn picked(&self) -> Vec<CleanCat> {
        CleanCat::ALL
            .into_iter()
            .filter(|c| self.checked[c.index()])
            .collect()
    }
}

/// Where the Mole mode stands (`crate::mole`). It stays across a close of
/// the panel and page changes with the cleaner (a detect or a preview goes
/// on meanwhile); a preview stops only when the cleaner ends or leaves Mole
/// mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MolePhase {
    /// Not looked for since the cleaner last closed.
    Unknown,
    Detecting,
    /// Not installed: the "Cara memasang" card.
    Missing,
    /// A dry-run with these options runs.
    Scanning(MoleOpts),
    /// The dry-run with these options ended; `ok`: it finished well, so
    /// "Jalankan Mole" may arm.
    Previewed {
        opts: MoleOpts,
        ok: bool,
    },
    /// The confirmed clean runs (the log shows).
    Running,
    /// It ended; the log and the result show.
    Finished {
        ok: bool,
    },
}

/// One mouse-wheel notch, as Windows reports it.
const WHEEL_STEP: i32 = 120;

/// Key shared by all pomodoro notices, so a newer one replaces an older one.
const POMODORO_KEY: &str = "pomodoro";

/// Decides what the island shows. Pure logic: OS sources feed it `Event`s and the
/// renderer draws its `View`; the caller performs the returned `Effect`s.
pub struct IslandState {
    media: Option<MediaInfo>,
    /// The media session's last reported timeline, as the watcher sent it
    /// (re-based here when play/pause flips).
    timeline: Option<Timeline>,
    /// "Lirik di notch" is on.
    lyrics_on: bool,
    /// `App` has synced lyrics for the current track.
    lyrics_ready: bool,
    /// The newest live caption text the notch shows (`Event::CaptionLine`).
    caption_line: Option<String>,
    queue: VecDeque<Notice>,
    current: Option<(Notice, Instant)>,
    /// Sticky notices, oldest first; the newest is shown. At most one
    /// `ClaudeWaiting` per session, one `Reminder` per reminder and one
    /// update offer.
    sticky: Vec<Notice>,
    fullscreen: bool,
    /// A "Teks disalin" card that came while fullscreen was still reported (the
    /// capture overlay closing), with its time: shown if fullscreen ends soon.
    held_text_copy: Option<(Notice, Instant)>,
    hover: bool,
    /// The visit began over a notice with a button: hover does not open the
    /// panel (a wheel notch does) until the pointer leaves.
    hover_blocked: bool,
    /// The pointer's visit began on the current notice: only then does its
    /// expiry wait for the pointer. A notice that arrives under a pointer
    /// already there (over an open panel, say) runs its time as usual.
    visit_on_notice: bool,
    /// Susun's pick step is running: it keeps the panel open.
    arrange_pick: bool,
    /// The Arranged notice's name field is up: the notice waits.
    arrange_naming: bool,
    /// The sticky notice with buttons (a reminder, the update offer) that
    /// already kept one visit's hover off: the next visit opens the panel,
    /// with the notice in its strip.
    reminder_seen: Option<Notice>,
    /// "Mode buka": how the pointer opens the panel.
    open_mode: OpenMode,
    /// The panel was opened to stay (hover-and-stay, or a click): it closes
    /// on a click outside the island, not when the pointer leaves.
    latched: bool,
    /// When hover last opened the closed panel; cleared when it closes.
    /// The media buttons wait `MEDIA_HOVER_GUARD` from then.
    hover_opened: Option<Instant>,
    /// An editor window is open; it keeps the panel open like hover.
    editor_open: bool,
    /// A dropdown opened from the panel is open (the Rekam page's device
    /// list); it keeps the panel open like an editor, and a press on it is
    /// not a click outside.
    menu_open: bool,
    /// The CLI page's input has the keyboard; it keeps the panel open like
    /// an editor.
    cli_focused: bool,
    /// The CLI page shows the enlarged panel; back to small when the panel
    /// closes.
    cli_tall: bool,
    /// How many lines the CLI output is scrolled up from the newest; 0
    /// follows new output. Reset when the panel closes.
    cli_scroll: usize,
    /// The CLI page's folder menu is open. It never takes the keyboard;
    /// closed by a pick, a click beside it, Esc, a page change or the
    /// panel closing.
    cli_menu: bool,
    /// The Clipboard search field has the keyboard; it keeps the panel open
    /// like the CLI input.
    clip_focused: bool,
    /// The Notifikasi page's hidden input has the keyboard; it keeps the
    /// panel open like the CLI input.
    notif_focused: bool,
    /// "Hapus semua" was clicked once: armed ("Yakin?") until then, a second
    /// click before it clears the history. Anything else disarms it.
    notif_armed: Option<Instant>,
    /// The Clipboard page's "Hapus semua" was clicked once: armed until then,
    /// a second click before it clears every entry not pinned. Anything else
    /// disarms it.
    clip_armed: Option<Instant>,
    /// The Clipboard card currently shown in the preview, if any. Ends on a
    /// page change, the panel closing, or its back button.
    clip_preview: Option<u64>,
    /// A hotkey opened the panel on this page (the Clipboard's or the
    /// Devices'): it stays open (no hover, no keyboard) until the pointer
    /// comes (then hover holds it), the hotkey again, a copy, or
    /// `ClipHoldEnd`.
    hotkey_held: Option<Page>,
    /// Files are being dragged over the island: the panel is open on the
    /// shelf for them. Hover takes over like it does from `clip_held`;
    /// `ShelfDrag(false)` ends it.
    shelf_held: bool,
    /// Hover mode only: files were dropped and the panel was latched for
    /// them (`ShelfDropped`). The visit they were dropped in does not end it;
    /// the next one hands the panel to hover. Always `No` unless `latched`.
    shelf_drop: DropVisit,
    /// The phone link over the Shelf page (`phone_stage()`): `App` sets it
    /// with `PhoneStage`, a phone needing the owner with `PhoneAttention`.
    phone: Option<PhoneStage>,
    /// The quick search is open (over `search_prev`'s page); it holds the
    /// panel open like the CLI input does.
    search_open: bool,
    search_prev: Page,
    /// A shortcut tile was clicked: the panel stays shut, whatever keeps it
    /// open (an editor; the CLI input lets go), until the pointer leaves the island
    /// and comes back. Leaving alone is not enough: once the panel shrinks
    /// the pointer is over transparent pixels, so the leave arrives at the
    /// next small move, before the screen clip or picker is up.
    collapsed: Collapse,
    pomodoro: Pomodoro,
    /// The panel page, kept across closes so the panel reopens where it was left.
    page: Page,
    /// "Halaman panel": the order the wheel walks and the pages it skips.
    pages: PanelPages,
    /// "Pintasan": the tiles the Pintasan page shows.
    tiles: ShortcutTiles,
    /// Wheel delta not yet worth a whole page; cleared when the panel closes.
    wheel: i32,
    notes_page: usize,
    /// The Notes page's view last used (Kartu by default).
    notes_view: NotesView,
    reminders_page: usize,
    /// Day view: which chunk of the day's events "+N lagi" has paged to.
    day_page: usize,
    today: NaiveDate,
    cal_view: CalView,
    cal_anchor: NaiveDate,
    cal_selected: NaiveDate,
    /// The cleaner, kept from "Bersihkan" until its back button or the end
    /// rule (`clean_result`). It shows only while the page is System
    /// (`cleaner()`); other pages, a closed panel and the search leave it be.
    cleaner: Option<CleanerUi>,
    /// A clean ended while the cleaner existed: `Some(false)` its result has
    /// not been shown yet, `Some(true)` it has (the cleaner goes once it is
    /// no longer on an open System panel).
    clean_result: Option<bool>,
    /// When the reducer last asked for an own-mode scan, and for a Mole
    /// detect or preview (the request's time, not the scan's end): the
    /// cleaner looks again only after `CLEAN_SCAN_STALE`.
    own_scan_at: Option<Instant>,
    mole_preview_at: Option<Instant>,
    /// How many Mole log lines the view is scrolled up from the newest; 0
    /// follows new output.
    mole_log_scroll: usize,
    /// A clean asked for has not finished: the cleaner's rows and button
    /// take no clicks meanwhile.
    clean_busy: bool,
    /// The cleaner's mode last used ("Pilih sendiri" by default).
    clean_mode: CleanMode,
    mole: MolePhase,
    /// "+ Sistem (admin)" and "+ Media game > 90 hari".
    mole_opts: MoleOpts,
    /// A Mole notice was clicked: the next panel on the System page opens
    /// the cleaner on Mole's log.
    mole_pending: bool,
    /// The pointer visited the current screenshot preview, or its file was
    /// opened: its expiry is no longer "ignored", so it never deletes.
    shot_touched: bool,
    /// The panel stays open until then after something the user did in it
    /// (`ACTIVITY_LINGER`). Never opens a closed panel.
    linger_until: Option<Instant>,
    /// `linger_until` is still in the future, as of the last `apply`
    /// (`panel_open` has no clock of its own).
    lingering: bool,
    /// "Notifikasi saat notch dipakai": a real toast over a busy notch is
    /// tucked (Compact, the default) or covers it (Full).
    toast_style: ToastStyle,
    /// The current real toast has been shown full because of the context
    /// (idle, a game, a sticky notice, the setting): once full it stays full
    /// until it ends, as a toast always did.
    toast_full: bool,
    /// The pointer is on the busy toast's own spot (its strip, its slot, or
    /// the peeked full toast).
    toast_pointer: bool,
    /// The pointer is on a recorded source's level group of the REC view on
    /// the closed notch: it keeps the hover from opening the panel.
    rec_mute_hot: Option<Source>,
    /// The current toast's full content was on screen (full, peeked or
    /// clicked).
    toast_seen: bool,
    /// A busy toast came and went unseen: a small dot on the compact notch
    /// says so until a peek or the Notifikasi page clears it. Not persisted.
    toast_dot: bool,
    /// The recording in progress (audio or screen), as `App` last reported it.
    rec: Option<RecStatus>,
    /// The newest finished audio recordings, for the Rekam page.
    rec_recent: Vec<RecEntry>,
    /// The Rekam page's tab: the kind it lists and its big button starts.
    /// It follows the running recording and is locked meanwhile.
    rec_tab: RecKind,
    /// The newest finished screen recordings, for the Layar tab.
    rec_videos: Vec<RecEntry>,
    /// The 3-2-1 before a screen recording, while it runs.
    screen_countdown: Option<u8>,
    /// "Buang" was clicked once and waits for its second click. It does not
    /// run out: "Simpan" sits where Stop does, so a timer would turn a late
    /// "Simpan" into a stop. Any other click, a change of the recording or
    /// leaving the page takes it back.
    screen_discard_armed: bool,
}

/// How a real Windows toast shows now: the whole notice (`Full`), a strip
/// under the open panel's top edge (`Strip`), or a small logo beside a
/// compact view (`Slot`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastForm {
    Full,
    Strip,
    Slot,
}

/// A notice made from a real Windows toast (`to_notice` of the notification
/// source): it carries the toast's origin.
pub fn is_real_toast(notice: &Notice) -> bool {
    matches!(notice.kind, NoticeKind::App { toast: Some(_), .. })
}

/// A notice that may tuck into the slot beside a compact view: a real toast,
/// or a Claude hook notice.
pub fn is_tuckable(notice: &Notice) -> bool {
    is_real_toast(notice)
        || matches!(
            notice.kind,
            NoticeKind::ClaudeDone { .. } | NoticeKind::ClaudeWaiting { .. }
        )
}

impl IslandState {
    pub fn new(today: NaiveDate, pomo: PomoSettings) -> Self {
        Self {
            media: None,
            timeline: None,
            rec: None,
            rec_recent: Vec::new(),
            rec_tab: RecKind::Audio,
            rec_videos: Vec::new(),
            screen_countdown: None,
            screen_discard_armed: false,
            lyrics_on: false,
            lyrics_ready: false,
            caption_line: None,
            queue: VecDeque::new(),
            current: None,
            sticky: Vec::new(),
            fullscreen: false,
            held_text_copy: None,
            hover: false,
            hover_blocked: false,
            visit_on_notice: false,
            arrange_pick: false,
            arrange_naming: false,
            reminder_seen: None,
            open_mode: OpenMode::Hover,
            latched: false,
            hover_opened: None,
            editor_open: false,
            menu_open: false,
            cli_focused: false,
            cli_tall: false,
            cli_scroll: 0,
            cli_menu: false,
            clip_focused: false,
            notif_focused: false,
            notif_armed: None,
            clip_armed: None,
            clip_preview: None,
            hotkey_held: None,
            shelf_held: false,
            shelf_drop: DropVisit::No,
            phone: None,
            search_open: false,
            search_prev: Page::Calendar,
            collapsed: Collapse::No,
            pomodoro: Pomodoro::new(pomo),
            page: Page::Calendar,
            pages: PanelPages::default(),
            tiles: ShortcutTiles::default(),
            wheel: 0,
            notes_page: 0,
            notes_view: NotesView::Cards,
            reminders_page: 0,
            day_page: 0,
            today,
            cal_view: CalView::Month,
            cal_anchor: today,
            cal_selected: today,
            cleaner: None,
            clean_result: None,
            own_scan_at: None,
            mole_preview_at: None,
            mole_log_scroll: 0,
            clean_busy: false,
            clean_mode: CleanMode::Own,
            mole: MolePhase::Unknown,
            mole_opts: MoleOpts::default(),
            mole_pending: false,
            shot_touched: false,
            linger_until: None,
            lingering: false,
            toast_style: ToastStyle::Compact,
            toast_full: false,
            toast_pointer: false,
            rec_mute_hot: None,
            toast_seen: false,
            toast_dot: false,
        }
    }

    pub fn apply(&mut self, event: Event, now: Instant) -> Vec<Effect> {
        let calendar_was_shown = self.view() == View::Panel(Page::Calendar);
        let calendar_was = (self.cal_view, self.cal_anchor);
        let selected_was = self.cal_selected;
        let panel_was_open = self.panel_open();
        let cleaner_was = self.cleaner.map(|c| c.mode);
        let shown_was = self.cleaner_shown();
        let hover_on = matches!(event, Event::Hover(true));
        let page_was = self.page;
        let toast_held_was = self.toast_held_spot();
        // The linger runs out here, after the "was" values above saw the
        // panel as the user last did (the close below still cleans up after
        // it). From here on `panel_open_now` is the panel the event meets.
        self.lingering = self.linger_until.is_some_and(|until| until > now);
        if !self.lingering {
            self.linger_until = None;
        }
        let panel_open_now = self.panel_open();
        let panel_view_now = matches!(self.view(), View::Panel(_));
        let linger_trigger = self.linger_trigger(&event, now);
        let mut effects = Vec::new();
        // A linger that ran out may have moved the held toast: its grace
        // first, before `advance` judges it unheld.
        self.toast_hold_moved(toast_held_was, now);
        // Finish a phase whose end has passed before handling the input, so a
        // click that beats the deadline's Tick never pauses the timer at 0:00.
        if let Some(done) = self.pomodoro.tick(now) {
            self.phase_done(done, &mut effects);
        }
        self.advance(now, &mut effects);
        self.expire_confirm(now);
        let toast_held = self.toast_held_spot();
        match event {
            Event::Media(media) => self.set_media(media, now),
            Event::MediaTimeline(timeline) => self.timeline = timeline,
            Event::LyricsReady(ready) => self.lyrics_ready = ready,
            Event::LyricsSetting(on) => self.lyrics_on = on,
            Event::CaptionLine(line) => self.caption_line = line.filter(|t| !t.is_empty()),
            Event::RecStatus(status) => {
                // The Rekam page follows the recording that runs, and stays
                // on its tab once it ends.
                if let Some(s) = &status {
                    self.rec_tab = s.kind;
                }
                // "Yakin buang?" was asked of the recording as it stood.
                if self.rec != status {
                    self.screen_discard_armed = false;
                }
                self.rec = status;
            }
            Event::RecRecent(list, _) | Event::RecMarks(list) => self.rec_recent = list,
            Event::VideoRecent(list, _) | Event::VideoMarks(list) => self.rec_videos = list,
            Event::ScreenCountdown(n) => {
                let begins = self.screen_countdown.is_none() && n.is_some();
                let ends = self.screen_countdown.is_some() && n.is_none();
                self.screen_countdown = n;
                if begins {
                    self.yield_to_countdown();
                }
                // It ends under a pointer that stays (the recording starts,
                // or Esc): the pointer came to watch the numbers, so the
                // panel stays shut for the rest of the visit.
                if ends && self.hover {
                    self.hover_blocked = true;
                }
            }
            Event::Notice(notice) => match &notice.kind {
                NoticeKind::ClaudeWaiting { .. }
                | NoticeKind::Reminder { .. }
                | NoticeKind::StickyReminder { .. }
                | NoticeKind::MoleFailed => {
                    if let Some(key) = sticky_key(&notice) {
                        self.clear_sticky(key);
                    }
                    // The sticky slot is hidden in fullscreen, so show it briefly like
                    // any other new notice; it stays in `sticky` for afterwards.
                    if self.fullscreen {
                        self.queue.push_back(notice.clone());
                    }
                    self.sticky.push(notice);
                }
                // The update offer: sticky like a reminder, one slot for any
                // version (a newer or repeated offer replaces the old one).
                // An offer is not urgent: no brief copy over a fullscreen app,
                // it simply shows once the app is gone.
                // The very same offer again (the daily check, a restart, a
                // manual check) is not a new appearance: it stays where it
                // stands and keeps its spent first visit.
                NoticeKind::UpdateAvailable { .. } => {
                    if !self.sticky.contains(&notice) {
                        self.clear_sticky(Sticky::Update);
                        self.sticky.push(notice);
                    }
                }
                NoticeKind::ClaudeDone { session_id } => {
                    self.clear_sticky(Sticky::Session(session_id));
                    self.queue.push_back(notice);
                }
                // A real toast over a busy notch that already shows one (a
                // strip or a slot; a Claude notice in the slot is never
                // replaced), with nothing waiting: the newest replaces
                // it where it stands and runs its own time. Behind a full
                // toast or any other notice, or with others queued (a run of
                // toasts must not hold them back, nor jump ahead of older
                // toasts), it queues, as every notice does.
                NoticeKind::App { toast: Some(_), .. } => {
                    if self.toast_tucked()
                        && self.queue.is_empty()
                        && self.current.as_ref().is_some_and(|(n, _)| is_real_toast(n))
                    {
                        if !self.toast_seen && self.toast_style == ToastStyle::Compact {
                            self.toast_dot = true;
                        }
                        self.current = Some((notice, now + NOTICE_DURATION));
                        self.toast_full = false;
                        self.toast_seen = false;
                        // A new toast: the pointer's spot is told again by
                        // `App`'s next move.
                        self.toast_pointer = false;
                    } else {
                        self.queue.push_back(notice);
                    }
                }
                // A transcript ends: its "Bikin transkrip" still waiting in
                // the queue (a short recording) has no point any more. One
                // already on screen stays.
                NoticeKind::TranscriptReady { audio: ended }
                | NoticeKind::TranscriptFailed { audio: ended } => {
                    self.queue.retain(|n| {
                        !matches!(&n.kind, NoticeKind::TranscriptStarting { audio }
                            if crate::transcribe::queue::same_audio(audio, ended))
                    });
                    self.queue.push_back(notice);
                }
                NoticeKind::App { .. }
                | NoticeKind::BatteryLow
                | NoticeKind::SystemLow
                | NoticeKind::CleanDone
                | NoticeKind::Countdown { .. }
                | NoticeKind::MoleDone
                | NoticeKind::ShotSaved { .. }
                | NoticeKind::RecSaved { .. }
                | NoticeKind::RecFailed { .. }
                | NoticeKind::RecMicDenied
                | NoticeKind::RecFolderBlocked { .. }
                | NoticeKind::RecInfo
                | NoticeKind::TranscriptInfo
                | NoticeKind::TranscriptStarting { .. }
                | NoticeKind::TranscriptSettings
                | NoticeKind::ShotDeleted
                | NoticeKind::DevicePlugged { .. }
                | NoticeKind::DeviceSafe
                | NoticeKind::Arranged { .. }
                | NoticeKind::UpdateInfo
                | NoticeKind::WhatsNew
                | NoticeKind::Pomodoro => self.queue.push_back(notice),
                // The download's percent: one notice, replaced where it
                // stands (current or queued) so it never re-enters, and
                // timed from this update, not from the first.
                // The install started (from the offer or from the tray or
                // Tentang): the offer has done its job.
                NoticeKind::UpdateProgress { .. } => {
                    self.clear_sticky(Sticky::Update);
                    if let Some((current, expires)) = &mut self.current
                        && is_update_progress(current)
                    {
                        *current = notice;
                        *expires = now + UPDATE_PROGRESS_DURATION;
                    } else if let Some(queued) = self.queue.iter_mut().find(|n| is_update_progress(n))
                    {
                        *queued = notice;
                    } else {
                        self.queue.push_back(notice);
                    }
                }
                // A failure ends the download's percent, shown or waiting.
                NoticeKind::UpdateFailed => {
                    self.queue.retain(|n| !is_update_progress(n));
                    if matches!(&self.current, Some((n, _)) if is_update_progress(n)) {
                        self.current = None;
                    }
                    self.queue.push_back(notice);
                }
                // A newer screenshot replaces an older preview and a
                // "Disalin" (both kept, nothing deleted); it never removes
                // another kind of notice and never shows over a game.
                NoticeKind::Screenshot { .. } => {
                    if !self.fullscreen {
                        let replaced = |n: &Notice| {
                            shot_of(n).is_some()
                                || n.kind == NoticeKind::Copied
                                || is_clip_preview(n)
                        };
                        self.queue.retain(|n| !replaced(n));
                        if matches!(&self.current, Some((n, _)) if replaced(n)) {
                            self.current = None;
                        }
                        self.queue.push_back(notice);
                    }
                }
                // Never over a fullscreen app (`App` checks first and tries
                // again later; this only guards a race).
                NoticeKind::Greeting { .. } | NoticeKind::SleepReminder { .. } => {
                    if !self.fullscreen {
                        self.queue.push_back(notice);
                    }
                }
                // Only the latest copy is worth saying; none over a game.
                NoticeKind::Copied => {
                    if !self.fullscreen {
                        self.queue.retain(|n| n.kind != NoticeKind::Copied);
                        if matches!(&self.current, Some((n, _)) if n.kind == NoticeKind::Copied) {
                            self.current = None;
                        }
                        self.queue.push_back(notice);
                    } else if notice.key == "shot-text" {
                        self.held_text_copy = Some((notice, now));
                    }
                }
                // The preview of a copy made elsewhere: like "Disalin" only
                // the latest is worth showing (it replaces an older preview
                // or a "Disalin"), and none over a game.
                NoticeKind::ClipPreview { .. } => {
                    if !self.fullscreen {
                        let replaced =
                            |n: &Notice| n.kind == NoticeKind::Copied || is_clip_preview(n);
                        self.queue.retain(|n| !replaced(n));
                        if matches!(&self.current, Some((n, _)) if replaced(n)) {
                            self.current = None;
                        }
                        self.queue.push_back(notice);
                    }
                }
            },
            Event::ClaudeActivity { session_id } => self.clear_sticky(Sticky::Session(&session_id)),
            Event::Fullscreen(on) => {
                self.fullscreen = on;
                // Only the overlay's last moments count, not a game.
                if let Some((notice, at)) = self.held_text_copy.take()
                    && !on
                    && now.saturating_duration_since(at) <= HELD_COPY_MAX
                {
                    self.queue.retain(|n| n.kind != NoticeKind::Copied);
                    self.queue.push_back(notice);
                }
                if on {
                    self.latched = false;
                    self.end_linger();
                }
                // Hidden by a game: the preview goes, its file kept.
                if on {
                    self.queue.retain(|n| shot_of(n).is_none());
                    if matches!(&self.current, Some((n, _)) if shot_of(n).is_some()) {
                        self.current = None;
                    }
                    // A copy preview is stale by the time the game ends.
                    self.queue.retain(|n| !is_clip_preview(n));
                    if matches!(&self.current, Some((n, _)) if is_clip_preview(n)) {
                        self.current = None;
                    }
                }
            }
            Event::Hover(on) => {
                // The pointer left the notice it held: at least the grace more.
                let held = self
                    .current
                    .as_ref()
                    .is_some_and(|(n, _)| self.notice_held(n));
                if !on
                    && held
                    && let Some((_, expires)) = &mut self.current
                {
                    *expires = (*expires).max(now + SHOT_LEAVE_GRACE);
                }
                if on && !self.hover {
                    self.hover_blocked = !panel_open_now && self.notice_blocks_hover();
                    self.visit_on_notice = self.notice_covers();
                    // A sticky notice with buttons (a reminder, the update
                    // offer) keeps hover off for one visit only.
                    if self.hover_blocked && !self.notice_covers() {
                        self.reminder_seen = self.sticky.last().cloned();
                    }
                }
                if !on {
                    self.hover_blocked = false;
                    self.visit_on_notice = false;
                    // The pointer left the island, and the busy toast's spot
                    // with it.
                    self.toast_pointer = false;
                    self.rec_mute_hot = None;
                }
                self.hover = on;
                // The drop's own visit ends when the pointer leaves it; a
                // later visit hands the panel to hover, as for any panel.
                match (self.shelf_drop, on) {
                    (DropVisit::Here, false) => self.shelf_drop = DropVisit::Left,
                    (DropVisit::Left, true) => {
                        self.shelf_drop = DropVisit::No;
                        self.latched = false;
                    }
                    _ => {}
                }
                // The pointer arrived: hover holds the hotkey's panel now,
                // and leaving closes it as usual.
                if on {
                    self.hotkey_held = None;
                    self.shelf_held = false;
                }
                self.collapsed = match (self.collapsed, on) {
                    (Collapse::Shut, false) => Collapse::Left,
                    // A new visit: the user came back for the panel.
                    (Collapse::Left, true) => Collapse::No,
                    (c, _) => c,
                };
            }
            Event::OpenMode(mode) => {
                self.open_mode = mode;
                self.latched = false;
                self.end_linger();
            }
            Event::ToastStyle(style) => {
                self.toast_style = style;
                // Full never keeps a dot: the toasts cover the notch again.
                if style == ToastStyle::Full {
                    self.toast_dot = false;
                }
            }
            Event::RecMuteHot(source) => {
                self.rec_mute_hot = source.filter(|_| self.rec_mute_groups_shown());
            }
            Event::ToastPointer(on) => {
                // The pointer left what held the toast: at least the grace
                // more, so a click is never beaten by the timeout.
                let held = self
                    .current
                    .as_ref()
                    .is_some_and(|(n, _)| self.notice_held(n));
                self.toast_pointer = on
                    && (self.current.as_ref().is_some_and(|(n, _)| is_tuckable(n))
                        || (self.current.is_none() && self.sticky_slot_candidate()));
                if !on
                    && held
                    && let Some((_, expires)) = &mut self.current
                {
                    *expires = (*expires).max(now + SHOT_LEAVE_GRACE);
                }
            }
            // A click outside the island: a panel kept open closes. Under the
            // pointer (an odd case) it stays shut until the pointer comes back.
            Event::Dismiss if self.arrange_pick => {}
            Event::Dismiss => {
                self.end_linger();
                if self.latched {
                    self.latched = false;
                    if self.hover {
                        self.collapse();
                    }
                }
            }
            Event::PanelShut => {
                if self.panel_open() {
                    self.collapse();
                }
            }
            Event::EditorOpen(on) => self.editor_open = on,
            // Only a panel that shows may be held: a dropdown never opens one.
            Event::MenuOpen(on) => self.menu_open = on && self.panel_open(),
            Event::CliFocus(on) => self.cli_focused = on,
            Event::ClipFocus(on) => self.clip_focused = on,
            Event::NotifFocus(on) => self.notif_focused = on,
            Event::ClipHotkey => self.clip_hotkey(),
            Event::ClipHoldEnd => self.hotkey_held = None,
            Event::DevicesHotkey => self.devices_hotkey(),
            Event::ArrangeHotkey => self.page_hotkey(Page::Arrange),
            Event::ArrangePick(on) => self.arrange_pick = on,
            Event::ArrangeNaming(on) => self.arrange_naming = on,
            Event::PrintScreen => self.print_screen(&mut effects),
            Event::SearchHotkey => self.search_hotkey(&mut effects),
            Event::SearchOpen => {
                if self.search_open {
                    if !self.fullscreen {
                        effects.push(Effect::FocusSearch);
                    }
                } else {
                    self.search_hotkey(&mut effects);
                }
            }
            Event::SearchClose => self.close_search(),
            Event::ClipCommit => {
                if self.view() == View::Panel(Page::Clipboard) {
                    self.collapse();
                }
            }
            Event::ClipPreview(None) => self.clip_preview = None,
            Event::ClipPreview(Some(id)) => {
                if self.view() == View::Panel(Page::Clipboard) {
                    self.clip_preview = Some(id);
                }
            }
            Event::CliScroll { lines, max } => {
                if self.view() == View::Panel(Page::Cli) {
                    let scrolled = self.cli_scroll as i64 + i64::from(lines);
                    self.cli_scroll = scrolled.clamp(0, max as i64) as usize;
                }
            }
            Event::CliOutput(n) => {
                // A view scrolled up stays on what it shows; at 0 it follows.
                if self.cli_scroll > 0 {
                    self.cli_scroll = self.cli_scroll.saturating_add(n);
                }
            }
            Event::MoleLogScroll { lines, max } => {
                if self.mole_log_visible() {
                    let scrolled = self.mole_log_scroll as i64 + i64::from(lines);
                    self.mole_log_scroll = scrolled.clamp(0, max as i64) as usize;
                }
            }
            Event::MoleLogLines(n) => {
                if self.mole_log_scroll > 0 {
                    self.mole_log_scroll = self.mole_log_scroll.saturating_add(n);
                }
            }
            Event::Wheel(delta) => {
                // A wheel notch over the sticky reminder peeks at the panel
                // (its strip), and that notch is spent on opening it, not on
                // turning the page. Over a temporary notice the wheel is the
                // notice's: the panel stays behind it.
                if self.hover_blocked && !self.notice_covers() && self.open_mode != OpenMode::Click
                {
                    self.hover_blocked = false;
                    self.wheel = 0;
                } else {
                    self.wheel(delta)
                }
            }
            Event::PageFlick { next } => {
                // The wheel's rules: the peek over the sticky reminder spends
                // the flick on opening the panel.
                if self.hover_blocked && !self.notice_covers() && self.open_mode != OpenMode::Click
                {
                    self.hover_blocked = false;
                    self.wheel = 0;
                } else if self.can_turn_page() {
                    // A vertical residue must not add a second step.
                    self.wheel = 0;
                    self.turn_page(if next { 1 } else { -1 });
                } else if self.cleaner_shown() {
                    // The cleaner holds the wheel: nothing is saved up.
                    self.wheel = 0;
                }
            }
            Event::Today(date) => self.set_today(date),
            Event::ReminderCleared(id) => self.clear_sticky(Sticky::Reminder(&id)),
            Event::StickyReminderCleared(id) => self.clear_sticky(Sticky::Note(&id)),
            Event::UpdateWithdrawn => self.clear_sticky(Sticky::Update),
            Event::Click(hit) => self.click(hit, now, &mut effects),
            Event::Calendar(_)
            | Event::Toast(_)
            | Event::Update(_)
            | Event::Rec(..)
            | Event::Screen(..)
            | Event::Transcribe(..)
            | Event::TranscribeDownload(..)
            | Event::Captions(..)
            | Event::Lyrics(_)
            | Event::Cli(_)
            | Event::ExplorerFolders { .. }
            | Event::SystemSample(_)
            | Event::Audio(..)
            | Event::Devices(_)
            | Event::Arrange(_)
            | Event::SearchIndex(_)
            | Event::SearchFiles(_)
            | Event::SearchDetail { .. }
            | Event::ShelfDrop(_)
            | Event::ShelfDragOver(_)
            | Event::Phone(..)
            | Event::Clean(_)
            | Event::Mole(_)
            | Event::ShotFolder { .. }
            | Event::ShotSaveDone { .. }
            | Event::ShotFileSaved { .. }
            | Event::ShotText { .. }
            | Event::ShotRecycled { .. }
            | Event::ClipPacked { .. }
            | Event::ShelfDecoded { .. }
            | Event::ClipPreviewReady { .. }
            | Event::Tick => {}
            Event::CleanFinished => self.clean_finished(now, &mut effects),
            Event::CleanScanFailed => self.own_scan_at = None,
            Event::CleanModeSetting(mode) => self.clean_mode = mode,
            Event::NotesViewSetting(view) => self.notes_view = view,
            Event::PanelPages(pages) => self.set_pages(pages),
            Event::ShortcutTiles(tiles) => self.tiles = tiles,
            // Files over the island: the panel opens on the shelf and stays
            // while they hover. In a fullscreen game the island is hidden, so
            // no drag reaches it (and `view` stays hidden if one did).
            Event::ShelfDrag(true) => {
                self.page = Page::Shelf;
                self.collapsed = Collapse::No;
                self.shelf_held = true;
            }
            // Never touches a drop's latch: the 600 ms leave timer and an
            // empty drop end only the drag's own hold.
            Event::ShelfDrag(false) => self.shelf_held = false,
            // Dropped and put on the shelf: the panel opens on it and stays,
            // latched like a click. In Hover mode the drop's own visit does
            // not end it (see `DropVisit`); HoverStay and Click already
            // keep a latched panel until a click outside.
            Event::ShelfDropped => {
                if !self.fullscreen {
                    self.latch_on_shelf();
                }
            }
            Event::ShelfSign(i) => {
                if self.view() == View::Panel(Page::Shelf) {
                    self.collapse_for(Effect::ShelfSign(i), &mut effects);
                }
            }
            // The phone link needs the owner (files arrive): the same latch
            // as a drop, with the phone's stage on it. Not in fullscreen,
            // where the island is hidden.
            Event::PhoneAttention(stage) => {
                if !self.fullscreen {
                    self.phone = Some(stage);
                    self.latch_on_shelf();
                }
            }
            Event::PhoneStage(stage) => self.phone = stage,
            // The pointer left before the dwell, so no `Hover(false)` comes.
            Event::ShelfDropLeft => {
                if self.shelf_drop == DropVisit::Here {
                    self.shelf_drop = DropVisit::Left;
                }
            }
            // Only the open Mixer page takes a level.
            Event::MixerLevel(i, level) => {
                if self.view() == View::Panel(Page::Mixer) {
                    effects.push(Effect::MixerLevel(i, level));
                }
            }
            Event::MoleFound(found) => self.mole_found(found, now, &mut effects),
            Event::MolePreviewed { opts, ok } => {
                if self.mole == MolePhase::Scanning(opts) {
                    self.mole = MolePhase::Previewed { opts, ok };
                }
            }
            Event::MoleFinished { ok } => {
                if self.mole == MolePhase::Running {
                    self.mole = MolePhase::Finished { ok };
                    // Its result waits to be shown before the cleaner ends.
                    if self.cleaner.is_some() {
                        self.clean_result = Some(false);
                    }
                }
            }
        }
        // A key that closed or opened the panel under the pointer moved the
        // toast it held: the hold ends with the grace, before `advance` sees
        // the new form unheld (an Idle close would drop it unseen).
        self.toast_hold_moved(toast_held, now);
        // A new notice or a dismissal may have left the slot free for the next queued one.
        self.advance(now, &mut effects);
        let toast_held = self.toast_held_spot();
        // The pointer over the preview: its expiry is no longer "ignored".
        if self.hover && self.shown_shot().is_some() {
            self.shot_touched = true;
        }
        // The search closed (or the panel went away some other way): the
        // page it came over returns, and the keyboard with it. Another page
        // taking its place (the Clipboard hotkey, files dragged over, a Mole
        // notice) closes it too and stays. First, so what follows sees the
        // panel as the search left it.
        if (self.search_open || self.page == Page::Search)
            && (self.page != Page::Search || !self.panel_open())
        {
            self.search_open = false;
            if self.page == Page::Search {
                self.page = self.search_prev;
            }
            effects.push(Effect::ReleaseSearchFocus);
        }
        // The input lets go once its page is gone: another page, or the
        // panel shut for a shortcut.
        if self.cli_focused && (self.page != Page::Cli || self.collapsed != Collapse::No) {
            self.cli_focused = false;
            effects.push(Effect::ReleaseCliFocus);
        }
        // The cleaner keeps its place across a close and page changes. It
        // ends with its back button, or once the result of a clean it
        // showed has been seen and it is no longer on an open System panel.
        if self.clean_result == Some(false) && self.cleaner_shown() {
            self.clean_result = Some(true);
        }
        if self.clean_result == Some(true)
            && self.cleaner.is_some()
            && !(self.page == Page::System && self.panel_open())
        {
            self.cleaner = None;
        }
        if self.cleaner.is_none() {
            self.clean_result = None;
            self.mole_log_scroll = 0;
        }
        // A Mole notice was clicked: the cleaner opens on its log.
        if self.mole_pending && self.page == Page::System && self.panel_open() {
            self.mole_pending = false;
            self.open_mole_cleaner(now, &mut effects);
        }
        // Mole mode left: a preview stops, its result is thrown away.
        let mole_now = self.cleaner.map(|c| c.mode);
        if cleaner_was == Some(CleanMode::Mole) && mole_now != Some(CleanMode::Mole) {
            self.leave_mole(&mut effects);
        }
        // An armed button never waits behind a closed panel or another page.
        if self.cleaner.is_some() && !(self.page == Page::System && self.panel_open()) {
            self.disarm_cleaner();
        }
        // The cleaner shows again (the panel reopened, the page came back,
        // "Bersihkan" over a cached result): look again only if what it
        // shows is old.
        if !shown_was && self.cleaner_shown() {
            self.refresh_if_stale(now, &mut effects);
        }
        if self.clip_focused && (self.page != Page::Clipboard || self.collapsed != Collapse::No) {
            self.clip_focused = false;
            effects.push(Effect::ReleaseClipFocus);
        }
        if self.notif_focused
            && (self.page != Page::Notifications || self.collapsed != Collapse::No)
        {
            self.notif_focused = false;
            effects.push(Effect::ReleaseNotifFocus);
        }
        // "Hapus semua" disarms with its page or the panel.
        if self.notif_armed.is_some() && (self.page != Page::Notifications || !self.panel_open()) {
            self.notif_armed = None;
        }
        if self.clip_armed.is_some() && (self.page != Page::Clipboard || !self.panel_open()) {
            self.clip_armed = None;
        }
        if self
            .hotkey_held
            .is_some_and(|page| self.page != page || self.collapsed != Collapse::No)
        {
            self.hotkey_held = None;
        }
        if self.shelf_held && (self.page != Page::Shelf || self.collapsed != Collapse::No) {
            self.shelf_held = false;
        }
        // The menu belongs to the CLI page of an open panel.
        if self.cli_menu && (self.page != Page::Cli || !self.panel_open()) {
            self.cli_menu = false;
        }
        // Hover and stay: the panel the pointer opened stays until a click
        // outside, once it is what shows (not while a notice covers it).
        if self.hover_stay_latches() {
            self.latched = true;
        }
        // Whatever unlatched the panel (a click outside, a card, fullscreen,
        // a mode change) ends the drop's hold with it.
        if !self.latched {
            self.shelf_drop = DropVisit::No;
        }
        // Something the user did in the open panel keeps it open a while
        // longer. Here, around the event, not in `click`: only a panel that
        // was open (an editor closing may have been all that held it) and
        // still may be (a tile's collapse, a fullscreen app and Dismiss end
        // it) lingers.
        if linger_trigger.armed(
            page_was != self.page,
            panel_open_now,
            panel_view_now,
            self.panel_held(),
        ) && self.collapsed == Collapse::No
            && !self.fullscreen
        {
            self.linger_until = Some(now + ACTIVITY_LINGER);
            self.lingering = true;
        } else if linger_trigger == LingerTrigger::StillOpen && !self.panel_held() {
            // The input let go and only an earlier linger is left: it
            // closes at once, as Esc always did.
            self.end_linger();
        }
        // Whatever closed the panel ends it.
        if !self.panel_open() {
            self.end_linger();
        }
        // The preview belongs to the Clipboard page of an open, visible panel
        // (after linger is armed so closing the card menu keeps it open).
        if self.clip_preview.is_some()
            && (self.page != Page::Clipboard || !self.panel_open() || self.fullscreen)
        {
            self.clip_preview = None;
        }
        if hover_on && !panel_open_now && self.panel_open() {
            self.hover_opened = Some(now);
        }
        // Closed, or no longer open by hover or a click (an editor or the
        // CLI input holds it after the pointer left): no guard. A click can
        // beat the hover dwell, so a latched panel keeps its guard.
        if !self.panel_open() || (!self.hover && !self.latched) {
            self.hover_opened = None;
        }
        if panel_was_open && !self.panel_open() {
            // A page that is off was opened by its button for that visit
            // only; the next hover starts on a page that is on. Not while
            // the cleaner is kept on it: it keeps its place.
            if !(self.cleaner.is_some() && self.page == Page::System) {
                self.leave_hidden_page();
            }
            self.wheel = 0;
            self.notes_page = 0;
            self.reminders_page = 0;
            self.cli_tall = false;
            self.cli_scroll = 0;
        }
        let calendar_shown = self.view() == View::Panel(Page::Calendar);
        // Any navigation, a view change, or the calendar leaving the screen
        // (panel closed or another page) starts the day list from the top.
        if calendar_was != (self.cal_view, self.cal_anchor)
            || selected_was != self.cal_selected
            || !calendar_shown
        {
            self.day_page = 0;
        }
        if (calendar_shown && !calendar_was_shown)
            || calendar_was != (self.cal_view, self.cal_anchor)
        {
            let (from, to) = self.cal_range();
            effects.push(Effect::RefreshCalendar { from, to });
        }
        // The level groups go with the running recording (stopped, paused)
        // and behind a fullscreen app. A notice or a sticky one over the REC
        // view only covers them: the pointer is still where it was, so its
        // group stays hot and the panel stays shut until it moves. Gone under
        // a pointer that stays, they leave the panel shut for the rest of the
        // visit: the pointer came to mute, not to open it.
        if self.rec_mute_hot.is_some() && !self.rec_mute_groups_live() {
            self.rec_mute_hot = None;
            if self.hover {
                self.hover_blocked = true;
            }
        }
        // "Yakin buang?" lives on the Rekam page: gone with it (another
        // page, the panel shut, the countdown or a fullscreen app over it).
        if self.screen_discard_armed && self.panel_page_under() != Some(Page::Record) {
            self.screen_discard_armed = false;
        }
        // Last, once the linger, the latch and the inputs have settled what
        // shows: the toast is judged on the view this `apply` leaves.
        self.settle_toast(toast_held, now);
        effects
    }

    pub fn view(&self) -> View {
        if let Some((notice, _)) = &self.current
            && !self.toast_tucked()
        {
            return View::Notice(notice.clone());
        }
        self.base_view()
    }

    /// The view the island would have if the panel were shut right now.
    pub fn view_if_panel_shut(&self) -> View {
        if let Some((notice, _)) = &self.current
            && !self.toast_tucked()
        {
            return View::Notice(notice.clone());
        }
        self.base_view_with(false)
    }

    /// What the island shows with the current notice left out: the view a
    /// tucked toast sits on.
    fn base_view(&self) -> View {
        self.base_view_with(true)
    }

    /// `base_view`; with `panel` false the panel is taken as shut.
    fn base_view_with(&self, panel: bool) -> View {
        if self.fullscreen {
            return View::Hidden;
        }
        // The 3-2-1 before a screen recording outranks the panel for its
        // three seconds: what is about to be recorded must be in view.
        if let Some(n) = self.screen_countdown {
            return View::ScreenCountdown(n);
        }
        // Sticky notices do not block the panel; they show as a strip inside it.
        if panel && self.panel_open() {
            return View::Panel(self.page);
        }
        if let Some(notice) = self.sticky.last()
            && !self.sticky_tucked()
        {
            return View::Notice(notice.clone());
        }
        self.compact_view()
    }

    /// The view under the sticky notice: a recording, the pomodoro, a caption
    /// line, the music or the idle view.
    fn compact_view(&self) -> View {
        // A recording outranks the pomodoro and the music: it must show.
        if self.rec.is_some() {
            return View::RecordCompact;
        }
        if self.pomodoro.is_active() {
            return View::PomodoroCompact;
        }
        // A caption line in the notch takes the place of the music or the
        // idle view only: a recording and the pomodoro stay.
        if self.caption_line.is_some() {
            return View::CaptionCompact;
        }
        if let Some(media) = &self.media {
            if self.lyrics_on && self.lyrics_ready && media.playing {
                return View::MediaLyric;
            }
            return View::MediaCompact;
        }
        View::Idle
    }

    pub fn media(&self) -> Option<&MediaInfo> {
        self.media.as_ref()
    }

    /// A fullscreen app is in front (the island hides).
    pub fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// A timed notice is current; a sticky one waiting underneath does not count.
    pub fn timed_notice_up(&self) -> bool {
        self.current.is_some()
    }

    pub fn timeline(&self) -> Option<&Timeline> {
        self.timeline.as_ref()
    }

    /// The caption text the notch shows, if any.
    pub fn caption_line(&self) -> Option<&str> {
        self.caption_line.as_deref()
    }

    /// The caption line the REC view shows beside the clock: only while the
    /// recording runs (paused, the view says "dijeda" alone).
    pub fn rec_caption(&self) -> Option<&str> {
        self.rec.as_ref().filter(|r| !r.paused())?;
        self.caption_line.as_deref()
    }

    pub fn lyrics_on(&self) -> bool {
        self.lyrics_on
    }

    /// The CLI input has the keyboard and holds the panel open.
    pub fn cli_focused(&self) -> bool {
        self.cli_focused
    }

    /// The CLI page shows the enlarged (560 × 440) panel.
    pub fn cli_tall(&self) -> bool {
        self.cli_tall
    }

    /// Lines the CLI output is scrolled up from the newest.
    pub fn cli_scroll(&self) -> usize {
        self.cli_scroll
    }

    /// The CLI page's folder menu is open.
    pub fn cli_menu(&self) -> bool {
        self.cli_menu
    }

    /// The Clipboard card shown in the preview, if any.
    pub fn clip_preview(&self) -> Option<u64> {
        self.clip_preview
    }

    /// The panel is open (hover, an editor or the CLI input holds it), even
    /// while a notice covers it.
    pub fn panel_is_open(&self) -> bool {
        self.panel_open()
    }

    pub fn lyrics_ready(&self) -> bool {
        self.lyrics_ready
    }

    /// A new track's lyrics are not known yet. When the same track pauses or
    /// resumes, the timeline is re-based at that moment, so a player that
    /// does not report a fresh one neither runs on while paused nor jumps
    /// ahead when it resumes (a fresh one from the watcher replaces it).
    fn set_media(&mut self, media: Option<MediaInfo>, now: Instant) {
        match (&self.media, &media) {
            (Some(old), Some(new)) if old.title == new.title && old.artist == new.artist => {
                if old.playing != new.playing
                    && let Some(t) = &self.timeline
                {
                    self.timeline = Some(lyrics::rebase(t, old.playing, now));
                }
            }
            // Another track, or none: its position is not this one's.
            _ => {
                self.lyrics_ready = false;
                self.timeline = None;
            }
        }
        self.media = media;
    }

    /// The earliest of the current notice's expiry and the pomodoro phase end;
    /// the caller should deliver a `Tick` then.
    pub fn next_deadline(&self) -> Option<Instant> {
        // A preview under the pointer has no deadline until it leaves.
        let notice = self
            .current
            .as_ref()
            .filter(|(n, _)| !self.notice_held(n))
            .map(|(_, expires)| *expires);
        let armed = self.cleaner.and_then(|c| c.armed_until);
        [
            notice,
            self.pomodoro.next_deadline(),
            armed,
            self.notif_armed,
            self.clip_armed,
            self.linger_until,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// The current notice waits for the pointer: it has a button and the
    /// pointer's visit began on it. One that arrived under the pointer (over
    /// an open panel) runs its time, so it never hides the panel for good.
    fn notice_held(&self, notice: &Notice) -> bool {
        (self.hover && self.visit_on_notice && notice_has_action(notice))
            || (self.arrange_naming && matches!(notice.kind, NoticeKind::Arranged { .. }))
            // The pointer on the toast's strip, or peeking at it: it waits.
            || (self.toast_pointer
                && is_tuckable(notice)
                && (self.toast_form() == Some(ToastForm::Strip) || self.toast_peeking()))
    }

    /// Hover and stay latches the panel the pointer holds, once the panel is
    /// what shows: no notice over it, no notice keeping hover off, not shut.
    fn hover_stay_latches(&self) -> bool {
        self.open_mode == OpenMode::HoverStay
            && self.hover
            && !self.hover_blocked
            && self.rec_mute_hot.is_none()
            && self.screen_countdown.is_none()
            && !self.notice_covers()
            && self.collapsed == Collapse::No
            && !self.fullscreen
    }

    /// The armed cleaner button (and "Hapus semua" of the Notifikasi and
    /// Clipboard pages) turns back once `CLEAN_CONFIRM`
    /// has passed.
    fn expire_confirm(&mut self, now: Instant) {
        if self.notif_armed.is_some_and(|until| until <= now) {
            self.notif_armed = None;
        }
        if self.clip_armed.is_some_and(|until| until <= now) {
            self.clip_armed = None;
        }
        if let Some(c) = &mut self.cleaner
            && c.armed_until.is_some_and(|until| until <= now)
        {
            c.armed_until = None;
        }
    }

    /// The panel opens on the shelf and stays, latched like a click, for
    /// something that arrived by itself (a drop, a phone). In Hover mode the
    /// visit it arrived in does not end it (see `DropVisit`).
    fn latch_on_shelf(&mut self) {
        self.page = Page::Shelf;
        self.collapsed = Collapse::No;
        self.shelf_held = false;
        self.latched = true;
        self.shelf_drop = if self.open_mode == OpenMode::Hover {
            DropVisit::Here
        } else {
            DropVisit::No
        };
    }

    /// The phone link's view is what the panel shows: the shelf, with a
    /// stage, on an open panel.
    fn phone_shown(&self) -> Option<PhoneStage> {
        if self.view() == View::Panel(Page::Shelf) {
            self.phone
        } else {
            None
        }
    }

    /// The cleaner is what the panel shows (the view is the System panel;
    /// a notice over it, another page or a closed panel do not count).
    fn cleaner_shown(&self) -> bool {
        self.cleaner.is_some() && self.view() == View::Panel(Page::System)
    }

    /// The cleaner shows in its own mode.
    fn own_shown(&self) -> bool {
        self.cleaner_shown() && self.cleaner.is_some_and(|c| c.mode == CleanMode::Own)
    }

    /// The cleaner shows in Mole mode.
    fn mole_shown(&self) -> bool {
        self.cleaner_shown() && self.cleaner.is_some_and(|c| c.mode == CleanMode::Mole)
    }

    /// Mole's log is what shows: a clean that runs or ended, or a preview
    /// whose log was asked for.
    fn mole_log_visible(&self) -> bool {
        self.mole_shown()
            && match self.mole {
                MolePhase::Running | MolePhase::Finished { .. } => true,
                MolePhase::Previewed { .. } => self.cleaner.is_some_and(|c| c.mole_log),
                _ => false,
            }
    }

    /// The armed button turns back.
    fn disarm_cleaner(&mut self) {
        if let Some(c) = &mut self.cleaner {
            c.armed_until = None;
        }
    }

    /// An own-mode clean ended (or could not start). The cleaner, if there
    /// is one, scans again on the worker even with the panel shut, and its
    /// result waits to be shown before the cleaner ends. Without one (Back
    /// during the clean) `App` has dropped the old sizes, so the stamp goes
    /// too and the next "Bersihkan" scans.
    fn clean_finished(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        self.clean_busy = false;
        if self.cleaner.is_some() {
            self.clean_result = Some(false);
            self.ask_own_scan(now, effects);
        } else {
            self.own_scan_at = None;
        }
    }

    /// Asks for a scan of the own mode's rows, stamped with the request's
    /// time.
    fn ask_own_scan(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        self.own_scan_at = Some(now);
        effects.push(Effect::OpenCleaner);
    }

    fn scan_stale(at: Option<Instant>, now: Instant) -> bool {
        at.is_none_or(|at| now.saturating_duration_since(at) > CLEAN_SCAN_STALE)
    }

    /// The own mode's rows are measured again when the last scan was asked
    /// for long ago (or never) and no clean runs; otherwise the app reuses
    /// the sizes it has.
    fn refresh_own_if_stale(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        if !self.clean_busy && Self::scan_stale(self.own_scan_at, now) {
            self.ask_own_scan(now, effects);
        }
    }

    /// The cleaner shows again: a new one looks (own scan, Mole detect), a
    /// kept one only when its sizes are older than `CLEAN_SCAN_STALE`. A
    /// detect, a preview or a clean that runs is left alone.
    fn refresh_if_stale(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        let Some(mode) = self.cleaner.map(|c| c.mode) else {
            return;
        };
        match mode {
            CleanMode::Own => self.refresh_own_if_stale(now, effects),
            CleanMode::Mole => {
                let stale = Self::scan_stale(self.mole_preview_at, now);
                match self.mole {
                    MolePhase::Unknown => self.enter_mole(false, now, effects),
                    MolePhase::Previewed { .. } if stale => self.start_preview(now, effects),
                    MolePhase::Missing if stale => self.enter_mole(false, now, effects),
                    _ => {}
                }
            }
        }
    }

    /// The cleaner's button: the first click arms it, a second one before
    /// `CLEAN_CONFIRM` runs out asks for the clean. Nothing while a clean
    /// (either mode's) runs or nothing is ticked.
    fn clean_go(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        if !self.own_shown() || self.clean_busy || self.mole == MolePhase::Running {
            return;
        }
        let Some(c) = &mut self.cleaner else {
            return;
        };
        let picked = c.picked();
        if picked.is_empty() {
            c.armed_until = None;
            return;
        }
        match c.armed_until.take() {
            Some(until) if now < until => {
                self.clean_busy = true;
                self.clean_result = None;
                effects.push(Effect::CleanDelete(picked));
            }
            _ => c.armed_until = Some(now + CLEAN_CONFIRM),
        }
    }

    /// "Jalankan Mole": only after a dry-run that finished well with the
    /// options ticked now, the first click arms it, a second one before
    /// `CLEAN_CONFIRM` runs out asks for the clean. After a run it starts a
    /// new preview ("Pratinjau lagi").
    fn mole_go(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        if !self.mole_shown() {
            return;
        }
        if matches!(self.mole, MolePhase::Finished { .. }) {
            self.start_preview(now, effects);
            return;
        }
        let ready = self.mole
            == MolePhase::Previewed {
                opts: self.mole_opts,
                ok: true,
            }
            && !self.clean_busy;
        let Some(c) = &mut self.cleaner else {
            return;
        };
        if !ready {
            c.armed_until = None;
            return;
        }
        match c.armed_until.take() {
            Some(until) if now < until => {
                c.mole_log = false;
                self.mole = MolePhase::Running;
                self.mole_log_scroll = 0;
                self.clean_result = None;
                self.clear_sticky(Sticky::Mole);
                effects.push(Effect::MoleClean(self.mole_opts));
            }
            _ => c.armed_until = Some(now + CLEAN_CONFIRM),
        }
    }

    /// A new dry-run with the options ticked now; the old preview goes.
    fn start_preview(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        self.mole = MolePhase::Scanning(self.mole_opts);
        self.mole_preview_at = Some(now);
        self.mole_log_scroll = 0;
        self.clean_result = None;
        if let Some(c) = &mut self.cleaner {
            c.armed_until = None;
            c.mole_log = false;
        }
        effects.push(Effect::MolePreview(self.mole_opts));
    }

    /// Mole mode came up: a clean that runs, or one that just ended when a
    /// notice asked for its log, shows as it is; otherwise Mole is looked
    /// for and, once found, previewed.
    fn enter_mole(&mut self, for_log: bool, now: Instant, effects: &mut Vec<Effect>) {
        match self.mole {
            MolePhase::Running => {}
            MolePhase::Finished { .. } if for_log => {}
            _ => {
                self.mole = MolePhase::Detecting;
                // A detect that finds nothing is not asked again before
                // `CLEAN_SCAN_STALE`, like a preview.
                self.mole_preview_at = Some(now);
                effects.push(Effect::MoleDetect);
            }
        }
    }

    /// Mole mode went (another mode, or the cleaner ended): a dry-run
    /// stops and every preview is forgotten. A clean goes on.
    fn leave_mole(&mut self, effects: &mut Vec<Effect>) {
        match self.mole {
            MolePhase::Scanning(_) => {
                effects.push(Effect::MoleStopPreview);
                self.mole = MolePhase::Unknown;
            }
            MolePhase::Detecting | MolePhase::Missing | MolePhase::Previewed { .. } => {
                self.mole = MolePhase::Unknown;
            }
            MolePhase::Unknown | MolePhase::Running | MolePhase::Finished { .. } => {}
        }
    }

    fn mole_found(&mut self, found: bool, now: Instant, effects: &mut Vec<Effect>) {
        if self.mole != MolePhase::Detecting {
            return;
        }
        if !found {
            self.mole = MolePhase::Missing;
        } else if self.cleaner.is_some_and(|c| c.mode == CleanMode::Mole) {
            self.start_preview(now, effects);
        } else {
            self.mole = MolePhase::Unknown;
        }
    }

    /// The segment: the other mode, remembered. Not while a clean runs.
    fn switch_mode(&mut self, mode: CleanMode, now: Instant, effects: &mut Vec<Effect>) {
        if !self.cleaner_shown() || self.clean_busy || self.mole == MolePhase::Running {
            return;
        }
        let Some(c) = &mut self.cleaner else {
            return;
        };
        if c.mode == mode {
            return;
        }
        c.mode = mode;
        c.armed_until = None;
        c.mole_log = false;
        self.clean_mode = mode;
        effects.push(Effect::SaveCleanMode(mode));
        match mode {
            CleanMode::Mole => self.enter_mole(false, now, effects),
            CleanMode::Own => self.refresh_own_if_stale(now, effects),
        }
    }

    /// A Mole notice was clicked: the panel shows the cleaner on Mole's
    /// log the next time it opens on the System page (now, from the strip).
    fn open_mole_log(&mut self) {
        self.page = Page::System;
        self.mole_pending = true;
    }

    fn open_mole_cleaner(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        match &mut self.cleaner {
            Some(c) if c.mode == CleanMode::Mole => return,
            Some(c) => {
                c.mode = CleanMode::Mole;
                c.armed_until = None;
            }
            None => self.cleaner = Some(CleanerUi::new(CleanMode::Mole)),
        }
        self.enter_mole(true, now, effects);
        // A finished clean's log opened by its notice is a result shown:
        // the cleaner ends once it is seen, as after any clean.
        if matches!(self.mole, MolePhase::Finished { .. }) && self.clean_result.is_none() {
            self.clean_result = Some(false);
        }
    }

    fn panel_open(&self) -> bool {
        self.panel_held() || (self.collapsed == Collapse::No && self.lingering)
    }

    /// The panel is open for something other than the linger. Never during
    /// the countdown before a screen recording: it shows in the panel's
    /// place, so nothing may be open, or opened, under it.
    fn panel_held(&self) -> bool {
        let pointer = self.hover
            && !self.hover_blocked
            && self.rec_mute_hot.is_none()
            && self.open_mode != OpenMode::Click;
        self.collapsed == Collapse::No
            && self.screen_countdown.is_none()
            && (pointer
                || self.latched
                || self.editor_open
                || self.menu_open
                || self.cli_focused
                || self.clip_focused
                || self.notif_focused
                || self.hotkey_held.is_some()
                || self.shelf_held
                || self.arrange_pick
                || self.search_open)
    }

    /// What, in `event`, may keep the open panel a while longer.
    fn linger_trigger(&self, event: &Event, now: Instant) -> LingerTrigger {
        match event {
            // An editor closed, saved, deleted or cancelled: the panel it
            // held would snap shut with the pointer away.
            Event::EditorOpen(false) => LingerTrigger::Always,
            // The same for a dropdown: the pointer is on it, off the island.
            Event::MenuOpen(false) => LingerTrigger::Always,
            // A click on the panel's content. A media button the hover guard
            // drops did nothing.
            Event::Click(Hit::PanelPage(_)) => LingerTrigger::PageTurn,
            // The reminder's Done chip is the closed notch's: no panel behind it.
            Event::Click(Hit::ReminderDone) => LingerTrigger::No,
            // A sticky reminder's chips are the closed notch's too.
            Event::Click(Hit::StickySnooze | Hit::StickyOpen) => LingerTrigger::No,
            // The ✕ closes a notice on the closed notch: no panel behind it.
            Event::Click(Hit::NoticeClose) => LingerTrigger::No,
            // So does a level group's mute on the REC view, and the chips of
            // the saved recording's notice.
            Event::Click(
                Hit::RecMuteCompact(_) | Hit::RecTranscribeChip | Hit::RecTranscriptSetup,
            ) => LingerTrigger::No,
            Event::Click(hit) if !(is_media_hit(hit) && self.media_guarded(now)) => {
                LingerTrigger::Panel
            }
            // A page turned by the wheel (a notch that did not turn one
            // arms nothing).
            Event::Wheel(_) | Event::PageFlick { .. } => LingerTrigger::PageTurn,
            Event::CliFocus(false) | Event::ClipFocus(false) | Event::NotifFocus(false) => {
                LingerTrigger::StillOpen
            }
            _ => LingerTrigger::No,
        }
    }

    /// Ends the linger (a tile's collapse, a click outside, a fullscreen app,
    /// a mode change, the panel closing).
    fn end_linger(&mut self) {
        self.linger_until = None;
        self.lingering = false;
    }

    /// The panel gets out of the way (a shortcut, a copy with Enter): shut
    /// whatever holds it until the pointer leaves and comes back. Without
    /// hover the pointer is already away: its next visit reopens it.
    fn collapse(&mut self) {
        self.latched = false;
        self.end_linger();
        self.collapsed = if self.hover {
            Collapse::Shut
        } else {
            Collapse::Left
        };
        self.hotkey_held = None;
        self.shelf_held = false;
    }

    /// The Clipboard hotkey: the Clipboard page opens (a new visit, whatever
    /// closed the panel before), or, when it shows already, the panel closes.
    fn clip_hotkey(&mut self) {
        self.page_hotkey(Page::Clipboard);
    }

    /// The Devices hotkey: the same for the Devices page.
    fn devices_hotkey(&mut self) {
        self.page_hotkey(Page::Devices);
    }

    /// A page's hotkey: it opens `page` as a new visit held open until the
    /// pointer comes, or, when `page` shows already, closes the panel.
    fn page_hotkey(&mut self, page: Page) {
        if self.fullscreen {
            return;
        }
        if self.view() == View::Panel(page) {
            if self.hover
                || self.editor_open
                || self.cli_focused
                || self.clip_focused
                || self.notif_focused
                || self.lingering
            {
                self.collapse();
            }
            self.hotkey_held = None;
            return;
        }
        self.page = page;
        self.collapsed = Collapse::No;
        // Under the pointer already: hover holds it, as for any visit.
        self.hotkey_held = (!self.hover).then_some(page);
    }

    /// The quick search's hotkey: it opens over whatever page shows (a new
    /// visit, whatever closed the panel before) and asks for the keyboard;
    /// pressed again, it closes. The CLI input or the Clipboard search field
    /// may have the keyboard: it passes straight to the search's field, so
    /// theirs is let go without handing it back to the window before (that
    /// would pull it from the search at once), and that window stays the one
    /// the search returns to.
    fn search_hotkey(&mut self, effects: &mut Vec<Effect>) {
        if self.fullscreen {
            return;
        }
        if self.search_open {
            self.search_open = false;
            self.collapse();
            return;
        }
        self.cli_focused = false;
        self.clip_focused = false;
        self.notif_focused = false;
        if self.page != Page::Search {
            self.search_prev = self.page;
        }
        self.page = Page::Search;
        self.collapsed = Collapse::No;
        self.search_open = true;
        effects.push(Effect::FocusSearch);
    }

    /// What a hover would land on is a notice with a button: the panel stays
    /// shut for this visit.
    fn notice_blocks_hover(&self) -> bool {
        if self.fullscreen {
            return false;
        }
        // Peeking at the full toast: hover never opens the panel under it.
        if self.toast_peeking() {
            return true;
        }
        match &self.current {
            Some((n, _)) if self.notice_covers() => notice_has_action(n),
            // A toast tucked in a strip or slot is not in the way, so the
            // newest sticky one is what a hover would land on.
            // The newest sticky one is what shows: only a reminder (Selesai)
            // and the update offer (Update, Nanti) have buttons, and they
            // keep hover off for the first visit after they appeared; later
            // visits open the panel with it in the strip (as in v3.1).
            _ => self
                .sticky
                .last()
                .is_some_and(|n| sticky_has_buttons(n) && self.reminder_seen.as_ref() != Some(n)),
        }
    }

    /// The panel stays open until a click outside the island: `App` watches
    /// the mouse buttons only then, and sends `Event::Dismiss`. Not while a
    /// dropdown of the panel is open: a press on it is not outside, and one
    /// anywhere else only closes the dropdown, as with a native menu.
    pub fn outside_click_wanted(&self) -> bool {
        (self.latched || self.lingering) && self.panel_open() && !self.fullscreen && !self.menu_open
    }

    /// "Mode buka": a click on the compact island opens the panel and keeps it.
    fn open_by_click(&mut self, now: Instant) {
        self.latched = true;
        self.collapsed = Collapse::No;
        self.hover_opened = Some(now);
    }

    /// A drop is holding the panel and its own visit is not over: a leave
    /// that sends no `Hover(false)` (the dwell never fired) must say so with
    /// `ShelfDropLeft`.
    pub fn shelf_drop_here(&self) -> bool {
        self.shelf_drop == DropVisit::Here
    }

    /// The Clipboard search field has the keyboard.
    pub fn clip_focused(&self) -> bool {
        self.clip_focused
    }

    /// The Notifikasi page's hidden input has the keyboard.
    pub fn notif_focused(&self) -> bool {
        self.notif_focused
    }

    /// "Hapus semua" waits for its second click.
    pub fn notif_armed(&self) -> bool {
        self.notif_armed.is_some()
    }

    /// The Clipboard page's "Hapus semua" waits for its second click.
    pub fn clip_armed(&self) -> bool {
        self.clip_armed.is_some()
    }

    /// The quick search is open.
    pub fn search_open(&self) -> bool {
        self.search_open
    }

    /// A page's hotkey (the Clipboard's or the Devices') holds the panel
    /// open.
    pub fn hotkey_held(&self) -> bool {
        self.hotkey_held.is_some()
    }

    /// The Clipboard hotkey holds the panel open.
    #[cfg(test)]
    pub fn clip_held(&self) -> bool {
        self.hotkey_held == Some(Page::Clipboard)
    }

    /// The Devices hotkey holds the panel open.
    #[cfg(test)]
    pub fn devices_held(&self) -> bool {
        self.hotkey_held == Some(Page::Devices)
    }

    /// How long ago hover opened the panel; `None` when it is closed or held
    /// open by something else (an editor, the CLI input).
    pub fn hover_open_age(&self, now: Instant) -> Option<Duration> {
        self.hover_opened
            .map(|at| now.saturating_duration_since(at))
    }

    /// The panel opened by hover less than `MEDIA_HOVER_GUARD` ago: its media
    /// buttons do nothing yet.
    pub fn media_guarded(&self, now: Instant) -> bool {
        self.hover_open_age(now)
            .is_some_and(|age| age < MEDIA_HOVER_GUARD)
    }

    fn click(&mut self, hit: Hit, now: Instant, effects: &mut Vec<Effect>) {
        if is_media_hit(&hit) && self.media_guarded(now) {
            return;
        }
        // Any click but the button's own disarms it.
        if !matches!(hit, Hit::CleanGo | Hit::MoleGo)
            && let Some(c) = &mut self.cleaner
        {
            c.armed_until = None;
        }
        // Any click but its own disarms "Hapus semua".
        if !matches!(hit, Hit::NotifClear) {
            self.notif_armed = None;
        }
        if !matches!(hit, Hit::ClipClear) {
            self.clip_armed = None;
        }
        // And "Buang" of a screen recording.
        if !matches!(hit, Hit::ScreenDiscard) {
            self.screen_discard_armed = false;
        }
        match hit {
            // A click on a sticky note reminder's body is its "Buka", in every
            // mode (Click mode too, before and after its notice time): it
            // opens nothing of the island's. Ahead of the Click-mode arm,
            // which would open the panel instead.
            Hit::Body if matches!(self.view(), View::Notice(n) if is_sticky_reminder(&n)) => {
                effects.extend(self.dismiss_visible_notice(now));
            }
            // Click mode: the compact island opens the panel (a ready
            // pomodoro starts from inside it).
            // A sticky notice (Claude waiting, a due reminder) is what the
            // closed island shows: the click opens the panel, whose strip
            // keeps the notice and its own click. The reminder's Done chip is
            // its own hit (`Hit::ReminderDone`), not the body.
            Hit::Body
                if self.open_mode == OpenMode::Click
                    && (matches!(
                        self.view(),
                        View::Idle
                            | View::MediaCompact
                            | View::MediaLyric
                            | View::PomodoroCompact
                            | View::RecordCompact
                            | View::CaptionCompact
                    ) || (!self.notice_covers()
                        && matches!(self.view(), View::Notice(_)))) =>
            {
                // The REC view and the caption line lead to the Rekam page.
                if matches!(self.view(), View::RecordCompact | View::CaptionCompact) {
                    self.page = Page::Record;
                }
                self.open_by_click(now)
            }
            // The due reminder's "Selesai" chip on the closed notch: done at
            // once, in every mode. It opens nothing and latches nothing.
            Hit::ReminderDone => {
                if matches!(self.view(), View::Notice(n) if matches!(n.kind, NoticeKind::Reminder { .. }))
                {
                    effects.extend(self.dismiss_visible_notice(now));
                }
            }
            Hit::Body => match self.view() {
                View::Notice(n) => {
                    // These notices lead to the panel: it opens under the
                    // pointer after the click, and in the modes that keep it
                    // open, it stays (the pointer alone would not hold it).
                    // The copy preview only when the Clipboard page is on in
                    // "Halaman panel"; off, the click just dismisses it.
                    let opens_panel = matches!(
                        n.kind,
                        NoticeKind::SystemLow | NoticeKind::MoleDone | NoticeKind::MoleFailed
                    ) || (is_clip_preview(&n)
                        && self.pages.is_on(Page::Clipboard));
                    effects.extend(self.dismiss_visible_notice(now));
                    // A plugged-in drive's "Buka": Explorer on its first
                    // drive, and the panel stays out of the way like after a
                    // tile.
                    if let NoticeKind::DevicePlugged { letter } = n.kind
                        && letter.is_ascii_alphabetic()
                    {
                        self.collapse();
                        effects.push(Effect::OpenDrive(letter));
                    }
                    // A failed update's chip: the releases page. (The offer is
                    // not here: a click on its body installs nothing and
                    // dismisses nothing, its chips are `Hit::UpdateNow` and
                    // `Hit::UpdateLater`.)
                    if n.kind == NoticeKind::UpdateFailed {
                        effects.push(Effect::OpenReleases);
                    }
                    if opens_panel {
                        self.hover_blocked = false;
                        if self.open_mode != OpenMode::Hover && !self.fullscreen {
                            self.open_by_click(now);
                        }
                    }
                }
                View::PomodoroCompact if self.pomodoro.status() == PomoStatus::Ready => {
                    self.pomodoro.start_pause(now)
                }
                // Not in Click mode (the arm above): the next visit opens on
                // the Rekam page.
                View::RecordCompact | View::CaptionCompact => self.page = Page::Record,
                _ => {}
            },
            Hit::Prev => effects.push(Effect::Media(MediaCommand::Prev)),
            // What the island shows decides: playing pauses, paused plays.
            Hit::PlayPause => {
                if let Some(media) = &self.media {
                    let cmd = if media.playing {
                        MediaCommand::Pause
                    } else {
                        MediaCommand::Play
                    };
                    effects.push(Effect::Media(cmd));
                }
            }
            Hit::Next => effects.push(Effect::Media(MediaCommand::Next)),
            Hit::PomoStartPause => self.pomodoro.start_pause(now),
            Hit::PomoReset => self.pomodoro.reset(),
            Hit::PomoSkip => {
                let done = self.pomodoro.skip(now);
                self.phase_done(done, effects);
            }
            Hit::PomoAdjust(field, dir) => {
                if self.pomodoro.adjust(field, dir) {
                    effects.push(Effect::SavePomodoro(self.pomodoro.settings()));
                }
            }
            Hit::CalPrev => self.move_anchor(false),
            Hit::CalNext => self.move_anchor(true),
            Hit::CalViewSel(view) => {
                self.cal_view = view;
                self.cal_anchor = self.cal_selected;
            }
            Hit::CalDate(date) => {
                self.cal_selected = date;
                if self.cal_view == CalView::Day {
                    self.cal_anchor = date;
                }
            }
            // In the day view on that date it pages through the day's events
            // (the layout wraps the count); elsewhere it opens that day.
            Hit::CalMore(date)
                if self.cal_view == CalView::Day
                    && self.cal_anchor == date
                    && self.cal_selected == date =>
            {
                self.day_page += 1
            }
            Hit::CalMore(date) => {
                self.cal_view = CalView::Day;
                self.cal_anchor = date;
                self.cal_selected = date;
            }
            Hit::CalAdd => effects.push(Effect::OpenEventEditor {
                event_id: None,
                date: self.cal_selected,
            }),
            Hit::CalEvent(id) => effects.push(Effect::OpenEventEditor {
                event_id: Some(id),
                date: self.cal_selected,
            }),
            Hit::CalConnect => effects.push(Effect::ConnectGoogle),
            Hit::NoteNew => effects.push(Effect::OpenNoteEditor(None)),
            Hit::NoteOpen(id) => effects.push(Effect::OpenNoteEditor(Some(id))),
            Hit::NoteSticky(id) => effects.push(Effect::ToggleNoteSticky(id)),
            Hit::NotesView(view) => {
                if self.notes_view != view {
                    self.notes_view = view;
                    effects.push(Effect::SaveNotesView(view));
                }
            }
            Hit::NotesMore => self.notes_page += 1,
            Hit::ReminderNew => effects.push(Effect::OpenReminderEditor(None)),
            Hit::ReminderOpen(id) => effects.push(Effect::OpenReminderEditor(Some(id))),
            Hit::RemindersMore => self.reminders_page += 1,
            Hit::LyricsToggle => {
                self.lyrics_on = !self.lyrics_on;
                effects.push(Effect::SaveLyrics(self.lyrics_on));
            }
            Hit::LyricsCard => effects.push(Effect::ToggleLyricsCard),
            // The slider is set by the press itself (`Event::MixerLevel`); the
            // click that ends it has nothing left to do.
            Hit::MixerSlider(_) => {}
            Hit::MixerMute(i) => {
                if self.view() == View::Panel(Page::Mixer) {
                    effects.push(Effect::MixerMute(i));
                }
            }
            // A card opens its file, with the panel out of the way; the
            // others change the shelf where it is.
            Hit::ShelfCard(i) => {
                if self.view() == View::Panel(Page::Shelf) {
                    self.collapse_for(Effect::ShelfOpen(i), effects);
                }
            }
            Hit::ShelfRemove(i) => {
                if self.view() == View::Panel(Page::Shelf) {
                    effects.push(Effect::ShelfRemove(i));
                }
            }
            Hit::ShelfClear => {
                if self.view() == View::Panel(Page::Shelf) {
                    effects.push(Effect::ShelfClear);
                }
            }
            // The image preview is `App`'s: its back button and the image
            // only ask it to close, on the shelf, with the panel staying.
            Hit::ShelfPreviewBack | Hit::ShelfPreviewImage => {
                if self.view() == View::Panel(Page::Shelf) {
                    effects.push(Effect::ShelfPreviewClose);
                }
            }
            // The phone link's controls count only while their view shows
            // (the "HP" pill on the shelf itself, without a stage).
            Hit::ShelfPhone => {
                if self.view() == View::Panel(Page::Shelf) && self.phone.is_none() {
                    effects.push(Effect::PhoneStart);
                }
            }
            Hit::PhoneBack => {
                if self.phone_shown().is_some() {
                    self.phone = None;
                    effects.push(Effect::PhoneBack);
                }
            }
            Hit::PhoneNewQr => {
                if self.phone_shown() == Some(PhoneStage::Qr) {
                    effects.push(Effect::PhoneNewQr);
                }
            }
            Hit::PhoneNet(net) => {
                if self.phone_shown() == Some(PhoneStage::Qr) {
                    effects.push(Effect::PhoneNet(net));
                }
            }
            Hit::PhoneCopyLink => {
                if self.phone_shown() == Some(PhoneStage::Qr) {
                    effects.push(Effect::PhoneCopyLink);
                }
            }
            Hit::PhoneShowQr => {
                if self.phone_shown() == Some(PhoneStage::Receiving) {
                    self.phone = Some(PhoneStage::Qr);
                }
            }
            Hit::PhoneCancel => {
                if self.phone_shown() == Some(PhoneStage::Receiving) {
                    effects.push(Effect::PhoneCancel);
                }
            }
            Hit::PhoneDone => {
                if self.phone_shown() == Some(PhoneStage::Receiving) {
                    self.phone = None;
                    effects.push(Effect::PhoneStop);
                }
            }
            // The Devices page's buttons count only while it shows. A device
            // that is opened gets the panel out of the way first.
            Hit::DeviceEject(i) | Hit::DeviceRetry(i) => {
                if self.view() == View::Panel(Page::Devices) {
                    effects.push(Effect::DeviceEject(i));
                }
            }
            Hit::DeviceDetail(i) => {
                if self.view() == View::Panel(Page::Devices) {
                    effects.push(Effect::DeviceDetail(i));
                }
            }
            // The Rekam page's buttons count only while it shows. The source
            // choice is locked while a recording runs, pause needs one. The
            // big button, the folder link and the file link act on the tab's
            // kind of recording.
            Hit::RecToggle => {
                if self.view() == View::Panel(Page::Record) {
                    match (self.rec_tab, &self.rec) {
                        (RecKind::Audio, _) => effects.push(Effect::RecToggle),
                        // A stop: the page stays to show what was saved.
                        (RecKind::Screen, Some(_)) => effects.push(Effect::ScreenToggle),
                        // A start: the picker needs the panel out of the way.
                        (RecKind::Screen, None) => self.collapse_for(Effect::ScreenToggle, effects),
                    }
                }
            }
            // The "Audio" / "Layar" switch, locked while a recording runs
            // (the page shows that one).
            Hit::RecTab(kind) => {
                if self.view() == View::Panel(Page::Record) && self.rec.is_none() {
                    self.rec_tab = kind;
                }
            }
            // "Buang" beside a running screen recording: the first click
            // asks ("Yakin buang?"), a second one discards.
            Hit::ScreenDiscard => {
                let shown = self.view() == View::Panel(Page::Record)
                    && self.rec.as_ref().is_some_and(|r| r.kind == RecKind::Screen);
                if shown && std::mem::take(&mut self.screen_discard_armed) {
                    effects.push(Effect::ScreenDiscard);
                } else {
                    self.screen_discard_armed = shown;
                }
            }
            // "Simpan" on the armed confirm: the click already disarmed
            // "Buang" above, nothing else happens.
            Hit::ScreenDiscardKeep => {}
            // "Kualitas" of the idle Layar tab opens its menu.
            Hit::RecQuality => {
                if self.view() == View::Panel(Page::Record)
                    && self.rec.is_none()
                    && self.rec_tab == RecKind::Screen
                {
                    effects.push(Effect::RecQualityMenu);
                }
            }
            Hit::RecPause => {
                if self.view() == View::Panel(Page::Record) && self.rec.is_some() {
                    effects.push(Effect::RecPause);
                }
            }
            Hit::RecMute(source) => {
                if self.view() == View::Panel(Page::Record) && self.rec.is_some() {
                    effects.push(Effect::RecMute(source));
                }
            }
            // A level group of the REC view on the closed notch: the mute
            // toggles in every mode and nothing opens.
            Hit::RecMuteCompact(source) => {
                if self.rec_mute_groups_shown() {
                    effects.push(Effect::RecMute(source));
                }
            }
            Hit::RecDevice(source) => {
                if self.view() == View::Panel(Page::Record) {
                    effects.push(Effect::RecDevice(source));
                }
            }
            Hit::RecSources(sources) => {
                if self.view() == View::Panel(Page::Record) && self.rec.is_none() {
                    effects.push(Effect::RecSources(sources));
                }
            }
            Hit::RecOpen(i) => {
                if self.view() == View::Panel(Page::Record)
                    && let Some(entry) = self.rec_list().get(i)
                {
                    let path = entry.path.clone();
                    self.collapse_for(Effect::RecReveal(path), effects);
                }
            }
            // The panel stays: the switch shows the change.
            Hit::RecCaptions => {
                if self.view() == View::Panel(Page::Record) {
                    effects.push(Effect::CaptionToggle);
                }
            }
            Hit::RecFolder => {
                if self.view() == View::Panel(Page::Record) {
                    let open = match self.rec_tab {
                        RecKind::Audio => Effect::RecOpenFolder,
                        RecKind::Screen => Effect::VideoOpenFolder,
                    };
                    self.collapse_for(open, effects);
                }
            }
            // The chips of "Rekaman tersimpan", on the closed notch: the
            // notice goes without showing the file, and the chip's work
            // starts. Each counts only on the offer it belongs to.
            Hit::RecTranscribeChip | Hit::RecTranscriptSetup => {
                let chip_offer = if hit == Hit::RecTranscribeChip {
                    TranscriptOffer::Transcribe
                } else {
                    TranscriptOffer::Setup
                };
                if let View::Notice(n) = self.view()
                    && let NoticeKind::RecSaved { path, offer, .. } = n.kind
                    && offer == chip_offer
                {
                    // The reveal the body would ask for is not wanted here.
                    let _ = self.dismiss_visible_notice(now);
                    effects.push(match offer {
                        TranscriptOffer::Transcribe => Effect::TranscribeQueue(path),
                        _ => Effect::OpenTranscriptSettings,
                    });
                }
            }
            // A row's transcript pill on the Rekam page: by its mark, "belum
            // nyala" explains, none yet queues one (the panel stays, the row
            // turns "Antre"), any other opens the transcript window.
            Hit::RecTranscript(i) => {
                if self.view() == View::Panel(Page::Record)
                    && let Some(entry) = self.rec_list().get(i)
                {
                    let path = entry.path.clone();
                    match entry.transcript {
                        RowTranscript::Off => effects.push(Effect::TranscriptOff),
                        RowTranscript::None => effects.push(Effect::TranscribeQueue(path)),
                        _ => self.collapse_for(Effect::OpenTranscript(path), effects),
                    }
                }
            }
            Hit::RecPickFile => {
                if self.view() == View::Panel(Page::Record) {
                    self.collapse_for(Effect::RecPickFile(self.rec_tab), effects);
                }
            }
            Hit::DevicesEjectAll => {
                if self.view() == View::Panel(Page::Devices) {
                    effects.push(Effect::DevicesEjectAll);
                }
            }
            Hit::DeviceOpen(i) => {
                if self.view() == View::Panel(Page::Devices) {
                    self.collapse_for(Effect::DeviceOpen(i), effects);
                }
            }
            // Susun's controls count only while its page shows.
            Hit::ArrangeMonitor(i) => {
                if self.view() == View::Panel(Page::Arrange) {
                    effects.push(Effect::ArrangeMonitor(i));
                }
            }
            Hit::ArrangeCard(i) => {
                if self.view() == View::Panel(Page::Arrange) {
                    effects.push(Effect::ArrangeCard(i));
                }
            }
            Hit::ArrangePlay(i) => {
                if self.view() == View::Panel(Page::Arrange) {
                    effects.push(Effect::ArrangePlay(i));
                }
            }
            Hit::ArrangeWindow(i) => {
                if self.view() == View::Panel(Page::Arrange) {
                    effects.push(Effect::ArrangeWindow(i));
                }
            }
            Hit::ArrangeSkip => {
                if self.view() == View::Panel(Page::Arrange) {
                    effects.push(Effect::ArrangeSkip);
                }
            }
            // The Arranged notice's buttons: "Batalkan" closes the notice
            // (App runs the undo); "Simpan…" keeps it for the name field.
            Hit::ArrangeUndo => {
                if matches!(self.view(), View::Notice(n) if matches!(n.kind, NoticeKind::Arranged { .. }))
                {
                    effects.push(Effect::ArrangeUndo);
                    effects.extend(self.dismiss_visible_notice(now));
                }
            }
            Hit::ArrangeSave => {
                if matches!(self.view(), View::Notice(n) if matches!(n.kind, NoticeKind::Arranged { save: ArrangeSave::Offer }))
                {
                    effects.push(Effect::ArrangeSave);
                }
            }
            // The update offer's chips, on the notice or in the strip: "Update"
            // installs (the offer goes, `App` runs the install), "Nanti" only
            // clears it.
            Hit::UpdateNow => {
                if self.update_offer_shown() {
                    self.clear_sticky(Sticky::Update);
                    effects.push(Effect::InstallUpdate);
                }
            }
            Hit::UpdateLater => {
                if self.update_offer_shown() {
                    self.clear_sticky(Sticky::Update);
                }
            }
            // A sticky note reminder's chips, on the notice or in the strip.
            Hit::StickySnooze | Hit::StickyOpen => {
                if let Some(id) = self.sticky_reminder_shown() {
                    self.clear_sticky(Sticky::Note(&id));
                    effects.push(if hit == Hit::StickySnooze {
                        Effect::StickySnooze(id)
                    } else {
                        Effect::StickyOpen(id)
                    });
                }
            }
            // The strip shows the newest sticky notice; clicking it dismisses
            // that one (never the update offer: only its chips act).
            Hit::Strip => {
                if matches!(self.view(), View::Panel(_)) {
                    if self.toast_form() == Some(ToastForm::Strip) {
                        // The toast's strip: the notice's own click, the
                        // panel stays open.
                        effects.extend(self.dismiss_visible_notice(now));
                    } else {
                        effects.extend(self.dismiss_newest_sticky());
                    }
                }
            }
            // The small logo of a busy toast, or the full toast it peeks as.
            Hit::ToastSlot => {
                if self.toast_slot().is_some() || self.toast_peeking() {
                    effects.extend(self.dismiss_visible_notice(now));
                }
            }
            // The ✕ of a timed full notice: it goes, and nothing opens, starts
            // or lights the unread dot (not `dismiss_visible_notice`, not
            // `toast_left`). The queue's next notice shows at the end of
            // `apply`. A visit that began on the notice must not turn into
            // the panel under the pointer.
            Hit::NoticeClose => {
                if self.notice_close_shown() {
                    self.current = None;
                    self.toast_pointer = false;
                    self.toast_full = false;
                    self.toast_seen = false;
                    if self.hover && self.visit_on_notice {
                        self.hover_blocked = true;
                    }
                }
            }
            // The island's own quick search, the way its hotkey opens it.
            Hit::Shortcut(Shortcut::Search) => {
                if matches!(self.view(), View::Panel(_)) {
                    self.search_hotkey(effects);
                }
            }
            // The island's own history, not Win+V: its page opens.
            Hit::Shortcut(Shortcut::Clipboard) => {
                if matches!(self.view(), View::Panel(_)) {
                    self.page = Page::Clipboard;
                }
            }
            // A dock icon (the hovered page dots) turns to that page.
            Hit::PanelPage(page) => self.go_to_page(page),
            // A page tile jumps there, like the Clipboard tile: no collapse,
            // and a page that is switched off opens too (it holds for this
            // visit only, `leave_hidden_page` moves off it on close).
            Hit::Shortcut(Shortcut::Go(page)) => {
                if matches!(self.view(), View::Panel(_)) {
                    self.page = page;
                }
            }
            // The panel gets out of the way first: the screenshot or picker
            // is for the window underneath. `App` waits for that.
            Hit::Shortcut(s) => self.collapse_for(Effect::RunShortcut(s), effects),
            // The back button: back to the page the search came over, with
            // the panel latched open (Esc closes the panel instead).
            Hit::SearchBack => self.search_back(now, effects),
            // Runs it and closes the search (Enter is this click too).
            Hit::SearchResult(i) => {
                if self.search_open {
                    self.search_open = false;
                    self.collapse();
                    effects.push(Effect::SearchRun(i));
                }
            }
            Hit::CustomTile(i) => {
                if let Some(Tile::Custom(c)) = self.tiles.visible().get(i) {
                    self.collapse_for(Effect::RunCustom(c.clone()), effects);
                }
            }
            // A process row opens Task Manager the way its tile does; a
            // drive opens Explorer there. Both get the panel out of the way.
            Hit::SystemProcess => {
                self.collapse_for(Effect::RunShortcut(Shortcut::TaskManager), effects)
            }
            Hit::SystemDrive(letter) => self.collapse_for(Effect::OpenDrive(letter), effects),
            Hit::SystemClean => {
                if self.view() == View::Panel(Page::System) && self.cleaner.is_none() {
                    // A Mole clean that runs is what the cleaner shows.
                    let mode = if self.mole == MolePhase::Running {
                        CleanMode::Mole
                    } else {
                        self.clean_mode
                    };
                    // An old result is not what a new cleaner shows.
                    if mode == CleanMode::Mole && matches!(self.mole, MolePhase::Finished { .. })
                    {
                        self.mole = MolePhase::Unknown;
                    }
                    // The scan or the detect is asked for by `apply`, where
                    // the cleaner starts to show.
                    self.cleaner = Some(CleanerUi::new(mode));
                }
            }
            Hit::CleanMode(mode) => self.switch_mode(mode, now, effects),
            Hit::MoleOpt(opt) => {
                // Not on the install card, not while a clean runs.
                if self.mole_shown()
                    && !matches!(self.mole, MolePhase::Running | MolePhase::Missing)
                {
                    self.mole_opts = self.mole_opts.toggled(opt);
                    if matches!(
                        self.mole,
                        MolePhase::Scanning(_)
                            | MolePhase::Previewed { .. }
                            | MolePhase::Finished { .. }
                    ) {
                        self.start_preview(now, effects);
                    }
                }
            }
            Hit::MoleGo => self.mole_go(now, effects),
            Hit::MoleProtect => {
                if self.mole_shown()
                    && matches!(
                        self.mole,
                        MolePhase::Scanning(_)
                            | MolePhase::Previewed { .. }
                            | MolePhase::Finished { .. }
                    )
                {
                    effects.push(Effect::MoleWhitelist);
                }
            }
            Hit::MoleInstall => {
                // The panel gets out of the way of the browser.
                if self.mole_shown() && self.mole == MolePhase::Missing {
                    self.collapse_for(Effect::OpenMoleInstall, effects);
                }
            }
            Hit::MoleShowLog => {
                if self.mole_shown()
                    && matches!(self.mole, MolePhase::Previewed { .. })
                    && let Some(c) = &mut self.cleaner
                {
                    c.mole_log = !c.mole_log;
                    self.mole_log_scroll = 0;
                }
            }
            Hit::CleanBack => {
                if self.cleaner_shown() {
                    self.cleaner = None;
                }
            }
            Hit::CleanToggle(cat) => {
                if self.own_shown()
                    && !self.clean_busy
                    && let Some(c) = &mut self.cleaner
                {
                    c.checked[cat.index()] = !c.checked[cat.index()];
                }
            }
            Hit::CleanGo => self.clean_go(now, effects),
            // The Notifikasi page's controls count only while it shows.
            Hit::NotifRow(_)
            | Hit::NotifOpen(_)
            | Hit::NotifMute(_)
            | Hit::NotifRemove(_)
            | Hit::NotifPause
            | Hit::NotifClear
            | Hit::NotifFocus
            | Hit::NotifSettings
                if self.view() != View::Panel(Page::Notifications) => {}
            // A row and its "Buka" both open the app and mark it read.
            Hit::NotifRow(id) | Hit::NotifOpen(id) => {
                effects.push(Effect::Notif(NotifAction::Open(id)))
            }
            Hit::NotifMute(id) => effects.push(Effect::Notif(NotifAction::Mute(id))),
            Hit::NotifRemove(id) => effects.push(Effect::Notif(NotifAction::Remove(id))),
            Hit::NotifPause => effects.push(Effect::Notif(NotifAction::TogglePause)),
            Hit::NotifSettings => effects.push(Effect::Notif(NotifAction::OpenSettings)),
            // The panel header's Settings button (every page): the panel gets
            // out of the way, which also ends the linger.
            Hit::OpenSettings => self.collapse_for(Effect::OpenSettings, effects),
            // The first click arms; a second within `CLEAN_CONFIRM` clears.
            Hit::NotifClear => match self.notif_armed.take() {
                Some(until) if now < until => {
                    effects.push(Effect::Notif(NotifAction::ClearAll));
                }
                _ => self.notif_armed = Some(now + CLEAN_CONFIRM),
            },
            // The list's background or the title: the page takes the
            // keyboard (the island activates, as for the CLI input).
            Hit::NotifFocus => effects.push(Effect::FocusNotifInput),
            Hit::ClipSearch
            | Hit::ClipCard(_)
            | Hit::ClipPin(_)
            | Hit::ClipPlain(_)
            | Hit::ClipDelete(_)
            | Hit::ClipClear
            | Hit::ClipPreviewBack
            | Hit::ClipPreviewImage
                if self.view() != View::Panel(Page::Clipboard) => {}
            // The first click arms; a second within `CLEAN_CONFIRM` clears.
            Hit::ClipClear => match self.clip_armed.take() {
                Some(until) if now < until => {
                    effects.push(Effect::Clip(ClipAction::ClearUnpinned));
                }
                _ => self.clip_armed = Some(now + CLEAN_CONFIRM),
            },
            Hit::ClipPreviewBack => self.clip_preview = None,
            Hit::ClipPreviewImage => {
                if self.clip_preview.is_some() {
                    effects.push(Effect::Clip(ClipAction::PreviewZoom));
                }
            }
            Hit::ClipSearch => effects.push(Effect::FocusClipSearch),
            Hit::ClipCard(id) => effects.push(Effect::Clip(ClipAction::Copy(id))),
            Hit::ClipPin(id) => effects.push(Effect::Clip(ClipAction::TogglePin(id))),
            Hit::ClipPlain(id) => effects.push(Effect::Clip(ClipAction::CopyPlain(id))),
            Hit::ClipDelete(id) => effects.push(Effect::Clip(ClipAction::Delete(id))),
            Hit::ShotCopy(id) => self.shot_button(id, ShotAction::Copy(id), effects),
            Hit::ShotKeep(id) => self.shot_button(id, ShotAction::Keep(id), effects),
            Hit::ShotDelete(id) => self.shot_button(id, ShotAction::Delete(id), effects),
            // The preview stays; opening the file counts as a visit.
            Hit::ShotOpen(id) => {
                if self.shown_shot() == Some(id) {
                    self.shot_touched = true;
                    effects.push(Effect::Shot(ShotAction::Open(id)));
                }
            }
            Hit::CliInput
            | Hit::CliStop
            | Hit::CliExpand
            | Hit::CliFolder
            | Hit::CliFolderPick { .. }
            | Hit::CliFolderStar { .. }
            | Hit::CliMenuDismiss
                if self.view() != View::Panel(Page::Cli) =>
            {
                self.cli_menu = false;
            }
            Hit::CliInput => effects.push(Effect::FocusCliInput),
            Hit::CliStop => effects.push(Effect::StopCli),
            Hit::CliExpand => self.cli_tall = !self.cli_tall,
            // The menu is drawn in the panel: none of these touch the
            // keyboard (no FocusCliInput, no ReleaseCliFocus).
            Hit::CliFolder => self.cli_menu = !self.cli_menu,
            Hit::CliFolderPick { path, .. } => {
                if std::mem::take(&mut self.cli_menu) {
                    effects.push(Effect::CliChangeFolder(path));
                }
            }
            Hit::CliFolderStar { path, on } => {
                if self.cli_menu {
                    effects.push(Effect::CliFavorite { path, on });
                }
            }
            Hit::CliMenuDismiss => self.cli_menu = false,
        }
    }

    /// The PrtSc key: the same as the Screenshot tile with Vale's own tool.
    /// An open panel (or the search) shuts first, so it is not in the
    /// picture; with no panel the capture is asked for at once. `App` waits
    /// out the collapse before it starts.
    fn print_screen(&mut self, effects: &mut Vec<Effect>) {
        // Not `view()`: a notice on top hides a panel that is still held
        // under it and would come back during the capture.
        if self.panel_open() || self.search_open {
            self.collapse();
        }
        effects.push(Effect::RunCapture);
    }

    /// Shuts the open panel and asks for `effect` (a shortcut, Explorer on
    /// a drive), which `App` runs once it is out of the way. Nothing while
    /// the panel is not showing.
    fn collapse_for(&mut self, effect: Effect, effects: &mut Vec<Effect>) {
        if matches!(self.view(), View::Panel(_)) {
            // Without hover (an editor or the CLI pins the panel) the
            // pointer is already away: its next visit reopens it.
            self.collapse();
            effects.push(effect);
        }
    }

    /// Scrolling down (negative delta) moves right through the pages. Steps
    /// past either end are spent, so one notch back always moves a page.
    fn wheel(&mut self, delta: i32) {
        if !self.can_turn_page() {
            // The cleaner holds the wheel: nothing is saved up.
            if self.cleaner_shown() {
                self.wheel = 0;
            }
            return;
        }
        self.wheel = self.wheel.saturating_add(delta);
        let steps = self.wheel / WHEEL_STEP;
        self.wheel -= steps * WHEEL_STEP;
        // Steps count up the wheel; later pages are down it.
        self.turn_page(-i64::from(steps));
    }

    /// Whether the wheel, a flick or a dock click may turn a page: the panel
    /// shows one, it is not the search (not in the order of pages), and the
    /// cleaner is not what shows (it keeps the wheel; Back leaves it).
    fn can_turn_page(&self) -> bool {
        matches!(self.view(), View::Panel(_)) && self.page != Page::Search && !self.cleaner_shown()
    }

    /// Closes the quick search (Esc): the panel collapses and the page it
    /// came over returns in the post-process of `apply`. The back button is
    /// `search_back`, which keeps the panel open.
    fn close_search(&mut self) {
        if self.search_open {
            self.search_open = false;
            self.collapse();
        }
    }

    /// The search's back button: the page it came over shows again and the
    /// panel stays open on it, latched like a click-open (a click outside
    /// closes it). With the notch closed when the search opened, that page is
    /// the last one the panel showed. The keyboard goes back here: the
    /// post-process of `apply` only releases it for a search still open or
    /// still showing, and this one is neither, so it sends nothing twice.
    fn search_back(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        if !self.search_open {
            return;
        }
        self.search_open = false;
        self.page = back_page(self.search_prev);
        self.open_by_click(now);
        effects.push(Effect::ReleaseSearchFocus);
    }

    /// A click on a dock icon: that page, with the flick's rules. The peek
    /// over the sticky reminder spends the click on opening the panel; the
    /// page the panel shows already does nothing. The slide's direction is
    /// the pages' places in the owner's order (`App`).
    fn go_to_page(&mut self, target: Page) {
        if self.hover_blocked && !self.notice_covers() && self.open_mode != OpenMode::Click {
            self.hover_blocked = false;
            self.wheel = 0;
        } else if self.can_turn_page() && target != self.page {
            // A vertical residue must not add a second step.
            self.wheel = 0;
            self.show_page(target);
        }
    }

    /// Moves `steps` pages through the owner's order (negative: back).
    fn turn_page(&mut self, steps: i64) {
        self.show_page(self.pages.step(self.page, steps));
    }

    fn show_page(&mut self, to: Page) {
        let from = self.page;
        self.page = to;
        // A page turned with the pointer on a dropped shelf: the panel is
        // the pointer's now (and closes when it leaves). Without hover the
        // dwell has not fired yet, so the latch stays for it.
        if self.page != from && self.hover && self.shelf_drop != DropVisit::No {
            self.shelf_drop = DropVisit::No;
            self.latched = false;
        }
    }

    /// "Halaman panel" changed: a page just turned off is left for the next
    /// shown one (or the one before it at the end of the order).
    fn set_pages(&mut self, pages: PanelPages) {
        let was_on = self.pages.is_on(self.page);
        self.pages = pages;
        if was_on {
            self.leave_hidden_page();
        }
    }

    /// Startup only: the panel opens on the first shown page, and the search
    /// goes back to it.
    pub fn show_first_page(&mut self) {
        let first = self.pages.visible()[0];
        self.page = first;
        self.search_prev = first;
    }

    /// A page that is off hands over to the next page on (or the one before
    /// it at the end of the order).
    fn leave_hidden_page(&mut self) {
        if self.pages.is_on(self.page) {
            return;
        }
        let next = self.pages.step(self.page, 1);
        self.page = if next == self.page {
            self.pages.step(self.page, -1)
        } else {
            next
        };
    }

    /// Day view: one day, and the selection follows. Week: 7 days. Month: one
    /// calendar month, clamped to the month's last day.
    fn move_anchor(&mut self, forward: bool) {
        let a = self.cal_anchor;
        let moved = match (self.cal_view, forward) {
            (CalView::Day, true) => a.checked_add_days(Days::new(1)),
            (CalView::Day, false) => a.checked_sub_days(Days::new(1)),
            (CalView::Week, true) => a.checked_add_days(Days::new(7)),
            (CalView::Week, false) => a.checked_sub_days(Days::new(7)),
            (CalView::Month, true) => a.checked_add_months(Months::new(1)),
            (CalView::Month, false) => a.checked_sub_months(Months::new(1)),
        };
        self.cal_anchor = moved.unwrap_or(a);
        if self.cal_view == CalView::Day {
            self.cal_selected = self.cal_anchor;
        }
    }

    /// Dates still pointing at the old today follow it to the new one.
    fn set_today(&mut self, date: NaiveDate) {
        if self.cal_anchor == self.today {
            self.cal_anchor = date;
        }
        if self.cal_selected == self.today {
            self.cal_selected = date;
        }
        self.today = date;
    }

    /// Announces a finished phase: one sound and a notice that replaces any
    /// earlier pomodoro notice still queued or showing.
    fn phase_done(&mut self, done: PhaseDone, effects: &mut Vec<Effect>) {
        let settings = self.pomodoro.settings();
        let lang = i18n::lang();
        let (title, body) = match (done.finished, done.next) {
            (Phase::Focus, next) => {
                let min = match next {
                    Phase::LongBreak => settings.long_break_min,
                    _ => settings.short_break_min,
                };
                (text(lang, Key::FocusDone), i18n::focus_done_body(lang, min))
            }
            _ => {
                // Lowering the session count while Ready can leave the
                // session number above it; never show "5 dari 4".
                let k = self.pomodoro.session().min(settings.sessions);
                (
                    text(lang, Key::BreakDone),
                    i18n::break_done_body(lang, k, settings.sessions),
                )
            }
        };
        self.queue.retain(|n| n.kind != NoticeKind::Pomodoro);
        if matches!(&self.current, Some((n, _)) if n.kind == NoticeKind::Pomodoro) {
            self.current = None;
        }
        self.queue.push_back(Notice {
            key: POMODORO_KEY.into(),
            source: text(lang, Key::Pomodoro).into(),
            title: title.into(),
            body,
            kind: NoticeKind::Pomodoro,
        });
        effects.push(Effect::PlaySound);
    }

    /// Drops the current notice once it has expired and promotes the next
    /// queued one. A screenshot preview under the pointer does not expire;
    /// one that ran its full time untouched with "Jika diabaikan: Hapus"
    /// asks for the delete (the only way besides the Hapus click).
    fn advance(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        if let Some((n, expires)) = &self.current {
            let held = self.notice_held(n);
            if !held && *expires <= now {
                let tuckable = is_tuckable(n);
                let real_toast = is_real_toast(n);
                if let NoticeKind::Screenshot {
                    shot,
                    delete_if_ignored: true,
                    ..
                } = n.kind
                    && !self.shot_touched
                {
                    effects.push(Effect::Shot(ShotAction::DeleteIgnored(shot)));
                }
                if tuckable {
                    self.toast_left(real_toast);
                }
                self.current = None;
            }
        }
        if self.current.is_none()
            && self.queue.front().is_some_and(|n| self.countdown_admits(n))
            && let Some(next) = self.queue.pop_front()
        {
            let expires = now + duration_of(&next);
            if shot_of(&next).is_some() {
                self.shot_touched = false;
            }
            // It arrives under the pointer, if any: the visit began elsewhere.
            self.visit_on_notice = false;
            self.toast_full = false;
            self.toast_seen = false;
            self.toast_pointer = false;
            self.current = Some((next, expires));
        }
    }

    /// The next notice in line may show now: always, except during the
    /// 3-2-1 before a screen recording, which stays in view for its three
    /// seconds. Then only a real toast that tucks into the slot beside it
    /// goes ahead; the rest waits in the queue, in order, until it ends.
    fn countdown_admits(&self, next: &Notice) -> bool {
        self.screen_countdown.is_none()
            || (is_real_toast(next) && self.toast_style == ToastStyle::Compact)
    }

    /// The 3-2-1 begins over a notice: a real toast tucks into the slot
    /// beside it with the time it has left (shown whole before or not), and
    /// any other notice goes back to the head of the queue, to show whole
    /// once the countdown ends.
    fn yield_to_countdown(&mut self) {
        let Some((notice, _)) = &self.current else {
            return;
        };
        if self.countdown_admits(notice) {
            self.toast_full = false;
            self.toast_pointer = false;
        } else if let Some((notice, _)) = self.current.take() {
            self.queue.push_front(notice);
        }
    }

    /// The screenshot preview on screen now, by id.
    fn shown_shot(&self) -> Option<u64> {
        self.current.as_ref().and_then(|(n, _)| shot_of(n))
    }

    /// Screenshot `id`'s preview is on screen or waits in the queue.
    pub fn has_shot(&self, id: u64) -> bool {
        self.shown_shot() == Some(id) || self.queue.iter().any(|n| shot_of(n) == Some(id))
    }

    /// A button of the preview on screen: it closes (the file kept unless
    /// it is Hapus) and `App` does the rest.
    fn shot_button(&mut self, id: u64, action: ShotAction, effects: &mut Vec<Effect>) {
        if self.shown_shot() == Some(id) {
            self.current = None;
            effects.push(Effect::Shot(action));
        }
    }

    /// The update offer is what the island shows: the notice, or the open
    /// panel's strip. Its chips act only then.
    fn update_offer_shown(&self) -> bool {
        match self.view() {
            View::Notice(n) => is_update_offer(&n),
            View::Panel(_) => self.waiting_strip().is_some_and(is_update_offer),
            _ => false,
        }
    }

    /// The id of the sticky note whose reminder is what the island shows: the
    /// notice, or the open panel's strip. Its chips act only then.
    fn sticky_reminder_shown(&self) -> Option<String> {
        let notice = match self.view() {
            View::Notice(n) => n.clone(),
            View::Panel(_) => self.waiting_strip()?.clone(),
            _ => return None,
        };
        match notice.kind {
            NoticeKind::StickyReminder { id } => Some(id),
            _ => None,
        }
    }

    /// Removes the sticky notice for `key`, including a brief fullscreen copy
    /// that is queued or showing, so a resolved wait or a dismissed reminder is
    /// never displayed.
    fn clear_sticky(&mut self, key: Sticky) {
        let is_key = |n: &Notice| sticky_key(n) == Some(key);
        // A new offer after this one is a fresh appearance: its first visit
        // keeps hover off again, though its text is the same. Only an offer
        // that was seen resets: a reminder's first visit stays spent.
        if key == Sticky::Update && self.reminder_seen.as_ref().is_some_and(is_update_offer) {
            self.reminder_seen = None;
        }
        self.sticky.retain(|n| !is_key(n));
        self.queue.retain(|n| !is_key(n));
        if matches!(&self.current, Some((n, _)) if is_key(n)) {
            self.current = None;
        }
    }

    /// Dismisses the newest sticky notice: a reminder is then done.
    fn dismiss_newest_sticky(&mut self) -> Option<Effect> {
        let notice = self.sticky.last()?.clone();
        self.dismiss_sticky(&notice)
    }

    /// Removes a sticky notice (and its copies); a reminder is then done.
    fn dismiss_sticky(&mut self, notice: &Notice) -> Option<Effect> {
        // A click that is not on the offer's chips leaves it where it is.
        if is_update_offer(notice) {
            return None;
        }
        self.clear_sticky(sticky_key(notice)?);
        match &notice.kind {
            NoticeKind::ClaudeWaiting { session_id } => Some(Effect::OpenClaudeSession {
                session_id: session_id.clone(),
            }),
            NoticeKind::Reminder { id } => Some(Effect::ReminderDone(id.clone())),
            // The strip's click, and the notice's body: "Buka".
            NoticeKind::StickyReminder { id } => Some(Effect::StickyOpen(id.clone())),
            NoticeKind::MoleFailed => {
                self.open_mole_log();
                None
            }
            _ => None,
        }
    }

    /// Dismisses whichever notice the view is showing. Only called while the
    /// view is a notice: the current one, else the newest sticky one.
    fn dismiss_visible_notice(&mut self, now: Instant) -> Option<Effect> {
        let Some((notice, _)) = self.current.take() else {
            return self.dismiss_newest_sticky();
        };
        // The toast is gone: the pointer that held it must not turn into a
        // peek of the sticky notice that comes back under it.
        self.toast_pointer = false;
        match notice.kind {
            NoticeKind::App { app_id, toast } if toast.is_some() || app_id.is_some() => {
                Some(Effect::OpenTarget(OpenTarget {
                    app_id,
                    source: notice.source,
                    site: toast.and_then(|t| t.site),
                    title: notice.title,
                    body: notice.body,
                }))
            }
            NoticeKind::ClaudeDone { session_id } => Some(Effect::OpenClaudeSession { session_id }),
            // A saved screenshot: the body click shows the file in Explorer.
            // A failed rename shows the `.part` that holds the audio.
            NoticeKind::ShotSaved { path: Some(path) }
            | NoticeKind::RecSaved { path, .. }
            | NoticeKind::RecFailed { reveal: Some(path) } => Some(Effect::RevealFile(path)),
            // The mic was refused: the click opens Windows' mic privacy page.
            NoticeKind::RecMicDenied => Some(Effect::RecMicSettings),
            // The folder was refused: the click opens the same picker for the
            // one recordings root, whichever kind of recording was refused.
            NoticeKind::RecFolderBlocked { .. } => Some(Effect::RecPickFolder),
            // A transcript is ready or failed: the window that holds it (it
            // says the reason). A word about settings opens its card.
            NoticeKind::TranscriptReady { audio } | NoticeKind::TranscriptFailed { audio } => {
                Some(Effect::OpenTranscript(audio))
            }
            NoticeKind::TranscriptSettings => Some(Effect::OpenTranscriptSettings),
            NoticeKind::WhatsNew => Some(Effect::OpenWhatsNew),
            NoticeKind::ClaudeWaiting { .. }
            | NoticeKind::Reminder { .. }
            | NoticeKind::StickyReminder { .. }
            | NoticeKind::MoleFailed => self.dismiss_sticky(&notice),
            NoticeKind::MoleDone => {
                self.open_mole_log();
                None
            }
            NoticeKind::Pomodoro => {
                if self.pomodoro.status() == PomoStatus::Ready {
                    self.pomodoro.start_pause(now);
                }
                None
            }
            // The panel the pointer opens next is the System page.
            NoticeKind::SystemLow => {
                self.page = Page::System;
                None
            }
            // The panel the pointer opens next is the Clipboard's (when that
            // page is on; off, the click only dismisses).
            NoticeKind::ClipPreview { .. } => {
                if self.pages.is_on(Page::Clipboard) {
                    self.page = Page::Clipboard;
                }
                None
            }
            _ => None,
        }
    }
}

/// A real Windows toast over a busy notch (docs/memory/toast-while-busy.md).
impl IslandState {
    /// The current real toast could be tucked: Compact, not shown full
    /// already, and the notch under it is busy (a panel or a compact view).
    /// Idle, Hidden and a sticky notice give Full, as a toast always did. A
    /// Claude notice tucks only beside the music (MediaLyric, MediaCompact).
    fn toast_candidate(&self) -> bool {
        let Some((n, _)) = &self.current else {
            return false;
        };
        let base = self.base_view();
        self.toast_style == ToastStyle::Compact
            && !self.toast_full
            && is_tuckable(n)
            && if is_real_toast(n) {
                matches!(
                    base,
                    View::Panel(_)
                        | View::MediaLyric
                        | View::MediaCompact
                        | View::PomodoroCompact
                        | View::RecordCompact
                        | View::ScreenCountdown(_)
                )
            } else {
                matches!(base, View::MediaLyric | View::MediaCompact)
            }
    }

    /// The pointer is on the slot's logo (or still on the island since): the
    /// full toast shows for as long as it stays. Not latched. Never over the
    /// countdown before a screen recording: its number stays in view.
    fn toast_peeking(&self) -> bool {
        self.sticky_peeking()
            || (self.toast_pointer
                && self.toast_candidate()
                && !matches!(
                    self.base_view(),
                    View::Panel(_) | View::ScreenCountdown(_)
                ))
    }

    /// The newest sticky notice is a "Claude waiting" that could tuck beside
    /// the music: Compact, with the music view under it (not behind a
    /// fullscreen app or the screen countdown).
    fn sticky_slot_candidate(&self) -> bool {
        self.toast_style == ToastStyle::Compact
            && !self.fullscreen
            && self.screen_countdown.is_none()
            && self
                .sticky
                .last()
                .is_some_and(|n| matches!(n.kind, NoticeKind::ClaudeWaiting { .. }))
            && matches!(self.compact_view(), View::MediaLyric | View::MediaCompact)
    }

    /// The pointer peeks at the tucked sticky notice. Only with nothing in
    /// `current`: a tucked `current` owns the pointer, so the toast peeks and
    /// the sticky one stays put (else the toast would latch Full).
    fn sticky_peeking(&self) -> bool {
        self.toast_pointer
            && self.current.is_none()
            && !self.panel_open()
            && self.sticky_slot_candidate()
    }

    /// The sticky notice sits tucked in the slot, the music view showing.
    fn sticky_tucked(&self) -> bool {
        self.sticky_slot_candidate() && !self.sticky_peeking()
    }

    /// The current tuckable notice is tucked (a strip or a slot), the view being
    /// the one under it.
    fn toast_tucked(&self) -> bool {
        self.toast_candidate() && !self.toast_peeking()
    }

    /// A notice covers the view: a current notice that is not tucked.
    fn notice_covers(&self) -> bool {
        self.current.is_some() && !self.toast_tucked()
    }

    /// How the current tuckable notice shows; `None` when there is none.
    pub fn toast_form(&self) -> Option<ToastForm> {
        let (n, _) = self.current.as_ref()?;
        if !is_tuckable(n) {
            return None;
        }
        if !self.toast_tucked() {
            return Some(ToastForm::Full);
        }
        Some(match self.base_view() {
            View::Panel(_) => ToastForm::Strip,
            _ => ToastForm::Slot,
        })
    }

    /// The current notice shows in its full form (or as the peek) and may be
    /// closed with its ✕: false for a tucked toast (Strip, Slot), for a notice
    /// that is not closable, and for a sticky notice shown from `base_view`
    /// with no `current`.
    pub fn notice_close_shown(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|(n, _)| notice_closable(n))
            && !self.toast_tucked()
    }

    /// The notice whose logo sits beside the compact view: the tucked current
    /// one, else the tucked sticky "Claude waiting".
    pub fn toast_slot(&self) -> Option<&Notice> {
        if self.toast_form() == Some(ToastForm::Slot) {
            return self.current.as_ref().map(|(n, _)| n);
        }
        if self.sticky_tucked() && !self.notice_covers() && !self.panel_open() {
            return self.sticky.last();
        }
        None
    }

    /// A busy toast came and went unseen and the compact notch still says so.
    pub fn toast_dot_shown(&self) -> bool {
        self.toast_dot
            && !self.fullscreen
            && self.toast_slot().is_none()
            && matches!(
                self.view(),
                View::Idle
                    | View::MediaCompact
                    | View::MediaLyric
                    | View::PomodoroCompact
                    | View::RecordCompact
                    | View::ScreenCountdown(_)
            )
    }

    /// The source whose level group on the closed REC view the pointer is on.
    pub fn rec_mute_hot(&self) -> Option<Source> {
        self.rec_mute_hot
    }

    /// The closed notch shows the REC view's level groups, which take clicks.
    fn rec_mute_groups_shown(&self) -> bool {
        self.rec_mute_groups_live() && self.view() == View::RecordCompact
    }

    /// A recording runs (not paused, whose view draws no groups) on a screen
    /// with no fullscreen app: the REC view has its level groups, shown or
    /// covered.
    fn rec_mute_groups_live(&self) -> bool {
        self.rec.as_ref().is_some_and(|r| !r.paused()) && !self.fullscreen
    }

    /// The page of the open panel, also while a notice covers it; `None`
    /// while the panel is shut (or hidden by a fullscreen app).
    pub fn panel_page_under(&self) -> Option<Page> {
        match self.base_view() {
            View::Panel(page) => Some(page),
            _ => None,
        }
    }

    /// The pointer is on the toast's spot, as the reducer last heard.
    pub fn toast_pointer(&self) -> bool {
        self.toast_pointer
    }

    /// The pointer peeks at the toast: its full form shows over the slot.
    pub fn toast_is_peeking(&self) -> bool {
        self.toast_peeking()
    }

    /// A tuckable notice leaves `current` (expired, replaced): an unseen real
    /// toast leaves the dot (a Claude notice never does). A click counts as
    /// seen and takes another way out.
    fn toast_left(&mut self, real: bool) {
        if real && !self.toast_seen && self.toast_style == ToastStyle::Compact {
            self.toast_dot = true;
        }
        self.toast_full = false;
        self.toast_seen = false;
    }

    /// Where the pointer can rest on the tucked notice: its strip, or its
    /// slot (peeking at it, a sticky peek included, counts as the slot);
    /// `Full` and `None` have no such spot.
    fn toast_spot(&self) -> Option<ToastForm> {
        if self.toast_peeking() {
            return Some(ToastForm::Slot);
        }
        self.toast_form()
    }

    /// The spot where the pointer holds the tucked notice: its strip, or its
    /// slot while peeking, a sticky peek included (`toast_spot()` with
    /// `toast_pointer`).
    fn toast_held_spot(&self) -> Option<ToastForm> {
        if !self.toast_pointer {
            return None;
        }
        self.toast_spot()
            .filter(|spot| matches!(spot, ToastForm::Strip | ToastForm::Slot))
    }

    /// The pointer held the toast on `held` and the toast has moved since
    /// (the panel closed or opened by a key, a linger ran out): the pointer
    /// is on the old spot, not the new one, so the hold ends as a leave
    /// does, with at least the grace more. `App`'s next move tells again.
    fn toast_hold_moved(&mut self, held: Option<ToastForm>, now: Instant) {
        if held.is_none() || self.toast_spot() == held {
            return;
        }
        self.toast_pointer = false;
        if let Some((n, expires)) = &mut self.current
            && is_tuckable(n)
        {
            *expires = (*expires).max(now + SHOT_LEAVE_GRACE);
        }
    }

    /// The very end of every `apply` (after the linger and the latch): what
    /// the current toast was shown as, and what that does to the dot.
    /// `held` is `toast_held_spot()` after the last `advance`.
    fn settle_toast(&mut self, held: Option<ToastForm>, now: Instant) {
        // The latch or the linger's end moved the held toast.
        self.toast_hold_moved(held, now);
        let tuckable = self
            .current
            .as_ref()
            .is_some_and(|(n, _)| is_tuckable(n));
        if tuckable {
            let peek = self.toast_peeking();
            let tucked = self.toast_tucked();
            // Full because of the context: it stays full until it ends.
            if !tucked && !peek {
                self.toast_full = true;
            }
            // Any full presentation, the peek too, is a look at it.
            if !tucked {
                self.toast_seen = true;
            }
            // Only a real toast's dot is answered by a peek.
            if peek && self.current.as_ref().is_some_and(|(n, _)| is_real_toast(n)) {
                self.toast_dot = false;
            }
        } else {
            self.toast_full = false;
            self.toast_seen = false;
            // The pointer on a tucked sticky notice stays while it does.
            self.toast_pointer = self.toast_pointer && self.sticky_slot_candidate();
        }
        // The Notifikasi page lists it: nothing left to tell.
        if self.view() == View::Panel(Page::Notifications) {
            self.toast_dot = false;
            if tuckable {
                self.toast_seen = true;
            }
        }
    }
}

/// What the panel draws.
impl IslandState {
    pub fn page(&self) -> Page {
        self.page
    }

    /// "Halaman panel": the order and the pages shown.
    pub fn pages(&self) -> &PanelPages {
        &self.pages
    }

    /// "Pintasan": the tiles the page shows, in order.
    pub fn tiles(&self) -> Vec<Tile> {
        self.tiles.visible()
    }

    /// What the panel shows now, `None` while the view is not the panel.
    pub fn shown_panel(&self) -> Option<ShownPanel> {
        let View::Panel(page) = self.view() else {
            return None;
        };
        Some(ShownPanel {
            page,
            cleaner: self.cleaner().copied(),
            mole: self.mole,
            cli_tall: self.cli_tall,
            cli_menu: self.cli_menu,
            clip_preview: self.clip_preview,
            notes_page: self.notes_page,
            reminders_page: self.reminders_page,
            day_page: self.day_page,
            strip: self.waiting_strip_any().cloned(),
        })
    }

    /// The sticky notice (Claude waiting or a due reminder) to show at the top
    /// of the open panel.
    pub fn waiting_strip(&self) -> Option<&Notice> {
        match self.view() {
            View::Panel(_) => self.waiting_strip_any(),
            _ => None,
        }
    }

    /// What the strip would hold: the busy toast while its form is the strip
    /// (the sticky notice yields for its time), else the newest sticky one.
    fn waiting_strip_any(&self) -> Option<&Notice> {
        if self.toast_form() == Some(ToastForm::Strip) {
            return self.current.as_ref().map(|(n, _)| n);
        }
        self.sticky.last()
    }

    pub fn pomodoro(&self) -> &Pomodoro {
        &self.pomodoro
    }

    /// The recording in progress, if any.
    pub fn rec(&self) -> Option<&RecStatus> {
        self.rec.as_ref()
    }

    /// The Rekam page's tab.
    pub fn rec_tab(&self) -> RecKind {
        self.rec_tab
    }

    /// The Rekam page's list: the newest recordings of the tab's kind,
    /// newest first.
    pub fn rec_list(&self) -> &[RecEntry] {
        match self.rec_tab {
            RecKind::Audio => &self.rec_recent,
            RecKind::Screen => &self.rec_videos,
        }
    }

    /// The number the 3-2-1 before a screen recording shows.
    #[cfg(test)]
    pub fn screen_countdown(&self) -> Option<u8> {
        self.screen_countdown
    }

    /// "Buang" waits for its second click ("Yakin buang?").
    pub fn screen_discard_armed(&self) -> bool {
        self.screen_discard_armed
    }

    /// The local date as of the last `Event::Today`.
    pub fn today(&self) -> NaiveDate {
        self.today
    }

    pub fn cal_view(&self) -> CalView {
        self.cal_view
    }

    pub fn cal_anchor(&self) -> NaiveDate {
        self.cal_anchor
    }

    pub fn cal_selected(&self) -> NaiveDate {
        self.cal_selected
    }

    /// Dates `[from, to)` the calendar page shows.
    pub fn cal_range(&self) -> (NaiveDate, NaiveDate) {
        range_for(self.cal_view, self.cal_anchor)
    }

    /// How many times "+N lagi" was clicked since the panel opened; the notes
    /// layout wraps it around the list.
    pub fn notes_page(&self) -> usize {
        self.notes_page
    }

    /// The Notes page's current view (Kartu, Daftar or Ringkas).
    pub fn notes_view(&self) -> NotesView {
        self.notes_view
    }

    /// How many times the day view's "+N lagi" was clicked on the open day;
    /// the day layout wraps it around that day's events.
    pub fn day_page(&self) -> usize {
        self.day_page
    }

    /// How many times the reminder list's "+N lagi" was clicked since the
    /// panel opened; the layout wraps it around the list.
    pub fn reminders_page(&self) -> usize {
        self.reminders_page
    }

    /// The cleaner over the System page: only while the page is System (the
    /// panel may be shut; other pages show nothing of it), so the panel's
    /// shape, its sampling and its frame follow "cleaner on System".
    pub fn cleaner(&self) -> Option<&CleanerUi> {
        self.cleaner.as_ref().filter(|_| self.page == Page::System)
    }

    /// The stage the reducer keeps, whatever page shows. (Only the tests ask.)
    #[cfg(test)]
    pub fn phone_stage_kept(&self) -> Option<PhoneStage> {
        self.phone
    }

    /// The phone link's stage over the Shelf page: only while the page is
    /// Shelf (the panel may be shut; other pages show nothing of it).
    pub fn phone_stage(&self) -> Option<PhoneStage> {
        self.phone.filter(|_| self.page == Page::Shelf)
    }

    /// The cleaner exists, on any page and with the panel shut. (Only the
    /// tests ask; the app follows `cleaner()`.)
    #[cfg(test)]
    pub fn cleaner_kept(&self) -> bool {
        self.cleaner.is_some()
    }

    /// Mole's log lines the view is scrolled up from the newest; 0 follows.
    pub fn mole_log_scroll(&self) -> usize {
        self.mole_log_scroll
    }

    /// A clean is running.
    pub fn clean_busy(&self) -> bool {
        self.clean_busy
    }

    /// The cleaner's remembered mode.
    #[cfg(test)]
    pub fn clean_mode(&self) -> CleanMode {
        self.clean_mode
    }

    pub fn mole_phase(&self) -> MolePhase {
        self.mole
    }

    pub fn mole_opts(&self) -> MoleOpts {
        self.mole_opts
    }
}

/// The panel after a shortcut click.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Collapse {
    No,
    /// Shut, the pointer still on this visit.
    Shut,
    /// Shut, and the pointer has left; the next hover opens it again.
    Left,
}

/// What an event does to the linger (`IslandState::linger_trigger`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum LingerTrigger {
    No,
    /// Arms when the panel was open before the event.
    Always,
    /// Arms when the panel was open and something else still holds it
    /// after the event (the pointer: leaving keeps what is left). A panel
    /// the event leaves to close does close, an earlier linger included.
    StillOpen,
    /// Arms when the panel was open and showing its content.
    Panel,
    /// Arms when the panel was open and the page changed.
    PageTurn,
}

impl LingerTrigger {
    fn armed(
        self,
        page_changed: bool,
        panel_was_open: bool,
        panel_view_was: bool,
        open_after: bool,
    ) -> bool {
        match self {
            LingerTrigger::No => false,
            LingerTrigger::Always => panel_was_open,
            LingerTrigger::StillOpen => panel_was_open && open_after,
            LingerTrigger::Panel => panel_was_open && panel_view_was,
            LingerTrigger::PageTurn => panel_was_open && panel_view_was && page_changed,
        }
    }
}

/// Where the visit of a drop stands, in Hover mode (the other modes keep
/// the dropped panel by their own rules, and stay `No`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum DropVisit {
    /// No drop is holding the panel.
    No,
    /// The drop's own visit: the pointer is on the island, or has not been
    /// seen to leave it. Its leaving does not close the panel.
    Here,
    /// That visit is over; the next hover hands the panel to hover.
    Left,
}

/// What a sticky notice is for: one per Claude session, one per reminder.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sticky<'a> {
    Session(&'a str),
    Reminder(&'a str),
    /// A sticky note's reminder, by note id.
    Note(&'a str),
    /// The failed Mole clean (one at a time).
    Mole,
    /// The update offer (one at a time, whatever the version).
    Update,
}

/// The page the search's back button shows: the one it came over. The search
/// is never its own way back (it should not happen), so `Shortcuts` stands in:
/// `PanelPages::position` has no place for `Page::Search`.
fn back_page(prev: Page) -> Page {
    if prev == Page::Search {
        Page::Shortcuts
    } else {
        prev
    }
}

/// A transport button: previous, play/pause or next.
pub fn is_media_hit(hit: &Hit) -> bool {
    matches!(hit, Hit::Prev | Hit::PlayPause | Hit::Next)
}

fn sticky_key(notice: &Notice) -> Option<Sticky<'_>> {
    match &notice.kind {
        NoticeKind::ClaudeWaiting { session_id } => Some(Sticky::Session(session_id)),
        NoticeKind::Reminder { id } => Some(Sticky::Reminder(id)),
        NoticeKind::StickyReminder { id } => Some(Sticky::Note(id)),
        NoticeKind::MoleFailed => Some(Sticky::Mole),
        NoticeKind::UpdateAvailable { .. } => Some(Sticky::Update),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use crate::mole::MoleOpt;
    use crate::pomodoro::{Phase, PomoSettings, PomoStatus};
    use crate::recorder::Source;
    use std::path::{Path, PathBuf};
    use chrono::NaiveDate;
    use std::time::{Duration, Instant};

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn mins(n: u64) -> Duration {
        Duration::from_secs(60 * n)
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn st() -> IslandState {
        IslandState::new(date(2026, 10, 25), PomoSettings::default())
    }

    /// The pointer leaves and a click lands outside: no linger holds the
    /// panel (for tests of what happens once it is shut).
    fn leave(s: &mut IslandState, now: Instant) -> Vec<Effect> {
        let mut effects = s.apply(Event::Hover(false), now);
        effects.extend(s.apply(Event::Dismiss, now));
        effects
    }

    /// Hovers and scrolls the open panel to `page`.
    fn open_on(s: &mut IslandState, page: Page, now: Instant) {
        s.apply(Event::Hover(true), now);
        let target = Page::ALL.iter().position(|p| *p == page).unwrap() as i32;
        let current = Page::ALL.iter().position(|p| *p == s.page()).unwrap() as i32;
        s.apply(Event::Wheel(-120 * (target - current)), now);
        assert_eq!(s.view(), View::Panel(page));
    }

    fn app_notice(key: &str) -> Notice {
        Notice {
            key: key.into(),
            source: "WhatsApp".into(),
            title: "Ibu".into(),
            body: "udah makan belum?".into(),
            kind: NoticeKind::App {
                app_id: Some("WhatsApp.Desktop!App".into()),
                toast: None,
            },
        }
    }

    fn whatsapp_target() -> OpenTarget {
        OpenTarget {
            app_id: Some("WhatsApp.Desktop!App".into()),
            source: "WhatsApp".into(),
            site: None,
            title: "Ibu".into(),
            body: "udah makan belum?".into(),
        }
    }

    fn media(playing: bool) -> MediaInfo {
        MediaInfo {
            title: "Bohemian Rhapsody".into(),
            artist: "Queen".into(),
            playing,
            art: None,
            source_app: "Chrome".into(),
            session_key: 0,
            can_seek: false,
        }
    }

    fn waiting(session: &str) -> Notice {
        Notice {
            key: format!("claude-waiting-{session}"),
            source: "Claude Code".into(),
            title: "Claude is waiting".into(),
            body: "Needs your input".into(),
            kind: NoticeKind::ClaudeWaiting {
                session_id: session.into(),
            },
        }
    }

    fn done(session: &str) -> Notice {
        Notice {
            key: format!("claude-done-{session}"),
            source: "Claude Code".into(),
            title: "Claude is done".into(),
            body: "Task finished".into(),
            kind: NoticeKind::ClaudeDone {
                session_id: session.into(),
            },
        }
    }

    fn notice_title(view: &View) -> Option<(&NoticeKind, &str, &str)> {
        match view {
            View::Notice(n) => Some((&n.kind, n.title.as_str(), n.body.as_str())),
            _ => None,
        }
    }

    fn greeting() -> Notice {
        Notice {
            key: "greeting".into(),
            source: "Bata".into(),
            title: "Selamat pagi".into(),
            body: "3 acara dan 2 pengingat hari ini".into(),
            kind: NoticeKind::Greeting {
                period: crate::greeting::DayPeriod::Morning,
            },
        }
    }

    #[test]
    fn timed_notice_up_ignores_sticky_notices() {
        let t0 = Instant::now();
        let mut s = st();
        assert!(!s.timed_notice_up());
        s.apply(Event::Notice(waiting("a")), t0);
        assert!(!s.timed_notice_up());
        s.apply(Event::Notice(greeting()), t0);
        assert!(s.timed_notice_up());
    }

    #[test]
    fn greeting_shows_four_seconds_and_never_in_fullscreen() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(greeting()), t0);
        assert_eq!(s.view(), View::Notice(greeting()));
        assert_eq!(s.next_deadline(), Some(t0 + secs(4)));
        s.apply(Event::Tick, t0 + secs(4));
        assert_eq!(s.view(), View::Idle);
        // Fullscreen: dropped, not queued for afterwards.
        s.apply(Event::Fullscreen(true), t0);
        assert!(s.fullscreen());
        s.apply(Event::Notice(greeting()), t0);
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0);
        assert_eq!(s.view(), View::Idle);
        // A click dismisses it like any notice.
        s.apply(Event::Notice(greeting()), t0);
        let effects = s.apply(Event::Click(Hit::Body), t0);
        assert!(effects.is_empty());
        assert_eq!(s.view(), View::Idle);
    }

    fn sleep_reminder() -> Notice {
        Notice {
            key: "sleep-reminder".into(),
            source: "Vale".into(),
            title: "Jam 2, masih melek?".into(),
            body: "Tidur yuk, besok lanjut lagi".into(),
            kind: NoticeKind::SleepReminder { hour: 2 },
        }
    }

    #[test]
    fn a_sleep_reminder_shows_six_seconds() {
        assert_eq!(duration_of(&sleep_reminder()), secs(6));
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(sleep_reminder()), t0);
        assert_eq!(s.view(), View::Notice(sleep_reminder()));
        assert_eq!(s.next_deadline(), Some(t0 + secs(6)));
        s.apply(Event::Tick, t0 + secs(6));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_sleep_reminder_is_dropped_in_fullscreen() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(sleep_reminder()), t0);
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0);
        assert_eq!(s.view(), View::Idle);
        // A click dismisses it like any timed notice.
        s.apply(Event::Notice(sleep_reminder()), t0);
        let effects = s.apply(Event::Click(Hit::Body), t0);
        assert!(effects.is_empty());
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_sleep_reminder_shows_over_a_sticky_notice() {
        let t0 = Instant::now();
        let mut s = st();
        let sticky = Notice {
            key: "claude-waiting".into(),
            source: "Claude".into(),
            title: "Claude butuh respon".into(),
            body: "x".into(),
            kind: NoticeKind::ClaudeWaiting {
                session_id: "s1".into(),
            },
        };
        s.apply(Event::Notice(sticky.clone()), t0);
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Notice(sticky.clone()));
        let t1 = t0 + secs(60);
        s.apply(Event::Notice(sleep_reminder()), t1);
        assert_eq!(s.view(), View::Notice(sleep_reminder()));
        s.apply(Event::Tick, t1 + secs(6));
        assert_eq!(s.view(), View::Notice(sticky));
    }

    // ---- v1 behaviour, adapted to v2 views ----

    #[test]
    fn media_shows_compact_and_hover_opens_panel() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        assert_eq!(s.view(), View::MediaCompact);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Wheel(-600), t0);
        assert_eq!(s.view(), View::Panel(Page::Media));
        leave(&mut s, t0);
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn panel_shut_closes_a_panel_the_pointer_is_still_on_and_does_nothing_otherwise() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PanelShut, t0);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(true), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        // Dismiss would not do it: the pointer is on the island, nothing is latched.
        s.apply(Event::Dismiss, t0);
        assert!(matches!(s.view(), View::Panel(_)));
        s.apply(Event::PanelShut, t0);
        assert_eq!(s.view(), View::Idle);
        // It stays shut for this visit.
        s.apply(Event::Tick, t0 + Duration::from_secs(5));
        assert_eq!(s.view(), View::Idle);
        // A new visit (leave, then return) opens it again.
        s.apply(Event::Hover(false), t0 + Duration::from_secs(6));
        s.apply(Event::Hover(true), t0 + Duration::from_secs(7));
        assert!(matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn panel_shut_closes_a_latched_panel_too() {
        let t0 = Instant::now();
        // Hover and stay: the panel is latched by the open mode.
        let mut s = mode(OpenMode::HoverStay, t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Click(Hit::Body), t0);
        s.apply(Event::PanelShut, t0);
        assert_eq!(s.view(), View::Idle);
        // Click mode, pointer on the island after the click.
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Click(Hit::Body), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        s.apply(Event::PanelShut, t0);
        assert_eq!(s.view(), View::Idle);
        // Click mode, pointer already gone (latched, hover false).
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Click(Hit::Body), t0);
        s.apply(Event::Hover(false), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        s.apply(Event::PanelShut, t0);
        assert_eq!(s.view(), View::Idle);
    }

    /// The play gates' view of the island, as `App::play_env` reads it.
    fn play_env_of(s: &IslandState) -> crate::ui::play::gate::Env {
        let view = s.view();
        crate::ui::play::gate::Env {
            idle_view: view == View::Idle,
            panel_open: matches!(view, View::Panel(_)),
            ..crate::ui::play::testing::ok_env()
        }
    }

    /// The env the menu judges its "Mainkan maskot" entry by.
    fn menu_item_env(s: &IslandState) -> crate::ui::play::gate::Env {
        crate::ui::tray::shut_panel_env(&play_env_of(s), s.view_if_panel_shut() == View::Idle)
    }

    #[test]
    fn the_play_item_shows_over_a_panel_the_hover_opened() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        let env = play_env_of(&s);
        assert!(env.panel_open && !env.idle_view, "what App::play_env really reports");
        assert!(crate::ui::tray::play_item_shown(&menu_item_env(&s)));
        // Without the shut-panel mapping the real env hides it: the R37 bug.
        assert!(!crate::ui::tray::play_item_shown(&env));
    }

    #[test]
    fn the_play_item_stays_hidden_when_media_is_under_the_open_panel() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Hover(true), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        assert_eq!(s.view_if_panel_shut(), View::MediaCompact);
        assert!(!crate::ui::tray::play_item_shown(&menu_item_env(&s)));
        // Closed panel, media showing: hidden as before.
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        assert!(!crate::ui::tray::play_item_shown(&menu_item_env(&s)));
    }

    #[test]
    fn the_play_item_stays_hidden_when_a_sticky_notice_is_under_the_open_panel() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("a")), t0);
        s.apply(Event::Hover(true), t0);
        let shut = s.view_if_panel_shut();
        assert!(matches!(shut, View::Notice(_)), "{shut:?}");
        assert!(!crate::ui::tray::play_item_shown(&menu_item_env(&s)));
    }

    #[test]
    fn view_if_panel_shut_is_the_view_while_the_panel_is_not_open() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.view_if_panel_shut(), View::Idle);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view_if_panel_shut(), View::Idle);
        assert!(matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn paused_media_still_shows() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(false))), t0);
        assert_eq!(s.view(), View::MediaCompact);
        assert_eq!(s.media(), Some(&media(false)));
    }

    #[test]
    fn media_gone_returns_to_idle() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        assert_eq!(s.view(), View::MediaCompact);
        s.apply(Event::Media(None), t0);
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.media(), None);
    }

    #[test]
    fn notice_shows_then_returns_to_media() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Notice(app_notice("k1")), t0);
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        s.apply(Event::Tick, t0 + Duration::from_millis(4900));
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn burst_of_notices_shows_each_in_order() {
        let t0 = Instant::now();
        let mut s = st();
        for i in 0..30 {
            s.apply(Event::Notice(app_notice(&format!("k{i}"))), t0);
        }
        for i in 0..30u32 {
            let at = t0 + NOTICE_DURATION * i;
            assert_eq!(
                s.view(),
                View::Notice(app_notice(&format!("k{i}"))),
                "at notice {i}"
            );
            assert_eq!(s.next_deadline(), Some(at + NOTICE_DURATION));
            s.apply(Event::Tick, t0 + NOTICE_DURATION * (i + 1));
        }
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn fullscreen_hides_media_but_not_new_notice() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Fullscreen(true), t0);
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Notice(app_notice("k1")), t0);
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0 + secs(5));
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn claude_waiting_is_sticky_until_same_session_activity() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        s.apply(Event::Tick, t0 + secs(60));
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        s.apply(
            Event::ClaudeActivity {
                session_id: "s2".into(),
            },
            t0 + secs(61),
        );
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        s.apply(
            Event::ClaudeActivity {
                session_id: "s1".into(),
            },
            t0 + secs(62),
        );
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn claude_done_clears_waiting_of_same_session() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(done("s1")), t0);
        assert_eq!(s.view(), View::Notice(done("s1")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn temporary_notice_preempts_waiting_then_waiting_returns() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(app_notice("k1")), t0);
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Notice(waiting("s1")));
    }

    #[test]
    fn click_toast_notice_without_an_app_id_still_opens_its_target() {
        use crate::model::ToastOrigin;
        let t0 = Instant::now();
        let mut s = st();
        let notice = Notice {
            key: "k9".into(),
            source: "Google Chrome".into(),
            title: "Ibu".into(),
            body: "udah makan belum?".into(),
            kind: NoticeKind::App {
                app_id: None,
                toast: Some(ToastOrigin {
                    site: Some("web.telegram.org".into()),
                }),
            },
        };
        s.apply(Event::Notice(notice), t0);
        let effects = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(
            effects,
            vec![Effect::OpenTarget(OpenTarget {
                app_id: None,
                source: "Google Chrome".into(),
                site: Some("web.telegram.org".into()),
                title: "Ibu".into(),
                body: "udah makan belum?".into(),
            })]
        );
    }

    #[test]
    fn click_island_owned_app_notice_without_an_id_is_a_no_op() {
        let t0 = Instant::now();
        let mut s = st();
        let notice = Notice {
            key: "k8".into(),
            source: "Vale".into(),
            title: "Synced".into(),
            body: String::new(),
            kind: NoticeKind::App {
                app_id: None,
                toast: None,
            },
        };
        s.apply(Event::Notice(notice), t0);
        let effects = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert!(effects.is_empty());
    }

    #[test]
    fn click_app_notice_opens_app_and_dismisses() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(app_notice("k1")), t0);
        let effects = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(
            effects,
            vec![Effect::OpenTarget(whatsapp_target())]
        );
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
    }

    #[test]
    fn click_media_buttons_emit_commands() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        open_on(&mut s, Page::Media, t0);
        // Once the hover guard has passed.
        let t = t0 + MEDIA_HOVER_GUARD;
        assert_eq!(
            s.apply(Event::Click(Hit::Next), t),
            vec![Effect::Media(MediaCommand::Next)]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::Prev), t),
            vec![Effect::Media(MediaCommand::Prev)]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::PlayPause), t),
            vec![Effect::Media(MediaCommand::Pause)]
        );
        assert_eq!(s.view(), View::Panel(Page::Media));
    }

    #[test]
    fn play_pause_follows_the_shown_state() {
        let t0 = Instant::now();
        let t = t0 + MEDIA_HOVER_GUARD;
        let mut s = st();
        open_on(&mut s, Page::Media, t0);
        // No media: nothing to command.
        assert_eq!(s.apply(Event::Click(Hit::PlayPause), t), vec![]);
        s.apply(Event::Media(Some(media(true))), t);
        assert_eq!(
            s.apply(Event::Click(Hit::PlayPause), t),
            vec![Effect::Media(MediaCommand::Pause)],
            "playing pauses"
        );
        s.apply(Event::Media(Some(media(false))), t);
        assert_eq!(
            s.apply(Event::Click(Hit::PlayPause), t),
            vec![Effect::Media(MediaCommand::Play)],
            "paused plays"
        );
    }

    #[test]
    fn media_buttons_wait_after_a_hover_open() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        open_on(&mut s, Page::Media, t0);
        leave(&mut s, t0);
        // Hover reopens it on the Music page, under a passing pointer.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Media));
        let early = t0 + Duration::from_millis(100);
        assert!(s.media_guarded(early));
        assert_eq!(s.hover_open_age(early), Some(Duration::from_millis(100)));
        for hit in [Hit::PlayPause, Hit::Prev, Hit::Next] {
            assert_eq!(s.apply(Event::Click(hit.clone()), early), vec![], "{hit:?}");
        }
        // Just before the window ends: still ignored.
        let edge = t0 + MEDIA_HOVER_GUARD - Duration::from_millis(1);
        assert_eq!(s.apply(Event::Click(Hit::PlayPause), edge), vec![]);
        let after = t0 + MEDIA_HOVER_GUARD;
        assert!(!s.media_guarded(after));
        assert_eq!(
            s.apply(Event::Click(Hit::PlayPause), after),
            vec![Effect::Media(MediaCommand::Pause)]
        );
        // Closing clears it; a later hover open starts a new window.
        leave(&mut s, after);
        assert_eq!(s.hover_open_age(after), None);
        let later = t0 + secs(10);
        s.apply(Event::Hover(true), later);
        assert_eq!(s.apply(Event::Click(Hit::PlayPause), later), vec![]);
    }

    #[test]
    fn the_hover_guard_spares_other_buttons() {
        let t0 = Instant::now();
        let early = t0 + Duration::from_millis(100);
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        open_on(&mut s, Page::Media, t0);
        assert!(s.media_guarded(early));
        assert_eq!(
            s.apply(Event::Click(Hit::LyricsToggle), early),
            vec![Effect::SaveLyrics(true)]
        );
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Click(Hit::CalNext), early);
        assert_ne!(s.cal_anchor(), date(2026, 10, 25), "calendar moved");
    }

    #[test]
    fn a_panel_held_open_without_hover_is_not_guarded() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(false))), t0);
        // An editor opens the panel: no hover open, no guard.
        s.apply(Event::EditorOpen(true), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        assert!(!s.media_guarded(t0));
        assert_eq!(
            s.apply(Event::Click(Hit::PlayPause), t0),
            vec![Effect::Media(MediaCommand::Play)]
        );
        // Hover arriving while the editor already holds it open: still none.
        s.apply(Event::Hover(true), t0);
        assert!(!s.media_guarded(t0));
        assert_eq!(
            s.apply(Event::Click(Hit::Next), t0),
            vec![Effect::Media(MediaCommand::Next)]
        );
        // Same for the CLI input's focus: it holds the panel once the pointer
        // has gone, and a return of the pointer opens nothing new.
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::CliFocus(true), t0);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Panel(Page::Cli));
        assert!(!s.media_guarded(t0), "cleared once hover went");
        s.apply(Event::Hover(true), t0);
        assert!(!s.media_guarded(t0));
        assert_eq!(
            s.apply(Event::Click(Hit::Prev), t0),
            vec![Effect::Media(MediaCommand::Prev)]
        );
    }

    #[test]
    fn click_body_on_media_does_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        assert_eq!(s.apply(Event::Click(Hit::Body), t0), vec![]);
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn click_waiting_notice_dismisses_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::ToastSlot), t0),
            open_session("s1")
        );
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn waiting_is_tracked_per_session() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(waiting("s2")), t0);
        assert_eq!(s.view(), View::Notice(waiting("s2")));
        s.apply(
            Event::ClaudeActivity {
                session_id: "s2".into(),
            },
            t0,
        );
        assert_eq!(s.view(), View::Notice(waiting("s1")));
    }

    #[test]
    fn repeated_waiting_moves_session_to_newest() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(waiting("s2")), t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        s.apply(
            Event::ClaudeActivity {
                session_id: "s1".into(),
            },
            t0,
        );
        assert_eq!(s.view(), View::Notice(waiting("s2")));
    }

    #[test]
    fn click_dismisses_only_the_visible_waiting_notice() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(waiting("s2")), t0);
        assert_eq!(s.apply(Event::Click(Hit::Body), t0), open_session("s2"));
        assert_eq!(s.view(), View::Notice(waiting("s1")));
    }

    #[test]
    fn waiting_during_fullscreen_shows_briefly_and_returns_after() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0 + secs(6));
        assert_eq!(s.view(), View::Notice(waiting("s1")));
    }

    #[test]
    fn activity_during_fullscreen_clears_brief_waiting_notice() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(
            Event::ClaudeActivity {
                session_id: "s1".into(),
            },
            t0 + secs(1),
        );
        assert_eq!(s.view(), View::Hidden);
        assert_eq!(s.next_deadline(), None);
        s.apply(Event::Fullscreen(false), t0 + secs(2));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn next_deadline_is_current_notice_expiry() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.next_deadline(), None);
        s.apply(Event::Notice(app_notice("k1")), t0);
        assert_eq!(s.next_deadline(), Some(t0 + secs(5)));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.next_deadline(), None);
    }

    /// A notice with nothing to press (the battery warning).
    fn plain_notice(key: &str) -> Notice {
        Notice {
            key: key.into(),
            source: "Vale".into(),
            title: "Baterai".into(),
            body: "20%".into(),
            kind: NoticeKind::BatteryLow,
        }
    }

    #[test]
    fn hover_during_notice_is_invisible_but_opens_media_page_after() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        open_on(&mut s, Page::Media, t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Notice(plain_notice("k1")), t0);
        s.apply(Event::Hover(true), t0 + secs(1));
        assert_eq!(s.view(), View::Notice(plain_notice("k1")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Panel(Page::Media));
    }

    #[test]
    fn hover_on_a_notice_with_a_button_does_not_open_the_panel() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(app_notice("k1")), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        assert!(!s.panel_is_open());
        // The pointer sits on it: no expiry, however long.
        assert_eq!(s.next_deadline(), None);
        s.apply(Event::Tick, t0 + secs(60));
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        // It leaves: a grace first, then the notice goes, and the panel did
        // not pop open under the pointer meanwhile.
        s.apply(Event::Hover(false), t0 + secs(60));
        s.apply(Event::Tick, t0 + secs(61));
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        s.apply(Event::Tick, t0 + secs(63));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_click_on_a_notice_does_not_pop_the_panel_under_the_pointer() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(app_notice("k1")), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::Body), t0),
            vec![Effect::OpenTarget(whatsapp_target())]
        );
        assert_eq!(s.view(), View::Idle, "no panel under the pointer");
        // A new visit opens it as usual.
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn notices_that_lead_to_the_panel_open_it_on_the_click() {
        let t0 = Instant::now();
        let mut s = st();
        let low = Notice {
            key: "sys".into(),
            source: "Vale".into(),
            title: "Disk".into(),
            body: "9 GB".into(),
            kind: NoticeKind::SystemLow,
        };
        s.apply(Event::Notice(low), t0);
        s.apply(Event::Hover(true), t0);
        assert!(!s.panel_is_open());
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Panel(Page::System));
    }

    #[test]
    fn a_reminder_keeps_hover_off_until_a_wheel_notch_or_a_new_visit() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        // Selesai: the reminder is done, and the panel stays shut.
        assert_eq!(
            s.apply(Event::Click(Hit::Body), t0),
            vec![Effect::ReminderDone("r1".into())]
        );
        assert_eq!(s.view(), View::Idle);
        // Another reminder: a wheel notch peeks at the panel (its strip),
        // and that notch only opens it: the page stays.
        s.apply(Event::Notice(reminder("r2")), t0);
        assert_eq!(s.view(), View::Notice(reminder("r2")));
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.waiting_strip(), Some(&reminder("r2")));
        // The next notch turns the page as usual.
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro));
        // Leaving and coming back is a new visit: the first one since r2
        // appeared keeps hover off.
        leave(&mut s, t0);
        assert_eq!(s.view(), View::Notice(reminder("r2")));
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(reminder("r2")));
        // Only that one: the visit after it opens the panel with the strip.
        leave(&mut s, t0);
        s.apply(Event::Hover(true), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        assert_eq!(s.waiting_strip(), Some(&reminder("r2")));
    }

    #[test]
    fn a_waiting_reminder_opens_the_panel_with_its_strip_after_one_visit() {
        // The v3.1 order: the reminder is there before the pointer is.
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        // The first visit is for its Selesai button.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        s.apply(Event::Hover(false), t0);
        // Every later visit opens the panel, the reminder in the strip.
        for _ in 0..3 {
            s.apply(Event::Hover(true), t0);
            assert_eq!(s.view(), View::Panel(Page::Calendar));
            assert_eq!(s.waiting_strip(), Some(&reminder("r1")));
            s.apply(Event::Hover(false), t0);
        }
        // A new reminder gets its own first visit.
        s.apply(Event::Notice(reminder("r2")), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(reminder("r2")));
    }

    #[test]
    fn a_download_percent_does_not_give_a_seen_reminder_a_second_first_visit() {
        let t0 = Instant::now();
        let secs = Duration::from_secs;
        let mut s = st();
        s.apply(Event::Notice(reminder("r1")), t0);
        // The first visit is for its Selesai button.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        s.apply(Event::Hover(false), t0);
        // An install starts (tray or Tentang): percents come, no offer exists.
        for pct in [1, 2, 3] {
            s.apply(Event::Notice(progress(pct)), t0);
        }
        s.apply(Event::Tick, t0 + UPDATE_PROGRESS_DURATION + secs(1));
        // The reminder was already seen: the next visit opens the panel.
        s.apply(Event::Hover(true), t0 + UPDATE_PROGRESS_DURATION + secs(1));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.waiting_strip(), Some(&reminder("r1")));
    }

    #[test]
    fn the_wheel_over_a_temporary_notice_leaves_the_panel_shut() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::HoverStay, t0);
        s.apply(Event::Notice(app_notice("k1")), t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        assert!(!s.outside_click_wanted(), "nothing latched behind it");
        // It goes once the pointer leaves: nothing was kept open.
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Tick, t0 + secs(60));
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.page(), Page::Calendar, "the notch turned no page");
    }

    #[test]
    fn a_notice_with_a_button_over_an_open_panel_runs_its_time_in_every_mode() {
        let t0 = Instant::now();
        for m in [OpenMode::Hover, OpenMode::HoverStay, OpenMode::Click] {
            let mut s = mode(m, t0);
            s.apply(Event::Hover(true), t0);
            if m == OpenMode::Click {
                s.apply(Event::Click(Hit::Body), t0);
            }
            assert_eq!(s.view(), View::Panel(Page::Calendar), "{m:?}");
            // It arrives under the pointer, over the open panel.
            s.apply(Event::Notice(app_notice("k1")), t0 + secs(1));
            assert_eq!(s.view(), View::Notice(app_notice("k1")), "{m:?}");
            assert_eq!(s.next_deadline(), Some(t0 + secs(6)), "{m:?}");
            s.apply(Event::Tick, t0 + secs(6));
            assert_eq!(
                s.view(),
                View::Panel(Page::Calendar),
                "{m:?}: the panel is back"
            );
        }
        // A visit that begins on it still holds it.
        let mut s = st();
        s.apply(Event::Notice(app_notice("k1")), t0);
        s.apply(Event::Hover(true), t0 + secs(1));
        assert_eq!(s.next_deadline(), None);
    }

    #[test]
    fn hover_and_stay_latches_only_once_the_panel_shows() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::HoverStay, t0);
        // A plain notice covers the panel: the pointer passing does not keep it.
        s.apply(Event::Notice(plain_notice("k1")), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(plain_notice("k1")));
        s.apply(Event::Hover(false), t0 + secs(1));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Idle, "not opened behind the notice");
        // The notice ends under the pointer: the panel shows, and stays.
        s.apply(Event::Notice(plain_notice("k2")), t0 + secs(10));
        s.apply(Event::Hover(true), t0 + secs(10));
        s.apply(Event::Tick, t0 + secs(15));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Hover(false), t0 + secs(16));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert!(s.outside_click_wanted());
    }

    #[test]
    fn notices_that_lead_to_the_panel_keep_it_open_in_the_staying_modes() {
        let t0 = Instant::now();
        for m in [OpenMode::HoverStay, OpenMode::Click] {
            let mut s = mode(m, t0);
            s.apply(
                Event::Notice(Notice {
                    key: "sys".into(),
                    source: "Vale".into(),
                    title: "Disk".into(),
                    body: "9 GB".into(),
                    kind: NoticeKind::SystemLow,
                }),
                t0,
            );
            s.apply(Event::Hover(true), t0);
            s.apply(Event::Click(Hit::Body), t0);
            assert_eq!(s.view(), View::Panel(Page::System), "{m:?}");
            s.apply(Event::Hover(false), t0 + secs(1));
            assert_eq!(s.view(), View::Panel(Page::System), "{m:?}: it stays");
            assert!(s.outside_click_wanted(), "{m:?}");
        }
    }

    #[test]
    fn a_click_before_the_hover_dwell_still_guards_the_media_buttons() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Media(Some(media(true))), t0);
        // The click lands before `Hover(true)` (the dwell) arrives.
        s.apply(Event::Click(Hit::Body), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        let early = t0 + Duration::from_millis(100);
        assert!(s.media_guarded(early));
        for hit in [Hit::Prev, Hit::PlayPause, Hit::Next] {
            assert_eq!(s.apply(Event::Click(hit.clone()), early), vec![], "{hit:?}");
        }
        // The dwell arrives during the morph: still guarded.
        s.apply(Event::Hover(true), t0 + Duration::from_millis(150));
        assert!(s.media_guarded(t0 + Duration::from_millis(200)));
        assert_eq!(
            s.apply(Event::Click(Hit::PlayPause), t0 + MEDIA_HOVER_GUARD),
            vec![Effect::Media(MediaCommand::Pause)]
        );
    }

    #[test]
    fn a_reminder_over_an_open_panel_is_a_strip_and_the_panel_stays() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.waiting_strip(), Some(&reminder("r1")));
    }

    // ---- v3.2: open mode ----

    fn mode(m: OpenMode, t: Instant) -> IslandState {
        let mut s = st();
        s.apply(Event::OpenMode(m), t);
        s
    }

    #[test]
    fn hover_and_stay_keeps_the_panel_until_a_click_outside() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::HoverStay, t0);
        assert!(!s.outside_click_wanted());
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert!(s.outside_click_wanted());
        // The pointer leaves: it stays.
        s.apply(Event::Hover(false), t0 + secs(1));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert!(s.outside_click_wanted());
        // A click outside closes it, and the watching stops.
        s.apply(Event::Dismiss, t0 + secs(2));
        assert_eq!(s.view(), View::Idle);
        assert!(!s.outside_click_wanted());
        // The pointer comes back: it opens again.
        s.apply(Event::Hover(true), t0 + secs(3));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn hover_and_stay_dismissed_under_the_pointer_waits_for_a_new_visit() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::HoverStay, t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Dismiss, t0);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn a_dropdown_of_the_panel_holds_it_and_pauses_the_click_outside_watch() {
        let t0 = Instant::now();
        for m in [OpenMode::Hover, OpenMode::HoverStay] {
            let mut s = mode(m, t0);
            open_on(&mut s, Page::Record, t0);
            // The device name was clicked: the panel lingers, then the
            // dropdown opens.
            s.apply(Event::Click(Hit::RecDevice(Source::Mic)), t0);
            assert!(s.outside_click_wanted(), "{m:?}");
            s.apply(Event::MenuOpen(true), t0);
            assert!(!s.outside_click_wanted(), "{m:?}: a press on it is not outside");
            // The pointer goes down to the dropdown, off the island, for long.
            s.apply(Event::Hover(false), t0);
            s.apply(Event::Tick, t0 + secs(30));
            assert_eq!(s.view(), View::Panel(Page::Record), "{m:?}");
            // It went: the panel lingers a moment, watching for a click outside.
            s.apply(Event::MenuOpen(false), t0 + secs(30));
            assert_eq!(s.view(), View::Panel(Page::Record), "{m:?}");
            assert!(s.outside_click_wanted(), "{m:?}");
            s.apply(Event::Tick, t0 + secs(30) + ACTIVITY_LINGER);
            if m == OpenMode::HoverStay {
                // Latched: it waits for that click outside.
                assert_eq!(s.view(), View::Panel(Page::Record));
                s.apply(Event::Dismiss, t0 + secs(31) + ACTIVITY_LINGER);
            }
            assert_eq!(s.view(), View::Idle, "{m:?}");
        }
        // A dropdown never opens a closed panel.
        let mut s = st();
        s.apply(Event::MenuOpen(true), t0);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Dismiss, t0);
        assert_eq!(s.view(), View::Idle, "no hold was left behind");
    }

    #[test]
    fn what_else_holds_the_panel_survives_a_click_outside() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::HoverStay, t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::EditorOpen(true), t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Dismiss, t0);
        assert!(s.panel_is_open(), "an open editor keeps the panel");
        s.apply(Event::EditorOpen(false), t0);
        // The editor's close lingers a moment, then the panel goes.
        assert!(s.panel_is_open());
        s.apply(Event::Tick, t0 + ACTIVITY_LINGER);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_shortcut_or_a_game_lets_a_kept_panel_go() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::HoverStay, t0);
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::Hover(false), t0);
        assert!(s.panel_is_open());
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Fullscreen(false), t0 + secs(1));
        assert_eq!(s.view(), View::Idle, "a fullscreen app closed it");
        // And the panel getting out of the way (a copy with Enter) does too.
        s.apply(Event::Hover(true), t0 + secs(2));
        assert!(s.panel_is_open());
        s.apply(Event::ClipCommit, t0 + secs(2));
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(false), t0 + secs(3));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn click_mode_opens_on_a_click_and_hover_does_not() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Idle, "hover alone opens nothing");
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert!(s.outside_click_wanted());
        // The media buttons wait out the opening, as after a hover.
        assert!(s.media_guarded(t0 + Duration::from_millis(100)));
        // Leaving keeps it; a click outside closes it.
        s.apply(Event::Hover(false), t0 + secs(1));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Dismiss, t0 + secs(2));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn click_mode_opens_over_music_and_a_ready_pomodoro_without_starting_it() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Media(Some(media(true))), t0);
        assert_eq!(s.view(), View::MediaCompact);
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Dismiss, t0);
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn click_mode_still_dismisses_a_notice_with_a_click() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Notice(app_notice("k1")), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::Body), t0),
            vec![Effect::OpenTarget(whatsapp_target())]
        );
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn click_mode_opens_the_panel_over_a_sticky_notice_and_its_strip_keeps_it() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        // The click opens the panel; the reminder is not marked done.
        let effects = s.apply(Event::Click(Hit::Body), t0);
        assert!(
            !effects.contains(&Effect::ReminderDone("r1".into())),
            "{effects:?}"
        );
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.waiting_strip(), Some(&reminder("r1")));
        // The strip's own click is Selesai.
        assert_eq!(
            s.apply(Event::Click(Hit::Strip), t0),
            vec![Effect::ReminderDone("r1".into())]
        );
        // Claude waiting likewise.
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.waiting_strip(), Some(&waiting("s1")));
    }

    #[test]
    fn the_reminder_done_chip_marks_it_done_in_every_mode_without_opening_the_panel() {
        let t0 = Instant::now();
        for m in [OpenMode::Hover, OpenMode::HoverStay, OpenMode::Click] {
            for hovered in [false, true] {
                let mut s = mode(m, t0);
                s.apply(Event::Notice(reminder("r1")), t0);
                if hovered {
                    s.apply(Event::Hover(true), t0);
                }
                assert_eq!(s.view(), View::Notice(reminder("r1")), "{m:?} {hovered}");
                let effects = s.apply(Event::Click(Hit::ReminderDone), t0);
                assert!(
                    effects.contains(&Effect::ReminderDone("r1".into())),
                    "{m:?} {hovered}: {effects:?}"
                );
                assert_ne!(s.view(), View::Notice(reminder("r1")), "{m:?} {hovered}");
                assert!(!matches!(s.view(), View::Panel(_)), "{m:?} {hovered}");
                assert_ne!(s.waiting_strip(), Some(&reminder("r1")), "{m:?} {hovered}");
                assert!(!s.outside_click_wanted(), "{m:?} {hovered}");
            }
        }
    }

    #[test]
    fn the_reminder_done_chip_does_nothing_over_the_panel_or_another_notice() {
        let t0 = Instant::now();
        // Click mode: the body click opens the panel; the chip's hit is then a no-op.
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::Click(Hit::Body), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        let effects = s.apply(Event::Click(Hit::ReminderDone), t0);
        assert!(effects.is_empty(), "{effects:?}");
        assert!(matches!(s.view(), View::Panel(_)));
        assert_eq!(s.waiting_strip(), Some(&reminder("r1")));
        // Another notice shows: nothing is marked done.
        let mut s = mode(OpenMode::Hover, t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        let effects = s.apply(Event::Click(Hit::ReminderDone), t0);
        assert!(effects.is_empty(), "{effects:?}");
        assert_eq!(s.view(), View::Notice(waiting("s1")));
    }

    #[test]
    fn changing_the_mode_lets_a_kept_panel_go() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::HoverStay, t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Hover(false), t0);
        assert!(s.panel_is_open());
        s.apply(Event::OpenMode(OpenMode::Hover), t0);
        assert_eq!(s.view(), View::Idle);
        assert!(!s.outside_click_wanted());
    }

    // ---- v2: idle, panel, pages, wheel ----

    #[test]
    fn idle_shows_empty_shape() {
        assert_eq!(st().view(), View::Idle);
    }

    #[test]
    fn fullscreen_hides_idle() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        assert_eq!(s.view(), View::Hidden);
    }

    #[test]
    fn fullscreen_hides_open_panel() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Fullscreen(true), t0);
        assert_eq!(s.view(), View::Hidden);
    }

    #[test]
    fn hover_opens_panel_on_last_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro));
        leave(&mut s, t0);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro));
        assert_eq!(s.page(), Page::Pomodoro);
    }

    #[test]
    fn small_wheel_deltas_accumulate_to_one_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        for i in 0..3 {
            s.apply(Event::Wheel(-30), t0);
            assert_eq!(s.view(), View::Panel(Page::Calendar), "after {i}");
        }
        s.apply(Event::Wheel(-30), t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro));
        s.apply(Event::Wheel(-119), t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro));
        s.apply(Event::Wheel(-1), t0);
        assert_eq!(s.view(), View::Panel(Page::Record));
    }

    #[test]
    fn wheel_up_goes_to_previous_page() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        s.apply(Event::Wheel(120), t0);
        assert_eq!(s.view(), View::Panel(Page::Reminders));
    }

    #[test]
    fn wheel_clamps_at_ends() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Wheel(120), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Wheel(-120 * 20), t0);
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
        // Scrolling past the end is not stored up: one notch back moves one page.
        s.apply(Event::Wheel(120), t0);
        assert_eq!(s.view(), View::Panel(Page::Arrange));
    }

    #[test]
    fn a_sideways_flick_turns_one_page_each_way() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.page(), Page::Calendar);
        s.apply(Event::PageFlick { next: true }, t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro));
        s.apply(Event::PageFlick { next: true }, t0);
        assert_eq!(s.view(), View::Panel(Page::Record));
        s.apply(Event::PageFlick { next: false }, t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro));
    }

    #[test]
    fn a_sideways_flick_skips_hidden_pages_like_the_wheel() {
        let t0 = Instant::now();
        let mut s = st();
        let mut pages = PanelPages::default();
        pages.toggle(Page::Pomodoro);
        pages.toggle(Page::Record);
        pages.toggle(Page::Reminders);
        s.apply(Event::PanelPages(pages), t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::PageFlick { next: true }, t0);
        assert_eq!(s.view(), View::Panel(Page::Notes));
        s.apply(Event::PageFlick { next: false }, t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn a_sideways_flick_clamps_at_the_ends_and_drops_wheel_residue() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::PageFlick { next: false }, t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        // A vertical residue of 90 must not add a second step to the flick.
        s.apply(Event::Wheel(-90), t0);
        s.apply(Event::PageFlick { next: true }, t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro));
        s.apply(Event::Wheel(-60), t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro), "the residue is gone");
        for _ in 0..20 {
            s.apply(Event::PageFlick { next: true }, t0);
        }
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
        s.apply(Event::PageFlick { next: true }, t0);
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
        s.apply(Event::PageFlick { next: false }, t0);
        assert_eq!(s.view(), View::Panel(Page::Arrange));
    }

    #[test]
    fn a_sideways_flick_never_turns_the_search_or_a_closed_panel() {
        let t0 = Instant::now();
        let mut s = st();
        // Idle: nothing.
        s.apply(Event::PageFlick { next: true }, t0);
        assert_eq!(s.page(), Page::Calendar);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::SearchHotkey, t0);
        assert_eq!(s.view(), View::Panel(Page::Search));
        for next in [true, false] {
            assert!(s.apply(Event::PageFlick { next }, t0).is_empty());
            assert_eq!(s.view(), View::Panel(Page::Search));
        }
        s.apply(Event::SearchClose, t0);
        assert_eq!(s.page(), Page::Calendar);
    }

    #[test]
    fn a_sideways_flick_lingers_like_a_page_turn() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::PageFlick { next: true }, t0);
        assert_eq!(s.page(), Page::Pomodoro);
        assert_eq!(s.next_deadline(), Some(t0 + secs(4)));
        s.apply(Event::Hover(false), t0 + secs(1));
        assert!(s.panel_is_open());
        // A flick that turned no page arms nothing.
        let mut e = st();
        e.apply(Event::Hover(true), t0);
        e.apply(Event::PageFlick { next: false }, t0);
        assert_eq!(e.next_deadline(), None);
    }

    #[test]
    fn a_flick_spent_on_the_sticky_reminder_peek_turns_no_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Click(Hit::Body), t0);
        s.apply(Event::Notice(reminder("r2")), t0);
        // The wheel's rule: the first one only opens the panel.
        s.apply(Event::PageFlick { next: true }, t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::PageFlick { next: true }, t0);
        assert_eq!(s.view(), View::Panel(Page::Pomodoro));
    }

    #[test]
    fn a_dock_click_turns_to_that_page_and_lingers_like_a_page_turn() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        // A vertical residue must not add a step to the click.
        s.apply(Event::Wheel(-90), t0);
        s.apply(Event::Click(Hit::PanelPage(Page::Media)), t0);
        assert_eq!(s.view(), View::Panel(Page::Media));
        assert_eq!(
            s.next_deadline(),
            Some(t0 + secs(4)),
            "armed as a page turn"
        );
        s.apply(Event::Wheel(-60), t0);
        assert_eq!(s.view(), View::Panel(Page::Media), "the residue is gone");
        s.apply(Event::Hover(false), t0 + secs(1));
        assert!(s.panel_is_open(), "the linger holds the panel");
        // Back to an earlier page is as good.
        s.apply(Event::Click(Hit::PanelPage(Page::Calendar)), t0 + secs(2));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn a_dock_click_on_the_current_page_does_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Click(Hit::PanelPage(Page::Calendar)), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.next_deadline(), None, "no page turned, no linger");
    }

    #[test]
    fn a_dock_click_never_acts_on_a_closed_panel_or_the_search() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PanelPage(Page::Media)), t0);
        assert_eq!(s.page(), Page::Calendar);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::SearchHotkey, t0);
        s.apply(Event::Click(Hit::PanelPage(Page::Media)), t0);
        assert_eq!(s.view(), View::Panel(Page::Search));
    }

    #[test]
    fn a_dock_click_spent_on_the_sticky_reminder_peek_turns_no_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Click(Hit::Body), t0);
        s.apply(Event::Notice(reminder("r2")), t0);
        s.apply(Event::Click(Hit::PanelPage(Page::Media)), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Click(Hit::PanelPage(Page::Media)), t0);
        assert_eq!(s.view(), View::Panel(Page::Media));
    }

    #[test]
    fn wheel_skips_pages_turned_off_in_the_settings() {
        let t0 = Instant::now();
        let mut s = st();
        let mut pages = PanelPages::default();
        pages.toggle(Page::Pomodoro);
        pages.toggle(Page::Record);
        pages.toggle(Page::Reminders);
        s.apply(Event::PanelPages(pages), t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Notes));
        s.apply(Event::Wheel(120), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn the_page_shown_moves_off_a_page_just_turned_off() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        let mut pages = PanelPages::default();
        pages.toggle(Page::Notes);
        s.apply(Event::PanelPages(pages), t0);
        // The next shown page after it; the wheel then walks the rest.
        assert_eq!(s.page(), Page::Media);
        assert_eq!(s.pages().visible().len(), Page::ALL.len() - 1);
    }

    #[test]
    fn a_page_turned_off_does_not_come_back_on_the_next_hover() {
        let t0 = Instant::now();
        let mut s = st();
        let mut pages = PanelPages::default();
        pages.toggle(Page::Notes);
        s.apply(Event::PanelPages(pages), t0);
        // Opened once by its own button (here: set while hovering).
        s.apply(Event::Hover(true), t0);
        s.page = Page::Notes;
        assert_eq!(s.view(), View::Panel(Page::Notes));
        s.apply(Event::Hover(false), t0);
        // The next visit starts on a page that is on.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Media));
    }

    #[test]
    fn pages_end_with_system_devices_cli_then_shortcuts() {
        assert_eq!(
            Page::ALL,
            [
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
            ]
        );
    }

    #[test]
    fn the_mixer_takes_levels_and_mutes_only_while_its_page_is_open() {
        let t0 = Instant::now();
        let mut s = st();
        // Closed, or another page: nothing.
        assert!(s.apply(Event::MixerLevel(1, 0.4), t0).is_empty());
        assert!(s.apply(Event::Click(Hit::MixerMute(1)), t0).is_empty());
        open_on(&mut s, Page::Notes, t0);
        assert!(s.apply(Event::MixerLevel(1, 0.4), t0).is_empty());
        assert!(s.apply(Event::Click(Hit::MixerMute(0)), t0).is_empty());
        open_on(&mut s, Page::Mixer, t0);
        assert_eq!(
            s.apply(Event::MixerLevel(1, 0.4), t0),
            vec![Effect::MixerLevel(1, 0.4)]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::MixerMute(2)), t0),
            vec![Effect::MixerMute(2)]
        );
        // The slider's own click (a press already set it) does nothing, and
        // a reading is the app's.
        assert!(s.apply(Event::Click(Hit::MixerSlider(1)), t0).is_empty());
        assert!(s.apply(Event::Audio(1, None), t0).is_empty());
        assert_eq!(s.view(), View::Panel(Page::Mixer));
    }

    fn system_notice() -> Notice {
        Notice {
            key: "system-disk-C".into(),
            source: "Sistem".into(),
            title: "Disk C: tinggal 9,6 GB".into(),
            body: "Buka halaman Sistem untuk detailnya".into(),
            kind: NoticeKind::SystemLow,
        }
    }

    #[test]
    fn system_notice_queues_and_its_click_opens_the_system_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(system_notice()), t0);
        assert_eq!(s.view(), View::Notice(system_notice()));
        // Temporary like the battery's.
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
        // The pointer is on it: the click dismisses it and the panel opens
        // on Sistem, not on the page it was left on.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(system_notice()));
        let effects = s.apply(Event::Click(Hit::Body), t0);
        assert!(effects.is_empty());
        assert_eq!(s.view(), View::Panel(Page::System));
        // Without hover the next visit opens there.
        let mut s = st();
        s.apply(Event::Notice(system_notice()), t0);
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::System));
        // A sample means nothing to the reducer.
        let before = s.view();
        let sample = crate::system::SystemSample {
            kind: crate::system::SampleKind::Warn,
            cpu: 0.0,
            cores: 0,
            ram_used: 1,
            ram_total: 2,
            drives: vec![],
            procs: vec![],
            uptime: Duration::ZERO,
        };
        assert!(s.apply(Event::SystemSample(sample), t0).is_empty());
        assert_eq!(s.view(), before);
    }

    #[test]
    fn system_page_clicks() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::System, t0);
        // A process row runs Task Manager like its tile: the panel shuts.
        let effects = s.apply(Event::Click(Hit::SystemProcess), t0);
        assert_eq!(effects, vec![Effect::RunShortcut(Shortcut::TaskManager)]);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::System));
        // A drive opens Explorer there, the same way.
        let effects = s.apply(Event::Click(Hit::SystemDrive('D')), t0);
        assert_eq!(effects, vec![Effect::OpenDrive('D')]);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Hover(true), t0);
        // "Bersihkan" opens the cleaner over the page.
        assert_eq!(
            s.apply(Event::Click(Hit::SystemClean), t0),
            vec![Effect::OpenCleaner]
        );
        assert_eq!(s.view(), View::Panel(Page::System));
        assert!(s.cleaner().is_some());
        // The wheel never leaves the cleaner; Back does, and the page then
        // turns again. Off the page, or with the panel shut, nothing.
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::System));
        s.apply(Event::Click(Hit::CleanBack), t0);
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Devices));
        assert!(s.apply(Event::Click(Hit::SystemClean), t0).is_empty());
        leave(&mut s, t0);
        assert!(s.apply(Event::Click(Hit::SystemProcess), t0).is_empty());
        assert!(s.apply(Event::Click(Hit::SystemDrive('C')), t0).is_empty());
    }

    /// The System page with the cleaner open over it.
    fn cleaner_open(now: Instant) -> IslandState {
        let mut s = st();
        open_on(&mut s, Page::System, now);
        assert_eq!(
            s.apply(Event::Click(Hit::SystemClean), now),
            vec![Effect::OpenCleaner]
        );
        s
    }

    fn default_picks() -> Vec<crate::clean::CleanCat> {
        use crate::clean::CleanCat;
        vec![
            CleanCat::TempLogs,
            CleanCat::BrowserCache,
            CleanCat::AppCache,
        ]
    }

    #[test]
    fn the_shown_panel_keeps_what_closing_it_resets() {
        use crate::ui::geometry::{ShapeKind, panel_kind};
        let t0 = Instant::now();
        // The cleaner: kept in the state across the close, and in what the
        // panel showed, so the closing panel keeps the cleaner's size.
        let mut s = cleaner_open(t0);
        let shown = s.shown_panel().expect("the panel shows");
        assert_eq!(shown.page, Page::System);
        assert!(shown.cleaner.is_some());
        leave(&mut s, t0);
        assert!(s.shown_panel().is_none());
        assert!(s.cleaner().is_some());
        assert_eq!(
            panel_kind(shown.page, shown.cli_tall, shown.cleaner.is_some(), false),
            ShapeKind::PanelClean
        );
        // The tall CLI: back to small in the state, tall in what it showed.
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::Click(Hit::CliExpand), t0);
        let shown = s.shown_panel().expect("the panel shows");
        leave(&mut s, t0);
        assert!(!s.cli_tall() && shown.cli_tall);
        assert_eq!(
            panel_kind(shown.page, shown.cli_tall, shown.cleaner.is_some(), false),
            ShapeKind::PanelTall
        );
    }

    #[test]
    fn cleaner_opens_over_the_system_page_and_goes_with_it() {
        use crate::clean::CleanCat;
        let t0 = Instant::now();
        let mut s = cleaner_open(t0);
        // A sub-view: the page is still Sistem.
        assert_eq!(s.view(), View::Panel(Page::System));
        let c = *s.cleaner().expect("open");
        assert_eq!(c.picked(), default_picks());
        assert!(!c.armed() && !s.clean_busy());
        // A second "Bersihkan" (no region over the cleaner) changes nothing.
        assert!(s.apply(Event::Click(Hit::SystemClean), t0).is_empty());
        // Ticks toggle.
        s.apply(Event::Click(Hit::CleanToggle(CleanCat::DevCache)), t0);
        s.apply(Event::Click(Hit::CleanToggle(CleanCat::TempLogs)), t0);
        assert_eq!(
            s.cleaner().unwrap().picked(),
            [
                CleanCat::BrowserCache,
                CleanCat::AppCache,
                CleanCat::DevCache
            ]
        );
        // Back: the System page again.
        assert!(s.apply(Event::Click(Hit::CleanBack), t0).is_empty());
        assert!(s.cleaner().is_none());
        assert_eq!(s.view(), View::Panel(Page::System));
        // Reopened, it starts from the default ticks.
        s.apply(Event::Click(Hit::SystemClean), t0);
        assert_eq!(s.cleaner().unwrap().picked(), default_picks());
        // Closing the panel keeps it as it was left; so does the wheel, which
        // it holds (only Back leaves).
        s.apply(Event::Click(Hit::CleanToggle(CleanCat::DevCache)), t0);
        let ticked = s.cleaner().unwrap().picked();
        leave(&mut s, t0);
        assert_eq!(s.cleaner().unwrap().picked(), ticked);
        assert!(s.apply(Event::Hover(true), t0).is_empty());
        assert_eq!(s.view(), View::Panel(Page::System));
        assert_eq!(s.cleaner().unwrap().picked(), ticked);
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::System));
        s.apply(Event::Click(Hit::CleanBack), t0);
        assert!(s.cleaner().is_none());
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Devices));
        // Cleaner clicks off the cleaner do nothing.
        for hit in [
            Hit::CleanGo,
            Hit::CleanBack,
            Hit::CleanToggle(CleanCat::TempLogs),
        ] {
            assert!(s.apply(Event::Click(hit), t0).is_empty());
        }
        assert!(s.cleaner().is_none());
        // Scan and clean results mean nothing to the reducer.
        let scan = crate::clean::CleanEvent::Scanned(Default::default());
        assert!(s.apply(Event::Clean(scan), t0).is_empty());
    }

    #[test]
    fn a_single_click_never_cleans() {
        use crate::clean::CleanCat;
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut s = cleaner_open(t0);
        // The first click only arms the button.
        assert!(s.apply(Event::Click(Hit::CleanGo), t0).is_empty());
        assert!(s.cleaner().unwrap().armed());
        assert_eq!(s.next_deadline(), Some(t0 + CLEAN_CONFIRM));
        assert!(s.apply(Event::Click(Hit::Body), t0).is_empty());
        assert!(!s.cleaner().unwrap().armed());
        // Any other click disarms it: a tick, the body, the strip.
        for other in [Hit::CleanToggle(CleanCat::DevCache), Hit::Body, Hit::Strip] {
            s.apply(Event::Click(Hit::CleanGo), ms(10));
            assert!(s.cleaner().unwrap().armed());
            assert!(s.apply(Event::Click(other.clone()), ms(20)).is_empty());
            assert!(!s.cleaner().unwrap().armed(), "{other:?}");
            // The next click on the button arms again, never cleans.
            assert!(s.apply(Event::Click(Hit::CleanGo), ms(30)).is_empty());
            assert!(s.apply(Event::Click(Hit::Body), ms(40)).is_empty());
        }
        // The timeout disarms it (a one-shot deadline, then the Tick).
        s.apply(Event::Click(Hit::CleanGo), ms(100));
        let deadline = ms(100) + CLEAN_CONFIRM;
        assert_eq!(s.next_deadline(), Some(deadline));
        s.apply(Event::Tick, deadline);
        assert!(!s.cleaner().unwrap().armed());
        assert_eq!(s.next_deadline(), None);
        // A second click exactly at the deadline is too late: it arms again.
        let late = ms(200) + CLEAN_CONFIRM;
        s.apply(Event::Click(Hit::CleanGo), ms(200));
        assert!(s.apply(Event::Click(Hit::CleanGo), late).is_empty());
        assert!(s.cleaner().unwrap().armed());
        // Closing the panel disarms it (the cleaner is kept); so does
        // another page, and the deadline goes with it.
        leave(&mut s, late);
        assert!(s.cleaner().is_some() && !s.cleaner().unwrap().armed());
        assert_eq!(s.next_deadline(), None);
        s.apply(Event::Hover(true), late);
        s.apply(Event::Click(Hit::CleanGo), late);
        assert!(s.cleaner().unwrap().armed());
        // (Not a click: the hotkey moves the page under the armed button.)
        s.apply(Event::ClipHotkey, late);
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        assert!(s.cleaner_kept());
        assert!(!s.cleaner.unwrap().armed());
        // Nothing ticked: the button does nothing at all.
        let mut s = cleaner_open(t0);
        for cat in default_picks() {
            s.apply(Event::Click(Hit::CleanToggle(cat)), t0);
        }
        assert!(s.apply(Event::Click(Hit::CleanGo), t0).is_empty());
        assert!(s.apply(Event::Click(Hit::CleanGo), ms(1)).is_empty());
        assert!(!s.cleaner().unwrap().armed());
    }

    #[test]
    fn two_clicks_clean_the_ticked_rows_once() {
        use crate::clean::CleanCat;
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut s = cleaner_open(t0);
        s.apply(Event::Click(Hit::CleanToggle(CleanCat::OldInstallers)), t0);
        assert!(s.apply(Event::Click(Hit::CleanGo), ms(10)).is_empty());
        let mut picks = default_picks();
        picks.push(CleanCat::OldInstallers);
        assert_eq!(
            s.apply(Event::Click(Hit::CleanGo), ms(900)),
            vec![Effect::CleanDelete(picks)]
        );
        assert!(s.clean_busy());
        assert!(!s.cleaner().unwrap().armed());
        // While it runs: no ticks, no second clean.
        s.apply(Event::Click(Hit::CleanToggle(CleanCat::TempLogs)), ms(950));
        assert!(s.cleaner().unwrap().checked[CleanCat::TempLogs.index()]);
        for n in [1000, 1100, 1200] {
            assert!(s.apply(Event::Click(Hit::CleanGo), ms(n)).is_empty());
        }
        // It may be closed meanwhile; reopened it still waits for the end.
        s.apply(Event::Click(Hit::CleanBack), ms(1300));
        s.apply(Event::Click(Hit::SystemClean), ms(1400));
        assert!(s.clean_busy());
        s.apply(Event::CleanFinished, ms(5000));
        assert!(!s.clean_busy());
        // Afterwards the same two clicks clean again.
        s.apply(Event::Click(Hit::CleanGo), ms(5100));
        assert_eq!(
            s.apply(Event::Click(Hit::CleanGo), ms(5200)),
            vec![Effect::CleanDelete(default_picks())]
        );
    }

    /// Back during a clean: the clean's end drops `App`'s sizes, so the
    /// next "Bersihkan" scans again however soon it comes.
    #[test]
    fn a_clean_ended_without_a_cleaner_scans_again_on_the_next_open() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut s = cleaner_open(t0);
        s.apply(Event::Click(Hit::CleanGo), ms(10));
        assert_eq!(
            s.apply(Event::Click(Hit::CleanGo), ms(20)),
            vec![Effect::CleanDelete(default_picks())]
        );
        s.apply(Event::Click(Hit::CleanBack), ms(30));
        assert!(s.cleaner().is_none());
        assert!(s.apply(Event::CleanFinished, ms(40)).is_empty());
        assert_eq!(
            s.apply(Event::Click(Hit::SystemClean), ms(50)),
            vec![Effect::OpenCleaner]
        );
        // A scan that could not be asked for is asked for again too.
        s.apply(Event::Click(Hit::CleanBack), ms(60));
        s.apply(Event::CleanScanFailed, ms(70));
        assert_eq!(
            s.apply(Event::Click(Hit::SystemClean), ms(80)),
            vec![Effect::OpenCleaner]
        );
        // One that was asked for is reused while fresh.
        s.apply(Event::Click(Hit::CleanBack), ms(90));
        assert!(s.apply(Event::Click(Hit::SystemClean), ms(100)).is_empty());
    }

    /// The cleaner switched to "Otomatis · Mole", Mole found: its dry-run
    /// with the default options was asked for.
    fn mole_scanning(now: Instant) -> IslandState {
        let mut s = cleaner_open(now);
        assert_eq!(
            s.apply(Event::Click(Hit::CleanMode(CleanMode::Mole)), now),
            vec![Effect::SaveCleanMode(CleanMode::Mole), Effect::MoleDetect]
        );
        assert_eq!(s.mole_phase(), MolePhase::Detecting);
        assert_eq!(
            s.apply(Event::MoleFound(true), now),
            vec![Effect::MolePreview(MoleOpts::default())]
        );
        assert_eq!(s.mole_phase(), MolePhase::Scanning(MoleOpts::default()));
        s
    }

    /// Every effect that would make Mole delete something.
    fn cleans(effects: &[Effect]) -> usize {
        effects
            .iter()
            .filter(|e| matches!(e, Effect::MoleClean(_) | Effect::CleanDelete(_)))
            .count()
    }

    #[test]
    fn mole_mode_is_remembered_and_looks_for_mole() {
        let t0 = Instant::now();
        let mut s = mole_scanning(t0);
        assert_eq!(s.clean_mode(), CleanMode::Mole);
        assert_eq!(s.cleaner().unwrap().mode, CleanMode::Mole);
        // Own mode's clicks do nothing in Mole mode.
        assert!(s.apply(Event::Click(Hit::CleanGo), t0).is_empty());
        assert!(!s.cleaner().unwrap().armed());
        // Back to the own mode: the dry-run stops, its scan runs again.
        let effects = s.apply(Event::Click(Hit::CleanMode(CleanMode::Own)), t0);
        assert_eq!(
            effects,
            // The own scan from when the cleaner opened is still good.
            vec![
                Effect::SaveCleanMode(CleanMode::Own),
                Effect::MoleStopPreview
            ]
        );
        assert_eq!(s.mole_phase(), MolePhase::Unknown);
        // The remembered mode at startup opens the cleaner in it.
        let mut s = st();
        s.apply(Event::CleanModeSetting(CleanMode::Mole), t0);
        open_on(&mut s, Page::System, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::SystemClean), t0),
            vec![Effect::MoleDetect]
        );
        // Not installed: the card; "Cara memasang" opens the README and
        // gets the panel out of the way; nothing else takes a click.
        assert!(s.apply(Event::MoleFound(false), t0).is_empty());
        assert_eq!(s.mole_phase(), MolePhase::Missing);
        for hit in [
            Hit::MoleGo,
            Hit::MoleProtect,
            Hit::MoleOpt(MoleOpt::System),
            Hit::MoleShowLog,
        ] {
            assert!(s.apply(Event::Click(hit.clone()), t0).is_empty(), "{hit:?}");
        }
        assert_eq!(s.mole_opts(), MoleOpts::default());
        assert_eq!(
            s.apply(Event::Click(Hit::MoleInstall), t0),
            vec![Effect::OpenMoleInstall]
        );
        assert_eq!(s.view(), View::Idle);
        // A late answer after the cleaner closed starts nothing.
        let mut s = mole_scanning(t0);
        s.apply(Event::Click(Hit::CleanBack), t0);
        assert!(s.apply(Event::MoleFound(true), t0).is_empty());
    }

    #[test]
    fn mole_never_cleans_without_a_preview_and_a_confirm() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut s = mole_scanning(t0);
        let opts = MoleOpts::default();
        // While the dry-run runs the button neither arms nor cleans.
        for n in [1, 2, 3] {
            assert_eq!(cleans(&s.apply(Event::Click(Hit::MoleGo), ms(n))), 0);
            assert!(!s.cleaner().unwrap().armed());
        }
        // A preview that failed, or one for other options: still nothing.
        let system = MoleOpts {
            system: true,
            ..opts
        };
        s.apply(
            Event::MolePreviewed {
                opts: system,
                ok: true,
            },
            ms(5),
        );
        assert_eq!(s.mole_phase(), MolePhase::Scanning(opts), "not this run's");
        s.apply(Event::MolePreviewed { opts, ok: false }, ms(6));
        assert_eq!(s.mole_phase(), MolePhase::Previewed { opts, ok: false });
        for n in [7, 8, 9] {
            assert_eq!(cleans(&s.apply(Event::Click(Hit::MoleGo), ms(n))), 0);
            assert!(!s.cleaner().unwrap().armed());
        }
        // "Pratinjau lagi" is the way on: an option change previews again.
        assert_eq!(
            s.apply(Event::Click(Hit::MoleOpt(MoleOpt::GameMedia)), ms(10)),
            vec![Effect::MolePreview(MoleOpts {
                game_media: true,
                ..opts
            })]
        );
        let opts = s.mole_opts();
        assert!(
            opts.game_media && !opts.system,
            "admin is never ticked by itself"
        );
        s.apply(Event::MolePreviewed { opts, ok: true }, ms(20));
        // The first click arms ("Yakin? Hapus permanen"), never cleans.
        assert!(s.apply(Event::Click(Hit::MoleGo), ms(30)).is_empty());
        assert!(s.cleaner().unwrap().armed());
        assert_eq!(s.next_deadline(), Some(ms(30) + CLEAN_CONFIRM));
        assert_eq!(cleans(&s.apply(Event::Click(Hit::Body), ms(35))), 0);
        assert!(!s.cleaner().unwrap().armed());
        // Any other click disarms it; so does an option, which also
        // throws the preview away.
        for other in [Hit::Body, Hit::Strip, Hit::MoleProtect, Hit::MoleShowLog] {
            s.apply(Event::Click(Hit::MoleGo), ms(40));
            assert!(s.cleaner().unwrap().armed());
            assert_eq!(cleans(&s.apply(Event::Click(other.clone()), ms(41))), 0);
            assert!(!s.cleaner().unwrap().armed(), "{other:?}");
            // The next click arms again; it never cleans.
            assert_eq!(cleans(&s.apply(Event::Click(Hit::MoleGo), ms(42))), 0);
            s.apply(Event::Click(Hit::Body), ms(43));
            if s.cleaner().unwrap().mole_log {
                s.apply(Event::Click(Hit::MoleShowLog), ms(44));
            }
        }
        // The timeout disarms it.
        s.apply(Event::Click(Hit::MoleGo), ms(100));
        s.apply(Event::Tick, ms(100) + CLEAN_CONFIRM);
        assert!(!s.cleaner().unwrap().armed());
        assert_eq!(
            cleans(&s.apply(Event::Click(Hit::MoleGo), ms(100) + CLEAN_CONFIRM)),
            0
        );
        s.apply(Event::Click(Hit::Body), ms(5000));
        // An option ticked while armed: disarmed, a new dry-run, no clean.
        s.apply(Event::Click(Hit::MoleGo), ms(5100));
        let effects = s.apply(Event::Click(Hit::MoleOpt(MoleOpt::System)), ms(5200));
        let both = MoleOpts {
            system: true,
            game_media: true,
        };
        assert_eq!(effects, vec![Effect::MolePreview(both)]);
        assert!(!s.cleaner().unwrap().armed());
        assert_eq!(cleans(&s.apply(Event::Click(Hit::MoleGo), ms(5300))), 0);
        assert_eq!(cleans(&s.apply(Event::Click(Hit::MoleGo), ms(5400))), 0);
        // Its preview done, two clicks inside CLEAN_CONFIRM clean once,
        // with the previewed options.
        s.apply(
            Event::MolePreviewed {
                opts: both,
                ok: true,
            },
            ms(9000),
        );
        assert!(s.apply(Event::Click(Hit::MoleGo), ms(9100)).is_empty());
        assert_eq!(
            s.apply(Event::Click(Hit::MoleGo), ms(9200)),
            vec![Effect::MoleClean(both)]
        );
        assert_eq!(s.mole_phase(), MolePhase::Running);
        // While it runs: no second clean, no options, no mode switch, and
        // the own mode's button waits too.
        for hit in [
            Hit::MoleGo,
            Hit::MoleGo,
            Hit::MoleOpt(MoleOpt::GameMedia),
            Hit::CleanMode(CleanMode::Own),
            Hit::MoleProtect,
        ] {
            assert!(
                s.apply(Event::Click(hit.clone()), ms(9300)).is_empty(),
                "{hit:?}"
            );
        }
        assert_eq!(s.mole_opts(), both);
        // The panel may close: the clean goes on (no stop), and the
        // cleaner reopens on it.
        assert!(s.apply(Event::Hover(false), ms(9400)).is_empty());
        assert_eq!(s.mole_phase(), MolePhase::Running);
        s.apply(Event::Hover(true), ms(9500));
        assert!(s.apply(Event::Click(Hit::SystemClean), ms(9600)).is_empty());
        assert_eq!(s.cleaner().unwrap().mode, CleanMode::Mole);
        s.apply(Event::MoleFinished { ok: true }, ms(20_000));
        assert_eq!(s.mole_phase(), MolePhase::Finished { ok: true });
        // Afterwards the button previews again; it never cleans from here.
        assert_eq!(
            s.apply(Event::Click(Hit::MoleGo), ms(20_100)),
            vec![Effect::MolePreview(both)]
        );
        assert_eq!(cleans(&s.apply(Event::Click(Hit::MoleGo), ms(20_200))), 0);
    }

    /// A dry-run that finished well, for the default options.
    fn mole_previewed(now: Instant) -> IslandState {
        let mut s = mole_scanning(now);
        s.apply(
            Event::MolePreviewed {
                opts: MoleOpts::default(),
                ok: true,
            },
            now,
        );
        assert_eq!(
            s.mole_phase(),
            MolePhase::Previewed {
                opts: MoleOpts::default(),
                ok: true
            }
        );
        s
    }

    /// The confirmed Mole clean runs.
    fn mole_running(now: Instant) -> IslandState {
        let ms = |n: u64| now + Duration::from_millis(n);
        let mut s = mole_previewed(now);
        assert!(s.apply(Event::Click(Hit::MoleGo), ms(1)).is_empty());
        assert_eq!(cleans(&s.apply(Event::Click(Hit::MoleGo), ms(2))), 1);
        assert_eq!(s.mole_phase(), MolePhase::Running);
        s
    }

    /// Effects that start, stop or ask for a scan, a detect or a preview.
    fn scans(effects: &[Effect]) -> usize {
        effects
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    Effect::OpenCleaner
                        | Effect::MoleDetect
                        | Effect::MolePreview(_)
                        | Effect::MoleStopPreview
                )
            })
            .count()
    }

    #[test]
    fn a_mole_preview_goes_on_when_the_panel_closes_and_stops_with_back() {
        let t0 = Instant::now();
        let mut s = mole_scanning(t0);
        // The panel closes: the dry-run is not stopped, the cleaner kept.
        assert!(leave(&mut s, t0).is_empty());
        assert_eq!(s.mole_phase(), MolePhase::Scanning(MoleOpts::default()));
        assert!(s.cleaner_kept());
        // Its answer arrives with the panel shut: a preview.
        s.apply(
            Event::MolePreviewed {
                opts: MoleOpts::default(),
                ok: true,
            },
            t0,
        );
        assert!(matches!(s.mole_phase(), MolePhase::Previewed { ok: true, .. }));
        // The same cleaner is there on the next hover, nothing asked again.
        assert!(s.apply(Event::Hover(true), t0).is_empty());
        assert_eq!(s.cleaner().unwrap().mode, CleanMode::Mole);
        // Back stops a preview that runs, as it always did.
        let mut s = mole_scanning(t0);
        assert_eq!(
            s.apply(Event::Click(Hit::CleanBack), t0),
            vec![Effect::MoleStopPreview]
        );
        assert_eq!(s.mole_phase(), MolePhase::Unknown);
        assert!(!s.cleaner_kept());
        // Its late answer is not a preview.
        s.apply(
            Event::MolePreviewed {
                opts: MoleOpts::default(),
                ok: true,
            },
            t0,
        );
        assert_eq!(s.mole_phase(), MolePhase::Unknown);
        // Back on a finished preview forgets it; the next cleaner looks anew
        // (the old arming is gone).
        let mut s = mole_previewed(t0);
        s.apply(Event::Click(Hit::MoleGo), t0);
        assert!(s.apply(Event::Click(Hit::CleanBack), t0).is_empty());
        assert_eq!(s.mole_phase(), MolePhase::Unknown);
        assert_eq!(
            s.apply(Event::Click(Hit::SystemClean), t0),
            vec![Effect::MoleDetect]
        );
        assert!(!s.cleaner().unwrap().armed());
        assert_eq!(cleans(&s.apply(Event::Click(Hit::MoleGo), t0)), 0);
    }

    /// Every state the cleaner can show, each set up at `t0`.
    fn cleaner_states(t0: Instant) -> Vec<(&'static str, IslandState)> {
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut armed = cleaner_open(t0);
        armed.apply(Event::Click(Hit::CleanGo), ms(10));
        assert!(armed.cleaner().unwrap().armed());
        let mut finished = mole_running(t0);
        finished.apply(Event::MoleFinished { ok: true }, ms(100));
        assert_eq!(finished.mole_phase(), MolePhase::Finished { ok: true });
        vec![
            ("own", cleaner_open(t0)),
            ("own armed", armed),
            ("mole scanning", mole_scanning(t0)),
            ("mole previewed", mole_previewed(t0)),
            ("mole running", mole_running(t0)),
            ("mole finished", finished),
        ]
    }

    #[test]
    fn the_wheel_flick_and_dock_never_leave_the_cleaner() {
        let t0 = Instant::now();
        let at = t0 + Duration::from_millis(200);
        for (name, mut s) in cleaner_states(t0) {
            let armed = s.cleaner().unwrap().armed();
            let mode = s.cleaner().unwrap().mode;
            let events = [
                Event::Wheel(-120),
                Event::Wheel(120),
                Event::Wheel(-360),
                Event::Wheel(-60),
                Event::Wheel(-60),
                Event::PageFlick { next: true },
                Event::PageFlick { next: false },
                // A click disarms the button, like any click but its own.
                Event::Click(Hit::PanelPage(Page::Devices)),
                Event::Click(Hit::PanelPage(Page::Calendar)),
            ];
            for (i, event) in events.into_iter().enumerate() {
                let effects = s.apply(event, at);
                assert_eq!(s.view(), View::Panel(Page::System), "{name}");
                assert!(s.cleaner().is_some(), "{name}");
                assert_eq!(s.cleaner().unwrap().mode, mode, "{name}");
                assert!(effects.is_empty(), "{name}: {effects:?}");
                if i < 7 {
                    assert_eq!(s.cleaner().unwrap().armed(), armed, "{name}");
                }
            }
            // Nothing was saved up: two half notches after Back are no turn.
            s.apply(Event::Click(Hit::CleanBack), at);
            s.apply(Event::Wheel(-60), at);
            assert_eq!(s.view(), View::Panel(Page::System), "{name}");
        }
        // The plain System page still turns pages, by the wheel, a flick
        // and the dock.
        let mut s = st();
        open_on(&mut s, Page::System, t0);
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Devices));
        s.apply(Event::PageFlick { next: false }, t0);
        assert_eq!(s.view(), View::Panel(Page::System));
        s.apply(Event::Click(Hit::PanelPage(Page::Cli)), t0);
        assert_eq!(s.view(), View::Panel(Page::Cli));
    }

    #[test]
    fn the_mole_log_scrolls_with_the_wheel_without_turning_the_page() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut s = mole_running(t0);
        assert_eq!(s.mole_log_scroll(), 0);
        let scroll = |s: &mut IslandState, lines: i32, max: usize, at: u64| {
            s.apply(Event::MoleLogScroll { lines, max }, ms(at));
            s.mole_log_scroll()
        };
        // Up to older lines, clamped at both ends; the page never turns.
        assert_eq!(scroll(&mut s, 3, 10, 10), 3);
        assert_eq!(scroll(&mut s, 20, 10, 11), 10);
        assert_eq!(scroll(&mut s, -4, 10, 12), 6);
        assert_eq!(scroll(&mut s, -50, 10, 13), 0);
        assert_eq!(s.view(), View::Panel(Page::System));
        // A log that fits (max 0) does nothing.
        assert_eq!(scroll(&mut s, 5, 0, 14), 0);
        // New lines while scrolled keep the view; at the newest they follow.
        s.apply(Event::MoleLogLines(4), ms(15));
        assert_eq!(s.mole_log_scroll(), 0);
        scroll(&mut s, 5, 10, 16);
        s.apply(Event::MoleLogLines(4), ms(17));
        assert_eq!(s.mole_log_scroll(), 9);
        // Shut, the log is not scrolled; the offset stays for the return.
        leave(&mut s, ms(18));
        assert_eq!(scroll(&mut s, -3, 10, 19), 9);
        s.apply(Event::Hover(true), ms(20));
        assert_eq!(scroll(&mut s, -3, 10, 21), 6);
        // Another page shows no log to scroll.
        s.apply(Event::Click(Hit::Shortcut(Shortcut::Go(Page::Clipboard))), ms(22));
        assert_eq!(scroll(&mut s, -3, 10, 23), 6);
        s.apply(Event::Click(Hit::Shortcut(Shortcut::Go(Page::System))), ms(24));
        // A new preview (after the run) starts at the newest again.
        s.apply(Event::MoleFinished { ok: true }, ms(25));
        assert_eq!(s.mole_log_scroll(), 6);
        assert_eq!(
            s.apply(Event::Click(Hit::MoleGo), ms(26)),
            vec![Effect::MolePreview(MoleOpts::default())]
        );
        assert_eq!(s.mole_log_scroll(), 0);
        // The preview's rows show no log: nothing to scroll until it is
        // asked for, and hiding it again starts at the newest.
        s.apply(
            Event::MolePreviewed {
                opts: MoleOpts::default(),
                ok: true,
            },
            ms(27),
        );
        assert_eq!(scroll(&mut s, 3, 10, 28), 0);
        s.apply(Event::Click(Hit::MoleShowLog), ms(29));
        assert!(s.cleaner().unwrap().mole_log);
        assert_eq!(scroll(&mut s, 3, 10, 30), 3);
        s.apply(Event::Click(Hit::MoleShowLog), ms(31));
        assert_eq!(s.mole_log_scroll(), 0);
        // A new run starts at the newest.
        s.apply(Event::Click(Hit::MoleShowLog), ms(32));
        scroll(&mut s, 3, 10, 33);
        s.apply(Event::Click(Hit::MoleGo), ms(34));
        assert_eq!(s.mole_log_scroll(), 3, "the log was shown, the click armed");
        s.apply(Event::Click(Hit::MoleGo), ms(35));
        assert_eq!(s.mole_phase(), MolePhase::Running);
        assert_eq!(s.mole_log_scroll(), 0);
        // The own mode has no Mole log.
        let mut own = cleaner_open(t0);
        own.apply(
            Event::MoleLogScroll { lines: 3, max: 10 },
            t0,
        );
        assert_eq!(own.mole_log_scroll(), 0);
        // The cleaner ending starts it at the newest.
        scroll(&mut s, 3, 10, 36);
        s.apply(Event::Click(Hit::CleanBack), ms(37));
        assert_eq!(s.mole_log_scroll(), 0);
    }

    #[test]
    fn a_closed_cleaner_is_kept_as_it_was_and_looks_again_only_when_stale() {
        use crate::clean::CleanCat;
        let t0 = Instant::now();
        let fresh = t0 + CLEAN_SCAN_STALE - secs(1);
        let stale = t0 + CLEAN_SCAN_STALE + secs(1);
        // Own: the ticks stay, an armed button is disarmed, nothing asked.
        {
            let mut s = cleaner_open(t0);
            s.apply(Event::Click(Hit::CleanToggle(CleanCat::DevCache)), t0);
            let picked = s.cleaner().unwrap().picked();
            s.apply(Event::Click(Hit::CleanGo), t0 + secs(1));
            assert!(s.cleaner().unwrap().armed());
            let effects = leave(&mut s, t0 + secs(2));
            assert!(effects.is_empty(), "{effects:?}");
            assert!(!s.panel_is_open());
            let c = *s.cleaner().expect("kept");
            assert_eq!((c.mode, c.picked(), c.armed()), (CleanMode::Own, picked, false));
            assert_eq!(s.next_deadline(), None);
            // The pointer comes back soon: the same cleaner, nothing asked.
            assert!(s.apply(Event::Hover(true), fresh).is_empty());
            assert_eq!(s.view(), View::Panel(Page::System));
            assert_eq!(s.cleaner().unwrap().picked(), c.picked());
            // A long time later: one scan, once.
            leave(&mut s, fresh);
            let effects = s.apply(Event::Hover(true), stale);
            assert_eq!(effects, vec![Effect::OpenCleaner]);
            leave(&mut s, stale);
            assert!(s.apply(Event::Hover(true), stale + secs(1)).is_empty());
        }
        // A clean that runs is not scanned over, however old.
        let mut s = cleaner_open(t0);
        s.apply(Event::Click(Hit::CleanGo), t0 + secs(1));
        s.apply(Event::Click(Hit::CleanGo), t0 + secs(2));
        assert!(s.clean_busy());
        leave(&mut s, t0 + secs(3));
        assert!(s.apply(Event::Hover(true), stale).is_empty());
        // Mole, previewed: the mode, the log and the options stay.
        let mut s = mole_previewed(t0);
        s.apply(Event::Click(Hit::MoleOpt(MoleOpt::GameMedia)), t0);
        let opts = s.mole_opts();
        s.apply(Event::MolePreviewed { opts, ok: true }, t0);
        s.apply(Event::Click(Hit::MoleShowLog), t0);
        s.apply(Event::Click(Hit::MoleGo), t0 + secs(1));
        assert!(!leave(&mut s, t0 + secs(2)).contains(&Effect::MoleStopPreview));
        let c = *s.cleaner().expect("kept");
        assert!(c.mole_log && !c.armed());
        assert_eq!(c.mode, CleanMode::Mole);
        assert_eq!(s.mole_phase(), MolePhase::Previewed { opts, ok: true });
        assert!(s.apply(Event::Hover(true), fresh).is_empty());
        leave(&mut s, fresh);
        // Stale: one new preview with the options ticked now.
        let effects = s.apply(Event::Hover(true), stale);
        assert_eq!(effects, vec![Effect::MolePreview(opts)]);
        assert_eq!(s.mole_phase(), MolePhase::Scanning(opts));
        // A preview or a clean that runs is left alone however old.
        leave(&mut s, stale);
        assert!(s.apply(Event::Hover(true), stale + mins(30)).is_empty());
        let mut s = mole_running(t0);
        leave(&mut s, t0 + secs(3));
        assert!(s.apply(Event::Hover(true), stale + mins(30)).is_empty());
        // Not installed: the card stays; looked for again only when stale.
        let mut s = mole_scanning(t0);
        s.apply(Event::Click(Hit::CleanBack), t0);
        s.apply(Event::Click(Hit::SystemClean), t0);
        s.apply(Event::MoleFound(false), t0);
        assert_eq!(s.mole_phase(), MolePhase::Missing);
        leave(&mut s, t0);
        assert!(s.apply(Event::Hover(true), fresh).is_empty());
        leave(&mut s, fresh);
        assert_eq!(s.apply(Event::Hover(true), stale), vec![Effect::MoleDetect]);
    }

    #[test]
    fn jumping_to_another_page_keeps_the_cleaner_and_comes_back_to_it() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        for (name, mut s) in cleaner_states(t0) {
            // A finished clean's result was seen: leaving the System page
            // ends it (below).
            if name == "mole finished" {
                s.apply(Event::ClipHotkey, ms(300));
                assert_eq!(s.page(), Page::Clipboard);
                assert!(!s.cleaner_kept());
                continue;
            }
            let mode = s.cleaner().unwrap().mode;
            let phase = s.mole_phase();
            // The Clipboard hotkey.
            let effects = s.apply(Event::ClipHotkey, ms(300));
            assert_eq!(s.page(), Page::Clipboard, "{name}");
            assert_eq!(scans(&effects), 0, "{name}: {effects:?}");
            assert!(s.cleaner_kept() && s.cleaner().is_none(), "{name}");
            assert_eq!(s.mole_phase(), phase, "{name}");
            // Back on System: the same cleaner, nothing asked.
            let effects = s.apply(Event::Click(Hit::Shortcut(Shortcut::Go(Page::System))), ms(400));
            assert_eq!(scans(&effects), 0, "{name}: {effects:?}");
            assert_eq!(s.cleaner().unwrap().mode, mode, "{name}");
            assert_eq!(s.mole_phase(), phase, "{name}");
            // The quick search over it, then its back button.
            s.apply(Event::SearchHotkey, ms(500));
            assert_eq!(s.view(), View::Panel(Page::Search), "{name}");
            assert!(s.cleaner_kept() && s.cleaner().is_none(), "{name}");
            let effects = s.apply(Event::Click(Hit::SearchBack), ms(600));
            assert_eq!(scans(&effects), 0, "{name}: {effects:?}");
            assert_eq!(s.view(), View::Panel(Page::System), "{name}");
            assert_eq!(s.cleaner().unwrap().mode, mode, "{name}");
            assert_eq!(s.mole_phase(), phase, "{name}");
        }
    }

    #[test]
    fn the_cleaner_is_on_the_panel_only_while_the_page_is_system() {
        use crate::ui::geometry::{ShapeKind, panel_kind};
        let t0 = Instant::now();
        let mut s = cleaner_open(t0);
        s.apply(Event::Click(Hit::Shortcut(Shortcut::Go(Page::Clipboard))), t0);
        // Kept, but nothing of it shows: the panel is the page's own size.
        assert!(s.cleaner_kept());
        assert!(s.cleaner().is_none());
        let shown = s.shown_panel().expect("the panel shows");
        assert!(shown.cleaner.is_none());
        assert_eq!(
            panel_kind(s.page(), s.cli_tall(), s.cleaner().is_some(), false),
            ShapeKind::Panel
        );
        s.apply(Event::Click(Hit::Shortcut(Shortcut::Go(Page::System))), t0);
        assert_eq!(
            panel_kind(s.page(), s.cli_tall(), s.cleaner().is_some(), false),
            ShapeKind::PanelClean
        );
        // The panel shut on System: the cleaner is still the System page's.
        leave(&mut s, t0);
        assert!(s.cleaner().is_some());
    }

    #[test]
    fn a_clean_that_ended_while_closed_keeps_the_cleaner_until_its_result_was_seen() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        // Own mode: the clean runs, the panel closes, the clean ends.
        let mut s = cleaner_open(t0);
        s.apply(Event::Click(Hit::CleanGo), ms(10));
        s.apply(Event::Click(Hit::CleanGo), ms(20));
        assert!(s.clean_busy());
        leave(&mut s, ms(30));
        // The rescan is asked for at once, panel shut or not.
        assert_eq!(
            s.apply(Event::CleanFinished, ms(5000)),
            vec![Effect::OpenCleaner]
        );
        assert!(!s.clean_busy());
        assert!(s.cleaner_kept());
        s.apply(Event::Tick, ms(6000));
        assert!(s.cleaner_kept());
        // Opened, it shows the result (and the fresh scan is not repeated).
        assert!(s.apply(Event::Hover(true), ms(7000)).is_empty());
        assert!(s.cleaner().is_some());
        // Seen once: closing it ends the cleaner.
        leave(&mut s, ms(8000));
        assert!(!s.cleaner_kept());
        s.apply(Event::Hover(true), ms(9000));
        assert_eq!(s.view(), View::Panel(Page::System));
        assert!(s.cleaner().is_none(), "the plain System page");
        // "Bersihkan" over the sizes the app still has asks for nothing.
        assert!(s.apply(Event::Click(Hit::SystemClean), ms(9500)).is_empty());
        assert!(s.cleaner().is_some());
        // A clean that ends while the cleaner shows: seen at once.
        s.apply(Event::Click(Hit::CleanGo), ms(10_000));
        s.apply(Event::Click(Hit::CleanGo), ms(10_100));
        assert_eq!(
            s.apply(Event::CleanFinished, ms(11_000)),
            vec![Effect::OpenCleaner]
        );
        assert!(s.cleaner().is_some());
        leave(&mut s, ms(12_000));
        assert!(!s.cleaner_kept());
        // Another clean started again keeps the mark off until it ends.
        s.apply(Event::Hover(true), ms(13_000));
        s.apply(Event::Click(Hit::SystemClean), ms(13_100));
        s.apply(Event::Click(Hit::CleanGo), ms(13_200));
        s.apply(Event::Click(Hit::CleanGo), ms(13_300));
        s.apply(Event::Click(Hit::CleanGo), ms(14_000));
        leave(&mut s, ms(15_000));
        assert!(s.cleaner_kept(), "a clean still runs");

        // Mole: the clean ends with the panel shut.
        let mut s = mole_running(t0);
        leave(&mut s, ms(10));
        assert!(s.apply(Event::MoleFinished { ok: true }, ms(20)).is_empty());
        assert!(s.cleaner_kept());
        assert!(s.apply(Event::Hover(true), ms(30)).is_empty());
        assert_eq!(s.mole_phase(), MolePhase::Finished { ok: true });
        assert_eq!(s.cleaner().unwrap().mode, CleanMode::Mole);
        // Seen: it goes with the close, and a finished clean needs no stop.
        let effects = leave(&mut s, ms(40));
        assert!(effects.is_empty(), "{effects:?}");
        assert!(!s.cleaner_kept());
        assert_eq!(s.mole_phase(), MolePhase::Finished { ok: true });
        s.apply(Event::Hover(true), ms(50));
        assert!(s.cleaner().is_none(), "the plain System page");
        // The next "Bersihkan" looks for Mole anew, not at the old result.
        assert_eq!(
            s.apply(Event::Click(Hit::SystemClean), ms(60)),
            vec![Effect::MoleDetect]
        );
        assert_eq!(s.mole_phase(), MolePhase::Detecting);

        // A result covered by its notice is not seen until it shows.
        let mut s = mole_running(t0);
        s.apply(Event::Notice(mole_notice(NoticeKind::MoleDone)), ms(10));
        s.apply(Event::MoleFinished { ok: true }, ms(11));
        assert!(matches!(s.view(), View::Notice(_)));
        leave(&mut s, ms(12));
        s.apply(Event::Tick, t0 + NOTICE_DURATION + secs(1));
        assert!(s.cleaner_kept(), "never seen");
        s.apply(Event::Hover(true), t0 + secs(20));
        assert!(s.cleaner().is_some());
        leave(&mut s, t0 + secs(21));
        assert!(!s.cleaner_kept());

        // A cleaner that only scanned or previewed survives any number of
        // closes, until Back.
        for mut s in [cleaner_open(t0), mole_previewed(t0)] {
            for i in 1..=4u64 {
                leave(&mut s, t0 + secs(i));
                assert!(s.cleaner_kept());
                s.apply(Event::Hover(true), t0 + secs(i) + Duration::from_millis(500));
                assert!(s.cleaner().is_some());
            }
            s.apply(Event::Click(Hit::CleanBack), t0 + secs(10));
            assert!(!s.cleaner_kept());
        }
    }

    #[test]
    fn a_mole_notice_over_a_kept_cleaner_asks_for_one_detect_at_most() {
        let t0 = Instant::now();
        // An own cleaner kept shut; Mole's sticky failure is clicked.
        let mut s = cleaner_open(t0);
        leave(&mut s, t0);
        let failed = mole_notice(NoticeKind::MoleFailed);
        s.apply(Event::Notice(failed.clone()), t0);
        assert_eq!(s.view(), View::Notice(failed));
        s.apply(Event::Click(Hit::Body), t0);
        let effects = s.apply(Event::Hover(true), t0);
        assert_eq!(effects, vec![Effect::MoleDetect]);
        assert_eq!(s.view(), View::Panel(Page::System));
        assert_eq!(s.cleaner().unwrap().mode, CleanMode::Mole);
        assert_eq!(s.mole_phase(), MolePhase::Detecting);
    }

    #[test]
    fn a_hidden_system_page_holds_while_the_cleaner_is_kept() {
        let t0 = Instant::now();
        let open_system = |t0: Instant| {
            let mut s = st();
            let mut pages = PanelPages::default();
            pages.toggle(Page::System);
            s.apply(Event::PanelPages(pages), t0);
            s.apply(Event::Hover(true), t0);
            // Its tile or button opens it for this visit.
            s.apply(Event::Click(Hit::Shortcut(Shortcut::Go(Page::System))), t0);
            assert_eq!(s.view(), View::Panel(Page::System));
            s
        };
        // Without a cleaner it still moves off on close.
        let mut s = open_system(t0);
        leave(&mut s, t0);
        assert_ne!(s.page(), Page::System);
        // With one open it keeps its place.
        let mut s = open_system(t0);
        s.apply(Event::Click(Hit::SystemClean), t0);
        leave(&mut s, t0);
        assert_eq!(s.page(), Page::System);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::System));
        assert!(s.cleaner().is_some());
        // Back, and the next close moves off it.
        s.apply(Event::Click(Hit::CleanBack), t0);
        leave(&mut s, t0);
        assert_ne!(s.page(), Page::System);
    }

    fn mole_notice(kind: NoticeKind) -> Notice {
        Notice {
            key: "mole".into(),
            source: "Bersihkan".into(),
            title: "Mole".into(),
            body: String::new(),
            kind,
        }
    }

    #[test]
    fn mole_notices_open_its_log() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        // A finished clean with the panel shut: the notice is temporary.
        let mut s = mole_scanning(t0);
        s.apply(
            Event::MolePreviewed {
                opts: MoleOpts::default(),
                ok: true,
            },
            t0,
        );
        s.apply(Event::Click(Hit::MoleGo), ms(1));
        s.apply(Event::Click(Hit::MoleGo), ms(2));
        leave(&mut s, ms(3));
        s.apply(Event::MoleFinished { ok: true }, ms(4));
        let done = mole_notice(NoticeKind::MoleDone);
        s.apply(Event::Notice(done.clone()), ms(4));
        assert_eq!(s.view(), View::Notice(done));
        assert_eq!(s.next_deadline(), Some(ms(4) + NOTICE_DURATION));
        // Its click opens the cleaner on Mole's log, the result kept.
        assert!(s.apply(Event::Click(Hit::Body), ms(5)).is_empty());
        assert!(s.apply(Event::Hover(true), ms(6)).is_empty());
        assert_eq!(s.view(), View::Panel(Page::System));
        assert_eq!(s.cleaner().unwrap().mode, CleanMode::Mole);
        assert_eq!(s.mole_phase(), MolePhase::Finished { ok: true });
        // A failed one stays until clicked (sticky), and opens the log too.
        let mut s = st();
        let failed = mole_notice(NoticeKind::MoleFailed);
        s.apply(Event::Notice(failed.clone()), t0);
        assert_eq!(s.view(), View::Notice(failed.clone()));
        assert_eq!(s.next_deadline(), None);
        s.apply(Event::Notice(failed.clone()), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.waiting_strip(), Some(&failed), "one at a time");
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::System));
        assert_eq!(s.cleaner().unwrap().mode, CleanMode::Mole);
        assert_eq!(s.waiting_strip(), None);
    }

    #[test]
    fn a_go_tile_switches_the_page_without_collapsing() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Shortcuts, t0);
        for page in [Page::Shelf, Page::Calendar, Page::Cli, Page::Mixer] {
            let effects = s.apply(Event::Click(Hit::Shortcut(Shortcut::Go(page))), t0);
            // The new page's own refresh may come; never a shortcut run.
            assert!(
                effects
                    .iter()
                    .all(|e| matches!(e, Effect::RefreshCalendar { .. })),
                "{page:?}: {effects:?}"
            );
            assert_eq!(s.view(), View::Panel(page), "no collapse");
        }
    }

    #[test]
    fn a_go_tile_opens_a_page_switched_off_for_that_visit_only() {
        let t0 = Instant::now();
        let mut s = st();
        let mut pages = PanelPages::default();
        pages.toggle(Page::Notes);
        s.apply(Event::PanelPages(pages), t0);
        open_on(&mut s, Page::Shortcuts, t0);
        let effects = s.apply(Event::Click(Hit::Shortcut(Shortcut::Go(Page::Notes))), t0);
        assert!(effects.is_empty(), "{effects:?}");
        assert_eq!(s.view(), View::Panel(Page::Notes));
        // The click lingers the panel; once that has run out and the
        // pointer is away it closes, and the next visit starts on a page
        // that is on.
        let later = t0 + ACTIVITY_LINGER + Duration::from_secs(1);
        s.apply(Event::Hover(false), later);
        s.apply(Event::Hover(true), later);
        assert_eq!(s.view(), View::Panel(Page::Media));
    }

    #[test]
    fn start_page_is_the_first_shown_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PanelPages(PanelPages::fresh()), t0);
        s.show_first_page();
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
    }

    #[test]
    fn start_page_with_the_default_list_is_calendar() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PanelPages(PanelPages::default()), t0);
        s.show_first_page();
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn search_returns_to_the_first_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PanelPages(PanelPages::fresh()), t0);
        s.show_first_page();
        assert_eq!(s.search_prev, Page::Shortcuts);
    }

    #[test]
    fn a_tile_for_a_hidden_page_still_opens_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PanelPages(PanelPages::fresh()), t0);
        s.show_first_page();
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
        let effects = s.apply(Event::Click(Hit::Shortcut(Shortcut::Go(Page::Mixer))), t0);
        assert!(effects.is_empty(), "{effects:?}");
        assert_eq!(s.page(), Page::Mixer);
    }

    #[test]
    fn the_clipboard_tile_opens_the_clipboard_page() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Shortcuts, t0);
        let effects = s.apply(Event::Click(Hit::Shortcut(Shortcut::Clipboard)), t0);
        // No Win+V, no collapse: the island's own page.
        assert_eq!(effects, vec![]);
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        // The page sits between Mixer and the shelf, then Sistem, Perangkat
        // and CLI.
        s.apply(Event::Wheel(120), t0);
        assert_eq!(s.view(), View::Panel(Page::Mixer));
        s.apply(Event::Wheel(-240), t0);
        assert_eq!(s.view(), View::Panel(Page::Notifications));
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::System));
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Devices));
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Cli));
    }

    #[test]
    fn clipboard_hits_act_only_on_their_page() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        for hit in [
            Hit::ClipSearch,
            Hit::ClipCard(1),
            Hit::ClipDelete(1),
            Hit::ClipClear,
        ] {
            assert_eq!(s.apply(Event::Click(hit), t0), vec![]);
        }
        assert!(!s.clip_armed());
        open_on(&mut s, Page::Clipboard, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::ClipSearch), t0),
            vec![Effect::FocusClipSearch]
        );
        let cases = [
            (Hit::ClipCard(3), ClipAction::Copy(3)),
            (Hit::ClipPin(3), ClipAction::TogglePin(3)),
            (Hit::ClipPlain(3), ClipAction::CopyPlain(3)),
            (Hit::ClipDelete(3), ClipAction::Delete(3)),
        ];
        for (hit, action) in cases {
            assert_eq!(s.apply(Event::Click(hit), t0), vec![Effect::Clip(action)]);
        }
    }

    #[test]
    fn clip_hapus_semua_arms_then_clears_on_a_second_click_inside_the_confirm_time() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        assert!(!s.clip_armed());
        // The first click only arms: no effect, a deadline on the one timer.
        assert_eq!(s.apply(Event::Click(Hit::ClipClear), t0), vec![]);
        assert!(s.clip_armed());
        assert_eq!(s.next_deadline(), Some(t0 + CLEAN_CONFIRM));
        // A second one inside it clears, and disarms.
        assert_eq!(
            s.apply(Event::Click(Hit::ClipClear), ms(1000)),
            vec![Effect::Clip(ClipAction::ClearUnpinned)]
        );
        assert!(!s.clip_armed());
        // Armed and left alone, it turns back when the time is up.
        s.apply(Event::Click(Hit::ClipClear), ms(2000));
        assert!(s.clip_armed());
        s.apply(
            Event::Tick,
            ms(2000) + CLEAN_CONFIRM + Duration::from_millis(1),
        );
        assert!(!s.clip_armed(), "expired");
        // A click after it expired arms again instead of clearing.
        let late = ms(2000) + CLEAN_CONFIRM + Duration::from_millis(5);
        assert_eq!(s.apply(Event::Click(Hit::ClipClear), late), vec![]);
        assert!(s.clip_armed());
    }

    #[test]
    fn clip_hapus_semua_disarms_on_any_other_click_a_page_change_and_the_panel_closing() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::Click(Hit::ClipClear), t0);
        assert!(s.clip_armed());
        // Another control of the page: it acts and the first click is spent.
        assert_eq!(
            s.apply(Event::Click(Hit::ClipSearch), t0),
            vec![Effect::FocusClipSearch]
        );
        assert!(!s.clip_armed());
        // A page change.
        s.apply(Event::Click(Hit::ClipClear), t0);
        assert!(s.clip_armed());
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Notifications));
        assert!(!s.clip_armed());
        // The panel closing.
        s.apply(Event::Wheel(120), t0);
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        s.apply(Event::Click(Hit::ClipClear), t0);
        assert!(s.clip_armed());
        s.apply(Event::Hover(false), t0);
        let later = t0 + ACTIVITY_LINGER + Duration::from_millis(1);
        s.apply(Event::Tick, later);
        assert_eq!(s.view(), View::Idle);
        assert!(!s.clip_armed());
    }

    #[test]
    fn the_search_field_holds_the_panel_and_lets_go_with_its_page() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::ClipFocus(true), t0);
        assert_eq!(s.apply(Event::Hover(false), t0), vec![]);
        assert_eq!(
            s.view(),
            View::Panel(Page::Clipboard),
            "held by the keyboard"
        );
        // Enter copied: the panel closes and the keyboard goes back.
        let effects = s.apply(Event::ClipCommit, t0);
        assert_eq!(effects, vec![Effect::ReleaseClipFocus]);
        assert!(!s.clip_focused());
        assert_eq!(s.view(), View::Idle);
        // A page change lets go too.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        s.apply(Event::ClipFocus(true), t0);
        assert_eq!(
            s.apply(Event::Wheel(-120), t0),
            vec![Effect::ReleaseClipFocus]
        );
        assert_eq!(s.view(), View::Panel(Page::Notifications));
    }

    #[test]
    fn hapus_semua_arms_then_clears_on_a_second_click_inside_the_confirm_time() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut s = st();
        open_on(&mut s, Page::Notifications, t0);
        assert!(!s.notif_armed());
        // The first click only arms: no effect, a deadline on the one timer.
        assert_eq!(s.apply(Event::Click(Hit::NotifClear), t0), vec![]);
        assert!(s.notif_armed());
        assert_eq!(s.next_deadline(), Some(t0 + CLEAN_CONFIRM));
        // A second one inside it clears, and disarms.
        assert_eq!(
            s.apply(Event::Click(Hit::NotifClear), ms(1000)),
            vec![Effect::Notif(NotifAction::ClearAll)]
        );
        assert!(!s.notif_armed());
        // Armed and left alone, it turns back when the time is up.
        s.apply(Event::Click(Hit::NotifClear), ms(2000));
        assert!(s.notif_armed());
        s.apply(
            Event::Tick,
            ms(2000) + CLEAN_CONFIRM + Duration::from_millis(1),
        );
        assert!(!s.notif_armed(), "expired");
        // A click after it expired arms again instead of clearing.
        let late = ms(2000) + CLEAN_CONFIRM + Duration::from_millis(5);
        assert_eq!(s.apply(Event::Click(Hit::NotifClear), late), vec![]);
        assert!(s.notif_armed());
    }

    #[test]
    fn hapus_semua_disarms_on_any_other_click_a_page_change_and_the_panel_closing() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notifications, t0);
        s.apply(Event::Click(Hit::NotifClear), t0);
        assert!(s.notif_armed());
        // Another button of the page: it acts and the first click is spent.
        assert_eq!(
            s.apply(Event::Click(Hit::NotifPause), t0),
            vec![Effect::Notif(NotifAction::TogglePause)]
        );
        assert!(!s.notif_armed());
        assert_eq!(
            s.apply(Event::Click(Hit::NotifClear), t0),
            vec![],
            "so the next click only arms again"
        );
        // A page change.
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        assert!(!s.notif_armed());
        // The panel closing (the linger, like the confirm time, is four
        // seconds, so this shows the two end together, not which came first).
        s.apply(Event::Wheel(120), t0);
        s.apply(Event::Click(Hit::NotifClear), t0);
        assert!(s.notif_armed());
        s.apply(Event::Hover(false), t0);
        let later = t0 + ACTIVITY_LINGER + Duration::from_millis(1);
        s.apply(Event::Tick, later);
        assert_eq!(s.view(), View::Idle);
        assert!(!s.notif_armed());
    }

    #[test]
    fn the_notifikasi_buttons_do_nothing_when_the_page_is_not_showing() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Media, t0);
        for hit in [
            Hit::NotifRow(1),
            Hit::NotifOpen(1),
            Hit::NotifMute(1),
            Hit::NotifRemove(1),
            Hit::NotifPause,
            Hit::NotifClear,
            Hit::NotifFocus,
            Hit::NotifSettings,
        ] {
            assert_eq!(s.apply(Event::Click(hit.clone()), t0), vec![], "{hit:?}");
        }
        assert!(!s.notif_armed());
    }

    #[test]
    fn rows_and_buttons_ask_for_their_action_and_the_background_asks_for_the_keyboard() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notifications, t0);
        let fx = |hit: Hit, s: &mut IslandState| s.apply(Event::Click(hit), t0);
        // A row and its Buka both open (mark read, bring the app forward).
        assert_eq!(
            fx(Hit::NotifRow(4), &mut s),
            vec![Effect::Notif(NotifAction::Open(4))]
        );
        assert_eq!(
            fx(Hit::NotifOpen(4), &mut s),
            vec![Effect::Notif(NotifAction::Open(4))]
        );
        assert_eq!(
            fx(Hit::NotifMute(4), &mut s),
            vec![Effect::Notif(NotifAction::Mute(4))]
        );
        assert_eq!(
            fx(Hit::NotifRemove(4), &mut s),
            vec![Effect::Notif(NotifAction::Remove(4))]
        );
        assert_eq!(
            fx(Hit::NotifSettings, &mut s),
            vec![Effect::Notif(NotifAction::OpenSettings)]
        );
        // The background asks to focus the page's input; the island only
        // activates for it when `App` says so (it sends `NotifFocus(true)`).
        assert_eq!(fx(Hit::NotifFocus, &mut s), vec![Effect::FocusNotifInput]);
        assert!(!s.notif_focused());
    }

    #[test]
    fn the_header_settings_button_opens_settings_and_gets_the_panel_out_of_the_way() {
        let t0 = Instant::now();
        // Every page has the button; try a few, each on a fresh open panel.
        for page in [Page::Calendar, Page::Media, Page::Notifications, Page::Cli] {
            let mut s = st();
            open_on(&mut s, page, t0);
            // A click on the page first, so a linger is armed and must end.
            s.apply(Event::Click(Hit::Body), t0);
            let effects = s.apply(Event::Click(Hit::OpenSettings), t0);
            assert_eq!(effects, vec![Effect::OpenSettings], "{page:?}");
            assert!(!s.panel_open(), "{page:?}");
            assert_eq!(s.view(), View::Idle, "{page:?}");
            assert_eq!(s.next_deadline(), None, "no linger left on {page:?}");
        }
    }

    #[test]
    fn the_header_settings_button_does_nothing_outside_the_open_panel() {
        let t0 = Instant::now();
        let mut idle = st();
        assert_eq!(idle.apply(Event::Click(Hit::OpenSettings), t0), vec![]);
        assert_eq!(idle.view(), View::Idle);

        let mut media_view = st();
        media_view.apply(Event::Media(Some(media(true))), t0);
        assert_eq!(media_view.view(), View::MediaCompact);
        assert_eq!(
            media_view.apply(Event::Click(Hit::OpenSettings), t0),
            vec![]
        );
        assert_eq!(media_view.view(), View::MediaCompact);

        let mut pomodoro = st();
        pomodoro.apply(Event::Click(Hit::PomoStartPause), t0);
        assert_eq!(pomodoro.view(), View::PomodoroCompact);
        let before = pomodoro.next_deadline();
        assert_eq!(pomodoro.apply(Event::Click(Hit::OpenSettings), t0), vec![]);
        assert_eq!(pomodoro.view(), View::PomodoroCompact);
        assert_eq!(pomodoro.next_deadline(), before);
    }

    #[test]
    fn the_notifikasi_input_holds_the_panel_and_lets_go_with_its_page_or_a_collapse() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notifications, t0);
        s.apply(Event::NotifFocus(true), t0);
        assert!(s.notif_focused());
        // The pointer leaves: the keyboard still holds the panel open.
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Panel(Page::Notifications));
        // The keyboard going away lets the panel close with the pointer away.
        s.apply(Event::NotifFocus(false), t0);
        assert_eq!(s.view(), View::Idle);
        // A page change lets go (the keyboard goes back to its window).
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Notifications));
        s.apply(Event::NotifFocus(true), t0);
        assert_eq!(
            s.apply(Event::Wheel(-120), t0),
            vec![Effect::ReleaseNotifFocus]
        );
        assert!(!s.notif_focused());
        // Another page's input takes over from it: the search field.
        s.apply(Event::Wheel(120), t0);
        s.apply(Event::NotifFocus(true), t0);
        s.apply(Event::SearchHotkey, t0);
        assert!(!s.notif_focused(), "the quick search has the keyboard now");
    }

    #[test]
    fn the_hotkey_opens_the_page_without_hover_and_closes_it_again() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.apply(Event::ClipHotkey, t0), vec![]);
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        assert!(s.clip_held());
        // Pressed again: closed.
        s.apply(Event::ClipHotkey, t0);
        assert_eq!(s.view(), View::Idle);
        // Not visited in time: closed.
        s.apply(Event::ClipHotkey, t0);
        s.apply(Event::ClipHoldEnd, t0);
        assert_eq!(s.view(), View::Idle);
        // Visited: hover holds it, leaving closes it.
        s.apply(Event::ClipHotkey, t0);
        s.apply(Event::Hover(true), t0);
        assert!(!s.clip_held());
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Idle);
        // Never over a fullscreen app.
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::ClipHotkey, t0);
        assert!(!s.clip_held());
    }

    #[test]
    fn the_devices_hotkey_works_like_the_clipboards_and_the_holds_do_not_mix() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.apply(Event::DevicesHotkey, t0), vec![]);
        assert_eq!(s.view(), View::Panel(Page::Devices));
        assert!(s.devices_held() && s.hotkey_held() && !s.clip_held());
        // Pressed again while it shows: closed.
        s.apply(Event::DevicesHotkey, t0);
        assert_eq!(s.view(), View::Idle);
        assert!(!s.hotkey_held());
        // Not visited in time: closed (the one hold timer ends either).
        s.apply(Event::DevicesHotkey, t0);
        s.apply(Event::ClipHoldEnd, t0);
        assert_eq!(s.view(), View::Idle);
        assert!(!s.devices_held());
        // Visited: hover holds it, leaving closes it.
        s.apply(Event::DevicesHotkey, t0);
        s.apply(Event::Hover(true), t0);
        assert!(!s.devices_held());
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Idle);
        // The other hotkey takes the panel over: one hold, the Clipboard's.
        s.apply(Event::DevicesHotkey, t0);
        s.apply(Event::ClipHotkey, t0);
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        assert!(s.clip_held() && !s.devices_held());
        s.apply(Event::DevicesHotkey, t0);
        assert_eq!(s.view(), View::Panel(Page::Devices));
        assert!(s.devices_held() && !s.clip_held());
        // A page change ends the hold (the pointer comes and turns the page).
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Wheel(-120), t0);
        assert!(!s.hotkey_held());
        s.apply(Event::Hover(false), t0);
        // A tile that collapses the panel ends it too.
        s.apply(Event::DevicesHotkey, t0);
        assert!(s.devices_held());
        s.apply(Event::Click(Hit::DeviceOpen(0)), t0);
        assert!(!s.devices_held());
        // Never over a fullscreen app.
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::DevicesHotkey, t0);
        assert!(!s.devices_held());
    }

    #[test]
    fn the_arrange_hotkey_opens_the_page_held_and_toggles_it() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.apply(Event::ArrangeHotkey, t0), vec![]);
        assert_eq!(s.view(), View::Panel(Page::Arrange));
        assert!(s.hotkey_held());
        // Pressed again while it shows: closed.
        s.apply(Event::ArrangeHotkey, t0);
        assert_eq!(s.view(), View::Idle);
        assert!(!s.hotkey_held());
        // Not visited in time: closed by the shared hold timer.
        s.apply(Event::ArrangeHotkey, t0);
        s.apply(Event::ClipHoldEnd, t0);
        assert_eq!(s.view(), View::Idle);
        // Another page's hotkey takes the panel over.
        s.apply(Event::ArrangeHotkey, t0);
        s.apply(Event::DevicesHotkey, t0);
        assert_eq!(s.view(), View::Panel(Page::Devices));
        // Never over a fullscreen app.
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::ArrangeHotkey, t0);
        assert!(!s.hotkey_held());
    }

    #[test]
    fn the_susun_controls_count_only_while_the_page_shows() {
        let t0 = Instant::now();
        let mut s = st();
        let hits = [
            (Hit::ArrangeMonitor(1), Effect::ArrangeMonitor(1)),
            (Hit::ArrangeCard(2), Effect::ArrangeCard(2)),
            (Hit::ArrangePlay(0), Effect::ArrangePlay(0)),
            (Hit::ArrangeWindow(3), Effect::ArrangeWindow(3)),
            (Hit::ArrangeSkip, Effect::ArrangeSkip),
        ];
        for (hit, _) in &hits {
            assert_eq!(s.apply(Event::Click(hit.clone()), t0), vec![], "{hit:?}");
        }
        open_on(&mut s, Page::Calendar, t0);
        for (hit, _) in &hits {
            assert_eq!(s.apply(Event::Click(hit.clone()), t0), vec![], "{hit:?}");
        }
        open_on(&mut s, Page::Arrange, t0);
        for (hit, effect) in hits {
            assert_eq!(s.apply(Event::Click(hit), t0), vec![effect]);
        }
        assert_eq!(s.view(), View::Panel(Page::Arrange), "the panel stays");
    }

    #[test]
    fn the_pick_step_keeps_the_panel_open_in_every_mode_and_ignores_a_click_outside() {
        let t0 = Instant::now();
        for mode in [OpenMode::Hover, OpenMode::HoverStay, OpenMode::Click] {
            let mut s = st();
            s.apply(Event::OpenMode(mode), t0);
            s.apply(Event::ArrangeHotkey, t0);
            s.apply(Event::Hover(true), t0);
            s.apply(Event::ArrangePick(true), t0);
            // The pointer goes to the overlay, and a click lands there.
            s.apply(Event::Hover(false), t0);
            s.apply(Event::Dismiss, t0);
            assert_eq!(s.view(), View::Panel(Page::Arrange), "{mode:?}");
            // Over: the panel follows the usual rules again.
            s.apply(Event::ArrangePick(false), t0);
            leave(&mut s, t0);
            assert_eq!(s.view(), View::Idle, "{mode:?}");
        }
    }

    fn arranged(save: ArrangeSave) -> Notice {
        Notice {
            key: "arrange-done".into(),
            source: "Susun".into(),
            title: "Tersusun \u{b7} 3 jendela".into(),
            body: "3 kolom".into(),
            kind: NoticeKind::Arranged { save },
        }
    }

    #[test]
    fn the_arranged_notice_lasts_three_seconds_and_waits_for_the_name_field() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(arranged(ArrangeSave::Offer)), t0);
        assert!(
            matches!(s.view(), View::Notice(n) if matches!(n.kind, NoticeKind::Arranged { .. }))
        );
        assert_eq!(s.next_deadline(), Some(t0 + ARRANGE_NOTICE_DURATION));
        assert_eq!(ARRANGE_NOTICE_DURATION, Duration::from_secs(3));
        // The name field up: it does not run out.
        s.apply(Event::ArrangeNaming(true), t0);
        assert_eq!(s.next_deadline(), None);
        s.apply(Event::Tick, t0 + Duration::from_secs(30));
        assert!(matches!(s.view(), View::Notice(_)), "still there");
        // The field gone: it goes at the next tick.
        s.apply(Event::ArrangeNaming(false), t0 + Duration::from_secs(30));
        s.apply(Event::Tick, t0 + Duration::from_secs(31));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn batalkan_still_undoes_while_the_name_field_is_up_past_the_three_seconds() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(arranged(ArrangeSave::Offer)), t0);
        s.apply(Event::Click(Hit::ArrangeSave), t0);
        s.apply(Event::ArrangeNaming(true), t0);
        let later = t0 + Duration::from_secs(10);
        s.apply(Event::Tick, later);
        assert_eq!(
            s.apply(Event::Click(Hit::ArrangeUndo), later),
            vec![Effect::ArrangeUndo]
        );
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn the_arranged_buttons_undo_and_save_only_from_the_notice() {
        let t0 = Instant::now();
        let mut s = st();
        // No notice: nothing.
        assert_eq!(s.apply(Event::Click(Hit::ArrangeUndo), t0), vec![]);
        assert_eq!(s.apply(Event::Click(Hit::ArrangeSave), t0), vec![]);
        // Batalkan: the undo runs and the notice closes.
        s.apply(Event::Notice(arranged(ArrangeSave::Offer)), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::ArrangeUndo), t0),
            vec![Effect::ArrangeUndo]
        );
        assert_eq!(s.view(), View::Idle);
        // Simpan...: the notice stays for the name field.
        s.apply(Event::Notice(arranged(ArrangeSave::Offer)), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::ArrangeSave), t0),
            vec![Effect::ArrangeSave]
        );
        assert!(matches!(s.view(), View::Notice(_)));
        // A saved run has no Simpan; a full list disables it.
        for save in [ArrangeSave::None, ArrangeSave::Full] {
            let mut s = st();
            s.apply(Event::Notice(arranged(save)), t0);
            assert_eq!(
                s.apply(Event::Click(Hit::ArrangeSave), t0),
                vec![],
                "{save:?}"
            );
        }
    }

    #[test]
    fn the_devices_buttons_count_only_while_the_page_shows() {
        let t0 = Instant::now();
        let mut s = st();
        // Closed, or on another page: nothing.
        for hit in [
            Hit::DeviceEject(0),
            Hit::DeviceRetry(0),
            Hit::DeviceDetail(0),
            Hit::DeviceOpen(0),
            Hit::DevicesEjectAll,
        ] {
            assert_eq!(s.apply(Event::Click(hit.clone()), t0), vec![], "{hit:?}");
        }
        open_on(&mut s, Page::Calendar, t0);
        assert_eq!(s.apply(Event::Click(Hit::DeviceEject(0)), t0), vec![]);
        open_on(&mut s, Page::Devices, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::DeviceEject(2)), t0),
            vec![Effect::DeviceEject(2)]
        );
        // "Coba lagi" asks for the same eject.
        assert_eq!(
            s.apply(Event::Click(Hit::DeviceRetry(1)), t0),
            vec![Effect::DeviceEject(1)]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::DeviceDetail(0)), t0),
            vec![Effect::DeviceDetail(0)]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::DevicesEjectAll), t0),
            vec![Effect::DevicesEjectAll]
        );
        // The panel stays for those.
        assert_eq!(s.view(), View::Panel(Page::Devices));
        // The folder button gets the panel out of the way, like a drive's meter.
        assert_eq!(
            s.apply(Event::Click(Hit::DeviceOpen(1)), t0),
            vec![Effect::DeviceOpen(1)]
        );
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn an_action_on_the_devices_page_keeps_the_panel_open_a_while() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Devices, t0);
        s.apply(Event::Click(Hit::DeviceDetail(0)), t0);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Panel(Page::Devices), "the linger holds it");
        s.apply(Event::Tick, t0 + ACTIVITY_LINGER + secs(1));
        assert_eq!(s.view(), View::Idle);
    }

    fn plugged(letter: char) -> Notice {
        Notice {
            key: "device-plugged-k".into(),
            source: "Perangkat".into(),
            title: "SanDisk Ultra tersambung".into(),
            body: "E: · 38,9 GB kosong".into(),
            kind: NoticeKind::DevicePlugged { letter },
        }
    }

    fn safe() -> Notice {
        Notice {
            key: "device-safe".into(),
            source: "Perangkat".into(),
            title: "Aman dicabut".into(),
            body: "SanDisk Ultra".into(),
            kind: NoticeKind::DeviceSafe,
        }
    }

    #[test]
    fn a_plugged_notice_has_a_button_and_its_click_opens_the_drive() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(plugged('E')), t0);
        assert_eq!(s.view(), View::Notice(plugged('E')));
        // Temporary, like the battery's.
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
        // It has a button: hover does not open the panel over it.
        assert!(notice_has_action(&plugged('E')));
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(plugged('E')));
        // The click dismisses it, opens Explorer on the drive and keeps the
        // panel shut until the pointer leaves and comes back.
        let effects = s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(effects, vec![Effect::OpenDrive('E')]);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        // A letter that is not one opens nothing.
        let mut s = st();
        s.apply(Event::Notice(plugged('\0')), t0);
        s.apply(Event::Hover(true), t0);
        let effects = s.apply(Event::Click(Hit::Body), t0);
        assert!(!effects.iter().any(|e| matches!(e, Effect::OpenDrive(_))));
    }

    fn update_notice(kind: NoticeKind, title: &str) -> Notice {
        Notice {
            key: "update".into(),
            source: "Vale".into(),
            title: title.into(),
            body: String::new(),
            kind,
        }
    }

    fn available() -> Notice {
        update_notice(
            NoticeKind::UpdateAvailable {
                version: "3.11.0".into(),
            },
            "Vale 3.11.0 tersedia",
        )
    }

    fn progress(pct: u8) -> Notice {
        update_notice(
            NoticeKind::UpdateProgress { pct },
            &format!("Mengunduh pembaruan\u{2026} {pct}%"),
        )
    }

    fn update_failed() -> Notice {
        update_notice(NoticeKind::UpdateFailed, "Update gagal: tidak ada koneksi")
    }

    fn available_version(version: &str) -> Notice {
        update_notice(
            NoticeKind::UpdateAvailable {
                version: version.into(),
            },
            &format!("Vale {version} tersedia"),
        )
    }

    #[test]
    fn the_update_offer_is_sticky_with_no_deadline() {
        let t0 = Instant::now();
        let secs = Duration::from_secs;
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        assert_eq!(s.view(), View::Notice(available()));
        assert_eq!(s.next_deadline(), None, "an offer has no time");
        // Minutes and hours later it is still there.
        for later in [60, 600, 3 * 3600] {
            s.apply(Event::Tick, t0 + secs(later));
            assert_eq!(s.view(), View::Notice(available()), "{later} s");
        }
        // It is sticky, not queued: a click on its body installs nothing and
        // dismisses nothing.
        assert_eq!(s.sticky.len(), 1);
        assert!(s.queue.is_empty() && s.current.is_none());
        assert!(!notice_has_action(&available()), "not a current notice");
    }

    #[test]
    fn update_now_installs_and_the_offer_is_gone() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        let effects = s.apply(Event::Click(Hit::UpdateNow), t0);
        assert_eq!(effects, vec![Effect::InstallUpdate]);
        assert_eq!(s.view(), View::Idle);
        assert!(s.sticky.is_empty());
        // Nothing to install once it is gone: a stray chip click does nothing.
        assert_eq!(s.apply(Event::Click(Hit::UpdateNow), t0), vec![]);
    }

    #[test]
    fn a_check_without_a_newer_release_withdraws_the_offer() {
        // The newer release was pulled: `App` forgets it, so the offer goes
        // too (its "Update" would have nothing to install).
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        assert_eq!(s.view(), View::Notice(available()));
        assert_eq!(s.apply(Event::UpdateWithdrawn, t0), vec![]);
        assert_eq!(s.view(), View::Idle);
        assert!(s.sticky.is_empty() && s.queue.is_empty() && s.current.is_none());
        assert_eq!(s.apply(Event::Click(Hit::UpdateNow), t0), vec![]);
        // Nothing else sticky is touched, and with no offer it is a no-op.
        let mut s = st();
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::UpdateWithdrawn, t0);
        assert_eq!(s.sticky.len(), 1);
    }

    #[test]
    fn update_later_clears_the_offer_and_the_next_check_shows_it_again() {
        let t0 = Instant::now();
        let secs = Duration::from_secs;
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        assert_eq!(s.apply(Event::Click(Hit::UpdateLater), t0), vec![]);
        assert_eq!(s.view(), View::Idle);
        assert!(s.sticky.is_empty());
        assert_eq!(s.next_deadline(), None);
        // The next automatic check offers the same version again.
        let day = secs(24 * 3600);
        s.apply(Event::Notice(available()), t0 + day);
        assert_eq!(s.view(), View::Notice(available()));
        assert_eq!(s.sticky.len(), 1);
    }

    #[test]
    fn a_second_offer_replaces_the_first_so_there_is_only_one() {
        let t0 = Instant::now();
        let mut s = st();
        // The same offer again (a manual check while it shows).
        s.apply(Event::Notice(available()), t0);
        s.apply(Event::Notice(available()), t0);
        assert_eq!(s.sticky.len(), 1);
        // A newer version replaces it in the same slot.
        s.apply(Event::Notice(available_version("3.12.0")), t0);
        assert_eq!(s.sticky.len(), 1);
        assert_eq!(s.view(), View::Notice(available_version("3.12.0")));
        // One "Nanti" clears all of it.
        s.apply(Event::Click(Hit::UpdateLater), t0);
        assert_eq!(s.view(), View::Idle);
        assert!(s.sticky.is_empty());
    }

    #[test]
    fn an_install_started_elsewhere_clears_the_offer() {
        let t0 = Instant::now();
        let secs = Duration::from_secs;
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        // The tray's "Update ke X.Y.Z" or Tentang's "Update": the percent
        // arrives and the offer goes.
        s.apply(Event::Notice(progress(3)), t0);
        assert_eq!(s.view(), View::Notice(progress(3)));
        assert!(s.sticky.is_empty());
        s.apply(Event::Tick, t0 + UPDATE_PROGRESS_DURATION + secs(1));
        assert_eq!(s.view(), View::Idle, "the offer does not come back");
        // A failure does not bring it back either; it is the 8 s notice.
        s.apply(Event::Notice(update_failed()), t0 + secs(30));
        assert_eq!(s.view(), View::Notice(update_failed()));
        assert_eq!(s.next_deadline(), Some(t0 + secs(30) + UPDATE_NOTICE_DURATION));
        s.apply(Event::Tick, t0 + secs(30) + UPDATE_NOTICE_DURATION);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn the_update_offer_hides_in_fullscreen_and_is_back_after_with_no_brief_copy() {
        let t0 = Instant::now();
        let secs = Duration::from_secs;
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        s.apply(Event::Fullscreen(true), t0 + secs(1));
        assert_eq!(s.view(), View::Hidden);
        // A new offer in a game is kept, not queued as a brief copy.
        s.apply(Event::Notice(available_version("3.12.0")), t0 + secs(2));
        assert_eq!(s.view(), View::Hidden);
        assert!(s.queue.is_empty() && s.current.is_none(), "no copy over a game");
        s.apply(Event::Tick, t0 + secs(10));
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0 + secs(20));
        assert_eq!(s.view(), View::Notice(available_version("3.12.0")));
        // Reminders still do queue a brief copy (the rule is unchanged).
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        assert!(!s.queue.is_empty() || s.current.is_some());
    }

    #[test]
    fn the_first_hover_visit_is_for_the_buttons_a_later_one_opens_the_panel_with_the_strip() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        // The first visit is for Update and Nanti: the panel stays shut.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(available()));
        s.apply(Event::Hover(false), t0);
        // Every later visit opens the panel, the offer in the strip.
        for _ in 0..3 {
            s.apply(Event::Hover(true), t0);
            assert_eq!(s.view(), View::Panel(Page::Calendar));
            assert_eq!(s.waiting_strip(), Some(&available()));
            s.apply(Event::Hover(false), t0);
        }
        // A "Nanti" and a fresh offer is a new appearance: its own first visit.
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Click(Hit::UpdateLater), t0);
        leave(&mut s, t0);
        s.apply(Event::Notice(available()), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(available()));
    }

    #[test]
    fn the_same_offer_again_keeps_its_spent_first_visit() {
        // The daily check (or a restart, or a manual check) repeats the offer
        // that already shows: it is the same notice in the same slot, not a
        // new appearance, so hover keeps opening the panel.
        let t0 = Instant::now();
        let day = Duration::from_secs(24 * 3600);
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(available()), "the first visit");
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Notice(available()), t0 + day);
        assert_eq!(s.sticky.len(), 1);
        s.apply(Event::Hover(true), t0 + day);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.waiting_strip(), Some(&available()));
        s.apply(Event::Hover(false), t0 + day);
        // A newer version is a new appearance: its own first visit.
        s.apply(Event::Notice(available_version("3.12.0")), t0 + day);
        s.apply(Event::Hover(true), t0 + day);
        assert_eq!(s.view(), View::Notice(available_version("3.12.0")));
        s.apply(Event::Hover(false), t0 + day);
        // The repeat stays where it stands: a newer reminder still shows on top.
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::Notice(available()), t0 + day);
        assert_eq!(s.sticky.len(), 2);
        assert_eq!(s.sticky.last(), Some(&reminder("r1")));
    }

    #[test]
    fn the_offer_arriving_over_an_open_panel_is_the_strip_and_its_chips_act_there() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Notice(available()), t0);
        assert_eq!(s.waiting_strip(), Some(&available()));
        // The strip outside its chips does nothing: no install, no dismiss.
        assert_eq!(s.apply(Event::Click(Hit::Strip), t0), vec![]);
        assert_eq!(s.waiting_strip(), Some(&available()));
        // "Nanti" in the strip clears it, the panel stays.
        assert_eq!(s.apply(Event::Click(Hit::UpdateLater), t0), vec![]);
        assert_eq!(s.waiting_strip(), None);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        // "Update" in the strip installs.
        s.apply(Event::Notice(available()), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::UpdateNow), t0),
            vec![Effect::InstallUpdate]
        );
        assert_eq!(s.waiting_strip(), None);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn a_click_on_the_offers_body_installs_nothing_and_dismisses_nothing() {
        let t0 = Instant::now();
        // Hover mode: nothing happens.
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        assert_eq!(s.apply(Event::Click(Hit::Body), t0), vec![]);
        assert_eq!(s.view(), View::Notice(available()));
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.apply(Event::Click(Hit::Body), t0), vec![]);
        assert_eq!(s.view(), View::Notice(available()));
        // Click mode: it opens the panel like other sticky notices, the offer
        // in the strip, still not installed.
        let mut s = mode(OpenMode::Click, t0);
        s.apply(Event::Notice(available()), t0);
        let effects = s.apply(Event::Click(Hit::Body), t0);
        assert!(!effects.contains(&Effect::InstallUpdate), "{effects:?}");
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.waiting_strip(), Some(&available()));
        assert_eq!(s.apply(Event::Click(Hit::Strip), t0), vec![]);
        assert_eq!(s.waiting_strip(), Some(&available()));
    }

    #[test]
    fn claude_waiting_shows_over_the_offer_and_the_offer_comes_back() {
        let t0 = Instant::now();
        let secs = Duration::from_secs;
        let mut s = st();
        s.apply(Event::Notice(available()), t0);
        s.apply(Event::Notice(waiting("s1")), t0 + secs(5));
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        // The offer's chips do nothing while it is not what shows.
        assert_eq!(s.apply(Event::Click(Hit::UpdateNow), t0 + secs(6)), vec![]);
        assert_eq!(s.sticky.len(), 2);
        // Claude is answered: the offer is back.
        s.apply(
            Event::ClaudeActivity {
                session_id: "s1".into(),
            },
            t0 + secs(10),
        );
        assert_eq!(s.view(), View::Notice(available()));
        // And a reminder beside it: the newest shows, then the offer again.
        s.apply(Event::Notice(reminder("r1")), t0 + secs(11));
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        s.apply(Event::ReminderCleared("r1".into()), t0 + secs(12));
        assert_eq!(s.view(), View::Notice(available()));
    }

    #[test]
    fn a_tucked_toast_still_tucks_over_the_offer_strip_and_the_offer_comes_back() {
        let t0 = Instant::now();
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(available()), t0);
        assert_eq!(s.waiting_strip(), Some(&available()));
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0 + Duration::from_secs(1));
        assert_eq!(s.waiting_strip().map(|n| n.title.as_str()), Some("Ibu"));
        // The chips belong to the offer: while the toast has the strip they
        // do nothing.
        assert_eq!(s.apply(Event::Click(Hit::UpdateNow), t0 + Duration::from_secs(2)), vec![]);
        s.apply(Event::Tick, t0 + Duration::from_secs(1) + NOTICE_DURATION);
        assert_eq!(s.waiting_strip(), Some(&available()));
    }

    #[test]
    fn the_failed_update_notice_opens_the_releases_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(update_failed()), t0);
        assert!(notice_has_action(&update_failed()));
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(update_failed()));
        assert_eq!(
            s.apply(Event::Click(Hit::Body), t0),
            vec![Effect::OpenReleases]
        );
    }

    #[test]
    fn the_info_notice_and_the_progress_only_dismiss() {
        let t0 = Instant::now();
        for notice in [
            update_notice(NoticeKind::UpdateInfo, "Vale sudah versi terbaru (3.10.0)"),
            progress(10),
        ] {
            let mut s = st();
            s.apply(Event::Notice(notice.clone()), t0);
            assert!(!notice_has_action(&notice));
            assert_eq!(s.apply(Event::Click(Hit::Body), t0), vec![]);
            assert_eq!(s.view(), View::Idle);
        }
    }

    #[test]
    fn the_progress_is_replaced_where_it_stands_and_timed_from_its_last_update() {
        let t0 = Instant::now();
        let secs = Duration::from_secs;
        let mut s = st();
        s.apply(Event::Notice(progress(0)), t0);
        assert_eq!(s.view(), View::Notice(progress(0)));
        assert_eq!(s.next_deadline(), Some(t0 + UPDATE_PROGRESS_DURATION));
        assert_eq!(UPDATE_PROGRESS_DURATION, secs(15));
        // A newer percent replaces the current one: still one notice, and the
        // 15 s start over from this update.
        s.apply(Event::Notice(progress(40)), t0 + secs(10));
        assert_eq!(s.view(), View::Notice(progress(40)));
        assert_eq!(s.next_deadline(), Some(t0 + secs(10) + UPDATE_PROGRESS_DURATION));
        s.apply(Event::Tick, t0 + secs(20));
        assert_eq!(s.view(), View::Notice(progress(40)), "past the first 15 s");
        // Stalled for 15 s: it fades.
        s.apply(Event::Tick, t0 + secs(25));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_queued_progress_is_replaced_in_the_queue_not_added() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(plugged('E')), t0);
        s.apply(Event::Notice(progress(5)), t0);
        s.apply(Event::Notice(progress(6)), t0);
        s.apply(Event::Notice(progress(7)), t0);
        assert_eq!(s.view(), View::Notice(plugged('E')));
        s.apply(Event::Click(Hit::Body), t0);
        // The one queued progress, with the newest percent.
        assert_eq!(s.view(), View::Notice(progress(7)));
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_failure_takes_the_progress_away_shown_or_waiting() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(progress(30)), t0);
        s.apply(Event::Notice(update_failed()), t0);
        assert_eq!(s.view(), View::Notice(update_failed()));
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Idle, "no progress left behind");
        // Waiting behind another notice.
        let mut s = st();
        s.apply(Event::Notice(plugged('E')), t0);
        s.apply(Event::Notice(progress(30)), t0);
        s.apply(Event::Notice(update_failed()), t0);
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Notice(update_failed()));
    }

    #[test]
    fn the_update_events_are_ignored_by_the_reducer() {
        use crate::update::UpdateEvent;
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.apply(Event::Update(UpdateEvent::Progress(5)), t0), vec![]);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn the_safe_notice_is_temporary_and_a_click_only_dismisses_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(safe()), t0);
        assert_eq!(s.view(), View::Notice(safe()));
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
        assert!(!notice_has_action(&safe()), "nothing to click for");
        s.apply(Event::Hover(true), t0);
        let effects = s.apply(Event::Click(Hit::Body), t0);
        assert!(!effects.iter().any(|e| matches!(e, Effect::OpenDrive(_))));
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Idle);
        // Without a click it goes on its own.
        let mut s = st();
        s.apply(Event::Notice(safe()), t0);
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert_eq!(s.view(), View::Idle);
        // Both queue behind each other like any notice.
        s.apply(Event::Notice(plugged('F')), t0);
        s.apply(Event::Notice(safe()), t0);
        assert_eq!(s.view(), View::Notice(plugged('F')));
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert_eq!(s.view(), View::Notice(safe()));
    }

    fn copied(body: &str) -> Notice {
        Notice {
            key: "clip-copied".into(),
            source: "Clipboard".into(),
            title: "Disalin".into(),
            body: body.into(),
            kind: NoticeKind::Copied,
        }
    }

    #[test]
    fn copied_is_short_and_the_newest_replaces_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(copied("a")), t0);
        s.apply(Event::Notice(copied("b")), t0);
        assert_eq!(s.view(), View::Notice(copied("b")));
        assert_eq!(s.next_deadline(), Some(t0 + COPIED_DURATION));
        s.apply(Event::Tick, t0 + COPIED_DURATION);
        assert_eq!(s.view(), View::Idle, "nothing queued behind it");
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(copied("c")), t0 + secs(5));
        assert_eq!(s.view(), View::Hidden);
    }

    #[test]
    fn a_text_copy_raised_as_the_overlay_closes_is_shown_when_fullscreen_ends() {
        let t0 = Instant::now();
        let mut s = st();
        let text = Notice { key: "shot-text".into(), ..copied("a") };
        // The capture overlay still counts as fullscreen for a moment.
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(text.clone()), t0);
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0 + secs(1));
        assert_eq!(s.view(), View::Notice(text.clone()));
        // A real game that ends much later: the card is stale, dropped.
        s.apply(Event::Tick, t0 + secs(1) + COPIED_DURATION);
        s.apply(Event::Fullscreen(true), t0 + secs(10));
        s.apply(Event::Notice(text), t0 + secs(10));
        s.apply(Event::Fullscreen(false), t0 + secs(60));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn copied_never_replaces_a_cleaner_or_system_notice() {
        let t0 = Instant::now();
        let mut s = st();
        // A clean finished; a copy right after waits its turn behind it.
        let done = mole_notice(NoticeKind::CleanDone);
        s.apply(Event::Notice(done.clone()), t0);
        s.apply(Event::Notice(copied("a")), t0);
        s.apply(Event::Notice(system_notice()), t0);
        s.apply(Event::Notice(copied("b")), t0);
        assert_eq!(s.view(), View::Notice(done));
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
        // The system notice keeps its place; only the newer copy is said.
        let t1 = t0 + NOTICE_DURATION;
        s.apply(Event::Tick, t1);
        assert_eq!(s.view(), View::Notice(system_notice()));
        let t2 = t1 + NOTICE_DURATION;
        s.apply(Event::Tick, t2);
        assert_eq!(s.view(), View::Notice(copied("b")));
        assert_eq!(s.next_deadline(), Some(t2 + COPIED_DURATION));
        s.apply(Event::Tick, t2 + COPIED_DURATION);
        assert_eq!(s.view(), View::Idle);
        // A Mole failure is sticky: a copy shows over it briefly, then it is back.
        let failed = mole_notice(NoticeKind::MoleFailed);
        let t3 = t2 + secs(10);
        s.apply(Event::Notice(failed.clone()), t3);
        assert_eq!(s.view(), View::Notice(failed.clone()));
        s.apply(Event::Notice(copied("c")), t3);
        s.apply(Event::Tick, t3 + COPIED_DURATION);
        assert_eq!(s.view(), View::Notice(failed));
    }

    fn clip_preview(id: u64) -> Notice {
        Notice {
            key: format!("clip-preview-{id}"),
            source: "Clipboard".into(),
            title: format!("Salinan {id}"),
            body: "Teks · 9 karakter".into(),
            kind: NoticeKind::ClipPreview { id },
        }
    }

    #[test]
    fn a_copy_preview_lasts_three_seconds_and_the_latest_replaces_older_ones() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(clip_preview(1)), t0);
        assert_eq!(s.view(), View::Notice(clip_preview(1)));
        assert_eq!(CLIP_NOTICE_DURATION, secs(3));
        assert_eq!(s.next_deadline(), Some(t0 + CLIP_NOTICE_DURATION));
        // A newer one replaces the current one, and a queued one.
        s.apply(Event::Notice(clip_preview(2)), t0 + secs(1));
        assert_eq!(s.view(), View::Notice(clip_preview(2)));
        assert_eq!(s.next_deadline(), Some(t0 + secs(1) + CLIP_NOTICE_DURATION));
        let done = mole_notice(NoticeKind::CleanDone);
        s.apply(Event::Notice(done.clone()), t0 + secs(1));
        s.apply(Event::Notice(clip_preview(3)), t0 + secs(1));
        s.apply(Event::Notice(clip_preview(4)), t0 + secs(1));
        s.apply(Event::Tick, t0 + secs(1) + CLIP_NOTICE_DURATION);
        assert_eq!(
            s.view(),
            View::Notice(done),
            "the clean notice keeps its turn"
        );
        let t1 = t0 + secs(1) + CLIP_NOTICE_DURATION + NOTICE_DURATION;
        s.apply(Event::Tick, t1);
        assert_eq!(s.view(), View::Notice(clip_preview(4)), "only the latest");
        s.apply(Event::Tick, t1 + CLIP_NOTICE_DURATION);
        assert_eq!(s.view(), View::Idle, "nothing queued behind it");
    }

    #[test]
    fn a_copy_preview_replaces_a_copied_notice_and_a_screenshot_replaces_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(copied("a")), t0);
        s.apply(Event::Notice(clip_preview(1)), t0);
        assert_eq!(s.view(), View::Notice(clip_preview(1)));
        s.apply(Event::Tick, t0 + CLIP_NOTICE_DURATION);
        assert_eq!(s.view(), View::Idle, "the Disalin did not wait behind it");
        // Queued behind another notice: still replaced, as Copied is.
        let done = mole_notice(NoticeKind::CleanDone);
        s.apply(Event::Notice(done.clone()), t0);
        s.apply(Event::Notice(copied("b")), t0);
        s.apply(Event::Notice(clip_preview(2)), t0);
        s.apply(Event::Notice(shot(1, false)), t0);
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert_eq!(s.view(), View::Notice(shot(1, false)));
        // The screenshot took the current preview's place too.
        let mut s = st();
        s.apply(Event::Notice(clip_preview(3)), t0);
        s.apply(Event::Notice(shot(2, false)), t0);
        assert_eq!(s.view(), View::Notice(shot(2, false)));
        s.apply(Event::Tick, t0 + secs(8));
        assert_eq!(s.view(), View::Idle, "the preview did not come back");
    }

    #[test]
    fn a_copy_preview_never_shows_over_a_fullscreen_app() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(clip_preview(1)), t0);
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0 + secs(1));
        assert_eq!(s.view(), View::Idle, "dropped, not queued for afterwards");
        // One already up or queued goes when a fullscreen app starts.
        s.apply(Event::Notice(clip_preview(2)), t0 + secs(2));
        s.apply(Event::Fullscreen(true), t0 + secs(2));
        s.apply(Event::Fullscreen(false), t0 + secs(2));
        assert_eq!(s.view(), View::Idle);
        let done = mole_notice(NoticeKind::CleanDone);
        s.apply(Event::Notice(done.clone()), t0 + secs(3));
        s.apply(Event::Notice(clip_preview(3)), t0 + secs(3));
        s.apply(Event::Fullscreen(true), t0 + secs(3));
        s.apply(Event::Fullscreen(false), t0 + secs(3));
        s.apply(Event::Tick, t0 + secs(3) + NOTICE_DURATION);
        assert_eq!(s.view(), View::Idle, "the queued preview was dropped");
    }

    #[test]
    fn a_copy_preview_has_a_button_so_hover_waits_for_it() {
        let t0 = Instant::now();
        let mut s = st();
        assert!(notice_has_action(&clip_preview(1)));
        assert!(!notice_has_action(&copied("a")), "Disalin has none");
        s.apply(Event::Notice(clip_preview(1)), t0);
        // The pointer's visit began on it: no panel over it, and it stays
        // while the pointer does.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(clip_preview(1)));
        s.apply(Event::Tick, t0 + CLIP_NOTICE_DURATION + secs(5));
        assert_eq!(
            s.view(),
            View::Notice(clip_preview(1)),
            "held under the pointer"
        );
        // Once it leaves, the grace first.
        let left = t0 + secs(10);
        s.apply(Event::Hover(false), left);
        s.apply(Event::Tick, left + secs(1));
        assert_eq!(s.view(), View::Notice(clip_preview(1)));
        s.apply(Event::Tick, left + SHOT_LEAVE_GRACE);
        assert_eq!(s.view(), View::Idle);
        // A notice that arrives under a pointer already there runs its
        // normal time.
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Hover(true), t0 + secs(1));
        s.apply(Event::Notice(clip_preview(2)), t0 + secs(2));
        s.apply(Event::Tick, t0 + secs(2) + CLIP_NOTICE_DURATION);
        assert!(!matches!(s.view(), View::Notice(_)));
    }

    #[test]
    fn a_copy_preview_click_opens_the_clipboard_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(clip_preview(1)), t0);
        s.apply(Event::Hover(true), t0);
        assert!(!s.panel_is_open());
        assert_eq!(s.apply(Event::Click(Hit::Body), t0), vec![]);
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        // Hover mode: the pointer holds it, nothing is latched.
        assert!(!s.outside_click_wanted());
        s.apply(Event::Hover(false), t0 + secs(1));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_copy_preview_click_keeps_the_panel_in_the_staying_modes() {
        let t0 = Instant::now();
        for m in [OpenMode::HoverStay, OpenMode::Click] {
            let mut s = mode(m, t0);
            s.apply(Event::Notice(clip_preview(1)), t0);
            s.apply(Event::Hover(true), t0);
            s.apply(Event::Click(Hit::Body), t0);
            assert_eq!(s.view(), View::Panel(Page::Clipboard), "{m:?}");
            s.apply(Event::Hover(false), t0 + secs(1));
            assert_eq!(s.view(), View::Panel(Page::Clipboard), "{m:?}: it stays");
            assert!(s.outside_click_wanted(), "{m:?}");
        }
    }

    #[test]
    fn a_copy_preview_click_only_dismisses_with_the_clipboard_page_off() {
        let t0 = Instant::now();
        for m in [OpenMode::Hover, OpenMode::HoverStay, OpenMode::Click] {
            let mut s = mode(m, t0);
            let mut pages = PanelPages::default();
            pages.toggle(Page::Clipboard);
            s.apply(Event::PanelPages(pages), t0);
            s.apply(Event::Notice(clip_preview(1)), t0);
            s.apply(Event::Hover(true), t0);
            assert_eq!(s.apply(Event::Click(Hit::Body), t0), vec![], "{m:?}");
            assert_eq!(s.view(), View::Idle, "{m:?}: dismissed, no panel");
            assert!(!s.outside_click_wanted(), "{m:?}");
            assert_ne!(s.page(), Page::Clipboard, "{m:?}");
        }
    }

    #[test]
    fn shortcut_collapses_the_panel_until_the_pointer_leaves() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Shortcuts, t0);
        let effects = s.apply(Event::Click(Hit::Shortcut(Shortcut::Emoji)), t0);
        assert_eq!(effects, vec![Effect::RunShortcut(Shortcut::Emoji)]);
        assert_eq!(
            s.view(),
            View::Idle,
            "collapsed with the pointer still over it"
        );
        // Still hovering: nothing reopens it.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Idle);
        // A new visit opens it again, on the same page.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
    }

    #[test]
    fn shortcut_collapse_beats_an_open_editor() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Shortcuts, t0);
        s.apply(Event::EditorOpen(true), t0);
        s.apply(Event::Click(Hit::Shortcut(Shortcut::Screenshot)), t0);
        assert_eq!(s.view(), View::Idle);
        // The shrunk panel leaves the pointer over transparent pixels: the
        // leave comes at once and must not reopen it for the editor while
        // the screen clip starts.
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Idle, "after the leave");
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Idle, "later");
        // The user comes back: the panel opens, and the editor holds it open
        // again once the pointer leaves.
        s.apply(Event::Hover(true), t0 + secs(6));
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
        s.apply(Event::Hover(false), t0 + secs(7));
        assert_eq!(s.view(), View::Panel(Page::Shortcuts), "pinned");
    }

    #[test]
    fn panel_pinned_by_an_editor_closes_for_a_shortcut_without_hover() {
        // Hovering ended before the click lands (the leave raced the click):
        // the shortcut still shuts the pinned panel until the next visit.
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Shortcuts, t0);
        s.apply(Event::EditorOpen(true), t0);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
        s.apply(Event::Click(Hit::Shortcut(Shortcut::Emoji)), t0);
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
    }

    #[test]
    fn shortcut_click_outside_the_panel_does_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(
            s.apply(Event::Click(Hit::Shortcut(Shortcut::Lock)), t0),
            vec![]
        );
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn clicking_the_terminal_asks_for_the_keyboard_and_focus_locks_the_panel() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::CliInput), t0),
            vec![Effect::FocusCliInput]
        );
        s.apply(Event::CliFocus(true), t0);
        // The pointer leaves: the panel stays while the input is used.
        assert_eq!(s.apply(Event::Hover(false), t0), vec![]);
        assert_eq!(s.view(), View::Panel(Page::Cli));
        s.apply(Event::Tick, t0 + secs(30));
        assert_eq!(s.view(), View::Panel(Page::Cli));
        // Esc or a click elsewhere: the island lets go, the panel closes.
        assert_eq!(s.apply(Event::CliFocus(false), t0), vec![]);
        assert_eq!(s.view(), View::Idle);
        // Output arriving changes nothing in the reducer.
        let output = crate::cli::CliEvent::Output {
            run: 1,
            lines: vec!["x".into()],
        };
        assert_eq!(s.apply(Event::Cli(output), t0), vec![]);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn cli_buttons_act_only_on_the_cli_page() {
        let t0 = Instant::now();
        let mut s = st();
        for hit in [Hit::CliInput, Hit::CliStop, Hit::CliExpand] {
            assert_eq!(s.apply(Event::Click(hit.clone()), t0), vec![], "{hit:?}");
        }
        open_on(&mut s, Page::Notes, t0);
        for hit in [Hit::CliInput, Hit::CliStop, Hit::CliExpand] {
            assert_eq!(s.apply(Event::Click(hit.clone()), t0), vec![], "{hit:?}");
        }
        assert!(!s.cli_tall());
        open_on(&mut s, Page::Cli, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::CliStop), t0),
            vec![Effect::StopCli]
        );
    }

    #[test]
    fn leaving_the_cli_page_releases_the_keyboard() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::CliFocus(true), t0);
        // The wheel over anything but the output still pages.
        let effects = s.apply(Event::Wheel(-120), t0);
        assert_eq!(effects, vec![Effect::ReleaseCliFocus]);
        assert!(!s.cli_focused());
        assert_eq!(s.view(), View::Panel(Page::Arrange));
    }

    #[test]
    fn a_shortcut_collapse_releases_the_keyboard() {
        // The input only has the keyboard on the CLI page, so a collapse
        // needs a stale focus flag; the reducer still lets go at once.
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Shortcuts, t0);
        s.cli_focused = true;
        let effects = s.apply(Event::Click(Hit::Shortcut(Shortcut::Emoji)), t0);
        assert_eq!(
            effects,
            vec![
                Effect::RunShortcut(Shortcut::Emoji),
                Effect::ReleaseCliFocus
            ]
        );
        assert_eq!(s.view(), View::Idle);
        assert!(!s.cli_focused());
    }

    fn pick(path: &str) -> Hit {
        Hit::CliFolderPick {
            path: path.into(),
            favorite: false,
        }
    }

    #[test]
    fn the_folder_chip_toggles_the_menu_without_touching_the_keyboard() {
        let t0 = Instant::now();
        let mut s = st();
        // Off the CLI page the chip does nothing.
        open_on(&mut s, Page::Notes, t0);
        assert_eq!(s.apply(Event::Click(Hit::CliFolder), t0), vec![]);
        assert!(!s.cli_menu());
        open_on(&mut s, Page::Cli, t0);
        assert_eq!(s.apply(Event::Click(Hit::CliFolder), t0), vec![]);
        assert!(s.cli_menu());
        assert_eq!(s.apply(Event::Click(Hit::CliFolder), t0), vec![]);
        assert!(!s.cli_menu(), "the chip again closes it");
        // While the input has the keyboard, the menu leaves it alone.
        s.apply(Event::CliFocus(true), t0);
        assert_eq!(s.apply(Event::Click(Hit::CliFolder), t0), vec![]);
        assert!(s.cli_menu() && s.cli_focused());
        // Starring keeps the menu open.
        let star = Hit::CliFolderStar {
            path: r"D:\a".into(),
            on: true,
        };
        assert_eq!(
            s.apply(Event::Click(star), t0),
            vec![Effect::CliFavorite {
                path: r"D:\a".into(),
                on: true
            }]
        );
        assert!(s.cli_menu());
        // A pick closes it and moves the CLI; focus stays as it was.
        assert_eq!(
            s.apply(Event::Click(pick(r"D:\b")), t0),
            vec![Effect::CliChangeFolder(r"D:\b".into())]
        );
        assert!(!s.cli_menu() && s.cli_focused());
        // A pick without the menu (a stale click) does nothing.
        assert_eq!(s.apply(Event::Click(pick(r"D:\b")), t0), vec![]);
        // The backdrop closes it, as Esc does (`App` sends the same click).
        s.apply(Event::Click(Hit::CliFolder), t0);
        assert_eq!(s.apply(Event::Click(Hit::CliMenuDismiss), t0), vec![]);
        assert!(!s.cli_menu() && s.cli_focused());
    }

    #[test]
    fn the_folder_menu_closes_with_its_page_or_the_panel() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::Click(Hit::CliFolder), t0);
        assert!(s.cli_menu());
        // A page change.
        s.apply(Event::Wheel(-120), t0);
        assert!(!s.cli_menu());
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::Click(Hit::CliFolder), t0);
        // The panel closing; it reopens without the menu.
        assert_eq!(leave(&mut s, t0), vec![]);
        assert!(!s.cli_menu());
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Cli));
        assert!(!s.cli_menu());
        // Explorer results reach `App` only.
        let read = Event::ExplorerFolders {
            request: 1,
            folders: vec![r"D:\x".into()],
        };
        assert_eq!(s.apply(read, t0), vec![]);
    }

    #[test]
    fn cli_output_scrolls_and_clamps() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        let scroll = |s: &mut IslandState, lines| {
            s.apply(Event::CliScroll { lines, max: 30 }, t0);
            s.cli_scroll()
        };
        assert_eq!(scroll(&mut s, 3), 3, "wheel up over the output");
        assert_eq!(s.view(), View::Panel(Page::Cli), "no page change");
        assert_eq!(scroll(&mut s, -1), 2);
        assert_eq!(scroll(&mut s, -10), 0, "never below the newest");
        // PageUp / PageDown move a page of lines.
        assert_eq!(scroll(&mut s, 8), 8);
        assert_eq!(scroll(&mut s, 100), 30, "never past the oldest");
        assert_eq!(scroll(&mut s, -8), 22);
        // New output keeps a scrolled view on its lines...
        s.apply(Event::CliOutput(4), t0);
        assert_eq!(s.cli_scroll(), 26);
        // ...and one at the bottom on the newest.
        scroll(&mut s, -100);
        s.apply(Event::CliOutput(4), t0);
        assert_eq!(s.cli_scroll(), 0);
        // Closing the panel starts it at the bottom again.
        scroll(&mut s, 5);
        leave(&mut s, t0);
        assert_eq!(s.cli_scroll(), 0);
        // Scrolling does nothing off the CLI page.
        open_on(&mut s, Page::Notes, t0);
        assert_eq!(scroll(&mut s, 5), 0);
    }

    #[test]
    fn wheel_elsewhere_still_pages_on_the_cli_page() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::Wheel(120), t0);
        assert_eq!(s.view(), View::Panel(Page::Devices));
    }

    #[test]
    fn the_enlarged_panel_goes_back_to_small_when_it_closes() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::Click(Hit::CliExpand), t0);
        assert!(s.cli_tall());
        // Another page and back: still enlarged for the CLI.
        s.apply(Event::Wheel(-120), t0);
        s.apply(Event::Wheel(120), t0);
        assert!(s.cli_tall());
        s.apply(Event::Click(Hit::CliExpand), t0);
        assert!(!s.cli_tall(), "the button shrinks it again");
        s.apply(Event::Click(Hit::CliExpand), t0);
        // Focused, the pointer leaving keeps it; letting go closes it.
        s.apply(Event::CliFocus(true), t0);
        leave(&mut s, t0);
        assert!(s.cli_tall());
        s.apply(Event::CliFocus(false), t0);
        assert!(!s.cli_tall());
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Cli));
        assert!(!s.cli_tall());
    }

    #[test]
    fn wheel_ignored_when_panel_closed() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Wheel(-120), t0);
        s.apply(Event::Wheel(-60), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Wheel(-60), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn wheel_leftover_resets_when_panel_closes() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Wheel(-90), t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Wheel(-90), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn temporary_notice_blocks_panel_then_opens_if_still_hovered() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(plain_notice("k1")), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(plain_notice("k1")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn waiting_does_not_block_panel_and_shows_strip() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        assert_eq!(s.waiting_strip(), None);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.waiting_strip(), Some(&waiting("s1")));
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        assert_eq!(s.waiting_strip(), None);
    }

    #[test]
    fn click_inside_panel_keeps_waiting() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.apply(Event::Click(Hit::Body), t0), vec![]);
        assert_eq!(s.waiting_strip(), Some(&waiting("s1")));
    }

    #[test]
    fn clicking_strip_dismisses_waiting() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(waiting("s2")), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.waiting_strip(), Some(&waiting("s2")));
        assert_eq!(s.apply(Event::Click(Hit::Strip), t0), open_session("s2"));
        assert_eq!(s.view(), View::Panel(Page::Calendar), "panel stays open");
        assert_eq!(
            s.waiting_strip(),
            Some(&waiting("s1")),
            "older one shows next"
        );
        s.apply(Event::Click(Hit::Strip), t0);
        assert_eq!(s.waiting_strip(), None);
        leave(&mut s, t0);
        assert_eq!(s.view(), View::Idle);
    }

    fn open_session(id: &str) -> Vec<Effect> {
        vec![Effect::OpenClaudeSession {
            session_id: id.into(),
        }]
    }

    #[test]
    fn clicking_a_done_notice_opens_its_session() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(done("d1")), t0);
        assert_eq!(s.view(), View::Notice(done("d1")));
        assert_eq!(s.apply(Event::Click(Hit::Body), t0), open_session("d1"));
        assert_eq!(s.view(), View::Idle, "dismissed as before");
    }

    #[test]
    fn clicking_a_waiting_notice_opens_its_session_and_clears_the_sticky() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("w1")), t0);
        assert_eq!(s.apply(Event::Click(Hit::Body), t0), open_session("w1"));
        assert_eq!(s.view(), View::Idle);
        // The sticky notice is gone: the strip has nothing, a new click does nothing.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.waiting_strip(), None);
        assert_eq!(s.apply(Event::Click(Hit::Strip), t0), vec![]);
    }

    #[test]
    fn clicking_the_strip_of_a_waiting_notice_opens_its_session() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("w1")), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.waiting_strip(), Some(&waiting("w1")));
        assert_eq!(s.apply(Event::Click(Hit::Strip), t0), open_session("w1"));
        assert_eq!(s.waiting_strip(), None);
    }

    #[test]
    fn claude_activity_clears_a_waiting_notice_without_an_effect() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("w1")), t0);
        let effects = s.apply(
            Event::ClaudeActivity {
                session_id: "w1".into(),
            },
            t0,
        );
        assert_eq!(effects, vec![]);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn editor_keeps_panel_open() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::EditorOpen(true), t0);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::EditorOpen(false), t0);
        // Closing it keeps the panel a moment (`ACTIVITY_LINGER`), no more.
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Tick, t0 + ACTIVITY_LINGER);
        assert_eq!(s.view(), View::Idle);
    }

    // ---- the panel lingers after the user did something in it ----

    /// Hovers, opens an editor, leaves and closes it: the panel is lingering.
    fn lingering_after_editor(t0: Instant) -> IslandState {
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::EditorOpen(true), t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::EditorOpen(false), t0 + secs(1));
        s
    }

    #[test]
    fn an_editor_closing_with_the_pointer_away_keeps_the_panel_four_seconds() {
        let t0 = Instant::now();
        let mut s = lingering_after_editor(t0);
        assert_eq!(ACTIVITY_LINGER, secs(4));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        // The deadline is on `next_deadline`, so the existing timer ends it.
        assert_eq!(s.next_deadline(), Some(t0 + secs(5)));
        s.apply(Event::Tick, t0 + secs(4));
        assert_eq!(s.view(), View::Panel(Page::Calendar), "1 s of 4 left");
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
    }

    #[test]
    fn a_click_in_the_panel_arms_or_refreshes_the_linger() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.next_deadline(), None, "hover alone arms nothing");
        s.apply(Event::Click(Hit::NotesMore), t0 + secs(1));
        assert_eq!(s.next_deadline(), Some(t0 + secs(5)));
        // Leaving keeps what is left; a new click re-arms it.
        s.apply(Event::Hover(false), t0 + secs(2));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Hover(true), t0 + secs(3));
        s.apply(Event::Click(Hit::NotesMore), t0 + secs(3));
        s.apply(Event::Hover(false), t0 + secs(3));
        assert_eq!(s.next_deadline(), Some(t0 + secs(7)));
        s.apply(Event::Tick, t0 + secs(6));
        assert!(s.panel_is_open());
        s.apply(Event::Tick, t0 + secs(7));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_wheel_page_turn_lingers_but_a_spent_notch_does_not() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Wheel(-60), t0);
        assert_eq!(s.next_deadline(), None, "half a notch turned no page");
        s.apply(Event::Wheel(-60), t0 + secs(1));
        assert_eq!(s.page(), Page::Pomodoro);
        assert_eq!(s.next_deadline(), Some(t0 + secs(5)));
        s.apply(Event::Hover(false), t0 + secs(2));
        assert!(s.panel_is_open());
    }

    #[test]
    fn losing_the_keyboard_lingers_only_while_something_still_holds_the_panel() {
        let t0 = Instant::now();
        // Held by the pointer too: leaving keeps the remainder.
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::ClipFocus(true), t0);
        s.apply(Event::ClipFocus(false), t0 + secs(2));
        assert_eq!(s.next_deadline(), Some(t0 + secs(6)));
        // The input alone held it: letting go closes it, as Esc always did.
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::CliFocus(true), t0);
        leave(&mut s, t0);
        s.apply(Event::CliFocus(false), t0);
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
        // The click that focused the input armed a linger, then the pointer
        // left: Esc still closes it, it does not re-arm a fresh 4 s.
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::Click(Hit::CliInput), t0);
        s.apply(Event::CliFocus(true), t0);
        s.apply(Event::Hover(false), t0 + secs(1));
        assert!(s.panel_is_open());
        s.apply(Event::CliFocus(false), t0 + secs(2));
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
    }

    #[test]
    fn the_hotkey_closes_a_lingering_clipboard_page() {
        let t0 = Instant::now();
        // The wheel to the page armed the linger; the pointer left.
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::Hover(false), t0 + secs(1));
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        s.apply(Event::ClipHotkey, t0 + secs(2));
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
        // The next visit opens it again.
        s.apply(Event::Hover(true), t0 + secs(3));
        assert!(s.panel_is_open());
    }

    #[test]
    fn a_click_outside_ends_the_linger() {
        let t0 = Instant::now();
        let mut s = lingering_after_editor(t0);
        assert!(
            s.outside_click_wanted(),
            "the poll watches while it lingers"
        );
        s.apply(Event::Dismiss, t0 + secs(2));
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
        assert!(!s.outside_click_wanted());
    }

    #[test]
    fn a_collapse_beats_the_linger() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Click(Hit::NotesMore), t0);
        assert!(s.next_deadline().is_some());
        // A tile: the panel shuts for it, linger and all, under the pointer.
        let effects = s.apply(Event::Click(Hit::SystemProcess), t0 + secs(1));
        assert_eq!(effects, vec![Effect::RunShortcut(Shortcut::TaskManager)]);
        assert!(!s.panel_is_open());
        assert_eq!(s.next_deadline(), None);
        // Away and back: the new visit opens it, nothing lingers.
        s.apply(Event::Hover(false), t0 + secs(2));
        assert!(!s.panel_is_open());
        s.apply(Event::Hover(true), t0 + secs(3));
        s.apply(Event::Hover(false), t0 + secs(3));
        assert_eq!(s.view(), View::Idle);
        // A copy with Enter, and the search closing, do the same.
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::ClipCommit, t0);
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
    }

    #[test]
    fn fullscreen_a_mode_change_or_the_panel_closing_end_it() {
        let t0 = Instant::now();
        let mut s = lingering_after_editor(t0);
        s.apply(Event::Fullscreen(true), t0 + secs(2));
        assert_eq!(s.next_deadline(), None);
        s.apply(Event::Fullscreen(false), t0 + secs(3));
        assert_eq!(s.view(), View::Idle, "no panel comes back from a game");
        let mut s = lingering_after_editor(t0);
        s.apply(Event::OpenMode(OpenMode::Click), t0 + secs(2));
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
    }

    #[test]
    fn a_closed_panel_is_never_reopened_by_what_arms_the_linger() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::EditorOpen(true), t0);
        // Pointer never came: the editor held the panel and was closed.
        s.apply(Event::EditorOpen(false), t0 + secs(1));
        assert_eq!(s.view(), View::Panel(Page::Calendar), "it did hold it");
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Idle);
        // Now closed: the same events open nothing.
        s.apply(Event::EditorOpen(false), t0 + secs(6));
        s.apply(Event::Click(Hit::NotesMore), t0 + secs(6));
        s.apply(Event::Wheel(-120), t0 + secs(6));
        s.apply(Event::CliFocus(false), t0 + secs(6));
        s.apply(Event::ClipFocus(false), t0 + secs(6));
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
        // A late event after the linger ran out but before its Tick does not
        // re-arm it either.
        let mut s = lingering_after_editor(t0);
        s.apply(Event::EditorOpen(false), t0 + secs(10));
        assert_eq!(s.view(), View::Idle);
        assert_eq!(s.next_deadline(), None);
    }

    #[test]
    fn hover_holds_the_panel_through_the_linger() {
        let t0 = Instant::now();
        let mut s = lingering_after_editor(t0);
        s.apply(Event::Hover(true), t0 + secs(2));
        s.apply(Event::Tick, t0 + secs(6));
        assert_eq!(
            s.view(),
            View::Panel(Page::Calendar),
            "the pointer holds it"
        );
        assert_eq!(s.next_deadline(), None);
        s.apply(Event::Hover(false), t0 + secs(7));
        assert_eq!(s.view(), View::Idle, "nothing of the linger is left");
    }

    #[test]
    fn a_guarded_media_click_arms_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        open_on(&mut s, Page::Media, t0);
        s.apply(Event::Dismiss, t0);
        let early = t0 + Duration::from_millis(100);
        assert!(s.media_guarded(early));
        assert_eq!(s.apply(Event::Click(Hit::PlayPause), early), vec![]);
        assert_eq!(s.next_deadline(), None);
    }

    // ---- recording ----

    fn rec_status(t0: Instant) -> RecStatus {
        RecStatus {
            kind: RecKind::Audio,
            started: t0,
            paused_total: Duration::ZERO,
            paused_since: None,
            sources: crate::model::RecSources {
                mic: true,
                system: true,
            },
            muted: [false; 2],
            zoom: None,
        }
    }

    #[test]
    fn a_fresh_caption_line_takes_the_compact_view() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        assert_eq!(s.view(), View::MediaCompact);
        s.apply(Event::CaptionLine(Some("jadi deadline-nya Jumat ya".into())), t0);
        assert_eq!(s.view(), View::CaptionCompact);
        assert_eq!(s.caption_line(), Some("jadi deadline-nya Jumat ya"));
        s.apply(Event::CaptionLine(None), t0);
        assert_eq!(s.view(), View::MediaCompact);
        // An empty line shows nothing.
        s.apply(Event::CaptionLine(Some(String::new())), t0);
        assert_eq!(s.view(), View::MediaCompact);
        assert_eq!(s.caption_line(), None);
    }

    #[test]
    fn a_fresh_caption_line_leaves_a_running_pomodoro_in_view() {
        // The line takes the place of the idle or music view only.
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        assert_eq!(s.view(), View::PomodoroCompact);
        s.apply(Event::CaptionLine(Some("halo".into())), t0);
        assert_eq!(s.view(), View::PomodoroCompact);
        assert_eq!(s.caption_line(), Some("halo"), "kept for when it ends");
    }

    #[test]
    fn a_fresh_caption_line_recording_keeps_the_rec_view() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::CaptionLine(Some("halo".into())), t0);
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        assert_eq!(s.view(), View::RecordCompact);
        s.apply(Event::RecStatus(None), t0 + secs(2));
        assert_eq!(s.view(), View::CaptionCompact);
    }

    #[test]
    fn a_fresh_caption_line_fullscreen_hides_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::CaptionLine(Some("halo".into())), t0);
        s.apply(Event::Fullscreen(true), t0);
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0);
        assert_eq!(s.view(), View::CaptionCompact);
    }

    #[test]
    fn a_click_on_the_caption_line_opens_the_rekam_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::OpenMode(OpenMode::Click), t0);
        s.apply(Event::CaptionLine(Some("halo".into())), t0);
        s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(s.view(), View::Panel(Page::Record));
    }

    #[test]
    fn a_click_on_the_caption_line_without_click_mode_aims_the_next_visit_at_rekam() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::CaptionLine(Some("halo".into())), t0);
        s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(s.view(), View::CaptionCompact, "a click alone opens nothing");
        s.apply(Event::Hover(true), t0 + secs(2));
        assert_eq!(s.view(), View::Panel(Page::Record));
    }

    #[test]
    fn a_recording_shows_the_rec_view_over_pomodoro_and_music() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        assert_eq!(s.view(), View::PomodoroCompact);
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        assert_eq!(s.view(), View::RecordCompact);
        assert!(s.rec().is_some());
        // Paused still shows it.
        let mut paused = rec_status(t0);
        paused.paused_since = Some(t0 + secs(5));
        s.apply(Event::RecStatus(Some(paused)), t0 + secs(5));
        assert_eq!(s.view(), View::RecordCompact);
        // Ending it gives the pomodoro back.
        s.apply(Event::RecStatus(None), t0 + secs(9));
        assert_eq!(s.view(), View::PomodoroCompact);
        assert!(s.rec().is_none());
    }

    #[test]
    fn a_sticky_notice_outranks_the_rec_view() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        s.apply(Event::Notice(waiting("a")), t0);
        assert!(matches!(s.view(), View::Notice(_)));
    }

    #[test]
    fn fullscreen_hides_the_rec_view() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        s.apply(Event::Fullscreen(true), t0);
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0);
        assert_eq!(s.view(), View::RecordCompact);
    }

    #[test]
    fn click_mode_opens_the_panel_from_the_rec_view() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::OpenMode(OpenMode::Click), t0);
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Panel(Page::Record), "on the Rekam page");
    }

    #[test]
    fn a_click_on_the_rec_view_without_click_mode_aims_the_next_visit_at_rekam() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::RecordCompact, "a click alone opens nothing");
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Record));
    }

    /// The REC view recording both sources, in `mode`, the pointer not yet on it.
    fn rec_closed(mode: OpenMode, t0: Instant) -> IslandState {
        let mut s = st();
        s.apply(Event::OpenMode(mode), t0);
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        assert_eq!(s.view(), View::RecordCompact);
        s
    }

    #[test]
    fn a_click_on_a_mute_group_toggles_that_source_in_every_open_mode() {
        for mode in [OpenMode::Hover, OpenMode::HoverStay, OpenMode::Click] {
            let t0 = Instant::now();
            let mut s = rec_closed(mode, t0);
            for source in [Source::Mic, Source::System] {
                s.apply(Event::RecMuteHot(Some(source)), t0);
                assert_eq!(
                    s.apply(Event::Click(Hit::RecMuteCompact(source)), t0),
                    vec![Effect::RecMute(source)],
                    "{mode:?} {source:?}"
                );
                assert_eq!(s.view(), View::RecordCompact, "{mode:?}: no panel opens");
                assert!(!s.panel_open(), "{mode:?}: no linger either");
            }
            // The reducer does not keep a linger after the click ends.
            s.apply(Event::RecMuteHot(None), t0);
            s.apply(Event::Hover(false), t0);
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}");
        }
    }

    #[test]
    fn a_mute_click_needs_a_recording_on_the_closed_notch() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(
            s.apply(Event::Click(Hit::RecMuteCompact(Source::Mic)), t0),
            vec![]
        );
        open_on(&mut s, Page::Record, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::RecMuteCompact(Source::Mic)), t0),
            vec![],
            "only the REC view's own groups"
        );
    }

    #[test]
    fn resting_on_a_mute_group_opens_no_panel_in_the_hover_modes() {
        for mode in [OpenMode::Hover, OpenMode::HoverStay] {
            let t0 = Instant::now();
            let mut s = rec_closed(mode, t0);
            s.apply(Event::RecMuteHot(Some(Source::Mic)), t0);
            assert_eq!(s.rec_mute_hot(), Some(Source::Mic));
            s.apply(Event::Hover(true), t0 + Duration::from_millis(120));
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}: the dwell opens nothing");
            // Onto the other group, still nothing.
            s.apply(Event::RecMuteHot(Some(Source::System)), t0);
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}");
            // Onto the rest of the notch: it opens as usual.
            s.apply(Event::RecMuteHot(None), t0);
            assert!(matches!(s.view(), View::Panel(_)), "{mode:?}");
        }
    }

    #[test]
    fn hover_and_stay_latches_only_after_leaving_the_mute_group() {
        let t0 = Instant::now();
        let mut s = rec_closed(OpenMode::HoverStay, t0);
        s.apply(Event::RecMuteHot(Some(Source::Mic)), t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::RecordCompact, "nothing was latched on the group");
    }

    #[test]
    fn hovering_the_rest_of_the_rec_notch_opens_the_panel_as_before() {
        for mode in [OpenMode::Hover, OpenMode::HoverStay] {
            let t0 = Instant::now();
            let mut s = rec_closed(mode, t0);
            s.apply(Event::Hover(true), t0);
            assert!(matches!(s.view(), View::Panel(_)), "{mode:?}");
        }
    }

    #[test]
    fn the_hot_group_is_forgotten_when_the_pointer_leaves_or_the_recording_ends() {
        let t0 = Instant::now();
        let mut s = rec_closed(OpenMode::Hover, t0);
        s.apply(Event::RecMuteHot(Some(Source::Mic)), t0);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.rec_mute_hot(), None, "the pointer left");
        s.apply(Event::RecMuteHot(Some(Source::Mic)), t0);
        s.apply(Event::RecStatus(None), t0);
        assert_eq!(s.rec_mute_hot(), None, "no recording, no groups");
        // A hot report off the REC view is ignored.
        s.apply(Event::RecMuteHot(Some(Source::Mic)), t0);
        assert_eq!(s.rec_mute_hot(), None);
    }

    /// The pointer rests on the mic group of the REC view, the dwell passed.
    fn resting_on_mic(mode: OpenMode, t0: Instant) -> IslandState {
        let mut s = rec_closed(mode, t0);
        s.apply(Event::RecMuteHot(Some(Source::Mic)), t0);
        s.apply(Event::Hover(true), t0 + Duration::from_millis(120));
        assert_eq!(s.view(), View::RecordCompact);
        s
    }

    #[test]
    fn leaving_from_a_mute_group_never_opens_or_latches_the_panel() {
        for mode in [OpenMode::Hover, OpenMode::HoverStay] {
            let t0 = Instant::now();
            let mut s = resting_on_mic(mode, t0);
            // `App` tells the hover's end first; the group lets go with it.
            s.apply(Event::Hover(false), t0 + Duration::from_millis(500));
            assert_eq!(s.rec_mute_hot(), None, "{mode:?}");
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}");
            // A late "off the group" changes nothing once the pointer is out.
            s.apply(Event::RecMuteHot(None), t0 + Duration::from_millis(500));
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}");
            assert!(!s.panel_is_open(), "{mode:?}: nothing latched");
        }
    }

    #[test]
    fn a_notice_over_the_rec_view_keeps_the_pointer_on_its_group() {
        for mode in [OpenMode::Hover, OpenMode::HoverStay] {
            let t0 = Instant::now();
            let mut s = resting_on_mic(mode, t0);
            let t1 = t0 + Duration::from_millis(300);
            s.apply(Event::Notice(done("s1")), t1);
            assert!(matches!(s.view(), View::Notice(_)), "{mode:?}");
            assert!(!s.panel_is_open(), "{mode:?}: nothing opens under the notice");
            assert_eq!(s.rec_mute_hot(), Some(Source::Mic), "{mode:?}");
            // The notice runs its time; the pointer never moved.
            s.apply(Event::Tick, t1 + NOTICE_DURATION + Duration::from_millis(10));
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}: no panel after it");
            assert_eq!(s.rec_mute_hot(), Some(Source::Mic), "{mode:?}: the pill is back");
            // Nothing was latched behind the notice either.
            s.apply(Event::Hover(false), t1 + Duration::from_secs(7));
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}");
        }
    }

    #[test]
    fn a_waiting_claude_over_the_rec_view_opens_no_panel_under_the_group() {
        let t0 = Instant::now();
        let mut s = resting_on_mic(OpenMode::Hover, t0);
        // A sticky notice outranks the REC view on the closed notch.
        s.apply(Event::Notice(waiting("s1")), t0 + Duration::from_millis(300));
        assert!(matches!(s.view(), View::Notice(_)));
        assert!(!s.panel_is_open());
        s.apply(
            Event::ClaudeActivity {
                session_id: "s1".into(),
            },
            t0 + Duration::from_millis(600),
        );
        assert_eq!(s.view(), View::RecordCompact);
        assert_eq!(s.rec_mute_hot(), Some(Source::Mic));
    }

    #[test]
    fn groups_that_go_under_the_pointer_leave_the_panel_shut_for_the_visit() {
        let paused = |t0: Instant| RecStatus {
            paused_since: Some(t0),
            ..rec_status(t0)
        };
        for mode in [OpenMode::Hover, OpenMode::HoverStay] {
            let t0 = Instant::now();
            // Paused (the paused view draws no groups).
            let mut s = resting_on_mic(mode, t0);
            s.apply(Event::RecStatus(Some(paused(t0))), t0);
            assert_eq!(s.rec_mute_hot(), None, "{mode:?}");
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}: paused");
            s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}: resumed");
            // Stopped.
            let mut s = resting_on_mic(mode, t0);
            s.apply(Event::RecStatus(None), t0);
            assert_eq!(s.view(), View::Idle, "{mode:?}: stopped");
            // A fullscreen app came and went.
            let mut s = resting_on_mic(mode, t0);
            s.apply(Event::Fullscreen(true), t0);
            s.apply(Event::Fullscreen(false), t0);
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}: after fullscreen");
            // The next visit opens it as usual.
            s.apply(Event::Hover(false), t0);
            s.apply(Event::Hover(true), t0);
            assert!(matches!(s.view(), View::Panel(_)), "{mode:?}: a new visit");
        }
    }

    #[test]
    fn a_paused_recording_has_no_mute_groups() {
        let t0 = Instant::now();
        let mut s = rec_closed(OpenMode::Hover, t0);
        s.apply(
            Event::RecStatus(Some(RecStatus {
                paused_since: Some(t0),
                ..rec_status(t0)
            })),
            t0,
        );
        s.apply(Event::RecMuteHot(Some(Source::Mic)), t0);
        assert_eq!(s.rec_mute_hot(), None);
        assert_eq!(
            s.apply(Event::Click(Hit::RecMuteCompact(Source::Mic)), t0),
            vec![]
        );
    }

    #[test]
    fn the_page_under_a_notice_is_still_the_open_panels() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.panel_page_under(), None);
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        open_on(&mut s, Page::Record, t0);
        assert_eq!(s.panel_page_under(), Some(Page::Record));
        s.apply(Event::Notice(plugged('E')), t0);
        assert!(matches!(s.view(), View::Notice(_)));
        assert_eq!(s.panel_page_under(), Some(Page::Record), "covered, still open");
        leave(&mut s, t0);
        assert_eq!(s.panel_page_under(), None);
    }

    fn rec_entry(name: &str) -> RecEntry {
        RecEntry {
            path: std::path::PathBuf::from(name),
            title: name.into(),
            started_at: chrono::NaiveDateTime::default(),
            duration: Duration::from_secs(42 * 60),
            unfinished: false,
            silent: false,
            transcript: RowTranscript::None,
        }
    }

    #[test]
    fn marks_put_on_show_again_replace_the_list() {
        let mut s = st();
        let t0 = Instant::now();
        s.apply(Event::RecRecent(vec![rec_entry("a.m4a")], 0), t0);
        let mut marked = rec_entry("a.m4a");
        marked.transcript = RowTranscript::Queued;
        s.apply(Event::RecMarks(vec![marked]), t0);
        assert_eq!(s.rec_list()[0].transcript, RowTranscript::Queued);
    }

    #[test]
    fn the_rekam_caption_switch_toggles_captions_only_on_that_page() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.apply(Event::Click(Hit::RecCaptions), t0), vec![]);
        open_on(&mut s, Page::Record, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::RecCaptions), t0),
            vec![Effect::CaptionToggle]
        );
        // The panel stays open: the switch shows the change.
        assert_eq!(s.view(), View::Panel(Page::Record));
    }

    #[test]
    fn the_rekam_buttons_send_their_effects_only_on_that_page() {
        let t0 = Instant::now();
        let mut s = st();
        // Not on the page: nothing.
        for hit in [Hit::RecToggle, Hit::RecFolder] {
            assert_eq!(s.apply(Event::Click(hit), t0), vec![]);
        }
        open_on(&mut s, Page::Record, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::RecToggle), t0),
            vec![Effect::RecToggle]
        );
        let both = crate::model::RecSources {
            mic: true,
            system: true,
        };
        assert_eq!(
            s.apply(Event::Click(Hit::RecSources(both)), t0),
            vec![Effect::RecSources(both)]
        );
        // Pause and mute need a recording.
        assert_eq!(s.apply(Event::Click(Hit::RecPause), t0), vec![]);
        assert_eq!(s.apply(Event::Click(Hit::RecMute(Source::Mic)), t0), vec![]);
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        assert_eq!(s.view(), View::Panel(Page::Record), "the panel stays");
        assert_eq!(
            s.apply(Event::Click(Hit::RecPause), t0),
            vec![Effect::RecPause]
        );
        // The sources are locked while recording.
        assert_eq!(s.apply(Event::Click(Hit::RecSources(both)), t0), vec![]);
        // The mute buttons need a recording and give the source.
        assert_eq!(
            s.apply(Event::Click(Hit::RecMute(Source::Mic)), t0),
            vec![Effect::RecMute(Source::Mic)]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::RecMute(Source::System)), t0),
            vec![Effect::RecMute(Source::System)]
        );
        // Stop is still the toggle.
        assert_eq!(
            s.apply(Event::Click(Hit::RecToggle), t0),
            vec![Effect::RecToggle]
        );
    }

    #[test]
    fn the_quality_row_opens_its_menu() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.apply(Event::Click(Hit::RecQuality), t0), vec![], "off page");
        open_on(&mut s, Page::Record, t0);
        assert_eq!(s.apply(Event::Click(Hit::RecQuality), t0), vec![], "Audio tab");
        s.apply(Event::Click(Hit::RecTab(RecKind::Screen)), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::RecQuality), t0),
            vec![Effect::RecQualityMenu]
        );
    }

    #[test]
    fn keep_disarms_the_discard() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Record, t0);
        let mut status = rec_status(t0);
        status.kind = RecKind::Screen;
        s.apply(Event::RecStatus(Some(status)), t0);
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscard), t0), vec![]);
        assert!(s.screen_discard_armed());
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscardKeep), t0), vec![]);
        assert!(!s.screen_discard_armed());
        // A fresh "Buang" arms again instead of discarding.
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscard), t0), vec![]);
    }

    #[test]
    fn a_device_name_opens_its_menu_on_the_rekam_page_idle_or_recording() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.apply(Event::Click(Hit::RecDevice(Source::Mic)), t0), vec![]);
        open_on(&mut s, Page::Record, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::RecDevice(Source::Mic)), t0),
            vec![Effect::RecDevice(Source::Mic)]
        );
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        assert_eq!(s.view(), View::Panel(Page::Record), "the panel stays");
        assert_eq!(
            s.apply(Event::Click(Hit::RecDevice(Source::System)), t0),
            vec![Effect::RecDevice(Source::System)]
        );
    }

    #[test]
    fn a_recent_recording_reveals_its_file_and_the_folder_opens_with_the_panel_out_of_the_way() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(
            Event::RecRecent(vec![rec_entry("a.m4a"), rec_entry("b.m4a")], 0),
            t0,
        );
        assert_eq!(s.rec_list().len(), 2);
        open_on(&mut s, Page::Record, t0);
        // No such row: nothing.
        assert_eq!(s.apply(Event::Click(Hit::RecOpen(5)), t0), vec![]);
        assert_eq!(
            s.apply(Event::Click(Hit::RecOpen(1)), t0),
            vec![Effect::RecReveal("b.m4a".into())]
        );
        assert!(!matches!(s.view(), View::Panel(_)), "the panel collapsed");
        let mut s = st();
        open_on(&mut s, Page::Record, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::RecFolder), t0),
            vec![Effect::RecOpenFolder]
        );
        assert!(!matches!(s.view(), View::Panel(_)), "the panel collapsed");
        s.apply(Event::RecRecent(vec![], 0), t0);
        assert!(s.rec_list().is_empty());
    }

    #[test]
    fn the_rekam_tile_is_off_by_default() {
        assert!(!Shortcut::Go(Page::Record).default_on());
    }

    // ---- v2: pomodoro ----

    #[test]
    fn priority_pomodoro_over_media() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        assert_eq!(s.view(), View::PomodoroCompact);
        s.apply(Event::Click(Hit::PomoStartPause), t0 + secs(10));
        assert!(matches!(s.pomodoro().status(), PomoStatus::Paused { .. }));
        assert_eq!(s.view(), View::PomodoroCompact, "paused still counts");
        s.apply(Event::Click(Hit::PomoReset), t0 + secs(20));
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn waiting_outranks_pomodoro() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        assert_eq!(s.view(), View::Notice(waiting("s1")));
    }

    #[test]
    fn phase_done_queues_notice_and_sound() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        assert_eq!(s.next_deadline(), Some(t0 + mins(25)));
        let effects = s.apply(Event::Tick, t0 + mins(25));
        assert!(effects.contains(&Effect::PlaySound), "{effects:?}");
        let view = s.view();
        assert_eq!(
            notice_title(&view),
            Some((
                &NoticeKind::Pomodoro,
                "Fokus selesai",
                "Istirahat 5 menit · klik untuk mulai"
            ))
        );
        let View::Notice(n) = &view else { panic!() };
        assert_eq!(
            (n.source.as_str(), n.key.as_str()),
            ("Pomodoro", "pomodoro")
        );
        s.apply(Event::Tick, t0 + mins(25) + secs(5));
        assert_eq!(s.view(), View::PomodoroCompact);
        assert_eq!(s.pomodoro().status(), PomoStatus::Ready);
    }

    #[test]
    fn break_done_notice_names_next_focus_session() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoSkip), t0);
        let effects = s.apply(Event::Click(Hit::PomoSkip), t0 + secs(1));
        assert_eq!(effects, vec![Effect::PlaySound]);
        assert_eq!(
            notice_title(&s.view()),
            Some((
                &NoticeKind::Pomodoro,
                "Istirahat selesai",
                "Fokus sesi 2 dari 4 · klik untuk mulai"
            ))
        );
    }

    #[test]
    fn last_focus_announces_long_break() {
        let t0 = Instant::now();
        let mut s = IslandState::new(
            date(2026, 10, 25),
            PomoSettings {
                sessions: 1,
                ..PomoSettings::default()
            },
        );
        s.apply(Event::Click(Hit::PomoSkip), t0);
        assert_eq!(
            notice_title(&s.view()).map(|t| t.2),
            Some("Istirahat 15 menit · klik untuk mulai")
        );
    }

    #[test]
    fn session_label_never_exceeds_session_count() {
        let t0 = Instant::now();
        let mut s = st();
        // Focus 1 → short break → focus 2 → short break, then lower sessions to 1.
        s.apply(Event::Click(Hit::PomoSkip), t0);
        s.apply(Event::Click(Hit::PomoSkip), t0);
        s.apply(Event::Click(Hit::PomoSkip), t0);
        for _ in 0..3 {
            s.apply(Event::Click(Hit::PomoAdjust(PomoField::Sessions, -1)), t0);
        }
        assert_eq!(s.pomodoro().settings().sessions, 1);
        s.apply(Event::Click(Hit::PomoSkip), t0);
        assert_eq!(
            notice_title(&s.view()).map(|t| t.2),
            Some("Fokus sesi 1 dari 1 · klik untuk mulai")
        );
    }

    #[test]
    fn pomodoro_notices_follow_the_language() {
        i18n::set_lang(i18n::Lang::En);
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoSkip), t0);
        assert_eq!(
            notice_title(&s.view()),
            Some((
                &NoticeKind::Pomodoro,
                "Focus done",
                "5-minute break · click to start"
            ))
        );
        s.apply(Event::Click(Hit::PomoSkip), t0 + secs(1));
        assert_eq!(
            notice_title(&s.view()).map(|t| (t.1, t.2)),
            Some(("Break done", "Focus session 2 of 4 · click to start"))
        );
    }

    #[test]
    fn repeated_skips_replace_the_pomodoro_notice() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoSkip), t0);
        s.apply(Event::Click(Hit::PomoSkip), t0 + secs(1));
        assert_eq!(
            notice_title(&s.view()).map(|t| t.1),
            Some("Istirahat selesai")
        );
        s.apply(Event::Tick, t0 + secs(6));
        assert_eq!(s.view(), View::PomodoroCompact);
    }

    #[test]
    fn click_ready_compact_starts_next_phase() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        s.apply(Event::Tick, t0 + mins(25));
        s.apply(Event::Tick, t0 + mins(25) + secs(5));
        assert_eq!(s.view(), View::PomodoroCompact);
        let at = t0 + mins(26);
        assert_eq!(s.apply(Event::Click(Hit::Body), at), vec![]);
        assert_eq!(s.pomodoro().phase(), Phase::ShortBreak);
        assert_eq!(
            s.pomodoro().status(),
            PomoStatus::Running {
                ends_at: at + mins(5)
            }
        );
    }

    #[test]
    fn click_running_compact_does_not_pause() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        s.apply(Event::Click(Hit::Body), t0 + secs(30));
        assert!(matches!(s.pomodoro().status(), PomoStatus::Running { .. }));
    }

    #[test]
    fn click_pomodoro_notice_starts_next_phase() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        s.apply(Event::Tick, t0 + mins(25));
        let at = t0 + mins(25) + secs(2);
        assert_eq!(s.apply(Event::Click(Hit::Body), at), vec![]);
        assert_eq!(
            s.pomodoro().status(),
            PomoStatus::Running {
                ends_at: at + mins(5)
            }
        );
        assert_eq!(s.view(), View::PomodoroCompact);
    }

    #[test]
    fn input_after_deadline_finishes_phase_first() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        // The deadline passed but its Tick has not arrived yet.
        let effects = s.apply(Event::Click(Hit::PomoStartPause), t0 + mins(25) + secs(1));
        assert!(effects.contains(&Effect::PlaySound));
        assert_ne!(
            s.pomodoro().status(),
            PomoStatus::Paused {
                remaining: Duration::ZERO
            }
        );
        assert_eq!(s.pomodoro().phase(), Phase::ShortBreak);
    }

    #[test]
    fn next_deadline_includes_pomodoro_end() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        s.apply(Event::Notice(app_notice("k1")), t0 + secs(1));
        assert_eq!(s.next_deadline(), Some(t0 + secs(6)));
        s.apply(Event::Tick, t0 + secs(6));
        assert_eq!(s.next_deadline(), Some(t0 + mins(25)));
    }

    #[test]
    fn adjust_emits_save() {
        let t0 = Instant::now();
        let mut s = st();
        let effects = s.apply(Event::Click(Hit::PomoAdjust(PomoField::Focus, 1)), t0);
        assert_eq!(
            effects,
            vec![Effect::SavePomodoro(PomoSettings {
                focus_min: 30,
                ..PomoSettings::default()
            })]
        );
    }

    #[test]
    fn adjust_without_change_saves_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::PomoStartPause), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::PomoAdjust(PomoField::Focus, 1)), t0),
            vec![]
        );
    }

    #[test]
    fn save_sends_clamped_settings() {
        let t0 = Instant::now();
        let mut s = IslandState::new(
            date(2026, 10, 25),
            PomoSettings {
                focus_min: 0,
                ..PomoSettings::default()
            },
        );
        assert_eq!(
            s.apply(Event::Click(Hit::PomoAdjust(PomoField::Sessions, 1)), t0),
            vec![Effect::SavePomodoro(PomoSettings {
                focus_min: 5,
                sessions: 5,
                ..PomoSettings::default()
            })]
        );
    }

    // ---- v2: calendar ----

    fn refresh(from: NaiveDate, to: NaiveDate) -> Effect {
        Effect::RefreshCalendar { from, to }
    }

    #[test]
    fn calendar_starts_on_today_month() {
        let s = st();
        assert_eq!(s.cal_view(), CalView::Month);
        assert_eq!(s.cal_anchor(), date(2026, 10, 25));
        assert_eq!(s.cal_selected(), date(2026, 10, 25));
        // Oct 1 2026 is a Thursday.
        assert_eq!(s.cal_range(), (date(2026, 9, 28), date(2026, 11, 9)));
    }

    #[test]
    fn calendar_nav_moves_anchor_and_requests_range() {
        let t0 = Instant::now();
        let mut s = st();
        let effects = s.apply(Event::Click(Hit::CalNext), t0);
        assert_eq!(s.cal_anchor(), date(2026, 11, 25));
        // Nov 1 2026 is a Sunday.
        let from = date(2026, 10, 26);
        assert_eq!(effects, vec![refresh(from, from + chrono::Days::new(42))]);
        s.apply(Event::Click(Hit::CalPrev), t0);
        s.apply(Event::Click(Hit::CalPrev), t0);
        assert_eq!(s.cal_anchor(), date(2026, 9, 25));
    }

    #[test]
    fn month_nav_clamps_to_month_end() {
        let t0 = Instant::now();
        let mut s = IslandState::new(date(2026, 1, 31), PomoSettings::default());
        s.apply(Event::Click(Hit::CalNext), t0);
        assert_eq!(s.cal_anchor(), date(2026, 2, 28));
    }

    #[test]
    fn week_and_day_nav_and_ranges() {
        let t0 = Instant::now();
        let mut s = st();
        let effects = s.apply(Event::Click(Hit::CalViewSel(CalView::Week)), t0);
        // Oct 25 2026 is a Sunday: its week starts Monday Oct 19.
        assert_eq!(
            effects,
            vec![refresh(date(2026, 10, 19), date(2026, 10, 26))]
        );
        s.apply(Event::Click(Hit::CalNext), t0);
        assert_eq!(s.cal_range(), (date(2026, 10, 26), date(2026, 11, 2)));
        s.apply(Event::Click(Hit::CalViewSel(CalView::Day)), t0);
        assert_eq!(
            s.cal_anchor(),
            date(2026, 10, 25),
            "day view opens on selected"
        );
        let effects = s.apply(Event::Click(Hit::CalPrev), t0);
        assert_eq!(
            effects,
            vec![refresh(date(2026, 10, 24), date(2026, 10, 25))]
        );
        assert_eq!(s.cal_selected(), date(2026, 10, 24));
    }

    #[test]
    fn same_view_selection_requests_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(
            s.apply(Event::Click(Hit::CalViewSel(CalView::Month)), t0),
            vec![]
        );
    }

    #[test]
    fn cal_date_selects_without_moving_month() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(
            s.apply(Event::Click(Hit::CalDate(date(2026, 11, 3))), t0),
            vec![]
        );
        assert_eq!(s.cal_selected(), date(2026, 11, 3));
        assert_eq!(s.cal_anchor(), date(2026, 10, 25));
        s.apply(Event::Click(Hit::CalViewSel(CalView::Day)), t0);
        assert_eq!(s.cal_anchor(), date(2026, 11, 3));
        s.apply(Event::Click(Hit::CalDate(date(2026, 11, 5))), t0);
        assert_eq!(
            s.cal_anchor(),
            date(2026, 11, 5),
            "day view follows selection"
        );
    }

    #[test]
    fn cal_add_opens_editor_on_selected_date() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Click(Hit::CalDate(date(2026, 10, 30))), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::CalAdd), t0),
            vec![Effect::OpenEventEditor {
                event_id: None,
                date: date(2026, 10, 30)
            }]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::CalEvent("ev1".into())), t0),
            vec![Effect::OpenEventEditor {
                event_id: Some("ev1".into()),
                date: date(2026, 10, 30)
            }]
        );
    }

    #[test]
    fn cal_connect_starts_google_login() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(
            s.apply(Event::Click(Hit::CalConnect), t0),
            vec![Effect::ConnectGoogle]
        );
    }

    #[test]
    fn opening_panel_on_calendar_requests_refresh() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(
            s.apply(Event::Hover(true), t0),
            vec![refresh(date(2026, 9, 28), date(2026, 11, 9))]
        );
        // Already showing: no repeat.
        assert_eq!(s.apply(Event::Tick, t0), vec![]);
        s.apply(Event::Wheel(-120), t0);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.apply(Event::Hover(true), t0), vec![], "opens on Pomodoro");
        assert_eq!(
            s.apply(Event::Wheel(120), t0),
            vec![refresh(date(2026, 9, 28), date(2026, 11, 9))],
            "scrolling onto the calendar shows it too"
        );
    }

    #[test]
    fn cal_more_switches_to_day_view() {
        let t0 = Instant::now();
        let mut s = st();
        let effects = s.apply(Event::Click(Hit::CalMore(date(2026, 10, 14))), t0);
        assert_eq!(s.cal_view(), CalView::Day);
        assert_eq!(s.cal_anchor(), date(2026, 10, 14));
        assert_eq!(s.cal_selected(), date(2026, 10, 14));
        assert_eq!(
            effects,
            vec![refresh(date(2026, 10, 14), date(2026, 10, 15))]
        );
    }

    #[test]
    fn cal_more_in_day_view_pages_through_that_day() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Calendar, t0);
        let d = date(2026, 10, 14);
        s.apply(Event::Click(Hit::CalMore(d)), t0);
        assert_eq!((s.cal_view(), s.day_page()), (CalView::Day, 0));
        // Already on that day: next chunk, no new fetch.
        assert_eq!(s.apply(Event::Click(Hit::CalMore(d)), t0), vec![]);
        s.apply(Event::Click(Hit::CalMore(d)), t0);
        assert_eq!(s.day_page(), 2);
        assert_eq!(s.cal_anchor(), d);
    }

    #[test]
    fn day_page_resets_on_navigation_view_change_and_close() {
        let t0 = Instant::now();
        let d = date(2026, 10, 25);
        let paged = |s: &mut IslandState| {
            s.apply(Event::Click(Hit::CalViewSel(CalView::Day)), t0);
            s.apply(Event::Click(Hit::CalMore(d)), t0);
            assert_eq!(s.day_page(), 1);
        };
        let mut s = st();
        open_on(&mut s, Page::Calendar, t0);
        paged(&mut s);
        s.apply(Event::Click(Hit::CalNext), t0);
        assert_eq!(s.day_page(), 0, "next day");

        s.apply(Event::Click(Hit::CalPrev), t0);
        paged(&mut s);
        s.apply(Event::Click(Hit::CalViewSel(CalView::Week)), t0);
        assert_eq!(s.day_page(), 0, "view change");

        paged(&mut s);
        s.apply(Event::Click(Hit::CalDate(date(2026, 10, 26))), t0);
        assert_eq!(s.day_page(), 0, "another date");

        s.apply(Event::Click(Hit::CalDate(d)), t0);
        paged(&mut s);
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.day_page(), 0, "page left the calendar");

        s.apply(Event::Wheel(120), t0);
        paged(&mut s);
        leave(&mut s, t0);
        assert_eq!(s.day_page(), 0, "panel closed");
    }

    #[test]
    fn today_rollover_moves_dates_that_were_today() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Today(date(2026, 10, 26)), t0);
        assert_eq!(s.cal_anchor(), date(2026, 10, 26));
        assert_eq!(s.cal_selected(), date(2026, 10, 26));

        let mut s = st();
        s.apply(Event::Click(Hit::CalDate(date(2026, 10, 20))), t0);
        s.apply(Event::Click(Hit::CalNext), t0);
        s.apply(Event::Today(date(2026, 10, 26)), t0);
        assert_eq!(s.cal_anchor(), date(2026, 11, 25));
        assert_eq!(s.cal_selected(), date(2026, 10, 20));
    }

    // ---- v2: notes ----

    #[test]
    fn note_hits_open_editor() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(
            s.apply(Event::Click(Hit::NoteNew), t0),
            vec![Effect::OpenNoteEditor(None)]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::NoteOpen("n1".into())), t0),
            vec![Effect::OpenNoteEditor(Some("n1".into()))]
        );
    }

    // ---- v2.2: reminders ----

    fn reminder(id: &str) -> Notice {
        Notice {
            key: format!("reminder-{id}"),
            source: "Pengingat".into(),
            title: format!("Minum obat {id}"),
            body: "08.00".into(),
            kind: NoticeKind::Reminder { id: id.into() },
        }
    }

    #[test]
    fn reminder_is_sticky_and_click_marks_it_done() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        assert_eq!(s.next_deadline(), None, "no expiry");
        s.apply(Event::Tick, t0 + secs(600));
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        // Claude activity has nothing to do with it.
        s.apply(
            Event::ClaudeActivity {
                session_id: "r1".into(),
            },
            t0 + secs(601),
        );
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        assert_eq!(
            s.apply(Event::Click(Hit::Body), t0 + secs(602)),
            vec![Effect::ReminderDone("r1".into())]
        );
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn newest_sticky_notice_shows_first() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::Notice(reminder("r2")), t0);
        assert_eq!(s.view(), View::Notice(reminder("r2")));
        assert_eq!(
            s.apply(Event::Click(Hit::Body), t0),
            vec![Effect::ReminderDone("r2".into())]
        );
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        // A newer waiting notice goes above an older reminder.
        s.apply(Event::Notice(reminder("r3")), t0);
        s.apply(Event::Notice(waiting("s2")), t0);
        assert_eq!(s.view(), View::Notice(waiting("s2")));
        assert_eq!(s.apply(Event::Click(Hit::Body), t0), open_session("s2"));
        assert_eq!(s.view(), View::Notice(reminder("r3")));
    }

    #[test]
    fn same_reminder_again_is_not_shown_twice() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::Notice(reminder("r2")), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Notice(reminder("r2")));
        s.apply(Event::Click(Hit::Body), t0);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn temporary_notice_preempts_reminder_then_it_returns() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::Notice(app_notice("k1")), t0);
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Notice(reminder("r1")));
    }

    #[test]
    fn reminder_during_fullscreen_shows_briefly_and_returns_after() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0 + secs(6));
        assert_eq!(s.view(), View::Notice(reminder("r1")));
    }

    #[test]
    fn clicking_the_brief_fullscreen_reminder_marks_it_done() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::Body), t0 + secs(1)),
            vec![Effect::ReminderDone("r1".into())]
        );
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0 + secs(2));
        assert_eq!(s.view(), View::Idle, "not sticky any more");
    }

    #[test]
    fn cleared_reminder_disappears_everywhere() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(reminder("r1")), t0);
        s.apply(Event::Notice(reminder("r2")), t0);
        s.apply(Event::ReminderCleared("r2".into()), t0);
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        s.apply(Event::ReminderCleared("gone".into()), t0);
        assert_eq!(s.view(), View::Notice(reminder("r1")));
        // Also its brief fullscreen copy, showing or queued.
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(app_notice("k1")), t0);
        s.apply(Event::Notice(reminder("r3")), t0);
        s.apply(Event::ReminderCleared("r3".into()), t0);
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Hidden, "the queued copy went too");
        s.apply(Event::ReminderCleared("r1".into()), t0 + secs(5));
        s.apply(Event::Fullscreen(false), t0 + secs(6));
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn strip_shows_newest_sticky_and_click_marks_reminder_done() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(waiting("s1")), t0);
        // The panel is open when the reminder arrives (a reminder that is
        // there before the pointer is, hides the panel: its button is the
        // target).
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Notice(reminder("r1")), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.waiting_strip(), Some(&reminder("r1")));
        assert_eq!(
            s.apply(Event::Click(Hit::Strip), t0),
            vec![Effect::ReminderDone("r1".into())]
        );
        assert_eq!(s.waiting_strip(), Some(&waiting("s1")));
        assert_eq!(s.apply(Event::Click(Hit::Strip), t0), open_session("s1"));
        assert_eq!(s.waiting_strip(), None);
    }

    #[test]
    fn reminder_hits_open_editor_and_page() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(
            s.apply(Event::Click(Hit::ReminderNew), t0),
            vec![Effect::OpenReminderEditor(None)]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::ReminderOpen("r1".into())), t0),
            vec![Effect::OpenReminderEditor(Some("r1".into()))]
        );
        open_on(&mut s, Page::Reminders, t0);
        assert_eq!(s.reminders_page(), 0);
        s.apply(Event::Click(Hit::RemindersMore), t0);
        s.apply(Event::Click(Hit::RemindersMore), t0);
        assert_eq!(s.reminders_page(), 2);
        leave(&mut s, t0);
        assert_eq!(s.reminders_page(), 0);
    }

    #[test]
    fn reminder_page_sits_between_rekam_and_notes() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Pomodoro, t0);
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Record), "Rekam follows Pomodoro");
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Reminders));
        s.apply(Event::Wheel(-120), t0);
        assert_eq!(s.view(), View::Panel(Page::Notes));
    }

    #[test]
    fn notes_more_advances_and_resets_on_close() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        assert_eq!(s.notes_page(), 0);
        s.apply(Event::Click(Hit::NotesMore), t0);
        s.apply(Event::Click(Hit::NotesMore), t0);
        assert_eq!(s.notes_page(), 2);
        leave(&mut s, t0);
        assert_eq!(s.notes_page(), 0);
    }

    // ---- v2.2: lyrics ----

    fn lyric_ready(s: &mut IslandState, t0: Instant) {
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::LyricsSetting(true), t0);
        s.apply(Event::LyricsReady(true), t0);
    }

    #[test]
    fn lyric_view_needs_setting_lyrics_and_playback() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::LyricsReady(true), t0);
        assert_eq!(s.view(), View::MediaCompact, "setting off");
        s.apply(Event::LyricsSetting(true), t0);
        assert_eq!(s.view(), View::MediaLyric);
        s.apply(Event::LyricsReady(false), t0);
        assert_eq!(s.view(), View::MediaCompact, "no synced lyrics");
        s.apply(Event::LyricsReady(true), t0);
        s.apply(Event::Media(Some(media(false))), t0);
        assert_eq!(s.view(), View::MediaCompact, "paused shows the title");
        s.apply(Event::Media(Some(media(true))), t0);
        assert_eq!(s.view(), View::MediaLyric, "same track resumes its lyrics");
        s.apply(Event::Media(None), t0);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn lyric_view_ranks_like_the_compact_media() {
        let t0 = Instant::now();
        let mut s = st();
        lyric_ready(&mut s, t0);
        s.apply(Event::Notice(app_notice("k1")), t0);
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::MediaLyric);
        s.apply(Event::Click(Hit::PomoStartPause), t0 + secs(5));
        assert_eq!(s.view(), View::PomodoroCompact);
        s.apply(Event::Click(Hit::PomoReset), t0 + secs(6));
        s.apply(Event::Hover(true), t0 + secs(6));
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Hover(false), t0 + secs(6));
        s.apply(Event::Fullscreen(true), t0 + secs(6));
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0 + secs(6));
        assert_eq!(s.view(), View::MediaLyric);
        assert_eq!(s.apply(Event::Click(Hit::Body), t0 + secs(7)), vec![]);
    }

    #[test]
    fn a_new_track_waits_for_its_own_lyrics() {
        let t0 = Instant::now();
        let mut s = st();
        lyric_ready(&mut s, t0);
        let next = MediaInfo {
            title: "Another One".into(),
            ..media(true)
        };
        s.apply(Event::Media(Some(next)), t0);
        assert!(!s.lyrics_ready());
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn lyric_button_flips_the_setting_and_saves() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Media, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::LyricsToggle), t0),
            vec![Effect::SaveLyrics(true)]
        );
        assert!(s.lyrics_on());
        assert_eq!(
            s.apply(Event::Click(Hit::LyricsToggle), t0),
            vec![Effect::SaveLyrics(false)]
        );
        assert!(!s.lyrics_on());
        assert_eq!(s.view(), View::Panel(Page::Media));
    }

    #[test]
    fn the_lyrics_card_button_asks_for_the_card_and_changes_nothing_else() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Media, t0);
        let before = s.lyrics_on();
        assert_eq!(
            s.apply(Event::Click(Hit::LyricsCard), t0),
            vec![Effect::ToggleLyricsCard]
        );
        // "Lirik" keeps its meaning: the setting is untouched, the panel stays.
        assert_eq!(s.lyrics_on(), before);
        assert_eq!(s.view(), View::Panel(Page::Media));
    }

    #[test]
    fn the_search_hotkey_opens_it_over_the_page_and_asks_for_the_keyboard() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::SearchClose, t0);
        let effects = s.apply(Event::SearchHotkey, t0);
        assert_eq!(effects, vec![Effect::FocusSearch]);
        assert!(s.search_open());
        assert_eq!(s.view(), View::Panel(Page::Search));
        // Pressed again: it closes, the page it came over is back, and the
        // keyboard goes.
        let effects = s.apply(Event::SearchHotkey, t0);
        assert_eq!(effects, vec![Effect::ReleaseSearchFocus]);
        assert!(!s.search_open());
        assert_ne!(s.view(), View::Panel(Page::Search));
        assert_eq!(s.page(), Page::Notes);
    }

    #[test]
    fn the_search_stays_while_open_and_closes_on_close() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::SearchHotkey, t0);
        assert_eq!(s.view(), View::Panel(Page::Search));
        // The pointer coming and going does not close it.
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Panel(Page::Search));
        // The wheel stays out of it (it is not one of the pages).
        s.apply(Event::Wheel(-120), t0);
        s.apply(Event::Wheel(120), t0);
        assert_eq!(s.view(), View::Panel(Page::Search));
        let effects = s.apply(Event::SearchClose, t0);
        assert_eq!(effects, vec![Effect::ReleaseSearchFocus]);
        assert_ne!(s.view(), View::Panel(Page::Search));
        assert_eq!(s.page(), Page::Calendar);
        // Closing what is closed does nothing.
        assert!(s.apply(Event::SearchClose, t0).is_empty());
    }

    #[test]
    fn the_back_button_returns_to_the_page_and_keeps_the_panel_open() {
        let t0 = Instant::now();
        for page in [Page::Notes, Page::Media, Page::Shortcuts] {
            let mut s = st();
            open_on(&mut s, page, t0);
            s.apply(Event::SearchHotkey, t0);
            assert_eq!(s.view(), View::Panel(Page::Search));
            let effects = s.apply(Event::Click(Hit::SearchBack), t0);
            assert_eq!(effects, vec![Effect::ReleaseSearchFocus]);
            assert_eq!(s.page(), page);
            assert_eq!(s.view(), View::Panel(page));
            assert!(!s.search_open());
            assert!(s.panel_is_open());
        }
    }

    #[test]
    fn the_back_button_with_the_notch_closed_opens_the_last_page() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        leave(&mut s, t0);
        assert!(!s.panel_is_open());
        s.apply(Event::SearchHotkey, t0);
        assert_eq!(s.view(), View::Panel(Page::Search));
        let effects = s.apply(Event::Click(Hit::SearchBack), t0);
        assert_eq!(effects, vec![Effect::ReleaseSearchFocus]);
        assert_eq!(s.view(), View::Panel(Page::Notes));
        assert!(s.panel_is_open());
        // The latch, not the 4 s linger, holds it with the pointer away.
        let later = t0 + ACTIVITY_LINGER + secs(1);
        s.apply(Event::Hover(false), later);
        s.apply(Event::Tick, later);
        assert_eq!(s.view(), View::Panel(Page::Notes));
        assert!(s.panel_is_open());
        // A fresh state: the start page.
        let mut f = st();
        f.apply(Event::SearchHotkey, t0);
        f.apply(Event::Click(Hit::SearchBack), t0);
        assert_eq!(f.view(), View::Panel(Page::Calendar));
        assert!(f.panel_is_open());
        let later = t0 + ACTIVITY_LINGER + secs(1);
        f.apply(Event::Hover(false), later);
        f.apply(Event::Tick, later);
        assert_eq!(f.view(), View::Panel(Page::Calendar));
    }

    #[test]
    fn after_the_back_button_a_click_outside_closes_the_panel() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Media, t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::SearchHotkey, t0);
        s.apply(Event::Click(Hit::SearchBack), t0);
        assert!(s.panel_is_open());
        assert!(s.outside_click_wanted());
        s.apply(Event::Dismiss, t0);
        assert!(!s.panel_is_open());
        assert_ne!(s.view(), View::Panel(Page::Media));
    }

    #[test]
    fn esc_still_collapses_the_panel_unlike_the_back_button() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        s.apply(Event::Hover(false), t0);
        s.apply(Event::SearchHotkey, t0);
        let effects = s.apply(Event::SearchClose, t0);
        assert_eq!(effects, vec![Effect::ReleaseSearchFocus]);
        assert!(!s.panel_is_open());
        assert_eq!(s.page(), Page::Notes);
    }

    #[test]
    fn the_back_button_while_the_search_is_closed_does_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        assert!(s.apply(Event::Click(Hit::SearchBack), t0).is_empty());
        assert!(!s.panel_is_open());
        // Open on a page, no search: still nothing.
        open_on(&mut s, Page::Notes, t0);
        assert!(s.apply(Event::Click(Hit::SearchBack), t0).is_empty());
        assert_eq!(s.view(), View::Panel(Page::Notes));
    }

    #[test]
    fn the_back_page_is_never_the_search() {
        assert_eq!(back_page(Page::Search), Page::Shortcuts);
        assert_eq!(back_page(Page::Notes), Page::Notes);
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::SearchHotkey, t0);
        s.search_prev = Page::Search;
        let effects = s.apply(Event::Click(Hit::SearchBack), t0);
        assert_eq!(effects, vec![Effect::ReleaseSearchFocus]);
        assert_eq!(s.view(), View::Panel(Page::Shortcuts));
    }

    #[test]
    fn a_result_click_runs_it_and_closes_the_search() {
        let t0 = Instant::now();
        let mut s = st();
        // Closed: a stray click on a row does nothing.
        assert!(s.apply(Event::Click(Hit::SearchResult(0)), t0).is_empty());
        s.apply(Event::SearchHotkey, t0);
        let effects = s.apply(Event::Click(Hit::SearchResult(2)), t0);
        assert_eq!(
            effects,
            vec![Effect::SearchRun(2), Effect::ReleaseSearchFocus]
        );
        assert!(!s.search_open());
        assert_ne!(s.view(), View::Panel(Page::Search));
    }

    #[test]
    fn the_search_hotkey_does_nothing_in_fullscreen_and_never_changes_the_page_order() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        assert!(s.apply(Event::SearchHotkey, t0).is_empty());
        assert!(!s.search_open());
        s.apply(Event::Fullscreen(false), t0);
        // Opened twice over itself, the page to return to is still the real one.
        open_on(&mut s, Page::Media, t0);
        s.apply(Event::SearchHotkey, t0);
        s.apply(Event::SearchClose, t0);
        s.apply(Event::SearchHotkey, t0);
        s.apply(Event::SearchClose, t0);
        assert_eq!(s.page(), Page::Media);
        assert!(!s.pages().visible().contains(&Page::Search));
    }

    #[test]
    fn print_screen_asks_for_the_capture_and_shuts_an_open_panel_or_search_first() {
        let t0 = Instant::now();
        // No panel: the capture is asked for, nothing else changes.
        let mut s = st();
        assert_eq!(s.apply(Event::PrintScreen, t0), vec![Effect::RunCapture]);
        assert!(!matches!(s.view(), View::Panel(_)));
        // An open panel collapses, like the Screenshot tile's click.
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        let effects = s.apply(Event::PrintScreen, t0);
        assert_eq!(effects, vec![Effect::RunCapture]);
        assert!(!matches!(s.view(), View::Panel(_)));
        // The open search closes (and lets go of the keyboard) too.
        let mut s = st();
        s.apply(Event::SearchHotkey, t0);
        assert!(s.search_open());
        let effects = s.apply(Event::PrintScreen, t0);
        assert!(effects.contains(&Effect::RunCapture));
        assert!(!s.search_open());
        assert!(!matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn print_screen_during_a_notice_still_shuts_the_panel_held_under_it() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        // The hovered panel stays held while a notice shows over it.
        s.apply(Event::Notice(app_notice("k1")), t0);
        assert_eq!(s.view(), View::Notice(app_notice("k1")));
        assert!(s.panel_open(), "the panel is held under the notice");
        assert_eq!(s.apply(Event::PrintScreen, t0), vec![Effect::RunCapture]);
        // Shut, so it cannot come back once the notice ends and be in the
        // picture.
        assert!(!s.panel_open());
        s.apply(Event::Tick, t0 + Duration::from_secs(60));
        assert!(!matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn the_clipboard_hotkey_over_the_search_closes_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::SearchHotkey, t0);
        let effects = s.apply(Event::ClipHotkey, t0);
        assert_eq!(effects, vec![Effect::ReleaseSearchFocus]);
        assert!(!s.search_open());
        assert_eq!(s.view(), View::Panel(Page::Clipboard), "the new page stays");
        // Opened again, it comes back to the Clipboard page.
        s.apply(Event::SearchHotkey, t0);
        assert_eq!(
            s.apply(Event::SearchClose, t0),
            vec![Effect::ReleaseSearchFocus]
        );
        assert_eq!(s.page(), Page::Clipboard);
    }

    #[test]
    fn files_dragged_over_the_search_close_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::SearchHotkey, t0);
        let effects = s.apply(Event::ShelfDrag(true), t0);
        assert_eq!(effects, vec![Effect::ReleaseSearchFocus]);
        assert!(!s.search_open());
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        // The drag ends away from the island: the panel shuts, no search.
        assert!(s.apply(Event::ShelfDrag(false), t0).is_empty());
        assert!(!matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn a_mole_strip_click_over_the_search_closes_it_on_the_log() {
        let t0 = Instant::now();
        let mut s = st();
        let failed = mole_notice(NoticeKind::MoleFailed);
        s.apply(Event::Notice(failed.clone()), t0);
        s.apply(Event::Notice(failed.clone()), t0);
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.waiting_strip(), Some(&failed));
        s.apply(Event::SearchHotkey, t0);
        assert_eq!(s.view(), View::Panel(Page::Search));
        let effects = s.apply(Event::Click(Hit::Strip), t0);
        assert!(effects.contains(&Effect::ReleaseSearchFocus), "{effects:?}");
        assert!(!s.search_open());
        assert_eq!(s.view(), View::Panel(Page::System));
        assert_eq!(s.cleaner().unwrap().mode, CleanMode::Mole);
    }

    #[test]
    fn the_search_takes_the_keyboard_from_the_cli_and_clipboard_fields_without_handing_it_back() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Cli, t0);
        s.apply(Event::CliFocus(true), t0);
        // No ReleaseCliFocus after FocusSearch: that would hand the keyboard
        // to the window before and close the search at once.
        let effects = s.apply(Event::SearchHotkey, t0);
        assert_eq!(effects, vec![Effect::FocusSearch]);
        assert!(s.search_open() && !s.cli_focused());
        assert_eq!(
            s.apply(Event::SearchClose, t0),
            vec![Effect::ReleaseSearchFocus]
        );
        assert_eq!(s.page(), Page::Cli);

        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::ClipFocus(true), t0);
        let effects = s.apply(Event::SearchHotkey, t0);
        assert_eq!(effects, vec![Effect::FocusSearch]);
        assert!(s.search_open() && !s.clip_focused());
        assert_eq!(s.view(), View::Panel(Page::Search));
    }

    #[test]
    fn the_tray_opens_the_search_or_focuses_it_but_never_closes_it() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.apply(Event::SearchOpen, t0), vec![Effect::FocusSearch]);
        assert!(s.search_open());
        // Open already: the field takes the keyboard again, it stays open.
        assert_eq!(s.apply(Event::SearchOpen, t0), vec![Effect::FocusSearch]);
        assert!(s.search_open());
        assert_eq!(s.view(), View::Panel(Page::Search));
        // Hidden under a fullscreen app: nothing.
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        assert!(s.apply(Event::SearchOpen, t0).is_empty());
        assert!(!s.search_open());
    }

    #[test]
    fn a_custom_tile_collapses_the_panel_and_runs_that_tile() {
        use crate::tiles::{CustomKind, CustomTile};
        let t0 = Instant::now();
        let mut s = st();
        let own = CustomTile::new("Gmail", CustomKind::Url, "https://mail.google.com").unwrap();
        let mut tiles = ShortcutTiles::default();
        tiles.toggle(0);
        tiles.add(own.clone());
        s.apply(Event::ShortcutTiles(tiles), t0);
        // Shown: the default tiles but one, then Gmail right after them.
        let own_at = ShortcutTiles::default().shown() - 1;
        assert_eq!(s.tiles().len(), own_at + 1);
        open_on(&mut s, Page::Shortcuts, t0);
        let effects = s.apply(Event::Click(Hit::CustomTile(own_at)), t0);
        assert_eq!(effects, vec![Effect::RunCustom(own)]);
        // A place that is not a custom tile, or past the end: nothing.
        let mut s2 = st();
        s2.apply(Event::ShortcutTiles(ShortcutTiles::default()), t0);
        open_on(&mut s2, Page::Shortcuts, t0);
        assert!(s2.apply(Event::Click(Hit::CustomTile(0)), t0).is_empty());
        assert!(s2.apply(Event::Click(Hit::CustomTile(40)), t0).is_empty());
    }

    #[test]
    fn files_dragged_over_the_island_open_the_shelf_and_hold_it_until_they_leave() {
        let t0 = Instant::now();
        let mut s = st();
        assert!(!matches!(s.view(), View::Panel(_)));
        s.apply(Event::ShelfDrag(true), t0);
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        // They leave without a drop: the panel goes with them.
        s.apply(Event::ShelfDrag(false), t0);
        assert!(!matches!(s.view(), View::Panel(_)));
        // Dropped and the pointer arrives: hover holds the shelf, and the end
        // of the drop's hold does not close it.
        s.apply(Event::ShelfDrag(true), t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::ShelfDrag(false), t0);
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        // The reducer ignores the paths themselves: `App` keeps them.
        let effects = s.apply(Event::ShelfDrop(vec!["a.txt".into()]), t0);
        assert!(effects.is_empty());
        // A game on top: nothing opens.
        let mut g = st();
        g.apply(Event::Fullscreen(true), t0);
        g.apply(Event::ShelfDrag(true), t0);
        assert!(!matches!(g.view(), View::Panel(_)));
    }

    // ---- v3.3: a drop opens the shelf and keeps it ----

    #[test]
    fn a_drop_keeps_the_shelf_open_after_the_drag_ends() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::ShelfDrag(true), t0);
        s.apply(Event::ShelfDropped, t0);
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        // The drag's own end (an empty drop, the 600 ms leave) and a long
        // wait change nothing: the drop latched the panel.
        s.apply(Event::ShelfDrag(false), t0);
        s.apply(Event::Tick, t0 + secs(60));
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        assert!(s.outside_click_wanted());
    }

    #[test]
    fn the_drop_visit_leaving_does_not_close_it() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::Hover, t0);
        s.apply(Event::ShelfDropped, t0);
        s.apply(Event::Hover(true), t0 + secs(1));
        s.apply(Event::Hover(false), t0 + secs(2));
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        assert!(s.outside_click_wanted());
    }

    #[test]
    fn a_leave_before_the_dwell_also_ends_the_drop_visit() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::Hover, t0);
        assert!(!s.shelf_drop_here());
        s.apply(Event::ShelfDropped, t0);
        assert!(s.shelf_drop_here());
        // The pointer left before the dwell: no Hover(false) will come.
        s.apply(Event::ShelfDropLeft, t0 + secs(1));
        assert!(!s.shelf_drop_here());
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        // The next visit is an ordinary one: hover holds it, leaving closes it.
        s.apply(Event::Hover(true), t0 + secs(2));
        s.apply(Event::Hover(false), t0 + secs(3));
        assert!(!matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn after_a_drop_a_new_visit_hands_the_panel_to_hover() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::Hover, t0);
        s.apply(Event::ShelfDropped, t0);
        s.apply(Event::Hover(true), t0 + secs(1));
        s.apply(Event::Hover(false), t0 + secs(2));
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        // Back over the panel: hover holds it now, no click outside needed.
        s.apply(Event::Hover(true), t0 + secs(3));
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        assert!(!s.outside_click_wanted());
        s.apply(Event::Hover(false), t0 + secs(4));
        assert!(!matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn a_click_outside_closes_the_dropped_shelf() {
        let t0 = Instant::now();
        let mut s = mode(OpenMode::Hover, t0);
        s.apply(Event::ShelfDropped, t0);
        s.apply(Event::Dismiss, t0 + secs(1));
        assert!(!matches!(s.view(), View::Panel(_)));
        assert!(!s.outside_click_wanted());
        // Under the pointer it stays shut until the pointer comes back.
        let mut s = mode(OpenMode::Hover, t0);
        s.apply(Event::ShelfDropped, t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Dismiss, t0 + secs(1));
        assert!(!matches!(s.view(), View::Panel(_)));
        s.apply(Event::Hover(false), t0 + secs(2));
        assert!(!matches!(s.view(), View::Panel(_)));
        s.apply(Event::Hover(true), t0 + secs(3));
        assert_eq!(s.view(), View::Panel(Page::Shelf));
    }

    #[test]
    fn a_drop_in_click_or_hover_stay_mode_stays_until_a_click_outside() {
        let t0 = Instant::now();
        for m in [OpenMode::HoverStay, OpenMode::Click] {
            let mut s = mode(m, t0);
            s.apply(Event::ShelfDropped, t0);
            assert_eq!(s.view(), View::Panel(Page::Shelf), "{m:?}");
            for i in 1..=3u64 {
                s.apply(Event::Hover(true), t0 + secs(2 * i));
                s.apply(Event::Hover(false), t0 + secs(2 * i + 1));
                assert_eq!(s.view(), View::Panel(Page::Shelf), "{m:?}");
                assert!(s.outside_click_wanted(), "{m:?}");
            }
            s.apply(Event::Dismiss, t0 + secs(20));
            assert!(!matches!(s.view(), View::Panel(_)), "{m:?}");
        }
    }

    #[test]
    fn a_sign_pick_collapses_the_panel_like_a_card_click() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Shelf, t0);
        assert_eq!(s.apply(Event::ShelfSign(1), t0), vec![Effect::ShelfSign(1)]);
        assert!(!s.panel_is_open());
        // The same collapse as opening the card.
        let mut o = st();
        open_on(&mut o, Page::Shelf, t0);
        o.apply(Event::Click(Hit::ShelfCard(1)), t0);
        assert_eq!(s.view(), o.view());
        // Another page: nothing.
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        assert!(s.apply(Event::ShelfSign(1), t0).is_empty());
    }

    #[test]
    fn a_card_click_or_page_change_ends_the_drop_hold() {
        let t0 = Instant::now();
        // A card opens its file and collapses the panel, latch and all.
        let mut s = mode(OpenMode::Hover, t0);
        s.apply(Event::ShelfDropped, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::ShelfCard(0)), t0 + secs(1)),
            vec![Effect::ShelfOpen(0)]
        );
        assert!(!matches!(s.view(), View::Panel(_)));
        assert!(!s.latched);
        // A page turned with the pointer on it hands the panel to hover.
        let mut s = mode(OpenMode::Hover, t0);
        s.apply(Event::ShelfDropped, t0);
        s.apply(Event::Hover(true), t0 + secs(1));
        s.apply(Event::Wheel(-120), t0 + secs(2));
        assert_ne!(s.page(), Page::Shelf);
        assert!(!s.latched);
        assert!(!s.shelf_drop_here());
        leave(&mut s, t0 + secs(3));
        assert!(!matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn a_drop_during_fullscreen_opens_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::ShelfDropped, t0);
        assert!(!matches!(s.view(), View::Panel(_)));
        // Nothing was latched behind the game.
        s.apply(Event::Fullscreen(false), t0 + secs(1));
        assert!(!matches!(s.view(), View::Panel(_)));
        assert!(!s.outside_click_wanted());
    }

    #[test]
    fn the_drop_targets_own_report_is_for_app_and_the_reducer_ignores_it() {
        let t0 = Instant::now();
        let mut s = st();
        assert!(s.apply(Event::ShelfDragOver(true), t0).is_empty());
        assert!(
            !matches!(s.view(), View::Panel(_)),
            "App turns it into ShelfDrag"
        );
    }

    #[test]
    fn the_shelf_cards_work_only_while_its_page_is_open() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        for hit in [Hit::ShelfCard(0), Hit::ShelfRemove(0), Hit::ShelfClear] {
            assert!(s.apply(Event::Click(hit), t0).is_empty());
        }
        open_on(&mut s, Page::Shelf, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::ShelfRemove(2)), t0),
            vec![Effect::ShelfRemove(2)]
        );
        assert_eq!(
            s.apply(Event::Click(Hit::ShelfClear), t0),
            vec![Effect::ShelfClear]
        );
        // A card opens its file once the panel is out of the way.
        assert_eq!(
            s.apply(Event::Click(Hit::ShelfCard(1)), t0),
            vec![Effect::ShelfOpen(1)]
        );
        assert!(!s.panel_is_open());
    }

    #[test]
    fn a_click_on_the_preview_back_or_image_asks_to_close_it_on_the_shelf_only() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        for hit in [Hit::ShelfPreviewBack, Hit::ShelfPreviewImage] {
            assert!(s.apply(Event::Click(hit), t0).is_empty());
        }
        open_on(&mut s, Page::Shelf, t0);
        for hit in [Hit::ShelfPreviewBack, Hit::ShelfPreviewImage] {
            assert_eq!(
                s.apply(Event::Click(hit), t0),
                vec![Effect::ShelfPreviewClose]
            );
            // The panel stays: the cards come back, nothing collapses.
            assert!(s.panel_is_open());
            assert_eq!(s.view(), View::Panel(Page::Shelf));
        }
    }

    // ---- The phone link over the shelf ----

    #[test]
    fn files_arriving_open_a_closed_panel_on_the_shelf_latched_at_the_receiving_view() {
        let t0 = Instant::now();
        let mut s = st();
        assert!(!s.panel_is_open());
        assert!(s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0).is_empty());
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        assert_eq!(s.phone_stage(), Some(PhoneStage::Receiving));
        // Latched like a drop: it stays when nobody hovers, until a click
        // outside.
        assert!(s.outside_click_wanted());
        s.apply(Event::Dismiss, t0 + secs(1));
        assert!(!s.panel_is_open());
        // The stage is kept for the next visit.
        assert_eq!(s.phone_stage(), Some(PhoneStage::Receiving));
    }

    #[test]
    fn a_phone_asking_over_another_page_goes_to_the_shelf() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0);
        assert_eq!(s.view(), View::Panel(Page::Shelf));
        assert_eq!(s.phone_stage(), Some(PhoneStage::Receiving));
    }

    #[test]
    fn a_phone_asking_during_fullscreen_opens_nothing_and_sets_no_stage() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0);
        assert!(!matches!(s.view(), View::Panel(_)));
        s.apply(Event::Fullscreen(false), t0 + secs(1));
        assert!(!matches!(s.view(), View::Panel(_)));
        assert_eq!(s.phone_stage(), None);
        assert!(!s.outside_click_wanted());
    }

    #[test]
    fn hover_mode_hands_a_phone_opened_panel_to_the_next_visit_like_a_drop() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0);
        assert!(s.shelf_drop_here(), "the visit it came in is the drop's own");
        s.apply(Event::ShelfDropLeft, t0 + secs(1));
        s.apply(Event::Hover(true), t0 + secs(2));
        // The next visit hands the panel to hover: leaving closes it.
        s.apply(Event::Hover(false), t0 + secs(3));
        s.apply(Event::Dismiss, t0 + secs(3));
        assert!(!s.panel_is_open());
    }

    #[test]
    fn the_phone_stage_shows_only_over_the_shelf_page() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PhoneAttention(PhoneStage::Qr), t0);
        assert_eq!(s.phone_stage(), Some(PhoneStage::Qr));
        open_on(&mut s, Page::Notes, t0);
        assert_eq!(s.phone_stage(), None, "another page shows nothing of it");
        open_on(&mut s, Page::Shelf, t0);
        assert_eq!(s.phone_stage(), Some(PhoneStage::Qr), "and it is kept");
    }

    #[test]
    fn the_stage_event_reaches_a_stage_kept_while_another_page_shows() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0);
        open_on(&mut s, Page::Notes, t0);
        assert_eq!(s.phone_stage(), None);
        assert_eq!(s.phone_stage_kept(), Some(PhoneStage::Receiving));
        s.apply(Event::PhoneStage(Some(PhoneStage::Qr)), t0);
        assert_eq!(s.phone_stage_kept(), Some(PhoneStage::Qr));
        s.apply(Event::PhoneStage(None), t0);
        assert_eq!(s.phone_stage_kept(), None);
        open_on(&mut s, Page::Shelf, t0);
        assert_eq!(s.phone_stage(), None, "no dead view on the way back");
    }

    #[test]
    fn the_stage_event_sets_and_clears_the_stage_without_opening_anything() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PhoneStage(Some(PhoneStage::Receiving)), t0);
        assert!(!s.panel_is_open(), "no panel was opened");
        open_on(&mut s, Page::Shelf, t0);
        assert_eq!(s.phone_stage(), Some(PhoneStage::Receiving));
        s.apply(Event::PhoneStage(None), t0);
        assert_eq!(s.phone_stage(), None);
    }

    #[test]
    fn the_hp_pill_starts_the_link_only_on_the_open_shelf_without_a_stage() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        assert!(s.apply(Event::Click(Hit::ShelfPhone), t0).is_empty());
        open_on(&mut s, Page::Shelf, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::ShelfPhone), t0),
            vec![Effect::PhoneStart]
        );
        // With a stage the shelf's own header is not what shows.
        s.apply(Event::PhoneStage(Some(PhoneStage::Qr)), t0);
        assert!(s.apply(Event::Click(Hit::ShelfPhone), t0).is_empty());
    }

    #[test]
    fn back_and_done_end_the_stage_and_ask_the_app_what_to_do_with_the_session() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PhoneAttention(PhoneStage::Qr), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::PhoneBack), t0),
            vec![Effect::PhoneBack]
        );
        assert_eq!(s.phone_stage(), None);
        s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::PhoneDone), t0),
            vec![Effect::PhoneStop]
        );
        assert_eq!(s.phone_stage(), None);
        // The panel stays on the shelf, which shows as before.
        assert_eq!(s.view(), View::Panel(Page::Shelf));
    }

    #[test]
    fn each_phone_button_counts_only_at_its_own_stage() {
        let t0 = Instant::now();
        let mut s = st();
        let hits = [
            Hit::PhoneBack,
            Hit::PhoneNewQr,
            Hit::PhoneShowQr,
            Hit::PhoneCancel,
            Hit::PhoneDone,
            Hit::PhoneCopyLink,
        ];
        let effects = |s: &mut IslandState, stage: PhoneStage| {
            let mut out = Vec::new();
            for hit in &hits {
                // A fresh stage each time: Back and Done clear it.
                s.apply(Event::PhoneAttention(stage), t0);
                out.push(s.apply(Event::Click(hit.clone()), t0));
            }
            out
        };
        let qr = effects(&mut s, PhoneStage::Qr);
        assert_eq!(qr[0], vec![Effect::PhoneBack]);
        assert_eq!(qr[1], vec![Effect::PhoneNewQr]);
        assert_eq!(qr[5], vec![Effect::PhoneCopyLink]);
        assert!(qr[2..5].iter().all(Vec::is_empty));
        let recv = effects(&mut s, PhoneStage::Receiving);
        assert_eq!(recv[0], vec![Effect::PhoneBack]);
        assert_eq!(recv[3], vec![Effect::PhoneCancel]);
        assert_eq!(recv[4], vec![Effect::PhoneStop]);
        assert!(recv[1].is_empty());
        assert!(recv[5].is_empty(), "the copy icon is the QR view's only");
        // The small QR button flips the receiving view to the code.
        s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0);
        assert!(s.apply(Event::Click(Hit::PhoneShowQr), t0).is_empty());
        assert_eq!(s.phone_stage(), Some(PhoneStage::Qr));
    }

    #[test]
    fn the_net_switch_counts_only_at_the_qr_stage() {
        use crate::config::PhoneNet;
        let t0 = Instant::now();
        let mut s = st();
        let hit = || Event::Click(Hit::PhoneNet(PhoneNet::Tailscale));
        // No phone stage at all.
        assert!(s.apply(hit(), t0).is_empty());
        s.apply(Event::PhoneAttention(PhoneStage::Qr), t0);
        assert_eq!(s.apply(hit(), t0), vec![Effect::PhoneNet(PhoneNet::Tailscale)]);
        s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0);
        assert!(s.apply(hit(), t0).is_empty());
    }

    #[test]
    fn a_phone_hit_with_the_page_not_showing_does_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0);
        // Another page is open: the stage is kept but not on screen.
        open_on(&mut s, Page::Notes, t0);
        for hit in [
            Hit::PhoneNewQr,
            Hit::PhoneBack,
            Hit::PhoneDone,
            Hit::PhoneCopyLink,
            Hit::ShelfPhone,
        ] {
            assert!(s.apply(Event::Click(hit), t0).is_empty());
        }
        // And with the panel shut.
        let mut s = st();
        s.apply(Event::PhoneAttention(PhoneStage::Receiving), t0);
        s.apply(Event::Dismiss, t0 + secs(1));
        assert!(!s.panel_is_open());
        assert!(s.apply(Event::Click(Hit::PhoneDone), t0 + secs(1)).is_empty());
        assert_eq!(s.phone_stage(), Some(PhoneStage::Receiving), "untouched");
    }

    #[test]
    fn timeline_is_kept_and_rebased_on_play_pause() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        let t = Timeline {
            position_ms: 10_000,
            end_ms: 200_000,
            updated: t0,
            rate: 1.0,
        };
        s.apply(Event::MediaTimeline(Some(t)), t0);
        assert_eq!(s.timeline(), Some(&t));
        // Paused 3 s later: the position freezes there.
        let paused = t0 + secs(3);
        s.apply(Event::Media(Some(media(false))), paused);
        let frozen = Timeline {
            position_ms: 13_000,
            end_ms: 200_000,
            updated: paused,
            rate: 1.0,
        };
        assert_eq!(s.timeline(), Some(&frozen));
        // A minute later it resumes from there.
        let resumed = paused + secs(60);
        s.apply(Event::Media(Some(media(true))), resumed);
        assert_eq!(
            s.timeline(),
            Some(&Timeline {
                updated: resumed,
                rate: 1.0,
                ..frozen
            })
        );
        // A fresh timeline from the watcher wins.
        s.apply(Event::MediaTimeline(Some(t)), resumed);
        assert_eq!(s.timeline(), Some(&t));
        s.apply(Event::MediaTimeline(None), resumed);
        assert_eq!(s.timeline(), None);
    }

    // ---- The screenshot preview (Run 8) ----

    /// Screenshot `id`'s preview: 8 s, the file kept when ignored (the
    /// default) or deleted (`delete`, the opt-in).
    fn shot(id: u64, delete: bool) -> Notice {
        Notice {
            key: format!("shot-{id}"),
            source: "Screenshot".into(),
            title: "Screenshot".into(),
            body: String::new(),
            kind: NoticeKind::Screenshot {
                shot: id,
                secs: 8,
                delete_if_ignored: delete,
            },
        }
    }

    fn deletes(effects: &[Effect]) -> usize {
        effects
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    Effect::Shot(ShotAction::Delete(_) | ShotAction::DeleteIgnored(_))
                )
            })
            .count()
    }

    /// Every effect of `events` applied in order at their times.
    fn run(s: &mut IslandState, events: Vec<(Event, Instant)>) -> Vec<Effect> {
        events
            .into_iter()
            .flat_map(|(e, at)| s.apply(e, at))
            .collect()
    }

    #[test]
    fn an_ignored_preview_goes_after_eight_seconds_and_keeps_the_file() {
        let t0 = Instant::now();
        let mut s = st();
        assert!(s.apply(Event::Notice(shot(1, false)), t0).is_empty());
        assert_eq!(s.view(), View::Notice(shot(1, false)));
        assert!(s.has_shot(1));
        assert_eq!(s.next_deadline(), Some(t0 + secs(8)));
        assert!(s.apply(Event::Tick, t0 + secs(7)).is_empty());
        assert_eq!(s.view(), View::Notice(shot(1, false)));
        let fx = s.apply(Event::Tick, t0 + secs(8));
        assert_eq!(deletes(&fx), 0, "Simpan is the default: kept");
        assert_eq!(s.view(), View::Idle);
        assert!(!s.has_shot(1));
    }

    #[test]
    fn the_default_never_deletes_without_the_hapus_click() {
        let t0 = Instant::now();
        // Timeout, Body click, Salin lagi, Simpan, a newer shot, fullscreen,
        // the pointer holding it: none of them asks for a delete.
        let cases: Vec<Vec<(Event, Duration)>> = vec![
            vec![(Event::Tick, secs(30))],
            vec![(Event::Click(Hit::Body), secs(1))],
            vec![(Event::Click(Hit::ShotCopy(1)), secs(1))],
            vec![(Event::Click(Hit::ShotKeep(1)), secs(1))],
            vec![(Event::Click(Hit::ShotOpen(1)), secs(1))],
            vec![
                (Event::Notice(shot(2, false)), secs(2)),
                (Event::Tick, secs(60)),
            ],
            vec![(Event::Fullscreen(true), secs(1)), (Event::Tick, secs(60))],
            vec![
                (Event::Hover(true), secs(1)),
                (Event::Tick, secs(30)),
                (Event::Hover(false), secs(31)),
                (Event::Tick, secs(40)),
            ],
        ];
        for case in cases {
            let mut s = st();
            let mut fx = s.apply(Event::Notice(shot(1, false)), t0);
            fx.extend(run(
                &mut s,
                case.iter().map(|(e, d)| (e.clone(), t0 + *d)).collect(),
            ));
            assert_eq!(deletes(&fx), 0, "{case:?}");
        }
        // Only the Hapus click.
        let mut s = st();
        s.apply(Event::Notice(shot(1, false)), t0);
        let fx = s.apply(Event::Click(Hit::ShotDelete(1)), t0 + secs(1));
        assert_eq!(fx, [Effect::Shot(ShotAction::Delete(1))]);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn buttons_close_the_preview_and_name_their_action() {
        let t0 = Instant::now();
        for (hit, action) in [
            (Hit::ShotCopy(1), ShotAction::Copy(1)),
            (Hit::ShotKeep(1), ShotAction::Keep(1)),
        ] {
            let mut s = st();
            s.apply(Event::Notice(shot(1, true)), t0);
            assert_eq!(
                s.apply(Event::Click(hit), t0 + secs(1)),
                [Effect::Shot(action)]
            );
            assert!(!s.has_shot(1));
            // Long after: nothing more, the opt-in delete included.
            assert!(s.apply(Event::Tick, t0 + secs(60)).is_empty());
        }
        // A button of another (older) shot does nothing.
        let mut s = st();
        s.apply(Event::Notice(shot(2, false)), t0);
        assert!(s.apply(Event::Click(Hit::ShotDelete(1)), t0).is_empty());
        assert!(s.has_shot(2));
        // The thumbnail opens the file and the preview stays.
        assert_eq!(
            s.apply(Event::Click(Hit::ShotOpen(2)), t0),
            [Effect::Shot(ShotAction::Open(2))]
        );
        assert!(s.has_shot(2));
    }

    #[test]
    fn hapus_on_ignore_deletes_only_after_the_full_time() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(shot(1, true)), t0);
        assert_eq!(deletes(&s.apply(Event::Tick, t0 + secs(7))), 0);
        let fx = s.apply(Event::Tick, t0 + secs(8));
        assert_eq!(fx, [Effect::Shot(ShotAction::DeleteIgnored(1))]);
        assert_eq!(s.view(), View::Idle);
        assert!(s.apply(Event::Tick, t0 + secs(20)).is_empty(), "once");
        // Never when it did not run its time untouched.
        let cases: Vec<Vec<(Event, Duration)>> = vec![
            vec![(Event::Click(Hit::Body), secs(3))],
            vec![(Event::Notice(shot(2, false)), secs(3))],
            vec![(Event::Fullscreen(true), secs(3))],
            vec![
                (Event::Hover(true), secs(3)),
                (Event::Hover(false), secs(4)),
            ],
            vec![(Event::Click(Hit::ShotOpen(1)), secs(3))],
        ];
        for case in cases {
            let mut s = st();
            let mut fx = s.apply(Event::Notice(shot(1, true)), t0);
            fx.extend(run(
                &mut s,
                case.iter().map(|(e, d)| (e.clone(), t0 + *d)).collect(),
            ));
            fx.extend(s.apply(Event::Tick, t0 + secs(60)));
            assert_eq!(deletes(&fx), 0, "{case:?}");
        }
    }

    #[test]
    fn the_preview_waits_for_its_turn_and_counts_from_then() {
        let t0 = Instant::now();
        let mut s = st();
        let other = Notice {
            kind: NoticeKind::CleanDone,
            ..copied("x")
        };
        s.apply(Event::Notice(other.clone()), t0);
        s.apply(Event::Notice(shot(1, true)), t0 + secs(1));
        // It never removes another kind of notice.
        assert_eq!(s.view(), View::Notice(other));
        assert!(s.has_shot(1));
        // Current at 5 s, so it ends at 13 s.
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Notice(shot(1, true)));
        assert_eq!(deletes(&s.apply(Event::Tick, t0 + secs(12))), 0);
        assert_eq!(deletes(&s.apply(Event::Tick, t0 + secs(13))), 1);
    }

    #[test]
    fn the_pointer_holds_the_preview_then_two_seconds_more() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(shot(1, false)), t0);
        s.apply(Event::Hover(true), t0 + secs(6));
        assert_eq!(s.next_deadline(), None, "no expiry under the pointer");
        s.apply(Event::Tick, t0 + secs(20));
        assert_eq!(s.view(), View::Notice(shot(1, false)));
        // A click right before leaving still lands.
        s.apply(Event::Hover(false), t0 + secs(21));
        assert_eq!(s.next_deadline(), Some(t0 + secs(23)));
        s.apply(Event::Tick, t0 + secs(22));
        assert_eq!(s.view(), View::Notice(shot(1, false)));
        s.apply(Event::Tick, t0 + secs(23));
        assert_eq!(s.view(), View::Idle);
        // Leaving early keeps the full time.
        let mut s = st();
        s.apply(Event::Notice(shot(1, false)), t0);
        s.apply(Event::Hover(true), t0 + secs(1));
        s.apply(Event::Hover(false), t0 + secs(2));
        assert_eq!(s.next_deadline(), Some(t0 + secs(8)));
    }

    #[test]
    fn a_newer_screenshot_replaces_previews_and_copied_only() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(copied("x")), t0);
        s.apply(Event::Notice(shot(1, false)), t0);
        assert_eq!(s.view(), View::Notice(shot(1, false)), "over Disalin");
        s.apply(Event::Notice(shot(2, false)), t0 + secs(1));
        assert_eq!(s.view(), View::Notice(shot(2, false)));
        assert!(!s.has_shot(1));
        // Counted from when it became current.
        assert_eq!(s.next_deadline(), Some(t0 + secs(9)));
        // A reminder (sticky) stays underneath.
        s.apply(Event::Notice(reminder("r1")), t0 + secs(2));
        s.apply(Event::Tick, t0 + secs(9));
        assert_eq!(s.view(), View::Notice(reminder("r1")));
    }

    #[test]
    fn never_over_a_fullscreen_app() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(shot(1, true)), t0);
        assert_eq!(s.view(), View::Hidden);
        assert!(!s.has_shot(1));
        // Hidden by a game: it goes, kept.
        let mut s = st();
        s.apply(Event::Notice(shot(1, true)), t0);
        let fx = s.apply(Event::Fullscreen(true), t0 + secs(2));
        assert_eq!(deletes(&fx), 0);
        assert_eq!(s.view(), View::Hidden);
        assert!(!s.has_shot(1));
    }

    #[test]
    fn saved_and_deleted_notices_are_short() {
        let t0 = Instant::now();
        let mut s = st();
        let saved = Notice {
            kind: NoticeKind::ShotSaved { path: None },
            ..copied("x")
        };
        s.apply(Event::Notice(saved.clone()), t0);
        assert_eq!(s.view(), View::Notice(saved));
        assert_eq!(s.next_deadline(), Some(t0 + SHOT_DONE_DURATION));
    }

    fn saved_with(path: Option<&str>) -> Notice {
        Notice {
            kind: NoticeKind::ShotSaved {
                path: path.map(std::path::PathBuf::from),
            },
            ..copied("x")
        }
    }

    const SAVED_FILE: &str = r"C:\Users\vale\Pictures\Screenshots\Screenshot 1.png";

    #[test]
    fn a_click_on_a_saved_notice_reveals_its_file() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(saved_with(Some(SAVED_FILE))), t0);
        assert_eq!(s.next_deadline(), Some(t0 + SHOT_DONE_DURATION));
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::RevealFile(SAVED_FILE.into())]);
        assert_eq!(s.view(), View::Idle);
    }

    fn rec_notice(kind: NoticeKind) -> Notice {
        Notice { kind, ..copied("x") }
    }

    #[test]
    fn a_click_on_a_recording_saved_notice_reveals_the_file_and_the_mic_notice_opens_settings() {
        let t0 = Instant::now();
        let saved = rec_notice(NoticeKind::RecSaved {
            path: r"C:\r\a.m4a".into(),
            offer: TranscriptOffer::None,
            thumb: None,
        });
        assert!(notice_has_action(&saved));
        assert!(notice_closable(&saved));
        let mut s = st();
        s.apply(Event::Notice(saved), t0);
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::RevealFile(r"C:\r\a.m4a".into())]);
        assert_eq!(s.view(), View::Idle);

        let denied = rec_notice(NoticeKind::RecMicDenied);
        assert!(notice_has_action(&denied));
        let mut s = st();
        s.apply(Event::Notice(denied), t0);
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::RecMicSettings]);

        // A blocked folder: the click picks another.
        let blocked = rec_notice(NoticeKind::RecFolderBlocked {
            dir: r"C:\Users\a\Documents\Vale\Rekaman".into(),
        });
        assert!(notice_has_action(&blocked));
        let mut s = st();
        s.apply(Event::Notice(blocked), t0);
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::RecPickFolder]);

        // A file left unfinished: the click shows the `.part`.
        let part = rec_notice(NoticeKind::RecFailed {
            reveal: Some(r"C:\r\a.m4a.part".into()),
        });
        assert!(notice_has_action(&part));
        let mut s = st();
        s.apply(Event::Notice(part), t0);
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::RevealFile(r"C:\r\a.m4a.part".into())]);

        // A failure and a plain word only dismiss, and last the usual time.
        for kind in [NoticeKind::RecFailed { reveal: None }, NoticeKind::RecInfo] {
            let n = rec_notice(kind);
            assert!(!notice_has_action(&n));
            let mut s = st();
            s.apply(Event::Notice(n), t0);
            assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
            assert_eq!(s.apply(Event::Click(Hit::Body), t0 + secs(1)), vec![]);
            assert_eq!(s.view(), View::Idle);
        }
    }

    const REC_FILE: &str = r"C:\r\a.m4a";

    fn rec_saved(offer: TranscriptOffer) -> Notice {
        rec_notice(NoticeKind::RecSaved {
            path: REC_FILE.into(),
            offer,
            thumb: None,
        })
    }

    #[test]
    fn the_transcribe_chip_queues_the_job_and_closes_the_notice() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(rec_saved(TranscriptOffer::Transcribe)), t0);
        let fx = s.apply(Event::Click(Hit::RecTranscribeChip), t0 + secs(1));
        assert_eq!(fx, vec![Effect::TranscribeQueue(REC_FILE.into())]);
        assert!(!fx.iter().any(|e| matches!(e, Effect::RevealFile(_))));
        assert_eq!(s.view(), View::Idle, "the notice is gone");
    }

    #[test]
    fn the_setup_chip_opens_the_transcript_settings() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(rec_saved(TranscriptOffer::Setup)), t0);
        let fx = s.apply(Event::Click(Hit::RecTranscriptSetup), t0 + secs(1));
        assert_eq!(fx, vec![Effect::OpenTranscriptSettings]);
        assert_eq!(s.view(), View::Idle, "the notice is gone");
    }

    #[test]
    fn the_saved_notice_body_still_shows_the_file() {
        let t0 = Instant::now();
        for offer in [
            TranscriptOffer::None,
            TranscriptOffer::Transcribe,
            TranscriptOffer::Setup,
        ] {
            let mut s = st();
            s.apply(Event::Notice(rec_saved(offer)), t0);
            let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
            assert_eq!(fx, vec![Effect::RevealFile(REC_FILE.into())], "{offer:?}");
            assert_eq!(s.view(), View::Idle, "{offer:?}");
        }
    }

    #[test]
    fn offer_chips_do_nothing_on_other_notices() {
        let t0 = Instant::now();
        let chips = [Hit::RecTranscribeChip, Hit::RecTranscriptSetup];
        // Nothing showing.
        for hit in &chips {
            assert_eq!(st().apply(Event::Click(hit.clone()), t0), vec![], "{hit:?} idle");
        }
        // Another notice, and a saved one that offers no chip.
        let others = [
            rec_notice(NoticeKind::RecInfo),
            rec_notice(NoticeKind::TranscriptInfo),
            rec_saved(TranscriptOffer::None),
        ];
        for n in others {
            for hit in &chips {
                let mut s = st();
                s.apply(Event::Notice(n.clone()), t0);
                assert_eq!(s.apply(Event::Click(hit.clone()), t0), vec![], "{hit:?}");
                assert_eq!(s.view(), View::Notice(n.clone()), "{hit:?} leaves it up");
            }
        }
        // Each chip belongs to its own offer.
        for (offer, wrong) in [
            (TranscriptOffer::Transcribe, Hit::RecTranscriptSetup),
            (TranscriptOffer::Setup, Hit::RecTranscribeChip),
        ] {
            let mut s = st();
            s.apply(Event::Notice(rec_saved(offer)), t0);
            assert_eq!(s.apply(Event::Click(wrong.clone()), t0), vec![], "{wrong:?} on {offer:?}");
            assert_eq!(s.view(), View::Notice(rec_saved(offer)));
        }
    }

    #[test]
    fn the_ready_and_failed_notices_open_the_transcript() {
        let t0 = Instant::now();
        for kind in [
            NoticeKind::TranscriptReady {
                audio: REC_FILE.into(),
            },
            NoticeKind::TranscriptFailed {
                audio: REC_FILE.into(),
            },
        ] {
            let n = rec_notice(kind);
            assert!(notice_has_action(&n));
            assert!(notice_closable(&n), "a timed notice with a close button");
            let mut s = st();
            s.apply(Event::Notice(n.clone()), t0);
            assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
            let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
            assert_eq!(fx, vec![Effect::OpenTranscript(REC_FILE.into())], "{n:?}");
            assert_eq!(s.view(), View::Idle);
            // The close button opens nothing.
            let mut s = st();
            s.apply(Event::Notice(n), t0);
            assert_eq!(s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1)), vec![]);
        }
        // A plain word only dismisses.
        let info = rec_notice(NoticeKind::TranscriptInfo);
        assert!(!notice_has_action(&info));
        let mut s = st();
        s.apply(Event::Notice(info), t0);
        assert_eq!(s.apply(Event::Click(Hit::Body), t0 + secs(1)), vec![]);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_waiting_start_notice_goes_when_its_transcript_ends() {
        let t0 = Instant::now();
        let a = PathBuf::from(REC_FILE);
        let b = PathBuf::from(r"C:\r\b.m4a");
        let start = |p: &Path| rec_notice(NoticeKind::TranscriptStarting { audio: p.into() });
        let ready = |p: &Path| rec_notice(NoticeKind::TranscriptReady { audio: p.into() });
        let failed = |p: &Path| rec_notice(NoticeKind::TranscriptFailed { audio: p.into() });
        let later = t0 + NOTICE_DURATION + secs(1);
        // A short recording: "Rekaman tersimpan" shows, the start waits, the
        // transcript is ready first: the start never shows.
        for end in [ready(&a), failed(&a), ready(Path::new(r"c:\R\A.M4A"))] {
            let mut s = st();
            s.apply(Event::Notice(rec_saved(TranscriptOffer::None)), t0);
            s.apply(Event::Notice(start(&a)), t0 + secs(1));
            s.apply(Event::Notice(end.clone()), t0 + secs(2));
            s.apply(Event::Tick, later);
            assert_eq!(s.view(), View::Notice(end), "the start is gone");
        }
        // A long recording: the start already shows; it stays, the end waits.
        let mut s = st();
        s.apply(Event::Notice(start(&a)), t0);
        s.apply(Event::Notice(ready(&a)), t0 + secs(1));
        assert_eq!(s.view(), View::Notice(start(&a)));
        s.apply(Event::Tick, later);
        assert_eq!(s.view(), View::Notice(ready(&a)));
        // Another recording's start stays in the queue.
        let mut s = st();
        s.apply(Event::Notice(rec_saved(TranscriptOffer::None)), t0);
        s.apply(Event::Notice(start(&b)), t0 + secs(1));
        s.apply(Event::Notice(ready(&a)), t0 + secs(2));
        s.apply(Event::Tick, later);
        assert_eq!(s.view(), View::Notice(start(&b)));
        // It behaves as a plain word: closable, no action, a click dismisses.
        assert!(notice_closable(&start(&a)));
        assert!(!notice_has_action(&start(&a)));
    }

    #[test]
    fn the_settings_notice_opens_the_card() {
        let t0 = Instant::now();
        let n = rec_notice(NoticeKind::TranscriptSettings);
        assert!(notice_has_action(&n));
        let mut s = st();
        s.apply(Event::Notice(n), t0);
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::OpenTranscriptSettings]);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn whats_new_notice_click_opens_the_card() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(rec_notice(NoticeKind::WhatsNew)), t0);
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::OpenWhatsNew]);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn whats_new_notice_is_actionable_and_lasts_8_seconds() {
        let n = rec_notice(NoticeKind::WhatsNew);
        assert!(notice_has_action(&n));
        assert!(notice_closable(&n));
        assert_eq!(duration_of(&n), UPDATE_NOTICE_DURATION);
    }

    #[test]
    fn the_row_pill_acts_by_its_mark() {
        let t0 = Instant::now();
        let row = |mark: RowTranscript| RecEntry {
            transcript: mark,
            ..rec_entry("a.m4a")
        };
        // (mark, effect, the panel stays open)
        let table = [
            (RowTranscript::Off, Effect::TranscriptOff, true),
            (RowTranscript::None, Effect::TranscribeQueue("a.m4a".into()), true),
            (RowTranscript::Queued, Effect::OpenTranscript("a.m4a".into()), false),
            (RowTranscript::Waiting, Effect::OpenTranscript("a.m4a".into()), false),
            (RowTranscript::Running(40), Effect::OpenTranscript("a.m4a".into()), false),
            (RowTranscript::Done, Effect::OpenTranscript("a.m4a".into()), false),
            (RowTranscript::Failed, Effect::OpenTranscript("a.m4a".into()), false),
        ];
        for (mark, want, stays) in table {
            let mut s = st();
            s.apply(Event::RecRecent(vec![row(mark)], 0), t0);
            // Not on the page: nothing.
            assert_eq!(s.apply(Event::Click(Hit::RecTranscript(0)), t0), vec![], "{mark:?} off page");
            open_on(&mut s, Page::Record, t0);
            // No such row: nothing.
            assert_eq!(s.apply(Event::Click(Hit::RecTranscript(3)), t0), vec![], "{mark:?} no row");
            assert_eq!(s.apply(Event::Click(Hit::RecTranscript(0)), t0), vec![want], "{mark:?}");
            assert_eq!(
                matches!(s.view(), View::Panel(_)),
                stays,
                "{mark:?}: the panel {}",
                if stays { "stays" } else { "collapses" }
            );
        }
    }

    #[test]
    fn the_pick_file_link_collapses_for_the_picker() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.apply(Event::Click(Hit::RecPickFile), t0), vec![], "not on the page");
        open_on(&mut s, Page::Record, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::RecPickFile), t0),
            vec![Effect::RecPickFile(RecKind::Audio)]
        );
        assert!(!matches!(s.view(), View::Panel(_)), "the panel collapsed");
    }

    // ---- screen recording ----

    fn screen_status(t0: Instant) -> RecStatus {
        RecStatus {
            kind: RecKind::Screen,
            ..rec_status(t0)
        }
    }

    const VIDEO_FILE: &str = r"C:\v\a.mp4";

    /// The Rekam page open on the Layar tab, nothing recording.
    fn on_screen_tab(t0: Instant) -> IslandState {
        let mut s = st();
        open_on(&mut s, Page::Record, t0);
        s.apply(Event::Click(Hit::RecTab(RecKind::Screen)), t0);
        assert_eq!(s.rec_tab(), RecKind::Screen);
        s
    }

    #[test]
    fn a_screen_recording_shows_the_rec_view_with_its_kind() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::RecStatus(Some(screen_status(t0))), t0);
        assert_eq!(s.view(), View::RecordCompact);
        assert_eq!(s.rec().map(|r| r.kind), Some(RecKind::Screen));
        // The Rekam page behind it is on the Layar tab.
        assert_eq!(s.rec_tab(), RecKind::Screen);
        s.apply(Event::RecStatus(None), t0 + secs(9));
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn the_countdown_shows_over_the_rec_view_and_the_panel() {
        let t0 = Instant::now();
        // Over a compact view, number by number.
        let mut s = st();
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::ScreenCountdown(Some(3)), t0);
        assert_eq!(s.view(), View::ScreenCountdown(3));
        assert_eq!(s.screen_countdown(), Some(3));
        s.apply(Event::ScreenCountdown(Some(2)), t0 + secs(1));
        assert_eq!(s.view(), View::ScreenCountdown(2));
        s.apply(Event::ScreenCountdown(None), t0 + secs(2));
        assert_eq!(s.view(), View::MediaCompact, "the view before");
        assert_eq!(s.screen_countdown(), None);
        // Over the REC view.
        let mut s = st();
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        s.apply(Event::ScreenCountdown(Some(3)), t0);
        assert_eq!(s.view(), View::ScreenCountdown(3));
        s.apply(Event::ScreenCountdown(None), t0);
        assert_eq!(s.view(), View::RecordCompact);
        // Over the open panel, and a sticky notice with it.
        let mut s = st();
        open_on(&mut s, Page::Record, t0);
        s.apply(Event::Notice(waiting("a")), t0);
        s.apply(Event::Tick, t0 + NOTICE_DURATION + secs(1));
        assert_eq!(s.view(), View::Panel(Page::Record));
        s.apply(Event::ScreenCountdown(Some(3)), t0 + mins(1));
        assert_eq!(s.view(), View::ScreenCountdown(3));
        assert_eq!(s.panel_page_under(), None, "no panel under it");
        // The pointer never left, and the recording starts with the panel
        // shut: it opens again on the next visit.
        s.apply(Event::ScreenCountdown(None), t0 + mins(1));
        assert!(!s.panel_is_open(), "shut for the rest of the visit");
        leave(&mut s, t0 + mins(2));
        s.apply(Event::Hover(true), t0 + mins(3));
        assert_eq!(s.view(), View::Panel(Page::Record));
        // A fullscreen app hides it like everything else.
        let mut s = st();
        s.apply(Event::ScreenCountdown(Some(3)), t0);
        s.apply(Event::Fullscreen(true), t0);
        assert_eq!(s.view(), View::Hidden);
    }

    #[test]
    fn hover_and_clicks_on_the_countdown_open_nothing() {
        for mode in [OpenMode::Hover, OpenMode::HoverStay, OpenMode::Click] {
            let t0 = Instant::now();
            let mut s = st();
            s.apply(Event::OpenMode(mode), t0);
            s.apply(Event::ScreenCountdown(Some(3)), t0);
            s.apply(Event::Hover(true), t0);
            assert_eq!(s.view(), View::ScreenCountdown(3), "{mode:?}: hover");
            assert!(!s.panel_is_open(), "{mode:?}: hover");
            assert_eq!(s.apply(Event::Click(Hit::Body), t0), vec![], "{mode:?}");
            assert_eq!(s.view(), View::ScreenCountdown(3), "{mode:?}: click");
            assert!(!s.panel_is_open(), "{mode:?}: click");
            assert!(!s.outside_click_wanted(), "{mode:?}: nothing latched");
            // The pointer goes before the 1: what the countdown ends on is
            // the closed notch, in every mode.
            s.apply(Event::Hover(false), t0 + secs(1));
            s.apply(Event::ScreenCountdown(None), t0 + secs(3));
            assert_eq!(s.view(), View::Idle, "{mode:?}: nothing was latched");
        }
    }

    /// The pointer rests on the 3-2-1 when it ends: the recording starts
    /// with the panel shut, in the modes a hover opens it in, and the panel
    /// opens on the next visit.
    #[test]
    fn the_countdown_ending_under_a_resting_pointer_opens_nothing() {
        for mode in [OpenMode::Hover, OpenMode::HoverStay] {
            let t0 = Instant::now();
            let mut s = st();
            s.apply(Event::OpenMode(mode), t0);
            s.apply(Event::ScreenCountdown(Some(3)), t0);
            s.apply(Event::Hover(true), t0);
            let start = t0 + secs(3);
            s.apply(Event::ScreenCountdown(None), start);
            assert!(!s.panel_is_open(), "{mode:?}: the countdown ended");
            s.apply(Event::RecStatus(Some(rec_status(start))), start);
            assert_eq!(s.view(), View::RecordCompact, "{mode:?}: the recording started");
            // Esc under the same pointer: nothing opens either.
            s.apply(Event::RecStatus(None), start);
            s.apply(Event::ScreenCountdown(Some(3)), start);
            s.apply(Event::ScreenCountdown(None), start + secs(1));
            assert!(!s.panel_is_open(), "{mode:?}: cancelled");
            leave(&mut s, start + secs(2));
            s.apply(Event::Hover(true), start + secs(3));
            assert!(s.panel_is_open(), "{mode:?}: the next visit");
        }
    }

    /// A real Windows toast that arrives during the 3-2-1 takes the small
    /// slot beside it, as beside the REC view: the countdown stays in view.
    #[test]
    fn a_toast_during_the_countdown_takes_the_slot() {
        let t0 = Instant::now();
        let toast = toast_notice("t1", "Ibu");
        let mut s = st();
        s.apply(Event::ScreenCountdown(Some(3)), t0);
        s.apply(Event::Notice(toast.clone()), t0);
        assert_eq!(s.view(), View::ScreenCountdown(3));
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        assert_eq!(s.toast_slot(), Some(&toast));
        // The pointer on the logo does not peek: the toast never covers the
        // number.
        s.apply(Event::ToastPointer(true), t0);
        assert_eq!(s.view(), View::ScreenCountdown(3));
        assert_eq!(s.toast_slot(), Some(&toast));
        // The next number keeps the slot; the toast runs its own time.
        s.apply(Event::ToastPointer(false), t0);
        s.apply(Event::ScreenCountdown(Some(2)), t0 + secs(1));
        assert_eq!(s.view(), View::ScreenCountdown(2));
        assert_eq!(s.toast_slot(), Some(&toast));

        // A toast that already showed whole when the countdown began tucks
        // into the slot and keeps the time it had.
        let mut s = st();
        s.apply(Event::Notice(toast.clone()), t0);
        assert_eq!(s.view(), View::Notice(toast.clone()));
        s.apply(Event::ScreenCountdown(Some(3)), t0 + secs(1));
        assert_eq!(s.view(), View::ScreenCountdown(3));
        assert_eq!(s.toast_slot(), Some(&toast));
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
    }

    /// Island notices (and a toast that would show whole) wait while the
    /// 3-2-1 runs and show once it ends, with their full time; none is lost.
    #[test]
    fn notices_wait_for_the_countdown_to_end() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::ScreenCountdown(Some(3)), t0);
        s.apply(Event::Notice(greeting()), t0);
        s.apply(Event::Notice(plain_notice("b")), t0);
        assert_eq!(s.view(), View::ScreenCountdown(3));
        // No deadline spins while they wait.
        assert_eq!(s.next_deadline(), None);
        for (n, at) in [(2, 1), (1, 2)] {
            s.apply(Event::ScreenCountdown(Some(n)), t0 + secs(at));
            assert_eq!(s.view(), View::ScreenCountdown(n));
        }
        // It ends: the first shows, timed from now, then the second.
        let end = t0 + secs(3);
        s.apply(Event::ScreenCountdown(None), end);
        assert_eq!(s.view(), View::Notice(greeting()));
        s.apply(Event::Tick, end + GREETING_DURATION);
        assert_eq!(s.view(), View::Notice(plain_notice("b")));

        // A notice on screen when the countdown begins gives way and comes
        // back after it, whole.
        let mut s = st();
        s.apply(Event::Notice(plain_notice("a")), t0);
        assert_eq!(s.view(), View::Notice(plain_notice("a")));
        s.apply(Event::ScreenCountdown(Some(3)), t0 + secs(1));
        assert_eq!(s.view(), View::ScreenCountdown(3));
        s.apply(Event::Tick, t0 + NOTICE_DURATION + secs(1));
        assert_eq!(s.view(), View::ScreenCountdown(3));
        let end = t0 + NOTICE_DURATION + secs(2);
        s.apply(Event::ScreenCountdown(None), end);
        assert_eq!(s.view(), View::Notice(plain_notice("a")));
        assert_eq!(s.next_deadline(), Some(end + NOTICE_DURATION));

        // A toast behind a waiting notice keeps its place in the line, and
        // the Full style's toast waits like an island notice.
        let toast = toast_notice("t1", "Ibu");
        let mut s = st();
        s.apply(Event::ScreenCountdown(Some(3)), t0);
        s.apply(Event::Notice(plain_notice("a")), t0);
        s.apply(Event::Notice(toast.clone()), t0);
        assert_eq!(s.view(), View::ScreenCountdown(3));
        assert!(s.toast_slot().is_none(), "the older notice goes first");
        s.apply(Event::ScreenCountdown(None), t0 + secs(3));
        assert_eq!(s.view(), View::Notice(plain_notice("a")));
        let mut s = st();
        s.apply(Event::ToastStyle(ToastStyle::Full), t0);
        s.apply(Event::ScreenCountdown(Some(3)), t0);
        s.apply(Event::Notice(toast.clone()), t0);
        assert_eq!(s.view(), View::ScreenCountdown(3));
        assert!(s.toast_slot().is_none());
        s.apply(Event::ScreenCountdown(None), t0 + secs(3));
        assert_eq!(s.view(), View::Notice(toast));
    }

    #[test]
    fn the_tab_follows_the_running_recording_and_is_locked_meanwhile() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.rec_tab(), RecKind::Audio, "the page opens on Audio");
        // Not on the page: the switch is not there to click.
        assert_eq!(s.apply(Event::Click(Hit::RecTab(RecKind::Screen)), t0), vec![]);
        assert_eq!(s.rec_tab(), RecKind::Audio);
        open_on(&mut s, Page::Record, t0);
        assert_eq!(s.apply(Event::Click(Hit::RecTab(RecKind::Screen)), t0), vec![]);
        assert_eq!(s.rec_tab(), RecKind::Screen);
        assert_eq!(s.view(), View::Panel(Page::Record), "the panel stays");
        // An audio recording starts (its hotkey): the page follows it, and
        // the switch is locked while it runs.
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        assert_eq!(s.rec_tab(), RecKind::Audio);
        assert_eq!(s.apply(Event::Click(Hit::RecTab(RecKind::Screen)), t0), vec![]);
        assert_eq!(s.rec_tab(), RecKind::Audio, "locked");
        // It ends: the tab stays where the recording was, free again.
        s.apply(Event::RecStatus(None), t0);
        assert_eq!(s.rec_tab(), RecKind::Audio);
        s.apply(Event::RecStatus(Some(screen_status(t0))), t0);
        assert_eq!(s.rec_tab(), RecKind::Screen);
        assert_eq!(s.apply(Event::Click(Hit::RecTab(RecKind::Audio)), t0), vec![]);
        assert_eq!(s.rec_tab(), RecKind::Screen, "locked");
        s.apply(Event::RecStatus(None), t0);
        assert_eq!(s.rec_tab(), RecKind::Screen);
        s.apply(Event::Click(Hit::RecTab(RecKind::Audio)), t0);
        assert_eq!(s.rec_tab(), RecKind::Audio);
    }

    #[test]
    fn the_page_buttons_act_by_tab() {
        use RecKind::{Audio, Screen};
        let t0 = Instant::now();
        // (tab, recording, hit, effect, the panel stays open)
        let table = [
            (Audio, false, Hit::RecToggle, Effect::RecToggle, true),
            (Audio, true, Hit::RecToggle, Effect::RecToggle, true),
            // The picker needs the panel out of the way; a stop does not.
            (Screen, false, Hit::RecToggle, Effect::ScreenToggle, false),
            (Screen, true, Hit::RecToggle, Effect::ScreenToggle, true),
            (Audio, false, Hit::RecFolder, Effect::RecOpenFolder, false),
            (Screen, false, Hit::RecFolder, Effect::VideoOpenFolder, false),
            (Audio, false, Hit::RecPickFile, Effect::RecPickFile(Audio), false),
            (Screen, false, Hit::RecPickFile, Effect::RecPickFile(Screen), false),
        ];
        for (tab, recording, hit, want, stays) in table {
            let what = format!("{tab:?}, recording {recording}, {hit:?}");
            let mut s = st();
            open_on(&mut s, Page::Record, t0);
            s.apply(Event::Click(Hit::RecTab(tab)), t0);
            if recording {
                let status = RecStatus {
                    kind: tab,
                    ..rec_status(t0)
                };
                s.apply(Event::RecStatus(Some(status)), t0);
            }
            assert_eq!(s.rec_tab(), tab, "{what}");
            assert_eq!(s.apply(Event::Click(hit), t0), vec![want], "{what}");
            assert_eq!(matches!(s.view(), View::Panel(_)), stays, "{what}: the panel");
        }
        // Off the page nothing counts, whatever the tab.
        let mut s = on_screen_tab(t0);
        leave(&mut s, t0);
        for hit in [Hit::RecToggle, Hit::RecFolder, Hit::RecPickFile] {
            assert_eq!(s.apply(Event::Click(hit.clone()), t0), vec![], "{hit:?} off page");
        }
    }

    #[test]
    fn rows_act_on_the_shown_list() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::RecRecent(vec![rec_entry("a.m4a")], 0), t0);
        s.apply(Event::VideoRecent(vec![rec_entry(VIDEO_FILE)], 0), t0);
        assert_eq!(s.rec_list(), [rec_entry("a.m4a")], "the Audio tab's list");
        open_on(&mut s, Page::Record, t0);
        s.apply(Event::Click(Hit::RecTab(RecKind::Screen)), t0);
        assert_eq!(s.rec_list(), [rec_entry(VIDEO_FILE)], "the Layar tab's list");
        // The pill of a row with no transcript queues one; the panel stays.
        assert_eq!(
            s.apply(Event::Click(Hit::RecTranscript(0)), t0),
            vec![Effect::TranscribeQueue(VIDEO_FILE.into())]
        );
        // The marks come back over the same list.
        let marked = RecEntry {
            transcript: RowTranscript::Queued,
            ..rec_entry(VIDEO_FILE)
        };
        s.apply(Event::VideoMarks(vec![marked.clone()]), t0);
        assert_eq!(s.rec_list(), [marked]);
        // The row shows its file in Explorer.
        assert_eq!(s.apply(Event::Click(Hit::RecOpen(1)), t0), vec![], "no such row");
        assert_eq!(
            s.apply(Event::Click(Hit::RecOpen(0)), t0),
            vec![Effect::RecReveal(VIDEO_FILE.into())]
        );
        // The audio list was not touched.
        let mut s = st();
        s.apply(Event::RecRecent(vec![rec_entry("a.m4a")], 0), t0);
        s.apply(Event::VideoRecent(vec![rec_entry(VIDEO_FILE)], 0), t0);
        open_on(&mut s, Page::Record, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::RecOpen(0)), t0),
            vec![Effect::RecReveal("a.m4a".into())]
        );
    }

    #[test]
    fn discard_takes_two_clicks() {
        let t0 = Instant::now();
        // Nothing to discard: not on the page, nothing recording, or an
        // audio recording (it has no Buang).
        let mut s = st();
        s.apply(Event::RecStatus(Some(screen_status(t0))), t0);
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscard), t0), vec![], "off page");
        assert!(!s.screen_discard_armed());
        let mut s = on_screen_tab(t0);
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscard), t0), vec![], "idle");
        assert!(!s.screen_discard_armed());
        let mut s = st();
        open_on(&mut s, Page::Record, t0);
        s.apply(Event::RecStatus(Some(rec_status(t0))), t0);
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscard), t0), vec![], "audio");
        assert!(!s.screen_discard_armed());
        // A screen recording: the first click asks, the second discards.
        let mut s = on_screen_tab(t0);
        s.apply(Event::RecStatus(Some(screen_status(t0))), t0);
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscard), t0), vec![]);
        assert!(s.screen_discard_armed(), "Yakin buang?");
        assert_eq!(
            s.apply(Event::Click(Hit::ScreenDiscard), t0 + secs(1)),
            vec![Effect::ScreenDiscard]
        );
        assert!(!s.screen_discard_armed());
        assert_eq!(s.view(), View::Panel(Page::Record), "the panel stays");
        // Any change of the recording takes the question back: a pause...
        s.apply(Event::Click(Hit::ScreenDiscard), t0);
        assert!(s.screen_discard_armed());
        let paused = RecStatus {
            paused_since: Some(t0 + secs(2)),
            ..screen_status(t0)
        };
        s.apply(Event::RecStatus(Some(paused)), t0 + secs(2));
        assert!(!s.screen_discard_armed(), "paused");
        // ...and its end.
        s.apply(Event::Click(Hit::ScreenDiscard), t0 + secs(3));
        assert!(s.screen_discard_armed());
        s.apply(Event::RecStatus(None), t0 + secs(4));
        assert!(!s.screen_discard_armed(), "ended");
        // So does a click on anything else of the page.
        let mut s = on_screen_tab(t0);
        s.apply(Event::RecStatus(Some(screen_status(t0))), t0);
        s.apply(Event::Click(Hit::ScreenDiscard), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::RecMute(Source::Mic)), t0),
            vec![Effect::RecMute(Source::Mic)]
        );
        assert!(!s.screen_discard_armed(), "another button");
    }

    #[test]
    fn yakin_buang_does_not_run_out_and_simpan_never_stops() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut s = on_screen_tab(t0);
        s.apply(Event::RecStatus(Some(screen_status(t0))), t0);
        // The first click arms: no effect.
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscard), ms(100)), vec![]);
        assert!(s.screen_discard_armed());
        // Well past the confirm time it still asks: Simpan sits where Stop
        // does, so a late click on it must not stop the recording.
        s.apply(Event::Tick, ms(100) + CLEAN_CONFIRM + secs(30));
        assert!(s.screen_discard_armed(), "still armed");
        assert_eq!(s.view(), View::Panel(Page::Record));
        assert!(s.rec().is_some());
        let late = ms(100) + CLEAN_CONFIRM + secs(31);
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscardKeep), late), vec![]);
        assert!(!s.screen_discard_armed(), "Simpan closes it, no stop effect");
        assert!(s.rec().is_some());
        // Buang long after the first click discards.
        s.apply(Event::Click(Hit::ScreenDiscard), late);
        assert_eq!(
            s.apply(Event::Click(Hit::ScreenDiscard), late + secs(60)),
            vec![Effect::ScreenDiscard]
        );
        assert!(!s.screen_discard_armed());
    }

    #[test]
    fn leaving_the_page_disarms_discard() {
        let t0 = Instant::now();
        let armed = || {
            let mut s = on_screen_tab(t0);
            s.apply(Event::RecStatus(Some(screen_status(t0))), t0);
            s.apply(Event::Click(Hit::ScreenDiscard), t0);
            assert!(s.screen_discard_armed());
            s
        };
        // The panel closes.
        let mut s = armed();
        leave(&mut s, t0 + secs(1));
        assert_eq!(s.view(), View::RecordCompact);
        assert!(!s.screen_discard_armed(), "the panel closed");
        // Back on the page, the first click asks again.
        s.apply(Event::Hover(true), t0 + secs(2));
        assert_eq!(s.view(), View::Panel(Page::Record));
        assert_eq!(s.apply(Event::Click(Hit::ScreenDiscard), t0 + secs(2)), vec![]);
        assert!(s.screen_discard_armed());
        // Another page.
        let mut s = armed();
        s.apply(Event::Wheel(120), t0 + secs(1));
        assert_ne!(s.view(), View::Panel(Page::Record));
        assert!(!s.screen_discard_armed(), "another page");
    }

    #[test]
    fn the_saved_video_notice_reveals_and_offers_like_audio() {
        let t0 = Instant::now();
        let saved = rec_notice(NoticeKind::RecSaved {
            path: VIDEO_FILE.into(),
            offer: TranscriptOffer::Transcribe,
            thumb: Some(7),
        });
        assert!(notice_has_action(&saved));
        assert!(notice_closable(&saved));
        let mut s = st();
        s.apply(Event::Notice(saved.clone()), t0);
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::RevealFile(VIDEO_FILE.into())]);
        assert_eq!(s.view(), View::Idle);
        let mut s = st();
        s.apply(Event::Notice(saved), t0);
        let fx = s.apply(Event::Click(Hit::RecTranscribeChip), t0 + secs(1));
        assert_eq!(fx, vec![Effect::TranscribeQueue(VIDEO_FILE.into())]);
        assert_eq!(s.view(), View::Idle, "the notice is gone");
    }

    #[test]
    fn a_blocked_folder_opens_the_one_folder_picker() {
        let t0 = Instant::now();
        // The notice the screen start's blocked path makes.
        let blocked = crate::app::record::folder_blocked_notice(
            crate::i18n::Lang::En,
            r"C:\Users\a\Documents\Vale\Rekaman\Video".into(),
        );
        assert!(notice_has_action(&blocked));
        let mut s = st();
        s.apply(Event::Notice(blocked), t0);
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::RecPickFolder]);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn the_close_button_of_a_saved_notice_reveals_nothing() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(saved_with(Some(SAVED_FILE))), t0);
        assert!(s.notice_close_shown());
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
        assert_eq!(fx, vec![]);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn a_saved_notice_without_a_file_only_dismisses() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(saved_with(None)), t0);
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![]);
        assert_eq!(s.view(), View::Idle);
        assert!(!notice_has_action(&saved_with(None)));
        assert!(notice_has_action(&saved_with(Some(SAVED_FILE))));
    }

    #[test]
    fn hover_does_not_open_the_panel_over_a_saved_notice_with_a_file() {
        let t0 = Instant::now();
        let mut s = st();
        let notice = saved_with(Some(SAVED_FILE));
        s.apply(Event::Notice(notice.clone()), t0);
        // The visit began on it: no panel over the click target, and it
        // waits while the pointer does.
        s.apply(Event::Hover(true), t0);
        assert_eq!(s.view(), View::Notice(notice.clone()));
        s.apply(Event::Tick, t0 + SHOT_DONE_DURATION + secs(5));
        assert_eq!(s.view(), View::Notice(notice.clone()), "held");
        // After the pointer leaves, the grace, then it goes.
        let left = t0 + secs(10);
        s.apply(Event::Hover(false), left);
        s.apply(Event::Tick, left + secs(1));
        assert_eq!(s.view(), View::Notice(notice));
        s.apply(Event::Tick, left + SHOT_LEAVE_GRACE);
        assert_eq!(s.view(), View::Idle);
        // A pathless one keeps today's behaviour: no action, so no hold.
        let mut s = st();
        s.apply(Event::Notice(saved_with(None)), t0);
        s.apply(Event::Hover(true), t0);
        assert!(!s.notice_blocks_hover());
        s.apply(Event::Tick, t0 + SHOT_DONE_DURATION);
        assert_ne!(s.view(), View::Notice(saved_with(None)), "not held");
    }

    // ---- a real toast over a busy notch ----

    fn chrome_target(title: &str) -> OpenTarget {
        OpenTarget {
            app_id: Some("Chrome".into()),
            source: "Chrome".into(),
            site: None,
            title: title.into(),
            body: "halo".into(),
        }
    }

    fn toast_notice(key: &str, title: &str) -> Notice {
        Notice {
            key: key.into(),
            source: "Chrome".into(),
            title: title.into(),
            body: "halo".into(),
            kind: NoticeKind::App {
                app_id: Some("Chrome".into()),
                toast: Some(ToastOrigin::default()),
            },
        }
    }

    /// The contexts a toast can arrive over, as a state ready for it.
    fn busy(context: &str, t0: Instant) -> IslandState {
        let mut s = st();
        match context {
            "idle" => {}
            "panel" => {
                s.apply(Event::Hover(true), t0);
            }
            "lyric" => lyric_ready(&mut s, t0),
            "media" => {
                s.apply(Event::Media(Some(media(true))), t0);
            }
            "pomodoro" => {
                s.apply(Event::Click(Hit::PomoStartPause), t0);
            }
            other => panic!("{other}"),
        }
        s
    }

    #[test]
    fn a_busy_toast_takes_its_form_from_the_context() {
        let t0 = Instant::now();
        let toast = toast_notice("t1", "Ibu");
        let cases = [
            ("idle", ToastForm::Full, View::Notice(toast.clone())),
            ("panel", ToastForm::Strip, View::Panel(Page::Calendar)),
            ("lyric", ToastForm::Slot, View::MediaLyric),
            ("media", ToastForm::Slot, View::MediaCompact),
            ("pomodoro", ToastForm::Slot, View::PomodoroCompact),
        ];
        for (context, form, view) in cases {
            let mut s = busy(context, t0);
            s.apply(Event::Notice(toast.clone()), t0);
            assert_eq!(s.toast_form(), Some(form), "{context}");
            assert_eq!(s.view(), view, "{context}");
            assert_eq!(
                s.toast_slot().is_some(),
                form == ToastForm::Slot,
                "{context}"
            );
            assert_eq!(
                s.waiting_strip().is_some(),
                form == ToastForm::Strip,
                "{context}"
            );
            // The time is the notice's own, whatever the form.
            assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION), "{context}");
        }
    }

    #[test]
    fn the_full_style_keeps_the_toast_over_everything() {
        let t0 = Instant::now();
        let toast = toast_notice("t1", "Ibu");
        for context in ["idle", "panel", "lyric", "media", "pomodoro"] {
            let mut s = busy(context, t0);
            s.apply(Event::ToastStyle(ToastStyle::Full), t0);
            s.apply(Event::Notice(toast.clone()), t0);
            assert_eq!(s.view(), View::Notice(toast.clone()), "{context}");
            assert_eq!(s.toast_form(), Some(ToastForm::Full), "{context}");
            assert!(s.toast_slot().is_none(), "{context}");
            assert!(s.waiting_strip().is_none(), "{context}");
        }
    }

    #[test]
    fn claude_done_over_lyrics_is_a_slot_not_a_cover() {
        let t0 = Instant::now();
        let mut s = busy("lyric", t0);
        s.apply(Event::Notice(done("s1")), t0);
        assert_eq!(s.view(), View::MediaLyric);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        assert_eq!(
            s.toast_slot().map(|n| n.title.as_str()),
            Some("Claude is done")
        );
    }

    #[test]
    fn claude_done_over_media_is_a_slot() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(done("s1")), t0);
        assert_eq!(s.view(), View::MediaCompact);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        assert_eq!(
            s.toast_slot().map(|n| n.title.as_str()),
            Some("Claude is done")
        );
    }

    #[test]
    fn claude_done_slot_peeks_and_a_click_opens_its_session() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(done("s1")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        assert_eq!(s.view(), View::Notice(done("s1")));
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        s.apply(Event::ToastPointer(false), t0 + secs(2));
        assert_eq!(s.view(), View::MediaCompact);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        let fx = s.apply(Event::Click(Hit::ToastSlot), t0 + secs(3));
        assert_eq!(
            fx,
            vec![Effect::OpenClaudeSession {
                session_id: "s1".into()
            }]
        );
        assert_eq!(s.view(), View::MediaCompact);
    }

    #[test]
    fn claude_done_slot_ends_after_the_notice_time_without_a_dot() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(done("s1")), t0);
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert_eq!(s.view(), View::MediaCompact);
        assert!(s.toast_slot().is_none());
        assert!(!s.toast_dot_shown());
    }

    #[test]
    fn claude_done_stays_full_over_the_panel_idle_and_with_penuh() {
        let t0 = Instant::now();
        for context in ["idle", "panel"] {
            let mut s = busy(context, t0);
            s.apply(Event::Notice(done("s1")), t0);
            assert_eq!(s.view(), View::Notice(done("s1")), "{context}");
        }
        let mut s = busy("lyric", t0);
        s.apply(Event::ToastStyle(ToastStyle::Full), t0);
        s.apply(Event::Notice(done("s1")), t0);
        assert_eq!(s.view(), View::Notice(done("s1")));
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
    }

    #[test]
    fn a_real_toast_queues_behind_a_tucked_claude_done() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(done("s1")), t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0 + secs(1));
        assert_eq!(
            s.toast_slot().map(|n| n.title.as_str()),
            Some("Claude is done")
        );
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert!(!s.toast_dot_shown());
        assert_eq!(s.toast_slot().map(|n| n.title.as_str()), Some("Ibu"));
    }

    #[test]
    fn a_peek_at_a_claude_notice_keeps_the_unread_dot_of_a_real_toast() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert!(s.toast_dot_shown());
        s.apply(Event::Notice(done("s1")), t0 + secs(6));
        assert!(!s.toast_dot_shown(), "the slot is on screen");
        s.apply(Event::ToastPointer(true), t0 + secs(7));
        s.apply(Event::ToastPointer(false), t0 + secs(8));
        s.apply(Event::Tick, t0 + secs(30));
        assert!(s.toast_dot_shown());
    }

    #[test]
    fn claude_waiting_over_lyrics_is_a_slot() {
        let t0 = Instant::now();
        let mut s = busy("lyric", t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        assert_eq!(s.view(), View::MediaLyric);
        assert_eq!(s.toast_slot(), Some(&waiting("s1")));
        assert_eq!(s.toast_form(), None);
        assert_eq!(s.next_deadline(), None);
        assert!(!s.toast_dot_shown());
    }

    #[test]
    fn claude_waiting_slot_peeks_and_a_click_opens_its_session() {
        let t0 = Instant::now();
        let mut s = busy("lyric", t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        s.apply(Event::ToastPointer(false), t0 + secs(2));
        assert_eq!(s.view(), View::MediaLyric);
        let fx = s.apply(Event::Click(Hit::ToastSlot), t0 + secs(3));
        assert_eq!(
            fx,
            vec![Effect::OpenClaudeSession {
                session_id: "s1".into()
            }]
        );
        assert_eq!(s.view(), View::MediaLyric);
        assert!(s.toast_slot().is_none());
    }

    #[test]
    fn claude_activity_clears_the_waiting_slot_even_while_peeking() {
        let t0 = Instant::now();
        let mut s = busy("lyric", t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        s.apply(
            Event::ClaudeActivity {
                session_id: "s1".into(),
            },
            t0 + secs(2),
        );
        assert_eq!(s.view(), View::MediaLyric);
        assert!(s.toast_slot().is_none());
        assert!(!s.toast_is_peeking());
    }

    #[test]
    fn claude_waiting_yields_the_slot_to_a_toast_and_comes_back() {
        let t0 = Instant::now();
        let mut s = busy("lyric", t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_slot().map(|n| n.title.as_str()), Some("Ibu"));
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert_eq!(s.toast_slot(), Some(&waiting("s1")));
    }

    #[test]
    fn a_toast_arriving_under_a_sticky_peek_leaves_the_peek_and_tucks() {
        let t0 = Instant::now();
        let mut s = busy("lyric", t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0 + secs(2));
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        assert!(!s.toast_is_peeking());
        assert_eq!(s.toast_slot().map(|n| n.title.as_str()), Some("Ibu"));
        s.apply(Event::Tick, t0 + secs(2) + NOTICE_DURATION);
        assert_eq!(s.toast_slot(), Some(&waiting("s1")));
    }

    #[test]
    fn clicking_a_toast_over_a_waiting_slot_does_not_peek_the_waiting_notice() {
        let t0 = Instant::now();
        let mut s = busy("lyric", t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0 + secs(1));
        s.apply(Event::ToastPointer(true), t0 + secs(2));
        let fx = s.apply(Event::Click(Hit::ToastSlot), t0 + secs(3));
        assert_eq!(fx, vec![Effect::OpenTarget(chrome_target("Ibu"))]);
        assert_eq!(s.view(), View::MediaLyric);
        assert!(!s.toast_is_peeking());
        assert_eq!(s.toast_slot(), Some(&waiting("s1")));
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(4));
        assert!(!fx.iter().any(|e| matches!(e, Effect::OpenClaudeSession { .. })));
        assert_eq!(s.toast_slot(), Some(&waiting("s1")));
    }

    #[test]
    fn claude_waiting_covers_as_before_with_penuh_idle_pomodoro_and_the_panel() {
        let t0 = Instant::now();
        let mut s = busy("lyric", t0);
        s.apply(Event::ToastStyle(ToastStyle::Full), t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        assert!(s.toast_slot().is_none());
        for context in ["idle", "pomodoro"] {
            let mut s = busy(context, t0);
            s.apply(Event::Notice(waiting("s1")), t0);
            assert_eq!(s.view(), View::Notice(waiting("s1")), "{context}");
            assert!(s.toast_slot().is_none(), "{context}");
        }
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert_eq!(s.waiting_strip(), Some(&waiting("s1")));
        assert!(s.toast_slot().is_none());
    }

    #[test]
    fn a_fullscreen_copy_of_the_waiting_notice_gives_one_open_effect() {
        let t0 = Instant::now();
        let opens = |fx: &[Effect]| {
            fx.iter()
                .filter(|e| matches!(e, Effect::OpenClaudeSession { .. }))
                .count()
        };
        // The brief copy still on screen when the app ends: it appeared
        // while hidden, so it shows whole (Hit::Body), over the music.
        let mut s = busy("lyric", t0);
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Fullscreen(false), t0 + secs(1));
        assert_eq!(s.view(), View::Notice(waiting("s1")));
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(2));
        assert_eq!(opens(&fx), 1, "{fx:?}");
        assert!(s.sticky.is_empty());
        assert!(s.current.is_none());
        // The copy over before the app ends: the sticky one tucks in the
        // slot, and its click opens the session once.
        let mut s = busy("lyric", t0);
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(waiting("s1")), t0);
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        s.apply(Event::Fullscreen(false), t0 + secs(6));
        assert_eq!(s.toast_slot(), Some(&waiting("s1")));
        let fx = s.apply(Event::Click(Hit::ToastSlot), t0 + secs(7));
        assert_eq!(opens(&fx), 1, "{fx:?}");
        assert!(s.sticky.is_empty());
        assert!(s.current.is_none());
    }

    #[test]
    fn island_notices_and_toasts_without_an_origin_still_cover_a_panel() {
        let t0 = Instant::now();
        for notice in [
            app_notice("a"),
            copied("c"),
            Notice {
                kind: NoticeKind::BatteryLow,
                ..copied("b")
            },
        ] {
            let mut s = busy("panel", t0);
            s.apply(Event::Notice(notice.clone()), t0);
            assert_eq!(s.view(), View::Notice(notice.clone()), "{notice:?}");
            assert_eq!(s.toast_form(), None, "{notice:?}");
            let mut s = busy("media", t0);
            s.apply(Event::Notice(notice.clone()), t0);
            assert_eq!(s.view(), View::Notice(notice.clone()), "{notice:?}");
            assert!(s.toast_slot().is_none(), "{notice:?}");
        }
    }

    #[test]
    fn the_newest_busy_toast_replaces_the_one_shown_and_restarts_its_time() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Satu")), t0);
        let later = t0 + secs(3);
        s.apply(Event::Notice(toast_notice("t2", "Dua")), later);
        assert_eq!(s.toast_slot().map(|n| n.title.as_str()), Some("Dua"));
        assert_eq!(s.next_deadline(), Some(later + NOTICE_DURATION));
        // Nothing waits behind it.
        s.apply(Event::Tick, later + NOTICE_DURATION);
        assert_eq!(s.view(), View::MediaCompact);
        assert!(s.toast_slot().is_none());
        // The first was never seen full: the dot says so, once.
        assert!(s.toast_dot_shown());
    }

    #[test]
    fn a_run_of_busy_toasts_never_holds_back_a_waiting_notice() {
        let t0 = Instant::now();
        for context in ["media", "panel", "lyric"] {
            let mut s = busy(context, t0);
            s.apply(Event::Notice(toast_notice("t1", "Satu")), t0);
            assert!(s.toast_form() != Some(ToastForm::Full), "{context}");
            s.apply(Event::Notice(copied("x")), t0 + secs(1));
            // A burst of chat toasts, each under the 5 s of the one before.
            for (i, at) in [2, 3, 4].into_iter().enumerate() {
                let key = format!("b{i}");
                s.apply(Event::Notice(toast_notice(&key, &key)), t0 + secs(at));
            }
            // The first toast's own time is untouched: "Disalin" is next.
            assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION), "{context}");
            s.apply(Event::Tick, t0 + NOTICE_DURATION);
            assert_eq!(s.view(), View::Notice(copied("x")), "{context}");
            // Then the burst, oldest first.
            let mut at = t0 + NOTICE_DURATION + COPIED_DURATION;
            for key in ["b0", "b1", "b2"] {
                s.apply(Event::Tick, at);
                let shown = s.current.as_ref().map(|(n, _)| n.key.clone());
                assert_eq!(shown.as_deref(), Some(key), "{context}");
                at += NOTICE_DURATION;
            }
        }
    }

    #[test]
    fn a_new_toast_over_a_slot_never_jumps_ahead_of_an_older_queued_one() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(copied("x")), t0);
        let ms = Duration::from_millis;
        s.apply(Event::Notice(toast_notice("a", "A")), t0 + ms(200));
        s.apply(Event::Notice(toast_notice("b", "B")), t0 + ms(400));
        // "Disalin" ends: A is the slot, B still waits.
        let a_at = t0 + COPIED_DURATION;
        s.apply(Event::Tick, a_at);
        assert_eq!(s.toast_slot().map(|n| n.key.as_str()), Some("a"));
        s.apply(Event::Notice(toast_notice("c", "C")), a_at + secs(1));
        assert_eq!(s.toast_slot().map(|n| n.key.as_str()), Some("a"));
        s.apply(Event::Tick, a_at + NOTICE_DURATION);
        assert_eq!(s.toast_slot().map(|n| n.key.as_str()), Some("b"));
        s.apply(Event::Tick, a_at + NOTICE_DURATION + NOTICE_DURATION);
        assert_eq!(s.toast_slot().map(|n| n.key.as_str()), Some("c"));
    }

    #[test]
    fn a_replacing_toast_starts_without_the_pointer() {
        let t0 = Instant::now();
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(toast_notice("t1", "Satu")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        assert!(s.toast_pointer());
        assert_eq!(s.next_deadline(), None, "held on the strip");
        let later = t0 + secs(2);
        s.apply(Event::Notice(toast_notice("t2", "Dua")), later);
        assert_eq!(s.waiting_strip().map(|n| n.title.as_str()), Some("Dua"));
        assert!(!s.toast_pointer(), "App tells again on its next move");
        assert_eq!(s.next_deadline(), Some(later + NOTICE_DURATION));
    }

    #[test]
    fn a_panel_closed_by_a_key_under_the_pointer_gives_the_slot_not_a_peek() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Hover(true), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        // The pointer rests on the toast's strip; a key shuts the panel.
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        s.apply(Event::PrintScreen, t0 + secs(2));
        assert_eq!(s.view(), View::MediaCompact);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        assert!(!s.toast_pointer(), "the pointer is not on the slot");
        assert!(!s.toast_is_peeking());
        // Its time runs again, with the leave's grace at most.
        assert!(s.next_deadline().is_some());
        // The panel opening again by a key moves it back to the strip, and a
        // pointer that peeked at the slot is not on the strip either.
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        assert!(s.toast_is_peeking());
        s.apply(Event::SearchHotkey, t0 + secs(2));
        assert!(matches!(s.view(), View::Panel(_)));
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        assert!(!s.toast_pointer());
    }

    #[test]
    fn a_held_strip_closed_by_a_key_after_its_time_gets_the_leave_grace() {
        // Idle under the panel: the toast shows full for the grace, seen.
        let t0 = Instant::now();
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        s.apply(Event::Tick, t0 + secs(20));
        assert_eq!(s.toast_form(), Some(ToastForm::Strip), "held");
        let closed = t0 + secs(21);
        s.apply(Event::PrintScreen, closed);
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        assert_eq!(s.view(), View::Notice(toast_notice("t1", "Ibu")));
        assert_eq!(s.next_deadline(), Some(closed + SHOT_LEAVE_GRACE));
        s.apply(Event::Tick, closed + SHOT_LEAVE_GRACE - Duration::from_millis(1));
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        s.apply(Event::Tick, closed + SHOT_LEAVE_GRACE);
        assert_eq!(s.toast_form(), None);
        assert!(!s.toast_dot_shown(), "it showed full: seen");
        // Media under the panel: the slot, with the grace to run.
        let mut s = busy("media", t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        s.apply(Event::Tick, t0 + secs(20));
        assert_eq!(s.toast_form(), Some(ToastForm::Strip), "held");
        s.apply(Event::PrintScreen, closed);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        assert_eq!(s.next_deadline(), Some(closed + SHOT_LEAVE_GRACE));
        s.apply(Event::Tick, closed + secs(1));
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
    }

    #[test]
    fn a_toast_behind_a_full_one_queues_as_before() {
        let t0 = Instant::now();
        let mut s = busy("idle", t0);
        s.apply(Event::Notice(toast_notice("t1", "Satu")), t0);
        s.apply(Event::Media(Some(media(true))), t0);
        // Full once, full until it ends: the next one waits its turn.
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        s.apply(Event::Notice(toast_notice("t2", "Dua")), t0 + secs(1));
        match s.view() {
            View::Notice(n) => assert_eq!(n.title, "Satu"),
            other => panic!("{other:?}"),
        }
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        // The second one is a busy toast now (music under it): a slot.
        assert_eq!(s.toast_slot().map(|n| n.title.as_str()), Some("Dua"));
        assert_eq!(
            s.next_deadline(),
            Some(t0 + NOTICE_DURATION + NOTICE_DURATION)
        );
        // Nothing was missed: a toast seen full leaves no dot.
        assert!(!s.toast_dot_shown());
    }

    #[test]
    fn the_panel_closing_mid_toast_keeps_the_time_and_shows_it_full() {
        let t0 = Instant::now();
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        s.apply(Event::Hover(false), t0 + secs(2));
        s.apply(Event::Dismiss, t0 + secs(2));
        // Nothing under it now: the toast is the whole island, with the time
        // it had left.
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
        // Once full it stays full, whatever comes under it.
        s.apply(Event::Media(Some(media(true))), t0 + secs(3));
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert_eq!(s.view(), View::MediaCompact);
        assert!(!s.toast_dot_shown(), "it was seen");
    }

    #[test]
    fn music_ending_under_a_slot_hands_the_toast_the_whole_island() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::Media(None), t0 + secs(1));
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
    }

    #[test]
    fn a_strip_over_a_panel_that_lingers_after_its_editor_stays_a_strip() {
        // The editor held the panel open with the pointer away; it closes and
        // the panel lingers. The toast is judged on the panel that stays, not
        // on the Idle it passes through inside the same `apply`.
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Hover(true), t0);
        s.apply(Event::EditorOpen(true), t0);
        s.apply(Event::Hover(false), t0);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        s.apply(Event::EditorOpen(false), t0 + secs(1));
        assert_eq!(s.view(), View::Panel(Page::Calendar), "it lingers");
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        assert_eq!(s.waiting_strip().map(|n| n.title.as_str()), Some("Ibu"));
    }

    #[test]
    fn the_panel_opening_over_a_slot_moves_the_toast_to_the_strip() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        s.apply(Event::Hover(true), t0 + secs(1));
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        assert!(matches!(s.view(), View::Panel(_)));
        assert_eq!(
            s.waiting_strip().map(|n| n.title.as_str()),
            Some("Ibu"),
            "hover elsewhere on the compact notch still opens the panel"
        );
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
    }

    #[test]
    fn the_dot_comes_only_from_an_unseen_busy_toast() {
        let t0 = Instant::now();
        // A toast that was full from the start leaves nothing.
        let mut s = busy("idle", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert!(!s.toast_dot_shown());
        // A busy one that ran out unseen does, on the compact views and Idle.
        let mut s = busy("lyric", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert!(!s.toast_dot_shown(), "the slot is showing");
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert!(s.toast_dot_shown());
        s.apply(Event::Media(None), t0 + secs(9));
        assert_eq!(s.view(), View::Idle);
        assert!(s.toast_dot_shown());
        // Not while the panel or a fullscreen app has the island.
        s.apply(Event::Hover(true), t0 + secs(10));
        assert!(!s.toast_dot_shown());
        s.apply(Event::Hover(false), t0 + secs(11));
        s.apply(Event::Dismiss, t0 + secs(11));
        assert!(s.toast_dot_shown());
        s.apply(Event::Fullscreen(true), t0 + secs(12));
        assert!(!s.toast_dot_shown());
    }

    #[test]
    fn a_click_counts_as_seen_and_leaves_no_dot() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        let fx = s.apply(Event::Click(Hit::ToastSlot), t0 + secs(1));
        assert_eq!(fx, vec![Effect::OpenTarget(chrome_target("Ibu"))]);
        assert_eq!(s.view(), View::MediaCompact);
        assert!(!s.toast_dot_shown());
        // The same for the strip, and the panel stays open.
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        let fx = s.apply(Event::Click(Hit::Strip), t0 + secs(1));
        assert_eq!(fx, vec![Effect::OpenTarget(chrome_target("Ibu"))]);
        assert_eq!(s.view(), View::Panel(Page::Calendar));
        assert!(s.waiting_strip().is_none());
        s.apply(Event::Hover(false), t0 + secs(2));
        s.apply(Event::Dismiss, t0 + secs(2));
        assert!(!s.toast_dot_shown());
    }

    #[test]
    fn a_peek_shows_the_full_toast_clears_the_dot_and_gives_the_slot_back() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Satu")), t0);
        s.apply(Event::Notice(toast_notice("t2", "Dua")), t0 + secs(1));
        // The first went unseen: a dot, behind the slot.
        s.apply(Event::Tick, t0 + secs(1) + NOTICE_DURATION);
        assert!(s.toast_dot_shown());
        s.apply(Event::Notice(toast_notice("t3", "Tiga")), t0 + secs(20));
        s.apply(Event::Notice(toast_notice("t4", "Empat")), t0 + secs(21));
        // The pointer on the logo: the full toast, held while it stays.
        s.apply(Event::ToastPointer(true), t0 + secs(22));
        match s.view() {
            View::Notice(n) => assert_eq!(n.title, "Empat"),
            other => panic!("{other:?}"),
        }
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        assert!(s.toast_slot().is_none());
        assert!(!s.toast_dot_shown());
        assert_eq!(s.next_deadline(), None, "held under the pointer");
        // Leaving gives the slot back, with at least the grace left.
        s.apply(Event::ToastPointer(false), t0 + secs(30));
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        assert_eq!(s.next_deadline(), Some(t0 + secs(30) + SHOT_LEAVE_GRACE));
        s.apply(Event::Tick, t0 + secs(30) + SHOT_LEAVE_GRACE);
        assert_eq!(s.view(), View::MediaCompact);
        // It was seen full by the peek: no dot, and the earlier one cleared.
        assert!(!s.toast_dot_shown());
    }

    #[test]
    fn a_peek_is_not_latched() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        s.apply(Event::ToastPointer(false), t0 + secs(2));
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        // A panel opening during it is the strip, not a latched full toast.
        s.apply(Event::Hover(true), t0 + secs(3));
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
    }

    #[test]
    fn a_peek_blocks_hover_from_opening_the_panel_under_the_full_toast() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        s.apply(Event::Hover(true), t0 + secs(1));
        assert!(matches!(s.view(), View::Notice(_)));
        assert!(!s.panel_is_open());
        // Clicking the peeked full toast is the notice's own click.
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(2));
        assert_eq!(fx, vec![Effect::OpenTarget(chrome_target("Ibu"))]);
        assert!(!s.toast_dot_shown());
    }

    // ---- the ✕ of a timed full notice ----

    fn mole_failed() -> Notice {
        Notice {
            key: "mole-failed".into(),
            source: "Mole".into(),
            title: "Mole gagal".into(),
            body: String::new(),
            kind: NoticeKind::MoleFailed,
        }
    }

    #[test]
    fn notice_close_on_a_real_toast_returns_no_effects_and_drops_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert!(s.notice_close_shown());
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
        assert_eq!(fx, vec![]);
        assert_eq!(s.view(), View::Idle);
        assert!(!s.notice_close_shown());
        // The body click on the same toast still opens its target.
        let mut s = st();
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        let fx = s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(fx, vec![Effect::OpenTarget(chrome_target("Ibu"))]);
    }

    #[test]
    fn notice_close_never_opens_claude_or_starts_the_pomodoro() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(done("s1")), t0);
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
        assert_eq!(fx, vec![]);
        assert_eq!(s.view(), View::Idle);
        // A real READY Pomodoro notice: the close never starts the next phase.
        let ready = || {
            let mut s = st();
            s.apply(Event::Click(Hit::PomoStartPause), t0);
            s.apply(Event::Tick, t0 + mins(25));
            let View::Notice(n) = s.view() else {
                panic!("{:?}", s.view())
            };
            assert_eq!(n.kind, NoticeKind::Pomodoro);
            assert_eq!(s.pomodoro().status(), PomoStatus::Ready);
            s
        };
        let mut s = ready();
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + mins(25) + secs(1));
        assert_eq!(fx, vec![]);
        assert_eq!(s.pomodoro().status(), PomoStatus::Ready);
        assert_ne!(s.view(), View::Notice(done("s1")));
        // Contrast: a body click on the same notice does start it.
        let mut s = ready();
        s.apply(Event::Click(Hit::Body), t0 + mins(25) + secs(1));
        assert_ne!(s.pomodoro().status(), PomoStatus::Ready);
    }

    #[test]
    fn notice_close_shows_the_next_queued_notice_at_once() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(toast_notice("t1", "Satu")), t0);
        s.apply(Event::Notice(copied("x")), t0);
        s.apply(Event::Notice(done("s1")), t0);
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
        assert_eq!(fx, vec![]);
        assert_eq!(s.view(), View::Notice(copied("x")));
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(2));
        assert_eq!(fx, vec![]);
        assert_eq!(s.view(), View::Notice(done("s1")));
        // The new notice has its whole time.
        assert_eq!(s.next_deadline(), Some(t0 + secs(2) + NOTICE_DURATION));
    }

    #[test]
    fn notice_close_in_fullscreen_with_an_empty_queue_hides_the_island() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert!(matches!(s.view(), View::Notice(_)));
        assert!(s.notice_close_shown());
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
        assert_eq!(fx, vec![]);
        assert_eq!(s.view(), View::Hidden);
    }

    #[test]
    fn notice_close_sets_no_unread_dot() {
        let t0 = Instant::now();
        // Compact style (the default), a toast shown full over an idle notch.
        let mut s = st();
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
        assert!(!s.toast_dot);
        assert!(!s.toast_dot_shown());
        // The peeked full toast over a slot: the same.
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        s.apply(Event::Click(Hit::NoticeClose), t0 + secs(2));
        assert!(!s.toast_dot);
        assert!(!s.toast_dot_shown());
    }

    #[test]
    fn notice_close_is_never_shown_for_the_notices_with_buttons_or_sticky() {
        let t0 = Instant::now();
        // Sticky kinds shown as `current` in fullscreen.
        for notice in [reminder("r1"), waiting("w1"), mole_failed()] {
            let mut s = st();
            s.apply(Event::Fullscreen(true), t0);
            s.apply(Event::Notice(notice.clone()), t0);
            assert!(matches!(s.view(), View::Notice(_)), "{notice:?}");
            assert!(!s.notice_close_shown(), "{notice:?}");
            let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
            assert_eq!(fx, vec![], "{notice:?}");
            assert!(matches!(s.view(), View::Notice(_)), "{notice:?}");
        }
        // The same sticky notices (and the offer) on the closed notch: the
        // view comes from `base_view`, `current` is None.
        for notice in [reminder("r1"), waiting("w1"), mole_failed(), available()] {
            let mut s = st();
            s.apply(Event::Notice(notice.clone()), t0);
            assert!(matches!(s.view(), View::Notice(_)), "{notice:?}");
            assert!(!s.notice_close_shown(), "{notice:?}");
            let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
            assert_eq!(fx, vec![], "{notice:?}");
            assert!(matches!(s.view(), View::Notice(_)), "{notice:?}");
        }
        // Buttons of their own.
        for notice in [
            shot(1, false),
            clip_preview(2),
            arranged(ArrangeSave::Offer),
        ] {
            let mut s = st();
            s.apply(Event::Notice(notice.clone()), t0);
            assert!(matches!(s.view(), View::Notice(_)), "{notice:?}");
            assert!(!s.notice_close_shown(), "{notice:?}");
            let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
            assert_eq!(fx, vec![], "{notice:?}");
            assert!(matches!(s.view(), View::Notice(_)), "{notice:?}");
        }
    }

    #[test]
    fn notice_closable_lists_exactly_the_timed_kinds() {
        let mk = |kind: NoticeKind| Notice {
            key: "k".into(),
            source: String::new(),
            title: String::new(),
            body: String::new(),
            kind,
        };
        let closable = [
            NoticeKind::App {
                app_id: None,
                toast: None,
            },
            NoticeKind::ClaudeDone {
                session_id: "s".into(),
            },
            NoticeKind::BatteryLow,
            NoticeKind::Pomodoro,
            NoticeKind::Greeting {
                period: crate::greeting::DayPeriod::Morning,
            },
            NoticeKind::SleepReminder { hour: 2 },
            NoticeKind::SystemLow,
            NoticeKind::CleanDone,
            NoticeKind::MoleDone,
            NoticeKind::Copied,
            NoticeKind::ShotSaved { path: None },
            NoticeKind::ShotDeleted,
            NoticeKind::DevicePlugged { letter: 'E' },
            NoticeKind::DeviceSafe,
            NoticeKind::UpdateProgress { pct: 5 },
            NoticeKind::UpdateFailed,
            NoticeKind::UpdateInfo,
        ];
        for kind in closable {
            assert!(notice_closable(&mk(kind.clone())), "{kind:?}");
        }
        let not_closable = [
            NoticeKind::Screenshot {
                shot: 1,
                secs: 8,
                delete_if_ignored: false,
            },
            NoticeKind::ClipPreview { id: 1 },
            NoticeKind::Arranged {
                save: ArrangeSave::None,
            },
            NoticeKind::Reminder { id: "r".into() },
            NoticeKind::ClaudeWaiting {
                session_id: "s".into(),
            },
            NoticeKind::MoleFailed,
            NoticeKind::UpdateAvailable {
                version: "3.11.0".into(),
            },
        ];
        for kind in not_closable {
            assert!(!notice_closable(&mk(kind.clone())), "{kind:?}");
        }
    }

    #[test]
    fn notice_close_is_not_shown_on_a_strip_or_a_slot_but_is_on_the_peek() {
        let t0 = Instant::now();
        // Strip: the panel is open under the toast.
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        assert!(!s.notice_close_shown());
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
        assert_eq!(fx, vec![]);
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        // Slot: MediaCompact.
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        assert!(!s.notice_close_shown());
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
        assert_eq!(fx, vec![]);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        // Peek: the full toast over the slot, and the ✕ closes it.
        s.apply(Event::ToastPointer(true), t0 + secs(2));
        assert!(s.notice_close_shown());
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(3));
        assert_eq!(fx, vec![]);
        assert_eq!(s.view(), View::MediaCompact);
        assert!(s.toast_slot().is_none());
    }

    #[test]
    fn notice_close_keeps_a_visit_that_began_on_the_notice_from_opening_the_panel() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::OpenMode(OpenMode::Hover), t0);
        s.apply(Event::Notice(done("s1")), t0);
        // The pointer arrives on the notice, which has no button of its own:
        // hover alone would open the panel once it is gone.
        s.apply(Event::Hover(true), t0 + secs(1));
        assert!(matches!(s.view(), View::Notice(_)));
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(2));
        assert_eq!(fx, vec![]);
        assert!(!matches!(s.view(), View::Panel(_)), "{:?}", s.view());
        // A toast (with an app id) the same.
        let mut s = st();
        s.apply(Event::OpenMode(OpenMode::Hover), t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::Hover(true), t0 + secs(1));
        s.apply(Event::Click(Hit::NoticeClose), t0 + secs(2));
        assert!(!matches!(s.view(), View::Panel(_)), "{:?}", s.view());
        // The pointer leaving and coming back is a new visit: the panel opens.
        s.apply(Event::Hover(false), t0 + secs(3));
        s.apply(Event::Hover(true), t0 + secs(4));
        assert!(matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn notice_close_shows_the_panel_again_when_the_visit_began_on_it() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::OpenMode(OpenMode::Hover), t0);
        s.apply(Event::Hover(true), t0);
        assert!(matches!(s.view(), View::Panel(_)));
        s.apply(Event::Notice(done("s1")), t0 + secs(1));
        assert!(matches!(s.view(), View::Notice(_)));
        // The panel is on screen again, so the calendar asks for its days:
        // the only effect, and none comes from the ✕ itself.
        let fx = s.apply(Event::Click(Hit::NoticeClose), t0 + secs(2));
        assert!(
            fx.iter()
                .all(|e| matches!(e, Effect::RefreshCalendar { .. })),
            "{fx:?}"
        );
        assert!(matches!(s.view(), View::Panel(_)), "{:?}", s.view());
    }

    #[test]
    fn notice_close_click_arms_no_linger() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(done("s1")), t0);
        let trigger = s.linger_trigger(&Event::Click(Hit::NoticeClose), t0);
        assert_eq!(trigger, LingerTrigger::No);
        s.apply(Event::Click(Hit::NoticeClose), t0 + secs(1));
        assert!(!s.lingering);
        assert_eq!(s.linger_until, None);
    }

    #[test]
    fn opening_the_notifikasi_page_clears_the_dot_and_marks_the_toast_seen() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert!(s.toast_dot_shown());
        open_on(&mut s, Page::Notifications, t0 + secs(6));
        s.apply(Event::Hover(false), t0 + secs(7));
        s.apply(Event::Dismiss, t0 + secs(7));
        assert!(!s.toast_dot_shown());
        // A toast arriving over that page is the page's already.
        let mut s = busy("panel", t0);
        open_on(&mut s, Page::Notifications, t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0 + secs(1));
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        s.apply(Event::Tick, t0 + secs(1) + NOTICE_DURATION);
        s.apply(Event::Hover(false), t0 + secs(8));
        s.apply(Event::Dismiss, t0 + secs(8));
        assert!(!s.toast_dot_shown());
    }

    #[test]
    fn the_full_style_never_sets_the_dot_and_clears_it() {
        let t0 = Instant::now();
        let mut s = busy("media", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert!(s.toast_dot_shown());
        s.apply(Event::ToastStyle(ToastStyle::Full), t0 + secs(6));
        assert!(!s.toast_dot_shown());
        s.apply(Event::Notice(toast_notice("t2", "Dua")), t0 + secs(7));
        s.apply(Event::Tick, t0 + secs(7) + NOTICE_DURATION);
        assert!(!s.toast_dot_shown());
    }

    #[test]
    fn switching_to_the_full_style_turns_a_tucked_toast_full_at_once() {
        let t0 = Instant::now();
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        s.apply(Event::ToastStyle(ToastStyle::Full), t0 + secs(2));
        assert_eq!(s.toast_form(), Some(ToastForm::Full));
        assert!(matches!(s.view(), View::Notice(_)));
        assert_eq!(s.next_deadline(), Some(t0 + NOTICE_DURATION));
    }

    #[test]
    fn the_sticky_strip_yields_to_the_toast_and_comes_back() {
        let t0 = Instant::now();
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(waiting("a")), t0);
        assert_eq!(
            s.waiting_strip().map(|n| n.source.as_str()),
            Some("Claude Code")
        );
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0 + secs(1));
        assert_eq!(s.waiting_strip().map(|n| n.title.as_str()), Some("Ibu"));
        assert_eq!(
            s.shown_panel().and_then(|p| p.strip).map(|n| n.title),
            Some("Ibu".to_string())
        );
        s.apply(Event::Tick, t0 + secs(1) + NOTICE_DURATION);
        assert_eq!(
            s.waiting_strip().map(|n| n.source.as_str()),
            Some("Claude Code")
        );
        // A click on the sticky strip dismisses the sticky one, as before.
        s.apply(Event::Click(Hit::Strip), t0 + secs(7));
        assert!(s.waiting_strip().is_none());
    }

    #[test]
    fn the_pointer_on_the_strip_holds_the_toast_and_leaving_gives_the_grace() {
        let t0 = Instant::now();
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        assert_eq!(s.next_deadline(), None);
        s.apply(Event::Tick, t0 + secs(60));
        assert_eq!(s.toast_form(), Some(ToastForm::Strip), "held");
        s.apply(Event::ToastPointer(false), t0 + secs(60));
        assert_eq!(s.next_deadline(), Some(t0 + secs(60) + SHOT_LEAVE_GRACE));
        s.apply(Event::Tick, t0 + secs(62));
        assert!(s.toast_form().is_none());
        // Leaving the island (Hover(false)) also lets go, with the grace.
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        s.apply(Event::ToastPointer(true), t0 + secs(1));
        s.apply(Event::Hover(false), t0 + secs(50));
        assert!(!s.toast_pointer());
        assert_eq!(s.next_deadline(), Some(t0 + secs(50) + SHOT_LEAVE_GRACE));
    }

    #[test]
    fn hover_and_stay_latches_a_panel_that_shows_a_toast_strip() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::OpenMode(OpenMode::HoverStay), t0);
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        s.apply(Event::Hover(true), t0 + secs(1));
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        s.apply(Event::Hover(false), t0 + secs(2));
        assert!(
            matches!(s.view(), View::Panel(_)),
            "latched: it stays until a click outside"
        );
        // A panel opened with the toast already over it latches too.
        let mut s = st();
        s.apply(Event::OpenMode(OpenMode::HoverStay), t0);
        s.apply(Event::Hover(true), t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0 + secs(1));
        s.apply(Event::Hover(false), t0 + secs(2));
        assert!(matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn click_mode_opens_the_panel_from_the_compact_notch_beside_a_slot() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::OpenMode(OpenMode::Click), t0);
        s.apply(Event::Media(Some(media(true))), t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
        s.apply(Event::Click(Hit::Body), t0 + secs(1));
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
        assert!(matches!(s.view(), View::Panel(_)));
    }

    #[test]
    fn a_strip_toast_does_not_block_the_wheel_or_the_page_dots() {
        let t0 = Instant::now();
        let mut s = busy("panel", t0);
        s.apply(Event::Notice(toast_notice("t1", "Ibu")), t0);
        let page = s.page();
        s.apply(Event::Wheel(-120), t0 + secs(1));
        assert_ne!(s.page(), page, "the panel still turns its pages");
        assert_eq!(s.toast_form(), Some(ToastForm::Strip));
    }

    #[test]
    fn a_toast_the_queue_hands_over_starts_with_clean_flags() {
        let t0 = Instant::now();
        let mut s = busy("idle", t0);
        s.apply(Event::Notice(toast_notice("t1", "Satu")), t0);
        s.apply(Event::Notice(toast_notice("t2", "Dua")), t0);
        s.apply(Event::Media(Some(media(true))), t0 + secs(1));
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        // The second one met a busy notch fresh: a slot, no latch from the
        // first one's full time.
        assert_eq!(s.toast_form(), Some(ToastForm::Slot));
    }

    // ---- sticky note reminders ----

    fn sticky_reminder(id: &str) -> Notice {
        Notice {
            key: format!("vale-sticky-remind-{id}"),
            source: "Vale".into(),
            title: format!("Belanja {id}"),
            body: "17.00".into(),
            kind: NoticeKind::StickyReminder { id: id.into() },
        }
    }

    #[test]
    fn a_sticky_note_reminder_is_sticky_has_no_close_button_and_one_slot_per_note() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(sticky_reminder("a")), t0);
        assert_eq!(s.view(), View::Notice(sticky_reminder("a")));
        assert!(!notice_closable(&sticky_reminder("a")), "not closable by x, like a reminder");
        assert!(notice_has_action(&sticky_reminder("a")));
        // It outlives the notice time: it is sticky.
        s.apply(Event::Tick, t0 + NOTICE_DURATION + secs(1));
        assert_eq!(s.view(), View::Notice(sticky_reminder("a")));
        // The same note again replaces its slot; another note has its own.
        s.apply(Event::Notice(sticky_reminder("a")), t0 + secs(30));
        s.apply(Event::Notice(sticky_reminder("b")), t0 + secs(31));
        assert_eq!(s.view(), View::Notice(sticky_reminder("b")), "the newest is shown");
        s.apply(Event::StickyReminderCleared("b".into()), t0 + secs(32));
        assert_eq!(s.view(), View::Notice(sticky_reminder("a")), "a's slot stayed");
        s.apply(Event::StickyReminderCleared("a".into()), t0 + secs(33));
        assert_eq!(s.view(), View::Idle);
        s.apply(Event::StickyReminderCleared("gone".into()), t0 + secs(34));
    }

    #[test]
    fn countdown_notice_is_closable_and_times_out() {
        let t0 = Instant::now();
        let mut s = st();
        let n = Notice {
            key: "vale-countdown-c1".into(),
            source: "Hitung mundur".into(),
            title: "Rilis".into(),
            body: "Hari ini!".into(),
            kind: NoticeKind::Countdown { id: "c1".into() },
        };
        assert!(notice_kind_closable(&n.kind));
        assert!(!notice_has_action(&n), "a click only dismisses it");
        s.apply(Event::Notice(n.clone()), t0);
        assert_eq!(s.view(), View::Notice(n.clone()));
        s.apply(Event::Tick, t0 + NOTICE_DURATION - secs(1));
        assert_eq!(s.view(), View::Notice(n));
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert_eq!(s.view(), View::Idle, "an ordinary timed notice, not sticky");
    }

    #[test]
    fn countdown_notices_on_one_tick_show_one_after_the_other() {
        let t0 = Instant::now();
        let mut s = st();
        let n = |id: &str| Notice {
            key: format!("vale-countdown-{id}"),
            source: "Hitung mundur".into(),
            title: format!("Rilis {id}"),
            body: "Hari ini!".into(),
            kind: NoticeKind::Countdown { id: id.into() },
        };
        s.apply(Event::Notice(n("a")), t0);
        s.apply(Event::Notice(n("b")), t0);
        assert_eq!(s.view(), View::Notice(n("a")));
        s.apply(Event::Tick, t0 + NOTICE_DURATION);
        assert_eq!(s.view(), View::Notice(n("b")), "the second waited, not merged or dropped");
        s.apply(Event::Tick, t0 + NOTICE_DURATION * 2);
        assert_eq!(s.view(), View::Idle);
    }

    #[test]
    fn the_chips_snooze_and_open_and_the_body_is_open() {
        let t0 = Instant::now();
        for (hit, want) in [
            (Hit::StickySnooze, Effect::StickySnooze("a".into())),
            (Hit::StickyOpen, Effect::StickyOpen("a".into())),
            (Hit::Body, Effect::StickyOpen("a".into())),
        ] {
            let mut s = st();
            s.apply(Event::Notice(sticky_reminder("a")), t0);
            assert_eq!(s.apply(Event::Click(hit.clone()), t0 + secs(1)), vec![want], "{hit:?}");
            assert_eq!(s.view(), View::Idle, "{hit:?} takes the notice down");
        }
        // A chip with no sticky reminder showing does nothing.
        let mut s = st();
        assert_eq!(s.apply(Event::Click(Hit::StickySnooze), t0), vec![]);
        assert_eq!(s.apply(Event::Click(Hit::StickyOpen), t0), vec![]);
    }

    #[test]
    fn in_click_mode_the_body_of_a_sticky_reminder_is_open_after_its_notice_time_too() {
        let t0 = Instant::now();
        for at in [t0 + secs(1), t0 + NOTICE_DURATION + secs(1)] {
            let mut s = st();
            s.apply(Event::OpenMode(OpenMode::Click), t0);
            s.apply(Event::Notice(sticky_reminder("a")), t0);
            s.apply(Event::Tick, at);
            assert_eq!(s.view(), View::Notice(sticky_reminder("a")));
            assert_eq!(
                s.apply(Event::Click(Hit::Body), at),
                vec![Effect::StickyOpen("a".into())],
                "{:?} after the notice",
                at - t0
            );
            assert_eq!(s.view(), View::Idle, "the click opens no panel");
        }
    }

    #[test]
    fn a_sticky_note_reminder_over_an_open_panel_is_the_strip_and_its_click_opens_the_note() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Notice(sticky_reminder("a")), t0);
        s.apply(Event::Hover(true), t0 + secs(1));
        s.apply(Event::Hover(false), t0 + secs(2));
        s.apply(Event::Hover(true), t0 + secs(3));
        if matches!(s.view(), View::Panel(_)) {
            assert_eq!(s.waiting_strip().map(|n| n.kind.clone()), Some(sticky_reminder("a").kind));
            assert_eq!(
                s.apply(Event::Click(Hit::StickyOpen), t0 + secs(4)),
                vec![Effect::StickyOpen("a".into())]
            );
        }
    }

    #[test]
    fn a_sticky_note_reminder_in_fullscreen_shows_briefly_and_returns() {
        let t0 = Instant::now();
        let mut s = st();
        s.apply(Event::Fullscreen(true), t0);
        s.apply(Event::Notice(sticky_reminder("a")), t0);
        assert_eq!(s.view(), View::Notice(sticky_reminder("a")));
        s.apply(Event::Tick, t0 + secs(5));
        assert_eq!(s.view(), View::Hidden);
        s.apply(Event::Fullscreen(false), t0 + secs(6));
        assert_eq!(s.view(), View::Notice(sticky_reminder("a")));
    }

    #[test]
    fn clip_preview_opens_on_the_clipboard_page_only_and_back_closes_it() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Notes, t0);
        s.apply(Event::ClipPreview(Some(7)), t0);
        assert_eq!(s.clip_preview(), None);
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::ClipPreview(Some(7)), t0);
        assert_eq!(s.clip_preview(), Some(7));
        assert!(s.apply(Event::Click(Hit::ClipPreviewBack), t0).is_empty());
        assert_eq!(s.clip_preview(), None);
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
    }

    #[test]
    fn clip_preview_ends_with_the_page_and_the_panel() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::ClipPreview(Some(7)), t0);
        assert_eq!(s.clip_preview(), Some(7));
        s.apply(Event::PageFlick { next: true }, t0);
        assert_ne!(s.page(), Page::Clipboard);
        assert_eq!(s.clip_preview(), None);
        s.apply(Event::PageFlick { next: false }, t0);
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        assert_eq!(s.clip_preview(), None);

        s.apply(Event::ClipPreview(Some(7)), t0);
        assert_eq!(s.clip_preview(), Some(7));
        leave(&mut s, t0);
        assert_eq!(s.clip_preview(), None);
    }

    #[test]
    fn clip_preview_keeps_the_closing_panel_tall() {
        use crate::ui::geometry::{ShapeKind, panel_kind};
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::ClipPreview(Some(7)), t0);
        let shown = s.shown_panel().expect("the panel shows");
        assert_eq!(shown.clip_preview, Some(7));
        leave(&mut s, t0);
        assert_eq!(s.clip_preview(), None);
        assert_eq!(
            panel_kind(
                shown.page,
                shown.cli_tall,
                shown.cleaner.is_some(),
                shown.clip_preview.is_some(),
            ),
            ShapeKind::PanelTall
        );
    }

    #[test]
    fn clip_preview_stays_open_when_its_menu_closes_and_ends_after_linger() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        // Past any linger from opening the page: only the menu holds the panel
        // once the pointer moves onto it.
        let t1 = t0 + ACTIVITY_LINGER;
        s.apply(Event::MenuOpen(true), t1);
        s.apply(Event::Hover(false), t1);
        s.apply(Event::ClipPreview(Some(7)), t1);
        s.apply(Event::MenuOpen(false), t1);
        assert_eq!(s.clip_preview(), Some(7));
        assert_eq!(s.view(), View::Panel(Page::Clipboard));
        s.apply(Event::Tick, t1 + ACTIVITY_LINGER);
        assert_eq!(s.clip_preview(), None);
    }

    #[test]
    fn clip_preview_ends_in_fullscreen() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::ClipPreview(Some(7)), t0);
        assert_eq!(s.clip_preview(), Some(7));
        s.apply(Event::Fullscreen(true), t0);
        assert_eq!(s.clip_preview(), None);
        assert_eq!(s.view(), View::Hidden);
    }

    #[test]
    fn clip_zoom_click_keeps_the_preview_open() {
        let t0 = Instant::now();
        let mut s = st();
        open_on(&mut s, Page::Clipboard, t0);
        s.apply(Event::ClipPreview(Some(7)), t0);
        assert_eq!(
            s.apply(Event::Click(Hit::ClipPreviewImage), t0),
            vec![Effect::Clip(ClipAction::PreviewZoom)]
        );
        assert_eq!(s.clip_preview(), Some(7));

        open_on(&mut s, Page::Notes, t0);
        assert!(s.apply(Event::Click(Hit::ClipPreviewImage), t0).is_empty());
    }

    #[test]
    fn notes_view_is_picked_by_its_button_and_saved_once() {
        let t0 = Instant::now();
        let mut s = st();
        assert_eq!(s.notes_view(), NotesView::Cards);
        open_on(&mut s, Page::Notes, t0);
        assert_eq!(
            s.apply(Event::Click(Hit::NotesView(NotesView::List)), t0),
            vec![Effect::SaveNotesView(NotesView::List)]
        );
        assert_eq!(s.notes_view(), NotesView::List);
        // The view already shown: nothing to save.
        assert!(s.apply(Event::Click(Hit::NotesView(NotesView::List)), t0).is_empty());
        // At startup the saved view is set without a save.
        let mut fresh = st();
        assert!(fresh.apply(Event::NotesViewSetting(NotesView::Compact), t0).is_empty());
        assert_eq!(fresh.notes_view(), NotesView::Compact);
    }
}
