//! The structure layer: signs over and beside the pages that tell what they are made of.
mod util;
use gpui::{Bounds, Modifiers, MouseButton, Pixels, TestAppContext, px, size};
use util::*;
use write_app::{act::Act, spread::Zoom};
use write_doc::package::Package;

/// A document with this text and three sections: a page break is in the first, and the last two are on
/// one page. All show the header of the first.
fn three_sections(name: &str, cx: &mut TestAppContext) -> App {
    let folder = Folder::new(name);
    let mut p = Package::read(&write_doc::Document::new(write_doc::Paper::A4).save().unwrap()).unwrap();
    let head = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";
    let part = p.add_part("word/header", "xml", head, HEADER.into()).unwrap();
    let id = p.add_rel("word/document.xml", "header", &part, false).unwrap();
    let xml = String::from_utf8(p.get("word/document.xml").unwrap().to_vec()).unwrap();
    let from = xml.find("<w:body>").unwrap() + 8;
    let page = "<w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>";
    let end = |text: &str, before: &str, after: &str| {
        format!("<w:p><w:pPr><w:sectPr>{before}{page}{after}</w:sectPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
    };
    let first = format!("<w:headerReference w:type=\"default\" r:id=\"{id}\"/>");
    let body = "<w:p><w:r><w:t>Here</w:t><w:br w:type=\"page\"/></w:r></w:p>".to_string()
        + &end("one", &first, "")
        + &end("two", "", "")
        + "<w:p><w:r><w:t>three</w:t></w:r></w:p>";
    let setup = format!("<w:sectPr><w:type w:val=\"continuous\"/>{page}<w:cols w:num=\"2\"/></w:sectPr>");
    let xml = format!("{}{body}{setup}{}", &xml[..from], &xml[xml.find("</w:body>").unwrap()..]);
    p.set("word/document.xml", xml.into_bytes());
    let file = folder.at("three.docx");
    std::fs::write(&file, p.write().unwrap()).unwrap();
    start_in(folder, Some(file), cx)
}

const HEADER: &str = "<w:hdr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:p><w:r><w:t>Chapter</w:t></w:r></w:p></w:hdr>";

/// Opens a new document with this at its start.
fn open_body(name: &str, body: &str, cx: &mut TestAppContext) -> App {
    let folder = Folder::new(name);
    let mut p = Package::read(&write_doc::Document::new(write_doc::Paper::A4).save().unwrap()).unwrap();
    let xml = String::from_utf8(p.get("word/document.xml").unwrap().to_vec()).unwrap();
    let from = xml.find("<w:body>").unwrap() + 8;
    p.set("word/document.xml", format!("{}{body}{}", &xml[..from], &xml[from..]).into_bytes());
    let file = folder.at("body.docx");
    std::fs::write(&file, p.write().unwrap()).unwrap();
    start_in(folder, Some(file), cx)
}

/// Paragraphs that end sections, all on one page.
fn short_sections(name: &str, count: usize, cx: &mut TestAppContext) -> App {
    let one = |n: usize| {
        let setup = "<w:sectPr><w:type w:val=\"continuous\"/></w:sectPr>";
        format!("<w:p><w:pPr>{setup}</w:pPr><w:r><w:t>{n}</w:t></w:r></w:p>")
    };
    open_body(name, &(1..=count).map(one).collect::<String>(), cx)
}

/// The sign of a section, counted from one.
fn sign(n: usize) -> &'static str {
    format!("Section {n}").leak()
}

/// What the signs say to someone who cannot see them.
fn notes(app: &mut App) -> Vec<String> {
    let nodes = app.tree()["nodes"].as_object().unwrap().clone();
    let notes = nodes.values().filter(|n| n["aria"]["role"] == "Note");
    notes.filter_map(|n| Some(n["aria"]["label"].as_str()?.to_string())).collect()
}

/// Where the first page that shows is in the window.
fn page(app: &mut App, n: usize) -> Bounds<Pixels> {
    app.desk(|d| {
        let (w, h) = d.session().borrow().layout().pages[n].size;
        let (a, z) = (d.in_window(n, 0.0, 0.0), d.in_window(n, w, h));
        Bounds::new(a, size(z.x - a.x, z.y - a.y))
    })
}

#[gpui::test]
fn one_button_shows_what_a_document_is_made_of(cx: &mut TestAppContext) {
    let mut app = three_sections("made-of", cx);
    assert!(!app.shows("Section 1") && !app.shows("Page break"));
    app.keys("alt-w t");
    let (paper, text) = (page(&mut app, 0), app.desk(|d| d.in_window(0, 72.0, 72.0)));
    // Sections are on the left of the text, and what happens in it on the right.
    let (section, stop) = (app.place("Section 1"), app.place("Page break"));
    assert!(section.right() < text.x && stop.left() > paper.right() - px(96.0), "{section:?} {stop:?} {paper:?}");
    assert!((section.top() - text.y).abs() < px(10.0));
    app.keys("ctrl-pagedown ctrl-pagedown");
    assert_eq!(app.view().0, 2);
    for name in ["Section 2", "Section 3", "Two columns", "Section break, same page", "Header follows Section 1"] {
        assert!(app.shows(name), "{name} is missing");
    }
    assert!(app.place("Section 3").top() >= app.place("Section 2").bottom(), "one is below the other");
    assert!(!app.session(|s| s.modified()), "only the window changed");
    app.keys("ctrl-home alt-w t");
    assert!(!app.shows("Section 1") && !app.shows("Page break"));
}

#[gpui::test]
fn a_document_in_one_piece_has_little_to_show(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Hello");
    app.run(Act::Margin(false));
    app.typed("Top");
    app.run(Act::Escape);
    app.run(Act::Structure);
    assert!(app.shows("Section 1") && app.shows("Portrait"));
    // Its header cannot come from anywhere else.
    assert!(!app.shows("Header of Section 1") && !app.shows("Header follows Section 1"));
}

#[gpui::test]
fn a_header_of_the_section_itself_is_named_by_it(cx: &mut TestAppContext) {
    let mut app = three_sections("own-header", cx);
    app.run(Act::Structure);
    assert!(app.shows("Header of Section 1"));
    // While it is being written it has a sign of its own.
    app.run(Act::Margin(false));
    assert!(!app.shows("Header of Section 1") && !app.shows("Section 1") && app.shows("Header"));
}

#[gpui::test]
fn a_picture_shows_the_text_it_moves_with(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    app.run(Act::Structure);
    app.keys("ctrl-pagedown ctrl-pagedown ctrl-pagedown");
    assert!(app.shows("Moves with this text"));
    // The last page of the sample lies on its side.
    app.keys("ctrl-pagedown");
    assert!(app.shows("Section 5") && app.shows("Landscape"));
}

#[gpui::test]
fn a_click_on_a_sign_goes_to_the_text_beside_it(cx: &mut TestAppContext) {
    let mut app = three_sections("sign-click", cx);
    app.run(Act::Structure);
    let at = app.place("Page break").center();
    app.click(at, MouseButton::Left, 1, Modifiers::none());
    app.typed("!");
    assert!(app.text().starts_with("Here!"), "{}", app.text());
}

#[gpui::test]
fn signs_have_room_in_a_small_window(cx: &mut TestAppContext) {
    let mut app = three_sections("small-window", cx);
    app.run(Act::Structure);
    app.run(Act::ToggleNav);
    app.keys("ctrl-pagedown ctrl-pagedown");
    for (wide, pane) in [(1440.0, false), (1000.0, false), (860.0, false), (720.0, false), (720.0, true)] {
        if pane {
            app.run(Act::ToggleNav);
        }
        app.cx.simulate_resize(size(px(wide), px(700.0)));
        app.cx.run_until_parked();
        let mut names = vec!["Section 2", "Section 3", "Section break, same page", "Header follows Section 1"];
        // Nothing lies on the letters, so where there is no room beside them, one has to scroll.
        let text = app.desk(|d| [72.0, 595.3 - 72.0].map(|x| d.in_window(2, x, 0.0).x));
        names.retain(|n| app.shows(n));
        assert!(names.len() == 4 || pane, "only {names:?} at {wide}");
        let places: Vec<_> = names.iter().map(|n| app.place(n)).collect();
        for (n, a) in names.iter().zip(&places) {
            assert!(a.right() <= text[0] || a.left() >= text[1], "{n} at {wide} lies on the text: {a:?}, {text:?}");
            assert!(a.left() >= px(0.0) && a.right() <= px(wide) && a.size.width > px(10.0), "{n} at {wide}: {a:?}");
            assert!(places.iter().all(|b| a == b || !a.intersects(b)), "{n} at {wide} is covered");
        }
    }
}

#[gpui::test]
fn pages_that_are_tiny_have_no_signs(cx: &mut TestAppContext) {
    let mut app = three_sections("tiny-pages", cx);
    app.run(Act::Structure);
    app.run(Act::Zoom(Zoom::Free(0.6)));
    assert!(app.shows("Section 1") && app.shows("Page break"));
    app.run(Act::Zoom(Zoom::Free(0.2)));
    assert!(!app.shows("Section 1") && !app.shows("Page break"));
}

#[gpui::test]
fn signs_that_say_the_same_are_all_told(cx: &mut TestAppContext) {
    let apart = "<w:p><w:r><w:t>text</w:t></w:r></w:p>".repeat(4);
    let end = "<w:p><w:pPr><w:sectPr><w:type w:val=\"continuous\"/></w:sectPr></w:pPr></w:p>";
    let mut app = open_body("alike", &format!("{apart}{end}{apart}{end}{apart}{end}{apart}"), cx);
    app.run(Act::Structure);
    let same = notes(&mut app).iter().filter(|n| *n == "Section break, same page").count();
    assert_eq!(same, 2, "the last one is followed by the end, which needs a new page");
}

/// Many signs at one height would be pushed down to where they say something about other text.
#[gpui::test]
fn signs_stay_beside_what_they_are_about(cx: &mut TestAppContext) {
    let mut app = short_sections("crowded", 26, cx);
    app.run(Act::Structure);
    app.run(Act::Zoom(Zoom::Free(0.7)));
    let (tops, foot) = app.desk(|d| {
        let s = d.session().borrow();
        let sections = s.layout().structure(0).sections;
        let tops: Vec<_> = sections.iter().map(|a| (a.section + 1, d.in_window(0, 0.0, a.rect.y).y)).collect();
        (tops, d.in_window(0, 0.0, s.layout().pages[0].size.1).y)
    });
    assert_eq!(tops.len(), 26);
    let shown: Vec<_> = tops.iter().filter(|t| app.shows(sign(t.0))).collect();
    assert!(shown.len() >= 8, "{shown:?}");
    for (n, top) in shown {
        let at = app.place(sign(*n));
        assert!((at.top() - *top).abs() < px(32.0), "Section {n} is at {at:?} and not at {top:?}");
        assert!(at.bottom() <= foot);
    }
    // Those without a sign of their own are told by the one before.
    let said = notes(&mut app).join(", ") + ",";
    assert!((1..=26).all(|n| said.contains(&format!("Section {n},"))), "{said}");
}

/// Nothing bad comes of a page with thousands of things to show.
#[gpui::test]
fn a_page_full_of_sections_is_still_drawn(cx: &mut TestAppContext) {
    let frame = "<w:framePr w:w=\"900\" w:vAnchor=\"page\" w:hAnchor=\"page\" w:x=\"900\" w:y=\"900\"/>";
    let one = format!("<w:p><w:pPr>{frame}<w:sectPr><w:type w:val=\"continuous\"/></w:sectPr></w:pPr></w:p>");
    let mut app = open_body("full", &one.repeat(4000), cx);
    let time = |app: &mut App| {
        let mut all = [0; 5].map(|_| {
            let t = std::time::Instant::now();
            app.cx.update(|w, _| w.refresh());
            app.cx.run_until_parked();
            t.elapsed().as_secs_f32() * 1000.0
        });
        all.sort_by(f32::total_cmp);
        all[2]
    };
    let without = time(&mut app);
    app.run(Act::Structure);
    let with = time(&mut app);
    let sections = app.session(|s| s.layout().structure(0).sections.len());
    assert!(sections >= 4000 && app.shows("Section 1"), "{sections}");
    assert!(with < without + 40.0, "{with} ms with signs, {without} ms without");
}
