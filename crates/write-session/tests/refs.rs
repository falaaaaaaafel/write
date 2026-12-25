//! Bookmarks, captions, and references to them.
mod util;
use util::*;
use write_doc::{Reference, Show, Target, TargetKind, Way};
use write_session::{Error, Motion, Session};

fn marked(name: &str, content: &str) -> String {
    let id = name.len();
    format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{name}\"/>{content}<w:bookmarkEnd w:id=\"{id}\"/>")
}

fn t(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

fn para(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

fn names(s: &Session) -> Vec<String> {
    s.bookmarks().into_iter().map(|b| b.name).collect()
}

/// What a bookmark is about.
fn about(s: &Session, name: &str) -> String {
    let b = s.bookmarks().into_iter().find(|b| b.name == name).expect("there is such a bookmark");
    assert_eq!(b.range.start.para, b.range.end.para);
    s.snapshot().para(b.range.start.para).unwrap().plain_in(b.range.start.at..b.range.end.at)
}

#[test]
fn a_part_of_the_text_gets_a_name() {
    let mut s = open(&(p("one two three") + &p("four")));
    select(&mut s, (0, 4), (0, 7));
    s.set_bookmark("Second").unwrap();
    let start =
        "<p><r><t>one </t></r><bookmarkStart id=\"1\" name=\"Second\"/><r><t>two</t></r><bookmarkEnd id=\"1\"/>";
    assert!(saved(&s).contains(start), "{}", saved(&s));
    assert_eq!(see(&s), "one <two| three¶four");
    // A place without text can have one too.
    s.go(Motion::End, false);
    s.set_bookmark("Last").unwrap();
    assert_eq!(names(&s), ["Second", "Last"]);
    // The same name again takes it from where it was. Capitals make no other name.
    s.go(Motion::Start, false);
    s.go(Motion::WordRight, true);
    s.set_bookmark("second").unwrap();
    assert_eq!(names(&s), ["second", "Last"]);
    assert_eq!(about(&s, "second"), "one ");
    s.undo().unwrap();
    assert_eq!(about(&s, "Second"), "two");
    s.delete_bookmark("SECOND").unwrap();
    assert_eq!(names(&s), ["Last"]);
    assert!(!saved(&s).contains("Second") && !saved(&s).contains("id=\"1\""));
}

#[test]
fn names_that_word_does_not_know_are_refused() {
    let mut s = open(&p("text"));
    for bad in ["", "1st", "two words", "a-b", "x".repeat(41).as_str()] {
        assert!(matches!(s.set_bookmark(bad), Err(Error::BookmarkName)), "{bad}");
    }
    for good in ["a", "Bab_1", "_hidden", "Größe", "x".repeat(40).as_str()] {
        s.set_bookmark(good).unwrap();
    }
}

#[test]
fn the_caret_goes_to_a_bookmark() {
    let between =
        "<w:bookmarkStart w:id=\"9\" w:name=\"between\"/>".to_string() + &p("three") + "<w:bookmarkEnd w:id=\"9\"/>";
    let mut s = open(&(p("one") + &para(&(t("a ") + &marked("word", &t("two")) + &t(" z"))) + &between + &p("four")));
    assert_eq!(names(&s), ["word", "between"]);
    assert!(s.go_to_bookmark("Word").unwrap());
    assert_eq!(see(&s), "one¶a <two| z¶three¶four");
    assert!(s.go_to_bookmark("between").unwrap());
    assert_eq!(see(&s), "one¶a two z¶<three|¶four");
    assert!(!s.go_to_bookmark("nowhere").unwrap());
    // Marks between paragraphs go too.
    s.delete_bookmark("between").unwrap();
    assert!(!saved(&s).contains("id=\"9\""), "{}", saved(&s));
}

#[test]
fn a_header_can_have_one() {
    let mut s = open(&(p("text")));
    s.enter_margin(0, false).unwrap();
    s.input("Title").unwrap();
    s.go(Motion::LineStart, true);
    s.set_bookmark("title").unwrap();
    s.leave_margin().unwrap();
    assert!(s.go_to_bookmark("title").unwrap());
    s.input("Other").unwrap();
    s.leave_margin().unwrap();
    assert_eq!(see(&s).replace('|', ""), "text");
}

/// References to a whole paragraph, such as a heading, must not lose what is written at its ends.
#[test]
fn what_is_typed_at_the_ends_of_a_heading_belongs_to_its_bookmark() {
    let head = para(&marked("_Ref1", &t("Heading")));
    let mut s = open(&(p("x") + &head + &p("y")));
    s.go(Motion::ParaDown, false);
    s.input("A ").unwrap();
    s.go(Motion::LineEnd, false);
    s.input("!").unwrap();
    s.input("?").unwrap();
    assert_eq!(about(&s, "_Ref1"), "A Heading!?");
    // Also in its place.
    s.go(Motion::LineStart, true);
    s.input("New").unwrap();
    assert_eq!(about(&s, "_Ref1"), "New");
    s.go(Motion::LineStart, true);
    s.erase(Motion::Left).unwrap();
    // New paragraphs do not.
    let mut s = open(&(p("x") + &head + &p("y")));
    s.go(Motion::ParaDown, false);
    s.enter().unwrap();
    s.go(Motion::LineEnd, false);
    s.enter().unwrap();
    s.input("more").unwrap();
    assert_eq!(about(&s, "_Ref1"), "Heading");
    // A bookmark of a label and a number is not about the text that comes after them.
    let field = "<w:fldSimple w:instr=\"SEQ Figure\"><w:r><w:t>1</w:t></w:r></w:fldSimple>";
    let mut s = open(&para(&marked("_Ref1", &(t("Figure ") + field))));
    s.go(Motion::LineEnd, false);
    s.input(" Map").unwrap();
    assert_eq!(about(&s, "_Ref1"), "Figure 1");
}

#[test]
fn a_word_with_a_bookmark_can_be_replaced() {
    let mut s = open(&para(&(t("a ") + &marked("word", &t("two")) + &t(" z"))));
    s.go_to_bookmark("word").unwrap();
    s.input("three").unwrap();
    assert_eq!(see(&s), "a three| z");
    assert_eq!(about(&s, "word"), "three");
    // When it is deleted, its place still has the name.
    s.go_to_bookmark("word").unwrap();
    s.erase(Motion::Right).unwrap();
    assert_eq!(about(&s, "word"), "");
    // A heading that is written again has its bookmark again.
    let mut s = open(&para(&marked("_Ref1", &t("Heading"))));
    s.go(Motion::LineEnd, true);
    s.erase(Motion::Right).unwrap();
    s.input("New").unwrap();
    assert_eq!((names(&s).len(), see(&s).as_str()), (1, "New|"));
    assert_eq!(about(&s, "_Ref1"), "New");
}

fn text(s: &Session) -> Vec<String> {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

fn field(code: &str, result: &str) -> String {
    format!("<w:fldSimple w:instr=\"{code}\">{}</w:fldSimple>", t(result))
}

/// A heading or an item of the list with numbers.
fn numbered(style: &str, text: &str) -> String {
    format!(
        "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr>{}</w:p>",
        t(text)
    )
}

/// Two chapters with a figure each, and a line for references at the start.
fn book() -> Session {
    let figure = |n: usize, text: &str| para(&(t("Figure ") + &field("SEQ Figure", &n.to_string()) + &t(text)));
    let parts = [
        p("See "),
        numbered("Heading1", "Method"),
        figure(1, ": A map"),
        numbered("ListParagraph", "A point"),
        numbered("Heading1", "Results"),
        figure(2, ""),
        para(&(marked("here", &t("The text")) + &marked("_hidden", &t(" more")))),
    ];
    let mut s = open(&parts.concat());
    s.go(Motion::LineEnd, false);
    s
}

fn listed(s: &Session, kind: TargetKind) -> Vec<String> {
    s.targets(&kind).into_iter().map(|t| t.text).collect()
}

fn target(s: &Session, kind: TargetKind, text: &str) -> Target {
    let mut all = s.targets(&kind).into_iter();
    all.find(|t| t.text == text).unwrap_or_else(|| panic!("there is no “{text}”"))
}

/// What a new reference says.
fn says(s: &mut Session, to: &Target, how: Reference) -> String {
    let was = text(s)[0].clone();
    s.insert_reference(to, &how).unwrap();
    let now = text(s)[0].clone();
    now.strip_prefix(&was).unwrap().to_string()
}

#[test]
fn everything_that_a_reference_can_lead_to_is_listed() {
    let s = book();
    assert_eq!(listed(&s, TargetKind::Heading), ["1. Method", "3. Results"]);
    assert_eq!(listed(&s, TargetKind::Numbered), ["1. Method", "2. A point", "3. Results"]);
    assert_eq!(listed(&s, TargetKind::Caption("figure".into())), ["Figure 1: A map", "Figure 2"]);
    assert_eq!(listed(&s, TargetKind::Caption("Table".into())), [""; 0]);
    assert_eq!(listed(&s, TargetKind::Bookmark), ["here"]);
}

#[test]
fn a_reference_to_a_heading_keeps_up_with_it() {
    let mut s = book();
    let to = target(&s, TargetKind::Heading, "3. Results");
    assert_eq!(says(&mut s, &to, Reference::default()), "Results");
    assert_eq!(see(&s).split('¶').next(), Some("See Results|"));
    let name = names(&s).into_iter().find(|n| n.starts_with("_Ref")).unwrap();
    assert_eq!(about(&s, &name), "Results");
    let xml = saved(&s).replace("</r><r>", "");
    assert!(
        xml.contains(&format!(
            "<instrText> REF {name} \\h </instrText><fldChar fldCharType=\"separate\"/><t>Results</t>"
        )),
        "{xml}"
    );
    // The next one leads to the same bookmark.
    let to = target(&s, TargetKind::Heading, "3. Results");
    let number = |way| Reference { show: Show::Number(way), ..Default::default() };
    assert_eq!(says(&mut s, &to, number(Way::Near)), "3");
    assert_eq!(says(&mut s, &to, Reference { show: Show::Page, ..Default::default() }), "1");
    assert_eq!(says(&mut s, &to, Reference { show: Show::Beside, ..Default::default() }), "below");
    assert_eq!(says(&mut s, &to, Reference { beside: true, ..number(Way::Own) }), "3 below");
    assert_eq!(names(&s).iter().filter(|n| n.starts_with("_Ref")).count(), 1);
    // One step for undo each.
    s.undo().unwrap();
    assert_eq!(text(&s)[0], "See Results31below");
    // What is written at the end of the heading is told too.
    let id = para_of(&s, "Results");
    s.select(id, id);
    s.go(Motion::LineEnd, false);
    s.input(" and more").unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s)[0], "See Results and more31below");
}

fn para_of(s: &Session, text: &str) -> write_doc::Pos {
    write_doc::Pos { para: util::para(s, text).id, at: 0 }
}

#[test]
fn a_caption_can_be_told_in_parts() {
    let mut s = book();
    let to = target(&s, TargetKind::Caption("Figure".into()), "Figure 1: A map");
    let how = |show| Reference { show, link: false, ..Default::default() };
    assert_eq!(says(&mut s, &to, how(Show::LabelAndNumber)), "Figure 1");
    assert!(!saved(&s).contains(" \\h </instrText>"));
    let to = target(&s, TargetKind::Caption("Figure".into()), "Figure 1: A map");
    assert_eq!(says(&mut s, &to, how(Show::CaptionText)), "A map");
    let to = target(&s, TargetKind::Caption("Figure".into()), "Figure 1: A map");
    assert_eq!(says(&mut s, &to, how(Show::Text)), "Figure 1: A map");
    let about: Vec<String> = names(&s).iter().filter(|n| n.starts_with("_Ref")).map(|n| about(&s, n)).collect();
    assert_eq!(about.len(), 3);
    assert!(["Figure 1", "A map", "Figure 1: A map"].iter().all(|a| about.contains(&a.to_string())), "{about:?}");
    // Text that comes after the number is not told with it.
    let id = para_of(&s, "Figure 2");
    let to = target(&s, TargetKind::Caption("Figure".into()), "Figure 2");
    assert_eq!(says(&mut s, &to, how(Show::LabelAndNumber)), "Figure 2");
    s.select(id, id);
    s.go(Motion::LineEnd, false);
    s.input(" The end").unwrap();
    s.freshen().unwrap();
    assert!(text(&s)[0].ends_with("Figure 2"));
}

#[test]
fn a_reference_takes_the_place_of_what_is_selected_and_looks_like_it() {
    let mut s =
        open(&(para("<w:r><w:rPr><w:b/></w:rPr><w:t>see xx!</w:t></w:r>") + &para(&marked("here", &t("The text")))));
    select(&mut s, (0, 4), (0, 6));
    let to = target(&s, TargetKind::Bookmark, "here");
    s.insert_reference(&to, &Reference::default()).unwrap();
    assert_eq!(see(&s), "see The text|!¶The text");
    let xml = saved(&s);
    assert!(xml.contains("<rPr><b/></rPr><t>see </t>") && xml.contains("<t>The text</t>"), "{xml}");
    assert!(xml.contains(" REF here \\h "));
    assert_eq!(xml.matches("<bookmarkStart").count(), 1);
    assert_eq!(s.look().letter(|c| c.bold), Some(true));
}

/// A paragraph that moves past the end of a bookmark leaves the beginning behind, and the caret stays by its letter.
#[test]
fn a_moved_paragraph_keeps_the_caret() {
    let mut s = open(&(p("one") + &p("two") + &p("three")));
    select(&mut s, (0, 0), (1, 2));
    s.set_bookmark("place").unwrap();
    s.go_to_bookmark("place").unwrap();
    s.go(Motion::Start, false);
    s.go(Motion::Right, false);
    s.go(Motion::Right, false);
    s.move_paras(true).unwrap();
    assert_eq!(see(&s), "two¶on|e¶three");
    s.input("x").unwrap();
    assert_eq!(see(&s), "two¶onx|e¶three");
}
