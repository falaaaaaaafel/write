//! The pages as small pictures, grouped by section.
use crate::{
    act::{Act, Do},
    desk::Desk,
    kit::{icon, press, scroll_bar, strong, tile},
    paint::View,
    size::{px, ratio, usual},
    theme::{Tint, on_page, theme},
};
use gpui::{
    AnyElement, App, Context, Corners, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, Render, Role,
    ScrollDelta, ScrollEvent, SharedString, Subscription, Window, canvas, div, fill, prelude::*,
};
use std::{ops::Range, sync::Arc};
use write_doc::model::IdMap;
use write_layout::Layout;
use write_session::Marked;

pub const WIDTH: f32 = 236.0;
/// The room for pages inside a card.
const INNER: f32 = WIDTH - 2.0 * 12.0 - 2.0 * 10.0;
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
    rows: Vec<Row>,
    /// The layout the rows were made from.
    layout: Option<Arc<Layout>>,
    current: usize,
    /// Where each row begins, and at last where the list ends.
    tops: Vec<f32>,
    scroll: f32,
    /// The height that the list has in the window.
    view: f32,
    _watch: Subscription,
}

fn rows(layout: &Layout) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let mut last = None;
    for (n, p) in layout.pages.iter().enumerate() {
        if last != Some(p.section) {
            last = Some(p.section);
            out.push(Row::Head(p.section));
        }
        let wide = |n: usize| layout.pages[n].size.0 > layout.pages[n].size.1;
        match out.last_mut() {
            Some(Row::Pages(_, r, _)) if r.len() == 1 && !wide(r.start) && !wide(n) => r.end = n + 1,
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
fn thumb_size((w, h): (f32, f32)) -> (f32, f32) {
    let wide = if w > h { INNER } else { (INNER - GAP) / 2.0 };
    (wide, (h * wide / w.max(1.0)).min(TALLEST))
}

fn tops(rows: &[Row], layout: &Layout) -> Vec<f32> {
    let mut y = 0.0;
    let mut out = vec![0.0];
    for (i, r) in rows.iter().enumerate() {
        y += match r {
            Row::Head(_) => HEAD + if i > 0 { APART } else { 0.0 },
            Row::Pages(_, p, _) => {
                p.clone().map(|n| thumb_size(layout.pages[n].size).1).fold(0.0, f32::max).round() + LABEL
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
            desk,
            rows: vec![],
            layout: None,
            current: 0,
            tops: vec![0.0],
            scroll: 0.0,
            view: 0.0,
            _watch: watch,
        };
        nav.refresh(cx);
        nav
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let desk = self.desk.read(cx);
        let (layout, current) = (desk.session().borrow().layout().clone(), desk.current());
        let same = self.layout.as_ref().is_some_and(|l| Arc::ptr_eq(l, &layout));
        if !same {
            self.rows = rows(&layout);
            self.tops = tops(&self.rows, &layout);
            self.layout = Some(layout);
            cx.notify();
        }
        if current != self.current || !same {
            self.current = current;
            self.reveal(current);
            cx.notify();
        }
    }

    fn scroll_to(&mut self, y: f32) {
        let end = self.tops.last().copied().unwrap_or(0.0);
        self.scroll = y.clamp(0.0, (end - self.view).max(0.0));
    }

    /// Scrolls no further than needed to show a page whole.
    fn reveal(&mut self, page: usize) {
        let Some(i) = self.rows.iter().position(|r| matches!(r, Row::Pages(_, p, _) if p.contains(&page))) else {
            return;
        };
        // The name of the section comes along with its first page.
        let from = if matches!(self.rows[i - 1], Row::Head(_)) { i - 1 } else { i };
        let (top, bottom) = (self.tops[from] - 6.0, self.tops[i + 1] + 6.0);
        self.scroll_to(self.scroll.max(bottom - self.view).min(top));
    }

    /// The arrows go from page to page while the list has the focus.
    fn on_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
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
        let by = match e.delta {
            ScrollDelta::Pixels(d) => usual(d.y),
            ScrollDelta::Lines(d) => d.y * 40.0,
        };
        self.scroll_to(self.scroll - by);
        cx.notify();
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
        let (wide, high) = thumb_size(page.size);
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

impl Render for Nav {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        let seen = |i: &usize| self.tops[i + 1] > self.scroll && self.tops[*i] < self.scroll + self.view;
        let rows: Vec<_> = (0..self.rows.len())
            .filter(seen)
            .map(|i| {
                // Whole pixels, or a line would show between the parts of a card.
                let [top, end] = [i, i + 1].map(|n| px(self.tops[n] - self.scroll).round());
                div().absolute().left_0().right_0().top(top).h(end - top).child(self.row(i, cx))
            })
            .collect();
        let measure = canvas(
            move |b, _, cx| {
                me.update(cx, |nav, cx| {
                    let view = usual(b.size.height);
                    if nav.view != view {
                        nav.view = view;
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
                nav.scroll_to(y);
                cx.notify();
            });
        };
        let total = self.tops.last().copied().unwrap_or(0.0);
        let bar = scroll_bar("nav-scroll", self.view, total, self.scroll, set, window, cx);
        let count = self.layout.as_ref().map_or(0, |l| l.pages.len());
        div()
            .id("pages")
            .role(Role::Navigation)
            .aria_label("Pages")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .border_1()
            .border_color(gpui::transparent_black())
            .rounded(px(22.0))
            .focus_visible(|s| s.border_color(theme().chosen_edge))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .pt(px(14.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_baseline()
                    .px(px(16.0))
                    .pb(px(9.0))
                    .child(strong(div()).text_size(px(15.0)).child("Pages"))
                    .child(div().text_size(px(12.0)).text_color(theme().faint).child(count.to_string())),
            )
            .child(
                div()
                    .id("page-list")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .on_scroll(cx.listener(Self::on_scroll))
                    .child(measure.absolute().inset_0())
                    .child(div().absolute().inset_0().mx(px(12.0)).overflow_hidden().children(rows))
                    .child(bar),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_keep_their_shape() {
        let (w, h) = thumb_size((595.0, 842.0));
        assert!((h / w - 842.0 / 595.0).abs() < 0.01 && w < INNER / 2.0);
        assert_eq!(thumb_size((842.0, 595.0)).0, INNER);
        // A receipt does not fill the whole list.
        assert_eq!(thumb_size((100.0, 5000.0)).1, TALLEST);
    }
}
