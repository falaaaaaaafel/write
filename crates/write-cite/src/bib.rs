//! Reads BibTeX and BibLaTeX.
use crate::{
    files::{FromFile, Maker, doi_in, pages},
    item::{OTHERS, parse_date},
};
use biblatex::{Bibliography, Chunk, ChunksRef, Entry, EntryType, Person, RawBibliography, RawChunk, Spanned};
use serde_json::{Map, Value, json};
use std::{
    borrow::Cow,
    collections::{BTreeSet, HashMap, HashSet},
};

/// The entries of a file on their own, so that one with a mistake does not keep the others out.
#[derive(Default)]
struct Parts<'a> {
    /// What is defined for all of them, such as `@string{jan = "January"}`.
    strings: Vec<Cow<'a, str>>,
    entries: Vec<Cow<'a, str>>,
}

fn parts(text: &str) -> Parts<'_> {
    let mut out = Parts::default();
    let bytes = text.as_bytes();
    let mut at = 0;
    while let Some(from) = text[at..].find('@').map(|n| at + n) {
        let word: usize = bytes[from + 1..].iter().take_while(|b| b.is_ascii_alphanumeric()).count();
        let open = from + 1 + word;
        let open = open + bytes[open..].iter().take_while(|b| b.is_ascii_whitespace()).count();
        let ends = match bytes.get(open) {
            Some(b'{') => (b'{', b'}'),
            Some(b'(') => (b'(', b')'),
            _ => {
                at = from + 1;
                continue;
            }
        };
        let (mut deep, mut end, mut skip) = (0, None, false);
        for (n, b) in bytes.iter().enumerate().skip(open) {
            match *b {
                _ if skip => skip = false,
                b'\\' => skip = true,
                b if b == ends.0 => deep += 1,
                b if b == ends.1 => {
                    deep -= 1;
                    if deep == 0 {
                        end = Some(n + 1);
                        break;
                    }
                }
                // One without an end stops where the next begins.
                b'@' if n > 0 && bytes[n - 1] == b'\n' => {
                    end = Some(n);
                    break;
                }
                _ => {}
            }
        }
        let end = end.unwrap_or(text.len());
        // The library knows only braces around an entry.
        let part = match text[..end].strip_suffix(')') {
            Some(inside) if ends.0 == b'(' => format!("{}{{{}}}", &text[from..open], &inside[open + 1..]).into(),
            _ => Cow::Borrowed(&text[from..end]),
        };
        match text[from + 1..from + 1 + word].to_ascii_lowercase().as_str() {
            "comment" | "preamble" | "" => {}
            "string" => out.strings.push(part),
            _ => out.entries.push(part),
        }
        at = end.max(from + 1);
    }
    out
}

/// The start of an entry with its name, and its fields. For one with a mistake, such as a missing comma.
fn fields(entry: &str) -> (&str, Vec<&str>) {
    let Some(mut at) = entry.find([',', '=']).filter(|at| entry[*at..].starts_with(',')) else {
        return (entry, vec![]);
    };
    let (head, bytes) = (&entry[..at], entry.as_bytes());
    let past = |mut at: usize, is: fn(u8) -> bool| {
        while bytes.get(at).is_some_and(|b| is(*b)) {
            at += 1;
        }
        at
    };
    let space = |b: u8| b.is_ascii_whitespace();
    let in_word = |b: u8| !b.is_ascii_whitespace() && !b"=,{}\"#".contains(&b);
    // Where the braces or quotes that open here end.
    let closed = |from: usize| {
        let (mut deep, mut skip) = (0, false);
        for (n, b) in bytes.iter().enumerate().skip(from) {
            match *b {
                _ if skip => skip = false,
                b'\\' => skip = true,
                b'{' => deep += 1,
                b'}' => deep -= 1,
                b'"' if deep == 0 && n > from && bytes[from] == b'"' => return Some(n + 1),
                _ => {}
            }
            if deep == 0 && bytes[from] == b'{' {
                return Some(n + 1);
            }
        }
        None
    };
    let mut out = Vec::new();
    loop {
        at = past(at, |b| b.is_ascii_whitespace() || b == b',');
        let from = at;
        at = past(past(at, in_word), space);
        if at == from || bytes.get(at) != Some(&b'=') {
            return (head, out);
        }
        loop {
            at = past(at + 1, space);
            let end = match bytes.get(at) {
                Some(b'{' | b'"') => closed(at),
                _ => Some(past(at, in_word)).filter(|end| *end > at),
            };
            let Some(end) = end else { return (head, out) };
            at = past(end, space);
            if bytes.get(at) != Some(&b'#') {
                out.push(&entry[from..end]);
                break;
            }
        }
    }
}

/// The name of an entry, or how it begins.
fn name_of(entry: &str) -> String {
    let inside = entry.split_once(['{', '(']).map_or(entry, |(_, r)| r);
    inside.split([',', '\n', '}']).next().unwrap_or("").trim().chars().take(40).collect()
}

/// An entry, and the names of those that it takes over from.
#[derive(Clone)]
struct Found {
    entry: Entry,
    parents: Vec<String>,
}

/// Reads one entry. `None` when it has a mistake.
fn parse(strings: &str, entry: &str) -> Option<Found> {
    // The library calls itself for what stands in braces.
    let mut deep = 0i32;
    if entry.bytes().any(|b| {
        deep += i32::from(b == b'{') - i32::from(b == b'}');
        deep > 50
    }) {
        return None;
    }
    let text = format!("{strings}{entry}");
    let mut raw = RawBibliography::parse(&text).ok()?;
    let [e] = &mut raw.entries[..] else { return None };
    let mut parents = Vec::new();
    // The library would follow these for ever when they lead back.
    e.v.fields.retain(|f| {
        let leads = ["crossref", "xdata"].iter().any(|n| f.key.v.eq_ignore_ascii_case(n));
        for c in f.value.v.iter().filter(|_| leads) {
            if let RawChunk::Normal(s) = c.v {
                parents.extend(s.split(',').map(|s| s.trim().to_string()));
            }
        }
        !leads
    });
    let entry = Bibliography::from_raw(raw).ok()?.into_vec().pop()?;
    Some(Found { entry, parents })
}

/// The same entry with braces around values that have a quote inside, as in `"On {"}Signs{"}"`. The library would end
/// them there.
fn braced(entry: &str) -> Cow<'_, str> {
    let mut out = Cow::Borrowed(entry.as_bytes());
    let (mut deep, mut skip, mut open, mut inside) = (0, false, None, false);
    for (n, b) in entry.bytes().enumerate() {
        match b {
            _ if skip => skip = false,
            b'\\' => skip = true,
            b'{' => deep += 1,
            b'}' => deep -= 1,
            b'"' if deep == 1 => match open.take() {
                Some(from) if inside => {
                    let out = out.to_mut();
                    (out[from], out[n]) = (b'{', b'}');
                }
                Some(_) => {}
                None => (open, inside) = (Some(n), false),
            },
            b'"' => inside = true,
            _ => {}
        }
    }
    match out {
        Cow::Owned(all) => String::from_utf8(all).map_or(entry.into(), Cow::Owned),
        Cow::Borrowed(_) => entry.into(),
    }
}

/// Reads one entry, without the fields that have a mistake. Says whether there were any.
fn rescue(strings: &str, entry: &str) -> Option<(Found, bool)> {
    let entry = &*braced(entry);
    if let Some(found) = parse(strings, entry) {
        return Some((found, false));
    }
    let (head, fields) = fields(entry);
    let good = |f: &&str| parse(strings, &format!("{head},{f}}}")).is_some();
    let kept: Vec<&str> = fields.iter().copied().filter(good).collect();
    let found = parse(strings, &format!("{head},{}}}", kept.join(",")))?;
    (!kept.is_empty()).then_some((found, kept.len() < fields.len()))
}

/// The abbreviations of a file.
struct Strings<'a> {
    all: Vec<&'a str>,
    /// Where those of a name are, in small letters.
    places: HashMap<String, Vec<usize>>,
}

impl<'a> Strings<'a> {
    fn of(all: &'a [Cow<str>]) -> Self {
        // One with a mistake would spoil every entry.
        let all: Vec<&str> = all.iter().map(|s| &**s).filter(|s| RawBibliography::parse(s).is_ok()).collect();
        let mut places: HashMap<String, Vec<usize>> = HashMap::new();
        for (n, s) in all.iter().enumerate() {
            let name = s.split(['{', '=']).nth(1).unwrap_or("").trim().to_lowercase();
            places.entry(name).or_default().push(n);
        }
        Strings { all, places }
    }

    /// Those that an entry can need, as it has their names in it. All of them would be read again for each entry.
    fn for_entry(&self, entry: &str) -> String {
        let (mut wanted, mut next) = (BTreeSet::new(), vec![entry]);
        while let Some(text) = next.pop() {
            for word in text.split(|c: char| c.is_whitespace() || "=,{}\"#".contains(c)) {
                for n in self.places.get(&word.to_lowercase()).into_iter().flatten() {
                    if wanted.insert(*n) {
                        next.push(self.all[*n]);
                    }
                }
            }
        }
        wanted.iter().flat_map(|n| [self.all[*n], "\n"]).collect()
    }
}

pub(crate) fn read(text: &str) -> FromFile {
    let parts = parts(text);
    let mut out = FromFile::default();
    let strings = Strings::of(&parts.strings);
    let mut all: Vec<Found> = Vec::new();
    for e in &parts.entries {
        match rescue(&strings.for_entry(e), e) {
            Some((found, partly)) => {
                if partly {
                    out.partly.push(found.entry.key.clone());
                }
                all.push(found);
            }
            None => out.bad.push(name_of(e)),
        }
    }
    let mut by_name = HashMap::new();
    for (n, f) in all.iter().enumerate() {
        by_name.entry(f.entry.key.as_str()).or_insert(n);
    }
    for f in &all {
        let mut e = f.entry.clone();
        // One that is on the way already is not followed again.
        let (mut seen, mut next) = (HashSet::from([f.entry.key.clone()]), f.parents.clone());
        while let Some(name) = next.pop() {
            let Some(from) = by_name.get(name.as_str()).map(|n| &all[*n]) else { continue };
            if seen.insert(name) {
                inherit(&mut e, &from.entry);
                next.extend(from.parents.iter().cloned());
            }
        }
        if e.entry_type != EntryType::XData {
            out.sources.push(source(&e));
        }
    }
    out
}

/// Gives a part what the whole that it is in says, and it does not.
fn inherit(e: &mut Entry, from: &Entry) {
    let data = from.entry_type == EntryType::XData;
    let title = match &from.entry_type {
        EntryType::MvBook | EntryType::MvCollection | EntryType::MvReference | EntryType::MvProceedings => "main",
        EntryType::Periodical => "journal",
        _ => "book",
    };
    for (name, value) in &from.fields {
        let name = match name.as_str() {
            n if data => n.to_string(),
            "title" | "subtitle" => format!("{title}{name}"),
            "author" if !matches!(e.entry_type, EntryType::InBook | EntryType::Book) => continue,
            // These are about the whole alone.
            "titleaddon" | "shorttitle" | "note" | "addendum" | "label" | "doi" | "url" | "urldate" | "pages"
            | "pagetotal" | "eprint" | "abstract" | "keywords" | "file" => continue,
            n => n.to_string(),
        };
        // A month belongs to its own year.
        let dated = ["date", "year"].iter().any(|n| e.fields.contains_key(*n));
        if !(dated && ["date", "year", "month", "day"].contains(&name.as_str())) {
            e.fields.entry(name).or_insert_with(|| value.clone());
        }
    }
}

/// Text in which some TeX is left: commands that say how letters look, and `~` for a space.
/// With `marks` their looks are kept, as a source has them.
fn untex(s: &str, marks: bool) -> String {
    let (mut out, mut closes) = (String::new(), Vec::new());
    let mut rest = s;
    while let Some(at) = rest.find(['\\', '~']) {
        out += &rest[..at];
        let is_space = rest[at..].starts_with('~');
        rest = &rest[at + 1..];
        if is_space {
            out.push('\u{a0}');
            continue;
        }
        let word = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let tag = match &rest[..word] {
            _ if !marks => None,
            "emph" | "textit" | "it" | "em" | "itshape" | "textsl" => Some(("<i>", "</i>")),
            "textbf" | "bf" | "bfseries" => Some(("<b>", "</b>")),
            "textsuperscript" => Some(("<sup>", "</sup>")),
            "textsubscript" => Some(("<sub>", "</sub>")),
            _ => None,
        };
        rest = &rest[word..];
        let (open, close) = tag.unwrap_or_default();
        out += open;
        // What it is about stands in braces, or goes on until the end.
        let Some(inside) = rest.strip_prefix('{') else {
            if tag.is_some() {
                rest = rest.trim_start();
                closes.push(close);
            }
            continue;
        };
        let mut deep = 1;
        let end = inside.char_indices().find(|(_, c)| {
            deep += i32::from(*c == '{') - i32::from(*c == '}');
            deep == 0
        });
        let (about, then) = end.map_or((inside, ""), |(n, _)| (&inside[..n], &inside[n + 1..]));
        out += &untex(about, marks);
        out += close;
        rest = then;
    }
    out += rest;
    out.extend(closes.into_iter().rev());
    out
}

/// The text of a field, with the marks that a source can have.
fn said(chunks: ChunksRef) -> String {
    let mut out = String::new();
    let single = chunks.len() == 1;
    for c in chunks {
        match &c.v {
            Chunk::Verbatim(s) if !single && is_name(s) => {
                out += &format!("<span class=\"nocase\">{}</span>", untex(s, true));
            }
            // All of it in braces twice is a habit of some, and no name.
            Chunk::Normal(s) | Chunk::Verbatim(s) => out += &untex(s, true),
            Chunk::Math(s) => out += &formula(s),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether braces around this are to keep its capitals. A command or one letter with a sign has them anyway.
fn is_name(s: &str) -> bool {
    let sign = s.chars().count() == 1 && !s.is_ascii();
    s.chars().any(char::is_uppercase) && !s.starts_with('\\') && !sign
}

/// The text without any marks.
fn plain(chunks: ChunksRef) -> String {
    let all: String = chunks.iter().map(|c| c.v.get()).collect();
    all.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Small formulas in titles, such as `CO_2` and `\alpha`.
fn formula(s: &str) -> String {
    const LETTERS: [(&str, char); 36] = [
        ("alpha", 'α'),
        ("beta", 'β'),
        ("gamma", 'γ'),
        ("delta", 'δ'),
        ("epsilon", 'ε'),
        ("zeta", 'ζ'),
        ("eta", 'η'),
        ("theta", 'θ'),
        ("kappa", 'κ'),
        ("lambda", 'λ'),
        ("mu", 'μ'),
        ("nu", 'ν'),
        ("pi", 'π'),
        ("rho", 'ρ'),
        ("sigma", 'σ'),
        ("tau", 'τ'),
        ("phi", 'φ'),
        ("chi", 'χ'),
        ("psi", 'ψ'),
        ("omega", 'ω'),
        ("Gamma", 'Γ'),
        ("Delta", 'Δ'),
        ("Lambda", 'Λ'),
        ("Sigma", 'Σ'),
        ("Phi", 'Φ'),
        ("Omega", 'Ω'),
        ("times", '×'),
        ("pm", '±'),
        ("sim", '∼'),
        ("approx", '≈'),
        ("leq", '≤'),
        ("geq", '≥'),
        ("infty", '∞'),
        ("circ", '°'),
        ("cdot", '·'),
        ("rightarrow", '→'),
    ];
    let mut out = String::new();
    let mut rest = s.chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            '\\' => {
                let mut word = String::new();
                while let Some(c) = rest.next_if(char::is_ascii_alphabetic) {
                    word.push(c);
                }
                // Those for how letters look have them after the word, and are left out.
                out.extend(LETTERS.iter().find(|(n, _)| *n == word).map(|(_, sign)| *sign));
                rest.next_if_eq(&' ');
            }
            '^' | '_' => {
                let mut inside = String::new();
                if rest.next_if_eq(&'{').is_some() {
                    inside = rest.by_ref().take_while(|c| *c != '}').collect();
                } else {
                    inside.extend(rest.next());
                }
                let tag = if c == '^' { "sup" } else { "sub" };
                out += &format!("<{tag}>{}</{tag}>", formula(&inside));
            }
            '{' | '}' => {}
            c => out.push(c),
        }
    }
    out
}

/// The persons in a field. One that is all in braces is a body, such as `{World Health Organization}`.
fn people(chunks: ChunksRef) -> Vec<Value> {
    let mut all: Vec<Vec<Spanned<Chunk>>> = vec![Vec::new()];
    for c in chunks {
        let c = Spanned::zero(match &c.v {
            Chunk::Normal(s) => Chunk::Normal(untex(s, false).replace('\u{a0}', " ")),
            Chunk::Verbatim(s) | Chunk::Math(s) => Chunk::Verbatim(untex(s, false).replace('\u{a0}', " ")),
        });
        let Chunk::Normal(s) = &c.v else {
            all.last_mut().expect("there is always one").push(c.clone());
            continue;
        };
        let mut words = Vec::new();
        for w in s.split_inclusive(char::is_whitespace) {
            if w.trim().eq_ignore_ascii_case("and") {
                let text: String = std::mem::take(&mut words).concat();
                all.last_mut().expect("there is always one").push(Spanned::zero(Chunk::Normal(text)));
                all.push(Vec::new());
            } else {
                words.push(w);
            }
        }
        let text: String = words.concat();
        all.last_mut().expect("there is always one").push(Spanned::zero(Chunk::Normal(text)));
    }
    let all: Vec<Value> = all.into_iter().filter_map(|n| person(&n)).collect();
    if matches!(&all[..], [one] if one["literal"] == OTHERS) { Vec::new() } else { all }
}

fn person(chunks: ChunksRef) -> Option<Value> {
    let parts: Vec<&Chunk> = chunks.iter().map(|c| &c.v).filter(|c| !c.get().trim().is_empty()).collect();
    if let [Chunk::Verbatim(s)] = parts[..] {
        return Some(json!({ "literal": s.trim() }));
    }
    let mut p = Person::parse(chunks);
    // Without any capitals the first name looks like a particle.
    if p.given_name.is_empty() && p.name.starts_with(char::is_lowercase) && !plain(chunks).contains(',') {
        p.given_name = std::mem::take(&mut p.prefix);
    }
    let mut out = Map::new();
    let mut put = |n: &str, s: &str| {
        if !s.trim().is_empty() {
            out.insert(n.into(), s.trim().into());
        }
    };
    put("family", &p.name);
    put("given", &p.given_name);
    put("non-dropping-particle", &p.prefix);
    put("suffix", &p.suffix);
    if out.len() == 1 && out.contains_key("family") && p.name.eq_ignore_ascii_case(OTHERS) {
        return Some(json!({ "literal": OTHERS }));
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// The date in the fields that begin with this, such as `url`. The one of a source has no such beginning.
fn date(e: &Entry, of: &str) -> Option<Value> {
    let get = |n: &str| e.get(&format!("{of}{n}")).map(plain).filter(|s| !s.is_empty());
    if let Some(all) = get("date") {
        // One that goes on until now has nothing after the slash.
        let all = all.replace("-00", "");
        let all = all.trim_end_matches("..").trim_end_matches('/');
        return Some(parse_date(all).to_value());
    }
    let year = get("year")?;
    let month = get("month").unwrap_or_default().replace(['~', '\u{a0}'], " ");
    let all = match (month.trim().parse::<u32>().ok(), get("day")) {
        (Some(0), _) => year.clone(),
        (Some(m), Some(d)) => format!("{year}-{m:02}-{d:0>2}"),
        (Some(m), None) => format!("{year}-{m:02}"),
        (None, d) => format!("{} {month} {year}", d.unwrap_or_default()),
    };
    let all = parse_date(&all);
    Some(if all.said.is_some() { parse_date(&year) } else { all }.to_value())
}

/// A number for `2nd` and `Second`, and else what it says.
fn edition(s: &str) -> String {
    const WORDS: [&str; 10] =
        ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];
    let low = s.to_lowercase();
    if let Some(n) = WORDS.iter().position(|w| *w == low) {
        return (n + 1).to_string();
    }
    let digits: String = low.chars().take_while(char::is_ascii_digit).collect();
    if !digits.is_empty() && ["", "st", "nd", "rd", "th", "."].contains(&&low[digits.len()..]) {
        return digits;
    }
    s.to_string()
}

fn language(s: &str) -> String {
    const NAMES: [(&str, &str); 22] = [
        ("english", "en"),
        ("american", "en-US"),
        ("usenglish", "en-US"),
        ("british", "en-GB"),
        ("ukenglish", "en-GB"),
        ("australian", "en-AU"),
        ("indonesian", "id-ID"),
        ("bahasa", "id-ID"),
        ("malay", "ms"),
        ("german", "de-DE"),
        ("ngerman", "de-DE"),
        ("austrian", "de-AT"),
        ("french", "fr-FR"),
        ("spanish", "es-ES"),
        ("italian", "it-IT"),
        ("dutch", "nl-NL"),
        ("portuguese", "pt-PT"),
        ("brazilian", "pt-BR"),
        ("russian", "ru-RU"),
        ("arabic", "ar"),
        ("japanese", "ja-JP"),
        ("chinese", "zh-CN"),
    ];
    NAMES.iter().find(|(n, _)| *n == s.to_lowercase()).map_or(s.to_string(), |(_, l)| l.to_string())
}

/// What CSL calls an entry of this kind.
fn kind(e: &Entry) -> &'static str {
    let sub = e.get("entrysubtype").map(plain).unwrap_or_default().to_lowercase();
    match &e.entry_type {
        EntryType::Article if sub.contains("newspaper") => "article-newspaper",
        EntryType::Article if sub.contains("magazine") => "article-magazine",
        EntryType::Article | EntryType::SuppPeriodical => "article-journal",
        EntryType::Periodical => "periodical",
        EntryType::Booklet => "pamphlet",
        EntryType::InBook | EntryType::InCollection | EntryType::BookInBook => "chapter",
        EntryType::SuppBook | EntryType::SuppCollection => "chapter",
        EntryType::InProceedings => "paper-conference",
        EntryType::InReference => "entry-encyclopedia",
        EntryType::MastersThesis | EntryType::PhdThesis | EntryType::Thesis => "thesis",
        EntryType::TechReport | EntryType::Report => "report",
        EntryType::Unpublished => "manuscript",
        EntryType::Online => "webpage",
        EntryType::Patent => "patent",
        EntryType::Software => "software",
        EntryType::Dataset => "dataset",
        EntryType::Unknown(name) => match name.to_lowercase().as_str() {
            "artwork" | "image" => "graphic",
            "audio" | "music" => "song",
            "movie" | "video" => "motion_picture",
            "letter" => "personal_communication",
            "legislation" | "legal" => "legislation",
            "jurisdiction" => "legal_case",
            "review" => "review",
            "standard" => "standard",
            "performance" => "performance",
            _ => "document",
        },
        EntryType::Misc => "document",
        _ => "book",
    }
}

fn source(e: &Entry) -> Map<String, Value> {
    let get = |names: &[&str]| {
        let of = |n: &&str| e.get(n).map(said).filter(|s| !s.is_empty());
        names.iter().find_map(of).unwrap_or_default()
    };
    let bare = |names: &[&str]| {
        let of = |n: &&str| e.get(n).map(plain).filter(|s| !s.is_empty());
        names.iter().find_map(of).unwrap_or_default()
    };
    let both = |title: &[&str], sub: &str| match (get(title), get(&[sub])) {
        (t, s) if s.is_empty() || t.is_empty() => t,
        (t, s) if t.ends_with(['?', '!', ':']) => format!("{t} {s}"),
        (t, s) => format!("{t}: {s}"),
    };
    let mut out = Maker::default();
    let is_web = matches!(kind(e), "document" | "webpage" | "manuscript" | "article-journal");
    let kept = bare(&["eprint"]);
    let archive = bare(&["eprinttype", "archiveprefix"]);
    let preprint = !kept.is_empty() && is_web && get(&["journal", "journaltitle"]).is_empty();
    out.put("type", if preprint { "article" } else { kind(e) });
    out.put("id", &e.key);
    out.put("citation-key", &e.key);
    let roles = [
        ("author", "author"),
        ("editor", "editor"),
        ("translator", "translator"),
        ("container-author", "bookauthor"),
        ("director", "director"),
    ];
    for (field, name) in roles {
        out.names(field, e.get(name).map(people).unwrap_or_default());
    }
    out.put("title", &both(&["title"], "subtitle"));
    out.put("title-short", &get(&["shorttitle"]));
    if out.is(&["chapter", "paper-conference", "entry-encyclopedia"]) {
        out.put("container-title", &both(&["booktitle", "maintitle"], "booksubtitle"));
    }
    out.put("container-title", &both(&["journaltitle", "fjournal", "journal"], "journalsubtitle"));
    if out.0.get("container-title").and_then(Value::as_str) != Some(&get(&["journal"])) {
        out.put("container-title-short", &get(&["journal"]));
    }
    out.put("container-title-short", &get(&["shortjournal"]));
    out.put("collection-title", &get(&["series"]));
    out.put("event-title", &get(&["eventtitle"]));
    out.put("event-place", &bare(&["venue"]));
    out.put("volume", &bare(&["volume"]));
    let number = bare(&["number"]);
    if out.is(&["article-journal", "article-magazine", "article-newspaper", "periodical"]) {
        out.put("issue", &number);
        out.put("issue", &bare(&["issue"]));
    } else if out.is(&["book", "chapter", "paper-conference", "entry-encyclopedia", "pamphlet"]) {
        out.put("collection-number", &number);
    } else {
        out.put("number", &number);
    }
    out.put("page", &pages(&bare(&["pages"])));
    out.put("chapter-number", &bare(&["chapter"]));
    out.put("number-of-pages", &bare(&["pagetotal"]));
    out.put("number-of-volumes", &bare(&["volumes"]));
    out.put("edition", &edition(&bare(&["edition"])));
    if out.is(&["thesis", "report"]) {
        out.put("publisher", &get(&["school", "institution"]));
    }
    let how = bare(&["howpublished"]);
    let address = |s: &str| s.starts_with("http://") || s.starts_with("https://");
    out.put("publisher", &get(&["publisher", "institution", "school", "organization"]));
    if !address(&how) {
        out.put("publisher", &get(&["howpublished"]));
    }
    if e.get("address").is_some() {
        out.put("event-place", &get(&["location"]));
    }
    out.put("publisher-place", &get(&["address", "location"]));
    let usual = match &e.entry_type {
        EntryType::PhdThesis => "PhD thesis",
        EntryType::MastersThesis => "Master’s thesis",
        _ => "",
    };
    let genre = match bare(&["type"]).as_str() {
        "phdthesis" => "PhD thesis".into(),
        "mathesis" => "Master’s thesis".into(),
        "techreport" => String::new(),
        _ => get(&["type"]),
    };
    out.put("genre", if genre.is_empty() { usual } else { &genre });
    if preprint {
        let is_arxiv = archive.is_empty() || archive.eq_ignore_ascii_case("arxiv");
        let (name, sign) = if is_arxiv { ("arXiv", "arXiv:") } else { (archive.as_str(), "") };
        out.put("publisher", name);
        out.put("number", &format!("{}{}", if kept.starts_with(sign) { "" } else { sign }, kept));
        if is_arxiv {
            out.put("URL", &format!("https://arxiv.org/abs/{}", kept.trim_start_matches("arXiv:")));
        }
    }
    out.date("issued", date(e, ""));
    out.date("event-date", date(e, "event"));
    out.date("original-date", date(e, "orig"));
    out.date("accessed", date(e, "url").filter(|d| d.get("date-parts").is_some()));
    out.put("DOI", &doi_in(&bare(&["doi"])).unwrap_or_default());
    out.put("URL", &bare(&["url"]));
    out.put("URL", if address(&how) { &how } else { "" });
    out.put("ISBN", &bare(&["isbn"]));
    out.put("ISSN", &bare(&["issn"]));
    out.put("PMID", &bare(&["pmid"]));
    out.put("language", &language(&bare(&["langid", "language"])));
    out.put("note", &get(&["note"]));
    out.0
}
