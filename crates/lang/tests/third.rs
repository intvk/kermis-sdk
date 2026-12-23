//! One language more than the network has, made up: what a process that
//! speaks it does with it. In a process of its own, as the languages are
//! settled once.

#![cfg(feature = "testing")]

use std::fs;
use std::path::PathBuf;

use kermis_lang::check::{check_compiled, check_strings};
use kermis_lang::{Lang, Language, NETWORK, PerLang, Strings, speak, tr};

/// Counts by two rules that neither English nor Russian has.
const MADE_UP: Language =
    Language { code: "qq", locales: &["qq_qq", "qq_aa"], plurals: &[("zero", "n = 0"), ("two", "n % 10 = 2")] };

fn third() -> Lang {
    // Whichever test is first.
    let _ = speak(&[&NETWORK[..2], &[MADE_UP]].concat());
    Lang::of_code("qq").expect("it is spoken")
}

/// A crate's folder, its strings used by a source of its own.
fn a_crate(name: &str, files: &[(&str, &str)]) -> PathBuf {
    // The folder is one for the tests of all crates.
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("third_language").join(name);
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(dir.join("src")).and_then(|()| fs::create_dir_all(dir.join("lang"))).expect("folders");
    fs::write(dir.join("src/lib.rs"), r#"tr!("k.won"); tr!("k.lives", count = 1);"#).expect("written");
    for (code, file) in files {
        fs::write(dir.join(format!("lang/{code}.json")), file).expect("written");
    }
    dir
}

const EN: &str = r#"{"k.won": "{name} won", "k.lives#one": "{count} life", "k.lives#other": "{count} lives"}"#;
const RU: &str = r#"{"k.won": "Победа: {name}", "k.lives#one": "{count} жизнь", "k.lives#few": "{count} жизни",
    "k.lives#many": "{count} жизней", "k.lives#other": "{count} жизни"}"#;
const QQ: &str =
    r#"{"k.won": "qa {name}", "k.lives#zero": "qo", "k.lives#two": "{count} qi", "k.lives#other": "{count} qu"}"#;

#[test]
fn a_third_language_is_spoken_beside_the_two() {
    let third = third();
    assert_eq!(Lang::all().map(Lang::code).collect::<Vec<_>>(), ["en", "ru", "qq"]);
    assert_eq!((Lang::from_locale("QQ_aa"), Lang::from_locale("ru_ru")), (third, Lang::Ru));
    assert_eq!(Lang::from_locale("qq"), Lang::En);
    let strings = Strings::new("k.", &[("qq", QQ), ("en", EN)]).expect("they read");
    let lives = [0, 1, 2, 12, 5].map(|count| strings.text(third, &tr!("k.lives", count = count)));
    assert_eq!(lives, ["qo", "1 qu", "2 qi", "12 qi", "5 qu"]);
    assert_eq!(PerLang::same("x").iter().count(), 3);
    assert_eq!(speak(NETWORK), Err("the languages are settled already".to_string()));
}

/// A crate learns which file a new language still wants, and which line.
#[test]
fn a_crate_without_the_new_file_or_a_line_of_it_is_told_which() {
    third();
    let missing = |name, qq: Option<&str>| {
        let files = [("en", EN), ("ru", RU)].into_iter().chain(qq.map(|file| ("qq", file)));
        let dir = a_crate(name, &files.collect::<Vec<_>>());
        check_strings(dir.to_str().expect("a path")).missing
    };
    assert_eq!(missing("whole", Some(QQ)), [""; 0]);
    assert_eq!(missing("absent", None), ["lang/qq.json: no such file"]);
    let part = r#"{"k.lives#zero": "", "k.lives#other": ""}"#;
    // Without its placeholder the line would be a failure of its own.
    let part = part.replace("\"\"", "\"{count}\"");
    assert_eq!(missing("in_part", Some(&part)), ["lang/qq.json: k.lives#two", "lang/qq.json: k.won"]);
}

/// The build does not notice a file that is new.
#[test]
#[should_panic(expected = "lang/qq.json is not as it is compiled in")]
fn a_file_the_build_has_not_seen_fails() {
    third();
    let dir = a_crate("unseen", &[("en", EN), ("ru", RU), ("qq", QQ)]);
    let dir = dir.to_str().expect("a path");
    check_compiled(dir, &[("en", EN), ("ru", RU), ("qq", QQ)]);
    check_compiled(dir, &[("en", EN), ("ru", RU)]);
}

#[test]
#[should_panic(expected = "placeholders differ from English for lang/qq.json: k.won")]
fn another_placeholder_in_the_new_file_fails() {
    third();
    let dir = a_crate("placeholder", &[("en", EN), ("qq", &QQ.replace("{name}", "{who}"))]);
    check_strings(dir.to_str().expect("a path"));
}
