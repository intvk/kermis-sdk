//! A game that runs somewhere else than in this [`Game`](crate::Game): a
//! component in a sandbox of the host's. The host makes one with
//! [`Game::remote`](crate::Game::remote) and uses it as any other; what a
//! game does here is then asked of a [`Remote`].

use kermis_lang::Text;

use crate::entry::Entry;
use crate::games::GameTitle;
use crate::host::Host;
use crate::own_modes::{OwnModeAnswer, OwnModes};
use crate::staging::StartSettings;
use crate::talk::Command;
use crate::{PlayerId, RoomEvent};

/// What answers for a game that runs elsewhere. Each method is the one of
/// its name of [`Game`](crate::Game), which says what it does.
pub trait Remote {
    /// How the game stands, as its last call left it.
    fn stands(&self) -> &Standing;
    /// See [`Game::broken`](crate::Game::broken).
    fn broken(&self) -> Option<&str>;
    /// See [`Game::has_room_menu`](crate::Game::has_room_menu).
    fn has_room_menu(&self) -> bool;
    /// The commands as they are now, each description a text in both
    /// languages: read again after every call that may change them.
    fn commands(&mut self) -> Vec<Command>;
    /// See [`Game::offer_games`](crate::Game::offer_games).
    fn offer_games(&mut self, games: Vec<GameTitle>);
    /// See [`Game::without_showcase`](crate::Game::without_showcase).
    fn without_showcase(&mut self);
    /// See [`Game::configure`](crate::Game::configure).
    fn configure(&mut self, start: &StartSettings) -> Vec<String>;
    /// See [`Game::set_own_modes`](crate::Game::set_own_modes).
    fn set_own_modes(&mut self, modes: Option<OwnModes>) -> Vec<String>;
    /// See [`Game::own_mode_answered`](crate::Game::own_mode_answered). The
    /// words, here and below, are the host's own, never a key of the game's.
    fn own_mode_answered(&mut self, player: PlayerId, answer: &OwnModeAnswer) -> bool;
    /// See [`Game::set_entry`](crate::Game::set_entry).
    fn set_entry(&mut self, entry: Option<Entry>);
    /// See [`Game::entry_refused`](crate::Game::entry_refused).
    fn entry_refused(&mut self, player: PlayerId, why: &Text) -> bool;
    /// See [`Game::set_owner`](crate::Game::set_owner).
    fn set_owner(&mut self, owner: Option<PlayerId>);
    /// See [`Game::tick`](crate::Game::tick).
    fn tick(&mut self, host: &mut dyn Host, events: &[RoomEvent]) -> Vec<usize>;
}

/// What the host reads of a game after a tick, of one that runs elsewhere:
/// each field is what the method of its name of [`Game`](crate::Game)
/// answers, `settings` that of
/// [`start_settings`](crate::Game::start_settings).
#[allow(missing_docs)]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Standing {
    pub phase: &'static str,
    pub ticks: u64,
    pub playing: Option<u64>,
    pub lacks: Option<u32>,
    pub owner: Option<PlayerId>,
    pub players: Vec<PlayerId>,
    pub spectators: Vec<PlayerId>,
    pub settings: Option<StartSettings>,
}
