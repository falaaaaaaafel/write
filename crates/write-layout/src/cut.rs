//! Where rows of tables are cut between two pages: between the lines in their cells (TL-15), and when there is a
//! table in a cell, between the lines in the cells of that one (TL-24).
//!
//! A cell that covers several rows is not cut with them: [`crate::flow`] keeps how far each one got.
use crate::{
    stack::{LOST, Part, Stack},
    table::{CellBox, RowBox},
};
use write_doc::{NoteRef, format::Merge};

/// How far a page gets into a stack. By default, not at all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cut {
    /// The first atom that does not end before it.
    pub atom: usize,
    /// When that is a row of a table that begins before it: how far it gets into each cell.
    pub inside: Vec<Cut>,
}

impl Cut {
    pub fn at(atom: usize) -> Self {
        Cut { atom, inside: vec![] }
    }
    fn is_start(&self) -> bool {
        self.atom == 0 && self.inside.is_empty()
    }
    /// The atom after the last one that begins before it.
    pub fn end(&self) -> usize {
        self.atom + usize::from(!self.inside.is_empty())
    }
}

impl Stack {
    pub fn end(&self) -> Cut {
        Cut::at(self.atoms.len())
    }

    /// The row of a table that an atom is.
    fn row(&self, atom: usize) -> Option<&RowBox> {
        match &self.parts[self.atoms.get(atom)?.part] {
            Part::Row { table, row, .. } => table.rows.get(*row),
            Part::Para(_) => None,
        }
    }

    /// Where the first line after a cut would be, had the stack not been cut.
    pub fn origin(&self, from: &Cut) -> f32 {
        let Some(a) = self.atoms.get(from.atom).filter(|_| !from.is_start()) else { return 0.0 };
        match self.row(from.atom) {
            Some(row) if !from.inside.is_empty() => a.bottom - row.rest(&from.inside),
            _ => a.top,
        }
    }

    /// Height of what comes after a cut.
    pub fn rest(&self, from: &Cut) -> f32 {
        self.height_between(from, self.atoms.len())
    }

    /// Height of what comes after a cut, without the atoms from `to` on.
    pub fn height_between(&self, from: &Cut, to: usize) -> f32 {
        if from.atom >= to { 0.0 } else { self.bottom(to) - self.origin(from) }
    }

    /// Height of what is between two cuts. Of a row that is cut, only what is in it counts.
    pub fn height_to(&self, from: &Cut, to: &Cut) -> f32 {
        let Some(row) = self.row(to.atom).filter(|_| !to.inside.is_empty()) else {
            return self.height_between(from, to.atom);
        };
        let begun = from.atom == to.atom && !from.inside.is_empty();
        if begun {
            return row.height_to(&from.inside, &to.inside);
        }
        self.atoms[to.atom].top - self.origin(from) + row.height_to(&row.start(), &to.inside)
    }

    /// How far one gets in `room` points. When something `must` go there, that is never nothing.
    pub fn cut(&self, from: &Cut, room: f32, modern: bool, must: bool) -> Cut {
        let origin = self.origin(from);
        let fits = |n: usize| self.atoms[n].need - origin <= room + LOST;
        let mut end = from.atom;
        while end < self.atoms.len() && fits(end) {
            end += 1;
        }
        let first = end == from.atom;
        // Rows with merged cells go on together, as only one of them could take what is in those along. When there is no
        // other way they are cut all the same.
        let single = |row: &&RowBox| first && must || row.cells.iter().all(CellBox::alone);
        if let Some(row) = self.row(end).filter(single) {
            let (start, room) = if first && !from.inside.is_empty() {
                (from.inside.clone(), room)
            } else {
                (row.start(), room - (self.atoms[end].top - origin))
            };
            if let Some(inside) = row.cut(&start, room, modern, must && first) {
                return Cut { atom: end, inside };
            }
            if first && !must {
                return from.clone();
            }
        }
        let most = end;
        end = self.back_to_free(from.atom, end);
        if end == from.atom && must && end < self.atoms.len() {
            end = most.max(end + 1);
            // PG-01: even then, the last line of a paragraph does not go on alone.
            if end > from.atom + 2 && self.leaves_one(end) {
                end -= 1;
            }
        }
        if end == from.atom { from.clone() } else { Cut::at(end) }
    }

    /// Whether a cut leaves the last line of a paragraph alone that wants another one with it.
    fn leaves_one(&self, atom: usize) -> bool {
        let part = self.atoms.get(atom).map(|a| a.part);
        let Some(Part::Para(p)) = part.map(|n| &self.parts[n]) else { return false };
        let more = self.atoms.get(atom + 1).map(|a| a.part) == part;
        !more && self.atoms[atom - 1].part == self.atoms[atom].part && p.para.format.widow_control
    }

    /// The notes that what is between two cuts refers to.
    pub fn notes(&self, from: &Cut, to: &Cut, out: &mut Vec<NoteRef>) {
        for n in from.atom..to.end().min(self.atoms.len()) {
            let begun = n == from.atom && !from.inside.is_empty();
            match self.row(n) {
                Some(row) if begun || n == to.atom => {
                    let start = if begun { from.inside.clone() } else { row.start() };
                    let end = if n == to.atom { to.inside.clone() } else { row.end() };
                    out.extend(row.notes(&start, &end));
                }
                _ => out.extend(self.atoms[n].notes.iter().cloned()),
            }
        }
    }
}

impl RowBox {
    pub fn start(&self) -> Vec<Cut> {
        vec![Cut::default(); self.cells.len()]
    }

    pub fn end(&self) -> Vec<Cut> {
        // What is in the lower part of a merged cell does not show.
        let hidden = |c: &CellBox| c.merge == Merge::Continue;
        self.cells.iter().map(|c| if hidden(c) { Cut::default() } else { c.stack.end() }).collect()
    }

    /// Height of what is left of it.
    pub fn rest(&self, from: &[Cut]) -> f32 {
        if from.iter().all(Cut::is_start) { self.height } else { self.own_height(from) }
    }

    /// Height of what is left of it without the merged cells that end in it. What it has to have at least, each
    /// piece has to have (TL-25).
    pub fn own_height(&self, from: &[Cut]) -> f32 {
        if self.exact {
            return self.height;
        }
        self.text_height(from).max(self.line + self.asked)
    }

    /// The same without what it has to have at least.
    pub fn text_height(&self, from: &[Cut]) -> f32 {
        let cells = self.cells.iter().zip(from).filter(|(c, _)| c.alone());
        self.line + cells.map(|(c, f)| c.with_pads(c.stack.rest(f))).fold(0.0, f32::max)
    }

    /// Height of what of it is between two cuts.
    fn height_to(&self, from: &[Cut], to: &[Cut]) -> f32 {
        let cells = self.cells.iter().zip(from.iter().zip(to)).filter(|(c, _)| c.alone());
        self.line + cells.map(|(c, (f, t))| c.with_pads(c.stack.height_to(f, t))).fold(0.0, f32::max)
    }

    /// How much of each cell goes into `room` points. `None` when all or nothing of it does.
    pub fn cut(&self, from: &[Cut], room: f32, modern: bool, must: bool) -> Option<Vec<Cut>> {
        // TL-17: when it is higher than a page, it is split although it asks not to be.
        if self.exact || !must && (self.cant_split || room < self.line + self.asked) {
            return None;
        }
        let mut to = self.end();
        let (mut moved, mut rest) = (false, false);
        for ((c, f), to) in self.cells.iter().zip(from).zip(&mut to).filter(|((c, _), _)| c.alone()) {
            let room = room - self.line - c.pad.top - c.pad.bottom;
            let cut = c.stack.cut(f, room, modern, must);
            // One line alone may only stay behind in older files, or when there is no other way. It may go on alone,
            // unless its paragraph wants another one with it.
            let least = if modern { 2 } else { 1 }.min(c.stack.atoms.len() - f.atom);
            if !must && cut.inside.is_empty() && cut.atom - f.atom < least {
                return None;
            }
            (moved, rest) = (moved || cut != *f, rest || cut != *to);
            *to = cut;
        }
        (moved && rest).then_some(to)
    }

    /// The notes that a piece of it refers to, but not those in cells that cover other rows too.
    pub fn own_notes(&self, from: &[Cut], to: &[Cut]) -> Vec<NoteRef> {
        self.notes_of(from, to, CellBox::alone)
    }

    /// The notes of a row in a cell. A cell that covers other rows too is one piece there, and all of it belongs to its
    /// first row.
    pub fn notes(&self, from: &[Cut], to: &[Cut]) -> Vec<NoteRef> {
        self.notes_of(from, to, |c| c.merge != Merge::Continue)
    }

    fn notes_of(&self, from: &[Cut], to: &[Cut], fits: impl Fn(&CellBox) -> bool) -> Vec<NoteRef> {
        let mut out = Vec::new();
        let cells = self.cells.iter().zip(from.iter().zip(to)).filter(|(c, _)| fits(c));
        cells.for_each(|(c, (f, t))| c.stack.notes(f, t, &mut out));
        out
    }
}
