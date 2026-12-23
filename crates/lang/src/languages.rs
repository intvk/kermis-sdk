//! The languages of the network, and those of the process, which are the same
//! but in a game built as a component: there the room says which there are.
//!
//! # Adding a language
//!
//! An entry in [`NETWORK`], and its file beside `en.json` in every `lang/`
//! folder of the workspace. The tests name the files that are not there yet
//! or lack a line; nothing else names a language. Entries are only added at
//! the end: `kermis_link` counts on English and Russian being there.

use std::sync::OnceLock;

use crate::plurals::Plurals;

/// A language, as whoever speaks it is told of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// Its code, as its files are named, and CLDR's plural rules: `"ru"`.
    pub code: &'static str,
    /// The locales of the client it is for, as Client Information carries
    /// them (`"ru_ru"`). Every locale that is nobody's reads English.
    pub locales: &'static [&'static str],
    /// CLDR's cardinal rules for it, each a form and its rule as CLDR writes
    /// them (`common/supplemental/plurals.xml`), *other* left out.
    pub plurals: &'static [(&'static str, &'static str)],
}

/// Every language the network speaks. English is the first: what a text
/// missing in another language falls back to.
pub const NETWORK: &[Language] = &[
    Language { code: "en", locales: &[], plurals: &[("one", "i = 1 and v = 0")] },
    Language {
        code: "ru",
        // Russian for Russian alone, not for its neighbours: the owner's
        // decision, 2026-12-06.
        locales: &["ru_ru"],
        plurals: &[
            ("one", "v = 0 and i % 10 = 1 and i % 100 != 11"),
            ("few", "v = 0 and i % 10 = 2..4 and i % 100 != 12..14"),
            ("many", "v = 0 and i % 10 = 0 or v = 0 and i % 10 = 5..9 or v = 0 and i % 100 = 11..14"),
        ],
    },
];

/// The most languages at once: what a [`Lang`](crate::Lang) can number.
const MOST: usize = 256;

/// A language as it is used.
pub(crate) struct Spoken {
    pub language: Language,
    pub plurals: Plurals,
}

static SPOKEN: OnceLock<Vec<Spoken>> = OnceLock::new();

fn read(languages: &[Language]) -> Vec<Spoken> {
    languages.iter().map(|&language| Spoken { language, plurals: Plurals::new(language.plurals) }).collect()
}

/// The languages of this process, in order.
pub(crate) fn spoken() -> &'static [Spoken] {
    SPOKEN.get_or_init(|| read(NETWORK))
}

/// Speak these languages, for as long as the process runs, in place of the
/// network's: for a component, whose room tells it, and for tests of a
/// language the network has not. An error if English is not the first, if
/// there are too many, or if some language has been read or spoken already.
#[doc(hidden)]
pub fn speak(languages: &[Language]) -> Result<(), String> {
    if languages.first().is_none_or(|language| language.code != "en") {
        return Err("the first language is not English".to_string());
    }
    if languages.len() > MOST {
        return Err(format!("{} languages, and {MOST} is the most", languages.len()));
    }
    SPOKEN.set(read(languages)).map_err(|_| "the languages are settled already".to_string())
}

/// Whether a language's file could be called this: a language of ISO 639 in
/// small letters, and a region or a script after a `_` (`pt_br`, `zh_hant`).
/// Whether there is such a language is not asked. The director holds the codes
/// the check tells it to the same form.
pub fn is_code(code: &str) -> bool {
    let (language, rest) = code.split_once('_').map_or((code, None), |(language, rest)| (language, Some(rest)));
    let small = |byte: u8| byte.is_ascii_lowercase();
    (2..=3).contains(&language.len())
        && language.bytes().all(small)
        && rest.is_none_or(|rest| (2..=4).contains(&rest.len()) && rest.bytes().all(small))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_a_language_and_perhaps_a_region() {
        for code in ["en", "ru", "tok", "pt_br", "zh_hant"] {
            assert!(is_code(code), "{code}");
        }
        for odd in ["", "e", "EN", "pt-br", "pt_", "_br", "engl", "pt_brasil", "pt_br_x", "p1", "../en", "en ", "ен"]
        {
            assert!(!is_code(odd), "{odd:?}");
        }
    }

    /// Two entries of one code or locale would leave one of them unread.
    #[test]
    fn every_language_of_the_network_is_one() {
        assert_eq!(NETWORK[0].code, "en");
        let mut said: Vec<&str> = NETWORK.iter().map(|language| language.code).collect();
        assert!(said.iter().all(|code| is_code(code)));
        said.extend(NETWORK.iter().flat_map(|language| language.locales));
        let all = said.len();
        said.sort_unstable();
        said.dedup();
        assert_eq!(said.len(), all);
        for locale in NETWORK.iter().flat_map(|language| language.locales) {
            assert!(crate::CLIENT_LANGUAGES.contains(locale), "the client has no {locale}");
        }
    }
}
