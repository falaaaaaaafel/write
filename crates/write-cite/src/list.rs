//! All citations of a document and its list of sources.
use crate::apart::{Rules, apart};
use crate::item::Item;
use crate::run::{Run, runs};
use crate::sort::{Order, keys};
use crate::style::El;
use crate::tok::{Display, Part, Tok, Toks, Wrap, meet_all, rich};
use crate::writer::{Apart, Area, Job, Listed, Writer, dress};
use crate::{Citation, Cite, Place, Works};
use std::collections::HashMap;

/// An entry of the list of sources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub runs: Vec<Run>,
}

/// How the list of sources is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    /// All lines but the first are further in.
    pub hanging: bool,
    /// The first field of each entry stands in the margin of the others.
    pub aligned: bool,
    /// How many lines high a line is.
    pub line: u32,
    /// How many lines are left free between entries.
    pub gap: u32,
}

/// A cite with where it stands.
#[derive(Clone, Debug)]
struct Placed {
    cite: Cite,
    source: usize,
    place: Place,
    near: bool,
}

struct Group {
    all: Vec<Placed>,
}

/// Everything about the citations of a document that depends on the others.
pub struct List<'w, 'a> {
    works: &'w Works<'a>,
    order: Order,
    ids: Vec<String>,
    at: HashMap<String, usize>,
    /// The sources in the order of the list.
    sorted: Vec<usize>,
    /// The number of each source.
    numbers: Vec<usize>,
    first_notes: Vec<Option<u32>>,
    apart: Vec<Apart>,
    groups: Vec<Group>,
    /// Whether the style has a place of its own for the letter after the year.
    letters: bool,
}

static NOWHERE: Cite = Cite {
    id: String::new(),
    locator: None,
    label: None,
    prefix: String::new(),
    suffix: String::new(),
    suppress_author: false,
    author_only: false,
    place: None,
    near: false,
};

/// Whether a part of a style has a condition of this kind.
fn asks(style: &crate::Style, e: &El, what: &str) -> bool {
    let used = e.get("macro").filter(|_| e.name == "text").and_then(|m| style.macros.get(m));
    e.get(what).is_some() || used.is_some_and(|m| asks(style, m, what)) || e.kids.iter().any(|k| asks(style, k, what))
}

/// The first element for names that a part of a style writes.
fn first_names<'a>(style: &'a crate::Style, e: &'a El) -> Option<&'a El> {
    if e.name == "names" {
        return Some(e);
    }
    let used = e.get("macro").filter(|_| e.name == "text").and_then(|m| style.macros.get(m));
    used.and_then(|m| first_names(style, m)).or_else(|| e.kids.iter().find_map(|k| first_names(style, k)))
}

impl<'w, 'a> List<'w, 'a> {
    pub(crate) fn new(works: &'w Works<'a>, citations: &[Citation], others: &[String]) -> List<'w, 'a> {
        let mut ids: Vec<String> = Vec::new();
        let mut at = HashMap::new();
        let cited = citations.iter().flat_map(|c| &c.cites).map(|c| &c.id);
        for id in cited.chain(others) {
            if works.item(id).is_some() && !at.contains_key(id) {
                at.insert(id.clone(), ids.len());
                ids.push(id.clone());
            }
        }
        let n = ids.len();
        let style = works.style;
        let layout = |e: Option<&El>| {
            e.and_then(|e| e.kid("layout"))
                .is_some_and(|l| style.writes(l, "year-suffix") || style.writes(l, "citation-label"))
        };
        let mut out = List {
            order: Order::new(works.locale),
            at,
            sorted: (0..n).collect(),
            numbers: (1..=n).collect(),
            first_notes: vec![None; n],
            apart: vec![Apart::default(); n],
            groups: Vec::new(),
            letters: layout(Some(&style.citation)) || layout(style.bibliography.as_ref()),
            ids,
            works,
        };
        for c in citations.iter().filter(|c| c.note > 0) {
            for s in c.cites.iter().filter_map(|c| out.at.get(&c.id)) {
                out.first_notes[*s].get_or_insert(c.note);
            }
        }
        out.sort_all();
        out.tell_apart();
        out.sort_all();
        out.groups = citations.iter().map(|c| Group { all: out.arranged(c) }).collect();
        out.stand(citations);
        out
    }

    fn item(&self, n: usize) -> &'a Item {
        self.works.item(&self.ids[n]).expect("only those that there are were taken")
    }

    fn job<'j>(&'j self, n: usize, area: Area, cite: &'j Cite) -> Job<'j> {
        Job {
            style: self.works.style,
            locale: self.works.locale,
            item: self.item(n),
            cite,
            area,
            place: Place::First,
            near: false,
            number: self.numbers[n],
            first_note: self.first_notes[n],
            apart: &self.apart[n],
            key: None,
            nameless: false,
            letter_placed: self.letters,
        }
    }

    // --- Order and numbers -----------------------------------------------------------------------------

    fn sort_all(&mut self) {
        let Some(section) = &self.works.style.bibliography else { return };
        let Some(sort) = section.kid("sort") else { return };
        let all: Vec<&El> = sort.all("key").collect();
        self.numbers = (1..=self.ids.len()).collect();
        let said: Vec<Vec<String>> =
            (0..self.ids.len()).map(|n| keys(self.job(n, Area::List, &NOWHERE), section)).collect();
        let mut sorted: Vec<usize> = (0..self.ids.len()).collect();
        sorted.sort_by(|a, b| self.order.compare(&said[*a], &said[*b], &all));
        for (place, n) in sorted.iter().enumerate() {
            self.numbers[*n] = place + 1;
        }
        self.sorted = sorted;
    }

    fn tell_apart(&mut self) {
        let style = self.works.style;
        let citation = &style.citation;
        let Some(layout) = citation.kid("layout") else { return };
        let rules = Rules::of(citation, asks(style, layout, "disambiguate"));
        // What is written the second time says least.
        let again = ["et-al-subsequent-min", "et-al-subsequent-use-first"].iter().any(|n| citation.get(n).is_some());
        let place = if again || asks(style, layout, "position") { Place::Subsequent } else { Place::First };
        let look = |n: usize, a: &Apart| -> (String, Vec<Listed>) {
            let job = Job { apart: a, place, ..self.job(n, Area::Citation, &NOWHERE) };
            let mut w = Writer::new(Job { number: 0, ..job }, citation);
            let t = w.layout(layout);
            (t.plain(), w.lists)
        };
        let names = first_names(style, layout).and_then(|n| n.kid("name"));
        let none = Apart::default();
        let name = |n: &crate::Name, step: u8| {
            let job = Job { apart: &none, ..self.job(0, Area::Citation, &NOWHERE) };
            Writer::new(job, citation).name_at(n, names, step)
        };
        let mut place = vec![0; self.ids.len()];
        for (p, n) in self.sorted.iter().enumerate() {
            place[*n] = p;
        }
        self.apart = apart(self.ids.len(), rules, &look, &name, &place);
    }

    /// The cites of a citation in the order that the style wants.
    fn arranged(&self, c: &Citation) -> Vec<Placed> {
        let mut all: Vec<Placed> = Vec::new();
        for cite in &c.cites {
            if let Some(n) = self.at.get(&cite.id) {
                all.push(Placed {
                    cite: cite.clone(),
                    source: *n,
                    place: cite.place.unwrap_or_default(),
                    near: cite.near,
                });
            }
        }
        let section = &self.works.style.citation;
        let Some(sort) = section.kid("sort").filter(|_| !c.unsorted) else { return all };
        let by: Vec<&El> = sort.all("key").collect();
        let said: Vec<Vec<String>> =
            all.iter().map(|p| keys(self.job(p.source, Area::Citation, &p.cite), section)).collect();
        let mut order: Vec<usize> = (0..all.len()).collect();
        order.sort_by(|a, b| self.order.compare(&said[*a], &said[*b], &by));
        order.into_iter().map(|n| all[n].clone()).collect()
    }

    /// Finds out which cites are the first of their source, and which come right after another one of it.
    fn stand(&mut self, citations: &[Citation]) {
        let distance = self.works.style.citation.number("near-note-distance").unwrap_or(5) as u32;
        let mut seen: HashMap<usize, u32> = HashMap::new();
        for c in 0..citations.len() {
            let note = citations[c].note;
            for n in 0..self.groups[c].all.len() {
                let one = &self.groups[c].all[n];
                let last = seen.get(&one.source).copied();
                let before = if n > 0 {
                    Some(&self.groups[c].all[n - 1])
                } else {
                    // The text and the notes are read by themselves. A note that names more than one source leaves it
                    // open which of them is meant.
                    let alike = |p: &usize| (citations[*p].note == 0) == (note == 0);
                    let last = (0..c).rev().find(alike).filter(|p| note.abs_diff(citations[*p].note) <= 1);
                    let single = |p: &usize| {
                        let same = (0..c).rev().filter(alike).take_while(|o| citations[*o].note == citations[*p].note);
                        let own = note == 0 || note == citations[*p].note;
                        own && self.groups[*p].all.len() == 1
                            || same.map(|o| self.groups[o].all.len()).sum::<usize>() == 1
                    };
                    last.filter(single).and_then(|p| self.groups[p].all.last())
                };
                let place = match (last, before.filter(|b| b.source == one.source)) {
                    (None, _) => Place::First,
                    (_, None) => Place::Subsequent,
                    (_, Some(b)) => {
                        let said = |p: &Placed| {
                            p.cite
                                .locator
                                .clone()
                                .filter(|l| !l.trim().is_empty())
                                .map(|l| (p.cite.label().to_string(), l))
                        };
                        match (said(b), said(one)) {
                            (None, None) => Place::Ibid,
                            (None, Some(_)) => Place::IbidWithLocator,
                            (Some(_), None) => Place::Subsequent,
                            (Some(a), Some(b)) if a == b => Place::Ibid,
                            _ => Place::IbidWithLocator,
                        }
                    }
                };
                let near = last.is_some_and(|l| l > 0 && note > 0 && note.abs_diff(l) <= distance);
                let source = one.source;
                let one = &mut self.groups[c].all[n];
                (one.place, one.near) = (one.cite.place.unwrap_or(place), one.cite.near || near);
                seen.insert(source, note);
            }
        }
    }

    /// The sources in the order of the list.
    pub fn sources(&self) -> impl Iterator<Item = &str> {
        self.sorted.iter().map(|n| self.ids[*n].as_str())
    }

    // --- Citations -------------------------------------------------------------------------------------

    /// How the citation with this number looks.
    pub fn citation(&self, n: usize) -> Vec<Run> {
        self.groups.get(n).map_or(Vec::new(), |g| self.write(&g.all))
    }

    /// How a citation would look that is not in the document, when its sources are.
    pub fn preview(&self, c: &Citation) -> Vec<Run> {
        self.write(&self.arranged(c))
    }

    fn one(&self, p: &Placed, nameless: bool) -> Toks {
        let section = &self.works.style.citation;
        let Some(layout) = section.kid("layout") else { return Toks::default() };
        let job = self.job(p.source, Area::Citation, &p.cite);
        let nameless = nameless || p.cite.suppress_author;
        Writer::new(Job { place: p.place, near: p.near, nameless, ..job }, section).layout(layout)
    }

    /// Puts what the writer said before and after a cite around it.
    fn dressed(&self, p: &Placed, t: Toks) -> Toks {
        // What the writer said keeps its signs where they are.
        let own = |s: &str| rich(s).wrap(Wrap::AsIs);
        let mut out = own(&p.cite.prefix);
        let gap = |c: char| c.is_alphanumeric() || ".,;:)]”’»".contains(c);
        if out.last_char().is_some_and(gap) {
            out.push(Toks::text(" "));
        }
        let said = p.cite.prefix.trim().trim_end_matches(['”', '"', '’', '»']);
        let mut t = t;
        if said.contains(' ') && said.ends_with(['.', '!', '?']) {
            capital(&mut t);
        }
        out.push(t);
        let after = own(&p.cite.suffix);
        if after.first_char().is_some_and(|c| c.is_alphanumeric() || "([“‘".contains(c)) {
            out.push(Toks::text(" "));
        }
        out.push(after);
        out
    }

    fn write(&self, all: &[Placed]) -> Vec<Run> {
        let section = &self.works.style.citation;
        let Some(layout) = section.kid("layout") else { return Vec::new() };
        let mut t = self.joined(all, section, layout);
        if t.is_empty() {
            return Vec::new();
        }
        if self.works.style.is_note() && all.first().is_some_and(|p| p.cite.prefix.trim().is_empty()) {
            capital(&mut t);
        }
        let mut out = Toks::text(layout.get("prefix").unwrap_or(""));
        out.push(t);
        out.push(Toks::text(layout.get("suffix").unwrap_or("")));
        runs(&meet_all(dress(out, layout), self.works.locale.inside), self.works.locale)
    }

    fn joined(&self, all: &[Placed], section: &El, layout: &El) -> Toks {
        let by = layout.get("delimiter").unwrap_or("");
        let collapse = section.get("collapse").unwrap_or("");
        let grouped = section.get("cite-group-delimiter").is_some() || collapse.starts_with("year");
        let mut parts: Vec<(Placed, Toks)> = all.iter().map(|p| (p.clone(), self.one(p, false))).collect();
        for (p, t) in &mut parts {
            if p.cite.author_only {
                *t = t.find(Part::Names).map_or(Toks::default(), |r| t.part(r));
            }
        }
        parts.retain(|(p, t)| !t.is_empty() || !p.cite.prefix.is_empty() || !p.cite.suffix.is_empty());
        if collapse == "citation-number" {
            return self.numbered(&parts, by);
        }
        if !grouped {
            return row(parts.into_iter().map(|(p, t)| self.dressed(&p, t)), by);
        }
        // The cites with the same names stand together.
        let mut groups: Vec<(String, Vec<(Placed, Toks)>)> = Vec::new();
        for (p, t) in parts {
            let names = t.find(Part::Names).map(|r| t.part(r).plain()).unwrap_or_default();
            match groups.iter_mut().find(|(n, _)| *n == names) {
                Some((_, g)) => g.push((p, t)),
                None => groups.push((names, vec![(p, t)])),
            }
        }
        let within = section.get("cite-group-delimiter").unwrap_or(", ");
        let after = section.get("after-collapse-delimiter").unwrap_or(by);
        let mut out = Toks::default();
        let mut next = "";
        for (_, g) in groups {
            let many = g.len() > 1;
            let t = if collapse.starts_with("year") {
                self.years(g, within, collapse)
            } else {
                row(g.into_iter().map(|(p, t)| self.dressed(&p, t)), within)
            };
            add(&mut out, t, next);
            next = if many && !collapse.is_empty() { after } else { by };
        }
        out
    }

    /// Joins cites with the same names, which are told only once.
    fn years(&self, all: Vec<(Placed, Toks)>, by: &str, collapse: &str) -> Toks {
        let citation = &self.works.style.citation;
        let letters = collapse.starts_with("year-suffix") && citation.is_on("disambiguate-add-year-suffix");
        let own = citation.kid("layout").and_then(|l| l.get("delimiter")).unwrap_or("");
        let given = citation.get("cite-group-delimiter");
        let small = citation.get("year-suffix-delimiter").or(given).unwrap_or(own);
        let after = citation.get("after-collapse-delimiter");
        let mut parts: Vec<(Placed, Toks)> = Vec::new();
        for (n, (p, t)) in all.into_iter().enumerate() {
            let t = if n > 0 { self.one(&p, true) } else { t };
            if !t.is_empty() {
                parts.push((p, t));
            }
        }
        let letter = |(p, t): &(Placed, Toks)| {
            let r = t.find(Part::Letter).filter(|_| letters && p.cite.locator.is_none() && p.cite.suffix.is_empty())?;
            let mut rest = t.clone();
            let said = t.part(r.clone());
            rest.0.drain(r);
            Some((said, t.find(Part::Year).map_or_else(|| rest.plain(), |y| t.part(y).plain())))
        };
        let year = |s: &str| s.trim_end_matches(|c: char| c.is_ascii_lowercase()).to_string();
        let mut out = Toks::default();
        let mut n = 0;
        let mut next = by;
        while n < parts.len() {
            let (p, t) = &parts[n];
            add(&mut out, self.dressed(p, t.clone()), next);
            let mut run = vec![n];
            if let Some((_, first)) = letter(&parts[n]) {
                while let Some((_, next)) =
                    parts.get(n + 1).and_then(&letter).filter(|_| parts[n + 1].0.cite.prefix.is_empty())
                    && year(&next) == year(&first)
                {
                    n += 1;
                    run.push(n);
                }
            }
            next = if run.len() > 1 {
                after.or(given).unwrap_or(own)
            } else {
                after.filter(|_| parts[n].0.cite.locator.is_some()).unwrap_or(by)
            };
            let at = |n: usize| self.apart[parts[n].0.source].letter.unwrap_or(0);
            let ranged = collapse == "year-suffix-ranged";
            let mut i = 1;
            while i < run.len() {
                // From three letters in a row on, only the first and the last are told.
                let mut j = i - 1;
                while ranged && j + 1 < run.len() && at(run[j + 1]) == at(run[j]) + 1 {
                    j += 1;
                }
                let (to, sign) = if j > i { (j, "–") } else { (i, small) };
                out.push(Toks::text(sign));
                out.push(letter(&parts[run[to]]).map_or(Toks::default(), |l| l.0));
                i = to + 1;
            }
            n += 1;
        }
        out
    }

    /// Joins cites of which three or more follow each other in the list.
    fn numbered(&self, parts: &[(Placed, Toks)], by: &str) -> Toks {
        let plain = |p: &Placed| p.cite.locator.is_none() && p.cite.prefix.is_empty() && p.cite.suffix.is_empty();
        let mut out = Toks::default();
        let mut n = 0;
        let mut before = false;
        let after = self.works.style.citation.get("after-collapse-delimiter").unwrap_or(by);
        while n < parts.len() {
            let mut z = n;
            while z + 1 < parts.len()
                && plain(&parts[z].0)
                && plain(&parts[z + 1].0)
                && self.numbers[parts[z + 1].0.source] == self.numbers[parts[z].0.source] + 1
            {
                z += 1;
            }
            add(&mut out, self.dressed(&parts[n].0, parts[n].1.clone()), if before { after } else { by });
            before = z >= n + 2;
            if before {
                out.push(Toks::text("–"));
                out.push(parts[z].1.clone());
                n = z;
            }
            n += 1;
        }
        out
    }

    // --- The list --------------------------------------------------------------------------------------

    pub fn shape(&self) -> Shape {
        let e = self.works.style.bibliography.as_ref();
        let number = |n: &str, least: usize| e.and_then(|e| e.number(n)).unwrap_or(1).clamp(least, 10) as u32;
        Shape {
            hanging: e.is_some_and(|e| e.is_on("hanging-indent")),
            aligned: e.is_some_and(|e| e.get("second-field-align").is_some()),
            line: number("line-spacing", 1),
            gap: number("entry-spacing", 0),
        }
    }

    /// The entries of the list, in their order. Those in `without` are left out.
    pub fn entries(&self, without: &[String]) -> Vec<Entry> {
        let Some(section) = &self.works.style.bibliography else { return Vec::new() };
        let Some(layout) = section.kid("layout") else { return Vec::new() };
        let aligned = section.get("second-field-align").is_some();
        let same = section.get("subsequent-author-substitute");
        let rule = section.get("subsequent-author-substitute-rule").unwrap_or("complete-all");
        let mut out = Vec::new();
        let mut before: Option<Vec<String>> = None;
        for n in self.sorted.iter().filter(|n| !without.contains(&self.ids[**n])) {
            let mut w = Writer::new(self.job(*n, Area::List, &NOWHERE), section);
            let mut t = if aligned { w.aligned(layout) } else { w.layout(layout) };
            if let Some(same) = same {
                let names = names_in(&t);
                if let Some(b) = &before {
                    replace_names(&mut t, b, &names, same, rule);
                }
                before = Some(names);
            }
            if t.is_empty() {
                continue;
            }
            let mut all = Toks::text(layout.get("prefix").unwrap_or(""));
            all.push(t);
            let mut end = Toks::text(layout.get("suffix").unwrap_or(""));
            if all.0.last() == Some(&Tok::Close) && all.0.iter().any(|t| matches!(t, Tok::Open(Wrap::Display(_)))) {
                // What ends the entry belongs to its last block.
                let at = last_block(&all);
                for t in end.0.drain(..) {
                    all.0.insert(at, t);
                }
            }
            all.push(end);
            let all = meet_all(dress(all, layout), self.works.locale.inside);
            out.push(Entry { id: self.ids[*n].clone(), runs: runs(&all, self.works.locale) });
        }
        out
    }
}

/// The place where the last block of an entry ends.
fn last_block(t: &Toks) -> usize {
    let at = t.0.iter().rposition(|t| matches!(t, Tok::Open(Wrap::Display(_)))).expect("there is one");
    let end = t.close_of(at);
    if t.0[end..].iter().any(|t| matches!(t, Tok::Text(s) if !s.is_empty())) { t.0.len() } else { end }
}

impl<'a> Writer<'a> {
    /// Writes a layout whose first field stands in the margin.
    fn aligned(&mut self, layout: &'a El) -> Toks {
        let mut first = Toks::default();
        let mut rest = Vec::new();
        for k in &layout.kids {
            let mut parts = Vec::new();
            self.el(k, &mut parts);
            let t = Toks::join(parts, "");
            if first.is_empty() { first = t } else { rest.push(t) }
        }
        let mut out = first.wrap(Wrap::Display(Display::LeftMargin));
        out.push(Toks::join(rest, "").wrap(Wrap::Display(Display::RightInline)));
        out
    }
}

/// Puts a cite after the others. Where the writer began or ended one with a sign, that is all there is between them.
fn add(all: &mut Toks, next: Toks, by: &str) {
    if all.is_empty() {
        *all = next;
        return;
    }
    if !next.first_char().is_some_and(|c| ",;.:".contains(c)) {
        all.push(Toks::text(if all.last_char().is_some_and(|c| ",;".contains(c)) { " " } else { by }));
    }
    all.push(next);
}

fn row(all: impl Iterator<Item = Toks>, by: &str) -> Toks {
    let mut out = Toks::default();
    all.for_each(|t| add(&mut out, t, by));
    out
}

/// Makes the first letter a capital when a citation in a note begins with a word of the language, such as "ibid.".
fn capital(t: &mut Toks) {
    let Some(at) = t.0.iter().position(|t| matches!(t, Tok::Text(s) if !s.is_empty())) else { return };
    let mut open = Vec::new();
    for t in &t.0[..at] {
        match t {
            Tok::Open(w) => open.push(*w),
            Tok::Close => _ = open.pop(),
            Tok::Text(_) => {}
        }
    }
    if !open.contains(&Wrap::Part(Part::Term)) {
        return;
    }
    if let Tok::Text(s) = &mut t.0[at] {
        let mut all = s.chars();
        if let Some(c) = all.next() {
            *s = c.to_uppercase().chain(all).collect();
        }
    }
}

/// The names that an entry begins with, one by one, and what is between and after them.
fn names_in(t: &Toks) -> Vec<String> {
    let Some(r) = t.find(Part::People) else { return Vec::new() };
    let part = t.part(r);
    let mut out = Vec::new();
    let mut n = 1;
    while n < part.0.len() {
        if part.0[n] == Tok::Open(Wrap::Part(Part::Name)) {
            let end = part.close_of(n);
            out.push(part.part(n..end + 1).plain());
            n = end;
        }
        n += 1;
    }
    // Two lists are the same only when all around the names is, too.
    out.push(part.plain());
    out
}

fn replace_names(t: &mut Toks, before: &[String], now: &[String], same: &str, rule: &str) {
    let Some(r) = t.find(Part::People) else { return };
    let whole = !now.is_empty() && before.last() == now.last();
    let alike =
        before.iter().zip(now).take(now.len().min(before.len()).saturating_sub(1)).take_while(|(a, b)| a == b).count();
    let count = match rule {
        "complete-each" if whole => now.len() - 1,
        "partial-each" => alike,
        "partial-first" => alike.min(1),
        "complete-all" if whole => 0,
        _ => return,
    };
    if rule == "complete-all" || (whole && now.len() == 1) {
        t.0.splice(r.start + 1..r.end - 1, Toks::text(same).0);
        return;
    }
    let mut left = count;
    let mut n = r.start;
    while left > 0 && n < t.0.len() {
        if t.0[n] == Tok::Open(Wrap::Part(Part::Name)) {
            let end = t.close_of(n);
            t.0.splice(n + 1..end, Toks::text(same).0);
            left -= 1;
            n = t.close_of(n);
        }
        n += 1;
    }
}
