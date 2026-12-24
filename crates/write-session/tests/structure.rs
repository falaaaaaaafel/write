//! What the structure layer shows of a page: sections, breaks, what pictures hang on, and headers that
//! come from other sections.
use write_doc::{
    format::{Align, VAlign},
    picture::Wrapping,
};
use write_layout::{Break, Start, Structure};
use write_session::{NewPicture, Session};

mod util;
use util::*;

/// The last paragraph of a section on A4 with margins of an inch.
fn end(text: &str, more: &str) -> String {
    let setup = "<w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>";
    format!("<w:p><w:pPr><w:sectPr>{setup}{more}</w:sectPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn of(s: &Session, page: usize) -> Structure {
    s.layout().structure(page)
}

/// The sections on a page and whether they begin there.
fn sections(s: &Session, page: usize) -> Vec<(usize, bool)> {
    of(s, page).sections.iter().map(|p| (p.section, p.begins)).collect()
}

fn breaks(s: &Session, page: usize) -> Vec<Break> {
    of(s, page).breaks.iter().map(|b| b.what).collect()
}

/// The top and the bottom of the line with this text.
fn line(s: &Session, text: &str) -> (usize, f32, f32) {
    let para = s.snapshot().body().paras().into_iter().find(|p| p.plain().contains(text)).unwrap().id;
    let l = s.layout().lines(para, 0)[0];
    (l.page, l.top, l.top + l.height)
}

#[test]
fn a_section_goes_on_until_the_next_one_begins() {
    // The second section has two pages.
    let s = open(
        &(end("one", "")
            + &p("two")
            + "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"
            + &end("two too", "")
            + &p("three")),
    );
    assert_eq!(s.layout().pages.len(), 4);
    assert_eq!(sections(&s, 0), [(0, true)]);
    assert_eq!(sections(&s, 1), [(1, true)]);
    assert_eq!(sections(&s, 2), [(1, false)]);
    assert_eq!(sections(&s, 3), [(2, true)]);
    // It is broken off where it ends, and only there.
    assert_eq!(breaks(&s, 0), [Break::Section(Start::NextPage)]);
    assert_eq!(breaks(&s, 1), [Break::Page]);
    assert_eq!(breaks(&s, 2), [Break::Section(Start::NextPage)]);
    assert_eq!(breaks(&s, 3), []);
}

#[test]
fn sections_on_one_page_are_parted_between_their_text() {
    let columns = "<w:type w:val=\"continuous\"/><w:cols w:num=\"2\"/>";
    let s = open(&(end("one", "") + &end("two", columns) + &p("three")));
    assert_eq!(sections(&s, 0), [(0, true), (1, true)]);
    let page = of(&s, 0);
    let [b, last] = &page.breaks[..] else { panic!("{:?}", page.breaks) };
    assert_eq!(b.what, Break::Section(Start::Continuous), "it is the next section that says how it begins");
    assert_eq!(last.what, Break::Section(Start::NextPage));
    assert!(b.y >= line(&s, "one").2 - 0.1 && b.y <= line(&s, "two").1 + 0.1);
    // From one margin to the other.
    assert!((b.from - 72.0).abs() < 0.1 && (b.to - (595.3 - 72.0)).abs() < 0.1);
}

#[test]
fn a_page_break_shows_behind_the_text_before_it() {
    let s = open("<w:p><w:r><w:t>one</w:t><w:br w:type=\"page\"/><w:t>two</w:t></w:r></w:p>");
    let page = of(&s, 0);
    let [b] = &page.breaks[..] else { panic!("{:?}", page.breaks) };
    let (_, top, bottom) = line(&s, "one");
    assert_eq!(b.what, Break::Page);
    assert!(b.y > top && b.y < bottom);
    let para = s.snapshot().body().paras()[0].id;
    let after = s.layout().caret(para, 3, false, 0).unwrap().x;
    assert!((b.from - after).abs() < 0.1 && (b.to - (595.3 - 72.0)).abs() < 0.1, "{b:?} after {after}");
}

#[test]
fn a_page_break_beside_text_on_the_right_shows_on_its_left() {
    let s = open(
        "<w:p><w:pPr><w:jc w:val=\"right\"/></w:pPr><w:r><w:t>one</w:t><w:br w:type=\"page\"/><w:t>two</w:t></w:r></w:p>",
    );
    let b = of(&s, 0).breaks[0];
    let para = s.snapshot().body().paras()[0].id;
    let before = s.layout().caret(para, 0, false, 0).unwrap().x;
    // It always goes from the text to the edge.
    assert!((b.from - before).abs() < 0.1 && (b.to - 72.0).abs() < 0.1, "{b:?} before {before}");
}

/// A document whose last section is set up like this.
fn ending(body: &str, last: &str) -> Session {
    let s = open(body);
    changed(&s, "word/document.xml", |xml, _| {
        let at = xml.rfind("<w:sectPr>").unwrap() + "<w:sectPr>".len();
        format!("{}{last}{}", &xml[..at], &xml[at..])
    })
}

const TWO: &str = "<w:cols w:num=\"2\"/>";

#[test]
fn a_break_tells_what_really_happens() {
    // Paper of another size needs another page, whatever the section says.
    let wide = "<w:type w:val=\"continuous\"/><w:pgSz w:w=\"16838\" w:h=\"11906\"/>";
    let s = ending(&(end("one", "") + &p("two")), wide);
    assert_eq!((line(&s, "two").0, breaks(&s, 0)), (1, vec![Break::Section(Start::NextPage)]));
    // There is no next column after the last one, nor with other columns.
    let next = "<w:type w:val=\"nextColumn\"/>";
    let s = ending(&(end("one", TWO) + &end("two", &format!("{next}{TWO}")) + &p("three")), &format!("{next}{TWO}"));
    assert_eq!((line(&s, "two").0, line(&s, "three").0), (0, 1));
    assert_eq!(breaks(&s, 0), [Break::Section(Start::NextColumn), Break::Section(Start::NextPage)]);
}

#[test]
fn sections_in_columns_have_only_their_own() {
    let next = "<w:type w:val=\"nextColumn\"/>";
    let one = p("one") + &p("one more") + &end("one end", TWO);
    let s = open(&(one + &end("two", &format!("{next}{TWO}")) + &p("three")));
    let page = of(&s, 0);
    let [a, b] = page.sections[..] else { panic!("{:?}", page.sections) };
    assert!((a.rect.x - 72.0).abs() < 0.1 && a.rect.right() < 297.0, "{a:?}");
    assert!(b.rect.x > 298.0 && (b.rect.right() - (595.3 - 72.0)).abs() < 0.1, "{b:?}");
    // Each is as high as its text, and broken off below that.
    assert!((a.rect.bottom() - line(&s, "one end").2).abs() < 8.1, "{a:?}");
    assert!((b.rect.bottom() - line(&s, "two").2).abs() < 8.1 && b.rect.bottom() < a.rect.bottom() - 20.0, "{b:?}");
    let ends: Vec<_> = page.breaks.iter().map(|b| (b.from, b.to, b.y)).collect();
    assert_eq!(ends, [b, a].map(|s| (s.rect.x, s.rect.right(), s.rect.bottom())));
}

#[test]
fn sections_move_with_text_in_the_middle_of_a_page() {
    for (how, least) in [("center", 380.0), ("bottom", 700.0)] {
        let s = open(&(p("one") + &end("one end", &format!("<w:vAlign w:val=\"{how}\"/>")) + &p("two")));
        let page = of(&s, 0);
        let (top, bottom) = (line(&s, "one").1, line(&s, "one end").2);
        assert!(top > least, "{top}");
        let r = page.sections[0].rect;
        assert!(r.y <= top + 0.1 && r.y > top - 5.0 && r.bottom() >= bottom - 0.1, "{r:?} for {top} to {bottom}");
        assert!((page.breaks[0].y - r.bottom()).abs() < 0.1);
    }
}

#[test]
fn a_section_that_is_all_in_a_frame_shows_too() {
    let frame = "<w:framePr w:w=\"4000\" w:vAnchor=\"page\" w:hAnchor=\"page\" w:x=\"3000\" w:y=\"5000\"/>";
    let title = format!("<w:p><w:pPr>{frame}</w:pPr><w:r><w:t>Title</w:t></w:r></w:p>");
    let last = end("", "").replace("<w:pPr>", &format!("<w:pPr>{frame}"));
    let s = open(&(title + &last + &p("two")));
    assert_eq!((sections(&s, 0), sections(&s, 1)), (vec![(0, true)], vec![(1, true)]));
    let page = of(&s, 0);
    assert_eq!(page.breaks.len(), 1);
    assert!(page.sections[0].rect.h > 10.0, "it can be seen: {:?}", page.sections);
}

/// A letterhead with a picture beside the text makes the lines of a long paragraph anew on each page.
#[test]
fn only_the_first_line_of_a_paragraph_starts_a_new_page() {
    let long = "The quick brown fox jumps over the lazy dog and then it sleeps in the sun. ".repeat(160);
    let body = p("first") + &format!("<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>{long}</w:t></w:r></w:p>");
    let mut s = open(&body);
    s.enter_margin(0, false).unwrap();
    s.insert_pictures(&[NewPicture::of(png_bytes(96, 96)).unwrap()]).unwrap();
    s.wrap_picture(Wrapping::Square).unwrap();
    s.spot_picture(Align::Right, VAlign::Center).unwrap();
    s.leave_margin().unwrap();
    assert!(s.layout().pages.len() >= 4);
    assert_eq!(breaks(&s, 1), [Break::Before]);
    assert_eq!(breaks(&s, 2), []);
}

#[test]
fn columns_and_paragraphs_break_too() {
    let one = "<w:p><w:r><w:t>one</w:t><w:br w:type=\"column\"/></w:r></w:p>";
    let s = open(&(one.to_string() + &end("two", "<w:cols w:num=\"2\"/>") + &p("three")));
    assert_eq!(breaks(&s, 0), [Break::Column, Break::Section(Start::NextPage)]);
    let before = |t: &str| format!("<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>");
    let s = open(&(before("one") + &before("two")));
    // There is nothing before the first page.
    assert_eq!(breaks(&s, 0), []);
    let page = of(&s, 1);
    assert_eq!(page.breaks[0].what, Break::Before);
    assert!((page.breaks[0].y - line(&s, "two").1).abs() < 0.1);
}

/// A picture that floats, in the second of three paragraphs.
fn floating() -> Session {
    let mut s = open(&(p("one") + &p("two") + &p("three")));
    select(&mut s, (1, 1), (1, 1));
    s.insert_pictures(&[NewPicture::of(png_bytes(96, 96)).unwrap()]).unwrap();
    s.wrap_picture(Wrapping::Square).unwrap();
    s
}

#[test]
fn a_floating_picture_hangs_on_a_paragraph() {
    let s = floating();
    let page = of(&s, 0);
    let [h] = &page.holds[..] else { panic!("{:?}", page.holds) };
    let (_, top, bottom) = line(&s, "two");
    let [text] = h.lines[..] else { panic!("{h:?}") };
    assert!((text.y - top).abs() < 0.1 && (text.bottom() - bottom).abs() < 0.1, "{h:?}");
    // Only as wide as the letters are.
    assert!(text.w > 10.0 && text.w < 30.0, "{h:?}");
    let picture = s.picture().unwrap();
    let [held] = h.pictures[..] else { panic!("{h:?}") };
    assert_eq!((held.rect, h.para, held.at as usize), (picture.rect, picture.at.para, picture.at.at));
    assert!(held.moves, "it is placed from its paragraph");
}

#[test]
fn a_picture_with_a_place_on_the_page_stays_there() {
    let mut s = floating();
    s.spot_picture(Align::Right, VAlign::Top).unwrap();
    assert!(!of(&s, 0).holds[0].pictures[0].moves);
}

#[test]
fn a_picture_in_a_line_hangs_on_nothing() {
    let mut s = open(&p("one"));
    s.insert_pictures(&[NewPicture::of(png_bytes(96, 96)).unwrap()]).unwrap();
    assert!(of(&s, 0).holds.is_empty());
}

/// Headers of a page: in which section they are written, from the top of the page.
fn headers(s: &Session, page: usize) -> Vec<(bool, usize)> {
    of(s, page).margins.iter().map(|m| (m.footer, m.from)).collect()
}

#[test]
fn a_header_tells_which_section_it_comes_from() {
    let mut s = open(&(end("one", "") + &end("two", "") + &p("three")));
    assert_eq!(headers(&s, 0), [], "no page has one");
    s.enter_margin(1, false).unwrap();
    s.input("Chapter").unwrap();
    s.leave_margin().unwrap();
    // It was made for the first section, so that all show it.
    assert_eq!([0, 1, 2].map(|n| headers(&s, n)), [[(false, 0)]; 3]);
    let page = of(&s, 1);
    let at = page.margins[0].rect;
    assert!(at.y > 30.0 && at.bottom() < 72.0, "{at:?}");
    s.enter_margin(2, true).unwrap();
    s.input("Page").unwrap();
    s.leave_margin().unwrap();
    assert_eq!(headers(&s, 2), [(false, 0), (true, 0)]);
    let foot = of(&s, 2).margins[1].rect;
    assert!(foot.y > 842.0 - 72.0 && foot.bottom() < 842.0);
}

#[test]
fn a_header_of_its_own_comes_from_its_section() {
    let mut s = open(&(end("one", "") + &p("two")));
    s.enter_margin(0, false).unwrap();
    s.input("Chapter").unwrap();
    // The second section names a header: one that is like the first, or the very same.
    let naming = |own: bool| {
        changed(&s, "word/document.xml", |xml, file| {
            let from = xml.find("r:id=\"").unwrap() + 6;
            let mut id = xml[from..from + xml[from..].find('"').unwrap()].to_string();
            if own {
                let kind = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";
                let bytes = file.get("word/header1.xml").unwrap().to_vec();
                let new = file.add_part("word/header", "xml", kind, bytes).unwrap();
                id = file.add_rel("word/document.xml", "header", &new, false).unwrap();
            }
            let at = xml.rfind("<w:sectPr>").unwrap() + "<w:sectPr>".len();
            format!("{}<w:headerReference w:type=\"default\" r:id=\"{id}\"/>{}", &xml[..at], &xml[at..])
        })
    };
    assert_eq!([0, 1].map(|n| headers(&naming(true), n)), [[(false, 0)], [(false, 1)]]);
    assert_eq!([0, 1].map(|n| headers(&naming(false), n)), [[(false, 0)]; 2], "it is still that of the first");
}

#[test]
fn a_page_that_is_not_there_has_no_structure() {
    assert_eq!(of(&open(&p("one")), 7), Structure::default());
}
