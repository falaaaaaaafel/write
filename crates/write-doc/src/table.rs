//! Tables as rows and columns, and what a selection takes of them.
mod change;
mod looks;
pub(crate) mod styles;

pub use change::{Laid, LaidRow, NARROWEST, TableChange};
pub use looks::AutoFit;
pub use styles::{Parts, SampleCell, StyleGroup, TableStyle};

use crate::{
    Editor, Result, Snapshot,
    edit::{Pos, Selection},
    format::{self, Merge, twips},
    model::*,
};
use std::{ops::Range, sync::Arc};

/// Some rows and columns of a table, counted from its first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellRange {
    pub table: NodeId,
    pub rows: Range<usize>,
    pub columns: Range<usize>,
}

/// More columns than this are a mistake in the file, or worse.
const MOST: usize = 1000;

/// The rows and columns of a table as its file says.
#[derive(Debug)]
pub struct Grid<'a> {
    pub rows: Vec<GridRow<'a>>,
    pub columns: usize,
}

#[derive(Debug)]
pub struct GridRow<'a> {
    pub group: &'a Arc<Group>,
    pub cells: Vec<GridCell<'a>>,
    /// Someone took it away while changes were recorded, so it does not show.
    pub gone: bool,
}

#[derive(Debug)]
pub struct GridCell<'a> {
    pub group: &'a Arc<Group>,
    pub columns: Range<usize>,
    pub merge: Merge,
}

/// The widths of the columns as the file says, in twentieths of a point.
pub(crate) fn widths_of(table: &Group) -> Vec<f32> {
    let grid = crate::xml::parse_fragment(&table.shell).ok();
    let columns = grid.iter().flat_map(|g| g.els()).filter(|e| e.name == "w:gridCol");
    columns.map(|e| e.attr("w:w").and_then(twips).unwrap_or(0.0) * 20.0).collect()
}

pub(crate) fn grid_xml(widths: &[f32]) -> String {
    let columns: String = widths.iter().map(|w| format!("<w:gridCol w:w=\"{w:.0}\"/>")).collect();
    format!("<w:tblGrid>{columns}</w:tblGrid>")
}

/// The properties of a cell that covers this many columns.
pub(crate) fn span(cell: &Props, columns: usize) -> Props {
    let xml = (columns > 1).then(|| format!("<w:gridSpan w:val=\"{columns}\"/>"));
    cell.with("gridSpan", xml.as_deref())
}

fn count(props: &Props, key: &str) -> Option<usize> {
    props.el(key)?.val()?.parse().ok()
}

/// How many columns a cell covers.
pub fn columns_of(cell: &Props) -> usize {
    format::span(cell.el("gridSpan").as_ref())
}

/// Whether a row with these properties was taken away while changes were recorded.
fn is_gone(row: &Props) -> bool {
    row.has("del")
}

/// The rows and columns that a cell covers.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    rows: Range<usize>,
    columns: Range<usize>,
}

impl Place {
    fn with(&self, other: &Place) -> Place {
        let both = |a: &Range<usize>, b: &Range<usize>| a.start.min(b.start)..a.end.max(b.end);
        Place { rows: both(&self.rows, &other.rows), columns: both(&self.columns, &other.columns) }
    }
    fn is_in(&self, range: &CellRange) -> bool {
        let within = |a: &Range<usize>, b: &Range<usize>| a.start >= b.start && a.end <= b.end;
        within(&self.rows, &range.rows) && within(&self.columns, &range.columns)
    }
}

/// The two of these cells between which a selection takes the most, in their order. A selection takes
/// everything between its ends, so these two lie at the outer sides.
fn ends<T>(cells: &[(Place, T)]) -> Option<(&T, &T)> {
    let sides: [fn(&Place) -> [isize; 2]; 8] = [
        |p| [p.rows.start as isize, p.columns.start as isize],
        |p| [p.rows.start as isize, -(p.columns.end as isize)],
        |p| [-(p.rows.end as isize), p.columns.start as isize],
        |p| [-(p.rows.end as isize), -(p.columns.end as isize)],
        |p| [p.columns.start as isize, p.rows.start as isize],
        |p| [p.columns.start as isize, -(p.rows.end as isize)],
        |p| [-(p.columns.end as isize), p.rows.start as isize],
        |p| [-(p.columns.end as isize), -(p.rows.end as isize)],
    ];
    let outer = |side: fn(&Place) -> [isize; 2]| (0..cells.len()).min_by_key(|i| side(&cells[*i].0));
    let mut outer: Vec<usize> = sides.into_iter().filter_map(outer).collect();
    outer.sort_unstable();
    outer.dedup();
    let pairs = outer.iter().enumerate().flat_map(|(n, a)| outer[n..].iter().map(move |z| (*a, *z)));
    let takes = |(a, z): &(usize, usize)| {
        let all = cells[*a].0.with(&cells[*z].0);
        all.rows.len() * all.columns.len()
    };
    let (a, z) = pairs.rev().max_by_key(takes)?;
    Some((&cells[a].1, &cells[z].1))
}

/// Whether two ranges have something in common.
pub(crate) fn meet(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && a.end > b.start
}

impl<'a> Grid<'a> {
    pub fn of(table: &'a Group) -> Grid<'a> {
        let mut columns = 0;
        let row = |group: &'a Arc<Group>| {
            let mut at = count(&group.props, "gridBefore").unwrap_or(0).min(MOST);
            let cells = group.parts(GroupKind::Cell).into_iter().map(|group| {
                let start = at;
                at += columns_of(&group.props);
                let merge = Merge::of(group.props.el("vMerge").as_ref());
                GridCell { group, columns: start..at, merge }
            });
            let cells = cells.collect();
            columns = columns.max(at + count(&group.props, "gridAfter").unwrap_or(0).min(MOST));
            GridRow { group, cells, gone: is_gone(&group.props) }
        };
        let rows = table.parts(GroupKind::Row).into_iter().map(row).collect();
        Grid { rows, columns }
    }

    /// The rows that a cell reaches over, which is more than one when it is merged with those below.
    fn reach_down(&self, row: usize, cell: &GridCell) -> Range<usize> {
        if cell.merge != Merge::Start {
            return row..row + 1;
        }
        let goes_on =
            |r: &&GridRow| r.cells.iter().any(|c| c.merge == Merge::Continue && c.columns.start == cell.columns.start);
        row..row + 1 + self.rows[row + 1..].iter().take_while(goes_on).count()
    }

    /// The rows and columns of a cell.
    fn place(&self, id: NodeId) -> Option<Place> {
        self.rows.iter().enumerate().find_map(|(r, row)| {
            let cell = row.cells.iter().find(|c| c.group.id == id)?;
            Some(Place { rows: self.reach_down(r, cell), columns: cell.columns.clone() })
        })
    }

    /// The cells that show and are in some rows and columns with all that they cover.
    fn whole(&self, range: &CellRange) -> Vec<(Place, &GridCell<'a>)> {
        self.cells(range)
            .filter(|(r, c)| c.merge != Merge::Continue && !self.rows[*r].gone)
            .map(|(r, c)| (Place { rows: self.reach_down(r, c), columns: c.columns.clone() }, c))
            .filter(|(p, _)| p.is_in(range))
            .collect()
    }

    /// The cells from which and to which a selection takes some rows and columns, but no cell that
    /// reaches out of them.
    pub fn ends(&self, range: &CellRange) -> Option<(&GridCell<'a>, &GridCell<'a>)> {
        ends(&self.whole(range)).map(|(a, z)| (*a, *z))
    }

    /// The rows and columns that the cells cover which are in these as a whole.
    pub fn covered(&self, range: &CellRange) -> Option<CellRange> {
        let all = self.whole(range).into_iter().map(|(p, _)| p).reduce(|a, b| a.with(&b))?;
        Some(CellRange { table: range.table, rows: all.rows, columns: all.columns })
    }

    /// The cells that are at least partly in some rows and columns, with the row of each.
    pub fn cells(&self, range: &CellRange) -> impl Iterator<Item = (usize, &GridCell<'a>)> {
        let columns = range.columns.clone();
        let rows = self.rows.iter().enumerate().take(range.rows.end).skip(range.rows.start);
        rows.flat_map(move |(r, row)| row.cells.iter().map(move |c| (r, c)))
            .filter(move |(_, c)| meet(&c.columns, &columns))
    }
}

/// A table with a row and a cell of it.
#[derive(Clone, Copy)]
struct Inside<'a> {
    table: &'a Arc<Group>,
    row: &'a Arc<Group>,
    cell: &'a Arc<Group>,
}

/// The cells around a paragraph, the innermost last.
fn cells_around(blocks: &[Block], id: NodeId) -> Option<Vec<Inside<'_>>> {
    fn walk<'a>(blocks: &'a [Block], id: NodeId, groups: &mut Vec<&'a Arc<Group>>) -> bool {
        blocks.iter().any(|b| match b {
            Block::Para(p) => p.id == id,
            Block::Group(g) => {
                groups.push(g);
                let found = walk(&g.kids, id, groups);
                if !found {
                    groups.pop();
                }
                found
            }
            _ => false,
        })
    }
    let mut groups = Vec::new();
    walk(blocks, id, &mut groups).then_some(())?;
    groups.retain(|g| matches!(g.kind, GroupKind::Table | GroupKind::Row | GroupKind::Cell));
    Some(groups.as_chunks().0.iter().map(|[table, row, cell]| Inside { table, row, cell }).collect())
}

/// How many cells two places have around both of them.
fn shared(a: &[Inside], z: &[Inside]) -> usize {
    a.iter().zip(z).take_while(|(a, z)| a.cell.id == z.cell.id).count()
}

/// What a selection takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Everything from one place to the other. Of a table that only one of them is in, that is whole
    /// rows. One character more than a paragraph has stands for its end.
    Text(Pos, Pos),
    /// Cells of one table.
    Cells(CellRange),
}

/// What is selected, piece by piece.
#[derive(Clone, Debug, Default)]
pub struct Chosen {
    /// The paragraphs and what is selected of each. One character more than there are stands for the
    /// end of the paragraph.
    pub paras: Vec<(Arc<Para>, Range<usize>)>,
    /// The cells that are selected as a whole, without those in a table inside of them.
    pub cells: Vec<Arc<Group>>,
}

impl Snapshot {
    /// What a selection takes. `None` when that is nothing.
    pub fn reach(&self, s: Selection) -> Option<Reach> {
        let (from, to) = self.ordered(s).filter(|(a, z)| a != z)?;
        if from.para == to.para {
            return Some(Reach::Text(from, to));
        }
        let story = self.stories.iter().find(|s| s.para(from.para).is_some())?;
        let (a, z) = (cells_around(&story.blocks, from.para)?, cells_around(&story.blocks, to.para)?);
        let same = shared(&a, &z);
        Some(match (a.get(same), z.get(same)) {
            (Some(a), Some(z)) if a.table.id == z.table.id => {
                let grid = Grid::of(a.table);
                let all = grid.place(a.cell.id)?.with(&grid.place(z.cell.id)?);
                Reach::Cells(CellRange { table: a.table.id, rows: all.rows, columns: all.columns })
            }
            (a, z) => {
                let first = a.and_then(|a| Some(Pos { para: a.row.paras().first()?.id, at: 0 }));
                let last = z.and_then(|z| z.row.paras().last().map(|p| Pos { para: p.id, at: p.len() + 1 }));
                Reach::Text(first.unwrap_or(from), last.unwrap_or(to))
            }
        })
    }

    /// The table with this id.
    pub fn table(&self, id: NodeId) -> Option<&Arc<Group>> {
        fn find(blocks: &[Block], id: NodeId) -> Option<&Arc<Group>> {
            blocks.iter().find_map(|b| match b {
                Block::Group(g) if g.id == id => Some(g),
                Block::Group(g) => find(&g.kids, id),
                _ => None,
            })
        }
        self.stories.iter().find_map(|s| find(&s.blocks, id))
    }

    /// The cells that a selection takes, when it stays in one table, or the one that it is in.
    pub fn cells(&self, s: Selection) -> Option<CellRange> {
        if let Some(Reach::Cells(range)) = self.reach(s) {
            return Some(range);
        }
        let story = self.stories.iter().find(|st| st.para(s.head.para).is_some())?;
        let (a, z) = (cells_around(&story.blocks, s.anchor.para)?, cells_around(&story.blocks, s.head.para)?);
        if a.len().max(z.len()) > shared(&a, &z) {
            return None;
        }
        let inside = z.last()?;
        let own = Grid::of(inside.table).place(inside.cell.id)?;
        Some(CellRange { table: inside.table.id, rows: own.rows, columns: own.columns })
    }

    /// Everything that is selected.
    pub fn chosen(&self, s: Selection) -> Chosen {
        let mut out = Chosen::default();
        match self.reach(s) {
            None => {}
            Some(Reach::Cells(range)) => {
                let Some(table) = self.table(range.table) else { return out };
                for (_, c) in Grid::of(table).cells(&range) {
                    out.cells.push(c.group.clone());
                    // What a merged cell goes on with does not show.
                    if c.merge != Merge::Continue {
                        let all = c.group.paras().into_iter().map(|p| (p.clone(), 0..p.len() + 1));
                        out.paras.extend(all);
                    }
                }
            }
            Some(Reach::Text(from, to)) => {
                if let Some(story) = self.stories.iter().find(|s| s.para(from.para).is_some()) {
                    choose(&story.blocks, from, to, &mut Walk::Before, &mut out);
                }
            }
        }
        out
    }
}

#[derive(PartialEq)]
enum Walk {
    Before,
    Inside,
    After,
}

/// Takes what is between two places, and says whether all of `blocks` is.
fn choose(blocks: &[Block], from: Pos, to: Pos, walk: &mut Walk, out: &mut Chosen) -> bool {
    let mut whole = true;
    for b in blocks {
        match b {
            Block::Para(p) => {
                let start = if p.id == from.para { from.at } else { 0 };
                let end = if p.id == to.para { to.at } else { p.len() + 1 };
                if p.id == from.para {
                    *walk = Walk::Inside;
                }
                let inside = *walk == Walk::Inside;
                if inside && start < end {
                    out.paras.push((p.clone(), start..end));
                }
                whole &= inside && start == 0 && end > p.len();
                if p.id == to.para {
                    *walk = Walk::After;
                }
            }
            Block::Group(g) => {
                let cells = out.cells.len();
                let all = choose(&g.kids, from, to, walk, out);
                if all && g.kind == GroupKind::Cell {
                    out.cells.truncate(cells);
                    out.cells.push(g.clone());
                }
                whole &= all;
            }
            _ => {}
        }
        if *walk == Walk::After {
            // What comes later is not in it, unless this was the last.
            return whole && blocks.last().is_some_and(|l| l.id() == b.id());
        }
    }
    whole
}

impl Editor<'_> {
    /// Deletes what a selection takes and returns where it was. Cells stay and lose what is in them,
    /// but rows go when text beside their table goes with them.
    pub fn delete_chosen(&mut self, s: Selection) -> Result<Pos> {
        let snap = self.snapshot().clone();
        let (from, to) = match snap.reach(s) {
            None => return Ok(s.head),
            Some(Reach::Text(from, to)) => (from, to),
            Some(Reach::Cells(range)) => {
                let table = snap.table(range.table).ok_or_else(gone)?;
                let grid = Grid::of(table);
                let mut first = None;
                for (_, c) in grid.cells(&range).filter(|(_, c)| c.merge != Merge::Continue) {
                    let at = self.empty_cell(c.group)?;
                    first = first.or(at);
                }
                return Ok(first.unwrap_or(s.head));
            }
        };
        let story = snap.stories.iter().find(|s| s.para(from.para).is_some()).ok_or_else(gone)?;
        let around = |id| cells_around(&story.blocks, id).ok_or_else(gone);
        let (a, z) = (around(from.para)?, around(to.para)?);
        let depth = shared(&a, &z);
        let (a, z) = (a.get(depth), z.get(depth));
        if a.is_none() && z.is_none() {
            return self.delete(from, to);
        }
        // Two tables without a paragraph between them would be one.
        let between = match (a, z) {
            (Some(a), Some(_)) => self.insert_xml(a.table.id, true, "<w:p/>")?.first().copied(),
            _ => None,
        };
        let first = a.and_then(|a| a.table.paras().last().map(|p| p.id)).unwrap_or(from.para);
        let last = z.and_then(|z| z.table.paras().first().map(|p| p.id)).unwrap_or(to.para);
        let mut at = between.map(|para| Pos { para, at: 0 });
        if a.is_none() {
            at = Some(Pos { at: self.delete_in(from.para, from.at..usize::MAX)?, ..from });
        }
        let loose = self.sweep(&story.blocks, first, last)?;
        if z.is_none() {
            let after = self.para(to.para)?.len().saturating_sub(to.at);
            self.delete_in(to.para, 0..to.at)?;
            self.insert_items(Pos { at: 0, ..to }, &loose)?;
            let left = self.para(to.para)?.len() - after;
            at = at.or(Some(Pos { at: self.delete_in(to.para, 0..left)?, ..to }));
        } else if a.is_none() {
            self.put_loose(from.para, &loose)?;
            self.delete_in(from.para, from.at..usize::MAX)?;
        } else if let Some(para) = between {
            self.put_loose(para, &loose)?;
        }
        // Rows of the table that it begins in, and of the one that it ends in.
        let row = |i: &Inside| i.table.parts(GroupKind::Row).iter().position(|r| r.id == i.row.id).unwrap_or(0);
        if let Some(a) = a {
            self.drop_rows(a.table, row(a)..usize::MAX)?;
        }
        if let Some(z) = z {
            self.drop_rows(z.table, 0..row(z) + 1)?;
        }
        at.ok_or_else(gone)
    }

    /// Takes everything out of a cell but one paragraph, and returns the place there.
    fn empty_cell(&mut self, cell: &Group) -> Result<Option<Pos>> {
        let own = cell.kids.iter().find_map(|k| if let Block::Para(p) = k { Some(p.id) } else { None });
        let Some(para) = own else {
            // Its text is wrapped in something that stays.
            for p in cell.paras() {
                self.delete_in(p.id, 0..usize::MAX)?;
            }
            return Ok(cell.paras().first().map(|p| Pos { para: p.id, at: 0 }));
        };
        let others: Vec<NodeId> = cell.kids.iter().map(Block::id).filter(|id| *id != para).collect();
        let loose = self.loose_in(&others)?;
        others.iter().try_for_each(|id| self.remove(*id))?;
        self.put_loose(para, &loose)?;
        self.delete_in(para, 0..usize::MAX)?;
        Ok(Some(Pos { para, at: 0 }))
    }
}

fn gone() -> crate::Error {
    crate::Error::Edit("the selection is outside the document".into())
}
