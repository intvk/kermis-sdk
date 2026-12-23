//! Teams as the platform's on the in-memory host: the settings a team
//! game gains, the layout across games, `/team` and its rule, and what the
//! game sees at its start.

use std::cell::RefCell;
use std::rc::Rc;

use crate::form::FormInputKind;
use crate::settings_tests::told;
use crate::testing::{Call, TestRoom};
use crate::{
    Color, Ending, Event, Game, GameSetup, Intro, IntroScreen, IntroSide, IntroStep, Lang, Lobby, Next, NoTimer,
    PerLang, Perm, Phase, PlayerId, Preset, Room, Script, StartSettings, TeamMode, TeamSupport, Ticks, settings,
};

const EN: &str = r#"{
  "kermis.game.test.title": "Test",
  "kermis.game.test.preset.classic": "Classic",
  "kermis.game.test.preset.duo": "Duo"
}"#;
const RU: &str = r#"{
  "kermis.game.test.title": "Тест",
  "kermis.game.test.preset.classic": "Классика",
  "kermis.game.test.preset.duo": "Дуэт"
}"#;

/// What the game saw at each start: the mode, and each team with its
/// members.
type Starts = Rc<RefCell<Vec<(TeamMode, Vec<(String, Vec<PlayerId>)>)>>>;

/// The game's phase: `/again` goes back to the lobby, `/rematch` ends
/// with a rematch, `/swap <player> <team>` is the game's own `team_join`.
struct Play;

impl Phase for Play {
    type Timer = NoTimer;

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        let Event::Command(command) = event else { return Next::Stay };
        match (command.name.as_str(), command.args.split_once(' ')) {
            ("again", _) => return Next::restart(),
            ("rematch", _) => return Next::end(Ending::none("Over").lasting(Ticks(1)).rematch()),
            ("swap", Some((who, team))) => room.team_join(PlayerId::from_raw(who.parse().unwrap()), team),
            _ => {}
        }
        Next::Stay
    }
}

/// What the game sees now.
fn seen(room: &Room) -> (TeamMode, Vec<(String, Vec<PlayerId>)>) {
    let teams = room.teams().into_iter().map(|id| (id.clone(), room.team_players(&id))).collect();
    (room.team_mode(), teams)
}

/// A team game with no settings of its own: a long countdown, so the
/// owner starts each game with `/start`.
fn declare(g: &mut GameSetup, support: TeamSupport, starts: Starts) {
    g.id("test");
    g.strings(&[("en", EN), ("ru", RU)]);
    g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(10_000) });
    g.start_command(Perm::Owner);
    g.command("again", "Back to the lobby", Perm::Everyone);
    g.command("rematch", "End with a rematch", Perm::Everyone);
    g.command("swap", "The game moves a player", Perm::Everyone);
    g.teams(support);
    g.on_start(move |room| {
        starts.borrow_mut().push(seen(room));
        Next::to(Play)
    });
}

fn game(support: TeamSupport) -> (TestRoom, Starts) {
    let starts = Starts::default();
    let kept = starts.clone();
    (TestRoom::new(move |g: &mut GameSetup| declare(g, support, kept)), starts)
}

/// The id of the team the host shows a player on.
fn team(t: &TestRoom, player: PlayerId) -> Option<String> {
    t.host.teams.get(&player).map(|look| look.id.clone())
}

/// Every player's team as the host shows it, in the order given.
fn teams(t: &TestRoom, players: &[PlayerId]) -> Vec<Option<&'static str>> {
    let ids = ["team1", "team2", "team3", "team4", "team5", "team6", "team7", "team8"];
    players.iter().map(|&p| team(t, p).map(|id| *ids.iter().find(|known| **known == id).unwrap())).collect()
}

/// The owner starts a game; run until it has.
fn start(t: &mut TestRoom, owner: PlayerId, starts: &Starts) {
    let before = starts.borrow().len();
    t.command(owner, "start");
    for _ in 0..40 {
        t.run_ticks(1);
        if starts.borrow().len() > before {
            t.run_ticks(1);
            return;
        }
    }
    panic!("no game started");
}

/// Back to the lobby (its countdown, with enough players), and a tick
/// there.
fn again(t: &mut TestRoom, player: PlayerId) {
    t.command(player, "again");
    t.run_ticks(1);
    assert!(["Lobby", "Countdown"].contains(&t.phase()), "{}", t.phase());
}

/// Four players in a two-team room, in the lobby.
fn four(support: TeamSupport) -> (TestRoom, Starts, [PlayerId; 4]) {
    let (mut t, starts) = game(support);
    let players = [t.join("Alice"), t.join("Bob"), t.join("Carol"), t.join("Dave")];
    t.run_ticks(1);
    (t, starts, players)
}

// --- Declaring ------------------------------------------------------------------

/// Without a support the SDK adds nothing: no settings, no `/team`, and
/// the menu every game has, with no keys to write but its title; with one, a game with no settings of its own
/// gets both settings, the menu and `/team`.
#[test]
fn declaring_support_adds_the_keys_and_ffa_only_none() {
    let plain = Game::new(|g: &mut GameSetup| declare(g, TeamSupport::FfaOnly, Starts::default()), 0);
    assert_eq!(plain.settings_error(), None);
    assert!(plain.start_settings().is_none());
    let menu_only: Vec<&str> = plain.commands().iter().map(|command| command.name.as_str()).collect();
    assert_eq!(menu_only, ["start", "again", "rematch", "swap", "menu", "widgets"]);
    assert_eq!(plain.derived_keys(), ["kermis.game.test.title"]);
    assert!(!plain.commands().iter().any(|command| command.name == "team"));

    let (mut t, _) = game(TeamSupport::Both(2..=4));
    assert_eq!(t.game.settings_error(), None);
    assert!(t.game.has_room_menu());
    let names: Vec<&str> = t.game.commands().iter().map(|command| command.name.as_str()).collect();
    assert_eq!(
        names,
        ["start", "again", "rematch", "swap", "settings", "set", "mode", "preset", "menu", "team", "widgets"]
    );
    let keys = t.game.derived_keys();
    assert!(keys.contains(&"kermis.global.setting.teams".to_string()), "{keys:?}");
    assert!(keys.contains(&"kermis.global.choice.team_pick.auto".to_string()), "{keys:?}");
    assert!(keys.contains(&"kermis.game.test.title".to_string()), "{keys:?}");

    let alice = t.join("Alice");
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    let from = t.host.calls.len();
    t.command(alice, "settings");
    t.command(boris, "settings");
    t.run_ticks(1);
    assert_eq!(
        told(&t, alice, from),
        ["Test, mode Classic:", "Teams (teams): Off; Who picks (team_pick): Each player"]
    );
    assert_eq!(
        told(&t, boris, from),
        ["Тест, режим «Классика»:", "Команды (teams): Нет; Кто выбирает (team_pick): Каждый игрок"]
    );
    assert!(t.host.teams.is_empty(), "a free-for-all by default: no teams");
}

/// `teams` takes only what the game supports: a `/set` outside it is
/// refused with the usual message naming the options there are.
#[test]
fn set_teams_outside_the_support_is_refused() {
    let (mut t, _) = game(TeamSupport::Teams(3..=4));
    let alice = t.join("Alice");
    t.run_ticks(1);
    let from = t.host.calls.len();
    t.command(alice, "set teams ffa");
    t.command(alice, "set teams 2");
    t.command(alice, "set teams 4");
    t.run_ticks(1);
    let refusal = "Teams takes one of: 3, 4.";
    assert_eq!(told(&t, alice, from), [refusal, refusal, "Teams: 4 from the next game"]);
}

/// A support the SDK cannot make, and a name the SDK takes, keep the room
/// from opening, named.
#[test]
fn a_support_outside_the_palette_or_a_taken_name_is_refused() {
    let error = |open: fn(&mut GameSetup)| Game::new(open, 0).settings_error().map(str::to_string);
    let base = |g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", EN)]);
    };
    for support in
        [TeamSupport::Teams(1..=2), TeamSupport::Both(2..=9), TeamSupport::Teams(std::ops::RangeInclusive::new(4, 3))]
    {
        let game = Game::new(
            |g: &mut GameSetup| {
                base(g);
                g.teams(support.clone());
            },
            0,
        );
        let error = game.settings_error().expect("refused");
        assert!(error.contains("teams") && error.contains("2 to 8"), "{error}");
    }

    settings! {
        /// A game with its own `teams`.
        pub struct Own {
            teams: u32 = 2, range 2..=4, applies NextGame, basic;
        }
    }
    let own = error(|g| {
        g.id("test");
        g.settings::<Own>();
        g.teams(TeamSupport::Teams(2..=4));
    });
    assert_eq!(own.as_deref(), Some("setting teams: the SDK's, for teams (GameSetup::teams)"));
    // Without a support, a game's own `teams` is its own business.
    let ffa = Game::new(
        |g: &mut GameSetup| {
            g.id("test");
            g.strings(&[(
                "en",
                r#"{"kermis.game.test.title": "T", "kermis.game.test.preset.classic": "C",
                "kermis.game.test.setting.teams": "T", "kermis.game.test.setting.teams.doc": "T"}"#,
            )]);
            g.settings::<Own>();
        },
        0,
    );
    assert_eq!(ffa.settings_error(), None);
    assert!(ffa.derived_keys().contains(&"kermis.game.test.setting.teams".to_string()));

    let command = error(|g| {
        g.id("test");
        g.strings(&[("en", EN)]);
        g.command("team", "Mine", Perm::Everyone);
        g.teams(TeamSupport::Both(2..=2));
    });
    assert_eq!(command.as_deref(), Some("command /team is the SDK's, for teams (GameSetup::teams)"));
    let no_id = error(|g| g.teams(TeamSupport::Both(2..=2)));
    assert!(no_id.unwrap().contains("no id"));
    let preset = error(|g| {
        g.id("test");
        g.strings(&[("en", EN)]);
        g.settings::<crate::staging::NoSettings>().preset(Preset::new("duo", 1).set("teams", TeamMode::Teams(5)));
        g.teams(TeamSupport::Both(2..=4));
    });
    assert!(preset.unwrap().starts_with("preset duo: teams = 5"));
}

/// The room menu draws the SDK's settings as it draws a game's: inputs
/// on the Room page, in the reader's words, only the supported options.
#[test]
fn the_menu_shows_the_team_settings() {
    let (mut t, _) = game(TeamSupport::Teams(3..=4));
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    t.command(boris, "menu");
    t.run_ticks(1);
    let form = t.host.forms.get(&boris).expect("the Room page");
    let inputs: Vec<(&str, &str)> =
        form.inputs.iter().map(|input| (input.key.as_str(), input.label.as_str())).collect();
    assert_eq!(inputs, [("teams", "Команды"), ("team_pick", "Кто выбирает")]);
    assert_eq!(form.inputs[0].doc.as_deref(), Some("Каждый сам за себя или сколько команд."));
    let FormInputKind::Choice { options, selected } = &form.inputs[0].kind else { panic!("a choice") };
    let options: Vec<(&str, &str)> = options.iter().map(|option| (option.id.as_str(), option.label.as_str())).collect();
    assert_eq!((options, selected.as_str()), (vec![("3", "3"), ("4", "4")], "3"));
}

/// A preset may set the SDK's settings, the default one included: the
/// game's way to start a `Both` game with teams.
#[test]
fn a_preset_sets_the_team_mode() {
    let starts = Starts::default();
    let kept = starts.clone();
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        declare(g, TeamSupport::Both(2..=4), kept);
        g.settings::<crate::staging::NoSettings>()
            .preset(Preset::new("classic", 1).set("teams", TeamMode::Teams(3)))
            .preset(Preset::new("duo", 1).set("teams", TeamMode::Teams(2)).set("team_pick", crate::TeamPick::Host));
    });
    // As the room does before the first tick: the default preset's values.
    assert!(t.game.configure(&StartSettings::default()).is_empty());
    let players = [t.join("Alice"), t.join("Bob"), t.join("Carol")];
    t.run_ticks(1);
    assert_eq!(teams(&t, &players), [Some("team1"), Some("team2"), Some("team3")]);
    t.command(players[0], "preset duo");
    start(&mut t, players[0], &starts);
    assert_eq!(starts.borrow().last().unwrap().0, TeamMode::Teams(2));
    assert_eq!(teams(&t, &players), [Some("team1"), Some("team2"), Some("team1")]);
    t.command(players[1], "team 2");
    t.run_ticks(1);
    assert!(told(&t, players[1], 0).last().unwrap().contains("Only the host"));
}

// --- The layout -------------------------------------------------------------------

/// Teams exist from the lobby on, dealt into the smallest team as players
/// come; `on_start` sees them, with the mode, before any phase.
#[test]
fn teams_are_made_in_the_lobby_and_on_start_sees_them() {
    let (mut t, starts, [alice, bob, carol, dave]) = four(TeamSupport::Teams(2..=4));
    assert_eq!(teams(&t, &[alice, bob, carol, dave]), [Some("team1"), Some("team2"), Some("team1"), Some("team2")]);
    let red = &t.host.teams[&alice];
    assert_eq!(
        (red.color, red.name.get(Lang::En).as_str(), red.name.get(Lang::Ru).as_str()),
        (Color::Red, "Red", "Красные")
    );
    assert_eq!(t.host.teams[&bob].color, Color::Blue);
    start(&mut t, alice, &starts);
    let expected =
        (TeamMode::Teams(2), vec![("team1".to_string(), vec![alice, carol]), ("team2".to_string(), vec![bob, dave])]);
    assert_eq!(starts.borrow()[0], expected);
}

/// Eight teams: the counts on offer run to eight, everybody is dealt
/// round-robin onto a team in each palette colour, named in each language,
/// and `/team` takes a new colour's name in either.
#[test]
fn eight_teams_are_dealt_and_named_in_both_languages() {
    let (mut t, _) = game(TeamSupport::Both(3..=8));
    let names = ["Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi", "Ivan"];
    let players: Vec<PlayerId> = names.iter().map(|name| t.join(name)).collect();
    t.run_ticks(1);
    let from = t.host.calls.len();
    t.command(players[0], "set teams 2");
    t.run_ticks(1);
    let options = "Off, 3, 4, 5, 6, 7, 8";
    assert_eq!(told(&t, players[0], from), [format!("Teams takes one of: {options}.")]);
    t.command(players[0], "set teams 8");
    t.run_ticks(1);
    let looks: Vec<(&str, Color, &str, &str)> = players[..8]
        .iter()
        .map(|player| {
            let look = &t.host.teams[player];
            (look.id.as_str(), look.color, look.name.get(Lang::En).as_str(), look.name.get(Lang::Ru).as_str())
        })
        .collect();
    assert_eq!(
        looks,
        [
            ("team1", Color::Red, "Red", "Красные"),
            ("team2", Color::Blue, "Blue", "Синие"),
            ("team3", Color::Green, "Green", "Зелёные"),
            ("team4", Color::Yellow, "Yellow", "Жёлтые"),
            ("team5", Color::Aqua, "Aqua", "Голубые"),
            ("team6", Color::LightPurple, "Pink", "Розовые"),
            ("team7", Color::Gold, "Orange", "Оранжевые"),
            ("team8", Color::Gray, "Gray", "Серые"),
        ]
    );
    assert_eq!(teams(&t, &players[8..]), [Some("team1")], "round-robin: the ninth is red");
    t.command(players[1], "team оранжевые");
    t.command(players[2], "team Pink");
    t.command(players[3], "team gray");
    t.command(players[4], "team 8");
    t.run_ticks(1);
    assert_eq!(teams(&t, &players[1..5]), [Some("team7"), Some("team6"), Some("team8"), Some("team8")]);
}

/// `Intro::teams` at `on_start` finds the SDK's teams:
/// a side per team, in its colour, under its name in each language.
#[test]
fn intro_teams_works_at_on_start() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", EN), ("ru", RU)]);
        g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(0) });
        g.teams(TeamSupport::Teams(2..=2));
        g.on_start(|room| {
            let ids = room.teams();
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            Next::to(Script::new().intro(Intro::teams(&ids)).then(|_| Next::to(Play)))
        });
    });
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    t.run_until_phase("Script", 20).expect("the game starts");
    t.run_ticks(1);
    let shown = t.host.calls.iter().find_map(|(_, call)| match call {
        Call::Intro(IntroStep::Show(screen)) => Some(screen.clone()),
        _ => None,
    });
    let IntroScreen { sides, .. } = shown.expect("the intro is up");
    let name = |en: &str, ru: &str| Some(PerLang::new(|lang| if lang == Lang::Ru { ru } else { en }.to_string()));
    assert_eq!(
        sides,
        [
            IntroSide { color: Color::Red, name: name("Red", "Красные"), members: vec![alice] },
            IntroSide { color: Color::Blue, name: name("Blue", "Синие"), members: vec![bob] },
        ]
    );
}

/// The layout outlives games: a move during a game waits for the next,
/// through the lobby or a rematch, and a game's own `team_join` is that
/// game's only.
#[test]
fn the_layout_lasts_across_games_and_moves_wait_for_the_next() {
    let (mut t, starts, [alice, bob, carol, dave]) = four(TeamSupport::Teams(2..=2));
    let all = [alice, bob, carol, dave];
    start(&mut t, alice, &starts);
    let from = t.host.calls.len();
    t.command(carol, "team blue");
    // And Bob to red, so the rematch's teams are even (an uneven deal is a
    // Warning, which no rematch starts on).
    t.command(bob, "team red");
    t.run_ticks(1);
    assert_eq!(told(&t, carol, from), ["Carol will be on team Blue from the next game."]);
    assert_eq!(teams(&t, &all), [Some("team1"), Some("team2"), Some("team1"), Some("team2")], "not this game");
    // The game's own move: this game's teams, not the layout.
    t.command(alice, &format!("swap {} team2", alice.raw()));
    t.run_ticks(1);
    assert_eq!(team(&t, alice).as_deref(), Some("team2"));

    t.command(alice, "rematch");
    t.run_until_phase("Ending", 5).expect("the ending");
    let before = starts.borrow().len();
    for _ in 0..200 {
        t.run_ticks(1);
        if starts.borrow().len() > before {
            break;
        }
    }
    assert_eq!(starts.borrow().len(), before + 1, "the rematch started");
    let expected = vec![("team1".to_string(), vec![alice, bob]), ("team2".to_string(), vec![carol, dave])];
    assert_eq!(starts.borrow().last().unwrap().1, expected, "Carol and Bob moved, Alice's swap forgotten");

    t.command(dave, "team 1");
    t.run_ticks(1);
    again(&mut t, alice);
    assert_eq!(teams(&t, &all), [Some("team1"), Some("team1"), Some("team2"), Some("team1")], "through the lobby");
}

#[test]
fn a_move_in_the_lobby_shows_at_once() {
    let (mut t, _, [alice, bob, ..]) = four(TeamSupport::Teams(2..=2));
    let from = t.host.calls.len();
    t.command(alice, "team 2");
    t.run_ticks(1);
    assert_eq!(told(&t, alice, from), ["Alice is now on team Blue."]);
    assert_eq!(team(&t, alice).as_deref(), Some("team2"));
    assert_eq!(team(&t, bob).as_deref(), Some("team2"));
}

/// A newcomer goes into the smallest team, the lowest slot on a tie; a
/// leaver drops out of the layout.
#[test]
fn a_newcomer_joins_the_smallest_team_and_a_leaver_drops_out() {
    let (mut t, starts) = game(TeamSupport::Teams(3..=3));
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    let carol = t.join("Carol");
    let dave = t.join("Dave");
    t.run_ticks(1);
    assert_eq!(teams(&t, &[alice, bob, carol, dave]), [Some("team1"), Some("team2"), Some("team3"), Some("team1")]);
    t.leave(bob);
    t.run_ticks(1);
    let erin = t.join("Erin");
    t.run_ticks(1);
    assert_eq!(team(&t, erin).as_deref(), Some("team2"), "the emptied team");
    // A late joiner is in the layout, on a team from the next game.
    start(&mut t, alice, &starts);
    t.leave(carol);
    let frank = t.join("Frank");
    t.run_ticks(1);
    assert_eq!(team(&t, frank), None, "not this game");
    again(&mut t, alice);
    assert_eq!(teams(&t, &[alice, dave, erin, frank]), [Some("team1"), Some("team1"), Some("team2"), Some("team3")]);
}

/// A new team count deals everybody again at once, by join order,
/// round-robin: in the lobby the teams show it, and a pick made after it
/// lasts into the game; during a game only the layout is dealt, and a pick
/// made then lasts into the next game too.
#[test]
fn a_count_change_deals_again() {
    let (mut t, starts, [alice, bob, carol, dave]) = four(TeamSupport::Teams(2..=4));
    let all = [alice, bob, carol, dave];
    t.command(alice, "team 2");
    t.command(bob, "team 1");
    t.run_ticks(1);
    assert_eq!(teams(&t, &all), [Some("team2"), Some("team1"), Some("team1"), Some("team2")]);
    t.command(alice, "set teams 3");
    t.run_ticks(1);
    assert_eq!(teams(&t, &all), [Some("team1"), Some("team2"), Some("team3"), Some("team1")], "dealt at once");
    t.command(dave, "team 3");
    t.run_ticks(1);
    start(&mut t, alice, &starts);
    assert_eq!(teams(&t, &all), [Some("team1"), Some("team2"), Some("team3"), Some("team3")], "the pick lasts");
    assert_eq!(starts.borrow()[0].0, TeamMode::Teams(3));

    // During a game: the game keeps its three teams, the layout is dealt
    // for two, and a pick for two lasts into the next game.
    t.command(alice, "set teams 2");
    t.command(carol, "team 2");
    t.run_ticks(1);
    assert_eq!(teams(&t, &all), [Some("team1"), Some("team2"), Some("team3"), Some("team3")], "not this game");
    again(&mut t, alice);
    assert_eq!(teams(&t, &all), [Some("team1"), Some("team2"), Some("team2"), Some("team2")], "the pick lasts");
}

/// `auto` deals everybody again at each game's start, whatever was picked
/// meanwhile, and nobody picks under it.
#[test]
fn auto_deals_each_game() {
    let (mut t, starts, [alice, bob, carol, dave]) = four(TeamSupport::Teams(2..=2));
    let all = [alice, bob, carol, dave];
    t.command(carol, "team 2");
    t.command(alice, "set team_pick auto");
    t.run_ticks(1);
    assert_eq!(teams(&t, &all), [Some("team1"), Some("team2"), Some("team2"), Some("team2")], "free until it applies");
    start(&mut t, alice, &starts);
    assert_eq!(teams(&t, &all), [Some("team1"), Some("team2"), Some("team1"), Some("team2")], "dealt");
    let from = t.host.calls.len();
    t.command(carol, "team 2");
    t.command(alice, "team Carol 2");
    t.run_ticks(1);
    let refusal = "Teams are dealt automatically: nobody picks.";
    assert_eq!((told(&t, carol, from), told(&t, alice, from)), (vec![refusal.to_string()], vec![refusal.to_string()]));
    // A leaver's gap is dealt over at the next start.
    t.leave(alice);
    t.run_ticks(1);
    again(&mut t, bob);
    start(&mut t, bob, &starts);
    assert_eq!(teams(&t, &[bob, carol, dave]), [Some("team1"), Some("team2"), Some("team1")]);
}

/// A free-for-all makes no teams and keeps the layout: back to teams, it is
/// as it was, plus newcomers in the smallest teams.
#[test]
fn ffa_keeps_the_layout_for_later() {
    let (mut t, starts, [alice, bob, carol, dave]) = four(TeamSupport::Both(2..=2));
    assert!(t.host.teams.is_empty());
    t.command(alice, "set teams 2");
    start(&mut t, alice, &starts);
    t.command(carol, "team 2");
    t.command(alice, "set teams ffa");
    t.run_ticks(1);
    again(&mut t, alice);
    start(&mut t, alice, &starts);
    assert!(t.host.teams.is_empty());
    assert_eq!(starts.borrow().last().unwrap(), &(TeamMode::Ffa, Vec::new()));
    let erin = t.join("Erin");
    t.run_ticks(1);
    t.command(alice, "set teams 2");
    t.run_ticks(1);
    again(&mut t, alice);
    start(&mut t, alice, &starts);
    let all = [alice, bob, carol, dave, erin];
    assert_eq!(teams(&t, &all), [Some("team1"), Some("team2"), Some("team2"), Some("team2"), Some("team1")]);
}

// --- `/team` --------------------------------------------------------------------

/// Who may move whom, per mode: with `free` a player themself and the host
/// anybody; with `host` only the host; in a free-for-all nobody. Each
/// refusal says why, in the reader's language; a host's move is told to the
/// player moved too.
#[test]
fn team_permissions_per_mode() {
    let (mut t, starts) = game(TeamSupport::Both(2..=2));
    let alice = t.join("Alice");
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    let from = t.host.calls.len();
    t.command(boris, "team 2");
    t.run_ticks(1);
    assert_eq!(told(&t, boris, from), ["Команд нет: каждый сам за себя."]);

    t.command(alice, "set teams 2");
    start(&mut t, alice, &starts);
    again(&mut t, alice);
    let from = t.host.calls.len();
    t.command(boris, "team красные");
    t.command(boris, "team Alice 2");
    t.run_ticks(1);
    assert_eq!(
        told(&t, boris, from),
        ["Boris теперь в команде «Красные».", "Переводить игроков между командами может только ведущий."]
    );
    let from = t.host.calls.len();
    t.command(alice, "team boris blue");
    t.run_ticks(1);
    assert_eq!(told(&t, alice, from), ["Boris is now on team Blue."]);
    assert_eq!(told(&t, boris, from), Vec::<String>::new(), "not in chat");
    let (_, to, notice) = t.notices().pop().expect("a notice");
    assert_eq!((to, notice.without_pack.as_str()), (crate::Audience::Player(boris), "Boris теперь в команде «Синие»."));

    t.command(alice, "set team_pick host");
    start(&mut t, alice, &starts);
    again(&mut t, alice);
    let from = t.host.calls.len();
    t.command(boris, "team 1");
    t.command(alice, "team team1");
    t.command(alice, "team Boris 1");
    t.command(alice, "team Boris purple");
    t.command(alice, "team Nobody 1");
    t.run_ticks(1);
    assert_eq!(told(&t, boris, from)[0], "Переводить игроков между командами может только ведущий.");
    assert_eq!(
        told(&t, alice, from),
        [
            "Alice is now on team Red.",
            "Boris is now on team Red.",
            "There is no team purple. Name one by its number, 1 to 2, or its colour.",
            "There is no player Nobody here.",
        ]
    );
    assert_eq!(teams(&t, &[alice, boris]), [Some("team1"), Some("team1")]);
}

/// `/team` lists who picks and each team with its members, and during a
/// game says a move waits.
#[test]
fn team_lists_the_teams() {
    let (mut t, starts) = game(TeamSupport::Teams(2..=2));
    let alice = t.join("Alice");
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    let from = t.host.calls.len();
    t.command(alice, "team");
    t.command(boris, "team");
    t.run_ticks(1);
    assert_eq!(told(&t, alice, from), ["Teams. Who picks: Each player.", "Red: Alice", "Blue: Boris"]);
    assert_eq!(told(&t, boris, from), ["Команды. Кто выбирает: Каждый игрок.", "Красные: Alice", "Синие: Boris"]);
    start(&mut t, alice, &starts);
    t.command(boris, "team 1");
    t.run_ticks(1);
    let from = t.host.calls.len();
    t.command(alice, "team");
    t.run_ticks(1);
    assert_eq!(
        told(&t, alice, from),
        [
            "Teams. Who picks: Each player.",
            "Red: Alice, Boris",
            "Blue: nobody",
            "A move now counts from the next game."
        ]
    );
}

// --- Strings --------------------------------------------------------------------

/// Every key the team settings derive has its English and Russian line,
/// docs included. The SDK's strings check counts them as used too
/// (`lang_tests.rs`), so a dead or untranslated one fails it as well.
#[test]
fn the_team_strings_are_whole_in_russian() {
    let sdk = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let own = kermis_lang::check::own_files(sdk).expect("the SDK's files");
    let report = crate::testing::string_report(&[], Some(&own), &crate::team_layout::derived_keys());
    let missing = [report.missing_en, report.missing, report.missing_docs, report.mismatched];
    assert_eq!(missing, [Vec::<String>::new(), Vec::new(), Vec::new(), Vec::new()]);
}
