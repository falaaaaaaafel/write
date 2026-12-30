//! Page setup: the paper, its margins, and the headers and footers that stand in them.
use crate::{
    Editor, Error, NoteKind, NoteOptions, Result, Snapshot, StyleDraft,
    change::twentieths,
    edit::Pos,
    field::field_items,
    format::{Edges, Formats, VAlign, on, twips},
    lines::Line,
    listing::is_filled,
    model::{Block, GroupKind, NodeId, ObjKind, Props},
    order,
    xml::{El, Node, parse_fragment},
};
use std::sync::Arc;

/// What ends a page in the middle of a section.
pub const PAGE_BREAK: &str = "<w:br w:type=\"page\"/>";
pub const COLUMN_BREAK: &str = "<w:br w:type=\"column\"/>";

/// Which pages of a section show a header or footer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Which {
    Default,
    First,
    Even,
}

impl Which {
    /// The kind by its name in files.
    pub fn of(name: Option<&str>) -> Which {
        match name {
            Some("first") => Which::First,
            Some("even") => Which::Even,
            _ => Which::Default,
        }
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Which::Default => "default",
            Which::First => "first",
            Which::Even => "even",
        }
    }
}

/// Where a section begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    NextPage,
    Continuous,
    NextColumn,
    EvenPage,
    OddPage,
}

const STARTS: [(Start, &str); 5] = [
    (Start::NextPage, "nextPage"),
    (Start::Continuous, "continuous"),
    (Start::NextColumn, "nextColumn"),
    (Start::EvenPage, "evenPage"),
    (Start::OddPage, "oddPage"),
];

impl Start {
    /// The kind by its name in files.
    pub fn of(name: Option<&str>) -> Start {
        STARTS.iter().find(|s| Some(s.1) == name).map_or(Start::NextPage, |s| s.0)
    }
}

/// The columns of a section, in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Columns {
    pub widths: Widths,
    /// How wide the pages are that widths of their own were made for. On others they keep their share.
    pub room: Option<f32>,
    /// A line between them.
    pub rule: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Widths {
    /// So many of the same width with so much space between them.
    Even(usize, f32),
    /// The width of each, and the space after it.
    Each(Vec<(f32, f32)>),
}

impl Widths {
    /// What the setup of a section says.
    pub fn of(setup: &El) -> Widths {
        let Some(e) = setup.get("w:cols") else { return Widths::Even(1, 36.0) };
        let n = |e: &El, a: &str| e.attr(a).and_then(twips);
        let own = |c: &El| Some((n(c, "w:w")?, n(c, "w:space").unwrap_or(0.0)));
        let each: Vec<_> = e.els().filter(|c| c.name == "w:col").filter_map(own).collect();
        if matches!(e.attr("w:equalWidth"), Some("0" | "false" | "off")) && !each.is_empty() {
            return Widths::Each(each);
        }
        let count = e.attr("w:num").and_then(|v| v.parse().ok()).unwrap_or(1);
        Widths::Even(count.clamp(1, MOST_COLUMNS), n(e, "w:space").unwrap_or(36.0))
    }

    /// How many there are.
    pub fn count(&self) -> usize {
        match self {
            Widths::Even(n, _) => *n,
            Widths::Each(all) => all.len(),
        }
    }

    /// The width of each column and the space after it, where there is so much room for all of them.
    pub fn over(&self, room: f32) -> Vec<(f32, f32)> {
        match self {
            Widths::Each(all) => all.clone(),
            Widths::Even(n, space) => {
                let wide = ((room - space * n.saturating_sub(1) as f32) / *n as f32).max(5.0);
                (0..*n).map(|i| (wide, if i + 1 < *n { *space } else { 0.0 })).collect()
            }
        }
    }
}

/// The most space between so many columns of the same width that leaves each of them its least width.
pub fn most_space(room: f32, count: usize) -> f32 {
    ((room - count as f32 * LEAST_COLUMN) / (count as f32 - 1.0).max(1.0)).max(0.0)
}

impl Columns {
    pub fn even(count: usize, space: f32) -> Columns {
        Columns { widths: Widths::Even(count, space), room: None, rule: false }
    }
    pub fn each(widths: &[(f32, f32)]) -> Columns {
        Columns { widths: Widths::Each(widths.to_vec()), room: None, rule: false }
    }
    pub fn made_for(self, room: f32) -> Columns {
        Columns { room: Some(room), ..self }
    }
}

/// Lines around the pages of a section.
#[derive(Clone, Debug, PartialEq)]
pub struct Borders {
    pub line: Line,
    /// Lines that are there already stay as they are. A side without one gets the line of another side, or
    /// this one when there is none.
    pub keep: bool,
    /// Where there is one: above, on the left, below and on the right.
    pub sides: [bool; 4],
    /// They are measured from the text, or else from the edge of the paper.
    pub from_text: bool,
    /// How far they are from there. Without one, lines stay as far as they are.
    pub space: Option<f32>,
    pub pages: BorderPages,
}

/// How far such lines are from the edge of the paper, and from the text, when nothing else is said.
pub const BORDERS_APART: [f32; 2] = [24.0, 4.0];

/// Which pages of a section have lines around them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderPages {
    All,
    First,
    NotFirst,
}

const BORDER_PAGES: [(BorderPages, &str); 3] =
    [(BorderPages::All, "allPages"), (BorderPages::First, "firstPage"), (BorderPages::NotFirst, "notFirstPage")];

impl BorderPages {
    /// The kind by its name in files.
    pub fn of(name: Option<&str>) -> BorderPages {
        BORDER_PAGES.iter().find(|p| Some(p.1) == name).map_or(BorderPages::All, |p| p.0)
    }
}

/// The number of a chapter in front of that of a page, as in 2-1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chapter {
    /// The level of the headings that the number comes from. The highest is 0.
    pub level: usize,
    /// What stands between the numbers.
    pub sign: char,
}

/// The signs that can stand after the number of a chapter, by their names in files.
pub const CHAPTER_SIGNS: [(char, &str); 5] =
    [('-', "hyphen"), ('.', "period"), (':', "colon"), ('—', "emDash"), ('–', "enDash")];

impl Chapter {
    /// Reads it from the setup of a section.
    pub fn of(s: &El) -> Option<Chapter> {
        let e = s.get("w:pgNumType")?;
        let level = e.attr("w:chapStyle")?.parse::<usize>().ok().filter(|n| (1..=9).contains(n))?;
        let sign = CHAPTER_SIGNS.iter().find(|s| Some(s.1) == e.attr("w:chapSep")).map_or('-', |s| s.0);
        Some(Chapter { level: level - 1, sign })
    }
}

/// A change to the pages of a section. Lengths are in points.
#[derive(Clone, Debug, PartialEq)]
pub enum PageChange {
    /// Width and height of the paper.
    Size(f32, f32),
    /// Lying on its long side, or standing on the short one. The margins turn with the paper.
    Landscape(bool),
    Margins(Edges<f32>),
    /// Room for the binding, next to the left margin.
    Gutter(f32),
    /// How far the header is from the top of the paper, and the footer from the bottom.
    HeaderFrom(f32),
    FooterFrom(f32),
    /// Another header and footer on the first page.
    FirstDiffers(bool),
    /// How pages are numbered, by the name in files, and the first number when it does not go on
    /// from the section before.
    Numbers(Arc<str>, Option<i32>),
    /// The number of the chapter in front of those numbers, or none.
    ChapterNumber(Option<Chapter>),
    /// Where the section begins.
    Start(Start),
    Columns(Columns),
    /// Where text stands on a page that it does not fill.
    Align(VAlign),
    /// Lines around the pages, or none.
    Borders(Option<Borders>),
    /// How the notes of one kind are numbered, and where they go. Where endnotes go holds for the whole document.
    Notes(NoteKind, NoteOptions),
    /// Other headers and footers on even pages. This one holds for the whole document.
    EvenDiffers(bool),
    /// Left and right change places on even pages, for two-sided printing, in the whole document.
    Mirrored(bool),
    /// The room for the binding is above the text and not beside it, in the whole document.
    GutterAtTop(bool),
    /// The room for the binding is next to the right margin of the first page.
    GutterOnRight(bool),
    /// The first column is on the right, and so is the binding.
    FromRight(bool),
}

/// The side of a page that it is bound at. In a book that is the side of the first page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Binding {
    #[default]
    Left,
    Right,
    Top,
}

impl Binding {
    /// The side of the page behind that one, which faces the next.
    pub fn mirrored(self) -> Binding {
        match self {
            Binding::Left => Binding::Right,
            Binding::Right => Binding::Left,
            Binding::Top => Binding::Top,
        }
    }
}

impl<T: Copy> Edges<T> {
    /// The same with left and right in each other's place.
    pub fn mirrored(self) -> Edges<T> {
        Edges { left: self.right, right: self.left, ..self }
    }
}

/// Paper to choose from: its name with the width and height in twentieths of a point.
pub const PAPERS: [(&str, (u32, u32)); 11] = [
    ("Letter", (12240, 15840)),
    ("Legal", (12240, 20160)),
    ("Executive", (10440, 15120)),
    ("Tabloid", (15840, 24480)),
    ("A3", (16838, 23811)),
    ("A4", (11906, 16838)),
    ("A5", (8391, 11906)),
    ("B4 (JIS)", (14570, 20636)),
    ("B5 (JIS)", (10319, 14571)),
    ("F4", (12189, 18709)),
    ("Folio", (12240, 18720)),
];

/// How page numbers can be written: the name in files.
pub const NUMBERINGS: [&str; 5] = ["decimal", "lowerLetter", "upperLetter", "lowerRoman", "upperRoman"];

/// The largest and the smallest side that Word allows.
pub const PAPER_RANGE: (f32, f32) = (7.2, 1584.0);

/// Less room for text than this is of no use.
const LEAST_ROOM: f32 = 28.0;
/// The narrowest column that Word allows, and the most of them.
pub const LEAST_COLUMN: f32 = 36.0;
pub const MOST_COLUMNS: usize = 45;

/// What is known about a page before it is changed.
struct Now {
    size: (f32, f32),
    margins: Edges<f32>,
    gutter: f32,
    /// The gutter is above the text and not beside it.
    above: bool,
}

impl Now {
    fn of(s: &El, above: bool) -> Now {
        let n = |el: &str, attr: &str, or: f32| s.get(el).and_then(|e| twips(e.attr(attr)?)).unwrap_or(or);
        let m = |attr: &str| n("w:pgMar", attr, 72.0);
        Now {
            size: (n("w:pgSz", "w:w", 612.0), n("w:pgSz", "w:h", 792.0)),
            margins: Edges { top: m("w:top"), left: m("w:left"), bottom: m("w:bottom"), right: m("w:right") },
            gutter: n("w:pgMar", "w:gutter", 0.0),
            above,
        }
    }
    /// The width and height that are left for text.
    fn room(&self) -> (f32, f32) {
        let m = &self.margins;
        let (wide, high) = if self.above { (0.0, self.gutter) } else { (self.gutter, 0.0) };
        (self.size.0 - m.left - m.right - wide, self.size.1 - m.top.abs() - m.bottom.abs() - high)
    }
}

/// How wide the text is around a paragraph: the column of its section, or the table cell that it is in.
pub(crate) fn text_width(snap: &Snapshot, id: NodeId) -> f32 {
    let blocks = &snap.body().blocks;
    let from = blocks.iter().position(|b| b.holds(id)).unwrap_or(0);
    let (mut cell, mut inside) = (None, &blocks[from..]);
    while let Some(Block::Group(g)) = inside.iter().find(|b| b.holds(id)) {
        let width = g.props.el("tcW").filter(|w| g.kind == GroupKind::Cell && w.attr("w:type") == Some("dxa"));
        cell = width.and_then(|w| twips(w.attr("w:w")?)).or(cell);
        inside = &g.kids;
    }
    if let Some(width) = cell {
        // Less the usual space on both sides of the text in a cell.
        return width - 10.8;
    }
    let setup = blocks[from..].iter().find_map(|b| match b {
        Block::Section(s) => parse_fragment(&s.xml).ok(),
        b => b.find_para(&mut |p| p.props.el("sectPr")),
    });
    let setup = setup.unwrap_or_else(|| El::new("w:sectPr"));
    first_width(&setup, snap.gutter_at_top())
}

/// How wide the first column is on pages like these.
fn first_width(setup: &El, above: bool) -> f32 {
    Widths::of(setup).over(Now::of(setup, above).room().0)[0].0
}

/// The element with this name inside a page setup, made when there is none.
pub(crate) fn part<'a>(s: &'a mut El, name: &str) -> &'a mut El {
    if s.get(name).is_none() {
        let mut new = El::new(name);
        if name == "w:pgMar" {
            // The standard asks for all of them.
            let usual = [("top", 1440), ("right", 1440), ("bottom", 1440), ("left", 1440)];
            for (side, v) in usual.into_iter().chain([("header", 720), ("footer", 720), ("gutter", 0)]) {
                new.set(&format!("w:{side}"), v);
            }
        }
        order::place(s, new, order::SECTPR);
    }
    s.get_mut(name).expect("it was just put there")
}

fn set_size(s: &mut El, (w, h): (f32, f32)) {
    let e = part(s, "w:pgSz");
    e.set("w:w", twentieths(w));
    e.set("w:h", twentieths(h));
    // The number of a paper in the printer says nothing about another one.
    e.unset("w:code");
    if w > h { e.set("w:orient", "landscape") } else { e.unset("w:orient") }
}

fn set_margins(s: &mut El, m: &Edges<f32>) {
    let e = part(s, "w:pgMar");
    for (side, v) in [("w:top", m.top), ("w:right", m.right), ("w:bottom", m.bottom), ("w:left", m.left)] {
        e.set(side, twentieths(v));
    }
}

fn switch(s: &mut El, name: &str, on: bool) {
    s.kids.retain(|k| !matches!(k, Node::El(e) if e.name == name));
    if on {
        order::place(s, El::new(name), order::SECTPR);
    }
}

/// Puts an element that says one thing in the place of the one that is there, or takes that away.
fn put_val(s: &mut El, name: &str, val: Option<&str>) {
    s.kids.retain(|k| !matches!(k, Node::El(e) if e.name == name));
    if let Some(v) = val {
        order::place(s, El::new(name).with("w:val", v), order::SECTPR);
    }
}

pub(crate) fn set_start(s: &mut El, start: Start) {
    // A new page needs no words.
    let name = STARTS.iter().find(|k| k.0 == start && start != Start::NextPage).map(|k| k.1);
    put_val(s, "w:type", name);
}

fn set_columns(s: &mut El, c: &Columns, room: f32) {
    let e = part(s, "w:cols");
    e.kids.clear();
    let (count, space) = match &c.widths {
        Widths::Even(n, space) => (*n, *space),
        Widths::Each(all) => (all.len(), all.first().map_or(0.0, |c| c.1)),
    };
    // For one column the space means nothing.
    if count > 1 {
        e.set("w:space", twentieths(space));
    }
    let mut say = |name: &str, value: Option<usize>| match value {
        Some(v) => e.set(name, v),
        None => e.unset(name),
    };
    say("w:num", (count > 1).then_some(count));
    say("w:sep", c.rule.then_some(1));
    let each = if let Widths::Each(all) = &c.widths { &all[..] } else { &[] };
    let share = c.room.map_or(1.0, |r| room.max(1.0) / r.max(1.0));
    say("w:equalWidth", (!each.is_empty()).then_some(0));
    for (i, (wide, space)) in each.iter().enumerate() {
        let mut col = El::new("w:col").with("w:w", twentieths(*wide * share));
        if i + 1 < each.len() {
            col.set("w:space", twentieths(*space * share));
        }
        e.kids.push(Node::El(col));
    }
}

fn set_borders(s: &mut El, borders: Option<&Borders>) {
    let old = s.get("w:pgBorders").cloned();
    s.kids.retain(|k| !matches!(k, Node::El(e) if e.name == "w:pgBorders"));
    let Some(f) = borders.filter(|f| f.sides.contains(&true)) else { return };
    let mut new = old.clone().unwrap_or_else(|| El::new("w:pgBorders"));
    new.kids.clear();
    let mut say = |name: &str, value: Option<&str>| match value {
        Some(v) => new.set(name, v),
        None => new.unset(name),
    };
    // All of them need no words.
    let pages = BORDER_PAGES.iter().find(|p| p.0 == f.pages && f.pages != BorderPages::All).map(|p| p.1);
    say("w:display", pages);
    say("w:offsetFrom", (!f.from_text).then_some("page"));
    for (name, _) in ["w:top", "w:left", "w:bottom", "w:right"].iter().zip(f.sides).filter(|(_, on)| *on) {
        // A side that had none gets the line of another one.
        let there = old.as_ref().and_then(|o| o.get(name).or_else(|| o.els().next()));
        let apart = there.and_then(|e| e.attr("w:space")?.parse().ok());
        let apart = f.space.or(apart).unwrap_or(BORDERS_APART[usize::from(f.from_text)]);
        let mut line = match there {
            Some(e) if f.keep => e.clone(),
            _ => f.line.element(name, apart),
        };
        line.name = name.to_string();
        line.set("w:space", format!("{apart:.0}"));
        new.kids.push(Node::El(line));
    }
    order::place(s, new, order::SECTPR);
}

impl PageChange {
    /// Whether it holds for the whole document, whatever part it is meant for.
    pub fn is_for_all(&self) -> bool {
        matches!(self, PageChange::EvenDiffers(_) | PageChange::Mirrored(_) | PageChange::GutterAtTop(_))
    }

    fn apply(&self, s: &mut El, above: bool) {
        let now = Now::of(s, above);
        match self {
            PageChange::Size(w, h) => set_size(s, (*w, *h)),
            PageChange::Landscape(wide) => {
                let (w, h) = now.size;
                if (w > h) == *wide {
                    return;
                }
                set_size(s, (h, w));
                let m = now.margins;
                let (top, bottom) = (m.top.abs(), m.bottom.abs());
                let turned = match wide {
                    true => Edges { top: m.left, right: top, bottom: m.right, left: bottom },
                    false => Edges { left: m.top.abs(), top: m.right, right: m.bottom.abs(), bottom: m.left },
                };
                set_margins(s, &turned);
            }
            PageChange::Margins(m) => set_margins(s, m),
            PageChange::Gutter(g) => part(s, "w:pgMar").set("w:gutter", twentieths(*g)),
            PageChange::HeaderFrom(d) => part(s, "w:pgMar").set("w:header", twentieths(*d)),
            PageChange::FooterFrom(d) => part(s, "w:pgMar").set("w:footer", twentieths(*d)),
            PageChange::FirstDiffers(on) => switch(s, "w:titlePg", *on),
            PageChange::Numbers(format, start) => {
                let format = Some(&**format).filter(|f| *f != "decimal");
                set_numbers(s, [("w:fmt", format), ("w:start", start.map(|n| n.to_string()).as_deref())]);
            }
            PageChange::ChapterNumber(c) => {
                let level = c.map(|c| (c.level + 1).to_string());
                let sign = c.and_then(|c| CHAPTER_SIGNS[1..].iter().find(|s| s.0 == c.sign)).map(|s| s.1);
                set_numbers(s, [("w:chapStyle", level.as_deref()), ("w:chapSep", sign)]);
            }
            PageChange::Start(start) => set_start(s, *start),
            PageChange::Columns(c) => set_columns(s, c, now.room().0),
            PageChange::Align(at) => {
                let name = match at {
                    VAlign::Top => None,
                    VAlign::Center => Some("center"),
                    VAlign::Bottom => Some("bottom"),
                };
                put_val(s, "w:vAlign", name);
            }
            PageChange::Borders(f) => set_borders(s, f.as_ref()),
            PageChange::Notes(kind, o) => o.write(s, *kind),
            PageChange::GutterOnRight(on) => switch(s, "w:rtlGutter", *on),
            PageChange::FromRight(on) => {
                switch(s, "w:bidi", *on);
                switch(s, "w:rtlGutter", *on);
            }
            PageChange::EvenDiffers(_) | PageChange::Mirrored(_) | PageChange::GutterAtTop(_) => {}
        }
        fit_columns(s, now.room().0, above);
    }
}

/// Says how pages are numbered. Without anything left to say, nothing is said.
fn set_numbers(s: &mut El, says: [(&str, Option<&str>); 2]) {
    let e = part(s, "w:pgNumType");
    for (name, value) in says {
        match value {
            Some(v) => e.set(name, v),
            None => e.unset(name),
        }
    }
    if e.attrs.is_empty() {
        s.kids.retain(|k| !matches!(k, Node::El(e) if e.name == "w:pgNumType"));
    }
}

/// How wide the narrowest column is, if there are several.
fn narrowest(s: &El, room: f32) -> Option<f32> {
    let all = Widths::of(s).over(room);
    if all.len() > 1 { all.into_iter().map(|c| c.0).min_by(f32::total_cmp) } else { None }
}

/// Fails when there is too little room for text, or in a column. `before` is how wide the narrowest one was.
fn has_room(s: &El, above: bool, before: Option<f32>) -> Result<()> {
    let (w, h) = Now::of(s, above).room();
    if w < LEAST_ROOM || h < LEAST_ROOM {
        return Err(Error::Edit("the margins leave no room for text".into()));
    }
    let least = before.map_or(LEAST_COLUMN, |b| b.min(LEAST_COLUMN)) - 0.1;
    if narrowest(s, w).is_some_and(|n| n < least) {
        return Err(Error::Edit("the columns would be too narrow".into()));
    }
    Ok(())
}

/// Columns whose widths were set one by one keep their share of the room for text when that changes.
fn fit_columns(s: &mut El, was: f32, above: bool) {
    let factor = Now::of(s, above).room().0.max(1.0) / was.max(1.0);
    let Some(cols) = s.get_mut("w:cols").filter(|_| (factor - 1.0).abs() > 0.001) else { return };
    for c in cols.els_mut().filter(|c| c.name == "w:col") {
        for a in ["w:w", "w:space"] {
            if let Some(v) = c.attr(a).and_then(twips) {
                c.set(a, twentieths(v * factor));
            }
        }
    }
}

/// Where the setup of a section is kept.
enum Place {
    /// In the paragraph that ends the section.
    Para(NodeId),
    /// In a block of its own at the end of the body.
    End(NodeId),
    /// Nowhere yet: it goes after this block, the last one.
    After(NodeId),
}

impl Editor<'_> {
    fn setup(&mut self, section: NodeId) -> Result<(El, Place)> {
        if let Some(e) = self.para(section).ok().and_then(|p| p.props.el("sectPr")) {
            return Ok((e, Place::Para(section)));
        }
        let last = self.last_block(section)?;
        Ok(match self.raw(last)? {
            Some(xml) if xml.starts_with("<w:sectPr") => (parse_fragment(&xml)?, Place::End(last)),
            _ => (El::new("w:sectPr"), Place::After(last)),
        })
    }

    /// How the pages of a section are set up.
    pub(crate) fn setup_of(&mut self, section: NodeId) -> Result<El> {
        Ok(self.setup(section)?.0)
    }

    pub(crate) fn change_setup(&mut self, section: NodeId, f: impl FnOnce(&mut El) -> Result<()>) -> Result<()> {
        let (mut e, place) = self.setup(section)?;
        f(&mut e)?;
        let xml = e.to_string();
        match place {
            Place::Para(id) => self.set_prop(id, "sectPr", Some(&xml)),
            Place::End(id) => self.set_shell(id, &xml),
            Place::After(id) => self.insert_xml(id, true, &xml).map(drop),
        }
    }

    /// Changes the pages of a section, which goes by the node that ends it.
    pub fn change_page(&mut self, section: NodeId, changes: &[PageChange]) -> Result<()> {
        let was = self.binds_above()?;
        for c in changes {
            match c {
                PageChange::EvenDiffers(on) => self.set_switch("evenAndOddHeaders", *on)?,
                PageChange::Mirrored(on) => self.set_switch("mirrorMargins", *on)?,
                PageChange::GutterAtTop(on) => self.set_switch("gutterAtTop", *on)?,
                PageChange::Notes(NoteKind::End, o) => self.place_endnotes(o.place)?,
                _ => {}
            }
        }
        let above = self.binds_above()?;
        if above != was {
            for s in self.sections(section)? {
                let mut widths = (0.0, 0.0);
                self.change_setup(s, |e| {
                    let room = Now::of(e, was).room().0;
                    widths.0 = first_width(e, was);
                    fit_columns(e, room, above);
                    widths.1 = first_width(e, above);
                    has_room(e, above, narrowest(e, room))
                })?;
                self.fit_contents(s, widths)?;
            }
        }
        if changes.iter().all(PageChange::is_for_all) {
            return Ok(());
        }
        let mut widths = (0.0, 0.0);
        self.change_setup(section, |e| {
            widths.0 = first_width(e, above);
            // Columns that were too narrow before are no reason to refuse something else.
            let set = changes.iter().any(|c| matches!(c, PageChange::Columns(_)));
            let before = narrowest(e, Now::of(e, above).room().0).filter(|_| !set);
            changes.iter().for_each(|c| c.apply(e, above));
            widths.1 = first_width(e, above);
            has_room(e, above, before)
        })?;
        self.fit_contents(section, widths)
    }

    /// Keeps the page numbers of the lists in a section, such as a table of contents, at the right side of its text,
    /// which was so wide before and is so wide now.
    fn fit_contents(&mut self, section: NodeId, (was, now): (f32, f32)) -> Result<()> {
        let (was, by) = ((was * 20.0).round() as i32, ((now - was) * 20.0).round() as i32);
        if by == 0 {
            return Ok(());
        }
        let snap = self.snapshot().clone();
        let body = snap.body();
        let paras = body.paras();
        for f in body.fields().iter().filter(|f| is_filled(&f.name())) {
            let from = paras.iter().skip_while(|p| p.id != f.range.start.para);
            let mut done = false;
            // An index with columns has a section of its own in it.
            let mut within = None;
            for p in from.take_while(|p| !std::mem::replace(&mut done, p.id == f.range.end.para)) {
                let ends = match within {
                    Some(end) => end,
                    None => self.section_end(p.id)?,
                };
                let props = self.para(p.id)?.props.clone();
                within = (!props.has("sectPr")).then_some(ends);
                let Some(mut tabs) = props.el("tabs").filter(|_| ends == section) else { continue };
                let place = |e: &El| e.attr("w:pos").and_then(|v| v.parse::<i32>().ok());
                let at_side = |e: &El| place(e).filter(|at| at.abs_diff(was) <= 20);
                let last = tabs.els_mut().filter(|e| e.attr("w:val") == Some("right")).last();
                if let Some((e, at)) = last.and_then(|e| at_side(e).map(|at| (e, at))) {
                    e.set("w:pos", at.saturating_add(by));
                    self.set_prop(p.id, "tabs", Some(&tabs.to_string()))?;
                }
            }
        }
        Ok(())
    }

    /// Whether the room for the binding is above the text, also when this edit has just moved it.
    fn binds_above(&self) -> Result<bool> {
        Ok(self.has_switch("gutterAtTop")? && !self.has_switch("mirrorMargins")?)
    }

    fn has_switch(&self, name: &str) -> Result<bool> {
        let xml = self.setting(name).map(|xml| parse_fragment(&xml)).transpose()?;
        Ok(on(xml.as_ref()).unwrap_or(false))
    }

    /// Turns something in the settings of the document on or off.
    pub(crate) fn set_switch(&mut self, name: &str, on: bool) -> Result<()> {
        match on {
            true => self.define("settings", name, Some(&format!("<w:{name}/>"))),
            false if self.setting(name).is_some() => self.define("settings", name, None),
            false => Ok(()),
        }
    }

    /// Gives a section a header or footer with one empty paragraph, and returns that paragraph.
    pub fn add_margin(&mut self, section: NodeId, footer: bool, which: Which) -> Result<NodeId> {
        let (kind, root) = if footer { ("footer", "w:ftr") } else { ("header", "w:hdr") };
        let above = self.binds_above()?;
        let width = Now::of(&self.setup(section)?.0, above).room().0;
        let style = self.margin_style(kind, width)?;
        let (rel, first) =
            self.add_story(kind, root, &format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr></w:p>"))?;
        self.refer(section, footer, which, Some(&rel))?;
        Ok(first)
    }

    /// The id of the style for headers or footers, which the document gets when it has none.
    fn margin_style(&mut self, name: &str, width: f32) -> Result<String> {
        let f = Formats::new(self.snapshot());
        if let Some(s) = f.named(name) {
            return Ok(s.id.to_string());
        }
        let mut d = StyleDraft::usual(&f, name).ok_or_else(|| Error::Edit(format!("there is no style “{name}”")))?;
        // The middle and the right edge of the text as it is on this paper.
        let tab = |kind: &str, at: f32| format!("<w:tab w:val=\"{kind}\" w:pos=\"{}\"/>", twentieths(at));
        let tabs = format!("<w:tabs>{}{}</w:tabs>", tab("center", width / 2.0), tab("right", width));
        d.para = d.para.with("tabs", Some(&tabs));
        self.keep_style(&d).map(|id| id.to_string())
    }

    /// Inserts a field, such as a page number, with the text that it shows for now.
    pub fn insert_field(&mut self, pos: Pos, code: &str, shown: &str, props: Option<&Props>) -> Result<Pos> {
        let props = match props {
            Some(p) => p.clone(),
            None => self.typing_props(pos)?,
        };
        self.insert_items(pos, &field_items(code, shown, &props, &props))
    }

    /// Ends the page at `pos` and returns the start of what follows on the next one.
    pub fn break_page(&mut self, pos: Pos) -> Result<Pos> {
        let at = self.insert_object(pos, ObjKind::InRun, PAGE_BREAK)?;
        self.split(at)
    }
}
