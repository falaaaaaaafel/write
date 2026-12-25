//! The headings of a text: which there are, and working on a chapter as a whole.
use write_doc::{Document, Paper, Pos, model::*, package::Package};
use write_session::{Beside, Error, Query, Session};

mod util;
use util::{fonts, p};

/// A document with the styles that a new one has.
fn open(body: &str) -> Session {
    let mut file = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let xml = String::from_utf8(file.get("word/document.xml").unwrap().to_vec()).unwrap();
    let (from, to) = (xml.find("<w:body>").unwrap() + 8, xml.rfind("<w:sectPr").unwrap());
    file.set("word/document.xml", format!("{}{body}{}", &xml[..from], &xml[to..]).into_bytes());
    Session::of(Document::open(&file.write().unwrap()).unwrap(), fonts())
}

fn h(level: usize, text: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"Heading{level}\"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// A for the first chapter and so on, a1 for what is in it, and a small text below each.
fn book() -> Session {
    open(&[h(1, "A"), p("a"), h(2, "A1"), p("a1"), h(3, "A1x"), h(2, "A2"), h(1, "B"), p("b"), h(1, "C")].concat())
}

/// The headings, deeper ones after more dots.
fn told(s: &Session) -> String {
    s.headings().iter().map(|h| ".".repeat(h.level) + &h.text).collect::<Vec<_>>().join(" ")
}

/// All of the text, with the level of each heading, and where the caret is.
fn text(s: &Session) -> String {
    let caret = s.selection().head;
    let one = |p: &&std::sync::Arc<Para>| {
        let level =
            s.layout().shown(p.id).and_then(|b| b.format.outline).map_or(String::new(), |l| format!("{}:", l + 1));
        let here = if caret.para == p.id { "|" } else { "" };
        format!("{level}{}{here}", p.plain())
    };
    s.snapshot().body().paras().iter().map(one).collect::<Vec<_>>().join(" ")
}

fn chosen(s: &Session) -> String {
    s.copy().map(|c| c.text().to_string()).unwrap_or_default()
}

fn stand(s: &mut Session, from: usize, to: usize) {
    let id = |n: usize| s.snapshot().body().paras()[n].id;
    let (a, z) = (Pos { para: id(from), at: 0 }, Pos { para: id(to), at: 0 });
    s.select(a, if from == to { a } else { Pos { at: s.snapshot().para(z.para).unwrap().len(), ..z } });
}

// --- Which there are --------------------------------------------------------------------------------

#[test]
fn headings_go_by_their_level() {
    let own = "<w:p><w:pPr><w:outlineLvl w:val=\"1\"/></w:pPr><w:r><w:t>by</w:t><w:tab/><w:t>hand</w:t></w:r></w:p>";
    let empty = "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr></w:p>";
    let table = format!(
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"900\"/></w:tblGrid><w:tr><w:tc><w:tcPr/>{}</w:tc></w:tr></w:tbl>",
        h(1, "cell")
    );
    let title = "<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr><w:r><w:t>Title</w:t></w:r></w:p>";
    let s = open(&[title, &h(1, "One"), empty, own, &table, &p("x"), &h(3, "Three")].concat());
    assert_eq!(told(&s), "One .by hand ..Three");
    let page = format!("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>{}", h(1, "Later"));
    let s = open(&(h(1, "One") + &page));
    assert_eq!(s.headings().iter().map(|h| h.page).collect::<Vec<_>>(), [0, 1]);
}

#[test]
fn headings_have_the_number_that_shows() {
    let mut s = book();
    assert!(s.headings().iter().all(|h| h.number.is_empty()));
    s.set_chapters(Some(0)).unwrap();
    let numbers: Vec<String> = s.headings().iter().map(|h| h.number.clone()).collect();
    assert_eq!(numbers, ["1", "1.1", "1.1.1", "1.2", "2", "3"]);
}

#[test]
fn the_heading_of_the_caret_is_known() {
    let mut s = book();
    let found: Vec<Option<usize>> = (0..9)
        .map(|n| {
            stand(&mut s, n, n);
            s.heading_here()
        })
        .collect();
    assert_eq!(found, [0, 0, 1, 1, 2, 3, 4, 4, 5].map(Some));
    let mut s = open(&(p("before") + &h(1, "A")));
    stand(&mut s, 0, 0);
    assert_eq!(s.heading_here(), None);
}

#[test]
fn headings_are_kept_while_nothing_changes() {
    let mut s = book();
    let first = s.headings();
    assert!(std::sync::Arc::ptr_eq(&first, &s.headings()));
    stand(&mut s, 1, 1);
    s.input("x").unwrap();
    assert_eq!(*first, *s.headings());
}

// --- A chapter as a whole ---------------------------------------------------------------------------

#[test]
fn going_to_a_heading_puts_the_caret_there() {
    let mut s = book();
    s.go_to_heading(4).unwrap();
    assert_eq!((text(&s).as_str(), s.selection().head.at), ("1:A a 2:A1 a1 3:A1x 2:A2 1:B| b 1:C", 0));
}

#[test]
fn a_chapter_is_selected_with_all_below_it() {
    let mut s = book();
    s.select_chapter(1).unwrap();
    assert_eq!(chosen(&s), "A1\na1\nA1x\n");
    s.select_chapter(5).unwrap();
    assert_eq!(chosen(&s), "C");
}

#[test]
fn a_chapter_moves_with_all_below_it() {
    let mut s = book();
    stand(&mut s, 3, 3);
    s.move_chapter(0, Some(5)).unwrap();
    assert_eq!(text(&s), "1:B b 1:A a 2:A1 a1| 3:A1x 2:A2 1:C");
    s.undo().unwrap();
    s.move_chapter(0, None).unwrap();
    assert_eq!(told(&s), "B C A .A1 ..A1x .A2");
    s.undo().unwrap();
    // One that is below another, to a place in a chapter further on.
    s.move_chapter(1, Some(5)).unwrap();
    assert_eq!(text(&s), "1:A a 2:A2 1:B b 2:A1 a1| 3:A1x 1:C");
    s.undo().unwrap();
    // Not into itself.
    s.move_chapter(0, Some(2)).unwrap();
    assert_eq!(told(&s), "A .A1 ..A1x .A2 B C");
}

#[test]
fn a_chapter_has_a_place_among_others_below_the_same_heading() {
    // A, A1, A1x, A2, B and C: where each would go when it goes up or down.
    let s = book();
    let ways = |down: bool| (0..6).map(|n| s.beside_next(n, down)).collect::<Vec<_>>();
    assert_eq!(ways(false), [None, None, None, Some(Some(1)), Some(Some(0)), Some(Some(4))]);
    assert_eq!(ways(true), [Some(Some(5)), Some(Some(4)), None, None, Some(None), None]);
    // One that is deeper than its place has none beside it.
    let s = open(&[h(1, "A"), h(3, "deep"), h(2, "A1"), h(2, "A2")].concat());
    let ways = |down: bool| (0..4).map(|n| s.beside_next(n, down)).collect::<Vec<_>>();
    assert_eq!(ways(false), [None, None, None, Some(Some(2))]);
    assert_eq!(ways(true), [None, None, Some(None), None]);
    let kept = format!("<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>{}", h(1, "kept"), h(1, "after"));
    let s = open(&kept);
    assert_eq!([s.beside_next(0, true), s.beside_next(1, false)], [None, Some(Some(0))]);
}

#[test]
fn what_is_found_is_counted_by_heading() {
    let s = open(&[p("sea"), h(1, "Sea"), p("sea and sea"), h(2, "Tide"), h(1, "End"), p("seaside")].concat());
    let count = |text: &str| {
        let hits = s.find(&Query { text: text.into(), case: false, whole: false });
        s.found_below(&hits)
    };
    assert_eq!(count("sea"), [3, 0, 1]);
    assert_eq!(count("tide"), [0, 1, 0]);
    assert_eq!(count("nothing"), [0, 0, 0]);
}

#[test]
fn a_chapter_takes_its_wide_pages_along() {
    let end = |setup: &str| format!("<w:p><w:pPr>{setup}</w:pPr></w:p>");
    let wide = "<w:sectPr><w:pgSz w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"/></w:sectPr>";
    // The other pages are like the last ones.
    let blank = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let xml = String::from_utf8(blank.get("word/document.xml").unwrap().to_vec()).unwrap();
    let usual = &xml[xml.rfind("<w:sectPr").unwrap()..xml.find("</w:body>").unwrap()];
    let mut s = open(&[h(1, "A"), p("a"), h(1, "B"), end(usual), p("wide"), end(wide), p("b"), h(1, "C")].concat());
    let wide = |s: &Session| s.layout().pages.iter().map(|p| p.size.0 > p.size.1).collect::<Vec<_>>();
    assert_eq!(wide(&s), [false, true, false]);
    s.move_chapter(1, Some(0)).unwrap();
    assert_eq!((told(&s).as_str(), wide(&s)), ("B A C", vec![false, true, false]));
    let page = |s: &Session, n: usize| s.headings()[n].page;
    assert_eq!([0, 1, 2].map(|n| page(&s, n)), [0, 2, 2]);
    s.delete_chapter(0).unwrap();
    assert_eq!((told(&s).as_str(), wide(&s)), ("A C", vec![false]));
}

#[test]
fn a_chapter_and_all_below_it_change_their_level() {
    let mut s = book();
    s.level_chapter(0, true).unwrap();
    assert_eq!(told(&s), ".A ..A1 ...A1x ..A2 B C");
    assert!(s.snapshot().styles.get("style:Heading4").is_some());
    s.level_chapter(0, false).unwrap();
    assert_eq!(told(&s), "A .A1 ..A1x .A2 B C");
    // There is nothing above the first level, nor below the ninth.
    assert!(!s.can_level(0, false) && s.can_level(0, true) && s.can_level(1, false));
    s.level_chapter(0, false).unwrap();
    assert_eq!(told(&s), "A .A1 ..A1x .A2 B C");
    for _ in 0..6 {
        s.level_chapter(0, true).unwrap();
    }
    assert!(!s.can_level(0, true) && s.can_level(3, true));
}

#[test]
fn a_new_heading_goes_beside_a_chapter() {
    let mut s = book();
    s.add_heading(1, Beside::Before).unwrap();
    s.input("New").unwrap();
    assert_eq!(text(&s), "1:A a 2:New| 2:A1 a1 3:A1x 2:A2 1:B b 1:C");
    s.undo().unwrap();
    s.undo().unwrap();
    s.add_heading(1, Beside::After).unwrap();
    s.input("New").unwrap();
    assert_eq!(text(&s), "1:A a 2:A1 a1 3:A1x 2:New| 2:A2 1:B b 1:C");
    let mut s = book();
    s.add_heading(5, Beside::Below).unwrap();
    s.input("New").unwrap();
    assert_eq!(text(&s), "1:A a 2:A1 a1 3:A1x 2:A2 1:B b 1:C 2:New|");
    // Its place is before the end of the section that the chapter ends with.
    let end = "<w:p><w:pPr><w:sectPr/></w:pPr><w:r><w:t>end</w:t></w:r></w:p>";
    let mut s = open(&(h(1, "A") + end + &h(1, "B")));
    s.add_heading(0, Beside::Below).unwrap();
    s.input("New").unwrap();
    assert_eq!((text(&s).as_str(), s.headings()[1].page), ("1:A end 2:New| 1:B", 0));
}

#[test]
fn a_chapter_goes_with_all_below_it() {
    let mut s = book();
    stand(&mut s, 3, 3);
    s.delete_chapter(1).unwrap();
    assert_eq!(text(&s), "1:A a 2:A2| 1:B b 1:C");
    s.delete_chapter(3).unwrap();
    assert_eq!(text(&s), "1:A a 2:A2| 1:B b");
    s.delete_chapter(0).unwrap();
    assert_eq!(text(&s), "1:B| b");
    s.delete_chapter(0).unwrap();
    assert_eq!(text(&s), "|");
    for _ in 0..4 {
        s.undo().unwrap();
    }
    assert_eq!(told(&s), "A .A1 ..A1x .A2 B C");
}

#[test]
fn headings_in_a_control_stay_where_they_are() {
    let held = format!("<w:sdt><w:sdtPr/><w:sdtContent>{}{}</w:sdtContent></w:sdt>", h(1, "Held"), p("held"));
    let mut s = open(&[h(1, "A"), p("a"), held, h(1, "B")].concat());
    assert_eq!(told(&s), "A Held B");
    assert_eq!(s.headings().iter().map(|h| h.moves()).collect::<Vec<_>>(), [true, false, true]);
    s.move_chapter(1, None).unwrap();
    assert_eq!(told(&s), "A Held B");
    // Others go around it.
    s.move_chapter(2, Some(1)).unwrap();
    assert_eq!(told(&s), "A B Held");
}

// --- Promote and demote where the caret is ----------------------------------------------------------

#[test]
fn paragraphs_change_their_level() {
    let mut s = open(&[h(1, "A"), h(2, "B"), p("c"), p("d")].concat());
    stand(&mut s, 1, 1);
    s.level_paras(true).unwrap();
    assert_eq!(text(&s), "1:A 3:B| c d");
    s.level_paras(false).unwrap();
    s.level_paras(false).unwrap();
    s.level_paras(false).unwrap();
    assert_eq!(text(&s), "1:A 1:B| c d");
    // Text becomes a heading like the one before it, or one below that.
    stand(&mut s, 2, 2);
    s.level_paras(false).unwrap();
    assert_eq!(text(&s), "1:A 1:B 1:c| d");
    stand(&mut s, 3, 3);
    s.level_paras(true).unwrap();
    assert_eq!(text(&s), "1:A 1:B 1:c 2:d|");
    // Several at once, in one step.
    stand(&mut s, 1, 3);
    s.level_paras(true).unwrap();
    assert_eq!(text(&s), "1:A 2:B 2:c 3:d|");
    s.undo().unwrap();
    assert_eq!(text(&s), "1:A 1:B 1:c 2:d|");
}

#[test]
fn items_of_a_list_go_in_and_out() {
    let mut s = open(&(p("x") + &p("y")));
    s.select_all();
    s.set_list(Some(&write_doc::lists::ListKind::Outline(0))).unwrap();
    stand(&mut s, 1, 1);
    let level = |s: &Session| s.layout().shown(s.selection().head.para).unwrap().format.list.unwrap().1;
    s.level_paras(true).unwrap();
    assert_eq!((level(&s), text(&s).as_str()), (1, "x y|"));
    s.level_paras(false).unwrap();
    assert_eq!(level(&s), 0);
}

// --- Moving paragraphs ------------------------------------------------------------------------------

#[test]
fn paragraphs_move_up_and_down() {
    let mut s = open(&["a", "b", "c", "d"].map(p).concat());
    stand(&mut s, 1, 1);
    s.move_paras(true).unwrap();
    assert_eq!(text(&s), "a c b| d");
    s.move_paras(true).unwrap();
    s.move_paras(true).unwrap();
    assert_eq!(text(&s), "a c d b|");
    stand(&mut s, 1, 2);
    s.move_paras(false).unwrap();
    assert_eq!((text(&s).as_str(), chosen(&s).as_str()), ("c d| a b", "c\nd"));
    s.move_paras(false).unwrap();
    assert_eq!(text(&s), "c d| a b");
}

#[test]
fn a_paragraph_that_the_selection_only_reaches_stays() {
    let mut s = open(&["a", "b", "c", "d"].map(p).concat());
    let id = |s: &Session, n: usize| Pos { para: s.snapshot().body().paras()[n].id, at: 0 };
    s.select(id(&s, 0), id(&s, 1));
    s.move_paras(true).unwrap();
    assert_eq!((text(&s).as_str(), chosen(&s).as_str()), ("b a| c d", "a"));
    s.move_paras(true).unwrap();
    assert_eq!(text(&s), "b c a| d");
    // The same with a chapter that is selected as a whole.
    let mut s = open(&[h(1, "A"), p("a"), h(1, "B"), p("b")].concat());
    s.select(id(&s, 0), id(&s, 2));
    s.move_paras(true).unwrap();
    assert_eq!((text(&s).as_str(), chosen(&s).as_str()), ("1:B 1:A a| b", "A\na"));
}

#[test]
fn the_caret_does_not_end_up_in_a_cell_that_does_not_show() {
    let cell = |merge: &str, t: &str| format!("<w:tc><w:tcPr>{merge}</w:tcPr>{}</w:tc>", p(t));
    let row = |merge: &str, t: &str| format!("<w:tr>{}{}</w:tr>", cell("", t), cell(merge, t));
    let grid = "<w:tblGrid><w:gridCol w:w=\"900\"/><w:gridCol w:w=\"900\"/></w:tblGrid>";
    let rows = row("<w:vMerge w:val=\"restart\"/>", "r") + &row("<w:vMerge/>", "");
    let table = format!("<w:tbl><w:tblPr/>{grid}{rows}</w:tbl>");
    let mut s = open(&(h(1, "A") + &table + &p("x") + &p("y")));
    let id = |s: &Session, n: usize| Pos { para: s.snapshot().body().paras()[n].id, at: 0 };
    s.select(id(&s, 0), id(&s, 5));
    s.move_paras(true).unwrap();
    assert!(s.caret().is_some(), "{}", text(&s));
    // The same with a chapter that ends with that table.
    let mut s = open(&(h(1, "A") + &table));
    s.select_chapter(0).unwrap();
    assert!(s.caret().is_some(), "{}", text(&s));
    let mut s = open(&(p("a") + &table + &h(1, "A")));
    stand(&mut s, 5, 5);
    s.delete_chapter(0).unwrap();
    assert!(s.caret().is_some(), "{}", text(&s));
}

#[test]
fn text_below_a_heading_has_no_level_to_change() {
    let mut s = open(&[h(1, "A"), p("a"), h(2, "B"), p("b"), h(1, "C")].concat());
    s.select_chapter(0).unwrap();
    s.level_paras(true).unwrap();
    assert_eq!(text(&s), "2:A a 3:B b 1:C|");
    s.level_paras(false).unwrap();
    assert_eq!(text(&s), "1:A a 2:B b 1:C|");
    // Without a heading among it, the text becomes one.
    stand(&mut s, 1, 1);
    s.level_paras(true).unwrap();
    assert_eq!(text(&s), "1:A 2:a| 2:B b 1:C");
}

/// The parts of a table of contents, of which the last one also has a text of its own.
fn contents(end: &str) -> [String; 3] {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let first = format!("<w:r><w:instrText> TOC </w:instrText></w:r>{}<w:r><w:t>one</w:t></w:r>", c("separate"));
    let last = end.replacen("<w:r>", &(c("end") + "<w:r>"), 1);
    [format!("<w:p>{}{first}</w:p>", c("begin")), p("two"), last]
}

#[test]
fn nothing_gets_into_a_table_of_contents() {
    // A paragraph goes past all of it.
    let mut s = open(&(p("x") + &contents(&p("three")).concat() + &p("y") + &p("z")));
    stand(&mut s, 4, 4);
    s.move_paras(false).unwrap();
    assert_eq!(text(&s), "x y| one two three z");
    s.move_paras(true).unwrap();
    assert_eq!(text(&s), "x one two three y| z");
    // It can end in the heading after it. Then no chapter can go between them.
    let mut s = open(&(contents(&h(1, "A")).concat() + &p("a") + &h(1, "B") + &p("b")));
    assert!(matches!(s.move_chapter(1, Some(0)), Err(Error::HalfField)));
    assert_eq!(text(&s), "one| two 1:A a 1:B b");
}

#[test]
fn a_chapter_that_goes_on_in_a_control_stays_whole() {
    let control = |t: &str| format!("<w:sdt><w:sdtPr/><w:sdtContent>{t}</w:sdtContent></w:sdt>");
    let mut s = open(&[h(1, "A"), p("a"), control(&(p("more") + &h(1, "B") + &p("b"))), h(1, "C")].concat());
    assert!(matches!(s.move_chapter(0, None), Err(Error::HalfField)));
    assert!(matches!(s.delete_chapter(0), Err(Error::HalfField)));
    assert_eq!(text(&s), "1:A| a more 1:B b 1:C");
    // With nothing of it in the control, it moves past that.
    let mut s = open(&[h(1, "A"), p("a"), control(&(h(1, "B") + &p("b"))), h(1, "C")].concat());
    s.move_chapter(0, Some(2)).unwrap();
    assert_eq!(text(&s), "1:B b 1:A| a 1:C");
}

#[test]
fn paragraphs_move_in_their_footnote() {
    let r = |id: u32| format!("<w:p><w:r><w:footnoteReference w:id=\"{id}\"/></w:r></w:p>");
    let two = |id: u32| p(&format!("a{id}")) + &p(&format!("b{id}"));
    let note = |id: u32| format!("<w:footnote w:id=\"{id}\">{}</w:footnote>", two(id));
    let mut s = util::open_with(&(r(1) + &r(2)), &[("footnotes", &(note(1) + &note(2)))]);
    let notes = |s: &Session| {
        let paras = s.snapshot().stories.iter().flat_map(|s| s.paras()).map(|p| (p.id, p.plain()));
        paras.filter(|p| !p.1.is_empty()).collect::<Vec<_>>()
    };
    let at = Pos { para: notes(&s)[0].0, at: 0 };
    s.select(at, at);
    s.move_paras(true).unwrap();
    let told: Vec<String> = notes(&s).into_iter().map(|p| p.1).collect();
    assert_eq!(told, ["b1", "a1", "a2", "b2"]);
}

#[test]
fn paragraphs_pass_a_table_and_stay_in_a_cell() {
    let row = |a: &str| {
        format!(
            "<w:tr><w:tc><w:tcPr/>{}</w:tc><w:tc><w:tcPr/>{}{}</w:tc></w:tr>",
            p(a),
            p(&format!("{a}1")),
            p(&format!("{a}2"))
        )
    };
    let table = format!(
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"900\"/><w:gridCol w:w=\"900\"/></w:tblGrid>{}{}</w:tbl>",
        row("r"),
        row("s")
    );
    let mut s = open(&[p("a"), table, p("b")].concat());
    stand(&mut s, 0, 0);
    s.move_paras(true).unwrap();
    assert_eq!(text(&s), "r r1 r2 s s1 s2 a| b");
    s.undo().unwrap();
    // In a table the row moves.
    stand(&mut s, 2, 2);
    s.move_paras(true).unwrap();
    assert_eq!(text(&s), "a s s1 s2 r r1| r2 b");
    s.move_paras(true).unwrap();
    assert_eq!(text(&s), "a s s1 s2 r r1| r2 b");
    s.move_paras(false).unwrap();
    assert_eq!(text(&s), "a r r1| r2 s s1 s2 b");
}

#[test]
fn rows_that_share_a_cell_stay_together() {
    let cell = |merge: &str, t: &str| format!("<w:tc><w:tcPr>{merge}</w:tcPr>{}</w:tc>", p(t));
    let row = |merge: &str, t: &str| format!("<w:tr>{}{}</w:tr>", cell(merge, t), cell("", &t.to_uppercase()));
    let grid = "<w:tblGrid><w:gridCol w:w=\"900\"/><w:gridCol w:w=\"900\"/></w:tblGrid>";
    let rows = [row("", "a"), row("<w:vMerge w:val=\"restart\"/>", "b"), row("<w:vMerge/>", ""), row("", "d")].concat();
    let mut s = open(&format!("<w:tbl><w:tblPr/>{grid}{rows}</w:tbl>{}", p("")));
    stand(&mut s, 1, 1);
    let before = text(&s);
    assert!(s.move_paras(true).is_err());
    assert_eq!(text(&s), before);
}

/// Leaving a header that stayed empty takes it back, and with it the lines that the table of contents got since then. A
/// chapter has another place in the text after that.
#[test]
fn chapters_are_found_after_an_empty_header() {
    let code = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let toc = format!(
        "<w:p>{}<w:r><w:instrText>TOC \\o \"1-3\"</w:instrText></w:r>{}<w:r><w:t>old</w:t></w:r></w:p><w:p>{}</w:p>",
        code("begin"),
        code("separate"),
        code("end")
    );
    let begin = || {
        let mut s = open(&[toc.clone(), h(1, "A"), p("a"), h(1, "B"), p("b"), h(1, "C"), p("c")].concat());
        s.enter_margin(0, false).unwrap();
        s.freshen().unwrap();
        assert!(text(&s).starts_with("A\t1 B\t1 C\t1"), "{}", text(&s));
        s
    };
    let after = |f: &dyn Fn(&mut Session)| {
        let mut s = begin();
        f(&mut s);
        text(&s)
    };
    assert_eq!(after(&|s| s.delete_chapter(1).unwrap()), "old|  1:A a 1:C c");
    assert_eq!(after(&|s| s.add_heading(2, Beside::Before).unwrap()), "old  1:A a 1:B b 1:| 1:C c");
    assert_eq!(after(&|s| s.add_heading(2, Beside::After).unwrap()), "old  1:A a 1:B b 1:C c 1:|");
    assert_eq!(after(&|s| s.move_chapter(2, Some(0)).unwrap()), "A\t1 B\t1 C\t1  1:C c 1:A a 1:B b");
    let mut s = begin();
    s.select_chapter(1).unwrap();
    assert_eq!(chosen(&s).trim(), "B\nb");
}
