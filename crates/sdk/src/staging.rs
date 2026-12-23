//! The live side of a game's settings (`settings.rs` is the declared
//! side): the values the game plays with, the changes waiting for their
//! moment, the director's start values, the open-time checks, and the
//! owner's `/settings`, `/set` and `/mode`.
//!
//! # Values
//!
//! What the game plays with is its defaults, then the preset's values over
//! them, then the host's overrides over those. The director
//! stores only `{preset, version, overrides}` and hands them over before
//! the game starts ([`crate::Game::configure`]); a standalone room plays
//! the defaults, or the preset its `--preset` names.
//!
//! # The owner's modes
//!
//! A mode the room's owner made (`own_modes.rs`) stands on a preset, and its
//! values come between that and the changes by hand. The overrides still hold
//! both, whole over the preset ([`Live::overrides`]), and which mode is played
//! is only said beside them ([`Played::own`]): so a mode that is gone leaves
//! its values behind as changes by hand, and a director that knows nothing of
//! modes keeps the same settings. What was changed by hand is what differs
//! from the mode as it was saved ([`Live::by_hand`]).
//!
//! # Staging
//!
//! A change takes effect when its [`Applies`] says: [`Applies::Now`] at
//! once, [`Applies::NextRound`] when the game next calls
//! [`crate::Room::round_start`], [`Applies::NextGame`] when the next game
//! starts. Every change waiting is applied when a game starts, so a game
//! that never marks its rounds gets its round settings a game at a time.
//! The game reads the values as they stand ([`crate::Room::settings`]) and
//! never sees one half changed.
//!
//! # A game without settings
//!
//! A game with an id has a room menu whether or not there is a setting in
//! it, for what else the menu holds (the way to another game). It gets an
//! empty schema ([`NoSettings`]) and of all this the menu alone:
//! [`Live::has_settings`] is where everything else asks.
//!
//! # Commands
//!
//! A game that declares settings gets commands of the SDK's, in
//! every phase, the lobby included; its phases never hear them:
//!
//! - `/settings` lists the basic settings with their values, in the
//!   reader's language; `/settings advanced` the advanced ones the modes
//!   shown now read ([`crate::Spec::when`]);
//!   `/settings <key>` one, with what it does, what it takes and when a
//!   change applies.
//! - `/set <key> <value>` changes one, if [`may_change`] lets the player:
//!   the value as the setting takes it (`on`/`off`, a number, an option's
//!   id, or the words the reader sees for it), staged until it applies.
//!   Anything else is answered with the reason, in the reader's language.
//! - `/mode` (or `/preset`) lists the presets, which players read as modes; `/mode <id>` plays one, dropping the
//!   host's overrides, each setting changing when it applies. The owner's
//!   modes go by their names; `/mode code <code>` takes somebody else's.
//! - `/menu` opens the room menu (`settings_menu.rs`), the same settings as
//!   dialogs, which the room's pause screen and quick-actions key open too.
//!
//! The commands and the menu change a setting through one door,
//! [`Live::change`], and play a mode through another, [`Live::play`]:
//! who may, which values a setting takes and how a change is staged are
//! written once, whichever way the host asked.
//!
//! # Undo
//!
//! Both doors record what they change as steps ([`Step`]), which the room
//! menu's Undo takes back one at a time, the last first ([`Live::undo`]). They
//! live here, not in an open menu, so they outlive closing it, and `/set`
//! and `/preset` are undone too. A change to what already shows is no step;
//! changes in a row to one setting are one (a stepper walked 5, 6, 7 goes
//! back to 5), and none once they end where they began. Undoing stages the
//! values as any change does: one that took effect goes back when its
//! [`Applies`] says, one still waiting no longer waits. A step whose change
//! dealt the teams again holds the arrangement from before it
//! ([`team_layout::settings_changed`](crate::team_layout::settings_changed)).
//! The steps are one owner's ([`Live::steps_of`]): another has none.
//!
//! # The SDK's own settings
//!
//! A game that plays teams ([`crate::GameSetup::teams`]) gets two settings
//! of the SDK's beside its own (`team_layout.rs`). They join the game's
//! schema ([`Joined`]), so everything above — values, staging, presets, the
//! director's start values, the commands and the menu — handles them by
//! the same code; only their words are the SDK's ([`Live::key`]). So are the
//! words of a game's own `scenery` setting: the themes are the SDK's.

use std::any::Any;
use std::fmt;

use kermis_lang::{Arg, Lang, Strings, Text};

use crate::answer::{Answer, Mark, typed};
use crate::games::COMMAND as GAMES;
use crate::own_modes::OwnModes;
use crate::scenery::SceneryChoice;
use crate::settings::{
    Applies, Change, DEFAULT_PRESET, Edit, Kind, Preset, Problem, Refusal, Session, Settings, Spec, Tier, Value,
    may_change, spec_of,
};
use crate::strings::{CORE_PREFIX, GAME_PREFIX};
use crate::talk::Command;
use crate::team_layout::{Layout, TEAMS, TeamSupport};
use crate::{Choice, PlayerId, tr};

/// The SDK's settings commands, by name: list, change one, pick a preset.
pub(crate) const SETTINGS: &str = "settings";
pub(crate) const SET: &str = "set";
pub(crate) const PRESET: &str = "preset";
/// [`PRESET`] under the name the room menu has for it.
pub(crate) const MODE: &str = "mode";
/// What follows [`MODE`] to take a mode by its code.
pub(crate) const CODE: &str = "code";
/// The SDK's command that opens the room menu.
pub(crate) const MENU: &str = "menu";

/// Longest chat line a listing packs: under the room's text limit (256
/// characters, `MAX_TEXT_CHARS` in `crates/room/src/limits.rs`), with room
/// to spare for a long last entry's cut.
const LINE: usize = 240;

/// The most changes Undo can take back; past it the oldest goes. Each is a
/// press, and whoever wants to go farther back than this picks a preset. A
/// step holds the overrides (at most one per setting, some fifty in spleef,
/// 40 bytes each) and, for a team change, a slot per player: under 5 KiB, so
/// all of them under 200 KiB a room. Recompute from those two.
const MAX_STEPS: usize = 32;

/// A game's settings struct, its type erased: what the SDK keeps.
pub(crate) trait AnySettings {
    fn specs(&self) -> &'static [Spec];
    fn get(&self, key: &str) -> Option<Value>;
    fn set(&mut self, key: &str, value: Value) -> bool;
    fn boxed(&self) -> Box<dyn AnySettings>;
    fn as_any(&self) -> &dyn Any;
}

impl<S: Settings> AnySettings for S {
    fn specs(&self) -> &'static [Spec] {
        S::SPECS
    }
    fn get(&self, key: &str) -> Option<Value> {
        Settings::get(self, key)
    }
    fn set(&mut self, key: &str, value: Value) -> bool {
        Settings::set(self, key, value)
    }
    fn boxed(&self) -> Box<dyn AnySettings> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A game's settings and the SDK's beside them, as one schema: the SDK's
/// values by key, every other key the game's. The values the game reads
/// ([`AnySettings::as_any`]) are its own struct's.
struct Joined {
    game: Box<dyn AnySettings>,
    sdk: Vec<(&'static str, Value)>,
    /// The game's specs, then the SDK's.
    specs: &'static [Spec],
}

impl AnySettings for Joined {
    fn specs(&self) -> &'static [Spec] {
        self.specs
    }
    fn get(&self, key: &str) -> Option<Value> {
        match self.sdk.iter().find(|(known, _)| *known == key) {
            Some(&(_, value)) => Some(value),
            None => self.game.get(key),
        }
    }
    fn set(&mut self, key: &str, value: Value) -> bool {
        let Some(at) = self.sdk.iter().position(|(known, _)| *known == key) else { return self.game.set(key, value) };
        // As the macro's `set`: a value of the setting's kind, here an
        // option it has.
        match spec_of(self.specs, key).map(|spec| spec.check(value)) {
            Some(Ok(value)) => {
                self.sdk[at].1 = value;
                true
            }
            _ => false,
        }
    }
    fn boxed(&self) -> Box<dyn AnySettings> {
        Box::new(Joined { game: self.game.boxed(), sdk: self.sdk.clone(), specs: self.specs })
    }
    fn as_any(&self) -> &dyn Any {
        self.game.as_any()
    }
}

/// The settings of a game that declared none of its own: an empty schema,
/// which the SDK's join if it plays teams.
#[derive(Default, Clone)]
pub(crate) struct NoSettings;

impl Settings for NoSettings {
    const SPECS: &'static [Spec] = &[];
    fn get(&self, _key: &str) -> Option<Value> {
        None
    }
    fn set(&mut self, _key: &str, _value: Value) -> bool {
        false
    }
}

/// A word of one of the SDK's own settings: `kermis.global.<rest>`, as a
/// game's is `kermis.game.<id>.<rest>`.
pub(crate) fn sdk_key(rest: &str) -> String {
    format!("{CORE_PREFIX}{rest}")
}

/// What a game declared with [`crate::GameSetup::settings`]: its schema
/// and defaults, and its presets.
pub struct SettingsSetup {
    defaults: Box<dyn AnySettings>,
    presets: Vec<Preset>,
}

impl SettingsSetup {
    pub(crate) fn new<S: Settings>() -> Self {
        Self { defaults: Box::new(S::default()), presets: Vec::new() }
    }

    /// The SDK's team settings for `teams` joined to the game's schema;
    /// the setup as it is for a game without team support. A team support
    /// the SDK does not take, or a setting of the game's under one of the
    /// SDK's keys, is why the room refuses to open.
    fn join(self, teams: &TeamSupport) -> Result<Self, String> {
        let sdk = teams.settings()?;
        if sdk.is_empty() {
            return Ok(self);
        }
        let game = self.defaults.specs();
        if let Some((spec, _)) = sdk.iter().find(|(spec, _)| spec_of(game, spec.key).is_some()) {
            return Err(format!("setting {}: the SDK's, for teams (GameSetup::teams)", spec.key));
        }
        let specs = game.iter().copied().chain(sdk.iter().map(|&(spec, _)| spec)).collect::<Vec<_>>();
        // Leaked once per room opened: a schema is handed out as `&'static`
        // (a menu page holds its setting), and it lives as long as the
        // room. A game's own schema is a constant; this one is two specs
        // longer.
        let specs: &'static [Spec] = Box::leak(specs.into_boxed_slice());
        let sdk = sdk.into_iter().map(|(spec, value)| (spec.key, value)).collect();
        Ok(Self { defaults: Box::new(Joined { game: self.defaults, sdk, specs }), presets: self.presets })
    }

    /// One more preset, listed after the others ([`DEFAULT_PRESET`], the
    /// defaults, always first). A second preset of the same id replaces
    /// the first.
    pub fn preset(&mut self, preset: Preset) -> &mut Self {
        self.presets.retain(|known| known.id() != preset.id());
        self.presets.push(preset);
        self
    }
}

/// A value the director hands over: typed, or as words the way a stored
/// row or a command line carries it ([`crate::Spec::parse`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    /// A value of the setting's kind.
    Value(Value),
    /// Words to read as one.
    Words(String),
}

impl From<Value> for Given {
    fn from(value: Value) -> Self {
        Given::Value(value)
    }
}

impl From<&str> for Given {
    fn from(words: &str) -> Self {
        Given::Words(words.to_string())
    }
}

impl From<String> for Given {
    fn from(words: String) -> Self {
        Given::Words(words)
    }
}

impl fmt::Display for Given {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Given::Value(value) => write!(f, "{value}"),
            Given::Words(words) => write!(f, "{words:?}"),
        }
    }
}

/// The settings a room starts its game with, as the director's `Start`
/// carries them: the preset by id and the version the home
/// stored, and the host's sparse overrides. The default is the game's
/// defaults in a private session: a standalone room.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StartSettings {
    /// The preset's id; `None` for [`DEFAULT_PRESET`].
    pub preset: Option<String>,
    /// The preset's version when the home stored it; `None` when unknown.
    pub version: Option<u32>,
    /// The host's overrides, by key, over the preset.
    pub overrides: Vec<(String, Given)>,
    /// Whose session it is.
    pub session: Session,
    /// The mode of the owner's that is played, by its code
    /// ([`crate::OwnMode`]): its values are among the overrides.
    pub mode: Option<String>,
}

impl StartSettings {
    /// The overrides that make `values` from the defaults, every key that
    /// differs: for a game's tests, and a room started with values in hand.
    pub fn values<S: Settings>(values: &S) -> Self {
        let defaults = S::default();
        let overrides = S::SPECS
            .iter()
            .filter_map(|spec| {
                let value = Settings::get(values, spec.key)?;
                (Settings::get(&defaults, spec.key) != Some(value)).then(|| (spec.key.to_string(), value.into()))
            })
            .collect();
        Self { overrides, ..Self::default() }
    }
}

/// A mode as it is played: a preset, by its place in [`Live`]'s list, or one
/// of the owner's that stands on it, by its code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Played {
    preset: usize,
    own: Option<String>,
}

/// A mode of the owner's, as the game's schema now has it.
struct Own {
    code: String,
    shown_code: String,
    name: String,
    preset: usize,
    /// Its values that are not the preset's.
    values: Vec<(&'static str, Value)>,
}

/// The owner's modes ([`OwnModes`]).
struct Owned {
    modes: Vec<Own>,
    most: usize,
    longest_name: usize,
}

/// What an undo step is about.
#[derive(Debug, Clone)]
pub(crate) enum Changed {
    /// A setting, from a value to another.
    Setting { spec: &'static Spec, from: Value, to: Value },
    /// The mode, from one to another: the same one when turning it on again
    /// dropped the host's changes.
    Mode { from: Played, to: Played },
}

/// One change, as Undo takes it back: see the module docs.
struct Step {
    changed: Changed,
    /// The host's overrides before it. The mode is the one played now, but
    /// for a step that changed it.
    overrides: Vec<(&'static str, Value)>,
    /// Who was on which team before it, if it dealt the teams again.
    layout: Option<Layout>,
}

/// A game's settings while the room runs: see the module docs.
pub(crate) struct Live {
    /// The game's id, for the derived keys.
    game: String,
    /// Whether the SDK's team settings are among the game's, whose words
    /// are the SDK's ([`Live::key`]).
    sdk: bool,
    /// What the game plays with now.
    values: Box<dyn AnySettings>,
    defaults: Box<dyn AnySettings>,
    /// [`DEFAULT_PRESET`] first.
    presets: Vec<Preset>,
    /// The owner's modes, where there is somebody to keep them.
    owned: Option<Owned>,
    /// The mode played.
    played: Played,
    /// The host's overrides over the preset, by key: what the director
    /// stores. An own mode's values are among them.
    overrides: Vec<(&'static str, Value)>,
    /// Changes waiting for their moment, by key, with that moment.
    pending: Vec<(&'static str, Value, Applies)>,
    session: Session,
    /// What Undo can take back, the last change last.
    steps: Vec<Step>,
    /// Whose changes the steps are ([`Live::steps_of`]).
    steps_owner: Option<PlayerId>,
    /// The team arrangement of a step taken back, until the layout has it
    /// ([`Live::take_returned`]).
    returned: Option<Layout>,
}

/// Whether an id may be part of a key: `[a-z0-9_]`, one character at
/// least.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

impl Live {
    /// The live settings of a game that declared `setup`, after the
    /// open-time checks: the game has an id; every key, option and preset
    /// id is `[a-z0-9_]` and the presets' ids distinct; every number's
    /// range is a range; every default is inside its range; every condition
    /// ([`crate::Spec::when`]) is on an advanced setting and names another
    /// setting's choice, one of its options, and a setting with no
    /// condition of its own; every preset value is one its key takes; every
    /// derived key has its English line (but for a game without a setting,
    /// which has not asked for any of this); no command of the game's takes
    /// the name of one the SDK adds. With `teams` declared, the SDK's team
    /// settings join the schema ([`SettingsSetup::join`]) before any of
    /// this, so the same checks hold for them, and `/team` is the SDK's
    /// too. The first problem, naming the key, is why the room refuses to
    /// open.
    pub(crate) fn open(
        id: Option<&str>,
        setup: SettingsSetup,
        teams: &TeamSupport,
        strings: &Strings,
        commands: &[Command],
    ) -> Result<Live, String> {
        let Some(id) = id else {
            return Err("the game declares settings or teams but no id (GameSetup::id)".to_string());
        };
        let SettingsSetup { defaults, presets: declared } = setup.join(teams)?;
        let specs = defaults.specs();
        for spec in specs {
            let key = spec.key;
            if !is_id(key) {
                return Err(format!("setting {key:?}: not [a-z0-9_]"));
            }
            match spec.kind {
                Kind::Int { min, max, step, .. } if min > max || step <= 0 => {
                    return Err(format!("setting {key}: range {min}..={max}, step {step}"));
                }
                Kind::Number { min, max, step, .. }
                    if !(min.is_finite() && max.is_finite() && min <= max && step.is_none_or(|s| s > 0.0)) =>
                {
                    return Err(format!("setting {key}: range {min}..={max}, step {step:?}"));
                }
                Kind::Choice { options } => {
                    if options.is_empty() {
                        return Err(format!("setting {key}: a choice of no options"));
                    }
                    for (at, option) in options.iter().enumerate() {
                        if !is_id(option) || options[..at].contains(option) {
                            return Err(format!("setting {key}: option {option:?} not [a-z0-9_], or twice"));
                        }
                    }
                }
                _ => {}
            }
            let default = defaults.get(key).ok_or_else(|| format!("setting {key}: no value"))?;
            if spec.check(default) != Ok(default) {
                return Err(format!("setting {key}: the default {default} is not one it takes ({:?})", spec.kind));
            }
            if let Some(when) = spec.when {
                let shown = format!("setting {key}: shown when {} is {}", when.key, when.option);
                let Some(on) = spec_of(specs, when.key) else {
                    return Err(format!("{shown}, but there is no setting {}", when.key));
                };
                match on.kind {
                    Kind::Choice { options } if options.contains(&when.option) => {}
                    _ => return Err(format!("{shown}, which is not one of its options ({:?})", on.kind)),
                }
                // One step only: a chain would hide a setting for a reason
                // the page it hides from does not show.
                if on.when.is_some() {
                    return Err(format!("{shown}, a setting with a condition of its own"));
                }
            }
        }
        let mut presets = vec![Preset::new(DEFAULT_PRESET, 1)];
        for preset in declared {
            let name = preset.id();
            if !is_id(name) {
                return Err(format!("preset {name:?}: not [a-z0-9_]"));
            }
            for &(key, value) in preset.values() {
                let spec = spec_of(specs, key).ok_or_else(|| format!("preset {name}: no setting {key}"))?;
                if spec.check(value) != Ok(value) {
                    return Err(format!("preset {name}: {key} = {value} is not one it takes ({:?})", spec.kind));
                }
            }
            match presets.iter().position(|known| known.id() == name) {
                Some(at) => presets[at] = preset,
                None => presets.push(preset),
            }
        }
        let has_settings = !specs.is_empty();
        let reserved: &[&str] = if has_settings { &[SETTINGS, SET, MODE, PRESET, MENU, GAMES] } else { &[MENU, GAMES] };
        for name in reserved {
            if commands.iter().any(|command| command.name == *name) {
                return Err(format!("command /{name} is the SDK's, for the room menu"));
            }
        }
        let team = crate::team_layout::COMMAND;
        if teams.is_declared() && commands.iter().any(|command| command.name == team) {
            return Err(format!("command /{team} is the SDK's, for teams (GameSetup::teams)"));
        }
        let values = defaults.boxed();
        let live = Live {
            game: id.to_string(),
            sdk: teams.is_declared(),
            values,
            defaults,
            presets,
            owned: None,
            played: Played::default(),
            overrides: Vec::new(),
            pending: Vec::new(),
            session: Session::Private,
            steps: Vec::new(),
            steps_owner: None,
            returned: None,
        };
        if has_settings && let Some(key) = live.derived_keys().into_iter().find(|key| !strings.has(Lang::En, key)) {
            return Err(format!("lang/en.json has no {key}"));
        }
        Ok(live)
    }

    /// Whether there is a setting at all, the SDK's own included: see the
    /// module docs.
    pub(crate) fn has_settings(&self) -> bool {
        !self.specs().is_empty()
    }

    /// The SDK's commands for the settings, to declare beside the game's:
    /// `/menu` alone where there are none.
    pub(crate) fn commands(&self) -> Vec<Command> {
        let command = |name: &str, description| Command {
            name: name.to_string(),
            description,
            perm: Default::default(),
            choices: Vec::new(),
        };
        let menu = command(MENU, tr!("kermis.global.command.menu"));
        if !self.has_settings() {
            return vec![menu];
        }
        let presets: Vec<String> = self.presets.iter().map(|preset| preset.id().to_string()).collect();
        vec![
            command(SETTINGS, tr!("kermis.global.command.settings")),
            command(SET, tr!("kermis.global.command.set")),
            // The presets' ids, which `/mode <id>` takes, offered on Tab.
            Command { choices: presets.clone(), ..command(MODE, tr!("kermis.global.command.preset")) },
            Command { choices: presets, ..command(PRESET, tr!("kermis.global.command.preset")) },
            menu,
        ]
    }

    /// Every key the SDK derives from the game's declarations (the module
    /// docs of `settings.rs` list them), in the schema's order: the title
    /// alone where there is no setting, whose preset nobody sees.
    pub(crate) fn derived_keys(&self) -> Vec<String> {
        let mut keys = vec![self.key("title")];
        if !self.has_settings() {
            return keys;
        }
        for spec in self.specs() {
            keys.push(self.key(&format!("setting.{}", spec.key)));
            keys.push(self.key(&format!("setting.{}.doc", spec.key)));
            if let Kind::Choice { options } = spec.kind {
                keys.extend(options.iter().map(|option| self.key(&format!("choice.{}.{option}", spec.key))));
            }
        }
        keys.extend(self.presets.iter().map(|preset| self.key(&format!("preset.{}", preset.id()))));
        keys
    }

    /// The keys of the options' doc lines
    /// (`kermis.game.<id>.choice.<key>.<option>.doc`), which a game may
    /// leave unwritten: the Help page omits an option without one, so
    /// [`Live::derived_keys`] does not require them.
    pub(crate) fn option_doc_keys(&self) -> Vec<String> {
        let mut keys = Vec::new();
        for spec in self.specs() {
            if let Kind::Choice { options } = spec.kind {
                keys.extend(options.iter().map(|option| self.key(&format!("choice.{}.{option}.doc", spec.key))));
            }
        }
        keys
    }

    /// The values the game plays with.
    pub(crate) fn values(&self) -> &dyn Any {
        self.values.as_any()
    }

    /// The value a setting has now, the SDK's own included; `None` for a
    /// key the schema has not.
    pub(crate) fn value(&self, key: &str) -> Option<Value> {
        self.values.get(key)
    }

    /// The value a setting will have once what waits applies: the staged
    /// one if any, else the value now; `None` for a key the schema has not.
    pub(crate) fn upcoming(&self, key: &str) -> Option<Value> {
        match self.pending.iter().find(|(known, ..)| *known == key) {
            Some(&(_, value, _)) => Some(value),
            None => self.values.get(key),
        }
    }

    /// The values the next game starts with: what plays now with every
    /// change that waits applied, as a game starts ([`Live::apply`]). A
    /// copy, for the pre-start check (`check.rs`); read through
    /// [`AnySettings::as_any`], the game's own struct.
    pub(crate) fn upcoming_values(&self) -> Box<dyn AnySettings> {
        let mut values = self.values.boxed();
        for &(key, value, _) in &self.pending {
            values.set(key, value);
        }
        values
    }

    fn specs(&self) -> &'static [Spec] {
        self.defaults.specs()
    }

    /// The value a setting shows: the one waiting for its moment if one
    /// is, else the one the game plays with.
    fn current(&self, key: &str) -> Value {
        match self.pending.iter().find(|(known, ..)| *known == key) {
            Some(&(_, value, _)) => value,
            None => self.values.get(key).expect("every key has a value"),
        }
    }

    /// Whether a setting is listed: it has no condition, or its choice
    /// shows the option now ([`Live::current`], so a mode just picked lists
    /// its numbers at once, before it applies). Presentation only: a hidden
    /// setting still takes `/set`, and [`may_change`] alone says who may.
    fn shown(&self, spec: &Spec) -> bool {
        self.shown_under(spec, &[])
    }

    /// [`Live::shown`] once `chosen` are taken: the condition's choice is read
    /// from them when it is among them, else from [`Live::current`]. A dialog
    /// answers with a flipped mode and the number it hides together
    /// (`settings_menu.rs`, `take`).
    pub(crate) fn shown_under(&self, spec: &Spec, chosen: &[(&'static str, Value)]) -> bool {
        spec.when.is_none_or(|when| {
            let shown = chosen.iter().find(|(key, _)| *key == when.key).map_or_else(|| self.current(when.key), |c| c.1);
            shown == Value::Choice(when.option)
        })
    }

    /// The advanced settings listed now ([`Live::shown`]), in the schema's
    /// order: what the menu's All settings page and `/settings advanced`
    /// list.
    fn advanced(&self) -> impl Iterator<Item = &'static Spec> + '_ {
        self.specs().iter().filter(|spec| spec.tier == Tier::Advanced && self.shown(spec))
    }

    /// The key of a word the SDK derives from the schema (`settings.rs`,
    /// Words): `rest` is what follows the game's prefix (`setting.<key>`,
    /// `choice.<key>.<option>`, `title`, …). A label, doc or option of a
    /// setting with the SDK's words is the SDK's, [`sdk_key`]; everything
    /// else the game's.
    fn key(&self, rest: &str) -> String {
        let setting = rest.strip_prefix("setting.").or_else(|| rest.strip_prefix("choice."));
        let key = setting.map(|setting| setting.split('.').next().unwrap_or(setting));
        if key.is_some_and(|key| self.sdk_words(key)) {
            sdk_key(rest)
        } else {
            format!("{GAME_PREFIX}{}.{rest}", self.game)
        }
    }

    /// Whether the words of the setting `key` are the SDK's: its own team
    /// settings, if the game has them, and a game's `scenery` that picks a
    /// [`SceneryChoice`]. One of that name with options of its own is the
    /// game's.
    fn sdk_words(&self, key: &str) -> bool {
        let picks_scenery =
            |spec: &Spec| matches!(spec.kind, Kind::Choice { options } if options == SceneryChoice::IDS);
        self.sdk && crate::team_layout::KEYS.contains(&key)
            || key == crate::scenery::SETTING && spec_of(self.specs(), key).is_some_and(picks_scenery)
    }

    /// The defaults with the preset's values over them.
    fn base(&self, preset: usize) -> Box<dyn AnySettings> {
        let mut base = self.defaults.boxed();
        for &(key, value) in self.presets[preset].values() {
            base.set(key, value);
        }
        base
    }

    /// The preset and the overrides over it with a mode's values in, whole.
    fn target(&self, preset: usize, overrides: &[(&'static str, Value)]) -> Box<dyn AnySettings> {
        let mut target = self.base(preset);
        for &(key, value) in overrides {
            target.set(key, value);
        }
        target
    }

    /// Stored settings as the game now takes them: the preset, the overrides
    /// over it, and a line for each thing that is not as it was stored.
    fn resolve(&self, start: &StartSettings, session: Session) -> (usize, Vec<(&'static str, Value)>, Vec<String>) {
        let mut notes = Vec::new();
        let names = || self.presets.iter().map(Preset::id).collect::<Vec<_>>().join(", ");
        let preset = match &start.preset {
            None => 0,
            Some(id) => self.presets.iter().position(|preset| preset.id() == id).unwrap_or_else(|| {
                notes.push(format!("no preset {id:?} (the game has {}); its defaults", names()));
                0
            }),
        };
        let chosen = &self.presets[preset];
        match start.version {
            Some(stored) if start.preset.is_some() && stored < chosen.version() => notes.push(format!(
                "preset {} is version {} now, the home stored {stored}: the overrides stay on top of it",
                chosen.id(),
                chosen.version()
            )),
            Some(stored) if start.preset.is_some() && stored > chosen.version() => notes.push(format!(
                "the home stored version {stored} of preset {}, newer than the game's {}: played as the game has it",
                chosen.id(),
                chosen.version()
            )),
            _ => {}
        }
        let locked = chosen.is_locked();
        let mut overrides: Vec<(&'static str, Value)> = Vec::new();
        if session == Session::Public && locked && !start.overrides.is_empty() {
            notes.push(format!("preset {} is locked: {} overrides dropped", chosen.id(), start.overrides.len()));
        } else {
            for (key, given) in &start.overrides {
                let Some(spec) = spec_of(self.specs(), key) else {
                    notes.push(format!("no setting {key:?}; dropped"));
                    continue;
                };
                if let Err(refusal) = may_change(Change::Setting(spec.edit), session, locked, true) {
                    notes.push(format!("{key} = {given}: {refusal:?} in this session; dropped"));
                    continue;
                }
                let checked = match given {
                    Given::Value(value) => spec.check(*value),
                    Given::Words(words) => spec.parse(words),
                };
                let value = match checked {
                    Ok(value) => value,
                    Err(Problem::OutOfRange(nearest)) => {
                        notes.push(format!("{key} = {given}: outside its range; clamped to {nearest}"));
                        nearest
                    }
                    Err(problem) => {
                        notes.push(format!("{key} = {given}: {problem:?}; dropped"));
                        continue;
                    }
                };
                overrides.retain(|(known, _)| *known != spec.key);
                overrides.push((spec.key, value));
            }
        }
        (preset, overrides, notes)
    }

    /// Take the director's start values: see [`crate::Game::configure`].
    /// `running`: a game is on, so every change waits for the next one.
    pub(crate) fn configure(&mut self, start: &StartSettings, running: bool) -> Vec<String> {
        let (preset, overrides, mut notes) = self.resolve(start, start.session);
        let own = start.mode.clone().filter(|code| self.own(code).is_some());
        if own.is_none() && start.mode.is_some() {
            notes.push("the owner has no such mode as was played; its values are the host's changes".to_string());
        }
        let target = self.target(preset, &overrides);
        (self.played, self.overrides, self.session) = (Played { preset, own }, overrides, start.session);
        self.pending.clear();
        // Nobody's change: there is nothing of the host's to go back to.
        self.steps.clear();
        if running {
            for spec in self.specs() {
                let value = target.get(spec.key).expect("every key has a value");
                self.stage(spec, value, Applies::NextGame);
            }
        } else {
            self.values = target;
        }
        notes
    }

    /// The preset and the host's overrides over it, in the schema's order:
    /// see [`crate::Game::start_settings`].
    pub(crate) fn start_settings(&self) -> StartSettings {
        let preset = &self.presets[self.played.preset];
        // `overrides` is in the order the host made them, which a change
        // made twice moves about.
        let of = |spec: &Spec| self.overrides.iter().find(|(key, _)| *key == spec.key);
        StartSettings {
            preset: Some(preset.id().to_string()),
            version: Some(preset.version()),
            overrides: self
                .specs()
                .iter()
                .filter_map(of)
                .map(|&(key, value)| (key.to_string(), value.into()))
                .collect(),
            session: self.session,
            mode: self.played.own.clone(),
        }
    }

    // --- The owner's modes -----------------------------------------------------

    /// Take the owner's modes: see [`crate::Game::set_own_modes`]. One that is
    /// gone is played no more: its values stay, as changes by hand.
    pub(crate) fn set_own_modes(&mut self, told: Option<OwnModes>) -> Vec<String> {
        let mut notes = Vec::new();
        self.owned = told.map(|OwnModes { modes, most, longest_name }| {
            let own = |mode: crate::own_modes::OwnMode| {
                // That its preset moved on is what a mode wants, and no news.
                let settings = StartSettings { version: None, ..mode.settings };
                let (preset, mut values, said) = self.resolve(&settings, self.session);
                notes.extend(said.into_iter().map(|note| format!("mode {}: {note}", mode.code)));
                let base = self.base(preset);
                values.retain(|&(key, value)| base.get(key) != Some(value));
                Own { code: mode.code, shown_code: mode.shown_code, name: mode.name, preset, values }
            };
            Owned { modes: modes.into_iter().map(own).collect(), most, longest_name }
        });
        let owned = self.owned.as_ref().map_or(&[][..], |owned| &owned.modes);
        let forget = |played: &mut Played| {
            if played.own.as_deref().is_some_and(|code| owned.iter().all(|own| own.code != code)) {
                played.own = None;
            }
        };
        forget(&mut self.played);
        for step in &mut self.steps {
            if let Changed::Mode { from, to } = &mut step.changed {
                forget(from);
                forget(to);
            }
        }
        notes
    }

    /// The owner's modes; none where nobody keeps them.
    fn own_modes(&self) -> &[Own] {
        self.owned.as_ref().map_or(&[], |owned| &owned.modes)
    }

    fn own(&self, code: &str) -> Option<&Own> {
        self.own_modes().iter().find(|own| own.code == code)
    }

    /// The own mode played, if one is.
    fn playing(&self) -> Option<&Own> {
        self.own(self.played.own.as_deref()?)
    }

    /// How many settings `overrides` give another value than `mode` has as it
    /// was saved.
    fn differ(&self, mode: &Played, overrides: &[(&'static str, Value)]) -> usize {
        let saved = match mode.own.as_deref().and_then(|code| self.own(code)) {
            Some(own) => self.target(own.preset, &own.values),
            None => self.base(mode.preset),
        };
        let target = self.target(mode.preset, overrides);
        self.specs().iter().filter(|spec| target.get(spec.key) != saved.get(spec.key)).count()
    }

    /// How many settings the host has changed from the mode played.
    fn by_hand(&self) -> usize {
        self.differ(&self.played, &self.overrides)
    }

    /// The settings played are this mode of the owner's now, as it was just
    /// made of them: no change, and no step. Nothing if they are others by now.
    pub(crate) fn now_plays(&mut self, code: &str) {
        let Some(own) = self.own(code) else { return };
        let played = Played { preset: own.preset, own: Some(own.code.clone()) };
        if played.preset != self.played.preset || self.differ(&played, &self.overrides) > 0 {
            return;
        }
        let last = self.steps.iter_mut().rev().find_map(|step| match &mut step.changed {
            Changed::Mode { to, .. } => Some(to),
            Changed::Setting { .. } => None,
        });
        if let Some(to) = last {
            to.clone_from(&played);
        }
        self.played = played;
    }

    /// The code in `/mode code <code>`, unless a mode has that for a name;
    /// empty with none given.
    pub(crate) fn code_typed<'a>(&self, name: &str, args: &'a str) -> Option<&'a str> {
        let args = args.trim();
        let (word, code) = args.split_once(char::is_whitespace).unwrap_or((args, ""));
        let asks = [MODE, PRESET].contains(&name) && word.eq_ignore_ascii_case(CODE) && self.named(args).is_none();
        asks.then(|| code.trim())
    }

    /// The mode `/mode` means by these words: a preset by its id, or one of
    /// the owner's by its name.
    fn named(&self, words: &str) -> Option<Played> {
        if let Some(preset) = self.presets.iter().position(|preset| preset.id() == words) {
            return Some(Played { preset, own: None });
        }
        let folded = |name: &str| name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let words = folded(words);
        self.own_modes().iter().find(|own| folded(&own.name) == words).map(Own::played)
    }

    /// A mode's name. An own one's is a player's words, and no key.
    fn mode_name(&self, mode: &Played) -> Text {
        match mode.own.as_deref().and_then(|code| self.own(code)) {
            Some(own) => Text::plain(own.name.clone()),
            None => self.label(&format!("preset.{}", self.presets[mode.preset].id())),
        }
    }

    /// The presets, the defaults first, each with its name.
    pub(crate) fn presets(&self) -> Vec<(&'static str, u32, Text)> {
        let name = |preset: &Preset| self.label(&format!("preset.{}", preset.id()));
        self.presets.iter().map(|preset| (preset.id(), preset.version(), name(preset))).collect()
    }

    /// Stage a value for a key, to apply when `applies` says (at once for
    /// [`Applies::Now`]); a value the key has already waits for nothing.
    fn stage(&mut self, spec: &Spec, value: Value, applies: Applies) {
        self.pending.retain(|(key, ..)| *key != spec.key);
        if applies == Applies::Now {
            self.values.set(spec.key, value);
        } else if self.values.get(spec.key) != Some(value) {
            self.pending.push((spec.key, value, applies));
        }
    }

    /// Apply what waits for a round ([`Applies::NextRound`]), or with
    /// `new_game` everything that waits. Whether anything did: an open
    /// menu shows it then.
    pub(crate) fn apply(&mut self, new_game: bool) -> bool {
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|&(_, _, applies)| new_game || applies == Applies::NextRound);
        self.pending = later;
        let applied = !now.is_empty();
        for (key, value, _) in now {
            self.values.set(key, value);
        }
        applied
    }

    // --- Undo ------------------------------------------------------------------

    /// The steps are `owner`'s from now on: another's go with them, since
    /// nobody should undo what they did not do. Asked before anything reads
    /// or records a step.
    pub(crate) fn steps_of(&mut self, owner: Option<PlayerId>) {
        if self.steps_owner != owner {
            self.steps_owner = owner;
            self.steps.clear();
        }
    }

    /// Record a change made from `overrides`: see the module docs.
    fn record(&mut self, changed: Changed, overrides: Vec<(&'static str, Value)>) {
        if let &Changed::Setting { spec, to: now, .. } = &changed
            && let Some(Step { changed: Changed::Setting { spec: last, from, to }, .. }) = self.steps.last_mut()
            && last.key == spec.key
        {
            *to = now;
            // Back where it began: no change. The teams are as they were too,
            // unless a game was played with the others since: then this is a
            // new count like any.
            if *from == now {
                let step = self.steps.pop();
                if self.values.get(spec.key) == Some(now) {
                    self.returned = step.and_then(|step| step.layout);
                }
            }
            return;
        }
        if self.steps.len() == MAX_STEPS {
            self.steps.remove(0);
        }
        self.steps.push(Step { changed, overrides, layout: None });
    }

    /// The teams were dealt again for the change just made: its step keeps
    /// who was where before. One that has an arrangement already keeps it,
    /// the one from before the first of its changes.
    pub(crate) fn keep_layout(&mut self, layout: Layout) {
        let deals = |step: &&mut Step| match step.changed {
            Changed::Setting { spec, .. } => spec.key == TEAMS,
            Changed::Mode { .. } => true,
        };
        if let Some(step) = self.steps.iter_mut().rev().find(deals) {
            step.layout.get_or_insert(layout);
        }
    }

    /// The team arrangement a step taken back gives back, once.
    pub(crate) fn take_returned(&mut self) -> Option<Layout> {
        self.returned.take()
    }

    /// The change Undo would take back, if there is one and `is_host` may:
    /// as the change itself ([`may_change`]).
    fn undoable(&self, is_host: bool) -> Option<&Step> {
        self.steps.last().filter(|step| match step.changed {
            Changed::Setting { spec, .. } => self.may_set(spec, is_host).is_ok(),
            Changed::Mode { .. } => self.may_pick(is_host).is_ok(),
        })
    }

    /// Take the last change back, if [`Live::undoable`]: the mode and the
    /// overrides from before it, each value that differs staged until it
    /// applies. What it was about.
    pub(crate) fn undo(&mut self, is_host: bool) -> Option<Changed> {
        self.undoable(is_host)?;
        let Step { changed, overrides, layout } = self.steps.pop()?;
        if let Changed::Mode { from, .. } = &changed {
            self.played = from.clone();
        }
        let target = self.target(self.played.preset, &overrides);
        (self.overrides, self.returned) = (overrides, layout);
        for spec in self.specs() {
            let value = target.get(spec.key).expect("every key has a value");
            // One that already shows it keeps the moment it waits for.
            if value != self.current(spec.key) {
                self.stage(spec, value, spec.applies);
            }
        }
        Some(changed)
    }

    // --- The commands ----------------------------------------------------------

    /// Answer one of the SDK's settings commands ([`SETTINGS`], [`SET`],
    /// [`MODE`] or [`PRESET`]), in `lang`. `is_host`: whether the player hosts
    /// the session.
    pub(crate) fn command(&mut self, strings: &Strings, lang: Lang, is_host: bool, name: &str, args: &str) -> Answer {
        let one = |(mark, text): (Mark, Text)| Answer::new(mark, [strings.line(lang, &text)]);
        let args = args.trim();
        match name {
            SETTINGS => self.listing(strings, lang, args),
            SET => {
                let (key, words) = args.split_once(char::is_whitespace).unwrap_or((args, ""));
                if key.is_empty() || words.trim().is_empty() {
                    return one((Mark::Info, tr!("kermis.global.settings.usage")));
                }
                one(self.set(strings, lang, is_host, key, words.trim()))
            }
            _ if args.is_empty() => self.modes_listed(strings, lang),
            _ => one(outcome(match self.named(args) {
                Some(mode) => self.play(is_host, mode),
                None => self.unknown_mode(is_host, args),
            })),
        }
    }

    /// `/settings`, `/settings advanced` or `/settings <key>`.
    fn listing(&self, strings: &Strings, lang: Lang, args: &str) -> Answer {
        let say = |text: &Text| strings.text(lang, text);
        if args.is_empty() {
            let preset = self.mode_name(&self.played);
            let mut lines =
                vec![say(&tr!("kermis.global.settings.title", game = self.label("title"), preset = preset))];
            let basic = self.specs().iter().filter(|spec| spec.tier == Tier::Basic && self.shown(spec));
            lines.extend(pack(basic.map(|spec| say(&self.entry(spec))).collect()));
            let advanced = self.advanced().count();
            if advanced > 0 {
                lines.push(say(&tr!("kermis.global.settings.more", count = advanced)));
            }
            return Answer::new(Mark::Info, lines);
        }
        if args.eq_ignore_ascii_case("advanced") {
            let mut lines = vec![say(&tr!("kermis.global.settings.advanced"))];
            lines.extend(pack(self.advanced().map(|spec| say(&self.entry(spec))).collect()));
            return Answer::new(Mark::Info, lines);
        }
        let Some(spec) = spec_of(self.specs(), args) else {
            return Answer::new(Mark::No, [say(&tr!("kermis.global.settings.no_key", key = typed(args)))]);
        };
        let mut rules = vec![say(&self.takes(spec, strings, lang))];
        rules.push(say(&match spec.applies {
            Applies::Now => tr!("kermis.global.settings.when.now"),
            Applies::NextRound => tr!("kermis.global.settings.when.next_round"),
            Applies::NextGame => tr!("kermis.global.settings.when.next_game"),
        }));
        if spec.edit == Edit::Fixed {
            rules.push(say(&tr!("kermis.global.settings.fixed")));
        }
        let doc = say(&self.label(&format!("setting.{}.doc", spec.key)));
        Answer::new(Mark::Info, [say(&self.entry(spec)), doc, rules.join(" ")])
    }

    /// `/set <key> <words>`: the answer.
    fn set(&mut self, strings: &Strings, lang: Lang, is_host: bool, key: &str, words: &str) -> (Mark, Text) {
        let Some(spec) = spec_of(self.specs(), key) else {
            return (Mark::No, tr!("kermis.global.settings.no_key", key = typed(key)));
        };
        let read = |live: &Self| live.read(spec, strings, lang, words).map_err(|problem| (problem, words.to_string()));
        outcome(self.change(spec, is_host, strings, lang, read))
    }

    /// Whether `is_host` may change `spec` in this session: [`may_change`]
    /// with the session's own facts.
    fn may_set(&self, spec: &Spec, is_host: bool) -> Result<(), Refusal> {
        may_change(Change::Setting(spec.edit), self.session, self.presets[self.played.preset].is_locked(), is_host)
    }

    /// Whether `is_host` may play another preset in this session.
    fn may_pick(&self, is_host: bool) -> Result<(), Refusal> {
        may_change(Change::Preset, self.session, self.presets[self.played.preset].is_locked(), is_host)
    }

    /// Change one setting, for the commands and the menu alike: refused
    /// unless [`may_change`] lets the player; then `value` reads what they
    /// gave (as a problem with the words it read, if it is none the setting
    /// takes); then the host's override is kept and the value staged until
    /// it applies. A step for Undo, if it changes what shows. `Ok` is the
    /// answer saying when; `Err` why nothing changed, in words.
    pub(crate) fn change(
        &mut self,
        spec: &'static Spec,
        is_host: bool,
        strings: &Strings,
        lang: Lang,
        value: impl FnOnce(&Self) -> Result<Value, (Problem, String)>,
    ) -> Result<Text, Text> {
        let label = self.label(&format!("setting.{}", spec.key));
        if let Err(refusal) = self.may_set(spec, is_host) {
            return Err(refused(refusal, label));
        }
        let value = match value(self) {
            Ok(value) => value,
            Err((problem, words)) => return Err(self.problem(spec, problem, label, strings, lang, &words)),
        };
        let (from, before) = (self.current(spec.key), self.overrides.clone());
        self.overrides.retain(|(known, _)| *known != spec.key);
        if self.base(self.played.preset).get(spec.key) != Some(value) {
            self.overrides.push((spec.key, value));
        }
        self.stage(spec, value, spec.applies);
        if value != from {
            self.record(Changed::Setting { spec, from, to: value }, before);
        }
        let shown = self.value_text(spec, value);
        Ok(match spec.applies {
            Applies::Now => tr!("kermis.global.settings.set_now", label = label, value = shown),
            Applies::NextRound => tr!("kermis.global.settings.set_next_round", label = label, value = shown),
            Applies::NextGame => tr!("kermis.global.settings.set_next_game", label = label, value = shown),
        })
    }

    /// Play a mode, for the commands and the menu alike: refused unless
    /// [`may_change`] lets the player; the host's changes dropped, and every
    /// setting staged to the mode's value, each until it applies; a step for
    /// Undo. `Ok` is the answer; `Err` why nothing changed.
    pub(crate) fn play(&mut self, is_host: bool, mode: Played) -> Result<Text, Text> {
        if let Err(refusal) = self.may_pick(is_host) {
            return Err(refused(refusal, self.mode_name(&self.played)));
        }
        let own = mode.own.as_deref().and_then(|code| self.own(code));
        let values = own.map(|own| own.values.clone()).unwrap_or_default();
        let changes = mode != self.played || self.by_hand() > 0;
        let target = self.target(mode.preset, &values);
        let from = std::mem::replace(&mut self.played, mode.clone());
        let before = std::mem::replace(&mut self.overrides, values);
        if changes {
            self.record(Changed::Mode { from, to: mode }, before);
        }
        for spec in self.specs() {
            self.stage(spec, target.get(spec.key).expect("every key has a value"), spec.applies);
        }
        Ok(tr!("kermis.global.settings.preset_picked", preset = self.mode_name(&self.played)))
    }

    /// Why words that name no mode play none: first of all because of who
    /// typed them.
    fn unknown_mode(&self, is_host: bool, words: &str) -> Result<Text, Text> {
        self.may_pick(is_host).map_err(|refusal| refused(refusal, self.mode_name(&self.played)))?;
        Err(tr!("kermis.global.settings.no_preset", id = typed(words)))
    }

    /// `/mode` alone: every mode there is, and the one played.
    fn modes_listed(&self, strings: &Strings, lang: Lang) -> Answer {
        let say = |text: &Text| strings.text(lang, text);
        let entry = |preset: &Preset| {
            let label = self.label(&format!("preset.{}", preset.id()));
            say(&tr!("kermis.global.settings.preset_entry", label = label, id = preset.id()))
        };
        let presets = self.presets.iter().map(entry).collect::<Vec<_>>().join(", ");
        let now = self.mode_name(&self.played);
        let mut lines = vec![say(&tr!("kermis.global.settings.presets", presets = presets, preset = now))];
        if !self.own_modes().is_empty() {
            lines.push(say(&tr!("kermis.global.settings.own_modes")));
            lines.extend(pack(self.own_modes().iter().map(|own| own.name.clone()).collect()));
        }
        Answer::new(Mark::Info, lines)
    }

    /// The words a player typed as a value: the words they see for an
    /// option or for on and off, in their language, else as
    /// [`Spec::parse`] reads them.
    fn read(&self, spec: &Spec, strings: &Strings, lang: Lang, words: &str) -> Result<Value, Problem> {
        let folded = words.to_lowercase();
        let seen = |text: &Text| strings.text(lang, text).trim_end_matches('.').to_lowercase();
        let candidates: Vec<Value> = match spec.kind {
            Kind::Toggle => vec![Value::Toggle(true), Value::Toggle(false)],
            Kind::Choice { options } => options.iter().map(|id| Value::Choice(id)).collect(),
            _ => Vec::new(),
        };
        match candidates.into_iter().find(|&value| seen(&self.value_text(spec, value)) == folded) {
            Some(value) => spec.check(value),
            None => spec.parse(words),
        }
    }

    /// Why a value was refused, in words.
    fn problem(&self, spec: &Spec, problem: Problem, label: Text, strings: &Strings, lang: Lang, words: &str) -> Text {
        match (problem, spec.kind) {
            (Problem::OutOfRange(_), _) => {
                let (min, max) = self.bounds(spec);
                tr!("kermis.global.settings.out_of_range", label = label, min = min, max = max)
            }
            (Problem::NotWhole, _) => tr!("kermis.global.settings.not_whole", label = label),
            (_, Kind::Toggle) => tr!("kermis.global.settings.not_on_off", label = label),
            (_, Kind::Choice { .. }) => {
                tr!("kermis.global.settings.no_option", label = label, options = self.options(spec, strings, lang))
            }
            _ => tr!("kermis.global.settings.not_a_number", value = typed(words)),
        }
    }

    /// "From 1 to 10", or the options, in words.
    fn takes(&self, spec: &Spec, strings: &Strings, lang: Lang) -> Text {
        match spec.kind {
            Kind::Int { .. } | Kind::Number { .. } => {
                let (min, max) = self.bounds(spec);
                tr!("kermis.global.settings.takes_range", min = min, max = max)
            }
            _ => tr!("kermis.global.settings.takes_options", options = self.options(spec, strings, lang)),
        }
    }

    /// A number setting's bounds, in words with its unit.
    fn bounds(&self, spec: &Spec) -> (Text, Text) {
        match spec.kind {
            Kind::Int { min, max, .. } => {
                (self.value_text(spec, Value::Int(min)), self.value_text(spec, Value::Int(max)))
            }
            Kind::Number { min, max, .. } => {
                (self.value_text(spec, Value::Number(min)), self.value_text(spec, Value::Number(max)))
            }
            _ => (Text::default(), Text::default()),
        }
    }

    /// Every value a toggle or a choice takes, in words, one list.
    fn options(&self, spec: &Spec, strings: &Strings, lang: Lang) -> String {
        let values: Vec<Value> = match spec.kind {
            Kind::Toggle => vec![Value::Toggle(true), Value::Toggle(false)],
            Kind::Choice { options } => options.iter().map(|id| Value::Choice(id)).collect(),
            _ => Vec::new(),
        };
        values.into_iter().map(|value| strings.text(lang, &self.value_text(spec, value))).collect::<Vec<_>>().join(", ")
    }

    /// One setting as `/settings` lists it: its label, key and value, and
    /// the value waiting, if one is.
    fn entry(&self, spec: &Spec) -> Text {
        let label = self.label(&format!("setting.{}", spec.key));
        let value = self.value_text(spec, self.values.get(spec.key).expect("every key has a value"));
        match self.pending.iter().find(|(key, ..)| *key == spec.key) {
            Some(&(_, next, _)) => {
                let next = self.value_text(spec, next);
                tr!("kermis.global.settings.entry_pending", label = label, key = spec.key, value = value, next = next)
            }
            None => tr!("kermis.global.settings.entry", label = label, key = spec.key, value = value),
        }
    }

    /// A value in words: on or off, the number with its unit, the option's
    /// label.
    fn value_text(&self, spec: &Spec, value: Value) -> Text {
        let unit = match spec.kind {
            Kind::Int { unit, .. } | Kind::Number { unit, .. } => unit,
            _ => None,
        };
        let number = |count: Arg| match unit {
            Some(unit) => unit.text(count),
            None => Text::plain(match count {
                Arg::Int(number) => number.to_string(),
                Arg::Num(number) => number.to_string(),
                _ => String::new(),
            }),
        };
        match value {
            Value::Toggle(true) => tr!("kermis.global.room.on"),
            Value::Toggle(false) => tr!("kermis.global.room.off"),
            Value::Int(whole) => number(Arg::Int(whole)),
            Value::Number(fraction) => number(Arg::Num(fraction)),
            Value::Choice(id) => self.label(&format!("choice.{}.{id}", spec.key)),
        }
    }

    /// One of the game's derived keys as a text.
    fn label(&self, rest: &str) -> Text {
        Text::derived(self.key(rest))
    }
}

impl Own {
    fn played(&self) -> Played {
        Played { preset: self.preset, own: Some(self.code.clone()) }
    }
}

#[path = "settings_menu.rs"]
pub(crate) mod menu;

/// A refusal in words.
fn refused(refusal: Refusal, label: Text) -> Text {
    match refusal {
        Refusal::NotHost => tr!("kermis.global.settings.refused.not_host"),
        Refusal::Fixed => tr!("kermis.global.settings.refused.fixed", label = label),
        Refusal::Locked => tr!("kermis.global.settings.refused.locked"),
        Refusal::PresetIsTheSessions => tr!("kermis.global.settings.refused.preset"),
    }
}

/// What a change came to, as it is answered in chat.
fn outcome(answer: Result<Text, Text>) -> (Mark, Text) {
    match answer {
        Ok(done) => (Mark::Done, done),
        Err(why) => (Mark::No, why),
    }
}

/// Entries packed into as few lines as fit [`LINE`], `; ` between two.
fn pack(entries: Vec<String>) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for entry in entries {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 2 + entry.chars().count() <= LINE => {
                line.push_str("; ");
                line.push_str(&entry);
            }
            _ => lines.push(entry),
        }
    }
    lines
}
