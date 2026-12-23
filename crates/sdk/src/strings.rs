//! The SDK's own strings, its and the room's lines, and a game's beside them.

use std::sync::{LazyLock, OnceLock};

use kermis_lang::{Lang, Language, Strings};

/// The prefix of every key of the SDK's own files.
pub const CORE_PREFIX: &str = "kermis.global.";

/// The prefix of a game's keys, before its id.
pub const GAME_PREFIX: &str = "kermis.game.";

/// The SDK's own string files, as they were when it was compiled. In a
/// component English alone: the room gives it its own files, in every
/// language, and this is left for a line they have no more.
#[cfg(not(target_arch = "wasm32"))]
const COMPILED: &[(&str, &str)] = kermis_lang::lang_files!();
#[cfg(target_arch = "wasm32")]
const COMPILED: &[(&str, &str)] = &[("en", include_str!("../lang/en.json"))];

/// The files of the SDK's strings that came from elsewhere ([`speak`]).
static GIVEN: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();

static CORE: LazyLock<Strings> = LazyLock::new(|| {
    let given = GIVEN.get().map_or(&[][..], Vec::as_slice);
    let strings = Strings::new(CORE_PREFIX, COMPILED).and_then(|strings| strings.renewed(CORE_PREFIX, given));
    strings.unwrap_or_else(|error| panic!("the SDK's {error}"))
});

/// The SDK's own strings, alone: what the room renders its own lines with.
/// What is noted for the log is noted here, and not in the next one's.
///
/// # Panics
///
/// If the SDK's own files do not read, which its tests rule out.
pub fn core_strings() -> Strings {
    CORE.share()
}

/// The SDK's own file in a language, for a component to have: its own is as
/// old as it is, and knows only the languages of then.
pub fn core_file(lang: Lang) -> Option<&'static str> {
    let given = GIVEN.get().into_iter().flatten().chain(COMPILED);
    given.into_iter().find(|(code, _)| *code == lang.code()).map(|(_, file)| *file)
}

/// Speak these languages in this process ([`kermis_lang::speak`]), and show
/// the SDK's own lines as these files have them, by the codes of their
/// languages: what a component does as its room tells it, and a test that
/// tries a language the network has not. Before anything is said, or it is
/// an error.
pub fn speak(languages: &[Language], core: Vec<(&'static str, &'static str)>) -> Result<(), String> {
    kermis_lang::speak(languages)?;
    GIVEN.set(core).map_err(|_| "the SDK's files are settled already".to_string())
}

/// The SDK's strings and a game's: `id` is the game's id, `files` its
/// string files by the code of their language. Any problem — a file that does
/// not read, a key outside `kermis.game.<id>.`, files and no id — is the
/// reason the room refuses to open.
pub(crate) fn with_game(id: Option<&str>, files: &[(&str, &str)]) -> Result<Strings, String> {
    if files.is_empty() {
        return Ok(core_strings());
    }
    let Some(id) = id else {
        return Err("the game ships string files but declares no id (GameSetup::id)".to_string());
    };
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err(format!("game id {id:?}: not [a-z0-9_], at least one character"));
    }
    core_strings().and(&format!("{GAME_PREFIX}{id}."), files)
}

/// The SDK's own files, read, for the checks of keys against them.
#[cfg(any(test, feature = "testing"))]
pub(crate) fn core_tables() -> kermis_lang::check::Files {
    let read = |file| kermis_lang::read_table(file, CORE_PREFIX).expect("the SDK's own files read");
    kermis_lang::PerLang::new(|lang| core_file(lang).map(read))
}

#[cfg(test)]
#[path = "strings_tests.rs"]
mod tests;
