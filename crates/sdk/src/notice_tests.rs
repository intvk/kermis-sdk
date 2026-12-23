//! Notices on the in-memory host: who sends one to whom, what it reads, and
//! that every line of the SDK's own is short enough for a toast.

use super::*;
use crate::testing::TestRoom;
use crate::{
    Audience, Event, GameSetup, Lang, Lobby, Next, NoTimer, PALETTE, Phase, Room, SceneryChoice, TeamSupport, Ticks,
    core_strings,
};

/// The notices since the first `from`, without their ticks.
fn since(t: &TestRoom, from: usize) -> Vec<(Audience, Notice)> {
    t.notices().into_iter().skip(from).map(|(_, to, notice)| (to, notice)).collect()
}

fn head(player: PlayerId) -> NoticeIcon {
    NoticeIcon::Head(player)
}

fn item(name: &'static str) -> NoticeIcon {
    NoticeIcon::Item(Item::new(name, 1))
}

/// Every line the SDK writes itself fits a toast in either language: the
/// host's line, every team's, now and from the next
/// game.
#[test]
fn every_line_of_the_sdks_own_fits_a_toast() {
    let strings = core_strings();
    let mut notices = vec![Notice::host()];
    for (slot, color) in (1..).zip(PALETTE) {
        for later in [false, true] {
            notices.push(Notice::team(crate::team_layout::team_name(slot), color, later, Text::default()));
        }
    }
    assert_eq!(notices.len(), 1 + 2 * PALETTE.len());
    let mut wide = Vec::new();
    for lang in Lang::all() {
        for notice in notices.iter().map(|notice| notice.rendered(|text| strings.text(lang, text))) {
            match notice.width() {
                Some(1..=MAX_NOTICE_WIDTH) => {}
                width => wide.push((notice.line, width)),
            }
        }
    }
    assert!(wide.is_empty(), "over {MAX_NOTICE_WIDTH} pixels: {wide:?}");
    assert!(strings.take_notes().is_empty(), "every line has its words in both languages");
}

/// A name is at most 16 printable characters past the space
/// (`kermis_proto::profile::valid_player_name`): sixteen of the widest fit
/// beside either sign.
#[test]
fn the_widest_name_fits_beside_its_sign() {
    let widest = ('!'..='~').max_by_key(|c| text_width(&c.to_string(), false).expect("a width")).expect("one");
    for sign in [NoticeSign::Plus, NoticeSign::Minus] {
        let name = String::from(widest).repeat(16);
        let notice = Notice::passing(PlayerId::from_raw(1), name, sign, Text::default());
        let width = notice.width().expect("every character has a width");
        // The sign's six pixels, the space's four, sixteen of seven.
        assert_eq!(width, 6 + 4 + 16 * 7);
        assert!(width <= MAX_NOTICE_WIDTH);
    }
}

/// A round that answers chat with a notice of its own, as wide as the line.
struct Talker;

impl Phase for Talker {
    type Timer = NoTimer;

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        if let Event::Chat(chat) = event {
            let icon = NoticeIcon::Head(chat.player);
            room.notice(chat.player, &Notice::new(icon, chat.text.clone(), "in full"));
        }
        Next::Stay
    }
}

/// A game in a landscape, which plays teams.
fn game(g: &mut GameSetup) {
    g.id("test");
    g.strings(&[("en", r#"{"kermis.game.test.title": "Test", "kermis.game.test.preset.classic": "Classic"}"#)]);
    g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(20) });
    g.teams(TeamSupport::Teams(2..=2));
    g.on_start(|room| {
        room.scenery(SceneryChoice::CrystalCanyon, 30.0, 60);
        Next::to(Talker)
    });
}

/// Who comes and who leaves: the head, the sign and the name, and for a
/// player without the pack the line with the head count, in chat.
#[test]
fn the_lobby_shows_who_came_and_who_left() {
    let mut t = TestRoom::new(game);
    let alice = t.join("Alice");
    t.run_ticks(1);
    let came = |player, name: &str, full: &str| Notice {
        icon: head(player),
        sign: Some(NoticeSign::Plus),
        line: name.into(),
        without_pack: full.into(),
    };
    assert_eq!(since(&t, 0), [(Audience::All, came(alice, "Alice", "Alice joined (1/8)"))]);
    // In the countdown as in the lobby.
    let bob = t.join("Bob");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    t.leave(bob);
    t.run_ticks(1);
    let left = Notice { sign: Some(NoticeSign::Minus), ..came(bob, "Bob", "Bob left (1/8)") };
    assert_eq!(
        since(&t, 1),
        [(Audience::All, came(bob, "Bob", "Bob joined (2/8)")), (Audience::All, left)],
        "a name is still known in the tick of the leave"
    );
    // Each in their language.
    t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    let lines: Vec<(Audience, Text)> = since(&t, 3).into_iter().map(|(to, notice)| (to, notice.without_pack)).collect();
    assert_eq!(
        lines,
        [
            (Audience::Lang(Lang::En), "Boris joined (2/8)".into()),
            (Audience::Lang(Lang::Ru), "Boris заходит (2/8)".into())
        ]
    );
    assert!(t.host.calls.iter().all(|(_, call)| !matches!(call, crate::testing::Call::Message(..))), "not in chat");
}

/// A game starts in its landscape without a word: a name in the corner at
/// every start was only noise.
#[test]
fn a_landscape_comes_without_a_notice() {
    let mut t = TestRoom::new(game);
    t.join("Alice");
    t.join("Bob");
    t.run_until_phase("Talker", 50).expect("the game");
    assert!(t.host.calls.iter().any(|(_, call)| matches!(call, crate::testing::Call::Scenery(Some(_)))));
    assert_eq!(since(&t, 2), []);
}

/// Put on another team by somebody else, a player is told it, in the lobby as
/// it is and in a game as it will be; nobody is told of a move of their own,
/// nor of one that changes nothing.
#[test]
fn a_player_hears_of_a_team_somebody_else_put_them_on() {
    let mut t = TestRoom::new(game);
    let alice = t.join("Alice");
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    let from = t.notices().len();
    t.command(alice, "team 2");
    t.command(boris, "team 2");
    t.command(alice, "team Boris 2");
    t.run_ticks(1);
    assert_eq!(since(&t, from), [], "their own moves, and no move");
    t.command(alice, "team Boris 1");
    t.run_ticks(1);
    let team = |wool, line: &str, full: &str| {
        (Audience::Player(boris), Notice::new(item(wool), line.to_string(), full.to_string()))
    };
    assert_eq!(since(&t, from), [team("minecraft:red_wool", "Команда: Красные", "Boris теперь в команде «Красные».")]);
    t.run_until_phase("Talker", 50).expect("the game");
    let from = t.notices().len();
    t.command(alice, "team Boris 2");
    t.run_ticks(1);
    let later = "Boris будет в команде «Синие» со следующей игры.";
    assert_eq!(since(&t, from), [team("minecraft:blue_wool", "След. игра: Синие", later)]);
}

/// A line the client would split, and so show late, is sent with a warning.
#[test]
fn a_line_too_wide_for_a_toast_is_warned_of() {
    let mut t = TestRoom::new(game);
    let alice = t.join("Alice");
    t.join("Bob");
    t.run_until_phase("Talker", 50).expect("the game");
    let from = t.notices().len();
    // Six pixels each: 120, then 126.
    t.chat(alice, &"n".repeat(20));
    t.run_ticks(1);
    let wide = |t: &TestRoom| t.warnings().into_iter().filter(|line| line.contains("pixels")).collect::<Vec<_>>();
    assert_eq!(wide(&t), [""; 0]);
    t.chat(alice, &"n".repeat(21));
    t.run_ticks(1);
    assert_eq!(since(&t, from).len(), 2);
    assert!(wide(&t)[0].contains("126 pixels"), "{:?}", t.warnings());
}
