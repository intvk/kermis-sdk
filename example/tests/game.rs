//! The game played without Minecraft: players are moved by the test, and
//! what the game did is in `t.host.calls`.

use gold_rush::{GOLD, POINTS, open};
use kermis_sdk::prelude::*;
use kermis_sdk::testing::{Call, TestRoom};

/// The block that is gold now: the last one set to it.
fn gold(t: &TestRoom) -> BlockPos {
    let set = t.host.calls.iter().rev().find_map(|(_, call)| match call {
        Call::Fill(at, _, block) if *block == GOLD => Some(*at),
        _ => None,
    });
    set.expect("a block turned to gold")
}

#[test]
fn the_first_to_have_the_points_wins() {
    let mut t = TestRoom::new(open);
    let alice = t.join("Alice");
    t.join("Bob");
    t.run_until_phase("Race", 500).expect("the game starts");
    for _ in 0..POINTS {
        assert_eq!(t.phase(), "Race");
        let at = gold(&t);
        t.move_player(alice, Pos::new(f64::from(at.x) + 0.5, f64::from(at.y) + 1.0, f64::from(at.z) + 0.5));
        t.run_ticks(2);
    }
    assert_eq!(t.phase(), "Ending");
    assert_eq!(t.titles().last().map(|(_, title)| title.as_str()), Some("Alice wins!"));
}

#[test]
fn whoever_is_left_alone_has_won() {
    let mut t = TestRoom::new(open);
    let alice = t.join("Alice");
    t.join("Bob");
    t.run_until_phase("Race", 500).expect("the game starts");
    t.leave(alice);
    t.run_ticks(1);
    assert_eq!(t.phase(), "Ending");
}
