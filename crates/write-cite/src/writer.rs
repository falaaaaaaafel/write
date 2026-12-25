//! Writes one source as a style says: the texts, numbers, groups and conditions.
use crate::case;
use crate::item::Item;
use crate::number;
use crate::style::{El, Locale, Style};
use crate::tok::{Display, Look, Part, Tok, Toks, Wrap, raised, rich};
use crate::{Cite, Place};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Area {
    Citation,
    List,
}

/// What keeps a cite apart from others that would look the same.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Apart {
    /// So many names come before "et al." at least.
    pub more: usize,
    /// How much of each name is told at least, by list of names and by name: 1 is with initials, 2 is all of it.
    pub steps: Vec<Vec<u8>>,
    /// How many of the parts of the style are written that are only for this.
    pub choices: usize,
    /// The letter after the year, by its number.
    pub letter: Option<usize>,
}

/// Everything that is known when a source is written.
#[derive(Clone, Copy)]
pub(crate) struct Job<'a> {
    pub style: &'a Style,
    pub locale: &'a Locale,
    pub item: &'a Item,
    pub cite: &'a Cite,
    pub area: Area,
    pub place: Place,
    pub near: bool,
    /// Its number in the list of sources.
    pub number: usize,
    /// The note that cites it first.
    pub first_note: Option<u32>,
    pub apart: &'a Apart,
    /// The key that the text is for, when it is for sorting.
    pub key: Option<&'a El>,
    /// Without the first names.
    pub nameless: bool,
    /// The letter after the year is written where the style says.
    pub letter_placed: bool,
}

/// Whether a part of a style asked for fields, and whether one of them had something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    pub asked: bool,
    pub found: bool,
}

impl Seen {
    pub const FOUND: Seen = Seen { asked: true, found: true };
    pub const NOTHING: Seen = Seen { asked: true, found: false };

    fn add(&mut self, o: Seen) {
        self.asked |= o.asked;
        self.found |= o.found;
    }
}

/// A list of names as it was written, for telling cites apart.
#[derive(Clone, Debug, Default)]
pub(crate) struct Listed {
    pub names: Vec<crate::item::Name>,
    /// How many of them are written.
    pub shown: usize,
}

pub(crate) struct Writer<'a> {
    pub job: Job<'a>,
    /// Fields that stood in for names, which are not written again.
    done: Vec<String>,
    /// Fields that were written, while it matters.
    used: Vec<String>,
    /// The part of the style that is written, for the options of names in it.
    pub section: &'a El,
    pub lists: Vec<Listed>,
    /// Whether the first names were written.
    named: bool,
    /// Whether the letter after the year was.
    pub lettered: bool,
    /// Whether what is written stands in for names.
    standing: bool,
    /// Whether it stands in for the first names.
    pub leading: bool,
    /// The names that it stands in for, which say how others look that say nothing themselves.
    pub like: Option<&'a El>,
    /// How many parts of the style were asked for so far that only tell cites apart.
    pub choices: Cell<usize>,
}

pub(crate) fn dress(t: Toks, e: &El) -> Toks {
    let mut t = t;
    let looks = e.attrs.iter().filter_map(|(n, v)| {
        Some(match (n.as_str(), v.as_str()) {
            ("font-style", "italic") => Look::Italic(true),
            ("font-style", "oblique") => Look::Oblique,
            ("font-style", "normal") => Look::Italic(false),
            ("font-weight", "bold") => Look::Bold(true),
            ("font-weight", "light") => Look::Light,
            ("font-weight", "normal") => Look::Bold(false),
            ("font-variant", "small-caps") => Look::SmallCaps(true),
            ("font-variant", "normal") => Look::SmallCaps(false),
            ("text-decoration", "underline") => Look::Underline(true),
            ("text-decoration", "none") => Look::Underline(false),
            ("vertical-align", "sup") => Look::Raised,
            ("vertical-align", "sub") => Look::Lowered,
            ("vertical-align", "baseline") => Look::Level,
            _ => return None,
        })
    });
    for l in looks {
        t = t.wrap(Wrap::Look(l));
    }
    t
}

pub(crate) fn affix(t: Toks, e: &El) -> Toks {
    if t.is_empty() {
        return Toks::default();
    }
    let mut out = raised(e.get("prefix").unwrap_or(""));
    out.push(t);
    out.push(raised(e.get("suffix").unwrap_or("")));
    out
}

fn display(t: Toks, e: &El) -> Toks {
    let d = match e.get("display") {
        Some("block") => Display::Block,
        Some("left-margin") => Display::LeftMargin,
        Some("right-inline") => Display::RightInline,
        Some("indent") => Display::Indent,
        _ => return t,
    };
    t.wrap(Wrap::Display(d))
}

fn no_periods(t: Toks, e: &El) -> Toks {
    if !e.is_on("strip-periods") {
        return t;
    }
    Toks(t.0.into_iter().map(|t| if let Tok::Text(s) = t { Tok::Text(s.replace('.', "")) } else { t }).collect())
}

impl<'a> Writer<'a> {
    pub fn new(job: Job<'a>, section: &'a El) -> Writer<'a> {
        Writer {
            job,
            done: Vec::new(),
            used: Vec::new(),
            section,
            lists: Vec::new(),
            named: false,
            lettered: false,
            standing: false,
            leading: false,
            like: None,
            choices: Cell::new(0),
        }
    }

    /// Writes what is in the layout of a section.
    pub fn layout(&mut self, layout: &'a El) -> Toks {
        let mut out = Vec::new();
        self.kids(layout, &mut out);
        Toks::join(out, "")
    }

    /// Writes a macro, or a field by itself, for sorting.
    pub fn key(&mut self, key: &'a El) -> Toks {
        let mut out = Vec::new();
        if let Some(m) = key.get("macro").and_then(|m| self.job.style.macros.get(m)) {
            self.kids(m, &mut out);
        }
        Toks::join(out, "")
    }

    fn kids(&mut self, e: &'a El, out: &mut Vec<Toks>) -> Seen {
        let mut seen = Seen::default();
        for k in &e.kids {
            seen.add(self.el(k, out));
        }
        seen
    }

    /// Writes an element. A condition gives as many pieces as there are in it.
    pub fn el(&mut self, e: &'a El, out: &mut Vec<Toks>) -> Seen {
        let (t, seen) = match e.name.as_str() {
            "text" => self.text(e),
            "number" => self.number(e),
            "label" => self.label(e),
            "date" => self.date(e),
            "names" => self.names(e),
            "group" => {
                let mut parts = Vec::new();
                let seen = self.kids(e, &mut parts);
                if seen.asked && !seen.found {
                    return seen;
                }
                let t = Toks::join(parts, e.get("delimiter").unwrap_or(""));
                let found = !t.is_empty();
                (affix(dress(t, e), e), if found { Seen::FOUND } else { seen })
            }
            "choose" => return self.choose(e, out),
            _ => return Seen::default(),
        };
        out.push(display(t, e));
        seen
    }

    // --- Fields --------------------------------------------------------------------------------------

    /// What a field says, unless it stood in for names already.
    pub fn field(&self, name: &str) -> Option<String> {
        if self.done.iter().any(|d| d == name) {
            return None;
        }
        let j = &self.job;
        match name {
            "locator" => j.cite.locator.clone().filter(|l| !l.trim().is_empty() && j.area == Area::Citation),
            "citation-number" => Some(j.number.to_string()),
            "year-suffix" => j.apart.letter.map(letters),
            "first-reference-note-number" => {
                j.first_note.filter(|_| j.area == Area::Citation && j.place != Place::First).map(|n| n.to_string())
            }
            "citation-label" => j.item.text(name).or_else(|| Some(crate::label::label(j.item))).map(|l| {
                let letter = j.apart.letter.map(letters).unwrap_or_default();
                format!("{l}{letter}")
            }),
            _ => j.item.text(name),
        }
    }

    /// Whether the source has the field. One that stood in for names is still there.
    fn has(&self, name: &str) -> bool {
        match name {
            "citation-label" => false,
            "locator" | "citation-number" | "year-suffix" | "first-reference-note-number" => self.field(name).is_some(),
            _ => self.job.item.has(name),
        }
    }

    pub fn is_done(&self, name: &str) -> bool {
        self.done.iter().any(|d| d == name)
    }

    /// Notes that the names of a field were written. When they stand in for others, that is only once.
    pub fn note_names(&mut self, name: &str) {
        self.note_use(name);
        if self.standing {
            self.done.push(name.to_string());
        }
    }

    pub fn note_use(&mut self, name: &str) {
        self.used.push(name.to_string());
    }

    fn case(&self, t: Toks, e: &El) -> Toks {
        let Some(case) = e.get("text-case") else { return t };
        let own = self.job.item.text("language");
        case::turn(t, case, own.as_deref().unwrap_or(&self.job.locale.language), self.is_english())
    }

    /// Whether the source is in English, for what only English titles have.
    pub fn is_english(&self) -> bool {
        let said = self.job.item.text("language");
        said.map_or(self.job.locale.is_english(), |l| l.to_lowercase().starts_with("en"))
    }

    fn text(&mut self, e: &'a El) -> (Toks, Seen) {
        let done = |w: &Self, t: Toks, seen: Seen| {
            let t = w.case(no_periods(t, e), e);
            let t = if e.is_on("quotes") { t.wrap(Wrap::Quoted) } else { t };
            (affix(dress(t, e), e), seen)
        };
        if let Some(v) = e.get("value") {
            return done(self, rich(v), Seen::default());
        }
        if let Some(name) = e.get("term") {
            let many = e.is_on("plural");
            let word = self.job.locale.word(name, e.get("form").unwrap_or("long"), many).unwrap_or("");
            // That there is no date is something that is known.
            let seen = if name == "no date" { Seen::FOUND } else { Seen::default() };
            return done(self, raised(word).wrap(Wrap::Part(Part::Term)), seen);
        }
        if let Some(m) = e.get("macro") {
            let Some(m) = self.job.style.macros.get(m) else { return Default::default() };
            let mut parts = Vec::new();
            let seen = self.kids(m, &mut parts);
            if seen.asked && !seen.found {
                return (Toks::default(), seen);
            }
            let t = Toks::join(parts, "");
            let seen = if t.is_empty() { seen } else { Seen::FOUND };
            return done(self, t, seen);
        }
        let Some(name) = e.get("variable") else { return Default::default() };
        let short = if e.get("form") == Some("short") { self.field(&format!("{name}-short")) } else { None };
        let Some(said) = short.or_else(|| self.field(name)) else { return (Toks::default(), Seen::NOTHING) };
        self.note_use(name);
        let t = match name {
            "locator" => rich(&self.locator(&said)).wrap(Wrap::Part(Part::Locator)),
            "page" => Toks::text(self.pages(&said, true)),
            "chapter-number" | "collection-number" | "edition" | "issue" | "volume" if number::is_numeric(&said) => {
                raised(&self.pages(&said, false))
            }
            "citation-number" if self.job.key.is_some() => Toks::text(format!("{said:0>8}")),
            "citation-number" => Toks::text(said).wrap(Wrap::Part(Part::Number)),
            "year-suffix" => {
                self.lettered = true;
                Toks::text(said).wrap(Wrap::Part(Part::Letter))
            }
            "URL" | "DOI" => Toks::text(said),
            _ => rich(&narrow(&said)),
        };
        done(self, t, Seen::FOUND)
    }

    fn dash(&self) -> String {
        self.job.locale.word("page-range-delimiter", "long", false).filter(|d| !d.is_empty()).unwrap_or("–").to_string()
    }

    fn locator(&self, said: &str) -> String {
        self.pages(said, self.job.cite.label() == "page")
    }

    fn pages(&self, said: &str, short: bool) -> String {
        let format = self.job.style.root.get("page-range-format").filter(|_| short);
        number::pages(said.trim(), format, &self.dash()).replace(" & ", &self.and())
    }

    /// The sign between two numbers.
    fn and(&self) -> String {
        format!(" {} ", self.job.locale.word("and", "symbol", false).filter(|w| !w.is_empty()).unwrap_or("&"))
    }

    fn number(&mut self, e: &'a El) -> (Toks, Seen) {
        let Some(name) = e.get("variable") else { return Default::default() };
        let Some(said) = self.field(name) else { return (Toks::default(), Seen::NOTHING) };
        self.note_use(name);
        let pieces = number::numeric(&said);
        if self.job.key.is_some() {
            let n = pieces.map(|p| format!("{:0>12}", p[0].number));
            return (Toks::text(n.unwrap_or(said)), Seen::FOUND);
        }
        let form = e.get("form").unwrap_or("numeric");
        let t = match pieces {
            None if name == "locator" || name == "page" => {
                Toks::text(if name == "locator" { self.locator(&said) } else { self.pages(&said, true) })
            }
            None => rich(&said),
            Some(pieces) => {
                let mut out = String::new();
                for p in &pieces {
                    let n: u64 = p.number.parse().unwrap_or(0);
                    let bare = p.before.is_empty() && p.after.is_empty();
                    let gender = self.job.locale.gender(self.term_of(name));
                    let l = self.job.locale;
                    out += &p.before;
                    out += &match form {
                        "roman" if bare => number::roman(n).unwrap_or_else(|| p.number.clone()),
                        "ordinal" if bare => format!("{}{}", p.number, l.ordinal(n, gender)),
                        "long-ordinal" if bare => l
                            .long_ordinal(n, gender)
                            .map_or_else(|| format!("{}{}", p.number, l.ordinal(n, gender)), String::from),
                        _ => p.number.clone(),
                    };
                    out += &p.after;
                    out += &match p.by.as_str() {
                        "" => String::new(),
                        "," => ", ".into(),
                        "&" => self.and(),
                        _ => self.dash(),
                    };
                }
                raised(&out)
            }
        };
        let t = if name == "citation-number" { t.wrap(Wrap::Part(Part::Number)) } else { t };
        (affix(dress(self.case(t, e), e), e), Seen::FOUND)
    }

    /// The word that goes with a field.
    fn term_of<'n>(&'n self, name: &'n str) -> &'n str {
        if name == "locator" { self.job.cite.label() } else { name }
    }

    fn label(&mut self, e: &'a El) -> (Toks, Seen) {
        let Some(name) = e.get("variable") else { return Default::default() };
        let Some(said) = self.field(name) else { return (Toks::default(), Seen::NOTHING) };
        // A locator can say itself what it is, as in "vol. 1".
        let begins = said.trim().split_once(". ").is_some_and(|(w, _)| w.chars().all(|c| c.is_ascii_lowercase()));
        if name == "locator" && begins && self.job.cite.label() == "page" {
            return (Toks::default(), Seen::FOUND);
        }
        let many = match e.get("plural") {
            Some("always") => true,
            Some("never") => false,
            _ => number::is_many(name, &said),
        };
        let word = self.job.locale.word(self.term_of(name), e.get("form").unwrap_or("long"), many).unwrap_or("");
        let t = self.case(no_periods(Toks::text(word), e), e);
        (affix(dress(t, e), e), Seen::FOUND)
    }

    // --- Conditions ------------------------------------------------------------------------------------

    fn choose(&mut self, e: &'a El, out: &mut Vec<Toks>) -> Seen {
        for k in &e.kids {
            if k.name == "else" || self.holds(k) {
                return self.kids(k, out);
            }
        }
        Seen::default()
    }

    fn holds(&self, e: &El) -> bool {
        let j = &self.job;
        let mut tests: Vec<bool> = Vec::new();
        for (name, value) in &e.attrs {
            let words = value.split_whitespace();
            match name.as_str() {
                "disambiguate" => {
                    let before = self.choices.replace(self.choices.get() + 1);
                    tests.push((before < j.apart.choices) == (value == "true"));
                }
                "type" => tests.extend(words.map(|t| j.item.kind() == t)),
                "variable" => tests.extend(words.map(|v| self.has(v))),
                "is-numeric" => {
                    tests.extend(words.map(|v| self.field(v).is_some_and(|s| number::is_numeric(&s))));
                }
                "is-uncertain-date" => tests.extend(words.map(|v| j.item.date(v).is_some_and(|d| d.circa))),
                "locator" => tests.extend(words.map(|l| self.has("locator") && j.cite.label() == l.replace(' ', "-"))),
                "position" => tests.extend(words.map(|p| j.area == Area::Citation && self.stands(p))),
                _ => {}
            }
        }
        match e.get("match") {
            Some("any") => tests.contains(&true),
            Some("none") => !tests.contains(&true),
            _ => !tests.contains(&false),
        }
    }

    fn stands(&self, position: &str) -> bool {
        let place = self.job.place;
        match position {
            "first" => place == Place::First,
            "subsequent" => place != Place::First,
            "ibid" => matches!(place, Place::Ibid | Place::IbidWithLocator),
            "ibid-with-locator" => place == Place::IbidWithLocator,
            "near-note" => self.job.near,
            _ => false,
        }
    }

    // --- What stands in for names ----------------------------------------------------------------------

    /// Writes the first of these that has something, and keeps its fields from being written again.
    pub fn instead(&mut self, e: &'a El, names: &'a El) -> (Toks, Seen) {
        for k in &e.kids {
            let before = std::mem::take(&mut self.used);
            let standing = std::mem::replace(&mut self.standing, true);
            let like = self.like.replace(names);
            let mut out = Vec::new();
            let seen = self.el(k, &mut out);
            let t = Toks::join(out, "");
            self.like = like;
            let used = std::mem::replace(&mut self.used, before);
            self.standing = standing;
            // A word stands in even when the language has none for it.
            if !t.is_empty() || k.get("term").is_some() {
                self.done.extend(used);
                return (t, seen);
            }
        }
        (Toks::default(), Seen::NOTHING)
    }

    /// Whether these are the first names of the source, which it tells only once.
    pub fn takes_first(&mut self) -> bool {
        !std::mem::replace(&mut self.named, true)
    }
}

/// Keeps a sign that has a space before it on the line of its word.
fn narrow(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut all = s.chars().peekable();
    while let Some(c) = all.next() {
        let gap = matches!(c, ' ' | '\u{a0}');
        let near = gap && (all.peek().is_some_and(|n| ":;?!»".contains(*n)) || out.ends_with('«'));
        out.push(if near { '\u{202f}' } else { c });
    }
    out
}

/// `a` for 0, `z` for 25, `aa` for 26.
pub(crate) fn letters(n: usize) -> String {
    let mut out = Vec::new();
    let mut n = n + 1;
    while n > 0 {
        n -= 1;
        out.push(b'a' + (n % 26) as u8);
        n /= 26;
    }
    out.iter().rev().map(|b| *b as char).collect()
}
