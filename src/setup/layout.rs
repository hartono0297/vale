//! The setup window's pure part: screens, geometry, hits, clicks and keys.
//! No window and no drawing; `window.rs` paints what `layout` returns.
//! Sizes are in dip and follow the mockup `docs/design/setup-awal.html`.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};

use super::Event;
use super::choices::{Choices, MORE, OFTEN, Step, pages_for};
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
pub const FOOT_H: f32 = 76.0;
/// The footer's top: step dots left, buttons right.
pub const FOOT_Y: f32 = WIN_H - FOOT_H;
const PAD: f32 = 28.0;
const CONTENT_W: f32 = WIN_W - 2.0 * PAD;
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
    /// a mascot face, a feature's checkbox, an open mode's radio.
    pub icons: Vec<(Hit, Rect)>,
    /// The track behind the two `Lang` hits.
    pub seg: Rect,
    /// Steps 1-4: four dots, `true` for this screen's.
    pub dots: Vec<(Rect, bool)>,
    /// The summary's background on Done.
    pub panel: Option<Rect>,
    /// The tip number badges on Done; their numbers are in `texts`.
    pub badges: Vec<Rect>,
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

/// A feature's name and its short description.
fn feature_keys(p: Page) -> (Key, Key) {
    match p {
        Page::Calendar => (Key::PageCalendar, Key::SetupFeatCalendar),
        Page::Reminders => (Key::PageReminders, Key::SetupFeatReminders),
        Page::Notes => (Key::PageNotes, Key::SetupFeatNotes),
        Page::Pomodoro => (Key::PagePomodoro, Key::SetupFeatPomodoro),
        Page::Media => (Key::PageMedia, Key::SetupFeatMedia),
        Page::Clipboard => (Key::PageClipboard, Key::SetupFeatClipboard),
        Page::Notifications => (Key::PageNotifications, Key::SetupFeatNotifications),
        Page::Shelf => (Key::PageShelf, Key::SetupFeatShelf),
        Page::Record => (Key::PageRecord, Key::SetupFeatRecord),
        Page::Mixer => (Key::PageMixer, Key::SetupFeatMixer),
        Page::System => (Key::PageSystem, Key::SetupFeatSystem),
        Page::Devices => (Key::PageDevices, Key::SetupFeatDevices),
        Page::Cli => (Key::PageCli, Key::SetupFeatCli),
        Page::Arrange => (Key::PageArrange, Key::SetupFeatArrange),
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

    /// "Langkah n dari 4", the title and the subtitle; returns the y under them.
    fn head(&mut self, step: Step, title: Key, sub: Key) -> f32 {
        let mut y = TITLE_H + PAD;
        let n = self.tr(Key::SetupStepOf).replace("{n}", &(step as u8).to_string());
        y = self.para(PAD, y, CONTENT_W, &n, 13.0, false, Ink::Sec, false) + 2.0;
        y = self.para(PAD, y, CONTENT_W, self.tr(title), 24.0, true, Ink::Text, false) + 4.0;
        self.para(PAD, y, CONTENT_W, self.tr(sub), 14.0, false, Ink::Sec, false) + 14.0
    }

    /// Footer buttons, laid out right to left from the content's right edge.
    /// `link` buttons have no fill and a small padding.
    fn buttons(&mut self, buttons: &[(Hit, Key)]) {
        let y = FOOT_Y + (FOOT_H - BUTTON_H) / 2.0;
        let mut rects = Vec::new();
        let mut right = WIN_W - PAD;
        for (hit, key) in buttons.iter().rev() {
            let label = self.tr(*key);
            let pad = if *hit == Hit::SkipRest { 8.0 } else { 18.0 };
            let w = ((self.measure)(label, 14.0, true) + 2.0 * pad).max(64.0);
            let r = Rect { x: right - w, y, w, h: BUTTON_H };
            rects.push((*hit, r, label));
            right = r.x - 8.0;
        }
        for (hit, r, label) in rects.into_iter().rev() {
            let ink = match hit {
                Hit::Next | Hit::Start => Ink::OnAccent,
                Hit::SkipRest => Ink::Sec,
                _ => Ink::Text,
            };
            let th = line_h(14.0);
            self.line(Rect { y: r.y + (r.h - th) / 2.0, h: th, ..r }, label, 14.0, true, ink, true);
            self.hit(hit, r);
        }
    }

    fn step_footer(&mut self, step: Step) {
        let cy = FOOT_Y + FOOT_H / 2.0;
        let mut x = PAD;
        for n in 1..=4u8 {
            let on = n == step as u8;
            let w = if on { 18.0 } else { 7.0 };
            self.l.dots.push((Rect { x, y: cy - 3.5, w, h: 7.0 }, on));
            x += w + 6.0;
        }
        self.buttons(&[
            (Hit::SkipRest, Key::SetupSkipRest),
            (Hit::Back, Key::SetupBack),
            (Hit::Next, Key::SetupNext),
        ]);
    }

    fn welcome(&mut self) {
        let mut y = TITLE_H + PAD;
        y = self.para(PAD, y, CONTENT_W, self.tr(Key::SetupHello), 30.0, true, Ink::Text, false) + 6.0;
        y = self.para(PAD, y, CONTENT_W, self.tr(Key::SetupHelloSub), 15.0, false, Ink::Sec, false) + 16.0;
        let cards = [
            (Hit::Vale, Key::SetupValeTitle, Key::SetupValeDesc),
            (Hit::Own, Key::SetupOwnTitle, Key::SetupOwnDesc),
        ];
        for (hit, title, desc) in cards {
            let (x, text_w) = (PAD + 18.0, CONTENT_W - 36.0 - 30.0);
            let title_h = line_h(18.0);
            let h = 16.0 + title_h + 2.0 + self.para_h(self.tr(desc), 14.0, false, text_w) + 16.0;
            let card = Rect { x: PAD, y, w: CONTENT_W, h };
            let title = self.tr(title);
            self.line(Rect { x, y: y + 16.0, w: text_w, h: title_h }, title, 18.0, true, Ink::Text, false);
            if hit == Hit::Vale {
                let tag = self.tr(Key::SetupRecommended);
                let tx = x + (self.measure)(title, 18.0, true) + 8.0;
                let th = line_h(12.0);
                let tw = (self.measure)(tag, 12.0, true);
                self.line(Rect { x: tx, y: y + 16.0 + (title_h - th) / 2.0, w: tw, h: th }, tag, 12.0, true, Ink::Tag, false);
            }
            self.para(x, y + 16.0 + title_h + 2.0, text_w, self.tr(desc), 14.0, false, Ink::Sec, false);
            let ch = line_h(20.0);
            self.line(Rect { x: card.right() - 18.0 - 12.0, y: y + (h - ch) / 2.0, w: 12.0, h: ch }, "›", 20.0, false, Ink::Sec, true);
            self.hit(hit, card);
            y += h + 12.0;
        }
    }

    fn shape(&mut self) {
        let y = self.head(Step::Shape, Key::SetupShapeTitle, Key::SetupShapeSub);
        let w = (CONTENT_W - 10.0) / 2.0;
        let tiles = [(Style::Notch, Key::SetupNotchDesc), (Style::Pill, Key::SetupPillDesc)];
        let desc_h = tiles
            .iter()
            .map(|(_, d)| self.para_h(self.tr(*d), 13.0, false, w - 24.0))
            .fold(0.0, f32::max);
        let h = 12.0 + 70.0 + 8.0 + line_h(15.0) + 2.0 + desc_h + 12.0;
        for (i, (style, desc)) in tiles.into_iter().enumerate() {
            let r = Rect { x: PAD + i as f32 * (w + 10.0), y, w, h };
            let inner = r.x + 12.0;
            self.l.icons.push((Hit::Shape(style), Rect { x: inner, y: y + 12.0, w: w - 24.0, h: 70.0 }));
            let ny = y + 12.0 + 70.0 + 8.0;
            let name = self.tr(style_key(style));
            self.line(Rect { x: inner, y: ny, w: w - 24.0, h: line_h(15.0) }, name, 15.0, true, Ink::Text, false);
            self.para(inner, ny + line_h(15.0) + 2.0, w - 24.0, self.tr(desc), 13.0, false, Ink::Sec, false);
            self.hit(Hit::Shape(style), r);
        }
        self.step_footer(Step::Shape);
    }

    fn mascot(&mut self) {
        let y = self.head(Step::Mascot, Key::SetupMascotTitle, Key::SetupMascotSub);
        let w = (CONTENT_W - 4.0 * 10.0) / 5.0;
        let name_h = MASCOTS
            .iter()
            .map(|m| self.para_h(self.tr(mascot_key(*m)), 14.0, true, w - 12.0))
            .fold(0.0, f32::max);
        let h = 12.0 + 44.0 + 8.0 + name_h + 12.0;
        for (i, m) in MASCOTS.into_iter().enumerate() {
            let r = Rect { x: PAD + i as f32 * (w + 10.0), y, w, h };
            let face = Rect { x: r.x + (w - 44.0) / 2.0, y: y + 12.0, w: 44.0, h: 44.0 };
            self.l.icons.push((Hit::Mascot(m), face));
            self.para(r.x + 6.0, face.bottom() + 8.0, w - 12.0, self.tr(mascot_key(m)), 14.0, true, Ink::Text, true);
            self.hit(Hit::Mascot(m), r);
        }
        self.step_footer(Step::Mascot);
    }

    fn features(&mut self) {
        let mut y = self.head(Step::Features, Key::SetupFeaturesTitle, Key::SetupFeaturesSub);
        let col_w = (CONTENT_W - 10.0) / 2.0;
        for (i, (group, pages)) in [(Key::SetupOften, &OFTEN[..]), (Key::SetupMore, &MORE[..])].into_iter().enumerate() {
            if i > 0 {
                y += 10.0;
            }
            y = self.para(PAD, y, CONTENT_W, self.tr(group), 13.0, true, Ink::Sec, false) + 4.0;
            for (j, page) in pages.iter().copied().enumerate() {
                let r = Rect {
                    x: PAD + (j % 2) as f32 * (col_w + 10.0),
                    y: y + (j / 2) as f32 * 44.0,
                    w: col_w,
                    h: 40.0,
                };
                self.l.icons.push((Hit::Feature(page), Rect { x: r.x + 10.0, y: r.y + 11.0, w: 18.0, h: 18.0 }));
                let (name, desc) = feature_keys(page);
                let tw = col_w - 38.0 - 10.0;
                self.line(Rect { x: r.x + 38.0, y: r.y + 3.0, w: tw, h: line_h(13.0) }, self.tr(name), 13.0, true, Ink::Text, false);
                self.line(Rect { x: r.x + 38.0, y: r.y + 21.0, w: tw, h: line_h(12.0) }, self.tr(desc), 12.0, false, Ink::Sec, false);
                self.hit(Hit::Feature(page), r);
            }
            let rows = pages.len().div_ceil(2) as f32;
            y += rows * 44.0 - 4.0;
        }
        self.step_footer(Step::Features);
    }

    fn open(&mut self) {
        let mut y = self.head(Step::Open, Key::SetupOpenTitle, Key::SetupOpenSub);
        let text_x = PAD + 14.0 + 18.0 + 12.0;
        let text_w = WIN_W - PAD - 14.0 - text_x;
        for o in OPENS {
            let (name, desc) = open_keys(o);
            let h = 12.0 + line_h(15.0) + self.para_h(self.tr(desc), 13.0, false, text_w) + 12.0;
            let r = Rect { x: PAD, y, w: CONTENT_W, h };
            self.l.icons.push((Hit::Open(o), Rect { x: PAD + 14.0, y: y + (h - 18.0) / 2.0, w: 18.0, h: 18.0 }));
            self.line(Rect { x: text_x, y: y + 12.0, w: text_w, h: line_h(15.0) }, self.tr(name), 15.0, true, Ink::Text, false);
            self.para(text_x, y + 12.0 + line_h(15.0), text_w, self.tr(desc), 13.0, false, Ink::Sec, false);
            self.hit(Hit::Open(o), r);
            y += h + 10.0;
        }
        self.step_footer(Step::Open);
    }

    fn done(&mut self, s: &State) {
        let mut y = TITLE_H + PAD;
        y = self.para(PAD, y, CONTENT_W, self.tr(Key::SetupDoneTitle), 24.0, true, Ink::Text, false) + 4.0;
        y = self.para(PAD, y, CONTENT_W, self.tr(Key::SetupDoneSub), 14.0, false, Ink::Sec, false) + 14.0;
        let c = &s.choices;
        let rows: [(Key, String); 5] = [
            (Key::SetupSumShape, self.tr(style_key(c.style)).to_owned()),
            (Key::SetupSumMascot, self.tr(mascot_key(c.mascot)).to_owned()),
            // What the panel will show: Pintasan too, unless the ticks match a
            // base that hides it.
            (
                Key::SetupSumFeatures,
                i18n::setup_feat_count(self.lang, pages_for(&s.pages, &c.ticked).visible().len()),
            ),
            (Key::SetupSumOpen, self.tr(open_keys(c.open_mode).0).to_owned()),
            (Key::SetupSumLang, self.tr(Key::SetupLangName).to_owned()),
        ];
        let label_w = rows
            .iter()
            .map(|(k, _)| (self.measure)(self.tr(*k), 14.0, false))
            .fold(0.0, f32::max);
        let rh = line_h(14.0);
        let panel = Rect { x: PAD, y, w: CONTENT_W, h: 12.0 + 5.0 * rh + 4.0 * 4.0 + 12.0 };
        self.l.panel = Some(panel);
        let value_x = PAD + 14.0 + label_w + 16.0;
        for (i, (label, value)) in rows.iter().enumerate() {
            let ry = y + 12.0 + i as f32 * (rh + 4.0);
            self.line(Rect { x: PAD + 14.0, y: ry, w: label_w, h: rh }, self.tr(*label), 14.0, false, Ink::Sec, false);
            let vw = panel.right() - 14.0 - value_x;
            self.line(Rect { x: value_x, y: ry, w: vw, h: rh }, value, 14.0, true, Ink::Text, false);
        }
        y = panel.bottom() + 16.0;
        let text_x = PAD + 28.0 + 10.0;
        let text_w = WIN_W - PAD - text_x;
        for (i, tip) in tips(s).into_iter().enumerate() {
            let badge = Rect { x: PAD, y, w: 28.0, h: 28.0 };
            self.l.badges.push(badge);
            let nh = line_h(13.0);
            self.line(Rect { y: y + (28.0 - nh) / 2.0, h: nh, ..badge }, &(i + 1).to_string(), 13.0, false, Ink::OnIsland, true);
            let bottom = self.para(text_x, y + 4.0, text_w, self.tr(tip), 14.0, false, Ink::Text, false);
            y = bottom.max(badge.bottom()) + 10.0;
        }
        self.buttons(&[(Hit::Change, Key::SetupChange), (Hit::Start, Key::SetupStart)]);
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
    match s.screen {
        Screen::Welcome => b.welcome(),
        Screen::Shape => b.shape(),
        Screen::Mascot => b.mascot(),
        Screen::Features => b.features(),
        Screen::Open => b.open(),
        Screen::Done => b.done(s),
    }
    let mut l = b.l;
    // Secondary text on a hovered or chosen tile's fill falls under 4.5:1:
    // it takes the text ink there. A ticked feature keeps the card's fill.
    let filled = |h: Hit| s.hover == Some(h) || (selected(s, h) && !matches!(h, Hit::Feature(_)));
    let lit: Vec<Rect> = l
        .hits
        .iter()
        .filter(|(h, _)| *h != Hit::SkipRest && filled(*h))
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
fn first_focus(screen: Screen, c: &Choices) -> Hit {
    match screen {
        Screen::Welcome => Hit::Vale,
        Screen::Shape => Hit::Shape(c.style),
        Screen::Mascot => Hit::Mascot(c.mascot),
        Screen::Features => Hit::Feature(OFTEN[0]),
        Screen::Open => Hit::Open(c.open_mode),
        Screen::Done => Hit::Start,
    }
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
        n.hover = None;
        n.pressed = None;
        n.focus = s.focus.map(|_| first_focus(n.screen, &n.choices));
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
/// Enter and Space click it, the arrows pick the next or previous choice in
/// the focused radio group, Esc closes.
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

    #[test]
    fn welcome_offers_vale_first_then_own() {
        let s = state(Screen::Welcome);
        assert_eq!(
            &hits(&s)[..5],
            &[Hit::Lang(Lang::Id), Hit::Lang(Lang::En), Hit::Close, Hit::Vale, Hit::Own]
        );
        let l = lay(&s);
        assert!(rect(&l, Hit::Vale).bottom() <= rect(&l, Hit::Own).y);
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
    fn every_hit_is_inside_the_window() {
        for screen in SCREENS {
            for lang in [Lang::Id, Lang::En] {
                let s = State { lang, ..state(screen) };
                let l = lay(&s);
                for (hit, r) in &l.hits {
                    assert!(
                        r.x >= 0.0 && r.y >= 0.0 && r.right() <= WIN_W && r.bottom() <= WIN_H,
                        "{screen:?} {lang:?} {hit:?} {r:?}"
                    );
                }
                for (i, (a, ra)) in l.hits.iter().enumerate() {
                    for (b, rb) in &l.hits[i + 1..] {
                        let apart = ra.right() <= rb.x
                            || rb.right() <= ra.x
                            || ra.bottom() <= rb.y
                            || rb.bottom() <= ra.y;
                        assert!(apart, "{screen:?} {lang:?} {a:?} overlaps {b:?}");
                    }
                }
                for t in &l.texts {
                    assert!(t.rect.x >= 0.0 && t.rect.right() <= WIN_W, "{:?} {:?}", t.text, t.rect);
                }
                body_fits(&l, &format!("{screen:?} {lang:?}"));
            }
        }
    }

    fn is_footer(hit: Hit) -> bool {
        matches!(hit, Hit::SkipRest | Hit::Back | Hit::Next | Hit::Change | Hit::Start)
    }

    /// Every hit and text outside the footer buttons ends above the footer.
    fn body_fits(l: &Layout, what: &str) {
        let footer: Vec<Rect> = l.hits.iter().filter(|(h, _)| is_footer(*h)).map(|(_, r)| *r).collect();
        let inside = |r: Rect, f: &Rect| r.x >= f.x && r.y >= f.y && r.right() <= f.right() && r.bottom() <= f.bottom();
        for (hit, r) in l.hits.iter().filter(|(h, _)| !is_footer(*h)) {
            assert!(r.bottom() <= FOOT_Y, "{what} {hit:?} {r:?}");
        }
        for t in &l.texts {
            if !footer.iter().any(|f| inside(t.rect, f)) {
                assert!(t.rect.bottom() <= FOOT_Y, "{what} {:?} {:?}", t.text, t.rect);
            }
        }
    }

    #[test]
    fn every_screen_fits_a_wider_font() {
        let wide = |t: &str, size: f32, bold: bool| measure(t, size, bold) / 0.55 * 0.7;
        for screen in SCREENS {
            for lang in [Lang::Id, Lang::En] {
                let s = State { lang, ..state(screen) };
                body_fits(&layout(&s, &wide), &format!("{screen:?} {lang:?}"));
            }
        }
    }

    #[test]
    fn the_recommended_tag_clears_its_bold_title() {
        for lang in [Lang::Id, Lang::En] {
            let l = lay(&State { lang, ..state(Screen::Welcome) });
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

    #[test]
    fn the_language_labels_and_the_tag_use_their_inks() {
        let l = lay(&state(Screen::Welcome));
        assert_eq!(ink_of(&l, "ID"), Ink::Text);
        assert_eq!(ink_of(&l, "EN"), Ink::Text);
        assert_eq!(ink_of(&l, text(Lang::Id, Key::SetupRecommended)), Ink::Tag);
    }

    #[test]
    fn a_hovered_or_chosen_tile_draws_its_description_in_text_ink() {
        let notch = text(Lang::Id, Key::SetupNotchDesc);
        let pill = text(Lang::Id, Key::SetupPillDesc);
        let s = state(Screen::Shape);
        let l = lay(&s);
        assert_eq!(ink_of(&l, notch), Ink::Text);
        assert_eq!(ink_of(&l, pill), Ink::Sec);
        let l = lay(&State { hover: Some(Hit::Shape(Style::Pill)), ..s });
        assert_eq!(ink_of(&l, pill), Ink::Text);
        let s = state(Screen::Open);
        let hover = text(Lang::Id, Key::SetupHoverDesc);
        let click = text(Lang::Id, Key::SetupClickDesc);
        assert_eq!(ink_of(&lay(&s), hover), Ink::Text);
        assert_eq!(ink_of(&lay(&s), click), Ink::Sec);
        let l = lay(&State { hover: Some(Hit::Open(OpenMode::Click)), ..s });
        assert_eq!(ink_of(&l, click), Ink::Text);
        let s = state(Screen::Features);
        let calendar = text(Lang::Id, Key::SetupFeatCalendar);
        assert_eq!(ink_of(&lay(&s), calendar), Ink::Sec);
        let l = lay(&State { hover: Some(Hit::Feature(Page::Calendar)), ..s });
        assert_eq!(ink_of(&l, calendar), Ink::Text);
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
                assert!(r.bottom() <= FOOT_Y, "{lang:?} {hit:?} {r:?}");
            }
        }
    }

    #[test]
    fn tab_follows_the_screen_and_esc_closes() {
        let s = state(Screen::Welcome);
        let l = lay(&s);
        let first = l.hits[0].0;
        let last = l.hits[l.hits.len() - 1].0;
        let (s1, events) = key(&s, &l, VK_TAB.0, false, false);
        assert_eq!(s1.focus, Some(first));
        assert!(events.is_empty());
        let (s2, _) = key(&s1, &l, VK_TAB.0, true, false);
        assert_eq!(s2.focus, Some(last));
        let (s3, _) = key(&s2, &l, VK_TAB.0, false, false);
        assert_eq!(s3.focus, Some(first));
        let own = State { focus: Some(Hit::Own), ..s.clone() };
        assert_eq!(key(&own, &l, VK_RETURN.0, false, false).0.screen, Screen::Shape);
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
