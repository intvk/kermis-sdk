//! The SDK's side of teams: which teams the game made and who is on which.
//!
//! This is game state, so it lives here and not on the host: the host only
//! shows a team (a colour on its members' names), while the game asks who
//! is on one, and combat will ask whether two players are teammates. The
//! list is bounded like timers and watches are: a game that makes teams
//! without end gets a warning, not memory.

use crate::PlayerId;
use crate::Text;
use crate::display::Color;

/// Teams a game may have at once. Sixteen, one for each colour the client
/// can give a team: past that two teams could only look the same.
pub const MAX_TEAMS: usize = 16;

/// A team as the game made it: its name still a [`Text`], rendered for the
/// host and for the SDK's own phases per reader.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TeamDef {
    pub id: String,
    pub name: Text,
    pub color: Color,
}

/// The teams made so far and their members.
#[derive(Default)]
pub(crate) struct Teams {
    looks: Vec<TeamDef>,
    /// Each member and the id of their team; a player is on at most one.
    members: Vec<(PlayerId, String)>,
}

impl Teams {
    /// Make a team, or change the name and colour of one with that id.
    /// `None` when it would be a team too many; otherwise whether anything
    /// changed.
    pub fn define(&mut self, look: TeamDef) -> Option<bool> {
        if let Some(known) = self.looks.iter_mut().find(|known| known.id == look.id) {
            let changed = *known != look;
            *known = look;
            return Some(changed);
        }
        if self.looks.len() >= MAX_TEAMS {
            return None;
        }
        self.looks.push(look);
        Some(true)
    }

    pub fn look(&self, id: &str) -> Option<&TeamDef> {
        self.looks.iter().find(|look| look.id == id)
    }

    /// Every team's id, in the order they were made.
    pub fn ids(&self) -> Vec<String> {
        self.looks.iter().map(|look| look.id.clone()).collect()
    }

    /// The team a player is on.
    pub fn of(&self, player: PlayerId) -> Option<&str> {
        self.members.iter().find(|(member, _)| *member == player).map(|(_, id)| id.as_str())
    }

    /// Put a player on a team, off the one they were on.
    pub fn assign(&mut self, player: PlayerId, id: &str) {
        self.remove(player);
        self.members.push((player, id.to_string()));
    }

    /// Take a player off their team; whether they were on one.
    pub fn remove(&mut self, player: PlayerId) -> bool {
        let before = self.members.len();
        self.members.retain(|(member, _)| *member != player);
        self.members.len() != before
    }

    /// Everybody on a team, in the order they joined it.
    pub fn members_of(&self, id: &str) -> Vec<PlayerId> {
        self.members.iter().filter(|(_, team)| team == id).map(|(player, _)| *player).collect()
    }

    /// Forget every team and member; the members, for the host to be told.
    pub fn clear(&mut self) -> Vec<PlayerId> {
        self.looks.clear();
        std::mem::take(&mut self.members).into_iter().map(|(player, _)| player).collect()
    }
}
