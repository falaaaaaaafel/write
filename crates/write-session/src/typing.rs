//! What the keyboard does to the text.
use crate::{
    Error, Motion, Session,
    look::shows,
    sections::{Crossing, put_on, styled},
};
use std::{ops::Range, sync::Arc};
use write_doc::{
    Clip, Editor, Keep, Moved, ParaChange, Pos, Selection, field::Field, is_vowel_sign, model::*, table::Reach,
};

/// What a change is for undo. Steps of one kind that follow each other can be taken back together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Typing,
    Erasing,
    Other,
}

/// After this many characters, a new word begins a new step for undo.
const STRETCH: usize = 30;

/// A line as wide as the text, as Word writes it.
const RULE: &str = "<w:pict><v:rect style=\"width:0;height:1.5pt\" o:hralign=\"center\" o:hrstd=\"t\" o:hr=\"t\" \
                    fillcolor=\"#a0a0a0\" stroked=\"f\"/></w:pict>";

impl Session {
    /// Runs one change of the document and shows its result. `f` gets the caret and returns where it
    /// goes. What is selected is deleted first.
    pub(crate) fn change(&mut self, f: impl FnOnce(&mut Editor, Pos) -> write_doc::Result<Pos>) -> Result<(), Error> {
        self.step(Step::Other, self.selection, f)
    }

    /// Like [`Self::change`]. `before` is the selection that undo goes back to.
    fn step(
        &mut self,
        step: Step,
        before: Selection,
        f: impl FnOnce(&mut Editor, Pos) -> write_doc::Result<Pos>,
    ) -> Result<(), Error> {
        let selection = self.whole_kept(self.selection)?;
        let over = selection.anchor.para != selection.head.para;
        if step != self.last || over {
            self.doc.break_typing();
        }
        self.last = step;
        let crossing = self.crossing(selection);
        // What the paragraph says before something is taken out of it.
        let was =
            (!over && !selection.is_caret()).then(|| self.snapshot().para(selection.head.para).cloned()).flatten();
        let pen = self.pen_at(selection.head.para);
        let mut put = None;
        let run = |e: &mut Editor| -> write_doc::Result<Option<Selection>> {
            let at = crossing.delete(e, selection)?;
            if let Some(was) = &was {
                pen.erased(e, at, &was.text)?;
            }
            let to = f(e, at)?;
            put = (to != at).then_some(to);
            Ok(Some(Selection::caret(to)))
        };
        let after = match step {
            Step::Other => self.doc.edit(Some(before), run),
            _ => self.doc.edit_typing(Some(before), run),
        };
        if step != Step::Typing {
            self.typed = 0;
        }
        let after = after.map_err(Error::Edit)?;
        // A table that holds the end of a section can be edited. Without that it is written anew, and this would go.
        if over && put.is_some_and(|to| self.kept(to).is_some()) {
            self.doc.withdraw().map_err(Error::Edit)?;
            return Err(Error::Told);
        }
        self.show(after);
        self.writing = step != Step::Other;
        if step == Step::Typing {
            self.stay();
        }
        Ok(())
    }

    /// Nothing can be added where Write writes what is there itself.
    pub(crate) fn check_told(&self, places: &[Pos]) -> Result<(), Error> {
        if places.iter().any(|p| self.kept(*p).is_some()) { Err(Error::Told) } else { Ok(()) }
    }

    /// The field around a place whose text Write keeps up to date.
    fn kept(&self, pos: Pos) -> Option<Field<Pos>> {
        self.snapshot().kept_at(&self.layout().formats, pos)
    }

    /// A selection with all of the fields that it holds everything of that shows. It can't end in the midst of others.
    fn whole_kept(&self, s: Selection) -> Result<Selection, Error> {
        let snap = self.snapshot();
        let Some((mut from, mut to)) = snap.ordered(s).filter(|_| !s.is_caret()) else {
            return self.check_told(&[s.head]).map(|()| s);
        };
        let (first, last) = (self.kept(from), self.kept(to));
        if first.is_none() && last.is_none() {
            return Ok(s);
        }
        let shows = |r: Range<Pos>| !snap.text_between(&r).trim().is_empty();
        if let Some(f) = first {
            (!shows(f.range.start..from)).then_some(()).ok_or(Error::Told)?;
            from = f.range.start;
        }
        if let Some(f) = last {
            (!shows(to..f.range.end)).then_some(()).ok_or(Error::Told)?;
            to = f.range.end;
        }
        Ok(Selection { anchor: from, head: to })
    }

    /// Puts something with fields in place of what is selected. `f` gets where, the look of text there, and what moved
    /// when the selection went.
    pub(crate) fn replace_with(
        &mut self,
        f: impl FnOnce(&mut Editor, Pos, Option<&Props>, &mut Vec<Moved>) -> write_doc::Result<Pos>,
    ) -> Result<(), Error> {
        self.end_composing();
        self.settle_typing();
        self.check_told(&[self.selection.anchor, self.selection.head])?;
        let before = self.selection;
        self.let_go();
        self.spare_mark();
        let look = self.letters();
        self.spare_names();
        let mut moved = match self.snapshot().ordered(self.selection) {
            Some((a, z)) if a.para == z.para => vec![Moved::Text { at: a, old: z.at - a.at, new: 0 }],
            Some((a, z)) => vec![Moved::Text { at: a, old: usize::MAX - a.at, new: 0 }, Moved::Rest { from: z, to: a }],
            None => Vec::new(),
        };
        let done = self.step(Step::Other, before, |e, at| f(e, at, look.as_ref(), &mut moved));
        if done.is_err() {
            self.selection = before;
        }
        done?;
        self.freshen()
    }

    /// Lays out what changed and puts the caret in its place.
    pub(crate) fn show(&mut self, selection: Option<Selection>) {
        self.update();
        if let Some(s) = selection {
            self.stand(s.anchor, s.head, false);
        }
        // Undo can lead back to a place that has gone from the text.
        if self.snapshot().para(self.selection.head.para).is_none() {
            self.go_home();
        }
        self.come_back();
    }

    /// What is done next is a step of its own for undo.
    pub(crate) fn settle_typing(&mut self) {
        self.doc.break_typing();
        (self.last, self.typed) = (Step::Other, 0);
    }

    /// The formatting for text that replaces the selection, which is that of its first letter, or the
    /// one that was chosen for what is typed next.
    fn letters(&self) -> Option<Props> {
        if self.pending.is_some() {
            return self.pending.clone();
        }
        let (from, to) = self.snapshot().ordered(self.selection).filter(|(a, b)| a != b)?;
        let p = self.snapshot().para(from.para)?;
        let end = if from.para == to.para { to.at } else { p.len() };
        p.spans().find(|(at, r)| at + r.len > from.at && *at < end && shows(r)).map(|(_, r)| r.props.clone())
    }

    /// Text over three clicks replaces the text of the paragraphs, but the last of them stays a
    /// paragraph of its own.
    pub(crate) fn spare_mark(&mut self) {
        let Some((from, to)) = self.snapshot().ordered(self.selection) else { return };
        // Where cells or rows are selected, an end in an empty cell takes that cell too.
        if from.para != to.para
            && to.at == 0
            && self.snapshot().reach(self.selection) == Some(Reach::Text(from, to))
            && let Some(p) = self.neighbour(to.para, false)
        {
            self.stand(from, Pos { para: p.id, at: p.len() }, false);
        }
    }

    /// The bookmarks around exactly what is selected in a paragraph are no part of that, so that they stay for what
    /// is written there next.
    fn spare_names(&mut self) {
        let snap = self.snapshot().clone();
        if let Some((from, to)) = snap.ordered(self.selection).filter(|(a, b)| a.para == b.para)
            && let Some(p) = snap.para(from.para)
        {
            let place = p.typing_place(from.at..to.at);
            self.selection = Selection { anchor: Pos { at: place.start, ..from }, head: Pos { at: place.end, ..to } };
        }
    }

    /// Types text where the caret is, in place of what is selected.
    pub fn input(&mut self, text: &str) -> Result<(), Error> {
        let end = self.begin_input(text)?;
        self.follow_letter(Pos { at: end.at.saturating_sub(text.chars().count()), ..end })
    }

    fn begin_input(&mut self, text: &str) -> Result<Pos, Error> {
        let (before, going) = (self.selection, self.writing);
        self.let_go();
        self.spare_mark();
        if self.any_selected() {
            self.doc.break_typing();
        }
        let end = self.type_over(text, before)?;
        self.note_beginning(Pos { at: end.at.saturating_sub(text.chars().count()), ..end }, going);
        Ok(end)
    }

    /// Puts text in place of the selection, as part of what is being typed. Returns where it ends.
    fn type_over(&mut self, text: &str, before: Selection) -> Result<Pos, Error> {
        let letters = self.letters();
        let space = text.starts_with(char::is_whitespace);
        if self.typed >= STRETCH && self.was_space && !space {
            self.doc.break_typing();
            self.typed = 0;
        }
        self.typed += text.chars().count();
        self.was_space = space;
        let selection = self.selection;
        self.spare_names();
        let (mut end, pen) = (self.selection.head, self.pen());
        let done = self.step(Step::Typing, before, |e, at| {
            end = pen.write(e, at, text, letters.as_ref())?;
            Ok(end)
        });
        if done.is_err() {
            self.selection = selection;
        }
        done.map(|()| end)
    }

    /// Text that an input method is still putting together. The next call replaces it. `caret` counts
    /// its characters. Empty text ends it without a trace.
    pub fn compose(&mut self, text: &str, caret: usize) -> Result<(), Error> {
        let to = if let Some((from, to)) = self.composed.take() {
            self.stand(from, to, false);
            self.type_over(text, Selection::caret(from))?
        } else if text.is_empty() {
            return Ok(());
        } else {
            self.begin_input(text)?
        };
        let len = text.chars().count();
        let from = Pos { at: to.at.saturating_sub(len), ..to };
        if len > 0 {
            let at = Pos { at: from.at + caret.min(len), ..to };
            self.stand(at, at, false);
            self.stay();
            self.composed = Some((from, to));
            self.writing = true;
        }
        Ok(())
    }

    /// The text that an input method is putting together.
    pub fn composed(&self) -> Option<(Pos, Pos)> {
        self.composed
    }

    /// The input method is done with its text, which stays as it is.
    pub fn end_composing(&mut self) {
        if let Some((from, to)) = self.composed.take() {
            self.stand(to, to, false);
            self.stay();
            // Without that the text still stands.
            let _ = self.follow_letter(from);
        }
    }

    pub(crate) fn in_list(&self, id: NodeId) -> bool {
        self.layout.shown(id).is_some_and(|b| b.shaped.label > 0)
    }

    /// Ends the paragraph and begins the next.
    pub fn enter(&mut self) -> Result<(), Error> {
        self.let_go();
        self.spare_mark();
        let here = self.selection.head;
        let (first, last) = self.edges(here);
        let lone = !self.any_selected();
        if lone && first && last && self.in_list(here.para) {
            // An empty item goes back one level at a time, and out of the list at last.
            let deep = self.layout.shown(here.para).and_then(|b| b.format.list).is_some_and(|l| l.1 > 0);
            return self.format_paras(&[if deep { ParaChange::Deeper(false) } else { ParaChange::List(None) }]);
        }
        let letters = self.pending.clone();
        let next = lone.then_some(last && !first).filter(|n| *n).and_then(|_| self.next_style(here.para));
        let pen = self.pen();
        self.change(|e, at| {
            let new = pen.split(e, at)?;
            put_on(e, new, next.as_deref().map(styled))?;
            // What was chosen for the next letters holds in the new paragraph too.
            if let Some(l) = letters.filter(|_| next.is_none() && last) {
                e.restyle_mark(new.para, |_| l)?;
            }
            Ok(new)
        })
    }

    /// Draws a line from one side of the text to the other, in a paragraph of its own.
    pub fn horizontal_line(&mut self) -> Result<(), Error> {
        self.let_go();
        self.change(|e, mut at| {
            if !e.para(at.para)?.plain_in(0..at.at).is_empty() {
                at = e.split(at)?;
            }
            let after = e.insert_object(at, ObjKind::InRun, RULE)?;
            e.split(after)
        })
    }

    /// The style that follows this paragraph's, when that is another. Empty stands for the usual one.
    pub(crate) fn next_style(&self, id: NodeId) -> Option<String> {
        let snap = self.snapshot();
        let own = snap.para(id)?.props.el("pStyle")?.val()?.to_string();
        let next = snap.styles.get(&format!("style:{own}"))?.get("w:next")?.val()?.to_string();
        let known = snap.styles.get(&format!("style:{next}"))?;
        if next == own {
            return None;
        }
        Some(if known.attr("w:default").is_some_and(|d| d == "1" || d == "true") { String::new() } else { next })
    }

    /// A new line in the same paragraph.
    pub fn line_break(&mut self) -> Result<(), Error> {
        self.let_go();
        self.spare_mark();
        let (letters, pen) = (self.letters(), self.pen());
        self.change(|e, at| pen.write(e, at, "\n", letters.as_ref()))
    }

    /// A tab, or in a table a step to the next cell. At the start of an item, and with several
    /// paragraphs selected, it moves them in or out.
    pub fn tab(&mut self, back: bool) -> Result<(), Error> {
        let here = self.selection.head.para;
        if self.cell_of(here).is_some() {
            return self.next_cell(!back);
        }
        let item = self.edges(self.selection.head).0 && !self.any_selected() && self.in_list(here);
        if item || self.selected().len() > 1 {
            return self.format_paras(&[ParaChange::Deeper(!back)]);
        }
        if back { Ok(()) } else { self.input("\t") }
    }

    /// The innermost cell around a paragraph.
    pub(crate) fn cell_of(&self, id: NodeId) -> Option<Arc<Group>> {
        fn find(blocks: &[Block], id: NodeId, cell: Option<&Arc<Group>>) -> Option<Option<Arc<Group>>> {
            blocks.iter().find_map(|b| match b {
                Block::Para(p) => (p.id == id).then(|| cell.cloned()),
                Block::Group(g) => find(&g.kids, id, if g.kind == GroupKind::Cell { Some(g) } else { cell }),
                _ => None,
            })
        }
        self.snapshot().stories.iter().find_map(|s| find(&s.blocks, id, None)).flatten()
    }

    /// Deletes what is selected, or else from the caret to where `motion` leads.
    pub fn erase(&mut self, motion: Motion) -> Result<(), Error> {
        if let Some(section) = self.break_beside(motion).filter(|_| self.any_selected()) {
            return self.join_sections(section, Keep::Second);
        }
        if self.any_selected() {
            self.spare_names();
            return if motion == Motion::Left { self.take_away() } else { self.change(|_, at| Ok(at)) };
        }
        let here = self.selection.head;
        let (first, last) = self.edges(here);
        // Backspace and Delete go by the text, whichever way that runs.
        let back = matches!(motion, Motion::Left | Motion::WordLeft | Motion::LineStart);
        if (back && first) || (!back && last) {
            if back && self.in_list(here.para) {
                return self.format_paras(&[ParaChange::List(None)]);
            }
            // The end of a section goes first, and the paragraphs around it stay apart.
            if let Some(section) = self.break_beside(motion) {
                return self.join_sections(section, Keep::Second);
            }
            // It stays when there is nothing left of it, or a key that is held down would go on in the text.
            if let Some(note) = self.empty_note() {
                return Err(Error::EmptyNote(note.kind));
            }
            let Some(p) = self.neighbour(here.para, !back) else { return Ok(()) };
            if !self.beside(here.para, p.id) {
                // Beside a table there is nothing to join. The caret only goes there.
                return Ok(());
            }
            let (a, z) = if back {
                (Pos { para: p.id, at: p.len() }, Pos { at: 0, ..here })
            } else {
                (self.end_of(here.para), Pos { para: p.id, at: 0 })
            };
            let before = std::mem::replace(&mut self.selection, Selection { anchor: a, head: z });
            return self.step(Step::Other, before, |_, at| Ok(at));
        }
        let Some(to) = self.vowel_sign(motion).or_else(|| self.toward(motion).map(|t| t.0)) else { return Ok(()) };
        // What Write keeps up to date goes as a whole. One sees first what that is.
        if let Some(f) = [here, to].into_iter().find_map(|p| self.kept(p)) {
            if f.range.start.para != f.range.end.para {
                return Err(Error::Told);
            }
            self.stand(f.range.start, f.range.end, false);
            return Ok(());
        }
        // A whole note goes with its mark. One sees first that it is the mark that goes.
        if let Some((from, to)) = self.mark_beside(here, to).filter(|_| matches!(motion, Motion::Left | Motion::Right))
        {
            self.stand(from, to, false);
            return Ok(());
        }
        // Letters deleted one by one come back together.
        let step = if matches!(motion, Motion::Left | Motion::Right) { Step::Erasing } else { Step::Other };
        if let Some(parts) = self.erase_beside_pictures(to) {
            let start = if to.at < here.at { to } else { here };
            return self.step(step, self.selection, |e, _| {
                parts.iter().rev().try_for_each(|(a, z)| e.delete(*a, *z).map(drop)).map(|()| start)
            });
        }
        let before = std::mem::replace(&mut self.selection, Selection { anchor: here, head: to });
        let done = self.step(step, before, |_, at| Ok(at));
        match done {
            Ok(()) if back => self.stay(),
            Ok(()) => {}
            Err(_) => self.selection = before,
        }
        done
    }

    /// The last sign on a letter such as an Arabic one. Backspace takes the signs for vowels one by one.
    fn vowel_sign(&self, motion: Motion) -> Option<Pos> {
        let here = self.selection.head;
        let last = self.snapshot().para(here.para)?.text.chars().take(here.at).last()?;
        (motion == Motion::Left && is_vowel_sign(last)).then(|| Pos { at: here.at - 1, ..here })
    }

    fn end_of(&self, id: NodeId) -> Pos {
        Pos { para: id, at: self.snapshot().para(id).map_or(0, |p| p.len()) }
    }

    pub fn copy(&self) -> Option<Clip> {
        self.doc.copy(self.snapshot().with_pairs(self.selection))
    }

    /// Deletes what is selected. Whole rows and columns go with what is in them.
    fn take_away(&mut self) -> Result<(), Error> {
        if let Some(section) = self.break_beside(Motion::Left) {
            return self.join_sections(section, Keep::Second);
        }
        match self.whole_parts() {
            Some(change) => self.change_table(&change),
            None => self.change(|_, at| Ok(at)),
        }
    }

    pub fn cut(&mut self) -> Result<Option<Clip>, Error> {
        let clip = self.copy();
        if clip.is_some() {
            self.selection = self.snapshot().with_pairs(self.selection);
            self.take_away()?;
        }
        Ok(clip)
    }

    pub fn paste(&mut self, clip: &Clip) -> Result<(), Error> {
        self.let_go();
        let cells = clip.table().and_then(|_| self.cells());
        let pen = self.pen();
        let paste = |s: &mut Session| match cells {
            Some(range) => s.paste_cells(&range, clip),
            None => s.change(|e, at| pen.fill(e, at, |e| e.paste(at, clip))),
        };
        if !clip.may_cite() {
            return paste(self);
        }
        let known = self.sources();
        self.as_one(|s| {
            paste(s)?;
            s.unite_sources(&known)
        })
    }

    /// Takes the selected text to another place, or a copy of it. There it is selected.
    pub fn move_selection(&mut self, to: Pos, copy: bool) -> Result<(), Error> {
        let snap = self.snapshot().clone();
        let selection = snap.with_pairs(self.selection);
        let selection = if copy { selection } else { self.whole_kept(selection)? };
        let Some(Reach::Text(from, end)) = snap.reach(selection) else { return Ok(()) };
        self.check_told(&[to])?;
        let before = |a: Pos, b: Pos| snap.ordered(Selection { anchor: a, head: b }).is_some_and(|(x, _)| x == a);
        let (is_after, is_before) = (before(end, to), before(to, from));
        // Text goes nowhere inside of itself, and a copy can stand right beside it.
        if !(is_after || is_before) || (!copy && (to == from || to == end)) {
            return Ok(());
        }
        let Some(clip) = self.copy() else { return Ok(()) };
        // How much comes after the place in its paragraph. That stays, also when text before it goes.
        let rest = snap.para(to.para).map_or(0, |p| p.len().saturating_sub(to.at));
        let crossing = self.crossing(selection);
        self.dress_near(|e, new| {
            let mut to = to;
            if !copy {
                let gone = crossing.delete(e, selection)?;
                if is_after && to.para == end.para {
                    // It is one paragraph with where the text was, unless a section ends in between.
                    let para = if matches!(crossing, Crossing::Apart(..)) { to.para } else { gone.para };
                    to = Pos { para, at: e.para(para)?.len().saturating_sub(rest) };
                }
            }
            *new = e.paste_whole(to, &clip)?;
            Ok(())
        })
    }

    /// The same to a point on a page.
    pub fn drop_selection(&mut self, page: usize, x: f32, y: f32, copy: bool) -> Result<(), Error> {
        let Some((to, _)) = self.under(page, x, y) else { return Ok(()) };
        self.near = page;
        self.move_selection(to, copy)
    }

    /// Pastes plain text. Each line becomes a paragraph.
    pub fn paste_text(&mut self, text: &str) -> Result<(), Error> {
        self.let_go();
        let (letters, pen) = (self.letters(), self.pen());
        // Other programs have more ways to end a line.
        let text = text.replace("\r\n", "\n").replace(['\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'], "\n");
        self.change(|e, mut at| {
            for (i, line) in text.split('\n').enumerate() {
                if i > 0 {
                    at = pen.split(e, at)?;
                }
                at = pen.fill(e, at, |e| pen.write(e, at, line, letters.as_ref()))?;
            }
            Ok(at)
        })
    }

    pub fn can_undo(&self) -> bool {
        self.doc.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.doc.can_redo()
    }
    pub fn undo(&mut self) -> Result<(), Error> {
        self.composed = None;
        let s = self.doc.undo().map_err(Error::Edit)?;
        self.show(s);
        Ok(())
    }
    pub fn redo(&mut self) -> Result<(), Error> {
        self.composed = None;
        let s = self.doc.redo().map_err(Error::Edit)?;
        self.show(s);
        Ok(())
    }
}
