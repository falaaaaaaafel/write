//! Links on the desk: what they say when the mouse rests on them, and going where they lead.
use crate::{
    desk::{Desk, Event},
    kit::told,
    size::{self, ratio},
};
use gpui::{AnyElement, Context, IntoElement, Pixels, Point, SharedString, div, prelude::*};
use write_doc::{TOP, field::LinkTo};
use write_layout::Rect;

/// Where a link leads, and the place of its words on a page.
pub type LinkSpot = (usize, Rect, LinkTo);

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
    pub(crate) fn link_at(&self, at: Point<Pixels>) -> Option<LinkSpot> {
        let (page, x, y) = self.under(at)?;
        self.session().borrow().link_under(page, x, y).map(|(to, r)| (page, r, to))
    }

    /// Goes where the link at a place leads. Tells whether there is one.
    pub(crate) fn follow_link(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let link = self.link_at(at);
        link.iter().for_each(|(.., to)| self.open_link(to, cx));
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

    /// Tells where the link under the mouse leads, when the mouse rests there.
    pub(crate) fn link_tip(&self) -> Option<AnyElement> {
        let (page, r, to) = self.link.as_ref()?;
        let (paper, k, z) = (self.spread.pages.get(*page)?, self.spread.factor(), ratio());
        let (x, y) = (paper.x + r.x * k - self.scroll.0, paper.y + r.y * k - self.scroll.1);
        let place = div()
            .id("link")
            .debug_selector(|| "link".into())
            .absolute()
            .left(size::px(x / z))
            .top(size::px(y / z))
            .w(size::px(r.w * k / z))
            .h(size::px(r.h * k / z));
        Some(told(place, meaning(to), "Ctrl+Click").into_any_element())
    }
}
