//! The modes the room's owner makes (`own_modes.rs`): played over the game's,
//! with what Undo, Reset and the count say of them; the pages that keep them,
//! on the in-memory host; and `/mode`.

use expect_test::expect;

use crate::form::{Form, FormInputKind, FormValue};
use crate::settings_tests::{Seen, Shrink, game, told};
use crate::testing::{Call, TestRoom, form_text};
use crate::{Given, Lang, OwnMode, OwnModeAnswer, OwnModeAsk, OwnModes, PlayerId, StartSettings, Text};

/// A mode as the host has it: over `preset`, with these values.
fn mode(code: &str, name: &str, preset: &str, values: &[(&str, &str)]) -> OwnMode {
    OwnMode {
        code: code.to_string(),
        shown_code: format!("{}-{}", &code[..3], &code[3..]),
        name: name.to_string(),
        settings: StartSettings {
            preset: Some(preset.to_string()),
            version: Some(1),
            overrides: values.iter().map(|(key, value)| (key.to_string(), Given::from(*value))).collect(),
            ..Default::default()
        },
    }
}

/// Lives 5 over Classic, and practice over Chaos (lives 1, the zone).
fn two() -> Vec<OwnMode> {
    vec![mode("AAAAAA", "Long", "classic", &[("lives", "5")]), mode("BBBBBB", "Calm", "chaos", &[("practice", "on")])]
}

fn tell(t: &mut TestRoom, modes: Vec<OwnMode>) -> Vec<String> {
    t.game.set_own_modes(Some(OwnModes { modes, most: 3, longest_name: 24 }))
}

/// Alice's own room, with these modes of hers and her menu open.
fn owned(modes: Vec<OwnMode>) -> (TestRoom, Seen, PlayerId) {
    let (mut t, seen) = game();
    let alice = t.join("Alice");
    t.game.set_owner(Some(alice));
    assert_eq!(tell(&mut t, modes), Vec::<String>::new());
    open(&mut t, alice);
    (t, seen, alice)
}

fn open(t: &mut TestRoom, player: PlayerId) {
    t.command(player, "menu");
    t.run_ticks(1);
}

fn form(t: &TestRoom, player: PlayerId) -> &Form {
    t.host.forms.get(&player).expect("a form open")
}

/// Press a button of the open form, a dialog's with `typed` in its text field
/// if it has one.
fn press(t: &mut TestRoom, player: PlayerId, button: &str, typed: &str) {
    let page = form(t, player);
    let id = page.id.clone();
    let field = page.inputs.iter().find(|input| matches!(input.kind, FormInputKind::Text { .. }));
    let values: Vec<(String, FormValue)> =
        field.iter().map(|input| (input.key.clone(), FormValue::Text(typed.to_string()))).collect();
    let values: Vec<(&str, FormValue)> = values.iter().map(|(key, value)| (key.as_str(), value.clone())).collect();
    assert!(t.answer_form(player, &id, Some(button), &values), "{button} on {id}");
    t.run_ticks(1);
}

fn buttons(t: &TestRoom, player: PlayerId) -> Vec<String> {
    form(t, player).button_ids().map(str::to_string).collect()
}

fn label(t: &TestRoom, player: PlayerId, id: &str) -> String {
    form(t, player).every_button().find(|button| button.id == id).expect("the button").label.clone()
}

fn undo_tip(t: &TestRoom, player: PlayerId) -> Option<String> {
    form(t, player).corner.as_ref().filter(|button| button.answers())?.tooltip.clone()
}

fn lines(t: &TestRoom, player: PlayerId) -> Vec<&str> {
    let form = form(t, player);
    form.body.iter().chain(&form.foot).map(|line| line.text.as_str()).collect()
}

fn asks(t: &TestRoom) -> Vec<OwnModeAsk> {
    t.host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::OwnMode(_, ask) => Some(ask.clone()),
            _ => None,
        })
        .collect()
}

/// What came of an ask, as the host tells it; said on the page?
fn answered(t: &mut TestRoom, player: PlayerId, done: bool, words: &str, plays: Option<&str>) -> bool {
    let words = Text::plain(words.to_string());
    let said = t.game.own_mode_answered(player, &OwnModeAnswer { done, words, plays: plays.map(str::to_string) });
    t.run_ticks(1);
    said
}

/// The settings kept, as "mode over preset: key=value".
fn kept(t: &TestRoom) -> String {
    let StartSettings { preset, overrides, mode, .. } = t.game.start_settings().expect("settings");
    let values: Vec<String> = overrides.iter().map(|(key, value)| format!("{key}={value}")).collect();
    format!("{} over {}: {}", mode.as_deref().unwrap_or("-"), preset.unwrap(), values.join(" "))
}

fn current(t: &TestRoom, key: &str) -> String {
    t.game.state_settings().upcoming(key).expect("a setting").to_string()
}

/// A pick plays the mode and is one step; Reset goes back to the mode as it was
/// saved, and what is counted is counted from there.
#[test]
fn an_own_mode_is_a_layer_of_its_own() {
    let (mut t, _, alice) = owned(two());
    t.command(alice, "set shrink off");
    t.run_ticks(1);
    press(&mut t, alice, "modes", "");
    assert_eq!(buttons(&t, alice), ["mode.classic", "mode.chaos", "own.AAAAAA", "own.BBBBBB", "mine", "take", "back"]);
    press(&mut t, alice, "own.BBBBBB", "");
    assert_eq!(kept(&t), "BBBBBB over chaos: practice=on");
    assert_eq!([current(&t, "lives"), current(&t, "practice"), current(&t, "shrink")], ["1", "on", "zone"]);
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Mode: Calm → Classic"));
    assert_eq!(label(&t, alice, "advanced"), "All settings…", "a mode's own values are no changes by hand");
    assert!(!buttons(&t, alice).iter().any(|id| id == "reset" || id == "save"));

    // By hand over it, one of them back to what the game's mode has.
    t.command(alice, "set lives 7");
    t.command(alice, "set practice off");
    t.run_ticks(1);
    assert_eq!(kept(&t), "BBBBBB over chaos: lives=7");
    assert_eq!(label(&t, alice, "advanced"), "All settings · changed: 2");
    let reset = form(&t, alice).buttons.iter().find(|button| button.id == "reset").expect("Reset").clone();
    assert!(reset.tooltip.unwrap().contains("by hand: 2"));
    press(&mut t, alice, "reset", "");
    assert_eq!(kept(&t), "BBBBBB over chaos: practice=on", "to the mode as it was saved");
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("The host's changes: 2"));
    press(&mut t, alice, "undo", "");
    assert_eq!(kept(&t), "BBBBBB over chaos: lives=7");

    // Back through all of it.
    for _ in 0..2 {
        press(&mut t, alice, "undo", "");
    }
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Mode: Calm → Classic"));
    press(&mut t, alice, "undo", "");
    assert_eq!(kept(&t), "- over classic: shrink=off");
}

/// In a game a pick waits for each setting's moment, and undoing it leaves
/// nothing waiting.
#[test]
fn an_own_mode_waits_as_any_change_does() {
    let (mut t, seen, alice) = owned(two());
    t.run_until_phase("Play", 20).expect("the game");
    t.command(alice, "mode calm");
    t.run_ticks(1);
    let settings = t.game.state_settings();
    let now = |key: &str| settings.value(key).unwrap().to_string();
    assert_eq!([now("lives"), now("shrink"), now("practice")], ["3", "erosion", "on"]);
    assert_eq!([current(&t, "lives"), current(&t, "shrink")], ["1", "zone"]);
    t.command(alice, "round");
    t.run_ticks(1);
    let round = seen.borrow().last().cloned().unwrap();
    assert_eq!((round.lives, round.shrink, round.practice), (3, Shrink::Zone, true));
    press(&mut t, alice, "undo", "");
    let settings = t.game.state_settings();
    assert_eq!(settings.value("practice"), settings.upcoming("practice"));
    assert_eq!([current(&t, "lives"), current(&t, "shrink"), current(&t, "practice")], ["3", "erosion", "off"]);
}

/// A room starts on the mode it was left on; one that is gone since, or was
/// told by nobody, leaves the same values as changes by hand.
#[test]
fn a_room_starts_on_an_own_mode() {
    let start = StartSettings {
        preset: Some("chaos".into()),
        version: Some(2),
        overrides: vec![("practice".into(), "on".into()), ("lives".into(), "7".into())],
        mode: Some("BBBBBB".into()),
        ..Default::default()
    };
    let (mut t, _) = game();
    tell(&mut t, two());
    assert_eq!(t.game.configure(&start), Vec::<String>::new());
    assert_eq!(kept(&t), "BBBBBB over chaos: lives=7 practice=on");
    let alice = t.join("Alice");
    t.game.set_owner(Some(alice));
    open(&mut t, alice);
    assert_eq!(label(&t, alice, "advanced"), "All settings · changed: 1", "the lives alone");
    tell(&mut t, vec![]);
    t.run_ticks(1);
    assert_eq!(kept(&t), "- over chaos: lives=7 practice=on");
    assert_eq!(label(&t, alice, "advanced"), "All settings · changed: 2", "both, and the open page says so");

    let (mut t, _) = game();
    assert_eq!(t.game.configure(&start).len(), 1, "a line of a mode nobody told of");
    assert_eq!(kept(&t), "- over chaos: lives=7 practice=on");
}

/// The game moved on: a preset it lost is its defaults, a key it lost goes, a
/// value out of range comes in; the mode stays, and what it says is so.
#[test]
fn a_mode_the_game_outgrew_stays() {
    let (mut t, _, alice) = owned(vec![]);
    let old = mode("CCCCCC", "Old", "gone", &[("lives", "99"), ("jumps", "2"), ("shrink", "square")]);
    let notes = tell(&mut t, vec![old]);
    assert_eq!(notes.len(), 4, "{notes:?}");
    assert!(notes.iter().all(|note| note.starts_with("mode CCCCCC: ")), "{notes:?}");
    t.command(alice, "mode Old");
    t.run_ticks(1);
    assert_eq!(kept(&t), "CCCCCC over classic: lives=10");
    assert_eq!(label(&t, alice, "advanced"), "All settings…", "nothing by hand");
}

/// A mode deleted while it is played, and in the steps: its values stay, and
/// Undo goes back to the game's mode under it.
#[test]
fn a_mode_that_is_gone_leaves_its_values() {
    let (mut t, _, alice) = owned(two());
    t.command(alice, "mode long");
    t.command(alice, "mode calm");
    t.run_ticks(1);
    let calm = two().split_off(1);
    tell(&mut t, calm);
    t.run_ticks(1);
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Mode: Calm → Classic"));
    press(&mut t, alice, "undo", "");
    assert_eq!(kept(&t), "- over classic: lives=5");
}

/// Save asks a name on a page of text; the page stays until the answer, asks
/// once, keeps what was typed when refused, and the room then plays the mode
/// that was made of its settings, with nothing changed by hand.
#[test]
fn the_settings_are_saved_as_a_mode() {
    let (mut t, _, alice) = owned(vec![]);
    assert!(!buttons(&t, alice).contains(&"save".to_string()), "nothing to save");
    t.command(alice, "set lives 5");
    t.run_ticks(1);
    press(&mut t, alice, "save", "");
    let drawn = t.host.calls.len();
    press(&mut t, alice, "save", " §k ");
    press(&mut t, alice, "save", "again");
    let settings = t.game.start_settings().unwrap();
    assert_eq!(asks(&t), [OwnModeAsk::Save { name: " §k ".into(), settings: settings.clone() }], "once");
    // Another's change does not take the words from under the player.
    t.command(alice, "set practice on");
    t.run_ticks(1);
    let redrawn = |t: &TestRoom| t.host.calls[drawn..].iter().any(|(_, call)| matches!(call, Call::Form(..)));
    assert!(!redrawn(&t));
    t.command(alice, "set practice off");
    assert!(answered(&mut t, alice, false, "Not a name.", None));
    let page = form(&t, alice);
    assert_eq!((page.id.as_str(), page.body[0].text.as_str()), ("new", "Not a name."));
    assert_eq!(page.inputs[0].kind, FormInputKind::Text { value: " §k ".into(), longest: 24 });

    press(&mut t, alice, "save", "Long");
    tell(&mut t, vec![two().remove(0)]);
    assert!(answered(&mut t, alice, true, "Saved.", Some("AAAAAA")));
    assert_eq!((form(&t, alice).id.as_str(), lines(&t, alice)[0]), ("room", "Saved."));
    assert_eq!(kept(&t), "AAAAAA over classic: lives=5");
    assert_eq!(label(&t, alice, "advanced"), "All settings…");
    // Undo knows the change, and not the saving.
    press(&mut t, alice, "undo", "");
    assert_eq!(kept(&t), "AAAAAA over classic: ");
    assert_eq!(label(&t, alice, "advanced"), "All settings · changed: 1");
    assert_eq!(undo_tip(&t, alice), None);
}

/// Settings that moved on while the mode was being saved are not that mode's;
/// and an answer with no page to say it on is the host's to say.
#[test]
fn what_was_changed_since_is_not_the_saved_mode() {
    let (mut t, _, alice) = owned(two());
    t.command(alice, "set lives 5");
    t.command(alice, "set practice on");
    t.run_ticks(1);
    press(&mut t, alice, "save", "");
    press(&mut t, alice, "save", "Mine");
    press(&mut t, alice, "back", "");
    assert_eq!(form(&t, alice).id, "room", "nobody is held by an answer that does not come");
    assert!(!answered(&mut t, alice, true, "Saved.", Some("AAAAAA")));
    assert_eq!(kept(&t), "- over classic: lives=5 practice=on");
}

/// With an own mode played, Save asks which is meant; past the most there can
/// be, a new one is refused before a name is asked.
#[test]
fn a_mode_played_is_updated_or_a_new_one_made() {
    let mut modes = two();
    modes.push(mode("DDDDDD", "Third", "classic", &[("lives", "2")]));
    let (mut t, _, alice) = owned(modes);
    t.command(alice, "mode long");
    t.command(alice, "set lives 6");
    t.run_ticks(1);
    press(&mut t, alice, "save", "");
    assert_eq!(buttons(&t, alice), ["update", "new", "back"]);
    press(&mut t, alice, "new", "");
    assert_eq!(form(&t, alice).id, "save");
    assert!(lines(&t, alice)[0].starts_with("You have 3 modes"), "{:?}", lines(&t, alice));
    press(&mut t, alice, "update", "");
    let settings = t.game.start_settings().unwrap();
    assert_eq!(asks(&t), [OwnModeAsk::Update { code: "AAAAAA".into(), settings }]);
    tell(&mut t, vec![mode("AAAAAA", "Long", "classic", &[("lives", "6")])]);
    assert!(answered(&mut t, alice, true, "Updated.", Some("AAAAAA")));
    assert_eq!(label(&t, alice, "advanced"), "All settings…");
    assert!(!buttons(&t, alice).contains(&"save".to_string()));
}

/// A mode's own page: its code to copy, a new name, and deleting it, which
/// asks once more; and a code taken from the Modes page.
#[test]
fn a_mode_is_renamed_deleted_and_taken() {
    let (mut t, _, alice) = owned(two());
    press(&mut t, alice, "modes", "");
    press(&mut t, alice, "mine", "");
    press(&mut t, alice, "own.AAAAAA", "");
    let copy = form(&t, alice).buttons[0].clone();
    assert_eq!((copy.label.as_str(), copy.copies, copy.answers()), ("AAA-AAA", true, false));
    press(&mut t, alice, "rename", "");
    assert_eq!(form(&t, alice).inputs[0].kind, FormInputKind::Text { value: "Long".into(), longest: 24 });
    press(&mut t, alice, "save", "Longer");
    let mut modes = two();
    modes[0].name = "Longer".into();
    tell(&mut t, modes);
    assert!(answered(&mut t, alice, true, "Renamed.", None));
    assert_eq!((form(&t, alice).title.as_str(), lines(&t, alice)[0]), ("Longer", "Renamed."));

    press(&mut t, alice, "delete", "");
    assert_eq!(asks(&t).len(), 1, "asked once more first");
    press(&mut t, alice, "delete", "");
    tell(&mut t, two().split_off(1));
    assert!(answered(&mut t, alice, true, "Deleted.", None));
    assert_eq!((form(&t, alice).id.as_str(), buttons(&t, alice)), ("mine", vec!["own.BBBBBB".into(), "back".into()]));

    press(&mut t, alice, "back", "");
    press(&mut t, alice, "take", "");
    press(&mut t, alice, "take", "abc-def");
    tell(&mut t, two());
    assert!(answered(&mut t, alice, true, "Yours.", None));
    assert_eq!(form(&t, alice).id, "modes");
    let asked = [
        OwnModeAsk::Rename { code: "AAAAAA".into(), name: "Longer".into() },
        OwnModeAsk::Delete { code: "AAAAAA".into() },
        OwnModeAsk::Take { code: "abc-def".into() },
    ];
    assert_eq!(asks(&t), asked);
    assert_eq!(kept(&t), "- over classic: ", "taken, not played");
}

/// Whoever is not the owner sees the name of the mode played, and no way to
/// keep, take or see a code; nor does the host of a room that is nobody's own,
/// who may still pick.
#[test]
fn only_the_owner_keeps_modes() {
    let (mut t, _, alice) = owned(two());
    let bob = t.join("Bob");
    t.command(alice, "mode long");
    t.command(alice, "set practice on");
    open(&mut t, bob);
    assert_eq!(lines(&t, bob)[1], "Mode: Long");
    let from = t.host.calls.len();
    t.command(bob, "mode code ABC-DEF");
    t.command(bob, "mode calm");
    t.run_ticks(1);
    let no = ["Only the room's owner can take a mode by its code.", "Only the host can change settings."];
    assert_eq!(told(&t, bob, from), no);
    // Forged, of pages that are not theirs.
    for (page, button) in [("room", "save"), ("room", "modes"), ("own.AAAAAA", "delete")] {
        t.send(crate::RoomEvent::Form(crate::FormAnswer {
            player: bob,
            form: page.into(),
            action: crate::FormAction::Button(button.into()),
            values: vec![],
        }));
        t.run_ticks(1);
        assert_eq!(form(&t, bob).id, "room", "{button}");
    }
    // The owner's pages go with the owner.
    press(&mut t, alice, "save", "");
    press(&mut t, alice, "new", "");
    t.game.set_owner(Some(bob));
    t.run_ticks(1);
    assert_eq!(form(&t, alice).id, "room");
    assert_eq!(asks(&t), []);

    let (mut t, _) = game();
    let alice = t.join("Alice");
    tell(&mut t, two());
    t.command(alice, "set practice on");
    open(&mut t, alice);
    assert!(!buttons(&t, alice).contains(&"save".to_string()));
    press(&mut t, alice, "modes", "");
    assert_eq!(buttons(&t, alice), ["mode.classic", "mode.chaos", "own.AAAAAA", "own.BBBBBB", "back"]);
    press(&mut t, alice, "own.AAAAAA", "");
    assert_eq!(kept(&t), "AAAAAA over classic: lives=5");
}

/// `/mode` lists them, plays one by its name in any case, and takes a code;
/// where nobody keeps modes there is nothing of it.
#[test]
fn the_command_knows_own_modes() {
    let mut modes = two();
    modes.push(mode("DDDDDD", "code", "classic", &[("lives", "2")]));
    let (mut t, _, alice) = owned(modes);
    let mut say = |line: &str| {
        let from = t.host.calls.len();
        t.command(alice, line);
        t.run_ticks(1);
        told(&t, alice, from)
    };
    let list =
        ["Modes: Classic (classic), Chaos (chaos). Now: Classic.", "The room owner's modes:", "Long; Calm; code"];
    assert_eq!(say("mode"), list);
    assert_eq!(say("mode LONG"), ["Mode Long: each setting changes when it applies."]);
    assert_eq!(say("mode code"), ["Mode code: each setting changes when it applies."], "a mode of that name");
    assert_eq!(say("mode nope"), ["There is no mode nope. /mode lists them."]);
    assert_eq!(say("mode code abc-def"), Vec::<String>::new(), "the host answers");
    assert_eq!(asks(&t), [OwnModeAsk::Take { code: "abc-def".into() }]);
    assert!(!answered(&mut t, alice, true, "Yours.", None), "in chat, the menu having asked nothing");

    let (mut t, _) = game();
    let alice = t.join("Alice");
    let from = t.host.calls.len();
    t.command(alice, "mode");
    t.run_ticks(1);
    assert_eq!(told(&t, alice, from), ["Modes: Classic (classic), Chaos (chaos). Now: Classic."]);
}

/// A name is a player's words: no key, no placeholder, no number for a plural.
#[test]
fn a_name_is_shown_as_it_is() {
    for name in ["kermis.game.test.title", "{count}", "{next} {value}", "#one", "$s %1$s \\n"] {
        let (mut t, _, alice) = owned(vec![mode("AAAAAA", name, "classic", &[("lives", "5")])]);
        press(&mut t, alice, "modes", "");
        assert_eq!(label(&t, alice, "own.AAAAAA"), name);
        press(&mut t, alice, "own.AAAAAA", "");
        assert_eq!(undo_tip(&t, alice), Some(format!("Mode: {name} → Classic")));
        t.command(alice, "set lives 6");
        t.run_ticks(1);
        press(&mut t, alice, "save", "");
        assert_eq!(lines(&t, alice), [format!("You play your mode {name} with 1 change.")]);
    }
}

/// Every page of the owner's modes, in one language.
fn pages(lang: Lang) -> String {
    let (mut t, _) = game();
    let alice = t.join_in("Alice", lang);
    t.game.set_owner(Some(alice));
    tell(&mut t, two());
    t.command(alice, "mode long");
    t.command(alice, "set practice on");
    open(&mut t, alice);
    let mut shown = String::new();
    for button in ["", "save", "new", "back", "modes", "take", "back", "mine", "own.AAAAAA", "rename", "back", "delete"]
    {
        if !button.is_empty() {
            press(&mut t, alice, button, "");
        }
        if button != "back" {
            shown += &form_text(form(&t, alice));
        }
    }
    shown
}

#[test]
fn the_pages_in_english() {
    expect![[r##"
        # Test — room (room)
        Lives: 5 (1..=10 by 1)
            Lives each player starts with.
        Shrink: (x) Erosion ( ) Zone ( ) Off
            How the floor shrinks.
            Erosion: The edge goes first.
            Zone: A circle closes in.
        Practice: [on]
            Nobody loses.
        <Undo> Practice: on → off
        <Modes…> Long — Lives: 5
        <All settings · changed: 1>
        <How to play>
        <Reset changes> Back to the mode as it is. Changes made by hand: 1. Undo brings them back.
        <Save mode…> Keep these settings as a mode of your own: play it again, give it to friends by its code.
        | Ready to start
        <Start*>
        # Save mode (save)
        | You play your mode Long with 1 change.
        <Update this mode*>
        <Save as a new mode…>
        <← Back>
        # New mode (new)
        | Up to 24 characters.
        Name: "" (text, to 24)
            Up to 24 characters.
        <Save*>
        <← Back>
        # Test: modes (modes)
        | Hover a mode to see what it is.
        | A pick takes back what was changed by hand; Undo brings it back.
        <Classic> Classic — the game's usual settings
        <Chaos> Chaos — Lives: 1, Shrink: Zone
        <My modes>
        <Long> Long — Lives: 5
        <Calm> Calm — Lives: 1, Shrink: Zone, Practice: on
        <Codes and names…>
        <Enter a code…>
        <← Back>
        # A mode by its code (take)
        | Enter a code you were given, like ABC-DEF: a copy of that mode will be yours.
        Code: "" (text, to 16)
            Enter a code you were given, like ABC-DEF: a copy of that mode will be yours.
        <Get the mode*>
        <← Back>
        # My modes (mine)
        | Click a mode to see its code, rename it or delete it.
        <Long> Long — Lives: 5
        <Calm> Calm — Lives: 1, Shrink: Zone, Practice: on
        <← Back>
        # Long (own.AAAAAA)
        | Long — Lives: 5
        |
        | The mode's code. Whoever enters it under Modes, or types /mode code AAA-AAA, gets a copy of the mode as it is then.
        <AAA-AAA> Click to copy
        <Rename…>
        <Delete…>
        <← Back>
        # Long (own.rename.AAAAAA)
        | Up to 24 characters.
        Name: "Long" (text, to 24)
            Up to 24 characters.
        <Save*>
        <← Back>
        # Delete the mode? (own.delete.AAAAAA)
        | Long will be gone for good, and its code will stop working. Copies others took stay theirs.
        <Delete>
        <← Back>
    "##]]
    .assert_eq(&pages(Lang::En));
}

#[test]
fn the_pages_in_russian() {
    expect![[r##"
        # Тест — комната (room)
        Жизни: 5 (1..=10 by 1)
            Lives each player starts with.
        Сужение: (x) По краям ( ) Зона ( ) Нет
            How the floor shrinks.
            По краям: Сначала уходит край.
            Зона: A circle closes in.
        Тренировка: [on]
            Nobody loses.
        <Отменить> Тренировка: вкл. → выкл.
        <Режимы…> Long — Жизни: 5
        <Все настройки · изменено: 1>
        <Как играть>
        <Сбросить> Вернуть режим как он есть. Изменено вручную: 1. «Отменить» вернёт изменения.
        <Сохранить как…> Сохранить эти настройки как свой режим: сыграть в него снова, поделиться с друзьями по коду.
        | Можно начинать
        <Начать*>
        # Сохранить режим (save)
        | Сейчас твой режим «Long», в нём 1 изменение.
        <Обновить этот режим*>
        <Сохранить как новый…>
        <← Назад>
        # Новый режим (new)
        | До 24 символов.
        Название: "" (text, to 24)
            До 24 символов.
        <Сохранить*>
        <← Назад>
        # Тест: режимы (modes)
        | Наведи на режим, чтобы увидеть, чем он отличается.
        | Выбор режима сбрасывает то, что изменено вручную; «Отменить» это вернёт.
        <Классика> Классика — обычные настройки игры
        <Хаос> Хаос — Жизни: 1, Сужение: Зона
        <Мои режимы>
        <Long> Long — Жизни: 5
        <Calm> Calm — Жизни: 1, Сужение: Зона, Тренировка: вкл.
        <Коды и названия…>
        <Ввести код…>
        <← Назад>
        # Режим по коду (take)
        | Введи код, который тебе дали, например ABC-DEF: копия режима станет твоей.
        Код: "" (text, to 16)
            Введи код, который тебе дали, например ABC-DEF: копия режима станет твоей.
        <Получить режим*>
        <← Назад>
        # Мои режимы (mine)
        | Нажми на режим, чтобы увидеть его код, переименовать или удалить.
        <Long> Long — Жизни: 5
        <Calm> Calm — Жизни: 1, Сужение: Зона, Тренировка: вкл.
        <← Назад>
        # Long (own.AAAAAA)
        | Long — Жизни: 5
        |
        | Код режима. Кто введёт его в «Режимах» или напишет /mode code AAA-AAA, получит копию режима, каким он будет в тот момент.
        <AAA-AAA> Нажми, чтобы скопировать
        <Переименовать…>
        <Удалить…>
        <← Назад>
        # Long (own.rename.AAAAAA)
        | До 24 символов.
        Название: "Long" (text, to 24)
            До 24 символов.
        <Сохранить*>
        <← Назад>
        # Удалить режим? (own.delete.AAAAAA)
        | Режим «Long» исчезнет навсегда, а его код перестанет работать. У тех, кто взял копию, она останется.
        <Удалить>
        <← Назад>
    "##]]
    .assert_eq(&pages(Lang::Ru));
}
