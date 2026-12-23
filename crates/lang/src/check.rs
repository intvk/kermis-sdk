//! A crate's language files checked against the keys its code uses (feature
//! `testing`): what each crate with words of its own calls from a test.

use std::collections::BTreeSet;

use crate::lang::{Lang, PerLang};
use crate::strings::{Table, base, is_doc, lacking, names_by_key, read_table};

/// What [`check_strings`] found in a crate: its keys against its string
/// files. What a language other than English lacks is listed with its file:
/// `lang/ru.json: kermis.…`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StringReport {
    /// Keys the code uses with no English line: each would show as its
    /// last segment. A failure.
    pub missing_en: Vec<String>,
    /// Keys the code uses (or plural forms of them) with no line in another
    /// language, or a language with no file at all: each shows in English,
    /// with a warning. Listed. A setting's doc line is not here but in
    /// `missing_docs`.
    pub missing: Vec<String>,
    /// Settings' and options' doc lines (`kermis.game.<id>.setting.<key>.doc`,
    /// `kermis.game.<id>.choice.<key>.<option>.doc`) missing in another
    /// language: they may stay in English, so they are listed apart, and a
    /// game may accept them.
    pub missing_docs: Vec<String>,
    /// Keys of the crate's files whose line in another language has other
    /// placeholders than the English one: a value would be lost or shown as
    /// `{name}`. A failure.
    pub mismatched: Vec<String>,
    /// Keys of the crate's own files the code never uses. Listed.
    pub unused: Vec<String>,
}

/// Check a crate's strings: every [`crate::tr!`] key in its `src/` against
/// its own files, one in `lang/` for each language. Call it from a test with
/// `env!("CARGO_MANIFEST_DIR")`.
///
/// Panics, listing them, on a key with no English line and on a line whose
/// placeholders differ from the English one's; prints the keys missing in
/// another language and the crate's keys nobody uses, which are worth a
/// look but no failure. Returns everything it found.
///
/// It reads `tr!("…")` literals in the crate's `.rs` files, comments left
/// out. Test files (`tests.rs`, `*_tests.rs`, `testing.rs`) are skipped:
/// their keys are made up for the test.
pub fn check_strings(manifest_dir: &str) -> StringReport {
    let dir = std::path::Path::new(manifest_dir);
    let own = own_files(dir);
    let report = string_report(&[dir.join("src")], own.as_ref(), None, &[]);
    judge(manifest_dir, &report);
    report
}

/// Print a report's lists, and panic on its failures.
pub fn judge(name: &str, report: &StringReport) {
    if !report.missing.is_empty() {
        eprintln!("{name}: shown in English: {}", report.missing.join(", "));
    }
    if !report.missing_docs.is_empty() {
        eprintln!("{name}: {} settings' doc lines shown in English", report.missing_docs.len());
    }
    if !report.unused.is_empty() {
        eprintln!("{name}: keys nobody uses: {}", report.unused.join(", "));
    }
    let mut failures = Vec::new();
    if !report.missing_en.is_empty() {
        failures.push(format!("no English line for {}", report.missing_en.join(", ")));
    }
    if !report.mismatched.is_empty() {
        failures.push(format!("placeholders differ from English for {}", report.mismatched.join(", ")));
    }
    assert!(failures.is_empty(), "{name}: {}", failures.join("; "));
}

/// Panic if what is compiled in ([`crate::lang_files!`]) is not what the
/// crate's `lang/` folder holds: a file that came after the crate was built
/// does not have it built again.
pub fn check_compiled(manifest_dir: &str, files: &[(&str, &str)]) {
    let folder = std::path::Path::new(manifest_dir).join("lang");
    for lang in Lang::all() {
        let name = format!("{}.json", lang.code());
        let there = std::fs::read_to_string(folder.join(&name)).ok();
        let compiled = files.iter().find(|(code, _)| *code == lang.code()).map(|(_, file)| *file);
        assert!(
            there.as_deref() == compiled,
            "lang/{name} is not as it is compiled in: the crate was built before it, touch its src/lib.rs"
        );
    }
}

/// A crate's own files, by language, `None` for one that is not there.
pub type Files = PerLang<Option<Table>>;

/// A crate's own language files, read whatever their keys' namespace (the
/// room checks that at open); `None` without `lang/en.json`.
pub fn own_files(dir: &std::path::Path) -> Option<Files> {
    let files = PerLang::new(|lang| {
        let path = dir.join("lang").join(format!("{}.json", lang.code()));
        let source = std::fs::read_to_string(&path).ok()?;
        Some(read_table(&source, "").unwrap_or_else(|error| panic!("{}: {error}", path.display())))
    });
    files.get(Lang::En).is_some().then_some(files)
}

/// The report for the keys used in `sources` (directories, searched whole)
/// and the `derived` ones against `own` files, and against the `shared` ones
/// for the keys under their prefix.
pub fn string_report(
    sources: &[std::path::PathBuf],
    own: Option<&Files>,
    shared: Option<(&str, &Files)>,
    derived: &[String],
) -> StringReport {
    let mut used = BTreeSet::new();
    for source in sources {
        used_keys(source, &mut used);
    }
    used.extend(derived.iter().cloned());
    let (none, empty) = (PerLang::new(|_| None), Table::new());
    let own = own.unwrap_or(&none);
    let mut report = StringReport::default();
    if own.get(Lang::En).is_some() {
        let absent = own.iter().filter(|(_, file)| file.is_none());
        report.missing.extend(absent.map(|(lang, _)| format!("lang/{}.json: no such file", lang.code())));
    }
    for key in &used {
        let files = match shared {
            Some((prefix, files)) if key.starts_with(prefix) => files,
            _ => own,
        };
        let english = files.get(Lang::En).as_ref().unwrap_or(&empty);
        let whole = english.contains_key(key);
        if !whole && !english.contains_key(&format!("{key}#other")) {
            report.missing_en.push(key.clone());
            continue;
        }
        let list = if is_doc(key) { &mut report.missing_docs } else { &mut report.missing };
        for (lang, file) in files.iter().filter(|(lang, _)| *lang != Lang::En) {
            // One that is not there at all has been said once.
            let Some(table) = file else { continue };
            list.extend(
                lacking(lang, table, key, !whole).into_iter().map(|key| format!("lang/{}.json: {key}", lang.code())),
            );
        }
    }
    let english = own.get(Lang::En).as_ref().map(names_by_key).unwrap_or_default();
    let mut bases: BTreeSet<&str> = BTreeSet::new();
    for (lang, table) in own.iter().filter_map(|(lang, file)| Some((lang, file.as_ref()?))) {
        bases.extend(table.keys().map(|key| base(key)));
        for (key, names) in names_by_key(table) {
            if english.get(&key).is_some_and(|english| *english != names) {
                report.mismatched.push(format!("lang/{}.json: {key}", lang.code()));
            }
        }
    }
    report.unused.extend(bases.into_iter().filter(|key| !used.contains(*key)).map(str::to_string));
    report
}

/// Every `tr!("…")` key in the `.rs` files under `dir`, test files and
/// comments left out.
fn used_keys(dir: &std::path::Path, keys: &mut BTreeSet<String>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    for entry in entries {
        let path = entry.unwrap_or_else(|error| panic!("{}: {error}", dir.display())).path();
        if path.is_dir() {
            used_keys(&path, keys);
            continue;
        }
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if !name.ends_with(".rs") || name.ends_with("tests.rs") || name == "testing.rs" {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        keys.extend(tr_keys(&source));
    }
}

/// The key of every `tr!("…")` in Rust source, outside `//` comments,
/// however rustfmt breaks the call over lines.
fn tr_keys(source: &str) -> Vec<String> {
    let code: Vec<&str> = source.lines().map(|line| line.split("//").next().unwrap_or_default()).collect();
    let code = code.join("\n");
    let mut keys = Vec::new();
    let mut rest = code.as_str();
    while let Some(at) = rest.find("tr!") {
        let before = rest[..at].chars().next_back();
        let after = rest[at + 3..].trim_start();
        rest = &rest[at + 3..];
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let Some(args) = after.strip_prefix('(') else { continue };
        let Some(literal) = args.trim_start().strip_prefix('"') else { continue };
        if let Some(end) = literal.find('"') {
            keys.push(literal[..end].to_string());
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::tr_keys;

    /// The scan finds a literal key wherever `tr!` is written, over lines too,
    /// and nothing in a comment or another macro.
    #[test]
    fn the_scan_finds_tr_keys_outside_comments() {
        let source = r#"
            let a = tr!("kermis.a", x = 1); let b = crate::tr!( "kermis.b" );
            // tr!("kermis.commented")
            let c = str!("kermis.not"); /// tr!("kermis.doc")
            let d = kermis_sdk::tr!
                ("kermis.d");
            let e = tr!(
                "kermis.e",
                name = 1,
            );
        "#;
        assert_eq!(tr_keys(source), ["kermis.a", "kermis.b", "kermis.d", "kermis.e"]);
    }
}
