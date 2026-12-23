//! The Tab list on the in-memory host: the order a standing is put in, and
//! the line under the server's name, in the lobby and in a game.

use crate::core_strings;

use super::*;
use crate::display::Color;
use crate::team::TeamDef;
use crate::testing::{Call, TestRoom};
use crate::{Event, GameSetup, Lobby, Next, NoTimer, Phase, Room, Ticks};

fn id(raw: u32) -> PlayerId {
    PlayerId::from_raw(raw)
}

/// A room's state with players 1 to `count` in it.
fn state_with(count: u32) -> State {
    let mut state = State::new(0, 1, core_strings());
    state.players = (1..=count).map(id).collect();
    state
}

fn order(rows: &[TabRow]) -> Vec<u32> {
    rows.iter().map(|row| row.player.raw()).collect()
}

/// By score, highest first; a tie in the order given, no number below any;
/// a player not in the room left out.
#[test]
fn a_standing_is_by_score_ties_as_given() {
    let state = state_with(4);
    let standing = Standing::new()
        .player(id(1), 3, false)
        .player(id(2), None, false)
        .player(id(3), 5, true)
        .player(id(9), 100, false)
        .player(id(4), 3, false);
    let rows = ordered(&state, &standing);
    assert_eq!(order(&rows), [3, 1, 4, 2]);
    assert_eq!(rows[0], TabRow { player: id(3), score: Some(5), out: true }, "out keeps its place by score");
    // A second row of one player takes the first one's place.
    let again = standing.player(id(1), 9, false);
    assert_eq!(order(&ordered(&state, &again)), [1, 3, 4, 2]);
}

/// In a team game team by team, in one list: the team with the most first,
/// a tie in the order the teams were made, a score the game gives over the
/// sum of its members', and whoever is on no team after the teams.
#[test]
fn a_team_game_stands_team_by_team() {
    let mut state = state_with(6);
    for team in ["red", "blue", "green"] {
        state.teams.define(TeamDef { id: team.into(), name: team.into(), color: Color::Red });
    }
    for (player, team) in [(1, "red"), (2, "blue"), (3, "red"), (4, "blue"), (5, "green")] {
        state.teams.assign(id(player), team);
    }
    let standing = Standing::new()
        .player(id(1), 1, false)
        .player(id(2), 4, false)
        .player(id(3), 6, true)
        .player(id(4), 0, false)
        .player(id(5), 4, false)
        .player(id(6), 9, false);
    // Red 7, blue 4, green 4: blue before green, made first.
    assert_eq!(order(&ordered(&state, &standing)), [3, 1, 2, 4, 5, 6]);
    // Green with the points of a leaver.
    let green = standing.team("green", 8);
    assert_eq!(order(&ordered(&state, &green)), [5, 3, 1, 2, 4, 6]);
}

/// Scores the game sets by chat: "s" a standing, "r<n>" or "r<n>/<m>" a
/// round.
struct Play;

impl Phase for Play {
    type Timer = NoTimer;

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        let Event::Chat(chat) = event else { return Next::Stay };
        match chat.text.as_str() {
            "s" => {
                let players = room.players();
                let standing = players
                    .iter()
                    .zip(1..)
                    .fold(Standing::new(), |standing, (&p, score)| standing.player(p, score, false));
                room.standing(&standing);
            }
            "r2/5" => room.round(2, Some(5)),
            "r3" => room.round(3, None),
            "end" => return Next::restart(),
            _ => {}
        }
        Next::Stay
    }
}

fn game(g: &mut GameSetup) {
    g.id("test");
    g.strings(&[("en", r#"{"kermis.game.test.title": "Test"}"#), ("ru", r#"{"kermis.game.test.title": "Тест"}"#)]);
    g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(5) });
    g.on_start(|_| Next::to(Play));
}

/// How many headers went to the host.
fn headers(t: &TestRoom) -> usize {
    t.host.calls.iter().filter(|(_, call)| matches!(call, Call::TabHeader(_))).count()
}

/// In the lobby, the next game and how many are in of how many can be, in
/// each language; in a game the game and its round, of a count or not; back
/// in the lobby the round and the standing forgotten. A header goes only
/// when it reads otherwise.
#[test]
fn the_line_says_how_many_or_which_round() {
    let mut t = TestRoom::new(game);
    let alice = t.join("Alice");
    t.run_ticks(3);
    assert_eq!(t.tab_line(Lang::En).as_deref(), Some("Test \u{b7} 1/8"));
    assert_eq!(t.tab_line(Lang::Ru).as_deref(), Some("Тест \u{b7} 1/8"));
    assert_eq!(headers(&t), 1, "once, however many ticks");
    t.join("Bob");
    t.run_ticks(1);
    assert_eq!(t.tab_line(Lang::En).as_deref(), Some("Test \u{b7} 2/8"));
    assert_eq!(t.tab_line(Lang::Ru).as_deref(), Some("Тест \u{b7} 2/8"));

    t.run_until_phase("Play", 50).expect("the game");
    t.run_ticks(1);
    assert_eq!(t.tab_line(Lang::En).as_deref(), Some("Test"));
    t.chat(alice, "r2/5");
    t.run_ticks(1);
    assert_eq!(t.tab_line(Lang::En).as_deref(), Some("Test \u{b7} round 2 of 5"));
    assert_eq!(t.tab_line(Lang::Ru).as_deref(), Some("Тест \u{b7} раунд 2 из 5"));
    t.chat(alice, "r3");
    t.chat(alice, "s");
    t.run_ticks(1);
    assert_eq!(t.tab_line(Lang::En).as_deref(), Some("Test \u{b7} round 3"));
    assert_eq!(t.standing().map(|rows| order(&rows)), Some(vec![2, 1]), "Bob's 2 over Alice's 1");

    t.chat(alice, "end");
    t.run_ticks(1);
    assert_eq!(t.standing(), None, "the game's standing went with it");
    assert_eq!(t.tab_line(Lang::En).as_deref(), Some("Test \u{b7} 2/8"));
    t.run_until_phase("Play", 50).expect("the next game");
    t.run_ticks(1);
    assert_eq!(t.tab_line(Lang::En).as_deref(), Some("Test"), "no round of the last game");
    let absent = |line: &String| line.contains("; English shown");
    assert!(t.warnings().iter().all(absent), "{:?}", t.warnings());
}

/// A game whose strings lack its name in a language is called by the English
/// one there, as every line is, and the log hears of it once, not each tick.
#[test]
fn a_game_with_no_name_in_a_language_has_its_english_one() {
    let mut t = TestRoom::new(|g| {
        g.id("test");
        g.strings(&[("en", r#"{"kermis.game.test.title": "Test"}"#)]);
        g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(5) });
        g.on_start(|_| Next::to(Play));
    });
    t.join("Alice");
    t.run_ticks(2);
    for lang in Lang::all() {
        assert_eq!(t.tab_line(lang).as_deref(), Some("Test \u{b7} 1/8"));
    }
    let absent = |lang: Lang| format!("kermis.game.test.*: no lang/{}.json; English shown", lang.code());
    assert_eq!(t.warnings(), Lang::all().skip(1).map(absent).collect::<Vec<_>>());
}
