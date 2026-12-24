//! Working on tables: what is selected of them, and changing that.
use crate::{Error, Session, Unit};
use std::{ops::Range, sync::Arc};
use write_doc::{
    Clip, Editor, ParaChange, Pos, Selection,
    format::{Align, Formats, Merge, Rgb, RowHeight, VAlign},
    model::*,
    table::{CellRange, Grid, GridCell, Laid, LaidRow, NARROWEST, Parts, Reach, TableChange, TableStyle},
};
use write_layout::{CellAt, Rect, RowBox, stronger};

/// How the selected cells look. `None` stands for something that is not the same in all of them.
#[derive(Clone, Debug, PartialEq)]
pub struct TableLook {
    pub range: CellRange,
    /// How many rows and columns the table has.
    pub rows: usize,
    pub columns: usize,
    /// In points, as they show.
    pub width: Option<f32>,
    pub height: Option<f32>,
    /// Whether the rows stay that high, whatever is in them.
    pub exact: bool,
    /// How many cells are selected. Those that were merged count as one.
    pub cells: usize,
    /// Whether the rows come back on every page. Only those from the first one on can.
    pub header: Option<bool>,
    /// Where text stands in the cells.
    pub align: Option<(Align, VAlign)>,
    pub shade: Option<Option<Rgb>>,
    /// Where the table stands between the margins.
    pub place: Align,
    /// The name of its style in the file.
    pub style: Option<String>,
    /// Which parts its style makes stand out.
    pub parts: Parts,
}

/// The styles for tables to choose from, with what they were made from.
pub(crate) type TableStyles = (Arc<Formats>, Parts, Arc<[TableStyle]>);

/// What the mouse can take hold of in a table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// A press selects this around the place.
    Select(Unit),
    /// The line after this many columns.
    Line { table: NodeId, line: usize },
    /// The line below a row that is this high, not counting the line above it.
    Foot { table: NodeId, row: NodeId, height: f32 },
}

/// Something to take hold of, and where it is on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableSpot {
    pub hold: Hold,
    pub rect: Rect,
}

/// The least room above a table from where its columns are taken, in points.
const ABOVE: f32 = 7.0;

/// The rect around all of these.
fn around<'a>(all: impl Iterator<Item = &'a CellAt>) -> Option<Rect> {
    all.map(|c| c.rect).reduce(|a, b| a.around(&b))
}

/// What all of these are, when they are the same.
pub(crate) fn same<T: PartialEq>(all: impl IntoIterator<Item = T>) -> Option<T> {
    let mut all = all.into_iter();
    let first = all.next()?;
    all.all(|v| v == first).then_some(first)
}

/// To a tenth of a point, as the boxes show it.
fn tenths(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

impl Session {
    /// The cells that are selected, or the one with the caret. `None` outside of tables, and when more
    /// than one table is selected.
    pub fn cells(&self) -> Option<CellRange> {
        self.snapshot().cells(self.selection)
    }

    /// The first and the last place in the part of a table that is around what is selected. From one to
    /// the other, the selection takes all of it.
    pub(crate) fn cells_around(&self, s: Selection, unit: Unit) -> Option<(Pos, Pos)> {
        let range = self.snapshot().cells(s)?;
        let grid = Grid::of(self.snapshot().table(range.table)?);
        let rows = if matches!(unit, Unit::Column | Unit::Table) { 0..grid.rows.len() } else { range.rows };
        let columns = if matches!(unit, Unit::Row | Unit::Table) { 0..grid.columns } else { range.columns };
        let (first, last) = grid.ends(&CellRange { rows, columns, ..range })?;
        let first = first.group.paras().first()?.id;
        let last = last.group.paras().last().map(|p| (p.id, p.len()))?;
        Some((self.snap(Pos { para: first, at: 0 }), self.snap(Pos { para: last.0, at: last.1 })))
    }

    /// Selects the cells, rows or columns around what is selected, or the table.
    pub fn select_cells(&mut self, unit: Unit) {
        if let Some((a, z)) = self.cells_around(self.selection, unit) {
            self.doc.break_typing();
            self.stand(a, z, false);
        }
    }

    /// The closest point on a page that is in the table with this place.
    pub(crate) fn nearest_inside(&self, pos: Pos, page: usize, x: f32, y: f32) -> (f32, f32) {
        let room = self
            .snapshot()
            .cells(Selection::caret(pos))
            .and_then(|r| around(self.layout.pages.get(page)?.cells(self.areas()).filter(|c| c.of.id == r.table)));
        room.map_or((x, y), |r| (x.clamp(r.x + 1.0, r.right() - 1.0), y.clamp(r.y + 1.0, r.bottom() - 1.0)))
    }

    /// What the mouse takes hold of at a place on a page, if that belongs to a table. Lines can be taken
    /// from as far away as `near`.
    pub fn table_spot(&self, page: usize, x: f32, y: f32, near: f32) -> Option<TableSpot> {
        if self.margin().is_some_and(|m| m.page != page) {
            return None;
        }
        let on = self.layout.pages.get(page)?;
        let cells = || on.cells(self.areas());
        let of = |id| cells().filter(move |c| c.of.id == id);
        // The tables in cells come last, and the smallest thing at a place is what is meant.
        for c in cells().rev() {
            let (r, b, table) = (c.rect, c.boxed(), c.of.id);
            let along = |v: f32, from: f32, to: f32| v >= from - near && v <= to + near;
            if along(y, r.y, r.bottom()) {
                let sides = [(r.right(), b.columns.end), (r.x, b.columns.start)];
                let sides = if c.of.format.bidi { [(r.x, b.columns.end), (r.right(), b.columns.start)] } else { sides };
                // The line where the table begins stays where it is.
                let line = sides.into_iter().find(|(at, line)| (at - x).abs() <= near && *line > 0);
                if let Some((at, line)) = line {
                    let whole = around(of(table))?;
                    let hold = Hold::Line { table, line };
                    return Some(TableSpot { hold, rect: Rect::new(at, whole.y, 0.0, whole.h) });
                }
            }
            if along(x, r.x, r.right()) {
                let row = match (r.bottom() - y).abs() <= near {
                    true => Some((c.row + b.rows - 1, r.bottom())),
                    false => ((r.y - y).abs() <= near && c.row > 0).then(|| (c.row - 1, r.y)),
                };
                if let Some((row, at)) = row.filter(|(r, _)| *r < c.of.rows.len()) {
                    let whole = around(of(table))?;
                    let row = &c.of.rows[row];
                    let hold = Hold::Foot { table, row: row.id, height: row.counted() };
                    return Some(TableSpot { hold, rect: Rect::new(whole.x, at, whole.w, 0.0) });
                }
            }
            if r.contains(x, y) {
                let edge = x - r.x < b.pad.left * 0.85;
                return edge.then_some(TableSpot { hold: Hold::Select(Unit::Cell), rect: r });
            }
        }
        let above = cells().rev().find(|c| {
            let far = c.rect.y - y;
            c.row == 0 && x >= c.rect.x && x < c.rect.right() && far >= 0.0 && far <= ABOVE.max(near * 2.0)
        });
        if let Some(c) = above {
            let whole = around(of(c.of.id))?;
            let rect = Rect::new(c.rect.x, whole.y, c.rect.w, whole.h);
            return Some(TableSpot { hold: Hold::Select(Unit::Column), rect });
        }
        // Beside a row, when nothing else is meant there.
        let (pos, _) = self.under(page, x, y)?;
        let range = self.snapshot().cells(Selection::caret(pos))?;
        let rows = Grid::of(self.snapshot().table(range.table)?).rows;
        let ours = |r: &RowBox| rows[range.rows.clone()].iter().any(|own| own.group.id == r.id);
        let row = around(of(range.table).filter(|c| c.of.rows[c.row..c.row + c.boxed().rows].iter().any(ours)))?;
        let beside = x < row.x && y >= row.y && y < row.bottom();
        beside.then_some(TableSpot { hold: Hold::Select(Unit::Row), rect: row })
    }

    /// How far a line of a table goes when it is taken this far, and how wide or high that makes what is
    /// before it. A column has a least width, and a row has room for its text.
    pub fn pulled(&self, hold: &Hold, by: f32) -> Option<(f32, f32)> {
        match *hold {
            Hold::Select(_) => None,
            Hold::Line { table, line } => {
                let shown = self.layout.table(table)?;
                let used = Grid::of(self.snapshot().table(table)?).columns;
                let widths: Vec<f32> = shown.widths().take(used).collect();
                let (before, next) = (*widths.get(line.checked_sub(1)?)?, widths.get(line));
                let most = next.map_or(f32::MAX, |n| n - NARROWEST).max(0.0);
                let way = if shown.format.bidi { -1.0 } else { 1.0 };
                let more = (by * way).max((NARROWEST - before).min(0.0)).min(most);
                Some((more * way, before + more))
            }
            Hold::Foot { table, row, height } => {
                let least = self.layout.table(table)?.rows.iter().find(|r| r.id == row)?.least.min(height);
                let to = (height + by).max(least);
                Some((to - height, to))
            }
        }
    }

    /// Moves a line of a table by some points, to the right or down.
    pub fn pull(&mut self, hold: &Hold, by: f32) -> Result<(), Error> {
        let (table, rows, change) = match *hold {
            Hold::Select(_) => return Ok(()),
            Hold::Line { table, line } => (table, 0..1, TableChange::MoveLine { line, by }),
            Hold::Foot { table, row, height } => {
                let Some(group) = self.snapshot().table(table) else { return Ok(()) };
                let rows = group.parts(GroupKind::Row);
                let Some(at) = rows.iter().position(|r| r.id == row) else { return Ok(()) };
                let height = (height + by).max(1.0);
                let height = match self.layout().formats.row(group, rows[at]).height {
                    RowHeight::Exact(_) => RowHeight::Exact(height),
                    _ => RowHeight::AtLeast(height),
                };
                (table, at..at + 1, TableChange::RowHeight(height))
            }
        };
        self.change_cells(&CellRange { table, rows, columns: 0..1 }, &change)
    }

    /// What takes the selected cells away, when they are all of some rows or columns.
    pub(crate) fn whole_parts(&self) -> Option<TableChange> {
        let Some(Reach::Cells(range)) = self.snapshot().reach(self.selection) else { return None };
        let grid = Grid::of(self.snapshot().table(range.table)?);
        let (rows, columns) = (0..grid.rows.len(), 0..grid.columns);
        let all = |rows: &Range<usize>, columns: &Range<usize>| {
            let within = CellRange { rows: rows.clone(), columns: columns.clone(), ..range };
            grid.covered(&within).as_ref() == Some(&range)
        };
        match () {
            _ if all(&rows, &columns) => Some(TableChange::DeleteTable),
            _ if all(&range.rows, &columns) => Some(TableChange::DeleteRows),
            _ if all(&rows, &range.columns) => Some(TableChange::DeleteColumns),
            _ => None,
        }
    }

    /// Selects what is in the next cell of the table, or the one before. After the last one comes a
    /// new row.
    pub(crate) fn next_cell(&mut self, after: bool) -> Result<(), Error> {
        let Some(head) = self.snapshot().cells(Selection::caret(self.selection.head)) else { return Ok(()) };
        let snap = self.snapshot().clone();
        let Some(table) = snap.table(head.table) else { return Ok(()) };
        let grid = Grid::of(table);
        let all = CellRange { rows: 0..grid.rows.len(), columns: 0..grid.columns, ..head.clone() };
        let shows = |(r, c): &(usize, &GridCell)| c.merge != Merge::Continue && !grid.rows[*r].gone;
        let cells: Vec<_> = grid.cells(&all).filter(shows).collect();
        let here = cells.iter().position(|(r, c)| *r == head.rows.start && c.columns == head.columns).unwrap_or(0);
        let next = if after { here.checked_add(1) } else { here.checked_sub(1) };
        let Some(next) = next else { return Ok(()) };
        let Some((_, cell)) = cells.get(next) else {
            let last = grid.rows.iter().rposition(|r| !r.gone).unwrap_or(0);
            let row = CellRange { rows: last..last + 1, ..head };
            self.change_cells(&row, &TableChange::InsertRows { after: true })?;
            // From there on the first of the new cells is selected, and that is empty.
            let from = self.snapshot().ordered(self.selection).map_or(self.selection.anchor, |(a, _)| a);
            self.stand(from, from, false);
            return Ok(());
        };
        let paras = cell.group.paras();
        let (Some(a), Some(z)) = (paras.first(), paras.last()) else { return Ok(()) };
        self.doc.break_typing();
        self.stand(self.snap(Pos { para: a.id, at: 0 }), self.snap(Pos { para: z.id, at: z.len() }), false);
        Ok(())
    }

    /// Whether a page can begin at the row with the caret, which only a table that is not in another
    /// one allows.
    pub(crate) fn splits_table(&self) -> bool {
        let head = self.snapshot().cells(Selection::caret(self.selection.head));
        head.is_some_and(|h| self.snapshot().body().blocks.iter().any(|b| b.id() == h.table))
    }

    /// Makes a table of its own from the row with the caret on. `part` puts what parts them into the
    /// paragraph between them, and says where the caret goes when it does not stay.
    pub(crate) fn break_table(
        &mut self,
        part: impl FnOnce(&mut Editor, Pos) -> write_doc::Result<Option<Pos>>,
    ) -> Result<(), Error> {
        let Some(range) = self.snapshot().cells(Selection::caret(self.selection.head)) else { return Ok(()) };
        self.let_go();
        let laid = self.laid(&range);
        self.dress_near(|e, selection| {
            if let Some(s) = e.change_table(&range, &TableChange::SplitTable, &laid)? {
                *selection = Selection::caret(part(e, s.head)?.unwrap_or(selection.head));
            }
            Ok(())
        })
    }

    /// Puts copied cells over those from the first selected one on. Rows that fit the table are added
    /// above the caret instead.
    pub(crate) fn paste_cells(&mut self, range: &CellRange, clip: &Clip) -> Result<(), Error> {
        let columns = self.snapshot().table(range.table).map_or(0, |t| Grid::of(t).columns);
        let rows = clip.table().is_some_and(|c| Grid::of(c).columns == columns);
        let several = matches!(self.snapshot().reach(self.selection), Some(Reach::Cells(_)));
        let laid = self.laid(range);
        self.dress_near(|e, selection| {
            *selection = Selection::caret(e.paste_cells(range, clip, rows && !several, &laid)?);
            Ok(())
        })
    }

    /// Does something with the selected cells, or with their rows, columns or table.
    pub fn change_table(&mut self, change: &TableChange) -> Result<(), Error> {
        match self.cells() {
            Some(range) => self.change_cells(&range, change),
            None => Ok(()),
        }
    }

    /// Like [`Self::change_table`] for some cells, selected or not.
    pub fn change_cells(&mut self, range: &CellRange, change: &TableChange) -> Result<(), Error> {
        let laid = self.laid(range);
        self.dress_near(|e, selection| {
            *selection = e.change_table(range, change, &laid)?.unwrap_or(*selection);
            Ok(())
        })
    }

    /// Several changes in one step to how the cells look.
    pub(crate) fn dress_cells(&mut self, range: &CellRange, changes: &[TableChange]) -> Result<(), Error> {
        let laid = self.laid(range);
        self.dress(|e| e.dress_table(range, changes, &laid))
    }

    /// Puts a new table where the caret is, as wide as the text there.
    pub fn insert_table(&mut self, columns: usize, rows: usize) -> Result<(), Error> {
        self.end_composing();
        self.let_go();
        self.settle_typing();
        let here = self.selection().head.para;
        let width = self.layout().origin(here, self.near_page()).map_or(451.0, |o| o.width);
        self.change(|e, at| e.insert_table(at, columns, rows, width))
    }

    /// Puts the text of the selected cells in one of nine places in them.
    pub fn align_cells(&mut self, across: Align, down: VAlign) -> Result<(), Error> {
        let Some(range) = self.cells() else { return Ok(()) };
        let snap = self.snapshot().clone();
        let Some(table) = snap.table(range.table) else { return Ok(()) };
        let grid = Grid::of(table);
        let cells: Vec<&Arc<Group>> = grid.cells(&range).map(|(_, c)| c.group).collect();
        let mark = match down {
            VAlign::Top => None,
            VAlign::Center => Some("<w:vAlign w:val=\"center\"/>"),
            VAlign::Bottom => Some("<w:vAlign w:val=\"bottom\"/>"),
        };
        let formats = self.layout().formats.clone();
        let paras = cells.iter().flat_map(|c| c.paras()).map(|p| self.part(p, 0..p.len() + 1)).collect::<Vec<_>>();
        self.dress(|e| {
            for c in cells {
                e.set_prop(c.id, "vAlign", mark)?;
            }
            for p in &paras {
                let now = &p.para.props;
                let new = formats.change_para(&p.style, p.cell.as_deref(), now, &ParaChange::Align(across));
                e.set_props(p.para.id, &new)?;
            }
            Ok(())
        })
    }

    /// How the selected cells look, when some are.
    pub fn table_look(&self) -> Option<TableLook> {
        let range = self.cells()?;
        let (table, shown) = (self.snapshot().table(range.table)?, self.layout.table(range.table)?);
        let grid = Grid::of(table);
        let formats = &self.layout().formats;
        let widths: Vec<f32> = shown.widths().collect();
        let rows = || grid.rows[range.rows.start..range.rows.end.min(grid.rows.len())].iter();
        let of = |r: &write_doc::table::GridRow| formats.row(table, r.group);
        // Where the rows and cells are on the pages.
        let (mut tall, mut boxes) = (IdMap::default(), IdMap::default());
        for r in &shown.rows {
            tall.insert(r.id, tenths(r.counted()));
            boxes.extend(r.cells.iter().map(|c| (c.id, c)));
        }
        let (mut aligns, mut shades, mut wide) = (vec![], vec![], vec![]);
        for (_, c) in grid.cells(&range).filter(|(_, c)| c.merge != Merge::Continue) {
            wide.push(tenths(widths.get(c.columns.clone())?.iter().sum()));
            let Some(b) = boxes.get(&c.group.id) else { continue };
            shades.push(b.shade);
            let paras = c.group.paras().into_iter().filter_map(|p| self.layout().shown(p.id));
            aligns.extend(paras.map(|p| (p.format.align, b.valign)));
        }
        Some(TableLook {
            rows: grid.rows.len(),
            columns: grid.columns,
            cells: wide.len(),
            width: same(wide),
            height: same(rows().filter_map(|r| tall.get(&r.group.id).copied())),
            exact: rows().all(|r| matches!(of(r).height, RowHeight::Exact(_))),
            header: (range.rows.start == 0).then(|| rows().all(|r| of(r).header)),
            align: same(aligns),
            shade: same(shades),
            place: formats.table(table).align,
            style: formats.table_style_name(table).map(str::to_string),
            parts: Parts::of(table),
            range,
        })
    }

    /// The styles for tables to choose from, each with a sample of a table that has these parts.
    pub fn table_styles(&self, parts: Parts) -> Arc<[TableStyle]> {
        let f = &self.layout().formats;
        if let Some((of, had, styles)) = &*self.table_styles.borrow()
            && Arc::ptr_eq(of, f)
            && *had == parts
        {
            return styles.clone();
        }
        let mut all = f.table_styles(parts);
        for sample in all.iter_mut().map(|s| &mut s.sample) {
            // Between two cells the stronger line shows.
            for r in 0..sample.len() {
                for c in 0..sample[r].len() {
                    if let Some(below) = sample.get(r + 1).map(|n| n[c].borders.top) {
                        let line = stronger(sample[r][c].borders.bottom, below);
                        (sample[r][c].borders.bottom, sample[r + 1][c].borders.top) = (line, line);
                    }
                    if let Some(beside) = sample[r].get(c + 1).map(|n| n.borders.left) {
                        let line = stronger(sample[r][c].borders.right, beside);
                        (sample[r][c].borders.right, sample[r][c + 1].borders.left) = (line, line);
                    }
                }
            }
        }
        let styles: Arc<[TableStyle]> = all.into();
        *self.table_styles.borrow_mut() = Some((f.clone(), parts, styles.clone()));
        styles
    }

    /// How a table is laid out now.
    fn laid(&self, range: &CellRange) -> Laid {
        let (Some(shown), Some(table)) = (self.layout.table(range.table), self.snapshot().table(range.table)) else {
            return Laid::default();
        };
        let laid = |r: &Arc<Group>| {
            let shown = shown.rows.iter().find(|s| s.id == r.id);
            shown.map_or_else(LaidRow::default, |s| LaidRow { height: s.counted(), least: s.least })
        };
        let rows = table.parts(GroupKind::Row).into_iter().map(laid).collect();
        Laid { columns: shown.widths().collect(), rows, room: shown.room, bidi: shown.format.bidi }
    }
}
