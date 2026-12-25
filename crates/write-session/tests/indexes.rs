//! Marking what goes into indexes and tables of authorities, and making those.
mod util;
use std::path::PathBuf;
use util::*;
use write_doc::{
    Authorities, Entry, Index, PageChange,
    authorities::{AuthorityMark, AuthorityPlan},
    index::{IndexMark, IndexPlan, Paged, Term},
    rich::Rich,
};
use write_session::{Error, Listing, Motion, Scope, Session};

fn text(s: &Session) -> Vec<String> {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

/// A mark for an entry that stands below others, with `:` between them.
fn entry(path: &str) -> Entry {
    Entry::Index(IndexMark { path: path.split(':').map(Term::plain).collect(), ..IndexMark::default() })
}

fn index(columns: Option<usize>) -> Index {
    Index { plan: IndexPlan { columns, ..IndexPlan::default() }, leader: Some('.') }
}

/// What the marks in the text say, each after the text of its paragraph up to there.
fn marked(s: &Session) -> Vec<(String, String)> {
    let snap = s.snapshot();
    let all = snap.entries(&s.layout().formats);
    let before = |f: &write_doc::field::Field<write_doc::Pos>| {
        snap.para(f.range.start.para).unwrap().plain_in(0..f.range.start.at)
    };
    all.iter().map(|(f, e)| (before(f), e.code().text())).collect()
}

#[test]
fn what_is_selected_goes_into_the_index() {
    let mut s = open(&(p("A fig tree and more figs") + &p("Last")));
    select(&mut s, (0, 2), (0, 5));
    assert_eq!(s.selected_term(), Some(Rich::plain("fig")));
    s.mark_entry(&entry("Trees:fig")).unwrap();
    assert_eq!(marked(&s), [("A fig".into(), "XE \"Trees:fig\"".into())]);
    // The text is still selected, for another mark.
    assert_eq!(s.selected_term(), Some(Rich::plain("fig")));
    s.mark_entry(&entry("Fig")).unwrap();
    s.go(Motion::End, false);
    assert!(s.takes_contents());
    s.insert_index(&index(None)).unwrap();
    assert_eq!(text(&s), ["A fig tree and more figs", "Last", "", "Fig, 1", "Trees", "fig, 1", ""]);
    (0..3).for_each(|_| s.undo().unwrap());
    assert_eq!((text(&s), marked(&s)), (vec!["A fig tree and more figs".into(), "Last".into()], vec![]));
}

#[test]
fn how_a_term_looks_goes_with_it() {
    let look = |look: &str, t: &str| format!("<w:r><w:rPr>{look}</w:rPr><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    let body = look("<w:i/><w:color w:val=\"FF0000\"/>", "Homo") + &look("<w:color w:val=\"FF0000\"/>", " erectus ");
    let mut s = open(&(format!("<w:p>{body}</w:p>") + &p("one")));
    select(&mut s, (0, 0), (0, 13));
    let term = s.selected_term().unwrap();
    assert_eq!(term.text(), "Homo erectus");
    let slanted: Vec<bool> = term.parts().iter().map(|(_, look)| look.has("i")).collect();
    assert_eq!((slanted, term.parts().iter().any(|p| p.1.has("color"))), (vec![true, false], false));
    // Nothing is selected, or more than a term can be.
    s.go(Motion::Start, false);
    assert_eq!(s.selected_term(), None);
    select(&mut s, (0, 2), (1, 2));
    assert_eq!(s.selected_term(), None);
}

#[test]
fn all_places_with_a_word_can_be_marked() {
    let mut s = open(&(p("fig, figs, Fig and fig") + &p("no") + &p("a fig") + &p("fig")));
    select(&mut s, (2, 2), (2, 5));
    s.mark_entry(&entry("fig")).unwrap();
    // The first in each paragraph, but not those that have the same mark already.
    assert_eq!(s.mark_all(&entry("fig"), "fig").unwrap(), 2);
    let all: Vec<String> = marked(&s).into_iter().map(|m| m.0).collect();
    assert_eq!(all, ["fig", "a fig", "fig"]);
    assert_eq!(s.mark_all(&entry("fig"), "fig").unwrap(), 0);
    assert_eq!(s.selected_term(), Some(Rich::plain("fig")));
    s.undo().unwrap();
    assert_eq!(marked(&s).len(), 1);
    // What Write makes itself gets no marks.
    s.go(Motion::End, false);
    s.insert_index(&index(None)).unwrap();
    assert_eq!(s.mark_all(&entry("again"), "fig").unwrap(), 3);
}

/// A file with words to look for, and beside them their entries.
fn words(rows: &[[&str; 2]]) -> (tempfile::TempDir, PathBuf) {
    let row = |cells: &[&str; 2]| {
        let cell = |t: &&str| format!("<w:tc><w:tcPr/>{}</w:tc>", if t.is_empty() { "<w:p/>".into() } else { p(t) });
        format!("<w:tr>{}</w:tr>", cells.iter().map(cell).collect::<String>())
    };
    let rows: String = rows.iter().map(row).collect();
    let list = document(&format!("<w:tbl><w:tblPr/><w:tblGrid/>{rows}</w:tbl><w:p/>"));
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("words.docx");
    std::fs::write(&file, list.save().unwrap()).unwrap();
    (folder, file)
}

#[test]
fn a_list_of_words_marks_them_all() {
    let (_folder, file) = words(&[["fig", "Trees:Fig"], ["plum", ""], ["", "nothing"], ["absent", "Absent"]]);
    let mut s = open(&(p("a fig and a plum") + &p("plum")));
    assert_eq!(s.mark_from(&file).unwrap(), 3);
    let codes: Vec<String> = marked(&s).into_iter().map(|m| m.1).collect();
    assert_eq!(codes, ["XE \"Trees:Fig\"", "XE \"plum\"", "XE \"plum\""]);
    s.undo().unwrap();
    assert_eq!(marked(&s), []);
    // A file without a table has no words.
    std::fs::write(&file, document(&p("fig")).save().unwrap()).unwrap();
    assert!(matches!(s.mark_from(&file), Err(Error::NoWords)));
}

#[test]
fn marks_for_words_that_overlap_stand_side_by_side() {
    let rows = ["Vitamin C", "Vitamin", "New York City", "York"].map(|w| [w, ""]);
    let (_folder, file) = words(&rows);
    let mut s = open(&(p("Take Vitamin C now") + &p("New York City")));
    assert_eq!(s.mark_from(&file).unwrap(), 4);
    let of = |text: &str, term: &str| (text.to_string(), format!("XE \"{term}\""));
    let all = [
        of("Take Vitamin", "Vitamin"),
        of("Take Vitamin C", "Vitamin C"),
        of("New York", "York"),
        of("New York City", "New York City"),
    ];
    assert_eq!(marked(&s), all);
}

#[test]
fn an_index_goes_with_its_sections_where_the_first_page_has_its_own_header() {
    let own = |xml: String, _: &mut _| xml.replace("</w:sectPr></w:body>", "<w:titlePg/></w:sectPr></w:body>");
    let mut s = changed(&open(&(p("one") + &p("two") + &p("three"))), "word/document.xml", own);
    select(&mut s, (0, 0), (0, 3));
    s.mark_entry(&entry("fig")).unwrap();
    let shape = |s: &Session| (text(s), s.layout().sections.len());
    let before = shape(&s);
    select(&mut s, (1, 0), (1, 0));
    s.insert_index(&index(Some(2))).unwrap();
    let with = shape(&s);
    assert_eq!(with, (["one", "", "fig, 1", "", "", "two", "three"].map(String::from).into(), 3));
    select(&mut s, (2, 0), (2, 0));
    for columns in [3, 1, 2] {
        s.change_index(&index(Some(columns))).unwrap();
        assert_eq!(s.index(), Some(index(Some(columns))));
    }
    assert_eq!(shape(&s), with);
    s.remove_list().unwrap();
    assert_eq!(shape(&s), before);
}

#[test]
fn an_index_says_so_when_all_its_marks_went_at_once() {
    let mut s = open(&(p("a fig and a plum") + &p("Last") + &p("")));
    for (range, term) in [((2, 5), "fig"), ((12, 16), "plum")] {
        // The first mark is there already when the second one comes.
        let after = |at: usize| at + if term == "plum" { 3 } else { 0 };
        select(&mut s, (0, after(range.0)), (0, after(range.1)));
        s.mark_entry(&entry(term)).unwrap();
    }
    s.go(Motion::End, false);
    s.insert_index(&index(None)).unwrap();
    assert_eq!(text(&s)[2..], ["", "fig, 1", "plum, 1", ""]);
    select(&mut s, (0, 0), (1, 0));
    s.erase(Motion::Left).unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s), ["Last", "No index entries found.", ""]);
    s.undo().unwrap();
    assert_eq!(text(&s)[2..], ["", "fig, 1", "plum, 1", ""]);
}

#[test]
fn a_mark_can_be_changed_and_taken_away() {
    let mut s = open(&(p("A fig tree") + &p("")));
    select(&mut s, (0, 2), (0, 5));
    let here = |s: &Session| s.entries_here().into_iter().map(|e| e.1).collect::<Vec<_>>();
    assert_eq!(here(&s), []);
    s.mark_entry(&entry("fig")).unwrap();
    // It is beside the text that is selected, and beside the caret after it.
    assert_eq!(here(&s), [entry("fig")]);
    s.go(Motion::Right, false);
    assert_eq!(here(&s), [entry("fig")]);
    let bold = Paged { bold: true, ..Paged::default() };
    let Entry::Index(now) = entry("Fig") else { unreachable!() };
    let at = s.entries_here()[0].0;
    s.change_entry(at, &Entry::Index(IndexMark { paged: bold, ..now })).unwrap();
    assert_eq!(marked(&s)[0].1, "XE \"Fig\" \\b");
    assert!(see(&s).starts_with("A fig| tree"), "{}", see(&s));
    s.remove_entry(at).unwrap();
    assert_eq!((marked(&s), here(&s)), (vec![], vec![]));
    // A header has no place in the order of the text.
    assert!(s.can_mark());
    s.enter_margin(0, false).unwrap();
    assert!(!s.can_mark());
    assert!(matches!(s.mark_entry(&entry("fig")), Err(Error::NoMark)));
}

#[test]
fn an_index_can_be_changed_and_removed() {
    let mut s = open(&(p("A fig tree") + &p("")));
    select(&mut s, (0, 2), (0, 5));
    s.mark_entry(&entry("fig")).unwrap();
    s.go(Motion::End, false);
    let preview: Vec<String> = s.index_lines(&IndexPlan::default(), 5).iter().map(|l| l.text.text()).collect();
    assert_eq!(preview, ["fig, 1"]);
    s.insert_index(&index(Some(2))).unwrap();
    let all = ["A fig tree", "", "fig, 1", "", ""];
    assert_eq!((text(&s), s.list_here()), (all.map(String::from).into(), None));
    s.go(Motion::Up, false);
    assert_eq!(s.list_here(), Some(Listing::Index));
    assert!(!s.takes_contents());
    let now = s.index().unwrap();
    assert_eq!(now, index(Some(2)));
    // Nobody types into it.
    assert!(matches!(s.input("x"), Err(Error::Told)));
    let plan = IndexPlan { columns: Some(3), heading: Some("A".into()), before_page: Some("\t".into()), ..now.plan };
    s.change_index(&Index { plan: plan.clone(), leader: None }).unwrap();
    assert_eq!(text(&s), ["A fig tree", "", "F", "fig\t1", "", ""]);
    assert_eq!((s.list_here(), s.index()), (Some(Listing::Index), Some(Index { plan, leader: None })));
    s.renew_list().unwrap();
    s.remove_list().unwrap();
    assert_eq!((text(&s), s.list_here()), (vec!["A fig tree".into(), "".into()], None));
    s.undo().unwrap();
    assert_eq!(text(&s).len(), 6);
}

fn authority(long: Option<&str>, short: &str, category: Option<usize>) -> Entry {
    let long = long.map(Rich::plain);
    Entry::Authority(AuthorityMark { long, short: short.into(), category, ..AuthorityMark::default() })
}

#[test]
fn every_reference_to_a_case_can_be_marked() {
    let long = "Doe v. Roe, 123 F.4th 456";
    let mut s = open(&(p(&format!("As in Doe v. Roe, see {long}.")) + &p("Doe v. Roe; Doe v. Roe") + &p("")));
    select(&mut s, (0, 22), (0, 22 + long.len()));
    let case = authority(Some(long), "Doe v. Roe", Some(1));
    assert_eq!(s.mark_all(&case, long).unwrap(), 4);
    // The first mark says what it is, and the others only which one they mean.
    let all = marked(&s);
    let first = format!("TA \\l \"{long}\" \\s \"Doe v. Roe\" \\c 1");
    assert_eq!(all[0], ("As in Doe v. Roe".into(), first));
    assert!(all[1..].iter().all(|m| m.1 == "TA \\s \"Doe v. Roe\""), "{all:?}");
    assert!(all[1].0.ends_with("456"), "{all:?}");
    assert_eq!(s.mark_all(&case, long).unwrap(), 0);
    s.go(Motion::End, false);
    let plan = AuthorityPlan { heading: true, passim: true, ..AuthorityPlan::default() };
    s.insert_authorities(&[Authorities { plan: plan.clone(), leader: Some('.') }]).unwrap();
    assert_eq!(text(&s)[2..], ["Cases".to_string(), format!("{long}\t1"), "".into()]);
    s.go(Motion::Up, false);
    s.go(Motion::Up, false);
    assert_eq!(s.list_here(), Some(Listing::Authorities));
    let plan = AuthorityPlan { heading: false, ..plan };
    s.change_authorities(&Authorities { plan, leader: None }).unwrap();
    assert_eq!(text(&s)[2..], [format!("{long}\t1"), "".into()]);
    s.remove_list().unwrap();
    assert_eq!(text(&s).len(), 3);
}

/// A session with a reference to a case in each of so many paragraphs, and a table of them at the end.
fn with_cases(count: usize) -> Session {
    let mut s = open(&(p("Doe v. Roe").repeat(count) + &p("")));
    select(&mut s, (0, 0), (0, 10));
    assert_eq!(s.mark_all(&authority(Some("Doe v. Roe"), "Doe", Some(1)), "Doe v. Roe").unwrap(), count);
    s.go(Motion::End, false);
    let plan = AuthorityPlan { heading: true, ..AuthorityPlan::default() };
    s.insert_authorities(&[Authorities { plan, leader: None }]).unwrap();
    assert_eq!(text(&s)[count..], ["Cases", "Doe v. Roe\t1", ""]);
    s
}

#[test]
fn a_table_of_another_category_has_its_name() {
    let mut s = with_cases(1);
    let law = authority(Some("A Law"), "Law", Some(2));
    select(&mut s, (0, 0), (0, 0));
    s.mark_entry(&law).unwrap();
    select(&mut s, (2, 0), (2, 0));
    let of = |category| {
        let plan = AuthorityPlan { heading: true, category, ..AuthorityPlan::default() };
        Authorities { plan, leader: None }
    };
    s.change_authorities(&of(2)).unwrap();
    assert_eq!(text(&s)[1..], ["Statutes", "A Law\t1", ""]);
    // There is nothing in this one, but there can be later.
    s.change_authorities(&of(3)).unwrap();
    let nothing = "No table of authorities entries found.";
    assert_eq!(text(&s)[1..], [nothing, ""]);
    s.change_authorities(&of(1)).unwrap();
    assert_eq!(text(&s)[1..], ["Cases", "Doe v. Roe\t1", ""]);
}

#[test]
fn a_table_that_was_empty_gets_its_name_back() {
    let mut s = with_cases(1);
    select(&mut s, (0, 0), (0, 0));
    let law = s.snapshot().entries(&s.layout().formats)[0].clone();
    s.remove_entry(law.0.range.start).unwrap();
    assert_eq!(text(&s)[1..], ["No table of authorities entries found.", ""]);
    s.mark_entry(&law.1).unwrap();
    assert_eq!(text(&s)[1..], ["Cases", "Doe v. Roe\t1", ""]);
}

#[test]
fn a_case_stays_in_the_table_when_the_text_that_told_about_it_goes() {
    let mut s = with_cases(3);
    let codes = |s: &Session| marked(s).into_iter().map(|m| m.1).collect::<Vec<_>>();
    let (first, next) = ("TA \\l \"Doe v. Roe\" \\s \"Doe\" \\c 1", "TA \\s \"Doe\"");
    assert_eq!(codes(&s), [first, next, next]);
    select(&mut s, (0, 0), (1, 0));
    s.cut().unwrap();
    s.freshen().unwrap();
    assert_eq!(codes(&s), [first, next]);
    assert_eq!(text(&s)[2..], ["Cases", "Doe v. Roe\t1", ""]);
    s.undo().unwrap();
    assert_eq!(codes(&s), [first, next, next]);
}

#[test]
fn a_mark_in_a_heading_does_not_show_in_the_table_of_contents() {
    let head = "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>Figs</w:t></w:r></w:p>";
    let mut s = open(&("<w:p/>".to_string() + head + &p("")));
    s.insert_contents(&write_doc::Contents::headings(3), false).unwrap();
    select(&mut s, (2, 0), (2, 4));
    s.mark_entry(&entry("Figs")).unwrap();
    assert_eq!(text(&s)[..3], ["Figs\t1", "", "Figs"]);
    s.go(Motion::End, false);
    s.insert_index(&index(None)).unwrap();
    assert_eq!(text(&s)[..5], ["Figs\t1", "", "Figs", "", "Figs, 1"]);
}

#[test]
fn marks_for_a_case_go_along_with_the_one_that_tells_about_it() {
    let mut s = open(&(p("Smith v. Jones, 12") + &p("Smith") + &p("Smith") + &p("")));
    select(&mut s, (0, 0), (0, 18));
    let long = s.selected_term();
    let case = AuthorityMark { long, short: "Smith".into(), category: Some(1), ..AuthorityMark::default() };
    assert_eq!(s.mark_all(&Entry::Authority(case.clone()), "Smith v. Jones, 12").unwrap(), 3);
    assert_eq!(s.marked_authorities(), std::slice::from_ref(&case));
    let codes = |s: &Session| marked(s).into_iter().map(|m| m.1).collect::<Vec<_>>();
    // Another short name is theirs too, or they would be about nothing.
    s.go(Motion::Start, false);
    s.go(Motion::LineEnd, false);
    let at = s.entries_here()[0].0;
    s.change_entry(at, &Entry::Authority(AuthorityMark { short: "S. v. J.".into(), ..case })).unwrap();
    let first = "TA \\l \"Smith v. Jones, 12\" \\s \"S. v. J.\" \\c 1";
    assert_eq!(codes(&s), [first, "TA \\s \"S. v. J.\"", "TA \\s \"S. v. J.\""]);
    // The next one tells about it when this one goes.
    s.remove_entry(at).unwrap();
    assert_eq!(codes(&s), [first, "TA \\s \"S. v. J.\""]);
    s.undo().unwrap();
    assert_eq!(codes(&s).len(), 3);
}

#[test]
fn an_entry_shows_what_it_will_look_like() {
    let marked = "<w:p><w:bookmarkStart w:id=\"1\" w:name=\"part\"/><w:r><w:t>One</w:t></w:r></w:p>";
    let last = "<w:p><w:r><w:br w:type=\"page\"/><w:t>three</w:t></w:r><w:bookmarkEnd w:id=\"1\"/></w:p>";
    let s = open(&(marked.to_string() + &p("two") + last));
    let paged = Paged { around: Some("part".into()), ..Paged::default() };
    let lines = s.entry_lines(&IndexMark { paged, ..IndexMark::of(Rich::plain("Numbers")) }, None);
    assert_eq!(lines.iter().map(|l| l.text.text()).collect::<Vec<_>>(), ["Numbers, 1–2"]);
}

#[test]
fn the_text_goes_on_behind_a_list() {
    let plan = AuthorityPlan { category: 1, ..Default::default() };
    for (at, columns) in [(3, None), (3, Some(2)), (1, None), (1, Some(2))] {
        let mut s = open(&p("one"));
        select(&mut s, (0, at), (0, at));
        s.insert_index(&index(columns)).unwrap();
        s.input("x").unwrap();
        let all = s.snapshot().body().paras().iter().map(|p| p.plain()).collect::<String>();
        assert!(
            all.starts_with(&"one"[..at]) && all.ends_with(&format!("x{}", &"one"[at..])),
            "{at} {columns:?} {all}"
        );
    }
    let mut s = open(&p("one"));
    s.go(Motion::End, false);
    s.insert_authorities(&[Authorities { plan, leader: None }]).unwrap();
    s.input("x").unwrap();
    assert!(s.snapshot().body().paras().last().unwrap().plain().ends_with('x'));
    let mut s = open(&(p("one") + &p("two")));
    s.go(Motion::LineEnd, false);
    s.insert_contents(&write_doc::Contents::headings(3), true).unwrap();
    s.input("x").unwrap();
    assert_eq!(text(&s), ["one", "Contents", "No table of contents entries found.", "xtwo"]);
}

#[test]
fn quotes_in_what_is_marked_stay() {
    for said in ["“Nobody,” n.d.", "a \"b\" c", "C:\\x"] {
        let mut s = open(&p("one"));
        s.mark_entry(&Entry::Index(IndexMark::of(Rich::plain(said)))).unwrap();
        let Entry::Index(m) = &s.entries_here()[0].1 else { panic!() };
        assert_eq!(m.path[0].text.text(), said);
    }
}

#[test]
fn text_keeps_its_page_numbers_when_the_index_before_it_goes() {
    let formats = |s: &Session| s.layout().sections.iter().map(|s| s.number_format.to_string()).collect::<Vec<_>>();
    let mut s = open(&(p("one") + &p("two")));
    select(&mut s, (1, 0), (1, 0));
    s.insert_index(&index(Some(2))).unwrap();
    s.change_pages(Scope::Sections, &[PageChange::Numbers("upperRoman".into(), None)]).unwrap();
    assert_eq!(formats(&s), ["decimal", "decimal", "upperRoman"]);
    select(&mut s, (1, 0), (1, 0));
    assert_eq!(s.list_here(), Some(Listing::Index));
    s.remove_list().unwrap();
    assert_eq!((formats(&s), text(&s).concat()), (vec!["decimal".into(), "upperRoman".into()], "onetwo".into()));
}

#[test]
fn the_caret_stays_in_the_index_that_changed() {
    let mut s = open(
        &(p("one") + "<w:tbl><w:tblPr/><w:tblGrid/><w:tr><w:tc>" + &p("two") + "</w:tc></w:tr></w:tbl>" + &p("three")),
    );
    select(&mut s, (0, 0), (0, 0));
    s.insert_index(&index(None)).unwrap();
    let at = write_doc::Pos { para: para(&s, "two").id, at: 3 };
    s.select(at, at);
    s.insert_index(&index(None)).unwrap();
    assert_eq!(s.list_here(), Some(Listing::Index));
    let new = Index { plan: IndexPlan { columns: Some(2), run_in: true, ..IndexPlan::default() }, leader: None };
    s.change_index(&new).unwrap();
    assert_eq!(s.index().map(|x| x.plan.run_in), Some(true));
}

/// The text of paragraphs with a field around them.
fn around(code: &str, rows: &[&str]) -> String {
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let begin = format!("{}<w:r><w:instrText>{code}</w:instrText></w:r>{}", mark("begin"), mark("separate"));
    let rows: String = rows.iter().map(|r| p(r)).collect();
    format!("<w:p>{begin}</w:p>{rows}<w:p>{}</w:p>", mark("end"))
}

#[test]
fn a_list_that_is_out_of_date_is_renewed_when_asked_for() {
    let mark = "<w:p><w:r><w:t>pear</w:t></w:r><w:fldSimple w:instr=\" XE &quot;pear&quot; \"/></w:p>";
    let mut s = open(&(mark.to_string() + &around("INDEX", &["apple, 9"]) + &p("")));
    assert_eq!(text(&s), ["pear", "", "apple, 9", "", ""]);
    select(&mut s, (2, 0), (2, 0));
    s.renew_list().unwrap();
    assert_eq!(text(&s), ["pear", "", "pear, 1", "", ""]);
    // One that is about files that Write does not read stays, and says why.
    let mut s = open(
        &(mark.to_string() + "<w:p><w:fldSimple w:instr=\"RD other.docx\"/></w:p>" + &around("INDEX", &["apple, 9"])),
    );
    select(&mut s, (3, 0), (3, 0));
    assert!(matches!(s.renew_list(), Err(Error::Stays(write_doc::Stays::OtherFiles))));
    assert!(matches!(s.change_index(&index(None)), Err(Error::Stays(write_doc::Stays::OtherFiles))));
    assert_eq!(text(&s)[3], "apple, 9");
    // A new one would have nothing of those.
    select(&mut s, (0, 0), (0, 0));
    assert!(matches!(s.insert_index(&index(None)), Err(Error::OtherFiles)));
}

/// A list with a section of its own in it, which Write leaves as it is, and one that it keeps up to date.
#[test]
fn nothing_is_marked_in_a_list() {
    let row = |props: &str, text: &str| format!("<w:p><w:pPr>{props}</w:pPr>{text}</w:p>");
    let t = |text: &str| format!("<w:r><w:t>{text}</w:t></w:r>");
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let begin = mark("begin") + "<w:r><w:instrText>TOC \\o</w:instrText></w:r>" + &mark("separate");
    for props in ["", "<w:sectPr/>"] {
        let list = row("", &(begin.clone() + &t("fig"))) + &row(props, &t("fig")) + &row("", &mark("end"));
        let mut s = open(&(p("a fig") + &list + &p("")));
        select(&mut s, (2, 0), (2, 3));
        assert!(!s.can_mark(), "{props}");
        assert!(matches!(s.mark_entry(&entry("fig")), Err(Error::MarkInList)), "{props}");
        assert_eq!(s.mark_all(&entry("fig"), "fig").unwrap(), 1, "{props}");
        assert_eq!(marked(&s), [("a fig".into(), "XE \"fig\"".into())], "{props}");
    }
}

/// Pages that stand out by being bold do not where all of the row is.
#[test]
fn rows_in_a_bold_style_are_written_once() {
    let mut s = open(&(p("A fig tree") + &p("Last")));
    let mark = IndexMark { path: vec![Term::plain("fig")], ..IndexMark::default() };
    let bold = Paged { bold: true, ..Paged::default() };
    s.mark_entry(&Entry::Index(IndexMark { paged: bold, ..mark })).unwrap();
    s.go(Motion::End, false);
    s.insert_index(&index(None)).unwrap();
    s.go(Motion::ParaUp, false);
    s.go(Motion::LineEnd, false);
    // The caret is at the page, which gives the style its look.
    s.match_named("index 1").unwrap();
    s.freshen().unwrap();
    let done = s.snapshot().clone();
    s.renew().unwrap();
    assert!(std::sync::Arc::ptr_eq(&done, s.snapshot()), "{:?}", text(&s));
}
