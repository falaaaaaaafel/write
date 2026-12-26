//! Blocks set one below the other in a fixed width: the content of a cell, a header, a note or a
//! text box. It can be cut between any two lines that are allowed to part.
use crate::{
    engine::{Engine, Setting},
    line::{Line, ParaBox},
    object::{Full, TextBox},
    shape::PageValues,
    table::TableBox,
};
use std::sync::Arc;
use write_doc::{
    NoteKind, NoteRef,
    format::{Border, Edges, Merge, ParaFormat, Rgb},
    model::{Block, GroupKind, NodeId},
};

/// How much adding heights up can be wrong. A line that is a twentieth of a point too high does not fit (PG-14).
pub const LOST: f32 = 0.02;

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
    /// How much of the room above `y` belongs to it.
    pub space: f32,
    /// How the frame that it shares with the paragraph above goes on between them.
    pub above: Option<Joint>,
    /// Whether it shares its frame with the paragraph below.
    pub below: bool,
}

/// A line of text or a table row: the smallest thing that a cut leaves whole.
#[derive(Debug)]
pub struct Atom {
    pub part: usize,
    pub line: usize,
    pub top: f32,
    pub bottom: f32,
    /// How low there has to be room for it before a cut.
    pub need: f32,
    /// Whether a cut may come right before it.
    pub free: bool,
    pub notes: Vec<NoteRef>,
}

/// As wide as a page can be in Word.
const WIDEST: f32 = 1584.0;

/// The text of a shape, and the shape around it.
pub struct Filled {
    pub stack: Stack,
    /// The width that the lines have.
    pub width: f32,
    /// The size of the shape, which can depend on its text.
    pub size: (f32, f32),
}

impl Stack {
    /// How much width the longest line takes, with its indents.
    fn widest(&self) -> f32 {
        let all = self.parts.iter().flat_map(|p| match p {
            Part::Para(p) => {
                let (f, lines) = (&p.para.format, &p.para.lines);
                let first = |n: usize| if n == 0 { f.first } else { 0.0 };
                let words = |l: &crate::line::Line| l.pieces.iter().map(|p| p.width).sum::<f32>();
                lines.iter().enumerate().map(|(n, l)| f.left + first(n) + words(l) + f.right).collect()
            }
            Part::Row { table, .. } => vec![table.x + table.grid.last().unwrap_or(&0.0)],
        });
        all.fold(0.0, f32::max)
    }
    /// The last place from `from` to `end` where a cut is allowed. Before `from` nobody looks.
    pub(crate) fn back_to_free(&self, from: usize, mut end: usize) -> usize {
        while end > from && end < self.atoms.len() && !self.atoms[end].free {
            end -= 1;
        }
        end
    }
    /// Where everything before atom `to` ends.
    pub fn bottom(&self, to: usize) -> f32 {
        if to == self.atoms.len() { self.height } else { self.atoms[to - 1].bottom }
    }
}

/// SP-04: the space above or below a paragraph that leaves it to Word.
const AUTO: f32 = 14.0;

/// Space that a frame takes above the first and below the last line.
pub fn frame_space(b: Option<Border>) -> f32 {
    b.map_or(0.0, |b| b.space + b.thickness())
}

/// Whether something is drawn around or behind a paragraph.
fn framed(f: &ParaFormat) -> bool {
    let Edges { top, left, bottom, right } = f.borders;
    top.or(left).or(bottom).or(right).is_some() || f.shade.is_some()
}

/// What is between the text of two paragraphs that are drawn as one block with one frame (SP-12).
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    /// The background of the upper one, which goes on down to the line.
    pub shade: Option<Rgb>,
    /// From the upper text to the line.
    pub over: f32,
    /// The upper one tells which line there is.
    pub line: Option<Border>,
    /// From the line to the lower text.
    pub under: f32,
}

impl Joint {
    pub fn of(a: &ParaFormat, b: &ParaFormat) -> Option<Joint> {
        let Edges { top, left, bottom, right } = a.borders;
        let lined = top.or(left).or(bottom).or(right).is_some();
        // Lines between paragraphs can be all that there is.
        let ruled = a.between.is_some() && b.between.is_some();
        let joined = (ruled || framed(a) && (lined || b.shade.is_some()))
            && a.borders == b.borders
            && (a.left + a.first.min(0.0) - b.left - b.first.min(0.0)).abs() < 0.05
            && (a.right - b.right).abs() < 0.05;
        let space = |f: &ParaFormat| f.between.map_or(0.0, |b| b.space);
        joined.then(|| Joint {
            shade: a.shade,
            over: gap(Some(a), b, false) + space(b),
            line: a.between,
            under: space(a),
        })
    }

    pub fn height(&self) -> f32 {
        self.over + self.line.map_or(0.0, |l| l.thickness()) + self.under
    }
}

/// The room between the text of two paragraphs, with their frames. Without `a`, `b` comes after a table, or `first`.
pub fn space_between(a: Option<&ParaFormat>, b: &ParaFormat, first: bool) -> (f32, Option<Joint>) {
    let joint = a.and_then(|a| Joint::of(a, b));
    let apart = || gap(a, b, first) + a.map_or(0.0, |a| frame_space(a.borders.bottom)) + frame_space(b.borders.top);
    (joint.map_or_else(apart, |j| j.height()), joint)
}

/// The space between two paragraphs: the larger one counts (SP-01), which is the space after the first and
/// what the second has more than that. Paragraphs of one style can leave out their own part (SP-02).
fn gap(a: Option<&ParaFormat>, b: &ParaFormat, first: bool) -> f32 {
    let same_list = a.is_some_and(|a| a.list.is_some() && a.list.map(|l| l.0) == b.list.map(|l| l.0));
    let same_style = a.is_some_and(|a| a.style == b.style);
    let after = a.map_or(0.0, |a| after(a, same_list));
    let before = if b.before_auto && (first || same_list) { 0.0 } else { before(b) };
    let own = |f: &ParaFormat, space: f32| if f.contextual && same_style { 0.0 } else { space };
    a.map_or(0.0, |a| own(a, after)) + own(b, (before - after).max(0.0))
}

/// How much of the `space` above a paragraph is its own. What hangs from the paragraph hangs from above that.
pub fn own_space(f: &ParaFormat, space: f32) -> f32 {
    space.min(before(f))
}

pub fn before(f: &ParaFormat) -> f32 {
    if f.before_auto { AUTO } else { f.before }
}

/// The room below the text of a paragraph at the end of a column or a section. `next` comes after that.
pub fn below(f: &ParaFormat, next: Option<&ParaFormat>) -> f32 {
    let quiet = f.contextual && next.is_some_and(|n| n.style == f.style);
    frame_space(f.borders.bottom) + if quiet { 0.0 } else { after(f, false) }
}

fn after(a: &ParaFormat, same_list: bool) -> f32 {
    if a.after_auto { if same_list { 0.0 } else { AUTO } } else { a.after }
}

impl Engine {
    /// Sets the text in a shape that is `size` as far as the document tells.
    ///
    /// FL-18: a shape that fits its text is as high as that takes, whatever the document says. FL-20: when its lines
    /// do not wrap, it is also as wide as the longest one.
    pub(crate) fn text_in(&mut self, t: &TextBox, size: (f32, f32), values: &PageValues) -> Filled {
        self.label_aside(&t.blocks, &t.part);
        let at = Setting {
            part: &t.part,
            cell: None,
            hides_mark: false,
            own_mark: None,
            values,
            ink: t.ink,
            grid: None,
            modern: true,
        };
        let (fits, mut width) = (t.full == Full::Grow, t.width(size.0));
        if !t.wraps {
            // A little more, so that no line wraps for want of a rounding.
            let longest = self.stack(&t.blocks, WIDEST, &at).widest() + 0.05;
            width = if fits { longest } else { longest.max(width) };
        }
        let stack = self.stack(&t.blocks, width, &at);
        let around = |own: f32, inset: f32, part: f32| (own + inset) / part.max(0.1);
        let wide = if t.wraps { size.0 } else { around(width, t.inset.left + t.inset.right, t.area.w) };
        let high = around(stack.height, t.inset.top + t.inset.bottom, t.area.h);
        Filled { stack, width, size: if fits { (wide, high) } else { size } }
    }

    pub(crate) fn stack(&mut self, blocks: &[Block], width: f32, at: &Setting) -> Stack {
        self.stack_all(&[(blocks, *at)], width, false).0
    }

    /// Several texts one below the other, as if they were one. Tells also how many atoms there are up to the end of each.
    /// `loose` texts have automatic space above and below them, which others do not have (FN-15).
    pub(crate) fn stack_all(&mut self, texts: &[(&[Block], Setting)], width: f32, loose: bool) -> (Stack, Vec<usize>) {
        let mut s = Stack::default();
        let mut last: Option<Arc<ParaFormat>> = None;
        let mut y = match texts.first().and_then(|(blocks, _)| blocks.first()) {
            Some(Block::Para(p)) if loose && self.scene().formats.para(&p.props, None).before_auto => AUTO,
            _ => 0.0,
        };
        let mut ends = Vec::new();
        for (blocks, at) in texts {
            self.add_blocks(&mut s, blocks, width, at, &mut last, &mut y);
            ends.push(s.atoms.len());
        }
        if let Some(l) = last {
            y += if l.after_auto && !loose { 0.0 } else { after(&l, false) };
            y += frame_space(l.borders.bottom);
        }
        s.height = y;
        (s, ends)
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
                    // The empty paragraph that must follow a table inside a cell takes no room, and in some cells
                    // (TL-29) neither does any other at the end.
                    let after_table = i > 0 && matches!(&blocks[i - 1], Block::Group(g) if g.kind == GroupKind::Table);
                    let without_room = after_table && at.cell.is_some() || at.hides_mark;
                    if without_room && i + 1 == blocks.len() && p.shows_nothing() {
                        let flat = Arc::new(para.flat());
                        if !flat.lines.is_empty() {
                            let part = s.parts.len();
                            s.atoms.push(Atom {
                                part,
                                line: 0,
                                top: *y,
                                bottom: *y,
                                need: *y,
                                free: false,
                                notes: vec![],
                            });
                            s.parts.push(Part::Para(ParaPart {
                                para: flat,
                                y: *y,
                                space: 0.0,
                                above: None,
                                below: false,
                            }));
                        }
                        continue;
                    }
                    let f = para.format.clone();
                    let (space, joint) = space_between(last.as_deref(), &f, s.parts.is_empty());
                    if let (Some(_), Some(Part::Para(p))) = (joint, s.parts.last_mut()) {
                        p.below = true;
                    }
                    *y += space;
                    let kept = at.modern && last.as_ref().is_some_and(|p| p.keep_next);
                    s.atoms.extend(line_atoms(&para, s.parts.len(), *y, !kept, at.modern));
                    s.parts.push(Part::Para(ParaPart {
                        para: para.clone(),
                        y: *y,
                        space: own_space(&f, space),
                        above: joint,
                        below: false,
                    }));
                    *y += para.height;
                    *last = Some(f);
                }
                Block::Group(g) if g.kind == GroupKind::Table => {
                    let table = self.table(g, width, at, true);
                    *y += last.as_ref().map_or(0.0, |l| below(l, table.first()));
                    let headers = table.headers();
                    for (r, row) in table.rows.iter().enumerate() {
                        s.atoms.push(Atom {
                            part: s.parts.len(),
                            line: 0,
                            top: *y,
                            bottom: *y + row.height,
                            need: *y + row.height,
                            // Cells that cover several rows are only cut when there is no other way, and a header is
                            // not alone.
                            free: (r == 0 || r > headers) && row.cells.iter().all(|c| c.merge != Merge::Continue),
                            notes: row.notes(&row.start(), &row.end()),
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

impl Stack {
    /// Where the block with this name begins, with the room above it that belongs to it.
    pub fn top(&self, id: NodeId) -> Option<f32> {
        self.parts.iter().find_map(|p| match p {
            Part::Para(p) => (p.para.para.id == id).then_some(p.y - p.space),
            Part::Row { table, y, .. } => (table.id == id).then_some(*y),
        })
    }

    /// Moves the table with this name, and all that is below it, down.
    pub fn push_down(&mut self, table: NodeId, by: f32) {
        let own = |p: &Part| matches!(p, Part::Row { table: t, .. } if t.id == table);
        if let Some(first) = self.parts.iter().position(own) {
            self.shift(first, by);
        }
    }

    /// Gives the paragraph that is this part other lines, and moves all that is below it.
    pub fn set_again(&mut self, part: usize, para: ParaBox, modern: bool) {
        let Some(Part::Para(p)) = self.parts.get_mut(part) else { return };
        let more = para.height - p.para.height;
        let own = self.atoms.partition_point(|a| a.part < part)..self.atoms.partition_point(|a| a.part <= part);
        let free = self.atoms[own.clone()].first().is_none_or(|a| a.free);
        self.atoms.splice(own, line_atoms(&para, part, p.y, free, modern));
        p.para = Arc::new(para);
        self.shift(part + 1, more);
    }

    /// Moves everything from this part on down.
    fn shift(&mut self, first: usize, by: f32) {
        for p in &mut self.parts[first..] {
            let (Part::Para(ParaPart { y, .. }) | Part::Row { y, .. }) = p;
            *y += by;
        }
        for a in self.atoms.iter_mut().filter(|a| a.part >= first) {
            a.top += by;
            a.bottom += by;
            a.need += by;
        }
        self.height += by;
    }
}

/// The lines of the paragraph that is this part and begins at `y`. `free` tells whether a cut may come right before it.
fn line_atoms(para: &ParaBox, part: usize, y: f32, free: bool, modern: bool) -> Vec<Atom> {
    let (f, n) = (&para.format, para.lines.len());
    let atom = |(l, line): (usize, &Line)| {
        let bottom = y + line.top + line.height;
        // TL-15: two lines stay together on either side.
        let whole = f.keep_lines || (f.widow_control && modern && (l == 1 || l + 1 == n));
        Atom {
            part,
            line: l,
            top: y + line.top,
            bottom,
            // TL-16: a paragraph is not done without the space after it.
            need: if l + 1 == n { bottom + f.after } else { bottom },
            free: if l == 0 { free } else { !whole },
            notes: notes_on(para, l..l + 1),
        }
    };
    para.lines.iter().enumerate().map(atom).collect()
}

pub fn notes_on(p: &ParaBox, lines: std::ops::Range<usize>) -> Vec<NoteRef> {
    if p.shaped.notes.is_empty() || lines.is_empty() {
        return vec![];
    }
    // What takes no room may be on none of two lines, so a line has all from the end of the one above.
    let from = lines.start.checked_sub(1).map_or(0, |above| p.lines[above].chars.end);
    let to = p.lines[lines.end - 1].chars.end;
    let end = lines.end == p.lines.len();
    p.shaped
        .notes
        .iter()
        .filter(|(at, n)| n.kind == NoteKind::Foot && *at >= from && (*at < to || end))
        .map(|(_, n)| n.clone())
        .collect()
}
