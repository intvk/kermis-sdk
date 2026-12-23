//! Text for each player in their language, on the in-memory host: what a
//! broadcast costs, what one player gets, the persistent things in every
//! language, the fallback's warning, and the game's own files.

use crate::testing::{Call, TestRoom};
use crate::{
    Audience, Bossbar, Event, GameSetup, Lang, Lobby, Menu, Next, NoTimer, PerLang, Phase, Room, Sidebar, Ticks, Title,
    tr,
};

const EN: &str = r#"{
    "kermis.game.test.hello": "Hello, {name}",
    "kermis.game.test.pick": "Pick one",
    "kermis.game.test.only_en": "English only"
}"#;
const RU: &str = r#"{
    "kermis.game.test.hello": "Привет, {name}",
    "kermis.game.test.pick": "Выберите"
}"#;

/// A round that answers chat lines with display calls.
struct Talker;

impl Phase for Talker {
    type Timer = NoTimer;

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        let Event::Chat(chat) = event else { return Next::Stay };
        let name = room.name(chat.player);
        match chat.text.as_str() {
            "hello" => room.broadcast(tr!("kermis.game.test.hello", name = name)),
            "hello me" => room.message(chat.player, tr!("kermis.game.test.hello", name = name)),
            "title" => room.title_all(Title::new(tr!("kermis.game.test.pick")).subtitle("!")),
            "bar" => {
                let pick = tr!("kermis.game.test.pick");
                let bar = PerLang::new(|lang| Bossbar::new(room.text(lang, &pick)));
                room.bossbar("b", bar);
            }
            "sidebar" => room.sidebar(PerLang::new(|lang| Sidebar::new(lang.code(), ["1"]))),
            "menu" => room.menu(chat.player, Menu::new("m", tr!("kermis.game.test.pick")).option("a", "A")),
            "missing" => room.broadcast(tr!("kermis.game.test.only_en")),
            _ => {}
        }
        Next::Stay
    }
}

fn talking() -> TestRoom {
    TestRoom::new(|g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", EN), ("ru", RU)]);
        g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(1) });
        g.on_start(|_room| Next::to(Talker));
    })
}

/// The calls since `from`.
fn since(t: &TestRoom, from: usize) -> Vec<Call> {
    t.host.calls[from..].iter().map(|(_, call)| call.clone()).collect()
}

fn messages_since(t: &TestRoom, from: usize) -> Vec<(Audience, String)> {
    since(t, from).iter().flat_map(Call::messages).collect()
}

/// A broadcast goes once to everybody while they all read one language,
/// and once per language when two are here: never once per player.
#[test]
fn a_broadcast_is_one_message_per_language_present() {
    let mut t = talking();
    let alice = t.join("Alice");
    t.run_until_phase("Talker", 20).expect("started");
    let from = t.host.calls.len();
    t.chat(alice, "hello");
    t.run_ticks(1);
    assert_eq!(messages_since(&t, from), [(Audience::All, "Hello, Alice".to_string())]);

    let boris = t.join_in("Boris", Lang::Ru);
    let carol = t.join("Carol");
    t.run_ticks(1);
    let from = t.host.calls.len();
    t.chat(alice, "hello");
    t.run_ticks(1);
    assert_eq!(
        messages_since(&t, from),
        [(Audience::Lang(Lang::En), "Hello, Alice".to_string()), (Audience::Lang(Lang::Ru), "Привет, Alice".into())]
    );

    // One player: their language.
    let from = t.host.calls.len();
    t.chat(boris, "hello me");
    t.chat(carol, "hello me");
    t.run_ticks(1);
    assert_eq!(
        messages_since(&t, from),
        [(Audience::Player(boris), "Привет, Boris".to_string()), (Audience::Player(carol), "Hello, Carol".into())]
    );

    // Russian alone: once, to everybody, in Russian.
    t.leave(alice);
    t.leave(carol);
    t.run_ticks(1);
    let from = t.host.calls.len();
    t.chat(boris, "hello");
    t.run_ticks(1);
    assert_eq!(messages_since(&t, from), [(Audience::All, "Привет, Boris".to_string())]);
}

/// A title for everybody is rendered per language like a broadcast, its
/// subtitle with it, plain words as they are.
#[test]
fn a_title_is_rendered_per_language() {
    let mut t = talking();
    let alice = t.join("Alice");
    t.join_in("Boris", Lang::Ru);
    t.run_until_phase("Talker", 20).expect("started");
    let from = t.host.calls.len();
    t.chat(alice, "title");
    t.run_ticks(1);
    let titles: Vec<(Audience, String, String)> = since(&t, from)
        .into_iter()
        .filter_map(|call| match call {
            Call::Title(to, title) => Some((to, title.title.as_str().into(), title.subtitle.as_str().into())),
            _ => None,
        })
        .collect();
    assert_eq!(
        titles,
        [
            (Audience::Lang(Lang::En), "Pick one".to_string(), "!".to_string()),
            (Audience::Lang(Lang::Ru), "Выберите".to_string(), "!".to_string())
        ]
    );
}

/// What stays up crosses in every language, whoever is here, so the host
/// can show a player who switches the other version: a boss bar, a
/// sidebar, a menu.
#[test]
fn what_stays_up_crosses_in_every_language() {
    let mut t = talking();
    let alice = t.join("Alice");
    t.run_until_phase("Talker", 20).expect("started");
    for line in ["bar", "sidebar", "menu"] {
        t.chat(alice, line);
    }
    t.run_ticks(1);
    let bar = &t.host.bossbars["b"];
    assert_eq!(bar.get(Lang::En).title.plain(), "Pick one");
    assert_eq!(bar.get(Lang::Ru).title.plain(), "Выберите");
    let sidebar = t.host.calls.iter().rev().find_map(|(_, call)| match call {
        Call::Sidebar(Audience::All, Some(sidebar)) => Some(sidebar.clone()),
        _ => None,
    });
    let sidebar = sidebar.expect("a sidebar");
    assert_eq!((sidebar.get(Lang::En).title.as_str(), sidebar.get(Lang::Ru).title.as_str()), ("en", "ru"));
    let menu = t.host.calls.iter().rev().find_map(|(_, call)| match call {
        Call::Menu(_, menu) => Some(menu.clone()),
        _ => None,
    });
    let menu = menu.expect("a menu");
    assert_eq!(menu.get(Lang::En).title.as_str(), "Pick one");
    assert_eq!(menu.get(Lang::Ru).title.as_str(), "Выберите");
    assert_eq!(menu.get(Lang::Ru).options[0].label.as_str(), "A", "plain words in both");
    assert_eq!(t.host.menus[&alice].title.as_str(), "Pick one", "shown in hers");

    // She switches: what she is sent next is in Russian, and the menu she
    // has open is the Russian one.
    t.set_lang(alice, Lang::Ru);
    assert_eq!(t.host.menus[&alice].title.as_str(), "Выберите");
    let from = t.host.calls.len();
    t.chat(alice, "hello");
    t.run_ticks(1);
    assert_eq!(messages_since(&t, from), [(Audience::All, "Привет, Alice".to_string())]);
}

/// A line with no Russian shows in English to a Russian reader, and the
/// room's log hears of it once, however often it is sent.
#[test]
fn a_missing_translation_is_english_and_warned_once() {
    let mut t = talking();
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_until_phase("Talker", 20).expect("started");
    for _ in 0..3 {
        t.chat(boris, "missing");
        t.run_ticks(1);
    }
    let english: Vec<_> = t.messages().into_iter().filter(|(_, _, text)| text == "English only").collect();
    assert_eq!(english.len(), 3);
    let warned: Vec<_> = t.warnings().into_iter().filter(|line| line.contains("kermis.game.test.only_en")).collect();
    assert_eq!(warned, ["kermis.game.test.only_en: no ru text; English shown"]);
}

/// The SDK's own lines are in the reader's language too: the lobby's.
#[test]
fn the_sdks_own_lines_are_in_the_readers_language() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(40) });
        g.on_start(|_room| Next::to(Talker));
    });
    t.join_in("Boris", Lang::Ru);
    t.run_ticks(2);
    let bars: Vec<String> = t
        .host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::Actionbar(_, text) => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(bars.last().map(String::as_str), Some("Нужен ещё 1 игрок (1/8)"));
    t.join("Alice");
    t.run_ticks(1);
    let joined = t.notices();
    assert_eq!(
        joined.last().map(|(_, to, notice)| (*to, notice.without_pack.as_str())),
        Some((Audience::Lang(Lang::Ru), "Alice заходит (2/8)"))
    );
}

/// A game's file that holds a key outside its own namespace, or no id with
/// files, is the reason the room refuses to open; the game runs on the
/// SDK's strings meanwhile.
#[test]
fn a_bad_string_file_is_the_reason_to_refuse() {
    let game = |file: &'static str, id: Option<&'static str>| {
        crate::Game::new(
            move |g: &mut GameSetup| {
                if let Some(id) = id {
                    g.id(id);
                }
                g.strings(&[("ru", file)]);
            },
            0,
        )
    };
    let stolen = game(r#"{"kermis.global.ending.nobody": "Ничья"}"#, Some("test"));
    let error = stolen.strings_error().expect("refused");
    assert!(error.contains("\"kermis.global.ending.nobody\""), "{error}");
    // The SDK's line is still the SDK's.
    assert_eq!(stolen.text(Lang::Ru, &tr!("kermis.global.ending.nobody")), "Победителя нет");
    assert!(game(RU, None).strings_error().expect("refused").contains("no id"));
    assert!(game("{", Some("test")).strings_error().is_some());
    assert_eq!(game(RU, Some("test")).strings_error(), None);
}

/// The SDK's own keys: every `tr!` of the SDK, the room and what runs
/// uploaded games, and every key the SDK's own team settings and a `scenery`
/// setting derive, has its line in every language, and every key of
/// the SDK's files is used by one of them.
#[test]
fn the_sdk_and_the_room_use_exactly_the_sdks_strings() {
    let sdk = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let own = kermis_lang::check::own_files(sdk).expect("the SDK's files");
    // The SDK is published without the room, and there some keys look unused.
    let room = [sdk.join("../room/src"), sdk.join("../guest/src")];
    let whole = room.iter().all(|sources| sources.is_dir());
    let sources = [vec![sdk.join("src")], if whole { room.to_vec() } else { vec![] }].concat();
    let derived = [crate::team_layout::derived_keys(), crate::scenery::derived_keys()].concat();
    let report = crate::testing::string_report(&sources, Some(&own), &derived);
    kermis_lang::check::judge("kermis-sdk", &report);
    assert!(report.missing.is_empty(), "the SDK's strings are whole in every language: {:?}", report.missing);
    assert!(report.missing_docs.is_empty(), "and its doc lines: {:?}", report.missing_docs);
    assert!(!whole || report.unused.is_empty(), "the SDK's files hold no dead keys: {:?}", report.unused);
}
