//! A list in a dialog of which one line is chosen, however long it is. The keys for up and down lead through it.
use crate::{
    amount::Confirmed,
    kit::{icon, scroll_bar},
    size::{px, usual},
    theme::theme,
};
use gpui::{
    AnyElement, Context, EventEmitter, FocusHandle, Focusable, Hsla, IntoElement, KeyDownEvent, MouseButton, Render,
    Role, ScrollStrategy, SharedString, UniformListScrollHandle, Window, div, point, prelude::*, uniform_list,
};
use std::rc::Rc;

/// The height of a line.
const ROW: f32 = 32.0;

/// One line of such a list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub text: SharedString,
    /// How far it is below others.
    pub level: usize,
    pub icon: Option<(&'static str, Hsla)>,
    /// Said quietly at its end.
    pub more: SharedString,
    /// The typeface of that, if it is a text in its own right. It gets the room that is left then.
    pub more_in: Option<SharedString>,
}

/// Another line was chosen.
pub struct Chose;

pub struct Rows {
    name: &'static str,
    /// What there is to say while the list is empty.
    none: SharedString,
    all: Rc<[Row]>,
    on: Option<usize>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
}

impl EventEmitter<Chose> for Rows {}
impl EventEmitter<Confirmed> for Rows {}

impl Focusable for Rows {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Rows {
    pub fn new(name: &'static str, cx: &mut Context<Self>) -> Rows {
        let focus = cx.focus_handle().tab_stop(true);
        Rows { name, none: "".into(), all: Rc::default(), on: None, focus, scroll: UniformListScrollHandle::new() }
    }

    /// Shows other lines, with one of them chosen, or what there is to say instead.
    pub fn fill(&mut self, all: Vec<Row>, on: Option<usize>, none: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.on = on.filter(|i| *i < all.len());
        (self.all, self.none) = (all.into(), none.into());
        self.scroll.scroll_to_item(self.on.unwrap_or(0), ScrollStrategy::Center);
        cx.notify();
    }

    pub fn chosen(&self) -> Option<usize> {
        self.on
    }

    /// Chooses a line without telling, as when it was named elsewhere.
    pub fn put(&mut self, on: Option<usize>, cx: &mut Context<Self>) {
        if on != self.on {
            self.on = on;
            on.iter().for_each(|i| self.scroll.scroll_to_item(*i, ScrollStrategy::Nearest));
            cx.notify();
        }
    }

    fn choose(&mut self, i: usize, cx: &mut Context<Self>) {
        self.put(Some(i), cx);
        cx.emit(Chose);
    }

    /// Chooses a line so many further on, or further back.
    pub fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(last) = self.all.len().checked_sub(1) else { return };
        self.choose(self.on.map_or(0, |i| i.saturating_add_signed(by).min(last)), cx);
    }

    fn on_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(last) = self.all.len().checked_sub(1) else { return };
        match e.keystroke.key.as_str() {
            _ if e.keystroke.modifiers.modified() => return,
            "up" => self.step(-1, cx),
            "down" => self.step(1, cx),
            "pageup" => self.step(-6, cx),
            "pagedown" => self.step(6, cx),
            "home" => self.choose(0, cx),
            "end" => self.choose(last, cx),
            "enter" if self.on.is_some() => {
                cx.stop_propagation();
                return cx.emit(Confirmed);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// One line of the list.
    fn row(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let (t, row, on) = (theme(), &self.all[i], self.on == Some(i));
        let text = row.text.clone();
        let own = row.more_in.clone();
        let wide = own.is_some();
        let more = (!row.more.is_empty()).then(|| {
            let more = div().pl(px(10.0)).text_color(t.quiet).child(row.more.clone());
            match own {
                Some(face) => more.flex_1().min_w_0().truncate().text_right().text_size(px(14.0)).font_family(face),
                None => more.flex_none().text_size(px(12.0)),
            }
        });
        div()
            .id(i)
            .role(Role::ListBoxOption)
            .aria_label(text.clone())
            .when(!row.more.is_empty(), |d| d.aria_description(row.more.clone()))
            .aria_selected(on)
            .when(on, |d| d.aria_active_descendant())
            .debug_selector(|| format!("row {text}"))
            .w_full()
            .h(px(ROW))
            .pl(px(10.0 + row.level as f32 * 16.0))
            .pr(px(10.0))
            .rounded(px(11.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .when(on, |d| d.bg(t.chosen))
            .when(!on, |d| d.hover(|s| s.bg(t.hover)))
            .on_click(cx.listener(move |r, e: &gpui::ClickEvent, w, cx| {
                w.focus(&r.focus, cx);
                r.choose(i, cx);
                if e.click_count() == 2 {
                    cx.emit(Confirmed);
                }
            }))
            .children(row.icon.map(|(image, tone)| icon(image, 16.0, tone).flex_none()))
            .child(div().when(!wide, |d| d.flex_1().min_w_0()).truncate().child(row.text.clone()))
            .children(more)
            .into_any_element()
    }
}

impl Render for Rows {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let focused = self.focus.is_focused(w);
        let see = cx.processor(|r: &mut Self, seen: std::ops::Range<usize>, _, cx| {
            seen.map(|i| r.row(i, cx)).collect::<Vec<_>>()
        });
        let list = uniform_list("rows", self.all.len(), see).track_scroll(&self.scroll).size_full();
        let none = self.all.is_empty().then(|| {
            let none = div().id("none").role(Role::Note).aria_label(self.none.clone());
            none.w_full().px(px(24.0)).text_color(t.quiet).text_center().child(self.none.clone())
        });
        let empty = none.is_some();
        let handle = self.scroll.0.borrow().base_handle.clone();
        let (view, at) = (usual(handle.bounds().size.height), -usual(handle.offset().y));
        let me = cx.entity_id();
        let set = move |to: f32, _: &mut Window, cx: &mut gpui::App| {
            handle.set_offset(point(px(0.0), px(-to)));
            cx.notify(me);
        };
        let bar = scroll_bar("rows-scroll", view, self.all.len() as f32 * ROW, at, set, w, cx);
        div()
            .id(self.name)
            .role(Role::ListBox)
            .aria_label(self.name)
            .debug_selector(|| self.name.to_string())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .relative()
            .size_full()
            .p(px(7.0))
            .rounded(px(16.0))
            .border_1()
            .border_color(if focused { t.accent } else { gpui::transparent_black() })
            .bg(t.surface)
            .flex()
            .items_center()
            .justify_center()
            .children(none)
            .when(!empty, |d| d.child(list).child(bar))
    }
}
