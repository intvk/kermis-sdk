//! Screens on the in-memory host: clicks reach the phase that showed the
//! screen and leave it open, a close closes it, and a phase change or a
//! menu takes it down.

use std::cell::RefCell;
use std::rc::Rc;

use crate::Lang;
use crate::testing::{Call, TestRoom};
use crate::{Event, GameSetup, Lobby, Menu, Next, NoTimer, Perm, Phase, PlayerId, Room, Screen, ScreenClick, Ticks};

type Heard = Rc<RefCell<Vec<ScreenClick>>>;

/// A counter screen showing `count`.
fn counter(count: i32) -> Screen {
    Screen::new("counter", "Counter", 100, 5)
        .panel(0, 0, 100, 5)
        .text(8, 1, format!("Count: {count}"))
        .button(8, 3, 20, "minus", "-")
        .button(72, 3, 20, "plus", "+")
}

/// Shows everybody the counter on entering if `show`, counts the clicks
/// and redraws; `/next` goes on to a fresh `Count` that shows nothing,
/// `/menu` shows a menu instead.
struct Count {
    heard: Heard,
    count: i32,
    show: bool,
}

impl Phase for Count {
    type Timer = NoTimer;

    fn enter(&mut self, room: &mut Room) {
        if !self.show {
            return;
        }
        for player in room.players() {
            room.screen(player, counter(self.count));
        }
    }

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        match event {
            Event::ScreenClick(click) => {
                match click.element.as_deref() {
                    Some("plus") => self.count += 1,
                    Some("minus") => self.count -= 1,
                    _ => {}
                }
                if click.element.is_some() {
                    room.screen(click.player, counter(self.count));
                }
                self.heard.borrow_mut().push(click);
            }
            Event::Command(command) if command.name == "next" => {
                return Next::to(Count { heard: self.heard.clone(), count: 0, show: false });
            }
            Event::Command(command) if command.name == "menu" => {
                room.menu(command.player, Menu::new("m", "M").option("a", "A"));
            }
            _ => {}
        }
        Next::Stay
    }
}

fn playing() -> (TestRoom, Heard, PlayerId) {
    let heard = Heard::default();
    let in_game = heard.clone();
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(1) });
        g.command("next", "Next phase", Perm::Everyone);
        g.command("menu", "A menu", Perm::Everyone);
        g.on_start(move |_room| Next::to(Count { heard: in_game.clone(), count: 0, show: true }));
    });
    let alice = t.join("Alice");
    assert!(t.run_until_phase("Count", 10).is_some());
    (t, heard, alice)
}

fn shown(t: &TestRoom) -> Vec<Screen> {
    t.host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::Screen(_, screen) => Some(screen.get(Lang::En).clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_click_reaches_the_phase_and_the_screen_stays_open_until_closed() {
    let (mut t, heard, alice) = playing();
    assert_eq!(shown(&t), [counter(0)]);
    assert!(t.click_screen(alice, "counter", Some("plus")));
    t.run_ticks(1);
    assert!(t.click_screen(alice, "counter", Some("plus")));
    t.run_ticks(1);
    assert_eq!(shown(&t), [counter(0), counter(1), counter(2)], "redrawn after each click");
    // Not on it: the host never queues it.
    assert!(!t.click_screen(alice, "counter", Some("reset")));
    assert!(!t.click_screen(alice, "other", Some("plus")));
    // Closed: the phase hears it once, and the screen takes no more clicks.
    assert!(t.click_screen(alice, "counter", None));
    t.run_ticks(1);
    assert!(!t.click_screen(alice, "counter", Some("plus")));
    let clicks: Vec<Option<String>> = heard.borrow().iter().map(|click| click.element.clone()).collect();
    assert_eq!(clicks, [Some("plus".to_string()), Some("plus".to_string()), None]);
}

#[test]
fn a_phase_change_closes_the_screen_and_drops_its_clicks() {
    let (mut t, heard, alice) = playing();
    // In one tick: Alice moves the game on, then clicks the old screen. The
    // host had it open; the new phase never showed it. (Had the new phase
    // shown a screen of the same id, the click would be its: a screen is
    // known by its id.)
    assert!(t.command(alice, "next"));
    assert!(t.click_screen(alice, "counter", Some("plus")));
    t.run_ticks(1);
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
    let closes = t.host.calls.iter().filter(|(_, call)| *call == Call::CloseScreen(alice)).count();
    assert_eq!(closes, 1);
    assert!(t.host.screens.is_empty());
}

#[test]
fn a_menu_takes_the_screens_place() {
    let (mut t, heard, alice) = playing();
    assert!(t.command(alice, "menu"));
    t.run_ticks(1);
    assert!(t.host.screens.is_empty(), "the client shows one dialog");
    assert!(!t.click_screen(alice, "counter", Some("plus")));
    assert!(heard.borrow().is_empty());
}
