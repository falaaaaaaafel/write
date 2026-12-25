//! How long a key takes until the window has drawn what it did, without the graphics card. More about a
//! document of your own:
//! `WRITE_FILE=<file.docx> cargo test --release -p write-app --test speed -- --ignored --nocapture`
use gpui::{TestAppContext, VisualTestContext};
use std::{
    fmt::Write,
    path::PathBuf,
    sync::{Mutex, PoisonError},
    time::Instant,
};
use write_app::{act, assets, window::open_window};
use write_doc::{Contents, Document, NoteKind, Paper, Pos, Selection, package::Package};

fn open(file: PathBuf, state: &str, cx: &mut TestAppContext) -> (VisualTestContext, usize) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        assets::load_fonts(cx);
        act::bind_keys(cx);
        cx.set_global(write_app::files::State(std::env::temp_dir().join(state)));
    });
    let window = cx.update(|cx| open_window(Some(file), cx));
    let shell = cx.foreground_executor().block_test(window).unwrap();
    let cx = VisualTestContext::from_window(shell.into(), cx);
    cx.run_until_parked();
    let pages = shell.read_with(&cx, |s, cx| {
        let desk = s.desk().unwrap().read(cx);
        assert!(desk.session().borrow().is_proofread(), "the spelling is not looked at");
        desk.pages()
    });
    let pages = pages.unwrap();
    (cx, pages)
}

/// A row whose cells are `width` wide.
fn row(width: usize, cells: impl Iterator<Item = String>) -> String {
    let cell = |t| {
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/></w:tcPr><w:p><w:r><w:t>{t}</w:t></w:r></w:p></w:tc>"
        )
    };
    format!("<w:tr>{}</w:tr>", cells.map(cell).collect::<String>())
}

/// A long report: chapters with text in several looks, lists, tables, and page numbers below.
fn report() -> Vec<u8> {
    let words = "the slow tide carries sand along a coast that nobody has measured since winter came early";
    let words: Vec<&str> = words.split(' ').collect();
    let mut body = String::new();
    let text = |n: usize, long: usize| {
        (0..long).map(|i| words[(n * 7 + i * (3 + n % 5)) % words.len()]).collect::<Vec<_>>().join(" ")
    };
    for n in 0..1_500 {
        if n % 12 == 0 {
            write!(
                body,
                "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>{}</w:t></w:r></w:p>",
                text(n, 5)
            )
            .unwrap();
        }
        if n % 40 == 7 {
            let row = row(3000, (1..4).map(|i| text(n + i, 6)));
            let grid = "<w:gridCol w:w=\"3000\"/>".repeat(3);
            write!(body, "<w:tbl><w:tblPr/><w:tblGrid>{grid}</w:tblGrid>{}</w:tbl>", row.repeat(8)).unwrap();
        }
        let look = ["", "<w:rPr><w:b/></w:rPr>", "<w:rPr><w:i/><w:color w:val=\"C00000\"/></w:rPr>"][n % 3];
        let (a, b) = (text(n, 60 + n % 30), text(n + 1, 30));
        write!(body, "<w:p><w:r><w:t xml:space=\"preserve\">{a} </w:t></w:r><w:r>{look}<w:t>{b}</w:t></w:r></w:p>")
            .unwrap();
    }
    file(&body)
}

/// The same with a table of contents, and a note in every eighth paragraph.
fn thesis() -> Vec<u8> {
    let mut d = Document::open(&report()).unwrap();
    let paras: Vec<_> = d.snapshot().body().paras().iter().map(|p| (p.id, p.len())).collect();
    let first = Pos { para: paras[0].0, at: 0 };
    let wrote = d.edit(None, |e| {
        for (para, at) in paras.into_iter().filter(|p| p.1 > 200).step_by(8) {
            let inside = e.insert_note(Pos { para, at }, NoteKind::Foot, None)?;
            e.insert_text(inside, "What the coast was like before, and who said so first.", None)?;
        }
        e.insert_contents(first, &Contents::headings(3), true, &mut Vec::new()).map(|p| Some(Selection::caret(p)))
    });
    wrote.unwrap();
    d.save().unwrap()
}

fn file(body: &str) -> Vec<u8> {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let xml = String::from_utf8(p.get("word/document.xml").unwrap().to_vec()).unwrap();
    let at = xml.find("<w:body>").unwrap() + 8;
    p.set("word/document.xml", format!("{}{body}{}", &xml[..at], &xml[at..]).into_bytes());
    p.write().unwrap()
}

/// Opens a document, goes to its middle and types. A key takes less than fifty milliseconds, also while
/// a screen reader listens, which gets the text around the caret with every key.
///
/// The promise is for the program as people get it. Without optimisations a slow computer takes longer,
/// most of it for drawing every letter as a shape, which only happens in tests.
fn keys_are_quick(what: &str, bytes: Vec<u8>, least: usize, cx: &mut TestAppContext) {
    // Another test at the same time would count too.
    static ALONE: Mutex<()> = Mutex::new(());
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = std::env::temp_dir().join(format!("write-{what}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("long.docx"), bytes).unwrap();
    let (mut cx, pages) = open(folder.join("long.docx"), folder.join("state").to_str().unwrap(), cx);
    assert!(pages >= least, "only {pages} pages");
    cx.simulate_keystrokes(&"pagedown ".repeat(pages / 2));
    for listening in [false, true] {
        if listening {
            cx.simulate_accessibility_activation();
            cx.simulate_keystrokes("left");
        }
        let mut all: Vec<f64> = (0..45)
            .map(|i| {
                let t = Instant::now();
                cx.simulate_keystrokes(["a", "b", "space"][i % 3]);
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        all.sort_by(f64::total_cmp);
        // One slow key can be the fault of the computer.
        let (middle, worst) = (all[all.len() / 2], all[all.len() - 1]);
        println!("{what}, {pages} pages: {middle:.1} ms, {worst:.1} ms at worst, listening: {listening}");
        let most = if cfg!(debug_assertions) { 100.0 } else { 50.0 };
        assert!(middle < most, "{middle:.1} ms in a {what} on {pages} pages, listening: {listening}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// What `docs/gelombang-1.md` promises about writing in a long document.
#[gpui::test]
fn a_key_in_two_hundred_pages_takes_less_than_fifty_milliseconds(cx: &mut TestAppContext) {
    keys_are_quick("report", report(), 200, cx);
}

/// The same of `docs/gelombang-2.md`, with all that keeps itself up to date.
#[gpui::test]
fn a_key_in_a_thesis_is_quick_too(cx: &mut TestAppContext) {
    keys_are_quick("thesis", thesis(), 200, cx);
}

#[gpui::test]
fn a_key_in_a_long_table_is_quick_too(cx: &mut TestAppContext) {
    // Without a font to draw with, a test draws every letter as a shape, which takes longer than all the
    // rest. So there are few of them.
    let rows: String = (0..400).map(|n| row(1800, (0..5).map(|_| format!("{n}")))).collect();
    let grid = "<w:gridCol w:w=\"1800\"/>".repeat(5);
    let style = "<w:tblStyle w:val=\"TableGrid\"/>";
    let table = format!("<w:tbl><w:tblPr>{style}</w:tblPr><w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl><w:p/>");
    keys_are_quick("table", file(&table), 8, cx);
}

#[gpui::test]
#[ignore = "needs a long document"]
fn keys_in_a_long_document(cx: &mut TestAppContext) {
    let file = std::env::var_os("WRITE_FILE").expect("WRITE_FILE names a document").into();
    let (mut cx, pages) = open(file, "write-speed", cx);
    println!("{pages} pages");
    let mut time = |what: &str, keys: &[&str], n: usize| {
        let mut all: Vec<f64> = (0..n)
            .map(|i| {
                let t = Instant::now();
                cx.simulate_keystrokes(keys[i % keys.len()]);
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        all.sort_by(f64::total_cmp);
        println!("  {what:<20} middle {:6.1} ms   worst {:6.1} ms", all[n / 2], all[n - 1]);
    };
    time("type", &["a", "b", "space"], 60);
    time("next page", &["pagedown"], 60);
    time("type", &["a", "b", "space"], 60);
    time("enter", &["enter"], 20);
    time("arrows", &["left", "right"], 20);
    time("select all", &["ctrl-a"], 3);
    time("bold everything", &["ctrl-b"], 2);
    time("scroll all selected", &["ctrl-pagedown"], 1);
    time("select by line", &["shift-down"], 40);
    time("undo", &["ctrl-z"], 20);
    time("find panel", &["ctrl-f"], 1);
    time("type to find", &["t", "h", "e"], 3);
    time("next place", &["enter"], 20);
}
