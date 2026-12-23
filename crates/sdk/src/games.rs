//! The other games a room's group can go to: a list the host brings
//! ([`crate::Game::offer_games`]), for the room menu's Games page
//! (`settings_menu.rs`) and the command `/games` that opens it. A game
//! declares nothing for it and knows none of them.
//!
//! The SDK only asks ([`crate::Host::switch_game`]): another game is another
//! room, and whoever runs the rooms decides and moves everybody.

use kermis_lang::{PerLang, Text};

use crate::room::State;
use crate::talk::{Command, Perm};
use crate::{PlayerId, tr};

/// The command that opens the Games page.
pub(crate) const COMMAND: &str = "games";

/// A game a room's group can go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameTitle {
    /// The game's id ([`crate::GameSetup::id`]).
    pub id: String,
    /// What players know it by.
    pub title: PerLang<String>,
}

impl GameTitle {
    pub(crate) fn text(&self) -> Text {
        Text::per_lang(self.title.clone())
    }
}

/// The SDK's command for the page, to declare beside the game's.
pub(crate) fn command() -> Command {
    Command {
        name: COMMAND.to_string(),
        description: tr!("kermis.global.command.games"),
        perm: Perm::Owner,
        choices: Vec::new(),
    }
}

/// Whether a player may take the group to another game: there is one, and
/// they host.
pub(crate) fn offered(state: &State, player: PlayerId) -> bool {
    !state.games.is_empty() && state.hosts(player)
}
