//! [`Line`]: a rendered text with the players' names in it told apart.

/// A rendered line, in pieces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    /// The pieces in order: no two of words in a row, and none empty.
    pub spans: Vec<Span>,
}

/// A piece of a [`Line`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    /// Words.
    Words(String),
    /// A player's name.
    Name(String),
}

impl Span {
    /// What it says.
    pub fn as_str(&self) -> &str {
        match self {
            Span::Words(words) | Span::Name(words) => words,
        }
    }
}

impl Line {
    /// More words at the end.
    pub fn words(&mut self, more: &str) {
        match self.spans.last_mut() {
            _ if more.is_empty() => {}
            Some(Span::Words(words)) => words.push_str(more),
            _ => self.spans.push(Span::Words(more.to_string())),
        }
    }

    /// A player's name at the end.
    pub fn name(&mut self, name: &str) {
        if !name.is_empty() {
            self.spans.push(Span::Name(name.to_string()));
        }
    }

    /// Another line at the end of this one.
    pub fn line(&mut self, more: &Line) {
        for span in &more.spans {
            match span {
                Span::Words(words) => self.words(words),
                Span::Name(name) => self.name(name),
            }
        }
    }

    /// The whole line as one string.
    pub fn text(&self) -> String {
        self.spans.iter().map(Span::as_str).collect()
    }
}

impl From<String> for Line {
    fn from(words: String) -> Self {
        let mut line = Line::default();
        line.words(&words);
        line
    }
}
