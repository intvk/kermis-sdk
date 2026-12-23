//! Boss bars, particles and teams on the in-memory host.

use crate::testing::{Call, TestRoom};
use crate::{
    Audience, Bossbar, BossbarColor, BossbarStyle, Color, Ending, Event, GameSetup, HudLine, HudPart, Icon, Lobby,
    MAX_TEAMS, Next, NoTimer, Particle, Phase, PlayerId, Pos, Room, TeamLook, Ticks,
};
use crate::{Lang, PerLang, Text, tr};

/// The HUD line the `hud` verbs show: a panel, an icon, coloured text.
fn timer() -> HudLine {
    HudLine::new().panel(40).gap(4).icon(Icon::Clock).gap(2).colored("4:59", Color::Gold).gap(4)
}

/// A phase driven by chat lines, one verb each, so a test says what the
/// game does: `bar`, `bar2`, `unbar`, `sparks`, `teams`, `join red <n>` and
/// so on. The ids a verb names are players by their raw number.
struct Show;

fn player(text: &str) -> PlayerId {
    PlayerId::from_raw(text.parse().expect("a player number"))
}

impl Phase for Show {
    type Timer = NoTimer;

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        let Event::Chat(chat) = event else { return Next::Stay };
        let words: Vec<&str> = chat.text.split(' ').collect();
        match words.as_slice() {
            ["bar"] => room.bossbar("timer", Bossbar::new("Time left").progress(0.5).color(BossbarColor::Red)),
            ["bar2"] => room.bossbar("timer", Bossbar::new("Hurry").progress(0.25).style(BossbarStyle::Notched10)),
            ["unbar"] => room.remove_bossbar("timer"),
            ["hudbar"] => room.bossbar("timer", Bossbar::new(timer()).color(BossbarColor::Yellow)),
            ["hud", who] => room.actionbar_hud(player(who), &timer()),
            ["hudall"] => room.actionbar_hud_all(timer()),
            ["next"] => return Next::to(Show),
            ["sparks"] => room.particles(Pos::new(1.0, 66.0, 1.0), Particle::HappyVillager, 30),
            ["make", id, name, color] => {
                let color = if *color == "red" { Color::Red } else { Color::Blue };
                room.team_create(*id, *name, color);
            }
            ["maketr", id] => room.team_create(*id, tr!("kermis.game.test.team"), Color::Red),
            ["join", id, who] => room.team_join(player(who), id),
            ["ask", who] => {
                let who = player(who);
                let text = format!(
                    "ask {:?} {:?} {:?}",
                    room.team_of(who),
                    room.team_players("red"),
                    room.team_players("none")
                );
                room.broadcast(text);
            }
            ["leave", who] => room.team_leave(player(who)),
            ["suffix", who, text] => room.set_suffix(player(who), Some(Text::from(*text))),
            ["unsuffix", who] => room.set_suffix(player(who), None),
            ["win", id] => return Next::end(Ending::team(*id).lasting(Ticks(5))),
            ["end"] => return Next::end(Ending::none("Over").lasting(Ticks(1))),
            _ => {}
        }
        Next::Stay
    }
}

const EN: &str = r#"{ "kermis.game.test.team": "Reds" }"#;
const RU: &str = r#"{ "kermis.game.test.team": "Красные" }"#;

fn show() -> TestRoom {
    TestRoom::new(|g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", EN), ("ru", RU)]);
        g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(0) });
        g.on_start(|_| Next::to(Show));
    })
}

/// A started game and its first player.
fn started() -> (TestRoom, PlayerId) {
    let mut t = show();
    let alice = t.join("Alice");
    t.run_until_phase("Show", 10).expect("the game starts");
    (t, alice)
}

fn look(id: &str, name: &str, color: Color) -> TeamLook {
    TeamLook { id: id.to_string(), name: PerLang::same(name.to_string()), color }
}

// --- HUD lines ------------------------------------------------------------------

#[test]
fn a_hud_line_is_its_parts_in_order_and_reads_as_its_text() {
    let line = timer();
    assert_eq!(
        line.parts,
        [
            HudPart::Panel(40),
            HudPart::Gap(4),
            HudPart::Icon(Icon::Clock),
            HudPart::Gap(2),
            HudPart::Text { text: "4:59".into(), color: Some(Color::Gold) },
            HudPart::Gap(4),
        ]
    );
    assert_eq!(line.plain(), "4:59");
    // Plain text is a line of one text part, so a bar's title reads the same.
    assert_eq!(HudLine::from("Time left").parts, [HudPart::Text { text: "Time left".into(), color: None }]);
    assert_eq!(Bossbar::new("Time left").title, HudLine::new().text("Time left"));
}

#[test]
fn hud_lines_reach_the_host_whole_for_one_player_or_all_and_as_a_bar_title() {
    let (mut t, alice) = started();
    t.chat(alice, &format!("hud {}", alice.raw()));
    t.chat(alice, "hudall");
    t.chat(alice, "hudbar");
    t.run_ticks(1);
    let lines: Vec<_> = t
        .host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::ActionbarHud(to, line) => Some((*to, line.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(lines, [(Audience::Player(alice), timer()), (Audience::All, timer())]);
    assert_eq!(t.host.bossbars["timer"].get(Lang::En).title, timer());
}

// --- Boss bars ------------------------------------------------------------------

#[test]
fn a_bossbar_is_made_changed_and_removed_by_its_id() {
    let (mut t, alice) = started();
    t.chat(alice, "bar");
    t.run_ticks(1);
    assert_eq!(
        t.host.bossbars.get("timer"),
        Some(&PerLang::same(Bossbar {
            title: "Time left".into(),
            progress: 0.5,
            color: BossbarColor::Red,
            style: BossbarStyle::Solid
        }))
    );
    t.chat(alice, "bar2");
    t.run_ticks(1);
    assert_eq!(t.host.bossbars.len(), 1);
    assert_eq!(t.host.bossbars["timer"].get(Lang::En).title.plain(), "Hurry");
    t.chat(alice, "unbar");
    t.run_ticks(1);
    assert!(t.host.bossbars.is_empty());
}

#[test]
fn a_bossbar_survives_a_phase_change_and_a_restart_removes_it() {
    let (mut t, alice) = started();
    t.chat(alice, "bar");
    t.run_ticks(1);
    t.chat(alice, "next");
    t.run_ticks(1);
    assert_eq!(t.host.bossbars.len(), 1, "a phase change is not the end of the display");
    t.chat(alice, "end");
    // The lobby is back and, with one player enough, starts the game anew
    // in the same tick: what the restart took down is what shows it.
    t.run_ticks(10);
    assert_eq!(t.phase(), "Show");
    assert!(t.host.bossbars.is_empty());
}

// --- Particles ------------------------------------------------------------------

#[test]
fn particles_reach_the_host_as_asked() {
    let (mut t, alice) = started();
    t.chat(alice, "sparks");
    t.run_ticks(1);
    let sent: Vec<_> = t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Particles(..))).collect();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1, Call::Particles(Pos::new(1.0, 66.0, 1.0), Particle::HappyVillager, 30));
}

// --- Teams ----------------------------------------------------------------------

#[test]
fn players_are_put_on_teams_and_moved_between_them() {
    let (mut t, alice) = started();
    let bob = t.join("Bob");
    t.run_ticks(1);
    t.chat(alice, "make red Reds red");
    t.chat(alice, "make blue Blues blue");
    t.chat(alice, &format!("join red {}", alice.raw()));
    t.chat(alice, &format!("join blue {}", bob.raw()));
    t.run_ticks(1);
    let room_view = |t: &TestRoom| (t.host.teams.get(&alice).cloned(), t.host.teams.get(&bob).cloned());
    assert_eq!(room_view(&t), (Some(look("red", "Reds", Color::Red)), Some(look("blue", "Blues", Color::Blue))));

    // Moving takes a player off the team they were on.
    t.chat(alice, &format!("join blue {}", alice.raw()));
    t.run_ticks(1);
    assert_eq!(t.host.teams[&alice].id, "blue");
    t.chat(alice, &format!("leave {}", bob.raw()));
    t.run_ticks(1);
    assert_eq!(t.host.teams.get(&bob), None);
}

#[test]
fn the_sdk_answers_who_is_on_a_team() {
    let (mut t, alice) = started();
    let bob = t.join("Bob");
    t.run_ticks(1);
    t.chat(alice, "make red Reds red");
    // Bob joins first, Alice twice: the second changes nothing.
    t.chat(alice, &format!("join red {}", bob.raw()));
    t.chat(alice, &format!("join red {}", alice.raw()));
    t.chat(alice, &format!("join red {}", alice.raw()));
    t.chat(alice, &format!("ask {}", alice.raw()));
    t.chat(alice, &format!("ask {}", bob.raw()));
    t.chat(alice, "ask 99");
    t.run_ticks(1);
    let answers: Vec<String> =
        t.messages().into_iter().map(|(_, _, text)| text).filter(|t| t.starts_with("ask")).collect();
    let red = format!("{:?}", [bob, alice]);
    assert_eq!(
        answers,
        vec![
            format!("ask Some(\"red\") {red} []"),
            format!("ask Some(\"red\") {red} []"),
            format!("ask None {red} []"),
        ]
    );
    assert_eq!(t.host.teams.len(), 2);
}

#[test]
fn a_team_that_was_never_made_is_refused_with_a_warning() {
    let (mut t, alice) = started();
    t.chat(alice, &format!("join ghosts {}", alice.raw()));
    t.run_ticks(1);
    assert!(t.host.teams.is_empty());
    assert_eq!(t.warnings(), vec![r#"team_join: no team "ghosts" was made"#.to_string()]);
}

#[test]
fn making_a_team_again_recolours_its_members() {
    let (mut t, alice) = started();
    t.chat(alice, "make red Reds red");
    t.chat(alice, &format!("join red {}", alice.raw()));
    t.chat(alice, "make red Reds blue");
    t.run_ticks(1);
    assert_eq!(t.host.teams[&alice], look("red", "Reds", Color::Blue));
}

#[test]
fn there_are_at_most_max_teams_teams() {
    let (mut t, alice) = started();
    for n in 0..=MAX_TEAMS {
        t.chat(alice, &format!("make t{n} T{n} red"));
    }
    t.chat(alice, &format!("join t{MAX_TEAMS} {}", alice.raw()));
    t.run_ticks(1);
    assert_eq!(t.warnings().len(), 2, "{:?}", t.warnings());
    assert!(t.warnings()[0].contains("over 16 teams"), "{:?}", t.warnings());
    assert!(t.host.teams.is_empty(), "the team past the limit was never made");
}

#[test]
fn a_player_who_leaves_leaves_the_team_and_a_restart_dissolves_them() {
    let (mut t, alice) = started();
    let bob = t.join("Bob");
    t.run_ticks(1);
    t.chat(alice, "make red Reds red");
    t.chat(alice, &format!("join red {}", alice.raw()));
    t.chat(alice, &format!("join red {}", bob.raw()));
    t.run_ticks(1);
    t.leave(bob);
    t.run_ticks(1);
    // The host forgets a leaver itself: no call went out for Bob.
    assert!(!t.host.calls.iter().any(|(_, call)| matches!(call, Call::SetTeam(p, None) if *p == bob)));
    t.chat(alice, "end");
    // The lobby is back and, with one player enough, starts the game anew
    // in the same tick: what the restart took down is what shows it.
    t.run_ticks(10);
    assert_eq!(t.phase(), "Show");
    assert!(t.host.teams.is_empty());
    assert!(
        matches!(t.host.calls.iter().rev().find(|(_, c)| matches!(c, Call::SetTeam(..))), Some((_, Call::SetTeam(p, None))) if *p == alice)
    );
}

#[test]
fn a_suffix_is_the_players_own_and_reaches_the_host_in_every_language() {
    let (mut t, alice) = started();
    let bob = t.join("Bob");
    t.run_ticks(1);
    t.chat(alice, &format!("suffix {} ready", alice.raw()));
    t.chat(alice, &format!("suffix {} nobody", bob.raw()));
    t.chat(alice, "suffix 99 ghost");
    t.run_ticks(1);
    let ready = PerLang::new(|_| "ready".to_string());
    assert_eq!(t.host.suffixes[&alice], ready);
    assert_eq!(t.host.suffixes.len(), 2, "an id that names nobody is ignored");
    assert!(t.host.calls.iter().any(|(_, call)| *call == Call::SetSuffix(alice, Some(ready.clone()))));
    // Independent of the team: leaving one keeps it.
    t.chat(alice, "make red Reds red");
    t.chat(alice, &format!("join red {}", alice.raw()));
    t.chat(alice, &format!("leave {}", alice.raw()));
    t.run_ticks(1);
    assert_eq!(t.host.suffixes[&alice], ready);
    t.chat(alice, &format!("unsuffix {}", alice.raw()));
    t.run_ticks(1);
    assert_eq!(t.host.suffixes.get(&alice), None);
    // The host forgets a leaver itself.
    t.leave(bob);
    t.run_ticks(1);
    assert_eq!(t.host.suffixes.get(&bob), None);
}

#[test]
fn a_team_ending_names_the_team_in_its_colour() {
    let (mut t, alice) = started();
    t.chat(alice, "make red Reds red");
    t.chat(alice, "win red");
    t.run_ticks(1);
    let shown: Vec<_> = t
        .host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::Title(_, title) => Some((title.title.as_str().to_string(), title.color)),
            _ => None,
        })
        .collect();
    assert_eq!(shown, vec![("Victory: Reds!".to_string(), Some(Color::Red))]);
    assert!(t.messages().iter().any(|(_, _, text)| text == "Victory: Reds!"));
    // The lobby is back and, with one player enough, starts the game anew
    // in the same tick: what the restart took down is what shows it.
    t.run_ticks(10);
    assert_eq!(t.phase(), "Show");
    assert!(t.host.teams.is_empty());
}

/// A team named by a key reaches the host in every language, and the
/// ending names it to each reader in their own.
#[test]
fn a_team_name_is_shown_to_each_viewer_in_their_language() {
    let (mut t, alice) = started();
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    t.chat(alice, "maketr red");
    t.chat(alice, &format!("join red {}", boris.raw()));
    t.chat(alice, "win red");
    t.run_ticks(1);
    let look = TeamLook {
        id: "red".into(),
        name: PerLang::new(|lang| if lang == Lang::Ru { "Красные" } else { "Reds" }.to_string()),
        color: Color::Red,
    };
    assert_eq!(t.host.teams[&boris], look);
    let titled = |lang| {
        let found = t.host.calls.iter().find_map(|(_, call)| match call {
            Call::Title(Audience::Lang(l), title) if *l == lang => Some(title.title.as_str().to_string()),
            _ => None,
        });
        found.expect("a title")
    };
    assert_eq!(titled(Lang::En), "Victory: Reds!");
    assert_eq!(titled(Lang::Ru), "Победа: Красные!");
    let said = |lang| {
        let found = t.messages().into_iter().find(|(_, to, text)| *to == Audience::Lang(lang) && text.contains("!"));
        found.map(|(_, _, text)| text)
    };
    assert_eq!(said(Lang::En).as_deref(), Some("Victory: Reds!"));
    assert_eq!(said(Lang::Ru).as_deref(), Some("Победа: Красные!"));
}

#[test]
fn a_team_ending_for_an_unknown_team_is_nobody() {
    let (mut t, alice) = started();
    t.chat(alice, "win ghosts");
    t.run_ticks(1);
    assert_eq!(t.titles().last().map(|(_, title)| title.as_str()), Some("Nobody wins"));
}
