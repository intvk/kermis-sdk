//! What players say to the game besides chat: commands and menus (plan
//! §5.2 `g.command`, §5.4 `Command` and `MenuChoice`, §5.6 "Menus").
//!
//! A game declares its commands once, in [`crate::GameSetup::command`]; the
//! host reads the list before the room opens, as it reads the arenas, and
//! no command a game did not declare ever reaches it. Who may run one
//! ([`Perm`]) is checked here, on the game's side: the owner is the SDK's
//! own notion ([`crate::Room::owner`]).
//!
//! A menu is plain data ([`Menu`]) the host turns into a client dialog. The
//! host trusts an answer only from a player it showed that menu to, while
//! it is still open, and only for a choice it offered; the SDK in turn lets
//! an answer through only to the phase that asked (a phase change closes
//! every open menu, as it drops the phase's timers).

use kermis_lang::Text;

use crate::PlayerId;

/// Who may run a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Perm {
    /// Anybody in the room, spectators too.
    #[default]
    Everyone,
    /// Only the room's owner ([`crate::Room::owner`]). Anybody else is told
    /// so and the game never hears of it.
    Owner,
}

/// A command the game declared with [`crate::GameSetup::command`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// What follows the slash, e.g. `"start"`.
    pub name: String,
    /// One line about it; the host lists it, rendered in their language, to
    /// a player who types a command that does not exist.
    pub description: Text,
    /// Who may run it.
    pub perm: Perm,
    /// Words the client offers on Tab after the name, as typed (`/mode`'s
    /// presets); anything else may still follow it.
    pub choices: Vec<String>,
}

/// A player ran one of the game's commands (plan §5.4).
///
/// Everything after the name is one string, as typed: the client completes
/// a declared command's name and lets anything follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEvent {
    /// Who.
    pub player: PlayerId,
    /// Which command, without the slash.
    pub name: String,
    /// The rest of the line, trimmed; empty for none.
    pub args: String,
}

impl CommandEvent {
    /// The arguments split at whitespace.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.args.split_whitespace()
    }
}

/// A question with fixed answers, shown to one player as a client dialog
/// ([`crate::Room::menu`]): a title, one button per option, and a Close
/// button under them. Its words are [`Text`]s, rendered in the player's
/// language.
///
/// ```
/// # use kermis_sdk::prelude::*;
/// Menu::new("map", "Pick a map").option("snow", "Snow field").option("lava", "Lava pit");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    /// The game's name for this menu; [`MenuChoice::menu`] carries it back.
    pub id: String,
    /// The heading.
    pub title: Text,
    /// The answers, in the order they are shown.
    pub options: Vec<MenuOption>,
}

/// One answer of a [`Menu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuOption {
    /// The game's name for it; [`MenuChoice::choice`] carries it back.
    pub id: String,
    /// What the button says.
    pub label: Text,
}

impl Menu {
    /// A menu with no options yet. The host shows none without one.
    pub fn new(id: impl Into<String>, title: impl Into<Text>) -> Self {
        Self { id: id.into(), title: title.into(), options: Vec::new() }
    }

    /// With one more answer, below the others.
    pub fn option(mut self, id: impl Into<String>, label: impl Into<Text>) -> Self {
        self.options.push(MenuOption { id: id.into(), label: label.into() });
        self
    }

    /// This menu with its words rendered in one language, plain.
    pub(crate) fn rendered(&self, render: impl Fn(&Text) -> String) -> Menu {
        let options = self
            .options
            .iter()
            .map(|option| MenuOption { id: option.id.clone(), label: Text::plain(render(&option.label)) })
            .collect();
        Menu { id: self.id.clone(), title: Text::plain(render(&self.title)), options }
    }
}

/// A player answered a menu (plan §5.4), or closed it without answering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuChoice {
    /// Who.
    pub player: PlayerId,
    /// The menu's [`Menu::id`].
    pub menu: String,
    /// The option picked, by its [`MenuOption::id`]; `None` when the player
    /// pressed Close or Escape. Either way the menu is closed now.
    pub choice: Option<String>,
}

/// What happens to a player who joins once the game has started (plan
/// §5.2 `g.late_join`). In the lobby and its countdown every newcomer
/// simply joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LateJoin {
    /// They watch: a spectator at the room's spawn until the game goes back
    /// to the lobby, when they play like everybody else. The phase is not
    /// told.
    #[default]
    Spectate,
    /// They are turned away with a message.
    Deny,
    /// They play: the current phase gets [`crate::Event::Join`].
    Join,
}
