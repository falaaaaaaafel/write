//! What the rulers show: the margins of the page with the caret, and the indents and tab stops of the
//! paragraph there. All of it can be pulled to another place.
use crate::{Error, Session};
use write_doc::{
    PageChange, ParaChange,
    format::{ParaFormat, Tab},
};
use write_layout::Rect;

/// The least room for text between two margins, and between two indents.
const LEAST: (f32, f32) = (36.0, 18.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// Something on a ruler that can be taken hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Margin(Side),
    /// Where the first line begins.
    First,
    /// Where the other lines begin, while the first one stays.
    Hanging,
    /// Both of these together.
    Left,
    /// Where all lines end.
    Right,
    /// A tab stop, by its place in the list.
    Stop(usize),
}

/// Places are in points from the top left corner of the paper.
#[derive(Clone, Debug, PartialEq)]
pub struct Ruler {
    pub page: usize,
    pub paper: (f32, f32),
    /// What is between the margins.
    pub body: Rect,
    /// From where to where the text could go without indents: in a column or a cell.
    pub area: (f32, f32),
    /// Text begins on the right.
    pub back: bool,
    pub stops: Vec<Tab>,
    left: f32,
    right: f32,
    first: f32,
}

impl Ruler {
    /// The place on the paper that is this far from where the text begins.
    pub fn place(&self, from: f32) -> f32 {
        if self.back { self.area.1 - from } else { self.area.0 + from }
    }

    /// How far a place on the paper is from where the text begins.
    pub fn from(&self, place: f32) -> f32 {
        if self.back { self.area.1 - place } else { place - self.area.0 }
    }

    pub fn at(&self, grip: Grip) -> f32 {
        let wide = self.area.1 - self.area.0;
        match grip {
            Grip::Margin(Side::Left) => self.body.x,
            Grip::Margin(Side::Right) => self.body.right(),
            Grip::Margin(Side::Top) => self.body.y,
            Grip::Margin(Side::Bottom) => self.body.bottom(),
            Grip::First => self.place(self.left + self.first),
            Grip::Hanging | Grip::Left => self.place(self.left),
            Grip::Right => self.place(wide - self.right),
            Grip::Stop(n) => self.place(self.stops.get(n).map_or(0.0, |t| t.at)),
        }
    }

    /// The closest place to this one that the grip may go to.
    pub fn allowed(&self, grip: Grip, to: f32) -> f32 {
        let ((w, h), b) = (self.paper, self.body);
        // What an indent or a stop may be, from where the text begins.
        let (least, most) = {
            let (a, z) = (self.from(0.0), self.from(w));
            (a.min(z), a.max(z))
        };
        let end = self.area.1 - self.area.0 - self.right;
        let along = |a: f32, z: f32| self.place(self.from(to).clamp(a, z.max(a)));
        match grip {
            Grip::Margin(Side::Left) => to.clamp(0.0, (b.right() - LEAST.0).max(0.0)),
            Grip::Margin(Side::Right) => to.clamp((b.x + LEAST.0).min(w), w),
            Grip::Margin(Side::Top) => to.clamp(0.0, (b.bottom() - LEAST.0).max(0.0)),
            Grip::Margin(Side::Bottom) => to.clamp((b.y + LEAST.0).min(h), h),
            Grip::First | Grip::Hanging => along(least, end - LEAST.1),
            // The first line goes along, and has to stay on the paper as well.
            Grip::Left => along(least - self.first.min(0.0), end - LEAST.1 - self.first.max(0.0)),
            Grip::Right => along(self.left.max(self.left + self.first) + LEAST.1, most),
            Grip::Stop(_) => along(0.0, most),
        }
    }
}

impl Session {
    /// The rulers for the page with the caret. There is none while the caret is nowhere to be seen.
    pub fn ruler(&self) -> Option<Ruler> {
        let head = self.selection().head;
        let caret = self.layout().caret(head.para, head.at, self.at_end, self.near)?;
        let line = self.layout().lines(head.para, self.near).into_iter().find(|l| l.page == caret.page)?;
        let shown = self.layout().shown_near(head.para, self.near)?;
        let f: &ParaFormat = &shown.format;
        let (page, section) = (&self.layout().pages[caret.page], self.section());
        let (m, (w, h)) = (section.margins, page.size);
        let (left, right) = if self.mirrored(caret.page) {
            (m.right, m.left + section.gutter)
        } else {
            (m.left + section.gutter, m.right)
        };
        Some(Ruler {
            page: caret.page,
            paper: page.size,
            body: Rect::new(left, m.top, w - left - right, h - m.top - m.bottom),
            area: (line.x, line.x + line.width),
            back: f.bidi,
            stops: f.tabs.clone(),
            left: f.left,
            right: f.right,
            first: f.first,
        })
    }

    /// Whether left and right have changed places on this page.
    fn mirrored(&self, page: usize) -> bool {
        let l = self.layout();
        l.formats.mirrored && l.pages[page].number % 2 == 0
    }

    /// Pulls something on a ruler to a place on the paper, or as close to it as it may go.
    pub fn move_grip(&mut self, grip: Grip, to: f32) -> Result<(), Error> {
        let Some(r) = self.ruler() else { return Ok(()) };
        let to = r.allowed(grip, to);
        let from = r.from(to);
        match grip {
            Grip::Margin(side) => {
                let (mirrored, section) = (self.mirrored(r.page), self.section());
                let (mut m, gutter) = (section.margins, section.gutter);
                match (side, mirrored) {
                    (Side::Top, _) => m.top = to,
                    (Side::Bottom, _) => m.bottom = r.paper.1 - to,
                    (Side::Left, false) => m.left = (to - gutter).max(0.0),
                    (Side::Right, false) => m.right = r.paper.0 - to,
                    (Side::Left, true) => m.right = to,
                    (Side::Right, true) => m.left = (r.paper.0 - to - gutter).max(0.0),
                }
                self.change_pages(false, &[PageChange::Margins(m)])
            }
            Grip::First => self.format_paras(&[ParaChange::First(from - r.left)]),
            Grip::Hanging => self.format_paras(&[ParaChange::Left(from), ParaChange::First(r.left + r.first - from)]),
            Grip::Left => self.format_paras(&[ParaChange::Left(from)]),
            Grip::Right => self.format_paras(&[ParaChange::Right(r.area.1 - r.area.0 - from)]),
            Grip::Stop(n) => match r.stops.get(n) {
                Some(t) => self.set_stop(Some(t.at), Some(Tab { at: from, ..*t })),
                None => Ok(()),
            },
        }
    }

    /// Moves the tab stop that is this far from where the text begins, takes it away, or adds one. A
    /// paragraph without that stop stays as it is.
    pub fn set_stop(&mut self, from: Option<f32>, to: Option<Tab>) -> Result<(), Error> {
        self.format_paras(&[ParaChange::Stop(from, to)])
    }
}
