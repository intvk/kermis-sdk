//! The phase machine on the in-memory host: lobby, timers, Script, Ending,
//! owner. Tick numbers are [`Room::tick`]'s: the first tick is 0.

use std::cell::RefCell;
use std::rc::Rc;

use crate::Lang;
use crate::testing::{Call, TestRoom};
use crate::{
    Audience, Color, CountdownStyle, Ending, Event, GameSetup, Lobby, Next, NoTimer, Phase, PlayerId, Room, Script,
    Secs, Sound, Ticks,
};

/// A phase that stays forever and remembers what it heard.
#[derive(Default)]
struct Started {
    heard: Rc<RefCell<Vec<Event<NoTimer>>>>,
}

impl Phase for Started {
    type Timer = NoTimer;

    fn handle(&mut self, _room: &mut Room, event: Event<NoTimer>) -> Next {
        self.heard.borrow_mut().push(event);
        Next::Stay
    }
}

fn lobby(min_players: u32, max_players: u32, countdown: Ticks) -> Lobby {
    Lobby { min_players, max_players, countdown }
}

/// A game whose countdown starts [`Started`].
fn starts(lobby_settings: Lobby) -> impl FnOnce(&mut GameSetup) {
    move |g: &mut GameSetup| {
        g.lobby(lobby_settings);
        g.on_start(|_room| Next::to(Started::default()));
    }
}

fn actionbars(t: &TestRoom) -> Vec<String> {
    t.host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::Actionbar(Audience::All, text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn messages(t: &TestRoom) -> Vec<String> {
    t.messages().into_iter().filter(|(_, to, _)| *to == Audience::All).map(|(_, _, text)| text).collect()
}

// --- Lobby and countdown ------------------------------------------------------

#[test]
fn the_lobby_waits_for_the_minimum_then_counts_down_exactly() {
    let mut t = TestRoom::new(starts(lobby(2, 4, Ticks(40))));
    t.join("Alice");
    t.run_ticks(10);
    assert_eq!(t.phase(), "Lobby");
    // The worst reason the game cannot start yet, then the head count.
    assert!(actionbars(&t).contains(&"1 more player needed (1/4)".to_string()), "{:?}", actionbars(&t));
    assert_eq!(t.game.lacks(), Some(1));

    t.join("Bob");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert_eq!(t.game.lacks(), Some(0));
    let (_, _, came) = t.notices().pop().expect("a notice");
    assert_eq!(came.without_pack.as_str(), "Bob joined (2/4)");
    assert_eq!(actionbars(&t).last().map(String::as_str), Some("Starting in 2 s (2/4)"));
    // Counted from the tick Bob joined: forty ticks later, not one sooner.
    assert_eq!(t.run_until_phase("Started", 100), Some(40));
    assert_eq!(t.game.lacks(), None);
}

#[test]
fn the_countdown_is_cancelled_below_the_minimum() {
    let mut t = TestRoom::new(starts(lobby(2, 4, Ticks(40))));
    t.join("Alice");
    let bob = t.join("Bob");
    t.run_ticks(20);
    assert_eq!(t.phase(), "Countdown");
    t.leave(bob);
    t.run_ticks(1);
    assert_eq!(t.phase(), "Lobby");
    assert!(!messages(&t).iter().any(|line| line.contains("cancelled")), "the action bar says why: {:?}", messages(&t));
    // Its timer went with it.
    assert_eq!(t.run_until_phase("Started", 200), None);
}

#[test]
fn a_full_lobby_cuts_the_countdown_to_five_seconds() {
    let mut t = TestRoom::new(starts(lobby(2, 3, Secs(20))));
    t.join("Alice");
    t.join("Bob");
    t.run_ticks(10);
    t.join("Carol");
    t.run_ticks(1);
    assert_eq!(t.run_until_phase("Started", 1000), Some(Secs(5).0 as u64));

    // Full from the start: five seconds from the first tick.
    let mut t = TestRoom::new(starts(lobby(2, 3, Secs(20))));
    for name in ["Alice", "Bob", "Carol"] {
        t.join(name);
    }
    t.run_ticks(1);
    assert_eq!(t.run_until_phase("Started", 1000), Some(Secs(5).0 as u64));

    // A countdown already shorter than that is not lengthened.
    let mut t = TestRoom::new(starts(lobby(2, 2, Ticks(30))));
    t.join("Alice");
    t.join("Bob");
    t.run_ticks(1);
    assert_eq!(t.run_until_phase("Started", 1000), Some(30));
}

// --- The pre-start check in the lobby ------------------------------------------

/// A two-team game, each player picking, a two-second countdown, `/start`
/// for everybody (so a second player's `/start` is their own), and
/// `/rematch` to end with one.
fn two_teams() -> TestRoom {
    TestRoom::new(|g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", r#"{ "kermis.game.test.title": "Test", "kermis.game.test.preset.classic": "Classic" }"#)]);
        g.lobby(lobby(2, 8, Secs(2)));
        g.start_command(crate::Perm::Everyone);
        g.command("rematch", "End with a rematch", crate::Perm::Everyone);
        g.teams(crate::TeamSupport::Teams(2..=2));
        g.on_start(|_room| Next::to(Rematching));
    })
}

/// A game's phase that ends with a rematch on `/rematch`.
struct Rematching;

impl Phase for Rematching {
    type Timer = NoTimer;

    fn handle(&mut self, _room: &mut Room, event: Event<NoTimer>) -> Next {
        match event {
            Event::Command(command) if command.name == "rematch" => {
                Next::end(Ending::none("Draw").lasting(Ticks(1)).rematch())
            }
            _ => Next::Stay,
        }
    }
}

/// Alice and Carol red, Bob and Dave blue, in the countdown.
fn four_in_two_teams() -> (TestRoom, [PlayerId; 4]) {
    let mut t = two_teams();
    let all = [t.join("Alice"), t.join("Bob"), t.join("Carol"), t.join("Dave")];
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    (t, all)
}

/// What `player` was told since `from` calls.
fn told_since(t: &TestRoom, player: PlayerId, from: usize) -> Vec<String> {
    crate::settings_tests::told(t, player, from)
}

/// The seconds the action bar last said, and the Warning before them.
fn counting(t: &TestRoom) -> String {
    actionbars(t).last().cloned().expect("a line")
}

/// A Warning makes the countdown the long one, with the reason beside the
/// seconds, and the game starts at its end with nobody pressing anything. Put
/// right, it is the usual one again; and a Failure ends it.
#[test]
fn a_warning_makes_the_countdown_longer() {
    let (mut t, [_, _, carol, _]) = four_in_two_teams();
    t.command(carol, "team 2");
    // Within the second the countdown checks again.
    t.run_ticks(20);
    assert_eq!((t.phase(), counting(&t)), ("Countdown", "Uneven teams: 3 against 1. Starting in 30 s (4/8)".into()));
    // Even again: no longer than usual from here.
    t.command(carol, "team 1");
    t.run_ticks(20);
    assert_eq!((t.phase(), counting(&t)), ("Countdown", "Starting in 2 s (4/8)".into()));

    // Uneven once more: the whole of it again, to its end.
    t.command(carol, "team 2");
    t.run_ticks(20);
    assert_eq!(counting(&t), "Uneven teams: 3 against 1. Starting in 30 s (4/8)");
    t.run_ticks(u64::from(crate::lobby::WARNED_COUNTDOWN.0) - 20);
    assert_eq!(t.phase(), "Countdown", "not before its time");
    t.run_ticks(20);
    assert_eq!(t.phase(), "Rematching");

    // Nobody to play against: back to the lobby.
    let (mut t, [_, bob, _, dave]) = four_in_two_teams();
    t.command(bob, "team 1");
    t.command(dave, "team 1");
    t.run_ticks(20);
    assert_eq!(t.phase(), "Lobby");
    assert_eq!(counting(&t), "Players needed on at least two teams (4/8)");
}

/// `/start` on each level: a Success starts at once; a Failure says why
/// not; a Warning lists the warnings and starts on a second `/start` from
/// the same player within ten seconds, and not after.
#[test]
fn start_starts_on_a_success_asks_twice_on_a_warning_and_never_on_a_failure() {
    // Success: during the countdown, at once.
    let (mut t, [alice, ..]) = four_in_two_teams();
    t.command(alice, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Rematching");

    // Failure: everybody on red.
    let (mut t, [alice, bob, _, dave]) = four_in_two_teams();
    t.command(bob, "team 1");
    t.command(dave, "team 1");
    t.run_ticks(1);
    let from = t.host.calls.len();
    t.command(alice, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Lobby");
    assert_eq!(told_since(&t, alice, from), ["Can't start: Players needed on at least two teams"]);

    // Warning: three against one.
    let (mut t, [alice, bob, carol, _]) = four_in_two_teams();
    t.command(carol, "team 2");
    t.run_ticks(20);
    assert_eq!(t.phase(), "Countdown");
    let from = t.host.calls.len();
    t.command(alice, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert_eq!(
        told_since(&t, alice, from),
        ["Warning: Uneven teams: 3 against 1", "Send /start again within 10 s to start anyway."]
    );
    // Bob's `/start` is his first: it asks him, and starts nothing.
    let from = t.host.calls.len();
    t.command(bob, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert_eq!(told_since(&t, bob, from).len(), 2);
    // Alice's window ran out: asked again, not started.
    t.run_ticks(Secs(10).0 as u64);
    let from = t.host.calls.len();
    t.command(alice, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert_eq!(told_since(&t, alice, from).len(), 2, "asked again");
    // Within the new window: started, and everybody hears who did.
    t.run_ticks(Secs(9).0 as u64);
    t.command(alice, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Rematching");
    assert_eq!(messages(&t).last().map(String::as_str), Some("Alice started the game"));
}

/// A `/start` on a check that dropped since the last second is answered by
/// the check as it is now: a second one starts.
#[test]
fn start_in_the_countdown_checks_again_first() {
    let (mut t, [alice, _, carol, _]) = four_in_two_teams();
    t.command(carol, "team 2");
    t.command(alice, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert!(!messages(&t).iter().any(|line| line.contains("cancelled")), "the action bar says why: {:?}", messages(&t));
    t.command(alice, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Rematching");
}

/// A rematch starts only on a Success: on a Warning it goes back to the
/// lobby, which counts down longer.
#[test]
fn a_rematch_on_a_warning_goes_back_to_the_lobby() {
    let (mut t, [alice, _, carol, _]) = four_in_two_teams();
    t.command(alice, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Rematching");
    // For the next game: three against one.
    t.command(carol, "team 2");
    t.command(alice, "rematch");
    t.run_ticks(5);
    assert_eq!((t.phase(), counting(&t)), ("Countdown", "Uneven teams: 3 against 1. Starting in 30 s (4/8)".into()));
}

// --- Timers -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tag {
    Once,
    Every,
    Cancelled,
}

/// Sets three timers on entry and writes down when each fires.
struct Clock {
    fired: Rc<RefCell<Vec<(u64, Tag)>>>,
}

impl Phase for Clock {
    type Timer = Tag;

    fn enter(&mut self, room: &mut Room) {
        room.after(Ticks(5), Tag::Once);
        room.every(Ticks(3), Tag::Every);
        let cancelled = room.after(Ticks(4), Tag::Cancelled);
        room.cancel_timer(cancelled);
    }

    fn handle(&mut self, room: &mut Room, event: Event<Tag>) -> Next {
        if let Event::Timer(tag) = event {
            self.fired.borrow_mut().push((room.tick(), tag));
        }
        Next::Stay
    }
}

#[test]
fn after_fires_once_every_repeats_and_cancel_stops() {
    let fired = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&fired);
    // One player and no countdown: the game starts in tick 0.
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(lobby(1, 8, Ticks(0)));
        g.on_start(move |_| Next::to(Clock { fired: Rc::clone(&log) }));
    });
    t.join("Alice");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Clock");
    t.run_ticks(10);
    assert_eq!(*fired.borrow(), vec![(3, Tag::Every), (5, Tag::Once), (6, Tag::Every), (9, Tag::Every)]);
}

/// Repeats a timer, and on its first firing moves on to [`Listener`], which
/// has the same timer type: a timer that survived the move would reach it.
struct Leaving {
    heard: Rc<RefCell<Vec<Tag>>>,
}

impl Phase for Leaving {
    type Timer = Tag;

    fn enter(&mut self, room: &mut Room) {
        room.every(Ticks(1), Tag::Every);
        room.after(Ticks(3), Tag::Once);
    }

    fn handle(&mut self, _room: &mut Room, _event: Event<Tag>) -> Next {
        Next::to(Listener { heard: Rc::clone(&self.heard) })
    }
}

struct Listener {
    heard: Rc<RefCell<Vec<Tag>>>,
}

impl Phase for Listener {
    type Timer = Tag;

    fn handle(&mut self, _room: &mut Room, event: Event<Tag>) -> Next {
        if let Event::Timer(tag) = event {
            self.heard.borrow_mut().push(tag);
        }
        Next::Stay
    }
}

#[test]
fn moving_on_drops_the_old_phases_timers() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(lobby(1, 8, Ticks(0)));
        g.on_start(move |_| Next::to(Leaving { heard: Rc::clone(&log) }));
    });
    t.join("Alice");
    t.run_ticks(20);
    assert_eq!(t.phase(), "Listener");
    assert_eq!(*heard.borrow(), Vec::<Tag>::new());
}

/// Sets a timer of a type that is not its own.
struct WrongTimer;

impl Phase for WrongTimer {
    type Timer = Tag;

    fn enter(&mut self, room: &mut Room) {
        room.after(Ticks(1), 7u8);
    }

    fn handle(&mut self, _room: &mut Room, _event: Event<Tag>) -> Next {
        Next::Stay
    }
}

#[test]
fn a_timer_of_another_type_is_refused_with_a_warning() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(1, 8, Ticks(0)));
        g.on_start(|_| Next::to(WrongTimer));
    });
    t.join("Alice");
    t.run_ticks(5);
    let warnings = t.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("u8"), "{warnings:?}");
}

// --- Script -------------------------------------------------------------------

#[test]
fn a_script_runs_its_steps_in_order_on_time() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(1, 8, Ticks(0)));
        g.on_start(|_| {
            Next::to(
                Script::new()
                    .freeze_players()
                    .title("Ready")
                    .wait(Ticks(5))
                    .countdown(2)
                    .title("GO")
                    .unfreeze_players()
                    .then(|_| Next::to(Started::default())),
            )
        });
    });
    t.join("Alice");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Script");
    assert!(t.host.rules.freeze_players, "frozen from the first step");

    assert_eq!(t.run_until_phase("Started", 100), Some(45));
    assert_eq!(t.titles(), vec![(0, "Ready".to_string()), (45, "GO".to_string())]);
    let style = CountdownStyle::default();
    assert_eq!(t.countdowns(), [(5, 2, style), (25, 1, style)], "a number a second, in the Script's style");
    assert!(!t.host.rules.freeze_players);
    let ticks = t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Sound(..))).count();
    assert_eq!(ticks, 2, "one tick sound per number");
}

/// A quick countdown: a number every beat, and the players free its
/// release before the end, "1" still up; the step after the countdown
/// comes a beat after "1" as ever.
#[test]
fn a_countdown_keeps_its_beat_and_frees_the_players_early() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(1, 8, Ticks(0)));
        g.on_start(|_| {
            Next::to(
                Script::new()
                    .countdown_beat(Ticks(10))
                    .countdown_release(Ticks(3))
                    .freeze_players()
                    .countdown(3)
                    .unfreeze_players()
                    .then(|_| Next::to(Started::default())),
            )
        });
    });
    t.join("Alice");
    t.run_ticks(1);
    assert!(t.host.rules.freeze_players);
    t.run_ticks(26);
    assert!(t.host.rules.freeze_players, "still frozen 4 ticks before the end");
    t.run_ticks(1);
    assert!(!t.host.rules.freeze_players, "free 3 ticks before the end");
    assert_eq!(t.phase(), "Script");
    // 28 ticks run (0 to 27): the round is on at tick 30, a beat after "1".
    assert_eq!(t.run_until_phase("Started", 100), Some(3));
    let style = CountdownStyle::default();
    assert_eq!(t.countdowns(), [(0, 3, style), (10, 2, style), (20, 1, style)]);
}

/// A quiet countdown shows its numbers on the same beat and makes no sound
/// of its own: a sound after it is the Script's step, as ever.
#[test]
fn a_quiet_countdown_has_the_numbers_and_no_ticks() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(1, 8, Ticks(0)));
        g.on_start(|_| {
            Next::to(
                Script::new()
                    .quiet_countdown(2)
                    .sound(Sound::PLING)
                    .countdown(1)
                    .then(|_| Next::to(Started::default())),
            )
        });
    });
    t.join("Alice");
    assert_eq!(t.run_until_phase("Started", 100), Some(61));
    let style = CountdownStyle::default();
    assert_eq!(t.countdowns(), [(0, 2, style), (20, 1, style), (40, 1, style)], "a number a second");
    let sounds: Vec<(u64, &Sound)> = t
        .host
        .calls
        .iter()
        .filter_map(|(tick, call)| if let Call::Sound(_, sound) = call { Some((*tick, sound)) } else { None })
        .collect();
    assert_eq!(sounds, [(40, &Sound::PLING), (40, &Sound::TICK)], "no tick for the quiet numbers, one for the loud");
}

/// A style is named in lower case and found by its name in any case;
/// every style has its own name, and the slide is the default.
#[test]
fn a_countdown_style_is_found_by_its_name() {
    for style in CountdownStyle::ALL {
        assert_eq!(CountdownStyle::named(style.name()), Some(style));
        assert_eq!(CountdownStyle::named(&style.name().to_uppercase()), Some(style));
        assert_eq!(style.to_string(), style.name());
    }
    let mut names: Vec<&str> = CountdownStyle::ALL.iter().map(|style| style.name()).collect();
    names.dedup();
    assert_eq!(names, ["slide", "flip", "punch", "plain"]);
    assert_eq!(CountdownStyle::named("spin"), None);
    assert_eq!(CountdownStyle::default(), CountdownStyle::Slide);
}

#[test]
fn a_script_without_then_goes_back_to_the_lobby() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Secs(10)));
        g.on_start(|_| Next::to(Script::new().wait(Ticks(1)).broadcast("hi")));
    });
    t.join("Alice");
    t.join("Bob");
    t.run_until_phase("Script", 300).expect("started");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown", "back through the lobby, both still here");
}

// --- Ending and restart -------------------------------------------------------

#[test]
fn an_ending_shows_then_restarts_into_the_lobby() {
    let starts = Rc::new(RefCell::new(0));
    let counted = Rc::clone(&starts);
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Ticks(20)));
        g.on_start(move |_| {
            *counted.borrow_mut() += 1;
            Next::end(Ending::none("Draw").lasting(Ticks(10)))
        });
    });
    t.join("Alice");
    let bob = t.join("Bob");
    t.run_until_phase("Ending", 100).expect("ended");
    assert_eq!(t.titles().last().map(|(_, title)| title.as_str()), Some("Draw"));

    // Both still here: the restart goes straight on to the next countdown.
    assert_eq!(t.run_until_phase("Countdown", 100), Some(10));
    t.run_until_phase("Ending", 100).expect("a second game");
    assert_eq!(*starts.borrow(), 2);

    // One left: the restart waits in the lobby.
    t.leave(bob);
    assert_eq!(t.run_until_phase("Lobby", 100), Some(10));
    t.run_ticks(50);
    assert_eq!(t.phase(), "Lobby");
}

/// The action bar lines everybody was sent from tick `from` on, with the
/// tick of each.
fn actionbars_from(t: &TestRoom, from: u64) -> Vec<(u64, String)> {
    t.host
        .calls
        .iter()
        .filter_map(|(tick, call)| match call {
            Call::Actionbar(Audience::All, text) if *tick >= from => Some((*tick, text.clone())),
            _ => None,
        })
        .collect()
}

/// A game whose every start ends at once with a four-second Ending and a
/// rematch; `starts` counts the starts.
fn rematches(starts: &Rc<RefCell<u32>>) -> TestRoom {
    let counted = Rc::clone(starts);
    TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Ticks(20)));
        g.on_start(move |_| {
            *counted.borrow_mut() += 1;
            Next::end(Ending::none("Draw").lasting(Secs(4)).rematch())
        });
    })
}

/// A rematch counts the Ending's last three seconds down on the action
/// bar, a tick sound each, under the title it leaves alone, then starts the
/// next game at once: no lobby, no lobby countdown.
#[test]
fn a_rematch_counts_down_then_starts_the_next_game_without_the_lobby() {
    let starts = Rc::new(RefCell::new(0));
    let mut t = rematches(&starts);
    t.join("Alice");
    t.join("Bob");
    t.run_until_phase("Ending", 100).expect("ended");
    let ended = t.game.ticks() - 1;
    t.run_ticks(79);
    assert_eq!(*starts.borrow(), 1, "the Ending still shows");
    t.run_ticks(1);
    assert_eq!(*starts.borrow(), 2, "the next game, four seconds after the Ending came");
    assert_eq!(t.phase(), "Ending");
    assert_eq!(
        actionbars_from(&t, ended),
        [
            (ended + 20, "New game in 3".into()),
            (ended + 40, "New game in 2".into()),
            (ended + 60, "New game in 1".into())
        ],
        "no lobby's line in between"
    );
    let titles: Vec<(u64, String)> = t.titles().into_iter().filter(|(tick, _)| *tick >= ended).collect();
    assert_eq!(titles, [(ended, "Draw".into()), (ended + 80, "Draw".into())], "the countdown takes no title");
    assert!(t.countdowns().is_empty());
    let ticks = t
        .host
        .calls
        .iter()
        .filter(|(_, call)| matches!(call, Call::Sound(Audience::All, s) if *s == crate::Sound::TICK));
    assert_eq!(ticks.count(), 3);
}

/// With fewer than the lobby's minimum left, a rematch counts no further
/// and the game goes back to the lobby, as an Ending without one does.
#[test]
fn a_rematch_with_too_few_left_goes_back_to_the_lobby() {
    let starts = Rc::new(RefCell::new(0));
    let mut t = rematches(&starts);
    t.join("Alice");
    let bob = t.join("Bob");
    t.run_until_phase("Ending", 100).expect("ended");
    let ended = t.game.ticks() - 1;
    t.run_ticks(30);
    t.leave(bob);
    assert_eq!(t.run_until_phase("Lobby", 100), Some(50), "when the Ending is over");
    let lines: Vec<String> = actionbars_from(&t, ended).into_iter().map(|(_, text)| text).collect();
    assert_eq!(lines.first().map(String::as_str), Some("New game in 3"));
    assert!(!lines.iter().any(|line| line == "New game in 2" || line == "New game in 1"), "{lines:?}");
    t.run_ticks(100);
    assert_eq!((t.phase(), *starts.borrow()), ("Lobby", 1));
}

/// A phase that leaves behind all a game can: a team, a sidebar, a boss
/// bar, a mannequin and a spectator. "end" ends it, with a rematch when
/// `rematch` says so.
struct Busy {
    rematch: bool,
}

impl Phase for Busy {
    type Timer = NoTimer;

    fn enter(&mut self, room: &mut Room) {
        let players = room.players();
        room.team_create("red", "Red", crate::Color::Red);
        room.team_join(players[0], "red");
        room.sidebar(crate::Sidebar::new("Score", ["x"]));
        room.bossbar("bar", crate::Bossbar::new("Time"));
        room.mannequin("m", crate::Mannequin::new(crate::testing::SPAWN, 0.0));
        room.make_spectator(players[1]);
    }

    fn handle(&mut self, _room: &mut Room, event: Event<NoTimer>) -> Next {
        match event {
            Event::Chat(chat) if chat.text == "end" => {
                let ending = Ending::none("Over").lasting(Ticks(1));
                Next::end(if self.rematch { ending.rematch() } else { ending })
            }
            _ => Next::Stay,
        }
    }
}

/// What the host is told when a game after [`Busy`] ends, from the end
/// of its Ending until the next phase is in, of the calls that reset a
/// room.
fn resets_after_busy(rematch: bool) -> Vec<Call> {
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Ticks(20)));
        g.on_start(move |_| Next::to(Busy { rematch }));
    });
    let alice = t.join("Alice");
    t.join("Bob");
    t.run_until_phase("Busy", 100).expect("started");
    t.chat(alice, "end");
    t.run_until_phase("Ending", 5).expect("ended");
    let mark = t.host.calls.len();
    t.run_ticks(1);
    // The lobby goes on to its countdown in the same tick, both players here.
    assert_eq!(t.phase(), if rematch { "Busy" } else { "Countdown" });
    t.host.calls[mark..]
        .iter()
        .map(|(_, call)| call.clone())
        .filter(|call| {
            matches!(
                call,
                Call::Spectator(_, false)
                    | Call::Heal(_)
                    | Call::SetTeam(_, None)
                    | Call::Sidebar(Audience::All, None)
                    | Call::RemoveBossbars
                    | Call::RemoveMannequins
            )
        })
        .collect()
}

/// A rematch resets the room exactly as the way back to the lobby does:
/// the spectator plays, everybody is healed, the team, the sidebar, the
/// boss bar and the mannequin are gone.
#[test]
fn a_rematch_resets_the_room_as_the_lobby_does() {
    let (alice, bob) = (PlayerId::from_raw(1), PlayerId::from_raw(2));
    let expected = [
        Call::Spectator(bob, false),
        Call::Heal(alice),
        Call::Heal(bob),
        Call::SetTeam(alice, None),
        Call::Sidebar(Audience::All, None),
        Call::RemoveBossbars,
        Call::RemoveMannequins,
    ];
    assert_eq!(resets_after_busy(false), expected, "back to the lobby");
    assert_eq!(resets_after_busy(true), expected, "a rematch");
}

#[test]
fn a_leaderboard_ranks_in_chat_and_the_sidebar() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Ticks(0)));
        g.on_start(|room| {
            let players = room.players();
            let scores: std::collections::HashMap<PlayerId, u32> = [(players[0], 1), (players[1], 3)].into();
            Next::end(Ending::leaderboard(&scores))
        });
    });
    t.join("Alice");
    t.join("Bob");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Ending");
    assert_eq!(t.titles().last().map(|(_, title)| title.as_str()), Some("Bob wins!"));
    let messages = messages(&t);
    assert_eq!(messages.iter().filter(|line| line.starts_with("Results")).count(), 1, "{messages:?}");
    assert_eq!(messages.last().map(String::as_str), Some("Results: 1. Bob: 3 \u{b7} 2. Alice: 1"));
    assert_eq!(own_places(&t), ["Bob wins! / Your place: 1 of 2", "Bob wins! / Your place: 2 of 2"]);
    let sidebar = t.host.calls.iter().find_map(|(_, call)| match call {
        Call::Sidebar(Audience::All, Some(sidebar)) => Some(sidebar.get(Lang::En).clone()),
        _ => None,
    });
    assert_eq!(sidebar, Some(crate::Sidebar::new("Results", ["Bob", "Alice"]).scores([3, 1])));
}

/// The titles sent to one player alone, each with its subtitle.
fn own_places(t: &TestRoom) -> Vec<String> {
    t.host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::Title(Audience::Player(_), title) => {
                Some(format!("{} / {}", title.title.as_str(), title.subtitle.as_str()))
            }
            _ => None,
        })
        .collect()
}

/// Chat lists as many places as its line holds, and says there are more.
/// Whoever is past them still reads their own under the title.
#[test]
fn a_long_ranking_is_cut_in_chat_and_not_in_the_places() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(12, 12, Ticks(0)));
        g.on_start(|room| {
            let scores: std::collections::HashMap<PlayerId, u32> =
                room.players().into_iter().zip((0..12).map(|at| 99_999 - at)).collect();
            Next::end(Ending::leaderboard(&scores))
        });
    });
    for at in 0..12 {
        // As long as a name gets.
        t.join(&format!("Sixteen_chars_{at:02}"));
    }
    t.run_ticks(1);
    assert_eq!(t.phase(), "Ending");
    let line = messages(&t).pop().expect("the results");
    assert!(line.contains("8. ") && !line.contains("9. ") && line.ends_with('\u{2026}'), "{line}");
    assert!(line.chars().count() <= 256, "the host cuts a longer one: {}", line.chars().count());
    let places = own_places(&t);
    assert_eq!(places.len(), 12);
    assert!(places.iter().any(|place| place.ends_with("Your place: 12 of 12")), "{places:?}");
}

/// A game whose start makes three teams, red, blue and green in that
/// order, and ends at once with a team leaderboard of `scores`.
fn team_ending(scores: &'static [(&'static str, u32)]) -> TestRoom {
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(lobby(1, 8, Ticks(0)));
        g.id("test");
        g.strings(&[
            ("en", r#"{"kermis.game.test.red": "Reds", "kermis.game.test.blue": "Blues"}"#),
            ("ru", r#"{"kermis.game.test.red": "Красные", "kermis.game.test.blue": "Синие"}"#),
        ]);
        g.on_start(move |room| {
            room.team_create("red", crate::tr!("kermis.game.test.red"), Color::Red);
            room.team_create("blue", crate::tr!("kermis.game.test.blue"), Color::Blue);
            room.team_create("green", "Greens", Color::Green);
            Next::end(Ending::team_leaderboard(scores.iter().copied()))
        });
    });
    t.join("Alice");
    t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    assert_eq!(t.phase(), "Ending");
    t
}

/// The titles shown, each with its colour.
fn colored_titles(t: &TestRoom) -> Vec<(Audience, String, Option<Color>)> {
    t.host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::Title(to, title) => Some((*to, title.title.as_str().to_string(), title.color)),
            _ => None,
        })
        .collect()
}

/// The latest sidebar everybody was sent, in `lang`: each line's text with
/// the score beside it, and the colour of its first part.
fn sidebar_in(t: &TestRoom, lang: Lang) -> (String, Vec<(String, Option<Color>)>) {
    let sidebar = t
        .host
        .calls
        .iter()
        .rev()
        .find_map(|(_, call)| match call {
            Call::Sidebar(Audience::All, Some(sidebar)) => Some(sidebar.get(lang).clone()),
            _ => None,
        })
        .expect("a sidebar");
    let lines = sidebar
        .lines
        .iter()
        .zip(&sidebar.scores)
        .map(|(line, score)| {
            let color = match line.parts.first() {
                Some(crate::HudPart::Text { color, .. }) => *color,
                _ => None,
            };
            (format!("{}: {}", line.plain(), score.plain()), color)
        })
        .collect();
    (sidebar.title, lines)
}

/// Teams ranked by score, the top team alone named in its colour, in
/// each reader's language: chat has one line of them, the Russian quoting
/// their names, and the sidebar each team's score in its colour. A team
/// nobody made is left out.
#[test]
fn a_team_leaderboard_ranks_the_teams_and_names_a_lone_top_in_its_colour() {
    let t = team_ending(&[("red", 4), ("ghosts", 99), ("blue", 7), ("green", 4)]);
    assert_eq!(
        colored_titles(&t)[..2],
        [
            (Audience::Lang(Lang::En), "Victory: Blues!".to_string(), Some(Color::Blue)),
            (Audience::Lang(Lang::Ru), "Победа: Синие!".to_string(), Some(Color::Blue)),
        ]
    );
    let said: Vec<(Audience, String)> = t.messages().into_iter().map(|(_, to, line)| (to, line)).collect();
    let en: Vec<&str> =
        said.iter().filter(|(to, _)| *to == Audience::Lang(Lang::En)).map(|(_, l)| l.as_str()).collect();
    let ru: Vec<&str> =
        said.iter().filter(|(to, _)| *to == Audience::Lang(Lang::Ru)).map(|(_, l)| l.as_str()).collect();
    // Red and green tie on 4: red was made first.
    assert_eq!(en.last(), Some(&"Results: 1. Blues: 7 \u{b7} 2. Reds: 4 \u{b7} 3. Greens: 4"), "{en:?}");
    assert_eq!(ru.last(), Some(&"Итоги: 1. «Синие»: 7 \u{b7} 2. «Красные»: 4 \u{b7} 3. «Greens»: 4"), "{ru:?}");
    let blue = ("Blues: 7".to_string(), Some(Color::Blue));
    let red = ("Reds: 4".to_string(), Some(Color::Red));
    let green = ("Greens: 4".to_string(), Some(Color::Green));
    assert_eq!(sidebar_in(&t, Lang::En), ("Results".to_string(), vec![blue, red, green]));
    assert_eq!(sidebar_in(&t, Lang::Ru).1[0], ("Синие: 7".to_string(), Some(Color::Blue)));
}

/// Two teams sharing the top score: no victory, "Game over", uncoloured,
/// the tie in the order the teams were made whatever order the game gave.
#[test]
fn a_team_leaderboard_with_a_shared_top_is_game_over() {
    let t = team_ending(&[("green", 1), ("blue", 5), ("red", 5)]);
    let titles = colored_titles(&t);
    assert_eq!(titles[0], (Audience::Lang(Lang::En), "Game over".to_string(), None));
    let lines: Vec<String> = sidebar_in(&t, Lang::En).1.into_iter().map(|(line, _)| line).collect();
    assert_eq!(lines, ["Reds: 5", "Blues: 5", "Greens: 1"]);
}

/// A game reads a team's name and colour as it made them; a team never
/// made has neither.
#[test]
fn a_game_reads_a_teams_name_and_colour() {
    let seen = Rc::new(RefCell::new(None));
    let kept = Rc::clone(&seen);
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(lobby(1, 8, Ticks(0)));
        g.id("test");
        g.strings(&[("en", r#"{"kermis.game.test.red": "Reds"}"#), ("ru", r#"{"kermis.game.test.red": "Красные"}"#)]);
        g.on_start(move |room| {
            room.team_create("red", crate::tr!("kermis.game.test.red"), Color::Red);
            let name = room.team_name("red").map(|name| (room.text(Lang::En, &name), room.text(Lang::Ru, &name)));
            *kept.borrow_mut() =
                Some((name, room.team_color("red"), room.team_name("ghosts"), room.team_color("ghosts")));
            Next::to(Started::default())
        });
    });
    t.join("Alice");
    t.run_ticks(1);
    let expected = (Some(("Reds".to_string(), "Красные".to_string())), Some(Color::Red), None, None);
    assert_eq!(seen.borrow().clone(), Some(expected));
}

// --- Players and owner --------------------------------------------------------

#[test]
fn the_owner_passes_on_by_join_time() {
    let mut t = TestRoom::new(starts(lobby(10, 10, Secs(10))));
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    let carol = t.join("Carol");
    t.run_ticks(1);
    assert_eq!(t.game.owner(), Some(alice));
    t.leave(alice);
    t.run_ticks(1);
    assert_eq!(t.game.owner(), Some(bob));
    let dave = t.join("Dave");
    t.leave(bob);
    t.run_ticks(1);
    assert_eq!(t.game.owner(), Some(carol));
    assert_eq!(t.game.players(), &[carol, dave]);
    t.leave(carol);
    t.leave(dave);
    t.run_ticks(1);
    assert_eq!(t.game.owner(), None);
}

/// A room that is somebody's own has them for its owner, whoever came
/// first, and nobody while they are out of it.
#[test]
fn a_named_owner_is_it_only_while_in_the_room() {
    let mut t = TestRoom::new(starts(lobby(10, 10, Secs(10))));
    t.game.set_owner(None);
    let bob = t.join("Bob");
    t.run_ticks(1);
    assert_eq!(t.game.owner(), None);
    let alice = t.join("Alice");
    t.game.set_owner(Some(alice));
    assert_eq!(t.game.owner(), None, "on the way in");
    t.run_ticks(1);
    assert_eq!(t.game.owner(), Some(alice));

    t.leave(alice);
    t.run_ticks(1);
    assert_eq!(t.game.owner(), None);
    assert_eq!(t.game.players(), &[bob]);

    let back = t.join("Alice");
    t.game.set_owner(Some(back));
    t.run_ticks(1);
    assert_eq!(t.game.owner(), Some(back));
}

/// The owner's command is nobody's while they are away, and the lobby
/// counts down all the same.
#[test]
fn a_lobby_whose_owner_is_away_starts_by_itself() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        starts(lobby(2, 8, Secs(3)))(g);
        g.start_command(crate::Perm::Owner);
    });
    let [alice, bob, _carol] = ["Alice", "Bob", "Carol"].map(|name| t.join(name));
    t.game.set_owner(Some(alice));
    t.run_ticks(1);
    t.leave(alice);
    t.run_ticks(1);
    t.command(bob, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    let refused = "Only the room's owner can use /start.";
    assert!(t.messages().iter().any(|(_, to, line)| *to == Audience::Player(bob) && line == refused));
    t.run_ticks(70);
    assert_ne!(t.phase(), "Countdown");
}

#[test]
fn a_game_phase_hears_leaves_and_chat_but_not_joins() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(lobby(1, 8, Ticks(0)));
        g.on_start(move |_| Next::to(Started { heard: Rc::clone(&log) }));
    });
    let alice = t.join("Alice");
    t.run_ticks(1);
    let bob = t.join("Bob");
    t.chat(alice, "hi");
    t.leave(alice);
    t.run_ticks(1);
    assert_eq!(
        *heard.borrow(),
        vec![Event::Chat(crate::ChatEvent { player: alice, text: "hi".into() }), Event::Leave(alice),]
    );
    // Late join is not built yet, but the newcomer is counted.
    assert_eq!(t.game.players(), &[bob]);
}

#[test]
fn the_same_seed_gives_the_same_numbers() {
    let draw = |seed| {
        let numbers = Rc::new(RefCell::new(Vec::new()));
        let out = Rc::clone(&numbers);
        let mut game = crate::Game::new(
            move |g: &mut GameSetup| {
                g.lobby(lobby(1, 8, Ticks(0)));
                g.on_start(move |room| {
                    out.borrow_mut().extend([room.random(), room.random_below(6)]);
                    Next::to(Started::default())
                });
            },
            seed,
        );
        let mut host = crate::testing::FakeHost::default();
        host.players.insert(PlayerId::from_raw(1), ("A".into(), crate::testing::SPAWN));
        game.tick(&mut host, &[crate::RoomEvent::Join(PlayerId::from_raw(1))]);
        numbers.take()
    };
    assert_eq!(draw(42), draw(42));
    assert_ne!(draw(42), draw(43));
}

// --- World, spectators and cancelling ----------------------------------------

/// A phase that breaks the rules open, cancels breaks of stone, and makes
/// whoever falls into the void a spectator.
struct Digging;

impl Phase for Digging {
    type Timer = NoTimer;

    fn rules(&self) -> crate::Rules {
        crate::Rules {
            break_blocks: crate::BlockRule::Everything,
            void_below: Some(0.0),
            game_mode: crate::GameMode::Survival,
            ..crate::Rules::default()
        }
    }

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        match event {
            Event::BlockBreak(ev) if ev.block == crate::Block::STONE => room.cancel(),
            Event::FellIntoVoid(player) => room.make_spectator(player),
            Event::Chat(chat) if chat.text == "end" => return Next::end(Ending::none("Over").lasting(Ticks(1))),
            Event::Chat(chat) if chat.text == "rematch" => {
                return Next::end(Ending::none("Over").lasting(Ticks(5)).rematch());
            }
            // Not cancellable: refused with a warning.
            Event::Leave(_) => room.cancel(),
            _ => {}
        }
        Next::Stay
    }
}

fn digging() -> TestRoom {
    TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Ticks(0)));
        g.on_start(|_| Next::to(Digging));
    })
}

#[test]
fn a_cancelled_break_is_handed_back_and_its_block_stays() {
    use crate::{Block, BlockPos, RoomEvent};
    let mut t = digging();
    let alice = t.join("Alice");
    t.join("Bob");
    t.run_until_phase("Digging", 10).expect("started");
    let (stone, snow) = (BlockPos::new(0, 64, 0), BlockPos::new(1, 64, 0));
    t.host.blocks.insert(stone, Block::STONE);
    t.host.blocks.insert(snow, Block::SNOW);
    assert!(t.break_block(alice, stone));
    assert!(t.break_block(alice, snow));
    t.run_ticks(1);
    assert_eq!(t.host.blocks.get(&stone), Some(&Block::STONE), "cancelled: stays");
    assert_eq!(t.host.blocks.get(&snow), None, "allowed: gone");
    let cancelled: Vec<_> = t.cancelled.iter().map(|(_, event)| event.clone()).collect();
    assert_eq!(
        cancelled,
        [RoomEvent::BlockBreak(crate::BlockEvent { player: alice, pos: stone, block: Block::STONE })]
    );
}

#[test]
fn only_breaks_and_chat_can_be_cancelled() {
    let mut t = digging();
    t.join("Alice");
    let bob = t.join("Bob");
    t.join("Carol");
    t.run_until_phase("Digging", 10).expect("started");
    t.leave(bob);
    t.run_ticks(1);
    assert!(t.cancelled.is_empty());
    assert_eq!(t.warnings(), ["cancel: this event cannot be cancelled"]);
}

#[test]
fn game_tick_returns_the_cancelled_indices() {
    use crate::{Block, BlockEvent, BlockPos, RoomEvent};
    let mut t = digging();
    let alice = t.join("Alice");
    t.join("Bob");
    t.run_until_phase("Digging", 10).expect("started");
    let event = |x, block| RoomEvent::BlockBreak(BlockEvent { player: alice, pos: BlockPos::new(x, 64, 0), block });
    let events = [event(0, Block::SNOW), event(1, Block::STONE), event(2, Block::SNOW), event(3, Block::STONE)];
    assert_eq!(t.game.tick(&mut t.host, &events), [1, 3]);
    // The next tick starts clean.
    assert!(t.game.tick(&mut t.host, &[]).is_empty());
}

#[test]
fn spectators_are_kept_by_the_sdk_and_become_players_back_in_the_lobby() {
    let mut t = digging();
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    let carol = t.join("Carol");
    t.run_until_phase("Digging", 10).expect("started");
    assert!(t.fall_into_void(bob));
    t.run_ticks(1);
    assert_eq!(t.spectators(), [bob]);
    assert!(t.host.spectators.contains(&bob), "the host applies the mode");
    assert!(!t.fall_into_void(bob), "a spectator never falls");
    assert!(!t.break_block(bob, crate::BlockPos::new(0, 64, 0)), "nor breaks anything");

    // Leaving takes a spectator off the list too.
    t.fall_into_void(carol);
    t.run_ticks(1);
    assert_eq!(t.spectators(), [bob, carol]);
    t.leave(carol);
    t.run_ticks(1);
    assert_eq!(t.spectators(), [bob]);
    assert_eq!(t.game.players(), [alice, bob], "a spectator is still in the room");

    // An Ending's restart: everybody plays again, and the host was told.
    t.chat(alice, "end");
    t.run_until_phase("Ending", 5).expect("ended");
    t.run_until_phase("Digging", 20).expect("back through the lobby into a new game");
    assert!(t.spectators().is_empty());
    assert!(t.host.spectators.is_empty());
    let told_back = t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Spectator(p, false) if *p == bob));
    assert_eq!(told_back.count(), 1);
}

/// A round's arena holds its spectators through the phases after it that
/// name none, a Script and the Ending, and goes with the game.
#[test]
fn the_arena_stays_through_the_pause_and_the_ending() {
    struct Round;
    impl Phase for Round {
        type Timer = NoTimer;
        fn rules(&self) -> crate::Rules {
            crate::Rules { arena: Some(arena()), ..crate::Rules::default() }
        }
        fn handle(&mut self, _room: &mut Room, event: Event<NoTimer>) -> Next {
            if !matches!(event, Event::Chat(_)) {
                return Next::Stay;
            }
            Next::to(Script::new().wait(Ticks(5)).then(|_| Next::end(Ending::none("Over").lasting(Ticks(5)))))
        }
    }
    fn arena() -> crate::Region {
        crate::Region::blocks(crate::BlockPos::new(-5, 64, -5), crate::BlockPos::new(5, 64, 5))
    }
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Ticks(5)));
        g.on_start(|_| Next::to(Round));
    });
    let alice = t.join("Alice");
    t.join("Bob");
    assert_eq!(t.host.rules.arena, None, "the lobby has none");
    t.run_until_phase("Round", 20).expect("started");
    assert_eq!(t.host.rules.arena, Some(arena()));
    t.chat(alice, "over");
    t.run_until_phase("Script", 5).expect("the pause");
    assert_eq!(t.host.rules.arena, Some(arena()));
    t.run_until_phase("Ending", 10).expect("ended");
    assert_eq!(t.host.rules.arena, Some(arena()));
    t.run_until_phase("Countdown", 10).expect("back in the lobby, which counts down at once");
    assert_eq!(t.host.rules.arena, None);
}

/// With falls caught, a Script and the Ending after it put back whoever is
/// under the floor as they start and whoever falls later, and nobody else;
/// a Script without it does not watch for falls.
#[test]
fn caught_falls_end_back_on_the_floor() {
    const BACK: crate::Pos = crate::Pos::new(0.5, 65.0, 0.5);
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Ticks(5)));
        g.on_start(|room| {
            let sunk = room.players()[0];
            room.teleport(sunk, crate::Pos::new(3.0, 64.0, 0.0));
            room.teleport(room.players()[1], crate::Pos::new(4.0, 65.0, 0.0));
            let lap = Script::new().catch_falls(BACK).wait(Ticks(5));
            Next::to(lap.then(|_| Next::end(Ending::none("Over").lasting(Ticks(5)).catch_falls(BACK))))
        });
    });
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    let back = |t: &TestRoom, player| {
        t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Teleport(p, BACK, None) if *p == player)).count()
    };
    t.run_until_phase("Script", 20).expect("started");
    assert_eq!((back(&t, alice), back(&t, bob)), (1, 0), "only who is in the floor");
    assert_eq!(t.host.rules.void_below, Some(63.0));
    assert!(t.fall_into_void(bob));
    t.run_ticks(1);
    assert_eq!((back(&t, alice), back(&t, bob)), (1, 1));
    t.run_until_phase("Ending", 10).expect("ended");
    assert!(t.fall_into_void(alice));
    t.run_ticks(1);
    assert_eq!((back(&t, alice), back(&t, bob)), (2, 1));
    assert!(t.spectators().is_empty());
    t.run_until_phase("Countdown", 10).expect("back in the lobby");
    assert_eq!(t.host.rules.void_below, None, "only for the lap");
}

/// Whoever watched the last game plays in the rematch: one out of it, one
/// who came in during it and one who came in during the Ending, all
/// players again and the host told so once each, with no lobby between.
#[test]
fn spectators_and_late_joiners_play_in_a_rematch() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Secs(10)));
        g.on_start(|_| Next::to(Digging));
    });
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    t.run_until_phase("Digging", 300).expect("started");
    assert!(t.fall_into_void(bob));
    let carol = t.join("Carol");
    t.run_ticks(1);
    assert_eq!(t.spectators(), [bob, carol]);
    t.chat(alice, "rematch");
    t.run_until_phase("Ending", 5).expect("ended");
    let dave = t.join("Dave");
    t.run_ticks(1);
    assert_eq!(t.spectators(), [bob, carol, dave], "a late joiner watches the Ending");
    assert_eq!(t.run_until_phase("Digging", 10), Some(4), "the next game at the Ending's end, not the lobby's");
    assert!(t.spectators().is_empty());
    assert!(t.host.spectators.is_empty());
    assert_eq!(t.game.players(), [alice, bob, carol, dave]);
    for player in [bob, carol, dave] {
        let told_back =
            t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Spectator(p, false) if *p == player));
        assert_eq!(told_back.count(), 1, "{player:?}");
    }
}

#[test]
fn players_leaves_spectators_out_and_the_owner_counts_them() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let out = Rc::clone(&seen);
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(lobby(2, 8, Ticks(0)));
        g.on_start(move |room| {
            let first = room.players()[0];
            room.make_spectator(first);
            room.make_spectator(first);
            out.borrow_mut().push((room.players(), room.spectators(), room.owner()));
            room.make_player(first);
            room.make_player(first);
            out.borrow_mut().push((room.players(), room.spectators(), room.owner()));
            Next::to(Started::default())
        });
    });
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    t.run_ticks(1);
    assert_eq!(*seen.borrow(), [(vec![bob], vec![alice], Some(alice)), (vec![alice, bob], vec![], Some(alice)),]);
    let spectator_calls = t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Spectator(..))).count();
    assert_eq!(spectator_calls, 2, "a repeated call changes nothing and is not sent");
}

#[test]
fn a_script_places_an_arena_and_the_setup_keeps_the_last_of_a_name() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(lobby(1, 3, Ticks(0)));
        g.arena("main", b"first");
        g.arena("other", b"x");
        g.arena("main", b"second");
        g.on_start(|_| Next::to(Script::new().load_arena("main").then(|_| Next::to(Started::default()))));
    });
    assert_eq!(t.game.lobby().max_players, 3);
    let arenas: Vec<(&str, &[u8])> = t.game.arenas().iter().map(|(name, bytes)| (name.as_str(), *bytes)).collect();
    assert_eq!(arenas, [("other", &b"x"[..]), ("main", &b"second"[..])]);
    t.join("Alice");
    t.run_until_phase("Started", 10).expect("started");
    assert_eq!(t.arena_loads("main"), 1);
}

#[test]
fn block_rules_allow_what_they_name() {
    use crate::{Block, BlockRule};
    assert!(!BlockRule::Nothing.allows(Block::SNOW));
    assert!(BlockRule::Everything.allows(Block::BEDROCK));
    assert!(BlockRule::Only(&[Block::SNOW]).allows(Block::SNOW));
    assert!(!BlockRule::Only(&[Block::SNOW]).allows(Block::STONE));
    assert!(BlockRule::Except(&[Block::BEDROCK]).allows(Block::STONE));
    assert!(!BlockRule::Except(&[Block::BEDROCK]).allows(Block::BEDROCK));
}

#[test]
fn the_setup_keeps_the_games_pack_files_the_last_of_a_path() {
    let game = crate::Game::new(
        |g: &mut GameSetup| {
            g.pack_file("assets/g/a.json", b"first");
            g.pack_file("assets/g/b.ogg", b"b");
            g.pack_file("assets/g/a.json", b"second");
        },
        0,
    );
    let files: Vec<(&str, &[u8])> = game.pack_files().iter().map(|(path, bytes)| (path.as_str(), *bytes)).collect();
    assert_eq!(files, [("assets/g/b.ogg", &b"b"[..]), ("assets/g/a.json", &b"second"[..])]);
}
