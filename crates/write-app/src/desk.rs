//! The desk: pages lying below each other, which can be scrolled and zoomed.
use crate::{
    kit::scroll_bar,
    paint::{Painter, View},
    pictures::Pictures,
    spread::{LEAST, MOST, Spread, Zoom},
    theme::{paper, theme},
};
use gpui::{
    Bounds, Context, Corners, FocusHandle, Focusable, IntoElement, ParentElement, PinchEvent, Pixels, Point, Render,
    Role, ScrollDelta, ScrollEvent, Window, canvas, div, fill, point, prelude::*, px, size,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use write_session::Session;

/// A place on a page that must stay where it is in the window while the scale changes.
struct Hold {
    page: usize,
    part: (f32, f32),
    at: (f32, f32),
}

pub struct Desk {
    session: Rc<RefCell<Session>>,
    painter: Rc<RefCell<Painter>>,
    focus: FocusHandle,
    zoom: Zoom,
    spread: Spread,
    /// The size of the desk in the window.
    room: (f32, f32),
    scroll: (f32, f32),
    /// Where the desk begins in the window.
    origin: Point<Pixels>,
    hold: Option<Hold>,
    /// The page to go to once the pages have their place.
    go: Option<usize>,
    fresh: bool,
}

impl Focusable for Desk {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Desk {
    pub fn new(session: Session, cx: &mut Context<Self>) -> Self {
        let session = Rc::new(RefCell::new(session));
        let files = session.clone();
        Desk {
            painter: Rc::new(RefCell::new(Painter::new(Pictures::new(move |part| files.borrow().file(part))))),
            session,
            focus: cx.focus_handle(),
            zoom: Zoom::Free(1.0),
            spread: Spread::default(),
            room: (0.0, 0.0),
            scroll: (0.0, 0.0),
            origin: Point::default(),
            hold: None,
            go: None,
            fresh: false,
        }
    }

    pub fn session(&self) -> &Rc<RefCell<Session>> {
        &self.session
    }
    pub fn painter(&self) -> &Rc<RefCell<Painter>> {
        &self.painter
    }
    pub fn zoom(&self) -> Zoom {
        self.zoom
    }
    pub fn scale(&self) -> f32 {
        self.spread.scale
    }

    pub fn pages(&self) -> usize {
        self.spread.pages.len()
    }

    /// The page that is being looked at.
    pub fn current(&self) -> usize {
        let (x, y) = (self.scroll.0 + self.room.0 / 2.0, self.scroll.1 + self.room.1 * 0.4);
        self.spread.nearest(x, y).unwrap_or(0)
    }

    /// The place on a page that a place on the desk is at.
    fn place(&self, at: (f32, f32)) -> Option<Hold> {
        let (x, y) = (self.scroll.0 + at.0, self.scroll.1 + at.1);
        let page = self.spread.nearest(x, y)?;
        let r = self.spread.pages[page];
        Some(Hold { page, part: ((x - r.x) / r.w, (y - r.y) / r.h), at })
    }

    /// Changes the scale. `at` is what stays in place, or else the middle of the desk does.
    pub fn set_zoom(&mut self, zoom: Zoom, at: Option<(f32, f32)>, cx: &mut Context<Self>) {
        let at = at.unwrap_or((self.room.0 / 2.0, self.room.1 / 2.0));
        self.hold = self.place(at);
        if matches!(zoom, Zoom::Page | Zoom::Many) {
            (self.go, self.hold) = (Some(self.current()), None);
        }
        self.zoom = zoom;
        self.refresh(cx);
    }

    /// The next step up or down.
    pub fn step_zoom(&mut self, up: bool, cx: &mut Context<Self>) {
        const STEPS: [f32; 15] = [0.1, 0.25, 0.33, 0.5, 0.67, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0, 3.0, 4.0, 5.0];
        let now = self.spread.scale;
        let next = if up {
            STEPS.iter().find(|s| **s > now * 1.01).copied().unwrap_or(MOST)
        } else {
            STEPS.iter().rev().find(|s| **s < now * 0.99).copied().unwrap_or(LEAST)
        };
        self.set_zoom(Zoom::Free(next), None, cx);
    }

    pub fn scroll_by(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        self.scroll_to(self.scroll.0 + x, self.scroll.1 + y, cx);
    }

    fn scroll_to(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let old = self.scroll;
        self.scroll = (x, y);
        self.keep_inside();
        if self.scroll != old {
            cx.notify();
        }
    }

    /// Scrolls by a part of the height of the desk.
    pub fn turn(&mut self, part: f32, cx: &mut Context<Self>) {
        self.scroll_by(0.0, self.room.1 * part, cx);
    }

    pub fn go_to_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.go = Some(page);
        self.refresh(cx);
    }

    /// Puts everything in its new place. Before the first drawing the room is not known, so this waits for it.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.fresh = false;
        if self.room != (0.0, 0.0) {
            self.arrange(self.room);
        }
        cx.notify();
    }

    fn keep_inside(&mut self) {
        let most = |total: f32, room: f32| (total - room).max(0.0);
        self.scroll.0 = self.scroll.0.clamp(0.0, most(self.spread.size.0, self.room.0));
        self.scroll.1 = self.scroll.1.clamp(0.0, most(self.spread.size.1, self.room.1));
    }

    /// Puts the pages in place for the room there is.
    fn arrange(&mut self, room: (f32, f32)) {
        let first = self.spread.pages.is_empty();
        // A desk that gets wider or narrower keeps showing the same text.
        if !first && self.room != room && self.hold.is_none() && self.go.is_none() {
            let middle = (self.room.0 / 2.0, 0.0);
            self.hold = self.place(middle).map(|h| Hold { at: (room.0 / 2.0, 0.0), ..h });
        }
        let sizes: Vec<(f32, f32)> = self.session.borrow().layout().pages.iter().map(|p| p.size).collect();
        let at = self.go.unwrap_or_else(|| self.current());
        let scale = self.zoom.scale(&sizes, at, room);
        self.spread = Spread::new(&sizes, scale, room.0, self.zoom == Zoom::Many);
        self.room = room;
        if let Some(r) = self.go.take().and_then(|p| self.spread.pages.get(p)) {
            self.scroll = ((r.x + r.w / 2.0 - room.0 / 2.0), r.y - 8.0);
            self.hold = None;
        }
        if let Some(h) = self.hold.take()
            && let Some(r) = self.spread.pages.get(h.page)
        {
            self.scroll = (r.x + r.w * h.part.0 - h.at.0, r.y + r.h * h.part.1 - h.at.1);
        }
        if first {
            self.scroll.0 = (self.spread.size.0 - room.0) / 2.0;
        }
        self.keep_inside();
        self.fresh = true;
    }

    fn on_scroll(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let d = match e.delta {
            ScrollDelta::Pixels(d) => (f32::from(d.x), f32::from(d.y)),
            ScrollDelta::Lines(d) => (d.x * 40.0, d.y * 40.0),
        };
        if e.modifiers.control || e.modifiers.platform {
            let at = self.local(e.position);
            let zoom = Zoom::Free((self.spread.scale * (d.1 / 320.0).exp()).clamp(LEAST, MOST));
            self.set_zoom(zoom, Some(at), cx);
        } else if e.modifiers.shift && d.0 == 0.0 {
            self.scroll_by(-d.1, 0.0, cx);
        } else {
            self.scroll_by(-d.0, -d.1, cx);
        }
    }

    /// A place in the window as a place on the desk.
    fn local(&self, p: Point<Pixels>) -> (f32, f32) {
        (f32::from(p.x - self.origin.x), f32::from(p.y - self.origin.y))
    }

    fn paint(&self, b: Bounds<Pixels>, window: &mut Window, cx: &mut gpui::App) {
        let session = self.session.borrow();
        let layout = session.layout();
        let mut painter = self.painter.borrow_mut();
        let none = HashMap::new();
        let round = Corners::all(px(5.0));
        let place = |n: usize| {
            let r = self.spread.pages[n];
            let origin = b.origin + point(px((r.x - self.scroll.0).round()), px((r.y - self.scroll.1).round()));
            (origin, Bounds::new(origin, size(px(r.w), px(r.h))))
        };
        let seen = self.spread.visible(self.scroll.1 - 60.0, self.scroll.1 + self.room.1 + 60.0);
        // All shadows first, so that none falls on a neighbour.
        for n in seen.clone() {
            window.paint_drop_shadows(place(n).1, round, &paper());
        }
        for n in seen {
            let (origin, sheet) = place(n);
            window.paint_quad(fill(sheet, theme().surface).corner_radii(round));
            let clip = sheet.intersect(&b);
            let v = View { layout, page: n, origin, scale: self.spread.factor(), clip, selected: &none };
            window.with_content_mask(Some(gpui::ContentMask { bounds: clip }), |w| painter.page(&v, w, cx));
        }
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (me, him) = (cx.entity(), cx.entity());
        let (view, total, at) = (self.room.1, self.spread.size.1, self.scroll.1);
        let weak = cx.weak_entity();
        let set = move |y: f32, _: &mut Window, cx: &mut gpui::App| {
            let _ = weak.update(cx, |d, cx| d.scroll_to(d.scroll.0, y, cx));
        };
        let bar = scroll_bar("desk-scroll", view, total, at, set, window, cx);
        div()
            .id("desk")
            .key_context("Desk")
            .track_focus(&self.focus)
            .role(Role::Document)
            .aria_label(self.session.borrow().name())
            .relative()
            .size_full()
            .overflow_hidden()
            .on_scroll(cx.listener(Self::on_scroll))
            .on_pinch(cx.listener(|d, e: &PinchEvent, _, cx| {
                let at = d.local(e.position);
                d.set_zoom(Zoom::Free((d.spread.scale * (1.0 + e.delta)).clamp(LEAST, MOST)), Some(at), cx);
            }))
            .child(
                canvas(
                    move |b, _, cx| {
                        me.update(cx, |d, cx| {
                            d.origin = b.origin;
                            let room = (f32::from(b.size.width), f32::from(b.size.height));
                            if !d.fresh || d.room != room {
                                d.arrange(room);
                                // Others show the page and the scale, and this drawing has passed them already.
                                let me = cx.entity_id();
                                cx.defer(move |cx| cx.notify(me));
                            }
                        })
                    },
                    move |b, (), w, cx| {
                        him.update(cx, |d, cx| d.paint(b, w, cx));
                    },
                )
                .size_full(),
            )
            .child(bar)
    }
}
