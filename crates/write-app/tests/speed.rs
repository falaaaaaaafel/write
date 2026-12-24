//! How long a key takes until the window has drawn what it did, without the graphics card. More about a
//! document of your own:
//! `WRITE_FILE=<file.docx> cargo test --release -p write-app --test speed -- --ignored --nocapture`
use gpui::{TestAppContext, VisualTestContext};
use std::{fmt::Write, path::PathBuf, time::Instant};
use write_app::{act, assets, window::open_window};
use write_doc::{Document, Paper, package::Package};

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
    let pages = shell.read_with(&cx, |s, cx| s.desk().unwrap().read(cx).pages()).unwrap();
    (cx, pages)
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
            let cell = |i| {
                let t = text(n + i, 6);
                format!(
                    "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr><w:p><w:r><w:t>{t}</w:t></w:r></w:p></w:tc>"
                )
            };
            let row = format!("<w:tr>{}{}{}</w:tr>", cell(1), cell(2), cell(3));
            let grid = "<w:gridCol w:w=\"3000\"/>".repeat(3);
            write!(body, "<w:tbl><w:tblPr/><w:tblGrid>{grid}</w:tblGrid>{}</w:tbl>", row.repeat(8)).unwrap();
        }
        let look = ["", "<w:rPr><w:b/></w:rPr>", "<w:rPr><w:i/><w:color w:val=\"C00000\"/></w:rPr>"][n % 3];
        let (a, b) = (text(n, 60 + n % 30), text(n + 1, 30));
        write!(body, "<w:p><w:r><w:t xml:space=\"preserve\">{a} </w:t></w:r><w:r>{look}<w:t>{b}</w:t></w:r></w:p>")
            .unwrap();
    }
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let xml = String::from_utf8(p.get("word/document.xml").unwrap().to_vec()).unwrap();
    let at = xml.find("<w:body>").unwrap() + 8;
    p.set("word/document.xml", format!("{}{body}{}", &xml[..at], &xml[at..]).into_bytes());
    p.write().unwrap()
}

/// What `docs/gelombang-1.md` promises about writing in a long document.
#[gpui::test]
fn a_key_in_two_hundred_pages_takes_less_than_fifty_milliseconds(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join(format!("write-long-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("report.docx"), report()).unwrap();
    let (mut cx, pages) = open(folder.join("report.docx"), folder.join("state").to_str().unwrap(), cx);
    assert!(pages >= 200, "only {pages} pages");
    cx.simulate_keystrokes(&"pagedown ".repeat(pages / 2));
    // The same while a screen reader listens, which gets the text around the caret with every key.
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
        let middle = all[all.len() / 2];
        println!("{pages} pages, {middle:.1} ms, {:.1} ms at worst, listening: {listening}", all[all.len() - 1]);
        assert!(middle < 50.0, "{middle:.1} ms on {pages} pages, listening: {listening}");
    }
    std::fs::remove_dir_all(folder).unwrap();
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
