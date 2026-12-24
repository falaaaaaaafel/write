//! What the commands do, tried on a real window without a screen.
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};
use std::path::{Path, PathBuf};
use write_app::{
    act::{self, Act, Do},
    assets,
    spread::Zoom,
    window::{Shell, open_window},
};

fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/coastal-restoration-handbook.docx")
}

struct App {
    shell: gpui::WindowHandle<Shell>,
    cx: VisualTestContext,
}

fn start(file: Option<PathBuf>, cx: &mut TestAppContext) -> App {
    cx.executor().allow_parking();
    cx.update(|cx| {
        assets::load_fonts(cx);
        act::bind_keys(cx);
    });
    let window = cx.update(|cx| open_window(file, cx));
    let shell = cx.foreground_executor().block_test(window).unwrap();
    let cx = VisualTestContext::from_window(shell.into(), cx);
    cx.run_until_parked();
    App { shell, cx }
}

impl App {
    fn run(&mut self, act: Act) {
        self.cx.dispatch_action(Do(act));
        self.cx.run_until_parked();
    }
    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }
    /// The page that is looked at and the scale.
    fn view(&mut self) -> (usize, f32) {
        self.shell
            .read_with(&self.cx, |s, cx| {
                let d = s.desk().expect("a document is open").read(cx);
                (d.current(), d.scale())
            })
            .unwrap()
    }
}

#[gpui::test]
fn a_file_opens_and_its_pages_can_be_visited(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    assert_eq!(app.view(), (0, 1.0));
    app.run(Act::GoEnd);
    assert_eq!(app.view().0, 4);
    app.keys("ctrl-pageup");
    assert_eq!(app.view().0, 3);
    app.run(Act::NextPage);
    assert_eq!(app.view().0, 4);
    app.keys("ctrl-home");
    assert_eq!(app.view().0, 0);
    app.run(Act::Scroll(1.0));
    app.run(Act::Scroll(1.0));
    assert!(app.view().0 > 0);
}

#[gpui::test]
fn the_scale_changes_and_the_page_stays(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    app.run(Act::NextPage);
    app.run(Act::ZoomIn);
    assert_eq!(app.view(), (1, 1.1));
    app.keys("ctrl--");
    app.keys("ctrl--");
    assert_eq!(app.view(), (1, 0.9));
    app.keys("ctrl-0");
    assert_eq!(app.view(), (1, 1.0));
    app.run(Act::Zoom(Zoom::Page));
    let (page, scale) = app.view();
    assert!(page == 1 && scale < 1.0);
    app.run(Act::Zoom(Zoom::Width));
    let (page, scale) = app.view();
    assert!(page == 1 && scale > 1.0);
    app.run(Act::Zoom(Zoom::Many));
    let (page, scale) = app.view();
    assert!(page <= 2 && scale < 1.0);
}

#[gpui::test]
fn the_navigation_pane_shows_and_leads_to_pages(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    // The second page is next to the first.
    app.cx.simulate_click(point(px(180.0), px(330.0)), Modifiers::none());
    app.cx.run_until_parked();
    assert_eq!(app.view().0, 1);
    app.run(Act::Zoom(Zoom::Width));
    let with = app.view().1;
    app.run(Act::ToggleNav);
    assert!(app.view().1 > with, "the desk gets the room of the pane");
    app.run(Act::ToggleNav);
    assert_eq!(app.view().1, with);
}

#[gpui::test]
fn a_file_that_cannot_be_opened_leaves_an_empty_document(cx: &mut TestAppContext) {
    let mut app = start(Some("/nowhere/lost.docx".into()), cx);
    assert_eq!(app.view().0, 0);
    let text = app.shell.read_with(&app.cx, |s, _| s.problem().map(|p| p.to_string())).unwrap().unwrap();
    assert!(text.contains("lost.docx"), "{text}");
}

#[gpui::test]
fn new_and_open_leave_the_document_alone(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    let windows = |app: &App| app.cx.windows().len();
    assert_eq!(windows(&app), 1);
    app.run(Act::New);
    assert_eq!(windows(&app), 2);
    app.run(Act::OpenFile(sample()));
    assert_eq!(windows(&app), 3);
    app.run(Act::Close);
    assert_eq!(windows(&app), 2);
}
