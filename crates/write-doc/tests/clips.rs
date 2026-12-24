//! Copying and pasting, within a document and between two.
use write_doc::{Document, Paper, Pos, Selection, package::Package, xml::namespace};

/// A document with these definitions and this text. `picture` is what image PIC shows; LINK is a web address.
fn open(styles: &str, numbering: &str, body: &str, picture: Option<u8>) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    let mut body = body.to_string();
    let main = "word/document.xml";
    let sheet = |p: &mut Package, kind: &str, xml: &str| {
        let old = p.rel_of_kind(main, kind).map(|r| r.target);
        let part = old.unwrap_or_else(|| {
            let name = p.add_part(&format!("word/{kind}"), "xml", "application/xml", vec![]).unwrap();
            p.add_rel(main, kind, &name, false).unwrap();
            name
        });
        p.set(&part, format!("<w:{kind}{ns}>{xml}</w:{kind}>").into_bytes());
    };
    sheet(&mut p, "styles", styles);
    sheet(&mut p, "numbering", numbering);
    if let Some(n) = picture {
        let name = p.add_part("word/media/image", "png", "image/png", vec![n; 20]).unwrap();
        body = body.replace("PIC", &p.add_rel(main, "image", &name, false).unwrap());
        body = body.replace("LINK", &p.add_rel(main, "hyperlink", "https://example.org/", true).unwrap());
    }
    p.set(main, format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

fn text(d: &Document) -> Vec<String> {
    d.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

/// A place by paragraph and character. Past the end means the end.
fn at(d: &Document, para: usize, at: usize) -> Pos {
    let p = d.snapshot().body().paras()[para].clone();
    Pos { para: p.id, at: at.min(p.len()) }
}

fn sel(d: &Document, a: (usize, usize), b: (usize, usize)) -> Selection {
    Selection { anchor: at(d, a.0, a.1), head: at(d, b.0, b.1) }
}

fn paste(d: &mut Document, pos: Pos, clip: &write_doc::Clip) -> Pos {
    d.edit(None, |e| e.paste(pos, clip).map(Selection::caret).map(Some)).unwrap().unwrap().head
}

const P: &str = "<w:p><w:r><w:t>one</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>two</w:t></w:r></w:p><w:p><w:r><w:t>three</w:t></w:r></w:p>";

#[test]
fn a_few_words_go_into_the_middle_of_others_with_their_look() {
    let mut d = open("", "", P, None);
    let clip = d.copy(sel(&d, (1, 1), (1, 3))).unwrap();
    assert_eq!(clip.text(), "wo");
    let to = at(&d, 2, 2);
    let after = paste(&mut d, to, &clip);
    assert_eq!(text(&d), ["one", "two", "thworee"]);
    assert_eq!(after, Pos { at: 4, ..to });
    let p = d.snapshot().para(to.para).unwrap().clone();
    assert_eq!(
        p.runs.iter().map(|r| (r.len, r.props.has("b"))).collect::<Vec<_>>(),
        [(2, false), (2, true), (3, false)]
    );
    assert!(!p.props.has("jc"), "a part of a paragraph leaves the paragraph it goes into alone");
}

#[test]
fn whole_paragraphs_keep_their_look() {
    let mut d = open("", "", P, None);
    // From the start of the second to the start of the third, as three clicks select it.
    let clip = d.copy(sel(&d, (1, 0), (2, 0))).unwrap();
    assert_eq!(clip.text(), "two\n");
    let to = at(&d, 0, 0);
    paste(&mut d, to, &clip);
    assert_eq!(text(&d), ["two", "one", "two", "three"]);
    assert!(d.snapshot().body().paras()[0].props.has("jc"));
    // Several, into the middle of one: its two halves take the first and the last.
    let clip = d.copy(sel(&d, (0, 1), (1, 2))).unwrap();
    assert_eq!(clip.text(), "wo\non");
    let to = at(&d, 3, 2);
    let after = paste(&mut d, to, &clip);
    assert_eq!(text(&d), ["two", "one", "two", "thwo", "onree"]);
    assert_eq!(after, at(&d, 4, 2));
}

#[test]
fn part_of_a_link_is_text_and_all_of_it_is_a_link() {
    let body = "<w:p><w:r><w:t>see </w:t></w:r><w:hyperlink r:id=\"LINK\"><w:r><w:t>here</w:t></w:r></w:hyperlink></w:p><w:p/>";
    let mut d = open("", "", body, Some(1));
    for (from, wraps) in [(0, 2), (6, 0)] {
        let clip = d.copy(sel(&d, (0, from), (0, 99))).unwrap();
        let to = at(&d, 1, 0);
        paste(&mut d, to, &clip);
        let p = d.snapshot().body().paras()[1].clone();
        assert_eq!(p.runs.iter().filter(|r| r.obj.is_some()).count(), wraps);
        d.undo().unwrap();
    }
}

#[test]
fn rows_of_a_table_stay_a_table() {
    let cell = |t: &str| format!("<w:tc><w:p><w:r><w:t>{t}</w:t></w:r></w:p></w:tc>");
    let row = |a: &str, b: &str| format!("<w:tr>{}{}</w:tr>", cell(a), cell(b));
    let body = format!(
        "<w:p/><w:tbl><w:tblPr/><w:tblGrid/>{}{}{}</w:tbl><w:p/>",
        row("a1", "b1"),
        row("a2", "b2"),
        row("a3", "b3")
    );
    let mut d = open("", "", &body, None);
    // From cell to cell it is the cells between the two corners.
    assert_eq!(d.copy(sel(&d, (2, 1), (4, 1))).unwrap().text(), "b1\nb2\n");
    let clip = d.copy(sel(&d, (1, 1), (4, 1))).unwrap();
    assert_eq!(clip.text(), "a1\tb1\na2\tb2\n");
    let to = at(&d, 0, 0);
    paste(&mut d, to, &clip);
    assert_eq!(text(&d), ["a1", "b1", "a2", "b2", "", "a1", "b1", "a2", "b2", "a3", "b3", ""]);
    // Text within one cell is just text.
    let clip = d.copy(sel(&d, (6, 0), (6, 2))).unwrap();
    assert_eq!(clip.text(), "b1");
}

const STYLES: &str = "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Base\"><w:name w:val=\"My base\"/><w:basedOn w:val=\"Normal\"/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Mine\"><w:name w:val=\"Mine\"/><w:basedOn w:val=\"Base\"/><w:pPr><w:numPr><w:numId w:val=\"1\"/></w:numPr></w:pPr></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:rPr><w:b/></w:rPr></w:style>";
const LIST: &str = "<w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:numFmt w:val=\"bullet\"/></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";

#[test]
fn styles_lists_and_pictures_come_along_to_another_document() {
    let body = "<w:p><w:pPr><w:pStyle w:val=\"Mine\"/></w:pPr><w:r><w:t>mine</w:t></w:r></w:p>\
        <w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:numPr><w:numId w:val=\"1\"/></w:numPr></w:pPr>\
        <w:r><w:drawing><a:blip xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" r:embed=\"PIC\"/></w:drawing></w:r></w:p>\
        <w:p><w:pPr><w:pStyle w:val=\"Mine\"/></w:pPr><w:hyperlink r:id=\"LINK\"><w:r><w:t>link</w:t></w:r></w:hyperlink></w:p><w:p/>";
    let from = open(STYLES, LIST, body, Some(1));
    // Here the heading goes by another id, list 1 is another list and the same id another picture.
    let here = "<w:style w:type=\"paragraph\" w:styleId=\"Judul1\"><w:name w:val=\"heading 1\"/><w:rPr><w:i/></w:rPr></w:style>";
    let other = LIST.replace("bullet", "decimal");
    let mut to = open(here, &other, "<w:p><w:r><w:t>ab</w:t></w:r></w:p>", Some(2));
    let clip = from.copy(sel(&from, (0, 0), (3, 0))).unwrap();
    let pos = at(&to, 0, 1);
    paste(&mut to, pos, &clip);
    paste(&mut to, pos, &clip);
    let to = Document::open(&to.save().unwrap()).unwrap();
    assert_eq!(text(&to), ["amine", "", "link", "mine", "", "link", "b"]);
    let snap = to.snapshot().clone();
    let paras = snap.body().paras();
    let style = |n: usize| paras[n].props.el("pStyle").map(|e| e.val().unwrap().to_string());
    assert_eq!([style(1), style(2)], [Some("Judul1".into()), Some("Mine".into())]);
    let mine = snap.styles.get("style:Mine").unwrap();
    assert_eq!(mine.get("w:basedOn").unwrap().val(), Some("Base"));
    assert!(snap.styles.get("style:Base").is_some() && snap.styles.get("style:Normal").is_some());
    // The list is a new one, the same for the style and the paragraph, and for both times.
    let list = |n: usize| paras[n].props.el("numPr").unwrap().get("w:numId").unwrap().val().unwrap().to_string();
    assert_eq!(list(1), "2");
    assert_eq!(mine.find("w:numId").unwrap().val(), Some("2"));
    assert_eq!(snap.numbering.keys().count(), 4, "{:?}", snap.numbering.keys().collect::<Vec<_>>());
    assert_eq!(list(4), "2");
    let picture = |n: usize| {
        let o = paras[n].runs[0].obj.as_ref().unwrap().el().unwrap();
        snap.rel("word/document.xml", o.find("a:blip").unwrap().attr("r:embed").unwrap()).unwrap().target.clone()
    };
    assert_eq!(&to.package().get(&picture(1)).unwrap()[..], [1; 20]);
    assert_eq!(picture(1), picture(4), "one copy of the picture is enough");
}

#[test]
fn a_note_that_was_cut_comes_back_once() {
    let body = "<w:p><w:bookmarkStart w:id=\"3\" w:name=\"here\"/><w:r><w:t>ab</w:t></w:r><w:bookmarkEnd w:id=\"3\"/></w:p><w:p/>";
    let mut d = open("", "", body, None);
    let (whole, to) = (sel(&d, (0, 0), (0, 99)), at(&d, 1, 0));
    let clip = d.copy(whole).unwrap();
    let marks =
        |d: &Document| d.snapshot().body().paras().iter().flat_map(|p| &p.runs).filter(|r| r.obj.is_some()).count();
    paste(&mut d, to, &clip);
    assert_eq!(marks(&d), 2, "a name is given once");
    d.undo().unwrap();
    d.edit(None, |e| e.delete(whole.anchor, whole.head).map(|_| None)).unwrap();
    paste(&mut d, to, &clip);
    assert_eq!((marks(&d), text(&d)), (2, vec!["".into(), "ab".into()]));
}
