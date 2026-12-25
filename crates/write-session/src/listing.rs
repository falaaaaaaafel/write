//! Tables of contents and other lists that Write fills: making them, changing them, and what is in them.
use crate::{Error, Session};
use std::sync::Arc;
use write_doc::{Contents, Editor, Moved, Pos, Selection, Snapshot, field::Field, refs::Refs};

/// A line of a table as it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// From 1 on.
    pub level: usize,
    pub text: String,
    /// The number of the page, if it shows one.
    pub page: Option<String>,
}

/// A list that Write fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listing {
    /// A table of contents, or a list of figures.
    Contents,
    Index,
    Authorities,
}

/// What was found out about the lists at a selection. A window asks for it each time it is drawn.
pub(crate) struct TableHere {
    snap: Arc<Snapshot>,
    selection: Selection,
    /// The list with the caret, and where it begins.
    inside: Option<(Listing, Pos)>,
    /// Whether one can be put there.
    takes: bool,
    /// Whether a citation can.
    pub(crate) cites: bool,
    /// Whether there is a list of sources anywhere.
    lists_sources: bool,
}

impl Session {
    pub(crate) fn table_here<T>(&self, tell: impl Fn(&TableHere) -> T) -> T {
        let (snap, selection) = (self.snapshot(), self.selection);
        let mut known = self.table_here.borrow_mut();
        if let Some(a) = known.as_ref().filter(|a| a.selection == selection && Arc::ptr_eq(&a.snap, snap)) {
            return tell(a);
        }
        let kind = |f: &Field<Pos>| match f.name().as_str() {
            "INDEX" => Listing::Index,
            "TOA" => Listing::Authorities,
            _ => Listing::Contents,
        };
        let inside = snap.written_at(selection.head).map(|f| (kind(&f), f.range.start));
        let takes = inside.is_none() && snap.takes_contents(selection);
        let (cites, lists_sources) = (snap.takes_citations(self.note_place()), snap.has_source_list());
        tell(known.insert(TableHere { snap: snap.clone(), selection, inside, takes, cites, lists_sources }))
    }

    /// The list that the caret is in.
    pub fn list_here(&self) -> Option<Listing> {
        self.table_here(|a| a.inside).map(|i| i.0)
    }

    /// Where the table of contents or the list of figures begins that the caret is in.
    pub fn contents_here(&self) -> Option<Pos> {
        self.table_here(|a| a.inside).filter(|i| i.0 == Listing::Contents).map(|i| i.1)
    }

    /// The list that the caret is in, for writing it anew.
    pub(crate) fn list_to_write(&self) -> Result<Option<Field<Pos>>, Error> {
        let f = self.snapshot().written_at(self.selection.head);
        match f.as_ref().and_then(|f| self.snapshot().table_stays(f)) {
            Some(why) => Err(Error::Stays(why)),
            None => Ok(f),
        }
    }

    /// The table that the caret is in, as it was asked for.
    pub fn contents(&self) -> Option<Contents> {
        self.snapshot().contents_at(&self.layout().formats, self.selection.head)
    }

    /// Whether the document has a list of its sources.
    pub fn has_source_list(&self) -> bool {
        self.table_here(|a| a.lists_sources)
    }

    /// Whether a table can be put where the caret is.
    pub fn takes_contents(&self) -> bool {
        self.table_here(|a| a.takes)
    }

    /// The first lines that a table would have, up to so many.
    pub fn listed(&self, c: &Contents, most: usize) -> Vec<Listed> {
        let layout = self.layout();
        let page = |pos| layout.page_at(pos);
        let refs = Refs::new(self.snapshot(), &layout.formats, &page);
        let here = self.snapshot().table_at(self.selection.head).map(|f| f.range);
        let all = refs.listed(&c.plan, here.as_ref()).unwrap_or_default();
        let lines = all.into_iter().take(most).map(|e| Listed {
            level: e.level,
            text: e.text().replace('\t', " "),
            page: e.page.as_ref().map(|before| before.clone() + &refs.page_of(e.about.start).unwrap_or_default()),
        });
        lines.collect()
    }

    /// Where whole paragraphs can be put in, which split the one that they come in the midst of.
    pub(crate) fn room(&self) -> Result<Pos, Error> {
        let s = self.selection;
        let from = self.snapshot().ordered(s).map_or(s.head, |o| o.0);
        self.check_told(&[from]).map(|()| from)
    }

    /// Puts something between the paragraphs where the caret is, that Write fills with lines. `put` returns where the
    /// text goes on.
    pub(crate) fn insert_list(
        &mut self,
        put: impl FnOnce(&mut Editor, Pos, &mut Vec<Moved>) -> write_doc::Result<Pos>,
    ) -> Result<(), Error> {
        if !self.takes_contents() {
            return Ok(());
        }
        if self.snapshot().names_other_files() {
            return Err(Error::OtherFiles);
        }
        let from = self.room()?;
        self.around_text(|e, _, moved| put(e, from, moved).map(|to| Some(Selection::caret(to))))
    }

    /// Changes what the caret is in, and writes all its lines anew. `change` returns where it begins then.
    pub(crate) fn change_list(
        &mut self,
        change: impl FnOnce(&mut Editor, &Field<Pos>, &mut Vec<Moved>) -> write_doc::Result<Pos>,
    ) -> Result<(), Error> {
        let Some(f) = self.list_to_write()? else { return Ok(()) };
        let mut begins = f.range.start;
        self.beside_text(|e, _, moved| {
            begins = change(e, &f, moved)?;
            Ok(None)
        })?;
        self.freshen_with(Some(begins))?;
        // The line with the caret can be gone, and the caret in another list by now.
        let list = |at: Pos| self.snapshot().written_at(at).map(|f| f.range.start);
        if list(begins).is_some() && list(self.selection.head) != list(begins) {
            self.select(begins, begins);
        }
        Ok(())
    }

    /// Puts a table between the paragraphs where the caret is. One with a title is known to Word as one of its own.
    pub fn insert_contents(&mut self, c: &Contents, titled: bool) -> Result<(), Error> {
        self.insert_list(|e, at, moved| e.insert_contents(at, c, titled, moved))
    }

    /// Asks for something else from the table that the caret is in, and writes all its lines anew.
    pub fn change_contents(&mut self, c: &Contents) -> Result<(), Error> {
        self.change_list(|e, f, moved| e.change_contents(f, c, moved).map(|()| f.range.start))
    }

    /// Takes the list away that the caret is in, with its title.
    pub fn remove_list(&mut self) -> Result<(), Error> {
        let Some(f) = self.snapshot().written_at(self.selection.head) else { return Ok(()) };
        self.around_text(|e, _, _| e.remove_contents(&f).map(|at| Some(Selection::caret(at))))
    }

    /// The level that the paragraph with the caret has in tables of contents. The highest is 1.
    pub fn contents_level(&self) -> Option<usize> {
        self.layout().shown(self.selection.head.para)?.format.outline.map(|l| l + 1)
    }

    /// Makes the selected paragraphs headings of a level, so that tables of contents have them, or plain text again.
    pub fn set_contents_level(&mut self, level: Option<usize>) -> Result<(), Error> {
        // Text in a style of its own keeps that.
        if self.look().para(|p| p.outline.map(|l| l + 1)) == Some(level) {
            return Ok(());
        }
        self.use_named(&level.map_or("Normal".into(), |l| format!("heading {l}")))
    }
}
