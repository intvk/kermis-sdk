//! What a game puts on the players' screens beyond text: boss bars,
//! particles, and the colours both teams and titles use.
//!
//! HUD lines with the server pack's pictures are in `hud.rs`.
//!
//! Plain data, like everything that crosses the [`crate::Host`] boundary:
//! the host turns each into whatever its client draws and clamps what a
//! game may ask (plan §5.8).

use kermis_lang::PerLang;

use crate::hud::HudLine;

/// One of the sixteen named text colours of the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    /// `black`.
    Black,
    /// `dark_blue`.
    DarkBlue,
    /// `dark_green`.
    DarkGreen,
    /// `dark_aqua`.
    DarkAqua,
    /// `dark_red`.
    DarkRed,
    /// `dark_purple`.
    DarkPurple,
    /// `gold`.
    Gold,
    /// `gray`.
    Gray,
    /// `dark_gray`.
    DarkGray,
    /// `blue`.
    Blue,
    /// `green`.
    Green,
    /// `aqua`.
    Aqua,
    /// `red`.
    Red,
    /// `light_purple`.
    LightPurple,
    /// `yellow`.
    Yellow,
    /// `white`.
    White,
}

impl Color {
    /// Every colour, in the order above (the client's own, `ChatFormatting`).
    pub const ALL: [Color; 16] = [
        Color::Black,
        Color::DarkBlue,
        Color::DarkGreen,
        Color::DarkAqua,
        Color::DarkRed,
        Color::DarkPurple,
        Color::Gold,
        Color::Gray,
        Color::DarkGray,
        Color::Blue,
        Color::Green,
        Color::Aqua,
        Color::Red,
        Color::LightPurple,
        Color::Yellow,
        Color::White,
    ];
}

/// The colour of a boss bar: the seven the client draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossbarColor {
    /// Vanilla's default.
    Pink,
    /// Blue.
    Blue,
    /// Red.
    Red,
    /// Green.
    Green,
    /// Yellow.
    Yellow,
    /// Purple.
    Purple,
    /// White.
    White,
}

/// How a boss bar is cut into segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossbarStyle {
    /// One continuous bar.
    Solid,
    /// Six segments.
    Notched6,
    /// Ten segments.
    Notched10,
    /// Twelve segments.
    Notched12,
    /// Twenty segments.
    Notched20,
}

/// A bar at the top of the screen: a title over a filled strip.
#[derive(Debug, Clone, PartialEq)]
pub struct Bossbar {
    /// The line over the bar: plain text, or a [`HudLine`] with the server
    /// pack's pictures, which each player sees drawn or as plain text by
    /// whether their client loaded the pack.
    pub title: HudLine,
    /// How much of the bar is filled, 0.0 to 1.0. The host clamps a value
    /// outside that range, and takes one that is not a number as 0.0.
    pub progress: f32,
    /// The bar's colour.
    pub color: BossbarColor,
    /// Its segments.
    pub style: BossbarStyle,
}

impl Bossbar {
    /// A full pink, solid bar with a title: text, or a [`HudLine`].
    pub fn new(title: impl Into<HudLine>) -> Self {
        Self { title: title.into(), progress: 1.0, color: BossbarColor::Pink, style: BossbarStyle::Solid }
    }

    /// With another fill, 0.0 to 1.0.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress;
        self
    }

    /// With another colour.
    pub fn color(mut self, color: BossbarColor) -> Self {
        self.color = color;
        self
    }

    /// With other segments.
    pub fn style(mut self, style: BossbarStyle) -> Self {
        self.style = style;
        self
    }
}

/// A particle a game can ask for: vanilla's, by what it looks like. Only
/// the ones that need nothing more than a place; a particle with options
/// (a block's, a colour) is not offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Particle {
    /// The green sparkle bone meal makes.
    HappyVillager,
    /// The white arc of a sword's sweep.
    SweepAttack,
}

/// A team as the clients show it: players on it carry its colour in the
/// tab list and over their heads. The SDK keeps the team's name as a
/// [`crate::Text`] and hands the host this, rendered in every language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamLook {
    /// The game's own id for the team.
    pub id: String,
    /// What the team is called, in each viewer's language.
    pub name: PerLang<String>,
    /// The colour of its members' names.
    pub color: Color,
}
