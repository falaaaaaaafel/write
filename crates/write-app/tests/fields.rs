//! Fields in the window: they follow the text as soon as the user stops for a moment.
mod util;
use gpui::TestAppContext;
use std::time::Duration;
use util::*;

/// An empty line above a caption, and text about that.
fn body() -> String {
    let t = |text: &str| format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
    let field = |code: &str, was: &str| format!("<w:fldSimple w:instr=\"{code}\">{}</w:fldSimple>", t(was));
    let mark = "<w:bookmarkStart w:id=\"1\" w:name=\"fig\"/>";
    format!(
        "<w:p/><w:p>{mark}{}{}<w:bookmarkEnd w:id=\"1\"/></w:p><w:p>{}{}</w:p>",
        t("Figure "),
        field("SEQ Figure", "4"),
        t("See "),
        field("REF fig", "Figure 4"),
    )
}

fn wait(app: &mut App, ms: u64) {
    app.cx.executor().advance_clock(Duration::from_millis(ms));
    app.cx.run_until_parked();
}

#[gpui::test]
fn numbers_follow_after_a_moment(cx: &mut TestAppContext) {
    let folder = Folder::new("fields");
    let file = folder.document("a.docx", &body());
    let mut app = start(Some(file), cx);
    wait(&mut app, 5000);
    assert_eq!(app.text(), "\nFigure 4\nSee Figure 4\n");
    app.typed("a");
    wait(&mut app, 200);
    app.typed("b");
    wait(&mut app, 300);
    assert_eq!(app.text(), "ab\nFigure 4\nSee Figure 4\n", "not while the user writes");
    wait(&mut app, 200);
    assert_eq!(app.text(), "ab\nFigure 1\nSee Figure 1\n");
    app.typed("c");
    wait(&mut app, 500);
    app.keys("ctrl-z");
    assert_eq!(app.text(), "\nFigure 4\nSee Figure 4\n");
    wait(&mut app, 500);
    assert_eq!(app.text(), "\nFigure 4\nSee Figure 4\n", "undo leads back to what was opened");
}

#[gpui::test]
fn a_document_that_asks_for_it_is_brought_up_to_date(cx: &mut TestAppContext) {
    let folder = Folder::new("fields-ask");
    let body = body().replacen("<w:fldSimple ", "<w:fldSimple w:dirty=\"true\" ", 1);
    let file = folder.document("a.docx", &body);
    let mut app = start(Some(file.clone()), cx);
    assert_eq!(app.question().as_deref(), Some("Update “a.docx”?"));
    app.tap("Not Now");
    assert_eq!(app.text(), "\nFigure 4\nSee Figure 4\n");
    assert!(app.question().is_none() && !app.session(|s| s.modified()));
    drop(app);
    let mut app = start(Some(file), cx);
    app.tap("Update");
    assert_eq!(app.text(), "\nFigure 1\nSee Figure 1\n");
    app.keys("ctrl-z");
    assert_eq!(app.text(), "\nFigure 4\nSee Figure 4\n");
}
