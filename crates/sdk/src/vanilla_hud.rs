//! The client's own HUD, and which parts of it a game hides
//! ([`crate::GameSetup::hide_vanilla_hud`]).

/// A part of the client's HUD that a game may hide.
///
/// Every part is drawn from GUI sprites of the client's
/// (`textures/gui/sprites/hud/` in the 26.3 jar), and the room's resource
/// pack hides a part by replacing each of its sprites with a transparent
/// picture of the same size. So a part is hidden for the whole game — lobby,
/// every phase, the ending — and for everybody who loaded the pack: the pack
/// is built once, when the room starts, and a room runs one game. A player
/// who declined the pack, or whose download failed, sees the vanilla HUD,
/// which is what the game would show without hiding anyway.
///
/// Only what maps cleanly to sprites is a part. What stays whatever a game
/// hides: the items in the hotbar's slots (all nine, with their counts and
/// durability bars, not only the held one: a game that wants just the held
/// item gives just one), the held item's name shown on switching, the
/// experience level's number (text, drawn only above level 0), the status
/// effects' icons, and everything the game draws itself (boss bars, the
/// sidebar, the action bar, titles, chat).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VanillaHud {
    /// The health row: every kind of heart (normal, hardcore, poisoned,
    /// withered, frozen, absorbing, blinking, empty), and the mount's
    /// hearts shown in place of food while riding.
    Hearts,
    /// The food row, hungry or not.
    Food,
    /// The armour row.
    Armor,
    /// The air bubbles shown under water.
    Air,
    /// The experience bar (not the level's number, which is text).
    Experience,
    /// The jump bar shown in place of the experience bar while riding a
    /// horse.
    JumpBar,
    /// The hotbar's frame and the off-hand slot's frame; the items in the
    /// slots are still drawn.
    HotbarBackground,
    /// The frame around the selected hotbar slot.
    HotbarSelection,
    /// The attack cooldown indicator, under the crosshair or beside the
    /// hotbar, whichever the player's options pick.
    AttackIndicator,
    /// The crosshair.
    Crosshair,
}

impl VanillaHud {
    /// Every part.
    pub const ALL: [VanillaHud; 10] = [
        Self::Hearts,
        Self::Food,
        Self::Armor,
        Self::Air,
        Self::Experience,
        Self::JumpBar,
        Self::HotbarBackground,
        Self::HotbarSelection,
        Self::AttackIndicator,
        Self::Crosshair,
    ];

    /// Every part but the crosshair: what a game that draws its own HUD and
    /// still has players aim at blocks hides. What is left of the client's
    /// HUD is the crosshair, the items in the hotbar and the rest
    /// [`VanillaHud`] lists.
    pub const ALL_BUT_CROSSHAIR: [VanillaHud; 9] = [
        Self::Hearts,
        Self::Food,
        Self::Armor,
        Self::Air,
        Self::Experience,
        Self::JumpBar,
        Self::HotbarBackground,
        Self::HotbarSelection,
        Self::AttackIndicator,
    ];
}

#[cfg(test)]
mod tests {
    use super::VanillaHud::{self, *};
    use crate::{Game, GameSetup};

    /// A match with no wildcard: a part added to the enum but not to
    /// [`VanillaHud::ALL`] fails to compile here or fails the count.
    #[test]
    fn all_lists_every_part_once_in_order() {
        let index = |part: VanillaHud| match part {
            Hearts => 0,
            Food => 1,
            Armor => 2,
            Air => 3,
            Experience => 4,
            JumpBar => 5,
            HotbarBackground => 6,
            HotbarSelection => 7,
            AttackIndicator => 8,
            Crosshair => 9,
        };
        let indices: Vec<usize> = VanillaHud::ALL.iter().map(|&part| index(part)).collect();
        assert_eq!(indices, (0..10).collect::<Vec<_>>());
    }

    #[test]
    fn all_but_crosshair_is_all_without_the_crosshair() {
        let expected: Vec<VanillaHud> = VanillaHud::ALL.into_iter().filter(|&part| part != Crosshair).collect();
        assert_eq!(VanillaHud::ALL_BUT_CROSSHAIR.to_vec(), expected);
    }

    #[test]
    fn a_game_hides_nothing_unless_it_says_so() {
        let game = Game::new(|_: &mut GameSetup| {}, 0);
        assert_eq!(game.hidden_vanilla_hud(), &[] as &[VanillaHud]);
    }

    /// Calls add up; a part named twice is there once; the order is the
    /// enum's, whatever order the calls named them in.
    #[test]
    fn setup_records_the_parts_once_each_in_order() {
        let game = Game::new(
            |g: &mut GameSetup| {
                g.hide_vanilla_hud(&[Food, Hearts]);
                g.hide_vanilla_hud(&[HotbarBackground, Food]);
                g.hide_vanilla_hud(&[]);
            },
            0,
        );
        assert_eq!(game.hidden_vanilla_hud(), &[Hearts, Food, HotbarBackground]);

        let game = Game::new(|g: &mut GameSetup| g.hide_vanilla_hud(&VanillaHud::ALL_BUT_CROSSHAIR), 0);
        assert_eq!(game.hidden_vanilla_hud(), &VanillaHud::ALL_BUT_CROSSHAIR);
    }
}
