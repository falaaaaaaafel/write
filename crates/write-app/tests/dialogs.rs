//! The dialogs for paragraphs, styles and numbers, filled in by hand and looked up in the saved file.
mod util;
use gpui::{Modifiers, MouseButton, TestAppContext};
use util::*;
use write_app::act::{Act, Drop};

fn written(paras: &[&str], cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    for (i, p) in paras.iter().enumerate() {
        if i > 0 {
            app.keys("enter");
        }
        app.typed(p);
    }
    app.keys("ctrl-a");
    app
}

fn para(props: &str, text: &str) -> String {
    let props = if props.is_empty() { String::new() } else { format!("<pPr>{props}</pPr>") };
    format!("<p>{props}<r><t>{text}</t></r></p>")
}

/// Writes into a box in place of what is there.
fn fill(app: &mut App, name: &'static str, text: &str) {
    app.tap(name);
    app.keys("ctrl-a");
    app.typed(text);
}

/// Opens the dialog for paragraphs from the ribbon.
fn paragraph(app: &mut App) {
    app.tap("Line and Paragraph Spacing");
    app.tap("Line Spacing Options…");
    assert!(app.shows("Cancel"));
}

/// The definition of a style in the saved file, without prefixes.
fn style(app: &mut App, name: &str) -> String {
    let all = app.part("word/styles.xml").replace("w:", "");
    let at = all.find(&format!("<name val=\"{name}\"/>")).unwrap_or_else(|| panic!("no style {name}"));
    let from = all[..at].rfind("<style ").unwrap();
    all[from..from + all[from..].find("</style>").unwrap()].into()
}

#[gpui::test]
fn a_paragraph_by_its_numbers(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    let both = |props: &str| para(props, "Ebb") + &para(props, "Flow");
    // Nothing is changed that was not touched.
    paragraph(&mut app);
    app.tap("Done");
    assert!(!app.shows("Cancel"));
    assert_eq!(app.xml(), both(""));

    paragraph(&mut app);
    app.tap("Centered");
    fill(&mut app, "Left", "2,54 cm");
    fill(&mut app, "Right", "0.5 in");
    fill(&mut app, "Before", "6");
    fill(&mut app, "After", "3 pt");
    app.tap("Done");
    let expected = "<spacing before=\"120\" after=\"60\"/><ind left=\"1440\" right=\"720\"/><jc val=\"center\"/>";
    assert_eq!(app.xml(), both(expected));
    app.keys("ctrl-z");
    assert_eq!(app.xml(), both(""), "all of it is one step");

    // The first line, in and out. What is given as left is where the paragraph begins.
    paragraph(&mut app);
    app.tap("First line list");
    app.tap("option First line");
    fill(&mut app, "By", "36pt");
    app.keys("enter");
    assert_eq!(app.xml(), both("<ind firstLine=\"720\"/>"));
    paragraph(&mut app);
    app.tap("First line list");
    app.tap("option Hanging");
    app.tap("Done");
    assert_eq!(app.xml(), both("<ind left=\"720\" hanging=\"720\"/>"));
    paragraph(&mut app);
    fill(&mut app, "Left", "72pt");
    app.tap("Done");
    assert_eq!(app.xml(), both("<ind hanging=\"720\" left=\"2160\"/>"));
    paragraph(&mut app);
    app.tap("First line list");
    app.tap("option None");
    app.tap("Done");
    assert_eq!(app.xml(), both("<ind left=\"1440\"/>"));
    app.keys("ctrl-q");

    // Line spacing by name and by number.
    for (kind, number, xml) in [
        ("option Double", None, "line=\"480\" lineRule=\"auto\""),
        ("option Exactly", Some("14"), "line=\"280\" lineRule=\"exact\""),
        ("option At least", Some("20 pt"), "line=\"400\" lineRule=\"atLeast\""),
        ("option Multiple", Some("1,1"), "line=\"264\" lineRule=\"auto\""),
        ("option Single", None, "line=\"240\" lineRule=\"auto\""),
    ] {
        paragraph(&mut app);
        app.tap("Line spacing list");
        app.tap(kind);
        if let Some(n) = number {
            fill(&mut app, "At", n);
        }
        app.tap("Done");
        assert_eq!(app.xml(), both(&format!("<spacing {xml}/>")), "{kind}");
    }
}

#[gpui::test]
fn breaks_and_tab_stops(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb"], cx);
    for (name, xml) in [
        ("Keep with next", "<keepNext/>"),
        ("Keep lines together", "<keepLines/>"),
        ("Page break before", "<pageBreakBefore/>"),
        ("Widow/Orphan control", "<widowControl val=\"0\"/>"),
    ] {
        paragraph(&mut app);
        app.tap("Line and Page Breaks");
        app.tap(name);
        app.tap("Done");
        assert_eq!(app.xml(), para(xml, "Ebb"), "{name}");
        paragraph(&mut app);
        app.tap("Line and Page Breaks");
        app.tap(name);
        app.tap("Done");
        assert_eq!(app.xml(), para("", "Ebb"), "{name}");
    }
    paragraph(&mut app);
    app.tap("No space between paragraphs of the same style");
    app.tap("Done");
    assert_eq!(app.xml(), para("<contextualSpacing/>", "Ebb"));
    app.keys("ctrl-q");

    paragraph(&mut app);
    app.tap("Tabs");
    fill(&mut app, "Tab stop position", "144pt");
    app.keys("enter");
    fill(&mut app, "Tab stop position", "72pt");
    app.tap("Alignment list");
    app.tap("option Right");
    app.tap("Leader list");
    app.tap("option Dots");
    app.tap("Add");
    app.tap("Done");
    let first = "<tab val=\"right\" leader=\"dot\" pos=\"1440\"/>";
    assert_eq!(app.xml(), para(&format!("<tabs>{first}<tab val=\"left\" pos=\"2880\"/></tabs>"), "Ebb"));
    paragraph(&mut app);
    app.tap("Tabs");
    let name = if app.shows("Remove the tab stop at 5.08 cm") {
        "Remove the tab stop at 5.08 cm"
    } else {
        "Remove the tab stop at 2\""
    };
    app.tap(name);
    app.tap("Done");
    assert_eq!(app.xml(), para(&format!("<tabs>{first}</tabs>"), "Ebb"));
}

#[gpui::test]
fn what_differs_is_left_alone(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    app.keys("ctrl-home ctrl-e ctrl-2 ctrl-m ctrl-a");
    let ebb = |more: &str| {
        let props = format!("<spacing line=\"480\" lineRule=\"auto\"{more}/><ind left=\"720\"/><jc val=\"center\"/>");
        para(&props, "Ebb")
    };
    paragraph(&mut app);
    app.tap("Done");
    assert_eq!(app.xml(), ebb("") + &para("", "Flow"));
    paragraph(&mut app);
    fill(&mut app, "After", "12");
    app.tap("Done");
    assert_eq!(app.xml(), ebb(" after=\"240\"") + &para("<spacing after=\"240\"/>", "Flow"));
}

#[gpui::test]
fn a_dialog_keeps_the_keyboard(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb"], cx);
    app.run(Act::Paragraph);
    // The keys for the text do nothing, and what is typed goes into the box.
    app.keys("ctrl-b ctrl-e ctrl-f ctrl-n");
    assert_eq!((app.xml(), app.windows()), (para("", "Ebb"), 1));
    // From the last control the focus goes on to the first one.
    let inside = |app: &mut App| app.shows("Cancel") && app.text() == "Ebb";
    for _ in 0..40 {
        app.keys("tab");
        assert!(inside(&mut app));
    }
    for _ in 0..40 {
        app.keys("shift-tab");
        assert!(inside(&mut app));
    }
    // A wrong number is told, and nothing is done until it is right.
    fill(&mut app, "Before", "99999");
    app.tap("Done");
    assert!(app.shows("wrong") && app.shows("Cancel"));
    fill(&mut app, "Before", "a lot");
    app.keys("enter");
    assert!(app.shows("wrong"));
    // The arrows count in steps.
    fill(&mut app, "Before", "7");
    app.keys("up up down enter");
    assert!(!app.shows("Cancel"));
    assert_eq!(app.xml(), para("<spacing before=\"240\"/>", "Ebb"));
    // Escape first closes a list and then the dialog.
    app.run(Act::Paragraph);
    app.tap("Line spacing list");
    app.keys("escape");
    assert!(app.shows("Cancel") && !app.shows("option Double"));
    app.tap("Centered");
    app.keys("escape");
    assert!(!app.shows("Cancel"));
    assert_eq!(app.xml(), para("<spacing before=\"240\"/>", "Ebb"));
    app.keys("end");
    app.typed("!");
    assert_eq!(app.text(), "Ebb!");
}

#[gpui::test]
fn the_direction_of_a_paragraph(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.run(Act::Paragraph);
    assert!(app.shows("Left") && !app.shows("Before text"));
    app.tap("Right-to-left");
    assert!(app.shows("Before text") && app.shows("After text") && !app.shows("Left"));
    app.tap("Done");
    // What was on the left is on the right now, where lines begin.
    assert!(app.xml().contains("<bidi/>") && !app.xml().contains("<jc"), "{}", app.xml());
    app.run(Act::Paragraph);
    app.tap("Left aligned");
    app.tap("Left-to-right");
    app.tap("Left aligned");
    app.tap("Done");
    assert_eq!(app.xml(), para("", "Tide"));
    app.run(Act::Paragraph);
    app.tap("Right-to-left");
    app.tap("Left aligned");
    app.tap("Done");
    assert!(app.xml().contains("<bidi/><jc val=\"right\"/>"), "{}", app.xml());
}

#[gpui::test]
fn a_new_style(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    app.keys("ctrl-home ctrl-e");
    app.tap("All Styles");
    app.tap("New Style…");
    // The name is ready to be replaced.
    app.typed("Heading 1");
    app.keys("enter");
    assert!(app.shows("wrong"), "the name is taken");
    fill(&mut app, "Name", "Field note");
    app.tap("Bold");
    app.tap("Italic");
    app.tap("Italic");
    app.tap("Font");
    app.typed("Georgia");
    app.tap("Font Size");
    app.typed("13");
    app.tap("Style of the next paragraph list");
    app.tap("option Normal");
    // What is in the boxes counts, even when the caret is still there.
    fill(&mut app, "Color code", "#1b2a52");
    app.tap("Indents and Spacing");
    fill(&mut app, "Before", "9");
    app.tap("Done");
    assert!(!app.shows("Cancel"));
    assert_eq!(app.xml(), para("<pStyle val=\"FieldNote\"/>", "Ebb") + &para("", "Flow"));
    let xml = style(&mut app, "Field note");
    for part in [
        "<basedOn val=\"Normal\"/>",
        "<next val=\"Normal\"/>",
        "<spacing before=\"180\"/><jc val=\"center\"/>",
        "ascii=\"Georgia\"",
        "<b/><bCs/>",
        "<color val=\"1B2A52\"/>",
        "<sz val=\"26\"/><szCs val=\"26\"/>",
    ] {
        assert!(xml.contains(part), "{part}: {xml}");
    }
    assert!(!xml.contains("<i"), "{xml}");
    // The gallery offers it.
    app.keys("ctrl-end");
    app.tap("All Styles");
    app.tap("Field note");
    assert_eq!(app.xml().matches("FieldNote").count(), 2);
}

#[gpui::test]
fn changing_a_style(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    app.keys("ctrl-home ctrl-alt-1");
    let menu = |app: &mut App, name: &'static str| {
        let at = app.cx.debug_bounds(name).unwrap().center();
        app.click(at, MouseButton::Right, 1, Modifiers::none());
    };
    // Everything with the style follows.
    menu(&mut app, "Heading 1");
    app.tap("Modify Heading 1…");
    app.tap("Font Size");
    app.typed("31");
    app.tap("Underline");
    app.tap("Automatic");
    app.tap("Line and Page Breaks");
    app.tap("Page break before");
    app.tap("Done");
    let xml = style(&mut app, "heading 1");
    for part in ["<u val=\"single\"/>", "<sz val=\"62\"/>", "<pageBreakBefore/>"] {
        assert!(xml.contains(part), "{part}: {xml}");
    }
    assert!(!xml.contains("<color"), "{xml}");
    assert_eq!(app.session(|s| s.look().letter(|f| f.size)), Some(31.0));
    app.keys("ctrl-z");
    assert!(!style(&mut app, "heading 1").contains("<sz val=\"62\"/>"));

    // Another base changes what is not said by the style itself.
    menu(&mut app, "Heading 1");
    app.tap("Modify Heading 1…");
    app.tap("Based on list");
    app.tap("option No style");
    app.tap("Done");
    assert!(!style(&mut app, "heading 1").contains("basedOn"));

    // The style takes on what was changed by hand.
    app.keys("ctrl-home shift-end ctrl-r");
    menu(&mut app, "Heading 1");
    app.tap("Update Heading 1 to Match Selection");
    assert!(style(&mut app, "heading 1").contains("<jc val=\"right\"/>"));
    assert_eq!(app.xml(), para("<pStyle val=\"Heading1\"/>", "Ebb") + &para("", "Flow"));
    menu(&mut app, "Normal");
    app.tap("Apply Normal");
    assert_eq!(app.xml(), para("", "Ebb") + &para("", "Flow"));
    // The panel with all styles has the same for the one that is in use.
    app.run(Act::Drop(Drop::Styles));
    app.tap("Modify Normal…");
    app.tap("Cancel");
    assert_eq!(app.xml(), para("", "Ebb") + &para("", "Flow"));
}

#[gpui::test]
fn numbers_of_a_list(cx: &mut TestAppContext) {
    let mut app = written(&["One", "Two", "Three"], cx);
    app.tap("Numbering");
    app.keys("ctrl-end");
    let numbers = |app: &mut App| {
        app.session(|s| {
            let all = s.layout().formats.labels(s.snapshot().body());
            let paras = s.snapshot().body().paras();
            paras.iter().map(|p| all.get(&p.id).map_or(String::new(), |l| l.text.clone())).collect::<Vec<_>>()
        })
    };
    assert_eq!(numbers(&mut app), ["1.", "2.", "3."]);
    app.keys("shift-f10");
    app.tap("Restart at 1");
    assert_eq!(numbers(&mut app), ["1.", "2.", "1."]);
    app.keys("shift-f10");
    app.tap("Continue Numbering");
    assert_eq!(numbers(&mut app), ["1.", "2.", "3."]);
    app.keys("shift-f10");
    app.tap("Set Numbering Value…");
    app.typed("7");
    app.keys("enter");
    assert_eq!(numbers(&mut app), ["1.", "2.", "7."]);
    // The menu has nothing of this where there is no list.
    app.keys("ctrl-shift-n shift-f10");
    assert!(app.shows("Paragraph…") && !app.shows("Restart at 1"));
}
