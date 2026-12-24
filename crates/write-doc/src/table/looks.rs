//! How tables look: widths and heights, lines, and colours behind cells.
use super::{
    CellRange,
    change::{LEAST, Laid, Plan, TableChange, Widths},
    meet,
};
use crate::{
    format::{Align, LineStyle, Merge, RowHeight, StyleMarks},
    model::Props,
    order,
    theme::Paint,
    xml::{El, Node},
};
use std::ops::Range;

/// What decides how wide the columns are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoFit {
    /// The longest lines of text.
    Contents,
    /// The room between the margins.
    Window,
    /// Nothing but the widths that were set.
    Fixed,
}

/// Which lines of the selected cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    All,
    Outside,
    Inside,
    InsideH,
    InsideV,
    Top,
    Bottom,
    Left,
    Right,
}

/// A line around cells. Its width is in points, and without a colour it is that of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub style: LineStyle,
    pub width: f32,
    pub color: Option<Paint>,
}

const SIDES: [&str; 6] = ["w:top", "w:left", "w:bottom", "w:right", "w:insideH", "w:insideV"];
/// Files that start from the beginning of lines have other names for the same sides.
const SAME: [(&str, &str); 2] = [("w:left", "w:start"), ("w:right", "w:end")];

fn other(side: &str) -> Option<&'static str> {
    SAME.iter().find(|s| s.0 == side).map(|s| s.1)
}

impl Edge {
    fn has(self, side: &str) -> bool {
        let inside = side.starts_with("w:inside");
        match self {
            Edge::All => true,
            Edge::Outside => !inside,
            Edge::Inside => inside,
            Edge::InsideH => side == "w:insideH",
            Edge::InsideV => side == "w:insideV",
            Edge::Top => side == "w:top",
            Edge::Bottom => side == "w:bottom",
            Edge::Left => side == "w:left",
            Edge::Right => side == "w:right",
        }
    }
}

impl Line {
    fn element(&self, name: &str) -> El {
        let style = match self.style {
            LineStyle::Single => "single",
            LineStyle::Double => "double",
            LineStyle::Dotted => "dotted",
            LineStyle::Dashed => "dashed",
            LineStyle::DotDash => "dotDash",
            LineStyle::Wave => "wave",
        };
        let e = match &self.color {
            Some(c) => c.element(name, "w:color"),
            None => El::new(name).with("w:color", "auto"),
        };
        e.with("w:val", style).with("w:sz", format!("{:.0}", self.width * 8.0)).with("w:space", "0")
    }
}

/// Sets one side in the list of lines under `key`, or takes away what it says about that side.
fn set_side(props: &mut Props, key: &str, side: &str, to: Option<El>) {
    let mut all = props.el(key).unwrap_or_else(|| El::new(&format!("w:{key}")));
    let names = [Some(side), other(side)];
    let old = names.into_iter().flatten().find(|n| all.get(n).is_some());
    let name = old.unwrap_or(side).to_string();
    all.kids.retain(|k| !matches!(k, Node::El(k) if names.contains(&Some(k.name.as_str()))));
    if let Some(mut line) = to {
        line.name = name;
        order::place(&mut all, line, order::SIDES);
    }
    *props = props.with(key, (!all.kids.is_empty()).then(|| all.to_string()).as_deref());
}

impl Plan {
    /// The columns between the lines at which a cell begins or ends in some rows and columns.
    fn parts(&self, rows: Range<usize>, columns: &Range<usize>) -> Vec<Range<usize>> {
        let cells = self.rows[rows].iter().flat_map(|r| &r.cells);
        let mut lines: Vec<usize> = cells.flat_map(|c| [c.columns.start, c.columns.end]).collect();
        lines.retain(|l| *l > columns.start && *l < columns.end);
        lines.extend([columns.start, columns.end]);
        lines.sort_unstable();
        lines.dedup();
        lines.windows(2).map(|l| l[0]..l[1]).collect()
    }

    /// Gives some columns a width together.
    fn widen(&mut self, columns: Range<usize>, to: f32) {
        self.say = Widths::Points;
        if columns.len() == 1 {
            self.widths[columns.start] = to.max(LEAST);
            return;
        }
        let some = &mut self.widths[columns];
        let by = to / some.iter().sum::<f32>();
        some.iter_mut().for_each(|w| *w = (*w * by).max(LEAST));
    }

    /// Changes how the table looks. Its cells stay what they are.
    pub fn dress(&mut self, range: &CellRange, change: &TableChange, laid: &Laid, marks: StyleMarks) {
        let (mut rows, columns) = (range.rows.clone(), range.columns.clone());
        match change {
            TableChange::ColumnWidth(w) => {
                self.parts(rows, &columns).into_iter().for_each(|c| self.widen(c, w * 20.0));
            }
            TableChange::MoveLine { line, by } => {
                let Some(before) = line.checked_sub(1).filter(|l| *l < self.widths.len()) else { return };
                let mut by = (by * 20.0).max(LEAST - self.widths[before]);
                if let Some(next) = self.widths.get_mut(*line) {
                    by = by.min(*next - LEAST);
                    *next -= by;
                }
                self.widths[before] += by;
                self.say = Widths::Points;
            }
            TableChange::ShareColumns => {
                let mut parts = self.parts(rows, &columns);
                if parts.len() < 2 {
                    parts = self.parts(0..self.rows.len(), &(0..self.widths.len()));
                }
                let all = parts.first().map_or(0, |p| p.start)..parts.last().map_or(0, |p| p.end);
                let each = self.widths[all].iter().sum::<f32>() / parts.len() as f32;
                parts.into_iter().for_each(|p| self.widen(p, each));
            }
            TableChange::ShareRows => {
                if rows.len() < 2 {
                    rows = 0..self.rows.len();
                }
                // Those that do not show have no height.
                let some = || laid.rows.get(rows.clone()).unwrap_or_default().iter().filter(|r| r.height > 0.0);
                let each = some().map(|r| r.height).sum::<f32>() / some().count().max(1) as f32;
                let height = some().map(|r| r.least).fold(each, f32::max);
                self.rows[rows].iter_mut().for_each(|r| set_height(&mut r.props, RowHeight::AtLeast(height)));
            }
            TableChange::RowHeight(h) => self.rows[rows].iter_mut().for_each(|r| set_height(&mut r.props, *h)),
            TableChange::Fit(fit) => {
                let fixed = (*fit == AutoFit::Fixed).then_some("<w:tblLayout w:type=\"fixed\"/>");
                self.props = self.props.with("tblLayout", fixed);
                self.say = match fit {
                    AutoFit::Contents => Widths::Auto,
                    AutoFit::Window => Widths::Parts,
                    AutoFit::Fixed => Widths::Points,
                };
            }
            TableChange::Header(on) => {
                let rows = if *on { 0..rows.end } else { rows.start..self.rows.len() };
                let mark = on.then_some("<w:tblHeader/>");
                self.rows[rows].iter_mut().for_each(|r| r.props = r.props.with("tblHeader", mark));
            }
            TableChange::Shade(color) => {
                let shade = match color {
                    Some(c) => Some(c.fill("w:shd").with("w:val", "clear").with("w:color", "auto").to_string()),
                    // Without a word about it, the colour of the style shows.
                    None if marks.shades => {
                        Some("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"auto\"/>".to_string())
                    }
                    None => None,
                };
                for c in self.rows[rows].iter_mut().flat_map(|r| &mut r.cells) {
                    if meet(&c.columns, &columns) {
                        c.props = c.props.with("shd", shade.as_deref());
                    }
                }
            }
            TableChange::Place(align) => {
                let side = match align {
                    Align::Center => Some("center"),
                    Align::Right => Some("right"),
                    _ => None,
                };
                let xml = side.map(|s| format!("<w:jc w:val=\"{s}\"/>"));
                self.props = self.props.with("jc", xml.as_deref());
                // A table with text around it has a place of its own.
                if let Some(mut own) = self.props.el("tblpPr") {
                    own.unset("w:tblpX");
                    own.set("w:tblpXSpec", side.unwrap_or("left"));
                    self.props = self.props.with("tblpPr", Some(&own.to_string()));
                }
            }
            TableChange::Parts(parts) => {
                self.props = self.props.with("tblLook", Some(&parts.element().to_string()));
            }
            TableChange::Lines(edge, line) => self.lines(range, *edge, line.as_ref(), marks.lines),
            // These are about what the table is made of, or its style.
            TableChange::InsertRows { .. }
            | TableChange::InsertColumns { .. }
            | TableChange::DeleteRows
            | TableChange::DeleteColumns
            | TableChange::DeleteTable
            | TableChange::Merge
            | TableChange::Split { .. }
            | TableChange::SplitTable
            | TableChange::Style(_) => {}
        }
    }

    /// Gives the table a style by id. What it said itself about lines and colours goes, so that those of
    /// the style show.
    pub fn take_style(&mut self, id: &str) {
        let style = El::new("w:tblStyle").with("w:val", id).to_string();
        self.props = self.props.with("tblStyle", Some(&style)).with("tblBorders", None).with("shd", None);
        for c in self.rows.iter_mut().flat_map(|r| &mut r.cells) {
            c.props = c.props.with("tcBorders", None).with("shd", None);
        }
    }

    fn lines(&mut self, range: &CellRange, edge: Edge, line: Option<&Line>, by_cell: bool) {
        let (rows, columns) = (range.rows.clone(), range.columns.clone());
        let said =
            |none: &str, side: &str| Some(line.map_or_else(|| El::new(side).with("w:val", none), |l| l.element(side)));
        let whole = rows == (0..self.rows.len()) && columns == (0..self.widths.len());
        if whole {
            for side in SIDES.into_iter().filter(|s| edge.has(s)) {
                set_side(&mut self.props, "tblBorders", side, said("none", side));
            }
        }
        // The table says it for all cells, unless its style says something else about some of them.
        let of_cells = |side: &str| if whole && !by_cell { None } else { said("nil", side) };
        let last = self.rows.len();
        for r in rows.start.saturating_sub(1)..(rows.end + 1).min(last) {
            for n in 0..self.rows[r].cells.len() {
                let c = &self.rows[r].cells[n];
                let (from, to) = (c.columns.start, c.columns.end);
                let below = self.rows.get(r + 1).and_then(|b| b.at(from));
                let ends = below.is_none_or(|b| b.merge != Merge::Continue);
                let begins = c.merge != Merge::Continue;
                let inside = rows.contains(&r);
                let across = from < columns.end && to > columns.start;
                let mut sides: Vec<&str> = vec![];
                if inside && across {
                    let inner_or = |outer: bool, side: &'static str, inner: &str| {
                        edge.has(if outer { side } else { inner }).then_some(side)
                    };
                    if begins {
                        sides.extend(inner_or(r == rows.start, "w:top", "w:insideH"));
                    }
                    if ends {
                        sides.extend(inner_or(r + 1 == rows.end, "w:bottom", "w:insideH"));
                    }
                    sides.extend(inner_or(from <= columns.start, "w:left", "w:insideV"));
                    sides.extend(inner_or(to >= columns.end, "w:right", "w:insideV"));
                } else if inside {
                    // Cells beside the selected ones say the same about the line between them.
                    sides.extend((to == columns.start && edge.has("w:left")).then_some("w:right"));
                    sides.extend((from == columns.end && edge.has("w:right")).then_some("w:left"));
                } else if from >= columns.start && to <= columns.end {
                    let (side, edges) = if r < rows.start { ("w:bottom", "w:top") } else { ("w:top", "w:bottom") };
                    sides.extend(edge.has(edges).then_some(side));
                }
                for side in sides {
                    set_side(&mut self.rows[r].cells[n].props, "tcBorders", side, of_cells(side));
                }
            }
        }
    }
}

fn set_height(row: &mut Props, height: RowHeight) {
    let (h, rule) = match height {
        RowHeight::Auto => return *row = row.with("trHeight", None),
        RowHeight::AtLeast(h) => (h, "atLeast"),
        RowHeight::Exact(h) => (h, "exact"),
    };
    // Higher than any paper.
    let h = h.clamp(1.0, 1584.0) * 20.0;
    *row = row.with("trHeight", Some(&format!("<w:trHeight w:val=\"{h:.0}\" w:hRule=\"{rule}\"/>")));
}
