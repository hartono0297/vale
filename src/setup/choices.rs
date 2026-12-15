//! What a first-run setup choice means for the config: the pure part, no
//! window. The island applies `actions_for` through `on_settings_action`, the
//! way Settings does.

use crate::config::{Config, OpenMode, Style};
use crate::model::{Page, Shortcut};
use crate::pages::{PageEntry, PanelPages, page_name};
use crate::theme::Mascot;
use crate::tiles::{ShortcutTiles, Tile};
use crate::ui::settings::Action;

/// The "Sering dipakai" group: the pages `Config::fresh()` shows.
pub const OFTEN: [Page; 8] = [
    Page::Calendar,
    Page::Reminders,
    Page::Notes,
    Page::Pomodoro,
    Page::Media,
    Page::Clipboard,
    Page::Notifications,
    Page::Shelf,
];

/// The "Lainnya" group: the pages `Config::fresh()` lists but hides.
pub const MORE: [Page; 6] = [
    Page::Record,
    Page::Mixer,
    Page::System,
    Page::Devices,
    Page::Cli,
    Page::Arrange,
];

/// Every page the features step can tick: all but Pintasan.
pub fn pickable() -> impl Iterator<Item = Page> {
    OFTEN.into_iter().chain(MORE)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    pub style: Style,
    /// `None`: no mascot (the kind in the config is kept).
    pub mascot: Option<Mascot>,
    /// The ticked pages, always in `pickable()` order.
    pub ticked: Vec<Page>,
    pub open_mode: OpenMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Shape = 1,
    Mascot = 2,
    Features = 3,
    Open = 4,
}

impl Choices {
    pub fn of(config: &Config) -> Choices {
        let pages = PanelPages::from_saved(&config.panel_pages);
        Choices {
            style: config.style,
            mascot: config.robot.then_some(config.mascot),
            ticked: pickable().filter(|p| pages.is_on(*p)).collect(),
            open_mode: config.open_mode,
        }
    }

    /// Vale's own setup. It never touches the language.
    pub fn vale() -> Choices {
        Choices {
            style: Style::Notch,
            mascot: Some(Mascot::Cat),
            ticked: OFTEN.to_vec(),
            open_mode: OpenMode::Hover,
        }
    }

    /// The choices of the steps before `step`, Vale's for `step` and after.
    pub fn vale_from(&self, step: Step) -> Choices {
        let vale = Choices::vale();
        Choices {
            style: if step > Step::Shape { self.style } else { vale.style },
            mascot: if step > Step::Mascot { self.mascot } else { vale.mascot },
            ticked: if step > Step::Features {
                self.ticked.clone()
            } else {
                vale.ticked
            },
            open_mode: vale.open_mode,
        }
    }

    pub fn toggle(&mut self, page: Page) {
        let on = |p: Page| self.ticked.contains(&p) != (p == page);
        self.ticked = pickable().filter(|p| on(*p)).collect();
    }
}

/// The Pintasan tile that jumps to `page`.
pub fn page_tile(page: Page) -> Shortcut {
    match page {
        Page::Clipboard => Shortcut::Clipboard,
        page => Shortcut::Go(page),
    }
}

/// `base` with the ticked pages shown, the others hidden and Pintasan shown;
/// a page shown now but hidden in `base` moves to the end of the shown
/// pages. Ticks that match `base` give `base` back unchanged.
pub fn pages_for(base: &PanelPages, ticked: &[Page]) -> PanelPages {
    if pickable().all(|p| ticked.contains(&p) == base.is_on(p)) {
        return base.clone();
    }
    let mut entries: Vec<(Page, bool)> = base
        .entries()
        .iter()
        .map(|(p, _)| (*p, *p == Page::Shortcuts || ticked.contains(p)))
        .collect();
    for page in pickable().filter(|p| ticked.contains(p) && !base.is_on(*p)) {
        let from = entries.iter().position(|(p, _)| *p == page).expect("listed");
        let entry = entries.remove(from);
        let at = entries.iter().rposition(|(_, on)| *on).map_or(0, |i| i + 1);
        entries.insert(at, entry);
    }
    let saved: Vec<PageEntry> = entries
        .iter()
        .map(|(p, on)| PageEntry {
            page: page_name(*p).to_owned(),
            on: *on,
        })
        .collect();
    PanelPages::from_saved(&saved)
}

/// `base_tiles` with the page tile of every page whose tick differs from
/// `base_pages` switched to match, every off before any on so a freed place
/// is used; no room means no tile. Other tiles are never touched.
pub fn tiles_for(base_pages: &PanelPages, base_tiles: &ShortcutTiles, ticked: &[Page]) -> ShortcutTiles {
    let mut tiles = base_tiles.clone();
    let changed = pickable().filter(|p| ticked.contains(p) != base_pages.is_on(*p));
    let (ons, offs): (Vec<Page>, Vec<Page>) = changed.partition(|p| ticked.contains(p));
    for (page, on) in offs.iter().map(|p| (*p, false)).chain(ons.iter().map(|p| (*p, true))) {
        let tile = Tile::Builtin(page_tile(page));
        if let Some(i) = tiles.entries().iter().position(|(t, _)| *t == tile) {
            let _ = tiles.set_on(i, on);
        }
    }
    tiles
}

/// The config's choices and lists when the setup opened: closing goes back
/// to them, and every change is worked out from them.
#[derive(Clone, Debug)]
pub struct Base {
    pub choices: Choices,
    /// The mascot kind, kept even while the mascot is off.
    pub mascot: Mascot,
    pub pages: PanelPages,
    pub tiles: ShortcutTiles,
}

impl Base {
    pub fn of(config: &Config) -> Base {
        Base {
            choices: Choices::of(config),
            mascot: config.mascot,
            pages: PanelPages::from_saved(&config.panel_pages),
            tiles: ShortcutTiles::from_saved(&config.shortcut_tiles),
        }
    }
}

/// One open setup window.
#[derive(Clone, Debug)]
pub struct Run {
    pub base: Base,
    pub first_run: bool,
}

/// The run for an open: `existing` unchanged when the window is open already
/// (its first snapshot is kept), otherwise a new one from `config`.
pub fn start(existing: Option<Run>, config: &Config, first_run: bool) -> Run {
    existing.unwrap_or_else(|| Run {
        base: Base::of(config),
        first_run,
    })
}

/// The Settings actions that bring `config` to `choices`, only what differs,
/// in this order: style, mascot, pages, tiles, open mode.
pub fn actions_for(config: &Config, base: &Base, choices: &Choices) -> Vec<Action> {
    let mut out = Vec::new();
    if choices.style != config.style {
        out.push(Action::Style(choices.style));
    }
    match choices.mascot {
        None => {
            if config.robot {
                out.push(Action::Robot(false));
            }
            if config.mascot != base.mascot {
                out.push(Action::Mascot(base.mascot));
            }
        }
        Some(m) => {
            if !config.robot {
                out.push(Action::Robot(true));
            }
            if m != config.mascot {
                out.push(Action::Mascot(m));
            }
        }
    }
    let pages = pages_for(&base.pages, &choices.ticked);
    if pages != PanelPages::from_saved(&config.panel_pages) {
        out.push(Action::PanelPages(pages));
    }
    let tiles = tiles_for(&base.pages, &base.tiles, &choices.ticked);
    if tiles != ShortcutTiles::from_saved(&config.shortcut_tiles) {
        out.push(Action::ShortcutTiles(tiles));
    }
    if choices.open_mode != config.open_mode {
        out.push(Action::OpenMode(choices.open_mode));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::TileEntry;

    fn custom_entry() -> TileEntry {
        TileEntry {
            tile: "Custom".into(),
            on: true,
            label: "Gmail".into(),
            kind: "Url".into(),
            target: "https://mail.google.com".into(),
        }
    }

    /// The fresh tiles with Search switched off to make room, and a custom
    /// tile shown at the end.
    fn tiles_with_custom() -> ShortcutTiles {
        let mut saved = ShortcutTiles::fresh().to_saved();
        saved.iter_mut().find(|e| e.tile == "Search").unwrap().on = false;
        saved.push(custom_entry());
        ShortcutTiles::from_saved(&saved)
    }

    fn tile_on(tiles: &ShortcutTiles, s: Shortcut) -> bool {
        tiles
            .entries()
            .iter()
            .any(|(t, on)| *t == Tile::Builtin(s) && *on)
    }

    #[test]
    fn vale_is_the_fresh_layout() {
        assert_eq!(Choices::of(&Config::fresh()), Choices::vale());
        assert_eq!(Choices::vale().ticked, OFTEN.to_vec());
    }

    #[test]
    fn pickable_is_often_then_more() {
        let all: Vec<Page> = pickable().collect();
        assert_eq!(all.len(), 14);
        assert_eq!(&all[..8], &OFTEN);
        assert_eq!(&all[8..], &MORE);
        assert!(!all.contains(&Page::Shortcuts));
    }

    #[test]
    fn pintasan_is_always_shown() {
        let p = pages_for(&PanelPages::fresh(), &[]);
        assert_eq!(p.visible(), vec![Page::Shortcuts]);
    }

    #[test]
    fn a_newly_ticked_page_goes_to_the_end_of_the_shown_ones() {
        let p = pages_for(&PanelPages::fresh(), &[Page::Calendar, Page::Mixer]);
        assert_eq!(p.visible(), vec![Page::Shortcuts, Page::Calendar, Page::Mixer]);
    }

    #[test]
    fn toggle_keeps_the_pickable_order() {
        let mut c = Choices::vale();
        c.toggle(Page::Calendar);
        assert!(!c.ticked.contains(&Page::Calendar));
        c.toggle(Page::Mixer);
        c.toggle(Page::Calendar);
        let mut want = OFTEN.to_vec();
        want.push(Page::Mixer);
        assert_eq!(c.ticked, want);
    }

    #[test]
    fn page_tile_is_the_clipboard_tile_or_a_page_jump() {
        assert_eq!(page_tile(Page::Clipboard), Shortcut::Clipboard);
        assert_eq!(page_tile(Page::Mixer), Shortcut::Go(Page::Mixer));
    }

    #[test]
    fn unticking_turns_the_page_tile_off_and_leaves_custom_tiles() {
        let pages = PanelPages::fresh();
        let tiles = tiles_with_custom();
        let ticked: Vec<Page> = OFTEN.iter().copied().filter(|p| *p != Page::Calendar).collect();
        let next = tiles_for(&pages, &tiles, &ticked);
        assert!(!tile_on(&next, Shortcut::Go(Page::Calendar)));
        assert_eq!(next.entries().len(), tiles.entries().len());
        for (i, (tile, on)) in next.entries().iter().enumerate() {
            if *tile != Tile::Builtin(Shortcut::Go(Page::Calendar)) {
                assert_eq!((tile, on), (&tiles.entries()[i].0, &tiles.entries()[i].1));
            }
        }
    }

    #[test]
    fn ticking_turns_the_page_tile_on_when_there_is_room() {
        let pages = PanelPages::fresh();
        let tiles = tiles_with_custom();
        let mut saved = tiles.to_saved();
        saved.iter_mut().find(|e| e.tile == "Screenshot").unwrap().on = false;
        let tiles = ShortcutTiles::from_saved(&saved);
        let mut ticked = OFTEN.to_vec();
        ticked.push(Page::System);
        let next = tiles_for(&pages, &tiles, &ticked);
        assert!(tile_on(&next, Shortcut::Go(Page::System)));
    }

    #[test]
    fn a_full_tile_page_takes_no_new_tile() {
        let pages = PanelPages::fresh();
        let tiles = ShortcutTiles::fresh();
        assert!(tiles.full());
        let mut ticked = OFTEN.to_vec();
        ticked.push(Page::System);
        assert!(pages_for(&pages, &ticked).is_on(Page::System));
        assert_eq!(tiles_for(&pages, &tiles, &ticked), tiles);
    }

    /// A config with its own page order (Media first, System shown, Notes
    /// hidden) and a custom tile.
    fn own_config() -> Config {
        let mut pages = PanelPages::fresh();
        pages.move_to(Page::Media, 0);
        pages.toggle(Page::System);
        pages.toggle(Page::Notes);
        Config {
            panel_pages: pages.to_saved(),
            shortcut_tiles: tiles_with_custom().to_saved(),
            ..Config::fresh()
        }
    }

    #[test]
    fn closing_restores_the_base_lists() {
        let cfg = own_config();
        let b = Base::of(&cfg);
        assert_eq!(pages_for(&b.pages, &b.choices.ticked), b.pages);
        assert_eq!(tiles_for(&b.pages, &b.tiles, &b.choices.ticked), b.tiles);
        assert!(actions_for(&cfg, &b, &b.choices).is_empty());
    }

    #[test]
    fn going_back_after_a_live_change_restores_the_base_lists() {
        let cfg = own_config();
        let b = Base::of(&cfg);
        let mut c = b.choices.clone();
        c.toggle(Page::Calendar);
        c.toggle(Page::Cli);
        // The island applied the change: the config now holds it.
        let live = Config {
            panel_pages: pages_for(&b.pages, &c.ticked).to_saved(),
            shortcut_tiles: tiles_for(&b.pages, &b.tiles, &c.ticked).to_saved(),
            ..cfg.clone()
        };
        let back = actions_for(&live, &b, &b.choices);
        assert_eq!(
            back,
            vec![Action::PanelPages(b.pages.clone()), Action::ShortcutTiles(b.tiles.clone())]
        );
    }

    #[test]
    fn closing_brings_back_the_mascot_kind_when_it_was_off() {
        let cfg = Config {
            robot: false,
            mascot: Mascot::Cat,
            ..Config::fresh()
        };
        let b = Base::of(&cfg);
        let live = Config {
            robot: true,
            mascot: Mascot::Falk,
            ..cfg.clone()
        };
        assert_eq!(
            actions_for(&live, &b, &b.choices),
            vec![Action::Robot(false), Action::Mascot(Mascot::Cat)]
        );
    }

    #[test]
    fn tiles_switch_off_before_on_so_room_is_used() {
        // 12 tiles shown with Mixer's on and Calendar's off; the Mixer page
        // shown, the Calendar page hidden. Untick Mixer, tick Calendar.
        let mut saved = ShortcutTiles::fresh().to_saved();
        saved.iter_mut().find(|e| e.tile == "GoCalendar").unwrap().on = false;
        saved.iter_mut().find(|e| e.tile == "GoDevices").unwrap().on = true;
        let tiles = ShortcutTiles::from_saved(&saved);
        assert!(tiles.full());
        let mut pages = PanelPages::fresh();
        pages.toggle(Page::Calendar);
        pages.toggle(Page::Mixer);
        let base_ticked: Vec<Page> = pickable().filter(|p| pages.is_on(*p)).collect();
        assert!(!base_ticked.contains(&Page::Calendar));
        let ticked: Vec<Page> = pickable()
            .filter(|p| *p == Page::Calendar || (base_ticked.contains(p) && *p != Page::Mixer))
            .collect();
        let next = tiles_for(&pages, &tiles, &ticked);
        assert!(!tile_on(&next, Shortcut::Go(Page::Mixer)));
        assert!(tile_on(&next, Shortcut::Go(Page::Calendar)));
        assert_eq!(next.shown(), 12);
    }

    #[test]
    fn unchanged_ticks_keep_a_hidden_pintasan() {
        let mut base = PanelPages::fresh();
        base.toggle(Page::Shortcuts);
        assert!(!base.is_on(Page::Shortcuts));
        let ticks: Vec<Page> = pickable().filter(|p| base.is_on(*p)).collect();
        assert_eq!(pages_for(&base, &ticks), base);
        let other: Vec<Page> = ticks.iter().copied().filter(|p| *p != Page::Notes).collect();
        assert!(pages_for(&base, &other).is_on(Page::Shortcuts));
    }

    #[test]
    fn actions_for_sends_only_what_changed() {
        let cfg = Config::fresh();
        let b = Base::of(&cfg);
        let pill = Choices {
            style: Style::Pill,
            ..Choices::vale()
        };
        assert_eq!(actions_for(&cfg, &b, &pill), vec![Action::Style(Style::Pill)]);
        let none = Choices {
            mascot: None,
            ..Choices::vale()
        };
        assert_eq!(actions_for(&cfg, &b, &none), vec![Action::Robot(false)]);
        let off = Config {
            robot: false,
            ..Config::fresh()
        };
        let falk = Choices {
            mascot: Some(Mascot::Falk),
            ..Choices::vale()
        };
        assert_eq!(
            actions_for(&off, &b, &falk),
            vec![Action::Robot(true), Action::Mascot(Mascot::Falk)]
        );
        let all = Choices {
            style: Style::Pill,
            mascot: Some(Mascot::Corgi),
            ticked: vec![Page::Calendar],
            open_mode: OpenMode::Click,
        };
        let kinds: Vec<&str> = actions_for(&cfg, &b, &all)
            .iter()
            .map(|a| match a {
                Action::Style(_) => "style",
                Action::Robot(_) => "robot",
                Action::Mascot(_) => "mascot",
                Action::PanelPages(_) => "pages",
                Action::ShortcutTiles(_) => "tiles",
                Action::OpenMode(_) => "open",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["style", "mascot", "pages", "tiles", "open"]);
    }

    #[test]
    fn vale_from_keeps_earlier_steps() {
        let mine = Choices {
            style: Style::Pill,
            mascot: Some(Mascot::Falk),
            ticked: vec![Page::Mixer],
            open_mode: OpenMode::Click,
        };
        let want = Choices {
            style: Style::Pill,
            mascot: Some(Mascot::Falk),
            ..Choices::vale()
        };
        assert_eq!(mine.vale_from(Step::Features), want);
        assert_eq!(mine.vale_from(Step::Shape), Choices::vale());
        assert_eq!(
            mine.vale_from(Step::Open),
            Choices {
                open_mode: OpenMode::Hover,
                ..mine.clone()
            }
        );
    }

    #[test]
    fn a_second_open_keeps_the_first_base() {
        let run = start(None, &Config::fresh(), true);
        let other = own_config();
        let again = start(Some(run.clone()), &other, false);
        assert_eq!(again.base.choices, run.base.choices);
        assert_eq!(again.base.pages, run.base.pages);
        assert_eq!(again.base.tiles, run.base.tiles);
        assert!(again.first_run);
    }
}
