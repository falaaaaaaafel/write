//! Writes indexes and tables of authorities in the form that Word gives them. Only the rows that are out of date are written anew.
use crate::{
    Editor, Error, Pos, Result, Snapshot, StyleDraft,
    authorities::AuthorityPlan,
    code::Code,
    contents::own_leader,
    edit::exchanged,
    field::Field,
    format::{Formats, leader_name},
    fresh::Moved,
    index::{IndexLine, IndexPlan},
    model::{Block, NodeId, Para, Props},
    page,
    refs::Refs,
    rich::Rich,
    rows::{Rows, around, keep, line, open_rows, warning},
    toc::apart,
    xml::El,
};
use std::{ops::Range, sync::Arc};

/// What a field lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Index,
    Authorities,
}

impl Kind {
    fn of(name: &str) -> Option<Kind> {
        match name {
            "INDEX" => Some(Kind::Index),
            "TOA" => Some(Kind::Authorities),
            _ => None,
        }
    }

    /// The name of the style for the rows of a level, with 0 for what stands above some of them.
    fn style(self, level: usize) -> String {
        match (self, level) {
            (Kind::Index, 0) => "index heading".into(),
            (Kind::Index, level) => format!("index {}", level.min(9)),
            (Kind::Authorities, 0) => "toa heading".into(),
            (Kind::Authorities, _) => "table of authorities".into(),
        }
    }

    fn level(self, formats: &Formats, p: &Para) -> Option<usize> {
        let name = formats.info(&formats.style_of(&p.props))?.name.to_lowercase();
        (0..=9).find(|l| self.style(*l) == name)
    }

    /// What it says without any rows, in the words of Word.
    fn nothing(self) -> &'static str {
        match self {
            Kind::Index => "No index entries found.",
            Kind::Authorities => "No table of authorities entries found.",
        }
    }
}

/// A row that is there now.
struct Row {
    para: NodeId,
    /// The level that its style is for.
    level: Option<usize>,
    text: Rich,
    /// What of [`TOLD`] all its letters have from their style, so that nothing tells them apart by it.
    usual: u8,
}

/// What of the look of letters makes a row another one.
const TOLD: [&str; 7] = ["b", "i", "caps", "smallCaps", "strike", "dstrike", "vertAlign"];

/// A letter of a row, what is told of its look, and whether it stands before the pages.
type Told = (char, u8, bool);

/// The letters of a row, with no more than one blank at a time. The pages come after so many of them.
fn told(text: &Rich, named: usize) -> Vec<Told> {
    let mut out: Vec<Told> = Vec::new();
    for (at, (c, look)) in text.letters().enumerate() {
        // Nobody sees how a blank looks.
        if c == ' ' || c == '\u{a0}' {
            if out.last().is_some_and(|l| l.0 != ' ') {
                out.push((' ', 0, true));
            }
            continue;
        }
        let told = TOLD.iter().enumerate().filter(|(_, k)| look.has(k));
        out.push((c, told.fold(0, |all, (n, _)| all | 1 << n), at < named));
    }
    while out.last().is_some_and(|l| l.0 == ' ') {
        out.pop();
    }
    out
}

fn letters(told: &[Told]) -> String {
    told.iter().map(|l| l.0).collect()
}

impl Row {
    fn read(kind: Kind, formats: &Formats, p: &Para, shown: Range<usize>) -> Option<Row> {
        let own = apart(formats, p);
        let mut text = Rich::default();
        for (at, c) in p.seen_in(shown) {
            text.push(c, &p.run_at(at).map(|r| own(&r.props)).unwrap_or_default());
        }
        let level = kind.level(formats, p);
        let style = formats.run(&formats.style_of(&p.props), None, &Props::default());
        let usual = u8::from(style.bold) | u8::from(style.italic) << 1;
        (!text.text().trim().is_empty()).then_some(Row { para: p.id, level, text, usual })
    }

    fn says(&self, line: &IndexLine) -> bool {
        let (own, wanted) = (told(&self.text, 0), told(&line.text, line.named));
        // What a writer made of a name by hand stays. How a page looks says something.
        let alike = |(a, b): (&Told, &Told)| {
            let looks = b.1 & !self.usual;
            a.0 == b.0 && (a.1 == looks || b.2 && a.1 & looks == looks)
        };
        self.level.is_none_or(|l| l == line.level.min(9))
            && own.len() == wanted.len()
            && own.iter().zip(&wanted).all(alike)
    }
}

/// The sections that rows with columns of their own stand between.
struct Frame {
    /// The paragraph above the rows that ends the section before them.
    above: Option<NodeId>,
    /// A paragraph of the section that the rows are in.
    inside: NodeId,
}

impl Frame {
    /// `None` when another section ends between the rows, whose setup would be lost with them.
    fn of(blocks: &[Block], rows: &[NodeId]) -> Option<Frame> {
        let ends = |b: &Block| b.find_para(&mut |p| p.props.has("sectPr").then_some(())).is_some();
        let bare = |b: &Block| matches!(b, Block::Para(p) if p.plain().trim().is_empty() && !p.has_drawing());
        let last = blocks.len() - 1;
        let sections: Vec<usize> = (1..last).filter(|n| ends(&blocks[*n])).collect();
        if !sections.iter().all(|n| bare(&blocks[*n])) {
            return None;
        }
        let at = |id: &NodeId| blocks.iter().position(|b| b.id() == *id);
        let (above, below) = match (rows.first().and_then(at), rows.last().and_then(at)) {
            (Some(a), Some(z)) => {
                let above = sections.iter().filter(|n| **n < a).count();
                (above, sections.iter().filter(|n| **n > z).count())
            }
            // The one below the rows is there for sure.
            _ => (sections.len().saturating_sub(1), sections.len().min(1)),
        };
        if above > 1 || below > 1 || above + below < sections.len() {
            return None;
        }
        let above = (above == 1).then(|| sections[0]);
        let inside = above.map_or(0, |n| n + 1);
        // The paragraph that the field begins in can end the section before the rows too.
        let inside = if last > 0 && inside == 0 && ends(&blocks[0]) { 1 } else { inside };
        Some(Frame { above: above.map(|n| blocks[n].id()), inside: blocks[inside].id() })
    }
}

/// What an index or a table of authorities needs to be as it should be.
pub(crate) struct Renewal {
    kind: Kind,
    field: Field<Pos>,
    rows: Vec<Row>,
    lines: Vec<IndexLine>,
    /// For each line the row that says it already.
    kept: Vec<Option<usize>>,
    /// The paragraph below which the rows come, unless they begin in that of the field.
    under: Option<NodeId>,
    inside: NodeId,
}

impl Kind {
    /// What it lists. `None` when it is about a part of the text that there is not.
    fn lines(self, refs: &Refs, code: &Code) -> Option<Vec<IndexLine>> {
        match self {
            Kind::Index => refs.index(&IndexPlan::read(code)?),
            Kind::Authorities => refs.authorities(&AuthorityPlan::read(code)?),
        }
    }

    /// Whether marks went between two states of a document that it had something from.
    fn had_more(self, was: &Snapshot, now: &Snapshot, formats: &Formats, code: &Code) -> bool {
        let is_mark = |f: &Field| f.name() == if self == Kind::Index { "XE" } else { "TA" };
        let marked = |p: &Arc<Para>| (p.has_fields() && p.fields().iter().any(is_mark)).then_some(());
        exchanged(was, now).0.iter().any(|b| b.find_para(&mut |p| marked(p)).is_some())
            && self.lines(&Refs::new(was, formats, &|_| None), code).is_some_and(|l| !l.is_empty())
    }
}

impl Renewal {
    /// `None` for one that is as it should be, or that has to stay as it is. With `whole` all rows are written anew.
    /// `was` tells what the document was like before it changed.
    pub fn of(refs: &Refs, snap: &Snapshot, n: usize, whole: bool, was: &dyn Fn() -> Arc<Snapshot>) -> Option<Renewal> {
        let kind = Kind::of(&refs.codes[n].name)?;
        let field = refs.fields()[n].clone();
        let blocks = open_rows(refs, snap, n)?;
        let head = field.range.start.para;
        let mut rows = Vec::new();
        for b in blocks {
            let Block::Para(p) = b else { continue };
            rows.extend(Row::read(kind, refs.formats, p, shown(&field, p)));
        }
        let ids: Vec<NodeId> = rows.iter().map(|r| r.para).collect();
        let Frame { above, inside } = Frame::of(blocks, &ids)?;
        let mut lines = kind.lines(refs, &refs.codes[n])?;
        // The name of a category can be there in another language, or as the writer calls it.
        if let (Kind::Authorities, Some(title), Some(row)) = (kind, lines.first_mut(), rows.first())
            && (title.level, row.level) == (0, Some(0))
            && row.text.text() != kind.nothing()
        {
            *title = IndexLine::plain(0, row.text.text().trim());
        }
        let first = ids.first() == Some(&head);
        // Rows of other programs can begin in the paragraph of the field. Word puts those of an index below that.
        let slot = kind == Kind::Authorities || first && rows[0].level.is_some();
        let under = (!slot).then(|| above.unwrap_or(head));
        let old: Vec<String> = rows.iter().map(|r| letters(&told(&r.text, 0))).collect();
        let new: Vec<String> = lines.iter().map(|l| letters(&told(&l.text, 0))).collect();
        let mut kept = match whole {
            true => vec![None; lines.len()],
            false => keep(&old, &new, first, |row, line| rows[row].says(&lines[line])),
        };
        let is_fresh = match lines.is_empty() {
            true if rows.len() == 1 && old[0] == kind.nothing() => true,
            // Without marks from the start, another program did not keep them. The rows are all that is left then.
            true => !whole && !rows.is_empty() && !kind.had_more(&was(), snap, refs.formats, &refs.codes[n]),
            false => kept.iter().flatten().count() == lines.len().max(rows.len()),
        };
        if first && !slot {
            kept.fill(None);
        }
        (!is_fresh).then_some(Renewal { kind, field, rows, lines, kept, under, inside })
    }

    /// The paragraphs that it begins and ends in.
    pub fn ends(&self) -> [NodeId; 2] {
        [self.field.range.start.para, self.field.range.end.para]
    }
}

/// The part of a paragraph that a field shows.
fn shown(f: &Field<Pos>, p: &Para) -> Range<usize> {
    let start = if p.id == f.range.start.para { f.result.start.at } else { 0 };
    let end = if p.id == f.range.end.para { f.result.end.at } else { p.len() };
    start..end
}

impl Snapshot {
    /// The paragraphs that a field shows something in, and the part of each that does.
    fn rows_of(&self, f: &Field<Pos>) -> Vec<(&Arc<Para>, Range<usize>)> {
        let blocks = around(&self.body().blocks, f.range.start.para, f.range.end.para).unwrap_or_default();
        let paras = blocks.iter().filter_map(|b| if let Block::Para(p) = b { Some(p) } else { None });
        paras.map(|p| (p, shown(f, p))).filter(|(p, r)| !p.plain_in(r.clone()).trim().is_empty()).collect()
    }

    /// Whether a section ends between the rows of an index, other than those that part its columns from the text.
    pub(crate) fn parts_rows(&self, f: &Field<Pos>) -> bool {
        let Some(blocks) = around(&self.body().blocks, f.range.start.para, f.range.end.para) else { return false };
        let rows: Vec<NodeId> = self.rows_of(f).into_iter().map(|(p, _)| p.id).collect();
        Frame::of(blocks, &rows).is_none()
    }

    /// The name of the category above the rows of a table of authorities, if there are any.
    pub(crate) fn title_of(&self, f: &Field<Pos>) -> Option<(NodeId, Range<usize>)> {
        let titled = AuthorityPlan::read(&f.parts())?.heading;
        let (p, range) = self.rows_of(f).into_iter().next().filter(|_| titled)?;
        (p.plain_in(range.clone()).trim() != Kind::Authorities.nothing()).then_some((p.id, range))
    }
}

impl Editor<'_> {
    /// Brings an index or a table of authorities up to date. `out` tells what was moved since it was read.
    pub(crate) fn renew(&mut self, formats: &Formats, l: &Renewal, out: &mut Vec<Moved>) -> Result<()> {
        let old: Vec<NodeId> = l.rows.iter().map(|r| r.para).collect();
        if l.lines.is_empty() {
            return self.write_no_rows(&l.field, &old, l.kind.nothing(), &warning(), out);
        }
        let snap = self.snapshot().clone();
        let leader = own_leader(&snap, l.ends().into_iter().take(1).chain(old.iter().copied())).unwrap_or(Some('.'));
        let edge = ((page::text_width(&snap, l.inside) * 20.0).round() as u32).saturating_sub(10);
        let mut stop = El::new("w:tab").with("w:val", "right");
        if let Some(name) = leader.and_then(leader_name) {
            stop = stop.with("w:leader", name);
        }
        let tabs = El::new("w:tabs").child(stop.with("w:pos", edge.to_string()));
        let mut styles: Vec<Option<Arc<str>>> = vec![None; 10];
        let mut new = Vec::new();
        for (n, one) in l.lines.iter().enumerate() {
            if l.kept[n].is_some() {
                new.push(String::new());
                continue;
            }
            let level = one.level.min(9);
            let style = match &styles[level] {
                Some(s) => s.clone(),
                None => styles[level].insert(self.row_style(formats, l.kind, level)?).clone(),
            };
            let mut props = El::new("w:pPr").child(El::new("w:pStyle").with("w:val", &style));
            // Word keeps the heading of a letter on the page of what is below it.
            if l.kind == Kind::Index && level == 0 {
                props = props.child(El::new("w:keepNext"));
            }
            let props = props.child(tabs.clone()).child(El::new("w:rPr").child(El::new("w:noProof")));
            let mut runs = Vec::new();
            for (said, look) in one.text.parts() {
                line(said, look, || vec![El::new("w:noProof")], &mut runs);
            }
            new.push(runs.into_iter().fold(El::new("w:p").child(props), El::child).to_string());
        }
        let is_row = |p: &Para| l.kind.level(formats, p).is_some();
        self.write_rows(&l.field, &Rows { old, new, kept: &l.kept, under: l.under }, &is_row, out)
    }

    /// The style for the rows of a level, which the document gets when it does not have that yet.
    fn row_style(&mut self, f: &Formats, kind: Kind, level: usize) -> Result<Arc<str>> {
        let name = kind.style(level);
        if let Some(s) = f.named(&name) {
            return Ok(s.id.clone());
        }
        let mut d = StyleDraft::usual(f, &name).ok_or_else(|| Error::Edit(format!("there is no style “{name}”")))?;
        // Each level stands further in, by as much as the letters are high, and so do its further lines.
        if level > 0 {
            let step = (d.look(f).1.size * 20.0).round() as usize;
            let indent = format!("<w:ind w:left=\"{}\" w:hanging=\"{step}\"/>", step * level);
            d.para = d.para.with("ind", Some(&indent));
        }
        self.keep_style(&d)
    }
}
