//! Screens: small windows of panels, text, icons, buttons, toggles and the
//! widgets of a settings page — segmented choices, cell bars, steppers,
//! chips, text fields and info marks — that the host draws inside a client
//! dialog, and that answer clicks.
//!
//! A game describes a screen as plain data ([`Screen`]) and shows it to a
//! player ([`crate::Room::screen`]); a click on one of its buttons, toggles
//! or widgets comes back as [`crate::Event::ScreenClick`] with the element's
//! id and, for a widget, what the click picked ([`Pick`]), and the game
//! answers by showing the screen again as it now is. The screen stays up
//! between the click and the redraw, so nothing flickers.
//!
//! How it is drawn is the host's business. A player whose client loaded the
//! room's resource pack sees the screen drawn with the pack's pictures, in
//! the dialog's body text, every button exactly where the game put it; for
//! anybody else the same screen is a plain dialog: its text, line by line,
//! and dialog buttons for its buttons, toggles and widgets (a widget there
//! is a few buttons that say its value, never one per cell). Either way the
//! same ids and the same picks come back, so a game never asks who has the
//! pack. Where a click lands, which part of a widget it hit and what that
//! part sets are the host's to work out; a game reads only the [`Pick`].
//!
//! # Layout
//!
//! A screen is [`Screen::width`] pixels wide and [`Screen::rows`] rows
//! tall; a row is [`ROW_HEIGHT`] pixels, a line of the dialog's text. Every
//! element sits at an `x` in pixels from the screen's left edge and on a
//! row. Text is the row's text; the pictures stand around it at fixed
//! heights — an icon or a toggle like a capital letter, a button around its
//! label from three pixels above the row, a panel's top edge in the lower
//! part of its first row and its bottom edge in the upper part of its last
//! ([`Element::Panel`]) — so nothing is ever placed between rows. Widths come from [`text_width`]:
//! [`button_width`] fits a button to its label, [`Screen::center`] centres
//! something, and every widget has a width function of its own
//! ([`segmented_width`], [`cells_width`], [`stepper_width`],
//! [`chips_width`]; [`Element::width`] for one already built).
//!
//! A player with the pack sees every screen in a window the host draws
//! around it: its border nine pixels left of `x` 0 and nine right of the
//! screen's right edge (at `width + 9`), four pixels above the first row
//! and thirteen below the last (a row of the host's own and four more), so
//! a game draws no frame around the whole screen; a panel is a window
//! inside that one. Leave a row free at the top or bottom for more room
//! there. (The frame lies on the outline the client draws around the
//! dialog's text once it is clicked, and hides it.)
//!
//! A button reaches three pixels up into the row above it, an icon or a
//! toggle two and text one (a screen's text, icons and toggles are drawn a
//! pixel higher than the HUD's, so a button's label sits between its top and
//! bottom edge): leave the row above them free where they overlap. Every
//! widget is drawn as a button is — its segments, chips, field and small
//! buttons from three pixels above its row to the row's last pixel, a cell
//! bar from two above — so a page of widgets puts one on every other row.
//! An info mark ([`Element::Info`]) stands like a capital letter.
//! Elements are drawn row by row from the top, and within a row panels
//! first, then buttons, toggles, icons and widgets, then text, each in the
//! order they were added.
//!
//! # Widgets
//!
//! - [`Element::Segmented`]: one of a few options, a row of segments with
//!   the selected one raised; past [`MAX_SEGMENTS`] options it is drawn as
//!   `‹ value ›`, two arrows either side of the selected option.
//! - [`Element::Cells`]: a whole number in a small range, a bar of a cell
//!   per value filled up to the value; each cell sets its value, and may
//!   name it in a tooltip ([`Screen::tips`]). Past [`MAX_BAR_CELLS`] values
//!   it is drawn as `[−] [+]`.
//! - [`Element::Stepper`]: a number in any range, `[−] [+]` a step down and
//!   up; with a bar ([`Screen::bar`]) a cell bar of coarse values between
//!   them, or, past [`MAX_BAR_CELLS`] cells, `[«] [−] [+] [»]`, the coarse
//!   step as two more buttons (a drawn screen knows no Shift-click). A
//!   number with a fraction is a whole number of hundredths, or whatever
//!   unit the game counts in, and its text says it as the game wants.
//! - [`Element::Chips`]: any set of options, a chip each, the ones in it
//!   filled and ticked; a click adds or takes away one.
//! - [`Element::Field`]: text, shown in a box with an edit button; the edit
//!   button opens a small dialog with a text box, Apply and Cancel, which
//!   the host runs: Apply comes back as the text, Cancel (or Escape) shows
//!   the screen again unchanged.
//! - [`Element::Info`]: an `i` in a blue disc that shows a tooltip on
//!   hover, put after a label to say that it has one.
//! - [`Element::Tile`]: a row of a list sunk into the window (a dark well,
//!   a row per line), with an entry on it or none, or a heading in a
//!   colour over such a list ([`TileLook`]). An entry or a heading with an
//!   id takes a click as a button does, and the picked entry is outlined in
//!   gold; one without is only shown. A list's rows follow each other line
//!   by line, so a column of names is as tall as its names.
//!
//! Every clickable element may have a tooltip ([`Screen::tooltip`]): on
//! hover where the screen is drawn, on its dialog buttons where it is
//! plain. A read-only value is [`Element::Text`] in a dimmer colour; a
//! section's heading is text in gold; pages are two buttons and the page
//! number between them, as the game counts them.
//!
//! A cell, a segment or a chip, the parts of a widget, are each a click of
//! their own in the drawn screen; the host counts them against its limits,
//! so a screen of many wide widgets may lose its last ones, with a warning.
//! A click on a widget's part is answered by the host relative to what the
//! screen shows when it arrives (a step from the value shown, a chip turned
//! from the way it shows), so two quick clicks before the redraw both count.

use crate::PlayerId;
use crate::display::Color;
use crate::hud::{Icon, text_width};
use crate::link::Link;

/// Pixels in a row: the client's line height.
pub const ROW_HEIGHT: i32 = 9;

/// Pixels between a button's edge and its label, each side, in
/// [`button_width`].
pub const BUTTON_PADDING: i32 = 6;

/// The narrowest button: its two ends.
pub const BUTTON_MIN_WIDTH: i32 = 4;

/// How far a toggle's picture moves the line on: sixteen columns and the
/// gap after them.
pub const TOGGLE_ADVANCE: i32 = 17;

/// Pixels from the end of a toggle's picture to its label.
pub const TOGGLE_LABEL_GAP: i32 = 3;

/// The width of a widget's small button — a stepper's `−` and `+`, the
/// arrows, a field's edit button: its two ends and seven columns of body,
/// as wide as the widest of the pictures drawn on them.
pub const STEP_WIDTH: i32 = 11;

/// Pixels between the parts of one widget: a small button and the bar or
/// the box beside it.
pub const WIDGET_GAP: i32 = 2;

/// Pixels between a cell bar and the value text drawn after it; and
/// between a value drawn between `−` and `+` and each of them.
pub const VALUE_GAP: i32 = 4;

/// The narrowest cell a bar draws: narrower ones are drawn this wide. Three
/// pixels is where the owner found clicks land reliably at every GUI scale
/// (a live test of 1 to 4 px cells, 2026-12-06).
pub const MIN_CELL_WIDTH: u8 = 3;

/// Pixels between a segment's edge and its label, each side.
pub const SEGMENT_PADDING: i32 = 5;

/// Pixels between a chip's edge and its tick, and between its label and its
/// other edge.
pub const CHIP_PADDING: i32 = 3;

/// How far a chip's tick moves its label on: seven columns and a gap. An
/// empty chip keeps the room, so a chip is as wide filled as empty.
pub const CHECK_ADVANCE: i32 = 8;

/// Pixels between two chips.
pub const CHIP_GAP: i32 = 3;

/// Pixels between a field's box and its text.
pub const FIELD_PADDING: i32 = 3;

/// How far an info mark moves the line on: seven columns and the gap.
pub const INFO_ADVANCE: i32 = 8;

/// Pixels of a list's well left of an entry ([`Element::Tile`]), and
/// right of it.
pub const TILE_INSET: i32 = 2;

/// Pixels between an entry's edge and its label.
pub const TILE_PADDING: i32 = 3;

/// The most options a segmented choice draws as segments, side by side;
/// with more it is drawn as `‹ value ›` ([`Element::Segmented`]). Five
/// short words of a settings page are about half of a 400-pixel screen,
/// beside their label; more than that is no longer a row to read at a
/// glance. Without the pack the same rule picks one button per option or
/// one that cycles.
pub const MAX_SEGMENTS: usize = 5;

/// The most cells a bar draws; a range with more values is drawn as
/// steppers ([`Element::Cells`], [`Element::Stepper`]). Each cell is a
/// click and a tooltip of its own, sent again with every click: measured,
/// 155 bytes of the dialog a cell, about 220 with a short tooltip, so 32
/// cells are some 7 KiB of every redraw (`crates/room/src/limits.rs`,
/// `MAX_SCREEN_ZONES`). And a cell a pointer hits without care is about
/// four pixels wide: 32 of them are 130 pixels, a third of the widest
/// screen, beside a label and the value. A range past that is walked in
/// steps, or in a bar of coarse cells and steps ([`Screen::bar`]).
pub const MAX_BAR_CELLS: usize = 32;

/// A window shown to one player: see the module docs.
///
/// ```
/// # use kermis_sdk::prelude::*;
/// let screen = Screen::new("shop", "Shop", 120, 3)
///     .text(0, 0, "Buy a sword?")
///     .button(0, 2, 40, "yes", "Yes");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    /// The game's name for it; [`ScreenClick::screen`] carries it back.
    pub id: String,
    /// The heading of the plain dialog a player without the pack sees. A
    /// drawn screen has no heading but what the game draws.
    pub title: String,
    /// Width in pixels.
    pub width: u16,
    /// Height in rows of [`ROW_HEIGHT`] pixels.
    pub rows: u8,
    /// What is on it.
    pub elements: Vec<Element>,
}

/// The coarse cells of a [`Element::Stepper`]: a bar between its buttons,
/// a cell for every `every` from its minimum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    /// The value between two cells, a multiple of the stepper's step to
    /// land on its values.
    pub every: i32,
    /// Pixels a cell, at least one.
    pub cell: u8,
    /// Each cell's tooltip, first cell first, naming what it sets (`"90 s"`);
    /// a cell past the end of the list has none.
    pub tips: Vec<String>,
}

/// One thing on a [`Screen`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Element {
    /// A framed window `width` pixels wide over rows `row` to
    /// `row + rows - 1`: its top edge takes the lower part of the first of
    /// them and its bottom edge the upper part of the last, so the rows
    /// between hold its content. At least two rows. The whole screen is
    /// already in the host's window (see the module docs): a panel is one
    /// inside it.
    Panel {
        /// Left edge.
        x: u16,
        /// The row its top edge runs through.
        row: u8,
        /// Width in pixels.
        width: u16,
        /// Rows from its top edge's to its bottom edge's, both counted.
        rows: u8,
    },
    /// Text in the client's own font.
    Text {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// What it says. Cut where it would leave the screen.
        text: String,
        /// Its colour; `None` for the default white.
        color: Option<Color>,
    },
    /// A picture from the server pack.
    Icon {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// Which.
        icon: Icon,
    },
    /// A button with a label, centred on it.
    Button {
        /// Left edge.
        x: u16,
        /// The row its label is on.
        row: u8,
        /// Width in pixels; [`button_width`] fits it to the label.
        width: u16,
        /// The game's name for it, which a click carries back.
        id: String,
        /// What it says.
        label: String,
        /// What hovering it shows, if anything.
        tooltip: Option<String>,
        /// How it looks.
        look: ButtonLook,
    },
    /// A switch, off or on, with a label after it; the switch and the label
    /// both take the click.
    Toggle {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// The game's name for it, which a click carries back.
        id: String,
        /// What it says.
        label: String,
        /// Whether it shows as on.
        on: bool,
        /// What hovering it shows, if anything.
        tooltip: Option<String>,
    },
    /// One of a few options: a segment each, the selected one raised; past
    /// [`MAX_SEGMENTS`] options, `‹ value ›`. A click picks
    /// [`Pick::Option`].
    Segmented {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// The game's name for it, which a click carries back.
        id: String,
        /// What it is called where it has no label beside it: on a plain
        /// dialog's buttons.
        label: String,
        /// The options, in order. At least one.
        options: Vec<String>,
        /// The index of the one selected.
        selected: usize,
        /// What hovering it shows, if anything.
        tooltip: Option<String>,
    },
    /// A whole number from `min` to `max`: a bar of a cell per value, each
    /// `cell` pixels, filled up to `value`, then `text`; past
    /// [`MAX_BAR_CELLS`] values, `[−] [+]` and the text. A click picks
    /// [`Pick::Number`].
    Cells {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// The game's name for it, which a click carries back.
        id: String,
        /// What it is called on a plain dialog's buttons.
        label: String,
        /// The first cell's value.
        min: i32,
        /// The last cell's value.
        max: i32,
        /// The value shown.
        value: i32,
        /// Pixels a cell, at least one.
        cell: u8,
        /// The value as the game says it (`"3"`, `"90 s"`), drawn after
        /// the bar; empty for nothing.
        text: String,
        /// Each cell's tooltip, first cell first: what it sets.
        tips: Vec<String>,
        /// What hovering the rest of it shows, if anything.
        tooltip: Option<String>,
    },
    /// A number from `min` to `max` in steps of `step`: `[−] [+]` and
    /// `text`, and with a [`Bar`] the bar between the buttons (see the
    /// module docs). A click picks [`Pick::Number`].
    Stepper {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// The game's name for it, which a click carries back.
        id: String,
        /// What it is called on a plain dialog's buttons.
        label: String,
        /// The lowest value.
        min: i32,
        /// The highest value.
        max: i32,
        /// What `−` and `+` take away and add, at least one.
        step: i32,
        /// The value shown.
        value: i32,
        /// The value as the game says it, drawn after the buttons.
        text: String,
        /// The coarse cells between the buttons, if any.
        bar: Option<Bar>,
        /// What hovering it shows, if anything.
        tooltip: Option<String>,
    },
    /// A set of options: a chip each, the ones in the set filled and
    /// ticked. A click picks [`Pick::Member`].
    Chips {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// The game's name for it, which a click carries back.
        id: String,
        /// What it is called on a plain dialog's buttons.
        label: String,
        /// The options, in order, each with whether it is in the set.
        options: Vec<(String, bool)>,
        /// What hovering it shows, if anything.
        tooltip: Option<String>,
    },
    /// Text the player may change: a box `width` pixels wide with the text
    /// and an edit button at its end. Edited, it picks [`Pick::Text`].
    Field {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// Width in pixels, the edit button included.
        width: u16,
        /// The game's name for it, which a click carries back.
        id: String,
        /// What it is called: the edit dialog's heading, and its plain
        /// dialog button's.
        label: String,
        /// The text shown, and what the edit box starts with.
        text: String,
        /// The most characters the player may type.
        max_chars: u16,
        /// What hovering it shows, if anything.
        tooltip: Option<String>,
    },
    /// An `i` in a blue disc that shows `tooltip` on hover, standing like
    /// a capital letter. It takes no click, and a plain dialog has none.
    Info {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// What hovering it shows.
        tooltip: String,
    },
    /// A row of a list, `width` pixels wide, or a heading over one: see
    /// [`TileLook`]. A row takes its line's nine rows and nothing above;
    /// a picked entry's outline one row above, and a heading two, so a
    /// heading wants the row above it free at its bottom. With an id it
    /// takes a click as a button does, over the whole row; without one it
    /// is only drawn, and a plain dialog shows its label as text.
    Tile {
        /// Left edge.
        x: u16,
        /// Its row.
        row: u8,
        /// Width in pixels.
        width: u16,
        /// The game's name for it, which a click carries back; `None` for
        /// one that takes no click.
        id: Option<String>,
        /// What it says: an entry's at its left ([`TILE_INSET`] and
        /// [`TILE_PADDING`] in), a heading's centred. Cut where it would
        /// leave the tile.
        label: String,
        /// How it looks.
        look: TileLook,
        /// What hovering it shows, if anything.
        tooltip: Option<String>,
    },
}

/// How an [`Element::Button`] looks. A plain dialog has one look for all of
/// them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonLook {
    /// A button like any other.
    #[default]
    Plain,
    /// Dark and quiet: a button beside what the screen is about.
    Quiet,
    /// The screen's main button, two rows tall, its label twice the size
    /// ([`main_button_width`]): its [`Element::Button`] row is the lower of the
    /// two, and it reaches three pixels into the row above the upper one.
    Main,
    /// [`ButtonLook::Main`] where it can do nothing now: gray. It takes a
    /// click all the same, for the screen to say why.
    MainOff,
    /// A plain button that opens a page in the player's browser: the client
    /// does it by itself and the screen hears of no click.
    Opens(Link),
    /// A plain button whose label a press puts on the player's clipboard: the
    /// client does that by itself too.
    Copies,
}

impl ButtonLook {
    /// How many times the size of the screen's other text its label is.
    pub fn label_scale(self) -> i32 {
        match self {
            ButtonLook::Plain | ButtonLook::Quiet | ButtonLook::Opens(_) | ButtonLook::Copies => 1,
            ButtonLook::Main | ButtonLook::MainOff => 2,
        }
    }

    /// Rows it stands on, its own the last of them.
    pub fn rows(self) -> u8 {
        self.label_scale() as u8
    }
}

/// How an [`Element::Tile`] looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileLook {
    /// A row of a dark well with an entry on it: a body a little lighter
    /// than the well, [`TILE_INSET`] in from either side, its label in
    /// white. The client's own font, so the label stands on the row's
    /// pixels and nothing above.
    Entry,
    /// An entry outlined in gold: the one picked.
    Picked,
    /// A row of a well with nothing on it: a list's rows kept in line with
    /// a longer one beside it.
    Empty,
    /// A row of a well with a muted line on it, no entry: what the list
    /// leaves out ("6 more"), or that it is empty. Its label in gray, where
    /// an entry's would be.
    Note,
    /// A heading over a list: the colour darkened as its body, its top row
    /// lit in the colour itself, an ink outline, the label white and
    /// centred.
    Heading(Color),
}

impl Element {
    /// The id a click carries back, for a button, a toggle or a widget.
    pub fn id(&self) -> Option<&str> {
        match self {
            Element::Button { id, .. }
            | Element::Toggle { id, .. }
            | Element::Segmented { id, .. }
            | Element::Cells { id, .. }
            | Element::Stepper { id, .. }
            | Element::Chips { id, .. }
            | Element::Field { id, .. } => Some(id),
            Element::Tile { id, .. } => id.as_deref(),
            Element::Panel { .. } | Element::Text { .. } | Element::Icon { .. } | Element::Info { .. } => None,
        }
    }

    /// Its left edge.
    pub fn x(&self) -> u16 {
        match self {
            Element::Panel { x, .. }
            | Element::Text { x, .. }
            | Element::Icon { x, .. }
            | Element::Button { x, .. }
            | Element::Toggle { x, .. }
            | Element::Segmented { x, .. }
            | Element::Cells { x, .. }
            | Element::Stepper { x, .. }
            | Element::Chips { x, .. }
            | Element::Field { x, .. }
            | Element::Info { x, .. }
            | Element::Tile { x, .. } => *x,
        }
    }

    /// Its row.
    pub fn row(&self) -> u8 {
        match self {
            Element::Panel { row, .. }
            | Element::Text { row, .. }
            | Element::Icon { row, .. }
            | Element::Button { row, .. }
            | Element::Toggle { row, .. }
            | Element::Segmented { row, .. }
            | Element::Cells { row, .. }
            | Element::Stepper { row, .. }
            | Element::Chips { row, .. }
            | Element::Field { row, .. }
            | Element::Info { row, .. }
            | Element::Tile { row, .. } => *row,
        }
    }

    /// What hovering it shows, if anything.
    pub fn tooltip(&self) -> Option<&str> {
        match self {
            Element::Button { tooltip, .. }
            | Element::Toggle { tooltip, .. }
            | Element::Segmented { tooltip, .. }
            | Element::Cells { tooltip, .. }
            | Element::Stepper { tooltip, .. }
            | Element::Chips { tooltip, .. }
            | Element::Field { tooltip, .. }
            | Element::Tile { tooltip, .. } => tooltip.as_deref(),
            Element::Info { tooltip, .. } => Some(tooltip),
            Element::Panel { .. } | Element::Text { .. } | Element::Icon { .. } => None,
        }
    }

    /// The pixels a widget takes from its `x`, as it is drawn, its value
    /// text not counted (that starts [`VALUE_GAP`] after it); `None` for
    /// what is not a widget, or a label of unknown width ([`text_width`]).
    pub fn width(&self) -> Option<u16> {
        match self {
            Element::Segmented { options, .. } => segmented_width(options),
            Element::Cells { min, max, cell, text, .. } => Some(cells_width(*min, *max, *cell, text)),
            Element::Stepper { min, max, bar, text, .. } => {
                Some(stepper_width(*min, *max, bar.as_ref().map(|bar| (bar.every, bar.cell)), text))
            }
            Element::Chips { options, .. } => chips_width(options.iter().map(|(option, _)| option)),
            Element::Field { width, .. } => Some(*width),
            Element::Info { .. } => Some(INFO_ADVANCE as u16),
            Element::Panel { .. }
            | Element::Text { .. }
            | Element::Icon { .. }
            | Element::Button { .. }
            | Element::Toggle { .. }
            | Element::Tile { .. } => None,
        }
    }
}

impl Screen {
    /// An empty screen `width` pixels wide and `rows` rows tall.
    pub fn new(id: impl Into<String>, title: impl Into<String>, width: u16, rows: u8) -> Self {
        Self { id: id.into(), title: title.into(), width, rows, elements: Vec::new() }
    }

    /// With a framed window: see [`Element::Panel`].
    pub fn panel(mut self, x: u16, row: u8, width: u16, rows: u8) -> Self {
        self.elements.push(Element::Panel { x, row, width, rows });
        self
    }

    /// With text in the default colour.
    pub fn text(mut self, x: u16, row: u8, text: impl Into<String>) -> Self {
        self.elements.push(Element::Text { x, row, text: text.into(), color: None });
        self
    }

    /// With text in a colour.
    pub fn colored(mut self, x: u16, row: u8, text: impl Into<String>, color: Color) -> Self {
        self.elements.push(Element::Text { x, row, text: text.into(), color: Some(color) });
        self
    }

    /// With an icon.
    pub fn icon(mut self, x: u16, row: u8, icon: Icon) -> Self {
        self.elements.push(Element::Icon { x, row, icon });
        self
    }

    /// With a button.
    pub fn button(mut self, x: u16, row: u8, width: u16, id: impl Into<String>, label: impl Into<String>) -> Self {
        let (id, label) = (id.into(), label.into());
        self.elements.push(Element::Button { x, row, width, id, label, tooltip: None, look: ButtonLook::Plain });
        self
    }

    /// The last element, if it is a button, with another look; anything else
    /// is left as it is.
    pub fn look(mut self, look: ButtonLook) -> Self {
        if let Some(Element::Button { look: own, .. }) = self.elements.last_mut() {
            *own = look;
        }
        self
    }

    /// With a toggle.
    pub fn toggle(mut self, x: u16, row: u8, id: impl Into<String>, label: impl Into<String>, on: bool) -> Self {
        self.elements.push(Element::Toggle { x, row, id: id.into(), label: label.into(), on, tooltip: None });
        self
    }

    /// With a segmented choice: see [`Element::Segmented`]. `label` names it
    /// on a plain dialog.
    pub fn segmented<S: Into<String>>(
        mut self,
        x: u16,
        row: u8,
        id: impl Into<String>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = S>,
        selected: usize,
    ) -> Self {
        let options = options.into_iter().map(Into::into).collect();
        let (id, label) = (id.into(), label.into());
        self.elements.push(Element::Segmented { x, row, id, label, options, selected, tooltip: None });
        self
    }

    /// With a cell bar from `range`'s start to its end, filled up to
    /// `value`, `cell` pixels a cell, then `text`: see [`Element::Cells`].
    #[allow(clippy::too_many_arguments)]
    pub fn cells(
        mut self,
        x: u16,
        row: u8,
        id: impl Into<String>,
        label: impl Into<String>,
        range: std::ops::RangeInclusive<i32>,
        value: i32,
        cell: u8,
        text: impl Into<String>,
    ) -> Self {
        let (min, max) = range.into_inner();
        let (id, label, text) = (id.into(), label.into(), text.into());
        let tips = Vec::new();
        self.elements.push(Element::Cells { x, row, id, label, min, max, value, cell, text, tips, tooltip: None });
        self
    }

    /// With a stepper over `range` in steps of `step`, showing `value` as
    /// `text`: see [`Element::Stepper`]; [`Screen::bar`] adds its bar.
    #[allow(clippy::too_many_arguments)]
    pub fn stepper(
        mut self,
        x: u16,
        row: u8,
        id: impl Into<String>,
        label: impl Into<String>,
        range: std::ops::RangeInclusive<i32>,
        step: i32,
        value: i32,
        text: impl Into<String>,
    ) -> Self {
        let (min, max) = range.into_inner();
        let (id, label, text) = (id.into(), label.into(), text.into());
        self.elements.push(Element::Stepper {
            x,
            row,
            id,
            label,
            min,
            max,
            step,
            value,
            text,
            bar: None,
            tooltip: None,
        });
        self
    }

    /// The last element, if it is a stepper, with a bar of a cell every
    /// `every` from its minimum, `cell` pixels a cell ([`Bar`]); anything
    /// else is left as it is.
    pub fn bar(mut self, every: i32, cell: u8) -> Self {
        if let Some(Element::Stepper { bar, .. }) = self.elements.last_mut() {
            *bar = Some(Bar { every, cell, tips: Vec::new() });
        }
        self
    }

    /// The last element, if it is a cell bar or a stepper with a bar, with
    /// a tooltip for each cell, first cell first; anything else is left as
    /// it is.
    pub fn tips<S: Into<String>>(mut self, tips: impl IntoIterator<Item = S>) -> Self {
        let tips = tips.into_iter().map(Into::into).collect();
        match self.elements.last_mut() {
            Some(Element::Cells { tips: own, .. })
            | Some(Element::Stepper { bar: Some(Bar { tips: own, .. }), .. }) => *own = tips,
            _ => {}
        }
        self
    }

    /// With chips, one per option, each with whether it is in the set: see
    /// [`Element::Chips`].
    pub fn chips<S: Into<String>>(
        mut self,
        x: u16,
        row: u8,
        id: impl Into<String>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = (S, bool)>,
    ) -> Self {
        let options = options.into_iter().map(|(option, on)| (option.into(), on)).collect();
        let (id, label) = (id.into(), label.into());
        self.elements.push(Element::Chips { x, row, id, label, options, tooltip: None });
        self
    }

    /// With a text field `width` pixels wide, its edit button included,
    /// taking at most `max_chars` characters: see [`Element::Field`].
    #[allow(clippy::too_many_arguments)]
    pub fn field(
        mut self,
        x: u16,
        row: u8,
        width: u16,
        id: impl Into<String>,
        label: impl Into<String>,
        text: impl Into<String>,
        max_chars: u16,
    ) -> Self {
        let (id, label, text) = (id.into(), label.into(), text.into());
        self.elements.push(Element::Field { x, row, width, id, label, text, max_chars, tooltip: None });
        self
    }

    /// With an info mark showing `tooltip` on hover: see [`Element::Info`].
    pub fn info(mut self, x: u16, row: u8, tooltip: impl Into<String>) -> Self {
        self.elements.push(Element::Info { x, row, tooltip: tooltip.into() });
        self
    }

    /// With a row of a list or a heading that takes no click: see
    /// [`Element::Tile`].
    pub fn tile(mut self, x: u16, row: u8, width: u16, label: impl Into<String>, look: TileLook) -> Self {
        self.elements.push(Element::Tile { x, row, width, id: None, label: label.into(), look, tooltip: None });
        self
    }

    /// With a row of a list that takes a click, answering with `id`: see
    /// [`Element::Tile`].
    pub fn pick_tile(
        mut self,
        x: u16,
        row: u8,
        width: u16,
        id: impl Into<String>,
        label: impl Into<String>,
        look: TileLook,
    ) -> Self {
        let (id, label) = (Some(id.into()), label.into());
        self.elements.push(Element::Tile { x, row, width, id, label, look, tooltip: None });
        self
    }

    /// The last element with a tooltip, if it is one that takes a click, a
    /// tile or an info mark; anything else is left as it is.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        match self.elements.last_mut() {
            Some(
                Element::Button { tooltip, .. }
                | Element::Toggle { tooltip, .. }
                | Element::Segmented { tooltip, .. }
                | Element::Cells { tooltip, .. }
                | Element::Stepper { tooltip, .. }
                | Element::Chips { tooltip, .. }
                | Element::Field { tooltip, .. }
                | Element::Tile { tooltip, .. },
            ) => *tooltip = Some(text.into()),
            Some(Element::Info { tooltip, .. }) => *tooltip = text.into(),
            _ => {}
        }
        self
    }

    /// The `x` that centres something `width` pixels wide on the screen
    /// (to the left by half a pixel when it cannot be exact); 0 if it is
    /// wider than the screen.
    pub fn center(&self, width: i32) -> u16 {
        u16::try_from((i32::from(self.width) - width) / 2).unwrap_or(0)
    }

    /// The ids its buttons, toggles and widgets answer with, in order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.elements.iter().filter_map(Element::id)
    }
}

/// The width of a button that fits `label` with [`BUTTON_PADDING`] each
/// side; `None` if the label has a character of unknown width
/// ([`text_width`]).
pub fn button_width(label: &str) -> Option<u16> {
    let text = i32::try_from(text_width(label, false)?).ok()?;
    u16::try_from((text + 2 * BUTTON_PADDING).max(BUTTON_MIN_WIDTH)).ok()
}

/// [`button_width`] of a [`ButtonLook::Main`] button, whose label is twice the
/// size.
pub fn main_button_width(label: &str) -> Option<u16> {
    let text = i32::try_from(text_width(label, false)?).ok()?;
    u16::try_from(ButtonLook::Main.label_scale() * (text + 2 * BUTTON_PADDING)).ok()
}

/// A segment's width: its label and [`SEGMENT_PADDING`] each side.
fn segment_width(label: &str) -> Option<i32> {
    Some(i32::try_from(text_width(label, false)?).ok()? + 2 * SEGMENT_PADDING)
}

/// Whether a segmented choice of `options` options is drawn as `‹ value ›`
/// rather than as segments.
pub fn segments_cycle(options: usize) -> bool {
    options > MAX_SEGMENTS
}

/// The width of a segmented choice of `options`: the segments side by side,
/// each sharing its edge with the next; or, past [`MAX_SEGMENTS`], two
/// small buttons either side of a segment as wide as the widest option,
/// [`WIDGET_GAP`] apart. `None` if an option has a character of unknown
/// width.
pub fn segmented_width<S: AsRef<str>>(options: &[S]) -> Option<u16> {
    let widths: Vec<i32> = options.iter().map(|option| segment_width(option.as_ref())).collect::<Option<_>>()?;
    let width = if segments_cycle(widths.len()) {
        2 * STEP_WIDTH + 2 * WIDGET_GAP + widths.iter().copied().max().unwrap_or(0)
    } else {
        widths.iter().sum::<i32>() - (widths.len() as i32 - 1).max(0)
    };
    u16::try_from(width.max(0)).ok()
}

/// How many cells a bar from `min` to `max`, a cell every `every`, has, if
/// it is drawn as a bar: `None` past [`MAX_BAR_CELLS`]. An `every` under one
/// is taken as one, a `max` under `min` as `min`.
pub fn bar_cells(min: i32, max: i32, every: i32) -> Option<usize> {
    let span = (i64::from(max) - i64::from(min)).max(0);
    let cells = span / i64::from(every.max(1)) + 1;
    usize::try_from(cells).ok().filter(|&cells| cells <= MAX_BAR_CELLS)
}

/// The width of a bar of `cells` cells of `cell` pixels: the cells between
/// a border column each side.
pub fn bar_width(cells: usize, cell: u8) -> i32 {
    cells as i32 * i32::from(cell.max(MIN_CELL_WIDTH)) + 2
}

/// The room a value showing `text` takes between `−` and `+`: as wide as
/// the widest of `min`, `max` and `text`, so the buttons stand still while
/// the number grows, and [`VALUE_GAP`] each side.
pub fn value_slot(min: i32, max: i32, text: &str) -> i32 {
    let width = |text: &str| text_width(text, false).map_or(0, |width| width as i32);
    width(&min.to_string()).max(width(&max.to_string())).max(width(text)) + 2 * VALUE_GAP
}

/// The width of a cell bar from `min` to `max` ([`Element::Cells`]), or,
/// past [`MAX_BAR_CELLS`] values, of `[−] value [+]` with the value
/// showing `text` ([`value_slot`]).
pub fn cells_width(min: i32, max: i32, cell: u8, text: &str) -> u16 {
    let width = match bar_cells(min, max, 1) {
        Some(cells) => bar_width(cells, cell),
        None => 2 * STEP_WIDTH + value_slot(min, max, text),
    };
    width as u16
}

/// The width of a stepper from `min` to `max` ([`Element::Stepper`]) with
/// a bar of a cell every `every`, `cell` pixels a cell, or none: `[−] value
/// [+]` with the value showing `text` ([`value_slot`]); the bar between
/// `[−]` and `[+]`, [`WIDGET_GAP`] each side, the value after them; or
/// `[«] [−] value [+] [»]` when the bar would have more than
/// [`MAX_BAR_CELLS`] cells.
pub fn stepper_width(min: i32, max: i32, bar: Option<(i32, u8)>, text: &str) -> u16 {
    let width = match bar {
        None => 2 * STEP_WIDTH + value_slot(min, max, text),
        Some((every, cell)) => match bar_cells(min, max, every) {
            Some(cells) => 2 * STEP_WIDTH + 2 * WIDGET_GAP + bar_width(cells, cell),
            None => 4 * STEP_WIDTH + 2 * WIDGET_GAP + value_slot(min, max, text),
        },
    };
    width as u16
}

/// Where a cell bar or a stepper draws its value between `−` and `+`
/// rather than after it: the slot's left edge and width ([`value_slot`]);
/// `None` for a widget whose value comes after it, a bar's.
pub fn value_between(element: &Element) -> Option<(i32, i32)> {
    let next = STEP_WIDTH + WIDGET_GAP;
    let (x, min, max, text, fast) = match element {
        Element::Cells { x, min, max, text, .. } if bar_cells(*min, *max, 1).is_none() => (x, min, max, text, false),
        Element::Stepper { x, min, max, text, bar: None, .. } => (x, min, max, text, false),
        Element::Stepper { x, min, max, text, bar: Some(bar), .. } if bar_cells(*min, *max, bar.every).is_none() => {
            (x, min, max, text, true)
        }
        _ => return None,
    };
    let left = i32::from(*x) + if fast { next } else { 0 } + STEP_WIDTH;
    Some((left, value_slot(*min, *max, text)))
}

/// A chip's width: [`CHIP_PADDING`], the tick's room, the label, and the
/// padding again.
fn chip_width(label: &str) -> Option<i32> {
    Some(i32::try_from(text_width(label, false)?).ok()? + 2 * CHIP_PADDING + CHECK_ADVANCE)
}

/// The width of a row of chips for these options, [`CHIP_GAP`] apart;
/// `None` if an option has a character of unknown width.
pub fn chips_width<S: AsRef<str>>(options: impl IntoIterator<Item = S>) -> Option<u16> {
    let widths: Vec<i32> = options.into_iter().map(|option| chip_width(option.as_ref())).collect::<Option<_>>()?;
    let width = widths.iter().sum::<i32>() + CHIP_GAP * (widths.len() as i32 - 1).max(0);
    u16::try_from(width).ok()
}

/// The `x` of each part of a widget from its `x`: a chip, a segment.
/// Each starts where the one before it ends, plus `gap` (negative to
/// overlap).
fn starts(x: i32, widths: &[i32], gap: i32) -> Vec<i32> {
    let mut at = x;
    widths
        .iter()
        .map(|width| {
            let start = at;
            at += width + gap;
            start
        })
        .collect()
}

/// Where each segment of a segmented choice starts, from `x`, and how wide
/// it is: segments share an edge, so each starts a pixel before the last
/// one ends. `None` if an option has a character of unknown width.
pub fn segment_spans<S: AsRef<str>>(x: i32, options: &[S]) -> Option<Vec<(i32, i32)>> {
    let widths: Vec<i32> = options.iter().map(|option| segment_width(option.as_ref())).collect::<Option<_>>()?;
    Some(starts(x, &widths, -1).into_iter().zip(widths).collect())
}

/// Where each chip of a row starts, from `x`, and how wide it is. `None`
/// if an option has a character of unknown width.
pub fn chip_spans<S: AsRef<str>>(x: i32, options: &[S]) -> Option<Vec<(i32, i32)>> {
    let widths: Vec<i32> = options.iter().map(|option| chip_width(option.as_ref())).collect::<Option<_>>()?;
    Some(starts(x, &widths, CHIP_GAP).into_iter().zip(widths).collect())
}

/// What a click on a widget picked, worked out by the host from the part
/// clicked and what the screen showed: the game reads the new value and
/// never a part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// A button, a toggle, or a close: the id is all there is.
    Press,
    /// A segmented choice: the index of the option now picked.
    Option(usize),
    /// A cell bar or a stepper: the value it now asks for, within its range.
    Number(i32),
    /// Chips: the option added to the set or taken from it, by index, and
    /// whether it is in the set now.
    Member {
        /// The option's index.
        index: usize,
        /// Whether it is now in the set.
        on: bool,
    },
    /// A field: the text applied, within its length and of characters
    /// the client lets a player type.
    Text(String),
}

/// A player clicked a button, a toggle or a widget on a screen this phase
/// showed them ([`crate::Room::screen`]), or closed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenClick {
    /// Who.
    pub player: PlayerId,
    /// The screen's [`Screen::id`].
    pub screen: String,
    /// The button, toggle or widget, by its id; `None` when the player
    /// closed the screen (its Close button, or Escape), after which it is
    /// closed. A click leaves the screen open: show it again, changed, to
    /// answer.
    pub element: Option<String>,
    /// What a widget's click picked; [`Pick::Press`] for a button, a toggle
    /// or a close.
    pub pick: Pick,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_fits_its_label() {
        // "Done": D 5, o 5, n 5, e 5 columns, each a pixel more: 24; six
        // each side.
        assert_eq!(button_width("Done"), Some(24 + 12));
        assert_eq!(button_width(""), Some(12));
        assert_eq!(button_width("a\n"), None);
    }

    #[test]
    fn center_halves_what_is_left() {
        let screen = Screen::new("s", "S", 101, 3);
        assert_eq!(screen.center(41), 30);
        assert_eq!(screen.center(40), 30, "60 left over: 30 each side, the extra pixel on the right");
        assert_eq!(screen.center(500), 0);
    }

    #[test]
    fn buttons_toggles_and_widgets_answer_and_an_info_mark_does_not() {
        let screen = Screen::new("s", "S", 300, 9)
            .panel(0, 0, 100, 5)
            .text(4, 1, "hi")
            .button(4, 2, 30, "go", "Go")
            .icon(40, 2, Icon::Star)
            .toggle(4, 3, "sound", "Sound", true)
            .info(60, 3, "What sound is")
            .segmented(4, 4, "mode", "Mode", ["A", "B"], 0)
            .cells(4, 5, "lives", "Lives", 1..=5, 3, 4, "3")
            .stepper(4, 6, "time", "Time", 0..=100, 5, 50, "50 s")
            .chips(4, 7, "blocks", "Blocks", [("Snow", true)])
            .field(4, 8, 80, "name", "Name", "Bob", 16);
        assert_eq!(screen.ids().collect::<Vec<_>>(), ["go", "sound", "mode", "lives", "time", "blocks", "name"]);
    }

    /// Worked by hand from the default font's widths: "Snow" S 6, n 6, o 6,
    /// w 6 (each its columns and a gap) = 24; "Ice" I 4, c 6, e 6 = 16.
    #[test]
    fn widget_widths_are_their_parts() {
        // Segments: 24 + 10 and 16 + 10, sharing one edge: 34 + 26 - 1.
        assert_eq!(segmented_width(&["Snow", "Ice"]), Some(59));
        assert_eq!(segment_spans(10, &["Snow", "Ice"]), Some(vec![(10, 34), (43, 26)]));
        // Six options: two small buttons around the widest segment, two
        // gaps: 22 + 4 + 34.
        let six = ["Snow", "Ice", "a", "b", "c", "d"];
        assert_eq!(segmented_width(&six), Some(60));
        // Chips: 24 + 14 and 16 + 14, three apart.
        assert_eq!(chips_width(["Snow", "Ice"]), Some(38 + 3 + 30));
        assert_eq!(chip_spans(0, &["Snow", "Ice"]), Some(vec![(0, 38), (41, 30)]));
        // Ten cells of four and the two borders; past 32 values the
        // buttons.
        assert_eq!(cells_width(1, 10, 4, "3"), 42);
        // A cell asked one pixel wide is drawn `MIN_CELL_WIDTH`.
        assert_eq!(cells_width(1, 32, 1, "3"), 32 * 3 + 2);
        // Past 32 the buttons around the value, as wide as "33" (12) and
        // four each side.
        assert_eq!(cells_width(1, 33, 1, "3"), 22 + 12 + 8);
        // A stepper: the buttons around the value (0 to 100: "100" is 18),
        // or around a bar of 28 cells of four (10 to 280 every 10), the
        // value after them; or four buttons past 32 cells, around "1000" (24).
        assert_eq!(stepper_width(0, 100, None, "7"), 22 + 18 + 8);
        assert_eq!(stepper_width(0, 100, None, "77777"), 22 + 30 + 8, "a wider text widens the slot");
        assert_eq!(stepper_width(10, 280, Some((10, 4)), "120 s"), 22 + 4 + 114);
        assert_eq!(stepper_width(0, 1000, Some((10, 4)), "5"), 44 + 4 + 24 + 8);
        assert_eq!(segmented_width(&["a\n"]), None);
    }

    #[test]
    fn a_bar_counts_a_cell_per_step_from_its_minimum() {
        assert_eq!(bar_cells(1, 10, 1), Some(10));
        assert_eq!(bar_cells(10, 285, 10), Some(28), "the last cell at 280, under the maximum");
        assert_eq!(bar_cells(5, 1, 1), Some(1), "a maximum under the minimum is the minimum");
        assert_eq!(bar_cells(0, 10, 0), Some(11), "every under one is one");
        assert_eq!(bar_cells(i32::MIN, i32::MAX, 1), None);
    }

    #[test]
    fn tooltips_tips_and_a_bar_go_to_the_last_element_that_takes_them() {
        let screen = Screen::new("s", "S", 200, 5)
            .text(0, 0, "x")
            .tooltip("ignored")
            .button(0, 1, 30, "b", "B")
            .tooltip("press it")
            .stepper(0, 2, "t", "T", 0..=100, 5, 50, "50")
            .tips(["ignored"])
            .bar(10, 3)
            .tips(["0", "10"])
            .info(0, 3, "first")
            .tooltip("second");
        assert_eq!(screen.elements[0], Element::Text { x: 0, row: 0, text: "x".into(), color: None });
        assert_eq!(screen.elements[1].tooltip(), Some("press it"));
        let Element::Stepper { bar: Some(bar), .. } = &screen.elements[2] else { panic!("a stepper with a bar") };
        assert_eq!(bar, &Bar { every: 10, cell: 3, tips: vec!["0".into(), "10".into()] });
        assert_eq!(screen.elements[3].tooltip(), Some("second"));
    }
}
