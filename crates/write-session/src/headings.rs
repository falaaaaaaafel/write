//! The headings of the text, and work on a chapter: a heading with all that is below it.
use crate::{Error, Session, format::put_on, sections};
use std::{collections::HashMap, ops::Range, sync::Arc};
use write_doc::{
    Editor, Moved, ParaChange, Pos, Selection, StyleDraft, between_fields,
    format::{Formats, Merge},
    model::*,
    stands_alone,
    table::{CellRange, Grid},
};
use write_layout::Layout;

/// How many levels headings can have.
const LEVELS: usize = 9;

#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub para: NodeId,
    /// Zero for the headings that all others are below.
    pub level: usize,
    pub number: String,
    pub text: String,
    /// The page that it is on, from zero.
    pub page: usize,
    /// The blocks of the body that are its chapter. There are none for a heading in a content control, as only
    /// the control can move.
    blocks: Range<usize>,
}

impl Heading {
    /// Whether its chapter can move or go as a whole.
    pub fn moves(&self) -> bool {
        !self.blocks.is_empty()
    }
}

/// Where a new heading goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    /// Above a chapter, on the same level.
    Before,
    /// After all of a chapter, on the same level.
    After,
    /// At the end of a chapter, one level below its heading.
    Below,
}

/// The headings, and what they were read from.
pub(crate) type Headings = (Arc<Layout>, Arc<Vec<Heading>>);

fn style_name(level: usize) -> String {
    format!("heading {}", level + 1)
}

/// The style for headings of a level, which the document gets when it has none.
fn heading_style(e: &mut Editor, f: &Formats, level: usize) -> write_doc::Result<Arc<str>> {
    let name = style_name(level);
    match f.named(&name) {
        Some(s) => Ok(s.id.clone()),
        None => StyleDraft::usual(f, &name).map_or_else(|| Ok(f.default_style().clone()), |d| e.keep_style(&d)),
    }
}

/// What becomes of a paragraph that goes a level up or down.
enum Turn {
    Heading(usize),
    Item,
}

impl Session {
    /// All headings of the text, in their order. Those in tables and text boxes are none, as in Word.
    pub fn headings(&self) -> Arc<Vec<Heading>> {
        if let Some((layout, found)) = &*self.outline.borrow()
            && Arc::ptr_eq(layout, self.layout())
        {
            return found.clone();
        }
        let found = Arc::new(self.find_headings());
        *self.outline.borrow_mut() = Some((self.layout().clone(), found.clone()));
        found
    }

    fn find_headings(&self) -> Vec<Heading> {
        // A paragraph, the block of the body that it is in, and whether it is that block.
        fn walk<'a>(blocks: &'a [Block], at: Option<usize>, f: &mut impl FnMut(&'a Arc<Para>, usize, bool)) {
            for (n, b) in blocks.iter().enumerate() {
                match b {
                    Block::Para(p) => f(p, at.unwrap_or(n), at.is_none()),
                    Block::Group(g) if g.kind == GroupKind::Wrap => walk(&g.kids, at.or(Some(n)), f),
                    _ => {}
                }
            }
        }
        let (layout, body) = (self.layout(), self.snapshot().body());
        let mut out: Vec<Heading> = Vec::new();
        walk(&body.blocks, None, &mut |p, block, own| {
            let Some(level) = layout.shown(p.id).and_then(|b| b.format.outline) else { return };
            let text = p.plain().replace(['\t', '\n'], " ").trim().to_string();
            if !text.is_empty() {
                let blocks = block..block + usize::from(own);
                let page = layout.page_of(p.id).unwrap_or(0);
                out.push(Heading { para: p.id, level, number: String::new(), text, page, blocks });
            }
        });
        if out.is_empty() {
            return out;
        }
        let labels = layout.formats.labels(body);
        let last = self.last_block();
        for n in 0..out.len() {
            if let Some(l) = labels.get(&out[n].para).filter(|l| !l.bullet) {
                out[n].number = l.text.trim().into();
            }
            if out[n].moves() {
                let next = out[n + 1..].iter().find(|h| h.level <= out[n].level);
                out[n].blocks.end = next.map_or(last, |h| h.blocks.start);
            }
        }
        out
    }

    /// The end of the text in the body, which its setup comes after.
    fn last_block(&self) -> usize {
        let all = &self.snapshot().body().blocks;
        all.len() - usize::from(matches!(all.last(), Some(Block::Section(_))))
    }

    /// The heading that the caret is below, or in.
    pub fn heading_here(&self) -> Option<usize> {
        self.heading_before(self.selection().head.para)
    }

    /// The last heading up to a paragraph of the body, and with it.
    fn heading_before(&self, para: NodeId) -> Option<usize> {
        let all = self.headings();
        let mut next = 0;
        let here = |p: &Arc<Para>| {
            next += usize::from(all.get(next).is_some_and(|h| h.para == p.id));
            (p.id == para).then_some(())
        };
        self.snapshot().body().find_para(here)?;
        next.checked_sub(1)
    }

    /// Puts the caret into a heading.
    pub fn go_to_heading(&mut self, n: usize) -> Result<(), Error> {
        let Some(para) = self.headings().get(n).map(|h| h.para) else { return Ok(()) };
        self.leave_margin()?;
        self.select(Pos { para, at: 0 }, Pos { para, at: 0 });
        Ok(())
    }

    /// The end of these blocks for a caret. A cell that is merged with the one above it has no place for one.
    fn last_place(&self, blocks: &[Block]) -> Option<Pos> {
        blocks.iter().rev().find_map(|b| {
            let mut last = None;
            b.each_para(&mut |p| last = self.layout().shown(p.id).map(|_| Pos { para: p.id, at: p.len() }).or(last));
            last
        })
    }

    /// Selects a heading with all that is below it.
    pub fn select_chapter(&mut self, n: usize) -> Result<(), Error> {
        self.leave_margin()?;
        let all = self.headings();
        let Some(h) = all.get(n) else { return Ok(()) };
        let blocks = &self.snapshot().body().blocks;
        let last = self.last_place(&blocks[h.blocks.clone()]);
        let to = match blocks.get(h.blocks.end) {
            Some(Block::Para(p)) if h.moves() => Pos { para: p.id, at: 0 },
            _ => last.unwrap_or(Pos { para: h.para, at: self.snapshot().para(h.para).map_or(0, |p| p.len()) }),
        };
        self.select(Pos { para: h.para, at: 0 }, to);
        Ok(())
    }

    /// Moves a chapter before another heading, or to the end of the text.
    pub fn move_chapter(&mut self, n: usize, before: Option<usize>) -> Result<(), Error> {
        let all = self.headings();
        let Some(h) = all.get(n).filter(|h| h.moves()) else { return Ok(()) };
        let to = before.and_then(|b| all.get(b)).map_or(self.last_block(), |h| h.blocks.start);
        if self.goes_on_inside(h) {
            return Err(Error::HalfField);
        }
        self.move_part(h.blocks.clone(), to)
    }

    /// Where a chapter goes to pass the one before it, or after it, that is below the same heading: before
    /// another heading, or to the end of the text.
    pub fn beside_next(&self, n: usize, down: bool) -> Option<Option<usize>> {
        let all = self.headings();
        let h = all.get(n).filter(|h| h.moves())?;
        let beside = |i: usize| all[i].level == h.level;
        let after = |n: usize| (n + 1..all.len()).find(|i| all[*i].level <= h.level);
        match down {
            true => after(n).filter(|i| beside(*i)).map(after),
            false => (0..n).rev().find(|i| all[*i].level <= h.level).filter(|i| beside(*i)).map(Some),
        }
    }

    /// How many of these places are below each heading, up to the next one.
    pub fn found_below(&self, hits: &[(Pos, Pos)]) -> Vec<usize> {
        let all = self.headings();
        let mut out = vec![0; all.len()];
        let mut found: HashMap<NodeId, usize> = HashMap::new();
        hits.iter().for_each(|h| *found.entry(h.0.para).or_default() += 1);
        let mut next = 0;
        self.snapshot().body().blocks.iter().for_each(|b| {
            b.each_para(&mut |p| {
                next += usize::from(all.get(next).is_some_and(|h| h.para == p.id));
                if let (Some(n), Some(count)) = (next.checked_sub(1), found.get(&p.id)) {
                    out[n] += count;
                }
            })
        });
        out
    }

    fn move_part(&mut self, part: Range<usize>, to: usize) -> Result<(), Error> {
        if (part.start..=part.end).contains(&to) {
            return Ok(());
        }
        let mut whole = true;
        self.dress_near(|e, selection| {
            let mut moved = Vec::new();
            whole = e.move_blocks(part, to, &mut moved)?;
            *selection = Moved::selection(&moved, *selection);
            Ok(())
        })?;
        if whole { Ok(()) } else { Err(Error::HalfField) }
    }

    /// Whether the end of a chapter is in a content control that also has the next heading.
    fn goes_on_inside(&self, h: &Heading) -> bool {
        let Some(next @ Block::Group(_)) = self.snapshot().body().blocks.get(h.blocks.end) else { return false };
        let all = self.headings();
        let begins = |p: &Arc<Para>| (!p.is_empty()).then(|| all.iter().any(|h| h.para == p.id));
        next.find_para(&mut |p| begins(p)) == Some(false)
    }

    /// Deletes a heading with all that is below it.
    pub fn delete_chapter(&mut self, n: usize) -> Result<(), Error> {
        self.leave_margin()?;
        let all = self.headings();
        let Some(h) = all.get(n).filter(|h| h.moves()) else { return Ok(()) };
        if self.goes_on_inside(h) {
            return Err(Error::HalfField);
        }
        let snap = self.snapshot().clone();
        let blocks = &snap.body().blocks;
        let part = h.blocks.clone();
        // The caret goes to what follows, or else to what is left before.
        let gone = blocks[part.clone()].iter().any(|b| {
            b.find_para(&mut |p| [self.selection.head.para, self.selection.anchor.para].contains(&p.id).then_some(()))
                .is_some()
        });
        let next = blocks[part.end..].iter().find_map(|b| b.find_para(&mut |p| Some(Pos { para: p.id, at: 0 })));
        let before = self.last_place(&blocks[..part.start]);
        let mut whole = true;
        self.dress_near(|e, selection| {
            whole = e.remove_blocks(part)?;
            if let Some(at) = next.or(before).filter(|_| gone && whole) {
                *selection = Selection { anchor: at, head: at };
            }
            Ok(())
        })?;
        if whole { Ok(()) } else { Err(Error::HalfField) }
    }

    /// A heading and those that are below it.
    fn chapter(&self, n: usize) -> Vec<(NodeId, usize)> {
        let all = self.headings();
        let Some(h) = all.get(n) else { return vec![] };
        let below = all[n + 1..].iter().take_while(|b| b.level > h.level);
        std::iter::once(h).chain(below).map(|h| (h.para, h.level)).collect()
    }

    /// Whether there is a level for a heading, and for all that are below it, on that side.
    pub fn can_level(&self, n: usize, deeper: bool) -> bool {
        let levels = self.chapter(n);
        match deeper {
            true => levels.iter().map(|h| h.1).max().is_some_and(|l| l + 1 < LEVELS),
            false => levels.first().is_some_and(|h| h.1 > 0),
        }
    }

    /// Moves a heading and those that are below it one level down, or else up.
    pub fn level_chapter(&mut self, n: usize, deeper: bool) -> Result<(), Error> {
        if !self.can_level(n, deeper) {
            return Ok(());
        }
        let to = |l: usize| if deeper { l + 1 } else { l - 1 };
        let turns = self.chapter(n).into_iter().map(|(id, l)| (id, Turn::Heading(to(l)))).collect();
        self.turn(turns, deeper)
    }

    /// Moves the selected paragraphs one level down, or else up: headings and items of lists. Other text
    /// becomes a heading like the last one before it, or one below that, unless there is a heading among it.
    pub fn level_paras(&mut self, deeper: bool) -> Result<(), Error> {
        let parts = self.parts();
        let Some(first) = parts.first().map(|p| p.para.id) else { return Ok(()) };
        let before = self.heading_before(first).map(|n| self.headings()[n].level);
        let outline = |id| self.layout().shown(id).and_then(|b| b.format.outline);
        let headings = parts.iter().any(|p| outline(p.para.id).is_some());
        let turn = |id: NodeId| {
            let shown = self.layout().shown(id);
            let l = match shown.map(|b| (b.format.outline, b.format.list)) {
                Some((Some(l), _)) if deeper => l + 1,
                Some((Some(l), _)) => l.checked_sub(1)?,
                _ if headings => return None,
                Some((None, Some(_))) => return Some(Turn::Item),
                _ => before.map_or(0, |l| if deeper { l + 1 } else { l }),
            };
            (l < LEVELS).then_some(Turn::Heading(l))
        };
        let turns = parts.iter().filter_map(|p| Some((p.para.id, turn(p.para.id)?))).collect();
        self.turn(turns, deeper)
    }

    fn turn(&mut self, turns: Vec<(NodeId, Turn)>, deeper: bool) -> Result<(), Error> {
        let formats = self.layout().formats.clone();
        let part = |id| self.snapshot().para(id).map(|p| self.part(p, 0..p.len()));
        let turns: Vec<_> = turns.into_iter().filter_map(|(id, t)| Some((part(id)?, t))).collect();
        if turns.is_empty() {
            return Ok(());
        }
        self.dress(|e| {
            let mut known: HashMap<usize, Arc<str>> = HashMap::new();
            for (p, turn) in turns {
                let Turn::Heading(level) = turn else {
                    let now = &p.para.props;
                    let new = formats.change_para(&p.style, p.cell.as_deref(), now, &ParaChange::Deeper(deeper));
                    e.set_props(p.para.id, &new)?;
                    continue;
                };
                let id = match known.get(&level) {
                    Some(id) => id.clone(),
                    None => heading_style(e, &formats, level)?,
                };
                put_on(e, &formats, &[p], &id)?;
                known.insert(level, id);
            }
            Ok(())
        })
    }

    /// Adds an empty heading beside a chapter and puts the caret there.
    pub fn add_heading(&mut self, n: usize, beside: Beside) -> Result<(), Error> {
        self.leave_margin()?;
        let all = self.headings();
        let Some(h) = all.get(n).filter(|h| h.moves()) else { return Ok(()) };
        let formats = self.layout().formats.clone();
        let snap = self.snapshot().clone();
        let blocks = &snap.body().blocks;
        let own = snap.para(h.para).map(|p| formats.style_of(&p.props)).filter(|_| beside != Beside::Below);
        // One of the same kind, unless the level was set by hand.
        let own = own.filter(|s| formats.para(&sections::styled(s), None).outline == Some(h.level));
        let level = (h.level + usize::from(beside == Beside::Below)).min(LEVELS - 1);
        let last = blocks[h.blocks.clone()].iter().rev().find(|b| b.is_text()).map_or(h.para, Block::id);
        let end = snap.para(last).filter(|p| p.props.has("sectPr") && beside == Beside::Below).cloned();
        let place = match beside {
            Beside::Before => Some(Pos { para: h.para, at: 0 }),
            _ => self.last_place(&blocks[h.blocks.clone()]),
        };
        self.check_told(place.as_slice())?;
        self.dress_near(|e, selection| {
            let style = own.map_or_else(|| heading_style(e, &formats, level), Ok)?;
            let looks = sections::styled(&style);
            let xml = format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr></w:p>");
            let at = match (beside, end) {
                (Beside::Before, _) => e.insert_xml(h.para, false, &xml)?[0],
                // The new one is the end of the section then.
                (_, Some(p)) if !p.is_empty() => {
                    let new = e.split(Pos { para: p.id, at: p.len() })?;
                    e.restyle_mark(new.para, |_| Props::default())?;
                    sections::put_on(e, new, Some(looks))?.para
                }
                (_, Some(p)) => e.insert_xml(p.id, false, &xml)?[0],
                (_, None) => e.insert_xml(last, true, &xml)?[0],
            };
            let at = Pos { para: at, at: 0 };
            *selection = Selection { anchor: at, head: at };
            Ok(())
        })
    }

    /// Moves the selected paragraphs past the one that follows, or else past the one before. In a table those
    /// are rows.
    pub fn move_paras(&mut self, down: bool) -> Result<(), Error> {
        if let Some(range) = self.cells() {
            return self.move_rows(&range, down);
        }
        let snap = self.snapshot().clone();
        let Some((from, to)) = snap.ordered(self.selection) else { return Ok(()) };
        let Some(story) = snap.stories.iter().find(|s| s.para(from.para).is_some()) else { return Ok(()) };
        let mut blocks = story.blocks.as_slice();
        let (first, last) = loop {
            let holds = |id| blocks.iter().position(|b| b.find_para(&mut |p| (p.id == id).then_some(())).is_some());
            let (Some(a), Some(z)) = (holds(from.para), holds(to.para)) else { return Ok(()) };
            match &blocks[a] {
                Block::Group(g) if a == z && matches!(g.kind, GroupKind::Wrap | GroupKind::Note) => blocks = &g.kids,
                _ => break (a, z),
            }
        };
        // One that the selection only reaches the start of is none of them.
        let end = self.last_place(&blocks[first..last]);
        let last = match end.filter(|_| to.at == 0) {
            Some(end) => {
                let place = |p: Pos| if p == to { end } else { p };
                self.selection = Selection { anchor: place(self.selection.anchor), head: place(self.selection.head) };
                last - 1
            }
            None => last,
        };
        if !stands_alone(blocks, first..last + 1) {
            return Err(Error::HalfField);
        }
        let place = |n: usize| if down { last + 1 + n } else { first - 1 - n };
        let room = if down { blocks.len() - last - 1 } else { first };
        let free = |n: &usize| blocks[*n].is_text() && between_fields(blocks, n + usize::from(down));
        let Some(other) = (0..room).map(place).find(free) else { return Ok(()) };
        if std::ptr::eq(blocks, snap.body().blocks.as_slice()) {
            return self.move_part(first..last + 1, if down { other + 1 } else { other });
        }
        let ids = |r: Range<usize>| blocks[r].iter().map(Block::id);
        let order: Vec<NodeId> = match down {
            true => ids(last + 1..other + 1).chain(ids(first..last + 1)).collect(),
            false => ids(first..last + 1).chain(ids(other..first)).collect(),
        };
        self.dress(|e| e.arrange(&order))
    }

    fn move_rows(&mut self, range: &CellRange, down: bool) -> Result<(), Error> {
        let snap = self.snapshot().clone();
        let Some(table) = snap.table(range.table) else { return Ok(()) };
        let grid = Grid::of(table);
        let Range { start, end } = range.rows;
        if if down { end >= grid.rows.len() } else { start == 0 } {
            return Ok(());
        }
        let (top, middle, bottom) = if down { (start, end, end + 1) } else { (start - 1, start, end) };
        let shared = |r: usize| grid.rows.get(r).is_some_and(|r| r.cells.iter().any(|c| c.merge == Merge::Continue));
        if [top, middle, bottom].into_iter().any(shared) {
            return Err(Error::Merged);
        }
        let ids = |r: Range<usize>| grid.rows[r].iter().map(|r| r.group.id);
        let order: Vec<NodeId> = ids(middle..bottom).chain(ids(top..middle)).collect();
        self.dress(|e| e.arrange(&order))
    }
}
