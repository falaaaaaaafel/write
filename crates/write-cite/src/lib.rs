//! Citations and lists of sources, written as a style of the Citation Style Language says.
//!
//! [`Style`] and [`Locale`] are read from their files. [`Works`] has them with the sources of a document. It writes all
//! citations of the document at once, as how one looks depends on the others.
mod apart;
mod bib;
mod case;
mod date;
mod files;
mod html;
mod item;
mod label;
mod list;
mod names;
mod number;
mod ris;
mod rtf;
mod run;
mod shelf;
mod sort;
mod style;
mod tok;
mod writer;

pub use files::{FromFile, doi_in, read_file};
pub use html::{entries_from_html, from_html, to_html};
pub use item::{Date, Day, Item, Name, parse_date};
pub use list::{Entry, List, Shape};
pub use rtf::{from_rtf, to_rtf};
pub use run::{Looks, Run};
pub use shelf::{Known, Shelf};
pub use style::{About, Fault, Locale, Style, Way, dialect};
pub use tok::Display;

use std::collections::HashMap;

/// Where a cite stands among the others of the same source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    #[default]
    First,
    Subsequent,
    Ibid,
    IbidWithLocator,
}

/// One source in a citation, with what the writer says about it there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cite {
    pub id: String,
    /// The page or another place in the source.
    pub locator: Option<String>,
    /// What the locator is, such as `page` or `chapter`.
    pub label: Option<String>,
    pub prefix: String,
    pub suffix: String,
    /// Without the names, as the text has them already.
    pub suppress_author: bool,
    pub author_only: bool,
    /// Where it stands, when that is not to be found out.
    pub place: Option<Place>,
    pub near: bool,
}

impl Cite {
    pub fn of(id: &str) -> Cite {
        Cite { id: id.to_string(), ..Cite::default() }
    }

    pub(crate) fn label(&self) -> &str {
        match self.label.as_deref() {
            None | Some("") => "page",
            Some("sub verbo") => "sub-verbo",
            Some(l) => l,
        }
    }
}

/// A place in the text that names sources.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Citation {
    pub cites: Vec<Cite>,
    /// The number of the note that it is in, or 0 in the text.
    pub note: u32,
    /// The cites stay in the order that the writer gave them.
    pub unsorted: bool,
}

/// The sources of a document, with the style and the language that they are written in.
pub struct Works<'a> {
    pub style: &'a Style,
    pub locale: &'a Locale,
    items: HashMap<String, &'a Item>,
}

impl<'a> Works<'a> {
    pub fn new(style: &'a Style, locale: &'a Locale, items: impl IntoIterator<Item = &'a Item>) -> Works<'a> {
        Works { style, locale, items: items.into_iter().map(|i| (i.id(), i)).collect() }
    }

    pub fn item(&self, id: &str) -> Option<&'a Item> {
        self.items.get(id).copied()
    }

    /// Finds out all that depends on the other citations. `others` are sources that the list has although no citation
    /// names them.
    pub fn list<'w>(&'w self, citations: &[Citation], others: &[String]) -> List<'w, 'a> {
        List::new(self, citations, others)
    }
}
