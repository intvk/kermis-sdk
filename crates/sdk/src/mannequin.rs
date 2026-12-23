//! Mannequins and the camera: figures a game stands in the world, and a
//! player's view moved out of their own eyes.
//!
//! A **mannequin** ([`Mannequin`]) is a figure shaped like a player that
//! nobody controls: it wears a player's skin or a plain one, stands where
//! the game puts it, turned the way the game turns it, with a name over its
//! head and a line under the name if the game gives them. Everybody sees
//! it, a player who joins later too. It does nothing by itself: it does not
//! fall, walk, take hits or get pushed. A lobby could show last match's
//! winners as statues.
//!
//! The **camera** ([`Camera`]) puts one player's view somewhere else: into
//! a mannequin's eyes, or at a fixed point looking a fixed way with nothing
//! to be seen there. While it is away the player cannot move or act: their
//! client sends no movement, and the host ignores their attacks, swings and
//! item uses. Everybody else sees them stand where they were. Their own
//! client draws them as a spectator would see the world (no hand, no
//! experience bar), whatever their game mode; the game mode itself does not
//! change, and comes back with the view. Titles, the action bar, boss bars,
//! the sidebar and full-screen effects still show.
//!
//! Both are vanilla: a player without the room's resource pack sees them
//! the same.
//!
//! Angles are vanilla's: a yaw of 0 looks south (+z), 90 west (−x), 180
//! north, 270 east; a pitch of 0 looks level, −90 straight up and 90
//! straight down. [`look_at`] turns two points into the angles that look
//! from one to the other.

use crate::PlayerId;
use crate::host::Pos;

/// A figure shaped like a player: see [`crate::Room::mannequin`].
#[derive(Debug, Clone, PartialEq)]
pub struct Mannequin {
    /// Where its feet are.
    pub at: Pos,
    /// Which way it faces, body and head.
    pub yaw: f32,
    /// How far its head tilts down (positive) or up (negative). Its body
    /// stays upright.
    pub pitch: f32,
    /// What it wears.
    pub skin: Skin,
    /// The line over its head, or none. The host cuts it to its text limit.
    pub name: Option<String>,
    /// A line under the name, or none. The client draws it with the name,
    /// so a mannequin with no name shows none either.
    pub description: Option<String>,
    /// Its size, 1.0 being a player's: the host takes it from 1/16 to 16,
    /// and one that is not a number as 1.0. Its name rises with its head.
    pub scale: f32,
}

impl Mannequin {
    /// A mannequin standing at `at`, facing `yaw`, head level, of a
    /// player's size, in the plain skin, with no lines.
    pub fn new(at: Pos, yaw: f32) -> Self {
        Self { at, yaw, pitch: 0.0, skin: Skin::Plain, name: None, description: None, scale: 1.0 }
    }

    /// Wearing a skin.
    pub fn skin(mut self, skin: Skin) -> Self {
        self.skin = skin;
        self
    }

    /// With its head tilted: positive looks down.
    pub fn pitch(mut self, pitch: f32) -> Self {
        self.pitch = pitch;
        self
    }

    /// With a name over its head.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// With a line under its name.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// At another size: 2.0 is twice a player's height.
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }
}

/// What a [`Mannequin`] wears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skin {
    /// The client's own default skin, the same for every mannequin.
    Plain,
    /// The skin a player in the room has. The host looks it up when the
    /// mannequin is stood or changed, so it keeps the skin after the player
    /// leaves; an id that names nobody (anymore) is [`Skin::Plain`].
    ///
    /// Behind a proxy the player's profile carries their skin and every
    /// client draws it at once. On a room without one (offline names), each
    /// client asks Mojang for the account of the player's name, and draws
    /// that account's skin, or the default skin if there is none: a name
    /// that is not a real account's looks plain.
    Of(PlayerId),
    /// The skin of a Minecraft account by its name, which each client asks
    /// Mojang for, or the default skin if there is no such account: for a
    /// statue of somebody no longer in the room. A name the client could
    /// not look up (empty, over 16 characters, or anything but letters,
    /// digits and `_`) is [`Skin::Plain`], with a warning.
    Account(String),
}

/// Where a player looks from: see [`crate::Room::camera`].
#[derive(Debug, Clone, PartialEq)]
pub enum Camera {
    /// Through the eyes of the game's mannequin with this id: the view
    /// moves and turns as the game moves and turns it, and grows with its
    /// scale. Its pitch is where it looks.
    Mannequin(String),
    /// From a point, looking one way, with nothing to be seen there. The
    /// point is the eye itself.
    At {
        /// The eye.
        at: Pos,
        /// Where it looks, left and right.
        yaw: f32,
        /// Where it looks, up and down.
        pitch: f32,
    },
}

impl Camera {
    /// Through a mannequin's eyes.
    pub fn mannequin(id: impl Into<String>) -> Self {
        Camera::Mannequin(id.into())
    }

    /// From a point, looking one way.
    pub fn at(at: Pos, yaw: f32, pitch: f32) -> Self {
        Camera::At { at, yaw, pitch }
    }

    /// From a point, looking at another.
    pub fn looking_at(at: Pos, target: Pos) -> Self {
        let (yaw, pitch) = look_at(at, target);
        Camera::At { at, yaw, pitch }
    }
}

/// The yaw and pitch that look from one point at another, in vanilla's
/// angles (see the module documentation), the yaw from 0 up to 360; level
/// and south if they are the same point.
///
/// ```
/// # use kermis_sdk::{Pos, look_at};
/// let (yaw, pitch) = look_at(Pos::new(0.0, 10.0, 0.0), Pos::new(-5.0, 5.0, 0.0));
/// assert_eq!((yaw.round(), pitch.round()), (90.0, 45.0));
/// ```
pub fn look_at(from: Pos, to: Pos) -> (f32, f32) {
    let (dx, dy, dz) = (to.x - from.x, to.y - from.y, to.z - from.z);
    let level = dx.hypot(dz);
    let yaw = if level == 0.0 { 0.0 } else { (-dx).atan2(dz).to_degrees().rem_euclid(360.0) };
    let pitch = if level == 0.0 && dy == 0.0 { 0.0 } else { (-dy).atan2(level).to_degrees() };
    (yaw as f32, pitch as f32)
}
