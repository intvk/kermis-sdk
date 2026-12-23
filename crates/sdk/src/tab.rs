//! The Tab list (`docs/spec-message-places.md`, part 3) on the game's side:
//! a closer look at the score, held on a key.
//!
//! A game says two things and no more: how its players stand
//! ([`crate::Room::standing`]: each one's score and whether they are out)
//! and which round is on ([`crate::Room::round`]). The SDK puts the standing
//! in order — by score, highest first, and in a team game team by team, in
//! one list — and writes the line under the server's name itself, from what
//! it knows: the game and its round, or in the lobby whose room it is, how
//! many are in and the next game. The host draws the rest: the name, the
//! points beside each name, who is out in grey, and the lines under the
//! names (the key that opens the menu, the address for friends).
//!
//! The line is worked out at the end of every tick and goes to the host
//! only when it reads differently ([`sync`]), so a join, a new round or a
//! game that starts shows at once without a call of its own.

use kermis_lang::{Lang, PerLang, Text};

use crate::PlayerId;
use crate::host::Host;
use crate::room::State;
use crate::strings::GAME_PREFIX;
use crate::tr;

/// Between two parts of the line under the server's name.
const SEPARATOR: &str = " \u{b7} ";

/// One player's row in the Tab list, as the host is told it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabRow {
    /// Who.
    pub player: PlayerId,
    /// The number beside their name; none for none.
    pub score: Option<i32>,
    /// Out of the game, or of the round: drawn in grey.
    pub out: bool,
}

/// How a game's players stand, for the Tab list ([`crate::Room::standing`]):
/// each player's score and whether they are out, in any order. The SDK sorts
/// it: by score, highest first, ties in the order given; in a team game team
/// by team, the team with the highest score first, ties in the order the
/// teams were made, each team's members sorted as above, and whoever is on no
/// team after the teams. A team's score is the sum of its members' unless the
/// game gives one ([`Standing::team`]): a leaver's points, say, still count
/// for their team.
///
/// ```
/// # use kermis_sdk::Standing;
/// # let (alice, bob) = (kermis_sdk::PlayerId::from_raw(1), kermis_sdk::PlayerId::from_raw(2));
/// let standing = Standing::new().player(alice, 3, false).player(bob, 5, true);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    rows: Vec<TabRow>,
    teams: Vec<(String, i64)>,
}

impl Standing {
    /// Nobody yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A player's row: their score (`None` for no number) and whether they
    /// are out. A second row of one player takes the first one's place.
    pub fn player(mut self, player: PlayerId, score: impl Into<Option<i32>>, out: bool) -> Self {
        let row = TabRow { player, score: score.into(), out };
        match self.rows.iter_mut().find(|known| known.player == player) {
            Some(known) => *known = row,
            None => self.rows.push(row),
        }
        self
    }

    /// A team's score, in place of the sum of its members'.
    pub fn team(mut self, id: impl Into<String>, score: i64) -> Self {
        let id = id.into();
        self.teams.retain(|(known, _)| *known != id);
        self.teams.push((id, score));
        self
    }
}

/// The lines above the names, as the host is told them: everything but the
/// server's own name, which the host draws as each client can.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabHeader {
    /// The line under the name, rendered: the game, and its round, or in
    /// the lobby how many are in of how many can be.
    pub line: String,
}

/// What the SDK keeps of the Tab list.
#[derive(Debug, Default)]
pub(crate) struct Tab {
    /// The round on, and how many the game has if it knows: told by the
    /// game ([`crate::Room::round`]), forgotten when a game ends.
    pub round: Option<(u32, Option<u32>)>,
    /// The header the host was last told.
    shown: Option<PerLang<TabHeader>>,
}

/// The rows of a standing in the Tab list's order, of players in the room
/// only.
pub(crate) fn ordered(state: &State, standing: &Standing) -> Vec<TabRow> {
    let mut rows: Vec<TabRow> =
        standing.rows.iter().filter(|row| state.players.contains(&row.player)).copied().collect();
    let score = |row: &TabRow| i64::from(row.score.unwrap_or(i32::MIN));
    // Stable: the order given breaks every tie.
    rows.sort_by_key(|row| std::cmp::Reverse(score(row)));
    let teams = state.teams.ids();
    if !rows.iter().any(|row| state.teams.of(row.player).is_some()) {
        return rows;
    }
    let total = |team: &str| {
        let given = standing.teams.iter().find(|(id, _)| id == team).map(|&(_, score)| score);
        given.unwrap_or_else(|| {
            rows.iter().filter(|row| state.teams.of(row.player) == Some(team)).map(|row| score(row).max(0)).sum()
        })
    };
    let mut order: Vec<(usize, i64)> = teams.iter().enumerate().map(|(at, team)| (at, total(team))).collect();
    order.sort_by_key(|&(_, total)| std::cmp::Reverse(total));
    let place = |row: &TabRow| {
        let team = state.teams.of(row.player);
        let at = team.and_then(|team| teams.iter().position(|known| known == team));
        at.and_then(|at| order.iter().position(|&(team, _)| team == at)).unwrap_or(order.len())
    };
    rows.sort_by_key(place);
    rows
}

/// The header as the room stands: `title` is the game's name, `lobby` the
/// most players it takes while no game is on. Whose room it is goes unsaid:
/// the crown shows it.
fn header(state: &State, title: Option<&Text>, lobby: Option<u32>) -> PerLang<TabHeader> {
    let mut parts: Vec<Text> = title.cloned().into_iter().collect();
    if let Some(most) = lobby {
        parts.push(Text::plain(format!("{}/{most}", state.players.len())));
    } else {
        parts.extend(state.tab.round.map(|round| match round {
            (round, Some(rounds)) => tr!("kermis.global.tab.round", round = round, rounds = rounds),
            (round, None) => tr!("kermis.global.tab.round_open", round = round),
        }));
    }
    PerLang::new(|lang| {
        let words: Vec<String> = parts.iter().map(|part| state.strings.text(lang, part)).collect();
        TabHeader { line: words.join(SEPARATOR) }
    })
}

/// Tell the host the header if it reads otherwise than the one it has.
/// `game` is the game's id ([`crate::GameSetup::id`]): its name is told if
/// its strings have it, which is in English at least.
pub(crate) fn sync(state: &mut State, host: &mut dyn Host, game: Option<&str>, lobby: Option<u32>) {
    let key = game.map(|id| format!("{GAME_PREFIX}{id}.title"));
    let named = key.filter(|key| state.strings.has(Lang::En, key));
    let title = named.map(Text::derived);
    let header = header(state, title.as_ref(), lobby);
    if state.tab.shown.as_ref() != Some(&header) {
        host.tab_header(&header);
        state.tab.shown = Some(header);
    }
}

#[cfg(test)]
#[path = "tab_tests.rs"]
mod tests;
