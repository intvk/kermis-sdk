//! Mannequins and the camera on the in-memory host: what crosses, and when
//! the SDK gives views back and takes mannequins away.

use crate::testing::{Call, TestRoom};
use crate::{
    Camera, Ending, Event, GameSetup, Lobby, Mannequin, Next, NoTimer, Phase, PlayerId, Pos, Room, Skin, Ticks, look_at,
};

/// Where the verbs stand a mannequin.
const AT: Pos = Pos::new(3.0, 65.0, 0.0);

fn player(text: &str) -> PlayerId {
    PlayerId::from_raw(text.parse().expect("a player number"))
}

/// A phase driven by chat lines, one verb each: `stand <id>`, `drop <id>`,
/// `in <who> <id>`, `sky <who>`, `back <who>`, `next`, `end`.
struct Stage;

impl Phase for Stage {
    type Timer = NoTimer;

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        let Event::Chat(chat) = event else { return Next::Stay };
        let words: Vec<&str> = chat.text.split(' ').collect();
        match words.as_slice() {
            ["stand", id] => room.mannequin(*id, Mannequin::new(AT, 90.0).skin(Skin::Of(chat.player)).name("Statue")),
            ["drop", id] => room.remove_mannequin(*id),
            ["in", who, id] => room.camera(player(who), Camera::mannequin(*id)),
            ["sky", who] => room.camera(player(who), Camera::looking_at(Pos::new(0.0, 80.0, 0.0), AT)),
            ["back", who] => room.reset_camera(player(who)),
            ["next"] => return Next::to(Stage),
            ["end"] => return Next::end(Ending::none("Over").lasting(Ticks(1))),
            _ => {}
        }
        Next::Stay
    }
}

/// A started game with Alice and Bob in it.
fn started() -> (TestRoom, PlayerId, PlayerId) {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(0) });
        g.on_start(|_| Next::to(Stage));
    });
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    t.run_until_phase("Stage", 10).expect("the game starts");
    (t, alice, bob)
}

/// Alice says each line in its own tick.
fn say(t: &mut TestRoom, who: PlayerId, lines: &[&str]) {
    for line in lines {
        t.chat(who, line);
        t.run_ticks(1);
    }
}

fn camera_calls(t: &TestRoom) -> Vec<(PlayerId, Option<Camera>)> {
    let calls = t.host.calls.iter().filter_map(|(_, call)| match call {
        Call::Camera(player, camera) => Some((*player, camera.clone())),
        _ => None,
    });
    calls.collect()
}

#[test]
fn a_mannequin_crosses_as_the_game_made_it_and_goes_under_its_id() {
    let (mut t, alice, _) = started();
    say(&mut t, alice, &["stand a", "drop a", "drop a"]);
    let made = Mannequin::new(AT, 90.0).skin(Skin::Of(alice)).name("Statue");
    let mannequins: Vec<Call> =
        t.host.calls.iter().map(|(_, call)| call.clone()).filter(|call| matches!(call, Call::Mannequin(..))).collect();
    assert_eq!(
        mannequins,
        [
            Call::Mannequin("a".into(), Some(made)),
            Call::Mannequin("a".into(), None),
            // The host ignores an id with none, as it ignores a bar's.
            Call::Mannequin("a".into(), None),
        ]
    );
    assert!(t.host.mannequins.is_empty());
}

#[test]
fn a_mannequin_outlives_a_phase_and_the_ending_and_goes_back_to_the_lobby() {
    let (mut t, alice, _) = started();
    say(&mut t, alice, &["stand a", "next"]);
    assert!(t.host.mannequins.contains_key("a"), "through a phase change");
    say(&mut t, alice, &["end"]);
    assert_eq!(t.phase(), "Ending");
    assert!(t.host.mannequins.contains_key("a"), "the Ending still shows it");
    // The lobby (which starts the next game at once here) takes it away.
    for _ in 0..100 {
        if t.host.calls.iter().any(|(_, call)| *call == Call::RemoveMannequins) {
            break;
        }
        t.run_ticks(1);
    }
    assert!(t.host.calls.iter().any(|(_, call)| *call == Call::RemoveMannequins), "back to the lobby");
    assert!(t.host.mannequins.is_empty());
}

#[test]
fn a_mannequin_stays_when_the_player_whose_skin_it_wears_leaves() {
    let (mut t, alice, bob) = started();
    say(&mut t, bob, &["stand b"]);
    t.leave(bob);
    t.run_ticks(1);
    assert_eq!(t.host.mannequins["b"].skin, Skin::Of(bob));
    assert!(!t.host.calls.iter().any(|(_, call)| matches!(call, Call::Mannequin(_, None))));
    let _ = alice;
}

#[test]
fn a_phase_change_gives_back_every_view_it_moved_once() {
    let (mut t, alice, bob) = started();
    say(&mut t, alice, &["stand a", "in 1 a", "sky 2", "sky 2", "next"]);
    let sky = Camera::looking_at(Pos::new(0.0, 80.0, 0.0), AT);
    assert_eq!(
        camera_calls(&t),
        [
            (alice, Some(Camera::mannequin("a"))),
            (bob, Some(sky.clone())),
            (bob, Some(sky)),
            // The next phase is entered with both views back, each once.
            (alice, None),
            (bob, None),
        ]
    );
    assert!(t.host.cameras.is_empty());
    // Nobody's view is away any more: a change of phase sends nothing.
    say(&mut t, alice, &["next"]);
    assert_eq!(camera_calls(&t).len(), 5);
}

#[test]
fn a_view_comes_back_on_request_once_and_never_for_somebody_not_here() {
    let (mut t, alice, bob) = started();
    say(&mut t, alice, &["stand a", "in 1 a", "back 1", "back 1", "back 2", "in 9 a"]);
    assert_eq!(camera_calls(&t), [(alice, Some(Camera::mannequin("a"))), (alice, None)]);
    let _ = bob;
}

#[test]
fn taking_a_mannequin_away_gives_back_the_views_on_it_and_the_ending_gives_back_the_rest() {
    let (mut t, alice, bob) = started();
    say(&mut t, alice, &["stand a", "in 1 a", "sky 2", "drop a"]);
    assert_eq!(t.host.cameras.keys().copied().collect::<Vec<_>>(), [bob], "the host gave Alice hers");
    say(&mut t, alice, &["end"]);
    assert!(t.host.cameras.is_empty());
}

#[test]
fn a_leaver_is_forgotten_and_given_nothing_back() {
    let (mut t, alice, bob) = started();
    say(&mut t, alice, &["sky 2"]);
    t.leave(bob);
    t.run_ticks(1);
    say(&mut t, alice, &["next"]);
    assert_eq!(camera_calls(&t), [(bob, Some(Camera::looking_at(Pos::new(0.0, 80.0, 0.0), AT)))]);
}

#[test]
fn look_at_points_the_way_vanilla_angles_go() {
    let o = Pos::new(0.0, 0.0, 0.0);
    let round = |(yaw, pitch): (f32, f32)| (yaw.round(), pitch.round());
    assert_eq!(round(look_at(o, Pos::new(0.0, 0.0, 5.0))), (0.0, 0.0), "south");
    assert_eq!(round(look_at(o, Pos::new(-5.0, 0.0, 0.0))), (90.0, 0.0), "west");
    assert_eq!(round(look_at(o, Pos::new(0.0, 0.0, -5.0))), (180.0, 0.0), "north");
    assert_eq!(round(look_at(o, Pos::new(5.0, 0.0, 0.0))), (270.0, 0.0), "east");
    assert_eq!(round(look_at(o, Pos::new(0.0, -3.0, 0.0))), (0.0, 90.0), "straight down");
    assert_eq!(round(look_at(o, Pos::new(0.0, 3.0, 0.0))), (0.0, -90.0), "straight up");
    assert_eq!(look_at(o, o), (0.0, 0.0));
}
