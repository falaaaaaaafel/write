//! The desk: pages lying below each other, which can be scrolled, zoomed and written on.
use crate::{
    act::Act,
    clipboard::{self, Taken},
    kit::{Blink, icon, press, scroll_bar},
    pages::margin_name,
    paint::{Painter, View, stroke},
    pictures::Pictures,
    spread::{LEAST, MOST, Spread, Zoom},
    theme::{paper, theme},
};
use gpui::{
    AnyElement, App, Bounds, Context, Corners, CursorStyle, ElementInputHandler, EventEmitter, FocusHandle, Focusable,
    Hitbox, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    PinchEvent, Pixels, Point, Render, Role, ScrollDelta, ScrollEvent, SharedString, Subscription, Task, Window,
    canvas, div, fill, point, prelude::*, px, size,
};
use std::{cell::RefCell, ops::Range, rc::Rc, sync::Arc, time::Duration};
use write_doc::{
    ParaChange, Pos,
    format::{Align, LineStyle},
    model::IdMap,
};
use write_layout::{Layout, object::Rect};
use write_session::{Error, Motion, Query, Session, Unit};

/// How close to the edge of the desk the caret may come.
const EDGE: (f32, f32) = (36.0, 28.0);

/// What the desk cannot do on its own.
pub enum Event {
    Problem(SharedString),
    /// The menu is asked for at a place in the window.
    Menu(Point<Pixels>),
}

/// A place on a page that must stay where it is in the window while the scale changes.
struct Hold {
    page: usize,
    part: (f32, f32),
    at: (f32, f32),
}

/// The places that were found, and the same by paragraph.
type Found = (Arc<[(Pos, Pos)]>, IdMap<Vec<Range<u32>>>);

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

    blink: Blink,
    /// Where the mouse is while its button is held down to select.
    held: Option<Point<Pixels>>,
    /// Scrolls on while the mouse is held above or below the desk.
    pull: Option<Task<()>>,
    /// How far from the left the caret stays while it goes by whole screens.
    column: Option<f32>,
    cursor: CursorStyle,
    /// What is looked for, and how much of the desk is covered at the top while it is.
    query: Option<Query>,
    cover: f32,
    found: Option<Found>,
    /// Where the window system was last told that the caret is.
    told: Option<Bounds<Pixels>>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Event> for Desk {}

impl Focusable for Desk {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Desk {
    pub fn new(session: Session, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = Rc::new(RefCell::new(session));
        let files = session.clone();
        let focus = cx.focus_handle();
        let watch = vec![
            cx.on_focus(&focus, window, |d, _, cx| d.stir(cx)),
            cx.on_blur(&focus, window, |d, _, cx| d.rest(cx)),
            cx.observe_window_activation(window, |d, w, cx| {
                if w.is_window_active() && d.focus.is_focused(w) { d.stir(cx) } else { d.rest(cx) }
            }),
        ];
        Desk {
            painter: Rc::new(RefCell::new(Painter::new(Pictures::new(move |part| files.borrow().file(part))))),
            session,
            focus,
            zoom: Zoom::Free(1.0),
            spread: Spread::default(),
            room: (0.0, 0.0),
            scroll: (0.0, 0.0),
            origin: Point::default(),
            hold: None,
            go: None,
            fresh: false,
            blink: Blink::default(),
            held: None,
            pull: None,
            column: None,
            cursor: CursorStyle::IBeam,
            query: None,
            cover: 0.0,
            found: None,
            told: None,
            _watch: watch,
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

    /// The page that is being worked on: the one with the caret or, when that is out of sight, the
    /// one that is looked at.
    pub fn current(&self) -> usize {
        if let Some((page, r)) = self.caret_at()
            && r.bottom() > self.scroll.1
            && r.y < self.scroll.1 + self.room.1
        {
            return page;
        }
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

    /// Changes the scale. `at` is what stays in place. Without it that is the caret when it shows,
    /// or else the middle of the desk.
    pub fn set_zoom(&mut self, zoom: Zoom, at: Option<(f32, f32)>, cx: &mut Context<Self>) {
        let caret = self.caret_at().map(|(_, r)| (r.x - self.scroll.0, r.y - self.scroll.1));
        let caret = caret.filter(|c| (0.0..self.room.0).contains(&c.0) && (0.0..self.room.1).contains(&c.1));
        let at = at.or(caret).unwrap_or((self.room.0 / 2.0, self.room.1 / 2.0));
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

    /// Shows a page from its top and puts the caret there.
    pub fn go_to_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.tell(cx, |s| s.go_to_page(page));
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

    // --- Writing --------------------------------------------------------------------------------

    /// The page of the caret, and its place on the desk before scrolling.
    fn caret_at(&self) -> Option<(usize, Rect)> {
        let c = self.session.borrow().caret()?;
        let (r, k) = (self.spread.pages.get(c.page)?, self.spread.factor());
        Some((c.page, Rect::new(r.x + c.x * k, r.y + c.top * k, 0.0, c.height * k)))
    }

    /// Where the caret is in the window.
    pub fn caret_bounds(&self) -> Option<Bounds<Pixels>> {
        let (_, r) = self.caret_at()?;
        let at = self.origin + point(px(r.x - self.scroll.0), px(r.y - self.scroll.1));
        Some(Bounds::new(at, size(px(0.0), px(r.h))))
    }

    /// Lets the session do something and shows what came of it. With `follow` the caret comes into view.
    pub(crate) fn show<T>(&mut self, follow: bool, cx: &mut Context<Self>, f: impl FnOnce(&mut Session) -> T) -> T {
        let (out, changed) = {
            let mut s = self.session.borrow_mut();
            let old = s.layout().clone();
            let out = f(&mut s);
            (out, !Arc::ptr_eq(&old, s.layout()))
        };
        if self.room != (0.0, 0.0) {
            if changed {
                self.arrange(self.room);
            }
            if follow {
                self.follow();
            }
        }
        self.column = None;
        self.stir(cx);
        cx.notify();
        out
    }

    /// Changes the document. When that fails, the user hears why.
    pub(crate) fn edit<T>(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Session) -> Result<T, Error>,
    ) -> Option<T> {
        self.show(true, cx, f).map_err(|e| cx.emit(Event::Problem(e.to_string().into()))).ok()
    }

    /// The same, but what is seen stays in its place.
    fn tell(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Session) -> Result<(), Error>) {
        if let Err(e) = self.show(false, cx, f) {
            cx.emit(Event::Problem(e.to_string().into()));
        }
    }

    /// Scrolls no further than needed to show the caret.
    fn follow(&mut self) {
        let Some((_, r)) = self.caret_at() else { return };
        let near = |at: f32, from: f32, to: f32, room: f32, edge: f32, cover: f32| {
            let edge = edge.min((room - cover - (to - from)).max(0.0) / 2.0);
            at.max(to + edge - room).min(from - edge - cover)
        };
        self.scroll.0 = near(self.scroll.0, r.x, r.x, self.room.0, EDGE.0, 0.0);
        self.scroll.1 = near(self.scroll.1, r.y, r.bottom(), self.room.1, EDGE.1, self.cover);
        self.keep_inside();
    }

    /// Shows every place that has this. As much as `cover` is hidden at the top of the desk.
    pub(crate) fn mark(&mut self, query: Option<Query>, cover: f32, cx: &mut Context<Self>) {
        (self.query, self.cover) = (query, cover);
        cx.notify();
    }

    /// Finds again what is looked for, as the text may be another one.
    fn seek(&mut self) {
        let Some(query) = &self.query else { return self.found = None };
        let hits = self.session.borrow().find(query);
        if self.found.as_ref().is_some_and(|f| Arc::ptr_eq(&f.0, &hits)) {
            return;
        }
        let mut places = IdMap::<Vec<_>>::default();
        for (a, z) in hits.iter() {
            places.entry(a.para).or_default().push(a.at as u32..z.at as u32);
        }
        self.found = Some((hits, places));
    }

    /// Goes to something that may be far away, and shows it with what is around it.
    pub(crate) fn go_far<T>(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Session) -> T) -> T {
        let out = self.show(false, cx, f);
        if let Some((_, r)) = self.caret_at() {
            let (top, bottom) = (self.scroll.1 + self.cover + EDGE.1, self.scroll.1 + self.room.1 - EDGE.1);
            if r.y < top || r.bottom() > bottom {
                self.scroll.1 = r.y - self.cover - (self.room.1 - self.cover) * 0.35;
                self.keep_inside();
            }
            self.follow();
        }
        out
    }

    /// Shows the caret and lets it begin to blink.
    fn stir(&mut self, cx: &mut Context<Self>) {
        self.blink.stir(|d: &mut Desk| &mut d.blink, cx);
    }

    /// The caret is not here any more.
    fn rest(&mut self, cx: &mut Context<Self>) {
        self.blink.rest();
        cx.notify();
    }

    /// Moves the caret by a screen, and what is seen with it.
    fn go_screen(&mut self, down: bool, extend: bool, cx: &mut Context<Self>) {
        if self.session.borrow().margin().is_some() {
            return self.scroll_by(0.0, self.room.1 * if down { 0.9 } else { -0.9 }, cx);
        }
        let Some((_, from)) = self.caret_at() else { return };
        let x = self.column.unwrap_or(from.x);
        let mut to = from.y + from.h / 2.0 + self.room.1 * if down { 0.9 } else { -0.9 };
        let far = |d: &Desk| d.caret_at().map_or(0.0, |(_, r)| r.y - from.y);
        loop {
            if to < 0.0 || to > self.spread.size.1 {
                self.show(false, cx, |s| s.go(if down { Motion::End } else { Motion::Start }, extend));
                break;
            }
            let Some((page, px, py)) = self.on_page(x, to) else { return };
            self.tell(cx, |s| s.press(page, px, py, Unit::Char, extend));
            if (far(self) > 0.0) == down && far(self) != 0.0 {
                break;
            }
            // The rest of the page is empty, so the next one is the place to go.
            to = match down {
                true => self.spread.pages.get(page + 1).map_or(f32::MAX, |r| r.y + 1.0),
                false => page.checked_sub(1).map_or(-1.0, |p| self.spread.pages[p].bottom() - 1.0),
            };
        }
        // The caret keeps its place in the window.
        self.scroll_by(0.0, far(self), cx);
        self.follow();
        self.column = Some(x);
    }

    /// Does what a command asks for. Tells whether that was something for the desk.
    pub fn run(&mut self, act: &Act, cx: &mut Context<Self>) -> bool {
        match act {
            Act::ZoomIn => self.step_zoom(true, cx),
            Act::ZoomOut => self.step_zoom(false, cx),
            Act::Zoom(z) => self.set_zoom(*z, None, cx),
            Act::NextPage => self.go_to_page((self.current() + 1).min(self.pages().saturating_sub(1)), cx),
            Act::PreviousPage => self.go_to_page(self.current().saturating_sub(1), cx),
            Act::Go(motion, extend) => self.show(true, cx, |s| s.go(*motion, *extend)),
            Act::Screen(down, extend) => self.go_screen(*down, *extend, cx),
            // What is seen stays, as in Word.
            Act::SelectAll => self.show(false, cx, Session::select_all),
            Act::Type(text) => drop(self.edit(cx, |s| s.input(text))),
            Act::Enter => drop(self.edit(cx, Session::enter)),
            Act::LineBreak => drop(self.edit(cx, Session::line_break)),
            Act::Tab(back) => drop(self.edit(cx, |s| s.tab(*back))),
            Act::Erase(motion) => drop(self.edit(cx, |s| s.erase(*motion))),
            Act::Undo => drop(self.edit(cx, Session::undo)),
            Act::Redo => drop(self.edit(cx, Session::redo)),
            Act::Turn(what) => drop(self.edit(cx, |s| s.toggle(*what))),
            Act::Letters(change) => drop(self.edit(cx, |s| s.format(change))),
            Act::Align(to) => {
                let same = self.session.borrow().look().para(|p| p.align) == Some(*to);
                let to = if same { Align::Left } else { *to };
                self.edit(cx, |s| s.format_paras(&[ParaChange::Align(to)]));
            }
            Act::Paras(changes) => drop(self.edit(cx, |s| s.format_paras(changes))),
            Act::SpaceBefore => {
                let some = self.session.borrow().look().para(|p| p.before > 0.0) == Some(true);
                self.edit(cx, |s| s.format_paras(&[ParaChange::Before(if some { 0.0 } else { 12.0 })]));
            }
            Act::ClearAll => drop(self.edit(cx, Session::clear)),
            Act::List(kind) => drop(self.edit(cx, |s| s.toggle_list(kind))),
            Act::SetList(kind) => drop(self.edit(cx, |s| s.set_list(kind.as_ref()))),
            Act::Style(name) => drop(self.edit(cx, |s| s.use_named(name))),
            Act::MatchStyle(name) => drop(self.edit(cx, |s| s.match_named(name))),
            Act::RestartNumbers => drop(self.edit(cx, |s| s.restart_numbers(1))),
            Act::ContinueNumbers => drop(self.edit(cx, Session::continue_numbers)),
            Act::PageBreak => drop(self.edit(cx, Session::page_break)),
            Act::BlankPage => drop(self.edit(cx, Session::blank_page)),
            Act::Pages(changes) => drop(self.edit(cx, |s| s.change_pages(false, changes))),
            Act::Margin(footer) => {
                let page = self.current();
                self.edit(cx, |s| s.enter_margin(page, *footer));
            }
            Act::MarginBeside(next) => {
                let to = self.session.borrow().margin_beside(*next);
                if let Some((page, footer)) = to {
                    self.edit(cx, |s| s.enter_margin(page, footer));
                }
            }
            Act::LeaveMargin | Act::Escape => {
                if self.session.borrow().margin().is_none() {
                    return false;
                }
                self.edit(cx, Session::leave_margin);
            }
            Act::Numbers(footer, align) => drop(self.edit(cx, |s| s.number_pages(*footer, *align))),
            Act::NumberHere(total) => drop(self.edit(cx, |s| s.number_here(*total))),
            Act::RemoveNumbers => drop(self.edit(cx, Session::remove_numbers)),
            Act::Copy => {
                if let Some(clip) = self.session.borrow().copy() {
                    clipboard::put(clip, cx);
                }
            }
            Act::Cut => {
                if let Some(Some(clip)) = self.edit(cx, Session::cut) {
                    clipboard::put(clip, cx);
                }
            }
            Act::Paste | Act::PasteText => match clipboard::take(cx) {
                Some(Taken::Clip(c)) if *act == Act::Paste => drop(self.edit(cx, |s| s.paste(&c))),
                Some(Taken::Clip(c)) => drop(self.edit(cx, |s| s.paste_text(c.text()))),
                Some(Taken::Text(t)) => drop(self.edit(cx, |s| s.paste_text(&t))),
                None => {}
            },
            Act::Menu => {
                if let Some(b) = self.caret_bounds() {
                    cx.emit(Event::Menu(point(b.left(), b.bottom() + px(4.0))));
                }
            }
            _ => return false,
        }
        true
    }

    // --- The mouse ------------------------------------------------------------------------------

    /// A place on the desk before scrolling as a page and a place on it, in points.
    fn on_page(&self, x: f32, y: f32) -> Option<(usize, f32, f32)> {
        let page = self.spread.nearest(x, y)?;
        let (r, k) = (self.spread.pages[page], self.spread.factor());
        Some((page, (x - r.x) / k, (y - r.y) / k))
    }

    /// The same for a place in the window.
    fn under(&self, p: Point<Pixels>) -> Option<(usize, f32, f32)> {
        let (x, y) = self.local(p);
        self.on_page(x + self.scroll.0, y.clamp(0.0, self.room.1) + self.scroll.1)
    }

    /// Whether a place on a page is left of the text, from where whole lines are selected.
    fn beside(&self, page: usize, x: f32) -> bool {
        // The text in tables stands a little to the left of the other text.
        self.session.borrow().layout().pages.get(page).is_some_and(|p| x < p.body.x - 6.0)
    }

    fn on_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some((page, x, y)) = self.under(e.position) else { return };
        match e.button {
            MouseButton::Left => {
                let unit = match (self.beside(page, x), e.click_count) {
                    (true, 1) if e.modifiers.control => return self.show(false, cx, Session::select_all),
                    (true, 1) => Unit::Line,
                    (true, 2) => Unit::Para,
                    (true, _) => return self.show(false, cx, Session::select_all),
                    (false, 1) if e.modifiers.control => Unit::Sentence,
                    (false, 1) => Unit::Char,
                    (false, 2) => Unit::Word,
                    (false, _) => Unit::Para,
                };
                self.held = Some(e.position);
                self.tell(cx, |s| s.press(page, x, y, unit, e.modifiers.shift));
            }
            MouseButton::Right => {
                if !self.session.borrow().over_selection(page, x, y) {
                    self.tell(cx, |s| s.press(page, x, y, Unit::Char, false));
                }
                cx.emit(Event::Menu(e.position));
            }
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            MouseButton::Middle => {
                if let Some(text) = cx.read_from_primary().and_then(|i| i.text()) {
                    self.edit(cx, |s| {
                        s.press(page, x, y, Unit::Char, false)?;
                        s.paste_text(&text)
                    });
                }
            }
            _ => {}
        }
    }

    fn on_move(&mut self, e: &MouseMoveEvent, over: bool, cx: &mut Context<Self>) {
        if self.held.is_some() {
            if e.pressed_button != Some(MouseButton::Left) {
                return self.on_up(cx);
            }
            self.held = Some(e.position);
            self.drag(cx);
            if self.beyond() != 0.0 && self.pull.is_none() {
                self.pull = Some(cx.spawn(async move |me, cx| {
                    while me.update(cx, Self::pull_on).unwrap_or(false) {
                        cx.background_executor().timer(Duration::from_millis(16)).await;
                    }
                }));
            }
        } else if over {
            let writable = |s: &Session, page, y| s.margin().is_none() || s.margin_at(page, y).is_some();
            let text = self
                .under(e.position)
                .is_some_and(|(page, x, y)| !self.beside(page, x) && writable(&self.session.borrow(), page, y));
            let cursor = if text { CursorStyle::IBeam } else { CursorStyle::Arrow };
            if self.cursor != cursor {
                self.cursor = cursor;
                cx.notify();
            }
        }
    }

    fn drag(&mut self, cx: &mut Context<Self>) {
        if let Some((page, x, y)) = self.held.and_then(|p| self.under(p)) {
            self.show(false, cx, |s| s.drag(page, x, y));
        }
    }

    /// How far above or below the desk the mouse is held.
    fn beyond(&self) -> f32 {
        self.held.map_or(0.0, |p| {
            let y = self.local(p).1;
            y.min(0.0) + (y - self.room.1).max(0.0)
        })
    }

    /// Scrolls a little further towards the mouse. Tells whether it must go on.
    fn pull_on(&mut self, cx: &mut Context<Self>) -> bool {
        let beyond = self.beyond();
        if beyond == 0.0 {
            self.pull = None;
            return false;
        }
        self.scroll_by(0.0, (beyond * 0.35).clamp(-90.0, 90.0), cx);
        self.drag(cx);
        true
    }

    fn on_up(&mut self, cx: &mut Context<Self>) {
        self.pull = None;
        if self.held.take().is_none() {
            return;
        }
        // Linux pastes what was selected last with the middle button.
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        if let Some(clip) = self.session.borrow().copy() {
            cx.write_to_primary(gpui::ClipboardItem::new_string(clip.text().into()));
        }
        cx.notify();
    }

    // --- Drawing --------------------------------------------------------------------------------

    /// Tells what the header and the footer of the page are, next to them, while one is being written.
    fn chips(&self) -> Vec<AnyElement> {
        let t = theme();
        let session = self.session.borrow();
        let Some(now) = session.margin() else { return vec![] };
        let (Some(page), Some(r)) = (session.layout().pages.get(now.page), self.spread.pages.get(now.page)) else {
            return vec![];
        };
        let (k, several) = (self.spread.factor(), session.layout().sections.len() > 1);
        const HIGH: f32 = 24.0;
        let chip = |footer: bool| {
            let m = session.margin_of(now.page, footer)?;
            let on = footer == now.footer;
            let name = margin_name(&m);
            let edge = if footer { page.body.bottom() } else { page.body.y };
            let y = r.y + edge * k - self.scroll.1 + if footer { -HIGH } else { 0.0 };
            let more = several.then(|| {
                let same = if m.shared { "  ·  Same as Previous" } else { "" };
                format!("Section {}{same}", m.section + 1)
            });
            // The one that is being written is only a sign, and the other one leads there.
            let chip = if on {
                div().id(name).aria_label(name).debug_selector(|| name.into())
            } else {
                press(name, name, Act::Margin(footer), true)
            };
            let chip = chip
                .absolute()
                .left(px(r.x - self.scroll.0 + 6.0))
                .top(px(y))
                .h(px(HIGH))
                .px(px(9.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .map(|d| if footer { d.rounded_t(px(8.0)) } else { d.rounded_b(px(8.0)) })
                .text_size(px(12.0))
                .bg(if on { t.rose } else { t.surface })
                .text_color(if on { t.on_accent } else { t.rose })
                .when(!on, |d| d.border_color(t.rose.opacity(0.55)).hover(|s| s.bg(t.hover)))
                .cursor_default()
                .child(icon(
                    if footer { "page-footer-duo" } else { "page-header-duo" },
                    14.0,
                    if on { t.on_accent } else { t.rose },
                ))
                .child(name)
                .children(more.map(|m| div().opacity(0.85).child(m)));
            Some(chip.into_any_element())
        };
        [false, true].into_iter().filter_map(chip).collect()
    }

    fn paint(&mut self, b: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.seek();
        let none = IdMap::default();
        let found = self.found.as_ref().map_or(&none, |f| &f.1);
        let session = self.session.borrow();
        let layout: &Arc<Layout> = session.layout();
        let mut painter = self.painter.borrow_mut();
        let (selected, nothing, margin) = (session.selected(), IdMap::default(), session.margin());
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
        let caret = session.caret().filter(|_| self.blink.lit && !session.any_selected());
        let composed = session.composed().map(|(a, z)| layout.cover(a.para, a.at..z.at)).unwrap_or_default();
        for n in seen {
            let (origin, sheet) = place(n);
            window.paint_quad(fill(sheet, theme().surface).corner_radii(round));
            let clip = sheet.intersect(&b);
            // The same header is on other pages too, but only this one has the selection.
            let selected = if margin.is_none_or(|m| m.page == n) { &selected } else { &nothing };
            let scale = self.spread.factor();
            let v = View { layout, page: n, origin, scale, clip, selected, found, margins: None };
            window.with_content_mask(Some(gpui::ContentMask { bounds: clip }), |w| {
                if margin.is_some() {
                    // The text lies under a veil while a header is being written.
                    painter.page(&View { margins: Some(false), ..v }, w, cx);
                    w.paint_quad(fill(sheet, theme().surface.opacity(0.62)).corner_radii(round));
                    painter.page(&View { margins: Some(true), ..v }, w, cx);
                    let (body, long) = (layout.pages[n].body, layout.pages[n].size.0);
                    for y in [body.y, body.bottom()] {
                        let ink = theme().rose.opacity(0.55);
                        stroke(v.at(0.0, y), v.at(long, y), px(1.0), LineStyle::Dashed, ink, w);
                    }
                } else {
                    painter.page(&v, w, cx);
                }
                // A line under what an input method is still putting together.
                for (_, r) in composed.iter().filter(|(page, _)| *page == n) {
                    let line = v.rect(Rect::new(r.x, r.bottom() - 1.0, r.w, 0.8));
                    w.paint_quad(fill(line, theme().accent));
                }
                if let Some(c) = caret.filter(|c| c.page == n) {
                    let wide = v.len(1.3).max(px(1.5)).min(px(3.0));
                    let at = v.at(c.x, c.top) - point(wide / 2.0, px(0.0));
                    let bar = Bounds::new(at, size(wide, v.len(c.height)));
                    w.paint_quad(fill(bar, theme().accent).corner_radii(wide / 2.0));
                }
            });
        }
        drop((session, painter));
        // Input methods show their choices next to the caret.
        let at = self.caret_bounds();
        if self.told != at {
            self.told = at;
            window.invalidate_character_coordinates();
        }
    }

    /// Listens to the mouse, also outside the desk while its button is held down.
    fn listen(b: Bounds<Pixels>, hitbox: &Hitbox, me: &gpui::Entity<Desk>, window: &mut Window, cx: &App) {
        window.set_cursor_style(me.read(cx).cursor, hitbox);
        let (desk, hit) = (me.clone(), hitbox.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
            if phase.bubble() && hit.is_hovered(w) {
                desk.update(cx, |d, cx| d.on_down(e, w, cx));
            }
        });
        let (desk, hit) = (me.clone(), hitbox.clone());
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
            if phase.bubble() {
                let over = hit.is_hovered(w);
                desk.update(cx, |d, cx| d.on_move(e, over, cx));
            }
        });
        let desk = me.clone();
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() && e.button == MouseButton::Left {
                desk.update(cx, |d, cx| d.on_up(cx));
            }
        });
        let input = ElementInputHandler::new(b, me.clone());
        window.handle_input(&me.read(cx).focus.clone(), input, cx);
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (me, him) = (cx.entity(), cx.entity());
        let (view, total, at) = (self.room.1, self.spread.size.1, self.scroll.1);
        let weak = cx.weak_entity();
        let set = move |y: f32, _: &mut Window, cx: &mut App| {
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
                    move |b, w, cx| {
                        me.update(cx, |d, cx| {
                            d.origin = b.origin;
                            let room = (f32::from(b.size.width), f32::from(b.size.height));
                            if !d.fresh || d.room != room {
                                d.arrange(room);
                                // Others show the page and the scale, and this drawing has passed them already.
                                let me = cx.entity_id();
                                cx.defer(move |cx| cx.notify(me));
                            }
                        });
                        w.insert_hitbox(b, HitboxBehavior::Normal)
                    },
                    move |b, hitbox, w, cx| {
                        him.update(cx, |d, cx| d.paint(b, w, cx));
                        Desk::listen(b, &hitbox, &him, w, cx);
                    },
                )
                .size_full(),
            )
            .children(self.chips())
            .child(bar)
    }
}
