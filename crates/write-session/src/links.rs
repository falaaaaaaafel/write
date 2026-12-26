//! The links in the text: making, changing and following them.
use crate::{Error, Session};
use write_doc::{LinkGoal, LinkHere, Selection, field::LinkTo};
use write_layout::Rect;

impl Session {
    /// The link that the caret or what is selected is in.
    pub fn link_here(&self) -> Option<LinkHere> {
        self.snapshot().link_at(self.selection)
    }

    /// The words that a link here has or would have. `None` where they cannot be typed anew, as when a picture is
    /// among them.
    pub fn link_text(&self) -> Option<String> {
        let snap = self.snapshot();
        let (from, to) = match self.link_here() {
            Some(l) => (l.range.start, l.range.end),
            None => snap.ordered(self.selection)?,
        };
        let p = snap.para(from.para).filter(|_| from.para == to.para)?;
        let part = from.at..to.at;
        let plain = |r: &write_doc::model::Run| r.obj.as_ref().is_none_or(|o| !o.is_letter());
        let within = p.spans().filter(|(at, r)| *at < part.end && part.start < at + r.len);
        within.into_iter().all(|(_, r)| plain(r)).then(|| p.plain_in(part))
    }

    /// Makes what is selected a link, or lets the one that is there lead elsewhere. With `text` it says that from
    /// then on. The caret goes after it.
    pub fn set_link(&mut self, to: &LinkGoal, text: Option<&str>) -> Result<(), Error> {
        if matches!(to, LinkGoal::Address(a) if a.trim().is_empty()) {
            return Err(Error::NoAddress);
        }
        if self.link_here().is_none() && !self.snapshot().can_link(self.selection) {
            return Err(Error::HalfField);
        }
        self.check_told(&[self.selection.anchor, self.selection.head])?;
        let text = text.filter(|_| self.link_text().is_some());
        let pen = self.pen();
        self.around_text(|e, s, moved| Ok(e.set_link(s, to, text, pen.setting(), moved)?.map(Selection::caret)))
    }

    /// Takes the links off what is selected, or the one at the caret. The words stay.
    pub fn remove_link(&mut self) -> Result<(), Error> {
        self.check_told(&[self.selection.anchor, self.selection.head])?;
        self.around_text(|e, s, moved| e.remove_link(s, moved).map(|()| None))
    }

    /// Where the link leads that is at a point on a page, and the place of its words in that line.
    pub fn link_under(&self, page: usize, x: f32, y: f32) -> Option<(LinkTo, Rect)> {
        let (id, ..) = self.layout().hit(page, x, y, self.areas())?;
        let snap = self.snapshot();
        let (story, p) = snap.stories.iter().find_map(|s| Some((s, s.para(id)?)))?;
        let over = |at: std::ops::Range<usize>| {
            self.layout().cover(id, at).into_iter().find(|(on, r)| *on == page && r.contains(x, y))
        };
        snap.links(&story.part, p).into_iter().find_map(|l| Some((over(l.range)?, l.to))).map(|((_, r), to)| (to, r))
    }
}
