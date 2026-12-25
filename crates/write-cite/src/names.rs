//! How names are written.
use crate::Place;
use crate::case;
use crate::item::{Name, OTHERS};
use crate::style::El;
use crate::tok::{Part, Toks, Wrap, rich};
use crate::writer::{Area, Listed, Seen, Writer, affix, dress};

/// How much of a name is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Told {
    Family,
    Initials,
    Whole,
}

/// What a style says about a list of names.
struct Options<'a> {
    name: Option<&'a El>,
    section: &'a El,
    root: &'a El,
}

impl<'a> Options<'a> {
    fn get(&self, name: &str) -> Option<&'a str> {
        let outer = match name {
            "form" => "name-form",
            "delimiter" => "name-delimiter",
            n => n,
        };
        let own = self.name.and_then(|n| n.get(name));
        own.or_else(|| self.section.get(outer)).or_else(|| self.root.get(outer))
    }

    fn number(&self, name: &str) -> Option<usize> {
        self.get(name)?.trim().parse().ok()
    }

    /// How much of a name is told when it has to be so much at least, as [`crate::writer::Apart::steps`] counts it.
    fn told(&self, least: u8) -> Told {
        let initials = self.get("initialize-with").is_some() && self.get("initialize") != Some("false");
        let usual = match self.get("form") {
            Some("short") => Told::Family,
            _ if initials => Told::Initials,
            _ => Told::Whole,
        };
        match least {
            0 => usual,
            1 if initials => usual.max(Told::Initials),
            1 => usual,
            _ => Told::Whole,
        }
    }
}

/// Whether a name is written in letters that have the family name in front.
fn eastern(n: &Name) -> bool {
    let mut letters = n.family.chars().chain(n.given.chars()).filter(|c| c.is_alphabetic()).peekable();
    letters.peek().is_some()
        && letters.all(|c| {
            matches!(c as u32, 0x1100..=0x11ff | 0x2e80..=0x9fff | 0xa960..=0xa97f | 0xac00..=0xd7ff | 0xf900..=0xfaff | 0x20000..=0x3ffff)
        })
}

/// Joins the parts of a name. After an apostrophe or a hyphen there is no space.
fn words(parts: Vec<Toks>) -> Toks {
    let mut out = Toks::default();
    for p in parts.into_iter().filter(|p| !p.is_empty()) {
        if !out.is_empty() && !out.last_char().is_some_and(|c| "'’-‐ ".contains(c)) {
            out.push(Toks::text(" "));
        }
        out.push(p);
    }
    out
}

/// A piece of the given names: a whole name, or an initial with what comes after it.
enum Bit {
    Word(String),
    Initial(String),
}

/// Makes initials of given names. Without `all`, only those that are initials already get what comes after one.
pub(crate) fn initials(given: &str, with: &str, all: bool, hyphen: bool) -> String {
    let mut bits: Vec<(Bit, bool)> = Vec::new();
    for word in given.replace(['\u{a0}', '\u{202f}'], " ").split_whitespace() {
        for (n, part) in word.split('-').enumerate() {
            let joined = n > 0;
            let (open, rest) = marks(part);
            let (core, close) = match rest.find("</") {
                Some(at) => rest.split_at(at),
                None => (rest, ""),
            };
            if core.is_empty() {
                continue;
            }
            let ends = core.ends_with('.');
            let pieces: Vec<&str> = core.split('.').filter(|p| !p.is_empty()).collect();
            let many = pieces.len();
            for (i, p) in pieces.into_iter().enumerate() {
                let first = p.chars().next().expect("it is not empty");
                let dotted = i + 1 < many || ends;
                let single = p.chars().count() == 1;
                let joined = joined && i == 0;
                let bit = if first.is_lowercase() && !single {
                    if joined && all {
                        continue;
                    }
                    Bit::Word(p.to_string() + if dotted { "." } else { "" })
                } else if (single && !first.is_lowercase()) || dotted {
                    Bit::Initial(initial(open, p, with, close))
                } else if all {
                    // Two capitals in front of small letters stand for one sound.
                    let second = p.chars().nth(1).filter(|c| c.is_uppercase());
                    let second = second.filter(|_| p.chars().nth(2).is_some_and(char::is_lowercase));
                    let second = second.map_or(String::new(), |c| c.to_lowercase().to_string());
                    Bit::Initial(initial(open, &format!("{first}{second}"), with, close))
                } else {
                    Bit::Word(format!("{open}{p}{close}"))
                };
                bits.push((bit, joined));
            }
        }
    }
    let mut out = String::new();
    let mut word_before = false;
    for (bit, joined) in bits {
        let (text, is_word) = match bit {
            Bit::Word(w) => (w, true),
            Bit::Initial(i) => (i, false),
        };
        if joined {
            out.truncate(out.trim_end().len());
            if hyphen {
                out.push('-');
            } else if with.ends_with(' ') || word_before {
                out.push(' ');
            }
        } else if (word_before || is_word) && !out.is_empty() && !out.ends_with([' ', '’', '\'']) {
            out.push(' ');
        }
        out += &text;
        word_before = is_word;
    }
    out.trim().to_string()
}

/// An initial with what comes after it, of which a space stands outside of the marks.
fn initial(open: &str, letter: &str, with: &str, close: &str) -> String {
    let sign = with.trim_end();
    format!("{open}{letter}{sign}{close}{}", &with[sign.len()..])
}

/// The marks in front of a word, and the word.
fn marks(s: &str) -> (&str, &str) {
    if s.starts_with('<')
        && !s.starts_with("</")
        && let Some(at) = s.find('>')
    {
        return s.split_at(at + 1);
    }
    ("", s)
}

impl<'a> Writer<'a> {
    fn options(&self, name: Option<&'a El>) -> Options<'a> {
        Options { name, section: self.section, root: &self.job.style.root }
    }

    /// Writes the names of a field or of more, or what stands in for them.
    pub fn names(&mut self, e: &'a El) -> (Toks, Seen) {
        let like = self.like;
        let first = like.is_none() && self.takes_first();
        let of = |name: &str| if e.kids.is_empty() { like.and_then(|l| l.kid(name)) } else { e.kid(name) };
        let (name, et_al, label) = (of("name").or(like.and_then(|l| l.kid("name"))), of("et-al"), of("label"));
        let holder = if e.kids.is_empty() { like.unwrap_or(e) } else { e };
        let at = |n: &str| holder.kids.iter().position(|k| k.name == n);
        let ahead = at("label").is_some_and(|l| at("name").is_some_and(|n| l < n));
        let options = self.options(name);

        let mut fields: Vec<(&str, Vec<Name>)> = Vec::new();
        for v in e.get("variable").unwrap_or("").split_whitespace() {
            let names = if self.is_done(v) { Vec::new() } else { self.job.item.names(v) };
            if !names.is_empty() {
                fields.push((v, names));
            }
        }
        let both = |n: &str| fields.iter().find(|f| f.0 == n).map(|f| &f.1);
        let same = both("editor").is_some() && both("editor") == both("translator");
        let joined = ["editortranslator", "editor-translator"];
        let word = |t: &str| self.job.locale.word(t, "long", false);
        let joined = joined.into_iter().find(|t| word(t).is_some()).filter(|t| word(t) != Some(""));
        if let Some(word) = joined.filter(|_| same) {
            fields.retain(|f| f.0 != "translator");
            fields.iter_mut().filter(|f| f.0 == "editor").for_each(|f| f.0 = word);
        }
        if options.get("form") == Some("count") && !fields.is_empty() {
            let n: usize = fields.iter().map(|f| self.shown(f.1.len(), &options).0).sum();
            return (Toks::text(if self.job.key.is_some() { format!("{n:0>6}") } else { n.to_string() }), Seen::FOUND);
        }

        let mut lists = Vec::new();
        let silent = first && self.job.nameless;
        for (field, names) in &fields {
            let list = self.list(names, name, et_al, &options);
            let sorted = self.job.key.is_some();
            let list = if first || self.leading { list.wrap(Wrap::Part(Part::People)) } else { list };
            let label = label.filter(|_| !sorted && !list.is_empty()).map(|l| {
                let many = match l.get("plural") {
                    Some("always") => true,
                    Some("never") => false,
                    _ => names.len() > 1,
                };
                let word = self.job.locale.word(field, l.get("form").unwrap_or("long"), many).unwrap_or("");
                let word = if l.is_on("strip-periods") { word.replace('.', "") } else { word.to_string() };
                let t = Toks::text(word);
                let t = match l.get("text-case") {
                    Some(c) => case::turn(t, c, &self.job.locale.language, true),
                    None => t,
                };
                affix(dress(t, l), l)
            });
            let mut out = Toks::default();
            let label = label.unwrap_or_default();
            let (before, after) = if ahead { (label, Toks::default()) } else { (Toks::default(), label) };
            out.push(before);
            out.push(list);
            out.push(after);
            lists.push(out);
            for v in e.get("variable").unwrap_or("").split_whitespace() {
                self.note_names(v);
            }
        }
        let by = holder
            .get("delimiter")
            .or_else(|| self.section.get("names-delimiter"))
            .or_else(|| self.job.style.root.get("names-delimiter"));
        let t = Toks::join(lists, by.unwrap_or(""));
        let (t, seen) = if t.is_empty() {
            match e.kid("substitute") {
                Some(s) => {
                    let leading = std::mem::replace(&mut self.leading, first);
                    let (t, seen) = self.instead(s, e);
                    self.leading = leading;
                    let t = if first && t.find(Part::People).is_none() { t.wrap(Wrap::Part(Part::People)) } else { t };
                    let t = if first { t.wrap(Wrap::Part(Part::Names)) } else { t };
                    (affix(dress(t, e), e), seen)
                }
                None => (t, Seen::NOTHING),
            }
        } else {
            let t = if first { t.wrap(Wrap::Part(Part::Names)) } else { t };
            (affix(dress(t, e), e), Seen::FOUND)
        };
        if silent && !t.is_empty() {
            return (Toks::default(), Seen::FOUND);
        }
        (t, seen)
    }

    /// How many of so many names are written, and whether the last of all comes after them.
    fn shown(&self, total: usize, o: &Options) -> (usize, bool) {
        let j = &self.job;
        let again = j.area == Area::Citation && j.place != Place::First;
        let pick = |usual: &str, later: &str, key: &str| {
            let key = j.key.and_then(|k| k.number(key));
            key.or_else(|| again.then(|| o.number(later)).flatten()).or_else(|| o.number(usual))
        };
        let least = pick("et-al-min", "et-al-subsequent-min", "names-min");
        let first = pick("et-al-use-first", "et-al-subsequent-use-first", "names-use-first");
        let (Some(least), Some(first)) = (least, first) else { return (total, false) };
        if total < least || first >= total {
            return (total, false);
        }
        let last = match j.key.and_then(|k| k.get("names-use-last")) {
            Some(v) => v == "true",
            None => o.get("et-al-use-last") == Some("true"),
        };
        let shown = if j.key.is_some() { first } else { first.max(j.apart.more) };
        if shown >= total { (total, false) } else { (shown, last && total >= shown + 2) }
    }

    fn list(&mut self, names: &[Name], name: Option<&'a El>, et_al: Option<&'a El>, o: &Options) -> Toks {
        // Some sources do not name all of them.
        let (names, more) = match names {
            [known @ .., last] if !known.is_empty() && last.whole == OTHERS => (known, true),
            _ => (names, false),
        };
        let total = names.len();
        let (shown, use_last) = self.shown(total, o);
        let at = self.lists.len();
        self.lists.push(Listed { names: names.to_vec(), shown });
        if shown == 0 {
            return Toks::default();
        }
        let l = self.job.locale;
        let order = o.get("name-as-sort-order");
        let turned = |n: usize| self.job.key.is_some() || order == Some("all") || order == Some("first") && n == 0;
        let one = |n: usize| {
            let told = self.job.apart.steps.get(at).and_then(|l| l.get(n)).copied().unwrap_or(0);
            let least = if self.job.key.is_none() { told } else { 0 };
            let t = self.person(&names[n], turned(n), o.told(least), name, o);
            name.map_or(t.clone(), |e| dress(t, e)).wrap(Wrap::Part(Part::Name))
        };
        let by = if self.job.key.is_some() { "\n" } else { o.get("delimiter").unwrap_or(", ") };
        let mut out = Toks::default();
        let and = match o.get("and") {
            _ if self.job.key.is_some() => None,
            Some("text") => Some(l.word("and", "long", false).unwrap_or("and").to_string()),
            Some("symbol") => Some(l.word("and", "symbol", false).filter(|w| w.len() == 1).unwrap_or("&").to_string()),
            _ => None,
        };
        // Whether the sign between names also stands before the last name, or before "et al.".
        let sign = |rule: Option<&str>, before: usize, least: usize| match rule {
            Some("always") => true,
            Some("never") => false,
            Some("after-inverted-name") => turned(before) && !eastern(&names[before]) && names[before].whole.is_empty(),
            _ => before + 1 >= least,
        };
        for n in 0..shown {
            if n > 0 {
                let last = n + 1 == total && !more;
                match and.as_ref().filter(|_| last) {
                    Some(and) => {
                        let comma = sign(o.get("delimiter-precedes-last"), n - 1, 2);
                        let gap = |t: &str| if t.ends_with([' ', '\u{a0}']) { "" } else { " " };
                        let lead = if comma { format!("{by}{}", gap(by)) } else { " ".into() };
                        out.push(Toks::text(format!("{lead}{and} ")));
                    }
                    None => out.push(Toks::text(by)),
                }
            }
            out.push(one(n));
        }
        if shown == total && !more {
            return self.whole_list(out, name);
        }
        if use_last && !more {
            out.push(Toks::text(format!("{by}… ")));
            out.push(one(total - 1));
            return self.whole_list(out, name);
        }
        if self.job.key.is_some() {
            return out;
        }
        let word = l.word(et_al.and_then(|e| e.get("term")).unwrap_or("et-al"), "long", false).unwrap_or("");
        let word = et_al.map_or_else(|| Toks::text(word), |e| dress(Toks::text(word), e));
        if !word.is_empty() {
            let comma = sign(o.get("delimiter-precedes-et-al"), shown - 1, 2);
            let close = word.first_char().is_some_and(|c| ('\u{2e80}'..='\u{9fff}').contains(&c));
            out.push(Toks::text(if comma {
                by
            } else if close {
                ""
            } else {
                " "
            }));
            out.push(word);
        }
        self.whole_list(out, name)
    }

    fn whole_list(&self, t: Toks, name: Option<&El>) -> Toks {
        name.map_or(t.clone(), |e| affix(t, e))
    }

    /// Writes a part of a name with what the style says about it.
    fn part(&self, t: Toks, name: Option<&El>, which: &str) -> Toks {
        let Some(e) = name.and_then(|n| n.all("name-part").find(|p| p.get("name") == Some(which))) else { return t };
        let t = match e.get("text-case") {
            Some(c) => case::turn(t, c, &self.job.locale.language, true),
            None => t,
        };
        dress(t, e)
    }

    fn around(&self, t: Toks, name: Option<&El>, which: &str) -> Toks {
        match name.and_then(|n| n.all("name-part").find(|p| p.get("name") == Some(which))) {
            Some(e) => affix(t, e),
            None => t,
        }
    }

    fn person(&self, n: &Name, turned: bool, told: Told, name: Option<&El>, o: &Options) -> Toks {
        let sorted = self.job.key.is_some();
        if !n.whole.is_empty() {
            let mut said = n.whole.as_str();
            if sorted && self.job.locale.is_english() {
                let low = said.to_lowercase();
                let lead = ["the ", "a ", "an "].iter().find(|a| low.starts_with(**a)).map_or(0, |a| a.len());
                said = &said[lead..];
            }
            return self.around(self.part(rich(said), name, "family"), name, "family");
        }
        let family = |s: &str| self.part(rich(s), name, "family");
        let given = |s: &str| self.part(rich(s), name, "given");
        let demote = self.job.style.root.get("demote-non-dropping-particle").unwrap_or("display-and-sort");
        let said = match (o.get("initialize-with"), told) {
            (_, Told::Family) => String::new(),
            (Some(with), Told::Initials) => {
                initials(&n.given, with, true, self.job.style.root.get("initialize-with-hyphen") != Some("false"))
            }
            (Some(with), Told::Whole) => initials(&n.given, with, false, true),
            (None, _) => n.given.clone(),
        };
        if eastern(n) || n.fixed {
            let gap = if eastern(n) { "" } else { " " };
            let mut out = self.around(family(&n.family), name, "family");
            if told != Told::Family && !n.given.is_empty() {
                out.push(Toks::text(gap));
                out.push(self.around(given(&n.given), name, "given"));
            }
            return out;
        }
        if told == Told::Family {
            if sorted && demote != "never" {
                return Toks::join([family(&n.family), family(&n.particle)], " ");
            }
            return self.around(words(vec![family(&n.particle), family(&n.family)]), name, "family");
        }
        if !turned {
            let mut last = words(vec![given(&n.dropping), family(&n.particle), family(&n.family)]);
            if !n.suffix.is_empty() {
                last.push(Toks::text(if n.comma_suffix { ", " } else { " " }));
                last.push(rich(&n.suffix));
            }
            return words(vec![self.around(given(&said), name, "given"), self.around(last, name, "family")]);
        }
        let by = if sorted { "\n" } else { o.get("sort-separator").unwrap_or(", ") };
        let front = demote == "never" || demote == "sort-only" && !sorted;
        let (lead, tail) = if front { (n.particle.as_str(), "") } else { ("", n.particle.as_str()) };
        let mut out = self.around(words(vec![family(lead), family(&n.family)]), name, "family");
        let rest = if sorted {
            // What is demoted comes before the given names when it is sorted.
            words(vec![Toks::text(n.dropping.as_str()), Toks::text(tail), Toks::text(said)])
        } else {
            words(vec![given(&said), given(&n.dropping), family(tail)])
        };
        let rest = self.around(rest, name, "given");
        if !rest.is_empty() {
            out.push(Toks::text(by));
            out.push(rest);
        }
        if !n.suffix.is_empty() {
            out.push(Toks::text(by));
            out.push(rich(&n.suffix));
        }
        out
    }
}

impl<'a> Writer<'a> {
    /// How a name looks in a cite when so much of it is told at least.
    pub fn name_at(&self, n: &Name, name: Option<&'a El>, least: u8) -> String {
        let o = self.options(name);
        self.person(n, false, o.told(least), name, &o).plain()
    }

    /// The names of a field as they are sorted.
    pub fn name_key(&mut self, field: &str) -> String {
        let names = self.job.item.names(field);
        let options = Options { name: None, section: self.section, root: &self.job.style.root };
        self.list(&names, None, None, &options).plain()
    }
}
