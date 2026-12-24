//! Lines around the pages of a section.
use crate::{
    amount::{Amount, Confirmed, Measure, Moved},
    borders::Pen,
    combo::{Combo, Leaving},
    desk::Desk,
    dialog::{Deed, Form},
    kit::{card, line, mark_box, radio, segments},
    line_boxes::LineBoxes,
    reach::Reach,
    sheet::{Sheet, preview},
    size::px,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_doc::{
    Line, PageChange,
    format::{Border, Edges},
    page::{BORDERS_APART, BorderPages, Borders},
    theme::Paint,
};
use write_session::Scope;

/// In the order that a frame has its sides in.
const SIDES: [(&str, &str); 4] =
    [("border-top", "Top"), ("border-left", "Left"), ("border-bottom", "Bottom"), ("border-right", "Right")];
const SHOWN: [(BorderPages, &str); 3] = [
    (BorderPages::All, "All pages"),
    (BorderPages::First, "First page only"),
    (BorderPages::NotFirst, "All but the first page"),
];

pub struct PageBorderForm {
    page: Sheet,
    /// The lines that there are, which stay until another line is chosen.
    there: [Option<Border>; 4],
    line: Line,
    chosen: bool,
    was: Option<Borders>,
    sides: [bool; 4],
    from_text: bool,
    space: Entity<Amount>,
    pages: Entity<Combo>,
    pen: Entity<LineBoxes>,
    reach: Reach,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for PageBorderForm {}

impl Focusable for PageBorderForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.pen.focus_handle(cx)
    }
}

fn in_order<T>(e: Edges<T>) -> [T; 4] {
    [e.top, e.left, e.bottom, e.right]
}

impl PageBorderForm {
    /// Begins with the lines that there are, or else with the pen of the other lists of lines.
    pub fn new(desk: &Entity<Desk>, pen: &Pen, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = desk.read(cx).session().clone();
        let (page, borders) = (Sheet::of(session.borrow().section()), session.borrow().section().borders.clone());
        let there = in_order(borders.lines);
        let sides = there.map(|l| l.is_some());
        let first = there.into_iter().flatten().next();
        let from_text = first.is_some() && borders.from_text;
        let space = first.map_or(BORDERS_APART[0], |b| b.space);
        let ink = first.map_or(pen.stroke(), |b| {
            let color = b.color.map(Paint::plain);
            Line { style: b.style, width: b.width, color }
        });
        let pages = borders.pages;
        let was = first.map(|_| Borders { line: ink, keep: true, sides, space: None, from_text, pages });
        let pen = cx.new(|cx| LineBoxes::new(ink, desk, w, cx));
        let space = cx.new(|cx| Amount::new("Distance", Measure::Points, (0.0, 31.0), Some(space), w, cx));
        space.update(cx, |s, _| s.step_by(1.0));
        let mut choice = |name: &'static str, options: Vec<SharedString>, value: SharedString| {
            cx.new(|cx| {
                let mut c = Combo::new(name, options, false, Leaving::Keeps, w, cx);
                c.set(value, w, cx);
                c
            })
        };
        let shown = SHOWN.iter().find(|s| s.0 == borders.pages).map_or(SHOWN[0].1, |s| s.1);
        let pages = choice("Show on", SHOWN.map(|s| s.1.into()).to_vec(), shown.into());
        let reach = Reach::new(&session.borrow(), &[Scope::Sections, Scope::Document], w, cx);
        let mut watch = vec![
            cx.observe(&space, |_, _, cx| cx.notify()),
            cx.subscribe(&space, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&space, |_, _, _: &Moved, cx| cx.notify()),
            cx.subscribe(&pen, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            // All of the lines look like the one that is chosen, as soon as one is.
            cx.observe(&pen, |f, pen, cx| {
                if let Ok(line) = pen.read(cx).line(cx) {
                    (f.line, f.chosen) = (line, true);
                }
                if f.sides == [false; 4] {
                    f.sides = [true; 4];
                }
                cx.notify();
            }),
        ];
        watch.push(cx.subscribe(&pages, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        watch.extend(reach.watch(cx));
        PageBorderForm {
            page,
            there,
            line: ink,
            chosen: false,
            was,
            sides,
            from_text,
            space,
            pages,
            pen,
            reach,
            _watch: watch,
        }
    }

    fn put(&mut self, sides: [bool; 4], cx: &mut Context<Self>) {
        self.sides = sides;
        cx.notify();
    }

    fn measure_from(&mut self, text: bool, cx: &mut Context<Self>) {
        if self.from_text == text {
            return;
        }
        self.space.update(cx, |s, cx| {
            if s.value(cx).is_some_and(|v| BORDERS_APART.contains(&v)) {
                s.offer(Measure::Points, BORDERS_APART[usize::from(text)], cx);
            }
        });
        self.from_text = text;
        cx.notify();
    }

    fn borders(&self, cx: &App) -> Option<Borders> {
        let shown = self.pages.read(cx).value(cx);
        let pages = SHOWN.iter().find(|s| *s.1 == *shown).map_or(BorderPages::All, |s| s.0);
        let space = self.space.read(cx).changed(cx).ok().flatten();
        let (line, keep) = (self.line, !self.chosen);
        let borders = Borders { line, keep, sides: self.sides, space, from_text: self.from_text, pages };
        self.sides.contains(&true).then_some(borders)
    }

    /// The page with the lines as they will be.
    fn sheet(&self, cx: &App) -> Sheet {
        let other = self.there.into_iter().flatten().next();
        let space = self.space.read(cx).changed(cx).ok().flatten();
        let usual = self.space.read(cx).value(cx).unwrap_or(0.0);
        let line = |n: usize| {
            let l = self.line;
            let own = Border { style: l.style, width: l.width, color: l.color.map(|p| p.rgb), space: usual };
            let there = self.there[n].or(other).filter(|_| !self.chosen);
            let line = there.or(Some(own)).filter(|_| self.sides[n])?;
            Some(Border { space: space.or(self.there[n].map(|b| b.space)).unwrap_or(usual), ..line })
        };
        let lines = Edges { top: line(0), left: line(1), bottom: line(2), right: line(3) };
        Sheet { lines, from_text: self.from_text, ..self.page.clone() }
    }
}

impl Render for PageBorderForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let column = || div().flex().flex_col().gap(px(14.0));
        let some = self.sides.contains(&true);
        let set = |name: &'static str, on: bool, cx: &mut Context<Self>| {
            radio(name, some == on)
                .h(px(28.0))
                .px(px(16.0))
                .on_click(cx.listener(move |f, _, _, cx| f.put([on; 4], cx)))
                .child(name)
        };
        let sets = vec![set("None", false, cx), set("Box", true, cx)];
        let sets = segments("page-border", Some(usize::from(some)), sets, w, cx).role(Role::RadioGroup);
        let side = |(n, (image, name)): (usize, (&'static str, &'static str))| {
            mark_box(image, name, self.sides[n]).on_click(cx.listener(move |f, _, _, cx| {
                let mut to = f.sides;
                to[n] = !to[n];
                f.put(to, cx);
            }))
        };
        let sides: Vec<_> = SIDES.into_iter().enumerate().map(side).collect();
        let sides = div().flex().gap(px(4.0)).pr(px(4.0)).children(sides);
        let from = |name: &'static str, text: bool, cx: &mut Context<Self>| {
            radio(name, self.from_text == text)
                .h(px(28.0))
                .px(px(14.0))
                .on_click(cx.listener(move |f, _, _, cx| f.measure_from(text, cx)))
                .child(name)
        };
        let from = vec![from("Edge of the page", false, cx), from("Text", true, cx)];
        let from = segments("measured-from", Some(usize::from(self.from_text)), from, w, cx).role(Role::RadioGroup);
        let place = vec![
            line("Distance", div().w(px(98.0)).flex_none().child(self.space.clone())).into_any_element(),
            line("Measured from", from).into_any_element(),
            line("Show on", div().w(px(210.0)).child(self.pages.clone())).into_any_element(),
        ];
        let about = vec![line("Borders", sets).into_any_element(), line("Sides", sides).into_any_element()];
        div()
            .flex()
            .gap(px(16.0))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(card(None, about))
                    .child(self.pen.clone())
                    .when(some, |d| d.child(card(None, place))),
            )
            .child(column().w(px(184.0)).flex_none().child(preview(&[self.sheet(cx)])).children(self.reach.view()))
    }
}

impl Form for Entity<PageBorderForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (728.0, Some(456.0))
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        if f.sides.contains(&true) {
            f.space.read(cx).given(cx)?;
            f.pen.read(cx).line(cx)?;
        }
        let borders = f.borders(cx);
        let scope = f.reach.scope(cx);
        let same = borders == f.was && scope != Scope::Document;
        Ok((!same).then(|| Deed::change(move |s| s.change_pages(scope, &[PageChange::Borders(borders)]))))
    }
}
