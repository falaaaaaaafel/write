//! Citing sources, the list of them, and the style that both are written in.
use crate::{Error, Session};
use serde_json::{Map, Value};
use write_cite::{Cite, Item, Run, Shelf, Style, Way, doi_in, read_file};
use write_doc::{CiteStyle, InText, Listed, NoteKind, Selection, Source, StyleSample, field::Field, model::Props};

/// What came of the sources in a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    pub new: usize,
    /// How many the document had already.
    pub known: usize,
    /// The entries that could not be read, by their names.
    pub bad: Vec<String>,
    /// The entries that were read without a field that has a mistake.
    pub partly: Vec<String>,
}

/// What tells whether two sources are the same work.
struct Work {
    doi: Option<String>,
    /// The title up to where a second one begins, the name of the one who comes first, and the year.
    says: (String, String, Option<i64>),
}

/// Only letters and digits, all small.
fn bare(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

impl Work {
    fn of(data: &Map<String, Value>) -> Option<Work> {
        let item = Item::read(&Value::Object(data.clone()))?;
        let doi = data.get("DOI").and_then(Value::as_str).and_then(doi_in).map(|d| d.to_lowercase());
        let title = item.text("title").unwrap_or_default().to_string();
        let title = bare(title.split([':', '.', '?']).next().unwrap_or_default());
        let first = ["author", "editor"].iter().find_map(|n| item.names(n).first().cloned());
        let name = first.map(|n| bare(if n.family.is_empty() { &n.whole } else { &n.family })).unwrap_or_default();
        Some(Work { doi, says: (title, name, item.date("issued").map(|d| d.from.year.into())) })
    }

    fn is(&self, other: &Work) -> bool {
        match (&self.doi, &other.doi) {
            (Some(a), Some(b)) => a == b,
            _ => !self.says.0.is_empty() && self.says == other.says,
        }
    }
}

/// Works that many know, to show how a style writes.
fn samples() -> Vec<Map<String, Value>> {
    let all = serde_json::json!([
        {
            "type": "article-journal", "title": "Molecular structure of nucleic acids",
            "author": [{ "family": "Watson", "given": "James D." }, { "family": "Crick", "given": "Francis H. C." }],
            "container-title": "Nature", "volume": "171", "issue": "4356", "page": "737-738",
            "issued": { "date-parts": [[1953, 4, 25]] }, "language": "en"
        },
        {
            "type": "book", "title": "On the origin of species", "publisher": "John Murray",
            "publisher-place": "London", "author": [{ "family": "Darwin", "given": "Charles" }],
            "issued": { "date-parts": [[1859]] }, "language": "en"
        },
        {
            "type": "chapter", "title": "The library of Babel", "container-title": "Ficciones", "page": "51-58",
            "publisher": "Grove Press", "publisher-place": "New York",
            "author": [{ "family": "Borges", "given": "Jorge Luis" }],
            "editor": [{ "family": "Kerrigan", "given": "Anthony" }],
            "issued": { "date-parts": [[1962]] }, "language": "en"
        }
    ]);
    let all = all.as_array().into_iter().flatten().filter_map(Value::as_object);
    all.cloned().collect()
}

/// The style that citations have as long as nobody chose one.
const USUAL: &str = "http://www.zotero.org/styles/apa";

impl Session {
    /// The style for citations, if one was chosen.
    pub fn cite_style(&self) -> Option<CiteStyle> {
        self.snapshot().cite_style()
    }

    /// The same, or else the one that they would get.
    pub fn cite_style_or_usual(&self) -> CiteStyle {
        self.cite_style().unwrap_or_else(|| CiteStyle { id: USUAL.into(), language: self.language(), notes: None })
    }

    /// The language of the text as a whole.
    fn language(&self) -> String {
        let formats = &self.layout().formats;
        formats.run(formats.default_style(), None, &Props::default()).lang.to_string()
    }

    /// Writes all citations and lists in another style. Whether they stand in notes goes by the style, and the kind
    /// of notes stays if there is one already.
    pub fn set_cite_style(&mut self, style: &CiteStyle) -> Result<(), Error> {
        let style = self.with_place(style.clone());
        self.around_text(|e, _, moved| e.change_cite_style(&style, moved).map(|()| None))
    }

    fn with_place(&self, mut style: CiteStyle) -> CiteStyle {
        let own = self.snapshot().own_cite_style(&style.id).and_then(|csl| Style::about_xml(&csl).ok()).map(|a| a.way);
        let way = own.or_else(|| Shelf::get().find(&style.id).map(|k| k.way));
        style.notes = match way {
            Some(Way::Note) => style.notes.or_else(|| self.cite_style()?.notes).or(Some(NoteKind::Foot)),
            Some(_) => None,
            None => style.notes,
        };
        style
    }

    /// The name of the style if it is one that Write does not have. Its citations can only be read then.
    pub fn unknown_cite_style(&self) -> Option<String> {
        let style = self.cite_style().filter(|_| !self.snapshot().knows_cite_style())?;
        let name = style.id.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        Some(name.to_string())
    }

    /// What a citation of these sources would say, at the caret or in the place of the one that is there.
    pub fn preview_citation(&mut self, cites: &[Cite]) -> Vec<Run> {
        let at = self.citation_field().map_or_else(|| self.note_place(), |f| f.range.start);
        let style = self.cite_style_or_usual();
        self.doc.preview_citation(&style, at, cites).unwrap_or_default()
    }

    /// What the list of sources would say about one.
    pub fn preview_source(&mut self, data: &Map<String, Value>) -> Vec<Run> {
        let style = self.cite_style_or_usual();
        self.doc.preview_entry(&style, data).unwrap_or_default()
    }

    /// What a style makes of some sources of the document, or of others while there are none. `own` is the text of a
    /// style from a file.
    pub fn try_cite_style(&self, style: &CiteStyle, own: Option<&str>) -> Option<StyleSample> {
        let mut sources: Vec<_> = self.sources().into_iter().take(3).map(|s| s.data).collect();
        for sample in samples().into_iter().skip(sources.len()) {
            sources.push(sample);
        }
        let kept = own.map(str::to_string).or_else(|| self.snapshot().own_cite_style(&style.id));
        StyleSample::of(&self.with_place(style.clone()), kept.as_deref(), &sources)
    }

    /// Takes a style from the text of its file into the document and writes all citations in it, with the rest as
    /// `style` has it.
    pub fn use_own_cite_style(&mut self, csl: &str, style: &CiteStyle) -> Result<(), Error> {
        self.as_one(|s| {
            let mut style = style.clone();
            s.beside_text(|e, _, _| {
                style.id = e.add_cite_style(csl)?.id;
                Ok(None)
            })?;
            s.set_cite_style(&style)
        })
    }

    /// The sources that the document cites, in that order, and after them the others that it knows.
    pub fn sources(&self) -> Vec<Source> {
        self.snapshot().sources()
    }

    /// Takes the sources of a file into the document, except those that it has already. The file can be one of BibTeX,
    /// RIS or CSL-JSON. An error means that it has none at all, not even one that cannot be read.
    pub fn import_sources(&mut self, file: &[u8]) -> Result<Imported, Error> {
        let read = read_file(file);
        if read.sources.is_empty() && read.bad.is_empty() {
            return Err(Error::NoSources);
        }
        let mut known: Vec<Work> = self.sources().iter().filter_map(|s| Work::of(&s.data)).collect();
        let mut told = Imported { bad: read.bad, partly: read.partly, ..Imported::default() };
        let mut new = Vec::new();
        for data in read.sources {
            let work = Work::of(&data);
            if work.as_ref().is_some_and(|w| known.iter().any(|k| k.is(w))) {
                told.known += 1;
                continue;
            }
            known.extend(work);
            new.push(data);
        }
        told.new = new.len();
        self.beside_text(|e, _, _| {
            new.iter().try_for_each(|data| e.add_source(data).map(drop))?;
            Ok(None)
        })?;
        Ok(told)
    }

    /// Lets citations that came from another document cite the same works as those that the document knew before.
    pub(crate) fn unite_sources(&mut self, known: &[Source]) -> Result<(), Error> {
        let (old, new): (Vec<_>, Vec<_>) =
            self.sources().into_iter().partition(|s| known.iter().any(|k| k.key == s.key));
        let old: Vec<_> = old.into_iter().filter_map(|s| Some((Work::of(&s.data)?, s.key))).collect();
        let same = |s: Source| {
            let work = Work::of(&s.data)?;
            Some((s.key, old.iter().find(|o| o.0.is(&work))?.1.clone()))
        };
        let pairs: Vec<_> = new.into_iter().filter_map(same).collect();
        if pairs.is_empty() {
            return Ok(());
        }
        self.beside_text(|e, _, moved| e.cite_instead(&pairs, moved).map(|()| None))
    }

    /// Puts something else in the place of what is known about a source, wherever it is cited, or adds a new one.
    /// Returns its key.
    pub fn put_source(&mut self, key: Option<&str>, data: &Map<String, Value>) -> Result<String, Error> {
        let mut out = key.map(str::to_string).unwrap_or_default();
        self.around_text(|e, _, moved| {
            match key {
                Some(key) => e.change_source(key, data, moved)?,
                None => out = e.add_source(data)?,
            }
            Ok(None)
        })?;
        Ok(out)
    }

    /// Takes a source out of the document. One that is cited stays.
    pub fn remove_source(&mut self, key: &str) -> Result<(), Error> {
        if self.sources().iter().any(|s| s.key == key && s.cited > 0) {
            return Err(Error::Cited);
        }
        self.around_text(|e, _, moved| {
            e.list_source(key, Listed::Cited, moved)?;
            e.drop_source(key).map(|()| None)
        })
    }

    /// When the list of sources has a source. `None` if there is no such list.
    pub fn listed_source(&self, key: &str) -> Option<Listed> {
        self.snapshot().listed(key)
    }

    pub fn list_source(&mut self, key: &str, listed: Listed) -> Result<(), Error> {
        self.around_text(|e, _, moved| e.list_source(key, listed, moved).map(|()| None))
    }

    /// Whether sources can be cited at the caret.
    pub fn can_cite(&self) -> bool {
        let at = self.note_place();
        let within = |f: Field<write_doc::Pos>| f.range.start.at < at.at && at.at < f.range.end.at;
        let free = self.table_here(|a| a.cites) && self.check_told(&[at]).is_ok();
        free && !self.snapshot().citation_at(at).is_some_and(within)
    }

    /// Cites sources behind what is selected. The text goes on after that.
    pub fn cite(&mut self, cites: &[Cite]) -> Result<(), Error> {
        self.end_composing();
        self.check_told(&[self.note_place()])?;
        if !self.can_cite() {
            return Err(Error::NoCitation);
        }
        self.let_go();
        self.as_one(|s| {
            // Citations that had to wait for a style get longer or shorter.
            s.with_cite_style()?;
            let at = s.note_place();
            s.around_text(|e, _, _| e.insert_citation(at, cites).map(|p| Some(Selection::caret(p))))
        })
    }

    /// Chooses the usual style if there is none.
    fn with_cite_style(&mut self) -> Result<(), Error> {
        self.check_cite_style()?;
        match self.cite_style() {
            Some(_) => Ok(()),
            None => self.set_cite_style(&self.cite_style_or_usual()),
        }
    }

    fn check_cite_style(&self) -> Result<(), Error> {
        if self.snapshot().cites_with_bookmarks() {
            return Err(Error::Bookmarks);
        }
        self.unknown_cite_style().map_or(Ok(()), |name| Err(Error::NoStyle(name)))
    }

    /// The field of the citation at the caret, or of the only one in the note whose mark is there.
    pub(crate) fn citation_field(&self) -> Option<Field<write_doc::Pos>> {
        let snap = self.snapshot();
        let (from, to) = snap.ordered(self.selection())?;
        if let Some(f) = snap.citation_at(from).filter(|_| from.para == to.para) {
            return (to.at <= f.range.end.at).then_some(f);
        }
        let note = self.note_here().filter(|_| from == to && snap.note_with(from.para).is_none())?;
        let mut inside = snap.note(&note)?.paras().into_iter().flat_map(|p| snap.citations_in(p));
        inside.next().filter(|_| inside.next().is_none())
    }

    /// Whether the caret is at a citation.
    pub fn is_at_citation(&self) -> bool {
        self.citation_field().is_some()
    }

    /// The citation at the caret.
    pub fn citation_here(&self) -> Option<InText> {
        let f = self.citation_field()?;
        self.snapshot().citations().into_iter().find(|c| c.field.range == f.range)
    }

    /// Lets a citation cite other sources, or the same ones in another way. Without any it goes.
    pub fn change_citation(&mut self, c: &InText, cites: &[Cite]) -> Result<(), Error> {
        if !cites.is_empty() {
            self.check_cite_style()?;
        }
        self.around_text(|e, _, moved| e.change_citation(c, cites, moved).map(|()| None))
    }

    /// Puts a list of all that is cited between the paragraphs where the caret is, below a title if it gets one.
    pub fn insert_source_list(&mut self, title: Option<&str>) -> Result<(), Error> {
        if !self.takes_contents() {
            return Ok(());
        }
        self.room()?;
        self.as_one(|s| {
            s.with_cite_style()?;
            let from = s.room()?;
            s.around_text(|e, _, moved| e.insert_source_list(from, title, moved).map(|to| Some(Selection::caret(to))))
        })
    }

    /// Writes all citations and lists anew, also those that no change had to do with.
    pub fn renew_citations(&mut self) -> Result<(), Error> {
        self.around_text(|e, _, moved| {
            *moved = e.renew_citations()?;
            Ok(None)
        })
    }
}
