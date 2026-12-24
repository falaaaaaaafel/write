//! Edits, undo and saving, seen from outside.
use proptest::prelude::*;
use write_doc::{Document, Paper, Pos, Selection, model::*, package::Package, xml::namespace};

const RICH: &str = "<w:p><w:r><w:t xml:space=\"preserve\">The </w:t></w:r><w:hyperlink r:id=\"rId9\"><w:r><w:rPr><w:b/></w:rPr><w:t>linked</w:t></w:r></w:hyperlink>\
    <w:r><w:t xml:space=\"preserve\"> end</w:t></w:r></w:p>\
    <w:p><w:pPr><w:jc w:val=\"center\"/><w:sectPr><w:cols w:num=\"2\"/></w:sectPr></w:pPr><w:r><w:rPr><w:i/></w:rPr><w:t>second</w:t></w:r></w:p>\
    <w:tbl><w:tblPr/><w:tblGrid/><w:tr><w:tc><w:p><w:r><w:t>cell a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>cell b</w:t></w:r></w:p></w:tc></w:tr></w:tbl>\
    <w:p><w:r><w:t>last</w:t></w:r></w:p>\
    <w:p><w:r><w:fldChar w:fldCharType=\"begin\"/><w:instrText>PAGE</w:instrText><w:fldChar w:fldCharType=\"separate\"/><w:t>12</w:t><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>\
    <w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr>";

fn open(body: &str) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

/// Everything the document says, without node identities.
fn say(d: &Document) -> String {
    fn block(b: &Block, out: &mut String) {
        match b {
            Block::Para(p) => {
                out.push_str(&format!("P{:?}", p.props));
                let mut chars = p.text.chars();
                for r in &p.runs {
                    let t: String = chars.by_ref().take(r.len).collect();
                    out.push_str(&format!("[{t:?} {:?} {:?}]", r.props, r.obj));
                }
                assert_eq!(chars.next(), None, "runs cover the whole text");
            }
            Block::Group(g) => {
                out.push_str(&format!("{:?}{:?}{}(", g.kind, g.props, g.shell));
                g.kids.iter().for_each(|k| block(k, out));
                out.push(')');
            }
            Block::Raw(r) | Block::Section(r) => out.push_str(&r.xml),
        }
        out.push('\n');
    }
    let mut out = String::new();
    d.snapshot().body().blocks.iter().for_each(|b| block(b, &mut out));
    out
}

fn ids(d: &Document) -> Vec<NodeId> {
    d.snapshot().body().paras().iter().map(|p| p.id).collect()
}

fn text(d: &Document) -> Vec<String> {
    d.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

fn at(d: &Document, para: usize, at: usize) -> Pos {
    Pos { para: d.snapshot().body().paras()[para].id, at }
}

/// The position after the nth visible character.
fn visible(d: &Document, para: usize, n: usize) -> Pos {
    let p = d.snapshot().body().paras()[para].clone();
    let at = p.text.chars().enumerate().filter(|(_, c)| *c != OBJECT).nth(n).map_or(p.len(), |(i, _)| i);
    Pos { para: p.id, at }
}

#[test]
fn typing_takes_the_formatting_around_it() {
    let mut d = open(RICH);
    let p = visible(&d, 0, 7);
    d.edit(None, |e| e.insert_text(p, "XY", None).map(|_| None)).unwrap();
    assert_eq!(text(&d)[0], "The linXYked end");
    let para = d.snapshot().body().paras()[0].clone();
    assert!(para.run_at(p.at).unwrap().props.has("b"));
    let start = at(&d, 1, 0);
    d.edit(None, |e| e.insert_text(start, "A", None).map(|_| None)).unwrap();
    assert!(d.snapshot().body().paras()[1].runs[0].props.has("i") && d.snapshot().body().paras()[1].runs.len() == 1);
}

#[test]
fn splitting_a_link_leaves_two_whole_links() {
    let mut d = open(RICH);
    let p = visible(&d, 0, 7);
    d.edit(None, |e| e.split(p).map(|_| None)).unwrap();
    assert_eq!(text(&d)[..2], ["The lin", "ked end"]);
    let again = Document::open(&d.save().unwrap()).unwrap();
    assert_eq!(say(&d), say(&again));
    let opens = |i: usize| {
        again.snapshot().body().paras()[i]
            .runs
            .iter()
            .filter(|r| r.obj.as_ref().is_some_and(|o| o.kind == ObjKind::Open))
            .count()
    };
    assert_eq!((opens(0), opens(1)), (1, 1));
}

#[test]
fn deleting_across_a_table_removes_it() {
    let mut d = open(RICH);
    let (a, b) = (visible(&d, 0, 3), visible(&d, 4, 2));
    d.edit(None, |e| e.delete(a, b).map(|_| None)).unwrap();
    assert_eq!(text(&d)[0], "Thest");
    assert_eq!(d.snapshot().body().blocks.len(), 3, "joined paragraph, field paragraph, page setup");
}

#[test]
fn deleting_into_a_table_keeps_its_cells() {
    let mut d = open(RICH);
    let (a, b) = (visible(&d, 1, 3), visible(&d, 3, 5));
    d.edit(None, |e| e.delete(a, b).map(|_| None)).unwrap();
    assert_eq!(text(&d)[1..4], ["sec", "", "b"]);
}

#[test]
fn part_of_a_field_cannot_be_deleted_but_all_of_it_can() {
    let mut d = open(RICH);
    let (a, b) = (at(&d, 5, 1), at(&d, 5, 5));
    d.edit(None, |e| e.delete(a, b).map(|_| None)).unwrap();
    assert_eq!(d.snapshot().body().paras()[5].runs.len(), 4, "only the shown number is gone");
    let end = at(&d, 5, 4);
    d.edit(None, |e| e.delete(Pos { at: 0, ..end }, end).map(|_| None)).unwrap();
    assert!(d.snapshot().body().paras()[5].is_empty());
}

#[test]
fn a_section_break_follows_the_paragraph_mark() {
    let mut d = open(RICH);
    let p = at(&d, 1, 3);
    d.edit(None, |e| e.split(p).map(|_| None)).unwrap();
    let has = |d: &Document, i: usize| d.snapshot().body().paras()[i].props.has("sectPr");
    assert_eq!((has(&d, 1), has(&d, 2)), (false, true));
    let (a, b) = (at(&d, 1, 3), at(&d, 2, 0));
    d.edit(None, |e| e.delete(a, b).map(|_| None)).unwrap();
    assert!(has(&d, 1));
}

#[test]
fn typing_undoes_as_one_step_and_restores_the_caret() {
    let mut d = open(RICH);
    let before = say(&d);
    let mut caret = at(&d, 1, 6);
    for c in ["a", "b", "c"] {
        let sel = Some(Selection::caret(caret));
        caret = d
            .edit_typing(sel, |e| e.insert_text(caret, c, None).map(|p| Some(Selection::caret(p))))
            .unwrap()
            .unwrap()
            .head;
    }
    d.break_typing();
    d.edit_typing(None, |e| e.insert_text(caret, "d", None).map(|_| None)).unwrap();
    d.undo().unwrap();
    assert_eq!(text(&d)[1], "secondabc");
    assert_eq!(d.undo().unwrap().unwrap().head, at(&d, 1, 6));
    assert_eq!(say(&d), before);
    assert!(!d.can_undo());
    assert_eq!(d.redo().unwrap().unwrap().head.at, 9);
}

#[test]
fn undo_restores_formatting_next_to_later_text() {
    let mut d = open(RICH);
    let before = say(&d);
    let p = at(&d, 1, 0);
    d.edit(None, |e| e.insert_text(p, "x", None).map(|_| None)).unwrap();
    d.edit(None, |e| e.delete(Pos { at: 1, ..p }, Pos { at: 7, ..p }).map(|_| None)).unwrap();
    d.undo().unwrap();
    d.undo().unwrap();
    assert_eq!(say(&d), before);
}

#[test]
fn a_failed_edit_leaves_no_trace() {
    let mut d = open(RICH);
    let (before, p) = (say(&d), at(&d, 0, 0));
    let r = d.edit(None, |e| {
        e.insert_text(p, "gone", None)?;
        e.define("styles", "style:X", Some("<broken"))?;
        Ok(None)
    });
    assert!(r.is_err());
    assert_eq!(say(&d), before);
    assert!(!d.can_undo());
}

#[test]
fn new_styles_and_pictures_are_in_the_saved_file() {
    let mut d = Document::new(Paper::A4);
    let p = at(&d, 0, 0);
    d.edit(None, |e| {
        e.define(
            "styles",
            "style:Mine",
            Some("<w:style w:type=\"paragraph\" w:styleId=\"Mine\"><w:name w:val=\"Mine\"/></w:style>"),
        )?;
        e.define("numbering", "num:1", Some("<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>"))?;
        e.define("numbering", "abstractNum:0", Some("<w:abstractNum w:abstractNumId=\"0\"/>"))?;
        let id = e.add_image(p.para, "png", "image/png", vec![7; 9])?;
        e.insert_object(p, ObjKind::InRun, &format!("<w:drawing><a:blip r:embed=\"{id}\"/></w:drawing>")).map(|_| None)
    })
    .unwrap();
    let again = Document::open(&d.save().unwrap()).unwrap();
    let snap = again.snapshot();
    assert!(snap.styles.get("style:Mine").is_some());
    assert_eq!(snap.numbering.entries.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["abstractNum:0", "num:1"]);
    let obj = snap.body().paras()[0].runs[0].obj.clone().unwrap().el().unwrap();
    let rel = snap.rel("word/document.xml", obj.find("a:blip").unwrap().attr("r:embed").unwrap()).unwrap();
    assert_eq!(&again.package().get(&rel.target).unwrap()[..], [7; 9]);
}

#[derive(Clone, Debug)]
enum Op {
    Type(usize, usize, String),
    Split(usize, usize),
    Delete(usize, usize, usize, usize),
    Format(usize, usize, usize, bool),
    Align(usize, bool),
    Paste(usize, usize, usize, usize, usize, usize),
    Undo,
    Redo,
}

#[test]
fn stray_letters_between_paragraphs_do_no_harm() {
    let para = |t: &str| format!("<w:p><w:r><w:t>{t}</w:t></w:r></w:p>");
    for stray in ["é", "\u{200b}", "stray"] {
        let mut d = open(&format!("{stray}{}{}{stray}{}", para("one"), para("two"), para("three")));
        let (from, to) = (at(&d, 0, 3), at(&d, 1, 0));
        d.edit(None, |e| e.delete(from, to).map(|_| None)).unwrap();
        assert_eq!(text(&d), ["onetwo", "three"]);
    }
}

fn op() -> impl Strategy<Value = Op> {
    let n = 0usize..40;
    prop_oneof![
        3 => (n.clone(), n.clone(), "[a-z é\t\n]{1,4}").prop_map(|(p, a, s)| Op::Type(p, a, s)),
        2 => (n.clone(), n.clone()).prop_map(|(p, a)| Op::Split(p, a)),
        3 => (n.clone(), n.clone(), n.clone(), n.clone()).prop_map(|(p, a, q, b)| Op::Delete(p, a, q, b)),
        2 => (n.clone(), n.clone(), n.clone(), any::<bool>()).prop_map(|(p, a, b, on)| Op::Format(p, a, b, on)),
        1 => (n.clone(), any::<bool>()).prop_map(|(p, on)| Op::Align(p, on)),
        2 => (n.clone(), n.clone(), n.clone(), n.clone(), n.clone(), n).prop_map(|(p, a, q, b, r, c)| Op::Paste(p, a, q, b, r, c)),
        2 => Just(Op::Undo),
        1 => Just(Op::Redo),
    ]
}

/// `CASES=5000` looks harder than there is time for on every run.
fn config() -> ProptestConfig {
    let cases = std::env::var("CASES").ok().and_then(|c| c.parse().ok()).unwrap_or(400);
    ProptestConfig { cases, failure_persistence: None, ..ProptestConfig::default() }
}

proptest! {
    #![proptest_config(config())]

    /// Whatever is done, the file that is saved says the same as the open document, undo leads
    /// back to the start, and redo to where we were.
    #[test]
    fn any_edits_save_and_undo_exactly(ops in proptest::collection::vec(op(), 1..25)) {
        let mut d = open(RICH);
        let start = (say(&d), ids(&d));
        for op in ops {
            let count = d.snapshot().body().paras().len();
            let pos = |d: &Document, p: usize, a: usize| {
                let p = d.snapshot().body().paras()[p % count].clone();
                Pos { para: p.id, at: a % (p.len() + 1) }
            };
            match op {
                Op::Type(p, a, s) => { let at = pos(&d, p, a); d.edit(None, |e| e.insert_text(at, &s, None).map(|_| None)).unwrap(); }
                Op::Split(p, a) => { let at = pos(&d, p, a); d.edit(None, |e| e.split(at).map(|_| None)).unwrap(); }
                Op::Delete(p, a, q, b) => {
                    let s = Selection { anchor: pos(&d, p, a), head: pos(&d, q, b) };
                    let (from, to) = d.snapshot().ordered(s).unwrap();
                    d.edit(None, |e| e.delete(from, to).map(|_| None)).unwrap();
                }
                Op::Format(p, a, b, on) => {
                    let (x, y) = (pos(&d, p, a), pos(&d, p, b));
                    d.edit(None, |e| e.restyle(x.para, x.at.min(y.at)..x.at.max(y.at), |r| r.props.with("b", on.then_some("<w:b/>"))).map(|_| None)).unwrap();
                }
                Op::Align(p, on) => { let at = pos(&d, p, 0); d.edit(None, |e| e.set_prop(at.para, "jc", on.then_some("<w:jc w:val=\"right\"/>")).map(|_| None)).unwrap(); }
                Op::Paste(p, a, q, b, r, c) => {
                    let s = Selection { anchor: pos(&d, p, a), head: pos(&d, q, b) };
                    if let Some(clip) = d.copy(s) {
                        let at = pos(&d, r, c);
                        let after = d.edit(None, |e| e.paste(at, &clip).map(Selection::caret).map(Some)).unwrap().unwrap();
                        let p = d.snapshot().para(after.head.para).unwrap();
                        prop_assert!(after.head.at <= p.len());
                    }
                }
                Op::Undo => drop(d.undo().unwrap()),
                Op::Redo => drop(d.redo().unwrap()),
            }
            prop_assert!(d.is_current(), "the snapshot misses a change");
        }
        let (now, now_ids) = (say(&d), ids(&d));
        let again = Document::open(&d.save().unwrap()).unwrap();
        prop_assert_eq!(&now, &say(&again));
        let mut steps = 0;
        while d.can_undo() { d.undo().unwrap(); steps += 1; }
        prop_assert!(d.is_current());
        prop_assert_eq!(&start, &(say(&d), ids(&d)));
        for _ in 0..steps { d.redo().unwrap(); }
        prop_assert_eq!((&now, &now_ids), (&say(&d), &ids(&d)));
    }
}
