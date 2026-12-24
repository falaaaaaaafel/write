//! The dialog for letters, and what else changes them, by hand and looked up in the saved file.
mod util;
use gpui::TestAppContext;
use util::*;
use write_app::act::Act;

fn written(paras: &[&str], cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    app.typed(paras[0]);
    for p in &paras[1..] {
        app.keys("enter");
        app.typed(p);
    }
    app.keys("ctrl-a");
    app
}

fn run(props: &str, text: &str) -> String {
    let props = if props.is_empty() { String::new() } else { format!("<rPr>{props}</rPr>") };
    format!("<r>{props}<t>{text}</t></r>")
}

fn para(props: &str, text: &str) -> String {
    format!("<p>{}</p>", run(props, text))
}

/// Writes into a box in place of what is there.
fn fill(app: &mut App, name: &'static str, text: &str) {
    app.tap(name);
    app.keys("ctrl-a");
    app.typed(text);
}

/// Opens the dialog, does something in it and closes it.
fn in_dialog(app: &mut App, f: impl FnOnce(&mut App)) {
    app.keys("ctrl-d");
    assert!(app.shows("Preview of the letters"));
    f(app);
    app.tap("Done");
    assert!(!app.shows("Cancel"), "the dialog has closed");
}

#[gpui::test]
fn letters_in_their_dialog(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    in_dialog(&mut app, |_| {});
    assert_eq!(app.xml(), para("", "Tide"), "nothing is changed that was not touched");
    for (name, props) in [
        ("Bold", "<b/><bCs/>"),
        ("Italic", "<i/><iCs/>"),
        ("Strikethrough", "<strike/>"),
        ("Double strikethrough", "<dstrike/>"),
        ("Superscript", "<vertAlign val=\"superscript\"/>"),
        ("Subscript", "<vertAlign val=\"subscript\"/>"),
        ("Small caps", "<smallCaps/>"),
        ("All caps", "<caps/>"),
        ("Hidden", "<vanish/>"),
        ("Purple", "<color val=\"7030A0\"/>"),
    ] {
        if name == "Purple" {
            in_dialog(&mut app, |app| fill(app, "Color code", "7030a0"));
        } else {
            in_dialog(&mut app, |app| app.tap(name));
        }
        assert_eq!(app.xml(), para(props, "Tide"), "{name}");
        app.keys("ctrl-a");
        if name != "Purple" {
            in_dialog(&mut app, |app| app.tap(name));
            assert_eq!(app.xml(), para("", "Tide"), "{name} is off again");
            app.keys("ctrl-z");
        }
        app.keys("ctrl-z ctrl-a");
        assert_eq!(app.xml(), para("", "Tide"), "{name} is one step");
    }
    // Of two that do not go together, the last one counts.
    in_dialog(&mut app, |app| {
        ["Superscript", "Subscript", "All caps", "Small caps", "Strikethrough", "Double strikethrough"]
            .iter()
            .for_each(|n| app.tap(n));
    });
    assert_eq!(app.xml(), para("<smallCaps/><dstrike/><vertAlign val=\"subscript\"/>", "Tide"));
    in_dialog(&mut app, |app| ["Superscript", "All caps"].iter().for_each(|n| app.tap(n)));
    assert_eq!(app.xml(), para("<caps/><dstrike/><vertAlign val=\"superscript\"/>", "Tide"));
}

#[gpui::test]
fn a_font_a_size_and_a_line_below(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.run(Act::Font);
    fill(&mut app, "Font", "Cambria");
    fill(&mut app, "Font Size", "13,5");
    app.keys("enter");
    let xml = app.xml();
    assert!(xml.contains("ascii=\"Cambria\"") && xml.contains("<sz val=\"27\"/>"), "{xml}");
    app.keys("ctrl-z");
    // The colour of the line is there to be chosen once there is a line.
    in_dialog(&mut app, |app| {
        assert!(!app.shows("Underline Automatic"));
        app.tap("Underline list");
        app.tap("option Wave");
        assert!(app.shows("Underline Automatic"));
        fill(app, "Underline color code", "c00000");
    });
    assert_eq!(app.xml(), para("<u val=\"wave\" color=\"C00000\"/>", "Tide"));
    in_dialog(&mut app, |app| {
        app.tap("Underline list");
        app.tap("option None");
    });
    assert_eq!(app.xml(), para("", "Tide"));
    // What is no colour is told, and the dialog stays.
    app.keys("ctrl-d");
    fill(&mut app, "Color code", "red");
    app.tap("Done");
    assert!(app.shows("wrong") && app.shows("Cancel"));
    app.keys("escape");
    assert_eq!(app.xml(), para("", "Tide"));
}

#[gpui::test]
fn the_room_that_letters_take(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    let advanced = |app: &mut App, f: &dyn Fn(&mut App)| {
        in_dialog(app, |app| {
            app.tap("Advanced");
            f(app);
        });
    };
    let choose = |app: &mut App, list, option| {
        app.tap(list);
        app.tap(option);
    };
    // What is chosen comes with a number to start from.
    advanced(&mut app, &|app| choose(app, "Spacing list", "option Expanded"));
    assert_eq!(app.xml(), para("<spacing val=\"20\"/>", "Tide"));
    advanced(&mut app, &|app| {
        choose(app, "Spacing list", "option Condensed");
        fill(app, "Spacing by", "0,5");
    });
    assert_eq!(app.xml(), para("<spacing val=\"-10\"/>", "Tide"));
    advanced(&mut app, &|app| choose(app, "Spacing list", "option Normal"));
    assert_eq!(app.xml(), para("", "Tide"));
    advanced(&mut app, &|app| choose(app, "Position list", "option Lowered"));
    assert_eq!(app.xml(), para("<position val=\"-6\"/>", "Tide"));
    advanced(&mut app, &|app| {
        choose(app, "Position list", "option Raised");
        app.tap("Position by up");
    });
    assert_eq!(app.xml(), para("<position val=\"8\"/>", "Tide"));
    app.keys("ctrl-space");
    advanced(&mut app, &|app| fill(app, "Scale", "150 %"));
    assert_eq!(app.xml(), para("<w val=\"150\"/>", "Tide"));
    app.keys("ctrl-space");
    advanced(&mut app, &|app| {
        app.tap("Kerning");
        fill(app, "Kerning from", "9");
    });
    assert_eq!(app.xml(), para("<kern val=\"18\"/>", "Tide"));
    advanced(&mut app, &|app| app.tap("Kerning"));
    assert_eq!(app.xml(), para("", "Tide"));
    // A number that Word would not take is told.
    app.keys("ctrl-d");
    app.tap("Advanced");
    fill(&mut app, "Scale", "900");
    app.tap("Done");
    assert!(app.shows("wrong"));
}

#[gpui::test]
fn letters_that_differ_are_left_alone(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    app.keys("ctrl-home ctrl-shift-right ctrl-b ctrl-shift-. ctrl-a");
    let before = app.xml();
    in_dialog(&mut app, |_| {});
    assert_eq!(app.xml(), before);
    in_dialog(&mut app, |app| app.tap("Small caps"));
    let ebb = run("<b/><bCs/><smallCaps/><sz val=\"24\"/><szCs val=\"24\"/>", "Ebb");
    // The end of the first paragraph is selected too.
    let mark = "<pPr><rPr><smallCaps/></rPr></pPr>";
    assert_eq!(app.xml(), format!("<p>{mark}{ebb}</p>{}", para("<smallCaps/>", "Flow")));
    // A switch that is neither on nor off goes on first.
    in_dialog(&mut app, |app| app.tap("Bold"));
    assert!(app.xml().contains(&run("<b/><bCs/><smallCaps/>", "Flow")), "{}", app.xml());
}
