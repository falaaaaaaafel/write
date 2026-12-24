//! What lies over the window for a moment: a question that must be answered, or a menu.
use crate::{
    act::{Act, Do, key_name},
    kit::{icon, strong},
    theme::{floating, theme},
};
use gpui::{
    AnyElement, App, Div, FocusHandle, Hsla, MouseButton, MouseDownEvent, Pixels, Point, Role, SharedString, Stateful,
    Window, anchored, deferred, div, point, prelude::*, px,
};

/// The controls of a popup. The focus goes around among them and does not leave.
pub struct Ring {
    whole: FocusHandle,
    parts: Vec<FocusHandle>,
}

impl Ring {
    fn new(n: usize, cx: &App) -> Ring {
        Ring { whole: cx.focus_handle(), parts: (0..n).map(|_| cx.focus_handle()).collect() }
    }

    pub fn step(&self, on: bool, w: &mut Window, cx: &mut App) {
        let n = self.parts.len();
        let now = self.parts.iter().position(|p| p.is_focused(w));
        let next = match (now, on) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        self.parts[next].focus(w, cx);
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
    pub answers: Vec<(&'static str, Act, Weight)>,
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
        let ring = Ring::new(answers.len(), cx);
        ring.parts[0].focus(w, cx);
        Question { title: title.into(), text: text.into(), answers, ring }
    }

    /// The question over everything else, on a veil with the shape of the window.
    pub fn show(&self, veil: Stateful<Div>) -> AnyElement {
        let t = theme();
        let buttons = self.answers.iter().zip(&self.ring.parts).map(|((name, act, weight), focus)| {
            let (act, main) = (act.clone(), *weight == Weight::Main);
            div()
                .id(*name)
                .role(Role::Button)
                .aria_label(*name)
                .track_focus(focus)
                .px(px(16.0))
                .py(px(8.0))
                .rounded(px(10.0))
                .border_2()
                .border_color(gpui::transparent_black())
                .focus(|s| s.border_color(if main { t.chosen_edge } else { t.accent }))
                .map(|d| match main {
                    true => d.bg(t.accent).text_color(t.on_accent).hover(|s| s.bg(t.accent_hover)),
                    false => d.bg(t.back).hover(|s| s.bg(t.press)),
                })
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(act.clone())), cx))
                .child(*name)
        });
        let card = div()
            .id("question")
            .role(Role::AlertDialog)
            .aria_label(self.title.clone())
            .aria_description(self.text.clone())
            .track_focus(&self.ring.whole)
            .key_context("List")
            .w(px(440.0))
            .p(px(22.0))
            .rounded(px(18.0))
            .bg(t.surface)
            .shadow(floating())
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(strong(div()).text_size(px(16.0)).line_height(px(22.0)).child(self.title.clone()))
            .child(div().text_color(t.quiet).child(self.text.clone()))
            .child(div().pt(px(12.0)).flex().justify_end().gap(px(8.0)).children(buttons));
        veil.absolute()
            .inset_0()
            .occlude()
            .bg(t.shade.opacity(0.28))
            .flex()
            .items_center()
            .justify_center()
            .child(card)
            .into_any_element()
    }
}

pub enum Item {
    /// A picture, its colour, a name, what it does and whether that can be done now.
    Act(&'static str, Hsla, &'static str, Act, bool),
    Line,
}

pub struct Menu {
    pub at: Point<Pixels>,
    items: Vec<Item>,
    pub ring: Ring,
}

impl Menu {
    pub fn new(at: Point<Pixels>, items: Vec<Item>, w: &mut Window, cx: &mut App) -> Menu {
        let ring = Ring::new(items.iter().filter(|i| matches!(i, Item::Act(.., true))).count(), cx);
        ring.whole.focus(w, cx);
        Menu { at, items, ring }
    }

    /// The menu. `close` is called when the mouse is pressed outside it.
    pub fn show(&self, close: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> AnyElement {
        let t = theme();
        let mut focus = self.ring.parts.iter();
        let rows = self.items.iter().map(|item| match item {
            Item::Line => div().h(px(1.0)).my(px(5.0)).mx(px(8.0)).bg(t.line).into_any_element(),
            Item::Act(image, tone, name, act, on) => {
                let key = key_name(act).map(|k| div().pl(px(28.0)).text_size(px(12.0)).text_color(t.faint).child(k));
                let row = div()
                    .id(*name)
                    .role(Role::MenuItem)
                    .aria_label(*name)
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(icon(image, 18.0, *tone))
                    .child(div().flex_1().child(*name))
                    .children(key);
                if !on {
                    return row.opacity(0.4).into_any_element();
                }
                let act = act.clone();
                row.hover(|s| s.bg(t.hover))
                    .when_some(focus.next(), |d, f| d.track_focus(f).focus(|s| s.bg(t.chosen)))
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                    .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(act.clone())), cx))
                    .into_any_element()
            }
        });
        let list = div()
            .id("menu")
            .role(Role::Menu)
            .track_focus(&self.ring.whole)
            .key_context("List")
            .occlude()
            .min_w(px(220.0))
            .p(px(6.0))
            .rounded(px(14.0))
            .bg(t.surface)
            .shadow(floating())
            .on_mouse_down_out(close)
            .children(rows);
        let place = anchored().position(self.at + point(px(2.0), px(2.0))).snap_to_window_with_margin(px(8.0));
        deferred(place.child(list)).with_priority(1).into_any_element()
    }
}
