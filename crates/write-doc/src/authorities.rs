//! Tables of authorities: what the marks beside references to courts, laws and books say, and the lines of a table.
use crate::{
    code::Code,
    index::{IndexLine, Paged, Words},
    model::Props,
    refs::Refs,
    rich::Rich,
};
use std::collections::HashMap;

/// The categories that have a name, in the words of Word. Those after them go by their numbers.
const CATEGORIES: [&str; 7] =
    ["Cases", "Statutes", "Other Authorities", "Rules", "Treatises", "Regulations", "Constitutional Provisions"];

/// How many categories there are.
pub const LAST_CATEGORY: usize = 16;

/// What a category is called.
pub fn category(n: usize) -> String {
    CATEGORIES.get(n.wrapping_sub(1)).map_or_else(|| n.to_string(), |name| name.to_string())
}

/// From so many pages on, a table can say that something is all over the text.
const PASSIM: usize = 5;

/// What a table of authorities is made of, as its field says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorityPlan {
    /// The category that it is about, from 1 on.
    pub category: usize,
    /// Whether the name of the category stands above it.
    pub heading: bool,
    /// Whether what is on many pages gets no numbers.
    pub passim: bool,
    /// Whether the text is all plain, whatever it looks like in the marks.
    pub plain: bool,
    /// What stands between an authority and its first page. `None` for a tab.
    pub before_page: Option<String>,
    /// What stands between pages, and in a range of them.
    pub between: String,
    pub through: String,
    /// The part of the text that it is about.
    pub part: Option<String>,
    /// The kind of numbers, such as those of chapters, that pages begin with, and what follows these.
    pub parts: Option<(String, String)>,
}

impl Default for AuthorityPlan {
    fn default() -> Self {
        AuthorityPlan {
            category: 1,
            heading: false,
            passim: false,
            plain: false,
            before_page: None,
            between: ", ".into(),
            through: "–".into(),
            part: None,
            parts: None,
        }
    }
}

impl AuthorityPlan {
    /// `None` for the code of another field.
    pub fn read(code: &Code) -> Option<AuthorityPlan> {
        if code.name != "TOA" {
            return None;
        }
        let word = |s: char| code.own(s).filter(|w| !w.is_empty());
        let usual = AuthorityPlan::default();
        Some(AuthorityPlan {
            category: word('c').and_then(|c| c.parse().ok()).unwrap_or(usual.category),
            heading: code.has('h'),
            passim: code.has('p'),
            plain: code.has('f'),
            before_page: code.own('e'),
            between: code.own('l').unwrap_or(usual.between),
            through: code.own('g').unwrap_or(usual.through),
            part: word('b'),
            parts: word('s').map(|kind| (kind, word('d').unwrap_or("-".into()))),
        })
    }

    /// The code of a field for it, with the switches in the order that Word writes them.
    pub fn code(&self) -> String {
        let usual = AuthorityPlan::default();
        let differs = |own: &String, usual: &String| Some(own.clone()).filter(|o| o != usual);
        let mut code = Code::read("TOA");
        let mut put = |switch: char, word: Option<String>| code.set(switch, word.as_deref());
        put('h', self.heading.then(String::new));
        put('b', self.part.clone());
        put('c', Some(self.category.to_string()));
        put('e', self.before_page.clone());
        put('g', differs(&self.through, &usual.through));
        put('l', differs(&self.between, &usual.between));
        if let Some((kind, sign)) = &self.parts {
            put('s', Some(kind.clone()));
            put('d', Some(sign.clone()).filter(|s| s != "-"));
        }
        put('f', self.plain.then(String::new));
        put('p', self.passim.then(String::new));
        code.to_string()
    }
}

/// What a mark in the text says about an authority.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuthorityMark {
    /// How it stands in the table. Only the first mark for an authority has to say that.
    pub long: Option<Rich>,
    /// What all marks for the same authority have in common.
    pub short: String,
    pub category: Option<usize>,
    pub paged: Paged,
}

impl AuthorityMark {
    /// What the marks for the same authority have in common, whatever the case of their letters.
    pub fn key(&self) -> String {
        self.short.to_lowercase()
    }

    /// `None` for another field, and for one that says nothing.
    fn read(code: &Code<Rich>) -> Option<AuthorityMark> {
        let long = code.after('l').cloned().map(Rich::trimmed).filter(|l| !l.is_empty());
        let word = |s: char| code.after(s).map(|w| w.text().trim().to_string()).filter(|w| !w.is_empty());
        let short = word('s').or_else(|| long.as_ref().map(Rich::text))?;
        let category = word('c').and_then(|c| c.parse().ok());
        (code.name == "TA").then(|| AuthorityMark { long, short, category, paged: Paged::read(code) })
    }
}

/// An authority with the marks for it.
struct Authority {
    long: Rich,
    category: usize,
    marks: Vec<(usize, Paged)>,
}

impl Refs<'_> {
    /// The marks for tables of authorities, with the places of their fields among all of them.
    pub fn authority_marks(&self) -> Vec<(usize, AuthorityMark)> {
        self.rich_codes("TA").into_iter().filter_map(|(n, code)| Some((n, AuthorityMark::read(&code)?))).collect()
    }

    /// The lines of a table. `None` when it is about a part that there is not.
    pub fn authorities(&self, plan: &AuthorityPlan) -> Option<Vec<IndexLine>> {
        let part = self.part(plan.part.as_deref())?;
        let mut known: HashMap<String, Authority> = HashMap::new();
        // One can be named on a page before the mark that says what it is.
        let marks = self.authority_marks();
        for (_, m) in &marks {
            if let Some(long) = &m.long {
                let new = || Authority { long: long.clone(), category: m.category.unwrap_or(1), marks: Vec::new() };
                known.entry(m.key()).or_insert_with(new);
            }
        }
        for (n, m) in marks {
            if let Some(a) = known.get_mut(&m.key()) {
                a.marks.push((n, m.paged));
            }
        }
        let words = Words::of(&self.formats.run("", None, &Props::default()).lang);
        let mut rows: Vec<(String, IndexLine)> = Vec::new();
        for a in known.into_values().filter(|a| a.category == plan.category) {
            let mut pages = Vec::new();
            for (n, paged) in &a.marks {
                if let Some(place) = self.passed(*n).filter(|p| part.contains(p)) {
                    let at = self.fields()[*n].range.start;
                    pages.push(self.pages_of(paged, at, place, &plan.through, plan.parts.as_ref()));
                }
            }
            if pages.is_empty() {
                continue;
            }
            let key = a.long.text();
            let mut text = if plan.plain { Rich::plain(&key) } else { a.long };
            let named = text.letters().count();
            let plain = Props::default();
            text.add(plan.before_page.as_deref().unwrap_or("\t"), &plain);
            let pages = Paged::in_order(pages);
            match plan.passim && pages.len() >= PASSIM {
                true => text.add("passim", &plain),
                false => Paged::write(&pages, &plan.between, &mut text),
            }
            rows.push((key, IndexLine { level: 1, text, named }));
        }
        rows.sort_by(|a, b| words.compare(&a.0, &b.0));
        let title = (plan.heading && !rows.is_empty()).then(|| IndexLine::plain(0, &category(plan.category)));
        Some(title.into_iter().chain(rows.into_iter().map(|r| r.1)).collect())
    }
}
