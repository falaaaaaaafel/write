//! Blocks set one below the other in a fixed width: the content of a cell, a header, a note or a
//! text box. It can be cut between any two lines that are allowed to part.
use crate::{
    engine::{Engine, Setting},
    line::ParaBox,
    shape::NoteRef,
    table::TableBox,
};
use std::sync::Arc;
use write_doc::{
    format::{Border, Edges, ParaFormat},
    model::{Block, GroupKind},
};

#[derive(Debug, Default)]
pub struct Stack {
    pub parts: Vec<Part>,
    pub atoms: Vec<Atom>,
    /// Height of everything, including the space after the last paragraph.
    pub height: f32,
}

#[derive(Debug)]
pub enum Part {
    Para(ParaPart),
    /// One row of a table inside.
    Row {
        table: Arc<TableBox>,
        row: usize,
        y: f32,
    },
}

/// A paragraph with its place among its neighbours.
#[derive(Clone, Debug)]
pub struct ParaPart {
    pub para: Arc<ParaBox>,
    /// Where the first line of `para` starts.
    pub y: f32,
    /// Whether it shares one frame and background with the paragraph above or below, and how far
    /// away the one above ends.
    pub above: Option<f32>,
    pub below: bool,
}

/// A line of text or a table row: the smallest thing that a cut leaves whole.
#[derive(Debug)]
pub struct Atom {
    pub part: usize,
    pub line: usize,
    pub top: f32,
    pub bottom: f32,
    /// Whether a cut may come right before it.
    pub free: bool,
    pub notes: Vec<NoteRef>,
}

impl Stack {
    /// As many atoms as fit into `height`, wherever that cuts, and at least one.
    pub fn fit_anyway(&self, from: usize, height: f32) -> usize {
        let Some(first) = self.atoms.get(from) else { return from };
        let n = self.atoms[from..].iter().take_while(|a| a.bottom - first.top <= height + 0.05).count();
        from + n.max(1)
    }
    /// The atom after the last one that fits into `height`, where a cut is allowed.
    pub fn fit(&self, from: usize, height: f32) -> usize {
        let Some(first) = self.atoms.get(from) else { return from };
        let mut end = from;
        while end < self.atoms.len() && self.atoms[end].bottom - first.top <= height + 0.05 {
            end += 1;
        }
        // Back to a place where a cut is allowed.
        while end > from && end < self.atoms.len() && !self.atoms[end].free {
            end -= 1;
        }
        end
    }
    /// Height from atom `from` up to but without atom `to`.
    pub fn span(&self, from: usize, to: usize) -> f32 {
        if from >= to {
            return 0.0;
        }
        let end = if to == self.atoms.len() { self.height } else { self.atoms[to - 1].bottom };
        let start = if from == 0 { 0.0 } else { self.atoms[from].top };
        end - start
    }
}

/// Space that a frame takes above the first and below the last line.
pub fn frame_space(b: Option<Border>) -> f32 {
    b.map_or(0.0, |b| b.space + b.width)
}

/// Whether something is drawn around or behind a paragraph.
pub fn framed(f: &ParaFormat) -> bool {
    let Edges { top, left, bottom, right } = f.borders;
    top.or(left).or(bottom).or(right).is_some() || f.shade.is_some()
}

/// Whether two paragraphs are drawn as one block with one frame (SP-12).
pub fn joined(a: &ParaFormat, b: &ParaFormat) -> bool {
    framed(a)
        && a.borders == b.borders
        && a.between == b.between
        && a.shade.is_some() == b.shade.is_some()
        && (a.left + a.first.min(0.0) - b.left - b.first.min(0.0)).abs() < 0.05
        && (a.right - b.right).abs() < 0.05
}

/// The space between two paragraphs: the larger one counts (SP-01), and paragraphs of one style
/// can ask for none (SP-02). Without `a`, `b` comes first.
pub fn gap(a: Option<&ParaFormat>, b: &ParaFormat) -> f32 {
    let same_list = a.is_some_and(|a| a.list.is_some() && a.list.map(|l| l.0) == b.list.map(|l| l.0));
    let same_style = a.is_some_and(|a| a.style == b.style);
    let after = a.map_or(0.0, |a| after(a, same_style, same_list));
    let before = if b.contextual && same_style {
        0.0
    } else if b.before_auto {
        // SP-04
        if a.is_none() || same_list { 0.0 } else { 14.0 }
    } else {
        b.before
    };
    after.max(before)
}

pub fn after(a: &ParaFormat, same_style: bool, same_list: bool) -> f32 {
    if a.contextual && same_style {
        0.0
    } else if a.after_auto {
        if same_list { 0.0 } else { 14.0 }
    } else {
        a.after
    }
}

impl Engine {
    pub(crate) fn stack(&mut self, blocks: &[Block], width: f32, at: &Setting) -> Stack {
        let mut s = Stack::default();
        let mut last: Option<Arc<ParaFormat>> = None;
        let mut y = 0.0;
        self.add_blocks(&mut s, blocks, width, at, &mut last, &mut y);
        if let Some(l) = last {
            y += if l.after_auto { 0.0 } else { l.after };
            y += frame_space(l.borders.bottom);
        }
        s.height = y;
        s
    }

    fn add_blocks(
        &mut self,
        s: &mut Stack,
        blocks: &[Block],
        width: f32,
        at: &Setting,
        last: &mut Option<Arc<ParaFormat>>,
        y: &mut f32,
    ) {
        for (i, b) in blocks.iter().enumerate() {
            match b {
                Block::Para(p) => {
                    let para = self.para_box(p, width, at);
                    // The empty paragraph that must follow a table inside a cell takes no room.
                    let after_table = i > 0 && matches!(&blocks[i - 1], Block::Group(g) if g.kind == GroupKind::Table);
                    if after_table && i + 1 == blocks.len() && p.is_empty() && at.cell.is_some() {
                        let flat = Arc::new(para.flat());
                        if !flat.lines.is_empty() {
                            let part = s.parts.len();
                            s.atoms.push(Atom { part, line: 0, top: *y, bottom: *y, free: false, notes: vec![] });
                            s.parts.push(Part::Para(ParaPart { para: flat, y: *y, above: None, below: false }));
                        }
                        continue;
                    }
                    let f = para.format.clone();
                    let space = gap(last.as_deref(), &f);
                    let join = last.as_ref().is_some_and(|l| joined(l, &f));
                    if join {
                        if let Some(Part::Para(p)) = s.parts.last_mut() {
                            p.below = true;
                        }
                        *y += space + frame_space(f.between);
                    } else {
                        *y += space
                            + last.as_ref().map_or(0.0, |l| frame_space(l.borders.bottom))
                            + frame_space(f.borders.top);
                    }
                    let n = para.lines.len();
                    for (l, line) in para.lines.iter().enumerate() {
                        // TL-15: two lines stay together on either side.
                        let whole = f.keep_lines || (f.widow_control && at.modern && (l == 1 || l + 1 == n));
                        let kept = last.as_ref().is_some_and(|p| p.keep_next);
                        s.atoms.push(Atom {
                            part: s.parts.len(),
                            line: l,
                            top: *y + line.top,
                            bottom: *y + line.top + line.height,
                            free: if l == 0 { !kept } else { !whole },
                            notes: notes_on(&para, l..l + 1),
                        });
                    }
                    s.parts.push(Part::Para(ParaPart {
                        para: para.clone(),
                        y: *y,
                        above: join.then_some(space),
                        below: false,
                    }));
                    *y += para.height;
                    *last = Some(f);
                }
                Block::Group(g) if g.kind == GroupKind::Table => {
                    let table = self.table(g, width, at, true);
                    *y += last.as_ref().map_or(0.0, |l| l.after + frame_space(l.borders.bottom));
                    for (r, row) in table.rows.iter().enumerate() {
                        s.atoms.push(Atom {
                            part: s.parts.len(),
                            line: 0,
                            top: *y,
                            bottom: *y + row.height,
                            free: true,
                            notes: row.notes(),
                        });
                        s.parts.push(Part::Row { table: table.clone(), row: r, y: *y });
                        *y += row.height;
                    }
                    *y += table.bottom_line();
                    *last = None;
                }
                Block::Group(g) => self.add_blocks(s, &g.kids, width, at, last, y),
                Block::Raw(_) | Block::Section(_) => {}
            }
        }
    }
}

pub fn notes_on(p: &ParaBox, lines: std::ops::Range<usize>) -> Vec<NoteRef> {
    if p.shaped.notes.is_empty() || lines.is_empty() {
        return vec![];
    }
    let (from, to) = (p.lines[lines.start].chars.start, p.lines[lines.end - 1].chars.end);
    let end = lines.end == p.lines.len();
    p.shaped
        .notes
        .iter()
        .filter(|(at, n)| !n.endnote && *at >= from && (*at < to || end))
        .map(|(_, n)| n.clone())
        .collect()
}
