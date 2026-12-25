//! Copying a piece of a document, and pasting it there or in another document.
use crate::{
    Document, Editor, NoteKind, NoteRef, Pos, Result, Selection, Snapshot,
    cites::{Met, met_in, of_zotero},
    edit::deletable,
    format::Merge,
    lists::free_number,
    model::*,
    noting::{NoteLooks, restyled},
    package::Package,
    store::{self, Item},
    table::{CellRange, Grid, Reach, grid_xml, span, widths_of},
    xml::{El, Node, Parsed, namespace, parse_fragment},
};
use std::{
    collections::{HashMap, HashSet},
    mem::replace,
    ops::Range,
    sync::Arc,
};

/// A piece of a document. It keeps what it needs from there: styles, lists, pictures and links.
#[derive(Clone)]
pub struct Clip {
    blocks: Vec<Block>,
    /// The last paragraph came without its end, so it joins the text it is pasted into.
    open: bool,
    text: String,
    from: Arc<Snapshot>,
    package: Package,
    part: String,
    /// Names declared where it came from.
    names: Vec<(String, String)>,
}

impl Clip {
    /// What a copy keeps of a document, without any of its text yet.
    pub(crate) fn nothing(d: &Document, near: NodeId) -> Clip {
        Clip {
            blocks: Vec::new(),
            open: false,
            text: String::new(),
            from: d.snapshot().clone(),
            package: d.package().clone(),
            part: d.part_of(near).unwrap_or_default(),
            names: d.names_near(near),
        }
    }

    /// The same as plain text: paragraphs on lines of their own, cells separated by tabs.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Whether there can be citations in it.
    pub fn may_cite(&self) -> bool {
        let of_it = |m: &(usize, Met)| match &m.1 {
            Met::Field(f) => of_zotero(&f.code).is_some(),
            Met::Box(_) | Met::Note(_) => true,
        };
        self.blocks.iter().any(|b| b.find_para(&mut |p| met_in(p).iter().any(of_it).then_some(())).is_some())
    }
    /// The table, when it holds cells and nothing else.
    pub fn table(&self) -> Option<&Arc<Group>> {
        match &self.blocks[..] {
            [Block::Group(g)] if g.kind == GroupKind::Table => Some(g),
            _ => None,
        }
    }
}

impl Document {
    /// Takes a copy of what is selected. `None` when that is nothing.
    pub fn copy(&self, selection: Selection) -> Option<Clip> {
        let snap = self.snapshot();
        let near = selection.head.para;
        let part = self.part_of(near)?;
        let (from, to) = match snap.reach(selection)? {
            Reach::Text(from, to) => (from, to),
            Reach::Cells(range) => {
                let table = Block::Group(some_cells(snap.table(range.table)?, &range));
                let mut text = String::new();
                plain(std::slice::from_ref(&table), &mut text);
                return Some(Clip { blocks: vec![table], text, ..Clip::nothing(self, near) });
            }
        };
        let mut blocks = cut(&snap.story(&part)?.blocks, Some(from), Some(to));
        // A selection that runs to the start of a paragraph takes nothing from that one.
        let mark_only = to.at == 0 && from.para != to.para;
        if mark_only && matches!(blocks.last(), Some(Block::Para(p)) if p.is_empty()) {
            blocks.pop();
        }
        let open = !mark_only && matches!(blocks.last(), Some(Block::Para(_)));
        if blocks.is_empty() {
            return None;
        }
        let mut text = String::new();
        plain(&blocks, &mut text);
        if open {
            text.pop();
        }
        Some(Clip { blocks, open, text, ..Clip::nothing(self, near) })
    }
}

/// A table with only some of the cells of another.
fn some_cells(table: &Arc<Group>, range: &CellRange) -> Arc<Group> {
    let grid = Grid::of(table);
    let mut rows: Vec<Block> = Vec::new();
    for r in range.rows.clone() {
        let mut first = None;
        let one = CellRange { rows: r..r + 1, ..range.clone() };
        let cells = grid.cells(&one).map(|(_, c)| {
            let from = c.columns.start.max(range.columns.start);
            first.get_or_insert(from);
            let mut props = span(&c.group.props, c.columns.end.min(range.columns.end) - from);
            // What began higher up begins here.
            if c.merge == Merge::Continue && r == range.rows.start {
                props = props.with("vMerge", Some("<w:vMerge w:val=\"restart\"/>"));
            }
            Block::Group(Arc::new(Group { props, ..(**c.group).clone() }))
        });
        let kids: Vec<Block> = cells.collect();
        let Some(first) = first else { continue };
        let row = grid.rows[r].group;
        let props = ["gridAfter", "wBefore", "wAfter"].iter().fold(row.props.clone(), |p, k| p.with(k, None));
        let before = first - range.columns.start;
        let before = (before > 0).then(|| format!("<w:gridBefore w:val=\"{before}\"/>"));
        let props = props.with("gridBefore", before.as_deref());
        rows.push(Block::Group(Arc::new(Group { props, kids, ..(**row).clone() })));
    }
    let widths = widths_of(table);
    let some = widths.get(range.columns.clone());
    let shell = some.map_or_else(|| table.shell.clone(), grid_xml);
    let all = range.columns.len() == grid.columns;
    let props =
        if all { table.props.clone() } else { table.props.with("tblW", Some("<w:tblW w:w=\"0\" w:type=\"auto\"/>")) };
    whole(&Group { shell, props, kids: rows, ..(**table).clone() })
}

fn plain(blocks: &[Block], out: &mut String) {
    for b in blocks {
        match b {
            Block::Para(p) => {
                out.push_str(&p.plain());
                out.push('\n');
            }
            Block::Group(g) if g.kind == GroupKind::Row => {
                for (i, c) in g.parts(GroupKind::Cell).into_iter().enumerate() {
                    if i > 0 {
                        out.push('\t');
                    }
                    let mut cell = String::new();
                    plain(&c.kids, &mut cell);
                    out.push_str(cell.trim_end_matches('\n'));
                }
                out.push('\n');
            }
            Block::Group(g) => plain(&g.kids, out),
            Block::Raw(_) | Block::Section(_) => {}
        }
    }
}

fn holds(b: &Block, id: NodeId) -> bool {
    let mut found = false;
    b.each_para(&mut |p| found |= p.id == id);
    found
}

/// The content between two places. An end that is not given lies outside `blocks`.
fn cut(blocks: &[Block], from: Option<Pos>, to: Option<Pos>) -> Vec<Block> {
    let place = |p: Option<Pos>, or: usize| p.map_or(Some(or), |p| blocks.iter().position(|b| holds(b, p.para)));
    let (Some(i), Some(j)) = (place(from, 0), place(to, blocks.len().saturating_sub(1))) else { return vec![] };
    let mut out = Vec::new();
    for (k, b) in blocks.iter().enumerate().take(j + 1).skip(i) {
        let (from, to) = (from.filter(|_| k == i), to.filter(|_| k == j));
        match b {
            Block::Para(p) => {
                let range = from.map_or(0, |f| f.at)..to.map_or(p.len(), |t| t.at.min(p.len()));
                // The end of a section is part of the paragraph's end.
                let props = if to.is_some() { p.props.with("sectPr", None) } else { p.props.clone() };
                out.push(Block::Para(Arc::new(part_of(p, range, props))));
            }
            Block::Section(_) => {}
            Block::Raw(_) => out.push(b.clone()),
            Block::Group(g) if from.is_none() && to.is_none() => out.push(Block::Group(whole(g))),
            // Of a table with only one end in it, whole rows go along.
            Block::Group(g) if g.kind == GroupKind::Table && (from.is_none() || to.is_none()) => {
                let grid = Grid::of(g);
                let row = |p: Pos| grid.rows.iter().position(|r| r.group.paras().iter().any(|q| q.id == p.para));
                let rows = from.and_then(row).unwrap_or(0)..to.and_then(row).map_or(grid.rows.len(), |r| r + 1);
                let all = CellRange { table: g.id, rows, columns: 0..grid.columns };
                out.push(Block::Group(some_cells(g, &all)));
            }
            // Both ends in the same cell or note: what is around them stays behind.
            Block::Group(g) => out.extend(cut(&g.kids, from, to)),
        }
    }
    out
}

/// A copy without the marks that tell one place in a file from another.
fn whole(g: &Group) -> Arc<Group> {
    Arc::new(Group { attrs: String::new(), kids: copies(&g.kids), ..g.clone() })
}

/// The same for a number of blocks.
pub(crate) fn copies(blocks: &[Block]) -> Vec<Block> {
    let copy = |b: &Block| match b {
        Block::Para(p) => Block::Para(Arc::new(part_of(p, 0..p.len(), p.props.clone()))),
        Block::Group(g) => Block::Group(whole(g)),
        other => other.clone(),
    };
    blocks.iter().filter(|b| !matches!(b, Block::Section(_))).map(copy).collect()
}

/// A part of a paragraph. Halves of links, fields and the like are left out.
fn part_of(p: &Para, range: Range<usize>, props: Props) -> Para {
    let items = store::items_of(p, 0);
    let out = Para { id: NodeId::NONE, attrs: String::new(), props, text: String::new(), runs: vec![] };
    out.with(deletable(p, range).into_iter().flat_map(|r| items[r].to_vec()).collect())
}

impl Editor<'_> {
    /// Puts a copied piece in the text and returns the place after it. Styles that the document has
    /// already keep the look they have here.
    pub fn paste(&mut self, at: Pos, clip: &Clip) -> Result<Pos> {
        self.paste_whole(at, clip).map(|s| s.head)
    }

    /// The same, and returns where the piece is now, from its start to its end.
    pub fn paste_whole(&mut self, at: Pos, clip: &Clip) -> Result<Selection> {
        // Sections end in the text itself, and what is around the new ones keeps its pages.
        let end = |b: &Block| if let Block::Para(p) = b { p.props.el("sectPr") } else { None };
        let in_text = self.in_text(at.para)?;
        let first = clip.blocks.iter().find_map(end).filter(|_| in_text);
        let (at, headers) = match &first {
            Some(s) => self.part_for_sections(at, s)?,
            None => (at, vec![]),
        };
        let mut graft = Graft::new(self, at.para, clip)?;
        let fit = |b: &Block| match b {
            Block::Para(p) if !in_text && p.props.has("sectPr") => {
                let p = Para { props: p.props.with("sectPr", None), ..(**p).clone() };
                Ok((true, graft.fitted(&Block::Para(Arc::new(p)))?))
            }
            b => Ok((matches!(b, Block::Para(_)), graft.fitted(b)?)),
        };
        let kept: Vec<(bool, String)> = clip.blocks.iter().map(fit).collect::<Result<_>>()?;
        if let ([(true, xml)], true) = (&kept[..], clip.open) {
            let head = self.insert_items(at, &items_in(xml)?)?;
            return Ok(Selection { anchor: at, head });
        }

        let here = self.para(at.para)?;
        let (left, right) = match () {
            _ if here.is_empty() || at.at == 0 => (None, at.para),
            _ => (Some(at.para), self.split(at)?.para),
        };
        let all: String = kept.iter().map(|(_, x)| x.as_str()).collect();
        let new = self.insert_xml(right, false, &all)?;
        if first.is_some() {
            let mut ends = Vec::new();
            for n in &new {
                ends.extend(self.end_in(*n)?.map(|e| self.para(e)).transpose()?.and_then(|p| p.props.el("sectPr")));
            }
            self.keep_headers(right, &headers, &ends)?;
        }
        if let (Some(left), Some((true, _)), Some(first)) = (left, kept.first(), new.first()) {
            self.join(left, *first)?;
        }
        // Without a left part it begins with the first new paragraph.
        let anchor = match (left, new.first(), kept.first()) {
            (None, Some(first), Some((true, _))) if new.len() > 1 || !clip.open => Pos { para: *first, at: 0 },
            (None, Some(first), Some((false, _))) => {
                self.paras_in(*first)?.first().map_or(at, |p| Pos { para: *p, at: 0 })
            }
            _ => at,
        };
        if let (true, Some((true, _)), Some(last)) = (clip.open, kept.last(), new.last()) {
            let end = self.para(*last)?;
            let items = store::items_of(&end, 0);
            if self.para(right)?.is_empty() {
                let sect = self.para(right)?.props.get("sectPr").map(str::to_string);
                self.set_props(right, &end.props.with("sectPr", sect.as_deref()))?;
            }
            self.insert_items(Pos { para: right, at: 0 }, &items)?;
            self.remove(*last)?;
            return Ok(Selection { anchor, head: Pos { para: right, at: items.len() } });
        }
        Ok(Selection { anchor, head: Pos { para: right, at: 0 } })
    }

    /// Puts copied blocks in the place of what is in some cells.
    pub(crate) fn paste_in_cells(&mut self, cells: &[(NodeId, Vec<Block>)], clip: &Clip) -> Result<()> {
        let Some(near) = cells.first().map(|c| c.0) else { return Ok(()) };
        let mut graft = Graft::new(self, near, clip)?;
        let fit = |(cell, blocks): &(NodeId, Vec<Block>)| {
            let mut xml = blocks.iter().map(|b| graft.fitted(b)).collect::<Result<String>>()?;
            if !matches!(blocks.last(), Some(Block::Para(_))) {
                xml.push_str("<w:p/>");
            }
            Ok((*cell, xml))
        };
        let fitted = cells.iter().map(fit).collect::<Result<Vec<_>>>()?;
        for (cell, xml) in fitted {
            let old = self.kids_of(cell)?;
            let Some(first) = old.first() else { continue };
            self.insert_xml(*first, false, &xml)?;
            old.iter().try_for_each(|k| self.remove(*k))?;
        }
        Ok(())
    }
}

/// All the text in a group.
fn text_in(g: &Arc<Group>) -> String {
    let mut out = String::new();
    plain(&g.kids, &mut out);
    out
}

fn node_xml(n: &Node) -> String {
    let mut out = String::new();
    match n {
        Node::El(e) => e.write(&mut out),
        Node::Text(t) => crate::xml::escape_text(t, &mut out),
    }
    out
}

/// The content of a paragraph given as XML.
fn items_in(xml: &str) -> Result<Vec<Item>> {
    let source: Arc<str> = xml.into();
    let src = Parsed { root: parse_fragment(&source)?, source };
    Ok(store::read_items(&src.root, &src))
}

/// What the document has only once, by its name or its number.
const MARKS: [&str; 4] = ["w:bookmarkStart", "w:commentReference", "w:footnoteReference", "w:endnoteReference"];

/// How many styles one style may build on. Reading them stops there as well.
const MAX_CHAIN: usize = 64;

/// Makes a copied piece fit the document it goes to.
pub(crate) struct Graft<'a, 'b> {
    to: &'a mut Editor<'b>,
    clip: &'a Clip,
    /// The part that is copied from now, and something in the one that it goes to.
    part: String,
    near: NodeId,
    here: Arc<Snapshot>,
    /// New names for what goes by another name here. `None` means that it has no place here.
    styles: HashMap<String, String>,
    /// How many styles are being brought over that wait for one another.
    depth: usize,
    lists: HashMap<String, String>,
    links: HashMap<String, Option<String>>,
    parts: HashMap<String, String>,
    /// Bookmarks by the number they had, with their new number.
    marks: HashMap<String, Option<u64>>,
    next_mark: u64,
    /// Bookmark names, comments and notes that the document uses already.
    taken: HashSet<(&'static str, String)>,
    /// The notes of where it comes from, with their parts, once one of them is asked for.
    notes: Option<HashMap<NoteRef, (Arc<Group>, String)>>,
    /// The numbers of the next notes here, once there was one.
    next_note: HashMap<NoteKind, i64>,
}

impl<'a, 'b> Graft<'a, 'b> {
    pub(crate) fn new(to: &'a mut Editor<'b>, near: NodeId, clip: &'a Clip) -> Result<Self> {
        let here = to.snapshot().clone();
        let (mut taken, mut next_mark) = (HashSet::new(), 0);
        let marks = |p: &Para| -> Vec<(&'static str, String, String)> {
            let mark = |o: &Obj| {
                let kind = MARKS.into_iter().find(|k| *k == o.name())?;
                let of = |key: &str| o.el().and_then(|e| e.attr(key).map(str::to_string)).unwrap_or_default();
                let id = of("w:id");
                Some((kind, if kind == "w:bookmarkStart" { of("w:name") } else { id.clone() }, id))
            };
            p.runs.iter().filter_map(|r| mark(r.obj.as_ref()?)).collect()
        };
        for p in here.stories.iter().flat_map(|s| s.paras()) {
            let was = marks(p);
            if was.is_empty() {
                continue;
            }
            for (_, _, id) in was.iter().filter(|m| m.0 == "w:bookmarkStart") {
                next_mark = next_mark.max(id.parse().unwrap_or(0) + 1);
            }
            // What this step took away before is free.
            if to.is_there(p.id) {
                taken.extend(marks(&to.para(p.id)?).into_iter().map(|m| (m.0, m.1)));
            }
        }
        Ok(Graft {
            to,
            clip,
            part: clip.part.clone(),
            near,
            here,
            styles: HashMap::new(),
            depth: 0,
            lists: HashMap::new(),
            links: HashMap::new(),
            parts: HashMap::new(),
            marks: HashMap::new(),
            next_mark,
            taken,
            notes: None,
            next_note: HashMap::new(),
        })
    }

    /// A block as XML that fits here.
    fn fitted(&mut self, b: &Block) -> Result<String> {
        let mut xml = String::new();
        store::write_block(b, &|_| None, &mut xml);
        let mut holder = parse_fragment(&format!("<x>{xml}</x>"))?;
        self.fit(&mut holder)?;
        Ok(holder.kids.iter().map(node_xml).collect())
    }

    /// Adapts everything in `e`, and takes out what cannot come along.
    fn fit(&mut self, e: &mut El) -> Result<()> {
        let mut kids = Vec::with_capacity(e.kids.len());
        for mut k in std::mem::take(&mut e.kids) {
            if let Node::El(k) = &mut k {
                if !self.keep(k)? {
                    continue;
                }
                self.fit(k)?;
            }
            kids.push(k);
        }
        e.kids = kids;
        Ok(())
    }

    fn keep(&mut self, e: &mut El) -> Result<bool> {
        match e.name.as_str() {
            "w:pStyle" | "w:rStyle" | "w:tblStyle" => {
                if let Some(id) = e.val().map(str::to_string) {
                    e.set("w:val", self.style(&id)?);
                }
            }
            "w:numId" => {
                if let Some(id) = e.val().map(str::to_string) {
                    e.set("w:val", self.list(&id)?);
                }
            }
            "w:bookmarkStart" => {
                let (id, name) = (e.attr("w:id").unwrap_or_default(), e.attr("w:name").unwrap_or_default());
                let new = self.taken.insert(("w:bookmarkStart", name.into())).then(|| {
                    self.next_mark += 1;
                    self.next_mark - 1
                });
                self.marks.insert(id.into(), new);
                let Some(new) = new else { return Ok(false) };
                e.set("w:id", new);
            }
            "w:bookmarkEnd" => {
                let Some(Some(new)) = self.marks.get(e.attr("w:id").unwrap_or_default()) else { return Ok(false) };
                e.set("w:id", new);
            }
            // A comment exists once. It can be moved, but not be in two places.
            "w:commentReference" | "w:commentRangeStart" | "w:commentRangeEnd" => {
                let id = e.attr("w:id").unwrap_or_default();
                if self.taken.contains(&("w:commentReference", id.to_string())) || !self.same_comment(id) {
                    return Ok(false);
                }
            }
            "w:footnoteReference" | "w:endnoteReference" => return self.refer(e),
            _ => {}
        }
        // Names that this program has no fixed meaning for bring their declaration along.
        let names = std::iter::once(&e.name).chain(e.attrs.iter().map(|(k, _)| k));
        let foreign: HashSet<String> = names
            .filter_map(|n| n.split_once(':').map(|(p, _)| p.to_string()))
            .filter(|p| p != "xmlns" && namespace(p).is_none())
            .collect();
        for p in foreign {
            let key = format!("xmlns:{p}");
            if let (None, Some((_, uri))) = (e.attr(&key), self.clip.names.iter().find(|(n, _)| *n == p)) {
                let uri = uri.clone();
                e.set(&key, uri);
            }
        }
        for i in (0..e.attrs.len()).rev() {
            if !e.attrs[i].0.starts_with("r:") || e.attrs[i].1.is_empty() {
                continue;
            }
            match self.link(&e.attrs[i].1.clone())? {
                Some(id) => e.attrs[i].1 = id,
                None if e.name.ends_with("Reference") => return Ok(false),
                None => drop(e.attrs.remove(i)),
            }
        }
        Ok(true)
    }

    /// Whether both documents hold the same comment under this number.
    fn same_comment(&self, id: &str) -> bool {
        let find = |s: &Snapshot| -> Option<String> {
            let story = s.stories.iter().find(|s| s.part.rsplit('/').next().is_some_and(|n| n.starts_with("comments")));
            story?.blocks.iter().find_map(|b| match b {
                Block::Group(g) if g.attr("w:id").as_deref() == Some(id) => Some(text_in(g)),
                _ => None,
            })
        };
        find(&self.here).is_some_and(|t| Some(t) == find(&self.clip.from))
    }

    /// Whether a reference to a note can come along. A note that moves stays the same one, and what is in two
    /// places from now on refers to two notes.
    fn refer(&mut self, e: &mut El) -> Result<bool> {
        let Some((note, _)) = NoteRef::read(e).filter(|_| self.to.is_body(self.near)) else { return Ok(false) };
        let key = if note.kind == NoteKind::Foot { "w:footnoteReference" } else { "w:endnoteReference" };
        let free = self.taken.insert((key, note.id.clone()));
        let (ours, theirs) = (self.here.note(&note), self.clip.from.note(&note));
        if free && ours.is_some() && ours.map(text_in) == theirs.map(text_in) {
            return Ok(true);
        }
        let Some((id, _)) = self.note(&note, None)? else { return Ok(false) };
        e.set("w:id", id);
        Ok(true)
    }

    /// Brings a note over as a new one, and returns its number. With looks it becomes one of the other kind, and is not
    /// a copy but the note itself. `None` when there is no such note.
    pub(crate) fn note(&mut self, note: &NoteRef, turns: Option<&NoteLooks>) -> Result<Option<(String, NodeId)>> {
        let from = &self.clip.from;
        let notes = self.notes.get_or_insert_with(|| {
            let part = |g: &Group| from.stories.iter().find(|s| s.blocks.iter().any(|b| b.id() == g.id));
            let with_part =
                |(n, g): (NoteRef, &Arc<Group>)| (n, (g.clone(), part(g).map(|s| s.part.clone()).unwrap_or_default()));
            from.all_notes().into_iter().map(with_part).collect()
        });
        let Some((g, part)) = notes.get(note).cloned() else { return Ok(None) };
        let kind = if turns.is_some() { note.kind.other() } else { note.kind };
        let id = match self.next_note.get(&kind) {
            Some(id) => *id,
            None => self.to.free_note(kind)?,
        };
        self.next_note.insert(kind, id.saturating_add(1));
        let new = self.to.add_note(kind, id, "<w:p/>")?;
        let kids = if turns.is_some() { g.kids.clone() } else { copies(&g.kids) };
        // What its links lead to is told by the part that it is in.
        let around = (std::mem::take(&mut self.links), replace(&mut self.near, new), replace(&mut self.part, part));
        let content = kids.iter().map(|b| self.fitted(b)).collect::<Result<String>>();
        (self.links, self.near, self.part) = around;
        let mut content = content?;
        if let Some(looks) = turns {
            let mut all = parse_fragment(&format!("<x>{content}</x>"))?;
            restyled(&mut all, note.kind, looks);
            content = all.kids.iter().map(node_xml).collect();
        }
        if let (Some(empty), false) = (self.to.kids_of(new)?.first(), content.is_empty()) {
            self.to.insert_xml(*empty, false, &content)?;
            self.to.remove(*empty)?;
        }
        Ok(Some((id.to_string(), new)))
    }

    /// The style to use here for one of there, brought over if there is none.
    fn style(&mut self, id: &str) -> Result<String> {
        if let Some(s) = self.styles.get(id) {
            return Ok(s.clone());
        }
        let key = format!("style:{id}");
        let theirs = self.clip.from.styles.get(&key);
        let name = |e: &El| e.get("w:name").and_then(El::val).map(str::to_lowercase);
        let wanted = theirs.as_ref().and_then(name);
        let ours = self.here.styles.get(&key);
        // The same style may go by another id, since those can depend on the language.
        let alike = |k: &str| -> Option<String> {
            let e = self.here.styles.get(k).filter(|e| e.name == "w:style" && name(e) == wanted)?;
            e.attr("w:styleId").map(str::to_string)
        };
        let known = match (&theirs, ours) {
            (None, _) => Some(id.to_string()),
            (Some(_), Some(o)) if name(&o) == wanted => Some(id.to_string()),
            _ if wanted.is_some() => self.here.styles.keys().find_map(alike),
            _ => None,
        };
        if let Some(k) = known {
            self.styles.insert(id.into(), k.clone());
            return Ok(k);
        }
        let mut new = theirs.expect("checked above");
        let mut free = id.to_string();
        while self.here.styles.get(&format!("style:{free}")).is_some() {
            free.push('0');
        }
        self.styles.insert(id.into(), free.clone());
        new.set("w:styleId", &free);
        new.unset("w:default");
        self.depth += 1;
        for k in ["w:basedOn", "w:next", "w:link"] {
            let Some(v) = new.get(k).and_then(El::val).map(str::to_string) else { continue };
            if self.depth > MAX_CHAIN && !self.styles.contains_key(&v) {
                new.kids.retain(|n| !matches!(n, Node::El(e) if e.name == k));
                continue;
            }
            let v = self.style(&v)?;
            new.get_mut(k).expect("found just now").set("w:val", v);
        }
        self.depth -= 1;
        self.fit(&mut new)?;
        self.to.define("styles", &format!("style:{free}"), Some(&new.to_string()))?;
        Ok(free)
    }

    /// The list to use here for one of there. Copies within a document go on counting in the same one.
    fn list(&mut self, id: &str) -> Result<String> {
        if let Some(l) = self.lists.get(id) {
            return Ok(l.clone());
        }
        let find = |s: &Snapshot, id: &str| -> Option<(El, El)> {
            let num = s.numbering.get(&format!("num:{id}"))?;
            let kind = num.get("w:abstractNumId")?.val()?.to_string();
            Some((num, s.numbering.get(&format!("abstractNum:{kind}"))?))
        };
        let theirs = find(&self.clip.from, id);
        let Some((mut num, mut kind)) = theirs.filter(|t| find(&self.here, id).as_ref() != Some(t)) else {
            self.lists.insert(id.into(), id.into());
            return Ok(id.into());
        };
        // The same list may be here from an earlier time, under another number. Two lists that only
        // look alike must not become one, so each is taken once.
        let bare = |(num, kind): &(El, El)| {
            let (mut num, mut kind) = (num.clone(), kind.clone());
            num.unset("w:numId");
            num.kids.retain(|k| !matches!(k, Node::El(e) if e.name == "w:abstractNumId"));
            kind.unset("w:abstractNumId");
            (num, kind)
        };
        let mut fitted = kind.clone();
        self.fit(&mut fitted)?;
        let wanted = bare(&(num.clone(), fitted));
        let known =
            self.here.numbering.keys().filter_map(|k| k.strip_prefix("num:")).find(|n| {
                !self.lists.values().any(|l| l == n) && find(&self.here, n).is_some_and(|o| bare(&o) == wanted)
            });
        if let Some(n) = known.map(str::to_string) {
            self.lists.insert(id.into(), n.clone());
            return Ok(n);
        }
        let taken = self.lists.len() as i64;
        let free = |prefix: &str| (free_number(self.here.numbering.keys(), prefix) + taken).to_string();
        let (new, new_kind) = (free("num:"), free("abstractNum:"));
        self.lists.insert(id.into(), new.clone());
        kind.set("w:abstractNumId", &new_kind);
        num.set("w:numId", &new);
        num.get_mut("w:abstractNumId").expect("found just now").set("w:val", &new_kind);
        self.fit(&mut kind)?;
        self.to.define("numbering", &format!("abstractNum:{new_kind}"), Some(&kind.to_string()))?;
        self.to.define("numbering", &format!("num:{new}"), Some(&num.to_string()))?;
        Ok(new)
    }

    /// The id here for a link of there, with what it leads to.
    fn link(&mut self, id: &str) -> Result<Option<String>> {
        if let Some(l) = self.links.get(id) {
            return Ok(l.clone());
        }
        let into = self.to.part_of(self.near).unwrap_or_default();
        let new = match self.clip.from.rel(&self.part, id).cloned() {
            Some(rel) if rel.external && self.here.rel(&into, id) == Some(&rel) => Some(id.to_string()),
            // An address is followed when the user presses it. Other programs may ask for anything else on
            // their own, which would tell a stranger who opens this document.
            Some(rel) if rel.external && rel.kind == "hyperlink" => {
                Some(self.to.link_part(self.near, &rel.kind, &rel.target, true)?)
            }
            Some(rel) if rel.external => None,
            // Headers belong to the pages of a document and not to a piece of its text.
            Some(rel) if matches!(rel.kind.as_str(), "header" | "footer") => {
                let same = self.here.rel(&into, id) == Some(&rel)
                    && self.here.story(&rel.target).map(|s| &s.blocks)
                        == self.clip.from.story(&rel.target).map(|s| &s.blocks);
                same.then(|| id.to_string())
            }
            Some(rel) if self.clip.package.get(&rel.target).is_some() => {
                let name = self.to.adopt(&self.clip.package, &rel.target, &mut self.parts)?;
                Some(self.to.link_part(self.near, &rel.kind, &name, false)?)
            }
            _ => None,
        };
        self.links.insert(id.into(), new.clone());
        Ok(new)
    }
}
