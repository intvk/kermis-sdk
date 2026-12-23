use super::*;
use crate::tr;

fn pairs(source: &str) -> Vec<(String, String)> {
    read_object(source).unwrap_or_else(|error| panic!("{source:?}: {error}"))
}

#[test]
fn a_flat_object_of_strings_reads_in_its_order() {
    assert_eq!(pairs("{}"), []);
    assert_eq!(pairs(" \n{ } \r\n"), []);
    let read = pairs("{\n  \"b\": \"two\",\n\t\"a\" : \"one\"\n}\n");
    assert_eq!(read, [("b".to_string(), "two".to_string()), ("a".to_string(), "one".to_string())]);
    // A byte order mark, as some editors write one.
    assert_eq!(pairs("\u{feff}{\"a\": \"b\"}").len(), 1);
}

/// JSON's escapes, against RFC 8259's own examples (§7): a quote, the
/// reverse solidus, the solidus, the control escapes, and `\u` with the
/// G clef U+1D11E written as its surrogate pair `𝄞`.
#[test]
fn the_escapes_are_jsons() {
    let read = pairs(r#"{"k": "\" \\ \/ \b \f \n \r \t é Ж 𝄞 {"}"#);
    assert_eq!(read[0].1, "\" \\ / \u{8} \u{c} \n \r \t é Ж \u{1D11E} {");
    // Lower case hex digits as well as upper.
    assert_eq!(pairs(r#"{"k": "𝄞"}"#)[0].1, "\u{1D11E}");
    // Not escaped: Cyrillic as it is.
    assert_eq!(pairs("{\"k\": \"Жизни\"}")[0].1, "Жизни");
}

#[test]
fn anything_but_a_flat_object_of_strings_is_refused_with_its_line() {
    for (bad, said) in [
        ("", "line 1: expected '{'"),
        ("[]", "expected '{'"),
        (r#"{"a": 1}"#, "expected '\"'"),
        (r#"{"a": {"b": "c"}}"#, "expected '\"'"),
        (r#"{"a": "b",}"#, "expected '\"'"),
        (r#"{"a": "b" "c": "d"}"#, "expected ','"),
        (r#"{"a": "b"} x"#, "something after the object"),
        (r#"{"a": "b""#, "expected ','"),
        (r#"{"a": "b"#, "a string that never ends"),
        ("{\"a\": \"b\nc\"}", "a control character"),
        (r#"{"a": "\x"}"#, "an unknown escape"),
        (r#"{"a": "\u12"}"#, "4 hex digits"),
        (r#"{"a": "\uD834"}"#, "a high surrogate without its low one"),
        (r#"{"a": "\uD834A"}"#, "a high surrogate without its low one"),
        (r#"{"a": "\uDD1E"}"#, "a low surrogate on its own"),
        ("{\n\"a\": \"b\",\n\"a\": \"c\"}", "line 3: the key \"a\" twice"),
    ] {
        let error = read_object(bad).expect_err(bad);
        assert!(error.contains(said), "{bad:?}: {error}");
    }
}

#[test]
fn a_template_names_its_placeholders_and_escapes_braces() {
    let template = Template::parse("{name} wins round {round} {{ok}}").expect("template");
    assert_eq!(template.names().into_iter().collect::<Vec<_>>(), ["name", "round"]);
    let text = tr!("kermis.global.x", name = "Alice", round = 2);
    let write = |value: &Arg, line: &mut Line| match value {
        Arg::Str(words) => line.words(words),
        Arg::Int(number) => line.words(&number.to_string()),
        _ => unreachable!(),
    };
    assert_eq!(template.fill(&text, write, |_| panic!("all given")).text(), "Alice wins round 2 {ok}");
    for bad in ["{", "a { b", "{}", "}", "{na me}", "{a"] {
        assert!(Template::parse(bad).is_err(), "{bad:?}");
    }
}

/// CLDR's cardinal rules, with the examples CLDR lists for each form
/// (`plurals.xml`): English one 1, other 0, 2–16, 0.0–1.5; Russian one 1,
/// 21, 31, 101, 1001, few 2–4, 22–24, 32–34, many 0, 5–19, 100, 1000,
/// other 0.0–1.5.
#[test]
fn plural_forms_follow_cldr() {
    let form = |lang, n: i64| plural_form(lang, &Arg::Int(n));
    assert_eq!(form(Lang::En, 1), "one");
    for n in [0, 2, 5, 11, 16, 21, 101] {
        assert_eq!(form(Lang::En, n), "other", "{n}");
    }
    for n in [1, 21, 31, 101, 1001, -1] {
        assert_eq!(form(Lang::Ru, n), "one", "{n}");
    }
    for n in [2, 3, 4, 22, 23, 24, 32, 33, 34, 102] {
        assert_eq!(form(Lang::Ru, n), "few", "{n}");
    }
    for n in [0, 5, 6, 10, 11, 12, 13, 14, 15, 19, 100, 111, 112, 1000] {
        assert_eq!(form(Lang::Ru, n), "many", "{n}");
    }
    for lang in Lang::all() {
        assert_eq!(plural_form(lang, &Arg::Num(1.5)), "other");
        assert_eq!(plural_form(lang, &Arg::Num(0.5)), "other");
    }
    // A whole number written as a fraction, or as words, counts as one.
    assert_eq!(plural_form(Lang::Ru, &Arg::Num(3.0)), "few");
    assert_eq!(plural_form(Lang::Ru, &Arg::Str("21".into())), "one");
    assert_eq!(plural_form(Lang::Ru, &Arg::Str("many".into())), "other");
}

const EN: &str = r#"{
    "kermis.game.test.won": "{name} wins round {round}",
    "kermis.game.test.lives#one": "{count} life",
    "kermis.game.test.lives#other": "{count} lives",
    "kermis.game.test.only_en": "English only"
}"#;
const RU: &str = r#"{
    "kermis.game.test.won": "{name} побеждает в раунде {round}",
    "kermis.game.test.lives#one": "{count} жизнь",
    "kermis.game.test.lives#few": "{count} жизни",
    "kermis.game.test.lives#many": "{count} жизней",
    "kermis.game.test.lives#other": "{count} жизни"
}"#;

fn test_strings() -> Strings {
    let shared = [("ru", r#"{"kermis.global.nobody": "Победителя нет"}"#)];
    let strings = Strings::new("kermis.global.", &shared).expect("shared");
    strings.and("kermis.game.test.", &[("en", EN), ("ru", RU)]).expect("strings")
}

#[test]
fn a_text_renders_in_each_language_with_its_values() {
    let strings = test_strings();
    let won = tr!("kermis.game.test.won", name = "Alice", round = 2);
    assert_eq!(strings.text(Lang::En, &won), "Alice wins round 2");
    assert_eq!(strings.text(Lang::Ru, &won), "Alice побеждает в раунде 2");
    let plain = Text::plain("Alice");
    assert_eq!(strings.text(Lang::Ru, &plain), "Alice", "plain words read the same everywhere");
    // The files that came first are there too.
    assert_eq!(strings.text(Lang::Ru, &tr!("kermis.global.nobody")), "Победителя нет");
    assert!(strings.take_notes().is_empty());
}

#[test]
fn count_picks_the_plural_form() {
    let strings = test_strings();
    let lives = |lang, count: u32| strings.text(lang, &tr!("kermis.game.test.lives", count = count));
    assert_eq!(lives(Lang::En, 1), "1 life");
    assert_eq!(lives(Lang::En, 3), "3 lives");
    assert_eq!(lives(Lang::Ru, 1), "1 жизнь");
    assert_eq!(lives(Lang::Ru, 3), "3 жизни");
    assert_eq!(lives(Lang::Ru, 5), "5 жизней");
    assert_eq!(lives(Lang::Ru, 21), "21 жизнь");
    let half = tr!("kermis.game.test.lives", count = 1.5);
    assert_eq!(strings.text(Lang::Ru, &half), "1.5 жизни");
    assert_eq!(strings.text(Lang::En, &half), "1.5 lives");
    // No count at all: the other form.
    assert_eq!(strings.text(Lang::En, &tr!("kermis.game.test.lives")), "{count} lives");
}

/// A key missing in Russian shows the English line and is noted once, not
/// at every send; one missing in English shows its last segment, noted
/// once as an error; a value not given stays as written, noted once.
#[test]
fn a_missing_string_falls_back_and_is_noted_once() {
    let strings = test_strings();
    let only_en = tr!("kermis.game.test.only_en");
    for _ in 0..3 {
        assert_eq!(strings.text(Lang::Ru, &only_en), "English only");
    }
    assert_eq!(strings.take_notes(), ["kermis.game.test.only_en: no ru text; English shown"]);
    assert_eq!(strings.text(Lang::En, &only_en), "English only");
    assert!(strings.take_notes().is_empty(), "English has it");

    let nowhere = tr!("kermis.game.test.round.nowhere");
    for lang in [Lang::En, Lang::Ru, Lang::En] {
        assert_eq!(strings.text(lang, &nowhere), "nowhere");
    }
    let notes = strings.take_notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with("error: kermis.game.test.round.nowhere: no English text"), "{notes:?}");

    // Another game's key, or no namespace at all: nowhere either.
    assert_eq!(strings.text(Lang::En, &tr!("kermis.game.other.thing")), "thing");
    assert_eq!(strings.text(Lang::En, &tr!("loose")), "loose");

    let half = tr!("kermis.game.test.won", name = "Alice");
    assert_eq!(strings.text(Lang::En, &half), "Alice wins round {round}");
    assert_eq!(strings.text(Lang::En, &half), "Alice wins round {round}");
    let notes = strings.take_notes();
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert_eq!(notes[2], "kermis.game.test.won: no value for {round}; shown as it is");
}

/// A file holds only keys under its prefix, and only lines that read: the
/// error names the key.
#[test]
fn a_file_holds_only_keys_under_its_prefix() {
    for (file, key) in [
        (r#"{"kermis.global.ending.nobody": "Draw"}"#, "kermis.global.ending.nobody"),
        (r#"{"kermis.game.other.x": "x"}"#, "kermis.game.other.x"),
        (r#"{"kermis.game.test": "x"}"#, "kermis.game.test"),
        (r#"{"kermis.game.test.": "x"}"#, "kermis.game.test."),
        (r#"{"won": "x"}"#, "won"),
    ] {
        let error = Strings::new("kermis.game.test.", &[("ru", file)]).expect_err(file);
        assert!(error.contains(&format!("{key:?}")) && error.starts_with("lang/ru.json"), "{file}: {error}");
    }
    let refused = |file: &str| Strings::new("kermis.game.test.", &[("en", file)]).expect_err("refused");
    assert!(refused(r#"{"kermis.game.test.a#dual": "x"}"#).contains("#dual"));
    assert!(refused(r#"{"kermis.game.test.a#one": "x"}"#).contains("#other"));
    let both = r#"{"kermis.game.test.a": "x", "kermis.game.test.a#other": "y"}"#;
    assert!(refused(both).contains("both whole and in forms"));
    assert!(refused(r#"{"kermis.game.test.a": "{"}"#).contains("placeholder"));
    assert!(refused(r#"{"kermis.game.test.A": "x"}"#).contains("[a-z0-9_.-]"));
}

/// A language with no file is one line of the log, not one a key.
#[test]
fn a_language_with_no_file_is_noted_once() {
    let strings = Strings::new("kermis.game.test.", &[("en", EN)]).expect("strings");
    let texts = [tr!("kermis.game.test.only_en"), tr!("kermis.game.test.lives", count = 21)];
    let shown = texts.map(|text| strings.text(Lang::Ru, &text));
    // English all through: its form for 21 too, not the reader's.
    assert_eq!(shown, ["English only", "21 lives"]);
    assert_eq!(strings.take_notes(), ["kermis.game.test.*: no lang/ru.json; English shown"]);
}

/// A file for a language nobody here speaks is no error, whatever is in it.
#[test]
fn a_file_of_an_unknown_language_waits_unread() {
    let strings = Strings::new("kermis.game.test.", &[("en", EN), ("xx", "{")]).expect("strings");
    assert_eq!(strings.text(Lang::En, &tr!("kermis.game.test.only_en")), "English only");
}

/// Newer files over the ones the code was written with.
#[test]
fn newer_lines_go_over_older_ones_where_the_code_can_fill_them() {
    let old = r#"{"k.same": "old", "k.gone": "kept", "k.more": "{name} went", "k.less": "{name}: {why}",
        "k.lives": "{count} life/lives", "k.was#one": "one", "k.was#other": "many"}"#;
    let old_ru = r#"{"k.more": "нет {name}", "k.gone": "есть"}"#;
    let new = r#"{"k.same": "new", "k.more": "{player} went {where}", "k.less": "{name}",
        "k.lives#one": "{count} life", "k.lives#other": "{count} lives", "k.was": "whole", "k.new": "{x}"}"#;
    let new_ru = r#"{"k.same": "новое", "k.more": "нет {player}", "k.less": "{name}!"}"#;
    let strings = Strings::new("k.", &[("en", old), ("ru", old_ru)]).expect("old");
    let strings = strings.renewed("k.", &[("en", new), ("ru", new_ru)]).expect("new");
    let say = |lang, text: Text| strings.text(lang, &text);
    assert_eq!(say(Lang::En, tr!("k.same")), "new");
    assert_eq!(say(Lang::Ru, tr!("k.same")), "новое");
    // Taken out of the newer files: the line it had, in each language.
    assert_eq!((say(Lang::En, tr!("k.gone")), say(Lang::Ru, tr!("k.gone"))), ("kept".into(), "есть".into()));
    // Asks for what the code does not give: the line it had.
    let more = || tr!("k.more", name = "Alice");
    assert_eq!((say(Lang::En, more()), say(Lang::Ru, more())), ("Alice went".into(), "нет Alice".into()));
    // Asks for less.
    let less = || tr!("k.less", name = "Alice", why = "x");
    assert_eq!((say(Lang::En, less()), say(Lang::Ru, less())), ("Alice".into(), "Alice!".into()));
    // From a whole line to forms, and back.
    assert_eq!(say(Lang::En, tr!("k.lives", count = 1)), "1 life");
    assert_eq!(say(Lang::En, tr!("k.was", count = 1)), "whole");
    assert_eq!(strings.take_notes(), [""; 0]);
}
