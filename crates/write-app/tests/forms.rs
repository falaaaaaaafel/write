//! The dialogs for putting text in order and for lines and colours around it.
mod util;
use gpui::TestAppContext;
use util::*;
use write_app::act::Act;

fn written(paras: &[&str], cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    for (i, p) in paras.iter().enumerate() {
        if i > 0 {
            app.keys("enter");
        }
        for (i, part) in p.split('\t').enumerate() {
            if i > 0 {
                app.keys("ctrl-tab");
            }
            app.typed(part);
        }
    }
    app.keys("ctrl-a");
    app
}

fn choose(app: &mut App, list: &'static str, option: &'static str) {
    app.tap(list);
    app.tap(option);
}

// --- Putting text in order ----------------------------------------------------------------------

#[gpui::test]
fn paragraphs_in_order(cx: &mut TestAppContext) {
    let mut app = written(&["pear", "Apple", "fig"], cx);
    app.tap("Sort…");
    assert!(!app.shows("Then by"), "there is only one thing to go by");
    app.tap("Sort by: descending");
    app.tap("Sort");
    assert_eq!(app.text(), "pear\nfig\nApple");
    app.keys("ctrl-z");
    assert_eq!(app.text(), "pear\nApple\nfig");
    app.tap("Sort…");
    app.tap("Header row");
    app.keys("enter");
    assert_eq!(app.text(), "pear\nApple\nfig");
    app.tap("Sort…");
    app.tap("Cancel");
    assert_eq!(app.text(), "pear\nApple\nfig");
}

#[gpui::test]
fn paragraphs_by_their_fields(cx: &mut TestAppContext) {
    let rows = ["Name\tTown\tAge", "Budi\tSolo\t9", "Ana\tSolo\t31", "Citra\tBiak\t100"];
    let mut app = written(&rows, cx);
    app.tap("Sort…");
    app.tap("Header row");
    choose(&mut app, "Sort by list", "option Town");
    choose(&mut app, "Then by list", "option Age");
    // Numbers were seen in that field.
    assert_eq!(app.tree().to_string().matches("\"Number\"").count(), 1);
    app.tap("Then by: descending");
    app.tap("Sort");
    assert_eq!(app.text(), "Name\tTown\tAge\nCitra\tBiak\t100\nAna\tSolo\t31\nBudi\tSolo\t9");
    app.keys("ctrl-z");
    app.tap("Sort…");
    choose(&mut app, "Sort by list", "option Field 3");
    choose(&mut app, "Sort by type list", "option Text");
    app.tap("Sort");
    assert_eq!(app.text(), "Citra\tBiak\t100\nAna\tSolo\t31\nBudi\tSolo\t9\nName\tTown\tAge");
}

#[gpui::test]
fn fields_with_another_sign_between(cx: &mut TestAppContext) {
    let mut app = written(&["b, 2", "a, 3", "c, 1"], cx);
    app.tap("Sort…");
    app.tap("Commas");
    choose(&mut app, "Sort by list", "option Field 2");
    app.tap("Sort");
    assert_eq!(app.text(), "c, 1\nb, 2\na, 3");
}

#[gpui::test]
fn rows_in_order(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.keys("ctrl-end");
    app.run(Act::InsertTable(2, 3));
    for text in ["Fruit", "Price", "pear", "20", "apple", "9"] {
        app.typed(text);
        app.keys("tab");
    }
    app.keys("ctrl-z");
    app.tap("Table Layout tab");
    app.tap("Sort…");
    assert!(!app.shows("Commas"), "cells need no sign between them");
    choose(&mut app, "Sort by list", "option Price");
    app.tap("Sort");
    let cells = |app: &mut App| {
        app.session(|s| s.snapshot().body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>()[1..7].join(" "))
    };
    assert_eq!(cells(&mut app), "Fruit Price apple 9 pear 20");
}

#[gpui::test]
fn nothing_to_put_in_order(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.tap("Sort…");
    assert!(!app.shows("Cancel"));
    assert!(app.problem().is_some_and(|p| p.starts_with("There is nothing to sort here.")));
}

// --- Lines and colours --------------------------------------------------------------------------

fn frame(app: &mut App) {
    app.tap("Kinds of Borders");
    app.tap("Borders and Shading…");
}

fn side(name: &str, style: &str, size: u8, color: &str, space: u8) -> String {
    format!("<{name} color=\"{color}\" val=\"{style}\" sz=\"{size}\" space=\"{space}\"/>")
}

fn para(props: &str, text: &str) -> String {
    let props = if props.is_empty() { String::new() } else { format!("<pPr>{props}</pPr>") };
    format!("<p>{props}<r><t>{text}</t></r></p>")
}

#[gpui::test]
fn lines_around_a_paragraph(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    frame(&mut app);
    app.tap("Done");
    assert_eq!(app.xml(), para("", "Tide"), "nothing was asked for");
    frame(&mut app);
    app.tap("Box");
    app.tap("Double");
    choose(&mut app, "Width list", "option 1½ pt");
    app.tap("Color code");
    app.typed("C00000");
    app.tap("Bottom");
    app.tap("Left");
    app.tap("Left");
    app.tap("Done");
    let thin = |name, space| side(name, "single", 4, "auto", space);
    let props =
        format!("<pBdr>{}{}{}</pBdr>", thin("top", 1), side("bottom", "double", 12, "C00000", 1), thin("right", 4));
    assert_eq!(app.xml(), para(&props, "Tide"));
    // A colour that is not one draws nothing. The caret goes to it, so that it can be put right.
    frame(&mut app);
    app.tap("None");
    app.tap("Color code");
    app.typed("12z");
    app.tap("Bottom");
    app.keys("ctrl-a");
    app.typed("12A0C8");
    app.tap("Bottom");
    app.tap("Done");
    let under = format!("<pBdr>{}</pBdr>", side("bottom", "single", 4, "12A0C8", 1));
    assert_eq!(app.xml(), para(&under, "Tide"));
    app.keys("ctrl-z");
    // The dialog shows what there is, and “None” takes it all away.
    frame(&mut app);
    app.tap("None");
    app.tap("Done");
    assert_eq!(app.xml(), para("", "Tide"));
    app.keys("ctrl-z ctrl-z");
    assert!(!app.session(|s| s.can_undo() && s.snapshot().body().paras()[0].props.has("pBdr")), "each is one step");
}

#[gpui::test]
fn a_box_and_a_colour_for_letters(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.keys("ctrl-home shift-right");
    frame(&mut app);
    assert!(!app.shows("Bottom"), "letters only have a whole box");
    app.tap("Box");
    app.tap("Shading");
    app.tap("Accent 1, Lighter 80%");
    app.tap("Done");
    let xml = app.xml();
    assert!(xml.starts_with(&format!("<p><r><rPr>{}<shd ", side("bdr", "single", 4, "auto", 0))), "{xml}");
    assert!(xml.contains("fill=\"CAD4F5\"") && xml.ends_with("<r><t>ide</t></r></p>"), "{xml}");
    // The same words can be left alone for their paragraph.
    frame(&mut app);
    app.tap("Paragraph");
    app.tap("Top");
    app.tap("Shading");
    app.tap("Color code");
    app.typed("FFFF00");
    app.tap("Done");
    let props = format!("<pBdr>{}</pBdr><shd fill=\"FFFF00\"", side("top", "single", 4, "auto", 1));
    assert!(app.xml().starts_with(&format!("<p><pPr>{props}")), "{}", app.xml());
    // A colour that cannot be read is said to be wrong.
    frame(&mut app);
    app.tap("Shading");
    app.tap("Color code");
    app.keys("ctrl-a");
    app.typed("yellow");
    app.tap("Done");
    assert!(app.shows("wrong") && app.shows("Cancel"));
}

#[gpui::test]
fn lines_between_cells(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.keys("ctrl-end");
    app.run(Act::InsertTable(2, 2));
    app.tap("Home tab");
    app.keys("shift-down shift-right");
    frame(&mut app);
    app.tap("None");
    app.tap("Inside Vertical");
    app.tap("Shading");
    app.tap("Green");
    app.tap("Done");
    let xml = app.xml();
    // The line that stays is the one that the style of the table has there.
    let gone = ["top", "left", "bottom", "right", "insideH"].map(|s| format!("<{s} val=\"none\"/>")).concat();
    assert!(xml.contains(&format!("<tblBorders>{gone}</tblBorders>")), "{xml}");
    assert_eq!(xml.matches("fill=\"00B050\"").count(), 4, "{xml}");
}
