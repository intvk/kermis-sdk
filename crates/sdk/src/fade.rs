//! [`Fade`]: a full-screen effect that comes and goes by itself, and the
//! SDK's record of every player's full-screen effects
//! ([`crate::Room::post_effects`], [`crate::Room::fade`]).
//!
//! A fade is the game's, not a phase's: it runs on through phase changes,
//! as the effects a game sets do, and ends by itself. That is what it is
//! for. A timer dies with its phase, so a game that stepped an effect down
//! from its own timers could not finish a fade begun in the event that
//! ended the phase: the next phase, a Script say, has no place for the
//! game's code at the ticks the steps fall on.
//!
//! What a player's client is sent is their effects as one list: the fade's
//! effect of the moment first, then the game's own list. The SDK sends it
//! only when it changed, so a fade stepping through the game's list, or a
//! game setting the same list again, costs nothing.

use crate::PlayerId;
use crate::host::Host;
use crate::time::Ticks;

/// Full-screen effects over time, for one player ([`crate::Room::fade`]):
/// steps, each from a tick after the fade starts on, showing one effect or
/// none. Until its first step a fade shows nothing; from its last on, what
/// that step shows, so a fade that should end ends with a step of none
/// ([`Fade::off`]), and is then over. [`Fade::ladder`] builds the usual
/// one: in, hold, out, off.
///
/// ```
/// # use kermis_sdk::prelude::*;
/// // Gray for two seconds, then nothing.
/// let fade = Fade::new().show(Ticks(0), "spleef:out/6").off(Secs(2));
/// ```
///
/// The client loads an effect the first time it shows it, which is the
/// costly part of a step (26.3 compiles its programs then, and keeps them
/// until the resources reload); a step later to an id it has shown is a
/// lookup. So a fade made of a few ids is cheap, and one that brings many
/// new ids in a burst is not.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fade {
    /// Ticks after the start, each once, ascending, with what shows from
    /// then on.
    steps: Vec<(u64, Option<String>)>,
}

impl Fade {
    /// A fade with no steps, which shows nothing.
    pub fn new() -> Self {
        Self::default()
    }

    /// From `at` after the start on, show `effect`, an identifier as
    /// [`crate::Room::post_effects`] takes them. A step already at `at` is
    /// replaced.
    pub fn show(self, at: Ticks, effect: impl Into<String>) -> Self {
        self.step(u64::from(at.0), Some(effect.into()))
    }

    /// From `at` after the start on, show nothing. A step already at `at`
    /// is replaced.
    pub fn off(self, at: Ticks) -> Self {
        self.step(u64::from(at.0), None)
    }

    /// An effect that comes in, holds and goes, through levels of itself:
    /// `levels` from the faintest to the full one. It comes in a level at a
    /// time, the faintest at the start and the full one `fade_in` after;
    /// holds the full one for `hold`; then goes down a level at a time, the
    /// level under the full one first, and is off `fade_out` after that.
    /// The steps of each way are spread evenly, a level every
    /// `fade_in / (levels - 1)` ticks in and `fade_out / (levels - 1)` out,
    /// rounded down; levels that fall on one tick show the last of them.
    /// The whole fade lasts `fade_in + hold + fade_out`.
    ///
    /// Six levels, in over five ticks, held twenty-five and out over ten
    /// show a level a tick from the start, the full one from tick 5, a level
    /// every two ticks down from tick 30, and nothing from tick 40. No
    /// levels make a fade that shows nothing.
    pub fn ladder<S: AsRef<str>>(levels: &[S], fade_in: Ticks, hold: Ticks, fade_out: Ticks) -> Self {
        let mut fade = Self::new();
        let Some(intervals) = (levels.len() as u64).checked_sub(1) else { return fade };
        let (fade_in, fade_out) = (u64::from(fade_in.0), u64::from(fade_out.0));
        // One level has no steps between: the in and the out are each one
        // step, at their start.
        let spread = |length: u64, index: u64| (length * index).checked_div(intervals).unwrap_or(0);
        for (index, level) in levels.iter().enumerate() {
            fade = fade.step(spread(fade_in, index as u64), Some(level.as_ref().to_string()));
        }
        let down = fade_in + u64::from(hold.0);
        for (index, level) in levels.iter().rev().skip(1).enumerate() {
            fade = fade.step(down + spread(fade_out, index as u64), Some(level.as_ref().to_string()));
        }
        fade.step(down + fade_out, None)
    }

    fn step(mut self, at: u64, effect: Option<String>) -> Self {
        match self.steps.binary_search_by_key(&at, |(known, _)| *known) {
            Ok(index) => self.steps[index].1 = effect,
            Err(index) => self.steps.insert(index, (at, effect)),
        }
        self
    }

    /// What shows `elapsed` ticks after the start.
    fn at(&self, elapsed: u64) -> Option<&str> {
        let reached = self.steps.partition_point(|(at, _)| *at <= elapsed);
        reached.checked_sub(1).and_then(|last| self.steps[last].1.as_deref())
    }

    /// Whether nothing will change and nothing shows `elapsed` ticks after
    /// the start: the fade is over.
    fn over(&self, elapsed: u64) -> bool {
        self.steps.last().is_none_or(|(at, effect)| *at <= elapsed && effect.is_none())
    }
}

/// One player's effects as the SDK keeps them.
struct Effects {
    player: PlayerId,
    /// The game's own list, as last set.
    own: Vec<String>,
    /// The fade running for them, with the tick it started in.
    fade: Option<(u64, Fade)>,
    /// What their client was last sent; `None` when the SDK cannot tell,
    /// so that the next list goes whatever it is.
    sent: Option<Vec<String>>,
}

impl Effects {
    /// What they should see `now`: the fade's effect, then the game's own.
    fn merged(&self, now: u64) -> Vec<String> {
        let fading = self.fade.as_ref().and_then(|(from, fade)| fade.at(now - from));
        fading.map(str::to_string).into_iter().chain(self.own.iter().cloned()).collect()
    }

    /// Send what they should see `now`, if their client has something else.
    fn sync(&mut self, host: &mut dyn Host, now: u64) {
        let merged = self.merged(now);
        if self.sent.as_ref() != Some(&merged) {
            host.post_effects(self.player, &merged);
            self.sent = Some(merged);
        }
    }
}

/// Every player's effects, for the whole game: the game's own list and a
/// fade each. A player not listed has neither, and was sent none: a client
/// comes into the room with none.
#[derive(Default)]
pub(crate) struct PostEffects {
    players: Vec<Effects>,
}

impl PostEffects {
    fn of(&mut self, player: PlayerId) -> &mut Effects {
        match self.players.iter().position(|effects| effects.player == player) {
            Some(index) => &mut self.players[index],
            None => {
                self.players.push(Effects { player, own: Vec::new(), fade: None, sent: Some(Vec::new()) });
                self.players.last_mut().expect("just pushed")
            }
        }
    }

    /// Set a player's own list, and send what they see now if it changed.
    pub fn set(&mut self, host: &mut dyn Host, player: PlayerId, own: Vec<String>, now: u64) {
        let effects = self.of(player);
        effects.own = own;
        effects.sync(host, now);
    }

    /// Start a fade for a player, in place of theirs, and send its first
    /// tick if that changes what they see.
    pub fn fade(&mut self, host: &mut dyn Host, player: PlayerId, fade: Fade, now: u64) {
        let effects = self.of(player);
        effects.fade = Some((now, fade));
        effects.sync(host, now);
    }

    /// End a player's fade, if they have one, and send their own list if
    /// that changes what they see.
    pub fn stop_fade(&mut self, host: &mut dyn Host, player: PlayerId, now: u64) {
        if let Some(effects) = self.players.iter_mut().find(|effects| effects.player == player)
            && effects.fade.take().is_some()
        {
            effects.sync(host, now);
        }
    }

    /// End every fade: see [`PostEffects::stop_fade`].
    pub fn stop_fades(&mut self, host: &mut dyn Host, now: u64) {
        for effects in &mut self.players {
            if effects.fade.take().is_some() {
                effects.sync(host, now);
            }
        }
    }

    /// Every fade's step for tick `now`, sent where it changed what a
    /// player sees; a fade that is over is let go. A fade that shows what it
    /// showed the tick before sends nothing, even to a client the SDK lost
    /// track of ([`PostEffects::lost`]): it has nothing new to say.
    pub fn step(&mut self, host: &mut dyn Host, now: u64) {
        for effects in &mut self.players {
            let Some((from, fade)) = &effects.fade else { continue };
            let elapsed = now - from;
            let over = fade.over(elapsed);
            // A fade started this tick sent its first step as it started.
            if elapsed > 0 && fade.at(elapsed) != fade.at(elapsed - 1) {
                effects.sync(host, now);
            }
            if over {
                effects.fade = None;
            }
        }
    }

    /// A player left: their client is gone, and a player who comes back
    /// comes with none.
    pub fn forget(&mut self, player: PlayerId) {
        self.players.retain(|effects| effects.player != player);
    }

    /// Something else sets these players' effects on their clients (the
    /// match intro's screen turns them off as it goes): what the SDK sends
    /// them next goes, even a list it sent before.
    pub fn lost(&mut self, players: &[PlayerId]) {
        for &player in players {
            self.of(player).sent = None;
        }
    }
}
