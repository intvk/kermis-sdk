//! [`Scenery`]: a landscape the host generates around the arena, with its
//! own sky, fog and light, so a game is played in the middle of a world
//! rather than over a void.
//!
//! A game declares it for every game with [`crate::GameSetup::scenery`]: it
//! is built while the game before is played and comes as that one ends,
//! under its results, so that nothing is left to send when the next one
//! starts; the first comes in the lobby. Or it asks with [`crate::Room::scenery`] (a [`SceneryChoice`],
//! which a `scenery` setting holds) or [`crate::Room::set_scenery`] (an
//! exact [`Scenery`]). The host builds it beside the running game, which
//! takes it a moment, a second or two on a small server, and then sends
//! every chunk again to everybody; until then the old surroundings stand.
//! So ask between rounds, best at a game's start, where an intro or a
//! countdown covers the wait, not in the middle of one. It stays until asked
//! again; [`SceneryChoice::Off`] takes it away at once.
//!
//! **The keep-out.** The landscape keeps clear of a vertical cylinder
//! round the spawn's column ([`Scenery::radius`] blocks), from
//! [`Scenery::below`] up to the top of the world: the arena stands in it
//! untouched, and nothing hangs over it. Everywhere round it the land rises
//! well above the arena, a bowl to look out of. Blocks the game placed in
//! the cylinder stay when the scenery comes or changes, those it places
//! while the scenery is being built too. Anything it places outside the
//! cylinder goes when the landscape comes; and the wider world is there
//! only then, so an arena must fit the world without scenery.
//!
//! **What changes for the players.** A wider view: the host sends more
//! chunks with scenery on, and spectators may fly over all of them
//! ([`crate::Rules::bounds`] still narrows that). The sky, the fog and the
//! clouds follow the landscape's biomes; on a day
//! ([`crate::Time::Day`]) the sun stands where the theme wants it (dusk,
//! for some). The void still works as it did: the scenery never reaches
//! into the cylinder above `below`.

use std::any::{Any, TypeId};

use crate::choice;
use crate::time::{Secs, Ticks};

/// How far into a game the next one's landscape is begun: past the start,
/// when a landscape that came late is still being sent (some four seconds)
/// on the same processor, and well before any game ends.
pub(crate) const PREPARE_AFTER: Ticks = Secs(10);

/// The setting of a game's whose words are the SDK's, when it picks a
/// [`SceneryChoice`]: the themes are the SDK's, so what they are called is
/// written once, in its own language files.
pub(crate) const SETTING: &str = "scenery";

/// Every key of the SDK's own such a setting derives (`staging.rs` builds
/// them the same way), for the SDK's strings check.
#[cfg(test)]
pub(crate) fn derived_keys() -> Vec<String> {
    let mut rests = vec![format!("setting.{SETTING}"), format!("setting.{SETTING}.doc")];
    for option in <SceneryChoice as crate::Choice>::IDS {
        rests.push(format!("choice.{SETTING}.{option}"));
        rests.push(format!("choice.{SETTING}.{option}.doc"));
    }
    rests.iter().map(|rest| crate::staging::sdk_key(rest)).collect()
}

/// What a game's settings pick, their type erased; `None` for a game with
/// no settings.
type Choose = Box<dyn Fn(Option<&dyn Any>) -> SceneryChoice>;

/// [`crate::GameSetup::scenery`] as declared, and what is picked for the
/// next game.
pub(crate) struct Plan {
    /// The settings type it reads, by id and name.
    pub reads: (TypeId, &'static str),
    pub choice: Choose,
    pub radius: f64,
    pub void_below: i32,
    /// The next game's landscape, which the host was told to prepare, and
    /// the choice it was picked by.
    pub next: Option<(SceneryChoice, Option<Scenery>)>,
    /// The landscape the host was asked to show already, with no game played
    /// in it yet, and the choice it was picked by: the next game's, unless
    /// the setting changes.
    pub shown: Option<(SceneryChoice, Option<Scenery>)>,
}

choice! {
    /// What a `scenery` setting picks: a theme, one at random each game, or
    /// none.
    pub enum SceneryChoice {
        /// A theme picked at random for each game.
        Random = "random",
        /// No scenery: the arena in the void.
        Off = "off",
        /// [`SceneryTheme::AuroraIsles`].
        AuroraIsles = "aurora_isles",
        /// [`SceneryTheme::CrystalCanyon`].
        CrystalCanyon = "crystal_canyon",
        /// [`SceneryTheme::Glowmire`].
        Glowmire = "glowmire",
        /// [`SceneryTheme::Frostfall`].
        Frostfall = "frostfall",
        /// [`SceneryTheme::GlassDunes`].
        GlassDunes = "glass_dunes",
        /// [`SceneryTheme::BasaltDeltas`].
        BasaltDeltas = "basalt_deltas",
        /// [`SceneryTheme::CoralSkyreef`].
        CoralSkyreef = "coral_skyreef",
        /// [`SceneryTheme::CherryTerraces`].
        CherryTerraces = "cherry_terraces",
        /// [`SceneryTheme::ChessboardCitadel`].
        ChessboardCitadel = "chessboard_citadel",
        /// [`SceneryTheme::SunkenRuins`].
        SunkenRuins = "sunken_ruins",
        /// [`SceneryTheme::EndArchipelago`].
        EndArchipelago = "end_archipelago",
        /// [`SceneryTheme::HoneycombCliffs`].
        HoneycombCliffs = "honeycomb_cliffs",
        /// [`SceneryTheme::RedwoodGorge`].
        RedwoodGorge = "redwood_gorge",
        /// [`SceneryTheme::CloudSea`].
        CloudSea = "cloud_sea",
        /// [`SceneryTheme::AutumnVale`].
        AutumnVale = "autumn_vale",
        /// [`SceneryTheme::CandyKingdom`].
        CandyKingdom = "candy_kingdom",
        /// [`SceneryTheme::DeepDarkBowl`].
        DeepDarkBowl = "deep_dark_bowl",
        /// [`SceneryTheme::MirrorSaltFlats`].
        MirrorSaltFlats = "mirror_salt_flats",
        /// [`SceneryTheme::MushroomCitadel`].
        MushroomCitadel = "mushroom_citadel",
        /// [`SceneryTheme::PaleMist`].
        PaleMist = "pale_mist",
        /// [`SceneryTheme::SkylightCavern`].
        SkylightCavern = "skylight_cavern",
        /// [`SceneryTheme::SulfurSprings`].
        SulfurSprings = "sulfur_springs",
        /// [`SceneryTheme::VolcanicAtoll`].
        VolcanicAtoll = "volcanic_atoll",
        /// [`SceneryTheme::WaterfallBasin`].
        WaterfallBasin = "waterfall_basin",
        /// [`SceneryTheme::InkWash`].
        InkWash = "ink_wash",
    }
}

impl SceneryChoice {
    /// The theme this choice names; `None` for [`SceneryChoice::Random`]
    /// and [`SceneryChoice::Off`].
    pub const fn theme(self) -> Option<SceneryTheme> {
        match self {
            SceneryChoice::Random | SceneryChoice::Off => None,
            SceneryChoice::AuroraIsles => Some(SceneryTheme::AuroraIsles),
            SceneryChoice::CrystalCanyon => Some(SceneryTheme::CrystalCanyon),
            SceneryChoice::Glowmire => Some(SceneryTheme::Glowmire),
            SceneryChoice::Frostfall => Some(SceneryTheme::Frostfall),
            SceneryChoice::GlassDunes => Some(SceneryTheme::GlassDunes),
            SceneryChoice::BasaltDeltas => Some(SceneryTheme::BasaltDeltas),
            SceneryChoice::CoralSkyreef => Some(SceneryTheme::CoralSkyreef),
            SceneryChoice::CherryTerraces => Some(SceneryTheme::CherryTerraces),
            SceneryChoice::ChessboardCitadel => Some(SceneryTheme::ChessboardCitadel),
            SceneryChoice::SunkenRuins => Some(SceneryTheme::SunkenRuins),
            SceneryChoice::EndArchipelago => Some(SceneryTheme::EndArchipelago),
            SceneryChoice::HoneycombCliffs => Some(SceneryTheme::HoneycombCliffs),
            SceneryChoice::RedwoodGorge => Some(SceneryTheme::RedwoodGorge),
            SceneryChoice::CloudSea => Some(SceneryTheme::CloudSea),
            SceneryChoice::AutumnVale => Some(SceneryTheme::AutumnVale),
            SceneryChoice::CandyKingdom => Some(SceneryTheme::CandyKingdom),
            SceneryChoice::DeepDarkBowl => Some(SceneryTheme::DeepDarkBowl),
            SceneryChoice::MirrorSaltFlats => Some(SceneryTheme::MirrorSaltFlats),
            SceneryChoice::MushroomCitadel => Some(SceneryTheme::MushroomCitadel),
            SceneryChoice::PaleMist => Some(SceneryTheme::PaleMist),
            SceneryChoice::SkylightCavern => Some(SceneryTheme::SkylightCavern),
            SceneryChoice::SulfurSprings => Some(SceneryTheme::SulfurSprings),
            SceneryChoice::VolcanicAtoll => Some(SceneryTheme::VolcanicAtoll),
            SceneryChoice::WaterfallBasin => Some(SceneryTheme::WaterfallBasin),
            SceneryChoice::InkWash => Some(SceneryTheme::InkWash),
        }
    }
}

/// A landscape the host can generate. Each looks nothing like the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SceneryTheme {
    /// Floating islands of cherry and azalea in three tiers under a violet
    /// night sky, waterfalls falling off their edges into nothing, and
    /// glass curtains of aurora high above.
    AuroraIsles,
    /// Terraced mesas of banded terracotta round a turquoise river at
    /// dusk, crowned with leaning spires of amethyst.
    CrystalCanyon,
    /// A teal marsh at nightfall under giant red, brown, warped and crimson
    /// mushrooms, fireflies over the water.
    Glowmire,
    /// A frozen lake in a ring of sharp snowy ridges, packed-ice spikes
    /// everywhere, snow falling.
    Frostfall,
    /// Wind-swept sand and stained-glass dunes with quartz shards and oasis
    /// pools under an emerald green sky.
    GlassDunes,
    /// Stepped basalt columns and obsidian needles round glowing lava
    /// rivers at midnight under falling ash.
    BasaltDeltas,
    /// A coral reef lifted into the air: terraced prismarine atolls and
    /// bright coral pillars under turquoise fog.
    CoralSkyreef,
    /// Flooded rice-paddy terraces climbing a mossy bowl with cherry blossom
    /// trees, bamboo and lanterns at sunrise.
    CherryTerraces,
    /// Giant alternating calcite and deepslate chessboard squares stepped
    /// into a citadel with rook towers and bishop spires.
    ChessboardCitadel,
    /// A clear turquoise lagoon hiding sunken stone-brick and prismarine
    /// ruins beneath mossy jungle cliffs.
    SunkenRuins,
    /// Floating end-stone and purpur islands over the open void in purple
    /// fog, with chorus spires and obsidian obelisks.
    EndArchipelago,
    /// Cellular hexagonal honeycomb cliffs with honey basins and ochre
    /// froglight bands around a golden nectar lake.
    HoneycombCliffs,
    /// A deep misty podzol canyon with a stream and colossal ancient
    /// redwoods rising above the gorge walls.
    RedwoodGorge,
    /// A rolling sea of white wool and snow clouds beneath the arena,
    /// pierced by jagged alpine peaks.
    CloudSea,
    /// Crimson, orange and gold poplar woods climbing steep ridges round a misty bronze river at sunset.
    AutumnVale,
    /// Pastel sugar hills round a strawberry lake, with candy-cane pillars and glowing lollipop trees under a cotton-candy sky.
    CandyKingdom,
    /// A cavernous amphitheatre of deepslate and living sculk, with colossal bone-block rib arches in cyan-lit midnight darkness.
    DeepDarkBowl,
    /// Bright cracked salt polygons holding shallow mirror-blue water under tall white salt-crystal ridges in lavender twilight.
    MirrorSaltFlats,
    /// A vertical city of colossal tiered mushroom caps and stem towers with shroomlight windows above a mycelium bowl at indigo dusk.
    MushroomCitadel,
    /// Pale-oak gothic woods in thick silver-grey fog, with glowing creaking hearts, pale moss and eyeblossoms round a dark tarn.
    PaleMist,
    /// A lush moss, azalea and dripstone cavern with its roof ripped off, hanging glowstone chandeliers and crystal pools in sunlit shafts.
    SkylightCavern,
    /// Geothermal yellow-sulfur and crimson sinter terraces holding steaming turquoise acid pools, spiked with sulfur spires.
    SulfurSprings,
    /// A ring of steep black basalt and obsidian volcanic cones with glowing lava craters round a black-sand lagoon under fiery twilight ash.
    VolcanicAtoll,
    /// A concentric amphitheatre of stepped limestone and mossy cliffs pouring wide curtains of water down every ledge into an emerald plunge pool.
    WaterfallBasin,
    /// A Chinese ink painting: black-crested karst peaks fading into white mist over a white lake, great crooked cherry trees the only colour.
    InkWash,
}

impl SceneryTheme {
    /// Every theme, in the order the host lists them.
    pub const ALL: [SceneryTheme; 25] = [
        SceneryTheme::AuroraIsles,
        SceneryTheme::CrystalCanyon,
        SceneryTheme::Glowmire,
        SceneryTheme::Frostfall,
        SceneryTheme::GlassDunes,
        SceneryTheme::BasaltDeltas,
        SceneryTheme::CoralSkyreef,
        SceneryTheme::CherryTerraces,
        SceneryTheme::ChessboardCitadel,
        SceneryTheme::SunkenRuins,
        SceneryTheme::EndArchipelago,
        SceneryTheme::HoneycombCliffs,
        SceneryTheme::RedwoodGorge,
        SceneryTheme::CloudSea,
        SceneryTheme::AutumnVale,
        SceneryTheme::CandyKingdom,
        SceneryTheme::DeepDarkBowl,
        SceneryTheme::MirrorSaltFlats,
        SceneryTheme::MushroomCitadel,
        SceneryTheme::PaleMist,
        SceneryTheme::SkylightCavern,
        SceneryTheme::SulfurSprings,
        SceneryTheme::VolcanicAtoll,
        SceneryTheme::WaterfallBasin,
        SceneryTheme::InkWash,
    ];

    /// Its name in lower case, as the host and the setting know it.
    pub const fn name(self) -> &'static str {
        match self {
            SceneryTheme::AuroraIsles => "aurora_isles",
            SceneryTheme::CrystalCanyon => "crystal_canyon",
            SceneryTheme::Glowmire => "glowmire",
            SceneryTheme::Frostfall => "frostfall",
            SceneryTheme::GlassDunes => "glass_dunes",
            SceneryTheme::BasaltDeltas => "basalt_deltas",
            SceneryTheme::CoralSkyreef => "coral_skyreef",
            SceneryTheme::CherryTerraces => "cherry_terraces",
            SceneryTheme::ChessboardCitadel => "chessboard_citadel",
            SceneryTheme::SunkenRuins => "sunken_ruins",
            SceneryTheme::EndArchipelago => "end_archipelago",
            SceneryTheme::HoneycombCliffs => "honeycomb_cliffs",
            SceneryTheme::RedwoodGorge => "redwood_gorge",
            SceneryTheme::CloudSea => "cloud_sea",
            SceneryTheme::AutumnVale => "autumn_vale",
            SceneryTheme::CandyKingdom => "candy_kingdom",
            SceneryTheme::DeepDarkBowl => "deep_dark_bowl",
            SceneryTheme::MirrorSaltFlats => "mirror_salt_flats",
            SceneryTheme::MushroomCitadel => "mushroom_citadel",
            SceneryTheme::PaleMist => "pale_mist",
            SceneryTheme::SkylightCavern => "skylight_cavern",
            SceneryTheme::SulfurSprings => "sulfur_springs",
            SceneryTheme::VolcanicAtoll => "volcanic_atoll",
            SceneryTheme::WaterfallBasin => "waterfall_basin",
            SceneryTheme::InkWash => "ink_wash",
        }
    }

    /// The theme a name means; `None` for none.
    pub fn named(name: &str) -> Option<SceneryTheme> {
        Self::ALL.into_iter().find(|theme| theme.name() == name)
    }
}

/// One landscape, exactly: a theme, the seed that shapes it (the same seed
/// gives the same landscape), and the cylinder it keeps clear (see the
/// module documentation).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scenery {
    /// Which landscape.
    pub theme: SceneryTheme,
    /// What shapes it: the same theme and seed give the same landscape.
    pub seed: u64,
    /// The keep-out cylinder's radius in blocks, from the middle of the
    /// spawn block's column. The host takes it as at least
    /// [`Scenery::MIN_RADIUS`].
    pub radius: f64,
    /// Nothing of the landscape is above this height inside the cylinder.
    pub below: i32,
}

impl Scenery {
    /// The narrowest keep-out the host takes: the spawn's own few chunks.
    pub const MIN_RADIUS: f64 = 8.0;

    /// How far under a game's void line ([`crate::Rules::void_below`]) the
    /// cylinder starts: a player who falls from the arena is caught by the
    /// void well before anything of the landscape, and sees nothing right
    /// under the arena's edge.
    pub const UNDER_VOID: i32 = 16;

    /// A landscape round an arena whose players fall out below
    /// `void_below`: keep-out `radius`, clear from [`Scenery::UNDER_VOID`]
    /// blocks under the void line.
    pub fn around(theme: SceneryTheme, seed: u64, radius: f64, void_below: i32) -> Self {
        Self { theme, seed, radius, below: void_below.saturating_sub(Self::UNDER_VOID) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Choice;

    #[test]
    fn every_theme_has_a_choice_of_the_same_name_and_back() {
        for theme in SceneryTheme::ALL {
            let choice = SceneryChoice::from_id(theme.name()).unwrap_or_else(|| panic!("{theme:?}"));
            assert_eq!(choice.theme(), Some(theme));
            assert_eq!(SceneryTheme::named(theme.name()), Some(theme));
        }
        assert_eq!(SceneryChoice::IDS.len(), SceneryTheme::ALL.len() + 2);
        assert_eq!(SceneryChoice::Random.theme(), None);
        assert_eq!(SceneryChoice::Off.theme(), None);
    }

    #[test]
    fn around_a_void_line_the_cylinder_starts_sixteen_under_it() {
        let scenery = Scenery::around(SceneryTheme::Glowmire, 7, 30.0, 60);
        assert_eq!((scenery.below, scenery.radius, scenery.seed), (44, 30.0, 7));
        assert_eq!(Scenery::around(SceneryTheme::Glowmire, 7, 30.0, i32::MIN).below, i32::MIN);
    }
}
