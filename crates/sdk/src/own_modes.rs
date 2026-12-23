//! Modes the room's owner made of the game (`docs/spec-own-modes.md`): a
//! name, the game's mode it stands on and the values that are not that
//! mode's. Whoever runs the room (a director) keeps them and says which there
//! are ([`crate::Game::set_own_modes`]); the SDK plays them like the game's
//! own (`staging.rs`), shows them in the room menu, and passes on what the
//! owner asks of them ([`crate::Host::own_mode`]). What it shows is what it
//! was last told, never what was pressed. Which names and codes are good is
//! not known here: the answer says.

use kermis_lang::Text;

use crate::staging::StartSettings;

/// The owner's modes of this game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OwnModes {
    /// In the order they are listed.
    pub modes: Vec<OwnMode>,
    /// The most there can be.
    pub most: usize,
    /// The longest a name can be, as the client's text field counts.
    pub longest_name: usize,
}

/// A mode of the owner's.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnMode {
    /// What it is known by, and given to others by.
    pub code: String,
    /// The code as players are shown it.
    pub shown_code: String,
    /// Its name: a player's words, shown as they are.
    pub name: String,
    /// The game's mode it stands on, and its values over that.
    pub settings: StartSettings,
}

/// What the owner asks of their modes.
#[derive(Debug, Clone, PartialEq)]
pub enum OwnModeAsk {
    /// Keep the settings as a new mode.
    Save {
        /// As it was typed.
        name: String,
        /// The settings as the host has them.
        settings: StartSettings,
    },
    /// The mode has these settings from now on.
    Update {
        /// The mode.
        code: String,
        /// The settings as the host has them.
        settings: StartSettings,
    },
    /// The mode has this name from now on.
    Rename {
        /// The mode.
        code: String,
        /// As it was typed.
        name: String,
    },
    /// The mode is no more.
    Delete {
        /// The mode.
        code: String,
    },
    /// Copy somebody's mode among theirs.
    Take {
        /// As it was typed.
        code: String,
    },
}

/// What came of an [`OwnModeAsk`].
#[derive(Debug, Clone, PartialEq)]
pub struct OwnModeAnswer {
    /// Whether it was done.
    pub done: bool,
    /// What came of it, or why nothing did.
    pub words: Text,
    /// The mode that now has the settings the room plays: the one just made
    /// of them, or given them.
    pub plays: Option<String>,
}
