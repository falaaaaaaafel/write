//! Bookmarks, and going to places in the text that have a name.
use crate::{Error, Motion, Session};
use write_doc::{Pos, Reference, TOP, Target, TargetKind, field::Bookmark, is_bookmark_name};
use write_layout::Area;

impl Session {
    /// The bookmarks as they come in the text. Word does not show those that begin with “_” unless it is asked to.
    pub fn bookmarks(&self) -> Vec<Bookmark> {
        self.snapshot().bookmarks()
    }

    /// Names what is selected, or the place of the caret. A bookmark of that name elsewhere goes.
    pub fn set_bookmark(&mut self, name: &str) -> Result<(), Error> {
        if !is_bookmark_name(name) {
            return Err(Error::BookmarkName);
        }
        let Some((from, to)) = self.snapshot().ordered(self.selection) else { return Ok(()) };
        self.check_told(&[from, to])?;
        self.around_text(|e, _, moved| e.name_place(name, &(from..to), moved).map(|()| None))
    }

    pub fn delete_bookmark(&mut self, name: &str) -> Result<(), Error> {
        self.around_text(|e, _, moved| e.forget_place(name, moved).map(|()| None))
    }

    /// Selects what a bookmark is about. Returns whether there is such a bookmark.
    pub fn go_to_bookmark(&mut self, name: &str) -> Result<bool, Error> {
        let name = name.to_lowercase();
        if name == TOP {
            self.leave_margin()?;
            self.go(Motion::Start, false);
            return Ok(true);
        }
        let find = |s: &Self| s.bookmarks().into_iter().find(|b| b.name.to_lowercase() == name);
        if find(self).is_none() {
            return Ok(false);
        }
        // An empty header that goes away now can move the bookmark.
        self.leave_margin()?;
        if let Some(b) = find(self) {
            self.go_to_place(b.range.start, b.range.end)?;
        }
        Ok(true)
    }

    /// What there is of a kind in the text that a reference can lead to.
    pub fn targets(&self, kind: &TargetKind) -> Vec<Target> {
        self.snapshot().targets(&self.layout().formats, kind, &|pos| self.layout().page_at(pos))
    }

    /// Puts a reference to something where the caret is, in place of what is selected.
    pub fn insert_reference(&mut self, to: &Target, how: &Reference) -> Result<(), Error> {
        if !to.tells(how.show) {
            return Err(Error::NoCaptionText);
        }
        self.replace_with(|e, at, look, moved| e.insert_reference(at, to, how, look, moved))?;
        self.referred = Some((to.kind.clone(), how.clone()));
        Ok(())
    }

    /// What the last reference was about, and what it says. The next one is often of the same kind.
    pub fn last_reference(&self) -> Option<&(TargetKind, Reference)> {
        self.referred.as_ref()
    }

    /// Selects a part of the text, wherever that is.
    pub(crate) fn go_to_place(&mut self, from: Pos, to: Pos) -> Result<(), Error> {
        self.leave_margin()?;
        if let Some(page) = self.layout().page_of(from.para) {
            match self.layout().area_of(from.para) {
                Some(Area::Header) => self.enter_margin(page, false)?,
                Some(Area::Footer) => self.enter_margin(page, true)?,
                _ => {}
            }
        }
        self.select(from, to);
        Ok(())
    }
}
