//! Finding and replacing text.
mod util;
use util::*;
use write_session::{Query, Session};

fn q(text: &str) -> Query {
    Query { text: text.into(), ..Query::default() }
}

fn count(s: &Session, q: &Query) -> usize {
    s.find(q).len()
}

#[test]
fn finds_what_a_reader_would_call_the_same() {
    let s = open(&(p("Word word WORDS don’t") + &p("sword “word”") + &p("Straße ÉCOLE école a\u{A0}b")));
    assert_eq!(count(&s, &q("word")), 5);
    assert_eq!(count(&s, &Query { case: true, ..q("word") }), 3);
    assert_eq!(count(&s, &Query { whole: true, ..q("word") }), 3);
    assert_eq!(count(&s, &q("don't")), 1);
    assert_eq!(count(&s, &q("\"word\"")), 1);
    assert_eq!(count(&s, &q("école")), 2);
    assert_eq!(count(&s, &q("a b")), 1);
    assert_eq!((count(&s, &q("")), count(&s, &q("zzz"))), (0, 0));
}

#[test]
fn passes_over_codes_and_hidden_text() {
    let body = "<w:p><w:r><w:t>see </w:t></w:r><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>REF see</w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>table</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:t xml:space=\"preserve\"> 5</w:t></w:r><w:r><w:rPr><w:vanish/></w:rPr><w:t>see</w:t></w:r></w:p>";
    let mut s = open(body);
    assert_eq!(count(&s, &q("see")), 1);
    assert!(s.find_next(&q("table 5"), false));
    assert_eq!(s.words_selected(), 2);
}

#[test]
fn goes_from_one_to_the_next_and_around() {
    let mut s = open(&(p("a b a") + &p("b a")));
    let a = q("a");
    let mut next = |back| {
        assert!(s.find_next(&a, back));
        see(&s)
    };
    assert_eq!(next(false), "<a| b a¶b a");
    assert_eq!(next(false), "a b <a|¶b a");
    assert_eq!(next(false), "a b a¶b <a|");
    assert_eq!(next(false), "<a| b a¶b a");
    assert_eq!(next(true), "a b a¶b <a|");
    assert_eq!(next(true), "a b <a|¶b a");
    assert_eq!(s.found_here(&s.find(&a)), Some(1));
    assert!(!s.find_next(&q("x"), false));
    // While a word is typed into the box, the same place goes on being the one.
    select(&mut s, (0, 2), (0, 2));
    s.find_next(&q("b"), false);
    s.find_next(&q("b a"), false);
    assert_eq!(see(&s), "a <b a|¶b a");
}

#[test]
fn replaces_one_after_the_other() {
    let mut s = open(&p("cat and Cat and CAT"));
    let cat = q("cat");
    s.replace(&cat, "dog").unwrap();
    // The first press only shows what will be replaced.
    assert_eq!(see(&s), "<cat| and Cat and CAT");
    s.replace(&cat, "dog").unwrap();
    assert_eq!(see(&s), "dog and <Cat| and CAT");
    s.replace(&cat, "dog").unwrap();
    s.replace(&cat, "dog").unwrap();
    assert_eq!(see(&s), "dog and Dog and DOG|");
    s.undo().unwrap();
    assert_eq!(see(&s), "dog and Dog and <CAT|");
}

#[test]
fn replaces_all_in_one_step() {
    let body = "<w:p><w:r><w:t xml:space=\"preserve\">a cat </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>c</w:t></w:r><w:r><w:t>at ca</w:t></w:r></w:p>";
    let mut s = open(&(body.to_string() + &p("cat")));
    select(&mut s, (0, 12), (0, 12));
    assert_eq!(s.replace_all(&q("cat"), "cat cat").unwrap(), 3);
    let first = "<p><r><t>a cat cat </t></r><r><rPr><b/></rPr><t>cat cat</t></r><r><t> ca</t></r></p>";
    assert_eq!(saved(&s), format!("{first}<p><r><t>cat cat</t></r></p>"));
    s.undo().unwrap();
    assert!(!s.can_undo());
    assert_eq!(count(&s, &q("cat")), 3);
    // With nothing, it goes. Exact letters stay as they were given.
    assert_eq!(s.replace_all(&Query { case: true, ..q("cat") }, "").unwrap(), 3);
    assert_eq!(see(&s), "a   ca|¶");
    assert_eq!(s.replace_all(&q("cat"), "x").unwrap(), 0);
}

/// Some text around a word that something else encloses.
fn around(open: &str, close: &str) -> String {
    let run = |t: &str| format!("<w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    format!("<w:p>{}{open}{}{close}{}</w:p>", run("see "), run("word"), run(" now"))
}

const WRAPS: [(&str, &str); 4] = [
    ("<w:hyperlink w:anchor=\"there\">", "</w:hyperlink>"),
    ("<w:ins w:id=\"7\" w:author=\"A\">", "</w:ins>"),
    ("<w:hyperlink w:anchor=\"there\"><w:ins w:id=\"7\" w:author=\"A\">", "</w:ins></w:hyperlink>"),
    ("<w:fldSimple w:instr=\"QUOTE word\">", "</w:fldSimple>"),
];

#[test]
fn a_link_keeps_what_replaces_its_word() {
    for (open_, close) in WRAPS {
        let mut s = open(&around(open_, close));
        assert_eq!(s.replace_all(&q("word"), "whole dog").unwrap(), 1);
        assert_eq!(see(&s).replace('|', ""), "see whole dog now");
        assert_eq!(saved(&s), saved(&open(&around(open_, close).replace(">word<", ">whole dog<"))));
        // One by one it is the same, and the caret goes on behind it.
        let mut s = open(&around(open_, close));
        assert!(s.find_next(&q("word"), false));
        s.replace(&q("word"), "dog").unwrap();
        assert_eq!(see(&s), "see dog| now");
        // Without its last word there is no link either.
        let mut s = open(&around(open_, close));
        s.replace_all(&q("word"), "").unwrap();
        assert_eq!(saved(&s), "<p><r><t>see  now</t></r></p>");
    }
}

#[test]
fn typing_over_a_link_puts_the_text_in_its_place() {
    for (open_, close) in WRAPS {
        let mut s = open(&around(open_, close));
        s.find_next(&q("word"), false);
        s.input("dog").unwrap();
        assert_eq!(see(&s), "see dog| now");
        s.input("s").unwrap();
        assert_eq!(see(&s), "see dogs| now");
        while s.can_undo() {
            s.undo().unwrap();
        }
        assert_eq!(saved(&s), saved(&open(&around(open_, close))));
    }
}

#[test]
fn an_empty_field_elsewhere_is_left_alone() {
    let page = "<w:fldSimple w:instr=\"PAGE\"/>";
    let body = p("one two").replace("</w:p>", &format!("{page}</w:p>")).replace("<w:p>", &format!("<w:p>{page}"));
    let mut s = open(&body);
    s.replace_all(&q("two"), "").unwrap();
    s.go(write_session::Motion::Start, false);
    s.go(write_session::Motion::Right, false);
    s.erase(write_session::Motion::Right).unwrap();
    assert_eq!(saved(&s).matches("PAGE").count(), 2, "{}", saved(&s));
}

#[test]
fn notes_and_pictures_between_the_letters_stay() {
    let body = "<w:p><w:r><w:t>the en</w:t></w:r><w:commentRangeStart w:id=\"1\"/><w:r><w:t>d</w:t></w:r>\
                <w:r><w:footnoteReference w:id=\"2\"/></w:r><w:commentRangeEnd w:id=\"1\"/><w:r><w:t>. The end.</w:t></w:r></w:p>";
    let mut s = open(body);
    assert_eq!(s.replace_all(&q("end."), "stop!").unwrap(), 2);
    assert_eq!(see(&s).replace('|', ""), "the stop! The stop!");
    for kept in ["<footnoteReference id=\"2\"/>", "<commentRangeStart", "<commentRangeEnd"] {
        assert!(saved(&s).contains(kept), "{kept}: {}", saved(&s));
    }
}
