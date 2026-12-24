//! Documents to try things on, and ways to see what came of it.
#![allow(dead_code)]
use std::path::Path;
use write_doc::{Document, Paper, Pos, model::*, package::Package, xml::namespace};
use write_layout::fonts::Fonts;
use write_session::Session;

pub fn fonts() -> Fonts {
    Fonts::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts"), false)
}

const STYLES: &str = "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:sz w:val=\"20\"/></w:rPr></w:rPrDefault></w:docDefaults>\
    <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:next w:val=\"Normal\"/><w:link w:val=\"Heading1Char\"/><w:uiPriority w:val=\"9\"/><w:qFormat/><w:rPr><w:b/></w:rPr></w:style>\
    <w:style w:type=\"character\" w:styleId=\"Heading1Char\"><w:name w:val=\"Heading 1 Char\"/><w:link w:val=\"Heading1\"/><w:rPr><w:b/></w:rPr></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/><w:basedOn w:val=\"Normal\"/><w:uiPriority w:val=\"34\"/><w:qFormat/><w:pPr><w:ind w:left=\"720\"/></w:pPr></w:style>";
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
