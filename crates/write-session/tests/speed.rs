//! How long changes to a long document take. Run with
//! `WRITE_FILE=<file.docx> cargo test --release -p write-session --test speed -- --ignored --nocapture`.
mod util;
use std::{path::Path, time::Instant};
use util::fonts;
use write_doc::{CharChange, ParaChange, format::Align, lists::ListKind};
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
    let mut style = s.styles().iter().find(|c| c.draft.id.is_some()).unwrap().draft.clone();
    style.name = "Changed".into();
    let start = Instant::now();
    s.keep_style(&style, false).unwrap();
    println!("{:28} {:8.1} ms", "change a style", start.elapsed().as_secs_f64() * 1000.0);
}
