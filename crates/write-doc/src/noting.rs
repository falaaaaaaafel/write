//! Making notes, turning them into notes of the other kind, and taking those away that nothing refers to.
use crate::{
    Editor, Error, NoteKind, NoteRef, Pos, Result, Snapshot,
    clip::Graft,
    model::{Block, Group, GroupKind, NodeId, ObjKind, Para, Props, Story},
    notes::above_notes,
    store::Item,
    xml::{El, escape_text},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

impl NoteKind {
    pub fn other(self) -> NoteKind {
        match self {
            NoteKind::Foot => NoteKind::End,
            NoteKind::End => NoteKind::Foot,
        }
    }

    /// The names of the styles for the text of notes, and for the marks that lead to them.
    pub(crate) fn styles(self) -> [&'static str; 2] {
        match self {
            NoteKind::Foot => ["footnote text", "footnote reference"],
            NoteKind::End => ["endnote text", "endnote reference"],
        }
    }
}

/// Whether a block is one of the lines above notes, or something else that is no note of the text.
fn is_line(b: &Block) -> bool {
    matches!(b, Block::Group(g) if g.kind == GroupKind::Note && above_notes(g).is_some())
}

/// What stays of a part that a step made, when that step is undone. Notes do not, since nothing refers to them.
pub(crate) fn staying(s: &Arc<Story>) -> Arc<Story> {
    let note = |b: &Block| matches!(b, Block::Group(g) if g.kind == GroupKind::Note) && !is_line(b);
    if !s.blocks.iter().any(note) {
        return s.clone();
    }
    let blocks = s.blocks.iter().filter(|b| !note(b)).cloned().collect();
    Arc::new(Story { part: s.part.clone(), blocks })
}

/// The notes that some blocks refer to.
pub(crate) fn referred<'a>(blocks: impl IntoIterator<Item = &'a Block>) -> HashSet<NoteRef> {
    let mut out = HashSet::new();
    for b in blocks {
        b.each_para(&mut |p| out.extend(NoteRef::all_in(p).map(|(_, note, _)| note)));
    }
    out
}

/// The line between the text and its notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteLine {
    /// As Word has it: two inches.
    Short,
    /// As wide as the text.
    Full,
    None,
    /// Something else that is in the file.
    Own,
}

/// What draws them.
const DRAWN: [(NoteLine, &str); 2] = [(NoteLine::Short, "w:separator"), (NoteLine::Full, "w:continuationSeparator")];

/// What a note says, in one line.
pub(crate) fn says(note: &Group) -> String {
    let says = |p: &Arc<Para>| p.seen_in(p.note_head()..p.len()).into_iter().map(|c| c.1).collect::<String>();
    let all: Vec<_> = note.paras().into_iter().map(says).collect();
    all.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The styles of notes and of their marks.
#[derive(Clone, Debug)]
pub(crate) struct NoteLooks {
    foot: [Arc<str>; 2],
    end: [Arc<str>; 2],
}

impl NoteLooks {
    pub(crate) fn of(&self, kind: NoteKind) -> &[Arc<str>; 2] {
        match kind {
            NoteKind::Foot => &self.foot,
            NoteKind::End => &self.end,
        }
    }
}

impl Snapshot {
    /// The line above the notes of a kind.
    pub fn note_line(&self, kind: NoteKind) -> NoteLine {
        let settings = self.settings.get(&format!("{}Pr", kind.name()));
        let told = settings.is_some_and(|e| e.get(&format!("w:{}", kind.name())).is_some());
        let line = |g: &&Arc<Group>| g.shell.ends_with(kind.name()) && above_notes(g).as_deref() == Some("separator");
        let Some(g) = self.note_groups().find(line).filter(|_| told) else { return NoteLine::Short };
        let paras = g.paras();
        let runs: Vec<_> = paras.iter().flat_map(|p| &p.runs).collect();
        match (&runs[..], paras.len()) {
            ([], 1) => NoteLine::None,
            ([one], 1) => {
                let name = one.obj.as_ref().map_or("", |o| o.name());
                DRAWN.iter().find(|d| d.1 == name).map_or(NoteLine::Own, |d| d.0)
            }
            _ => NoteLine::Own,
        }
    }

    /// All notes that there are. Files can have more than one with the same id, of which the first counts.
    pub fn all_notes(&self) -> HashMap<NoteRef, &Arc<Group>> {
        let mut out = HashMap::new();
        for g in self.note_groups() {
            if let Some(note) = NoteRef::of_group(g) {
                out.entry(note).or_insert(g);
            }
        }
        out
    }

    /// Notes and what stands above them.
    fn note_groups(&self) -> impl Iterator<Item = &Arc<Group>> {
        self.stories[1..].iter().flat_map(|s| &s.blocks).filter_map(|b| match b {
            Block::Group(g) if g.kind == GroupKind::Note => Some(g),
            _ => None,
        })
    }

    /// What a note holds.
    pub fn note(&self, note: &NoteRef) -> Option<&Arc<Group>> {
        self.note_groups().find(|g| NoteRef::of_group(g).as_ref() == Some(note))
    }

    /// The note that a paragraph is in.
    pub fn note_with(&self, para: NodeId) -> Option<NoteRef> {
        NoteRef::of_group(self.note_groups().find(|g| g.paras().iter().any(|p| p.id == para))?)
    }

    /// What a note says, in one line.
    pub fn note_says(&self, note: &NoteRef) -> Option<String> {
        self.note(note).map(|g| says(g))
    }

    /// Where the text refers to a note.
    pub fn refers_to(&self, note: &NoteRef) -> Option<Pos> {
        let find = |p: &Arc<Para>| {
            let at = NoteRef::all_in(p).find(|(_, n, _)| n == note)?.0;
            Some(Pos { para: p.id, at })
        };
        self.body().paras().into_iter().find_map(find)
    }
}

impl Editor<'_> {
    /// The ids of the styles for notes of a kind and for their marks, which the document gets if it lacks them.
    pub(crate) fn note_styles(&mut self, kind: NoteKind) -> Result<[Arc<str>; 2]> {
        let [text, mark] = kind.styles();
        let mut find = |name| -> Result<Arc<str>> { Ok(self.usual_style(name)?.unwrap_or_default()) };
        Ok([find(text)?, find(mark)?])
    }

    /// Puts a reference to a new note at a place in the text, and returns the place in the note to write at. The
    /// writer can have a mark of their own for it, which takes the place of a number.
    pub fn insert_note(&mut self, at: Pos, kind: NoteKind, own: Option<&str>) -> Result<Pos> {
        if !self.is_body(at.para) {
            return Err(Error::Edit("only the text itself can have notes".into()));
        }
        let [text, mark] = self.note_styles(kind)?;
        let own = own.map(str::trim).filter(|m| !m.is_empty());
        let head = match own {
            Some(m) => {
                let mut xml = String::from("<w:t>");
                escape_text(m, &mut xml);
                xml + "</w:t>"
            }
            None => format!("<w:{}Ref/>", kind.name()),
        };
        let style = |tag: &str, id: &str| El::new(tag).with("w:val", id).to_string();
        let look = style("w:rStyle", &mark);
        let content = format!(
            "<w:p><w:pPr>{}</w:pPr><w:r><w:rPr>{look}</w:rPr>{head}</w:r>\
             <w:r><w:t xml:space=\"preserve\"> </w:t></w:r></w:p>",
            style("w:pStyle", &text)
        );
        let id = self.free_note(kind)?;
        let note = self.add_note(kind, id, &content)?;
        let props = self.typing_props(at)?.with("rStyle", Some(&look));
        let follows = if own.is_some() { " w:customMarkFollows=\"1\"" } else { "" };
        let xml = format!("<w:{}Reference{follows} w:id=\"{id}\"/>", kind.name());
        let mut items = vec![Item::object(ObjKind::InRun, &xml, &props)];
        items.extend(own.unwrap_or_default().chars().map(|c| Item::letter(c, &props)));
        self.insert_items(at, &items)?;
        let first = self.paras_in(note)?.first().copied().unwrap_or(note);
        Ok(Pos { para: first, at: self.para(first)?.len() })
    }

    /// Draws another line above the notes of a kind, in the whole document.
    pub fn set_note_line(&mut self, kind: NoteKind, line: NoteLine) -> Result<()> {
        if line == NoteLine::Own {
            return Ok(());
        }
        let drawn = |line: NoteLine| DRAWN.iter().find(|d| d.0 == line).map(|d| format!("<{}/>", d.1));
        // Above notes that go on it is always the long one.
        let again = if line == NoteLine::Short { NoteLine::Full } else { line };
        for (note, line) in self.lines_above(kind)?.into_iter().zip([line, again]) {
            let paras = self.paras_in(note)?;
            let Some((first, rest)) = paras.split_first() else { continue };
            rest.iter().try_for_each(|p| self.remove(*p))?;
            let len = self.para(*first)?.len();
            self.delete_in(*first, 0..len)?;
            if let Some(xml) = drawn(line) {
                self.insert_object(Pos { para: *first, at: 0 }, ObjKind::InRun, &xml)?;
            }
        }
        Ok(())
    }

    /// Turns notes into notes of the other kind. Returns what each of them is now, with its place. References to notes
    /// that the document does not have stay as they are.
    pub fn convert_notes(&mut self, which: &[NoteRef]) -> Result<HashMap<NoteRef, (NoteRef, NodeId)>> {
        let was = self.snapshot().clone();
        let there = was.all_notes();
        let mut places: HashMap<NoteRef, Vec<Pos>> = HashMap::new();
        for p in was.body().paras() {
            for (at, note, _) in NoteRef::all_in(p) {
                places.entry(note).or_default().push(Pos { para: p.id, at });
            }
        }
        let mut seen = HashSet::new();
        let which: Vec<_> = which.iter().filter(|n| there.contains_key(n) && seen.insert(*n)).collect();
        let (from, looks) = (self.all_of_it(), self.note_looks()?);
        // What each document has only once, such as the name of a bookmark in a note, is free for the new one then.
        which.iter().try_for_each(|note| self.remove(there[*note].id))?;
        let mut graft = Graft::new(self, was.body().blocks.first().map_or(NodeId::NONE, Block::id), &from)?;
        let mut new = HashMap::new();
        for note in which {
            if let Some((id, node)) = graft.note(note, Some(&looks))? {
                new.insert(note.clone(), (NoteRef { kind: note.kind.other(), id }, node));
            }
        }
        for (was, (now, _)) in &new {
            places.get(was).into_iter().flatten().try_for_each(|at| self.refer_to(*at, now, &looks))?;
        }
        Ok(new)
    }

    fn note_looks(&mut self) -> Result<NoteLooks> {
        Ok(NoteLooks { foot: self.note_styles(NoteKind::Foot)?, end: self.note_styles(NoteKind::End)? })
    }

    /// Makes a reference lead to another note, with the look that the marks of its kind have.
    fn refer_to(&mut self, at: Pos, note: &NoteRef, looks: &NoteLooks) -> Result<()> {
        let p = self.para(at.para)?;
        let old = p.run_at(at.at).and_then(|r| r.obj.as_ref()?.el()).unwrap_or_else(|| El::new(""));
        let Some((was, own)) = NoteRef::read(&old) else { return Ok(()) };
        let mut e = old;
        e.name = format!("w:{}Reference", note.kind.name());
        e.set("w:id", &note.id);
        self.replace_object(at, &e.to_string())?;
        let ([_, before], [_, now]) = (looks.of(was.kind), looks.of(note.kind));
        let look = El::new("w:rStyle").with("w:val", &**now).to_string();
        let marked = |r: &Props| r.el("rStyle").is_some_and(|s| s.val() == Some(before));
        // The mark of the writer's own comes right after it.
        let mark = p.spans().skip_while(|(from, _)| *from <= at.at).take_while(|(_, r)| own && r.obj.is_none());
        let end = mark.take_while(|(_, r)| marked(&r.props)).last().map_or(at.at + 1, |(from, r)| from + r.len);
        self.restyle(at.para, at.at..end, |r| match marked(&r.props) {
            true => r.props.with("rStyle", Some(&look)),
            false => r.props.clone(),
        })
    }

    /// Takes away the notes that these blocks do not refer to any more, if nothing else does. Returns whether there
    /// were any.
    pub(crate) fn drop_notes<'a>(&mut self, gone: &[&'a Block], new: &[&'a Block]) -> Result<bool> {
        let mut lost = referred(gone.iter().copied());
        if lost.is_empty() {
            return Ok(false);
        }
        let there = referred(new.iter().copied());
        lost.retain(|n| !there.contains(n));
        if lost.is_empty() {
            return Ok(false);
        }
        let snap = self.snapshot().clone();
        let still = referred(&snap.body().blocks);
        let mut any = false;
        for g in lost.iter().filter(|n| !still.contains(n)).filter_map(|n| snap.note(n)) {
            self.remove(g.id)?;
            any = true;
        }
        Ok(any)
    }
}

/// The styles of the text and the marks of one kind of notes, in the place of those of the other.
pub(crate) fn restyled(e: &mut El, was: NoteKind, looks: &NoteLooks) {
    let now = was.other();
    if e.name == format!("w:{}Ref", was.name()) {
        e.name = format!("w:{}Ref", now.name());
    }
    if matches!(e.name.as_str(), "w:pStyle" | "w:rStyle")
        && let Some(n) = looks.of(was).iter().position(|old| e.val() == Some(old))
    {
        e.set("w:val", &*looks.of(now)[n]);
    }
    e.els_mut().for_each(|k| restyled(k, was, looks));
}
