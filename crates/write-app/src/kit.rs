//! The few kinds of controls that the window is made of.
use crate::{
    act::{Act, Do, Drop, key_name},
    assets::has_icon,
    home::{Spots, spotted},
    keytips::{Does, listing},
    motion::{SPRING, Slide},
    theme::{between, floating, knob, raised, theme, tile_ground},
};
use gpui::{
    AnimationExt, AnyElement, App, AppContext, Bounds, BoxShadow, Context, Corners, Div, ElementId, FontWeight, Global,
    Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render, Role,
    SharedString, SpringAnimation, Stateful, StyleRefinement, Svg, Task, Toggled, Window, canvas, div, fill, point,
    prelude::*, px, size, svg,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

/// The typeface of the window.
pub const FONT: &str = "Inter";

/// A caret that shows and hides for this long, and stops doing so after a while.
const BLINK: Duration = Duration::from_millis(530);
const BLINKS: u32 = 20;

#[derive(Default)]
pub struct Blink {
    /// Whether the caret shows at this moment.
    pub lit: bool,
    task: Option<Task<()>>,
}

impl Blink {
    /// Shows the caret and lets it begin to blink. `of` finds this in its owner.
    pub fn stir<T: 'static>(&mut self, of: fn(&mut T) -> &mut Blink, cx: &mut Context<T>) {
        self.lit = true;
        self.task = Some(cx.spawn(async move |me, cx| {
            for i in 1..=BLINKS {
                cx.background_executor().timer(BLINK).await;
                let done = me.update(cx, |t, cx| {
                    of(t).lit = i % 2 == 0;
                    cx.notify();
                });
                if done.is_err() {
                    return;
                }
            }
        }));
        cx.notify();
    }

    pub fn rest(&mut self) {
        *self = Blink::default();
    }
}

pub fn icon(name: &'static str, size: f32, color: Hsla) -> Svg {
    debug_assert!(has_icon(name), "there is no icon {name}");
    svg().path(format!("{name}.svg")).size(px(size)).flex_none().text_color(color)
}

/// Set while a menu is open. What it says matters more than any tip.
pub struct Hushed(pub bool);

impl Global for Hushed {}

struct Tip {
    text: SharedString,
    key: Option<SharedString>,
    /// How far below the pointer it starts.
    drop: Pixels,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        if cx.try_global::<Hushed>().is_some_and(|h| h.0) {
            return div();
        }
        div().pt(self.drop).child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(10.))
                .bg(t.surface)
                .shadow(floating())
                .font_family(FONT)
                .text_size(px(12.))
                .text_color(t.text)
                .child(self.text.clone())
                .children(self.key.clone().map(|k| div().text_color(t.faint).child(k))),
        )
    }
}

/// Shows the whole of a text that may be cut off.
pub fn tipped(d: Stateful<Div>, text: SharedString) -> Stateful<Div> {
    d.when(!text.is_empty(), |d| {
        d.tooltip(move |_, cx| cx.new(|_| Tip { text: text.clone(), key: None, drop: px(14.) }).into())
    })
}

/// Asks what has the focus where it is.
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = write, no_json)]
struct Where;

struct There(Option<Bounds<Pixels>>);

impl Global for There {}

/// Keeps where a control is, and lets it tell so when it has the focus.
pub fn placed(d: Stateful<Div>, place: &Rc<Cell<Bounds<Pixels>>>) -> Stateful<Div> {
    let (place, seen) = (place.clone(), place.clone());
    d.relative()
        .on_action(move |_: &Where, _, cx| cx.set_global(There(Some(place.get()))))
        .child(canvas(move |b, _, _| seen.set(b), |_, _, _, _| ()).absolute().inset_0())
}

/// Where the control is that has the focus, if it is one that tells.
pub fn place_of_focus(w: &mut Window, cx: &mut App) -> Option<Bounds<Pixels>> {
    cx.set_global(There(None));
    w.focused(cx)?.dispatch_action(&Where, w, cx);
    cx.global::<There>().0
}

/// Something to press. It says what it is to everyone: by its name, its tip and its key. While `on`
/// is not set, there is nothing for it to do.
pub fn press(id: impl Into<ElementId>, name: impl Into<SharedString>, act: Act, on: bool) -> Stateful<Div> {
    let name = name.into();
    let (tip, key) = (name.clone(), key_name(&act));
    // The lower edge, so that the tip never covers what it is about.
    let (place, below) = (Rc::new(Cell::new(Bounds::default())), px(8.));
    let selector = name.clone();
    let list = listing(name.clone(), if on { Does::Act(act.clone()) } else { Does::Nothing });
    let button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .debug_selector(|| selector.to_string())
        .when_some(key_name(&act), |d, k| d.aria_keyshortcuts(k))
        .border_1()
        .border_color(gpui::transparent_black())
        .child(list)
        // Pressing a button must not take the caret away from the text.
        .on_mouse_down(MouseButton::Left, |_, w, cx| {
            w.prevent_default();
            cx.stop_propagation();
        })
        .when(!on, |d| d.opacity(0.38).aria_description("Not available now"))
        .when(on, |d| {
            d.tab_index(0)
                .focus_visible(|s| s.border_color(theme().chosen_edge))
                .on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(act.clone())), cx))
        });
    let of = place.clone();
    placed(button, &place).tooltip(move |w, cx| {
        let drop = (of.get().bottom() - w.mouse_position().y + below).max(px(14.));
        cx.new(|_| Tip { text: tip.clone(), key: key.clone(), drop }).into()
    })
}

/// A large button: a picture above its name.
pub fn big(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    face(image, tone, name, act, on).child(name).when(on, |d| d.hover(|s| s.bg(theme().hover)))
}

/// A large button that opens a list.
pub fn opener(image: &'static str, tone: Hsla, name: &'static str, of: Drop, spots: &Spots, open: bool) -> Div {
    let t = theme();
    let label = div().flex().items_center().gap(px(4.)).child(name).child(icon("caret-down", 9., t.quiet));
    let button = face(image, tone, name, Act::Drop(of), true)
        .aria_expanded(open)
        .child(label)
        .when(open, |d| d.bg(t.chosen))
        .when(!open, |d| d.hover(|s| s.bg(t.hover)));
    spotted(button, of, spots)
}

/// A switch in the ribbon.
pub fn flag(name: &'static str, on: bool, act: Act) -> Stateful<Div> {
    let list = listing(name, Does::Act(act.clone()));
    switch(name, Some(on)).child(list).on_click(move |_, w, cx| w.dispatch_action(Box::new(Do(act.clone())), cx))
}

/// A small button: a picture next to its name.
pub fn small(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    press(name, name, act, on)
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(28.))
        .pl(px(8.))
        .pr(px(12.))
        .rounded_full()
        .when(on, |d| d.hover(|s| s.bg(theme().hover)).active(|s| s.bg(theme().press)))
        .child(icon(image, 18., tone))
        .child(name)
}

/// Makes a round button a little smaller while it is held down, around the same middle.
fn give(s: StyleRefinement, side: f32) -> StyleRefinement {
    s.bg(theme().press).size(px(side * 0.94)).m(px(side * 0.03))
}

/// A button that is only a picture.
pub fn bare(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    press(name, name, act, on)
        .flex()
        .items_center()
        .justify_center()
        .size(px(34.))
        .rounded_full()
        .when(on, |d| d.hover(|s| s.bg(theme().hover)).active(|s| give(s, 34.)))
        .child(icon(image, 20., tone))
}

/// A small button in a row, which stays down while what it stands for is on.
pub fn mark(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    let t = theme();
    press(name, name, act, true)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .flex()
        .items_center()
        .justify_center()
        .size(px(30.))
        .rounded_full()
        .when(on, |d| d.bg(t.chosen))
        .when(!on, |d| d.hover(|s| s.bg(t.hover)))
        .active(|s| give(s, 30.))
        .child(icon(image, 18., if on { t.accent } else { tone }))
}

/// The narrow button that opens a list.
pub fn unfolder(name: &'static str, of: Drop, open: bool) -> Stateful<Div> {
    let t = theme();
    press(name, name, Act::Drop(of), true)
        .aria_expanded(open)
        .flex()
        .items_center()
        .justify_center()
        .w(px(16.))
        .h(px(30.))
        .rounded_full()
        .when(open, |d| d.bg(t.chosen))
        .hover(|s| s.bg(t.hover))
        .child(icon("caret-down", 10., t.quiet))
}

/// A button with a narrow one next to it that opens a list.
pub fn split(of: Drop, main: Stateful<Div>, name: &'static str, spots: &Spots, open: bool) -> Div {
    spotted(div().flex().child(main).child(unfolder(name, of, open)), of, spots)
}

/// The frame of a box that shows a value next to a sign that tells what the box does.
pub fn boxed(focused: bool) -> Div {
    let t = theme();
    div()
        .flex()
        .items_center()
        .h(px(30.))
        .pl(px(12.))
        .pr(px(12.))
        .rounded_full()
        .bg(t.fill)
        .border_1()
        .border_color(if focused { t.chosen_edge } else { gpui::transparent_black() })
}

/// The frame of a box for any text. As it may be empty, it needs a line around it to be seen.
pub fn framed(focused: bool) -> Div {
    let t = theme();
    boxed(focused).bg(t.surface).border_color(if focused { t.chosen_edge } else { t.box_edge })
}

/// A button with a small sign, next to a box.
pub fn tiny(image: &'static str, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    let t = theme();
    press(name, name, act, on)
        .flex()
        .items_center()
        .justify_center()
        .size(px(30.))
        .flex_none()
        .rounded_full()
        .when(on, |d| d.hover(|s| s.bg(t.hover)).active(|s| give(s, 30.)))
        .child(icon(image, 13., t.quiet))
}

/// Something that is on or off, or neither when what it is about differs in it.
pub fn switch(name: &'static str, on: Option<bool>) -> Stateful<Div> {
    let t = theme();
    let place = match on {
        Some(true) => 1.0,
        Some(false) => 0.0,
        None => 0.5,
    };
    let knob = div()
        .absolute()
        .top(px(1.))
        .size(px(18.))
        .rounded_full()
        .bg(t.surface)
        .shadow(knob())
        .flex()
        .items_center()
        .justify_center()
        .when(on.is_none(), |d| d.child(icon("minus", 10., t.quiet)))
        .with_spring("knob", SpringAnimation::new(SPRING).to(place), |d, at| d.left(px(1. + 14. * at)));
    placed(div().id(name), &Rc::default())
        .role(Role::Switch)
        .aria_label(name)
        .aria_toggled(match on {
            Some(true) => Toggled::True,
            Some(false) => Toggled::False,
            None => Toggled::Mixed,
        })
        .debug_selector(|| name.to_string())
        .tab_index(0)
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(24.))
        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
        .border_1()
        .border_color(gpui::transparent_black())
        .rounded_full()
        .focus_visible(|s| s.border_color(t.chosen_edge))
        .child(
            div()
                .relative()
                .w(px(34.))
                .h(px(20.))
                .flex_none()
                .rounded_full()
                .bg(match on {
                    Some(true) => t.green,
                    Some(false) => t.box_edge,
                    None => between(t.box_edge, t.green, 0.5),
                })
                .child(knob),
        )
        .child(name)
}

/// A line on a card with a switch at its end, and below its name what that does.
pub fn switch_line(name: &'static str, meaning: &'static str, on: Option<bool>) -> Stateful<Div> {
    let t = theme();
    let told = (!meaning.is_empty()).then(|| {
        div().text_size(px(12.)).line_height(px(16.)).text_color(t.quiet).pl(px(1.)).pr(px(48.)).child(meaning)
    });
    div()
        .id((name, 1usize))
        .px(px(13.))
        .py(px(8.))
        .flex()
        .flex_col()
        .child(switch(name, on).flex_row_reverse().justify_between())
        .children(told)
}

/// Lines that belong together on a card, with what they are about above it.
pub fn card(title: Option<&'static str>, lines: Vec<AnyElement>) -> Div {
    let t = theme();
    let lines = lines.into_iter().enumerate().map(|(i, line)| {
        let above = (i > 0).then(|| div().h(px(1.)).ml(px(14.)).bg(t.line));
        div().children(above).child(line)
    });
    div()
        .flex()
        .flex_col()
        .children(title.map(|name| {
            div().px(px(14.)).pb(px(6.)).text_size(px(12.)).line_height(px(16.)).text_color(t.quiet).child(name)
        }))
        .child(div().rounded(px(16.)).bg(t.surface).overflow_hidden().children(lines))
}

/// A line on a card: a name, and at its end what can be set.
pub fn line(name: &'static str, control: impl IntoElement) -> Div {
    div()
        .min_h(px(44.))
        .pl(px(14.))
        .pr(px(7.))
        .py(px(6.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(div().flex_none().child(name))
        .child(control)
}

/// Two short lines next to each other on a card.
pub fn pair(a: impl IntoElement, b: impl IntoElement) -> Div {
    let half = || div().flex_1().min_w_0();
    div().flex().child(half().child(a)).child(div().w(px(1.)).flex_none().bg(theme().line)).child(half().child(b))
}

/// Choices of which one holds, next to each other, with a thumb that slides below that one.
pub fn segments(
    id: &'static str,
    on: Option<usize>,
    parts: Vec<Stateful<Div>>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let slide = window.use_keyed_state(id, cx, |_, _| Slide::default());
    let places = Rc::new(RefCell::new(vec![Bounds::default(); parts.len()]));
    let seen = places.clone();
    let thumb = canvas(
        |_, _, _| (),
        move |b, (), w, cx| {
            let Some((i, p)) = on.and_then(|i| Some((i, *seen.borrow().get(i)?))) else { return };
            let (time, still) = (cx.background_executor().now(), cx.reduce_motion());
            let to = [f32::from(p.left() - b.left()), f32::from(p.size.width)];
            let ([x, wide], more) = slide.update(cx, |s, _| s.at(i, to, time, still));
            if more {
                w.request_animation_frame();
            }
            let place = Bounds::new(point(b.left() + px(x), p.top()), size(px(wide), p.size.height));
            let round = Corners::all(p.size.height / 2.0);
            w.paint_drop_shadows(place, round, &crate::theme::knob());
            w.paint_quad(fill(place, theme().surface).corner_radii(round));
        },
    );
    let parts = parts.into_iter().enumerate().map(|(i, part)| {
        let places = places.clone();
        let see = canvas(move |b, _, _| places.borrow_mut()[i] = b, |_, _, _, _| ());
        part.relative()
            .flex_none()
            .rounded_full()
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(|s| s.border_color(theme().chosen_edge))
            .child(see.absolute().inset_0())
    });
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .p(px(2.))
        .rounded_full()
        .bg(theme().fill)
        // Measured before anything is drawn, so that the thumb is never a frame late.
        .child(thumb.absolute().inset_0())
        .children(parts)
}

/// A button with a word on it. The main one is what most people want.
pub fn button(name: &'static str, main: bool) -> Stateful<Div> {
    let t = theme();
    div()
        .id(name)
        .role(Role::Button)
        .aria_label(name)
        .debug_selector(|| name.to_string())
        .tab_index(0)
        .h(px(34.))
        .px(px(16.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        // A ring with some air around the button, so that it shows next to any colour.
        .focus(|s| {
            let ring = |wide, tone| BoxShadow::new(px(0.), px(0.), tone).spread_radius(px(wide));
            s.shadow(vec![ring(4., t.chosen_edge), ring(2., t.sheet)])
        })
        .map(|d| match main {
            true => d.bg(t.accent).text_color(t.on_accent).hover(|s| s.bg(t.accent_hover)),
            false => d.bg(t.fill).hover(|s| s.bg(t.press)),
        })
        .font_weight(FontWeight::SEMIBOLD)
        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
        .child(name)
}

/// A control below its name.
pub fn labelled(name: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(div().text_size(px(12.)).line_height(px(16.)).text_color(theme().quiet).truncate().child(name))
        .child(control)
}

/// A large button that stays down while what it stands for is on.
pub fn toggle(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    let t = theme();
    face(image, tone, name, act, true)
        .child(name)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .when(on, |d| d.bg(t.chosen))
        .when(!on, |d| d.hover(|s| s.bg(t.hover)))
}

/// A white sign on a tile in the colour of what it is about.
pub fn tile(image: &'static str, tone: Hsla, side: f32) -> Stateful<Div> {
    let sign = format!("{image}-fill");
    debug_assert!(has_icon(&sign), "there is no icon {sign}");
    div()
        .id("tile")
        .size(px(side))
        .flex_none()
        .rounded(px(side * 0.28))
        .bg(tile_ground(tone))
        .flex()
        .items_center()
        .justify_center()
        .child(svg().path(format!("{sign}.svg")).size(px(side * 0.62)).flex_none().text_color(theme().on_accent))
}

fn face(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    press(name, name, act, on)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(72.))
        .min_w(px(62.))
        .px(px(10.))
        .rounded(px(16.))
        .group(name)
        .when(on, |d| d.active(|s| s.bg(theme().press)))
        .child(tile(image, tone, 36.).when(on, |d| d.group_active(name, |s| s.size(px(34.)).m(px(1.)))))
}

/// A frosted surface that lies on the ground of the window.
pub fn island(round: f32) -> Div {
    let t = theme();
    div().bg(t.glass).border_1().border_color(t.glint).rounded(px(round)).shadow(raised())
}

/// The islands of a tab, next to each other.
pub fn shelf() -> Div {
    div().flex_none().min_w_full().flex().gap(px(7.))
}

/// Commands that belong together on an island, with their name below.
pub fn group(name: &'static str, content: impl IntoElement) -> Stateful<Div> {
    let t = theme();
    island(22.)
        .id(name)
        .role(Role::Group)
        .aria_label(name)
        .debug_selector(|| format!("{name} group"))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(3.))
        .pt(px(8.))
        .pb(px(6.))
        .px(px(8.))
        .child(div().w_full().flex().items_center().justify_center().gap(px(3.)).h(px(72.)).child(content))
        .child(div().text_size(px(11.)).line_height(px(14.)).text_color(t.quiet).child(name))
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
                    const KNOB: Pixels = px(18.0);
                    let (left, long) = (b.left() + KNOB / 2.0, b.size.width - KNOB);
                    let y = b.center().y;
                    let line = Bounds::new(point(left, y - px(2.0)), size(long, px(4.0)));
                    w.paint_quad(fill(line, t.press).corner_radii(px(2.0)));
                    let done = Bounds::new(line.origin, size(long * at, px(4.0)));
                    w.paint_quad(fill(done, t.chosen_edge).corner_radii(px(2.0)));
                    let knob = Bounds::centered_at(point(left + long * at, y), size(KNOB, KNOB));
                    w.paint_drop_shadows(knob, Corners::all(KNOB / 2.0), &crate::theme::knob());
                    w.paint_quad(fill(knob, t.surface).corner_radii(KNOB / 2.0));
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
