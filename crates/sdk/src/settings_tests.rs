//! Settings: the schema the macros write, the rule of who may change what,
//! the open-time checks, the director's start values, staging, and the
//! SDK's commands on the in-memory host.

use std::cell::RefCell;
use std::rc::Rc;

use crate::testing::TestRoom;
use crate::{
    Applies, Audience, Change, Choice, CountdownStyle, Edit, Event, Game, GameSetup, Given, Kind, Lang, Lobby, Next,
    NoTimer, Perm, Phase, Preset, Problem, Refusal, Room, Session, Settings, Spec, StartSettings, Ticks, Tier, Unit,
    Value, When, choice, may_change, settings, spec_of,
};

choice! {
    /// How the floor shrinks.
    pub enum Shrink {
        /// From the edge.
        Erosion = "erosion",
        Zone = "zone",
        Off = "off",
    }
}

settings! {
    /// The test game's settings.
    pub struct Test {
        /// Lives.
        lives: u32 = 3, range 1..=10, applies NextGame, basic;
        shrink: Shrink = Shrink::Erosion, applies NextRound, basic;
        practice: bool = false, applies Now, basic;
        warning: f64 = 2.0, range 0.05..=30.0, step 0.05, unit Seconds, applies NextRound, advanced, fixed;
        /// Only the zone reads it: listed only while shrink shows zone.
        zone_speed: f64 = 0.3, range 0.0..=20.0, unit PerSecond, when shrink = Shrink::Zone, applies NextRound, advanced;
    }
}

const EN: &str = r#"{
  "kermis.game.test.title": "Test",
  "kermis.game.test.setting.lives": "Lives",
  "kermis.game.test.setting.lives.doc": "Lives each player starts with.",
  "kermis.game.test.setting.shrink": "Shrink",
  "kermis.game.test.setting.shrink.doc": "How the floor shrinks.",
  "kermis.game.test.choice.shrink.erosion": "Erosion",
  "kermis.game.test.choice.shrink.erosion.doc": "The edge goes first.",
  "kermis.game.test.choice.shrink.zone": "Zone",
  "kermis.game.test.choice.shrink.zone.doc": "A circle closes in.",
  "kermis.game.test.choice.shrink.off": "Off",
  "kermis.game.test.setting.practice": "Practice",
  "kermis.game.test.setting.practice.doc": "Nobody loses.",
  "kermis.game.test.setting.warning": "Warning",
  "kermis.game.test.setting.warning.doc": "How long red stands.",
  "kermis.game.test.setting.zone_speed": "Zone speed",
  "kermis.game.test.setting.zone_speed.doc": "How fast the zone closes.",
  "kermis.game.test.preset.classic": "Classic",
  "kermis.game.test.preset.chaos": "Chaos"
}"#;

const RU: &str = r#"{
  "kermis.game.test.title": "Тест",
  "kermis.game.test.setting.lives": "Жизни",
  "kermis.game.test.setting.shrink": "Сужение",
  "kermis.game.test.choice.shrink.erosion": "По краям",
  "kermis.game.test.choice.shrink.erosion.doc": "Сначала уходит край.",
  "kermis.game.test.choice.shrink.zone": "Зона",
  "kermis.game.test.choice.shrink.off": "Нет",
  "kermis.game.test.setting.practice": "Тренировка",
  "kermis.game.test.setting.warning": "Предупреждение",
  "kermis.game.test.setting.zone_speed": "Скорость зоны",
  "kermis.game.test.preset.classic": "Классика",
  "kermis.game.test.preset.chaos": "Хаос"
}"#;

/// What the game read from its settings, each time it read them.
pub(crate) type Seen = Rc<RefCell<Vec<Test>>>;

/// The game's phase: reads the settings on entering, and again after
/// `/round`, which marks a round's start.
struct Play(Seen);

impl Phase for Play {
    type Timer = NoTimer;

    fn enter(&mut self, room: &mut Room) {
        self.0.borrow_mut().push(room.settings::<Test>());
    }

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        match event {
            Event::Command(command) if command.name == "round" => {
                room.round_start();
                self.0.borrow_mut().push(room.settings::<Test>());
            }
            Event::Command(command) if command.name == "again" => return Next::restart(),
            _ => {}
        }
        Next::Stay
    }
}

fn declare(g: &mut GameSetup, seen: Seen) {
    g.id("test");
    g.strings(&[("en", EN), ("ru", RU)]);
    g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(2) });
    g.command("round", "A round starts", Perm::Everyone);
    g.command("again", "Back to the lobby", Perm::Everyone);
    g.settings::<Test>().preset(Preset::new("chaos", 2).set("lives", 1).set("shrink", Shrink::Zone));
    g.on_start(move |_room| Next::to(Play(seen.clone())));
}

pub(crate) fn game() -> (TestRoom, Seen) {
    let seen = Seen::default();
    let kept = seen.clone();
    (TestRoom::new(move |g: &mut GameSetup| declare(g, kept)), seen)
}

/// The lines a player was sent since `from` calls.
pub(crate) fn told(t: &TestRoom, player: crate::PlayerId, from: usize) -> Vec<String> {
    t.host.calls[from..]
        .iter()
        .flat_map(|(_, call)| call.messages())
        .filter(|(to, _)| *to == Audience::Player(player))
        .map(|(_, text)| text)
        .collect()
}

#[test]
fn the_macros_write_the_struct_its_schema_and_its_options() {
    let test = Test::default();
    assert_eq!((test.lives, test.shrink, test.practice, test.warning), (3, Shrink::Erosion, false, 2.0));
    let keys: Vec<&str> = Test::SPECS.iter().map(|spec| spec.key).collect();
    assert_eq!(keys, ["lives", "shrink", "practice", "warning", "zone_speed"]);
    let lives = spec_of(Test::SPECS, "lives").unwrap();
    assert_eq!(lives.kind, Kind::Int { min: 1, max: 10, step: 1, unit: None });
    assert_eq!((lives.applies, lives.tier, lives.edit), (Applies::NextGame, Tier::Basic, Edit::Host));
    let warning = spec_of(Test::SPECS, "warning").unwrap();
    assert_eq!(warning.kind, Kind::Number { min: 0.05, max: 30.0, step: Some(0.05), unit: Some(Unit::Seconds) });
    assert_eq!((warning.tier, warning.edit, warning.when), (Tier::Advanced, Edit::Fixed, None));
    let zone_speed = spec_of(Test::SPECS, "zone_speed").unwrap();
    assert_eq!(zone_speed.when, Some(When { key: "shrink", option: "zone" }), "the option's id, not its name");
    assert_eq!(spec_of(Test::SPECS, "shrink").unwrap().kind, Kind::Choice { options: &["erosion", "zone", "off"] });
    assert_eq!(spec_of(Test::SPECS, "practice").unwrap().kind, Kind::Toggle);

    let mut test = Test::default();
    assert_eq!(test.get("shrink"), Some(Value::Choice("erosion")));
    assert!(test.set("shrink", Value::Choice("zone")));
    assert!(test.set("lives", Value::Int(7)));
    assert!(!test.set("lives", Value::Toggle(true)), "another kind");
    assert!(!test.set("nope", Value::Int(1)));
    assert_eq!((test.shrink, test.lives), (Shrink::Zone, 7));
    assert_eq!(Shrink::from_id("off"), Some(Shrink::Off));
    assert_eq!(Shrink::Zone.to_string(), "zone");
    // The SDK's countdown style is a choice too, its ids in its order.
    let ids: Vec<&str> = CountdownStyle::ALL.iter().map(|style| style.id()).collect();
    assert_eq!(ids, CountdownStyle::IDS);
}

#[test]
fn a_spec_checks_and_reads_values() {
    let spec = |key| spec_of(Test::SPECS, key).unwrap();
    assert_eq!(spec("lives").check(Value::Int(11)), Err(Problem::OutOfRange(Value::Int(10))));
    assert_eq!(spec("lives").check(Value::Number(4.0)), Ok(Value::Int(4)));
    assert_eq!(spec("lives").check(Value::Number(4.5)), Err(Problem::NotWhole));
    assert_eq!(spec("lives").parse("x"), Err(Problem::WrongType));
    assert_eq!(spec("warning").check(Value::Int(3)), Ok(Value::Number(3.0)));
    assert_eq!(spec("warning").parse("1,5"), Ok(Value::Number(1.5)));
    assert_eq!(spec("warning").parse("0"), Err(Problem::OutOfRange(Value::Number(0.05))));
    assert_eq!(spec("warning").check(Value::Number(f64::NAN)), Err(Problem::WrongType));
    assert_eq!(spec("shrink").parse("ZONE"), Ok(Value::Choice("zone")));
    assert_eq!(spec("shrink").parse("sideways"), Err(Problem::NoOption));
    assert_eq!(spec("practice").parse("on"), Ok(Value::Toggle(true)));
    assert_eq!(spec("practice").check(Value::Int(1)), Err(Problem::WrongType));
}

/// One rule for every caller: private, the host does anything; public,
/// the organiser only what is not fixed, nothing on a locked preset, never
/// the preset; nobody else anything.
#[test]
fn who_may_change_what() {
    use Session::{Private, Public};
    let host = Change::Setting(Edit::Host);
    let fixed = Change::Setting(Edit::Fixed);
    for change in [host, fixed, Change::Preset] {
        for locked in [false, true] {
            assert_eq!(may_change(change, Private, locked, true), Ok(()));
            for session in [Private, Public] {
                assert_eq!(may_change(change, session, locked, false), Err(Refusal::NotHost));
            }
        }
    }
    assert_eq!(may_change(host, Public, false, true), Ok(()));
    assert_eq!(may_change(host, Public, true, true), Err(Refusal::Locked));
    assert_eq!(may_change(fixed, Public, false, true), Err(Refusal::Fixed));
    assert_eq!(may_change(Change::Preset, Public, false, true), Err(Refusal::PresetIsTheSessions));
}

/// The room refuses a schema that does not hold together, naming the key.
#[test]
fn a_bad_schema_is_the_reason_to_refuse() {
    let refused = |declare: fn(&mut GameSetup)| Game::new(declare, 0).settings_error().map(str::to_string);
    fn base(g: &mut GameSetup) {
        g.id("test");
        g.strings(&[("en", EN)]);
    }
    assert_eq!(
        refused(|g| {
            base(g);
            g.settings::<Test>();
        }),
        None
    );

    settings! {
        struct BadDefault {
            lives: u32 = 0, range 1..=10, applies NextGame, basic;
        }
    }
    let error = refused(|g| {
        base(g);
        g.settings::<BadDefault>();
    })
    .expect("a default outside its range");
    assert!(error.contains("setting lives: the default 0"), "{error}");

    // Conditions the compiler lets through: a chain, on itself.
    settings! {
        struct Chain {
            practice: bool = false, applies Now, basic;
            shrink: Shrink = Shrink::Erosion, when shrink = Shrink::Zone, applies NextRound, advanced;
            warning: f64 = 2.0, range 0.05..=30.0, when shrink = Shrink::Off, applies NextRound, advanced;
        }
    }
    let error = refused(|g| {
        base(g);
        g.settings::<Chain>();
    })
    .expect("a condition on itself");
    assert!(error.contains("setting shrink: shown when shrink is zone, a setting with a condition"), "{error}");
    // A schema written by hand reaches what the macro cannot: no such key,
    // no such option, a key that is no choice.
    #[derive(Default, Clone)]
    struct Forged(Test);
    impl Settings for Forged {
        const SPECS: &'static [Spec] = &[
            Test::SPECS[0],
            Test::SPECS[1],
            Test::SPECS[2],
            Test::SPECS[3],
            Spec { when: Some(When { key: "shrinks", option: "zone" }), ..Test::SPECS[4] },
        ];
        fn get(&self, key: &str) -> Option<Value> {
            self.0.get(key)
        }
        fn set(&mut self, key: &str, value: Value) -> bool {
            self.0.set(key, value)
        }
    }
    let error = refused(|g| {
        base(g);
        g.settings::<Forged>();
    })
    .expect("a condition on a key nobody has");
    assert!(
        error.contains("setting zone_speed: shown when shrinks is zone, but there is no setting shrinks"),
        "{error}"
    );
    #[derive(Default, Clone)]
    struct Forged2(Test);
    impl Settings for Forged2 {
        const SPECS: &'static [Spec] = &[
            Test::SPECS[0],
            Test::SPECS[1],
            Test::SPECS[2],
            Test::SPECS[3],
            Spec { when: Some(When { key: "shrink", option: "sideways" }), ..Test::SPECS[4] },
        ];
        fn get(&self, key: &str) -> Option<Value> {
            self.0.get(key)
        }
        fn set(&mut self, key: &str, value: Value) -> bool {
            self.0.set(key, value)
        }
    }
    let error = refused(|g| {
        base(g);
        g.settings::<Forged2>();
    })
    .expect("a condition on an option the choice has not");
    assert!(
        error.contains("setting zone_speed: shown when shrink is sideways, which is not one of its options"),
        "{error}"
    );
    #[derive(Default, Clone)]
    struct Forged3(Test);
    impl Settings for Forged3 {
        const SPECS: &'static [Spec] = &[
            Test::SPECS[0],
            Test::SPECS[1],
            Test::SPECS[2],
            Test::SPECS[3],
            Spec { when: Some(When { key: "practice", option: "on" }), ..Test::SPECS[4] },
        ];
        fn get(&self, key: &str) -> Option<Value> {
            self.0.get(key)
        }
        fn set(&mut self, key: &str, value: Value) -> bool {
            self.0.set(key, value)
        }
    }
    let error = refused(|g| {
        base(g);
        g.settings::<Forged3>();
    })
    .expect("a condition on a toggle");
    assert!(
        error.contains("setting zone_speed: shown when practice is on, which is not one of its options (Toggle)"),
        "{error}"
    );

    let error = refused(|g| {
        base(g);
        g.settings::<Test>().preset(Preset::new("chaos", 1).set("lives", 12));
    })
    .expect("a preset value outside its range");
    assert!(error.contains("preset chaos: lives = 12"), "{error}");
    let error = refused(|g| {
        base(g);
        g.settings::<Test>().preset(Preset::new("chaos", 1).set("shrink", true));
    })
    .expect("a preset value of another kind");
    assert!(error.contains("preset chaos: shrink = on"), "{error}");
    let error = refused(|g| {
        base(g);
        g.settings::<Test>().preset(Preset::new("chaos", 1).set("lifes", 1));
    })
    .expect("a preset of a key nobody has");
    assert!(error.contains("no setting lifes"), "{error}");

    let error = refused(|g| {
        base(g);
        g.settings::<Test>().preset(Preset::new("wild", 1));
    })
    .expect("a preset with no name");
    assert!(error.contains("kermis.game.test.preset.wild"), "{error}");
    let error = refused(|g| {
        g.id("test");
        g.strings(&[("en", r#"{"kermis.game.test.title": "Test"}"#)]);
        g.settings::<Test>();
    })
    .expect("labels missing");
    assert!(error.contains("lang/en.json has no kermis.game.test.setting.lives"), "{error}");

    let error = refused(|g| {
        g.settings::<Test>();
    })
    .expect("no id");
    assert!(error.contains("no id"), "{error}");
    let error = refused(|g| {
        base(g);
        g.command("set", "Mine", Perm::Everyone);
        g.settings::<Test>();
    })
    .expect("the SDK's command name");
    assert!(error.contains("/set"), "{error}");
}

/// Defaults, then the preset, then the overrides; what does not fit is
/// dropped or clamped, a line each.
#[test]
fn start_values_go_defaults_preset_overrides() {
    let (mut t, seen) = game();
    let start = StartSettings {
        preset: Some("chaos".into()),
        version: Some(1),
        overrides: vec![
            ("shrink".into(), "off".into()),
            ("warning".into(), Given::Value(Value::Number(99.0))),
            ("lives".into(), "lots".into()),
            ("speed".into(), "2".into()),
        ],
        session: Session::Private,
        mode: None,
    };
    let notes = t.game.configure(&start);
    assert_eq!(notes.len(), 4, "{notes:?}");
    assert!(notes[0].contains("preset chaos is version 2 now, the home stored 1"), "{notes:?}");
    assert!(notes[1].contains("warning = 99: outside its range; clamped to 30"), "{notes:?}");
    assert!(notes[2].contains("lives = \"lots\""), "{notes:?}");
    assert!(notes[3].contains("no setting \"speed\""), "{notes:?}");
    t.join("Alice");
    t.run_until_phase("Play", 20).expect("the game");
    let played = seen.borrow()[0].clone();
    assert_eq!((played.lives, played.shrink, played.warning), (1, Shrink::Off, 30.0));

    // A public session: no fixed setting, nothing on a locked preset.
    let (mut t, _) = game();
    let public =
        |overrides: Vec<(String, Given)>| StartSettings { overrides, session: Session::Public, ..Default::default() };
    let notes = t.game.configure(&public(vec![("warning".into(), "1".into()), ("lives".into(), "5".into())]));
    assert_eq!(notes.len(), 1);
    assert!(notes[0].starts_with("warning = \"1\": Fixed"), "{notes:?}");
    assert!(t.game.configure(&StartSettings { preset: Some("nope".into()), ..Default::default() })[0].contains("nope"));
}

#[test]
fn a_locked_preset_takes_no_overrides_in_public() {
    let mut game = Game::new(
        |g: &mut GameSetup| {
            g.id("test");
            g.strings(&[("en", EN)]);
            g.settings::<Test>().preset(Preset::new("chaos", 1).set("lives", 1).locked());
        },
        0,
    );
    let start = StartSettings {
        preset: Some("chaos".into()),
        overrides: vec![("lives".into(), "4".into())],
        session: Session::Public,
        ..Default::default()
    };
    assert_eq!(game.configure(&start), ["preset chaos is locked: 1 overrides dropped"]);
    let private = StartSettings { session: Session::Private, ..start };
    assert!(game.configure(&private).is_empty(), "a private session ignores the lock");
}

/// `/settings` lists in the reader's language, in the lobby already.
#[test]
fn the_settings_list_in_each_readers_language() {
    let (mut t, _) = game();
    let alice = t.join("Alice");
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    let from = t.host.calls.len();
    assert!(t.command(alice, "settings"));
    assert!(t.command(boris, "settings"));
    t.run_ticks(1);
    assert_eq!(
        told(&t, alice, from),
        [
            "Test, mode Classic:",
            "Lives (lives): 3; Shrink (shrink): Erosion; Practice (practice): off",
            "1 more, advanced: /settings advanced",
        ]
    );
    assert_eq!(
        told(&t, boris, from),
        [
            "Тест, режим «Классика»:",
            "Жизни (lives): 3; Сужение (shrink): По краям; Тренировка (practice): выкл.",
            "Ещё 1 расширенная: /settings advanced",
        ]
    );
    let from = t.host.calls.len();
    t.command(boris, "settings advanced");
    t.command(boris, "settings warning");
    t.run_ticks(1);
    assert_eq!(
        told(&t, boris, from),
        [
            "Расширенные настройки:",
            "Предупреждение (warning): 2 секунды",
            "Предупреждение (warning): 2 секунды",
            // No Russian doc line: the English one.
            "How long red stands.",
            "От 0.05 секунды до 30 секунд. Изменение действует со следующего раунда. В публичных играх не меняется.",
        ]
    );
}

/// `/settings advanced` lists a conditional setting only while its choice
/// shows the option, the pending value counting; `/set` changes it hidden
/// all the same.
#[test]
fn a_condition_lists_a_setting_only_under_its_option() {
    let (mut t, seen) = game();
    let alice = t.join("Alice");
    t.run_until_phase("Play", 20).expect("the game");
    let from = t.host.calls.len();
    t.command(alice, "settings advanced");
    t.command(alice, "set zone_speed 1");
    t.run_ticks(1);
    assert_eq!(
        told(&t, alice, from),
        ["Advanced settings:", "Warning (warning): 2 seconds", "Zone speed: 1/s from the next round"],
        "erosion: hidden, and still set"
    );
    let from = t.host.calls.len();
    t.command(alice, "set shrink zone");
    t.command(alice, "settings advanced");
    t.command(alice, "settings");
    t.run_ticks(1);
    let told = told(&t, alice, from);
    assert_eq!(
        told[..3],
        [
            "Shrink: Zone from the next round",
            "Advanced settings:",
            "Warning (warning): 2 seconds; Zone speed (zone_speed): 0.3/s, then 1/s"
        ],
        "zone waits for the round, and the list already follows it"
    );
    assert_eq!(told.last().unwrap(), "2 more, advanced: /settings advanced");
    t.command(alice, "round");
    t.run_ticks(1);
    let last = seen.borrow().last().cloned().unwrap();
    assert_eq!((last.shrink, last.zone_speed), (Shrink::Zone, 1.0));
}

/// `/set` stages a change until it applies: a round's at the next
/// `round_start`, a game's at the next game, `Now` at once; only the host
/// may, and a bad value is answered with why.
#[test]
fn set_stages_each_change_until_it_applies() {
    let (mut t, seen) = game();
    let alice = t.join("Alice");
    let bob = t.join_in("Bob", Lang::Ru);
    t.run_until_phase("Play", 20).expect("the game");
    let from = t.host.calls.len();
    for line in ["set shrink zone", "set lives 5", "set practice on", "set lives 11", "set warning soon", "set nope 1"]
    {
        assert!(t.command(alice, line));
    }
    t.command(alice, "set shrink sideways");
    t.command(alice, "set lives");
    t.command(bob, "set lives 2");
    t.run_ticks(1);
    assert_eq!(
        told(&t, alice, from),
        [
            "Shrink: Zone from the next round",
            "Lives: 5 from the next game",
            "Practice: on",
            "Lives takes 1 to 10.",
            "soon is not a number.",
            "There is no setting nope. /settings lists them.",
            "Shrink takes one of: Erosion, Zone, Off.",
            "Usage: /set <key> <value>. /settings lists the keys.",
        ]
    );
    assert_eq!(told(&t, bob, from), ["Менять настройки может только ведущий."]);
    let from = t.host.calls.len();
    t.command(alice, "settings");
    t.run_ticks(1);
    assert_eq!(
        told(&t, alice, from)[1],
        "Lives (lives): 3, then 5; Shrink (shrink): Erosion, then Zone; Practice (practice): on"
    );

    // The round starts: shrink moves, lives waits; practice was at once.
    t.command(alice, "round");
    t.run_ticks(1);
    let last = seen.borrow().last().cloned().unwrap();
    assert_eq!((last.shrink, last.lives, last.practice), (Shrink::Zone, 3, true));
    // The next game: lives too.
    t.command(alice, "again");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    t.run_until_phase("Play", 20).expect("the next game");
    assert_eq!(seen.borrow().last().unwrap().lives, 5);

    // The reader's own words for an option, and a preset.
    let from = t.host.calls.len();
    t.command(alice, "set shrink off");
    t.command(alice, "preset");
    t.command(alice, "preset chaos");
    t.command(alice, "mode wild");
    t.run_ticks(1);
    assert_eq!(
        told(&t, alice, from),
        [
            "Shrink: Off from the next round",
            "Modes: Classic (classic), Chaos (chaos). Now: Classic.",
            "Mode Chaos: each setting changes when it applies.",
            "There is no mode wild. /mode lists them.",
        ]
    );
    let from = t.host.calls.len();
    t.command(bob, "settings");
    t.run_ticks(1);
    // Lives 5 → 1, shrink Zone; practice back off at once.
    assert_eq!(
        told(&t, bob, from)[1],
        "Жизни (lives): 5, затем 1; Сужение (shrink): Зона; Тренировка (practice): выкл."
    );
}

#[test]
fn russian_words_set_a_choice() {
    let (mut t, seen) = game();
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_until_phase("Play", 20).expect("the game");
    let from = t.host.calls.len();
    t.command(boris, "set shrink зона");
    t.command(boris, "set practice вкл");
    t.run_ticks(1);
    assert_eq!(told(&t, boris, from), ["Сужение: Зона со следующего раунда", "Тренировка: вкл."]);
    t.command(boris, "round");
    t.run_ticks(1);
    assert_eq!(seen.borrow().last().unwrap().shrink, Shrink::Zone);
}

/// The SDK's commands never reach the game's phases, and the client is
/// told of them.
#[test]
fn the_settings_commands_are_the_sdks() {
    let (t, _) = game();
    let names: Vec<&str> = t.game.commands().iter().map(|command| command.name.as_str()).collect();
    assert_eq!(names, ["round", "again", "settings", "set", "mode", "preset", "menu", "widgets"]);
}

/// Values given in full become the overrides that make them.
#[test]
fn start_values_from_a_struct() {
    let wanted = Test { lives: 4, practice: true, ..Test::default() };
    let start = StartSettings::values(&wanted);
    assert_eq!(
        start.overrides,
        [("lives".to_string(), Given::Value(Value::Int(4))), ("practice".into(), Value::Toggle(true).into())]
    );
}

/// What the host chose, handed to another game's `configure` as words (the
/// way the director keeps it), makes the same values: the preset's, the
/// overrides, and those still waiting for their moment.
#[test]
fn the_hosts_settings_make_the_same_game_again() {
    let values = |t: &TestRoom| -> Vec<Value> {
        let live = t.game.state_settings();
        Test::SPECS.iter().map(|spec| live.upcoming(spec.key).expect("a value")).collect()
    };
    let (mut t, _) = game();
    let untouched = t.game.start_settings().expect("it has settings");
    assert_eq!((untouched.preset.as_deref(), untouched.version), (Some("classic"), Some(1)));
    assert!(untouched.overrides.is_empty());

    let alice = t.join("Alice");
    t.run_until_phase("Play", 20).expect("the game");
    // Now, at the next round and at the next game, a value set twice, and one
    // set back to the preset's.
    for line in [
        "preset chaos",
        "set lives 7",
        "set warning 0.35",
        "set practice on",
        "set zone_speed 2",
        "set lives 5",
        "set shrink off",
        "set shrink zone",
    ] {
        assert!(t.command(alice, line));
    }
    t.run_ticks(1);
    let kept = t.game.start_settings().expect("it has settings");
    assert_eq!((kept.preset.as_deref(), kept.version), (Some("chaos"), Some(2)));
    let words: Vec<(String, String)> = kept
        .overrides
        .iter()
        .map(|(key, given)| match given {
            Given::Value(value) => (key.clone(), value.to_string()),
            Given::Words(words) => (key.clone(), words.clone()),
        })
        .collect();
    let pair = |key: &str, words: &str| (key.to_string(), words.to_string());
    assert_eq!(
        words,
        [pair("lives", "5"), pair("practice", "on"), pair("warning", "0.35"), pair("zone_speed", "2")],
        "only what is not the preset's, in the schema's order"
    );

    let stored = StartSettings {
        overrides: words.into_iter().map(|(key, words)| (key, Given::Words(words))).collect(),
        ..kept.clone()
    };
    let (mut again, _) = game();
    assert!(again.game.configure(&stored).is_empty(), "nothing dropped or clamped");
    assert_eq!(values(&again), values(&t));
    assert_eq!(again.game.start_settings(), Some(kept));
    assert!(Game::new(|_| {}, 0).start_settings().is_none(), "no settings to keep");
}

/// The keys the SDK derives count as used, and a doc line missing in
/// Russian is listed apart.
#[test]
fn derived_keys_count_as_used() {
    let game = Game::new(|g: &mut GameSetup| declare(g, Seen::default()), 0);
    assert_eq!(game.derived_keys().len(), 1 + 5 * 2 + 3 + 2, "option docs are not required");
    let table = |source| kermis_lang::read_table(source, "").unwrap();
    let own = kermis_lang::PerLang::new(|lang| Some(table(if lang == Lang::Ru { RU } else { EN })));
    let keys = crate::testing::derived_keys(&game, Some(&own));
    assert_eq!(keys.len(), 1 + 5 * 2 + 3 + 2 + 2, "the two option docs the files have count too");
    let report = crate::testing::string_report(&[], Some(&own), &keys);
    assert!(report.unused.is_empty(), "{:?}", report.unused);
    assert!(report.missing.is_empty(), "{:?}", report.missing);
    // Five settings' docs, and the option doc Russian lacks.
    assert_eq!(report.missing_docs.len(), 5 + 1);
}

choice! {
    /// A choice of a game's own under the name `scenery`.
    pub enum Backdrop {
        Hills = "hills",
        Sea = "sea",
    }
}

mod own_scenery {
    use super::*;
    settings! {
        pub struct Own {
            scenery: Backdrop = Backdrop::Hills, applies NextGame, basic;
        }
    }
}

mod sdks_scenery {
    use super::*;
    settings! {
        pub struct Themes {
            scenery: crate::SceneryChoice = crate::SceneryChoice::Random, applies NextGame, basic;
        }
    }
}

/// A `scenery` setting's words are the SDK's only when it picks the SDK's
/// themes: another one of that name keeps the game's.
#[test]
fn a_scenery_of_the_games_own_keeps_its_words() {
    let keys = |declare: fn(&mut GameSetup)| {
        let en = r#"{
            "kermis.game.test.title": "Test",
            "kermis.game.test.preset.classic": "Classic",
            "kermis.game.test.setting.scenery": "Backdrop",
            "kermis.game.test.setting.scenery.doc": "Behind it all.",
            "kermis.game.test.choice.scenery.hills": "Hills",
            "kermis.game.test.choice.scenery.sea": "Sea"
        }"#;
        let setup = move |g: &mut GameSetup| {
            g.id("test");
            g.strings(&[("en", en)]);
            declare(g);
        };
        Game::new(setup, 0).derived_keys()
    };
    let own = keys(|g| {
        g.settings::<own_scenery::Own>();
    });
    assert!(own.contains(&"kermis.game.test.choice.scenery.sea".to_string()), "{own:?}");
    let sdks = keys(|g| {
        g.settings::<sdks_scenery::Themes>();
    });
    assert!(sdks.contains(&"kermis.global.choice.scenery.off".to_string()), "{sdks:?}");
    assert!(!sdks.iter().any(|key| key.starts_with("kermis.game.test.") && key.contains("scenery")), "{sdks:?}");
}
