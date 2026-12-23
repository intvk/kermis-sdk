//! The [`Host`] trait: everything the SDK asks of the room, and the values
//! that cross with it.
//!
//! This is the boundary an uploaded game is on the other side of, in
//! `wit/game.wit` call for call, so it stays narrow: room
//! actions that need the world or the players' clients, the current
//! [`Rules`], and a warning line. Whatever can live on the game's side —
//! phases, timers, the player list in join order, the owner, randomness,
//! who is spectating, which regions are watched and who is in them — lives
//! in the SDK and never crosses. Every value here
//! is plain data (strings, numbers, small structs) so each maps onto a WIT
//! type.
//!
//! Three answers go the other way without a method of their own: the events
//! the game cancelled are what [`crate::Game::tick`] returns (indices into
//! the events it was handed), and the arenas a game ships and the commands
//! it declares are read by the host from [`crate::Game::arenas`] and
//! [`crate::Game::commands`] once, before the first tick (an uploaded
//! game's arenas come from its package).
//!
//! A hit's answer does have methods: what a phase settles for a hit (the
//! damage it set, or its cancel) is handed to [`Host::hurt`] in the middle
//! of the tick, because whether the player died must be known before the
//! next event is handled (`combat.rs`). An index list returned after the
//! tick could only say it a tick late.
//!
//! The host clamps every call to its limits (plan §5.8) and never fails one:
//! from the game's side an action always "works".
//!
//! Every word crosses already rendered, in the language of whoever reads it
//! ([`Lang`], `lang.rs`): the SDK renders a broadcast once per language
//! present and sends each to that language's players
//! ([`Audience::Lang`]). What stays up — the sidebar, a boss bar, a menu, a
//! screen or a form — crosses as a [`PerLang`], one version per language: the host
//! shows each player theirs and, when a player's client switches language,
//! shows them the other version itself, as it redraws them for a client
//! that gains or loses the pack.

use std::borrow::Cow;

use kermis_lang::{Lang, PerLang, Text};

use crate::PlayerId;
use crate::answer::Answer;
use crate::combat::{Hit, Hurt};
use crate::countdown::CountdownStyle;
use crate::display::{Bossbar, Color, Particle, TeamLook};
use crate::form::Form;
use crate::hud::{Banner, HudLine};
use crate::intro::IntroStep;
use crate::item::Item;
use crate::mannequin::{Camera, Mannequin};
use crate::notice::Notice;
use crate::own_modes::OwnModeAsk;
use crate::rules::{Block, Rules};
use crate::scenery::Scenery;
use crate::screen::Screen;
use crate::tab::{TabHeader, TabRow};
use crate::talk::Menu;
use crate::time::Ticks;

/// In a line of [`Host::actionbar`]: where the name of the key that opens the
/// room menu goes. Only the client knows it, since a player may have moved it.
/// No player string has this character.
pub const MENU_KEY_MARK: char = '\u{FFFC}';

/// The room as the SDK sees it. Implemented by the room host (and by
/// [`crate::testing::TestRoom`]'s in-memory host); games never call it, they
/// call [`crate::Room`], which wraps it.
pub trait Host {
    /// A player's name: see [`crate::Room::name`].
    fn name(&self, player: PlayerId) -> String;
    /// The language a player reads, from what their client is set to:
    /// see [`crate::Room::lang`]. English for an id that names nobody.
    fn lang(&self, player: PlayerId) -> Lang;
    /// Where a player is: see [`crate::Room::position`].
    fn position(&self, player: PlayerId) -> Option<Pos>;
    /// Move a player, turned to `look` (yaw, pitch) or, with `None`,
    /// keeping the way they look: see [`crate::Room::teleport`] and
    /// [`crate::Room::teleport_facing`].
    fn teleport(&mut self, player: PlayerId, to: Pos, look: Option<(f32, f32)>);
    /// A system message in chat, rendered for its audience.
    fn message(&mut self, to: Audience, text: &str);
    /// The platform's own words in chat, each line a message as
    /// [`Host::message`] sends: the first behind the answer's
    /// [`crate::Mark`], names in a colour of their own. The SDK's alone, for
    /// what it answers; what a game says ([`crate::Room::message`]) has no
    /// mark.
    fn answer(&mut self, to: Audience, answer: &Answer);
    /// A title (and subtitle) in the middle of the screen. A title with a
    /// [`Title::banner`] is drawn with the server pack's picture for each
    /// player whose client loaded the pack and as its text for the rest, as
    /// [`Host::actionbar_hud`] draws a line. Its texts are rendered for
    /// its audience already, plain ([`Text::as_str`]).
    fn title(&mut self, to: Audience, title: &Title);
    /// The line above the hotbar, rendered for its audience.
    /// Where [`MENU_KEY_MARK`] stands in it, the player's own key goes.
    fn actionbar(&mut self, to: Audience, text: &str);
    /// The line above the hotbar, drawn with the server pack's pictures for
    /// each player whose client loaded the pack and as plain text for the
    /// rest: see [`crate::Room::actionbar_hud`].
    fn actionbar_hud(&mut self, to: Audience, line: &HudLine);
    /// News beside the game ([`crate::Room::notice`]): a toast for each
    /// player whose client loaded the server pack, and for the rest
    /// [`Notice::without_pack`] in the notice's place. Its texts are rendered
    /// for its audience already, plain ([`Text::as_str`]).
    fn notice(&mut self, to: Audience, notice: &Notice);
    /// Show a sidebar, a version per language, or with `None` take it
    /// away. Each player is shown their language's, its lines drawn as
    /// [`Host::actionbar_hud`] draws a line, and drawn again for a player
    /// whose client gains or loses the pack or switches language.
    fn sidebar(&mut self, to: Audience, sidebar: Option<&PerLang<Sidebar>>);
    /// The Tab list's lines above the names but the server's own name, a
    /// version per language ([`crate::tab`]): for everybody from now on,
    /// and for whoever comes later. Called when it reads differently.
    fn tab_header(&mut self, header: &PerLang<TabHeader>);
    /// How the players stand, in the Tab list's order, best first
    /// ([`crate::Room::standing`]), or with `None` nobody: each one's place
    /// in the list, the number beside their name, and the name in grey for
    /// one who is out. Whoever is not among the rows comes after those who
    /// are, in the order they came in. The host remembers it for a player who
    /// joins later, and forgets a player who leaves.
    fn standing(&mut self, rows: Option<&[TabRow]>);
    /// Play a sound where each listener stands.
    fn sound(&mut self, to: Audience, sound: &Sound);
    /// The rules from now on. Called whenever the current phase's
    /// [`crate::Phase::rules`] differ from what was last sent.
    fn set_rules(&mut self, rules: &Rules);
    /// Put one player in spectator mode, whatever [`Rules::game_mode`]
    /// says, or (`false`) back in the rules' mode. The SDK keeps the list
    /// of spectators; the host only applies the mode, and keeps applying it
    /// across rule changes.
    fn set_spectator(&mut self, player: PlayerId, spectator: bool);
    /// The block at a position: see [`crate::Room::block`].
    ///
    /// The name is the host's own `&'static str` (its block table owns
    /// every name). To a component a string arrives instead, and the guest
    /// side of the boundary turns it into a [`Block`].
    fn block(&self, at: BlockPos) -> Block;
    /// Set every block in a box: see [`crate::Room::fill`].
    fn fill(&mut self, from: BlockPos, to: BlockPos, block: Block);
    /// Place one of the game's arenas at the room's arena origin: see
    /// [`crate::Room::load_arena`].
    fn load_arena(&mut self, name: &str);
    /// Show one player a menu (see [`crate::Room::menu`]). The host
    /// remembers what it offered: an answer comes back as
    /// [`crate::RoomEvent::MenuChoice`] only for this menu, while it is
    /// open, with one of its options or none (closed). A menu over the
    /// host's limits is dropped with a warning. It comes rendered in every
    /// language, the same ids in each: the player sees theirs, and the
    /// other if their client switches language while it is open.
    fn menu(&mut self, player: PlayerId, menu: &PerLang<Menu>);
    /// Take down the menu a player has open: see [`crate::Room::close_menu`].
    fn close_menu(&mut self, player: PlayerId);
    /// Show one player a screen (see [`crate::Room::screen`]), in place of
    /// any screen or menu they had open. The host remembers what it showed:
    /// a click comes back as [`crate::RoomEvent::ScreenClick`] only for this
    /// screen, while it is open, with the id of one of its buttons or
    /// toggles or none (closed). A screen over the host's limits is dropped
    /// with a warning. It comes in a version per language, as the game laid
    /// each out: the player sees theirs, and the other if their client
    /// switches language while it is open.
    fn screen(&mut self, player: PlayerId, screen: &PerLang<Screen>);
    /// Take down the screen a player has open: see
    /// [`crate::Room::close_screen`].
    fn close_screen(&mut self, player: PlayerId);
    /// Show one player a form (`form.rs`): the SDK's room menu, which lives
    /// outside the phases. The host remembers what it showed: an answer
    /// comes back as [`crate::RoomEvent::Form`] only for this form, while it
    /// is open, with one of its buttons (or a close) and values its inputs
    /// could hold. A form takes the player's one dialog while it is open: a
    /// menu or a screen the game shows them meanwhile is kept, unseen and
    /// unanswerable, and shown when the form closes (unless the game closed
    /// it first). A form over the host's limits is dropped with a warning.
    /// It comes in a version per language, the same ids in each: the player
    /// sees theirs, and the other if their client switches language while
    /// it is open.
    fn form(&mut self, player: PlayerId, form: &PerLang<Form>);
    /// Take down the form a player has open, showing them what it kept:
    /// see [`Host::form`].
    fn close_form(&mut self, player: PlayerId);
    /// A player who hosts wants the room's group in another of the games
    /// the host offered ([`crate::Game::offer_games`]), by its id. The host
    /// passes it on and answers the player itself: from the SDK's side this
    /// game goes on until its players leave.
    fn switch_game(&mut self, player: PlayerId, game: &str);
    /// A player who hosts picked who enters the room, by the option's id
    /// ([`crate::Entry`]). The host asks whoever decides; what then holds comes
    /// back as [`crate::Game::set_entry`], a refusal as
    /// [`crate::Game::entry_refused`].
    fn entry(&mut self, player: PlayerId, option: &str);
    /// The room's owner asks something of the modes they made of the game.
    /// The host asks whoever keeps them; what there then is comes back as
    /// [`crate::Game::set_own_modes`], and what came of it as
    /// [`crate::Game::own_mode_answered`]. Only in a room whose host has
    /// said which modes there are.
    fn own_mode(&mut self, player: PlayerId, ask: OwnModeAsk);
    /// Set the full-screen effects one player's client draws, replacing
    /// any before: see [`crate::Room::post_effects`].
    fn post_effects(&mut self, player: PlayerId, effects: &[String]);
    /// Take a player out of the room with a message, rendered for them: a
    /// late joiner the game turns away ([`crate::LateJoin::Deny`]). Their
    /// leave follows as for anybody whose connection ends.
    fn send_home(&mut self, player: PlayerId, reason: &str);
    /// Add items to a player's inventory: see [`crate::Room::give`].
    ///
    /// The host owns the inventory — placing a block takes an item from it
    /// on the host's side, and the client is answered from it — so giving
    /// crosses whole rather than as slot writes the SDK could not compute.
    fn give(&mut self, player: PlayerId, item: &Item);
    /// Put a stack in one slot, or with `None` empty it: see
    /// [`crate::Room::set_slot`].
    fn set_slot(&mut self, player: PlayerId, slot: u8, item: Option<&Item>);
    /// Show a boss bar under the game's id for it, to everybody, or (with
    /// `None`) take it down: see [`crate::Room::bossbar`] and
    /// [`crate::Room::remove_bossbar`]. A bar comes in a version per
    /// language; each player sees their language's title, and its progress,
    /// colour and style are the English version's. The host remembers what
    /// it showed: a player who joins later is shown the bars as they are, and
    /// one whose client switches language their titles in it.
    fn bossbar(&mut self, id: &str, bar: Option<&PerLang<Bossbar>>);
    /// Take down every boss bar. Kept apart from [`Host::bossbar`] so that
    /// the SDK need not list the ids a game used: it does this when a new
    /// game starts, through the lobby or a rematch.
    fn remove_bossbars(&mut self);
    /// Show `count` particles around a point: see [`crate::Room::particles`].
    fn particles(&mut self, at: Pos, particle: Particle, count: u32);
    /// Put a player on a team, taking them off the one they were on, or
    /// (`None`) on none. The host only shows teams: members' names in the
    /// team's colour, in the tab list and over their heads. It remembers
    /// who is on which and tells a player who joins later, and it forgets
    /// a player who leaves, so the SDK does not call this for leavers. The
    /// SDK keeps the membership (it is game state, which combat will ask
    /// of it); a team's name and colour change by calling this again for
    /// each member with the new look. The name comes in every language, as
    /// the SDK rendered it; the host shows each viewer theirs.
    ///
    /// One call per player rather than one per team: a team is nothing but
    /// its members' look, so a late joiner is told from what the host
    /// remembers about each player, and nothing else has to be kept in step.
    fn set_team(&mut self, player: PlayerId, team: Option<&TeamLook>);
    /// Put a text after a player's name in the tab list and over their head,
    /// or (`None`) take it away: see [`crate::Room::set_suffix`]. A version
    /// per language, already rendered: each viewer is shown their own. The
    /// host cuts it to its limit, remembers it for a player who joins later,
    /// and forgets it with a player who leaves.
    fn set_suffix(&mut self, player: PlayerId, suffix: Option<&PerLang<String>>);
    /// What a hit would cost a player in health — after the hurt cooldown
    /// (inside it a hit counts only by what it adds to the last one) and
    /// after the armor they wear — or `None` when it would not land at all:
    /// the player is gone or spectating, [`Rules::damage`] is off, or the
    /// cooldown keeps it out. Changes nothing.
    fn would_hurt(&self, hit: &Hit) -> Option<f32>;
    /// Take `amount` of health from the player for this hit, as the phase
    /// settled it: start the hurt cooldown, show the hit to everybody (and
    /// push the player back, by [`Rules::knockback`]), and say whether the
    /// player died. A player whose health reaches zero is healed at once,
    /// and everybody is told the death in chat. The host checks again what
    /// [`Host::would_hurt`] checked, so a hit the phase made pointless (it
    /// made the player a spectator) is [`Hurt::Refused`].
    fn hurt(&mut self, hit: &Hit, amount: f32) -> Hurt;
    /// Set a player's health, from 0 to [`crate::MAX_HEALTH`] (the SDK
    /// clamps it): see [`crate::Room::set_health`]. The host reports a death
    /// as [`crate::RoomEvent::Death`] at the start of the next tick.
    fn set_health(&mut self, player: PlayerId, health: f32);
    /// Full health and food: see [`crate::Room::heal`].
    fn heal(&mut self, player: PlayerId);
    /// [`Host::heal`] and move the player to the world spawn: where
    /// [`crate::Respawn::AtSpawn`] puts the dead.
    fn respawn(&mut self, player: PlayerId);
    /// Something the SDK noticed the game do wrong (a timer of the wrong
    /// type, a timer over the limit). Logged by the host; never shown to
    /// players.
    fn warn(&mut self, text: &str);
    /// A line of the game's own for whoever runs the server. Logged by the
    /// host; never shown to players.
    fn log(&mut self, text: &str);
    /// Stand a mannequin under the game's id for it, for everybody, or
    /// (with `None`) take it away: see [`crate::Room::mannequin`] and
    /// [`crate::Room::remove_mannequin`]. The host remembers what it
    /// stood, and a player who joins later is shown the mannequins as they
    /// are. Taking one away first gives the view back to whoever looked
    /// through it. A mannequin over the host's limits is dropped with a
    /// warning.
    fn mannequin(&mut self, id: &str, mannequin: Option<&Mannequin>);
    /// Take every mannequin away. Kept apart from [`Host::mannequin`] so
    /// that the SDK need not list the ids a game used: it does this when a
    /// new game starts, through the lobby or a rematch.
    fn remove_mannequins(&mut self);
    /// Move one player's view ([`crate::Room::camera`]), or with `None`
    /// give it back to their own eyes. The host keeps each player's view
    /// and gives it back itself when what it looks through goes; a camera
    /// on a mannequin it does not have is dropped with a warning. While a
    /// view is away the host keeps the player's own client in spectator
    /// mode, across rule changes, and their real mode comes back with it.
    fn camera(&mut self, player: PlayerId, camera: Option<&Camera>);
    /// The match intro's screen ([`crate::Intro`]): put it up for everybody
    /// here now, count over it, take it down. The host draws it for each
    /// player as their client can — with the server pack's backdrop, cards
    /// and sliding for one that loaded it, as a title of faces for the
    /// rest — and remembers whose faces and names it showed, so a player
    /// who leaves stays on it to the end; one who comes later is not shown
    /// it. A show is one message against the budget.
    fn intro(&mut self, step: &IntroStep);
    /// One number of a countdown ([`crate::Script::countdown`]), in the
    /// title, in `style` ([`CountdownStyle`]): for everybody here, or, while
    /// an intro's screen is up, for everybody it was shown to, over it (and
    /// for nobody while it is leaving). The host draws it for each player as
    /// their client can and animates it itself, a frame a tick, until it
    /// settles; a title the game sends in the meantime takes the line and
    /// ends the animation. One message against the budget per number.
    /// `beat` is how long it stands before it fades
    /// ([`crate::Script::countdown_beat`]); over an intro's screen it stands
    /// until the screen goes.
    fn countdown(&mut self, number: u32, style: CountdownStyle, beat: Ticks);
    /// Generate this landscape round the arena, or with `None` take the
    /// landscape away ([`crate::scenery`]). Returns at once: a landscape is
    /// built beside the game, and until it is ready the world, its bounds
    /// and its sky stay as they are; then, between two ticks, it takes the
    /// old one's place, every chunk sent to everybody again, the blocks the
    /// game has in the keep-out by then kept. `None` takes effect before
    /// this returns. The last ask wins: one still building is dropped for
    /// another, and asking again for what was asked last, standing or still
    /// building, changes nothing. One that cannot be built is logged, and
    /// may be asked for again.
    ///
    /// The one [`Host::prepare_scenery`] was told of, if it is ready, takes
    /// effect before this returns too.
    fn scenery(&mut self, scenery: Option<&Scenery>);
    /// The next [`Host::scenery`] will most likely be this: build it now,
    /// after any still on its way, and keep it unseen until then. Another
    /// takes its place; `None` drops it.
    fn prepare_scenery(&mut self, scenery: Option<&Scenery>);
}

/// Who an action is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// Everybody in the room.
    All,
    /// One player.
    Player(PlayerId),
    /// Everybody who reads this language: one rendering of a broadcast.
    Lang(Lang),
}

/// A point in the world, in blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pos {
    /// East (+) and west (−).
    pub x: f64,
    /// Up (+) and down (−).
    pub y: f64,
    /// South (+) and north (−).
    pub z: f64,
}

impl Pos {
    /// A point from its three coordinates.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
}

/// The position of one block: the block whose cell holds the points from
/// `(x, y, z)` up to, not including, `(x + 1, y + 1, z + 1)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockPos {
    /// East (+) and west (−).
    pub x: i32,
    /// Up (+) and down (−).
    pub y: i32,
    /// South (+) and north (−).
    pub z: i32,
}

impl BlockPos {
    /// A block from its three coordinates.
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// The block a point is in. Coordinates past `i32` saturate.
    pub fn containing(pos: Pos) -> Self {
        Self { x: pos.x.floor() as i32, y: pos.y.floor() as i32, z: pos.z.floor() as i32 }
    }

    /// The block `dy` above (or, negative, below) this one.
    pub const fn up(self, dy: i32) -> Self {
        Self { y: self.y.saturating_add(dy), ..self }
    }
}

/// A box between two corners, both inclusive: [`Rules::bounds`] and
/// [`crate::Room::watch_region`].
///
/// [`Region::new`] sorts the corners; a region written out by hand with them
/// the wrong way round still means the box between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    /// The corner with the smallest coordinates.
    pub min: Pos,
    /// The corner with the largest coordinates.
    pub max: Pos,
}

impl Region {
    /// The box between any two opposite corners. A coordinate that is not
    /// a number stays one, so the box contains nothing and the host refuses
    /// it as bounds, rather than quietly taking the other corner's.
    pub fn new(a: Pos, b: Pos) -> Self {
        let low = |a: f64, b: f64| if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) };
        let high = |a: f64, b: f64| if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) };
        Self {
            min: Pos::new(low(a.x, b.x), low(a.y, b.y), low(a.z, b.z)),
            max: Pos::new(high(a.x, b.x), high(a.y, b.y), high(a.z, b.z)),
        }
    }

    /// The box that holds every block between two corner blocks, both
    /// included: from the low corner of the one to the high corner of the
    /// other.
    pub fn blocks(a: BlockPos, b: BlockPos) -> Self {
        let low = |a: i32, b: i32| f64::from(a.min(b));
        let high = |a: i32, b: i32| f64::from(a.max(b)) + 1.0;
        Self {
            min: Pos::new(low(a.x, b.x), low(a.y, b.y), low(a.z, b.z)),
            max: Pos::new(high(a.x, b.x), high(a.y, b.y), high(a.z, b.z)),
        }
    }

    /// Whether a point is inside, edges included. A point that is not a
    /// number on some axis is inside nothing.
    pub fn contains(&self, pos: Pos) -> bool {
        let sorted = Region::new(self.min, self.max);
        let within = |v: f64, lo: f64, hi: f64| lo <= v && v <= hi;
        within(pos.x, sorted.min.x, sorted.max.x)
            && within(pos.y, sorted.min.y, sorted.max.y)
            && within(pos.z, sorted.min.z, sorted.max.z)
    }

    /// The point inside nearest to `pos`: `pos` itself when it is inside,
    /// else the point on the box's surface each axis is clamped to.
    pub fn nearest(&self, pos: Pos) -> Pos {
        let sorted = Region::new(self.min, self.max);
        // Not `f64::clamp`, which panics on a corner that is not a number.
        let clamp = |v: f64, lo: f64, hi: f64| v.max(lo).min(hi);
        Pos::new(
            clamp(pos.x, sorted.min.x, sorted.max.x),
            clamp(pos.y, sorted.min.y, sorted.max.y),
            clamp(pos.z, sorted.min.z, sorted.max.z),
        )
    }
}

/// A title, its subtitle and how long it shows.
///
/// Its two lines are [`Text`]s, rendered for each player in their language;
/// a `&str` is plain text, the same in every language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    /// The big line.
    pub title: Text,
    /// Shown under the title; empty for none.
    pub subtitle: Text,
    /// Ticks to fade in.
    pub fade_in: Ticks,
    /// Ticks shown in full.
    pub stay: Ticks,
    /// Ticks to fade out.
    pub fade_out: Ticks,
    /// The colour of the title line; `None` for the client's white.
    pub color: Option<Color>,
    /// Whether the title line is bold.
    pub bold: bool,
    /// The colour of the subtitle; `None` for the client's white.
    pub subtitle_color: Option<Color>,
    /// Whether the subtitle is bold.
    pub subtitle_bold: bool,
    /// A picture of the server pack shown in place of the title line to a
    /// player whose client loaded the pack; one without it sees the title
    /// line, in its colour and boldness. The subtitle shows either way.
    pub banner: Option<Banner>,
    /// Shown only to players whose client did not load the server pack:
    /// the stand-in for what the pack shows the rest, such as a post
    /// effect. A player with the pack is sent nothing of it.
    pub only_without_pack: bool,
}

impl Title {
    /// Vanilla's default timing: 10 ticks in, 70 shown, 20 out.
    pub fn new(title: impl Into<Text>) -> Self {
        Self {
            title: title.into(),
            subtitle: Text::default(),
            fade_in: Ticks(10),
            stay: Ticks(70),
            fade_out: Ticks(20),
            color: None,
            bold: false,
            subtitle_color: None,
            subtitle_bold: false,
            banner: None,
            only_without_pack: false,
        }
    }

    /// With a subtitle under the title.
    pub fn subtitle(mut self, subtitle: impl Into<Text>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// With the title line in a colour (the subtitle keeps its own:
    /// [`Title::subtitle_styled`]).
    pub fn colored(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// With the title line in bold.
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    /// With the subtitle in a colour, bold or not.
    pub fn subtitle_styled(mut self, color: Option<Color>, bold: bool) -> Self {
        self.subtitle_color = color;
        self.subtitle_bold = bold;
        self
    }

    /// With a picture of the server pack in place of the title line, for a
    /// player whose client loaded the pack: the title line is what a player
    /// without it sees.
    pub fn banner(mut self, banner: Banner) -> Self {
        self.banner = Some(banner);
        self
    }

    /// Only for players without the server pack: see
    /// [`Title::only_without_pack`].
    pub fn only_without_pack(mut self) -> Self {
        self.only_without_pack = true;
        self
    }

    /// With other timing than vanilla's default.
    pub fn times(mut self, fade_in: Ticks, stay: Ticks, fade_out: Ticks) -> Self {
        (self.fade_in, self.stay, self.fade_out) = (fade_in, stay, fade_out);
        self
    }
}

impl From<&str> for Title {
    fn from(text: &str) -> Self {
        Title::new(text)
    }
}

impl From<String> for Title {
    fn from(text: String) -> Self {
        Title::new(text)
    }
}

impl From<Text> for Title {
    fn from(text: Text) -> Self {
        Title::new(text)
    }
}

impl Title {
    /// This title with its texts rendered in one language, plain.
    pub(crate) fn rendered(&self, render: impl Fn(&Text) -> String) -> Title {
        Title { title: Text::plain(render(&self.title)), subtitle: Text::plain(render(&self.subtitle)), ..self.clone() }
    }
}

/// The scoreboard on the right of the screen: a heading and lines, top
/// first. The host shows at most 15 lines (plan §5.8), and beside them, at
/// the right edge, only what [`Sidebar::scores`] puts there.
///
/// A line is plain text or a [`HudLine`], drawn for each player as their
/// client can, as the action bar draws one: icons, gaps and panels with
/// the server pack, symbols and spaces without it, and a player's face
/// ([`HudLine::face`]) either way. A line's [`HudLine::height`] means
/// nothing here: the client draws the sidebar's lines where it puts them,
/// and the host ignores the height with a warning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sidebar {
    /// The heading.
    pub title: String,
    /// The lines, top first.
    pub lines: Vec<HudLine>,
    /// What stands at the right edge beside each line, where vanilla draws
    /// a score: by the line's place, nothing beside a line this does not
    /// reach. Drawn as the lines are.
    pub scores: Vec<HudLine>,
}

impl Sidebar {
    /// A sidebar from its heading and lines: text, or [`HudLine`]s.
    pub fn new(title: impl Into<String>, lines: impl IntoIterator<Item = impl Into<HudLine>>) -> Self {
        Self { title: title.into(), lines: lines.into_iter().map(Into::into).collect(), scores: Vec::new() }
    }

    /// With a score beside each line, top first, in white: a column at the
    /// right edge, lined up by the client itself, whatever the lines' widths.
    pub fn scores(self, scores: impl IntoIterator<Item = impl ToString>) -> Self {
        self.score_lines(scores.into_iter().map(|score| HudLine::new().colored(score.to_string(), Color::White)))
    }

    /// [`Sidebar::scores`] of more than a number: hearts, say. The one way to
    /// line pictures up for players without the pack, whose gaps are whole
    /// spaces.
    pub fn score_lines(mut self, scores: impl IntoIterator<Item = HudLine>) -> Self {
        self.scores = scores.into_iter().collect();
        self
    }
}

/// A sound by its resource name, at a volume and pitch.
///
/// Any name the client knows plays, vanilla or from a resource pack; a name
/// it does not know plays nothing, so a sound of the game's own pack can
/// name a vanilla one for clients without it ([`Sound::or_without_pack`]).
/// The constants are vanilla sounds the SDK itself uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    /// The resource name, e.g. `"minecraft:block.note_block.hat"`.
    pub name: Cow<'static, str>,
    /// 1.0 is full volume; above it only widens how far it carries.
    pub volume: f32,
    /// 0.5 to 2.0; 1.0 is as recorded.
    pub pitch: f32,
    /// What a client without the room's pack plays instead, at the same
    /// volume and pitch; `None` plays [`Sound::name`] for everybody.
    pub without_pack: Option<Cow<'static, str>>,
}

impl Sound {
    /// The note block hat: a short tick, as a countdown uses.
    pub const TICK: Sound = Sound::vanilla("minecraft:block.note_block.hat");
    /// The note block pling: a bright "go".
    pub const PLING: Sound = Sound::vanilla("minecraft:block.note_block.pling");
    /// A player levelling up: a win.
    pub const LEVEL_UP: Sound = Sound::vanilla("minecraft:entity.player.levelup");

    const fn vanilla(name: &'static str) -> Self {
        Self { name: Cow::Borrowed(name), volume: 1.0, pitch: 1.0, without_pack: None }
    }

    /// Any sound by its resource name, e.g. `"minecraft:entity.arrow.hit"`.
    pub fn named(name: impl Into<Cow<'static, str>>) -> Self {
        Self { name: name.into(), volume: 1.0, pitch: 1.0, without_pack: None }
    }

    /// At another volume.
    pub fn volume(mut self, volume: f32) -> Self {
        self.volume = volume;
        self
    }

    /// At another pitch.
    pub fn pitch(mut self, pitch: f32) -> Self {
        self.pitch = pitch;
        self
    }

    /// For a sound from the game's pack: the sound named `name` (vanilla,
    /// e.g. `"minecraft:entity.villager.no"`) plays instead for a client
    /// that did not load the pack, which would play nothing.
    pub fn or_without_pack(mut self, name: impl Into<Cow<'static, str>>) -> Self {
        self.without_pack = Some(name.into());
        self
    }
}
