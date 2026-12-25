//! A box to type in with a list to choose from.
use crate::{
    act::{Act, Do},
    amount::Confirmed,
    field::{Field, Typed},
    keytips::{Does, listing},
    kit::{boxed, icon},
    motion::{From, appear},
    size::px,
    theme::{floating, theme},
};
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render, Role, ScrollStrategy,
    SharedString, Subscription, UniformListScrollHandle, Window, anchored, deferred, div, prelude::*, uniform_list,
};
use std::rc::Rc;

/// Something was chosen, from the list or by typing it.
pub struct Picked(pub SharedString);

/// What happens to a text that was typed without Enter when the caret leaves the box.
#[derive(Clone, Copy, PartialEq)]
pub enum Leaving {
    Forgets,
    Keeps,
}

pub struct Combo {
    field: Entity<Field>,
    options: Rc<[SharedString]>,
    /// Text that is not in the list is fine too.
    free: bool,
    leaving: Leaving,
    value: SharedString,
    /// The option that is pointed at while the list shows.
    open: Option<Option<usize>>,
    scroll: UniformListScrollHandle,
    /// The typeface to write an option in.
    face: Option<Face>,
    _watch: Subscription,
}

pub type Face = Rc<dyn Fn(&str) -> Option<SharedString>>;

impl EventEmitter<Picked> for Combo {}
impl EventEmitter<Confirmed> for Combo {}

impl Focusable for Combo {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

const ROW: f32 = 30.0;

impl Combo {
    pub fn new(
        name: &'static str,
        options: Vec<SharedString>,
        free: bool,
        leaving: Leaving,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            let mut f = Field::new(name, "", w, cx);
            f.whole = true;
            f
        });
        let watch = cx.subscribe_in(&field, w, Self::on_typed);
        Combo {
            field,
            options: options.into(),
            free,
            leaving,
            value: "".into(),
            open: None,
            scroll: UniformListScrollHandle::new(),
            face: None,
            _watch: watch,
        }
    }

    /// Offers other options, each written in its own typeface.
    pub fn offer(&mut self, options: Rc<[SharedString]>, face: Option<Face>) {
        (self.options, self.face) = (options, face);
    }

    /// What is in the box now, even if it was typed without Enter.
    pub fn value(&self, cx: &gpui::App) -> SharedString {
        let text = self.field.read(cx).text().trim();
        let known = self.find(text).map(|i| self.options[i].clone());
        known.unwrap_or_else(|| if self.free { text.to_string().into() } else { self.value.clone() })
    }

    /// Shows another value, unless the user is typing one.
    pub fn set(&mut self, value: SharedString, w: &Window, cx: &mut Context<Self>) {
        if self.value != value {
            self.value = value;
            if !self.focus_handle(cx).is_focused(w) {
                self.revert(cx);
            }
            cx.notify();
        }
    }

    /// Shows another value, whatever the user is doing in it.
    pub fn put(&mut self, value: SharedString, cx: &mut Context<Self>) {
        self.value = value;
        self.revert(cx);
        cx.notify();
    }

    fn revert(&mut self, cx: &mut Context<Self>) {
        let value = self.value.clone();
        self.field.update(cx, |f, cx| f.set(&value, cx));
    }

    /// The option that a text means. Some differ from others only in their capital letters.
    fn find(&self, text: &str) -> Option<usize> {
        let (text, mut all) = (text.trim(), self.options.iter());
        all.position(|o| **o == *text).or_else(|| self.options.iter().position(|o| o.eq_ignore_ascii_case(text)))
    }

    fn point_at(&mut self, i: Option<usize>, cx: &mut Context<Self>) {
        self.open = Some(i);
        if let Some(i) = i {
            self.scroll.scroll_to_item(i, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn unfold(&mut self, cx: &mut Context<Self>) {
        let now = self.find(&self.value);
        self.open = Some(now);
        self.scroll.scroll_to_item(now.unwrap_or(0), ScrollStrategy::Center);
        cx.notify();
    }

    fn take(&mut self, text: SharedString, cx: &mut Context<Self>) {
        self.open = None;
        let known = self.find(&text).map(|i| self.options[i].clone());
        let typed = Some(text).filter(|t| self.free && !t.trim().is_empty());
        if let Some(v) = known.or(typed) {
            self.value = v.clone();
            cx.emit(Picked(v));
        }
        self.revert(cx);
        cx.notify();
    }

    fn on_typed(&mut self, field: &Entity<Field>, e: &Typed, _: &mut Window, cx: &mut Context<Self>) {
        match e {
            Typed::Changed(more) => {
                let text = field.read(cx).text().to_string();
                let same = |o: &SharedString| o.starts_with(&text);
                let begins = |o: &SharedString| o.get(..text.len()).is_some_and(|b| b.eq_ignore_ascii_case(&text));
                let fits = self.options.iter().position(same).or_else(|| self.options.iter().position(begins));
                let fits = fits.filter(|_| !text.is_empty());
                // Of numbers, what was typed is a value of its own.
                let number = text.trim().parse::<f32>().is_ok();
                if let (Some(i), true) = (fits, *more && !number) {
                    let rest = self.options[i].get(text.len()..).unwrap_or_default();
                    field.update(cx, |f, cx| f.complete(&format!("{text}{rest}"), cx));
                }
                if self.open.is_some() {
                    self.point_at(fits, cx);
                }
                // What shows the value elsewhere follows each letter.
                cx.notify();
            }
            Typed::Step(down) => {
                let Some(now) = self.open else { return self.unfold(cx) };
                let last = self.options.len().saturating_sub(1);
                let next = match (now, down) {
                    (None, _) => 0,
                    (Some(i), true) => (i + 1).min(last),
                    (Some(i), false) => i.saturating_sub(1),
                };
                if let Some(o) = self.options.get(next).cloned() {
                    self.point_at(Some(next), cx);
                    field.update(cx, |f, cx| f.set(&o, cx));
                }
            }
            Typed::Enter(_) => {
                let closed = self.open.is_none();
                let text = field.read(cx).text().to_string();
                self.take(text.into(), cx);
                if closed {
                    cx.emit(Confirmed);
                }
            }
            Typed::Left => {
                let text: SharedString = field.read(cx).text().to_string().into();
                if self.leaving == Leaving::Keeps && text != self.value {
                    return self.take(text, cx);
                }
                self.open = None;
                self.revert(cx);
                cx.notify();
            }
        }
    }

    fn list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let (options, face, at) = (self.options.clone(), self.face.clone(), self.open.flatten());
        let (me, name) = (cx.weak_entity(), self.field.read(cx).text().to_string());
        let rows = options.len();
        let list = uniform_list("options", rows, move |seen, _, _| {
            let row = |i: usize| {
                let (option, me) = (options[i].clone(), me.clone());
                let on = at == Some(i) || (at.is_none() && *option == *name);
                div()
                    .id(i)
                    .role(Role::ListBoxOption)
                    .aria_label(option.clone())
                    .aria_selected(on)
                    .debug_selector(|| format!("option {option}"))
                    .w_full()
                    .h(px(ROW))
                    .px(px(10.0))
                    .rounded(px(11.0))
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .when(on, |d| d.bg(t.chosen))
                    .when(!on, |d| d.hover(|s| s.bg(t.hover)))
                    .when_some(face.as_ref().and_then(|f| f(&option)), |d, f| d.font_family(f).text_size(px(15.0)))
                    .on_mouse_down(MouseButton::Left, |_, w, cx| {
                        w.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click({
                        let option = option.clone();
                        move |_, _, cx| drop(me.update(cx, |c, cx| c.take(option.clone(), cx)))
                    })
                    .child(option)
            };
            seen.map(row).collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .w_full()
        .h(px(ROW * rows.min(12) as f32));
        let wide = if self.face.is_some() { 280.0 } else { 100.0 };
        let card = div()
            .id("list")
            .role(Role::ListBox)
            .occlude()
            .min_w(px(wide))
            .p(px(7.0))
            .rounded(px(20.0))
            .bg(t.surface)
            .shadow(floating())
            .on_mouse_down_out(cx.listener(|c, _, _, cx| {
                c.open = None;
                cx.notify();
            }))
            .child(list);
        let place = anchored().snap_to_window_with_margin(px(8.0));
        div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(34.0))
            .child(deferred(place.child(appear("list", From::Above, card))).with_priority(3))
    }
}

impl Render for Combo {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let open = self.open.is_some();
        let list: SharedString = format!("{} list", self.field.read(cx).name()).into();
        boxed(self.focus_handle(cx).is_focused(w))
            .relative()
            .pr(px(4.0))
            .on_action(cx.listener(|c, Do(act): &Do, _, cx| {
                // Escape first closes the list, and only then what the box is in.
                if *act == Act::Escape && c.open.is_some() {
                    c.open = None;
                    c.revert(cx);
                    cx.notify();
                } else {
                    cx.propagate();
                }
            }))
            .when(!self.free, |d| {
                d.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|c, _, _, cx| {
                        if c.open.is_none() {
                            c.unfold(cx);
                        }
                    }),
                )
            })
            .child(self.field.clone())
            .child(
                div()
                    .id("unfold")
                    .debug_selector(|| list.to_string())
                    .relative()
                    .size(px(22.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .hover(|s| s.bg(t.hover))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |c, _, w, cx| {
                            w.prevent_default();
                            cx.stop_propagation();
                            w.focus(&c.focus_handle(cx), cx);
                            // The list has closed itself already, as this is outside of it.
                            if !open {
                                c.unfold(cx);
                            }
                        }),
                    )
                    .child(icon("caret-down", 12.0, t.quiet))
                    .child(listing(list.clone(), Does::Nothing)),
            )
            .when(open, |d| d.child(self.list(cx)))
    }
}
