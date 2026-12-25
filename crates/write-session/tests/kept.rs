//! Text that Write keeps up to date, such as references: what one types into it would go again.
mod util;
use util::*;
use write_session::{Beside, Error, Motion, Session};

fn t(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

fn field(code: &str, result: &str) -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = format!("<w:r><w:instrText xml:space=\"preserve\"> {code} </w:instrText></w:r>");
    format!("{}{code}{}{result}{}", c("begin"), c("separate"), c("end"))
}

fn para(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

/// A reference to the text of the second paragraph.
fn told(code: &str) -> Session {
    let named =
        "<w:bookmarkStart w:id=\"1\" w:name=\"here\"/>".to_string() + &t("a place") + "<w:bookmarkEnd w:id=\"1\"/>";
    open(&(para(&(t("see ") + &field(code, &t("a place")) + &t(" end"))) + &para(&named)))
}

fn text(s: &Session) -> Vec<String> {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

/// Puts the caret so many steps after the start of the text.
fn step(s: &mut Session, steps: usize) {
    s.go(Motion::Start, false);
    (0..steps).for_each(|_| s.go(Motion::Right, false));
}

#[test]
fn nothing_can_be_typed_into_a_reference() {
    let mut s = told("REF here \\h");
    let before = see(&s).replace('|', "");
    for n in 5..11 {
        step(&mut s, n);
        let tries: [(&str, Result<(), Error>); 5] = [
            ("typing", s.input("x")),
            ("composing", s.compose("x", 1)),
            ("a paragraph", s.enter()),
            ("text", s.paste_text("x")),
            ("a page", s.page_break()),
        ];
        for (what, done) in &tries {
            assert!(matches!(done, Err(Error::Told)), "{what} after {n}: {done:?}");
        }
        assert_eq!(see(&s).replace('|', ""), before);
    }
    // Beside it there is room.
    step(&mut s, 4);
    s.input("<").unwrap();
    s.go(Motion::WordRight, false);
    s.go(Motion::WordRight, false);
    s.go(Motion::Left, false);
    assert_eq!(see(&s), "see <a place| end¶a place");
    s.input(">").unwrap();
    s.freshen().unwrap();
    assert_eq!(see(&s), "see <a place>| end¶a place");
}

#[test]
fn erasing_takes_a_reference_as_a_whole() {
    for (steps, motion) in [(11, Motion::Left), (11, Motion::WordLeft), (4, Motion::Right), (7, Motion::Left)] {
        let mut s = told("REF here \\h");
        step(&mut s, steps);
        s.erase(motion).unwrap();
        assert_eq!(s.copy().unwrap().text(), "a place", "{steps} {motion:?}");
        s.erase(motion).unwrap();
        assert_eq!(see(&s), "see | end¶a place");
        assert!(!saved(&s).contains("fldChar"), "{}", saved(&s));
        s.undo().unwrap();
        assert!(see(&s).contains("a place"));
    }
    // A part of it can't go.
    let mut s = told("REF here \\h");
    select(&mut s, (0, 0), (0, 0));
    (0..6).for_each(|_| s.go(Motion::Right, true));
    assert!(matches!(s.erase(Motion::Left), Err(Error::Told)));
    assert!(matches!(s.input("x"), Err(Error::Told)));
}

#[test]
fn nothing_can_be_dropped_into_a_reference() {
    let mut s = told("REF here \\h");
    step(&mut s, 7);
    let (inside, all) = (s.selection().head, text(&s));
    s.go(Motion::Start, false);
    s.go(Motion::WordRight, true);
    for copy in [false, true] {
        assert!(matches!(s.move_selection(inside, copy), Err(Error::Told)));
    }
    // Nor can a part of it go somewhere else. A copy of that is only text.
    let start = s.selection().anchor;
    step(&mut s, 5);
    (0..3).for_each(|_| s.go(Motion::Right, true));
    assert!(matches!(s.move_selection(start, false), Err(Error::Told)));
    assert_eq!(text(&s), all);
    s.move_selection(start, true).unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s), [" plsee a place end", "a place"]);
}

/// Nothing changes these, so that what one writes stays.
#[test]
fn a_field_that_stays_as_it_is_can_be_written_in() {
    for code in ["REF gone", "PAGEREF gone", "QUOTE x", "DATE"] {
        let mut s = told(code);
        step(&mut s, 5);
        s.input("x").unwrap();
        s.freshen().unwrap();
        assert_eq!(see(&s), "see ax| place end¶a place", "{code}");
    }
    let body = para(&field("REF here", &t("old")).replacen("\"begin\"", "\"begin\" w:fldLock=\"1\"", 1));
    let mut s = open(&body);
    step(&mut s, 1);
    s.input("x").unwrap();
    assert_eq!(see(&s), "ox|ld");
}

fn with_table() -> Session {
    let head = |t: &str| format!("<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>");
    let mut s = open(&(p("") + &head("One") + &head("Two")));
    s.insert_contents(&write_doc::Contents::headings(3), false).unwrap();
    s
}

#[test]
fn a_table_of_contents_goes_as_a_whole() {
    let mut s = with_table();
    let all = blocks(&s);
    let line = |s: &Session| see(s).split('¶').position(|p| p.contains('|')).unwrap();
    s.go(Motion::Start, false);
    s.go(Motion::Right, false);
    assert_eq!(line(&s), 0);
    assert!(matches!(s.input("x"), Err(Error::Told)));
    assert!(matches!(s.erase(Motion::Right), Err(Error::Told)));
    assert_eq!(blocks(&s), all);
    // All that shows of it is selected.
    s.go(Motion::Start, false);
    s.go(Motion::ParaDown, true);
    s.go(Motion::LineEnd, true);
    s.erase(Motion::Left).unwrap();
    assert!(!saved(&s).contains("fldChar") && !saved(&s).contains("instrText"), "{}", saved(&s));
    s.freshen().unwrap();
    assert_eq!(blocks(&s).iter().filter(|b| !b.is_empty()).count(), 2, "{:?}", blocks(&s));
    s.undo().unwrap();
    assert_eq!(blocks(&s), all);
    // There is room above it.
    s.go(Motion::Start, false);
    s.enter().unwrap();
    s.freshen().unwrap();
    assert_eq!(blocks(&s)[1..], all);
}

/// The table goes on until the start of the second heading, so what comes after the first chapter is in it.
#[test]
fn no_heading_can_be_added_in_a_table_of_contents() {
    let styled = |content: &str| para(&format!("<w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr>{content}"));
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = "<w:r><w:instrText xml:space=\"preserve\"> TOC \\o &quot;1-3&quot; \\u </w:instrText></w:r>";
    let table = para(&(c("begin") + code + &c("separate") + &t("One\t1"))) + &para(&t("Two\t1"));
    let mut s = open(&(styled(&t("One")) + &table + &styled(&(c("end") + &t("Two"))) + &para(&t("text"))));
    let before = see(&s);
    assert!(matches!(s.add_heading(0, Beside::After), Err(Error::Told)));
    assert!(matches!(s.add_heading(0, Beside::Below), Err(Error::Told)));
    assert!(matches!(s.add_heading(1, Beside::Before), Err(Error::Told)));
    assert_eq!(see(&s), before);
    s.add_heading(0, Beside::Before).unwrap();
    s.input("Zero").unwrap();
    s.add_heading(2, Beside::After).unwrap();
    s.input("Three").unwrap();
    assert_eq!(text(&s).last().unwrap(), "Three");
}
