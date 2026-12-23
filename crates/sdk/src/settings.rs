//! A game's settings as a schema: what a game declares with
//! [`settings!`](crate::settings) and [`Preset`]s, and the rules the SDK
//! keeps for it (`docs/settings-shapes.md`).
//!
//! A game only declares. It writes its settings as one struct, each field
//! with its type, default, range, when a change applies, its tier and who
//! may change it:
//!
//! ```
//! use kermis_sdk::{choice, settings};
//!
//! choice! {
//!     /// How the floor shrinks.
//!     pub enum Shrink {
//!         Erosion = "erosion",
//!         Zone = "zone",
//!         Off = "off",
//!     }
//! }
//!
//! settings! {
//!     /// What the game lets a host change.
//!     pub struct MySettings {
//!         /// Lives each player starts with.
//!         lives: u32 = 3, range 1..=10, applies NextGame, basic;
//!         shrink: Shrink = Shrink::Erosion, applies NextRound, basic;
//!         warning: f64 = 2.0, range 0.05..=30.0, step 0.05, unit Seconds, applies NextRound, advanced, fixed;
//!         practice: bool = false, applies Now, basic;
//!         /// Only the zone reads it, so the menu lists it only then.
//!         zone_speed: f64 = 0.3, range 0.0..=20.0, when shrink = Shrink::Zone, applies NextRound, advanced;
//!     }
//! }
//! ```
//!
//! and hands it to [`crate::GameSetup::settings`]. The SDK does the rest:
//! it holds the values ([`crate::Room::settings`]), checks the schema when
//! the room opens, takes the director's start values
//! ([`crate::Game::configure`]), stages each change until it applies
//! ([`Applies`]), decides who may change what ([`may_change`]), answers
//! the owner's `/settings`, `/set` and `/mode` (`staging.rs`) and draws
//! the room menu (`settings_menu.rs`).
//!
//! # Kinds
//!
//! A field's Rust type says its [`Kind`]: `bool` is a [`Kind::Toggle`], a
//! whole number type ([`u32`], [`i64`], …) a [`Kind::Int`], [`f64`] a
//! [`Kind::Number`], and an enum written with [`choice!`](crate::choice) a
//! [`Kind::Choice`], its options the stable ids the macro gives them. A
//! number takes a `range` (required), a `step` (the menu's increment: a
//! value between steps is kept as it is) and a `unit` ([`Unit`]).
//!
//! # Conditions
//!
//! A setting that only one option of a choice reads says so with
//! `when <key> = <Enum>::<Option>` ([`Spec::when`]): the room menu and
//! `/settings` list it only while that choice shows the option, so a host
//! tuning a mode sees that mode's numbers and not forty others that change
//! nothing. Hiding is presentation, never permission: `/set` still changes
//! a hidden setting (its value counts once the mode is on), and
//! [`may_change`] stays the only rule of who may. The compiler checks that
//! the key is a field of that enum's type and the option one of its
//! variants; the room refuses to open on a condition on a setting that has
//! a condition of its own, or on itself. A basic setting may name an advanced
//! choice: the Room page does not show that choice, but it shows what sets it,
//! the mode the game is in and how many values were changed by hand. The room
//! menu takes a change at once, so flipping the choice lists or drops the
//! setting on the redraw; and it takes no value of a setting the same answer's
//! choice hides, so a page changes only what it shows.
//!
//! # Words
//!
//! A setting's words are never written in code: the SDK derives their keys
//! from the game's id ([`crate::GameSetup::id`]) and the schema, and the
//! game's string files hold them:
//!
//! | Key | What |
//! |---|---|
//! | `kermis.game.<id>.title` | the game's name |
//! | `kermis.game.<id>.setting.<key>` | a setting's label |
//! | `kermis.game.<id>.setting.<key>.doc` | one line on what it does (English required, other languages may lack it) |
//! | `kermis.game.<id>.choice.<key>.<option>` | an option of a choice |
//! | `kermis.game.<id>.choice.<key>.<option>.doc` | one line on what the option does, for the Help page (optional: left out when absent) |
//! | `kermis.game.<id>.preset.<preset>` | a preset's name, [`DEFAULT_PRESET`] included |
//!
//! Units are the SDK's own (`kermis.global.unit.…`), and so are the words of
//! a setting `scenery` that picks a [`crate::SceneryChoice`]
//! (`kermis.global.setting.scenery`, `kermis.global.choice.scenery.…`): a
//! game writes none of them. The room refuses to
//! open on a default outside its range, a preset value its key would not
//! take, or a derived key missing from the game's `lang/en.json`, naming
//! it, as it does on a bad string file.

use std::fmt;

use kermis_lang::{Arg, Text};

use crate::tr;

/// The implicit preset every game has: its defaults, under this id. A game
/// may declare a preset of this id itself (to give it a version, or values
/// over the defaults); it is listed first either way.
pub const DEFAULT_PRESET: &str = "classic";

/// One setting's value, as the schema's rules and the host's start values
/// handle it whatever the field's Rust type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    /// A [`Kind::Toggle`]'s.
    Toggle(bool),
    /// A [`Kind::Int`]'s.
    Int(i64),
    /// A [`Kind::Number`]'s.
    Number(f64),
    /// A [`Kind::Choice`]'s: the option's id.
    Choice(&'static str),
}

impl fmt::Display for Value {
    /// As a log line or a command writes it: `on`/`off`, the number, the
    /// option's id.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Toggle(true) => f.write_str("on"),
            Value::Toggle(false) => f.write_str("off"),
            Value::Int(number) => write!(f, "{number}"),
            Value::Number(number) => write!(f, "{number}"),
            Value::Choice(id) => f.write_str(id),
        }
    }
}

/// What kind of value a setting takes, and the bounds a menu draws it
/// with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// On or off.
    Toggle,
    /// A whole number from `min` to `max`, both included.
    Int {
        /// The least it takes.
        min: i64,
        /// The most it takes.
        max: i64,
        /// The menu's increment; 1 unless the schema says otherwise.
        step: i64,
        /// What it counts, if anything.
        unit: Option<Unit>,
    },
    /// A number from `min` to `max`, both included.
    Number {
        /// The least it takes.
        min: f64,
        /// The most it takes.
        max: f64,
        /// The menu's increment, if the schema gives one.
        step: Option<f64>,
        /// What it measures, if anything.
        unit: Option<Unit>,
    },
    /// One of a list of options, by their stable ids.
    Choice {
        /// Every option's id, in the order a menu lists them.
        options: &'static [&'static str],
    },
}

/// A field type's kind, before the schema's bounds: what
/// [`SettingValue::SHAPE`] says. The macro's business.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Toggle,
    Int,
    Number,
    Choice(&'static [&'static str]),
}

/// What a number setting counts or measures: shown after its value, in
/// the reader's language (`kermis.global.unit.…`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// "3 seconds".
    Seconds,
    /// "5 blocks".
    Blocks,
    /// "2/s".
    PerSecond,
}

impl Unit {
    /// A value with this unit, in words: `count` picks the plural form.
    pub fn text(self, count: impl Into<Arg>) -> Text {
        let count = count.into();
        match self {
            Unit::Seconds => tr!("kermis.global.unit.seconds", count = count),
            Unit::Blocks => tr!("kermis.global.unit.blocks", count = count),
            Unit::PerSecond => tr!("kermis.global.unit.per_second", count = count),
        }
    }
}

/// When a change to a setting takes effect (design §6.2), the soonest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Applies {
    /// At once.
    Now,
    /// When the game next calls [`crate::Room::round_start`]; a game that
    /// never calls it gets it at the next game, as [`Applies::NextGame`].
    NextRound,
    /// When the next game starts (the lobby's countdown, or a rematch).
    NextGame,
}

/// Which page of a settings menu a setting is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// The main page: what most hosts want to change.
    Basic,
    /// Its own page: numbers for whoever tunes the game.
    Advanced,
}

/// Who may change a setting, by session ([`may_change`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edit {
    /// The host, in any session; in a public one the organiser (or a vote
    /// they open), unless the session's preset is locked.
    #[default]
    Host,
    /// The host of a private session; nobody in a public one, where the
    /// preset's value stands.
    Fixed,
}

/// One setting of a schema: its key (the field's name), kind and rules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    /// The field's name: what `/set` and the director's overrides name it
    /// by, and the last part of its label's key.
    pub key: &'static str,
    /// What it takes.
    pub kind: Kind,
    /// When a change takes effect.
    pub applies: Applies,
    /// Which page it is on.
    pub tier: Tier,
    /// Who may change it.
    pub edit: Edit,
    /// Listed only while another setting, a choice, shows the option this
    /// names; `None`: always listed (the module docs, Conditions).
    pub when: Option<When>,
}

/// A setting's condition: shown while the choice under `key` shows
/// `option`. One option, not a list: every setting so far belongs to one
/// mode, and one read by several modes is simply always shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct When {
    /// The choice's key.
    pub key: &'static str,
    /// The option's stable id.
    pub option: &'static str,
}

/// Why a value is not one a setting takes ([`Spec::check`],
/// [`Spec::parse`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Problem {
    /// Another kind of value: words for a number, a number for a toggle.
    WrongType,
    /// A fraction for a whole number.
    NotWhole,
    /// An option the choice does not have.
    NoOption,
    /// A number outside the range: here the nearest one inside it.
    OutOfRange(Value),
}

impl Spec {
    /// What [`settings!`](crate::settings) writes for each field. A number
    /// without a range, or a bound on a toggle or a choice, stops the build
    /// (the constant is evaluated where the schema is used).
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub const fn __new(
        key: &'static str,
        shape: Shape,
        range: Option<(f64, f64)>,
        step: Option<f64>,
        unit: Option<Unit>,
        applies: Applies,
        tier: Tier,
        edit: Edit,
        when: Option<When>,
    ) -> Spec {
        let kind = match shape {
            Shape::Toggle | Shape::Choice(_) if range.is_some() || step.is_some() || unit.is_some() => {
                panic!("a toggle or a choice takes no range, step or unit")
            }
            Shape::Toggle => Kind::Toggle,
            Shape::Choice(options) => Kind::Choice { options },
            Shape::Int => {
                let Some((min, max)) = range else { panic!("a whole-number setting needs a range") };
                let step = match step {
                    Some(step) => step as i64,
                    None => 1,
                };
                Kind::Int { min: min as i64, max: max as i64, step, unit }
            }
            Shape::Number => {
                let Some((min, max)) = range else { panic!("a number setting needs a range") };
                Kind::Number { min, max, step, unit }
            }
        };
        Spec { key, kind, applies, tier, edit, when }
    }

    /// A value as this setting takes it: a whole number for a number
    /// setting becomes a number, a whole [`Value::Number`] for a
    /// whole-number one a whole number; anything else of another kind, a
    /// fraction for a whole number or an option it lacks is refused, and a
    /// number outside the range is refused with the nearest one inside.
    pub fn check(&self, value: Value) -> Result<Value, Problem> {
        match (self.kind, value) {
            (Kind::Toggle, Value::Toggle(_)) => Ok(value),
            (Kind::Int { min, max, .. }, Value::Int(number)) => in_range(number, min, max, Value::Int),
            (Kind::Int { min, max, .. }, Value::Number(number)) if number.is_finite() => {
                if number.fract() != 0.0 {
                    return Err(Problem::NotWhole);
                }
                // Saturating: past i64 is past every range.
                in_range(number as i64, min, max, Value::Int)
            }
            (Kind::Number { min, max, .. }, Value::Int(number)) => in_range(number as f64, min, max, Value::Number),
            (Kind::Number { min, max, .. }, Value::Number(number)) if number.is_finite() => {
                in_range(number, min, max, Value::Number)
            }
            (Kind::Choice { options }, Value::Choice(id)) => {
                options.iter().find(|known| **known == id).map(|known| Value::Choice(known)).ok_or(Problem::NoOption)
            }
            _ => Err(Problem::WrongType),
        }
    }

    /// A value from words, as a command or the director's stored row
    /// carries it, then [`Spec::check`]ed: `on`/`off` (`true`, `yes`, `1`…)
    /// for a toggle, a number (with a `.` or a `,`) for a number, an
    /// option's id in any case for a choice.
    pub fn parse(&self, words: &str) -> Result<Value, Problem> {
        let words = words.trim();
        let value = match self.kind {
            Kind::Toggle => match words.to_ascii_lowercase().as_str() {
                "on" | "true" | "yes" | "1" => Value::Toggle(true),
                "off" | "false" | "no" | "0" => Value::Toggle(false),
                _ => return Err(Problem::WrongType),
            },
            Kind::Int { .. } | Kind::Number { .. } => match words.parse::<i64>() {
                Ok(number) => Value::Int(number),
                Err(_) => match words.replace(',', ".").parse::<f64>() {
                    Ok(number) if number.is_finite() => Value::Number(number),
                    _ => return Err(Problem::WrongType),
                },
            },
            Kind::Choice { options } => match options.iter().find(|id| id.eq_ignore_ascii_case(words)) {
                Some(id) => Value::Choice(id),
                None => return Err(Problem::NoOption),
            },
        };
        self.check(value)
    }
}

/// `number` as a value if it is inside `min..=max`, else the nearest bound
/// as the problem.
fn in_range<T: PartialOrd + Copy>(number: T, min: T, max: T, value: fn(T) -> Value) -> Result<Value, Problem> {
    if number < min {
        Err(Problem::OutOfRange(value(min)))
    } else if number > max {
        Err(Problem::OutOfRange(value(max)))
    } else {
        Ok(value(number))
    }
}

/// The spec of a key in a schema.
pub fn spec_of(specs: &'static [Spec], key: &str) -> Option<&'static Spec> {
    specs.iter().find(|spec| spec.key == key)
}

/// An enum whose variants are a [`Kind::Choice`]'s options, each with a
/// stable id: what [`choice!`](crate::choice) writes.
pub trait Choice: Copy + PartialEq + 'static {
    /// Every option's id, in the order the variants are written.
    const IDS: &'static [&'static str];
    /// This option's id.
    fn id(self) -> &'static str;
    /// The option of an id; `None` for an id it does not have.
    fn from_id(id: &str) -> Option<Self>;
}

/// A type a setting may have: `bool`, a whole number type, `f64`, or a
/// [`Choice`].
pub trait SettingValue: Sized {
    /// Its kind, before the schema's bounds.
    #[doc(hidden)]
    const SHAPE: Shape;
    /// As a [`Value`].
    fn to_value(&self) -> Value;
    /// From a value [`Spec::check`] let through; `None` for one of another
    /// kind, or past what the type holds.
    fn from_value(value: &Value) -> Option<Self>;
}

impl SettingValue for bool {
    const SHAPE: Shape = Shape::Toggle;
    fn to_value(&self) -> Value {
        Value::Toggle(*self)
    }
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Toggle(on) => Some(*on),
            _ => None,
        }
    }
}

impl SettingValue for f64 {
    const SHAPE: Shape = Shape::Number;
    fn to_value(&self) -> Value {
        Value::Number(*self)
    }
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Number(number) => Some(*number),
            Value::Int(number) => Some(*number as f64),
            _ => None,
        }
    }
}

macro_rules! whole_setting {
    ($($t:ty),*) => {$(
        impl SettingValue for $t {
            const SHAPE: Shape = Shape::Int;
            fn to_value(&self) -> Value {
                // Past i64::MAX: past every range a schema gives.
                Value::Int(i64::try_from(*self).unwrap_or(i64::MAX))
            }
            fn from_value(value: &Value) -> Option<Self> {
                match value {
                    Value::Int(number) => <$t>::try_from(*number).ok(),
                    _ => None,
                }
            }
        }
    )*};
}
whole_setting!(i8, i16, i32, i64, u8, u16, u32, u64, usize);

impl<T: Choice> SettingValue for T {
    const SHAPE: Shape = Shape::Choice(T::IDS);
    fn to_value(&self) -> Value {
        Value::Choice(self.id())
    }
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Choice(id) => T::from_id(id),
            _ => None,
        }
    }
}

/// A game's settings struct, as [`settings!`](crate::settings) writes it:
/// its schema and its values by key.
pub trait Settings: Default + Clone + 'static {
    /// Every setting, in the order the struct declares them.
    const SPECS: &'static [Spec];
    /// The value under a key; `None` for a key the struct has not.
    fn get(&self, key: &str) -> Option<Value>;
    /// Set a key to a value [`Spec::check`] let through; `false` (and
    /// nothing set) for an unknown key or a value of another kind.
    fn set(&mut self, key: &str, value: Value) -> bool;
}

/// A named, versioned set of values over a game's defaults,
/// declared beside the schema:
///
/// ```
/// # use kermis_sdk::Preset;
/// Preset::new("chaos", 2).set("lives", 1).set("practice", true);
/// ```
///
/// Its name is `kermis.game.<id>.preset.<id>`. Each value must be one its
/// key takes, or the room refuses to open. A locked preset takes no
/// overrides in a public session ([`may_change`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    id: &'static str,
    version: u32,
    values: Vec<(&'static str, Value)>,
    locked: bool,
}

impl Preset {
    /// A preset with no values yet: the defaults. `version` goes up
    /// whenever its values change, so a home that stored an older one
    /// knows (`[a-z0-9_]` for the id).
    pub fn new(id: &'static str, version: u32) -> Self {
        Self { id, version, values: Vec::new(), locked: false }
    }

    /// With a value for a key; a second value for the same key replaces
    /// the first.
    pub fn set(mut self, key: &'static str, value: impl SettingValue) -> Self {
        self.values.retain(|(known, _)| *known != key);
        self.values.push((key, value.to_value()));
        self
    }

    /// Locked: a public session started from it takes no overrides at all.
    pub fn locked(mut self) -> Self {
        self.locked = true;
        self
    }

    /// Its id.
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Its version.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Its values over the defaults, in the order they were set.
    pub fn values(&self) -> &[(&'static str, Value)] {
        &self.values
    }

    /// Whether it is locked.
    pub fn is_locked(&self) -> bool {
        self.locked
    }
}

/// Whose session the room plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Session {
    /// A group's own room: the host decides everything. A standalone room
    /// is one, its owner the host.
    #[default]
    Private,
    /// A server-run event or queue, started from a preset the director's
    /// configuration names: the organiser is its host.
    Public,
}

/// What somebody means to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// One setting, of this edit level.
    Setting(Edit),
    /// The preset.
    Preset,
}

/// Why a change is not somebody's to make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Only the host changes settings.
    NotHost,
    /// The setting is [`Edit::Fixed`] and the session public.
    Fixed,
    /// The session is public and its preset locked.
    Locked,
    /// A public session's preset is the director's configuration's.
    PresetIsTheSessions,
}

/// Who may change what: the one rule, for every caller (the owner's
/// commands, the director's start values, the room menu, later a public
/// session's vote).
///
/// - A **private** session: the host changes anything, a fixed setting
///   and the preset included; nobody else anything.
/// - A **public** session: the host is the organiser. They change
///   [`Edit::Host`] settings unless the preset is locked; nobody changes a
///   fixed one or the preset. A vote, when the policy opens one, is a
///   caller that asks with `is_host` once it has carried: the organiser's
///   rights, never more.
pub fn may_change(change: Change, session: Session, locked: bool, is_host: bool) -> Result<(), Refusal> {
    if !is_host {
        return Err(Refusal::NotHost);
    }
    match (session, change) {
        (Session::Private, _) => Ok(()),
        (Session::Public, Change::Preset) => Err(Refusal::PresetIsTheSessions),
        (Session::Public, _) if locked => Err(Refusal::Locked),
        (Session::Public, Change::Setting(Edit::Fixed)) => Err(Refusal::Fixed),
        (Session::Public, Change::Setting(Edit::Host)) => Ok(()),
    }
}

/// Declares an enum whose variants are a setting's options, each with its
/// stable id: the enum, with `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`
/// and `Hash`, its [`Choice`] impl, and `Display` as the id.
///
/// ```
/// kermis_sdk::choice! {
///     /// How the floor shrinks.
///     pub enum Shrink {
///         /// From the edge.
///         Erosion = "erosion",
///         Off = "off",
///     }
/// }
/// assert_eq!(Shrink::Erosion.to_string(), "erosion");
/// ```
///
/// An id is the option's name in every key and command: `[a-z0-9_]`, and
/// never changed once a home may have stored it.
#[macro_export]
macro_rules! choice {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident = $id:literal ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name {
            $( $(#[$vmeta])* $variant, )*
        }

        impl $crate::Choice for $name {
            const IDS: &'static [&'static str] = &[$($id),*];

            fn id(self) -> &'static str {
                match self {
                    $( $name::$variant => $id, )*
                }
            }

            fn from_id(id: &str) -> ::std::option::Option<Self> {
                match id {
                    $( $id => ::std::option::Option::Some($name::$variant), )*
                    _ => ::std::option::Option::None,
                }
            }
        }

        impl $name {
            /// This option's id where a constant needs it: a setting's
            /// `when` in [`settings!`](crate::settings), which a trait
            /// method cannot serve.
            #[doc(hidden)]
            #[allow(dead_code)]
            pub const fn __id(self) -> &'static str {
                match self {
                    $( $name::$variant => $id, )*
                }
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str($crate::Choice::id(*self))
            }
        }
    };
}

/// Declares a game's settings: a struct with a public field per setting,
/// its `Default` (each field's default) and its [`Settings`] impl (the
/// schema, get and set by key). See the module docs for an example.
///
/// Each field is written
///
/// ```text
/// /// For developers: what the field is for (not shown to players).
/// key: Type = default [, range MIN..=MAX] [, step STEP] [, unit Unit]
///     [, when KEY = Enum::Option], applies Now|NextRound|NextGame, basic|advanced [, fixed];
/// ```
///
/// `range` is required for a number and refused for a toggle or a choice;
/// `unit` is a [`Unit`]; `when` is [`Spec::when`] (the module docs,
/// Conditions); `fixed` is [`Edit::Fixed`], [`Edit::Host`] without it.
/// `when` comes before `applies`, not after the edit level: after the tier
/// a comma could open either the edit level or `when`, which `macro_rules`
/// cannot tell apart.
#[macro_export]
macro_rules! settings {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $(#[doc = $doc:literal])*
                $field:ident : $ty:ty = $default:expr
                $(, range $min:literal ..= $max:literal)?
                $(, step $step:literal)?
                $(, unit $unit:ident)?
                $(, when $when_key:ident = $when_type:ident :: $when_option:ident)?
                , applies $applies:ident
                , $tier:ident
                $(, $edit:ident)?
                ;
            )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        $vis struct $name {
            $( $(#[doc = $doc])* pub $field: $ty, )*
        }

        impl ::std::default::Default for $name {
            fn default() -> Self {
                Self { $( $field: $default, )* }
            }
        }

        impl $crate::Settings for $name {
            const SPECS: &'static [$crate::Spec] = &[$(
                $crate::Spec::__new(
                    stringify!($field),
                    <$ty as $crate::SettingValue>::SHAPE,
                    $crate::__setting_opt!($(($min as f64, $max as f64))?),
                    $crate::__setting_opt!($($step as f64)?),
                    $crate::__setting_opt!($($crate::Unit::$unit)?),
                    $crate::Applies::$applies,
                    $crate::__setting_tier!($tier),
                    $crate::__setting_edit!($($edit)?),
                    $crate::__setting_opt!($($crate::When {
                        key: stringify!($when_key),
                        option: $when_type::$when_option.__id(),
                    })?),
                ),
            )*];

            fn get(&self, key: &str) -> ::std::option::Option<$crate::Value> {
                match key {
                    $( stringify!($field) => ::std::option::Option::Some($crate::SettingValue::to_value(&self.$field)), )*
                    _ => ::std::option::Option::None,
                }
            }

            fn set(&mut self, key: &str, value: $crate::Value) -> bool {
                match key {
                    $( stringify!($field) => match <$ty as $crate::SettingValue>::from_value(&value) {
                        ::std::option::Option::Some(value) => {
                            self.$field = value;
                            true
                        }
                        ::std::option::Option::None => false,
                    }, )*
                    _ => false,
                }
            }
        }

        // A condition's key must be a field of its enum's type: a typo or
        // a key of another type stops the build here.
        const _: () = {
            #[allow(dead_code)]
            fn conditions(settings: &$name) {
                // Used by no line when no setting has a condition.
                let _ = settings;
                $( $( let _: &$when_type = &settings.$when_key; )? )*
            }
        };
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __setting_opt {
    () => {
        ::std::option::Option::None
    };
    ($value:expr) => {
        ::std::option::Option::Some($value)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __setting_tier {
    (basic) => {
        $crate::Tier::Basic
    };
    (advanced) => {
        $crate::Tier::Advanced
    };
    ($other:ident) => {
        compile_error!(concat!("a setting's tier is basic or advanced, not ", stringify!($other)))
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __setting_edit {
    () => {
        $crate::Edit::Host
    };
    (fixed) => {
        $crate::Edit::Fixed
    };
    ($other:ident) => {
        compile_error!(concat!("a setting's edit level is fixed or left out, not ", stringify!($other)))
    };
}
