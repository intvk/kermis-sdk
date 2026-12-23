//! The room menu: a game's settings as pages a player opens with `/menu`,
//! the pause screen's button or the quick-actions key (design §6.4), drawn
//! by the host as [`Form`]s, rendered generically from the schema: a game
//! declares nothing for it.
//!
//! # Pages
//!
//! - **Room**: every [`Tier::Basic`] setting shown now ([`Spec::when`]), then, for the host of
//!   a room whose entry is theirs to set ([`crate::Game::set_entry`]), **Who can
//!   enter**: each an input, or a line for a player who may not change it. The
//!   buttons stand in rows by what they are about, people and the room first
//!   (**Players**, and for the host where there is another game **Other
//!   game**), then the settings (**Modes**, for who may pick one, its tooltip the
//!   one played, which a line says to anybody else, and **All
//!   settings**, with how many were changed by hand), then **How to play** and,
//!   while anything is changed by hand, **Reset changes**, which goes back to
//!   the mode as it is: Undo knows only this session's steps, and a room keeps
//!   its changes for longer. It shares a row that is there anyway, so that it
//!   comes and goes without moving Start. Under them, in the lobby, the pre-start check
//!   (`check.rs`), a line a reason, and right under those, for the host,
//!   **Start**, the page's main button ([`Form::main`]): **Start…** on a Warning,
//!   and off on a Failure, when a press only says why again. **Undo** has the
//!   corner of the first row ([`Form::corner`]), its tooltip saying what comes
//!   back; its place is kept while there is nothing to take back. A game with
//!   one preset has no Modes, and one without a setting
//!   ([`Live::has_settings`]) a line saying so, in place of All settings
//!   and who may change what.
//! - **Modes**: a button per preset and per mode of the owner's, the one played
//!   marked, each tooltip what that mode is. A pick plays it and goes back to
//!   Room; of the one played it changes nothing.
//! - The owner's modes (`settings_menu/modes.rs`), for the owner alone, where
//!   somebody keeps them ([`crate::Game::set_own_modes`]): **Save** on the Room
//!   page while anything is changed by hand, which asks a name, or first whether
//!   the mode played is meant; from Modes, a code to enter, and the list of
//!   them, each with its page: its code to copy, a new name, and to delete it.
//! - **Start anyway**, from Start… on a Warning: the warnings, **Start
//!   anyway**, back to Room. Shown only while the check is a Warning;
//!   otherwise the Room page, which says how things stand. Start and Start
//!   anyway check again as they are pressed, and the game starts as the
//!   countdown would start it.
//! - **Games**, from Other game or `/games`: the games the room's group can
//!   go to, by title, the one being played marked and not to be pressed;
//!   back to Room. Only for the host, and only where there is another game
//!   (`games.rs`); for anybody else, and for a host who is it no more, the
//!   Room page.
//! - **Switch**, a game from there: that everybody goes and the game being
//!   played ends, **Switch** or back to Games. Switch asks the room
//!   ([`crate::Host::switch_game`]) and closes the menu. Nothing else
//!   guards a game that is on, which it may end at any time.
//! - **All settings**: the [`Tier::Advanced`] settings the modes shown now read
//!   ([`Spec::when`]). Those the viewer may set with a click, a choice or a
//!   toggle, are inputs at the top, so that a mix of one's own is a click away;
//!   each number, and whatever the viewer may not set, is a button with its
//!   value, the setting's doc its tooltip; back to Room. A host who picks another
//!   mode sees that mode's numbers at once.
//! - **How to play** (`help`): the game's rules in a few lines
//!   ([`crate::GameSetup::how_to_play`]), as its settings now make them. Under
//!   them, only for a renderer with no tooltips ([`Form::untipped`]), what each
//!   mode is, then every setting a page has an input for
//!   ([`page_of`]) shown now ([`Spec::when`]), its label and doc, each option of a
//!   choice of a few ([`EXPLAINED_OPTIONS`]) with its own line (when the game
//!   wrote one), a number's range, and
//!   who can enter; back to Room. A vanilla input has no tooltip and nothing can sit
//!   beside it, so this page and the buttons' tooltips are where a player
//!   learns what a setting or an option does; the drawn page says it beside each
//!   input and each guest's line. Everybody gets it.
//! - **Setting**: one advanced setting, what it does, when a change
//!   applies, its default; its input; back to All settings.
//! - **Players**, for a game that declared team support
//!   ([`crate::GameSetup::teams`]): up to [`COLUMNS_MAX_TEAMS`] teams of at
//!   most [`MAX_COLUMN_MEMBERS`] each, a column per team, its heading in the
//!   team's colour with its count, its members under it, and under those
//!   the buttons that move a player there; more teams, or a longer one, an
//!   **overview**: a card per team, four a row, its heading in its colour
//!   with its count, its first [`CARD_MEMBERS`] members and how many more,
//!   a click on the heading opening the team's page. Who watches; back to
//!   Room. In a free-for-all it says teams are off and lists who plays and
//!   who watches. See below.
//! - **Team**, from the overview: one team's members, four a row,
//!   [`TEAM_PAGE_MEMBERS`] a page, and the teams to move a player to; back
//!   to the overview. A team page whose team is gone (the count went down,
//!   teams went off) goes back to the Players page, as the list now stands.
//!
//! During a game an input shows the value chosen, and its note
//! ([`crate::FormNote`]) says from when while that value waits; where there is
//! no input, a line or a button says "now → next". In the lobby everything
//! takes effect as the game starts, so nothing there is said to wait. The
//! menu lives outside the phase machine: a phase
//! change leaves it open, and the host keeps a game's screen shown
//! meanwhile until it closes ([`crate::Host::form`]).
//!
//! # Who may change what
//!
//! Through the same doors as the commands, [`Live::change`] and
//! [`Live::pick_preset`], so [`may_change`] decides and [`Spec::check`]
//! takes the value. A player who may not change a setting sees its value
//! as a line instead of an input, and no Undo: a dialog input
//! cannot be read-only. Even a forged answer reaches nothing, since
//! every change goes through those doors. Undo asks what the change itself
//! asked ([`Live::undo`]).
//!
//! Another game is the host's alone ([`games::offered`]), asked as the pages
//! are drawn and again at every press. Who can enter is the host's
//! too, and nothing here decides it: a press is passed on
//! ([`crate::Host::entry`]) and the row shows what the room is then told,
//! never a word it has not confirmed; a refusal is said on the page
//! ([`entry_refused`]). It is no setting of the game: it is not staged, and
//! Undo does not know it.
//!
//! # Players
//!
//! What the pages offer comes from the platform's one rule and one door
//! (`team_layout.rs`): [`team_layout::may_move`] and
//! [`team_layout::move_to`]; nothing here says who may move whom. A viewer
//! the rule lets move somebody else (the host, unless the SDK deals) gets
//! the names as entries to pick: a click picks one (again: unpicks it), and
//! **Move here** under every other team, on the columns, or a team to move
//! to, on a team page, moves the picked player. A viewer it lets move only
//! themself gets **Here** under every team that is not theirs, on the
//! columns, or **Join** on a team page that is not theirs; anybody else,
//! the names alone and why. The overview offers no name and no move: a
//! team's page does. The pick is the viewer's own, kept
//! across the overview and the team pages, and goes with a move, back to
//! Room or the menu. A forged answer reaches nothing: a pick is taken only
//! of a name the page shows to pick, a move only where the page shows
//! moves, a team page only of a card the overview shows, and every move
//! goes through the door, which asks the rule again. During a game a move
//! counts from the next one, and the answer says so, as `/team`'s does.
//!
//! # A change counts at once
//!
//! Nothing waits for a button: whatever an answer carries is taken as it
//! comes ([`take`]), whether it is one click of a drawn page
//! ([`FormAction::Edit`]) or every input of a dialog with a press, with its
//! exit or with Escape. Only a value that differs from what the setting shows
//! is a change, each staged by its own [`Applies`]. A setting is taken only
//! from the page that has its input, and not when the same answer's choice
//! hides it: a dialog sends a flipped mode and the old mode's number
//! together. A new mode goes first, and of the values that came with it only
//! one that differs from what its setting showed *before* the pick is the
//! player's own and goes on top: the rest are the old mode's, which the dialog
//! sends because it sends everything. What the button does comes after, on
//! the values just taken, so Start never starts on a check they have made a
//! Failure.
//!
//! A change that worked says nothing: the control shows it, and a line would
//! move the page under the cursor at every click. One refused says why, on the
//! Room page under its buttons, where a line moves nothing but Start. Undo
//! takes the last change back, whichever way it was made (`staging.rs`).
//!
//! # Redraws
//!
//! An open page is drawn again whenever what it shows may have changed
//! under it: another player's change, a command, a round or a game starting
//! (staged values applying), a game ending, a leave that may pass the host
//! on. An open Room page also when the lobby's pre-start check, made on
//! every join and leave and once a second, differs from the one it was
//! drawn with ([`checked`]): not every second; and when who can enter does
//! ([`follow_host`]). An open
//! Players or team page also when the teams may have: a move from a page or
//! by `/team`, a join ([`redraw_players`]), and a team setting's change,
//! which deals the layout again before the pages are drawn. The host
//! redraws it itself for a player whose client switches language.

use kermis_lang::PerLang;

use super::*;
use crate::Choice;
use crate::PlayerId;
use crate::check::{self, Check, CheckLevel};
use crate::display::Color;
use crate::entry::Entry;
use crate::form::{
    Form, FormAction, FormAnswer, FormButton, FormButtonKind, FormButtonState, FormInput, FormInputKind, FormLine,
    FormNote, FormOption, FormValue, Tone,
};
use crate::games::{self, GameTitle};
use crate::host::{Audience, Host, Sound};
use crate::own_modes::OwnModeAsk;
use crate::room::State;
use crate::settings::Unit;
use crate::team_layout::{self, PALETTE, TeamMode};

// Named by path: this file is itself mounted by one (`staging.rs`), so its
// modules would be looked for next to it.
#[path = "settings_menu/modes.rs"]
mod modes;
#[path = "settings_menu/players.rs"]
mod players;
#[path = "settings_menu/sheet.rs"]
mod sheet;

use modes::{MINE, OWN, SAVE, TAKE};
pub(crate) use modes::{keeps, own_mode_answered, own_modes_changed};
pub use players::MAX_COLUMN_MEMBERS;
use players::{may_pick, members_of, players_answer, players_page, team_pages};
use sheet::{Sheet, SheetButton, SheetInput, SheetInputKind, SheetLine, SheetNote};

/// Every player's open room menu.
#[derive(Default)]
pub(crate) struct Menus {
    open: Vec<(PlayerId, Open)>,
    /// Whether a game is on (past the lobby), set by the game as it starts
    /// one and goes back: the Players page then shows the next game's teams
    /// and says so, and the Room page has no pre-start check and no Start.
    pub(crate) in_game: bool,
    /// The pre-start check the open Room pages were drawn with: the lobby
    /// checks once a second, and a page is drawn again only when the
    /// result differs ([`checked`]).
    drawn: Option<Vec<Check>>,
    /// Who hosted as the pages were last all drawn ([`follow_host`]).
    host: Option<PlayerId>,
    /// Who enters, as the open Room pages show it ([`follow_host`]).
    entry: Option<Entry>,
    /// The owner's modes are others than the open pages were drawn with
    /// ([`own_modes_changed`]).
    stale: bool,
    /// The host who pressed Start (or Start anyway) on a check that let
    /// them, for the game to start the game as the countdown would: the
    /// menu lives outside the phases.
    pub(crate) start: Option<PlayerId>,
}

/// One player's open menu.
struct Open {
    page: Page,
    /// What the player's last press did, where the page itself does not show
    /// it, or why it did nothing: said once, on the next page drawn, at its
    /// top or over the Room page's check ([`Open::draw`]).
    notice: Vec<(Tone, Text)>,
    /// Whether the notice came with no press of now and no page has been drawn
    /// for it ([`entry_refused`]).
    unsaid: bool,
    /// The notice shown last, and how many times in a row before it.
    last_notice: Vec<(Tone, Text)>,
    repeat: u8,
    /// How many times in a row Start was pressed on a Failure: the reason it
    /// stands over takes another shade each time, which is the press's answer.
    start_refused: u8,
    /// The player picked on the Players page or a team page, to move: kept
    /// only while the rule lets the viewer pick them.
    picked: Option<PlayerId>,
    /// Which of a team page's pages of names is shown, from 0.
    team_page: usize,
    /// The mode of the owner's a page of one is about, by its code.
    own: Option<String>,
    /// What was typed on the page that takes text, for when it is drawn again.
    typed: String,
    /// When the page asked something of the owner's modes, until the answer.
    asked: Option<u64>,
    /// Opened at the Games page (`/games`): it has no way back to a Room
    /// page the player never asked for, and closes instead.
    games_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    Room,
    /// Every advanced setting.
    Advanced,
    /// What the modes, the settings and their options do.
    Help,
    /// One advanced setting.
    Setting(&'static Spec),
    /// Who is on which team, and who watches: the columns, or the
    /// overview ([`shows_overview`]).
    Players,
    /// One team, by its slot, from the overview.
    Team(u8),
    /// The pre-start check's warnings, for the host to start anyway.
    Confirm,
    /// The modes to pick from.
    Modes,
    /// Whether to save into the mode played or a new one.
    Save,
    /// A new mode's name.
    New,
    /// The owner's modes, to do something with one.
    Mine,
    /// One of them ([`Open::own`]), its new name, and whether to delete it.
    Own,
    Rename,
    Delete,
    /// Somebody's code.
    Take,
    /// The games to go to.
    Games,
    /// Whether to go to one, by its place in [`State::games`].
    Switch(usize),
}

/// A game's rules in words, for its settings and [`TeamMode`]: see
/// [`crate::GameSetup::how_to_play`].
pub(crate) type HowToPlay = Box<dyn Fn(&dyn Any, TeamMode) -> Vec<Text>>;

/// What a page shows of the room beside the settings, as its viewer may see
/// it.
struct View<'a> {
    strings: &'a Strings,
    /// The game's rules in words, as things stand ([`rules`]); none for a game
    /// that wrote none.
    rules: &'a [Text],
    is_host: bool,
    /// Whether the viewer keeps modes of their own ([`keeps`]).
    keeps: bool,
    /// Whether the game declared team support, which gives the room a
    /// Players page.
    teams: bool,
    /// The games the viewer may take the group to, this one among them;
    /// none for a viewer who may not.
    games: &'a [GameTitle],
    /// Who enters the room, for a viewer who sets it.
    entry: Option<&'a Entry>,
    /// The pre-start check, in the lobby, for the Room page and the confirm
    /// page.
    checks: Option<&'a [Check]>,
    /// Whether a game is on: only then does a value wait for a moment.
    in_game: bool,
    /// [`Open::start_refused`].
    start_refused: u8,
}

/// What a press that worked sounds like, and one that did not.
const OK_SOUND: &str = "minecraft:entity.experience_orb.pickup";
const NO_SOUND: &str = "minecraft:block.note_block.bass";

/// Button ids.
/// Take the last change back, on the Room page.
const UNDO: &str = "undo";
/// Drop what was changed by hand, on the Room page.
const RESET: &str = "reset";
/// The Modes page, and its button on the Room page; a mode there: `mode.<id>`.
const MODES: &str = "modes";
const MODE_BUTTON: &str = "mode.";
const ADVANCED: &str = "advanced";
const HELP: &str = "help";
const BACK: &str = "back";
const SETTING_BUTTON: &str = "setting.";
const PLAYERS: &str = "players";
/// Start the game, from the Room page; and the confirm page's, on a
/// Warning, which is also that page's id.
const START: &str = "start";
const START_ANYWAY: &str = "start_anyway";
/// Other game, on the Room page, which is also the Games page's id; a game
/// there: `game.<id>`; and the confirm page's button.
const GAMES: &str = "games";
const GAME_BUTTON: &str = "game.";
const SWITCH: &str = "switch";
/// The Room page's input that is no setting: who can enter. A setting's key
/// has no capital ([`Spec::key`]), so no game's is it.
const ENTRY: &str = "Entry";

/// The most options a choice has to have a line for each where it is explained:
/// as many as stand side by side on a page (the room's `MAX_INLINE_OPTIONS`).
/// More are things to look through, as spleef's landscapes are, each said by
/// its name, and would be most of the page.
const EXPLAINED_OPTIONS: usize = 8;

impl Menus {
    /// Whether a player has the menu open.
    #[cfg(test)]
    pub(crate) fn is_open(&self, player: PlayerId) -> bool {
        self.open.iter().any(|(p, _)| *p == player)
    }

    fn get_mut(&mut self, player: PlayerId) -> Option<&mut Open> {
        self.open.iter_mut().find(|(p, _)| *p == player).map(|(_, open)| open)
    }
}

/// Open the Room page for a player; nothing for a game
/// without a room menu ([`crate::Game::has_room_menu`]).
pub(crate) fn open(state: &mut State, host: &mut dyn Host, player: PlayerId) {
    open_at(state, host, player, Page::Room);
}

/// [`open`], at the Games page.
pub(crate) fn open_games(state: &mut State, host: &mut dyn Host, player: PlayerId) {
    open_at(state, host, player, Page::Games);
}

fn open_at(state: &mut State, host: &mut dyn Host, player: PlayerId, page: Page) {
    if state.settings.is_none() || !state.players.contains(&player) {
        return;
    }
    state.room_menus.open.retain(|(p, _)| *p != player);
    state.room_menus.open.push((
        player,
        Open {
            page,
            notice: Vec::new(),
            last_notice: Vec::new(),
            repeat: 0,
            unsaid: false,
            start_refused: 0,
            picked: None,
            team_page: 0,
            own: None,
            typed: String::new(),
            asked: None,
            games_only: page == Page::Games,
        },
    ));
    show(state, host, player);
}

/// A player joined: the pages that list who is here change, and all of them
/// if it is the owner who is back.
pub(crate) fn redraw_joined(state: &mut State, host: &mut dyn Host, player: PlayerId) {
    if state.hosts(player) {
        redraw(state, host);
    } else {
        redraw_players(state, host);
    }
}

/// A player left: their menu is gone with them, and whoever hosts now
/// sees the pages as theirs to change.
pub(crate) fn forget(state: &mut State, host: &mut dyn Host, player: PlayerId) {
    state.room_menus.open.retain(|(p, _)| *p != player);
    redraw(state, host);
}

/// Whoever runs the room may have named another owner
/// ([`crate::Game::set_owner`]): the pages are the new one's to change, and
/// the last one's no more. And it may have said who enters anew, or that it
/// will not be changed ([`entry_refused`]).
pub(crate) fn follow_host(state: &mut State, host: &mut dyn Host) {
    let owner = state.owner();
    if let Some(live) = &mut state.settings {
        live.steps_of(owner);
    }
    let entry_changed = state.room_menus.entry != state.entry;
    if entry_changed {
        state.room_menus.entry = state.entry.clone();
    }
    let unsaid: Vec<PlayerId> =
        state.room_menus.open.iter().filter(|(_, open)| open.unsaid).map(|(player, _)| *player).collect();
    for &player in &unsaid {
        let said = state.room_menus.get_mut(player).and_then(|open| open.notice.last()).map(|(tone, _)| *tone);
        answer_sound(host, player, said);
    }
    if std::mem::take(&mut state.room_menus.stale) || state.room_menus.host != owner {
        redraw(state, host);
    } else if entry_changed {
        redraw_room(state, host);
    }
    for player in unsaid {
        // Not one drawn just now: it has been said there.
        if state.room_menus.get_mut(player).is_some_and(|open| open.unsaid) {
            show(state, host, player);
        }
    }
}

/// Whoever decides who enters refused what this player picked: said on their
/// open page at the end of the tick's presses ([`follow_host`]). `false` with
/// no page open to say it on.
pub(crate) fn entry_refused(state: &mut State, player: PlayerId, why: &Text) -> bool {
    let Some(open) = state.room_menus.get_mut(player) else { return false };
    open.notice.push((Tone::Failure, why.clone()));
    open.unsaid = true;
    true
}

/// Draw every open page again, as the values now stand.
pub(crate) fn redraw(state: &mut State, host: &mut dyn Host) {
    state.room_menus.host = state.owner();
    redraw_where(state, host, |_| true);
}

/// Draw every open Room page and confirm page again: the pre-start check or
/// who can enter has changed.
fn redraw_room(state: &mut State, host: &mut dyn Host) {
    redraw_where(state, host, |page| matches!(page, Page::Room | Page::Confirm));
}

/// Draw again every open page that differs between the lobby and a game: the
/// teams, the check and Start, what waits.
pub(crate) fn redraw_phase(state: &mut State, host: &mut dyn Host) {
    redraw_where(state, host, |page| {
        matches!(page, Page::Room | Page::Confirm | Page::Players | Page::Team(_) | Page::Advanced | Page::Setting(_))
    });
}

/// Draw again every open page that is one of these. But not one something is
/// being typed on, for whom it is still theirs: nothing on it changes, and the
/// words would be lost.
fn redraw_where(state: &mut State, host: &mut dyn Host, which: impl Fn(Page) -> bool) {
    let players: Vec<(PlayerId, Page)> = state
        .room_menus
        .open
        .iter()
        .map(|(player, open)| (*player, open.page))
        .filter(|(_, page)| which(*page))
        .collect();
    for (player, page) in players {
        if !(page.takes_text() && keeps(state, player)) {
            show(state, host, player);
        }
    }
}

/// The pre-start check as the lobby found it (`Room::pre_start`): the open
/// Room pages are drawn again only when it differs from what they show, so
/// a check once a second redraws nothing while nothing changes.
pub(crate) fn checked(state: &mut State, host: &mut dyn Host, checks: &[Check]) {
    if state.room_menus.in_game || state.room_menus.drawn.as_deref() == Some(checks) {
        return;
    }
    redraw_room(state, host);
    // With no page open, what a page would be drawn with.
    state.room_menus.drawn = Some(checks.to_vec());
}

/// Draw every open Players page and team page again: who is on which
/// team, or who is in the room, may have changed (a move, a join).
pub(crate) fn redraw_players(state: &mut State, host: &mut dyn Host) {
    redraw_where(state, host, |page| matches!(page, Page::Players | Page::Team(_)));
}

/// What an answer's values did.
#[derive(Default)]
struct Taken {
    /// Whether a setting was changed.
    changed: bool,
    /// Why those not taken were not.
    refused: Vec<Text>,
    /// Who the host wants to let in, to be asked of whoever decides.
    entry: Option<String>,
}

/// The page a setting has its input on, for a player who may set it: the Room
/// page a basic one; All settings an advanced one that a click sets; its own
/// page a number, whose control needs the room.
fn page_of(spec: &'static Spec) -> Page {
    match (spec.tier, spec.kind) {
        (Tier::Basic, _) => Page::Room,
        (Tier::Advanced, Kind::Choice { .. } | Kind::Toggle) => Page::Advanced,
        (Tier::Advanced, Kind::Int { .. } | Kind::Number { .. }) => Page::Setting(spec),
    }
}

/// Take an answer's values: see the module docs. Only of settings `page` has
/// an input for ([`page_of`], and whichever a Setting page is of) and `player`
/// may change; one the setting does not take is refused with the reason. A team
/// setting changed deals the layout again, before any page is drawn.
fn take(
    state: &mut State,
    host: &mut dyn Host,
    player: PlayerId,
    page: Page,
    answer: &FormAnswer,
    lobby: bool,
) -> Taken {
    let mut taken = Taken::default();
    let is_host = state.hosts(player);
    let lang = host.lang(player);
    let teams = team_layout::planned(state);
    let State { settings, strings, entry, .. } = state;
    let Some(live) = settings else { return taken };
    let choice = |key: &str| {
        answer.values.iter().find_map(|(given, value)| match value {
            FormValue::Choice(id) if given == key && page == Page::Room => Some(id.as_str()),
            _ => None,
        })
    };
    if let (Some(option), Some(entry), true) = (choice(ENTRY), entry, is_host)
        && option != entry.selected
        && entry.options.iter().any(|(id, _)| id == option)
    {
        taken.entry = Some(option.to_string());
    }
    let asked = |spec: &'static Spec| page == Page::Setting(spec) || page == page_of(spec);
    let mut given = Vec::new();
    for (key, value) in &answer.values {
        if let Some(spec) = spec_of(live.specs(), key).filter(|spec| asked(spec))
            && live.may_set(spec, is_host).is_ok()
            && let Some(value) = value_of(spec, value)
            // What the player saw and left alone is no change of theirs.
            && spec.check(value) != Ok(live.current(spec.key))
        {
            given.push((spec, value));
        }
    }
    // What the page shows once they are taken.
    let chosen: Vec<(&'static str, Value)> =
        given.iter().filter_map(|(spec, value)| Some((spec.key, spec.check(*value).ok()?))).collect();
    given.retain(|(spec, _)| live.shown_under(spec, &chosen));
    for (spec, value) in given {
        let checked = spec.check(value);
        if checked == Ok(live.current(spec.key)) {
            continue;
        }
        let read = |_: &Live| checked.map_err(|problem| (problem, value.to_string()));
        match live.change(spec, is_host, strings, lang, read) {
            Ok(_) => taken.changed = true,
            Err(why) => taken.refused.push(why),
        }
    }
    if taken.changed {
        team_layout::settings_changed(state, host, teams, lobby);
    }
    taken
}

/// An answer to a page: taken only for the page the player has open now.
/// `lobby`: whether the room is in its lobby, where a team move shows at
/// once. Its values first ([`take`]), then its button, on the settings as
/// they then stand.
pub(crate) fn answer(state: &mut State, host: &mut dyn Host, answer: &FormAnswer, lobby: bool) {
    let player = answer.player;
    let owner = state.owner();
    let Some(live) = state.settings.as_mut() else { return };
    live.steps_of(owner);
    let Some(page) = state.room_menus.get_mut(player).map(|open| open.page) else { return };
    if state.room_menus.get_mut(player).is_none_or(|open| answer.form != open.form_id()) {
        // An answer to a page drawn before the one now open.
        return;
    }
    if matches!(page, Page::Players | Page::Team(_)) && answer.action != FormAction::Closed {
        players_answer(state, host, answer, lobby);
        return;
    }
    let Taken { mut changed, refused, entry } = take(state, host, player, page, answer, lobby);
    let button = match &answer.action {
        // Closed whatever its values were.
        FormAction::Closed => {
            state.room_menus.open.retain(|(p, _)| *p != player);
            if changed {
                redraw(state, host);
            }
            if let Some(option) = entry {
                host.entry(player, &option);
            }
            return;
        }
        FormAction::Edit => None,
        FormAction::Button(button) => Some(button.as_str()),
    };
    let is_host = state.hosts(player);
    let may_switch = games::offered(state, player);
    let teams_before = team_layout::planned(state);
    let teams = state.layout.is_some();
    let keeps = keeps(state, player);
    let in_game = state.room_menus.in_game;
    // Start is pressed on the check as it stands, not as the page drew it.
    let checks = (!in_game).then(|| check::evaluate(state));
    let level = checks.as_deref().map(check::level);
    let mut start = false;
    let mut switch = None;
    // Whether the button changed the settings, and whether by taking a
    // change back.
    let (mut acted, mut undone) = (false, false);
    let mut own = modes::Pressed::default();
    let has_rules = state.how_to_play.is_some();
    let State { room_menus, settings, games, tick, .. } = state;
    let (Some(live), Some(open)) = (settings.as_mut(), room_menus.get_mut(player)) else { return };
    open.notice.extend(refused.into_iter().map(|why| (Tone::Failure, why)));
    let refused_before = std::mem::take(&mut open.start_refused);
    match (page, button) {
        (_, None) => {}
        (Page::Room, Some(button)) => match button {
            UNDO => {
                if let Some(change) = live.undo(is_host) {
                    (acted, undone) = (true, true);
                    open.notice.extend(live.undone(change, in_game).map(|line| (Tone::Success, line)));
                }
            }
            RESET if live.by_hand() > 0 => match live.play(is_host, live.played.clone()) {
                Ok(_) => (acted, undone) = (true, true),
                Err(why) => open.notice.push((Tone::Failure, why)),
            },
            MODES if live.has_modes(keeps) && live.may_pick(is_host).is_ok() => open.page = Page::Modes,
            SAVE if keeps && live.by_hand() > 0 => own = live.save(),
            ADVANCED if live.has_settings() => open.page = Page::Advanced,
            HELP if live.has_settings() || has_rules => open.page = Page::Help,
            GAMES if may_switch => open.page = Page::Games,
            PLAYERS if teams => {
                open.page = Page::Players;
                open.picked = None;
            }
            // Only where the page drew it: in the lobby, for the host.
            START if is_host => match level {
                Some(CheckLevel::Success) => start = true,
                Some(CheckLevel::Warning) => open.page = Page::Confirm,
                // The page says why, right above it.
                Some(CheckLevel::Failure) => open.start_refused = refused_before.wrapping_add(1),
                None => {}
            },
            _ => {}
        },
        (Page::Confirm, Some(button)) => match button {
            START_ANYWAY if is_host => match level {
                Some(CheckLevel::Success | CheckLevel::Warning) => start = true,
                // It got worse since the page was drawn: the Room page
                // says why.
                Some(CheckLevel::Failure) => (open.page, open.start_refused) = (Page::Room, 1),
                None => open.page = Page::Room,
            },
            BACK => open.page = Page::Room,
            _ => {}
        },
        (Page::Modes, Some(BACK)) => open.page = Page::Room,
        (Page::Modes, Some(MINE)) if keeps => open.page = Page::Mine,
        (Page::Modes, Some(TAKE)) if keeps => open.page = Page::Take,
        (Page::Modes, Some(button)) => {
            if let Some(mode) = live.mode_of(button) {
                open.page = Page::Room;
                if mode != live.played {
                    match live.play(is_host, mode) {
                        Ok(_) => acted = true,
                        Err(why) => open.notice.push((Tone::Failure, why)),
                    }
                }
            }
        }
        // Back is a way out of a page that waits too.
        (page, Some(button)) if page.is_owners() => {
            if button != BACK && open.waits(*tick) {
                return;
            }
            if keeps {
                own = open.own_pressed(live, answer, button);
            }
        }
        // Either page goes back to Room as it is drawn, for whoever may not
        // switch any more.
        (Page::Games, Some(button)) => match button {
            BACK if !open.games_only => open.page = Page::Room,
            other => {
                let id = other.strip_prefix(GAME_BUTTON).filter(|id| *id != live.game);
                if let Some(at) = id.and_then(|id| games.iter().position(|game| game.id == id)) {
                    open.page = Page::Switch(at);
                }
            }
        },
        (Page::Switch(at), Some(button)) => match button {
            SWITCH if may_switch => switch = Some(games[at].id.clone()),
            BACK => open.page = Page::Games,
            _ => {}
        },
        (Page::Help, Some(button)) => {
            if button == BACK {
                open.page = Page::Room;
            }
        }
        (Page::Advanced, Some(button)) => match button {
            BACK => open.page = Page::Room,
            other => {
                let key = other.strip_prefix(SETTING_BUTTON);
                // Only a button the page drew: an advanced setting it lists.
                if let Some(spec) = key.and_then(|key| live.advanced().find(|spec| spec.key == key)) {
                    open.page = Page::Setting(spec);
                }
            }
        },
        (Page::Setting(_), Some(button)) => {
            if button == BACK {
                open.page = Page::Advanced;
            }
        }
        // Taken above, before the state was split; and the owner's pages.
        (_, Some(_)) => {}
    }
    let modes::Pressed { page: to, ask, refused: why } = own;
    open.page = to.unwrap_or(open.page);
    open.notice.extend(why.map(|why| (Tone::Failure, why)));
    open.asked = ask.is_some().then_some(*tick);
    if !open.page.takes_text() {
        open.typed.clear();
    }
    let refused = open.notice.iter().any(|(tone, _)| *tone == Tone::Failure) || open.start_refused > 0;
    let said = if refused { Some(Tone::Failure) } else { undone.then_some(Tone::Success) };
    answer_sound(host, player, said);
    if acted {
        changed = true;
        team_layout::settings_changed(state, host, teams_before, lobby);
    }
    if switch.is_some() {
        // The menu gives way to what comes next.
        state.room_menus.open.retain(|(p, _)| *p != player);
        host.close_form(player);
    }
    if changed {
        redraw(state, host);
    } else if !start && ask.is_none() {
        // A page that asked is drawn with the answer.
        show(state, host, player);
    }
    if let Some(ask) = ask {
        host.own_mode(player, ask);
    }
    if let Some(option) = entry {
        host.entry(player, &option);
    }
    if let Some(game) = switch {
        host.switch_game(player, &game);
    } else if start {
        // The game starts it, and draws every open page as the game begins.
        state.room_menus.start = Some(player);
    }
}

/// The press's answer by ear too: a dialog makes no sound of its own for
/// a result, and the line alone is easy to miss. `result`: Success for what
/// worked and the control alone does not say (a move, a change taken back),
/// Failure for what did not, `None` for a press that shows itself.
fn answer_sound(host: &mut dyn Host, player: PlayerId, result: Option<Tone>) {
    match result {
        Some(Tone::Success) => host.sound(Audience::Player(player), &Sound::named(OK_SOUND)),
        Some(Tone::Warning | Tone::Failure) => host.sound(Audience::Player(player), &Sound::named(NO_SOUND)),
        _ => {}
    }
}

/// A value an input answered with, as the setting's kind: `None` for one
/// of another kind, or an option the setting has not. [`Spec::check`] then
/// decides whether the setting takes it.
fn value_of(spec: &Spec, given: &FormValue) -> Option<Value> {
    match (spec.kind, given) {
        (Kind::Toggle, FormValue::Toggle(on)) => Some(Value::Toggle(*on)),
        // A slider answers a float; a whole one is a whole number, anything
        // else is refused by the check as not whole.
        (Kind::Int { .. }, FormValue::Number(number)) if number.fract() == 0.0 && number.abs() < 9.0e15 => {
            Some(Value::Int(*number as i64))
        }
        (Kind::Int { .. } | Kind::Number { .. }, FormValue::Number(number)) => Some(Value::Number(*number)),
        (Kind::Choice { options }, FormValue::Choice(id)) => {
            options.iter().find(|known| **known == id.as_str()).map(|known| Value::Choice(known))
        }
        _ => None,
    }
}

/// The game's rules in words ([`crate::GameSetup::how_to_play`]): of the game
/// being played, or in the lobby of the next one.
fn rules(state: &State) -> Vec<Text> {
    let (Some(rules), Some(live)) = (&state.how_to_play, &state.settings) else { return Vec::new() };
    let mode = |modes: Option<(TeamMode, _)>| modes.map_or(TeamMode::Ffa, |(mode, _)| mode);
    if state.room_menus.in_game {
        rules(live.values(), mode(team_layout::modes(state)))
    } else {
        rules(live.upcoming_values().as_any(), mode(team_layout::planned(state)))
    }
}

/// Show a player their open page as it now stands.
fn show(state: &mut State, host: &mut dyn Host, player: PlayerId) {
    let is_host = state.hosts(player);
    let teams = state.layout.is_some();
    let may_switch = games::offered(state, player);
    let keeps = keeps(state, player);
    let Some(&mut Open { page, picked, team_page, start_refused, .. }) = state.room_menus.get_mut(player) else {
        return;
    };
    let page = if page.is_owners() && !keeps { Page::Room } else { page };
    let page = if matches!(page, Page::Games | Page::Switch(_)) && !may_switch { Page::Room } else { page };
    // A pick the rule no longer lets the player make (they left, the rule
    // changed) goes.
    let picked = picked.filter(|&picked| may_pick(state, player, picked));
    // A team page whose team is gone is no page to stay on: back to the
    // Players page, as the teams now stand; one past its last page of names
    // shows its last.
    let lineup = team_layout::lineup(state);
    let (page, team_page) = match page {
        Page::Team(slot) => match members_of(&lineup, slot) {
            Some(members) => (page, team_page.min(team_pages(members) - 1)),
            None => (Page::Players, 0),
        },
        page => (page, 0),
    };
    // The pre-start check, on the Room page and the confirm page, in the
    // lobby only; the confirm page only while there is a Warning to
    // confirm, else the Room page says how things stand.
    let checks =
        (matches!(page, Page::Room | Page::Confirm) && !state.room_menus.in_game).then(|| check::evaluate(state));
    let confirming = checks.as_deref().is_some_and(|checks| check::level(checks) == CheckLevel::Warning);
    let page = if page == Page::Confirm && !(confirming && is_host) { Page::Room } else { page };
    if let Some(checks) = &checks {
        state.room_menus.drawn = Some(checks.clone());
    }
    let players = matches!(page, Page::Players | Page::Team(_))
        .then(|| players_page(state, &*host, player, page, picked, team_page));
    let (owner, in_game) = (state.owner(), state.room_menus.in_game);
    let rules = rules(state);
    let State { room_menus, settings, strings, games, entry, .. } = state;
    let (Some(live), Some(open)) = (settings.as_mut(), room_menus.get_mut(player)) else { return };
    live.steps_of(owner);
    (open.page, open.picked, open.team_page) = (page, picked, team_page);
    open.settle_own(live);
    // A setting hidden under it (its mode changed) is no page to stay on:
    // back to the list it left, as the list now stands.
    if let Page::Setting(spec) = open.page
        && !live.shown(spec)
    {
        open.page = Page::Advanced;
    }
    // The same answer again counts up, anything else starts over.
    if open.notice.is_empty() {
        (open.last_notice, open.repeat) = (Vec::new(), 0);
    } else if open.notice == open.last_notice {
        open.repeat = open.repeat.wrapping_add(1);
    } else {
        (open.last_notice, open.repeat) = (open.notice.clone(), 0);
    }
    let games: &[GameTitle] = if may_switch { games } else { &[] };
    let entry = entry.as_ref().filter(|_| is_host);
    let view = View {
        strings,
        rules: &rules,
        is_host,
        keeps,
        teams,
        games,
        entry,
        checks: checks.as_deref(),
        in_game,
        start_refused,
    };
    let form = open.draw(live, strings, &view, players);
    // Shown once: the next page drawn is about what comes after.
    open.notice.clear();
    open.unsaid = false;
    host.form(player, &form);
}

impl Page {
    /// The form's id: its kind, and what it is about; for a mode of the
    /// owner's its kind alone ([`Open::form_id`]).
    fn id(self) -> String {
        match self {
            Page::Room => "room".to_string(),
            Page::Advanced => ADVANCED.to_string(),
            Page::Help => HELP.to_string(),
            Page::Setting(spec) => format!("{SETTING_BUTTON}{}", spec.key),
            Page::Players => PLAYERS.to_string(),
            Page::Team(slot) => team_form(slot),
            Page::Confirm => START.to_string(),
            Page::Modes => MODES.to_string(),
            Page::Save => SAVE.to_string(),
            Page::New => modes::NEW.to_string(),
            Page::Mine => MINE.to_string(),
            Page::Own => OWN.to_string(),
            Page::Rename => format!("{OWN}{}.", modes::RENAME),
            Page::Delete => format!("{OWN}{}.", modes::DELETE),
            Page::Take => TAKE.to_string(),
            Page::Games => GAMES.to_string(),
            Page::Switch(at) => format!("{GAMES}.{at}"),
        }
    }
}

/// A team page's form id: `players.<slot>`.
fn team_form(slot: u8) -> String {
    format!("{PLAYERS}.{slot}")
}

impl Open {
    /// The open page's form id: [`Page::id`], and for a page of one of the
    /// owner's modes which one, so that a late click deletes no other.
    fn form_id(&self) -> String {
        match (self.page, &self.own) {
            (Page::Own | Page::Rename | Page::Delete, Some(code)) => format!("{}{code}", self.page.id()),
            _ => self.page.id(),
        }
    }

    /// The open page as a form in every language; `players` is the Players
    /// page, built where the room is at hand, when that is the page open.
    fn draw(&self, live: &Live, strings: &Strings, view: &View, players: Option<Sheet>) -> PerLang<Form> {
        let id = self.form_id();
        let mut page = match self.page {
            Page::Room => live.room_page(view),
            Page::Confirm => live.confirm_page(view.checks.expect("`show` checks for the confirm page")),
            Page::Players | Page::Team(_) => players.expect("`show` builds the Players page when it is open"),
            Page::Modes => live.modes_page(view.keeps),
            Page::Save | Page::New | Page::Mine | Page::Own | Page::Rename | Page::Delete | Page::Take => {
                self.own_page(live)
            }
            Page::Games => live.games_page(view.games, !self.games_only),
            Page::Switch(at) => live.switch_page(&view.games[at]),
            Page::Advanced => live.advanced_page(view),
            Page::Help => live.help_page(view),
            Page::Setting(spec) => live.setting_page(spec, view),
        };
        let mut said: Vec<(Tone, Text, u8)> =
            self.notice.iter().map(|(tone, text)| (*tone, text.clone(), self.repeat)).collect();
        if self.page == Page::Room {
            // Under the buttons, over the check: at the top it would move every
            // control, here it moves Start alone.
            page.foot.splice(0..0, said);
        } else if !said.is_empty() {
            // The hints of a long page give it their place: with every mode
            // there can be, the page has no row to spare.
            if self.page == Page::Modes {
                page.body.clear();
            }
            // Its own block at the top, a blank line under it.
            said.push((Tone::Plain, Text::plain(""), 0));
            page.body.splice(0..0, said.into_iter().map(SheetLine::from));
        }
        PerLang::new(|lang| page.render(id.clone(), strings, lang))
    }
}

/// Texts folded into one by `join`, `None` for no text at all.
fn joined(texts: impl IntoIterator<Item = Text>, join: impl Fn(Text, Text) -> Text) -> Option<Text> {
    let mut texts = texts.into_iter();
    let first = texts.next()?;
    Some(texts.fold(first, join))
}

impl Live {
    /// "From the next round", for a line saying when.
    fn from_when(applies: Applies) -> Text {
        match applies {
            Applies::Now => tr!("kermis.global.menu.from.now"),
            Applies::NextRound => tr!("kermis.global.menu.from.next_round"),
            Applies::NextGame => tr!("kermis.global.menu.from.next_game"),
        }
    }

    /// "from the next round", inside a line.
    fn when(applies: Applies) -> Text {
        match applies {
            Applies::Now => tr!("kermis.global.menu.when.now"),
            Applies::NextRound => tr!("kermis.global.menu.when.next_round"),
            Applies::NextGame => tr!("kermis.global.menu.when.next_game"),
        }
    }

    /// The moment in as few words as tell the two that a value may wait for
    /// apart: beside a control, where a page is short of width.
    fn when_short(applies: Applies) -> Text {
        match applies {
            Applies::Now => tr!("kermis.global.menu.when.now"),
            Applies::NextRound => tr!("kermis.global.menu.note.next_round"),
            Applies::NextGame => tr!("kermis.global.menu.note.next_game"),
        }
    }

    /// A setting's input, holding the value it shows; in a game with a note
    /// of when a change takes effect, if not at once.
    fn input(&self, spec: &'static Spec, view: &View) -> SheetInput {
        let waiting = self.pending_entry(spec);
        let note = match waiting {
            Some((when, line)) => Some(SheetNote { when, line: Some(line) }),
            None if spec.applies != Applies::Now => Some(SheetNote { when: spec.applies, line: None }),
            None => None,
        };
        SheetInput {
            key: spec.key.to_string(),
            label: self.input_label(spec),
            doc: self.hover_doc(spec, view.strings),
            kind: self.input_kind(spec),
            note: note.filter(|_| view.in_game),
        }
    }

    /// An input's label: the setting's, with its unit if it has one (the
    /// client's slider shows the bare number).
    fn input_label(&self, spec: &Spec) -> Text {
        let label = self.label(&format!("setting.{}", spec.key));
        let unit = match spec.kind {
            Kind::Int { unit, .. } | Kind::Number { unit, .. } => unit,
            _ => None,
        };
        match unit {
            Some(Unit::Seconds) => tr!("kermis.global.menu.unit.seconds", label = label),
            Some(Unit::Blocks) => tr!("kermis.global.menu.unit.blocks", label = label),
            Some(Unit::PerSecond) => tr!("kermis.global.menu.unit.per_second", label = label),
            None => label,
        }
    }

    /// What an input takes, from its setting's kind, and the value it shows.
    fn input_kind(&self, spec: &Spec) -> SheetInputKind {
        let value = self.current(spec.key);
        let number = |value: Value| match value {
            Value::Int(whole) => whole as f64,
            Value::Number(number) => number,
            _ => 0.0,
        };
        SheetInputKind::Ready(match spec.kind {
            Kind::Toggle => FormInputKind::Toggle { on: value == Value::Toggle(true) },
            Kind::Int { min, max, step, .. } => FormInputKind::Number {
                min: min as f64,
                max: max as f64,
                step: Some(step as f64),
                value: number(value),
            },
            Kind::Number { min, max, step, .. } => FormInputKind::Number { min, max, step, value: number(value) },
            Kind::Choice { options } => {
                let option = |id: &&str| (id.to_string(), self.label(&format!("choice.{}.{id}", spec.key)));
                return SheetInputKind::Choice {
                    options: options.iter().map(option).collect(),
                    selected: match value {
                        Value::Choice(id) => id.to_string(),
                        _ => options[0].to_string(),
                    },
                };
            }
        })
    }

    /// What each mode is, a line each.
    fn modes_doc(&self) -> Text {
        joined(self.modes_docs(), |list, more| tr!("kermis.global.menu.lines", list = list, more = more))
            .expect("a preset")
    }

    /// A setting's value as a line, for who has no input for it: in a game
    /// with the one waiting for its moment, if one is.
    fn shown_line(&self, spec: &Spec, in_game: bool) -> Text {
        self.pending_line(spec).filter(|_| in_game).unwrap_or_else(|| self.value_line(spec))
    }

    /// A line for a value waiting for its moment, if one is.
    fn pending_line(&self, spec: &Spec) -> Option<Text> {
        let &(_, next, applies) = self.pending.iter().find(|(key, ..)| *key == spec.key)?;
        let value = self.values.get(spec.key).expect("every key has a value");
        Some(tr!(
            "kermis.global.menu.pending",
            label = self.label(&format!("setting.{}", spec.key)),
            value = self.value_text(spec, value),
            next = self.value_text(spec, next),
            when = Live::when(applies),
        ))
    }

    /// "Label: value", the value as it shows.
    fn value_line(&self, spec: &Spec) -> Text {
        let label = self.label(&format!("setting.{}", spec.key));
        tr!("kermis.global.menu.value", label = label, value = self.value_text(spec, self.current(spec.key)))
    }

    /// The Room page, top to bottom: see the module docs.
    fn room_page(&self, view: &View) -> Sheet {
        let &View { is_host, keeps, teams, games, entry, checks, in_game, start_refused, .. } = view;
        let mut page = Sheet::new(tr!("kermis.global.menu.room_title", game = self.label("title")));
        let has_settings = self.has_settings();
        if !has_settings {
            // So that the page of a guest, with no button of theirs on it,
            // is not an empty one.
            page.line_as(Tone::Muted, tr!("kermis.global.menu.no_settings"));
        } else if !is_host {
            page.line_as(Tone::Muted, tr!("kermis.global.settings.refused.not_host"));
        }
        // The inputs, or for who has none to show the value, a line.
        let may_pick = self.may_pick(is_host).is_ok();
        if self.has_modes(false) && !may_pick {
            let mode = tr!("kermis.global.menu.mode");
            let now = self.mode_name(&self.played);
            page.line_doc(tr!("kermis.global.menu.value", label = mode, value = now), self.modes_doc());
        }
        for spec in self.specs().iter().filter(|spec| spec.tier == Tier::Basic && self.shown(spec)) {
            if self.may_set(spec, is_host).is_ok() {
                page.inputs.push(self.input(spec, view));
            } else {
                page.line_doc(self.shown_line(spec, in_game), self.hover_doc(spec, view.strings));
            }
        }
        if let Some(Entry { options, selected }) = entry {
            page.inputs.push(SheetInput {
                key: ENTRY.to_string(),
                label: tr!("kermis.global.room.access.entry"),
                doc: tr!("kermis.global.room.access.body"),
                kind: SheetInputKind::Choice { options: options.clone(), selected: selected.clone() },
                note: None,
            });
        }
        // Undo's place, for whoever has anything to change: there from the
        // start, so that the first change moves nothing.
        if (may_pick && self.has_modes(keeps)) || self.specs().iter().any(|spec| self.may_set(spec, is_host).is_ok()) {
            let undo = SheetButton::new(UNDO, tr!("kermis.global.menu.undo"), false);
            page.corner = Some(match self.undoable(is_host) {
                Some(step) => undo.tooltip(self.change_back(step)),
                None => undo.state(FormButtonState::Absent),
            });
        }
        // The people and the room, then the settings.
        let mut room = Vec::new();
        if teams {
            room.push(SheetButton::new(PLAYERS, tr!("kermis.global.menu.players"), false));
        }
        if !games.is_empty() {
            room.push(SheetButton::new(GAMES, tr!("kermis.global.menu.games"), false));
        }
        page.row(room);
        let by_hand = self.by_hand();
        let mut settings = Vec::new();
        if may_pick && self.has_modes(keeps) {
            let modes = SheetButton::new(MODES, tr!("kermis.global.menu.modes"), false);
            settings.push(modes.tooltip(self.mode_is(&self.played)));
        }
        if self.advanced().next().is_some() {
            // Counted here and not in a line of the page, which would come and
            // go over the controls.
            let label = match by_hand {
                0 => tr!("kermis.global.menu.advanced"),
                count => tr!("kermis.global.menu.advanced_changed", count = count),
            };
            settings.push(SheetButton::new(ADVANCED, label, false));
        }
        // Who may drop the changes has a row for it, whether or not there are
        // any now, so that Start stays where it is.
        let mut last = Vec::new();
        if may_pick {
            page.row(std::mem::take(&mut settings));
        }
        if has_settings || !view.rules.is_empty() {
            last.push(SheetButton::new(HELP, tr!("kermis.global.menu.help"), false));
        }
        if may_pick && by_hand > 0 {
            let doc = tr!("kermis.global.menu.reset_doc", count = by_hand);
            last.push(SheetButton::new(RESET, tr!("kermis.global.menu.reset"), false).tooltip(doc));
            if keeps {
                let doc = tr!("kermis.global.menu.mode_save_doc");
                last.push(SheetButton::new(SAVE, tr!("kermis.global.menu.mode_save_as"), false).tooltip(doc));
            }
        }
        settings.extend(last);
        page.row(settings);
        // How the next game stands, and under it what starts it: nothing else
        // is under a line that comes and goes.
        page.foot = checks.map(|checks| check_lines(checks, start_refused)).unwrap_or_default();
        page.main = checks.map(check::level).filter(|_| is_host).map(|level| {
            let (label, state) = match level {
                CheckLevel::Success => (tr!("kermis.global.menu.start"), FormButtonState::Ready),
                CheckLevel::Warning => (tr!("kermis.global.menu.start_confirm"), FormButtonState::Ready),
                CheckLevel::Failure => (tr!("kermis.global.menu.start"), FormButtonState::Off),
            };
            SheetButton::new(START, label, true).state(state)
        });
        page
    }

    /// What taking a step back does, in a line: "Rounds: 7 → 5".
    fn change_back(&self, step: &Step) -> Text {
        match &step.changed {
            Changed::Setting { spec, from, to } => self.value_change(spec, *to, *from),
            // The same mode turned on again: the host's changes it dropped.
            Changed::Mode { from, to } if from == to => {
                tr!("kermis.global.menu.undo_by_hand", count = self.differ(from, &step.overrides))
            }
            Changed::Mode { from, to } => self.mode_back(to, from),
        }
    }

    /// "Mode: Chaos → Classic".
    fn mode_back(&self, value: &Played, next: &Played) -> Text {
        tr!("kermis.global.menu.undo_preset", value = self.mode_name(value), next = self.mode_name(next))
    }

    /// What to say of a change just taken back: nothing of one the Room page
    /// shows; of another setting, what it went back to and, if that waits,
    /// from when; of a mode, which one is back.
    fn undone(&self, changed: Changed, in_game: bool) -> Option<Text> {
        let (spec, from, to) = match changed {
            Changed::Setting { spec, from, to } => (spec, from, to),
            Changed::Mode { from, to } if from == to => return None,
            Changed::Mode { from, to } => return Some(self.mode_back(&to, &from)),
        };
        if spec.tier == Tier::Basic && self.shown(spec) {
            return None;
        }
        self.pending_line(spec).filter(|_| in_game).or_else(|| Some(self.value_change(spec, to, from)))
    }

    /// "Label: value → next".
    fn value_change(&self, spec: &Spec, value: Value, next: Value) -> Text {
        tr!(
            "kermis.global.menu.entry_pending",
            label = self.label(&format!("setting.{}", spec.key)),
            value = self.value_text(spec, value),
            next = self.value_text(spec, next)
        )
    }

    /// The Games page: an entry per game to pick, the one being played
    /// marked and no entry to press; `back` to Room, or the host's Close.
    fn games_page(&self, games: &[GameTitle], back: bool) -> Sheet {
        let mut page = Sheet::new(tr!("kermis.global.menu.games_title"));
        page.back = back;
        page.columns = 1;
        for game in games {
            let id = format!("{GAME_BUTTON}{}", game.id);
            let title = game.text();
            page.buttons.push(if game.id == self.game {
                SheetButton::new(id, tr!("kermis.global.menu.game_on", game = title), false).kind(FormButtonKind::Label)
            } else {
                SheetButton::new(id, title, false).kind(FormButtonKind::Pick { picked: false })
            });
        }
        page
    }

    /// The confirm page of going to a game.
    fn switch_page(&self, game: &GameTitle) -> Sheet {
        let mut page = Sheet::new(game.text());
        page.back = true;
        page.columns = 1;
        page.line(tr!("kermis.global.menu.switch_confirm", game = game.text()));
        page.buttons.push(SheetButton::new(SWITCH, tr!("kermis.global.menu.switch"), true));
        page
    }

    /// The confirm page: the pre-start check's warnings, **Start anyway**,
    /// and back to Room.
    fn confirm_page(&self, checks: &[Check]) -> Sheet {
        let mut page = Sheet::new(tr!("kermis.global.menu.start_title"));
        page.back = true;
        page.columns = 1;
        for check in checks {
            page.line_as(tone(check.level()), check.reason().clone());
        }
        page.buttons.push(SheetButton::new(START_ANYWAY, tr!("kermis.global.menu.start_anyway"), true));
        page
    }

    /// A value waiting for its moment, as "label: now → next" with when it
    /// applies, if one waits.
    fn pending_entry(&self, spec: &Spec) -> Option<(Applies, Text)> {
        let &(_, next, applies) = self.pending.iter().find(|(key, ..)| *key == spec.key)?;
        let value = self.values.get(spec.key).expect("every key has a value");
        Some((applies, self.value_change(spec, value, next)))
    }

    /// The All settings page: see the module docs.
    fn advanced_page(&self, view: &View) -> Sheet {
        let mut page = Sheet::new(tr!("kermis.global.menu.advanced_title", game = self.label("title")));
        page.back = true;
        page.columns = 1;
        for spec in self.advanced() {
            if page_of(spec) == Page::Advanced && self.may_set(spec, view.is_host).is_ok() {
                page.inputs.push(self.input(spec, view));
                continue;
            }
            let waiting = self.pending_entry(spec).filter(|_| view.in_game);
            let entry = waiting.map_or_else(|| self.value_line(spec), |(_, line)| line);
            let doc = self.hover_doc(spec, view.strings);
            page.buttons.push(SheetButton::new(format!("{SETTING_BUTTON}{}", spec.key), entry, false).tooltip(doc));
        }
        if !view.is_host {
            page.line(tr!("kermis.global.settings.refused.not_host"));
        }
        page
    }

    /// The How to play page: the game's own rules ([`crate::GameSetup::how_to_play`]),
    /// and what the settings do for a player whose renderer has no tooltips
    /// ([`Form::untipped`]). A game that wrote no rules has the settings alone,
    /// for everybody.
    fn help_page(&self, view: &View) -> Sheet {
        let mut page = Sheet::new(tr!("kermis.global.menu.help_title", game = self.label("title")));
        page.back = true;
        let settings = if self.has_settings() { self.explained(view) } else { Vec::new() };
        if view.rules.is_empty() {
            page.body = settings;
            return page;
        }
        for (at, rule) in view.rules.iter().enumerate() {
            // Most take two rows: apart, or they read as one paragraph.
            if at > 0 {
                page.line(Text::plain(""));
            }
            page.line(rule.clone());
        }
        page.untipped = settings;
        page
    }

    /// What each mode is; each setting's that has an input beside
    /// others ([`page_of`]), label and doc; then a line for each of its
    /// options ([`Live::option_docs`]), or a number's range.
    /// A gap between settings. Last, for who sets it, who can enter.
    fn explained(&self, view: &View) -> Vec<SheetLine> {
        let plain = |text: Text| SheetLine::from((Tone::Plain, text, 0));
        let muted = |text: Text| SheetLine::from((Tone::Muted, text, 0));
        let mut lines = Vec::new();
        if self.has_modes(false) {
            lines.push(plain(tr!("kermis.global.menu.mode")));
            lines.extend(self.modes_docs().into_iter().map(muted));
        }
        let listed = |spec: &&'static Spec| !matches!(page_of(spec), Page::Setting(_)) && self.shown(spec);
        // The Room page's before the rest.
        let (basic, more): (Vec<&Spec>, Vec<&Spec>) =
            self.specs().iter().filter(listed).partition(|spec| spec.tier == Tier::Basic);
        for spec in basic.into_iter().chain(more) {
            if !lines.is_empty() {
                lines.push(plain(Text::plain("")));
            }
            lines.push(plain(self.label(&format!("setting.{}", spec.key))));
            lines.push(plain(self.label(&format!("setting.{}.doc", spec.key))));
            if let Kind::Int { .. } | Kind::Number { .. } = spec.kind {
                let (min, max) = self.bounds(spec);
                lines.push(muted(tr!("kermis.global.settings.takes_range", min = min, max = max)));
            }
            lines.extend(self.option_docs(spec, view.strings).into_iter().map(muted));
        }
        if view.entry.is_some() {
            lines.push(plain(Text::plain("")));
            lines.push(plain(tr!("kermis.global.room.access.entry")));
            lines.push(plain(tr!("kermis.global.room.access.body")));
        }
        lines
    }

    /// What each option of a choice of a few ([`EXPLAINED_OPTIONS`]) does, a
    /// line each. A game need not write them; an option without one is left
    /// out.
    fn option_docs(&self, spec: &Spec, strings: &Strings) -> Vec<Text> {
        let Kind::Choice { options } = spec.kind else { return Vec::new() };
        if options.len() > EXPLAINED_OPTIONS {
            return Vec::new();
        }
        let line = |id: &&str| {
            let doc = format!("choice.{}.{id}.doc", spec.key);
            strings.has(Lang::En, &self.key(&doc)).then(|| {
                let label = self.label(&format!("choice.{}.{id}", spec.key));
                tr!("kermis.global.menu.option_doc", label = label, doc = self.label(&doc))
            })
        };
        options.iter().filter_map(line).collect()
    }

    /// What hovering a setting says: its doc, and a line for each of its
    /// options.
    fn hover_doc(&self, spec: &Spec, strings: &Strings) -> Text {
        let doc = self.label(&format!("setting.{}.doc", spec.key));
        let lines = std::iter::once(doc).chain(self.option_docs(spec, strings));
        joined(lines, |list, more| tr!("kermis.global.menu.lines", list = list, more = more)).expect("not empty")
    }

    fn setting_page(&self, spec: &'static Spec, view: &View) -> Sheet {
        let label = self.label(&format!("setting.{}", spec.key));
        let mut page = Sheet::new(label.clone());
        page.back = true;
        page.columns = 1;
        page.line(self.label(&format!("setting.{}.doc", spec.key)));
        // A blank line between what it does and the facts about it.
        page.line(Text::plain(""));
        let may = self.may_set(spec, view.is_host);
        // The input shows the value itself; without one, a line does.
        if may.is_err() {
            page.line(self.shown_line(spec, view.in_game));
        }
        // Default, when a change applies and whether it is fixed, on one line.
        let default = self.defaults.get(spec.key).expect("every key has a value");
        let mut facts = tr!("kermis.global.menu.default_short", value = self.value_text(spec, default));
        facts = tr!("kermis.global.menu.facts", list = facts, more = Live::when(spec.applies));
        if spec.edit == Edit::Fixed {
            facts = tr!("kermis.global.menu.facts", list = facts, more = tr!("kermis.global.menu.fixed_short"));
        }
        page.line_as(Tone::Muted, facts);
        match may {
            Ok(()) => page.inputs.push(self.input(spec, view)),
            Err(refusal) => page.line(refused(refusal, label)),
        }
        page
    }
}

/// A pre-start check's level as a line's tone: the same three.
fn tone(level: CheckLevel) -> Tone {
    match level {
        CheckLevel::Success => Tone::Success,
        CheckLevel::Warning => Tone::Warning,
        CheckLevel::Failure => Tone::Failure,
    }
}

/// The pre-start check as the Room page says it over Start: the overall level
/// in its tone with the worst reason on the same line ("Can't start yet:
/// 1 more player needed"), then each other reason on a line of its own in
/// its tone. `repeat`: how many times the first line has just been the answer
/// to a press on Start ([`FormLine::repeat`]). One line, not a heading over the
/// reasons, because the page's rows are few: a drawn screen has 24 (the room's
/// `MAX_SCREEN_ROWS`), and the free first row, spleef's five inputs (10 rows,
/// the last on row 9), two rows of buttons (4), a free row and Start with the
/// free row over it (3) take 17 of them: five lines fit, what a game's own checks
/// may give and what a press says among them. Recount from the game's basics and
/// the drawn form's rows (`room/form_draw.rs`) before adding a line.
fn check_lines(checks: &[Check], repeat: u8) -> Vec<(Tone, Text, u8)> {
    let Some((worst, rest)) = checks.split_first() else {
        return vec![(Tone::Success, tr!("kermis.global.check.success"), 0)];
    };
    let reason = worst.reason().clone();
    let first = match worst.level() {
        CheckLevel::Failure => tr!("kermis.global.check.failure", reason = reason),
        _ => tr!("kermis.global.check.warning", reason = reason),
    };
    let mut lines = vec![(tone(worst.level()), first, repeat)];
    lines.extend(rest.iter().map(|check| (tone(check.level()), check.reason().clone(), 0)));
    lines
}
