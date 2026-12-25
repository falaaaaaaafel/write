//! Footnotes and endnotes in the window.
mod util;
use gpui::{Modifiers, MouseButton, MouseMoveEvent, Pixels, Point, TestAppContext};
use util::*;
use write_doc::{NoteKind, NoteRef, model::NodeId};

const NONE: Modifiers = Modifiers { control: false, alt: false, shift: false, platform: false, function: false };

fn open(name: &str, body: &str, cx: &mut TestAppContext) -> App {
    let folder = Folder::new(name);
    let file = folder.document("a.docx", body);
    let mut app = start(Some(file), cx);
    app.widen();
    app.tap("References tab");
    app
}

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

/// A section that others follow.
fn section(text: &str) -> String {
    format!("<w:p><w:pPr><w:sectPr/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// The document with what is said about its last section too.
fn setup(app: &mut App) -> String {
    app.part("word/document.xml").replace("w:", "")
}

/// What the notes of a kind say, in the order of the text.
fn said(app: &mut App, kind: NoteKind) -> Vec<String> {
    app.session(|s| s.notes(kind).iter().map(|n| s.snapshot().note_says(n).unwrap()).collect())
}

/// The first note, the paragraph that refers to it and the place of its mark there, and its own first paragraph.
fn first(app: &mut App) -> (NoteRef, NodeId, usize, NodeId) {
    app.session(|s| {
        let note = [NoteKind::Foot, NoteKind::End].into_iter().find_map(|k| s.notes(k).into_iter().next()).unwrap();
        let mark = s.snapshot().refers_to(&note).unwrap();
        let inside = s.snapshot().note(&note).unwrap().paras()[0].id;
        (note, mark.para, mark.at, inside)
    })
}

/// The place of a letter in the window.
fn letter(app: &mut App, id: NodeId, at: usize) -> Point<Pixels> {
    app.desk(|d| {
        let (page, r) = d.session().borrow().layout().cover(id, at..at + 1)[0];
        d.in_window(page, r.x + r.w / 2.0, r.y + r.h / 2.0)
    })
}

fn inside(app: &mut App) -> bool {
    app.session(|s| s.snapshot().note_with(s.selection().head.para).is_some())
}

fn choose(app: &mut App, list: &'static str, option: &'static str) {
    app.tap(list);
    app.tap(option);
}

#[gpui::test]
fn a_note_is_one_key_away(cx: &mut TestAppContext) {
    let mut app = open("keys", &(p("one two") + &p("three")), cx);
    app.keys("ctrl-right ctrl-alt-f");
    app.typed("below the page");
    assert_eq!(said(&mut app, NoteKind::Foot), ["below the page"]);
    // One goes on where one was.
    app.tap("Back to Text");
    app.keys("ctrl-end ctrl-alt-d");
    app.typed("at the end");
    assert_eq!(said(&mut app, NoteKind::End), ["at the end"]);
    // There are no notes in notes.
    app.keys("ctrl-alt-f");
    assert_eq!(said(&mut app, NoteKind::Foot).len(), 1);
    app.tap("Back to Text");
    assert!(!inside(&mut app));
    app.keys("ctrl-home");
    app.tap("Next Footnote");
    app.tap("Next Endnote");
    app.typed("!");
    assert!(app.text().ends_with("three\n!"), "{:?}", app.text());
}

#[gpui::test]
fn a_note_can_have_a_mark_of_ones_own(cx: &mut TestAppContext) {
    let mut app = open("own", &p("one"), cx);
    app.tap("Own Mark…");
    app.tap("Dagger");
    app.tap("Insert");
    app.typed("by hand");
    let xml = app.xml();
    assert!(xml.contains("<footnoteReference customMarkFollows=\"1\"") && xml.contains("<t>†</t>"), "{xml}");
    app.tap("Back to Text");
    app.tap("Own Mark…");
    app.tap("Endnote");
    app.tap("Mark");
    app.keys("ctrl-a backspace");
    app.tap("Insert");
    assert_eq!(labels(&mut app, "Alert"), ["Enter the mark, or choose one of the signs."]);
    app.typed("much too long");
    app.press("enter");
    assert_eq!(labels(&mut app, "Alert"), ["Use at most 10 characters for the mark."]);
    app.keys("ctrl-a");
    app.typed("a b");
    app.press("enter");
    assert_eq!(labels(&mut app, "Alert"), ["Write the mark without spaces."]);
    app.keys("ctrl-a");
    app.typed("a)");
    app.press("enter");
    app.typed("too");
    assert_eq!(said(&mut app, NoteKind::End), ["a) too"]);
    assert!(app.xml().contains("<t>a)</t>"));
}

fn labels(app: &mut App, role: &str) -> Vec<String> {
    let tree = app.tree();
    let nodes = tree["nodes"].as_object().unwrap().values().map(|n| &n["aria"]);
    nodes.filter(|n| n["role"] == role).filter_map(|n| n["label"].as_str().map(String::from)).collect()
}

#[gpui::test]
fn the_mouse_leads_from_a_mark_to_its_note_and_back(cx: &mut TestAppContext) {
    let mut app = open("mouse", &(p("one two") + &p("three")), cx);
    app.keys("ctrl-right ctrl-alt-f");
    app.typed("what it is");
    app.tap("Back to Text");
    let (_, para, at, own) = first(&mut app);
    let mark = letter(&mut app, para, at);
    app.cx.simulate_event(MouseMoveEvent { position: mark, pressed_button: None, modifiers: NONE });
    app.cx.run_until_parked();
    assert!(app.place("note").contains(&mark));
    app.click(mark, MouseButton::Left, 1, NONE);
    assert!(!inside(&mut app));
    app.click(mark, MouseButton::Left, 2, NONE);
    assert!(inside(&mut app));
    assert_eq!(app.chosen(), "");
    let number = letter(&mut app, own, 0);
    app.click(number, MouseButton::Left, 1, NONE);
    app.click(number, MouseButton::Left, 2, NONE);
    assert!(!inside(&mut app));
    app.typed("!");
    assert!(app.text().starts_with("one ") && app.text().contains("!two"), "{:?}", app.text());
}

#[gpui::test]
fn the_menu_at_a_mark_is_about_its_note(cx: &mut TestAppContext) {
    let mut app = open("menu", &p("one two"), cx);
    app.keys("ctrl-right ctrl-alt-f");
    app.typed("what it is");
    app.tap("Back to Text");
    let (_, para, at, _) = first(&mut app);
    let place = letter(&mut app, para, at);
    app.click(place, MouseButton::Right, 1, NONE);
    app.tap("Convert to Endnote");
    assert_eq!((said(&mut app, NoteKind::Foot).len(), said(&mut app, NoteKind::End)), (0, vec!["what it is".into()]));
    app.click(place, MouseButton::Right, 1, NONE);
    app.tap("Go to Endnote");
    assert!(inside(&mut app));
    let place = app.caret();
    app.click(place, MouseButton::Right, 1, NONE);
    app.tap("Go Back to the Text");
    assert!(!inside(&mut app));
    let place = letter(&mut app, para, at);
    app.click(place, MouseButton::Right, 1, NONE);
    app.tap("Delete Endnote");
    assert!(said(&mut app, NoteKind::End).is_empty());
    assert_eq!(app.text(), "one two\n");
}

#[gpui::test]
fn all_notes_become_of_the_other_kind(cx: &mut TestAppContext) {
    let mut app = open("convert", &(p("one") + &p("two") + &p("three")), cx);
    for (key, text) in [("ctrl-alt-f", "a"), ("ctrl-alt-d", "b"), ("ctrl-alt-f", "c")] {
        app.keys(key);
        app.typed(text);
        app.tap("Back to Text");
        app.keys("ctrl-down");
    }
    app.tap("Convert Notes");
    app.tap("Swap Footnotes and Endnotes");
    assert_eq!(
        (said(&mut app, NoteKind::Foot), said(&mut app, NoteKind::End)),
        (vec!["b".into()], vec!["a".into(), "c".into()])
    );
    app.tap("Convert Notes");
    app.tap("All Endnotes to Footnotes");
    assert_eq!(said(&mut app, NoteKind::Foot), ["a", "b", "c"]);
    app.tap("Convert Notes");
    app.tap("All Footnotes to Endnotes");
    assert_eq!(said(&mut app, NoteKind::End), ["a", "b", "c"]);
    app.keys("ctrl-z");
    assert_eq!(said(&mut app, NoteKind::Foot).len(), 3);
}

#[gpui::test]
fn notes_are_made_to_measure(cx: &mut TestAppContext) {
    let mut app = open("options", &(section("one") + &p("two")), cx);
    app.keys("ctrl-alt-f");
    app.typed("a");
    app.tap("Note Options…");
    choose(&mut app, "Place list", "option Below the text");
    choose(&mut app, "Columns list", "option Two");
    choose(&mut app, "Number format list", "option *, †, ‡, §, …");
    app.tap("Start at");
    app.keys("ctrl-a");
    app.typed("2");
    choose(&mut app, "Numbering list", "option Restart on each page");
    choose(&mut app, "Line above list", "option Full width");
    app.tap("Endnotes");
    choose(&mut app, "Place list", "option End of the section");
    choose(&mut app, "Number format list", "option A, B, C, …");
    app.tap("Done");
    let xml = setup(&mut app);
    let foot = "<footnotePr><pos val=\"beneathText\"/><numFmt val=\"chicago\"/><numStart val=\"2\"/><numRestart val=\"eachPage\"/></footnotePr>";
    assert_eq!(xml.matches(foot).count(), 2, "{xml}");
    assert_eq!(xml.matches("<endnotePr><numFmt val=\"upperLetter\"/></endnotePr>").count(), 2, "{xml}");
    assert_eq!(xml.matches("footnoteColumns").count(), 2, "{xml}");
    assert!(app.part("word/settings.xml").replace("w:", "").contains("<pos val=\"sectEnd\"/>"));
    assert!(app.part("word/footnotes.xml").replace("w:", "").contains("<continuationSeparator/>"));
    // All of it is one step.
    app.keys("ctrl-z");
    let xml = setup(&mut app);
    assert!(!xml.contains("footnotePr") && !xml.contains("endnotePr"));
    // The dialog shows what there is, and nothing changes when nothing was asked for.
    app.keys("ctrl-y");
    let was = setup(&mut app);
    app.tap("Note Options…");
    assert_eq!(app.session(|s| s.note_options(NoteKind::Foot).columns), Some(2));
    app.tap("Done");
    assert_eq!(setup(&mut app), was);
}

#[gpui::test]
fn one_section_can_have_notes_of_its_own(cx: &mut TestAppContext) {
    let mut app = open("section", &(section("one") + &p("two")), cx);
    app.tap("Note Options…");
    choose(&mut app, "Number format list", "option a, b, c, …");
    choose(&mut app, "Apply to list", "option This section");
    app.tap("Done");
    assert_eq!(setup(&mut app).matches("lowerLetter").count(), 1);
    // They stay different when only the line above is changed, which is the same for all.
    let was = setup(&mut app);
    app.tap("Note Options…");
    choose(&mut app, "Line above list", "option None");
    choose(&mut app, "Apply to list", "option Whole document");
    app.tap("Done");
    assert_eq!(setup(&mut app), was);
    // Nor does a look at them change anything.
    app.tap("Note Options…");
    app.tap("Done");
    assert_eq!(setup(&mut app), was);
    // The same for the whole document is still a change.
    app.tap("Note Options…");
    choose(&mut app, "Apply to list", "option Whole document");
    app.tap("Done");
    assert_eq!(setup(&mut app).matches("lowerLetter").count(), 2);
}

#[gpui::test]
fn a_reference_leads_to_a_note(cx: &mut TestAppContext) {
    let mut app = open("cross", &(p("one") + &p("see note ")), cx);
    app.keys("ctrl-alt-f");
    app.typed("what it is");
    app.tap("Back to Text");
    app.keys("ctrl-end");
    app.tap("Cross-reference…");
    choose(&mut app, "Refer to list", "option Footnote");
    assert!(app.shows("row 1 what it is"));
    app.tap("Insert");
    assert!(app.text().trim_end().ends_with("see note \n1"), "{:?}", app.text());
    assert!(app.xml().contains("NOTEREF _Ref"));
}
