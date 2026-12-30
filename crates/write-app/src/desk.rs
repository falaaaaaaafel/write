//! The desk: pages lying below each other, which can be scrolled, zoomed and written on.
use crate::{
    act::{Act, Mend, Work},
    amount::Measure,
    choices::settings,
    clipboard::{self, Taken},
    files::paper as paper_size,
    grips::{self, Grab, Outcome},
    kit::{Blink, chip, icon, press, scroll_bar},
    lines::{self, Pull},
    links::{Lead, LeadSpot},
    notes,
    pages::margin_name,
    paint::{Painter, View, stroke},
    pictures::Pictures,
    reader::Telling,
    size::{self, ratio},
    spelling::proofreading,
    spread::{LEAST, MOST, Rows, Spread, Zoom, foot},
    structure::{self, Room},
    theme::{deep, on_page, paper, theme},
    window::Tab,
};
use gpui::{
    AccessibleAction, AnyElement, App, Bounds, Context, Corners, CursorStyle, DragMoveEvent, ElementInputHandler,
    EventEmitter, ExternalPaths, FocusHandle, Focusable, Hitbox, HitboxBehavior, IntoElement, ModifiersChangedEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, PinchEvent, Pixels, Point, Render, Role,
    ScrollDelta, ScrollEvent, SharedString, Subscription, Task, Window, accesskit::ActionData, canvas, div, fill,
    point, prelude::*, px, size,
};
use std::{
    cell::RefCell,
    ops::Range,
    path::PathBuf,
    rc::{Rc, Weak},
    sync::Arc,
    time::{Duration, Instant},
};
use write_doc::{
    Contents, Keep, Like, ParaChange, Pos,
    format::{Align, LineStyle},
    model::{IdMap, NodeId},
};
use write_layout::{Caret, Layout, Rect};
use write_session::{
    BadPicture, Checking, Error, Hold, Marked, Mistake, Motion, NewPicture, Proof, Query, Session, TableSpot, Unit,
    guarded,
};

/// How close to the edge of the desk the caret may come.
const EDGE: (f32, f32) = (36.0, 28.0);

/// What the desk cannot do on its own.
pub enum Event {
    Problem(SharedString),
    /// The menu is asked for at a place in the window.
    Menu(Point<Pixels>),
    /// There is something new, or something was pressed twice: the tab for it is wanted.
    Tab(Tab),
}

/// Where new pictures come from.
pub(crate) enum Source {
    Files(Vec<PathBuf>),
    /// The bytes of a file.
    Clipboard(Vec<u8>),
}

impl Source {
    /// Reads the pictures, and tells what was wrong with others.
    fn read(self) -> (Vec<NewPicture>, Option<SharedString>) {
        match self {
            Source::Files(files) => {
                let (good, bad): (Vec<_>, Vec<_>) = files.iter().map(|f| NewPicture::read(f)).partition(Result::is_ok);
                let more = match bad.len().saturating_sub(1) {
                    0 => String::new(),
                    1 => " One more could not be used either.".to_string(),
                    n => format!(" {n} more could not be used either."),
                };
                let wrong = bad.into_iter().find_map(Result::err).map(|e| format!("{e}{more}").into());
                (good.into_iter().flatten().collect(), wrong)
            }
            Source::Clipboard(bytes) => match NewPicture::of(bytes) {
                Ok(p) => (vec![p], None),
                Err(e) => {
                    let what = match e {
                        BadPicture::Unknown => "is of a kind that Write cannot read",
                        BadPicture::Damaged => "is damaged or incomplete",
                        BadPicture::TooLarge => "has too many pixels for Write",
                    };
                    (vec![], Some(format!("The picture on the clipboard {what}.").into()))
                }
            },
        }
    }
}

/// A place on a page that must stay where it is in the window while the scale changes.
struct Fixed {
    page: usize,
    part: (f32, f32),
    at: (f32, f32),
}

/// Selected text that the mouse has hold of.
struct Carry {
    from: Point<Pixels>,
    now: Point<Pixels>,
    /// It was moved, so that it is no click.
    going: bool,
    /// Leaves a copy where it was.
    copy: bool,
}

/// How long after a change the fields follow. That is longer than between two keys.
const SETTLE_AFTER: Duration = Duration::from_millis(400);

/// The text of a desk stays as it is while there is one of these, unless somebody changes it.
pub(crate) struct Stay(#[allow(dead_code)] Rc<()>);

/// How far the mouse goes before what it holds comes along.
const FIRM: f32 = 4.0;

fn moved(from: Point<Pixels>, to: Point<Pixels>) -> bool {
    f32::from(to.x - from.x).hypot(f32::from(to.y - from.y)) > FIRM
}

/// The places that were found, and the same by paragraph.
type Found = (Arc<[(Pos, Pos)]>, IdMap<Vec<Range<u32>>>);

pub struct Desk {
    session: Rc<RefCell<Session>>,
    painter: Rc<RefCell<Painter>>,
    focus: FocusHandle,
    zoom: Zoom,
    pub(crate) spread: Spread,
    /// The size of the desk in the window.
    room: (f32, f32),
    pub(crate) scroll: (f32, f32),
    /// Where the desk begins in the window.
    origin: Point<Pixels>,
    hold: Option<Fixed>,
    stay: Weak<()>,
    /// The page to go to once the pages have their place.
    go: Option<usize>,
    fresh: bool,

    blink: Blink,
    /// Where the mouse is while its button is held down to select.
    held: Option<Point<Pixels>>,
    /// The picture that the mouse has hold of instead.
    grab: Option<Grab>,
    /// Or the line of a table.
    line: Option<Pull>,
    /// Or the selected text.
    carry: Option<Carry>,
    /// The look that goes to what is selected next, and whether it goes on after that.
    painting: Option<(Like, bool)>,
    /// The look that was copied.
    look: Option<Like>,
    /// What of a table is below the mouse, and on which page.
    spot: Option<(usize, TableSpot)>,
    /// Files that are held over the text, and where they would go.
    landing: Option<(Caret, Vec<PathBuf>)>,
    /// Scrolls on while the mouse is held above or below the desk.
    rolling: Option<Task<()>>,
    /// Brings fields up to date once the user stops for a moment.
    settling: Option<Task<()>>,
    /// How long the user has to stop for that. It is longer in a document where it takes long.
    settle_after: Duration,
    /// How far from the left the caret stays while it goes by whole screens.
    column: Option<f32>,
    cursor: CursorStyle,
    /// The link or the mark of a note under the mouse, and whether the key is down with which a click goes where a link
    /// leads.
    pub(crate) lead: Option<LeadSpot>,
    following: bool,
    /// What is looked for, and how much of the desk is covered at the top while it is.
    query: Option<Query>,
    cover: f32,
    found: Option<Found>,
    /// Whether signs tell what the pages are made of.
    structure: bool,
    signs: bool,
    /// How mistakes are looked for.
    checking: Option<Checking>,
    /// Reads the whole document while the window goes on.
    reading: Option<Task<()>>,
    /// Where the window system was last told that the caret is.
    told: Option<Bounds<Pixels>>,
    /// What screen readers know of the pages.
    pub(crate) telling: Rc<RefCell<Telling>>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Event> for Desk {}

impl Focusable for Desk {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Which pages these are, counted from one: "Page 2", or "Pages 1–3, 7".
fn page_list(pages: &[usize]) -> String {
    let mut runs: Vec<(usize, usize)> = vec![];
    for n in pages.iter().map(|n| n + 1) {
        match runs.last_mut() {
            Some(r) if r.1 + 1 == n => r.1 = n,
            _ => runs.push((n, n)),
        }
    }
    const MOST: usize = 4;
    let one = |r: &(usize, usize)| if r.0 == r.1 { r.0.to_string() } else { format!("{}–{}", r.0, r.1) };
    let rest = if runs.len() > MOST { ", …" } else { "" };
    let all = runs.iter().take(MOST).map(one).collect::<Vec<_>>().join(", ");
    format!("{} {all}{rest}", if pages.len() == 1 { "Page" } else { "Pages" })
}

#[test]
fn pages_are_counted_from_one() {
    assert_eq!(page_list(&[1]), "Page 2");
    assert_eq!(page_list(&[0, 1, 2, 6]), "Pages 1–3, 7");
    assert_eq!(page_list(&[0, 2, 4, 6]), "Pages 1, 3, 5, 7");
    assert_eq!(page_list(&[0, 2, 4, 6, 7, 9]), "Pages 1, 3, 5, 7–8, …");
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
            stay: Weak::new(),
            go: None,
            fresh: false,
            blink: Blink::default(),
            held: None,
            grab: None,
            line: None,
            carry: None,
            painting: None,
            look: None,
            spot: None,
            landing: None,
            rolling: None,
            settling: None,
            settle_after: SETTLE_AFTER,
            column: None,
            cursor: CursorStyle::IBeam,
            lead: None,
            following: false,
            query: None,
            cover: 0.0,
            found: None,
            structure: false,
            signs: false,
            checking: None,
            reading: None,
            told: None,
            telling: Rc::default(),
            _watch: watch,
        }
    }

    pub fn session(&self) -> &Rc<RefCell<Session>> {
        &self.session
    }
    pub fn painter(&self) -> &Rc<RefCell<Painter>> {
        &self.painter
    }
    /// Whether the look of some text goes to what is selected next.
    pub(crate) fn painting(&self) -> bool {
        self.painting.is_some()
    }
    pub(crate) fn origin(&self) -> Point<Pixels> {
        self.origin
    }
    /// Where a place on a page is in the window.
    pub fn in_window(&self, page: usize, x: f32, y: f32) -> Point<Pixels> {
        let (r, k) = (self.spread.pages[page], self.spread.factor());
        self.origin + point(px(r.x + x * k - self.scroll.0), px(r.y + y * k - self.scroll.1))
    }
    /// Points on a page to pixels in the window.
    pub(crate) fn factor(&self) -> f32 {
        self.spread.factor()
    }
    /// The pages of which something shows.
    pub(crate) fn seen(&self) -> Range<usize> {
        self.spread.visible(self.scroll.1, self.scroll.1 + self.room.1)
    }
    /// Where something on a page is, from the top left corner of the desk.
    pub(crate) fn on_desk(&self, page: usize, r: Rect) -> Bounds<Pixels> {
        let zoom = self.factor();
        let p = self.spread.pages.get(page).copied().unwrap_or_default();
        let at = point(px(p.x + r.x * zoom - self.scroll.0), px(p.y + r.y * zoom - self.scroll.1));
        Bounds::new(at, size(px(r.w * zoom), px(r.h * zoom)))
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
        if let Some((page, r)) = self.focus_at()
            && r.bottom() > self.scroll.1
            && r.y < self.scroll.1 + self.room.1
        {
            return page;
        }
        let (x, y) = (self.scroll.0 + self.room.0 / 2.0, self.scroll.1 + self.room.1 * 0.4);
        self.spread.nearest(x, y).unwrap_or(0)
    }

    /// The place on a page that a place on the desk is at.
    fn place(&self, at: (f32, f32)) -> Option<Fixed> {
        let (x, y) = (self.scroll.0 + at.0, self.scroll.1 + at.1);
        let page = self.spread.nearest(x, y)?;
        let r = self.spread.pages[page];
        Some(Fixed { page, part: ((x - r.x) / r.w, (y - r.y) / r.h), at })
    }

    /// Changes the scale. `at` is what stays in place. Without it that is the caret when it shows,
    /// or else the middle of the desk.
    pub fn set_zoom(&mut self, zoom: Zoom, at: Option<(f32, f32)>, cx: &mut Context<Self>) {
        let caret = self.focus_at().map(|(_, r)| (r.x - self.scroll.0, r.y - self.scroll.1));
        let caret = caret.filter(|c| (0.0..self.room.0).contains(&c.0) && (0.0..self.room.1).contains(&c.1));
        let at = at.or(caret).unwrap_or((self.room.0 / 2.0, self.room.1 / 2.0));
        self.hold = self.place(at);
        if matches!(zoom, Zoom::Page | Zoom::Many) {
            (self.go, self.hold) = (Some(self.current()), None);
        }
        self.zoom = zoom;
        self.refresh(cx);
    }

    pub fn show_structure(&mut self, on: bool, cx: &mut Context<Self>) {
        self.structure = on;
        cx.notify();
    }

    /// Shows what is in the text without being seen: spaces, breaks, and text that is hidden.
    pub fn show_signs(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.signs != on {
            self.signs = on;
            self.session.borrow_mut().reveal(on);
            self.refresh(cx);
        }
    }

    pub fn shows_signs(&self) -> bool {
        self.signs
    }

    /// Does what the user chose for all documents.
    pub(crate) fn heed(&mut self, cx: &mut Context<Self>) {
        let now = settings(cx);
        self.show_signs(now.signs, cx);
        if self.checking != Some(now.checking) {
            // Only another way to read makes it worth it to read all of it again.
            if self.checking.is_none_or(|c| c.guess != now.checking.guess) {
                let by = proofreading(cx);
                self.session.borrow_mut().proofread(Some(by));
                self.reading = None;
            }
            self.checking = Some(now.checking);
            self.read_soon(cx);
            cx.notify();
        }
    }

    /// Whether mistakes in this document get a mark.
    fn shows_mistakes(&self) -> bool {
        self.checking.is_some_and(|c| c.marks) && !self.session.borrow().hides_mistakes()
    }

    /// Reads the document while the window goes on, if that was not done yet.
    fn read_soon(&mut self, cx: &mut Context<Self>) {
        if self.reading.is_some() || !self.shows_mistakes() {
            return;
        }
        let Some(work) = self.session.borrow().proof_work() else { return };
        let name = self.session.borrow().name();
        let read = cx.background_spawn(async move { guarded(&name, || Ok(work.run())) });
        self.reading = Some(cx.spawn(async move |me, cx| {
            let proof = read.await;
            let _ = me.update(cx, |d, cx| {
                d.reading = None;
                // It may have been read in the meantime, for somebody who could not wait.
                if !d.session.borrow().is_proofread() {
                    d.take_proof(proof, cx);
                }
            });
        }));
    }

    /// The same, for somebody who waits for it.
    pub(crate) fn read_now(&mut self, cx: &mut Context<Self>) {
        let Some(work) = self.session.borrow().proof_work() else { return };
        let name = self.session.borrow().name();
        self.take_proof(guarded(&name, || Ok(work.run())), cx);
    }

    fn take_proof(&mut self, proof: Result<Proof, Error>, cx: &mut Context<Self>) {
        let mut s = self.session.borrow_mut();
        match proof {
            Ok(proof) => s.take_proof(proof),
            Err(_) => {
                s.proofread(None);
                cx.emit(Event::Problem("The spelling of this document could not be checked.".into()));
            }
        }
        cx.notify();
    }

    /// The characters of a paragraph that are marked as mistakes.
    pub fn marks(&self, para: NodeId) -> Vec<Range<usize>> {
        self.marks_in(&self.session.borrow(), para)
    }

    fn marks_in(&self, s: &Session, para: NodeId) -> Vec<Range<usize>> {
        let some = self.checking.is_some_and(|c| c.marks) && s.is_proofread();
        if some { s.mistakes_in(para) } else { vec![] }
    }

    /// Does something about a mistake.
    pub(crate) fn mend(&mut self, m: &Mistake, how: &Mend, cx: &mut Context<Self>) {
        match how {
            Mend::With(word) => drop(self.edit(cx, |s| s.correct(m, word))),
            Mend::Everywhere(word) => drop(self.edit(cx, |s| s.correct_all(m, word))),
            Mend::Remove => drop(self.edit(cx, |s| s.remove_mistake(m))),
            Mend::IgnoreOnce => self.show(false, cx, |s| s.ignore_mistake(m)),
            Mend::IgnoreAll => self.show(false, cx, |s| s.ignore_mistakes(&m.word)),
            Mend::Learn => {
                self.change_words(std::slice::from_ref(&m.word), &[], cx);
                cx.notify();
            }
        }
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

    /// Shows where a section begins and puts the caret there.
    pub(crate) fn go_to_section(&mut self, n: usize, cx: &mut Context<Self>) {
        self.edit(cx, |s| s.go_to_section(n));
    }

    /// Works on a chapter: a heading, by its place among all of them, with what is below it.
    pub(crate) fn work_on(&mut self, n: usize, work: Work, cx: &mut Context<Self>) {
        match work {
            Work::Go => {
                self.tell(cx, |s| s.go_to_heading(n));
                // Near the top, as what one came for is below it.
                if let Some((_, r)) = self.focus_at() {
                    self.scroll.1 = r.y - self.covered() - 2.0 * EDGE.1;
                    self.follow();
                }
            }
            Work::Select => {
                self.work_on(n, Work::Go, cx);
                self.tell(cx, |s| s.select_chapter(n));
            }
            Work::Delete => drop(self.edit(cx, |s| s.delete_chapter(n))),
            Work::Level(deeper) => drop(self.edit(cx, |s| s.level_chapter(n, deeper))),
            Work::Add(beside) => drop(self.edit(cx, |s| s.add_heading(n, beside))),
            Work::Pass(down) => {
                let to = self.session.borrow().beside_next(n, down);
                to.into_iter().for_each(|to| self.work_on(n, Work::Move(to), cx));
            }
            Work::Move(before) => {
                let place = |s: &Session, id| s.headings().iter().position(|h| h.para == id);
                let id = self.session.borrow().headings().get(n).map(|h| h.para);
                let moved = self.edit(cx, |s| s.move_chapter(n, before)).and(id);
                let now = moved.and_then(|id| place(&self.session.borrow(), id));
                now.into_iter().for_each(|n| self.work_on(n, Work::Go, cx));
            }
        }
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
            self.hold = self.place(middle).map(|h| Fixed { at: (room.0 / 2.0, 0.0), ..h });
        }
        let sizes: Vec<(f32, f32)> = self.session.borrow().layout().pages.iter().map(|p| p.size).collect();
        let at = self.go.unwrap_or_else(|| self.current());
        let scale = self.zoom.scale(&sizes, at, room);
        let rows = match self.zoom {
            Zoom::Many => {
                Rows::Many { from_right: self.session.borrow().layout().sections.first().is_some_and(|s| s.bidi) }
            }
            _ => Rows::One,
        };
        self.spread = Spread::new(&sizes, scale, room.0, rows);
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
    pub(crate) fn local(&self, p: Point<Pixels>) -> (f32, f32) {
        (f32::from(p.x - self.origin.x), f32::from(p.y - self.origin.y))
    }

    // --- Writing --------------------------------------------------------------------------------

    /// The page of the caret, and its place on the desk before scrolling.
    fn caret_at(&self) -> Option<(usize, Rect)> {
        let c = self.session.borrow().caret()?;
        let (r, k) = (self.spread.pages.get(c.page)?, self.spread.factor());
        Some((c.page, Rect::new(r.x + c.x * k, r.y + c.top * k, 0.0, c.height * k)))
    }

    /// The same for what is being worked on, which may be a picture.
    fn focus_at(&self) -> Option<(usize, Rect)> {
        let Some(p) = self.session.borrow().picture() else { return self.caret_at() };
        let (r, k) = (self.spread.pages.get(p.page)?, self.spread.factor());
        let b = grips::extent(p.rect, p.turn);
        Some((p.page, Rect::new(r.x + b.x * k, r.y + b.y * k, b.w * k, b.h * k)))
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
                self.spot = None;
            }
            if follow {
                self.follow();
            }
        }
        self.column = None;
        self.stir(cx);
        self.settle_soon(cx);
        self.read_soon(cx);
        cx.notify();
        out
    }

    fn settle_soon(&mut self, cx: &mut Context<Self>) {
        let after = self.settle_after;
        self.settling = self.session.borrow().is_stale().then(|| {
            cx.spawn(async move |me, cx| {
                loop {
                    cx.background_executor().timer(after).await;
                    if me.update(cx, Self::settle).unwrap_or(true) {
                        break;
                    }
                }
            })
        });
    }

    /// Brings fields up to date, and not again as long as the answer is kept. For all that remembers places in the text.
    pub(crate) fn stay(&mut self, cx: &mut Context<Self>) -> Stay {
        if self.session.borrow().is_stale() {
            self.settle(cx);
        }
        let stay = self.stay.upgrade().unwrap_or_default();
        self.stay = Rc::downgrade(&stay);
        Stay(stay)
    }

    /// Brings fields up to date, unless the mouse holds on to something. What is seen stays in its place.
    fn settle(&mut self, cx: &mut Context<Self>) -> bool {
        let held = self.held.is_some() || self.grab.is_some() || self.line.is_some() || self.carry.is_some();
        if held || self.stay.strong_count() > 0 || self.landing.is_some() || cx.has_active_drag() {
            return false;
        }
        let before = self.focus_at();
        let begun = Instant::now();
        self.tell(cx, Session::freshen);
        self.settle_after = SETTLE_AFTER.max(begun.elapsed() * 4);
        if let (Some((_, a)), Some((_, b))) = (before, self.focus_at())
            && (self.scroll.1..self.scroll.1 + self.room.1).contains(&a.y)
        {
            self.scroll_by(0.0, b.y - a.y, cx);
        }
        true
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
    pub(crate) fn tell(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Session) -> Result<(), Error>) {
        if let Err(e) = self.show(false, cx, f) {
            cx.emit(Event::Problem(e.to_string().into()));
        }
    }

    /// Scrolls no further than needed to show the caret or the selected picture.
    fn follow(&mut self) {
        let Some((_, r)) = self.focus_at() else { return };
        // What floats over the foot of the desk hides that much of it.
        let near = |at: f32, from: f32, to: f32, room: f32, edge: f32, cover: f32| {
            let edge = edge.min((room - cover - (to - from)).max(0.0) / 2.0);
            at.max(to + edge - room).min(from - edge - cover)
        };
        self.scroll.0 = near(self.scroll.0, r.x, r.right(), self.room.0, EDGE.0, 0.0);
        self.scroll.1 = near(self.scroll.1, r.y, r.bottom(), self.room.1 - foot(), EDGE.1, self.covered());
        self.keep_inside();
    }

    /// Shows every place that has this. As much as `cover` is hidden at the top of the desk, in lengths of
    /// the window.
    pub(crate) fn mark(&mut self, query: Option<Query>, cover: f32, cx: &mut Context<Self>) {
        (self.query, self.cover) = (query, cover);
        cx.notify();
    }

    /// What is looked for now.
    pub(crate) fn query(&self) -> Option<&Query> {
        self.query.as_ref()
    }

    fn covered(&self) -> f32 {
        self.cover * ratio()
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
        if let Some((_, r)) = self.focus_at() {
            let (top, bottom) =
                (self.scroll.1 + self.covered() + EDGE.1, self.scroll.1 + self.room.1 - foot() - EDGE.1);
            if r.y < top || r.bottom() > bottom {
                self.scroll.1 = r.y - self.covered() - (self.room.1 - self.covered()) * 0.35;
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
            Act::Go(motion, extend) => {
                self.edit(cx, |s| {
                    // The arrow keys move a picture that has a place of its own.
                    if *extend || !s.nudge_picture(*motion)? {
                        s.go(*motion, *extend);
                    }
                    Ok(())
                });
            }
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
            Act::PaintLook(on) => {
                let done = !on && self.painting.is_some();
                let look = self.session.borrow().copy_look();
                self.painting = look.filter(|_| !done).map(|look| (look, *on));
                cx.notify();
            }
            Act::CopyLook => self.look = self.session.borrow().copy_look(),
            Act::PasteLook => match self.look.clone() {
                Some(look) => drop(self.edit(cx, |s| s.paste_look(&look))),
                None => cx
                    .emit(Event::Problem("No formatting was copied yet. Press Ctrl+Alt+C on text that has it.".into())),
            },
            Act::Case(to) => drop(self.edit(cx, |s| s.change_case(*to))),
            Act::NextCase => drop(self.edit(cx, Session::next_case)),
            Act::Lines(edge, line) => drop(self.edit(cx, |s| s.surround(s.framed(), &[(*edge, *line)], None))),
            Act::Ground(paint) => drop(self.edit(cx, |s| s.surround(s.framed(), &[], Some(*paint)))),
            Act::Rule => drop(self.edit(cx, Session::horizontal_line)),
            Act::Turn(what) => drop(self.edit(cx, |s| s.toggle(*what))),
            Act::Letters(change) => drop(self.edit(cx, |s| s.format(change))),
            Act::Align(to) => {
                let (now, back) = {
                    let s = self.session.borrow();
                    let look = s.look();
                    (look.para(|p| p.align), look.para(|p| p.bidi) == Some(true))
                };
                // Pressed again, it goes back to the side where lines begin.
                let usual = if back { Align::Right } else { Align::Left };
                let to = if now == Some(*to) { usual } else { *to };
                self.edit(cx, |s| s.format_paras(&[ParaChange::Align(to)]));
            }
            Act::FromRight(on) => {
                let on = *on && self.session.borrow().look().para(|p| p.bidi) != Some(true);
                self.edit(cx, |s| s.format_paras(&[ParaChange::FromRight(on)]));
            }
            Act::Paras(changes) => drop(self.edit(cx, |s| s.format_paras(changes))),
            Act::LevelParas(deeper) => drop(self.edit(cx, |s| s.level_paras(*deeper))),
            Act::MoveParas(down) => drop(self.edit(cx, |s| s.move_paras(*down))),
            Act::Heading(n, work) => self.work_on(*n, *work, cx),
            Act::SpaceBefore => {
                let some = self.session.borrow().look().para(|p| p.before > 0.0) == Some(true);
                self.edit(cx, |s| s.format_paras(&[ParaChange::Before(if some { 0.0 } else { 12.0 })]));
            }
            Act::ClearAll => drop(self.edit(cx, Session::clear)),
            Act::List(kind) => drop(self.edit(cx, |s| s.toggle_list(kind))),
            Act::Chapters(scheme) => drop(self.edit(cx, |s| s.set_chapters(*scheme))),
            Act::SetList(kind) => drop(self.edit(cx, |s| s.set_list(kind.as_ref()))),
            Act::Style(name) => drop(self.edit(cx, |s| s.use_named(name))),
            Act::MatchStyle(name) => drop(self.edit(cx, |s| s.match_named(name))),
            Act::Contents(levels, titled) => {
                _ = self.edit(cx, |s| s.insert_contents(&Contents::headings(*levels), *titled));
            }
            Act::UpdateList => drop(self.edit(cx, Session::renew_list)),
            Act::RemoveList => drop(self.edit(cx, Session::remove_list)),
            Act::ContentsLevel(level) => drop(self.edit(cx, |s| s.set_contents_level(*level))),
            Act::DeleteCitation => {
                let here = self.session.borrow().citation_here();
                if let Some(c) = here {
                    self.edit(cx, |s| s.change_citation(&c, &[]));
                }
            }
            Act::SourceList(title) => drop(self.edit(cx, |s| s.insert_source_list(*title))),
            Act::UpdateCitations => drop(self.edit(cx, Session::renew_citations)),
            Act::UpdateAll => drop(self.edit(cx, Session::renew)),
            Act::DeleteMark(at) => drop(self.edit(cx, |s| s.remove_entry(*at))),
            Act::UpdateFields => drop(self.edit(cx, |s| match s.list_here() {
                Some(_) => s.renew_list(),
                None => s.renew(),
            })),
            Act::OpenLink => {
                let here = self.session.borrow().link_here();
                here.iter().for_each(|l| self.open_link(&l.to, cx));
            }
            Act::Note(kind) => drop(self.edit(cx, |s| s.insert_note(*kind, None))),
            Act::NextNote(kind, after) => drop(self.show(true, cx, |s| s.next_note(*kind, *after))),
            Act::CrossNote => drop(self.show(true, cx, Session::cross_note)),
            Act::ConvertNotes(kind) => drop(self.edit(cx, |s| notes::convert(s, *kind))),
            Act::ConvertNote | Act::DeleteNote => {
                let here = self.session.borrow().note_here();
                if let Some(note) = here {
                    self.edit(cx, |s| match act {
                        Act::DeleteNote => s.delete_note(&note),
                        _ => s.convert_notes(&[note]),
                    });
                }
            }
            Act::RemoveLink => drop(self.edit(cx, Session::remove_link)),
            Act::RestartNumbers => drop(self.edit(cx, |s| s.restart_numbers(1))),
            Act::ContinueNumbers => drop(self.edit(cx, Session::continue_numbers)),
            Act::PageBreak => drop(self.edit(cx, Session::page_break)),
            Act::BlankPage => drop(self.edit(cx, Session::blank_page)),
            Act::Pages(scope, changes) => drop(self.edit(cx, |s| s.change_pages(*scope, changes))),
            Act::ColumnBreak => drop(self.edit(cx, Session::column_break)),
            Act::SectionBreak(start) => drop(self.edit(cx, |s| s.section_break(*start))),
            Act::JoinSections(first) => drop(self.edit(cx, |s| s.join_sections(*first, Keep::First))),
            Act::JoinKeeping(first, keep) => drop(self.edit(cx, |s| s.join_sections(*first, *keep))),
            Act::LinkMargin(on) => drop(self.edit(cx, |s| s.link_margin(*on))),
            Act::DropMargin => drop(self.edit(cx, |s| s.link_margin(true))),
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
            Act::Escape
                if self.grab.take().is_some()
                    || self.line.take().is_some()
                    || self.carry.take().is_some()
                    || self.painting.take().is_some() =>
            {
                self.rolling = None;
                cx.notify();
            }
            Act::Escape if self.session.borrow().picture().is_some() => self.show(false, cx, Session::leave_picture),
            Act::LeaveMargin | Act::Escape => {
                if self.session.borrow().margin().is_none() {
                    return false;
                }
                self.edit(cx, Session::leave_margin);
            }
            Act::Numbers(footer, align) => drop(self.edit(cx, |s| s.number_pages(*footer, *align))),
            Act::NumberHere(total) => drop(self.edit(cx, |s| s.number_here(*total))),
            Act::RemoveNumbers => drop(self.edit(cx, Session::remove_numbers)),
            Act::ResetPicture => drop(self.edit(cx, Session::reset_picture)),
            Act::Wrap(to) => drop(self.edit(cx, |s| s.wrap_picture(*to))),
            Act::Spot(across, down) => drop(self.edit(cx, |s| s.spot_picture(*across, *down))),
            Act::Layer(to) => drop(self.edit(cx, |s| s.layer_picture(*to))),
            Act::PictureWidth(v) => drop(self.edit(cx, |s| s.size_picture(Some(*v), None))),
            Act::PictureHeight(v) => drop(self.edit(cx, |s| s.size_picture(None, Some(*v)))),
            Act::InsertTable(columns, rows) => {
                let auto = settings(cx).table_caption;
                let new = |s: &mut Session| match &auto {
                    Some(auto) => s.insert_captioned_table(*columns, *rows, auto),
                    None => s.insert_table(*columns, *rows),
                };
                if self.edit(cx, new).is_some() {
                    cx.emit(Event::Tab(Tab::TableDesign));
                }
            }
            Act::Table(change) => drop(self.edit(cx, |s| s.change_table(change))),
            Act::SelectCells(unit) => self.show(false, cx, |s| s.select_cells(*unit)),
            Act::AlignCells(across, down) => drop(self.edit(cx, |s| s.align_cells(*across, *down))),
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
                Some(Taken::Picture(p)) if *act == Act::Paste => self.bring(Source::Clipboard(p), false, cx),
                Some(Taken::Picture(_)) => cx.emit(Event::Problem("There is no text on the clipboard.".into())),
                None => cx.emit(Event::Problem("There is nothing on the clipboard that Write can paste.".into())),
            },
            Act::Mend(how) => {
                let here = self.session.borrow().mistake_chosen();
                here.iter().for_each(|m| self.mend(m, how, cx));
            }
            Act::NextMistake => {
                self.go_far(cx, |s| s.next_mistake(false));
                return self.run(&Act::Menu, cx);
            }
            Act::Menu => {
                let at = if self.session.borrow().picture().is_some() {
                    let middle = self.focus_at().map(|(_, r)| r.middle());
                    middle.map(|(x, y)| self.origin + point(px(x - self.scroll.0), px(y - self.scroll.1)))
                } else {
                    self.caret_bounds().map(|b| point(b.left(), b.bottom() + px(4.0)))
                };
                if let Some(at) = at {
                    cx.emit(Event::Menu(at));
                }
            }
            _ => return false,
        }
        true
    }

    // --- Pictures -------------------------------------------------------------------------------

    /// Reads pictures while the window goes on, and then puts them where the caret is, or one of them in
    /// the place of the selected picture.
    pub(crate) fn bring(&mut self, from: Source, replace: bool, cx: &mut Context<Self>) {
        let read = cx.background_spawn(async move { from.read() });
        let place = |d: &Desk| d.session.borrow().picture().map(|p| p.at);
        let old = place(self).filter(|_| replace);
        cx.spawn(async move |me, cx| {
            let (new, wrong) = read.await;
            let _ = me.update(cx, |d, cx| {
                // Another picture may be selected by now, and that one is not to go.
                if replace && place(d) != old {
                    let text = "The picture was not changed, because it was not selected any more.";
                    return cx.emit(Event::Problem(text.into()));
                }
                if let Some(first) = new.first() {
                    let auto = settings(cx).picture_caption;
                    d.edit(cx, |s| match &auto {
                        _ if replace => s.replace_picture(first),
                        Some(auto) => s.insert_captioned_pictures(&new, auto),
                        None => s.insert_pictures(&new),
                    });
                    cx.emit(Event::Tab(Tab::Picture));
                }
                if let Some(wrong) = wrong {
                    cx.emit(Event::Problem(wrong));
                }
            });
        })
        .detach();
    }

    /// Takes hold of a handle or of a picture at the mouse. Tells whether there is one.
    fn take_hold(&mut self, e: &MouseDownEvent, (page, x, y): (usize, f32, f32), cx: &mut Context<Self>) -> bool {
        let mut picture = self.session.borrow().picture();
        let side = self.handle_under(e.position);
        if side.is_none() {
            if self.session.borrow().picture_under(page, x, y).is_none() {
                return false;
            }
            self.tell(cx, |s| s.press(page, x, y, Unit::Char, false));
            picture = self.session.borrow().picture();
            if e.click_count == 2 {
                cx.emit(Event::Tab(Tab::Picture));
            }
        }
        // What older versions of Word made has a place on the page that cannot be changed.
        let picture = picture.filter(|p| p.changeable || !p.floats);
        let (from, down) = (self.local(e.position), e.position);
        let from = (from.0 + self.scroll.0, from.1 + self.scroll.1);
        self.grab = picture.map(|picture| Grab { picture, side, from, down, now: down, going: false });
        true
    }

    /// The handle of the selected picture at a place in the window.
    fn handle_under(&self, at: Point<Pixels>) -> Option<grips::Side> {
        let p = self.session.borrow().picture().filter(|p| p.changeable)?;
        grips::handle_at(&p, self.spread.factor(), self.over(p.page, at)?)
    }

    /// A place in the window as seen from a page, which it may be beside.
    fn over(&self, page: usize, at: Point<Pixels>) -> Option<(f32, f32)> {
        let ((x, y), r, k) = (self.local(at), self.spread.pages.get(page)?, self.spread.factor());
        Some(((x + self.scroll.0 - r.x) / k, (y + self.scroll.1 - r.y) / k))
    }

    /// What would come of letting go of the picture now.
    fn outcome(&self) -> Option<Outcome> {
        let g = self.grab.as_ref().filter(|g| g.going)?;
        let (p, k) = (&g.picture, self.spread.factor());
        let (x, y) = self.local(g.now);
        let way = ((x + self.scroll.0 - g.from.0) / k, (y + self.scroll.1 - g.from.1) / k);
        if let Some(side) = g.side {
            let rect = grips::resized(p, side, way);
            return Some(Outcome { page: p.page, rect, guides: (None, None), landing: None });
        }
        let session = self.session.borrow();
        let (page, ..) = self.under(g.now)?;
        // Another page has a header of its own, or shows the same one.
        let page = if session.margin().is_some() { p.page } else { page };
        let (x, y) = self.over(page, g.now)?;
        let grip = self.grip(g)?;
        let rect = Rect { x: x - grip.0, y: y - grip.1, ..p.rect };
        if !p.floats {
            let landing = session.place_under(page, x, y);
            return Some(Outcome { page, rect, guides: (None, None), landing });
        }
        let (rect, guides) = match p.turn {
            0.0 => grips::guided(rect, session.layout().pages.get(page)?.body, k),
            _ => (rect, (None, None)),
        };
        Some(Outcome { page, rect, guides, landing: None })
    }

    /// Where a picture was taken hold of, from its top left corner.
    fn grip(&self, g: &Grab) -> Option<(f32, f32)> {
        let (r, k) = (self.spread.pages.get(g.picture.page)?, self.spread.factor());
        let from = ((g.from.0 - r.x) / k, (g.from.1 - r.y) / k);
        Some((from.0 - g.picture.rect.x, from.1 - g.picture.rect.y))
    }

    /// Lets go of a picture, which takes the size or the place that it was given.
    fn let_go(&mut self, cx: &mut Context<Self>) {
        let done = self.outcome();
        let Some(g) = self.grab.take() else { return };
        cx.notify();
        let (Some(o), Some(grip)) = (done, self.grip(&g)) else { return };
        self.edit(cx, |s| match g.side {
            Some(_) => s.fit_picture(o.rect),
            None => s.drop_picture(o.page, o.rect.x + grip.0, o.rect.y + grip.1, grip),
        });
    }

    /// Files are held over the text: shows where a picture would go.
    fn on_files(&mut self, e: &DragMoveEvent<ExternalPaths>, _: &mut Window, cx: &mut Context<Self>) {
        let at = Some(e.event.position).filter(|p| e.bounds.contains(p)).and_then(|p| self.under(p));
        let at = at.and_then(|(page, x, y)| self.session.borrow().place_under(page, x, y));
        self.landing = at.map(|at| (at, e.drag(cx).paths().to_vec()));
        cx.notify();
    }

    /// Files were dropped on the text.
    fn on_drop(&mut self, files: Vec<PathBuf>, at: Point<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        let Some((page, x, y)) = self.under(at) else { return };
        self.edit(cx, |s| {
            s.press(page, x, y, Unit::Char, false)?;
            s.leave_picture();
            Ok(())
        });
        w.focus(&self.focus, cx);
        self.bring(Source::Files(files), false, cx);
    }

    // --- Tables ---------------------------------------------------------------------------------

    fn table_spot(&self, (page, x, y): (usize, f32, f32)) -> Option<TableSpot> {
        self.session.borrow().table_spot(page, x, y, lines::NEAR / self.spread.factor())
    }

    /// Takes hold of a line of a table, or selects the cells that the mouse is at the edge of. Tells
    /// whether there is something like that.
    fn take_table(&mut self, e: &MouseDownEvent, at: (usize, f32, f32), cx: &mut Context<Self>) -> bool {
        let (Some(spot), (page, x, y)) = (self.table_spot(at), at) else { return false };
        if let Hold::Select(unit) = spot.hold {
            self.held = Some(e.position);
            self.tell(cx, |s| s.press(page, x, y, unit, e.modifiers.shift));
        } else {
            self.line = Some(Pull { page, spot, from: (x, y), now: (x, y) });
        }
        self.spot = Some((page, spot));
        true
    }

    /// How far the line goes that the mouse has hold of, and how wide or high that makes what is
    /// before it.
    fn pulled(&self) -> Option<(&Pull, f32, f32)> {
        let line = self.line.as_ref()?;
        let by = line.by(self.spread.factor()).unwrap_or(0.0);
        let (by, long) = self.session.borrow().pulled(&line.spot.hold, by)?;
        Some((line, by, long))
    }

    /// Lets go of a line, which stays where it is now.
    fn drop_line(&mut self, cx: &mut Context<Self>) {
        let Some(line) = self.line.take() else { return };
        self.spot = None;
        match line.by(self.spread.factor()) {
            Some(by) => drop(self.edit(cx, |s| s.pull(&line.spot.hold, by))),
            // It was only a click, which is for the text there.
            None => self.tell(cx, |s| s.press(line.page, line.from.0, line.from.1, Unit::Char, false)),
        }
    }

    // --- The mouse ------------------------------------------------------------------------------

    /// A place on the desk before scrolling as a page and a place on it, in points.
    fn on_page(&self, x: f32, y: f32) -> Option<(usize, f32, f32)> {
        let page = self.spread.nearest(x, y)?;
        let (r, k) = (self.spread.pages[page], self.spread.factor());
        Some((page, (x - r.x) / k, (y - r.y) / k))
    }

    /// The same for a place in the window.
    pub(crate) fn under(&self, p: Point<Pixels>) -> Option<(usize, f32, f32)> {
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
            MouseButton::Left if !e.modifiers.shift && self.take_hold(e, (page, x, y), cx) => {}
            MouseButton::Left if e.modifiers.control && !e.modifiers.shift && self.follow_link(e.position, cx) => {}
            MouseButton::Left if !e.modifiers.shift && self.cross_at(e, cx) => {}
            MouseButton::Left if self.take_table(e, (page, x, y), cx) => {}
            MouseButton::Left if self.may_carry((page, x, y)) && e.click_count == 1 && !e.modifiers.shift => {
                self.carry = Some(Carry { from: e.position, now: e.position, going: false, copy: e.modifiers.control });
            }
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

    /// Whether the text at a place can be taken from there.
    fn may_carry(&self, (page, x, y): (usize, f32, f32)) -> bool {
        self.painting.is_none() && !self.beside(page, x) && self.session.borrow().over_selected_text(page, x, y)
    }

    fn on_move(&mut self, e: &MouseMoveEvent, over: bool, cx: &mut Context<Self>) {
        if self.held.is_some() || self.grab.is_some() || self.line.is_some() || self.carry.is_some() {
            if e.pressed_button != Some(MouseButton::Left) {
                return self.on_up(cx);
            }
            if let Some(page) = self.line.as_ref().map(|l| l.page) {
                let now = self.over(page, e.position);
                if let (Some(l), Some(now)) = (&mut self.line, now) {
                    l.now = now;
                }
                return cx.notify();
            }
            if let Some(g) = &mut self.grab {
                g.now = e.position;
                g.going |= moved(g.down, g.now);
                if g.going && g.side.is_none() {
                    self.cursor = CursorStyle::ClosedHand;
                }
            } else if let Some(c) = &mut self.carry {
                c.now = e.position;
                c.going |= moved(c.from, c.now);
                self.copies(e.modifiers.control);
            } else {
                self.held = Some(e.position);
            }
            self.drag(cx);
            if self.beyond() != 0.0 && self.rolling.is_none() {
                self.rolling = Some(cx.spawn(async move |me, cx| {
                    while me.update(cx, Self::roll_on).unwrap_or(false) {
                        cx.background_executor().timer(Duration::from_millis(16)).await;
                    }
                }));
            }
        } else {
            let (cursor, spot) = if over { self.look_at(e.position) } else { (self.cursor, None) };
            let lead = if over { self.lead_at(e.position) } else { None };
            if (self.cursor, self.spot, &self.lead) != (cursor, spot, &lead) {
                (self.cursor, self.spot, self.lead) = (cursor, spot, lead);
                cx.notify();
            }
            self.following = e.modifiers.control;
        }
    }

    /// Whether the text that is being carried stays where it is as well. The key for that can go down or up
    /// while the mouse is still.
    fn copies(&mut self, copy: bool) {
        if let Some(c) = &mut self.carry {
            c.copy = copy;
            self.cursor = if copy { CursorStyle::DragCopy } else { CursorStyle::Arrow };
        }
    }

    /// How the mouse looks at a place, and what of a table is there.
    fn look_at(&self, at: Point<Pixels>) -> (CursorStyle, Option<(usize, TableSpot)>) {
        let session = self.session.borrow();
        if let (Some(p), Some(side)) = (session.picture(), self.handle_under(at)) {
            return (grips::cursor(&p, side), None);
        }
        let Some((page, x, y)) = self.under(at) else { return (CursorStyle::Arrow, None) };
        if session.picture_under(page, x, y).is_some() {
            return (CursorStyle::OpenHand, None);
        }
        if let Some(spot) = self.table_spot((page, x, y)) {
            return (lines::cursor(&spot.hold), Some((page, spot)));
        }
        let writable = session.margin().is_none() || session.margin_at(page, y).is_some();
        let cursor = match writable && !self.beside(page, x) {
            true if self.painting.is_some() => CursorStyle::DragCopy,
            true if !session.over_selected_text(page, x, y) => CursorStyle::IBeam,
            _ => CursorStyle::Arrow,
        };
        (cursor, None)
    }

    fn drag(&mut self, cx: &mut Context<Self>) {
        if self.grab.is_some() || self.carry.is_some() {
            return cx.notify();
        }
        if let Some((page, x, y)) = self.held.and_then(|p| self.under(p)) {
            self.show(false, cx, |s| s.drag(page, x, y));
        }
    }

    /// How far above or below the desk the mouse is held.
    fn beyond(&self) -> f32 {
        let grabbed = self.grab.as_ref().filter(|g| g.going).map(|g| g.now);
        let carried = self.carry.as_ref().filter(|c| c.going).map(|c| c.now);
        self.held.or(grabbed).or(carried).map_or(0.0, |p| {
            let y = self.local(p).1;
            y.min(0.0) + (y - self.room.1).max(0.0)
        })
    }

    /// Scrolls a little further towards the mouse. Tells whether it must go on.
    fn roll_on(&mut self, cx: &mut Context<Self>) -> bool {
        let beyond = self.beyond();
        if beyond == 0.0 {
            self.rolling = None;
            return false;
        }
        self.scroll_by(0.0, (beyond * 0.35).clamp(-90.0, 90.0), cx);
        self.drag(cx);
        true
    }

    fn on_up(&mut self, cx: &mut Context<Self>) {
        self.rolling = None;
        self.let_go(cx);
        self.drop_line(cx);
        self.put_down(cx);
        if self.held.take().is_none() {
            return;
        }
        if let Some((look, on)) = self.painting.take() {
            self.edit(cx, |s| s.paste_look(&look));
            self.painting = on.then_some((look, on));
        }
        // Linux pastes what was selected last with the middle button.
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        if let Some(clip) = self.session.borrow().copy() {
            cx.write_to_primary(gpui::ClipboardItem::new_string(clip.text().into()));
        }
        cx.notify();
    }

    /// Lets go of the selected text, which stays where it is now.
    fn put_down(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.carry.take() else { return };
        cx.notify();
        let Some((page, x, y)) = self.under(c.now) else { return };
        if c.going {
            self.edit(cx, |s| s.drop_selection(page, x, y, c.copy));
        } else {
            // It was only a click, which is for the text there.
            let unit = if c.copy { Unit::Sentence } else { Unit::Char };
            self.tell(cx, |s| s.press(page, x, y, unit, false));
        }
    }

    /// Where the selected text would go now.
    fn carried_to(&self) -> Option<Caret> {
        let (page, x, y) = self.under(self.carry.as_ref().filter(|c| c.going)?.now)?;
        self.session.borrow().place_under(page, x, y)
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
        let z = ratio();
        let chip = |footer: bool| {
            let m = session.margin_of(now.page, footer)?;
            let on = footer == now.footer;
            let name = margin_name(&m);
            let edge = if footer { page.body.bottom() } else { page.body.y };
            let y = (r.y + edge * k - self.scroll.1) / z + if footer { -HIGH } else { 0.0 };
            let more = several.then(|| {
                let same = if m.shared() { "  ·  Same as Previous" } else { "" };
                format!("Section {}{same}", m.section + 1)
            });
            // What is written here changes all of these pages.
            let count = session.layout().pages.len();
            let pages = Some(session.margin_pages()).filter(|p| on && (several || p.len() < count));
            let pages = pages.map(|p| if p.len() == count { "All pages".into() } else { page_list(&p) });
            let told = [Some(name.to_string()), more.clone(), pages.clone()].into_iter().flatten();
            let told = told.collect::<Vec<_>>().join(", ");
            // The one that is being written is only a sign, and the other one leads there.
            let chip = if on {
                div().id(name).aria_label(told).debug_selector(|| name.into())
            } else {
                press(name, name, Act::Margin(footer), true)
            };
            let chip = chip
                .absolute()
                .left(size::px(((r.x - self.scroll.0) / z).max(0.0) + 6.0))
                .top(size::px(y))
                .h(size::px(HIGH))
                .px(size::px(9.0))
                .flex()
                .items_center()
                .gap(size::px(6.0))
                .map(|d| if footer { d.rounded_t(size::px(8.0)) } else { d.rounded_b(size::px(8.0)) })
                .text_size(size::px(12.0))
                .bg(if on { deep(t.rose) } else { t.surface })
                .text_color(if on { t.on_accent } else { t.rose })
                .when(!on, |d| d.border_color(t.rose.opacity(0.55)).hover(|s| s.bg(t.hover)))
                .cursor_default()
                .child(icon(
                    if footer { "page-footer" } else { "page-header" },
                    14.0,
                    if on { t.on_accent } else { t.rose },
                ))
                .child(name)
                .children(more.map(|m| div().opacity(0.85).child(m)))
                .children(pages.map(|p| div().debug_selector(|| p.clone()).opacity(0.85).child(format!("·  {p}"))));
            Some(chip.into_any_element())
        };
        [false, true].into_iter().filter_map(chip).collect()
    }

    /// The signs beside the pages, which tell what those are made of.
    fn signs(&self) -> Vec<AnyElement> {
        if !self.structure {
            return vec![];
        }
        let session = self.session.borrow();
        let (layout, writing) = (session.layout(), session.margin().map(|m| m.page));
        let z = ratio();
        let beside = |page: usize| {
            let r = self.spread.pages[page];
            // Pages next to this one keep half of what is between them.
            let row = self.spread.pages.iter().filter(|p| p.y < r.bottom() && p.bottom() > r.y);
            let left = row.clone().filter(|p| p.right() <= r.x).map(|p| (p.right() + r.x) / 2.0).reduce(f32::max);
            let right = row.filter(|p| p.x >= r.right()).map(|p| (p.x + r.right()) / 2.0).reduce(f32::min);
            let room = Room {
                paper: Rect::new((r.x - self.scroll.0) / z, (r.y - self.scroll.1) / z, r.w / z, r.h / z),
                left: left.map_or(4.0, |x| (x - self.scroll.0) / z),
                right: right.map_or(self.room.0 / z - 16.0, |x| (x - self.scroll.0) / z),
                factor: self.spread.factor() / z,
                scale: self.spread.scale,
            };
            structure::signs(layout, page, &layout.structure(page), &room)
        };
        // Where a header is being written, that has a sign of its own.
        self.seen().filter(|n| *n < layout.pages.len() && writing != Some(*n)).flat_map(beside).collect()
    }

    /// The size that something would get while it is pulled: below a picture, or next to the mouse for
    /// what a line of a table ends.
    fn size_chip(&self, cx: &App) -> Option<AnyElement> {
        let (k, measure) = (self.spread.factor(), Measure::with(paper_size(cx)));
        let (page, (x, y), text) = if let Some((line, by, long)) = self.pulled() {
            let (r, mouse) = (line.spot.rect, line.now);
            let (at, what) = match line.spot.hold {
                Hold::Foot { .. } => ((mouse.0, r.y + by), "Height"),
                _ => ((r.x + by, mouse.1 + 8.0), "Width"),
            };
            (line.page, at, format!("{what} {}", measure.write(long)))
        } else {
            self.grab.as_ref()?.side?;
            let o = self.outcome()?;
            let b = grips::extent(o.rect, self.grab.as_ref()?.picture.turn);
            let text = format!("{} × {}", measure.write(o.rect.w), measure.write(o.rect.h));
            (o.page, (b.middle().0, b.bottom()), text)
        };
        let r = self.spread.pages.get(page)?;
        let z = ratio();
        let (x, y) = ((r.x + x * k - self.scroll.0) / z, (r.y + y * k - self.scroll.1) / z + 12.0);
        const WIDE: f32 = 200.0;
        let place = div()
            .absolute()
            .left(size::px(x - WIDE / 2.0))
            .top(size::px(y.min(self.room.1 / z - 34.0)))
            .w(size::px(WIDE));
        Some(place.flex().justify_center().child(chip(text)).into_any_element())
    }

    fn paint(&mut self, b: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.seek();
        if !cx.has_active_drag() {
            self.landing = None;
        }
        let none = IdMap::default();
        let found = self.found.as_ref().map_or(&none, |f| &f.1);
        let session = self.session.borrow();
        let layout: &Arc<Layout> = session.layout();
        // Each line of a paragraph asks for them.
        let known: RefCell<IdMap<Rc<[Range<usize>]>>> = RefCell::default();
        let marks: &dyn Fn(NodeId) -> Rc<[Range<usize>]> =
            &|para| known.borrow_mut().entry(para).or_insert_with(|| self.marks_in(&session, para).into()).clone();
        let mut painter = self.painter.borrow_mut();
        let (nothing, margin, picture) = (Marked::default(), session.margin(), session.picture());
        // A picture has a frame instead.
        let selected = if picture.is_some() { Marked::default() } else { session.marked() };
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
            window.paint_quad(fill(sheet, on_page().paper).corner_radii(round));
            let clip = sheet.intersect(&b);
            // The same header is on other pages too, but only this one has the selection.
            let selected = if margin.is_none_or(|m| m.page == n) { &selected } else { &nothing };
            let scale = self.spread.factor();
            let (signs, marks) = (self.signs, Some(marks));
            let v = View { layout, page: n, origin, scale, clip, selected, found, margins: None, signs, marks };
            let parts = self.structure.then(|| layout.structure(n));
            window.with_content_mask(Some(gpui::ContentMask { bounds: clip }), |w| {
                parts.iter().for_each(|s| structure::shades(&v, s, w));
                if margin.is_some() {
                    // The text lies under a veil while a header is being written.
                    painter.page(&View { margins: Some(false), ..v }, w, cx);
                    w.paint_quad(fill(sheet, on_page().paper.opacity(0.62)).corner_radii(round));
                    painter.page(&View { margins: Some(true), ..v }, w, cx);
                    let (body, long) = (layout.pages[n].body, layout.pages[n].size.0);
                    for y in [body.y, body.bottom()] {
                        let ink = on_page().rose.opacity(0.55);
                        stroke(v.at(0.0, y), v.at(long, y), px(1.0), LineStyle::Dashed, ink, w);
                    }
                } else {
                    painter.page(&v, w, cx);
                    parts.iter().for_each(|s| structure::marks(&v, s, w));
                }
                // A line under what an input method is still putting together.
                for (_, r) in composed.iter().filter(|(page, _)| *page == n) {
                    let line = v.rect(Rect::new(r.x, r.bottom() - 1.0, r.w, 0.8));
                    w.paint_quad(fill(line, on_page().accent));
                }
                if let Some(c) = caret.filter(|c| c.page == n) {
                    let wide = v.len(1.3).max(px(1.5)).min(px(3.0));
                    let at = v.at(c.x, c.top) - point(wide / 2.0, px(0.0));
                    let bar = Bounds::new(at, size(wide, v.len(c.height)));
                    w.paint_quad(fill(bar, on_page().accent).corner_radii(wide / 2.0));
                }
            });
        }
        let (outcome, by) = (self.outcome(), self.pulled().map_or(0.0, |p| p.1));
        let carried = self.carried_to();
        window.with_content_mask(Some(gpui::ContentMask { bounds: b }), |w| {
            let view = |n: usize| {
                let (origin, sheet) = place(n);
                let (scale, found) = (self.spread.factor(), found);
                View {
                    layout,
                    page: n,
                    origin,
                    scale,
                    clip: sheet,
                    selected: &nothing,
                    found,
                    margins: None,
                    signs: false,
                    marks: None,
                }
            };
            if let Some(o) = &outcome {
                grips::ghost(&view(o.page), o, picture.as_ref().map_or(0.0, |p| p.turn), w);
            } else if let Some(p) = picture.as_ref().filter(|p| p.page < self.spread.pages.len()) {
                grips::frame(&view(p.page), p, w);
            }
            let landing = outcome.iter().filter_map(|o| o.landing.as_ref()).chain(carried.as_ref());
            for c in landing.chain(self.landing.iter().map(|l| &l.0)) {
                grips::landing(&view(c.page), c, w);
            }
            if let Some((page, spot)) = self.spot.filter(|s| s.0 < self.spread.pages.len()) {
                lines::show(&view(page), &spot, by, w);
            }
        });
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
        let d = me.read(cx);
        let leads = d.following && matches!(d.lead, Some((_, _, Lead::Link(_))));
        window.set_cursor_style(if leads { CursorStyle::PointingHand } else { d.cursor }, hitbox);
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
        window.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
            if phase.bubble() && e.button == MouseButton::Left {
                desk.update(cx, |d, cx| match d.landing.take() {
                    // The library tells of a drop only when the mouse was used last, and not a key.
                    Some((_, files)) => d.on_drop(files, e.position, w, cx),
                    None => {
                        d.copies(e.modifiers.control);
                        d.on_up(cx);
                    }
                });
            }
        });
        let input = ElementInputHandler::new(b, me.clone());
        window.handle_input(&me.read(cx).focus.clone(), input, cx);
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (me, him, reader) = (cx.entity(), cx.entity(), cx.entity());
        let (view, total, at) = (self.room.1, self.spread.size.1, self.scroll.1);
        let weak = cx.weak_entity();
        let set = move |y: f32, _: &mut Window, cx: &mut App| {
            let _ = weak.update(cx, |d, cx| d.scroll_to(d.scroll.0, y, cx));
        };
        let bar = scroll_bar("desk-scroll", view, total, at, set, window, cx);
        div()
            .id("desk")
            .debug_selector(|| "desk".into())
            .key_context("Desk")
            .track_focus(&self.focus)
            .role(Role::MultilineTextInput)
            .aria_label(self.session.borrow().name())
            .a11y_synthetic_children(self.tell_selection())
            .on_a11y_action(AccessibleAction::SetTextSelection, move |to, _, cx| {
                if let Some(ActionData::SetTextSelection(to)) = to {
                    reader.update(cx, |d, cx| d.choose(to, cx));
                }
            })
            .relative()
            .size_full()
            .overflow_hidden()
            .on_modifiers_changed(cx.listener(|d, e: &ModifiersChangedEvent, _, cx| {
                d.copies(e.modifiers.control);
                d.following = e.modifiers.control;
                cx.notify();
            }))
            .on_scroll(cx.listener(Self::on_scroll))
            .on_drag_move(cx.listener(Self::on_files))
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
            .children(self.for_readers(window))
            .children(self.signs())
            .children(self.chips())
            .children(self.size_chip(cx))
            .children(self.lead_tip())
            .child(bar)
    }
}
