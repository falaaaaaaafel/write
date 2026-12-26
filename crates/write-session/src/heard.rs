//! The pages in words, for people who hear them instead of seeing them.
use crate::{
    Session,
    caret::{Around, Unit},
};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};
use write_doc::{
    NoteKind, NoteRef,
    model::{IdMap, NodeId, OBJECT},
};
use write_layout::{
    Area, Part, What,
    object::Rect,
    shape::{Force, Kind, Object},
};

/// A paragraph, or the part of it that is on the pages that were asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub para: NodeId,
    /// The cells that it is in, the innermost last.
    pub cells: Vec<InCell>,
    /// The footnote or endnote that it is a part of.
    pub note: Option<NoteRef>,
    /// 0 for a top level heading.
    pub heading: Option<usize>,
    pub lines: Vec<Line>,
    pub drawings: Vec<Drawing>,
}

/// A cell with something in it, and where it is in its table.
#[derive(Clone, Debug, PartialEq)]
pub struct InCell {
    pub table: NodeId,
    pub id: NodeId,
    pub rows: Range<usize>,
    pub columns: Range<usize>,
    /// How many rows and columns the table has.
    pub size: (usize, usize),
    /// Whether its row says what is in the columns.
    pub header: bool,
}

/// A picture or shape that belongs to a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// Where it is in the text.
    pub at: u32,
    /// What it shows, in words.
    pub alt: String,
    pub page: usize,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub page: usize,
    pub rect: Rect,
    /// The number of the line in its paragraph.
    pub nth: usize,
    pub steps: Vec<Step>,
    pub rtl: bool,
}

/// What the caret passes in one step: mostly a letter, but also all words that stand for a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub text: String,
    /// Where the caret is before it.
    pub at: usize,
    /// From the left edge of the line.
    pub x: f32,
    pub width: f32,
    /// Whether a word begins here.
    pub word: bool,
}

impl Session {
    /// The text on some of the pages in the order that it is read. While a header or footer is being
    /// written it is only that.
    pub fn told(&self, pages: impl Iterator<Item = usize> + Clone) -> Vec<Told> {
        let mut out: Vec<Told> = Vec::new();
        let (mut nth, mut seen) = (IdMap::<usize>::default(), HashSet::new());
        let margin = self.margin().map(|m| (m.page, [if m.footer { Area::Footer } else { Area::Header }]));
        // Footnotes come after the text of their page, and not after all of it.
        let order: [&[Area]; 2] = margin.as_ref().map_or([&[Area::Body, Area::Note], &[Area::Shape]], |m| [&m.1, &[]]);
        let areas = &order.concat()[..];
        let only = margin.as_ref().map(|m| m.0);
        let pages = pages.filter(|p| only.is_none_or(|o| o == *p));
        let mut cells = self.cells_told(pages.clone(), areas);
        let mut notes = self.notes_told();
        for areas in order {
            let places = pages.clone().flat_map(|p| areas.iter().map(move |a| (p, *a)));
            for (page, area) in places {
                let Some(p) = self.layout().pages.get(page) else { continue };
                for item in p.items.iter().filter(|i| i.area == area) {
                    let What::Text { para, lines, x, y } = &item.what else { continue };
                    // The first row of a table may be there again on the next page.
                    let id = para.para.id;
                    let new: Vec<usize> = lines.clone().filter(|l| seen.insert((id, *l))).collect();
                    if new.is_empty() || para.shaped.hidden {
                        continue;
                    }
                    let n = *nth.entry(id).or_insert_with(|| {
                        let (cells, heading) = (cells.remove(&id).unwrap_or_default(), para.format.outline);
                        let note = notes.remove(&id);
                        out.push(Told { para: id, cells, note, heading, lines: vec![], drawings: vec![] });
                        out.len() - 1
                    });
                    let around = Around::new(para.para.clone(), para.clone());
                    out[n].lines.extend(lines_told(&around, &new, page, (*x, *y)));
                }
            }
        }
        for page in pages {
            let Some(p) = self.layout().pages.get(page) else { continue };
            for item in p.items.iter().filter(|i| areas.contains(&i.area)) {
                let What::Art { rect, owner, .. } = &item.what else { continue };
                let Some(t) = nth.get(&owner.0).map(|n| &mut out[*n]) else { continue };
                match t.drawings.iter_mut().find(|d| d.at == owner.1) {
                    // One can be drawn in several parts, or be there again on the next page.
                    Some(d) if d.page == page => d.rect = d.rect.around(rect),
                    Some(_) => {}
                    None => t.drawings.push(Drawing { at: owner.1, alt: self.alt(*owner), page, rect: *rect }),
                }
            }
        }
        in_order(whole_notes(out), 0)
    }

    /// The note that each paragraph is in that is in one.
    fn notes_told(&self) -> IdMap<NoteRef> {
        let mut out = IdMap::default();
        for (note, group) in self.snapshot().all_notes() {
            for b in &group.kids {
                b.each_para(&mut |p| drop(out.insert(p.id, note.clone())));
            }
        }
        out
    }

    /// The cells around each paragraph that is in some, for the cells on these pages.
    fn cells_told(&self, pages: impl Iterator<Item = usize>, areas: &[Area]) -> IdMap<Vec<InCell>> {
        // The cells around a table inside of another, which come before its own.
        let (mut around, mut out) = (IdMap::<Vec<InCell>>::default(), IdMap::default());
        let mut seen = HashSet::new();
        let pages = pages.filter_map(|p| self.layout().pages.get(p));
        for at in pages.flat_map(|p| p.cells(areas)).filter(|c| seen.insert(c.id())) {
            let (table, cell) = (&at.of, at.boxed());
            let mut path = around.get(&table.id).cloned().unwrap_or_default();
            path.push(InCell {
                table: table.id,
                id: cell.id,
                rows: at.row..at.row + cell.rows,
                columns: cell.columns.clone(),
                size: (table.rows.len(), table.grid.len().saturating_sub(1)),
                header: table.rows[at.row].header,
            });
            for part in &cell.stack.parts {
                match part {
                    Part::Para(p) => drop(out.insert(p.para.para.id, path.clone())),
                    Part::Row { table, .. } => drop(around.entry(table.id).or_insert_with(|| path.clone())),
                }
            }
        }
        out
    }

    fn alt(&self, (id, at): (NodeId, u32)) -> String {
        let Some(shown) = self.layout().shown(id) else { return String::new() };
        shown.shaped.drawings().find(|d| d.0 == at).map_or_else(String::new, |d| d.1.alt.clone())
    }
}

/// All of a note comes together, even where it goes on over the page.
fn whole_notes(told: Vec<Told>) -> Vec<Told> {
    let (mut parts, mut begun): (Vec<Vec<Told>>, _) = (Vec::new(), HashMap::<NoteRef, usize>::new());
    for t in told {
        match &t.note {
            None => parts.push(vec![t]),
            Some(note) => {
                let n = *begun.entry(note.clone()).or_insert(parts.len());
                if n == parts.len() {
                    parts.push(vec![]);
                }
                parts[n].push(t);
            }
        }
    }
    parts.into_iter().flatten().collect()
}

/// What is in a table comes together, one cell after the other, even where they go on over the page.
fn in_order(told: Vec<Told>, depth: usize) -> Vec<Told> {
    let mut parts: Vec<Vec<Told>> = Vec::new();
    let mut tables = IdMap::<usize>::default();
    for t in told {
        match t.cells.get(depth) {
            None => parts.push(vec![t]),
            Some(c) => {
                let n = *tables.entry(c.table).or_insert(parts.len());
                if n == parts.len() {
                    parts.push(vec![]);
                }
                parts[n].push(t);
            }
        }
    }
    for (_, n) in tables {
        let place = |t: &Told| (t.cells[depth].rows.start, t.cells[depth].columns.start);
        parts[n].sort_by_key(place);
        let mut table = std::mem::take(&mut parts[n]).into_iter().peekable();
        while let Some(first) = table.next() {
            let cell = first.cells[depth].id;
            let mut inside = vec![first];
            inside.extend(std::iter::from_fn(|| table.next_if(|t| t.cells[depth].id == cell)));
            parts[n].extend(in_order(inside, depth + 1));
        }
    }
    parts.into_iter().flatten().collect()
}

/// Some lines of a paragraph that begins at a place on a page.
fn lines_told(a: &Around, lines: &[usize], page: usize, (x, y): (f32, f32)) -> Vec<Line> {
    let (b, s) = (&a.shown, &a.shown.shaped);
    let chars: Vec<char> = a.para.text.chars().collect();
    let words: HashSet<usize> = a.pieces(Unit::Word).into_iter().filter(|w| !w.1).map(|w| w.0.start).collect();
    // Where the mark of each note begins to show. Its number alone would be a part of the word before it.
    let marks: Vec<(usize, NoteKind)> = match s.notes.is_empty() {
        true => vec![],
        false => a
            .para
            .note_marks()
            .into_iter()
            .filter_map(|m| {
                let kind = s.notes.iter().find(|n| n.0 as usize == m.start)?.1.kind;
                let shown = |at: &usize| s.clusters.iter().any(|c| c.len > 0 && c.at as usize == *at);
                Some((m.clone().find(shown)?, kind))
            })
            .collect(),
    };
    let mut out = Vec::new();
    for &n in lines {
        let l = &b.lines[n];
        // Where each character is, by where it is in the text.
        let mut places: HashMap<usize, (f32, f32)> = HashMap::new();
        // A line with text in both directions runs like its paragraph.
        let mut ways = l.pieces.iter().flat_map(|p| &p.items).map(|i| i.rtl);
        let first = ways.next();
        let rtl = first.filter(|f| ways.all(|w| w == *f)).unwrap_or(b.format.bidi);
        for item in l.pieces.iter().flat_map(|p| &p.items) {
            b.each(item, |c, left, right| {
                let one = (right - left) / f32::from(c.len.max(1));
                for k in 0..c.len {
                    let nth = if item.rtl { c.len - 1 - k } else { k };
                    places.insert(c.at as usize + usize::from(k), (left + one * f32::from(nth), one));
                }
            });
        }
        let mut steps: Vec<Step> = Vec::new();
        if n == 0 && !s.said.is_empty() {
            let (text, (x, end)) = (format!("{} ", s.said), b.label(0).unwrap_or_default());
            steps.push(Step { text, at: a.stops.first(), x, width: end - x, word: true });
        }
        let labelled = steps.len();
        let next = b.lines.get(n + 1).map_or(s.clusters.len(), |l| l.from);
        for c in s.clusters[l.from.min(next)..next].iter().filter(|c| c.len > 0) {
            for k in 0..u32::from(c.len) {
                let char_at = (c.at + k) as usize;
                let text = match c.kind {
                    Kind::Object(o) => match &s.objects[usize::from(o)] {
                        Object::Drawing(d) if d.alt.is_empty() => "Picture".into(),
                        Object::Drawing(d) => format!("Picture: {}", d.alt),
                        Object::Rule(_) => String::new(),
                        Object::Align(..) => "\t".into(),
                    },
                    Kind::Break(Force::Line | Force::Column | Force::Page) => "\n".into(),
                    Kind::SoftHyphen => "\u{AD}".into(),
                    _ => match s.stands.binary_search_by_key(&(char_at as u32), |t| t.0) {
                        Ok(i) => s.stands[i].1.clone(),
                        Err(_) => chars.get(char_at).filter(|c| **c != OBJECT).map(char::to_string).unwrap_or_default(),
                    },
                };
                let text = match marks.iter().find(|m| m.0 == char_at) {
                    Some((_, kind)) => format!(" {} {text}", kind.name()),
                    None => text,
                };
                let at = a.stops.snap(char_at);
                let (x, width) = places.get(&char_at).copied().unwrap_or_default();
                match steps[labelled..].last_mut() {
                    Some(s) if s.at == at => {
                        s.text.push_str(&text);
                        (s.x, s.width) = (s.x.min(x), (s.x + s.width).max(x + width) - s.x.min(x));
                    }
                    _ => steps.push(Step { text, at, x, width, word: words.contains(&at) }),
                }
            }
        }
        steps.retain(|s| !s.text.is_empty());
        // The paragraph ends with something that the caret can be before, but not after.
        if n + 1 == b.lines.len() {
            let at = a.stops.last();
            steps.retain(|s| s.at < at || s.text != "\n");
            let x = b.caret_x(n, at as u32, false);
            steps.push(Step { text: "\n".into(), at, x, width: 0.0, word: false });
        }
        let rect = Rect::new(x, y + l.top, b.width, l.height);
        if !steps.is_empty() {
            out.push(Line { page, rect, nth: n, steps, rtl });
        }
    }
    out
}
