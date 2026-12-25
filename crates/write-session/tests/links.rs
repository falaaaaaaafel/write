//! Links to other places, in the document and on the web.
mod util;
use util::*;
use write_doc::{LinkGoal, TargetKind, field::LinkTo, package::Package};
use write_session::{Error, Motion, Session};

fn web(to: &str) -> LinkGoal {
    LinkGoal::Address(to.into())
}

fn rels(s: &Session) -> String {
    let file = Package::read(&s.draft().save().unwrap()).unwrap();
    String::from_utf8(file.get("word/_rels/document.xml.rels").unwrap().to_vec()).unwrap()
}

/// Where the link at the caret leads, and its text.
fn here(s: &Session) -> Option<(String, String)> {
    s.link_here().map(|l| {
        let to = match l.to {
            LinkTo::Address(a) => a,
            LinkTo::Bookmark(b) => format!("#{b}"),
        };
        (to, l.text)
    })
}

#[test]
fn what_is_selected_becomes_a_link() {
    let mut s = open(&p("see the guide today"));
    select(&mut s, (0, 8), (0, 13));
    assert_eq!(here(&s), None);
    assert_eq!(s.link_text().as_deref(), Some("guide"));
    s.set_link(&web("https://example.org/a?b=1&c"), None).unwrap();
    let xml = saved(&s);
    let (before, rest) = xml.split_once("<hyperlink r:id=\"").unwrap();
    assert!(before.ends_with("<t>see the </t></r>"), "{before}");
    let id = rest.split('"').next().unwrap();
    assert!(
        rest.contains(
            "history=\"1\"><r><rPr><rStyle val=\"Hyperlink\"/></rPr><t>guide</t></r></hyperlink><r><t> today</t></r>"
        ),
        "{rest}"
    );
    let rels = rels(&s);
    let rel = rels.split("<Relationship ").find(|r| r.contains(&format!("Id=\"{id}\""))).unwrap();
    assert!(rel.contains("Target=\"https://example.org/a?b=1&amp;c\"") && rel.contains("TargetMode=\"External\""));
    // What is typed after it is no part of it.
    assert_eq!(see(&s), "see the guide| today");
    assert_eq!(here(&s), None);
    s.input("!").unwrap();
    assert!(saved(&s).contains("</hyperlink><r><t>! today</t></r>"));
    s.go(Motion::Left, false);
    s.go(Motion::Left, false);
    assert_eq!(here(&s), Some(("https://example.org/a?b=1&c".into(), "guide".into())));
    // One step back each.
    (0..2).for_each(|_| s.undo().unwrap());
    assert!(!saved(&s).contains("hyperlink"));
    assert_eq!(see(&s), "see the <guide| today");
}

#[test]
fn a_link_can_have_other_words() {
    let mut s = open(&p("see "));
    s.go(Motion::LineEnd, false);
    assert_eq!(s.link_text().as_deref(), Some(""));
    // Without words it shows where it leads.
    s.set_link(&web("www.example.org"), Some("")).unwrap();
    assert_eq!(see(&s), "see www.example.org|");
    s.go(Motion::Left, false);
    assert_eq!(here(&s), Some(("https://www.example.org".into(), "www.example.org".into())));
    s.set_link(&web("someone@example.org"), Some("me")).unwrap();
    assert_eq!(see(&s), "see me|");
    s.go(Motion::Left, false);
    assert_eq!(here(&s), Some(("mailto:someone@example.org".into(), "me".into())));
    assert_eq!(saved(&s).matches("<hyperlink").count(), 1);
    // Taken off, the words stay as they would be without it.
    s.remove_link().unwrap();
    assert_eq!(see(&s), "see m|e");
    assert!(saved(&s).contains("<p><r><t>see me</t></r></p>"), "{}", saved(&s));
    assert!(matches!(s.set_link(&web("  "), None), Err(Error::NoAddress)));
}

#[test]
fn a_link_can_lead_to_a_heading_and_to_the_top() {
    let head = "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>Results</w:t></w:r></w:p>";
    let mut s = open(&(p("see below") + head + &p("back")));
    select(&mut s, (0, 4), (0, 9));
    let to = s.targets(&TargetKind::Heading).remove(0);
    s.set_link(&LinkGoal::Place(to), None).unwrap();
    let name = s.bookmarks().remove(0).name;
    assert!(name.starts_with("_Ref"));
    assert!(saved(&s).contains(&format!("<hyperlink anchor=\"{name}\" history=\"1\">")));
    s.go(Motion::End, false);
    s.go(Motion::LineStart, true);
    s.set_link(&LinkGoal::Top, None).unwrap();
    assert!(saved(&s).contains("<hyperlink anchor=\"_top\" history=\"1\">"));
    // Both can be followed.
    assert!(s.go_to_bookmark(&name).unwrap());
    assert_eq!(see(&s), "see below¶<Results|¶back");
    assert!(s.go_to_bookmark("_top").unwrap());
    assert_eq!(see(&s), "|see below¶Results¶back");
}

#[test]
fn links_that_are_fields_can_change_too() {
    let link = "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText> HYPERLINK \"http://old.example\" </w:instrText></w:r>\
                <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>old words</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>";
    let body = format!("<w:p>{link}</w:p>");
    let mut s = open(&body);
    select(&mut s, (0, 5), (0, 5));
    assert_eq!(here(&s), Some(("http://old.example".into(), "old words".into())));
    s.set_link(&web("http://new.example/a b"), None).unwrap();
    assert!(saved(&s).contains(" HYPERLINK \"http://new.example/a b\" "), "{}", saved(&s));
    s.go(Motion::Left, false);
    s.remove_link().unwrap();
    assert!(saved(&s).contains("<p><r><t>old words</t></r></p>"), "{}", saved(&s));
    // What it tells besides stays.
    let told = body.replace("old.example\"", "old.example\" \\l \"part\" \\o \"A tip\" \\t \"_blank\"");
    let mut s = open(&told);
    select(&mut s, (0, 5), (0, 5));
    s.set_link(&web("http://new.example"), None).unwrap();
    let wanted = " HYPERLINK \"http://new.example\" \\o \"A tip\" \\t \"_blank\" ";
    assert!(saved(&s).contains(wanted), "{}", saved(&s));
}

#[test]
fn a_link_is_found_under_the_mouse() {
    let mut s = open(&(p("one two three") + &p("four")));
    select(&mut s, (0, 4), (0, 7));
    s.set_link(&web("https://example.org"), None).unwrap();
    let id = s.snapshot().body().paras()[0].id;
    let at = |s: &Session, from: usize| {
        let (page, r) = s.layout().cover(id, from..from + 1)[0];
        s.link_under(page, r.x + r.w / 2.0, r.y + r.h / 2.0).map(|l| l.0)
    };
    // The letters of “two” come after the mark that begins the link.
    assert_eq!(at(&s, 6), Some(LinkTo::Address("https://example.org".into())));
    assert_eq!(at(&s, 1), None);
    assert_eq!(at(&s, 11), None);
}

#[test]
fn a_link_over_more_paragraphs_is_one_in_each() {
    let mut s = open(&(p("one") + "<w:p/>" + &p("two")));
    select(&mut s, (0, 1), (2, 2));
    assert_eq!(s.link_text(), None);
    s.set_link(&web("https://example.org"), Some("not used")).unwrap();
    let xml = saved(&s);
    assert_eq!(xml.matches("<hyperlink").count(), 2, "{xml}");
    let paras: Vec<String> = s.snapshot().body().paras().iter().map(|p| p.plain()).collect();
    assert_eq!(paras, ["one", "", "two"]);
    // A link in a part that gets another one makes room for that.
    s.go(Motion::Start, false);
    s.go(Motion::ParaDown, true);
    s.set_link(&web("https://example.com"), None).unwrap();
    assert_eq!(saved(&s).matches("<hyperlink").count(), 2);
}
