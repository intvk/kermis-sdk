//! The pre-start check (`check.rs`) on the in-memory host: each platform
//! check's level, the teams read as the start will deal them, and a game's
//! own checks beside the platform's.

use std::cell::RefCell;
use std::rc::Rc;

use crate::CheckLevel::{Failure, Warning};
use crate::testing::TestRoom;
use crate::{
    Check, CheckLevel, Event, Game, GameSetup, Lobby, Next, NoTimer, Perm, Phase, PlayerId, Room, TeamMode,
    TeamSupport, Ticks, settings,
};

settings! {
    /// The test game's settings.
    pub struct Duel {
        rounds: u32 = 3, range 1..=9, applies NextGame, basic;
    }
}

const EN: &str = r#"{
  "kermis.game.test.title": "Test",
  "kermis.game.test.setting.rounds": "Rounds",
  "kermis.game.test.setting.rounds.doc": "Rounds a game has.",
  "kermis.game.test.preset.classic": "Classic"
}"#;

/// A phase that stays: the game is on.
struct Play;

impl Phase for Play {
    type Timer = NoTimer;

    fn handle(&mut self, _room: &mut Room, _event: Event<NoTimer>) -> Next {
        Next::Stay
    }
}

/// What the game started with: each team's members, in slot order.
type Dealt = Rc<RefCell<Vec<Vec<Vec<PlayerId>>>>>;

/// A team game of `min` players or more, two to four teams, each player
/// picking, a long countdown, `/start` for the owner.
fn teams_game(min: u32, dealt: Dealt) -> TestRoom {
    TestRoom::new(move |g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", EN)]);
        g.lobby(Lobby { min_players: min, max_players: 16, countdown: Ticks(10_000) });
        g.start_command(Perm::Owner);
        g.teams(TeamSupport::Both(2..=4));
        g.on_start(move |room| {
            let teams = room.teams().iter().map(|id| room.team_players(id)).collect();
            dealt.borrow_mut().push(teams);
            Next::to(Play)
        });
    })
}

/// `t`'s check, run a tick first so the last command has been taken.
fn checked(t: &mut TestRoom) -> Vec<(CheckLevel, String)> {
    t.run_ticks(1);
    t.game.pre_start()
}

fn join_all(t: &mut TestRoom, names: &[&str]) -> Vec<PlayerId> {
    let players = names.iter().map(|name| t.join(name)).collect();
    t.run_ticks(1);
    players
}

#[test]
fn too_few_players_is_a_failure_saying_how_many_more() {
    let mut t = teams_game(3, Dealt::default());
    assert_eq!(checked(&mut t), [(Failure, "3 more players needed".to_string())]);
    t.join("Alice");
    assert_eq!(checked(&mut t), [(Failure, "2 more players needed".to_string())]);
    t.join("Bob");
    assert_eq!(checked(&mut t), [(Failure, "1 more player needed".to_string())]);
    t.join("Carol");
    assert_eq!(checked(&mut t), [], "a free-for-all of three: nothing in the way");
}

#[test]
fn teams_need_two_with_players_and_warn_when_one_is_empty_or_they_are_uneven() {
    let mut t = teams_game(1, Dealt::default());
    let [alice, bob, carol, dave] = join_all(&mut t, &["Alice", "Bob", "Carol", "Dave"])[..] else { panic!() };
    t.command(alice, "set teams 2");
    assert_eq!(checked(&mut t), [], "two of two");

    // Three on red: uneven, by two.
    t.command(bob, "team 1");
    assert_eq!(checked(&mut t), [(Warning, "Uneven teams: 3 against 1".to_string())]);
    // Everybody on red: the game would end at once.
    t.command(dave, "team 1");
    assert_eq!(checked(&mut t), [(Failure, "Players needed on at least two teams".to_string())]);

    // Three teams: Bob and Dave to blue, nobody on green.
    t.command(alice, "set teams 3");
    t.run_ticks(1);
    t.command(bob, "team 2");
    t.command(dave, "team 2");
    t.command(carol, "team 1");
    assert_eq!(checked(&mut t), [(Warning, "Nobody on Green".to_string())]);
    // Five in two teams is three and two: a difference of one is no warning.
    t.command(alice, "set teams 2");
    t.join("Erin");
    assert_eq!(checked(&mut t), []);
}

/// The check reads the teams the start will deal, not the lobby's as they
/// stand: with the SDK dealing, a lopsided lobby is dealt even at the
/// start. And the start deals exactly those.
#[test]
fn the_check_reads_the_teams_the_start_will_deal() {
    let dealt = Dealt::default();
    let mut t = teams_game(1, dealt.clone());
    let [alice, bob, carol, dave] = join_all(&mut t, &["Alice", "Bob", "Carol", "Dave"])[..] else { panic!() };
    t.command(alice, "set teams 2");
    t.run_ticks(1);
    // Red: Alice and Carol; blue: Bob and Dave. Blue leaves.
    t.leave(bob);
    t.leave(dave);
    assert_eq!(checked(&mut t), [(Failure, "Players needed on at least two teams".to_string())]);

    // Dealt by the SDK at every start: one each.
    t.command(alice, "set team_pick auto");
    assert_eq!(checked(&mut t), []);
    t.command(alice, "start");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Play");
    assert_eq!(*dealt.borrow(), [vec![vec![alice], vec![carol]]]);
}

/// What the game's checks were shown, each time: the rounds, the team
/// mode, each team's members.
type Shown = Rc<RefCell<Vec<(u32, TeamMode, Vec<Vec<PlayerId>>)>>>;

/// A game with checks of its own: a Warning on an even number of rounds,
/// a Failure on nine; it writes down what it was shown.
fn duel(min: u32, shown: Shown) -> TestRoom {
    TestRoom::new(move |g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", EN)]);
        g.lobby(Lobby { min_players: min, max_players: 8, countdown: Ticks(10_000) });
        g.start_command(Perm::Owner);
        g.settings::<Duel>();
        g.teams(TeamSupport::Both(2..=2));
        g.validate(move |s: &Duel, next| {
            let teams = next.teams().iter().map(|id| next.team_players(id).to_vec()).collect();
            shown.borrow_mut().push((s.rounds, next.team_mode(), teams));
            let mut checks = Vec::new();
            if s.rounds.is_multiple_of(2) {
                checks.push(Check::warning("An even number of rounds can tie"));
            }
            if s.rounds == 9 {
                checks.push(Check::failure("Nine rounds are too many"));
            }
            checks
        });
        g.on_start(|_| Next::to(Play));
    })
}

#[test]
fn a_games_checks_join_the_platforms_and_the_worst_comes_first() {
    let shown = Shown::default();
    let mut t = duel(2, shown.clone());
    let alice = t.join("Alice");
    assert_eq!(checked(&mut t), [(Failure, "1 more player needed".to_string())]);
    // A value staged for the next game is the one the check reads.
    t.command(alice, "set rounds 4");
    assert_eq!(
        checked(&mut t),
        [(Failure, "1 more player needed".to_string()), (Warning, "An even number of rounds can tie".to_string())],
        "the Failure first, the platform's before the game's"
    );
    assert_eq!(shown.borrow().last().unwrap().0, 4);
    t.command(alice, "set rounds 9");
    assert_eq!(
        checked(&mut t),
        [(Failure, "1 more player needed".to_string()), (Failure, "Nine rounds are too many".to_string())]
    );

    // The teams it is shown are the ones the start will deal.
    t.command(alice, "set rounds 3");
    t.command(alice, "set teams 2");
    let bob = t.join("Bob");
    assert_eq!(checked(&mut t), []);
    let last = shown.borrow().last().cloned().unwrap();
    assert_eq!(last, (3, TeamMode::Teams(2), vec![vec![alice], vec![bob]]));

    // The game's Failure before the platform's Warning.
    let carol = t.join("Carol");
    t.join("Dave");
    t.run_ticks(1);
    t.command(carol, "team 2");
    t.command(alice, "set rounds 9");
    assert_eq!(
        checked(&mut t),
        [(Failure, "Nine rounds are too many".to_string()), (Warning, "Uneven teams: 3 against 1".to_string())]
    );
}

/// Settings of another type than the game's would only ever be read as
/// their defaults: the room does not open.
#[test]
fn checks_reading_another_settings_type_keep_the_room_from_opening() {
    settings! {
        /// Not the game's.
        pub struct Other {
            speed: u32 = 1, range 1..=3, applies Now, basic;
        }
    }
    let game = Game::new(
        |g: &mut GameSetup| {
            g.id("test");
            g.strings(&[("en", EN)]);
            g.settings::<Duel>();
            g.validate(|_: &Other, _| Vec::new());
        },
        0,
    );
    let error = game.settings_error().expect("refused");
    assert!(error.starts_with("validate: reads ") && error.contains("Other"), "{error}");

    // A game with no settings of its own reads the type's defaults.
    let read = Rc::new(RefCell::new(Vec::new()));
    let kept = read.clone();
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(10_000) });
        g.validate(move |s: &Other, _| {
            kept.borrow_mut().push(s.speed);
            vec![Check::warning("Slow")]
        });
        g.on_start(|_| Next::to(Play));
    });
    assert_eq!(t.game.settings_error(), None);
    t.join("Alice");
    assert_eq!(checked(&mut t), [(Warning, "Slow".to_string())]);
    assert_eq!(read.borrow().last(), Some(&1));
}
