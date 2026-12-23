//! Time in ticks, and the timers a phase sets.
//!
//! There is no wall clock (plan §5.6): the room ticks 20 times a second and
//! [`crate::Game::tick`] counts the calls. Timers live here, on the game's
//! side of the [`crate::Host`] boundary — the host never sees one; it only
//! keeps calling once per tick.

use std::any::Any;

/// A duration in ticks; 20 ticks are one second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Ticks(pub u32);

/// A duration in whole seconds, as [`Ticks`]: `Secs(10)` is `Ticks(200)`.
///
/// A function named like a type so that `countdown: Secs(10)` reads as plan
/// §5.2 writes it, while every duration stays one type.
#[allow(non_snake_case)]
pub const fn Secs(seconds: u32) -> Ticks {
    Ticks(seconds.saturating_mul(TICKS_PER_SECOND))
}

/// Ticks in a second, at the room's 20 TPS.
pub(crate) const TICKS_PER_SECOND: u32 = 20;

/// Timers one phase may have at once (plan §5.8). Timers cost the game's own
/// memory and tick time only, which is why the limit sits here with them;
/// past it [`crate::Room::after`] and [`crate::Room::every`] warn and set
/// nothing.
pub const MAX_TIMERS: usize = 64;

/// Timer firings in one tick. Only `after(Ticks(0), ..)` can fire within the
/// tick that set it, so this bounds a chain of phases that each do that
/// (a Script with no waits entering itself, say): the rest fire next tick.
/// Far above anything a real phase does in a tick.
pub(crate) const MAX_FIRINGS_PER_TICK: usize = 1024;

/// A timer that was set, for [`crate::Room::cancel_timer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimerId(u64);

/// What a timer delivers when it fires.
enum Payload {
    /// An `after` timer, fired once.
    Once(Box<dyn Any>),
    /// An `every` timer: a fresh copy of its value each time.
    Every { period: u64, value: Box<dyn Fn() -> Box<dyn Any>> },
}

struct Timer {
    id: TimerId,
    /// The tick it fires at.
    due: u64,
    payload: Payload,
}

/// The current phase's timers.
#[derive(Default)]
pub(crate) struct Timers {
    timers: Vec<Timer>,
    next_id: u64,
}

impl Timers {
    pub fn len(&self) -> usize {
        self.timers.len()
    }

    pub fn once(&mut self, due: u64, value: Box<dyn Any>) -> TimerId {
        self.push(due, Payload::Once(value))
    }

    pub fn every(&mut self, due: u64, period: u64, value: Box<dyn Fn() -> Box<dyn Any>>) -> TimerId {
        self.push(due, Payload::Every { period, value })
    }

    /// An id that names no timer, for a call that set none.
    pub fn dead_id(&mut self) -> TimerId {
        self.next_id += 1;
        TimerId(self.next_id)
    }

    fn push(&mut self, due: u64, payload: Payload) -> TimerId {
        let id = self.dead_id();
        self.timers.push(Timer { id, due, payload });
        id
    }

    pub fn cancel(&mut self, id: TimerId) {
        self.timers.retain(|timer| timer.id != id);
    }

    /// Drop every timer: the phase they belonged to is over.
    pub fn clear(&mut self) {
        self.timers.clear();
    }

    /// The earliest timer due at or before `now` — by due tick, then by
    /// the order they were set — and its value. A one-off timer is gone
    /// after this; a repeating one is due again a period later.
    pub fn take_due(&mut self, now: u64) -> Option<Box<dyn Any>> {
        let index = self
            .timers
            .iter()
            .enumerate()
            .filter(|(_, timer)| timer.due <= now)
            .min_by_key(|(_, timer)| (timer.due, timer.id.0))
            .map(|(index, _)| index)?;
        let timer = &mut self.timers[index];
        match &timer.payload {
            Payload::Every { period, value } => {
                let fired = value();
                timer.due += period;
                Some(fired)
            }
            Payload::Once(_) => match self.timers.remove(index).payload {
                Payload::Once(value) => Some(value),
                Payload::Every { .. } => unreachable!("matched as a one-off timer above"),
            },
        }
    }
}
