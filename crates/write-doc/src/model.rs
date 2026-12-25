//! The read-only picture of a document that layout, saving and the interface work from.
//!
//! Formatting is kept as the original property elements, keyed by name. That way a property Write
//! has never heard of is carried along like any other, and nothing is lost by opening a file.
use crate::xml::{El, parse_fragment};
use std::{collections::BTreeMap, ops::Range, sync::Arc};

/// Identifies a paragraph, table, row and so on for as long as the document lives.
///
/// Undo gives a paragraph it brings back the same id as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub(crate) u64);

/// Something for each of many nodes, quick to look up.
pub type IdMap<V> = rustc_hash::FxHashMap<NodeId, V>;

impl NodeId {
    /// Stands for nothing in any document.
    pub const NONE: NodeId = NodeId(0);

    /// Paragraphs that are made up to show something, and that are in no document.
    pub const fn aside(n: usize) -> NodeId {
        NodeId(u64::MAX - n as u64)
    }
}

/// Stands in the text for anything that is not a character: an image, a field code, a bookmark.
pub const OBJECT: char = '\u{FFFC}';

/// Property elements by key. `<w:jc/>` is stored under `jc`, `<w14:glow/>` under `w14_glow`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Props(Arc<BTreeMap<String, String>>);

impl Props {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }
    pub fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }
    /// The property as a parsed element.
    pub fn el(&self, key: &str) -> Option<El> {
        self.get(key).and_then(|x| parse_fragment(x).ok())
    }
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// A copy with one property set, or removed when `xml` is `None`.
    pub fn with(&self, key: &str, xml: Option<&str>) -> Props {
        let mut m = (*self.0).clone();
        match xml {
            Some(x) => m.insert(key.into(), x.into()),
            None => m.remove(key),
        };
        Props(Arc::new(m))
    }
}

impl FromIterator<(String, String)> for Props {
    fn from_iter<T: IntoIterator<Item = (String, String)>>(it: T) -> Self {
        let mut m: BTreeMap<String, String> = BTreeMap::new();
        for (k, v) in it {
            // The same property twice is invalid, but dropping one would lose content.
            m.entry(k).and_modify(|old| old.push_str(&v)).or_insert(v);
        }
        Props(Arc::new(m))
    }
}

/// How an [`OBJECT`] character is written back into the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjKind {
    /// Inside a run, such as an image or a field code.
    InRun,
    /// Between runs, such as a bookmark or an equation.
    Beside,
    /// The opening half of something that wraps text, such as a link. Has no width.
    Open,
    /// The matching closing half.
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Obj {
    pub kind: ObjKind,
    pub xml: Arc<str>,
}

impl Obj {
    /// The parsed element. For [`ObjKind::Open`] this is the wrapper without its content.
    pub fn el(&self) -> Option<El> {
        match self.kind {
            ObjKind::InRun | ObjKind::Beside => parse_fragment(&self.xml).ok(),
            ObjKind::Open => {
                let mut closed = self.xml.to_string();
                for name in open_names(&self.xml).iter().rev() {
                    closed.push_str(&format!("</{name}>"));
                }
                parse_fragment(&closed).ok()
            }
            ObjKind::Close => None,
        }
    }
    /// Whether this takes up room in the text like a letter. Bookmarks and the like do not, and
    /// neither does a picture that has a place of its own on the page.
    pub fn is_letter(&self) -> bool {
        self.kind == ObjKind::InRun && !self.xml.contains("<wp:anchor") && !self.xml.contains("position:absolute")
    }
    /// The name of the element this object is or opens.
    pub fn name(&self) -> &str {
        let s = self.xml.trim_start_matches(['<', '/']);
        &s[..s.find([' ', '/', '>', '\t', '\n', '\r']).unwrap_or(s.len())]
    }
}

/// The names of the elements left open at the end of `xml`, outermost first.
fn open_names(xml: &str) -> Vec<String> {
    let (mut open, mut rest) = (Vec::new(), xml);
    while let Some(i) = rest.find('<') {
        let tag = &rest[i + 1..];
        // A quoted attribute value may contain '>'.
        let mut quote = None;
        let end = tag.char_indices().find(|(_, c)| match (quote, c) {
            (None, '>') => true,
            (None, '"' | '\'') => {
                quote = Some(*c);
                false
            }
            (Some(q), c) if q == *c => {
                quote = None;
                false
            }
            _ => false,
        });
        let Some((end, _)) = end else { break };
        let body = &tag[..end];
        if body.starts_with('/') {
            open.pop();
        } else if !body.ends_with('/') && !body.starts_with(['!', '?']) {
            open.push(body.split_whitespace().next().unwrap_or_default().to_string());
        }
        rest = &tag[end + 1..];
    }
    open
}

/// A stretch of text with one formatting, or a single object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Length in characters.
    pub len: usize,
    pub props: Props,
    pub obj: Option<Obj>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Para {
    pub id: NodeId,
    /// Attributes of the paragraph element, kept because comments refer to them.
    pub attrs: String,
    pub props: Props,
    /// Tabs are `\t` and line breaks `\n`; everything else that is not text is an [`OBJECT`].
    pub text: String,
    pub runs: Vec<Run>,
}

impl Para {
    /// The properties of the mark at its end.
    pub fn mark(&self) -> Props {
        self.props.el("rPr").map_or_else(Props::default, |e| crate::edit::props_of(&e))
    }
    /// Length in characters, objects included.
    pub fn len(&self) -> usize {
        self.runs.iter().map(|r| r.len).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }
    /// Whether it holds no more than bookmarks and the like.
    pub fn shows_nothing(&self) -> bool {
        let nothing = |o: &Obj| o.kind != ObjKind::InRun || o.name() == "w:lastRenderedPageBreak";
        self.runs.iter().all(|r| r.obj.as_ref().is_some_and(nothing))
    }
    /// Runs with the character position where each one starts.
    pub fn spans(&self) -> impl Iterator<Item = (usize, &Run)> {
        self.runs.iter().scan(0, |at, r| {
            let start = *at;
            *at += r.len;
            Some((start, r))
        })
    }
    /// The run that holds the character at `at`.
    pub fn run_at(&self, at: usize) -> Option<&Run> {
        self.spans().find(|(s, r)| (*s..s + r.len).contains(&at)).map(|(_, r)| r)
    }
    /// The text a reader sees, without objects and without what a tracked change took out.
    pub fn plain(&self) -> String {
        self.plain_in(0..usize::MAX)
    }
    /// The same for a part of the paragraph.
    pub fn plain_in(&self, range: Range<usize>) -> String {
        let mut out = String::new();
        let mut wraps: Vec<bool> = Vec::new();
        let mut chars = self.text.chars();
        for (at, r) in self.spans() {
            let part = chars.by_ref().take(r.len);
            match &r.obj {
                Some(o) if o.kind == ObjKind::Open => wraps.push(matches!(o.name(), "w:del" | "w:moveFrom")),
                Some(o) if o.kind == ObjKind::Close => drop(wraps.pop()),
                Some(o) if o.name() == "w:noBreakHyphen" && range.contains(&at) => out.push('-'),
                None if !wraps.contains(&true) => {
                    out.extend(part.enumerate().filter(|(i, _)| range.contains(&(at + i))).map(|(_, c)| c));
                    continue;
                }
                _ => {}
            }
            part.for_each(drop);
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupKind {
    Table,
    Row,
    Cell,
    /// Content wrapped in something without its own place on the page, such as a content control.
    Wrap,
    /// A footnote, endnote or comment inside its own part.
    Note,
}

/// A node that holds other nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: NodeId,
    pub kind: GroupKind,
    pub attrs: String,
    pub props: Props,
    /// Table: the column grid. Row: exceptions to the table properties. Wrap: the opening XML.
    pub shell: String,
    /// Wrap: the closing XML. Empty for the other kinds.
    pub tail: String,
    pub kids: Vec<Block>,
}

impl Group {
    /// Direct children of one kind, looking through wrappers.
    pub fn parts(&self, kind: GroupKind) -> Vec<&Arc<Group>> {
        let mut out = Vec::new();
        for k in &self.kids {
            match k {
                Block::Group(g) if g.kind == kind => out.push(g),
                Block::Group(g) if g.kind == GroupKind::Wrap => out.extend(g.parts(kind)),
                _ => {}
            }
        }
        out
    }
    /// All paragraphs in it, in order.
    pub fn paras(&self) -> Vec<&Arc<Para>> {
        let mut out = Vec::new();
        self.kids.iter().for_each(|k| k.each_para(&mut |p| out.push(p)));
        out
    }
    pub fn attr(&self, name: &str) -> Option<String> {
        parse_fragment(&format!("<x{}/>", self.attrs)).ok()?.attr(name).map(str::to_string)
    }
}

/// Content that is kept and written back but not edited in place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raw {
    pub id: NodeId,
    pub xml: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Para(Arc<Para>),
    Group(Arc<Group>),
    Raw(Arc<Raw>),
    /// The page setup of the last section. Earlier sections keep theirs in a paragraph.
    Section(Arc<Raw>),
}

impl Block {
    pub fn id(&self) -> NodeId {
        match self {
            Block::Para(p) => p.id,
            Block::Group(g) => g.id,
            Block::Raw(r) | Block::Section(r) => r.id,
        }
    }
    /// Marks between paragraphs, such as the start of a bookmark, are no part of the text.
    pub fn is_text(&self) -> bool {
        matches!(self, Block::Para(_) | Block::Group(_))
    }
    /// Whether both are the very same allocation, which means nothing in them changed.
    pub fn same(&self, other: &Block) -> bool {
        match (self, other) {
            (Block::Para(a), Block::Para(b)) => Arc::ptr_eq(a, b),
            (Block::Group(a), Block::Group(b)) => Arc::ptr_eq(a, b),
            (Block::Raw(a), Block::Raw(b)) | (Block::Section(a), Block::Section(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
    /// Calls `f` for this paragraph or every paragraph below, in document order.
    pub fn each_para<'a>(&'a self, f: &mut impl FnMut(&'a Arc<Para>)) {
        match self {
            Block::Para(p) => f(p),
            Block::Group(g) => g.kids.iter().for_each(|k| k.each_para(f)),
            Block::Raw(_) | Block::Section(_) => {}
        }
    }
    /// The first thing that `f` finds in this paragraph or those below.
    pub fn find_para<'a, T>(&'a self, f: &mut impl FnMut(&'a Arc<Para>) -> Option<T>) -> Option<T> {
        match self {
            Block::Para(p) => f(p),
            Block::Group(g) => g.kids.iter().find_map(|k| k.find_para(f)),
            Block::Raw(_) | Block::Section(_) => None,
        }
    }
}

/// One flow of text: the body, a header, or all footnotes together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Story {
    /// The part it is stored in, such as `word/header1.xml`.
    pub part: String,
    pub blocks: Vec<Block>,
}

impl Story {
    /// Whether nothing in it changed. Cheap, because what did not change is the same allocation.
    pub fn same(&self, other: &Story) -> bool {
        std::ptr::eq(self, other)
            || (self.blocks.len() == other.blocks.len()
                && self.blocks.iter().zip(&other.blocks).all(|(a, b)| a.same(b) || a == b))
    }
    /// The first thing that `f` finds in a paragraph.
    pub fn find_para<'a, T>(&'a self, mut f: impl FnMut(&'a Arc<Para>) -> Option<T>) -> Option<T> {
        self.blocks.iter().find_map(|b| b.find_para(&mut f))
    }
    pub fn para(&self, id: NodeId) -> Option<&Arc<Para>> {
        self.find_para(|p| (p.id == id).then_some(p))
    }
    pub fn paras(&self) -> Vec<&Arc<Para>> {
        let mut out = Vec::new();
        self.blocks.iter().for_each(|b| b.each_para(&mut |p| out.push(p)));
        out
    }
}

/// The key a property element is stored under.
pub fn key_of(name: &str) -> String {
    name.strip_prefix("w:").map_or_else(|| name.replace(':', "_"), str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrappers_can_be_read_without_their_content() {
        let o = |xml: &str| Obj { kind: ObjKind::Open, xml: xml.into() };
        let link = o("<w:hyperlink r:id=\"rId4\" w:tooltip=\"a > b\">");
        assert_eq!(link.name(), "w:hyperlink");
        assert_eq!(link.el().unwrap().attr("r:id"), Some("rId4"));
        let sdt = o("<w:sdt><w:sdtPr><w:alias w:val=\"Name\"/></w:sdtPr><w:sdtContent>");
        assert_eq!(sdt.el().unwrap().path(&["w:sdtPr", "w:alias"]).unwrap().val(), Some("Name"));
    }
}
