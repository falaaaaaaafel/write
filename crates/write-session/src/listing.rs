//! Tables of contents and lists of figures: making them, changing them, and what is in them.
use crate::{Error, Session};
use std::sync::Arc;
use write_doc::{Contents, Moved, Pos, Selection, Snapshot, field::Field, refs::Refs};

/// A line of a table as it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// From 1 on.
    pub level: usize,
    pub text: String,
    /// The number of the page, if it shows one.
    pub page: Option<String>,
}

/// What was found out about the tables at a selection. A window asks for it each time it is drawn.
pub(crate) struct TableHere {
    snap: Arc<Snapshot>,
    selection: Selection,
    /// Where the table with the caret begins.
    begins: Option<Pos>,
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
        let begins = snap.table_at(selection.head).map(|f| f.range.start);
        let takes = begins.is_none() && snap.takes_contents(selection);
        let (cites, lists_sources) = (snap.takes_citations(self.note_place()), snap.has_source_list());
        tell(known.insert(TableHere { snap: snap.clone(), selection, begins, takes, cites, lists_sources }))
    }

    /// Where the table of contents or the list of figures begins that the caret is in.
    pub fn contents_here(&self) -> Option<Pos> {
        self.table_here(|a| a.begins)
    }

    /// The table that the caret is in, for writing it anew.
    pub(crate) fn table_to_write(&self) -> Result<Option<Field<Pos>>, Error> {
        let f = self.snapshot().table_at(self.selection.head);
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

    /// Puts a table between the paragraphs where the caret is. One with a title is known to Word as one of its own.
    pub fn insert_contents(&mut self, c: &Contents, titled: bool) -> Result<(), Error> {
        if !self.takes_contents() {
            return Ok(());
        }
        let from = self.room()?;
        self.around_text(|e, _, moved| {
            e.insert_contents(from, c, titled, moved)?;
            Ok(Some(Selection::caret(Moved::through(moved, from))))
        })
    }

    /// Asks for something else from the table that the caret is in, and writes all its lines anew.
    pub fn change_contents(&mut self, c: &Contents) -> Result<(), Error> {
        let Some(f) = self.table_to_write()? else { return Ok(()) };
        self.beside_text(|e, _, moved| e.change_contents(&f, c, moved).map(|()| None))?;
        self.freshen_with(Some(f.range.start))?;
        // The line with the caret can be gone.
        if self.contents_here().is_none() && self.snapshot().table_at(f.range.start).is_some() {
            self.select(f.range.start, f.range.start);
        }
        Ok(())
    }

    /// Takes the table away that the caret is in, with its title.
    pub fn remove_contents(&mut self) -> Result<(), Error> {
        let Some(f) = self.snapshot().table_at(self.selection.head) else { return Ok(()) };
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
