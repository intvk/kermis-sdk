//! Inventories, placing and using items on the in-memory host.

use crate::testing::{Call, FakeHost, TestRoom};
use crate::{
    Armor, Block, BlockEvent, BlockPos, BlockRule, Event, GameMode, GameSetup, Item, Lobby, Next, NoTimer,
    OFFHAND_SLOT, Phase, Room, RoomEvent, Rules, Ticks, UseItemEvent, UseTarget,
};

/// Lets players place snow and glass in survival, cancels glass and every
/// use of a stick, and answers chat: `kit`, `dress`, `strip`.
struct Building;

impl Phase for Building {
    type Timer = NoTimer;

    fn rules(&self) -> Rules {
        Rules {
            place_blocks: BlockRule::Only(&[Block::SNOW, Block::GLASS]),
            game_mode: GameMode::Survival,
            ..Rules::default()
        }
    }

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        match event {
            Event::BlockPlace(ev) if ev.block == Block::GLASS => room.cancel(),
            Event::UseItem(ev) if ev.item.id == "minecraft:stick" => room.cancel(),
            Event::Chat(chat) => match chat.text.as_str() {
                "kit" => {
                    room.give(chat.player, Item::of(Block::SNOW, 70));
                    room.set_slot(chat.player, 8, Item::of(Block::GLASS, 2));
                    room.set_slot(chat.player, OFFHAND_SLOT, Item::new("minecraft:stick", 1));
                }
                "dress" => room.set_armor(
                    chat.player,
                    Armor { head: Some(Item::new("minecraft:iron_helmet", 1)), ..Armor::default() },
                ),
                "strip" => room.clear_inventory(chat.player),
                _ => {}
            },
            _ => {}
        }
        Next::Stay
    }
}

fn building() -> TestRoom {
    TestRoom::new(|g: &mut GameSetup| {
        g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(0) });
        g.on_start(|_| Next::to(Building));
    })
}

fn slots(t: &TestRoom, player: crate::PlayerId) -> Vec<(u8, String, u32)> {
    let inventory = t.host.inventories.get(&player).cloned().unwrap_or_default();
    inventory.into_iter().map(|(slot, item)| (slot, item.id.into_owned(), item.count)).collect()
}

#[test]
fn inventory_actions_reach_the_host_as_give_and_slot_writes() {
    let mut t = building();
    let alice = t.join("Alice");
    t.run_until_phase("Building", 5).expect("started");
    t.chat(alice, "kit");
    t.run_ticks(1);
    // Seventy snow: one full stack and six more, in slot order.
    assert_eq!(
        slots(&t, alice),
        [
            (0, "minecraft:snow_block".into(), FakeHost::STACK),
            (1, "minecraft:snow_block".into(), 70 - FakeHost::STACK),
            (8, "minecraft:glass".into(), 2),
            (OFFHAND_SLOT, "minecraft:stick".into(), 1),
        ]
    );

    // Armor is four slot writes, the pieces left out emptied.
    t.chat(alice, "dress");
    t.run_ticks(1);
    let written: Vec<_> = t
        .host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::SetSlot(_, slot, item) if (36..=39).contains(slot) => Some((*slot, item.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(written, [(36, None), (37, None), (38, None), (39, Some(Item::new("minecraft:iron_helmet", 1)))]);

    t.chat(alice, "strip");
    t.run_ticks(1);
    assert!(slots(&t, alice).is_empty());
}

#[test]
fn a_placement_lands_after_the_tick_and_a_cancelled_one_never() {
    let mut t = building();
    let alice = t.join("Alice");
    t.run_until_phase("Building", 5).expect("started");
    t.chat(alice, "kit");
    t.run_ticks(1);
    let (here, there) = (BlockPos::new(2, 65, 0), BlockPos::new(3, 65, 0));

    assert!(t.place_block(alice, here, Block::SNOW));
    t.run_ticks(1);
    assert_eq!(t.host.blocks.get(&here), Some(&Block::SNOW));
    assert_eq!(slots(&t, alice)[0], (0, "minecraft:snow_block".into(), FakeHost::STACK - 1), "one item used");

    // Glass: the phase cancels it, and the stack stays whole.
    t.select(alice, 8);
    assert!(t.place_block(alice, there, Block::GLASS));
    t.run_ticks(1);
    assert_eq!(t.host.blocks.get(&there), None);
    assert_eq!(slots(&t, alice)[2], (8, "minecraft:glass".into(), 2));
    let cancelled: Vec<_> = t.cancelled.iter().map(|(_, event)| event.clone()).collect();
    assert_eq!(cancelled, [RoomEvent::BlockPlace(BlockEvent { player: alice, pos: there, block: Block::GLASS })]);

    // Not queued: an occupied cell, a block the hand does not hold, a block
    // the rules do not allow.
    assert!(!t.place_block(alice, here, Block::GLASS));
    assert!(!t.place_block(alice, there, Block::SNOW));
    t.host.rules.place_blocks = BlockRule::Nothing;
    assert!(!t.place_block(alice, there, Block::GLASS));
}

#[test]
fn using_an_item_is_handed_over_with_its_target_and_can_be_cancelled() {
    let mut t = building();
    let alice = t.join("Alice");
    t.run_until_phase("Building", 5).expect("started");
    assert!(!t.use_item(alice, UseTarget::Air), "an empty hand uses nothing");
    t.chat(alice, "kit");
    t.run_ticks(1);
    let on = UseTarget::Block(BlockPos::new(0, 64, 0));
    assert!(t.use_item(alice, on));
    t.host.inventories.get_mut(&alice).unwrap().insert(0, Item::new("minecraft:stick", 1));
    assert!(t.use_item(alice, UseTarget::Air));
    t.run_ticks(1);
    let cancelled: Vec<_> = t.cancelled.iter().map(|(_, event)| event.clone()).collect();
    let stick = UseItemEvent { player: alice, item: Item::new("minecraft:stick", 1), target: UseTarget::Air };
    assert_eq!(cancelled, [RoomEvent::UseItem(stick)], "only the stick; the snow went through");
    assert!(t.warnings().is_empty(), "{:?}", t.warnings());
}
