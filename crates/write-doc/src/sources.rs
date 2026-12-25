//! The sources that a document is about to cite or cites already.
use crate::{
    CiteStyle, Editor, Error, Result, Snapshot,
    home::SOURCES,
    xml::{El, parse_fragment},
};
use serde_json::{Map, Value};
use std::{
    collections::HashSet,
    hash::{BuildHasher, Hasher, RandomState},
    sync::{Mutex, PoisonError},
};
use write_cite::{About, Shelf};

/// A source, with what is known about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// The address that tells it from all others.
    pub key: String,
    /// In the names of CSL, the Citation Style Language.
    pub data: Map<String, Value>,
    /// How many citations name it.
    pub cited: usize,
}

/// A number that nobody can tell beforehand.
pub(crate) fn chance() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// An address for something new.
fn new_key() -> String {
    let (a, b) = (chance(), chance());
    let [a, c] = [a & 0xFFFF_FFFF_FFFF_0FFF | 0x4000, b & 0x3FFF_FFFF_FFFF_FFFF | 0x8000_0000_0000_0000];
    let (time, clock) = (format!("{a:016x}"), format!("{c:016x}"));
    format!("urn:uuid:{}-{}-{}-{}-{}", &time[..8], &time[8..12], &time[12..], &clock[..4], &clock[4..])
}

fn entry(key: &str) -> String {
    format!("source:{key}")
}

fn read(xml: &str) -> Option<Source> {
    let e = parse_fragment(xml).ok().filter(|e| e.local() == "source")?;
    Some(Source { key: e.attr("key")?.to_string(), data: serde_json::from_str(&e.text()).ok()?, cited: 0 })
}

impl Snapshot {
    /// The sources that the document cites, in that order, and after them the others that are kept with it.
    pub fn sources(&self) -> Vec<Source> {
        let mut out = self.cited().sources;
        let known: HashSet<String> = out.iter().map(|s| s.key.clone()).collect();
        out.extend(self.kept_sources().into_iter().filter(|s| !known.contains(&s.key)));
        out
    }

    pub(crate) fn kept_sources(&self) -> Vec<Source> {
        self.sources.entries.iter().filter_map(|(_, xml)| read(xml)).collect()
    }
}

/// How the part begins that has a style, which it names by its address.
fn style_entry(id: &str) -> String {
    format!("style:{id}")
}

/// Whether Write can write in a style that came with a document. To read one takes long and this is asked at every key,
/// so the last answer is kept.
fn is_usable(csl: &str) -> bool {
    static LAST: Mutex<(String, bool)> = Mutex::new((String::new(), false));
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if last.0 != csl {
        *last = (csl.to_string(), Shelf::get().read_own(csl).is_ok());
    }
    last.1
}

impl Snapshot {
    /// The text of a style for citations that came with the document, unless it is damaged.
    pub fn own_cite_style(&self, id: &str) -> Option<String> {
        self.sources.get(&style_entry(id)).map(|e| e.text()).filter(|csl| is_usable(csl))
    }

    /// The styles for citations that came with the document, and are not among those that Write has.
    pub fn own_cite_styles(&self) -> Vec<About> {
        let kept = self.sources.entries.iter().filter_map(|(_, xml)| parse_fragment(xml).ok());
        let read = |e: El| Some(Shelf::get().read_own(&e.text()).ok()?.0);
        kept.filter(|e| e.local() == "style").filter_map(read).collect()
    }

    /// Whether the citations of another state of the document are in another style.
    pub(crate) fn cites_unlike(&self, other: &Snapshot) -> bool {
        let style = self.cite_style();
        // One of one's own can say something else than before.
        let own = |snap: &Snapshot, s: &CiteStyle| snap.sources.get(&style_entry(&s.id));
        style != other.cite_style() || style.is_some_and(|s| own(self, &s) != own(other, &s))
    }

    /// Whether the citations of the document are in a style that Write can write.
    pub fn knows_cite_style(&self) -> bool {
        let known = |s: CiteStyle| self.own_cite_style(&s.id).is_some() || Shelf::get().find(&s.id).is_some();
        self.cite_style().is_some_and(known)
    }
}

impl Editor<'_> {
    /// Keeps a style for citations with the document, by the text of its file, and tells what it says about itself.
    pub fn add_cite_style(&mut self, csl: &str) -> Result<About> {
        let (about, _) = Shelf::get().read_own(csl).map_err(|f| Error::Edit(f.to_string()))?;
        let xml = El::new("style").with("key", &about.id).text_child(csl);
        self.define(SOURCES, &style_entry(&about.id), Some(&xml.to_string()))?;
        Ok(about)
    }

    /// Keeps a source with the document, and returns the key that it gets.
    pub fn add_source(&mut self, data: &Map<String, Value>) -> Result<String> {
        let key = new_key();
        self.keep_source(&key, data)?;
        Ok(key)
    }

    pub(crate) fn keep_source(&mut self, key: &str, data: &Map<String, Value>) -> Result<()> {
        let mut data = data.clone();
        data.insert("id".into(), key.into());
        let xml = El::new("source").with("key", key).text_child(&Value::Object(data).to_string());
        self.define(SOURCES, &entry(key), Some(&xml.to_string()))
    }

    /// What is kept about a source.
    pub(crate) fn kept_source(&self, key: &str) -> Option<Map<String, Value>> {
        read(&self.entry(SOURCES, &entry(key))?).map(|s| s.data)
    }

    /// Forgets a source that nothing cites.
    pub fn drop_source(&mut self, key: &str) -> Result<()> {
        self.define(SOURCES, &entry(key), None)
    }
}
