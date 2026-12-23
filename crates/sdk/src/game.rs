//! [`GameSetup`], what a game's `open` fills in, and [`Game`], the phase
//! machine the host calls once per tick.

use std::any::{Any, TypeId, type_name};

use kermis_lang::{Lang, Text};

use crate::answer::{Answer, Mark};
use crate::check::{Check, NextGame, Validate};
use crate::combat::{AttackEvent, DamageCause, DamageEvent, DeathEvent, Hit, Hurt, Respawn};
use crate::entry::Entry;
use crate::games::GameTitle;
use crate::host::{Audience, Host};
use crate::lobby::Lobby;
use crate::own_modes::{OwnModeAnswer, OwnModeAsk, OwnModes};
use crate::phase::{Erased, Input, Next, Step};
use crate::remote::Remote;
use crate::room::{Handling, Ownership, Room, State};
use crate::scenery::{PREPARE_AFTER, Plan, SceneryChoice};
use crate::settings::Settings;
use crate::staging::menu::HowToPlay;
use crate::staging::{Live, NoSettings, SettingsSetup, StartSettings, menu};
use crate::strings::{GAME_PREFIX, core_strings, with_game};
use crate::talk::{Command, LateJoin, Perm};
use crate::team_layout::{Layout, TeamMode, TeamSupport};
use crate::time::{MAX_FIRINGS_PER_TICK, TICKS_PER_SECOND};
use crate::vanilla_hud::VanillaHud;
use crate::{PlayerId, RoomEvent, tr};

type OnStart = Box<dyn FnMut(&mut Room) -> Next>;

/// A game's own pre-start checks, as declared: the settings type it reads,
/// by id and name, and the checks with that type erased.
type Declared = (TypeId, &'static str, Validate);

/// What a game declares before anybody joins: its id and strings, its
/// settings, the team modes it plays, its lobby, its arenas, its commands,
/// what late joiners do, the parts of the client's HUD it hides, its own
/// pre-start checks, and its start.
///
/// A game exposes `pub fn open(g: &mut GameSetup)`: the room's binary links
/// a native one by name, and [`game!`](crate::game) makes the same function
/// the export of a component.
pub struct GameSetup {
    id: Option<String>,
    /// By the code of their language.
    strings: Vec<(&'static str, &'static str)>,
    settings: Option<SettingsSetup>,
    teams: TeamSupport,
    lobby: Lobby,
    arenas: Vec<(String, &'static [u8])>,
    commands: Vec<Command>,
    late_join: LateJoin,
    hidden_hud: Vec<VanillaHud>,
    pack_files: Vec<(String, &'static [u8])>,
    validate: Option<Declared>,
    how_to_play: Option<(TypeId, &'static str, HowToPlay)>,
    scenery: Option<Plan>,
    on_start: Option<OnStart>,
}

impl GameSetup {
    /// The game's id, e.g. `"spleef"`: `[a-z0-9_]`, the name its string
    /// keys go under (`kermis.game.<id>.…`). Needed by a game that ships
    /// strings ([`GameSetup::strings`]).
    pub fn id(&mut self, id: impl Into<String>) {
        self.id = Some(id.into());
    }

    /// The game's strings: the files of its `lang/` folder, taken whole by
    /// `g.strings(lang_files!())`. Each is a flat JSON object of keys and
    /// lines (the SDK's `strings.rs` says how one is written), named by the
    /// code of its language, and `en.json` has to be there: a line another
    /// file lacks is shown in English, and so is a language with no file.
    /// Every key is under `kermis.game.<id>.` ([`GameSetup::id`]); the SDK's
    /// own lines (`kermis.global.…`) are the SDK's, which a game may use but
    /// never replace. A second file for one language replaces the first, and
    /// one for a language nobody here speaks waits unread.
    ///
    /// The host refuses to open the room on a file that does not read or
    /// holds a key outside the game's own, naming it, as it does on an
    /// arena it cannot read. An uploaded game's files come from its package.
    pub fn strings(&mut self, files: &[(&'static str, &'static str)]) {
        self.strings.retain(|(known, _)| !files.iter().any(|(code, _)| code == known));
        self.strings.extend_from_slice(files);
    }

    /// The game's settings: a struct written with
    /// [`settings!`](crate::settings), its schema and defaults, and the
    /// presets added to what this returns
    /// (`g.settings::<MySettings>().preset(Preset::new("chaos", 1).set("lives", 1))`).
    /// The SDK holds the values from then on ([`Room::settings`]) and adds
    /// its commands `/settings`, `/set` and `/mode` to the game's
    /// (`staging.rs` says what they do); a game needs an id
    /// ([`GameSetup::id`]) and every label in its `lang/en.json`. A second
    /// call replaces the first, presets and all.
    ///
    /// The host refuses to open the room on a schema that does not hold
    /// together, naming the key: a default outside its range, a preset
    /// value its key does not take, a label missing in English.
    pub fn settings<S: Settings>(&mut self) -> &mut SettingsSetup {
        self.settings.insert(SettingsSetup::new::<S>())
    }

    /// The team modes the game plays: without this call (or with
    /// [`TeamSupport::FfaOnly`]) none of the SDK's, and the game makes teams
    /// of its own if it wants them, as before. With teams supported the SDK
    /// owns them (`team_layout.rs` says how): it adds the settings `teams`
    /// (a free-for-all or a team count, the options the support has) and
    /// `team_pick` (who puts players on teams) to the game's, with the
    /// room menu, `/settings` and `/set` for them even in a game that
    /// declares no settings of its own, and the command `/team`; it keeps
    /// who is on which team across games, and makes the teams `team1`…
    /// `teamN` itself before every [`GameSetup::on_start`]. The game reads
    /// them with [`Room::team_mode`], [`Room::teams`] and
    /// [`Room::team_players`]. A second call replaces the first.
    ///
    /// The game needs an id ([`GameSetup::id`]) and its title and default
    /// preset's name in its `lang/en.json`, as for settings. The host
    /// refuses to open the room on a team count outside 2 to
    /// [`crate::MAX_TEAM_SLOTS`], a setting of the game's named `teams` or
    /// `team_pick`, or a command of its own named `team`.
    pub fn teams(&mut self, support: TeamSupport) {
        self.teams = support;
    }

    /// The lobby: how many players to wait for, and the countdown. Without
    /// this call, [`Lobby::default`].
    pub fn lobby(&mut self, lobby: Lobby) {
        self.lobby = lobby;
    }

    /// An arena the game places with [`Room::load_arena`]: a Sponge
    /// schematic (`.schem`, version 3 or 2), typically
    /// `include_bytes!("../arenas/main.schem")`. A second arena of the same
    /// name replaces the first.
    ///
    /// The host reads every arena before the room opens and refuses to open
    /// on one it cannot read. This stands in for plan §5.1's `arenas/`
    /// folder of a `.kermis` package, which the host will read itself.
    pub fn arena(&mut self, name: impl Into<String>, schematic: &'static [u8]) {
        let name = name.into();
        self.arenas.retain(|(known, _)| *known != name);
        self.arenas.push((name, schematic));
    }

    /// A command players may run, `/name` followed by anything: it reaches
    /// the current phase as [`crate::Event::Command`]. Only declared
    /// commands exist; the client completes their names. A second command
    /// of the same name replaces the first.
    ///
    /// `start` is the SDK's own: declared (as plan §5.2 does,
    /// `g.command("start", "Start early", Perm::Owner)`, or
    /// [`GameSetup::start_command`]), it lets the owner skip what is left
    /// of the lobby's countdown. It never starts a game the pre-start check
    /// fails (`check.rs`), and on a Warning starts only when sent again
    /// within [`crate::lobby::START_CONFIRM`]. Outside the lobby it reaches
    /// the game's phases like any other command.
    ///
    /// The description is a [`Text`], listed to each player in their
    /// language.
    ///
    /// The host reads the list before the room opens and refuses to open on
    /// a name the client could not type as one word (see its limits).
    pub fn command(&mut self, name: impl Into<String>, description: impl Into<Text>, perm: Perm) {
        let name = name.into();
        self.commands.retain(|known| known.name != name);
        self.commands.push(Command { name, description: description.into(), perm, choices: Vec::new() });
    }

    /// Declare the SDK's own command [`crate::lobby::START`], `start`,
    /// described in the SDK's words ("Start early", in each player's
    /// language): see [`GameSetup::command`].
    pub fn start_command(&mut self, perm: Perm) {
        self.command(crate::lobby::START, tr!("kermis.global.command.start"), perm);
    }

    /// What happens to a player who joins after the lobby: by default
    /// [`LateJoin::Spectate`].
    pub fn late_join(&mut self, late_join: LateJoin) {
        self.late_join = late_join;
    }

    /// Hide these parts of the client's own HUD, e.g.
    /// `g.hide_vanilla_hud(&VanillaHud::ALL_BUT_CROSSHAIR)` for a game that
    /// draws its own. Each call adds to what earlier calls hid; without one,
    /// nothing is hidden.
    ///
    /// The room's resource pack does the hiding, so it holds for the whole
    /// game, the lobby and the ending included, and only for players who
    /// loaded the pack: one who declined it sees the vanilla HUD.
    /// [`VanillaHud`] says what stays.
    pub fn hide_vanilla_hud(&mut self, parts: &[VanillaHud]) {
        self.hidden_hud.extend_from_slice(parts);
        self.hidden_hud.sort_unstable();
        self.hidden_hud.dedup();
    }

    /// A file of the game's own in the room's resource pack, e.g.
    /// `g.pack_file("assets/spleef/post_effect/win.json",
    /// include_bytes!("../pack/assets/spleef/post_effect/win.json"))`: its
    /// sounds, models, textures and post effects, kept under the game's
    /// `pack/` folder at the path it takes in the pack. A second file at the
    /// same path replaces the first.
    ///
    /// The path is under `assets/`, in the client's resource path
    /// characters (`a-z0-9_.-/`), never in the room's own `kermis`
    /// namespace, and never one the room's pack already has (a sprite the
    /// game hides with [`GameSetup::hide_vanilla_hud`] included): the room
    /// refuses to open on one that breaks this. A language file of the
    /// client's (`assets/minecraft/lang/`) joins the room's instead, a line
    /// the room has not. As with hiding, the files
    /// hold for the whole game and only for players who loaded the pack.
    pub fn pack_file(&mut self, path: impl Into<String>, bytes: &'static [u8]) {
        let path = path.into();
        self.pack_files.retain(|(known, _)| *known != path);
        self.pack_files.push((path, bytes));
    }

    /// The game's own pre-start checks (`check.rs` says what the platform
    /// checks itself): called with the values the next game starts with
    /// (every change that waits applied) and the room as it will start
    /// ([`NextGame`]: everybody here, the teams the start will deal), it
    /// answers a [`Check`] for each thing in the way, none when nothing is,
    /// e.g. `g.validate(|s: &MySettings, next| ...)`. Its checks join the
    /// platform's, the worst deciding: a Warning keeps the countdown from
    /// running by itself, a Failure keeps the game from starting at all.
    /// Called on every join and leave in the lobby and once a second, so
    /// it reads and decides, nothing more. Without this call, none; a
    /// second call replaces the first.
    ///
    /// `S` is the game's settings type ([`GameSetup::settings`]): the host
    /// refuses to open the room on another, as [`Game::settings_error`]. A
    /// game with no settings of its own gets `S`'s defaults.
    pub fn validate<S: Settings>(&mut self, check: impl Fn(&S, &NextGame) -> Vec<Check> + 'static) {
        let erased: Validate = Box::new(move |values: Option<&dyn Any>, next: &NextGame| {
            match values.and_then(|values| values.downcast_ref::<S>()) {
                Some(values) => check(values, next),
                None => check(&S::default(), next),
            }
        });
        self.validate = Some((TypeId::of::<S>(), type_name::<S>(), erased));
    }

    /// What the room menu's **How to play** says, to somebody who has never
    /// played: what to do, how a round ends, what wins. A line each, a few of
    /// them, for the settings given and [`TeamMode`], which are those of the
    /// game being played, or in the lobby of the next one. What each setting
    /// does is said beside it, not here. Without this the page explains the
    /// settings alone.
    ///
    /// `S` is the game's settings type, as for [`GameSetup::validate`].
    pub fn how_to_play<S: Settings>(&mut self, rules: impl Fn(&S, TeamMode) -> Vec<Text> + 'static) {
        let erased: HowToPlay = Box::new(move |values: &dyn Any, mode: TeamMode| match values.downcast_ref::<S>() {
            Some(values) => rules(values, mode),
            None => rules(&S::default(), mode),
        });
        self.how_to_play = Some((TypeId::of::<S>(), type_name::<S>(), erased));
    }

    /// Every game is played in the landscape its settings pick
    /// ([`crate::scenery`]), e.g.
    /// `g.scenery(|s: &MySettings| s.scenery, 30.0, 60)`: a new one each
    /// game, round a cylinder `radius` blocks round the spawn's column,
    /// clear from [`crate::Scenery::UNDER_VOID`] blocks under `void_below`
    /// (the void line the game's rules will set) to the sky. The SDK has it
    /// built ahead, while the game before is played, and puts it there as
    /// that one's Ending begins; the first one comes in the lobby. One whose
    /// setting changed after that is built ahead too and comes right before
    /// [`GameSetup::on_start`]. A landscape that is not built by its time
    /// comes a moment later.
    ///
    /// `S` is the game's settings type, as for [`GameSetup::validate`].
    pub fn scenery<S: Settings>(
        &mut self,
        choice: impl Fn(&S) -> SceneryChoice + 'static,
        radius: f64,
        void_below: i32,
    ) {
        let choice = move |values: Option<&dyn Any>| match values.and_then(|values| values.downcast_ref::<S>()) {
            Some(values) => choice(values),
            None => choice(&S::default()),
        };
        let reads = (TypeId::of::<S>(), type_name::<S>());
        self.scenery = Some(Plan { reads, choice: Box::new(choice), radius, void_below, next: None, shown: None });
    }

    /// What the countdown starts: the game's first phase. Called each time
    /// the lobby's countdown runs out, and at an Ending's rematch
    /// ([`crate::Ending::rematch`]), so every game starts afresh. An answer
    /// of [`Next::Stay`] (or no `on_start` at all) goes back to the lobby.
    pub fn on_start(&mut self, start: impl FnMut(&mut Room) -> Next + 'static) {
        self.on_start = Some(Box::new(start));
    }
}

/// One game running in one room: the current phase, its timers and the
/// rest of the game's state.
pub struct Game {
    /// What the game declared in `open`.
    setup: GameSetup,
    phase: Box<dyn Erased>,
    state: State,
    /// The rules last sent to the host; `None` before the first tick.
    sent_rules: Option<crate::Rules>,
    /// The game's last [`crate::Rules::arena`], which holds its spectators
    /// through the phases that name none (a [`crate::Script`], the
    /// [`crate::Ending`]) until the next game.
    arena: Option<crate::Region>,
    entered: bool,
    /// Why the game's string files cannot be used, if they cannot.
    strings_error: Option<String>,
    /// Why the game's settings cannot be used, if they cannot.
    settings_error: Option<String>,
    /// Whether `/widgets` is the SDK's showcase (`widgets.rs`): declared
    /// beside `/menu` unless the game declared a
    /// command of that name itself.
    widgets: bool,
    /// The game itself, for one that runs elsewhere ([`Game::remote`]): then
    /// only what `setup` declares is read here, and nothing below runs.
    remote: Option<Box<dyn Remote>>,
}

impl Game {
    /// A game that runs elsewhere, as the component of an uploaded game
    /// does: `declared` says what the host reads of it here (its id and
    /// strings, its lobby, its arenas), and `remote` answers for the rest.
    pub fn remote(declared: impl FnOnce(&mut GameSetup), mut remote: Box<dyn Remote>) -> Self {
        let mut game = Self::new(declared, 0);
        game.setup.commands = remote.commands();
        game.remote = Some(remote);
        game
    }

    /// Why the game cannot go on, for one that runs elsewhere and has failed
    /// for good ([`Remote::broken`]): the host then ends the room.
    pub fn broken(&self) -> Option<&str> {
        self.remote.as_ref().and_then(|remote| remote.broken())
    }

    /// Set a game up from its `open` function. `seed` seeds
    /// [`Room::random`]; the host picks one per room.
    pub fn new(open: impl FnOnce(&mut GameSetup), seed: u64) -> Self {
        let mut setup = GameSetup {
            id: None,
            strings: Vec::new(),
            settings: None,
            teams: TeamSupport::default(),
            lobby: Lobby::default(),
            arenas: Vec::new(),
            commands: Vec::new(),
            late_join: LateJoin::default(),
            hidden_hud: Vec::new(),
            pack_files: Vec::new(),
            validate: None,
            how_to_play: None,
            scenery: None,
            on_start: None,
        };
        open(&mut setup);
        let (strings, strings_error) = match with_game(setup.id.as_deref(), &setup.strings) {
            Ok(strings) => (strings, None),
            Err(error) => (core_strings(), Some(error)),
        };
        // A game that plays teams has the SDK's settings for them, its own
        // or none beside them; one with an id has the room menu, with no
        // settings in it.
        let declared = match setup.settings.take() {
            None if setup.teams.is_declared() || setup.id.is_some() => Some(SettingsSetup::new::<NoSettings>()),
            declared => declared,
        };
        let (live, settings_error) = match declared {
            None => (None, None),
            Some(declared) => {
                match Live::open(setup.id.as_deref(), declared, &setup.teams, &strings, &setup.commands) {
                    Ok(live) => {
                        setup.commands.extend(live.commands());
                        if setup.teams.is_declared() {
                            setup.commands.push(crate::team_layout::command());
                        }
                        (Some(live), None)
                    }
                    Err(error) => (None, Some(error)),
                }
            }
        };
        // Beside `/menu`, unless the game took the name.
        let widgets = live.is_some() && !setup.commands.iter().any(|command| command.name == crate::widgets::COMMAND);
        if widgets {
            setup.commands.push(crate::widgets::command());
        }
        // The checks read the game's own settings struct: one of another
        // type would only ever see its defaults. A game with none of its own
        // (teams alone bring the SDK's) has nothing to mix them up with.
        let mut settings_error = settings_error;
        let readers = [
            ("validate", setup.validate.as_ref().map(|(reads, name, _)| (*reads, *name))),
            ("how_to_play", setup.how_to_play.as_ref().map(|(reads, name, _)| (*reads, *name))),
            ("scenery", setup.scenery.as_ref().map(|plan| plan.reads)),
        ];
        for (call, reads) in readers {
            let (Some((reads, name)), Some(live)) = (reads, &live) else { continue };
            let declared = <dyn Any>::type_id(live.values());
            if declared != reads && declared != TypeId::of::<NoSettings>() {
                settings_error.get_or_insert_with(|| {
                    format!("{call}: reads {name}, which is not the game's settings type (GameSetup::settings)")
                });
            }
        }
        let mut state = State::new(seed, setup.lobby.min_players, strings);
        state.layout = (live.is_some() && setup.teams.is_declared()).then(Layout::default);
        state.settings = live;
        state.validate = setup.validate.take().map(|(_, _, validate)| validate);
        state.how_to_play = setup.how_to_play.take().map(|(_, _, rules)| rules);
        state.scenery = setup.scenery.take();
        let phase = Box::new(setup.lobby);
        Self {
            phase,
            setup,
            state,
            sent_rules: None,
            arena: None,
            entered: false,
            strings_error,
            settings_error,
            widgets,
            remote: None,
        }
    }

    /// Why the game's settings cannot be used ([`GameSetup::settings`]),
    /// naming the key, or why its pre-start checks cannot read them
    /// ([`GameSetup::validate`] of another type); `None` when they can, or
    /// the game has none. The host refuses to open the room on it. Until
    /// then the game runs without settings, [`Room::settings`] answering
    /// the defaults, or its checks read their type's defaults.
    pub fn settings_error(&self) -> Option<&str> {
        self.settings_error.as_deref()
    }

    /// Whether the game has a room menu: it has an id, and the SDK took the
    /// settings it declared, if any. The host then puts a button for it in the
    /// client's pause screen and on its quick-actions key, which come back as
    /// [`RoomEvent::OpenRoomMenu`]; `/menu` is among the commands already.
    pub fn has_room_menu(&self) -> bool {
        if let Some(remote) = &self.remote {
            return remote.has_room_menu();
        }
        self.state.settings.is_some()
    }

    /// Start from these settings: the director's `Start`,
    /// or a standalone room's `--preset`. Effective values are the game's
    /// defaults, the preset's over them, and the overrides over those
    /// (`staging.rs`). An unknown preset plays the defaults; an unknown key
    /// is dropped, a value of the wrong kind dropped, one out of range
    /// clamped; an override [`crate::may_change`] would not let the host
    /// make in this session is dropped, all of them for a locked preset in
    /// a public session. Each is one line of what this returns, for the
    /// host's log, as is a preset whose version moved on since the home
    /// stored it (its overrides stay on top).
    ///
    /// Call it before the first tick. Called while a game is on, the values
    /// wait for the next game.
    pub fn configure(&mut self, start: &StartSettings) -> Vec<String> {
        if let Some(remote) = &mut self.remote {
            return remote.configure(start);
        }
        let running = !self.phase.is_lobby();
        match &mut self.state.settings {
            Some(live) if live.has_settings() => live.configure(start, running),
            _ if *start == StartSettings::default() => Vec::new(),
            _ => vec!["the game declares no settings; the start values are dropped".to_string()],
        }
    }

    /// The games the room's group can go to, in the order the room menu
    /// lists them, this one among them or not: who hosts gets the menu's
    /// Games page and the command `/games`, and what they pick comes
    /// back as [`Host::switch_game`]. With no other game among them, or no
    /// room menu to list them in, there is neither, as in a room whose host
    /// never calls this.
    ///
    /// Call it before the commands are read ([`Game::commands`]).
    pub fn offer_games(&mut self, games: Vec<GameTitle>) {
        if let Some(remote) = &mut self.remote {
            remote.offer_games(games);
            self.setup.commands = remote.commands();
            return;
        }
        let here = self.setup.id.as_deref();
        if self.has_room_menu() && games.iter().any(|game| Some(game.id.as_str()) != here) {
            self.state.games = games;
            self.setup.commands.push(crate::games::command());
        }
    }

    /// Take `/widgets` away, for a room players come to: it is there for
    /// whoever makes the menus. Call it before the commands are read
    /// ([`Game::commands`]).
    pub fn without_showcase(&mut self) {
        if let Some(remote) = &mut self.remote {
            remote.without_showcase();
            self.setup.commands = remote.commands();
            return;
        }
        if std::mem::take(&mut self.widgets) {
            self.setup.commands.retain(|command| command.name != crate::widgets::COMMAND);
        }
    }

    /// Who enters the room, where its host sets it: the Room page has a row
    /// for the host, and a press on it comes back as [`Host::entry`]. Told
    /// before any tick, as often as whoever runs the room likes: an open page
    /// is drawn again only when it differs. `None`, or never called: no row.
    pub fn set_entry(&mut self, entry: Option<Entry>) {
        if let Some(remote) = &mut self.remote {
            return remote.set_entry(entry);
        }
        self.state.entry = entry;
    }

    /// What a player asked of [`Host::entry`] was refused, and why: said on
    /// their open menu at the next tick. `false` if they have none open, and
    /// the host says it its own way.
    pub fn entry_refused(&mut self, player: PlayerId, why: &Text) -> bool {
        if let Some(remote) = &mut self.remote {
            return remote.entry_refused(player, why);
        }
        menu::entry_refused(&mut self.state, player, why)
    }

    /// The modes the room's owner made of this game, as whoever keeps them now
    /// has them: before [`Game::configure`], which may name one, and as often as
    /// they change. The owner then has the menu's pages to keep them
    /// ([`Host::own_mode`]), and whoever may pick a mode picks them too. `None`,
    /// or never called: nobody keeps any, and the menu says nothing of it. What
    /// the game no longer takes of a mode is dropped, each a line of what this
    /// returns, for the host's log.
    pub fn set_own_modes(&mut self, modes: Option<OwnModes>) -> Vec<String> {
        if let Some(remote) = &mut self.remote {
            return remote.set_own_modes(modes);
        }
        let Some(live) = self.state.settings.as_mut().filter(|live| live.has_settings()) else { return Vec::new() };
        let notes = live.set_own_modes(modes);
        menu::own_modes_changed(&mut self.state);
        notes
    }

    /// What came of what a player asked of [`Host::own_mode`], told after the
    /// modes as they then are: said at the next tick on the page they asked
    /// from. `false` if it is gone, or they asked by the command, and the host
    /// says it its own way.
    pub fn own_mode_answered(&mut self, player: PlayerId, answer: &OwnModeAnswer) -> bool {
        if let Some(remote) = &mut self.remote {
            return remote.own_mode_answered(player, answer);
        }
        menu::own_mode_answered(&mut self.state, player, answer)
    }

    /// The settings as the host has chosen them, as [`Game::configure`]
    /// takes them: the preset, and over it only the host's own values, a
    /// change still waiting for its moment included. What a room tells the
    /// director to keep, so the next room of this home plays the same.
    /// `None` for a game with no settings.
    pub fn start_settings(&self) -> Option<StartSettings> {
        if let Some(remote) = &self.remote {
            return remote.stands().settings.clone();
        }
        self.state.settings.as_ref().filter(|live| live.has_settings()).map(Live::start_settings)
    }

    /// The game's id ([`GameSetup::id`]).
    pub fn id(&self) -> Option<&str> {
        self.setup.id.as_deref()
    }

    /// The game's name for players, `kermis.game.<id>.title`; `None` for a
    /// game with no id.
    pub fn title(&self) -> Option<Text> {
        self.id().map(|id| Text::derived(format!("{GAME_PREFIX}{id}.title")))
    }

    /// The presets a host may pick, each by its id, version and name, the
    /// defaults first; none for a game with no settings, and none for one
    /// that runs elsewhere ([`Game::remote`]): nobody lists its presets
    /// without opening it.
    pub fn presets(&self) -> Vec<(&'static str, u32, Text)> {
        let settings = self.state.settings.as_ref().filter(|live| live.has_settings());
        settings.map(Live::presets).unwrap_or_default()
    }

    /// Whether a player has the room menu open, for the SDK's tests.
    #[cfg(test)]
    pub(crate) fn room_menu_open(&self, player: PlayerId) -> bool {
        self.state.room_menus.is_open(player)
    }

    /// The settings themselves, for the SDK's tests.
    #[cfg(test)]
    pub(crate) fn state_settings(&self) -> &Live {
        self.state.settings.as_ref().expect("the game declares settings")
    }

    /// The pre-start check as the room stands, each reason in English, for
    /// the SDK's tests.
    #[cfg(test)]
    pub(crate) fn pre_start(&self) -> Vec<(crate::CheckLevel, String)> {
        let checks = crate::check::evaluate(&self.state);
        checks.iter().map(|check| (check.level(), self.text(Lang::En, check.reason()))).collect()
    }

    /// Every key the SDK derives from the game's settings, presets and id,
    /// for [`crate::testing::check_game_strings`].
    #[cfg_attr(not(any(test, feature = "testing")), allow(dead_code))]
    pub(crate) fn derived_keys(&self) -> Vec<String> {
        self.state.settings.as_ref().map(Live::derived_keys).unwrap_or_default()
    }

    /// The optional option doc keys, for [`crate::testing::check_game_strings`].
    #[cfg_attr(not(any(test, feature = "testing")), allow(dead_code))]
    pub(crate) fn option_doc_keys(&self) -> Vec<String> {
        self.state.settings.as_ref().map(Live::option_doc_keys).unwrap_or_default()
    }

    /// The game's string files, for [`crate::testing::check_game_strings`].
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn string_files(&self) -> &[(&'static str, &'static str)] {
        &self.setup.strings
    }

    /// Why the game's string files cannot be used ([`GameSetup::strings`]),
    /// naming the file and the key; `None` when they can. The host refuses
    /// to open the room on it. Until then the game runs on the SDK's own
    /// strings alone.
    pub fn strings_error(&self) -> Option<&str> {
        self.strings_error.as_deref()
    }

    /// A text in a language, as [`Room::text`] renders it: for the host's
    /// own use of the game's words, such as its commands' descriptions.
    pub fn text(&self, lang: Lang, text: &Text) -> String {
        self.state.strings.text(lang, text)
    }

    /// The current phase's type name, e.g. `"Lobby"`, `"Countdown"`,
    /// `"Script"`, `"Ending"`.
    pub fn phase_name(&self) -> &'static str {
        self.remote.as_ref().map_or_else(|| self.phase.name(), |remote| remote.stands().phase)
    }

    /// Ticks run so far.
    pub fn ticks(&self) -> u64 {
        self.remote.as_ref().map_or(self.state.tick, |remote| remote.stands().ticks)
    }

    /// The lobby the game declared. The host admits at most its
    /// `max_players`.
    pub fn lobby(&self) -> Lobby {
        self.setup.lobby
    }

    /// In the lobby, how many more players the next game needs before it can
    /// start, 0 when enough are here; none while a game is on.
    pub fn lacks(&self) -> Option<u32> {
        if let Some(remote) = &self.remote {
            return remote.stands().lacks;
        }
        let here = self.state.players.len() as u32;
        self.phase.is_lobby().then(|| self.setup.lobby.min_players.saturating_sub(here))
    }

    /// Which game is on, none in the lobby: the tick it started at, so that
    /// a rematch, which passes the lobby by, is another.
    pub fn playing(&self) -> Option<u64> {
        if let Some(remote) = &self.remote {
            return remote.stands().playing;
        }
        if self.phase.is_lobby() { None } else { self.state.game_started }
    }

    /// The arenas the game declared, by name, as schematic bytes.
    pub fn arenas(&self) -> &[(String, &'static [u8])] {
        &self.setup.arenas
    }

    /// The commands the game declared, in the order it declared them. The
    /// host reports only these ([`RoomEvent::Command`]).
    pub fn commands(&self) -> &[Command] {
        &self.setup.commands
    }

    /// The parts of the client's HUD the game hides, each once, in
    /// [`VanillaHud`]'s order. The host builds its resource pack from them.
    pub fn hidden_vanilla_hud(&self) -> &[VanillaHud] {
        &self.setup.hidden_hud
    }

    /// The game's own files for the room's resource pack, by path, in the
    /// order it declared them ([`GameSetup::pack_file`]).
    pub fn pack_files(&self) -> &[(String, &'static [u8])] {
        &self.setup.pack_files
    }

    /// Everybody in the room, spectators too, in the order they joined.
    pub fn players(&self) -> &[PlayerId] {
        self.remote.as_ref().map_or(&self.state.players, |remote| &remote.stands().players)
    }

    /// The spectators, in the order the game made them so.
    pub fn spectators(&self) -> &[PlayerId] {
        self.remote.as_ref().map_or(&self.state.spectators, |remote| &remote.stands().spectators)
    }

    /// The room's owner, as [`Room::owner`] tells it.
    pub fn owner(&self) -> Option<PlayerId> {
        self.remote.as_ref().map_or_else(|| self.state.owner(), |remote| remote.stands().owner)
    }

    /// The room is somebody's own: its owner is this player from now on,
    /// for as long as they are in it, and nobody else is meanwhile. `None`
    /// while the host knows of no such player. They are another player each
    /// time they join, so the host says it anew, before the tick that has
    /// their join. In a room whose host never calls this the owner is
    /// whoever has been in it longest.
    pub fn set_owner(&mut self, owner: Option<PlayerId>) {
        if let Some(remote) = &mut self.remote {
            return remote.set_owner(owner);
        }
        self.state.ownership = Ownership::Named(owner);
    }

    /// Run one tick: `events` in order, then the region crossings, then the
    /// timers due, then the fades' steps ([`Room::fade`]). The host calls
    /// this exactly once per tick, with or without events: timers, regions
    /// and fades only advance here.
    ///
    /// A hit is carried through at once, in the place its event has: an
    /// [`RoomEvent::Attack`] the phase lets through becomes
    /// [`crate::Event::Damage`] (if [`Host::would_hurt`] says it lands), the
    /// phase's word on that goes to [`Host::hurt`], and a death it causes
    /// is [`crate::Event::Death`], all before the next event.
    ///
    /// Returns the indices into `events` of those the game cancelled
    /// ([`Room::cancel`]), in ascending order, for the host to roll back. An
    /// Attack between teammates that [`crate::Rules::friendly_fire`] kept
    /// from the phase is among them.
    pub fn tick(&mut self, host: &mut dyn Host, events: &[RoomEvent]) -> Vec<usize> {
        if let Some(remote) = &mut self.remote {
            return remote.tick(host, events);
        }
        if !self.entered {
            self.entered = true;
            // The lobby's teams, from the start.
            crate::team_layout::sync(&mut self.state, host, false);
            self.enter_current(host);
        }
        self.state.cancelled.clear();
        for (index, event) in events.iter().enumerate() {
            if !self.admit(host, index, event) {
                continue;
            }
            match event {
                RoomEvent::Attack(attack) => self.attack(host, index, *attack),
                RoomEvent::Damage(hit) => self.damage(host, Some(index), *hit),
                RoomEvent::Death(death) => self.death(host, *death),
                _ => {
                    self.state.handling =
                        if event.is_cancellable() { Handling::Cancellable(index) } else { Handling::Event };
                    self.dispatch(host, Input::Room(event.clone()));
                    self.state.handling = Handling::Nothing;
                }
            }
        }
        // After the presses, each of which asked for itself who hosts.
        menu::follow_host(&mut self.state, host);
        self.cross_regions(host);
        for _ in 0..MAX_FIRINGS_PER_TICK {
            let Some(value) = self.state.timers.take_due(self.state.tick) else { break };
            self.dispatch(host, Input::Timer(value));
        }
        self.state.effects.step(host, self.state.tick);
        self.prepare_in_play(host);
        // The Tab list's line as this tick left the room (`tab.rs`).
        let lobby = self.phase.is_lobby().then_some(self.setup.lobby.max_players);
        crate::tab::sync(&mut self.state, host, self.setup.id.as_deref(), lobby);
        // What rendering noticed (a missing translation, a missing line),
        // each once a room.
        for note in self.state.strings.take_notes() {
            host.warn(&note);
        }
        self.state.tick += 1;
        let mut cancelled = std::mem::take(&mut self.state.cancelled);
        cancelled.sort_unstable();
        cancelled
    }

    /// Once a second in a game that has gone on for [`PREPARE_AFTER`]: have
    /// the next one's landscape built, and another if the setting changed.
    fn prepare_in_play(&mut self, host: &mut dyn Host) {
        let Some(started) = self.state.game_started.filter(|_| self.state.room_menus.in_game) else { return };
        let on = self.state.tick - started;
        if on >= u64::from(PREPARE_AFTER.0) && on.is_multiple_of(u64::from(TICKS_PER_SECOND)) {
            Room::new(host, &mut self.state).prepare_scenery();
        }
    }

    /// An Attack to the phase, and on as a hit unless it cancelled it.
    fn attack(&mut self, host: &mut dyn Host, index: usize, attack: AttackEvent) {
        self.state.handling = Handling::Hit { index: Some(index), cancelled: false, amount: attack.damage };
        self.dispatch(host, Input::Room(RoomEvent::Attack(attack)));
        let Handling::Hit { cancelled: false, amount, .. } =
            std::mem::replace(&mut self.state.handling, Handling::Nothing)
        else {
            return;
        };
        let hit = Hit { player: attack.victim, cause: DamageCause::Attack, amount, attacker: Some(attack.attacker) };
        self.damage(host, None, hit);
    }

    /// A hit: what it costs, as the host works it out, to the phase as
    /// Damage, then to the host as the phase left it; a death it causes to
    /// the phase at once. `index` is the host event's, when it is one.
    fn damage(&mut self, host: &mut dyn Host, index: Option<usize>, hit: Hit) {
        if !self.state.is_playing(hit.player) {
            return;
        }
        let Some(amount) = host.would_hurt(&hit) else { return };
        self.state.handling = Handling::Hit { index, cancelled: false, amount };
        let event = DamageEvent { player: hit.player, cause: hit.cause, amount };
        self.dispatch(host, Input::Damage(event));
        let Handling::Hit { cancelled: false, amount, .. } =
            std::mem::replace(&mut self.state.handling, Handling::Nothing)
        else {
            return;
        };
        if let Hurt::Died { killer } = host.hurt(&hit, amount) {
            let killer = killer.filter(|killer| self.state.players.contains(killer));
            self.death(host, DeathEvent { player: hit.player, killer });
        }
    }

    /// A death to the phase, then the player where [`Respawn`] says —
    /// unless the phase moved on meanwhile, or made them a spectator, or
    /// they left.
    fn death(&mut self, host: &mut dyn Host, death: DeathEvent) {
        let (entered, respawn) = (self.state.entered, self.phase.rules().respawn);
        self.state.handling = Handling::Event;
        self.dispatch(host, Input::Room(RoomEvent::Death(death)));
        self.state.handling = Handling::Nothing;
        let player = death.player;
        if self.state.entered != entered || !self.state.is_playing(player) {
            return;
        }
        match respawn {
            Respawn::AtSpawn => host.respawn(player),
            Respawn::Spectator => Room::new(host, &mut self.state).make_spectator(player),
        }
    }

    /// Hand the current phase who crossed the edge of a region it watches.
    /// Once a crossing moves the game on, the rest were found for the phase
    /// that is gone and are dropped, as its watches are.
    fn cross_regions(&mut self, host: &mut dyn Host) {
        let state = &mut self.state;
        let crossings = state.watches.check(host, &state.players, &state.spectators);
        let phase = state.entered;
        for crossing in crossings {
            if self.state.entered != phase {
                break;
            }
            self.state.handling = Handling::Event;
            self.dispatch(host, Input::Region(crossing));
            self.state.handling = Handling::Nothing;
        }
    }

    /// Keep the player list in step with an event, and say whether the
    /// current phase hears of it. Dropped before any phase sees them: an
    /// event about nobody in the room (a second join, a leave of a player
    /// never seen), a late join the game does not let play, a command its
    /// player may not run, an answer to a menu or a click on a screen this
    /// phase did not show, a hit by or on a spectator, a hit between
    /// teammates while
    /// [`crate::Rules::friendly_fire`] is off (cancelled: `index` is its
    /// place among the tick's events). The SDK's own — its settings
    /// commands, `/menu`, `/games`, the room menu's answers, `/widgets` and its
    /// screen's clicks — are handled here and reach no phase.
    fn admit(&mut self, host: &mut dyn Host, index: usize, event: &RoomEvent) -> bool {
        let state = &mut self.state;
        match event {
            RoomEvent::Join(player) if state.players.contains(player) => false,
            RoomEvent::Join(player) if self.phase.is_lobby() => {
                state.players.push(*player);
                crate::team_layout::joined(state, host, *player, true);
                menu::redraw_joined(state, host, *player);
                true
            }
            RoomEvent::Join(player) => match self.setup.late_join {
                LateJoin::Join => {
                    state.players.push(*player);
                    // In the layout; on a team from the next game.
                    crate::team_layout::joined(state, host, *player, false);
                    menu::redraw_joined(state, host, *player);
                    true
                }
                LateJoin::Spectate => {
                    // The host has put them at the room's spawn already.
                    state.players.push(*player);
                    state.spectators.push(*player);
                    host.set_spectator(*player, true);
                    crate::team_layout::joined(state, host, *player, false);
                    menu::redraw_joined(state, host, *player);
                    false
                }
                // Never listed: the leave that follows is about nobody.
                LateJoin::Deny => {
                    let reason = state.strings.text(host.lang(*player), &tr!("kermis.global.game.late_join_denied"));
                    host.send_home(*player, &reason);
                    false
                }
            },
            RoomEvent::Leave(player) => {
                let before = state.players.len();
                state.players.retain(|p| p != player);
                state.spectators.retain(|p| p != player);
                state.menus.retain(|(p, _)| p != player);
                state.screens.retain(|(p, _)| p != player);
                state.cameras.retain(|p| p != player);
                state.effects.forget(*player);
                // The host forgets a leaver's team itself.
                state.teams.remove(*player);
                if let Some(layout) = &mut state.layout {
                    layout.forget(*player);
                }
                state.watches.forget(*player);
                crate::widgets::forget(state, *player);
                let gone = state.players.len() != before;
                if gone {
                    // Whoever hosts now may have the pages open.
                    menu::forget(state, host, *player);
                }
                gone
            }
            _ if !state.players.contains(&event.player()) => false,
            RoomEvent::Command(command) if self.widgets && command.name == crate::widgets::COMMAND => {
                crate::widgets::open(state, host, command.player);
                false
            }
            RoomEvent::ScreenClick(click) if self.widgets && click.screen == crate::widgets::SCREEN => {
                crate::widgets::click(state, host, click);
                false
            }
            RoomEvent::Command(command) if state.settings.is_some() && command.name == crate::staging::MENU => {
                menu::open(state, host, command.player);
                false
            }
            RoomEvent::Command(command)
                if state.settings.as_ref().is_some_and(Live::has_settings)
                    && [
                        crate::staging::SETTINGS,
                        crate::staging::SET,
                        crate::staging::MODE,
                        crate::staging::PRESET,
                    ]
                    .contains(&command.name.as_str()) =>
            {
                // The SDK's own, in every phase: the phases never hear it.
                let is_host = state.hosts(command.player);
                let lang = host.lang(command.player);
                let teams = crate::team_layout::planned(state);
                let owner = state.owner();
                let keeps = menu::keeps(state, command.player);
                let live = state.settings.as_mut().expect("checked");
                live.steps_of(owner);
                // Somebody's code is for whoever keeps the modes to know.
                if let Some(code) = live.code_typed(&command.name, &command.args) {
                    let why = if !keeps {
                        (Mark::No, tr!("kermis.global.settings.no_codes"))
                    } else if code.is_empty() {
                        (Mark::Info, tr!("kermis.global.settings.code_usage"))
                    } else {
                        host.own_mode(command.player, OwnModeAsk::Take { code: code.to_string() });
                        return false;
                    };
                    let answer = Answer::new(why.0, [state.strings.line(lang, &why.1)]);
                    host.answer(Audience::Player(command.player), &answer);
                    return false;
                }
                let answer = live.command(&state.strings, lang, is_host, &command.name, &command.args);
                host.answer(Audience::Player(command.player), &answer);
                if command.name != crate::staging::SETTINGS {
                    // The layout dealt again for a new team count first: what
                    // an open menu shows may have changed under it, the teams
                    // on the Players page too.
                    crate::team_layout::settings_changed(state, host, teams, self.phase.is_lobby());
                    menu::redraw(state, host);
                }
                false
            }
            RoomEvent::Command(command) if state.layout.is_some() && command.name == crate::team_layout::COMMAND => {
                // The SDK's own, in every phase, as the settings commands.
                let lobby = self.phase.is_lobby();
                let before = crate::team_layout::lineup(state);
                let answer = crate::team_layout::run(state, host, command.player, &command.args, lobby);
                host.answer(Audience::Player(command.player), &answer);
                if crate::team_layout::lineup(state) != before {
                    menu::redraw_players(state, host);
                }
                false
            }
            // The room menu's, in every phase, outside the phases.
            RoomEvent::OpenRoomMenu(player) => {
                menu::open(state, host, *player);
                false
            }
            RoomEvent::Form(answer) => {
                // A team setting saved there deals the layout again before
                // the pages are drawn (`menu::answer`).
                let lobby = self.phase.is_lobby();
                menu::answer(state, host, answer, lobby);
                // The host's Start, which the page offers only in the lobby
                // and checked as it was pressed: the game starts as the
                // countdown would start it.
                if let Some(by) = state.room_menus.start.take()
                    && lobby
                {
                    crate::lobby::say_started(&mut Room::new(host, state), by);
                    self.apply(host, Next::start());
                }
                false
            }
            RoomEvent::Command(command) => {
                let Some(declared) = self.setup.commands.iter().find(|c| c.name == command.name) else {
                    host.warn(&format!("the host reported /{}, which the game never declared", command.name));
                    return false;
                };
                if declared.perm == Perm::Owner && !state.hosts(command.player) {
                    let text = tr!("kermis.global.game.owner_only", command = command.name.as_str());
                    Room::new(host, state).answer(command.player, Mark::No, [text]);
                    return false;
                }
                // The SDK's own, once it is known to be the owner's.
                if !state.games.is_empty() && command.name == crate::games::COMMAND {
                    menu::open_games(state, host, command.player);
                    return false;
                }
                true
            }
            RoomEvent::MenuChoice(choice) => {
                // An answer the host let through is to a menu that was open
                // when it arrived; one closed since by a phase change in
                // this same tick belongs to the phase that is gone.
                let asked = state.menus.iter().position(|(p, menu)| *p == choice.player && *menu == choice.menu);
                asked.map(|at| state.menus.remove(at)).is_some()
            }
            RoomEvent::ScreenClick(click) => {
                // As for a menu; a click leaves the screen open, a close
                // closes it.
                let shown = state.screens.iter().position(|(p, screen)| *p == click.player && *screen == click.screen);
                match (shown, &click.element) {
                    (Some(at), None) => {
                        state.screens.remove(at);
                        true
                    }
                    (shown, _) => shown.is_some(),
                }
            }
            RoomEvent::Attack(attack) => {
                let (attacker, victim) = (attack.attacker, attack.victim);
                if !state.is_playing(attacker) || !state.is_playing(victim) || attacker == victim {
                    return false;
                }
                let team = state.teams.of(attack.attacker);
                if team.is_some() && team == state.teams.of(attack.victim) && !self.phase.rules().friendly_fire {
                    state.cancelled.push(index);
                    return false;
                }
                true
            }
            // About somebody who left earlier in the tick: nobody to hurt.
            RoomEvent::Damage(hit) => state.players.contains(&hit.player),
            RoomEvent::Death(death) => state.players.contains(&death.player),
            RoomEvent::Chat(_)
            | RoomEvent::BlockBreak(_)
            | RoomEvent::BlockPlace(_)
            | RoomEvent::UseItem(_)
            | RoomEvent::FellIntoVoid(_) => true,
        }
    }

    fn dispatch(&mut self, host: &mut dyn Host, input: Input) {
        let next = self.phase.handle(&mut Room::new(host, &mut self.state), input);
        self.apply(host, next);
    }

    /// Carry out a phase's answer. A new phase is entered at once; its
    /// `enter` cannot answer, so this does not loop.
    fn apply(&mut self, host: &mut dyn Host, next: Next) {
        let phase: Box<dyn Erased> = match next.0 {
            Step::Stay => {
                self.sync_rules(host);
                return;
            }
            Step::To(phase) => phase,
            Step::Restart => self.back_to_lobby(host),
            Step::Start => self.start(host),
            // Counted when the rematch is due, not when the Ending began:
            // whoever left during it is not waited for.
            Step::Rematch if self.state.ready_for_a_game() => {
                self.fresh_start(host);
                self.start(host)
            }
            Step::Rematch => self.back_to_lobby(host),
        };
        self.phase = phase;
        self.enter_current(host);
    }

    /// The game's first phase from its `on_start`, or the lobby when it
    /// gives none.
    fn start(&mut self, host: &mut dyn Host) -> Box<dyn Erased> {
        // Every change that waited: a new game is a new round too.
        let applied = self.state.settings.as_mut().is_some_and(|live| live.apply(true));
        // The teams as the layout and the settings now say, before the game
        // looks.
        crate::team_layout::sync(&mut self.state, host, true);
        // Every open page once, the teams as dealt: all of them if values
        // applied, else those that differ in a game.
        self.state.room_menus.in_game = true;
        if applied {
            menu::redraw(&mut self.state, host);
        } else {
            menu::redraw_phase(&mut self.state, host);
        }
        // Before the game lays and places anything: a new world comes first.
        Room::new(host, &mut self.state).start_scenery();
        self.state.game_started = Some(self.state.tick);
        let started = match &mut self.setup.on_start {
            Some(start) => start(&mut Room::new(host, &mut self.state)),
            None => {
                host.warn("the game has no on_start; back to the lobby");
                Next::restart()
            }
        };
        match started.0 {
            Step::To(phase) => phase,
            // Anything else would leave the countdown (or the Ending)
            // current with its timer spent: nothing would ever happen again.
            _ => self.back_to_lobby(host),
        }
    }

    /// The lobby, after [`Game::fresh_start`], with the SDK's teams made
    /// again from the layout.
    fn back_to_lobby(&mut self, host: &mut dyn Host) -> Box<dyn Erased> {
        self.fresh_start(host);
        crate::team_layout::sync(&mut self.state, host, false);
        self.state.room_menus.in_game = false;
        menu::redraw_phase(&mut self.state, host);
        Box::new(self.setup.lobby)
    }

    /// What a new game starts from, whether it comes through the lobby or
    /// straight from an Ending's rematch: every spectator a player again,
    /// everybody at full health and food, every team dissolved, the
    /// sidebar, every boss bar, every mannequin, the Tab list's standing and
    /// round and every fade gone. A new
    /// game starts with everybody in it, and from nothing; both ways share
    /// this so neither forgets a part. The SDK's own teams (a game that
    /// declared [`GameSetup::teams`]) are made again after this, from the
    /// layout that outlives games: by [`Game::back_to_lobby`] and by
    /// [`Game::start`], once the settings that waited for the new game
    /// apply.
    fn fresh_start(&mut self, host: &mut dyn Host) {
        self.arena = None;
        for player in std::mem::take(&mut self.state.spectators) {
            host.set_spectator(player, false);
        }
        for &player in &self.state.players {
            host.heal(player);
        }
        for player in self.state.teams.clear() {
            host.set_team(player, None);
        }
        // The last game's sidebar: an Ending's results, or the game's own.
        host.sidebar(Audience::All, None);
        host.remove_bossbars();
        host.remove_mannequins();
        // The last game's place of everybody in the Tab list, and its round.
        host.standing(None);
        self.state.tab.round = None;
        // The game's own effects stay, as they always have: set by the game,
        // taken off by it. A fade is the SDK's to end.
        self.state.effects.stop_fades(host, self.state.tick);
    }

    /// Drop the old phase's timers and region watches, close its menus
    /// and screens and give back the views it moved, then enter the
    /// current phase.
    fn enter_current(&mut self, host: &mut dyn Host) {
        self.state.timers.clear();
        self.state.watches.clear();
        self.state.entered += 1;
        for (player, _) in std::mem::take(&mut self.state.menus) {
            host.close_menu(player);
        }
        for (player, _) in std::mem::take(&mut self.state.screens) {
            host.close_screen(player);
        }
        for player in std::mem::take(&mut self.state.cameras) {
            host.camera(player, None);
        }
        self.state.timer_type = self.phase.timer_type();
        self.phase.enter(&mut Room::new(host, &mut self.state));
        self.sync_rules(host);
    }

    fn sync_rules(&mut self, host: &mut dyn Host) {
        let mut rules = self.phase.rules();
        self.arena = rules.arena.or(self.arena);
        rules.arena = self.arena;
        if self.sent_rules.as_ref() != Some(&rules) {
            host.set_rules(&rules);
            self.sent_rules = Some(rules);
        }
    }
}
