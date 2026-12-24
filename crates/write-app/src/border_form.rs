//! Lines around what is selected and the colour behind it, for the dialog about both.
use crate::{
    amount::Confirmed,
    borders::{Pen, STYLES, WIDTHS, alike, draw_line},
    combo::{Combo, Leaving},
    desk::Desk,
    dialog::{Deed, Form},
    home::drawn_line,
    inks::{Inks, Row},
    kit::{card, icon, line, mark_box, radio, segments},
    size::px,
    theme::{on_page, page_color, theme},
};
use gpui::{
    AnyElement, AnyView, App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Pixels,
    Render, Role, SharedString, Subscription, Window, canvas, div, fill, point, prelude::*, size,
};
use write_doc::{
    Edge, Line,
    format::{Border, LineStyle, Rgb},
};
use write_session::{Frame, Framed};

const SIDES: [(Edge, &str, &str); 6] = [
    (Edge::Top, "border-top", "Top"),
    (Edge::Bottom, "border-bottom", "Bottom"),
    (Edge::Left, "border-left", "Left"),
    (Edge::Right, "border-right", "Right"),
    (Edge::InsideH, "border-inside-horizontal", "Inside Horizontal"),
    (Edge::InsideV, "border-inside-vertical", "Inside Vertical"),
];

/// Lines at several sides at once: around it, and inside of it.
const SETS: [(&str, &str, [bool; 2]); 3] = [
    ("border-none", "None", [false, false]),
    ("border-outside", "Box", [true, false]),
    ("border-all", "All", [true, true]),
];

const TABS: [&str; 2] = ["Borders", "Shading"];

pub struct BorderForm {
    desk: Entity<Desk>,
    tab: usize,
    /// What it can be about, and what it is about.
    offered: Vec<Framed>,
    what: Framed,
    /// The lines and the colour that there are now.
    was: Frame,
    /// The sides that get another line, or none.
    set: Vec<(Edge, Option<Line>)>,
    style: LineStyle,
    width: Entity<Combo>,
    ink: Entity<Inks>,
    ground: Entity<Inks>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for BorderForm {}

impl Focusable for BorderForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.width.focus_handle(cx)
    }
}

fn name_of(what: Framed) -> &'static str {
    match what {
        Framed::Letters => "Text",
        Framed::Paragraphs => "Paragraph",
        Framed::Cells => "Cells",
    }
}

/// How a line shows once it is there.
fn drawn(line: Option<Line>) -> Option<Border> {
    line.map(|l| Border { style: l.style, width: l.width, color: l.color.map(|p| p.rgb), space: 0.0 })
}

impl BorderForm {
    /// Begins with the pen that the lists of lines have.
    pub fn new(desk: Entity<Desk>, pen: &Pen, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (what, some, was) = {
            let s = desk.read(cx).session().borrow();
            let what = s.framed();
            (what, s.any_selected(), s.frame(what))
        };
        let offered = match what {
            Framed::Cells => vec![what, Framed::Paragraphs],
            _ if some => vec![Framed::Letters, Framed::Paragraphs],
            _ => vec![what],
        };
        let pen = pen.stroke();
        let width = cx.new(|cx| {
            let names = WIDTHS.map(|w| SharedString::from(w.1)).to_vec();
            let mut c = Combo::new("Width", names, false, Leaving::Keeps, w, cx);
            c.set(WIDTHS.iter().find(|w| w.0 == pen.width).map_or("", |w| w.1).into(), w, cx);
            c
        });
        let ink = cx.new(|cx| {
            let mut i = Inks::new(Row::LETTERS, Some(None), &desk, w, cx);
            i.choose(pen.color, cx);
            i
        });
        let ground = cx.new(|cx| Inks::new(Row::GROUND, was.shade, &desk, w, cx));
        let mut watch = vec![
            cx.observe(&width, |_, _, cx| cx.notify()),
            cx.subscribe(&width, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ];
        for i in [&ink, &ground] {
            watch.push(cx.observe(i, |_, _, cx| cx.notify()));
            watch.push(cx.subscribe(i, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        BorderForm {
            desk,
            tab: 0,
            offered,
            what,
            was,
            set: vec![],
            style: pen.style,
            width,
            ink,
            ground,
            _watch: watch,
        }
    }

    /// The line that a side gets when it is pressed, unless its colour is written wrong.
    fn pen(&self, cx: &App) -> Option<Line> {
        let name = self.width.read(cx).value(cx);
        let width = WIDTHS.iter().find(|w| *w.1 == *name).map_or(0.5, |w| w.0);
        let color = self.ink.read(cx).changed(cx).ok()?.flatten();
        Some(Line { style: self.style, width, color })
    }

    /// The line at a side, as it will be. `None` stands for different ones.
    fn at(&self, side: Edge) -> Option<Option<Border>> {
        let set = self.set.iter().find(|s| s.0 == side);
        set.map_or_else(|| self.was.line(side), |s| Some(drawn(s.1)))
    }

    fn put(&mut self, side: Edge, line: Option<Line>) {
        self.set.retain(|s| s.0 != side);
        self.set.push((side, line));
    }

    fn sides(&self) -> impl Iterator<Item = (Edge, &'static str, &'static str)> + '_ {
        SIDES.into_iter().filter(|s| self.was.has(s.0))
    }

    /// Draws the line at a side, or takes it away when it is there.
    fn turn(&mut self, side: Edge, w: &mut Window, cx: &mut Context<Self>) {
        let Some(pen) = self.pen(cx) else { return w.focus(&self.ink.focus_handle(cx), cx) };
        let there = alike(self.at(side), &pen);
        self.put(side, (!there).then_some(pen));
        cx.notify();
    }

    fn put_all(&mut self, [around, inside]: [bool; 2], w: &mut Window, cx: &mut Context<Self>) {
        let Some(pen) = self.pen(cx) else { return w.focus(&self.ink.focus_handle(cx), cx) };
        for (side, ..) in self.sides().collect::<Vec<_>>() {
            let on = if Edge::Inside.has_side(side) { inside } else { around };
            self.put(side, on.then_some(pen));
        }
        cx.notify();
    }

    /// Whether there are lines at these sides and no others.
    fn has_all(&self, [around, inside]: [bool; 2]) -> bool {
        let wanted = |side| if Edge::Inside.has_side(side) { inside } else { around };
        self.sides().all(|(side, ..)| self.at(side).is_some_and(|l| l.is_some() == wanted(side)))
    }

    fn turn_to(&mut self, what: Framed, cx: &mut Context<Self>) {
        self.was = self.desk.read(cx).session().borrow().frame(what);
        (self.what, self.set) = (what, vec![]);
        let shade = self.was.shade;
        self.ground.update(cx, |g, cx| g.set(shade, cx));
        cx.notify();
    }

    /// What the user changed, or what is wrong with it.
    fn changes(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let shade = self.ground.read(cx).changed(cx)?;
        self.ink.read(cx).changed(cx)?;
        let same = |(side, line): &&(Edge, Option<Line>)| match line {
            Some(l) => alike(self.was.line(*side), l),
            None => self.was.line(*side) == Some(None),
        };
        let mut lines: Vec<_> = self.set.iter().filter(|s| !same(s)).copied().collect();
        if self.what == Framed::Letters {
            // Letters have all of a box or nothing.
            lines.truncate(1);
            lines.iter_mut().for_each(|l| l.0 = Edge::All);
        }
        let what = self.what;
        let some = !lines.is_empty() || shade.is_some();
        Ok(some.then(|| Deed::change(move |s| s.surround(what, &lines, shade))))
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn about(&self, w: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let at = self.offered.iter().position(|o| *o == self.what);
        let part = |what: Framed| {
            radio(name_of(what), self.what == what)
                .h(px(26.0))
                .px(px(14.0))
                .on_click(cx.listener(move |f, _, _, cx| f.turn_to(what, cx)))
                .child(name_of(what))
        };
        let parts: Vec<_> = self.offered.iter().copied().map(part).collect();
        (parts.len() > 1).then(|| {
            let choice = segments("borders-for", at, parts, w, cx).role(Role::RadioGroup).aria_label("Apply to");
            card(None, vec![line("Apply to", choice).into_any_element()]).into_any_element()
        })
    }

    /// The sheet with the lines on it, between what puts them there.
    fn sheet(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let set = |(image, name, which): (&'static str, &'static str, [bool; 2])| {
            let on = self.has_all(which);
            radio(name, on)
                .justify_start()
                .gap(px(9.0))
                .h(px(32.0))
                .w(px(92.0))
                .px(px(10.0))
                .rounded_full()
                .border_1()
                .border_color(gpui::transparent_black())
                .focus_visible(|s| s.border_color(t.accent))
                .when(on, |d| d.bg(t.chosen))
                .on_click(cx.listener(move |f, _, w, cx| f.put_all(which, w, cx)))
                .child(icon(image, 18.0, if on { t.accent } else { t.text }))
                .child(name)
        };
        // Without anything inside, a box is all there is.
        let several = self.was.has(Edge::Inside);
        let sets = SETS.into_iter().take(if several { 3 } else { 2 }).map(set).collect::<Vec<_>>();
        let side = |(side, image, name)| {
            let on = self.at(side) != Some(None);
            mark_box(image, name, on).on_click(cx.listener(move |f, _, w, cx| f.turn(side, w, cx)))
        };
        let sides = if self.what == Framed::Letters { vec![] } else { self.sides().map(side).collect::<Vec<_>>() };
        let mut sides = sides.into_iter();
        let mut rows = Vec::new();
        while let Some(first) = sides.next() {
            rows.push(div().flex().gap(px(4.0)).child(first).children(sides.next()));
        }
        div()
            .rounded(px(16.0))
            .bg(t.surface)
            .p(px(12.0))
            .flex()
            .items_center()
            .gap(px(14.0))
            .child(div().flex().flex_col().gap(px(2.0)).children(sets))
            .child(self.preview(cx))
            .when(!rows.is_empty(), |d| {
                d.child(div().w(px(66.0)).flex().flex_col().items_start().gap(px(4.0)).children(rows))
            })
            .into_any_element()
    }

    /// What it will look like: a few words, some paragraphs or some cells.
    fn preview(&self, cx: &App) -> impl IntoElement {
        let name = "Preview of the borders";
        let shade = match self.ground.read(cx).changed(cx) {
            Ok(Some(paint)) => paint.map(|p| p.rgb),
            _ => self.was.shade.flatten(),
        };
        let lines: Vec<_> = self.sides().map(|(side, ..)| (side, self.at(side))).collect();
        let what = self.what;
        let draw = move |b: Bounds<Pixels>, (), w: &mut Window, _: &mut App| show(what, &lines, shade, b, w);
        div()
            .id(name)
            .role(Role::Image)
            .aria_label(name)
            .debug_selector(|| name.to_string())
            .flex_1()
            .min_w_0()
            .h(px(112.0))
            .rounded(px(12.0))
            .bg(theme().sheet)
            .p(px(10.0))
            .child(canvas(|_, _, _| (), draw).size_full())
    }

    fn lines(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let styles = STYLES.into_iter().filter_map(|(style, name)| Some((style?, name)));
        let styles = styles.map(|(style, name)| {
            let on = self.style == style;
            radio(name, on)
                .flex_1()
                .flex_col()
                .gap(px(4.0))
                .h(px(46.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(if on { t.chosen_edge } else { gpui::transparent_black() })
                .when(on, |d| d.bg(t.chosen))
                .focus_visible(|s| s.border_color(t.accent))
                .on_click(cx.listener(move |f, _, _, cx| {
                    f.style = style;
                    cx.notify();
                }))
                .child(drawn_line(style, 1.25, t.text).w(px(56.0)).h(px(10.0)))
                .child(div().text_size(px(12.0)).line_height(px(16.0)).child(name))
        });
        let styles = div()
            .id("line-styles")
            .role(Role::RadioGroup)
            .aria_label("Style")
            .p(px(7.0))
            .flex()
            .gap(px(4.0))
            .children(styles);
        card(
            Some("Line"),
            vec![
                styles.into_any_element(),
                line("Width", div().w(px(104.0)).flex_none().child(self.width.clone())).into_any_element(),
                line("Color", self.ink.clone()).into_any_element(),
            ],
        )
        .into_any_element()
    }
}

/// Draws lines around a little of what they are for.
fn show(what: Framed, lines: &[(Edge, Option<Option<Border>>)], shade: Option<Rgb>, b: Bounds<Pixels>, w: &mut Window) {
    let has = |side: Edge| lines.iter().any(|l| l.0 == side);
    let (rows, columns) = (1 + usize::from(has(Edge::InsideH)), 1 + usize::from(has(Edge::InsideV)));
    let wide = if what == Framed::Letters { 0.45 } else { 0.86 };
    let high = if what == Framed::Letters { px(24.0) } else { px(36.0) * rows as f32 };
    let sheet = size(b.size.width * wide, high);
    let r = Bounds::new(b.center() - point(sheet.width / 2.0, sheet.height / 2.0), sheet);
    w.paint_quad(fill(r, shade.map_or(on_page().paper, page_color)));
    // Lines of text in each part.
    let cell = size(r.size.width / columns as f32, r.size.height / rows as f32);
    let ink = crate::paint::ink(None, shade).opacity(0.35);
    for (row, column) in (0..rows).flat_map(|r| (0..columns).map(move |c| (r, c))) {
        let at = r.origin + point(cell.width * column as f32, cell.height * row as f32);
        let words: &[f32] = if what == Framed::Letters { &[0.8] } else { &[0.84, 0.55] };
        let step = cell.height / (words.len() + 1) as f32;
        for (i, long) in words.iter().enumerate() {
            let bar = size(cell.width * *long, px(4.0));
            let from = at + point(cell.width * 0.08, step * (i + 1) as f32 - px(2.0));
            w.paint_quad(fill(Bounds::new(from, bar), ink).corner_radii(px(2.0)));
        }
    }
    let middle = r.center();
    for (side, seen) in lines {
        let (from, to) = match side {
            Edge::Top => (r.origin, r.top_right()),
            Edge::Bottom => (r.bottom_left(), r.bottom_right()),
            Edge::Left => (r.origin, r.bottom_left()),
            Edge::Right => (r.top_right(), r.bottom_right()),
            Edge::InsideH => (point(r.left(), middle.y), point(r.right(), middle.y)),
            _ => (point(middle.x, r.top()), point(middle.x, r.bottom())),
        };
        match seen {
            Some(Some(line)) => draw_line(*line, from, to, w),
            Some(None) => {}
            // There are several different ones.
            None => {
                crate::paint::stroke(from, to, px(3.0), LineStyle::Single, on_page().box_edge, w);
            }
        }
    }
}

impl Render for BorderForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let about = self.about(w, cx);
        let sheet = self.sheet(cx);
        let rest = match self.tab {
            0 => self.lines(cx),
            _ => div().rounded(px(16.0)).bg(theme().surface).p(px(14.0)).child(self.ground.clone()).into_any_element(),
        };
        div().flex().flex_col().gap(px(12.0)).children(about).child(sheet).child(rest)
    }
}

impl Form for Entity<BorderForm> {
    fn tabs(&self) -> &'static [&'static str] {
        &TABS
    }
    fn turn_to(&self, tab: usize, cx: &mut App) {
        self.update(cx, |f, cx| {
            f.tab = tab;
            cx.notify();
        });
    }
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (560.0, Some(474.0))
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        self.read(cx).changes(cx)
    }
}
