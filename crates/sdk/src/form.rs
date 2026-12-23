//! Forms: a page of text, inputs and buttons that the host shows a player
//! as a client dialog, and that answers with every input's value at each
//! press. The SDK's own room menu is built of them (`settings_menu.rs`);
//! the host never knows what a form is for.
//!
//! A form is plain data ([`Form`]), its words already rendered, sent in a
//! version per language ([`crate::PerLang`]) with the same ids in each, as
//! a menu is. The host trusts an answer only for the form this player has
//! open, only with one of its buttons, and only with values its inputs
//! could hold (a toggle on or off, a number in its range, an option it
//! offered); the SDK in turn checks every value against the setting it is
//! for. How a form is drawn is the host's business: a vanilla dialog with
//! its own inputs, or, for a player whose client has the room's resource
//! pack, a drawn page of the widget kit ([`crate::Screen`]) with the same
//! inputs, answering one click at a time.
//!
//! A grid of buttons may be a board rather than a list of choices: one
//! column per thing (a team), a heading on top, entries under it, and the
//! buttons that act on them under those ([`FormButtonKind`],
//! [`FormButton::color`]). A button with a colour is a heading that takes a
//! click (a team to open, a team to move a player to); a label with one, a
//! heading that does not. A renderer that has no look for a part of it
//! draws it as a plain button; only [`FormButtonKind::Label`] and
//! [`FormButtonKind::Note`] change what it may do, since neither is ever
//! pressed.
//!
//! A page built round one thing to do says which button that is
//! ([`Form::main`]), what stands right above it ([`Form::foot`]), and the
//! small button that belongs to its first row ([`Form::corner`]); and a grid
//! whose buttons go together by what they are about says where each of its
//! rows ends ([`FormButton::ends_row`]). Each is a place on the page and not a
//! look, and a form that names none of them is the grid it always was. A
//! renderer with no such place puts the corner's button and the main one after
//! the grid's, in that order.
//!
//! An answer carries values as a renderer has them: a dialog sends every
//! input at once with each press, its exit and Escape included; a renderer
//! whose controls answer one click at a time (a stepper, a cycling button)
//! sends the one value it changed with [`FormAction::Edit`], and none with a
//! button. Whoever reads answers takes any subset of the inputs, and takes it
//! as the player's word at once: no renderer has a button that keeps them.
//!
//! An input whose change waits for a moment says so in its note
//! ([`FormNote`]): a renderer with room beside the control puts the short
//! words there, one without lists what waits under the body
//! ([`Form::waiting_lines`]).
//!
//! A choice of many options (past eight, the room's `MAX_INLINE_OPTIONS`)
//! is shown as a row saying its value that opens a page of every option, the
//! picker, which the host runs: a pick comes back as an
//! [`FormAction::Edit`] setting it, with every input's value when the
//! renderer is a dialog; leaving the picker without a pick may give those
//! values back unchanged. The form declares its choice as any other and
//! never sees the picker.

use crate::PlayerId;
use crate::display::Color;
use crate::link::Link;
use crate::settings::Applies;

/// A page shown to one player: a title, lines of text, inputs, and buttons
/// under them, with one button below the rest that leaves. See the module
/// docs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Form {
    /// The SDK's name for this page; [`FormAnswer::form`] carries it back.
    pub id: String,
    /// The heading.
    pub title: String,
    /// Lines of text between the heading and the inputs, drawn as one
    /// block; an empty line is a gap.
    pub body: Vec<FormLine>,
    /// What the tooltips of other pages say, for a renderer that has none to
    /// give an input or a line ([`FormInput::doc`], [`FormLine::doc`]): it
    /// shows these after the body, a gap between, and one with tooltips leaves
    /// them out.
    pub untipped: Vec<FormLine>,
    /// What the player fills in, in order.
    pub inputs: Vec<FormInput>,
    /// Lines that head some of the inputs, each over the one of its key and
    /// so over those after it. A renderer that can put nothing between two
    /// inputs shows them after the body.
    pub heads: Vec<(String, FormLine)>,
    /// A small button at the right end of the first input's row, about the
    /// inputs as a whole (Undo). One that has nothing to do now is
    /// [`FormButtonState::Absent`]: its place is kept, so that it comes and goes
    /// and nothing moves.
    pub corner: Option<FormButton>,
    /// The buttons, in reading order.
    pub buttons: Vec<FormButton>,
    /// How many columns the buttons are laid out in; where a button ends its
    /// row ([`FormButton::ends_row`]), only for a renderer whose grid has no
    /// other rows.
    pub columns: u8,
    /// Lines under the buttons, right above the main one: what there is to
    /// know before pressing it. With no main button, the page's last lines.
    pub foot: Vec<FormLine>,
    /// The button the page is for, under everything else and larger than the
    /// rest. One that can do nothing now is [`FormButtonState::Off`].
    pub main: Option<FormButton>,
    /// The button below the others, which Escape presses too: a way back,
    /// answering with its id. `None`: the host's own Close, which closes the
    /// form ([`FormAction::Closed`]). A dialog of inputs says Done in the
    /// place of either and answers with their values too.
    pub exit: Option<FormButton>,
}

impl Form {
    /// Every button of it, pressed or not: the grid's, the corner's, the main
    /// one and the exit, in that order.
    pub fn every_button(&self) -> impl Iterator<Item = &FormButton> {
        self.buttons.iter().chain(&self.corner).chain(&self.main).chain(&self.exit)
    }

    /// The ids its buttons answer with, the exit's included, in order: a
    /// [`FormButtonKind::Label`] or a [`FormButtonKind::Note`] answers
    /// nothing and is not among them, nor is a button that is absent, opens
    /// a page or copies.
    pub fn button_ids(&self) -> impl Iterator<Item = &str> {
        self.every_button().filter(|button| button.answers()).map(|button| button.id.as_str())
    }

    /// What waits among the inputs, for a renderer with no place beside a
    /// control, to put after the body: for each moment, the soonest first, a
    /// gap, its heading and a line for each input waiting for it, muted. Empty
    /// when nothing waits.
    pub fn waiting_lines(&self) -> Vec<FormLine> {
        let notes = self.inputs.iter().filter_map(|input| input.note.as_ref());
        let mut waiting: Vec<(&FormNote, &String)> =
            notes.filter_map(|note| Some((note, note.line.as_ref()?))).collect();
        waiting.sort_by_key(|(note, _)| note.when);
        let muted = |text: &String| FormLine { tone: Tone::Muted, ..FormLine::plain(text.as_str()) };
        let mut lines = Vec::new();
        for group in waiting.chunk_by(|(one, _), (other, _)| one.when == other.when) {
            lines.extend([FormLine::plain(""), muted(&group[0].0.heading)]);
            lines.extend(group.iter().map(|(_, line)| muted(line)));
        }
        lines
    }
}

/// One input of a [`Form`].
#[derive(Debug, Clone, PartialEq)]
pub struct FormInput {
    /// The name its value comes back under: `[A-Za-z0-9_]`, as the client
    /// wants it.
    pub key: String,
    /// What it is called beside the control.
    pub label: String,
    /// What it is for, if it can be said: a renderer that has room beside
    /// the label shows it on hover (an info mark after the label). A
    /// vanilla dialog's input has no tooltip and nothing can sit beside
    /// it, so that renderer ignores it. May hold line breaks.
    pub doc: Option<String>,
    /// What it takes, and what it holds when shown.
    pub kind: FormInputKind,
    /// When a change to it takes effect, if not at once.
    pub note: Option<FormNote>,
}

/// When a change to a [`FormInput`] takes effect. An input has one whether or
/// not a value of its waits now ([`FormNote::line`]), so a renderer can keep
/// the place beside the control: the first change then moves nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormNote {
    /// The moment: notes of the same one are listed together.
    pub when: Applies,
    /// The moment in a few words, for beside the control.
    pub words: String,
    /// The moment as a heading over the lines of what waits for it.
    pub heading: String,
    /// What waits, as a line of its own; `None` while nothing does, and then
    /// the note is not shown.
    pub line: Option<String>,
}

/// What a [`FormInput`] takes.
#[derive(Debug, Clone, PartialEq)]
pub enum FormInputKind {
    /// On or off.
    Toggle {
        /// Whether it shows as on.
        on: bool,
    },
    /// A number from `min` to `max`.
    Number {
        /// The least it takes.
        min: f64,
        /// The most it takes.
        max: f64,
        /// The increment the control moves by; continuous without one.
        step: Option<f64>,
        /// What it shows.
        value: f64,
    },
    /// One of a list of options.
    Choice {
        /// Every option, in the order shown.
        options: Vec<FormOption>,
        /// The option shown chosen, by its id.
        selected: String,
    },
    /// A line of text, which only a dialog can take: a form with one is a
    /// dialog for everybody. What is typed counts with a button alone: the
    /// exit leaves without it, and says so rather than Done.
    Text {
        /// What it holds when shown.
        value: String,
        /// The longest it takes, in UTF-16 units, as the client counts.
        longest: usize,
    },
}

/// One option of a [`FormInputKind::Choice`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormOption {
    /// What the answer carries.
    pub id: String,
    /// What the player reads.
    pub label: String,
}

/// A button of a [`Form`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormButton {
    /// What the answer carries.
    pub id: String,
    /// What it says.
    pub label: String,
    /// Drawn to stand out: what the page is for.
    pub primary: bool,
    /// What hovering it shows, if anything: the one place a dialog can say
    /// more about a choice than its label (an input has no tooltip and
    /// nothing can sit beside it). May hold line breaks.
    pub tooltip: Option<String>,
    /// What it is in a board: a button, an entry to pick, or a label.
    pub kind: FormButtonKind,
    /// The colour of what it stands for (a team's heading), if it has one:
    /// a renderer draws it in that colour, or ignores it.
    pub color: Option<Color>,
    /// Whether it can be pressed now.
    pub state: FormButtonState,
    /// Whether it is the last of its row in the grid: the next button starts
    /// another. Once one button says so, the rows are what the buttons say and
    /// each fills the page's width, however many stand in it.
    pub ends_row: bool,
    /// The page it opens in the player's browser. The client does that by
    /// itself: a press of such a button answers nothing.
    pub opens: Option<Link>,
    /// Whether a press puts its label on the player's clipboard. The client
    /// does that by itself too, without a word.
    pub copies: bool,
}

/// Whether a [`FormButton`] can be pressed now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FormButtonState {
    /// Yes.
    #[default]
    Ready,
    /// It stands in its place and can do nothing now: a press answers all the
    /// same, and whoever reads it says why. For [`Form::main`]; a renderer that
    /// cannot show it so leaves it out.
    Off,
    /// It is not there, and its place is kept. It answers nothing. For
    /// [`Form::corner`].
    Absent,
}

/// What a [`FormButton`] is, in a grid that is a board: see the module
/// docs. Everything but [`FormButtonKind::Label`] and
/// [`FormButtonKind::Note`] answers when pressed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FormButtonKind {
    /// A button: pressed, it answers with its id.
    #[default]
    Press,
    /// An entry of a list the player picks one from (a name, to move it):
    /// pressed, it answers as a button does. A renderer may draw it as a
    /// row of a list rather than as a button, the one picked marked.
    Pick {
        /// Whether it is the one picked now.
        picked: bool,
    },
    /// Shown, never pressed: a heading, an entry the player may not pick,
    /// an empty place that keeps a column's rows in line (a row of the list
    /// above it, or nothing where no list is above it). Its id is the
    /// form's own name for it and never comes back: the host takes no
    /// answer with it ([`Form::button_ids`]).
    Label,
    /// Shown, never pressed, as a muted line of a list: what the list
    /// leaves out ("6 more"), or that it is empty. Its id comes back no more
    /// than a label's.
    Note,
}

impl FormButtonKind {
    /// Whether a button of this kind answers when pressed.
    pub fn answers(self) -> bool {
        !matches!(self, FormButtonKind::Label | FormButtonKind::Note)
    }
}

impl FormButton {
    /// A plain button.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            primary: false,
            tooltip: None,
            kind: FormButtonKind::Press,
            color: None,
            state: FormButtonState::Ready,
            ends_row: false,
            opens: None,
            copies: false,
        }
    }

    /// Whether a press on it is an answer.
    pub fn answers(&self) -> bool {
        self.kind.answers() && self.state != FormButtonState::Absent && self.opens.is_none() && !self.copies
    }

    /// The same button, opening a page ([`FormButton::opens`]).
    pub fn opens(mut self, link: Link) -> Self {
        self.opens = Some(link);
        self
    }

    /// The same button in a [`FormButtonState`].
    pub fn state(mut self, state: FormButtonState) -> Self {
        self.state = state;
        self
    }

    /// The same button as a [`FormButtonKind`].
    pub fn kind(mut self, kind: FormButtonKind) -> Self {
        self.kind = kind;
        self
    }

    /// The same button in a colour ([`FormButton::color`]).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// The same button, with a tooltip.
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// The same button, standing out.
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }
}

/// A player pressed a button of the form the host showed them and still
/// had open, or closed it, or changed a value.
#[derive(Debug, Clone, PartialEq)]
pub struct FormAnswer {
    /// Who.
    pub player: PlayerId,
    /// The form's [`Form::id`].
    pub form: String,
    /// What they did.
    pub action: FormAction,
    /// Values of the form's inputs, by key: every input for a dialog's
    /// press, exit or close; the one changed for [`FormAction::Edit`]; none
    /// for a button of a renderer that answers one click at a time. Each is
    /// one its input could hold.
    pub values: Vec<(String, FormValue)>,
}

/// What a [`FormAnswer`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormAction {
    /// Pressed a button, by its id.
    Button(String),
    /// Changed values without pressing anything: what a renderer whose
    /// controls answer one click at a time sends. The form stays open.
    Edit,
    /// Closed it: the host's Close, or Escape when the form has no exit
    /// button. The form is closed now.
    Closed,
}

/// A value an input answered with.
#[derive(Debug, Clone, PartialEq)]
pub enum FormValue {
    /// A [`FormInputKind::Toggle`]'s.
    Toggle(bool),
    /// A [`FormInputKind::Number`]'s, inside its range.
    Number(f64),
    /// A [`FormInputKind::Choice`]'s: one of its options' ids.
    Choice(String),
    /// A [`FormInputKind::Text`]'s, no longer than it takes: a player's words.
    Text(String),
}

/// One line of a form's text, with its tone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormLine {
    /// The words, rendered in the reader's language.
    pub text: String,
    /// How it stands out.
    pub tone: Tone,
    /// How many times in a row this same result was shown before: the host
    /// gives each repeat another shade, so pressing again and getting the
    /// same answer still visibly answers.
    pub repeat: u8,
    /// More about it, for a renderer that can show it on hover, as
    /// [`FormInput::doc`].
    pub doc: Option<String>,
}

impl FormLine {
    /// A plain line.
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), tone: Tone::Plain, repeat: 0, doc: None }
    }
}

/// Lines compare with their words, whatever their tone: tests read pages
/// as text.
impl PartialEq<&str> for FormLine {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

/// How a line stands out. The host gives each its look (a colour, a mark
/// before it); the words stay the game's, free of marks, in every language.
/// Success, Warning and Failure are the levels the pre-start check will use
/// too, so a result and a check read alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    /// The main text.
    #[default]
    Plain,
    /// Secondary: facts beside the main text.
    Muted,
    /// It worked.
    Success,
    /// It worked, or nothing happened, and something is worth a look.
    Warning,
    /// It did not work.
    Failure,
}
