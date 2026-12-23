//! Commands, menus and late joins on the in-memory host. Tick numbers are
//! [`Room::tick`]'s: the first tick is 0.

use std::cell::RefCell;
use std::rc::Rc;

use crate::testing::{Call, TestRoom};
use crate::{
    Audience, CommandEvent, Event, Game, GameSetup, LateJoin, Lobby, Menu, MenuChoice, Next, NoTimer, Perm, Phase,
    PlayerId, Room, RoomEvent, Secs, Ticks,
};

type Heard = Rc<RefCell<Vec<Event<NoTimer>>>>;

/// The game's phase: remembers what it heard, shows everybody the menu
/// [`pick`] on entering if `ask`, and answers two commands — `/next` goes
/// on to a fresh `Play` that asks nothing, `/restart` back to the lobby.
struct Play {
    heard: Heard,
    ask: bool,
}

fn pick() -> Menu {
    Menu::new("pick", "Pick a colour").option("red", "Red").option("blue", "Blue")
}

impl Phase for Play {
    type Timer = NoTimer;

    fn enter(&mut self, room: &mut Room) {
        if self.ask {
            for player in room.players() {
                room.menu(player, pick());
            }
        }
    }

    fn handle(&mut self, _room: &mut Room, event: Event<NoTimer>) -> Next {
        let next = match &event {
            Event::Command(command) if command.name == "next" => {
                Next::to(Play { heard: self.heard.clone(), ask: false })
            }
            Event::Command(command) if command.name == "restart" => Next::restart(),
            _ => Next::Stay,
        };
        self.heard.borrow_mut().push(event);
        next
    }
}

/// A game of `min..=8` players whose lobby counts down `countdown`, with
/// the SDK's `start` for the owner and the test's own commands for all.
fn game(min: u32, countdown: Ticks, late_join: LateJoin, ask: bool) -> (TestRoom, Heard) {
    let heard = Heard::default();
    let in_game = heard.clone();
    let t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(Lobby { min_players: min, max_players: 8, countdown });
        g.late_join(late_join);
        g.command("start", "Start early", Perm::Owner);
        g.command("next", "Next phase", Perm::Everyone);
        g.command("restart", "Back to the lobby", Perm::Everyone);
        g.on_start(move |_room| Next::to(Play { heard: in_game.clone(), ask }));
    });
    (t, heard)
}

/// A game already in `Play` with Alice (the owner) and Bob.
fn playing(late_join: LateJoin, ask: bool) -> (TestRoom, Heard, PlayerId, PlayerId) {
    let (mut t, heard) = game(2, Ticks(1), late_join, ask);
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    assert!(t.run_until_phase("Play", 10).is_some());
    (t, heard, alice, bob)
}

fn said_to(t: &TestRoom, player: PlayerId) -> Vec<String> {
    t.messages().into_iter().filter(|(_, to, _)| *to == Audience::Player(player)).map(|(_, _, text)| text).collect()
}

fn calls(t: &TestRoom, wanted: impl Fn(&Call) -> bool) -> Vec<Call> {
    t.host.calls.iter().map(|(_, call)| call.clone()).filter(|call| wanted(call)).collect()
}

// --- Commands -----------------------------------------------------------------

#[test]
fn the_owners_start_cuts_the_countdown_and_nobody_elses_does() {
    let (mut t, heard) = game(2, Secs(60), LateJoin::default(), false);
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");

    assert!(t.command(bob, "start"));
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert_eq!(said_to(&t, bob), ["Only the room's owner can use /start."]);

    assert!(t.command(alice, "start"));
    t.run_ticks(1);
    assert_eq!(t.phase(), "Play");
    assert!(t.messages().iter().any(|(_, to, text)| *to == Audience::All && text == "Alice started the game"));
    // The SDK took `start`; the game's phase heard nothing of either.
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}

#[test]
fn start_never_starts_below_the_minimum() {
    let (mut t, _) = game(2, Secs(60), LateJoin::default(), false);
    let alice = t.join("Alice");
    t.run_ticks(1);
    assert!(t.command(alice, "start"));
    t.run_ticks(1);
    assert_eq!(t.phase(), "Lobby");
    assert_eq!(said_to(&t, alice), ["Can't start: 1 more player needed"]);
}

#[test]
fn the_owner_role_and_start_pass_on_with_the_owner() {
    let (mut t, _) = game(2, Secs(60), LateJoin::default(), false);
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    let _carol = t.join("Carol");
    t.run_ticks(1);
    t.leave(alice);
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert!(t.command(bob, "start"));
    t.run_ticks(1);
    assert_eq!(t.phase(), "Play");
}

#[test]
fn an_undeclared_command_never_reaches_the_game() {
    // `start` is the SDK's, but only once declared: without it the host
    // answers the player itself and queues nothing.
    let lobby = |min_players| Lobby { min_players, max_players: 8, countdown: Secs(60) };
    let mut t = TestRoom::new(move |g: &mut GameSetup| g.lobby(lobby(2)));
    let alice = t.join("Alice");
    t.join("Bob");
    t.run_ticks(1);
    assert!(!t.command(alice, "start"));

    // And if a host reported one anyway, the SDK drops it with a warning.
    let mut game = Game::new(move |g: &mut GameSetup| g.lobby(lobby(1)), 0);
    let mut host = crate::testing::FakeHost::default();
    let alice = PlayerId::from_raw(1);
    host.players.insert(alice, ("Alice".to_string(), crate::testing::SPAWN));
    game.tick(&mut host, &[RoomEvent::Join(alice)]);
    assert_eq!(game.phase_name(), "Countdown");
    let start = CommandEvent { player: alice, name: "start".to_string(), args: String::new() };
    game.tick(&mut host, &[RoomEvent::Command(start)]);
    assert_eq!(game.phase_name(), "Countdown");
    assert!(host.calls.iter().any(|(_, call)| matches!(call, Call::Warn(text) if text.contains("never declared"))));
}

#[test]
fn a_command_reaches_the_phase_with_its_arguments() {
    let (mut t, heard, _alice, bob) = playing(LateJoin::default(), false);
    assert!(t.command(bob, "next   red  blue "));
    t.run_ticks(1);
    let heard = heard.borrow();
    let Some(Event::Command(command)) = heard.last() else { panic!("{heard:?}") };
    assert_eq!((command.player, command.name.as_str(), command.args.as_str()), (bob, "next", "red  blue"));
    assert_eq!(command.words().collect::<Vec<_>>(), ["red", "blue"]);
}

// --- Menus --------------------------------------------------------------------

#[test]
fn a_menu_is_answered_once_with_what_it_offered() {
    let (mut t, heard, alice, bob) = playing(LateJoin::default(), true);
    assert_eq!(
        calls(&t, |call| matches!(call, Call::Menu(..))),
        [Call::Menu(alice, pick().into()), Call::Menu(bob, pick().into())]
    );

    // Only what was offered, only for the menu that is open.
    assert!(!t.answer_menu(alice, "pick", Some("green")));
    assert!(!t.answer_menu(alice, "other", Some("red")));
    assert!(t.answer_menu(alice, "pick", Some("red")));
    // Answered is closed: the same answer again is nobody's.
    assert!(!t.answer_menu(alice, "pick", Some("red")));
    // Escape (or Close) closes it with no choice.
    assert!(t.answer_menu(bob, "pick", None));
    t.run_ticks(1);

    let choices: Vec<_> = heard
        .borrow()
        .iter()
        .filter_map(|event| match event {
            Event::MenuChoice(choice) => Some(choice.clone()),
            _ => None,
        })
        .collect();
    let menu = "pick".to_string();
    assert_eq!(
        choices,
        [
            MenuChoice { player: alice, menu: menu.clone(), choice: Some("red".to_string()) },
            MenuChoice { player: bob, menu, choice: None },
        ]
    );
}

#[test]
fn a_phase_change_closes_open_menus_and_drops_their_answers() {
    let (mut t, heard, alice, bob) = playing(LateJoin::default(), true);
    // In one tick: Alice moves the game on, then Bob answers the menu the
    // old phase showed. The host had it open; the new phase never asked.
    assert!(t.command(alice, "next"));
    assert!(t.answer_menu(bob, "pick", Some("blue")));
    t.run_ticks(1);
    assert_eq!(calls(&t, |call| matches!(call, Call::CloseMenu(_))), [Call::CloseMenu(alice), Call::CloseMenu(bob)]);
    assert!(!heard.borrow().iter().any(|event| matches!(event, Event::MenuChoice(_))), "{:?}", heard.borrow());
    // Alice's menu is gone on the host too.
    assert!(!t.answer_menu(alice, "pick", Some("red")));
}

// --- Late join ----------------------------------------------------------------

#[test]
fn a_late_joiner_spectates_by_default_and_plays_after_the_lobby() {
    let (mut t, heard, alice, _bob) = playing(LateJoin::default(), false);
    let carol = t.join("Carol");
    t.run_ticks(1);
    assert_eq!(t.spectators(), [carol]);
    assert!(t.host.spectators.contains(&carol));
    assert!(!heard.borrow().iter().any(|event| matches!(event, Event::Join(_))));
    assert_eq!(t.game.owner(), Some(alice));

    assert!(t.command(carol, "restart"));
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert!(t.spectators().is_empty());
    assert!(!t.host.spectators.contains(&carol));
}

#[test]
fn a_denied_late_joiner_is_sent_home_and_never_counted() {
    let (mut t, heard, _alice, _bob) = playing(LateJoin::Deny, false);
    let carol = t.join("Carol");
    t.run_ticks(2);
    assert_eq!(
        calls(&t, |call| matches!(call, Call::SendHome(..))),
        [Call::SendHome(carol, "This game has already started.".to_string())]
    );
    assert!(!t.game.players().contains(&carol));
    // Neither the join nor the leave that follows reached the phase.
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}

#[test]
fn a_late_joiner_the_game_lets_join_is_announced_to_the_phase() {
    let (mut t, heard, _alice, _bob) = playing(LateJoin::Join, false);
    let carol = t.join("Carol");
    t.run_ticks(1);
    assert_eq!(*heard.borrow(), [Event::Join(carol)]);
    assert!(t.game.players().contains(&carol));
    assert!(t.spectators().is_empty());
}

#[test]
fn in_the_lobby_every_late_join_rule_lets_players_in() {
    for late_join in [LateJoin::Spectate, LateJoin::Deny, LateJoin::Join] {
        let (mut t, _) = game(3, Secs(60), late_join, false);
        let alice = t.join("Alice");
        let bob = t.join("Bob");
        t.run_ticks(1);
        assert_eq!(t.game.players(), [alice, bob], "{late_join:?}");
        assert!(t.spectators().is_empty());
        assert!(calls(&t, |call| matches!(call, Call::SendHome(..))).is_empty());
    }
}
