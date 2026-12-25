//! The footnotes of a page: how many of them it has room for, and what goes on on the next one.
//!
//! The text of a page and its notes ask each other for room. A line that refers to a note can only be on the page if the
//! note at least begins there (FN-03), and a note takes no more room than that line leaves (FN-02).
use super::{Area, Flow, Placed};
use crate::{
    cut::Cut,
    engine::{Aside, Setting, ended},
    stack::Stack,
};
use std::sync::Arc;
use write_doc::{NoteKind, NotePlace, NoteRef};

/// Notes that follow each other.
#[derive(Clone, Debug, Default)]
pub(super) struct Queue {
    pub notes: Vec<NoteRef>,
    /// How much of the first one is on the pages before.
    from: Cut,
    /// FN-06: the section of the first one has the columns that all of them are in. Without one there is a single column.
    section: Option<usize>,
}

/// Notes as they stand at the bottom of a page.
#[derive(Debug)]
pub(super) struct Notes {
    stack: Arc<Stack>,
    line: Arc<Stack>,
    notice: Option<Arc<Stack>>,
    /// Left edge and width of each column, and what is in those that are not empty.
    columns: Vec<(f32, f32)>,
    pieces: Vec<(Cut, Cut)>,
    /// With what stands above and below them.
    pub height: f32,
    /// What there is no room for.
    rest: Queue,
    /// How far down the text can go beside them.
    low: f32,
}

/// Where notes go when the text on this page refers to them.
#[derive(Debug)]
pub(super) enum Fit {
    /// All of them fit. Without any there is nothing to change.
    Whole(Option<Notes>),
    /// The last one goes on on the next page. No more text goes on this one.
    Begun(Notes),
    /// They come after others that wait for the next page.
    Later,
    /// The first ones, so many of them, fit. The others wait for the next page.
    First(usize, Notes),
    No,
}

/// Looks for the room that a note gets when columns before the one that refers to it have to be shorter for that.
#[derive(Debug)]
pub(super) struct Quest {
    note: NoteRef,
    /// The least room that will do, if any did, and the most that did not.
    works: Option<f32>,
    fails: f32,
    /// What the notes before it need.
    least: f32,
    /// What was kept free before.
    base: f32,
}

/// Notes in one stack: which ones, how wide and on what grid, and how many atoms there are up to the end of each.
pub(super) type SetNotes = (Vec<NoteRef>, (f32, Option<f32>), Arc<Stack>, Arc<[usize]>);

/// How often a page can begin again for its notes.
const MOST: usize = 200;

/// Rooms that differ by less than this are the same: half a line of small text.
const NEAR: f32 = 5.0;

impl Queue {
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// Whether a part of the first note is on the page before.
    pub fn goes_on(&self) -> bool {
        self.from != Cut::default()
    }

    /// They go on a page without any text. A note that is on two pages keeps its columns.
    pub fn alone(&mut self) {
        if !self.goes_on() {
            self.section = None;
        }
    }

    fn add(&mut self, more: &[NoteRef], section: usize) {
        if self.is_empty() {
            self.section = Some(section);
        }
        self.notes.extend_from_slice(more);
    }
}

impl Fit {
    pub fn whole(&self) -> bool {
        matches!(self, Fit::Whole(_) | Fit::Later)
    }
}

impl Flow<'_> {
    /// What stands above or below notes, `width` points wide.
    pub(super) fn beside_notes(&mut self, kind: NoteKind, what: Aside, width: f32) -> Arc<Stack> {
        let (scene, values) = (self.scene.clone(), self.values());
        let (blocks, part) = scene.around_notes(kind, what);
        let at = Setting {
            part,
            cell: None,
            hides_mark: false,
            own_mark: None,
            values: &values,
            ink: None,
            grid: None,
            modern: true,
        };
        Arc::new(self.e.stack(blocks, width, &at))
    }

    /// Left edge and width of the columns that notes are in when the first of them is from this section.
    fn note_columns(&self, from: Option<usize>) -> Vec<(f32, f32)> {
        let section = from.unwrap_or(self.s.section);
        let s = self.side(section, self.s.page.number);
        let n = match self.scene.rules.options(section, NoteKind::Foot).columns {
            Some(n) => n,
            None if from.is_none() => 1,
            None => return (0..s.columns.len()).map(|n| s.column(n)).collect(),
        };
        let body = s.body();
        let w = ((body.w + APART) / n as f32 - APART).max(10.0);
        (0..n).map(|i| (body.x + i as f32 * (w + APART), w)).collect()
    }

    /// Notes one below the other, and how many atoms there are up to the end of each.
    fn note_stack(&mut self, notes: &[NoteRef], (width, grid): (f32, Option<f32>)) -> (Arc<Stack>, Arc<[usize]>) {
        if let Some((_, _, stack, ends)) = self.set_notes.iter().find(|(n, w, ..)| n == notes && *w == (width, grid)) {
            return (stack.clone(), ends.clone());
        }
        let (scene, values) = (self.scene.clone(), self.values());
        let one = |n: &NoteRef| {
            let (group, part) = &scene.notes[n];
            let own_mark = scene.marks.get(n).map(String::as_str);
            let at = Setting {
                part,
                cell: None,
                hides_mark: false,
                own_mark,
                values: &values,
                ink: None,
                grid,
                modern: true,
            };
            [(&group.kids[..], at), (ended(&group.kids), at)]
        };
        let texts: Vec<_> = notes.iter().flat_map(one).collect();
        let (stack, ends) = self.e.stack_all(&texts, width, true);
        let ends: Arc<[usize]> = ends.chunks(2).map(|c| c[1]).collect();
        let stack = Arc::new(stack);
        self.set_notes.push((notes.to_vec(), (width, grid), stack.clone(), Arc::clone(&ends)));
        (stack, ends)
    }

    /// Sets notes in `room` points, or as many as there is room for. When something `must` go there, that is never
    /// nothing.
    fn set(&mut self, all: &Queue, room: f32, must: bool) -> Option<Notes> {
        let columns = self.note_columns(all.section);
        let width = columns.iter().map(|c| c.1).fold(f32::MAX, f32::min);
        // FN-16: their lines are on the grid of that section too, but what stands above and below them is not.
        let grid = self.sections[all.section.unwrap_or(self.s.section)].grid;
        let (stack, ends) = self.note_stack(&all.notes, (width, grid));
        let line = self.beside_notes(NoteKind::Foot, if all.goes_on() { Aside::Again } else { Aside::Line }, width);
        let room = room - line.height;
        let fill = |high: f32| {
            let (mut pieces, mut height, mut from) = (Vec::new(), 0.0_f32, all.from.clone());
            for n in 0..columns.len() {
                let to = stack.cut(&from, high, true, must && n == 0);
                if to == from {
                    break;
                }
                (height, from) = (height.max(stack.height_to(&from, &to)), to.clone());
                pieces.push((pieces.last().map_or_else(|| all.from.clone(), |p: &(Cut, Cut)| p.1.clone()), to));
            }
            (pieces, height, from)
        };
        let done = |to: &Cut| *to == stack.end();
        let need = stack.rest(&all.from);
        let (mut pieces, mut height, mut to) = fill(if columns.len() == 1 { room } else { room.min(need) });
        let mut notice = None;
        if done(&to) && columns.len() > 1 {
            // FN-06: all columns are about as long.
            let (mut low, mut high) = (need / columns.len() as f32 * 0.8, height);
            while high - low > 0.5 {
                let mid = (low + high) / 2.0;
                let tried = fill(mid);
                if done(&tried.2) {
                    high = tried.1.min(mid);
                    (pieces, height, to) = tried;
                } else {
                    low = mid;
                }
            }
        } else if !done(&to) && self.scene.aside.contains_key(&(NoteKind::Foot, Aside::Notice)) {
            let below = self.beside_notes(NoteKind::Foot, Aside::Notice, width);
            (pieces, height, to) = fill(room - below.height);
            notice = Some(below);
        }
        if pieces.is_empty() && !done(&to) {
            return None;
        }
        let over = ends.partition_point(|end| *end <= to.atom);
        let before = over.checked_sub(1).map_or(0, |n| ends[n]);
        let rest = Queue {
            notes: all.notes[over..].to_vec(),
            from: if over < all.notes.len() {
                Cut { atom: to.atom - before, inside: to.inside }
            } else {
                Cut::default()
            },
            section: all.section,
        };
        let height = line.height + height + notice.as_ref().map_or(0.0, |n| n.height);
        Some(Notes { stack, line, notice, columns, pieces, height, rest, low: 0.0 })
    }

    /// Those that there are, as files can refer to notes that they do not have.
    pub(super) fn real(&self, notes: &[NoteRef]) -> Vec<NoteRef> {
        notes.iter().filter(|n| self.scene.notes.contains_key(n)).cloned().collect()
    }

    /// Where more notes go when the text that refers to them ends at `low`.
    pub(super) fn fit_notes(&mut self, more: &[NoteRef], low: f32) -> Fit {
        if more.is_empty() {
            return Fit::Whole(None);
        }
        if more.iter().any(|n| self.barred.contains(n)) {
            return Fit::No;
        }
        let more = self.real(more);
        if more.is_empty() {
            return Fit::Whole(None);
        }
        if !self.s.carry.is_empty() {
            // FN-03: after a note that is cut there is no other one.
            return if self.s.carry.goes_on() { Fit::No } else { Fit::Later };
        }
        let mut all = self.s.page.notes.clone();
        all.add(&more, self.s.section);
        let deep = self.lowest(low).max(self.s.low);
        let bottom = self.s.page.body.bottom();
        let Some(mut n) = self.set(&all, bottom - deep, false) else { return Fit::No };
        n.low = deep;
        if n.rest.is_empty() {
            Fit::Whole(Some(n))
        } else if n.rest.notes.len() == 1 && n.rest.goes_on() {
            Fit::Begun(n)
        } else {
            Fit::No
        }
    }

    /// Where the text of this column ends when a line of it ends at `low`. PG-03: what has to be on this page after
    /// that line comes first.
    fn lowest(&self, low: f32) -> f32 {
        low.max(self.s.kept.filter(|(item, _)| self.s.item < *item).map_or(low, |k| k.1))
    }

    /// Where notes go when the text that refers to them, which ends at `low`, has to be here although they do not fit
    /// (FN-05): those that fit are here too.
    pub(super) fn first_notes(&mut self, more: &[NoteRef], low: f32) -> Fit {
        let more = self.real(more);
        for n in (1..more.len()).rev() {
            if let Fit::Whole(Some(notes)) = self.fit_notes(&more[..n], low) {
                return Fit::First(n, notes);
            }
        }
        Fit::No
    }

    /// Whether the page has room for the notes of something that stands beside the text down to `low`.
    pub(super) fn room_beside(&mut self, notes: &[NoteRef], low: f32) -> bool {
        !matches!(self.fit_notes(notes, low), Fit::No)
    }

    /// Puts the notes of something that stands beside the text on its page, or on the next one where there is no room.
    pub(super) fn notes_beside(&mut self, notes: &[NoteRef], low: f32) {
        let fit = match self.fit_notes(notes, low) {
            Fit::No => self.first_notes(notes, low),
            fit => fit,
        };
        self.put_notes(notes, fit);
    }

    /// The height of the notes of this page with more of them, wherever that ends.
    pub(super) fn notes_need(&mut self, more: &[NoteRef]) -> f32 {
        let mut all = self.s.page.notes.clone();
        all.add(&self.real(more), self.s.section);
        if all.is_empty() { 0.0 } else { self.set(&all, f32::MAX, true).map_or(0.0, |n| n.height) }
    }

    /// The lowest point that text may reach with notes that go there.
    pub(super) fn bottom_with(&self, fit: &Fit) -> f32 {
        match fit {
            Fit::Whole(Some(n)) | Fit::Begun(n) | Fit::First(_, n) => self.bottom_over(n.height),
            _ => self.bottom(),
        }
    }

    /// Adds notes to the page, as [`Self::fit_notes`] found out.
    pub(super) fn put_notes(&mut self, more: &[NoteRef], fit: Fit) {
        self.s.page.refs.extend_from_slice(more);
        let real = self.real(more);
        let section = self.s.section;
        let began = match fit {
            Fit::Whole(None) => return,
            Fit::Whole(Some(n)) => {
                self.s.page.notes.add(&real, section);
                self.s.page.set = Some(Arc::new(n));
                false
            }
            Fit::Begun(n) => {
                self.s.page.notes.add(&real, section);
                (self.s.page.stop, self.s.carry) = (Some(n.low), n.rest.clone());
                self.s.page.set = Some(Arc::new(n));
                true
            }
            Fit::First(here, n) => {
                self.s.page.notes.add(&real[..here], section);
                self.s.page.set = Some(Arc::new(n));
                return self.s.carry.add(&real[here..], section);
            }
            // FN-05: they begin on the next page.
            Fit::Later | Fit::No => return self.s.carry.add(&real, section),
        };
        self.found(more, began);
    }

    /// Puts what is left of notes from the page before at the bottom of this one.
    pub(super) fn carried_notes(&mut self) {
        let all = std::mem::take(&mut self.s.carry);
        if all.is_empty() {
            return;
        }
        if let Some(n) = self.set(&all, self.s.page.body.h, true) {
            self.s.carry = n.rest.clone();
            self.s.page.set = Some(Arc::new(n));
        }
        self.s.page.notes = all;
    }

    // --- Columns that make room ------------------------------------------------------------------

    /// Begins the page again when other columns take room that these notes could have, which do not fit whole below a
    /// line that ends at `low`. Returns whether it did.
    pub(super) fn makes_room(&mut self, more: &[NoteRef], fit: &Fit, low: f32) -> bool {
        let real = self.real(more);
        let Some(note) = real.last().filter(|_| matches!(fit, Fit::No | Fit::Begun(_))).cloned() else { return false };
        let free = !self.trial && self.s.page.limit.is_none() && self.page_start.is_some() && self.goes < MOST;
        // In the last column, only the ones before it can make room.
        let taken = self.s.low > self.lowest(low) + 1.0 || self.s.column + 1 < self.columns().columns.len();
        let known = self.settled.contains(&note) || more.iter().any(|n| self.barred.contains(n));
        if !free || !taken || known || self.quest.is_some() || !self.s.carry.is_empty() {
            return false;
        }
        let whole = self.notes_need(more).min(self.s.page.body.h);
        let least = self.s.page.set.as_ref().map_or(0.0, |n| n.height);
        self.quest = Some(Quest { note, works: None, fails: whole + NEAR, least, base: self.reserved });
        self.try_room(whole);
        true
    }

    fn try_room(&mut self, room: f32) {
        self.reserved = room;
        self.goes += 1;
        let (start, pages) = self.page_start.clone().expect("it was asked for");
        self.again(start, pages);
    }

    /// Goes on with the search after the note of the quest was put on the page.
    fn found(&mut self, more: &[NoteRef], began: bool) {
        let Some(q) = self.quest.as_mut().filter(|q| !self.trial && more.contains(&q.note)) else { return };
        q.works = Some(self.reserved);
        if began && q.fails - self.reserved > NEAR && self.goes < MOST {
            // The page begins again when this line is done.
            self.again_with = Some((q.fails + self.reserved) / 2.0);
            return;
        }
        self.settle_quest(true);
    }

    fn settle_quest(&mut self, there: bool) {
        let Some(q) = self.quest.take() else { return };
        if there { &mut self.settled } else { &mut self.barred }.push(q.note);
    }

    /// Whether the page began again, now that more is known about the room that a note can have.
    pub(super) fn tries_again(&mut self) -> bool {
        let Some(room) = self.again_with.take() else { return false };
        self.try_room(room);
        true
    }

    /// The page is full. Returns whether it began again because a note should have been on it.
    pub(super) fn left_out(&mut self) -> bool {
        let Some(q) = self.quest.as_mut().filter(|_| !self.trial) else { return false };
        q.fails = self.reserved;
        let least = q.works.unwrap_or(q.least);
        let room = if q.fails - least > NEAR && self.goes < MOST {
            (q.fails + least) / 2.0
        } else {
            let (works, base) = (q.works, q.base);
            self.settle_quest(works.is_some());
            works.unwrap_or(base)
        };
        self.try_room(room);
        true
    }

    // --- Drawing ---------------------------------------------------------------------------------

    /// Where the notes begin when they stand right below the text, which ends at `low`.
    pub(super) fn notes_top(&self, low: f32) -> Option<f32> {
        let page = &self.s.page;
        let below = self.scene.rules.options(self.s.section, NoteKind::Foot).place == NotePlace::BelowText;
        let height = page.set.as_ref().filter(|_| below)?.height;
        Some(low.min(page.body.bottom() - height))
    }

    pub(super) fn draw_notes(&mut self, n: &Notes, top: f32, out: &mut Vec<Placed>) {
        let (bottom, x) = (top + n.height, n.columns[0].0);
        self.stack_items(&n.line, 0..n.line.atoms.len(), x, top, Area::Separator.into(), out);
        let below = n.notice.as_ref().map_or(0.0, |b| b.height);
        for ((from, to), (x, _)) in n.pieces.iter().zip(&n.columns) {
            let ends = (top + n.line.height, bottom - below);
            self.stack_piece(&n.stack, (from, to), *x, ends, Area::Note.into(), out);
        }
        if let Some(b) = &n.notice {
            self.stack_items(b, 0..b.atoms.len(), x, bottom - below, Area::Separator.into(), out);
        }
    }
}

/// The room between columns of notes that are not those of the text.
const APART: f32 = 36.0;
