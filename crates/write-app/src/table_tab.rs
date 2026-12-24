//! The tabs for the table with the caret, their lists, and asking for a number of cells.
use crate::{
    act::{Act, Drop},
    amount::{Amount, Confirmed, Measure},
    dialog::{Deed, Form},
    home::drawn_line,
    kit::{bare, card, flag, group, icon, line, mark, mark_of, press, press_told, shelf, small, unfolder},
    pages::{column, row_of},
    paint::{ink, stroke},
    popup::{Item, Pick},
    ribbon::room,
    theme::{color, theme},
    window::Shell,
};
use gpui::{
    AnyElement, AnyView, App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Pixels,
    Render, SharedString, Subscription, Toggled, Window, canvas, div, fill, point, prelude::*, px, size,
};
use std::rc::Rc;
use write_doc::{
    format::{Align, Border, LineStyle, VAlign},
    table::{AutoFit, Edge, Line, Parts, StyleGroup, TableChange, TableStyle},
    theme::Paint,
};
use write_session::{Error, Session, Unit};

/// What the lines look like that are put on cells. Without a style, the lines go.
#[derive(Clone)]
pub struct Pen {
    pub style: Option<LineStyle>,
    pub width: f32,
    pub color: Option<Paint>,
}

impl Default for Pen {
    fn default() -> Self {
        Pen { style: Some(LineStyle::Single), width: 0.5, color: None }
    }
}

impl Pen {
    fn line(&self) -> Option<Line> {
        self.style.map(|style| Line { style, width: self.width, color: self.color })
    }
}

const STYLES: [(Option<LineStyle>, &str); 7] = [
    (None, "No Line"),
    (Some(LineStyle::Single), "Single"),
    (Some(LineStyle::Double), "Double"),
    (Some(LineStyle::Dotted), "Dotted"),
    (Some(LineStyle::Dashed), "Dashed"),
    (Some(LineStyle::DotDash), "Dot-Dash"),
    (Some(LineStyle::Wave), "Wave"),
];

const WIDTHS: [(f32, &str); 9] = [
    (0.25, "¼ pt"),
    (0.5, "½ pt"),
    (0.75, "¾ pt"),
    (1.0, "1 pt"),
    (1.5, "1½ pt"),
    (2.25, "2¼ pt"),
    (3.0, "3 pt"),
    (4.5, "4½ pt"),
    (6.0, "6 pt"),
];

/// The lines that can be put on cells, and with a gap between what belongs together.
const EDGES: [&[(Edge, &str, &str)]; 3] = [
    &[
        (Edge::Bottom, "border-bottom", "Bottom Border"),
        (Edge::Top, "border-top", "Top Border"),
        (Edge::Left, "border-left", "Left Border"),
        (Edge::Right, "border-right", "Right Border"),
    ],
    &[
        (Edge::All, "border-all", "All Borders"),
        (Edge::Outside, "border-outside", "Outside Borders"),
        (Edge::Inside, "border-inside", "Inside Borders"),
    ],
    &[
        (Edge::InsideH, "border-inside-horizontal", "Inside Horizontal Border"),
        (Edge::InsideV, "border-inside-vertical", "Inside Vertical Border"),
    ],
];

type Place = (Align, &'static str, &'static str);
const PLACES: [(VAlign, [Place; 3]); 3] = [
    (
        VAlign::Top,
        [
            (Align::Left, "cell-top-left", "Align Top Left"),
            (Align::Center, "cell-top-center", "Align Top Center"),
            (Align::Right, "cell-top-right", "Align Top Right"),
        ],
    ),
    (
        VAlign::Center,
        [
            (Align::Left, "cell-middle-left", "Align Center Left"),
            (Align::Center, "cell-middle-center", "Align Center"),
            (Align::Right, "cell-middle-right", "Align Center Right"),
        ],
    ),
    (
        VAlign::Bottom,
        [
            (Align::Left, "cell-bottom-left", "Align Bottom Left"),
            (Align::Center, "cell-bottom-center", "Align Bottom Center"),
            (Align::Right, "cell-bottom-right", "Align Bottom Right"),
        ],
    ),
];

/// The most columns that a table can have, and the most rows that can be asked for at once.
const MOST: (f32, f32) = (63.0, 999.0);
/// The width of a style in the ribbon, and the size of its picture.
const CARD: f32 = 70.0;
const SAMPLE: (f32, f32) = (56.0, 46.0);

fn draw_line(b: Border, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>, w: &mut Window) {
    let ink = b.color.map_or(theme().text, color);
    // Thin lines still show, and thick ones leave room for the rest.
    let (thick, style) = match b.style {
        LineStyle::Double => (1.6, LineStyle::Single),
        style => (b.width.clamp(0.75, 1.6), style),
    };
    stroke(from, to, px(thick), style, ink, w);
}

/// A small table that looks like the style.
fn sample(style: &TableStyle) -> AnyElement {
    let rows = style.sample.clone();
    let draw = move |b: Bounds<Pixels>, (), w: &mut Window, _: &mut App| {
        let (high, wide) = (rows.len().max(1) as f32, rows.first().map_or(1, |r| r.len().max(1)) as f32);
        let (cell, t) = (size(b.size.width / wide, b.size.height / high), theme());
        let place = |x: usize, y: usize| b.origin + point(cell.width * x as f32, cell.height * y as f32);
        let cells = || rows.iter().enumerate().flat_map(|(y, r)| r.iter().enumerate().map(move |(x, c)| (x, y, c)));
        w.paint_quad(fill(b, t.surface));
        for (x, y, c) in cells() {
            if let Some(shade) = c.shade {
                w.paint_quad(fill(Bounds::new(place(x, y), cell), color(shade)));
            }
            // A word in the cell.
            let word = size(cell.width * 0.55, px(if c.bold { 2.0 } else { 1.25 }));
            let at = place(x, y) + point((cell.width - word.width) / 2.0, (cell.height - word.height) / 2.0);
            let ink = ink(c.ink, c.shade).opacity(if c.bold { 0.9 } else { 0.6 });
            w.paint_quad(fill(Bounds::new(at, word), ink));
        }
        for (x, y, c) in cells() {
            let lines = [
                (c.borders.top, (x, y), (x + 1, y)),
                (c.borders.left, (x, y), (x, y + 1)),
                (c.borders.bottom, (x, y + 1), (x + 1, y + 1)),
                (c.borders.right, (x + 1, y), (x + 1, y + 1)),
            ];
            for (line, from, to) in lines {
                if let Some(line) = line {
                    draw_line(line, place(from.0, from.1), place(to.0, to.1), w);
                }
            }
        }
    };
    let picture = canvas(|_, _, _| (), draw).w(px(SAMPLE.0)).h(px(SAMPLE.1)).flex_none();
    div().size_full().flex().items_center().justify_center().child(picture).into_any_element()
}

fn style_pick(style: &TableStyle, now: Option<&str>) -> Pick {
    let (own, name) = (style.clone(), &style.name);
    Pick {
        name: style.shown.clone().into(),
        face: Rc::new(move || sample(&own)),
        act: Act::Table(TableChange::Style(name.clone())),
        more: None,
        on: now == Some(&**name),
    }
}

/// A line of the pen next to what it is called.
fn pen_row(name: &'static str, style: Option<LineStyle>, thick: f32) -> AnyElement {
    let sample = style.map(|s| drawn_line(s, thick, theme().text).w(px(84.0)).h(px(10.0)));
    div().flex_1().flex().items_center().gap(px(16.0)).child(div().w(px(84.0)).child(name)).children(sample).into_any()
}

/// The menu for a table, at the mouse.
pub(crate) fn table_menu(s: &Session) -> Vec<Item> {
    let Some(look) = s.table_look() else { return vec![] };
    let t = theme();
    let act = |image, name, change| Item::act(image, t.green, name, Act::Table(change), true);
    let gone = |name, change| Item::act("trash", t.rose, name, Act::Table(change), true);
    vec![
        act("rows-plus-top", "Insert Row Above", TableChange::InsertRows { after: false }),
        act("rows-plus-bottom", "Insert Row Below", TableChange::InsertRows { after: true }),
        act("columns-plus-left", "Insert Column to the Left", TableChange::InsertColumns { after: false }),
        act("columns-plus-right", "Insert Column to the Right", TableChange::InsertColumns { after: true }),
        Item::Line,
        gone("Delete Rows", TableChange::DeleteRows),
        gone("Delete Columns", TableChange::DeleteColumns),
        gone("Delete Table", TableChange::DeleteTable),
        Item::Line,
        match look.cells {
            0 | 1 => Item::act("square-split-horizontal", t.violet, "Split Cells…", Act::SplitCells, true),
            _ => Item::act("arrows-merge", t.violet, "Merge Cells", Act::Table(TableChange::Merge), true),
        },
        Item::Line,
    ]
}

impl Shell {
    /// The lists of the tabs for tables, and the one that puts a table in.
    pub(crate) fn table_items(&self, of: Drop, s: &Session, cx: &mut Context<Self>) -> Vec<Item> {
        let (t, pen) = (theme(), self.home.pen.clone());
        let act = |image, name, act| Item::act(image, t.green, name, act, true);
        match of {
            Drop::Table => {
                let give = |columns, rows| {
                    (SharedString::from(format!("{columns} × {rows} Table")), Act::InsertTable(columns, rows))
                };
                vec![
                    Item::Squares("Insert a Table", (10, 8), give),
                    Item::Line,
                    act("table", "Insert Table…", Act::TableSize),
                ]
            }
            Drop::SelectCells => vec![
                act("square", "Select Cell", Act::SelectCells(Unit::Cell)),
                act("columns", "Select Column", Act::SelectCells(Unit::Column)),
                act("rows", "Select Row", Act::SelectCells(Unit::Row)),
                act("table", "Select Table", Act::SelectCells(Unit::Table)),
            ],
            Drop::DeleteCells => {
                let gone = |image, name, change| Item::act(image, t.rose, name, Act::Table(change), true);
                vec![
                    gone("columns", "Delete Columns", TableChange::DeleteColumns),
                    gone("rows", "Delete Rows", TableChange::DeleteRows),
                    gone("table", "Delete Table", TableChange::DeleteTable),
                ]
            }
            Drop::AutoFit => {
                let fit = |image, name, to| act(image, name, Act::Table(TableChange::Fit(to)));
                vec![
                    fit("arrows-in-line-horizontal", "AutoFit Contents", AutoFit::Contents),
                    fit("arrows-out-line-horizontal", "AutoFit Window", AutoFit::Window),
                    fit("columns", "Fixed Column Width", AutoFit::Fixed),
                ]
            }
            Drop::TableStyles => {
                let Some(look) = s.table_look() else { return vec![] };
                let all = s.table_styles(look.parts);
                let groups = [
                    (StyleGroup::Own, "In This Document"),
                    (StyleGroup::Plain, "Plain Tables"),
                    (StyleGroup::Grid, "Grid Tables"),
                    (StyleGroup::List, "List Tables"),
                ];
                let mut items = vec![Item::Title];
                for (of, head) in groups {
                    let of = all.iter().filter(|s| s.group == of);
                    let picks: Vec<_> = of.map(|s| style_pick(s, look.style.as_deref())).collect();
                    if !picks.is_empty() {
                        items.extend([Item::Head(head), Item::Grid(7, (CARD, 60.0), 4.0, picks)]);
                    }
                }
                items
            }
            Drop::Shading => self.colors(of, "No Color", s.table_look().and_then(|l| l.shade), s, cx),
            Drop::PenColor => self.colors(of, "Automatic", Some(pen.color.map(|c| c.rgb)), s, cx),
            Drop::PenStyle => STYLES
                .into_iter()
                .map(|(style, name)| {
                    Item::Row(Pick {
                        name: name.into(),
                        face: Rc::new(move || pen_row(name, style, 1.25)),
                        act: Act::PenStyle(style),
                        more: None,
                        on: pen.style == style,
                    })
                })
                .collect(),
            Drop::PenWidth => WIDTHS
                .into_iter()
                .map(|(width, name)| {
                    Item::Row(Pick {
                        name: name.into(),
                        face: Rc::new(move || pen_row(name, Some(LineStyle::Single), width * 4.0 / 3.0)),
                        act: Act::PenWidth(width),
                        more: None,
                        on: pen.width == width,
                    })
                })
                .collect(),
            Drop::Borders => {
                let put = |(edge, image, name): (Edge, &'static str, &'static str)| {
                    Item::act(image, t.blue, name, Act::Table(TableChange::Lines(edge, pen.line())), true)
                };
                let none = Act::Table(TableChange::Lines(Edge::All, None));
                let none = Item::act("border-none", t.blue, "No Border", none, true);
                let [sides, many, inside] = EDGES.map(|part| part.iter().copied().map(put));
                sides.chain([Item::Line, none]).chain(many).chain([Item::Line]).chain(inside).collect()
            }
            // The lists of other tabs.
            _ => vec![],
        }
    }

    /// A box that shows what a list has now, and opens it.
    fn pen_box(&self, of: Drop, wide: f32, now: SharedString, face: AnyElement) -> gpui::Div {
        let (t, name, open) = (theme(), of.name(), self.menu.as_ref().is_some_and(|m| m.of == Some(of)));
        let button = press_told(name, name.into(), format!("{name}: {now}").into(), Act::Drop(of), true)
            .aria_value(now)
            .aria_expanded(open)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .w(px(wide))
            .h(px(30.0))
            .px(px(11.0))
            .rounded_full()
            .bg(if open { t.chosen } else { t.fill })
            .hover(|s| s.bg(t.chosen))
            .child(face)
            .child(icon("caret-down", 10.0, t.quiet));
        crate::home::spotted(button, of, &self.home.spots)
    }

    pub(crate) fn table_design_tab(&self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (t, pen) = (theme(), &self.home.pen);
        let now = self.session(cx, |s| {
            let look = s.table_look()?;
            Some((s.table_styles(look.parts), look, pen.color.map(|c| Shell::paint_name(c, s))))
        });
        let Some((styles, look, color_name)) = now.flatten() else { return div().into_any_element() };
        let had = look.parts;
        let part = |name, on, parts| flag(name, on, Act::Table(TableChange::Parts(parts)));
        let options = |all: [gpui::Stateful<gpui::Div>; 3]| column().gap(px(3.0)).children(all);
        let options = div()
            .flex()
            .gap(px(14.0))
            .px(px(4.0))
            .child(options([
                part("Header Row", had.header, Parts { header: !had.header, ..had }),
                part("Total Row", had.total, Parts { total: !had.total, ..had }),
                part("Banded Rows", had.rows, Parts { rows: !had.rows, ..had }),
            ]))
            .child(options([
                part("First Column", had.first, Parts { first: !had.first, ..had }),
                part("Last Column", had.last, Parts { last: !had.last, ..had }),
                part("Banded Columns", had.columns, Parts { columns: !had.columns, ..had }),
            ]));

        // Those next to the style there is now are in sight, as many as there is room for.
        let cards = ((room(w) - 742.0) / (CARD + 6.0)).floor().max(3.0) as usize;
        let at = styles.iter().position(|s| Some(&s.name) == look.style.as_ref()).unwrap_or(0) / cards * cards;
        let shown = styles.iter().enumerate().skip(at).take(cards).map(|(i, style)| {
            let on = look.style.as_ref() == Some(&style.name);
            press(("table-style", i), style.shown.clone(), Act::Table(TableChange::Style(style.name.clone())), true)
                .flex_none()
                .w(px(CARD))
                .h(px(70.0))
                .aria_toggled(on.into())
                .rounded(px(14.0))
                .bg(if on { t.chosen } else { t.fill })
                .when(on, |d| d.border_color(t.chosen_edge))
                .hover(|s| s.bg(t.chosen))
                .active(|s| s.bg(t.press))
                .child(sample(style))
        });
        let open = self.menu.as_ref().is_some_and(|m| m.of == Some(Drop::TableStyles));
        let more = unfolder(Drop::TableStyles, open).w(px(20.0)).h(px(70.0));
        let gallery = div().flex().items_center().gap(px(6.0)).children(shown).child(more);

        let ink = pen.color.as_ref().map_or(t.text, |c| color(c.rgb));
        let line = match pen.style {
            Some(style) => drawn_line(style, 1.25, ink).w(px(72.0)).h(px(10.0)).into_any_element(),
            None => div().child("No Line").into_any_element(),
        };
        let style = STYLES.iter().find(|s| s.0 == pen.style).map_or("", |s| s.1);
        let width = WIDTHS.iter().find(|w| w.0 == pen.width).map_or("", |w| w.1);
        let dot = div().size(px(16.0)).flex_none().rounded_full().bg(ink);
        let pen = column().gap(px(8.0)).child(self.pen_box(Drop::PenStyle, 136.0, style.into(), line)).child(
            div()
                .flex()
                .gap(px(6.0))
                .child(self.pen_box(Drop::PenWidth, 74.0, width.into(), div().child(width).into_any()))
                .child(self.pen_box(Drop::PenColor, 56.0, color_name.unwrap_or("Automatic".into()), dot.into_any())),
        );
        shelf()
            .child(group("Style Options", options))
            .child(group("Table Styles", crate::home::spotted(gallery, Drop::TableStyles, &self.home.spots)))
            .child(group("Shading", self.opener("paint-bucket", t.amber, Drop::Shading)))
            .child(group(
                "Borders",
                div().flex().items_center().gap(px(6.0)).child(pen).child(self.opener(
                    "border-all",
                    t.blue,
                    Drop::Borders,
                )),
            ))
            .into_any_element()
    }

    pub(crate) fn table_layout_tab(&self, w: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let Some(look) = self.session(cx, |s| s.table_look()).flatten() else { return div().into_any_element() };
        let row = || div().flex().items_center().gap(px(2.0));
        let act = |image, tone, name, change, on| small(image, tone, name, Act::Table(change), on);
        // In narrow windows some buttons are only a picture.
        let room = room(w);
        let brief = |least: f32, image, name, change, on| match room >= least {
            true => act(image, t.green, name, change, on),
            false => bare(image, t.green, name, Act::Table(change), on),
        };
        let head = look.header == Some(true);
        let repeat = brief(
            1200.0,
            "repeat",
            "Repeat Header Rows",
            TableChange::Header(!head),
            // Only rows from the first one on can come back.
            look.header.is_some(),
        )
        .aria_toggled(if head { Toggled::True } else { Toggled::False })
        .when(head, |d| d.bg(t.chosen));
        let place = |image, name, to| mark(image, t.green, name, Act::Table(TableChange::Place(to)), look.place == to);
        let places = row()
            .px(px(4.0))
            .child(place("align-left-simple", "Align Table Left", Align::Left))
            .child(place("align-center-horizontal-simple", "Center Table", Align::Center))
            .child(place("align-right-simple", "Align Table Right", Align::Right));
        let (rows, columns) = (|after| TableChange::InsertRows { after }, |after| TableChange::InsertColumns { after });
        let nine = PLACES.into_iter().map(|(down, across)| {
            row().children(across.into_iter().map(|(across, image, name)| {
                let on = look.align == Some((across, down));
                mark_of(24.0, image, t.blue, name, Act::AlignCells(across, down), on)
            }))
        });
        shelf()
            .child(group(
                "Table",
                row()
                    .child(self.opener("cursor-click", t.green, Drop::SelectCells))
                    .child(column().items_start().child(repeat).child(places)),
            ))
            .child(group(
                "Rows & Columns",
                row()
                    .child(self.opener("trash", t.rose, Drop::DeleteCells))
                    .child(
                        column()
                            .items_start()
                            .child(brief(1125.0, "rows-plus-top", "Insert Above", rows(false), true))
                            .child(brief(1125.0, "rows-plus-bottom", "Insert Below", rows(true), true)),
                    )
                    .child(
                        column()
                            .items_start()
                            .child(brief(1125.0, "columns-plus-left", "Insert Left", columns(false), true))
                            .child(brief(1125.0, "columns-plus-right", "Insert Right", columns(true), true)),
                    ),
            ))
            .child(group(
                "Merge",
                column()
                    .gap(px(0.0))
                    .items_start()
                    .child(act("arrows-merge", t.violet, "Merge Cells", TableChange::Merge, look.cells > 1).h(px(24.0)))
                    .child(
                        small("square-split-horizontal", t.violet, "Split Cells…", Act::SplitCells, true).h(px(24.0)),
                    )
                    .child(
                        act(
                            "split-vertical",
                            t.violet,
                            "Split Table",
                            TableChange::SplitTable,
                            look.range.rows.start > 0,
                        )
                        .h(px(24.0)),
                    ),
            ))
            .child(group(
                "Cell Size",
                row()
                    .child(self.opener("arrows-in-line-horizontal", t.green, Drop::AutoFit))
                    .child(
                        column()
                            .px(px(6.0))
                            .w(px(188.0))
                            .child(row_of("arrows-vertical", "Height", &self.boxes.row))
                            .child(row_of("arrows-horizontal", "Width", &self.boxes.column)),
                    )
                    .child(
                        column()
                            .items_start()
                            .child(brief(1331.0, "rows", "Distribute Rows", TableChange::ShareRows, look.rows > 1))
                            .child(brief(
                                1331.0,
                                "columns",
                                "Distribute Columns",
                                TableChange::ShareColumns,
                                look.columns > 1,
                            )),
                    ),
            ))
            .child(group("Alignment", column().gap(px(0.0)).children(nine)))
            .into_any_element()
    }
}

/// Makes so many columns and rows.
pub(crate) type Making = fn(&mut Session, usize, usize) -> Result<(), Error>;

/// Asks how many columns and rows there are to be.
pub(crate) struct CountForm {
    columns: Entity<Amount>,
    rows: Entity<Amount>,
    make: Making,
    _watch: [Subscription; 2],
}

impl EventEmitter<Confirmed> for CountForm {}

impl CountForm {
    /// A form with so many columns and rows in it to begin with.
    pub fn new(now: (usize, usize), make: Making, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut amount = |name, most, now: usize| {
            cx.new(|cx| Amount::new(name, Measure::Count, (1.0, most), Some(now as f32), w, cx))
        };
        let (columns, rows) = (amount("Columns", MOST.0, now.0), amount("Rows", MOST.1, now.1));
        let watch = [&columns, &rows].map(|a| cx.subscribe(a, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        CountForm { columns, rows, make, _watch: watch }
    }
}

impl Focusable for CountForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.columns.focus_handle(cx)
    }
}

impl Render for CountForm {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let amount = |name, a: &Entity<Amount>| line(name, div().w(px(104.0)).child(a.clone())).into_any_element();
        card(None, vec![amount("Columns", &self.columns), amount("Rows", &self.rows)])
    }
}

impl Form for Entity<CountForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (340.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let count = |a: &Entity<Amount>| Ok::<_, SharedString>(a.read(cx).given(cx)? as usize);
        let (columns, rows, make) = (count(&f.columns)?, count(&f.rows)?, f.make);
        Ok(Some(Deed::change(move |s| make(s, columns, rows))))
    }
}
