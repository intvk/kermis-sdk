//! What the SDK itself answers in chat, by its mark: each command's answers,
//! the check's, who started the game; names apart from words; and what a game
//! says, which has no mark.

use kermis_lang::{Line, Span};

use crate::answer::{Answer, Mark};
use crate::testing::{Call, TestRoom};
use crate::{Arg, Audience, GameSetup, Lang, Lobby, Next, Perm, PlayerId, Script, TeamSupport, Ticks, tr};

/// The answers since `from` calls: to whom, the mark and the lines.
fn since(t: &TestRoom, from: usize) -> Vec<(Audience, Answer)> {
    t.host.calls[from..]
        .iter()
        .filter_map(|(_, call)| match call {
            Call::Answer(to, answer) => Some((*to, answer.clone())),
            _ => None,
        })
        .collect()
}

/// The mark and the lines of the one answer to a command, which is for whoever
/// sent it and is all the chat it made.
fn answered(t: &mut TestRoom, player: PlayerId, name: &str, args: &str) -> (Mark, Vec<String>) {
    let from = t.host.calls.len();
    t.command(player, format!("{name} {args}").trim_end());
    t.run_ticks(1);
    let answers = since(t, from);
    let [(to, answer)] = answers.as_slice() else { panic!("/{name} {args}: {answers:?}") };
    assert_eq!(*to, Audience::Player(player), "/{name} {args}");
    let plain = t.host.calls[from..].iter().any(|(_, call)| matches!(call, Call::Message(..)));
    assert!(!plain, "/{name} {args}: nothing beside the answer");
    (answer.mark, answer.lines.iter().map(Line::text).collect())
}

fn teams() -> TestRoom {
    let declare = |g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", r#"{ "kermis.game.test.title": "Test", "kermis.game.test.preset.classic": "Classic" }"#)]);
        g.teams(TeamSupport::Teams(2..=4));
        g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(200) });
        g.start_command(Perm::Owner);
        g.on_start(|_| Next::to(Script::new().wait(Ticks(1)).broadcast("Go")));
    };
    TestRoom::new(declare)
}

#[test]
fn each_answer_to_a_command_has_the_mark_of_its_kind() {
    let mut t = teams();
    let [alice, bob] = ["Red", "Bob"].map(|name| t.join(name));
    t.run_ticks(1);
    for (player, name, args, mark) in [
        (alice, "settings", "", Mark::Info),
        (alice, "settings", "advanced", Mark::Info),
        (alice, "settings", "teams", Mark::Info),
        (alice, "settings", "nothing", Mark::No),
        (alice, "set", "", Mark::Info),
        (alice, "set", "teams 3", Mark::Done),
        (alice, "set", "teams 9", Mark::No),
        (alice, "set", "nothing 1", Mark::No),
        (bob, "set", "teams 2", Mark::No),
        (alice, "mode", "", Mark::Info),
        (alice, "mode", "classic", Mark::Done),
        (alice, "mode", "nothing", Mark::No),
        (bob, "preset", "classic", Mark::No),
        (alice, "team", "", Mark::Info),
        (alice, "team", "a b c", Mark::Info),
        (alice, "team", "blue", Mark::Done),
        (alice, "team", "9", Mark::No),
        (alice, "team", "Nobody red", Mark::No),
        (bob, "team", "Red red", Mark::No),
        (bob, "start", "", Mark::No),
    ] {
        assert_eq!(answered(&mut t, player, name, args).0, mark, "/{name} {args}");
    }
}

/// A listing is one answer, whose one mark is the whole of it.
#[test]
fn a_listing_is_one_answer_of_many_lines() {
    let mut t = teams();
    let [alice, _] = ["Alice", "Bob"].map(|name| t.join(name));
    t.run_ticks(1);
    let (mark, lines) = answered(&mut t, alice, "team", "");
    assert_eq!((mark, lines.len()), (Mark::Info, 3), "{lines:?}");
    assert_eq!(answered(&mut t, alice, "settings", "teams").1.len(), 3);
}

/// `/start`: a Failure is refused, a Warning asks for another with what to
/// look at first and how last, and a start is told to everybody.
#[test]
fn the_checks_answers_and_who_started_have_their_marks() {
    let mut t = teams();
    let alice = t.join("Alice");
    t.run_ticks(1);
    let (mark, lines) = answered(&mut t, alice, "start", "");
    assert_eq!(mark, Mark::No);
    assert!(lines[0].starts_with("Can't start: "), "{lines:?}");

    // Three against one.
    for name in ["Bob", "Carol", "Dave"] {
        t.join(name);
    }
    t.command(alice, "team Bob red");
    t.run_ticks(1);
    let (mark, lines) = answered(&mut t, alice, "start", "");
    assert_eq!((mark, lines.len()), (Mark::Warning, 2), "{lines:?}");
    assert!(lines[1].starts_with("Send /start again"), "{lines:?}");

    let from = t.host.calls.len();
    t.command(alice, "start");
    t.run_ticks(3);
    let name = Span::Name("Alice".into());
    let started = Line { spans: vec![name, Span::Words(" started the game".into())] };
    assert_eq!(since(&t, from), [(Audience::All, Answer { mark: Mark::Info, lines: vec![started] })]);
    // What the game says is said as ever.
    let game: Vec<_> = t.host.calls[from..].iter().filter(|(_, call)| matches!(call, Call::Message(..))).collect();
    assert_eq!(game.len(), 1);
    assert_eq!(game[0].1, Call::Message(Audience::All, "Go".into()));
}

/// A name is a piece of its own wherever the line has it, a team of the same
/// name words as before.
#[test]
fn a_name_is_apart_from_the_same_word() {
    let mut t = teams();
    let [red, bob] = ["Red", "Bob"].map(|name| t.join(name));
    t.run_ticks(1);
    t.command(red, "team Bob red");
    let from = t.host.calls.len();
    t.command(red, "team");
    t.run_ticks(1);
    let answers = since(&t, from);
    let (_, listing) = answers.last().expect("a listing");
    let (words, name) = (|words: &str| Span::Words(words.into()), |name: &str| Span::Name(name.into()));
    assert_eq!(listing.lines[1].spans, [words("Red: "), name("Red"), words(", "), name("Bob")], "{bob:?}");
    assert_eq!(listing.lines[2].spans, [words("Blue: nobody")]);
}

/// A line in pieces is the line in one, whatever is in it, a text within a
/// text too.
#[test]
fn a_line_in_pieces_says_what_the_text_does() {
    let strings = crate::core_strings();
    let inner = tr!("kermis.global.ending.wins", name = Arg::name("Al"));
    let outer = tr!("kermis.global.check.start_refused", reason = inner);
    let line = strings.line(Lang::En, &outer);
    let wanted = [Span::Words("Can't start: ".into()), Span::Name("Al".into()), Span::Words(" wins!".into())];
    assert_eq!(line.spans, wanted);
    assert_eq!(line.text(), strings.text(Lang::En, &outer));
    // Typed by a player, braces are words.
    let typed = tr!("kermis.global.settings.no_key", key = "{name}");
    assert_eq!(strings.line(Lang::En, &typed).spans.len(), 1);
}

/// What a player typed is said back short, so the answer's own words after it
/// are there to read; characters are counted, not bytes.
#[test]
fn long_words_are_said_back_cut() {
    let mut t = teams();
    let alice = t.join("Alice");
    t.run_ticks(1);
    let (long, cut) = ("ы".repeat(200), format!("{}…", "ы".repeat(32)));
    for (name, args) in [
        ("settings", long.clone()),
        ("set", format!("{long} 1")),
        ("mode", long.clone()),
        ("team", long.clone()),
        ("team", format!("{long} red")),
    ] {
        let (mark, lines) = answered(&mut t, alice, name, &args);
        assert_eq!((mark, lines.len()), (Mark::No, 1), "/{name}");
        assert!(lines[0].contains(&cut) && !lines[0].contains(&"ы".repeat(33)), "/{name}: {lines:?}");
    }
    assert_eq!(crate::typed(&"x".repeat(32)), "x".repeat(32));
}

/// The signs are what a player without the pack tells the kinds apart by.
#[test]
fn no_two_marks_look_alike() {
    for (at, mark) in Mark::ALL.into_iter().enumerate() {
        assert!(mark.sign().ends_with(' ') && mark.sign().chars().count() == 2, "{mark:?}");
        for other in &Mark::ALL[..at] {
            assert!(mark.sign() != other.sign() && mark.color() != other.color(), "{mark:?} and {other:?}");
        }
    }
}
