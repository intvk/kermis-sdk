//! [`CountdownStyle`]: how the numbers of a [`crate::Script`]'s countdowns
//! show (plan §4.6).
//!
//! The host draws each number for each player as their client can
//! ([`crate::Host::countdown`]). With the room's pack every style but
//! [`CountdownStyle::Plain`] is the pack's own digits, tinted with the
//! number's colour (1 green, 2 yellow, 3 and up red), animated by the host
//! one frame a tick as each number comes in; then it stands until the next.
//! Without the pack it is the number as a bold title in the same colour,
//! once, with no animation. A number with no picture (0, or past 9) is that
//! title for everybody.
//!
//! What follows "1" is the game's own: a "GO!" is a title the Script shows
//! after its countdown, as it always was, and it replaces the number at
//! once in every style.

use std::fmt;

/// How each number of a countdown shows: see the module documentation.
/// The style is the Script's ([`crate::Script::countdown_style`]), for its
/// countdowns and its intro's alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CountdownStyle {
    /// The number as a title, the same for every client, as the SDK always
    /// showed it: white, over an empty subtitle; over an intro's screen,
    /// bold and gold.
    Plain,
    /// The number comes in from the right and settles in the middle; the
    /// one before it leaves to the left as it comes, both over a third of a
    /// second. The default (the owner's pick after playing all three): the
    /// numbers move on as the seconds do.
    #[default]
    Slide,
    /// The number before it turns about its upright axis until it is edge
    /// on, and the new one turns on from there: a card flipped over,
    /// darker as it turns away. The first number of a countdown only turns
    /// on.
    Flip,
    /// The number lands big, shrinks a little past its size and settles: a
    /// fifth of a second.
    Punch,
}

impl CountdownStyle {
    /// Every style, in the order a game lists them.
    pub const ALL: [CountdownStyle; 4] =
        [CountdownStyle::Slide, CountdownStyle::Flip, CountdownStyle::Punch, CountdownStyle::Plain];

    /// Its name in lower case, as a command would take it.
    pub const fn name(self) -> &'static str {
        match self {
            CountdownStyle::Plain => "plain",
            CountdownStyle::Slide => "slide",
            CountdownStyle::Flip => "flip",
            CountdownStyle::Punch => "punch",
        }
    }

    /// Its id where a constant needs it, as [`choice!`](crate::choice)
    /// writes for its enums: a setting's `when` in
    /// [`settings!`](crate::settings).
    #[doc(hidden)]
    pub const fn __id(self) -> &'static str {
        self.name()
    }

    /// The style a name means, in any case; `None` for no style.
    pub fn named(name: &str) -> Option<CountdownStyle> {
        Self::ALL.into_iter().find(|style| style.name().eq_ignore_ascii_case(name))
    }
}

impl fmt::Display for CountdownStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl crate::settings::Choice for CountdownStyle {
    const IDS: &'static [&'static str] = &["slide", "flip", "punch", "plain"];

    fn id(self) -> &'static str {
        self.name()
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.name() == id)
    }
}
