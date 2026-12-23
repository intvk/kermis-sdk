//! Items: what players hold, and using them (plan §5.6 "Inventory", §5.4
//! `UseItem`).
//!
//! An [`Item`] is plain data — a kind by its vanilla resource name and a
//! count — as a [`Block`] is a name. The host owns every player's real
//! inventory: it has to, to answer the client's own bookkeeping and to know
//! what a player holds when they place a block, and placing takes an item
//! away on the host's side. So a game changes an inventory only through
//! [`crate::Room::give`] and [`crate::Room::set_slot`] and never reads one
//! back; what a player uses arrives with the event.
//!
//! Of the item components plan §5.10 leaves out of v1 one is in: which
//! blocks the item breaks in adventure ([`Item::can_break`]). Otherwise a
//! stack is its kind and its count and nothing else (no custom names, no
//! enchantments).

use std::borrow::Cow;

use crate::PlayerId;
use crate::host::BlockPos;
use crate::rules::Block;

/// A stack of one kind of item, e.g. `Item::new("minecraft:snowball", 16)`.
///
/// The host knows every vanilla item and how many of each one slot holds
/// (64 for most, 16 for snowballs, 1 for tools); a name it does not know is
/// dropped with a warning, and a count above a slot's size is spread over
/// several slots by [`crate::Room::give`] or cut by
/// [`crate::Room::set_slot`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Item {
    /// The item's resource name, e.g. `"minecraft:snow_block"`.
    pub id: Cow<'static, str>,
    /// How many. Zero is no item at all.
    pub count: u32,
    /// The blocks it breaks in [`crate::GameMode::Adventure`]; none for a
    /// plain item. See [`Item::can_break`].
    pub can_break: &'static [Block],
}

impl Item {
    /// `count` of the item named `id`.
    pub fn new(id: impl Into<Cow<'static, str>>, count: u32) -> Self {
        Self { id: id.into(), count, can_break: &[] }
    }

    /// The same item, which breaks these blocks in
    /// [`crate::GameMode::Adventure`], where nothing else in the hand breaks
    /// any, the empty hand included: how a game makes one tool the only way
    /// to dig. [`crate::Rules::break_blocks`] must allow the blocks too.
    pub fn can_break(self, blocks: &'static [Block]) -> Self {
        Self { can_break: blocks, ..self }
    }

    /// `count` of the item that places `block`: for the blocks a game
    /// builds with, the block's own name (`minecraft:snow_block` for
    /// [`Block::SNOW`]).
    pub fn of(block: Block, count: u32) -> Self {
        Self::new(block.name(), count)
    }
}

/// The off-hand slot, for [`crate::Room::set_slot`].
///
/// Slots are numbered as vanilla's `Inventory` numbers them (what
/// `/item replace` calls `hotbar.0`, `inventory.0`, `armor.feet`…): 0 to 8
/// the hotbar from the left, 9 to 35 the three rows above it from the top
/// left, 36 to 39 the armor from feet to head, 40 the off hand.
pub const OFFHAND_SLOT: u8 = 40;

/// The four armor slots, feet first, for [`crate::Room::set_armor`].
pub(crate) const ARMOR_SLOTS: [u8; 4] = [36, 37, 38, 39];

/// What a player wears ([`crate::Room::set_armor`]). `None` leaves a piece
/// off.
///
/// Worn armor is shown — on the wearer's own screen and to everybody else
/// — and protects nobody: damage and armor points come with combat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Armor {
    /// On the head, e.g. `minecraft:iron_helmet`.
    pub head: Option<Item>,
    /// On the chest.
    pub chest: Option<Item>,
    /// On the legs.
    pub legs: Option<Item>,
    /// On the feet.
    pub feet: Option<Item>,
}

/// A player used an item: a right click with something in hand (plan §5.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UseItemEvent {
    /// Who.
    pub player: PlayerId,
    /// What they used: the stack in the hand they used it with.
    pub item: Item,
    /// What they clicked.
    pub target: UseTarget,
}

/// What a used item was pointed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseTarget {
    /// Nothing within reach.
    Air,
    /// A block, by its position; nothing was placed against it.
    Block(BlockPos),
}
