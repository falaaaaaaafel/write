//! Lines around text and cells: what they look like, and the list that puts them there.
use crate::{
    act::Act,
    home::drawn_line,
    kit::icon,
    paint::{hair, stroke},
    popup::{Item, Pick},
    size::px,
    theme::{on_page, page_color, theme},
};
use gpui::{AnyElement, Pixels, Window, div, prelude::*};
use std::rc::Rc;
use write_doc::{
    Edge, Line,
    format::{Border, LineStyle},
    theme::Paint,
};
use write_session::{Frame, Framed, Session};

/// What the lines look like that are put around something. Without a style, those of cells go.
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
    /// The line for cells, or none to take theirs away.
    pub fn line(&self) -> Option<Line> {
        self.style.map(|style| Line { style, width: self.width, color: self.color })
    }

    /// The line for anything else, where there is always one.
    pub fn stroke(&self) -> Line {
        Line { style: self.style.unwrap_or(LineStyle::Single), width: self.width, color: self.color }
    }
}

pub(crate) const STYLES: [(Option<LineStyle>, &str); 7] = [
    (None, "No Line"),
    (Some(LineStyle::Single), "Single"),
    (Some(LineStyle::Double), "Double"),
    (Some(LineStyle::Dotted), "Dotted"),
    (Some(LineStyle::Dashed), "Dashed"),
    (Some(LineStyle::DotDash), "Dot-Dash"),
    (Some(LineStyle::Wave), "Wave"),
];

pub(crate) const WIDTHS: [(f32, &str); 9] = [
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

/// The lines that can be put around something, and with a gap between what belongs together.
pub(crate) const EDGES: [&[(Edge, &str, &str)]; 3] = [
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

pub(crate) fn draw_line(b: Border, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>, w: &mut Window) {
    let ink = b.color.map_or(on_page().text, page_color);
    // Thin lines still show, and thick ones leave room for the rest.
    let (thick, style) = match b.style {
        _ if b.bars().len() > 1 => (1.6, LineStyle::Single),
        style => (b.width.clamp(0.75, 1.6), style),
    };
    stroke(from, to, px(thick).max(hair(w)), style, ink, w);
}

/// A line of the pen next to what it is called.
pub(crate) fn pen_row(name: &'static str, style: Option<LineStyle>, thick: f32) -> AnyElement {
    let sample = style.map(|s| drawn_line(s, thick, theme().text).w(px(84.0)).h(px(10.0)));
    div().flex_1().flex().items_center().gap(px(16.0)).child(div().w(px(84.0)).child(name)).children(sample).into_any()
}

/// Whether a line that there is looks like this one.
pub(crate) fn alike(there: Option<Option<Border>>, line: &Line) -> bool {
    there.flatten().is_some_and(|b| {
        b.style == line.style && (b.width - line.width).abs() < 0.01 && b.color == line.color.map(|p| p.rgb)
    })
}

/// The lines that what is selected has now. A line at one side of letters is that of their paragraph.
pub(crate) fn frames(s: &Session) -> impl Fn(Edge) -> Frame {
    let what = s.framed();
    let (own, around) = (s.frame(what), if what == Framed::Letters { Framed::Paragraphs } else { what });
    let around = s.frame(around);
    move |e| if matches!(e, Edge::All | Edge::Outside) { own.clone() } else { around.clone() }
}

/// What a button for lines does: it draws them, or takes them away when they are there.
pub(crate) fn turn(edge: Edge, there: bool, pen: &Pen) -> Act {
    Act::Lines(edge, (!there).then(|| pen.stroke()))
}

/// The list of lines to put around what is selected.
pub(crate) fn border_items(s: &Session, pen: &Pen) -> Vec<Item> {
    let frames = frames(s);
    let put = |(edge, image, name): (Edge, &'static str, &'static str)| {
        let frame = frames(edge);
        let on = alike(frame.line(edge), &pen.stroke());
        frame.has(edge).then(|| row(image, name, turn(edge, on, pen), on))
    };
    let [sides, many, inside] = EDGES.map(|part| part.iter().copied().filter_map(put).collect::<Vec<_>>());
    let none = row("border-none", "No Border", Act::Lines(Edge::All, None), false);
    let mut out = sides;
    out.extend([Item::Line, none]);
    out.extend(many);
    if !inside.is_empty() {
        out.push(Item::Line);
        out.extend(inside);
    }
    let rule = row("minus", "Horizontal Line", Act::Rule, false);
    out.extend([Item::Line, rule, row("border-outside", DIALOG, Act::Frame, false)]);
    out
}

/// Leads to all that can be said about lines.
const DIALOG: &str = "Borders and Shading…";

/// The same from a list without marks.
pub(crate) fn dialog() -> Item {
    Item::act("border-outside", theme().blue, DIALOG, Act::Frame, true)
}

/// A choice with an image, and a mark when it is there already.
fn row(image: &'static str, name: &'static str, act: Act, on: bool) -> Item {
    let tone = theme().blue;
    let face =
        move || div().flex().items_center().gap(px(12.0)).child(icon(image, 18.0, tone)).child(name).into_any_element();
    Item::Row(Pick { name: name.into(), face: Rc::new(face), act, more: None, on })
}
