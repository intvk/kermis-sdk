//! [`Phase`] and [`Next`]: a stage of a game, and what it answers.
//!
//! A game's phases have different timer types, so the machine in
//! [`crate::Game`] holds the current one behind a private object-safe
//! trait, [`Erased`]: timers travel as `Box<dyn Any>` and are turned back
//! into the phase's own `Timer` type here, at the edge, so game code only
//! ever sees its own enum.

use std::any::{Any, TypeId, type_name};
use std::fmt;

use crate::combat::DamageEvent;
use crate::region::Crossing;
use crate::room::Room;
use crate::rules::Rules;
use crate::{Event, RoomEvent};

/// A stage of a game: it handles events until it says what comes next
/// (plan §5.2).
///
/// Called once per event, on the room's tick, so a phase owns its state
/// outright and changes the room only through the [`Room`] it is handed.
pub trait Phase: 'static {
    /// What this phase's timers carry: its own enum, or [`NoTimer`].
    type Timer: 'static;

    /// What players may do while this phase runs. Asked after every call
    /// into the phase; the host is told when the answer changes.
    fn rules(&self) -> Rules {
        Rules::default()
    }

    /// Called once when the phase becomes current, after the previous
    /// phase's timers are gone. This is where a phase sets its timers: one
    /// set earlier (say in a constructor called from the previous phase)
    /// would belong to the previous phase and be dropped with it.
    fn enter(&mut self, room: &mut Room) {
        let _ = room;
    }

    /// One event, in the order it happened. Answer [`Next::Stay`] to keep
    /// going.
    fn handle(&mut self, room: &mut Room, event: Event<Self::Timer>) -> Next;
}

/// The timer type of a phase that sets none. It has no values, so such a
/// phase never sees [`Event::Timer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoTimer {}

/// What the game does after an event.
pub struct Next(pub(crate) Step);

pub(crate) enum Step {
    Stay,
    To(Box<dyn Erased>),
    Restart,
    /// The lobby's countdown ran out: call the game's `on_start`. Only the
    /// SDK's own countdown answers this.
    Start,
    /// A new game at once, as the lobby would start it, if enough players
    /// are here for one; else back to the lobby. Only an
    /// [`crate::Ending`] made with [`crate::Ending::rematch`] answers
    /// this, so a rematch never comes without its countdown on screen.
    Rematch,
}

impl Next {
    /// Keep the current phase.
    #[allow(non_upper_case_globals)]
    pub const Stay: Next = Next(Step::Stay);

    /// Move on to `phase`. The old phase's timers, region watches, rules
    /// and open menus are dropped first, then `phase` is entered.
    pub fn to(phase: impl Phase) -> Next {
        Next(Step::To(Box::new(phase)))
    }

    /// End the game with an [`crate::Ending`]: after it, back to the lobby,
    /// or with [`crate::Ending::rematch`] straight into a new game.
    pub fn end(ending: crate::Ending) -> Next {
        Next::to(ending)
    }

    /// Back to the lobby, in the same room, with the same players.
    pub fn restart() -> Next {
        Next(Step::Restart)
    }

    pub(crate) fn start() -> Next {
        Next(Step::Start)
    }

    pub(crate) fn rematch() -> Next {
        Next(Step::Rematch)
    }
}

impl fmt::Debug for Next {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Step::Stay => f.write_str("Stay"),
            Step::To(phase) => write!(f, "To({})", phase.name()),
            Step::Restart => f.write_str("Restart"),
            Step::Start => f.write_str("Start"),
            Step::Rematch => f.write_str("Rematch"),
        }
    }
}

/// What reaches a phase through [`Erased`]: a host event, a hit's cost as
/// the SDK worked it out with the host, a crossing of one of its watched
/// regions, or one of its timers with the type left behind.
pub(crate) enum Input {
    Room(RoomEvent),
    Damage(DamageEvent),
    Region(Crossing),
    Timer(Box<dyn Any>),
}

/// [`Phase`] without its timer type, so phases of every kind fit one box.
pub(crate) trait Erased {
    fn rules(&self) -> Rules;
    fn enter(&mut self, room: &mut Room);
    fn handle(&mut self, room: &mut Room, input: Input) -> Next;
    /// The phase's `Timer` type: [`Room::after`] refuses any other.
    fn timer_type(&self) -> TypeId;
    /// Whether this is one of the SDK's lobby phases, which every join
    /// reaches; any other phase is "after the lobby", where
    /// [`crate::LateJoin`] decides.
    fn is_lobby(&self) -> bool;
    /// The phase's type name without its path, e.g. `"Lobby"`.
    fn name(&self) -> &'static str;
}

impl<P: Phase> Erased for P {
    fn rules(&self) -> Rules {
        Phase::rules(self)
    }

    fn enter(&mut self, room: &mut Room) {
        Phase::enter(self, room);
    }

    fn handle(&mut self, room: &mut Room, input: Input) -> Next {
        let event = match input {
            Input::Room(event) => match Event::from_room(event) {
                Some(event) => event,
                // A host Damage goes in as Input::Damage; nothing else is
                // without an event.
                None => return Next::Stay,
            },
            Input::Damage(damage) => Event::Damage(damage),
            Input::Region(Crossing { player, id, entered: true }) => Event::EnterRegion(player, id),
            Input::Region(Crossing { player, id, entered: false }) => Event::LeaveRegion(player, id),
            Input::Timer(value) => match value.downcast::<P::Timer>() {
                Ok(timer) => Event::Timer(*timer),
                // Room::after checks the type when the timer is set, and a
                // transition drops every timer, so this cannot happen; if it
                // did, dropping the value is the only safe answer.
                Err(_) => return Next::Stay,
            },
        };
        Phase::handle(self, room, event)
    }

    fn timer_type(&self) -> TypeId {
        TypeId::of::<P::Timer>()
    }

    fn is_lobby(&self) -> bool {
        let me = TypeId::of::<P>();
        me == TypeId::of::<crate::Lobby>() || me == TypeId::of::<crate::lobby::Countdown>()
    }

    fn name(&self) -> &'static str {
        short_name(type_name::<P>())
    }
}

/// `"my_game::round::Round<x::Y>"` → `"Round"`.
fn short_name(full: &'static str) -> &'static str {
    let plain = full.split('<').next().unwrap_or(full);
    plain.rsplit("::").next().unwrap_or(plain)
}

#[cfg(test)]
mod tests {
    use super::short_name;

    #[test]
    fn short_names_drop_the_path_and_generics() {
        assert_eq!(short_name("kermis_sdk::lobby::Lobby"), "Lobby");
        assert_eq!(short_name("a::b::Round<c::D>"), "Round");
        assert_eq!(short_name("Plain"), "Plain");
    }
}
