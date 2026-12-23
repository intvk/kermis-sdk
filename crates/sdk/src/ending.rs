//! [`Ending`]: the SDK's last phase of a game (plan §5.3). It says who won,
//! waits, then goes back to the lobby, or with [`Ending::rematch`] counts
//! down to the next game and starts it.
//!
//! The private-session menu (play again / another game / disband) comes
//! with the director.

use kermis_lang::{PerLang, Text};

use crate::catch::Catch;
use crate::host::{Pos, Sidebar, Sound, Title};
use crate::hud::HudLine;
use crate::phase::{Next, Phase};
use crate::room::Room;
use crate::rules::Rules;
use crate::team::TeamDef;
use crate::time::{Secs, TICKS_PER_SECOND, Ticks};
use crate::{Event, PlayerId, tr};

/// How long an Ending shows before the lobby (or the rematch), unless
/// [`Ending::lasting`] says otherwise.
pub const ENDING_LENGTH: Ticks = Secs(5);

/// The number a rematch counts down from, a second a number, over the end
/// of the Ending ([`Ending::rematch`]). Three seconds is what the owner
/// asked to see before the next game; an Ending shorter than that counts
/// only what fits.
pub const REMATCH_COUNTDOWN: u32 = 3;

/// The end of a game: shown to everybody for a while, then back to the
/// lobby with the same players, or straight into the next game
/// ([`Ending::rematch`]).
pub struct Ending {
    outcome: Outcome,
    length: Ticks,
    rematch: bool,
    /// A leaderboard's scores are shown; else the places alone
    /// ([`Ending::places_only`]).
    scores: bool,
    /// Where whoever falls comes back, if anybody catches them.
    catch: Option<Catch>,
}

enum Outcome {
    Winner(Option<PlayerId>),
    /// A team, by its id.
    Team(String),
    Text(Text),
    /// Best first.
    Leaderboard(Vec<(PlayerId, u32)>),
    /// Teams by their ids, with their scores, in the order the game gave
    /// them: ranked when the Ending starts, when the order the teams were
    /// made is known.
    TeamLeaderboard(Vec<(String, u32)>),
}

/// The Ending's timers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndingTimer {
    /// A number of the rematch's countdown is due.
    Count(u32),
    /// Time is up.
    Done,
}

impl Ending {
    fn new(outcome: Outcome) -> Self {
        Self { outcome, length: ENDING_LENGTH, rematch: false, scores: true, catch: None }
    }

    /// One winner, or nobody.
    pub fn winner(player: Option<PlayerId>) -> Self {
        Self::new(Outcome::Winner(player))
    }

    /// A team wins: "Victory: <name>!" as the title, in the team's colour. The
    /// team is looked up when the Ending starts, so it must have been made
    /// ([`Room::team_create`]) by then; an id with no team ends as "Nobody
    /// wins". The teams stay until the next game starts.
    pub fn team(id: impl Into<String>) -> Self {
        Self::new(Outcome::Team(id.into()))
    }

    /// A draw, or any text of the game's own: a [`Text`], rendered for
    /// each player in their language.
    pub fn none(text: impl Into<Text>) -> Self {
        Self::new(Outcome::Text(text.into()))
    }

    /// A ranking by score, highest first (ties in id order), in one
    /// chat line and in the sidebar, and each player's own place under the
    /// title. Takes a `&HashMap<PlayerId, u32>` or anything else that
    /// iterates the same pairs.
    pub fn leaderboard<'a>(scores: impl IntoIterator<Item = (&'a PlayerId, &'a u32)>) -> Self {
        let mut ranking: Vec<(PlayerId, u32)> = scores.into_iter().map(|(&p, &s)| (p, s)).collect();
        ranking.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        Self::new(Outcome::Leaderboard(ranking))
    }

    /// Teams ranked by score, highest first, ties in the order the teams
    /// were made ([`Room::teams`]): a team's score is the game's to work
    /// out (the sum of its members' points, say). The title is "Victory:
    /// <team>!" in the team's colour when the top team stands alone, else
    /// "Game over"; chat has the results, each team with its place,
    /// name and score; the sidebar the teams' scores, each line in its
    /// team's colour. The teams are looked up when the Ending starts, so
    /// they must have been made ([`Room::team_create`]) by then, and the
    /// teams stay until the next game starts: an id with no team is left
    /// out, and an id named twice counts once, its first score.
    pub fn team_leaderboard(scores: impl IntoIterator<Item = (impl Into<String>, u32)>) -> Self {
        let mut teams: Vec<(String, u32)> = Vec::new();
        for (id, score) in scores {
            let id = id.into();
            if !teams.iter().any(|(known, _)| *known == id) {
                teams.push((id, score));
            }
        }
        Self::new(Outcome::TeamLeaderboard(teams))
    }

    /// A [`Ending::leaderboard`] that shows the places and no scores: for a
    /// score that only ranks, such as the round a player went out in.
    /// Players on the same score share a place ("1. Alice", "2. Bob",
    /// "2. Carol"), in chat and before the name in the sidebar.
    pub fn places_only(mut self) -> Self {
        self.scores = false;
        self
    }

    /// Show for `length` instead of five seconds.
    pub fn lasting(mut self, length: Ticks) -> Self {
        self.length = length;
        self
    }

    /// The winner's lap: whoever still plays runs about under the results,
    /// and one who falls off the floor, or is under it as the Ending
    /// starts, is put back at `back`, a place to stand on it.
    pub fn catch_falls(mut self, back: Pos) -> Self {
        self.catch = Some(Catch::new(back));
        self
    }

    /// After the Ending, a new game straight away, with no lobby in
    /// between: the game's `on_start` again, everybody here playing,
    /// whoever joined during the game or the Ending as a spectator
    /// included. The room is reset as the lobby resets it (spectators,
    /// health, teams, the sidebar, boss bars, mannequins).
    ///
    /// Its last [`REMATCH_COUNTDOWN`] seconds count down to it on the
    /// action bar, "New game in 3", with a tick each number, so the winner's
    /// title stays up and a player without the room's pack reads it too.
    ///
    /// Only while the pre-start check is a Success (`check.rs`: the lobby's
    /// `min_players` are here, the teams the start will deal are playable,
    /// the game's own checks pass): checked at each number, which shows
    /// only then, and again when the Ending is over, which goes back to the
    /// lobby instead on anything less, where a Warning gets the longer
    /// countdown.
    pub fn rematch(mut self) -> Self {
        self.rematch = true;
        self
    }
}

/// How many places the results' chat line lists: with the longest names that
/// is what the host's text limit holds (256 characters). Everybody reads their
/// own place under the title, and the sidebar lists more.
const RESULT_PLACES: usize = 8;

/// The results in one chat line, to read again once the next game is on.
fn results_line(room: &mut Room, places: &[Text]) {
    let line = PerLang::new(|lang| {
        let mut listed: Vec<String> = places.iter().take(RESULT_PLACES).map(|place| room.text(lang, place)).collect();
        listed.extend((places.len() > RESULT_PLACES).then(|| "\u{2026}".to_string()));
        listed.join(" \u{b7} ")
    });
    room.broadcast(tr!("kermis.global.ending.results", places = Text::per_lang(line)));
}

/// What the action bar says `number` seconds before a rematch.
fn rematch_line(number: u32) -> Text {
    tr!("kermis.global.ending.rematch", seconds = number)
}

/// A player's name, or a stand-in for one who has left: words, in each
/// player's language.
fn name_of(room: &Room, player: PlayerId) -> Text {
    let name = room.name(player);
    if name.is_empty() { tr!("kermis.global.ending.left") } else { Text::plain(name) }
}

/// [`Ending::team_leaderboard`] as it starts: the teams that were made,
/// ranked, in the title, chat and the sidebar.
fn team_leaderboard(room: &mut Room, scores: &[(String, u32)]) {
    let made = room.teams();
    let mut ranking: Vec<(usize, TeamDef, u32)> = scores
        .iter()
        .filter_map(|(id, score)| {
            let order = made.iter().position(|known| known == id)?;
            Some((order, room.team_look(id)?, *score))
        })
        .collect();
    ranking.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    let title = match ranking.as_slice() {
        [(_, first, top), rest @ ..] if rest.first().is_none_or(|(_, _, next)| next < top) => {
            Title::new(tr!("kermis.global.ending.team_wins", name = first.name.clone())).colored(first.color)
        }
        _ => Title::new(tr!("kermis.global.ending.game_over")),
    };
    room.title_all(title.clone());
    let count = ranking.len();
    let mut lines = Vec::with_capacity(count);
    for (at, (order, team, score)) in ranking.iter().enumerate() {
        let place = at + 1;
        lines
            .push(tr!("kermis.global.ending.team_place", place = place, name = team.name.clone()).arg("score", *score));
        let own = tr!("kermis.global.ending.your_team_place", place = place, count = count);
        for player in room.team_players(&made[*order]) {
            room.title(player, title.clone().subtitle(own.clone()));
        }
    }
    results_line(room, &lines);
    let sidebar = PerLang::new(|lang| {
        let lines = ranking
            .iter()
            .map(|(_, team, score)| (HudLine::new().colored(room.text(lang, &team.name), team.color), *score));
        let (lines, scores): (Vec<_>, Vec<_>) = lines.unzip();
        Sidebar::new(room.text(lang, &tr!("kermis.global.ending.results_title")), lines).scores(scores)
    });
    room.sidebar(sidebar);
}

impl Phase for Ending {
    type Timer = EndingTimer;

    fn rules(&self) -> Rules {
        Catch::rules(self.catch, Rules::default())
    }

    fn enter(&mut self, room: &mut Room) {
        // The next game's, under the results: nobody plays while it is sent.
        room.next_scenery();
        // Whatever the last round left of anybody's health and food, the
        // results are shown to a room at full strength.
        room.heal_everybody();
        if let Some(catch) = self.catch {
            catch.lift(room);
        }
        match &self.outcome {
            Outcome::Winner(Some(player)) => {
                let line = tr!("kermis.global.ending.wins", name = name_of(room, *player));
                room.title_all(line.clone());
                room.broadcast(line);
                room.sound_all(&Sound::LEVEL_UP);
            }
            Outcome::Team(id) => match room.team_look(id) {
                Some(team) => {
                    let line = tr!("kermis.global.ending.team_wins", name = team.name);
                    room.title_all(Title::new(line.clone()).colored(team.color));
                    room.broadcast(line);
                    room.sound_all(&Sound::LEVEL_UP);
                }
                None => {
                    room.title_all(tr!("kermis.global.ending.nobody"));
                    room.broadcast(tr!("kermis.global.ending.nobody"));
                }
            },
            Outcome::Winner(None) => {
                room.title_all(tr!("kermis.global.ending.nobody"));
                room.broadcast(tr!("kermis.global.ending.nobody"));
            }
            Outcome::Text(text) => {
                room.title_all(text.clone());
                room.broadcast(text.clone());
            }
            Outcome::Leaderboard(ranking) => {
                let title = match ranking.as_slice() {
                    [(first, top), rest @ ..] if rest.first().is_none_or(|(_, next)| next < top) => {
                        Title::new(tr!("kermis.global.ending.wins", name = name_of(room, *first)))
                    }
                    _ => Title::new(tr!("kermis.global.ending.game_over")),
                };
                room.title_all(title.clone());
                // With the scores shown a place is the line's number; without
                // them, one more than how many scored higher, so a tie shows.
                let places: Vec<usize> = (ranking.iter().enumerate())
                    .map(|(at, &(_, score))| match self.scores {
                        true => at + 1,
                        false => 1 + ranking.iter().filter(|&&(_, other)| other > score).count(),
                    })
                    .collect();
                let mut lines = Vec::with_capacity(ranking.len());
                for (&place, &(player, score)) in places.iter().zip(ranking) {
                    lines.push(if self.scores {
                        tr!("kermis.global.ending.place", place = place, name = name_of(room, player))
                            .arg("score", score)
                    } else {
                        tr!("kermis.global.ending.place_only", place = place, name = name_of(room, player))
                    });
                    if room.players().contains(&player) || room.spectators().contains(&player) {
                        let own = tr!("kermis.global.ending.your_place", place = place, count = ranking.len());
                        room.title(player, title.clone().subtitle(own));
                    }
                }
                results_line(room, &lines);
                let scores = self.scores;
                let sidebar = PerLang::new(|lang| {
                    let title = room.text(lang, &tr!("kermis.global.ending.results_title"));
                    let names = ranking.iter().map(|&(player, _)| room.text(lang, &name_of(room, player)));
                    if scores {
                        Sidebar::new(title, names).scores(ranking.iter().map(|&(_, score)| score))
                    } else {
                        Sidebar::new(title, places.iter().zip(names).map(|(place, name)| format!("{place}. {name}")))
                    }
                });
                room.sidebar(sidebar);
            }
            Outcome::TeamLeaderboard(scores) => team_leaderboard(room, scores),
        }
        if self.rematch {
            for number in 1..=REMATCH_COUNTDOWN {
                // `number` seconds before the end, when the Ending is that long.
                if let Some(at) = self.length.0.checked_sub(number * TICKS_PER_SECOND) {
                    room.after(Ticks(at), EndingTimer::Count(number));
                }
            }
        }
        room.after(self.length, EndingTimer::Done);
    }

    fn handle(&mut self, room: &mut Room, event: Event<EndingTimer>) -> Next {
        match event {
            Event::Timer(EndingTimer::Count(number)) if room.ready_for_a_game() => {
                room.actionbar_all(rematch_line(number));
                room.sound_all(&Sound::TICK);
                Next::Stay
            }
            Event::FellIntoVoid(player) => {
                if let Some(catch) = self.catch {
                    catch.fell(room, player);
                }
                Next::Stay
            }
            Event::Timer(EndingTimer::Done) if self.rematch => Next::rematch(),
            Event::Timer(EndingTimer::Done) => Next::restart(),
            _ => Next::Stay,
        }
    }
}
