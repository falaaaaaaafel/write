//! Headers and footers: what is in them stands one below the other, except frames and floating tables (HD-08).
use super::{Flow, Frame, Hole, Section, frame_of, place, placed_rows, room, table_anchor, with_gap};
use crate::{
    engine::Setting,
    object::{Anchor, From, Place, Rect, Wrap},
    page::{Area, Placed},
    shape::PageValues,
    stack::{ParaPart, Part, Stack},
    table::TableBox,
};
use std::sync::Arc;
use write_doc::{
    format::TableFloat,
    model::{Block, Group, GroupKind, NodeId},
};

/// A header or footer, set.
pub(super) struct Margin {
    stack: Stack,
    /// Where it begins on the page.
    y: f32,
    apart: Vec<Apart>,
}

/// What stands apart from the text around it.
struct Apart {
    id: NodeId,
    rect: Rect,
    anchor: Anchor,
    what: What,
}

enum What {
    Frame(Stack),
    Table(Arc<TableBox>),
}

/// Something to set apart, before it is known where it hangs.
enum Loose {
    Frame(Box<Frame>, Vec<Block>),
    Table(Arc<Group>, TableFloat),
}

impl Apart {
    /// Whether it is a frame beside the text of the header itself, such as a page number.
    fn beside(&self) -> bool {
        self.anchor.y.from == From::Paragraph && matches!(self.what, What::Frame(_))
    }
}

impl Margin {
    fn bottom(&self) -> f32 {
        self.y + self.stack.height
    }
}

impl Flow<'_> {
    pub(super) fn header(&mut self, part: &str, sec: &Section, values: &PageValues) -> Option<Margin> {
        self.margin(part, sec, values, |_| sec.header)
    }

    pub(super) fn footer(&mut self, part: &str, sec: &Section, values: &PageValues) -> Option<Margin> {
        self.margin(part, sec, values, |height| sec.size.1 - sec.footer - height)
    }

    fn margin(&mut self, part: &str, sec: &Section, values: &PageValues, y: impl Fn(f32) -> f32) -> Option<Margin> {
        let snap = self.scene.snap.clone();
        let story = snap.story(part)?;
        let at = Setting {
            part,
            cell: None,
            hides_mark: false,
            own_mark: None,
            values,
            ink: None,
            grid: None,
            modern: self.scene.formats.mode >= 15,
        };
        let body = sec.body();
        let (mut kept, mut loose) = (Vec::new(), Vec::new());
        self.part_loose(&story.blocks, &mut kept, &mut loose);
        let mut stack = self.e.stack(&kept, body.w, &at);
        let mut apart = Vec::new();
        // How far frames have moved the table that comes after so many blocks.
        let mut pushed = (0, 0.0);
        for (before, what) in loose {
            // It hangs from the paragraph that follows it.
            let next = kept.get(before);
            if pushed.0 != before {
                pushed = (before, 0.0);
            }
            let from = next.and_then(|b| stack.top(b.id())).unwrap_or(stack.height) - pushed.1;
            let (id, anchor, size, what) = match what {
                Loose::Frame(frame, blocks) => {
                    let (inner, size) = self.framed(&blocks, &frame, body.w, &at);
                    // Text goes beside a frame, but a table goes below it.
                    if frame.anchor.y.from == From::Paragraph
                        && let Some(Block::Group(table)) = next
                    {
                        let low = place(&frame.anchor, size, 0.0, (body.x, body.w), sec).bottom();
                        stack.push_down(table.id, (low - pushed.1).max(0.0));
                        pushed.1 = pushed.1.max(low);
                    }
                    (blocks[0].id(), frame.anchor, size, What::Frame(inner))
                }
                Loose::Table(g, float) => {
                    let table = self.e.table(&g, body.w, &at, true);
                    (g.id, table_anchor(&float), (table.width(), table.height()), What::Table(table))
                }
            };
            apart.push((from, size, id, anchor, what));
        }
        if at.modern {
            let top = y(stack.height);
            self.go_around(&mut stack, top, sec, &at);
        }
        let y = y(stack.height);
        let apart = apart.into_iter().map(|(from, size, id, anchor, what)| {
            let rect = place(&anchor, size, y + from, (body.x, body.w), sec);
            Apart { id, rect, anchor, what }
        });
        Some(Margin { y, apart: apart.collect(), stack })
    }

    /// HD-12: sets the text of a header or footer that begins at `top` around what floats in it. Before Word 2013 it
    /// goes on behind that.
    fn go_around(&mut self, stack: &mut Stack, top: f32, sec: &Section, at: &Setting) {
        let body = sec.body();
        let rules = self.e.rules(body.w, at);
        let mut holes: Vec<Hole> = Vec::new();
        // How much further down everything is that comes after such text.
        let mut down = 0.0;
        for part in &mut stack.parts {
            let p = match part {
                Part::Row { y, .. } => {
                    *y += down;
                    continue;
                }
                Part::Para(p) => p,
            };
            p.y += down;
            holes.extend(self.holes_of(p, (body.x, top), sec, at.values));
            let y = top + p.y;
            if !holes.iter().any(|h| h.rect.bottom() > y && h.rect.y < y + p.para.height) {
                continue;
            }
            let around = p.para.around(rules, 0, &mut |from, h| room(&holes, (body.x, body.w), y, from, h));
            down += around.height - p.para.height;
            p.para = Arc::new(around);
        }
        stack.height += down;
    }

    /// What text has to go around because it hangs from the paragraph.
    fn holes_of(&mut self, p: &ParaPart, corner: (f32, f32), sec: &Section, values: &PageValues) -> Vec<Hole> {
        let mut holes = Vec::new();
        for (n, (at, d)) in p.para.shaped.anchors.iter().enumerate() {
            if let Place::Anchor(a) = &d.place
                && a.wrap != Wrap::None
            {
                let rect = self.hung(p, (*at, d, a), corner, sec, values);
                holes.push(Hole { rect: with_gap(rect, &a.gap), wrap: a.wrap, owner: (p.para.para.id, n) });
            }
        }
        holes
    }

    /// Takes frames and floating tables out of the blocks of a header, with the number of blocks that stay before
    /// each of them.
    fn part_loose(&self, blocks: &[Block], kept: &mut Vec<Block>, loose: &mut Vec<(usize, Loose)>) {
        for b in blocks {
            match b {
                Block::Para(p) if let Some(frame) = frame_of(p) => match loose.last_mut() {
                    Some((n, Loose::Frame(f, all))) if *n == kept.len() && **f == frame => all.push(b.clone()),
                    _ => loose.push((kept.len(), Loose::Frame(Box::new(frame), vec![b.clone()]))),
                },
                Block::Group(g) if g.kind != GroupKind::Table => self.part_loose(&g.kids, kept, loose),
                Block::Group(g) if let Some(float) = &self.scene.formats.table(g).float => {
                    loose.push((kept.len(), Loose::Table(g.clone(), float.clone())));
                }
                _ => kept.push(b.clone()),
            }
        }
    }

    /// HD-04: a tall header pushes the text down. What floats in it leaves a hole in the text.
    pub(super) fn below_header(
        &mut self,
        h: &Margin,
        sec: &Section,
        values: &PageValues,
        body: &mut Rect,
        holes: &mut Vec<Hole>,
    ) {
        if !sec.fixed.0 && h.bottom() > body.y {
            body.h -= h.bottom() - body.y;
            body.y = h.bottom();
        }
        self.margin_holes(h, sec, values, holes);
    }

    /// What text has to go around in a header or footer, which is where it is drawn.
    fn margin_holes(&mut self, m: &Margin, sec: &Section, values: &PageValues, holes: &mut Vec<Hole>) {
        for part in &m.stack.parts {
            if let Part::Para(p) = part {
                holes.extend(self.holes_of(p, (sec.body().x, m.y), sec, values));
            }
        }
        for a in &m.apart {
            if a.anchor.wrap != Wrap::None && !a.beside() {
                holes.push(Hole { rect: with_gap(a.rect, &a.anchor.gap), wrap: a.anchor.wrap, owner: (a.id, 0) });
            }
        }
    }

    /// HD-04: a tall footer ends the text higher, and what floats in it leaves a hole too.
    pub(super) fn above_footer(
        &mut self,
        f: &Margin,
        sec: &Section,
        values: &PageValues,
        body: &mut Rect,
        holes: &mut Vec<Hole>,
    ) {
        if !sec.fixed.1 {
            body.h = body.h.min(f.y - body.y);
        }
        self.margin_holes(f, sec, values, holes);
    }

    pub(super) fn margin_out(&mut self, m: &Margin, area: Area, sec: &Section, out: &mut Vec<Placed>) {
        self.stack_items(&m.stack, 0..m.stack.atoms.len(), sec.body().x, m.y, area.into(), out);
        for a in &m.apart {
            match &a.what {
                What::Frame(s) => self.stack_items(s, 0..s.atoms.len(), a.rect.x, a.rect.y, area.into(), out),
                What::Table(t) => {
                    let rows = placed_rows(t, 0..t.rows.len(), a.rect.y);
                    self.rows_out(t, &rows, a.rect.x - t.x, area.into(), out);
                }
            }
        }
    }
}
