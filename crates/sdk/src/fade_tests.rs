//! Full-screen effects on the in-memory host: the game's own list and a
//! fade in front of it, sent as one list when it changes; a fade steps on
//! through phase changes and ends by itself, at `stop_fade`, at a new game
//! or when its player leaves.

use crate::testing::{Call, TestRoom};
use crate::{Event, Fade, GameSetup, Intro, Lobby, Next, NoTimer, Perm, Phase, PlayerId, Room, Script, Ticks};

/// Three levels in over two ticks, held three, out over four: `a:1` at 0,
/// `a:2` at 1, `a:3` at 2; `a:2` at 5, `a:1` at 7, off at 9.
fn ladder() -> Fade {
    Fade::ladder(&["a:1", "a:2", "a:3"], Ticks(2), Ticks(3), Ticks(4))
}

/// What the ladder shows, by tick after its start, as the client is sent
/// it with no list of the game's own.
fn ladder_sent(from: u64) -> Vec<(u64, Vec<String>)> {
    let steps = [(0, "a:1"), (1, "a:2"), (2, "a:3"), (5, "a:2"), (7, "a:1")];
    let mut sent: Vec<(u64, Vec<String>)> = steps.iter().map(|&(at, id)| (from + at, vec![id.to_string()])).collect();
    sent.push((from + 9, Vec::new()));
    sent
}

/// Does what it is told: `/own` sets the game's list to its words, `/fade`
/// starts [`ladder`], `/stop` ends it, `/script` moves on to a Script that
/// waits and comes back (and hears nothing meanwhile), `/intro` to one with
/// the match intro, `/restart` back to the lobby.
struct Shade;

impl Phase for Shade {
    type Timer = NoTimer;

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        let Event::Command(command) = event else { return Next::Stay };
        let player = command.player;
        match command.name.as_str() {
            "own" => room.post_effects(player, &command.words().collect::<Vec<_>>()),
            "fade" => room.fade(player, ladder()),
            "stop" => room.stop_fade(player),
            "script" => return Next::to(Script::new().wait(Ticks(20)).then(|_| Next::to(Shade))),
            "intro" => {
                let intro = Intro::players(room.players()).lasting(Ticks(4));
                return Next::to(Script::new().intro(intro).then(|_| Next::to(Shade)));
            }
            "restart" => return Next::restart(),
            _ => {}
        }
        Next::Stay
    }
}

/// A room with Alice and Bob in [`Shade`].
fn shading() -> (TestRoom, PlayerId, PlayerId) {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(1) });
        for name in ["own", "fade", "stop", "script", "intro", "restart"] {
            g.command(name, name, Perm::Everyone);
        }
        g.on_start(|_room| Next::to(Shade));
    });
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    assert!(t.run_until_phase("Shade", 10).is_some());
    (t, alice, bob)
}

/// A player types a command, and it runs: the tick it ran in.
fn type_in(t: &mut TestRoom, player: PlayerId, line: &str) -> u64 {
    assert!(t.command(player, line), "{line}");
    t.run_ticks(1);
    t.game.ticks() - 1
}

/// Every effect list one player was sent, with its tick, from tick `from`.
fn sent(t: &TestRoom, player: PlayerId, from: u64) -> Vec<(u64, Vec<String>)> {
    t.host
        .calls
        .iter()
        .filter_map(|(tick, call)| match call {
            Call::PostEffects(to, effects) if *to == player && *tick >= from => Some((*tick, effects.clone())),
            _ => None,
        })
        .collect()
}

fn list(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

#[test]
fn a_fade_steps_on_the_ticks_its_steps_fall_on_and_ends_by_itself() {
    let (mut t, alice, bob) = shading();
    let from = type_in(&mut t, alice, "fade");
    t.run_ticks(20);
    assert_eq!(sent(&t, alice, 0), ladder_sent(from), "a list each time it changes, none after the end");
    assert!(sent(&t, bob, 0).is_empty(), "Alice's alone");
}

/// A ladder's steps by its own rule: a level every `fade_in / (levels - 1)`
/// ticks in, every `fade_out / (levels - 1)` out, rounded down, and levels
/// that fall on one tick show the last of them.
#[test]
fn a_ladder_spreads_its_levels_evenly_and_one_level_is_in_and_out() {
    let six: Vec<String> = (1..=6).map(|level| format!("a:{level}")).collect();
    let spleef = Fade::ladder(&six, Ticks(5), Ticks(25), Ticks(10));
    let mut expected = Fade::new();
    for level in 1..=6u32 {
        expected = expected.show(Ticks(level - 1), format!("a:{level}"));
    }
    for (step, level) in (1..=5u32).rev().enumerate() {
        expected = expected.show(Ticks(30 + 2 * step as u32), format!("a:{level}"));
    }
    assert_eq!(spleef, expected.off(Ticks(40)));

    let rushed = Fade::ladder(&["a:1", "a:2", "a:3"], Ticks(1), Ticks(0), Ticks(0));
    // In: a:1 and a:2 on tick 0, a:3 on 1; held for none, and out on 1
    // too: the last step of tick 1 is off.
    assert_eq!(rushed, Fade::new().show(Ticks(0), "a:2").off(Ticks(1)));
    let one = Fade::ladder(&["a:1"], Ticks(3), Ticks(2), Ticks(4));
    assert_eq!(one, Fade::new().show(Ticks(0), "a:1").off(Ticks(9)));
    assert_eq!(Fade::ladder::<&str>(&[], Ticks(3), Ticks(2), Ticks(4)), Fade::new());
}

#[test]
fn a_fade_runs_on_through_a_phase_change() {
    let (mut t, alice, _) = shading();
    let from = type_in(&mut t, alice, "fade");
    type_in(&mut t, alice, "script");
    assert_eq!(t.phase(), "Script");
    t.run_ticks(15);
    assert_eq!(t.phase(), "Script", "the whole fade inside the Script");
    assert_eq!(sent(&t, alice, 0), ladder_sent(from));
}

/// The fade goes first, the game's own list after it; the game's list set
/// to none leaves the fade running, and the fade's end leaves the game's
/// list.
#[test]
fn a_fade_shows_in_front_of_the_games_own_list_which_cannot_clear_it() {
    let (mut t, alice, _) = shading();
    let own = type_in(&mut t, alice, "own x:1 x:2");
    let from = type_in(&mut t, alice, "fade");
    t.run_ticks(2);
    let cleared = type_in(&mut t, alice, "own");
    t.run_ticks(10);
    let expected = vec![
        (own, list(&["x:1", "x:2"])),
        (from, list(&["a:1", "x:1", "x:2"])),
        (from + 1, list(&["a:2", "x:1", "x:2"])),
        (from + 2, list(&["a:3", "x:1", "x:2"])),
        (cleared, list(&["a:3"])),
        (from + 5, list(&["a:2"])),
        (from + 7, list(&["a:1"])),
        (from + 9, Vec::new()),
    ];
    assert_eq!(sent(&t, alice, 0), expected);

    let own = type_in(&mut t, alice, "own x:1");
    let from = type_in(&mut t, alice, "fade");
    t.run_ticks(10);
    assert_eq!(sent(&t, alice, own).last(), Some(&(from + 9, list(&["x:1"]))), "back to the game's own");
}

#[test]
fn stop_fade_ends_it_at_once_and_a_new_fade_replaces_the_old() {
    let (mut t, alice, _) = shading();
    type_in(&mut t, alice, "own x:1");
    let first = type_in(&mut t, alice, "fade");
    t.run_ticks(1);
    let second = type_in(&mut t, alice, "fade");
    assert_eq!(sent(&t, alice, first + 1), [(first + 1, list(&["a:2", "x:1"])), (second, list(&["a:1", "x:1"]))]);
    t.run_ticks(1);
    let stopped = type_in(&mut t, alice, "stop");
    t.run_ticks(20);
    assert_eq!(sent(&t, alice, stopped), [(stopped, list(&["x:1"]))], "nothing of it after");
    let again = type_in(&mut t, alice, "stop");
    assert!(sent(&t, alice, again).is_empty(), "no fade, nothing to stop");
}

/// A new game ends every fade, and leaves the game's own list as it was;
/// a player who leaves takes theirs along.
#[test]
fn a_new_game_and_a_leave_end_a_fade() {
    let (mut t, alice, bob) = shading();
    type_in(&mut t, alice, "own x:1");
    type_in(&mut t, alice, "fade");
    type_in(&mut t, bob, "fade");
    let restarted = type_in(&mut t, alice, "restart");
    assert_ne!(t.phase(), "Shade", "through the lobby");
    t.run_ticks(20);
    assert_eq!(sent(&t, alice, restarted), [(restarted, list(&["x:1"]))]);
    assert_eq!(sent(&t, bob, restarted), [(restarted, Vec::new())]);

    assert!(t.run_until_phase("Shade", 10).is_some());
    let from = type_in(&mut t, bob, "fade");
    t.leave(bob);
    t.run_ticks(20);
    assert_eq!(sent(&t, bob, from), [(from, list(&["a:1"]))], "nothing to somebody gone");
}

#[test]
fn nothing_is_sent_while_what_a_player_sees_stays_the_same() {
    let (mut t, alice, _) = shading();
    let own = type_in(&mut t, alice, "own x:1");
    type_in(&mut t, alice, "own x:1");
    assert_eq!(sent(&t, alice, 0), [(own, list(&["x:1"]))], "the same list twice is sent once");

    let from = type_in(&mut t, alice, "fade");
    t.run_ticks(2);
    // Held at a:3 from 2 to 5: the game's list set again meanwhile, and the
    // fade's ticks between its steps, send nothing.
    type_in(&mut t, alice, "own x:1");
    t.run_ticks(10);
    let ticks: Vec<u64> = sent(&t, alice, from).into_iter().map(|(tick, _)| tick).collect();
    assert_eq!(ticks, [from, from + 1, from + 2, from + 5, from + 7, from + 9]);
}

/// The match intro's screen turns the client's effects off as it goes, so
/// the SDK no longer knows what it has: the game's list set again after it
/// goes, even unchanged.
#[test]
fn the_games_list_goes_again_after_the_match_intro() {
    let (mut t, alice, _) = shading();
    type_in(&mut t, alice, "own x:1");
    type_in(&mut t, alice, "intro");
    assert!(t.run_until_phase("Shade", 100).is_some());
    let again = type_in(&mut t, alice, "own x:1");
    assert_eq!(sent(&t, alice, again), [(again, list(&["x:1"]))]);
}
