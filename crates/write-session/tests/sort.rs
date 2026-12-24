//! Putting paragraphs and the rows of tables in order.
use write_session::{Error, Session, Sort, SortAs, SortKey};

mod util;
use util::*;

fn texts(s: &Session) -> Vec<String> {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

fn paras(list: &[&str]) -> String {
    list.iter().map(|t| p(t)).collect()
}

fn by(kind: SortAs) -> Sort {
    Sort { keys: vec![SortKey { column: None, kind, down: false }], ..Sort::default() }
}

fn sorted(list: &[&str], how: &Sort) -> Vec<String> {
    let mut s = open(&paras(list));
    s.select_all();
    s.sort(how).unwrap();
    texts(&s)
}

#[test]
fn words_go_as_in_a_dictionary() {
    let list = ["zebra", "Éclair", "apple", "10", "eagle", "Apple pie", "2", "", "“cat”", "ecru"];
    let up = ["", "“cat”", "10", "2", "apple", "Apple pie", "eagle", "Éclair", "ecru", "zebra"];
    assert_eq!(sorted(&list, &by(SortAs::Text)), up);
    let mut down = by(SortAs::Text);
    down.keys[0].down = true;
    assert_eq!(sorted(&list, &down), up.iter().rev().map(|t| t.to_string()).collect::<Vec<_>>());
    // What is the same stays in the order that it had, either way.
    let same = ["b", "A", "a", "A"];
    assert_eq!(sorted(&same, &by(SortAs::Text)), ["A", "a", "A", "b"]);
    assert_eq!(sorted(&same, &down), ["b", "A", "a", "A"]);
    let exact = Sort { exact_case: true, ..by(SortAs::Text) };
    assert_eq!(sorted(&same, &exact), ["a", "A", "A", "b"]);
}

#[test]
fn words_go_as_their_language_has_it() {
    let word =
        |lang: &str, t: &str| format!("<w:p><w:r><w:rPr><w:lang w:val=\"{lang}\"/></w:rPr><w:t>{t}</w:t></w:r></w:p>");
    for (lang, want) in [("sv-SE", ["zon", "ärta"]), ("de-DE", ["ärta", "zon"])] {
        let mut s = open(&(word(lang, "zon") + &word(lang, "ärta")));
        s.select_all();
        s.sort(&by(SortAs::Text)).unwrap();
        assert_eq!(texts(&s), want, "{lang}");
    }
}

#[test]
fn numbers_go_by_what_they_are_worth() {
    let list = ["$1,200.50", "12 apples", "-3", "none", "0.5", "(7)", "1,200"];
    let up = ["none", "(7)", "-3", "0.5", "12 apples", "1,200", "$1,200.50"];
    assert_eq!(sorted(&list, &by(SortAs::Number)), up);
    // Indonesian and most of Europe have it the other way round.
    let word = |t: &str| format!("<w:p><w:r><w:rPr><w:lang w:val=\"id-ID\"/></w:rPr><w:t>{t}</w:t></w:r></w:p>");
    let mut s = open(&["Rp1.200", "1,5", "Rp 12.000.000,25", "13"].map(word).concat());
    s.select_all();
    s.sort(&by(SortAs::Number)).unwrap();
    assert_eq!(texts(&s), ["1,5", "13", "Rp1.200", "Rp 12.000.000,25"]);
}

#[test]
fn days_go_as_they_came() {
    let list = [
        "3/4/2021",
        "17 Agustus 1945",
        "April 1, 2021",
        "2021-03-05",
        "Des 2020",
        "no day",
        "12/31/99",
        "3/4/2021 9:30",
    ];
    let got = sorted(&list, &by(SortAs::Date));
    assert_eq!(
        got,
        [
            "no day",
            "17 Agustus 1945",
            "12/31/99",
            "Des 2020",
            "3/4/2021",
            "3/4/2021 9:30",
            "2021-03-05",
            "April 1, 2021"
        ]
    );
    let word = |t: &str| format!("<w:p><w:r><w:rPr><w:lang w:val=\"id-ID\"/></w:rPr><w:t>{t}</w:t></w:r></w:p>");
    let mut s = open(&["3/4/2021", "31/12/20", "1 Maret 2021", "5 Mei 2021"].map(word).concat());
    s.select_all();
    s.sort(&by(SortAs::Date)).unwrap();
    assert_eq!(texts(&s), ["31/12/20", "1 Maret 2021", "3/4/2021", "5 Mei 2021"]);
}

#[test]
fn paragraphs_with_several_columns() {
    let line = |cells: &[&str]| {
        format!(
            "<w:p><w:r>{}</w:r></w:p>",
            cells.iter().map(|c| format!("<w:t>{c}</w:t>")).collect::<Vec<_>>().join("<w:tab/>")
        )
    };
    let body = line(&["Name", "Town"])
        + &line(&["Budi", "Solo"])
        + &line(&["Ana", "Solo"])
        + &line(&["Citra", "Biak"])
        + &line(&["Dewi"]);
    let mut s = open(&body);
    s.select_all();
    let about = s.sortable('\t').unwrap();
    assert_eq!((about.table, about.count, about.names.clone()), (false, 5, vec!["Name".to_string(), "Town".into()]));
    let key = |column, down| SortKey { column: Some(column), kind: SortAs::Text, down };
    let how = Sort { keys: vec![key(1, true), key(0, false)], header: true, ..Sort::default() };
    let shown: Vec<String> = s.in_order(&how).unwrap().iter().map(|c| c.join("\t")).collect();
    s.sort(&how).unwrap();
    assert_eq!(texts(&s), ["Name\tTown", "Ana\tSolo", "Budi\tSolo", "Citra\tBiak", "Dewi"]);
    assert_eq!(texts(&s), shown);
    s.undo().unwrap();
    assert_eq!((texts(&s)[1].as_str(), s.can_undo()), ("Budi\tSolo", false));
    // Another sign can stand between the columns.
    let mut s = open(&paras(&["b, 2", "a, 3", "c, 1"]));
    s.select_all();
    s.sort(&Sort {
        keys: vec![SortKey { column: Some(1), kind: SortAs::Number, down: false }],
        between: ',',
        ..Sort::default()
    })
    .unwrap();
    assert_eq!(texts(&s), ["c, 1", "b, 2", "a, 3"]);
}

#[test]
fn what_a_column_has() {
    use SortAs::*;
    let cases: [(&[&str], SortAs); 9] = [
        (&["Name", "Budi", "Ana"], Text),
        (&["Price", "12", "1,200.50", "-3"], Number),
        (&["Price", "$12", "", "$9"], Number),
        (&["Weight", "12 kg", "9 kg"], Number),
        (&["Room", "12 apples", "9 pears"], Text),
        (&["Day", "3/4/2021", "17 Aug 1945"], Date),
        (&["Day", "2021-04-03", "2020-12-01"], Date),
        (&["Year", "2021", "1945"], Number),
        (&["Nothing", "", ""], Text),
    ];
    for (list, kind) in cases {
        let mut s = open(&paras(list));
        s.select_all();
        assert_eq!(s.sortable('\t').unwrap().kinds, [kind], "{list:?}");
    }
}

#[test]
fn what_a_caret_sorts() {
    // The paragraphs around it, as far as they go without an empty one, a heading or a table between.
    let head = "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>z</w:t></w:r></w:p>";
    let mut s = open(&format!("{head}{}", paras(&["c", "b", "a", "", "d", "c"])));
    select(&mut s, (2, 1), (2, 1));
    assert_eq!(s.sortable('\t').unwrap().count, 3);
    s.sort(&by(SortAs::Text)).unwrap();
    assert_eq!(texts(&s), ["z", "a", "b", "c", "", "d", "c"]);
    // The caret stays where it was in the text.
    let head = s.selection().head;
    assert_eq!((s.snapshot().para(head.para).unwrap().plain().as_str(), head.at), ("b", 1));
    // One paragraph has no order.
    let mut s = open(&paras(&["one", "", "two"]));
    assert!(matches!(s.sortable('\t'), Err(Error::NothingToSort)));
    s.sort(&by(SortAs::Text)).unwrap();
    assert!(!s.can_undo());
}

#[test]
fn what_belongs_to_an_item_goes_along() {
    let mut s = open(&paras(&["pear", "small", "green", "apple", "red"]));
    s.select_all();
    s.set_list(Some(&write_doc::lists::ListKind::bullet(0))).unwrap();
    for (a, z) in [(1, 2), (4, 4)] {
        select(&mut s, (a, 0), (z, 3));
        s.format_paras(&[write_doc::ParaChange::Deeper(true)]).unwrap();
    }
    s.select_all();
    s.sort(&by(SortAs::Text)).unwrap();
    assert_eq!(texts(&s), ["apple", "red", "pear", "small", "green"]);
}

#[test]
fn the_end_of_a_section_stays_in_its_place() {
    let end =
        "<w:p><w:pPr><w:sectPr><w:pgSz w:w=\"5000\" w:h=\"5000\"/></w:sectPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p>";
    let mut s = open(&format!("{}{end}{}", paras(&["c", "b"]), p("d")));
    select(&mut s, (0, 0), (2, 1));
    s.sort(&by(SortAs::Text)).unwrap();
    assert_eq!(texts(&s), ["a", "b", "c", "d"]);
    let paras = s.snapshot().body().paras().iter().map(|p| p.props.has("sectPr")).collect::<Vec<_>>();
    assert_eq!(paras, [false, false, true, false]);
}

const ROW: &str = "<w:tr>";

fn table(rows: &[&[&str]]) -> String {
    let cell = |t: &&str| format!("<w:tc><w:tcPr/>{}</w:tc>", p(t));
    let row = |r: &&[&str]| format!("{ROW}{}</w:tr>", r.iter().map(cell).collect::<String>());
    let grid = "<w:gridCol w:w=\"2000\"/>".repeat(rows[0].len());
    format!("<w:tbl><w:tblPr/><w:tblGrid>{grid}</w:tblGrid>{}</w:tbl>", rows.iter().map(row).collect::<String>())
}

#[test]
fn rows_go_as_one() {
    let rows: [&[&str]; 4] = [&["Fruit", "Price"], &["pear", "20"], &["apple", "9"], &["fig", "100"]];
    let mut s = open(&(table(&rows) + &p("after")));
    select(&mut s, (3, 0), (3, 0));
    let about = s.sortable('\t').unwrap();
    assert_eq!((about.table, about.count, about.names.clone()), (true, 4, vec!["Fruit".to_string(), "Price".into()]));
    let how = |column, kind, down, header| Sort {
        keys: vec![SortKey { column: Some(column), kind, down }],
        header,
        ..Sort::default()
    };
    s.sort(&how(1, SortAs::Number, true, true)).unwrap();
    assert_eq!(texts(&s), ["Fruit", "Price", "fig", "100", "pear", "20", "apple", "9", "after"]);
    s.undo().unwrap();
    // A word that is selected in a cell says no more than a caret there.
    select(&mut s, (4, 0), (4, 5));
    assert!(s.sortable('\t').unwrap().table);
    // Only the selected rows.
    select(&mut s, (4, 0), (7, 1));
    assert_eq!(s.sortable('\t').unwrap().count, 2);
    s.sort(&how(0, SortAs::Text, true, false)).unwrap();
    assert_eq!(texts(&s), ["Fruit", "Price", "pear", "20", "fig", "100", "apple", "9", "after"]);
    // Rows that come back on every page stay on top without a word.
    s.undo().unwrap();
    let mut s = open(&(table(&rows).replacen(ROW, "<w:tr><w:trPr><w:tblHeader/></w:trPr>", 1) + &p("")));
    select(&mut s, (0, 0), (0, 0));
    let about = s.sortable('\t').unwrap();
    assert_eq!((about.header, about.fixed, about.names[0].as_str()), (true, true, "Fruit"));
    for header in [false, true] {
        s.sort(&how(0, SortAs::Text, header, header)).unwrap();
        assert_eq!(
            texts(&s)[..4],
            ["Fruit", "Price", if header { "pear" } else { "apple" }, ["9", "20"][header as usize]]
        );
    }
}

#[test]
fn paragraphs_in_a_cell_stay_there() {
    let rows = table(&[&["b", "1"], &["a", "2"]]).replacen(&p("1"), &(p("z") + &p("y")), 1);
    let mut s = open(&(rows + &p("")));
    select(&mut s, (1, 0), (2, 1));
    s.sort(&by(SortAs::Text)).unwrap();
    assert_eq!(texts(&s), ["b", "y", "z", "a", "2", ""]);
}

#[test]
fn cells_that_were_merged_over_rows_are_in_the_way() {
    let merged = table(&[&["a", "1"], &["", "2"]])
        .replacen("<w:tcPr/>", "<w:tcPr><w:vMerge w:val=\"restart\"/></w:tcPr>", 1)
        .replacen(&format!("{ROW}<w:tc><w:tcPr/>"), &format!("{ROW}<w:tc><w:tcPr><w:vMerge/></w:tcPr>"), 1);
    let mut s = open(&(merged + &p("")));
    select(&mut s, (0, 0), (0, 0));
    assert!(matches!(s.sort(&by(SortAs::Text)), Err(Error::Merged)));
    assert!(!s.can_undo());
}

#[test]
fn what_was_put_in_order_stays_selected() {
    let mut down = by(SortAs::Text);
    down.keys[0].down = true;
    // The end of the last paragraph may be a part of it or not.
    for to in [(2, 1), (3, 0)] {
        let mut s = open(&paras(&["c", "b", "a", "z"]));
        select(&mut s, (0, 0), to);
        s.sort(&by(SortAs::Text)).unwrap();
        assert_eq!(texts(&s), ["a", "b", "c", "z"], "{to:?}");
        s.sort(&down).unwrap();
        assert_eq!(texts(&s), ["c", "b", "a", "z"], "{to:?}");
        s.undo().unwrap();
        s.undo().unwrap();
        assert_eq!(texts(&s), ["c", "b", "a", "z"]);
    }
    // The same for rows.
    let row = |t: &str| format!("<w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr>", p(t), p("x"));
    let grid = "<w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>";
    let table = format!("<w:tbl><w:tblPr/>{grid}{}</w:tbl>{}", ["c", "b", "a", "z"].map(row).concat(), p("end"));
    let mut s = open(&table);
    select(&mut s, (0, 0), (5, 0));
    s.sort(&by(SortAs::Text)).unwrap();
    s.sort(&down).unwrap();
    let first: Vec<String> = texts(&s).into_iter().step_by(2).collect();
    assert_eq!(first, ["c", "b", "a", "z", "end"]);
    // With only a caret nothing gets selected.
    let mut s = open(&paras(&["b", "a"]));
    select(&mut s, (0, 1), (0, 1));
    s.sort(&by(SortAs::Text)).unwrap();
    assert!(s.selection().is_caret() && !s.any_selected());
}
