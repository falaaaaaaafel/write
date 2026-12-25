//! A source, as Zotero and the others hand it over.
use serde_json::{Map, Value};

/// A source: its fields by their names in CSL, such as `title`, `author` and `issued`.
#[derive(Clone, Debug, PartialEq)]
pub struct Item(pub Map<String, Value>);

/// The last name of a list that goes on, as BibTeX has it.
pub(crate) const OTHERS: &str = "others";

/// The name of a person or of a body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Name {
    pub family: String,
    pub given: String,
    /// Such as "von", which goes when only the family name is said.
    pub dropping: String,
    /// Such as "van", which stays.
    pub particle: String,
    pub suffix: String,
    pub comma_suffix: bool,
    /// A name that has no parts.
    pub whole: String,
    /// The family name comes first in any style.
    pub fixed: bool,
}

/// A day, a month or a year; what is not known is zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Day {
    pub year: i32,
    /// From 13 to 16 it is a season, spring first.
    pub month: u32,
    pub day: u32,
}

/// When something was, from one day to another.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Date {
    pub from: Day,
    pub to: Option<Day>,
    /// It is not certain.
    pub circa: bool,
    /// As it was written, when that is not a date.
    pub said: Option<String>,
}

pub(crate) const NAMES: &[&str] = &[
    "author",
    "chair",
    "collection-editor",
    "compiler",
    "composer",
    "container-author",
    "contributor",
    "curator",
    "director",
    "editor",
    "editor-translator",
    "editorial-director",
    "executive-producer",
    "guest",
    "host",
    "illustrator",
    "interviewer",
    "narrator",
    "organizer",
    "original-author",
    "performer",
    "producer",
    "recipient",
    "reviewed-author",
    "script-writer",
    "series-creator",
    "translator",
];
pub(crate) const DATES: &[&str] =
    &["accessed", "available-date", "container", "event-date", "issued", "original-date", "submitted"];
pub(crate) const NUMBERS: &[&str] = &[
    "chapter-number",
    "citation-number",
    "collection-number",
    "edition",
    "first-reference-note-number",
    "issue",
    "locator",
    "number",
    "number-of-pages",
    "number-of-volumes",
    "page",
    "page-first",
    "part-number",
    "part",
    "printing-number",
    "section",
    "supplement-number",
    "supplement",
    "version",
    "volume",
];

/// The other fields that a source can have.
const TEXTS: &[&str] = &[
    "DOI",
    "ISBN",
    "ISSN",
    "PMCID",
    "PMID",
    "URL",
    "archive",
    "archive-place",
    "archive_collection",
    "archive_location",
    "authority",
    "call-number",
    "citation-key",
    "collection-title",
    "container-title",
    "container-title-short",
    "dimensions",
    "division",
    "event",
    "event-place",
    "event-title",
    "genre",
    "id",
    "jurisdiction",
    "keyword",
    "language",
    "medium",
    "note",
    "original-publisher",
    "original-publisher-place",
    "original-title",
    "part-title",
    "publisher",
    "publisher-place",
    "references",
    "reviewed-genre",
    "reviewed-title",
    "scale",
    "source",
    "status",
    "title",
    "title-short",
    "type",
    "volume-title",
];

/// What a source can be.
pub(crate) const KINDS: &[&str] = &[
    "article",
    "article-journal",
    "article-magazine",
    "article-newspaper",
    "bill",
    "book",
    "broadcast",
    "chapter",
    "classic",
    "collection",
    "dataset",
    "document",
    "entry",
    "entry-dictionary",
    "entry-encyclopedia",
    "event",
    "figure",
    "graphic",
    "hearing",
    "interview",
    "legal_case",
    "legislation",
    "manuscript",
    "map",
    "motion_picture",
    "musical_score",
    "pamphlet",
    "paper-conference",
    "patent",
    "performance",
    "periodical",
    "personal_communication",
    "post",
    "post-weblog",
    "regulation",
    "report",
    "review",
    "review-book",
    "software",
    "song",
    "speech",
    "standard",
    "thesis",
    "treaty",
    "webpage",
];

/// What the services behind DOIs call it.
const THEIR_KINDS: &[(&str, &str)] = &[
    ("book-chapter", "chapter"),
    ("book-part", "chapter"),
    ("book-section", "chapter"),
    ("book-track", "chapter"),
    ("component", "figure"),
    ("dissertation", "thesis"),
    ("journal-article", "article-journal"),
    ("peer-review", "review"),
    ("posted-content", "article"),
    ("proceedings-article", "paper-conference"),
    ("reference-entry", "entry"),
    ("report-component", "report"),
    ("computer_program", "software"),
];

/// The kind of source that is called this somewhere.
fn kind_of(name: &str) -> &str {
    if KINDS.contains(&name) {
        return name;
    }
    let theirs = THEIR_KINDS.iter().find(|k| k.0 == name).map(|k| k.1);
    let whole = |of: &str| name.contains(of);
    theirs.unwrap_or(match () {
        _ if whole("journal") => "periodical",
        _ if whole("report") => "report",
        _ if whole("book") || whole("monograph") || whole("proceedings") => "book",
        _ => "document",
    })
}

/// Only the fields that a source can have. What services send has many more.
pub fn tidy(all: &Map<String, Value>) -> Map<String, Value> {
    let known = |k: &str| [NAMES, DATES, NUMBERS, TEXTS].iter().any(|l| l.contains(&k));
    let mut out: Map<String, Value> =
        all.iter().filter(|(k, _)| known(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    for (k, v) in &mut out {
        match v {
            // Some hand over one title as a list.
            Value::Array(l) if TEXTS.contains(&k.as_str()) || NUMBERS.contains(&k.as_str()) => {
                *v = l.first().cloned().unwrap_or(Value::Null);
            }
            Value::Array(l) if NAMES.contains(&k.as_str()) => {
                for n in l.iter_mut().filter_map(Value::as_object_mut) {
                    n.retain(|k, _| {
                        !matches!(k.as_str(), "sequence" | "affiliation" | "ORCID" | "authenticated-orcid")
                    });
                    if let Some(name) = n.remove("name") {
                        n.insert("literal".into(), name);
                    }
                }
            }
            _ => {}
        }
        // Signs of a page of the web are only that.
        if let Value::String(s) = v
            && s.contains('&')
        {
            *s = ["&lt;<", "&gt;>", "&quot;\"", "&#39;'", "&apos;'", "&nbsp;\u{a0}", "&amp;&"]
                .iter()
                .filter_map(|e| e.split_once(';'))
                .fold(s.clone(), |s, (name, sign)| s.replace(&format!("{name};"), sign));
        }
    }
    if let Some(Value::String(kind)) = out.get_mut("type") {
        *kind = kind_of(kind).to_string();
    }
    out.retain(|_, v| !v.is_null());
    out
}

fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
    .filter(|s| !s.trim().is_empty())
}

impl Item {
    pub fn id(&self) -> String {
        self.0.get("id").and_then(text_of).unwrap_or_default()
    }

    /// Gives the source another name by which citations know it.
    pub fn set_id(&mut self, id: &str) {
        self.0.insert("id".into(), Value::String(id.into()));
    }

    /// Reads a source, or nothing when it is not an object.
    pub fn read(v: &Value) -> Option<Item> {
        let mut out = Item(v.as_object()?.clone());
        out.read_note();
        Some(out)
    }

    /// Takes the fields that people write as lines in front of a note, such as `original-date: 1859`.
    fn read_note(&mut self) {
        let Some(note) = self.text("note") else { return };
        for line in note.lines() {
            let line = line.trim().trim_start_matches("{:").trim_end_matches('}');
            let Some((name, said)) = line.split_once(':') else { break };
            let (name, said) = (name.trim(), said.trim());
            let small = name.chars().all(|c| c.is_ascii_lowercase() || c == '-');
            if !(small || name.chars().all(|c| c.is_ascii_uppercase())) || said.is_empty() {
                break;
            }
            if NAMES.contains(&name) {
                let (family, given) = said.split_once("||").unwrap_or((said, ""));
                let one = serde_json::json!({ "family": family.trim(), "given": given.trim() });
                if let Value::Array(all) = self.0.entry(name).or_insert(Value::Array(Vec::new())) {
                    all.push(one);
                }
            } else if name == "type" || !self.0.contains_key(name) {
                self.0.insert(name.to_string(), Value::String(said.to_string()));
            }
        }
    }

    /// A field that is text or a number.
    pub fn text(&self, name: &str) -> Option<String> {
        if let Some(t) = self.0.get(name).and_then(text_of) {
            return Some(t);
        }
        let other = match name {
            "page-first" => {
                let page = self.text("page")?;
                return Some(page.split(['-', '–', ',', '&']).next().unwrap_or("").trim().to_string());
            }
            "title-short" => "shortTitle",
            "container-title-short" => "journalAbbreviation",
            "event-title" => "event",
            "event" => "event-title",
            _ => return None,
        };
        self.0.get(other).and_then(text_of)
    }

    pub fn kind(&self) -> &str {
        self.0.get("type").and_then(Value::as_str).unwrap_or("")
    }

    pub fn names(&self, name: &str) -> Vec<Name> {
        let Some(Value::Array(all)) = self.0.get(name) else { return Vec::new() };
        all.iter().filter_map(read_name).collect()
    }

    pub fn date(&self, name: &str) -> Option<Date> {
        self.0.get(name).and_then(read_date)
    }

    /// Whether the field is there and says something.
    pub fn has(&self, name: &str) -> bool {
        if DATES.contains(&name) {
            return self.date(name).is_some();
        }
        if NAMES.contains(&name) {
            return !self.names(name).is_empty();
        }
        self.text(name).is_some()
    }
}

fn read_name(v: &Value) -> Option<Name> {
    let part = |n: &str| v.get(n).and_then(text_of).map(|s| s.trim().to_string()).unwrap_or_default();
    let on = |n: &str| match v.get(n) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64() != Some(0),
        Some(Value::String(s)) => s == "true" || s == "1",
        _ => false,
    };
    let mut out = Name {
        family: part("family"),
        given: part("given"),
        dropping: part("dropping-particle"),
        particle: part("non-dropping-particle"),
        suffix: part("suffix"),
        comma_suffix: on("comma-suffix"),
        whole: part("literal"),
        fixed: on("static-ordering"),
    };
    if out.whole.is_empty() && !out.family.is_empty() && on("isInstitution") {
        out.whole = std::mem::take(&mut out.family);
    }
    if out.whole.is_empty() {
        out.split();
    }
    if out.whole.is_empty() && out.family.is_empty() {
        if out.given.is_empty() {
            return None;
        }
        out.family = std::mem::take(&mut out.given);
    }
    Some(out)
}

impl Name {
    /// Takes the particles out of a family name that has them in front, and out of a given name that ends in them. A
    /// given name can have "Jr." after a comma, and a family name in quotation marks stays as it is.
    fn split(&mut self) {
        if let Some(whole) = self.family.strip_prefix('"').and_then(|f| f.strip_suffix('"')) {
            self.family = whole.to_string();
            return;
        }
        if self.suffix.is_empty()
            && let Some((given, suffix)) = self.given.clone().split_once(',')
        {
            let bare = suffix.trim_start_matches('!');
            self.comma_suffix |= bare != suffix;
            (self.given, self.suffix) = (given.trim().to_string(), bare.trim().to_string());
        }
        if !self.particle.is_empty() || !self.dropping.is_empty() {
            return;
        }
        let small = |w: &str| w.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_lowercase);
        let words: Vec<&str> = self.family.split(' ').collect();
        let n = words.iter().take(words.len() - 1).take_while(|w| small(w)).count();
        if n > 0 {
            let (a, b) = words.split_at(n);
            (self.particle, self.family) = (a.join(" "), b.join(" "));
            if self.particle.ends_with(['\'', '’']) {
                self.particle.push(' ');
            }
        } else if let Some(at) = self.family.find(['\'', '’', '-'])
            && self.family[..at].chars().all(char::is_lowercase)
            && at > 0
            && self.family[at..].chars().nth(1).is_some_and(char::is_uppercase)
        {
            let to = at + self.family[at..].chars().next().map_or(0, char::len_utf8);
            (self.particle, self.family) = (self.family[..to].to_string(), self.family[to..].to_string());
        }
        let words: Vec<&str> = self.given.split(' ').collect();
        let n = words.iter().skip(1).rev().take_while(|w| small(w)).count();
        if n > 0 {
            let (a, b) = words.split_at(words.len() - n);
            (self.given, self.dropping) = (a.join(" "), b.join(" "));
        }
    }
}

fn number_of(v: &Value) -> Option<i32> {
    match v {
        Value::Number(n) => n.as_i64().and_then(|n| i32::try_from(n).ok()),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// A season as one of the months after December.
fn season(v: &Value) -> Option<u32> {
    if let Some(n) = number_of(v) {
        return u32::try_from(n).ok().filter(|n| (1..=4).contains(n)).map(|n| n + 12);
    }
    let said = v.as_str()?.to_lowercase();
    let names = [&["spring"][..], &["summer"], &["autumn", "fall"], &["winter"]];
    names.iter().position(|n| n.contains(&said.as_str())).map(|n| n as u32 + 13)
}

/// No source is from so many years before or after our time.
const FURTHEST: i32 = 19_999;

fn read_date(v: &Value) -> Option<Date> {
    if let Some(said) = text_of(v) {
        return Some(parse_date(&said));
    }
    let v = v.as_object()?;
    let on = |n: &str| match v.get(n) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64() != Some(0),
        Some(Value::String(s)) => !s.is_empty() && s != "0" && s != "false",
        _ => false,
    };
    let circa = on("circa");
    let day = |parts: &Value| {
        let parts = parts.as_array()?;
        let at = |n: usize| parts.get(n).and_then(number_of);
        let year = at(0)?.clamp(-FURTHEST, FURTHEST);
        // Other programs count the seasons from 21.
        let month = match at(1).unwrap_or(0) {
            m @ 13..=16 => m,
            m @ 17..=20 => m - 4,
            m @ 21..=24 => m - 8,
            m @ 0..=12 => m,
            _ => 0,
        };
        let day = at(2).unwrap_or(0).clamp(0, 31);
        Some(Day { year, month: month as u32, day: day as u32 })
    };
    if let Some(Value::Array(all)) = v.get("date-parts")
        && let Some(mut from) = all.first().and_then(day)
    {
        if from.month == 0
            && let Some(s) = v.get("season").and_then(season)
        {
            from.month = s;
        }
        let to = all.get(1).and_then(day).filter(|t| *t != from);
        return Some(Date { from, to, circa, said: None });
    }
    if let Some(said) = v.get("literal").and_then(text_of) {
        return Some(Date { circa, said: Some(said), ..Date::default() });
    }
    if let Some(raw) = v.get("raw").and_then(text_of) {
        let d = parse_date(&raw);
        return Some(Date { circa: circa || d.circa, ..d });
    }
    // As older programs wrote it.
    let year = v.get("year").and_then(number_of)?.clamp(-FURTHEST, FURTHEST);
    let part = |n: &str| v.get(n).and_then(number_of).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
    Some(Date {
        from: Day { year, month: part("month").min(12), day: part("day").min(31) },
        to: None,
        circa,
        said: None,
    })
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

fn parse_day(s: &str) -> Option<Day> {
    let s = s.trim();
    let year_of = |s: &str| {
        let digits = s.trim_start_matches('-');
        let ok = !digits.is_empty() && digits.len() <= 4 && digits.chars().all(|c| c.is_ascii_digit());
        ok.then(|| s.parse::<i32>().ok()).flatten()
    };
    if let Some(year) = year_of(s) {
        return Some(Day { year, ..Day::default() });
    }
    let lead = if s.starts_with('-') { "-" } else { "" };
    let parts: Vec<&str> = s.trim_start_matches('-').split(['-', '/', '.']).map(str::trim).collect();
    let small = |s: &str| s.parse::<u32>().ok().filter(|_| s.len() <= 2);
    if let [y, rest @ ..] = &parts[..]
        && y.len() >= 3
        && let Some(year) = year_of(&format!("{lead}{y}"))
        && (1..=2).contains(&rest.len())
    {
        let month = small(rest[0]).filter(|m| (1..=12).contains(m))?;
        let day = rest.get(1).map_or(Some(0), |d| small(d).filter(|d| (1..=31).contains(d)))?;
        return Some(Day { year, month, day });
    }
    if let [m, d, y] = &parts[..]
        && y.len() == 4
        && let (Some(year), Some(m), Some(d)) = (year_of(y), small(m), small(d))
    {
        let (month, day) = if m > 12 { (d, m) } else { (m, d) };
        return (month <= 12 && day <= 31).then_some(Day { year, month, day });
    }
    let mut out = Day::default();
    let (mut year, mut words) = (None, 0);
    for w in s.split([' ', ',', '.']).filter(|w| !w.is_empty()) {
        let low = w.to_lowercase();
        let seasons = ["spring", "summer", "autumn", "winter"];
        if let Some(m) = MONTHS.iter().position(|m| low.starts_with(m)).filter(|_| low.chars().all(char::is_alphabetic))
        {
            out.month = m as u32 + 1;
        } else if let Some(m) = seasons.iter().position(|m| low == *m || (low == "fall" && *m == "autumn")) {
            out.month = m as u32 + 13;
        } else if let Some(d) = small(w).filter(|d| (1..=31).contains(d) && out.day == 0) {
            out.day = d;
        } else {
            year = Some(year_of(w).filter(|_| w.len() >= 3)?);
        }
        words += 1;
    }
    out.year = year?;
    (words <= 3 && (out.day == 0 || out.month != 0)).then_some(out)
}

impl Date {
    /// The date as a source keeps it.
    pub fn to_value(&self) -> Value {
        let day = |d: &Day| {
            let parts = [d.year, d.month as i32, d.day as i32];
            parts[..parts.iter().skip(1).take_while(|p| **p != 0).count() + 1].to_vec()
        };
        let mut out = match &self.said {
            Some(said) => serde_json::json!({ "literal": said }),
            None => {
                let all: Vec<_> = std::iter::once(&self.from).chain(&self.to).map(day).collect();
                serde_json::json!({ "date-parts": all })
            }
        };
        if self.circa {
            out["circa"] = true.into();
        }
        out
    }
}

/// Reads a date as a person writes it, such as `2004-05-01`, `May 2004` or `2004/2006`.
pub fn parse_date(s: &str) -> Date {
    let t = s.trim();
    let low = t.to_lowercase();
    let lead = ["circa ", "ca. ", "ca ", "c. "].iter().find(|c| low.starts_with(**c)).map_or(0, |c| c.len());
    let circa = lead > 0 || t.ends_with('?') || t.ends_with('~');
    let body = t[lead..].trim_end_matches(['?', '~']).trim();
    if let Some(from) = parse_day(body) {
        return Date { from, to: None, circa, said: None };
    }
    for by in ["/", "–", " - ", "-"] {
        if let Some((a, b)) = body.split_once(by)
            && let Some(to) = parse_day(b)
        {
            // "May-June 2004" has its year only once.
            let from = parse_day(a).or_else(|| parse_day(&format!("{a} {}", to.year)));
            if let Some(from) = from {
                return Date { from, to: Some(to).filter(|t| *t != from), circa, said: None };
            }
        }
    }
    Date { said: Some(t.to_string()), circa, ..Date::default() }
}
