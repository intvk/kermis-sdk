//! A page of the room menu before it is rendered for a player: a [`Form`]
//! whose words are still texts.

use super::*;

/// A page before it is rendered: its words as texts. See [`Form`] for the
/// parts of the same name.
pub(super) struct Sheet {
    pub title: Text,
    pub body: Vec<SheetLine>,
    /// [`Form::untipped`].
    pub untipped: Vec<SheetLine>,
    pub inputs: Vec<SheetInput>,
    pub corner: Option<SheetButton>,
    pub buttons: Vec<SheetButton>,
    pub columns: u8,
    /// Each line with its tone and how often it repeats (`FormLine::repeat`).
    pub foot: Vec<(Tone, Text, u8)>,
    pub main: Option<SheetButton>,
    /// A Back button below the rest; without it, the host's Close.
    pub back: bool,
    /// What Back says, if not "Back".
    pub back_label: Option<Text>,
}

/// A [`FormLine`] before it is rendered.
pub(super) struct SheetLine {
    pub tone: Tone,
    pub text: Text,
    pub repeat: u8,
    pub doc: Option<Text>,
}

impl From<(Tone, Text, u8)> for SheetLine {
    fn from((tone, text, repeat): (Tone, Text, u8)) -> Self {
        Self { tone, text, repeat, doc: None }
    }
}

/// An input before it is rendered: what it is called, what it takes and shows,
/// and when a change to it takes effect, if not at once.
pub(super) struct SheetInput {
    pub key: String,
    pub label: Text,
    pub doc: Text,
    pub kind: SheetInputKind,
    pub note: Option<SheetNote>,
}

/// A [`FormInputKind`] before it is rendered.
pub(super) enum SheetInputKind {
    /// One with no words of its own to translate: a toggle, a number, a text.
    Ready(FormInputKind),
    /// Each option's id and words, and the one shown chosen.
    Choice { options: Vec<(String, Text)>, selected: String },
}

/// A [`FormNote`] before it is rendered.
pub(super) struct SheetNote {
    pub when: Applies,
    /// What waits, if anything does.
    pub line: Option<Text>,
}

/// A button before it is rendered.
pub(super) struct SheetButton {
    pub id: String,
    pub label: Text,
    /// Whether it stands out.
    pub primary: bool,
    /// What hovering it shows.
    pub tooltip: Option<Text>,
    /// What it is in a board ([`FormButtonKind`]).
    pub kind: FormButtonKind,
    /// Its colour, if it has one.
    pub color: Option<Color>,
    pub state: FormButtonState,
    pub ends_row: bool,
    /// [`FormButton::copies`].
    pub copies: bool,
}

impl SheetButton {
    pub fn new(id: impl Into<String>, label: Text, primary: bool) -> Self {
        SheetButton {
            id: id.into(),
            label,
            primary,
            tooltip: None,
            kind: FormButtonKind::Press,
            color: None,
            state: FormButtonState::Ready,
            ends_row: false,
            copies: false,
        }
    }

    pub fn copies(mut self) -> Self {
        self.copies = true;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn kind(mut self, kind: FormButtonKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn tooltip(mut self, tooltip: Text) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    pub fn state(mut self, state: FormButtonState) -> Self {
        self.state = state;
        self
    }

    pub fn render(&self, say: &dyn Fn(&Text) -> String) -> FormButton {
        FormButton {
            id: self.id.clone(),
            label: say(&self.label),
            primary: self.primary,
            tooltip: self.tooltip.as_ref().map(say),
            kind: self.kind,
            color: self.color,
            state: self.state,
            ends_row: self.ends_row,
            opens: None,
            copies: self.copies,
        }
    }
}

impl Sheet {
    pub fn new(title: Text) -> Self {
        Sheet {
            title,
            body: Vec::new(),
            untipped: Vec::new(),
            inputs: Vec::new(),
            corner: None,
            buttons: Vec::new(),
            columns: 2,
            foot: Vec::new(),
            main: None,
            back: false,
            back_label: None,
        }
    }

    /// A plain line of text.
    pub fn line(&mut self, text: Text) {
        self.line_as(Tone::Plain, text);
    }

    /// A line in a tone.
    pub fn line_as(&mut self, tone: Tone, text: Text) {
        self.body.push((tone, text, 0).into());
    }

    /// A plain line with more to say on hover.
    pub fn line_doc(&mut self, text: Text, doc: Text) {
        self.body.push(SheetLine { doc: Some(doc), ..(Tone::Plain, text, 0).into() });
    }

    /// Buttons that go together, as a row of the grid.
    pub fn row(&mut self, buttons: Vec<SheetButton>) {
        self.buttons.extend(buttons);
        if let Some(last) = self.buttons.last_mut() {
            last.ends_row = true;
        }
    }

    /// The page in one language.
    pub fn render(&self, id: String, strings: &Strings, lang: Lang) -> Form {
        let say = |text: &Text| strings.text(lang, text);
        let lines = |lines: &[SheetLine]| {
            let line = |SheetLine { tone, text, repeat, doc }: &SheetLine| FormLine {
                text: say(text),
                tone: *tone,
                repeat: *repeat,
                doc: doc.as_ref().map(say),
            };
            lines.iter().map(line).collect()
        };
        let foot = self.foot.iter();
        let inputs = self
            .inputs
            .iter()
            .map(|SheetInput { key, label, doc, kind, note }| FormInput {
                key: key.clone(),
                label: say(label),
                doc: Some(say(doc)),
                kind: match kind {
                    SheetInputKind::Ready(kind) => kind.clone(),
                    SheetInputKind::Choice { options, selected } => FormInputKind::Choice {
                        options: options
                            .iter()
                            .map(|(id, label)| FormOption { id: id.clone(), label: say(label) })
                            .collect(),
                        selected: selected.clone(),
                    },
                },
                note: note.as_ref().map(|SheetNote { when, line }| FormNote {
                    when: *when,
                    words: say(&Live::when_short(*when)),
                    heading: say(&tr!("kermis.global.menu.pending_group", when = Live::from_when(*when))),
                    line: line.as_ref().map(say),
                }),
            })
            .collect();
        Form {
            id,
            title: say(&self.title),
            body: lines(&self.body),
            untipped: lines(&self.untipped),
            inputs,
            heads: Vec::new(),
            corner: self.corner.as_ref().map(|button| button.render(&say)),
            buttons: self.buttons.iter().map(|button| button.render(&say)).collect(),
            columns: self.columns,
            foot: foot
                .map(|(tone, text, repeat)| FormLine { text: say(text), tone: *tone, repeat: *repeat, doc: None })
                .collect(),
            main: self.main.as_ref().map(|button| button.render(&say)),
            exit: self.back.then(|| {
                let label = self.back_label.clone().unwrap_or_else(|| tr!("kermis.global.menu.back"));
                FormButton::new(BACK, say(&label))
            }),
        }
    }
}
