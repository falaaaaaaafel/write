//! What a page is made of besides its text: the sections on it, where pages and sections are broken
//! off, the text that a floating picture hangs on, and the section that a header comes from.
use crate::{
    object::{Drawing, From, Place, Rect},
    page::{Area, Layout, Page, What, Zone},
    section::{Start, Which},
    shape::Force,
};
use std::collections::{HashMap, HashSet, hash_map::Entry};
use write_doc::model::{IdMap, NodeId};

/// The height of a section on a page where it has no text.
const LEAST: f32 = 12.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Structure {
    pub sections: Vec<SectionAt>,
    pub breaks: Vec<BreakAt>,
    pub holds: Vec<HoldAt>,
    pub margins: Vec<MarginAt>,
}

/// The part of a page that a section takes up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionAt {
    pub section: usize,
    pub rect: Rect,
    /// Whether it begins here, and not on a page before.
    pub begins: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Break {
    Page,
    Column,
    /// Because the paragraph below always begins a page.
    Before,
    /// How the next section begins.
    Section(Start),
}

/// Where something is broken off: a line across the free space there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreakAt {
    pub what: Break,
    /// Where the text ends, if there is some beside it.
    pub from: f32,
    /// The edge of the page's text on that side, which can be the left one.
    pub to: f32,
    pub y: f32,
    /// The section that begins there.
    pub next: Option<usize>,
}

/// A paragraph that floating pictures hang on.
#[derive(Clone, Debug, PartialEq)]
pub struct HoldAt {
    pub para: NodeId,
    /// Where its letters are on this page. A line around a picture has two parts.
    pub lines: Vec<Rect>,
    pub pictures: Vec<Held>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    /// The character in the paragraph that is the picture.
    pub at: u32,
    pub rect: Rect,
    /// Whether it moves with the text, and does not keep its place on the page.
    pub moves: bool,
}

/// A header or footer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarginAt {
    pub footer: bool,
    pub which: Which,
    pub rect: Rect,
    /// The section that it was written for.
    pub from: usize,
}

impl Layout {
    pub fn structure(&self, page: usize) -> Structure {
        let Some(p) = self.pages.get(page) else { return Structure::default() };
        let sections = self.sections_on(page, p);
        let mut breaks = breaks(page, p);
        breaks.extend(p.zones.iter().zip(&sections).filter_map(|(z, s)| {
            let (r, next) = (s.rect, Some(s.section + 1));
            Some(BreakAt { what: Break::Section(z.next?), from: r.x, to: r.right(), y: r.bottom(), next })
        }));
        breaks.sort_by(|a, b| a.y.total_cmp(&b.y));
        Structure { sections, breaks, holds: self.holds(page, p), margins: self.margins_on(p) }
    }

    /// The section that a header or footer was written for when this one shows it: an earlier one,
    /// unless it has its own.
    pub fn margin_from(&self, section: usize, footer: bool, which: Which) -> usize {
        (0..=section).rev().find(|i| self.sections[*i].own.contains(&(footer, which))).unwrap_or(0)
    }

    fn sections_on(&self, page: usize, p: &Page) -> Vec<SectionAt> {
        let before = self.pages[..page].iter().rev().find_map(|p| p.zones.last()).map(|z| z.section);
        let at = |(n, z): (usize, &Zone)| {
            let before = if n == 0 { before } else { Some(p.zones[n - 1].section) };
            // One without height is made to show, unless the next one is there.
            let free = p.zones.get(n + 1).is_none_or(|next| next.rect.y >= z.rect.y + LEAST);
            let h = if free { z.rect.h.max(LEAST) } else { z.rect.h };
            SectionAt { section: z.section, rect: Rect { h, ..z.rect }, begins: before != Some(z.section) }
        };
        p.zones.iter().enumerate().map(at).collect()
    }

    fn holds(&self, page: usize, p: &Page) -> Vec<HoldAt> {
        let mut out: Vec<HoldAt> = Vec::new();
        let mut paras: IdMap<Known> = IdMap::default();
        for item in &p.items {
            let (Area::Body, What::Art { rect, owner, anchored: true, .. }) = (item.area, &item.what) else { continue };
            let Some(shown) = self.shown_near(owner.0, page) else { continue };
            let known = paras.entry(owner.0).or_insert_with(|| {
                let lines = self.lines(owner.0, page).into_iter().filter(|l| l.page == page).flat_map(|l| {
                    let pieces = &shown.lines[l.line].pieces;
                    pieces.iter().map(move |p| Rect::new(l.x + p.x, l.top, p.width, l.height))
                });
                out.push(HoldAt { para: owner.0, lines: lines.collect(), pictures: vec![] });
                let moves = |d: &Drawing| matches!(&d.place, Place::Anchor(a) if matches!(a.y.from, From::Paragraph | From::Line));
                Known {
                    hold: out.len() - 1,
                    pictures: HashMap::new(),
                    moves: shown.shaped.drawings().filter(|d| moves(d.1)).map(|d| d.0).collect(),
                }
            });
            let all = &mut out[known.hold].pictures;
            match known.pictures.entry(owner.1) {
                // The parts of a group are drawn one by one.
                Entry::Occupied(e) => all[*e.get()].rect = all[*e.get()].rect.around(rect),
                Entry::Vacant(e) => {
                    e.insert(all.len());
                    all.push(Held { at: owner.1, rect: *rect, moves: known.moves.contains(&owner.1) });
                }
            }
        }
        out
    }

    /// The first section that has this header or footer. Two can name the same one.
    fn written_for(&self, section: usize, footer: bool, which: Which) -> usize {
        let part = |i: usize| {
            let s = &self.sections[i];
            (if footer { &s.footers } else { &s.headers }).get(&which)
        };
        let from = self.margin_from(section, footer, which);
        (0..from).find(|i| part(*i).is_some() && part(*i) == part(from)).unwrap_or(from)
    }

    fn margins_on(&self, p: &Page) -> Vec<MarginAt> {
        let at = |footer: bool| {
            let area = if footer { Area::Footer } else { Area::Header };
            let texts = p.items.iter().filter(|i| i.area == area).filter_map(|i| match &i.what {
                What::Text { para, lines, x, y } => {
                    let (first, last) = (&para.lines[lines.start], &para.lines[lines.end.checked_sub(1)?]);
                    Some(Rect::new(*x, y + first.top, para.width, last.top + last.height - first.top))
                }
                _ => None,
            });
            let rect = texts.reduce(|a, b| a.around(&b))?;
            Some(MarginAt { footer, which: p.which, rect, from: self.written_for(p.section, footer, p.which) })
        };
        [false, true].into_iter().filter_map(at).collect()
    }
}

/// What was found out about a paragraph that pictures hang on.
struct Known {
    /// Its place in the list, and those of its pictures there by their character.
    hold: usize,
    pictures: HashMap<u32, usize>,
    /// The pictures that move with it.
    moves: HashSet<u32>,
}

/// The breaks in the text of a page.
fn breaks(page: usize, p: &Page) -> Vec<BreakAt> {
    let mut out = Vec::new();
    // In a table nothing is broken off.
    for item in p.items.iter().filter(|i| i.area == Area::Body && i.cell == NodeId::NONE) {
        let What::Text { para, lines, x, y } = &item.what else { continue };
        // Lines that go around something may have been made anew for this page, and are counted anew then.
        let begins = para.lines.get(lines.start).is_some_and(|l| l.chars.start == 0);
        if para.format.page_break_before && begins && page > 0 {
            out.push(BreakAt { what: Break::Before, from: *x, to: x + para.width, y: *y, next: None });
        }
        for n in lines.clone() {
            let line = &para.lines[n];
            let what = match line.force {
                Some(Force::Page) => Break::Page,
                Some(Force::Column) => Break::Column,
                _ => continue,
            };
            let spans = para.spans(n, &line.chars);
            let left = spans.iter().map(|s| s.0).reduce(f32::min).unwrap_or(0.0);
            let right = spans.iter().map(|s| s.1).reduce(f32::max).unwrap_or(0.0);
            // On the side of the text where more is free.
            let (from, to) = if left > para.width - right { (left, 0.0) } else { (right, para.width) };
            out.push(BreakAt { what, from: x + from, to: x + to, y: y + line.top + line.height / 2.0, next: None });
        }
    }
    out
}
