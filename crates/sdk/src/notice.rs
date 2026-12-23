//! [`Notice`]: news beside the game — who came or left, that
//! you are the host now — shown out of everybody's way.
//!
//! A player whose client loaded the server pack is shown a toast in the
//! corner: an icon and one short line, gone after five seconds. The client
//! writes a heading of its own over that line, which only a pack can take
//! away, so a player without the pack reads a full line of chat instead. `docs/spec-message-places.md` says which news
//! is a notice and what goes elsewhere.

use kermis_lang::Text;

use crate::PlayerId;
use crate::display::Color;
use crate::hud::text_width;
use crate::item::Item;
use crate::tr;

/// The widest a notice's short line may be, its [`NoticeSign`] included, in
/// pixels of the client's font: what a toast splits its text at (26.4.1
/// `AdvancementToast.extractRenderState`). A wider one is split in two,
/// which the client shows a second and a half late.
pub const MAX_NOTICE_WIDTH: u32 = 125;

/// Something that happened beside the game, for one player
/// ([`crate::Room::notice`]) or everybody ([`crate::Room::notice_all`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The picture beside the line.
    pub icon: NoticeIcon,
    /// A coloured sign before the line.
    pub sign: Option<NoticeSign>,
    /// The short line, at most [`MAX_NOTICE_WIDTH`] with its sign.
    pub line: Text,
    /// The whole line, for a player without the server pack: it says on its
    /// own what the icon and the sign say for the rest.
    pub without_pack: Text,
}

/// The picture beside a [`Notice`]'s line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeIcon {
    /// A player's head, who may be leaving in this very tick.
    Head(PlayerId),
    /// An item; its count is not drawn.
    Item(Item),
}

/// The sign before a [`Notice`]'s line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeSign {
    /// A green plus: somebody came.
    Plus,
    /// A red minus: somebody left.
    Minus,
}

impl NoticeSign {
    /// The sign with the space after it, as the line begins.
    pub fn text(self) -> &'static str {
        match self {
            NoticeSign::Plus => "+ ",
            NoticeSign::Minus => "- ",
        }
    }

    /// Its colour.
    pub fn color(self) -> Color {
        match self {
            NoticeSign::Plus => Color::Green,
            NoticeSign::Minus => Color::Red,
        }
    }
}

impl Notice {
    /// News with an icon: the short line, and the full one a player without
    /// the server pack reads in chat.
    pub fn new(icon: NoticeIcon, line: impl Into<Text>, without_pack: impl Into<Text>) -> Self {
        Self { icon, sign: None, line: line.into(), without_pack: without_pack.into() }
    }

    /// Somebody came or left, as `sign` says: their head and their name.
    pub(crate) fn passing(player: PlayerId, name: String, sign: NoticeSign, without_pack: Text) -> Self {
        Self { sign: Some(sign), ..Self::new(NoticeIcon::Head(player), name, without_pack) }
    }

    /// Somebody else put the reader on a team of `color`: now, or (`later`)
    /// from the next game.
    pub(crate) fn team(team: Text, color: Color, later: bool, without_pack: Text) -> Self {
        let line = if later {
            tr!("kermis.global.notice.team_next_game", team = team)
        } else {
            tr!("kermis.global.notice.team", team = team)
        };
        Self::new(NoticeIcon::Item(wool(color)), line, without_pack)
    }

    /// The reader is the room's host from now on: the room's own news, since
    /// it knows whom the crown passed from.
    pub fn host() -> Self {
        let line = tr!("kermis.global.notice.host");
        Self::new(NoticeIcon::Item(Item::new("minecraft:golden_helmet", 1)), line.clone(), line)
    }

    /// This notice with its texts rendered in one language, plain, as it
    /// crosses to the host.
    pub fn rendered(&self, render: impl Fn(&Text) -> String) -> Notice {
        Notice {
            line: Text::plain(render(&self.line)),
            without_pack: Text::plain(render(&self.without_pack)),
            ..self.clone()
        }
    }

    /// How wide the short line of a rendered notice is, its sign included;
    /// `None` with a character of no known width.
    pub(crate) fn width(&self) -> Option<u32> {
        let sign = self.sign.map_or(Some(0), |sign| text_width(sign.text(), false))?;
        Some(sign + text_width(self.line.as_str(), false)?)
    }
}

/// The wool that looks nearest a chat colour. Not the one of its name: wool is
/// darker than text, so the bright green of a name is lime wool.
fn wool(color: Color) -> Item {
    let name = match color {
        Color::Black => "minecraft:black_wool",
        Color::DarkBlue | Color::Blue => "minecraft:blue_wool",
        Color::DarkGreen => "minecraft:green_wool",
        Color::DarkAqua => "minecraft:cyan_wool",
        Color::DarkRed | Color::Red => "minecraft:red_wool",
        Color::DarkPurple => "minecraft:purple_wool",
        Color::Gold => "minecraft:orange_wool",
        Color::Gray => "minecraft:light_gray_wool",
        Color::DarkGray => "minecraft:gray_wool",
        Color::Green => "minecraft:lime_wool",
        Color::Aqua => "minecraft:light_blue_wool",
        Color::LightPurple => "minecraft:pink_wool",
        Color::Yellow => "minecraft:yellow_wool",
        Color::White => "minecraft:white_wool",
    };
    Item::new(name, 1)
}

#[cfg(test)]
#[path = "notice_tests.rs"]
mod tests;
