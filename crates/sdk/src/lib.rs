//! kermis-sdk: what a game is written against (plan §5).
//!
//! A game is a crate that depends on this one only: linked into the room's
//! binary, or built as a WASM component ([`game!`]) for a room to run from a
//! file, from the same source. It exposes
//! `pub fn open(g: &mut GameSetup)`, which sets the [`Lobby`] and says what
//! starts the game; the rest is [`Phase`]s that handle [`Event`]s until they
//! answer a [`Next`].
//!
//! The split with the room host is the one `wit/game.wit` draws (plan
//! decision log, "Native SDK layout"): everything a game's logic touches
//! lives here — the phase machine, timers, the player list in join order and
//! its owner, who may run which command, which menus a phase has open,
//! which regions it watches and who is in them, which teams exist and who is
//! on them, randomness, the SDK's own
//! phases ([`Lobby`], [`Ending`],
//! [`Script`], with its [`Intro`]) — and the host is reached only through
//! the narrow [`Host`] trait. The host calls [`Game::tick`] once per tick with that tick's
//! events, and keeps for itself only what it must enforce: limits,
//! [`Rules`], and players' health (`combat.rs` says why). In a component the `Host` is the WIT's
//! imports (`guest.rs`), and the room's [`Game`] is a [`Remote`] one.
//!
//! The order of one tick, inside [`Game::tick`]:
//!
//! 1. the host's events, in arrival order, each to the current phase (a
//!    transition takes effect at once, so later events go to the new phase);
//!    a hit goes through Attack, Damage and Death before the next event;
//! 2. the region crossings since the last tick ([`Room::watch_region`]):
//!    every leave, then every enter;
//! 3. the timers due this tick, earliest first;
//! 4. each running fade's step for this tick ([`Room::fade`]), which phase
//!    changes do not stop;
//! 5. after every call into a phase, the phase's [`Rules`] go to the host if
//!    they changed.
//!
//! What the tick answers is the events the phases cancelled ([`Room::cancel`]);
//! the host rolls each back on its client in the same tick (plan §5.2).

#![warn(missing_docs)]

// What `game!` and `wit-bindgen` write names this crate from outside, and is used in it too.
#[cfg(target_arch = "wasm32")]
extern crate self as kermis_sdk;

mod answer;
mod boundary;
mod catch;
mod check;
mod combat;
mod countdown;
mod display;
mod ending;
mod entry;
mod fade;
mod form;
#[rustfmt::skip]
mod font_width;
mod game;
mod games;
mod host;
mod hud;
mod intro;
mod item;
mod link;
mod lobby;
mod mannequin;
mod notice;
mod own_modes;
mod phase;
mod random;
mod region;
mod remote;
mod room;
mod rules;
mod scenery;
mod screen;
mod script;
mod settings;
mod staging;
mod strings;
mod tab;
mod talk;
mod team;
mod team_layout;
mod time;
mod vanilla_hud;
mod widgets;

#[cfg(target_arch = "wasm32")]
#[doc(hidden)]
pub mod guest;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

#[cfg(test)]
mod answer_tests;
#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod combat_tests;
#[cfg(test)]
mod display_tests;
#[cfg(test)]
mod fade_tests;
#[cfg(test)]
mod items_tests;
#[cfg(test)]
mod lang_tests;
#[cfg(test)]
mod mannequin_tests;
#[cfg(test)]
mod own_modes_tests;
#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod settings_menu_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod talk_tests;
#[cfg(test)]
mod team_layout_tests;
#[cfg(test)]
mod tests;

use std::fmt;

pub use kermis_lang::{
    Arg, CLIENT_LANGUAGES, Lang, Line, PLURAL_FORMS, PerLang, Span, Strings, Text, lang_files, read_object, tr,
};
#[doc(hidden)]
pub use kermis_lang::{Language, NETWORK, is_code, missing_lines, read_table};

pub use answer::{Answer, Mark, typed};
pub use check::{Check, CheckLevel, NextGame};
pub use combat::{AttackEvent, DamageCause, DamageEvent, DeathEvent, Hit, Hurt, MAX_HEALTH, Respawn};
pub use countdown::CountdownStyle;
pub use display::{Bossbar, BossbarColor, BossbarStyle, Color, Particle, TeamLook};
pub use ending::{Ending, REMATCH_COUNTDOWN};
pub use entry::Entry;
pub use fade::Fade;
pub use form::{
    Form, FormAction, FormAnswer, FormButton, FormButtonKind, FormButtonState, FormInput, FormInputKind, FormLine,
    FormNote, FormOption, FormValue, Tone,
};
pub use game::{Game, GameSetup};
pub use games::GameTitle;
pub use host::{Audience, BlockPos, Host, MENU_KEY_MARK, Pos, Region, Sidebar, Sound, Title};
pub use hud::{Banner, FACE_ADVANCE, HudHeight, HudLine, HudPart, Icon, glyph_advance, text_width};
pub use intro::{INTRO_EXIT, INTRO_LENGTH, Intro, IntroScreen, IntroSide, IntroStep, MAX_INTRO_PLAYERS};
pub use item::{Armor, Item, OFFHAND_SLOT, UseItemEvent, UseTarget};
pub use link::Link;
pub use lobby::Lobby;
pub use mannequin::{Camera, Mannequin, Skin, look_at};
pub use notice::{MAX_NOTICE_WIDTH, Notice, NoticeIcon, NoticeSign};
pub use own_modes::{OwnMode, OwnModeAnswer, OwnModeAsk, OwnModes};
pub use phase::{Next, NoTimer, Phase};
pub use region::MAX_WATCHES;
pub use remote::{Remote, Standing as RemoteState};
pub use room::Room;
pub use rules::{Block, BlockRule, GameMode, Rules, Time, Weather};
pub use scenery::{Scenery, SceneryChoice, SceneryTheme};
pub use screen::{
    BUTTON_MIN_WIDTH, BUTTON_PADDING, Bar, ButtonLook, CHECK_ADVANCE, CHIP_GAP, CHIP_PADDING, Element, FIELD_PADDING,
    INFO_ADVANCE, MAX_BAR_CELLS, MAX_SEGMENTS, MIN_CELL_WIDTH, Pick, ROW_HEIGHT, SEGMENT_PADDING, STEP_WIDTH, Screen,
    ScreenClick, TILE_INSET, TILE_PADDING, TOGGLE_ADVANCE, TOGGLE_LABEL_GAP, TileLook, VALUE_GAP, WIDGET_GAP,
    bar_cells, bar_width, button_width, cells_width, chip_spans, chips_width, main_button_width, segment_spans,
    segmented_width, segments_cycle, stepper_width, value_between, value_slot,
};
pub use script::Script;
pub use settings::{
    Applies, Change, Choice, DEFAULT_PRESET, Edit, Kind, Preset, Problem, Refusal, Session, SettingValue, Settings,
    Shape, Spec, Tier, Unit, Value, When, may_change, spec_of,
};
pub use staging::menu::MAX_COLUMN_MEMBERS;
pub use staging::{Given, SettingsSetup, StartSettings};
pub use strings::{CORE_PREFIX, GAME_PREFIX, core_strings};
#[doc(hidden)]
pub use strings::{core_file, speak};
pub use tab::{Standing, TabHeader, TabRow};
pub use talk::{Command, CommandEvent, LateJoin, Menu, MenuChoice, MenuOption, Perm};
pub use team::MAX_TEAMS;
pub use team_layout::{MAX_TEAM_SLOTS, PALETTE, TeamMode, TeamPick, TeamSupport};
pub use time::{Secs, Ticks, TimerId};
pub use vanilla_hud::VanillaHud;

/// Everything a game usually needs, for `use kermis_sdk::prelude::*`.
pub mod prelude {
    pub use crate::{
        Armor, AttackEvent, Audience, Banner, Block, BlockEvent, BlockPos, BlockRule, Bossbar, BossbarColor,
        BossbarStyle, Camera, ChatEvent, Check, Color, CommandEvent, CountdownStyle, DamageCause, DamageEvent,
        DeathEvent, Ending, Event, Fade, GameMode, GameSetup, HudHeight, HudLine, Icon, Intro, Item, Lang, LateJoin,
        Lobby, MAX_HEALTH, Mannequin, Menu, MenuChoice, Next, NoTimer, Notice, NoticeIcon, OFFHAND_SLOT, Particle,
        PerLang, Perm, Phase, Pick, PlayerId, Pos, Preset, Region, Respawn, Room, Rules, Scenery, SceneryChoice,
        SceneryTheme, Screen, ScreenClick, Script, Secs, Sidebar, Skin, Sound, Standing, TeamMode, TeamSupport, Text,
        Ticks, Time, TimerId, Title, UseItemEvent, UseTarget, VanillaHud, Weather, button_width, choice, lang_files,
        look_at, settings, text_width, tr,
    };
}

/// A game's entry point, one line beside its `open`: `kermis_sdk::game!(open);`.
///
/// In a build for `wasm32-unknown-unknown` it makes the game a component
/// (`guest.rs`), which `docs/spec-uploaded-games.md` says how to build and
/// pack. In a native one it is nothing but a check of `open`'s type: a room
/// the game is linked into calls it by name.
#[macro_export]
macro_rules! game {
    ($open:path) => {
        const _: fn(&mut $crate::GameSetup) = $open;

        #[cfg(target_arch = "wasm32")]
        const _: () = {
            struct Component;

            impl $crate::guest::Opens for Component {
                fn open(setup: &mut $crate::GameSetup) {
                    $open(setup);
                }
            }

    $crate::guest::bindings::export_game!(Component with_types_in $crate::guest::bindings);
        };
    };
}

/// A player in this room, as games name them.
///
/// Opaque and never reused while the room runs: a game that kept the id of a
/// player who left holds a name for nobody rather than for whoever came next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerId(u32);

impl PlayerId {
    /// The id the host gave a player. Host side only: a game gets its ids
    /// from events and [`Room::players`], never makes one.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// The number behind the id, for the host.
    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl fmt::Display for PlayerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "p{}", self.0)
    }
}

/// One chat line, as the player typed it.
///
/// The host broadcasts it to everybody as a system message after the game
/// has seen it (plan decision log: chat is unsigned).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatEvent {
    /// Who said it.
    pub player: PlayerId,
    /// What they said.
    pub text: String,
}

/// A player breaking or placing a block (plan §5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockEvent {
    /// Who.
    pub player: PlayerId,
    /// Where.
    pub pos: BlockPos,
    /// For a break, the block that is there; for a placement, the block
    /// going there.
    pub block: Block,
}

/// What the host reports happened since the last tick: the events that do
/// not come from the game's own timers. Handed to [`Game::tick`].
///
/// `PartialEq` only: combat events carry health as `f32`.
#[derive(Debug, Clone, PartialEq)]
pub enum RoomEvent {
    /// A player is in the world and everybody can see them.
    Join(PlayerId),
    /// A player has gone: [`Event::Leave`].
    Leave(PlayerId),
    /// A player said something in chat: [`Event::Chat`]. Cancellable.
    Chat(ChatEvent),
    /// A player broke a block the rules let them break: [`Event::BlockBreak`].
    /// Cancellable.
    BlockBreak(BlockEvent),
    /// A player placed a block the rules let them place:
    /// [`Event::BlockPlace`]. Cancellable.
    BlockPlace(BlockEvent),
    /// A player used the item in their hand: [`Event::UseItem`].
    /// Cancellable.
    UseItem(UseItemEvent),
    /// A player went below [`Rules::void_below`]: [`Event::FellIntoVoid`].
    FellIntoVoid(PlayerId),
    /// A player ran a command the game declared. The host never reports an
    /// undeclared one; who may run it is checked on the game's side.
    Command(CommandEvent),
    /// A player answered a menu the host showed them and still had open,
    /// with an option it offered, or closed it.
    MenuChoice(MenuChoice),
    /// A player clicked a button or a toggle of the screen the host showed
    /// them and still had open, or closed it.
    ScreenClick(ScreenClick),
    /// A player answered the form the host showed them and still had open
    /// ([`Host::form`]). The SDK's own: no phase hears of it.
    Form(FormAnswer),
    /// A player asked their client for the room's menu: the button the
    /// host put in the pause screen, or the quick-actions key. The SDK's
    /// own, as `/menu` is: no phase hears of it.
    OpenRoomMenu(PlayerId),
    /// A player hit another, and the host let them: [`Event::Attack`].
    /// Cancellable. Uncancelled, the SDK takes it on as a [`Hit`] in the same
    /// tick.
    Attack(AttackEvent),
    /// A player is hit by something other than a player: a landing
    /// ([`DamageCause::Fall`]), the void ([`DamageCause::Void`]), hunger
    /// ([`DamageCause::Game`]). Reported only while [`Rules::damage`] is on;
    /// the amount is before armor. The SDK asks [`Host::would_hurt`] what it
    /// costs before the phase hears of it.
    Damage(Hit),
    /// A player's health reached zero outside a hit:
    /// [`Room::set_health`] to zero in the tick before ([`Event::Death`]).
    Death(DeathEvent),
}

impl RoomEvent {
    /// The player the event is about.
    pub fn player(&self) -> PlayerId {
        match self {
            RoomEvent::Join(player)
            | RoomEvent::Leave(player)
            | RoomEvent::FellIntoVoid(player)
            | RoomEvent::OpenRoomMenu(player) => *player,
            RoomEvent::Chat(chat) => chat.player,
            RoomEvent::BlockBreak(event) | RoomEvent::BlockPlace(event) => event.player,
            RoomEvent::UseItem(event) => event.player,
            RoomEvent::Command(command) => command.player,
            RoomEvent::MenuChoice(choice) => choice.player,
            RoomEvent::ScreenClick(click) => click.player,
            RoomEvent::Form(answer) => answer.player,
            RoomEvent::Attack(attack) => attack.attacker,
            RoomEvent::Damage(hit) => hit.player,
            RoomEvent::Death(death) => death.player,
        }
    }

    /// Whether a phase may cancel it ([`Room::cancel`]).
    pub fn is_cancellable(&self) -> bool {
        matches!(
            self,
            RoomEvent::Chat(_)
                | RoomEvent::BlockBreak(_)
                | RoomEvent::BlockPlace(_)
                | RoomEvent::UseItem(_)
                | RoomEvent::Attack(_)
                | RoomEvent::Damage(_)
        )
    }
}

/// Something a phase is told about, in the order it happened (plan §5.4).
///
/// `PartialEq` only: combat events carry health as `f32`.
#[derive(Debug, Clone, PartialEq)]
pub enum Event<T> {
    /// A player joined. The SDK's lobby phases hear every join; a game's
    /// own phases hear one only with [`LateJoin::Join`]
    /// ([`GameSetup::late_join`]).
    Join(PlayerId),
    /// A player has gone. They are already out of [`Room::players`] (and,
    /// if they were the owner, [`Room::owner`] is another or none); their name
    /// still resolves while this event is handled.
    Leave(PlayerId),
    /// A player said something in chat. ✋ [`Room::cancel`] keeps the line
    /// from everybody.
    Chat(ChatEvent),
    /// A player broke a block that [`Rules::break_blocks`] allows. ✋
    /// [`Room::cancel`] puts it back on the player's screen. Until the tick
    /// is over [`Room::block`] still shows it there; after it the host takes
    /// the block away, unless the phase cancelled the event or put another
    /// block there.
    BlockBreak(BlockEvent),
    /// A player placed a block that [`Rules::place_blocks`] allows, from the
    /// item in their hand. ✋ [`Room::cancel`] takes it away from the
    /// player's screen and leaves their stack whole. Until the tick is over
    /// [`Room::block`] still shows what the cell held; after it the host
    /// places the block and takes one item from the stack, unless the phase
    /// cancelled the event or changed the cell.
    BlockPlace(BlockEvent),
    /// A player used an item: a right click with it on the air, or on a
    /// block where nothing was placed (an item that is no block, a block the
    /// rules do not let them place). ✋ Nothing happens either way — the
    /// host has no item behaviour, throws nothing and eats nothing — so
    /// [`Room::cancel`] only tells the SDK's own bookkeeping; the player's
    /// client is put right in both cases.
    UseItem(UseItemEvent),
    /// A player went below [`Rules::void_below`]. Once per fall: again only
    /// after they were teleported or came back above it. Spectators never
    /// fall.
    FellIntoVoid(PlayerId),
    /// A player ran one of the game's commands, and was allowed to
    /// ([`Perm`]).
    Command(CommandEvent),
    /// A player answered a menu this phase showed ([`Room::menu`]), or
    /// closed it. A menu shown by an earlier phase was closed when it ended
    /// and is never answered here.
    MenuChoice(MenuChoice),
    /// A player clicked a button or a toggle of a screen this phase showed
    /// ([`Room::screen`]), or closed it. A screen shown by an earlier phase
    /// was closed when it ended and is never clicked here.
    ScreenClick(ScreenClick),
    /// A player came into a region this phase watches
    /// ([`Room::watch_region`]), by its id: once, until they leave it.
    EnterRegion(PlayerId, String),
    /// A player left a region this phase watches, by its id — walking out,
    /// or made a spectator (spectators are in no region). A player who
    /// leaves the room gets [`Event::Leave`] instead.
    LeaveRegion(PlayerId, String),
    /// One of this phase's timers, set with [`Room::after`] or
    /// [`Room::every`].
    Timer(T),
    /// A player hit another: [`Rules::pvp`] is on, neither is spectating,
    /// the victim is in reach and is somebody else, and the two are not
    /// teammates unless [`Rules::friendly_fire`] is on too (a hit between
    /// teammates without it never reaches the phase). ✋ [`Room::cancel`]
    /// makes it land nowhere; [`Room::set_damage`] changes what it deals.
    /// Uncancelled, [`Event::Damage`] follows at once, if the host lets the
    /// hit hurt ([`Rules::damage`], the victim's hurt cooldown).
    Attack(AttackEvent),
    /// A player is about to lose health. ✋ [`Room::cancel`] spares them;
    /// [`Room::set_damage`] changes how much they lose. Comes at once after
    /// the [`Event::Attack`] it follows, or as the host reports a fall, the
    /// void or hunger; never while [`Rules::damage`] is off. If it empties
    /// their health, [`Event::Death`] follows at once.
    Damage(DamageEvent),
    /// A player died. Not cancellable: the host has already healed them,
    /// and once the phase has handled this the SDK puts them where
    /// [`Rules::respawn`] says — unless the phase answered with another
    /// phase, which then decides.
    Death(DeathEvent),
}

impl<T> Event<T> {
    /// The event a phase is handed for a host event. A host
    /// [`RoomEvent::Damage`] has no event of its own: the SDK turns it into
    /// [`Event::Damage`] with the health it costs, after asking the host.
    /// The room menu's events are the SDK's and have none either.
    pub(crate) fn from_room(event: RoomEvent) -> Option<Self> {
        Some(match event {
            RoomEvent::Join(player) => Event::Join(player),
            RoomEvent::Leave(player) => Event::Leave(player),
            RoomEvent::Chat(chat) => Event::Chat(chat),
            RoomEvent::BlockBreak(event) => Event::BlockBreak(event),
            RoomEvent::BlockPlace(event) => Event::BlockPlace(event),
            RoomEvent::UseItem(event) => Event::UseItem(event),
            RoomEvent::FellIntoVoid(player) => Event::FellIntoVoid(player),
            RoomEvent::Command(command) => Event::Command(command),
            RoomEvent::MenuChoice(choice) => Event::MenuChoice(choice),
            RoomEvent::ScreenClick(click) => Event::ScreenClick(click),
            RoomEvent::Attack(attack) => Event::Attack(attack),
            RoomEvent::Death(death) => Event::Death(death),
            RoomEvent::Damage(_) | RoomEvent::Form(_) | RoomEvent::OpenRoomMenu(_) => return None,
        })
    }
}
