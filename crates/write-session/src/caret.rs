//! The caret: where it can stand, and where it goes.
use crate::{Error, Session};
use std::{ops::Range, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;
use write_doc::{NoteKind, Pos, Selection, model::*};
use write_layout::{Area, Caret, LineAt, line::ParaBox};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    LineStart,
    LineEnd,
    ParaUp,
    ParaDown,
    Start,
    End,
}

/// What a click takes hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Char,
    Word,
    Sentence,
    Line,
    Para,
    /// Parts of a table.
    Cell,
    Row,
    Column,
    Table,
}

/// A place for the caret, with the places in the text that come down to the same.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stop {
    at: usize,
    from: usize,
}

/// The places in a paragraph where the caret can stand: between two characters as a reader sees
/// them, and not inside what does not show, such as the code of a field.
pub(crate) struct Stops(Vec<Stop>);

impl Stops {
    fn new(p: &Para, shown: &ParaBox) -> Stops {
        let mut parts: Vec<Range<usize>> = Vec::new();
        for c in shown.shaped.clusters.iter().skip(shown.shaped.label).filter(|c| c.len > 0) {
            let (a, z) = (c.at as usize, c.at as usize + usize::from(c.len));
            match parts.last_mut() {
                Some(l) if l.end == a => l.end = z,
                _ => parts.push(a..z),
            }
        }
        let len = p.len();
        // Links and fields begin and end somewhere in what does not show. Outside of them is best.
        let mut depth = vec![0i32; len + 1];
        for (at, r) in p.spans() {
            depth[at + 1] = r.obj.as_ref().map_or(0, Obj::nests);
        }
        for i in 1..=len {
            depth[i] += depth[i - 1];
        }
        let between = |from: usize, to: usize| {
            let least = depth[from..=to].iter().min().copied().unwrap_or(0);
            let mut ways = (from..=to).filter(|i| depth[*i] == least);
            // What stands at the end of a paragraph, such as a comment, belongs to the text before it.
            let at = if to == len { ways.next_back() } else { ways.next() };
            Stop { at: at.unwrap_or(from), from }
        };
        let chars: Vec<char> = p.text.chars().collect();
        let mut out = vec![between(0, parts.first().map_or(len, |r| r.start))];
        for (i, r) in parts.iter().enumerate() {
            let text: String = chars[r.clone()].iter().collect();
            let mut at = r.start;
            for g in text.graphemes(true) {
                at += g.chars().count();
                if at < r.end {
                    out.push(Stop { at, from: at });
                }
            }
            out.push(between(r.end, parts.get(i + 1).map_or(len, |n| n.start)));
        }
        // Nobody writes in front of the number of a note, or into the mark that somebody chose for one.
        let (head, marks) = (p.note_head(), p.note_marks());
        out.retain(|s| s.at >= head && !marks.iter().any(|m| m.start < s.at && s.at < m.end));
        match out.first_mut() {
            Some(s) if s.from <= head => s.from = 0,
            _ => out.insert(0, Stop { at: head, from: 0 }),
        }
        Stops(out)
    }
    fn index(&self, at: usize) -> usize {
        self.0.partition_point(|s| s.from <= at).saturating_sub(1)
    }
    /// The place for the caret that comes down to `at`.
    pub(crate) fn snap(&self, at: usize) -> usize {
        self.0[self.index(at)].at
    }
    fn before(&self, at: usize) -> Option<usize> {
        self.index(at).checked_sub(1).map(|i| self.0[i].at)
    }
    fn after(&self, at: usize) -> Option<usize> {
        self.0.get(self.index(at) + 1).map(|s| s.at)
    }
    pub(crate) fn first(&self) -> usize {
        self.0[0].at
    }
    pub(crate) fn last(&self) -> usize {
        self.0[self.0.len() - 1].at
    }
}

/// A paragraph with what is needed to move around in it.
pub(crate) struct Around {
    pub para: Arc<Para>,
    pub shown: Arc<ParaBox>,
    pub stops: Stops,
}

impl Around {
    pub(crate) fn new(para: Arc<Para>, shown: Arc<ParaBox>) -> Around {
        let stops = Stops::new(&para, &shown);
        Around { para, shown, stops }
    }
    fn at(&self, at: usize) -> Pos {
        Pos { para: self.para.id, at }
    }
    fn first(&self) -> Pos {
        self.at(self.stops.first())
    }
    fn last(&self) -> Pos {
        self.at(self.stops.last())
    }

    /// The text that shows, and where each of its characters is.
    fn text(&self) -> (String, Vec<usize>) {
        let chars: Vec<char> = self.para.text.chars().collect();
        let mut out = (String::new(), Vec::new());
        for c in self.shown.shaped.clusters.iter().skip(self.shown.shaped.label) {
            let from = c.at as usize;
            for (i, c) in chars.iter().enumerate().skip(from).take(usize::from(c.len)) {
                out.0.push(*c);
                out.1.push(i);
            }
        }
        out
    }

    /// Splits the text into words with the space around them, or into sentences.
    pub(crate) fn pieces(&self, unit: Unit) -> Vec<(Range<usize>, bool)> {
        let (text, places) = self.text();
        let end = self.stops.last();
        let mut out: Vec<(Range<usize>, bool)> = Vec::new();
        let mut n = 0;
        let mut signs = false;
        let list: Vec<&str> = if unit == Unit::Sentence {
            text.split_sentence_bounds().collect()
        } else {
            text.split_word_bounds().collect()
        };
        for t in list {
            let from = self.stops.snap(places[n]);
            n += t.chars().count();
            let to = places.get(n).map_or(end, |p| self.stops.snap(*p));
            let space = unit != Unit::Sentence && t.chars().all(char::is_whitespace);
            let sign = unit != Unit::Sentence && !space && !t.chars().any(char::is_alphanumeric);
            match out.last_mut() {
                // Several signs in a row, such as dots, are one.
                Some(l) if sign && signs => l.0.end = to,
                _ => out.push((from..to, space)),
            }
            signs = sign;
        }
        out
    }
}

/// How far beside its text a paragraph of a table still counts as being above or below a place.
const BESIDE: f32 = 8.0;

/// How far a place across the page is from the text of a line.
fn beside(l: &LineAt, x: f32) -> f32 {
    (l.x - x).max(x - l.x - l.width).max(0.0)
}

/// What is selected, for a picture of the pages.
#[derive(Clone, Debug, Default)]
pub struct Marked {
    /// Characters by paragraph, as in [`Session::selected`], but without what is in the cells below.
    pub text: IdMap<Range<u32>>,
    /// The cells that are selected as a whole.
    pub cells: IdMap<()>,
}

fn ranges(paras: Vec<(Arc<Para>, Range<usize>)>) -> IdMap<Range<u32>> {
    paras.into_iter().map(|(p, r)| (p.id, r.start as u32..r.end as u32)).collect()
}

impl Session {
    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Whether something is selected.
    pub fn any_selected(&self) -> bool {
        !self.selection.is_caret()
    }

    /// Whether the caret is at the end of a full line and not at the start of the next, which is the
    /// same place in the text.
    pub fn ends_line(&self) -> bool {
        self.at_end
    }

    /// Whether text begins to run the other way there.
    pub(crate) fn turns(&self, at: Pos) -> bool {
        self.layout.turns(at.para, at.at, self.near)
    }

    pub fn caret(&self) -> Option<Caret> {
        let Pos { para, at } = self.selection.head;
        self.layout.caret(para, at, self.at_end, self.near)
    }

    /// What is selected in each paragraph. One character more than there are stands for its end.
    pub fn selected(&self) -> IdMap<Range<u32>> {
        ranges(self.snapshot().chosen(self.selection).paras)
    }

    /// What is selected, the way it shows.
    pub fn marked(&self) -> Marked {
        let all = self.snapshot().chosen(self.selection);
        let mut text = ranges(all.paras);
        for p in all.cells.iter().flat_map(|c| c.paras()) {
            text.remove(&p.id);
        }
        Marked { text, cells: all.cells.iter().map(|c| (c.id, ())).collect() }
    }

    /// The paragraphs that the caret can go through from here: the whole text, or one note.
    pub(crate) fn flow(&self, id: NodeId) -> Vec<Arc<Para>> {
        for story in &self.snapshot().stories {
            if story.para(id).is_none() {
                continue;
            }
            for b in &story.blocks {
                if let Block::Group(g) = b
                    && g.kind == GroupKind::Note
                {
                    let mut paras = Vec::new();
                    b.each_para(&mut |p| paras.push(p.clone()));
                    if paras.iter().any(|p| p.id == id) {
                        return paras;
                    }
                }
            }
            return story.paras().into_iter().cloned().collect();
        }
        Vec::new()
    }

    pub(crate) fn around(&self, id: NodeId) -> Option<Around> {
        let para = self.snapshot().para(id)?.clone();
        Some(Around::new(para, self.layout.shown_near(id, self.near)?.clone()))
    }

    /// The next paragraph that shows, or the one before.
    pub(crate) fn neighbour(&self, id: NodeId, after: bool) -> Option<Arc<Para>> {
        let flow = self.flow(id);
        let i = flow.iter().position(|p| p.id == id)?;
        let shows = |p: &&Arc<Para>| self.layout.shown(p.id).is_some();
        if after { flow[i + 1..].iter().find(shows).cloned() } else { flow[..i].iter().rev().find(shows).cloned() }
    }

    /// The place for the caret that comes down to this one.
    pub(crate) fn snap(&self, pos: Pos) -> Pos {
        self.around(pos.para).map_or(pos, |a| a.at(a.stops.snap(pos.at)))
    }

    /// Whether nothing that shows comes before `pos` in its paragraph, and whether nothing comes after.
    pub(crate) fn edges(&self, pos: Pos) -> (bool, bool) {
        self.around(pos.para).map_or((pos.at == 0, true), |a| {
            let at = a.stops.snap(pos.at);
            (at == a.stops.first(), at == a.stops.last())
        })
    }

    /// Moves the caret. With `extend` the text it passes is selected.
    pub fn go(&mut self, motion: Motion, extend: bool) {
        self.doc.break_typing();
        let here = self.selection.head;
        if !extend
            && self.any_selected()
            && matches!(motion, Motion::Left | Motion::Right)
            && let Some((from, to)) = self.snapshot().ordered(self.selection)
        {
            let at = if self.pointed(motion) == Motion::Left { from } else { to };
            return self.stand(at, at, false);
        }
        if !extend {
            self.let_go();
        }
        let (goal, near, end) = (self.goal, self.near, self.at_end);
        let Some((to, at_end)) = self.target(motion) else { return };
        self.stand(if extend { self.selection.anchor } else { to }, to, at_end);
        if matches!(motion, Motion::Up | Motion::Down) {
            self.goal = goal.or_else(|| self.layout.caret(here.para, here.at, end, near).map(|c| c.x));
        }
    }

    /// Selects from `anchor` to `head`.
    pub(crate) fn stand(&mut self, anchor: Pos, head: Pos, at_end: bool) {
        // With nothing to see between them, nothing is selected.
        let first = if anchor.at < head.at { anchor } else { head };
        let same = anchor != head
            && anchor.para == head.para
            && self.snap(anchor) == self.snap(head)
            && !(anchor.at.abs_diff(head.at) == 1 && self.floats(first));
        let anchor = if same { head } else { anchor };
        self.selection = Selection { anchor, head };
        self.writing = false;
        self.at_end = at_end;
        self.goal = None;
        self.pending = None;
        if let Some(c) = self.caret() {
            self.near = c.page;
        }
    }

    /// Where a motion leads from the caret, and whether it is at the end of a wrapped line there.
    pub(crate) fn target(&self, motion: Motion) -> Option<(Pos, bool)> {
        self.toward(self.pointed(motion))
    }

    /// Like [`Self::target`], but left always goes back in the text and right goes on.
    pub(crate) fn toward(&self, motion: Motion) -> Option<(Pos, bool)> {
        let here = self.selection.head;
        let a = self.around(here.para)?;
        let at = a.stops.snap(here.at);
        let beside = |after: bool| {
            let n = self.around(self.neighbour(here.para, after)?.id)?;
            Some(if after { n.first() } else { n.last() })
        };
        let next = |p: Option<Pos>| p.map(|p| (p, false));
        // The caret stays with what it went past, and at the very start it is where the line begins.
        let past = |p: Option<Pos>| p.map(|p| (p, self.turns(p)));
        match motion {
            Motion::Left => next(a.stops.before(at).map(|i| a.at(i)).or_else(|| beside(false))),
            Motion::Right => past(a.stops.after(at).map(|i| a.at(i)).or_else(|| beside(true))),
            Motion::WordLeft => {
                let words = a.pieces(Unit::Word);
                let to = words.iter().rev().filter(|w| !w.1).map(|w| w.0.start).find(|s| *s < at);
                let to = to.or((at > a.stops.first()).then(|| a.stops.first()));
                next(to.map(|i| a.at(i)).or_else(|| beside(false)))
            }
            Motion::WordRight => {
                let words = a.pieces(Unit::Word);
                let to = words.iter().filter(|w| !w.1).map(|w| w.0.start).find(|s| *s > at);
                let to = to.or((at < a.stops.last()).then(|| a.stops.last()));
                past(to.map(|i| a.at(i)).or_else(|| beside(true)))
            }
            Motion::LineStart | Motion::LineEnd => {
                let n = a.shown.line_of(at as u32, self.at_end);
                match line_edge(&a, n, motion == Motion::LineEnd) {
                    (to, false) if n == 0 && motion == Motion::LineStart => past(Some(to)),
                    edge => Some(edge),
                }
            }
            Motion::ParaUp if at > a.stops.first() => Some((a.first(), false)),
            Motion::ParaUp => {
                let n = self.around(self.neighbour(here.para, false)?.id)?;
                Some((n.first(), false))
            }
            Motion::ParaDown => next(beside(true).or(Some(a.last()))),
            Motion::Start | Motion::End => {
                let flow = self.flow(here.para);
                let shows = |p: &&Arc<Para>| self.layout.shown(p.id).is_some();
                let p = if motion == Motion::Start { flow.iter().find(shows) } else { flow.iter().rev().find(shows) };
                let n = self.around(p?.id)?;
                if motion == Motion::Start { past(Some(n.first())) } else { next(Some(n.last())) }
            }
            Motion::Up | Motion::Down => self.vertical(&a, at, motion == Motion::Down),
        }
    }

    /// The line above or below. Between paragraphs of plain text that is the next one, wherever it
    /// went. In a table it is what lies there on the page.
    fn vertical(&self, a: &Around, at: usize, down: bool) -> Option<(Pos, bool)> {
        let goal = self.goal.or_else(|| self.layout.caret(a.para.id, at, self.at_end, self.near).map(|c| c.x))?;
        let lines = self.layout.lines(a.para.id, self.near);
        let n = a.shown.line_of(at as u32, self.at_end);
        let i = lines.iter().position(|l| l.line == n)?;
        let here = lines[i];
        let within = if down { lines.get(i + 1) } else { i.checked_sub(1).map(|i| &lines[i]) };
        if let Some(l) = within {
            return self.on_line(a, l, &here, goal);
        }
        let land = |id: NodeId| {
            let n = self.around(id)?;
            let lines = self.layout.lines(id, self.near);
            let l = if down { lines.first() } else { lines.last() }?;
            self.on_line(&n, l, &here, goal)
        };
        let next = self.neighbour(a.para.id, down)?;
        let (mine, other) = (self.table_with(a.para.id), self.table_with(next.id));
        let Some(table) = mine.clone().or(other) else { return land(next.id) };
        let mut inside: Vec<Arc<Para>> = Vec::new();
        Block::Group(table).each_para(&mut |p| inside.push(p.clone()));
        let mut best: Option<(LineAt, NodeId)> = None;
        for p in &inside {
            for l in self.layout.lines(p.id, self.near) {
                let past = match (mine.is_some(), down) {
                    (false, _) => true,
                    (_, true) => (l.page, l.top) >= (here.page, here.top + here.height - 1.0),
                    (_, false) => (l.page, l.top + l.height) <= (here.page, here.top + 1.0),
                };
                if !past || beside(&l, goal) > BESIDE {
                    continue;
                }
                let nearer = best.is_none_or(|(b, _)| {
                    // Two cells of a row can both be close enough when their text nearly touches the line between.
                    let level = l.page == b.page && l.top < b.top + b.height && b.top < l.top + l.height;
                    let (one, other) = (beside(&l, goal), beside(&b, goal));
                    if level && one != other {
                        return one < other;
                    }
                    if down { (l.page, l.top) < (b.page, b.top) } else { (l.page, l.top) > (b.page, b.top) }
                });
                if nearer {
                    best = Some((l, p.id));
                }
            }
        }
        if let Some((l, id)) = best {
            return self.on_line(&self.around(id)?, &l, &here, goal);
        }
        if mine.is_none() {
            return land(next.id);
        }
        let edge = if down { inside.last() } else { inside.first() }?;
        land(self.neighbour(edge.id, down)?.id)
    }

    fn on_line(&self, a: &Around, l: &LineAt, from: &LineAt, goal: f32) -> Option<(Pos, bool)> {
        // In another column the caret keeps its distance from the edge of the text.
        let same = beside(l, goal) <= BESIDE;
        let x = if same { goal - l.x } else { goal - from.x };
        let (at, end) = a.shown.hit(l.line, x);
        Some(settle(a, l.line, at as usize, end))
    }

    /// The outermost table around a paragraph.
    fn table_with(&self, id: NodeId) -> Option<Arc<Group>> {
        fn find(blocks: &[Block], id: NodeId) -> Option<Arc<Group>> {
            blocks.iter().find_map(|b| {
                let Block::Group(g) = b else { return None };
                let mut inside = false;
                b.each_para(&mut |p| inside |= p.id == id);
                if !inside {
                    None
                } else if g.kind == GroupKind::Table {
                    Some(g.clone())
                } else {
                    find(&g.kids, id)
                }
            })
        }
        self.snapshot().stories.iter().find_map(|s| find(&s.blocks, id))
    }

    /// Selects from `anchor` to `head`, or as near to them as the caret can stand.
    pub fn select(&mut self, anchor: Pos, head: Pos) {
        self.select_to(anchor, head, false);
    }

    /// The same, and with `at_end` the caret is at the end of a full line there.
    pub fn select_to(&mut self, anchor: Pos, head: Pos, at_end: bool) {
        self.doc.break_typing();
        let (anchor, head) = (self.snap(anchor), self.snap(head));
        self.stand(anchor, head, at_end);
    }

    pub fn select_all(&mut self) {
        self.doc.break_typing();
        let here = self.selection.head.para;
        let flow = self.flow(here);
        if let (Some(a), Some(z)) = (flow.first(), flow.last()) {
            let (anchor, head) = (Pos { para: a.id, at: a.note_head() }, Pos { para: z.id, at: z.len() });
            self.stand(anchor, head, false);
            // Letters that are hidden are a part of it, or nobody could ever show them again.
            self.selection = Selection { anchor, head };
        }
    }

    /// The parts of a page that are being written on.
    pub(crate) fn areas(&self) -> &'static [Area] {
        match self.margin() {
            Some(m) if m.footer => &[Area::Footer],
            Some(_) => &[Area::Header],
            None => &[Area::Body, Area::Note],
        }
    }

    /// Where in the text a point on a page is, or in the header or footer that is being written.
    pub(crate) fn under(&self, page: usize, x: f32, y: f32) -> Option<(Pos, bool)> {
        let page = self.margin().map_or(page, |m| m.page);
        let (id, at, end) = self.layout.hit(page, x, y, self.areas())?;
        let a = self.around(id)?;
        let line = a.shown.line_of(at as u32, end);
        Some(settle(&a, line, at, end))
    }

    /// The same for the other end of a selection that begins at `anchor`. That stays in the text, or in the one note
    /// that it is in, wherever the mouse is.
    fn under_from(&self, anchor: Pos, page: usize, x: f32, y: f32) -> Option<(Pos, bool)> {
        if self.margin().is_some() {
            return self.under(page, x, y);
        }
        let note = self.snapshot().note_with(anchor.para);
        // Endnotes are laid out like the text that they follow.
        let area = if note.as_ref().is_some_and(|n| n.kind == NoteKind::Foot) { Area::Note } else { Area::Body };
        let hit = self.layout.hit(page, x, y, &[area]).filter(|h| self.snapshot().note_with(h.0) == note);
        if let Some((id, at, end)) = hit {
            let a = self.around(id)?;
            return Some(settle(&a, a.shown.line_of(at as u32, end), at, end));
        }
        let Some(note) = note else {
            // In an endnote, which follows the text: what is above it goes on to its end.
            let above = |p: &&Arc<Para>| {
                self.layout.caret(p.id, p.len(), true, page).is_some_and(|c| (c.page, c.top) < (page, y))
            };
            let last = self.snapshot().body().paras().into_iter().rev().find(above)?;
            return Some((self.snap(Pos { para: last.id, at: last.len() }), true));
        };
        let paras = self.snapshot().note(&note)?.paras();
        let (first, last) = (paras.first()?, paras.last()?);
        let c = self.layout.caret(anchor.para, anchor.at, false, page)?;
        let above = (page, y) < (c.page, c.top);
        Some((
            self.snap(if above { Pos { para: first.id, at: 0 } } else { Pos { para: last.id, at: last.len() } }),
            false,
        ))
    }

    /// The word, line or paragraph around a place.
    fn unit(&self, pos: Pos, at_end: bool, unit: Unit) -> (Pos, Pos) {
        let Some(a) = self.around(pos.para) else { return (pos, pos) };
        match unit {
            Unit::Char => (pos, pos),
            Unit::Word | Unit::Sentence => {
                let all = a.pieces(unit);
                let one = all.iter().find(|w| w.0.contains(&pos.at)).or(all.last());
                one.map_or((pos, pos), |(r, _)| (a.at(r.start), a.at(r.end)))
            }
            Unit::Cell | Unit::Row | Unit::Column | Unit::Table => {
                self.cells_around(Selection::caret(pos), unit).unwrap_or_else(|| self.unit(pos, at_end, Unit::Line))
            }
            Unit::Line => {
                let n = a.shown.line_of(pos.at as u32, at_end);
                (line_edge(&a, n, false).0, line_edge(&a, n, true).0)
            }
            Unit::Para => {
                // The end of the paragraph is part of it, except at the end of a cell or the text.
                let start = Pos { para: pos.para, at: a.para.own_start() };
                let next = self.neighbour(pos.para, true).filter(|n| self.beside(pos.para, n.id));
                (start, next.map_or(Pos { at: a.para.len(), ..start }, |n| Pos { para: n.id, at: 0 }))
            }
        }
    }

    /// The word that the caret is in the middle of.
    pub(crate) fn word_around(&self) -> Option<Range<usize>> {
        let head = self.selection.head;
        let a = self.around(head.para)?;
        // What does not show, such as the end of a bookmark, may stand between the word and the caret.
        let at = a.stops.snap(head.at);
        // A word ends where a link or the mark of a note does: what is typed there looks like neither.
        let marks = a.para.note_marks().into_iter().flat_map(|m| [m.start, m.end]);
        let link = |r: &Run| r.obj.as_ref().is_some_and(|o| o.kind != ObjKind::InRun && o.name() == "w:hyperlink");
        let links = a.para.spans().filter(|(_, r)| link(r)).flat_map(|(s, _)| [s, s + 1]);
        if marks.chain(links).any(|edge| a.stops.snap(edge) == at) {
            return None;
        }
        a.pieces(Unit::Word).into_iter().find(|(r, space)| !space && r.start < at && at < r.end).map(|w| w.0)
    }

    /// Whether two paragraphs that follow each other are in the same cell, or both in the text.
    pub(crate) fn beside(&self, a: NodeId, b: NodeId) -> bool {
        fn holder(blocks: &[Block], id: NodeId, own: NodeId) -> Option<NodeId> {
            blocks.iter().find_map(|k| match k {
                Block::Para(p) => (p.id == id).then_some(own),
                Block::Group(g) => holder(&g.kids, id, if g.kind == GroupKind::Wrap { own } else { g.id }),
                _ => None,
            })
        }
        let find = |id| self.snapshot().stories.iter().find_map(|s| holder(&s.blocks, id, NodeId::NONE));
        find(a) == find(b)
    }

    /// A press of the mouse at a point on a page. With `extend` the selection grows to there. Two
    /// quick ones lead into a header or footer, and back into the text.
    pub fn press(&mut self, page: usize, x: f32, y: f32, unit: Unit, extend: bool) -> Result<(), Error> {
        self.doc.break_typing();
        self.grab = None;
        if !extend && let Some(at) = self.picture_under(page, x, y) {
            self.near = page;
            self.take_picture(at);
            return Ok(());
        }
        let twice = unit == Unit::Word;
        let mut unit = unit;
        match (self.margin(), self.margin_at(page, y)) {
            _ if extend => {}
            (None, Some(footer)) if twice => {
                self.enter_margin(page, footer)?;
                unit = Unit::Char;
            }
            (Some(m), Some(footer)) if (m.page, m.footer) != (page, footer) => {
                self.enter_margin(page, footer)?;
                unit = Unit::Char;
            }
            (Some(_), None) if twice => {
                self.leave_margin()?;
                unit = Unit::Char;
            }
            // The text waits until the header is done with.
            (Some(_), None) => return Ok(()),
            _ => {}
        }
        // A column is taken from above the table.
        let column = self.table_spot(page, x, y, 0.0).filter(|_| unit == Unit::Column);
        let Some((pos, end)) = self.under(page, x, column.map_or(y, |c| y.max(c.rect.y + 1.0))) else {
            return Ok(());
        };
        // A selection in a header stays in that one, wherever the mouse is.
        if !extend || self.margin().is_none() {
            self.near = page;
        }
        if extend {
            let anchor = self.selection.anchor;
            self.grab = Some((unit, (anchor, anchor)));
            self.drag(page, x, y);
            return Ok(());
        }
        let (a, z) = self.unit(pos, end, unit);
        self.grab = Some((unit, (a, z)));
        self.stand(a, z, end && unit == Unit::Char);
        Ok(())
    }

    /// Whether a point is above the text of a page, below it, or neither.
    pub fn margin_at(&self, page: usize, y: f32) -> Option<bool> {
        let body = self.layout.pages.get(page)?.body;
        (y < body.y || y > body.bottom()).then_some(y > body.bottom())
    }

    /// The mouse moved on with its button held down.
    pub fn drag(&mut self, page: usize, x: f32, y: f32) {
        let Some((unit, first)) = self.grab else { return };
        // Columns stay among themselves, however far from the table the mouse is.
        let (x, y) = if unit == Unit::Column { self.nearest_inside(first.0, page, x, y) } else { (x, y) };
        let Some((pos, end)) = self.under_from(first.0, page, x, y) else { return };
        let here = self.unit(pos, end, unit);
        let after =
            self.snapshot().ordered(Selection { anchor: first.0, head: pos }).is_some_and(|(a, _)| a == first.0);
        let (anchor, head) = if after { (first.0, here.1) } else { (first.1, here.0) };
        self.stand(anchor, head, end && unit == Unit::Char);
    }

    /// Whether a point on a page is on the selected text.
    pub fn over_selection(&self, page: usize, x: f32, y: f32) -> bool {
        let marked = self.marked();
        let mut cells = self.layout.pages.get(page).into_iter().flat_map(|p| p.cells(self.areas()));
        cells.any(|c| c.rect.contains(x, y) && marked.cells.contains_key(&c.id()))
            || marked.text.into_iter().any(|(id, r)| {
                let places = self.layout.cover(id, r.start as usize..r.end as usize);
                places.iter().any(|(p, r)| *p == page && r.contains(x, y))
            })
    }

    /// Whether a point on a page is on selected text that can be taken from there, and not on cells.
    pub fn over_selected_text(&self, page: usize, x: f32, y: f32) -> bool {
        let Some((at, _)) = self.under(page, x, y).filter(|_| self.any_selected()) else { return false };
        let marked = self.marked();
        let range = marked.text.get(&at.para).filter(|_| marked.cells.is_empty());
        let places = range.map(|r| self.layout.cover(at.para, r.start as usize..r.end as usize));
        places.is_some_and(|all| all.iter().any(|(p, r)| *p == page && r.contains(x, y)))
    }
}

/// The start or end of a line.
fn line_edge(a: &Around, n: usize, end: bool) -> (Pos, bool) {
    let l = &a.shown.lines[n];
    if !end {
        return (a.at(a.stops.snap(l.chars.start as usize)), false);
    }
    if n + 1 == a.shown.lines.len() && l.force.is_none() {
        return (a.last(), false);
    }
    settle(a, n, l.chars.end as usize, true)
}

/// A place found on a line, as one where the caret can stand and stays on that line.
fn settle(a: &Around, n: usize, at: usize, end: bool) -> (Pos, bool) {
    let l = &a.shown.lines[n];
    let to = a.stops.snap(at);
    if at < l.chars.end as usize || (n + 1 == a.shown.lines.len() && l.force.is_none()) {
        return (a.at(to), end && to == at);
    }
    // After a line break is already on the next line.
    match l.force {
        Some(_) => (a.at(a.stops.before(at).unwrap_or(to)), false),
        None => (a.at(to), end),
    }
}
