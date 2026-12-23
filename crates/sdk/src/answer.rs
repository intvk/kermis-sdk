//! [`Answer`]: what the platform itself says in chat — to a command, to a
//! `/start` it checked, that a game was started — as against what players
//! write and what a game says. The host puts a [`Mark`] before it, so it is
//! found among the rest and its kind is seen before it is read
//! (`docs/spec-chat-marks.md`).
//!
//! An answer crosses rendered, as every word does, but in pieces: a player's
//! name in it ([`crate::Arg::name`]) is a [`crate::Span`] of its own, which the host
//! gives the colour of names. Finding the name again in the finished line
//! would find the word "Red" of a player called Red.

use kermis_lang::Line;

use crate::display::Color;

/// What kind of answer a line is: the sign before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Somebody waits for the reader's yes or no.
    Asks,
    /// What the reader asked for has happened, or is on its way.
    Done,
    /// Refused, failed, no such thing.
    No,
    /// Something is about to happen, or may start but should be looked at.
    Warning,
    /// Lists, how to write a command, news with nothing to do.
    Info,
}

impl Mark {
    /// Every mark there is.
    pub const ALL: [Mark; 5] = [Mark::Asks, Mark::Done, Mark::No, Mark::Warning, Mark::Info];

    /// The sign with the space after it, as a line begins for a player
    /// without the server pack; one with it sees a picture in chat.
    pub const fn sign(self) -> &'static str {
        match self {
            Mark::Asks => "\u{2709} ",
            Mark::Done => "\u{2714} ",
            Mark::No => "\u{2718} ",
            Mark::Warning => "\u{26a0} ",
            Mark::Info => "\u{2022} ",
        }
    }

    /// The sign's colour.
    pub const fn color(self) -> Color {
        match self {
            Mark::Asks => Color::Aqua,
            Mark::Done => Color::Green,
            Mark::No => Color::Red,
            Mark::Warning => Color::Yellow,
            Mark::Info => Color::Gray,
        }
    }
}

/// The platform's own words in chat, rendered for whoever reads them: see
/// [`crate::Host::answer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// What kind of answer it is, shown before its first line only.
    pub mark: Mark,
    /// Its lines, each a chat message.
    pub lines: Vec<Line>,
}

impl Answer {
    /// An answer of some lines.
    pub(crate) fn new(mark: Mark, lines: impl IntoIterator<Item = impl Into<Line>>) -> Self {
        Self { mark, lines: lines.into_iter().map(Into::into).collect() }
    }
}

/// The most of a player's own words an answer says back, in characters: longer
/// than any setting's key or command's name, and short enough that what the
/// answer says after them is not cut at the host's limit.
const MAX_TYPED_CHARS: usize = 32;

/// What a player typed, as an answer says it back: a long one cut, with an
/// ellipsis for the rest.
pub fn typed(words: &str) -> String {
    match words.char_indices().nth(MAX_TYPED_CHARS) {
        Some((cut, _)) => format!("{}…", &words[..cut]),
        None => words.to_string(),
    }
}
