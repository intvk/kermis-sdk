//! Who enters the room, as its host is offered it: a row of the room menu's
//! first page. The policy belongs to whoever runs the room (a director): the SDK
//! knows the options' names and which one is in force, shows them, and passes
//! a press on ([`crate::Host::entry`]). What it shows is what it was last told
//! ([`crate::Game::set_entry`]), never what was pressed.

use kermis_lang::Text;

/// The row: its options and the one in force.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Every option the host may pick, in order: its id, which a press
    /// carries back, and its words.
    pub options: Vec<(String, Text)>,
    /// The id of the one in force.
    pub selected: String,
}
