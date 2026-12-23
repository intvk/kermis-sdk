//! Combat (plan §5.4 "Combat"): one player hitting another, what a hit
//! costs, and a death.
//!
//! **Where health lives.** On the host. Everything that changes health
//! without the game's word lives there too — hunger and regeneration run
//! every tick, starvation needs the health it takes from, armor is in the
//! host's inventory, the hurt cooldown compares a hit with the last one —
//! and so does the one rule that says a player is dead. The SDK holds no
//! copy of it: it carries the chain of events and asks the host twice per
//! hit ([`crate::Host::would_hurt`], then [`crate::Host::hurt`] with the
//! amount the phase settled on), and the second answer says whether the
//! player died. That is what lets one hit be Attack, then Damage, then
//! Death in the tick it arrived (see [`crate::Game::tick`]).
//!
//! **What the SDK decides.** Who is on which team lives here, so
//! [`crate::Rules::friendly_fire`] is checked here, before the phase hears
//! of the hit; and where a player goes after a death is the SDK's
//! ([`Respawn`]), because the list of spectators is.

use crate::PlayerId;

/// A player's health when full, and the most [`crate::Room::set_health`]
/// sets: vanilla's `max_health` attribute default, ten hearts.
pub const MAX_HEALTH: f32 = 20.0;

/// What a [`crate::Event::Damage`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DamageCause {
    /// Another player's hit, after [`crate::Event::Attack`].
    Attack,
    /// Landing from a fall higher than three blocks
    /// ([`crate::Rules::fall_damage`]).
    Fall,
    /// Far below the world (64 blocks under its bottom), when
    /// [`crate::Rules::void_below`] does not catch the player first:
    /// vanilla's out-of-world damage.
    Void,
    /// Anything else the host deals: starvation
    /// ([`crate::Rules::hunger`]).
    Game,
}

/// One player hit another ([`crate::Event::Attack`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttackEvent {
    /// Who swung.
    pub attacker: PlayerId,
    /// Who was hit.
    pub victim: PlayerId,
    /// What the hit deals before the victim's armor: vanilla's figure for
    /// the item in the attacker's hand, scaled by how charged the swing was,
    /// and half again for a critical hit. [`crate::Room::set_damage`]
    /// changes it.
    pub damage: f32,
}

/// A player is about to lose health ([`crate::Event::Damage`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageEvent {
    /// Who.
    pub player: PlayerId,
    /// From what.
    pub cause: DamageCause,
    /// The health it takes, after armor and the hurt cooldown: what the
    /// player loses unless the phase cancels it or
    /// [`crate::Room::set_damage`] says otherwise. [`MAX_HEALTH`] is the
    /// whole of a full player's health.
    pub amount: f32,
}

/// A player's health reached zero ([`crate::Event::Death`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeathEvent {
    /// Who died.
    pub player: PlayerId,
    /// The last player who hit them within vanilla's five seconds
    /// (`LivingEntity.setLastHurtByPlayer(player, 100)`), if any is still
    /// in the room.
    pub killer: Option<PlayerId>,
}

/// Where a player comes back after a death ([`crate::Rules::respawn`]).
///
/// Nobody ever sees the vanilla death screen: the host heals a player the
/// moment their health reaches zero, and after the phase has heard of the
/// death the SDK puts them here — unless the phase moved on while hearing
/// it, in which case the new phase has said where everybody goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Respawn {
    /// At the world spawn, playing on.
    #[default]
    AtSpawn,
    /// Where they fell, as a spectator ([`crate::Room::make_spectator`]).
    Spectator,
}

/// One hit on its way through the SDK to the host: what the host reports
/// as [`crate::RoomEvent::Damage`], and what the SDK hands back to
/// [`crate::Host::would_hurt`] and [`crate::Host::hurt`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Who is hit.
    pub player: PlayerId,
    /// From what.
    pub cause: DamageCause,
    /// The damage before armor and the hurt cooldown.
    pub amount: f32,
    /// The player who dealt it, for an [`DamageCause::Attack`].
    pub attacker: Option<PlayerId>,
}

/// What [`crate::Host::hurt`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hurt {
    /// Nothing: the player is gone, spectating, the rules say nobody takes
    /// damage, or the hurt cooldown keeps it out.
    Refused,
    /// The player lost the health and lives.
    Hurt,
    /// The player's health reached zero. The host has already healed them
    /// (no client ever shows zero) and told everybody in chat.
    Died {
        /// As [`DeathEvent::killer`].
        killer: Option<PlayerId>,
    },
}
