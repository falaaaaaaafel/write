//! Fills pages with the text: columns, page breaks, floating objects, footnotes and headers.
use crate::{
    engine::{Engine, Scene, Setting},
    line::{Line, ParaBox, break_lines},
    object::{Along, Anchor, Art, From, How, Place, Rect, Side, Wrap},
    page::{Area, CellAt, Layout, Page, Placed, What, Zone},
    past::{Common, Done, Made, Past, Start},
    section::{Section, Start as Begin, sections},
    shape::{Force, Kind, NoteRef, Object, PageValues},
    stack::{ParaPart, Part, Stack, frame_space, framed, gap, joined, notes_on},
    table::{TableBox, stronger},
};
use std::{collections::HashMap, ops::Range, sync::Arc};
use write_doc::{
    Snapshot, Which,
    format::{Border, Edges, Merge, ParaFormat, Rgb, VAlign},
    model::{Block, GroupKind, NodeId, Para},
    numbering::number,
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
    /// How many of the holes come from the header.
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
}

#[derive(Clone)]
pub(crate) struct State {
    pub item: usize,
    /// The rest of a paragraph that did not fit, from this line on.
    cut: Option<(Arc<ParaBox>, usize)>,
    row: usize,
    /// How much of each cell in the row is already on an earlier page.
    cuts: Option<Vec<usize>>,
    section: usize,
    column: usize,
    /// The column that the section begins in on this page.
    first_column: usize,
    /// Where the next line goes.
    y: f32,
    /// Top of the columns, and the lowest point that any of them reaches.
    top: f32,
    low: f32,
    fresh: Fresh,
    prev: Option<Arc<ParaFormat>>,
    page: Draft,
    carry: Vec<(Arc<Stack>, usize)>,
    /// Up to this item, paragraphs that stay together have been seen to.
    chained: usize,
    next_number: Option<i32>,
    /// The section has a column break of its own, so its columns are not evened out (SC-03).
    broken: bool,
}

impl Draft {
    /// Whether no text and no pictures are on it.
    fn is_empty(&self) -> bool {
        self.main.is_empty() && self.back.is_empty() && self.front.is_empty()
    }
}

impl State {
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
            && (self.section, self.column, self.first_column) == (now.section, now.column, now.first_column)
            && (self.y, self.top, self.low) == (now.y, now.top, now.low)
            && self.fresh == now.fresh
            && moved(self.chained.max(self.item)) == now.chained.max(now.item) as isize
            && self.next_number == now.next_number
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
    /// Objects found late on this page that change what comes before them.
    known: Vec<Hole>,
    retries: usize,
    /// What headers and footers leave for the text, where that is the same on every page: by section,
    /// for even pages or not, and by kind.
    rooms: HashMap<(usize, bool, Which), (Rect, Vec<Hole>)>,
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
        sec.blocks = start..items.len();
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
    secs.last_mut().expect("there is always one").blocks.end = items.len();
    let secs = Arc::new(secs);

    let mut past = e.past.take();
    let mut pages = past.as_ref().map_or(1, |p| p.done.len()).max(1) as i32;
    for attempt in 0..3 {
        let known = past.take().and_then(|p| p.common(&scene, &items, &secs).map(|c| (p, c)));
        let mut f = Flow::new(e, scene.clone(), std::mem::take(&mut items), secs.clone(), pages, known);
        f.see_margins();
        f.run_all();
        let n = f.done.len() as i32;
        if n != pages && f.counts_pages && attempt < 2 {
            pages = n;
            items = f.items;
            continue;
        }
        let out = f.finish();
        let stuck = f.stuck;
        let past = Past {
            scene: scene.clone(),
            items: f.items,
            sections: secs.clone(),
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
            zones: vec![],
        };
        let s = State {
            item: 0,
            cut: None,
            row: 0,
            cuts: None,
            section: 0,
            column: 0,
            first_column: 0,
            y: 0.0,
            top: 0.0,
            low: 0.0,
            fresh: Fresh::Section,
            prev: None,
            page: blank,
            carry: vec![],
            chained: 0,
            next_number: None,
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
            retries: 0,
            rooms: HashMap::new(),
            pages,
            section_pages: pages,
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
            let end = self.sections[n].blocks.end;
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
                (s.state.item, s.state.chained) = (moved(s.state.item), moved(s.state.chained));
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
        let place = |s: &State| (s.item, s.cut.as_ref().map(|(b, l)| b.lines[*l].from), s.row, s.cuts.clone());
        let (mut last, mut tries) = (place(&self.s), 0);
        while self.s.item < end {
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

    /// A section as it is on the page with this number.
    fn side(&self, section: usize, number: i32) -> &Section {
        if number % 2 == 0 { &self.even[section] } else { &self.sections[section] }
    }

    fn values(&self) -> PageValues {
        let s = self.section();
        PageValues {
            page: self.s.page.number,
            format: s.number_format.clone(),
            pages: self.pages,
            section_pages: self.section_pages,
        }
    }

    fn column(&self) -> (f32, f32) {
        let s = self.section();
        s.column(self.s.column.min(s.columns.len() - 1))
    }

    /// The lowest point that text may reach.
    fn bottom(&self) -> f32 {
        let p = &self.s.page;
        let b = p.body.bottom() - p.notes_height;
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
        };
        (self.s.column, self.s.first_column) = (0, 0);
        (self.s.y, self.s.top, self.s.low) = (body.y, body.y, body.y);
        self.carried_notes();
        self.known.clear();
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

    /// The area for text on a page, and what in it is taken by objects of the header.
    fn margins_leave(&mut self, section: usize, first: bool, number: i32) -> (Rect, Vec<Hole>) {
        let sec = self.side(section, number);
        let which = sec.which(first, number, &self.scene.formats);
        let key = (section, number % 2 == 0, which);
        if let Some(known) = self.rooms.get(&key) {
            return known.clone();
        }
        let sec = sec.clone();
        let mut body = sec.body();
        let values = PageValues {
            page: number,
            format: sec.number_format.clone(),
            pages: self.pages,
            section_pages: self.section_pages,
        };
        let mut holes = Vec::new();
        // The numbers in them are filled in later, and do not count as numbers in the text.
        let paged = std::mem::take(&mut self.e.paged);
        // HD-04: tall headers and footers push the text.
        if let Some(part) = sec.headers.get(&which)
            && let Some(h) = self.margin_stack(part, &sec, &values)
        {
            if !sec.fixed.0 {
                let low = sec.header + h.height;
                if low > body.y {
                    body.h -= low - body.y;
                    body.y = low;
                }
            }
            self.header_holes(&h, sec.header, &sec, &mut holes);
        }
        if let Some(part) = sec.footers.get(&which)
            && let Some(f) = self.margin_stack(part, &sec, &values)
            && !sec.fixed.1
        {
            let top = sec.size.1 - sec.footer - f.height;
            if top < body.bottom() {
                body.h = top - body.y;
            }
        }
        body.h = body.h.max(20.0);
        if !std::mem::replace(&mut self.e.paged, paged) {
            self.rooms.insert(key, (body, holes.clone()));
        }
        (body, holes)
    }

    fn header_holes(&mut self, h: &Stack, y: f32, sec: &Section, holes: &mut Vec<Hole>) {
        for part in &h.parts {
            let Part::Para(p) = part else { continue };
            for (n, (_, d)) in p.para.shaped.anchors.iter().enumerate() {
                let Place::Anchor(a) = &d.place else { continue };
                if a.wrap == Wrap::None {
                    continue;
                }
                let body = sec.body();
                let rect = place(a, d.size, y + p.y, (body.x, body.w), sec);
                holes.push(Hole { rect: with_gap(rect, &a.gap), wrap: a.wrap, owner: (p.para.para.id, n) });
            }
        }
    }

    fn margin_stack(&mut self, part: &str, sec: &Section, values: &PageValues) -> Option<Stack> {
        let snap = self.scene.snap.clone();
        let story = snap.story(part)?;
        let at = Setting {
            part,
            cell: None,
            own_mark: None,
            values,
            ink: None,
            grid: None,
            modern: self.scene.formats.mode >= 15,
        };
        Some(self.e.stack(&story.blocks, sec.body().w, &at))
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
        let s = self.section();
        let (section, first, last) = (self.s.section, self.s.first_column, self.s.column);
        let (top, low) = (self.s.top, self.s.low.max(self.s.y));
        // Other sections have the columns before it, and those after it if the next one begins there.
        let past = if next == Some(Begin::NextColumn) { last + 1 } else { s.columns.len() };
        let sec = s.body();
        let (mut from, mut to) = (sec.x, sec.right());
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
        // SC: the line between columns reaches as far down as the longest one.
        let s = self.section();
        if s.rule && s.columns.len() > 1 {
            let lines: Vec<f32> = (1..s.columns.len())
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

    /// Goes on in the next column, or on the next page after the last one.
    fn next_column(&mut self, why: Fresh) {
        self.s.low = self.s.low.max(self.s.y);
        if self.s.column + 1 < self.section().columns.len() {
            self.s.column += 1;
            self.s.y = self.s.top;
        } else {
            self.next_page(why);
        }
        self.s.fresh = why;
    }

    fn next_page(&mut self, why: Fresh) {
        self.end_page(None);
        let n = self.s.next_number.take().unwrap_or(self.s.page.number.saturating_add(1));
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
            && !(old.columns.len() == new.columns.len() && self.s.column + 1 < new.columns.len())
        {
            start = Begin::NextPage;
        }
        match start {
            Begin::Continuous => {
                if old.columns.len() > 1 && !self.s.broken {
                    self.balance(n - 1);
                }
                let low = self.s.low.max(self.s.y);
                self.end_zone(Some(start));
                self.s.section = n;
                (self.s.column, self.s.first_column) = (0, 0);
                (self.s.y, self.s.top, self.s.low) = (low, low, low);
                self.s.page.limit = None;
                if low > self.s.page.body.y + 0.1 && self.bottom() - low < 1.0 {
                    self.next_page(Fresh::Overflow);
                }
                // HD-05: a new count begins on the next page.
                self.s.next_number = new.number_start;
            }
            Begin::NextColumn => {
                self.end_zone(Some(start));
                self.s.section = n;
                self.s.low = self.s.low.max(self.s.y);
                self.s.column += 1;
                self.s.first_column = self.s.column;
                self.s.y = self.s.top;
                self.s.fresh = Fresh::Break;
            }
            Begin::NextPage | Begin::EvenPage | Begin::OddPage => {
                self.end_page(Some(start));
                let mut number =
                    new.number_start.or(self.s.next_number.take()).unwrap_or(self.s.page.number.saturating_add(1));
                self.s.next_number = None;
                self.s.section = n;
                let odd = number % 2 != 0;
                // SC-06: a blank page makes up for the wrong side.
                if (start == Begin::EvenPage && odd) || (start == Begin::OddPage && !odd) {
                    if new.number_start.is_none() {
                        self.s.section = n - 1;
                        self.start_page(number, false, Fresh::Section);
                        self.end_page(None);
                        self.s.section = n;
                    }
                    number += 1;
                }
                self.start_page(number, true, Fresh::Section);
            }
        }
        self.s.broken = false;
        self.columns_start = Some((self.s.clone(), self.done.len()));
    }

    /// SC-02: makes the columns of a finished section equally long on its last page.
    fn balance(&mut self, section: usize) {
        let end = self.sections[section].blocks.end;
        let Some((start, pages)) = self.columns_start.clone() else { return };
        if start.section != section || self.done.len() != pages {
            return;
        }
        let used: f32 = self.s.column as f32 * (self.bottom() - self.s.top) + (self.s.y - self.s.top);
        let whole = (self.s.clone(), self.known.clone());
        let count = self.sections[section].columns.len() as f32;
        let (mut low, mut high) = (used / count * 0.8, self.bottom() - self.s.top);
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

    /// Space above the next paragraph, which depends on why the column starts here.
    fn space_above(&self, f: &ParaFormat) -> f32 {
        let modern = self.scene.formats.mode >= 15;
        let before = if f.before_auto { 14.0 } else { f.before };
        match self.s.fresh {
            Fresh::No => gap(self.s.prev.as_deref(), f),
            // SP-06
            Fresh::Overflow => 0.0,
            // SP-07 and SP-08
            Fresh::Break if modern => 0.0,
            Fresh::Break | Fresh::Section => {
                let after = self.s.prev.as_ref().map_or(0.0, |p| p.after);
                if f.before_auto && self.s.prev.is_none() { 0.0 } else { (before - after).max(0.0) }
            }
        }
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
        if ends_section && self.sections[self.s.section].blocks.len() > 1 {
            let after_table = self.s.item > 0 && matches!(self.items[self.s.item - 1].block, Block::Group(_));
            if !(after_table && modern) {
                let flat = Arc::new(whole.flat());
                if !flat.lines.is_empty() {
                    let (x, _) = self.column();
                    let what = What::Text { para: flat, lines: 0..1, x, y: self.s.y };
                    self.s.page.main.push(BODY.put(what));
                }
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
        let join = starting && self.s.fresh == Fresh::No && self.s.prev.as_ref().is_some_and(|l| joined(l, &f));
        let mut space = if starting { self.space_above(&f) } else { 0.0 };
        if starting {
            space += if join {
                frame_space(f.between)
            } else {
                let above = if self.s.fresh == Fresh::No {
                    self.s.prev.as_ref().map_or(0.0, |l| frame_space(l.borders.bottom))
                } else {
                    0.0
                };
                above + frame_space(f.borders.top)
            };
        }
        let y = self.s.y + space;

        let before = (self.s.page.holes.len(), self.s.page.back.len(), self.s.page.front.len());
        if starting && !whole.shaped.anchors.is_empty() && !self.anchors(&whole, y) {
            return;
        }
        let (para, first) = match self.s.cut.clone() {
            Some((b, line)) if self.holes_near(y) || b.width != width => {
                let from = b.lines[line].from;
                (self.around(&whole, from, y, item), 0)
            }
            Some(cut) => cut,
            None if self.holes_near(y) => (self.around(&whole, 0, y, item), 0),
            None => (whole.clone(), 0),
        };

        let n = para.lines.len();
        if n == 0 {
            // Hidden text leaves nothing on the page, not even its spacing.
            self.s.item += 1;
            return;
        }
        // The first line of a paragraph can start lower than `y`, below something in its way.
        let origin = if first == 0 { y } else { y - para.lines[first].top };
        let mut count = 0;
        let bottom = self.bottom();
        let mut forced = None;
        let mut notes: Vec<NoteRef> = Vec::new();
        for l in first..n {
            let line = &para.lines[l];
            let mut need = origin + line.top + line.need;
            if l + 1 == n {
                need += frame_space(f.borders.bottom);
            }
            let here = notes_on(&para, l..l + 1);
            if need > bottom + 0.05 {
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
                if need > self.s.page.body.bottom() - self.s.page.notes_height - need_notes + 0.05
                    && notes_on(&para, l..l + 1).is_empty()
                {
                    break;
                }
            }
            count += 1;
            if matches!(line.force, Some(Force::Page | Force::Column)) {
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
            if count == 0 && empty {
                // Not even on an empty page: take what fits and at least one line.
                count = (first..n)
                    .take_while(|l| origin + para.lines[*l].top + para.lines[*l].need <= bottom + 0.05)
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

        let part = ParaPart { para: para.clone(), y: origin, above: join.then_some(y - self.s.y), below: false };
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
        self.s.prev = Some(f);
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

    fn next_joins(&mut self, f: &ParaFormat) -> bool {
        let Some(Item { block: Block::Para(p), .. }) = self.items.get(self.s.item + 1) else { return false };
        framed(f) && joined(f, &self.scene.formats.para(&p.props, None))
    }

    /// PG-03 to PG-06: moves on when this paragraph has to stay with the next ones and they do not
    /// all fit here. Returns whether it did.
    fn keep_together(&mut self) -> bool {
        if self.s.item < self.s.chained {
            return false;
        }
        let values = self.values();
        let (_, width) = self.column();
        let mut at = self.s.item;
        let mut height = 0.0;
        let mut prev = self.s.prev.clone();
        let mut first = true;
        let end = self.sections[self.s.section].blocks.end;
        while let Some(next) = self.items.get(at).filter(|_| at < end).cloned() {
            let setting = Setting { grid: self.section().grid, ..self.setting(&next, &values) };
            match &next.block {
                Block::Para(p) => {
                    let b = self.e.para_box(p, width, &setting);
                    let f = b.format.clone();
                    if (at > self.s.item && f.page_break_before) || frame_of(p).is_some() {
                        break;
                    }
                    let space = if first { self.space_above(&f) } else { gap(prev.as_deref(), &f) };
                    let breaks = b.lines.iter().any(|l| matches!(l.force, Some(Force::Page | Force::Column)));
                    if first && !f.keep_next {
                        return false;
                    }
                    first = false;
                    height += space + frame_space(f.borders.top);
                    if f.keep_next && !breaks {
                        let notes = notes_on(&b, 0..b.lines.len());
                        height += b.height + frame_space(f.borders.bottom) + self.notes_height(&notes);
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
                    height += prev.as_ref().map_or(0.0, |p| p.after);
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
        self.s.chained = at.max(self.s.item + 1);
        self.seen = self.seen.max(at + 1);
        let page = self.s.page.body.h;
        if self.s.fresh == Fresh::No && self.s.y + height > self.bottom() + 0.05 {
            // PG-05: a chain longer than a page starts on a new one, unless it is only one item.
            if height <= page || at > self.s.item + 1 {
                self.next_column(Fresh::Overflow);
                return true;
            }
        }
        false
    }

    // --- Floating objects -----------------------------------------------------------------------

    /// Places the objects anchored in a paragraph that starts at `y`. Returns false when the page
    /// has to be started again because one of them changes the text above.
    fn anchors(&mut self, p: &Arc<ParaBox>, y: f32) -> bool {
        let col = self.column();
        let sec = self.section().clone();
        for (n, (at, d)) in p.shaped.anchors.iter().enumerate() {
            let Place::Anchor(a) = &d.place else { continue };
            let owner = (p.para.id, n);
            let mut size = d.size;
            relative_size(a, &mut size, &sec);
            let line_y = || p.lines.get(p.line_of(*at, false)).map_or(0.0, |l| l.top);
            let from = if a.y.from == From::Line { y + line_y() } else { y };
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
            self.known.push(hole);
            self.retries += 1;
            self.done.truncate(pages);
            self.s = start;
            self.s.page.holes.extend(self.known.iter().cloned());
            return false;
        }
        self.s.page.holes.push(hole);
        true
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
            _ => {
                out.push(BODY.put(What::Art { rect, art: Arc::new(art.clone()), owner, anchored }));
            }
        }
        let Art::Shape(s) = art else { return };
        let Some(t) = &s.text else { return };
        self.e.label_aside(&t.blocks, &t.part);
        let values = self.values();
        let at = Setting {
            part: &t.part,
            cell: None,
            own_mark: None,
            values: &values,
            ink: t.ink,
            grid: None,
            modern: true,
        };
        let inner = (rect.w - t.inset.left - t.inset.right).max(1.0);
        let stack = self.e.stack(&t.blocks, inner, &at);
        let room = rect.h - t.inset.top - t.inset.bottom;
        let dy = match t.valign {
            VAlign::Top => 0.0,
            VAlign::Center => (room - stack.height).max(0.0) / 2.0,
            VAlign::Bottom => (room - stack.height).max(0.0),
        };
        let all = 0..stack.atoms.len();
        self.stack_items(&stack, all, rect.x + t.inset.left, rect.y + t.inset.top + dy, Area::Shape.into(), out);
    }

    fn float_table(&mut self, item: &Item, g: &Arc<write_doc::model::Group>) {
        let values = self.values();
        let (cx, cw) = self.column();
        let at = self.setting(item, &values);
        let t = self.e.table(g, cw, &at, true);
        let sec = self.section().clone();
        let f = t.format.float.clone().expect("checked by the caller");
        let (w, h) = (t.width(), t.height());
        if h > self.s.page.body.h * 0.95 {
            // Too long to float: goes into the text, where it can be split.
            self.table(item, g);
            return;
        }
        let y0 = self.s.y + self.s.prev.as_ref().filter(|_| self.s.fresh == Fresh::No).map_or(0.0, |p| p.after);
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
        let anchor = Anchor {
            x: Along { from: from(&f.anchor_x, false), how: how(&f.align_x, f.x) },
            y: Along { from: from(&f.anchor_y, true), how: how(&f.align_y, f.y) },
            wrap: Wrap::Square(Side::Both),
            gap: f.margins,
            behind: false,
            order: 0,
            relative: (None, None),
        };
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
        let mut stack = self.e.stack(&blocks, frame.width.unwrap_or(cw).max(1.0), &at);
        let width = frame.width.unwrap_or_else(|| {
            let widest = |p: &Part| match p {
                Part::Para(p) => p.para.lines.iter().flat_map(|l| &l.pieces).map(|p| p.x + p.width).fold(0.0, f32::max),
                Part::Row { table, .. } => table.width(),
            };
            stack.parts.iter().map(widest).fold(1.0, f32::max)
        });
        if frame.width.is_none() {
            stack = self.e.stack(&blocks, width + 0.1, &at);
        }
        let sec = self.section().clone();
        let height = match frame.height {
            Some((h, true)) => h,
            Some((h, false)) => stack.height.max(h),
            None => stack.height,
        };
        let above = self.s.prev.as_ref().filter(|_| self.s.fresh == Fresh::No).map_or(0.0, |p| p.after);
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
        if starting && self.s.fresh == Fresh::No {
            y += self.s.prev.as_ref().map_or(0.0, |p| p.after + frame_space(p.borders.bottom));
        }
        let headers = t.headers();
        let head: f32 = t.rows[..headers].iter().map(|r| r.height).sum();
        let mut rows: Vec<PlacedRow> = Vec::new();
        // Repeat the header rows on top of every page after the first (TL-18).
        if !starting && headers > 0 && self.s.row >= headers && head < self.s.page.body.h * 0.7 {
            rows = placed_rows(&t, 0..headers, y);
            y += head;
        }
        let repeated = rows.len();
        let mut r = self.s.row;
        let mut cuts = self.s.cuts.take();
        let mut full = false;
        while r < n {
            let row = &t.rows[r];
            let start = cuts.clone().unwrap_or_else(|| vec![0; row.cells.len()]);
            let need = rest_height(row, &start);
            let last = if r + 1 == n { t.bottom_line() } else { 0.0 };
            let notes = row_notes(row, &start, None);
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
            let empty = rows.len() == repeated && self.s.fresh != Fresh::No;
            let room = self.bottom() - self.notes_height(&notes);
            if y + chain <= room + 0.05 || (empty && y + need + last <= room + 0.05) {
                rows.push(PlacedRow { row: r, y, height: need, from: start, to: ends(row) });
                self.add_notes(&notes, y + need);
                y += need;
                r += 1;
                cuts = None;
                continue;
            }
            full = true;
            // TL-15: part of the row stays here if every cell can leave enough lines.
            let space = self.bottom() - y;
            let may = !row.exact && !row.header && !row.cant_split;
            let split = if may { split_row(row, &start, space, modern, empty) } else { None };
            if let Some(to) = split {
                let notes = row_notes(row, &start, Some(&to));
                rows.push(PlacedRow { row: r, y, height: space, from: start, to: to.clone() });
                self.add_notes(&notes, y + space);
                y += space;
                cuts = Some(to);
            } else if empty {
                // TL-17: higher than a page and not to be split. The end is cut off.
                rows.push(PlacedRow { row: r, y, height: need.min(space.max(10.0)), from: start, to: ends(row) });
                y += need.min(space.max(10.0));
                r += 1;
                cuts = None;
                full = r < n;
            }
            break;
        }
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
            self.s.item += 1;
            self.s.prev = None;
        } else if full {
            self.next_column(Fresh::Overflow);
        }
    }

    /// Everything that shows of some rows of a table, for a table whose space starts at `x`.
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
                let own_from = if start == p.row { p.from[n] } else { 0 };
                let reach = start + own.rows;
                let height: f32 =
                    rows[i..].iter().take_while(|q| q.row < reach && q.row >= p.row).map(|q| q.height).sum();
                let rect = Rect::new(left, p.y, right - left, height);
                if let Some(color) = own.shade {
                    out.push(home.put(What::Fill { rect, color }));
                }
                let cell = t.rows[start].cells.iter().position(|c| c.id == own.id).unwrap_or(n);
                out.push(home.put(What::Cell(CellAt { of: t.clone(), row: start, cell, rect })));
                if start != p.row {
                    continue;
                }
                let to = p.to[n];
                let line = if own_from == 0 { row.line } else { 0.0 };
                let content = own.stack.span(own_from, to);
                let room = height - line - own.pad.top - own.pad.bottom;
                let dy = match own.valign {
                    VAlign::Top => 0.0,
                    VAlign::Center => (room - content).max(0.0) / 2.0,
                    VAlign::Bottom => (room - content).max(0.0),
                };
                let (ix, iy) = (left + own.pad.left, p.y + line + own.pad.top + dy);
                self.stack_items(&own.stack, own_from..to, ix, iy, Home { cell: own.id, ..home }, &mut text);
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
                let half = border.map_or(0.0, |b| b.width / 2.0);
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
        if atoms.is_empty() {
            return;
        }
        let origin = if atoms.start == 0 { 0.0 } else { s.atoms[atoms.start].top };
        let dy = y - origin;
        let mut i = atoms.start;
        while i < atoms.end {
            let a = &s.atoms[i];
            let mut e = i + 1;
            while e < atoms.end && s.atoms[e].part == a.part {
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
                Part::Row { table, row, y } => {
                    // Rows of one table that follow each other are drawn together.
                    let mut rows = placed_rows(table, *row..*row + 1, y + dy);
                    while e < atoms.end
                        && let Part::Row { table: t, row, y } = &s.parts[s.atoms[e].part]
                        && Arc::ptr_eq(t, table)
                    {
                        rows.extend(placed_rows(t, *row..*row + 1, y + dy));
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
        let sec = self.section().clone();
        for (at, d) in p.para.shaped.anchors.clone() {
            let Place::Anchor(a) = &d.place else { continue };
            let mut size = d.size;
            relative_size(a, &mut size, &sec);
            let rect = place(a, size, p.y + dy, (x, p.para.width), &sec);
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
            let side = |b: Option<Border>| b.map_or(0.0, |b| b.space + b.width / 2.0);
            let (left, right) = (x + l - side(e.left), x + b.width - r + side(e.right));
            // Frames that run on have no line between the paragraphs.
            let up = match p.above {
                Some(gap) if starts => top - gap,
                _ => top - if starts { side(e.top) } else { 0.0 },
            };
            let down = if ends && !p.below { bottom + side(e.bottom) } else { bottom };
            if let Some(color) = f.shade {
                let rect = Rect::new(left, up, right - left, down - up);
                out.push(home.put(What::Fill { rect, color }));
            }
            let mut rule = |from, to, border: Option<Border>| {
                if let Some(border) = border {
                    out.push(home.put(What::Rule { from, to, border }));
                }
            };
            if starts && p.above.is_none() {
                rule((left, up), (right, up), e.top);
            }
            if let (true, Some(gap), Some(_)) = (starts, p.above, f.between) {
                let mid = top - gap / 2.0;
                rule((left, mid), (right, mid), f.between);
            }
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
                        let rect = Rect::new(x + at, y + line.top + line.base - d.size.1 - raise, d.size.0, d.size.1);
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
        for d in &mut done {
            let counts = (total, in_section[d.draft.section]);
            if d.made.as_ref().is_none_or(|m| m.counts.is_some_and(|c| c != counts)) {
                self.e.paged = false;
                let page = Arc::new(self.finish_page(&d.draft, counts));
                d.made = Some(Made { page, counts: self.e.paged.then_some(counts) });
            }
        }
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
        let body = sec.body();
        // Behind the text of the page come the headers, and before that what is in them.
        let mut below: Vec<Placed> = Vec::new();
        if let Some(part) = sec.headers.get(&which)
            && let Some(h) = self.margin_stack(part, &sec, &values)
        {
            self.stack_items(&h, 0..h.atoms.len(), body.x, sec.header, Area::Header.into(), &mut below);
        }
        if let Some(part) = sec.footers.get(&which)
            && let Some(f) = self.margin_stack(part, &sec, &values)
        {
            let y = sec.size.1 - sec.footer - f.height;
            self.stack_items(&f, 0..f.atoms.len(), body.x, y, Area::Footer.into(), &mut below);
        }
        let mut items = below;
        page_frame(&sec, &d.body, &mut items);
        let layer = |all: &[(i64, Placed)]| {
            let mut all: Vec<&(i64, Placed)> = all.iter().collect();
            all.sort_by_key(|(o, _)| *o);
            all.into_iter().map(|(_, p)| p.clone()).collect::<Vec<_>>()
        };
        items.extend(layer(&d.back));
        items.extend(d.main.iter().cloned());
        let mut y = d.body.bottom() - d.notes_height;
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
        let page = &mut self.s.page;
        items.extend(page.back.drain(..).chain(page.front.drain(..)).map(|(_, p)| p));
        items.extend(layer(&d.front));
        Page {
            size: sec.size,
            section: d.section,
            number: d.number,
            label: number(d.number, &sec.number_format),
            body: d.body,
            items,
            zones: d.zones.clone(),
            which,
        }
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
        Placed { area: self.area, cell: self.cell, what }
    }
}

struct PlacedRow {
    row: usize,
    y: f32,
    height: f32,
    /// First atom of each cell that is here, and the first that is not any more.
    from: Vec<usize>,
    to: Vec<usize>,
}

fn placed_rows(t: &TableBox, rows: Range<usize>, mut y: f32) -> Vec<PlacedRow> {
    rows.map(|r| {
        let row = &t.rows[r];
        let p = PlacedRow { row: r, y, height: row.height, from: vec![0; row.cells.len()], to: ends(row) };
        y += row.height;
        p
    })
    .collect()
}

fn ends(row: &crate::table::RowBox) -> Vec<usize> {
    row.cells.iter().map(|c| c.stack.atoms.len()).collect()
}

/// Height of what is left of a row.
fn rest_height(row: &crate::table::RowBox, from: &[usize]) -> f32 {
    if from.iter().all(|f| *f == 0) {
        return row.height;
    }
    row.cells
        .iter()
        .zip(from)
        .filter(|(c, _)| c.rows == 1)
        .map(|(c, f)| c.pad.top + c.stack.span(*f, c.stack.atoms.len()) + c.pad.bottom)
        .fold(0.0, f32::max)
}

fn row_notes(row: &crate::table::RowBox, from: &[usize], to: Option<&[usize]>) -> Vec<NoteRef> {
    let mut out = Vec::new();
    for (n, c) in row.cells.iter().enumerate() {
        let end = to.map_or(c.stack.atoms.len(), |t| t[n]);
        for a in &c.stack.atoms[from[n].min(end)..end] {
            out.extend(a.notes.iter().cloned());
        }
    }
    out
}

/// Finds how much of each cell fits into `space`. `None` when the row should move as a whole.
fn split_row(row: &crate::table::RowBox, from: &[usize], space: f32, modern: bool, must: bool) -> Option<Vec<usize>> {
    let mut to = Vec::with_capacity(from.len());
    let mut moved = false;
    for (c, f) in row.cells.iter().zip(from) {
        let line = if *f == 0 { row.line } else { 0.0 };
        let room = space - line - c.pad.top - c.pad.bottom;
        let end = c.stack.fit(*f, room);
        let left = c.stack.atoms.len() - f;
        // One line alone may only stay behind in older files, or when there is no other way.
        let least = if modern { 2 } else { 1 }.min(left);
        if left > 0 && end - f < least && !must {
            return None;
        }
        moved |= end > *f;
        to.push(end);
    }
    let rest = row.cells.iter().zip(&to).any(|(c, t)| *t < c.stack.atoms.len());
    (moved && rest).then_some(to)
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

fn relative_size(a: &Anchor, size: &mut (f32, f32), sec: &Section) {
    let body = sec.body();
    if let Some((from, part)) = a.relative.0 {
        size.0 = part * if from == From::Page { sec.size.0 } else { body.w };
    }
    if let Some((from, part)) = a.relative.1 {
        size.1 = part * if from == From::Page { sec.size.1 } else { body.h };
    }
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

fn page_frame(sec: &Section, body: &Rect, out: &mut Vec<Placed>) {
    let b = &sec.borders;
    let space = |b: Option<Border>| b.map_or(0.0, |b| b.space);
    let (left, top, right, bottom) = if sec.borders_from_text {
        (body.x - space(b.left), body.y - space(b.top), body.right() + space(b.right), body.bottom() + space(b.bottom))
    } else {
        (space(b.left), space(b.top), sec.size.0 - space(b.right), sec.size.1 - space(b.bottom))
    };
    let mut rule = |from, to, border: Option<Border>| {
        if let Some(border) = border {
            out.push(BODY.put(What::Rule { from, to, border }));
        }
    };
    rule((left, top), (right, top), b.top);
    rule((left, bottom), (right, bottom), b.bottom);
    rule((left, top), (left, bottom), b.left);
    rule((right, top), (right, bottom), b.right);
}

#[derive(Clone, Debug, PartialEq)]
struct Frame {
    drop: bool,
    width: Option<f32>,
    /// The height, and whether it is exact.
    height: Option<(f32, bool)>,
    anchor: Anchor,
}

fn frame_of(p: &Para) -> Option<Frame> {
    let e = p.props.el("framePr")?;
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
