//! Tables: how wide the columns get, how high the rows, and which borders win.
use crate::{
    engine::{Engine, Setting},
    line::extent,
    stack::{Part, Stack},
};
use std::sync::Arc;
use write_doc::{
    format::{
        Align, Border, CellFormat, Edges, LineStyle, Merge, ParaFormat, Rgb, RowFormat, RowHeight, TableFormat, VAlign,
        Width, rows_of,
    },
    model::{Block, Group, GroupKind, NodeId},
    table::columns_of,
};

#[derive(Debug)]
pub struct TableBox {
    pub id: NodeId,
    pub format: TableFormat,
    /// Whether there is space between its cells, so that each has lines of its own (TL-23).
    pub apart: bool,
    /// Left edge, from the left of the space the table was given.
    pub x: f32,
    /// The width of the space the table was given.
    pub room: f32,
    /// Edges of the grid columns, from `x`. One more than there are columns.
    pub grid: Vec<f32>,
    pub rows: Vec<RowBox>,
}

#[derive(Debug)]
pub struct RowBox {
    pub id: NodeId,
    pub height: f32,
    /// The height that its text takes, as files count it.
    pub least: f32,
    /// The height that the document asks for at least, with the room around the text and without the line above.
    pub asked: f32,
    /// Thickness of the line above, which is part of the height.
    pub line: f32,
    pub exact: bool,
    pub header: bool,
    pub cant_split: bool,
    pub keep_next: bool,
    pub cells: Vec<CellBox>,
}

#[derive(Debug)]
pub struct CellBox {
    pub id: NodeId,
    /// Grid columns it covers.
    pub columns: std::ops::Range<usize>,
    pub stack: Stack,
    /// The room around its text, up to the edges of its place in the grid.
    pub pad: Edges<f32>,
    /// How far its own lines are from those edges, in a table with space between its cells.
    pub gap: Edges<f32>,
    pub valign: VAlign,
    pub shade: Option<Rgb>,
    pub borders: Edges<Option<Border>>,
    pub merge: Merge,
    /// Rows it reaches over, itself included.
    pub rows: usize,
}

impl CellBox {
    /// Whether it has to do with one row only.
    pub fn alone(&self) -> bool {
        self.rows == 1 && self.merge != Merge::Continue
    }
    /// Its height when what is in it is this high.
    pub fn with_pads(&self, height: f32) -> f32 {
        self.pad.top + height + self.pad.bottom
    }
}

impl RowBox {
    /// The height as files count it: without the line above and without the room above and below the text (TL-25).
    /// A fixed height has all of that in it but the room below (TL-14).
    pub fn counted(&self) -> f32 {
        self.height - self.uncounted() - if self.exact { 0.0 } else { self.line }
    }
    /// The room above and below the text that files do not count as height.
    fn uncounted(&self) -> f32 {
        bottom_pad(&self.cells) + if self.exact { 0.0 } else { self.cells.first().map_or(0.0, |c| c.pad.top) }
    }
}

pub(crate) fn thick(b: Option<Border>) -> f32 {
    b.map_or(0.0, |b| b.thickness())
}

/// The largest room below the text of some cells.
fn bottom_pad(cells: &[CellBox]) -> f32 {
    cells.iter().map(|c| c.pad.bottom).fold(0.0, f32::max)
}

impl TableBox {
    /// The look of the first paragraph, which the one above the table may belong together with.
    pub fn first(&self) -> Option<&ParaFormat> {
        match self.rows.first()?.cells.first()?.stack.parts.first()? {
            Part::Para(p) => Some(&p.para.format),
            Part::Row { table, .. } => table.first(),
        }
    }

    pub fn width(&self) -> f32 {
        self.grid.last().copied().unwrap_or(0.0)
    }
    /// The width of each column of the grid.
    pub fn widths(&self) -> impl Iterator<Item = f32> {
        self.grid.windows(2).map(|e| e[1] - e[0])
    }
    pub fn height(&self) -> f32 {
        self.rows.iter().map(|r| r.height).sum::<f32>() + self.bottom_line()
    }
    /// The lines around the whole table, when its cells are apart from each other and have their own (TL-23).
    pub fn frame(&self) -> Option<Edges<Option<Border>>> {
        self.apart.then_some(self.format.borders)
    }
    /// Thickness of the line below the last row.
    pub fn bottom_line(&self) -> f32 {
        if let Some(frame) = self.frame() {
            return thick(frame.bottom);
        }
        self.rows
            .last()
            .map_or(0.0, |r| r.cells.iter().filter_map(|c| c.borders.bottom).map(|b| b.thickness()).fold(0.0, f32::max))
    }
    /// Rows at the top that are repeated on every page (TL-18).
    pub fn headers(&self) -> usize {
        let n = self.rows.iter().take_while(|r| r.header).count();
        if n == self.rows.len() { 0 } else { n }
    }
    /// The cell of `row` that covers grid column `col`.
    pub fn cell_at(&self, row: usize, col: usize) -> Option<&CellBox> {
        self.rows.get(row)?.cells.iter().find(|c| c.columns.contains(&col))
    }
    /// The row where the merged cell that covers this place starts.
    pub fn merge_start(&self, row: usize, col: usize) -> usize {
        let mut r = row;
        while r > 0 && self.cell_at(r, col).is_some_and(|c| c.merge == Merge::Continue) {
            r -= 1;
        }
        r
    }
}

/// The border that shows where two meet (TL-21).
pub fn stronger(a: Option<Border>, b: Option<Border>) -> Option<Border> {
    let (Some(x), Some(y)) = (a, b) else { return a.or(b) };
    let weight = |b: &Border| match b.style {
        LineStyle::Dotted | LineStyle::Dashed | LineStyle::DotDash => 1.0,
        _ => b.thickness() * 8.0,
    };
    let dark = |b: &Border| b.color.map_or(0, |c| u32::from(c.0) + u32::from(c.1) + u32::from(c.2));
    match weight(&x).total_cmp(&weight(&y)) {
        std::cmp::Ordering::Greater => a,
        std::cmp::Ordering::Less => b,
        _ if dark(&x) <= dark(&y) => a,
        _ => b,
    }
}

/// Tables inside this many others have columns as wide as the file says, whatever is in them.
const MAX_FITTED: usize = 6;

struct Cell<'a> {
    group: &'a Arc<Group>,
    format: CellFormat,
    columns: std::ops::Range<usize>,
    borders: Edges<Option<Border>>,
    gap: Edges<f32>,
    pad: Edges<f32>,
}

impl<'a> Cell<'a> {
    /// `outer` tells at which edges of the table it is, and `apart` the space around the cells of its row when the
    /// table has any.
    fn new(
        group: &'a Arc<Group>,
        format: CellFormat,
        columns: std::ops::Range<usize>,
        table: &TableFormat,
        outer: Edges<bool>,
        apart: Option<f32>,
    ) -> Self {
        let mut pad = format.margins;
        let Some(space) = apart else {
            let borders = table.lines(&format, outer);
            return Cell { group, format, columns, borders, gap: Edges::default(), pad };
        };
        // TL-23: a cell that is apart from the others has lines of its own, between which there is twice the space. So
        // there is up to the lines around the table, of which those at the sides are in the middle of its edge.
        let borders = table.lines(&format, Edges::default());
        let to = |edge: bool, frame: f32| if edge { 2.0 * space + frame } else { space };
        let side = |edge: bool, frame: Option<Border>| to(edge, thick(frame) / 2.0);
        let gap = Edges {
            top: to(outer.top, 0.0),
            bottom: to(outer.bottom, 0.0),
            left: side(outer.left, table.borders.left),
            right: side(outer.right, table.borders.right),
        };
        let (gap, own) = (gap.turned(table.bidi), borders.turned(table.bidi));
        pad.top += gap.top + thick(own.top);
        pad.left += gap.left + thick(own.left);
        pad.bottom += gap.bottom + thick(own.bottom);
        pad.right += gap.right + thick(own.right);
        Cell { group, format, columns, borders, gap, pad }
    }
}

impl Engine {
    /// Lays out a table for a space of `width` points.
    pub(crate) fn table(&mut self, t: &Arc<Group>, width: f32, at: &Setting, nested: bool) -> Arc<TableBox> {
        if let Some(b) = self.cached_table(t, width, at) {
            return b;
        }
        let formats = self.scene().formats.clone();
        let format = formats.table(t);
        let source = rows_of(t);
        let mut rows: Vec<(&Arc<Group>, RowFormat, Vec<Cell>)> = Vec::new();
        let mut columns = format.grid.len();
        let mut kept: Vec<&Vec<&Arc<Group>>> = Vec::new();
        for (r, cells) in &source {
            let f = formats.row(t, r);
            if f.deleted {
                continue;
            }
            // Spans decide the column count, so conditions are worked out once it is known.
            let spans: usize = cells.iter().map(|c| columns_of(&c.props)).sum();
            columns = columns.max(f.grid_before + spans + f.grid_after);
            rows.push((r, f, vec![]));
            kept.push(cells);
        }
        let count = rows.len();
        // Rows can see their table in another way, and those that do often say the same.
        let mut seen: Vec<(&str, TableFormat)> = vec![("", format.clone())];
        let sees: Vec<usize> = rows
            .iter()
            .map(|(r, ..)| {
                seen.iter().position(|(s, _)| *s == r.shell).unwrap_or_else(|| {
                    seen.push((&r.shell, formats.table_in(t, r).unwrap_or_else(|| format.clone())));
                    seen.len() - 1
                })
            })
            .collect();
        let own = |(r, n): (&(_, RowFormat, _), &usize)| r.1.cell_spacing.unwrap_or(seen[*n].1.cell_spacing);
        let spaces: Vec<f32> = rows.iter().zip(&sees).map(own).collect();
        let apart = spaces.iter().any(|s| *s > 0.0);
        let mut looks: Vec<_> = seen.iter().map(|(_, f)| formats.cells(t, f, (count, columns))).collect();
        for (n, cells) in kept.iter().enumerate() {
            let mut col = rows[n].1.grid_before;
            for c in *cells {
                let f = looks[sees[n]].of(c, (n, col));
                let end = col + f.span;
                let row = &rows[n].1;
                let outer = Edges {
                    top: n == 0,
                    bottom: n + 1 == count,
                    left: col == row.grid_before,
                    right: end + row.grid_after >= columns,
                };
                rows[n].2.push(Cell::new(c, f, col..end, &seen[sees[n]].1, outer, apart.then_some(spaces[n])));
                col = end;
            }
        }

        self.depth += 1;
        let modern = formats.mode >= 15 || nested;
        let grid = self.columns(&format, &rows, columns.max(1), width, at, modern);
        let total = *grid.last().expect("at least one edge");
        // TL-09: older files line up the text and not the border with the margin.
        let lead = rows.first().and_then(|r| r.2.first()).map_or(format.margins.left, |c| c.format.margins.left);
        let x = match format.align {
            Align::Center => (width - total) / 2.0,
            Align::Right => width - total,
            _ if format.bidi => width - total - format.indent,
            _ => format.indent - if modern { 0.0 } else { lead },
        };

        let mut out: Vec<RowBox> = Vec::with_capacity(rows.len());
        for (group, f, cells) in &rows {
            let mut boxes = Vec::with_capacity(cells.len());
            for c in cells {
                let w = grid[c.columns.end.min(grid.len() - 1)] - grid[c.columns.start.min(grid.len() - 1)];
                let inner = (w - c.pad.left - c.pad.right).max(1.0);
                let place = Setting { cell: Some(&c.format.text), hides_mark: c.format.hides_mark, ..*at };
                let stack = if c.format.merge == Merge::Continue {
                    Stack::default()
                } else {
                    self.stack(&c.group.kids, inner, &place)
                };
                boxes.push(CellBox {
                    id: c.group.id,
                    columns: c.columns.clone(),
                    stack,
                    pad: c.pad,
                    gap: c.gap,
                    valign: c.format.valign,
                    shade: c.format.shade,
                    borders: c.borders,
                    merge: c.format.merge,
                    rows: 1,
                });
            }
            let keep_next = cells
                .first()
                .and_then(|c| first_para(&c.group.kids))
                .is_some_and(|p| formats.para(&p.props, Some(&cells[0].format.text)).keep_next);
            out.push(RowBox {
                id: group.id,
                height: 0.0,
                least: 0.0,
                asked: 0.0,
                line: 0.0,
                exact: matches!(f.height, RowHeight::Exact(_)),
                header: f.header,
                cant_split: f.cant_split,
                keep_next,
                cells: boxes,
            });
        }
        self.depth -= 1;
        merge_rows(&mut out, apart);
        let frame = apart.then_some(format.borders);
        heights(&mut out, &rows, frame);
        let table = Arc::new(TableBox { id: t.id, room: width, format, apart, x, grid, rows: out });
        self.keep_table(t, width, at, &table);
        table
    }

    /// The narrowest and widest a cell wants to be, padding included.
    fn wants(&mut self, c: &Cell, at: &Setting) -> (f32, f32) {
        let place = Setting { cell: Some(&c.format.text), ..*at };
        let (mut min, mut max) = self.block_extent(&c.group.kids, &place);
        // TL-26: a cell that has a width in points wraps its text at that all the same.
        if c.format.no_wrap && !matches!(c.format.width, Width::Points(w) if w > 0.0) {
            min = min.max(max);
        }
        max = max.max(min);
        let pad = c.pad.left + c.pad.right;
        (min + pad, max + pad)
    }

    fn block_extent(&mut self, blocks: &[Block], at: &Setting) -> (f32, f32) {
        let (mut min, mut max) = (0.0f32, 0.0f32);
        for b in blocks {
            let (a, z) = match b {
                Block::Para(p) => {
                    let (format, shaped) = self.shaped(p, at);
                    extent(&shaped, &format, self.scene().formats.default_tab)
                }
                Block::Group(g) if g.kind == GroupKind::Table => {
                    // As narrow as its words allow and as wide as its lines are long.
                    let narrow = self.table(g, 1.0, at, true).width();
                    let wide = self.table(g, 5_000.0, at, true).width();
                    (narrow.min(wide), wide)
                }
                Block::Group(g) => self.block_extent(&g.kids, at),
                _ => (0.0, 0.0),
            };
            (min, max) = (min.max(a), max.max(z));
        }
        (min, max)
    }

    /// Column edges, starting at zero.
    fn columns(
        &mut self,
        t: &TableFormat,
        rows: &[(&Arc<Group>, RowFormat, Vec<Cell>)],
        n: usize,
        space: f32,
        at: &Setting,
        modern: bool,
    ) -> Vec<f32> {
        // TL-10: percentages of older files include the padding on both sides.
        let base = if modern { space } else { space + t.margins.left + t.margins.right };
        let points = |w: Width| match w {
            Width::Points(p) => Some(p.max(0.0)),
            Width::Part(p) => Some(p * base),
            Width::Auto => None,
        };
        let target = points(t.width);
        // Widths that cells ask for, spread over the columns they cover.
        let mut wish: Vec<Option<f32>> = vec![None; n];
        for (_, _, cells) in rows {
            for c in cells.iter().filter(|c| c.columns.len() == 1) {
                if let Some(w) = points(c.format.width) {
                    let i = c.columns.start;
                    wish[i] = Some(wish[i].map_or(w, |o| if t.fixed { o } else { o.max(w) }));
                }
            }
        }
        for (_, _, cells) in rows {
            for c in cells.iter().filter(|c| c.columns.len() > 1) {
                let Some(w) = points(c.format.width) else { continue };
                let known: f32 = c.columns.clone().filter_map(|i| wish[i]).sum();
                let open: Vec<usize> = c.columns.clone().filter(|i| wish[*i].is_none()).collect();
                if !open.is_empty() && w > known {
                    let grid = |i: &usize| t.grid.get(*i).copied().unwrap_or(1.0).max(0.1);
                    let sum: f32 = open.iter().map(grid).sum();
                    for i in &open {
                        wish[*i] = Some((w - known) * grid(i) / sum);
                    }
                }
            }
        }
        let grid = |i: usize| t.grid.get(i).copied().filter(|w| *w > 0.0);
        // To know what a table wants, those in it are laid out three times, and those in them nine times.
        if t.fixed || self.depth > MAX_FITTED {
            // TL-02
            let mut w: Vec<f32> = (0..n).map(|i| wish[i].or(grid(i)).unwrap_or(0.0)).collect();
            let blank = w.iter().filter(|w| **w <= 0.0).count();
            if blank > 0 {
                let left = (target.unwrap_or(base) - w.iter().sum::<f32>()).max(0.0);
                w.iter_mut().filter(|w| **w <= 0.0).for_each(|w| *w = left / blank as f32);
            }
            return edges(&w);
        }

        let (mut min, mut max) = (vec![0.0f32; n], vec![0.0f32; n]);
        let mut wide = Vec::new();
        for (_, _, cells) in rows {
            for c in cells {
                let (a, z) = self.wants(c, at);
                if c.columns.len() == 1 {
                    let i = c.columns.start;
                    (min[i], max[i]) = (min[i].max(a), max[i].max(z));
                } else {
                    wide.push((c.columns.clone(), a, z));
                }
            }
        }
        for (r, a, z) in wide {
            // TL-06: shared out by what the columns want themselves.
            for (list, need) in [(true, a), (false, z)] {
                let have: f32 = r.clone().map(|i| if list { min[i] } else { max[i] }).sum();
                if need > have {
                    let share: Vec<f32> = r.clone().map(|i| (min[i] + max[i]).max(0.1)).collect();
                    let sum: f32 = share.iter().sum();
                    for (k, i) in r.clone().enumerate() {
                        let add = (need - have) * share[k] / sum;
                        if list { min[i] += add } else { max[i] += add }
                    }
                }
            }
        }
        for i in 0..n {
            max[i] = max[i].max(min[i]);
        }
        let any_wish = wish.iter().any(Option::is_some);
        // TL-03 and TL-04: start from what cells ask for, otherwise from the longest line.
        let mut w: Vec<f32> = (0..n).map(|i| wish[i].unwrap_or(max[i]).max(min[i])).collect();
        let sum = |w: &[f32]| w.iter().sum::<f32>();
        // A table without a width of its own stays inside the space it has.
        let room = if modern { space - t.indent.max(0.0) } else { base - t.indent.max(0.0) };
        let goal = match target {
            Some(t) => t,
            None if any_wish => {
                sum(&(0..n).map(|i| wish[i].unwrap_or(max[i])).collect::<Vec<_>>()).min(room.max(sum(&min)))
            }
            None => sum(&w).min(room),
        };
        let now = sum(&w);
        if now > goal + 0.01 {
            let give: Vec<f32> = (0..n).map(|i| w[i] - min[i]).collect();
            let spare = sum(&give);
            if spare >= now - goal {
                for i in 0..n {
                    w[i] -= give[i] * (now - goal) / spare;
                }
            } else if matches!(t.width, Width::Points(_)) {
                // TL-05: a width in points gives way to the longest words.
                w = min;
            } else {
                let limit = goal.max(1.0);
                let s = sum(&min);
                w = if s > limit { min.iter().map(|m| m * limit / s).collect() } else { min };
            }
        } else if now < goal - 0.01 && target.is_some() {
            // Spare room goes to the columns in proportion to their width.
            let open: Vec<usize> = (0..n).filter(|i| wish[*i].is_none()).collect();
            let pool: Vec<usize> = if open.is_empty() { (0..n).collect() } else { open };
            let s: f32 = pool.iter().map(|i| w[*i].max(0.1)).sum();
            let add = goal - now;
            for i in pool {
                w[i] += add * w[i].max(0.1) / s;
            }
        }
        edges(&w)
    }
}

fn edges(w: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0];
    let mut x = 0.0;
    for w in w {
        x += w;
        out.push(x);
    }
    out
}

fn first_para(blocks: &[Block]) -> Option<&Arc<write_doc::model::Para>> {
    blocks.iter().find_map(|b| match b {
        Block::Para(p) => Some(p),
        Block::Group(g) if g.kind == GroupKind::Wrap => first_para(&g.kids),
        _ => None,
    })
}

/// Counts the rows each merged cell reaches over. Cells that are `apart` have their lines inside.
fn merge_rows(rows: &mut [RowBox], apart: bool) {
    for r in 0..rows.len() {
        for c in 0..rows[r].cells.len() {
            if rows[r].cells[c].merge != Merge::Start {
                continue;
            }
            let columns = rows[r].cells[c].columns.clone();
            let below = rows[r + 1..]
                .iter()
                .take_while(|b| b.cells.iter().any(|x| x.merge == Merge::Continue && x.columns.start == columns.start))
                .count();
            rows[r].cells[c].rows = below + 1;
            // The lower border is that of the last cell in the merge.
            let last = rows[r + below].cells.iter().find(|x| x.columns.start == columns.start);
            if let Some((border, gap)) = last.map(|x| (x.borders.bottom, x.gap.bottom)) {
                let own = &mut rows[r].cells[c];
                if apart {
                    own.pad.bottom += gap + thick(border) - own.gap.bottom - thick(own.borders.bottom);
                }
                own.borders.bottom = border;
                own.gap.bottom = gap;
            }
        }
    }
}

/// `frame` has the lines around a table with space between its cells.
fn heights(rows: &mut [RowBox], source: &[(&Arc<Group>, RowFormat, Vec<Cell>)], frame: Option<Edges<Option<Border>>>) {
    // The merged cells that end in each row: the row they begin in and which of its cells it is.
    let mut ends: Vec<Vec<(usize, usize)>> = vec![vec![]; rows.len()];
    for (r, row) in rows.iter().enumerate() {
        for (n, c) in row.cells.iter().enumerate().filter(|(_, c)| c.rows > 1) {
            ends[r + c.rows - 1].push((r, n));
        }
    }
    for r in 0..rows.len() {
        let above = if r > 0 { Some(&rows[r - 1]) } else { None };
        let own = rows[r]
            .cells
            .iter()
            .filter(|c| c.merge != Merge::Continue)
            .map(|c| {
                let over = above
                    .and_then(|a| a.cells.iter().find(|x| x.columns.contains(&c.columns.start)))
                    .and_then(|x| x.borders.bottom);
                thick(stronger(c.borders.top, over))
            })
            .fold(0.0, f32::max);
        // The lines of cells that are apart are in the room around their text.
        let line = frame.map_or(own, |f| if r == 0 { thick(f.top) } else { 0.0 });
        // TL-12: text starts below the largest top padding of the row.
        let top = rows[r].cells.iter().map(|c| c.pad.top).fold(0.0, f32::max);
        for c in &mut rows[r].cells {
            c.pad.top = top;
        }
        let content =
            rows[r].cells.iter().filter(|c| c.alone()).map(|c| c.with_pads(c.stack.height)).fold(0.0, f32::max);
        let bottom = bottom_pad(&rows[r].cells);
        rows[r].line = line;
        rows[r].least = content - rows[r].uncounted();
        // TL-25: the room above and below the text comes on top of that.
        rows[r].asked = if let RowHeight::AtLeast(h) = source[r].1.height { top + h + bottom } else { 0.0 };
        rows[r].height = match source[r].1.height {
            // TL-14
            RowHeight::Exact(h) => h + bottom,
            RowHeight::AtLeast(_) | RowHeight::Auto => line + content.max(rows[r].asked),
        };
        // A merged cell that needs more than its rows have makes the last of them higher.
        for (s, c) in &ends[r] {
            let c = &rows[*s].cells[*c];
            let need = c.with_pads(c.stack.height);
            let have: f32 = rows[*s..=r].iter().map(|r| r.height).sum::<f32>() - rows[*s].line;
            if need > have && !rows[r].exact {
                rows[r].height += need - have;
            }
        }
    }
}
