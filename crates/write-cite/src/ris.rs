//! Reads RIS, which libraries and publishers hand out.
use crate::{
    files::{FromFile, Maker, doi_in, pages},
    item::parse_date,
};
use serde_json::{Value, json};

const KINDS: [(&str, &str); 49] = [
    ("ABST", "article-journal"),
    ("ADVS", "motion_picture"),
    ("ART", "graphic"),
    ("BILL", "bill"),
    ("BLOG", "post-weblog"),
    ("BOOK", "book"),
    ("CASE", "legal_case"),
    ("CHAP", "chapter"),
    ("CHART", "graphic"),
    ("CLSWK", "book"),
    ("COMP", "software"),
    ("CONF", "paper-conference"),
    ("CPAPER", "paper-conference"),
    ("DATA", "dataset"),
    ("DBASE", "dataset"),
    ("DICT", "entry-dictionary"),
    ("EBOOK", "book"),
    ("ECHAP", "chapter"),
    ("EDBOOK", "book"),
    ("EJOUR", "article-journal"),
    ("ELEC", "webpage"),
    ("ENCYC", "entry-encyclopedia"),
    ("FIGURE", "figure"),
    ("GOVDOC", "report"),
    ("HEAR", "hearing"),
    ("ICOMM", "personal_communication"),
    ("INPR", "article-journal"),
    ("JFULL", "article-journal"),
    ("JOUR", "article-journal"),
    ("MANSCPT", "manuscript"),
    ("MAP", "map"),
    ("MGZN", "article-magazine"),
    ("MPCT", "motion_picture"),
    ("MUSIC", "musical_score"),
    ("NEWS", "article-newspaper"),
    ("PAMP", "pamphlet"),
    ("PAT", "patent"),
    ("PCOMM", "personal_communication"),
    ("RPRT", "report"),
    ("SER", "book"),
    ("SLIDE", "speech"),
    ("SOUND", "song"),
    ("STAND", "standard"),
    ("STAT", "legislation"),
    ("UNBILL", "bill"),
    ("THES", "thesis"),
    ("UNPB", "manuscript"),
    ("VIDEO", "motion_picture"),
    ("WEB", "webpage"),
];

fn name(s: &str) -> Option<Value> {
    let mut parts = s.split(',').map(str::trim);
    let family = parts.next().filter(|f| !f.is_empty())?;
    let Some(given) = parts.next() else { return Some(json!({ "literal": family })) };
    let mut out = json!({ "family": family });
    if !given.is_empty() {
        out["given"] = given.into();
    }
    if let Some(suffix) = parts.next().filter(|s| !s.is_empty()) {
        out["suffix"] = suffix.into();
    }
    Some(out)
}

/// Such as `2020/03/14/`, with a season or something else after the last slash.
fn date(s: &str) -> Option<Value> {
    let s = s.trim();
    let mut parts = s.split(['/', '-']).map(str::trim);
    let year = parts.next().filter(|y| y.len() == 4).and_then(|y| y.parse::<i64>().ok());
    let Some(year) = year else { return (!s.is_empty()).then(|| parse_date(s).to_value()) };
    let mut all = vec![year];
    for most in [12, 31] {
        match parts.next().and_then(|p| p.parse::<i64>().ok()).filter(|p| (1..=most).contains(p)) {
            Some(p) => all.push(p),
            None => break,
        }
    }
    Some(json!({ "date-parts": [all] }))
}

/// The tag of a line and what it says. Some programs write one space where there should be two.
fn tag(line: &str) -> Option<(&str, &str)> {
    let (tag, said) = line.trim_start().split_once('-')?;
    let name = tag.trim_end();
    let is_tag = name.len() == 2 && name.starts_with(|c: char| c.is_ascii_uppercase());
    let is_tag = is_tag && name.ends_with(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit());
    let apart = tag.len() > 2 && (said.is_empty() || said.starts_with(char::is_whitespace));
    (is_tag && apart).then(|| (name, said.trim()))
}

/// Whether this is a file of this kind.
pub(crate) fn is_ris(text: &str) -> bool {
    text.lines().any(|l| tag(l).is_some_and(|(t, _)| t == "TY"))
}

pub(crate) fn read(text: &str) -> FromFile {
    let mut out = FromFile::default();
    let mut entry: Option<Vec<(String, String)>> = None;
    for line in text.lines() {
        match (tag(line), &mut entry) {
            (Some(("TY", said)), _) => {
                out.sources.extend(entry.take().map(source));
                entry = Some(vec![("TY".into(), said.into())]);
            }
            (Some(("ER", _)), _) => out.sources.extend(entry.take().map(source)),
            (Some((tag, said)), Some(e)) => e.push((tag.into(), said.into())),
            // A long text goes on in the next line.
            (None, Some(e)) if !line.trim().is_empty() => {
                if let Some((_, said)) = e.last_mut() {
                    *said = format!("{said} {}", line.trim());
                }
            }
            _ => {}
        }
    }
    out.sources.extend(entry.take().map(source));
    out
}

fn source(all: Vec<(String, String)>) -> serde_json::Map<String, Value> {
    let get = |tags: &[&str]| {
        let of = |t: &&str| all.iter().find(|(n, s)| n == t && !s.is_empty()).map(|(_, s)| s.clone());
        tags.iter().find_map(of).unwrap_or_default()
    };
    let names = |tags: &[&str]| {
        let of = |t: &&str| all.iter().filter(|(n, _)| n == t).filter_map(|(_, s)| name(s)).collect::<Vec<_>>();
        tags.iter().map(of).find(|n| !n.is_empty()).unwrap_or_default()
    };
    let kind = get(&["TY"]).to_uppercase();
    let kind = KINDS.iter().find(|(t, _)| *t == kind).map_or("document", |(_, k)| k);
    let mut out = Maker::default();
    out.put("type", kind);
    out.put("id", &get(&["ID"]));
    // Both tags mean the same, and some files mix them.
    let is_author = |t: &str| t == "AU" || t == "A1";
    out.names("author", all.iter().filter(|(t, _)| is_author(t)).filter_map(|(_, s)| name(s)).collect());
    let part = ["chapter", "paper-conference", "entry-dictionary", "entry-encyclopedia"].contains(&kind);
    let whole = kind == "book";
    // For a book the second names are those of its series.
    out.names("editor", if whole { names(&["ED"]) } else { names(&["ED", "A2"]) });
    out.names("collection-editor", if whole { names(&["A2"]) } else { names(&["A3"]) });
    out.names("translator", names(&["A4"]));
    out.put("title", &get(&["TI", "T1", "CT", if whole { "BT" } else { "TI" }]));
    if whole {
        out.put("collection-title", &get(&["T2", "T3"]));
    } else {
        out.put("container-title", &get(&["T2", "JF", "JO", "BT", "C3", "J2", "JA"]));
        out.put("collection-title", &get(&["T3"]));
    }
    let short = get(&["J2", "JA", "JO"]);
    if out.0.get("container-title").is_some_and(|t| t.as_str() != Some(&short)) {
        out.put("container-title-short", &short);
    }
    out.put("title-short", &get(&["ST"]));
    let day = get(&["DA"]);
    let year = get(&["PY", "Y1"]);
    // The day has the year too, when it is written as it should be.
    let full = date(&day).filter(|d| d.get("date-parts").is_some());
    out.date("issued", full.or_else(|| date(&year)).or_else(|| date(&day)));
    out.date("accessed", date(&get(&["Y2"])).filter(|d| d.get("date-parts").is_some()));
    out.put("volume", &get(&["VL"]));
    let number = get(&["IS", "M1"]);
    match kind {
        "article-journal" | "article-magazine" | "article-newspaper" => out.put("issue", &number),
        "report" | "patent" | "standard" | "legislation" | "bill" => out.put("number", &get(&["SN", "IS", "M1"])),
        _ => out.put("collection-number", &number),
    }
    let (first, last) = (get(&["SP"]), get(&["EP"]));
    match () {
        _ if first.is_empty() => {}
        _ if whole || kind == "thesis" => out.put("number-of-pages", &first),
        _ if last.is_empty() || last == first || first.contains(['-', '–']) => out.put("page", &pages(&first)),
        _ => out.put("page", &format!("{first}-{last}")),
    }
    out.put("publisher", &get(&["PB"]));
    out.put(
        if part { "event-place" } else { "publisher-place" },
        &if kind == "paper-conference" { get(&["C1"]) } else { String::new() },
    );
    out.put("publisher-place", &get(&["CY", "PP"]));
    out.put("edition", &get(&["ET"]));
    out.put("genre", &if kind == "thesis" || kind == "report" { get(&["M3"]) } else { String::new() });
    let number = get(&["SN"]);
    let long = number.chars().filter(char::is_ascii_digit).count() >= 9;
    if !out.is(&["report", "patent", "standard", "legislation", "bill"]) {
        out.put(if long { "ISBN" } else { "ISSN" }, &number);
    }
    out.put("DOI", &doi_in(&get(&["DO"])).or_else(|| doi_in(&get(&["M3"]))).unwrap_or_default());
    out.put("URL", &get(&["UR", "L1", "L2"]));
    out.put("language", &get(&["LA"]));
    out.0
}
