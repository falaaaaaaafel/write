//! The rulers above and beside the pages: the margins and columns of the page with the caret, and the
//! indents and tab stops of the paragraph there. All of it can be pulled with the mouse. Everything here is in the
//! dialogs for paragraphs and pages too, where it can be done with the keyboard.
use crate::{
    act::{Act, Do},
    amount::Measure,
    desk::Desk,
    files::paper,
    kit::{FONT, chip, press},
    paint::{stroke, trace},
    size::{px, ratio, usual},
    theme::{on_page, theme},
};
use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, Entity, Hitbox, HitboxBehavior, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Render, Role, SharedString, Subscription, TextAlign,
    TextRun, Window, canvas, div, fill, font, point, prelude::*, size,
};
use write_doc::format::{LineStyle, Tab, TabAlign};
use write_layout::object::Step;
use write_session::{Grip, Ruler, Side};

/// The room that each ruler takes from the pages: the one above them, and the one beside them.
pub(crate) const ROOM: (f32, f32) = (32.0, 28.0);
/// From where to where the band with the numbers goes in it.
const BAND: (f32, f32) = (4.0, 24.0);
/// How close the mouse must come to something to take hold of it.
const NEAR: f32 = 5.0;
/// How far a tab stop is pulled off the ruler before it goes.
const OFF: f32 = 18.0;

const KINDS: [(&str, TabAlign); 5] = [
    ("Left Tab", TabAlign::Left),
    ("Center Tab", TabAlign::Center),
    ("Right Tab", TabAlign::Right),
    ("Decimal Tab", TabAlign::Decimal),
    ("Bar Tab", TabAlign::Bar),
];

/// Something that is pulled along a ruler.
struct Drag {
    grip: Grip,
    /// It is a new tab stop, which nobody has yet.
    new: bool,
    down: Point<Pixels>,
    /// Where it goes, on the paper.
    to: f32,
    moved: bool,
    /// Away from the ruler, which takes a tab stop out.
    off: bool,
}

pub struct Rulers {
    desk: Entity<Desk>,
    drag: Option<Drag>,
    /// What a click on the ruler makes.
    kind: usize,
    _watch: Subscription,
}

impl Rulers {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let _watch = cx.observe(&desk, |_, _, cx| cx.notify());
        Rulers { desk, drag: None, kind: 0, _watch }
    }

    /// Another kind of tab stop for the next click.
    pub fn next_kind(&mut self, cx: &mut Context<Self>) {
        self.kind = (self.kind + 1) % KINDS.len();
        cx.notify();
    }

    /// Leaves what is being pulled where it was. It tells whether there was something.
    pub fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        self.drag.take().is_some()
    }

    /// The rulers as they are while something is pulled.
    fn now(&self, cx: &App) -> Option<Ruler> {
        let desk = self.desk.read(cx);
        let mut r = desk.session().borrow().ruler().filter(|r| r.page < desk.pages())?;
        if self.drag.as_ref().is_some_and(|d| d.new) {
            r.stops.push(Tab { at: 0.0, align: KINDS[self.kind].1, leader: None });
        }
        Some(r)
    }

    /// Where on the paper something is, or is pulled to.
    fn at(&self, r: &Ruler, grip: Grip) -> f32 {
        match &self.drag {
            Some(d) if d.moved && d.grip == grip => d.to,
            // The box below takes both along.
            Some(d) if d.moved && d.grip == Grip::Left && grip == Grip::Hanging => d.to,
            Some(d) if d.moved && d.grip == Grip::Left && grip == Grip::First => {
                r.at(Grip::First) + d.to - r.at(Grip::Left)
            }
            Some(d) if d.moved && d.grip == Grip::Hanging && grip == Grip::Left => d.to,
            _ => r.at(grip),
        }
    }

    // --- The mouse ------------------------------------------------------------------------------

    /// What is under the mouse on the ruler above the pages. `y` counts from the top of the ruler.
    fn above(&self, r: &Ruler, x: f32, y: f32, k: f32) -> Option<Grip> {
        let near = |grip, wide: f32| ((r.at(grip) - x) * k).abs() <= wide;
        let mid = (BAND.0 + BAND.1) / 2.0;
        let stop = (0..r.stops.len()).rev().find(|n| near(Grip::Stop(*n), NEAR));
        let (first, foot) = (y < mid - 2.0, y >= mid + 2.0);
        match () {
            _ if first && near(Grip::First, NEAR + 1.0) => Some(Grip::First),
            _ if y > BAND.1 && near(Grip::Left, NEAR + 1.0) => Some(Grip::Left),
            _ if foot && near(Grip::Hanging, NEAR + 1.0) => Some(Grip::Hanging),
            _ if foot && near(Grip::Right, NEAR + 1.0) => Some(Grip::Right),
            _ if stop.is_some() => stop.map(Grip::Stop),
            _ => {
                let margins = [Side::Left, Side::Right].map(Grip::Margin);
                let gaps = (0..r.gaps.len()).flat_map(|n| [false, true].map(|end| Grip::Gap(n, end)));
                margins.into_iter().chain(gaps).find(|g| near(*g, NEAR))
            }
        }
    }

    fn beside(r: &Ruler, y: f32, k: f32) -> Option<Grip> {
        [Side::Top, Side::Bottom].map(Grip::Margin).into_iter().find(|g| ((r.at(*g) - y) * k).abs() <= NEAR)
    }

    /// The place on the page under the mouse.
    fn paper(&self, r: &Ruler, p: Point<Pixels>, cx: &App) -> (f32, f32) {
        let desk = self.desk.read(cx);
        let (zero, k) = (desk.in_window(r.page, 0.0, 0.0), desk.factor());
        (f32::from(p.x - zero.x) / k, f32::from(p.y - zero.y) / k)
    }

    fn find(&self, down: bool, b: Bounds<Pixels>, p: Point<Pixels>, cx: &App) -> Option<(Ruler, Option<Grip>)> {
        let (r, k) = (self.now(cx)?, self.desk.read(cx).factor());
        let (x, y) = self.paper(&r, p, cx);
        let k = k / ratio();
        let grip = if down { Self::beside(&r, y, k) } else { self.above(&r, x, usual(p.y - b.top()), k) };
        Some((r, grip))
    }

    fn on_down(&mut self, down: bool, b: Bounds<Pixels>, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let Some((r, grip)) = self.find(down, b, e.position, cx) else { return };
        if let (Some(grip), 2..) = (grip, e.click_count) {
            self.drag = None;
            let act = match grip {
                Grip::Margin(_) => Act::PageSetup(0),
                Grip::Gap(..) => Act::MoreColumns,
                Grip::Stop(_) => Act::TabStops,
                _ => Act::Paragraph,
            };
            return w.dispatch_action(Box::new(Do(act)), cx);
        }
        let (x, _) = self.paper(&r, e.position, cx);
        let inside = (r.area.0..=r.area.1).contains(&x);
        let new = grip.is_none() && !down && inside;
        if let Some(grip) = grip.or_else(|| new.then_some(Grip::Stop(r.stops.len()))) {
            let to = if new { self.step(&r, grip, x, e.modifiers.alt, cx) } else { r.at(grip) };
            // A new tab stop is there at once, while anything else has to be pulled first.
            self.drag = Some(Drag { grip, new, down: e.position, to, moved: new, off: false });
        }
        cx.notify();
    }

    fn on_move(&mut self, down: bool, b: Bounds<Pixels>, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(d) = &self.drag else { return };
        if matches!(d.grip, Grip::Margin(Side::Top | Side::Bottom)) != down {
            return;
        }
        if e.pressed_button != Some(MouseButton::Left) {
            return self.on_up(cx);
        }
        let (grip, far) = (d.grip, e.position - d.down);
        let far = f32::from(if down { far.y } else { far.x }).abs();
        let Some(r) = self.now(cx) else { return };
        let (x, y) = self.paper(&r, e.position, cx);
        let to = self.step(&r, grip, if down { y } else { x }, e.modifiers.alt, cx);
        let away = e.position.y < b.top() - px(OFF) || e.position.y > b.bottom() + px(OFF);
        if let Some(d) = &mut self.drag {
            d.off = away && matches!(grip, Grip::Stop(_));
            d.moved |= far > 2.0 || d.off;
            d.to = to;
        }
        cx.notify();
    }

    fn on_up(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.drag.take() else { return };
        cx.notify();
        let stop = self.now(cx).and_then(|r| match d.grip {
            Grip::Stop(n) => Some((r.stops.get(n).map(|t| t.at), r.from(d.to))),
            _ => None,
        });
        let new = |at| Tab { at, align: KINDS[self.kind].1, leader: None };
        let desk = self.desk.clone();
        desk.update(cx, |desk, cx| match stop {
            _ if !d.moved => {}
            Some(_) if d.new && d.off => {}
            Some((_, at)) if d.new => drop(desk.edit(cx, |s| s.set_stop(None, Some(new(at))))),
            Some((Some(at), _)) if d.off => drop(desk.edit(cx, |s| s.set_stop(Some(at), None))),
            _ => drop(desk.edit(cx, |s| s.move_grip(d.grip, d.to))),
        });
    }

    /// The closest place on the paper that something may be pulled to. It goes in small steps, unless it
    /// is to go freely.
    fn step(&self, r: &Ruler, grip: Grip, to: f32, free: bool, cx: &App) -> f32 {
        let to = r.allowed(grip, to);
        // What the numbers of it count from.
        let zero = match grip {
            Grip::Margin(Side::Left | Side::Top) => 0.0,
            Grip::Margin(Side::Right) => r.paper.0,
            Grip::Margin(Side::Bottom) => r.paper.1,
            Grip::Right => r.place(r.area.1 - r.area.0),
            Grip::Gap(n, end) => r.at(Grip::Gap(n, !end)),
            _ => r.place(0.0),
        };
        if free {
            return to;
        }
        // The margin catches what comes near, wherever the steps are.
        let edge = if matches!(grip, Grip::Margin(_) | Grip::Gap(..)) { zero } else { r.place(r.area.1 - r.area.0) };
        if (edge - to).abs() * self.desk.read(cx).factor() < 3.0 {
            return r.allowed(grip, edge);
        }
        let step = fine(Measure::with(paper(cx)));
        r.allowed(grip, zero + ((to - zero) / step).round() * step)
    }

    fn listen(down: bool, b: Bounds<Pixels>, hit: &Hitbox, me: &Entity<Self>, w: &mut Window, cx: &App) {
        let at = w.mouse_position();
        if hit.is_hovered(w)
            && let Some((_, grip)) = me.read(cx).find(down, b, at, cx)
        {
            let style = match grip {
                Some(Grip::Margin(Side::Top | Side::Bottom)) => CursorStyle::ResizeRow,
                Some(Grip::Margin(_) | Grip::Gap(..)) => CursorStyle::ResizeColumn,
                _ => CursorStyle::Arrow,
            };
            w.set_cursor_style(style, hit);
        }
        let (rulers, on) = (me.clone(), hit.clone());
        w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
            if phase.bubble() && e.button == MouseButton::Left && on.is_hovered(w) {
                // The caret stays where it is.
                w.prevent_default();
                cx.stop_propagation();
                rulers.update(cx, |r, cx| r.on_down(down, b, e, w, cx));
            }
        });
        let (rulers, on) = (me.clone(), hit.clone());
        w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
            if phase.bubble() {
                rulers.update(cx, |r, cx| r.on_move(down, b, e, cx));
                if on.is_hovered(w) {
                    // It may be over something that looks another way.
                    w.refresh();
                }
            }
        });
        let rulers = me.clone();
        w.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() && e.button == MouseButton::Left {
                rulers.update(cx, |r, cx| r.on_up(cx));
            }
        });
    }

    // --- How it looks ---------------------------------------------------------------------------

    fn paint_above(&self, b: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
        let Some(r) = self.now(cx) else { return };
        let (at, k) = self.scale(&r, cx);
        let x = |v: f32| at.x + gpui::px(v * k);
        let (top, foot) = (b.top() + px(BAND.0), b.top() + px(BAND.1));
        let sides = [Side::Left, Side::Right].map(|s| x(self.at(&r, Grip::Margin(s))));
        let whole = Bounds::from_corners(point(x(0.0), top), point(x(r.paper.0), foot));
        let inside = Bounds::from_corners(point(sides[0], top), point(sides[1], foot));
        band(whole, inside, w);
        let gaps = match self.drag.as_ref().filter(|d| d.moved) {
            Some(d) => r.gaps_with(d.grip, d.to),
            None => r.gaps.clone(),
        };
        for (from, to) in gaps {
            w.paint_quad(fill(Bounds::from_corners(point(x(from), top), point(x(to), foot)), theme().press));
        }
        let zero = r.place(0.0);
        let measure = Measure::with(paper(cx));
        for (v, mark) in marks(-zero, r.paper.0 - zero, k / ratio(), measure) {
            // Counted from where the text begins, on either side.
            let v = if r.back { -v } else { v };
            let on = point(x(zero + v), whole.center().y);
            if on.x > whole.left() + px(3.0) && on.x < whole.right() - px(3.0) {
                scale_mark(on, mark, false, w, cx);
            }
        }
        let ink = theme().accent;
        let (first, hanging, right) = (Grip::First, Grip::Hanging, Grip::Right);
        let pointer = |at: Pixels, y: Pixels, up: bool, w: &mut Window| {
            let way = if up { -1.0 } else { 1.0 };
            let steps = [
                Step::Move(-5.0, 0.0),
                Step::Line(5.0, 0.0),
                Step::Line(5.0, 2.5),
                Step::Line(0.0, 8.0),
                Step::Line(-5.0, 2.5),
                Step::Close,
            ];
            if let Some(p) = trace(&steps, PathBuilder::fill(), |a, z| point(at + px(a), y + px(z * way))) {
                w.paint_path(p, ink);
            }
        };
        for (n, stop) in r.stops.iter().enumerate() {
            let pulled = self.drag.as_ref().is_some_and(|d| d.grip == Grip::Stop(n));
            if !(pulled && self.drag.as_ref().is_some_and(|d| d.off)) {
                stop_sign(point(x(self.at(&r, Grip::Stop(n))), foot - px(3.0)), stop.align, theme().text, w);
            }
        }
        pointer(x(self.at(&r, first)), top - px(1.0), false, w);
        pointer(x(self.at(&r, hanging)), foot + px(1.0), true, w);
        pointer(x(self.at(&r, right)), foot + px(1.0), true, w);
        // The box below takes both of the first two along.
        let at = point(x(self.at(&r, Grip::Left)) - px(5.0), foot + px(2.5));
        w.paint_quad(fill(Bounds::new(at, size(px(10.0), px(4.0))), ink).corner_radii(px(1.5)));
    }

    fn paint_beside(&self, b: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
        let Some(r) = self.now(cx) else { return };
        let (at, k) = self.scale(&r, cx);
        let y = |v: f32| at.y + gpui::px(v * k);
        let (left, right) = (b.left() + px(BAND.0), b.left() + px(BAND.1));
        let sides = [Side::Top, Side::Bottom].map(|s| y(self.at(&r, Grip::Margin(s))));
        let whole = Bounds::from_corners(point(left, y(0.0)), point(right, y(r.paper.1)));
        band(whole, Bounds::from_corners(point(left, sides[0]), point(right, sides[1])), w);
        for (v, mark) in marks(-r.body.y, r.paper.1 - r.body.y, k / ratio(), Measure::with(paper(cx))) {
            let on = point(whole.center().x, y(r.body.y + v));
            if on.y > whole.top() + px(3.0) && on.y < whole.bottom() - px(3.0) {
                scale_mark(on, mark, true, w, cx);
            }
        }
    }

    /// The corner of the page in the window, and pixels per point.
    fn scale(&self, r: &Ruler, cx: &App) -> (Point<Pixels>, f32) {
        let desk = self.desk.read(cx);
        (desk.in_window(r.page, 0.0, 0.0), desk.factor())
    }

    /// A line through the pages where something is pulled to.
    fn paint_guide(&self, b: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
        let (Some(d), Some(r)) = (self.drag.as_ref().filter(|d| d.moved && !d.off), self.now(cx)) else { return };
        let (at, k) = self.scale(&r, cx);
        let (a, z) = if matches!(d.grip, Grip::Margin(Side::Top | Side::Bottom)) {
            let y = at.y + gpui::px(d.to * k);
            (point(at.x.max(b.left()), y), point((at.x + gpui::px(r.paper.0 * k)).min(b.right()), y))
        } else {
            let x = at.x + gpui::px(d.to * k);
            (point(x, at.y.max(b.top())), point(x, (at.y + gpui::px(r.paper.1 * k)).min(b.bottom())))
        };
        if b.contains(&a) || b.contains(&z) {
            stroke(a, z, px(1.0), LineStyle::Dashed, on_page().accent, w);
        }
    }

    /// What is pulled, and how far it is from where it counts from.
    fn chip(&self, cx: &App) -> Option<AnyElement> {
        let d = self.drag.as_ref().filter(|d| d.moved)?;
        let r = self.now(cx)?;
        let write = |v: f32| Measure::with(paper(cx)).write(v);
        let text = match d.grip {
            _ if d.off => "Remove Tab Stop".into(),
            Grip::Margin(Side::Left) => format!("Left Margin {}", write(d.to)),
            Grip::Margin(Side::Right) => format!("Right Margin {}", write(r.paper.0 - d.to)),
            Grip::Margin(Side::Top) => format!("Top Margin {}", write(d.to)),
            Grip::Margin(Side::Bottom) => format!("Bottom Margin {}", write(r.paper.1 - d.to)),
            Grip::Gap(n, _) => {
                let space = r.gaps_with(d.grip, d.to).get(n).map_or(0.0, |g| g.1 - g.0);
                format!("Column Spacing {}", write(space))
            }
            Grip::First => format!("First Line {}", write(r.from(d.to))),
            Grip::Hanging => format!("Hanging {}", write(r.from(d.to))),
            Grip::Left => format!("Left Indent {}", write(r.from(d.to))),
            Grip::Right => format!("Right Indent {}", write(r.area.1 - r.area.0 - r.from(d.to))),
            Grip::Stop(n) => {
                let name = r.stops.get(n).and_then(|t| KINDS.iter().find(|k| k.1 == t.align)).map_or("", |k| k.0);
                format!("{name} {}", write(r.from(d.to)))
            }
        };
        let (at, k) = self.scale(&r, cx);
        let origin = self.desk.read(cx).origin();
        const WIDE: f32 = 200.0;
        let down = matches!(d.grip, Grip::Margin(Side::Top | Side::Bottom));
        let (x, y) = if down {
            (px(ROOM.1 + 8.0), at.y - origin.y + gpui::px(d.to * k) + px(ROOM.0 - 12.0))
        } else {
            (at.x - origin.x + gpui::px(d.to * k) + px(ROOM.1 - WIDE / 2.0), px(ROOM.0 + 6.0))
        };
        let place = div().absolute().left(x).top(y).w(px(WIDE)).flex();
        Some(place.when(!down, |d| d.justify_center()).child(chip(text)).into_any_element())
    }

    /// One of the two rulers.
    fn strip(&self, name: &'static str, down: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        div()
            .id(name)
            .role(Role::Group)
            .aria_label(name)
            .debug_selector(|| name.into())
            .flex_1()
            .h_full()
            .relative()
            .overflow_hidden()
            .child(
                canvas(
                    |b, w, _| w.insert_hitbox(b, HitboxBehavior::Normal),
                    move |b, hit, w, cx| {
                        let paint = |r: &Rulers, w: &mut Window, cx: &mut App| {
                            if down { r.paint_beside(b, w, cx) } else { r.paint_above(b, w, cx) }
                        };
                        me.update(cx, |r, cx| paint(r, w, cx));
                        Rulers::listen(down, b, &hit, &me, w, cx);
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}

impl Render for Rulers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (name, kind) = KINDS[self.kind];
        let me = cx.entity();
        let sign = canvas(
            |_, _, _| (),
            move |b, (), w, _| stop_sign(b.center() + point(px(0.0), px(4.0)), kind, theme().accent, w),
        );
        let corner = press("tab-kind", name, Act::NextTabKind, true)
            .aria_description("What a click on the ruler makes. Press for another kind.")
            .flex_none()
            .size(px(22.0))
            .ml(px(4.0))
            .mt(px(3.0))
            .rounded(px(7.0))
            .bg(theme().glass)
            .hover(|s| s.bg(theme().surface))
            .child(sign.size_full());
        let guide = canvas(
            |_, _, _| (),
            move |b, (), w, cx| {
                let pages = Bounds::from_corners(b.origin + point(px(ROOM.1), px(ROOM.0)), b.bottom_right());
                me.update(cx, |r, cx| r.paint_guide(pages, w, cx));
            },
        );
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(ROOM.0))
                    .flex()
                    .child(div().flex_none().w(px(ROOM.1)).child(corner))
                    .child(self.strip("Horizontal Ruler", false, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(div().flex_none().w(px(ROOM.1)).h_full().flex().child(self.strip(
                        "Vertical Ruler",
                        true,
                        cx,
                    )))
                    .child(div().flex_1().min_w_0().h_full().child(self.desk.clone())),
            )
            .child(guide.absolute().inset_0())
            .children(self.chip(cx))
    }
}

/// The step in which things go along a ruler.
fn fine(m: Measure) -> f32 {
    match m {
        Measure::Inches => 72.0 / 16.0,
        _ => 72.0 / 2.54 / 4.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    Number(u32),
    Half,
    Small,
}

/// The numbers and lines between two distances from zero, at a number of pixels per point.
fn marks(from: f32, to: f32, scale: f32, measure: Measure) -> Vec<(f32, Mark)> {
    let (one, parts) = match measure {
        Measure::Inches => (72.0, 8),
        _ => (72.0 / 2.54, 4),
    };
    // Numbers need some room, so small pages count in larger steps.
    let every = [1, 2, 5, 10, 20, 50].into_iter().find(|n| one * *n as f32 * scale >= 26.0).unwrap_or(100);
    let one = one * every as f32;
    let parts = [parts, 2, 1].into_iter().find(|p| one / *p as f32 * scale >= 6.0).unwrap_or(1);
    let small = one / parts as f32;
    let (a, z) = ((from / small).ceil() as i32, (to / small).floor() as i32);
    let mark = |n: i32| match n.rem_euclid(parts) {
        // Nothing is said about zero, as that is where the text begins.
        0 => Mark::Number(n.unsigned_abs() / parts as u32 * every),
        p if p * 2 == parts => Mark::Half,
        _ => Mark::Small,
    };
    (a..=z).filter(|n| *n != 0).map(|n| (n as f32 * small, mark(n))).collect()
}

/// The ground of a ruler: the whole paper, and brighter between the margins.
fn band(whole: Bounds<Pixels>, inside: Bounds<Pixels>, w: &mut Window) {
    let t = theme();
    w.paint_quad(fill(whole, t.press).corner_radii(px(7.0)));
    w.paint_quad(fill(inside, t.surface).corner_radii(px(3.0)));
}

fn scale_mark(at: Point<Pixels>, mark: Mark, down: bool, w: &mut Window, cx: &mut App) {
    let ink = theme().quiet;
    let long = match mark {
        Mark::Number(n) => {
            let text = SharedString::from(n.to_string());
            let run = TextRun {
                len: text.len(),
                font: font(FONT),
                color: ink,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = w.text_system().shape_line(text, px(10.0), &[run], None);
            let high = line.ascent + line.descent;
            let _ = line.paint(at - point(line.width() / 2.0, high / 2.0), high, TextAlign::Left, None, w, cx);
            return;
        }
        Mark::Half => px(6.0),
        Mark::Small => px(3.0),
    };
    let s = if down { size(long, px(1.0)) } else { size(px(1.0), long) };
    w.paint_quad(fill(Bounds::centered_at(at, s), ink.opacity(0.7)));
}

/// The sign of a tab stop: what it does with the text that comes to it. `foot` is the middle of its foot.
fn stop_sign(foot: Point<Pixels>, kind: TabAlign, ink: Hsla, w: &mut Window) {
    let mut bar = |x: f32, y: f32, wide: f32, high: f32, round: f32| {
        let at = foot + point(px(x), px(y));
        w.paint_quad(fill(Bounds::new(at, size(px(wide), px(high))), ink).corner_radii(px(round)));
    };
    bar(-1.0, -8.0, 2.0, 8.0, 0.0);
    match kind {
        TabAlign::Left => bar(-1.0, -2.0, 7.0, 2.0, 0.0),
        TabAlign::Right => bar(-6.0, -2.0, 7.0, 2.0, 0.0),
        TabAlign::Center | TabAlign::Decimal => bar(-5.0, -2.0, 10.0, 2.0, 0.0),
        TabAlign::Bar => {}
    }
    if kind == TabAlign::Decimal {
        bar(2.5, -6.5, 2.5, 2.5, 1.25);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_room() {
        let numbers = |m: &[(f32, Mark)]| -> Vec<(i32, u32)> {
            let of = |(v, m): &(f32, Mark)| match m {
                Mark::Number(n) => Some((v.round() as i32, *n)),
                _ => None,
            };
            m.iter().filter_map(of).collect()
        };
        let inch = marks(-72.0, 200.0, 96.0 / 72.0, Measure::Inches);
        assert_eq!(numbers(&inch), [(-72, 1), (72, 1), (144, 2)]);
        // Eighths between them, of which the one in the middle is longer.
        let between: Vec<Mark> = inch.iter().filter(|m| m.0 > 72.0 && m.0 < 144.0).map(|m| m.1).collect();
        assert_eq!(between.len(), 7);
        assert_eq!(between[3], Mark::Half);
        assert!(between.iter().filter(|m| **m == Mark::Small).count() == 6);
        // A small page counts in fives.
        assert_eq!(numbers(&marks(0.0, 300.0, 0.25, Measure::Centimeters)), [(142, 5), (283, 10)]);
        assert!(marks(0.0, 14400.0, 0.01, Measure::Centimeters).len() <= 20);
    }
}
