//! Indexes. What they are to say is what Word 365 made of the same marks.
mod util;
use util::*;
use write_doc::{
    Entry, Index, PageChange, Pos, Snapshot,
    code::Code,
    format::{Edges, Formats},
    index::{IndexMark, IndexPlan, Paged, Term},
    refs::{PageAt, Refs},
};

/// The marks and their pages in the document that Word brought up to date.
const MARKS: [(usize, &str); 21] = [
    (1, r#"XE "Apple""#),
    (1, r#"XE "Banana:Yellow""#),
    (1, r#"XE "cherry""#),
    (1, r#"XE "Dog" \t "See Cat""#),
    (1, r#"XE "Egg" \b"#),
    (1, r#"XE "Fig" \i"#),
    (1, r#"XE "10 items""#),
    (1, r#"XE "2 items""#),
    (1, r#"XE "éclair""#),
    (1, r#"XE "Apple""#),
    (2, r#"XE "Apple""#),
    (2, r#"XE "Banana:Green""#),
    (2, r#"XE "Grape" \r GrapeRange"#),
    (2, r#"XE "apple""#),
    (2, r#"XE "Banana""#),
    (2, r#"XE "Kiwi" \f "b""#),
    (2, r#"XE "Melon:Water:Honeydew""#),
    (3, r#"XE "Apple""#),
    (3, r#"XE "Nut" \b \i"#),
    (3, r#"XE "Orange" \t "See also Apple""#),
    (3, r#"XE "Dog""#),
];

fn mark(code: &str) -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = code.replace('"', "&quot;");
    format!("{}<w:r><w:instrText xml:space=\"preserve\"> {code} </w:instrText></w:r>{}", c("begin"), c("end"))
}

/// What an index says about some marks, each in a paragraph with its page. Pages that look like something themselves
/// stand between signs.
fn says(marks: &[(usize, String)], code: &str) -> Vec<String> {
    let body: String = marks.iter().map(|(_, m)| p(&(t("Text") + m))).collect();
    let d = open(&body);
    let ids: Vec<_> = d.snapshot().body().paras().iter().map(|p| p.id).collect();
    let pages = |pos: Pos| {
        let page = marks.get(ids.iter().position(|i| *i == pos.para)?)?.0;
        Some(PageAt { page, number: page as i32, format: "decimal".into(), chapter: "".into() })
    };
    let formats = Formats::new(d.snapshot());
    let plan = IndexPlan::read(&Code::read(code)).unwrap();
    let lines = Refs::new(d.snapshot(), &formats, &pages).index(&plan).unwrap();
    let line = |l: write_doc::index::IndexLine| {
        let part = |(text, look): &(String, write_doc::model::Props)| match (look.has("b"), look.has("i")) {
            (false, false) => text.clone(),
            (b, i) => format!("{}{text}{0}", ["", "/", "*", "*/"][usize::from(b) * 2 + usize::from(i)]),
        };
        format!("{}{}", "> ".repeat(l.level.saturating_sub(1)), l.text.parts().iter().map(part).collect::<String>())
    };
    lines.into_iter().map(line).collect()
}

fn of_word(code: &str) -> Vec<String> {
    let range = |name: &str, inside: &str| {
        format!("<w:bookmarkStart w:id=\"1\" w:name=\"{name}\"/>{inside}<w:bookmarkEnd w:id=\"1\"/>")
    };
    let mut marks: Vec<_> = MARKS.iter().map(|(page, m)| (*page, mark(m))).collect();
    // The range goes from the mark to the next page.
    let grape = MARKS.iter().position(|m| m.1.contains("Grape")).unwrap();
    marks[grape].1 = range("GrapeRange", &t("Grapes")).replace("<w:bookmarkEnd w:id=\"1\"/>", "") + &marks[grape].1;
    marks[grape + 5].1 += "<w:bookmarkEnd w:id=\"1\"/>";
    says(&marks, code)
}

#[test]
fn an_index_says_what_word_makes_of_the_same_marks() {
    let usual = [
        "10 items, 1",
        "2 items, 1",
        "apple, 2",
        "Apple, 1, 2, 3",
        "Banana, 2",
        "> Green, 2",
        "> Yellow, 1",
        "cherry, 1",
        "Dog, 3, See Cat",
        "éclair, 1",
        "Egg, *1*",
        "Fig, /1/",
        "Grape, 2–3",
        "Melon",
        "> Water",
        "> > Honeydew, 2",
        "Nut, */3*/",
        "Orange. See also Apple",
    ];
    assert_eq!(of_word("INDEX"), usual);
    assert_eq!(of_word(r#"INDEX \c "2" \z "1033""#), usual);
    let own_signs = [
        "1",
        "10 items: 1",
        "2",
        "2 items: 1",
        "A",
        "apple: 2",
        "Apple: 1; 2; 3",
        "B",
        "Banana: 2",
        "> Green: 2",
        "> Yellow: 1",
        "C",
        "cherry: 1",
        "D",
        "Dog: 3; See Cat",
        "E",
        "éclair: 1",
        "Egg: *1*",
        "F",
        "Fig: /1/",
        "G",
        "Grape: 2 to 3",
        "M",
        "Melon",
        "> Water",
        "> > Honeydew: 2",
        "N",
        "Nut: */3*/",
        "O",
        "Orange: See also Apple",
    ];
    assert_eq!(of_word(r#"INDEX \e ": " \h "A" \l "; " \g " to " \c "1""#), own_signs);
    assert_eq!(of_word(r#"INDEX \f "b""#), ["Kiwi, 2"]);
    let run_in = [
        "10 items, 1",
        "2 items, 1",
        "apple, 2",
        "Apple, 1, 2, 3",
        "Banana, 2; Green, 2; Yellow, 1",
        "cherry, 1",
        "Dog, 3, See Cat",
        "éclair, 1",
        "Egg, *1*",
        "Fig, /1/",
        "Grape, 2–3",
        "Melon: Water; Honeydew, 2",
        "Nut, */3*/",
        "Orange. See also Apple",
    ];
    assert_eq!(of_word(r"INDEX \r"), run_in);
    let some = ["apple, 2", "Apple, 1, 2, 3", "Banana, 2", "> Green, 2", "> Yellow, 1", "cherry, 1"];
    assert_eq!(of_word(r#"INDEX \p "a-c""#), some);
}

#[test]
fn marks_can_say_more() {
    let m = |code: &str| (1, mark(code));
    // Signs that part nothing, what an entry is sorted by, blanks, and marks without anything.
    let marks = [
        m(r#"XE "ISO\: a standard""#),
        m(r#"XE "St. John;Saint John""#),
        m(r#"XE "Sand : fine ""#),
        m(r#"XE "" "#),
        m("XE"),
        m(r#"XE "a\;b""#),
    ];
    assert_eq!(says(&marks, "INDEX"), ["a;b, 1", "ISO: a standard, 1", "St. John, 1", "Sand", "> fine, 1"]);
    // What stands below others and has no text itself takes its page along.
    assert_eq!(says(&[m(r#"XE "insert:cc: ""#)], "INDEX"), ["insert", "> cc"]);
    // A backslash says that the sign after it is one like any other.
    assert_eq!(says(&[m(r#"XE "Fig""#)], r#"INDEX \e "\t: ""#), ["Figt: 1"]);
    // The same page only once, in the look of any of its marks. A reference is there each time.
    let marks = [m(r#"XE "frame" \b"#), m(r#"XE "frame""#), m(r#"XE "a" \t "See b""#), m(r#"XE "a" \t "See b""#)];
    assert_eq!(says(&marks, r#"INDEX \e "	""#), ["a\tSee b, See b", "frame\t*1*"]);
    // A part of the text of a mark can look like something.
    let slanted = mark(r#"XE "A@, a novel""#).replace(
        "A@",
        "</w:instrText></w:r><w:r><w:rPr><w:i/></w:rPr><w:instrText>Emma</w:instrText></w:r><w:r><w:instrText>",
    );
    assert_eq!(says(&[(3, slanted)], "INDEX"), ["/Emma/, a novel, 3"]);
}

#[test]
fn a_page_beside_a_range_is_there_once() {
    let around = "<w:bookmarkStart w:id=\"1\" w:name=\"Both\"/>";
    let marks = [
        (1, mark("XE \"fig\"") + around),
        (1, mark("XE \"fig\" \\r Both")),
        (1, mark("XE \"fig\" \\b")),
        (2, "<w:bookmarkEnd w:id=\"1\"/>".to_string()),
        (2, mark("XE \"fig\"")),
    ];
    assert_eq!(says(&marks, "INDEX"), ["fig, *1*, 1–2, 2"]);
}

#[test]
fn the_code_of_an_index_says_what_it_was_read_from() {
    let codes = [
        "INDEX",
        r#"INDEX \c "2" \z "1033""#,
        r#"INDEX \e ": " \g " to " \h "A" \l "; " \c "1""#,
        r#"INDEX \f "b" \r"#,
        r#"INDEX \b Part \p "a-c" \s chapter"#,
    ];
    for code in codes {
        let plan = IndexPlan::read(&Code::read(code)).unwrap();
        assert_eq!(IndexPlan::read(&Code::read(&plan.code())).unwrap(), plan, "{code} became {}", plan.code());
    }
    assert_eq!(IndexPlan::read(&Code::read("TOC")), None);
}

/// An index with some rows, as Word writes it: the field begins in a paragraph of its own and ends in another one.
fn index(code: &str, rows: &str) -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = code.replace('"', "&quot;");
    let code = format!("<w:r><w:instrText xml:space=\"preserve\"> {code} </w:instrText></w:r>");
    p(&(c("begin") + &code + &c("separate"))) + rows + &p(&c("end"))
}

/// The end of a section with so many columns.
fn section(columns: usize) -> String {
    let start = if columns > 1 { "<w:type w:val=\"continuous\"/>" } else { "" };
    format!(
        "<w:p><w:pPr><w:sectPr>{start}<w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" \
         w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>\
         <w:cols w:num=\"{columns}\" w:space=\"720\"/></w:sectPr></w:pPr></w:p>"
    )
}

/// A row as Word writes it, with the place of its stop for the pages.
fn row(level: usize, stop: usize, runs: &str) -> String {
    format!(
        "<w:p><w:pPr><w:pStyle w:val=\"Index{level}\"/><w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"{stop}\"/>\
         </w:tabs><w:rPr><w:noProof/></w:rPr></w:pPr>{runs}</w:p>"
    )
}

fn said(text: &str, look: &str) -> String {
    let blanks = if text.trim() == text { "" } else { " xml:space=\"preserve\"" };
    format!("<w:r><w:rPr>{look}<w:noProof/></w:rPr><w:t{blanks}>{text}</w:t></w:r>")
}

/// The text of the body, a line for each paragraph.
fn lines(d: &write_doc::Document) -> Vec<String> {
    d.snapshot().body().paras().iter().map(|p| p.plain().replace('\t', "→")).collect()
}

#[test]
fn a_new_index_is_written_as_word_does() {
    let marks = p(&(t("One") + &mark(r#"XE "Egg" \b"#)))
        + &p(&(t("Two") + &mark(r#"XE "Banana:Green""#) + &mark(r#"XE "Apple" \t "See Egg""#)));
    let mut d = open(&(marks + &section(1) + &index(r#"INDEX \c "2""#, &section(2)) + &p(&t("Last"))));
    freshen(&mut d);
    let xml = part(&d, "word/document.xml");
    let rows = [
        row(1, 4310, &said("Apple. See Egg", "")),
        row(1, 4310, &said("Banana", "")),
        row(2, 4310, &said("Green, 2", "")),
        row(1, 4310, &(said("Egg, ", "") + &said("1", "<w:b/><w:bCs/>"))),
    ];
    assert!(xml.contains(&(rows.concat() + &section(2))), "{xml}");
    let styles = part(&d, "word/styles.xml");
    let (left, hang) = ("w:left=\"440\"", "w:hanging=\"220\"");
    let second = &styles[styles.find("\"Index2\"").unwrap()..];
    assert!(second[..second.find("</w:style>").unwrap()].contains(&format!("<w:ind {left} {hang}/>")), "{second}");
}

/// The text of a document with an index of its own columns, and with the marks before that.
fn with_columns(marks: &[&str], code: &str, rows: &[(usize, &str)]) -> write_doc::Document {
    let marks: String = marks.iter().map(|m| p(&(t("Text") + &mark(m)))).collect();
    let rows: String = rows.iter().map(|(level, text)| row(*level, 4310, &said(text, ""))).collect();
    open(&(marks + &section(1) + &index(code, &(rows + &section(2))) + &p(&t("Last"))))
}

#[test]
fn only_the_rows_that_say_something_else_are_written_anew() {
    let marks = [r#"XE "Apple""#, r#"XE "Fig""#, r#"XE "Nut""#];
    let mut d = with_columns(&marks, r#"INDEX \c "2""#, &[(1, "Apple, 1"), (1, "Date, 7"), (1, "Nut, 3")]);
    let ids = |d: &write_doc::Document| d.snapshot().body().paras().iter().map(|p| p.id).collect::<Vec<_>>();
    let was = ids(&d);
    freshen(&mut d);
    assert_eq!(lines(&d)[4..], ["", "Apple, 1", "Fig, 2", "Nut, 3", "", "", "Last"]);
    let now = ids(&d);
    assert_eq!((now[..6] == was[..6], now[6] == was[6], now[7..] == was[7..]), (true, false, true));
    // The same rows once more change nothing.
    assert_eq!(freshen(&mut d), []);
    // Letters above the entries stay with what comes after them.
    let mut d = with_columns(&marks, r#"INDEX \h "A" \c "2""#, &[]);
    freshen(&mut d);
    assert_eq!(lines(&d)[5..11], ["A", "Apple, 1", "F", "Fig, 2", "N", "Nut, 3"]);
    let xml = part(&d, "word/document.xml");
    assert!(xml.contains("<w:pStyle w:val=\"IndexHeading\"/><w:keepNext/><w:tabs>"), "{xml}");
}

#[test]
fn an_index_without_marks_says_so() {
    let nothing = "No index entries found.";
    // The last mark went.
    let mut d = with_columns(&[r#"XE "Apple:red""#], "INDEX", &[]);
    freshen(&mut d);
    assert_eq!(lines(&d), ["Text", "", "", "Apple", "red, 1", "", "", "Last"]);
    remove(&mut d, 0);
    freshen(&mut d);
    assert_eq!(lines(&d), ["", nothing, "", "", "Last"]);
    assert_eq!(freshen(&mut d), []);
    // Another program did not keep the marks.
    let rows = [(1, "Apple, 1"), (1, "Fig, 2")];
    let mut d = with_columns(&[], "INDEX", &rows);
    freshen(&mut d);
    assert_eq!(lines(&d), ["", "", "Apple, 1", "Fig, 2", "", "", "Last"]);
    // Entries come back in the place that they had.
    let body = p(&(t("One") + &mark(r#"XE "Fig""#))) + &section(1) + &p(&field("INDEX", nothing));
    let mut d = open(&(body + &p(&t("Last"))));
    freshen(&mut d);
    assert_eq!(lines(&d), ["One", "", "", "Fig, 1", "", "Last"]);
    let xml = part(&d, "word/document.xml");
    let row = row(1, 9350, &said("Fig, 1", ""));
    assert!(xml.contains(&(row + "<w:p><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>")), "{xml}");
}

#[test]
fn the_pages_stay_at_the_right_side_of_their_column() {
    let marks = [r#"XE "Apple""#, r#"XE "Fig""#];
    let mut d = with_columns(&marks, r#"INDEX \c "2""#, &[(1, "Apple, 1"), (1, "Fig, 2")]);
    let paras = d.snapshot().body().paras();
    let (rows, end) = ([paras[4].id, paras[5].id], paras[6].id);
    let mut change = |to: PageChange| {
        d.edit(None, |e| e.change_page(end, &[to]).map(|()| None)).unwrap();
        let stop = |id| d.snapshot().body().para(id).unwrap().props.el("tabs").unwrap().els().next().unwrap().clone();
        rows.map(|id| stop(id).attr("w:pos").unwrap().parse::<u32>().unwrap())
    };
    let wide = Edges { top: 72.0, right: 36.0, bottom: 72.0, left: 72.0 };
    assert_eq!(change(PageChange::Margins(wide)), [4670; 2]);
    assert_eq!(change(PageChange::Columns(write_doc::Columns::even(3, 36.0))), [2870; 2]);
}

#[test]
fn an_index_that_holds_more_than_its_rows_stays_as_it_is() {
    let marks = p(&(t("One") + &mark(r#"XE "Fig""#)));
    let rows = [row(1, 4310, &said("Apple, 1", "")), row(1, 4310, &said("Nut, 1", ""))];
    let same = |body: String| {
        let mut d = open(&body);
        let was = lines(&d);
        freshen(&mut d);
        assert_eq!(lines(&d), was);
    };
    same(marks.clone() + &index("INDEX", &(rows[0].clone() + &section(2) + &rows[1])));
    same(marks.clone() + &index("INDEX", &rows.concat()).replacen("\"begin\"", "\"begin\" w:fldLock=\"1\"", 1));
    // It is about the marks in another document too.
    same(marks.clone() + &p(&mark("RD other.docx")) + &index("INDEX", &rows.concat()));
    same(marks + &index(r"INDEX \b Missing", &rows.concat()));
}

#[test]
fn an_index_of_another_program_gets_the_form_of_word_once_it_changes() {
    // The rows begin in the paragraph of the field and end in the last one, with nothing that says what they are.
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = "<w:r><w:instrText> INDEX </w:instrText></w:r>";
    let rows = |last: &str| {
        let first = c("begin") + code + &c("separate") + &t("Apple, 1");
        p(&first) + &p(&(t(last) + &c("end")))
    };
    let marks = p(&(t("One") + &mark(r#"XE "Apple""#))) + &p(&(t("Two") + &mark(r#"XE "Fig""#)));
    let mut d = open(&(marks.clone() + &rows("Fig, 2")));
    assert_eq!(freshen(&mut d), []);
    let mut d = open(&(marks + &rows("Fig, 7")));
    freshen(&mut d);
    assert_eq!(lines(&d), ["One", "Two", "", "Apple, 1", "Fig, 2", ""]);
}

/// Puts an index at a place in the text and gives it its rows.
fn put(d: &mut write_doc::Document, at: Pos, columns: Option<usize>) {
    let x = Index { plan: IndexPlan { columns, ..IndexPlan::default() }, leader: Some('.') };
    d.edit(None, |e| e.insert_index(at, &x, &mut Vec::new()).map(|_| None)).unwrap();
    freshen(d);
}

/// The field of the index.
fn field_of_index(s: &Snapshot) -> write_doc::field::Field<Pos> {
    s.body().fields().into_iter().find(|f| f.name() == "INDEX").unwrap()
}

#[test]
fn a_tab_before_the_pages_is_written_as_word_does() {
    let code = "<w:instrText xml:space=\"preserve\"> INDEX \\e \"</w:instrText><w:tab/><w:instrText xml:space=\"preserve\">\" \\";
    let plan = |heading: Option<&str>| IndexPlan {
        before_page: Some("\t".into()),
        heading: heading.map(String::from),
        columns: Some(1),
        ..IndexPlan::default()
    };
    let mut d = open(&(p(&(t("Text") + &mark("XE \"fig\""))) + "<w:p/>"));
    let at = at(&d, 1, 0);
    d.edit(None, |e| e.insert_index(at, &Index { plan: plan(None), leader: None }, &mut vec![]).map(|_| None)).unwrap();
    freshen(&mut d);
    let one_run = |d: &write_doc::Document| part(d, "word/document.xml").replace("</w:r><w:r>", "");
    assert!(one_run(&d).contains(&format!("{code}c")), "{}", one_run(&d));
    // It is still one after the file was read again, and after the index changed.
    let mut d = write_doc::Document::open(&d.save().unwrap()).unwrap();
    let was = field_of_index(d.snapshot());
    assert_eq!(IndexPlan::read(&was.parts()), Some(plan(None)));
    let new = Index { plan: plan(Some("A")), leader: None };
    d.edit(None, |e| e.change_index(&was, &new, &mut vec![]).map(|_| None)).unwrap();
    freshen(&mut d);
    assert!(one_run(&d).contains(&format!("{code}h")), "{}", one_run(&d));
    assert_eq!(IndexPlan::read(&field_of_index(d.snapshot()).parts()), Some(plan(Some("A"))));
}

#[test]
fn an_index_goes_between_paragraphs_with_columns_of_its_own() {
    let body = p(&(t("One") + &mark(r#"XE "Fig""#))) + &p(&t("Two"));
    let mut d = open(&(body.clone() + &p("")));
    let end = at(&d, 2, 0);
    put(&mut d, end, None);
    assert_eq!(lines(&d), ["One", "Two", "", "Fig, 1", ""]);
    // With columns the text before and after it stays in one.
    let mut d = open(&(body + &p("")));
    let within = at(&d, 1, 1);
    put(&mut d, within, Some(3));
    assert_eq!(lines(&d), ["One", "T", "", "Fig, 1", "", "", "wo", ""]);
    let xml = part(&d, "word/document.xml");
    let sections: Vec<&str> =
        xml.split("<w:sectPr").skip(1).map(|s| &s[..s.find("</w:sectPr>").unwrap_or(0)]).collect();
    let three = |s: &&str| s.contains("w:num=\"3\"");
    assert_eq!(sections.iter().map(three).collect::<Vec<_>>(), [false, true, false], "{xml}");
    assert!(sections[1..].iter().all(|s| s.contains("<w:type w:val=\"continuous\"/>")), "{xml}");
    assert!(xml.contains("w:pos=\"2630\""), "{xml}");
    // In a cell there are no columns.
    let cell =
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol/></w:tblGrid><w:tr><w:tc><w:tcPr/><w:p/></w:tc></w:tr></w:tbl><w:p/>";
    let mut d = open(cell);
    let inside = at(&d, 0, 0);
    put(&mut d, inside, Some(2));
    assert!(!part(&d, "word/document.xml").contains("w:num=\"2\""));
}

#[test]
fn an_index_goes_with_its_sections() {
    let body = p(&(t("One") + &mark(r#"XE "Fig""#))) + &p(&t("Two"));
    let mut d = open(&(body.clone() + &p("")));
    let was = part(&d, "word/document.xml");
    let end = at(&d, 2, 0);
    put(&mut d, end, Some(2));
    let f = field_of_index(d.snapshot());
    d.edit(None, |e| e.remove_contents(&f).map(|_| None)).unwrap();
    assert_eq!(lines(&d), ["One", "Two", ""]);
    let now = part(&d, "word/document.xml");
    assert_eq!(now.replace("<w:sectPr/>", ""), was.replace("<w:p></w:p>", "<w:p/>"));
    // Other columns, and none.
    let mut d = open(&(body + &p("")));
    let end = at(&d, 2, 0);
    put(&mut d, end, Some(2));
    let change = |d: &mut write_doc::Document, columns: Option<usize>| {
        let f = field_of_index(d.snapshot());
        let formats = Formats::new(d.snapshot());
        let mut x = d.snapshot().index_of(&formats, &f).unwrap();
        x.plan.columns = columns;
        d.edit(None, |e| e.change_index(&f, &x, &mut Vec::new()).map(|_| None)).unwrap();
        freshen(d);
    };
    change(&mut d, Some(4));
    assert!(part(&d, "word/document.xml").contains("w:num=\"4\""));
    assert_eq!(lines(&d), ["One", "Two", "", "Fig, 1", "", ""]);
    change(&mut d, None);
    assert_eq!(lines(&d), ["One", "Two", "", "Fig, 1", ""]);
    assert_eq!(part(&d, "word/document.xml").matches("<w:sectPr").count(), 1);
    change(&mut d, Some(2));
    assert_eq!(lines(&d), ["One", "Two", "", "Fig, 1", "", ""]);
}

#[test]
fn an_index_in_one_column_is_so_in_a_text_with_two() {
    let end = section(2).replace("<w:p><w:pPr>", "").replace("</w:pPr></w:p>", "");
    let mut d = open(&(p(&(t("One") + &mark(r#"XE "Fig""#))) + &p(&t("Two")) + &p("") + &end));
    let columns = |d: &write_doc::Document| -> Vec<usize> {
        let xml = part(d, "word/document.xml");
        let count = |s: &str| s.split_once("w:num=\"").map_or(1, |(_, n)| n[..1].parse().unwrap());
        xml.split("<w:sectPr").skip(1).map(|s| count(s.split_once("</w:sectPr>").unwrap().0)).collect()
    };
    let place = at(&d, 2, 0);
    put(&mut d, place, Some(1));
    assert_eq!((columns(&d), lines(&d)[3..].to_vec()), (vec![2, 1, 2], ["Fig, 1", "", ""].map(String::from).into()));
    let change = |d: &mut write_doc::Document, columns: Option<usize>| {
        let f = field_of_index(d.snapshot());
        let x = Index { plan: IndexPlan { columns, ..IndexPlan::default() }, leader: None };
        d.edit(None, |e| e.change_index(&f, &x, &mut Vec::new()).map(|_| None)).unwrap();
        freshen(d);
    };
    // Without a number it is in as many as the text.
    change(&mut d, None);
    assert_eq!(columns(&d), [2]);
    change(&mut d, Some(1));
    assert_eq!(columns(&d), [2, 1, 2]);
    let f = field_of_index(d.snapshot());
    d.edit(None, |e| e.remove_contents(&f).map(|_| None)).unwrap();
    assert_eq!((columns(&d), lines(&d)), (vec![2], ["One", "Two", ""].map(String::from).into()));
}

#[test]
fn a_mark_is_written_as_word_does_and_can_change() {
    let mut d = open(&(p(&t("A fig tree")) + &p(&field("INDEX", ""))));
    let mark = IndexMark {
        path: ["Trees: all", "Fig; \"ripe\""].map(Term::plain).into(),
        paged: Paged { bold: true, ..Paged::default() },
        ..IndexMark::default()
    };
    let place = at(&d, 0, 5);
    d.edit(None, |e| e.put_mark(place, &mark.code()).map(|_| None)).unwrap();
    let xml = part(&d, "word/document.xml");
    let code = r#"<w:instrText xml:space="preserve"> XE "Trees\: all:Fig\; \"ripe\"" \b </w:instrText>"#;
    assert!(xml.contains(code), "{xml}");
    freshen(&mut d);
    assert_eq!(lines(&d), ["A fig tree", "", "Trees: all", "Fig; \"ripe\", 1", ""]);
    let formats = Formats::new(d.snapshot());
    let (f, read) = d.snapshot().entries(&formats).pop().unwrap();
    assert_eq!(read, Entry::Index(mark.clone()));
    let see = IndexMark {
        path: mark.path[..1].into(),
        see: Some(write_doc::rich::Rich::plain("See Plants")),
        ..IndexMark::default()
    };
    d.edit(None, |e| e.change_mark(&f, &see.code()).map(|_| None)).unwrap();
    freshen(&mut d);
    assert_eq!(lines(&d), ["A fig tree", "", "Trees: all. See Plants", ""]);
    let f = d.snapshot().entries(&formats).pop().unwrap().0;
    d.edit(None, |e| e.take_mark(&f).map(|()| None)).unwrap();
    freshen(&mut d);
    assert_eq!(lines(&d), ["A fig tree", "No index entries found.", ""]);
}
