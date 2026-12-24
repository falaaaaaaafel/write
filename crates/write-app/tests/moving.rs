//! Giving the look of text to other text, and dragging text to another place.
mod util;
use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, TestAppContext, point, px,
};
use util::*;

fn written(paras: &[&str], cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    for (i, p) in paras.iter().enumerate() {
        if i > 0 {
            app.keys("enter");
        }
        app.typed(p);
    }
    app
}

/// The middle of a letter in the window.
fn letter(app: &mut App, para: usize, at: usize) -> Point<Pixels> {
    app.desk(|d| {
        let s = d.session().borrow();
        let id = s.snapshot().body().paras()[para].id;
        let (page, r) = s.layout().cover(id, at..at + 1)[0];
        d.in_window(page, r.x + r.w / 2.0, r.y + r.h / 2.0)
    })
}

/// What stands in each run, with “b” for bold and “i” for italic letters.
fn runs(app: &mut App) -> String {
    let xml = app.xml();
    let run = |r: &str| {
        let text = r.split("<t>").nth(1).and_then(|t| t.split('<').next()).unwrap_or_default().to_string();
        let mark = |tag: &str, sign: &str| if r.contains(tag) { sign.to_string() } else { String::new() };
        format!("{}{}[{text}]", mark("<b/>", "b"), mark("<i/>", "i"))
    };
    let para = |p: &str| p.split("<r>").skip(1).map(run).collect::<String>();
    xml.split("<p>").skip(1).map(para).collect::<Vec<_>>().join("/")
}

#[gpui::test]
fn a_look_goes_to_other_text(cx: &mut TestAppContext) {
    let mut app = written(&["one two three", "four"], cx);
    app.keys("ctrl-home ctrl-shift-right ctrl-b");
    app.tap("Format Painter");
    // A click is for the word there, and then it is over.
    let at = letter(&mut app, 0, 5);
    app.click(at, MouseButton::Left, 1, Modifiers::none());
    assert_eq!(runs(&mut app), "b[one two][ three]/[four]");
    let at = letter(&mut app, 0, 9);
    app.click(at, MouseButton::Left, 1, Modifiers::none());
    assert_eq!(runs(&mut app), "b[one two][ three]/[four]");
    app.keys("ctrl-z");
    assert_eq!(runs(&mut app), "b[one ][two three]/[four]", "it is one step");

    // Dragged over some letters, it is for these.
    app.keys("ctrl-home ctrl-shift-right");
    app.tap("Format Painter");
    let (from, to) = (letter(&mut app, 0, 8), letter(&mut app, 0, 10));
    app.cx.simulate_mouse_down(from - point(px(3.0), px(0.0)), MouseButton::Left, Modifiers::none());
    app.cx.simulate_mouse_move(to - point(px(3.0), px(0.0)), MouseButton::Left, Modifiers::none());
    app.cx.simulate_mouse_up(to - point(px(3.0), px(0.0)), MouseButton::Left, Modifiers::none());
    app.cx.run_until_parked();
    assert_eq!(runs(&mut app), "b[one ][two ]b[th][ree]/[four]");
    app.keys("ctrl-z");

    // Pressed once more or left with Escape, it does nothing.
    for leave in ["press", "escape"] {
        app.keys("ctrl-home ctrl-shift-right");
        app.tap("Format Painter");
        match leave {
            "press" => app.tap("Format Painter"),
            key => app.keys(key),
        }
        let at = letter(&mut app, 0, 5);
        app.click(at, MouseButton::Left, 1, Modifiers::none());
        assert_eq!(runs(&mut app), "b[one ][two three]/[four]", "{leave}");
    }
}

#[gpui::test]
fn a_look_goes_to_much_text(cx: &mut TestAppContext) {
    let mut app = written(&["one two three", "four"], cx);
    app.keys("ctrl-home ctrl-shift-right ctrl-i");
    // Pressed twice, it goes on until it is told to stop.
    let button = app.place("Format Painter").center();
    app.click(button, MouseButton::Left, 1, Modifiers::none());
    app.click(button, MouseButton::Left, 2, Modifiers::none());
    app.cx.run_until_parked();
    for (para, at) in [(0, 9), (1, 1)] {
        let at = letter(&mut app, para, at);
        app.click(at, MouseButton::Left, 1, Modifiers::none());
    }
    assert_eq!(runs(&mut app), "i[one ][two ]i[three]/i[four]");
    app.keys("escape");
    let at = letter(&mut app, 0, 5);
    app.click(at, MouseButton::Left, 1, Modifiers::none());
    assert_eq!(runs(&mut app), "i[one ][two ]i[three]/i[four]");

    // The same with keys. The look stays for as often as it is wanted.
    app.keys("ctrl-a ctrl-space ctrl-home ctrl-shift-right ctrl-b ctrl-alt-c");
    app.keys("ctrl-end ctrl-alt-v ctrl-home ctrl-right ctrl-shift-right ctrl-alt-v");
    assert_eq!(runs(&mut app), "b[one two ][three]/b[four]");
    app.keys("ctrl-home ctrl-shift-c ctrl-a ctrl-alt-v");
    assert_eq!(runs(&mut app), "b[one two three]/b[four]");
}

/// Presses the mouse at a place, goes to another one and lets go there.
fn drag(app: &mut App, from: Point<Pixels>, to: Point<Pixels>, modifiers: Modifiers) {
    let button = MouseButton::Left;
    app.cx.simulate_event(MouseDownEvent { position: from, button, modifiers, click_count: 1, first_mouse: false });
    for position in [from + (to - from) / 2.0, to] {
        app.cx.simulate_event(MouseMoveEvent { position, pressed_button: Some(button), modifiers });
    }
    app.cx.simulate_event(MouseUpEvent { position: to, button, modifiers, click_count: 1 });
    app.cx.run_until_parked();
}

#[gpui::test]
fn selected_text_is_dragged_along(cx: &mut TestAppContext) {
    let mut app = written(&["one two three", "four"], cx);
    let select = |app: &mut App| app.keys("ctrl-home ctrl-right ctrl-shift-right");
    select(&mut app);
    let two = letter(&mut app, 0, 5);
    // A little to the left of a letter is the place before it.
    let before = |at: Point<Pixels>| at - point(px(3.0), px(0.0));
    let (one, four) = (before(letter(&mut app, 0, 0)), before(letter(&mut app, 1, 0)));
    drag(&mut app, two, one, Modifiers::none());
    assert_eq!((app.text().as_str(), app.chosen().as_str()), ("two one three\nfour", "two "));
    app.keys("ctrl-z");
    assert_eq!(app.text(), "one two three\nfour");
    drag(&mut app, two, four, Modifiers::control());
    assert_eq!((app.text().as_str(), app.chosen().as_str()), ("one two three\ntwo four", "two "));
    app.keys("ctrl-z");

    // The key counts when the mouse lets go.
    let (button, none) = (MouseButton::Left, Modifiers::none());
    for (while_moving, then, want) in
        [(none, Modifiers::control(), "one two three\ntwo four"), (Modifiers::control(), none, "one three\ntwo four")]
    {
        select(&mut app);
        let down = MouseDownEvent { position: two, button, modifiers: none, click_count: 1, first_mouse: false };
        app.cx.simulate_event(down);
        app.cx.simulate_event(MouseMoveEvent { position: four, pressed_button: Some(button), modifiers: while_moving });
        app.cx.simulate_modifiers_change(then);
        app.cx.simulate_event(MouseUpEvent { position: four, button, modifiers: then, click_count: 1 });
        app.cx.run_until_parked();
        assert_eq!(app.text(), want);
        app.keys("ctrl-z");
    }

    // Without going anywhere it is a click, which puts the caret there.
    select(&mut app);
    app.click(two, MouseButton::Left, 1, Modifiers::none());
    assert_eq!((app.text().as_str(), app.chosen().as_str()), ("one two three\nfour", ""));
    app.typed("x");
    assert!(app.text().starts_with("one t") && app.text().contains('x'), "{}", app.text());
    app.keys("ctrl-z");

    // Escape leaves it where it was.
    select(&mut app);
    let (button, modifiers) = (MouseButton::Left, Modifiers::none());
    app.cx.simulate_event(MouseDownEvent { position: two, button, modifiers, click_count: 1, first_mouse: false });
    app.cx.simulate_event(MouseMoveEvent { position: four, pressed_button: Some(button), modifiers });
    app.keys("escape");
    app.cx.simulate_event(MouseUpEvent { position: four, button, modifiers, click_count: 1 });
    assert_eq!((app.text().as_str(), app.chosen().as_str()), ("one two three\nfour", "two "));
}
