//! The pre-start check: whether the next game may start, and why not.
//!
//! A list of [`Check`]s, each a [`CheckLevel`] and a reason in the reader's
//! language; the overall level is the worst of them, and no check at all
//! is [`CheckLevel::Success`]. The owner chose three levels (2026-12-06):
//! two would lose "start anyway", and a level for a fact that blocks
//! nothing would only repeat what a line on the Room page says.
//!
//! - **Success**: the lobby's countdown runs by itself.
//! - **Warning**: a longer countdown, which says the warning
//!   ([`crate::lobby::WARNED_COUNTDOWN`]); the host starts at once, confirming
//!   it — a second `/start` within [`crate::lobby::START_CONFIRM`], or **Start anyway** on
//!   the room menu.
//! - **Failure**: nothing starts the game, `/start` included.
//!
//! # What is checked
//!
//! The platform checks what it can without knowing a game's rules:
//!
//! - **Head count**: fewer players than the lobby's `min_players` is a
//!   Failure, saying how many more are needed.
//! - **Teams**, for a game playing the SDK's teams with a team count on:
//!   the teams the next game's start will deal ([`team_layout::next_deal`],
//!   the same code as the deal itself), not the lobby's as they stand,
//!   since [`crate::TeamPick::Auto`] deals everybody again at the start.
//!   Fewer than two teams with players is a Failure: such a game ends at
//!   once. Beside two or more with players, an empty team is a Warning,
//!   and so are teams whose sizes differ by two or more ("uneven"): a
//!   difference of one is what an odd head count gives. The empty ones are
//!   left out of that comparison, as their own Warning says it already.
//!
//! The game adds its own through [`crate::GameSetup::validate`], read with
//! the values the next game starts with and the teams it will be dealt
//! ([`NextGame`]); the platform's come first within a level.
//!
//! Not checked yet:
//!
//! - a session member who dropped out and may still reconnect: sessions
//!   live in the director, which waits on the move to 26.4;
//! - a player who declined a pack the game needs: no game declares its
//!   pack required yet.
//!
//! # When
//!
//! There is no event for a changed setting or a team move, on purpose, so
//! the lobby checks again on every join and leave and once a second on its
//! action bar's timer; an evaluation is cheap. The open Room page is drawn
//! again only when the result differs from what it shows
//! (`settings_menu.rs`). An Ending's rematch starts only on Success and
//! goes back to the lobby otherwise, whose longer countdown a Warning gets.

use std::any::Any;

use kermis_lang::Text;

use crate::PlayerId;
use crate::room::State;
use crate::team_layout::{self, TeamMode};
use crate::tr;

/// How a check, or the whole list, stands: worse is greater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckLevel {
    /// Nothing in the way: the countdown runs by itself.
    Success,
    /// The game can be played, but something is worth a look: a longer
    /// countdown, unless the host starts it, confirming.
    Warning,
    /// The game cannot be played this way: nothing starts it.
    Failure,
}

/// One reason the next game should not start at once, or cannot start:
/// a [`CheckLevel::Warning`] or a [`CheckLevel::Failure`]. Success is no
/// check at all, so there is no constructor for it: a line saying "this is
/// fine" would only take room on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    level: CheckLevel,
    reason: Text,
}

impl Check {
    /// The host may start anyway, confirming it.
    pub fn warning(reason: impl Into<Text>) -> Self {
        Self { level: CheckLevel::Warning, reason: reason.into() }
    }

    /// Nothing starts the game while it holds.
    pub fn failure(reason: impl Into<Text>) -> Self {
        Self { level: CheckLevel::Failure, reason: reason.into() }
    }

    /// Warning or Failure.
    pub fn level(&self) -> CheckLevel {
        self.level
    }

    /// Why, in the reader's language.
    pub fn reason(&self) -> &Text {
        &self.reason
    }
}

/// The room as the next game would start with it, for a game's own checks
/// ([`crate::GameSetup::validate`]): everybody here, and the teams the
/// start will deal. Read-only, and the same names as [`crate::Room`]'s.
pub struct NextGame<'a> {
    players: &'a [PlayerId],
    mode: TeamMode,
    /// Each team slot, with its members in join order.
    teams: Vec<(u8, Vec<PlayerId>)>,
}

impl NextGame<'_> {
    /// Everybody in the room, in the order they joined: in a new game they
    /// all play.
    pub fn players(&self) -> &[PlayerId] {
        self.players
    }

    /// What the next game plays: the `teams` setting as it will be once
    /// what waits applies; [`TeamMode::Ffa`] for a game without the SDK's
    /// teams.
    pub fn team_mode(&self) -> TeamMode {
        self.mode
    }

    /// The ids of the teams the start will make, `team1`…`teamN`; none in a
    /// free-for-all.
    pub fn teams(&self) -> Vec<String> {
        self.teams.iter().map(|(slot, _)| team_layout::team_id(*slot)).collect()
    }

    /// Who the start will put on a team, in join order; nobody for a team
    /// it will not make.
    pub fn team_players(&self, id: &str) -> &[PlayerId] {
        let slot = self.teams.iter().find(|(slot, _)| team_layout::team_id(*slot) == id);
        slot.map_or(&[], |(_, members)| members.as_slice())
    }
}

/// A game's own checks, its settings type erased: the values the next game
/// starts with (the game's own struct, or `None` for a game with no
/// settings), and the room as it would start.
pub(crate) type Validate = Box<dyn Fn(Option<&dyn Any>, &NextGame) -> Vec<Check>>;

/// The overall level: the worst check's, Success for none.
pub(crate) fn level(checks: &[Check]) -> CheckLevel {
    checks.iter().map(Check::level).max().unwrap_or(CheckLevel::Success)
}

/// Every check on the room as it stands, the worst first, the platform's
/// before the game's within a level: see the module docs.
pub(crate) fn evaluate(state: &State) -> Vec<Check> {
    let mut checks = Vec::new();
    let here = state.players.len();
    let needed = state.min_players as usize;
    if here < needed {
        checks.push(Check::failure(tr!("kermis.global.check.players", count = needed - here)));
    }
    let deal = team_layout::next_deal(state);
    if let Some(teams) = &deal {
        checks.extend(team_checks(teams));
    }
    if let Some(validate) = &state.validate {
        let mode = team_layout::planned(state).map_or(TeamMode::Ffa, |(mode, _)| mode);
        let next = NextGame { players: &state.players, mode, teams: deal.unwrap_or_default() };
        let values = state.settings.as_ref().map(|live| live.upcoming_values());
        checks.extend(validate(values.as_ref().map(|values| values.as_any()), &next));
    }
    // Stable: the platform's stay before the game's.
    checks.sort_by_key(|check| std::cmp::Reverse(check.level));
    checks
}

/// The team checks on a deal: see the module docs.
fn team_checks(teams: &[(u8, Vec<PlayerId>)]) -> Vec<Check> {
    let filled: Vec<usize> = teams.iter().map(|(_, members)| members.len()).filter(|&size| size > 0).collect();
    if filled.len() < 2 {
        return vec![Check::failure(tr!("kermis.global.check.one_team"))];
    }
    let mut checks = Vec::new();
    let empty = teams.iter().filter(|(_, members)| members.is_empty()).map(|(slot, _)| team_layout::team_name(*slot));
    let empty = empty.reduce(|list, more| tr!("kermis.global.menu.list", list = list, more = more));
    if let Some(teams) = empty {
        checks.push(Check::warning(tr!("kermis.global.check.empty_teams", teams = teams)));
    }
    let (least, most) = (filled.iter().min().copied(), filled.iter().max().copied());
    if let (Some(least), Some(most)) = (least, most)
        && most - least >= UNEVEN
    {
        checks.push(Check::warning(tr!("kermis.global.check.uneven", most = most, least = least)));
    }
    checks
}

/// The difference in size between the largest and the smallest team with
/// players that makes teams uneven. One is what an odd head count gives
/// (five players in two teams) and is no warning. Decided without the
/// owner (`docs/spec-pre-start-check.md`).
const UNEVEN: usize = 2;
