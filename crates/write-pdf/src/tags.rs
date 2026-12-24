//! What the pages say to programs that read them out: which text is a heading, a list, a table or a link.
//!
//! While pages are drawn, each piece is marked with what it belongs to. Afterwards the marks are put into
//! the order of the document.
use crate::{
    Source,
    places::{Places, title},
};
use krilla::{
    geom,
    tagging::{
        Artifact, ArtifactType, BBox, ContentTag, Identifier, ListNumbering, Node, SpanTag, TableHeaderScope, Tag,
        TagGroup, TagKind, TagTree,
    },
};
use std::{
    collections::{HashMap, HashSet},
    num::{NonZeroU16, NonZeroU32},
    sync::Arc,
};
use write_doc::{
    Pos,
    format::Merge,
    model::{Block, Group, GroupKind, IdMap, NodeId, Para},
    table::Grid,
};
use write_layout::{
    line::ParaBox,
    object::{Drawing, Rect},
    shape::NoteRef,
};

/// What a piece of a page belongs to.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// Something that is not read out, such as a line or a header.
    Aside(ArtifactType),
    /// The text of a paragraph from a character on. `instead` is what drawn letters say.
    Text { para: NodeId, from: u32, label: bool, lang: Option<Arc<str>>, instead: Option<Arc<str>> },
    /// A picture or shape, by the paragraph and the character that holds it.
    Drawing(NodeId, u32),
}

impl Part {
    pub fn tag(&self) -> ContentTag<'_> {
        match self {
            Part::Aside(kind) => ContentTag::Artifact(Artifact::with_kind(*kind)),
            Part::Text { lang, instead, .. } => {
                ContentTag::Span(SpanTag::empty().with_lang(lang.as_deref()).with_actual_text(instead.as_deref()))
            }
            Part::Drawing(..) => ContentTag::Other,
        }
    }
}

/// Where a piece of text begins, with what is in front of a paragraph in a list before all others.
type Start = (bool, u32);

#[derive(Default)]
pub struct Marks {
    text: IdMap<Vec<(Start, Identifier)>>,
    drawings: HashMap<(NodeId, u32), Drawn>,
    links: HashMap<Pos, Vec<Node>>,
    lines: HashSet<(NodeId, usize)>,
    cells: HashSet<NodeId>,
}

#[derive(Default)]
struct Drawn {
    /// The page in the file and the area there.
    at: Option<(usize, Rect)>,
    marks: Vec<Node>,
}

impl Drawn {
    fn figure(self, alt: &str) -> Node {
        let area = |(page, r): (usize, Rect)| Some(BBox::new(page, geom::Rect::from_xywh(r.x, r.y, r.w, r.h)?));
        let alt = Some(alt.trim()).filter(|a| !a.is_empty()).map(str::to_string);
        TagGroup::with_children(Tag::Figure(alt).with_bbox(self.at.and_then(area)), self.marks).into()
    }
}

impl Marks {
    pub fn add(&mut self, part: Part, id: Identifier) {
        match part {
            Part::Aside(_) => {}
            Part::Text { para, from, label, .. } => self.text.entry(para).or_default().push(((!label, from), id)),
            Part::Drawing(para, at) => self.drawings.entry((para, at)).or_default().marks.push(id.into()),
        }
    }

    pub fn link(&mut self, from: Pos, id: Identifier) {
        self.links.entry(from).or_default().push(id.into());
    }

    /// Whether a line shows for the first time. The first rows of a table may be there again on the next page.
    pub fn is_new(&mut self, para: NodeId, line: usize) -> bool {
        self.lines.insert((para, line))
    }

    pub fn cell(&mut self, id: NodeId) {
        self.cells.insert(id);
    }

    /// Notes where a drawing is. It returns whether that is on the page where it shows first.
    pub fn draws(&mut self, owner: (NodeId, u32), page: usize, area: Rect) -> bool {
        let at = &mut self.drawings.entry(owner).or_default().at;
        let (first, whole) = at.map_or((page, area), |(p, r)| (p, if p == page { r.around(&area) } else { r }));
        *at = Some((first, whole));
        first == page
    }
}

/// Lists that go on, the outermost first, each with its number in the file and its level.
#[derive(Default)]
struct Lists(Vec<((i32, usize), TagGroup)>);

impl Lists {
    /// Ends the lists that an item of this list cannot be in, or all of them.
    fn close(&mut self, next: Option<(i32, usize)>, out: &mut Vec<Node>) {
        while let Some((last, _)) = self.0.last()
            && !next.is_some_and(|n| *last == n || last.1 < n.1)
        {
            let list = self.0.pop().expect("there is a last one").1;
            self.follow([list.into()], out);
        }
    }

    /// Adds what belongs to the last thing: inside the item of a list if that is one.
    fn follow(&mut self, all: impl IntoIterator<Item = Node>, out: &mut Vec<Node>) {
        let body = self.0.last_mut().and_then(|(_, list)| match list.children.last_mut()? {
            Node::Group(item) => match item.children.last_mut()? {
                Node::Group(body) => Some(body),
                Node::Leaf(_) => None,
            },
            Node::Leaf(_) => None,
        });
        body.map_or(out, |b| &mut b.children).extend(all);
    }
}

struct Tree<'a, 'p> {
    source: &'a Source<'a>,
    places: &'p mut Places<'a>,
    marks: Marks,
    notes: HashMap<NoteRef, &'a Arc<Group>>,
    /// The endnotes, which come after everything else.
    ends: Vec<Node>,
}

/// The structure of all pages.
pub fn tree<'a>(source: &'a Source<'a>, places: &mut Places<'a>, marks: Marks) -> TagTree {
    let mut notes = HashMap::new();
    for b in source.snapshot.stories.iter().flat_map(|s| &s.blocks) {
        if let Block::Group(g) = b
            && g.kind == GroupKind::Note
        {
            let id = g.attr("w:id").unwrap_or_default();
            notes.insert(NoteRef { endnote: g.shell == "w:endnote", id }, g);
        }
    }
    let mut t = Tree { source, places, marks, notes, ends: vec![] };
    let mut all = t.blocks(&source.snapshot.body().blocks);
    all.append(&mut t.ends);
    all.extend(t.rest());
    all.into()
}

impl<'a> Tree<'a, '_> {
    /// What some paragraphs and tables say, as far as it is on the pages.
    fn blocks(&mut self, blocks: &'a [Block]) -> Vec<Node> {
        let (mut out, mut lists) = (vec![], Lists::default());
        self.flow(blocks, &mut lists, &mut out);
        lists.close(None, &mut out);
        out
    }

    fn flow(&mut self, blocks: &'a [Block], lists: &mut Lists, out: &mut Vec<Node>) {
        for b in blocks {
            match b {
                Block::Para(p) => self.para(p, lists, out),
                Block::Group(g) if g.kind == GroupKind::Table => {
                    let table = self.table(g);
                    if !table.is_empty() {
                        lists.close(None, out);
                        out.push(TagGroup::with_children(Tag::Table, table).into());
                    }
                }
                Block::Group(g) => self.flow(&g.kids, lists, out),
                Block::Raw(_) | Block::Section(_) => {}
            }
        }
    }

    fn para(&mut self, p: &'a Arc<Para>, lists: &mut Lists, out: &mut Vec<Node>) {
        let Some(shown) = self.source.layout.shown(p.id) else { return };
        let (label, text) = self.text(p, shown);
        let level = shown.format.outline.and_then(|l| NonZeroU16::new(l as u16 + 1));
        match shown.format.list.filter(|_| level.is_none()) {
            // An empty line does not end a list.
            _ if label.is_empty() && text.is_empty() => {}
            Some(at) => {
                lists.close(Some(at), out);
                if lists.0.last().is_none_or(|(l, _)| *l != at) {
                    lists.0.push((at, TagGroup::new(Tag::L(self.numbering(at)))));
                }
                let body = TagGroup::with_children(Tag::LBody, text).into();
                let label = (!label.is_empty()).then(|| TagGroup::with_children(Tag::Lbl, label).into());
                let item = TagGroup::with_children(Tag::LI, label.into_iter().chain([body]).collect());
                lists.0.last_mut().expect("one was opened").1.push(item);
            }
            None => {
                lists.close(None, out);
                let tag = level.map_or(Tag::P.into(), |l| TagKind::from(Tag::Hn(l, Some(title(shown)))));
                out.push(TagGroup::with_children(tag, label.into_iter().chain(text).collect()).into());
            }
        }
        for b in shown.shaped.drawings().flat_map(|(_, d)| d.art.boxes()) {
            let inside = self.blocks(&b.blocks);
            lists.follow(inside, out);
        }
        for (_, note) in &shown.shaped.notes {
            // Taken away, as one could refer to itself.
            let group = self.notes.remove(note);
            let inside = group.map_or(vec![], |g| self.blocks(&g.kids));
            let inside = (!inside.is_empty()).then(|| TagGroup::with_children(Tag::Note, inside).into());
            match note.endnote {
                true => self.ends.extend(inside),
                false => lists.follow(inside, out),
            }
        }
    }

    /// What is in front of a paragraph in a list, and its text, links and drawings.
    fn text(&mut self, p: &Para, shown: &ParaBox) -> (Vec<Node>, Vec<Node>) {
        let marks = self.marks.text.remove(&p.id).unwrap_or_default();
        let (text, label): (Vec<_>, Vec<_>) = marks.into_iter().partition(|((is_text, _), _)| *is_text);
        let mut all: Vec<(usize, Node)> = text.into_iter().map(|((_, at), id)| (at as usize, id.into())).collect();
        for (at, d) in shown.shaped.drawings() {
            let drawn = self.marks.drawings.remove(&(p.id, at)).filter(|d| !d.marks.is_empty());
            all.extend(drawn.map(|drawn| (at as usize, drawn.figure(&d.alt))));
        }
        all.sort_by_key(|n| n.0);
        let (mut all, mut out) = (all.into_iter().peekable(), vec![]);
        for l in self.places.links(p).iter() {
            let mut until =
                |end: usize| -> Vec<Node> { std::iter::from_fn(|| all.next_if(|n| n.0 < end)).map(|n| n.1).collect() };
            out.extend(until(l.range.start));
            let mut link = until(l.range.end);
            link.extend(self.marks.links.remove(&Pos { para: p.id, at: l.range.start }).unwrap_or_default());
            if !link.is_empty() {
                out.push(TagGroup::with_children(Tag::Link, link).into());
            }
        }
        out.extend(all.map(|n| n.1));
        (label.into_iter().map(|n| n.1.into()).collect(), out)
    }

    fn numbering(&self, (num, level): (i32, usize)) -> ListNumbering {
        let level = self.source.layout.formats.numbering.level(num, level);
        match level.map_or("none", |l| &l.format) {
            "bullet" => ListNumbering::Disc,
            "none" => ListNumbering::None,
            "lowerRoman" => ListNumbering::LowerRoman,
            "upperRoman" => ListNumbering::UpperRoman,
            "lowerLetter" => ListNumbering::LowerAlpha,
            "upperLetter" => ListNumbering::UpperAlpha,
            _ => ListNumbering::Decimal,
        }
    }

    /// The rows of a table that are on the pages.
    fn table(&mut self, g: &'a Group) -> Vec<Node> {
        let Some(table) = self.source.layout.table(g.id) else { return vec![] };
        let groups: IdMap<&'a Arc<Group>> =
            Grid::of(g).rows.iter().flat_map(|r| &r.cells).map(|c| (c.group.id, c.group)).collect();
        let shows: Vec<bool> =
            table.rows.iter().map(|r| r.cells.iter().any(|c| self.marks.cells.contains(&c.id))).collect();
        let all = table.rows.iter().filter_map(|r| r.cells.last()).map(|c| c.columns.end).max().unwrap_or(0);
        let more = |n: usize| NonZeroU32::new(n as u32).filter(|n| n.get() > 1);
        // A row may begin later than others, end sooner or go on with a cell of a page that is not there.
        let empty = |columns: usize| -> Option<Node> {
            (columns > 0).then(|| TagGroup::new(Tag::TD.with_col_span(more(columns))).into())
        };
        // Up to which row the last cell of each column goes on.
        let mut until = vec![0; all];
        let mut out = vec![];
        for (n, row) in table.rows.iter().enumerate().filter(|(n, _)| shows[*n]) {
            let (mut cells, mut at) = (vec![], 0);
            for c in &row.cells {
                cells.extend(empty(c.columns.start.saturating_sub(at)));
                at = c.columns.end;
                if c.merge == Merge::Continue {
                    cells.extend(empty(if until[c.columns.start] > n { 0 } else { c.columns.len() }));
                    continue;
                }
                until[c.columns.start] = n + c.rows;
                let inside = groups.get(&c.id).map_or(vec![], |g| self.blocks(&g.kids));
                let rows = shows[n..].iter().take(c.rows).filter(|s| **s).count();
                let (rows, columns) = (more(rows), more(c.columns.len()));
                let tag: TagKind = match row.header {
                    true => Tag::TH(TableHeaderScope::Column).with_row_span(rows).with_col_span(columns).into(),
                    false => Tag::TD.with_row_span(rows).with_col_span(columns).into(),
                };
                cells.push(TagGroup::with_children(tag, inside).into());
            }
            cells.extend(empty(all.saturating_sub(at)));
            out.push(TagGroup::with_children(Tag::TR, cells).into());
        }
        out
    }

    /// Whatever has no place in the document that it could be told in.
    fn rest(&mut self) -> Vec<Node> {
        let mut out: Vec<(NodeId, Node)> = vec![];
        for (id, mut marks) in std::mem::take(&mut self.marks.text) {
            marks.sort_by_key(|m| m.0);
            let marks = marks.into_iter().map(|m| m.1.into()).collect();
            out.push((id, TagGroup::with_children(Tag::P, marks).into()));
        }
        let drawings = std::mem::take(&mut self.marks.drawings).into_iter().filter(|d| !d.1.marks.is_empty());
        out.extend(drawings.map(|((id, _), d)| (id, d.figure(""))));
        let links = std::mem::take(&mut self.marks.links).into_iter();
        out.extend(links.map(|(from, all)| (from.para, TagGroup::with_children(Tag::Link, all).into())));
        out.sort_by_key(|n| n.0);
        out.into_iter().map(|n| n.1).collect()
    }
}

/// Whether something is only there for the text in it.
pub fn is_frame(d: &Drawing) -> bool {
    d.alt.trim().is_empty() && !d.art.boxes().is_empty()
}
