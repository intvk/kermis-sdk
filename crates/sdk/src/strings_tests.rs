use super::*;

/// A game's files hold only its own keys, so it cannot replace the SDK's
/// lines, and they need an id to be under.
#[test]
fn a_games_files_need_its_id_and_hold_only_its_keys() {
    let own = [("en", r#"{"kermis.game.test.won": "x"}"#)];
    let refused = |files: &[(&str, &str)], id: Option<&str>| with_game(id, files).expect_err("refused");
    let stolen = refused(&[("ru", r#"{"kermis.global.ending.nobody": "Draw"}"#)], Some("test"));
    assert!(stolen.starts_with("lang/ru.json") && stolen.contains("\"kermis.global.ending.nobody\""), "{stolen}");
    assert!(refused(&own, None).contains("no id"));
    assert!(refused(&own, Some("te.st")).contains("game id"));
    assert!(with_game(Some("test"), &own).is_ok());
    // No files at all needs no id.
    assert!(with_game(None, &[]).is_ok());
}

/// The SDK's own files read, every key under `kermis.global.`, and say
/// the same things in every language: each English key has its line there,
/// with the same placeholders, and no file has what English has not but the
/// plural forms English does without.
#[test]
fn the_sdks_own_strings_are_whole_in_every_language() {
    kermis_lang::check::check_compiled(env!("CARGO_MANIFEST_DIR"), COMPILED);
    let tables = core_tables();
    let en = tables.get(Lang::En).as_ref().expect("lang/en.json");
    assert!(!en.is_empty());
    for (lang, table) in tables.iter() {
        let file = format!("lang/{}.json", lang.code());
        let table = table.as_ref().unwrap_or_else(|| panic!("there is no {file}"));
        assert_eq!(kermis_lang::missing_lines(lang, en, table), [""; 0], "{file}");
        for (key, template) in table {
            let whole = key.split_once('#').map(|(base, _)| format!("{base}#other"));
            let english = en.get(key).or_else(|| en.get(&whole?)).unwrap_or_else(|| panic!("{key} is in {file} only"));
            assert_eq!(template.names(), english.names(), "{file}, {key}: placeholders differ");
        }
    }
    let _ = core_strings();
}
