//! The pane beside the pages: small pictures of them, grouped by section, or the headings.
use crate::{
    act::{Act, Do, Work},
    choices::{choose, settings, try_out},
    desk::Desk,
    kit::{Roll, icon, press, radio, scroll_bar, segments, strong, tile},
    outline::Outline,
    paint::View,
    size::{px, ratio, usual},
    theme::{Tint, on_page, theme},
    window::Shell,
};
use gpui::{
    AnyElement, App, Context, Corners, CursorStyle, DragMoveEvent, Empty, Entity, FocusHandle, Focusable, KeyDownEvent,
    MouseButton, Orientation, Render, Role, ScrollEvent, SharedString, Subscription, Window, canvas, div, fill,
    prelude::*,
};
use std::{ops::Range, sync::Arc};
use write_doc::model::IdMap;
use write_layout::Layout;
use write_session::Marked;

const WIDTH: f32 = 236.0;
const LEAST: f32 = 200.0;
const MOST: f32 = 480.0;
/// What the mouse takes hold of to make the pane wider.
pub const EDGE: f32 = 8.0;
/// From one side of the pane to the cards, and in a card to the pages.
const BESIDE: f32 = 12.0 + 10.0;
/// So much room a small picture of a page has at least.
const SMALL: f32 = 84.0;
const GAP: f32 = 10.0;
/// Between the cards.
const APART: f32 = 9.0;
const HEAD: f32 = 35.0;
/// The tallest that the picture of a page gets.
const TALLEST: f32 = 260.0;
/// The number below a page, and the room around it.
const LABEL: f32 = 27.0;

/// One line of the list.
#[derive(Clone, Debug, PartialEq)]
enum Row {
    /// The name on top of the card of a section.
    Head(usize),
    /// Pages next to each other. The flag tells whether they end the card.
    Pages(usize, Range<usize>, bool),
}

pub struct Nav {
    focus: FocusHandle,
    desk: Entity<Desk>,
    outline: Entity<Outline>,
    rows: Vec<Row>,
    wide: f32,
    /// The layout the rows were made from.
    layout: Option<Arc<Layout>>,
    current: usize,
    /// Where each row begins, and at last where the list ends.
    tops: Vec<f32>,
    roll: Roll,
    _watch: Subscription,
}

/// How wide the pane can be. In a narrow window, the pages keep half of the room.
fn most(w: &Window) -> f32 {
    (usual(w.viewport_size().width) / 2.0).clamp(LEAST, MOST)
}

/// How wide the pane is.
pub fn width(w: &Window, cx: &App) -> f32 {
    settings(cx).pane.map_or(WIDTH, f32::from).clamp(LEAST, most(w))
}

/// The room for pages inside a card, and how many of them are next to each other.
fn room(wide: f32) -> (f32, usize) {
    let inner = wide - 2.0 * BESIDE;
    (inner, (((inner + GAP) / (SMALL + GAP)) as usize).max(2))
}

fn rows(layout: &Layout, wide: f32) -> Vec<Row> {
    let most = room(wide).1;
    let mut out: Vec<Row> = Vec::new();
    let mut last = None;
    for (n, p) in layout.pages.iter().enumerate() {
        if last != Some(p.section) {
            last = Some(p.section);
            out.push(Row::Head(p.section));
        }
        let wide = |n: usize| layout.pages[n].size.0 > layout.pages[n].size.1;
        match out.last_mut() {
            Some(Row::Pages(_, r, _)) if r.len() < most && !wide(r.start) && !wide(n) => r.end = n + 1,
            _ => out.push(Row::Pages(p.section, n..n + 1, false)),
        }
    }
    for i in 0..out.len() {
        let ends = !matches!(out.get(i + 1), Some(Row::Pages(..)));
        if let Row::Pages(_, _, end) = &mut out[i] {
            *end = ends;
        }
    }
    out
}

/// The size of a page in the list.
fn thumb_size((w, h): (f32, f32), wide: f32) -> (f32, f32) {
    let (inner, most) = room(wide);
    let wide = if w > h { inner.min(1.6 * TALLEST) } else { (inner + GAP) / most as f32 - GAP };
    (wide, (h * wide / w.max(1.0)).min(TALLEST))
}

fn tops(rows: &[Row], layout: &Layout, wide: f32) -> Vec<f32> {
    let mut y = 0.0;
    let mut out = vec![0.0];
    for (i, r) in rows.iter().enumerate() {
        y += match r {
            Row::Head(_) => HEAD + if i > 0 { APART } else { 0.0 },
            Row::Pages(_, p, _) => {
                p.clone().map(|n| thumb_size(layout.pages[n].size, wide).1).fold(0.0, f32::max).round() + LABEL
            }
        };
        out.push(y);
    }
    out
}

impl Nav {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let watch = cx.observe(&desk, |nav, _, cx| nav.refresh(cx));
        let mut nav = Nav {
            focus: cx.focus_handle().tab_stop(true),
            outline: cx.new(|cx| Outline::new(desk.clone(), cx)),
            desk,
            rows: vec![],
            wide: WIDTH,
            layout: None,
            current: 0,
            tops: vec![0.0],
            roll: Roll::default(),
            _watch: watch,
        };
        nav.refresh(cx);
        nav
    }

    pub fn outline(&self) -> &Entity<Outline> {
        &self.outline
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let desk = self.desk.read(cx);
        let (layout, current) = (desk.session().borrow().layout().clone(), desk.current());
        let same = self.layout.as_ref().is_some_and(|l| Arc::ptr_eq(l, &layout));
        if !same {
            self.layout = Some(layout);
            self.arrange();
            cx.notify();
        }
        if current != self.current || !same {
            self.current = current;
            self.reveal(current);
            cx.notify();
        }
    }

    fn arrange(&mut self) {
        let Some(layout) = &self.layout else { return };
        self.rows = rows(layout, self.wide);
        self.tops = tops(&self.rows, layout, self.wide);
        self.roll.set(self.tops.last().copied().unwrap_or(0.0));
    }

    /// Scrolls no further than needed to show a page whole.
    fn reveal(&mut self, page: usize) {
        let Some(i) = self.rows.iter().position(|r| matches!(r, Row::Pages(_, p, _) if p.contains(&page))) else {
            return;
        };
        // The name of the section comes along with its first page.
        let from = if matches!(self.rows[i - 1], Row::Head(_)) { i - 1 } else { i };
        self.roll.reveal(self.tops[from] - 6.0, self.tops[i + 1] + 6.0);
    }

    /// The arrows go from page to page while the list has the focus.
    fn on_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if settings(cx).headings {
            return self.outline.update(cx, |o, cx| o.on_key(e, w, cx));
        }
        let last = self.layout.as_ref().map_or(0, |l| l.pages.len().saturating_sub(1));
        let to = match e.keystroke.key.as_str() {
            _ if e.keystroke.modifiers.modified() => return,
            "up" | "left" => self.current.saturating_sub(1),
            "down" | "right" => (self.current + 1).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        cx.stop_propagation();
        self.desk.update(cx, |d, cx| d.go_to_page(to, cx));
    }

    fn on_scroll(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.roll.by(e);
        cx.notify();
    }

    /// While the pane has the focus and shows the headings, what is for paragraphs is for a whole chapter.
    fn on_do(&mut self, Do(act): &Do, _: &mut Window, cx: &mut Context<Self>) {
        let work = match act {
            Act::LevelParas(deeper) => Work::Level(*deeper),
            Act::MoveParas(down) => Work::Pass(*down),
            _ => return cx.propagate(),
        };
        let Some(n) = self.outline.read(cx).chosen().filter(|_| settings(cx).headings) else { return cx.propagate() };
        self.desk.update(cx, |d, cx| d.work_on(n, work, cx));
    }

    fn row(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(layout) = self.layout.clone() else { return div().into_any_element() };
        let several = layout.sections.len() > 1;
        let many = |a: usize, b: usize| match b - a {
            0 => format!("Section {}", a + 1),
            1 => format!("Sections {} and {}", a + 1, b + 1),
            _ => format!("Sections {} to {}", a + 1, b + 1),
        };
        let tint = |section: usize| theme().section(section);
        match self.rows[i].clone() {
            Row::Head(section) => {
                let t = tint(section);
                let wide = layout.pages.iter().find(|p| p.section == section).is_some_and(|p| p.size.0 > p.size.1);
                // Sections that begin on the pages of this one have no card of their own.
                let next = self.rows[i + 1..].iter().find_map(|r| match r {
                    Row::Head(s) => Some(*s),
                    _ => None,
                });
                let last = next.unwrap_or(layout.sections.len()).saturating_sub(1).max(section);
                let name: SharedString = match (several, wide) {
                    (false, _) => "All pages".into(),
                    (_, true) => format!("{}, landscape", many(section, last)).into(),
                    _ => many(section, last).into(),
                };
                let head = strong(div())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.0))
                    .text_color(t.text)
                    .child(name.clone());
                let columns = layout.sections.iter().take(last + 1).skip(section).any(|s| s.columns.len() > 1);
                let sign = match (wide, columns) {
                    (true, _) => "rectangle",
                    (_, true) => "columns",
                    _ => "file",
                };
                let menu = Act::SectionMenu(section, last);
                let options = SharedString::from(format!("Section {} Options", section + 1));
                let options = press(("options", section), options, menu.clone(), true)
                    .flex_none()
                    .size(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .hover(|s| s.bg(theme().hover))
                    .child(icon("dots-three", 18.0, t.text));
                let bar = div()
                    .id(("section", section))
                    .debug_selector(|| format!("{name} in the pane"))
                    .on_mouse_down(MouseButton::Right, move |_, w, cx| {
                        cx.stop_propagation();
                        w.dispatch_action(Box::new(Do(menu.clone())), cx);
                    })
                    .flex_1()
                    .pl(px(10.0))
                    .pr(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .bg(t.soft)
                    .rounded_t(px(14.0))
                    .child(tile(sign, t.strong, 20.0))
                    .child(head)
                    .child(options);
                div().size_full().flex().flex_col().when(i > 0, |d| d.pt(px(APART))).child(bar).into_any_element()
            }
            Row::Pages(section, pages, end) => {
                let t = tint(section);
                let thumbs: Vec<_> = pages.map(|n| self.thumb(n, &layout, t, cx)).collect();
                div()
                    .size_full()
                    .bg(t.soft)
                    .flex()
                    .gap(px(GAP))
                    .px(px(10.0))
                    .when(end, |d| d.rounded_b(px(14.0)))
                    .children(thumbs)
                    .into_any_element()
            }
        }
    }

    fn thumb(&self, n: usize, layout: &Arc<Layout>, tint: &'static Tint, cx: &mut Context<Self>) -> AnyElement {
        let page = &layout.pages[n];
        let (wide, high) = thumb_size(page.size, self.wide);
        let scale = wide / page.size.0.max(1.0);
        let on = n == self.current;
        let t = theme();
        let (layout, painter) = (layout.clone(), self.desk.read(cx).painter().clone());
        let picture = canvas(
            |_, _, _| (),
            move |b, (), w, cx| {
                let (none, nothing) = (Marked::default(), IdMap::default());
                let clip = b.intersect(&w.content_mask().bounds);
                let v = View {
                    layout: &layout,
                    page: n,
                    origin: b.origin,
                    scale: scale * ratio(),
                    clip,
                    selected: &none,
                    found: &nothing,
                    margins: None,
                    signs: false,
                    marks: None,
                };
                w.paint_quad(fill(b, on_page().paper).corner_radii(Corners::all(px(4.0))));
                w.with_content_mask(Some(gpui::ContentMask { bounds: b }), |w| {
                    painter.borrow_mut().miniature(&v, w, cx);
                });
            },
        );
        let label = SharedString::from(page.label.clone());
        let ring = if on { t.chosen_edge } else { gpui::transparent_black() };
        div()
            .id(("page", n))
            .role(Role::Button)
            .aria_label(format!("Page {}", page.label))
            .aria_selected(on)
            .flex()
            .flex_col()
            .items_center()
            .gap(px(3.0))
            .on_click(cx.listener(move |nav, _, _, cx| nav.desk.update(cx, |d, cx| d.go_to_page(n, cx))))
            .child(
                // The ring stands clear of the page, so its corners are rounder.
                div().rounded(px(8.0)).border(px(2.5)).border_color(ring).m(px(-4.0)).p(px(1.5)).child(
                    div()
                        .w(px(wide))
                        .h(px(high))
                        .rounded(px(4.0))
                        .shadow(vec![
                            gpui::BoxShadow::new(px(0.0), px(1.0), t.shade.opacity(0.18)).blur_radius(px(3.0)),
                        ])
                        .child(picture.size_full()),
                ),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .line_height(px(15.0))
                    .text_color(if on { t.accent } else { tint.text })
                    .when(on, |d| d.font_weight(gpui::FontWeight::BOLD))
                    .child(label),
            )
            .into_any_element()
    }
}

impl Focusable for Nav {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Nav {
    fn pages(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity();
        let seen = |i: &usize| self.tops[i + 1] > self.roll.at && self.tops[*i] < self.roll.at + self.roll.view;
        let rows: Vec<_> = (0..self.rows.len())
            .filter(seen)
            .map(|i| {
                // Whole pixels, or a line would show between the parts of a card.
                let [top, end] = [i, i + 1].map(|n| px(self.tops[n] - self.roll.at).round());
                div().absolute().left_0().right_0().top(top).h(end - top).child(self.row(i, cx))
            })
            .collect();
        let measure = canvas(
            move |b, _, cx| {
                me.update(cx, |nav, cx| {
                    let view = usual(b.size.height);
                    if nav.roll.view != view {
                        nav.roll.view = view;
                        nav.reveal(nav.current);
                        let me = cx.entity_id();
                        cx.defer(move |cx| cx.notify(me));
                    }
                })
            },
            |_, _, _, _| (),
        );
        let weak = cx.weak_entity();
        let set = move |y: f32, _: &mut Window, cx: &mut App| {
            let _ = weak.update(cx, |nav, cx| {
                nav.roll.to(y);
                cx.notify();
            });
        };
        let bar = scroll_bar("nav-scroll", self.roll.view, self.roll.total, self.roll.at, set, window, cx);
        div()
            .id("page-list")
            .relative()
            .size_full()
            .on_scroll(cx.listener(Self::on_scroll))
            .child(measure.absolute().inset_0())
            .child(div().absolute().inset_0().mx(px(12.0)).overflow_hidden().children(rows))
            .child(bar)
            .into_any_element()
    }
}

impl Render for Nav {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (headings, wide) = (settings(cx).headings, width(window, cx));
        if self.wide != wide {
            self.wide = wide;
            self.arrange();
            self.reveal(self.current);
        }
        let part = |(name, to): (&'static str, bool)| {
            radio(name, headings == to)
                .h(px(24.0))
                .px(px(11.0))
                .text_size(px(12.0))
                .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(Act::Headings(to))), cx))
                .child(name)
        };
        let parts = [("Pages", false), ("Headings", true)].map(part).into();
        let what = segments("pane", Some(usize::from(headings)), parts, window, cx).role(Role::RadioGroup);
        let (count, list) = match headings {
            true => (self.outline.read(cx).count(), self.outline.clone().into_any_element()),
            false => (self.layout.as_ref().map_or(0, |l| l.pages.len()), self.pages(window, cx)),
        };
        div()
            .id("pages")
            .role(Role::Navigation)
            .aria_label("Navigation")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_action(cx.listener(Self::on_do))
            .border_1()
            .border_color(gpui::transparent_black())
            .rounded(px(22.0))
            .focus_visible(|s| s.border_color(theme().chosen_edge))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .pt(px(12.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .pl(px(12.0))
                    .pr(px(16.0))
                    .pb(px(9.0))
                    .child(what.aria_label("Show in the pane"))
                    .child(div().text_size(px(12.0)).text_color(theme().faint).child(count.to_string())),
            )
            .child(div().flex_1().min_h_0().child(list))
    }
}

/// The edge of the pane while the mouse has hold of it, with the width that was chosen before.
pub struct Edge(Option<u16>);

impl Shell {
    /// What makes the pane wider or narrower: the mouse, the arrows, and a double click for how it was at first.
    pub(crate) fn pane_edge(&self, w: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (t, wide) = (theme(), width(w, cx));
        let grip = div().w(px(4.0)).h(px(40.0)).rounded_full().bg(t.quiet).opacity(0.0);
        div()
            .id("pane-edge")
            .role(Role::Splitter)
            .aria_label("Width of the Pane")
            .aria_orientation(Orientation::Vertical)
            .aria_numeric_value(wide.into())
            .aria_min_numeric_value(LEAST.into())
            .aria_max_numeric_value(most(w).into())
            .debug_selector(|| "Width of the Pane".into())
            .tab_index(0)
            .group("pane-edge")
            .flex_none()
            .w(px(EDGE))
            .my(px(14.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(EDGE / 2.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(|s| s.border_color(t.chosen_edge))
            .cursor(CursorStyle::ResizeLeftRight)
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .on_drag(Edge(settings(cx).pane), |_, _, _, cx| cx.new(|_| Empty))
            .on_click(|e, _, cx| {
                if e.click_count() == 2 {
                    choose(cx, |s| s.pane = None);
                }
            })
            .on_key_down(move |e, w, cx| {
                let by = match e.keystroke.key.as_str() {
                    _ if e.keystroke.modifiers.modified() => return,
                    "left" => -16.0,
                    "right" => 16.0,
                    "home" => -MOST,
                    "end" => MOST,
                    _ => return,
                };
                cx.stop_propagation();
                let to = (wide + by).clamp(LEAST, most(w));
                choose(cx, |s| s.pane = Some(to as u16));
            })
            .child(grip.group_hover("pane-edge", |s| s.opacity(0.6)))
    }

    pub(crate) fn pull_edge(&mut self, e: &DragMoveEvent<Edge>, _: &mut Window, cx: &mut Context<Self>) {
        self.pulled = Some(e.drag(cx).0);
        let to = usual(e.event.position.x - e.bounds.left()) - 12.0;
        try_out(cx, |s| s.pane = Some(to.clamp(LEAST, MOST) as u16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_keep_their_shape() {
        let (w, h) = thumb_size((595.0, 842.0), WIDTH);
        assert!((h / w - 842.0 / 595.0).abs() < 0.01 && w < room(WIDTH).0 / 2.0);
        assert_eq!(thumb_size((842.0, 595.0), WIDTH).0, room(WIDTH).0);
        // A receipt does not fill the whole list.
        assert_eq!(thumb_size((100.0, 5000.0), WIDTH).1, TALLEST);
    }

    #[test]
    fn a_wide_pane_has_more_pages_next_to_each_other() {
        assert_eq!([LEAST, WIDTH, 300.0, MOST].map(|w| room(w).1), [2, 2, 2, 4]);
        for wide in [LEAST, WIDTH, 340.0, MOST] {
            let (inner, most) = room(wide);
            let all = most as f32 * (thumb_size((595.0, 842.0), wide).0 + GAP) - GAP;
            assert!((all - inner).abs() < 0.01);
        }
    }
}
