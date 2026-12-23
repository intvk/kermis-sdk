//! The room menu (`settings_menu.rs`) on the in-memory host: its pages, a
//! change taken at once through the commands' doors and taken back by Undo,
//! when each takes effect, the Mode, who sees inputs, All settings
//! following the modes, and that it lives outside the phases.

use crate::entry::Entry;
use crate::form::{Form, FormAction, FormAnswer, FormButtonKind, FormButtonState, FormInputKind, FormValue, Tone};
use crate::settings_tests::{Shrink, game, told};
use crate::testing::{Call, TestRoom};
use crate::{Audience, Color, GameSetup, Lang, Lobby, Next, PlayerId, RoomEvent, Text, Ticks, settings};

/// The form a player has open, in their language.
fn form(t: &TestRoom, player: PlayerId) -> &Form {
    t.host.forms.get(&player).expect("a form open")
}

/// What an input of the open form holds, as an answer would carry it.
fn value(t: &TestRoom, player: PlayerId, key: &str) -> Option<FormValue> {
    let input = form(t, player).inputs.iter().find(|input| input.key == key)?;
    Some(match &input.kind {
        FormInputKind::Toggle { on } => FormValue::Toggle(*on),
        FormInputKind::Number { value, .. } => FormValue::Number(*value),
        FormInputKind::Choice { selected, .. } => FormValue::Choice(selected.clone()),
        FormInputKind::Text { value, .. } => FormValue::Text(value.clone()),
    })
}

/// Press a button of the open form as the client does: every input with
/// what it holds, `changes` over them; then a tick.
fn press(t: &mut TestRoom, player: PlayerId, button: &str, changes: &[(&str, FormValue)]) {
    let open = form(t, player).clone();
    let mut values: Vec<(&str, FormValue)> =
        open.inputs.iter().map(|input| (input.key.as_str(), value(t, player, &input.key).unwrap())).collect();
    for (key, changed) in changes {
        match values.iter_mut().find(|(known, _)| known == key) {
            Some(slot) => slot.1 = changed.clone(),
            None => values.push((key, changed.clone())),
        }
    }
    assert!(t.answer_form(player, &open.id, Some(button), &values), "{button} on {}", open.id);
    t.run_ticks(1);
}

/// Close the open form as the client's dialog does, Escape included: the
/// exit's action, with every input, `changes` over them; then a tick.
fn close(t: &mut TestRoom, player: PlayerId, changes: &[(&str, FormValue)]) {
    let open = form(t, player).id.clone();
    assert!(t.answer_form(player, &open, None, changes));
    t.run_ticks(1);
}

/// What an input of the open form says of when its change takes effect, and
/// the line of what waits; `None` with no note.
fn note(t: &TestRoom, player: PlayerId, key: &str) -> Option<(String, Option<String>)> {
    let input = form(t, player).inputs.iter().find(|input| input.key == key).expect("the input");
    input.note.as_ref().map(|note| (note.words.clone(), note.line.clone()))
}

/// What Undo says it brings back, while the page has it.
fn undo_tip(t: &TestRoom, player: PlayerId) -> Option<String> {
    let undo = form(t, player).corner.as_ref().filter(|button| button.answers())?;
    assert_eq!(undo.id, "undo");
    Some(undo.tooltip.clone().expect("Undo says what comes back"))
}

fn number(value: f64) -> FormValue {
    FormValue::Number(value)
}

fn option(id: &str) -> FormValue {
    FormValue::Choice(id.into())
}

fn has_line(t: &TestRoom, player: PlayerId, line: &str) -> bool {
    let form = form(t, player);
    form.body.iter().chain(&form.foot).any(|known| known.text == line)
}

fn buttons(t: &TestRoom, player: PlayerId) -> Vec<String> {
    form(t, player).button_ids().map(str::to_string).collect()
}

/// The labels of the open form's buttons, row by row as they go together.
fn rows(t: &TestRoom, player: PlayerId) -> Vec<Vec<&str>> {
    let buttons = &form(t, player).buttons;
    buttons.split_inclusive(|b| b.ends_row).map(|row| row.iter().map(|b| b.label.as_str()).collect()).collect()
}

/// Every line of the open form, over its controls and under them.
fn said(t: &TestRoom, player: PlayerId) -> Vec<&str> {
    let form = form(t, player);
    form.body.iter().chain(&form.foot).map(|line| line.text.as_str()).collect()
}

/// A room with Alice (the host) in a game, her menu open.
fn hosting() -> (TestRoom, crate::settings_tests::Seen, PlayerId) {
    let (mut t, seen) = game();
    let alice = t.join("Alice");
    t.run_until_phase("Play", 20).expect("the game");
    t.command(alice, "menu");
    t.run_ticks(1);
    (t, seen, alice)
}

/// What the notices to one player alone say in full.
fn noticed(t: &TestRoom, player: PlayerId) -> Vec<String> {
    let notices = t.notices().into_iter().filter(|(_, to, _)| *to == Audience::Player(player));
    notices.map(|(_, _, notice)| notice.without_pack.as_str().to_string()).collect()
}

#[test]
fn the_room_page_shows_the_basic_settings_as_inputs() {
    let (t, _, alice) = hosting();
    let page = form(&t, alice);
    assert_eq!((page.id.as_str(), page.title.as_str()), ("room", "Test — room"));
    assert_eq!(page.body, Vec::<&str>::new());
    assert_eq!(input_keys(&t, alice), ["lives", "shrink", "practice"], "the basic ones, no mode");
    assert_eq!(
        page.inputs[0].kind,
        FormInputKind::Number { min: 1.0, max: 10.0, step: Some(1.0), value: 3.0 },
        "a whole number moves by its step"
    );
    let FormInputKind::Choice { options, selected } = &page.inputs[1].kind else { panic!("a choice") };
    assert_eq!(selected, "erosion");
    assert_eq!(options.iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), ["Erosion", "Zone", "Off"]);
    assert_eq!(
        rows(&t, alice),
        [vec!["Modes…", "All settings…"], vec!["How to play"]],
        "nobody to place, no other game"
    );
    assert_eq!((page.main.as_ref(), page.foot.len()), (None, 0), "a game is on");
    assert_eq!(page.exit, None, "the host's Close");
}

/// A dialog's press carries every input: what differs is changed at once,
/// whatever the button, an advanced setting's page left by Back included, and
/// every open menu shows it.
#[test]
fn a_press_takes_the_inputs_with_it() {
    let (mut t, seen) = game();
    let (alice, bob) = (t.join("Alice"), t.join("Bob"));
    t.run_until_phase("Play", 20).expect("the game");
    for player in [alice, bob] {
        t.command(player, "menu");
    }
    t.run_ticks(1);
    press(&mut t, alice, "advanced", &[("lives", number(5.0)), ("practice", FormValue::Toggle(true))]);
    assert_eq!(form(&t, alice).id, "advanced", "and the button did its own");
    assert!(has_line(&t, bob, "Lives: 3 → 5, from the next game"), "{:?}", form(&t, bob).body);
    assert!(has_line(&t, bob, "Practice: on"));
    assert_eq!(seen.borrow().last().unwrap().lives, 3, "waiting for the next game");
    press(&mut t, alice, "setting.warning", &[]);
    press(&mut t, alice, "back", &[("warning", number(3.5))]);
    assert_eq!(form(&t, alice).id, "advanced");
    assert_eq!(form(&t, alice).buttons[0].label, "Warning: 2 seconds → 3.5 seconds");
    press(&mut t, alice, "back", &[]);
    assert_eq!(value(&t, alice, "lives"), Some(number(5.0)));
    assert_eq!(rows(&t, alice), [vec!["Modes…", "All settings · changed: 3"], vec!["How to play", "Reset changes"]]);
}

/// Closing, Escape included, takes the values too; a value the setting does
/// not take changes nothing and keeps nobody in the menu.
#[test]
fn closing_takes_the_values_and_always_closes() {
    let (mut t, seen) = game();
    let (alice, bob) = (t.join("Alice"), t.join("Bob"));
    t.run_ticks(1);
    for player in [alice, bob] {
        t.command(player, "menu");
    }
    t.run_ticks(1);
    close(&mut t, alice, &[("lives", number(5.0)), ("shrink", option("zone"))]);
    assert!(!t.host.forms.contains_key(&alice) && !t.game.room_menu_open(alice));
    assert!(has_line(&t, bob, "Lives: 5") && has_line(&t, bob, "Shrink: Zone"), "the other open page shows it");

    t.command(alice, "menu");
    t.run_ticks(1);
    let kept = t.game.start_settings();
    let values = vec![("lives".to_string(), number(99.0))];
    t.host.forms.remove(&alice);
    t.send(RoomEvent::Form(FormAnswer { player: alice, form: "room".into(), action: FormAction::Closed, values }));
    t.run_ticks(1);
    assert!(!t.game.room_menu_open(alice), "closed all the same");
    assert_eq!(t.game.start_settings(), kept);
    t.run_until_phase("Play", 20).expect("the game");
    let last = seen.borrow().last().cloned().unwrap();
    assert_eq!((last.lives, last.shrink), (5, Shrink::Zone));
}

/// Each click is a change staged by its own `applies`, and its input says
/// from when while it waits; the body stays as it was.
#[test]
fn a_change_counts_at_once_and_its_input_says_from_when() {
    let (mut t, seen, alice) = hosting();
    let waiting = |words: &str, line: Option<&str>| Some((words.to_string(), line.map(str::to_string)));
    assert_eq!(note(&t, alice, "lives"), waiting("from next game", None), "there, and not shown");
    assert_eq!(note(&t, alice, "shrink"), waiting("from next round", None));
    assert_eq!(note(&t, alice, "practice"), None, "at once: nothing to say");

    let sounds = |t: &TestRoom| t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Sound(..))).count();
    click(&mut t, alice, "lives", number(5.0));
    click(&mut t, alice, "shrink", option("zone"));
    click(&mut t, alice, "practice", FormValue::Toggle(true));
    assert_eq!(form(&t, alice).body, Vec::<&str>::new(), "no notice, no line of what waits");
    assert_eq!(sounds(&t), 0, "the control itself shows it");
    assert_eq!(value(&t, alice, "lives"), Some(number(5.0)), "the input holds the staged value");
    assert_eq!(note(&t, alice, "lives"), waiting("from next game", Some("Lives: 3 → 5")));
    assert_eq!(note(&t, alice, "shrink"), waiting("from next round", Some("Shrink: Erosion → Zone")));
    assert_eq!(note(&t, alice, "practice"), None);
    let waits: Vec<String> = form(&t, alice).waiting_lines().into_iter().map(|line| line.text).collect();
    assert_eq!(
        waits,
        ["", "From the next round:", "Shrink: Erosion → Zone", "", "From the next game:", "Lives: 3 → 5"],
        "for a renderer with no place beside the input"
    );

    // The round starts: shrink applies, lives waits, and the open page shows it.
    t.command(alice, "round");
    t.run_ticks(1);
    let last = seen.borrow().last().cloned().unwrap();
    assert_eq!((last.shrink, last.lives), (Shrink::Zone, 3));
    assert_eq!(note(&t, alice, "shrink"), waiting("from next round", None));
    assert!(note(&t, alice, "lives").unwrap().1.is_some());
    // In the lobby nothing waits that is worth saying.
    t.command(alice, "again");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert!(form(&t, alice).inputs.iter().all(|input| input.note.is_none()), "drawn again without notes");
    t.run_until_phase("Play", 20).expect("the next game");
    assert_eq!(seen.borrow().last().unwrap().lives, 5);
    assert_eq!(note(&t, alice, "lives"), waiting("from next game", None), "redrawn at the start");
}

/// In the lobby the chosen value stands alone, for a guest's lines and on the
/// Advanced list, open as the game ends too; during a game "now → next".
#[test]
fn in_the_lobby_nothing_is_shown_as_waiting() {
    let (mut t, _) = game();
    let (alice, bob) = (t.join("Alice"), t.join("Bob"));
    t.run_until_phase("Play", 20).expect("the game");
    for player in [alice, bob] {
        t.command(player, "menu");
    }
    t.run_ticks(1);
    press(&mut t, alice, "advanced", &[("lives", number(5.0))]);
    t.command(alice, "set warning 3.5");
    t.run_ticks(1);
    assert_eq!(form(&t, alice).buttons[0].label, "Warning: 2 seconds → 3.5 seconds");
    assert!(has_line(&t, bob, "Lives: 3 → 5, from the next game"));
    t.command(alice, "again");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Countdown");
    assert_eq!(form(&t, alice).buttons[0].label, "Warning: 3.5 seconds");
    assert!(has_line(&t, bob, "Lives: 5"));
}

/// Somebody who does not host sees values and no inputs, and a forged answer
/// changes nothing.
#[test]
fn a_player_who_does_not_host_cannot_change_anything() {
    let (mut t, _) = game();
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    t.run_until_phase("Play", 20).expect("the game");
    t.command(bob, "menu");
    t.run_ticks(1);
    let page = form(&t, bob);
    assert!(page.inputs.is_empty());
    assert_eq!(
        page.body,
        ["Only the host can change settings.", "Mode: Classic", "Lives: 3", "Shrink: Erosion", "Practice: off"]
    );
    assert_eq!((page.corner.as_ref(), page.main.as_ref()), (None, None), "nothing of his to take back or start");
    assert_eq!(buttons(&t, bob), ["advanced", "help"]);

    // Forged: values for inputs he has not, by a button, a click and a close.
    let lives = vec![("lives".to_string(), number(9.0))];
    let undo = FormAction::Button("undo".into());
    let hers = t.game.start_settings();
    let from = t.host.calls.len();
    for action in [undo, FormAction::Edit, FormAction::Closed] {
        t.send(RoomEvent::Form(FormAnswer { player: bob, form: "room".into(), action, values: lives.clone() }));
    }
    t.run_ticks(1);
    assert_eq!(t.game.start_settings(), hers);
    t.command(bob, "menu");
    t.run_ticks(1);
    assert!(has_line(&t, bob, "Lives: 3"));
    assert_eq!(told(&t, bob, from), Vec::<String>::new(), "nothing was even tried");
    // And a value on a setting's page.
    press(&mut t, bob, "advanced", &[]);
    press(&mut t, bob, "setting.warning", &[]);
    assert_eq!(buttons(&t, bob), ["back"]);
    let back = FormAction::Button("back".into());
    let warning = vec![("warning".to_string(), FormValue::Number(9.0))];
    t.send(RoomEvent::Form(FormAnswer { player: bob, form: "setting.warning".into(), action: back, values: warning }));
    t.run_ticks(1);
    assert!(form(&t, bob).buttons.iter().any(|b| b.label == "Warning: 2 seconds"));

    // When Alice leaves, Bob hosts: his page is drawn again as the host's.
    assert!(has_line(&t, bob, "Only the host can change settings."));
    t.leave(alice);
    t.run_ticks(1);
    assert_eq!(form(&t, bob).body, Vec::<&str>::new());
    press(&mut t, bob, "back", &[]);
    assert_eq!(form(&t, bob).inputs.len(), 3);
}

/// A named owner who leaves takes the pages' inputs with them: nobody else
/// hosts until they are back.
#[test]
fn nobody_changes_anything_while_a_named_owner_is_away() {
    let (mut t, _) = game();
    let bob = t.join("Bob");
    let alice = t.join("Alice");
    t.game.set_owner(Some(alice));
    t.run_until_phase("Play", 20).expect("the game");
    t.command(alice, "set lives 5");
    t.run_ticks(1);
    let hers = t.game.start_settings();
    t.leave(alice);
    t.command(bob, "menu");
    t.run_ticks(1);
    assert!(form(&t, bob).inputs.is_empty());
    let from = t.host.calls.len();
    for line in ["set lives 9", "preset chaos"] {
        t.command(bob, line);
    }
    t.run_ticks(1);
    assert_eq!(told(&t, bob, from), ["Only the host can change settings."; 2]);
    assert_eq!(t.game.start_settings(), hers);

    // Back, she may, and an open page is drawn again.
    let alice = t.join("Alice");
    t.game.set_owner(Some(alice));
    let from = t.host.calls.len();
    t.run_ticks(1);
    let drawn = |call: &Call| matches!(call, Call::Form(player, _) if *player == bob);
    assert!(t.host.calls[from..].iter().any(|(_, call)| drawn(call)));
    t.command(alice, "set lives 7");
    t.run_ticks(1);
    assert_ne!(t.game.start_settings(), hers);
}

/// What the Modes button says of the mode played, on hover.
fn mode(t: &TestRoom, player: PlayerId) -> String {
    let page = form(t, player);
    let button = page.buttons.iter().find(|button| button.id == "modes").expect("the Modes button");
    button.tooltip.clone().expect("the mode")
}

fn pick_mode(t: &mut TestRoom, player: PlayerId, id: &str) {
    press(t, player, "modes", &[]);
    press(t, player, &format!("mode.{id}"), &[]);
}

/// A mode is played as it is picked: its values show, staged as any change's
/// are, and what was changed by hand is gone. The Room page has no row for it
/// (the owner: the button is enough), and an answer that names one does nothing.
#[test]
fn a_mode_picked_drops_what_was_changed_by_hand() {
    let (mut t, _, alice) = hosting();
    t.command(alice, "set practice on");
    t.run_ticks(1);
    assert_eq!(mode(&t, alice), "Classic — the game's usual settings");
    pick_mode(&mut t, alice, "chaos");
    assert_eq!(mode(&t, alice), "Chaos — Lives: 1, Shrink: Zone");
    assert_eq!(value(&t, alice, "lives"), Some(number(1.0)), "chaos's, staged");
    assert_eq!(note(&t, alice, "lives").unwrap().1.as_deref(), Some("Lives: 3 → 1"));
    assert_eq!(value(&t, alice, "practice"), Some(FormValue::Toggle(false)), "what was changed by hand is gone");
    assert_eq!(rows(&t, alice), [vec!["Modes…", "All settings…"], vec!["How to play"]], "nothing is by hand");
    assert_eq!(form(&t, alice).body, Vec::<&str>::new());
    let kept = t.game.start_settings();
    click(&mut t, alice, "Mode", option("classic"));
    assert_eq!(t.game.start_settings(), kept);
}

/// An advanced setting has its own page: a click there changes it and stays,
/// and Back goes to the list, which shows the value waiting.
#[test]
fn an_advanced_setting_is_changed_on_its_page() {
    let (mut t, _, alice) = hosting();
    press(&mut t, alice, "advanced", &[]);
    assert_eq!(form(&t, alice).title, "Test — all settings");
    assert_eq!(form(&t, alice).buttons[0].label, "Warning: 2 seconds");
    assert_eq!(form(&t, alice).columns, 1);
    press(&mut t, alice, "setting.warning", &[]);
    let page = form(&t, alice);
    assert_eq!(page.title, "Warning");
    let facts = ["How long red stands.", "", "Default 2 seconds · from the next round · fixed in public games"];
    assert_eq!(page.body, facts, "the value is the input's, not a line");
    assert_eq!(page.inputs[0].label, "Warning, s");
    assert_eq!(page.inputs[0].kind, FormInputKind::Number { min: 0.05, max: 30.0, step: Some(0.05), value: 2.0 });
    assert_eq!(buttons(&t, alice), ["back"], "nothing keeps a value: it is kept");
    click_on(&mut t, alice, "setting.warning", "warning", number(3.5));
    assert_eq!(form(&t, alice).id, "setting.warning");
    assert_eq!(value(&t, alice, "warning"), Some(number(3.5)));
    assert_eq!(form(&t, alice).body, facts, "the note says what waits, not the body");
    let line = "Warning: 2 seconds → 3.5 seconds";
    assert_eq!(note(&t, alice, "warning"), Some(("from next round".into(), Some(line.into()))));
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "advanced");
    assert_eq!(form(&t, alice).buttons[0].label, line);
}

/// An input carries its setting's doc and its options', the text the Help page shows,
/// so a renderer with room beside the label can show it on hover.
#[test]
fn an_input_carries_its_settings_doc() {
    let (mut t, _, alice) = hosting();
    let docs: Vec<Option<String>> = form(&t, alice).inputs.iter().map(|input| input.doc.clone()).collect();
    let expected = [
        "Lives each player starts with.",
        "How the floor shrinks.\nErosion: The edge goes first.\nZone: A circle closes in.",
        "Nobody loses.",
    ]
    .map(|doc| Some(doc.to_string()));
    assert_eq!(docs, expected);
    press(&mut t, alice, "help", &[]);
    for doc in docs.into_iter().flatten() {
        assert!(doc.lines().all(|line| has_line(&t, alice, line)), "the Help page says {doc:?} too");
    }
    press(&mut t, alice, "back", &[]);
    press(&mut t, alice, "advanced", &[]);
    press(&mut t, alice, "setting.warning", &[]);
    assert_eq!(form(&t, alice).inputs[0].doc.as_deref(), Some("How long red stands."));
}

/// What an answer may change: a setting of the page it came from, to a value
/// the setting takes; another is refused with the reason, or not heard.
#[test]
fn an_answer_changes_only_its_own_pages_settings_to_values_they_take() {
    let (mut t, _, alice) = hosting();
    click(&mut t, alice, "lives", number(6.0));
    let kept = t.game.start_settings();
    click(&mut t, alice, "lives", number(99.0));
    let refusal = &form(&t, alice).foot[0];
    assert_eq!((refusal.text.as_str(), refusal.tone), ("Lives takes 1 to 10.", Tone::Failure));
    assert_eq!(value(&t, alice, "lives"), Some(number(6.0)));
    // An advanced setting from the Room page, a key there is not, a value of
    // another kind.
    click(&mut t, alice, "warning", number(9.0));
    click(&mut t, alice, "ghost", number(9.0));
    click(&mut t, alice, "lives", option("zone"));
    press(&mut t, alice, "advanced", &[]);
    press(&mut t, alice, "setting.warning", &[]);
    click_on(&mut t, alice, "setting.warning", "warning", number(40.0));
    click_on(&mut t, alice, "setting.warning", "lives", number(2.0));
    assert_eq!(value(&t, alice, "warning"), Some(number(2.0)));
    assert_eq!(t.game.start_settings(), kept);
}

/// The menu is outside the phases: a phase change leaves it open, and it
/// still answers.
#[test]
fn the_menu_survives_a_phase_change() {
    let (mut t, _) = game();
    let alice = t.join("Alice");
    t.run_ticks(1);
    t.command(alice, "menu");
    t.run_ticks(1);
    assert_ne!(t.phase(), "Play");
    t.run_until_phase("Play", 20).expect("the game");
    assert!(!t.host.calls.iter().any(|(_, call)| matches!(call, Call::CloseForm(_))));
    assert!(t.game.room_menu_open(alice));
    press(&mut t, alice, "advanced", &[]);
    assert_eq!(form(&t, alice).id, "advanced");
    t.command(alice, "again");
    t.run_ticks(1);
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "room");
}

/// A change made another way is drawn on an open page at once.
#[test]
fn an_open_page_is_drawn_again_when_values_change_under_it() {
    let (mut t, _, alice) = hosting();
    t.command(alice, "set practice on");
    t.run_ticks(1);
    assert_eq!(value(&t, alice, "practice"), Some(FormValue::Toggle(true)), "Now: applied and drawn");
    // The pause screen's button opens the same page.
    let (mut t, _) = game();
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_ticks(1);
    t.send(RoomEvent::OpenRoomMenu(boris));
    t.run_ticks(1);
    assert_eq!(form(&t, boris).title, "Тест — комната");
    click(&mut t, boris, "lives", number(4.0));
    let undo = form(&t, boris).corner.as_ref().unwrap();
    assert_eq!((undo.label.as_str(), undo.tooltip.as_deref()), ("Отменить", Some("Жизни: 4 → 3")));
}

/// An answer to a page drawn before the open one is dropped.
#[test]
fn an_answer_to_another_page_is_dropped() {
    let (mut t, _, alice) = hosting();
    press(&mut t, alice, "advanced", &[]);
    let lives = vec![("lives".to_string(), FormValue::Number(9.0))];
    t.send(RoomEvent::Form(FormAnswer { player: alice, form: "room".into(), action: FormAction::Edit, values: lives }));
    t.run_ticks(1);
    assert_eq!(form(&t, alice).id, "advanced");
    // A second Back pressed on the list before the setting's page came: its
    // Back would go to the list, but it is the list's own.
    press(&mut t, alice, "setting.warning", &[]);
    let back = FormAction::Button("back".into());
    t.send(RoomEvent::Form(FormAnswer { player: alice, form: "advanced".into(), action: back, values: vec![] }));
    t.run_ticks(1);
    assert_eq!(form(&t, alice).id, "setting.warning");
    press(&mut t, alice, "back", &[]);
    press(&mut t, alice, "back", &[]);
    assert_eq!(value(&t, alice, "lives"), Some(FormValue::Number(3.0)));
}

/// The All settings page lists a conditional setting only while its choice
/// shows the option: switching the mode switches the list at once,
/// and a click on a setting the page does not list goes nowhere.
#[test]
fn the_advanced_page_lists_what_the_modes_shown_read() {
    let (mut t, _, alice) = hosting();
    press(&mut t, alice, "advanced", &[]);
    assert_eq!(buttons(&t, alice), ["setting.warning", "back"]);
    // Forged: the button of a setting the page does not list.
    let forged = FormAction::Button("setting.zone_speed".into());
    t.send(RoomEvent::Form(FormAnswer { player: alice, form: "advanced".into(), action: forged, values: vec![] }));
    t.run_ticks(1);
    assert_eq!(form(&t, alice).id, "advanced", "dropped");

    press(&mut t, alice, "back", &[]);
    click(&mut t, alice, "shrink", option("zone"));
    press(&mut t, alice, "advanced", &[]);
    assert_eq!(buttons(&t, alice), ["setting.warning", "setting.zone_speed", "back"], "before the pick applies");
    assert_eq!(form(&t, alice).buttons[1].label, "Zone speed: 0.3/s");
    press(&mut t, alice, "setting.zone_speed", &[]);
    assert_eq!(form(&t, alice).id, "setting.zone_speed");

    // The mode changed under the open page: back to the list, without it.
    t.command(alice, "set shrink erosion");
    t.run_ticks(1);
    assert_eq!(form(&t, alice).id, "advanced");
    assert_eq!(buttons(&t, alice), ["setting.warning", "back"]);
}

settings! {
    /// A game whose one advanced setting has a condition.
    struct Only {
        shrink: Shrink = Shrink::Erosion, applies NextRound, basic;
        zone_speed: f64 = 0.3, range 0.0..=20.0, when shrink = Shrink::Zone, applies NextRound, advanced;
    }
}

/// With no advanced setting listed, the Room page has no All settings button;
/// with one preset, no Mode.
#[test]
fn no_advanced_button_with_nothing_listed() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.id("only");
        g.strings(&[(
            "en",
            r#"{
              "kermis.game.only.title": "Only",
              "kermis.game.only.setting.shrink": "Shrink",
              "kermis.game.only.setting.shrink.doc": "How the floor shrinks.",
              "kermis.game.only.choice.shrink.erosion": "Erosion",
              "kermis.game.only.choice.shrink.zone": "Zone",
              "kermis.game.only.choice.shrink.off": "Off",
              "kermis.game.only.setting.zone_speed": "Zone speed",
              "kermis.game.only.setting.zone_speed.doc": "How fast the zone closes.",
              "kermis.game.only.preset.classic": "Classic"
            }"#,
        )]);
        g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(2) });
        g.settings::<Only>();
        g.on_start(|_room| Next::Stay);
    });
    let alice = t.join("Alice");
    t.run_ticks(1);
    t.command(alice, "menu");
    t.run_ticks(1);
    assert_eq!(rows(&t, alice), [["How to play"]]);
    assert_eq!(input_keys(&t, alice), ["shrink"]);
    click(&mut t, alice, "shrink", option("zone"));
    assert_eq!(rows(&t, alice), [vec!["All settings · changed: 1"], vec!["How to play", "Reset changes"]]);
    press(&mut t, alice, "help", &[]);
    assert_eq!(form(&t, alice).body[0], "Shrink", "no word of modes there either");
}

settings! {
    /// A game whose mode of play is an advanced choice, with a basic setting
    /// that belongs to one of its options.
    struct Mixed {
        shrink: Shrink = Shrink::Erosion, applies NextRound, advanced;
        zone_speed: f64 = 0.3, range 0.0..=20.0, when shrink = Shrink::Zone, applies NextRound, basic;
        practice: bool = false, applies Now, advanced;
        warning: f64 = 2.0, range 0.05..=30.0, applies NextRound, advanced;
    }
}

/// On All settings what a click sets is an input at the top, for who may set
/// it, and a number a button; a basic setting that a choice there hides or shows
/// follows it on the Room page.
#[test]
fn all_settings_has_its_choices_as_inputs() {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.id("mixed");
        g.strings(&[(
            "en",
            r#"{
              "kermis.game.mixed.title": "Mixed",
              "kermis.game.mixed.setting.shrink": "Shrink",
              "kermis.game.mixed.setting.shrink.doc": "How the floor shrinks.",
              "kermis.game.mixed.choice.shrink.erosion": "Erosion",
              "kermis.game.mixed.choice.shrink.zone": "Zone",
              "kermis.game.mixed.choice.shrink.off": "Off",
              "kermis.game.mixed.setting.zone_speed": "Zone speed",
              "kermis.game.mixed.setting.zone_speed.doc": "How fast the zone closes.",
              "kermis.game.mixed.setting.practice": "Practice",
              "kermis.game.mixed.setting.practice.doc": "Nobody loses.",
              "kermis.game.mixed.setting.warning": "Warning",
              "kermis.game.mixed.setting.warning.doc": "How long red stands.",
              "kermis.game.mixed.preset.classic": "Classic"
            }"#,
        )]);
        g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(2) });
        g.settings::<Mixed>();
        g.on_start(|_room| Next::Stay);
    });
    let (alice, bob) = (t.join("Alice"), t.join("Bob"));
    for player in [alice, bob] {
        types(&mut t, player, "menu");
        assert_eq!(input_keys(&t, player), Vec::<&str>::new());
        press(&mut t, player, "advanced", &[]);
    }
    assert_eq!(input_keys(&t, alice), ["shrink", "practice"]);
    assert_eq!(labels(&t, alice), ["Warning: 2"]);
    assert_eq!(labels(&t, bob), ["Shrink: Erosion", "Practice: off", "Warning: 2"], "a guest reads them");
    assert!(input_keys(&t, bob).is_empty());

    click_on(&mut t, alice, "advanced", "shrink", option("zone"));
    click_on(&mut t, bob, "advanced", "shrink", option("off"));
    // A number has its own page, and is taken from no other.
    click_on(&mut t, alice, "advanced", "warning", number(9.0));
    assert_eq!((form(&t, alice).id.as_str(), value(&t, alice, "shrink")), ("advanced", Some(option("zone"))));
    assert_eq!(labels(&t, alice), ["Warning: 2"]);
    press(&mut t, alice, "back", &[]);
    assert_eq!(input_keys(&t, alice), ["zone_speed"]);
    assert_eq!(rows(&t, alice), [vec!["All settings · changed: 1"], vec!["How to play", "Reset changes"]]);
    press(&mut t, alice, "help", &[]);
    for label in ["Zone speed", "Shrink", "Practice"] {
        assert!(has_line(&t, alice, label), "Help explains {label}");
    }
    assert!(!has_line(&t, alice, "Warning"), "its own page does");
}

/// A refusal is said once, by ear too; the same one again is a repeat, for
/// another shade.
#[test]
fn a_refusal_is_said_once() {
    let (mut t, _, alice) = hosting();
    let sounds = |t: &TestRoom| t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Sound(..))).count();
    click(&mut t, alice, "lives", number(99.0));
    assert_eq!(form(&t, alice).foot[0], "Lives takes 1 to 10.");
    assert_eq!(sounds(&t), 1, "and by ear");
    assert_eq!(form(&t, alice).foot[0].repeat, 0);
    click(&mut t, alice, "lives", number(99.0));
    assert_eq!(form(&t, alice).foot[0].repeat, 1, "the same answer again");
    assert_eq!(sounds(&t), 2);
    press(&mut t, alice, "advanced", &[]);
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).foot, Vec::<&str>::new(), "said once, gone on the next page");
    click(&mut t, alice, "lives", number(99.0));
    assert_eq!(form(&t, alice).foot[0].repeat, 0, "starts over");
}

/// A button that stands for a setting says what it does: its doc.
#[test]
fn buttons_carry_tooltips() {
    let (mut t, _, alice) = hosting();
    let told: Vec<_> = form(&t, alice).buttons.iter().filter(|b| b.tooltip.is_some()).map(|b| b.id.clone()).collect();
    assert_eq!(told, ["modes"], "Room's explain themselves, but for the mode played");
    press(&mut t, alice, "advanced", &[]);
    assert_eq!(form(&t, alice).buttons[0].tooltip.as_deref(), Some("How long red stands."));
    assert_eq!(form(&t, alice).exit.as_ref().unwrap().tooltip, None);
}

/// Help: what each mode is, then each Basic setting's label and doc, then a line per option that
/// has a doc (Off has none) or the range; labels and docs plain, the rest
/// muted; for a player who does not host as well.
#[test]
fn the_help_page_explains_each_basic_setting() {
    let (mut t, _, alice) = hosting();
    press(&mut t, alice, "help", &[("lives", FormValue::Number(5.0))]);
    let page = form(&t, alice);
    assert_eq!((page.id.as_str(), page.title.as_str()), ("help", "Test — how to play"));
    assert_eq!(
        page.body,
        [
            "Mode",
            "Classic — the game's usual settings",
            "Chaos — Lives: 1, Shrink: Zone",
            "",
            "Lives",
            "Lives each player starts with.",
            "From 1 to 10.",
            "",
            "Shrink",
            "How the floor shrinks.",
            "Erosion: The edge goes first.",
            "Zone: A circle closes in.",
            "",
            "Practice",
            "Nobody loses.",
        ]
    );
    use Tone::{Muted, Plain};
    let tones: Vec<Tone> = page.body.iter().map(|line| line.tone).collect();
    assert_eq!(tones[..4], [Plain, Muted, Muted, Plain]);
    assert_eq!(tones[4..], [Plain, Plain, Muted, Plain, Plain, Plain, Muted, Muted, Plain, Plain, Plain]);
    assert_eq!(buttons(&t, alice), ["back"], "no inputs");
    assert!(page.inputs.is_empty());

    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "room");
    assert_eq!(value(&t, alice, "lives"), Some(FormValue::Number(5.0)), "taken as Help was pressed");

    let bob = t.join("Bob");
    t.command(bob, "menu");
    t.run_ticks(1);
    press(&mut t, bob, "help", &[]);
    assert_eq!(form(&t, bob).id, "help");
    assert_eq!(form(&t, bob).body.len(), 15);
}

/// A game's own rules are the page, for the settings as they are: in the lobby
/// those the next game will have, in a game those it is played with. What the
/// settings do is apart, for a renderer with no tooltips.
#[test]
fn how_to_play_says_the_rules_as_things_stand() {
    struct Play;
    impl crate::Phase for Play {
        type Timer = crate::NoTimer;
        fn handle(&mut self, _: &mut crate::Room, _: crate::Event<crate::NoTimer>) -> Next {
            Next::Stay
        }
    }
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", r#"{ "kermis.game.test.title": "Test", "kermis.game.test.preset.classic": "Classic" }"#)]);
        g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(10_000) });
        g.start_command(crate::Perm::Owner);
        g.teams(crate::TeamSupport::Both(2..=4));
        g.how_to_play(|_: &crate::staging::NoSettings, mode| vec![Text::plain(format!("Last one wins, {mode:?}."))]);
        g.on_start(|_| Next::to(Play));
    });
    let [alice, bob] = ["Alice", "Bob"].map(|name| t.join(name));
    t.run_ticks(1);
    t.command(bob, "menu");
    t.run_ticks(1);
    press(&mut t, bob, "help", &[]);
    assert_eq!(form(&t, bob).title, "Test — how to play");
    assert_eq!(form(&t, bob).body, ["Last one wins, Ffa."], "a guest's too");
    assert!(form(&t, bob).untipped.iter().any(|line| line.text == "Teams"), "{:?}", form(&t, bob).untipped);
    t.command(alice, "set teams 2");
    t.run_ticks(1);
    assert_eq!(form(&t, bob).body, ["Last one wins, Teams(2)."], "what the next game will be");
    t.command(alice, "start");
    t.run_until_phase("Play", 20).expect("the game");
    t.command(alice, "set teams 3");
    t.run_ticks(1);
    assert_eq!(form(&t, bob).body, ["Last one wins, Teams(2)."], "the game being played");
}

/// Who may not change a setting has what it does beside its line, as the host
/// has beside the input; what is no setting has nothing to say.
#[test]
fn a_guests_lines_carry_the_docs() {
    let (mut t, _, alice) = hosting();
    let bob = t.join("Bob");
    t.command(bob, "menu");
    t.run_ticks(1);
    let lines: Vec<_> = form(&t, bob).body.iter().map(|line| (line.text.as_str(), line.doc.as_deref())).collect();
    assert_eq!(lines[0], ("Only the host can change settings.", None));
    assert!(lines[1].0.starts_with("Mode: ") && lines[1].1.unwrap().contains("Chaos — Lives: 1"), "{lines:?}");
    let docs: Vec<_> = lines[2..].iter().map(|(_, doc)| doc.map(str::to_string)).collect();
    let inputs: Vec<_> = form(&t, alice).inputs.iter().map(|input| input.doc.clone()).collect();
    assert_eq!(docs, inputs);
}

/// The page is in the player's language, and an option's doc missing
/// there shows in English like any line.
#[test]
fn the_help_page_follows_the_language() {
    let (mut t, _) = game();
    let boris = t.join_in("Boris", Lang::Ru);
    t.run_until_phase("Play", 20).expect("the game");
    t.command(boris, "menu");
    t.run_ticks(1);
    press(&mut t, boris, "help", &[]);
    assert_eq!(form(&t, boris).title, "Тест — как играть");
    assert!(has_line(&t, boris, "По краям: Сначала уходит край."));
    assert!(has_line(&t, boris, "Зона: A circle closes in."), "English for the line Russian lacks");
}

// --- Players ----------------------------------------------------------------------

/// A team game with no settings of its own: a long countdown, so the owner
/// starts it with `/start`; `/again` goes back to the lobby.
fn team_game(support: crate::TeamSupport) -> TestRoom {
    struct Play;
    impl crate::Phase for Play {
        type Timer = crate::NoTimer;
        fn handle(&mut self, _: &mut crate::Room, event: crate::Event<crate::NoTimer>) -> Next {
            match event {
                crate::Event::Command(command) if command.name == "again" => Next::restart(),
                _ => Next::Stay,
            }
        }
    }
    TestRoom::new(move |g: &mut GameSetup| {
        g.id("test");
        g.strings(&[("en", r#"{ "kermis.game.test.title": "Test", "kermis.game.test.preset.classic": "Classic" }"#)]);
        // Room for eight teams of ten.
        g.lobby(Lobby { min_players: 1, max_players: 100, countdown: Ticks(10_000) });
        g.start_command(crate::Perm::Owner);
        g.command("again", "Back to the lobby", crate::Perm::Everyone);
        g.teams(support.clone());
        g.on_start(|_| Next::to(Play));
    })
}

/// Four players in a two-team lobby, Alice hosting: Alice and Carol red,
/// Bob and Dave blue. `who` opens the Players page.
fn players(who: &[usize]) -> (TestRoom, [PlayerId; 4]) {
    let mut t = team_game(crate::TeamSupport::Teams(2..=4));
    let all = [t.join("Alice"), t.join("Bob"), t.join("Carol"), t.join("Dave")];
    t.run_ticks(1);
    for &at in who {
        t.command(all[at], "menu");
        t.run_ticks(1);
        press(&mut t, all[at], "players", &[]);
    }
    (t, all)
}

/// The grid as `(id, label)` row by row.
fn grid(t: &TestRoom, player: PlayerId) -> Vec<Vec<(String, String)>> {
    let page = form(t, player);
    let cells: Vec<(String, String)> = page.buttons.iter().map(|b| (b.id.clone(), b.label.clone())).collect();
    cells.chunks(usize::from(page.columns)).map(<[_]>::to_vec).collect()
}

/// The button ids of one row of the grid.
fn row_ids(t: &TestRoom, player: PlayerId, row: usize) -> Vec<String> {
    grid(t, player).get(row).map(|cells| cells.iter().map(|(id, _)| id.clone()).collect()).unwrap_or_default()
}

/// The team id the host shows a player on.
fn on_team(t: &TestRoom, player: PlayerId) -> Option<String> {
    t.host.teams.get(&player).map(|look| look.id.clone())
}

/// Only a game that declared team support has a Players page.
#[test]
fn the_players_button_is_there_only_with_team_support() {
    let (t, _, alice) = hosting();
    assert!(!buttons(&t, alice).contains(&"players".to_string()), "a game without teams");
    let (t, [alice, ..]) = players(&[]);
    let mut t = t;
    t.command(alice, "menu");
    t.run_ticks(1);
    // Two teams of two in the lobby: the game may start, and the host may
    // start it.
    assert_eq!(buttons(&t, alice), ["players", "help", "start"]);
    assert_eq!(form(&t, alice).buttons[0].label, "Players");
    press(&mut t, alice, "players", &[]);
    let page = form(&t, alice);
    assert_eq!((page.id.as_str(), page.title.as_str(), page.columns), ("players", "Players — Test", 2));
    assert_eq!(page.exit.as_ref().map(|exit| exit.id.as_str()), Some("back"));
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "room");
}

/// The host sees the teams as columns, the names to pick; a pick offers
/// Move here under the other team, and the move shows in the lobby at once
/// and on every open Players page.
#[test]
fn the_host_picks_a_name_and_moves_it() {
    let (mut t, [alice, bob, carol, dave]) = players(&[0, 1]);
    let page = form(&t, alice);
    assert_eq!(page.body, ["Teams. Who picks: Each player.", "Click a name, then Move here under a team."]);
    let rows = grid(&t, alice);
    assert_eq!(rows.len(), 3, "headings and two rows of names: nothing picked, no moves");
    assert_eq!(rows[0], [("team.1".into(), "Red (2)".into()), ("team.2".into(), "Blue (2)".into())]);
    let pick = |p: PlayerId| format!("pick.{}", p.raw());
    assert_eq!(row_ids(&t, alice, 1), [pick(alice), pick(bob)]);
    assert_eq!(row_ids(&t, alice, 2), [pick(carol), pick(dave)]);
    let looks: Vec<(FormButtonKind, Option<Color>)> = page.buttons.iter().map(|b| (b.kind, b.color)).collect();
    assert_eq!(looks[..2], [(FormButtonKind::Label, Some(Color::Red)), (FormButtonKind::Label, Some(Color::Blue))]);
    assert_eq!(looks[2], (FormButtonKind::Pick { picked: false }, None));
    assert!(!buttons(&t, alice).contains(&"team.1".to_string()), "a heading answers nothing");

    press(&mut t, alice, &pick(dave), &[]);
    assert_eq!(form(&t, alice).buttons[5].kind, FormButtonKind::Pick { picked: true });
    assert!(has_line(&t, alice, "Dave is picked: Move here under a team moves them."));
    assert_eq!(row_ids(&t, alice, 3), ["move.1", "stay.2"], "not under his own team");
    assert_eq!(grid(&t, alice)[3][0].1, "Move here");
    // Again: unpicked.
    press(&mut t, alice, &pick(dave), &[]);
    assert_eq!(grid(&t, alice).len(), 3);
    press(&mut t, alice, &pick(dave), &[]);

    let bobs_before = form(&t, bob).clone();
    let from = t.host.calls.len();
    press(&mut t, alice, "move.1", &[]);
    assert_eq!(on_team(&t, dave).as_deref(), Some("team1"), "the lobby shows it at once");
    let page = form(&t, alice);
    assert_eq!((page.body[0].text.as_str(), page.body[0].tone), ("Dave is now on team Red.", Tone::Success));
    assert_eq!(grid(&t, alice)[0][0].1, "Red (3)");
    assert_eq!(grid(&t, alice).len(), 4, "three rows of names, the pick gone with the move");
    assert_eq!(noticed(&t, dave), ["Dave is now on team Red."], "the one moved hears of it");
    assert_eq!(told(&t, dave, from), Vec::<String>::new(), "and once");
    // Bob's open page, drawn again.
    assert_ne!(form(&t, bob), &bobs_before);
    assert_eq!(grid(&t, bob)[0][1].1, "Blue (1)");
}

/// A player who may move only themself gets Here under the team that is
/// not theirs, the names as labels; with the host picking, or the SDK
/// dealing, nothing to press and why.
#[test]
fn a_player_moves_only_themself_and_only_when_the_pick_allows() {
    let (mut t, [alice, bob, ..]) = players(&[1]);
    let page = form(&t, bob);
    assert!(page.buttons[2..6].iter().all(|b| b.kind == FormButtonKind::Label), "names, not buttons");
    assert_eq!(row_ids(&t, bob, 3), ["move.1", "stay.2"]);
    assert_eq!(grid(&t, bob)[3][0].1, "Here");
    assert_eq!(buttons(&t, bob), ["move.1", "back"]);
    press(&mut t, bob, "move.1", &[]);
    assert_eq!(on_team(&t, bob).as_deref(), Some("team1"));
    assert_eq!(row_ids(&t, bob, 4), ["stay.1", "move.2"], "red has three rows of names now");

    t.command(alice, "set team_pick host");
    t.run_ticks(1);
    assert_eq!(buttons(&t, bob), ["back"], "redrawn: nothing to press");
    assert!(has_line(&t, bob, "Only the host moves players between teams."));
    t.command(alice, "set team_pick auto");
    t.run_ticks(1);
    assert!(has_line(&t, bob, "Teams are dealt automatically: nobody picks."), "{:?}", form(&t, bob).body);
    t.command(alice, "menu");
    t.run_ticks(1);
    press(&mut t, alice, "players", &[]);
    assert_eq!(buttons(&t, alice), ["back"], "the host too, when the SDK deals");
}

/// During a game a move waits for the next, and the page says so; the
/// game's teams stay.
#[test]
fn during_a_game_a_move_counts_from_the_next() {
    let (mut t, [alice, bob, ..]) = players(&[]);
    t.command(bob, "menu");
    t.run_ticks(1);
    press(&mut t, bob, "players", &[]);
    let says = |t: &TestRoom| form(t, bob).body.iter().any(|line| line.text == "A move now counts from the next game.");
    assert!(!says(&t), "in the lobby a move shows at once");
    t.command(alice, "start");
    t.run_until_phase("Play", 40).expect("the game");
    assert!(says(&t), "the open page, drawn again as the game starts, says whose teams it shows");
    press(&mut t, bob, "move.1", &[]);
    assert_eq!(form(&t, bob).body[0], "Bob will be on team Red from the next game.");
    assert_eq!(on_team(&t, bob).as_deref(), Some("team2"), "the game's teams stay");
    assert_eq!(grid(&t, bob)[0][0].1, "Red (3)", "the page shows the next game's");
}

/// A forged answer reaches nothing: a move from a player the rule refuses,
/// a pick of somebody they may not move.
#[test]
fn a_forged_move_is_refused() {
    let (mut t, [alice, bob, carol, _]) = players(&[1]);
    t.command(alice, "set team_pick host");
    t.run_ticks(1);
    let button = |id: &str| FormAction::Button(id.into());
    let forged = |action| RoomEvent::Form(FormAnswer { player: bob, form: "players".into(), action, values: vec![] });
    t.send(forged(button(&format!("pick.{}", carol.raw()))));
    t.send(forged(button("move.1")));
    t.run_ticks(1);
    assert_eq!(on_team(&t, bob).as_deref(), Some("team2"));
    assert_eq!(on_team(&t, carol).as_deref(), Some("team1"));
    let refusal = &form(&t, bob).body[0];
    assert_eq!((refusal.text.as_str(), refusal.tone), ("Only the host moves players between teams.", Tone::Failure));
    // Nor a name no page offers to the host: nobody of that id.
    t.command(alice, "menu");
    t.run_ticks(1);
    press(&mut t, alice, "players", &[]);
    let nobody = RoomEvent::Form(FormAnswer {
        player: alice,
        form: "players".into(),
        action: button("pick.999"),
        values: vec![],
    });
    t.send(nobody);
    t.run_ticks(1);
    assert_eq!(grid(&t, alice).len(), 3, "nothing picked, no moves");
}

/// In a free-for-all the page says teams are off and lists who plays and
/// who watches.
#[test]
fn a_free_for_all_lists_who_plays() {
    let mut t = team_game(crate::TeamSupport::Both(2..=4));
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    t.run_ticks(1);
    for player in [alice, bob] {
        t.command(player, "menu");
        t.run_ticks(1);
        press(&mut t, player, "players", &[]);
    }
    let page = form(&t, alice);
    assert_eq!(page.body, ["Teams are off: every player for themselves.", "Playing: Alice, Bob"]);
    assert!(page.buttons.is_empty());
    // Teams on from the Room page: dealt before Bob's open page is drawn
    // again.
    press(&mut t, alice, "back", &[]);
    click(&mut t, alice, "teams", option("3"));
    let headings: Vec<String> = grid(&t, bob)[0].iter().map(|(_, label)| label.clone()).collect();
    assert_eq!(headings, ["Red (1)", "Blue (1)", "Green (0)"]);
}

/// `/team` and a newcomer redraw an open Players page.
#[test]
fn team_and_a_join_redraw_the_page() {
    let (mut t, [_, bob, ..]) = players(&[1]);
    t.command(bob, "team 1");
    t.run_ticks(1);
    assert_eq!(grid(&t, bob)[0][0].1, "Red (3)");
    t.join("Erin");
    t.run_ticks(1);
    assert_eq!(grid(&t, bob)[0][1].1, "Blue (2)", "Erin into the smaller team");
}

// --- Many teams: the overview and the team pages ----------------------------------

/// A lobby of `count` teams: Alice (hosting) and `others` more players,
/// `P00`, `P01`…, dealt round-robin in join order: Alice red, `P00` blue,
/// and so on.
fn teams_of(count: u8, others: usize) -> (TestRoom, Vec<PlayerId>) {
    let mut t = team_game(crate::TeamSupport::Teams(2..=8));
    let mut all = vec![t.join("Alice")];
    all.extend((0..others).map(|n| t.join(&format!("P{n:02}"))));
    t.run_ticks(1);
    t.command(all[0], &format!("set teams {count}"));
    t.run_ticks(1);
    (t, all)
}

/// Open the room menu's Players page.
fn open_players(t: &mut TestRoom, player: PlayerId) {
    t.command(player, "menu");
    t.run_ticks(1);
    press(t, player, "players", &[]);
}

/// The labels of a form's buttons.
fn labels(t: &TestRoom, player: PlayerId) -> Vec<String> {
    form(t, player).buttons.iter().map(|b| b.label.clone()).collect()
}

/// A form's button by id.
fn cell<'a>(t: &'a TestRoom, player: PlayerId, id: &str) -> &'a crate::FormButton {
    form(t, player).buttons.iter().find(|b| b.id == id).unwrap_or_else(|| panic!("no {id}"))
}

fn pick_id(player: PlayerId) -> String {
    format!("pick.{}", player.raw())
}

/// The Players page is the columns for up to four teams whose largest fits
/// a column, else the overview: five teams, or four with a team a name
/// past [`crate::MAX_COLUMN_MEMBERS`].
#[test]
fn the_page_is_columns_or_the_overview() {
    let is_overview = |t: &TestRoom, p: PlayerId| {
        let heading = &form(t, p).buttons[0];
        assert_eq!(heading.id, "team.1");
        heading.kind == FormButtonKind::Press
    };
    let (mut t, all) = teams_of(4, 3);
    open_players(&mut t, all[0]);
    assert!(!is_overview(&t, all[0]), "four teams: columns");
    assert_eq!(form(&t, all[0]).columns, 4);

    let (mut t, all) = teams_of(5, 4);
    open_players(&mut t, all[0]);
    assert!(is_overview(&t, all[0]), "five teams: the overview");
    assert_eq!(form(&t, all[0]).id, "players");

    // Four teams, red as long as a column holds: columns; a name more, the
    // overview, the open page redrawn.
    let most = crate::MAX_COLUMN_MEMBERS;
    let (mut t, all) = teams_of(4, most + 3);
    for &player in &all[1..] {
        if t.host.teams[&player].id != "team1" && t.host.teams.values().filter(|l| l.id == "team1").count() < most {
            t.command(player, "team 1");
            t.run_ticks(1);
        }
    }
    assert_eq!(t.host.teams.values().filter(|l| l.id == "team1").count(), most);
    open_players(&mut t, all[0]);
    assert!(!is_overview(&t, all[0]), "a team of {most}: columns");
    let last = *all.iter().rev().find(|p| t.host.teams[p].id != "team1").unwrap();
    t.command(last, "team 1");
    t.run_ticks(1);
    assert!(is_overview(&t, all[0]), "a team of {}: the overview", most + 1);
}

/// The overview: a card per team, four a row, its heading in its colour
/// with its count (a button, listing every member on hover), its first four
/// members, and "N more" only on a card that has more, on a row only the
/// cards of a row with more have.
#[test]
fn the_overview_shows_a_card_per_team() {
    // Eight teams of Alice and 16 more: two each; then five more into red.
    let (mut t, all) = teams_of(8, 15);
    let alice = all[0];
    open_players(&mut t, alice);
    let page = form(&t, alice);
    assert_eq!((page.columns, page.buttons.len()), (4, 2 * 5 * 4), "two rows of cards: a heading and four rows");
    let headings: Vec<&str> = (0..8).map(|n| page.buttons[(n / 4) * 20 + n % 4].label.as_str()).collect();
    assert_eq!(
        headings,
        ["Red (2)", "Blue (2)", "Green (2)", "Yellow (2)", "Aqua (2)", "Pink (2)", "Orange (2)", "Gray (2)"]
    );
    let colors: Vec<Option<Color>> = (0..8).map(|n| page.buttons[(n / 4) * 20 + n % 4].color).collect();
    assert_eq!(colors, crate::PALETTE.map(Some));
    assert_eq!(page.buttons[0].tooltip.as_deref(), Some("Alice, P07"), "every member on hover");
    assert_eq!(grid(&t, alice)[1][0], (format!("name.{}", alice.raw()), "Alice".to_string()));
    assert_eq!(grid(&t, alice)[3][0].1, "", "an empty row keeps the card in line");
    let ids = buttons(&t, alice);
    assert_eq!(ids[..8], ["team.1", "team.2", "team.3", "team.4", "team.5", "team.6", "team.7", "team.8"]);
    assert_eq!(ids[8..], ["back"], "no name to pick, no move: a team's page has them");
    assert!(has_line(&t, alice, "Click a team to see all its players."));

    for &player in &all[2..7] {
        t.command(player, "team 1");
        t.run_ticks(1);
    }
    let rows = grid(&t, alice);
    assert_eq!(rows.len(), 6 + 5, "a row of 'more' under the first row of cards only");
    assert_eq!(rows[0][0].1, "Red (7)");
    assert_eq!(
        rows[5].iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>(),
        ["3 more…", "", "", ""],
        "only red has more"
    );
    assert_eq!(cell(&t, alice, &rows[5][0].0).kind, FormButtonKind::Note);
}

/// The host opens a team from the overview, picks a name, and moves it with
/// a team to move to; the pick lasts across the overview and the team
/// pages; every open overview and team page is drawn again.
#[test]
fn the_host_moves_a_player_from_a_team_page() {
    let (mut t, all) = teams_of(5, 9);
    let (alice, p00, p01) = (all[0], all[1], all[2]);
    for &player in &all[..3] {
        open_players(&mut t, player);
    }
    // P01 watches green's page.
    press(&mut t, p01, "team.3", &[]);
    press(&mut t, alice, "team.2", &[]);
    let page = form(&t, alice);
    assert_eq!((page.id.as_str(), page.title.as_str(), page.columns), ("players.2", "Blue (2)", 4));
    assert_eq!(page.exit.as_ref().map(|exit| exit.label.as_str()), Some("‹ All teams"));
    assert!(has_line(&t, alice, "Click a name, then the team to move them to."));
    assert_eq!(buttons(&t, alice), [pick_id(p00), pick_id(all[6]), "back".into()], "nothing picked: no moves");

    press(&mut t, alice, &pick_id(p00), &[]);
    assert!(has_line(&t, alice, "P00 is picked: click the team to move them to."));
    assert_eq!(cell(&t, alice, &pick_id(p00)).kind, FormButtonKind::Pick { picked: true });
    let targets: Vec<(String, String, Option<Color>)> = (form(&t, alice).buttons.iter())
        .filter(|b| b.id.starts_with("move."))
        .map(|b| (b.id.clone(), b.label.clone(), b.color))
        .collect();
    assert_eq!(
        targets,
        [
            ("move.1".into(), "→ Red (2)".into(), Some(Color::Red)),
            ("move.3".into(), "→ Green (2)".into(), Some(Color::Green)),
            ("move.4".into(), "→ Yellow (2)".into(), Some(Color::Yellow)),
            ("move.5".into(), "→ Aqua (2)".into(), Some(Color::Aqua)),
        ],
        "every team but his own"
    );
    assert_eq!(grid(&t, alice)[1].iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>()[..1], ["move.1"]);

    // Back to the overview and into green: the pick is kept, and green is
    // now a team to move to, blue not.
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "players");
    assert!(has_line(&t, alice, "P00 is picked: open a team to move them."));
    press(&mut t, alice, "team.3", &[]);
    assert!(buttons(&t, alice).contains(&"move.3".to_string()));
    assert!(!buttons(&t, alice).contains(&"move.2".to_string()));

    let from = t.host.calls.len();
    press(&mut t, alice, "move.3", &[]);
    assert_eq!(on_team(&t, p00).as_deref(), Some("team3"), "moved, in the lobby at once");
    let page = form(&t, alice);
    assert_eq!((page.body[0].text.as_str(), page.body[0].tone), ("P00 is now on team Green.", Tone::Success));
    assert_eq!((page.title.as_str(), page.id.as_str()), ("Green (3)", "players.3"), "on the page it moved from");
    assert!(has_line(&t, alice, "Click a name, then the team to move them to."), "the pick gone with the move");
    assert_eq!(noticed(&t, p00), ["P00 is now on team Green."]);
    assert_eq!(told(&t, p00, from), Vec::<String>::new());
    // The others' open pages, drawn again: P00's overview, P01's green.
    assert_eq!(form(&t, p00).buttons[1].label, "Blue (1)");
    assert_eq!(form(&t, p01).title, "Green (3)");
}

/// A player who moves only themself gets Join on a team's page that is not
/// theirs, in its colour, and nothing on their own.
#[test]
fn a_free_player_joins_from_a_team_page() {
    let (mut t, all) = teams_of(6, 6);
    let p00 = all[1];
    open_players(&mut t, p00);
    assert_eq!(buttons(&t, p00)[..6], ["team.1", "team.2", "team.3", "team.4", "team.5", "team.6"]);
    press(&mut t, p00, "team.2", &[]);
    assert_eq!(buttons(&t, p00), ["back"], "his own team: nothing to press");
    assert!(form(&t, p00).buttons.iter().all(|b| b.kind == FormButtonKind::Label), "names, not picks");
    press(&mut t, p00, "back", &[]);
    press(&mut t, p00, "team.5", &[]);
    assert_eq!(buttons(&t, p00), ["move.5", "back"]);
    let join = cell(&t, p00, "move.5");
    assert_eq!((join.label.as_str(), join.color), ("Join", Some(Color::Aqua)));
    press(&mut t, p00, "move.5", &[]);
    assert_eq!(on_team(&t, p00).as_deref(), Some("team5"));
    assert_eq!(buttons(&t, p00), ["back"], "his own team now");
    assert_eq!(form(&t, p00).title, "Aqua (2)");
}

/// The team page in Russian: the targets and Back in the reader's words.
#[test]
fn a_team_page_reads_in_russian() {
    let mut t = team_game(crate::TeamSupport::Teams(2..=8));
    let alice = t.join("Alice");
    let boris = t.join_in("Boris", Lang::Ru);
    for n in 0..5 {
        t.join(&format!("P{n:02}"));
    }
    t.run_ticks(1);
    t.command(alice, "set teams 8");
    t.run_ticks(1);
    open_players(&mut t, boris);
    assert_eq!(labels(&t, boris)[20..24], ["Голубые (1)", "Розовые (1)", "Оранжевые (1)", "Серые (0)"]);
    press(&mut t, boris, "team.8", &[]);
    assert_eq!(form(&t, boris).title, "Серые (0)");
    assert_eq!(labels(&t, boris)[0], "никого", "an empty team says so");
    assert_eq!(cell(&t, boris, "move.8").label, "Сюда");
    assert_eq!(form(&t, boris).exit.as_ref().map(|exit| exit.label.as_str()), Some("‹ Все команды"));
    // Only the host picks now: the page, drawn again, says why there is
    // nothing to press.
    t.command(alice, "set team_pick host");
    t.run_ticks(1);
    assert_eq!(buttons(&t, boris), ["back"]);
    assert!(has_line(&t, boris, "Переводить игроков между командами может только ведущий."));
}

/// A forged answer reaches nothing: a move from a player the rule refuses,
/// a pick of a name the page does not show, a team that is not there, a
/// move from the overview; a team page whose team went away goes back to
/// the overview.
#[test]
fn a_forged_answer_on_the_team_pages_reaches_nothing() {
    let (mut t, all) = teams_of(5, 9);
    let (alice, p00, p01) = (all[0], all[1], all[2]);
    t.command(alice, "set team_pick host");
    t.run_ticks(1);
    open_players(&mut t, p00);
    press(&mut t, p00, "team.1", &[]);
    let forge = |t: &mut TestRoom, player: PlayerId, form: &str, id: &str| {
        let action = FormAction::Button(id.into());
        t.send(RoomEvent::Form(FormAnswer { player, form: form.into(), action, values: vec![] }));
        t.run_ticks(1);
    };
    forge(&mut t, p00, "players.1", "move.1");
    assert_eq!(on_team(&t, p00).as_deref(), Some("team2"));
    let refusal = &form(&t, p00).body[0];
    assert_eq!((refusal.text.as_str(), refusal.tone), ("Only the host moves players between teams.", Tone::Failure));

    open_players(&mut t, alice);
    // On the overview: no name to pick, no move, no team past the count.
    forge(&mut t, alice, "players", &pick_id(p01));
    forge(&mut t, alice, "players", "team.6");
    assert_eq!(form(&t, alice).id, "players");
    assert!(has_line(&t, alice, "Click a team to see all its players."), "nothing picked");
    // On blue's page: a name of green's is not offered.
    press(&mut t, alice, "team.2", &[]);
    forge(&mut t, alice, "players.2", &pick_id(p01));
    assert!(has_line(&t, alice, "Click a name, then the team to move them to."), "nothing picked");
    // A move without a pick moves nobody: the host themself is red already.
    forge(&mut t, alice, "players.2", "move.9");
    assert_eq!(form(&t, alice).body[0].tone, Tone::Failure, "no team 9");
    // A pick made on blue's page, then a forged move from the overview.
    press(&mut t, alice, &pick_id(p00), &[]);
    press(&mut t, alice, "back", &[]);
    forge(&mut t, alice, "players", "move.3");
    assert_eq!(on_team(&t, p00).as_deref(), Some("team2"), "the overview shows no move");

    // The count goes down under an open page of a team it drops.
    press(&mut t, alice, "team.5", &[]);
    assert_eq!(form(&t, alice).id, "players.5");
    t.command(alice, "set teams 4");
    t.run_ticks(1);
    assert_eq!(form(&t, alice).id, "players", "back to the Players page, as it now stands");
    assert_eq!(form(&t, alice).buttons[0].kind, FormButtonKind::Label, "the columns now");
    // The columns open no team page: their headings are not cards.
    forge(&mut t, alice, "players", "team.1");
    assert_eq!(form(&t, alice).id, "players", "no team page from the columns");
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "room");
}

/// During a game a team page says a move counts from the next one.
#[test]
fn a_team_page_during_a_game_says_whose_teams_it_shows() {
    let (mut t, all) = teams_of(5, 4);
    let (alice, p00) = (all[0], all[1]);
    open_players(&mut t, p00);
    press(&mut t, p00, "team.1", &[]);
    let says = |t: &TestRoom| has_line(t, p00, "A move now counts from the next game.");
    assert!(!says(&t));
    t.command(alice, "start");
    t.run_until_phase("Play", 40).expect("the game");
    assert!(says(&t), "drawn again as the game starts");
    assert_eq!(form(&t, p00).id, "players.1");
    press(&mut t, p00, "move.1", &[]);
    assert_eq!(form(&t, p00).body[0], "P00 will be on team Red from the next game.");
}

/// More names than a team page holds are paged, four a row: the title
/// says which page, the arrows turn it, round.
#[test]
fn a_long_team_is_paged() {
    // Everybody red: 35, a page of 24 and one of 11.
    let (mut t, all) = teams_of(5, 34);
    let alice = all[0];
    for &player in &all[1..] {
        if t.host.teams[&player].id != "team1" {
            t.command(player, "team 1");
        }
    }
    t.run_ticks(1);
    open_players(&mut t, alice);
    press(&mut t, alice, "team.1", &[]);
    let page = form(&t, alice);
    assert_eq!(page.title, "Red (35) · 1 / 2");
    let picks = |t: &TestRoom| form(t, alice).buttons.iter().filter(|b| b.id.starts_with("pick.")).count();
    assert_eq!(picks(&t), 24);
    let rows = grid(&t, alice);
    assert_eq!(rows.len(), 6 + 1, "six rows of names, the pager");
    assert_eq!(rows[6].iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>(), ["", "‹", "›", ""]);
    press(&mut t, alice, "members.next", &[]);
    assert_eq!((form(&t, alice).title.as_str(), picks(&t)), ("Red (35) · 2 / 2", 11));
    // A pick on the second page, kept as the page turns.
    let last = form(&t, alice).buttons.iter().find(|b| b.id.starts_with("pick.")).unwrap().id.clone();
    press(&mut t, alice, &last, &[]);
    press(&mut t, alice, "members.next", &[]);
    assert_eq!(form(&t, alice).title, "Red (35) · 1 / 2", "round to the first");
    assert!(buttons(&t, alice).contains(&"move.2".to_string()), "the pick kept: its moves");
    press(&mut t, alice, "members.prev", &[]);
    assert_eq!(form(&t, alice).title, "Red (35) · 2 / 2");
}

settings! {
    /// A game whose basic `zone_speed` belongs to one mode of a basic choice.
    struct Moded {
        shrink: Shrink = Shrink::Erosion, applies NextRound, basic;
        zone_speed: f64 = 0.3, range 0.0..=20.0, when shrink = Shrink::Zone, applies Now, basic;
        practice: bool = false, applies Now, basic;
    }
}

/// Alice hosting a game of `Moded`, her menu open.
fn moded() -> (TestRoom, PlayerId) {
    let mut t = TestRoom::new(|g: &mut GameSetup| {
        g.id("moded");
        g.strings(&[(
            "en",
            r#"{
              "kermis.game.moded.title": "Moded",
              "kermis.game.moded.setting.shrink": "Shrink",
              "kermis.game.moded.setting.shrink.doc": "How the floor shrinks.",
              "kermis.game.moded.choice.shrink.erosion": "Erosion",
              "kermis.game.moded.choice.shrink.zone": "Zone",
              "kermis.game.moded.choice.shrink.off": "Off",
              "kermis.game.moded.setting.zone_speed": "Zone speed",
              "kermis.game.moded.setting.zone_speed.doc": "How fast the zone closes.",
              "kermis.game.moded.setting.practice": "Practice",
              "kermis.game.moded.setting.practice.doc": "Nobody loses.",
              "kermis.game.moded.preset.classic": "Classic"
            }"#,
        )]);
        g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(2) });
        g.settings::<Moded>();
        g.on_start(|_room| Next::Stay);
    });
    let alice = t.join("Alice");
    t.run_ticks(1);
    t.command(alice, "menu");
    t.run_ticks(1);
    (t, alice)
}

fn input_keys(t: &TestRoom, player: PlayerId) -> Vec<&str> {
    form(t, player).inputs.iter().map(|input| input.key.as_str()).collect()
}

/// One click of a renderer that answers each as it happens.
fn click(t: &mut TestRoom, player: PlayerId, key: &str, value: FormValue) {
    click_on(t, player, "room", key, value);
}

/// [`click`], on another page.
fn click_on(t: &mut TestRoom, player: PlayerId, page: &str, key: &str, value: FormValue) {
    let values = vec![(key.to_string(), value)];
    t.send(RoomEvent::Form(FormAnswer { player, form: page.into(), action: FormAction::Edit, values }));
    t.run_ticks(1);
}

/// A basic input with a condition is listed while its choice shows the
/// option: a click flipping the choice adds or removes it on the redraw, and
/// the Help page lists the same.
#[test]
fn a_conditioned_basic_input_follows_its_choice() {
    let (mut t, alice) = moded();
    assert_eq!(input_keys(&t, alice), ["shrink", "practice"], "erosion: hidden");
    click(&mut t, alice, "shrink", option("zone"));
    assert_eq!(input_keys(&t, alice), ["shrink", "zone_speed", "practice"]);
    press(&mut t, alice, "help", &[]);
    assert!(has_line(&t, alice, "Zone speed"));
    press(&mut t, alice, "back", &[]);
    click(&mut t, alice, "shrink", option("off"));
    assert_eq!(input_keys(&t, alice), ["shrink", "practice"]);
}

/// A dialog sends a flipped mode and the old mode's number together: the
/// number the new mode hides is not changed, nor is one sent while hidden.
#[test]
fn a_value_the_same_answer_hides_is_not_taken() {
    let (mut t, alice) = moded();
    click(&mut t, alice, "shrink", option("zone"));
    press(&mut t, alice, "help", &[("shrink", option("erosion")), ("zone_speed", number(1.0))]);
    press(&mut t, alice, "back", &[]);
    assert_eq!(input_keys(&t, alice), ["shrink", "practice"], "the mode is");
    click(&mut t, alice, "zone_speed", number(2.0));
    click(&mut t, alice, "shrink", option("zone"));
    assert_eq!(value(&t, alice, "zone_speed"), Some(number(0.3)), "neither was taken");
    // With the mode that shows it, both are.
    press(&mut t, alice, "help", &[("shrink", option("zone")), ("zone_speed", number(1.0))]);
    press(&mut t, alice, "back", &[]);
    assert_eq!(value(&t, alice, "zone_speed"), Some(number(1.0)));
}

// --- Undo -------------------------------------------------------------------------

/// Undo is there for whoever may, while there is a change to take back; it
/// says what comes back, and takes back one change a press, the last first,
/// each once it would apply.
#[test]
fn undo_takes_back_one_change_at_a_time() {
    let (mut t, seen, alice) = hosting();
    let bob = t.join("Bob");
    t.command(bob, "menu");
    t.run_ticks(1);
    assert_eq!(undo_tip(&t, alice), None, "nothing to take back");
    let place = form(&t, alice).corner.as_ref().map(|undo| (undo.label.as_str(), undo.state));
    assert_eq!(place, Some(("Undo", FormButtonState::Absent)), "its place is kept");
    assert!(!buttons(&t, alice).contains(&"undo".to_string()));
    click(&mut t, alice, "lives", number(5.0));
    click(&mut t, alice, "practice", FormValue::Toggle(true));
    let undo = form(&t, alice).corner.as_ref().unwrap();
    assert_eq!((undo.id.as_str(), undo.label.as_str(), undo.primary), ("undo", "Undo", false));
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Practice: on → off"));
    assert_eq!(undo_tip(&t, bob), None, "the host's alone");

    let from = t.host.calls.len();
    press(&mut t, alice, "undo", &[]);
    assert_eq!(value(&t, alice, "practice"), Some(FormValue::Toggle(false)));
    assert!(said(&t, alice).is_empty(), "the input shows it, no line does");
    let sounds: Vec<&Call> =
        (t.host.calls[from..].iter().map(|(_, call)| call)).filter(|call| matches!(call, Call::Sound(..))).collect();
    assert!(matches!(sounds[..], [Call::Sound(_, sound)] if sound.name.contains("experience_orb")), "{sounds:?}");
    assert!(has_line(&t, bob, "Practice: off"), "the others' pages are drawn again");
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Lives: 5 → 3"));
    press(&mut t, alice, "undo", &[]);
    assert_eq!(value(&t, alice, "lives"), Some(number(3.0)));
    assert_eq!(note(&t, alice, "lives").unwrap().1, None, "it waited, and no longer does");
    assert_eq!(undo_tip(&t, alice), None);
    forge(&mut t, alice, "room", "undo");
    assert!(said(&t, alice).is_empty());

    // After it took effect: taken back from the next round.
    click(&mut t, alice, "shrink", option("zone"));
    t.command(alice, "round");
    t.run_ticks(1);
    press(&mut t, alice, "undo", &[]);
    assert_eq!(seen.borrow().last().unwrap().shrink, Shrink::Zone);
    assert_eq!(note(&t, alice, "shrink").unwrap().1.as_deref(), Some("Shrink: Zone → Erosion"));
    t.command(alice, "round");
    t.run_ticks(1);
    assert_eq!(seen.borrow().last().unwrap().shrink, Shrink::Erosion);
}

/// A stepper walked is one change, and none when it ends where it began; a
/// press of Undo in a dialog takes the inputs first, as any press does.
#[test]
fn changes_in_a_row_to_one_setting_are_one_step() {
    let (mut t, _, alice) = hosting();
    click(&mut t, alice, "practice", FormValue::Toggle(true));
    for lives in [4.0, 5.0, 6.0] {
        click(&mut t, alice, "lives", number(lives));
    }
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Lives: 6 → 3"));
    press(&mut t, alice, "undo", &[]);
    assert_eq!(value(&t, alice, "lives"), Some(number(3.0)));
    for lives in [4.0, 5.0, 4.0, 3.0] {
        click(&mut t, alice, "lives", number(lives));
    }
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Practice: on → off"), "no step of lives");
    press(&mut t, alice, "undo", &[("lives", number(8.0))]);
    assert_eq!(value(&t, alice, "lives"), Some(number(3.0)), "taken, and taken back");
    assert_eq!(value(&t, alice, "practice"), Some(FormValue::Toggle(true)));
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Practice: on → off"));
}

/// A mode is a change like any: the one before comes back with the
/// overrides it dropped. One turned on again only dropped those.
#[test]
fn undo_brings_back_a_preset_with_its_overrides() {
    let (mut t, _, alice) = hosting();
    click(&mut t, alice, "lives", number(7.0));
    let hers = t.game.start_settings();
    pick_mode(&mut t, alice, "chaos");
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Mode: Chaos → Classic"));
    press(&mut t, alice, "undo", &[]);
    assert_eq!(t.game.start_settings(), hers);
    assert!(has_line(&t, alice, "Mode: Chaos → Classic"), "the page shows no mode, so it is said");
    assert!(mode(&t, alice).starts_with("Classic"));
    assert_eq!(rows(&t, alice)[0][1], "All settings · changed: 1");
    assert_eq!(value(&t, alice, "lives"), Some(number(7.0)));
    assert_eq!(value(&t, alice, "shrink"), Some(option("erosion")));

    t.command(alice, "preset classic");
    t.run_ticks(1);
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("The host's changes: 1"));
    press(&mut t, alice, "undo", &[]);
    assert_eq!(t.game.start_settings(), hers);
}

/// What the count counts can be dropped though Undo has no step for it: here
/// after another host's turn, as after coming back to the room. Undo brings
/// it back then. A guest has no such button, nor does a forged press do it.
#[test]
fn reset_drops_what_undo_does_not_know() {
    let (mut t, _, alice) = hosting();
    let bob = t.join("Bob");
    t.game.set_owner(Some(alice));
    t.run_ticks(1);
    t.command(alice, "set lives 7");
    t.run_ticks(1);
    let hers = t.game.start_settings();
    assert_eq!(value(&t, alice, "lives"), Some(number(7.0)));
    t.game.set_owner(Some(bob));
    t.run_ticks(1);
    t.game.set_owner(Some(alice));
    t.command(alice, "menu");
    t.command(bob, "menu");
    t.run_ticks(1);
    assert!(!buttons(&t, bob).iter().any(|id| id == "reset" || id == "modes"));
    forge(&mut t, bob, "room", "reset");
    forge(&mut t, bob, "room", "modes");
    assert_eq!((form(&t, bob).id.as_str(), t.game.start_settings()), ("room", hers.clone()));

    assert_eq!(undo_tip(&t, alice), None);
    assert_eq!(rows(&t, alice), [vec!["Modes…", "All settings · changed: 1"], vec!["How to play", "Reset changes"]]);

    press(&mut t, alice, "reset", &[]);
    assert_eq!(rows(&t, alice), [vec!["Modes…", "All settings…"], vec!["How to play"]]);
    assert_eq!(value(&t, alice, "lives"), Some(number(3.0)), "the mode's");
    assert!(mode(&t, alice).starts_with("Classic"), "which is still on");
    press(&mut t, alice, "undo", &[]);
    assert_eq!(t.game.start_settings(), hers);
}

/// The Modes page lists every mode with what it is, the one on marked; a
/// pick plays it and goes back. Of the one on it changes nothing.
#[test]
fn a_mode_is_picked_on_the_modes_page() {
    let (mut t, _, alice) = hosting();
    click(&mut t, alice, "lives", number(7.0));
    let hers = t.game.start_settings();
    press(&mut t, alice, "modes", &[]);
    let shown: Vec<_> =
        form(&t, alice).buttons.iter().map(|b| (b.label.as_str(), b.kind, b.tooltip.as_deref())).collect();
    let picked = |picked| crate::FormButtonKind::Pick { picked };
    assert_eq!(
        shown[..2],
        [
            ("Classic", picked(true), Some("Classic — the game's usual settings")),
            ("Chaos", picked(false), Some("Chaos — Lives: 1, Shrink: Zone")),
        ]
    );
    press(&mut t, alice, "mode.classic", &[]);
    assert_eq!((form(&t, alice).id.as_str(), t.game.start_settings()), ("room", hers));

    press(&mut t, alice, "modes", &[]);
    forge(&mut t, alice, "modes", "mode.ghost");
    assert_eq!(form(&t, alice).id, "modes", "forged");
    press(&mut t, alice, "mode.chaos", &[]);
    assert_eq!(form(&t, alice).id, "room");
    assert!(mode(&t, alice).starts_with("Chaos"));
    assert_eq!(value(&t, alice, "lives"), Some(number(1.0)));
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Mode: Chaos → Classic"));
}

/// `/set` is undone too, and steps outlive the menu. What the Room page does
/// not show is said in a line: an advanced setting's change taken back.
#[test]
fn undo_takes_back_a_command_and_says_what_the_page_does_not_show() {
    let (mut t, _, alice) = hosting();
    close(&mut t, alice, &[]);
    t.command(alice, "set warning 3.5");
    t.command(alice, "set warning 3.5");
    t.command(alice, "round");
    t.command(alice, "menu");
    t.run_ticks(1);
    assert_eq!(undo_tip(&t, alice).as_deref(), Some("Warning: 3.5 seconds → 2 seconds"));
    press(&mut t, alice, "undo", &[]);
    let line = &form(&t, alice).foot[0];
    let expected = "Warning: 3.5 seconds → 2 seconds, from the next round";
    assert_eq!((line.text.as_str(), line.tone), (expected, Tone::Success));
    assert_eq!(undo_tip(&t, alice), None, "the same value again was no change");
}

/// The list of steps is bounded: the oldest go.
#[test]
fn undo_remembers_so_many_changes() {
    let (mut t, _, alice) = hosting();
    for at in 0..40 {
        click(&mut t, alice, "practice", FormValue::Toggle(at % 2 == 0));
        click(&mut t, alice, "lives", number(f64::from(4 + at % 2)));
    }
    let mut undone = 0;
    while undo_tip(&t, alice).is_some() {
        press(&mut t, alice, "undo", &[]);
        undone += 1;
    }
    assert_eq!(undone, 32);
}

/// Who hosts next does not undo what they did not do, nor does the one before
/// once they host again.
#[test]
fn steps_go_with_the_host() {
    let (mut t, _) = game();
    let (alice, bob) = (t.join("Alice"), t.join("Bob"));
    t.game.set_owner(Some(alice));
    t.run_ticks(1);
    t.command(alice, "set lives 5");
    for player in [alice, bob] {
        t.command(player, "menu");
    }
    t.run_ticks(1);
    assert!(undo_tip(&t, alice).is_some());
    t.game.set_owner(Some(bob));
    forge(&mut t, bob, "room", "undo");
    assert_eq!(undo_tip(&t, bob), None);
    assert_eq!(value(&t, bob, "lives"), Some(number(5.0)), "nothing taken back");
    t.game.set_owner(Some(alice));
    t.run_ticks(1);
    assert_eq!(undo_tip(&t, alice), None);
}

/// A new team count deals everybody again; taken back, by Undo or by hand,
/// the teams are as the host had made them: leavers out, a newcomer placed.
#[test]
fn undoing_a_team_count_brings_the_arrangement_back() {
    for by_hand in [false, true] {
        let (mut t, [alice, bob, carol, dave]) = players(&[]);
        for (player, team) in [(bob, 1), (alice, 2)] {
            t.command(player, &format!("team {team}"));
        }
        t.command(alice, "menu");
        t.run_ticks(1);
        let team = |t: &TestRoom, player: PlayerId| on_team(t, player).unwrap();
        let of = |t: &TestRoom| [alice, bob, carol].map(|player| team(t, player));
        assert_eq!(of(&t), ["team2", "team1", "team1"]);
        click(&mut t, alice, "teams", option("3"));
        assert_eq!(of(&t), ["team1", "team2", "team3"], "dealt again");
        click(&mut t, alice, "teams", option("4"));
        t.leave(dave);
        let erin = t.join("Erin");
        t.run_ticks(1);
        if by_hand {
            click(&mut t, alice, "teams", option("2"));
        } else {
            assert_eq!(undo_tip(&t, alice).as_deref(), Some("Teams: 4 → 2"));
            press(&mut t, alice, "undo", &[]);
        }
        assert_eq!(of(&t), ["team2", "team1", "team1"], "by hand: {by_hand}");
        assert_eq!(team(&t, erin), "team2", "into the smaller team");
        assert_eq!(undo_tip(&t, alice), None);
    }
}

/// The same during a game, where the arrangement is the next game's.
#[test]
fn undoing_a_team_count_during_a_game_is_for_the_next() {
    let (mut t, [alice, bob, carol, dave]) = players(&[]);
    t.command(bob, "team 1");
    t.command(alice, "team 2");
    t.command(alice, "start");
    t.run_until_phase("Play", 40).expect("the game");
    t.command(alice, "menu");
    t.run_ticks(1);
    click(&mut t, alice, "teams", option("4"));
    press(&mut t, alice, "undo", &[]);
    assert_eq!(on_team(&t, bob).as_deref(), Some("team1"), "the game's teams stay");
    press(&mut t, alice, "players", &[]);
    assert_eq!(grid(&t, alice)[0][0].1, "Red (2)");
    t.command(alice, "again");
    t.run_ticks(1);
    let of = [alice, bob, carol, dave].map(|player| on_team(&t, player).unwrap());
    assert_eq!(of, ["team2", "team1", "team1", "team2"], "as they were");
}

/// `/settings` lists a hidden basic setting not, and `/set` still changes it.
#[test]
fn settings_lists_a_basic_setting_by_its_condition_and_set_still_changes_it() {
    let (mut t, alice) = moded();
    let from = t.host.calls.len();
    t.command(alice, "settings");
    t.run_ticks(1);
    let said = told(&t, alice, from).join("\n");
    assert!(said.contains("Shrink") && !said.contains("Zone speed"), "{said}");
    let from = t.host.calls.len();
    t.command(alice, "set zone_speed 5");
    t.command(alice, "set shrink zone");
    t.command(alice, "settings");
    t.run_ticks(1);
    let said = told(&t, alice, from).join("\n");
    assert!(said.contains("Zone speed"), "listed once the mode is on: {said}");
    assert!(told(&t, alice, from)[0].contains("Zone speed"), "{said}");
}

// --- The pre-start check ----------------------------------------------------------

/// The lines of a player's open form with their tones, those over its main
/// button last.
fn toned(t: &TestRoom, player: PlayerId) -> Vec<(Tone, String)> {
    let form = form(t, player);
    form.body.iter().chain(&form.foot).map(|line| (line.tone, line.text.clone())).collect()
}

/// The main button of a player's open form: its label and its state.
fn main(t: &TestRoom, player: PlayerId) -> Option<(&str, FormButtonState)> {
    form(t, player).main.as_ref().map(|button| (button.label.as_str(), button.state))
}

/// How many forms the host was sent for `player` so far.
fn forms_sent(t: &TestRoom, player: PlayerId) -> usize {
    t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Form(to, _) if *to == player)).count()
}

/// In the lobby the Room page ends with the check, the level and the worst
/// reason on one line in its tone, and the host's Start right under it: off on a
/// Failure, where a press starts nothing. It starts a game the check lets
/// start, and the page then drops both.
#[test]
fn the_room_page_ends_with_the_check_and_start() {
    let mut t = team_game(crate::TeamSupport::Teams(2..=4));
    let alice = t.join("Alice");
    t.run_ticks(1);
    t.command(alice, "menu");
    t.run_ticks(1);
    let refusal = "Can't start yet: Players needed on at least two teams";
    assert_eq!(toned(&t, alice), [(Tone::Failure, refusal.into())]);
    assert_eq!(main(&t, alice), Some(("Start", FormButtonState::Off)), "there, and off");

    // Pressed all the same: the reason takes another shade, with a sound, and
    // nothing moves or starts. Another press that does something ends that.
    let shade = |t: &TestRoom| form(t, alice).foot[0].repeat;
    let sounds = |t: &TestRoom| t.host.calls.iter().filter(|(_, call)| matches!(call, Call::Sound(..))).count();
    let quiet = sounds(&t);
    for times in 1..=3 {
        forge(&mut t, alice, "room", "start");
        assert_eq!((shade(&t), sounds(&t)), (times, quiet + usize::from(times)));
        assert_eq!((form(&t, alice).id.as_str(), form(&t, alice).foot.len()), ("room", 1));
    }
    assert_ne!(t.phase(), "Play");
    click(&mut t, alice, "teams", option("3"));
    assert_eq!(shade(&t), 0);
    click(&mut t, alice, "teams", option("2"));

    // Bob joins: the page is drawn again, the check a Success.
    let bob = t.join("Bob");
    t.run_ticks(1);
    assert_eq!(toned(&t, alice), [(Tone::Success, "Ready to start".into())]);
    assert_eq!(rows(&t, alice), [["Players"], ["How to play"]]);
    assert_eq!(main(&t, alice), Some(("Start", FormButtonState::Ready)));
    // Bob reads the check; Start is the host's.
    t.command(bob, "menu");
    t.run_ticks(1);
    assert!(has_line(&t, bob, "Ready to start"));
    assert_eq!(main(&t, bob), None);
    forge(&mut t, bob, "room", "start");
    assert_ne!(t.phase(), "Play", "nor by a forged answer");

    press(&mut t, alice, "start", &[]);
    assert_eq!(t.phase(), "Play");
    assert!(t.messages().iter().any(|(_, _, text)| text == "Alice started the game"));
    // During the game: no check, no Start, on either page.
    assert_eq!((main(&t, alice), toned(&t, alice)), (None, vec![]));
    assert!(!has_line(&t, bob, "Ready to start"));
}

/// On a Warning Start asks first, on a page of the warnings; Start anyway
/// starts. A confirm page whose Warning is gone is the Room page again.
#[test]
fn start_on_a_warning_asks_on_a_page_of_its_own() {
    let mut t = team_game(crate::TeamSupport::Teams(2..=4));
    let alice = t.join("Alice");
    t.join("Bob");
    t.run_ticks(1);
    t.command(alice, "set teams 3");
    t.command(alice, "menu");
    t.run_ticks(1);
    assert_eq!(toned(&t, alice)[0], (Tone::Warning, "Can start, but: Nobody on Green".into()));
    assert_eq!(main(&t, alice), Some(("Start…", FormButtonState::Ready)));

    press(&mut t, alice, "start", &[]);
    let page = form(&t, alice);
    assert_eq!((page.id.as_str(), page.title.as_str()), ("start", "Start anyway?"));
    assert_eq!(toned(&t, alice), [(Tone::Warning, "Nobody on Green".into())]);
    assert_eq!(buttons(&t, alice), ["start_anyway", "back"]);
    assert_eq!(page.exit.as_ref().map(|exit| exit.id.as_str()), Some("back"));
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "room");

    // Carol fills green: the Warning is gone, and so is the page asking.
    press(&mut t, alice, "start", &[]);
    assert_eq!(form(&t, alice).id, "start");
    let carol = t.join("Carol");
    t.run_ticks(1);
    assert_eq!(form(&t, alice).id, "room");
    assert!(has_line(&t, alice, "Ready to start"));

    // Back to a Warning, and started anyway.
    t.leave(carol);
    t.run_ticks(1);
    press(&mut t, alice, "start", &[]);
    press(&mut t, alice, "start_anyway", &[]);
    assert_eq!(t.phase(), "Play");
}

/// Start is decided on the values its press carries, not on the check the
/// page was drawn with: one that makes the check a Warning asks first, one
/// that leaves it a Success starts with it; nor does one on a Failure start.
#[test]
fn start_is_decided_on_the_values_just_taken() {
    let lobby = || {
        let mut t = team_game(crate::TeamSupport::Both(2..=4));
        let alice = t.join("Alice");
        let bob = t.join("Bob");
        t.run_ticks(1);
        t.command(alice, "menu");
        t.run_ticks(1);
        assert!(has_line(&t, alice, "Ready to start"));
        (t, alice, bob)
    };
    let (mut t, alice, _) = lobby();
    press(&mut t, alice, "start", &[("teams", option("3"))]);
    assert_eq!((t.phase(), form(&t, alice).id.as_str()), ("Countdown", "start"), "a team is empty: it asks");

    let (mut t, alice, _) = lobby();
    press(&mut t, alice, "start", &[("teams", option("2"))]);
    assert_eq!(t.phase(), "Play");
    assert_eq!(on_team(&t, alice).as_deref(), Some("team1"), "with the teams just picked");

    // Both on one team: a press that turns teams on makes it a Failure.
    let (mut t, alice, bob) = lobby();
    click(&mut t, alice, "teams", option("2"));
    t.command(bob, "team 1");
    click(&mut t, alice, "teams", option("ffa"));
    assert!(has_line(&t, alice, "Ready to start"), "{:?}", form(&t, alice).body);
    press(&mut t, alice, "start", &[("teams", option("2"))]);
    assert_ne!(t.phase(), "Play");
    let reason = "Can't start yet: Players needed on at least two teams";
    assert_eq!(toned(&t, alice)[0], (Tone::Failure, reason.into()));
    assert!(has_line(&t, alice, reason));
}

/// The lobby checks once a second, but the open Room page is drawn again
/// only when the check changes.
#[test]
fn the_room_page_is_drawn_again_only_when_the_check_changes() {
    let mut t = team_game(crate::TeamSupport::Teams(2..=4));
    let alice = t.join("Alice");
    t.run_ticks(1);
    t.command(alice, "menu");
    t.run_ticks(1);
    let drawn = forms_sent(&t, alice);
    t.run_ticks(100);
    assert_eq!(forms_sent(&t, alice), drawn, "five seconds of the same check");
    // A setting changed elsewhere has no event: the next second shows it.
    t.command(alice, "set teams 3");
    t.run_ticks(1);
    let drawn = forms_sent(&t, alice);
    t.join("Bob");
    t.run_ticks(20);
    assert!(forms_sent(&t, alice) > drawn);
    assert_eq!(toned(&t, alice)[0], (Tone::Warning, "Can start, but: Nobody on Green".into()));
}

// --- Another game -------------------------------------------------------------

fn titles() -> Vec<crate::GameTitle> {
    let title = |id: &str, en: &'static str, ru: &'static str| crate::GameTitle {
        id: id.into(),
        title: crate::PerLang::new(|lang| if lang == Lang::Ru { ru } else { en }.to_string()),
    };
    vec![title("test", "Test", "Проба"), title("hotfloor", "Hot Floor", "Горячий пол")]
}

/// Alice hosts, Bob does not, in a game with settings and another to go to.
fn two_games() -> (TestRoom, [PlayerId; 2]) {
    let (mut t, _) = game();
    t.game.offer_games(titles());
    let both = [t.join("Alice"), t.join("Bob")];
    t.run_ticks(1);
    (t, both)
}

/// A game with an id and nothing else to it, no strings either.
fn bare() -> TestRoom {
    TestRoom::new(|g: &mut GameSetup| {
        g.id("bare");
        g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(10_000) });
    })
}

fn types(t: &mut TestRoom, player: PlayerId, line: &str) {
    t.command(player, line);
    t.run_ticks(1);
}

fn switches(t: &TestRoom) -> Vec<(PlayerId, &str)> {
    let asked = t.host.calls.iter().filter_map(|(_, call)| match call {
        Call::SwitchGame(player, game) => Some((*player, game.as_str())),
        _ => None,
    });
    asked.collect()
}

/// An answer as a forged client sends it, whatever it has open.
fn forge(t: &mut TestRoom, player: PlayerId, page: &str, button: &str) {
    let action = FormAction::Button(button.into());
    t.send(RoomEvent::Form(FormAnswer { player, form: page.into(), action, values: vec![] }));
    t.run_ticks(1);
}

/// Who enters, as the room gives it: three options, `selected` in force.
fn entry(selected: &str) -> Entry {
    let option = |id: &str, label: &str| (id.to_string(), Text::plain(label.to_string()));
    let options = vec![option("request", "On request"), option("friends", "Friends"), option("open", "Everybody")];
    Entry { options, selected: selected.to_string() }
}

fn entries(t: &TestRoom) -> Vec<(PlayerId, &str)> {
    let asked = t.host.calls.iter().filter_map(|(_, call)| match call {
        Call::Entry(player, option) => Some((*player, option.as_str())),
        _ => None,
    });
    asked.collect()
}

/// Who enters the room is a row for its host, where the room has a policy: a
/// press is asked of the room and the row shows only what the room then says. It
/// is no setting: nothing is staged, counted or undone.
#[test]
fn who_can_enter_is_a_row_that_shows_what_was_confirmed() {
    let (mut t, [alice, bob]) = two_games();
    types(&mut t, alice, "menu");
    types(&mut t, bob, "menu");
    assert_eq!(value(&t, alice, "Entry"), None, "no policy, no row");
    click(&mut t, alice, "Entry", option("open"));
    assert_eq!(entries(&t), []);

    t.game.set_entry(Some(entry("request")));
    t.run_ticks(1);
    assert_eq!(input_keys(&t, alice), ["lives", "shrink", "practice", "Entry"], "drawn again, the last row");
    let row = form(&t, alice).inputs.last().unwrap();
    assert_eq!((row.label.as_str(), row.note.as_ref()), ("Who can enter", None));
    assert!(!form(&t, bob).body.iter().any(|line| line.text.contains("enter")), "the host's alone");
    click(&mut t, bob, "Entry", option("open"));
    // Forged: an option not offered. And the one in force, as a dialog sends it.
    click(&mut t, alice, "Entry", option("sometimes"));
    press(&mut t, alice, "help", &[]);
    assert!(has_line(&t, alice, "Who can enter"));
    press(&mut t, alice, "back", &[]);
    assert_eq!(entries(&t), []);

    let kept = t.game.start_settings();
    let from = t.host.calls.len();
    click(&mut t, alice, "Entry", option("open"));
    assert_eq!(entries(&t), [(alice, "open")]);
    assert_eq!(value(&t, alice, "Entry"), Some(option("request")), "not before it is confirmed");
    t.game.set_entry(Some(entry("open")));
    t.run_ticks(1);
    assert_eq!(value(&t, alice, "Entry"), Some(option("open")));
    assert_eq!((t.game.start_settings(), undo_tip(&t, alice)), (kept, None));
    assert_eq!(rows(&t, alice)[1][1], "All settings…");
    assert_eq!(told(&t, alice, from), Vec::<String>::new());

    // It counts during a game too, and a dialog's close carries it.
    t.run_until_phase("Play", 20).expect("the game");
    close(&mut t, alice, &[("Entry", option("friends"))]);
    assert_eq!(entries(&t), [(alice, "open"), (alice, "friends")]);
}

/// A refusal of who can enter comes later than the press: said on the page,
/// with the sound of one, right over the check, and gone with the next draw.
#[test]
fn a_refused_entry_is_said_on_the_page() {
    let mut t = team_game(crate::TeamSupport::Teams(2..=4));
    let (alice, bob) = (t.join("Alice"), t.join("Bob"));
    t.game.set_entry(Some(entry("request")));
    types(&mut t, alice, "menu");
    click(&mut t, alice, "Entry", option("open"));
    let from = t.host.calls.len();
    let why = Text::plain("Not yours to open.");
    assert!(t.game.entry_refused(alice, &why));
    assert!(!t.game.entry_refused(bob, &why), "no page to say it on");
    t.run_ticks(1);
    let lines = [(Tone::Failure, "Not yours to open."), (Tone::Success, "Ready to start")];
    assert_eq!(toned(&t, alice), lines.map(|(tone, line)| (tone, line.to_string())));
    assert!(form(&t, alice).body.is_empty(), "both under the buttons");
    assert_eq!(value(&t, alice, "Entry"), Some(option("request")));
    let sounds = t.host.calls[from..].iter().filter(|(_, call)| matches!(call, Call::Sound(..))).count();
    assert_eq!(sounds, 1);
    click(&mut t, alice, "teams", option("3"));
    assert!(!has_line(&t, alice, "Not yours to open."));
}

#[test]
fn the_host_takes_the_group_to_another_game() {
    let (mut t, [alice, bob]) = two_games();
    types(&mut t, alice, "menu");
    assert_eq!(buttons(&t, alice)[0], "games");
    assert_eq!(rows(&t, alice), [vec!["Other game"], vec!["Modes…", "All settings…"], vec!["How to play"]]);
    press(&mut t, alice, "games", &[]);
    let page = form(&t, alice);
    assert_eq!((page.id.as_str(), page.title.as_str()), ("games", "Games"));
    let entries: Vec<_> = page.buttons.iter().map(|b| (b.label.as_str(), b.kind)).collect();
    assert_eq!(
        entries,
        [("Test (now)", FormButtonKind::Label), ("Hot Floor", FormButtonKind::Pick { picked: false })],
        "the one being played is not to be pressed"
    );
    // Its press, forged, is nothing.
    forge(&mut t, alice, "games", "game.test");
    forge(&mut t, alice, "games", "game.chess");
    assert_eq!(form(&t, alice).id, "games");

    press(&mut t, alice, "game.hotfloor", &[]);
    let page = form(&t, alice);
    assert_eq!((page.id.as_str(), page.title.as_str()), ("games.1", "Hot Floor"));
    assert_eq!(page.body, ["Everyone goes to Hot Floor. The game being played ends."]);
    assert_eq!(page.buttons[0].label, "Switch");
    // Back, all the way, and nothing was asked.
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "games");
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "room");
    assert_eq!(switches(&t), []);

    press(&mut t, alice, "games", &[]);
    press(&mut t, alice, "game.hotfloor", &[]);
    types(&mut t, bob, "menu");
    press(&mut t, alice, "switch", &[]);
    assert_eq!(switches(&t), [(alice, "hotfloor")]);
    assert!(!t.host.forms.contains_key(&alice), "the menu closes");
    assert!(t.host.forms.contains_key(&bob), "hers alone");
    forge(&mut t, alice, "games.1", "switch");
    assert_eq!(switches(&t).len(), 1);
}

#[test]
fn another_game_reads_in_russian_and_is_there_mid_game() {
    let (mut t, _) = game();
    t.game.offer_games(titles());
    let alice = t.join_in("Alice", Lang::Ru);
    t.run_until_phase("Play", 20).expect("the game");
    types(&mut t, alice, "menu");
    assert_eq!(rows(&t, alice)[0], ["Другая игра"]);
    press(&mut t, alice, "games", &[]);
    assert_eq!(form(&t, alice).title, "Игры");
    assert_eq!(form(&t, alice).buttons[0].label, "Проба (сейчас)");
    press(&mut t, alice, "game.hotfloor", &[]);
    assert_eq!(form(&t, alice).title, "Горячий пол");
    assert_eq!(form(&t, alice).body, ["Все перейдут в игру «Горячий пол». Текущая игра закончится."]);
    assert_eq!(form(&t, alice).buttons[0].label, "Перейти");
    press(&mut t, alice, "switch", &[]);
    assert_eq!(switches(&t), [(alice, "hotfloor")]);
}

#[test]
fn a_guest_cannot_take_the_group_anywhere() {
    let (mut t, [_, bob]) = two_games();
    types(&mut t, bob, "menu");
    assert!(!buttons(&t, bob).contains(&"games".to_string()));
    for (page, button) in [("room", "games"), ("games", "game.hotfloor"), ("games.1", "switch")] {
        forge(&mut t, bob, page, button);
        assert_eq!(form(&t, bob).id, "room", "{button}");
    }
    let from = t.host.calls.len();
    types(&mut t, bob, "games");
    assert_eq!(told(&t, bob, from), ["Only the room's owner can use /games."]);
    assert_eq!(form(&t, bob).id, "room");
    assert_eq!(switches(&t), []);
}

#[test]
fn the_command_opens_the_games() {
    let (mut t, [alice, _]) = two_games();
    types(&mut t, alice, "games");
    assert_eq!(form(&t, alice).id, "games");
    // Not opened from the Room page: no way back to it, but Close.
    assert_eq!(form(&t, alice).exit, None);
    forge(&mut t, alice, "games", "back");
    assert_eq!(form(&t, alice).id, "games");
    // From the confirm page back to the games, still without a way further.
    press(&mut t, alice, "game.hotfloor", &[]);
    press(&mut t, alice, "back", &[]);
    assert_eq!((form(&t, alice).id.as_str(), form(&t, alice).exit.as_ref()), ("games", None));
    // From the menu, the Room page is where it goes back to.
    types(&mut t, alice, "menu");
    press(&mut t, alice, "games", &[]);
    assert!(form(&t, alice).exit.is_some());
    press(&mut t, alice, "back", &[]);
    assert_eq!(form(&t, alice).id, "room");
}

/// Whoever hosts no more has the Room page, and a press made before it
/// came, at either page, reaches nothing: the page is drawn again after it
/// in that tick, so this is the check at the press.
#[test]
fn a_host_who_is_it_no_more_is_back_on_the_room_page() {
    for confirming in [false, true] {
        let (mut t, [alice, bob]) = two_games();
        t.game.set_owner(Some(alice));
        types(&mut t, alice, "games");
        if confirming {
            press(&mut t, alice, "game.hotfloor", &[]);
        }
        let (page, button) = if confirming { ("games.1", "switch") } else { ("games", "game.hotfloor") };
        t.game.set_owner(Some(bob));
        forge(&mut t, alice, page, button);
        assert_eq!(form(&t, alice).id, "room");
        assert!(!buttons(&t, alice).contains(&"games".to_string()));
        assert_eq!(switches(&t), []);
        // It is the other's now.
        types(&mut t, bob, "games");
        assert_eq!(form(&t, bob).id, "games");
    }
}

/// And with no press at all.
#[test]
fn the_games_page_goes_with_the_host() {
    let (mut t, [alice, bob]) = two_games();
    t.game.set_owner(Some(alice));
    types(&mut t, alice, "games");
    t.game.set_owner(Some(bob));
    t.run_ticks(1);
    assert_eq!(form(&t, alice).id, "room");
    // Once: a page is not drawn again for nothing.
    let drawn = forms_sent(&t, alice);
    t.run_ticks(5);
    assert_eq!(forms_sent(&t, alice), drawn);
}

/// The host leaves in the tick of their press, which is nobody's then.
#[test]
fn a_host_who_left_takes_nobody_along() {
    let (mut t, [alice, bob]) = two_games();
    types(&mut t, alice, "games");
    press(&mut t, alice, "game.hotfloor", &[]);
    t.leave(alice);
    let action = FormAction::Button("switch".into());
    t.send(RoomEvent::Form(FormAnswer { player: alice, form: "games.1".into(), action, values: vec![] }));
    t.run_ticks(1);
    assert_eq!(switches(&t), []);
    types(&mut t, bob, "games");
    assert_eq!(form(&t, bob).id, "games", "who hosts now may");
}

#[test]
fn with_no_other_game_there_is_nothing_to_offer() {
    for games in [vec![], vec![titles().remove(0)]] {
        let (mut t, _) = game();
        t.game.offer_games(games);
        let alice = t.join("Alice");
        types(&mut t, alice, "menu");
        assert_eq!(buttons(&t, alice).last().map(String::as_str), Some("start"));
        assert!(!t.game.commands().iter().any(|command| command.name == "games"));
        forge(&mut t, alice, "room", "games");
        assert_eq!(form(&t, alice).id, "room");
    }
    // Nor without a menu to offer it in.
    let mut idless = crate::Game::new(|_| {}, 0);
    idless.offer_games(titles());
    assert!(idless.commands().is_empty());
}

/// A game with nothing but an id has the menu, of which the other game is
/// the host's only way on, and no command that would do nothing in it.
#[test]
fn a_game_without_settings_has_the_menu() {
    let mut t = bare();
    assert_eq!(t.game.settings_error(), None);
    assert!(t.game.has_room_menu());
    assert!(t.game.start_settings().is_none(), "nothing to keep");
    assert!(t.game.presets().is_empty());
    t.game.offer_games(titles());
    let names: Vec<&str> = t.game.commands().iter().map(|command| command.name.as_str()).collect();
    assert_eq!(names, ["menu", "widgets", "games"]);
    let (alice, bob) = (t.join("Alice"), t.join("Bob"));
    for player in [alice, bob] {
        types(&mut t, player, "menu");
        assert!(has_line(&t, player, "This game has no settings."));
        assert!(!form(&t, player).body.iter().any(|line| line.text.contains("Mode")));
        // Pages it does not have.
        for button in ["help", "undo", "advanced", "players"] {
            forge(&mut t, player, "room", button);
            assert_eq!(form(&t, player).id, "room", "{button}");
        }
    }
    assert_eq!(buttons(&t, bob), Vec::<String>::new());
    assert_eq!(buttons(&t, alice), ["games", "start"]);
    press(&mut t, alice, "games", &[]);
    press(&mut t, alice, "game.hotfloor", &[]);
    press(&mut t, alice, "switch", &[]);
    assert_eq!(switches(&t), [(alice, "hotfloor")]);
}

/// The names the SDK has no use for in such a game are the game's, which
/// hears them.
#[test]
fn a_game_without_settings_has_their_commands_names_to_itself() {
    struct Play;
    impl crate::Phase for Play {
        type Timer = crate::NoTimer;
        fn handle(&mut self, _: &mut crate::Room, event: crate::Event<crate::NoTimer>) -> Next {
            match event {
                crate::Event::Command(command) if command.name == "set" => Next::restart(),
                _ => Next::Stay,
            }
        }
    }
    let taking = |name: &'static str| {
        TestRoom::new(move |g: &mut GameSetup| {
            g.id("bare");
            g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(1) });
            g.command(name, "Its own", crate::Perm::Everyone);
            g.on_start(|_| Next::to(Play));
        })
    };
    let mut t = taking("set");
    assert_eq!(t.game.settings_error(), None);
    let alice = t.join("Alice");
    t.run_until_phase("Play", 20).expect("the game");
    types(&mut t, alice, "set");
    assert_ne!(t.phase(), "Play");
    for name in ["menu", "games"] {
        assert!(taking(name).game.settings_error().is_some_and(|error| error.contains(name)));
    }
}
