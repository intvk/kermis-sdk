//! The Intro on the in-memory host: what it asks the host to show, when,
//! and that it always comes down before the Script's next step.

use super::*;
use crate::testing::{Call, TestRoom};
use crate::{CountdownStyle, Event, GameSetup, Lobby, Next, NoTimer, Phase, Script, Sound};
use crate::{Lang, PerLang};

/// The phase after the Script.
struct After;

impl Phase for After {
    type Timer = NoTimer;

    fn handle(&mut self, _room: &mut Room, _event: Event<NoTimer>) -> Next {
        Next::Stay
    }
}

/// A game whose start is a Script: `setup` (teams, say), the intro `make`
/// builds, then a "next" title and [`After`].
fn game(setup: fn(&mut Room), make: fn(&mut Room) -> Intro) -> impl FnOnce(&mut GameSetup) {
    move |g: &mut GameSetup| {
        g.lobby(Lobby { min_players: 1, max_players: 20, countdown: Ticks(0) });
        g.on_start(move |room| {
            let intro = make(room);
            Next::to(Script::new().run(setup).intro(intro).title("next").then(|_| Next::to(After)))
        });
    }
}

fn no_setup(_: &mut Room) {}

/// Run ticks until tick `last` has run.
fn run_through(t: &mut TestRoom, last: u64) {
    while t.game.ticks() <= last {
        t.run_ticks(1);
    }
}

/// Every intro step asked of the host, with its tick.
fn steps(t: &TestRoom) -> Vec<(u64, IntroStep)> {
    let steps = t.host.calls.iter().filter_map(|(tick, call)| match call {
        Call::Intro(step) => Some((*tick, step.clone())),
        _ => None,
    });
    steps.collect()
}

/// Players joined, and the game run until the screen is up: the screen and
/// the tick it went up in.
fn shown(t: &mut TestRoom) -> (IntroScreen, u64) {
    t.run_until_phase("Script", 20).expect("the game starts");
    t.run_ticks(1);
    match steps(t).first() {
        Some((tick, IntroStep::Show(screen))) => (screen.clone(), *tick),
        other => panic!("the screen first, got {other:?}"),
    }
}

/// A free-for-all of two: one gold side of both, in order, with the
/// caption and the hold; held for its length, not a tick less, then taken
/// down, then the next step. Nothing else is touched: no block, camera,
/// mannequin or full-screen effect.
#[test]
fn a_free_for_all_shows_holds_and_comes_down() {
    let mut t = TestRoom::new(game(no_setup, |room| Intro::players(room.players())));
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    let (screen, at) = shown(&mut t);
    assert_eq!(
        screen,
        IntroScreen {
            sides: vec![IntroSide { color: Color::Gold, name: None, members: vec![alice, bob] }],
            caption: PerLang::new(|lang| if lang == Lang::Ru { "Приготовьтесь" } else { "Get ready" }.to_string()),
            length: INTRO_LENGTH,
        }
    );
    assert!(t.titles().is_empty(), "the host draws the screen's titles itself");

    run_through(&mut t, at + u64::from(INTRO_LENGTH.0) - 1);
    assert!(t.host.intro.is_some(), "still up");
    t.run_ticks(1);
    assert_eq!(steps(&t).last(), Some(&(at + u64::from(INTRO_LENGTH.0), IntroStep::End)));
    assert!(t.host.intro.is_none());
    assert_eq!(steps(&t).len(), 2, "shown once, ended once");
    // The next step waits out the screen's way out.
    let next = at + u64::from(INTRO_LENGTH.0) + u64::from(INTRO_EXIT.0);
    run_through(&mut t, next - 1);
    assert!(t.titles().is_empty(), "the screen is still leaving");
    t.run_ticks(1);
    assert_eq!(t.titles(), [(next, "next".to_string())]);
    t.run_ticks(1);
    assert_eq!(t.phase(), "After");
    assert!(t.host.blocks.is_empty() && t.host.mannequins.is_empty() && t.host.cameras.is_empty());
    assert!(!t.host.calls.iter().any(|(_, call)| matches!(call, Call::PostEffects(..))), "the host's business");
}

fn teams(room: &mut Room) {
    room.team_create("red", "Red", Color::Red);
    room.team_create("blue", "Blue", Color::Blue);
    room.team_create("green", "Green", Color::Green);
    let players = room.players();
    room.team_join(players[0], "blue");
    room.team_join(players[1], "red");
    room.team_join(players[2], "red");
    room.team_join(players[3], "red");
    // A spectator on a team is not on its card.
    room.make_spectator(players[3]);
}

/// A team named by a key is a side whose name each player reads in their
/// own language.
#[test]
fn a_team_side_is_named_in_each_language() {
    fn named(room: &mut Room) {
        room.team_create("red", crate::tr!("kermis.global.ending.nobody"), Color::Red);
        let players = room.players();
        room.team_join(players[0], "red");
    }
    let mut t = TestRoom::new(game(named, |_| Intro::teams(&["red"])));
    t.join("Alice");
    let (screen, _) = shown(&mut t);
    let name = screen.sides[0].name.clone().expect("a team side is named");
    assert_eq!((name.get(Lang::En).as_str(), name.get(Lang::Ru).as_str()), ("Nobody wins", "Победителя нет"));
}

/// Teams are sides in the order named, each in its colour under its name,
/// its members in their order; a team with nobody playing on it, an unknown
/// id and a team named twice are left out once.
#[test]
fn teams_are_sides_in_the_order_named() {
    let mut t = TestRoom::new(game(teams, |_| Intro::teams(&["red", "green", "blue", "red", "nobody"])));
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    let carol = t.join("Carol");
    t.join("Dave");
    let (screen, _) = shown(&mut t);
    assert_eq!(
        screen.sides,
        [
            IntroSide { color: Color::Red, name: Some(PerLang::same("Red".into())), members: vec![bob, carol] },
            IntroSide { color: Color::Blue, name: Some(PerLang::same("Blue".into())), members: vec![alice] },
        ]
    );
}

/// A countdown counts over the screen after its hold, a number and a tick
/// a second in the Script's style (the default, as nothing said another),
/// and the screen goes a second after "1"; the next step runs once it has
/// left.
#[test]
fn a_countdown_counts_over_the_screen_then_it_goes() {
    let mut t = TestRoom::new(game(no_setup, |room| Intro::players(room.players()).lasting(Ticks(10)).countdown(2)));
    t.join("Alice");
    let (screen, at) = shown(&mut t);
    assert_eq!(screen.length, Ticks(10));
    run_through(&mut t, at + 10 + 40 + u64::from(INTRO_EXIT.0));
    let style = CountdownStyle::default();
    assert_eq!(t.countdowns(), [(at + 10, 2, style), (at + 30, 1, style)]);
    let after: Vec<(u64, IntroStep)> = steps(&t).into_iter().skip(1).collect();
    assert_eq!(after, [(at + 50, IntroStep::End)]);
    let order: Vec<&Call> = t.host.calls.iter().filter(|(tick, _)| *tick == at + 10).map(|(_, call)| call).collect();
    assert!(matches!(order.as_slice(), [Call::Countdown(2, _), Call::Sound(..)]), "the number, then its tick");
    let ticks: Vec<u64> = t
        .host
        .calls
        .iter()
        .filter(|(_, call)| matches!(call, Call::Sound(_, sound) if *sound == Sound::TICK))
        .map(|(tick, _)| *tick)
        .collect();
    assert_eq!(ticks, [at + 10, at + 30]);
    assert_eq!(t.titles(), [(at + 50 + u64::from(INTRO_EXIT.0), "next".to_string())]);
}

/// The Script's style is its intro's too, wherever in the Script it was
/// said, and its own countdown's after the intro.
#[test]
fn the_scripts_style_counts_over_the_intro_and_after_it() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(Lobby { min_players: 1, max_players: 20, countdown: Ticks(0) });
        g.on_start(|room| {
            let intro = Intro::players(room.players()).lasting(Ticks(5)).countdown(1);
            let script = Script::new().intro(intro).countdown(1).countdown_style(CountdownStyle::Flip);
            Next::to(script.then(|_| Next::to(After)))
        });
    });
    t.join("Alice");
    let (_, at) = shown(&mut t);
    t.run_until_phase("After", 200).expect("the Script ends");
    let after_intro = at + 5 + 20 + u64::from(INTRO_EXIT.0);
    assert_eq!(t.countdowns(), [(at + 5, 1, CountdownStyle::Flip), (after_intro, 1, CountdownStyle::Flip)]);
    assert_eq!(steps(&t).last(), Some(&(at + 25, IntroStep::End)));
}

/// Somebody who leaves or joins changes nothing the Script asks: the
/// screen was shown once (the host keeps the leaver on it) and goes once;
/// nothing panics.
#[test]
fn a_leaver_and_a_joiner_mid_intro() {
    let mut t = TestRoom::new(game(no_setup, |room| Intro::players(room.players())));
    t.join("Alice");
    let bob = t.join("Bob");
    let (_, at) = shown(&mut t);
    t.leave(bob);
    t.join("Carol");
    run_through(&mut t, at + u64::from(INTRO_LENGTH.0));
    let kinds: Vec<IntroStep> = steps(&t).into_iter().map(|(_, step)| step).collect();
    assert!(matches!(kinds.as_slice(), [IntroStep::Show(_), IntroStep::End]), "{kinds:?}");
}

/// With nobody to show the step is skipped whole, its countdown too:
/// nothing is asked of the host, and the next step runs in the same tick.
#[test]
fn nobody_to_show_skips_the_intro() {
    let mut t = TestRoom::new(game(no_setup, |_| Intro::teams(&["red"]).countdown(3)));
    t.join("Alice");
    let ran = t.run_until_phase("After", 20).expect("the game starts");
    assert!(ran < 20);
    assert!(steps(&t).is_empty());
    assert!(!t.host.calls.iter().any(|(_, call)| matches!(call, Call::Sound(..))), "no countdown");
    assert_eq!(t.titles().iter().map(|(_, title)| title.as_str()).collect::<Vec<_>>(), ["next"]);
}

/// Sixteen players are all shown; past sixteen the rest are left out,
/// with a warning.
#[test]
fn at_most_sixteen_are_shown() {
    let warned = |t: &TestRoom| {
        t.host.calls.iter().any(|(_, call)| matches!(call, Call::Warn(text) if text.contains("first 16")))
    };
    for count in [MAX_INTRO_PLAYERS, MAX_INTRO_PLAYERS + 1] {
        let mut t = TestRoom::new(game(no_setup, |room| Intro::players(room.players())));
        let joined: Vec<PlayerId> = (0..count).map(|n| t.join(&format!("P{n}"))).collect();
        let (screen, _) = shown(&mut t);
        assert_eq!(screen.sides[0].members, joined[..MAX_INTRO_PLAYERS], "{count}");
        assert_eq!(warned(&t), count > MAX_INTRO_PLAYERS, "{count}");
    }
}

/// Sixteen across teams: the first sides fill up first, and a side left
/// with nobody is dropped.
#[test]
fn the_cap_cuts_the_last_sides_first() {
    fn split(room: &mut Room) {
        room.team_create("a", "A", Color::Red);
        room.team_create("b", "B", Color::Blue);
        room.team_create("c", "C", Color::Green);
        for (index, player) in room.players().into_iter().enumerate() {
            room.team_join(player, ["a", "b", "c"][index * 3 / 18]);
        }
    }
    let mut t = TestRoom::new(game(split, |_| Intro::teams(&["a", "b", "c"])));
    for n in 0..18 {
        t.join(&format!("P{n}"));
    }
    let (screen, _) = shown(&mut t);
    let counts: Vec<usize> = screen.sides.iter().map(|side| side.members.len()).collect();
    assert_eq!(counts, [6, 6, 4]);
}
