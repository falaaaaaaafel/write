//! What someone hears who cannot see the pages: the text, where the caret is, and what is selected.
mod util;
use gpui::{ClipboardItem, TestAppContext};
use serde_json::Value;
use util::*;
use write_app::act::Act;

/// The window as a screen reader gets it. The letters that lead to the parts are of the library.
struct Heard {
    tree: Value,
    /// The parts of the text: the number of each, and what it says.
    lines: Vec<(u64, String)>,
}

impl Heard {
    fn node(&self, name: &str) -> &Value {
        &self.tree["nodes"][name]
    }
    fn pages(&self) -> &Value {
        let nodes = self.tree["nodes"].as_object().unwrap();
        nodes.values().find(|n| n["aria"]["role"] == "MultilineTextInput").expect("the pages are told")
    }
    fn inside(&self, n: &Value) -> Vec<Value> {
        let names = n["children"].as_array().cloned().unwrap_or_default();
        names.iter().map(|c| self.node(c.as_str().unwrap()).clone()).collect()
    }
    fn runs(&self, n: &Value) -> Vec<Value> {
        if n["aria"]["role"] == "TextRun" {
            return vec![n.clone()];
        }
        self.inside(n).iter().flat_map(|n| self.runs(n)).collect()
    }
    /// All of the text in one.
    fn text(&self) -> String {
        self.lines.iter().map(|l| &*l.1).collect()
    }
    /// The role of each paragraph with its level, and its text.
    fn paras(&self) -> Vec<(String, Option<u64>, String)> {
        let say = |n: &Value| {
            let runs = self.inside(n).into_iter().filter(|r| r["aria"]["role"] == "TextRun");
            let text = runs.map(|r| r["aria"]["value"].as_str().unwrap().to_string()).collect();
            (n["aria"]["role"].as_str().unwrap().to_string(), n["aria"]["level"].as_u64(), text)
        };
        self.inside(self.pages()).iter().map(say).collect()
    }
    fn pictures(&self) -> Vec<String> {
        let all = self.inside(self.pages()).iter().flat_map(|p| self.inside(p)).collect::<Vec<_>>();
        let pictures = all.iter().filter(|n| n["aria"]["role"] == "Image");
        pictures.map(|n| n["aria"]["label"].as_str().unwrap().to_string()).collect()
    }
}

/// The tables among these nodes, with their rows, their cells and what is in them.
fn outline(h: &Heard, nodes: &[Value]) -> String {
    let one = |n: &Value| {
        let aria = &n["aria"];
        let at = |key: &str| aria[key].as_u64().map_or_else(String::new, |v| format!(" {v}"));
        let inside = || outline(h, &h.inside(n));
        let chosen = if aria["selected"] == true { " selected" } else { "" };
        match aria["role"].as_str().unwrap() {
            "Table" => format!("table{} by{} [{}]", at("row_count"), at("column_count"), inside()),
            "Row" => format!("row{} [{}]", at("row_index"), inside()),
            "Cell" => format!("cell{}{}{chosen} [{}]", at("row_index"), at("column_index"), inside()),
            "ColumnHeader" => format!("head{}{}{chosen} [{}]", at("row_index"), at("column_index"), inside()),
            "TextRun" => aria["value"].as_str().unwrap().trim_end().to_string(),
            _ => inside(),
        }
    };
    nodes.iter().map(one).collect::<Vec<_>>().join(", ")
}

fn heard(app: &mut App) -> Heard {
    let mut out = Heard { tree: app.tree(), lines: vec![] };
    out.lines = out
        .runs(out.pages())
        .into_iter()
        .map(|r| {
            let id = r["accesskit_id"].as_str().unwrap().parse().unwrap();
            (id, r["aria"]["value"].as_str().unwrap().to_string())
        })
        .collect();
    out
}

/// What is before the caret on its line and what is after it, and the selected text.
fn caret(app: &mut App) -> (String, String, String) {
    let h = heard(app);
    let chosen = app.desk(|d| d.telling().chosen()).expect("the caret is told");
    // Characters are counted here as they are in these tests: one letter each.
    let place = |p: gpui::accesskit::TextPosition| {
        let n = h.lines.iter().position(|l| l.0 == p.node.0).expect("the caret is on a line that is told");
        let before: usize = h.lines[..n].iter().map(|l| l.1.chars().count()).sum();
        (n, before + p.character_index)
    };
    let ((_, a), (n, z)) = (place(chosen.anchor), place(chosen.focus));
    let line: Vec<char> = h.lines[n].1.chars().collect();
    let (left, right) = line.split_at(chosen.focus.character_index);
    let all: Vec<char> = h.text().chars().collect();
    (left.iter().collect(), right.iter().collect(), all[a.min(z)..a.max(z)].iter().collect())
}

fn said(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.into(), b.into(), c.into())
}

#[gpui::test]
fn the_text_and_its_headings_are_told(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("The coast");
    app.keys("ctrl-alt-1 enter");
    app.typed("Ebb and flow");
    app.keys("enter enter ctrl-shift-l");
    app.typed("Dunes");
    let h = heard(&mut app);
    let want = [
        ("Heading", Some(1), "The coast\n"),
        ("Paragraph", None, "Ebb and flow\n"),
        ("Paragraph", None, "\n"),
        ("Paragraph", None, "• Dunes\n"),
    ];
    assert_eq!(h.paras(), want.map(|(role, level, text)| (role.into(), level, text.into())));
    assert_eq!(h.pages()["aria"]["label"], "Untitled");
}

#[gpui::test]
fn the_caret_and_the_selection_are_told(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb and flow");
    app.keys("enter");
    app.typed("Dunes");
    assert_eq!(caret(&mut app), said("Dunes", "\n", ""));
    app.keys("up home ctrl-right");
    assert_eq!(caret(&mut app), said("Ebb ", "and flow\n", ""));
    app.keys("shift-ctrl-right");
    assert_eq!(caret(&mut app), said("Ebb and ", "flow\n", "and "));
    app.keys("ctrl-a");
    assert_eq!(caret(&mut app).2, "Ebb and flow\nDunes");
}

/// A line that ends because it is full ends before the next one begins, though both are the same place
/// in the text.
#[gpui::test]
fn the_end_of_a_full_line_is_not_the_start_of_the_next(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed(&"tide ".repeat(40));
    app.keys("ctrl-home");
    let first = heard(&mut app).lines[0].1.clone();
    assert!(first.starts_with("tide tide") && !first.ends_with('\n'), "{first}");
    app.keys("end");
    assert_eq!(caret(&mut app), said(&first, "", ""));
    app.keys("right left");
    assert_eq!(caret(&mut app).0, "");
}

/// Readers count up to 255 characters in one piece. A line with more of them is still one line.
#[gpui::test]
fn long_lines_are_told_in_pieces(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.keys("alt-h f s 4 enter");
    let words = "ill lit ".repeat(80);
    app.typed(&words);
    app.keys("enter");
    app.typed("Dunes");
    let h = heard(&mut app);
    assert_eq!(h.text(), format!("{words}\nDunes\n"));
    assert!(h.lines.iter().all(|l| l.1.len() < 256));
    let counts: Vec<usize> = h.lines.iter().map(|l| l.1.len()).collect();
    assert!(counts[0] == 255 && counts[1] < 250, "{counts:?}");
    let place = |app: &mut App| {
        let at = app.desk(|d| d.telling().chosen()).unwrap().focus;
        (h.lines.iter().position(|l| l.0 == at.node.0).unwrap(), at.character_index)
    };
    // The place between two pieces is where the second one begins.
    app.keys("ctrl-home");
    app.keys(&["right"; 254].join(" "));
    for want in [(0, 254), (1, 0), (1, 1)] {
        heard(&mut app);
        assert_eq!(place(&mut app), want);
        app.keys("right");
    }
    app.keys("end");
    heard(&mut app);
    assert_eq!(place(&mut app), (1, counts[1]), "the end of the line");
    // A screen reader can ask for it as the end of the first one too.
    let end = gpui::accesskit::TextPosition { node: gpui::accesskit::NodeId(h.lines[0].0), character_index: 255 };
    let desk = app.shell.read_with(&app.cx, |s, _| s.desk().cloned()).unwrap().unwrap();
    desk.update(&mut app.cx, |d, cx| d.choose(&gpui::accesskit::TextSelection { anchor: end, focus: end }, cx));
    heard(&mut app);
    assert_eq!(place(&mut app), (1, 0));
}

/// Without anyone who listens, there is nothing to tell and no work for it.
#[gpui::test]
fn nothing_is_told_to_nobody(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb and flow");
    app.keys("home");
    assert_eq!(app.desk(|d| d.telling().chosen()), None);
    assert_eq!(caret(&mut app).1, "Ebb and flow\n");
}

/// A screen reader puts the caret where someone wants to go on.
#[gpui::test]
fn the_caret_goes_where_a_screen_reader_puts_it(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb and flow");
    app.keys("enter");
    app.typed("Dunes");
    let h = heard(&mut app);
    let place = |line: usize, character_index: usize| gpui::accesskit::TextPosition {
        node: gpui::accesskit::NodeId(h.lines[line].0),
        character_index,
    };
    let select = |app: &mut App, anchor, focus| {
        let desk = app.shell.read_with(&app.cx, |s, _| s.desk().cloned()).unwrap().unwrap();
        desk.update(&mut app.cx, |d, cx| d.choose(&gpui::accesskit::TextSelection { anchor, focus }, cx));
    };
    select(&mut app, place(0, 4), place(0, 7));
    assert_eq!(app.chosen(), "and");
    select(&mut app, place(1, 2), place(1, 2));
    app.typed("X");
    assert_eq!(app.text(), "Ebb and flow\nDuXnes");
}

#[gpui::test]
fn pictures_and_numbers_are_told_in_words(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Map ");
    let mut png = std::io::Cursor::new(vec![]);
    let image = image::RgbImage::from_pixel(16, 8, image::Rgb([40, 90, 160]));
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, png.into_inner());
    app.cx.write_to_clipboard(ClipboardItem::new_image(&image));
    app.run(Act::Paste);
    app.cx.run_until_parked();
    assert_eq!(heard(&mut app).text(), "Map Picture\n");
    app.tap("Alt Text…");
    app.typed("The bay from above");
    app.keys("enter");
    let h = heard(&mut app);
    assert_eq!(h.text(), "Map Picture: The bay from above\n");
    assert_eq!(h.pictures(), ["The bay from above"]);
    // The words are one step for the caret, as the picture is.
    assert!(app.session(|s| s.any_selected()));
    let chosen = app.desk(|d| d.telling().chosen()).unwrap();
    assert_eq!((chosen.anchor.character_index, chosen.focus.character_index), (4, 5));
    app.keys("end");
    let at = app.desk(|d| d.telling().chosen()).unwrap().focus.character_index;
    assert_eq!(at, 5);
    // One step can hold 255 bytes. The image itself still has all of the words.
    app.keys("shift-left");
    app.tap("Picture Format tab");
    app.tap("Alt Text…");
    let long = "a wide bay — ".repeat(30);
    app.keys("ctrl-a");
    app.typed(&long);
    app.keys("enter");
    let h = heard(&mut app);
    let text = h.text();
    assert!(text.starts_with("Map Picture: a wide bay — a wide") && text.ends_with("…\n"), "{text}");
    assert!((250..=255).contains(&(text.len() - "Map \n".len())), "{}", text.len());
    assert_eq!(h.pictures(), [long.trim_end()]);
}

/// Only what is near is told, but wherever the caret goes there is text around it.
#[gpui::test]
fn a_long_document_is_told_around_the_caret(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    for n in 0..60 {
        app.typed(&format!("Page {n}."));
        app.keys("ctrl-enter");
    }
    app.typed("The end");
    let h = heard(&mut app);
    assert!(h.text().ends_with("Page 59.\n\nThe end\n") && !h.text().contains("Page 7."), "{}", h.text());
    app.keys("ctrl-home");
    let h = heard(&mut app);
    assert!(h.text().starts_with("Page 0.") && h.text().contains("Page 5.") && !h.text().contains("The end"));
    // What is selected beyond that is told as far as it goes.
    app.keys("ctrl-a");
    assert!(caret(&mut app).2.len() > 40);
}

#[gpui::test]
fn less_is_told_around_pages_full_of_cells(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("The end");
    app.keys("ctrl-home");
    // It ends on the third page.
    app.run(Act::InsertTable(1, 120));
    app.typed("Here");
    assert_eq!(app.session(|s| s.layout().pages.len()), 3);
    let h = heard(&mut app);
    assert!(h.text().starts_with("Here") && h.text().ends_with("The end\n"));
    // Every key would have to tell more than a thousand cells.
    app.keys("ctrl-z ctrl-z");
    app.run(Act::InsertTable(10, 120));
    app.typed("Here");
    assert_eq!(app.session(|s| s.layout().pages.len()), 3);
    let h = heard(&mut app);
    assert!(h.text().starts_with("Here") && !h.text().contains("The end"), "{}", h.text());
    assert_eq!(caret(&mut app), said("Here", "\n", ""));
}

#[gpui::test]
fn a_header_is_told_while_it_is_written(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Ebb");
    app.run(Act::Margin(false));
    app.typed("Coast, page ");
    app.tap("Page Number");
    app.tap("Page Number at the Caret");
    assert_eq!(heard(&mut app).text(), "Coast, page 1\n");
    assert_eq!(caret(&mut app).1, "\n");
    app.keys("escape");
    assert_eq!(heard(&mut app).text(), "Ebb\n");
}

#[gpui::test]
fn tables_are_told_by_row_and_cell(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Tides");
    app.keys("enter");
    app.run(Act::InsertTable(2, 2));
    app.typed("Place");
    app.keys("tab");
    app.typed("High");
    app.keys("tab");
    app.typed("Bay");
    app.keys("enter");
    app.typed("and cape");
    app.run(Act::SelectCells(write_session::Unit::Row));
    let h = heard(&mut app);
    let rows = "row 0 [cell 0 0 [Place], cell 0 1 [High]], \
        row 1 [cell 1 0 selected [Bay, and cape], cell 1 1 selected []]";
    assert_eq!(outline(&h, &h.inside(h.pages())), format!("Tides, table 2 by 2 [{rows}], "));
    // The text is still one text, with the selection in it.
    assert_eq!(caret(&mut app).2, "Bay\nand cape\n");
    app.keys("ctrl-home down");
    app.tap("Table Layout tab");
    app.tap("Repeat Header Rows");
    let h = heard(&mut app);
    let all = outline(&h, &h.inside(h.pages()));
    assert!(all.contains("row 0 [head 0 0 [Place], head 0 1 [High]], row 1 [cell 1 0"), "{all}");
}

/// What the control of this kind with this name says about itself.
fn said_by(h: &Heard, role: &str, name: &str) -> Value {
    let mut nodes = h.tree["nodes"].as_object().unwrap().values().map(|n| &n["aria"]);
    let one = nodes.find(|a| a["label"] == name && a["role"] == role);
    one.unwrap_or_else(|| panic!("there is no {role} “{name}”")).clone()
}

#[gpui::test]
fn controls_and_lists_say_what_they_hold(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.run(Act::InsertTable(2, 2));
    app.run(Act::PenStyle(Some(write_doc::format::LineStyle::Dashed)));
    app.run(Act::PenWidth(2.25));
    let h = heard(&mut app);
    assert_eq!(said_by(&h, "Button", "Line Style")["value"], "Dashed");
    assert_eq!(said_by(&h, "Button", "Line Width")["value"], "2¼ pt");
    assert_eq!(said_by(&h, "Button", "Line Color")["value"], "Automatic");
    assert_eq!(said_by(&h, "Button", "Table Grid")["toggled"], "True");
    assert_eq!(said_by(&h, "Button", "Table Grid Light")["toggled"], "False");
    app.tap("Line Color");
    app.tap("Red");
    let h = heard(&mut app);
    assert_eq!(said_by(&h, "Button", "Line Color")["value"], "Red");
    app.tap("All Table Styles");
    let h = heard(&mut app);
    said_by(&h, "Menu", "All Table Styles");
    said_by(&h, "Group", "Grid Tables");
    app.keys("escape");
    app.tap("Insert tab");
    app.tap("Table");
    let h = heard(&mut app);
    said_by(&h, "MenuItemRadio", "3 columns, 1 row");
}

#[gpui::test]
fn notes_are_told_as_notes(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Tides");
    app.keys("ctrl-alt-1 ctrl-alt-f");
    app.typed("what");
    app.keys("enter");
    app.typed("it is");
    app.tap("References tab");
    app.tap("Back to Text");
    app.keys("ctrl-alt-d");
    app.typed("why");
    let h = heard(&mut app);
    let label = |n: &Value| n["aria"]["label"].as_str().unwrap_or_default().to_string();
    let one = |n: &Value| (n["aria"]["role"].as_str().unwrap().to_string(), label(n), outline(&h, &h.inside(n)));
    let all: Vec<_> = h.inside(h.pages()).iter().map(one).collect();
    let want = [
        ("Heading", "Tides footnote 1 endnote i", "Tides footnote 1 endnote i"),
        ("DocFootnote", "Endnote", "i why"),
        ("DocFootnote", "Footnote", "1 what, it is"),
    ];
    assert_eq!(all, want.map(|(role, name, text)| (role.into(), name.into(), text.into())));
}
