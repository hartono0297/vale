//! The setup window's pure part: screens, geometry, hits, clicks and keys.
//! No window and no drawing; `window.rs` paints what `layout` returns.
//! Sizes are in dip and follow direction F in `docs/design/setup-awal-v3.html`.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};

use super::Event;
use super::choices::{Choices, MORE, OFTEN, Step, pages_for};
use super::desk::{
    CARD_PAD_BOTTOM, CARD_PAD_TOP, CARD_PAD_X, CARD_SIDE, arrow_rect, card_rect, notch_rect, rows,
};
use crate::config::{OpenMode, Style};
use crate::i18n::{self, Key, Lang, text};
use crate::model::Page;
use crate::pages::PanelPages;
use crate::theme::Mascot;
pub use crate::ui::geometry::Rect;

pub const WIN_W: f32 = 640.0;
pub const WIN_H: f32 = 620.0;
/// The title bar: the window name, ID | EN and the close button.
pub const TITLE_H: f32 = 44.0;
const CARD_X: f32 = CARD_SIDE + CARD_PAD_X;
const CARD_W: f32 = WIN_W - 2.0 * CARD_X;
const BUTTON_H: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Welcome,
    Shape,
    Mascot,
    Features,
    Open,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Lang(Lang),
    Close,
    Notch,
    Peek,
    Vale,
    Own,
    Shape(Style),
    Mascot(Option<Mascot>),
    Feature(Page),
    Open(OpenMode),
    SkipRest,
    Back,
    Next,
    Change,
    Start,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub screen: Screen,
    pub choices: Choices,
    /// The run's base pages.
    pub pages: PanelPages,
    pub lang: Lang,
    pub first_run: bool,
    /// Screen 0's try-out is done; stays true until the window closes.
    pub tried: bool,
    /// The desk notch's panel is open.
    pub open: bool,
    /// The open panel came from the screen 0 introduction.
    pub intro: bool,
    /// Step 4's open-mode try succeeded.
    pub try_ok: bool,
    /// Wrapping count of "say hi again" clicks on the mascot step.
    pub pokes: u8,
    pub hover: Option<Hit>,
    pub pressed: Option<Hit>,
    pub focus: Option<Hit>,
}

impl State {
    pub fn new(screen: Screen, choices: Choices, pages: PanelPages, lang: Lang, first_run: bool) -> State {
        State {
            screen,
            choices,
            pages,
            lang,
            first_run,
            tried: false,
            open: screen == Screen::Features,
            intro: false,
            try_ok: false,
            pokes: 0,
            hover: None,
            pressed: None,
            focus: None,
        }
    }
}

/// A text colour from the window palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Text,
    Sec,
    /// A tag on a card: the accent pulled toward the text so it reads.
    Tag,
    /// On the accent fill of a primary button.
    OnAccent,
    /// On the island-coloured tip badges.
    OnIsland,
}

/// One line of text; `layout` has already wrapped it.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub rect: Rect,
    pub text: String,
    pub size: f32,
    pub bold: bool,
    pub ink: Ink,
    pub center: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Every hit in Tab order.
    pub hits: Vec<(Hit, Rect)>,
    pub texts: Vec<Text>,
    /// What a hit draws besides its text: the close cross, a shape picture,
    /// a mascot face, a feature's checkbox.
    pub icons: Vec<(Hit, Rect)>,
    /// The track behind the two `Lang` hits.
    pub seg: Rect,
    /// Steps 1-4: four dots, `true` for this screen's.
    pub dots: Vec<(Rect, bool)>,
    /// The floating question card.
    pub card: Rect,
    /// The desk notch at rest.
    pub notch: Rect,
    /// The up arrow on Welcome before the try.
    pub arrow: Option<Rect>,
    /// The summary chips on Done.
    pub chips: Vec<Rect>,
    /// The feature counter on Features, kept out of `texts`.
    pub count: Option<Text>,
    /// The try line on Open, kept out of `texts`.
    pub try_line: Option<Text>,
    /// The tip number badges on Done; their numbers are in `texts`.
    pub badges: Vec<Rect>,
}

/// The open mode the desk notch follows on this screen, or `None` when the
/// desk notch does not open on pointer/click input.
pub fn desk_mode(s: &State) -> Option<OpenMode> {
    match s.screen {
        Screen::Welcome if s.tried => Some(s.choices.open_mode),
        Screen::Open | Screen::Done => Some(s.choices.open_mode),
        _ => None,
    }
}

/// The pages the panel will show: the one list for tiles, counter and summary.
pub fn visible(s: &State) -> Vec<Page> {
    pages_for(&s.pages, &s.choices.ticked).visible()
}

/// Whether `hit` shows as chosen (a segment, tile, checkbox or radio).
pub fn selected(s: &State, hit: Hit) -> bool {
    match hit {
        Hit::Lang(l) => s.lang == l,
        Hit::Shape(st) => s.choices.style == st,
        Hit::Mascot(m) => s.choices.mascot == m,
        Hit::Feature(p) => s.choices.ticked.contains(&p),
        Hit::Open(o) => s.choices.open_mode == o,
        _ => false,
    }
}

fn line_h(size: f32) -> f32 {
    let k = if size >= 20.0 { 1.25 } else { 1.4 };
    (size * k).round()
}

const MASCOTS: [Option<Mascot>; 5] = [
    Some(Mascot::Cat),
    Some(Mascot::Falk),
    Some(Mascot::Octopus),
    Some(Mascot::Corgi),
    None,
];
const OPENS: [OpenMode; 3] = [OpenMode::Hover, OpenMode::HoverStay, OpenMode::Click];

fn style_key(style: Style) -> Key {
    match style {
        Style::Notch => Key::StyleNotch,
        Style::Pill => Key::StylePill,
    }
}

fn mascot_key(m: Option<Mascot>) -> Key {
    match m {
        Some(Mascot::Cat) => Key::MascotCat,
        Some(Mascot::Falk) => Key::MascotFalk,
        Some(Mascot::Octopus) => Key::MascotOctopus,
        Some(Mascot::Corgi) => Key::MascotCorgi,
        None => Key::SetupNoMascot,
    }
}

/// An open mode's name and its one-line description.
fn open_keys(o: OpenMode) -> (Key, Key) {
    match o {
        OpenMode::Hover => (Key::OpenModeHover, Key::SetupHoverDesc),
        OpenMode::HoverStay => (Key::OpenModeStay, Key::SetupStayDesc),
        OpenMode::Click => (Key::OpenModeClick, Key::SetupClickDesc),
    }
}

fn try_key(o: OpenMode) -> Key {
    match o {
        OpenMode::Hover => Key::SetupTryHover,
        OpenMode::HoverStay => Key::SetupTryStay,
        OpenMode::Click => Key::SetupTryClick,
    }
}

fn feature_key(p: Page) -> Key {
    match p {
        Page::Calendar => Key::PageCalendar,
        Page::Reminders => Key::PageReminders,
        Page::Notes => Key::PageNotes,
        Page::Pomodoro => Key::PagePomodoro,
        Page::Media => Key::PageMedia,
        Page::Clipboard => Key::PageClipboard,
        Page::Notifications => Key::PageNotifications,
        Page::Shelf => Key::PageShelf,
        Page::Record => Key::PageRecord,
        Page::Mixer => Key::PageMixer,
        Page::System => Key::PageSystem,
        Page::Devices => Key::PageDevices,
        Page::Cli => Key::PageCli,
        Page::Arrange => Key::PageArrange,
        Page::Shortcuts | Page::Search => unreachable!("not a setup feature"),
    }
}

fn step_of(screen: Screen) -> Option<Step> {
    match screen {
        Screen::Shape => Some(Step::Shape),
        Screen::Mascot => Some(Step::Mascot),
        Screen::Features => Some(Step::Features),
        Screen::Open => Some(Step::Open),
        Screen::Welcome | Screen::Done => None,
    }
}

struct Builder<'a> {
    measure: &'a dyn Fn(&str, f32, bool) -> f32,
    lang: Lang,
    l: Layout,
}

impl Builder<'_> {
    fn tr(&self, key: Key) -> &'static str {
        text(self.lang, key)
    }

    /// `s` split into lines no wider than `w` (a word wider than `w` gets a
    /// line of its own).
    fn wrap(&self, s: &str, size: f32, bold: bool, w: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut cur = String::new();
        for word in s.split_whitespace() {
            let next = if cur.is_empty() { word.to_owned() } else { format!("{cur} {word}") };
            if !cur.is_empty() && (self.measure)(&next, size, bold) > w {
                lines.push(std::mem::replace(&mut cur, word.to_owned()));
            } else {
                cur = next;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }

    fn line(&mut self, rect: Rect, s: &str, size: f32, bold: bool, ink: Ink, center: bool) {
        self.l.texts.push(Text {
            rect,
            text: s.to_owned(),
            size,
            bold,
            ink,
            center,
        });
    }

    /// `s` wrapped into `w` from `(x, y)`; returns the bottom.
    fn para(&mut self, x: f32, y: f32, w: f32, s: &str, size: f32, bold: bool, ink: Ink, center: bool) -> f32 {
        let h = line_h(size);
        let mut y = y;
        for line in self.wrap(s, size, bold, w) {
            self.line(Rect { x, y, w, h }, &line, size, bold, ink, center);
            y += h;
        }
        y
    }

    /// The height `s` takes wrapped into `w`.
    fn para_h(&self, s: &str, size: f32, bold: bool, w: f32) -> f32 {
        self.wrap(s, size, bold, w).len() as f32 * line_h(size)
    }

    fn hit(&mut self, hit: Hit, r: Rect) {
        self.l.hits.push((hit, r));
    }

    fn title_bar(&mut self) {
        let name = self.tr(Key::SetupTitle);
        let h = line_h(13.0);
        self.line(Rect { x: 16.0, y: (TITLE_H - h) / 2.0, w: 200.0, h }, name, 13.0, true, Ink::Text, false);
        let close = Rect { x: WIN_W - 8.0 - 40.0, y: 4.0, w: 40.0, h: 36.0 };
        let seg_w = ["ID", "EN"].iter().map(|t| (self.measure)(t, 13.0, true)).fold(0.0, f32::max) + 20.0;
        let seg = Rect { x: close.x - 8.0 - (2.0 * seg_w + 4.0), y: 4.0, w: 2.0 * seg_w + 4.0, h: 36.0 };
        self.l.seg = seg;
        for (i, (lang, label)) in [(Lang::Id, "ID"), (Lang::En, "EN")].into_iter().enumerate() {
            let r = Rect { x: seg.x + 2.0 + i as f32 * seg_w, y: 6.0, w: seg_w, h: 32.0 };
            let on = lang == self.lang;
            let th = line_h(13.0);
            self.line(Rect { y: r.y + (r.h - th) / 2.0, h: th, ..r }, label, 13.0, on, Ink::Text, true);
            self.hit(Hit::Lang(lang), r);
        }
        self.hit(Hit::Close, close);
        self.l.icons.push((Hit::Close, close));
    }

    /// Card head: 22 px bold title, step dots at the right on steps 1-4, and an
    /// optional 14 px secondary subtitle. Coordinates are card-relative.
    fn card_head(&mut self, step: Option<Step>, title: Key, sub: Option<Key>, gap: f32) -> f32 {
        let y = CARD_PAD_TOP;
        let title_w = if let Some(step) = step {
            let dots_w = 18.0 + 3.0 * 7.0 + 3.0 * 6.0;
            let mut dx = CARD_X + CARD_W - dots_w;
            let dy = y + (line_h(22.0) - 7.0) / 2.0;
            for n in 1..=4u8 {
                let on = n == step as u8;
                let w = if on { 18.0 } else { 7.0 };
                self.l.dots.push((Rect { x: dx, y: dy, w, h: 7.0 }, on));
                dx += w + 6.0;
            }
            CARD_W - dots_w - 10.0
        } else {
            CARD_W
        };
        let mut y = self.para(CARD_X, y, title_w, self.tr(title), 22.0, true, Ink::Text, false);
        if let Some(sub) = sub {
            y = self.para(CARD_X, y + 4.0, CARD_W, self.tr(sub), 14.0, false, Ink::Sec, false) + gap;
        } else {
            y += gap;
        }
        y
    }

    fn button(&mut self, hit: Hit, key: Key, x: f32, y: f32, w: f32, size: f32, bold: bool, ink: Ink) -> Rect {
        let r = Rect { x, y, w, h: BUTTON_H };
        let th = line_h(size);
        self.line(Rect { y: r.y + (r.h - th) / 2.0, h: th, ..r }, self.tr(key), size, bold, ink, true);
        self.hit(hit, r);
        r
    }

    /// Footer inside the card on steps 1-4: Back and SkipRest left, Next right,
    /// and the optional Features counter between SkipRest and Next.
    fn step_footer(&mut self, y: f32, count: Option<usize>) -> f32 {
        let back_w = ((self.measure)(self.tr(Key::SetupBack), 14.0, true) + 28.0).max(64.0);
        let back = self.button(Hit::Back, Key::SetupBack, CARD_X, y, back_w, 14.0, true, Ink::Text);

        let skip_w = (self.measure)(self.tr(Key::SetupSkipRest), 13.0, false) + 12.0;
        let skip = self.button(Hit::SkipRest, Key::SetupSkipRest, back.right() + 6.0, y, skip_w, 13.0, false, Ink::Sec);

        let next_w = ((self.measure)(self.tr(Key::SetupNext), 14.0, true) + 28.0).max(64.0);
        let next = self.button(
            Hit::Next,
            Key::SetupNext,
            CARD_X + CARD_W - next_w,
            y,
            next_w,
            14.0,
            true,
            Ink::OnAccent,
        );

        if let Some(n) = count {
            let cx = skip.right() + 6.0;
            let cw = (next.x - 6.0 - cx).max(0.0);
            let ch = line_h(14.0);
            self.l.count = Some(Text {
                rect: Rect { x: cx, y: y + (BUTTON_H - ch) / 2.0, w: cw, h: ch },
                text: i18n::setup_feat_short(self.lang, n),
                size: 14.0,
                bold: true,
                ink: Ink::Tag,
                center: true,
            });
        }
        y + BUTTON_H
    }

    fn welcome(&mut self, s: &State) -> f32 {
        if !s.tried {
            let y = self.card_head(None, Key::SetupHello, Some(Key::SetupHelloSub), 12.0);
            let w = (self.measure)(self.tr(Key::SetupPeek), 13.0, false) + 12.0;
            self.button(Hit::Peek, Key::SetupPeek, CARD_X, y, w, 13.0, false, Ink::Sec);
            return y + BUTTON_H;
        }
        let y = self.card_head(None, Key::SetupPanelTitle, Some(Key::SetupPanelSub), 12.0);
        let w = (CARD_W - 10.0) / 2.0;
        let pad = 12.0;
        let text_w = w - 2.0 * pad;
        let vale = Choices::vale();
        let vale_n = pages_for(&s.pages, &vale.ticked).visible().len();
        let vale_desc = i18n::setup_vale_short(
            self.lang,
            self.tr(style_key(vale.style)),
            self.tr(mascot_key(vale.mascot)),
            vale_n,
        );
        let own_desc = self.tr(Key::SetupOwnDesc);
        let vale_title = self.tr(Key::SetupValeTitle);
        let tag = self.tr(Key::SetupRecommended);
        let title_h = line_h(15.0);
        let tag_h = line_h(12.0);
        let title_w = (self.measure)(vale_title, 15.0, true);
        let tag_w = (self.measure)(tag, 12.0, true);
        let tag_inline = title_w + 8.0 + tag_w <= text_w;
        let vale_head_h = if tag_inline { title_h } else { title_h + 2.0 + tag_h };
        let vale_h = 12.0 + vale_head_h + 4.0 + self.para_h(&vale_desc, 13.0, false, text_w) + 12.0;
        let own_h = 12.0 + title_h + 4.0 + self.para_h(own_desc, 13.0, false, text_w) + 12.0;
        let h = vale_h.max(own_h);

        let vr = Rect { x: CARD_X, y, w, h };
        let vx = vr.x + pad;
        self.line(Rect { x: vx, y: y + 12.0, w: text_w, h: title_h }, vale_title, 15.0, true, Ink::Text, false);
        if tag_inline {
            let tx = vx + title_w + 8.0;
            self.line(Rect { x: tx, y: y + 12.0 + (title_h - tag_h) / 2.0, w: tag_w, h: tag_h }, tag, 12.0, true, Ink::Tag, false);
        } else {
            self.line(Rect { x: vx, y: y + 12.0 + title_h + 2.0, w: tag_w.min(text_w), h: tag_h }, tag, 12.0, true, Ink::Tag, false);
        }
        self.para(vx, y + 12.0 + vale_head_h + 4.0, text_w, &vale_desc, 13.0, false, Ink::Sec, false);
        self.hit(Hit::Vale, vr);

        let or = Rect { x: CARD_X + w + 10.0, y, w, h };
        let ox = or.x + pad;
        self.line(Rect { x: ox, y: y + 12.0, w: text_w, h: title_h }, self.tr(Key::SetupOwnTitle), 15.0, true, Ink::Text, false);
        self.para(ox, y + 12.0 + title_h + 4.0, text_w, own_desc, 13.0, false, Ink::Sec, false);
        self.hit(Hit::Own, or);

        y + h
    }

    fn shape(&mut self) -> f32 {
        let y = self.card_head(Some(Step::Shape), Key::SetupShapeTitle, Some(Key::SetupShapeSub), 12.0);
        let w = (CARD_W - 10.0) / 2.0;
        let pic_h = 56.0;
        let tiles = [(Style::Notch, Key::SetupNotchDesc), (Style::Pill, Key::SetupPillDesc)];
        let desc_h = tiles
            .iter()
            .map(|(_, d)| self.para_h(self.tr(*d), 13.0, false, w - 24.0))
            .fold(0.0, f32::max);
        let h = 12.0 + pic_h + 8.0 + line_h(15.0) + 2.0 + desc_h + 12.0;
        for (i, (style, desc)) in tiles.into_iter().enumerate() {
            let r = Rect { x: CARD_X + i as f32 * (w + 10.0), y, w, h };
            let inner = r.x + 12.0;
            self.l.icons.push((Hit::Shape(style), Rect { x: inner, y: y + 12.0, w: w - 24.0, h: pic_h }));
            let ny = y + 12.0 + pic_h + 8.0;
            let name = self.tr(style_key(style));
            self.line(Rect { x: inner, y: ny, w: w - 24.0, h: line_h(15.0) }, name, 15.0, true, Ink::Text, false);
            self.para(inner, ny + line_h(15.0) + 2.0, w - 24.0, self.tr(desc), 13.0, false, Ink::Sec, false);
            self.hit(Hit::Shape(style), r);
        }
        self.step_footer(y + h + 12.0, None)
    }

    fn mascot(&mut self) -> f32 {
        let y = self.card_head(Some(Step::Mascot), Key::SetupMascotTitle, Some(Key::SetupMascotSub), 12.0);
        let gap = 8.0;
        let w = (CARD_W - 4.0 * gap) / 5.0;
        let name_h = MASCOTS
            .iter()
            .map(|m| self.para_h(self.tr(mascot_key(*m)), 14.0, true, w - 12.0))
            .fold(0.0, f32::max);
        let h = 12.0 + 44.0 + 8.0 + name_h + 12.0;
        for (i, m) in MASCOTS.into_iter().enumerate() {
            let r = Rect { x: CARD_X + i as f32 * (w + gap), y, w, h };
            let face = Rect { x: r.x + (w - 44.0) / 2.0, y: y + 12.0, w: 44.0, h: 44.0 };
            self.l.icons.push((Hit::Mascot(m), face));
            self.para(r.x + 6.0, face.bottom() + 8.0, w - 12.0, self.tr(mascot_key(m)), 14.0, true, Ink::Text, true);
            self.hit(Hit::Mascot(m), r);
        }
        self.step_footer(y + h + 12.0, None)
    }

    fn features(&mut self, visible_count: usize) -> f32 {
        let y = self.card_head(Some(Step::Features), Key::SetupFeaturesTitle, Some(Key::SetupFeaturesSub), 10.0);
        let gap = 6.0;
        let col_w = (CARD_W - 3.0 * gap) / 4.0;
        let chip_h = 36.0;
        let th = line_h(12.0);
        for (j, page) in OFTEN.into_iter().chain(MORE).enumerate() {
            let r = Rect {
                x: CARD_X + (j % 4) as f32 * (col_w + gap),
                y: y + (j / 4) as f32 * (chip_h + gap),
                w: col_w,
                h: chip_h,
            };
            let check = Rect { x: r.right() - 8.0 - 16.0, y: r.y + (chip_h - 16.0) / 2.0, w: 16.0, h: 16.0 };
            self.l.icons.push((Hit::Feature(page), check));
            let tx = r.x + 8.0;
            let tw = check.x - 4.0 - tx;
            self.line(
                Rect { x: tx, y: r.y + (chip_h - th) / 2.0, w: tw, h: th },
                self.tr(feature_key(page)),
                12.0,
                false,
                Ink::Text,
                false,
            );
            self.hit(Hit::Feature(page), r);
        }
        let rows_count = (OFTEN.len() + MORE.len()).div_ceil(4) as f32;
        let grid_h = rows_count * chip_h + (rows_count - 1.0) * gap;
        self.step_footer(y + grid_h + 10.0, Some(visible_count))
    }

    fn open(&mut self, s: &State) -> f32 {
        let y = self.card_head(Some(Step::Open), Key::SetupOpenTitle, None, 12.0);
        let gap = 8.0;
        let w = (CARD_W - 2.0 * gap) / 3.0;
        let pad = 10.0;
        let text_w = w - 2.0 * pad;
        let desc_h = OPENS
            .iter()
            .map(|o| self.para_h(self.tr(open_keys(*o).1), 13.0, false, text_w))
            .fold(0.0, f32::max);
        let h = 12.0 + line_h(15.0) + 4.0 + desc_h + 12.0;
        for (i, o) in OPENS.into_iter().enumerate() {
            let (name, desc) = open_keys(o);
            let r = Rect { x: CARD_X + i as f32 * (w + gap), y, w, h };
            let tx = r.x + pad;
            self.line(Rect { x: tx, y: y + 12.0, w: text_w, h: line_h(15.0) }, self.tr(name), 15.0, true, Ink::Text, false);
            self.para(tx, y + 12.0 + line_h(15.0) + 4.0, text_w, self.tr(desc), 13.0, false, Ink::Sec, false);
            self.hit(Hit::Open(o), r);
        }
        let ty = y + h + 10.0;
        let th = line_h(14.0);
        let (rect, key, bold, ink) = if s.try_ok {
            (Rect { x: CARD_X + 22.0, y: ty, w: CARD_W - 22.0, h: th }, Key::SetupTryDone, true, Ink::Tag)
        } else {
            (Rect { x: CARD_X, y: ty, w: CARD_W, h: th }, try_key(s.choices.open_mode), false, Ink::Sec)
        };
        self.l.try_line = Some(Text {
            rect,
            text: self.tr(key).to_owned(),
            size: 14.0,
            bold,
            ink,
            center: false,
        });
        self.step_footer(ty + th + 12.0, None)
    }

    fn done(&mut self, s: &State, visible_count: usize) -> f32 {
        let mut y = self.card_head(None, Key::SetupDoneTitle, Some(Key::SetupDoneSub), 10.0);
        let c = &s.choices;
        let items: [(Key, String); 5] = [
            (Key::SetupSumShape, self.tr(style_key(c.style)).to_owned()),
            (Key::SetupSumMascot, self.tr(mascot_key(c.mascot)).to_owned()),
            (Key::SetupSumFeatures, i18n::setup_feat_count(self.lang, visible_count)),
            (Key::SetupSumOpen, self.tr(open_keys(c.open_mode).0).to_owned()),
            (Key::SetupSumLang, self.tr(Key::SetupLangName).to_owned()),
        ];
        let chip_h = 30.0;
        let chip_gap = 6.0;
        let pad_x = 8.0;
        let inner_gap = 5.0;
        let th = line_h(13.0);
        let mut cx = CARD_X;
        for (label_key, value) in &items {
            let label = self.tr(*label_key);
            let lw = (self.measure)(label, 13.0, false);
            let vw = (self.measure)(value, 13.0, true);
            let cw = pad_x + lw + inner_gap + vw + pad_x;
            if cx > CARD_X && cx + cw > CARD_X + CARD_W {
                cx = CARD_X;
                y += chip_h + chip_gap;
            }
            let chip = Rect { x: cx, y, w: cw, h: chip_h };
            self.l.chips.push(chip);
            let ty = y + (chip_h - th) / 2.0;
            self.line(Rect { x: cx + pad_x, y: ty, w: lw, h: th }, label, 13.0, false, Ink::Sec, false);
            self.line(Rect { x: cx + pad_x + lw + inner_gap, y: ty, w: vw, h: th }, value, 13.0, true, Ink::Text, false);
            cx += cw + chip_gap;
        }
        y += chip_h + 10.0;

        let badge_s = 22.0;
        let text_x = CARD_X + badge_s + 10.0;
        let text_w = CARD_X + CARD_W - text_x;
        let tip_list = tips(s);
        let lh = line_h(13.0);
        let nh = line_h(12.0);
        for (i, tip) in tip_list.iter().copied().enumerate() {
            let badge = Rect { x: CARD_X, y, w: badge_s, h: badge_s };
            self.l.badges.push(badge);
            self.line(Rect { y: y + (badge_s - nh) / 2.0, h: nh, ..badge }, &(i + 1).to_string(), 12.0, false, Ink::OnIsland, true);
            let lines = self.wrap(self.tr(tip), 13.0, false, text_w);
            let mut cur_y = if lines.len() == 1 { y + (badge_s - lh) / 2.0 } else { y };
            for line in lines {
                self.line(Rect { x: text_x, y: cur_y, w: text_w, h: lh }, &line, 13.0, false, Ink::Text, false);
                cur_y += lh;
            }
            y = cur_y.max(badge.bottom()) + if i + 1 < tip_list.len() { 6.0 } else { 10.0 };
        }

        let change_w = ((self.measure)(self.tr(Key::SetupChange), 14.0, true) + 32.0).max(64.0);
        self.button(Hit::Change, Key::SetupChange, CARD_X, y, change_w, 14.0, true, Ink::Text);
        let start_w = ((self.measure)(self.tr(Key::SetupStart), 14.0, true) + 32.0).max(64.0);
        self.button(Hit::Start, Key::SetupStart, CARD_X + CARD_W - start_w, y, start_w, 14.0, true, Ink::OnAccent);
        y + BUTTON_H
    }
}

/// Everything on `s.screen`: hits in Tab order, wrapped text and what the
/// painter draws around them. `measure(text, size, bold)` is a string's
/// width in dip at a font size and weight.
pub fn layout(s: &State, measure: &dyn Fn(&str, f32, bool) -> f32) -> Layout {
    let mut b = Builder {
        measure,
        lang: s.lang,
        l: Layout::default(),
    };
    b.title_bar();
    let vis = visible(s);
    let pill = if s.choices.style == Style::Pill { 1.0 } else { 0.0 };
    let open = if s.open { 1.0 } else { 0.0 };
    b.l.notch = notch_rect(pill, open, rows(vis.len()));
    if matches!(s.screen, Screen::Welcome | Screen::Mascot | Screen::Open | Screen::Done) {
        b.hit(Hit::Notch, b.l.notch);
    }
    if s.screen == Screen::Welcome && !s.tried {
        b.l.arrow = Some(arrow_rect());
    }

    let hits_from = b.l.hits.len();
    let texts_from = b.l.texts.len();
    let icons_from = b.l.icons.len();
    let dots_from = b.l.dots.len();
    let chips_from = b.l.chips.len();
    let badges_from = b.l.badges.len();

    let y_end = match s.screen {
        Screen::Welcome => b.welcome(s),
        Screen::Shape => b.shape(),
        Screen::Mascot => b.mascot(),
        Screen::Features => b.features(vis.len()),
        Screen::Open => b.open(s),
        Screen::Done => b.done(s, vis.len()),
    };

    let card = card_rect(y_end + CARD_PAD_BOTTOM);
    b.l.card = card;
    let dy = card.y;
    for (_, r) in &mut b.l.hits[hits_from..] {
        r.y += dy;
    }
    for t in &mut b.l.texts[texts_from..] {
        t.rect.y += dy;
    }
    for (_, r) in &mut b.l.icons[icons_from..] {
        r.y += dy;
    }
    for (r, _) in &mut b.l.dots[dots_from..] {
        r.y += dy;
    }
    for r in &mut b.l.chips[chips_from..] {
        r.y += dy;
    }
    for r in &mut b.l.badges[badges_from..] {
        r.y += dy;
    }
    if let Some(c) = &mut b.l.count {
        c.rect.y += dy;
    }
    if let Some(t) = &mut b.l.try_line {
        t.rect.y += dy;
    }

    let mut l = b.l;
    // Secondary text on a hovered or chosen tile's fill falls under 4.5:1:
    // it takes the text ink there. A ticked feature keeps the card's fill.
    let filled = |h: Hit| s.hover == Some(h) || (selected(s, h) && !matches!(h, Hit::Feature(_)));
    let lit: Vec<Rect> = l
        .hits
        .iter()
        .filter(|(h, _)| !matches!(h, Hit::SkipRest | Hit::Peek | Hit::Notch) && filled(*h))
        .map(|(_, r)| *r)
        .collect();
    for t in l.texts.iter_mut().filter(|t| t.ink == Ink::Sec) {
        if lit.iter().any(|r| r.contains(t.rect.x + 0.5, t.rect.y + 0.5)) {
            t.ink = Ink::Text;
        }
    }
    l
}

pub fn hit_at(l: &Layout, x: f32, y: f32) -> Option<Hit> {
    l.hits.iter().find(|(_, r)| r.contains(x, y)).map(|(h, _)| *h)
}

/// The hit a keyboard user lands on when a screen opens.
fn first_focus(screen: Screen, c: &Choices, tried: bool) -> Hit {
    match screen {
        Screen::Welcome if tried => Hit::Vale,
        Screen::Welcome => Hit::Peek,
        Screen::Shape => Hit::Shape(c.style),
        Screen::Mascot => Hit::Mascot(c.mascot),
        Screen::Features => Hit::Feature(OFTEN[0]),
        Screen::Open => Hit::Open(c.open_mode),
        Screen::Done => Hit::Start,
    }
}

fn open_intro(n: &mut State) {
    n.open = true;
    n.intro = true;
    n.tried = true;
    if n.focus == Some(Hit::Peek) {
        n.focus = Some(Hit::Vale);
    }
}

fn close_panel(n: &mut State) {
    n.open = false;
    n.intro = false;
    if n.screen == Screen::Open {
        n.try_ok = true;
    }
}

/// Updates hover and applies the desk notch's enter and leave rules when `to`
/// and the old hover differ on `Hit::Notch`.
pub fn hover(s: &State, to: Option<Hit>) -> State {
    let mut n = s.clone();
    n.hover = to;
    let was = s.hover == Some(Hit::Notch);
    let now = to == Some(Hit::Notch);
    if !was && now {
        if s.screen == Screen::Welcome && !s.tried {
            open_intro(&mut n);
        } else if matches!(desk_mode(s), Some(OpenMode::Hover | OpenMode::HoverStay)) {
            n.open = true;
        }
    } else if was && !now && s.open && (s.intro || desk_mode(s) == Some(OpenMode::Hover)) {
        close_panel(&mut n);
    }
    n
}

/// Releases a mouse press at `(x, y)`: matching `pressed` clicks that hit;
/// no pressed hit and no hit at `(x, y)`, below the title bar and outside the
/// card counts as a click outside the desk notch.
pub fn release(s: &State, l: &Layout, pressed: Option<Hit>, x: f32, y: f32) -> (State, Vec<Event>) {
    let mut n = State { pressed: None, ..s.clone() };
    let over = hit_at(l, x, y);
    if let Some(hit) = pressed {
        if Some(hit) == over {
            return click(&n, hit);
        }
        return (n, Vec::new());
    }
    if over.is_none()
        && y >= TITLE_H
        && !l.card.contains(x, y)
        && n.open
        && (n.intro || matches!(desk_mode(&n), Some(OpenMode::HoverStay | OpenMode::Click)))
    {
        close_panel(&mut n);
    }
    (n, Vec::new())
}

/// What clicking `hit` does: the next state and the events for the island.
pub fn click(s: &State, hit: Hit) -> (State, Vec<Event>) {
    let mut n = s.clone();
    let mut events = Vec::new();
    let apply = |n: &mut State, events: &mut Vec<Event>| events.push(Event::Apply(n.choices.clone()));
    match hit {
        Hit::Lang(l) => {
            if l != s.lang {
                n.lang = l;
                events.push(Event::Lang(l));
            }
        }
        Hit::Close => events.push(Event::Close),
        Hit::Start => events.push(Event::Finish),
        Hit::Notch => {
            if s.screen == Screen::Welcome && !s.tried {
                open_intro(&mut n);
            } else if s.screen == Screen::Mascot {
                if s.choices.mascot.is_some() {
                    n.pokes = n.pokes.wrapping_add(1);
                }
            } else if desk_mode(s) == Some(OpenMode::Click) && !s.open {
                n.open = true;
            }
        }
        Hit::Peek => {
            if s.screen == Screen::Welcome && !s.tried {
                open_intro(&mut n);
            }
        }
        Hit::Vale => {
            n.choices = Choices::vale();
            n.screen = Screen::Done;
            apply(&mut n, &mut events);
        }
        Hit::Own | Hit::Change => n.screen = Screen::Shape,
        Hit::Shape(st) => {
            n.choices.style = st;
            apply(&mut n, &mut events);
        }
        Hit::Mascot(m) => {
            n.choices.mascot = m;
            apply(&mut n, &mut events);
        }
        Hit::Feature(p) => {
            n.choices.toggle(p);
            apply(&mut n, &mut events);
        }
        Hit::Open(o) => {
            n.choices.open_mode = o;
            n.open = false;
            n.intro = false;
            n.try_ok = false;
            apply(&mut n, &mut events);
        }
        Hit::SkipRest => {
            if let Some(step) = step_of(s.screen) {
                n.choices = s.choices.vale_from(step);
                n.screen = Screen::Done;
                apply(&mut n, &mut events);
            }
        }
        Hit::Back => {
            n.screen = match s.screen {
                Screen::Shape => Screen::Welcome,
                Screen::Mascot => Screen::Shape,
                Screen::Features => Screen::Mascot,
                Screen::Open => Screen::Features,
                other => other,
            }
        }
        Hit::Next => {
            n.screen = match s.screen {
                Screen::Shape => Screen::Mascot,
                Screen::Mascot => Screen::Features,
                Screen::Features => Screen::Open,
                Screen::Open => Screen::Done,
                other => other,
            }
        }
    }
    if n.screen != s.screen {
        n.open = n.screen == Screen::Features;
        n.intro = false;
        n.try_ok = false;
        n.hover = None;
        n.pressed = None;
        n.focus = s.focus.map(|_| first_focus(n.screen, &n.choices, n.tried));
    }
    (n, events)
}

/// The radio group a hit belongs to, for the arrow keys.
fn group(hit: Hit) -> Option<u8> {
    match hit {
        Hit::Lang(_) => Some(0),
        Hit::Shape(_) => Some(1),
        Hit::Mascot(_) => Some(2),
        Hit::Open(_) => Some(3),
        _ => None,
    }
}

/// A key press: Tab and Shift+Tab move the focus through `l.hits` and wrap,
/// Enter and Space activate it (on the desk notch, toggling the panel or
/// poking the mascot), the arrows pick the next or previous choice in the
/// focused radio group, Esc closes.
/// `repeat`: an auto-repeat of a held key; Enter and Space then do nothing.
pub fn key(s: &State, l: &Layout, vk: u16, shift: bool, repeat: bool) -> (State, Vec<Event>) {
    let at = s.focus.and_then(|f| l.hits.iter().position(|(h, _)| *h == f));
    match vk {
        v if v == VK_TAB.0 && !l.hits.is_empty() => {
            let len = l.hits.len();
            let i = match (at, shift) {
                (None, false) => 0,
                (None, true) => len - 1,
                (Some(i), false) => (i + 1) % len,
                (Some(i), true) => (i + len - 1) % len,
            };
            let mut n = s.clone();
            n.focus = Some(l.hits[i].0);
            (n, Vec::new())
        }
        v if v == VK_RETURN.0 || v == VK_SPACE.0 => match s.focus {
            Some(Hit::Notch) if at.is_some() && !repeat => {
                let mut n = s.clone();
                if s.screen == Screen::Welcome && !s.tried {
                    open_intro(&mut n);
                } else if s.screen == Screen::Mascot {
                    if s.choices.mascot.is_some() {
                        n.pokes = n.pokes.wrapping_add(1);
                    }
                } else if desk_mode(s).is_some() {
                    if n.open {
                        close_panel(&mut n);
                    } else {
                        n.open = true;
                    }
                }
                (n, Vec::new())
            }
            Some(f) if at.is_some() && !repeat => click(s, f),
            _ => (s.clone(), Vec::new()),
        },
        v if v == VK_ESCAPE.0 => click(s, Hit::Close),
        v if [VK_LEFT.0, VK_UP.0, VK_RIGHT.0, VK_DOWN.0].contains(&v) => {
            let Some(g) = s.focus.and_then(group) else {
                return (s.clone(), Vec::new());
            };
            let members: Vec<Hit> = l.hits.iter().map(|(h, _)| *h).filter(|h| group(*h) == Some(g)).collect();
            let Some(i) = members.iter().position(|h| Some(*h) == s.focus) else {
                return (s.clone(), Vec::new());
            };
            let len = members.len();
            let back = v == VK_LEFT.0 || v == VK_UP.0;
            let to = members[if back { (i + len - 1) % len } else { (i + 1) % len }];
            let (mut n, events) = click(s, to);
            n.focus = Some(to);
            (n, events)
        }
        _ => (s.clone(), Vec::new()),
    }
}

/// The tips on Done: how to open the panel (by the open mode), the tray,
/// running the setup again, and on a first run the notification prompt.
pub fn tips(s: &State) -> Vec<Key> {
    let open = if s.choices.open_mode == OpenMode::Click {
        Key::SetupTipClick
    } else {
        Key::SetupTipHover
    };
    let mut out = vec![open, Key::SetupTipTray, Key::SetupTipAgain];
    if s.first_run {
        out.push(Key::SetupTipAccess);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{OpenMode, Style};
    use crate::i18n::{Key, Lang};
    use crate::model::Page;
    use crate::setup::Event;
    use crate::setup::choices::{Choices, Step};
    use crate::theme::Mascot;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB};

    /// About DM Sans: bold is 6% wider.
    fn measure(t: &str, size: f32, bold: bool) -> f32 {
        t.chars().count() as f32 * size * 0.55 * if bold { 1.06 } else { 1.0 }
    }

    fn state(screen: Screen) -> State {
        State::new(screen, Choices::vale(), PanelPages::fresh(), Lang::Id, true)
    }

    fn lay(s: &State) -> Layout {
        layout(s, &measure)
    }

    fn hits(s: &State) -> Vec<Hit> {
        lay(s).hits.iter().map(|(h, _)| *h).collect()
    }

    fn rect(l: &Layout, hit: Hit) -> Rect {
        l.hits.iter().find(|(h, _)| *h == hit).expect("hit laid out").1
    }

    const SCREENS: [Screen; 6] = [
        Screen::Welcome,
        Screen::Shape,
        Screen::Mascot,
        Screen::Features,
        Screen::Open,
        Screen::Done,
    ];

    fn tried(screen: Screen) -> State {
        State { tried: true, ..state(screen) }
    }

    fn in_card(l: &Layout, r: Rect) -> bool {
        r.x >= l.card.x && r.y >= l.card.y && r.right() <= l.card.right() && r.bottom() <= l.card.bottom()
    }

    /// A point on the desk: below the title bar, outside the card and the notch.
    fn desk_point(l: &Layout) -> (f32, f32) {
        (8.0, l.card.y - 8.0)
    }

    #[test]
    fn welcome_asks_to_try_the_notch_first() {
        let s = state(Screen::Welcome);
        let l = lay(&s);
        assert_eq!(hits(&s), vec![Hit::Lang(Lang::Id), Hit::Lang(Lang::En), Hit::Close, Hit::Notch, Hit::Peek]);
        assert!(l.arrow.is_some());
        assert_eq!(rect(&l, Hit::Notch), l.notch);
    }

    #[test]
    fn pointing_at_the_notch_opens_it_and_moves_the_card_on() {
        let s = hover(&state(Screen::Welcome), Some(Hit::Notch));
        assert!(s.open && s.intro && s.tried);
        assert!(hits(&s).contains(&Hit::Vale) && lay(&s).arrow.is_none());
        let s = hover(&s, None);
        assert!(!s.open && s.tried);
    }

    #[test]
    fn the_keyboard_opens_the_notch_too() {
        let (s, events) = click(&state(Screen::Welcome), Hit::Peek);
        assert!(s.open && s.tried && events.is_empty());
        let f = State { focus: Some(Hit::Notch), ..state(Screen::Welcome) };
        let (s, _) = key(&f, &lay(&f), VK_RETURN.0, false, false);
        assert!(s.open && s.tried);
    }

    #[test]
    fn opening_the_intro_moves_focus_off_peek() {
        let s = State { focus: Some(Hit::Peek), ..state(Screen::Welcome) };
        let hovered = hover(&s, Some(Hit::Notch));
        assert_eq!(hovered.focus, Some(Hit::Vale));
        let (done, events) = key(&hovered, &lay(&hovered), VK_RETURN.0, false, false);
        assert_eq!(done.screen, Screen::Done);
        assert_eq!(events, vec![Event::Apply(Choices::vale())]);
        assert_eq!(click(&s, Hit::Notch).0.focus, Some(Hit::Vale));
    }

    #[test]
    fn coming_back_to_welcome_skips_the_try() {
        let s = click(&tried(Screen::Welcome), Hit::Own).0;
        let back = click(&s, Hit::Back).0;
        assert_eq!(back.screen, Screen::Welcome);
        assert!(back.tried && hits(&back).contains(&Hit::Vale));
        let en = click(&back, Hit::Lang(Lang::En)).0;
        assert!(en.tried);
        let before = click(&state(Screen::Welcome), Hit::Lang(Lang::En)).0;
        assert!(!before.tried && hits(&before).contains(&Hit::Peek));
    }

    #[test]
    fn welcome_offers_vale_first_then_own() {
        let s = tried(Screen::Welcome);
        assert_eq!(
            hits(&s),
            vec![Hit::Lang(Lang::Id), Hit::Lang(Lang::En), Hit::Close, Hit::Notch, Hit::Vale, Hit::Own]
        );
        let l = lay(&s);
        assert!(rect(&l, Hit::Vale).right() <= rect(&l, Hit::Own).x);
    }

    #[test]
    fn vale_goes_to_done_and_applies() {
        let mut s = state(Screen::Welcome);
        s.choices.style = Style::Pill;
        let (next, events) = click(&s, Hit::Vale);
        assert_eq!(next.screen, Screen::Done);
        assert_eq!(next.choices, Choices::vale());
        assert_eq!(events, vec![Event::Apply(Choices::vale())]);
    }

    #[test]
    fn own_walks_the_four_steps() {
        let s = state(Screen::Welcome);
        let (mut s, events) = click(&s, Hit::Own);
        assert_eq!(s.screen, Screen::Shape);
        assert!(events.is_empty());
        let mut seen = vec![s.screen];
        for _ in 0..4 {
            s = click(&s, Hit::Next).0;
            seen.push(s.screen);
        }
        assert_eq!(
            seen,
            [Screen::Shape, Screen::Mascot, Screen::Features, Screen::Open, Screen::Done]
        );
        let (back, events) = click(&state(Screen::Shape), Hit::Back);
        assert_eq!(back.screen, Screen::Welcome);
        assert!(events.is_empty());
        assert_eq!(click(&state(Screen::Open), Hit::Back).0.screen, Screen::Features);
    }

    #[test]
    fn skip_rest_keeps_earlier_choices() {
        let s = click(&state(Screen::Welcome), Hit::Own).0;
        let (s, events) = click(&s, Hit::Shape(Style::Pill));
        assert_eq!(s.choices.style, Style::Pill);
        assert_eq!(events, vec![Event::Apply(s.choices.clone())]);
        let mut s = click(&click(&s, Hit::Next).0, Hit::Next).0;
        assert_eq!(s.screen, Screen::Features);
        s.choices.toggle(Page::Mixer);
        let want = s.choices.vale_from(Step::Features);
        let (done, events) = click(&s, Hit::SkipRest);
        assert_eq!(done.screen, Screen::Done);
        assert_eq!(done.choices, want);
        assert_eq!(done.choices.style, Style::Pill);
        assert_eq!(events, vec![Event::Apply(want)]);
    }

    #[test]
    fn the_desk_notch_follows_the_open_mode() {
        for mode in [OpenMode::Hover, OpenMode::HoverStay, OpenMode::Click] {
            let mut s = state(Screen::Done);
            s.choices.open_mode = mode;
            let l = lay(&s);
            let (dx, dy) = desk_point(&l);
            let entered = hover(&s, Some(Hit::Notch));
            assert_eq!(entered.open, mode != OpenMode::Click, "{mode:?}");
            let left = hover(&entered, None);
            assert_eq!(left.open, mode == OpenMode::HoverStay, "{mode:?}");
            let clicked = click(&entered, Hit::Notch).0;
            assert!(clicked.open, "{mode:?}");
            let outside = release(&clicked, &lay(&clicked), None, dx, dy).0;
            assert_eq!(outside.open, mode == OpenMode::Hover && clicked.open, "{mode:?}");
        }
    }

    #[test]
    fn the_card_is_not_outside() {
        let mut s = state(Screen::Done);
        s.choices.open_mode = OpenMode::HoverStay;
        let s = hover(&s, Some(Hit::Notch));
        let l = lay(&s);
        let inside_card = (l.card.x + 4.0, l.card.y + 4.0);
        assert!(hit_at(&l, inside_card.0, inside_card.1).is_none());
        assert!(release(&s, &l, None, inside_card.0, inside_card.1).0.open);
    }

    #[test]
    fn step_four_confirms_a_try_in_each_mode() {
        let at = |mode| {
            let mut s = state(Screen::Open);
            s.choices.open_mode = mode;
            s
        };
        let s = hover(&hover(&at(OpenMode::Hover), Some(Hit::Notch)), None);
        assert!(s.try_ok);
        let s = hover(&at(OpenMode::HoverStay), Some(Hit::Notch));
        let (dx, dy) = desk_point(&lay(&s));
        assert!(release(&s, &lay(&s), None, dx, dy).0.try_ok);
        let s = click(&at(OpenMode::Click), Hit::Notch).0;
        assert!(s.open && release(&s, &lay(&s), None, dx, dy).0.try_ok);
        let k = State { focus: Some(Hit::Notch), ..at(OpenMode::Hover) };
        let once = key(&k, &lay(&k), VK_RETURN.0, false, false).0;
        assert!(once.open && !once.try_ok);
        let twice = key(&once, &lay(&once), VK_RETURN.0, false, false).0;
        assert!(!twice.open && twice.try_ok);
        let (picked, _) = click(&twice, Hit::Open(OpenMode::Click));
        assert!(!picked.try_ok && !picked.open);
        assert_eq!(click(&at(OpenMode::Hover), Hit::Next).0.screen, Screen::Done);
    }

    #[test]
    fn leaving_the_window_counts_as_leaving_the_notch() {
        let s = hover(&state(Screen::Open), Some(Hit::Notch));
        let gone = hover(&s, None);
        assert!(!gone.open && gone.try_ok);
    }

    #[test]
    fn the_try_line_names_the_mode_then_confirms() {
        let s = state(Screen::Open);
        assert_eq!(lay(&s).try_line.unwrap().text, text(Lang::Id, Key::SetupTryHover));
        let ok = State { try_ok: true, ..s };
        let line = lay(&ok).try_line.unwrap();
        assert_eq!((line.text.as_str(), line.ink), (text(Lang::Id, Key::SetupTryDone), Ink::Tag));
    }

    #[test]
    fn features_keep_the_panel_open_and_ignore_the_pointer() {
        let s = click(&state(Screen::Mascot), Hit::Next).0;
        assert!(s.open);
        assert!(!hits(&s).contains(&Hit::Notch));
        assert!(!click(&s, Hit::Next).0.open);
        assert!(!hits(&state(Screen::Shape)).contains(&Hit::Notch));
    }

    #[test]
    fn clicking_the_notch_on_the_mascot_step_says_hi() {
        let s = state(Screen::Mascot);
        assert_eq!(click(&s, Hit::Notch).0.pokes, 1);
        let none = click(&s, Hit::Mascot(None)).0;
        assert_eq!(click(&none, Hit::Notch).0.pokes, 0);
    }

    #[test]
    fn tiles_counter_and_summary_count_the_same_pages() {
        // Pintasan hidden in the saved pages, every feature ticked: 15 pages.
        let mut saved = PanelPages::fresh().to_saved();
        saved.iter_mut().find(|e| e.page == crate::pages::page_name(Page::Shortcuts)).unwrap().on = false;
        let pages = PanelPages::from_saved(&saved);
        let all: Vec<Page> = super::super::choices::pickable().collect();
        let s = State {
            pages,
            choices: Choices { ticked: all, ..Choices::vale() },
            ..state(Screen::Features)
        };
        let n = visible(&s).len();
        assert_eq!(lay(&s).count.unwrap().text, i18n::setup_feat_short(Lang::Id, n));
        assert_eq!(lay(&s).notch, crate::setup::desk::notch_rect(0.0, 1.0, crate::setup::desk::rows(n)));
        let done = State { screen: Screen::Done, ..s };
        let want = i18n::setup_feat_count(Lang::Id, n);
        assert!(lay(&done).texts.iter().any(|t| t.text == want));
    }

    #[test]
    fn the_vale_option_names_vales_own_defaults() {
        let mut s = tried(Screen::Welcome);
        s.choices = Choices { style: Style::Pill, mascot: None, ..Choices::vale() };
        let vale = Choices::vale();
        let n = visible(&State { choices: vale.clone(), ..s.clone() }).len();
        let want = i18n::setup_vale_short(Lang::Id, text(Lang::Id, Key::StyleNotch), text(Lang::Id, Key::MascotCat), n);
        let l = lay(&s);
        let r = rect(&l, Hit::Vale);
        let desc = l
            .texts
            .iter()
            .filter(|t| !t.bold && r.contains(t.rect.x + 0.5, t.rect.y + 0.5))
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(desc, want, "{:?}", l.texts);
    }

    /// Both languages, a first run (four tips), 15 pages, the pill, Vale's and
    /// the longest mascot/open-mode names, a narrow and a wide font: every
    /// card sits 14 dip above the bottom, holds all its hits and texts, and
    /// stays clear of the panel open above it (except when the synthetic wide
    /// test font wraps Done En summary chips onto a third row; real DM Sans
    /// and JetBrains Mono stay at two rows in `window.rs`).
    #[test]
    fn every_card_clears_an_open_panel() {
        let wide = |t: &str, size: f32, bold: bool| measure(t, size, bold) / 0.55 * 0.7;
        let fonts: [(&dyn Fn(&str, f32, bool) -> f32, bool); 2] = [(&measure, false), (&wide, true)];
        let all: Vec<Page> = super::super::choices::pickable().collect();
        let mascots = [Some(Mascot::Cat), Some(Mascot::Falk), None];
        let modes = [OpenMode::Hover, OpenMode::HoverStay];
        for screen in SCREENS {
            for lang in [Lang::Id, Lang::En] {
                for mascot in mascots {
                    for open_mode in modes {
                        for (m, is_wide) in fonts {
                            let mut s = State { lang, tried: true, ..state(screen) };
                            s.choices = Choices { style: Style::Pill, mascot, ticked: all.clone(), open_mode };
                            let l = layout(&s, m);
                            let what = format!("{screen:?} {lang:?} {mascot:?} {open_mode:?}");
                            assert_eq!(l.card.bottom(), WIN_H - 14.0, "{what}");
                            let mut ys: Vec<i32> = l.chips.iter().map(|c| c.y.round() as i32).collect();
                            ys.sort_unstable();
                            ys.dedup();
                            if !(is_wide && ys.len() > 2) {
                                let open = crate::setup::desk::notch_rect(
                                    1.0,
                                    1.0,
                                    crate::setup::desk::rows(visible(&s).len()),
                                );
                                assert!(
                                    l.card.y >= open.bottom() + 8.0,
                                    "{what}: card {} panel {}",
                                    l.card.y,
                                    open.bottom()
                                );
                            }
                            for (hit, r) in l.hits.iter().filter(|(h, _)| !matches!(h, Hit::Lang(_) | Hit::Close | Hit::Notch)) {
                                assert!(in_card(&l, *r), "{what} {hit:?} {r:?}");
                            }
                            for t in l.texts.iter().filter(|t| t.rect.y >= TITLE_H) {
                                assert!(in_card(&l, t.rect), "{what} {:?} {:?}", t.text, t.rect);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn no_two_hits_overlap() {
        for screen in SCREENS {
            for lang in [Lang::Id, Lang::En] {
                for s in [State { lang, ..state(screen) }, State { lang, ..tried(screen) }] {
                    let l = lay(&s);
                    for (i, (a, ra)) in l.hits.iter().enumerate() {
                        for (b, rb) in &l.hits[i + 1..] {
                            let apart = ra.right() <= rb.x || rb.right() <= ra.x || ra.bottom() <= rb.y || rb.bottom() <= ra.y;
                            assert!(apart, "{screen:?} {lang:?} {a:?} overlaps {b:?}");
                        }
                    }
                    if let Some(c) = &l.count {
                        let next = rect(&l, Hit::Next);
                        let skip = rect(&l, Hit::SkipRest);
                        assert!(c.rect.x >= skip.right() && c.rect.right() <= next.x, "{lang:?} counter {:?}", c.rect);
                    }
                }
            }
        }
    }

    #[test]
    fn the_recommended_tag_clears_its_bold_title() {
        for lang in [Lang::Id, Lang::En] {
            let l = lay(&State { lang, ..tried(Screen::Welcome) });
            let find = |key: Key| l.texts.iter().find(|t| t.text == text(lang, key)).expect("drawn");
            let (title, tag) = (find(Key::SetupValeTitle), find(Key::SetupRecommended));
            assert!(title.bold);
            let title_end = title.rect.x + measure(&title.text, title.size, true);
            assert!(tag.rect.x >= title_end + 8.0 - 0.01, "{lang:?} {} vs {title_end}", tag.rect.x);
            assert!(tag.rect.x + measure(&tag.text, tag.size, tag.bold) <= rect(&l, Hit::Vale).right());
        }
    }

    fn ink_of(l: &Layout, s: &str) -> Ink {
        l.texts.iter().find(|t| t.text == s).expect("drawn").ink
    }

    fn desc_inks(l: &Layout, hit: Hit) -> (String, Vec<Ink>) {
        let r = rect(l, hit);
        let lines: Vec<&Text> = l
            .texts
            .iter()
            .filter(|t| !t.bold && r.contains(t.rect.x + 0.5, t.rect.y + 0.5))
            .collect();
        let joined = lines.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ");
        let inks = lines.iter().map(|t| t.ink).collect();
        (joined, inks)
    }

    #[test]
    fn the_language_labels_and_the_tag_use_their_inks() {
        let l = lay(&tried(Screen::Welcome));
        assert_eq!(ink_of(&l, "ID"), Ink::Text);
        assert_eq!(ink_of(&l, "EN"), Ink::Text);
        assert_eq!(ink_of(&l, text(Lang::Id, Key::SetupRecommended)), Ink::Tag);
    }

    #[test]
    fn a_hovered_or_chosen_tile_draws_its_description_in_text_ink() {
        let s = state(Screen::Shape);
        let l = lay(&s);
        let (nt, ni) = desc_inks(&l, Hit::Shape(Style::Notch));
        assert_eq!(nt, text(Lang::Id, Key::SetupNotchDesc));
        assert!(!ni.is_empty() && ni.iter().all(|i| *i == Ink::Text));
        let (pt, pi) = desc_inks(&l, Hit::Shape(Style::Pill));
        assert_eq!(pt, text(Lang::Id, Key::SetupPillDesc));
        assert!(!pi.is_empty() && pi.iter().all(|i| *i == Ink::Sec));
        let l = lay(&State { hover: Some(Hit::Shape(Style::Pill)), ..s });
        let (_, pi) = desc_inks(&l, Hit::Shape(Style::Pill));
        assert!(pi.iter().all(|i| *i == Ink::Text));

        let s = state(Screen::Open);
        let l = lay(&s);
        let (ht, hi) = desc_inks(&l, Hit::Open(OpenMode::Hover));
        assert_eq!(ht, text(Lang::Id, Key::SetupHoverDesc));
        assert!(!hi.is_empty() && hi.iter().all(|i| *i == Ink::Text));
        let (ct, ci) = desc_inks(&l, Hit::Open(OpenMode::Click));
        assert_eq!(ct, text(Lang::Id, Key::SetupClickDesc));
        assert!(!ci.is_empty() && ci.iter().all(|i| *i == Ink::Sec));
        let l = lay(&State { hover: Some(Hit::Open(OpenMode::Click)), ..s });
        let (_, ci) = desc_inks(&l, Hit::Open(OpenMode::Click));
        assert!(ci.iter().all(|i| *i == Ink::Text));
    }

    #[test]
    fn the_active_language_is_not_sent_again() {
        let s = state(Screen::Welcome);
        let (same, events) = click(&s, Hit::Lang(Lang::Id));
        assert_eq!(same, s);
        assert!(events.is_empty());
        let (en, events) = click(&s, Hit::Lang(Lang::En));
        assert_eq!(en.lang, Lang::En);
        assert_eq!(events, vec![Event::Lang(Lang::En)]);
    }

    #[test]
    fn features_fit_without_scrolling() {
        for lang in [Lang::Id, Lang::En] {
            let s = State { lang, ..state(Screen::Features) };
            let l = lay(&s);
            let feats: Vec<(Hit, Rect)> = l
                .hits
                .iter()
                .copied()
                .filter(|(h, _)| matches!(h, Hit::Feature(_)))
                .collect();
            assert_eq!(feats.len(), 14, "{lang:?}");
            assert!(!feats.iter().any(|(h, _)| *h == Hit::Feature(Page::Shortcuts)));
            for (hit, r) in feats {
                assert!(in_card(&l, r), "{lang:?} {hit:?} {r:?}");
            }
        }
    }

    #[test]
    fn tab_follows_the_screen_and_esc_closes() {
        let s = state(Screen::Welcome);
        let l = lay(&s);
        assert_eq!(hits(&s), vec![Hit::Lang(Lang::Id), Hit::Lang(Lang::En), Hit::Close, Hit::Notch, Hit::Peek]);
        let first = l.hits[0].0;
        let last = l.hits[l.hits.len() - 1].0;
        let (s1, events) = key(&s, &l, VK_TAB.0, false, false);
        assert_eq!(s1.focus, Some(first));
        assert!(events.is_empty());
        let (s2, _) = key(&s1, &l, VK_TAB.0, true, false);
        assert_eq!(s2.focus, Some(last));
        let (s3, _) = key(&s2, &l, VK_TAB.0, false, false);
        assert_eq!(s3.focus, Some(first));
        let own = State { focus: Some(Hit::Own), ..tried(Screen::Welcome) };
        assert_eq!(key(&own, &lay(&own), VK_RETURN.0, false, false).0.screen, Screen::Shape);
        let (_, events) = key(&s, &l, VK_ESCAPE.0, false, false);
        assert_eq!(events, vec![Event::Close]);
    }

    /// Holding Space or Enter: only the first press acts, the auto-repeats
    /// toggle nothing and post no Apply.
    #[test]
    fn a_held_key_acts_once() {
        let s = State {
            focus: Some(Hit::Feature(OFTEN[0])),
            ..state(Screen::Features)
        };
        let l = lay(&s);
        for vk in [VK_SPACE.0, VK_RETURN.0] {
            let (once, events) = key(&s, &l, vk, false, false);
            assert_ne!(once.choices, s.choices);
            assert_eq!(events, vec![Event::Apply(once.choices.clone())]);
            let (held, events) = key(&once, &l, vk, false, true);
            assert_eq!(held, once);
            assert!(events.is_empty());
        }
        // Tab and the arrows still repeat.
        let (moved, _) = key(&s, &l, VK_TAB.0, false, true);
        assert_ne!(moved.focus, s.focus);
    }

    /// A run again by a user who hid Pintasan, ticks unchanged: Pintasan
    /// stays hidden, so it is not counted. A changed tick shows it again.
    #[test]
    fn the_summary_counts_the_pages_the_panel_will_show() {
        let mut saved = PanelPages::fresh().to_saved();
        let pin = saved
            .iter_mut()
            .find(|e| e.page == crate::pages::page_name(Page::Shortcuts))
            .expect("Pintasan listed");
        pin.on = false;
        let pages = PanelPages::from_saved(&saved);
        let ticked: Vec<Page> = super::super::choices::pickable().filter(|p| pages.is_on(*p)).collect();
        let s = State {
            pages,
            choices: Choices { ticked: ticked.clone(), ..Choices::vale() },
            ..state(Screen::Done)
        };
        let shows = |s: &State, n: usize| {
            let want = i18n::setup_feat_count(Lang::Id, n);
            lay(s).texts.iter().any(|t| t.text == want)
        };
        assert!(shows(&s, ticked.len()), "{:?}", lay(&s).texts);
        let mut fewer = s.clone();
        fewer.choices.ticked.pop();
        assert!(shows(&fewer, ticked.len()), "{:?}", lay(&fewer).texts);
    }

    #[test]
    fn arrows_move_within_the_mascot_group() {
        let s = State {
            focus: Some(Hit::Mascot(Some(Mascot::Cat))),
            ..state(Screen::Mascot)
        };
        let l = lay(&s);
        let (next, events) = key(&s, &l, VK_RIGHT.0, false, false);
        assert_eq!(next.focus, Some(Hit::Mascot(Some(Mascot::Falk))));
        assert_eq!(next.choices.mascot, Some(Mascot::Falk));
        assert_eq!(events, vec![Event::Apply(next.choices.clone())]);
    }

    #[test]
    fn tips_follow_open_mode_and_first_run() {
        let mut s = state(Screen::Done);
        assert_eq!(
            tips(&s),
            vec![Key::SetupTipHover, Key::SetupTipTray, Key::SetupTipAgain, Key::SetupTipAccess]
        );
        s.choices.open_mode = OpenMode::Click;
        assert_eq!(tips(&s)[0], Key::SetupTipClick);
        s.first_run = false;
        assert!(!tips(&s).contains(&Key::SetupTipAccess));
    }
}
