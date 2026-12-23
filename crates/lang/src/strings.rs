//! The string files and [`Strings`], which renders a [`Text`] in a
//! [`Lang`].
//!
//! # The files
//!
//! Each language's strings are one flat JSON object of string values, the
//! key naming the line and the value its words. Whoever has words of its
//! own compiles its files in
//! ([`crate::lang_files!`]): no process reads them at run time, as a room may
//! read no files (plan §4.4). They are read here, by a reader of exactly that
//! shape (objects of strings, with JSON's escapes), since this crate takes
//! no dependencies.
//!
//! - **Placeholders** are named, `{name}`, so a translation may put them in
//!   another order; `{{` and `}}` are a literal brace.
//! - **Plurals** are sibling keys with a form after `#`:
//!   `kermis.game.spleef.lives#one`, `#few`, `#many`, `#other`. The value
//!   named `count` ([`crate::tr!`]'s `count = n`) picks the form by the
//!   language's rule (CLDR's, `languages.rs`): English has *one* (1) and
//!   *other*; Russian *one* (21, 31, not 11), *few* (2–4, 22–24, not 12–14),
//!   *many* (the rest of the whole numbers) and *other* (fractions). A form
//!   the file lacks falls back to `#other`, then to English. A key written in
//!   forms has an `#other` in each file that has it at all.
//! - **Namespaces.** Each set of files has a prefix, and a file holding any
//!   other key is refused, naming the key. The sets never meet: a key is
//!   looked up in the table its prefix names, so a game cannot replace one
//!   of the SDK's lines, only use it.
//! - **Languages.** A file is for the language of its name. One that this
//!   process does not speak is left unread: it waits for the day it does.
//!
//! # Missing strings
//!
//! A key missing in a language shows the English line, and a key missing in
//! English too shows its last segment: never a bare key. Each is noted once
//! per key for the log ([`Strings::take_notes`]) — a warning for a
//! missing translation, an error for a missing English line — not once per
//! send: a line broadcast every second would flood the log. A language with
//! no file at all is noted once. The English side is what `check_strings`
//! (feature `testing`) keeps complete.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use crate::lang::Lang;
use crate::line::Line;
use crate::plurals::{OTHER, PLURAL_FORMS};
use crate::text::{Arg, Text};

/// A string file, read: its lines by key.
pub type Table = BTreeMap<String, Template>;

/// Renders [`Text`]s from language files, each set of files with a prefix of
/// its own that all of its keys have.
///
/// Shared by reference across threads (the room renders its own lines while
/// players log in), so what it notes for the log sits behind a lock.
#[derive(Default)]
pub struct Strings {
    /// Each prefix with its strings.
    tables: Vec<(String, Tables)>,
    notes: Mutex<Notes>,
}

/// One table per language, in [`Lang::all`]'s order; `None` for a language
/// with no file.
#[derive(Clone)]
struct Tables(Vec<Option<Arc<Table>>>);

#[derive(Default)]
struct Notes {
    /// What was noted already, by key and language: once each.
    seen: BTreeSet<(String, Lang)>,
    /// Lines for the log not yet taken.
    pending: Vec<String>,
}

impl std::fmt::Debug for Strings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let prefixes: Vec<&str> = self.tables.iter().map(|(prefix, _)| prefix.as_str()).collect();
        f.debug_struct("Strings").field("prefixes", &prefixes).finish_non_exhaustive()
    }
}

impl Strings {
    /// The strings of `files`, each by the code of its language, every key of
    /// theirs under `prefix`. What is wrong with a file is the error, naming
    /// it.
    pub fn new(prefix: &str, files: &[(&str, &str)]) -> Result<Strings, String> {
        Strings::default().and(prefix, files)
    }

    /// These and the strings of more files, under another prefix.
    pub fn and(mut self, prefix: &str, files: &[(&str, &str)]) -> Result<Strings, String> {
        let mut tables = Tables(vec![None; Lang::all().len()]);
        for (lang, table) in read_files(prefix, files)? {
            tables.0[lang.index()] = Some(Arc::new(table));
        }
        self.tables.push((prefix.to_string(), tables));
        Ok(self)
    }

    /// These with the lines of newer files put over the ones under `prefix`,
    /// for code that is older than the files.
    ///
    /// A line goes over the one before it key by key, so a key the newer
    /// files have no more keeps the line it had. So does one whose newer line
    /// has a placeholder the English line had not: the code gives no value
    /// for it, and the player would read `{name}`. In a language that had no
    /// line of its own that comes to the English one.
    pub fn renewed(mut self, prefix: &str, files: &[(&str, &str)]) -> Result<Strings, String> {
        let newer = read_files(prefix, files)?;
        let Some((_, tables)) = self.tables.iter_mut().find(|(known, _)| known == prefix) else {
            return self.and(prefix, files);
        };
        let given = tables.0[Lang::En.index()].as_deref().map(names_by_key).unwrap_or_default();
        for (lang, newer) in newer {
            let fits = |(key, names): (&String, &BTreeSet<String>)| {
                given.get(key).is_none_or(|given| names.is_subset(given)).then(|| key.clone())
            };
            let fitting: BTreeSet<String> = names_by_key(&newer).iter().filter_map(fits).collect();
            let table = Arc::make_mut(tables.0[lang.index()].get_or_insert_default());
            // By the whole key: a line written in forms may have been one
            // without, or in other forms.
            table.retain(|key, _| !fitting.contains(base(key)));
            table.extend(newer.into_iter().filter(|(key, _)| fitting.contains(base(key))));
        }
        Ok(self)
    }

    /// The same strings, with nothing noted: reading files is dearer than
    /// sharing what was read.
    pub fn share(&self) -> Strings {
        Strings { tables: self.tables.clone(), notes: Mutex::default() }
    }

    /// A text in a language: its line in that language, with its values
    /// put in, or the fallback the module docs describe. A plain text is
    /// its words.
    pub fn text(&self, lang: Lang, text: &Text) -> String {
        self.line(lang, text).text()
    }

    /// [`Strings::text`] in pieces, the players' names in it apart from the
    /// words: what an answer in chat is made of.
    pub fn line(&self, lang: Lang, text: &Text) -> Line {
        let Some(key) = text.key() else { return text.words(lang).to_string().into() };
        let found = self.tables_for(key);
        let count = text.arg_value("count");
        for tried in [lang, Lang::En] {
            let Some((prefix, tables)) = found else { break };
            let Some(template) = tables.find(tried, key, count) else { continue };
            if tried != lang && tables.0[lang.index()].is_none() {
                self.note(prefix, lang, || format!("{prefix}*: no lang/{}.json; English shown", lang.code()));
            } else if tried != lang {
                self.note(key, lang, || format!("{key}: no {} text; English shown", lang.code()));
            }
            return template.fill(
                text,
                |value, line| self.write(lang, value, line),
                |name| self.note(key, Lang::En, || format!("{key}: no value for {{{name}}}; shown as it is")),
            );
        }
        let segment = key.rsplit('.').next().unwrap_or(key);
        self.note(key, Lang::En, || format!("error: {key}: no English text; shown as {segment:?}"));
        segment.to_string().into()
    }

    /// What was noted for the log since the last call, each problem once
    /// per room: a missing translation, a missing English line, a missing
    /// value. Whoever renders drains it into their log.
    pub fn take_notes(&self) -> Vec<String> {
        std::mem::take(&mut self.notes.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).pending)
    }

    /// Whether a key has a line of its own in a language (its `#other`,
    /// for a key written in forms), without falling back to English.
    pub fn has(&self, lang: Lang, key: &str) -> bool {
        self.tables_for(key).is_some_and(|(_, tables)| tables.find(lang, key, None).is_some())
    }

    /// A value at the end of a line, as a text in `lang` shows it.
    fn write(&self, lang: Lang, value: &Arg, line: &mut Line) {
        match value {
            Arg::Str(words) => line.words(words),
            Arg::Int(number) => line.words(&number.to_string()),
            Arg::Num(number) => line.words(&number.to_string()),
            Arg::Text(text) => line.line(&self.line(lang, text)),
            Arg::Names(names) => {
                for (at, name) in names.iter().enumerate() {
                    if at > 0 {
                        line.words(", ");
                    }
                    line.name(name);
                }
            }
        }
    }

    fn tables_for(&self, key: &str) -> Option<&(String, Tables)> {
        self.tables.iter().find(|(prefix, _)| key.starts_with(prefix.as_str()))
    }

    fn note(&self, key: &str, lang: Lang, line: impl FnOnce() -> String) {
        let mut notes = self.notes.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if notes.seen.insert((key.to_string(), lang)) {
            notes.pending.push(line());
        }
    }
}

impl Tables {
    /// The line for a key in one language: the form `count` picks, else
    /// `#other`, else the key's own line.
    fn find(&self, lang: Lang, key: &str, count: Option<&Arg>) -> Option<&Template> {
        let table = self.0[lang.index()].as_deref()?;
        if let Some(count) = count
            && let Some(form) = table.get(&format!("{key}#{}", plural_form(lang, count)))
        {
            return Some(form);
        }
        table.get(&format!("{key}#other")).or_else(|| table.get(key))
    }
}

/// The files of the languages spoken here, read.
fn read_files(prefix: &str, files: &[(&str, &str)]) -> Result<Vec<(Lang, Table)>, String> {
    let spoken = files.iter().filter_map(|&(code, source)| Some((Lang::of_code(code)?, source)));
    let read = |(lang, source): (Lang, &str)| match read_table(source, prefix) {
        Ok(table) => Ok((lang, table)),
        Err(error) => Err(format!("lang/{}.json: {error}", lang.code())),
    };
    spoken.map(read).collect()
}

/// A key without its plural form.
pub(crate) fn base(key: &str) -> &str {
    key.split_once('#').map_or(key, |(base, _)| base)
}

/// The placeholders of each key, those of all its forms together.
pub(crate) fn names_by_key(table: &Table) -> BTreeMap<String, BTreeSet<String>> {
    let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (key, template) in table {
        names.entry(base(key).to_string()).or_default().extend(template.names().into_iter().map(str::to_string));
    }
    names
}

/// What a language's file lacks of a line that English has: the key itself,
/// or, of one English writes in forms, each form the language has.
pub(crate) fn lacking(lang: Lang, table: &Table, key: &str, in_forms: bool) -> Vec<String> {
    let has = |key: &String| table.contains_key(key);
    if in_forms {
        return lang.spoken().plurals.forms().map(|form| format!("{key}#{form}")).filter(|key| !has(key)).collect();
    }
    let whole = key.to_string();
    if has(&whole) || has(&format!("{key}#{OTHER}")) { Vec::new() } else { vec![whole] }
}

/// Whether a key is a doc line of a setting or of one of its options
/// (`kermis.game.<id>.setting.<key>.doc`,
/// `kermis.game.<id>.choice.<key>.<option>.doc`). They are the longest lines
/// a game has, and may stay in English.
pub(crate) fn is_doc(key: &str) -> bool {
    key.ends_with(".doc") && (key.contains(".setting.") || key.contains(".choice."))
}

/// The keys of the English file that another language's has no line for,
/// settings' doc lines left out.
pub fn missing_lines(lang: Lang, english: &Table, table: &Table) -> Vec<String> {
    let keys: BTreeSet<&str> = english.keys().map(|key| base(key)).filter(|key| !is_doc(key)).collect();
    keys.into_iter().flat_map(|key| lacking(lang, table, key, !english.contains_key(key))).collect()
}

/// One string file, every key under `prefix`, every line a template, every
/// key in forms with its `#other`.
pub fn read_table(source: &str, prefix: &str) -> Result<Table, String> {
    let mut table = BTreeMap::new();
    for (key, value) in read_object(source)? {
        let base = check_key(&key)?;
        if !base.starts_with(prefix) || base.len() == prefix.len() {
            return Err(format!("key {key:?} is outside {prefix}…"));
        }
        let template = Template::parse(&value).map_err(|error| format!("key {key:?}: {error}"))?;
        table.insert(key, template);
    }
    for key in table.keys() {
        if let Some((base, _)) = key.split_once('#') {
            if table.contains_key(base) {
                return Err(format!("key {base:?} is written both whole and in forms"));
            }
            if !table.contains_key(&format!("{base}#other")) {
                return Err(format!("key {base:?} is written in forms but has no {base}#other"));
            }
        }
    }
    Ok(table)
}

/// A key's base, without its plural form; an error for a key that is
/// empty, holds anything but `[a-z0-9_.-]` before its form, or names a form
/// that is none of [`PLURAL_FORMS`].
fn check_key(key: &str) -> Result<&str, String> {
    let (base, form) = match key.split_once('#') {
        Some((base, form)) => (base, Some(form)),
        None => (key, None),
    };
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-');
    if base.is_empty() || !base.chars().all(allowed) {
        return Err(format!("key {key:?}: not [a-z0-9_.-] (and a plural form after #)"));
    }
    if let Some(form) = form
        && !PLURAL_FORMS.contains(&form)
    {
        return Err(format!("key {key:?}: #{form} is no plural form ({})", PLURAL_FORMS.join(", ")));
    }
    Ok(base)
}

/// The plural form `count` takes in a language (CLDR's cardinal rules). A
/// value that is no whole number — a fraction, words that are no number —
/// is *other*.
pub(crate) fn plural_form(lang: Lang, count: &Arg) -> &'static str {
    let whole = match count {
        Arg::Int(number) => Some(*number),
        // Exact below 2^53, where every f64 that is whole is one.
        Arg::Num(number) if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 => Some(*number as i64),
        Arg::Num(_) => None,
        Arg::Str(words) => words.trim().parse().ok(),
        Arg::Text(_) | Arg::Names(_) => None,
    };
    whole.map_or(OTHER, |count| lang.spoken().plurals.form(count.unsigned_abs()))
}

/// A line of a string file, its placeholders found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template(Vec<Piece>);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Words(String),
    /// A placeholder, by its name.
    Value(String),
}

impl Template {
    /// Read a line: `{name}` a placeholder (`[A-Za-z0-9_]`), `{{` and `}}`
    /// a brace; any other brace is an error.
    pub(crate) fn parse(line: &str) -> Result<Template, String> {
        let mut pieces = Vec::new();
        let mut words = String::new();
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' if chars.peek() == Some(&'{') => {
                    chars.next();
                    words.push('{');
                }
                '}' if chars.peek() == Some(&'}') => {
                    chars.next();
                    words.push('}');
                }
                '{' => {
                    let mut name = String::new();
                    loop {
                        match chars.next() {
                            Some('}') => break,
                            Some(c) if c.is_ascii_alphanumeric() || c == '_' => name.push(c),
                            _ => return Err(format!("a {{ that opens no placeholder in {line:?}")),
                        }
                    }
                    if name.is_empty() {
                        return Err(format!("an empty placeholder in {line:?}"));
                    }
                    if !words.is_empty() {
                        pieces.push(Piece::Words(std::mem::take(&mut words)));
                    }
                    pieces.push(Piece::Value(name));
                }
                '}' => return Err(format!("a }} that closes nothing in {line:?} (a brace is }}}})")),
                c => words.push(c),
            }
        }
        if !words.is_empty() {
            pieces.push(Piece::Words(words));
        }
        Ok(Template(pieces))
    }

    /// The names of its placeholders, each once.
    pub fn names(&self) -> BTreeSet<&str> {
        self.0
            .iter()
            .filter_map(|piece| match piece {
                Piece::Value(name) => Some(name.as_str()),
                Piece::Words(_) => None,
            })
            .collect()
    }

    /// The line with `text`'s values put in, each as `write` puts it there;
    /// a placeholder it has no value for stays as written, and `missing`
    /// hears its name.
    pub(crate) fn fill(&self, text: &Text, write: impl Fn(&Arg, &mut Line), mut missing: impl FnMut(&str)) -> Line {
        let mut out = Line::default();
        for piece in &self.0 {
            match piece {
                Piece::Words(words) => out.words(words),
                Piece::Value(name) => match text.arg_value(name) {
                    Some(value) => write(value, &mut out),
                    None => {
                        missing(name);
                        out.words(&format!("{{{name}}}"));
                    }
                },
            }
        }
        out
    }
}

/// Read a flat JSON object whose values are all strings: its pairs, in the
/// file's order. Anything else — another kind of value, a key twice,
/// something after the object — is an error naming its line.
pub fn read_object(source: &str) -> Result<Vec<(String, String)>, String> {
    let mut reader = Reader { source, at: 0 };
    // A byte order mark some editors write.
    if source.starts_with('\u{feff}') {
        reader.at = '\u{feff}'.len_utf8();
    }
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut known = BTreeSet::new();
    reader.skip_space();
    reader.expect('{')?;
    reader.skip_space();
    if !reader.eat('}') {
        loop {
            reader.skip_space();
            let key = reader.string()?;
            if !known.insert(key.clone()) {
                return Err(reader.error(&format!("the key {key:?} twice")));
            }
            reader.skip_space();
            reader.expect(':')?;
            reader.skip_space();
            let value = reader.string()?;
            pairs.push((key, value));
            reader.skip_space();
            if reader.eat('}') {
                break;
            }
            reader.expect(',')?;
        }
    }
    reader.skip_space();
    if reader.at < source.len() {
        return Err(reader.error("something after the object"));
    }
    Ok(pairs)
}

/// Where [`read_object`] is in its source.
struct Reader<'a> {
    source: &'a str,
    /// A byte offset, always on a character boundary.
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.source[self.at..].chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn eat(&mut self, wanted: char) -> bool {
        if self.peek() == Some(wanted) {
            self.at += wanted.len_utf8();
            return true;
        }
        false
    }

    fn expect(&mut self, wanted: char) -> Result<(), String> {
        if self.eat(wanted) {
            return Ok(());
        }
        let found = self.peek().map_or("the end".to_string(), |c| format!("{c:?}"));
        Err(self.error(&format!("expected {wanted:?}, found {found}")))
    }

    /// JSON's whitespace: space, tab, line feed, carriage return.
    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.at += 1;
        }
    }

    /// A string, from its opening quote past its closing one.
    fn string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            match self.next() {
                None => return Err(self.error("a string that never ends")),
                Some('"') => return Ok(out),
                Some('\\') => {
                    let escaped = match self.next() {
                        Some('"') => '"',
                        Some('\\') => '\\',
                        Some('/') => '/',
                        Some('b') => '\u{8}',
                        Some('f') => '\u{c}',
                        Some('n') => '\n',
                        Some('r') => '\r',
                        Some('t') => '\t',
                        Some('u') => self.unicode()?,
                        _ => return Err(self.error("an unknown escape")),
                    };
                    out.push(escaped);
                }
                Some(c) if c < ' ' => return Err(self.error("a control character inside a string (escape it)")),
                Some(c) => out.push(c),
            }
        }
    }

    /// What follows `\u`: four hex digits, and for a high surrogate the
    /// `\u` of its low one.
    fn unicode(&mut self) -> Result<char, String> {
        let high = self.hex4()?;
        let code = match high {
            0xD800..=0xDBFF => {
                if !(self.eat('\\') && self.eat('u')) {
                    return Err(self.error("a high surrogate without its low one"));
                }
                let low = self.hex4()?;
                if !(0xDC00..=0xDFFF).contains(&low) {
                    return Err(self.error("a high surrogate without its low one"));
                }
                0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)
            }
            0xDC00..=0xDFFF => return Err(self.error("a low surrogate on its own")),
            code => code,
        };
        char::from_u32(code).ok_or_else(|| self.error("an escape that is no character"))
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut value = 0;
        for _ in 0..4 {
            let digit =
                self.next().and_then(|c| c.to_digit(16)).ok_or_else(|| self.error("a \\u without 4 hex digits"))?;
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn error(&self, what: &str) -> String {
        let line = self.source[..self.at].matches('\n').count() + 1;
        format!("line {line}: {what}")
    }
}

#[cfg(test)]
#[path = "strings_tests.rs"]
mod tests;
