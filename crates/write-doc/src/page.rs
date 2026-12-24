//! Page setup: the paper, its margins, and the headers and footers that stand in them.
use crate::{
    Editor, Error, Result, StyleDraft,
    edit::Pos,
    format::{Edges, Formats, twips},
    model::{NodeId, OBJECT, Obj, ObjKind, Props},
    order,
    store::Item,
    xml::{El, Node, parse_fragment},
};
use std::sync::Arc;

/// What ends a page in the middle of a section.
pub const PAGE_BREAK: &str = "<w:br w:type=\"page\"/>";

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
    fn name(self) -> &'static str {
        match self {
            Which::Default => "default",
            Which::First => "first",
            Which::Even => "even",
        }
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
    /// Other headers and footers on even pages. This one holds for the whole document.
    EvenDiffers(bool),
    /// Left and right change places on even pages, for two-sided printing, in the whole document.
    Mirrored(bool),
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

fn twentieths(points: f32) -> String {
    format!("{:.0}", points * 20.0)
}

/// What is known about a page before it is changed.
struct Now {
    size: (f32, f32),
    margins: Edges<f32>,
    gutter: f32,
}

impl Now {
    fn of(s: &El) -> Now {
        let n = |el: &str, attr: &str, or: f32| s.get(el).and_then(|e| twips(e.attr(attr)?)).unwrap_or(or);
        let m = |attr: &str| n("w:pgMar", attr, 72.0);
        Now {
            size: (n("w:pgSz", "w:w", 612.0), n("w:pgSz", "w:h", 792.0)),
            margins: Edges { top: m("w:top"), left: m("w:left"), bottom: m("w:bottom"), right: m("w:right") },
            gutter: n("w:pgMar", "w:gutter", 0.0),
        }
    }
    /// The width and height that are left for text.
    fn room(&self) -> (f32, f32) {
        let m = &self.margins;
        (self.size.0 - m.left - m.right - self.gutter, self.size.1 - m.top.abs() - m.bottom.abs())
    }
}

/// The element with this name inside a page setup, made when there is none.
fn part<'a>(s: &'a mut El, name: &str) -> &'a mut El {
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

impl PageChange {
    fn apply(&self, s: &mut El) {
        let now = Now::of(s);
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
                let e = part(s, "w:pgNumType");
                if &**format == "decimal" {
                    e.unset("w:fmt")
                } else {
                    e.set("w:fmt", format)
                }
                match start {
                    Some(n) => e.set("w:start", n),
                    None => e.unset("w:start"),
                }
                if e.attrs.is_empty() {
                    s.kids.retain(|k| !matches!(k, Node::El(e) if e.name == "w:pgNumType"));
                }
            }
            PageChange::EvenDiffers(_) | PageChange::Mirrored(_) => {}
        }
        fit_columns(s, now.room().0);
    }
}

/// Columns whose widths were set one by one keep their share of the text when that gets wider.
fn fit_columns(s: &mut El, was: f32) {
    let factor = Now::of(s).room().0.max(1.0) / was.max(1.0);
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

    fn change_setup(&mut self, section: NodeId, f: impl FnOnce(&mut El) -> Result<()>) -> Result<()> {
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
        for c in changes {
            match c {
                PageChange::EvenDiffers(on) => self.set_switch("evenAndOddHeaders", *on)?,
                PageChange::Mirrored(on) => self.set_switch("mirrorMargins", *on)?,
                _ => {}
            }
        }
        if changes.iter().all(|c| matches!(c, PageChange::EvenDiffers(_) | PageChange::Mirrored(_))) {
            return Ok(());
        }
        self.change_setup(section, |e| {
            changes.iter().for_each(|c| c.apply(e));
            let (w, h) = Now::of(e).room();
            if w < LEAST_ROOM || h < LEAST_ROOM {
                return Err(Error::Edit("the margins leave no room for text".into()));
            }
            Ok(())
        })
    }

    /// Turns something in the settings of the document on or off.
    fn set_switch(&mut self, name: &str, on: bool) -> Result<()> {
        let there = self.snapshot().settings.get(name).is_some();
        match on {
            true => self.define("settings", name, Some(&format!("<w:{name}/>"))),
            false if there => self.define("settings", name, None),
            false => Ok(()),
        }
    }

    /// Gives a section a header or footer with one empty paragraph, and returns that paragraph.
    pub fn add_margin(&mut self, section: NodeId, footer: bool, which: Which) -> Result<NodeId> {
        let (kind, root) = if footer { ("footer", "w:ftr") } else { ("header", "w:hdr") };
        let width = Now::of(&self.setup(section)?.0).room().0;
        let style = self.margin_style(kind, width)?;
        let (rel, first) =
            self.add_story(kind, root, &format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr></w:p>"))?;
        self.change_setup(section, |e| {
            let name = format!("w:{kind}Reference");
            let same = |k: &El| k.name == name && Which::of(k.attr("w:type")) == which;
            e.kids.retain(|k| !matches!(k, Node::El(k) if same(k)));
            order::place(e, El::new(&name).with("w:type", which.name()).with("r:id", &rel), order::SECTPR);
            Ok(())
        })?;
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
        let object = |xml: String| {
            let obj = Some(Obj { kind: ObjKind::InRun, xml: xml.into() });
            Item { ch: OBJECT, props: props.clone(), obj }
        };
        let char = |kind: &str| object(format!("<w:fldChar w:fldCharType=\"{kind}\"/>"));
        let code = object(format!("<w:instrText xml:space=\"preserve\"> {code} </w:instrText>"));
        let at = self.insert_items(pos, &[char("begin"), code, char("separate")])?;
        let at = self.insert_text(at, shown, Some(&props))?;
        self.insert_items(at, &[char("end")])
    }

    /// Ends the page at `pos` and returns the start of what follows on the next one.
    pub fn break_page(&mut self, pos: Pos) -> Result<Pos> {
        let at = self.insert_object(pos, ObjKind::InRun, PAGE_BREAK)?;
        self.split(at)
    }
}
