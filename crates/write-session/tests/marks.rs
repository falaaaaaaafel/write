//! What is in the text without being seen: spaces, breaks and hidden letters.
mod util;
use util::*;
use write_doc::{CharChange, PageChange, format::Align};
use write_layout::line::Sign;
use write_session::{PdfWishes, Scope, Session};

/// The signs on each line of a paragraph.
fn signs(s: &Session, para: usize) -> Vec<Vec<Sign>> {
    let p = s.snapshot().body().paras()[para].id;
    let b = s.layout().shown(p).unwrap();
    (0..b.lines.len()).map(|n| b.signs(n).into_iter().map(|s| s.sign).collect()).collect()
}

fn run(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

#[test]
fn every_blank_has_its_sign() {
    let text = "a b\u{a0}c</w:t><w:tab/><w:t>d</w:t><w:br/><w:t xml:space=\"preserve\">co\u{ad}op ";
    let s = open(&format!(
        "<w:p>{}</w:p><w:p/><w:p>{}<w:r><w:br w:type=\"page\"/></w:r></w:p><w:p><w:r><w:noBreakHyphen/><w:br w:type=\"column\"/></w:r></w:p>",
        run(text),
        run("x")
    ));
    use Sign::*;
    assert_eq!(signs(&s, 0), [vec![Space, FixedSpace, Tab, LineBreak], vec![Hyphen, Space, Paragraph]]);
    assert_eq!(signs(&s, 1), [[Paragraph]]);
    assert_eq!(signs(&s, 2), [[PageBreak, Paragraph]]);
    assert_eq!(signs(&s, 3), [[ColumnBreak], [Paragraph]]);
    // Each stands where its character is.
    let b = s.layout().shown(s.snapshot().body().paras()[0].id).unwrap();
    let all = b.signs(0);
    assert!(all.windows(2).all(|w| w[0].to <= w[1].from + 0.01), "{all:?}");
    assert_eq!((all[0].from, all[0].to), (b.caret_x(0, 1, false), b.caret_x(0, 2, false)));
    assert_eq!((all[2].from, all[2].to), (b.caret_x(0, 5, false), b.caret_x(0, 6, false)));
    assert!((all[2].to - 36.0).abs() < 0.1, "the first tab stop is at half an inch: {all:?}");
    assert_eq!(all[3].from, b.caret_x(0, 7, false));
    assert_eq!(all[0].size, 10.0);
}

#[test]
fn signs_of_text_that_runs_to_the_left() {
    let rtl = "<w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t xml:space=\"preserve\">אב גד</w:t></w:r>";
    let s = open(&format!("<w:p>{rtl}</w:p>"));
    let b = s.layout().shown(s.snapshot().body().paras()[0].id).unwrap();
    let all = b.signs(0);
    assert_eq!(all.iter().map(|s| s.sign).collect::<Vec<_>>(), [Sign::Space, Sign::Paragraph]);
    // The end of it is on the left.
    assert!(all[1].to <= all[0].from && all[0].from < all[0].to, "{all:?}");
}

#[test]
fn hidden_letters_show_when_asked_for() {
    let hidden = "<w:r><w:rPr><w:vanish/></w:rPr><w:t xml:space=\"preserve\">not </w:t></w:r>";
    let gone =
        "<w:p><w:pPr><w:rPr><w:vanish/></w:rPr></w:pPr><w:r><w:rPr><w:vanish/></w:rPr><w:t>secret</w:t></w:r></w:p>";
    let mut s = open(&format!("<w:p>{}{hidden}{}</w:p>{gone}{}", run("I am "), run("here"), p("end")));
    let width = |s: &Session, n: usize| {
        let b = s.layout().shown(s.snapshot().body().paras()[n].id)?;
        b.lines.first().map(|l| l.pieces[0].width)
    };
    let before = (width(&s, 0).unwrap(), width(&s, 1));
    assert_eq!(before.1, None);
    // The caret steps over what cannot be seen.
    select(&mut s, (0, 5), (0, 5));
    s.go(write_session::Motion::Right, false);
    assert_eq!(s.selection().head.at, 10);

    s.reveal(true);
    assert!(width(&s, 0).unwrap() > before.0 + 10.0 && width(&s, 1).is_some());
    select(&mut s, (0, 5), (0, 5));
    s.go(write_session::Motion::Right, false);
    assert_eq!(s.selection().head.at, 6);
    s.input("w").unwrap();
    assert_eq!(s.snapshot().body().paras()[0].plain(), "I am nwot here");
    let find = |s: &Session| s.find(&write_session::Query { text: "secret".into(), ..Default::default() }).len();
    assert_eq!(find(&s), 1);
    // On paper it stays hidden.
    let pdf = s.pdf(PdfWishes::default()).make().unwrap();
    let told = lopdf::Document::load_mem(&pdf.bytes).unwrap().extract_text(&[1]).unwrap();
    assert!(told.contains("here") && !told.contains("nwot") && !told.contains("secret"), "{told}");

    // The caret does not stay in what is out of sight again.
    s.reveal(false);
    assert_eq!((width(&s, 0), width(&s, 1)), (Some(before.0), None));
    assert!([5, 10, 11].contains(&s.selection().head.at), "{:?}", s.selection());
    assert_eq!(find(&s), 0);
}

/// With hidden letters in sight there can be more pages than in the file.
#[test]
fn pages_are_counted_as_on_paper() {
    let end = |t: &str| p(t).replace("</w:t>", "</w:t><w:br w:type=\"page\"/>");
    let secret = end("secret").replace("<w:r>", "<w:r><w:rPr><w:vanish/></w:rPr>");
    let mut s = open(&(end("one") + &secret + &end("two") + &p("three")));
    assert_eq!((s.layout().pages.len(), s.on_paper(1)), (3, (1, 3)));
    s.reveal(true);
    assert_eq!(s.layout().pages.len(), 4);
    let there = [0, 1, 2, 3].map(|n| s.on_paper(n));
    assert_eq!(there, [(0, 3), (1, 3), (1, 3), (2, 3)]);
}

/// Roman figures have no zero.
#[test]
fn a_page_number_that_does_not_show_has_a_look_too() {
    let mut s = open(&p("one"));
    s.change_pages(Scope::Sections, &[PageChange::Numbers("upperRoman".into(), Some(0))]).unwrap();
    s.number_pages(false, Align::Left).unwrap();
    s.enter_margin(0, false).unwrap();
    s.format(&CharChange::Bold(true)).unwrap();
    assert_eq!(s.look().letter(|c| c.bold), Some(true));
}

#[test]
fn places_marked_for_the_index_have_a_sign() {
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let field = |code: &str| mark("begin") + &format!("<w:r><w:instrText>{code}</w:instrText></w:r>") + &mark("end");
    let t = |text: &str| format!("<w:r><w:t>{text}</w:t></w:r>");
    let marks = field("XE \"fig\"") + &field("TA \\s \"fig\"");
    let line = |fields: &str| format!("<w:p>{}{fields}{}{}</w:p>", t("fig"), t("tree"), field("PAGE"));
    let s = open(&(line(&marks) + &line(&field("RD other.docx"))));
    // Several at one place show as one, and other fields are no marks.
    assert_eq!(signs(&s, 0), [[Sign::Mark, Sign::Paragraph]]);
    // Another document that lists take in shows in no other way.
    assert_eq!(signs(&s, 1), [[Sign::Mark, Sign::Paragraph]]);
    let b = s.layout().shown(s.snapshot().body().paras()[0].id).unwrap().clone();
    assert_eq!(b.signs(0)[0].from, b.caret_x(0, 3, false));
}
