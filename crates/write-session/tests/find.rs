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
