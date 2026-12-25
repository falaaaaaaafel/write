//! Documents for tests, and what can be seen of them on the pages.
#![allow(dead_code)]
use std::path::Path;
use write_doc::format::{Border, Rgb};
use write_doc::{Document, Paper, package::Package, xml::namespace};
use write_layout::{
    Area, Engine, Layout, Rect, What,
    draw::{self, Canvas, Inside, Letter},
    fonts::Fonts,
    line::ParaBox,
    object::{Image, Shape},
};

/// A4 with margins of an inch, Arial 10, and only what `body` adds.
pub fn open(body: &str) -> Document {
    open_with(&[], body)
}

pub fn open_with(parts: &[(&str, &str, String)], body: &str) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r", "wp", "a", "wps"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    let styles = "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:sz w:val=\"20\"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>";
    p.set("word/styles.xml", format!("<w:styles{ns}>{styles}</w:styles>").into_bytes());
    let mut rels = String::from_utf8(p.get("word/_rels/document.xml.rels").unwrap().to_vec()).unwrap();
    let mut types = String::from_utf8(p.get("[Content_Types].xml").unwrap().to_vec()).unwrap();
    for (n, (name, kind, xml)) in parts.iter().enumerate() {
        let root = xml[1..].split(['>', ' ']).next().unwrap().to_string();
        let there = p.get(&format!("word/{name}")).is_some();
        p.set(&format!("word/{name}"), xml.replacen(&root, &format!("{root}{ns}"), 1).into_bytes());
        if there {
            continue;
        }
        let base = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        rels = rels.replace(
            "</Relationships>",
            &format!("<Relationship Id=\"rIdT{n}\" Type=\"{base}/{kind}\" Target=\"{name}\"/></Relationships>"),
        );
        types = types.replace(
            "</Types>",
            &format!("<Override PartName=\"/word/{name}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml\"/></Types>"),
        );
    }
    p.set("word/_rels/document.xml.rels", rels.into_bytes());
    p.set("[Content_Types].xml", types.into_bytes());
    let end = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let end = if body.trim_end().ends_with("</w:sectPr>") { "" } else { end };
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}{end}</w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

pub fn fonts() -> Fonts {
    Fonts::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts"), false)
}

pub fn engine() -> Engine {
    Engine::new(fonts())
}

pub fn lay(d: &Document) -> Layout {
    let l = engine().layout(d.snapshot());
    assert_eq!(l.stuck, 0);
    l
}

pub fn p(props: &str, text: &str) -> String {
    format!("<w:p><w:pPr>{props}</w:pPr><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub page: usize,
    pub area: Area,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub height: f32,
    pub base: f32,
    pub text: String,
}

/// Every line of text on every page.
pub fn lines(l: &Layout) -> Vec<Seen> {
    let mut out = Vec::new();
    for (page, p) in l.pages.iter().enumerate() {
        for i in &p.items {
            let What::Text { para, lines, x, y } = &i.what else { continue };
            for line in &para.lines[lines.clone()] {
                let left = line.pieces.first().map_or(0.0, |p| x + p.x);
                let right = line.pieces.last().map_or(0.0, |p| x + p.x + p.width);
                let text: String = shown(para, line.from, line.chars.end);
                out.push(Seen {
                    page,
                    area: i.area,
                    left,
                    right,
                    top: y + line.top,
                    height: line.height,
                    base: y + line.top + line.base,
                    text,
                });
            }
        }
    }
    out
}

pub fn shown(p: &ParaBox, from: usize, end: u32) -> String {
    let chars: Vec<char> = p.para.text.chars().collect();
    let c = p.shaped.clusters[from..].iter().skip_while(|c| c.at < p.shaped.clusters[from].at);
    c.take_while(|c| c.at < end).flat_map(|c| &chars[c.at as usize..c.at as usize + usize::from(c.len)]).collect()
}

pub fn body(l: &Layout) -> Vec<Seen> {
    lines(l).into_iter().filter(|l| l.area == Area::Body).collect()
}

pub const LONG: &str = "The quick brown fox jumps over the lazy dog while the sun goes down behind the hills and the river runs on to the sea without a sound, as it has done for longer than anyone can say.";

pub const PAGE: &str = "<w:fldSimple w:instr=\"PAGE\"><w:r><w:t>9</w:t></w:r></w:fldSimple>";

#[track_caller]
pub fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.11, "{a} is not {b}");
}

pub fn table(props: &str, rows: &[(&str, Vec<String>)]) -> String {
    let border = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .map(|e| format!("<w:{e} w:val=\"single\" w:sz=\"8\" w:color=\"000000\"/>"))
        .concat();
    let rows: String = rows
        .iter()
        .map(|(tr, cells)| {
            let cells: String = cells
                .iter()
                .map(|c| format!("<w:tc><w:tcPr><w:tcW w:w=\"2000\" w:type=\"dxa\"/></w:tcPr>{c}</w:tc>"))
                .collect();
            format!("<w:tr><w:trPr>{tr}</w:trPr>{cells}</w:tr>")
        })
        .collect();
    format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>{border}</w:tblBorders>{props}</w:tblPr><w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>{rows}</w:tbl>"
    )
}

/// So many paragraphs of one line, called `name 0`, `name 1` and so on.
pub fn some(name: &str, n: usize) -> String {
    (0..n).map(|n| p("", &format!("{name} {n}"))).collect()
}

/// Looks for the lines that [`some`] made: every one is there once, in order, and on the paper between the margins.
/// Tells how many there are on each page.
#[track_caller]
pub fn whole(l: &Layout, name: &str, n: usize) -> Vec<usize> {
    let of = |l: &Seen| l.text.strip_prefix(name)?.strip_prefix(' ')?.trim_end().parse::<usize>().ok();
    let found: Vec<_> = lines(l).into_iter().filter_map(|l| Some((of(&l)?, l))).collect();
    assert_eq!(found.iter().map(|(n, _)| *n).collect::<Vec<_>>(), (0..n).collect::<Vec<_>>(), "{name}");
    let mut on = vec![0; l.pages.len()];
    for (_, line) in &found {
        assert!(line.top > 71.9 && line.top + line.height < 770.0, "{name}: {line:?}");
        on[line.page] += 1;
    }
    on
}

pub const RESTART: &str = "<w:tcPr><w:vMerge w:val=\"restart\"/></w:tcPr>";
pub const CONTINUE: &str = "<w:tcPr><w:vMerge/></w:tcPr>";

/// A table of two columns in which the first cell covers all rows.
pub fn merged(first: &str, rows: &[(&str, String)]) -> String {
    let row = |(n, (tr, cell)): (usize, &(&str, String))| {
        let first = if n == 0 { format!("{RESTART}{first}") } else { format!("{CONTINUE}<w:p/>") };
        format!("<w:tr><w:trPr>{tr}</w:trPr><w:tc>{first}</w:tc><w:tc>{cell}</w:tc></w:tr>")
    };
    let rows: String = rows.iter().enumerate().map(row).collect();
    format!("<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>{rows}</w:tbl>")
}

pub fn with_note(note: &str, body: &str) -> Layout {
    let notes = format!("<w:footnotes><w:footnote w:id=\"2\">{note}</w:footnote></w:footnotes>");
    lay(&open_with(&[("footnotes.xml", "footnotes", notes)], body))
}

pub const REFERS: &str = "<w:p><w:r><w:t>see</w:t><w:footnoteReference w:id=\"2\"/></w:r></w:p>";

/// What stands in front of tab stops on a page, by line: where every sign begins. And the lines that are drawn.
#[derive(Default)]
pub struct Drawn {
    pub leaders: Vec<Vec<f32>>,
    pub rules: Vec<((f32, f32), (f32, f32))>,
}

impl Drawn {
    pub fn of(l: &Layout, page: usize) -> Drawn {
        let mut out = Drawn::default();
        draw::page(l, page, &mut out);
        out
    }
}

impl Canvas for Drawn {
    fn within(&mut self, _: Rect, what: Inside) {
        what.draw(self);
    }
    fn fill(&mut self, _: Rect, _: Rgb) {}
    fn rule(&mut self, from: (f32, f32), to: (f32, f32), _: &Border, _: Rgb) {
        self.rules.push((from, to));
    }
    fn letters(&mut self, _: &ParaBox, _: &[Letter]) {}
    fn leaders(&mut self, _: &ParaBox, letters: &[Letter]) {
        self.leaders.push(letters.iter().map(|l| l.x).collect());
    }
    fn image(&mut self, _: Rect, _: &Image) -> bool {
        true
    }
    fn shape(&mut self, _: Rect, _: &Shape) {}
    fn missing(&mut self, _: Rect, _: &str) {}
}
