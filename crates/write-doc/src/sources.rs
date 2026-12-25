//! The sources that a document is about to cite or cites already.
use crate::{
    Editor, Error, Result, Snapshot,
    home::SOURCES,
    xml::{El, parse_fragment},
};
use serde_json::{Map, Value};
use std::{
    collections::HashSet,
    hash::{BuildHasher, Hasher, RandomState},
    sync::Arc,
};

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

impl Snapshot {
    /// The sources that the document cites, in that order, and after them the others that are kept with it.
    pub fn sources(&self) -> Vec<Source> {
        let mut out = self.cited().sources;
        let known: HashSet<String> = out.iter().map(|s| s.key.clone()).collect();
        out.extend(self.kept_sources().into_iter().filter(|s| !known.contains(&s.key)));
        out
    }

    pub(crate) fn kept_sources(&self) -> Vec<Source> {
        let read = |(_, xml): &(String, Arc<str>)| {
            let e = parse_fragment(xml).ok().filter(|e| e.local() == "source")?;
            Some(Source { key: e.attr("key")?.to_string(), data: serde_json::from_str(&e.text()).ok()?, cited: 0 })
        };
        self.sources.entries.iter().filter_map(read).collect()
    }
}

impl Editor<'_> {
    /// Keeps a source with the document, and returns the key that it gets.
    pub fn add_source(&mut self, data: &Map<String, Value>) -> Result<String> {
        let key = new_key();
        self.keep_source(&key, data)?;
        Ok(key)
    }

    fn keep_source(&mut self, key: &str, data: &Map<String, Value>) -> Result<()> {
        let mut data = data.clone();
        data.insert("id".into(), key.into());
        let xml = El::new("source").with("key", key).text_child(&Value::Object(data).to_string());
        self.define(SOURCES, &entry(key), Some(&xml.to_string()))
    }

    /// Puts something else in the place of what is known about a source.
    pub fn change_source(&mut self, key: &str, data: &Map<String, Value>) -> Result<()> {
        if self.entry(SOURCES, &entry(key)).is_none() {
            return Err(Error::Edit("that source is not in the document".into()));
        }
        self.keep_source(key, data)
    }

    /// Forgets a source.
    pub fn drop_source(&mut self, key: &str) -> Result<()> {
        self.define(SOURCES, &entry(key), None)
    }
}
