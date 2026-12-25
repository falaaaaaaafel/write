//! Everything in the window can be reached: in a small window, and without a mouse.
mod util;
use gpui::{TestAppContext, px, size};
use std::time::Duration;
use util::*;
use write_app::{act::Act, window::Tab};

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

#[gpui::test]
fn arrows_lead_through_the_tabs_and_the_ribbon(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Tide");
    app.keys("ctrl-a");
    let tab = |app: &mut App| app.shell.read_with(&app.cx, |s, _| s.tab()).unwrap();
    // The ends are not joined, so that one can tell where one is.
    app.keys("f6 right right");
    assert_eq!(tab(&mut app), Tab::Layout);
    app.keys("right right right right");
    assert_eq!(tab(&mut app), Tab::View);
    app.keys("left left left left left");
    assert_eq!(tab(&mut app), Tab::Home);
    // Down to the first control that can be pressed, and along the others.
    app.keys("down right");
    app.press("enter");
    assert_eq!(app.cx.read_from_clipboard().and_then(|c| c.text()), None, "that was Paste");
    app.keys("f6 down right right");
    app.press("enter");
    app.cx.run_until_parked();
    assert_eq!(app.text(), "", "that was Cut");
    // All the tabs together are one stop on the way.
    app.typed("Ebb");
    app.keys("f6 tab tab");
    app.press("enter");
    app.cx.run_until_parked();
    assert_eq!(app.text(), "EbbTide", "that was Paste");
    // And back up to the tab.
    app.keys("f6 down right up right");
    assert_eq!(tab(&mut app), Tab::Insert);
    // The arrows stay on the ribbon: at its end there is Select All, and at its start Undo.
    app.keys("left down");
    let many = |key: &str| [key; 60].join(" ");
    app.keys(&many("right"));
    app.press("enter");
    app.cx.run_until_parked();
    assert_eq!(app.chosen(), "EbbTide");
    app.keys("f6 down");
    app.keys(&many("left"));
    app.press("enter");
    app.cx.run_until_parked();
    assert_eq!(app.text(), "Ebb");
}

#[gpui::test]
fn the_tabs_leave_room_for_what_is_beside_them(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    // With the caret in a table there are the most of them.
    app.run(Act::InsertTable(2, 2));
    assert!(!app.shows("Tabs to the Left") && !app.shows("Tabs to the Right"));
    small(&mut app);
    let inside = |app: &mut App, tab: &'static str| {
        let (all, one) = (app.place("tabs"), app.place(tab));
        all.left() <= one.left() && one.right() <= all.right()
    };
    let (save, tabs, name) = (app.place("Save"), app.place("tabs"), app.place("Document name"));
    assert!(save.right() <= tabs.left() && tabs.right() <= name.left(), "{save:?}, {tabs:?}, {name:?}");
    assert!(name.size.width >= px(60.0) && name.right() <= px(720.0), "{name:?}");
    // The one that is open is in sight, and the others can be scrolled to.
    assert!(inside(&mut app, "Table Design tab") && !inside(&mut app, "File tab"));
    app.tap("Tabs to the Left");
    assert!(!app.shows("Tabs to the Left") && inside(&mut app, "File tab"));
    app.tap("File tab");
    // The keys lead to all of them without that.
    app.keys("f6");
    let usual = ["Home tab", "Insert tab", "Layout tab", "References tab", "Review tab", "View tab"];
    for tab in usual.into_iter().chain(["Table Design tab", "Table Layout tab"]) {
        app.keys("right");
        assert!(inside(&mut app, tab), "{tab}");
    }
}
