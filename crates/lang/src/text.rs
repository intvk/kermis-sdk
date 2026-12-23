//! [`Text`]: words for players, as a key into the string files and the
//! values that fill its placeholders, rendered for each player in their
//! language ([`crate::Lang`]). [`tr!`](crate::tr) makes one.
//!
//! A text is a key, never a sentence: `tr!("kermis.game.spleef.round.won",
//! name = name, round = 2)` names the line in every language's string
//! file, and `name` and `round` fill its `{name}` and `{round}`
//! (`strings.rs` says how a file is written and read). The key is a string
//! literal, so every key the code uses can be found in its source:
//! `check_strings` does that and compares them with the
//! files.
//!
//! Words that are not to be translated — a player's name, a number, the
//! output of an owner's debugging command — make a plain text, which reads
//! the same in every language: `&str` and `String` convert into one.

use std::borrow::Cow;

use crate::lang::{Lang, PerLang};

/// A key into the string files with the values for its placeholders, or a
/// plain text that reads the same in every language. See the module docs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    body: Body,
    args: Vec<(&'static str, Arg)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Body {
    /// A key into the string files: a literal from [`tr!`](crate::tr), or
    /// one the SDK derives from a game's declarations (a setting's label).
    Key(Cow<'static, str>),
    /// Words that read the same in every language.
    Plain(Cow<'static, str>),
    /// Words that come in every language from elsewhere than the string
    /// files.
    PerLang(PerLang<String>),
}

/// A value that fills a placeholder of a [`Text`]: words, or a number. The
/// placeholder named `count` also picks the plural form (see `strings.rs`).
#[derive(Debug, Clone)]
pub enum Arg {
    /// Words, put in as they are.
    Str(String),
    /// A whole number.
    Int(i64),
    /// A number with a fraction, written as Rust writes an `f64` (`1.5`,
    /// `2`). The same in every language: a Russian `1,5` is not worth a
    /// rule of its own yet.
    Num(f64),
    /// Another text, rendered in the same language: a name that is itself
    /// a key, such as a stand-in for a player who has left.
    Text(Box<Text>),
    /// Players' names, `, ` between two ([`Arg::name`]): words anywhere, and
    /// in an `Answer` in the colour of names.
    Names(Vec<String>),
}

impl Arg {
    /// A player's name.
    pub fn name(name: impl Into<String>) -> Self {
        Arg::Names(vec![name.into()])
    }
}

impl PartialEq for Arg {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Arg::Str(a), Arg::Str(b)) => a == b,
            (Arg::Int(a), Arg::Int(b)) => a == b,
            // By the bits, so that a text equals itself even holding NaN.
            (Arg::Num(a), Arg::Num(b)) => a.to_bits() == b.to_bits(),
            (Arg::Text(a), Arg::Text(b)) => a == b,
            (Arg::Names(a), Arg::Names(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Arg {}

impl Text {
    /// A text by its key: what [`tr!`](crate::tr) makes. Games write
    /// `tr!`, whose key must be a literal.
    #[doc(hidden)]
    pub fn __key(key: &'static str) -> Self {
        Self { body: Body::Key(Cow::Borrowed(key)), args: Vec::new() }
    }

    /// A text by a key the SDK derives at run time from what a game
    /// declared (`kermis.game.<id>.setting.<key>`, `settings.rs`): never
    /// written in a game's code, so the open check, not the source scan,
    /// makes sure the files have it.
    #[doc(hidden)]
    pub fn derived(key: String) -> Self {
        Self { body: Body::Key(Cow::Owned(key)), args: Vec::new() }
    }

    /// Words that read the same in every language: a name, a number, what
    /// an owner's debugging command answers. Anything a player is meant to
    /// read in their own language is a key ([`tr!`](crate::tr)) instead.
    pub fn plain(words: impl Into<Cow<'static, str>>) -> Self {
        Self { body: Body::Plain(words.into()), args: Vec::new() }
    }

    /// Words the host brought in every language: another game's title,
    /// which this game's string files cannot have.
    #[doc(hidden)]
    pub fn per_lang(words: PerLang<String>) -> Self {
        Self { body: Body::PerLang(words), args: Vec::new() }
    }

    /// With a value for the placeholder `{name}`: what [`tr!`](crate::tr)'s
    /// `name = value` does. A plain text has no placeholders and ignores it.
    pub fn arg(mut self, name: &'static str, value: impl Into<Arg>) -> Self {
        self.args.retain(|(known, _)| *known != name);
        self.args.push((name, value.into()));
        self
    }

    /// The key, for a text made by [`tr!`](crate::tr).
    pub fn key(&self) -> Option<&str> {
        match &self.body {
            Body::Key(key) => Some(key),
            Body::Plain(_) | Body::PerLang(_) => None,
        }
    }

    /// The words of a text that has no key, in a language.
    pub(crate) fn words(&self, lang: Lang) -> &str {
        match &self.body {
            Body::PerLang(words) => words.get(lang),
            _ => self.as_str(),
        }
    }

    /// The words of a plain text, as the host is handed them: the SDK
    /// renders every keyed text before it crosses (`Host`), so on
    /// the host's side this is the text to show. For a keyed text, its key.
    pub fn as_str(&self) -> &str {
        match &self.body {
            Body::Key(key) => key,
            Body::Plain(words) => words,
            Body::PerLang(words) => words.get(Lang::En),
        }
    }

    /// Whether this is the empty plain text.
    pub fn is_empty(&self) -> bool {
        matches!(&self.body, Body::Plain(words) if words.is_empty())
    }

    /// The value given for a placeholder.
    pub(crate) fn arg_value(&self, name: &str) -> Option<&Arg> {
        self.args.iter().find(|(known, _)| *known == name).map(|(_, value)| value)
    }
}

impl Default for Text {
    /// The empty plain text.
    fn default() -> Self {
        Text::plain("")
    }
}

impl From<&str> for Text {
    fn from(words: &str) -> Self {
        Text::plain(words.to_string())
    }
}

impl From<String> for Text {
    fn from(words: String) -> Self {
        Text::plain(words)
    }
}

impl From<&String> for Text {
    fn from(words: &String) -> Self {
        Text::plain(words.clone())
    }
}

impl From<&Text> for Text {
    fn from(text: &Text) -> Self {
        text.clone()
    }
}

impl From<&str> for Arg {
    fn from(words: &str) -> Self {
        Arg::Str(words.to_string())
    }
}

impl From<String> for Arg {
    fn from(words: String) -> Self {
        Arg::Str(words)
    }
}

impl From<&String> for Arg {
    fn from(words: &String) -> Self {
        Arg::Str(words.clone())
    }
}

macro_rules! int_arg {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg {
            fn from(number: $t) -> Self {
                Arg::Int(i64::from(number))
            }
        }
    )*};
}
int_arg!(i8, i16, i32, i64, u8, u16, u32);

impl From<u64> for Arg {
    /// Past `i64::MAX`, `i64::MAX`: no count a game shows gets there.
    fn from(number: u64) -> Self {
        Arg::Int(i64::try_from(number).unwrap_or(i64::MAX))
    }
}

impl From<usize> for Arg {
    /// Past `i64::MAX`, `i64::MAX`.
    fn from(number: usize) -> Self {
        Arg::Int(i64::try_from(number).unwrap_or(i64::MAX))
    }
}

impl From<f32> for Arg {
    fn from(number: f32) -> Self {
        Arg::Num(f64::from(number))
    }
}

impl From<f64> for Arg {
    fn from(number: f64) -> Self {
        Arg::Num(number)
    }
}

impl From<Text> for Arg {
    /// A plain text is its words; a keyed one is rendered with the text it
    /// fills.
    fn from(text: Text) -> Self {
        match text.body {
            Body::Plain(words) if text.args.is_empty() => Arg::Str(words.into_owned()),
            _ => Arg::Text(Box::new(text)),
        }
    }
}

/// A [`Text`] by its key, with values for its placeholders:
/// `tr!("kermis.game.spleef.round.won", name = name, round = 2)`.
///
/// The key must be a string literal, so that every key the code uses is in
/// its source for `check_strings` to find. A key is
/// `kermis.global.…` for the SDK's and the room's own strings and
/// `kermis.game.<id>.…` for a game's (`GameSetup::strings`); a
/// game may use the SDK's. The value named `count` picks the plural form
/// of a key written in forms (`strings.rs`).
///
/// ```
/// # use kermis_lang::tr;
/// let text = tr!("kermis.global.ending.wins", name = "Alice");
/// assert_eq!(text.key(), Some("kermis.global.ending.wins"));
/// ```
#[macro_export]
macro_rules! tr {
    ($key:literal $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::Text::__key($key)$(.arg(stringify!($name), $value))*
    };
}
