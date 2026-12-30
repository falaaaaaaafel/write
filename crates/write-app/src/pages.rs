//! The tabs that are about pages: Insert, Layout, and the one for headers and footers.
use crate::{
    act::{Act, Drop},
    amount::{Amount, Confirmed, Measure, Moved},
    desk::Desk,
    files::paper,
    kit::{bare, big, flag, group, icon, low_opener, opener, shelf, small, toggle},
    page_form::{paper_name, sides},
    popup::{Item, Pick},
    sections::{break_items, column_items, orientation_items, page_choice, turned},
    sheet::{A4, Sheet},
    size::px,
    theme::theme,
    window::Shell,
};
use gpui::{AnyElement, Context, Div, Entity, Focusable, IntoElement, Window, div, prelude::*};
use std::rc::Rc;
use write_doc::{
    Binding, PageChange, ParaChange, Which,
    format::{Align, Edges, RowHeight},
    page::PAPERS,
    table::{NARROWEST, TableChange},
};
use write_session::{Margin, Scope, Session};

/// The boxes for numbers that the ribbon shows all the time.
pub(crate) struct Boxes {
    left: Entity<Amount>,
    right: Entity<Amount>,
    before: Entity<Amount>,
    after: Entity<Amount>,
    header: Entity<Amount>,
    footer: Entity<Amount>,
    pub height: Entity<Amount>,
    pub width: Entity<Amount>,
    pub row: Entity<Amount>,
    pub column: Entity<Amount>,
}

/// Which box it is.
#[derive(Clone, Copy)]
enum Of {
    Left,
    Right,
    Before,
    After,
    Header,
    Footer,
    Height,
    Width,
    Row,
    Column,
}

impl Boxes {
    pub fn new(w: &mut Window, cx: &mut Context<Shell>) -> Boxes {
        let long = Measure::with(paper(cx));
        let mut amount = |name, measure, range, of| {
            let a = cx.new(|cx| Amount::new(name, measure, range, None, w, cx));
            cx.subscribe_in(&a, w, move |me, a, _: &Confirmed, w, cx| {
                me.take(of, a, cx);
                me.leave(w, cx);
            })
            .detach();
            cx.subscribe_in(&a, w, move |me, a, _: &Moved, _, cx| me.take(of, a, cx)).detach();
            a
        };
        Boxes {
            left: amount("Indent Left", long, (-1584.0, 1584.0), Of::Left),
            right: amount("Indent Right", long, (-1584.0, 1584.0), Of::Right),
            before: amount("Spacing Before", Measure::Points, (0.0, 1584.0), Of::Before),
            after: amount("Spacing After", Measure::Points, (0.0, 1584.0), Of::After),
            header: amount("Header from Top", long, (0.0, 1584.0), Of::Header),
            footer: amount("Footer from Bottom", long, (0.0, 1584.0), Of::Footer),
            height: amount("Height", long, (1.0, 1584.0), Of::Height),
            width: amount("Width", long, (1.0, 1584.0), Of::Width),
            row: amount("Row Height", long, (1.0, 1584.0), Of::Row),
            column: amount("Column Width", long, (NARROWEST, 1584.0), Of::Column),
        }
    }

    fn all(&self) -> [(Of, &Entity<Amount>); 10] {
        [
            (Of::Left, &self.left),
            (Of::Right, &self.right),
            (Of::Before, &self.before),
            (Of::After, &self.after),
            (Of::Header, &self.header),
            (Of::Footer, &self.footer),
            (Of::Height, &self.height),
            (Of::Width, &self.width),
            (Of::Row, &self.row),
            (Of::Column, &self.column),
        ]
    }
}

/// Margins to choose from: a name, and top, bottom, left and right in centimeters.
const MARGINS: [(&str, [f32; 4]); 5] = [
    ("Normal", [2.54, 2.54, 2.54, 2.54]),
    ("Narrow", [1.27, 1.27, 1.27, 1.27]),
    ("Moderate", [2.54, 2.54, 1.905, 1.905]),
    ("Wide", [2.54, 2.54, 5.08, 5.08]),
    ("Thesis", [4.0, 3.0, 4.0, 3.0]),
];
/// In a bound book: 3.18 cm on the inside.
const MIRRORED: (&str, [f32; 4]) = ("Mirrored", [2.54, 2.54, 3.175, 2.54]);

fn edges([top, bottom, left, right]: [f32; 4]) -> Edges<f32> {
    let k = 72.0 / 2.54;
    Edges { top: top * k, bottom: bottom * k, left: left * k, right: right * k }
}

/// A change to the pages of the sections that the selection touches.
fn here(change: PageChange) -> Act {
    Act::Pages(Scope::Sections, vec![change])
}

/// What a header is called, by the pages that show it.
pub(crate) fn margin_name(m: &Margin) -> &'static str {
    match (m.which, m.footer) {
        (Which::Default, false) => "Header",
        (Which::Default, true) => "Footer",
        (Which::First, false) => "First Page Header",
        (Which::First, true) => "First Page Footer",
        (Which::Even, false) => "Even Page Header",
        (Which::Even, true) => "Even Page Footer",
    }
}

pub(crate) fn column() -> Div {
    div().flex().flex_col().justify_center().gap(px(6.0))
}

/// A box of the ribbon with a picture and its name in front.
pub(crate) fn row_of(image: &'static str, name: &'static str, a: &Entity<Amount>) -> Div {
    let t = theme();
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(icon(image, 18.0, t.green))
        .child(div().flex_1().whitespace_nowrap().child(name))
        .child(div().w(px(96.0)).flex_none().child(a.clone()))
}

impl Shell {
    fn is_open(&self, of: Drop) -> bool {
        self.menu.as_ref().is_some_and(|m| m.of == Some(of))
    }

    pub(crate) fn opener(&self, image: &'static str, tone: gpui::Hsla, of: Drop) -> Div {
        opener(image, tone, of, &self.home.spots, self.is_open(of))
    }

    /// The same for a list that has nothing to offer at times.
    pub(crate) fn opener_if(&self, on: bool, image: &'static str, tone: gpui::Hsla, of: Drop) -> AnyElement {
        match on {
            true => self.opener(image, tone, of).into_any_element(),
            false => big(image, tone, of.name(), Act::Drop(of), false).into_any_element(),
        }
    }

    /// A small button that opens a list, which has nothing to offer at times.
    pub(crate) fn low_opener(&self, image: &'static str, tone: gpui::Hsla, of: Drop, on: bool) -> Div {
        low_opener(image, tone, of, on, &self.home.spots, self.is_open(of))
    }

    pub(crate) fn insert_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let (blank, page) = self.session(cx, |s| (s.can_break(), s.can_begin_page())).unwrap_or_default();
        let row = || div().flex().gap(px(2.0));
        shelf()
            .child(group(
                "Pages",
                row().child(big("file", t.blue, "Blank Page", Act::BlankPage, blank)).child(big(
                    "page-break",
                    t.blue,
                    "Page Break",
                    Act::PageBreak,
                    page,
                )),
            ))
            .child(group("Tables", self.opener("table", t.green, Drop::Table)))
            .child(group("Pictures", big("image", t.amber, "Picture…", Act::InsertPicture, true)))
            .child(group(
                "Header & Footer",
                row()
                    .child(big("page-header", t.rose, "Header", Act::Margin(false), true))
                    .child(big("page-footer", t.rose, "Footer", Act::Margin(true), true))
                    .child(self.opener("page-number", t.rose, Drop::PageNumber)),
            ))
            .child(self.links())
            .child(group(
                "Arabic",
                row().child(big("book-open-text", t.green, "Qur’an Verse…", Act::Verse, true)).child(toggle(
                    "text-a-marks",
                    t.amber,
                    "Transliteration",
                    Act::Transliteration,
                    self.letters,
                )),
            ))
            .into_any_element()
    }

    pub(crate) fn layout_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let breaks = self.session(cx, |s| s.can_begin_page() || s.can_begin_section()).unwrap_or(false);
        let b = &self.boxes;
        shelf()
            .child(group(
                "Page Setup",
                div()
                    .flex()
                    .gap(px(2.0))
                    .child(self.opener("page-margins", t.blue, Drop::Margins))
                    .child(self.opener("page-turn", t.blue, Drop::Orientation))
                    .child(self.opener("page-size", t.blue, Drop::Size))
                    .child(self.opener("columns", t.blue, Drop::Columns))
                    .child(self.opener_if(breaks, "page-break", t.blue, Drop::Breaks))
                    .child(big("page-borders", t.blue, "Page Borders…", Act::PageBorders, true))
                    .child(big("sliders-horizontal", t.quiet, "Page Setup…", Act::PageSetup(0), true)),
            ))
            .child(group(
                "Paragraph",
                div()
                    .flex()
                    .items_center()
                    .gap(px(18.0))
                    .pl(px(6.0))
                    .child(
                        column()
                            .gap(px(6.0))
                            .w(px(206.0))
                            .child(row_of("text-indent", "Left indent", &b.left))
                            .child(row_of("text-outdent", "Right indent", &b.right)),
                    )
                    .child(
                        column()
                            .gap(px(6.0))
                            .w(px(216.0))
                            .child(row_of("arrow-line-up", "Space before", &b.before))
                            .child(row_of("arrow-line-down", "Space after", &b.after)),
                    )
                    .child(bare("paragraph", t.green, "Paragraph…", Act::Paragraph, true)),
            ))
            .into_any_element()
    }

    /// The tab that is there while a header or footer is being written.
    pub(crate) fn margin_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let now = self.session(cx, |s| {
            let beside = [false, true].map(|next| s.margin_beside(next).is_some());
            let (first, even) = (s.section().first_differs, s.layout().formats.even_odd);
            s.margin().map(|m| (m.footer, beside, first, even, s.can_link().then(|| m.shared())))
        });
        let Some((footer, [before, after], first, even, link)) = now.flatten() else {
            return div().into_any_element();
        };
        let b = &self.boxes;
        shelf()
            .child(group("Insert", self.opener("page-number", t.rose, Drop::PageNumber)))
            .child(group(
                "Navigation",
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(big("page-header", t.rose, "Go to Header", Act::Margin(false), footer))
                    .child(big("page-footer", t.rose, "Go to Footer", Act::Margin(true), !footer))
                    .child(
                        column()
                            .child(small("arrow-circle-left", t.violet, "Previous", Act::MarginBeside(false), before))
                            .child(small("arrow-circle-right", t.violet, "Next", Act::MarginBeside(true), after)),
                    ),
            ))
            .child(group(
                "Options",
                column()
                    .gap(px(if link.is_some() { 3.0 } else { 6.0 }))
                    .px(px(6.0))
                    .items_start()
                    .child(flag("Different First Page", first, here(PageChange::FirstDiffers(!first))))
                    .child(flag("Different Odd & Even Pages", even, here(PageChange::EvenDiffers(!even))))
                    // The first section has none before it.
                    .children(link.map(|on| flag("Link to Previous", on, Act::LinkMargin(!on)))),
            ))
            .child(group(
                "Position",
                column()
                    .gap(px(6.0))
                    .px(px(6.0))
                    .w(px(264.0))
                    .child(row_of("arrow-line-up", "Header from Top", &b.header))
                    .child(row_of("arrow-line-down", "Footer from Bottom", &b.footer)),
            ))
            .child(group(
                "Close",
                big("x-circle", t.danger, "Close Header and Footer", Act::LeaveMargin, true)
                    .w(px(112.0))
                    .gap(px(3.0))
                    .text_center(),
            ))
            .into_any_element()
    }

    pub(crate) fn page_items(&self, of: Drop, s: &Session, cx: &gpui::App) -> Vec<Item> {
        let t = theme();
        let measure = Measure::with(paper(cx));
        let section = s.section();
        let size = if section.size.0 > section.size.1 { turned(A4) } else { A4 };
        let plain = Sheet::plain();
        let pages = |changes| Act::Pages(Scope::Sections, changes);
        match of {
            Drop::Margins => {
                let mirrored = s.layout().formats.mirrored;
                let now = section.margins;
                let choice = |(name, m): (&'static str, [f32; 4]), book: bool| {
                    let inner_right = book && section.binding == Binding::Right;
                    let to = if inner_right { edges(m).mirrored() } else { edges(m) };
                    let near = |a: f32, b: f32| (a - b).abs() < 0.6;
                    let same = near(now.top, to.top)
                        && near(now.bottom, to.bottom)
                        && near(now.left, to.left)
                        && near(now.right, to.right);
                    let n = |v: f32| measure.write(v);
                    let sides = sides(book, section.binding);
                    let more = format!(
                        "Top {}  ·  Bottom {}  ·  {} {}  ·  {} {}",
                        n(to.top),
                        n(to.bottom),
                        sides[0],
                        n(to.left),
                        sides[1],
                        n(to.right)
                    );
                    let sheet = Sheet::new(size, to);
                    let mut changes = vec![PageChange::Margins(to)];
                    if mirrored != book {
                        changes.push(PageChange::Mirrored(book));
                    }
                    page_choice(name, Some(more), pages(changes), same && mirrored == book, sheet)
                };
                let all = MARGINS.into_iter().map(|m| choice(m, false)).chain([choice(MIRRORED, true)]);
                let custom = Item::act("sliders-horizontal", t.blue, "Custom Margins…", Act::PageSetup(0), true);
                all.chain([Item::Line, custom]).collect()
            }
            Drop::Orientation => orientation_items(s),
            Drop::Columns => column_items(s),
            Drop::Breaks => break_items(s),
            Drop::Size => {
                let now = paper_name(section.size);
                let wide = section.size.0 > section.size.1;
                let paper = |(name, (w, h)): &(&'static str, (u32, u32))| {
                    let (name, size) = (*name, (*w as f32 / 20.0, *h as f32 / 20.0));
                    let more = format!("{} × {}", measure.write(size.0), measure.write(size.1));
                    // All of them on the same scale, so that the pictures tell them apart.
                    let side = 40.0 * (size.1 / 1190.0).max(0.4);
                    let sheet = Sheet { size, ..plain.clone() };
                    let to = if wide { turned(size) } else { size };
                    Item::Row(Pick {
                        name: name.into(),
                        face: Rc::new(move || {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .w(px(32.0))
                                        .h(px(40.0))
                                        .flex()
                                        .items_end()
                                        .justify_center()
                                        .child(sheet.picture(side, side)),
                                )
                                .child(div().w(px(76.0)).child(name))
                                .child(div().text_color(theme().quiet).whitespace_nowrap().child(more.clone()))
                                .into_any_element()
                        }),
                        act: pages(vec![PageChange::Size(to.0, to.1)]),
                        more: None,
                        on: now == Some(name),
                    })
                };
                let more = Item::act("sliders-horizontal", t.blue, "More Paper Sizes…", Act::PageSetup(1), true);
                PAPERS.iter().map(paper).chain([Item::Foot, more]).collect()
            }
            _ => {
                let place = |name: &'static str, footer: bool, align: Align| Pick {
                    name: name.into(),
                    face: Rc::new(move || {
                        let sheet = Sheet { number: Some((footer, align)), ..Sheet::plain() };
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(sheet.picture(60.0, 74.0))
                            .into_any()
                    }),
                    act: Act::Numbers(footer, align),
                    more: None,
                    on: false,
                };
                let size = (84.0, 90.0);
                let sides = [Align::Left, Align::Center, Align::Right];
                let grid = |footer: bool, names: [&'static str; 3]| {
                    let picks = names.into_iter().zip(sides).map(|(n, a)| place(n, footer, a));
                    Item::Grid(3, size, 6.0, picks.collect())
                };
                let act = |image, name: &'static str, act, on| Item::act(image, t.rose, name, act, on);
                vec![
                    Item::Head("Top of Page"),
                    grid(false, ["Top Left", "Top Center", "Top Right"]),
                    Item::Head("Bottom of Page"),
                    grid(true, ["Bottom Left", "Bottom Center", "Bottom Right"]),
                    Item::Line,
                    act("page-number", "Page Number at the Caret", Act::NumberHere(false), true),
                    act("hash", "Number of Pages at the Caret", Act::NumberHere(true), true),
                    Item::Line,
                    act("sliders-horizontal", "Format Page Numbers…", Act::PageNumbers, true),
                    act("trash", "Remove Page Numbers", Act::RemoveNumbers, s.has_numbers()),
                ]
            }
        }
    }

    /// Lets the boxes show what there is at the caret.
    pub(crate) fn show_numbers(&self, cx: &mut gpui::App) {
        let Some((desk, _)) = &self.desk else { return };
        let (paras, from) = {
            let s = desk.read(cx).session().borrow();
            let (look, section) = (s.look(), s.section());
            let paras = [
                look.para(|p| p.left + p.first.min(0.0)),
                look.para(|p| p.right),
                look.para(|p| p.before),
                look.para(|p| p.after),
            ];
            let (size, table) = (s.picture().map(|p| p.rect), s.table_look());
            let cells = table.map_or((None, None), |t| (t.height, t.width));
            let picture = (size.map(|r| r.h), size.map(|r| r.w));
            (paras, [Some(section.header), Some(section.footer), picture.0, picture.1, cells.0, cells.1])
        };
        for ((_, a), v) in self.boxes.all().into_iter().zip(paras.into_iter().chain(from)) {
            a.update(cx, |a, cx| a.follow(v, cx));
        }
    }

    /// Before the mouse does something else, what stands in a box counts for the text that is selected
    /// until now.
    pub(crate) fn settle_boxes(&mut self, w: &Window, cx: &mut Context<Self>) {
        let typed = self.boxes.all().into_iter().find(|(_, a)| a.focus_handle(cx).is_focused(w));
        if let Some((of, a)) = typed.map(|(of, a)| (of, a.clone()))
            && a.read(cx).value(cx).is_some()
        {
            self.take(of, &a, cx);
        }
    }

    /// Escape forgets what was typed in a box.
    pub(crate) fn forget_boxes(&self, cx: &mut Context<Self>) {
        for (_, a) in self.boxes.all() {
            a.update(cx, |a, cx| a.revert(cx));
        }
    }

    /// Does what the number in a box says.
    fn take(&mut self, of: Of, a: &Entity<Amount>, cx: &mut Context<Self>) {
        let v = match a.read(cx).changed(cx) {
            Ok(Some(v)) => v,
            Ok(None) => return,
            Err(wrong) => {
                self.problem = Some(wrong);
                a.update(cx, |a, cx| a.revert(cx));
                return cx.notify();
            }
        };
        a.update(cx, |a, cx| a.set(a.measure(), Some(v), cx));
        let Some((desk, _)) = &self.desk else { return };
        desk.clone().update(cx, |d: &mut Desk, cx| {
            // Where the paragraph begins is where a hanging first line does.
            let hangs = d.session().borrow().look().para(|p| p.first).unwrap_or(0.0).min(0.0);
            let act = match of {
                Of::Left => Act::Paras(vec![ParaChange::Left(v - hangs)]),
                Of::Right => Act::Paras(vec![ParaChange::Right(v)]),
                Of::Before => Act::Paras(vec![ParaChange::Before(v)]),
                Of::After => Act::Paras(vec![ParaChange::After(v)]),
                Of::Header => here(PageChange::HeaderFrom(v)),
                Of::Footer => here(PageChange::FooterFrom(v)),
                Of::Height => Act::PictureHeight(v),
                Of::Width => Act::PictureWidth(v),
                Of::Row => {
                    let exact = d.session().borrow().table_look().is_some_and(|t| t.exact);
                    let height = if exact { RowHeight::Exact(v) } else { RowHeight::AtLeast(v) };
                    Act::Table(TableChange::RowHeight(height))
                }
                Of::Column => Act::Table(TableChange::ColumnWidth(v)),
            };
            d.run(&act, cx);
        });
    }
}
