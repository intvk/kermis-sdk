//! [`Script`]: a linear sequence of steps, as a phase (plan §5.7).
//!
//! Steps run in order; those that take no time run back to back in one
//! tick, and a wait hands the rest to a timer. Never put reactive game logic
//! here: a Script does not look at events. That belongs in a phase.

use std::collections::VecDeque;

use kermis_lang::Text;

use crate::Event;
use crate::catch::Catch;
use crate::countdown::CountdownStyle;
use crate::host::{Pos, Sound, Title};
use crate::intro::{INTRO_EXIT, Intro, IntroStep};
use crate::phase::{Next, Phase};
use crate::room::Room;
use crate::rules::Rules;
use crate::time::{Secs, Ticks};

/// What a Script answers after its last step.
type Then = Box<dyn FnOnce(&mut Room) -> Next>;

enum Step {
    Title(Title),
    Actionbar(Text),
    Broadcast(Text),
    Sound(Sound),
    Wait(Ticks),
    TeleportAll(Pos),
    LoadArena(String),
    Freeze(bool),
    Run(Box<dyn FnOnce(&mut Room)>),
    /// One number of a countdown, in the Script's style: over an intro's
    /// screen while one is up.
    Count(u32),
    /// The wait after a countdown's number: the Script's beat, and for the
    /// last number its release ([`Script::countdown_release`]).
    Beat {
        last: bool,
    },
    /// Put an intro's screen up; its hold, its countdown and
    /// [`Step::IntroEnd`] are queued behind it when it shows.
    Intro(Intro),
    /// Take the screen down.
    IntroEnd,
}

/// The steps of a countdown from `from`: see [`Script::countdown`], and
/// [`Script::quiet_countdown`] for `quiet`. An intro's countdown is the
/// same steps, always with its ticks.
fn countdown(from: u32, quiet: bool) -> Vec<Step> {
    let mut steps = Vec::new();
    for number in (1..=from).rev() {
        steps.push(Step::Count(number));
        if !quiet {
            steps.push(Step::Sound(Sound::TICK));
        }
        steps.push(Step::Beat { last: number == 1 });
    }
    steps
}

/// A linear sequence of steps, then what comes next.
///
/// ```
/// # use kermis_sdk::prelude::*;
/// # fn round(_: &mut Room) -> Next { Next::restart() }
/// Script::new()
///     .countdown_style(CountdownStyle::Slide)
///     .freeze_players()
///     .title("Round 1")
///     .wait(Secs(1))
///     .countdown(3)
///     .title("GO!")
///     .unfreeze_players()
///     .then(round);
/// ```
#[derive(Default)]
pub struct Script {
    steps: VecDeque<Step>,
    then: Option<Then>,
    /// Whether the steps so far froze the players; the Script's rules say so.
    frozen: bool,
    /// Whether an intro's screen is up, to take it down.
    intro_up: bool,
    /// How its countdowns' numbers show.
    style: CountdownStyle,
    /// How long each number of its countdowns stands; a second unless said.
    beat: Option<Ticks>,
    /// How long before a countdown's end its players go free.
    release: Ticks,
    /// Where whoever falls comes back, if anybody catches them.
    catch: Option<Catch>,
}

/// The Script's one timer: carry on after a wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resume;

impl Script {
    /// An empty Script.
    pub fn new() -> Self {
        Self::default()
    }

    fn step(mut self, step: Step) -> Self {
        self.steps.push_back(step);
        self
    }

    /// A title for everybody.
    pub fn title(self, title: impl Into<Title>) -> Self {
        self.step(Step::Title(title.into()))
    }

    /// An action bar line for everybody, each in their language.
    pub fn actionbar(self, text: impl Into<Text>) -> Self {
        self.step(Step::Actionbar(text.into()))
    }

    /// A chat line for everybody, each in their language.
    pub fn broadcast(self, text: impl Into<Text>) -> Self {
        self.step(Step::Broadcast(text.into()))
    }

    /// A sound for everybody.
    pub fn sound(self, sound: Sound) -> Self {
        self.step(Step::Sound(sound))
    }

    /// Wait before the next step.
    pub fn wait(self, delay: Ticks) -> Self {
        self.step(Step::Wait(delay))
    }

    /// Count down from `from` to 1, one number a beat in the title with a
    /// tick sound, in the Script's style ([`Script::countdown_style`]); the
    /// next step comes a beat after "1". The beat is a second unless
    /// [`Script::countdown_beat`] says otherwise.
    pub fn countdown(mut self, from: u32) -> Self {
        self.steps.extend(countdown(from, false));
        self
    }

    /// [`Script::countdown`] with the digits only, no tick per number: for
    /// a countdown a game runs so often that its ticks would pile up. The
    /// Script's intro keeps its ticks; a sound at the end is a step of the
    /// game's own ([`Script::sound`]).
    pub fn quiet_countdown(mut self, from: u32) -> Self {
        self.steps.extend(countdown(from, true));
        self
    }

    /// How the numbers of this Script's countdowns show, its intro's
    /// included, wherever in the Script it is said: [`CountdownStyle`]'s
    /// default unless said.
    pub fn countdown_style(mut self, style: CountdownStyle) -> Self {
        self.style = style;
        self
    }

    /// How long each number of this Script's countdowns stands, its
    /// intro's included, wherever in the Script it is said: a second
    /// unless said. The host shows each number as long, then fades it.
    pub fn countdown_beat(mut self, beat: Ticks) -> Self {
        self.beat = Some(beat);
        self
    }

    /// Players go free this long before a countdown of this Script ends,
    /// while "1" still stands: they may move, and a later
    /// [`Script::unfreeze_players`] finds them free already. At most the
    /// beat; none unless said. Wherever in the Script it is said, it holds
    /// for all of its countdowns, its intro's included.
    pub fn countdown_release(mut self, early: Ticks) -> Self {
        self.release = early;
        self
    }

    fn beat(&self) -> Ticks {
        self.beat.unwrap_or(Secs(1))
    }

    /// The match intro ([`Intro`]): a screen of the sides and their
    /// players for everybody here, held for its length and its countdown,
    /// then taken down: the next step runs once it has left
    /// ([`crate::INTRO_EXIT`]). With nobody to show it is skipped, its
    /// countdown too.
    ///
    /// The Script does not look at events while it holds the screen: a
    /// player who leaves stays on it to the end, and one who joins is not
    /// shown it.
    pub fn intro(self, intro: Intro) -> Self {
        self.step(Step::Intro(intro))
    }

    /// Move everybody to one spot.
    pub fn teleport_all(self, to: Pos) -> Self {
        self.step(Step::TeleportAll(to))
    }

    /// Place one of the game's arenas again ([`Room::load_arena`]).
    pub fn load_arena(self, name: impl Into<String>) -> Self {
        self.step(Step::LoadArena(name.into()))
    }

    /// From here on, players cannot move ([`Rules::freeze_players`]).
    pub fn freeze_players(self) -> Self {
        self.step(Step::Freeze(true))
    }

    /// From here on, players can move again.
    pub fn unfreeze_players(self) -> Self {
        self.step(Step::Freeze(false))
    }

    /// Whoever falls off the floor during this Script, or is under it as it
    /// starts, is put back at `back`, a place to stand on it: for the pause
    /// after a game's last round, whose winner is still there. Wherever in
    /// the Script it is said, it holds for all of it.
    pub fn catch_falls(mut self, back: Pos) -> Self {
        self.catch = Some(Catch::new(back));
        self
    }

    /// Run any code at this point.
    pub fn run(self, code: impl FnOnce(&mut Room) + 'static) -> Self {
        self.step(Step::Run(Box::new(code)))
    }

    /// What comes after the last step. Without it the game goes back to the
    /// lobby when the Script ends.
    pub fn then(mut self, next: impl FnOnce(&mut Room) -> Next + 'static) -> Self {
        self.then = Some(Box::new(next));
        self
    }

    /// Run steps until a wait or the end.
    fn resume(&mut self, room: &mut Room) -> Next {
        while let Some(step) = self.steps.pop_front() {
            match step {
                Step::Title(title) => room.title_all(title),
                Step::Actionbar(text) => room.actionbar_all(text),
                Step::Broadcast(text) => room.broadcast(text),
                Step::Sound(sound) => room.sound_all(&sound),
                Step::TeleportAll(to) => room.teleport_all(to),
                Step::LoadArena(name) => room.load_arena(&name),
                Step::Freeze(frozen) => self.frozen = frozen,
                Step::Run(code) => code(room),
                Step::Count(number) => room.countdown(number, self.style, self.beat()),
                Step::Beat { last } => {
                    let beat = self.beat().0;
                    let early = if last { self.release.0.min(beat) } else { 0 };
                    if early > 0 {
                        self.steps.push_front(Step::Wait(Ticks(early)));
                        self.steps.push_front(Step::Freeze(false));
                    }
                    room.after(Ticks(beat - early), Resume);
                    return Next::Stay;
                }
                Step::Intro(intro) => self.show(room, &intro),
                Step::IntroEnd => {
                    if std::mem::take(&mut self.intro_up) {
                        room.intro(&IntroStep::End);
                    }
                }
                Step::Wait(delay) => {
                    room.after(delay, Resume);
                    return Next::Stay;
                }
            }
        }
        match self.then.take() {
            Some(then) => then(room),
            None => Next::restart(),
        }
    }

    /// Put an intro's screen up, and queue what follows it: the hold, the
    /// countdown over it, the screen coming down. Nothing is queued if
    /// nothing showed.
    fn show(&mut self, room: &mut Room, intro: &Intro) {
        // Steps run in order, so an intro before this one is down already;
        // a new screen replaces the old on the host either way.
        if !intro.show(room) {
            return;
        }
        self.intro_up = true;
        let mut held = vec![Step::Wait(intro.length())];
        held.extend(countdown(intro.countdown_from(), false));
        // The screen leaves over INTRO_EXIT: the next step waits for it.
        held.extend([Step::IntroEnd, Step::Wait(INTRO_EXIT)]);
        for step in held.into_iter().rev() {
            self.steps.push_front(step);
        }
    }
}

impl Phase for Script {
    type Timer = Resume;

    fn rules(&self) -> Rules {
        Catch::rules(self.catch, Rules { freeze_players: self.frozen, ..Rules::default() })
    }

    fn enter(&mut self, room: &mut Room) {
        // Steps run from the timer, not from here: `enter` cannot answer a
        // `Next`, and a Script with no waits must still reach its `then`.
        room.after(Ticks(0), Resume);
        if let Some(catch) = self.catch {
            catch.lift(room);
        }
    }

    fn handle(&mut self, room: &mut Room, event: Event<Resume>) -> Next {
        match event {
            Event::Timer(Resume) => self.resume(room),
            Event::FellIntoVoid(player) => {
                if let Some(catch) = self.catch {
                    catch.fell(room, player);
                }
                Next::Stay
            }
            // A Script is not reactive: whatever else happens waits for the
            // phase after it.
            _ => Next::Stay,
        }
    }
}
