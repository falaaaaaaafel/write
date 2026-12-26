//! Every command of the Home tab, pressed in the window and looked up in the saved file.
mod util;
use gpui::{Modifiers, MouseButton, TestAppContext, point, px, size};
use util::*;
use write_app::act::Act;

/// A document with these paragraphs, all of them selected.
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

fn run(props: &str, text: &str) -> String {
    let props = if props.is_empty() { String::new() } else { format!("<rPr>{props}</rPr>") };
    format!("<r>{props}<t>{text}</t></r>")
}

fn para(props: &str, text: &str) -> String {
    let props = if props.is_empty() { String::new() } else { format!("<pPr>{props}</pPr>") };
    format!("<p>{props}{}</p>", run("", text))
}

#[gpui::test]
fn buttons_for_letters(cx: &mut TestAppContext) {
    let mut app = written(&["Tide tables"], cx);
    app.keys("home shift-ctrl-right");
    let rest = run("", "tables");
    let buttons = [
        ("Bold", "<b/><bCs/>"),
        ("Italic", "<i/><iCs/>"),
        ("Underline", "<u val=\"single\"/>"),
        ("Strikethrough", "<strike/>"),
        ("Subscript", "<vertAlign val=\"subscript\"/>"),
        ("Superscript", "<vertAlign val=\"superscript\"/>"),
        ("Text Highlight Color", "<highlight val=\"yellow\"/>"),
        ("Font Color", "<color val=\"FF0000\"/>"),
        ("Increase Font Size", "<sz val=\"24\"/><szCs val=\"24\"/>"),
        ("Decrease Font Size", "<sz val=\"20\"/><szCs val=\"20\"/>"),
    ];
    for (name, props) in buttons {
        app.tap(name);
        assert_eq!(app.xml(), format!("<p>{}{rest}</p>", run(props, "Tide ")), "{name}");
        // The text keeps the focus and the selection.
        assert_eq!(app.chosen(), "Tide ");
        app.tap("Undo");
        assert_eq!(app.xml(), para("", "Tide tables"));
        app.tap("Redo");
        app.tap("Clear All Formatting");
        assert_eq!(app.xml(), para("", "Tide tables"), "{name}");
    }
    // Pressed once more, they take it away.
    for name in ["Bold", "Italic", "Underline", "Strikethrough", "Subscript", "Superscript"] {
        app.tap(name);
        app.tap(name);
        assert_eq!(app.xml(), para("", "Tide tables"), "{name}");
    }
}

#[gpui::test]
fn lists_of_colours_and_lines(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    let choices = [
        ("Kinds of Underline", "Wave Underline", "<u val=\"wave\"/>", "No Underline"),
        ("Kinds of Underline", "Words Only", "<u val=\"words\"/>", "No Underline"),
        ("Highlight Colors", "Dark Blue", "<highlight val=\"darkBlue\"/>", "No Color"),
        ("Font Colors", "Green", "<color val=\"00B050\"/>", "Automatic"),
    ];
    for (list, choice, props, none) in choices {
        app.tap(list);
        assert!(app.shows(none));
        app.tap(choice);
        assert!(!app.shows(none), "the list has closed");
        assert_eq!(app.xml(), format!("<p>{}</p>", run(props, "Tide")));
        app.tap(list);
        app.tap(none);
        assert_eq!(app.xml(), para("", "Tide"), "{none}");
    }
    // The buttons give again what was chosen last.
    app.tap("Font Colors");
    app.tap("Purple");
    app.keys("ctrl-space");
    app.tap("Font Color");
    assert_eq!(app.xml(), format!("<p>{}</p>", run("<color val=\"7030A0\"/>", "Tide")));
    // The keyboard begins at the colour that there is now and goes through the rows from there.
    app.tap("Font Colors");
    app.keys("down");
    assert!(app.shows("“Purple”"));
    app.keys("up up up up up up left left left left left");
    app.press("enter");
    assert!(app.xml().contains("<color val=\"1F3FA8\"/>"), "{}", app.xml());
    // Others are given by their code.
    app.tap("Font Colors");
    app.tap("Color code");
    app.keys("ctrl-a");
    app.typed("#1b2a52");
    app.keys("enter");
    assert_eq!(app.xml(), format!("<p>{}</p>", run("<color val=\"1B2A52\"/>", "Tide")));
    // Pressing the button again closes its list, and so does a click elsewhere.
    app.tap("Font Colors");
    app.tap("Font Colors");
    assert!(!app.shows("Automatic"));
    app.tap("Font Colors");
    let below = app.cx.debug_bounds("Color code").unwrap().center() + point(px(0.0), px(300.0));
    app.click(below, MouseButton::Left, 1, Modifiers::none());
    assert!(!app.shows("Automatic"));
}

#[gpui::test]
fn the_boxes_for_font_and_size(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    let font = |name: &str| format!("<rFonts ascii=\"{name}\" hAnsi=\"{name}\"");
    // The rest of a name that was begun is filled in.
    app.tap("Font");
    app.typed("cam");
    app.keys("enter");
    assert!(app.xml().contains(&font("Cambria")), "{}", app.xml());
    // The text has the focus again.
    assert_eq!(app.chosen(), "Tide");
    app.tap("Font list");
    app.tap("option Arial");
    assert!(app.xml().contains(&font("Arial")), "{}", app.xml());
    // A font that is not here is fine too, as it may be elsewhere.
    app.tap("Font");
    app.typed("Zapfino");
    app.keys("enter");
    assert!(app.xml().contains(&font("Zapfino")), "{}", app.xml());
    app.keys("ctrl-z ctrl-z ctrl-z");
    assert_eq!(app.xml(), para("", "Tide"));

    app.tap("Font Size");
    app.typed("13,5");
    app.keys("enter");
    assert!(app.xml().contains("<sz val=\"27\"/><szCs val=\"27\"/>"));
    // Numbers are taken as they are, though 48 begins with this one.
    app.tap("Font Size");
    app.typed("4");
    app.keys("enter");
    assert!(app.xml().contains("<sz val=\"8\"/>"), "{}", app.xml());
    app.tap("Font Size");
    app.typed("13.5");
    app.keys("enter");
    app.tap("Font Size list");
    app.keys("down down down enter");
    assert!(app.xml().contains("<sz val=\"20\"/>"), "{}", app.xml());
    app.tap("Font Size list");
    app.tap("option 16");
    assert!(app.xml().contains("<sz val=\"32\"/>"));
    // Nothing happens to the text when the box is left without Enter, or with something that is no size.
    let before = app.xml();
    app.tap("Font Size");
    app.typed("99");
    app.keys("escape");
    app.tap("Font Size");
    app.typed("huge");
    app.keys("enter");
    assert_eq!(app.xml(), before);
    app.keys("right");
    app.typed("s");
    assert_eq!(app.text(), "Tides");
}

#[gpui::test]
fn a_box_is_edited_like_any_text(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    let enter = |app: &mut App, keys: &str| {
        app.tap("Font");
        app.typed("Ink Free");
        app.keys(keys);
        app.keys("enter");
        let xml = app.xml();
        xml.split("ascii=\"").nth(1).unwrap().split('"').next().unwrap().to_string()
    };
    assert_eq!(enter(&mut app, "home delete"), "nk Free");
    assert_eq!(enter(&mut app, "ctrl-backspace"), "Ink ");
    assert_eq!(enter(&mut app, "ctrl-left backspace backspace"), "InFree");
    assert_eq!(enter(&mut app, "home shift-right ctrl-x end ctrl-v"), "nk FreeI");
    assert_eq!(enter(&mut app, "shift-ctrl-left delete ctrl-z"), "Ink Free");
    assert_eq!(enter(&mut app, "ctrl-a ctrl-c end ctrl-v"), "Ink FreeInk Free");
    assert_eq!(app.text(), "Tide");
}

#[gpui::test]
fn buttons_for_paragraphs(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    let both = |props: &str| para(props, "Ebb") + &para(props, "Flow");
    for (name, value) in [("Center", "center"), ("Align Right", "right"), ("Justify", "both")] {
        app.tap(name);
        assert_eq!(app.xml(), both(&format!("<jc val=\"{value}\"/>")));
        app.tap("Align Left");
        assert_eq!(app.xml(), both(""));
        app.tap(name);
        app.tap(name);
        assert_eq!(app.xml(), both(""), "{name} pressed again");
    }
    app.tap("Increase Indent");
    assert_eq!(app.xml(), both("<ind left=\"720\"/>"));
    app.tap("Decrease Indent");
    assert_eq!(app.xml(), both(""));

    app.tap("Line and Paragraph Spacing");
    app.tap("1.5");
    assert_eq!(app.xml(), both("<spacing line=\"360\" lineRule=\"auto\"/>"));
    app.tap("Line Spacing");
    app.tap("Add Space Before Paragraph");
    app.tap("Line Spacing");
    app.tap("Remove Space After Paragraph");
    let xml = app.xml();
    assert!(xml.contains("before=\"240\"") && xml.contains("after=\"0\""), "{xml}");
    app.tap("Line Spacing");
    app.tap("Remove Space Before Paragraph");
    app.tap("Line Spacing");
    app.tap("Add Space After Paragraph");
    let xml = app.xml();
    assert!(!xml.contains("before=") && xml.contains("after=\"240\""), "{xml}");
    app.tap("Clear All Formatting");
    assert_eq!(app.xml(), both(""));
}

#[gpui::test]
fn buttons_for_lists(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    let first = |app: &mut App| app.session(|s| s.look().list());
    use write_doc::lists::ListKind;
    for (name, kind) in [
        ("Bullets", ListKind::bullet(0)),
        ("Numbering", ListKind::number(0)),
        ("Multilevel List", ListKind::Outline(1)),
    ] {
        app.tap(name);
        assert_eq!(first(&mut app), Some(kind));
        assert_eq!(app.xml().matches("<numPr>").count(), 2);
        app.tap(name);
        assert_eq!(first(&mut app), None);
        assert_eq!(app.xml(), para("", "Ebb") + &para("", "Flow"));
    }
    for (list, choice, kind) in [
        ("Kinds of Bullets", "Bullet 3", ListKind::bullet(2)),
        ("Kinds of Numbers", "Numbers i. ii.", ListKind::number(6)),
        ("Kinds of Multilevel Lists", "Levels I. A.", ListKind::Outline(2)),
    ] {
        app.tap(list);
        app.tap(choice);
        assert_eq!(first(&mut app), Some(kind));
    }
    // The button for bullets gives those that were chosen, and then ends the list.
    app.tap("Bullets");
    assert_eq!(first(&mut app), Some(ListKind::bullet(2)));
    app.tap("Kinds of Bullets");
    app.tap("No List");
    assert_eq!(app.xml(), para("", "Ebb") + &para("", "Flow"));
    // Paragraphs go in and out by a level.
    app.tap("Numbering");
    app.tap("Increase Indent");
    assert_eq!(app.xml().matches("<ilvl val=\"1\"/>").count(), 2);
    app.tap("Decrease Indent");
    assert_eq!(app.xml().matches("<ilvl val=\"0\"/>").count(), 2);
}

#[gpui::test]
fn the_gallery_of_styles(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    app.keys("ctrl-home");
    app.tap("Heading 1");
    assert_eq!(app.xml(), para("<pStyle val=\"Heading1\"/>", "Ebb") + &para("", "Flow"));
    app.tap("Normal");
    assert_eq!(app.xml(), para("", "Ebb") + &para("", "Flow"));
    app.tap("All Styles");
    app.tap("Quote");
    let xml = app.xml();
    assert!(xml.starts_with("<p><pPr><pStyle val=\"Quote\"/>"), "{xml}");
    assert!(app.part("word/styles.xml").contains("w:val=\"Quote\""));
    app.tap("All Styles");
    app.tap("Clear All Formatting");
    assert_eq!(app.xml(), para("", "Ebb") + &para("", "Flow"));
}

#[gpui::test]
fn buttons_for_the_direction_of_text(cx: &mut TestAppContext) {
    let (ltr, rtl) = ("Left-to-Right Text Direction", "Right-to-Left Text Direction");
    let mut app = written(&["Ebb", "Flow"], cx);
    let both = |props: &str| para(props, "Ebb") + &para(props, "Flow");
    app.tap(rtl);
    assert_eq!(app.xml(), both("<bidi/><rPr><rtl/></rPr>"));
    // The buttons for the sides say what is to be seen, and the file says where lines begin.
    app.tap("Align Left");
    assert!(app.xml().contains("<bidi/><jc val=\"right\"/>"), "{}", app.xml());
    app.tap("Align Left");
    assert!(!app.xml().contains("<jc"), "pressed again, it goes back to where lines begin: {}", app.xml());
    app.tap(ltr);
    assert_eq!(app.xml(), both(""));
    app.tap(ltr);
    assert_eq!(app.xml(), both(""));
    app.keys("ctrl-shift-r");
    assert!(app.xml().contains("<bidi/>"));
    app.keys("ctrl-shift-r");
    assert_eq!(app.xml(), both(""));
}

/// The islands of the tab fill the window, and none of them is cut off by its edge.
#[gpui::test]
fn the_ribbon_fits_in_the_window(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    for wide in (1000..=2000).step_by(20) {
        app.cx.simulate_resize(size(px(wide as f32), px(800.0)));
        app.cx.run_until_parked();
        let (first, last) = (app.place("Undo group"), app.place("Editing group"));
        assert!(first.left() == px(12.0) && last.right() <= px(wide as f32 - 12.0), "{wide}: {first:?}, {last:?}");
        if app.shows("Heading 1") {
            assert_eq!(last.right(), px(wide as f32 - 12.0), "{wide}");
        }
    }
    app.cx.simulate_resize(size(px(1440.0), px(900.0)));
    app.cx.run_until_parked();
    assert!(app.shows("Heading 2"), "four styles are in sight in a window of the usual size");
}

#[gpui::test]
fn keys_for_formatting(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    let letters = [
        ("ctrl-b", "<b/><bCs/>"),
        ("ctrl-i", "<i/><iCs/>"),
        ("ctrl-u", "<u val=\"single\"/>"),
        ("ctrl-shift-w", "<u val=\"words\"/>"),
        ("ctrl-shift-d", "<u val=\"double\"/>"),
        ("ctrl-=", "<vertAlign val=\"subscript\"/>"),
        ("ctrl-shift-=", "<vertAlign val=\"superscript\"/>"),
        ("ctrl-shift-.", "<sz val=\"24\"/><szCs val=\"24\"/>"),
        ("ctrl-shift-,", "<sz val=\"20\"/><szCs val=\"20\"/>"),
        ("ctrl-]", "<sz val=\"24\"/><szCs val=\"24\"/>"),
        ("ctrl-[", "<sz val=\"20\"/><szCs val=\"20\"/>"),
        ("ctrl-shift-k", "<smallCaps/>"),
        ("ctrl-shift-a", "<caps/>"),
        ("ctrl-shift-h", "<vanish/>"),
    ];
    for (key, props) in letters {
        app.keys(key);
        assert_eq!(app.xml(), format!("<p>{}</p>", run(props, "Tide")), "{key}");
        // Hidden letters cannot be selected, but they are in all of the text.
        app.keys("ctrl-a ctrl-space");
        assert_eq!(app.xml(), para("", "Tide"), "{key}");
    }
    let paras = [
        ("ctrl-e", "<jc val=\"center\"/>"),
        ("ctrl-r", "<jc val=\"right\"/>"),
        ("ctrl-j", "<jc val=\"both\"/>"),
        ("ctrl-m", "<ind left=\"720\"/>"),
        ("ctrl-m ctrl-m ctrl-shift-m", "<ind left=\"720\"/>"),
        ("ctrl-t", "<ind left=\"720\" hanging=\"720\"/>"),
        ("ctrl-t ctrl-t ctrl-shift-t", "<ind left=\"720\" hanging=\"720\"/>"),
        ("ctrl-1", "<spacing line=\"240\" lineRule=\"auto\"/>"),
        ("ctrl-5", "<spacing line=\"360\" lineRule=\"auto\"/>"),
        ("ctrl-2", "<spacing line=\"480\" lineRule=\"auto\"/>"),
        ("ctrl-0", "<spacing before=\"240\"/>"),
        ("ctrl-e ctrl-l", ""),
        ("ctrl-0 ctrl-0", ""),
        ("ctrl-alt-1", "<pStyle val=\"Heading1\"/>"),
        ("ctrl-alt-2", "<pStyle val=\"Heading2\"/>"),
        ("ctrl-alt-3", "<pStyle val=\"Heading3\"/>"),
    ];
    for (key, props) in paras {
        app.keys(key);
        assert_eq!(app.xml(), para(props, "Tide"), "{key}");
        app.keys("ctrl-q ctrl-shift-n");
        assert_eq!(app.xml(), para("", "Tide"), "{key}");
    }
    app.keys("ctrl-shift-l");
    assert!(app.xml().contains("<numPr>"));
}

#[gpui::test]
fn letters_in_another_case(cx: &mut TestAppContext) {
    let mut app = written(&["the ebb. the flow"], cx);
    app.tap("Change Case");
    app.tap("Sentence case.");
    assert_eq!(app.text(), "The ebb. The flow");
    // The keys go from one to the next.
    for text in ["the ebb. the flow", "THE EBB. THE FLOW", "The ebb. The flow", "the ebb. the flow"] {
        app.keys("shift-f3");
        assert_eq!(app.text(), text);
    }
    // With a caret, it is the word there.
    app.keys("ctrl-home right");
    app.tap("Change Case");
    app.tap("UPPERCASE");
    assert_eq!((app.text().as_str(), app.chosen().as_str()), ("THE ebb. the flow", ""));
}

#[gpui::test]
fn lines_and_colours_around_text(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    let line = |name: &str, more: &str| format!("<{name} color=\"auto\" val=\"single\" sz=\"4\" space=\"{more}\"/>");
    // The button gives the line that was chosen last, and pressed once more it takes it away.
    app.keys("ctrl-home");
    let below = format!("<pBdr>{}</pBdr>", line("bottom", "1"));
    app.tap("Borders");
    assert_eq!(app.xml(), para(&below, "Ebb") + &para("", "Flow"));
    app.tap("Borders");
    assert_eq!(app.xml(), para("", "Ebb") + &para("", "Flow"));
    app.tap("Kinds of Borders");
    assert!(!app.shows("Inside Borders"), "one paragraph has nothing inside");
    app.tap("Left Border");
    app.keys("ctrl-end");
    app.tap("Borders");
    let left = format!("<pBdr>{}</pBdr>", line("left", "4"));
    assert_eq!(app.xml(), para(&left, "Ebb") + &para(&left, "Flow"));
    app.keys("ctrl-a");
    app.tap("Borders");
    assert_eq!(app.xml(), para("", "Ebb") + &para("", "Flow"));
    app.tap("Kinds of Borders");
    app.tap("Inside Horizontal Border");
    let between = format!("<pBdr>{}</pBdr>", line("between", "1"));
    assert_eq!(app.xml(), para(&between, "Ebb") + &para(&between, "Flow"));
    app.tap("Kinds of Borders");
    app.tap("Inside Borders");
    assert_eq!(app.xml(), para("", "Ebb") + &para("", "Flow"));

    // Some letters get a box and a colour of their own.
    app.keys("ctrl-home shift-right");
    app.tap("Kinds of Borders");
    app.tap("Outside Borders");
    app.tap("Shading Colors");
    app.tap("Yellow");
    let own = line("bdr", "0") + "<shd fill=\"FFFF00\" val=\"clear\" color=\"auto\"/>";
    assert_eq!(app.xml(), format!("<p>{}{}</p>", run(&own, "E"), run("", "bb")) + &para("", "Flow"));
    // The button for colours gives the same to the whole paragraph.
    app.keys("ctrl-a ctrl-space ctrl-end");
    app.tap("Shading");
    let ground = "<shd fill=\"FFFF00\" val=\"clear\" color=\"auto\"/>";
    assert_eq!(app.xml(), para("", "Ebb") + &para(ground, "Flow"));
}

#[gpui::test]
fn lines_around_cells(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.keys("ctrl-end");
    app.run(Act::InsertTable(2, 2));
    app.tap("Home tab");
    app.tap("Kinds of Borders");
    app.tap("No Border");
    let of = |app: &mut App| {
        let xml = app.xml();
        xml.split("<tc>").skip(1).map(|c| c.matches("val=\"single\"").count()).collect::<Vec<_>>()
    };
    assert_eq!(of(&mut app), [0, 0, 0, 0]);
    app.tap("Kinds of Borders");
    assert!(!app.shows("Inside Vertical Border"), "one cell has nothing inside");
    app.tap("Top Border");
    assert_eq!(of(&mut app), [1, 0, 0, 0]);
    app.keys("shift-down shift-right");
    app.tap("Kinds of Borders");
    app.tap("Inside Vertical Border");
    // All of the cells together have it as lines of their table.
    let inside = "<tblBorders><insideV color=\"auto\" val=\"single\" sz=\"4\" space=\"0\"/></tblBorders>";
    assert!(app.xml().contains(inside) && of(&mut app)[0] == 1, "{}", app.xml());
}

/// Names of styles that are longer than others do not move what is next to them.
#[gpui::test]
fn long_names_in_the_gallery(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    app.cx.simulate_resize(size(px(1700.0), px(900.0)));
    app.tap("All Styles");
    app.tap("Subtitle");
    let group = app.place("Styles group");
    for name in ["Subtitle", "Subtle Emphasis", "Intense Emphasis", "All Styles"] {
        let b = app.place(name);
        assert!(group.contains(&b.origin) && group.contains(&b.bottom_right()), "{name}: {b:?} in {group:?}");
    }
}
