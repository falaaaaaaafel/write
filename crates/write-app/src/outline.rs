//! The headings of the text in a list: to go to one, to fold them, and to work on a chapter as a whole.
use crate::{
    act::{Act, Do, Work},
    desk::Desk,
    kit::{FONT, Roll, button, icon, scroll_bar, strong, tipped},
    popup::{Item, Menu, Pick, Picture},
    size::{px, usual},
    theme::{floating, theme},
    window::Shell,
};
use gpui::{
    AnyElement, App, Bounds, Context, Div, DragMoveEvent, Entity, KeyDownEvent, MouseButton, Pixels, Point, Render,
    Role, ScrollEvent, SharedString, Stateful, Subscription, Task, Window, canvas, div, point, prelude::*,
};
use std::{collections::HashSet, rc::Rc, sync::Arc, time::Duration};
use write_doc::{Selection, model::NodeId};
use write_layout::Layout;
use write_session::{Beside, Heading, Query, Session};

const ROW: f32 = 30.0;
/// How much further to the right each level is.
const STEP: f32 = 13.0;
/// So close to an end of the list, a heading that is held there makes it scroll.
const EDGE: f32 = 24.0;

/// What the list was read from.
struct Seen {
    layout: Arc<Layout>,
    selection: Selection,
    query: Option<Query>,
}

impl Seen {
    fn new(desk: &Desk) -> Seen {
        let s = desk.session().borrow();
        Seen { layout: s.layout().clone(), selection: s.selection(), query: desk.query().cloned() }
    }

    fn same(&self, o: &Seen) -> bool {
        Arc::ptr_eq(&self.layout, &o.layout) && self.selection == o.selection && self.query == o.query
    }
}

/// The heading that the mouse has hold of.
struct Held(usize);

/// What shows of it below the mouse.
struct Ghost(SharedString, f32);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        strong(div())
            .w(px(self.1))
            .h(px(ROW))
            .px(px(12.0))
            .flex()
            .items_center()
            .rounded(px(9.0))
            .bg(t.surface)
            .shadow(floating())
            .font_family(FONT)
            .text_size(px(13.0))
            .text_color(t.text)
            .child(div().min_w_0().truncate().child(self.0.clone()))
    }
}

pub struct Outline {
    desk: Entity<Desk>,
    seen: Option<Seen>,
    all: Arc<Vec<Heading>>,
    /// Those that show.
    rows: Vec<usize>,
    /// The headings that hide what is below them.
    folded: HashSet<NodeId>,
    /// The heading that the caret is below.
    here: Option<usize>,
    /// How many places below each heading have what is looked for.
    found: Vec<usize>,
    roll: Roll,
    /// Where the list is in the window.
    place: Bounds<Pixels>,
    /// The heading that a menu is open for.
    asked: Option<usize>,
    /// The heading that is held, and how far below the top of the list.
    held: Option<(usize, f32)>,
    rolling: Option<Task<()>>,
    _watch: Subscription,
}

fn has_kids(all: &[Heading], n: usize) -> bool {
    all.get(n + 1).is_some_and(|k| k.level > all[n].level)
}

/// The first heading after a chapter.
fn end(all: &[Heading], n: usize) -> usize {
    (n + 1..all.len()).find(|i| all[*i].level <= all[n].level).unwrap_or(all.len())
}

/// The headings that are not below a folded one.
fn rows(all: &[Heading], folded: &HashSet<NodeId>) -> Vec<usize> {
    let mut out = vec![];
    let mut hidden = None;
    for (n, h) in all.iter().enumerate() {
        if hidden.is_some_and(|level| h.level > level) {
            continue;
        }
        hidden = folded.contains(&h.para).then_some(h.level);
        out.push(n);
    }
    out
}

impl Outline {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        // The headings are read when the list is drawn, so nothing is done for a pane that does not show.
        let watch = cx.observe(&desk, |o, desk, cx| {
            let now = Seen::new(desk.read(cx));
            if !o.seen.as_ref().is_some_and(|s| s.same(&now)) {
                cx.notify();
            }
        });
        Outline {
            desk,
            seen: None,
            all: Arc::default(),
            rows: vec![],
            folded: HashSet::new(),
            here: None,
            found: vec![],
            roll: Roll::default(),
            place: Bounds::default(),
            asked: None,
            held: None,
            rolling: None,
            _watch: watch,
        }
    }

    fn read(&mut self, cx: &App) {
        let now = Seen::new(self.desk.read(cx));
        if self.seen.as_ref().is_some_and(|s| s.same(&now)) {
            return;
        }
        let here = {
            let s = self.desk.read(cx).session().borrow();
            self.all = s.headings();
            self.found = now.query.as_ref().map_or(vec![], |q| s.found_below(&s.find(q)));
            s.heading_here()
        };
        self.fold();
        if here != self.here || self.seen.is_none() {
            self.here = here;
            self.reveal();
        }
        self.seen = Some(now);
    }

    fn fold(&mut self) {
        self.rows = rows(&self.all, &self.folded);
        self.roll.set(self.rows.len() as f32 * ROW);
    }

    /// The row of the caret. When its heading is folded away, that is the one it is folded into.
    fn at(&self) -> Option<usize> {
        self.rows.iter().rposition(|n| Some(*n) <= self.here && self.here.is_some())
    }

    /// The heading of that row.
    pub fn chosen(&self) -> Option<usize> {
        self.at().map(|i| self.rows[i])
    }

    pub fn count(&self) -> usize {
        self.all.len()
    }

    /// Marks the heading that a menu is open for.
    pub fn ask(&mut self, n: Option<usize>, cx: &mut Context<Self>) {
        self.asked = n;
        cx.notify();
    }

    fn reveal(&mut self) {
        if let Some(i) = self.at() {
            self.roll.reveal(i as f32 * ROW, (i + 1) as f32 * ROW);
        }
    }

    /// Brings a heading into sight, and tells where it is in the window then.
    fn show(&mut self, n: usize) -> Option<Bounds<Pixels>> {
        let i = self.rows.iter().position(|r| *r == n)?;
        self.roll.reveal(i as f32 * ROW, (i + 1) as f32 * ROW);
        let at = self.place.origin + point(px(0.0), px(i as f32 * ROW - self.roll.at));
        Some(Bounds::new(at, gpui::size(self.place.size.width, px(ROW))))
    }

    /// Hides what is below a heading, or shows it again.
    fn turn(&mut self, n: usize, cx: &mut Context<Self>) {
        let para = self.all[n].para;
        if !self.folded.remove(&para) {
            self.folded.insert(para);
        }
        self.fold();
        cx.notify();
    }

    /// Shows this many levels.
    pub fn show_levels(&mut self, count: usize, cx: &mut Context<Self>) {
        let all = &self.all;
        let folds = |n: &usize| has_kids(all, *n) && all[*n + 1..end(all, *n)].iter().all(|h| h.level >= count);
        self.folded = (0..all.len()).filter(folds).map(|n| all[n].para).collect();
        self.fold();
        self.reveal();
        cx.notify();
    }

    fn go(&mut self, row: usize, cx: &mut Context<Self>) {
        let n = self.rows[row];
        self.desk.update(cx, |d, cx| d.work_on(n, Work::Go, cx));
    }

    /// The keys of a tree, while the pane has the focus.
    pub fn on_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let (key, held) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
        let at = self.at();
        let here = at.map(|i| self.rows[i]);
        let open = here.map(|n| has_kids(&self.all, n) && !self.folded.contains(&self.all[n].para));
        let kids = here.is_some_and(|n| has_kids(&self.all, n));
        match key {
            "menu" | "f10" if key == "menu" || held.shift => {
                let Some(n) = here else { return };
                w.dispatch_action(Box::new(Do(Act::HeadingMenu(n))), cx);
            }
            _ if held.modified() || self.rows.is_empty() => return,
            "up" => self.go(at.map_or(0, |i| i.saturating_sub(1)), cx),
            "down" => self.go(at.map_or(0, |i| (i + 1).min(self.rows.len() - 1)), cx),
            "home" => self.go(0, cx),
            "end" => self.go(self.rows.len() - 1, cx),
            "enter" => {
                let Some(n) = here else { return };
                w.dispatch_action(Box::new(Do(Act::Heading(n, Work::Go))), cx);
            }
            "right" | "left" => {
                let (Some(i), Some(n)) = (at, here) else { return };
                let above = || (0..i).rev().find(|r| self.all[self.rows[*r]].level < self.all[n].level);
                match (key, open == Some(true)) {
                    ("right", true) => self.go(i + 1, cx),
                    ("right", false) if kids => self.turn(n, cx),
                    ("left", true) => self.turn(n, cx),
                    ("left", false) => above().into_iter().for_each(|r| self.go(r, cx)),
                    _ => {}
                }
            }
            _ => return,
        }
        self.reveal();
        cx.stop_propagation();
    }

    fn on_scroll(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.roll.by(e);
        cx.notify();
    }

    // --- Moving a chapter with the mouse --------------------------------------------------------

    /// Between which rows the chapter would go that is held, when that is another place for it.
    fn gap(&self) -> Option<usize> {
        let (n, y) = self.held?;
        let gap = (((y + self.roll.at) / ROW).round().max(0.0) as usize).min(self.rows.len());
        let to = self.rows.get(gap).map_or(self.all.len(), |n| *n);
        (to < n || to > end(&self.all, n)).then_some(gap)
    }

    fn on_hold(&mut self, e: &DragMoveEvent<Held>, _: &mut Window, cx: &mut Context<Self>) {
        let (n, at) = (e.drag(cx).0, e.event.position);
        self.held = e.bounds.contains(&at).then(|| (n, usual(at.y - e.bounds.top())));
        if self.pull() != 0.0 && self.rolling.is_none() {
            self.rolling = Some(cx.spawn(async move |me, cx| {
                while me.update(cx, Self::roll_on).unwrap_or(false) {
                    cx.background_executor().timer(Duration::from_millis(16)).await;
                }
            }));
        }
        cx.notify();
    }

    /// How far the list goes at once while a chapter is held near its end.
    fn pull(&self) -> f32 {
        let Some((_, y)) = self.held else { return 0.0 };
        ((y - EDGE).min(0.0) + (y - self.roll.view + EDGE).max(0.0)) / 3.0
    }

    fn roll_on(&mut self, cx: &mut Context<Self>) -> bool {
        let (from, pull) = (self.roll.at, self.pull());
        self.roll.to(from + pull);
        let on = pull != 0.0 && self.roll.at != from && cx.has_active_drag();
        if !on {
            self.rolling = None;
        }
        cx.notify();
        on
    }

    fn on_drop(&mut self, held: &Held, w: &mut Window, cx: &mut Context<Self>) {
        let gap = self.gap();
        self.held = None;
        if let Some(gap) = gap {
            let to = self.rows.get(gap).copied();
            w.dispatch_action(Box::new(Do(Act::Heading(held.0, Work::Move(to)))), cx);
        }
        cx.notify();
    }

    // --- Drawing --------------------------------------------------------------------------------

    /// A small button in a row. It is not on the way of the Tab key, as the arrows do the same.
    fn tool(id: (&'static str, usize), name: String, image: &'static str) -> Stateful<Div> {
        let name = SharedString::from(name);
        let selector = name.to_string();
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(name)
            .debug_selector(|| selector)
            .flex_none()
            .size(px(20.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.0))
            .hover(|s| s.bg(theme().press))
            // Neither the row nor the text below the caret hears of it.
            .on_mouse_down(MouseButton::Left, |_, w, cx| {
                w.prevent_default();
                cx.stop_propagation();
            })
            .child(icon(image, 12.0, theme().quiet))
    }

    fn row(&self, i: usize, layout: &Layout, cx: &mut Context<Self>) -> AnyElement {
        let (t, n) = (theme(), self.rows[i]);
        let h = &self.all[n];
        let (on, top) = (self.at() == Some(i), h.level == 0);
        let (kids, folded) = (has_kids(&self.all, n), self.folded.contains(&h.para));
        // What is folded away counts for the heading that hides it.
        let below = if folded { end(&self.all, n) } else { n + 1 };
        let found: usize = self.found.get(n..below).map_or(0, |f| f.iter().sum());
        let page = layout.pages.get(h.page);
        let label = page.map_or(String::new(), |p| p.label.clone());
        let whole = [h.number.as_str(), h.text.as_str()].join(" ").trim().to_string();
        let results = match found {
            0 => String::new(),
            1 => ", 1 result".into(),
            n => format!(", {n} results"),
        };
        let name = format!("{whole}, page {label}{results}");
        let wide = usual(self.place.size.width) - 24.0;
        let taken = self.held.is_some_and(|(m, _)| (m..end(&self.all, m)).contains(&n));

        let fold = match kids {
            false => div().w(px(20.0)).flex_none().into_any_element(),
            true => {
                let (verb, image) = if folded { ("Expand", "caret-right") } else { ("Collapse", "caret-down") };
                Self::tool(("fold", n), format!("{verb} {}", h.text), image)
                    .on_click(cx.listener(move |o, _, _, cx| o.turn(n, cx)))
                    .into_any_element()
            }
        };
        let number = (!h.number.is_empty()).then(|| {
            let d = div().flex_none().text_size(px(12.0)).child(h.number.clone());
            match page.filter(|_| top) {
                Some(p) => {
                    let tint = t.section(p.section);
                    strong(d).px(px(6.0)).rounded(px(6.0)).bg(tint.soft).text_color(tint.text)
                }
                None => d.text_color(t.quiet),
            }
        });
        let words = div().flex_1().min_w_0().truncate().child(h.text.clone());
        let words = if top { strong(words) } else { words };
        let count = (found > 0).then(|| {
            strong(div())
                .flex_none()
                .px(px(6.0))
                .rounded_full()
                .bg(t.found)
                .text_size(px(11.0))
                .line_height(px(16.0))
                .child(found.to_string())
        });
        let group = SharedString::from(format!("heading {n}"));
        let options = Self::tool(("options", n), format!("Options for {}", h.text), "dots-three")
            .absolute()
            .right_0()
            .invisible()
            .group_hover(group.clone(), |s| s.visible())
            .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(Act::HeadingMenu(n))), cx));
        let label =
            div().text_size(px(11.0)).text_color(t.faint).group_hover(group.clone(), |s| s.invisible()).child(label);
        let side = div().relative().flex_none().h(px(20.0)).min_w(px(20.0)).flex().items_center().justify_end();
        let (selector, tip) = (h.text.clone(), SharedString::from(whole.clone()));
        let row = div()
            .id(("heading", n))
            .group(group)
            .role(Role::TreeItem)
            .aria_label(name)
            .aria_level(h.level + 1)
            .aria_selected(on)
            .when(kids, |d| d.aria_expanded(!folded))
            .when(on, |d| d.aria_active_descendant())
            .debug_selector(|| format!("{selector} in the pane"))
            .size_full()
            .pl(px(2.0 + STEP * h.level as f32))
            .pr(px(6.0))
            .flex()
            .items_center()
            .gap(px(5.0))
            .rounded(px(9.0))
            .border_1()
            .border_color(if self.asked == Some(n) { t.chosen_edge } else { gpui::transparent_black() })
            .text_size(px(13.0))
            .map(|d| if on { d.bg(t.chosen) } else { d.hover(|s| s.bg(t.hover)) })
            .when(taken, |d| d.opacity(0.4))
            // The text keeps the caret, so that one can go on typing at once.
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .on_mouse_down(MouseButton::Right, move |_, w, cx| {
                cx.stop_propagation();
                w.dispatch_action(Box::new(Do(Act::HeadingMenu(n))), cx);
            })
            .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(Act::Heading(n, Work::Go))), cx))
            .when(h.moves(), |d| {
                d.on_drag(Held(n), move |_, _: Point<Pixels>, _, cx| cx.new(|_| Ghost(whole.clone().into(), wide)))
            })
            .child(fold)
            .children(number)
            .child(words)
            .children(count)
            .child(side.child(label).child(options));
        tipped(row, tip).into_any_element()
    }

    /// What there is to see without any headings.
    fn nothing(&self) -> impl IntoElement + use<> {
        let t = theme();
        let act = Act::Style("Heading 1".into());
        div()
            .px(px(20.0))
            .pt(px(28.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .text_center()
            .child(icon("tree-structure", 30.0, t.faint))
            .child(strong(div()).child("No headings yet"))
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(t.quiet)
                    .child("Give the title of a chapter the style Heading 1, and it shows here."),
            )
            .child(
                button("Apply Heading 1", false)
                    .mt(px(6.0))
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                    .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(act.clone())), cx)),
            )
    }
}

impl Render for Outline {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.read(cx);
        self.held = self.held.filter(|_| cx.has_active_drag());
        let me = cx.entity();
        let measure = canvas(
            move |b, _, cx| {
                me.update(cx, |o, cx| {
                    let view = usual(b.size.height);
                    o.place = b;
                    if o.roll.view != view {
                        o.roll.view = view;
                        o.reveal();
                        let me = cx.entity_id();
                        cx.defer(move |cx| cx.notify(me));
                    }
                })
            },
            |_, _, _, _| (),
        );
        let layout = self.seen.as_ref().map(|s| s.layout.clone());
        let (first, last) = (self.roll.at / ROW, (self.roll.at + self.roll.view) / ROW);
        let shown = (first as usize).min(self.rows.len())..(last.ceil() as usize).min(self.rows.len());
        let rows: Vec<_> = layout
            .iter()
            .flat_map(|l| shown.clone().map(move |i| (i, l)))
            .map(|(i, l)| {
                let top = px(i as f32 * ROW - self.roll.at);
                div().absolute().left_0().right_0().top(top).h(px(ROW)).py(px(1.0)).child(self.row(i, l, cx))
            })
            .collect();
        // Where the chapter goes that is held.
        let line = self.gap().zip(self.held).map(|(gap, (n, _))| {
            let left = px(8.0 + STEP * self.all[n].level as f32);
            div()
                .absolute()
                .left(left)
                .right(px(4.0))
                .top(px(gap as f32 * ROW - self.roll.at - 1.0))
                .h(px(2.0))
                .rounded_full()
                .bg(theme().accent)
        });
        let weak = cx.weak_entity();
        let set = move |y: f32, _: &mut Window, cx: &mut App| {
            let _ = weak.update(cx, |o, cx| {
                o.roll.to(y);
                cx.notify();
            });
        };
        let bar = scroll_bar("outline-scroll", self.roll.view, self.roll.total, self.roll.at, set, window, cx);
        div()
            .id("headings")
            .role(Role::Tree)
            .aria_label("Headings")
            .relative()
            .size_full()
            .on_scroll(cx.listener(Self::on_scroll))
            .on_drag_move(cx.listener(Self::on_hold))
            .on_drop(cx.listener(Self::on_drop))
            .child(measure.absolute().inset_0())
            .map(|d| match self.all.is_empty() {
                true => d.child(self.nothing()),
                false => d
                    .child(div().absolute().inset_0().mx(px(12.0)).overflow_hidden().children(rows).children(line))
                    .child(bar),
            })
    }
}

/// What can be done with a heading and all that is below it.
fn heading_items(n: usize, s: &Session) -> Vec<Item> {
    let (t, all) = (theme(), s.headings());
    let Some(h) = all.get(n) else { return vec![] };
    let act = |image, tone, name: &'static str, work, on| Item::act(image, tone, name, Act::Heading(n, work), on);
    let add = |image, name, beside| act(image, t.green, name, Work::Add(beside), h.moves());
    let pass = |down| (Work::Pass(down), s.beside_next(n, down).is_some());
    let ((up, can_up), (down, can_down)) = (pass(false), pass(true));
    let mut out = vec![
        act("text-outdent", t.blue, "Promote", Work::Level(false), s.can_level(n, false)),
        act("text-indent", t.blue, "Demote", Work::Level(true), s.can_level(n, true)),
        act("arrow-up", t.blue, "Move Up", up, can_up),
        act("arrow-down", t.blue, "Move Down", down, can_down),
        Item::Line,
        add("rows-plus-top", "New Heading Before", Beside::Before),
        add("rows-plus-bottom", "New Heading After", Beside::After),
        add("arrow-bend-down-right", "New Subheading", Beside::Below),
        Item::Line,
        act("selection-all", t.violet, "Select Heading and Content", Work::Select, true),
        act("trash", t.danger, "Delete Heading and Content", Work::Delete, h.moves()),
    ];
    let levels = all.iter().map(|h| h.level + 1).max().unwrap_or(1);
    if levels == 1 {
        return out;
    }
    out.extend([
        Item::Line,
        Item::act("arrows-out-line-vertical", t.amber, "Expand All", Act::ShowLevels(usize::MAX), true),
        Item::act("arrows-in-line-vertical", t.amber, "Collapse All", Act::ShowLevels(1), true),
    ]);
    if levels > 2 {
        let pick = |count: usize| {
            let face: Picture = Rc::new(move || div().child(count.to_string()).into_any_element());
            let name = format!("Up to Level {count}").into();
            Pick { name, face, act: Act::ShowLevels(count), more: None, on: false }
        };
        out.extend([
            Item::Head("Show Levels Up To"),
            Item::Grid(9, (22.0, 24.0), 3.0, (1..=levels).map(pick).collect()),
        ]);
    }
    out
}

impl Shell {
    /// Opens the list of what can be done with a heading.
    pub(crate) fn heading_menu(&mut self, n: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some((_, nav)) = self.desk.clone() else { return };
        let Some(items) = self.session(cx, |s| heading_items(n, s)) else { return };
        let outline = nav.read(cx).outline().clone();
        let keys = w.last_input_was_keyboard();
        let row = outline.update(cx, |o, cx| {
            o.ask(Some(n), cx);
            keys.then(|| o.show(n)).flatten()
        });
        let at = row.map_or(w.mouse_position(), |b| point(b.left() + px(20.0), b.bottom()));
        self.menu = Some(Menu::new(at, None, items, w, cx));
    }
}
