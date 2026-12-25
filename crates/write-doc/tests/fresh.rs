//! Fields that keep up with the text, as part of the last step for undo.
mod util;
use util::*;
use write_doc::{Document, Moved, Pos, Selection, model::Props};

fn mark(name: &str, content: &str) -> String {
    format!("<w:bookmarkStart w:id=\"1{0}\" w:name=\"b{0}\"/>{content}<w:bookmarkEnd w:id=\"1{0}\"/>", name)
}

fn figure(n: &str) -> String {
    t("Figure ") + &field("SEQ Figure", n)
}

fn type_in(d: &mut Document, n: usize, offset: usize, text: &str) {
    let pos = at(d, n, offset);
    let step = |e: &mut write_doc::Editor| e.insert_text(pos, text, None).map(|p| Some(Selection::caret(p)));
    d.edit_typing(Some(Selection::caret(pos)), step).unwrap();
}

#[test]
fn numbers_follow_what_is_changed() {
    let see = field("REF b2", "Figure 2") + &t(" on page ") + &field("PAGEREF b2", "3");
    let mut d = open(&(p(&figure("1")) + &p("") + &p(&mark("2", &figure("2"))) + &p(&see)));
    let first = d.save().unwrap();
    assert!(!d.is_stale(), "nothing was changed");
    remove(&mut d, 0);
    assert!(d.is_stale());
    freshen(&mut d);
    assert!(!d.is_stale());
    assert_eq!(text(&d), "|Figure 1|Figure 1 on page 2");
    assert_eq!(d.steps(), 1);
    // Undo takes back both, and leaves nothing to do.
    d.undo().unwrap();
    assert_eq!(d.save().unwrap(), first);
    assert!(!d.is_stale());
    d.redo().unwrap();
    assert_eq!(text(&d), "|Figure 1|Figure 1 on page 2");
    assert!(!d.is_stale());
}

#[test]
fn what_was_undone_can_be_done_again() {
    let mut d = open(&(p(&figure("7")) + &p(&mark("2", &figure("8"))) + &p(&field("REF b2", "Figure 8"))));
    insert(&mut d, 0, 0, "x");
    insert(&mut d, 2, 0, "yy");
    let both = text(&d);
    let back = d.undo().unwrap().unwrap();
    assert_eq!(back.head, at(&d, 2, 0));
    freshen(&mut d);
    assert_eq!(text(&d), "xFigure 1|Figure 2|Figure 2");
    d.redo().unwrap();
    assert_eq!(text(&d), both);
    assert!(d.is_stale());
    freshen(&mut d);
    assert_eq!(text(&d), "xFigure 1|Figure 2|yyFigure 2");
    d.undo().unwrap();
    assert_eq!(text(&d), "xFigure 1|Figure 2|Figure 2");
    d.undo().unwrap();
    assert_eq!(text(&d), "Figure 7|Figure 8|Figure 8");
    d.redo().unwrap();
    d.redo().unwrap();
    assert_eq!(text(&d), "xFigure 1|Figure 2|yyFigure 2");
}

#[test]
fn typing_stays_one_step_over_it() {
    let mut d = open(&(p(&mark("1", &t("One"))) + &p(&field("REF b1", "One"))));
    // After the letters, before the end of the bookmark.
    for (n, c) in ["a", "b", "c", "d"].iter().enumerate() {
        type_in(&mut d, 0, 4 + n, c);
        if n % 2 == 1 {
            freshen(&mut d);
        }
    }
    assert_eq!(text(&d), "Oneabcd|Oneabcd");
    assert_eq!(d.steps(), 1);
    d.undo().unwrap();
    assert_eq!(text(&d), "One|One");
    d.redo().unwrap();
    assert_eq!(text(&d), "Oneabcd|Oneabcd");
    d.break_typing();
    type_in(&mut d, 0, 8, "e");
    assert_eq!(d.steps(), 2);
}

#[test]
fn only_what_differs_is_written() {
    let bold = "<w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">Figure </w:t></w:r><w:proofErr w:type=\"gramStart\"/>\
        <w:r><w:rPr><w:i/></w:rPr><w:t>1</w:t></w:r><w:proofErr w:type=\"gramEnd\"/>";
    let mut d = open(&(p(&mark("1", &figure("1"))) + &p(&(field_of("REF b1 \\* MERGEFORMAT", bold) + &t(" end")))));
    let caret = Selection::caret(at(&d, 1, d.snapshot().body().paras()[1].len()));
    insert(&mut d, 0, 1, "<");
    let moved = freshen(&mut d);
    assert_eq!(text(&d), "<Figure 1|<Figure 1 end");
    let p = d.snapshot().body().paras()[1].clone();
    assert_eq!(Moved::selection(&moved, caret).head.at, p.len());
    let looks: Vec<(String, bool, bool)> = p
        .spans()
        .filter(|(_, r)| r.obj.is_none())
        .map(|(at, r)| (p.plain_in(at..at + r.len), r.props.get("b").is_some(), r.props.get("i").is_some()))
        .filter(|(t, ..)| !t.is_empty())
        .collect();
    let want = [("<Figure ", true, false), ("1", false, true), (" end", false, false)];
    assert_eq!(looks, want.map(|(t, b, i)| (t.to_string(), b, i)));
}

#[test]
fn a_field_without_a_place_for_its_result_gets_one() {
    let c = |kind: &str| format!("<w:r><w:rPr><w:b/></w:rPr><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let bare = format!("{}<w:r><w:instrText>SEQ A</w:instrText></w:r>{}", c("begin"), c("end"));
    let body = p(&(t("x") + "<w:fldSimple w:instr=\"SEQ A\"/>" + &t("y")))
        + &p("<w:fldSimple w:instr=\"SEQ A\"></w:fldSimple>")
        + &p(&bare)
        + &p(&field("SEQ A", ""))
        + &p("");
    let mut d = open(&body);
    insert(&mut d, 4, 0, "z");
    freshen(&mut d);
    assert_eq!(text(&d), "x1y|2|3|4|z");
    let d = Document::open(&d.save().unwrap()).unwrap();
    assert_eq!(text(&d), "x1y|2|3|4|z");
    let results = d.snapshot().body().fields();
    assert_eq!(results.len(), 4);
    assert!(results.iter().all(|f| f.result.end.at - f.result.start.at == 1), "{results:?}");
    assert!(d.snapshot().body().paras()[2].run_at(3).unwrap().props.get("b").is_some(), "it looks like its mark");
}

#[test]
fn some_fields_are_left_alone() {
    let locked = field("SEQ A", "7").replacen("\"begin\"", "\"begin\" w:fldLock=\"1\"", 1);
    let in_locked = field_of("QUOTE x", &field("SEQ A", "7")).replacen("\"begin\"", "\"begin\" w:fldLock=\"1\"", 1);
    let in_code = field("IF 1 = 1 ", "yes").replacen("</w:r>", &format!("</w:r>{}", field("SEQ A", "7")), 1);
    let gone = format!(
        "<w:del w:id=\"5\">{}</w:del>",
        field("SEQ A", "7").replace("w:t>", "w:delText>").replace("w:t ", "w:delText ")
    );
    let there = field("REF b1 \\p", "oben")
        + &field("REF b1 \\p", "below")
        + &field("REF gone", "old")
        + &field("IF 1 = 2 a b", "c");
    let body = p(&mark("1", &t("One"))) + &p(&locked) + &p(&in_locked) + &p(&in_code) + &p(&gone) + &p(&there);
    let mut d = open(&(body + &p(&field("SEQ A", "7")) + &p("")));
    insert(&mut d, 7, 0, "z");
    freshen(&mut d);
    // Those that are left alone count too.
    assert_eq!(text(&d), "One|7|7|yes||obenaboveoldc|5|z");
}

#[test]
fn a_reference_to_the_text_around_it_does_not_grow() {
    let own = styled("Heading1", &(t("A ") + &field("STYLEREF 1", "x")));
    let marked = "<w:bookmarkStart w:id=\"1\" w:name=\"b\"/>".to_string() + &t("B ") + &field("REF b", "y");
    let mut d = open(&(own + &p(&(marked + "<w:bookmarkEnd w:id=\"1\"/>")) + &p(&t("z"))));
    insert(&mut d, 2, 0, "z");
    freshen(&mut d);
    assert_eq!(text(&d), "A x|B y|zz");
}

#[test]
fn a_reference_to_something_that_is_gone_keeps_its_words() {
    let see = p(&(t("see ") + &field("REF b1", "Figure 1") + &t(", ") + &field("STYLEREF 1", "One")));
    let mut d = open(&(p(&mark("1", &figure("1"))) + &styled("Heading1", &t("One")) + &see));
    let all = d.snapshot().body().paras()[0].len();
    let (from, to) = (at(&d, 0, 0), at(&d, 0, all));
    d.edit(None, |e| e.delete(from, to).map(|_| None)).unwrap();
    let (from, to) = (at(&d, 1, 0), at(&d, 1, 3));
    d.edit(None, |e| e.delete(from, to).map(|_| None)).unwrap();
    freshen(&mut d);
    assert_eq!(text(&d), "||see Figure 1, One");
}

/// As names of species in headings do.
#[test]
fn letters_that_slant_do_so_in_a_reference() {
    let slanted = |t: &str| format!("<w:r><w:rPr><w:i/><w:sz w:val=\"40\"/></w:rPr><w:t>{t}</w:t></w:r>");
    let title = t("Planting ") + &slanted("Avicennia") + &t(" here");
    let see = "<w:r><w:rPr><w:b/></w:rPr><w:t>old</w:t></w:r>";
    let mut d = open(&(styled("Heading1", &mark("1", &title)) + &p(&field_of("REF b1", see)) + &p("")));
    insert(&mut d, 2, 0, "z");
    freshen(&mut d);
    let shown = |d: &Document| {
        let p = d.snapshot().body().paras()[1].clone();
        let letters = p.spans().filter(|(at, r)| r.obj.is_none() && !p.plain_in(*at..at + r.len).is_empty());
        let look = |(at, r): (usize, &write_doc::model::Run)| {
            (p.plain_in(at..at + r.len), r.props.iter().map(|(k, _)| k.to_string()).collect::<Vec<_>>().join(" "))
        };
        letters.map(look).collect::<Vec<_>>()
    };
    let want = |all: &[(&str, &str)]| all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
    assert_eq!(shown(&d), want(&[("Planting ", "b"), ("Avicennia", "b i"), (" here", "b")]));
    // What comes in later does not slant because it stands beside.
    let id = d.snapshot().body().paras()[0].id;
    d.edit(None, |e| e.replace_text(at_of(id, 10), 19, "mangroves", Some(&Props::default())).map(|_| None)).unwrap();
    freshen(&mut d);
    assert_eq!(shown(&d), want(&[("Planting mangroves here", "b")]));
}

fn at_of(para: write_doc::model::NodeId, at: usize) -> Pos {
    Pos { para, at }
}

/// Fields that go over several paragraphs, as others make them, with their two ends in any of these.
#[test]
fn a_field_that_loses_one_end_keeps_the_other() {
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let begin = mark("begin") + "<w:r><w:instrText>QUOTE</w:instrText></w:r>" + &mark("separate");
    let body = p(&t("a"))
        + &p(&(t("b") + &begin + &t("c")))
        + &p(&t("d"))
        + &p(&(t("e") + &mark("end") + &t("f")))
        + &p(&t("g"));
    // Where a paragraph begins, ends, and is in its midst: `b` has three marks behind it, and `e` one.
    let places = [
        (0, 0),
        (0, 1),
        (1, 0),
        (1, 1),
        (1, 4),
        (1, 5),
        (2, 0),
        (2, 1),
        (3, 0),
        (3, 1),
        (3, 2),
        (3, 3),
        (4, 0),
        (4, 1),
    ];
    for (i, a) in places.iter().enumerate() {
        for z in &places[i..] {
            for apart in [false, true] {
                let mut d = open(&body);
                let (from, to) = (at(&d, a.0, a.1), at(&d, z.0, z.1));
                if apart && from.para == to.para {
                    continue;
                }
                let gone =
                    |e: &mut write_doc::Editor| if apart { e.delete_apart(from, to) } else { e.delete(from, to) };
                d.edit(None, |e| gone(e).map(|p| Some(Selection::caret(p)))).unwrap();
                let xml = part(&d, "word/document.xml");
                let (begins, ends) = (xml.find("\"begin\""), xml.find("\"end\""));
                // It goes only when both its ends do.
                let whole = *a <= (1, 1) && *z >= (3, 2);
                let told = format!("{a:?} to {z:?}, apart: {apart}: {xml}");
                assert_eq!((begins.is_none(), ends.is_none()), (whole, whole), "{told}");
                assert!(begins <= ends && xml.contains("QUOTE") != whole, "{told}");
                d.undo().unwrap();
                assert_eq!(text(&d), "a|bc|d|ef|g", "{told}");
            }
        }
    }
}

#[test]
fn an_emptied_cell_has_nothing_of_a_field_left() {
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let field = p(&(mark("begin") + "<w:r><w:instrText>QUOTE</w:instrText></w:r>" + &mark("separate") + &t("a")))
        + &p(&(mark("end") + &t("b")));
    let cell = |text: &str| format!("<w:tc>{text}</w:tc>");
    let mut d = open(&format!(
        "<w:tbl><w:tblPr/><w:tblGrid/><w:tr>{}{}</w:tr></w:tbl>{}",
        cell(&field),
        cell(&p(&t("c"))),
        p(&t("d"))
    ));
    let s = Selection { anchor: at(&d, 0, 0), head: at(&d, 2, 1) };
    d.edit(None, |e| e.delete_chosen(s).map(|p| Some(Selection::caret(p)))).unwrap();
    let xml = part(&d, "word/document.xml");
    assert_eq!((text(&d).as_str(), xml.contains("fldChar")), ("||d", false), "{xml}");
}
