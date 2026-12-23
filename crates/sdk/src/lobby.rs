//! The SDK's lobby (plan §5.3): wait until the next game may start, count
//! down, start.
//!
//! Two phases. [`Lobby`] waits until nothing in the pre-start check
//! (`check.rs`) is a Failure: `min_players` are here, the teams the start
//! will deal are playable, the game's own checks do not forbid it.
//! [`Countdown`] then runs the countdown, goes back to [`Lobby`] with a line
//! saying why once there is a Failure, cuts what is left to
//! [`FULL_COUNTDOWN`] once the room is full, and at zero answers the game's
//! `on_start`. On a Warning it is [`WARNED_COUNTDOWN`] long and says the
//! Warning beside the seconds: time to put it right, and no room that waits
//! for a host who is not looking. Both check on every
//! join and leave and once a second, on the action bar's timer: a setting
//! changed or a team move has no event of its own. Both show the head count
//! ("2/8") on the action bar, refreshed every second (the client fades an
//! action bar after a few seconds), the lobby with the worst reason the
//! game cannot start yet before it. While it waits, a hint takes the line's
//! place for a while now and then ([`hint`]): what a newcomer does not know
//! and has time to read here, and nobody needs in a game.
//!
//! Both also answer the SDK's own command, [`START`], when the game
//! declared it, by the check as it stands: on a Success it starts the game
//! at once; on a Failure it says why not; on a Warning it lists the
//! warnings and starts on a second `/start` from the same player within
//! [`START_CONFIRM`]. `start` skips the wait, never a Failure:
//! `min_players`, two teams with players and the game's own Failures are
//! what the game can be played with, and its phases are written for that.

use kermis_lang::{Arg, Text};

use crate::answer::Mark;
use crate::check::{self, Check, CheckLevel};
use crate::host::MENU_KEY_MARK;
use crate::notice::{Notice, NoticeSign};
use crate::phase::{Next, Phase};
use crate::room::Room;
use crate::time::{Secs, TICKS_PER_SECOND, Ticks, TimerId};
use crate::{Event, PlayerId, tr};

/// What is left of the countdown once the lobby is full, at most.
pub const FULL_COUNTDOWN: Ticks = Secs(5);

/// How long the countdown is on a Warning, at least: time to change teams or
/// a setting, or for the host to.
pub const WARNED_COUNTDOWN: Ticks = Secs(30);

/// The SDK's own command: start now (plan §5.2's
/// `g.command("start", "Start early", Perm::Owner)`, or
/// [`crate::GameSetup::start_command`]).
pub const START: &str = "start";

/// How long a player has to send [`START`] again to start on a Warning:
/// long enough to read the warnings in chat, short enough that the second
/// `/start` still answers them and not what came since. Decided without
/// the owner (`docs/spec-pre-start-check.md`).
pub const START_CONFIRM: Ticks = Secs(10);

/// How long the head count is on the action bar before a hint, and how long
/// the hint.
const STATUS_SHOWN: u64 = 8 * TICKS_PER_SECOND as u64;
const HINT_SHOWN: u64 = 4 * TICKS_PER_SECOND as u64;

/// The hint on the action bar at `tick`, if it is a hint's time: one after
/// another, of what there is in this room. A room somebody runs
/// (`run`, [`crate::Game::set_entry`]) has the commands that need it.
fn hint(tick: u64, menu: bool, run: bool) -> Option<Text> {
    let round = STATUS_SHOWN + HINT_SHOWN;
    if tick % round < STATUS_SHOWN {
        return None;
    }
    let mut hints = Vec::new();
    if menu {
        hints.push(tr!("kermis.global.hint.menu", key = MENU_KEY_MARK.to_string()));
    }
    if run {
        hints.push(tr!("kermis.global.hint.invite"));
        hints.push(tr!("kermis.global.hint.skin"));
    }
    let at = (tick / round) as usize % hints.len().max(1);
    hints.into_iter().nth(at)
}

/// The lobby's settings, which are also the phase that waits for players.
/// The countdown starts once the pre-start check (`check.rs`), of which
/// `min_players` is a part, has no Failure, is cancelled once it has one, is
/// longer on a Warning ([`WARNED_COUNTDOWN`]), and is cut to five seconds at
/// `max_players`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lobby {
    /// Players needed before the countdown starts.
    pub min_players: u32,
    /// Players at which the countdown is cut short.
    pub max_players: u32,
    /// How long the countdown runs.
    pub countdown: Ticks,
}

impl Default for Lobby {
    /// Plan §5.2's example: two to eight players, ten seconds.
    fn default() -> Self {
        Self { min_players: 2, max_players: 8, countdown: Secs(10) }
    }
}

/// The lobby's own timers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyTimer {
    /// Check once the phase is in (a restart with everybody still here
    /// starts the countdown at once).
    Check,
    /// Check again and refresh the action bar.
    Show,
    /// The countdown ran out.
    Go,
}

impl Lobby {
    /// `text` with the head count ("2/8") as its `players` and `max`.
    fn counted(&self, room: &Room, text: Text) -> Text {
        text.arg("players", room.players().len()).arg("max", self.max_players)
    }

    /// The action bar: the head count, after the worst reason the game
    /// cannot start yet if there is one.
    fn show(&self, room: &mut Room, checks: &[Check]) {
        if let Some(hint) = hint(room.tick(), room.has_room_menu(), room.is_run()) {
            room.actionbar_all(hint);
            return;
        }
        let text = match checks.first() {
            Some(worst) => tr!("kermis.global.lobby.blocked", reason = worst.reason().clone()),
            None => tr!("kermis.global.lobby.waiting"),
        };
        let text = self.counted(room, text);
        room.actionbar_all(text);
    }

    /// The notice of a join or a leave, as `sign` says; `kermis.global.lobby.joined`
    /// or `.left`, which carry the head count, for players without the pack.
    fn announce(&self, room: &mut Room, player: PlayerId, sign: NoticeSign) {
        let line = match sign {
            NoticeSign::Plus => tr!("kermis.global.lobby.joined"),
            NoticeSign::Minus => tr!("kermis.global.lobby.left"),
        };
        let name = room.name(player);
        let line = self.counted(room, line.arg("name", name.as_str()));
        room.notice_all(&Notice::passing(player, name, sign, line));
    }
}

/// A `/start` from `player` on the check as it stands: whether it starts
/// the game. A Failure says why not; a Warning lists the warnings and asks
/// for a second `/start` within [`START_CONFIRM`], unless this is it.
fn start_asked(room: &mut Room, player: PlayerId, checks: &[Check]) -> bool {
    match check::level(checks) {
        CheckLevel::Success => true,
        CheckLevel::Warning if room.take_start_confirm(player) => true,
        CheckLevel::Warning => {
            let warning = |check: &Check| tr!("kermis.global.check.start_warning", reason = check.reason().clone());
            let seconds = START_CONFIRM.0 / TICKS_PER_SECOND;
            let again = tr!("kermis.global.check.start_again", seconds = seconds);
            room.answer(player, Mark::Warning, checks.iter().map(warning).chain([again]));
            room.open_start_confirm(player, START_CONFIRM);
            false
        }
        CheckLevel::Failure => {
            let failures = checks.iter().filter(|check| check.level() == CheckLevel::Failure);
            let refused = |check: &Check| tr!("kermis.global.check.start_refused", reason = check.reason().clone());
            room.answer(player, Mark::No, failures.map(refused));
            false
        }
    }
}

/// Everybody hears who started the game: with `/start` or the room menu's
/// Start.
pub(crate) fn say_started(room: &mut Room, player: PlayerId) {
    let name = Arg::name(room.name(player));
    room.answer_all(Mark::Info, &tr!("kermis.global.lobby.started_by", name = name));
}

/// `/start` worked.
fn started_by(room: &mut Room, player: PlayerId) -> Next {
    say_started(room, player);
    Next::start()
}

impl Phase for Lobby {
    type Timer = LobbyTimer;

    fn enter(&mut self, room: &mut Room) {
        room.next_scenery();
        let checks = room.pre_start();
        self.show(room, &checks);
        room.after(Ticks(0), LobbyTimer::Check);
        room.every(Secs(1), LobbyTimer::Show);
    }

    fn handle(&mut self, room: &mut Room, event: Event<LobbyTimer>) -> Next {
        match &event {
            Event::Join(player) => self.announce(room, *player, NoticeSign::Plus),
            Event::Leave(player) => self.announce(room, *player, NoticeSign::Minus),
            // A setting may have changed the next game's landscape.
            Event::Timer(LobbyTimer::Check | LobbyTimer::Show) => room.prepare_scenery(),
            Event::Command(command) if command.name == START => {
                let checks = room.pre_start();
                if start_asked(room, command.player, &checks) {
                    return started_by(room, command.player);
                }
            }
            // Nothing that changes the check.
            _ => return Next::Stay,
        }
        let checks = room.pre_start();
        if check::level(&checks) != CheckLevel::Failure {
            return Next::to(Countdown::new(*self));
        }
        if matches!(event, Event::Join(_) | Event::Leave(_) | Event::Timer(LobbyTimer::Show)) {
            self.show(room, &checks);
        }
        Next::Stay
    }
}

/// The lobby's countdown: nothing in the pre-start check is a Failure.
pub struct Countdown {
    lobby: Lobby,
    go: Option<TimerId>,
    /// The tick the countdown runs out at.
    ends_at: u64,
    /// The check is a Warning: it is the long countdown.
    warned: bool,
}

impl Countdown {
    fn new(lobby: Lobby) -> Self {
        Self { lobby, go: None, ends_at: 0, warned: false }
    }

    fn set(&mut self, room: &mut Room, length: Ticks) {
        if let Some(go) = self.go.take() {
            room.cancel_timer(go);
        }
        self.go = Some(room.after(length, LobbyTimer::Go));
        self.ends_at = room.tick() + u64::from(length.0);
    }

    /// How long a countdown is from its beginning, as things stand.
    fn length(&self, room: &Room) -> Ticks {
        let usual = self.lobby.countdown;
        match (self.warned, room.players().len() >= self.lobby.max_players as usize) {
            (true, _) => usual.max(WARNED_COUNTDOWN),
            (false, true) => usual.min(FULL_COUNTDOWN),
            (false, false) => usual,
        }
    }

    fn left(&self, room: &Room) -> u64 {
        self.ends_at.saturating_sub(room.tick())
    }

    /// The action bar: the seconds left, after the worst Warning if there
    /// is one.
    fn show(&self, room: &mut Room, checks: &[Check]) {
        let seconds = self.left(room).div_ceil(u64::from(TICKS_PER_SECOND));
        let text = match checks.first() {
            Some(worst) => {
                tr!("kermis.global.lobby.starting_anyway", reason = worst.reason().clone(), seconds = seconds)
            }
            None => tr!("kermis.global.lobby.starting", seconds = seconds),
        };
        let text = self.lobby.counted(room, text);
        room.actionbar_all(text);
    }
}

impl Phase for Countdown {
    type Timer = LobbyTimer;

    fn enter(&mut self, room: &mut Room) {
        let checks = room.pre_start();
        self.warned = !checks.is_empty();
        let length = self.length(room);
        self.set(room, length);
        room.every(Secs(1), LobbyTimer::Show);
        self.show(room, &checks);
    }

    fn handle(&mut self, room: &mut Room, event: Event<LobbyTimer>) -> Next {
        match &event {
            Event::Join(player) => self.lobby.announce(room, *player, NoticeSign::Plus),
            Event::Leave(player) => self.lobby.announce(room, *player, NoticeSign::Minus),
            Event::Timer(LobbyTimer::Show) => room.prepare_scenery(),
            Event::Timer(LobbyTimer::Go) => {}
            Event::Command(command) if command.name == START => {}
            _ => return Next::Stay,
        }
        // A leave, a setting or a team move may have changed the check
        // since the last second.
        let checks = room.pre_start();
        if let Event::Command(command) = &event
            && start_asked(room, command.player, &checks)
        {
            return started_by(room, command.player);
        }
        if check::level(&checks) == CheckLevel::Failure {
            // The lobby's action bar says why at once.
            return Next::to(self.lobby);
        }
        let was = std::mem::replace(&mut self.warned, !checks.is_empty());
        if self.warned && !was {
            // Everybody has the whole of it to put it right, at the last
            // moment too.
            let length = self.length(room);
            self.set(room, length);
        } else if matches!(event, Event::Timer(LobbyTimer::Go)) {
            return Next::start();
        } else if !self.warned && self.left(room) > u64::from(self.length(room).0) {
            // Put right, or full: no longer than a countdown is now.
            let length = self.length(room);
            self.set(room, length);
        }
        self.show(room, &checks);
        Next::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eight seconds of the head count, four of a hint, each in turn; none a
    /// room has no use for.
    #[test]
    fn hints_take_turns_with_the_head_count() {
        let key = |second: u64, menu, run| hint(second * 20, menu, run).map(|hint| hint.as_str().to_string());
        let shown = |second| key(second, true, true);
        for second in [0, 7, 12, 19, 24] {
            assert_eq!(shown(second), None, "{second}");
        }
        let turns = [8, 11, 20, 32, 44].map(|second| shown(second).expect("a hint"));
        let [menu, still, invite, skin, again] = &turns;
        assert_eq!((menu, menu), (still, again));
        assert!(menu.contains("menu") && invite.contains("invite") && skin.contains("skin"), "{turns:?}");
        assert_eq!(key(20, true, false), Some(menu.clone()), "nobody runs the room: no /invite");
        assert_eq!(key(8, false, false), None);
    }
}
