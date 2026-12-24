//! Everything in the window can be reached: in a small window, and without a mouse.
mod util;
use gpui::{TestAppContext, px, size};
use std::time::Duration;
use util::*;
use write_app::act::Act;

fn small(app: &mut App) {
    app.cx.simulate_resize(size(px(720.0), px(480.0)));
    app.cx.run_until_parked();
}

#[gpui::test]
fn the_foot_fits_in_the_smallest_window(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    small(&mut app);
    let (status, zoom) = (app.place("Status"), app.place("Zoom"));
    assert!(status.right() < zoom.left(), "{status:?}, {zoom:?}");
    assert!(zoom.right() <= px(720.0), "{zoom:?}");
    app.tap("Zoom In");
    assert_eq!(app.view().1, 1.1);
    app.tap("Zoom Out");
    assert_eq!(app.view().1, 1.0);
}

#[gpui::test]
fn what_does_not_fit_in_the_ribbon_can_be_scrolled_to(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    assert!(!app.shows("Commands to the Right") && !app.shows("Commands to the Left"));
    small(&mut app);
    assert!(app.shows("Commands to the Right") && !app.shows("Commands to the Left"));
    assert!(app.place("Editing group").right() > px(720.0));
    app.tap("Commands to the Right");
    assert!(app.place("Editing group").right() <= px(720.0));
    assert!(!app.shows("Commands to the Right"));
    app.tap("Commands to the Left");
    assert_eq!(app.place("Undo group").left(), px(12.0));
}

#[gpui::test]
fn the_ribbon_follows_the_focus(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    small(&mut app);
    // Backwards from the tabs there is what lies before the ribbon, so all of it comes in turn.
    app.keys("f6");
    let mut seen = false;
    for _ in 0..80 {
        app.keys("tab");
        seen |= app.shows("Commands to the Left") && app.place("Editing group").right() <= px(720.0);
    }
    assert!(seen, "the last group never came into sight");
}

#[gpui::test]
fn keys_lead_through_the_parts_of_the_window(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    // From the text to the ribbon, to the pages and back to the text.
    app.keys("f6 f6");
    assert_eq!(app.view().0, 0);
    app.keys("down");
    assert_eq!(app.view().0, 1);
    app.keys("end");
    assert_eq!(app.view().0, 4);
    app.keys("up home");
    assert_eq!(app.view().0, 0);
    app.keys("right right left");
    assert_eq!(app.view().0, 1);
    app.keys("f6");
    app.typed("Tide");
    assert!(app.text().contains("Tide"), "the text has the keys again");
    // Without the list of pages there is one part less.
    app.run(Act::ToggleNav);
    app.keys("f6 f6");
    app.typed("Ebb");
    assert!(app.text().contains("Ebb"));
}

#[gpui::test]
fn a_recovered_document_is_not_thrown_away_at_once(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Unsaved thoughts");
    app.cx.executor().advance_clock(Duration::from_secs(21));
    app.cx.run_until_parked();
    let after = Folder::new("not-at-once");
    let to = after.at("state/recovery");
    std::fs::create_dir_all(&to).unwrap();
    for f in std::fs::read_dir(app.folder.at("state/recovery")).unwrap().flatten() {
        std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
    }
    let copies = || {
        std::fs::read_dir(&to).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "docx")).count()
    };
    let mut again = cx.new_app();
    let mut app = start_in(after, None, &mut again);
    app.tap("Discard");
    assert!(app.question().is_some_and(|q| q.starts_with("Discard the unsaved copy of")));
    app.keys("escape");
    assert_eq!((app.question(), copies()), (None, 1));
    assert!(app.shows("Recover"));
    app.tap("Discard");
    app.tap("Discard Copy");
    assert_eq!((app.question(), copies()), (None, 0));
    assert!(!app.shows("Recover"));
}
