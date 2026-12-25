//! Links and the marks of notes on the desk: what they say when the mouse rests on them, and going where links lead.
use crate::{
    desk::{Desk, Event},
    kit::told,
    notes::start_of,
    size::{self, ratio},
};
use gpui::{AnyElement, Context, IntoElement, Pixels, Point, SharedString, div, prelude::*};
use write_doc::{NoteRef, TOP, field::LinkTo};
use write_layout::Rect;

/// What leads somewhere.
#[derive(Clone, Debug, PartialEq)]
pub enum Lead {
    Link(LinkTo),
    /// The mark of a note in the text.
    Note(NoteRef),
    /// The number that a note itself begins with.
    Back,
}

/// That, and its place on a page.
pub type LeadSpot = (usize, Rect, Lead);

/// The kinds of addresses that Write hands over to the desktop. Anything else could start a program.
const SCHEMES: [&str; 3] = ["http", "https", "mailto"];

/// What a link says about where it leads.
fn meaning(to: &LinkTo) -> SharedString {
    match to {
        LinkTo::Address(a) => a.strip_prefix("mailto:").unwrap_or(a).to_string().into(),
        LinkTo::Bookmark(name) if name.eq_ignore_ascii_case(TOP) => "Top of the document".into(),
        // Names that programs gave mean nothing to people.
        LinkTo::Bookmark(name) if name.starts_with('_') => "A place in this document".into(),
        LinkTo::Bookmark(name) => format!("Bookmark {name}").into(),
    }
}

impl Desk {
    /// The link at a place in the window.
    fn link_at(&self, at: Point<Pixels>) -> Option<LinkTo> {
        let (page, x, y) = self.under(at)?;
        self.session().borrow().link_under(page, x, y).map(|l| l.0)
    }

    /// What there is at a place in the window that leads somewhere.
    pub(crate) fn lead_at(&self, at: Point<Pixels>) -> Option<LeadSpot> {
        let (page, x, y) = self.under(at)?;
        let s = self.session().borrow();
        let link = s.link_under(page, x, y).map(|(to, r)| (page, r, Lead::Link(to)));
        link.or_else(|| {
            let (note, r, number) = s.note_under(page, x, y)?;
            Some((page, r, if number { Lead::Back } else { Lead::Note(note) }))
        })
    }

    /// Goes where the link at a place leads. Tells whether there is one.
    pub(crate) fn follow_link(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let link = self.link_at(at);
        link.iter().for_each(|to| self.open_link(to, cx));
        link.is_some()
    }

    pub(crate) fn open_link(&mut self, to: &LinkTo, cx: &mut Context<Self>) {
        let wrong = match to {
            LinkTo::Bookmark(name) => match self.show(true, cx, |s| s.go_to_bookmark(name)) {
                Ok(true) => return,
                Ok(false) => "The place that this link leads to is not in the document any more.".to_string(),
                Err(e) => e.to_string(),
            },
            LinkTo::Address(a) => {
                let scheme = a.split_once(':').map_or("", |s| s.0).to_lowercase();
                if SCHEMES.contains(&&*scheme) {
                    return cx.open_url(a);
                }
                format!("Write opens links to web pages and e-mail addresses only. This one leads to “{a}”.")
            }
        };
        cx.emit(Event::Problem(wrong.into()));
    }

    /// Tells where what is under the mouse leads, when the mouse rests there. A note says what is in it.
    pub(crate) fn lead_tip(&self) -> Option<AnyElement> {
        let (page, r, lead) = self.lead.as_ref()?;
        let (name, text, key) = match lead {
            Lead::Link(to) => ("link", meaning(to), "Ctrl+Click"),
            Lead::Back => ("note", "Back to the text".into(), "Double-Click"),
            Lead::Note(note) => {
                let says = self.session().borrow().snapshot().note_says(note).filter(|t| !t.is_empty());
                ("note", says.map_or("Empty note".into(), |t| start_of(&t).into()), "Double-Click")
            }
        };
        let (paper, k, z) = (self.spread.pages.get(*page)?, self.spread.factor(), ratio());
        let (x, y) = (paper.x + r.x * k - self.scroll.0, paper.y + r.y * k - self.scroll.1);
        let place = div()
            .id("lead")
            .debug_selector(|| name.into())
            .absolute()
            .left(size::px(x / z))
            .top(size::px(y / z))
            .w(size::px(r.w * k / z))
            .h(size::px(r.h * k / z));
        Some(told(place, text, key).into_any_element())
    }
}
