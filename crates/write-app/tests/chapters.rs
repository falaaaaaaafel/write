//! Chapter numbers in the window: the list of schemes, and the dialog that pairs levels with styles.
mod util;
use gpui::TestAppContext;
use util::*;

const LIST: &str = "Kinds of Multilevel Lists";

/// A document with a chapter, a part of it and some text.
fn thesis(cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    for (style, text) in [("Heading 1", "Start"), ("Heading 2", "Aim"), ("Normal", "Words"), ("Heading 1", "End")] {
        if text != "Start" {
            app.keys("enter");
        }
        app.tap("All Styles");
        app.tap(style);
        app.typed(text);
    }
    app
}

/// What stands in front of each paragraph.
fn numbers(app: &mut App) -> Vec<String> {
    app.session(|s| {
        let labels = s.layout().formats.labels(s.snapshot().body());
        let text = |id| labels.get(id).map_or(String::new(), |l| l.text.clone());
        s.snapshot().body().paras().iter().map(|p| text(&p.id)).collect()
    })
}

/// What a level says in the dialog: its number and its style.
fn level(app: &mut App, name: &str) -> String {
    let tree = app.tree();
    let labels = tree["nodes"].as_object().unwrap().values().filter_map(|n| n["aria"]["label"].as_str());
    labels.filter_map(|l| l.strip_prefix(name)?.strip_prefix(", ")).next().unwrap_or_else(|| panic!("no {name}")).into()
}

fn fill(app: &mut App, name: &'static str, text: &str) {
    app.tap(name);
    app.keys("ctrl-a");
    app.typed(text);
}

fn pick(app: &mut App, list: &'static str, option: &'static str) {
    app.tap(list);
    app.tap(option);
}

#[gpui::test]
fn a_scheme_is_two_presses_away(cx: &mut TestAppContext) {
    let mut app = thesis(cx);
    app.tap(LIST);
    app.tap("Chapters BAB I, 1.1");
    assert_eq!(numbers(&mut app), ["BAB I", "1.1", "", "BAB II"]);
    // The one there is has a mark.
    app.tap(LIST);
    let tree = app.tree();
    let nodes = tree["nodes"].as_object().unwrap().values().map(|n| &n["aria"]);
    let on: Vec<_> = nodes.filter(|n| n["toggled"] == "True" && n["role"] == "MenuItemRadio").collect();
    assert_eq!(on.len(), 1, "{on:?}");
    assert_eq!(on[0]["label"], "Chapters BAB I, 1.1");
    app.tap("No Chapter Numbers");
    assert_eq!(numbers(&mut app), ["", "", "", ""]);
}

#[gpui::test]
fn each_level_is_set_in_one_place(cx: &mut TestAppContext) {
    let mut app = thesis(cx);
    app.tap(LIST);
    app.tap("Customize Chapter Numbers…");
    // It begins with a scheme, and shows it before anything is changed.
    assert_eq!(level(&mut app, "Level 2"), "1.1 Heading 2");
    fill(&mut app, "Number text", "Part %1:");
    assert_eq!(level(&mut app, "Level 1"), "Part 1: Heading 1");
    pick(&mut app, "Number style list", "option A, B, C, …");
    assert_eq!(level(&mut app, "Level 1"), "Part A: Heading 1");
    fill(&mut app, "Start at", "3");

    app.tap("Level 2");
    fill(&mut app, "Number text", "§ ");
    app.keys("end");
    app.tap("Insert the number of level 2");
    pick(&mut app, "Begin again list", "option Never");
    app.tap("Level 3");
    pick(&mut app, "Style list", "option No style");
    app.tap("Done");
    assert_eq!(numbers(&mut app), ["Part C:", "§ 1", "", "Part D:"]);
    let list = app.part("word/numbering.xml");
    assert!(list.contains("<w:lvlRestart w:val=\"0\"/>"), "{list}");
    assert!(!list.contains("<w:pStyle w:val=\"Heading3\"/>"));
    app.keys("ctrl-z");
    assert_eq!(numbers(&mut app), ["", "", "", ""], "all of it is one step");
}

#[gpui::test]
fn digits_places_and_what_follows(cx: &mut TestAppContext) {
    let mut app = thesis(cx);
    app.tap(LIST);
    app.tap("Chapters BAB I, 1.1");
    app.tap(LIST);
    app.tap("Customize Chapter Numbers…");
    app.tap("Level 2");
    assert_eq!(level(&mut app, "Level 2"), "1.1 Heading 2");
    app.tap("Only digits");
    assert_eq!(level(&mut app, "Level 2"), "I.1 Heading 2");
    fill(&mut app, "Number position", "36pt");
    fill(&mut app, "Text position", "72pt");
    pick(&mut app, "Followed by list", "option Space");
    app.tap("Right");
    app.tap("Done");
    let list = app.part("word/numbering.xml");
    let want = "<w:suff w:val=\"space\"/><w:lvlText w:val=\"%1.%2\"/><w:lvlJc w:val=\"right\"/><w:pPr><w:ind w:left=\"1440\" w:hanging=\"720\"/></w:pPr>";
    assert!(list.contains(want), "{list}");
    assert_eq!(numbers(&mut app), ["BAB I", "I.1", "", "BAB II"]);
}

#[gpui::test]
fn levels_are_reached_with_the_keys(cx: &mut TestAppContext) {
    let mut app = thesis(cx);
    app.tap(LIST);
    app.tap("Customize Chapter Numbers…");
    app.tap("Level 1");
    app.keys("down down");
    fill(&mut app, "Number text", "%3)");
    assert_eq!(level(&mut app, "Level 3"), "1) Heading 3");
    // What is wrong is said, and the dialog stays.
    fill(&mut app, "Start at", "x");
    app.keys("enter");
    assert!(app.shows("wrong") && app.shows("Level 1"));
    fill(&mut app, "Start at", "1");
    fill(&mut app, "Number text", "A very long text before the number %3");
    app.keys("enter");
    let tree = app.tree();
    let mut labels = tree["nodes"].as_object().unwrap().values().filter_map(|n| n["aria"]["label"].as_str());
    assert!(labels.any(|l| l.starts_with("The number of level 3 is too long.")));
    app.tap("Cancel");
    assert_eq!(numbers(&mut app), ["", "", "", ""]);
}

#[gpui::test]
fn a_style_has_one_level(cx: &mut TestAppContext) {
    let mut app = thesis(cx);
    app.tap(LIST);
    app.tap("Customize Chapter Numbers…");
    pick(&mut app, "Style list", "option Heading 2");
    assert_eq!(level(&mut app, "Level 1"), "1 Heading 2");
    assert_eq!(level(&mut app, "Level 2"), "1.1 No style");
    app.tap("Done");
    assert_eq!(numbers(&mut app), ["", "1", "", ""]);
}

#[gpui::test]
fn a_list_in_the_text_can_be_defined(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("One");
    app.tap(LIST);
    app.tap("Define Multilevel List…");
    fill(&mut app, "Number text", "Item %1");
    app.tap("Done");
    assert_eq!(numbers(&mut app), ["Item 1"]);
    // The next time the dialog is about that list.
    app.tap(LIST);
    app.tap("Define Multilevel List…");
    assert_eq!(level(&mut app, "Level 1"), "Item 1 Text");
}

#[gpui::test]
fn page_numbers_tell_the_chapter(cx: &mut TestAppContext) {
    let mut app = thesis(cx);
    app.tap("Insert tab");
    app.tap("Page Number");
    app.tap("Format Page Numbers…");
    assert!(!app.shows("Separator"));
    app.tap("Include chapter number");
    // Without numbers in front of the headings, there is nothing to tell yet.
    let hint = "Heading 1 has no number yet. Choose chapter numbers under Home, Multilevel List.";
    assert!(app.tree().to_string().contains(hint));
    app.tap("Done");
    let label = |app: &mut App| app.session(|s| s.layout().pages[0].label.clone());
    assert_eq!(label(&mut app), "1");
    app.tap("Home tab");
    app.tap(LIST);
    app.tap("Chapters BAB I, 1.1");
    assert_eq!(label(&mut app), "I-1");
    assert!(app.part("word/document.xml").contains("<w:pgNumType w:chapStyle=\"1\"/>"));
    app.tap("Insert tab");
    app.tap("Page Number");
    app.tap("Format Page Numbers…");
    assert!(!app.tree().to_string().contains("has no number yet"));
    pick(&mut app, "Chapter starts with list", "option Heading 2");
    pick(&mut app, "Separator list", "option En dash (–)");
    app.tap("Done");
    assert_eq!(label(&mut app), "1.1–1");
    app.tap("Page Number");
    app.tap("Format Page Numbers…");
    app.tap("Include chapter number");
    app.tap("Done");
    assert_eq!(label(&mut app), "1");
    assert!(!app.part("word/document.xml").contains("pgNumType"));
}

#[gpui::test]
fn looking_at_the_levels_changes_nothing(cx: &mut TestAppContext) {
    let mut app = thesis(cx);
    app.tap(LIST);
    app.tap("Chapters BAB I, 1.1");
    let before = app.part("word/numbering.xml");
    app.tap(LIST);
    app.tap("Customize Chapter Numbers…");
    // The styles of the deepest levels are not among those that are offered elsewhere.
    app.tap("Level 7");
    app.tap("Level 8");
    assert_eq!(level(&mut app, "Level 7"), "1.1.1.1.1.1.1 Heading 7");
    pick(&mut app, "Style list", "option Heading 9");
    pick(&mut app, "Style list", "option Heading 8");
    assert_eq!(level(&mut app, "Level 8"), "1.1.1.1.1.1.1.1 Heading 8");
    app.tap("Cancel");
    app.tap(LIST);
    app.tap("Customize Chapter Numbers…");
    for l in ["Level 7", "Level 8", "Level 9", "Level 1"] {
        app.tap(l);
    }
    app.tap("Done");
    assert_eq!(app.part("word/numbering.xml"), before);
}

#[gpui::test]
fn what_looks_like_another_format_stays(cx: &mut TestAppContext) {
    // Three formats that look the same for small numbers, and a text with a sign that the dialog uses too.
    let lvl = |l: usize, format: &str, text: &str| {
        format!(
            "<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/><w:lvlText w:val=\"{text}\"/>\
             <w:lvlJc w:val=\"left\"/></w:lvl>"
        )
    };
    let levels = lvl(0, "bahtText", "① %1.") + &lvl(1, "hex", "%2.") + &lvl(2, "decimal", "%3.");
    let list = format!(
        "<w:abstractNum w:abstractNumId=\"4\"><w:multiLevelType w:val=\"multilevel\"/>{levels}</w:abstractNum>\
         <w:num w:numId=\"7\"><w:abstractNumId w:val=\"4\"/></w:num>"
    );
    let folder = Folder::new("what_looks_like_another_format_stays");
    let item = "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"7\"/></w:numPr></w:pPr></w:p>";
    let file = folder.document("book.docx", item);
    let mut p = write_doc::package::Package::read(&std::fs::read(&file).unwrap()).unwrap();
    let ns = write_doc::xml::namespace("w").unwrap();
    let mime = "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";
    let xml = format!("<w:numbering xmlns:w=\"{ns}\">{list}</w:numbering>");
    let part = p.add_part("word/numbering", "xml", mime, xml.into_bytes()).unwrap();
    p.add_rel("word/document.xml", "numbering", &part, false).unwrap();
    std::fs::write(&file, p.write().unwrap()).unwrap();

    let mut app = start_in(folder, Some(file), cx);
    let kept = |app: &mut App| app.session(|s| s.snapshot().numbering.get("abstractNum:4").unwrap().to_string());
    let before = kept(&mut app);
    app.tap(LIST);
    app.tap("Define Multilevel List…");
    app.tap("Level 2");
    app.tap("Level 3");
    app.tap("Level 1");
    app.tap("Done");
    assert_eq!(kept(&mut app), before);
}

#[gpui::test]
fn a_screen_reader_follows_the_levels(cx: &mut TestAppContext) {
    let mut app = thesis(cx);
    app.tap(LIST);
    app.tap("Customize Chapter Numbers…");
    app.tap("Level 2");
    app.keys("down");
    let tree = app.tree();
    let here = tree["active_descendant_focus"].to_string();
    let label = tree["nodes"][here.trim_matches('"')]["aria"]["label"].to_string();
    assert!(label.contains("Level 3"), "{here} {label}");
}
