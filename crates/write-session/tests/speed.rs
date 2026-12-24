//! How long changes to a long document take. Run with
//! `WRITE_FILE=<file.docx> cargo test --release -p write-session --test speed -- --ignored --nocapture`.
mod util;
use std::{path::Path, time::Instant};
use util::fonts;
use write_doc::{CharChange, PageChange, ParaChange, format::Align, lists::ListKind};
use write_session::{Query, Session, Toggle};

#[test]
#[ignore = "needs a long document"]
fn long_document() {
    let file = std::env::var("WRITE_FILE").expect("WRITE_FILE names a long document");
    let mut s = Session::open(Path::new(&file), fonts()).unwrap();
    println!("{} pages", s.layout().pages.len());
    let mut time = |name: &str, f: &mut dyn FnMut(&mut Session)| {
        let start = Instant::now();
        f(&mut s);
        println!("{name:28} {:8.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    };
    let q = Query { text: "the".into(), ..Query::default() };
    time("styles", &mut |s| drop(s.styles()));
    time("find", &mut |s| println!("{} places", s.find(&q).len()));
    time("replace all", &mut |s| println!("{} places", s.replace_all(&q, "a").unwrap()));
    time("undo", &mut |s| s.undo().unwrap());
    time("select all", &mut |s| s.select_all());
    time("look", &mut |s| drop(s.look()));
    time("bold", &mut |s| s.toggle(Toggle::Bold).unwrap());
    time("undo", &mut |s| s.undo().unwrap());
    time("size", &mut |s| s.format(&CharChange::Size(9.0)).unwrap());
    time("undo", &mut |s| s.undo().unwrap());
    time("justify", &mut |s| s.format_paras(&[ParaChange::Align(Align::Justify)]).unwrap());
    time("list", &mut |s| s.set_list(Some(&ListKind::number(0))).unwrap());
    time("heading", &mut |s| s.use_named("heading 1").unwrap());
    time("undo", &mut |s| s.undo().unwrap());
    // Back to text that is not one long list.
    s.undo().unwrap();
    s.undo().unwrap();
    let mut time = |name: &str, f: &mut dyn FnMut(&mut Session)| {
        let start = Instant::now();
        f(&mut s);
        println!("{name:28} {:8.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    };
    time("go to the start", &mut |s| s.go_to_page(0).unwrap());
    // Something new that only one paragraph uses.
    time("one list", &mut |s| s.set_list(Some(&ListKind::number(0))).unwrap());
    time("one style", &mut |s| s.use_named("Quote").unwrap());
    time("blank page", &mut |s| s.blank_page().unwrap());
    time("margins", &mut |s| s.change_pages(true, &[PageChange::Gutter(20.0)]).unwrap());
    time("number pages", &mut |s| s.number_pages(true, Align::Center).unwrap());
    let middle = s.layout().pages.len() / 2;
    let mut time = |name: &str, f: &mut dyn FnMut(&mut Session)| {
        let start = Instant::now();
        f(&mut s);
        println!("{name:28} {:8.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    };
    time("enter a header", &mut |s| s.enter_margin(middle, false).unwrap());
    for _ in 0..4 {
        time("type in a header", &mut |s| s.input("a").unwrap());
    }
    time("new line in a header", &mut |s| s.enter().unwrap());
    time("leave", &mut |s| drop(s.leave_margin()));
    assert!(s.layout().pages.len() > middle, "the text is still there");
    let mut style = s.styles().iter().find(|c| c.draft.id.is_some()).unwrap().draft.clone();
    style.name = "Changed".into();
    let start = Instant::now();
    s.keep_style(&style, false).unwrap();
    println!("{:28} {:8.1} ms", "change a style", start.elapsed().as_secs_f64() * 1000.0);
}

#[test]
#[ignore = "shows times"]
fn large_tables() {
    use write_doc::{
        Paper,
        format::LineStyle,
        table::{Edge, Line, TableChange},
    };
    use write_session::Unit;
    for (rows, columns) in [(999, 8), (999, 63)] {
        let mut s = Session::blank(Paper::A4, fonts());
        let mut time = |name: &str, f: &mut dyn FnMut(&mut Session)| {
            let start = Instant::now();
            f(&mut s);
            println!("{rows}×{columns} {name:20} {:8.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        };
        time("insert", &mut |s| s.insert_table(columns, rows).unwrap());
        for _ in 0..3 {
            time("type", &mut |s| s.input("a").unwrap());
        }
        time("look", &mut |s| drop(s.table_look()));
        time("select column", &mut |s| s.select_cells(Unit::Column));
        time("shade column", &mut |s| s.change_table(&TableChange::Shade(None)).unwrap());
        time("select table", &mut |s| s.select_cells(Unit::Table));
        time("look", &mut |s| drop(s.table_look()));
        time("marked", &mut |s| drop(s.marked()));
        let line = Line { style: LineStyle::Single, width: 1.0, color: None };
        time("lines", &mut |s| s.change_table(&TableChange::Lines(Edge::All, Some(line))).unwrap());
        time("undo", &mut |s| s.undo().unwrap());
        time("style", &mut |s| s.change_table(&TableChange::Style("Grid Table 4 Accent 1".into())).unwrap());
        time("row below", &mut |s| s.change_table(&TableChange::InsertRows { after: true }).unwrap());
        time("column to the right", &mut |s| s.change_table(&TableChange::InsertColumns { after: true }).unwrap());
        time("delete", &mut |s| s.change_table(&TableChange::DeleteTable).unwrap());
        time("undo", &mut |s| s.undo().unwrap());
    }
}
