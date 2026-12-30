//! Page setup: the size of the paper, its margins and columns, and which headers it shows.
use crate::object::Rect;
use std::{collections::HashMap, sync::Arc};
use write_doc::page::Widths;
pub use write_doc::{Binding, Chapter, Start, Which, page::BorderPages};
use write_doc::{
    Snapshot,
    format::{Border, Edges, Formats, VAlign},
    model::{Block, NodeId},
    xml::{El, parse_fragment},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// The node that ends the section: a paragraph, or the setup at the end of the document.
    pub id: NodeId,
    /// Blocks of the body that belong to it.
    pub blocks: std::ops::Range<usize>,
    /// The same as the layout counts them: what is in a content control one by one, and only what is on the
    /// pages, which for the last section is the endnotes too.
    pub(crate) items: std::ops::Range<usize>,
    pub start: Start,
    pub size: (f32, f32),
    pub margins: Edges<f32>,
    /// A negative margin in the file means that headers never push the text (HD-04).
    pub fixed: (bool, bool),
    /// Extra room for the binding, and where that is.
    pub gutter: f32,
    pub binding: Binding,
    pub header: f32,
    pub footer: f32,
    /// Width of each column and the space after it.
    pub columns: Vec<(f32, f32)>,
    /// They were not given widths one by one, but share the room.
    pub even: bool,
    /// Whether a line is drawn between columns.
    pub rule: bool,
    /// Parts by kind, with those taken over from earlier sections filled in.
    pub headers: HashMap<Which, String>,
    pub footers: HashMap<Which, String>,
    /// Headers this section sets itself. The others follow the section before.
    pub own: Vec<(bool, Which)>,
    pub first_differs: bool,
    pub number_start: Option<i32>,
    pub number_format: Arc<str>,
    /// The number of the chapter in front of that of the page.
    pub chapter: Option<Chapter>,
    /// Distance between the lines of the grid, when it is in use.
    pub grid: Option<f32>,
    pub valign: VAlign,
    pub borders: PageBorders,
    pub bidi: bool,
}

/// The lines around the pages of a section.
#[derive(Clone, Debug, PartialEq)]
pub struct PageBorders {
    pub lines: Edges<Option<Border>>,
    /// They are measured from the text and not from the edge of the paper.
    pub from_text: bool,
    pub pages: BorderPages,
    pub behind: bool,
}

impl PageBorders {
    /// Whether a page has them. `first` says that the section begins with it.
    pub(crate) fn on(&self, first: bool) -> bool {
        match self.pages {
            BorderPages::All => true,
            BorderPages::First => first,
            BorderPages::NotFirst => !first,
        }
    }
}

impl Section {
    /// Whether both look the same, wherever they are in the text.
    pub(crate) fn alike(&self, other: &Section) -> bool {
        let (blocks, items) = (self.blocks.clone(), self.items.clone());
        *self == Section { blocks, items, ..other.clone() }
    }
    /// Whether their pages look the same. How a section begins is no part of that.
    pub fn same_pages(&self, other: &Section) -> bool {
        let Section { id, start, number_start, first_differs, own, even, .. } = self.clone();
        self.alike(&Section { id, start, number_start, first_differs, own, even, ..other.clone() })
    }
    /// The same on a page where left and right change places.
    pub(crate) fn mirrored(&self) -> Section {
        Section { margins: self.margins.mirrored(), binding: self.binding.mirrored(), ..self.clone() }
    }
    /// Which header and footer a page has. `first` says whether it begins the section.
    pub(crate) fn which(&self, first: bool, number: i32, formats: &Formats) -> Which {
        if first && self.first_differs {
            Which::First
        } else if formats.even_odd && number % 2 == 0 {
            Which::Even
        } else {
            Which::Default
        }
    }
    /// The margins with the room for the binding.
    pub fn edges(&self) -> Edges<f32> {
        let m = self.margins;
        match self.binding {
            Binding::Left => Edges { left: m.left + self.gutter, ..m },
            Binding::Right => Edges { right: m.right + self.gutter, ..m },
            Binding::Top => Edges { top: m.top + self.gutter, ..m },
        }
    }
    /// The margins as the file has them: negative where headers never push the text.
    pub fn margins_told(&self) -> Edges<f32> {
        let sign = |v: f32, fixed: bool| if fixed { -v } else { v };
        let m = self.margins;
        Edges { top: sign(m.top, self.fixed.0), bottom: sign(m.bottom, self.fixed.1), ..m }
    }
    /// The area between the margins, before headers push it.
    pub fn body(&self) -> Rect {
        let ((w, h), m) = (self.size, self.edges());
        Rect::new(m.left, m.top, (w - m.left - m.right).max(10.0), (h - m.top - m.bottom).max(10.0))
    }
    /// Left edge and width of a column.
    pub fn column(&self, n: usize) -> (f32, f32) {
        let body = self.body();
        let before: f32 = self.columns[..n].iter().map(|(w, s)| w + s).sum();
        let w = self.columns[n].0;
        // Columns of right-to-left sections start on the right.
        (if self.bidi { body.right() - before - w } else { body.x + before }, w)
    }
}

/// Splits the body into sections. There is always at least one.
pub fn sections(snap: &Snapshot, formats: &Formats) -> Vec<Section> {
    let body = &snap.body().blocks;
    let mut out: Vec<Section> = Vec::new();
    let mut from = 0;
    let mut add = |id: NodeId, e: &El, range: std::ops::Range<usize>| {
        let next = read(id, e, range, snap, formats, out.last());
        out.push(next);
    };
    for (i, b) in body.iter().enumerate() {
        match b {
            Block::Section(r) => {
                if let Ok(e) = parse_fragment(&r.xml) {
                    add(r.id, &e, from..i + 1);
                    from = i + 1;
                }
            }
            _ => {
                let mut found = None;
                b.each_para(&mut |p| {
                    if let Some(e) = p.props.el("sectPr") {
                        found = Some((p.id, e));
                    }
                });
                if let Some((id, e)) = found {
                    add(id, &e, from..i + 1);
                    from = i + 1;
                }
            }
        }
    }
    if from < body.len() || out.is_empty() {
        // A file can have no text at all, and still has a page.
        let id = body.last().map_or(NodeId::NONE, Block::id);
        let next = read(id, &El::new("w:sectPr"), from..body.len(), snap, formats, out.last());
        out.push(next);
    }
    out
}

fn read(
    id: NodeId,
    e: &El,
    blocks: std::ops::Range<usize>,
    snap: &Snapshot,
    formats: &Formats,
    before: Option<&Section>,
) -> Section {
    let tw = |el: &str, attr: &str| write_doc::format::twips(e.get(el)?.attr(attr)?);
    let on = |name: &str| e.get(name).is_some_and(|x| !matches!(x.val(), Some("0" | "false" | "off")));
    let size = (tw("w:pgSz", "w:w").unwrap_or(612.0).max(20.0), tw("w:pgSz", "w:h").unwrap_or(792.0).max(20.0));
    let m = |a: &str, base: f32| tw("w:pgMar", a).unwrap_or(base);
    let (top, bottom) = (m("w:top", 72.0), m("w:bottom", 72.0));
    let gutter = m("w:gutter", 0.0);
    let margins = Edges { top: top.abs(), left: m("w:left", 72.0), bottom: bottom.abs(), right: m("w:right", 72.0) };
    let beside = if formats.gutter_at_top { 0.0 } else { gutter };
    let width = (size.0 - margins.left - margins.right - beside).max(10.0);
    let cols = e.get("w:cols");
    let widths = Widths::of(e);
    let even = matches!(widths, Widths::Even(..));
    let columns = widths.over(width);
    let mut headers = before.map_or_else(HashMap::new, |b| b.headers.clone());
    let mut footers = before.map_or_else(HashMap::new, |b| b.footers.clone());
    let mut own = Vec::new();
    for r in e.els().filter(|r| matches!(r.name.as_str(), "w:headerReference" | "w:footerReference")) {
        let which = Which::of(r.attr("w:type"));
        let Some(rel) = r.attr("r:id").and_then(|i| snap.rel(&snap.body().part, i)) else { continue };
        let footer = r.name == "w:footerReference";
        own.push((footer, which));
        (if footer { &mut footers } else { &mut headers }).insert(which, rel.target.clone());
    }
    let borders = e.get("w:pgBorders");
    Section {
        id,
        blocks,
        items: 0..0,
        start: Start::of(e.get("w:type").and_then(El::val)),
        size,
        margins,
        fixed: (top < 0.0, bottom < 0.0),
        gutter,
        binding: match (formats.gutter_at_top, on("w:rtlGutter")) {
            (true, _) => Binding::Top,
            (_, true) => Binding::Right,
            _ => Binding::Left,
        },
        header: m("w:header", 36.0),
        footer: m("w:footer", 36.0),
        columns,
        even,
        rule: cols.and_then(|c| c.attr("w:sep")).is_some_and(|v| matches!(v, "1" | "true" | "on")),
        headers,
        footers,
        own,
        first_differs: on("w:titlePg"),
        number_start: e.get("w:pgNumType").and_then(|p| p.attr("w:start")?.parse().ok()),
        number_format: e.get("w:pgNumType").and_then(|p| p.attr("w:fmt")).unwrap_or("decimal").into(),
        chapter: Chapter::of(e),
        // LH-12: the distance alone does not switch the grid on.
        grid: e
            .get("w:docGrid")
            .filter(|g| matches!(g.attr("w:type"), Some("lines" | "linesAndChars" | "snapToChars")))
            .and_then(|_| tw("w:docGrid", "w:linePitch")),
        valign: match e.get("w:vAlign").and_then(El::val) {
            Some("center") => VAlign::Center,
            Some("bottom") => VAlign::Bottom,
            _ => VAlign::Top,
        },
        borders: PageBorders {
            lines: formats.page_borders(borders),
            from_text: borders.and_then(|b| b.attr("w:offsetFrom")) != Some("page"),
            pages: BorderPages::of(borders.and_then(|b| b.attr("w:display"))),
            behind: borders.and_then(|b| b.attr("w:zOrder")) == Some("back"),
        },
        bidi: on("w:bidi"),
    }
}
