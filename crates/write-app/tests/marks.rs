//! What the writer can choose to see: formatting marks.
mod util;
use gpui::TestAppContext;
use util::*;

const HIDDEN: &str = "<w:p><w:r><w:t xml:space=\"preserve\">seen </w:t></w:r><w:r><w:rPr><w:vanish/></w:rPr><w:t>unseen</w:t></w:r></w:p>";

/// How wide the first line is.
fn width(app: &mut App) -> f32 {
    app.session(|s| {
        let p = s.snapshot().body().paras()[0].id;
        s.layout().shown(p).unwrap().lines[0].pieces[0].width
    })
}

#[gpui::test]
fn hidden_text_shows_with_the_marks(cx: &mut TestAppContext) {
    let folder = Folder::new("marks");
    let file = folder.document("hidden.docx", HIDDEN);
    let mut app = start_in(folder, Some(file.clone()), cx);
    let before = width(&mut app);
    app.keys("ctrl-shift-8");
    assert!(width(&mut app) > before + 20.0);
    assert!(app.desk(|d| d.shows_signs()));
    // So it is the next time.
    let after = Folder::new("marks-again");
    std::fs::create_dir_all(after.at("state")).unwrap();
    std::fs::copy(app.folder.at("state/settings.txt"), after.at("state/settings.txt")).unwrap();
    let mut other = cx.new_app();
    let mut again = start_in(after, Some(file), &mut other);
    assert!(width(&mut again) > before + 20.0);
    again.tap("Formatting Marks");
    assert_eq!(width(&mut again), before);
    // Nothing of this is a change to the document.
    assert!(!again.session(|s| s.modified() || s.can_undo()));
}
