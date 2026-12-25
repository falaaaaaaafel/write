//! Footnotes and endnotes: which ones the text refers to, how they are numbered and where they go.
use crate::{
    Editor, Pos, Result, Snapshot, format,
    model::{Block, Group, GroupKind, Obj, Para, Props, Run},
    numbering::number,
    order,
    refs::Pages,
    xml::{El, parse_fragment},
};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NoteKind {
    Foot,
    End,
}

/// A note, as the text refers to it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteRef {
    pub kind: NoteKind,
    pub id: String,
}

/// Where notes go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotePlace {
    PageBottom,
    /// Right below the last line of the page.
    BelowText,
    SectionEnd,
    DocumentEnd,
}

/// Where the numbers of notes begin anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restart {
    Never,
    EachSection,
    EachPage,
}

/// How the notes of a section are.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteOptions {
    pub place: NotePlace,
    /// How many columns footnotes have. As many as the text without this.
    pub columns: Option<usize>,
    pub format: Arc<str>,
    pub start: i32,
    pub restart: Restart,
}

/// A reference to a note.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteMark {
    pub note: NoteRef,
    /// The writer's own mark stands after it, so it has no number.
    pub own: bool,
    pub section: usize,
}

/// The references to notes in the text, and what its sections say about them.
#[derive(Clone, Debug)]
pub struct Notes {
    marks: Vec<NoteMark>,
    sections: Vec<Rules>,
}

#[derive(Clone, Debug)]
struct Rules {
    foot: NoteOptions,
    end: NoteOptions,
    /// Leaves its endnotes to the next section.
    leaves: bool,
}

impl NoteKind {
    pub const ALL: [NoteKind; 2] = [NoteKind::Foot, NoteKind::End];

    /// What the elements of files that are about it begin with.
    pub fn name(self) -> &'static str {
        match self {
            NoteKind::Foot => "footnote",
            NoteKind::End => "endnote",
        }
    }

    /// The kind that an element is about, such as `w:footnoteReference`.
    pub fn of(element: &str) -> Option<NoteKind> {
        let name = element.strip_prefix("w:")?;
        NoteKind::ALL.into_iter().find(|k| name.starts_with(k.name()))
    }
}

impl NoteRef {
    /// The note that a reference is about, and whether it has a mark of the writer's own.
    pub fn read(e: &El) -> Option<(NoteRef, bool)> {
        let kind = NoteKind::of(&e.name).filter(|_| e.name.ends_with("Reference"))?;
        let own = e.attr("w:customMarkFollows").is_some_and(format::told);
        Some((NoteRef { kind, id: e.attr("w:id").unwrap_or_default().into() }, own))
    }

    /// The note that a group holds. What stands above notes is none.
    pub fn of_group(g: &Group) -> Option<NoteRef> {
        let kind = NoteKind::ALL.into_iter().find(|k| g.shell.strip_prefix("w:") == Some(k.name()))?;
        let note = g.kind == GroupKind::Note && above_notes(g).is_none();
        note.then(|| NoteRef { kind, id: g.attr("w:id").unwrap_or_default() })
    }

    /// Those in a paragraph, with their places.
    pub fn all_in(p: &Para) -> impl Iterator<Item = (usize, NoteRef, bool)> {
        p.spans().filter_map(|(at, r)| {
            let o = r.obj.as_ref().filter(|o| o.name().ends_with("noteReference"))?;
            NoteRef::read(&o.el()?).map(|(note, own)| (at, note, own))
        })
    }
}

impl Para {
    /// The marks of notes in this paragraph: the number, or the letters or the sign that somebody chose in its place.
    /// Files do not tell where such an own mark ends, only that it follows.
    pub fn note_marks(&self) -> Vec<Range<usize>> {
        let mut out: Vec<Range<usize>> = Vec::new();
        // An own mark looks the same as what refers to the note, and is a word at most.
        let mut own: Option<(&Props, usize)> = None;
        for (at, r) in self.spans() {
            let name = r.obj.as_ref().map_or("", Obj::name);
            if name.ends_with("noteReference") || is_number(name) {
                let chosen = r.obj.as_ref().and_then(Obj::el).and_then(|e| NoteRef::read(&e)).is_some_and(|n| n.1);
                own = chosen.then_some((&r.props, LONGEST_MARK));
                out.push(at..at + 1);
            } else if let Some((_, room)) = own.filter(|o| *o.0 == r.props && matches!(name, "" | "w:sym"))
                && let Some(mark) = out.last_mut()
            {
                let letters = self.text.chars().skip(at).take(r.len.min(room));
                let more = letters.take_while(|c| !c.is_whitespace()).count();
                mark.end += more;
                own = (more == r.len).then_some((&r.props, room - more));
            } else {
                own = None;
            }
        }
        out
    }

    /// Where the text of a note begins in its first paragraph: after its number and the space that follows it.
    pub fn note_head(&self) -> usize {
        let seen = |r: &Run| r.obj.as_ref().is_none_or(Obj::is_letter);
        match self.spans().find(|(_, r)| seen(r)) {
            Some((at, r)) if r.obj.as_ref().is_some_and(|o| is_number(o.name())) => {
                let space = self.text.chars().nth(at + 1).is_some_and(char::is_whitespace);
                at + 1 + usize::from(space)
            }
            _ => 0,
        }
    }
}

/// What a group is that stands above notes, such as "separator". `None` for the notes of the text.
pub fn above_notes(g: &Group) -> Option<String> {
    g.attr("w:type").filter(|t| t != "normal")
}

/// Whether this is what shows the number of a note in the note itself.
pub(crate) fn is_number(name: &str) -> bool {
    matches!(name, "w:footnoteRef" | "w:endnoteRef")
}

impl NoteOptions {
    /// What a section says. FN-12: Word looks for that nowhere else. What the settings say only counts for the place of
    /// endnotes, for which the section does not count in turn.
    fn read(section: &El, kind: NoteKind, settings: Option<&El>) -> NoteOptions {
        let own = section.get(&format!("w:{}Pr", kind.name()));
        let get = |name: &str| own?.get(name)?.val();
        let place = match (kind, settings.and_then(|s| s.get("w:pos")?.val())) {
            (NoteKind::Foot, _) if matches!(get("w:pos"), Some("beneathText" | "sectEnd" | "docEnd")) => {
                NotePlace::BelowText
            }
            (NoteKind::Foot, _) => NotePlace::PageBottom,
            (NoteKind::End, Some("sectEnd")) => NotePlace::SectionEnd,
            (NoteKind::End, _) => NotePlace::DocumentEnd,
        };
        let columns = section.get("w15:footnoteColumns").and_then(|c| c.val()?.parse().ok());
        NoteOptions {
            place,
            columns: columns.filter(|c| kind == NoteKind::Foot && (1..=MOST_COLUMNS).contains(c)),
            format: get("w:numFmt").unwrap_or(if kind == NoteKind::Foot { "decimal" } else { "lowerRoman" }).into(),
            start: get("w:numStart").and_then(|n| n.parse().ok()).unwrap_or(1),
            restart: match get("w:numRestart") {
                Some("eachSect") => Restart::EachSection,
                Some("eachPage") if kind == NoteKind::Foot => Restart::EachPage,
                _ => Restart::Never,
            },
        }
    }
}

impl NoteOptions {
    /// What Word does when nothing is said.
    pub fn usual(kind: NoteKind) -> NoteOptions {
        NoteOptions::read(&El::new("w:sectPr"), kind, None)
    }

    /// Writes this into a section. What is usual needs no words.
    pub(crate) fn write(&self, section: &mut El, kind: NoteKind) {
        let (name, usual) = (format!("w:{}Pr", kind.name()), NoteOptions::usual(kind));
        let mut own = section.get(&name).cloned().unwrap_or_else(|| El::new(&name));
        let mut say = |name: &str, value: Option<&str>| {
            order::replace(&mut own, name, value.map(|v| El::new(name).with("w:val", v)), order::NOTEPR);
        };
        // The place of endnotes is not told here.
        say("w:pos", (kind == NoteKind::Foot && self.place == NotePlace::BelowText).then_some("beneathText"));
        say("w:numFmt", (self.format != usual.format).then_some(&*self.format));
        say("w:numStart", (self.start != usual.start).then(|| self.start.to_string()).as_deref());
        say(
            "w:numRestart",
            match self.restart {
                Restart::Never => None,
                Restart::EachSection => Some("eachSect"),
                Restart::EachPage => Some("eachPage"),
            },
        );
        let told = own.els().next().is_some();
        order::replace(section, &name, told.then_some(own), order::SECTPR);
        if kind == NoteKind::Foot {
            let columns = self.columns.map(|n| El::new("w15:footnoteColumns").with("w:val", n));
            order::replace(section, "w15:footnoteColumns", columns, order::SECTPR);
        }
    }
}

impl Editor<'_> {
    /// Where endnotes go. The settings tell that for all sections.
    pub(crate) fn place_endnotes(&mut self, place: NotePlace) -> Result<()> {
        let old = self.setting("endnotePr").map(|xml| parse_fragment(&xml)).transpose()?;
        let mut e = old.unwrap_or_else(|| El::new("w:endnotePr"));
        let pos = (place == NotePlace::SectionEnd).then(|| El::new("w:pos").with("w:val", "sectEnd"));
        order::replace(&mut e, "w:pos", pos, order::NOTEPR);
        let told = e.els().next().is_some().then(|| e.to_string());
        self.define("settings", "endnotePr", told.as_deref())
    }
}

/// As many letters as Word takes for a mark of the writer's own.
pub const LONGEST_MARK: usize = 10;

/// As many as text can have in Word.
const MOST_COLUMNS: usize = 45;

impl Snapshot {
    /// The notes that the text refers to.
    pub fn notes(&self) -> Notes {
        let end = self.settings.get("endnotePr");
        let mut out = Notes { marks: Vec::new(), sections: Vec::new() };
        let add = |out: &mut Notes, section: &El| {
            let read = |kind| NoteOptions::read(section, kind, end.as_ref());
            let leaves = format::on(section.get("w:noEndnote")).unwrap_or(false);
            out.sections.push(Rules { foot: read(NoteKind::Foot), end: read(NoteKind::End), leaves });
        };
        let mut closed = false;
        for b in &self.body().blocks {
            closed = false;
            let (section, mut ends) = (out.sections.len(), None);
            b.each_para(&mut |p| {
                let all = NoteRef::all_in(p).map(|(_, note, own)| NoteMark { note, own, section });
                out.marks.extend(all);
                ends = p.props.el("sectPr").or(ends.take());
            });
            if let Block::Section(r) = b {
                ends = parse_fragment(&r.xml).ok();
            }
            if let Some(e) = ends {
                add(&mut out, &e);
                closed = true;
            }
        }
        if !closed {
            add(&mut out, &El::new("w:sectPr"));
        }
        out
    }
}

impl Snapshot {
    /// The number of each note as it shows, with the text on these pages.
    pub fn note_numbers(&self, pages: Pages) -> HashMap<NoteRef, String> {
        let notes = self.notes();
        let mut places = HashMap::new();
        if notes.by_page() {
            for p in self.body().paras() {
                for (at, note, _) in NoteRef::all_in(p) {
                    places.entry(note).or_insert(Pos { para: p.id, at });
                }
            }
        }
        notes.numbers(&|note| Some(pages(*places.get(note)?)?.page))
    }
}

impl Notes {
    /// The references as they come in the text.
    pub fn marks(&self) -> &[NoteMark] {
        &self.marks
    }

    /// What holds for the notes of a section.
    pub fn options(&self, section: usize, kind: NoteKind) -> &NoteOptions {
        let rules = &self.sections[section.min(self.sections.len() - 1)];
        if kind == NoteKind::Foot { &rules.foot } else { &rules.end }
    }

    /// Whether numbers depend on the pages that the notes are on.
    pub fn by_page(&self) -> bool {
        let restart = |m: &NoteMark| self.options(m.section, m.note.kind).restart;
        self.marks.iter().any(|m| restart(m) == Restart::EachPage)
    }

    /// The endnotes that stand at the end of a section.
    pub fn at_end_of(&self, section: usize) -> Vec<NoteRef> {
        let last = self.sections.len() - 1;
        let place = |m: &NoteMark| match self.options(m.section, NoteKind::End).place {
            NotePlace::SectionEnd => (m.section..last).find(|n| !self.sections[*n].leaves).unwrap_or(last),
            _ => last,
        };
        let all = self.marks.iter().filter(|m| m.note.kind == NoteKind::End && place(m) == section);
        let mut seen = HashSet::new();
        all.filter(|m| seen.insert(&m.note)).map(|m| m.note.clone()).collect()
    }

    /// The number of each note as it shows. `page` tells the page that a note is on.
    pub fn numbers(&self, page: &dyn Fn(&NoteRef) -> Option<usize>) -> HashMap<NoteRef, String> {
        let mut out = HashMap::new();
        for kind in NoteKind::ALL {
            let all = self.marks.iter().filter(|m| m.note.kind == kind && !m.own);
            // How many there were before, in the whole text, in the section and in a row of sections by page.
            let (mut whole, mut own, mut paged) = (0, (0, 0), (None, 0));
            for m in all {
                let o = self.options(m.section, kind);
                whole += 1;
                own = (m.section, if own.0 == m.section { own.1 + 1 } else { 1 });
                let count: i32 = match o.restart {
                    Restart::Never => whole,
                    Restart::EachSection => own.1,
                    Restart::EachPage => {
                        let here = page(&m.note);
                        paged = (here, if paged.0 == here { paged.1 + 1 } else { 1 });
                        paged.1
                    }
                };
                let n = count.saturating_add(o.start.saturating_sub(1));
                out.entry(m.note.clone()).or_insert_with(|| number(n, &o.format));
            }
        }
        out
    }
}
