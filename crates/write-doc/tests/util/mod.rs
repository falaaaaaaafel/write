//! Documents for tests, written as they stand in files.
#![allow(dead_code)]
use write_doc::{
    Document, Moved, Paper, Pos, Selection, format::Formats, package::Package, refs::PageAt, xml::namespace,
};

/// The files of a new document with another text, for more changes.
pub fn files(body: &str) -> Package {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    p.set("word/document.xml", format!("<w:document{0}><w:body>{body}</w:body></w:document>", ns()).into_bytes());
    p
}

pub fn ns() -> String {
    format!(" xmlns:w=\"{}\"", namespace("w").unwrap())
}

/// Puts in another part that the text goes with, such as `numbering`.
pub fn add(p: &mut Package, kind: &str, xml: String) {
    let mime = format!("application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml");
    let part = p.add_part(&format!("word/{kind}"), "xml", &mime, vec![]).unwrap();
    p.set(&part, xml.into_bytes());
    p.add_rel("word/document.xml", kind, &part, false).unwrap();
}

pub fn open(body: &str) -> Document {
    read(files(body))
}

pub fn read(p: Package) -> Document {
    Document::open(&p.write().unwrap()).unwrap()
}

pub fn t(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

pub fn p(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

pub fn styled(style: &str, content: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>{content}</w:p>")
}

/// A field with a result, both written as they stand in a paragraph.
pub fn field_of(code: &str, result: &str) -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = code.replace('"', "&quot;");
    let code = format!("<w:r><w:instrText xml:space=\"preserve\"> {code} </w:instrText></w:r>");
    format!("{}{code}{}{result}{}", c("begin"), c("separate"), c("end"))
}

pub fn field(code: &str, result: &str) -> String {
    field_of(code, &t(result))
}

/// The text of all paragraphs.
pub fn text(d: &Document) -> String {
    let all: Vec<String> = d.snapshot().stories.iter().flat_map(|s| s.paras()).map(|p| p.plain()).collect();
    all.join("|")
}

pub fn at(d: &Document, n: usize, at: usize) -> Pos {
    Pos { para: d.snapshot().body().paras()[n].id, at }
}

/// Tells the page of a place, with each paragraph on one of its own.
pub fn a_page_each(d: &Document) -> impl Fn(Pos) -> Option<PageAt> + use<> {
    let ids: Vec<_> = d.snapshot().body().paras().iter().map(|p| p.id).collect();
    move |pos: Pos| {
        let n = ids.iter().position(|i| *i == pos.para)?;
        Some(PageAt { page: n, number: n as i32 + 1, format: "decimal".into(), chapter: "".into() })
    }
}

/// Brings the fields up to date, with each paragraph on a page of its own.
pub fn freshen(d: &mut Document) -> Vec<Moved> {
    let pages = a_page_each(d);
    let mut round = || d.freshen(&Formats::new(d.snapshot()), &pages, None).unwrap();
    let moved = round();
    assert_eq!(round(), [], "once is enough here");
    d.settle();
    moved
}

pub fn insert(d: &mut Document, n: usize, offset: usize, text: &str) {
    let pos = at(d, n, offset);
    d.edit(Some(Selection::caret(pos)), |e| e.insert_text(pos, text, None).map(|p| Some(Selection::caret(p)))).unwrap();
}

/// Takes out a paragraph.
pub fn remove(d: &mut Document, n: usize) {
    let id = at(d, n, 0).para;
    d.edit(None, |e| e.remove(id).map(|()| None)).unwrap();
}

/// A part of the saved file.
pub fn part(d: &Document, name: &str) -> String {
    let p = Package::read(&d.save().unwrap()).unwrap();
    String::from_utf8(p.get(name).unwrap().to_vec()).unwrap()
}
