//! Marks in the text for indexes and tables of authorities: writing them, changing them and finding them again.
use crate::{
    Editor, Pos, Result, Snapshot,
    authorities::AuthorityMark,
    code::needs_backslash,
    edit::exchanged,
    field::{Field, mark},
    format::Formats,
    fresh::Moved,
    index::{IndexMark, Paged},
    model::{Block, NodeId, ObjKind, Props},
    refs::Refs,
    rich::Rich,
    store::Item,
    toc::apart,
    xml::El,
};
use std::{
    collections::{BTreeSet, HashSet},
    ops::Range,
};

/// Something that a mark in the text says.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Index(IndexMark),
    Authority(AuthorityMark),
}

impl Entry {
    /// The code of a field that says this.
    pub fn code(&self) -> Rich {
        match self {
            Entry::Index(m) => m.code(),
            Entry::Authority(m) => m.code(),
        }
    }
}

/// Adds a word between quotes. A backslash stands before what would mean something else there.
fn quote(text: &Rich, signs: &[char], out: &mut Rich) {
    let plain = Props::default();
    out.push('"', &plain);
    escape(text, signs, out);
    out.push('"', &plain);
}

fn escape(text: &Rich, signs: &[char], out: &mut Rich) {
    for (c, look) in text.letters() {
        if needs_backslash(c) || signs.contains(&c) {
            out.push('\\', look);
        }
        out.push(c, look);
    }
}

impl Paged {
    fn write_code(&self, out: &mut Rich) {
        let plain = Props::default();
        if let Some(name) = &self.around {
            out.add(&format!(" \\r {name}"), &plain);
        }
        out.add(if self.bold { " \\b" } else { "" }, &plain);
        out.add(if self.italic { " \\i" } else { "" }, &plain);
    }
}

impl IndexMark {
    /// The code of a field that says this.
    pub fn code(&self) -> Rich {
        const SIGNS: [char; 2] = [':', ';'];
        let plain = Props::default();
        let mut out = Rich::plain("XE \"");
        for (n, term) in self.path.iter().enumerate() {
            out.add(if n > 0 { ":" } else { "" }, &plain);
            escape(&term.text, &SIGNS, &mut out);
            if let Some(key) = &term.key {
                out.add(";", &plain);
                escape(&Rich::plain(key), &SIGNS, &mut out);
            }
        }
        out.add("\"", &plain);
        if let Some(see) = &self.see {
            out.add(" \\t ", &plain);
            quote(see, &[], &mut out);
        }
        if let Some(kind) = &self.kind {
            out.add(" \\f ", &plain);
            quote(&Rich::plain(kind), &[], &mut out);
        }
        self.paged.write_code(&mut out);
        out
    }
}

impl AuthorityMark {
    /// The code of a field that says this.
    pub fn code(&self) -> Rich {
        let plain = Props::default();
        let mut out = Rich::plain("TA");
        if let Some(long) = &self.long {
            out.add(" \\l ", &plain);
            quote(long, &[], &mut out);
        }
        out.add(" \\s ", &plain);
        quote(&Rich::plain(&self.short), &[], &mut out);
        if let Some(n) = self.category {
            out.add(&format!(" \\c {n}"), &plain);
        }
        self.paged.write_code(&mut out);
        out
    }
}

/// The field of a mark, which shows nothing. `look` is that of the text around it. The code does not have that, as it
/// says how the entry looks.
fn items(code: &Rich, look: &Props) -> Vec<Item> {
    let object = |e: El, look: &Props| Item::object(ObjKind::InRun, &e.to_string(), look);
    let mut out = vec![object(mark("begin"), look)];
    let last = code.parts().len().saturating_sub(1);
    for (n, (text, own)) in code.parts().iter().enumerate() {
        let before = if n == 0 { " " } else { "" };
        let after = if n == last { " " } else { "" };
        let part = El::new("w:instrText").with("xml:space", "preserve").text_child(&format!("{before}{text}{after}"));
        out.push(object(part, own));
    }
    out.push(object(mark("end"), look));
    out
}

/// The short names of the authorities that marks in some blocks tell about.
fn told_in(blocks: &[Block]) -> HashSet<String> {
    let mut out = HashSet::new();
    for b in blocks {
        b.each_para(&mut |p| {
            for f in p.fields().iter().filter(|_| p.has_fields()).filter(|f| f.name() == "TA") {
                let code = f.parts();
                let word = |s: char| code.own(s).map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty());
                out.extend(word('l').map(|long| word('s').unwrap_or(long)));
            }
        });
    }
    out
}

impl Editor<'_> {
    /// Lets the next mark for an authority say what that is, where the one that did so went since `was`. The tables
    /// would not have it any more.
    pub(crate) fn hand_on_authorities(&mut self, formats: &Formats, was: &Snapshot) -> Result<Vec<Moved>> {
        let snap = self.snapshot().clone();
        let (old, new) = exchanged(was, &snap);
        let mut lost = told_in(&old);
        if !lost.is_empty() {
            let still = told_in(&new);
            lost.retain(|name| !still.contains(name));
        }
        let mut out = Vec::new();
        if lost.is_empty() {
            return Ok(out);
        }
        let authority = |(f, e): (Field<Pos>, Entry)| if let Entry::Authority(m) = e { Some((f, m)) } else { None };
        let now: Vec<_> = snap.entries(formats).into_iter().filter_map(authority).collect();
        let mut next = Vec::new();
        for (_, m) in was.entries(formats).into_iter().filter_map(authority) {
            let same = || now.iter().enumerate().filter(|(_, n)| n.1.key() == m.key());
            if m.long.is_none() || !lost.remove(&m.key()) || same().any(|(_, n)| n.1.long.is_some()) {
                continue;
            }
            // One in a box has no place of its own in the text.
            next.extend(same().find(|(_, n)| snap.para(n.0.range.start.para).is_some()).map(|(n, _)| (n, m)));
        }
        next.sort_by_key(|n| n.0);
        for (n, AuthorityMark { long, category, .. }) in next.into_iter().rev() {
            let (f, own) = &now[n];
            let at = f.range.start;
            let end = self.change_mark(f, &AuthorityMark { long, category, ..own.clone() }.code())?;
            out.push(Moved::Text { at, old: f.range.end.at - at.at, new: end.at - at.at });
        }
        Ok(out)
    }

    /// Puts a mark at a place in the text, and returns where that goes on.
    pub fn put_mark(&mut self, at: Pos, code: &Rich) -> Result<Pos> {
        let look = self.typing_props(at)?;
        self.insert_items(at, &items(code, &look))
    }

    /// Lets a mark say something else, and returns where the text goes on after it.
    pub fn change_mark(&mut self, f: &Field<Pos>, code: &Rich) -> Result<Pos> {
        self.take_mark(f)?;
        self.put_mark(f.range.start, code)
    }

    pub fn take_mark(&mut self, f: &Field<Pos>) -> Result<()> {
        for at in (f.range.start.at..f.range.end.at).rev() {
            self.take_object(Pos { at, ..f.range.start })?;
        }
        Ok(())
    }
}

impl Snapshot {
    /// Some text of a paragraph as an entry for it reads, with what tells parts of it apart from the others.
    pub fn term(&self, formats: &Formats, para: NodeId, range: Range<usize>) -> Rich {
        let mut out = Rich::default();
        let Some(p) = self.para(para) else { return out };
        let own = apart(formats, p);
        for (at, r) in p.spans().filter(|(at, r)| *at < range.end && range.start < at + r.len) {
            let look = own(&r.props);
            for c in p.plain_in(at.max(range.start)..(at + r.len).min(range.end)).chars() {
                out.push(if c.is_whitespace() { ' ' } else { c }, &look);
            }
        }
        out.trimmed()
    }

    /// What the marks in the text say, with their fields, in the order of the text.
    pub fn entries(&self, formats: &Formats) -> Vec<(Field<Pos>, Entry)> {
        if !self.stories.iter().any(|s| s.fields().iter().any(|f| matches!(f.name().as_str(), "XE" | "TA"))) {
            return vec![];
        }
        let refs = Refs::new(self, formats, &|_| None);
        let index = refs.index_marks().into_iter().map(|(n, m)| (n, Entry::Index(m)));
        let authorities = refs.authority_marks().into_iter().map(|(n, m)| (n, Entry::Authority(m)));
        let mut all: Vec<_> = index.chain(authorities).collect();
        all.sort_by_key(|e| e.0);
        all.into_iter().map(|(n, e)| (refs.fields()[n].clone(), e)).collect()
    }

    /// The categories that have an authority in the text.
    pub fn categories(&self, formats: &Formats) -> Vec<usize> {
        let category = |e: Entry| match e {
            Entry::Authority(m) if m.long.is_some() => Some(m.category.unwrap_or(1)),
            _ => None,
        };
        let all: BTreeSet<usize> = self.entries(formats).into_iter().filter_map(|(_, e)| category(e)).collect();
        all.into_iter().collect()
    }
}
