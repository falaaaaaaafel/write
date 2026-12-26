//! Lets a Zotero that runs on the same computer work on the citations of the document.
use crate::{Error, Session};
use write_doc::{Errand, Selection, Talk};

impl Session {
    /// Begins to talk with Zotero. The document has to stay as it is until that is over.
    pub fn talk_with_zotero(&mut self, errand: Errand) -> Result<Talk, Error> {
        self.end_composing();
        self.settle_typing();
        self.freshen()?;
        if self.snapshot().cites_with_bookmarks() {
            return Err(Error::Bookmarks);
        }
        let place = Some(self.note_place());
        let at = match errand {
            Errand::Sources => place.filter(|_| self.takes_contents()),
            _ => place.filter(|_| self.can_cite()),
        };
        let here = self.citation_field();
        Ok(Talk::new(self.snapshot(), errand, at.or(place.filter(|_| here.is_some())), here.as_ref()))
    }

    /// Does what Zotero wanted, as one step.
    pub fn heed_zotero(&mut self, talk: &Talk) -> Result<(), Error> {
        if !talk.has_news() {
            return Ok(());
        }
        let before = self.snapshot().clone();
        self.as_one(|s| {
            s.beside_text(|e, _, moved| Ok(e.heed_zotero(talk, moved)?.map(Selection::caret)))?;
            s.beside_text(|e, _, moved| e.say_for_zotero(talk, moved).map(|()| None))?;
            s.around_text(|e, _, moved| e.move_for_zotero(talk, moved).map(|()| None))?;
            if s.snapshot().same(&before) {
                return Ok(());
            }
            s.beside_text(|e, _, _| e.keep_zotero_session(talk).map(|()| None))
        })
    }
}
