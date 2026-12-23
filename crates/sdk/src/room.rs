//! [`Room`]: the handle a phase gets for every call — the room actions of
//! plan §5.6 that exist so far.
//!
//! A `Room` is two borrows put together for one call: the [`Host`], for
//! anything that needs the world or the players' clients, and the game's
//! own [`State`] — tick count, timers, randomness, the player list in join
//! order, who is spectating, which menus are open, which regions are
//! watched, which events were cancelled, everybody's full-screen effects
//! and fades — which never leaves the SDK.

use std::any::{Any, TypeId, type_name};

use kermis_lang::{Lang, PerLang, Strings, Text};

use crate::PlayerId;
use crate::answer::{Answer, Mark};
use crate::check::{self, Check, CheckLevel, Validate};
use crate::combat::MAX_HEALTH;
use crate::countdown::CountdownStyle;
use crate::display::{Bossbar, Color, Particle, TeamLook};
use crate::entry::Entry;
use crate::fade::{Fade, PostEffects};
use crate::games::GameTitle;
use crate::host::{Audience, BlockPos, Host, Pos, Region, Sidebar, Sound, Title};
use crate::hud::HudLine;
use crate::intro::IntroStep;
use crate::item::{ARMOR_SLOTS, Armor, Item};
use crate::mannequin::{Camera, Mannequin};
use crate::notice::{MAX_NOTICE_WIDTH, Notice};
use crate::random::SplitMix64;
use crate::region::{MAX_WATCHES, Watches};
use crate::rules::Block;
use crate::scenery::{Plan, Scenery, SceneryChoice, SceneryTheme};
use crate::screen::Screen;
use crate::settings::Settings;
use crate::staging::menu::HowToPlay;
use crate::staging::{Live, menu};
use crate::tab::Standing;
use crate::talk::Menu;
use crate::team::TeamDef;
use crate::team::{MAX_TEAMS, Teams};
use crate::team_layout::{Layout, TeamMode};
use crate::time::{MAX_TIMERS, Ticks, TimerId, Timers};

/// The game's side of the room, kept across ticks by [`crate::Game`].
pub(crate) struct State {
    /// Ticks run before this one: 0 during the first.
    pub tick: u64,
    /// Everybody in the room, in the order they joined, spectators too.
    pub players: Vec<PlayerId>,
    /// Whose room it is.
    pub ownership: Ownership,
    /// Those of `players` the game made spectators. Kept here, not on the
    /// host: the host only applies the mode it is told.
    pub spectators: Vec<PlayerId>,
    /// The menu each player has open, by its id, as the current phase
    /// showed it: at most one each, as the client shows one dialog. Closed
    /// (and emptied) when the phase changes.
    pub menus: Vec<(PlayerId, String)>,
    /// The screen each player has open, by its id, as the current phase
    /// showed it. A player has a menu or a screen open, never both: the
    /// client shows one dialog. Closed (and emptied) when the phase changes.
    pub screens: Vec<(PlayerId, String)>,
    /// The players whose view the current phase moved
    /// ([`Room::camera`]), each once. Given back (and emptied) when the
    /// phase changes. The host gives a view back itself when what it looks
    /// through goes, so a player listed here may have theirs already.
    pub cameras: Vec<PlayerId>,
    /// The teams the game made and who is on which. Reset when a new game
    /// starts, through the lobby or a rematch, as spectators are.
    pub teams: Teams,
    /// Every player's full-screen effects: the game's own list and a fade
    /// each. Kept across phases; the fades end when a new game starts.
    pub effects: PostEffects,
    /// What the phase is being called for, which says what
    /// [`Room::cancel`] may do.
    pub handling: Handling,
    /// Indices of this tick's events the game cancelled.
    pub cancelled: Vec<usize>,
    pub timers: Timers,
    /// The current phase's region watches.
    pub watches: Watches,
    /// Phases entered so far: a crossing found for one phase is not handed
    /// to the next, which a phase change between two crossings of one tick
    /// would otherwise do.
    pub entered: u64,
    /// The current phase's `Timer` type, which `after` and `every` accept.
    pub timer_type: TypeId,
    pub random: SplitMix64,
    /// The lobby's `min_players`: how many a game is started with.
    pub min_players: u32,
    /// The SDK's strings and the game's, which every text is rendered
    /// with.
    pub strings: Strings,
    /// The game's settings, if it declared any (or teams, which brings the
    /// SDK's), or none of them for a game with an id, which has a room menu
    /// all the same.
    pub settings: Option<Live>,
    /// Who is on which of the SDK's teams, across games; `None` for a game
    /// that declared no team support (`team_layout.rs`).
    pub layout: Option<Layout>,
    /// Every player's open room menu (`settings_menu.rs`). Outside the
    /// phase machine: a phase change leaves them open.
    pub room_menus: menu::Menus,
    /// The games the room's group can go to, this one among them; none
    /// where there is no other (`games.rs`).
    pub games: Vec<GameTitle>,
    /// Who enters the room, if its host sets it ([`crate::Game::set_entry`]).
    pub entry: Option<Entry>,
    /// Every player's values on the `/widgets` showcase (`widgets.rs`),
    /// kept while they stay, closed or not.
    pub widgets: crate::widgets::Showcases,
    /// The game's own pre-start checks ([`crate::GameSetup::validate`]),
    /// if it has any.
    pub validate: Option<Validate>,
    /// The game's rules in words ([`crate::GameSetup::how_to_play`]).
    pub how_to_play: Option<HowToPlay>,
    /// The landscape of every game, if the game declared one
    /// ([`crate::GameSetup::scenery`]).
    pub scenery: Option<Plan>,
    /// The tick the last game started at.
    pub game_started: Option<u64>,
    /// Who sent `/start` on a Warning, and the tick their window to confirm
    /// it with a second one ends ([`crate::lobby::START_CONFIRM`]). Here, not
    /// in a lobby phase: a countdown cancelled by that `/start` goes back to
    /// a new lobby, which the second one reaches.
    pub start_confirms: Vec<(PlayerId, u64)>,
    /// The round on and the Tab list's header as last told (`tab.rs`).
    pub tab: crate::tab::Tab,
}

/// How a room has an owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ownership {
    /// It is the first of [`State::players`], so it passes on by join time
    /// just by removal.
    Longest,
    /// The host says who ([`crate::Game::set_owner`]), in the room or not.
    Named(Option<PlayerId>),
}

/// What a phase is being called for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Handling {
    /// A timer, `enter`, or a game's own call outside any event.
    Nothing,
    /// An event that cannot be cancelled.
    Event,
    /// A host event that can, by its index in the tick's events.
    Cancellable(usize),
    /// An Attack or a Damage: cancellable, with an amount the phase may
    /// set ([`Room::set_damage`]). `index` is the host event's, for a hit
    /// the host reported; a Damage that follows an Attack has none.
    Hit { index: Option<usize>, cancelled: bool, amount: f32 },
}

impl State {
    /// In the room and not spectating.
    pub fn is_playing(&self, player: PlayerId) -> bool {
        self.players.contains(&player) && !self.spectators.contains(&player)
    }

    /// Whether a new game may start by itself with everybody here,
    /// spectators included (in a new game they all play): the pre-start
    /// check is a Success (`check.rs`).
    pub fn ready_for_a_game(&self) -> bool {
        check::level(&check::evaluate(self)) == CheckLevel::Success
    }

    pub fn new(seed: u64, min_players: u32, strings: Strings) -> Self {
        Self {
            tick: 0,
            players: Vec::new(),
            ownership: Ownership::Longest,
            spectators: Vec::new(),
            menus: Vec::new(),
            screens: Vec::new(),
            cameras: Vec::new(),
            teams: Teams::default(),
            effects: PostEffects::default(),
            handling: Handling::Nothing,
            cancelled: Vec::new(),
            timers: Timers::default(),
            watches: Watches::default(),
            entered: 0,
            timer_type: TypeId::of::<()>(),
            random: SplitMix64::new(seed),
            min_players,
            strings,
            settings: None,
            layout: None,
            room_menus: menu::Menus::default(),
            games: Vec::new(),
            entry: None,
            widgets: Default::default(),
            validate: None,
            how_to_play: None,
            scenery: None,
            game_started: None,
            start_confirms: Vec::new(),
            tab: Default::default(),
        }
    }

    /// The room's owner, if they are in it: see [`Room::owner`].
    pub fn owner(&self) -> Option<PlayerId> {
        match self.ownership {
            Ownership::Longest => self.players.first().copied(),
            Ownership::Named(owner) => owner.filter(|owner| self.players.contains(owner)),
        }
    }

    /// Whether a player hosts the session: the room's owner. A standalone
    /// room is a private session of its owner's.
    pub fn hosts(&self, player: PlayerId) -> bool {
        self.owner() == Some(player)
    }

    /// Whether the room is this player's own, and not theirs for being here
    /// longest.
    pub fn is_named_owner(&self, player: PlayerId) -> bool {
        matches!(self.ownership, Ownership::Named(_)) && self.hosts(player)
    }
}

/// The room, as a phase sees it.
///
/// Actions never fail from the game's point of view: the host clamps what
/// it must (text length, messages per tick; plan §5.8) and logs it.
pub struct Room<'a> {
    host: &'a mut dyn Host,
    state: &'a mut State,
}

// --- Players ------------------------------------------------------------------

impl<'a> Room<'a> {
    pub(crate) fn new(host: &'a mut dyn Host, state: &'a mut State) -> Self {
        Self { host, state }
    }

    /// Everybody in the room who is playing — not spectating — in the
    /// order they joined.
    pub fn players(&self) -> Vec<PlayerId> {
        self.state.players.iter().filter(|p| !self.state.spectators.contains(p)).copied().collect()
    }

    /// Everybody the game made a spectator, in the order they joined. Back
    /// to the lobby, or in a rematch ([`crate::Ending::rematch`]), everybody
    /// is a player again.
    pub fn spectators(&self) -> Vec<PlayerId> {
        self.state.players.iter().filter(|p| self.state.spectators.contains(p)).copied().collect()
    }

    /// Make a player a spectator: flying, invisible to players, touching
    /// nothing, whatever the rules' game mode. An id that names nobody, or
    /// a spectator already, is ignored.
    pub fn make_spectator(&mut self, player: PlayerId) {
        if self.state.is_playing(player) {
            self.state.spectators.push(player);
            self.host.set_spectator(player, true);
        }
    }

    /// Make a spectator a player again, in the rules' game mode. Anybody
    /// else is ignored.
    pub fn make_player(&mut self, player: PlayerId) {
        if let Some(at) = self.state.spectators.iter().position(|&p| p == player) {
            self.state.spectators.remove(at);
            self.host.set_spectator(player, false);
        }
    }

    /// The room's owner, spectating or not. A room that is a player's home
    /// has that player for its owner, and `None` while they are out of it.
    /// Any other has whoever has been here longest: when they leave it
    /// passes to the next by join time, and it is `None` in an empty room.
    pub fn owner(&self) -> Option<PlayerId> {
        self.state.owner()
    }

    /// A player's name, or `""` for an id that names nobody (anymore).
    pub fn name(&self, player: PlayerId) -> String {
        self.host.name(player)
    }

    /// The language a player reads: that of their client if the network has
    /// it, English for anything else, and for an id that names nobody. It
    /// changes when the player switches their client's language; what the
    /// game sends next is in the new one, and the host shows them the
    /// sidebar, the boss bars and an open menu or screen in it at once.
    pub fn lang(&self, player: PlayerId) -> Lang {
        self.host.lang(player)
    }

    /// A text in a language, with its values put in: for a game that lays
    /// out what it shows by the width of its words (a [`crate::HudLine`] on
    /// a panel, a [`crate::Screen`]) and so builds it once per language
    /// ([`PerLang`]). A key missing in that language falls back to English,
    /// and the room's log hears of it once.
    pub fn text(&self, lang: Lang, text: &Text) -> String {
        self.state.strings.text(lang, text)
    }

    /// The languages read by somebody here, spectators too, each once, in
    /// [`Lang::all`]'s order: English alone in an empty room.
    pub fn langs(&self) -> Vec<Lang> {
        let here: Vec<Lang> = self.state.players.iter().map(|&player| self.host.lang(player)).collect();
        let langs: Vec<Lang> = Lang::all().filter(|lang| here.contains(lang)).collect();
        if langs.is_empty() { vec![Lang::En] } else { langs }
    }

    /// Send something rendered for everybody: once to everybody when they
    /// all read one language, else once per language present, each to its
    /// readers ([`Audience::Lang`]).
    fn for_everybody<T>(&mut self, render: impl Fn(&Self, Lang) -> T, send: impl Fn(&mut dyn Host, Audience, &T)) {
        let langs = self.langs();
        if let [lang] = langs.as_slice() {
            let rendered = render(self, *lang);
            return send(self.host, Audience::All, &rendered);
        }
        for lang in langs {
            let rendered = render(self, lang);
            send(self.host, Audience::Lang(lang), &rendered);
        }
    }

    /// Where a player is, or `None` for an id that names nobody.
    pub fn position(&self, player: PlayerId) -> Option<Pos> {
        self.host.position(player)
    }

    /// Move a player, keeping the way they look.
    pub fn teleport(&mut self, player: PlayerId, to: Pos) {
        self.host.teleport(player, to, None);
    }

    /// Move a player and turn them to look one way, in vanilla's angles,
    /// as a [`crate::Mannequin`] faces: a yaw of 0 looks south (+z), 90
    /// west; a pitch of 0 looks level, 90 straight down. [`crate::look_at`]
    /// makes the two from a pair of points. The client takes a pitch past
    /// straight up or down as straight up or down (26.3
    /// `Entity.setXRot`). A yaw or pitch that is not a number drops the
    /// teleport, as a position outside the world does.
    pub fn teleport_facing(&mut self, player: PlayerId, to: Pos, yaw: f32, pitch: f32) {
        self.host.teleport(player, to, Some((yaw, pitch)));
    }

    /// Move everybody, spectators too, to one spot.
    pub fn teleport_all(&mut self, to: Pos) {
        for player in self.state.players.clone() {
            self.host.teleport(player, to, None);
        }
    }

    /// Set a player's health, from 0 to [`MAX_HEALTH`]; more is cut to
    /// it. Zero kills them, with no killer: [`crate::Event::Death`] comes
    /// in the next tick (never from inside this call), and the host heals
    /// them at once and tells everybody in chat. A value that is not a number is ignored and a negative
    /// one taken as zero, each with a warning. Spectators and ids that name
    /// nobody are ignored.
    pub fn set_health(&mut self, player: PlayerId, health: f32) {
        if !self.state.is_playing(player) {
            return;
        }
        let health = if health.is_nan() {
            self.host.warn("set_health: the health is not a number; ignored");
            return;
        } else if health < 0.0 {
            self.host.warn(&format!("set_health: {health} is below zero; taken as zero"));
            0.0
        } else if health.is_infinite() {
            self.host.warn(&format!("set_health: {health} is not finite; taken as {MAX_HEALTH}"));
            MAX_HEALTH
        } else {
            health.min(MAX_HEALTH)
        };
        self.host.set_health(player, health);
    }

    /// Fill a player's health and food, and leave nothing of the last hit
    /// (its cooldown, the fall in progress). Spectators and ids that name
    /// nobody are ignored.
    pub fn heal(&mut self, player: PlayerId) {
        if self.state.is_playing(player) {
            self.host.heal(player);
        }
    }

    /// Whether a new game would start now with everybody here: see
    /// [`crate::Ending::rematch`].
    pub(crate) fn ready_for_a_game(&self) -> bool {
        self.state.ready_for_a_game()
    }

    /// The pre-start check on the room as it stands (`check.rs`), the worst
    /// first; an open Room page whose check this changes is drawn again.
    /// For the lobby's phases, which check on every join and leave and once
    /// a second.
    pub(crate) fn pre_start(&mut self) -> Vec<Check> {
        let checks = check::evaluate(self.state);
        menu::checked(self.state, self.host, &checks);
        checks
    }

    /// Whether `player` confirms a `/start` they sent on a Warning: their
    /// window is open. Taken: a third `/start` asks again. Windows that
    /// ran out go.
    pub(crate) fn take_start_confirm(&mut self, player: PlayerId) -> bool {
        let now = self.state.tick;
        self.state.start_confirms.retain(|&(_, until)| until >= now);
        let before = self.state.start_confirms.len();
        self.state.start_confirms.retain(|&(known, _)| known != player);
        before != self.state.start_confirms.len()
    }

    /// Open `player`'s window to confirm a `/start` with a second one, for
    /// `length` from now.
    pub(crate) fn open_start_confirm(&mut self, player: PlayerId, length: Ticks) {
        let until = self.state.tick + u64::from(length.0);
        self.state.start_confirms.retain(|&(known, _)| known != player);
        self.state.start_confirms.push((player, until));
    }

    /// Heal everybody in the room, spectators too: what the lobby and the
    /// Ending leave a game with.
    pub(crate) fn heal_everybody(&mut self) {
        for player in self.state.players.clone() {
            self.host.heal(player);
        }
    }

    /// Something the SDK's own phases noticed the game ask for that cannot
    /// be done, for the host's log.
    pub(crate) fn warn(&mut self, text: &str) {
        self.host.warn(text);
    }
}

// --- Settings -----------------------------------------------------------------

impl Room<'_> {
    /// The game's settings as they stand: what the room opened with, and
    /// every change whose moment came (`staging.rs`). A copy, read when
    /// the game needs them, typically as a round or a game is set up. The
    /// defaults, with a warning, for a type the game did not declare with
    /// [`crate::GameSetup::settings`].
    pub fn settings<S: Settings>(&mut self) -> S {
        let held = self.state.settings.as_ref().and_then(|live| live.values().downcast_ref::<S>());
        match held {
            Some(values) => values.clone(),
            None => {
                self.host.warn(&format!("settings: {} was never declared; its defaults", type_name::<S>()));
                S::default()
            }
        }
    }

    /// A round starts: the changes waiting for the next round
    /// ([`crate::Applies::NextRound`]) apply now, before the game reads
    /// [`Room::settings`] for it. Call it at the round's boundary, before
    /// reading the settings. A game that never calls it gets those changes
    /// at the next game.
    pub fn round_start(&mut self) {
        if let Some(live) = &mut self.state.settings
            && live.apply(false)
        {
            menu::redraw(self.state, self.host);
        }
    }
}

// --- World --------------------------------------------------------------------

impl Room<'_> {
    /// The block at a position: [`Block::AIR`] outside the world.
    pub fn block(&self, pos: BlockPos) -> Block {
        self.host.block(pos)
    }

    /// Set one block to a block's default state.
    pub fn set_block(&mut self, pos: BlockPos, block: Block) {
        self.host.fill(pos, pos, block);
    }

    /// Set every block in the box between two corners, both inclusive, to a
    /// block's default state. The host clamps the box to the world and
    /// writes at most 4096 blocks a tick (plan §5.8), dropping the rest with
    /// a warning; a name it does not know is dropped with a warning.
    pub fn fill(&mut self, from: BlockPos, to: BlockPos, block: Block) {
        self.host.fill(from, to, block);
    }

    /// Place one of the game's arenas ([`crate::GameSetup::arena`]) again,
    /// every block of it, air included: what was broken comes back. The
    /// room's spawn block is the arena's paste position. An unknown name is
    /// dropped with a warning.
    pub fn load_arena(&mut self, name: &str) {
        self.host.load_arena(name);
    }

    /// Watch a region as `id`: a player who comes into it is reported as
    /// [`crate::Event::EnterRegion`], once, and as
    /// [`crate::Event::LeaveRegion`] when they go. Checked once a tick,
    /// after the tick's other events, against where each player stands (their
    /// feet); spectators are in no region. A player already inside when the
    /// watch is set enters at the next check.
    ///
    /// Like a timer, a watch belongs to the current phase and is dropped
    /// with it, without anybody leaving: set it in the phase's `enter`.
    /// Watching an id again moves the watch to the new region. A phase may
    /// watch [`MAX_WATCHES`] regions; past that the call warns and watches
    /// nothing.
    pub fn watch_region(&mut self, id: impl Into<String>, region: Region) {
        let id = id.into();
        if !self.state.watches.watch(id, region) {
            self.host.warn(&format!("over {MAX_WATCHES} watched regions in one phase; not watched"));
        }
    }

    /// Stop watching a region. Nobody inside is told they left; an id this
    /// phase does not watch is ignored.
    pub fn unwatch_region(&mut self, id: &str) {
        self.state.watches.unwatch(id);
    }
}

// --- Inventory ----------------------------------------------------------------

impl Room<'_> {
    /// Add items to a player's inventory, as picking them up would: onto
    /// stacks of the same item first (the held one, the off hand, then the
    /// inventory in slot order), then into empty slots in slot order. What
    /// does not fit is lost, with a warning; nothing is ever dropped on the
    /// ground.
    pub fn give(&mut self, player: PlayerId, item: Item) {
        self.host.give(player, &item);
    }

    /// Put a stack in one slot, or (`None`) empty it. Slots are vanilla's:
    /// 0 to 8 the hotbar from the left, 9 to 35 the rows above it from the
    /// top left, 36 to 39 the armor from feet to head, 40
    /// ([`crate::OFFHAND_SLOT`]) the off hand. A count above what one slot
    /// holds is cut to it; a slot past 40 or an unknown item is dropped with
    /// a warning.
    pub fn set_slot(&mut self, player: PlayerId, slot: u8, item: impl Into<Option<Item>>) {
        self.host.set_slot(player, slot, item.into().as_ref());
    }

    /// Empty every slot of a player's inventory, armor and off hand
    /// included.
    pub fn clear_inventory(&mut self, player: PlayerId) {
        for slot in 0..=crate::OFFHAND_SLOT {
            self.host.set_slot(player, slot, None);
        }
    }

    /// Dress a player: each piece goes in its armor slot, and a piece left
    /// `None` takes off what was there. Shown to everybody, and it protects
    /// as vanilla armor does (by its armor and toughness, no enchantments)
    /// while [`crate::Rules::damage`] is on. Armor put in the same slots
    /// with [`Room::set_slot`] protects the same.
    pub fn set_armor(&mut self, player: PlayerId, armor: Armor) {
        let Armor { head, chest, legs, feet } = armor;
        for (slot, piece) in ARMOR_SLOTS.into_iter().zip([feet, legs, chest, head]) {
            self.host.set_slot(player, slot, piece.as_ref());
        }
    }
}

// --- Events -------------------------------------------------------------------

impl Room<'_> {
    /// Cancel the event being handled: the host rolls it back on the
    /// player's client in this same tick (a broken block reappears, a placed
    /// one goes and the item comes back; a chat line is not relayed; a hit
    /// lands nowhere; a damage is not taken). Only
    /// [`crate::Event::BlockBreak`], [`crate::Event::BlockPlace`],
    /// [`crate::Event::UseItem`], [`crate::Event::Chat`],
    /// [`crate::Event::Attack`] and [`crate::Event::Damage`] can be
    /// cancelled; anything else, or a call from a timer, is refused with a
    /// warning.
    pub fn cancel(&mut self) {
        let index = match &mut self.state.handling {
            Handling::Cancellable(index) => Some(*index),
            Handling::Hit { index, cancelled, .. } => {
                *cancelled = true;
                *index
            }
            Handling::Event => return self.host.warn("cancel: this event cannot be cancelled"),
            Handling::Nothing => return self.host.warn("cancel: no event is being handled"),
        };
        if let Some(index) = index
            && !self.state.cancelled.contains(&index)
        {
            self.state.cancelled.push(index);
        }
    }

    /// Change what the hit being handled deals: while handling
    /// [`crate::Event::Attack`], the damage before armor; while handling
    /// [`crate::Event::Damage`], the health the player loses. A value that
    /// is not a number, or is negative, is taken as zero, and an infinite
    /// one as the most an `f32` holds, each with a warning. Outside those
    /// two events it is refused with a warning.
    pub fn set_damage(&mut self, damage: f32) {
        let damage = if damage.is_nan() || damage < 0.0 {
            self.host.warn(&format!("set_damage: {damage} is not a damage; taken as zero"));
            0.0
        } else if damage.is_infinite() {
            self.host.warn("set_damage: an infinite damage; taken as f32::MAX");
            f32::MAX
        } else {
            damage
        };
        match &mut self.state.handling {
            Handling::Hit { amount, .. } => *amount = damage,
            _ => self.host.warn("set_damage: no Attack or Damage is being handled"),
        }
    }
}

// --- Display ------------------------------------------------------------------

/// Which place on the screen a message takes is the scheme of
/// `docs/spec-message-places.md`: chat is for people, for what is pressed or read
/// again; what happens in the game goes to the action bar.
impl Room<'_> {
    /// Something happened in the game, such as a fall: everybody reads it
    /// above their hotbar for a moment, and whoever it is about a line of
    /// their own, said to them (`theirs`).
    pub fn event<T: Into<Text>>(&mut self, line: impl Into<Text>, theirs: impl IntoIterator<Item = (PlayerId, T)>) {
        self.actionbar_all(line);
        for (player, line) in theirs {
            self.actionbar(player, line);
        }
    }

    /// A line for whoever runs the server, in the host's log; no player
    /// sees it.
    pub fn log(&mut self, text: &str) {
        self.host.log(text);
    }

    /// A system message to one player, in their language: a [`Text`]
    /// ([`crate::tr!`]), or plain words that read the same in every one.
    pub fn message(&mut self, player: PlayerId, text: impl Into<Text>) {
        let text = self.text(self.lang(player), &text.into());
        self.host.message(Audience::Player(player), &text);
    }

    /// A system message to everybody, each in their language: rendered once
    /// per language present, so one message against the host's limit for
    /// each.
    pub fn broadcast(&mut self, text: impl Into<Text>) {
        let text = text.into();
        self.for_everybody(|room, lang| room.text(lang, &text), |host, to, text| host.message(to, text));
    }

    /// The SDK's own answer to a player, behind its mark: every line of it in
    /// their language.
    pub(crate) fn answer(&mut self, player: PlayerId, mark: Mark, lines: impl IntoIterator<Item = Text>) {
        let lang = self.lang(player);
        let answer = Answer::new(mark, lines.into_iter().map(|line| self.state.strings.line(lang, &line)));
        self.host.answer(Audience::Player(player), &answer);
    }

    /// The SDK's own line to everybody, behind its mark, as
    /// [`Room::broadcast`] sends.
    pub(crate) fn answer_all(&mut self, mark: Mark, line: &Text) {
        self.for_everybody(
            |room, lang| Answer::new(mark, [room.state.strings.line(lang, line)]),
            |host, to, answer| host.answer(to, answer),
        );
    }

    /// News beside the game for one player, in their language
    /// ([`crate::Notice`]): a toast with the server pack, a line of text
    /// without it. It counts as one message against the host's limit. A
    /// short line too wide for a toast is shown late, with a warning.
    pub fn notice(&mut self, player: PlayerId, notice: &Notice) {
        let lang = self.lang(player);
        let notice = notice.rendered(|text| self.text(lang, text));
        notify(self.host, Audience::Player(player), &notice);
    }

    /// News beside the game for everybody, each in their language, as
    /// [`Room::broadcast`] sends: see [`Room::notice`].
    pub fn notice_all(&mut self, notice: &Notice) {
        self.for_everybody(|room, lang| notice.rendered(|text| room.text(lang, text)), notify);
    }

    /// A title for one player, in their language.
    pub fn title(&mut self, player: PlayerId, title: impl Into<Title>) {
        let lang = self.lang(player);
        let title = title.into().rendered(|text| self.text(lang, text));
        self.host.title(Audience::Player(player), &title);
    }

    /// A title for everybody, each in their language, as
    /// [`Room::broadcast`] sends.
    pub fn title_all(&mut self, title: impl Into<Title>) {
        let title = title.into();
        self.for_everybody(
            |room, lang| title.rendered(|text| room.text(lang, text)),
            |host, to, title| host.title(to, title),
        );
    }

    /// The line above one player's hotbar, in their language.
    pub fn actionbar(&mut self, player: PlayerId, text: impl Into<Text>) {
        let text = self.text(self.lang(player), &text.into());
        self.host.actionbar(Audience::Player(player), &text);
    }

    /// The line above everybody's hotbar, each in their language, as
    /// [`Room::broadcast`] sends.
    pub fn actionbar_all(&mut self, text: impl Into<Text>) {
        let text = text.into();
        self.for_everybody(|room, lang| room.text(lang, &text), |host, to, text| host.actionbar(to, text));
    }

    /// A HUD line above one player's hotbar: text with the server pack's
    /// icons, gaps and panels. A player whose client did not load the pack
    /// sees it as plain text ([`HudLine`] says how). It stands at the line's
    /// [`HudLine::height`]: where the client puts the action bar, or lower
    /// for a player with the pack ([`crate::HudHeight`]). Like any action bar
    /// line it fades after a few seconds, so a game that keeps one up sends
    /// it again, say once a second. It counts as one message against the
    /// host's limit; its text is cut to the text limit. The game builds it
    /// in the player's language ([`Room::lang`], [`Room::text`]).
    pub fn actionbar_hud(&mut self, player: PlayerId, line: &HudLine) {
        self.host.actionbar_hud(Audience::Player(player), line);
    }

    /// A HUD line above everybody's hotbar, a version per language (a line
    /// with no words converts into one): see [`Room::actionbar_hud`]. Each
    /// language present costs one message, as [`Room::broadcast`] does.
    pub fn actionbar_hud_all(&mut self, line: impl Into<PerLang<HudLine>>) {
        let line = line.into();
        self.for_everybody(|_, lang| line.get(lang).clone(), |host, to, line| host.actionbar_hud(to, line));
    }

    /// The same sidebar for everybody, a version per language: each player
    /// sees theirs, and the other at once if they switch language. A
    /// sidebar with no words converts into one.
    pub fn sidebar(&mut self, sidebar: impl Into<PerLang<Sidebar>>) {
        self.host.sidebar(Audience::All, Some(&sidebar.into()));
    }

    /// A sidebar for one player only, a version per language, as
    /// [`Room::sidebar`].
    pub fn sidebar_for(&mut self, player: PlayerId, sidebar: impl Into<PerLang<Sidebar>>) {
        self.host.sidebar(Audience::Player(player), Some(&sidebar.into()));
    }

    /// Take everybody's sidebar away.
    pub fn remove_sidebar(&mut self) {
        self.host.sidebar(Audience::All, None);
    }

    /// How the players stand, for the Tab list ([`Standing`]): the SDK
    /// sorts it, by team in a team game, and the host puts each player in
    /// their place there, their score beside their name and, for one who is
    /// out, the name in grey. Players not in it come after those who are.
    /// It stays until the next call, or until the game ends. Call it when
    /// a score changes or somebody goes out or comes back.
    pub fn standing(&mut self, standing: &Standing) {
        let rows = crate::tab::ordered(self.state, standing);
        self.host.standing(Some(&rows));
    }

    /// Nobody stands anywhere in the Tab list: the players in the order
    /// they came in, with no numbers. The SDK does this when a game ends.
    pub fn remove_standing(&mut self) {
        self.host.standing(None);
    }

    /// Which round is on, and how many the game has if it knows (`None`
    /// where it plays until somebody wins): the Tab list says "round 2 of 5"
    /// beside the game's name, or "round 2". Forgotten when the game ends.
    pub fn round(&mut self, number: u32, of: Option<u32>) {
        self.state.tab.round = Some((number, of));
    }

    /// Show a boss bar to everybody under an id of the game's own, or, when
    /// a bar is already up under it, change it to this one. At most four
    /// bars are up at once; a fifth is dropped with a warning. The title is
    /// cut to the text limit and progress to 0.0 to 1.0. A title with the
    /// server pack's pictures ([`crate::HudLine`]) is drawn for each player
    /// as their client can: with the pack, or as plain text.
    ///
    /// A bar is display, like the sidebar: it stays up through phase
    /// changes, so take it down with [`Room::remove_bossbar`] when it no
    /// longer holds. Going back to the lobby ([`Next::restart`], which
    /// [`crate::Ending`] ends with) or a rematch
    /// ([`crate::Ending::rematch`]) takes down all of them. A player who
    /// joins later is shown the bars as they are.
    ///
    /// A bar comes in a version per language, its title in each (a bar with
    /// no words converts into one); its progress, colour and style are the
    /// English version's. Each player sees their language's title, and the
    /// other at once if they switch language.
    ///
    /// [`Next::restart`]: crate::Next::restart
    pub fn bossbar(&mut self, id: impl AsRef<str>, bar: impl Into<PerLang<Bossbar>>) {
        self.host.bossbar(id.as_ref(), Some(&bar.into()));
    }

    /// Take a boss bar down. An id with no bar is ignored.
    pub fn remove_bossbar(&mut self, id: impl AsRef<str>) {
        self.host.bossbar(id.as_ref(), None);
    }

    /// Show `count` particles around a point to everybody near enough to
    /// see them (the client's own distance). The host allows 500 a tick for the whole room: a call that
    /// would go over is cut to what is left, with a warning, and a point
    /// outside the world is dropped.
    pub fn particles(&mut self, pos: Pos, particle: Particle, count: u32) {
        self.host.particles(pos, particle, count);
    }

    /// A sound for one player, where they stand.
    pub fn sound(&mut self, player: PlayerId, sound: &Sound) {
        self.host.sound(Audience::Player(player), sound);
    }

    /// A sound for everybody, each where they stand.
    pub fn sound_all(&mut self, sound: &Sound) {
        self.host.sound(Audience::All, sound);
    }
}

// --- Teams --------------------------------------------------------------------

impl Room<'_> {
    /// Make a team under an id of the game's own, with a name (a
    /// [`crate::tr!`] reads in each viewer's language) and a colour: its
    /// members' names show in that colour in the tab list and over their
    /// heads, and [`crate::Ending::team`] and [`crate::Intro::teams`] name
    /// it. Making a team again under the same id renames and recolours it,
    /// members kept. A game has at most [`MAX_TEAMS`] teams; one more is
    /// refused with a warning.
    ///
    /// Teams belong to the game, not to a phase: they last until the next
    /// game starts, through the lobby or a rematch, which dissolves them
    /// all.
    ///
    /// A game that declared team support ([`crate::GameSetup::teams`])
    /// finds the SDK's teams made before its `on_start`, and needs this
    /// only for a team of its own. It may still make one, and move players
    /// with [`Room::team_join`]: those are this game's teams, as ever, and
    /// the SDK's layout of who plays where next game does not follow them,
    /// so a game that turns the caught into hunters, say, does not decide
    /// the host's teams for the next game.
    pub fn team_create(&mut self, id: impl Into<String>, name: impl Into<Text>, color: Color) {
        let def = TeamDef { id: id.into(), name: name.into(), color };
        match self.state.teams.define(def.clone()) {
            None => self.host.warn(&format!("over {MAX_TEAMS} teams; the team {:?} is not made", def.id)),
            Some(true) => {
                let look = self.render_team(&def);
                for member in self.state.teams.members_of(&def.id) {
                    self.host.set_team(member, Some(&look));
                }
            }
            Some(false) => {}
        }
    }

    /// Put a player on a team, taking them off the one they were on. A team
    /// that was never made, or an id that names nobody, is refused (the
    /// first with a warning). Spectators may be on teams.
    pub fn team_join(&mut self, player: PlayerId, id: &str) {
        if !self.state.players.contains(&player) {
            return;
        }
        let Some(def) = self.state.teams.look(id).cloned() else {
            self.host.warn(&format!("team_join: no team {id:?} was made"));
            return;
        };
        if self.state.teams.of(player) != Some(id) {
            self.state.teams.assign(player, id);
            self.host.set_team(player, Some(&self.render_team(&def)));
        }
    }

    /// Take a player off their team, if they are on one.
    pub fn team_leave(&mut self, player: PlayerId) {
        if self.state.teams.remove(player) {
            self.host.set_team(player, None);
        }
    }

    /// Put a text after a player's name, in the tab list and over their head,
    /// in each viewer's language ([`crate::tr!`]), or (`None`) take it away:
    /// a ready mark, lives, ping. It is the player's own and does not depend
    /// on their team. The host cuts it to its limit; an id that names
    /// nobody is ignored.
    pub fn set_suffix(&mut self, player: PlayerId, suffix: Option<Text>) {
        if !self.state.players.contains(&player) {
            return;
        }
        let rendered = suffix.map(|text| PerLang::new(|lang| self.text(lang, &text)));
        self.host.set_suffix(player, rendered.as_ref());
    }

    /// What the game plays: [`TeamMode::Teams`] with the count of the SDK's
    /// teams (`team1`…), or [`TeamMode::Ffa`] — always, for a game that
    /// declared no team support ([`crate::GameSetup::teams`]). It changes
    /// only when a game starts, as the `teams` setting applies.
    pub fn team_mode(&self) -> TeamMode {
        crate::team_layout::modes(self.state).map_or(TeamMode::Ffa, |(mode, _)| mode)
    }

    /// The ids of the teams made, in the order they were made: the SDK's
    /// (`team1`…`teamN`) for a game playing teams under
    /// [`crate::GameSetup::teams`], then any of its own.
    pub fn teams(&self) -> Vec<String> {
        self.state.teams.ids()
    }

    /// The id of the team a player is on, if any.
    pub fn team_of(&self, player: PlayerId) -> Option<String> {
        self.state.teams.of(player).map(str::to_string)
    }

    /// Everybody on a team, in the order they joined it; nobody for a team
    /// that was never made. A player who leaves the room leaves the team.
    pub fn team_players(&self, id: &str) -> Vec<PlayerId> {
        self.state.teams.members_of(id)
    }

    /// A team's name as it was made ([`Room::team_create`]), still a
    /// [`Text`]: render it for each reader with [`Room::text`]. `None` for a
    /// team that was never made. For a game that draws a team itself, in a
    /// sidebar or a boss bar, with [`Room::team_color`].
    pub fn team_name(&self, id: &str) -> Option<Text> {
        self.state.teams.look(id).map(|look| look.name.clone())
    }

    /// A team's colour as it was made ([`Room::team_create`]); `None` for a
    /// team that was never made.
    pub fn team_color(&self, id: &str) -> Option<Color> {
        self.state.teams.look(id).map(|look| look.color)
    }

    /// A team's name and colour, for the SDK's own phases: the name is
    /// still a [`Text`], for each reader's language.
    pub(crate) fn team_look(&self, id: &str) -> Option<TeamDef> {
        self.state.teams.look(id).cloned()
    }

    /// A team as the host is told of it: its name in every language. The
    /// only place a team's name is rendered for the host.
    fn render_team(&self, def: &TeamDef) -> TeamLook {
        TeamLook { id: def.id.clone(), name: PerLang::new(|lang| self.text(lang, &def.name)), color: def.color }
    }
}

// --- Menus --------------------------------------------------------------------

impl Room<'_> {
    /// Ask one player a question with fixed answers, as a client dialog.
    /// The answer comes as [`crate::Event::MenuChoice`], to this phase
    /// only: a phase change closes every open menu. A player has one menu
    /// open at a time; a new one replaces it unanswered. An id that names
    /// nobody is ignored.
    ///
    /// Like a timer, a menu belongs to the phase that is current: one shown
    /// while building the next phase (in `on_start`, say) is closed as that
    /// phase is entered. Show it in the phase's `enter` instead.
    ///
    /// Its words are rendered in every language: the player reads theirs,
    /// and the other if they switch language while it is open.
    pub fn menu(&mut self, player: PlayerId, menu: Menu) {
        if !self.state.players.contains(&player) {
            return;
        }
        self.state.menus.retain(|(p, _)| *p != player);
        self.state.screens.retain(|(p, _)| *p != player);
        self.state.menus.push((player, menu.id.clone()));
        let rendered = PerLang::new(|lang| menu.rendered(|text| self.text(lang, text)));
        self.host.menu(player, &rendered);
    }

    /// Take down the menu a player has open, unanswered. Nothing happens
    /// if they have none.
    pub fn close_menu(&mut self, player: PlayerId) {
        if let Some(at) = self.state.menus.iter().position(|(p, _)| *p == player) {
            self.state.menus.remove(at);
            self.host.close_menu(player);
        }
    }

    /// Show one player a screen ([`crate::Screen`]), in place of any screen
    /// or menu they had open, which is then closed unanswered. Clicks come
    /// as [`crate::Event::ScreenClick`], to this phase only; the screen stays
    /// up after a click, until the game shows it again (changed, as its
    /// answer), closes it, or the player does. A phase change closes it. An
    /// id that names nobody is ignored.
    ///
    /// Like a menu, a screen belongs to the phase that is current.
    ///
    /// A screen is laid out by the width of its words, so it comes in a
    /// version per language, each laid out for its own words, all under the
    /// English version's id (one under another id is shown under the
    /// English id, with a warning). The player sees theirs, and another if
    /// they switch language while it is open. A screen with no words
    /// converts into one.
    pub fn screen(&mut self, player: PlayerId, screen: impl Into<PerLang<Screen>>) {
        if !self.state.players.contains(&player) {
            return;
        }
        let mut screen = screen.into();
        let id = screen.get(Lang::En).id.clone();
        for lang in Lang::all() {
            let version = screen.get_mut(lang);
            if version.id != id {
                let text = format!("screen {:?} in {} is not under {id:?}; shown under it", version.id, lang.code());
                self.host.warn(&text);
                version.id = id.clone();
            }
        }
        self.state.menus.retain(|(p, _)| *p != player);
        self.state.screens.retain(|(p, _)| *p != player);
        self.state.screens.push((player, id));
        self.host.screen(player, &screen);
    }

    /// Take down the screen a player has open. Nothing happens if they have
    /// none.
    pub fn close_screen(&mut self, player: PlayerId) {
        if let Some(at) = self.state.screens.iter().position(|(p, _)| *p == player) {
            self.state.screens.remove(at);
            self.host.close_screen(player);
        }
    }

    /// Set the full-screen effects one player sees over the world, in
    /// order, in place of any set before; an empty list turns them off.
    /// Each is an identifier naming a post effect in the client's
    /// resources: vanilla's (`minecraft:invert`, `minecraft:blur`,
    /// `minecraft:creeper`, `minecraft:spider`) or one the room's pack
    /// brings. One the client cannot load is skipped; one that is not an
    /// identifier drops the whole list with a warning. They stay until set
    /// again, across phases. An id that names nobody is ignored.
    ///
    /// This is the game's own list. A fade ([`Room::fade`]) shows in front
    /// of it, and setting the list, even to none, leaves the fade running:
    /// [`Room::stop_fade`] ends it. The client is sent the two as one list
    /// only when it changes, so setting the list it has costs nothing.
    pub fn post_effects<S: AsRef<str>>(&mut self, player: PlayerId, effects: &[S]) {
        if !self.state.players.contains(&player) {
            return;
        }
        let effects: Vec<String> = effects.iter().map(|effect| effect.as_ref().to_string()).collect();
        self.state.effects.set(self.host, player, effects, self.state.tick);
    }

    /// Run a [`Fade`] over one player's screen, from this tick, in place of
    /// any fade of theirs still running: its effect of the moment goes
    /// first in their list, in front of the game's own
    /// ([`Room::post_effects`]), so it grades the whole picture and what the
    /// game marks on it draws over it, unchanged; it takes one of the four
    /// places the client has. A fade is the game's, not a phase's: it steps
    /// on every tick through phase changes until it is over, when a new game
    /// starts (through the lobby or a rematch), at [`Room::stop_fade`], or
    /// when the player leaves. An id that names nobody is ignored.
    ///
    /// The match intro's screen ([`crate::Intro`]) is full-screen effects
    /// too: a fade that steps while it is up draws over it, and a fade
    /// still showing as it leaves is off with it. Start a fade where no
    /// intro comes within its length.
    pub fn fade(&mut self, player: PlayerId, fade: Fade) {
        if !self.state.players.contains(&player) {
            return;
        }
        self.state.effects.fade(self.host, player, fade, self.state.tick);
    }

    /// End a player's fade at once, leaving the game's own effects. Nothing
    /// happens if they have none running.
    pub fn stop_fade(&mut self, player: PlayerId) {
        self.state.effects.stop_fade(self.host, player, self.state.tick);
    }

    /// The match intro's screen, for [`crate::Script::intro`].
    pub(crate) fn intro(&mut self, step: &IntroStep) {
        self.host.intro(step);
        // The screen turns off the effects of whoever it set them for as it
        // goes: the SDK no longer knows what those clients have.
        if *step == IntroStep::End {
            self.state.effects.lost(&self.state.players);
        }
    }

    /// One number of a countdown, for [`crate::Script::countdown`].
    pub(crate) fn countdown(&mut self, number: u32, style: CountdownStyle, beat: Ticks) {
        self.host.countdown(number, style, beat);
    }
}

// --- Mannequins and the camera ------------------------------------------------

impl Room<'_> {
    /// Stand a [`Mannequin`] for everybody under an id of the game's own,
    /// or, when one already stands under it, change it to this one: it
    /// moves there (gliding, over a few ticks), turns, and takes the new
    /// skin, lines and size. At most 32 stand at once; one more is dropped
    /// with a warning, as is one outside the world. Its lines are cut to
    /// the text limit.
    ///
    /// A mannequin belongs to the game, like a boss bar: it stays through
    /// phase changes, and a player whose skin it wears may leave without
    /// taking it along, so take it away with [`Room::remove_mannequin`]
    /// when it no longer belongs. Going back to the lobby
    /// ([`Next::restart`], which [`crate::Ending`] ends with) or a rematch
    /// ([`crate::Ending::rematch`]) takes away all of them; the Ending
    /// itself still shows them. A player who joins
    /// later is shown them as they are.
    ///
    /// [`Next::restart`]: crate::Next::restart
    pub fn mannequin(&mut self, id: impl AsRef<str>, mannequin: Mannequin) {
        self.host.mannequin(id.as_ref(), Some(&mannequin));
    }

    /// Take a mannequin away. Whoever looks through it gets their own view
    /// back first. An id with no mannequin is ignored.
    pub fn remove_mannequin(&mut self, id: impl AsRef<str>) {
        self.host.mannequin(id.as_ref(), None);
    }

    /// Move a player's view ([`Camera`]): into a mannequin's eyes, or to a
    /// fixed point. Called again, the view moves on from wherever it was. A
    /// camera on a mannequin that does not stand is dropped with a warning;
    /// an id that names nobody is ignored.
    ///
    /// While the view is away the player stands still where they were, for
    /// everybody, and can do nothing: their client sends no movement, and
    /// the host ignores their attacks, swings and item uses. Their own
    /// client draws the world as a spectator's would (no hand, no
    /// experience bar) whatever their game mode, which itself does not
    /// change; titles, the action bar, boss bars, the sidebar and
    /// full-screen effects still show. The view comes back with
    /// [`Room::reset_camera`], by itself when its mannequin is taken away,
    /// and when the phase changes: like a screen, a camera belongs to the
    /// phase that is current, so one moved while building the next phase
    /// (in `on_start`, say) comes back as that phase is entered. Move it in
    /// the phase's `enter` instead.
    pub fn camera(&mut self, player: PlayerId, camera: Camera) {
        if !self.state.players.contains(&player) {
            return;
        }
        if !self.state.cameras.contains(&player) {
            self.state.cameras.push(player);
        }
        self.host.camera(player, Some(&camera));
    }

    /// Give a player their own view back. Nothing happens if it is theirs.
    pub fn reset_camera(&mut self, player: PlayerId) {
        if let Some(at) = self.state.cameras.iter().position(|p| *p == player) {
            self.state.cameras.remove(at);
            self.host.camera(player, None);
        }
    }
}

// --- Scenery ------------------------------------------------------------------

impl Room<'_> {
    /// Surround the arena with the landscape a `scenery` setting picked
    /// ([`crate::scenery`]): its theme, or one at random for
    /// [`SceneryChoice::Random`], with a new seed each call, so each game
    /// looks new; nothing for [`SceneryChoice::Off`]. The landscape keeps
    /// out of a cylinder `radius` blocks round the spawn's column, clear
    /// from [`Scenery::UNDER_VOID`] blocks under `void_below` (the void
    /// line the game's rules will set) to the sky. Returns the theme.
    ///
    /// The game goes on at once; the landscape comes when it is built, a
    /// moment later, and every chunk then goes to everybody again: call it
    /// at a game's start, not in the middle of a round.
    pub fn scenery(&mut self, choice: SceneryChoice, radius: f64, void_below: i32) -> Option<SceneryTheme> {
        let scenery = self.pick_scenery(choice, radius, void_below);
        self.set_scenery(scenery.as_ref());
        scenery.map(|scenery| scenery.theme)
    }

    fn pick_scenery(&mut self, choice: SceneryChoice, radius: f64, void_below: i32) -> Option<Scenery> {
        let theme = match choice {
            SceneryChoice::Off => None,
            SceneryChoice::Random => {
                let all = SceneryTheme::ALL;
                Some(all[self.random_below(all.len() as u64) as usize])
            }
            named => named.theme(),
        };
        theme.map(|theme| Scenery::around(theme, self.random(), radius, void_below))
    }

    /// Have the next game's landscape built ahead, if the game declared one
    /// ([`crate::GameSetup::scenery`]) and it is not shown already. Called
    /// again and again, in play, in the lobby and in the Ending: the pick
    /// stands until the setting says something else.
    pub(crate) fn prepare_scenery(&mut self) {
        let Some(mut plan) = self.state.scenery.take() else { return };
        let choice = self.next_choice(&plan);
        if plan.shown.is_some_and(|(known, _)| known == choice) {
            // The setting went elsewhere and came back.
            if plan.next.take().is_some() {
                self.host.prepare_scenery(None);
            }
        } else if plan.next.is_none_or(|(known, _)| known != choice) {
            let scenery = self.pick_scenery(choice, plan.radius, plan.void_below);
            plan.next = Some((choice, scenery));
            self.host.prepare_scenery(scenery.as_ref());
        }
        self.state.scenery = Some(plan);
    }

    /// Nobody plays now, at a game's end or in a lobby that follows none:
    /// show the next game's landscape, the one prepared or a new pick. One
    /// shown since the last game stays, for [`Room::prepare_scenery`] to
    /// look at.
    pub(crate) fn next_scenery(&mut self) {
        if self.state.scenery.as_ref().is_some_and(|plan| plan.shown.is_some()) {
            return self.prepare_scenery();
        }
        let Some(mut plan) = self.state.scenery.take() else { return };
        let (choice, scenery) = self.take_next(&mut plan);
        self.set_scenery(scenery.as_ref());
        plan.shown = Some((choice, scenery));
        self.state.scenery = Some(plan);
    }

    /// A game starts: in the landscape shown for it, or if the setting
    /// changed since in the one it picks now.
    pub(crate) fn start_scenery(&mut self) {
        let Some(mut plan) = self.state.scenery.take() else { return };
        let choice = self.next_choice(&plan);
        if plan.shown.take().is_some_and(|(known, _)| known == choice) {
            if plan.next.take().is_some() {
                self.host.prepare_scenery(None);
            }
        } else {
            let (_, scenery) = self.take_next(&mut plan);
            self.set_scenery(scenery.as_ref());
        }
        self.state.scenery = Some(plan);
    }

    /// The landscape prepared, or a new pick if the setting changed since
    /// or none was, and the choice it goes by.
    fn take_next(&mut self, plan: &mut Plan) -> (SceneryChoice, Option<Scenery>) {
        let choice = self.next_choice(plan);
        match plan.next.take() {
            Some((known, scenery)) if known == choice => (choice, scenery),
            _ => (choice, self.pick_scenery(choice, plan.radius, plan.void_below)),
        }
    }

    fn next_choice(&self, plan: &Plan) -> SceneryChoice {
        let values = self.state.settings.as_ref().map(|live| live.upcoming_values());
        (plan.choice)(values.as_ref().map(|values| values.as_any()))
    }

    /// Generate exactly this landscape, which comes when it is built, or
    /// with `None` take it away at once, saying nothing ([`crate::scenery`];
    /// [`Room::scenery`] picks and seeds).
    pub fn set_scenery(&mut self, scenery: Option<&Scenery>) {
        self.host.scenery(scenery);
    }
}

/// A rendered notice, to the host.
fn notify(host: &mut dyn Host, to: Audience, notice: &Notice) {
    if let Some(width) = notice.width().filter(|&width| width > MAX_NOTICE_WIDTH) {
        let line = notice.line.as_str();
        host.warn(&format!(
            "notice {line:?} is {width} pixels wide, over {MAX_NOTICE_WIDTH}: shown late, in two lines"
        ));
    }
    host.notice(to, notice);
}

// --- Time and randomness ------------------------------------------------------

impl Room<'_> {
    /// Ticks the room has run before this one; `0` during the first.
    pub fn tick(&self) -> u64 {
        self.state.tick
    }

    /// Whether the game has a room menu ([`crate::Game::has_room_menu`]).
    pub(crate) fn has_room_menu(&self) -> bool {
        self.state.settings.is_some()
    }

    /// Whether somebody runs the room, who lets players in and out and takes
    /// `/invite` and `/skin`: they said who can enter it.
    pub(crate) fn is_run(&self) -> bool {
        self.state.entry.is_some()
    }

    /// Fire [`crate::Event::Timer`]`(timer)` once, `delay` ticks from now.
    /// `Ticks(0)` fires later in this same tick, after what is being handled
    /// now.
    ///
    /// The timer belongs to the current phase and is dropped with it. Its
    /// value must be of the current phase's `Timer` type; anything else is
    /// refused with a warning (typically a timer set while building the next
    /// phase — set it in that phase's `enter` instead).
    pub fn after<T: 'static>(&mut self, delay: Ticks, timer: T) -> TimerId {
        if !self.timer_accepted::<T>() {
            return self.state.timers.dead_id();
        }
        let due = self.state.tick + u64::from(delay.0);
        self.state.timers.once(due, Box::new(timer))
    }

    /// Fire [`crate::Event::Timer`]`(timer)` every `period` ticks, the first
    /// time one period from now, until cancelled or the phase ends. A period
    /// of zero is taken as one tick. Same type rule as [`Room::after`].
    pub fn every<T: Clone + 'static>(&mut self, period: Ticks, timer: T) -> TimerId {
        if !self.timer_accepted::<T>() {
            return self.state.timers.dead_id();
        }
        let period = u64::from(period.0.max(1));
        let due = self.state.tick + period;
        let value = move || Box::new(timer.clone()) as Box<dyn Any>;
        self.state.timers.every(due, period, Box::new(value))
    }

    /// Stop a timer. A timer that already fired, or belonged to an earlier
    /// phase, is ignored.
    pub fn cancel_timer(&mut self, timer: TimerId) {
        self.state.timers.cancel(timer);
    }

    fn timer_accepted<T: 'static>(&mut self) -> bool {
        if TypeId::of::<T>() != self.state.timer_type {
            let text = format!("a timer of type {} is not the current phase's timer type; not set", type_name::<T>());
            self.host.warn(&text);
            return false;
        }
        if self.state.timers.len() >= MAX_TIMERS {
            self.host.warn(&format!("over {MAX_TIMERS} timers in one phase; not set"));
            return false;
        }
        true
    }

    /// A random number, from the room's own generator: seeded once per
    /// room, so the same seed plays the same game.
    pub fn random(&mut self) -> u64 {
        self.state.random.next_u64()
    }

    /// A random number in `0..bound` (`0` when `bound` is `0`).
    pub fn random_below(&mut self, bound: u64) -> u64 {
        self.state.random.below(bound)
    }

    /// Put `items` in a random order, every order as likely (Fisher–Yates).
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            items.swap(last, self.random_below(last as u64 + 1) as usize);
        }
    }
}
