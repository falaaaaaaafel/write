//! The headings in the pane beside the pages: going to one, folding, and working on a chapter as a whole.
mod util;
use gpui::{Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, point, px};
use util::*;

fn heading(level: usize, text: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"Heading{level}\"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn words(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// Three chapters. The first one has two parts, and the second one begins on a page of its own.
const BOOK: [(usize, &str); 9] = [
    (1, "Tides"),
    (0, "about tides"),
    (2, "Ebb"),
    (0, "about ebb"),
    (2, "Flood"),
    (3, "Bore"),
    (1, "Winds"),
    (0, "about winds"),
    (1, "Stars"),
];

fn opened(body: &str, cx: &mut TestAppContext) -> App {
    let folder = Folder::new(std::thread::current().name().unwrap_or("test"));
    // A new document has the styles that these paragraphs name.
    let file = folder.document("book.docx", body);
    start_in(folder, Some(file), cx)
}

fn book(cx: &mut TestAppContext) -> App {
    let one = |(level, text): &(usize, &str)| if *level == 0 { words(text) } else { heading(*level, text) };
    let mut app = opened(&BOOK.iter().map(one).collect::<String>(), cx);
    app.tap("Headings");
    app
}

/// The rows of the pane as a screen reader gets them: deeper ones after more dots, with `+` or `-` for those
/// that can open or fold, and with `*` around the one of the caret.
fn rows(app: &mut App) -> String {
    let tree = app.tree();
    let nodes = tree["nodes"].as_object().unwrap();
    let list = nodes.values().find(|n| n["aria"]["role"] == "Tree").expect("there is a list of headings");
    let told = |id: &serde_json::Value| {
        let n = &nodes[id.as_str().unwrap()];
        let a = &n["aria"];
        assert_eq!(a["role"], "TreeItem");
        let name = a["label"].as_str().unwrap().split(", page ").next().unwrap();
        let fold = a["expanded"].as_bool().map_or("", |e| if e { "-" } else { "+" });
        let here = if a["selected"] == true { "*" } else { "" };
        format!("{}{fold}{here}{name}{here}", ".".repeat(a["level"].as_u64().unwrap() as usize - 1))
    };
    list["children"].as_array().unwrap().iter().map(told).collect::<Vec<_>>().join(" ")
}

/// The text of the document, one word for each paragraph, with `|` at the one of the caret.
fn text(app: &mut App) -> String {
    app.session(|s| {
        let here = s.selection().head.para;
        let one = |p: &std::sync::Arc<write_doc::model::Para>| {
            let text = p.plain().replace("about ", "");
            if p.id == here { text + "|" } else { text }
        };
        let all = s.snapshot().body().paras().into_iter().map(one);
        all.filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
    })
}

fn menu(app: &mut App, row: &'static str) {
    let at = app.place(row).center();
    app.click(at, MouseButton::Right, 1, Modifiers::none());
    app.cx.run_until_parked();
}

/// Takes hold of a row and lets go of it somewhere else, as far from the top of that row as this.
fn drag(app: &mut App, row: &'static str, to: &'static str, part: f32) {
    let (from, to) = (app.place(row).center(), app.place(to));
    let to = point(to.center().x, to.top() + to.size.height * part);
    app.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    app.cx.simulate_mouse_move(from + point(px(0.0), px(6.0)), MouseButton::Left, Modifiers::none());
    app.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    app.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    app.cx.run_until_parked();
}

#[gpui::test]
fn headings_take_the_place_of_the_pages(cx: &mut TestAppContext) {
    let mut app = book(cx);
    assert_eq!(rows(&mut app), "-*Tides* .Ebb .-Flood ..Bore Winds Stars");
    let nodes = app.tree()["nodes"].clone();
    let labels: Vec<_> = nodes.as_object().unwrap().values().filter_map(|n| n["aria"]["label"].as_str()).collect();
    assert!(labels.contains(&"Winds, page 1"), "{labels:?}");
    // With numbers, a heading has the one that shows in the text.
    app.tap("Kinds of Multilevel Lists");
    app.tap("Chapters 1, 1.1");
    assert_eq!(rows(&mut app), "-*1 Tides* .1.1 Ebb .-1.2 Flood ..1.2.1 Bore 2 Winds 3 Stars");
    app.tap("Pages");
    assert!(!app.shows("Winds in the pane"));
    app.tap("Headings");
    // The next window has them too.
    app.keys("ctrl-n");
    assert_eq!(app.windows(), 2);
    let kept = std::fs::read_to_string(app.folder.at("state").join("settings.txt")).unwrap();
    assert!(kept.contains("headings on"), "{kept}");
}

#[gpui::test]
fn a_click_goes_to_a_heading(cx: &mut TestAppContext) {
    let far = words("sea") + &"<w:p/>".repeat(200);
    let mut app = opened(&(heading(1, "Near") + &far + &heading(1, "Far") + &far), cx);
    app.tap("Headings");
    app.tap("Far in the pane");
    assert_eq!(rows(&mut app), "Near *Far*");
    let desk = app.place("desk");
    let caret = app.caret();
    assert!(desk.contains(&caret) && caret.y < desk.top() + desk.size.height * 0.25, "near the top: {caret:?}");
    // What is typed next goes there.
    app.typed("Not so ");
    assert_eq!(rows(&mut app), "Near *Not so Far*");
    app.keys("ctrl-home");
    assert_eq!(rows(&mut app), "*Near* Not so Far");
}

#[gpui::test]
fn keys_go_from_heading_to_heading(cx: &mut TestAppContext) {
    let mut app = book(cx);
    app.keys("f6 f6");
    app.keys("down");
    assert_eq!(rows(&mut app), "-Tides .*Ebb* .-Flood ..Bore Winds Stars");
    app.keys("down");
    app.keys("left");
    assert_eq!(rows(&mut app), "-Tides .Ebb .+*Flood* Winds Stars");
    app.keys("down");
    assert_eq!(rows(&mut app), "-Tides .Ebb .+Flood *Winds* Stars");
    app.keys("up right right");
    assert_eq!(rows(&mut app), "-Tides .Ebb .-Flood ..*Bore* Winds Stars");
    // From a heading without any below it, to the one it is below.
    app.keys("left");
    app.keys("left left left");
    assert_eq!(rows(&mut app), "+*Tides* Winds Stars");
    app.keys("end");
    assert_eq!(rows(&mut app), "+Tides Winds *Stars*");
    app.keys("home enter");
    // The text has the keys again.
    app.typed("High ");
    assert_eq!(rows(&mut app), "+*High Tides* Winds Stars");
}

#[gpui::test]
fn chapters_fold(cx: &mut TestAppContext) {
    let mut app = book(cx);
    app.tap("Bore in the pane");
    app.tap("Collapse Flood");
    // The caret is still there, below the heading that shows.
    assert_eq!(rows(&mut app), "-Tides .Ebb .+*Flood* Winds Stars");
    assert_eq!(text(&mut app), "Tides tides Ebb ebb Flood Bore| Winds winds Stars");
    app.tap("Collapse Tides");
    assert_eq!(rows(&mut app), "+*Tides* Winds Stars");
    app.tap("Expand Tides");
    assert_eq!(rows(&mut app), "-Tides .Ebb .+*Flood* Winds Stars", "what was folded inside still is");
    menu(&mut app, "Winds in the pane");
    app.tap("Expand All");
    assert_eq!(rows(&mut app), "-Tides .Ebb .-Flood ..*Bore* Winds Stars");
    menu(&mut app, "Winds in the pane");
    app.tap("Collapse All");
    assert_eq!(rows(&mut app), "+*Tides* Winds Stars");
    menu(&mut app, "Winds in the pane");
    app.tap("Up to Level 2");
    assert_eq!(rows(&mut app), "-Tides .Ebb .+*Flood* Winds Stars");
}

#[gpui::test]
fn the_menu_works_on_a_chapter(cx: &mut TestAppContext) {
    let mut app = book(cx);
    menu(&mut app, "Flood in the pane");
    app.tap("Promote");
    assert_eq!(rows(&mut app), "-*Tides* .Ebb -Flood .Bore Winds Stars");
    menu(&mut app, "Flood in the pane");
    app.tap("Demote");
    assert_eq!(rows(&mut app), "-*Tides* .Ebb .-Flood ..Bore Winds Stars");
    menu(&mut app, "Flood in the pane");
    app.tap("Move Up");
    assert_eq!(text(&mut app), "Tides tides Flood| Bore Ebb ebb Winds winds Stars");
    menu(&mut app, "Tides in the pane");
    app.tap("Move Down");
    assert_eq!(text(&mut app), "Winds winds Tides| tides Flood Bore Ebb ebb Stars");
    menu(&mut app, "Winds in the pane");
    app.tap("Delete Heading and Content");
    assert_eq!(text(&mut app), "Tides| tides Flood Bore Ebb ebb Stars");
    menu(&mut app, "Flood in the pane");
    app.tap("Select Heading and Content");
    assert_eq!(app.chosen().trim(), "Flood\nBore");
    for (name, wanted) in [
        ("New Heading Before", "Tides tides New| Flood Bore Ebb ebb Stars"),
        ("New Heading After", "Tides tides Flood Bore New| Ebb ebb Stars"),
        ("New Subheading", "Tides tides Flood Bore New| Ebb ebb Stars"),
    ] {
        menu(&mut app, "Flood in the pane");
        app.tap(name);
        app.typed("New");
        assert_eq!(text(&mut app), wanted, "{name}");
        app.keys("ctrl-z ctrl-z");
    }
    // The button of a row opens the same menu. What cannot be done does nothing.
    app.tap("Stars in the pane");
    app.tap("Options for Stars");
    app.tap("Promote");
    app.tap("Move Down");
    app.tap("Move Up");
    assert_eq!(text(&mut app), "Stars| Tides tides Flood Bore Ebb ebb");
}

#[gpui::test]
fn a_chapter_is_dragged_with_all_below_it(cx: &mut TestAppContext) {
    let mut app = book(cx);
    drag(&mut app, "Tides in the pane", "Stars in the pane", 0.2);
    assert_eq!(text(&mut app), "Winds winds Tides| tides Ebb ebb Flood Bore Stars");
    drag(&mut app, "Winds in the pane", "Stars in the pane", 0.9);
    assert_eq!(text(&mut app), "Tides tides Ebb ebb Flood Bore Stars Winds| winds");
    drag(&mut app, "Flood in the pane", "Ebb in the pane", 0.2);
    assert_eq!(text(&mut app), "Tides tides Flood| Bore Ebb ebb Stars Winds winds");
    // Into itself there is no way.
    let now = text(&mut app);
    drag(&mut app, "Tides in the pane", "Ebb in the pane", 0.2);
    assert_eq!(text(&mut app), now);
    // Escape lets go of it.
    let (from, to) = (app.place("Winds in the pane").center(), app.place("Tides in the pane").center());
    app.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    app.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    app.keys("escape");
    app.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    app.cx.run_until_parked();
    assert_eq!(text(&mut app).replace('|', ""), now.replace('|', ""));
}

#[gpui::test]
fn keys_change_levels_and_places(cx: &mut TestAppContext) {
    let mut app = book(cx);
    // In the text they are for the selected paragraphs.
    app.keys("ctrl-home alt-shift-right");
    assert_eq!(rows(&mut app), ".*Tides* .Ebb .-Flood ..Bore Winds Stars");
    app.keys("alt-shift-left alt-shift-down");
    assert_eq!(text(&mut app), "tides Tides| Ebb ebb Flood Bore Winds winds Stars");
    app.keys("alt-shift-up");
    // In the pane they are for the whole chapter.
    app.keys("f6 f6 down down");
    app.keys("alt-shift-up");
    assert_eq!(text(&mut app), "Tides tides Flood| Bore Ebb ebb Winds winds Stars");
    app.keys("alt-shift-left");
    assert_eq!(rows(&mut app), "Tides -*Flood* .Bore .Ebb Winds Stars");
    app.keys("alt-shift-down down");
    assert_eq!(rows(&mut app), "Tides Winds -Flood .*Bore* .Ebb Stars");
    app.keys("shift-f10");
    app.tap("Demote");
    assert_eq!(rows(&mut app), "Tides Winds -Flood ..*Bore* .Ebb Stars");
}

#[gpui::test]
fn what_is_found_shows_beside_its_heading(cx: &mut TestAppContext) {
    let mut app = book(cx);
    app.keys("ctrl-f");
    app.typed("ood");
    let label = |app: &mut App, name: &str| {
        let tree = app.tree();
        let all = tree["nodes"].as_object().unwrap().values().filter(|n| n["aria"]["role"] == "TreeItem");
        let mut names = all.filter_map(|n| n["aria"]["label"].as_str());
        names.find(|l| l.starts_with(name)).unwrap().to_string()
    };
    assert_eq!(label(&mut app, "Flood"), "Flood, page 1, 1 result");
    assert_eq!(label(&mut app, "Tides"), "Tides, page 1");
    // A heading that is folded has those of all that is below it.
    app.tap("Collapse Tides");
    assert_eq!(label(&mut app, "Tides"), "Tides, page 1, 1 result");
}

#[gpui::test]
fn a_text_without_headings_says_how_to_get_one(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Tides");
    app.tap("Headings");
    app.tap("Apply Heading 1");
    assert_eq!(rows(&mut app), "*Tides*");
    app.typed("!");
    assert_eq!(app.text(), "Tides!");
}

#[gpui::test]
fn the_pane_gets_wider_and_narrower(cx: &mut TestAppContext) {
    let mut app = book(cx);
    let wide = |app: &mut App| f32::from(app.place("Tides in the pane").size.width).round();
    let (usual, edge) = (wide(&mut app), app.place("Width of the Pane").center());
    let to = edge + point(px(100.0), px(0.0));
    let pull = |app: &mut App, to| {
        app.cx.simulate_mouse_down(edge, MouseButton::Left, Modifiers::none());
        app.cx.simulate_mouse_move(edge + point(px(5.0), px(0.0)), MouseButton::Left, Modifiers::none());
        app.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    };
    pull(&mut app, to);
    assert!(wide(&mut app) > usual + 90.0);
    app.keys("escape");
    app.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    assert_eq!(wide(&mut app), usual);
    pull(&mut app, to);
    app.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    app.cx.run_until_parked();
    let kept = std::fs::read_to_string(app.folder.at("state").join("settings.txt")).unwrap();
    assert!(wide(&mut app) > usual + 90.0 && !kept.contains("pane usual"), "{kept}");
    let edge = app.place("Width of the Pane").center();
    app.click(edge, MouseButton::Left, 2, Modifiers::none());
    app.cx.run_until_parked();
    assert_eq!(wide(&mut app), usual);
    // From the pane, past what it shows, to its edge.
    app.keys("f6 f6 tab tab tab right right");
    assert_eq!(wide(&mut app), usual + 32.0);
}

/// A long text, with the list of its headings scrolled away from the caret.
fn long(cx: &mut TestAppContext) -> App {
    let mut app = opened(
        &(0..60).map(|n| heading(1, &format!("Part{n}")) + &heading(2, &format!("More{n}"))).collect::<String>(),
        cx,
    );
    app.tap("Headings");
    let position = app.place("Part1 in the pane").center();
    let delta = ScrollDelta::Lines(point(0.0, -30.0));
    app.cx.simulate_event(ScrollEvent { position, delta, ..Default::default() });
    app.cx.run_until_parked();
    assert!(!app.shows("Part0 in the pane"));
    app
}

#[gpui::test]
fn folding_leaves_the_list_where_it_is(cx: &mut TestAppContext) {
    let mut app = long(cx);
    let place = app.place("Part25 in the pane");
    app.tap("Collapse Part25");
    assert!(app.shows("Expand Part25"));
    assert_eq!(app.place("Part25 in the pane"), place);
}

#[gpui::test]
fn the_menu_of_a_heading_opens_next_to_it(cx: &mut TestAppContext) {
    let mut app = long(cx);
    app.keys("f6 f6 shift-f10");
    let (row, item) = (app.place("Part0 in the pane"), app.place("Demote"));
    assert!(item.top() > row.top() && item.top() < row.bottom() + px(200.0), "{row:?} {item:?}");
}

#[gpui::test]
fn the_edge_of_the_pane_can_be_let_go_anywhere(cx: &mut TestAppContext) {
    let mut app = book(cx);
    let wide = |app: &mut App| f32::from(app.place("Tides in the pane").size.width).round();
    let hold = |app: &mut App, from: Point<Pixels>, to: Point<Pixels>| {
        app.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        app.cx.simulate_mouse_move(from + point(px(5.0), px(5.0)), MouseButton::Left, Modifiers::none());
        app.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    };
    let edge = app.place("Width of the Pane").center();
    let ribbon = point(edge.x + px(100.0), px(60.0));
    hold(&mut app, edge, ribbon);
    app.cx.simulate_mouse_up(ribbon, MouseButton::Left, Modifiers::none());
    app.cx.run_until_parked();
    let new = wide(&mut app);
    let kept = std::fs::read_to_string(app.folder.at("state").join("settings.txt")).unwrap();
    assert!(!kept.contains("pane usual"), "{kept}");
    // Escape is about what is held now.
    let row = app.place("Winds in the pane").center();
    hold(&mut app, row, row - point(px(0.0), px(20.0)));
    app.keys("escape");
    assert_eq!(wide(&mut app), new);
}

#[gpui::test]
fn the_edge_tells_how_far_it_goes(cx: &mut TestAppContext) {
    let mut app = book(cx);
    app.cx.simulate_resize(gpui::size(px(700.0), px(700.0)));
    app.keys("f6 f6 tab tab tab end");
    let tree = app.tree();
    let edge = tree["nodes"].as_object().unwrap().values().map(|n| &n["aria"]).find(|n| n["role"] == "Splitter");
    let edge = edge.unwrap();
    assert_eq!(edge["max_numeric_value"], edge["numeric_value"], "{edge}");
}
