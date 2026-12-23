//! [`Rules`]: what players may do during a phase, declared by the phase and
//! checked by the host, never by game code (plan §5.5).

use std::ops::RangeInclusive;

use crate::combat::Respawn;
use crate::host::{Pos, Region};

/// What players may do while a phase runs. A phase returns these from
/// [`crate::Phase::rules`]; on a transition the old phase's rules go with it.
///
/// All of plan §5.5 is here with its defaults, and [`Rules::respawn`]
/// beside them. The host enforces every rule but [`Rules::friendly_fire`]
/// and [`Rules::respawn`], which the SDK applies because teams and
/// spectators are its state ([`Rules::pickup_items`] has nothing to act on:
/// no item ever lies on the ground).
///
/// **Combat, and its known gaps.** Hits, damage, armor, hunger and
/// regeneration are vanilla's arithmetic (26.3), with what plan §5.10
/// leaves out left out: no enchantments, shields, potions, sweep attacks or
/// item wear. The host believes what a client says of its own movement —
/// that it is on the ground, how far it fell, that it sprints — as it
/// does for every move; nothing checks a client that lies (no anticheat
/// beyond the reach of a hit). Water and ladders do not break a fall or
/// spoil a critical hit. Others see a player's sprint only as the client
/// draws it, and a hurt player's health bar is never sent to anybody else
/// (no game shows one). A phase that cancels the void's damage leaves its
/// player falling for ever. A phase change that turns `damage` or `hunger`
/// off leaves health and food as they are; [`crate::Ending`] and the lobby
/// fill them again.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    /// Which blocks players may break. A break the rule allows reaches the
    /// phase as [`crate::Event::BlockBreak`], which may still cancel it.
    ///
    /// In [`GameMode::Survival`] anything in the hand breaks them, and the
    /// empty hand. In [`GameMode::Adventure`] only a held item that says so
    /// does ([`crate::Item::can_break`]): the client sends no dig for any
    /// other, and the host refuses one.
    pub break_blocks: BlockRule,
    /// Which blocks players may place, from the item in their hand, against
    /// the face they click (or into the clicked block itself when it is one
    /// a placement replaces, as grass is). A placement the rule allows
    /// reaches the phase as [`crate::Event::BlockPlace`], which may still
    /// cancel it; one it refuses reaches it as [`crate::Event::UseItem`].
    /// The host also refuses, silently, a placement out of reach, into a
    /// cell that is not free, or into a player who is not spectating.
    ///
    /// Placing needs [`GameMode::Survival`], as breaking does: an adventure
    /// client places nothing (`ItemStack.useOn` refuses without `mayBuild`).
    /// A placed block takes one item from the stack. It goes in its default
    /// state, except that a log-like block lies along the clicked face's
    /// axis and a slab sits in the top half when the top half was clicked;
    /// stairs, doors and anything else that turns to face the player or
    /// takes two cells do not (the player's client shows its own guess until
    /// the host's block replaces it).
    pub place_blocks: BlockRule,
    /// A breakable block goes at the first hit: the host raises the
    /// players' block break speed so their clients finish a dig on the tick
    /// it starts, and takes the start of a dig as the break.
    pub instant_break: bool,
    /// Players may hit each other: a left click on another player in reach
    /// is [`crate::Event::Attack`]. Off, the host drops the click (a
    /// spectator's, one at nobody, one out of reach or at oneself always).
    /// Reach is vanilla's: 3 blocks of `entity_interaction_range` plus the
    /// 3 the server allows on top, from the attacker's eyes to the nearest
    /// point of the victim's box (`ServerGamePacketListenerImpl.
    /// handleAttack`, `AttackRange.isInRange`). A hit hurts only with
    /// [`Rules::damage`] as well.
    pub pvp: bool,
    /// Players take damage at all. Off, nothing hurts anybody — no
    /// [`crate::Event::Damage`] is ever reported — and a player who falls
    /// far below the world is put back at spawn as before; on, they take
    /// vanilla's out-of-world damage there instead (4 every half second,
    /// below 64 blocks under the world's bottom) unless
    /// [`Rules::void_below`] catches them first.
    ///
    /// A hit lands as vanilla's `LivingEntity.hurtServer`: for 10 ticks
    /// after a hit only a harder one lands, and only by what it adds; armor
    /// in slots 36–39 ([`crate::Room::set_armor`]) takes its share by
    /// `CombatRules.getDamageAfterAbsorb`, toughness included. A fresh hit
    /// flashes the player red for everybody, tilts their camera, and pushes
    /// them away from the attacker.
    pub damage: bool,
    /// Players take damage from landing: a point for every block fallen
    /// past three (`LivingEntity.calculateFallDamage`), the fall counted
    /// from the client's own reports of its height. A teleport, a respawn,
    /// spectating, a change of game mode and a freeze's put-back end a
    /// fall. Needs [`Rules::damage`].
    pub fall_damage: bool,
    /// Hunger drains, by vanilla's `FoodData` on Normal difficulty:
    /// sprinting, jumping, landing a hit and being hit tire a player, and
    /// tiredness eats saturation, then food. At no food a player starves,
    /// a point every four seconds while more than one point is left (with
    /// [`Rules::damage`]). Off, food and saturation stay where they are
    /// (20 and 5 for anybody who never got hungry).
    pub hunger: bool,
    /// Health comes back on its own. With [`Rules::hunger`], as vanilla's
    /// `FoodData.tick` heals: fast while saturated and fed, a point every
    /// four seconds while food is 18 or more, each paid for in tiredness.
    /// Without hunger, a point every four seconds whatever the food: the
    /// fast rate spends saturation, and with nothing draining it would
    /// heal at that rate for ever.
    pub regeneration: bool,
    /// Knockback, as a multiple of vanilla's (the push of every hit, and a
    /// sprinting full-strength hit's extra). Zero is none at all: no motion
    /// is sent. The host keeps it within 0 to 10 times vanilla's.
    pub knockback: f32,
    /// Players push each other aside by walking into one another, as
    /// vanilla's. Off, nobody pushes anybody: the host puts every player on
    /// a team whose collision rule is `never` — the game's own team
    /// ([`crate::Room::team_join`]) or, for a player on none, one of the
    /// host's that shows nothing. A push is the client's own movement, so
    /// this is all it takes; it does not touch hits or knockback.
    pub push_players: bool,
    /// Players may drop items from the hand (Q, Ctrl-Q). A dropped item is
    /// gone: no item ever lies on the ground. Without it a drop is undone
    /// on the player's screen.
    pub drop_items: bool,
    /// Players may pick items up. Nothing ever lies on the ground to pick
    /// up, so this changes nothing yet.
    pub pickup_items: bool,
    /// Players may move items around their inventory screen and swap hands
    /// (F). The host takes a move only when it keeps every item and stack
    /// size whole — whatever the client says it did, nothing is made, lost
    /// or put in the crafting grid — and puts the client right otherwise.
    /// Without it every click is undone and the inventory stays as the game
    /// set it.
    pub move_inventory: bool,
    /// The hotbar slots (0 to 8) players may hold, as `0..=1`: a pick of
    /// another (scrolling, number keys) is undone, the hand put back where
    /// it was, so what the game put there stays to hand. When the rule comes
    /// in, a hand outside it goes to its first slot. `None` leaves the
    /// choice to them. Spectators are left alone. A range past the hotbar,
    /// or empty, is dropped with a warning.
    pub held_slots: Option<RangeInclusive<u8>>,
    /// No wait between swings: the host gives players the top attack speed,
    /// so every hit is at full strength, the attack indicator never shows,
    /// and a held item comes up at once after a slot change instead of
    /// rising as the swing recharges (26.3 `Player.getItemSwapScale`
    /// divides by the attack delay). Off, attack speed is vanilla's: the
    /// player's base and what the held item adds.
    pub no_attack_cooldown: bool,
    /// Team members may hit each other. Off, a hit between two players on
    /// the same team ([`crate::Room::team_join`]) never reaches the phase
    /// and counts as cancelled. Checked by the SDK, where teams live.
    pub friendly_fire: bool,
    /// Where a player who died comes back, once the phase has heard
    /// [`crate::Event::Death`]: at the world spawn, or as a spectator where
    /// they fell. Either way with full health and food. Applied by the SDK.
    pub respawn: Respawn,
    /// Players cannot move from where they stand; looking around is fine.
    /// The host puts a player who moves back where the freeze found them
    /// (or where a teleport since put them).
    pub freeze_players: bool,
    /// Below this height a player has fallen into the void:
    /// [`crate::Event::FellIntoVoid`], once per fall. A spectator never
    /// falls. Without it, the host puts a player who falls far below the
    /// world back at spawn.
    pub void_below: Option<f64>,
    /// Players who leave this box are put back, at the point inside it
    /// nearest to where they went ([`Region::nearest`]). Their feet count,
    /// as for regions; spectators are held by [`Rules::arena`] instead, and a frozen player
    /// is held by the freeze. A teleport out of the box is undone at the
    /// player's next move. A box with a corner that is not a number, or
    /// beyond the coordinates a client accepts, is dropped with a warning.
    pub bounds: Option<Region>,
    /// Where the game is played: the floor, say. A spectator may fly as far
    /// as the arena's size times [`SPECTATOR_SCALE`] and [`SPECTATOR_MARGIN`]
    /// blocks more, around its middle, each way, and up and
    /// down as far as its widest side: close enough to watch, never lost in
    /// the void. They are put
    /// back at the nearest point inside. A phase that names none keeps the
    /// last one of the same game: the pauses between rounds and the
    /// [`crate::Ending`] hold them as the round did. Without any, or past
    /// it, the world the host sends holds them.
    pub arena: Option<Region>,
    /// The game mode players are in.
    pub game_mode: GameMode,
    /// The time of day, fixed: the host stops everybody's clock at noon or
    /// midnight, and tells a player who joins later the same.
    pub time: Time,
    /// The weather, fixed: the host sets everybody's rain and thunder to
    /// none or full strength, and tells a player who joins later the same.
    pub weather: Weather,
}

/// How many times the arena's size a spectator may fly over ([`Rules::arena`]).
pub const SPECTATOR_SCALE: f64 = 1.2;
/// And how many blocks past that, each way.
pub const SPECTATOR_MARGIN: f64 = 7.0;

impl Rules {
    /// The box a spectator is held to under [`Rules::arena`], if there is one:
    /// the arena grown about its middle.
    pub fn spectator_box(&self) -> Option<Region> {
        let arena = self.arena?;
        let grow = |low: f64, high: f64, half: f64| {
            let middle = (low + high) / 2.0;
            let half = half * SPECTATOR_SCALE + SPECTATOR_MARGIN;
            (middle - half, middle + half)
        };
        let half = |low: f64, high: f64| (high - low) / 2.0;
        let (wide, deep) = (half(arena.min.x, arena.max.x), half(arena.min.z, arena.max.z));
        // A floor is a block thick: up and down go as far as its widest side,
        // so a spectator can rise to see all of it.
        let tall = half(arena.min.y, arena.max.y).max(wide).max(deep);
        let ((x0, x1), (y0, y1), (z0, z1)) = (
            grow(arena.min.x, arena.max.x, wide),
            grow(arena.min.y, arena.max.y, tall),
            grow(arena.min.z, arena.max.z, deep),
        );
        Some(Region::new(Pos::new(x0, y0, z0), Pos::new(x1, y1, z1)))
    }
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            break_blocks: BlockRule::Nothing,
            place_blocks: BlockRule::Nothing,
            instant_break: false,
            pvp: false,
            damage: false,
            fall_damage: false,
            hunger: false,
            regeneration: true,
            knockback: 1.0,
            push_players: true,
            drop_items: false,
            pickup_items: false,
            move_inventory: false,
            held_slots: None,
            no_attack_cooldown: false,
            friendly_fire: false,
            respawn: Respawn::AtSpawn,
            freeze_players: false,
            void_below: None,
            bounds: None,
            arena: None,
            game_mode: GameMode::Adventure,
            time: Time::Day,
            weather: Weather::Clear,
        }
    }
}

/// Which blocks a rule allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockRule {
    /// None.
    Nothing,
    /// Every block.
    Everything,
    /// Only these.
    Only(&'static [Block]),
    /// All but these.
    Except(&'static [Block]),
}

impl BlockRule {
    /// Whether the rule allows this block.
    pub fn allows(&self, block: Block) -> bool {
        match self {
            BlockRule::Nothing => false,
            BlockRule::Everything => true,
            BlockRule::Only(blocks) => blocks.contains(&block),
            BlockRule::Except(blocks) => !blocks.contains(&block),
        }
    }
}

/// A block type by its resource name, e.g. `Block("minecraft:snow_block")`:
/// the type, not a state, so a rule about stairs is about stairs facing any
/// way. Setting one places its default state.
///
/// A `&'static str` so that rules can name blocks in constants
/// (`Only(&[Block::SNOW])`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Block(pub &'static str);

impl Block {
    /// Nothing.
    pub const AIR: Block = Block("minecraft:air");
    /// Plain stone.
    pub const STONE: Block = Block("minecraft:stone");
    /// The full snow block (`minecraft:snow_block`), Spleef's floor; not
    /// the thin snow layer, which is `minecraft:snow`.
    pub const SNOW: Block = Block("minecraft:snow_block");
    /// Clear glass.
    pub const GLASS: Block = Block("minecraft:glass");
    /// Unbreakable in survival.
    pub const BEDROCK: Block = Block("minecraft:bedrock");

    /// The resource name.
    pub fn name(self) -> &'static str {
        self.0
    }
}

/// The game modes a phase may put players in. Creative is left out on
/// purpose: it gives players items and flight no rule could take back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    /// Vanilla adventure: no block changes outside what the rules allow.
    Adventure,
    /// Vanilla survival.
    Survival,
    /// Flying, invisible, touching nothing.
    Spectator,
}

/// A fixed time of day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Time {
    /// Noon.
    Day,
    /// Midnight.
    Night,
}

/// Fixed weather.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weather {
    /// No rain.
    Clear,
    /// Rain.
    Rain,
    /// Rain and thunder.
    Thunder,
}
