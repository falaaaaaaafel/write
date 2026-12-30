//! Changing a document. Each call to [`Document::edit`] is one step for undo.
use crate::{
    Document, Error, NoteKind, Result,
    citing::Citer,
    clip::Clip,
    document::{Sheets, Snapshot},
    format::Formats,
    fresh::Moved,
    model::*,
    notes::is_number,
    noting::staying,
    order,
    package::Package,
    refs::Pages,
    store::{self, Item, items_of},
    xml::{El, parse_fragment},
};
use loro::{LoroMap, LoroText, LoroTree, TreeID, TreeParentId};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

/// A place between two characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pos {
    pub para: NodeId,
    /// Counted in characters, objects included.
    pub at: usize,
}

/// A selection. The caret is at `head`; both ends are equal when nothing is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Pos,
    pub head: Pos,
}

impl Selection {
    pub fn caret(at: Pos) -> Self {
        Selection { anchor: at, head: at }
    }
    pub fn is_caret(&self) -> bool {
        self.anchor == self.head
    }
}

/// Definitions before and after a step, when it changed them.
type SheetChange = Option<(Sheets, Sheets)>;

/// What one step changed in one story: `old` stood where `new` stands now.
struct Change {
    story: usize,
    at: usize,
    old: Vec<Block>,
    new: Vec<Block>,
}

/// One entry in the undo list. Typing adds to the same entry until something else happens.
struct Step {
    typing: bool,
    /// One after the other.
    changes: Vec<Change>,
    sheets: SheetChange,
    before: Option<Selection>,
    after: Option<Selection>,
    /// What fields show was brought up to date after it, which counts as part of it.
    fresh: Fresh,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fresh {
    /// Not since anything was changed.
    No,
    /// Some of it was typed after that was done.
    Once,
    Yes,
}

impl Change {
    fn undone(&self) -> Change {
        Change { story: self.story, at: self.at, old: self.new.clone(), new: self.old.clone() }
    }
}

impl Step {
    /// Does it again, or takes it back.
    fn replay(&self, forward: bool, stories: &mut [Arc<Story>], sheets: &mut Sheets) {
        for n in 0..self.changes.len() {
            let c = &self.changes[if forward { n } else { self.changes.len() - 1 - n }];
            let (from, to) = if forward { (&c.old, &c.new) } else { (&c.new, &c.old) };
            Arc::make_mut(&mut stories[c.story]).blocks.splice(c.at..c.at + from.len(), to.iter().cloned());
        }
        if let Some((old, new)) = &self.sheets {
            *sheets = if forward { new } else { old }.clone();
        }
    }
}

/// Undo history, kept as the parts of the document that each step replaced.
///
/// The store has an undo of its own, but it loses formatting when deleted text comes back.
#[derive(Default)]
pub(crate) struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
}

/// More steps than anyone goes back, few enough to stay small in memory.
const MAX_STEPS: usize = 5000;

/// The blocks that went from one state of a document to another, and those that came.
pub(crate) fn exchanged(before: &Snapshot, after: &Snapshot) -> (Vec<Block>, Vec<Block>) {
    let (old, new): (Vec<_>, Vec<_>) = changes(before, after).into_iter().map(|c| (c.old, c.new)).unzip();
    (old.concat(), new.concat())
}

fn changes(before: &Snapshot, after: &Snapshot) -> Vec<Change> {
    let mut out = Vec::new();
    // A part that this step made is there from before it, but without the notes.
    let new: Vec<_> = after.stories[before.stories.len()..].iter().map(staying).collect();
    for (story, (a, b)) in before.stories.iter().chain(&new).zip(&after.stories).enumerate() {
        if Arc::ptr_eq(a, b) {
            continue;
        }
        let (a, b) = (&a.blocks, &b.blocks);
        let at = a.iter().zip(b).take_while(|(x, y)| x.same(y)).count();
        let tail = a[at..].iter().rev().zip(b[at..].iter().rev()).take_while(|(x, y)| x.same(y)).count();
        out.push(Change { story, at, old: a[at..a.len() - tail].to_vec(), new: b[at..b.len() - tail].to_vec() });
    }
    out
}

impl Document {
    /// Runs `f` as one undoable step and returns the selection it leaves.
    ///
    /// If `f` fails, everything it did is taken back.
    pub fn edit(
        &mut self,
        before: Option<Selection>,
        f: impl FnOnce(&mut Editor) -> Result<Option<Selection>>,
    ) -> Result<Option<Selection>> {
        self.step(before, false, f)
    }

    /// Like [`Self::edit`] for typed characters, which undo together as one step.
    pub fn edit_typing(
        &mut self,
        before: Option<Selection>,
        f: impl FnOnce(&mut Editor) -> Result<Option<Selection>>,
    ) -> Result<Option<Selection>> {
        self.step(before, true, f)
    }

    /// Ends the current stretch of typing, so what follows is undone separately.
    pub fn break_typing(&mut self) {
        if let Some(s) = self.history.done.last_mut() {
            s.typing = false;
        }
    }

    fn step(
        &mut self,
        before: Option<Selection>,
        typing: bool,
        f: impl FnOnce(&mut Editor) -> Result<Option<Selection>>,
    ) -> Result<Option<Selection>> {
        let (after, changes, sheets) = self.run(f)?;
        if changes.is_empty() && sheets.is_none() {
            return Ok(after);
        }
        self.history.undone.clear();
        // Typing extends the last step when it replaces exactly the blocks that step made.
        if typing
            && sheets.is_none()
            && let Some(last) = self.history.done.last_mut()
            && last.typing
            && let [c] = &changes[..]
        {
            // Bringing fields up to date can have changed anything in between.
            let since = last.fresh != Fresh::No;
            if (last.changes.len() == 1 || since)
                && let Some(l) = last.changes.last_mut()
                && (l.story, l.at, l.new.len()) == (c.story, c.at, c.old.len())
            {
                l.new = c.new.clone();
                (last.after, last.fresh) = (after, last.fresh.min(Fresh::Once));
                return Ok(after);
            }
            if since {
                last.changes.extend(changes);
                (last.after, last.fresh) = (after, Fresh::Once);
                return Ok(after);
            }
        }
        self.history.done.push(Step { typing, changes, sheets, before, after, fresh: Fresh::No });
        if self.history.done.len() > MAX_STEPS {
            self.history.done.remove(0);
        }
        Ok(after)
    }

    /// Runs `f`, and tells what it changed. If it fails, all of that is taken back.
    fn run<T>(&mut self, f: impl FnOnce(&mut Editor) -> Result<T>) -> Result<(T, Vec<Change>, SheetChange)> {
        let was = self.snapshot().clone();
        let result = f(&mut Editor { doc: self });
        self.commit()?;
        let out = match result {
            Ok(a) => a,
            Err(e) => {
                let new = self.snapshot().stories[was.stories.len()..].iter().map(staying);
                let want: Vec<_> = was.stories.iter().cloned().chain(new).collect();
                self.restore(&want, &was.sheets())?;
                return Err(e);
            }
        };
        let mut now = self.snapshot().clone();
        let mut changed = changes(&was, &now);
        // A note is of no use without the reference to it.
        let (mut gone, mut new) = (Vec::new(), Vec::new());
        for c in changed.iter().filter(|c| c.story == 0) {
            gone.extend(&c.old);
            new.extend(&c.new);
        }
        if (Editor { doc: self }).drop_notes(&gone, &new)? {
            self.commit()?;
            now = self.snapshot().clone();
            changed = changes(&was, &now);
        }
        let sheets = (was.sheets() != now.sheets()).then(|| (was.sheets(), now.sheets()));
        Ok((out, changed, sheets))
    }

    /// Whether anything was changed since the fields were brought up to date. A document that was only opened
    /// is left as it is.
    pub fn is_stale(&self) -> bool {
        self.history.done.last().is_some_and(|s| s.fresh != Fresh::Yes)
    }

    /// Says that the fields are up to date with the last step.
    pub fn settle(&mut self) {
        if let Some(s) = self.history.done.last_mut() {
            s.fresh = Fresh::Yes;
        }
        self.settled = Some(self.snapshot().clone());
    }

    /// The document as it was when its citations were up to date last.
    fn settled(&self) -> Arc<Snapshot> {
        self.settled.clone().unwrap_or_else(|| self.before_last())
    }

    /// The document as it was before the last step, or before all steps whose fields are still to be brought up to
    /// date.
    fn before_last(&self) -> Arc<Snapshot> {
        let now = self.snapshot();
        let (mut stories, mut sheets) = (now.stories.clone(), now.sheets());
        for step in self.history.done.iter().rev().take_while(|s| s.fresh != Fresh::Yes) {
            step.replay(false, &mut stories, &mut sheets);
        }
        Arc::new(now.with(stories, sheets))
    }

    /// Brings what fields show up to date, as part of the last step. See [`Editor::freshen`].
    pub fn freshen(&mut self, formats: &Formats, pages: Pages, anew: Option<Pos>) -> Result<Vec<Moved>> {
        let was = self.settled();
        let mut moved = self.freshen_part(|e| e.freshen_cites(Some(&was)))?;
        moved.extend(self.freshen_part(|e| e.hand_on_authorities(formats, &was))?);
        self.settled = Some(self.snapshot().clone());
        moved.extend(self.freshen_part(|e| e.freshen(formats, pages, anew))?);
        Ok(moved)
    }

    fn freshen_part(&mut self, f: impl FnOnce(&mut Editor) -> Result<Vec<Moved>>) -> Result<Vec<Moved>> {
        let (moved, changes, sheets) = self.run(f)?;
        if changes.is_empty() && sheets.is_none() {
            return Ok(moved);
        }
        // What was undone begins from the document as it was before this.
        if let Some(next) = self.history.undone.last_mut() {
            next.changes.splice(0..0, changes.iter().rev().map(Change::undone));
            if let Some((old, new)) = &sheets {
                let end = next.sheets.take().map_or_else(|| old.clone(), |s| s.1);
                next.sheets = Some((new.clone(), end));
            }
            next.before = next.before.map(|s| Moved::selection(&moved, s));
        }
        if let Some(last) = self.history.done.last_mut() {
            last.changes.extend(changes);
            if let Some((old, new)) = sheets {
                let from = last.sheets.take().map_or(old, |s| s.0);
                last.sheets = Some((from, new));
            }
            last.after = last.after.map(|s| Moved::selection(&moved, s));
            last.fresh = last.fresh.max(Fresh::Once);
        }
        Ok(moved)
    }

    pub fn can_undo(&self) -> bool {
        !self.history.done.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.history.undone.is_empty()
    }

    /// How many steps can be undone.
    pub fn steps(&self) -> usize {
        self.history.done.len()
    }

    /// Makes one step of all that were taken since there were `since` of them.
    pub fn join_steps(&mut self, since: usize) {
        let mut all = self.history.done.drain(since.min(self.history.done.len())..);
        let Some(mut one) = all.next() else { return };
        for next in all {
            one.changes.extend(next.changes);
            one.sheets = match (one.sheets, next.sheets) {
                (Some((from, _)), Some((_, to))) => Some((from, to)),
                (a, b) => a.or(b),
            };
            (one.after, one.fresh) = (next.after, next.fresh);
        }
        one.typing = false;
        self.history.done.push(one);
    }

    /// Takes back the last step as if it had never been: it cannot be done again.
    pub fn withdraw(&mut self) -> Result<Option<Selection>> {
        let selection = self.undo()?;
        self.history.undone.pop();
        Ok(selection)
    }

    /// Takes back the last step and returns the selection from before it.
    pub fn undo(&mut self) -> Result<Option<Selection>> {
        let Some(mut step) = self.history.done.pop() else { return Ok(None) };
        step.typing = false;
        self.replay(&step, false)?;
        let selection = step.before;
        self.history.undone.push(step);
        Ok(selection)
    }

    pub fn redo(&mut self) -> Result<Option<Selection>> {
        let Some(step) = self.history.undone.pop() else { return Ok(None) };
        self.replay(&step, true)?;
        let selection = step.after;
        self.history.done.push(step);
        Ok(selection)
    }

    fn replay(&mut self, step: &Step, forward: bool) -> Result<()> {
        let (mut stories, mut sheets) = (self.snapshot().stories.clone(), self.snapshot().sheets());
        step.replay(forward, &mut stories, &mut sheets);
        self.settled = None;
        self.restore(&stories, &sheets)
    }
}

impl Snapshot {
    /// Puts the two ends of a selection in document order.
    pub fn ordered(&self, s: Selection) -> Option<(Pos, Pos)> {
        let first = if s.anchor.para == s.head.para {
            s.anchor.at <= s.head.at
        } else {
            let hit = |p: &Arc<Para>| (p.id == s.anchor.para || p.id == s.head.para).then_some(p.id == s.anchor.para);
            self.stories.iter().find_map(|st| st.find_para(hit))?
        };
        Some(if first { (s.anchor, s.head) } else { (s.head, s.anchor) })
    }
    pub fn para(&self, id: NodeId) -> Option<&Arc<Para>> {
        self.stories.iter().find_map(|s| s.para(id))
    }

    /// The selection with the links, bookmarks and the like that are around exactly what is in it.
    pub fn with_pairs(&self, s: Selection) -> Selection {
        let Some((from, to)) = self.ordered(s).filter(|_| !s.is_caret()) else { return s };
        let (Some(first), Some(last)) = (self.para(from.para), self.para(to.para)) else { return s };
        let (start, end) = if from.para == to.para {
            let r = with_pairs(first, from.at..to.at);
            (r.start, r.end)
        } else {
            (with_pairs(first, from.at..first.len()).start, with_pairs(last, 0..to.at).end)
        };
        let (from, to) = (Pos { at: start, ..from }, Pos { at: end, ..to });
        let forward = self.ordered(s).is_some_and(|(first, _)| first == s.anchor);
        if forward { Selection { anchor: from, head: to } } else { Selection { anchor: to, head: from } }
    }
}

/// `range` with the links, bookmarks, comments and the like around exactly this part of a paragraph.
/// Nobody can see on which side of them a selection ends.
fn with_pairs(p: &Para, range: Range<usize>) -> Range<usize> {
    let objects: HashMap<usize, &Obj> = p.spans().filter_map(|(at, r)| Some((at, r.obj.as_ref()?))).collect();
    let unseen = |at: &usize| objects.get(at).is_some_and(|o| half(o).is_some() || o.name() == "w:commentReference");
    let before = (0..range.start).rev().take_while(unseen).count();
    let after = (range.end..p.len()).take_while(unseen).count();
    let reach = range.start - before..range.end + after;
    let mut out = range.clone();
    let mut open: Vec<(String, usize)> = Vec::new();
    for at in reach {
        let Some(o) = objects.get(&at) else { continue };
        match half(o) {
            Some(Half::Open(k)) => open.push((k, at)),
            Some(Half::Close(k)) => {
                let Some(i) = open.iter().rposition(|(o, _)| *o == k) else { continue };
                let start = open.remove(i).1;
                if start < range.end && at >= range.start {
                    out = out.start.min(start)..out.end.max(at + 1);
                }
            }
            // This stands after what the comment is about.
            None if o.name() == "w:commentReference" && at == out.end && out.end > range.end => out.end += 1,
            _ => {}
        }
    }
    out
}

/// Which pair an object belongs to, and whether it opens or closes it.
enum Half {
    Open(String),
    Inner,
    Close(String),
}

fn half(o: &Obj) -> Option<Half> {
    let id = || o.el().and_then(|e| e.attr("w:id").map(str::to_string)).unwrap_or_default();
    match (o.kind, o.name()) {
        (ObjKind::Open, _) => Some(Half::Open("wrap".into())),
        (ObjKind::Close, _) => Some(Half::Close("wrap".into())),
        (_, "w:fldChar") => Some(match o.nests() {
            1 => Half::Open("field".into()),
            -1 => Half::Close("field".into()),
            _ => Half::Inner,
        }),
        (_, "w:instrText") => Some(Half::Inner),
        (ObjKind::Beside, n) if n.ends_with("Start") => Some(Half::Open(format!("{}{}", &n[..n.len() - 5], id()))),
        (ObjKind::Beside, n) if n.ends_with("End") => Some(Half::Close(format!("{}{}", &n[..n.len() - 3], id()))),
        _ => None,
    }
}

/// The pairs inside a paragraph that must stay whole: links, fields, bookmarks and the like. And the number of a note.
/// Returns the parts of `range` that can go without breaking one.
pub(crate) fn deletable(p: &Para, range: Range<usize>) -> Vec<Range<usize>> {
    let mut keep: HashSet<usize> = HashSet::new();
    let mut open: Vec<(String, usize)> = Vec::new();
    // Field internals wait for the field to end inside the range.
    let mut inner: Vec<usize> = Vec::new();
    for (at, r) in p.spans() {
        if !range.contains(&at) {
            continue;
        }
        // The number of a note stays as long as the note.
        if r.obj.as_ref().is_some_and(|o| is_number(o.name())) {
            keep.insert(at);
        }
        match r.obj.as_ref().and_then(half) {
            Some(Half::Open(k)) => open.push((k, at)),
            Some(Half::Inner) => inner.push(at),
            Some(Half::Close(k)) => match open.iter().rposition(|(o, _)| *o == k) {
                Some(i) => {
                    let start = open.remove(i).1;
                    if k == "field" {
                        inner.retain(|n| *n < start);
                    }
                }
                None => {
                    keep.insert(at);
                }
            },
            None => {}
        }
    }
    keep.extend(open.into_iter().map(|(_, at)| at).chain(inner));
    let mut out = Vec::new();
    let mut from = range.start;
    let mut kept: Vec<_> = keep.into_iter().collect();
    kept.sort_unstable();
    for k in kept.into_iter().chain([range.end]) {
        if from < k {
            out.push(from..k);
        }
        from = k + 1;
    }
    out
}

/// The changes available inside [`Document::edit`].
pub struct Editor<'a> {
    doc: &'a mut Document,
}

impl Editor<'_> {
    /// Everything there is, to take a part of it to another place.
    pub(crate) fn all_of_it(&self) -> Clip {
        let near = self.snapshot().body().blocks.first().map_or(NodeId::NONE, Block::id);
        Clip::nothing(self.doc, near)
    }

    pub fn snapshot(&self) -> &Arc<Snapshot> {
        self.doc.snapshot()
    }

    pub(crate) fn node(&self, id: NodeId) -> Result<(LoroTree, TreeID)> {
        self.doc.node(id)
    }
    fn text(&self, id: NodeId) -> Result<LoroText> {
        let (tree, at) = self.doc.node(id)?;
        store::text_of(&tree, at)
    }
    fn meta(&self, id: NodeId) -> Result<LoroMap> {
        let (tree, at) = self.doc.node(id)?;
        Ok(tree.get_meta(at)?)
    }

    /// The paragraphs in a cell or a note as they are right now.
    pub fn paras_in(&mut self, id: NodeId) -> Result<Vec<NodeId>> {
        let mut out = Vec::new();
        for kid in self.kids_of(id)? {
            if self.text(kid).is_ok() { out.push(kid) } else { out.extend(self.paras_in(kid)?) }
        }
        Ok(out)
    }

    /// The paragraph as it is right now, including changes made earlier in this edit.
    pub fn para(&self, id: NodeId) -> Result<Para> {
        let (tree, at) = self.doc.node(id)?;
        store::read_para(&tree, at, id)
    }

    /// The formatting that text typed at `pos` takes on.
    pub fn typing_props(&self, pos: Pos) -> Result<Props> {
        Ok(typing_props(&self.para(pos.para)?, pos.at))
    }

    /// Inserts text and returns the position after it. `\n` is a line break, not a new paragraph.
    pub fn insert_text(&mut self, pos: Pos, text: &str, props: Option<&Props>) -> Result<Pos> {
        let props = match props {
            Some(p) => p.clone(),
            None => self.typing_props(pos)?,
        };
        let items: Vec<Item> = text
            .chars()
            .filter(|c| crate::xml::legal(*c) && !matches!(c, '\r' | &OBJECT))
            .map(|ch| Item { ch, props: props.clone(), obj: None })
            .collect();
        self.insert_items(pos, &items)
    }

    /// Inserts an object such as an image, written as the element that goes inside a run.
    pub fn insert_object(&mut self, pos: Pos, kind: ObjKind, xml: &str) -> Result<Pos> {
        let props = self.typing_props(pos)?;
        self.insert_items(pos, &[Item { ch: OBJECT, props, obj: Some(Obj { kind, xml: xml.into() }) }])
    }

    pub(crate) fn insert_items(&mut self, pos: Pos, items: &[Item]) -> Result<Pos> {
        store::put_items(&self.text(pos.para)?, pos.at, items)?;
        Ok(Pos { at: pos.at + items.len(), ..pos })
    }

    /// Replaces the object at `pos`, for example after an image is resized.
    pub fn replace_object(&mut self, pos: Pos, xml: &str) -> Result<()> {
        let p = self.para(pos.para)?;
        let run = p
            .run_at(pos.at)
            .filter(|r| r.obj.is_some())
            .ok_or_else(|| Error::Edit("there is no object here".into()))?;
        let obj = run.obj.as_ref().map(|o| Obj { kind: o.kind, xml: xml.into() });
        let item = Item { ch: OBJECT, props: run.props.clone(), obj };
        self.text(pos.para)?.delete(pos.at, 1)?;
        self.insert_items(pos, &[item]).map(drop)
    }

    /// Takes one object out of the text, also when it is half of a pair.
    pub(crate) fn take_object(&mut self, pos: Pos) -> Result<()> {
        Ok(self.text(pos.para)?.delete(pos.at, 1)?)
    }

    /// Deletes a part of a paragraph and returns where it was. That can be further ahead than it began,
    /// when a link that lost its last letter goes too.
    pub(crate) fn delete_in(&mut self, id: NodeId, range: Range<usize>) -> Result<usize> {
        let p = self.para(id)?;
        let text = self.text(id)?;
        let mut end = range.end.min(p.len());
        for r in deletable(&p, range.start..end).into_iter().rev() {
            text.delete(r.start, r.len())?;
            end -= r.len();
        }
        self.prune(id, range.start.min(end)..end)
    }

    /// Removes links and the like that no longer hold anything, where something was deleted. Those that
    /// were empty elsewhere stay, and so do content controls. Returns where the range begins now.
    fn prune(&mut self, id: NodeId, at: Range<usize>) -> Result<usize> {
        let (mut from, mut to) = (at.start, at.end);
        while let Some(first) = self.prune_one(id, from..to)? {
            let before = |at: usize| usize::from(first < at) + usize::from(first + 1 < at);
            (from, to) = (from - before(from), to - before(to));
        }
        Ok(from)
    }

    /// The same for the first of them. Returns where it was; it takes two places.
    pub(crate) fn prune_one(&mut self, id: NodeId, at: Range<usize>) -> Result<Option<usize>> {
        let p = self.para(id)?;
        let spans: Vec<_> = p.spans().collect();
        let empty = spans.windows(2).find(|w| {
            let kind = |i: usize| w[i].1.obj.as_ref().map(|o| (o.kind, o.name() != "w:sdt"));
            (at.start..=at.end).contains(&w[1].0)
                && kind(0) == Some((ObjKind::Open, true))
                && kind(1).is_some_and(|k| k.0 == ObjKind::Close)
        });
        let first = empty.map(|w| w[0].0);
        if let Some(first) = first {
            self.text(id)?.delete(first, 2)?;
        }
        Ok(first)
    }

    /// Puts text in the place of other text in one paragraph. Links around it and what stands between
    /// its letters, such as a note or a picture, stay, and so does what a tracked change took out. Returns the
    /// position after the new text.
    pub fn replace_text(&mut self, from: Pos, to: usize, new: &str, props: Option<&Props>) -> Result<Pos> {
        let p = self.para(from.para)?;
        let mut parts: Vec<Range<usize>> = Vec::new();
        for (at, r) in p.standing() {
            let part = at.max(from.at)..(at + r.len).min(to);
            match parts.last_mut() {
                _ if part.is_empty() => {}
                Some(last) if last.end == part.start => last.end = part.end,
                _ => parts.push(part),
            }
        }
        let Some(first) = parts.first().cloned() else { return self.insert_text(from, new, props) };
        let text = self.text(from.para)?;
        parts[1..].iter().rev().try_for_each(|r| text.delete(r.start, r.len()))?;
        let start = Pos { at: first.start, ..from };
        let end = self.insert_text(start, new, props)?;
        text.delete(end.at, first.len())?;
        let len = end.at - start.at;
        let gone: usize = parts.iter().map(|r| r.len()).sum();
        let at = self.prune(from.para, start.at..to.min(p.len()) + len - gone)?;
        Ok(Pos { at: at + len, ..from })
    }

    /// Deletes everything between two positions, given in document order. Paragraphs that end up
    /// side by side are joined; tables are only removed when they lie wholly inside.
    pub fn delete(&mut self, from: Pos, to: Pos) -> Result<Pos> {
        if from.para == to.para {
            return Ok(Pos { at: self.delete_in(from.para, from.at..to.at)?, ..from });
        }
        let snap = self.snapshot().clone();
        let story = snap.stories.iter().find(|s| s.para(from.para).is_some()).cloned();
        let story = story.ok_or_else(|| Error::Edit("the selection is outside the document".into()))?;
        let (from, after) = self.empty_between(&story.blocks, from, to)?;
        let ((tree, a), (_, b)) = (self.doc.node(from.para)?, self.doc.node(to.para)?);
        if tree.parent(a) == tree.parent(b) {
            let kept = self.para(from.para)?.len() + self.para(to.para)?.len().saturating_sub(after);
            self.join(from.para, to.para)?;
            // What began in the one and ended in the other, such as a table of contents, is whole now and goes.
            return Ok(Pos { at: self.delete_in(from.para, from.at..kept)?, ..from });
        }
        self.gather(from, to.para, after)
    }

    /// Takes away what is between places in two paragraphs, but not these themselves nor the marks of fields that
    /// have an end elsewhere. Returns where that was, and how much the second paragraph has after it.
    pub(crate) fn empty_between(&mut self, blocks: &[Block], from: Pos, to: Pos) -> Result<(Pos, usize)> {
        let from = Pos { at: self.delete_in(from.para, from.at..usize::MAX)?, ..from };
        let loose = self.sweep(blocks, from.para, to.para)?;
        let after = self.para(to.para)?.len().saturating_sub(to.at);
        self.delete_in(to.para, 0..to.at)?;
        self.put_loose(from.para, &loose)?;
        Ok((from, after))
    }

    /// Puts marks of fields that `sweep` returned at the end of a paragraph.
    pub(crate) fn put_loose(&mut self, para: NodeId, loose: &[Item]) -> Result<()> {
        if loose.is_empty() {
            return Ok(());
        }
        let at = self.para(para)?.len();
        self.insert_items(Pos { para, at }, loose).map(drop)
    }

    /// What was between `from` and the last `after` characters of another paragraph is gone, and both paragraphs stay.
    /// The marks of fields that had to be left there come together at `from`, and those of fields that are whole then
    /// go. Returns where that was.
    pub(crate) fn gather(&mut self, from: Pos, to: NodeId, after: usize) -> Result<Pos> {
        let p = self.para(to)?;
        let left = p.len().saturating_sub(after);
        let marks: Vec<(usize, Item)> =
            items_of(&p, 0).into_iter().take(left).enumerate().filter(|(_, i)| i.of_field()).collect();
        for (at, _) in marks.iter().rev() {
            self.take_object(Pos { para: to, at: *at })?;
        }
        self.put_loose(from.para, &marks.into_iter().map(|m| m.1).collect::<Vec<_>>())?;
        Ok(Pos { at: self.delete_in(from.para, from.at..usize::MAX)?, ..from })
    }

    /// The marks of fields in these paragraphs, tables and the like that belong to fields with an end elsewhere.
    pub(crate) fn loose_in(&mut self, blocks: &[NodeId]) -> Result<Vec<Item>> {
        let (mut loose, mut open) = (Vec::new(), Vec::new());
        for id in blocks {
            let paras = if self.is_para(*id)? { vec![*id] } else { self.paras_in(*id)? };
            for para in paras {
                for item in items_of(&self.para(para)?, 0).into_iter().filter(Item::of_field) {
                    match item.obj.as_ref().map_or(0, Obj::nests) {
                        1 => open.push(loose.len()),
                        // One that is all in there leaves nothing.
                        -1 if let Some(from) = open.pop() => {
                            loose.truncate(from);
                            continue;
                        }
                        _ => {}
                    }
                    loose.push(item);
                }
            }
        }
        Ok(loose)
    }

    /// Takes away everything between two paragraphs, but not those themselves. What is left of the first
    /// one must be known by then. Returns the marks of fields that went although the fields began or end elsewhere.
    pub(crate) fn sweep(&mut self, blocks: &[Block], from: NodeId, to: NodeId) -> Result<Vec<Item>> {
        let mut state = Sweep { from, to, inside: false, remove: vec![], clear: vec![] };
        state.walk(blocks);
        for id in state.clear {
            self.delete_in(id, 0..usize::MAX)?;
        }
        let (mut lost, loose) = (Vec::new(), self.loose_in(&state.remove)?);
        for id in state.remove {
            if let Some(end) = self.end_in(id)? {
                lost.extend(self.para(end)?.props.el("sectPr"));
            }
            self.remove(id)?;
        }
        self.hand_on(&lost, from, to)?;
        Ok(loose)
    }

    /// Appends paragraph `b` to `a` and removes `b`.
    pub(crate) fn join(&mut self, a: NodeId, b: NodeId) -> Result<()> {
        let first = self.para(a)?;
        if let Some(lost) = first.props.el("sectPr") {
            self.set_prop(a, "sectPr", None)?;
            self.hand_on(&[lost], a, b)?;
        }
        let second = self.para(b)?;
        let items = items_of(&second, 0);
        store::put_items(&self.text(a)?, first.len(), &items)?;
        let base = if first.is_empty() { &second } else { &first };
        // The mark that remains is the second one, and it holds the section break if there is one.
        let props = base.props.with("sectPr", second.props.get("sectPr"));
        self.set_props(a, &props)?;
        self.remove(b)
    }

    /// Ends the paragraph at `pos` and returns the start of the new one.
    pub fn split(&mut self, pos: Pos) -> Result<Pos> {
        let p = self.para(pos.para)?;
        let (tree, node) = self.doc.node(pos.para)?;
        let parent = tree.parent(node).unwrap_or(TreeParentId::Root);
        let siblings = tree.children(parent).unwrap_or_default();
        let index = siblings.iter().position(|n| *n == node).unwrap_or(siblings.len());
        let mut make = |at: usize| -> Result<NodeId> {
            let new = tree.create_at(parent, at)?;
            let meta = tree.get_meta(new)?;
            meta.insert("k", "p")?;
            meta.insert_container("t", LoroText::new())?;
            Ok(self.doc.name_beside(pos.para, new))
        };
        if pos.at == 0 && !p.is_empty() {
            let id = make(index)?;
            self.set_props(id, &p.props.with("sectPr", None))?;
            return Ok(pos);
        }
        // Links that run across the split are closed before it and opened again after it.
        let (mut open, mut closing) = (Vec::new(), Vec::new());
        for (at, r) in p.spans() {
            let Some(o) = &r.obj else { continue };
            match (o.kind, at < pos.at) {
                (ObjKind::Open, true) => open.push(o.clone()),
                (ObjKind::Close, true) => drop(open.pop()),
                (ObjKind::Open, false) => closing.push(None),
                (ObjKind::Close, false) => {
                    if closing.last().is_some_and(Option::is_none) {
                        closing.pop();
                    } else {
                        closing.push(Some(o.clone()));
                    }
                }
                _ => {}
            }
        }
        let marker = |o: Obj| Item { ch: OBJECT, props: Props::default(), obj: Some(o) };
        let mut tail: Vec<Item> = open.iter().cloned().map(marker).collect();
        let start = tail.len();
        tail.extend(items_of(&p, pos.at));
        let id = make(index + 1)?;
        // An empty paragraph goes on with the letters of the text before it.
        let props = match pos.at == p.len() && !p.is_empty() {
            true => p.props.with("rPr", mark_props(&typing_props(&p, pos.at)).as_deref()),
            false => p.props.clone(),
        };
        self.set_props(id, &props)?;
        store::put_items(&self.text(id)?, 0, &tail)?;
        let text = self.text(pos.para)?;
        text.delete(pos.at, p.len() - pos.at)?;
        let ends: Vec<Item> = closing.into_iter().flatten().take(open.len()).map(marker).collect();
        store::put_items(&text, pos.at, &ends)?;
        self.prune(pos.para, pos.at..pos.at)?;
        if p.props.has("sectPr") {
            self.set_props(pos.para, &p.props.with("sectPr", None))?;
        }
        Ok(Pos { para: id, at: self.prune(id, start..start)? })
    }

    /// Gives the letters in a range new properties, made from those they have. Objects that stand
    /// between letters, such as bookmarks, are passed over.
    pub fn restyle(&mut self, id: NodeId, range: Range<usize>, mut f: impl FnMut(&Run) -> Props) -> Result<()> {
        let p = self.para(id)?;
        // Letters side by side that change in the same way are changed in one go.
        let mut steps: Vec<(Range<usize>, String, Option<String>)> = Vec::new();
        for (at, r) in p.spans() {
            let part = at.max(range.start)..(at + r.len).min(range.end);
            if part.is_empty() || r.obj.as_ref().is_some_and(|o| o.kind != ObjKind::InRun) {
                continue;
            }
            let new = f(r);
            let gone = r.props.iter().filter(|(k, _)| !new.has(k)).map(|(k, _)| (k, None));
            let set = new.iter().filter(|(k, v)| r.props.get(k) != Some(v)).map(|(k, v)| (k, Some(v)));
            for (k, v) in gone.chain(set) {
                let before = steps.iter_mut().rev().find(|s| s.0.end == part.start && s.1 == k && s.2.as_deref() == v);
                match before {
                    Some(s) => s.0.end = part.end,
                    None => steps.push((part.clone(), k.into(), v.map(str::to_string))),
                }
            }
        }
        let text = self.text(id)?;
        for (range, key, value) in steps {
            match value {
                Some(v) => text.mark(range, &key, v)?,
                None => text.unmark(range, &key)?,
            }
        }
        Ok(())
    }

    /// Gives the mark at the end of a paragraph new properties, made from those it has. They set how
    /// its number looks, and how text looks that is typed when there is none.
    pub fn restyle_mark(&mut self, id: NodeId, f: impl FnOnce(&Props) -> Props) -> Result<()> {
        let old = store::meta_props(&self.meta(id)?).el("rPr").map_or_else(Props::default, |e| props_of(&e));
        let new = f(&old);
        if new == old { Ok(()) } else { self.set_prop(id, "rPr", mark_props(&new).as_deref()) }
    }

    /// Sets one property of a paragraph, table, row or cell, or clears it with `None`.
    pub fn set_prop(&mut self, id: NodeId, key: &str, xml: Option<&str>) -> Result<()> {
        let meta = self.meta(id)?;
        let name = format!("p.{key}");
        match xml {
            Some(x) => meta.insert(&name, x)?,
            None if meta.get(&name).is_some() => meta.delete(&name)?,
            None => {}
        }
        Ok(())
    }

    /// Gives a paragraph, table, row or cell exactly these properties.
    pub fn set_props(&mut self, id: NodeId, props: &Props) -> Result<()> {
        let now = store::meta_props(&self.meta(id)?);
        for (k, _) in now.iter().filter(|(k, _)| !props.has(k)) {
            self.set_prop(id, k, None)?;
        }
        for (k, v) in props.iter().filter(|(k, v)| now.get(k) != Some(v)) {
            self.set_prop(id, k, Some(v))?;
        }
        Ok(())
    }

    /// Replaces the XML of a block that is kept whole, a table's column grid, or the final page setup.
    pub fn set_shell(&mut self, id: NodeId, xml: &str) -> Result<()> {
        Ok(self.meta(id)?.insert("s", xml)?)
    }

    /// The XML of a block that is kept whole, such as the final page setup.
    pub(crate) fn raw(&self, id: NodeId) -> Result<Option<String>> {
        let xml = self.meta(id)?.get("s").and_then(|v| v.into_value().ok()).and_then(|v| v.into_string().ok());
        Ok(xml.map(|s| s.to_string()))
    }
    pub(crate) fn last_block(&mut self, near: NodeId) -> Result<NodeId> {
        self.doc.last_block(near)
    }
    pub(crate) fn add_story(&mut self, kind: &str, root: &str, body: &str) -> Result<(String, NodeId)> {
        self.doc.add_story(kind, root, body)
    }
    pub(crate) fn copy_story(&mut self, part: &str, kind: &str) -> Result<(String, NodeId)> {
        self.doc.copy_story(part, kind)
    }
    pub(crate) fn add_note(&mut self, kind: NoteKind, id: i64, content: &str) -> Result<NodeId> {
        self.doc.add_note(kind, id, content)
    }
    pub(crate) fn free_note(&mut self, kind: NoteKind) -> Result<i64> {
        self.doc.free_note(kind)
    }

    pub(crate) fn lines_above(&mut self, kind: NoteKind) -> Result<[NodeId; 2]> {
        self.doc.lines_above(kind)
    }

    pub(crate) fn part_of(&self, id: NodeId) -> Option<String> {
        self.doc.part_of(id)
    }

    /// The document as it was before the last step whose fields are still to be brought up to date.
    pub(crate) fn before_last(&self) -> Arc<Snapshot> {
        self.doc.before_last()
    }

    /// Whether a node is in the text itself, and not in a header, a note or the like.
    pub(crate) fn is_body(&self, id: NodeId) -> bool {
        self.doc.part_of(id).is_some_and(|p| p == self.snapshot().body().part)
    }

    pub fn remove(&mut self, id: NodeId) -> Result<()> {
        let (tree, at) = self.doc.node(id)?;
        Ok(tree.delete(at)?)
    }

    /// Whether a node is still in the document, and not only known from before this step.
    pub(crate) fn is_there(&self, id: NodeId) -> bool {
        let Ok((tree, mut at)) = self.doc.node(id) else { return false };
        while let Some(TreeParentId::Node(parent)) = tree.parent(at) {
            at = parent;
        }
        matches!(tree.parent(at), Some(TreeParentId::Root))
    }

    /// What a node holds, as it is right now.
    pub(crate) fn kids_of(&mut self, id: NodeId) -> Result<Vec<NodeId>> {
        let (tree, at) = self.doc.node(id)?;
        let kids = tree.children(TreeParentId::Node(at)).unwrap_or_default();
        Ok(kids.into_iter().map(|k| self.doc.name_beside(id, k)).collect())
    }

    /// The block beside another one, in what holds both. Marks between them, such as that of a bookmark,
    /// and the setup at the end of the body are none.
    pub(crate) fn neighbour(&mut self, id: NodeId, after: bool) -> Result<Option<NodeId>> {
        let (tree, node) = self.doc.node(id)?;
        let all = tree.children(tree.parent(node).unwrap_or(TreeParentId::Root)).unwrap_or_default();
        let at = all.iter().position(|n| *n == node).unwrap_or(0);
        let mut beside: Box<dyn Iterator<Item = &TreeID>> =
            if after { Box::new(all[at + 1..].iter()) } else { Box::new(all[..at].iter().rev()) };
        let block = |n: &&TreeID| tree.get_meta(**n).is_ok_and(|m| !store::is_mark(&m));
        Ok(beside.find(block).map(|n| self.doc.name_beside(id, *n)))
    }

    /// All that follows a node in what holds both.
    pub(crate) fn after(&mut self, id: NodeId) -> Result<Vec<NodeId>> {
        let (tree, node) = self.doc.node(id)?;
        let all = tree.children(tree.parent(node).unwrap_or(TreeParentId::Root)).unwrap_or_default();
        let next = all.iter().position(|n| *n == node).map_or(all.len(), |i| i + 1);
        Ok(all[next..].iter().map(|n| self.doc.name_beside(id, *n)).collect())
    }

    /// All that comes before a node in what holds both.
    pub(crate) fn before(&mut self, id: NodeId) -> Result<Vec<NodeId>> {
        let (tree, node) = self.doc.node(id)?;
        let all = tree.children(tree.parent(node).unwrap_or(TreeParentId::Root)).unwrap_or_default();
        let at = all.iter().position(|n| *n == node).unwrap_or(0);
        Ok(all[..at].iter().map(|n| self.doc.name_beside(id, *n)).collect())
    }

    /// Whether a node is a paragraph of the text itself: in no table, content control, header or note.
    pub(crate) fn in_text(&mut self, id: NodeId) -> Result<bool> {
        Ok(self.is_body(id) && self.is_para(id)? && self.top(id)? == id)
    }

    /// The block of a story that a node is in.
    pub(crate) fn top(&mut self, id: NodeId) -> Result<NodeId> {
        let (tree, mut at) = self.doc.node(id)?;
        while let Some(TreeParentId::Node(up)) = tree.parent(at) {
            at = up;
        }
        Ok(self.doc.name_beside(id, at))
    }

    pub(crate) fn is_para(&self, id: NodeId) -> Result<bool> {
        Ok(self.meta(id)?.get("t").is_some())
    }

    /// The paragraph in a block of the body that ends a section. In a table there is none.
    pub(crate) fn end_in(&mut self, block: NodeId) -> Result<Option<NodeId>> {
        if self.is_para(block)? {
            return Ok(self.meta(block)?.get("p.sectPr").is_some().then_some(block));
        }
        if store::is_table(&self.meta(block)?) {
            return Ok(None);
        }
        for kid in self.kids_of(block)? {
            if let Some(end) = self.end_in(kid)? {
                return Ok(Some(end));
            }
        }
        Ok(None)
    }

    /// Moves a node to the end of what another holds.
    pub(crate) fn move_into(&mut self, id: NodeId, to: NodeId) -> Result<()> {
        let ((tree, at), (_, to)) = (self.doc.node(id)?, self.doc.node(to)?);
        Ok(tree.mov(at, TreeParentId::Node(to))?)
    }

    /// Puts blocks that one node holds in this order, in the places that they have together.
    pub fn arrange(&mut self, order: &[NodeId]) -> Result<()> {
        let Some(first) = order.first() else { return Ok(()) };
        let (tree, node) = self.doc.node(*first)?;
        let parent = tree.parent(node).unwrap_or(TreeParentId::Root);
        let nodes = order.iter().map(|id| Ok(self.doc.node(*id)?.1)).collect::<Result<Vec<_>>>()?;
        let mut now = tree.children(parent).unwrap_or_default();
        if !nodes.iter().all(|n| now.contains(n)) {
            return Err(Error::Edit("they are not beside each other".into()));
        }
        let mine: HashSet<_> = nodes.iter().copied().collect();
        let mut next = nodes.into_iter();
        let want: Vec<_> = now.iter().map(|n| if mine.contains(n) { next.next().unwrap_or(*n) } else { *n }).collect();
        for (i, node) in want.into_iter().enumerate() {
            if now[i] != node {
                let from = now.iter().position(|n| *n == node).unwrap_or(i);
                let node = now.remove(from);
                now.insert(i, node);
                tree.mov_to(node, parent, i)?;
            }
        }
        Ok(())
    }

    /// Inserts blocks given as XML next to `beside`, and returns the new nodes.
    pub fn insert_xml(&mut self, beside: NodeId, after: bool, xml: &str) -> Result<Vec<NodeId>> {
        let source: Arc<str> = format!("<x>{xml}</x>").into();
        let parsed = crate::xml::Parsed { root: parse_fragment(&source)?, source };
        let (tree, node) = self.doc.node(beside)?;
        let parent = tree.parent(node).unwrap_or(TreeParentId::Root);
        let siblings = tree.children(parent).unwrap_or_default();
        let index = siblings.iter().position(|n| *n == node).map_or(siblings.len(), |i| i + usize::from(after));
        store::import_blocks(&tree, parent, &parsed.root, &parsed, &mut |_, _| {})?;
        let mut new = Vec::new();
        for (n, at) in tree.children(parent).unwrap_or_default().split_off(siblings.len()).into_iter().enumerate() {
            tree.mov_to(at, parent, index + n)?;
            new.push(self.doc.name_beside(beside, at));
        }
        Ok(new)
    }

    /// Replaces, adds or (with `None`) removes a definition in `styles`, `numbering` or `settings`.
    pub fn define(&mut self, sheet: &str, key: &str, xml: Option<&str>) -> Result<()> {
        if let Some(x) = xml {
            parse_fragment(x)?;
        }
        self.doc.set_entry(sheet, key, xml)
    }

    /// Something in the settings of the document, as it is right now.
    pub(crate) fn setting(&self, name: &str) -> Option<String> {
        self.entry("settings", name)
    }

    /// The style that citations are written in, if there is one that is known.
    pub(crate) fn citer(&mut self) -> Option<Arc<Citer>> {
        self.doc.citer()
    }

    /// Keeps a text about the document under a name.
    pub(crate) fn set_property(&mut self, name: &str, text: &str) -> Result<()> {
        self.doc.set_property(name, text)
    }

    /// One definition of a sheet, as it is right now.
    pub(crate) fn entry(&self, sheet: &str, key: &str) -> Option<String> {
        self.doc.entry(sheet, key)
    }

    /// Stores a picture and returns the link id to use from the story that holds `near`.
    pub fn add_image(&mut self, near: NodeId, ext: &str, content_type: &str, data: Vec<u8>) -> Result<String> {
        let part = self.doc.part_of(near).ok_or_else(|| Error::Edit("the document has no such place".into()))?;
        let folder = part.rsplit_once('/').map_or(String::new(), |(f, _)| format!("{f}/"));
        self.doc.change_package(|p| {
            // The same picture twice is one file.
            let name = match p.find(&data).filter(|n| n.ends_with(&format!(".{ext}"))) {
                Some(n) => n.to_string(),
                None => p.add_part(&format!("{folder}media/image"), ext, content_type, data)?,
            };
            p.add_rel(&part, "image", &name, false)
        })
    }

    /// Whether the file is of the strict kind, which has names of its own for many things.
    pub(crate) fn is_strict(&self, near: NodeId) -> bool {
        self.doc.head_of(near).is_some_and(|h| h.contains("http://purl.oclc.org/ooxml/"))
    }

    /// Stores a web address and returns the link id to use from the story that holds `near`.
    pub fn add_link(&mut self, near: NodeId, url: &str) -> Result<String> {
        self.link_part(near, "hyperlink", url, true)
    }

    pub(crate) fn link_part(&mut self, near: NodeId, kind: &str, target: &str, external: bool) -> Result<String> {
        let part = self.doc.part_of(near).ok_or_else(|| Error::Edit("the document has no such place".into()))?;
        self.doc.change_package(|p| p.add_rel(&part, kind, target, external))
    }
    pub(crate) fn adopt(&mut self, from: &Package, part: &str, done: &mut HashMap<String, String>) -> Result<String> {
        self.doc.change_package(|p| p.adopt(from, part, done))
    }
}

/// The runs of a paragraph, with where they begin and whether text beside them can take its looks from them: letters
/// and what stands in the text like one do, but not the mark of a note.
fn lookalikes(p: &Para) -> impl Iterator<Item = (usize, &Run, bool)> {
    let marks = p.note_marks();
    p.spans().map(move |(at, r)| {
        (
            at,
            r,
            r.obj.as_ref().is_none_or(Obj::is_letter) && !marks.iter().any(|m| m.start <= at && at + r.len <= m.end),
        )
    })
}

/// The formatting that text typed at `at` takes on: that of the text before it, else after it,
/// else that of the paragraph mark.
pub fn typing_props(p: &Para, at: usize) -> Props {
    let mut left_link = false;
    let mut before = None;
    for (_, r, wide) in lookalikes(p).take_while(|(s, ..)| *s < at) {
        if wide {
            (before, left_link) = (Some(r), false);
        } else if r.obj.as_ref().is_some_and(|o| o.kind == ObjKind::Close && o.name() == "w:hyperlink") {
            left_link = true;
        }
    }
    match before.or_else(|| lookalikes(p).find(|(.., wide)| *wide).map(|(_, r, _)| r)) {
        // Text after a link should not look like part of it, but like what follows.
        Some(r) if left_link => {
            let next = lookalikes(p).skip_while(|(s, r, _)| s + r.len <= at);
            let mut next = next.take_while(|(_, r, _)| r.obj.as_ref().is_none_or(|o| o.kind != ObjKind::Open));
            let next = next.find(|(.., wide)| *wide).map(|(_, r, _)| r);
            next.map_or_else(|| r.props.with("rStyle", None).with("u", None).with("color", None), |n| n.props.clone())
        }
        Some(r) if r.props.has("noProof") && is_behind_verses(p, at) => {
            let other = |r: &Run| !r.props.has("noProof");
            let last = lookalikes(p).take_while(|(s, ..)| *s < at).filter(|(_, r, wide)| *wide && other(r)).last();
            let next = || lookalikes(p).find(|(s, r, wide)| *s >= at && *wide && other(r));
            last.or_else(next).map_or_else(|| p.mark(), |(_, r, _)| r.props.clone())
        }
        Some(r) => r.props.clone(),
        None => p.mark(),
    }
}

/// Whether verses of the Qur'an end here, with the bracket or the number that only verses have. What is typed behind them
/// is no part of them.
fn is_behind_verses(p: &Para, at: usize) -> bool {
    if p.spans().any(|(s, r)| s < at && at < s + r.len) {
        return false;
    }
    let mut before: Vec<char> = p.text.chars().take(at).collect();
    let digits = before.iter().rev().take_while(|c| matches!(c, '\u{660}'..='\u{669}')).count();
    before.truncate(before.len() - digits);
    matches!((before.last(), digits), (Some('\u{FD3E}'), 0) | (Some('\u{6DD}'), 1..))
}

/// The properties of a paragraph mark for letters that look like this.
pub fn mark_props(letters: &Props) -> Option<String> {
    (!letters.is_empty()).then(|| format!("<w:rPr>{}</w:rPr>", order::join(letters, order::RPR)))
}

/// The children of a property element, as properties.
pub fn props_of(e: &El) -> Props {
    e.els().map(|k| (key_of(&k.name), k.to_string())).collect()
}

/// Walks a story to find what lies between two paragraphs.
struct Sweep {
    from: NodeId,
    to: NodeId,
    inside: bool,
    remove: Vec<NodeId>,
    clear: Vec<NodeId>,
}

impl Sweep {
    fn holds_end(&self, b: &Block) -> bool {
        let mut found = false;
        b.each_para(&mut |p| found |= p.id == self.from || p.id == self.to);
        found
    }
    fn walk(&mut self, blocks: &[Block]) {
        for b in blocks {
            match b {
                Block::Para(p) if p.id == self.from => self.inside = true,
                Block::Para(p) if p.id == self.to => self.inside = false,
                Block::Section(_) => {}
                // The ends of a bookmark or comment do not show, and may belong to text elsewhere.
                Block::Raw(r)
                    if ["bookmark", "comment", "perm", "move"]
                        .iter()
                        .any(|n| r.xml.strip_prefix("<w:").is_some_and(|x| x.starts_with(n))) => {}
                // Rows and cells keep their place in a table that is only partly selected.
                Block::Group(g) if self.holds_end(b) => self.walk(&g.kids),
                Block::Group(g)
                    if self.inside && matches!(g.kind, GroupKind::Row | GroupKind::Cell | GroupKind::Note) =>
                {
                    b.each_para(&mut |p| self.clear.push(p.id));
                }
                _ if self.inside => self.remove.push(b.id()),
                _ => {}
            }
        }
    }
}
