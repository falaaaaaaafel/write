//! The few kinds of controls that the window is made of.
use crate::{
    act::{Act, Do, Drop, key_name},
    assets::has_icon,
    field::Field,
    home::{Spots, spotted},
    keytips::{Does, listing},
    motion::{SPRING, Slide},
    size::{px, usual},
    theme::{between, floating, knob, raised, theme, tile_ground},
};
use gpui::{
    AnimationExt, AnyElement, App, AppContext, Bounds, BoxShadow, Context, Corners, Div, ElementId, Entity, Focusable,
    FontWeight, Global, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    Pixels, Render, Role, ScrollDelta, ScrollEvent, ScrollHandle, SharedString, SpringAnimation, Stateful,
    StyleRefinement, Svg, Task, Toggled, Window, canvas, div, fill, point, prelude::*, size, svg,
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
                .child(div().max_w(px(360.)).child(self.text.clone()))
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

/// Tells what is at a place, and what to press for it.
pub fn told(d: Stateful<Div>, text: SharedString, key: &'static str) -> Stateful<Div> {
    d.tooltip(move |_, cx| cx.new(|_| Tip { text: text.clone(), key: Some(key.into()), drop: px(14.) }).into())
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
    press_told(id, name.clone(), name, act, on)
}

/// The same with a tip that says more than its name.
pub fn press_told(
    id: impl Into<ElementId>,
    name: SharedString,
    tip: SharedString,
    act: Act,
    on: bool,
) -> Stateful<Div> {
    let key = key_name(&act);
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
pub fn opener(image: &'static str, tone: Hsla, of: Drop, spots: &Spots, open: bool) -> Div {
    let (t, name) = (theme(), of.name());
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

/// Three small buttons are as high together as a group is.
pub fn stack() -> Div {
    div().flex().flex_col().justify_center().gap(px(1.))
}

/// One of those three.
pub fn low(image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    small(image, tone, name, act, on).h(px(24.)).gap(px(7.)).pl(px(6.)).pr(px(9.))
}

/// One of them that opens a list.
pub fn low_opener(image: &'static str, tone: Hsla, of: Drop, on: bool, spots: &Spots, open: bool) -> Div {
    let t = theme();
    let button = low(image, tone, of.name(), Act::Drop(of), on).aria_expanded(open);
    spotted(button.child(icon("caret-down", 9., t.quiet)).when(open, |d| d.bg(t.chosen)), of, spots)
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
    mark_of(30., image, tone, name, act, on)
}

/// The same in another size.
pub fn mark_of(side: f32, image: &'static str, tone: Hsla, name: &'static str, act: Act, on: bool) -> Stateful<Div> {
    let t = theme();
    press(name, name, act, true)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .flex()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded_full()
        .when(on, |d| d.bg(t.chosen))
        .when(!on, |d| d.hover(|s| s.bg(t.hover)))
        .active(move |s| give(s, side))
        .child(icon(image, 18., if on { t.accent } else { tone }))
}

/// A button like those in a row of the ribbon, for a dialog, which says itself what it does.
pub fn mark_box(image: &'static str, name: &'static str, on: bool) -> Stateful<Div> {
    let t = theme();
    div()
        .id(name)
        .role(Role::Button)
        .aria_label(name)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .debug_selector(|| name.to_string())
        .tab_index(0)
        .size(px(30.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(gpui::transparent_black())
        .when(on, |d| d.bg(t.chosen))
        .when(!on, |d| d.hover(|s| s.bg(t.hover)))
        .focus_visible(|s| s.border_color(t.accent))
        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
        .child(icon(image, 18., if on { t.accent } else { t.text }))
}

/// The narrow button that opens a list.
pub fn unfolder(of: Drop, open: bool) -> Stateful<Div> {
    let (t, name) = (theme(), of.name());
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
pub fn split(of: Drop, main: Stateful<Div>, spots: &Spots, open: bool) -> Div {
    spotted(div().flex().child(main).child(unfolder(of, open)), of, spots)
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

/// A box to type any text in.
pub fn text_box(field: &Entity<Field>, w: &Window, cx: &App) -> Div {
    let inside = div().flex_1().min_w_0().child(field.clone());
    framed(field.focus_handle(cx).is_focused(w)).child(inside)
}

/// One for the words to look for in a list.
pub fn search_box(field: &Entity<Field>, w: &Window, cx: &App) -> Div {
    let inside = div().flex_1().min_w_0().child(field.clone());
    let sign = icon("magnifying-glass", 14., theme().quiet);
    framed(field.focus_handle(cx).is_focused(w)).gap(px(8.)).child(sign).child(inside)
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
        .bg(gpui::white())
        .shadow(knob())
        .flex()
        .items_center()
        .justify_center()
        .when(on.is_none(), |d| d.child(icon("minus", 10., t.main)))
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
pub fn line(name: impl Into<SharedString>, control: impl IntoElement) -> Div {
    div()
        .min_h(px(44.))
        .pl(px(14.))
        .pr(px(7.))
        .py(px(6.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(div().flex_none().child(name.into()))
        .child(control)
}

/// A line of a dialog on which one of a few things is chosen. Of a name that begins with a number, only that is written.
pub fn one_of<F: 'static, T: Copy + 'static>(
    name: &'static str,
    all: &'static [(&'static str, T)],
    on: Option<usize>,
    take: fn(&mut F, T, &mut Context<F>),
    w: &mut Window,
    cx: &mut Context<F>,
) -> Div {
    let choices = all.iter().enumerate().map(|(i, (name, what))| {
        radio(name, on == Some(i))
            .h(px(26.))
            .px(px(11.))
            .on_click(cx.listener(move |f, _, _, cx| take(f, *what, cx)))
            .child(name.split(' ').next().filter(|n| n.parse::<u8>().is_ok()).unwrap_or(name))
    });
    let choices = segments(name, on, choices.collect(), w, cx).role(Role::RadioGroup);
    line(name, choices.aria_label(name))
}

/// Two short lines next to each other on a card.
pub fn pair(a: impl IntoElement, b: impl IntoElement) -> Div {
    let half = || div().flex_1().min_w_0();
    div().flex().child(half().child(a)).child(div().w(px(1.)).flex_none().bg(theme().line)).child(half().child(b))
}

/// Something that may be wider than its place, and scrolls sideways.
#[derive(Clone, Default)]
pub struct Strip {
    pub at: ScrollHandle,
    /// Whether there is more of it to the left and to the right.
    more: Rc<Cell<[bool; 2]>>,
    /// The part that is to be in sight, with the room that there was for it.
    kept: Rc<Cell<(usize, Pixels, Pixels)>>,
}

impl Strip {
    pub fn by(&self, by: Pixels) {
        let to = (self.at.offset().x + by).clamp(-self.at.max_offset().x, px(0.));
        self.at.set_offset(point(to, px(0.)));
    }

    /// Scrolls so far that a place on it is in sight, with some room beside it.
    pub fn bring(&self, at: Bounds<Pixels>) {
        let (view, room) = (self.at.bounds(), px(40.));
        self.by((view.right() - room - at.right()).min(px(0.)) + (view.left() + room - at.left()).max(px(0.)));
    }

    /// Puts `what` in it, with buttons for the parts that do not fit. They have these names, and so much
    /// air above and below. The child with the number `keep` stays in sight when another one comes or the
    /// room changes.
    pub fn show(&self, what: Stateful<Div>, names: [&'static str; 2], air: (f32, f32), keep: Option<usize>) -> Div {
        // Whether there is more of it is known only once everything has its place.
        let me = self.clone();
        let look = move |_, w: &mut Window, cx: &mut App| {
            let (was, most) = (me.at.offset().x, me.at.max_offset().x);
            if let Some((i, place)) = keep.and_then(|i| Some((i, me.at.bounds_for_item(i)?))) {
                let now = (i, me.at.bounds().size.width, most);
                if me.kept.replace(now) != now {
                    me.bring(place + me.at.offset());
                }
            }
            let at = me.at.offset().x;
            let more = [at < px(-0.5), at > px(0.5) - most];
            if me.more.replace(more) != more || at != was {
                w.defer(cx, |w, _| w.refresh());
            }
        };
        let [left, right] = self.more.get();
        div()
            .relative()
            .child(what.overflow_x_scroll().track_scroll(&self.at))
            .child(canvas(look, |_, _, _, _| ()).absolute().size_0())
            .when(left, |d| d.child(self.further(names[0], false, air)))
            .when(right, |d| d.child(self.further(names[1], true, air)))
    }

    /// The button that scrolls to a part that does not fit.
    fn further(&self, name: &'static str, right: bool, air: (f32, f32)) -> Div {
        let (t, me) = (theme(), self.clone());
        let button = island(15.)
            .id(name)
            .role(Role::Button)
            .aria_label(name)
            .debug_selector(|| name.into())
            .size(px(30.))
            .bg(t.surface)
            .shadow(floating())
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(t.sheet))
            .on_mouse_down(MouseButton::Left, |_, w, cx| {
                w.prevent_default();
                cx.stop_propagation();
            })
            .on_click(move |_, w, _| {
                let far = me.at.bounds().size.width * 0.7;
                me.by(if right { -far } else { far });
                w.refresh();
            })
            .child(icon(if right { "caret-right" } else { "caret-left" }, 14., t.quiet));
        div()
            .absolute()
            .top(px(air.0))
            .bottom(px(air.1))
            .map(|d| if right { d.right(px(6.)) } else { d.left(px(6.)) })
            .flex()
            .items_center()
            .child(tipped(button, name.into()))
    }
}

/// One of the choices of which one holds.
pub fn radio(name: &'static str, on: bool) -> Stateful<Div> {
    choice(name, on).when(!on, |d| d.hover(|s| s.bg(theme().hover)))
}

/// The same for one that has a ground of its own, and so its own way to answer the mouse.
pub fn choice(name: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let name = name.into();
    div()
        .id(name.clone())
        .role(Role::RadioButton)
        .aria_label(name.clone())
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .debug_selector(|| name.to_string())
        .tab_index(0)
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
}

/// One of these with a picture above its name.
pub fn radio_tile(name: &'static str, on: bool, picture: impl IntoElement) -> Stateful<Div> {
    let t = theme();
    radio(name, on)
        .flex_1()
        .flex_col()
        .rounded(px(12.0))
        .border_1()
        .border_color(if on { t.chosen_edge } else { gpui::transparent_black() })
        .when(on, |d| d.bg(t.chosen))
        .focus_visible(|s| s.border_color(t.accent))
        .child(picture)
        .child(div().text_size(px(12.0)).line_height(px(16.0)).child(name))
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
            let to = [usual(p.left() - b.left()), usual(p.size.width)];
            let ([x, wide], more) = slide.update(cx, |s, _| s.at(i, to, time, still));
            if more {
                w.request_animation_frame();
            }
            let place = Bounds::new(point(b.left() + px(x), p.top()), size(px(wide), p.size.height));
            let round = Corners::all(p.size.height / 2.0);
            w.paint_drop_shadows(place, round, &crate::theme::knob());
            w.paint_quad(fill(place, theme().thumb).corner_radii(round));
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
        // Measured before anything is drawn, so that the thumb is never a frame late. Where this can be
        // scrolled, the thumb must not reach beyond the choices, or there would seem to be more of them.
        .child(thumb.absolute().inset(px(2.)))
        .children(parts)
}

/// A button that does something, or that cannot do it now.
pub fn button_if(
    can: bool,
    b: Stateful<Div>,
    does: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    if can { b.on_click(does) } else { b.opacity(0.45).aria_description("Not available now") }
}

/// A button with a word on it. The main one is what most people want.
pub fn button(name: impl Into<SharedString>, main: bool) -> Stateful<Div> {
    let (t, name) = (theme(), name.into());
    div()
        .id(name.clone())
        .role(Role::Button)
        .aria_label(name.clone())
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
            true => d.bg(t.main).text_color(t.on_accent).hover(|s| s.bg(t.main_hover)),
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

/// What something that is pulled would be, next to it.
pub fn chip(text: String) -> Div {
    let t = theme();
    div()
        .debug_selector(|| "size".into())
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(9.0))
        .bg(t.chip)
        .text_color(t.on_chip)
        .text_size(px(12.0))
        .line_height(px(16.0))
        .whitespace_nowrap()
        .child(text)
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
    grouped(name, None, content)
}

/// The same with a small button in its corner, which opens the dialog for all of it.
pub fn group_with(name: &'static str, dialog: (&'static str, Act), content: impl IntoElement) -> Stateful<Div> {
    grouped(name, Some(dialog), content)
}

fn grouped(name: &'static str, dialog: Option<(&'static str, Act)>, content: impl IntoElement) -> Stateful<Div> {
    let t = theme();
    let dialog = dialog.map(|(name, act)| {
        press(name, name, act, true)
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .hover(|s| s.bg(t.hover))
            .active(|s| give(s, 24.))
            .child(icon("arrow-down-right", 12., t.quiet))
    });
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
        .children(dialog.map(|d| div().absolute().right(px(7.)).bottom(px(2.)).child(d)))
}

#[derive(Default)]
struct Grip {
    /// Where on the thumb it is held, while it is.
    held: Option<Pixels>,
}

/// How far a list is scrolled, how much of it shows, and how long it is.
#[derive(Default)]
pub struct Roll {
    pub at: f32,
    pub view: f32,
    pub total: f32,
}

impl Roll {
    pub fn to(&mut self, y: f32) {
        self.at = y.clamp(0.0, (self.total - self.view).max(0.0));
    }

    pub fn by(&mut self, e: &ScrollEvent) {
        let by = match e.delta {
            ScrollDelta::Pixels(d) => usual(d.y),
            ScrollDelta::Lines(d) => d.y * 40.0,
        };
        self.to(self.at - by);
    }

    /// Takes a new length.
    pub fn set(&mut self, total: f32) {
        self.total = total;
        self.to(self.at);
    }

    /// Scrolls no further than needed to show this part whole.
    pub fn reveal(&mut self, top: f32, bottom: f32) {
        self.to(self.at.max(bottom - self.view).min(top));
    }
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
            let track = usual(b.size.height) - 8.0;
            let long = (track * view / total).max(36.0).min(track);
            let top = 4.0 + (track - long) * (at / (total - view)).clamp(0.0, 1.0);
            let over = b.contains(&w.mouse_position()) || held;
            let wide = if over { 8.0 } else { 5.0 };
            let left = b.right() - px(wide + 3.0);
            let thumb = Bounds::new(point(left, b.top() + px(top)), size(px(wide), px(long)));
            let ink = theme().text.opacity(if held {
                0.6
            } else if over {
                0.45
            } else {
                0.25
            });
            w.paint_quad(fill(thumb, ink).corner_radii(px(wide / 2.0)));

            let place = move |y: Pixels, hold: Pixels| {
                usual(y - b.top() - hold - px(4.0)) / (track - long).max(1.0) * (total - view)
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
                    let round = px(9.0);
                    let (left, long) = (b.left() + round, b.size.width - round * 2.0);
                    let y = b.center().y;
                    let line = Bounds::new(point(left, y - px(2.0)), size(long, px(4.0)));
                    w.paint_quad(fill(line, t.press).corner_radii(px(2.0)));
                    let done = Bounds::new(line.origin, size(long * at, px(4.0)));
                    w.paint_quad(fill(done, t.chosen_edge).corner_radii(px(2.0)));
                    let knob = Bounds::centered_at(point(left + long * at, y), size(round * 2.0, round * 2.0));
                    w.paint_drop_shadows(knob, Corners::all(round), &crate::theme::knob());
                    w.paint_quad(fill(knob, gpui::white()).corner_radii(round));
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
