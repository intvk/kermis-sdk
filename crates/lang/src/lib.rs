//! kermis-lang: words for players, in their language.
//!
//! A [`Text`] names a line of a language file ([`tr!`]); [`Strings`] reads
//! the files and renders it in a [`Lang`]. The SDK gives all of it on to the
//! games; door and the proxy use it as it is.

#![warn(missing_docs)]

#[cfg(any(test, feature = "testing"))]
pub mod check;
mod lang;
mod languages;
mod line;
mod plurals;
mod strings;
mod text;

pub use kermis_lang_files::lang_files;
pub use lang::{CLIENT_LANGUAGES, Lang, PerLang};
pub use languages::{Language, NETWORK, is_code, speak};
pub use line::{Line, Span};
pub use plurals::PLURAL_FORMS;
pub use strings::{Strings, Table, Template, missing_lines, read_object, read_table};
pub use text::{Arg, Text};
