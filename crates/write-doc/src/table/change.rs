//! Changing tables: rows, columns and cells that come, go and join.
//!
//! A change is worked out on a plan of the table first, where every cell knows its columns. Writing the
//! plan then keeps everything in step that a file says more than once: how many columns a cell covers,
//! which cells it is merged with, and the widths.
use crate::{
    Clip, Edge, Editor, Error, Line, Result,
    edit::{Pos, Selection},
    format::{Align, Formats, Merge, RowHeight, twips},
    model::*,
    order,
    table::{
        CellRange, Grid, GridCell, GridRow, Place, ends, grid_xml, is_gone, looks::AutoFit, meet, span, styles::Parts,
        widths_of,
    },
    theme::Paint,
};
use std::{collections::HashSet, ops::Range, sync::Arc};

/// Something to do with the selected cells, or with their rows, columns or table. What says nothing
/// about how much is for all that are selected, and with only a caret for the cell it is in.
#[derive(Clone, Debug, PartialEq)]
pub enum TableChange {
    /// As many new rows as are selected, below them or above.
    InsertRows {
        after: bool,
    },
    /// As many new columns as are selected, to the right of them or to the left.
    InsertColumns {
        after: bool,
    },
    DeleteRows,
    DeleteColumns,
    DeleteTable,
    /// The selected cells become one, with the text of all.
    Merge,
    /// The selected cells become this many, after merging them if there are more than one.
    Split {
        columns: usize,
        rows: usize,
    },
    /// The row of the first selected cell and those below it become a table of their own.
    SplitTable,
    /// In points.
    ColumnWidth(f32),
    /// Moves the line after this many columns to the right. The column behind it gives what the other
    /// gets, and the last line makes the table wider.
    MoveLine {
        line: usize,
        by: f32,
    },
    RowHeight(RowHeight),
    /// The selected columns get one width, or all of them when it is only one that is selected.
    ShareColumns,
    ShareRows,
    Fit(AutoFit),
    /// Whether the rows from the first to the last selected one come back on every page.
    Header(bool),
    Lines(Edge, Option<Line>),
    Shade(Option<Paint>),
    /// Where the table stands between the margins.
    Place(Align),
    /// A style by its name in files, in place of the lines and colours that the table has now.
    Style(String),
    /// Which parts of the table its style makes stand out.
    Parts(Parts),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct LaidRow {
    pub height: f32,
    /// The height that its text takes.
    pub least: f32,
}

/// How a table is laid out now, in points. The file does not always say.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub columns: Vec<f32>,
    pub rows: Vec<LaidRow>,
    /// The width of the text around the table.
    pub room: f32,
    /// Whether its first column is on the right.
    pub bidi: bool,
}

impl TableChange {
    /// The same for a table whose first column is on the right. Its file calls the side where a row
    /// begins the left one.
    fn mirrored(&self) -> TableChange {
        match self {
            TableChange::InsertColumns { after } => TableChange::InsertColumns { after: !after },
            TableChange::MoveLine { line, by } => TableChange::MoveLine { line: *line, by: -by },
            TableChange::Lines(Edge::Left, line) => TableChange::Lines(Edge::Right, *line),
            TableChange::Lines(Edge::Right, line) => TableChange::Lines(Edge::Left, *line),
            other => other.clone(),
        }
    }
}

/// What the file is to say about the widths of cells.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(super) enum Widths {
    /// What it says now.
    Kept,
    /// The new widths, for cells that have one.
    New,
    /// The width of every cell.
    Points,
    /// As wide as the text needs.
    Auto,
    /// Parts of the width of the page.
    Parts,
}

#[derive(Clone, Debug)]
pub(super) struct Cell {
    /// None while it is new.
    id: Option<NodeId>,
    /// Without the number of its columns and what it is merged with.
    pub props: Props,
    pub columns: Range<usize>,
    pub merge: Merge,
    /// The properties of the paragraph in a new cell.
    para: Props,
    /// Cells that leave their text here.
    takes: Vec<NodeId>,
    /// Whether it covers something else than before.
    resized: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Row {
    id: Option<NodeId>,
    shell: String,
    pub props: Props,
    pub cells: Vec<Cell>,
}

pub(super) struct Plan {
    pub table: Arc<Group>,
    /// The properties of the table itself.
    pub props: Props,
    /// In twentieths of a point.
    pub widths: Vec<f32>,
    pub rows: Vec<Row>,
    pub say: Widths,
}

/// Marks of tracked changes and the like, which say something about one row or cell only.
const ONLY_ONCE: [&str; 7] = ["ins", "del", "trPrChange", "tcPrChange", "cellIns", "cellDel", "cellMerge"];

fn without(props: &Props, keys: &[&str]) -> Props {
    keys.iter().fold(props.clone(), |p, k| p.with(k, None))
}

/// The narrowest column that can still be seen and taken hold of, in points.
pub const NARROWEST: f32 = 10.0;
/// The same in twentieths of a point.
pub(super) const LEAST: f32 = NARROWEST * 20.0;

pub(super) fn dxa(name: &str, width: f32) -> String {
    format!("<w:{name} w:w=\"{width:.0}\" w:type=\"dxa\"/>")
}

impl Cell {
    /// A new cell that looks like this one.
    fn like(&self, columns: Range<usize>, merge: Merge) -> Cell {
        Cell {
            id: None,
            props: without(&self.props, &ONLY_ONCE),
            columns,
            merge,
            takes: vec![],
            para: self.para.clone(),
            resized: false,
        }
    }
    fn width(&self, widths: &[f32]) -> f32 {
        widths[self.columns.clone()].iter().sum()
    }
    /// What the file says about it.
    fn written(&self, widths: &[f32], say: Widths) -> Props {
        let merge = match self.merge {
            Merge::None => None,
            Merge::Start => Some("<w:vMerge w:val=\"restart\"/>"),
            Merge::Continue => Some("<w:vMerge/>"),
        };
        let props = span(&self.props, self.columns.len()).with("vMerge", merge);
        let open = self.props.el("tcW").is_none_or(|e| matches!(e.attr("w:type"), Some("auto" | "nil")));
        let say = if say == Widths::Kept && self.resized { Widths::New } else { say };
        let width = match say {
            Widths::Kept => return props,
            Widths::New if open => return props,
            Widths::Auto => "<w:tcW w:w=\"0\" w:type=\"auto\"/>".into(),
            Widths::New | Widths::Points => dxa("tcW", self.width(widths)),
            Widths::Parts => {
                let part = self.width(widths) / widths.iter().sum::<f32>();
                format!("<w:tcW w:w=\"{:.0}\" w:type=\"pct\"/>", part * 5000.0)
            }
        };
        props.with("tcW", Some(&width))
    }
}

impl Row {
    /// The cell that covers a column.
    pub fn at(&self, column: usize) -> Option<&Cell> {
        self.cells.iter().find(|c| c.columns.contains(&column))
    }
    fn written(&self, widths: &[f32], say: Widths) -> Props {
        let columns = widths.len();
        let before = self.cells.first().map_or(0, |c| c.columns.start);
        let after = columns - self.cells.last().map_or(columns, |c| c.columns.end).min(columns);
        let mut props = self.props.clone();
        let mut side = |count: &str, width: &str, n: usize, columns: Range<usize>| {
            let xml = (n > 0).then(|| format!("<w:{count} w:val=\"{n}\"/>"));
            props = props.with(count, xml.as_deref());
            if n == 0 {
                props = props.with(width, None);
            } else if say != Widths::Kept {
                props = props.with(width, Some(&dxa(width, widths[columns].iter().sum())));
            }
        };
        side("gridBefore", "wBefore", before, 0..before);
        side("gridAfter", "wAfter", after, columns - after..columns);
        props
    }
}

impl Plan {
    fn of(table: &Arc<Group>, laid: &Laid) -> Plan {
        let grid = Grid::of(table);
        // The layout may know of columns that no cell uses, or miss those of a row that does not show.
        let mut widths: Vec<f32> = laid.columns.iter().map(|w| w * 20.0).collect();
        let missing = widths_of(table).into_iter().skip(widths.len());
        widths.extend(missing);
        widths.resize(grid.columns, 0.0);
        // A column of no width would never be seen again.
        let some = widths.iter().copied().find(|w| *w >= 1.0).unwrap_or(1440.0);
        widths.iter_mut().filter(|w| **w < 1.0).for_each(|w| *w = some);
        let cell = |c: &GridCell| Cell {
            id: Some(c.group.id),
            props: without(&c.group.props, &["gridSpan", "vMerge"]),
            columns: c.columns.clone(),
            merge: c.merge,
            para: c.group.paras().first().map_or_else(Props::default, |p| p.props.with("sectPr", None)),
            takes: vec![],
            resized: false,
        };
        let row = |r: &GridRow| Row {
            id: Some(r.group.id),
            shell: r.group.shell.clone(),
            props: r.group.props.clone(),
            cells: r.cells.iter().map(cell).collect(),
        };
        let rows = grid.rows.iter().map(row).collect();
        Plan { table: table.clone(), props: table.props.clone(), widths, rows, say: Widths::Kept }
    }

    /// The cell at a place, or where that began if it goes on from a row above.
    fn begins(&self, mut row: usize, column: usize) -> Option<&Cell> {
        let all = self.rows.get(row)?;
        let mut cell = all.at(column).or(all.cells.last())?;
        while cell.merge == Merge::Continue && row > 0 {
            row -= 1;
            cell = self.rows[row].at(cell.columns.start)?;
        }
        Some(cell)
    }

    /// The cells that show and are in some rows and columns with all that they cover.
    fn whole(&self, range: &CellRange) -> Vec<(Place, NodeId)> {
        let mut out = Vec::new();
        for r in range.rows.clone().filter(|r| self.rows.get(*r).is_some_and(|r| !is_gone(&r.props))) {
            for c in self.rows[r].cells.iter().filter(|c| c.merge != Merge::Continue) {
                let goes_on = |r: &usize| self.goes_on(*r, c.columns.start);
                let end = (r + 1..).find(|r| c.merge != Merge::Start || !goes_on(r)).unwrap_or(r + 1);
                let place = Place { rows: r..end, columns: c.columns.clone() };
                out.extend(c.id.filter(|_| place.is_in(range)).map(|id| (place, id)));
            }
        }
        out
    }

    /// Whether the cell that begins at a line goes on in this row from the one above.
    fn goes_on(&self, row: usize, column: usize) -> bool {
        let cell = self.rows.get(row).and_then(|r| r.at(column));
        cell.is_some_and(|c| c.merge == Merge::Continue && c.columns.start == column)
    }

    /// The row that shows at this place, or else one near it.
    fn shown_at(&self, row: usize) -> usize {
        let shows = |r: &usize| !is_gone(&self.rows[*r].props);
        let after = (row..self.rows.len()).find(shows);
        after.or_else(|| (0..row.min(self.rows.len())).rev().find(shows)).unwrap_or(0)
    }

    fn insert_rows(&mut self, range: &CellRange, after: bool) -> Range<usize> {
        let (at, like) =
            if after { (range.rows.end, range.rows.end - 1) } else { (range.rows.start, range.rows.start) };
        let below = self.rows.get(at);
        let source = &self.rows[like];
        let cells = source.cells.iter().map(|c| {
            // Between two rows of a merged cell the new one is part of it.
            let goes_on = below.and_then(|b| b.at(c.columns.start)).is_some_and(|b| b.merge == Merge::Continue);
            c.like(c.columns.clone(), if goes_on { Merge::Continue } else { Merge::None })
        });
        let mut props = without(&source.props, &ONLY_ONCE);
        // The rows that come back on every page are the first ones, without a gap.
        if after && !below.is_some_and(|b| b.props.has("tblHeader")) {
            props = props.with("tblHeader", None);
        }
        let new = Row { id: None, shell: source.shell.clone(), props, cells: cells.collect() };
        let n = range.rows.len();
        self.rows.splice(at..at, vec![new; n]);
        at..at + n
    }

    /// Puts rows above one, made of cells where the copied ones are and like those of that row.
    fn add_rows(&mut self, at: usize, copied: &Grid) {
        let Some(source) = self.rows.get(at).cloned() else { return };
        let cell = |c: &GridCell| {
            let like = source.at(c.columns.start).or(source.cells.last())?;
            Some(Cell { resized: true, ..like.like(c.columns.clone(), c.merge) })
        };
        let row = |r: &GridRow| Row {
            id: None,
            shell: source.shell.clone(),
            props: without(&source.props, &ONLY_ONCE),
            cells: r.cells.iter().filter_map(cell).collect(),
        };
        self.rows.splice(at..at, copied.rows.iter().map(row));
        mend_merges(&mut self.rows);
    }

    /// Ends the merged cells that reach into a row from above, in some columns. Below it they begin anew.
    fn part(&mut self, row: usize, columns: &Range<usize>) {
        for c in self.rows[row].cells.iter_mut().filter(|c| meet(&c.columns, columns)) {
            if c.merge == Merge::Continue {
                c.merge = Merge::None;
            }
        }
        mend_merges(&mut self.rows);
    }

    /// Makes one cell of all in a range, when no cell reaches out of it. Only the first one of each row
    /// stays.
    fn join(&mut self, range: &CellRange) {
        let (rows, columns) = (range.rows.clone(), range.columns.clone());
        let some = |r: &Row| r.cells.iter().any(|c| meet(&c.columns, &columns));
        if self.grown(range) != (rows.clone(), columns.clone()) || !self.rows[rows.clone()].iter().all(some) {
            return;
        }
        for (n, row) in self.rows[rows.clone()].iter_mut().enumerate() {
            let Some(at) = row.cells.iter().position(|c| meet(&c.columns, &columns)) else { continue };
            let merge = match n {
                0 if rows.len() == 1 => Merge::None,
                0 => Merge::Start,
                _ => Merge::Continue,
            };
            let one = Cell { columns: columns.clone(), merge, resized: true, ..row.cells[at].clone() };
            row.cells.retain(|c| !meet(&c.columns, &columns));
            row.cells.insert(at, one);
        }
    }

    fn insert_columns(&mut self, range: &CellRange, after: bool, room: f32) -> Range<usize> {
        let (at, like) =
            if after { (range.columns.end, range.columns.end - 1) } else { (range.columns.start, range.columns.start) };
        let n = range.columns.len();
        for row in &mut self.rows {
            let beside = row.cells.iter().position(|c| c.columns.contains(&like));
            let across = beside.is_some_and(|i| row.cells[i].columns.start < at && row.cells[i].columns.end > at);
            for c in &mut row.cells {
                if c.columns.start >= at {
                    c.columns.start += n;
                }
                if c.columns.end > at {
                    c.columns.end += n;
                }
            }
            if let Some(i) = beside.filter(|_| !across) {
                let new = (0..n).map(|k| row.cells[i].like(at + k..at + k + 1, Merge::None)).collect::<Vec<_>>();
                let to = if after { i + 1 } else { i };
                row.cells.splice(to..to, new);
            }
        }
        let before: f32 = self.widths.iter().sum();
        let width = self.widths[like];
        self.widths.splice(at..at, vec![width; n]);
        self.shrink_to(before.max(room * 20.0));
        self.say = Widths::New;
        at..at + n
    }

    /// Makes all columns narrower in the same way when they take more than this together.
    fn shrink_to(&mut self, most: f32) {
        let all: f32 = self.widths.iter().sum();
        if all > most {
            self.widths.iter_mut().for_each(|w| *w *= most / all);
        }
    }

    /// Takes rows away. What is in a merged cell can go on in the rows that are left of it.
    fn delete_rows(&mut self, rows: Range<usize>, goes_on: bool) {
        let (gone, left) = self.rows.split_at_mut(rows.end);
        if let Some(below) = left.first_mut() {
            for heir in below.cells.iter_mut().filter(|c| c.merge == Merge::Continue) {
                // Up to where the merged cell begins, unless that is in a row that stays.
                let up = gone[rows.start..].iter().rev().map(|r| r.at(heir.columns.start));
                let start = up.flatten().find(|c| c.merge != Merge::Continue);
                if let Some(c) = start.filter(|c| c.merge == Merge::Start) {
                    heir.merge = Merge::Start;
                    heir.takes.extend(c.id.filter(|_| goes_on));
                }
            }
        }
        self.rows.drain(rows);
        mend_merges(&mut self.rows);
    }

    fn delete_columns(&mut self, gone: Range<usize>) {
        // Where a line between columns is once these are gone.
        let line = |at: usize| if at >= gone.end { at - gone.len() } else { at.min(gone.start) };
        for row in &mut self.rows {
            row.cells.iter_mut().for_each(|c| c.columns = line(c.columns.start)..line(c.columns.end));
            row.cells.retain(|c| !c.columns.is_empty());
        }
        self.rows.retain(|r| !r.cells.is_empty());
        self.widths.drain(gone);
        self.say = Widths::New;
    }

    /// The range with all of every cell that it takes a part of.
    fn grown(&self, range: &CellRange) -> (Range<usize>, Range<usize>) {
        let (mut rows, mut columns) = (range.rows.clone(), range.columns.clone());
        loop {
            let before = (rows.clone(), columns.clone());
            for r in before.0.clone() {
                for c in &self.rows[r].cells {
                    if meet(&c.columns, &columns) {
                        columns = columns.start.min(c.columns.start)..columns.end.max(c.columns.end);
                        let ends = |r: &usize| !self.goes_on(*r, c.columns.start);
                        let top = (0..=r).rev().find(ends).unwrap_or(r);
                        let end = (r + 1..).find(ends).unwrap_or(r + 1);
                        rows = rows.start.min(top)..rows.end.max(end);
                    }
                }
            }
            if before == (rows.clone(), columns.clone()) {
                return before;
            }
        }
    }

    /// Makes one cell of all in a range that holds only whole ones.
    fn merge(&mut self, rows: &mut Range<usize>, columns: &mut Range<usize>) {
        let inside = |c: &Cell| meet(&c.columns, columns);
        let all = self.rows[rows.clone()].iter().flat_map(|r| r.cells.iter().filter(|c| inside(c)));
        let mut takes: Vec<NodeId> = all.filter_map(|c| c.id).collect();
        let Some(main) = self.rows[rows.start].cells.iter().find(|c| inside(c)).cloned() else { return };
        takes.retain(|id| Some(*id) != main.id);
        let many = rows.len() > 1;
        for (n, r) in rows.clone().enumerate() {
            let row = &mut self.rows[r];
            let at = row.cells.iter().position(|c| c.columns.end > columns.start).unwrap_or(row.cells.len());
            let mut one =
                row.cells.iter().find(|c| inside(c)).cloned().unwrap_or(main.like(columns.clone(), Merge::None));
            row.cells.retain(|c| !inside(c));
            one.columns = columns.clone();
            one.resized = true;
            one.merge = match (n, many) {
                (0, true) => Merge::Start,
                (0, false) => Merge::None,
                _ => Merge::Continue,
            };
            if n == 0 {
                one.takes = std::mem::take(&mut takes);
            }
            row.cells.insert(at.min(row.cells.len()), one);
        }
        // A row in which nothing begins is no row of its own any more.
        let mut n = 0;
        let (first, end) = (rows.start, rows.end);
        self.rows.retain(|r| {
            n += 1;
            n - 1 <= first || n > end || r.cells.iter().any(|c| c.merge != Merge::Continue)
        });
        rows.end -= n - self.rows.len();
        mend_merges(&mut self.rows);
        self.drop_lines(columns);
    }

    /// Takes away the lines of the grid at which no cell begins or ends. `columns` stays what it was.
    fn drop_lines(&mut self, columns: &mut Range<usize>) {
        let cells = || self.rows.iter().flat_map(|r| &r.cells);
        let used: HashSet<usize> = cells().flat_map(|c| [c.columns.start, c.columns.end]).collect();
        let lost: Vec<usize> = (1..self.widths.len()).filter(|l| !used.contains(l)).collect();
        let line = |at: usize| at - lost.iter().filter(|l| **l <= at).count();
        for c in self.rows.iter_mut().flat_map(|r| &mut r.cells) {
            c.columns = line(c.columns.start)..line(c.columns.end);
        }
        *columns = line(columns.start)..line(columns.end);
        for l in lost.iter().rev() {
            self.widths[l - 1] += self.widths[*l];
            self.widths.remove(*l);
        }
        if !lost.is_empty() {
            self.say = Widths::New;
        }
    }

    /// Makes a line in the grid at this distance from its start, unless there is one.
    fn cut(&mut self, x: f32) {
        let mut left = 0.0;
        for k in 0..self.widths.len() {
            let width = self.widths[k];
            if x < left + 5.0 {
                return;
            }
            if x < left + width - 5.0 {
                self.widths[k] = x - left;
                self.widths.insert(k + 1, left + width - x);
                let line = |at: usize| at + usize::from(at > k);
                for c in self.rows.iter_mut().flat_map(|r| &mut r.cells) {
                    c.columns = line(c.columns.start)..line(c.columns.end);
                }
                self.say = Widths::New;
                return;
            }
            left += width;
        }
    }

    /// Makes several rows of one. The cells beside those that are split go on through all of them.
    fn cut_row(&mut self, r: usize, into: usize) {
        if into < 2 {
            return;
        }
        let row = &mut self.rows[r];
        if let Some(mut height) = row.props.el("trHeight") {
            let each = height.attr("w:val").and_then(twips).unwrap_or(0.0) * 20.0 / into as f32;
            height.set("w:val", format!("{each:.0}"));
            row.props = row.props.with("trHeight", Some(&height.to_string()));
        }
        let cells = row.cells.iter().map(|c| c.like(c.columns.clone(), Merge::Continue)).collect();
        let new = Row { id: None, shell: row.shell.clone(), props: without(&row.props, &ONLY_ONCE), cells };
        row.cells.iter_mut().filter(|c| c.merge == Merge::None).for_each(|c| c.merge = Merge::Start);
        self.rows.splice(r + 1..r + 1, vec![new; into - 1]);
    }

    /// Makes this many cells of the one that covers a range. Lines that are there already are used again.
    fn split(&mut self, rows: &mut Range<usize>, columns: &mut Range<usize>, across: usize, down: usize) {
        let (left, n) = (self.widths[..columns.start].iter().sum::<f32>(), columns.len());
        let width: f32 = self.widths[columns.clone()].iter().sum();
        if across != n {
            let before = self.widths.len();
            (1..across).for_each(|i| self.cut(left + width * i as f32 / across as f32));
            columns.end += self.widths.len() - before;
        }
        // The columns that each new cell covers.
        let mut edges = vec![columns.start];
        for i in 1..across {
            let x = left + width * i as f32 / across as f32;
            let near = |l: &usize| (self.widths[..*l].iter().sum::<f32>() - x).abs();
            let line = if across == n {
                columns.start + i
            } else {
                (columns.start + 1..columns.end).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(columns.end)
            };
            edges.push(line);
        }
        edges.push(columns.end);
        edges.dedup();
        // The rows that each covers.
        let groups = if down < rows.len() {
            shares(rows.len(), down)
        } else {
            for (i, into) in shares(down, rows.len()).into_iter().enumerate().rev() {
                self.cut_row(rows.start + i, into);
            }
            rows.end = rows.start + down;
            vec![1; down]
        };
        let mut r = rows.start;
        for size in groups {
            for n in 0..size {
                let merge = match n {
                    0 if size == 1 => Merge::None,
                    0 => Merge::Start,
                    _ => Merge::Continue,
                };
                let cells = &mut self.rows[r].cells;
                if let Some(at) = cells.iter().position(|c| c.columns == *columns) {
                    let own = cells[at].clone();
                    let new = edges.windows(2).enumerate().map(|(i, e)| {
                        let same = if i == 0 { own.clone() } else { own.like(0..0, merge) };
                        Cell { columns: e[0]..e[1], merge, resized: true, ..same }
                    });
                    cells.splice(at..=at, new.collect::<Vec<_>>());
                }
                r += 1;
            }
        }
    }
}

/// A merged cell of which only one row is left is a cell like any other, and one that lost its
/// beginning begins anew.
fn mend_merges(rows: &mut [Row]) {
    for r in 0..rows.len() {
        for c in 0..rows[r].cells.len() {
            let cell = &rows[r].cells[c];
            let start = cell.columns.start;
            let goes_on = |row: Option<&Row>| {
                row.and_then(|b| b.cells.iter().find(|b| b.columns.start == start))
                    .is_some_and(|b| b.merge == Merge::Continue)
            };
            let up = r.checked_sub(1).and_then(|r| rows[r].cells.iter().find(|a| a.columns.start == start));
            let merge = match cell.merge {
                Merge::Continue if up.is_some_and(|a| a.merge != Merge::None) => Merge::Continue,
                Merge::None => Merge::None,
                _ if goes_on(rows.get(r + 1)) => Merge::Start,
                _ => Merge::None,
            };
            rows[r].cells[c].merge = merge;
        }
    }
}

/// Shares out a number as evenly as that goes, more to the first.
fn shares(all: usize, among: usize) -> Vec<usize> {
    (0..among).map(|i| all / among + usize::from(i < all % among)).collect()
}

impl Editor<'_> {
    /// Changes some rows, columns or cells of a table. Returns what is selected then.
    pub fn change_table(&mut self, range: &CellRange, asked: &TableChange, laid: &Laid) -> Result<Option<Selection>> {
        let snap = self.snapshot().clone();
        let table = snap.table(range.table).ok_or_else(gone)?;
        let mut plan = Plan::of(table, laid);
        let mirrored = laid.bidi.then(|| asked.mirrored());
        let change = mirrored.as_ref().unwrap_or(asked);
        let (rows, columns) = (range.rows.clone(), range.columns.clone());
        // After something went, there is only a caret in what took its place.
        let mut caret = false;
        let (rows, columns) = match change {
            TableChange::InsertRows { after } => (plan.insert_rows(range, *after), 0..plan.widths.len()),
            TableChange::InsertColumns { after } => (0..plan.rows.len(), plan.insert_columns(range, *after, laid.room)),
            TableChange::DeleteRows => {
                plan.delete_rows(rows.clone(), true);
                caret = true;
                let row = if plan.rows.is_empty() { 0 } else { plan.shown_at(rows.start) };
                (row..row + 1, 0..plan.widths.len())
            }
            TableChange::DeleteColumns => {
                plan.delete_columns(columns.clone());
                caret = true;
                let column = columns.start.min(plan.widths.len().saturating_sub(1));
                (0..plan.rows.len(), column..column + 1)
            }
            TableChange::DeleteTable => {
                plan.rows.clear();
                (0..1, 0..1)
            }
            TableChange::Style(name) => {
                let Some(style) = self.usual_style(name)? else { return Ok(None) };
                plan.take_style(&style);
                self.write_plan(plan)?;
                return Ok(None);
            }
            TableChange::SplitTable => return self.split_table(plan, rows.start).map(|at| Some(Selection::caret(at))),
            TableChange::Merge | TableChange::Split { .. } => {
                let (mut rows, mut columns) = plan.grown(range);
                let one = plan.rows[rows.start].cells.iter().any(|c| c.columns == columns)
                    && plan.rows[rows.start + 1..rows.end]
                        .iter()
                        .all(|r| r.at(columns.start).is_some_and(|c| c.merge == Merge::Continue));
                if !one {
                    plan.merge(&mut rows, &mut columns);
                }
                match change {
                    TableChange::Split { columns: across, rows: down } if *across > 0 && *down > 0 => {
                        plan.split(&mut rows, &mut columns, *across, *down)
                    }
                    _ if one => return Ok(None),
                    _ => {}
                }
                (rows, columns)
            }
            // What is left is about how the table looks.
            _ => {
                self.dress_table(range, std::slice::from_ref(asked), laid)?;
                return Ok(None);
            }
        };
        // Nothing would show of a table with only rows that someone took away before.
        if plan.rows.iter().all(|r| is_gone(&r.props)) {
            return self.delete_table(table).map(|at| Some(Selection::caret(at)));
        }
        let plan = self.write_plan(plan)?;
        self.selected(&plan, &CellRange { rows, columns, ..*range }, caret)
    }

    /// Changes how some cells of a table look, in several ways at once.
    pub fn dress_table(&mut self, range: &CellRange, changes: &[TableChange], laid: &Laid) -> Result<()> {
        let snap = self.snapshot().clone();
        let table = snap.table(range.table).ok_or_else(gone)?;
        let mut plan = Plan::of(table, laid);
        let marks = Formats::new(&snap).style_marks(table);
        for change in changes {
            if laid.bidi {
                plan.dress(range, &change.mirrored(), laid, marks);
            } else {
                plan.dress(range, change, laid, marks);
            }
        }
        self.write_plan(plan).map(drop)
    }

    /// Takes rows away with all that is in them, and the table when none are left.
    pub(super) fn drop_rows(&mut self, table: &Arc<Group>, rows: Range<usize>) -> Result<()> {
        let mut plan = Plan::of(table, &Laid::default());
        let end = rows.end.min(plan.rows.len());
        if (rows.start, end) == (0, plan.rows.len()) {
            return self.remove(table.id);
        }
        plan.delete_rows(rows.start..end, false);
        self.write_plan(plan).map(drop)
    }

    /// The selection that takes some cells, or the caret in the first of them.
    fn selected(&mut self, plan: &Plan, range: &CellRange, caret: bool) -> Result<Option<Selection>> {
        let cells = plan.whole(range);
        let (first, last) = match ends(&cells) {
            Some((a, _)) if caret => (*a, *a),
            Some((a, z)) => (*a, *z),
            // There are only parts of cells.
            None => match plan.begins(range.rows.start, range.columns.start).and_then(|c| c.id) {
                Some(id) => (id, id),
                None => return Ok(None),
            },
        };
        let caret = caret || cells.is_empty();
        let (first, last) = (self.paras_in(first)?.first().copied(), self.paras_in(last)?.last().copied());
        let (Some(first), Some(last)) = (first, last) else { return Ok(None) };
        let anchor = Pos { para: first, at: 0 };
        if caret || first == last {
            return Ok(Some(Selection::caret(anchor)));
        }
        Ok(Some(Selection { anchor, head: Pos { para: last, at: self.para(last)?.len() } }))
    }

    /// Takes a table away and returns the place in the text where it was.
    fn delete_table(&mut self, table: &Arc<Group>) -> Result<Pos> {
        let snap = self.snapshot().clone();
        let own: HashSet<NodeId> = table.paras().iter().map(|p| p.id).collect();
        let story = snap.stories.iter().find(|s| own.iter().next().is_some_and(|id| s.para(*id).is_some()));
        let all = story.map(|s| s.paras()).unwrap_or_default();
        let after = all.iter().rposition(|p| own.contains(&p.id)).and_then(|i| all.get(i + 1));
        let before = all.iter().take_while(|p| !own.contains(&p.id)).last();
        let at = match (after, before) {
            (Some(p), _) => Pos { para: p.id, at: 0 },
            (_, Some(p)) => Pos { para: p.id, at: p.len() },
            _ => {
                let new = self.insert_xml(table.id, true, "<w:p/>")?;
                Pos { para: new[0], at: 0 }
            }
        };
        self.remove(table.id)?;
        Ok(at)
    }

    /// Puts copied cells over those from the first of a range on. The table grows where it has too few.
    /// With `as_rows` they are new rows above the range instead.
    pub fn paste_cells(&mut self, range: &CellRange, clip: &Clip, as_rows: bool, laid: &Laid) -> Result<Pos> {
        let snap = self.snapshot().clone();
        let table = snap.table(range.table).ok_or_else(gone)?;
        let copied = clip.table().ok_or_else(gone)?;
        let copied = Grid::of(copied);
        let mut plan = Plan::of(table, laid);
        let (row, column) = if as_rows { (range.rows.start, 0) } else { (range.rows.start, range.columns.start) };
        let add = |have: usize, need: usize| need.saturating_sub(have);
        if as_rows {
            plan.add_rows(row, &copied);
        } else {
            for _ in 0..add(plan.rows.len(), row + copied.rows.len()) {
                let last = plan.rows.len();
                plan.insert_rows(&CellRange { rows: last - 1..last, ..range.clone() }, true);
            }
            for _ in 0..add(plan.widths.len(), column + copied.columns) {
                let last = plan.widths.len();
                plan.insert_columns(&CellRange { columns: last - 1..last, ..range.clone() }, true, laid.room);
            }
            plan.part(row, &(column..column + copied.columns));
            for (r, from) in copied.rows.iter().enumerate() {
                for c in from.cells.iter().filter(|c| c.merge != Merge::Continue) {
                    let rows = copied.reach_down(r, c);
                    plan.join(&CellRange {
                        rows: row + rows.start..row + rows.end,
                        columns: column + c.columns.start..column + c.columns.end,
                        ..*range
                    });
                }
            }
        }
        let plan = self.write_plan(plan)?;
        let mut over: Vec<(NodeId, Vec<Block>)> = Vec::new();
        let mut last = None;
        for (r, from) in copied.rows.iter().enumerate() {
            for c in &from.cells {
                let place = (row + r, column + c.columns.start);
                let to = match c.merge {
                    // Nothing stays in a cell that has become the rest of a merged one.
                    Merge::Continue => plan.rows[place.0].at(place.1).filter(|c| c.merge == Merge::Continue),
                    _ => plan.begins(place.0, place.1),
                };
                let Some(to) = to.and_then(|c| c.id) else { continue };
                last = if c.merge == Merge::Continue { last } else { Some(to) };
                match over.iter_mut().find(|o| o.0 == to) {
                    // More than one of them goes in a merged cell.
                    Some((_, all)) => all.extend(c.group.kids.iter().cloned()),
                    None => over.push((to, c.group.kids.clone())),
                }
            }
        }
        self.paste_in_cells(&over, clip)?;
        let para = *self.paras_in(last.ok_or_else(gone)?)?.last().ok_or_else(gone)?;
        Ok(Pos { para, at: self.para(para)?.len() })
    }

    /// Puts a paragraph above a row, so that the table goes on as another one, and returns it.
    fn split_table(&mut self, mut plan: Plan, row: usize) -> Result<Pos> {
        let table = plan.table.clone();
        if row == 0 {
            return Ok(Pos { para: self.insert_xml(table.id, false, "<w:p/>")?[0], at: 0 });
        }
        let mut below = Plan { rows: plan.rows.split_off(row), widths: plan.widths.clone(), ..plan };
        let props = order::join(&table.props.with("tblPrChange", None), order::TBLPR);
        let xml = format!("<w:p/><w:tbl><w:tblPr>{props}</w:tblPr>{}</w:tbl>", table.shell);
        let new = self.insert_xml(table.id, true, &xml)?;
        for half in [&mut plan.rows, &mut below.rows] {
            mend_merges(half);
        }
        for r in plan.rows.iter().chain(&below.rows) {
            for c in &r.cells {
                self.set_props(c.id.unwrap_or(NodeId::NONE), &c.written(&plan.widths, Widths::Kept))?;
            }
        }
        for r in &below.rows {
            self.move_into(r.id.unwrap_or(NodeId::NONE), new[1])?;
        }
        Ok(Pos { para: new[0], at: 0 })
    }

    /// Puts a new table into the text at a place and returns the place in its first cell.
    pub fn insert_table(&mut self, at: Pos, columns: usize, rows: usize, width: f32) -> Result<Pos> {
        let style = self.usual_style("Table Grid")?;
        let style = style.map_or(String::new(), |id| format!("<w:tblStyle w:val=\"{id}\"/>"));
        let look = Parts { header: true, first: true, rows: true, ..Parts::default() }.element();
        let widths = vec![width * 20.0 / columns as f32; columns];
        let cell = format!("<w:tc><w:tcPr>{}</w:tcPr><w:p/></w:tc>", dxa("tcW", widths[0]));
        let row = format!("<w:tr>{}</w:tr>", cell.repeat(columns)).repeat(rows);
        let props = format!("{style}<w:tblW w:w=\"0\" w:type=\"auto\"/>{look}");
        let mut xml = format!("<w:tbl><w:tblPr>{props}</w:tblPr>{}{row}</w:tbl>", grid_xml(&widths));
        // The text goes on after the table, so there is always a paragraph there.
        let after = if at.at == 0 { at } else { self.split(at)? };
        let snap = self.snapshot().clone();
        let above = snap.stories.iter().find_map(|s| above(&s.blocks, after.para)).flatten();
        if at.at == 0 && matches!(above, Some(Block::Group(g)) if g.kind == GroupKind::Table) {
            xml.insert_str(0, "<w:p/>");
        }
        let new = self.insert_xml(after.para, false, &xml)?;
        let table = new.last().copied().unwrap_or(after.para);
        let first = self.paras_in(table)?.first().copied();
        Ok(first.map_or(after, |para| Pos { para, at: 0 }))
    }

    /// Makes the table what the plan says, with as few changes as that takes.
    fn write_plan(&mut self, mut plan: Plan) -> Result<Plan> {
        let table = plan.table.clone();
        for c in plan.rows.iter().flat_map(|r| &r.cells).filter(|c| !c.takes.is_empty()) {
            self.move_text(&table, &c.takes, c.id.ok_or_else(gone)?)?;
        }
        let kept: HashSet<NodeId> =
            plan.rows.iter().flat_map(|r| r.cells.iter().filter_map(|c| c.id).chain(r.id)).collect();
        let mut lost = Vec::new();
        losses(&table, &kept, &mut lost);
        lost.into_iter().try_for_each(|id| self.remove(id))?;
        for r in 0..plan.rows.len() {
            let beside = match r.checked_sub(1).and_then(|r| plan.rows[r].id) {
                Some(id) => Some((id, true)),
                None => plan.rows[r..].iter().find_map(|r| r.id).map(|id| (id, false)),
            };
            self.write_row(&mut plan.rows[r], beside, &plan.widths, plan.say)?;
        }
        if plan.say != Widths::Kept {
            self.set_shell(table.id, &grid_xml(&plan.widths))?;
            let kind = plan.props.el("tblW").map(|e| e.attr("w:type").unwrap_or("dxa").to_string());
            let width = match (plan.say, kind.as_deref()) {
                (Widths::Auto, _) => Some("<w:tblW w:w=\"0\" w:type=\"auto\"/>".to_string()),
                (Widths::Parts, _) => Some("<w:tblW w:w=\"5000\" w:type=\"pct\"/>".to_string()),
                (_, Some("dxa")) | (Widths::Points, Some("pct")) => Some(dxa("tblW", plan.widths.iter().sum())),
                _ => None,
            };
            if width.is_some() {
                plan.props = plan.props.with("tblW", width.as_deref());
            }
        }
        self.set_props(table.id, &plan.props)?;
        Ok(plan)
    }

    fn write_row(&mut self, row: &mut Row, beside: Option<(NodeId, bool)>, widths: &[f32], say: Widths) -> Result<()> {
        let props = row.written(widths, say);
        let cell_block = |c: &Cell| {
            let para = Para {
                id: NodeId::NONE,
                attrs: String::new(),
                props: c.para.clone(),
                text: String::new(),
                runs: vec![],
            };
            group(GroupKind::Cell, String::new(), c.written(widths, say), vec![Block::Para(Arc::new(para))])
        };
        let xml = |b: &Block| {
            let mut out = String::new();
            crate::store::write_block(b, &|_| None, &mut out);
            out
        };
        let Some(id) = row.id else {
            let block = group(GroupKind::Row, row.shell.clone(), props, row.cells.iter().map(cell_block).collect());
            let (id, after) = beside.ok_or_else(|| Error::Edit("the table has no rows".into()))?;
            let new = self.insert_xml(id, after, &xml(&block))?[0];
            row.id = Some(new);
            for (c, id) in row.cells.iter_mut().zip(self.kids_of(new)?) {
                c.id = Some(id);
            }
            return Ok(());
        };
        self.set_props(id, &props)?;
        for i in 0..row.cells.len() {
            if let Some(id) = row.cells[i].id {
                self.set_props(id, &row.cells[i].written(widths, say))?;
                continue;
            }
            let (id, after) = match i.checked_sub(1).and_then(|i| row.cells[i].id) {
                Some(id) => (id, true),
                None => match row.cells.iter().find_map(|c| c.id) {
                    Some(id) => (id, false),
                    None => return Err(Error::Edit("the row has no cells".into())),
                },
            };
            row.cells[i].id = self.insert_xml(id, after, &xml(&cell_block(&row.cells[i])))?.first().copied();
        }
        Ok(())
    }

    /// Moves what is in some cells to the end of another. Those without anything in them bring nothing.
    fn move_text(&mut self, table: &Group, from: &[NodeId], to: NodeId) -> Result<()> {
        let grid = Grid::of(table);
        let find = |id| grid.rows.iter().flat_map(|r| &r.cells).find(|c| c.group.id == id).map(|c| c.group);
        let sources: Vec<&Arc<Group>> = from.iter().filter_map(|id| find(*id)).filter(|c| !blank(c)).collect();
        let Some(target) = find(to).filter(|_| !sources.is_empty()) else { return Ok(()) };
        for source in sources {
            // The cell may stay, and one without a paragraph is no cell.
            if let Some(k) = source.kids.first() {
                self.insert_xml(k.id(), false, "<w:p/>")?;
            }
            source.kids.iter().try_for_each(|k| self.move_into(k.id(), to))?;
        }
        if blank(target) {
            target.kids.iter().try_for_each(|k| self.remove(k.id()))?;
        }
        Ok(())
    }
}

fn gone() -> Error {
    Error::Edit("the table is not there any more".into())
}

/// Collects the rows and cells of a table that go when these are kept. What is around nothing but such
/// goes with them. Returns whether there are some that go, and some that stay.
fn losses(group: &Group, kept: &HashSet<NodeId>, out: &mut Vec<NodeId>) -> (bool, bool) {
    let (mut go, mut stay) = (false, false);
    for g in group.kids.iter().filter_map(|k| if let Block::Group(g) = k { Some(g) } else { None }) {
        match g.kind {
            GroupKind::Row | GroupKind::Cell if !kept.contains(&g.id) => {
                out.push(g.id);
                go = true;
            }
            GroupKind::Row => {
                losses(g, kept, out);
                stay = true;
            }
            GroupKind::Cell => stay = true,
            GroupKind::Wrap => {
                let before = out.len();
                let (some, left) = losses(g, kept, out);
                if some && !left {
                    out.truncate(before);
                    out.push(g.id);
                }
                go |= some;
                stay |= left;
            }
            _ => {}
        }
    }
    (go, stay)
}

/// What stands before a paragraph, when it is in these blocks.
fn above(blocks: &[Block], id: NodeId) -> Option<Option<&Block>> {
    blocks.iter().enumerate().find_map(|(i, b)| match b {
        Block::Para(p) => (p.id == id).then(|| i.checked_sub(1).map(|i| &blocks[i])),
        Block::Group(g) => above(&g.kids, id),
        _ => None,
    })
}

/// Whether a cell has nothing in it but empty paragraphs.
fn blank(cell: &Group) -> bool {
    cell.kids.iter().all(|k| matches!(k, Block::Para(p) if p.is_empty()))
}

fn group(kind: GroupKind, shell: String, props: Props, kids: Vec<Block>) -> Block {
    let (id, attrs, tail) = (NodeId::NONE, String::new(), String::new());
    Block::Group(Arc::new(Group { id, kind, attrs, props, shell, tail, kids }))
}
