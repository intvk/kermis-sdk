//! [`TestRoom`]: a game on an in-memory [`Host`], for tests without a
//! network (feature `testing`).
//!
//! The host records every call as a [`Call`] with the tick it came in, so a
//! test asserts on what players would have seen and when. It is the seed of
//! plan §6's `TestRoom`; it stays small until a game needs more.

use std::collections::{BTreeMap, BTreeSet};

pub use kermis_lang::check::StringReport;
use kermis_lang::check::{Files, judge, own_files};

use kermis_lang::{Lang, PerLang};

use crate::answer::Answer;
use crate::combat::{AttackEvent, DamageCause, DeathEvent, Hit, Hurt, MAX_HEALTH};
use crate::countdown::CountdownStyle;
use crate::display::{Bossbar, Particle, TeamLook};
use crate::form::{Form, FormAction, FormAnswer, FormButton, FormButtonState, FormInputKind, FormLine, FormValue};
use crate::host::{Audience, BlockPos, Host, Pos, Sidebar, Sound, Title};
use crate::hud::HudLine;
use crate::intro::{IntroScreen, IntroStep};
use crate::item::{Item, UseItemEvent, UseTarget};
use crate::mannequin::{Camera, Mannequin};
use crate::notice::Notice;
use crate::own_modes::OwnModeAsk;
use crate::rules::{Block, GameMode, Rules};
use crate::scenery::Scenery;
use crate::screen::{Element, Pick, Screen, ScreenClick};
use crate::tab::{TabHeader, TabRow};
use crate::talk::{CommandEvent, Menu, MenuChoice};
use crate::{BlockEvent, ChatEvent, Game, GameSetup, OFFHAND_SLOT, PlayerId, RoomEvent};

/// One call the game made on the host.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    /// [`Host::teleport`]: where to, and the look (yaw, pitch) if it set
    /// one.
    Teleport(PlayerId, Pos, Option<(f32, f32)>),
    /// [`Host::message`].
    Message(Audience, String),
    /// [`Host::answer`].
    Answer(Audience, Answer),
    /// [`Host::title`].
    Title(Audience, Title),
    /// [`Host::actionbar`].
    Actionbar(Audience, String),
    /// [`Host::actionbar_hud`].
    ActionbarHud(Audience, HudLine),
    /// [`Host::notice`].
    Notice(Audience, Notice),
    /// [`Host::sidebar`].
    Sidebar(Audience, Option<PerLang<Sidebar>>),
    /// [`Host::tab_header`].
    TabHeader(PerLang<TabHeader>),
    /// [`Host::standing`].
    Standing(Option<Vec<TabRow>>),
    /// [`Host::log`].
    Log(String),
    /// [`Host::sound`].
    Sound(Audience, Sound),
    /// [`Host::set_rules`].
    Rules(Rules),
    /// [`Host::set_spectator`].
    Spectator(PlayerId, bool),
    /// [`Host::fill`] (and so `set_block`), as asked.
    Fill(BlockPos, BlockPos, Block),
    /// [`Host::load_arena`].
    LoadArena(String),
    /// [`Host::menu`].
    Menu(PlayerId, PerLang<Menu>),
    /// [`Host::close_menu`].
    CloseMenu(PlayerId),
    /// [`Host::screen`].
    Screen(PlayerId, PerLang<Screen>),
    /// [`Host::close_screen`].
    CloseScreen(PlayerId),
    /// [`Host::form`].
    Form(PlayerId, Box<PerLang<Form>>),
    /// [`Host::close_form`].
    CloseForm(PlayerId),
    /// [`Host::switch_game`].
    SwitchGame(PlayerId, String),
    /// [`Host::entry`].
    Entry(PlayerId, String),
    /// [`Host::own_mode`].
    OwnMode(PlayerId, OwnModeAsk),
    /// [`Host::post_effects`].
    PostEffects(PlayerId, Vec<String>),
    /// [`Host::send_home`].
    SendHome(PlayerId, String),
    /// [`Host::give`].
    Give(PlayerId, Item),
    /// [`Host::set_slot`].
    SetSlot(PlayerId, u8, Option<Item>),
    /// [`Host::bossbar`].
    Bossbar(String, Option<PerLang<Bossbar>>),
    /// [`Host::remove_bossbars`].
    RemoveBossbars,
    /// [`Host::particles`], as asked.
    Particles(Pos, Particle, u32),
    /// [`Host::set_team`].
    SetTeam(PlayerId, Option<TeamLook>),
    /// [`Host::set_suffix`].
    SetSuffix(PlayerId, Option<PerLang<String>>),
    /// [`Host::hurt`]: the hit and the health it took.
    Hurt(Hit, f32),
    /// [`Host::set_health`], as asked.
    SetHealth(PlayerId, f32),
    /// [`Host::heal`].
    Heal(PlayerId),
    /// [`Host::respawn`].
    Respawn(PlayerId),
    /// [`Host::warn`].
    Warn(String),
    /// [`Host::mannequin`].
    Mannequin(String, Option<Mannequin>),
    /// [`Host::remove_mannequins`].
    RemoveMannequins,
    /// [`Host::camera`].
    Camera(PlayerId, Option<Camera>),
    /// [`Host::intro`].
    Intro(IntroStep),
    /// [`Host::countdown`]: the number and its style.
    Countdown(u32, CountdownStyle),
    /// [`Host::scenery`].
    Scenery(Option<Scenery>),
    /// [`Host::prepare_scenery`].
    PrepareScenery(Option<Scenery>),
}

impl Call {
    /// The chat messages this call was, to whom: the game's one, or each line
    /// of an answer, without its mark; none for any other call.
    pub fn messages(&self) -> Vec<(Audience, String)> {
        match self {
            Call::Message(to, text) => vec![(*to, text.clone())],
            Call::Answer(to, answer) => answer.lines.iter().map(|line| (*to, line.text())).collect(),
            _ => Vec::new(),
        }
    }
}

/// A [`Host`] that keeps players in a map and writes calls down.
#[derive(Debug, Default)]
pub struct FakeHost {
    /// Names and positions of everybody who ever joined; kept after a leave,
    /// as the real host keeps a name for the tick of the leave.
    pub players: BTreeMap<PlayerId, (String, Pos)>,
    /// The language of each player who does not read English
    /// ([`TestRoom::join_in`], [`TestRoom::set_lang`]).
    pub langs: BTreeMap<PlayerId, Lang>,
    /// Every call, with the tick (as [`crate::Room::tick`] counts) it came in.
    pub calls: Vec<(u64, Call)>,
    /// The rules last set.
    pub rules: Rules,
    /// Every block set so far that is not air; the rest of the world is
    /// air. An arena load changes nothing here: this host does not read
    /// schematics.
    pub blocks: BTreeMap<BlockPos, Block>,
    /// The players the host was last told to keep in spectator mode.
    pub spectators: BTreeSet<PlayerId>,
    /// The menu each player has open, as the host would track it: shown,
    /// not yet answered, closed or replaced; in the player's language when
    /// it was shown.
    pub menus: BTreeMap<PlayerId, Menu>,
    /// The screen each player has open, as the host would track it: shown
    /// (replacing a menu, as a menu replaces it), not yet closed; in the
    /// player's language when it was shown.
    pub screens: BTreeMap<PlayerId, Screen>,
    /// The form each player has open, as the host would track it: shown,
    /// not yet closed; in the player's language when it was shown. While
    /// one is open the player's menu or screen is kept but not seen: it
    /// takes no answer until the form closes.
    pub forms: BTreeMap<PlayerId, Form>,
    /// Each player's inventory, by slot; an empty slot is absent. Kept as
    /// the real host keeps it, except that every item stacks to
    /// [`FakeHost::STACK`]: this host has no item table.
    pub inventories: BTreeMap<PlayerId, BTreeMap<u8, Item>>,
    /// The hotbar slot each player holds, 0 unless [`TestRoom::select`]
    /// changed it.
    pub held: BTreeMap<PlayerId, u8>,
    /// The boss bars up, by the game's id for each, a version per
    /// language. Limits are the real host's business: this one shows
    /// whatever it is told.
    pub bossbars: BTreeMap<String, PerLang<Bossbar>>,
    /// The mannequins standing, by the game's id for each. As the real
    /// host, taking one away gives back the views on it; limits are the
    /// real host's business.
    pub mannequins: BTreeMap<String, Mannequin>,
    /// Each player whose view is away, and where it is. A camera on a
    /// mannequin that does not stand is dropped, as the real host drops it.
    pub cameras: BTreeMap<PlayerId, Camera>,
    /// The match intro's screen while it is up: shown, not yet ended.
    pub intro: Option<IntroScreen>,
    /// The team each player is on, as the host would show it.
    pub teams: BTreeMap<PlayerId, TeamLook>,
    /// The suffix each player carries after their name, in every language.
    pub suffixes: BTreeMap<PlayerId, PerLang<String>>,
    /// Each player's health; absent is full ([`MAX_HEALTH`]). This host
    /// has no armor, cooldown, hunger or food: a hit costs what it says,
    /// whenever [`Rules::damage`] is on.
    pub health: BTreeMap<PlayerId, f32>,
    /// The tick being run, stamped on each call.
    tick: u64,
    /// Deaths [`Host::set_health`] caused this tick, reported next tick as
    /// the real host reports them.
    deaths: Vec<PlayerId>,
    /// Players sent home this tick, whose connection the real host ends:
    /// their leave comes next tick.
    homeward: Vec<PlayerId>,
}

impl FakeHost {
    /// How many of any item one slot holds here.
    pub const STACK: u32 = 64;

    fn record(&mut self, call: Call) {
        self.calls.push((self.tick, call));
    }

    /// A player's health: full unless something took some.
    pub fn health_of(&self, player: PlayerId) -> f32 {
        self.health.get(&player).copied().unwrap_or(MAX_HEALTH)
    }

    /// In the room, not spectating, and the rules let them be hurt.
    fn can_hurt(&self, player: PlayerId) -> bool {
        self.rules.damage && self.players.contains_key(&player) && !self.spectators.contains(&player)
    }

    /// What a player holds in the main hand.
    pub fn held_item(&self, player: PlayerId) -> Option<&Item> {
        let slot = self.held.get(&player).copied().unwrap_or(0);
        self.inventories.get(&player)?.get(&slot)
    }
}

impl Host for FakeHost {
    fn name(&self, player: PlayerId) -> String {
        self.players.get(&player).map(|(name, _)| name.clone()).unwrap_or_default()
    }

    fn lang(&self, player: PlayerId) -> Lang {
        self.langs.get(&player).copied().unwrap_or_default()
    }

    fn position(&self, player: PlayerId) -> Option<Pos> {
        self.players.get(&player).map(|&(_, pos)| pos)
    }

    fn teleport(&mut self, player: PlayerId, to: Pos, look: Option<(f32, f32)>) {
        if let Some((_, pos)) = self.players.get_mut(&player) {
            *pos = to;
        }
        self.record(Call::Teleport(player, to, look));
    }

    fn message(&mut self, to: Audience, text: &str) {
        self.record(Call::Message(to, text.to_string()));
    }

    fn answer(&mut self, to: Audience, answer: &Answer) {
        self.record(Call::Answer(to, answer.clone()));
    }

    fn title(&mut self, to: Audience, title: &Title) {
        self.record(Call::Title(to, title.clone()));
    }

    fn actionbar(&mut self, to: Audience, text: &str) {
        self.record(Call::Actionbar(to, text.to_string()));
    }

    fn actionbar_hud(&mut self, to: Audience, line: &HudLine) {
        self.record(Call::ActionbarHud(to, line.clone()));
    }

    fn notice(&mut self, to: Audience, notice: &Notice) {
        self.record(Call::Notice(to, notice.clone()));
    }

    fn sidebar(&mut self, to: Audience, sidebar: Option<&PerLang<Sidebar>>) {
        self.record(Call::Sidebar(to, sidebar.cloned()));
    }

    fn tab_header(&mut self, header: &PerLang<TabHeader>) {
        self.record(Call::TabHeader(header.clone()));
    }

    fn standing(&mut self, rows: Option<&[TabRow]>) {
        self.record(Call::Standing(rows.map(<[TabRow]>::to_vec)));
    }

    fn sound(&mut self, to: Audience, sound: &Sound) {
        self.record(Call::Sound(to, sound.clone()));
    }

    fn bossbar(&mut self, id: &str, bar: Option<&PerLang<Bossbar>>) {
        match bar {
            Some(bar) => self.bossbars.insert(id.to_string(), bar.clone()),
            None => self.bossbars.remove(id),
        };
        self.record(Call::Bossbar(id.to_string(), bar.cloned()));
    }

    fn remove_bossbars(&mut self) {
        self.bossbars.clear();
        self.record(Call::RemoveBossbars);
    }

    fn particles(&mut self, at: Pos, particle: Particle, count: u32) {
        self.record(Call::Particles(at, particle, count));
    }

    fn set_team(&mut self, player: PlayerId, team: Option<&TeamLook>) {
        match team {
            Some(team) => self.teams.insert(player, team.clone()),
            None => self.teams.remove(&player),
        };
        self.record(Call::SetTeam(player, team.cloned()));
    }

    fn set_suffix(&mut self, player: PlayerId, suffix: Option<&PerLang<String>>) {
        match suffix {
            Some(suffix) => self.suffixes.insert(player, suffix.clone()),
            None => self.suffixes.remove(&player),
        };
        self.record(Call::SetSuffix(player, suffix.cloned()));
    }

    fn set_rules(&mut self, rules: &Rules) {
        self.rules = rules.clone();
        self.record(Call::Rules(rules.clone()));
    }

    fn warn(&mut self, text: &str) {
        self.record(Call::Warn(text.to_string()));
    }

    fn log(&mut self, text: &str) {
        self.record(Call::Log(text.to_string()));
    }

    fn mannequin(&mut self, id: &str, mannequin: Option<&Mannequin>) {
        match mannequin {
            Some(mannequin) => {
                self.mannequins.insert(id.to_string(), mannequin.clone());
            }
            None => {
                self.mannequins.remove(id);
                self.cameras.retain(|_, camera| *camera != Camera::Mannequin(id.to_string()));
            }
        }
        self.record(Call::Mannequin(id.to_string(), mannequin.cloned()));
    }

    fn remove_mannequins(&mut self) {
        self.mannequins.clear();
        self.cameras.retain(|_, camera| !matches!(camera, Camera::Mannequin(_)));
        self.record(Call::RemoveMannequins);
    }

    fn camera(&mut self, player: PlayerId, camera: Option<&Camera>) {
        match camera {
            Some(Camera::Mannequin(id)) if !self.mannequins.contains_key(id) => {}
            Some(camera) => {
                self.cameras.insert(player, camera.clone());
            }
            None => {
                self.cameras.remove(&player);
            }
        }
        self.record(Call::Camera(player, camera.cloned()));
    }

    fn intro(&mut self, step: &IntroStep) {
        match step {
            IntroStep::Show(screen) => self.intro = Some(screen.clone()),
            IntroStep::End => self.intro = None,
        }
        self.record(Call::Intro(step.clone()));
    }

    fn countdown(&mut self, number: u32, style: CountdownStyle, _beat: crate::time::Ticks) {
        self.record(Call::Countdown(number, style));
    }

    fn scenery(&mut self, scenery: Option<&Scenery>) {
        self.record(Call::Scenery(scenery.copied()));
    }

    fn prepare_scenery(&mut self, scenery: Option<&Scenery>) {
        self.record(Call::PrepareScenery(scenery.copied()));
    }

    fn would_hurt(&self, hit: &Hit) -> Option<f32> {
        self.can_hurt(hit.player).then_some(hit.amount)
    }

    fn hurt(&mut self, hit: &Hit, amount: f32) -> Hurt {
        if !self.can_hurt(hit.player) {
            return Hurt::Refused;
        }
        self.record(Call::Hurt(*hit, amount));
        let left = self.health_of(hit.player) - amount;
        if left > 0.0 {
            self.health.insert(hit.player, left);
            return Hurt::Hurt;
        }
        // As the real host: healed at once, never shown at zero.
        self.health.remove(&hit.player);
        Hurt::Died { killer: hit.attacker }
    }

    fn set_health(&mut self, player: PlayerId, health: f32) {
        self.record(Call::SetHealth(player, health));
        if health <= 0.0 {
            self.health.remove(&player);
            self.deaths.push(player);
        } else {
            self.health.insert(player, health);
        }
    }

    fn heal(&mut self, player: PlayerId) {
        self.health.remove(&player);
        self.record(Call::Heal(player));
    }

    fn respawn(&mut self, player: PlayerId) {
        self.health.remove(&player);
        if let Some((_, pos)) = self.players.get_mut(&player) {
            *pos = SPAWN;
        }
        self.record(Call::Respawn(player));
    }

    fn set_spectator(&mut self, player: PlayerId, spectator: bool) {
        if spectator {
            self.spectators.insert(player);
        } else {
            self.spectators.remove(&player);
        }
        self.record(Call::Spectator(player, spectator));
    }

    fn block(&self, at: BlockPos) -> Block {
        self.blocks.get(&at).copied().unwrap_or(Block::AIR)
    }

    fn fill(&mut self, from: BlockPos, to: BlockPos, block: Block) {
        // Small boxes only: a test that fills a whole world wants the call,
        // which is recorded either way, not the map.
        const MAX_FILL: i64 = 1 << 16;
        let (min, max) = (
            BlockPos::new(from.x.min(to.x), from.y.min(to.y), from.z.min(to.z)),
            BlockPos::new(from.x.max(to.x), from.y.max(to.y), from.z.max(to.z)),
        );
        let side = |a: i32, b: i32| i64::from(b) - i64::from(a) + 1;
        let blocks = side(min.x, max.x).saturating_mul(side(min.y, max.y)).saturating_mul(side(min.z, max.z));
        if blocks <= MAX_FILL {
            for x in min.x..=max.x {
                for y in min.y..=max.y {
                    for z in min.z..=max.z {
                        self.set(BlockPos::new(x, y, z), block);
                    }
                }
            }
        }
        self.record(Call::Fill(from, to, block));
    }

    fn load_arena(&mut self, name: &str) {
        self.record(Call::LoadArena(name.to_string()));
    }

    fn menu(&mut self, player: PlayerId, menu: &PerLang<Menu>) {
        self.screens.remove(&player);
        self.menus.insert(player, menu.get(self.lang(player)).clone());
        self.record(Call::Menu(player, menu.clone()));
    }

    fn close_menu(&mut self, player: PlayerId) {
        self.menus.remove(&player);
        self.record(Call::CloseMenu(player));
    }

    fn screen(&mut self, player: PlayerId, screen: &PerLang<Screen>) {
        self.menus.remove(&player);
        self.screens.insert(player, screen.get(self.lang(player)).clone());
        self.record(Call::Screen(player, screen.clone()));
    }

    fn close_screen(&mut self, player: PlayerId) {
        self.screens.remove(&player);
        self.record(Call::CloseScreen(player));
    }

    fn form(&mut self, player: PlayerId, form: &PerLang<Form>) {
        self.forms.insert(player, form.get(self.lang(player)).clone());
        self.record(Call::Form(player, Box::new(form.clone())));
    }

    fn close_form(&mut self, player: PlayerId) {
        self.forms.remove(&player);
        self.record(Call::CloseForm(player));
    }

    fn switch_game(&mut self, player: PlayerId, game: &str) {
        self.record(Call::SwitchGame(player, game.to_string()));
    }

    fn entry(&mut self, player: PlayerId, option: &str) {
        self.record(Call::Entry(player, option.to_string()));
    }

    fn own_mode(&mut self, player: PlayerId, ask: OwnModeAsk) {
        self.record(Call::OwnMode(player, ask));
    }

    fn post_effects(&mut self, player: PlayerId, effects: &[String]) {
        self.record(Call::PostEffects(player, effects.to_vec()));
    }

    fn send_home(&mut self, player: PlayerId, reason: &str) {
        self.homeward.push(player);
        self.record(Call::SendHome(player, reason.to_string()));
    }

    fn give(&mut self, player: PlayerId, item: &Item) {
        self.record(Call::Give(player, item.clone()));
        let held = self.held.get(&player).copied().unwrap_or(0);
        let slots = self.inventories.entry(player).or_default();
        let mut left = item.count;
        // As the real host: the held stack, the off hand, the rest in slot
        // order, then empty slots in slot order.
        for slot in [held, OFFHAND_SLOT].into_iter().chain(0..36) {
            if let Some(stack) =
                slots.get_mut(&slot).filter(|stack| stack.id == item.id && stack.can_break == item.can_break)
            {
                let moved = left.min(Self::STACK.saturating_sub(stack.count));
                stack.count += moved;
                left -= moved;
            }
        }
        for slot in 0..36 {
            if left > 0 && !slots.contains_key(&slot) {
                let moved = left.min(Self::STACK);
                slots.insert(slot, Item { count: moved, ..item.clone() });
                left -= moved;
            }
        }
    }

    fn set_slot(&mut self, player: PlayerId, slot: u8, item: Option<&Item>) {
        self.record(Call::SetSlot(player, slot, item.cloned()));
        let slots = self.inventories.entry(player).or_default();
        match item.filter(|item| item.count > 0 && slot <= OFFHAND_SLOT) {
            Some(item) => {
                slots.insert(slot, Item { count: item.count.min(Self::STACK), ..item.clone() });
            }
            None => {
                slots.remove(&slot);
            }
        }
    }
}

impl FakeHost {
    fn set(&mut self, at: BlockPos, block: Block) {
        if block == Block::AIR {
            self.blocks.remove(&at);
        } else {
            self.blocks.insert(at, block);
        }
    }
}

/// A game and its in-memory host, driven tick by tick.
pub struct TestRoom {
    /// The game under test.
    pub game: Game,
    /// What it did.
    pub host: FakeHost,
    /// Every event the game cancelled, with the tick it came in.
    pub cancelled: Vec<(u64, RoomEvent)>,
    /// Events for the next tick.
    pending: Vec<RoomEvent>,
    next_player: u32,
}

/// Where [`TestRoom::join`] puts players.
pub const SPAWN: Pos = Pos::new(0.5, 65.0, 0.5);

impl TestRoom {
    /// A room running the game `open` sets up, with a fixed seed.
    pub fn new(open: impl FnOnce(&mut GameSetup)) -> Self {
        Self::of(Game::new(open, 0))
    }

    /// A room running this game, which may be one that runs elsewhere
    /// ([`Game::remote`]).
    pub fn of(game: Game) -> Self {
        Self { game, host: FakeHost::default(), cancelled: Vec::new(), pending: Vec::new(), next_player: 1 }
    }

    /// A player joins in the next tick, reading English.
    pub fn join(&mut self, name: &str) -> PlayerId {
        self.join_in(name, Lang::En)
    }

    /// A player joins in the next tick, reading `lang`: as a client set to
    /// that language joins the real host.
    pub fn join_in(&mut self, name: &str, lang: Lang) -> PlayerId {
        let player = PlayerId::from_raw(self.next_player);
        self.next_player += 1;
        self.host.players.insert(player, (name.to_string(), SPAWN));
        self.host.langs.insert(player, lang);
        self.pending.push(RoomEvent::Join(player));
        player
    }

    /// A player switches their client's language, as of now. The real host
    /// shows them the sidebar, the boss bars and an open menu or screen in
    /// the new language itself; this one only changes what
    /// [`Host::lang`] answers, and the menu or screen it keeps as open.
    pub fn set_lang(&mut self, player: PlayerId, lang: Lang) {
        self.host.langs.insert(player, lang);
        let shown = |call: &Call| match call {
            Call::Menu(to, menu) if *to == player => Some((Some(menu.get(lang).clone()), None)),
            Call::Screen(to, screen) if *to == player => Some((None, Some(screen.get(lang).clone()))),
            _ => None,
        };
        let last = self.host.calls.iter().rev().find_map(|(_, call)| shown(call));
        match last {
            Some((Some(menu), _)) if self.host.menus.contains_key(&player) => {
                self.host.menus.insert(player, menu);
            }
            Some((_, Some(screen))) if self.host.screens.contains_key(&player) => {
                self.host.screens.insert(player, screen);
            }
            _ => {}
        }
        let form = self.host.calls.iter().rev().find_map(|(_, call)| match call {
            Call::Form(to, form) if *to == player => Some(form.get(lang).clone()),
            _ => None,
        });
        if let Some(form) = form.filter(|_| self.host.forms.contains_key(&player)) {
            self.host.forms.insert(player, form);
        }
    }

    /// Put a player at `pos`, as a move they report.
    pub fn move_player(&mut self, player: PlayerId, pos: Pos) {
        if let Some((_, at)) = self.host.players.get_mut(&player) {
            *at = pos;
        }
    }

    /// A player picks a hotbar slot (0 to 8) to hold.
    pub fn select(&mut self, player: PlayerId, slot: u8) {
        self.host.held.insert(player, slot.min(8));
    }

    /// A player places `block` at `pos` in the next tick, from the stack in
    /// their hand, as the host reports a placement the rules allow: the
    /// stack must be that block's item, the cell air, the player no
    /// spectator in [`GameMode::Survival`], and [`Rules::place_blocks`] must
    /// allow it. Anything else is not queued, and the call says so (where
    /// the real host reports a refused block as [`RoomEvent::UseItem`]).
    pub fn place_block(&mut self, player: PlayerId, pos: BlockPos, block: Block) -> bool {
        let holds = self.host.held_item(player).is_some_and(|item| item.id == block.name());
        let rules = &self.host.rules;
        if !holds
            || self.host.block(pos) != Block::AIR
            || rules.game_mode != GameMode::Survival
            || !rules.place_blocks.allows(block)
            || self.host.spectators.contains(&player)
        {
            return false;
        }
        self.pending.push(RoomEvent::BlockPlace(BlockEvent { player, pos, block }));
        true
    }

    /// A player uses the item in their hand in the next tick. Like the
    /// host, nothing is queued for an empty hand or a spectator; the call
    /// says whether it was.
    pub fn use_item(&mut self, player: PlayerId, target: UseTarget) -> bool {
        let Some(item) = self.host.held_item(player).cloned() else { return false };
        if self.host.spectators.contains(&player) {
            return false;
        }
        self.pending.push(RoomEvent::UseItem(UseItemEvent { player, item, target }));
        true
    }

    /// A player leaves in the next tick.
    pub fn leave(&mut self, player: PlayerId) {
        // As the real host, which forgets a player who leaves altogether.
        self.host.spectators.remove(&player);
        self.host.menus.remove(&player);
        self.host.screens.remove(&player);
        self.host.cameras.remove(&player);
        self.host.teams.remove(&player);
        self.host.suffixes.remove(&player);
        self.pending.push(RoomEvent::Leave(player));
    }

    /// A player chats in the next tick.
    pub fn chat(&mut self, player: PlayerId, text: &str) {
        self.pending.push(RoomEvent::Chat(ChatEvent { player, text: text.to_string() }));
    }

    /// A player breaks a block in the next tick, as the host reports a
    /// break the rules allow: the host checks [`Rules::break_blocks`] first,
    /// and in adventure that the held item breaks the block
    /// ([`Item::can_break`]), and so does this — a break the current rules
    /// refuse is not queued, and the call says so.
    pub fn break_block(&mut self, player: PlayerId, pos: BlockPos) -> bool {
        let block = self.host.block(pos);
        let rules = &self.host.rules;
        let by_hand = rules.game_mode != GameMode::Adventure
            || self.host.held_item(player).is_some_and(|item| item.can_break.contains(&block));
        if block == Block::AIR
            || !rules.break_blocks.allows(block)
            || !by_hand
            || self.host.spectators.contains(&player)
        {
            return false;
        }
        self.pending.push(RoomEvent::BlockBreak(BlockEvent { player, pos, block }));
        true
    }

    /// A player falls below [`Rules::void_below`] in the next tick. Like
    /// the host, nothing happens without the rule, or for a spectator; the
    /// call says whether the fall was queued.
    pub fn fall_into_void(&mut self, player: PlayerId) -> bool {
        if self.host.rules.void_below.is_none() || self.host.spectators.contains(&player) {
            return false;
        }
        self.pending.push(RoomEvent::FellIntoVoid(player));
        true
    }

    /// A player hits another in the next tick, for `damage` before armor.
    /// Like the host, nothing is queued unless [`Rules::pvp`] is on, both
    /// are in the room and neither spectates, and they are two; the call
    /// says whether it was. Teams are the SDK's to check, as on the real
    /// host.
    pub fn attack(&mut self, attacker: PlayerId, victim: PlayerId, damage: f32) -> bool {
        let present = |p: PlayerId| self.host.players.contains_key(&p) && !self.host.spectators.contains(&p);
        if !self.host.rules.pvp || !present(attacker) || !present(victim) || attacker == victim {
            return false;
        }
        self.pending.push(RoomEvent::Attack(AttackEvent { attacker, victim, damage }));
        true
    }

    /// Something other than a player hurts `player` in the next tick: a
    /// fall, the void, hunger. Like the host, nothing is queued while
    /// [`Rules::damage`] is off or for a spectator; the call says whether
    /// it was.
    pub fn hurt(&mut self, player: PlayerId, cause: DamageCause, amount: f32) -> bool {
        if !self.host.can_hurt(player) {
            return false;
        }
        self.pending.push(RoomEvent::Damage(Hit { player, cause, amount, attacker: None }));
        true
    }

    /// A player types `/line` in the next tick. Like the host, a command
    /// the game did not declare is answered by the host and never queued;
    /// the call says whether it was.
    pub fn command(&mut self, player: PlayerId, line: &str) -> bool {
        let (name, args) = line.split_once(' ').unwrap_or((line, ""));
        if !self.game.commands().iter().any(|command| command.name == name) {
            return false;
        }
        let event = CommandEvent { player, name: name.to_string(), args: args.trim().to_string() };
        self.pending.push(RoomEvent::Command(event));
        true
    }

    /// A player answers the menu `menu` in the next tick: an option by its
    /// id, or `None` for Close or Escape. Like the host, only an answer to
    /// the menu the player has open, with an option it offered, is queued;
    /// the call says whether it was. The menu is closed either way it went.
    pub fn answer_menu(&mut self, player: PlayerId, menu: &str, choice: Option<&str>) -> bool {
        let Some(open) = self.host.menus.get(&player).filter(|_| !self.host.forms.contains_key(&player)) else {
            return false;
        };
        let offered = choice.is_none_or(|choice| open.options.iter().any(|option| option.id == choice));
        if open.id != menu || !offered {
            return false;
        }
        self.host.menus.remove(&player);
        let choice = choice.map(str::to_string);
        self.pending.push(RoomEvent::MenuChoice(MenuChoice { player, menu: menu.to_string(), choice }));
        true
    }

    /// A player clicks a button or a toggle of the screen `screen` in the
    /// next tick, by its id, or closes it with `None`. Like the host, only a
    /// click on the screen the player has open, on one of its buttons or
    /// toggles or tiles, is queued; the call says whether it was. A close closes the
    /// screen; a click leaves it open.
    pub fn click_screen(&mut self, player: PlayerId, screen: &str, element: Option<&str>) -> bool {
        let Some(open) = self.host.screens.get(&player).filter(|_| !self.host.forms.contains_key(&player)) else {
            return false;
        };
        let pressable = |element: &str| {
            open.elements.iter().any(|candidate| {
                // A tile with an id takes a click as a button does.
                candidate.id() == Some(element)
                    && matches!(candidate, Element::Button { .. } | Element::Toggle { .. } | Element::Tile { .. })
            })
        };
        if open.id != screen || element.is_some_and(|element| !pressable(element)) {
            return false;
        }
        if element.is_none() {
            self.host.screens.remove(&player);
        }
        let element = element.map(str::to_string);
        let pick = Pick::Press;
        self.pending.push(RoomEvent::ScreenClick(ScreenClick { player, screen: screen.to_string(), element, pick }));
        true
    }

    /// A player sets a widget of the screen `screen` in the next tick: what
    /// a click on one of its parts, or a field's Apply, sends. Like the
    /// host, only a pick the widget offers — an option it has, a number in
    /// its range, a chip it has, a text within its length — on the screen
    /// the player has open is queued; the call says whether it was. (The
    /// host also works a step's number out from the value shown; here the
    /// test names the number.)
    pub fn pick_screen(&mut self, player: PlayerId, screen: &str, element: &str, pick: Pick) -> bool {
        let Some(open) = self.host.screens.get(&player).filter(|_| !self.host.forms.contains_key(&player)) else {
            return false;
        };
        let Some(widget) = open.elements.iter().find(|candidate| candidate.id() == Some(element)) else {
            return false;
        };
        let offered = match (widget, &pick) {
            (Element::Segmented { options, .. }, Pick::Option(at)) => *at < options.len(),
            (Element::Cells { min, max, .. } | Element::Stepper { min, max, .. }, Pick::Number(value)) => {
                (*min..=*max).contains(value)
            }
            (Element::Chips { options, .. }, Pick::Member { index, .. }) => *index < options.len(),
            (Element::Field { max_chars, .. }, Pick::Text(text)) => text.chars().count() <= usize::from(*max_chars),
            _ => false,
        };
        if open.id != screen || !offered {
            return false;
        }
        let element = Some(element.to_string());
        self.pending.push(RoomEvent::ScreenClick(ScreenClick { player, screen: screen.to_string(), element, pick }));
        true
    }

    /// A player presses a button of the form `form` in the next tick, by
    /// its id, answering with `values`; or closes it with `None`. Like the
    /// host, only an answer to the form the player has open, with one of
    /// its buttons, is queued, and only the values of its inputs, each one
    /// its input could hold (others are dropped, as the host drops a form
    /// answer with a value it could not); the call says whether it was. A
    /// close closes the form; a press leaves it open.
    pub fn answer_form(
        &mut self,
        player: PlayerId,
        form: &str,
        button: Option<&str>,
        values: &[(&str, FormValue)],
    ) -> bool {
        let Some(open) = self.host.forms.get(&player) else { return false };
        if open.id != form || button.is_some_and(|button| !open.button_ids().any(|id| id == button)) {
            return false;
        }
        let holds = |kind: &FormInputKind, value: &FormValue| match (kind, value) {
            (FormInputKind::Toggle { .. }, FormValue::Toggle(_)) => true,
            (FormInputKind::Number { min, max, .. }, FormValue::Number(number)) => min <= number && number <= max,
            (FormInputKind::Choice { options, .. }, FormValue::Choice(id)) => options.iter().any(|o| o.id == *id),
            (FormInputKind::Text { longest, .. }, FormValue::Text(text)) => text.encode_utf16().count() <= *longest,
            _ => false,
        };
        let values = values
            .iter()
            .filter(|(key, value)| open.inputs.iter().any(|input| input.key == *key && holds(&input.kind, value)))
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect();
        let action = match button {
            Some(button) => FormAction::Button(button.to_string()),
            None => {
                self.host.forms.remove(&player);
                FormAction::Closed
            }
        };
        self.pending.push(RoomEvent::Form(FormAnswer { player, form: form.to_string(), action, values }));
        true
    }

    /// Queue any event for the next tick as the host would hand it over,
    /// unchecked: for a test of what the SDK does with an answer a host
    /// would never let through.
    pub fn send(&mut self, event: RoomEvent) {
        self.pending.push(event);
    }

    /// Run `count` ticks; the queued events go into the first. After each
    /// tick, as on the real host, a break the game did not cancel takes its
    /// block away unless the game put another block there meanwhile; a
    /// placement it did not cancel puts its block in a cell that is still
    /// air and takes one item from the held stack; and a player sent home
    /// leaves in the next tick.
    pub fn run_ticks(&mut self, count: u64) {
        for _ in 0..count {
            self.host.tick = self.game.ticks();
            // As the real host: their leave opens the tick, before anything
            // that arrived since.
            let mut events: Vec<RoomEvent> = std::mem::take(&mut self.host.homeward)
                .into_iter()
                .inspect(|player| {
                    self.host.spectators.remove(player);
                    self.host.menus.remove(player);
                    self.host.screens.remove(player);
                    self.host.cameras.remove(player);
                    self.host.teams.remove(player);
                    self.host.suffixes.remove(player);
                })
                .map(RoomEvent::Leave)
                .collect();
            // The deaths of the last tick's set_health come next.
            events.extend(
                std::mem::take(&mut self.host.deaths)
                    .into_iter()
                    .map(|player| RoomEvent::Death(DeathEvent { player, killer: None })),
            );
            events.append(&mut self.pending);
            let cancelled = self.game.tick(&mut self.host, &events);
            for (index, event) in events.into_iter().enumerate() {
                if cancelled.contains(&index) {
                    self.cancelled.push((self.host.tick, event));
                } else if let RoomEvent::BlockBreak(BlockEvent { pos, block, .. }) = event
                    // A block the game replaced during the tick stays.
                    && self.host.block(pos) == block
                {
                    self.host.set(pos, Block::AIR);
                } else if let RoomEvent::BlockPlace(BlockEvent { player, pos, block }) = event
                    && self.host.block(pos) == Block::AIR
                {
                    self.host.set(pos, block);
                    let held = self.host.held.get(&player).copied().unwrap_or(0);
                    let slots = self.host.inventories.entry(player).or_default();
                    if let Some(stack) = slots.get_mut(&held).filter(|stack| stack.id == block.name()) {
                        stack.count -= 1;
                        if stack.count == 0 {
                            slots.remove(&held);
                        }
                    }
                }
            }
        }
    }

    /// Run ticks until the phase is `name`; the number of ticks it took, or
    /// `None` if it was not reached within `limit`.
    pub fn run_until_phase(&mut self, name: &str, limit: u64) -> Option<u64> {
        for ran in 0..=limit {
            if self.phase() == name {
                return Some(ran);
            }
            self.run_ticks(1);
        }
        None
    }

    /// The players the game made spectators, as [`crate::Room::spectators`]
    /// tells it.
    pub fn spectators(&self) -> Vec<PlayerId> {
        self.game.players().iter().filter(|p| self.game.spectators().contains(p)).copied().collect()
    }

    /// How many times the game placed the arena `name`.
    pub fn arena_loads(&self, name: &str) -> usize {
        self.host.calls.iter().filter(|(_, call)| matches!(call, Call::LoadArena(n) if n == name)).count()
    }

    /// The current phase's type name.
    pub fn phase(&self) -> &'static str {
        self.game.phase_name()
    }

    /// The titles shown so far, with the tick each came in.
    pub fn titles(&self) -> Vec<(u64, String)> {
        self.host
            .calls
            .iter()
            .filter_map(|(tick, call)| match call {
                Call::Title(_, title) => Some((*tick, title.title.as_str().to_string())),
                _ => None,
            })
            .collect()
    }

    /// The countdown numbers shown so far ([`Host::countdown`]), with the
    /// tick each came in and its style.
    pub fn countdowns(&self) -> Vec<(u64, u32, CountdownStyle)> {
        self.host
            .calls
            .iter()
            .filter_map(|(tick, call)| match call {
                Call::Countdown(number, style) => Some((*tick, *number, *style)),
                _ => None,
            })
            .collect()
    }

    /// The scenery asked for so far ([`Host::scenery`]), with the tick of
    /// each ask.
    pub fn sceneries(&self) -> Vec<(u64, Option<Scenery>)> {
        self.host
            .calls
            .iter()
            .filter_map(|(tick, call)| match call {
                Call::Scenery(scenery) => Some((*tick, *scenery)),
                _ => None,
            })
            .collect()
    }

    /// The system messages so far, to anybody, with the tick each came in:
    /// the game's, and each line of the SDK's answers, its mark apart
    /// ([`Call::Answer`]).
    pub fn messages(&self) -> Vec<(u64, Audience, String)> {
        let said = |(tick, call): &(u64, Call)| {
            let tick = *tick;
            call.messages().into_iter().map(move |(to, text)| (tick, to, text))
        };
        self.host.calls.iter().flat_map(said).collect()
    }

    /// The action bar lines shown so far, with the tick and audience.
    pub fn actionbars(&self) -> Vec<(u64, Audience, String)> {
        self.host
            .calls
            .iter()
            .filter_map(|(tick, call)| match call {
                Call::Actionbar(to, text) => Some((*tick, *to, text.clone())),
                _ => None,
            })
            .collect()
    }

    /// The Tab list's header lines as last told, in a language; `None`
    /// before the first.
    pub fn tab_line(&self, lang: Lang) -> Option<String> {
        self.host.calls.iter().rev().find_map(|(_, call)| match call {
            Call::TabHeader(header) => Some(header.get(lang).line.clone()),
            _ => None,
        })
    }

    /// The standing as last told ([`Host::standing`]): `None` for none, or
    /// before the first.
    pub fn standing(&self) -> Option<Vec<TabRow>> {
        self.host.calls.iter().rev().find_map(|(_, call)| match call {
            Call::Standing(rows) => Some(rows.clone()),
            _ => None,
        })?
    }

    /// The notices shown so far, with the tick and audience.
    pub fn notices(&self) -> Vec<(u64, Audience, Notice)> {
        self.host
            .calls
            .iter()
            .filter_map(|(tick, call)| match call {
                Call::Notice(to, notice) => Some((*tick, *to, notice.clone())),
                _ => None,
            })
            .collect()
    }

    /// The lines the game wrote to the host's log so far ([`Room::log`]).
    pub fn logs(&self) -> Vec<String> {
        self.host
            .calls
            .iter()
            .filter_map(|(_, call)| match call {
                Call::Log(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    /// The warnings the SDK gave so far.
    pub fn warnings(&self) -> Vec<String> {
        self.host
            .calls
            .iter()
            .filter_map(|(_, call)| match call {
                Call::Warn(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }
}

/// A form as plain text, for a snapshot of a page (`docs/testing-plan.md`,
/// part 4): its title, its lines, each input with what it holds and its
/// doc, each button with its tooltip. A choice lists its options, the one
/// shown chosen marked `(x)`; a primary button is marked `*`, one that is off
/// `-`, and one that is absent is left out.
pub fn form_text(form: &Form) -> String {
    let mut out = format!("# {} ({})\n", form.title, form.id);
    let lines = |out: &mut String, lines: &[FormLine]| {
        for line in lines {
            out.push_str(format!("| {}", line.text).trim_end());
            out.push('\n');
        }
    };
    let buttons = |out: &mut String, buttons: &mut dyn Iterator<Item = &FormButton>| {
        for button in buttons.filter(|button| button.state != FormButtonState::Absent) {
            let mark = if button.primary { "*" } else { "" };
            let off = if button.state == FormButtonState::Off { "-" } else { "" };
            out.push_str(&format!("<{}{mark}{off}>", button.label));
            if let Some(tooltip) = &button.tooltip {
                out.push_str(&format!(" {}", tooltip.replace('\n', " / ")));
            }
            out.push('\n');
        }
    };
    lines(&mut out, &form.body);
    for input in &form.inputs {
        let shown = match &input.kind {
            FormInputKind::Toggle { on } => format!("[{}]", if *on { "on" } else { "off" }),
            FormInputKind::Number { min, max, step, value } => match step {
                Some(step) => format!("{value} ({min}..={max} by {step})"),
                None => format!("{value} ({min}..={max})"),
            },
            FormInputKind::Choice { options, selected } => options
                .iter()
                .map(|option| format!("{} {}", if option.id == *selected { "(x)" } else { "( )" }, option.label))
                .collect::<Vec<_>>()
                .join(" "),
            FormInputKind::Text { value, longest } => format!("\"{value}\" (text, to {longest})"),
        };
        out.push_str(&format!("{}: {shown}\n", input.label));
        if let Some(doc) = &input.doc {
            out.push_str(&format!("    {}\n", doc.replace('\n', "\n    ")));
        }
        if let Some(note) = input.note.as_ref().filter(|note| note.line.is_some()) {
            out.push_str(&format!("    [{}]\n", note.words));
        }
    }
    buttons(&mut out, &mut form.corner.iter().chain(&form.buttons));
    lines(&mut out, &form.foot);
    buttons(&mut out, &mut form.main.iter().chain(&form.exit));
    out
}

/// Check a crate's strings as [`kermis_lang::check::check_strings`] does,
/// its `kermis.global.…` keys against the SDK's own files.
pub fn check_strings(manifest_dir: &str) -> StringReport {
    let dir = std::path::Path::new(manifest_dir);
    let own = own_files(dir);
    let report = string_report(&[dir.join("src")], own.as_ref(), &[]);
    judge(manifest_dir, &report);
    report
}

/// [`check_strings`] for a game: the keys the SDK derives from what `open`
/// declares — its title, its settings' labels and doc lines, their
/// options, its presets' names (`settings.rs`) — count as used too, as
/// the code's `tr!` keys do. The room checks at open that the derived keys
/// have their English lines; this lists the ones missing in another language,
/// settings' doc lines apart ([`StringReport::missing_docs`]). It panics as
/// well if a language file came after the crate was built.
pub fn check_game_strings(manifest_dir: &str, open: impl FnOnce(&mut GameSetup)) -> StringReport {
    let game = Game::new(open, 0);
    if let Some(error) = game.settings_error() {
        panic!("{manifest_dir}: the game's settings: {error}");
    }
    kermis_lang::check::check_compiled(manifest_dir, game.string_files());
    let dir = std::path::Path::new(manifest_dir);
    let own = own_files(dir);
    let report = string_report(&[dir.join("src")], own.as_ref(), &derived_keys(&game, own.as_ref()));
    judge(manifest_dir, &report);
    report
}

/// The keys a game's files are checked against: those the SDK derives, and
/// the option docs the files have. Option docs are optional (the Help page
/// leaves out an option without one), so one that is written counts as
/// used and gets its line in every language checked, and one that is not is no
/// problem.
pub(crate) fn derived_keys(game: &Game, own: Option<&Files>) -> Vec<String> {
    let mut keys = game.derived_keys();
    if let Some(own) = own {
        let written = |key: &String| own.iter().any(|(_, table)| table.as_ref().is_some_and(|t| t.contains_key(key)));
        keys.extend(game.option_doc_keys().into_iter().filter(written));
    }
    keys
}

/// The report for the keys used in `sources` and the `derived` ones against
/// `own` files and the SDK's.
pub(crate) fn string_report(sources: &[std::path::PathBuf], own: Option<&Files>, derived: &[String]) -> StringReport {
    let core = crate::strings::core_tables();
    kermis_lang::check::string_report(sources, own, Some((crate::strings::CORE_PREFIX, &core)), derived)
}
