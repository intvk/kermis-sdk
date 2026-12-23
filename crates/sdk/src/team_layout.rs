//! Teams as the platform's: a game says which team modes it plays
//! ([`crate::GameSetup::teams`]), and the SDK owns the rest — two settings
//! of its own, who is on which team across games, and `/team`.
//!
//! # Settings
//!
//! A team-capable game's schema gains two settings of the SDK's, beside
//! the game's own and handled by the same code (`staging.rs`): `teams`, a
//! free-for-all or a team count, only the options the game supports
//! ([`TeamMode`]), and `team_pick`, who puts players on teams
//! ([`TeamPick`]). Both apply from the next game, are on the basic page and
//! are the host's to change; a game's presets may set them. Their words
//! are the SDK's: `kermis.global.setting.<key>`,
//! `kermis.global.setting.<key>.doc`, `kermis.global.choice.<key>.<option>`
//! (and the option's `.doc`).
//!
//! # The layout
//!
//! Which team slot (1 to the team count) each player is in, kept across
//! games: not the game's teams, which every new game dissolves. The SDK
//! makes the teams from it itself — ids `team1`…`teamN`, a fixed palette
//! in order ([`PALETTE`]), names in each reader's language — when the room
//! opens, on every way back to the lobby, and at every game's start before
//! the game's `on_start`, so `on_start` sees them.
//!
//! - A newcomer goes into the smallest team, the lowest slot on a tie; a
//!   leaver drops out.
//! - A new team count deals everybody again at once, and
//!   [`TeamPick::Auto`] at every game's start: by join order, round-robin.
//!   The layout is the next game's, so it follows the settings as they will
//!   be once what waits applies: a count changed in the lobby shows there
//!   at once, and a pick made after a change lasts into the game.
//! - In the lobby a move shows at once; during a game it moves the player
//!   in the layout only, and the game's teams stay as they are until the
//!   next game starts.
//! - A free-for-all makes no teams and leaves the layout alone: back to
//!   the same count, it is as it was, minus leavers, plus newcomers dealt
//!   into the smallest teams.
//! - A team count taken back — undone, or set back by hand before a game was played with it — brings
//!   back the arrangement the new count's deal replaced (`staging.rs`, Undo),
//!   minus leavers, plus newcomers placed as ever.
//!
//! # `/team`
//!
//! `/team` lists the teams, their members and who picks; `/team <team>`
//! moves the player themself (only with [`TeamPick::Free`]);
//! `/team <player> <team>` is the host moving anybody ([`TeamPick::Free`]
//! or [`TeamPick::Host`]). A team is named by its slot number, its id or
//! its name in any language. One rule decides who may move whom,
//! [`may_move`]; one door moves, [`move_to`]: the room menu's Players page
//! is to use the same two.

use std::ops::RangeInclusive;

use kermis_lang::{Arg, Lang, Text};

use crate::answer::{Answer, Mark, typed};
use crate::display::Color;
use crate::host::Host;
use crate::notice::Notice;
use crate::room::{Room, State};
use crate::settings::{Applies, Edit, Kind, SettingValue, Shape, Spec, Tier, Value};
use crate::talk::Command;
use crate::{Choice, PlayerId, tr};

/// The SDK's team settings, by key.
pub(crate) const TEAMS: &str = "teams";
pub(crate) const TEAM_PICK: &str = "team_pick";
/// Both, for the checks and the key derivation in `staging.rs`.
pub(crate) const KEYS: [&str; 2] = [TEAMS, TEAM_PICK];

/// The SDK's command for teams.
pub(crate) const COMMAND: &str = "team";

/// The colours the SDK's teams take, slot 1 first. Each a legacy chat
/// colour (a team's colour is its name tag's and its chat's), light enough
/// to read on the room menu's dark window and on a name tag, and told apart
/// from the others: the four first, then aqua, light purple, gold and gray.
/// Not white (a name tag with no team), nor the dark ones (dark blue, dark
/// red, dark purple, dark gray, black: unreadable on the dark window), nor
/// dark green and dark aqua (too near green and aqua).
pub const PALETTE: [Color; 8] =
    [Color::Red, Color::Blue, Color::Green, Color::Yellow, Color::Aqua, Color::LightPurple, Color::Gold, Color::Gray];

/// Teams the SDK makes at most: one per colour of [`PALETTE`], so no two
/// look the same. Grows with the palette (and the options of
/// [`TeamMode`], and the names in `lang/*.json`).
pub const MAX_TEAM_SLOTS: u8 = PALETTE.len() as u8;

/// Teams a team mode has at least: one team is nobody's opponent.
const MIN_TEAM_SLOTS: u8 = 2;

// A colour more is a count more: `MODE_IDS` and `FFA_AND` grow with it.
const _: () = assert!(MODE_IDS.len() == MAX_TEAM_SLOTS as usize && FFA_AND.len() == MODE_IDS.len() - 1);

/// Which team modes a game plays ([`crate::GameSetup::teams`]).
///
/// A range, not a list: every game so far that plays two teams plays three
/// as well if the arena holds them, and a list would let a game declare a
/// gap the menu would then have to explain. `RangeInclusive` so a game
/// writes `TeamSupport::Both(2..=4)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TeamSupport {
    /// Every player for themselves only: the SDK adds no setting and makes
    /// no team; a game making teams of its own does so as it always has.
    #[default]
    FfaOnly,
    /// Teams only, of any count in the range: the default is its least.
    Teams(RangeInclusive<u8>),
    /// A free-for-all or teams of any count in the range: the default is
    /// the free-for-all. A game that wants teams by default says so in its
    /// presets, the default one ([`crate::DEFAULT_PRESET`]) included:
    /// `Preset::new("classic", 1).set("teams", TeamMode::Teams(2))`.
    Both(RangeInclusive<u8>),
}

impl TeamSupport {
    /// Whether the free-for-all is an option, and the team counts; `None`
    /// for [`TeamSupport::FfaOnly`].
    fn counts(&self) -> Option<(bool, u8, u8)> {
        match self {
            TeamSupport::FfaOnly => None,
            TeamSupport::Teams(range) => Some((false, *range.start(), *range.end())),
            TeamSupport::Both(range) => Some((true, *range.start(), *range.end())),
        }
    }

    /// Whether the SDK owns the game's teams.
    pub(crate) fn is_declared(&self) -> bool {
        self.counts().is_some()
    }

    /// The SDK's settings for this support, with their defaults; none for
    /// [`TeamSupport::FfaOnly`]. A range outside 2 to [`MAX_TEAM_SLOTS`],
    /// or an empty one, is why the room refuses to open.
    pub(crate) fn settings(&self) -> Result<Vec<(Spec, Value)>, String> {
        let Some((ffa, least, most)) = self.counts() else { return Ok(Vec::new()) };
        if least < MIN_TEAM_SLOTS || most > MAX_TEAM_SLOTS || least > most {
            return Err(format!(
                "teams: {self:?}, but a team count is from {MIN_TEAM_SLOTS} to {MAX_TEAM_SLOTS} (GameSetup::teams)"
            ));
        }
        let spec = |key, options| Spec {
            key,
            kind: Kind::Choice { options },
            applies: Applies::NextGame,
            tier: Tier::Basic,
            edit: Edit::Host,
            when: None,
        };
        let mode = if ffa { TeamMode::Ffa } else { TeamMode::Teams(least) };
        Ok(vec![
            (spec(TEAMS, mode_options(ffa, least, most)), mode.to_value()),
            (spec(TEAM_PICK, TeamPick::IDS), TeamPick::Free.to_value()),
        ])
    }
}

/// Every option of `teams`, the free-for-all first: a count for each
/// from [`MIN_TEAM_SLOTS`] to [`MAX_TEAM_SLOTS`].
const MODE_IDS: &[&str] = &["ffa", "2", "3", "4", "5", "6", "7", "8"];

/// The free-for-all followed by the counts from each least count on
/// (`FFA_AND[least - 2]`), for [`mode_options`]: a schema's options are a
/// static slice, and only from two do the counts run on from the
/// free-for-all in [`MODE_IDS`].
const FFA_AND: [&[&str]; 7] = [
    &["ffa", "2", "3", "4", "5", "6", "7", "8"],
    &["ffa", "3", "4", "5", "6", "7", "8"],
    &["ffa", "4", "5", "6", "7", "8"],
    &["ffa", "5", "6", "7", "8"],
    &["ffa", "6", "7", "8"],
    &["ffa", "7", "8"],
    &["ffa", "8"],
];

/// The options of `teams` a support offers, from [`MODE_IDS`]: the
/// free-for-all if it is one, then the counts in order. A static slice, as
/// a schema's options are. `least` and `most` are checked: from
/// [`MIN_TEAM_SLOTS`] to [`MAX_TEAM_SLOTS`], in order.
fn mode_options(ffa: bool, least: u8, most: u8) -> &'static [&'static str] {
    let (least, most) = (usize::from(least), usize::from(most));
    if ffa { &FFA_AND[least - 2][..=most - least + 1] } else { &MODE_IDS[least - 1..most] }
}

/// What a game plays now: a free-for-all, or this many teams
/// ([`crate::Room::team_mode`]). The value of the `teams` setting, so a
/// preset sets it: `Preset::new("duo", 1).set("teams", TeamMode::Teams(2))`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamMode {
    /// Every player for themselves: no teams.
    Ffa,
    /// This many teams, `team1`…`teamN`.
    Teams(u8),
}

impl SettingValue for TeamMode {
    const SHAPE: Shape = Shape::Choice(MODE_IDS);

    fn to_value(&self) -> Value {
        match self {
            TeamMode::Ffa => Value::Choice(MODE_IDS[0]),
            TeamMode::Teams(count) => match MODE_IDS.get(usize::from(*count).wrapping_sub(1)) {
                Some(id) if *count >= MIN_TEAM_SLOTS => Value::Choice(id),
                // No option: a preset holding it is refused at open, naming
                // the count.
                _ => Value::Int(i64::from(*count)),
            },
        }
    }

    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Choice("ffa") => Some(TeamMode::Ffa),
            Value::Choice(id) => id.parse().ok().map(TeamMode::Teams),
            _ => None,
        }
    }
}

crate::choice! {
    /// Who puts players on teams: the value of the `team_pick` setting.
    pub enum TeamPick {
        /// Each player picks their own with `/team`; the host may move
        /// anybody.
        Free = "free",
        /// Only the host moves players.
        Host = "host",
        /// Nobody: the SDK deals everybody out at each game's start.
        Auto = "auto",
    }
}

/// Who is in which team slot, across games: see the module docs.
#[derive(Debug, Default, Clone)]
pub(crate) struct Layout {
    /// Each placed player and their slot (from 1), in the order they were
    /// placed, which is the room's join order: a move keeps a player's
    /// place.
    slots: Vec<(PlayerId, u8)>,
    /// The team count the slots were dealt for; `None` before any deal.
    dealt: Option<u8>,
}

impl Layout {
    fn slot_of(&self, player: PlayerId) -> Option<u8> {
        self.slots.iter().find(|(known, _)| *known == player).map(|&(_, slot)| slot)
    }

    /// Everybody again, by join order, round-robin.
    fn deal(&mut self, players: &[PlayerId], count: u8) {
        self.slots = players.iter().zip((1..=count).cycle()).map(|(&player, slot)| (player, slot)).collect();
        self.dealt = Some(count);
    }

    /// The slot with the fewest members, the lowest on a tie.
    fn smallest(&self, count: u8) -> u8 {
        let size = |slot| self.slots.iter().filter(|(_, known)| *known == slot).count();
        (1..=count).min_by_key(|&slot| size(slot)).unwrap_or(1)
    }

    /// A newcomer into the smallest team: the slot they went to; `None`
    /// for a player placed already, or before the layout was dealt for
    /// `count` (the deal then places them).
    fn place(&mut self, player: PlayerId, count: u8) -> Option<u8> {
        if self.dealt != Some(count) || self.slot_of(player).is_some() {
            return None;
        }
        let slot = self.smallest(count);
        self.slots.push((player, slot));
        Some(slot)
    }

    /// The layout as the teams are made from it (`game_start`: a game is
    /// starting): dealt again for a new count, and at a start under
    /// [`TeamPick::Auto`]; else its newcomers placed. One rule for the deal
    /// and for the pre-start check's look ahead at it ([`next_deal`]).
    fn arrange(&mut self, players: &[PlayerId], count: u8, pick: TeamPick, game_start: bool) {
        if self.dealt != Some(count) || (game_start && pick == TeamPick::Auto) {
            self.deal(players, count);
        } else {
            for &player in players {
                self.place(player, count);
            }
        }
    }

    /// This arrangement, kept from before a deal, for whoever is here now:
    /// leavers out, newcomers placed.
    fn brought_back(mut self, players: &[PlayerId]) -> Self {
        self.slots.retain(|(known, _)| players.contains(known));
        if let Some(count) = self.dealt {
            for &player in players {
                self.place(player, count);
            }
        }
        self
    }

    /// Each slot from 1 to `count` with its members, in the order they were
    /// placed.
    fn members(&self, count: u8) -> Vec<(u8, Vec<PlayerId>)> {
        let of = |slot| self.slots.iter().filter(|(_, known)| *known == slot).map(|&(player, _)| player).collect();
        (1..=count).map(|slot| (slot, of(slot))).collect()
    }

    /// A player into a slot, keeping their place in the order.
    fn put(&mut self, player: PlayerId, slot: u8) {
        match self.slots.iter_mut().find(|(known, _)| *known == player) {
            Some(known) => known.1 = slot,
            None => self.slots.push((player, slot)),
        }
    }

    /// A leaver drops out.
    pub(crate) fn forget(&mut self, player: PlayerId) {
        self.slots.retain(|(known, _)| *known != player);
    }
}

/// A slot's team id.
pub(crate) fn team_id(slot: u8) -> String {
    format!("team{slot}")
}

/// A slot's team name, in each reader's language: the colour's, plural
/// where a language says a team's name so («Красные»).
pub(crate) fn team_name(slot: u8) -> Text {
    match slot {
        1 => tr!("kermis.global.team.red"),
        2 => tr!("kermis.global.team.blue"),
        3 => tr!("kermis.global.team.green"),
        4 => tr!("kermis.global.team.yellow"),
        5 => tr!("kermis.global.team.aqua"),
        6 => tr!("kermis.global.team.light_purple"),
        7 => tr!("kermis.global.team.gold"),
        _ => tr!("kermis.global.team.gray"),
    }
}

/// The mode and the pick the room plays now; `None` for a game that
/// declared no team support. What [`crate::Room::team_mode`] tells the game.
pub(crate) fn modes(state: &State) -> Option<(TeamMode, TeamPick)> {
    read_modes(state, |live, key| live.value(key))
}

/// The mode and the pick the next game plays: what waits for it, else what
/// plays now. The layout is the next game's, so everything about it — who
/// goes where, who may move, the lobby's teams — reads these: a count
/// changed in the lobby shows there at once, and a pick made after it
/// lasts into the game.
pub(crate) fn planned(state: &State) -> Option<(TeamMode, TeamPick)> {
    read_modes(state, |live, key| live.upcoming(key))
}

fn read_modes(
    state: &State,
    read: impl Fn(&crate::staging::Live, &str) -> Option<Value>,
) -> Option<(TeamMode, TeamPick)> {
    state.layout.as_ref()?;
    let live = state.settings.as_ref()?;
    let mode = read(live, TEAMS).and_then(|value| TeamMode::from_value(&value))?;
    let pick = read(live, TEAM_PICK).and_then(|value| TeamPick::from_value(&value))?;
    Some((mode, pick))
}

/// A team setting may have changed (`/set`, `/preset`, the room menu):
/// the layout is dealt again at once for a new count, so moves made from
/// now on are for it, and in the lobby the teams show the change. The
/// arrangement a deal replaces is kept with the change that asked for it,
/// and one a change taken back gives back takes the layout's place.
pub(crate) fn settings_changed(
    state: &mut State,
    host: &mut dyn Host,
    before: Option<(TeamMode, TeamPick)>,
    lobby: bool,
) {
    let now = planned(state);
    let State { settings, layout, players, .. } = state;
    let (Some(live), Some(layout)) = (settings, layout) else { return };
    let returned = live.take_returned();
    if now == before {
        return;
    }
    let played = match now {
        Some((TeamMode::Teams(count), _)) => Some(count),
        _ => None,
    };
    // One for another count is of no use to this one.
    if let Some(returned) = returned.filter(|returned| played.is_none() || returned.dealt == played) {
        *layout = returned.brought_back(players);
    }
    if let Some(count) = played.filter(|_| layout.dealt != played) {
        // The first deal replaces nothing.
        if layout.dealt.is_some() {
            live.keep_layout(layout.clone());
        }
        layout.deal(players, count);
    }
    if lobby {
        sync(state, host, false);
    }
}

/// The layout onto the game's teams: the old teams dissolved, then, with
/// teams on, the layout dealt again if it must be (`game_start`: a game is
/// starting, where [`TeamPick::Auto`] deals) or its newcomers placed, and
/// the teams made from it. Nothing for a game that declared no support.
pub(crate) fn sync(state: &mut State, host: &mut dyn Host, game_start: bool) {
    // At a game's start what waited has applied: the planned modes are the
    // live ones. In the lobby they are what the coming game plays.
    let Some((mode, pick)) = planned(state) else { return };
    for player in state.teams.clear() {
        host.set_team(player, None);
    }
    let TeamMode::Teams(count) = mode else { return };
    let players = state.players.clone();
    let layout = state.layout.as_mut().expect("checked by planned");
    layout.arrange(&players, count, pick, game_start);
    let slots = layout.slots.clone();
    let mut room = Room::new(host, state);
    for slot in 1..=count {
        room.team_create(team_id(slot), team_name(slot), PALETTE[usize::from(slot) - 1]);
    }
    for (player, slot) in slots {
        room.team_join(player, &team_id(slot));
    }
}

/// The teams the next game's start will deal ([`sync`] at a start), each
/// slot with its members in join order, worked out on a copy of the layout
/// by the deal's own code: everybody here plays in a new game, and what
/// waits for it has applied by then ([`planned`]). `None` without teams on
/// (no support, or a free-for-all). For the pre-start check (`check.rs`).
pub(crate) fn next_deal(state: &State) -> Option<Vec<(u8, Vec<PlayerId>)>> {
    let Some((TeamMode::Teams(count), pick)) = planned(state) else { return None };
    let mut layout = state.layout.clone()?;
    layout.arrange(&state.players, count, pick, true);
    Some(layout.members(count))
}

/// A player came in: into the smallest team of the layout, and in the
/// lobby onto that team at once.
pub(crate) fn joined(state: &mut State, host: &mut dyn Host, player: PlayerId, lobby: bool) {
    let Some((TeamMode::Teams(count), _)) = planned(state) else { return };
    let layout = state.layout.as_mut().expect("checked by planned");
    if let Some(slot) = layout.place(player, count)
        && lobby
    {
        Room::new(host, state).team_join(player, &team_id(slot));
    }
}

/// Why a player may not move another (or themself) between teams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveRefusal {
    /// A free-for-all: there are no teams.
    Ffa,
    /// The SDK deals the teams: nobody picks.
    Auto,
    /// Only the host moves this player under this pick.
    NotHost,
}

/// Who may move whom: the one rule, for `/team` and the room menu alike.
/// With teams on and [`TeamPick::Free`] a player moves themself and the
/// host anybody; with [`TeamPick::Host`] the host anybody, themself
/// included; with [`TeamPick::Auto`] nobody.
pub(crate) fn may_move(state: &State, mover: PlayerId, player: PlayerId) -> Result<(), MoveRefusal> {
    match planned(state) {
        None | Some((TeamMode::Ffa, _)) => Err(MoveRefusal::Ffa),
        Some((_, TeamPick::Auto)) => Err(MoveRefusal::Auto),
        _ if state.hosts(mover) => Ok(()),
        Some((_, TeamPick::Free)) if mover == player => Ok(()),
        _ => Err(MoveRefusal::NotHost),
    }
}

/// Who is where: each team slot of the mode the room plays now, with its
/// members in join order; empty in a free-for-all.
pub(crate) fn lineup(state: &State) -> Vec<(u8, Vec<PlayerId>)> {
    let (Some((TeamMode::Teams(count), _)), Some(layout)) = (planned(state), &state.layout) else {
        return Vec::new();
    };
    layout.members(count)
}

/// Move a player into a team slot, if [`may_move`] lets `mover`: in the
/// layout, and in the lobby onto the team at once; during a game the
/// game's teams stay until the next one. Whoever is put on another team by
/// somebody else is told it ([`Notice`]). `Ok` is the answer saying when, for
/// the mover; `Err` why nothing moved.
pub(crate) fn move_to(
    state: &mut State,
    host: &mut dyn Host,
    mover: PlayerId,
    player: PlayerId,
    slot: u8,
    lobby: bool,
) -> Result<Text, Text> {
    may_move(state, mover, player).map_err(refused)?;
    let Some((TeamMode::Teams(count), _)) = planned(state) else { return Err(refused(MoveRefusal::Ffa)) };
    if !(1..=count).contains(&slot) {
        return Err(no_team(&slot.to_string(), count));
    }
    let layout = state.layout.as_mut().expect("checked by planned");
    let another = layout.slot_of(player) != Some(slot);
    layout.put(player, slot);
    let mut room = Room::new(host, state);
    let (name, team) = (Arg::name(room.name(player)), team_name(slot));
    let done = if lobby {
        room.team_join(player, &team_id(slot));
        tr!("kermis.global.team.moved", name = name, team = team)
    } else {
        tr!("kermis.global.team.moved_next_game", name = name, team = team)
    };
    if another && mover != player {
        let color = PALETTE[usize::from(slot) - 1];
        room.notice(player, &Notice::team(team_name(slot), color, !lobby, done.clone()));
    }
    Ok(done)
}

/// A refusal in words.
pub(crate) fn refused(refusal: MoveRefusal) -> Text {
    match refusal {
        MoveRefusal::Ffa => tr!("kermis.global.team.off"),
        MoveRefusal::Auto => tr!("kermis.global.team.refused.auto"),
        MoveRefusal::NotHost => tr!("kermis.global.team.refused.not_host"),
    }
}

/// "No such team", with the slots there are.
fn no_team(words: &str, count: u8) -> Text {
    tr!("kermis.global.team.no_team", team = typed(words), count = count)
}

/// `/team`, as the SDK declares it beside the game's commands.
pub(crate) fn command() -> Command {
    Command {
        name: COMMAND.to_string(),
        description: tr!("kermis.global.command.team"),
        perm: Default::default(),
        choices: Vec::new(),
    }
}

/// `/team`, `/team <team>` or `/team <player> <team>` from `player`:
/// the answer, in their language.
pub(crate) fn run(state: &mut State, host: &mut dyn Host, player: PlayerId, args: &str, lobby: bool) -> Answer {
    let lang = host.lang(player);
    let one = |state: &State, mark: Mark, text: Text| Answer::new(mark, [state.strings.line(lang, &text)]);
    let words: Vec<&str> = args.split_whitespace().collect();
    let (target, team) = match words.as_slice() {
        [] => return listing(state, host, lang, lobby),
        [team] => (player, *team),
        [name, team] => match state.players.iter().find(|&&known| host.name(known).eq_ignore_ascii_case(name)) {
            Some(&target) => (target, *team),
            None => return one(state, Mark::No, tr!("kermis.global.team.no_player", name = Arg::name(typed(name)))),
        },
        _ => return one(state, Mark::Info, tr!("kermis.global.team.usage")),
    };
    let count = match planned(state) {
        Some((TeamMode::Teams(count), _)) => count,
        _ => return one(state, Mark::No, refused(MoveRefusal::Ffa)),
    };
    // Who may comes first: a refusal says more than "no such team".
    if let Err(refusal) = may_move(state, player, target) {
        return one(state, Mark::No, refused(refusal));
    }
    let Some(slot) = slot_named(state, count, team) else {
        return one(state, Mark::No, no_team(team, count));
    };
    match move_to(state, host, player, target, slot, lobby) {
        Ok(answer) => one(state, Mark::Done, answer),
        Err(why) => one(state, Mark::No, why),
    }
}

/// The slot a player's word names: its number, its id, or its name in any
/// language, case aside.
fn slot_named(state: &State, count: u8, words: &str) -> Option<u8> {
    let folded = words.to_lowercase();
    (1..=count).find(|&slot| {
        words == slot.to_string()
            || folded == team_id(slot)
            || Lang::all().any(|lang| state.strings.text(lang, &team_name(slot)).to_lowercase() == folded)
    })
}

/// `/team`: who picks, then each team and its members; in a free-for-all
/// a line saying so.
fn listing(state: &State, host: &dyn Host, lang: Lang, lobby: bool) -> Answer {
    let say = |text: &Text| state.strings.line(lang, text);
    let Some((TeamMode::Teams(_), pick)) = planned(state) else {
        return Answer::new(Mark::Info, [say(&tr!("kermis.global.team.off"))]);
    };
    let pick = Text::derived(crate::staging::sdk_key(&format!("choice.{TEAM_PICK}.{}", pick.id())));
    let mut lines = vec![say(&tr!("kermis.global.team.header", pick = pick))];
    for (slot, members) in lineup(state) {
        let names: Vec<String> = members.iter().map(|&member| host.name(member)).collect();
        let members = if names.is_empty() { tr!("kermis.global.team.nobody").into() } else { Arg::Names(names) };
        lines.push(say(&tr!("kermis.global.team.entry", team = team_name(slot), players = members)));
    }
    if !lobby {
        lines.push(say(&tr!("kermis.global.team.next_game")));
    }
    Answer::new(Mark::Info, lines)
}

/// Every key of the SDK's own the team settings derive (`staging.rs`
/// builds them the same way), for the SDK's strings check: labels, docs,
/// options and the options' docs, of every option any support offers.
#[cfg(test)]
pub(crate) fn derived_keys() -> Vec<String> {
    let mut rests = Vec::new();
    for (key, options) in [(TEAMS, MODE_IDS), (TEAM_PICK, TeamPick::IDS)] {
        rests.push(format!("setting.{key}"));
        rests.push(format!("setting.{key}.doc"));
        rests.extend(options.iter().map(|option| format!("choice.{key}.{option}")));
    }
    rests.extend(TeamPick::IDS.iter().map(|option| format!("choice.{TEAM_PICK}.{option}.doc")));
    rests.iter().map(|rest| crate::staging::sdk_key(rest)).collect()
}
