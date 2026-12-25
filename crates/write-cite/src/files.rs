//! Sources from the files that other programs hand them over in: BibTeX, RIS and CSL-JSON.
use crate::{bib, item, ris};
use serde_json::{Map, Value};

/// What a file has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FromFile {
    pub sources: Vec<Map<String, Value>>,
    /// The entries that could not be read, by their names or else their beginning.
    pub bad: Vec<String>,
    /// The entries that were read without a field that has a mistake.
    pub partly: Vec<String>,
}

/// Reads the sources in a file, whichever of these it is. It has none when it is something else.
pub fn read_file(bytes: &[u8]) -> FromFile {
    let text = text_of(bytes);
    let start = text.trim_start();
    if start.starts_with(['[', '{']) {
        return from_json(start);
    }
    if ris::is_ris(&text) { ris::read(&text) } else { bib::read(&text) }
}

/// Old files have one byte for each letter.
fn text_of(bytes: &[u8]) -> String {
    let wide = |pair: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|b| pair(*b)).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => match std::str::from_utf8(bytes) {
            Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
            Err(_) => bytes.iter().map(|b| of_windows(*b)).collect(),
        },
    }
}

/// A letter of Windows-1252, which has signs where Latin-1 has none.
fn of_windows(b: u8) -> char {
    const SIGNS: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    match b {
        0x80..=0x9f => SIGNS.chars().nth(usize::from(b - 0x80)).unwrap_or(b as char),
        _ => b as char,
    }
}

fn from_json(text: &str) -> FromFile {
    let mut out = FromFile::default();
    let all = match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(all)) => all,
        Ok(Value::Object(mut o)) => match o.remove("items") {
            Some(Value::Array(all)) => all,
            _ => vec![Value::Object(o)],
        },
        _ => return out,
    };
    for v in all {
        let name = v.get("id").map(|i| i.as_str().map_or_else(|| i.to_string(), String::from)).unwrap_or_default();
        match v {
            Value::Object(o) if o.get("type").is_some_and(Value::is_string) => out.sources.push(item::tidy(&o)),
            _ => out.bad.push(name),
        }
    }
    out
}

/// Puts together a source from what an entry of a file has.
#[derive(Default)]
pub(crate) struct Maker(pub Map<String, Value>);

impl Maker {
    pub fn has(&self, field: &str) -> bool {
        self.0.contains_key(field)
    }

    pub fn is(&self, kind: &[&str]) -> bool {
        self.0.get("type").and_then(Value::as_str).is_some_and(|t| kind.contains(&t))
    }

    /// Fills a field that has nothing yet.
    pub fn put(&mut self, field: &str, said: &str) {
        let said = said.trim();
        if !said.is_empty() && !self.has(field) {
            self.0.insert(field.into(), said.into());
        }
    }

    pub fn names(&mut self, field: &str, names: Vec<Value>) {
        if !names.is_empty() && !self.has(field) {
            self.0.insert(field.into(), Value::Array(names));
        }
    }

    pub fn date(&mut self, field: &str, date: Option<Value>) {
        if let Some(d) = date.filter(|_| !self.has(field)) {
            self.0.insert(field.into(), d);
        }
    }
}

/// The first page and the last, with one hyphen between them.
pub(crate) fn pages(s: &str) -> String {
    s.replace(['–', '—'], "-").replace("--", "-").replace(" -", "-").replace("- ", "-").trim().to_string()
}

/// A DOI on its own, out of what people have for it: with an address or a word before it, or something after it.
pub fn doi_in(s: &str) -> Option<String> {
    let s = s.replace("%2F", "/").replace("%2f", "/");
    let doi = &s[s.find("10.")?..];
    let tag = |at: usize| doi[at + 1..].starts_with(|c: char| c == '/' || c.is_ascii_alphabetic());
    let ends = |(at, c): (usize, char)| match c {
        '<' => tag(at),
        // Old ones have these around a number.
        '>' => !doi[..at].contains('<'),
        c => c.is_whitespace() || c == '"',
    };
    let end = doi.char_indices().find(|c| ends(*c)).map_or(doi.len(), |(at, _)| at);
    let doi = doi[..end].trim_end_matches(['.', ',', ';', ':', '?', '!']);
    // One that ends with a bracket has the other half in it too.
    let odd = |a: char, b: char| doi.ends_with(b) && doi.matches(a).count() < doi.matches(b).count();
    let doi = if odd('(', ')') || odd('[', ']') || odd('{', '}') { &doi[..doi.len() - 1] } else { doi };
    let (prefix, rest) = doi.split_once('/')?;
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '.');
    (digits(&prefix[3..]) && !rest.is_empty()).then(|| doi.to_string())
}
