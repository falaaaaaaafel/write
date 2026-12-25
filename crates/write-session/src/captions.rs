//! Captions for what is at the caret.
use crate::{AutoCaption, Error, NewPicture, Session};
use write_doc::{
    Caption, CaptionKind, Pos, Selection,
    format::Align,
    model::{Block, GroupKind, NodeId, Para},
};

/// What gets the next caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Captioned {
    Picture,
    Table,
    /// The paragraph with the caret.
    Text,
}

impl Session {
    /// What a caption would be for now. `None` where there can be none, as in a header.
    pub fn captioned(&self) -> Option<Captioned> {
        self.caption_place().map(|p| p.0)
    }

    /// The same, with the paragraph or the table.
    fn caption_place(&self) -> Option<(Captioned, NodeId)> {
        let here = self.selection.head.para;
        self.snapshot().body().para(here)?;
        if let Some(p) = self.picture() {
            return Some((Captioned::Picture, p.at.para));
        }
        Some(match self.cells() {
            Some(range) => (Captioned::Table, range.table),
            None => (Captioned::Text, here),
        })
    }

    /// The label of a caption for what is at the caret, and whether it goes above that. As with the others of its
    /// kind in the document. Without any there is no label to tell.
    pub fn usual_caption(&self) -> Option<(Option<String>, bool)> {
        let what = self.captioned()?;
        let snap = self.snapshot();
        let label = |p: &Para| {
            let count = p.fields().into_iter().map(|f| f.parts()).find(|c| c.name == "SEQ" && !c.has('h'))?;
            Some(count.arg()?.replace('_', " "))
        };
        let kind = |b: &&Block| match b {
            Block::Para(p) if p.has_drawing() => Some(Captioned::Picture),
            Block::Group(g) if g.kind == GroupKind::Table => Some(Captioned::Table),
            _ => None,
        };
        let real = |b: &&Block| matches!(b, Block::Para(_) | Block::Group(_));
        let blocks: Vec<&Block> = snap.body().blocks.iter().filter(real).collect();
        // The label, and what is before and after it that a caption can belong to.
        let mut there = blocks.iter().enumerate().filter_map(|(n, b)| match b {
            Block::Para(p) if p.has_fields() => {
                let before = n.checked_sub(1).and_then(|n| kind(&blocks[n]));
                Some((label(p)?, before, blocks.get(n + 1).and_then(kind)))
            }
            _ => None,
        });
        let above = what == Captioned::Table;
        if what == Captioned::Text {
            return Some((there.next_back().map(|c| c.0), above));
        }
        let own: Vec<_> = there.filter(|c| [c.1, c.2].iter().flatten().any(|k| *k == what)).collect();
        // One between two things could belong to either, and says something only when they are of the same kind.
        let sure = own.iter().find(|c| c.1.is_none() || c.2.is_none()).map(|c| (c.0.clone(), c.2.is_some()));
        let either = own.iter().find(|c| c.1 == c.2).map(|c| (c.0.clone(), above));
        Some(sure.or(either).map_or((None, above), |(label, above)| (Some(label), above)))
    }

    /// The labels of the captions that the document has, and how these are numbered.
    pub fn caption_kinds(&self) -> Vec<CaptionKind> {
        self.snapshot().caption_kinds()
    }

    /// All that a caption would say here.
    pub fn next_caption(&self, c: &Caption, above: bool) -> String {
        let Some((_, beside)) = self.caption_place() else { return String::new() };
        self.snapshot().next_caption(&self.layout().formats, c, beside, above)
    }

    /// Puts a caption above or below what is at the caret, which goes to the end of its text. If its numbers are of
    /// another kind than those of the others with its label, these follow.
    pub fn insert_caption(&mut self, c: &Caption, above: bool) -> Result<(), Error> {
        self.add_caption(c, above, false)
    }

    /// The same, but the selection stays where it is.
    pub fn insert_caption_beside(&mut self, c: &Caption, above: bool) -> Result<(), Error> {
        self.add_caption(c, above, true)
    }

    /// The caption that everything new of a kind gets, with the numbers that the others with its label have.
    fn auto_caption(&self, auto: &AutoCaption) -> Caption {
        let same = self.caption_kinds().into_iter().find(|k| k.label.to_lowercase() == auto.label.to_lowercase());
        let numbers = same.map(|k| k.numbers).unwrap_or_default();
        Caption { label: auto.label.clone(), numbers, ..Caption::default() }
    }

    /// Puts pictures where the caret is, each of them with a caption. The next one is below that.
    pub fn insert_captioned_pictures(&mut self, new: &[NewPicture], auto: &AutoCaption) -> Result<(), Error> {
        self.as_one(|s| {
            for (n, picture) in new.iter().enumerate() {
                if n > 0 {
                    s.enter()?;
                }
                s.insert_pictures(std::slice::from_ref(picture))?;
                let (c, more) = (s.auto_caption(auto), n + 1 < new.len());
                match auto.above {
                    false if more => s.insert_caption(&c, false)?,
                    above => s.insert_caption_beside(&c, above)?,
                }
                if more {
                    s.leave_picture();
                }
            }
            Ok(())
        })
    }

    /// Puts a new table with a caption where the caret is.
    pub fn insert_captioned_table(&mut self, columns: usize, rows: usize, auto: &AutoCaption) -> Result<(), Error> {
        self.as_one(|s| {
            s.insert_table(columns, rows)?;
            s.insert_caption_beside(&s.auto_caption(auto), auto.above)
        })
    }

    fn add_caption(&mut self, c: &Caption, above: bool, stay: bool) -> Result<(), Error> {
        if c.label.trim().is_empty() {
            return Err(Error::NoLabel);
        }
        let Some((what, beside)) = self.caption_place() else { return Ok(()) };
        if let Some(p) = self.snapshot().para(beside) {
            self.check_told(&[Pos { para: beside, at: if above { 0 } else { p.len() } }])?;
        }
        // It stands where the picture does between the margins.
        let align = (what == Captioned::Picture).then(|| self.layout().shown(beside)).flatten();
        let align = match align.map(|b| b.format.align) {
            Some(Align::Center) => Some("<w:jc w:val=\"center\"/>"),
            Some(Align::Right) => Some("<w:jc w:val=\"right\"/>"),
            _ => None,
        };
        self.around_text(|e, _, moved| {
            e.number_captions(&c.label, &c.numbers, moved)?;
            let end = e.insert_caption(c, beside, above, align)?;
            Ok((!stay).then(|| Selection::caret(end)))
        })
    }
}
