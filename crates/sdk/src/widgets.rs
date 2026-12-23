//! `/widgets`: a screen with every widget of the kit ([`crate::Screen`]),
//! for the owner to look at and play with, with the pack and without, in a
//! room run by hand: one a director opens has none
//! ([`crate::Game::without_showcase`]). It mirrors a settings page — labels with info marks,
//! a segmented choice, a cell bar, a toggle, chips, a stepper with its bar,
//! a field, a read-only value, a section heading and pages — and its second
//! page shows the shapes a widget falls back to (a segmented choice of
//! seven options, a range too wide for a bar) and a hit test: bars of
//! cells three and four pixels wide (the narrowest the kit draws), each cell's tooltip naming
//! it, the last cell clicked written under them, to check that a click
//! lands where the pointer is at every GUI scale.
//!
//! The SDK answers it, outside the phases, as it answers `/menu`: each
//! player has their own values, which a click changes and the screen is
//! shown again with. Nothing in it changes the game.

use std::collections::BTreeMap;

use kermis_lang::{PerLang, Text};

use crate::display::Color;
use crate::host::Host;
use crate::hud::{Icon, text_width};
use crate::room::State;
use crate::screen::{Pick, Screen, ScreenClick, button_width};
use crate::talk::Command;
use crate::{PlayerId, tr};

/// The command that opens it.
pub(crate) const COMMAND: &str = "widgets";
/// The screen's id.
pub(crate) const SCREEN: &str = "kermis_widgets";

/// The screen's width and rows.
const WIDTH: u16 = 330;
const ROWS: u8 = 23;
/// Where the widgets stand, right of the labels.
const CONTROLS: u16 = 120;
const PAGES: u8 = 2;
/// The options of the segmented choices and the chips.
fn modes() -> [Text; 3] {
    [
        tr!("kermis.global.widgets.mode.shrink"),
        tr!("kermis.global.widgets.mode.camp"),
        tr!("kermis.global.widgets.mode.grow"),
    ]
}
fn speeds() -> [Text; 3] {
    [
        tr!("kermis.global.widgets.speed.slow"),
        tr!("kermis.global.widgets.speed.normal"),
        tr!("kermis.global.widgets.speed.fast"),
    ]
}
fn blocks() -> [Text; 4] {
    [
        tr!("kermis.global.widgets.block.snow"),
        tr!("kermis.global.widgets.block.sand"),
        tr!("kermis.global.widgets.block.gravel"),
        tr!("kermis.global.widgets.block.ice"),
    ]
}
fn themes() -> [Text; 7] {
    [
        tr!("kermis.global.widgets.theme.red"),
        tr!("kermis.global.widgets.theme.orange"),
        tr!("kermis.global.widgets.theme.yellow"),
        tr!("kermis.global.widgets.theme.green"),
        tr!("kermis.global.widgets.theme.blue"),
        tr!("kermis.global.widgets.theme.indigo"),
        tr!("kermis.global.widgets.theme.violet"),
    ]
}
/// The hit test's cell widths, and how many cells each bar has.
const TEST_CELLS: [u8; 2] = [3, 4];
const TEST_COUNT: i32 = 24;

/// One player's values on the showcase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Showcase {
    page: u8,
    mode: usize,
    lives: i32,
    anticamp: bool,
    blocks: [bool; 4],
    timer: i32,
    /// `None` until the player applies a name: the default in their language.
    name: Option<String>,
    speed: usize,
    theme: usize,
    distance: i32,
    height: i32,
    test: [i32; 2],
    /// The hit test's last click: which bar, which cell (from one).
    clicked: Option<(usize, i32)>,
}

impl Default for Showcase {
    fn default() -> Self {
        Self {
            page: 1,
            mode: 0,
            lives: 3,
            anticamp: true,
            blocks: [true, false, false, true],
            timer: 120,
            name: None,
            speed: 1,
            theme: 0,
            distance: 12,
            height: 250,
            test: [1; 2],
            clicked: None,
        }
    }
}

/// The SDK's command for it, to declare beside the game's.
pub(crate) fn command() -> Command {
    Command {
        name: COMMAND.to_string(),
        description: tr!("kermis.global.command.widgets"),
        perm: Default::default(),
        choices: Vec::new(),
    }
}

/// Show `player` the showcase, as they left it, in place of their menu or
/// screen.
pub(crate) fn open(state: &mut State, host: &mut dyn Host, player: PlayerId) {
    state.menus.retain(|(p, _)| *p != player);
    state.screens.retain(|(p, _)| *p != player);
    let showcase = state.widgets.entry(player).or_default().clone();
    show(state, host, player, &showcase);
}

/// A click on the showcase: the value changed and the screen shown again;
/// a close forgets nothing, so `/widgets` opens it as it was.
pub(crate) fn click(state: &mut State, host: &mut dyn Host, click: &ScreenClick) {
    let Some(element) = click.element.as_deref() else { return };
    let showcase = state.widgets.entry(click.player).or_default();
    showcase.apply(element, &click.pick);
    let showcase = showcase.clone();
    show(state, host, click.player, &showcase);
}

/// A player left: their values go.
pub(crate) fn forget(state: &mut State, player: PlayerId) {
    state.widgets.remove(&player);
}

fn show(state: &State, host: &mut dyn Host, player: PlayerId, showcase: &Showcase) {
    let screen = PerLang::new(|lang| showcase.screen(&|text: &Text| state.strings.text(lang, text)));
    host.screen(player, &screen);
}

impl Showcase {
    /// A click's change: a page turned, a value picked. A pick that is not
    /// the element's kind changes nothing (the host sends none such).
    fn apply(&mut self, element: &str, pick: &Pick) {
        let test = |element: &str| element.strip_prefix("bar").and_then(|n| n.parse::<usize>().ok());
        match (element, pick) {
            ("prev", _) => self.page = if self.page > 1 { self.page - 1 } else { PAGES },
            ("next", _) => self.page = if self.page < PAGES { self.page + 1 } else { 1 },
            ("mode", Pick::Option(at)) => self.mode = *at,
            ("lives", Pick::Number(value)) => self.lives = *value,
            ("anticamp", Pick::Press) => self.anticamp = !self.anticamp,
            ("blocks", Pick::Member { index, on }) => {
                if let Some(block) = self.blocks.get_mut(*index) {
                    *block = *on;
                }
            }
            ("timer", Pick::Number(value)) => self.timer = *value,
            ("name", Pick::Text(text)) => self.name = Some(text.clone()),
            ("speed", Pick::Option(at)) => self.speed = *at,
            ("theme", Pick::Option(at)) => self.theme = *at,
            ("distance", Pick::Number(value)) => self.distance = *value,
            ("height", Pick::Number(value)) => self.height = *value,
            (bar, Pick::Number(value)) if test(bar).is_some_and(|n| (1..=TEST_CELLS.len()).contains(&n)) => {
                let at = test(bar).unwrap_or(1) - 1;
                self.test[at] = *value;
                self.clicked = Some((at, *value));
            }
            _ => {}
        }
    }

    /// The screen as it stands, in the words `say` renders.
    fn screen(&self, say: &dyn Fn(&Text) -> String) -> Screen {
        let screen = Screen::new(SCREEN, say(&tr!("kermis.global.widgets.title")), WIDTH, ROWS);
        let screen = if self.page == 1 { self.first_page(screen, say) } else { self.second_page(screen, say) };
        // The pages: `‹ 1 / 2 ›`, centred, on the last row but one.
        let page = say(&tr!("kermis.global.widgets.page", page = u64::from(self.page), pages = u64::from(PAGES)));
        let arrow = button_width("<").unwrap_or(16).max(16);
        let between = text_width(&page, false).map_or(24, |width| width as u16) + 8;
        let left = screen.center(i32::from(2 * arrow + between));
        screen
            .button(left, 21, arrow, "prev", "<")
            .tooltip(say(&tr!("kermis.global.widgets.prev")))
            .text(left + arrow + 4, 21, page)
            .button(left + arrow + between, 21, arrow, "next", ">")
            .tooltip(say(&tr!("kermis.global.widgets.next")))
    }

    /// A label at the left of `row`, with its info mark after it showing
    /// `tip`.
    fn label(screen: Screen, row: u8, label: &str, tip: Option<String>) -> Screen {
        let screen = screen.text(0, row, label);
        match tip {
            Some(tip) => {
                let at = text_width(label, false).map_or(0, |width| width as u16) + 3;
                screen.info(at, row, tip)
            }
            None => screen,
        }
    }

    fn first_page(&self, screen: Screen, say: &dyn Fn(&Text) -> String) -> Screen {
        let labeled = |screen, row, name: Text, tip: Text| Self::label(screen, row, &say(&name), Some(say(&tip)));
        let seconds = |value: i32| say(&tr!("kermis.global.widgets.seconds", count = value.max(0) as u64));
        let name = self.name.clone().unwrap_or_else(|| say(&tr!("kermis.global.widgets.name_default")));
        let mut screen = screen.colored(0, 1, say(&tr!("kermis.global.widgets.now")), Color::Gold);
        screen = labeled(screen, 3, tr!("kermis.global.widgets.mode"), tr!("kermis.global.widgets.mode_tip"));
        screen = screen.segmented(
            CONTROLS,
            3,
            "mode",
            say(&tr!("kermis.global.widgets.mode")),
            modes().map(|mode| say(&mode)),
            self.mode,
        );
        screen = labeled(screen, 5, tr!("kermis.global.widgets.lives"), tr!("kermis.global.widgets.lives_tip"));
        screen = screen
            .cells(
                CONTROLS,
                5,
                "lives",
                say(&tr!("kermis.global.widgets.lives")),
                1..=10,
                self.lives,
                8,
                self.lives.to_string(),
            )
            .tips((1..=10).map(|lives: i32| lives.to_string()));
        screen = labeled(screen, 7, tr!("kermis.global.widgets.anticamp"), tr!("kermis.global.widgets.anticamp_tip"));
        let state = say(&if self.anticamp { tr!("kermis.global.room.on") } else { tr!("kermis.global.room.off") });
        screen = screen
            .toggle(CONTROLS, 7, "anticamp", state, self.anticamp)
            .tooltip(say(&tr!("kermis.global.widgets.anticamp_tip")));
        screen = labeled(screen, 9, tr!("kermis.global.widgets.blocks"), tr!("kermis.global.widgets.blocks_tip"));
        let blocks = blocks().into_iter().zip(self.blocks).map(|(block, on)| (say(&block), on));
        screen = screen.chips(CONTROLS, 9, "blocks", say(&tr!("kermis.global.widgets.blocks")), blocks);
        screen = labeled(screen, 11, tr!("kermis.global.widgets.timer"), tr!("kermis.global.widgets.timer_tip"));
        screen = screen
            .stepper(
                CONTROLS,
                11,
                "timer",
                say(&tr!("kermis.global.widgets.timer")),
                20..=290,
                5,
                self.timer,
                seconds(self.timer),
            )
            .bar(10, 4)
            .tips((0..28).map(|cell| seconds(20 + 10 * cell)));
        screen = labeled(screen, 13, tr!("kermis.global.widgets.name"), tr!("kermis.global.widgets.name_tip"));
        screen = screen
            .field(CONTROLS, 13, 160, "name", say(&tr!("kermis.global.widgets.name")), name, 32)
            .tooltip(say(&tr!("kermis.global.widgets.name_tip")));
        // A read-only value: text in a dimmer colour, and icons.
        screen = Self::label(screen, 15, &say(&tr!("kermis.global.widgets.players")), None);
        screen = screen.colored(CONTROLS, 15, "3 / 8", Color::Gray);
        for heart in 0..8u16 {
            let icon = if heart < 3 { Icon::Heart } else { Icon::EmptyHeart };
            screen = screen.icon(CONTROLS + 30 + heart * Icon::ADVANCE as u16, 15, icon);
        }
        screen = screen.colored(0, 17, say(&tr!("kermis.global.widgets.next_round")), Color::Gold);
        screen = labeled(screen, 19, tr!("kermis.global.widgets.speed"), tr!("kermis.global.widgets.speed_tip"));
        screen.segmented(
            CONTROLS,
            19,
            "speed",
            say(&tr!("kermis.global.widgets.speed")),
            speeds().map(|speed| say(&speed)),
            self.speed,
        )
    }

    fn second_page(&self, screen: Screen, say: &dyn Fn(&Text) -> String) -> Screen {
        let labeled = |screen, row, name: Text, tip: Text| Self::label(screen, row, &say(&name), Some(say(&tip)));
        let mut screen = screen.colored(0, 1, say(&tr!("kermis.global.widgets.more")), Color::Gold);
        screen = labeled(screen, 3, tr!("kermis.global.widgets.theme"), tr!("kermis.global.widgets.theme_tip"));
        screen = screen.segmented(
            CONTROLS,
            3,
            "theme",
            say(&tr!("kermis.global.widgets.theme")),
            themes().map(|theme| say(&theme)),
            self.theme,
        );
        screen = labeled(screen, 5, tr!("kermis.global.widgets.distance"), tr!("kermis.global.widgets.distance_tip"));
        screen = screen.cells(
            CONTROLS,
            5,
            "distance",
            say(&tr!("kermis.global.widgets.distance")),
            1..=40,
            self.distance,
            4,
            self.distance.to_string(),
        );
        screen = labeled(screen, 7, tr!("kermis.global.widgets.height"), tr!("kermis.global.widgets.height_tip"));
        screen = screen
            .stepper(
                CONTROLS,
                7,
                "height",
                say(&tr!("kermis.global.widgets.height")),
                0..=1000,
                1,
                self.height,
                self.height.to_string(),
            )
            .bar(10, 3);
        screen = screen.colored(0, 9, say(&tr!("kermis.global.widgets.hit_test")), Color::Gold);
        for (at, cell) in TEST_CELLS.into_iter().enumerate() {
            let row = 11 + 2 * at as u8;
            let label = format!("{cell} px");
            screen = Self::label(screen, row, &label, None);
            let id = format!("bar{}", at + 1);
            let tips = (1..=TEST_COUNT).map(|n| say(&tr!("kermis.global.widgets.cell", cell = n as u64)));
            screen = screen
                .cells(CONTROLS, row, id, label.clone(), 1..=TEST_COUNT, self.test[at], cell, self.test[at].to_string())
                .tips(tips);
        }
        let clicked = match self.clicked {
            Some((at, cell)) => {
                say(&tr!("kermis.global.widgets.clicked", width = u64::from(TEST_CELLS[at]), cell = cell.max(0) as u64))
            }
            None => say(&tr!("kermis.global.widgets.test_tip")),
        };
        screen.colored(0, 19, clicked, Color::Gray)
    }
}

/// Every player's showcase, by player.
pub(crate) type Showcases = BTreeMap<PlayerId, Showcase>;

#[cfg(test)]
mod tests {
    use super::*;
    use kermis_lang::Lang;

    use crate::core_strings;

    fn english(showcase: &Showcase) -> Screen {
        let strings = core_strings();
        showcase.screen(&|text: &Text| strings.text(Lang::En, text))
    }

    /// Every key the showcase says is in every language's file, and every
    /// word it lays out has a known width, so nothing is a question mark.
    #[test]
    fn every_word_of_both_pages_is_written_and_measurable() {
        let strings = core_strings();
        for lang in Lang::all() {
            for page in 1..=PAGES {
                let showcase = Showcase { page, clicked: Some((1, 7)), ..Showcase::default() };
                let screen = showcase.screen(&|text: &Text| {
                    if let Some(key) = text.key() {
                        assert!(strings.has(lang, key), "{} has no {key}", lang.code());
                    }
                    strings.text(lang, text)
                });
                for element in &screen.elements {
                    if let crate::Element::Text { text, .. } = element {
                        assert!(text_width(text, false).is_some(), "{text:?}");
                    }
                    if let crate::Element::Info { x, .. } = element {
                        assert!(x + 8 < CONTROLS, "a label runs into its widget in {}", lang.code());
                    }
                    if element.id().is_some() && element.width().is_some() {
                        let right = u32::from(element.x()) + u32::from(element.width().unwrap_or(0));
                        assert!(right <= u32::from(WIDTH), "{:?} past the edge in {}", element.id(), lang.code());
                    }
                }
            }
        }
    }

    #[test]
    fn a_click_changes_its_value_and_the_pages_turn_round() {
        let mut showcase = Showcase::default();
        showcase.apply("lives", &Pick::Number(7));
        showcase.apply("blocks", &Pick::Member { index: 1, on: true });
        showcase.apply("name", &Pick::Text("Spleef night".into()));
        showcase.apply("mode", &Pick::Option(2));
        assert_eq!((showcase.lives, showcase.blocks[1], showcase.mode), (7, true, 2));
        assert_eq!(showcase.name.as_deref(), Some("Spleef night"));
        showcase.apply("next", &Pick::Press);
        assert_eq!(showcase.page, 2);
        showcase.apply("bar2", &Pick::Number(9));
        assert_eq!((showcase.test[1], showcase.clicked), (9, Some((1, 9))));
        showcase.apply("next", &Pick::Press);
        assert_eq!(showcase.page, 1);
        showcase.apply("prev", &Pick::Press);
        assert_eq!(showcase.page, 2);
        // The wrong kind of pick changes nothing.
        let before = showcase.clone();
        showcase.apply("lives", &Pick::Option(1));
        assert_eq!(showcase, before);
        assert_eq!(english(&showcase).id, SCREEN);
    }

    /// `/widgets` is the SDK's, beside `/menu`: it opens the showcase, a
    /// pick changes its value and the page turns; a room without settings
    /// has no `/widgets`.
    #[test]
    fn the_showcase_opens_beside_the_menu_and_answers_its_own_clicks() {
        let (mut t, _) = crate::settings_tests::game();
        let alice = t.join("Alice");
        t.run_ticks(1);
        assert!(t.command(alice, COMMAND));
        t.run_ticks(1);
        let lives = |t: &crate::testing::TestRoom| {
            t.host.screens[&alice].elements.iter().find_map(|element| match element {
                crate::Element::Cells { id, value, .. } if id == "lives" => Some(*value),
                _ => None,
            })
        };
        assert_eq!(t.host.screens[&alice].id, SCREEN);
        assert_eq!(lives(&t), Some(3));
        assert!(t.pick_screen(alice, SCREEN, "lives", Pick::Number(7)));
        assert!(!t.pick_screen(alice, SCREEN, "lives", Pick::Number(11)), "off the range");
        t.run_ticks(1);
        assert_eq!(lives(&t), Some(7));
        assert!(t.click_screen(alice, SCREEN, Some("next")));
        t.run_ticks(1);
        assert_eq!(lives(&t), None, "the second page");

        let has = |game: &crate::Game| game.commands().iter().any(|command| command.name == COMMAND);
        let mut directed = crate::Game::new(
            |g| {
                g.id("test");
            },
            0,
        );
        assert!(has(&directed));
        directed.without_showcase();
        assert!(!has(&directed) && directed.commands().iter().any(|command| command.name == "menu"));

        let bare = crate::Game::new(|_| {}, 0);
        assert!(bare.commands().iter().all(|command| command.name != COMMAND));
    }
}
