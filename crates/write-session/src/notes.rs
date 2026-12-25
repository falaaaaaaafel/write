//! Footnotes and endnotes: making them, and going between them and the text.
use crate::{Error, Scope, Session};
use std::{collections::HashMap, ops::Range};
use write_doc::{Moved, NoteKind, NoteLine, NoteOptions, NoteRef, PageChange, Pos, Selection, Snapshot, model::NodeId};
use write_layout::Rect;

impl Session {
    /// Whether a note can be made at the caret. Only the text itself has notes, and what lists something is written anew
    /// without them.
    pub fn can_note(&self) -> bool {
        let at = self.note_place();
        let text = self.snapshot().body().para(at.para).is_some();
        text && self.table_here(|a| a.cites) && self.check_told(&[at]).is_ok()
    }

    /// A note stands behind what is selected, or where a picture is held that is not in the text.
    pub(crate) fn note_place(&self) -> Pos {
        if let Some(p) = self.picture().filter(|p| p.floats) {
            return self.snap(p.at);
        }
        let snap = self.snapshot();
        let Some((from, to)) = snap.ordered(self.selection()) else { return self.selection().head };
        match self.neighbour(to.para, false) {
            // With whole paragraphs selected, that is the end of the last of them.
            Some(p) if from.para != to.para && to.at == 0 => Pos { para: p.id, at: p.len() },
            _ => to,
        }
    }

    /// Makes a note, and goes there to write it. `own` is its mark in place of a number.
    pub fn insert_note(&mut self, kind: NoteKind, own: Option<&str>) -> Result<(), Error> {
        self.end_composing();
        self.check_told(&[self.note_place()])?;
        if !self.can_note() {
            return Err(Error::NoNote);
        }
        self.let_go();
        let at = self.note_place();
        self.around_text(|e, _, _| e.insert_note(at, kind, own).map(|p| Some(Selection::caret(p))))
    }

    /// The notes of a kind, in the order of the text, with where it refers to them.
    fn marks(&self, kind: Option<NoteKind>) -> Vec<(Pos, NoteRef)> {
        let mut out = Vec::new();
        for p in self.snapshot().body().paras() {
            let here = NoteRef::all_in(p).filter(|n| kind.is_none_or(|k| k == n.1.kind));
            out.extend(here.map(|(at, note, _)| (Pos { para: p.id, at }, note)));
        }
        out
    }

    /// Whether the text refers to a note of a kind.
    pub fn has_notes(&self, kind: NoteKind) -> bool {
        self.snapshot().body().paras().iter().any(|p| NoteRef::all_in(p).any(|n| n.1.kind == kind))
    }

    /// The notes of a kind, in the order of the text.
    pub fn notes(&self, kind: NoteKind) -> Vec<NoteRef> {
        self.marks(Some(kind)).into_iter().map(|(_, note)| note).collect()
    }

    /// The note that the caret is in, or beside whose mark it is.
    pub fn note_here(&self) -> Option<NoteRef> {
        let snap = self.snapshot();
        let Pos { para, at } = self.selection().head;
        snap.note_with(para).or_else(|| {
            let p = snap.para(para)?;
            let marks = p.note_marks();
            let mut here = marks.iter().filter(|m| m.start <= at && at <= m.end);
            let mark = here.next()?.start;
            NoteRef::all_in(p).find(|n| n.0 == mark).map(|n| n.1)
        })
    }

    /// Where the text of a note begins.
    fn note_start(&self, note: &NoteRef) -> Option<Pos> {
        let first = self.snapshot().note(note)?.paras().first()?.id;
        Some(self.snap(Pos { para: first, at: 0 }))
    }

    /// The caret goes to the next note of a kind, or to the one before: to its mark, or from inside a note to the text
    /// of the other one. After the last comes the first.
    pub fn next_note(&mut self, kind: NoteKind, after: bool) -> bool {
        let marks = self.marks(Some(kind));
        let here = self.selection().head;
        let inside = self.snapshot().note_with(here.para);
        let place = match &inside {
            Some(note) => self.snapshot().refers_to(note),
            None => Some(here),
        };
        let order = self.order();
        let of = |p: Pos| (order.get(&p.para).copied(), p.at);
        let here = place.map(of);
        let next = if after {
            marks.iter().find(|m| Some(of(m.0)) > here).or(marks.first())
        } else {
            marks.iter().rev().find(|m| here.is_none_or(|h| of(m.0) < h)).or(marks.last())
        };
        let Some((mark, note)) = next.cloned() else { return false };
        let to = if inside.is_some() { self.note_start(&note) } else { Some(mark) };
        self.go_there(to)
    }

    /// The caret goes from the mark of a note to its text, and from there back to the mark. Away from both it goes to
    /// the note of the next mark.
    pub fn cross_note(&mut self) -> bool {
        let here = self.selection().head;
        if let Some(note) = self.snapshot().note_with(here.para) {
            return self.go_to_note(&note, false);
        }
        let note = self.note_here().or_else(|| {
            let (order, marks) = (self.order(), self.marks(None));
            let of = |p: Pos| (order.get(&p.para).copied(), p.at);
            marks.iter().find(|m| of(m.0) >= of(here)).or(marks.last()).map(|m| m.1.clone())
        });
        note.is_some_and(|n| self.go_to_note(&n, true))
    }

    /// The caret goes to the text of a note, or right after its mark.
    pub fn go_to_note(&mut self, note: &NoteRef, text: bool) -> bool {
        let to = match text {
            true => self.note_start(note),
            false => self.snapshot().refers_to(note).map(|p| self.after_mark(p)),
        };
        self.go_there(to)
    }

    /// The note whose mark is at a point on a page, the place of the mark, and whether it is the number that the note
    /// itself begins with.
    pub fn note_under(&self, page: usize, x: f32, y: f32) -> Option<(NoteRef, Rect, bool)> {
        let (id, ..) = self.layout().hit(page, x, y, self.areas())?;
        let snap = self.snapshot();
        let over =
            |at: Range<usize>| self.layout().cover(id, at).into_iter().find(|(on, r)| *on == page && r.contains(x, y));
        if let Some(note) = snap.note_with(id) {
            let head = snap.para(id)?.note_head();
            return over(0..head).map(|(_, r)| (note, r, true));
        }
        let p = snap.para(id)?;
        let (mark, (_, r)) = p.note_marks().into_iter().find_map(|m| Some((m.start, over(m)?)))?;
        NoteRef::all_in(p).find(|n| n.0 == mark).map(|n| (n.1, r, false))
    }

    fn after_mark(&self, mark: Pos) -> Pos {
        let marks = self.snapshot().para(mark.para).map(|p| p.note_marks()).unwrap_or_default();
        Pos { at: marks.iter().find(|m| m.start == mark.at).map_or(mark.at, |m| m.end), ..mark }
    }

    fn go_there(&mut self, to: Option<Pos>) -> bool {
        let Some(to) = to else { return false };
        self.select(to, to);
        true
    }

    /// The paragraphs of the text, by their order.
    fn order(&self) -> HashMap<NodeId, usize> {
        self.snapshot().body().paras().iter().enumerate().map(|(i, p)| (p.id, i)).collect()
    }

    /// Notes become notes of the other kind. The caret stays in the note where it is.
    pub fn convert_notes(&mut self, which: &[NoteRef]) -> Result<(), Error> {
        let here = self.selection();
        // Where in its note an end of the selection is.
        let inside = |snap: &Snapshot, pos: Pos| {
            let note = snap.note_with(pos.para)?;
            let para = snap.note(&note)?.paras().iter().position(|p| p.id == pos.para)?;
            Some((note, para, pos.at))
        };
        let ends = [here.anchor, here.head].map(|p| inside(self.snapshot(), p));
        self.around_text(|e, _, _| {
            let new = e.convert_notes(which)?;
            let mut to = [here.anchor, here.head];
            for (to, place) in to.iter_mut().zip(ends) {
                if let Some((note, para, at)) = place
                    && let Some((_, now)) = new.get(&note)
                    && let Some(id) = e.paras_in(*now)?.get(para)
                {
                    *to = Pos { para: *id, at };
                }
            }
            Ok(Some(Selection { anchor: to[0], head: to[1] }))
        })
    }

    /// How the notes of a kind are where the caret is, see [`write_doc::PageChange::Notes`].
    pub fn note_options(&self, kind: NoteKind) -> NoteOptions {
        self.snapshot().notes().options(self.sections_here().start, kind).clone()
    }

    /// Draws another line above the notes of a kind.
    pub fn set_note_line(&mut self, kind: NoteKind, line: NoteLine) -> Result<(), Error> {
        self.dress(|e| e.set_note_line(kind, line))
    }

    /// Changes how notes of these kinds are in a part of the document, and the lines above them everywhere, as one step.
    pub fn change_notes(
        &mut self,
        scope: Scope,
        options: &[(NoteKind, NoteOptions)],
        lines: &[(NoteKind, NoteLine)],
    ) -> Result<(), Error> {
        let changes: Vec<_> = options.iter().map(|(kind, o)| PageChange::Notes(*kind, o.clone())).collect();
        self.as_one(|s| {
            if !changes.is_empty() {
                s.change_pages(scope, &changes)?;
            }
            lines.iter().try_for_each(|(kind, line)| s.set_note_line(*kind, *line))
        })
    }

    /// Takes a note away, with its mark in the text.
    pub fn delete_note(&mut self, note: &NoteRef) -> Result<(), Error> {
        let Some(from) = self.snapshot().refers_to(note) else { return Ok(()) };
        let to = self.after_mark(from);
        let inside = self.snapshot().note_with(self.selection().head.para).as_ref() == Some(note);
        self.around_text(|e, _, moved| {
            let at = e.delete(from, to)?;
            moved.push(Moved::Text { at: from, old: to.at - from.at, new: 0 });
            Ok(inside.then(|| Selection::caret(at)))
        })
    }

    /// Whether the caret is in a note without any text in it.
    pub(crate) fn empty_note(&self) -> Option<NoteRef> {
        let note = self.snapshot().note_with(self.selection().head.para)?;
        let paras = self.snapshot().note(&note)?.paras();
        (paras.len() == 1 && paras[0].note_head() == paras[0].len()).then_some(note)
    }

    /// The mark of a note right before or after the caret, for keys that would take it away.
    pub(crate) fn mark_beside(&self, from: Pos, to: Pos) -> Option<(Pos, Pos)> {
        let (a, z) = (from.at.min(to.at), from.at.max(to.at));
        let p = self.snapshot().para(from.para).filter(|_| from.para == to.para)?;
        let mark = p.note_marks().into_iter().find(|m| a < m.end && m.start < z)?;
        Some((Pos { at: mark.start, ..from }, Pos { at: mark.end, ..from }))
    }
}
