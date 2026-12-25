//! Marks for indexes and tables of authorities, and those lists themselves, in the window.
mod util;
use gpui::TestAppContext;
use util::*;

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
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

/// What a dialog shows beforehand.
fn preview(app: &mut App) -> String {
    labels(app, "Note").into_iter().next().unwrap_or_default()
}

fn fill(app: &mut App, name: &'static str, text: &str) {
    app.tap(name);
    app.keys("ctrl-a");
    app.typed(text);
}

/// The codes of all fields, as they come in the document.
fn codes(app: &mut App) -> Vec<String> {
    let xml = app.xml().replace("<tab/>", "<instrText>\t</instrText>");
    let parts = xml.split("fldCharType=\"begin\"").skip(1);
    let code = |part: &str| -> String {
        let part = part.split("<fldChar ").next().unwrap();
        part.split("<instrText>").skip(1).map(|t| t.split_once('<').unwrap().0).collect()
    };
    parts.map(|p| code(p).trim().replace("&quot;", "\"")).collect()
}

/// What is chosen in a dialog.
fn on(app: &mut App) -> Vec<String> {
    let tree = app.tree();
    let nodes = tree["nodes"].as_object().unwrap().values().map(|n| &n["aria"]);
    let on = nodes.filter(|n| n["role"] == "RadioButton" && n["toggled"] == "True");
    on.filter_map(|n| n["label"].as_str().map(String::from)).filter(|l| !l.starts_with("Page")).collect()
}

/// What the window says about what was just done.
fn said(app: &mut App) -> String {
    labels(app, "Status").join("; ")
}

fn choose(app: &mut App, list: &'static str, option: &'static str) {
    app.tap(leak(format!("{list} list")));
    app.tap(leak(format!("option {option}")));
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

#[gpui::test]
fn what_is_selected_goes_into_the_index(cx: &mut TestAppContext) {
    let mut app = open("mark", &p("Cats and dogs"), cx);
    app.keys("ctrl-shift-right alt-shift-x");
    assert_eq!(preview(&mut app), "Cats, 1");
    fill(&mut app, "Subentry", "siamese: blue");
    assert_eq!(preview(&mut app), "Cats; siamese; blue, 1");
    app.tap("Bold page number");
    app.tap("Mark");
    assert_eq!(codes(&mut app), ["XE \"Cats:siamese:blue\" \\b"]);
    // Nothing of it shows on the page, so the window tells.
    assert_eq!(app.text(), "Cats and dogs\n");
    assert!(said(&mut app).contains("“Cats” is marked for the index"), "{}", said(&mut app));
    // It says so for a while only.
    app.cx.executor().advance_clock(std::time::Duration::from_secs(8));
    app.cx.run_until_parked();
    assert!(said(&mut app).contains("Page 1 of 1") && !said(&mut app).contains("marked"), "{}", said(&mut app));
    app.keys("ctrl-z");
    assert_eq!(codes(&mut app), [""; 0]);
}

#[gpui::test]
fn an_entry_is_typed_where_nothing_is_selected(cx: &mut TestAppContext) {
    let mut app = open("typed", &p("Cats"), cx);
    app.tap("Mark Entry…");
    app.tap("Mark");
    assert!(app.shows("wrong"), "an entry has to say something");
    // A colon is a part of it here, as is what else has a meaning in the code.
    fill(&mut app, "Main entry", "C: a \"drive\"");
    fill(&mut app, "Sort as", "drive");
    assert!(!app.shows("Everywhere in the document"));
    app.keys("enter");
    assert_eq!(codes(&mut app), ["XE \"C\\: a \\\"drive\\\";drive\""]);
}

#[gpui::test]
fn an_entry_can_lead_to_another_or_be_about_a_range(cx: &mut TestAppContext) {
    let marked = "<w:p><w:bookmarkStart w:id=\"1\" w:name=\"part\"/><w:r><w:t>One</w:t></w:r></w:p>";
    let body =
        [marked, &p("two"), "<w:p><w:r><w:br w:type=\"page\"/><w:t>three</w:t></w:r><w:bookmarkEnd w:id=\"1\"/></w:p>"];
    let mut app = open("points", &body.concat(), cx);
    app.tap("Mark Entry…");
    fill(&mut app, "Main entry", "Felines");
    app.tap("Cross-reference");
    fill(&mut app, "Refers to", "See also Cats");
    assert_eq!(preview(&mut app), "Felines. See also Cats");
    app.tap("Mark");
    assert_eq!(codes(&mut app), ["XE \"Felines\" \\t \"See also Cats\""]);
    // The words that lead there are slanted, as they are in the index then.
    assert!(app.xml().contains("<rPr><i/>"), "{}", app.xml());
    app.tap("Mark Entry…");
    fill(&mut app, "Main entry", "Numbers");
    app.tap("Page Range");
    choose(&mut app, "Bookmark", "part");
    assert_eq!(preview(&mut app), "Numbers, 1–2");
    app.tap("Mark");
    assert!(codes(&mut app).contains(&"XE \"Numbers\" \\r part".to_string()), "{:?}", codes(&mut app));
}

#[gpui::test]
fn a_word_is_marked_everywhere(cx: &mut TestAppContext) {
    let mut app = open("all", &[p("cats, cats"), p("a dog"), p("no cats")].concat(), cx);
    app.keys("shift-right shift-right shift-right shift-right alt-shift-x");
    app.tap("Everywhere in the document");
    app.tap("Mark All");
    assert_eq!(codes(&mut app), ["XE \"cats\""; 2]);
    assert!(said(&mut app).contains("2 places are marked for the index"), "{}", said(&mut app));
    app.keys("ctrl-home shift-right shift-right shift-right shift-right alt-shift-x");
    app.tap("Everywhere in the document");
    app.tap("Mark All");
    assert!(said(&mut app).contains("There are no more places with these words to mark"), "{}", said(&mut app));
}

#[gpui::test]
fn a_file_says_what_to_mark(cx: &mut TestAppContext) {
    let row = |a: &str, b: &str| format!("<w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr>", p(a), p(b));
    let table = format!("<w:tbl><w:tblPr/><w:tblGrid/>{}{}</w:tbl><w:p/>", row("cat", "Animals:Cats"), row("oak", ""));
    let folder = Folder::new("auto");
    let (list, empty) = (folder.document("list.docx", &table), folder.document("empty.docx", &p("cat")));
    let strange =
        folder.document("strange.docx", &format!("<w:tbl><w:tblPr/><w:tblGrid/>{}</w:tbl><w:p/>", row("emu", "")));
    let file = folder.document("a.docx", &p("A cat in an oak"));
    let mut app = start(Some(file), cx);
    app.widen();
    app.tap("References tab");
    app.tap("Mark from File…");
    app.cx.simulate_path_prompt_response(|_| Some(vec![list]));
    app.cx.run_until_parked();
    assert_eq!(codes(&mut app), ["XE \"Animals:Cats\"", "XE \"oak\""]);
    assert!(said(&mut app).contains("2 places are marked for the index"), "{}", said(&mut app));
    // Words that the text does not have, or has marked by now, are no reason for an error.
    app.tap("Mark from File…");
    app.cx.simulate_path_prompt_response(|_| Some(vec![strange]));
    app.cx.run_until_parked();
    assert!(said(&mut app).contains("There are no more places with these words to mark"), "{}", said(&mut app));
    assert_eq!(app.problem(), None);
    app.tap("Mark from File…");
    app.cx.simulate_path_prompt_response(|_| Some(vec![empty]));
    app.cx.run_until_parked();
    assert!(app.problem().unwrap().contains("table"), "{:?}", app.problem());
}

/// Some paragraphs with marks for the index.
fn marked(words: &[&str]) -> String {
    let mark = |w: &&str| {
        format!(
            "<w:p><w:r><w:t>{w}</w:t></w:r><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> XE \"{w}\" </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>"
        )
    };
    words.iter().map(mark).collect()
}

#[gpui::test]
fn an_index_is_made_to_measure(cx: &mut TestAppContext) {
    let mut app = open("index", &(marked(&["pear", "apple", "avocado"]) + "<w:p/>"), cx);
    app.keys("ctrl-end");
    app.tap("Insert Index…");
    assert_eq!(preview(&mut app), "apple, 1; avocado, 1; pear, 1");
    app.tap("Letters");
    assert_eq!(preview(&mut app), "A; apple, 1; avocado, 1; P; pear, 1");
    app.tap("Page numbers at the right");
    assert_eq!(preview(&mut app), "A; apple 1; avocado 1; P; pear 1");
    app.tap("Dots");
    app.tap("3 columns");
    app.tap("Insert");
    assert_eq!(codes(&mut app).last().unwrap(), "INDEX \\e \"\t\" \\h \"A\" \\c \"3\"");
    assert!(app.text().contains("A\napple\t1\navocado\t1\nP\npear\t1"), "{:?}", app.text());
    assert!(app.xml().contains("leader=\"dot\""));
    // What is asked of it next begins with how it is.
    app.keys("up");
    app.tap("Change Index…");
    assert_eq!(on(&mut app), ["Indented", "3 columns", "Letters", "Dots"]);
    app.tap("Run-in");
    app.tap("1 column");
    app.tap("Change");
    assert_eq!(codes(&mut app).last().unwrap(), "INDEX \\h \"A\" \\r \\c \"1\"");
}

#[gpui::test]
fn an_index_in_a_cell_has_no_columns_to_choose(cx: &mut TestAppContext) {
    let cell = "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"5000\"/></w:tblGrid><w:tr><w:tc><w:tcPr/><w:p/></w:tc></w:tr></w:tbl>";
    let mut app = open("cell", &(cell.to_string() + &marked(&["pear"])), cx);
    app.keys("ctrl-home");
    app.tap("Insert Index…");
    assert_eq!(preview(&mut app), "pear, 1");
    assert_eq!(on(&mut app), ["Indented", "Nothing"]);
    app.tap("Insert");
    assert_eq!(codes(&mut app), ["INDEX", "XE \"pear\""]);
}

#[gpui::test]
fn a_mark_is_changed_from_the_menu(cx: &mut TestAppContext) {
    let mut app = open("menu", &marked(&["pear"]), cx);
    app.keys("end shift-f10");
    app.tap("Edit Mark “pear”…");
    assert_eq!(preview(&mut app), "pear, 1");
    fill(&mut app, "Main entry", "Pears");
    app.tap("Italic page number");
    app.tap("Change");
    assert_eq!(codes(&mut app), ["XE \"Pears\" \\i"]);
    app.keys("shift-f10");
    app.tap("Delete Mark “Pears”");
    assert_eq!((codes(&mut app), app.text()), (vec![], "pear\n".into()));
}

#[gpui::test]
fn the_index_is_kept_up_to_date_and_goes(cx: &mut TestAppContext) {
    let mut app = open("update", &(marked(&["pear"]) + "<w:p/>"), cx);
    app.keys("ctrl-end");
    app.tap("Insert Index…");
    app.tap("Insert");
    app.keys("up shift-f10");
    app.tap("Change Index…");
    app.tap("Blank Lines");
    app.tap("Change");
    app.keys("shift-f10");
    app.tap("Remove Index");
    assert_eq!(codes(&mut app), ["XE \"pear\""]);
}

/// A field with a line that is out of date, in one paragraph.
fn old(code: &str) -> String {
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let begin = format!("{}<w:r><w:instrText>{code}</w:instrText></w:r>{}", mark("begin"), mark("separate"));
    format!("<w:p>{begin}<w:r><w:t>Old</w:t></w:r>{}</w:p><w:p/>", mark("end"))
}

#[gpui::test]
fn a_list_of_another_time_is_brought_up_to_date(cx: &mut TestAppContext) {
    let case = "<w:p><w:r><w:t>law</w:t></w:r><w:fldSimple w:instr=\" TA \\l &quot;law&quot; \\c 1 \"/></w:p>";
    for (body, press, now) in [
        (marked(&["pear"]) + &old("INDEX"), "Update Index", "pear, 1"),
        (case.to_string() + &old("TOA \\c 1"), "Update Authorities", "law\t1"),
    ] {
        let mut app = open("old", &body, cx);
        app.keys("down");
        assert!(app.text().contains("Old"));
        app.tap(press);
        assert!(app.text().contains(now) && !app.text().contains("Old"), "{press}: {:?}", app.text());
        // The menu has it too, under the name of the list.
        app.keys("ctrl-z shift-f10");
        assert!(app.text().contains("Old"), "{press}: {:?}", app.text());
        app.tap(if press == "Update Index" { press } else { "Update Table" });
        assert!(!app.text().contains("Old"), "{press}: {:?}", app.text());
    }
}

#[gpui::test]
fn a_citation_can_be_changed(cx: &mut TestAppContext) {
    let look = "<w:p><w:r><w:rPr><w:i/></w:rPr><w:t>Doe v. Roe</w:t></w:r><w:r><w:t>, 12</w:t></w:r></w:p><w:p/>";
    let mut app = open("case", look, cx);
    app.keys("shift-end alt-shift-i");
    fill(&mut app, "Short citation", "Doe");
    app.tap("Mark");
    assert_eq!(codes(&mut app), ["TA \\l \"Doe v. Roe, 12\" \\s \"Doe\" \\c 1"]);
    app.keys("end shift-f10");
    app.tap("Edit Mark “Doe”…");
    // It begins with what the mark says.
    assert!(!app.shows("Everywhere in the document"));
    fill(&mut app, "Short citation", "Doe case");
    choose(&mut app, "Category", "Treatises");
    app.tap("Change");
    assert_eq!(codes(&mut app), ["TA \\l \"Doe v. Roe, 12\" \\s \"Doe case\" \\c 5"]);
    // The table has it slanted as in the text, or plain.
    for slanted in [true, false] {
        app.keys("ctrl-end");
        app.tap("Table of Authorities…");
        if !slanted {
            app.tap("Original formatting");
        }
        app.tap("Insert");
        let xml = app.xml();
        let row = xml.rfind("Doe v. Roe").map(|at| &xml[..at]).unwrap();
        assert_eq!(row[row.rfind("<r>").unwrap()..].contains("<i/>"), slanted, "{xml}");
        app.keys("ctrl-z");
    }
}

#[gpui::test]
fn a_court_case_goes_into_the_table(cx: &mut TestAppContext) {
    let long = "Baldwin v. Alberti, 58 Wn. 2d 243 (1961)";
    let mut app = open("cases", &[p(long), p("As Baldwin v. Alberti says"), p("A law"), "<w:p/>".into()].concat(), cx);
    app.keys("shift-end alt-shift-i");
    fill(&mut app, "Short citation", "Baldwin v. Alberti");
    app.tap("Everywhere in the document");
    app.tap("Mark All");
    let first = format!("TA \\l \"{long}\" \\s \"Baldwin v. Alberti\" \\c 1");
    assert_eq!(codes(&mut app), [first.as_str(), "TA \\s \"Baldwin v. Alberti\""]);
    assert!(said(&mut app).contains("2 places are marked for the table of authorities"), "{}", said(&mut app));
    // One that is known already only has to be named.
    app.keys("ctrl-home down down shift-end alt-shift-i");
    app.tap("row Baldwin v. Alberti");
    assert!(!app.shows("Category list"), "what it is was said already");
    app.keys("escape alt-shift-i");
    choose(&mut app, "Category", "Statutes");
    app.tap("Mark");
    assert_eq!(codes(&mut app)[2], "TA \\l \"A law\" \\s \"A law\" \\c 2");
    app.keys("ctrl-end");
    app.tap("Table of Authorities…");
    assert_eq!(preview(&mut app), format!("Cases; {long} 1; Statutes; A law 1"));
    app.tap("Insert");
    let tables: Vec<String> = codes(&mut app).into_iter().filter(|c| c.starts_with("TOA")).collect();
    assert_eq!(tables, ["TOA \\h \\c \"1\" \\p", "TOA \\h \\c \"2\" \\p"]);
    assert!(app.text().contains(&format!("Cases\n{long}\t1\n")), "{:?}", app.text());
    // Each of the tables is changed by itself.
    app.keys("up");
    app.tap("Table of Authorities…");
    app.tap("Passim for five pages or more");
    app.tap("Change");
    let tables = codes(&mut app).into_iter().filter(|c| c.starts_with("TOA") && !c.contains("\\p")).count();
    assert_eq!(tables, 1);
}
