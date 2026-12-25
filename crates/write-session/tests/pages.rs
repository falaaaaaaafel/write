//! Pages of an open document: breaks, setup, and writing in headers and footers.
use write_doc::{PageChange, Pos, Which, format::*, package::Package};
use write_session::{Motion::*, Scope, Session, Unit};

mod util;
use util::*;

const MARGINS: &str = "<w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>";

/// Three sections of a page each.
fn sections() -> Session {
    let end = |text: &str, more: &str| {
        format!("<w:p><w:pPr><w:sectPr>{MARGINS}{more}</w:sectPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
    };
    open(&(end("one", "") + &end("two", "") + &p("three")))
}

fn break_page() -> String {
    "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>".into()
}

fn file(s: &Session, name: &str) -> Option<String> {
    let p = Package::read(&s.draft().save().unwrap()).unwrap();
    p.get(name).map(|b| String::from_utf8(b.to_vec()).unwrap().replace("w:", "").replace(" xml:space=\"preserve\"", ""))
}

/// The paragraphs of a header or footer in the file.
fn part(s: &Session, name: &str) -> String {
    let xml = file(s, name).unwrap_or_else(|| panic!("there is no {name}"));
    let from = xml[xml.find("<hdr").or(xml.find("<ftr")).unwrap()..].find('>').unwrap();
    let from = xml.find("<hdr").or(xml.find("<ftr")).unwrap() + from + 1;
    let xml = &xml[from..xml.rfind("</").unwrap()];
    // Where tabs stand is not what is looked at here.
    let mut out = String::new();
    for (i, x) in xml.split("<tabs>").enumerate() {
        out.push_str(if i == 0 { x } else { &x[x.find("</tabs>").unwrap() + 7..] });
    }
    out
}

/// What is written on a page, in its header and its footer.
fn shown(s: &Session, page: usize) -> (String, String) {
    let l = s.layout();
    let text = |footer: bool| {
        let Some(story) = l.margin(page, footer).and_then(|m| s.snapshot().story(m)) else { return "-".into() };
        story.paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("¶")
    };
    (text(false), text(true))
}

fn margin(s: &Session) -> (usize, bool, Which, usize, bool) {
    let m = s.margin().expect("the caret is in a header");
    (m.page, m.footer, m.which, m.section, m.shared())
}

fn twice(s: &mut Session, page: usize, y: f32) {
    s.press(page, 200.0, y, Unit::Char, false).unwrap();
    s.press(page, 200.0, y, Unit::Word, false).unwrap();
}

const PAGE: &str = "<r><fldChar fldCharType=\"begin\"/><instrText> PAGE </instrText><fldChar fldCharType=\"separate\"/><t>1</t><fldChar fldCharType=\"end\"/></r>";

// --- Breaks -------------------------------------------------------------------------------------

#[test]
fn a_page_break_moves_what_follows_to_the_next_page() {
    let mut s = open(&p("onetwo"));
    select(&mut s, (0, 3), (0, 3));
    s.page_break().unwrap();
    assert_eq!(saved(&s), "<p><r><t>one</t><br type=\"page\"/></r></p><p><r><t>two</t></r></p>");
    assert_eq!((see(&s).as_str(), s.layout().pages.len(), s.caret().unwrap().page), ("one¶|two", 2, 1));
    s.undo().unwrap();
    assert_eq!((see(&s).as_str(), s.layout().pages.len()), ("one|two", 1));
    s.blank_page().unwrap();
    assert_eq!((see(&s).as_str(), s.layout().pages.len(), s.caret().unwrap().page), ("one¶¶|two", 3, 2));
}

#[test]
fn a_break_before_a_heading_is_no_heading() {
    let mut s = open(
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:outlineLvl w:val=\"0\"/></w:pPr><w:r><w:t>Two</w:t></w:r></w:p>",
    );
    s.page_break().unwrap();
    let xml = saved(&s);
    assert!(xml.starts_with("<p><r><br type=\"page\"/></r></p><p><pPr><pStyle val=\"Heading1\"/>"), "{xml}");
}

#[test]
fn a_break_takes_the_place_of_what_is_selected() {
    let mut s = open(&p("one two three"));
    select(&mut s, (0, 3), (0, 8));
    s.page_break().unwrap();
    assert_eq!(see(&s), "one¶|three");
}

#[test]
fn tables_and_headers_have_no_breaks_in_them() {
    let mut s = open(&format!(
        "<w:tbl><w:tblGrid><w:gridCol w:w=\"3000\"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>{}",
        p("in"),
        p("out")
    ));
    assert!(!s.can_break());
    let before = saved(&s);
    s.blank_page().unwrap();
    assert_eq!(saved(&s), before);
    // A row can begin a page, but nothing in a header does.
    assert!(s.can_begin_page());
    s.enter_margin(0, false).unwrap();
    assert!(!s.can_break() && !s.can_begin_page());
    s.leave_margin().unwrap();
    select(&mut s, (1, 0), (1, 0));
    assert!(s.can_break());
}

// --- Setup --------------------------------------------------------------------------------------

#[test]
fn page_setup_is_for_the_sections_that_are_selected() {
    let mut s = sections();
    let sizes = |s: &Session| s.layout().pages.iter().map(|p| p.size.0 > p.size.1).collect::<Vec<_>>();
    select(&mut s, (1, 1), (1, 1));
    assert_eq!(s.sections_here(), 1..2);
    s.change_pages(Scope::Sections, &[PageChange::Landscape(true)]).unwrap();
    assert_eq!((sizes(&s), see(&s).as_str()), (vec![false, true, false], "one¶t|wo¶three"));
    select(&mut s, (1, 1), (2, 1));
    s.change_pages(Scope::Sections, &[PageChange::Landscape(true)]).unwrap();
    assert_eq!(sizes(&s), [false, true, true]);
    s.change_pages(Scope::Document, &[PageChange::Landscape(false)]).unwrap();
    assert_eq!(sizes(&s), [false; 3]);
    s.undo().unwrap();
    assert_eq!(sizes(&s), [false, true, true]);
}

#[test]
fn margins_that_leave_no_room_are_refused() {
    let mut s = sections();
    let wide = Edges { top: 72.0, bottom: 72.0, left: 300.0, right: 300.0 };
    assert!(s.change_pages(Scope::Sections, &[PageChange::Margins(wide)]).is_err());
    assert!(!s.modified());
}

// --- Headers and footers ------------------------------------------------------------------------

#[test]
fn two_clicks_lead_into_a_new_header_and_back() {
    let mut s = open(&(p("one") + &break_page() + &p("two")));
    s.go(End, false);
    twice(&mut s, 1, 40.0);
    assert_eq!(margin(&s), (1, false, Which::Default, 0, false));
    s.input("Report").unwrap();
    s.go(LineStart, true);
    assert!(s.any_selected());
    assert_eq!((shown(&s, 0).0, shown(&s, 1).0), ("Report".into(), "Report".into()));
    assert_eq!(s.caret().unwrap().page, 1);
    // One click on the text does nothing yet.
    s.press(1, 200.0, 300.0, Unit::Char, false).unwrap();
    assert!(s.margin().is_some());
    s.leave_margin().unwrap();
    assert_eq!((s.margin(), see(&s).as_str()), (None, "one¶¶two|"));
    assert_eq!(part(&s, "word/header1.xml"), "<p><pPr><pStyle val=\"Header\"/></pPr><r><t>Report</t></r></p>");
    assert!(file(&s, "word/document.xml").unwrap().contains("<sectPr><headerReference type=\"default\" r:id="));
}

#[test]
fn a_header_that_stays_empty_leaves_no_trace() {
    let mut s = open(&p("one"));
    s.input("x").unwrap();
    let before = saved(&s);
    s.enter_margin(0, true).unwrap();
    assert!(margin(&s).1);
    s.leave_margin().unwrap();
    assert_eq!((saved(&s), see(&s).as_str()), (before.clone(), "x|one"));
    s.redo().unwrap();
    assert_eq!(saved(&s), before);
    // From one to the other without writing.
    s.enter_margin(0, true).unwrap();
    s.enter_margin(0, false).unwrap();
    s.input("top").unwrap();
    s.leave_margin().unwrap();
    assert_eq!((shown(&s, 0), see(&s).as_str()), (("top".into(), "-".into()), "x|one"));
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!((shown(&s, 0).0.as_str(), s.margin(), see(&s).as_str()), ("-", None, "x|one"));
    s.undo().unwrap();
    assert_eq!(see(&s), "|one");
}

#[test]
fn undo_of_the_header_brings_the_caret_back_to_the_text() {
    let mut s = open(&p("one"));
    s.go(End, false);
    s.enter_margin(0, false).unwrap();
    s.undo().unwrap();
    assert_eq!((s.margin(), see(&s).as_str()), (None, "one|"));
    s.redo().unwrap();
    assert!(s.margin().is_some() || see(&s).contains('|'));
    s.input("x").unwrap();
}

#[test]
fn a_header_is_made_where_all_sections_get_it() {
    let mut s = sections();
    s.enter_margin(1, false).unwrap();
    assert_eq!(margin(&s), (1, false, Which::Default, 1, true));
    s.input("all").unwrap();
    assert_eq!([0, 1, 2].map(|i| shown(&s, i).0), ["all", "all", "all"]);
    // To the same header on another page.
    s.enter_margin(2, false).unwrap();
    assert_eq!((s.caret().unwrap().page, margin(&s)), (2, (2, false, Which::Default, 2, true)));
    s.leave_margin().unwrap();
    assert_eq!((s.near_page(), see(&s).as_str()), (2, "one¶two¶|three"));
}

#[test]
fn another_first_page_gets_a_header_of_its_own() {
    let mut s = open(&(p("one") + &break_page() + &p("two")));
    s.enter_margin(0, false).unwrap();
    s.input("all").unwrap();
    s.change_pages(Scope::Sections, &[PageChange::FirstDiffers(true)]).unwrap();
    assert_eq!(margin(&s), (0, false, Which::First, 0, false));
    s.input("first").unwrap();
    assert_eq!((shown(&s, 0).0.as_str(), shown(&s, 1).0.as_str()), ("first", "all"));
    s.change_pages(Scope::Sections, &[PageChange::FirstDiffers(false)]).unwrap();
    assert_eq!((margin(&s).2, shown(&s, 0).0.as_str()), (Which::Default, "all"));
    s.change_pages(Scope::Sections, &[PageChange::EvenDiffers(true)]).unwrap();
    s.enter_margin(1, false).unwrap();
    assert_eq!(margin(&s).2, Which::Even);
}

#[test]
fn clicks_in_a_header_stay_on_their_page() {
    let mut s = open(&(p("one") + &break_page() + &p("two")));
    s.enter_margin(0, false).unwrap();
    s.input("one two").unwrap();
    let y = s.caret().unwrap().top + 3.0;
    s.press(1, 74.0, y, Unit::Char, false).unwrap();
    assert_eq!((s.caret().unwrap().page, s.selection().head.at), (1, 0));
    s.press(1, 74.0, y, Unit::Word, false).unwrap();
    assert_eq!(s.copy().unwrap().text(), "one");
    // Dragging over the text goes on in the header.
    s.drag(1, 500.0, 400.0);
    assert_eq!(s.copy().unwrap().text(), "one two");
    s.go_to_page(0).unwrap();
    assert_eq!((s.margin(), see(&s).as_str()), (None, "|one¶¶two"));
}

#[test]
fn a_selection_does_not_go_from_one_header_to_another() {
    let mut s = sections();
    s.enter_margin(1, false).unwrap();
    s.change_pages(Scope::Sections, &[PageChange::FirstDiffers(true)]).unwrap();
    s.input("mine").unwrap();
    s.press(0, 0.0, 0.0, Unit::Char, true).unwrap();
    assert_eq!(s.copy().unwrap().text(), "mine");
}

#[test]
fn select_all_is_about_the_header_that_is_written() {
    let mut s = open(&p("one"));
    s.enter_margin(0, false).unwrap();
    s.input("two").unwrap();
    s.select_all();
    s.input("three").unwrap();
    assert_eq!((shown(&s, 0).0.as_str(), see(&s).as_str()), ("three", "one"));
}

// --- Page numbers -------------------------------------------------------------------------------

#[test]
fn page_numbers_at_the_bottom_move_and_go() {
    let mut s = open(&(p("one") + &break_page() + &p("two")));
    s.go(End, false);
    assert!(!s.has_numbers());
    s.number_pages(true, Align::Center).unwrap();
    // The caret stays in the text.
    assert_eq!((see(&s).as_str(), s.has_numbers()), ("one¶¶two|", true));
    let number = PAGE.replace("<t>1<", "<t>2<");
    let xml = part(&s, "word/footer1.xml");
    assert_eq!(xml, format!("<p><pPr><pStyle val=\"Footer\"/><jc val=\"center\"/></pPr>{number}</p>"));
    s.number_pages(true, Align::Right).unwrap();
    assert_eq!(part(&s, "word/footer1.xml"), xml.replace("center", "right"));
    s.remove_numbers().unwrap();
    assert_eq!((shown(&s, 0).1.as_str(), s.has_numbers()), ("", false));
    s.undo().unwrap();
    assert!(s.has_numbers());
    s.number_pages(false, Align::Left).unwrap();
    assert_eq!(s.layout().margin(0, false).map(|_| ()), Some(()));
}

#[test]
fn a_page_number_stands_next_to_what_the_footer_has() {
    let mut s = open(&p("one"));
    s.enter_margin(0, true).unwrap();
    s.input("My report").unwrap();
    s.number_pages(true, Align::Center).unwrap();
    assert_eq!(shown(&s, 0).1, "My report¶1");
    s.number_pages(true, Align::Left).unwrap();
    assert_eq!(shown(&s, 0).1, "My report¶1");
    s.remove_numbers().unwrap();
    assert_eq!(shown(&s, 0).1, "My report");
    // A name on the same line stays, and so do the words around the number.
    s.input(", page ").unwrap();
    s.number_here(false).unwrap();
    s.input(" of ").unwrap();
    s.number_here(true).unwrap();
    assert_eq!(shown(&s, 0).1, "My report, page 1 of 1");
    s.remove_numbers().unwrap();
    assert_eq!(shown(&s, 0).1, "My report, page  of 1");
}

#[test]
fn numbers_follow_the_pages_and_their_format() {
    let mut s = open(&(p("one") + &break_page() + &p("two")));
    s.number_pages(true, Align::Center).unwrap();
    let label = |s: &Session| s.layout().pages.iter().map(|p| p.label.clone()).collect::<Vec<_>>();
    s.change_pages(Scope::Sections, &[PageChange::Numbers("lowerRoman".into(), Some(4))]).unwrap();
    assert_eq!(label(&s), ["iv", "v"]);
    s.change_pages(Scope::Sections, &[PageChange::Numbers("decimal".into(), None)]).unwrap();
    assert_eq!(label(&s), ["1", "2"]);
}

#[test]
fn even_pages_get_their_number_too() {
    let mut s = open(&(p("one") + &break_page() + &p("two")));
    s.change_pages(Scope::Sections, &[PageChange::EvenDiffers(true), PageChange::FirstDiffers(true)]).unwrap();
    s.number_pages(true, Align::Center).unwrap();
    assert_eq!((shown(&s, 0).1.as_str(), shown(&s, 1).1.as_str()), ("-", "1"));
    // The first page has one when it is asked for there.
    s.enter_margin(0, true).unwrap();
    s.number_pages(true, Align::Center).unwrap();
    assert_eq!(shown(&s, 0).1, "1");
}

#[test]
fn numbers_in_a_box_of_word_are_known_and_removed() {
    // As Word writes them from its gallery.
    let mut s = open(&p("one"));
    s.enter_margin(0, true).unwrap();
    s.input("x").unwrap();
    s.leave_margin().unwrap();
    let mut file = Package::read(&s.draft().save().unwrap()).unwrap();
    let xml = String::from_utf8(file.get("word/footer1.xml").unwrap().to_vec()).unwrap();
    let (a, z) = (xml.find("<w:p>").unwrap(), xml.rfind("</w:ftr>").unwrap());
    let sdt = "<w:sdt><w:sdtPr><w:id w:val=\"5\"/><w:docPartObj><w:docPartGallery w:val=\"Page Numbers (Bottom of Page)\"/></w:docPartObj></w:sdtPr><w:sdtContent><w:p><w:pPr><w:jc w:val=\"right\"/></w:pPr><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGE   \\* MERGEFORMAT </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p></w:sdtContent></w:sdt><w:p/>";
    file.set("word/footer1.xml", format!("{}{sdt}{}", &xml[..a], &xml[z..]).into_bytes());
    let mut s = Session::of(write_doc::Document::open(&file.write().unwrap()).unwrap(), fonts());
    assert!(s.has_numbers());
    s.number_pages(true, Align::Center).unwrap();
    assert!(part(&s, "word/footer1.xml").contains("<jc val=\"center\"/>"));
    s.remove_numbers().unwrap();
    assert_eq!((s.has_numbers(), shown(&s, 0).1.as_str()), (false, "¶"));
    let end = s.selection().head;
    assert_eq!(end, Pos { at: 0, ..end });
}
