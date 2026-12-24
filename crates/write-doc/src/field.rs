//! Fields and links: text that leads somewhere, or that Word works out itself.
use crate::{
    Pos, Snapshot,
    model::{Block, ObjKind, Para},
    xml::parse_fragment,
};
use std::{collections::HashMap, ops::Range};

/// A field that begins and ends in one paragraph, such as a page number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// All that belongs to it, and the part that shows.
    pub range: Range<usize>,
    pub result: Range<usize>,
    /// What Word is told to do.
    pub code: String,
}

impl Field {
    /// The parts of the code, with those between quotes as one.
    pub fn words(&self) -> Vec<String> {
        let (mut out, mut word, mut quoted) = (Vec::new(), None::<String>, false);
        let mut chars = self.code.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' => {
                    quoted = !quoted;
                    word.get_or_insert_default();
                }
                // A backslash keeps its meaning for a quote or another one, and begins a switch otherwise.
                '\\' if matches!(chars.peek(), Some('"' | '\\')) => word.get_or_insert_default().extend(chars.next()),
                c if c.is_whitespace() && !quoted => out.extend(word.take()),
                c => word.get_or_insert_default().push(c),
            }
        }
        out.extend(word);
        out
    }

    /// Its name in capitals, such as `PAGE`.
    pub fn name(&self) -> String {
        self.code.split_whitespace().next().unwrap_or("").to_uppercase()
    }
}

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTo {
    /// A page on the web, another file, or someone's address.
    Address(String),
    /// A named place in the same document.
    Bookmark(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub range: Range<usize>,
    pub to: LinkTo,
}

impl Para {
    /// The fields in it. One inside another comes first.
    pub fn fields(&self) -> Vec<Field> {
        struct Open {
            from: usize,
            result: usize,
            code: String,
        }
        impl Open {
            /// `at` is where the mark of its end is, and `after` what follows that.
            fn ends(self, at: usize, after: usize) -> Field {
                Field { range: self.from..after, result: self.result.min(at)..at, code: self.code }
            }
        }
        let mut out = Vec::new();
        let mut open: Vec<Open> = Vec::new();
        for (at, r) in self.spans() {
            let Some(o) = &r.obj else { continue };
            let after = at + r.len;
            match (o.name(), o.kind) {
                ("w:fldChar", _) if o.xml.contains("\"begin\"") => {
                    open.push(Open { from: at, result: after, code: String::new() });
                }
                ("w:fldChar", _) if o.xml.contains("\"separate\"") => {
                    if let Some(f) = open.last_mut() {
                        f.result = after;
                    }
                }
                ("w:instrText", _) => {
                    if let (Some(f), Some(e)) = (open.last_mut(), o.el()) {
                        f.code.push_str(&e.text());
                    }
                }
                ("w:fldSimple", ObjKind::Open) => {
                    let code = o.el().and_then(|e| e.attr("w:instr").map(str::to_string)).unwrap_or_default();
                    open.push(Open { from: at, result: after, code });
                }
                ("w:fldChar", _) if o.xml.contains("\"end\"") => out.extend(open.pop().map(|f| f.ends(at, after))),
                ("w:fldSimple", ObjKind::Close) => out.extend(open.pop().map(|f| f.ends(at, after))),
                _ => {}
            }
        }
        out
    }
}

impl Snapshot {
    /// The links in a paragraph of a part, in their order. Of one inside another the outer one counts.
    pub fn links(&self, part: &str, p: &Para) -> Vec<Link> {
        let mut out: Vec<Link> = Vec::new();
        let mut open: Vec<Option<(usize, LinkTo)>> = Vec::new();
        for (at, r) in p.spans() {
            let Some(o) = &r.obj else { continue };
            match o.kind {
                ObjKind::Open => {
                    let el = (o.name() == "w:hyperlink").then(|| o.el()).flatten();
                    let to = el.and_then(|e| {
                        let place = e.attr("w:anchor").filter(|a| !a.is_empty());
                        let rel = e.attr("r:id").and_then(|id| self.rel(part, id));
                        match (rel, place) {
                            (Some(r), Some(a)) if !r.target.contains('#') => address(&format!("{}#{a}", r.target)),
                            (Some(r), _) => address(&r.target),
                            (None, a) => a.map(|a| LinkTo::Bookmark(a.into())),
                        }
                    });
                    open.push(to.map(|to| (at + r.len, to)));
                }
                ObjKind::Close => {
                    out.extend(open.pop().flatten().map(|(from, to)| Link { range: from..at, to }));
                }
                _ => {}
            }
        }
        out.extend(p.fields().into_iter().filter_map(|f| Some(Link { to: leads(&f)?, range: f.result })));
        out.retain(|l| !l.range.is_empty());
        out.sort_by_key(|l| (l.range.start, usize::MAX - l.range.end));
        let mut end = 0;
        out.retain(|l| {
            let outer = l.range.start >= end;
            end = end.max(l.range.end);
            outer
        });
        out
    }
}

fn address(to: &str) -> Option<LinkTo> {
    match to.trim() {
        "" => None,
        t => Some(t.strip_prefix('#').map_or_else(|| LinkTo::Address(t.into()), |b| LinkTo::Bookmark(b.into()))),
    }
}

/// Where a click on a field leads.
fn leads(f: &Field) -> Option<LinkTo> {
    let words = f.words();
    let switch = |s: &str| words.iter().position(|w| w.eq_ignore_ascii_case(s));
    // The word after some switches belongs to them.
    let first = || {
        let taken = |i: usize| matches!(words[i - 1].to_ascii_lowercase().as_str(), "\\l" | "\\o" | "\\t" | "\\*");
        (1..words.len()).find(|i| !words[*i].starts_with('\\') && !taken(*i)).map(|i| words[i].as_str())
    };
    match f.name().as_str() {
        "HYPERLINK" => {
            let place = switch("\\l").and_then(|i| words.get(i + 1)).filter(|p| !p.is_empty());
            match (first().filter(|a| !a.is_empty()), place) {
                (Some(a), Some(p)) => address(&format!("{a}#{p}")),
                (Some(a), None) => address(a),
                (None, p) => p.map(|p| LinkTo::Bookmark(p.clone())),
            }
        }
        "REF" | "PAGEREF" | "NOTEREF" if switch("\\h").is_some() => first().map(|b| LinkTo::Bookmark(b.into())),
        _ => None,
    }
}

/// Where the bookmarks in some text are, by their names in small letters, as Word does not tell capitals
/// apart.
pub fn bookmarks(blocks: &[Block]) -> HashMap<String, Pos> {
    let (mut out, mut waiting) = (HashMap::new(), Vec::new());
    blocks.iter().for_each(|b| find_bookmarks(b, &mut out, &mut waiting));
    out
}

/// The name of the bookmark that begins with some XML.
fn begun(xml: &str) -> Option<String> {
    let mark = xml.starts_with("<w:bookmarkStart").then(|| parse_fragment(xml).ok()).flatten()?;
    mark.attr("w:name").map(str::to_lowercase)
}

/// `waiting` are those that begin between paragraphs. They belong to the next one.
fn find_bookmarks(b: &Block, out: &mut HashMap<String, Pos>, waiting: &mut Vec<String>) {
    match b {
        Block::Para(p) => {
            for name in waiting.drain(..) {
                out.entry(name).or_insert(Pos { para: p.id, at: 0 });
            }
            for (at, r) in p.spans() {
                if let Some(name) = r.obj.as_ref().and_then(|o| begun(&o.xml)) {
                    out.entry(name).or_insert(Pos { para: p.id, at });
                }
            }
        }
        Block::Group(g) => g.kids.iter().for_each(|k| find_bookmarks(k, out, waiting)),
        Block::Raw(r) | Block::Section(r) => waiting.extend(begun(&r.xml)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_a_field() {
        let words = |code: &str| Field { range: 0..0, result: 0..0, code: code.into() }.words();
        assert_eq!(words(" PAGE  \\* roman "), ["PAGE", "\\*", "roman"]);
        assert_eq!(words("HYPERLINK \"a b\" \\o \"\""), ["HYPERLINK", "a b", "\\o", ""]);
        assert_eq!(words(r#"HYPERLINK "C:\\a \"b\"" \l"x""#), ["HYPERLINK", r#"C:\a "b""#, "\\lx"]);
    }
}
