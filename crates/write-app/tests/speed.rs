//! Measures how long a key takes until the window has drawn what it did, without the graphics card:
//! `WRITE_FILE=<file.docx> cargo test --release -p write-app --test speed -- --ignored --nocapture`
use gpui::{TestAppContext, VisualTestContext};
use std::time::Instant;
use write_app::{act, assets, window::open_window};

#[gpui::test]
#[ignore = "needs a long document"]
fn keys_in_a_long_document(cx: &mut TestAppContext) {
    let file = std::env::var_os("WRITE_FILE").expect("WRITE_FILE names a document").into();
    cx.executor().allow_parking();
    cx.update(|cx| {
        assets::load_fonts(cx);
        act::bind_keys(cx);
        cx.set_global(write_app::files::State(std::env::temp_dir().join("write-speed")));
    });
    let window = cx.update(|cx| open_window(Some(file), cx));
    let shell = cx.foreground_executor().block_test(window).unwrap();
    let mut cx = VisualTestContext::from_window(shell.into(), cx);
    cx.run_until_parked();
    let pages = shell.read_with(&cx, |s, cx| s.desk().unwrap().read(cx).pages()).unwrap();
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
