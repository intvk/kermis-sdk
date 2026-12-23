//! [`Intro`]: the match intro, a step of a [`crate::Script`] (plan §5.7).
//!
//! What everybody here sees — players and spectators alike — is a flat
//! "match screen" over their own view, drawn by the host
//! ([`crate::Host::intro`]):
//!
//! - **With the room's pack**, a full-screen backdrop with nothing of the
//!   world behind it: the two sides' colours split on a slant (one colour
//!   for a free-for-all), light rays from the middle, the edges darkened.
//!   On it each side is a framed card in its colour holding its players'
//!   faces, their names under them when they fit, and the team's name; the
//!   cards slide in from the edges of the screen, and a big "VS" lands
//!   between them as they settle (a free-for-all shows "Get ready" there).
//! - **Without it**, a title of the players' faces with "VS" between the
//!   sides (one row for a free-for-all) and the team names in their colours
//!   under it ("Get ready" for a free-for-all). Too many faces for the
//!   title and they move to the smaller line under it, the team names
//!   taking the title.
//!
//! The faces are vanilla text, so they need no pack: behind a proxy they
//! are the players' own skins, offline each client looks the name up, as
//! for a mannequin ([`crate::Skin::Of`]).
//!
//! Then, if the game asked for one, a countdown takes the big line over the
//! same screen, and one second after "1" it all goes and the Script's next
//! step runs. The screen is the room's own titles and, with the pack,
//! full-screen effects ([`Room::post_effects`]): a player with the pack has
//! none after it, whatever they had before — a game that wants one back
//! sets it after the intro. Nothing else is touched: no block, no camera,
//! no mannequin. A game that wants the players still freezes them in its
//! Script ([`crate::Script::freeze_players`]).

use kermis_lang::PerLang;

use crate::PlayerId;
use crate::display::Color;
use crate::room::Room;
use crate::time::{Secs, Ticks};
use crate::tr;

/// How long an Intro holds its screen, unless [`Intro::lasting`] says
/// otherwise: long enough for the cards to slide in and to find yourself
/// on them.
pub const INTRO_LENGTH: Ticks = Secs(3);

/// How long the screen takes to leave once it is taken down
/// ([`IntroStep::End`]): the host fades it out and slides the cards back
/// to the edges they came in from, as fast as they came in, then turns its
/// backdrop off. The Script waits it out before its next step, so the game
/// goes on once the screen is gone.
pub const INTRO_EXIT: Ticks = Ticks(8);

/// The most players an Intro shows; players past it (in the order the
/// sides are named, each side in its own order) are left out, with a
/// warning in the room's log. Sixteen faces fill one line of the plain
/// title's smaller line, and one card row of the pack's screen (the host
/// measures both, `room/intro.rs`). Recompute with those widths.
pub const MAX_INTRO_PLAYERS: usize = 16;

/// The colour of a free-for-all's screen.
const FREE_FOR_ALL: Color = Color::Gold;

/// The match intro: see the module documentation. A step of a
/// [`crate::Script`] ([`crate::Script::intro`]).
///
/// ```
/// # use kermis_sdk::prelude::*;
/// # fn round(_: &mut Room) -> Next { Next::restart() }
/// Script::new()
///     .freeze_players()
///     .intro(Intro::teams(&["red", "blue"]).countdown(3))
///     .title("GO!")
///     .unfreeze_players()
///     .then(round);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Intro {
    sides: Sides,
    length: Ticks,
    countdown: u32,
}

#[derive(Debug, Clone, PartialEq)]
enum Sides {
    /// Team ids, looked up when the step runs.
    Teams(Vec<String>),
    Players(Vec<PlayerId>),
}

impl Intro {
    /// One side per team, by the teams' ids, left to right, each in its
    /// team's colour under the team's name, with "VS" between them. The
    /// teams are looked up when the step runs, so they must have been made
    /// ([`Room::team_create`]) by then; an id with no team, or a team with
    /// nobody playing on it, shows nothing. Spectators are not on the cards.
    pub fn teams(ids: &[&str]) -> Self {
        let mut teams: Vec<String> = Vec::new();
        for id in ids {
            if !teams.iter().any(|known| known == id) {
                teams.push((*id).to_string());
            }
        }
        Self::of(Sides::Teams(teams))
    }

    /// A free-for-all: these players on one card, in this order, with no
    /// "VS". Whoever has left or become a spectator by the time the step
    /// runs is not shown, and a player named twice is shown once.
    pub fn players(players: impl IntoIterator<Item = PlayerId>) -> Self {
        let mut list: Vec<PlayerId> = Vec::new();
        for player in players {
            if !list.contains(&player) {
                list.push(player);
            }
        }
        Self::of(Sides::Players(list))
    }

    fn of(sides: Sides) -> Self {
        Self { sides, length: INTRO_LENGTH, countdown: 0 }
    }

    /// Hold the screen for `length` instead of three seconds, before its
    /// countdown if it has one.
    pub fn lasting(mut self, length: Ticks) -> Self {
        self.length = length;
        self
    }

    /// After holding the screen, count down from `from` to 1 over it, one
    /// number a second with a tick sound, as [`crate::Script::countdown`]
    /// does and in the Script's style ([`crate::Script::countdown_style`]);
    /// the screen goes one second after "1". No countdown unless asked for;
    /// 0 is none.
    pub fn countdown(mut self, from: u32) -> Self {
        self.countdown = from;
        self
    }

    /// How long the screen holds before its countdown.
    pub(crate) fn length(&self) -> Ticks {
        self.length
    }

    /// Where the countdown starts; 0 for none.
    pub(crate) fn countdown_from(&self) -> u32 {
        self.countdown
    }

    /// Put the screen up, or say `false` if there is nobody to show: then
    /// nothing was sent.
    pub(crate) fn show(&self, room: &mut Room) -> bool {
        let sides = self.sides(room);
        if sides.is_empty() {
            return false;
        }
        let caption = tr!("kermis.global.intro.caption");
        let caption = PerLang::new(|lang| room.text(lang, &caption));
        room.intro(&IntroStep::Show(IntroScreen { sides, caption, length: self.length }));
        true
    }

    /// The sides as they stand now: who is still playing, at most
    /// [`MAX_INTRO_PLAYERS`] in all; a side with nobody is left out.
    fn sides(&self, room: &mut Room) -> Vec<IntroSide> {
        let playing = room.players();
        let mut sides: Vec<IntroSide> = match &self.sides {
            Sides::Players(list) => {
                let members = list.iter().copied().filter(|p| playing.contains(p)).collect();
                vec![IntroSide { color: FREE_FOR_ALL, name: None, members }]
            }
            Sides::Teams(ids) => ids
                .iter()
                .filter_map(|id| {
                    let team = room.team_look(id)?;
                    let members = room.team_players(id).into_iter().filter(|p| playing.contains(p)).collect();
                    let name = PerLang::new(|lang| room.text(lang, &team.name));
                    Some(IntroSide { color: team.color, name: Some(name), members })
                })
                .collect(),
        };
        sides.retain(|side| !side.members.is_empty());
        let total: usize = sides.iter().map(|side| side.members.len()).sum();
        if total > MAX_INTRO_PLAYERS {
            room.warn(&format!("Intro: {total} players; the intro shows the first {MAX_INTRO_PLAYERS}"));
            let mut left = MAX_INTRO_PLAYERS;
            for side in &mut sides {
                side.members.truncate(left);
                left -= side.members.len();
            }
            sides.retain(|side| !side.members.is_empty());
        }
        sides
    }
}

/// What the SDK asks of the host's match intro screen
/// ([`crate::Host::intro`]): put it up, take it down. Its countdown is the
/// host's countdown ([`crate::Host::countdown`]), which counts over the
/// screen while it is up.
#[derive(Debug, Clone, PartialEq)]
pub enum IntroStep {
    /// Put the screen up for everybody here now, in place of any intro
    /// screen before it.
    Show(IntroScreen),
    /// Take the screen down: over [`INTRO_EXIT`] it fades and its cards
    /// leave, then its titles go and the full-screen effects of whoever it
    /// set them for are off.
    End,
}

/// A match intro's screen, as the host draws it: see [`IntroStep::Show`].
#[derive(Debug, Clone, PartialEq)]
pub struct IntroScreen {
    /// The sides, left to right; never empty, and none of them empty.
    pub sides: Vec<IntroSide>,
    /// What a screen of one side says where "VS" would stand ("Get
    /// ready"), in every language: each player reads theirs.
    pub caption: PerLang<String>,
    /// How long the screen holds before its countdown or its end; its
    /// titles are timed to outlast it.
    pub length: Ticks,
}

/// One side of an [`IntroScreen`].
#[derive(Debug, Clone, PartialEq)]
pub struct IntroSide {
    /// Its colour: the team's, or the free-for-all's.
    pub color: Color,
    /// The team's name in every language, each player reads theirs; `None`
    /// for a free-for-all.
    pub name: Option<PerLang<String>>,
    /// Its players, left to right, whose faces and names show.
    pub members: Vec<PlayerId>,
}

#[cfg(test)]
#[path = "intro_tests.rs"]
mod tests;
