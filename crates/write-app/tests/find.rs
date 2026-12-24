//! Finding and replacing with the panel over the pages.
mod util;
use gpui::{Modifiers, TestAppContext, px, size};
use util::*;
use write_app::act::Act;

fn tides(cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    app.typed("Tide in, tide out.");
    app.keys("enter");
    app.typed("The tides turn; a tide pool stays.");
    app.keys("ctrl-home");
    app
}

/// Where the selection begins in the text.
fn at(app: &mut App) -> usize {
    app.session(|s| {
        let (a, _) = s.snapshot().ordered(s.selection()).unwrap();
        let paras = s.snapshot().body().paras();
        let n = paras.iter().position(|p| p.id == a.para).unwrap();
        paras[..n].iter().map(|p| p.len() + 1).sum::<usize>() + a.at
    })
}

#[gpui::test]
fn what_is_typed_is_found_at_once(cx: &mut TestAppContext) {
    let mut app = tides(cx);
    app.keys("ctrl-f");
    app.typed("tide");
    assert_eq!((app.chosen().as_str(), at(&mut app)), ("Tide", 0));
    app.keys("enter");
    assert_eq!((app.chosen().as_str(), at(&mut app)), ("tide", 9));
    app.keys("enter enter enter");
    assert_eq!(at(&mut app), 0, "after the last comes the first");
    app.keys("shift-enter");
    assert_eq!(at(&mut app), 37);
    app.tap("Next");
    app.tap("Next");
    app.tap("Previous");
    assert_eq!(at(&mut app), 0);
    // More letters keep the place, fewer go back to it.
    app.tap("Next");
    app.keys("end");
    app.typed("s");
    assert_eq!((app.chosen().as_str(), at(&mut app)), ("tides", 23));
    app.keys("backspace");
    assert_eq!(at(&mut app), 9);
    // The text did not change, and it can be written in while the panel is there.
    assert!(app.text().starts_with("Tide in, tide out."));
    let caret = app.caret();
    app.cx.simulate_click(caret, Modifiers::none());
    app.keys("ctrl-home");
    app.typed("My ");
    assert!(app.text().starts_with("My Tide in"));
    assert!(app.shows("Find"));
    app.keys("f3");
    assert_eq!(at(&mut app), 3);
    app.keys("escape");
    assert!(!app.shows("Next"));
    // The keys go on without the panel.
    app.keys("shift-f4");
    assert_eq!(at(&mut app), 12);
    app.keys("f3");
    assert_eq!(at(&mut app), 26);
}

#[gpui::test]
fn only_what_is_meant_is_found(cx: &mut TestAppContext) {
    let mut app = tides(cx);
    app.tap("Find");
    app.typed("tide");
    app.tap("Match case");
    assert_eq!(at(&mut app), 9);
    app.keys("enter");
    assert_eq!(at(&mut app), 23);
    app.tap("Whole words");
    assert_eq!(at(&mut app), 37);
    app.keys("enter");
    assert_eq!(at(&mut app), 9);
    app.tap("Match case");
    assert_eq!(at(&mut app), 9);
    app.keys("shift-enter");
    assert_eq!(at(&mut app), 0);
}

#[gpui::test]
fn replacing(cx: &mut TestAppContext) {
    let mut app = tides(cx);
    // The selected word is what is looked for.
    app.keys("shift-ctrl-right shift-left ctrl-h");
    app.typed("wave");
    app.tap("Replace");
    assert!(app.text().starts_with("Wave in, tide out."));
    assert_eq!(at(&mut app), 9);
    app.keys("enter");
    assert!(app.text().starts_with("Wave in, wave out."));
    app.tap("Whole words");
    app.tap("Replace All");
    assert_eq!(app.text(), "Wave in, wave out.\nThe tides turn; a wave pool stays.");
    app.tap("Undo");
    assert_eq!(app.text(), "Wave in, wave out.\nThe tides turn; a tide pool stays.");
    app.tap("Close Find");
    assert!(!app.shows("Replace All"));
    app.typed("x");
    assert!(app.text().contains('x'), "the text has the caret again");
}

#[gpui::test]
fn an_empty_box_takes_text_after_a_click(cx: &mut TestAppContext) {
    let mut app = tides(cx);
    app.keys("shift-ctrl-right shift-left ctrl-h");
    app.tap("Replace with");
    app.typed("wave");
    app.tap("Replace All");
    assert_eq!(app.text(), "Wave in, wave out.\nThe waves turn; a wave pool stays.");
}

#[gpui::test]
fn a_place_that_is_found_is_not_behind_the_panel(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    app.cx.simulate_resize(size(px(1500.0), px(1000.0)));
    app.keys("ctrl-f");
    app.typed("the");
    // Also with larger buttons, and when they get larger while the panel is there.
    for (part, high) in [(100, 970.0), (200, 940.0)] {
        app.run(Act::Resize(Some(part)));
        app.keys("ctrl-f");
        let bottom = app.cx.debug_bounds("Match case").unwrap().bottom();
        for key in ["enter"; 60].into_iter().chain(["shift-enter"; 60]) {
            app.keys(key);
            let y = app.caret().y;
            assert!(y > bottom + px(5.0) && y < px(high), "{part}: {y:?}");
        }
    }
}
