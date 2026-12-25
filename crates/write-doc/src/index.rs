//! Indexes: what the marks in the text say, and the lines that come of them.
use crate::{
    Pos,
    code::Code,
    field::{Field, Mark},
    format::Formats,
    model::{Para, Props},
    refs::Refs,
    rich::Rich,
    toc::apart,
};
use icu_collator::{
    Collator, CollatorBorrowed, CollatorPreferences,
    options::{CollatorOptions, Strength},
};
use icu_locale_core::Locale;
use std::{cmp::Ordering, collections::HashMap, ops::Range};

/// How many levels an entry can have.
const DEEPEST: usize = 9;

/// What an index is made of and how it looks, as its field says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexPlan {
    /// How many columns the lines stand in. `None` leaves that to the section.
    pub columns: Option<usize>,
    /// What stands above the entries of each letter, with that letter for the `A` in it.
    pub heading: Option<String>,
    /// What stands between an entry and its first page. `None` for a comma.
    pub before_page: Option<String>,
    /// What stands between pages, and in a range of them.
    pub between: String,
    pub through: String,
    /// What stands before a reference to another entry that has no page before it.
    pub before_see: Option<String>,
    /// Whether the entries below another one follow it on the same line.
    pub run_in: bool,
    /// The kind of marks that it is about, for a document with several indexes.
    pub kind: Option<String>,
    /// The first letters that it is about.
    pub letters: Option<String>,
    /// The part of the text that it is about.
    pub part: Option<String>,
    /// The kind of numbers, such as those of chapters, that pages begin with, and what follows these.
    pub parts: Option<(String, String)>,
    /// The language whose order it has, by its number.
    pub language: Option<u32>,
}

impl Default for IndexPlan {
    fn default() -> Self {
        IndexPlan {
            columns: None,
            heading: None,
            before_page: None,
            between: ", ".into(),
            through: "–".into(),
            before_see: None,
            run_in: false,
            kind: None,
            letters: None,
            part: None,
            parts: None,
            language: None,
        }
    }
}

impl IndexPlan {
    /// `None` for the code of another field.
    pub fn read(code: &Code) -> Option<IndexPlan> {
        if code.name != "INDEX" {
            return None;
        }
        let own = |s: char| code.own(s);
        let word = |s: char| own(s).filter(|w| !w.is_empty());
        let usual = IndexPlan::default();
        Some(IndexPlan {
            columns: word('c').and_then(|c| c.parse().ok()).filter(|c| (1..=4).contains(c)),
            heading: own('h'),
            before_page: own('e'),
            between: own('l').unwrap_or(usual.between),
            through: own('g').unwrap_or(usual.through),
            before_see: own('k'),
            run_in: code.has('r'),
            kind: word('f'),
            letters: word('p'),
            part: word('b'),
            parts: word('s').map(|kind| (kind, word('d').unwrap_or("-".into()))),
            language: word('z').and_then(|z| z.parse().ok()),
        })
    }

    /// The code of a field for it, with the switches in the order that Word writes them.
    pub fn code(&self) -> String {
        let usual = IndexPlan::default();
        let differs = |own: &String, usual: &String| Some(own.clone()).filter(|o| o != usual);
        let mut code = Code::read("INDEX");
        let mut put = |switch: char, word: Option<String>| code.set(switch, word.as_deref());
        put('b', self.part.clone());
        put('e', self.before_page.clone());
        put('f', self.kind.clone());
        put('g', differs(&self.through, &usual.through));
        put('h', self.heading.clone());
        put('k', self.before_see.clone());
        put('l', differs(&self.between, &usual.between));
        put('p', self.letters.clone());
        put('r', self.run_in.then(String::new));
        if let Some((kind, sign)) = &self.parts {
            put('s', Some(kind.clone()));
            put('d', Some(sign.clone()).filter(|s| s != "-"));
        }
        put('c', self.columns.map(|c| c.to_string()));
        put('z', self.language.map(|z| z.to_string()));
        code.to_string()
    }
}

/// What a mark in the text says for an index.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IndexMark {
    /// The entry, below those before it.
    pub path: Vec<Term>,
    /// What stands in place of the page, such as `See Cat`.
    pub see: Option<Rich>,
    pub paged: Paged,
    /// Whether its last level has no text. Word leaves the page out of the index then.
    pub open: bool,
    /// The kind of index that it is for.
    pub kind: Option<String>,
}

/// An entry of an index.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Term {
    pub text: Rich,
    /// What it is sorted by, if that is not its own text.
    pub key: Option<String>,
}

impl Term {
    pub fn plain(text: &str) -> Term {
        Term { text: Rich::plain(text), key: None }
    }
}

/// What a mark says about its pages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paged {
    /// The bookmark around the pages that it is about.
    pub around: Option<String>,
    pub bold: bool,
    pub italic: bool,
}

/// The pages that a mark is about.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    first: usize,
    text: String,
    bold: bool,
    italic: bool,
}

impl Paged {
    pub(crate) fn read(code: &Code<Rich>) -> Paged {
        let around = code.after('r').map(Rich::text).filter(|w| !w.trim().is_empty());
        Paged { around, bold: code.has('b'), italic: code.has('i') }
    }

    /// The pages of some marks in the order of the text, each once.
    pub(crate) fn in_order(mut pages: Vec<Found>) -> Vec<Found> {
        pages.sort_by_key(|p| p.first);
        let mut out: Vec<Found> = Vec::new();
        for p in pages {
            // A range can stand between two marks on the page that it begins on.
            let here = out.iter().rposition(|o| o.first == p.first && o.text == p.text);
            let last = out.len().checked_sub(1).filter(|n| out[*n].text == p.text);
            match here.or(last) {
                Some(n) => (out[n].bold, out[n].italic) = (out[n].bold || p.bold, out[n].italic || p.italic),
                None => out.push(p),
            }
        }
        out
    }

    pub(crate) fn write(pages: &[Found], between: &str, out: &mut Rich) {
        for (n, p) in pages.iter().enumerate() {
            if n > 0 {
                out.add(between, &Props::default());
            }
            let on = |k: &str| (k.to_string(), format!("<w:{k}/>"));
            let bold = ["b", "bCs"].into_iter().filter(|_| p.bold);
            out.add(&p.text, &bold.chain(["i", "iCs"].into_iter().filter(|_| p.italic)).map(on).collect());
        }
    }
}

/// Parts a text at a sign, but not where a backslash stands before that. Backslashes that did this go.
fn part(text: &Rich, sign: char) -> Vec<Rich> {
    let mut out = vec![Rich::default()];
    let mut letters = text.letters().peekable();
    while let Some((c, look)) = letters.next() {
        match c {
            '\\' if letters.peek().is_some_and(|n| matches!(n.0, ':' | ';')) => {
                let (next, look) = letters.next().expect("just looked at");
                // For the other sign it still has to say so.
                if next != sign {
                    out.last_mut().expect("never empty").push('\\', look);
                }
                out.last_mut().expect("never empty").push(next, look);
            }
            c if c == sign => out.push(Rich::default()),
            c => out.last_mut().expect("never empty").push(c, look),
        }
    }
    out
}

impl IndexMark {
    /// For an entry that is not below others.
    pub fn of(text: Rich) -> IndexMark {
        IndexMark { path: vec![Term { text, key: None }], ..IndexMark::default() }
    }

    /// For an entry as a writer puts it down: what follows a colon is a level lower, and what follows a semicolon is
    /// what it is sorted by. `None` when there is no word in it.
    pub fn parted(text: &Rich) -> Option<IndexMark> {
        let mut path = Vec::new();
        let levels = part(text, ':');
        let open = levels.last().is_some_and(|l| l.text().trim().is_empty());
        for level in levels {
            let mut said = part(&level, ';').into_iter().map(Rich::trimmed);
            let text = said.next().unwrap_or_default();
            if !text.is_empty() && path.len() < DEEPEST {
                path.push(Term { text, key: said.next().map(|k| k.text()).filter(|k| !k.is_empty()) });
            }
        }
        (!path.is_empty()).then(|| IndexMark { path, open, ..IndexMark::default() })
    }

    /// `None` for another field, and for one that names no entry.
    fn read(code: &Code<Rich>) -> Option<IndexMark> {
        if code.name != "XE" {
            return None;
        }
        let word = |s: char| code.after(s).map(Rich::text).filter(|w| !w.trim().is_empty());
        Some(IndexMark {
            see: code.after('t').filter(|t| !t.is_empty()).cloned(),
            paged: Paged::read(code),
            kind: word('f'),
            ..IndexMark::parted(code.args.first()?)?
        })
    }
}

/// The code of a field with the look that parts of it have by themselves.
fn rich_code(formats: &Formats, p: &Para, f: &Field<Pos>) -> Rich {
    let own = apart(formats, p);
    let mut out = Rich::default();
    for (at, r) in p.spans().filter(|(at, _)| (f.range.start.at..f.range.end.at).contains(at)) {
        match r.obj.as_ref().map(|o| o.mark()) {
            Some(Some(Mark::Result)) => break,
            Some(Some(Mark::Simple { code, .. })) => return Rich::plain(&code),
            Some(Some(Mark::Code(text))) => text.chars().for_each(|c| out.push(c, &own(&r.props))),
            Some(_) => {}
            None => p.text.chars().skip(at).take(r.len).for_each(|c| out.push(c, &own(&r.props))),
        }
    }
    out
}

/// A line of an index.
#[derive(Clone, Debug, PartialEq)]
pub struct IndexLine {
    /// From 1 on. The letter above the entries that begin with it has 0.
    pub level: usize,
    pub text: Rich,
    /// How many letters come before its pages.
    pub named: usize,
}

impl IndexLine {
    /// One without pages, or at least without any that are told apart from the rest.
    pub fn plain(level: usize, text: &str) -> IndexLine {
        IndexLine { level, text: Rich::plain(text), named: text.chars().count() }
    }
}

/// An entry with those below it.
#[derive(Default)]
struct Node {
    text: Rich,
    key: Option<String>,
    pages: Vec<Found>,
    sees: Vec<Rich>,
    below: Vec<Node>,
    /// Where each of these is, by its text.
    known: HashMap<String, usize>,
}

impl Node {
    fn below(&mut self, term: &Term) -> &mut Node {
        let next = self.below.len();
        let at = *self.known.entry(term.text.text()).or_insert(next);
        if at == next {
            self.below.push(Node { text: term.text.clone(), key: term.key.clone(), ..Node::default() });
        }
        &mut self.below[at]
    }

    fn key(&self) -> String {
        self.key.clone().unwrap_or_else(|| self.text.text())
    }
}

/// The order of words in a language.
pub(crate) struct Words {
    all: Option<CollatorBorrowed<'static>>,
    letters: Option<CollatorBorrowed<'static>>,
}

impl Words {
    pub fn of(language: &str) -> Words {
        let wish = Locale::try_from_str(language).map(CollatorPreferences::from).unwrap_or_default();
        let with = |strength| {
            let mut options = CollatorOptions::default();
            options.strength = Some(strength);
            Collator::try_new(wish, options).or_else(|_| Collator::try_new(Default::default(), options)).ok()
        };
        Words { all: with(Strength::Tertiary), letters: with(Strength::Primary) }
    }

    pub fn compare(&self, a: &str, b: &str) -> Ordering {
        let order = self.all.as_ref().map_or_else(|| a.to_lowercase().cmp(&b.to_lowercase()), |c| c.compare(a, b));
        order.then_with(|| a.cmp(b))
    }

    /// The letter that a word is found under. An accent only makes another one where the language has it so.
    fn letter(&self, word: &str) -> String {
        let Some(first) = word.chars().next() else { return String::new() };
        let own = first.to_uppercase().to_string();
        let Some(c) = self.letters.as_ref().filter(|_| !first.is_ascii() && first.is_alphabetic()) else { return own };
        let plain = ('A'..='Z').map(String::from).find(|l| c.compare(l, &own) == Ordering::Equal);
        plain.unwrap_or(own)
    }
}

/// The languages that indexes are most often in, by the numbers that Word has for them.
const LANGUAGES: [(u32, &str); 28] = [
    (1033, "en-US"),
    (2057, "en-GB"),
    (1057, "id-ID"),
    (1086, "ms-MY"),
    (1031, "de-DE"),
    (1036, "fr-FR"),
    (1034, "es-ES"),
    (3082, "es-ES"),
    (1040, "it-IT"),
    (1043, "nl-NL"),
    (1046, "pt-BR"),
    (2070, "pt-PT"),
    (1053, "sv-SE"),
    (1030, "da-DK"),
    (1044, "nb-NO"),
    (1035, "fi-FI"),
    (1045, "pl-PL"),
    (1029, "cs-CZ"),
    (1051, "sk-SK"),
    (1038, "hu-HU"),
    (1048, "ro-RO"),
    (1049, "ru-RU"),
    (1058, "uk-UA"),
    (1055, "tr-TR"),
    (1032, "el-GR"),
    (1041, "ja-JP"),
    (1042, "ko-KR"),
    (2052, "zh-CN"),
];

impl Refs<'_> {
    /// The codes of the marks of one kind, with the places of their fields among all of them. Those that a tracked
    /// change took out do not count.
    pub(crate) fn rich_codes(&self, name: &str) -> Vec<(usize, Code<Rich>)> {
        let read = |(n, f): (usize, &Field<Pos>)| {
            let p = self.para(f.range.start.para).filter(|_| self.codes[n].name == name)?;
            let whole = f.range.start.para == f.range.end.para && !p.struck(f.range.start.at);
            whole.then(|| (n, Code::read_rich(&rich_code(self.formats, p, f))))
        };
        self.fields().iter().enumerate().filter_map(read).collect()
    }

    /// The marks for indexes, with the places of their fields among all of them.
    pub fn index_marks(&self) -> Vec<(usize, IndexMark)> {
        self.rich_codes("XE").into_iter().filter_map(|(n, code)| Some((n, IndexMark::read(&code)?))).collect()
    }

    /// Where the part of the text is that has a name, or all of it. `None` when nothing has that name.
    pub(crate) fn part(&self, name: Option<&str>) -> Option<Range<(usize, usize)>> {
        match name {
            Some(name) => {
                let range = self.marked(name)?;
                Some(self.place(range.start)..self.place(range.end))
            }
            None => Some((0, 0)..(usize::MAX, 0)),
        }
    }

    /// The lines of an index. `None` when it is about a part that there is not.
    pub fn index(&self, plan: &IndexPlan) -> Option<Vec<IndexLine>> {
        let part = self.part(plan.part.as_deref())?;
        let mut top = Node::default();
        for (n, mark) in self.index_marks() {
            // One in a note is where the text refers to that. A header has no place in the text.
            let Some(place) = self.passed(n).filter(|p| part.contains(p)) else { continue };
            let same = |a: &Option<String>, b: &Option<String>| match (a, b) {
                (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                (a, b) => a.is_none() && b.is_none(),
            };
            if !same(&mark.kind, &plan.kind) {
                continue;
            }
            self.enter(&mark, self.fields()[n].range.start, place, plan, &mut top);
        }
        let own = LANGUAGES.iter().find(|l| Some(l.0) == plan.language).map(|l| l.1.to_string());
        let words = Words::of(&own.unwrap_or_else(|| self.formats.run("", None, &Props::default()).lang.to_string()));
        arrange(&mut top, &words);
        let mut out = Vec::new();
        let mut letter = None;
        for node in &top.below {
            let own = words.letter(&node.key());
            if !plan.takes(&own) {
                continue;
            }
            if let Some(heading) = plan.heading.as_ref().filter(|_| letter.as_ref() != Some(&own)) {
                out.push(IndexLine::plain(0, &titled(heading, &own)));
            }
            letter = Some(own);
            lines(node, 1, plan, &mut out);
        }
        Some(out)
    }

    /// Puts what a mark at a place says below the other entries.
    fn enter(&self, mark: &IndexMark, at: Pos, place: (usize, usize), plan: &IndexPlan, top: &mut Node) {
        let node = mark.path.iter().fold(top, |node, term| node.below(term));
        match &mark.see {
            _ if mark.open => {}
            Some(see) => node.sees.push(see.clone()),
            None => node.pages.push(self.pages_of(&mark.paged, at, place, &plan.through, plan.parts.as_ref())),
        }
    }

    /// The lines that would come of a mark at a place, if there was no other.
    pub fn entry(&self, mark: &IndexMark, at: Pos) -> Vec<IndexLine> {
        let (plan, mut top, mut out) = (IndexPlan::default(), Node::default(), Vec::new());
        self.enter(mark, at, (0, 0), &plan, &mut top);
        top.below.iter().for_each(|node| lines(node, 1, &plan, &mut out));
        out
    }

    /// The pages that a mark at a place is about. `through` stands in a range of them, and `parts` says what numbers
    /// they begin with.
    pub(crate) fn pages_of(
        &self,
        mark: &Paged,
        at: Pos,
        place: (usize, usize),
        through: &str,
        parts: Option<&(String, String)>,
    ) -> Found {
        let number = |pos: Pos| Some((self.page_at(pos)?.page, self.page_of(pos)?));
        let ahead = parts.map(|(kind, sign)| format!("{}{sign}", self.reached(kind, place)));
        let around = mark.around.as_ref().and_then(|name| self.marked(name));
        let Range { start, end } = around.unwrap_or(at..at);
        // Before all pages are known it says what the first one is.
        let number = |pos: Pos| number(pos).unwrap_or((0, "1".into()));
        let ((first, from), (last, to)) = (number(start), number(end));
        let ahead = ahead.unwrap_or_default();
        let text = if last > first { format!("{ahead}{from}{through}{ahead}{to}") } else { format!("{ahead}{from}") };
        Found { first, text, bold: mark.bold, italic: mark.italic }
    }
}

/// Puts entries in the order of a language and their pages in that of the text, each once.
fn arrange(node: &mut Node, words: &Words) {
    let mut keyed: Vec<(String, Node)> = node.below.drain(..).map(|n| (n.key(), n)).collect();
    keyed.sort_by(|a, b| words.compare(&a.0, &b.0));
    node.below = keyed.into_iter().map(|k| k.1).collect();
    node.pages = Paged::in_order(std::mem::take(&mut node.pages));
    node.below.iter_mut().for_each(|n| arrange(n, words));
}

/// What stands above the entries of a letter.
fn titled(heading: &str, letter: &str) -> String {
    let own = |c: char| match c {
        'A' => letter.to_string(),
        'a' => letter.to_lowercase(),
        c => c.to_string(),
    };
    heading.chars().map(own).collect()
}

impl IndexPlan {
    /// Whether it is about the entries under a letter.
    fn takes(&self, letter: &str) -> bool {
        let Some(wanted) = &self.letters else { return true };
        // A sign before the letters lets everything else in too.
        let (others, range) =
            wanted.strip_prefix('!').map_or((false, &**wanted), |r| (true, r.trim_start_matches('-')));
        let mut ends = range.split('-').filter_map(|e| e.trim().chars().next()).map(|c| c.to_ascii_uppercase());
        let Some(c) = letter.chars().next() else { return others };
        let (first, last) = (ends.next(), ends.next());
        match first {
            Some(a) if c.is_alphabetic() => (a..=last.unwrap_or(a)).contains(&c),
            _ => others,
        }
    }
}

/// What an entry says itself.
fn said(node: &Node, plan: &IndexPlan) -> Rich {
    let mut out = node.text.clone();
    let mut joined = !node.pages.is_empty();
    if joined {
        out.add(plan.before_page.as_deref().unwrap_or(", "), &Props::default());
        Paged::write(&node.pages, &plan.between, &mut out);
    }
    for see in &node.sees {
        let alone = || plan.before_see.as_deref().or(plan.before_page.as_deref()).unwrap_or(". ");
        out.add(if joined { &plan.between } else { alone() }, &Props::default());
        out.join(see);
        joined = true;
    }
    out
}

fn lines(node: &Node, level: usize, plan: &IndexPlan, out: &mut Vec<IndexLine>) {
    let (mut text, named) = (said(node, plan), node.text.letters().count());
    if plan.run_in {
        let paged = !node.pages.is_empty() || !node.sees.is_empty();
        follow(node, if paged { "; " } else { ": " }, plan, &mut text);
        out.push(IndexLine { level, text, named });
        return;
    }
    out.push(IndexLine { level, text, named });
    node.below.iter().for_each(|n| lines(n, level + 1, plan, out));
}

/// Adds all entries below another one to the same line.
fn follow(node: &Node, first: &str, plan: &IndexPlan, out: &mut Rich) {
    for (n, below) in node.below.iter().enumerate() {
        out.add(if n == 0 { first } else { "; " }, &Props::default());
        out.join(&said(below, plan));
        follow(below, "; ", plan, out);
    }
}
