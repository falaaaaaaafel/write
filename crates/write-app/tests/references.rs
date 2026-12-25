//! Tables of contents, captions, references and links in the window.
mod util;
use gpui::{Modifiers, MouseButton, MouseMoveEvent, Pixels, Point, TestAppContext};
use util::*;

/// A chapter with two parts, one with a style and one with a level of its own, and another chapter.
fn book() -> String {
    let p = |look: &str, text: &str| format!("<w:p><w:pPr>{look}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>");
    let head = |level: usize| match level {
        1 => "<w:pStyle w:val=\"Heading1\"/>".to_string(),
        _ => format!("<w:outlineLvl w:val=\"{}\"/>", level - 1),
    };
    p("", "before") + &p(&head(1), "One") + &p(&head(2), "Detail") + &p(&head(3), "Point") + &p(&head(1), "Two")
}

fn open(name: &str, body: &str, cx: &mut TestAppContext) -> App {
    let folder = Folder::new(name);
    let file = folder.document("a.docx", body);
    let mut app = start(Some(file), cx);
    app.widen();
    app.tap("References tab");
    app
}

/// The labels of what has a role in the window.
fn labels(app: &mut App, role: &str) -> Vec<String> {
    let tree = app.tree();
    let nodes = tree["nodes"].as_object().unwrap().values().map(|n| &n["aria"]);
    nodes.filter(|n| n["role"] == role).filter_map(|n| n["label"].as_str().map(String::from)).collect()
}

/// What a dialog shows of the table that it would make.
fn preview(app: &mut App) -> String {
    labels(app, "Note").into_iter().next().unwrap_or_default()
}

fn fill(app: &mut App, name: &'static str, text: &str) {
    app.tap(name);
    app.keys("ctrl-a");
    app.typed(text);
}

/// The code of the first field of a document.
fn code(app: &mut App) -> String {
    let xml = app.xml();
    let (_, rest) = xml.split_once("<instrText>").unwrap_or_else(|| panic!("{xml}"));
    rest.split_once('<').unwrap().0.trim().into()
}

#[gpui::test]
fn a_table_of_contents_is_two_presses_away(cx: &mut TestAppContext) {
    let mut app = open("contents", &book(), cx);
    app.keys("down");
    app.tap("Table of Contents");
    app.tap("Contents with a Title");
    let all = "before\nContents\nOne\t1\nDetail\t1\nPoint\t1\nTwo\t1\n\nOne\nDetail\nPoint\nTwo\n";
    assert_eq!(app.text(), all);
    app.keys("ctrl-z");
    assert_eq!(app.text(), "before\nOne\nDetail\nPoint\nTwo\n");
}

#[gpui::test]
fn a_table_is_made_to_measure(cx: &mut TestAppContext) {
    let mut app = open("custom", &book(), cx);
    app.tap("Table of Contents");
    app.tap("Custom Table of Contents…");
    assert_eq!(preview(&mut app), "One 1; Detail 1; Point 1; Two 1");
    fill(&mut app, "Levels", "2");
    assert_eq!(preview(&mut app), "One 1; Detail 1; Two 1");
    app.tap("Title above the table");
    app.tap("Dashes");
    app.tap("Insert");
    assert_eq!(app.text(), "One\t1\nDetail\t1\nTwo\t1\n\nbefore\nOne\nDetail\nPoint\nTwo\n");
    assert_eq!(code(&mut app), "TOC \\o \"1-2\" \\h \\z \\u");
    assert!(app.xml().contains("leader=\"hyphen\""));

    // The one that there is changes in the same dialog, which begins with what it has.
    app.keys("ctrl-home");
    app.tap("Table of Contents");
    app.tap("Change This Table…");
    assert_eq!(preview(&mut app), "One 1; Detail 1; Two 1");
    app.tap("Page numbers at the right");
    app.tap("Lines are links");
    app.tap("Change");
    assert_eq!(code(&mut app), "TOC \\o \"1-2\" \\p \" \" \\z \\u");
    assert!(app.text().starts_with("One 1\nDetail 1\nTwo 1\n"), "{:?}", app.text());
    app.tap("Table of Contents");
    app.tap("Change This Table…");
    app.tap("Show page numbers");
    app.tap("Change");
    assert!(app.text().starts_with("One\nDetail\nTwo\n"), "{:?}", app.text());

    app.tap("Table of Contents");
    app.tap("Remove This Table");
    assert!(app.text().trim_start().starts_with("before\nOne\n"), "{:?}", app.text());
}

#[gpui::test]
fn any_style_can_go_into_a_table(cx: &mut TestAppContext) {
    let mut app = open("sources", &book(), cx);
    app.tap("Table of Contents");
    app.tap("Custom Table of Contents…");
    app.tap("Sources");
    app.tap("Heading styles");
    app.tap("Paragraphs with an outline level");
    app.tap("Insert");
    assert!(labels(&mut app, "Alert")[0].starts_with("Nothing goes into the table."));
    app.tap("row Normal");
    app.tap("2");
    app.tap("Lines");
    // The others have a style or a level, but all but the headings are in the usual style.
    assert_eq!(preview(&mut app), "before 1; Detail 1; Point 1");
    app.tap("Sources");
    app.tap("Heading styles");
    app.tap("Insert");
    assert_eq!(code(&mut app), "TOC \\o \"1-3\" \\h \\z \\t \"Normal,2\"");
}

#[gpui::test]
fn paragraphs_get_a_level_for_the_table(cx: &mut TestAppContext) {
    let mut app = open("levels", &book(), cx);
    app.tap("Add Text");
    app.tap("Level 2");
    app.tap("Add Text");
    let tree = app.tree();
    let nodes = tree["nodes"].as_object().unwrap().values().map(|n| &n["aria"]);
    let on: Vec<_> = nodes.filter(|n| n["toggled"] == "True" && n["role"] == "MenuItemRadio").collect();
    assert_eq!(on.iter().map(|n| n["label"].as_str().unwrap()).collect::<Vec<_>>(), ["Level 2"]);
    app.keys("escape");
    app.keys("ctrl-end enter");
    app.tap("Table of Contents");
    app.tap("Contents without a Title");
    assert!(app.text().ends_with("before\t1\nOne\t1\nDetail\t1\nPoint\t1\nTwo\t1\n"), "{:?}", app.text());
}

#[gpui::test]
fn updating_makes_the_lines_as_their_styles_say(cx: &mut TestAppContext) {
    let mut app = open("update", &book(), cx);
    app.tap("Table of Contents");
    app.tap("Contents without a Title");
    for update in ["tap", "f9"] {
        app.keys("ctrl-home down shift-end ctrl-b");
        assert!(app.xml().contains("<b/>"));
        app.keys("ctrl-home");
        if update == "tap" {
            app.tap("Update Table")
        } else {
            app.keys("f9")
        }
        assert!(!app.xml().contains("<b/>"), "{update}: {}", app.xml());
    }
}

#[gpui::test]
fn captions_are_listed_by_their_label(cx: &mut TestAppContext) {
    let caption = |label: &str, n: usize, text: &str| {
        let t = |text: &str| format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
        let field = format!("<w:fldSimple w:instr=\"SEQ {label}\">{}</w:fldSimple>", t(&n.to_string()));
        format!("<w:p>{}{field}{}</w:p>", t(&format!("{label} ")), t(text))
    };
    let body = p("text") + &caption("Map", 1, " Coast") + &caption("Table", 1, " Tides") + &caption("Map", 2, " Reef");
    let mut app = open("figures", &body, cx);
    app.tap("Table of Figures…");
    assert_eq!(preview(&mut app), "Map 1 Coast 1; Map 2 Reef 1");
    app.tap("Captions with the label list");
    app.tap("option Table");
    assert_eq!(preview(&mut app), "Table 1 Tides 1");
    app.tap("Captions with the label list");
    app.tap("option Map");
    app.tap("Label and number in front of the text");
    app.tap("Insert");
    assert_eq!(code(&mut app), "TOC \\h \\z \\a \"Map\"");
    assert!(app.text().starts_with("Coast\t1\nReef\t1\n"), "{:?}", app.text());
}

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// The place of a letter in the window: in the nth paragraph, before the text at `at`.
fn letter(app: &mut App, n: usize, at: usize) -> Point<Pixels> {
    app.desk(|d| {
        let s = d.session().borrow();
        let id = s.snapshot().body().paras()[n].id;
        let (page, r) = s.layout().cover(id, at..at + 1)[0];
        d.in_window(page, r.x + r.w / 2.0, r.y + r.h / 2.0)
    })
}

fn link(app: &mut App) -> Option<String> {
    app.session(|s| s.link_here().map(|l| format!("{:?} {}", l.to, l.text)))
}

const CONTROL: Modifiers = Modifiers { control: true, alt: false, shift: false, platform: false, function: false };

#[gpui::test]
fn words_lead_to_an_address(cx: &mut TestAppContext) {
    let mut app = open("web", &p("see the coast"), cx);
    app.keys("ctrl-home end shift-ctrl-left ctrl-k");
    app.typed("coast.example.org");
    app.press("enter");
    assert!(app.xml().contains("<hyperlink r:id=\"rId"), "{}", app.xml());
    assert_eq!(app.text(), "see the coast\n");
    // A click with the key goes there, and one without puts the caret into the words.
    let at = letter(&mut app, 0, 11);
    app.click(at, MouseButton::Left, 1, Modifiers::default());
    assert_eq!(app.cx.opened_url(), None);
    assert_eq!(link(&mut app).unwrap(), "Address(\"https://coast.example.org\") coast");
    app.click(at, MouseButton::Left, 1, CONTROL);
    assert_eq!(app.cx.opened_url().as_deref(), Some("https://coast.example.org"));
    app.keys("ctrl-k");
    fill(&mut app, "Text", "shore");
    fill(&mut app, "Address", "ann@example.org");
    app.tap("Change");
    assert_eq!(app.text(), "see the shore\n");
    app.keys("left");
    assert_eq!(link(&mut app).unwrap(), "Address(\"mailto:ann@example.org\") shore");
    app.keys("ctrl-k");
    app.tap("Remove Link");
    assert_eq!(link(&mut app), None);
    assert_eq!(app.text(), "see the shore\n");
}

#[gpui::test]
fn words_lead_to_a_place_in_the_document(cx: &mut TestAppContext) {
    let mut app = open("inside", &book(), cx);
    app.tap("Insert tab");
    app.tap("Link…");
    app.tap("Insert");
    assert_eq!(labels(&mut app, "Alert"), ["Type an address, such as example.org, or choose a place in the document."]);
    app.tap("This Document");
    app.tap("Insert");
    assert_eq!(labels(&mut app, "Alert"), ["Choose the place in the document that the link leads to."]);
    app.tap("row Point");
    app.keys("down");
    app.press("enter");
    assert!(app.text().starts_with("Twobefore\n"), "{:?}", app.text());
    app.keys("left ctrl-k");
    let tree = app.tree();
    let on = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|n| n["aria"]["selected"] == true && n["aria"]["role"] == "ListBoxOption");
    assert_eq!(on.unwrap()["aria"]["label"], "Two");
    app.keys("escape");
    let at = letter(&mut app, 0, 1);
    app.click(at, MouseButton::Left, 1, CONTROL);
    assert_eq!(app.session(|s| s.snapshot().para(s.selection().head.para).unwrap().plain()), "Two");
}

#[gpui::test]
fn only_the_web_and_mail_are_opened(cx: &mut TestAppContext) {
    let mut app = open("schemes", &p("xy"), cx);
    for address in ["file:///usr/bin/true", "report.docx", "javascript:alert(1)", "vscode://run"] {
        app.keys("ctrl-a ctrl-k");
        app.typed(address);
        app.press("enter");
        app.keys("ctrl-home right");
        app.desk(|d| assert!(d.session().borrow().link_here().is_some()));
        app.run(write_app::act::Act::OpenLink);
        assert!(app.problem().unwrap().contains(address), "{address}: {:?}", app.problem());
        assert_eq!(app.cx.opened_url(), None);
        app.keys("ctrl-z");
    }
}

#[gpui::test]
fn a_link_says_where_it_leads(cx: &mut TestAppContext) {
    let mut app = open("tip", &p("see the coast"), cx);
    app.keys("ctrl-a ctrl-k");
    app.typed("example.org");
    app.press("enter");
    assert!(!app.shows("link"));
    let position = letter(&mut app, 0, 5);
    app.cx.simulate_event(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::default() });
    app.cx.run_until_parked();
    assert!(app.shows("link"));
    assert!(app.place("link").contains(&position));
}

#[gpui::test]
fn places_get_names(cx: &mut TestAppContext) {
    let mut app = open("names", &(p("one two") + &p("three")), cx);
    app.keys("ctrl-shift-right ctrl-shift-f5");
    app.typed("second part");
    app.press("enter");
    assert!(labels(&mut app, "Alert")[0].starts_with("The name of a bookmark"), "{:?}", labels(&mut app, "Alert"));
    fill(&mut app, "Bookmark name", "Start");
    app.press("enter");
    assert!(app.xml().contains(" name=\"Start\""), "{}", app.xml());
    app.keys("ctrl-end");
    app.tap("Insert tab");
    app.tap("Bookmark…");
    app.typed("End");
    app.press("enter");
    let names = |app: &mut App| labels(app, "ListBoxOption");
    app.tap("Bookmark…");
    let mut all = names(&mut app);
    all.sort();
    assert_eq!(all, ["End", "Start"]);
    app.tap("row Start");
    app.tap("Go To");
    assert_eq!(app.chosen(), "one ");
    app.tap("Bookmark…");
    app.typed("End");
    app.tap("Delete");
    assert_eq!(names(&mut app), ["Start"]);
    app.tap("Place");
    app.keys("escape");
    assert!(!app.xml().contains("\"End\""));
}

/// A table with one row of two cells.
fn table() -> String {
    let cell = |text: &str| format!("<w:tc><w:tcPr><w:tcW w:w=\"2000\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>", p(text));
    let grid = "<w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>";
    format!("<w:tbl><w:tblPr/>{grid}<w:tr>{}{}</w:tr></w:tbl>", cell("a"), cell("b"))
}

/// Takes something from a list.
fn choose(app: &mut App, list: &'static str, option: &'static str) {
    app.tap(list);
    app.tap(option);
}

#[gpui::test]
fn a_table_gets_a_caption(cx: &mut TestAppContext) {
    let mut app = open("caption", &(p("before") + &table() + &p("after")), cx);
    app.keys("down");
    app.tap("Insert Caption…");
    assert_eq!(preview(&mut app), "Table 1");
    app.typed("Tides of the coast");
    assert_eq!(preview(&mut app), "Table 1 Tides of the coast");
    app.press("enter");
    assert_eq!(app.text(), "before\nTable 1 Tides of the coast\na\nb\nafter\n");
    assert_eq!(code(&mut app), "SEQ Table \\* ARABIC");
    // A label of one's own, other numbers, and a place below.
    app.keys("ctrl-end");
    app.tap("Insert Caption…");
    assert_eq!(preview(&mut app), "Table 2");
    fill(&mut app, "Label", "Map");
    app.keys("tab");
    choose(&mut app, "Number format list", "option A, B, C, …");
    app.tap("Below");
    assert_eq!(preview(&mut app), "Map A");
    app.tap("Label in front of the number");
    assert_eq!(preview(&mut app), "A");
    app.tap("Label in front of the number");
    fill(&mut app, "Text", ": Bay");
    app.tap("Insert");
    assert!(app.text().ends_with("after\nMap A: Bay"), "{:?}", app.text());
    // It is known from now on, with its numbers.
    app.tap("Insert Caption…");
    assert_eq!(preview(&mut app), "Map B");
    fill(&mut app, "Label", "Figure");
    assert_eq!(preview(&mut app), "Figure 1");
    app.tap("Include chapter number");
    assert_eq!(preview(&mut app), "Figure 0-1");
    assert!(labels(&mut app, "Status").iter().any(|l| l.starts_with("Heading 1 has no number yet.")));
    app.keys("escape");
}

#[gpui::test]
fn a_label_of_ones_own_is_offered_again(cx: &mut TestAppContext) {
    let mut app = open("labels", &(p("before") + &table() + &p("after")), cx);
    app.keys("ctrl-end");
    app.tap("Insert Caption…");
    assert_eq!(preview(&mut app), "Figure 1");
    fill(&mut app, "Label", "Bagan");
    app.tap("Insert");
    app.keys("ctrl-z");
    assert!(!app.text().contains("Bagan"));
    // No caption has it now, and it is there all the same.
    app.tap("Insert Caption…");
    assert_eq!(preview(&mut app), "Bagan 1");
    choose(&mut app, "Label list", "option Equation");
    app.tap("Insert");
    app.keys("ctrl-z");
    app.tap("Insert Caption…");
    assert_eq!(preview(&mut app), "Equation 1");
    app.tap("Label list");
    assert!(app.shows("option Bagan"));
    app.keys("escape escape");
    app.tap("Cross-reference…");
    choose(&mut app, "Refer to list", "option Bagan");
    app.keys("escape");
    app.tap("Table of Figures…");
    choose(&mut app, "Captions with the label list", "option Bagan");
    app.keys("escape");
    // Tables have a usual one of their own.
    app.keys("ctrl-home down");
    app.tap("Insert Caption…");
    assert_eq!(preview(&mut app), "Table 1");
}

#[gpui::test]
fn what_is_new_gets_its_caption_by_itself(cx: &mut TestAppContext) {
    let mut app = open("auto", &p("before"), cx);
    app.tap("Insert Caption…");
    fill(&mut app, "Label", "Tabel");
    app.tap("Above");
    app.tap("Caption new tables");
    app.keys("escape");
    app.keys("ctrl-end");
    app.run(write_app::act::Act::InsertTable(2, 1));
    assert!(app.text().starts_with("before\nTabel 1\n"), "{:?}", app.text());
    // The caret is in the table, where one goes on.
    app.keys("x");
    assert!(app.xml().contains("<tbl>") && app.text().contains("Tabel 1\nx\n"), "{:?}", app.text());
    app.tap("References tab");
    app.tap("Insert Caption…");
    app.tap("Caption new tables");
    app.keys("escape ctrl-end");
    app.run(write_app::act::Act::InsertTable(2, 1));
    assert!(!app.text().contains("Tabel 2"), "{:?}", app.text());
}

#[gpui::test]
fn a_reference_says_what_was_chosen(cx: &mut TestAppContext) {
    let seq = "<w:p><w:r><w:t xml:space=\"preserve\">Figure </w:t></w:r><w:fldSimple w:instr=\" SEQ Figure \"><w:r><w:t>1</w:t></w:r></w:fldSimple><w:r><w:t xml:space=\"preserve\"> Bay</w:t></w:r></w:p>";
    let mut app = open("reference", &(book() + seq + "<w:p/>"), cx);
    app.keys("ctrl-end");
    app.tap("Cross-reference…");
    app.tap("row Detail");
    app.tap("Insert");
    assert!(app.text().ends_with("Bay\n\nDetail"), "{:?}", app.text());
    assert!(code(&mut app).starts_with("REF _Ref"), "{}", code(&mut app));
    assert!(code(&mut app).ends_with("\\h"));
    app.typed(" on ");
    app.tap("Cross-reference…");
    app.keys("end");
    app.tap("row Two");
    choose(&mut app, "Show list", "option Page number");
    app.tap("Add “above” or “below”");
    app.tap("Insert");
    assert!(app.text().ends_with("Detail on above"), "{:?}", app.text());
    app.typed(", ");
    app.tap("Cross-reference…");
    choose(&mut app, "Refer to list", "option Figure");
    choose(&mut app, "Show list", "option Label and number");
    app.press("enter");
    assert!(app.text().ends_with("above, Figure 1"), "{:?}", app.text());
    // The next one is asked for in the same way.
    app.typed(" and ");
    app.tap("Cross-reference…");
    app.press("enter");
    assert!(app.text().ends_with("Figure 1 and Figure 1"), "{:?}", app.text());
    app.tap("Cross-reference…");
    choose(&mut app, "Refer to list", "option Bookmark");
    app.tap("Insert");
    assert_eq!(labels(&mut app, "Alert"), ["Choose the place that the reference is about."]);
}

#[gpui::test]
fn a_place_is_found_by_a_part_of_its_name(cx: &mut TestAppContext) {
    let mut app = open("find-place", &(book() + "<w:p/>"), cx);
    app.keys("ctrl-end");
    app.tap("Cross-reference…");
    assert!(app.shows("row One") && app.shows("row Detail"));
    // One can type at once.
    app.typed("dET");
    assert!(!app.shows("row One") && app.shows("row Detail"));
    app.press("enter");
    assert!(app.text().ends_with("\nDetail"), "{:?}", app.text());
    app.tap("Cross-reference…");
    app.typed("t");
    app.keys("down");
    app.press("enter");
    assert!(app.text().ends_with("\nDetailPoint"), "{:?}", app.text());
    app.tap("Cross-reference…");
    app.typed("nowhere");
    assert_eq!(labels(&mut app, "Note"), ["Nothing here has “nowhere” in it."]);
    app.press("enter");
    assert_eq!(labels(&mut app, "Alert"), ["Choose the place that the reference is about."]);
}

#[gpui::test]
fn the_menu_knows_links_and_tables(cx: &mut TestAppContext) {
    let mut app = open("menu", &(book() + &p("see")), cx);
    let at = letter(&mut app, 5, 1);
    app.click(at, MouseButton::Right, 1, Modifiers::default());
    app.tap("Link…");
    fill(&mut app, "Address", "example.org");
    app.press("enter");
    let at = letter(&mut app, 5, 5);
    app.click(at, MouseButton::Right, 1, Modifiers::default());
    app.tap("Open Link");
    assert_eq!(app.cx.opened_url().as_deref(), Some("https://example.org"));
    app.click(at, MouseButton::Right, 1, Modifiers::default());
    app.tap("Remove Link");
    assert!(!app.xml().contains("<hyperlink"));
    app.keys("ctrl-home");
    app.run(write_app::act::Act::Contents(3, false));
    app.keys("ctrl-home");
    let at = app.caret();
    app.click(at, MouseButton::Right, 1, Modifiers::default());
    assert!(app.shows("Update Table") && app.shows("Change This Table…"));
}
