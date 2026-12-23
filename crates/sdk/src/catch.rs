//! [`Catch`]: whoever falls once the round is over is put back on the floor,
//! for [`crate::Script::catch_falls`] and [`crate::Ending::catch_falls`].

use crate::PlayerId;
use crate::host::Pos;
use crate::room::Room;
use crate::rules::Rules;

/// How far under the place they come back to a player has fallen: past the
/// block they stood on.
const DEPTH: f64 = 2.0;

/// Falls end at `back`, on the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Catch {
    back: Pos,
}

impl Catch {
    pub fn new(back: Pos) -> Self {
        Self { back }
    }

    /// A phase's rules with the catch in them, if it has one.
    pub fn rules(catch: Option<Catch>, rules: Rules) -> Rules {
        Rules { void_below: catch.map(|catch| catch.back.y - DEPTH).or(rules.void_below), ..rules }
    }

    /// As its phase starts: whoever is in the floor or under it already is
    /// put back, as the game may have just closed the holes over them.
    pub fn lift(self, room: &mut Room) {
        for player in room.players() {
            if room.position(player).is_some_and(|at| at.y < self.back.y) {
                self.fell(room, player);
            }
        }
    }

    /// A player fell.
    pub fn fell(self, room: &mut Room, player: PlayerId) {
        room.teleport(player, self.back);
    }
}
