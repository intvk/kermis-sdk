//! HUD lines: text that may carry the server pack's pictures — icons, a
//! panel behind the text — and exact pixel gaps.
//!
//! A game says what it wants in plain data ([`HudLine`]), and the host draws
//! it per player: with the pack's font for a player whose client loaded the
//! room's resource pack, and as plain text for one who declined it, whose
//! download failed, or who was never offered one (a room started without a
//! pack). Text parts read the same either way; an icon becomes a symbol of
//! the client's own font, a gap a few spaces, a panel nothing. So a game
//! never asks who has the pack, and a line made only of text is exactly the
//! plain text it always was. A line that should read differently without
//! the pack carries the line to show instead ([`HudLine::or_without_pack`]).
//!
//! A line may also show a player's face ([`HudPart::Face`]): the client's
//! own text draws it, so it reads the same with the pack and without.
//!
//! Where a line shows: the action bar ([`crate::Room::actionbar_hud`]),
//! at one of a few heights ([`HudHeight`]), a boss bar's title
//! ([`crate::Bossbar::title`]), which shows where boss bars show, and a
//! sidebar's lines ([`crate::Sidebar`]).

use crate::PlayerId;
use crate::display::Color;
use crate::font_width::{RUNS, UNKNOWN};

/// How far a character moves the line on in the client's default font, in
/// pixels (a pixel of the pack's pictures is the same pixel), or `None` where
/// that cannot be said: a character the font has no glyph for (the client
/// draws a box), one outside the Basic Multilingual Plane, a control
/// character, or `§`, which the client reads as the start of a formatting
/// code and draws nothing for.
///
/// The widths are read out of the 26.3 client by `tools/gen_font_widths.py`.
pub fn glyph_advance(c: char) -> Option<u32> {
    if c.is_control() || c == '\u{a7}' {
        return None;
    }
    let c = u16::try_from(u32::from(c)).ok()?;
    // The first run starts at 0, so at least one run starts at or before `c`.
    let run = RUNS.partition_point(|&(first, _)| first <= c) - 1;
    match RUNS[run].1 {
        UNKNOWN => None,
        advance => Some(u32::from(advance)),
    }
}

/// How many pixels a piece of text moves the line on in the client's default
/// font, for laying out a panel behind it exactly as wide as the text; bold
/// text is one pixel wider per character. `None` if any character has no
/// known width ([`glyph_advance`] says which), so a game never builds a
/// layout on a guess: a panel a pixel off shifts everything after it.
///
/// The text's shadow, one pixel to the right, is not counted: the client
/// does not move the pen for it.
///
/// ```
/// # use kermis_sdk::text_width;
/// assert_eq!(text_width("Round", false), Some(30));
/// assert_eq!(text_width("Round", true), Some(35));
/// ```
pub fn text_width(text: &str, bold: bool) -> Option<u32> {
    text.chars().try_fold(0, |width, c| Some(width + glyph_advance(c)? + u32::from(bold)))
}

/// A picture from the server pack, drawn in a line of text: nine pixels
/// square, ten wide with the gap after it, standing on the line like a
/// capital letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// A clock face. Without the pack: `⌚`.
    Clock,
    /// A red heart. Without the pack: a red `❤`.
    Heart,
    /// A gold star. Without the pack: a yellow `★`.
    Star,
    /// A gold coin. Without the pack: a gold `⛃`.
    Coin,
    /// [`Icon::Heart`] in greys, empty: a life lost. Without the pack: a
    /// dark grey `❤`.
    EmptyHeart,
    /// A gold crown with two red gems: a winner. Without the pack: a gold
    /// `♛` (Unifont's, half as wide as the other symbols).
    Crown,
}

impl Icon {
    /// Every icon, for a host that must have a picture for each.
    pub const ALL: [Icon; 6] = [Icon::Clock, Icon::Heart, Icon::Star, Icon::Coin, Icon::EmptyHeart, Icon::Crown];

    /// How far an icon moves the line on, in pixels, for a game laying out
    /// a panel: its nine columns and the gap after it.
    pub const ADVANCE: i32 = 10;
}

/// A big picture from the server pack, shown as a title in place of its
/// text ([`crate::Title::banner`]): centred where the title's letters stand,
/// a little above the middle of the screen. A player without the pack sees
/// the title's own text instead, so a game gives the title the words the
/// picture says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Banner {
    /// "VS" in big gold letters with a dark outline: two sides about to
    /// meet. Its text without the pack is a bold "VS".
    Versus,
}

impl Banner {
    /// Every banner, for a host that must have a picture for each.
    pub const ALL: [Banner; 1] = [Banner::Versus];
}

/// One piece of a [`HudLine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HudPart {
    /// Text in the client's own font, in a colour or the default white.
    Text {
        /// What it says.
        text: String,
        /// Its colour; `None` for the default.
        color: Option<Color>,
    },
    /// A picture.
    Icon(Icon),
    /// Move on this many pixels, or back with a negative number, drawing
    /// nothing. Without the pack, a positive gap is a space for every four
    /// pixels (the default font's space), rounded; a negative one is
    /// nothing.
    Gap(i32),
    /// A panel this many pixels wide, drawn from where the line has got to;
    /// the line then goes on from the panel's left edge, so what follows is
    /// drawn over it. Without the pack it is nothing.
    Panel(u16),
    /// A gold ribbon whose band is this many pixels wide, drawn from where
    /// the line has got to, its folded ends hanging out past both sides of
    /// the band and below it; the line then goes on from the band's left
    /// edge, as after a panel. A winner's banner in a boss bar's title: the
    /// band holds a line of text, its descenders and shadow, and a face or
    /// an icon, with its outline and a lit row above and a shaded row and
    /// its outline below; the ends reach three rows below it, into the
    /// strip the bar leaves empty when the game's pack hides it. The ends
    /// stick out as far on either side, so a line centred by its width
    /// still has the whole ribbon centred. Without the pack it is nothing.
    Ribbon(u16),
    /// A player's face, 8 pixels square, standing on the line as an icon
    /// does, with the hat layer: the client's own text draws it from the
    /// player's skin, so it is the same with the pack and without. A player
    /// who has left, or has no skin of their own, shows the plain skin's
    /// face. In a line lower than the action bar ([`HudHeight`]) it stays
    /// where the action bar is, as Unifont's letters do.
    Face {
        /// Whose face.
        player: PlayerId,
        /// A tint over it, as text is coloured; `None` for none.
        color: Option<Color>,
    },
}

/// How far a face moves the line on, in pixels: eight, with no gap after
/// it (26.3 `PlayerGlyphProvider.GLYPH_INFO` is `GlyphInfo.simple(8)`).
pub const FACE_ADVANCE: i32 = 8;

/// How high on the screen an action bar line stands. The client shows the
/// action bar in one place only; a line at another height is drawn there in
/// copies of the fonts that draw every row lower, so it is only seen lower
/// by a player whose client loaded the pack.
///
/// - Without the pack the line is plain text where the client puts the
///   action bar, whatever the height: nothing in the client's own fonts
///   draws lower.
/// - Letters the client's default font has no picture of draw from its
///   Unifont fallback (Chinese, Japanese, most symbols), which cannot be
///   lowered: in a lowered line they stay where the action bar is. Latin,
///   Cyrillic and Greek letters, digits and punctuation all go down with
///   the line.
/// - A boss bar's title has no height: it shows on its bar, and a title's
///   height is ignored, with a warning in the room's log.
///
/// There is one action bar: a line at one height replaces the line at any
/// other, as any action bar line replaces the one before it. The client
/// still centres it across the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HudHeight {
    /// Where the client puts the action bar: a little above the hotbar,
    /// higher than the hearts and food.
    #[default]
    ActionBar,
    /// On the row of hearts and food, over them: an icon stands exactly on
    /// a heart. For a game that hides them.
    Hearts,
    /// In the middle of the hotbar's strip at the bottom of the screen,
    /// over the hotbar: for a game that hides it.
    Hotbar,
}

impl HudHeight {
    /// Every height, for a host that must have fonts for each.
    pub const ALL: [HudHeight; 3] = [HudHeight::ActionBar, HudHeight::Hearts, HudHeight::Hotbar];
}

/// A line of HUD text: pieces drawn one after another, left to right.
///
/// ```
/// # use kermis_sdk::{HudHeight, HudLine, Icon};
/// let timer = HudLine::new().icon(Icon::Clock).gap(3).text("4:59");
/// let low = HudLine::new().text("Round 1/3").at(HudHeight::Hotbar);
/// let banner = HudLine::new().ribbon(60).gap(4).icon(Icon::Crown).text(" Alice").or_without_pack("Alice wins");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HudLine {
    /// The pieces, in order.
    pub parts: Vec<HudPart>,
    /// How high it stands in the action bar; a boss bar's title ignores it.
    pub height: HudHeight,
    /// What a player without the pack sees in its place, drawn as any line
    /// is without the pack; `None` for this line's own parts so drawn.
    pub without_pack: Option<Box<HudLine>>,
}

impl HudLine {
    /// An empty line.
    pub fn new() -> Self {
        Self::default()
    }

    /// Then text in the default colour.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.parts.push(HudPart::Text { text: text.into(), color: None });
        self
    }

    /// Then text in a colour.
    pub fn colored(mut self, text: impl Into<String>, color: Color) -> Self {
        self.parts.push(HudPart::Text { text: text.into(), color: Some(color) });
        self
    }

    /// Then an icon.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.parts.push(HudPart::Icon(icon));
        self
    }

    /// Then a player's face ([`HudPart::Face`]).
    pub fn face(mut self, player: PlayerId) -> Self {
        self.parts.push(HudPart::Face { player, color: None });
        self
    }

    /// Then a player's face tinted with a colour, as text is coloured: a
    /// grey face for a player who is out, say.
    pub fn tinted_face(mut self, player: PlayerId, color: Color) -> Self {
        self.parts.push(HudPart::Face { player, color: Some(color) });
        self
    }

    /// Then a gap of `px` pixels; negative moves back.
    pub fn gap(mut self, px: i32) -> Self {
        self.parts.push(HudPart::Gap(px));
        self
    }

    /// The line at another height in the action bar ([`HudHeight`] says
    /// what that means without the pack and in a boss bar's title).
    pub fn at(mut self, height: HudHeight) -> Self {
        self.height = height;
        self
    }

    /// Then every part of another line, for a line built from pieces: a
    /// panel measured from the line that goes on it, then that line. The
    /// line keeps its own height; the other's is dropped.
    pub fn then(mut self, other: HudLine) -> Self {
        self.parts.extend(other.parts);
        self
    }

    /// Then a panel `width` pixels wide, behind whatever comes after it.
    pub fn panel(mut self, width: u16) -> Self {
        self.parts.push(HudPart::Panel(width));
        self
    }

    /// Then a ribbon ([`HudPart::Ribbon`]) whose band is `width` pixels
    /// wide, behind whatever comes after it.
    pub fn ribbon(mut self, width: u16) -> Self {
        self.parts.push(HudPart::Ribbon(width));
        self
    }

    /// The line a player without the pack sees in this one's place: a
    /// picture-made line, say, that should read as a sentence in plain
    /// text. Its own height is dropped, and its own line for players
    /// without the pack: it is that line.
    pub fn or_without_pack(mut self, plain: impl Into<HudLine>) -> Self {
        let plain = plain.into();
        self.without_pack = Some(Box::new(HudLine { parts: plain.parts, ..HudLine::default() }));
        self
    }

    /// How many pixels the line moves the pen on, in the client's default
    /// font: text by [`text_width`], an icon by [`Icon::ADVANCE`], a face by
    /// [`FACE_ADVANCE`], a gap by its pixels (a negative one takes away), a
    /// panel or a ribbon nothing. This is what
    /// a client that centres the line uses, so a panel made this wide, put
    /// first in the line, is centred with it. `None` if some text has a
    /// character of unknown width.
    ///
    /// Without the pack a line is drawn in spaces and symbols, not these
    /// pixels, so the width says how it looks with the pack only; a line
    /// for players without it ([`HudLine::or_without_pack`]) is not read.
    pub fn width(&self) -> Option<i32> {
        self.parts.iter().try_fold(0i32, |width, part| {
            Some(
                width
                    + match part {
                        HudPart::Text { text, .. } => i32::try_from(text_width(text, false)?).ok()?,
                        HudPart::Icon(_) => Icon::ADVANCE,
                        HudPart::Face { .. } => FACE_ADVANCE,
                        HudPart::Gap(px) => *px,
                        HudPart::Panel(_) | HudPart::Ribbon(_) => 0,
                    },
            )
        })
    }

    /// The line's text parts run together: what it says without its
    /// pictures, for logs and tests. Its own parts: a line for players
    /// without the pack ([`HudLine::or_without_pack`]) has its own.
    pub fn plain(&self) -> String {
        self.parts
            .iter()
            .filter_map(|part| match part {
                HudPart::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }
}

impl From<&str> for HudLine {
    fn from(text: &str) -> Self {
        HudLine::new().text(text)
    }
}

impl From<String> for HudLine {
    fn from(text: String) -> Self {
        HudLine::new().text(text)
    }
}

impl From<&String> for HudLine {
    fn from(text: &String) -> Self {
        HudLine::new().text(text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each expected width below was read by eye from the glyph's pixels in the
    /// 26.3 jar (`ascii.png`, `nonlatin_european.png`, `accented.png`) or, for the
    /// coin Unifont draws, from its hex rows: the rightmost lit column plus
    /// one, then the client's rule for the font (`width + 1` for the bitmap
    /// fonts, `width / 2 + 1` for Unifont).
    #[test]
    fn widths_match_the_glyphs_in_the_client() {
        // "Round": R, o, u, n, d are five columns wide, each a pixel more.
        assert_eq!(text_width("Round", false), Some(30));
        // The space provider says 4.
        assert_eq!(text_width(" ", false), Some(4));
        // `i` is one column, `l` two (its foot), `W` five.
        assert_eq!(text_width("i", false), Some(2));
        assert_eq!(text_width("l", false), Some(3));
        assert_eq!(text_width("W", false), Some(6));
        // Cyrillic: М, и, р five columns each; Ж seven; д six.
        assert_eq!(text_width("Мир", false), Some(18));
        assert_eq!(text_width("Ж", false), Some(8));
        assert_eq!(text_width("д", false), Some(7));
        // The HUD's fallback symbols: the clock, the heart and the star are
        // bitmap glyphs seven columns wide; the coin is not in the bitmaps, so
        // it is Unifont's, fourteen columns (14 / 2 + 1).
        assert_eq!(text_width("\u{231A}", false), Some(8));
        assert_eq!(text_width("\u{2764}", false), Some(8));
        assert_eq!(text_width("\u{2605}", false), Some(8));
        assert_eq!(text_width("\u{26C3}", false), Some(8));
        // `й` is in `accented.png`, a 9 by 12 cell drawn at height 12: five
        // columns, so 5 + 1.
        assert_eq!(text_width("й", false), Some(6));
        assert_eq!(text_width("", false), Some(0));
    }

    #[test]
    fn bold_is_a_pixel_more_per_character() {
        assert_eq!(text_width("Round", true), Some(35));
        assert_eq!(text_width(" ", true), Some(5));
        assert_eq!(text_width("Мир", true), Some(21));
        assert_eq!(text_width("", true), Some(0));
    }

    #[test]
    fn what_has_no_width_has_none() {
        // A control character, a formatting-code start, a private-use
        // codepoint no font covers, and a codepoint beyond the plane.
        assert_eq!(text_width("a\n", false), None);
        assert_eq!(text_width("\u{a7}a", false), None);
        assert_eq!(text_width("a\u{E000}", false), None);
        assert_eq!(glyph_advance('\u{1F600}'), None);
        assert_eq!(glyph_advance('a'), Some(6));
    }

    #[test]
    fn a_line_is_as_wide_as_it_moves_the_pen() {
        let line = HudLine::new().panel(99).ribbon(80).gap(5).icon(Icon::Star).gap(3).text("Round").gap(-2);
        assert_eq!(line.width(), Some(5 + Icon::ADVANCE + 3 + 30 - 2));
        let face = HudLine::new().face(PlayerId::from_raw(1)).gap(3).text("Round");
        assert_eq!(face.width(), Some(FACE_ADVANCE + 3 + 30));
        assert_eq!(face.plain(), "Round", "a face is a picture, not text");
        assert_eq!(HudLine::new().width(), Some(0));
        assert_eq!(HudLine::new().text("a\n").width(), None);
    }

    /// A line for players without the pack stands beside the line, which
    /// keeps its own parts, width and height; it is a plain line of its
    /// own, with no height and no fallback of its own.
    #[test]
    fn a_line_may_say_what_players_without_the_pack_see() {
        let fallback = HudLine::from("Alice wins").at(HudHeight::Hotbar).or_without_pack("never");
        let line = HudLine::new().ribbon(40).icon(Icon::Crown).text("Alice").at(HudHeight::Hearts);
        let line = line.or_without_pack(fallback);
        assert_eq!(line.plain(), "Alice");
        assert_eq!(line.width(), Some(Icon::ADVANCE + text_width("Alice", false).unwrap() as i32));
        assert_eq!(line.height, HudHeight::Hearts);
        let plain = line.without_pack.as_deref().expect("a line without the pack");
        assert_eq!(plain, &HudLine::from("Alice wins"));
        assert_eq!(HudLine::from("x").without_pack, None, "none unless asked");
    }
}
