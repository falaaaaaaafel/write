//! Fills pages with the text: columns, page breaks, floating objects, footnotes and headers.
mod margin;

use crate::{
    chapters::Chapters,
    cut::Cut,
    engine::{Engine, Scene, Setting},
    line::{Line, ParaBox, break_lines},
    object::{Along, Anchor, Art, Drawing, From, Full, How, Outline, Place, Rect, Shape, Side, Wrap},
    page::{Area, CellAt, Layout, Page, Placed, What, Zone},
    past::{Common, Done, Made, Past, Start},
    running::{Reached, Running, Told},
    section::{Section, Start as Begin, sections},
    shape::{Force, Kind, NoteRef, Object, PageValues},
    stack::{
        Filled, Joint, LOST, ParaPart, Part, Stack, before, below, frame_space, notes_on, own_space, space_between,
    },
    table::{TableBox, stronger},
};
use std::{collections::HashMap, ops::Range, sync::Arc};
use write_doc::{
    Snapshot, Which,
    format::{Border, Edges, LineStyle, Merge, ParaFormat, Rgb, TableFloat, VAlign},
    model::{Block, GroupKind, NodeId, Para},
};

/// A block of the running text. Endnotes follow the body as if they were part of it.
#[derive(Clone)]
pub(crate) struct Item {
    pub block: Block,
    pub part: Arc<str>,
    pub own_mark: Option<Arc<str>>,
}

/// Why the current column is still empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fresh {
    No,
    /// The column before was full.
    Overflow,
    /// The text asked for a new page or column.
    Break,
    /// A section or the document starts.
    Section,
}

/// Space that text must keep out of.
#[derive(Clone, Debug, PartialEq)]
struct Hole {
    rect: Rect,
    wrap: Wrap,
    owner: (NodeId, usize),
}

#[derive(Clone)]
pub(crate) struct Draft {
    section: usize,
    /// Whether the section starts on this page.
    first: bool,
    number: i32,
    /// What headers and footers leave for the text, with the first of the holes.
    body: Rect,
    /// How many of the holes come from the header and the footer.
    given: usize,
    back: Vec<(i64, Placed)>,
    main: Vec<Placed>,
    front: Vec<(i64, Placed)>,
    holes: Vec<Hole>,
    /// Footnotes on this page, with the atoms of each that are here.
    notes: Vec<(Arc<Stack>, Range<usize>)>,
    notes_height: f32,
    /// Continues a note from the page before.
    continued: bool,
    /// Lower end of the columns while they are being made equally long.
    limit: Option<f32>,
    zones: Vec<Zone>,
    /// Stands between two sections and shows nothing at all.
    empty: bool,
}

#[derive(Clone)]
pub(crate) struct State {
    pub item: usize,
    /// The rest of a paragraph that did not fit, from this line on.
    cut: Option<(Arc<ParaBox>, usize)>,
    row: usize,
    /// How much of each cell in the row is already on an earlier page.
    cuts: Option<Vec<Cut>>,
    /// The cells of that table that began on a page before and are not done.
    merged: Vec<Merged>,
    section: usize,
    column: usize,
    /// The column that the section begins in on this page.
    first_column: usize,
    /// The section that the columns are from. One that begins in the next column keeps those of the page (SC-05).
    columned: usize,
    /// Where the next line goes.
    y: f32,
    /// Top of the columns, and the lowest point that any of them reaches.
    top: f32,
    low: f32,
    /// The same with the space after the last paragraph of each column. A section that begins on the same
    /// page goes below that (SC-10).
    foot: f32,
    fresh: Fresh,
    prev: Option<Arc<ParaFormat>>,
    /// The paragraph before only ends a section. It has no room of its own, but its space after comes off
    /// the space before the next one (SP-09).
    ended: bool,
    page: Draft,
    carry: Vec<(Arc<Stack>, usize)>,
    /// Up to this item, paragraphs that stay together have been seen to.
    chained: usize,
    /// Up to this item, they are more than a page, and each of them only stays with the next one (PG-05).
    paired: usize,
    /// Of those, one that goes on after the page, with the number of its lines that are on it.
    split: Option<(usize, usize)>,
    /// Where a section of this page begins to count its pages, and how far down the page it begins.
    counts: Option<(i32, f32)>,
    /// The section has a column break on this page, so its columns are not evened out here (SC-03).
    broken: bool,
}

impl Draft {
    /// Whether no text and no pictures are on it.
    fn is_empty(&self) -> bool {
        self.main.is_empty() && self.back.is_empty() && self.front.is_empty()
    }
}

impl State {
    /// The space after the paragraph above, where something else than a paragraph comes next.
    fn after(&self) -> f32 {
        let counts = self.fresh == Fresh::No && !self.ended;
        self.prev.as_ref().filter(|_| counts).map_or(0.0, |p| p.after)
    }

    /// Whether nothing is on this page yet.
    fn blank(&self) -> bool {
        let p = &self.page;
        self.fresh != Fresh::No && p.is_empty() && p.zones.iter().all(|z| z.rect.h <= 0.0)
    }

    /// Whether two pages will be the same, given the same text from here on. That of `now` has
    /// moved by `shift` items.
    pub fn begins_like(&self, now: &State, shift: isize) -> bool {
        let moved = |n: usize| n as isize + shift;
        let same_cut = match (&self.cut, &now.cut) {
            (None, None) => true,
            (Some((a, n)), Some((b, m))) => Arc::ptr_eq(a, b) && n == m,
            _ => false,
        };
        let prev = match (&self.prev, &now.prev) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
            (a, b) => a.is_none() && b.is_none(),
        };
        // Notes that go on from the page before are not worth comparing.
        let plain = |s: &State| s.carry.is_empty() && s.page.notes.is_empty() && s.page.limit.is_none();
        let (p, q) = (&self.page, &now.page);
        moved(self.item) == now.item as isize
            && same_cut
            && prev
            && plain(self)
            && plain(now)
            && self.row == now.row
            && self.cuts == now.cuts
            && self.merged == now.merged
            && (self.section, self.column, self.first_column) == (now.section, now.column, now.first_column)
            && self.columned == now.columned
            && (self.y, self.top, self.low, self.foot) == (now.y, now.top, now.low, now.foot)
            && self.ended == now.ended
            && self.fresh == now.fresh
            && moved(self.chained.max(self.item)) == now.chained.max(now.item) as isize
            && moved(self.paired.max(self.item)) == now.paired.max(now.item) as isize
            && self.counts == now.counts
            && self.broken == now.broken
            && (p.section, p.first, p.number, p.body) == (q.section, q.first, q.number, q.body)
            && p.holes == q.holes
    }
}

struct Flow<'a> {
    e: &'a mut Engine,
    scene: Arc<Scene>,
    items: Vec<Item>,
    sections: Arc<Vec<Section>>,
    /// The sections as they are on even pages.
    even: Arc<Vec<Section>>,
    s: State,
    done: Vec<Done>,
    /// How each page began, except where that is in the middle of a table.
    starts: Vec<Start>,
    /// Nothing so far depends on items from this one on.
    seen: usize,
    /// Only trying out how long columns have to be.
    trial: bool,
    past: Option<(Past, Common)>,
    /// The state when the current page began, to start it again.
    page_start: Option<(State, usize)>,
    /// The state when the current section began on this page.
    columns_start: Option<(State, usize)>,
    /// Objects found late on this page that change what comes before them, with the items that they hang from.
    known: Vec<(usize, Hole)>,
    /// An item that has to go in the next column.
    waits: Option<usize>,
    /// Room at the bottom of this page for notes that were found when other columns were already full.
    reserved: f32,
    /// Whether that was only now, so that the page has to be started again.
    crowded: bool,
    retries: usize,
    /// What headers and footers leave for the text, where that is the same on every page: by section,
    /// for even pages or not, and by kind.
    rooms: HashMap<(usize, bool, Which), (Rect, Vec<Hole>)>,
    chapters: Arc<Chapters>,
    /// The chapter that the page is in, while headers and footers are added to it.
    chapter: Option<Arc<str>>,
    running: Running,
    /// What headers and footers tell about the text of the page, while they are added to it.
    told: Option<Told>,
    /// The number of pages in the document and in the section, as far as it is known.
    pages: i32,
    section_pages: i32,
    /// Whether the text shows the number of pages.
    counts_pages: bool,
    stuck: usize,
}

/// Lays out a whole document.
pub fn layout(e: &mut Engine, snap: &Arc<Snapshot>) -> Layout {
    let scene = e.start(snap);
    let mut items: Vec<Item> = Vec::new();
    let part: Arc<str> = snap.body().part.as_str().into();
    let mut secs = sections(snap, &scene.formats);
    for sec in &mut secs {
        let start = items.len();
        for b in &snap.body().blocks[sec.blocks.clone()] {
            flatten(b, &part, None, &mut items);
        }
        sec.items = start..items.len();
    }
    if !scene.endnotes.is_empty() {
        if let Some((g, part)) = &scene.separators[1] {
            g.kids.iter().for_each(|b| flatten(b, part, None, &mut items));
        }
        for n in &scene.endnotes {
            let Some((g, part)) = scene.notes.get(n) else { continue };
            let mark: Option<Arc<str>> = scene.marks.get(n).map(|m| m.as_str().into());
            g.kids.iter().for_each(|b| flatten(b, part, mark.as_ref(), &mut items));
        }
    }
    secs.last_mut().expect("there is always one").items.end = items.len();
    let secs = Arc::new(secs);
    let chapters = Arc::new(Chapters::new(&scene, &items, &secs));

    let mut past = e.past.take();
    let mut pages = past.as_ref().map_or(1, |p| p.done.len()).max(1) as i32;
    for attempt in 0..3 {
        let known = past.take().and_then(|p| p.common(&scene, &items, &secs, &chapters).map(|c| (p, c)));
        let text = std::mem::take(&mut items);
        let mut f = Flow::new(e, scene.clone(), text, secs.clone(), chapters.clone(), pages, known);
        f.see_margins();
        f.run_all();
        let n = f.done.len() as i32;
        if n != pages && f.counts_pages && attempt < 2 {
            pages = n;
            items = f.items;
            continue;
        }
        f.running = Running::new(&scene, &secs);
        let out = f.finish();
        let stuck = f.stuck;
        let past = Past {
            scene: scene.clone(),
            items: f.items,
            sections: secs.clone(),
            chapters: chapters.clone(),
            starts: f.starts,
            done: f.done,
            stuck,
            pages,
            counts_pages: f.counts_pages,
        };
        e.finish(past);
        let faces = e.fonts.used().to_vec();
        return Layout::new(out, secs, scene.formats.clone(), faces, stuck);
    }
    unreachable!("the last attempt returns")
}

/// How the pages of a section show the number of their chapter.
fn shown_chapter(s: &Section, number: Option<&Arc<str>>) -> Arc<str> {
    match (s.chapter, number) {
        (Some(c), Some(n)) if !n.is_empty() => format!("{n}{}", c.sign).into(),
        _ => "".into(),
    }
}

fn flatten(b: &Block, part: &Arc<str>, mark: Option<&Arc<str>>, out: &mut Vec<Item>) {
    match b {
        Block::Group(g) if g.kind != GroupKind::Table => g.kids.iter().for_each(|k| flatten(k, part, mark, out)),
        Block::Para(_) | Block::Group(_) => {
            out.push(Item { block: b.clone(), part: part.clone(), own_mark: mark.cloned() });
        }
        Block::Raw(_) | Block::Section(_) => {}
    }
}

impl<'a> Flow<'a> {
    fn new(
        e: &'a mut Engine,
        scene: Arc<Scene>,
        items: Vec<Item>,
        sections: Arc<Vec<Section>>,
        chapters: Arc<Chapters>,
        pages: i32,
        past: Option<(Past, Common)>,
    ) -> Self {
        let even = match scene.formats.mirrored {
            true => Arc::new(sections.iter().map(Section::mirrored).collect()),
            false => sections.clone(),
        };
        let blank = Draft {
            section: 0,
            first: true,
            number: sections[0].number_start.unwrap_or(1),
            body: sections[0].body(),
            given: 0,
            back: vec![],
            main: vec![],
            front: vec![],
            holes: vec![],
            notes: vec![],
            notes_height: 0.0,
            continued: false,
            limit: None,
            empty: false,
            zones: vec![],
        };
        let s = State {
            item: 0,
            cut: None,
            row: 0,
            cuts: None,
            merged: vec![],
            section: 0,
            column: 0,
            first_column: 0,
            columned: 0,
            y: 0.0,
            top: 0.0,
            low: 0.0,
            foot: 0.0,
            ended: false,
            fresh: Fresh::Section,
            prev: None,
            page: blank,
            carry: vec![],
            chained: 0,
            paired: 0,
            split: None,
            counts: None,
            broken: false,
        };
        Flow {
            e,
            scene,
            items,
            sections,
            even,
            s,
            done: vec![],
            starts: vec![],
            seen: 0,
            trial: false,
            past,
            page_start: None,
            columns_start: None,
            known: vec![],
            waits: None,
            reserved: 0.0,
            crowded: false,
            retries: 0,
            rooms: HashMap::new(),
            pages,
            section_pages: pages,
            chapters,
            chapter: None,
            running: Running::default(),
            told: None,
            counts_pages: false,
            stuck: 0,
        }
    }

    fn run_all(&mut self) {
        if let Some((past, common)) = &self.past
            && common.head == self.items.len()
            && common.shift == 0
        {
            (self.done, self.starts, self.stuck) = (past.done.clone(), past.starts.clone(), past.stuck);
            self.counts_pages = past.counts_pages;
            return;
        }
        if !self.resume() {
            let number = self.s.page.number;
            self.start_page(number, true, Fresh::Section);
        }
        self.columns_start = Some((self.s.clone(), self.done.len()));
        let first = self.s.section;
        for n in first..self.sections.len() {
            if n > first {
                self.enter(n);
            }
            let end = self.sections[n].items.end;
            if self.run(end) {
                return;
            }
        }
        // A last section with columns is not evened out: Word fills it column by column.
        self.end_page(None);
        while !self.s.carry.is_empty() {
            let n = self.s.page.number.saturating_add(1);
            self.start_page(n, false, Fresh::Overflow);
            self.end_page(None);
        }
    }

    /// Takes over the pages that nothing changed on or before.
    fn resume(&mut self) -> bool {
        let Some((past, common)) = &self.past else { return false };
        let Some(n) = past.resume(common) else { return false };
        let start = &past.starts[n];
        self.s = start.state.clone();
        (self.seen, self.stuck) = (start.seen, start.stuck);
        self.done = past.done[..start.page].to_vec();
        self.starts = past.starts[..n].to_vec();
        self.page_start = Some((self.s.clone(), start.page));
        self.counts_pages = past.counts_pages;
        true
    }

    /// Remembers how a page begins. Returns whether all the rest is the same as last time and was
    /// taken over.
    fn page_begins(&mut self) -> bool {
        let page = self.done.len();
        if self.trial || self.starts.last().is_some_and(|s| s.page == page) || !self.s.blank() {
            return false;
        }
        if let Some((past, common)) = &self.past
            && let Some(n) = past.same_start(&self.s, common)
        {
            let start = &past.starts[n];
            let stuck = self.stuck;
            self.starts.extend(past.starts[n..].iter().map(|s| {
                let mut s = s.clone();
                let moved = |n: usize| n.saturating_add_signed(common.shift);
                s.page = s.page - start.page + page;
                s.stuck = s.stuck - start.stuck + stuck;
                s.seen = moved(s.seen).max(self.seen);
                let State { item, chained, paired, .. } = &mut s.state;
                (*item, *chained, *paired) = (moved(*item), moved(*chained), moved(*paired));
                s
            }));
            self.stuck += past.stuck - start.stuck;
            self.done.extend_from_slice(&past.done[start.page..]);
            self.counts_pages |= past.counts_pages;
            return true;
        }
        self.starts.push(Start { page, state: self.s.clone(), seen: self.seen, stuck: self.stuck });
        false
    }

    /// Fills pages up to item `end`. Returns whether everything after that is done as well.
    fn run(&mut self, end: usize) -> bool {
        let place = |s: &State| {
            (s.item, s.cut.as_ref().map(|(b, l)| b.lines[*l].from), s.row, s.cuts.clone(), s.merged.clone())
        };
        let (mut last, mut tries) = (place(&self.s), 0);
        while self.crowded_out() || self.s.item < end {
            if self.page_begins() {
                return true;
            }
            // Every block must get somewhere within a few pages. One that does not would fill pages
            // without end, so it is left out.
            let now = place(&self.s);
            (last, tries) = if now == last { (last, tries + 1) } else { (now, 0) };
            if tries > 40 {
                self.stuck += 1;
                self.s.item += 1;
                (self.s.cut, self.s.row, self.s.cuts) = (None, 0, None);
                self.s.merged.clear();
                continue;
            }
            if self.waits == Some(self.s.item) && self.s.fresh == Fresh::No {
                self.next_column(Fresh::Overflow);
                continue;
            }
            let item = self.items[self.s.item].clone();
            self.seen = self.seen.max(self.s.item + 2);
            self.e.paged = false;
            match &item.block {
                Block::Para(p) => {
                    if let Some(frame) = frame_of(p) {
                        self.frame(&item, &frame);
                    } else {
                        self.para(&item, p);
                    }
                }
                Block::Group(g) => {
                    let formats = self.scene.formats.clone();
                    if formats.table(g).float.is_some() {
                        self.float_table(&item, g);
                    } else {
                        self.table(&item, g);
                    }
                }
                _ => self.s.item += 1,
            }
            self.counts_pages |= self.e.paged;
        }
        false
    }

    // --- Pages, columns and sections ----------------------------------------------------------

    fn section(&self) -> &Section {
        self.side(self.s.section, self.s.page.number)
    }

    /// The section that the columns are from.
    fn columns(&self) -> &Section {
        self.side(self.s.columned, self.s.page.number)
    }

    /// A section as it is on the page with this number.
    fn side(&self, section: usize, number: i32) -> &Section {
        if number % 2 == 0 { &self.even[section] } else { &self.sections[section] }
    }

    fn values(&self) -> PageValues {
        self.values_in(self.s.section, self.s.page.number)
    }

    fn values_in(&self, section: usize, page: i32) -> PageValues {
        let s = &self.sections[section];
        let chapter = self.chapter.clone().unwrap_or_else(|| {
            let number = s.chapter.and_then(|c| self.chapters.at(c.level, self.s.item));
            shown_chapter(s, number)
        });
        PageValues {
            page,
            format: s.number_format.clone(),
            chapter,
            pages: self.pages,
            section_pages: self.section_pages,
            section: section as i32 + 1,
            told: self.told.clone(),
        }
    }

    fn column(&self) -> (f32, f32) {
        let s = self.columns();
        s.column(self.s.column.min(s.columns.len() - 1))
    }

    /// The lowest point that text may reach.
    fn bottom(&self) -> f32 {
        let p = &self.s.page;
        let b = p.body.bottom() - p.notes_height.max(self.reserved);
        p.limit.map_or(b, |l| l.min(b))
    }

    fn setting<'s>(&self, item: &'s Item, values: &'s PageValues) -> Setting<'s> {
        Setting {
            part: &item.part,
            cell: None,
            own_mark: item.own_mark.as_deref(),
            values,
            ink: None,
            grid: self.section().grid,
            modern: self.scene.formats.mode >= 15,
        }
    }

    fn start_page(&mut self, number: i32, first: bool, fresh: Fresh) {
        self.s.fresh = fresh;
        let section = self.s.section;
        let (body, holes) = self.margins_leave(section, first, number);
        self.s.page = Draft {
            section,
            first,
            number,
            body,
            given: holes.len(),
            back: vec![],
            main: vec![],
            front: vec![],
            holes,
            notes: vec![],
            notes_height: 0.0,
            continued: false,
            limit: None,
            zones: vec![],
            empty: false,
        };
        (self.s.column, self.s.first_column, self.s.columned) = (0, 0, section);
        self.s.broken = false;
        (self.s.y, self.s.top, self.s.low, self.s.foot) = (body.y, body.y, body.y, body.y);
        self.carried_notes();
        self.known.clear();
        self.waits = None;
        (self.reserved, self.crowded) = (0.0, false);
        self.retries = 0;
        self.page_start = Some((self.s.clone(), self.done.len()));
    }

    /// When headers and footers have changed, only they are made anew on pages where they leave the
    /// text the same place as before. If they do not, all pages are.
    fn see_margins(&mut self) {
        let Some((mut past, common)) = self.past.take() else { return };
        let changed = past.margins(&self.scene, &self.sections);
        if !changed.is_empty() {
            for d in &mut past.done {
                let p = d.draft.clone();
                let s = &self.sections[p.section];
                let which = s.which(p.first, p.number, &self.scene.formats);
                if ![s.headers.get(&which), s.footers.get(&which)].into_iter().flatten().any(|m| changed.contains(m)) {
                    continue;
                }
                let (body, holes) = self.margins_leave(p.section, p.first, p.number);
                if body != p.body || holes != p.holes[..p.given] {
                    return;
                }
                d.made = None;
            }
        }
        self.past = Some((past, common));
    }

    /// The area for text on a page, and what in it is taken by objects of the header and the footer.
    fn margins_leave(&mut self, section: usize, first: bool, number: i32) -> (Rect, Vec<Hole>) {
        let sec = self.side(section, number);
        let which = sec.which(first, number, &self.scene.formats);
        let key = (section, number % 2 == 0, which);
        if let Some(known) = self.rooms.get(&key) {
            return known.clone();
        }
        let sec = sec.clone();
        let mut body = sec.body();
        // What they tell about the text is known when it has its place on the pages.
        let values = PageValues { told: Some(Told::default()), ..self.values_in(section, number) };
        let mut holes = Vec::new();
        // The numbers in them are filled in later, and do not count as numbers in the text.
        let paged = std::mem::take(&mut self.e.paged);
        if let Some(part) = sec.headers.get(&which)
            && let Some(h) = self.header(part, &sec, &values)
        {
            self.below_header(&h, &sec, &values, &mut body, &mut holes);
        }
        if let Some(part) = sec.footers.get(&which)
            && let Some(f) = self.footer(part, &sec, &values)
        {
            self.above_footer(&f, &sec, &values, &mut body, &mut holes);
        }
        body.h = body.h.max(20.0);
        if !std::mem::replace(&mut self.e.paged, paged) {
            self.rooms.insert(key, (body, holes.clone()));
        }
        (body, holes)
    }

    /// Puts what is left of footnotes from the page before at the bottom of this one.
    fn carried_notes(&mut self) {
        let carry = std::mem::take(&mut self.s.carry);
        for (n, from) in carry {
            let page = &mut self.s.page;
            let head = if page.notes.is_empty() { SEPARATOR } else { 0.0 };
            let room = page.body.h * 0.9 - page.notes_height - head;
            let mut to = n.fit(from, room);
            if to == from {
                if !page.notes.is_empty() {
                    self.s.carry.push((n, from));
                    continue;
                }
                // More than a page that wants to stay together has to be cut anyway.
                to = n.fit_anyway(from, room);
            }
            page.continued = true;
            page.notes_height += head + n.span(from, to);
            if to < n.atoms.len() {
                self.s.carry.push((n.clone(), to));
            }
            page.notes.push((n, from..to));
        }
    }

    /// The part of the page that the section has is done. `next` is how the one after it begins, unless
    /// it goes on.
    fn end_zone(&mut self, next: Option<Begin>) {
        let (s, body) = (self.columns(), self.section().body());
        let (section, first, last) = (self.s.section, self.s.first_column, self.s.column);
        let (top, low) = (self.s.top, self.s.low.max(self.s.y));
        // Other sections have the columns before it, and those after it if the next one begins there.
        let past = if next == Some(Begin::NextColumn) { last + 1 } else { s.columns.len() };
        let (mut from, mut to) = (body.x, body.right());
        if (first, past) != (0, s.columns.len()) {
            let all = (first..past.max(first + 1)).map(|c| s.column(c));
            let edges = all.map(|(x, w)| (x, x + w)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
            (from, to) = edges.unwrap_or((from, to));
        }
        let own_low = if first > 0 && first == last { self.s.y } else { low };
        // One that has nothing but frames and floating tables takes up no room, but it is there.
        if own_low > top || next.is_some() || self.s.page.zones.is_empty() && !self.s.page.is_empty() {
            let rect = Rect::new(from, top, to - from, own_low - top);
            self.s.page.zones.push(Zone { section, rect, next });
        }
        // SC-12: the line between columns with text reaches as far down as the longest one.
        let s = self.columns();
        if s.rule && last > 0 {
            let lines: Vec<f32> = (1..=last)
                .map(|c| {
                    let (x, w) = s.column(c);
                    let gap = s.columns[c - 1].1;
                    if s.bidi { x + w + gap / 2.0 } else { x - gap / 2.0 }
                })
                .collect();
            for x in lines {
                let border = Border { style: Default::default(), width: 0.5, space: 0.0, color: None };
                let what = What::Rule { from: (x, top), to: (x, low), border };
                self.s.page.main.push(BODY.put(what));
            }
        }
    }

    fn end_page(&mut self, next: Option<Begin>) {
        self.end_zone(next);
        let sec = &self.sections[self.s.page.section];
        if sec.valign != VAlign::Top && self.s.page.notes.is_empty() {
            let free = self.s.page.body.bottom() - self.s.low.max(self.s.y);
            let dy = if sec.valign == VAlign::Center { free / 2.0 } else { free };
            if dy > 0.0 {
                self.s.page.main.iter_mut().for_each(|p| shift(p, dy));
                self.s.page.zones.iter_mut().for_each(|z| z.rect.y += dy);
            }
        }
        self.done.push(Done { draft: Arc::new(self.s.page.clone()), made: None });
    }

    /// The text of a column is done, and the space after it counts.
    fn settle(&mut self) {
        if self.s.fresh == Fresh::No
            && !self.s.ended
            && let Some(p) = &self.s.prev
        {
            let page = &self.s.page;
            let y = (self.s.y + below(p, self.format_at(0).as_ref())).min(page.body.bottom() - page.notes_height);
            self.s.foot = self.s.foot.max(y);
        }
    }

    /// HD-05: the number after this page. When a section begins its own count in the middle of a page, that page
    /// counts as its first, but it still shows the number that it had.
    fn next_number(&mut self) -> i32 {
        let end = self.s.low.max(self.s.y);
        let (number, more) = self.s.counts.take().map_or((self.s.page.number, true), |(n, from)| (n, end > from));
        if more { number.saturating_add(1) } else { number }
    }

    /// Goes on in the next column, or on the next page after the last one.
    fn next_column(&mut self, why: Fresh) {
        if why == Fresh::Overflow && self.pushed_off() {
            return;
        }
        if self.s.cut.is_none() {
            self.settle();
        }
        self.s.low = self.s.low.max(self.s.y);
        self.s.split = None;
        if self.s.column + 1 < self.columns().columns.len() {
            self.s.column += 1;
            self.s.y = self.s.top;
            self.s.fresh = why;
        } else {
            self.next_page(why);
        }
    }

    /// FL-21: an object that pushes the paragraph that it hangs from out of the column goes in the next one with it,
    /// and what is above them stays as it was. Returns whether the page was started again for that.
    fn pushed_off(&mut self) -> bool {
        let last = self.known.last().map(|(from, _)| *from);
        let Some(from) = last.filter(|_| !self.trial && self.s.page.limit.is_none()) else { return false };
        let there = self.s.item > from || self.s.item == from && self.s.cut.is_some();
        let Some((start, pages)) = self.page_start.clone().filter(|(s, _)| !there && s.item < from) else {
            return false;
        };
        self.known.retain(|(item, _)| *item != from);
        self.again(start, pages);
        self.waits = Some(from);
        true
    }

    /// Notes stand below all columns. Returns whether the page was started again to make room for them in columns that
    /// were already full.
    fn crowded_out(&mut self) -> bool {
        if !std::mem::take(&mut self.crowded) || self.trial || self.retries >= 6 || self.s.page.limit.is_some() {
            return false;
        }
        let Some((start, pages)) = self.page_start.clone().filter(|(s, _)| s.section == self.s.section) else {
            return false;
        };
        self.retries += 1;
        self.again(start, pages);
        true
    }

    /// Goes back to the start of the page, now that it is known what will be on it.
    fn again(&mut self, start: State, pages: usize) {
        self.done.truncate(pages);
        self.s = start;
        self.s.page.holes.extend(self.known.iter().map(|(_, hole)| hole.clone()));
    }

    fn next_page(&mut self, why: Fresh) {
        if self.crowded_out() || why == Fresh::Overflow && self.pushed_off() {
            return;
        }
        let n = self.next_number();
        self.end_page(None);
        self.s.split = None;
        self.start_page(n, false, why);
        self.columns_start = Some((self.s.clone(), self.done.len()));
    }

    /// Starts section `n`, after the one before it is finished.
    fn enter(&mut self, n: usize) {
        let (old, new) = (self.sections[n - 1].clone(), self.sections[n].clone());
        let mut start = new.start;
        // SC-08
        if start == Begin::Continuous && old.size != new.size {
            start = Begin::NextPage;
        }
        if start == Begin::NextColumn
            && !(self.columns().columns.len() == new.columns.len() && self.s.column + 1 < new.columns.len())
        {
            start = Begin::NextPage;
        }
        match start {
            Begin::Continuous => {
                if old.columns.len() > 1 && !self.s.broken {
                    self.balance(n - 1);
                }
                self.settle();
                let low = self.s.foot.max(self.s.low).max(self.s.y);
                self.end_zone(Some(start));
                self.s.section = n;
                self.s.ended = true;
                (self.s.column, self.s.first_column, self.s.columned) = (0, 0, n);
                (self.s.y, self.s.top, self.s.low, self.s.foot) = (low, low, low, low);
                self.s.page.limit = None;
                if low > self.s.page.body.y + 0.1 && self.bottom() - low < 1.0 {
                    self.next_page(Fresh::Overflow);
                }
                self.s.counts = new.number_start.map(|n| (n, low)).or(self.s.counts.take());
            }
            Begin::NextColumn => {
                self.end_zone(Some(start));
                self.s.section = n;
                self.s.low = self.s.low.max(self.s.y);
                self.s.column += 1;
                self.s.first_column = self.s.column;
                self.s.y = self.s.top;
                self.s.fresh = Fresh::Section;
            }
            Begin::NextPage | Begin::EvenPage | Begin::OddPage => {
                let next = self.s.page.number.saturating_add(1);
                let count = self.next_number();
                let mut number = new.number_start.unwrap_or(count);
                self.end_page(Some(start));
                let odd = number % 2 != 0;
                if (start == Begin::EvenPage && odd) || (start == Begin::OddPage && !odd) {
                    number = number.saturating_add(1);
                }
                // SC-06: an empty page makes up for the wrong side. A new count only has one in documents
                // that are printed on both sides.
                let f = &self.scene.formats;
                let sides = new.number_start.is_none() || f.even_odd || f.mirrored;
                if sides && number % 2 != next % 2 {
                    self.empty_page(next);
                }
                self.s.section = n;
                self.start_page(number, true, Fresh::Section);
            }
        }
        self.s.broken = false;
        self.columns_start = Some((self.s.clone(), self.done.len()));
    }

    /// Has no headers either, but it counts.
    fn empty_page(&mut self, number: i32) {
        let carry = std::mem::take(&mut self.s.carry);
        self.start_page(number, false, Fresh::Section);
        self.s.page.empty = true;
        self.done.push(Done { draft: Arc::new(self.s.page.clone()), made: None });
        self.s.carry = carry;
    }

    /// SC-02: makes the columns of a finished section equally long on its last page.
    fn balance(&mut self, section: usize) {
        let end = self.sections[section].items.end;
        let Some((start, pages)) = self.columns_start.clone() else { return };
        if start.section != section || self.done.len() != pages {
            return;
        }
        // The text would fill this much of all columns, whatever their widths.
        let columns = &self.columns().columns;
        let wide = |to: usize| columns[..to].iter().map(|c| c.0).sum::<f32>();
        let (full, last) = (self.bottom() - self.s.top, self.s.y - self.s.top);
        let used = (wide(self.s.column) * full + columns[self.s.column].0 * last) / wide(columns.len());
        let whole = (self.s.clone(), self.known.clone());
        let (mut low, mut high) = (used * 0.8, full);
        let mut best = None;
        self.trial = true;
        for _ in 0..12 {
            let mid = (low + high) / 2.0;
            self.s = start.clone();
            self.s.page.limit = Some(self.s.top + mid);
            self.run(end);
            let fits = self.done.len() == pages && self.s.page.limit.is_some();
            if fits {
                best = Some(self.s.clone());
                high = mid;
            } else {
                self.done.truncate(pages);
                low = mid;
            }
            if high - low < 0.5 {
                break;
            }
        }
        self.trial = false;
        (self.s, self.known) = whole;
        if let Some(b) = best {
            self.s = b;
        }
        self.s.low = self.s.low.max(self.s.y);
        self.s.page.limit = None;
        self.page_start = None;
    }

    // --- Paragraphs ---------------------------------------------------------------------------

    /// The room above the first line of the next paragraph, with its frame. It depends on why the column starts here.
    fn room_above(&self, f: &ParaFormat) -> (f32, Option<Joint>) {
        let modern = self.scene.formats.mode >= 15;
        let before = before(f);
        let space = match self.s.fresh {
            Fresh::No if !self.s.ended => return space_between(self.s.prev.as_deref(), f),
            // SP-06
            Fresh::Overflow => 0.0,
            // SP-07 and SP-08
            Fresh::Break if modern => 0.0,
            Fresh::No if f.contextual && self.s.prev.as_ref().is_some_and(|p| p.style == f.style) => 0.0,
            _ => {
                let after = self.s.prev.as_ref().map_or(0.0, |p| p.after);
                if f.before_auto && self.s.prev.is_none() { 0.0 } else { (before - after).max(0.0) }
            }
        };
        (space + frame_space(f.borders.top), None)
    }

    fn holes_near(&self, y: f32) -> bool {
        let (x, w) = self.column();
        self.s
            .page
            .holes
            .iter()
            .any(|h| h.wrap != Wrap::None && h.rect.bottom() > y && h.rect.x < x + w && h.rect.right() > x)
    }

    /// Lines of a paragraph from cluster `from` on, set around what is in the way at `y`.
    fn around(&mut self, p: &Arc<ParaBox>, from: usize, y: f32, item: &Item) -> Arc<ParaBox> {
        let (x, w) = self.column();
        let values = self.values();
        let rules = self.e.rules(w, &self.setting(item, &values));
        let holes: Vec<Hole> = self.s.page.holes.iter().filter(|h| h.wrap != Wrap::None).cloned().collect();
        let mut room = |top: f32, h: f32| room(&holes, (x, w), y, top, h);
        let (lines, height) = break_lines(&p.shaped, &p.format, rules, from, Some(&mut room));
        Arc::new(ParaBox {
            para: p.para.clone(),
            shaped: p.shaped.clone(),
            format: p.format.clone(),
            cell: p.cell.clone(),
            lines,
            width: w,
            height,
        })
    }

    fn note_stack(&mut self, n: &NoteRef) -> Option<Arc<Stack>> {
        let scene = self.scene.clone();
        let (group, part) = scene.notes.get(n)?;
        let values = self.values();
        let at = Setting {
            part,
            cell: None,
            own_mark: scene.marks.get(n).map(String::as_str),
            values: &values,
            ink: None,
            grid: None,
            modern: scene.formats.mode >= 15,
        };
        let width = self.section().body().w;
        Some(Arc::new(self.e.stack(&group.kids, width, &at)))
    }

    /// Room that these notes need at the bottom of the page.
    fn notes_height(&mut self, notes: &[NoteRef]) -> f32 {
        if notes.is_empty() {
            return 0.0;
        }
        let head = if self.s.page.notes.is_empty() { SEPARATOR } else { 0.0 };
        head + notes.iter().map(|n| self.note_stack(n).map_or(0.0, |s| s.height)).sum::<f32>()
    }

    /// Adds notes to the page. `low` is where the text that refers to them ends. What does not fit
    /// goes on on the next page (FN-02).
    fn add_notes(&mut self, notes: &[NoteRef], low: f32) {
        for n in notes {
            let Some(stack) = self.note_stack(n) else { continue };
            let page = &mut self.s.page;
            let head = if page.notes.is_empty() { SEPARATOR } else { 0.0 };
            let room = page.body.bottom() - page.notes_height - head - low;
            let to = if self.s.carry.is_empty() { stack.fit(0, room) } else { 0 };
            if to == 0 && !stack.atoms.is_empty() {
                self.s.carry.push((stack, 0));
                continue;
            }
            page.notes_height += head + stack.span(0, to);
            if to < stack.atoms.len() {
                self.s.carry.push((stack.clone(), to));
            }
            page.notes.push((stack, 0..to));
        }
        let page = &self.s.page;
        if !notes.is_empty() && self.s.low > page.body.bottom() - page.notes_height + LOST {
            (self.reserved, self.crowded) = (page.notes_height, true);
        }
    }

    /// Whether the notes can start on this page when the text ends at `low` (FN-03).
    fn notes_fit(&mut self, notes: &[NoteRef], low: f32) -> bool {
        if notes.is_empty() {
            return true;
        }
        let room = self.s.page.body.bottom() - self.s.page.notes_height - low;
        if self.notes_height(notes) <= room {
            return true;
        }
        if !self.s.carry.is_empty() {
            return false;
        }
        // All but the last must fit whole, and two lines of the last.
        let (last, others) = notes.split_last().expect("not empty");
        let mut need = self.notes_height(others);
        if others.is_empty() && self.s.page.notes.is_empty() {
            need += SEPARATOR;
        }
        self.note_stack(last).is_some_and(|s| s.fit(0, room - need) >= 2.min(s.atoms.len()))
    }

    fn para(&mut self, item: &Item, p: &Arc<Para>) {
        let values = self.values();
        let (_, width) = self.column();
        let at = self.setting(item, &values);
        let whole = self.e.para_box(p, width, &at);
        let f = whole.format.clone();
        let modern = self.scene.formats.mode >= 15;

        // SC-09: the empty paragraph that only ends a section takes no room.
        let ends_section = p.props.has("sectPr") && whole.shaped.clusters.is_empty() && whole.shaped.anchors.is_empty();
        if ends_section && self.sections[self.s.section].items.len() > 1 {
            let after_table = self.s.item > 0 && matches!(self.items[self.s.item - 1].block, Block::Group(_));
            if !(after_table && modern) {
                let flat = Arc::new(whole.flat());
                if !flat.lines.is_empty() {
                    let (x, _) = self.column();
                    let what = What::Text { para: flat, lines: 0..1, x, y: self.s.y };
                    self.s.page.main.push(BODY.put(what));
                }
                self.settle();
                (self.s.prev, self.s.ended) = (Some(f), true);
                self.s.item += 1;
                return;
            }
        }

        let starting = self.s.cut.is_none();
        if starting {
            if f.page_break_before && self.s.fresh != Fresh::Section && self.s.fresh != Fresh::Break {
                self.next_page(Fresh::Break);
                return;
            }
            if self.keep_together() {
                return;
            }
        }

        // Where the first line goes.
        let (space, joint) = if starting { self.room_above(&f) } else { (0.0, None) };
        let y = self.s.y + space;

        let before = (self.s.page.holes.len(), self.s.page.back.len(), self.s.page.front.len());
        // FL-16: a break in a paragraph ends one part of it. What hangs from the next part goes on the next page with it.
        let part = match &self.s.cut {
            None => Some(0),
            Some((b, line)) if *line > 0 && breaks(&b.lines[line - 1]) => {
                Some(b.lines[..*line].iter().filter(|l| breaks(l)).count())
            }
            Some(_) => None,
        };
        if let Some(part) = part.filter(|_| !whole.shaped.anchors.is_empty())
            && !self.anchors(&whole, part, y, own_space(&f, space), item)
        {
            return;
        }
        // The first line of a paragraph can start lower than `y`, below something in its way.
        let (para, first, origin) = match self.s.cut.clone() {
            Some((b, line)) if self.holes_near(y) || b.width != width => {
                let from = b.lines[line].from;
                (self.around(&whole, from, y, item), 0, y)
            }
            Some((b, line)) => {
                let top = b.lines[line].top;
                (b, line, y - top)
            }
            None if self.holes_near(y) => (self.around(&whole, 0, y, item), 0, y),
            None => (whole.clone(), 0, y),
        };

        let n = para.lines.len();
        if n == 0 {
            // Hidden text leaves nothing on the page, not even its spacing.
            self.s.item += 1;
            return;
        }
        let mut count = 0;
        let bottom = self.bottom();
        let mut forced = None;
        let mut notes: Vec<NoteRef> = Vec::new();
        let split = self.s.split.filter(|(item, _)| starting && *item == self.s.item).map(|(_, lines)| lines);
        for l in first..split.map_or(n, |s| s.min(n)) {
            let line = &para.lines[l];
            let mut need = origin + line.top + line.need;
            if l + 1 == n {
                need += frame_space(f.borders.bottom);
            }
            let here = notes_on(&para, l..l + 1);
            if need > bottom + LOST {
                break;
            }
            if !here.is_empty() {
                let mut all = notes.clone();
                all.extend(here);
                if !self.notes_fit(&all, origin + line.top + line.height.min(line.need)) {
                    break;
                }
                notes = all;
            }
            // Notes found so far take room from the lines after them.
            if !notes.is_empty() && l > first {
                let need_notes = self.notes_height(&notes);
                if need > self.s.page.body.bottom() - self.s.page.notes_height - need_notes + LOST
                    && notes_on(&para, l..l + 1).is_empty()
                {
                    break;
                }
            }
            count += 1;
            if breaks(line) {
                forced = line.force;
                break;
            }
        }
        let rest = n - first;
        let empty = self.s.fresh != Fresh::No;
        if count < rest && forced.is_none() {
            if f.keep_lines && starting && !(empty && count > 0) {
                count = 0;
            } else if f.widow_control && count > 0 {
                // PG-01 and PG-02
                if rest - count == 1 {
                    count -= 1;
                }
                if starting && count == 1 {
                    count = 0;
                }
            }
            // FL-21: what an object leaves no room for goes on without it.
            let covered = self.s.page.holes.len() > self.s.page.given
                && origin + para.lines[first].top + LOST >= bottom
                && para.lines[first].pieces.iter().any(|p| p.width > 0.0);
            if count == 0 && empty && covered {
                self.s.cut = Some((para, first));
                self.next_column(Fresh::Overflow);
                return;
            }
            if count == 0 && empty {
                // Not even on an empty page: take what fits and at least one line.
                count = (first..n)
                    .take_while(|l| origin + para.lines[*l].top + para.lines[*l].need <= bottom + LOST)
                    .count()
                    .max(1);
            }
        }
        if count == 0 {
            let page = &mut self.s.page;
            page.holes.truncate(before.0);
            page.back.truncate(before.1);
            page.front.truncate(before.2);
            if starting {
                self.s.cut = None;
            } else {
                self.s.cut = Some((para, first));
            }
            self.next_column(Fresh::Overflow);
            return;
        }

        let part = ParaPart { para: para.clone(), y: origin, space: own_space(&f, space), above: joint, below: false };
        let lines = first..first + count;
        let notes: Vec<NoteRef> = notes_on(&para, lines.clone());
        let end = lines.end == n;
        let last = &para.lines[lines.end - 1];
        let low = origin + last.top + last.height;
        let (x, _) = self.column();
        let below = end && forced.is_none() && self.next_joins(&f);
        self.emit(&ParaPart { below, ..part }, lines.clone(), x, 0.0);
        self.add_notes(&notes, low.min(origin + last.top + last.need));
        self.s.y = low;
        self.s.low = self.s.low.max(low);
        self.s.fresh = Fresh::No;
        (self.s.prev, self.s.ended) = (Some(f), false);
        if end {
            self.s.cut = None;
            self.s.item += 1;
        } else {
            self.s.cut = Some((para.clone(), lines.end));
        }
        match forced {
            Some(Force::Page) => {
                self.next_page(Fresh::Break);
            }
            Some(Force::Column) => {
                self.s.broken = true;
                self.next_column(Fresh::Break);
            }
            _ if !end => self.next_column(Fresh::Overflow),
            _ => {}
        }
    }

    fn next_joins(&self, f: &ParaFormat) -> bool {
        self.format_at(1).is_some_and(|next| Joint::of(f, &next).is_some())
    }

    /// The format of the paragraph so many blocks further on, if it is one.
    fn format_at(&self, further: usize) -> Option<ParaFormat> {
        let Block::Para(p) = &self.items.get(self.s.item + further)?.block else { return None };
        Some(self.scene.formats.para(&p.props, None))
    }

    /// PG-03 to PG-06: moves on when this paragraph has to stay with the next ones and they do not
    /// all fit here. Returns whether it did.
    fn keep_together(&mut self) -> bool {
        if self.s.item < self.s.chained {
            return false;
        }
        let paired = self.s.item < self.s.paired;
        let values = self.values();
        let (_, width) = self.column();
        let mut at = self.s.item;
        let mut height = 0.0;
        let mut prev = self.s.prev.clone();
        let mut first = true;
        let (mut split, mut waits) = (None, false);
        let room = self.bottom() - self.s.y;
        let end = self.sections[self.s.section].items.end;
        while let Some(next) = self.items.get(at).filter(|_| at < end).cloned() {
            if at > self.s.item && self.waits == Some(at) {
                waits = true;
                break;
            }
            let setting = Setting { grid: self.section().grid, ..self.setting(&next, &values) };
            match &next.block {
                Block::Para(p) => {
                    let b = self.e.para_box(p, width, &setting);
                    let f = b.format.clone();
                    if (at > self.s.item && f.page_break_before) || frame_of(p).is_some() {
                        break;
                    }
                    let above = if first { self.room_above(&f) } else { space_between(prev.as_deref(), &f) };
                    let breaks = b.lines.iter().any(breaks);
                    if first && !f.keep_next {
                        return false;
                    }
                    first = false;
                    height += above.0;
                    if f.keep_next && !breaks && !(paired && at > self.s.item) {
                        let notes = notes_on(&b, 0..b.lines.len());
                        // PG-15: a paragraph can be split if its last lines stay with what follows.
                        let least = if f.widow_control { 2 } else { 1 };
                        let last = b.lines.len().saturating_sub(least);
                        let fits = |l: &&Line| height + l.top + l.need <= room + LOST;
                        let lines = b.lines[..last].iter().take_while(fits).count();
                        if lines >= least && !f.keep_lines && notes.is_empty() {
                            split = Some((at, lines));
                        }
                        height += b.height + self.notes_height(&notes);
                        prev = Some(f);
                        at += 1;
                        continue;
                    }
                    // What must follow: one line, or two when lines may not be left alone.
                    let n = b.lines.len();
                    let need = if f.keep_lines || (f.widow_control && n <= 3) {
                        n
                    } else if f.widow_control {
                        2
                    } else {
                        1
                    };
                    if let Some(l) = b.lines.get(need.min(n).wrapping_sub(1)) {
                        height += l.top + l.need;
                    }
                }
                Block::Group(g) => {
                    let t = self.e.table(g, width, &setting, false);
                    height += prev.as_ref().map_or(0.0, |p| p.after + frame_space(p.borders.bottom));
                    let rows = t.headers() + 1;
                    height += t
                        .rows
                        .iter()
                        .take(rows)
                        .map(|r| if r.cant_split || r.exact { r.height } else { r.height.min(40.0) })
                        .sum::<f32>();
                }
                _ => {}
            }
            break;
        }
        self.seen = self.seen.max(at + 1);
        let full = height > room + LOST;
        // PG-05: of a chain longer than a page, each only stays with the next one.
        let long = height > self.s.page.body.h && !paired;
        self.s.chained = if long || paired { self.s.item + 1 } else { at.max(self.s.item + 1) };
        if long {
            self.s.paired = at;
        }
        if (full || waits) && split.is_some() {
            self.s.split = split;
            return false;
        }
        if self.s.fresh == Fresh::No && (full || waits) {
            // PG-05: it starts on a new page, unless it is only one item.
            if waits || !long || at > self.s.item + 1 {
                self.next_column(Fresh::Overflow);
                return true;
            }
        }
        false
    }

    // --- Floating objects -----------------------------------------------------------------------

    /// Places the objects anchored in a paragraph whose text starts at `y`, below so much `space` of its own. Returns
    /// false when the page has to be started again because one of them changes the text above.
    fn anchors(&mut self, p: &Arc<ParaBox>, part: usize, y: f32, space: f32, item: &Item) -> bool {
        let col = self.column();
        let sec = self.section().clone();
        // Those that hang from a line come last, because the others can move it.
        let mut all: Vec<_> = p.shaped.anchors.iter().enumerate().collect();
        all.sort_by_key(|(_, (_, d))| matches!(&d.place, Place::Anchor(a) if a.y.from == From::Line));
        for (n, (at, d)) in all {
            let Place::Anchor(a) = &d.place else { continue };
            if p.lines[..p.line_of(*at, false)].iter().filter(|l| breaks(l)).count() != part {
                continue;
            }
            let owner = (p.para.id, n);
            let values = self.values();
            let size = self.size(d, a, &sec, &values);
            let from = if a.y.from == From::Line {
                let set = if self.holes_near(y) { self.around(p, 0, y, item) } else { p.clone() };
                y + set.lines.get(set.line_of(*at, false)).map_or(0.0, |l| l.top)
            } else {
                y - space
            };
            let mut rect = place(a, size, from, col, &sec);
            // Word keeps objects on the page.
            if matches!(a.y.from, From::Paragraph | From::Line) && a.wrap != Wrap::None {
                let low = sec.size.1;
                if rect.bottom() > low {
                    rect.y = (low - rect.h).max(0.0);
                }
            }
            self.draw(&d.art, rect, (p.para.id, *at), a);
            if a.wrap == Wrap::None || self.s.page.holes.iter().any(|h| h.owner == owner) {
                continue;
            }
            let hole = Hole { rect: with_gap(rect, &a.gap), wrap: a.wrap, owner };
            if !self.make_hole(hole) {
                return false;
            }
        }
        true
    }

    /// Keeps text out of a place. Returns false after going back to the start of the page.
    fn make_hole(&mut self, hole: Hole) -> bool {
        let above = self.s.page.main.iter().any(|p| match &p.what {
            What::Text { para, lines, x, y } if p.area == Area::Body => {
                let (Some(a), Some(z)) = (para.lines.get(lines.start), para.lines.get(lines.end - 1)) else {
                    return false;
                };
                let text = Rect::new(*x, y + a.top, para.width, z.top + z.height - a.top);
                text.y + 0.5 < hole.rect.bottom()
                    && text.bottom() - 0.5 > hole.rect.y
                    && text.x < hole.rect.right()
                    && text.right() > hole.rect.x
            }
            _ => false,
        });
        if above
            && self.retries < 6
            && self.s.page.limit.is_none()
            && let Some((start, pages)) = self.page_start.clone().filter(|(s, _)| s.section == self.s.section)
        {
            self.known.push((self.s.item, hole));
            self.retries += 1;
            self.again(start, pages);
            return false;
        }
        self.s.page.holes.push(hole);
        true
    }

    /// How large a floating object is.
    fn size(&mut self, d: &Drawing, a: &Anchor, sec: &Section, values: &PageValues) -> (f32, f32) {
        let body = sec.body();
        let (mut w, mut h) = d.size;
        if let Some((from, part)) = a.relative.0 {
            w = part * if from == From::Page { sec.size.0 } else { body.w };
        }
        if let Some((from, part)) = a.relative.1 {
            h = part * if from == From::Page { sec.size.1 } else { body.h };
        }
        if let Art::Shape(s) = &d.art
            && let Some(t) = s.text.as_ref().filter(|t| t.full == Full::Grow)
        {
            (w, h) = self.e.text_in(t, (w, h), values).size;
        }
        (w, h)
    }

    fn draw(&mut self, art: &Art, rect: Rect, owner: (NodeId, u32), a: &Anchor) {
        let mut out = Vec::new();
        self.art(art, rect, owner, true, &mut out);
        let page = &mut self.s.page;
        // FL-09: text cannot be behind something that it goes around.
        let behind = a.behind && (a.wrap == Wrap::None || self.scene.formats.mode < 15);
        let layer = if behind { &mut page.back } else { &mut page.front };
        layer.extend(out.into_iter().map(|p| (a.order, p)));
    }

    /// Draws an image or shape, with the text inside shapes.
    fn art(&mut self, art: &Art, rect: Rect, owner: (NodeId, u32), anchored: bool, out: &mut Vec<Placed>) {
        match art {
            Art::Group(members) => {
                for (r, a) in members {
                    self.art(a, r.moved(rect.x, rect.y), owner, anchored, out);
                }
            }
            Art::Shape(s) => self.shape(s, rect, owner, anchored, out),
            _ => out.push(BODY.put(What::Art { rect, art: Arc::new(art.clone()), owner, anchored })),
        }
    }

    fn shape(&mut self, s: &Shape, mut rect: Rect, owner: (NodeId, u32), anchored: bool, out: &mut Vec<Placed>) {
        let mut shape = s.clone();
        if let Outline::Words(w) = &s.outline {
            shape.outline = w.outline(&mut self.e.fonts);
        }
        let mut show = |rect| {
            let art = Arc::new(Art::Shape(Box::new(shape.clone())));
            out.push(BODY.put(What::Art { rect, art, owner, anchored }));
        };
        let Some(t) = &s.text else { return show(rect) };
        let values = self.values();
        let Filled { stack, width, size } = self.e.text_in(t, (rect.w, rect.h), &values);
        (rect.w, rect.h) = size;
        show(rect);
        let rect =
            Rect::new(rect.x + t.area.x * rect.w, rect.y + t.area.y * rect.h, t.area.w * rect.w, t.area.h * rect.h);
        let room = rect.h - t.inset.top - t.inset.bottom;
        let dy = match t.valign {
            VAlign::Top => 0.0,
            VAlign::Center => (room - stack.height).max(0.0) / 2.0,
            VAlign::Bottom => (room - stack.height).max(0.0),
        };
        let all = 0..stack.atoms.len();
        let (x, top) = (rect.x + t.inset.left, rect.y + t.inset.top);
        let from = out.len();
        self.stack_items(&stack, all, x, top + dy, Area::Shape.into(), out);
        if t.full == Full::Cut {
            for item in out.iter_mut().skip(from) {
                // FL-17: letters may stand in the insets on the left and right, pictures may not.
                let picture = matches!(item.what, What::Art { anchored: false, .. });
                let more = if picture { 0.0 } else { t.inset.left };
                let right = if picture { 0.0 } else { t.inset.right };
                item.cut(Rect::new(x - more, top, width + more + right, room.max(0.0)));
            }
        }
    }

    fn float_table(&mut self, item: &Item, g: &Arc<write_doc::model::Group>) {
        let values = self.values();
        let (cx, cw) = self.column();
        let at = self.setting(item, &values);
        let t = self.e.table(g, cw, &at, true);
        let sec = self.section().clone();
        let (w, h) = (t.width(), t.height());
        let split = self.s.row > 0 || self.s.cuts.is_some();
        if split || h > self.s.page.body.h * 0.95 {
            // Too long to float: goes into the text, where it can be split. What is left of it stays there.
            self.table(item, g);
            return;
        }
        let y0 = self.s.y + self.s.after();
        let anchor = table_anchor(t.format.float.as_ref().expect("checked by the caller"));
        let rect = place(&anchor, (w, h), y0, (cx, cw), &sec);
        let owner = (g.id, 0);
        let known = self.s.page.holes.iter().any(|x| x.owner == owner);
        if anchor.y.from == From::Paragraph && rect.bottom() > self.bottom() && self.s.fresh == Fresh::No && !known {
            self.next_column(Fresh::Overflow);
            return;
        }
        if !known && !self.make_hole(Hole { rect: with_gap(rect, &anchor.gap), wrap: anchor.wrap, owner }) {
            return;
        }
        let rows: Vec<PlacedRow> = placed_rows(&t, 0..t.rows.len(), rect.y);
        self.table_items(&t, &rows, rect.x - t.x);
        self.s.item += 1;
    }

    /// Paragraphs in a frame, such as a drop capital, stand beside the text that follows.
    fn frame(&mut self, item: &Item, frame: &Frame) {
        let from = self.s.item;
        let mut to = from;
        let mut blocks = Vec::new();
        while let Some(Item { block: Block::Para(p), .. }) = self.items.get(to)
            && frame_of(p).as_ref() == Some(frame)
        {
            blocks.push(Block::Para(p.clone()));
            to += 1;
        }
        self.seen = self.seen.max(to + 1);
        let values = self.values();
        let (cx, cw) = self.column();
        let at = self.setting(item, &values);
        let (stack, (width, height)) = self.framed(&blocks, frame, cw, &at);
        let sec = self.section().clone();
        let above = self.s.after();
        let rect = if frame.drop {
            Rect::new(cx, self.s.y + above, width, height)
        } else {
            place(&frame.anchor, (width, height), self.s.y + above, (cx, cw), &sec)
        };
        let first = blocks[0].id();
        let known = self.s.page.holes.iter().any(|h| h.owner == (first, 0));
        if rect.bottom() > self.s.page.body.bottom() + 0.1
            && matches!(frame.anchor.y.from, From::Paragraph)
            && self.s.fresh == Fresh::No
            && !known
        {
            self.next_column(Fresh::Overflow);
            return;
        }
        let hole = Hole { rect: with_gap(rect, &frame.anchor.gap), wrap: frame.anchor.wrap, owner: (first, 0) };
        if !known && !self.make_hole(hole) {
            return;
        }
        let mut out = Vec::new();
        let all = 0..stack.atoms.len();
        self.stack_items(&stack, all, rect.x, rect.y, BODY, &mut out);
        self.s.page.main.extend(out);
        self.s.item = to;
    }

    /// The text of a frame, and the size of the frame. Without a width of its own it is as wide as its text.
    fn framed(&mut self, blocks: &[Block], frame: &Frame, room: f32, at: &Setting) -> (Stack, (f32, f32)) {
        let mut stack = self.e.stack(blocks, frame.width.unwrap_or(room).max(1.0), at);
        let width = frame.width.unwrap_or_else(|| {
            let widest = |p: &Part| match p {
                Part::Para(p) => p.para.lines.iter().flat_map(|l| &l.pieces).map(|p| p.x + p.width).fold(0.0, f32::max),
                Part::Row { table, .. } => table.width(),
            };
            stack.parts.iter().map(widest).fold(1.0, f32::max)
        });
        if frame.width.is_none() {
            stack = self.e.stack(blocks, width + 0.1, at);
        }
        let height = match frame.height {
            Some((h, true)) => h,
            Some((h, false)) => stack.height.max(h),
            None => stack.height,
        };
        (stack, (width, height))
    }

    // --- Tables ---------------------------------------------------------------------------------

    fn table(&mut self, item: &Item, g: &Arc<write_doc::model::Group>) {
        let values = self.values();
        let (cx, width) = self.column();
        let at = self.setting(item, &values);
        let t = self.e.table(g, width, &at, false);
        let modern = self.scene.formats.mode >= 15;
        let n = t.rows.len();
        let starting = self.s.row == 0 && self.s.cuts.is_none();
        let mut y = self.s.y;
        if starting && self.s.fresh == Fresh::No && !self.s.ended {
            y += self.s.prev.as_ref().map_or(0.0, |p| p.after + frame_space(p.borders.bottom));
        }
        let headers = t.headers();
        let head: f32 = t.rows[..headers].iter().map(|r| r.height).sum();
        let mut rows: Vec<PlacedRow> = Vec::new();
        // Repeat the header rows on top of every page after the first (TL-18).
        let fits = |row: &crate::RowBox| head < self.s.page.body.h * 0.7 && head + row.asked <= self.s.page.body.h;
        if !starting && headers > 0 && self.s.row >= headers && t.rows.get(self.s.row).is_some_and(fits) {
            rows = placed_rows(&t, 0..headers, y);
            y += head;
        }
        let repeated = rows.len();
        let mut r = self.s.row;
        let mut cuts = self.s.cuts.take();
        let mut merged = std::mem::take(&mut self.s.merged);
        merged.iter_mut().for_each(|m| m.at = repeated);
        let (mut full, mut must) = (false, false);
        while r < n {
            let row = &t.rows[r];
            let empty = rows.len() == repeated && self.s.fresh != Fresh::No;
            let start = cuts.clone().unwrap_or_else(|| row.start());
            if cuts.is_none() {
                let cells = row.cells.iter().enumerate().filter(|(_, c)| c.rows > 1);
                merged.extend(cells.map(|(cell, _)| Merged { row: r, cell, got: Cut::default(), at: rows.len() }));
            }
            // A merged cell that needs more than its rows have makes the last of them higher.
            // The least height of a row that is higher than a page ends where the page does.
            let space = self.bottom() - y;
            let own = row.own_height(&start);
            let own = if empty && row.text_height(&start) <= space { own.min(space.max(0.0)) } else { own };
            let ending = merged.iter().filter(|m| m.end(&t) == r + 1 && !row.exact);
            let need = ending.map(|m| m.bottom(&t, &rows, (r, y)) - y).fold(own, f32::max);
            let last = if r + 1 == n { t.bottom_line() } else { 0.0 };
            let notes = row.notes(&start, &row.end());
            // Rows that stay with the next one are looked at together (TL-19).
            let mut chain = need + last;
            if cuts.is_none() {
                let mut k = r;
                while k + 1 < n && (t.rows[k].keep_next || k + 1 < headers + 1 && k < headers) {
                    k += 1;
                    chain += if t.rows[k].keep_next || t.rows[k].cant_split || t.rows[k].exact || k + 1 < headers {
                        t.rows[k].height
                    } else {
                        t.rows[k].height.min(30.0)
                    };
                    if chain > self.s.page.body.h {
                        chain = need + last;
                        break;
                    }
                }
            }
            let room = self.bottom() - self.notes_height(&notes);
            if y + chain <= room + LOST || (empty && y + need + last <= room + LOST) {
                rows.push(PlacedRow { row: r, y, height: need, from: start, to: row.end() });
                self.add_notes(&notes, y + need);
                y += need;
                r += 1;
                cuts = None;
                continue;
            }
            full = true;
            // TL-15: part of the row stays here if every cell can leave enough lines.
            let split = if r < headers && !empty {
                None
            } else if empty && y + need + last <= self.bottom() + LOST {
                // It is only the notes that there is no room for.
                self.piece(row, &start, (y, need), modern, true)
            } else if need > space && own <= space + LOST && (empty || !row.cant_split) && !row.exact {
                // Only the merged cells go on.
                must = empty && start == row.end();
                Some((row.end(), space))
            } else {
                self.piece(row, &start, (y, space), modern, empty)
            };
            if let Some((to, height)) = split {
                let notes = row.notes(&start, &to);
                let done = to == row.end() && need <= height + LOST;
                rows.push(PlacedRow { row: r, y, height, from: start, to: to.clone() });
                self.add_notes(&notes, y + height);
                y += height;
                cuts = if done { None } else { Some(to) };
                if done {
                    r += 1;
                    full = r < n;
                }
            } else if empty {
                // Higher than a page and not to be split. The end is cut off.
                let notes = row.notes(&start, &row.end());
                rows.push(PlacedRow { row: r, y, height: need.min(space.max(10.0)), from: start, to: row.end() });
                y += need.min(space.max(10.0));
                self.add_notes(&notes, y);
                r += 1;
                cuts = None;
                full = r < n;
            }
            break;
        }
        // Those of a row that did not get here begin with it.
        merged.retain(|m| m.row < r || cuts.is_some());
        for m in &mut merged {
            let c = &t.rows[m.row].cells[m.cell];
            let Some(first) = rows.get_mut(m.at) else { continue };
            let top = &t.rows[first.row];
            let to = if m.end(&t) <= r {
                c.stack.end()
            } else {
                c.stack.cut(&m.got, y - first.y - top.line - c.with_pads(0.0), modern, must)
            };
            if let Some(n) = top.cells.iter().position(|x| x.columns.start == c.columns.start) {
                (first.from[n], first.to[n]) = (std::mem::replace(&mut m.got, to.clone()), to);
            }
        }
        merged.retain(|m| m.end(&t) > r);
        self.s.merged = merged;
        if rows.len() > repeated {
            self.table_items(&t, &rows, cx);
            self.s.fresh = Fresh::No;
        }
        let placed = rows.len() > repeated;
        self.s.y = if placed { y } else { self.s.y };
        self.s.low = self.s.low.max(self.s.y);
        (self.s.row, self.s.cuts) = (r, cuts);
        if r >= n {
            self.s.y += t.bottom_line();
            self.s.low = self.s.low.max(self.s.y);
            (self.s.row, self.s.cuts) = (0, None);
            self.s.merged.clear();
            self.s.item += 1;
            (self.s.prev, self.s.ended) = (None, false);
        } else if full {
            self.next_column(Fresh::Overflow);
        }
    }

    /// Everything that shows of some rows of a table, for a table whose space starts at `x`.
    /// How much of a row goes on the page from `y` on, in so many points, and how high that is. There has to be room for
    /// the notes that it refers to (FN-01), and if there is not, for the start of them (FN-03).
    fn piece(
        &mut self,
        row: &crate::RowBox,
        from: &[Cut],
        (y, space): (f32, f32),
        modern: bool,
        must: bool,
    ) -> Option<(Vec<Cut>, f32)> {
        let mut room = space;
        let mut whole = row.rest(from) <= space + LOST;
        let mut to = if whole { row.end() } else { row.cut(from, room, modern, must)? };
        for _ in 0..4 {
            let notes = self.notes_height(&row.notes(from, &to));
            if notes <= self.bottom() - y - room + LOST {
                // All of a row that does not go here has another reason to go on the next page.
                return (must || !whole).then_some((to, room));
            }
            let less = self.bottom() - y - notes;
            let Some(cut) = row.cut(from, less, modern, false) else { break };
            (to, room, whole) = (cut, less, false);
        }
        let notes = row.notes(from, &to);
        (must || !whole && self.notes_fit(&notes, y + room)).then_some((to, room))
    }

    fn table_items(&mut self, t: &Arc<TableBox>, rows: &[PlacedRow], x: f32) {
        let mut out = Vec::new();
        self.rows_out(t, rows, x, BODY, &mut out);
        self.s.page.main.extend(out);
    }

    fn rows_out(&mut self, t: &Arc<TableBox>, rows: &[PlacedRow], x: f32, home: Home, out: &mut Vec<Placed>) {
        let columns = t.grid.len() - 1;
        let edge = |c: usize| {
            let v = t.grid[c.min(columns)];
            x + t.x + if t.format.bidi { t.width() - v } else { v }
        };
        let span = |c: &std::ops::Range<usize>| {
            let (a, z) = (edge(c.start), edge(c.end));
            (a.min(z), a.max(z))
        };
        // Backgrounds first, then text, then lines on top of both.
        let mut text = Vec::new();
        for (i, p) in rows.iter().enumerate() {
            let row = &t.rows[p.row];
            for (n, c) in row.cells.iter().enumerate() {
                let (left, right) = span(&c.columns);
                if c.merge == Merge::Continue && !(i == 0 || rows[i - 1].row + 1 != p.row) {
                    continue;
                }
                // A merged cell that began on an earlier page goes on here.
                let start = t.merge_start(p.row, c.columns.start);
                let own = t.cell_at(start, c.columns.start).unwrap_or(c);
                let reach = start + own.rows;
                let height: f32 =
                    rows[i..].iter().take_while(|q| q.row < reach && q.row >= p.row).map(|q| q.height).sum();
                let rect = Rect::new(left, p.y, right - left, height);
                if let Some(color) = own.shade {
                    out.push(home.put(What::Fill { rect, color }));
                }
                let cell = t.rows[start].cells.iter().position(|c| c.id == own.id).unwrap_or(n);
                out.push(home.put(What::Cell(CellAt { of: t.clone(), row: start, cell, rect })));
                let (from, to) = (&p.from[n], &p.to[n]);
                let room = height - row.line - own.pad.top - own.pad.bottom;
                // What is cut in the middle of a table fills the page.
                let content = if to.inside.is_empty() { own.stack.height_between(from, to.atom) } else { room };
                let dy = match own.valign {
                    VAlign::Top => 0.0,
                    VAlign::Center => (room - content).max(0.0) / 2.0,
                    VAlign::Bottom => (room - content).max(0.0),
                };
                let (ix, iy) = (left + own.pad.left, p.y + row.line + own.pad.top);
                let home = Home { cell: own.id, ..home };
                let begun = text.len();
                self.stack_piece(&own.stack, (from, to), ix, (iy + dy, iy + room), home, &mut text);
                // TL-14: a row of a fixed height does not show what is higher than that.
                let last = rows[i..].iter().take_while(|q| q.row < reach && q.row >= p.row).last();
                if content > room + LOST && last.is_some_and(|q| t.rows[q.row].exact) {
                    text[begun..].iter_mut().for_each(|item| item.cut(rect));
                }
            }
        }
        out.extend(text);
        let mut rule = |from: (f32, f32), to: (f32, f32), border: Option<Border>| {
            if let Some(border) = border {
                // Neighbouring pieces of one line become one, so that dashes stay even.
                if let Some(Placed { what: What::Rule { from: f, to: t, border: b }, .. }) = out.last_mut()
                    && *b == border
                    && (t.0 - from.0).abs() < 0.05
                    && (t.1 - from.1).abs() < 0.05
                    && ((f.0 == t.0 && from.0 == to.0) || (f.1 == t.1 && from.1 == to.1))
                {
                    *t = to;
                    return;
                }
                out.push(home.put(What::Rule { from, to, border }));
            }
        };
        for i in 0..=rows.len() {
            let (above, below) = (i.checked_sub(1).map(|i| &rows[i]), rows.get(i));
            let y = below.map_or_else(|| above.map_or(0.0, |a| a.y + a.height), |b| b.y);
            for c in 0..columns {
                let up = above.and_then(|a| t.cell_at(a.row, c));
                let down = below.and_then(|b| t.cell_at(b.row, c));
                // No line runs through a merged cell.
                if let (Some(a), Some(d), Some(_)) = (above, down, below)
                    && d.merge == Merge::Continue
                    && a.row + 1 == below.expect("matched").row
                    && up.is_some()
                {
                    continue;
                }
                let border = stronger(up.and_then(|c| c.borders.bottom), down.and_then(|c| c.borders.top));
                let half = border.map_or(0.0, |b| b.thickness() / 2.0);
                let (a, z) = (edge(c), edge(c + 1));
                rule((a.min(z), y + half), (a.max(z), y + half), border);
            }
        }
        for c in 0..=columns {
            for p in rows {
                let left = c.checked_sub(1).and_then(|c| t.cell_at(p.row, c));
                let right = (c < columns).then(|| t.cell_at(p.row, c)).flatten();
                if let (Some(a), Some(b)) = (left, right)
                    && a.columns == b.columns
                {
                    continue;
                }
                let border = stronger(left.and_then(|c| c.borders.right), right.and_then(|c| c.borders.left));
                rule((edge(c), p.y), (edge(c), p.y + p.height), border);
            }
        }
    }

    // --- Drawing text ---------------------------------------------------------------------------

    /// Atoms of a stack, with the first of them at `y`.
    fn stack_items(&mut self, s: &Stack, atoms: Range<usize>, x: f32, y: f32, home: Home, out: &mut Vec<Placed>) {
        let (from, to) = (Cut::at(atoms.start), Cut::at(atoms.end));
        self.stack_piece(s, (&from, &to), x, (y, f32::MAX), home, out);
    }

    /// What is between two cuts of a stack, from `top` on. When there is a table in the second cut, it goes on as
    /// far as `bottom`.
    fn stack_piece(
        &mut self,
        s: &Stack,
        (from, to): (&Cut, &Cut),
        x: f32,
        (top, bottom): (f32, f32),
        home: Home,
        out: &mut Vec<Placed>,
    ) {
        let dy = top - s.origin(from);
        let row = |atom: usize, t: &TableBox, row: usize, y: f32| {
            let b = &t.rows[row];
            let begun = atom == from.atom && !from.inside.is_empty();
            let (y, start) = if begun { (top, from.inside.clone()) } else { (y + dy, b.start()) };
            let (height, end) =
                if atom == to.atom { (bottom - y, to.inside.clone()) } else { (b.rest(&start), b.end()) };
            PlacedRow { row, y, height, from: start, to: end }
        };
        let (mut i, end) = (from.atom, to.end());
        while i < end {
            let a = &s.atoms[i];
            let mut e = i + 1;
            while e < end && s.atoms[e].part == a.part {
                e += 1;
            }
            match &s.parts[a.part] {
                Part::Para(p) => {
                    let lines = a.line..s.atoms[e - 1].line + 1;
                    let first = a.line == 0;
                    if first {
                        self.stack_anchors(p, x, dy, home, out);
                    }
                    self.para_items(p, lines, x, dy, home, out);
                }
                Part::Row { table, row: n, y } => {
                    // Rows of one table that follow each other are drawn together.
                    let mut rows = vec![row(i, table, *n, *y)];
                    while e < end
                        && let Part::Row { table: t, row: n, y } = &s.parts[s.atoms[e].part]
                        && Arc::ptr_eq(t, table)
                    {
                        rows.push(row(e, t, *n, *y));
                        e += 1;
                    }
                    let table = table.clone();
                    self.rows_out(&table, &rows, x, home, out);
                }
            }
            i = e;
        }
    }

    /// Floating objects inside cells, headers and text boxes. Text there does not go around them.
    fn stack_anchors(&mut self, p: &ParaPart, x: f32, dy: f32, home: Home, out: &mut Vec<Placed>) {
        let (sec, values) = (self.section().clone(), self.values());
        for (at, d) in p.para.shaped.anchors.clone() {
            let Place::Anchor(a) = &d.place else { continue };
            let rect = self.hung(p, (at, &d, a), (x, dy), &sec, &values);
            let mut items = Vec::new();
            self.art(&d.art, rect, (p.para.para.id, at), true, &mut items);
            if home.area == Area::Body {
                let page = &mut self.s.page;
                let layer = if a.behind { &mut page.back } else { &mut page.front };
                layer.extend(items.into_iter().map(|i| (a.order, i)));
            } else {
                items.iter_mut().for_each(|i| i.area = home.area);
                if a.behind {
                    out.splice(0..0, items);
                } else {
                    out.extend(items);
                }
            }
        }
    }

    /// Where an object is that hangs from a paragraph in a stack, which has its corner at `corner`.
    fn hung(
        &mut self,
        p: &ParaPart,
        (at, d, a): (u32, &Drawing, &Anchor),
        corner: (f32, f32),
        sec: &Section,
        values: &PageValues,
    ) -> Rect {
        let from = if a.y.from == From::Line {
            p.para.lines.get(p.para.line_of(at, false)).map_or(0.0, |l| l.top)
        } else {
            -p.space
        };
        let size = self.size(d, a, sec, values);
        place(a, size, p.y + corner.1 + from, (corner.0, p.para.width), sec)
    }

    fn emit(&mut self, p: &ParaPart, lines: Range<usize>, x: f32, dy: f32) {
        let mut out = Vec::new();
        self.para_items(p, lines, x, dy, BODY, &mut out);
        self.s.page.main.extend(out);
    }

    /// Lines of a paragraph with its background, frame and the images in it.
    fn para_items(&mut self, p: &ParaPart, lines: Range<usize>, x: f32, dy: f32, home: Home, out: &mut Vec<Placed>) {
        let b = &p.para;
        let f = &b.format;
        let y = p.y + dy;
        let (first, last): (&Line, &Line) = (&b.lines[lines.start], &b.lines[lines.end - 1]);
        let (top, bottom) = (y + first.top, y + last.top + last.height);
        let (starts, ends) = (lines.start == 0 && first.from == 0, lines.end == b.lines.len());
        let e = &f.borders;
        let framed = e.top.or(e.left).or(e.bottom).or(e.right).or(f.between).is_some();
        if framed || f.shade.is_some() {
            let (lead, trail) = (f.left + f.first.min(0.0), f.right);
            let (l, r) = if f.bidi { (trail, lead) } else { (lead, trail) };
            let side = |b: Option<Border>| b.map_or(0.0, |b| b.space + b.thickness() / 2.0);
            let (left, right) = (x + l - side(e.left), x + b.width - r + side(e.right));
            // A frame that goes on from the paragraph above has its line between them, if any.
            let joint = p.above.filter(|_| starts);
            let up = top - joint.map_or(if starts { side(e.top) } else { 0.0 }, |j| j.under);
            let down = if ends && !p.below { bottom + side(e.bottom) } else { bottom };
            let mut fill = |color: Option<Rgb>, up: f32, down: f32| {
                if let Some(color) = color.filter(|_| down > up) {
                    let rect = Rect::new(left, up, right - left, down - up);
                    out.push(home.put(What::Fill { rect, color }));
                }
            };
            if let Some(j) = joint {
                fill(j.shade, top - j.height(), top - j.height() + j.over);
            }
            fill(f.shade, up, down);
            let mut rule = |from, to, border: Option<Border>| {
                if let Some(border) = border {
                    out.push(home.put(What::Rule { from, to, border }));
                }
            };
            if starts && p.above.is_none() {
                rule((left, up), (right, up), e.top);
            }
            if let Some(Joint { line: Some(line), .. }) = joint {
                let mid = up - line.thickness() / 2.0;
                rule((left, mid), (right, mid), Some(line));
            }
            let up = top - joint.map_or(top - up, |j| j.height());
            if ends && !p.below {
                rule((left, down), (right, down), e.bottom);
            }
            rule((left, up), (left, down), e.left);
            rule((right, up), (right, down), e.right);
        }
        out.push(home.put(What::Text { para: b.clone(), lines: lines.clone(), x, y }));
        if !b.shaped.objects.iter().any(|o| matches!(o, Object::Drawing(_))) {
            return;
        }
        for l in lines {
            let line = &b.lines[l];
            for item in line.pieces.iter().flat_map(|p| p.items.clone()) {
                let mut at = item.x;
                for i in item.clusters.clone() {
                    let c = &b.shaped.clusters[i];
                    if let Kind::Object(o) = c.kind
                        && let Object::Drawing(d) = &b.shaped.objects[usize::from(o)]
                    {
                        let raise = b.shaped.looks[usize::from(c.look)].format.raise;
                        // A line across the text takes a part of its width, wherever the text would begin.
                        let (at, w) = d.across.map_or((at, d.size.0), |(part, how)| {
                            let w = b.width * part;
                            let free = b.width - w;
                            let shift = match how {
                                How::Center => free / 2.0,
                                How::End => free,
                                _ => 0.0,
                            };
                            (shift, w)
                        });
                        let rect = Rect::new(x + at, y + line.top + line.base - d.size.1 - raise, w, d.size.1);
                        let mut items = Vec::new();
                        self.art(&d.art, rect, (b.para.id, c.at), false, &mut items);
                        items.iter_mut().filter(|i| i.area == Area::Body).for_each(|i| i.area = home.area);
                        out.extend(items);
                    }
                    at += b.advance(&item, i);
                }
            }
        }
    }

    // --- Finishing ------------------------------------------------------------------------------

    /// Adds notes, headers and footers now that the number of pages is known.
    fn finish(&mut self) -> Vec<Arc<Page>> {
        let total = self.done.len() as i32;
        let mut in_section = vec![0; self.sections.len()];
        self.done.iter().for_each(|d| in_section[d.draft.section] += 1);
        self.s.page.back.clear();
        self.s.page.front.clear();
        let mut done = std::mem::take(&mut self.done);
        let (chapters, sections) = (self.chapters.clone(), self.sections.clone());
        let mut last: [Option<&Arc<str>>; 9] = [None; 9];
        let (running, mut reached) = (std::mem::take(&mut self.running), Reached::default());
        for d in &mut done {
            let counts = (total, in_section[d.draft.section]);
            let section = &sections[d.draft.section];
            // The first chapter that begins on a page is the one that its header tells.
            let here = |level| chapters.on(&d.draft.main).find(|h| h.0 == level).map(|h| &h.1);
            let chapter = shown_chapter(section, section.chapter.and_then(|c| here(c.level).or(last[c.level])));
            chapters.on(&d.draft.main).for_each(|(level, number)| last[*level] = Some(number));
            let told = running.on(&d.draft.main, &mut reached);
            let as_before = |m: &Made| m.chapter == chapter && m.told == told && m.counts.is_none_or(|c| c == counts);
            if !d.made.as_ref().is_some_and(as_before) {
                self.e.paged = false;
                (self.chapter, self.told) = (Some(chapter.clone()), Some(told.clone()));
                let page = Arc::new(self.finish_page(&d.draft, counts));
                d.made = Some(Made { page, chapter, told, counts: self.e.paged.then_some(counts) });
            }
        }
        (self.chapter, self.told) = (None, None);
        self.done = done;
        self.done.iter().filter_map(|d| Some(d.made.as_ref()?.page.clone())).collect()
    }

    fn finish_page(&mut self, d: &Draft, counts: (i32, i32)) -> Page {
        // Text in shapes asks for these by itself.
        (self.pages, self.section_pages) = counts;
        let sec = self.side(d.section, d.number).clone();
        let which = sec.which(d.first, d.number, &self.scene.formats);
        self.s.section = d.section;
        self.s.page.number = d.number;
        let values = self.values();
        let mut page = Page {
            size: sec.size,
            section: d.section,
            number: d.number,
            label: values.number(&sec.number_format),
            chapter: values.chapter.clone(),
            body: d.body,
            items: vec![],
            zones: d.zones.clone(),
            empty: d.empty,
            which,
        };
        if d.empty {
            return page;
        }
        // Behind the text of the page come the headers, and before that what is in them.
        let mut below: Vec<Placed> = Vec::new();
        let mut around = d.body;
        let within = self.scene.formats.framed_margins;
        if let Some(part) = sec.headers.get(&which)
            && let Some(h) = self.header(part, &sec, &values)
        {
            self.margin_out(&h, Area::Header, &sec, &mut below);
            if within.0 {
                (around.y, around.h) = (sec.header, around.bottom() - sec.header);
            }
        }
        if let Some(part) = sec.footers.get(&which)
            && let Some(f) = self.footer(part, &sec, &values)
        {
            self.margin_out(&f, Area::Footer, &sec, &mut below);
            if within.1 {
                around.h = sec.size.1 - sec.footer - around.y;
            }
        }
        let frame = if sec.borders.on(d.first) { page_frame(&sec, &around) } else { vec![] };
        let (behind, before) = if sec.borders.behind { (frame, vec![]) } else { (vec![], frame) };
        let mut items = behind;
        items.extend(below);
        let layer = |all: &[(i64, Placed)]| {
            let mut all: Vec<&(i64, Placed)> = all.iter().collect();
            all.sort_by_key(|(o, _)| *o);
            all.into_iter().map(|(_, p)| p.clone()).collect::<Vec<_>>()
        };
        items.extend(layer(&d.back));
        items.extend(d.main.iter().cloned());
        let (body, mut y) = (sec.body(), d.body.bottom() - d.notes_height);
        if !d.notes.is_empty() {
            let h = SEPARATOR;
            self.separator(d.continued, body.x, y, body.w, &values, &mut items);
            y += h;
        }
        for (n, r) in &d.notes {
            self.stack_items(n, r.clone(), body.x, y, Area::Note.into(), &mut items);
            y += n.span(r.start, r.end);
        }
        // Shapes inside cells of headers and notes end up in the layers of the scratch page.
        let scratch = &mut self.s.page;
        items.extend(scratch.back.drain(..).chain(scratch.front.drain(..)).map(|(_, p)| p));
        items.extend(layer(&d.front));
        items.extend(before);
        page.items = items;
        page
    }

    fn separator(&mut self, continued: bool, x: f32, y: f32, w: f32, values: &PageValues, out: &mut Vec<Placed>) {
        let scene = self.scene.clone();
        let pick = if continued { &scene.separators[2] } else { &scene.separators[0] };
        let Some((g, part)) = pick.as_ref().or(scene.separators[0].as_ref()) else {
            let border = Border { style: Default::default(), width: 0.5, space: 0.0, color: None };
            let line = y + SEPARATOR / 2.0;
            let home = Home::from(Area::Separator);
            out.push(home.put(What::Rule { from: (x, line), to: (x + 144.0, line), border }));
            return;
        };
        let at = Setting { part, cell: None, own_mark: None, values, ink: None, grid: None, modern: true };
        let s = self.e.stack(&g.kids, w, &at);
        self.stack_items(&s, 0..s.atoms.len(), x, y, Area::Separator.into(), out);
    }
}

/// FN-04: as high as one line of ordinary text.
const SEPARATOR: f32 = 13.4;

/// What something on a page belongs to: a part of the page, and in a table a cell.
#[derive(Clone, Copy)]
struct Home {
    area: Area,
    cell: NodeId,
}

/// The text itself, outside of tables.
const BODY: Home = Home { area: Area::Body, cell: NodeId::NONE };

impl std::convert::From<Area> for Home {
    fn from(area: Area) -> Home {
        Home { area, ..BODY }
    }
}

impl Home {
    fn put(self, what: What) -> Placed {
        Placed { area: self.area, cell: self.cell, clip: None, what }
    }
}

/// A cell that covers several rows, as far as it is on the pages before.
#[derive(Clone, Debug, PartialEq)]
struct Merged {
    /// The row that it begins in, and which of its cells it is.
    row: usize,
    cell: usize,
    got: Cut,
    /// The first of the rows on this page that it covers.
    at: usize,
}

impl Merged {
    /// The row after the last one that it covers.
    fn end(&self, t: &TableBox) -> usize {
        self.row + t.rows[self.row].cells[self.cell].rows
    }

    /// Where it would end when all that is left of it stays on this page. `next` is the row that comes after `rows`.
    fn bottom(&self, t: &TableBox, rows: &[PlacedRow], next: (usize, f32)) -> f32 {
        let c = &t.rows[self.row].cells[self.cell];
        let (first, y) = rows.get(self.at).map_or(next, |p| (p.row, p.y));
        y + t.rows[first].line + c.with_pads(c.stack.rest(&self.got))
    }
}

struct PlacedRow {
    row: usize,
    y: f32,
    height: f32,
    /// What is here of each cell.
    from: Vec<Cut>,
    to: Vec<Cut>,
}

fn placed_rows(t: &TableBox, rows: Range<usize>, mut y: f32) -> Vec<PlacedRow> {
    rows.map(|r| {
        let row = &t.rows[r];
        let p = PlacedRow { row: r, y, height: row.height, from: row.start(), to: row.end() };
        y += row.height;
        p
    })
    .collect()
}

/// Free stretches for a line at `top` below `y0`, and the top where there are any.
fn room(holes: &[Hole], (x, w): (f32, f32), y0: f32, mut top: f32, h: f32) -> (f32, Vec<(f32, f32)>) {
    for _ in 0..200 {
        let (a, z) = (y0 + top, y0 + top + h);
        // FL-06
        let hit: Vec<&Hole> = holes
            .iter()
            .filter(|o| o.rect.y + 0.5 < z && o.rect.bottom() - 0.5 > a && o.rect.x < x + w && o.rect.right() > x)
            .collect();
        let low = hit.iter().map(|h| h.rect.bottom()).fold(f32::MAX, f32::min);
        if let Some(b) = hit.iter().find(|h| h.wrap == Wrap::TopBottom) {
            top = b.rect.bottom() - y0;
            continue;
        }
        let mut free = vec![(0.0, w)];
        for o in &hit {
            let (l, r) = (o.rect.x - x, o.rect.right() - x);
            let side = match o.wrap {
                Wrap::Square(Side::Largest) => {
                    if l > w - r {
                        Side::Left
                    } else {
                        Side::Right
                    }
                }
                Wrap::Square(s) => s,
                _ => Side::Both,
            };
            let mut next = Vec::new();
            for (s, e) in free {
                if side != Side::Right && l.min(e) > s {
                    next.push((s, l.min(e)));
                }
                if side != Side::Left && r.max(s) < e {
                    next.push((r.max(s), e));
                }
            }
            free = next;
        }
        free.retain(|(s, e)| e - s > 17.5);
        if free.is_empty() {
            top = low - y0;
            continue;
        }
        return (top, free);
    }
    (top, vec![(0.0, w)])
}

fn with_gap(r: Rect, g: &Edges<f32>) -> Rect {
    Rect::new(r.x - g.left, r.y - g.top, r.w + g.left + g.right, r.h + g.top + g.bottom)
}

/// Whether what comes after a line is on another page or in another column.
fn breaks(l: &Line) -> bool {
    matches!(l.force, Some(Force::Page | Force::Column))
}

/// Where a floating object goes. `y` is the top of its paragraph and `col` the column.
fn place(a: &Anchor, size: (f32, f32), y: f32, col: (f32, f32), sec: &Section) -> Rect {
    let body = sec.body();
    let along = |p: &Along, own: f32, from: (f32, f32)| {
        let (start, len) = from;
        match p.how {
            How::Offset(o) => start + o,
            How::Part(part) => start + part * len,
            How::Start => start,
            How::Center => start + (len - own) / 2.0,
            How::End => start + len - own,
        }
    };
    let h = match a.x.from {
        From::Page => (0.0, sec.size.0),
        From::Margin => (body.x, body.w),
        From::StartMargin => (0.0, body.x),
        From::EndMargin => (body.right(), sec.size.0 - body.right()),
        _ => col,
    };
    let v = match a.y.from {
        From::Page => (0.0, sec.size.1),
        From::Margin => (body.y, body.h),
        From::StartMargin => (0.0, body.y),
        From::EndMargin => (body.bottom(), sec.size.1 - body.bottom()),
        _ => (y, 0.0),
    };
    Rect::new(along(&a.x, size.0, h), along(&a.y, size.1, v), size.0, size.1)
}

fn shift(p: &mut Placed, dy: f32) {
    match &mut p.what {
        What::Text { y, .. } => *y += dy,
        What::Fill { rect, .. } | What::Art { rect, .. } | What::Cell(CellAt { rect, .. }) => rect.y += dy,
        What::Rule { from, to, .. } => {
            from.1 += dy;
            to.1 += dy;
        }
    }
}

/// PB-01: the lines around a page. `text` is what those measured from the text go around.
fn page_frame(sec: &Section, text: &Rect) -> Vec<Placed> {
    let (all, from_text) = (&sec.borders.lines, sec.borders.from_text);
    // The middle of the line on a side, where `out` points to the edge of the paper.
    let line = |b: Option<Border>, text: f32, paper: f32, out: f32| {
        let away = |b: Border| b.space + b.thickness() / 2.0;
        b.map(|b| (b, out, if from_text { text + out * away(b) } else { paper - out * away(b) }))
    };
    let (left, right) = (line(all.left, text.x, 0.0, -1.0), line(all.right, text.right(), sec.size.0, 1.0));
    let (top, bottom) = (line(all.top, text.y, 0.0, -1.0), line(all.bottom, text.bottom(), sec.size.1, 1.0));
    let mut found = Vec::new();
    for (side, ends, across) in [
        (top, [left, right], true),
        (bottom, [left, right], true),
        (left, [top, bottom], false),
        (right, [top, bottom], false),
    ] {
        let Some((b, out, at)) = side else { continue };
        // Without a line there it goes on to the end of the text or of the paper.
        let area = if from_text { *text } else { Rect::new(0.0, 0.0, sec.size.0, sec.size.1) };
        let open = if across { [area.x, area.right()] } else { [area.y, area.bottom()] };
        let double = b.style == LineStyle::Double;
        // The outer line of a double one meets the outer line of the other.
        for band in if double { &[1.0, -1.0][..] } else { &[0.0] } {
            let mut to = open;
            for (to, end) in to.iter_mut().zip(ends) {
                let Some((e, out, at)) = end else { continue };
                let same = double == (e.style == LineStyle::Double);
                *to = match same {
                    true => at + out * e.width * (band + 0.5),
                    false => at + out * e.thickness() / 2.0,
                };
            }
            let at = at + out * band * b.width;
            let point = |along: f32| if across { (along, at) } else { (at, along) };
            let border = Border { style: if double { LineStyle::Single } else { b.style }, ..b };
            found.push(BODY.put(What::Rule { from: point(to[0]), to: point(to[1]), border }));
        }
    }
    found
}

#[derive(Clone, Debug, PartialEq)]
struct Frame {
    drop: bool,
    width: Option<f32>,
    /// The height, and whether it is exact.
    height: Option<(f32, bool)>,
    anchor: Anchor,
}

/// Where a floating table goes.
fn table_anchor(f: &TableFloat) -> Anchor {
    let from = |a: &str, vertical: bool| match a {
        "page" => From::Page,
        "margin" => From::Margin,
        _ if vertical => From::Paragraph,
        _ => From::Column,
    };
    let how = |spec: &Option<String>, offset: f32| match spec.as_deref() {
        Some("center") => How::Center,
        Some("right" | "bottom" | "outside") => How::End,
        Some(_) => How::Start,
        None => How::Offset(offset),
    };
    Anchor {
        x: Along { from: from(&f.anchor_x, false), how: how(&f.align_x, f.x) },
        y: Along { from: from(&f.anchor_y, true), how: how(&f.align_y, f.y) },
        wrap: Wrap::Square(Side::Both),
        gap: f.margins,
        behind: false,
        order: 0,
        relative: (None, None),
    }
}

fn frame_of(p: &Para) -> Option<Frame> {
    let e = p.props.el("framePr").filter(|e| e.attr("w:yAlign") != Some("inline"))?;
    let tw = |a: &str| e.attr(a).and_then(write_doc::format::twips);
    let from = |a: Option<&str>, vertical: bool| match a {
        Some("page") => From::Page,
        Some("margin") => From::Margin,
        _ if vertical => From::Paragraph,
        _ => From::Column,
    };
    let how = |spec: Option<&str>, at: Option<f32>| match spec {
        Some("center") => How::Center,
        Some("right" | "bottom" | "outside") => How::End,
        Some("left" | "top" | "inside") => How::Start,
        _ => How::Offset(at.unwrap_or(0.0)),
    };
    let (h, v) = (tw("w:hSpace").unwrap_or(0.0), tw("w:vSpace").unwrap_or(0.0));
    Some(Frame {
        drop: matches!(e.attr("w:dropCap"), Some("drop" | "margin")),
        width: tw("w:w").filter(|w| *w > 0.0),
        height: tw("w:h").filter(|h| *h > 0.0).map(|h| (h, e.attr("w:hRule") == Some("exact"))),
        anchor: Anchor {
            x: Along { from: from(e.attr("w:hAnchor"), false), how: how(e.attr("w:xAlign"), tw("w:x")) },
            y: Along {
                from: from(e.attr("w:vAnchor").or(Some("text")), true),
                how: how(e.attr("w:yAlign"), tw("w:y")),
            },
            wrap: match e.attr("w:wrap") {
                Some("none") => Wrap::None,
                Some("notBeside") => Wrap::TopBottom,
                _ => Wrap::Square(Side::Both),
            },
            gap: Edges { top: v, left: h, bottom: v, right: h },
            behind: false,
            order: 0,
            relative: (None, None),
        },
    })
}

/// Black or white, whichever can be read on `on`.
pub fn readable(on: Option<Rgb>) -> Rgb {
    let light = |c: Rgb| 0.299 * f32::from(c.0) + 0.587 * f32::from(c.1) + 0.114 * f32::from(c.2);
    if on.is_some_and(|c| light(c) < 96.0) { Rgb(255, 255, 255) } else { Rgb(0, 0, 0) }
}
