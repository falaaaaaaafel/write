//! Documents to try things on, and ways to see what came of it.
#![allow(dead_code)]
pub mod looks;

use std::path::Path;
use write_doc::{Document, Paper, Pos, model::*, package::Package, xml::namespace};
use write_layout::fonts::Fonts;
use write_session::Session;

pub fn fonts() -> Fonts {
    Fonts::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts"), false)
}

const STYLES: &str = "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:sz w:val=\"20\"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>\
    <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:next w:val=\"Normal\"/><w:link w:val=\"Heading1Char\"/><w:uiPriority w:val=\"9\"/><w:qFormat/><w:rPr><w:b/></w:rPr></w:style>\
    <w:style w:type=\"character\" w:styleId=\"Heading1Char\"><w:name w:val=\"Heading 1 Char\"/><w:link w:val=\"Heading1\"/><w:rPr><w:b/></w:rPr></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/><w:basedOn w:val=\"Normal\"/><w:uiPriority w:val=\"34\"/><w:qFormat/><w:pPr><w:ind w:left=\"720\"/></w:pPr></w:style>\
    <w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>";
const LIST: &str = "<w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.\"/></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";

pub fn document(body: &str) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    p.set("word/styles.xml", format!("<w:styles{ns}>{STYLES}</w:styles>").into_bytes());
    let list = p
        .add_part(
            "word/numbering",
            "xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
            vec![],
        )
        .unwrap();
    p.set(&list, format!("<w:numbering{ns}>{LIST}</w:numbering>").into_bytes());
    p.add_rel("word/document.xml", "numbering", &list, false).unwrap();
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/></w:sectPr></w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

pub fn open(body: &str) -> Session {
    Session::of(document(body), fonts())
}

/// The fonts of the tests with another word about what may be done with them.
pub fn licensed(bits: u16) -> (tempfile::TempDir, Fonts) {
    let folder = tempfile::tempdir().unwrap();
    for f in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts")).unwrap() {
        let f = f.unwrap();
        if f.path().is_dir() {
            continue;
        }
        let mut bytes = std::fs::read(f.path()).unwrap();
        // The table with the licence is found from the list at the start of a font file.
        let entry = bytes.windows(4).position(|w| w == b"OS/2");
        if let Some(at) = entry {
            let table = u32::from_be_bytes(bytes[at + 8..at + 12].try_into().unwrap()) as usize;
            bytes[table + 8..table + 10].copy_from_slice(&bits.to_be_bytes());
        }
        std::fs::write(folder.path().join(f.file_name()), bytes).unwrap();
    }
    let fonts = Fonts::new(folder.path(), false);
    (folder, fonts)
}

/// The same document after a part was changed, together with what the change puts into the package.
pub fn changed(s: &Session, part: &str, f: impl FnOnce(String, &mut Package) -> String) -> Session {
    let mut p = Package::read(&s.draft().save().unwrap()).unwrap();
    let xml = String::from_utf8(p.get(part).unwrap().to_vec()).unwrap();
    let new = f(xml, &mut p);
    p.set(part, new.into_bytes());
    Session::of(Document::open(&p.write().unwrap()).unwrap(), fonts())
}

/// A document that also has footnotes, comments and the like.
pub fn open_with(body: &str, more: &[(&str, &str)]) -> Session {
    let mut p = Package::read(&document(body).save().unwrap()).unwrap();
    let ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    for (kind, content) in more {
        let mime = format!("application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml");
        let xml = format!("<w:{kind}{ns}>{content}</w:{kind}>").into_bytes();
        let part = p.add_part(&format!("word/{kind}"), "xml", &mime, xml).unwrap();
        p.add_rel("word/document.xml", kind, &part, false).unwrap();
    }
    Session::of(Document::open(&p.write().unwrap()).unwrap(), fonts())
}

/// A shape on the page with some paragraphs in it, as a run.
pub fn text_in_shape(blocks: &str) -> String {
    format!(
        "<w:r><w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" relativeHeight=\"1\" behindDoc=\"0\">\
         <wp:positionH relativeFrom=\"page\"><wp:posOffset>1270000</wp:posOffset></wp:positionH>\
         <wp:positionV relativeFrom=\"page\"><wp:posOffset>3270000</wp:posOffset></wp:positionV>\
         <wp:extent cx=\"1270000\" cy=\"1270000\"/><wp:wrapNone/><wp:docPr id=\"1\" name=\"x\"/><a:graphic><a:graphicData uri=\"u\">\
         <wps:wsp><wps:spPr><a:prstGeom prst=\"rect\"/><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></wps:spPr>\
         <wps:txbx><w:txbxContent>{blocks}</w:txbxContent></wps:txbx></wps:wsp>\
         </a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"
    )
}

pub fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

/// The text with `|` where the caret is and, when something is selected, `<` or `>` at the other end.
pub fn see(s: &Session) -> String {
    let sel = s.selection();
    let after = s.snapshot().ordered(sel).is_some_and(|(a, _)| a == sel.anchor);
    let mut out = String::new();
    for p in s.snapshot().body().paras() {
        for (i, c) in p.text.chars().chain(['¶']).enumerate() {
            let here = Pos { para: p.id, at: i };
            if here == sel.anchor && here != sel.head {
                out.push(if after { '<' } else { '>' });
            }
            if here == sel.head {
                out.push('|');
            }
            if c != OBJECT {
                out.push(c);
            }
        }
    }
    out.pop();
    out
}

/// Selects by paragraph and visible character: from the first place to the second.
pub fn select(s: &mut Session, from: (usize, usize), to: (usize, usize)) {
    let at = |(para, at): (usize, usize)| Pos { para: s.snapshot().body().paras()[para].id, at };
    let (a, z) = (at(from), at(to));
    s.select(a, z);
}

/// The text as it is in the saved file, one paragraph after the other and without prefixes.
pub fn saved(s: &Session) -> String {
    let p = Package::read(&s.draft().save().unwrap()).unwrap();
    let xml = String::from_utf8(p.get("word/document.xml").unwrap().to_vec()).unwrap();
    let body = &xml[xml.find("<w:body>").unwrap() + 8..xml.rfind("<w:sectPr").unwrap()];
    body.replace("w:", "").replace(" xml:space=\"preserve\"", "")
}

/// What a paragraph with this text looks like in the file.
pub fn line(ppr: &str, runs: &[(&str, &str)]) -> String {
    let run = |(rpr, t): &(&str, &str)| {
        format!("<r>{}<t>{t}</t></r>", if rpr.is_empty() { String::new() } else { format!("<rPr>{rpr}</rPr>") })
    };
    let ppr = if ppr.is_empty() { String::new() } else { format!("<pPr>{ppr}</pPr>") };
    format!("<p>{ppr}{}</p>", runs.iter().map(run).collect::<String>())
}

/// A picture file. Without a word about its size, 96 pixels are an inch.
pub fn png_bytes(w: u32, h: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(w, h).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// Two rows with two cells each.
pub fn table() -> String {
    let cell = |t: &str| {
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
            t.split('/').map(p).collect::<String>()
        )
    };
    let row = |a: &str, b: &str| format!("<w:tr>{}{}</w:tr>", cell(a), cell(b));
    let grid = "<w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>";
    format!(
        "{}<w:tbl><w:tblPr><w:tblW w:w=\"6000\" w:type=\"dxa\"/></w:tblPr>{grid}{}{}</w:tbl>{}",
        p("before"),
        row("a1", "b1/b1 too"),
        row("a2", "b2"),
        p("after")
    )
}

/// A table from rows with ` / ` between them and cells with ` | ` between them. A cell can begin with
/// what it is: `2:` covers two columns, `v:` goes on in the rows below, and `^` is such a cell going on.
/// `¶` begins another paragraph.
pub fn table_of(rows: &str) -> String {
    let mut columns = 0;
    let row = |r: &str| {
        let mut n = 0;
        let cells: String = r
            .split(" | ")
            .map(|c| {
                let (kind, text) = match c.split_once(':') {
                    Some((k, t)) if k.chars().all(|c| "23456789v^".contains(c)) => (k, t),
                    _ if c.contains('^') => (c, ""),
                    _ => ("", c),
                };
                let span: usize = kind.chars().find_map(|c| c.to_digit(10)).unwrap_or(1) as usize;
                n += span;
                let wide = if span > 1 { format!("<w:gridSpan w:val=\"{span}\"/>") } else { String::new() };
                let merge = match () {
                    _ if kind.contains('v') => "<w:vMerge w:val=\"restart\"/>",
                    _ if kind.contains('^') => "<w:vMerge/>",
                    _ => "",
                };
                let width = 1500 * span;
                let text: String = text.split('¶').map(|t| if t.is_empty() { "<w:p/>".into() } else { p(t) }).collect();
                format!("<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/>{wide}{merge}</w:tcPr>{text}</w:tc>")
            })
            .collect();
        columns = columns.max(n);
        format!("<w:tr>{cells}</w:tr>")
    };
    let rows: String = rows.split(" / ").map(row).collect();
    let grid = "<w:gridCol w:w=\"1500\"/>".repeat(columns);
    let width = 1500 * columns;
    format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"{width}\" w:type=\"dxa\"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl>"
    )
}

/// The blocks of the text as they are in the saved file: paragraphs as their text and tables between
/// brackets, written the way [`table_of`] reads them.
pub fn blocks(s: &Session) -> Vec<String> {
    let doc = Document::open(&s.draft().save().unwrap()).unwrap();
    doc.snapshot().body().blocks.iter().filter_map(block).collect()
}

fn block(b: &Block) -> Option<String> {
    let g = match b {
        Block::Para(p) => return Some(p.plain()),
        Block::Group(g) if g.kind == GroupKind::Table => g,
        _ => return None,
    };
    let cell = |c: &std::sync::Arc<Group>| {
        let span = c.props.el("gridSpan").map(|e| e.val().unwrap().to_string()).unwrap_or_default();
        let merge = c.props.el("vMerge").map_or("", |e| if e.val() == Some("restart") { "v" } else { "^" });
        let text: Vec<String> = c.kids.iter().filter_map(block).collect();
        match (span + merge, text.join("¶")) {
            (k, t) if k.is_empty() => t,
            (k, t) if t.is_empty() && k.contains('^') => k,
            (k, t) => format!("{k}:{t}"),
        }
    };
    let row =
        |(_, cells): (_, Vec<&std::sync::Arc<Group>>)| cells.into_iter().map(cell).collect::<Vec<_>>().join(" | ");
    let rows: Vec<String> = write_doc::format::rows_of(g).into_iter().map(row).collect();
    Some(format!("[{}]", rows.join(" / ")))
}

/// The paragraph with this text.
pub fn para(s: &Session, text: &str) -> std::sync::Arc<Para> {
    let all = s.snapshot().body().paras();
    all.into_iter().find(|p| p.plain() == text).unwrap_or_else(|| panic!("there is no “{text}”")).clone()
}

/// Selects from the start of one paragraph to the end of another, found by their text.
pub fn between(s: &mut Session, from: &str, to: &str) {
    let (a, z) = (para(s, from), para(s, to));
    s.select(Pos { para: a.id, at: 0 }, Pos { para: z.id, at: z.len() });
}
