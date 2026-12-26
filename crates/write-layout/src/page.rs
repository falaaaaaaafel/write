//! The result: pages with everything on them in the order it is drawn.
use crate::{
    fonts::Face,
    line::ParaBox,
    object::{Art, Rect},
    section::{Section, Start, Which},
    table::{CellBox, TableBox},
};
use std::{ops::Range, sync::Arc};
use write_doc::{
    Pos,
    format::{Border, Formats, Rgb},
    model::{IdMap, NodeId},
    refs::PageAt,
};

pub struct Layout {
    pub pages: Vec<Arc<Page>>,
    pub sections: Arc<Vec<Section>>,
    pub formats: Arc<Formats>,
    /// The fonts that glyphs refer to.
    pub faces: Vec<Arc<Face>>,
    /// Blocks that could not be placed. Always zero, unless there is a mistake in the layout.
    pub stuck: usize,
    /// Where each paragraph of the text is: page and item.
    pub(crate) index: IdMap<Vec<(usize, usize)>>,
    /// The tables that show, those inside others too.
    tables: IdMap<Arc<TableBox>>,
}

/// The part of a page that a section takes up. It has no height when all of its text is elsewhere, as in
/// frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub section: usize,
    pub rect: Rect,
    /// How the next section begins, if this one ends here.
    pub next: Option<Start>,
}

#[derive(Debug)]
pub struct Page {
    pub size: (f32, f32),
    /// The section whose headers and paper it has.
    pub section: usize,
    /// The number as counted and as shown.
    pub number: i32,
    pub label: String,
    /// The number of its chapter with the sign after it, where that is part of the label.
    pub chapter: Arc<str>,
    /// The space for text, after headers and footers took theirs.
    pub body: Rect,
    pub items: Vec<Placed>,
    /// The areas that sections take up on this page, one after the other.
    pub zones: Vec<Zone>,
    /// Which of the headers and footers of its section it shows.
    pub which: Which,
    /// It is only there to bring the next one to the right side, and has no headers either.
    pub empty: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Body,
    Header,
    Footer,
    /// Footnotes. Endnotes follow the text, and are where it is.
    Note,
    /// Text inside a shape.
    Shape,
    /// The line above footnotes. It is a paragraph, but nobody writes in it on a page.
    Separator,
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub area: Area,
    /// The innermost cell that it is in, or [`NodeId::NONE`] outside of tables.
    pub cell: NodeId,
    /// What is outside of this does not show.
    pub clip: Option<Rect>,
    pub what: What,
}

impl Placed {
    /// Shows only what is inside of an area.
    pub(crate) fn cut(&mut self, to: Rect) {
        let held = |r: Rect| r.x >= to.x - 0.05 && r.right() <= to.right() + 0.05;
        let held = |r: Rect| held(r) && r.y >= to.y - 0.05 && r.bottom() <= to.bottom() + 0.05;
        let fits = match &self.what {
            What::Text { para, lines, x, y } => para.lines[lines.clone()].iter().all(|l| {
                let across = l.pieces.iter().map(|p| (x + p.x, p.width));
                (l.pieces.is_empty() && held(Rect::new(to.x, y + l.top, 0.0, l.height)))
                    || across.map(|(x, w)| Rect::new(x, y + l.top, w, l.height)).all(held)
            }),
            What::Fill { rect, .. } | What::Art { rect, .. } => held(*rect),
            What::Rule { from, to, .. } => {
                held(Rect::new(from.0.min(to.0), from.1.min(to.1), (from.0 - to.0).abs(), (from.1 - to.1).abs()))
            }
            What::Cell(_) => true,
        };
        if !fits {
            self.clip = Some(self.clip.map_or(to, |c| c.common(to)));
        }
    }
}

#[derive(Clone, Debug)]
pub enum What {
    /// Lines of a paragraph. A line's top is `y` plus its own `top`.
    Text {
        para: Arc<ParaBox>,
        lines: Range<usize>,
        x: f32,
        y: f32,
    },
    Fill {
        rect: Rect,
        color: Rgb,
    },
    /// A straight border line between two points, centred on them.
    Rule {
        from: (f32, f32),
        to: (f32, f32),
        border: Border,
    },
    /// An image or a shape. `owner` is the paragraph it belongs to and the character there.
    Art {
        rect: Rect,
        art: Arc<Art>,
        owner: (NodeId, u32),
        anchored: bool,
    },
    /// The place of a cell. There is nothing to draw, and what is in it follows on its own.
    Cell(CellAt),
}

/// A cell on a page, or the part of it that is there.
#[derive(Clone)]
pub struct CellAt {
    pub of: Arc<TableBox>,
    /// The row and the cell in it. Of cells that are merged one below the other, the first counts.
    pub row: usize,
    pub cell: usize,
    pub rect: Rect,
}

impl CellAt {
    pub fn boxed(&self) -> &CellBox {
        &self.of.rows[self.row].cells[self.cell]
    }
    pub fn id(&self) -> NodeId {
        self.boxed().id
    }
}

impl std::fmt::Debug for CellAt {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:?} of {:?} at {:?}", self.id(), self.of.id, self.rect)
    }
}

impl Page {
    /// The cells in these parts of the page. Those of a table inside a cell come after that cell.
    pub fn cells(&self, areas: &[Area]) -> impl DoubleEndedIterator<Item = &CellAt> {
        self.items.iter().filter(|i| areas.contains(&i.area)).filter_map(|i| match &i.what {
            What::Cell(c) => Some(c),
            _ => None,
        })
    }
}

/// Where the caret is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caret {
    pub page: usize,
    pub x: f32,
    pub top: f32,
    pub height: f32,
}

/// A line of text on a page.
#[derive(Clone, Copy, Debug)]
pub struct LineAt {
    pub page: usize,
    pub line: usize,
    /// The left edge and width of the paragraph, which the line may not fill.
    pub x: f32,
    pub width: f32,
    pub top: f32,
    pub height: f32,
}

/// A drawing on a page, with all of its parts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawingAt {
    pub page: usize,
    /// Before it is turned.
    pub rect: Rect,
    /// Clockwise, in degrees.
    pub turn: f32,
    pub anchored: bool,
}

/// Where a paragraph begins on a page: the top left corner and width of its column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Origin {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
}

/// The text closest to a point.
struct Near {
    place: (NodeId, usize, bool),
    cell: NodeId,
    left: f32,
    right: f32,
    above_or_below: bool,
}

/// How far beside a thin drawing, such as a line, a point still counts as being on it.
const SLACK: f32 = 3.0;

impl Layout {
    pub(crate) fn new(
        pages: Vec<Arc<Page>>,
        sections: Arc<Vec<Section>>,
        formats: Arc<Formats>,
        faces: Vec<Arc<Face>>,
        stuck: usize,
    ) -> Self {
        let mut index: IdMap<Vec<(usize, usize)>> = IdMap::default();
        let mut tables = IdMap::default();
        for (n, p) in pages.iter().enumerate() {
            for (i, item) in p.items.iter().enumerate() {
                match &item.what {
                    What::Text { para, .. } => index.entry(para.para.id).or_default().push((n, i)),
                    What::Cell(c) => drop(tables.entry(c.of.id).or_insert_with(|| c.of.clone())),
                    _ => {}
                }
            }
        }
        Layout { pages, sections, formats, faces, stuck, index, tables }
    }

    fn text(&self, (page, item): (usize, usize)) -> (&Arc<ParaBox>, &Range<usize>, f32, f32) {
        match &self.pages[page].items[item].what {
            What::Text { para, lines, x, y } => (para, lines, *x, *y),
            _ => unreachable!("the index only holds text"),
        }
    }

    /// A table as it is laid out, unless it does not show.
    pub fn table(&self, id: NodeId) -> Option<&Arc<TableBox>> {
        self.tables.get(&id)
    }

    /// The part with the header or footer of a page, when it has one.
    pub fn margin(&self, page: usize, footer: bool) -> Option<&str> {
        let page = self.pages.get(page)?;
        let section = &self.sections[page.section];
        let parts = if footer { &section.footers } else { &section.headers };
        parts.get(&page.which).map(String::as_str)
    }

    /// The places of a paragraph in order. What shows several times, such as a header, counts where
    /// it shows on the page `near`, or else where it shows first.
    fn places(&self, id: NodeId, near: usize) -> &[(usize, usize)] {
        let all = self.index.get(&id).map_or(&[][..], |v| v);
        let mut from = 0;
        let mut first = None;
        while from < all.len() {
            // It shows again from where its lines begin anew.
            let start = |i: usize| self.text(all[i]).1.start;
            let to = (from + 1..all.len()).find(|i| start(*i) <= start(i - 1)).unwrap_or(all.len());
            if (all[from].0..=all[to - 1].0).contains(&near) {
                return &all[from..to];
            }
            first.get_or_insert(from..to);
            from = to;
        }
        first.map_or(&[], |r| &all[r])
    }

    /// The first page that shows the paragraph.
    pub fn page_of(&self, id: NodeId) -> Option<usize> {
        self.index.get(&id).and_then(|v| v.first()).map(|(p, _)| *p)
    }

    /// The page that shows a place in the text, and how its number is written there.
    pub fn page_at(&self, pos: Pos) -> Option<PageAt> {
        let n = self.caret(pos.para, pos.at, false, 0)?.page;
        let p = &self.pages[n];
        let format = self.sections[p.section].number_format.clone();
        Some(PageAt { page: n, number: p.number, format, chapter: p.chapter.clone() })
    }

    /// A paragraph as it is laid out, unless it does not show. One that shows more than once can differ,
    /// as a header does with the page number in it: it counts as it is on the page `near`.
    pub fn shown_near(&self, id: NodeId, near: usize) -> Option<&Arc<ParaBox>> {
        self.places(id, near).first().map(|p| self.text(*p).0)
    }

    /// A paragraph as it is laid out where it shows first, unless it does not show.
    pub fn shown(&self, id: NodeId) -> Option<&Arc<ParaBox>> {
        self.index.get(&id)?.first().map(|p| self.text(*p).0)
    }

    /// The kind of place that a paragraph shows in.
    pub fn area_of(&self, id: NodeId) -> Option<Area> {
        let (page, item) = *self.index.get(&id)?.first()?;
        Some(self.pages[page].items[item].area)
    }

    /// The lines of a paragraph in order. One that shows more than once, such as a table heading,
    /// counts where it is on the page `near`.
    pub fn lines(&self, id: NodeId, near: usize) -> Vec<LineAt> {
        let mut out: Vec<LineAt> = Vec::new();
        for place in self.places(id, near) {
            let (para, lines, x, y) = self.text(*place);
            for line in lines.clone() {
                let l = &para.lines[line];
                out.push(LineAt { page: place.0, line, x, width: para.width, top: y + l.top, height: l.height });
            }
        }
        out
    }

    /// Whether the caret has two places on one line at `at`: before that character, and after the last one, which runs
    /// the other way.
    pub fn turns(&self, id: NodeId, at: usize, near: usize) -> bool {
        let place = |end| self.caret(id, at, end, near);
        let apart = |a: Caret, b: Caret| a.page == b.page && a.top == b.top && (a.x - b.x).abs() > 0.05;
        place(false).zip(place(true)).is_some_and(|(a, b)| apart(a, b))
    }

    /// Where the caret before character `at` is. `end` keeps it with the character that comes before that, at the end
    /// of a wrapped line and where text begins to run the other way.
    pub fn caret(&self, id: NodeId, at: usize, end: bool, near: usize) -> Option<Caret> {
        let at = at as u32;
        let places = self.places(id, near);
        let mut found = None;
        for place in places {
            let (para, lines, ..) = self.text(*place);
            let line = para.line_of(at, end);
            if lines.contains(&line) {
                found = Some((*place, line));
                break;
            }
        }
        let ((page, item), line) = found.or_else(|| {
            let last = places.last()?;
            Some((*last, self.text(*last).1.end.checked_sub(1)?))
        })?;
        let (para, _, x, y) = self.text((page, item));
        let l = &para.lines[line];
        // As tall as the letters there and not as the line, which may hold an image.
        let look = para
            .shaped
            .clusters
            .iter()
            .skip(para.shaped.label)
            .take_while(|c| c.at < at.max(1))
            .last()
            .map_or(&para.shaped.mark, |c| &para.shaped.looks[usize::from(c.look)]);
        let base = y + l.top + l.base;
        Some(Caret { page, x: x + para.caret_x(line, at, end), top: base - look.up, height: look.up + look.down })
    }

    /// The place in the text closest to a point on a page: in the cell that the point is in or beside,
    /// or else in what is nearest. `areas` lists the parts of the page to consider.
    pub fn hit(&self, page: usize, x: f32, y: f32, areas: &[Area]) -> Option<(NodeId, usize, bool)> {
        let on = self.pages.get(page)?;
        let cells = || on.cells(areas);
        if let Some(c) = cells().rfind(|c| c.rect.contains(x, y)) {
            let place = self.nearest(on, x, y, |i| i.cell == c.id());
            // Its own text can be on another page than a table in it.
            let inside = |o: &Rect| c.rect.contains(o.middle().0, o.middle().1);
            let inner = |i: &Placed| cells().any(|o| o.id() == i.cell && inside(&o.rect));
            let place = place.map(|n| n.place).or_else(|| self.end_before(page, c.id()));
            return place.or_else(|| Some(self.nearest(on, x, y, inner)?.place));
        }
        let all = self.nearest(on, x, y, |i| areas.contains(&i.area))?;
        // Beside a row, the text above and below the table is closer but not what is meant.
        let aside = |c: &CellAt| (c.rect.x - x).max(x - c.rect.right());
        let row = cells()
            .filter(|c| y >= c.rect.y && y < c.rect.bottom() && c.rect.x < all.right && c.rect.right() > all.left);
        let beside =
            row.min_by(|a, b| aside(a).total_cmp(&aside(b))).filter(|_| all.cell == NodeId::NONE && all.above_or_below);
        let place = beside.and_then(|c| self.nearest(on, x, y, |i| i.cell == c.id()));
        Some(place.unwrap_or(all).place)
    }

    /// The place closest to a point in the text that `of` allows.
    fn nearest(&self, on: &Page, x: f32, y: f32, of: impl Fn(&Placed) -> bool) -> Option<Near> {
        let mut best: Option<(f32, Near)> = None;
        for item in on.items.iter().filter(|i| of(i)) {
            let What::Text { para, lines, x: px, y: py } = &item.what else { continue };
            for n in lines.clone() {
                let l = &para.lines[n];
                let (top, bottom) = (py + l.top, py + l.top + l.height);
                let dy = if y < top { top - y } else { (y - bottom).max(0.0) };
                let (left, right) = (*px, px + para.width);
                let dx = if x < left { left - x } else { (x - right).max(0.0) };
                // Side by side columns: being in the right one matters more than the right height.
                let d = dy + dx * 4.0;
                if best.as_ref().is_none_or(|(b, _)| d < *b) {
                    let (at, end) = para.hit(n, x - px);
                    let place = (para.para.id, at as usize, end);
                    best = Some((d, Near { place, cell: item.cell, left, right, above_or_below: dy > 0.0 }));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The end of the text that a cell had when it went on without any on a page.
    fn end_before(&self, page: usize, cell: NodeId) -> Option<(NodeId, usize, bool)> {
        self.pages[..page].iter().rev().find_map(|p| {
            p.items.iter().rev().filter(|i| i.cell == cell).find_map(|i| match &i.what {
                What::Text { para, .. } => Some((para.para.id, para.para.len(), false)),
                _ => None,
            })
        })
    }

    /// Where a paragraph begins. One that shows more than once counts where it is on the page `near`.
    pub fn origin(&self, id: NodeId, near: usize) -> Option<Origin> {
        let place = *self.places(id, near).first()?;
        let (para, _, x, y) = self.text(place);
        Some(Origin { page: place.0, x, y, width: para.width })
    }

    /// Where the drawing at character `at` of a paragraph shows. One that shows more than once, such
    /// as in a header, counts where it is on the page `near`. One that leaves no room on its page can have
    /// its paragraph on the next.
    pub fn drawing(&self, id: NodeId, at: usize, near: usize) -> Option<DrawingAt> {
        let on = |page: usize| -> Option<DrawingAt> {
            let mut found: Option<DrawingAt> = None;
            for item in &self.pages.get(page)?.items {
                let What::Art { rect, art, owner, anchored } = &item.what else { continue };
                if *owner != (id, at as u32) {
                    continue;
                }
                found = Some(match found {
                    // The parts of a group are drawn one by one.
                    Some(f) => DrawingAt { rect: f.rect.around(rect), turn: 0.0, ..f },
                    None => DrawingAt { page, rect: *rect, turn: art.turn(), anchored: *anchored },
                });
            }
            found
        };
        let mut pages = self.index.get(&id)?.iter().map(|p| p.0);
        let before = pages.clone().next().and_then(|p| p.checked_sub(1));
        on(near).or_else(|| pages.find_map(on)).or_else(|| on(before?))
    }

    /// The drawing at a point on a page: its paragraph and the character there. One behind the text
    /// counts only where there is no text.
    pub fn drawing_under(&self, page: usize, x: f32, y: f32, areas: &[Area]) -> Option<(NodeId, usize)> {
        let items = &self.pages.get(page)?.items;
        let on_text = |item: &Placed| match &item.what {
            What::Text { para, lines, x: px, y: py } => lines.clone().any(|n| {
                let l = &para.lines[n];
                y >= py + l.top
                    && y < py + l.top + l.height
                    && para.spans(n, &l.chars).iter().any(|(a, z)| x >= px + a && x < px + z)
            }),
            _ => false,
        };
        for item in items.iter().rev().filter(|i| areas.contains(&i.area)) {
            match &item.what {
                What::Art { rect, art, owner, .. } => {
                    let (x, y) = rect.turned_back(art.turn(), x, y);
                    let (sx, sy) = ((SLACK - rect.w / 2.0).max(0.0), (SLACK - rect.h / 2.0).max(0.0));
                    if Rect::new(rect.x - sx, rect.y - sy, rect.w + 2.0 * sx, rect.h + 2.0 * sy).contains(x, y) {
                        return Some((owner.0, owner.1 as usize));
                    }
                }
                _ if on_text(item) => return None,
                _ => {}
            }
        }
        None
    }

    /// Rectangles that cover characters `range` of a paragraph, by page.
    pub fn cover(&self, id: NodeId, range: Range<usize>) -> Vec<(usize, Rect)> {
        let range = range.start as u32..range.end as u32;
        let mut out = Vec::new();
        for place in self.index.get(&id).into_iter().flatten() {
            let (para, lines, x, y) = self.text(*place);
            for n in lines.clone() {
                let l = &para.lines[n];
                for (a, z) in para.spans(n, &range) {
                    out.push((place.0, Rect::new(x + a, y + l.top, z - a, l.height)));
                }
            }
        }
        out
    }
}
