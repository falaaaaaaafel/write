//! Text that runs from right to left, as it is written.
use crate::{Error, Motion, Session};
use std::sync::Arc;
use write_doc::{
    CharChange, Editor, Pos, Setting,
    format::{CellText, Formats},
    from_right,
    model::{NodeId, Para, Props},
};

/// Writes in a paragraph, and says which way the text runs.
pub(crate) struct Pen {
    formats: Arc<Formats>,
    cell: Option<Arc<CellText>>,
    /// The paragraph, if somebody said which way it runs.
    led: Option<NodeId>,
}

impl Pen {
    pub(crate) fn setting(&self) -> Setting<'_> {
        Setting { formats: &self.formats, cell: self.cell.as_deref() }
    }

    pub(crate) fn write(&self, e: &mut Editor, at: Pos, text: &str, letters: Option<&Props>) -> write_doc::Result<Pos> {
        e.write(at, at.at, text, letters, self.setting())
    }

    /// Ends a paragraph. The end of the new one runs as that does, so that the number of an item in a list stays as it
    /// is after text that runs the other way.
    pub(crate) fn split(&self, e: &mut Editor, at: Pos) -> write_doc::Result<Pos> {
        let new = e.split(at)?;
        let p = e.para(new.para)?;
        let (style, cell) = (self.formats.style_of(&p.props), self.cell.as_deref());
        let way = CharChange::FromRight(self.formats.para(&p.props, cell).bidi);
        e.restyle_mark(p.id, |m| self.formats.change_run(&style, cell, m, &way))?;
        Ok(new)
    }

    /// Something was taken out of a paragraph that said `was` before.
    pub(crate) fn erased(&self, e: &mut Editor, at: Pos, was: &str) -> write_doc::Result<()> {
        e.close_sides(at.para, was, at.at, self.setting())
    }

    /// The way that a paragraph is to run from now on, if the first letter in it was written from `new` on and says
    /// otherwise (RL-10).
    fn other_way(&self, p: &Para, new: usize) -> Option<bool> {
        let (at, way) = p.text.chars().enumerate().find_map(|(i, c)| Some((i, from_right(c)?)))?;
        let differs = way != self.formats.para(&p.props, self.cell.as_deref()).bidi;
        (differs && at >= new && self.led != Some(p.id)).then_some(way)
    }

    /// Puts something in the place of a caret, and lets the paragraph follow the first letter in it when it was empty.
    pub(crate) fn fill(
        &self,
        e: &mut Editor,
        at: Pos,
        put: impl FnOnce(&mut Editor) -> write_doc::Result<Pos>,
    ) -> write_doc::Result<Pos> {
        let empty = is_blank(&e.para(at.para)?);
        let end = put(e)?;
        if empty && end.para == at.para {
            let p = e.para(at.para)?;
            self.other_way(&p, 0).map_or(Ok(()), |way| e.turn(p.id, way, self.setting()))?;
        }
        Ok(end)
    }
}

/// Whether there is no text in a paragraph.
fn is_blank(p: &Para) -> bool {
    p.plain_in(0..p.len()).is_empty()
}

impl Session {
    pub(crate) fn pen_at(&self, id: NodeId) -> Pen {
        let shown = self.layout().shown(id);
        // After undo it can run the other way again. Then nobody said that.
        let led = shown.filter(|b| self.led.get(&id) == Some(&b.format.bidi)).map(|_| id);
        Pen { formats: self.layout().formats.clone(), cell: shown.and_then(|b| b.cell.clone()), led }
    }

    /// For what is put in place of the selection.
    pub(crate) fn pen(&self) -> Pen {
        self.pen_at(self.snapshot().ordered(self.selection).map_or(self.selection.head, |(from, _)| from).para)
    }

    /// What a key with an arrow means in the text around the caret: in text from right to left, the one that points
    /// left goes on.
    pub(crate) fn pointed(&self, motion: Motion) -> Motion {
        if !self.layout().shown(self.selection.head.para).is_some_and(|b| b.format.bidi) {
            return motion;
        }
        match motion {
            Motion::Left => Motion::Right,
            Motion::Right => Motion::Left,
            Motion::WordLeft => Motion::WordRight,
            Motion::WordRight => Motion::WordLeft,
            m => m,
        }
    }

    /// Remembers whether all of the paragraph with the caret was typed since the caret came to it. `from` is where text
    /// begins that was put in just now, and `going` whether the caret was there before because of typing.
    pub(crate) fn note_beginning(&mut self, from: Pos, going: bool) {
        let head = self.selection.head;
        let blank = self
            .snapshot()
            .para(head.para)
            .is_some_and(|p| [0..from.at, head.at..p.len()].into_iter().all(|part| p.plain_in(part).is_empty()));
        self.begun = (blank || (going && self.begun == Some(head.para))).then_some(head.para);
    }

    /// A paragraph that was empty follows the first letter typed in it, which is at `from` or after it, unless somebody
    /// said which way it runs. That is a step of its own for undo.
    pub(crate) fn follow_letter(&mut self, from: Pos) -> Result<(), Error> {
        let Some(p) = self.snapshot().para(from.para).filter(|p| self.begun == Some(p.id)).cloned() else {
            return Ok(());
        };
        let pen = self.pen_at(p.id);
        let Some(way) = pen.other_way(&p, from.at) else { return Ok(()) };
        let here = self.selection;
        self.settle_typing();
        let done = self.doc.edit(Some(here), |e| e.turn(p.id, way, pen.setting()).map(|()| Some(here)));
        self.show(done.map_err(Error::Edit)?);
        self.writing = true;
        self.stay();
        Ok(())
    }

    /// Keeps the caret with the letter before it, where the next one is elsewhere on the line (RL-12).
    pub(crate) fn stay(&mut self) {
        self.at_end = self.turns(self.selection.head);
    }
}
