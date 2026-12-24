//! The few kinds of controls that the window is made of.
use crate::{
    act::{Act, Do, key_name},
    theme::{floating, theme},
};
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Div, ElementId, FontWeight, Hsla, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render, Role, SharedString, Stateful, Svg,
    Toggled, Window, canvas, div, fill, point, prelude::*, px, size, svg,
};
use std::{cell::Cell, rc::Rc};

pub fn icon(name: &'static str, size: f32, color: Hsla) -> Svg {
    svg().path(format!("{name}.svg")).size(px(size)).flex_none().text_color(color)
}

struct Tip {
    text: SharedString,
    key: Option<SharedString>,
    /// How far below the pointer it starts.
    drop: Pixels,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        div().pt(self.drop).child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(8.))
                .bg(t.surface)
                .shadow(floating())
                .font_family("Figtree")
                .text_size(px(12.))
                .text_color(t.text)
                .child(self.text.clone())
                .children(self.key.clone().map(|k| div().text_color(t.faint).child(k))),
        )
    }
}

/// Something to press. It says what it is to everyone: by its name, its tip and its key. While `on`
/// is not set, there is nothing for it to do.
pub fn press(id: impl Into<ElementId>, name: impl Into<SharedString>, act: Act, on: bool) -> Stateful<Div> {
    let (name, key) = (name.into(), key_name(&act));
    let tip = (name.clone(), key.clone());
    // The lower edge, so that the tip never covers what it is about.
    let (foot, below) = (Rc::new(Cell::new(px(0.))), px(8.));
    let seen = foot.clone();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .relative()
        .when_some(key, |d, k| d.aria_keyshortcuts(k))
        .border_1()
        .border_color(gpui::transparent_black())
        // Pressing a button must not take the caret away from the text.
        .on_mouse_down(MouseButton::Left, |_, w, cx| {
            w.prevent_default();
            cx.stop_propagation();
        })
        .when(!on, |d| d.opacity(0.38).aria_description("Not available now"))
        .when(on, |d| {
            d.tab_index(0)
                .focus_visible(|s| s.border_color(theme().accent))
                .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(act.clone())), cx))
        })
        .tooltip(move |w, cx| {
            let drop = (foot.get() - w.mouse_position().y + below).max(px(14.));
            cx.new(|_| Tip { text: tip.0.clone(), key: tip.1.clone(), drop }).into()
        })
        .child(canvas(move |b, _, _| seen.set(b.bottom()), |_, _, _, _| ()).absolute().inset_0())
}

/// A large button: a picture above its name.
pub fn big(image: &'static str, tone: Hsla, name: &'static str, act: Act) -> Stateful<Div> {
    face(image, tone, name, act).hover(|s| s.bg(theme().hover))
}

/// A small button: a picture next to its name.
pub fn small(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    press(name, name, act, on)
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(28.))
        .pl(px(7.))
        .pr(px(10.))
        .rounded(px(8.))
        .when(on, |d| d.hover(|s| s.bg(theme().hover)).active(|s| s.bg(theme().press)))
        .child(icon(image, 18., tone))
        .child(name)
}

/// A button that is only a picture.
pub fn bare(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    press(name, name, act, on)
        .flex()
        .items_center()
        .justify_center()
        .size(px(34.))
        .rounded(px(9.))
        .when(on, |d| d.hover(|s| s.bg(theme().hover)).active(|s| s.bg(theme().press)))
        .child(icon(image, 20., tone))
}

/// A large button that stays down while what it stands for is on.
pub fn toggle(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    let t = theme();
    face(image, tone, name, act)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .when(on, |d| d.bg(t.chosen).border_color(t.chosen_edge))
        .when(!on, |d| d.hover(|s| s.bg(t.hover)))
}

fn face(image: &'static str, tone: Hsla, name: &'static str, act: Act) -> Stateful<Div> {
    press(name, name, act, true)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .h(px(74.))
        .min_w(px(62.))
        .px(px(10.))
        .rounded(px(10.))
        .active(|s| s.bg(theme().press))
        .child(icon(image, 30., tone))
        .child(name)
}

/// Commands that belong together, with their name below.
pub fn group(name: &'static str, last: bool, content: impl IntoElement) -> Div {
    let t = theme();
    div()
        .flex()
        .items_center()
        .child(
            div()
                .id(name)
                .role(Role::Group)
                .aria_label(name)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .pt(px(8.))
                .pb(px(6.))
                .px(px(10.))
                .child(div().flex().items_center().gap(px(3.)).h(px(74.)).child(content))
                .child(div().text_size(px(11.)).line_height(px(14.)).text_color(t.faint).child(name)),
        )
        .when(!last, |d| d.child(div().w(px(1.)).h(px(82.)).bg(t.line)))
}

#[derive(Default)]
struct Grip {
    /// Where on the thumb it is held, while it is.
    held: Option<Pixels>,
}

/// A scroll bar on the right edge of its parent.
pub fn scroll_bar(
    id: &'static str,
    view: f32,
    total: f32,
    at: f32,
    set: impl Fn(f32, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if total <= view + 0.5 || view <= 0.0 {
        return div().into_any_element();
    }
    let grip = window.use_keyed_state(id, cx, |_, _| Grip::default());
    let set = Rc::new(set);
    let held = grip.read(cx).held.is_some();
    let bar = canvas(
        |_, _, _| (),
        move |b, (), w, _| {
            let track = f32::from(b.size.height) - 8.0;
            let long = (track * view / total).max(36.0).min(track);
            let top = 4.0 + (track - long) * (at / (total - view)).clamp(0.0, 1.0);
            let over = b.contains(&w.mouse_position()) || held;
            let wide = if over { 8.0 } else { 5.0 };
            let left = b.right() - px(wide + 3.0);
            let thumb = Bounds::new(point(left, b.top() + px(top)), size(px(wide), px(long)));
            let ink = theme().shade.opacity(if held {
                0.6
            } else if over {
                0.45
            } else {
                0.25
            });
            w.paint_quad(fill(thumb, ink).corner_radii(px(wide / 2.0)));

            let place = move |y: Pixels, hold: Pixels| {
                f32::from(y - b.top() - hold - px(4.0)) / (track - long).max(1.0) * (total - view)
            };
            let (g, s) = (grip.clone(), set.clone());
            w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
                if !phase.bubble() || !b.contains(&e.position) || e.button != MouseButton::Left {
                    return;
                }
                w.prevent_default();
                cx.stop_propagation();
                let on = thumb.top() <= e.position.y && e.position.y <= thumb.bottom();
                let hold = if on { e.position.y - thumb.top() } else { px(long / 2.0) };
                g.update(cx, |g, _| g.held = Some(hold));
                s(place(e.position.y, hold).clamp(0.0, total - view), w, cx);
            });
            let (g, s) = (grip.clone(), set.clone());
            w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                if let (true, Some(hold)) = (phase.bubble(), g.read(cx).held) {
                    s(place(e.position.y, hold).clamp(0.0, total - view), w, cx);
                    cx.stop_propagation();
                } else if phase.bubble() && b.contains(&e.position) != over {
                    w.refresh();
                }
            });
            let g = grip.clone();
            w.on_mouse_event(move |_: &MouseUpEvent, phase, w, cx| {
                if phase.bubble() && g.read(cx).held.is_some() {
                    g.update(cx, |g, _| g.held = None);
                    w.refresh();
                }
            });
        },
    );
    div().absolute().top_0().bottom_0().right_0().w(px(14.)).child(bar.size_full()).into_any_element()
}

/// The slider for zooming: 100% is in the middle, and steps grow with the scale.
pub fn zoom_slider(scale: f32, least: f32, most: f32, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let grip = window.use_keyed_state("zoom-grip", cx, |_, _| Grip::default());
    let part = |s: f32| {
        if s < 1.0 { (s / least).ln() / (1.0 / least).ln() * 0.5 } else { 0.5 + s.ln() / most.ln() * 0.5 }
    };
    let scale_at = move |p: f32| {
        let p = p.clamp(0.0, 1.0);
        let s = if p < 0.5 { least * (1.0 / least).powf(p * 2.0) } else { most.powf(p * 2.0 - 1.0) };
        // The middle holds on a little, so that 100% is easy to find.
        if (p - 0.5).abs() < 0.03 { 1.0 } else { (s * 100.0).round() / 100.0 }
    };
    let go = move |s: f32, w: &mut Window, cx: &mut App| {
        w.dispatch_action(Box::new(Do(Act::Zoom(crate::spread::Zoom::Free(s)))), cx)
    };
    let at = part(scale).clamp(0.0, 1.0);
    div()
        .id("zoom-slider")
        .role(Role::Slider)
        .aria_label("Zoom")
        .aria_numeric_value(f64::from((scale * 100.0).round()))
        .aria_min_numeric_value(f64::from(least * 100.0))
        .aria_max_numeric_value(f64::from(most * 100.0))
        .w(px(122.))
        .h(px(20.))
        .child(
            canvas(
                |_, _, _| (),
                move |b, (), w, _| {
                    let t = theme();
                    let (left, long) = (b.left() + px(6.0), b.size.width - px(12.0));
                    let y = b.center().y;
                    let line = Bounds::new(point(left, y - px(1.5)), size(long, px(3.0)));
                    w.paint_quad(fill(line, t.edge).corner_radii(px(1.5)));
                    let done = Bounds::new(line.origin, size(long * at, px(3.0)));
                    w.paint_quad(fill(done, t.accent.opacity(0.55)).corner_radii(px(1.5)));
                    let middle = Bounds::new(point(left + long / 2.0 - px(0.5), y - px(4.0)), size(px(1.0), px(8.0)));
                    w.paint_quad(fill(middle, t.edge));
                    let knob = Bounds::centered_at(point(left + long * at, y), size(px(12.0), px(12.0)));
                    w.paint_quad(fill(knob, t.accent).corner_radii(px(6.0)));
                    let read = move |x: Pixels| scale_at(f32::from(x - left) / f32::from(long));
                    let g = grip.clone();
                    w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
                        if phase.bubble() && b.contains(&e.position) && e.button == MouseButton::Left {
                            w.prevent_default();
                            g.update(cx, |g, _| g.held = Some(px(0.0)));
                            go(read(e.position.x), w, cx);
                        }
                    });
                    let g = grip.clone();
                    w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                        if phase.bubble() && g.read(cx).held.is_some() {
                            go(read(e.position.x), w, cx);
                        }
                    });
                    let g = grip.clone();
                    w.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                        if phase.bubble() {
                            g.update(cx, |g, _| g.held = None);
                        }
                    });
                },
            )
            .size_full(),
        )
}

pub fn strong(d: Div) -> Div {
    d.font_weight(FontWeight::SEMIBOLD)
}
