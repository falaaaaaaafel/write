//! Alt shows a letter on every control of the ribbon, and that letter presses it.
mod util;
use gpui::{Modifiers, MouseButton, TestAppContext};
use util::*;
use write_app::{
    act::Act,
    keytips::{Controls, Does, letters},
    window::Tab,
};

/// Presses Alt and lets it go again.
fn alt(app: &mut App) {
    app.cx.simulate_modifiers_change(Modifiers::alt());
    app.cx.simulate_modifiers_change(Modifiers::none());
    app.cx.run_until_parked();
}

fn tab(app: &mut App) -> Tab {
    app.shell.read_with(&app.cx, |s, _| s.tab()).unwrap()
}

#[gpui::test]
fn alt_leads_to_a_tab_and_to_a_command_on_it(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb and flow");
    assert!(!app.shows("Key H"));
    alt(&mut app);
    // Each at the tab that it opens.
    for (key, of) in [("Key F", "File tab"), ("Key H", "Home tab"), ("Key N", "Insert tab"), ("Key W", "View tab")] {
        let (key, of) = (app.place(key), app.place(of));
        assert!((key.center().x - of.center().x).abs() < gpui::px(1.0), "{key:?} at {of:?}");
    }
    app.keys("n");
    assert_eq!(tab(&mut app), Tab::Insert);
    assert!(!app.shows("Key F") && app.shows("Key NP"));
    app.keys("n p");
    assert_eq!(app.desk(|d| d.pages()), 3);
    // The text has the keys again.
    assert!(!app.shows("Key NP"));
    app.typed("so");
    assert!(app.text().contains("so"), "{}", app.text());
}

#[gpui::test]
fn letters_reach_boxes_lists_and_dialogs(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb");
    app.keys("ctrl-a");
    // Letters typed while Alt is still held down work as well.
    app.keys("alt-h f s 2 0 enter");
    assert!(app.xml().contains("<sz val=\"40\"/>"), "{}", app.xml());
    app.keys("alt-h 1");
    assert!(app.xml().contains("<b/>"), "{}", app.xml());
    // The first choice of a list is one key away.
    app.keys("alt-h u down");
    app.press("enter");
    app.cx.run_until_parked();
    assert!(app.xml().contains("<numPr>"), "{}", app.xml());
    app.keys("alt-p i r");
    app.typed("2 cm");
    app.keys("enter");
    assert!(app.xml().contains(" right=\"1134\""), "{}", app.xml());
    app.keys("alt-p s p");
    assert!(app.shows("Done"));
}

#[gpui::test]
fn escape_goes_back_one_step_at_a_time(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.keys("f10");
    app.keys("p");
    assert!(app.shows("Key SZ") && app.shows("Key SP"));
    // Only what can still be meant stays.
    app.keys("s");
    assert!(app.shows("Key SZ") && !app.shows("Key M"));
    // What is on nothing changes nothing, and does not get into the text.
    app.keys("y");
    assert!(app.shows("Key SZ"));
    app.keys("escape");
    assert!(app.shows("Key N") && !app.shows("Key SZ"));
    app.keys("escape");
    assert!(!app.shows("Key N"));
    app.typed("Tide");
    assert_eq!(app.text(), "Tide");
    // Alt itself leaves from anywhere.
    alt(&mut app);
    app.keys("h");
    alt(&mut app);
    assert!(!app.shows("Key 1"));
    app.typed("s");
    assert_eq!(app.text(), "Tides");
}

/// It only takes the letters away, and leaves what else it could end.
#[gpui::test]
fn escape_does_not_end_anything_else(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb");
    app.keys("ctrl-f");
    app.typed("Ebb");
    app.keys("alt-h");
    app.keys("escape");
    assert!(app.shows("Key H") && app.shows("Close Find"));
    app.keys("escape");
    assert!(!app.shows("Key H") && app.shows("Close Find"));
    app.keys("escape");
    assert!(!app.shows("Close Find"));
    app.run(Act::Margin(false));
    app.typed("Coast");
    alt(&mut app);
    app.keys("escape");
    assert!(!app.shows("Key H") && app.session(|s| s.margin().is_some()));
    app.typed("s");
    app.keys("escape");
    assert_eq!((app.text().as_str(), app.session(|s| s.margin())), ("Ebb", None));
    assert!(app.part("word/header1.xml").contains("Coasts"));
}

/// The keys that stand for no letter have something else to do, so the letters go.
#[gpui::test]
fn named_keys_take_the_letters_away(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb");
    for key in ["space", "home", "delete", "enter", "right", "f2", "ctrl-k"] {
        alt(&mut app);
        assert!(app.shows("Key F"), "{key}");
        app.press(key);
        app.cx.run_until_parked();
        assert!(!app.shows("Key F") && !app.shows("Key 1"), "{key}");
        app.keys("escape");
    }
    assert_eq!(app.text(), "Ebb");
}

/// In a narrow window the ribbon scrolls to what the letters can still mean.
#[gpui::test]
fn letters_lead_to_what_is_out_of_sight(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb");
    app.cx.simulate_resize(gpui::size(gpui::px(720.0), gpui::px(480.0)));
    app.keys("alt-h");
    assert!(app.shows("Key 1") && !app.shows("Key SL"));
    assert!(app.place("Select All").right() > gpui::px(720.0));
    app.keys("s");
    assert!(app.shows("Key SL") && app.place("Select All").right() <= gpui::px(720.0));
    app.keys("l");
    assert_eq!(app.chosen(), "Ebb");
}

#[gpui::test]
fn alt_with_anything_else_shows_nothing(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb");
    let held = |app: &mut App, what: &str, during: &dyn Fn(&mut App)| {
        app.cx.simulate_modifiers_change(Modifiers::alt());
        during(app);
        app.cx.simulate_modifiers_change(Modifiers::none());
        app.cx.run_until_parked();
        assert!(!app.shows("Key H"), "{what}");
    };
    held(&mut app, "a key", &|app| app.keys("alt-backspace"));
    assert_eq!(app.text(), "");
    held(&mut app, "the mouse", &|app| {
        let at = app.caret();
        app.click(at, MouseButton::Left, 1, Modifiers::alt());
    });
    app.cx.update(|w, _| w.activate_window());
    app.cx.run_until_parked();
    // Another window was chosen with Alt and Tab.
    held(&mut app, "another window", &|app| app.cx.deactivate_window());
    // Letters that show are gone when one comes back from there.
    app.cx.update(|w, _| w.activate_window());
    app.cx.run_until_parked();
    alt(&mut app);
    assert!(app.shows("Key H"));
    app.cx.deactivate_window();
    app.cx.update(|w, _| w.activate_window());
    app.cx.run_until_parked();
    assert!(!app.shows("Key H"));
    // Letters that open nothing stay out of the text.
    app.keys("alt-q");
    assert_eq!(app.text(), "");
    assert!(!app.shows("Key H"));
    // Under a dialog there is nothing to reach.
    app.run(Act::Paragraph);
    alt(&mut app);
    app.keys("alt-h");
    assert!(app.shows("Done") && !app.shows("Key H") && !app.shows("Key 1"));
}

/// Each window has controls of its own, also while another one is drawn again.
#[gpui::test]
fn letters_stay_in_their_window(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb");
    app.keys("ctrl-a alt-h");
    let other = app.cx.update(|_, cx| write_app::window::open_window(None, cx));
    let other = app.cx.foreground_executor().block_test(other).unwrap();
    let mut second = gpui::VisualTestContext::from_window(other.into(), &app.cx);
    second.simulate_keystrokes("alt-w escape escape");
    second.run_until_parked();
    app.cx.update(|w, _| w.activate_window());
    app.cx.run_until_parked();
    assert!(app.shows("Key 1"));
    other.update(&mut second, |_, _, cx| cx.notify()).unwrap();
    second.run_until_parked();
    app.keys("1");
    assert!(app.xml().contains("<b/>"), "{}", app.xml());
}

/// A press on something that has nothing to do takes the letters away as well.
#[gpui::test]
fn the_mouse_takes_the_letters_away(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    let cut = app.place("Cut").center();
    alt(&mut app);
    assert!(app.shows("Key H"));
    app.click(cut, MouseButton::Left, 1, Modifiers::none());
    app.cx.run_until_parked();
    assert!(!app.shows("Key H"));
}

/// Everything on the ribbon can be pressed with letters. A button whose list has them needs none.
#[gpui::test]
fn every_control_has_its_letters(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Tide");
    let png = app.folder.at("reef.png");
    image::RgbImage::from_pixel(16, 8, image::Rgb([40, 90, 160])).save(&png).unwrap();
    app.tap("Insert tab");
    app.tap("Picture…");
    app.cx.simulate_path_prompt_response(|_| Some(vec![png]));
    app.cx.run_until_parked();
    let check = |app: &mut App, name: &'static str| {
        app.tap(name);
        let tab = tab(app);
        let there = app.cx.update(|w, cx| Controls::of(w, cx).unwrap().ribbon.clone());
        assert!(!there.is_empty());
        for c in there {
            let lists = [
                "Text Highlight Color",
                "Font Color",
                "Bullets",
                "Numbering",
                "Multilevel List",
                "Line Spacing",
                "Shading",
                "Borders",
            ];
            let style = matches!(&c.does, Does::Act(Act::Style(_)));
            let has = letters(tab).iter().any(|(n, _)| *n == c.name.as_ref());
            // These belong to boxes, which have letters.
            let part = [" up", " down", " list"].iter().any(|end| c.name.ends_with(end));
            assert!(has || style || part || lists.contains(&c.name.as_ref()), "{name}: {}", c.name);
        }
    };
    for tab in ["Picture Format tab", "File tab", "Home tab", "Insert tab", "Layout tab", "Review tab", "View tab"] {
        check(&mut app, tab);
    }
    app.run(Act::Margin(false));
    check(&mut app, "Header & Footer tab");
}
