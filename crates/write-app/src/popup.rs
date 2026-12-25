//! What lies over the window for a moment: a question that must be answered, or a menu.
use crate::{
    act::{Act, Do, Drop, key_name},
    field::Field,
    keytips::{Does, Part, listing, part},
    kit::{button, framed, icon, strong},
    motion::{From, appear, dim},
    sheet::Sheet,
    size::px,
    theme::{floating, on, theme},
};
use gpui::{
    AnyElement, App, BoxShadow, Div, Entity, FocusHandle, Focusable, Hsla, MouseButton, MouseDownEvent, Pixels, Point,
    Role, ScrollHandle, SharedString, Stateful, Toggled, Window, anchored, canvas, deferred, div, prelude::*,
};
use std::{cell::Cell, rc::Rc};

/// The controls of a popup, in rows. The focus goes around among them and does not leave.
pub struct Ring {
    pub whole: FocusHandle,
    parts: Vec<(FocusHandle, usize)>,
}

/// Where the focus goes from a control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    Next,
    Previous,
    Down,
    Up,
}

/// The place to go to from `now`, for places that are in these rows.
fn turn(rows: &[usize], now: Option<usize>, to: Turn) -> usize {
    let n = rows.len();
    let on = matches!(to, Turn::Next | Turn::Down);
    let Some(now) = now else { return if on { 0 } else { n - 1 } };
    let step = |i: usize| if on { (i + 1) % n } else { (i + n - 1) % n };
    if matches!(to, Turn::Next | Turn::Previous) || rows.iter().all(|r| *r == rows[0]) {
        return step(now);
    }
    let first = |i: usize| rows.iter().position(|r| *r == rows[i]).unwrap_or(i);
    let mut next = now;
    while rows[next] == rows[now] {
        next = step(next);
    }
    // The same place in the other row, or its last one.
    let row = first(next);
    let last = rows.iter().rposition(|r| *r == rows[next]).unwrap_or(row);
    (row + now - first(now)).min(last)
}

impl Ring {
    /// A ring for as many controls as there are in `rows`, which says for each one what row it is in.
    pub fn new(rows: &[usize], cx: &App) -> Ring {
        Ring { whole: cx.focus_handle(), parts: rows.iter().map(|r| (cx.focus_handle(), *r)).collect() }
    }

    pub fn part(&self, i: usize) -> &FocusHandle {
        &self.parts[i].0
    }

    /// Moves the focus and tells to which control.
    pub fn step(&self, to: Turn, w: &mut Window, cx: &mut App) -> Option<usize> {
        if self.parts.is_empty() {
            return None;
        }
        let rows: Vec<usize> = self.parts.iter().map(|p| p.1).collect();
        let next = turn(&rows, self.parts.iter().position(|p| p.0.is_focused(w)), to);
        self.parts[next].0.focus(w, cx);
        Some(next)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    /// The answer that most people want.
    Main,
    Other,
}

pub struct Question {
    pub title: SharedString,
    pub text: SharedString,
    pub answers: Vec<(SharedString, Act, Weight)>,
    /// What the first answers lead to, when that says more than words.
    pictures: Vec<Sheet>,
    pub ring: Ring,
}

impl Question {
    /// Shows a question, with its first answer ready to be taken.
    pub fn new(
        title: impl Into<SharedString>,
        text: impl Into<SharedString>,
        answers: Vec<(&'static str, Act, Weight)>,
        w: &mut Window,
        cx: &mut App,
    ) -> Question {
        let ring = Ring::new(&vec![0; answers.len()], cx);
        ring.part(0).focus(w, cx);
        let answers = answers.into_iter().map(|(name, act, weight)| (name.into(), act, weight)).collect();
        Question { title: title.into(), text: text.into(), answers, pictures: vec![], ring }
    }

    /// A choice between pages, each with its name below it, or none of them.
    pub fn pages(
        title: String,
        text: String,
        choices: Vec<(String, Sheet, Act)>,
        w: &mut Window,
        cx: &mut App,
    ) -> Question {
        let mut q = Question::new(title, text, vec![("Cancel", Act::Escape, Weight::Other)], w, cx);
        let (names, pictures): (Vec<_>, Vec<_>) =
            choices.into_iter().map(|(name, sheet, act)| ((name.into(), act, Weight::Other), sheet)).unzip();
        // Next to each other, and the way out below them.
        let rows: Vec<usize> = names.iter().map(|_| 0).chain([1]).collect();
        q.answers.splice(0..0, names);
        (q.pictures, q.ring) = (pictures, Ring::new(&rows, cx));
        q.ring.part(0).focus(w, cx);
        q
    }

    /// The question over everything else, on a veil with the shape of the window.
    pub fn show(&self, veil: Stateful<Div>) -> AnyElement {
        let t = theme();
        let answer = |(i, (name, act, weight)): (usize, &(SharedString, Act, Weight))| {
            let act = act.clone();
            button(name.clone(), *weight == Weight::Main)
                .track_focus(self.ring.part(i))
                .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(act.clone())), cx))
        };
        let mut answers = self.answers.iter().enumerate().map(answer);
        let pictures: Vec<_> = self
            .pictures
            .iter()
            .zip(answers.by_ref())
            .map(|(sheet, answer)| {
                let picture = div().flex().justify_center().child(sheet.picture(120.0, 120.0));
                div().flex_1().flex().flex_col().gap(px(12.0)).child(picture).child(answer)
            })
            .collect();
        let pictures = (!pictures.is_empty()).then(|| div().pt(px(12.0)).flex().gap(px(8.0)).children(pictures));
        let gap = if pictures.is_some() { 0.0 } else { 12.0 };
        let buttons: Vec<_> = answers.map(|a| a.flex_1()).collect();
        let card = div()
            .id("question")
            .role(Role::AlertDialog)
            .aria_label(self.title.clone())
            .aria_description(self.text.clone())
            .track_focus(&self.ring.whole)
            .key_context("List")
            .w(px(400.0))
            .p(px(20.0))
            .rounded(px(28.0))
            .bg(t.sheet)
            .shadow(floating())
            .flex()
            .flex_col()
            .gap(px(8.0))
            .text_center()
            .child(strong(div()).text_size(px(16.0)).line_height(px(22.0)).child(self.title.clone()))
            .child(div().text_color(t.quiet).child(self.text.clone()))
            .children(pictures)
            .child(div().pt(px(gap)).flex().gap(px(8.0)).children(buttons));
        let shade = veil.absolute().inset_0().occlude().flex().items_center().justify_center().child(appear(
            "question",
            From::Below,
            card,
        ));
        dim(shade).into_any_element()
    }
}

/// Makes what something looks like, each time it is drawn.
pub type Picture = Rc<dyn Fn() -> AnyElement>;

/// Something to choose.
pub struct Pick {
    pub name: SharedString,
    /// What it looks like.
    pub face: Picture,
    pub act: Act,
    /// What the other mouse button does.
    pub more: Option<Act>,
    /// Whether it is what there is now.
    pub on: bool,
}

pub enum Item {
    /// A picture, its colour, a name, what it does and whether that can be done now.
    Act(&'static str, Hsla, SharedString, Act, bool),
    Line,
    /// A line, below which everything stays in sight while the rest scrolls.
    Foot,
    Head(&'static str),
    /// At the top, and always in sight: the name of the choice next to others that has the focus, or
    /// else of the list. For choices that only have a picture.
    Title,
    /// One choice in each row, with a mark at the one there is now.
    Row(Pick),
    /// Choices next to each other: how many in a row, how large, and with or without space between.
    Grid(usize, (f32, f32), f32, Vec<Pick>),
    /// Squares of which so many across and down are taken at once, up to the one with the focus. Above
    /// them stands the name of what that gives, or this text.
    Squares(&'static str, (usize, usize), fn(usize, usize) -> (SharedString, Act)),
    /// A box to type in, with something in front of it.
    Field(&'static str, Entity<Field>),
}

impl Item {
    pub fn act(image: &'static str, tone: Hsla, name: impl Into<SharedString>, act: Act, on: bool) -> Item {
        Item::Act(image, tone, name.into(), act, on)
    }
}

/// What a list is about at this moment.
fn heading(name: SharedString) -> impl IntoElement {
    strong(div()).px(px(4.0)).py(px(6.0)).debug_selector(|| format!("“{name}”")).child(name)
}

/// The side of a square.
const SQUARE: f32 = 22.0;

pub struct Menu {
    at: Point<Pixels>,
    items: Vec<Item>,
    ring: Ring,
    scroll: ScrollHandle,
    name: &'static str,
    /// What is to be in sight at first, until everything has its place.
    begin: Rc<Cell<Option<Spot>>>,
    /// Where the mouse was when the list came or moved below it. Until it moves, it means nothing.
    still: Rc<Cell<Point<Pixels>>>,
    /// The button that it belongs to.
    pub of: Option<Drop>,
}

/// Where a control is among the items of a menu.
struct Spot {
    item: usize,
    /// Its row in the item, by where it begins and how high it is. Without one, it is all of the item.
    row: Option<(Pixels, Pixels)>,
}

impl Spot {
    fn of(items: &[Item], part: usize) -> Option<Spot> {
        let (first, of) = Menu::parts(items).into_iter().rev().find(|p| p.0 <= part)?;
        let row = match of {
            // Choices next to each other can take more room than there is.
            Item::Grid(n, (_, high), gap, _) => Some((px(((part - first) / n) as f32 * (high + gap)), px(high + gap))),
            _ => None,
        };
        Some(Spot { item: items.iter().position(|i| std::ptr::eq(i, of))?, row })
    }

    /// Scrolls until it is in sight.
    fn bring(&self, scroll: &ScrollHandle) {
        let Some(all) = scroll.bounds_for_item(self.item) else { return };
        let (from, high) = self.row.unwrap_or((px(0.0), all.size.height));
        let (view, mut to, top) = (scroll.bounds(), scroll.offset(), all.top() + from);
        to.y = to.y.min(view.bottom() - top - high).max(view.top() - top);
        scroll.set_offset(to);
    }
}

impl Menu {
    pub fn new(at: Point<Pixels>, of: Option<Drop>, items: Vec<Item>, w: &mut Window, cx: &mut App) -> Menu {
        let mut rows = Vec::new();
        for item in &items {
            let next = rows.last().map_or(0, |r| r + 1);
            match item {
                Item::Act(.., true) | Item::Row(_) | Item::Field(..) => rows.push(next),
                Item::Grid(n, _, _, picks) => rows.extend((0..picks.len()).map(|i| next + i / n)),
                Item::Squares(_, (across, down), _) => rows.extend((0..across * down).map(|i| next + i / across)),
                _ => {}
            }
        }
        let mut ring = Ring::new(&rows, cx);
        // A box has a focus of its own.
        for (i, item) in Menu::parts(&items) {
            if let Item::Field(_, f) = item {
                ring.parts[i].0 = f.focus_handle(cx);
            }
        }
        ring.whole.focus(w, cx);
        let begin = Menu::now(&items).and_then(|part| Spot::of(&items, part));
        let name = of.map_or("Commands", Drop::name);
        let still = Rc::new(Cell::new(w.mouse_position()));
        Menu { at, items, ring, scroll: ScrollHandle::new(), name, begin: Rc::new(Cell::new(begin)), still, of }
    }

    /// The items that take the focus, each with the number of its first control.
    fn parts(items: &[Item]) -> Vec<(usize, &Item)> {
        let mut at = 0;
        let mut out = Vec::new();
        for item in items {
            let n = match item {
                Item::Act(.., true) | Item::Row(_) | Item::Field(..) => 1,
                Item::Grid(.., picks) => picks.len(),
                Item::Squares(_, (across, down), _) => across * down,
                _ => continue,
            };
            out.push((at, item));
            at += n;
        }
        out
    }

    /// The control for what there is now.
    fn now(items: &[Item]) -> Option<usize> {
        Menu::parts(items).into_iter().find_map(|(first, item)| match item {
            Item::Row(p) if p.on => Some(first),
            Item::Grid(.., picks) => picks.iter().position(|p| p.on).map(|i| first + i),
            _ => None,
        })
    }

    pub fn step(&self, to: Turn, w: &mut Window, cx: &mut App) {
        self.still.set(w.mouse_position());
        // The first press leads to what there is now.
        let now = Menu::now(&self.items).filter(|_| !self.ring.parts.iter().any(|p| p.0.is_focused(w)));
        if let Some(i) = now {
            self.ring.part(i).focus(w, cx);
        }
        if let Some(at) = now.or_else(|| self.ring.step(to, w, cx)).and_then(|part| Spot::of(&self.items, part)) {
            at.bring(&self.scroll);
        }
    }

    /// The menu. `close` is called when the mouse is pressed outside it.
    pub fn show(&self, w: &Window, close: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> AnyElement {
        let t = theme();
        // The mouse and the keys lead to the same choice, but not away from a box one types in.
        let typing = |(i, item): &(usize, &Item)| matches!(item, Item::Field(..)) && self.ring.part(*i).is_focused(w);
        let typing = Menu::parts(&self.items).iter().any(typing);
        let leads = |f: &FocusHandle| {
            let (f, still) = (f.clone(), self.still.clone());
            move |on: &bool, w: &mut Window, cx: &mut App| {
                if *on && !typing && w.mouse_position() != still.get() {
                    f.focus(w, cx);
                }
            }
        };
        let mut at = 0;
        let mut focus = || {
            at += 1;
            self.ring.part(at - 1)
        };
        let mut count = 0usize;
        let mut choice = |p: &Pick, f: &FocusHandle| {
            let (act, name) = (p.act.clone(), p.name.clone());
            count += 1;
            let list = listing(name.clone(), Does::Act(act.clone()));
            div()
                .id(("pick", count))
                .relative()
                .child(list)
                .role(Role::MenuItemRadio)
                .aria_label(p.name.clone())
                .aria_toggled(if p.on { Toggled::True } else { Toggled::False })
                .debug_selector(|| name.to_string())
                .track_focus(f)
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(act.clone())), cx))
                .when_some(p.more.clone(), |d, more| {
                    d.on_mouse_down(MouseButton::Right, move |_, w, cx| {
                        cx.stop_propagation();
                        w.dispatch_action(Box::new(Do(more.clone())), cx);
                    })
                })
        };
        let mut rows: Vec<AnyElement> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| match item {
                Item::Line | Item::Foot => {
                    div().h(px(1.0)).flex_none().my(px(5.0)).mx(px(8.0)).bg(t.line).into_any_element()
                }
                // It stands above these.
                Item::Title => div().into_any_element(),
                Item::Head(name) => div()
                    .px(px(10.0))
                    .pt(px(6.0))
                    .pb(px(4.0))
                    .text_size(px(12.0))
                    .text_color(t.faint)
                    .child(*name)
                    .into_any_element(),
                Item::Act(image, tone, name, act, on) => {
                    let key =
                        key_name(act).map(|k| div().pl(px(28.0)).text_size(px(12.0)).text_color(t.faint).child(k));
                    let row = div()
                        .id(name.clone())
                        .relative()
                        .child(listing(name.clone(), if *on { Does::Act(act.clone()) } else { Does::Nothing }))
                        .role(Role::MenuItem)
                        .aria_label(name.clone())
                        .debug_selector(|| name.to_string())
                        .h(px(34.0))
                        .flex_none()
                        .px(px(10.0))
                        .rounded(px(13.0))
                        .border_1()
                        .border_color(gpui::transparent_black())
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(icon(image, 18.0, *tone))
                        .child(div().flex_1().child(name.clone()))
                        .children(key);
                    if !on {
                        return row.opacity(0.4).into_any_element();
                    }
                    let act = act.clone();
                    row.hover(|s| s.bg(t.hover))
                        .track_focus(focus())
                        .focus(|s| s.bg(t.chosen).border_color(t.chosen_edge))
                        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                        .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(act.clone())), cx))
                        .into_any_element()
                }
                Item::Row(p) => choice(p, focus())
                    .min_h(px(34.0))
                    .flex_none()
                    .pl(px(8.0))
                    .pr(px(13.0))
                    .rounded(px(13.0))
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .when(p.on, |d| d.bg(t.chosen))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .hover(|s| s.bg(t.hover))
                    // Another look than that of the choice that holds now.
                    .focus(|s| s.bg(t.chosen).border_color(t.chosen_edge))
                    .child(div().size(px(16.0)).flex_none().when(p.on, |d| d.child(icon("check", 16.0, t.accent))))
                    .child((p.face)())
                    .into_any_element(),
                Item::Grid(n, (wide, high), gap, picks) => {
                    let head = self.items[..i].iter().rev().find_map(|i| match i {
                        Item::Head(name) => Some(*name),
                        _ => None,
                    });
                    let cells = picks.iter().map(|p| {
                        let f = focus();
                        choice(p, f)
                            .on_hover(leads(f))
                            .w(px(*wide))
                            .h(px(*high))
                            .rounded(px(if *high > 40.0 { 13.0 } else { 8.0 }))
                            .border_1()
                            .border_color(if p.on { t.chosen_edge } else { gpui::transparent_black() })
                            .when(p.on, |d| d.bg(t.chosen))
                            .overflow_hidden()
                            .hover(|s| s.border_color(t.chosen_edge))
                            .focus(|s| {
                                let ring = BoxShadow::new(px(0.0), px(0.0), t.chosen_edge).spread_radius(px(1.0));
                                // The ring is there below the whole of it, and must not show through.
                                s.bg(on(t.chosen, t.surface)).border_color(t.chosen_edge).shadow(vec![ring])
                            })
                            .child((p.face)())
                    });
                    div()
                        .id(("grid", i))
                        .role(Role::Group)
                        .aria_label(head.unwrap_or(self.name))
                        .flex()
                        .flex_none()
                        .flex_wrap()
                        .gap(px(*gap))
                        .w(px((wide + gap) * *n as f32 - gap))
                        .mx(px(6.0))
                        .my(px(4.0))
                        .children(cells)
                        .into_any_element()
                }
                Item::Squares(head, (across, down), give) => {
                    let parts: Vec<_> = (0..across * down).map(|i| (i % across, i / across, focus())).collect();
                    let to = parts.iter().find(|p| p.2.is_focused(w)).map(|p| (p.0, p.1));
                    let head = to.map_or((*head).into(), |(x, y)| give(x + 1, y + 1).0);
                    let many = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
                    let squares = parts.into_iter().map(|(x, y, f)| {
                        let (name, act) = give(x + 1, y + 1);
                        let pick =
                            Pick { name, face: Rc::new(|| div().into_any_element()), act, more: None, on: false };
                        let lit = to.is_some_and(|t| x <= t.0 && y <= t.1);
                        choice(&pick, f)
                            .aria_label(format!("{}, {}", many(x + 1, "column"), many(y + 1, "row")))
                            .on_hover(leads(f))
                            .size(px(SQUARE))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(if lit { t.chosen_edge } else { t.box_edge })
                            .bg(if lit { t.chosen } else { t.surface })
                    });
                    div()
                        .flex_none()
                        .mx(px(6.0))
                        .mb(px(6.0))
                        .child(heading(head))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(4.0))
                                .w(px((SQUARE + 4.0) * *across as f32 - 4.0))
                                .children(squares),
                        )
                        .into_any_element()
                }
                Item::Field(before, f) => div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(10.0))
                    .py(px(4.0))
                    .child(div().text_color(t.quiet).child(*before))
                    .child(framed(focus().is_focused(w)).w(px(110.0)).child(f.clone()))
                    .into_any_element(),
            })
            .collect();
        // What the choices are called that have the focus, or that there are now.
        let title = self.items.iter().any(|i| matches!(i, Item::Title)).then(|| {
            let parts = Menu::parts(&self.items);
            let mut grids = parts.iter().filter_map(|(first, item)| match item {
                Item::Grid(.., picks) => Some((first, picks)),
                _ => None,
            });
            let named = grids.find_map(|(first, picks)| {
                picks
                    .iter()
                    .enumerate()
                    .find(|(i, _)| self.ring.part(first + i).is_focused(w))
                    .map(|p| p.1.name.clone())
            });
            div().flex_none().mx(px(6.0)).child(heading(named.unwrap_or(self.name.into())))
        });
        let (begin, scroll) = (self.begin.clone(), self.scroll.clone());
        let first = move |_, w: &mut Window, cx: &mut App| {
            if let Some(spot) = begin.take() {
                spot.bring(&scroll);
                w.defer(cx, |w, _| w.refresh());
            }
        };
        let first = canvas(first, |_, _, _, _| ()).absolute().size_0();
        let foot = self.items.iter().position(|i| matches!(i, Item::Foot)).unwrap_or(rows.len());
        let foot = rows.split_off(foot);
        let list = div()
            .id("menu")
            .role(Role::Menu)
            .aria_label(self.name)
            .debug_selector(|| "menu".into())
            .track_focus(&self.ring.whole)
            .key_context("List")
            .occlude()
            .min_w(px(220.0))
            .max_h((w.viewport_size().height - px(40.0)).min(px(720.0)))
            .p(px(7.0))
            .flex()
            .flex_col()
            .rounded(px(20.0))
            .bg(t.surface)
            .shadow(floating())
            .on_mouse_down_out(close)
            .child(part(Some(Part::Menu)))
            .children(title)
            .child(
                div()
                    .id("rows")
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows),
            )
            .child(first)
            .children(foot)
            .child(part(None));
        let place = anchored().position(self.at).snap_to_window_with_margin(px(8.0));
        deferred(place.child(appear("menu", From::Above, list))).with_priority(2).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Turn::*, turn};

    #[test]
    fn going_around() {
        // Two rows of three, then one of its own.
        let rows = [0, 0, 0, 1, 1, 2];
        assert_eq!([Next, Previous, Down, Up].map(|t| turn(&rows, None, t)), [0, 5, 0, 5]);
        assert_eq!([Next, Previous, Down, Up].map(|t| turn(&rows, Some(2), t)), [3, 1, 4, 5]);
        assert_eq!([Next, Previous, Down, Up].map(|t| turn(&rows, Some(4), t)), [5, 3, 5, 1]);
        assert_eq!([Next, Previous, Down, Up].map(|t| turn(&rows, Some(5), t)), [0, 4, 0, 3]);
        assert_eq!([Next, Previous, Down, Up].map(|t| turn(&[0, 0], Some(1), t)), [0, 0, 0, 0]);
    }
}
