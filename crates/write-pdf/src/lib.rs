//! PDF files from laid out documents: the same pages as in the window, with their text, links and
//! structure for programs that read them.
mod about;
mod places;
mod says;
mod sheet;
mod stock;
mod tags;

use krilla::{
    Document, SerializeSettings,
    configure::{Archival, ConfigurationBuilder, ValidationError},
    error::KrillaError,
    page::PageSettings,
};
use std::{ops::Range, sync::Arc, time::SystemTime};
use write_doc::Snapshot;
use write_layout::{Layout, draw};

use sheet::Book;

/// What a file is made from.
pub struct Source<'a> {
    /// What the document is called, for a file without a title.
    pub name: &'a str,
    /// When the file is made.
    pub time: SystemTime,
    pub layout: &'a Layout,
    pub snapshot: &'a Snapshot,
    /// The bytes of a file inside the document.
    pub file: &'a dyn Fn(&str) -> Option<Arc<[u8]>>,
    /// Whether a picture can be read without more memory than one may take.
    pub fits: &'a dyn Fn(&[u8]) -> bool,
    /// Reads a picture that cannot go into the file as it is.
    pub pixels: &'a dyn Fn(&[u8]) -> Option<Pixels>,
    /// How large a picture is by its file, in points.
    pub natural: &'a dyn Fn(&[u8]) -> Option<Points>,
}

/// A width and a height in points.
pub type Points = (f32, f32);

/// A picture as four bytes for each pixel: red, green, blue and how opaque it is.
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// What the user wants in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Wishes {
    /// Which pages, counted from 0.
    pub pages: Range<usize>,
    /// Whether the headings are in a list beside the pages.
    pub bookmarks: bool,
    /// Whether it follows the rules for files that are to be read in many years (PDF/A-2b).
    pub archive: bool,
}

impl Default for Wishes {
    fn default() -> Self {
        Wishes { pages: 0..usize::MAX, bookmarks: true, archive: false }
    }
}

/// A file that was made.
#[derive(Clone, Debug)]
pub struct Made {
    pub bytes: Vec<u8>,
    /// What could not be drawn, by name. There is a grey box in its place.
    pub left_out: Vec<String>,
    /// The fonts that could not be put into the file. Their letters are only drawn.
    pub drawn: Vec<String>,
    /// Why it is not a file for archives, although it should have been.
    pub not_archive: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("None of these pages is in the document.")]
    NoPages,
    #[error("{0}")]
    Other(String),
}

/// Makes a PDF file.
pub fn export<'a>(source: &'a Source<'a>, wishes: &Wishes) -> Result<Made, Error> {
    let all = source.layout.pages.len();
    let pages = wishes.pages.start.min(all)..wishes.pages.end.min(all);
    if pages.is_empty() {
        return Err(Error::NoPages);
    }
    let mut book = Book::new(source, pages.clone());
    let (mut archive, mut not_archive) = (wishes.archive, None);
    // Pictures and fonts are only read when the file is put together. One that is damaged is then done
    // without, and everything is drawn again.
    loop {
        match attempt(source, wishes, pages.clone(), archive, &mut book) {
            Ok(bytes) => {
                let drawn = book.drawn.into_iter().collect();
                return Ok(Made { bytes, left_out: book.left_out, drawn, not_archive });
            }
            Err(KrillaError::Image(bad, ..)) if book.stock.do_without_picture(&bad) => {}
            Err(KrillaError::Font(bad, _)) if book.stock.do_without_font(&bad) => {}
            Err(KrillaError::Validation(why)) if archive => {
                archive = false;
                not_archive = Some(reason(why.iter().map(|w| &w.0)).into());
            }
            Err(e) => return Err(Error::Other(e.to_string())),
        }
    }
}

/// Why a file cannot be one for archives.
fn reason<'a>(mut all: impl Iterator<Item = &'a ValidationError>) -> &'static str {
    use ValidationError::*;
    match all.next() {
        Some(ContainsNotDefGlyph(..)) => "Some characters are not in any font on this computer.",
        Some(TooManyIndirectObjects | TooLongDictionary | TooLongArray | TooLongString) => "The document is too large.",
        _ => "Something in the document is not allowed in such files.",
    }
}

fn attempt<'a>(
    source: &'a Source<'a>,
    wishes: &Wishes,
    pages: Range<usize>,
    archive: bool,
    book: &mut Book<'a>,
) -> Result<Vec<u8>, KrillaError> {
    let rules = ConfigurationBuilder::new();
    let rules = if archive { rules.with_archival_validator(Archival::A2_B) } else { rules };
    let configuration = rules.finish().expect("one set of rules cannot contradict another");
    let mut doc = Document::new_with(SerializeSettings { configuration, ..Default::default() });
    book.begin();
    for (n, label) in pages.clone().zip(about::labels(source.layout, pages.clone())) {
        let (w, h) = source.layout.pages[n].size;
        let size = PageSettings::from_wh(w, h).expect("the layout gives every page a size");
        let mut page = doc.start_page_with(match label {
            Some(l) => size.with_page_label(l),
            None => size,
        });
        let mut on = sheet::Sheet::new(page.surface(), book, n - pages.start);
        draw::page(source.layout, n, &mut on);
        for (link, read) in on.finish() {
            match read {
                Some(from) => book.marks.link(from, page.add_tagged_annotation(link)),
                None => page.add_annotation(link),
            }
        }
    }
    if wishes.bookmarks {
        doc.set_outline(book.places.outline());
    }
    doc.set_metadata(about::metadata(source));
    doc.set_tag_tree(tags::tree(source, &mut book.places, std::mem::take(&mut book.marks)));
    doc.finish()
}
