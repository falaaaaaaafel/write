//! Making a PDF file of the document.
mod util;
use gpui::TestAppContext;
use lopdf::Document;
use std::path::{Path, PathBuf};
use util::*;
use write_app::act::{Act, Do};
use write_doc::package::Package;
use write_session::PdfWishes;

/// The text of each page of a PDF file.
fn pages(file: &Path) -> Vec<String> {
    let d = Document::load(file).unwrap();
    (1..=d.get_pages().len()).map(|n| d.extract_text(&[n as u32]).unwrap().trim().to_string()).collect()
}

/// A document with three pages, whose file is there already.
fn three_pages(cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    app.typed("One");
    app.keys("ctrl-enter");
    app.typed("Two");
    app.keys("ctrl-enter");
    app.typed("Three");
    assert_eq!(app.desk(|d| d.pages()), 3);
    app
}

fn ask(app: &mut App) {
    app.tap("File tab");
    app.tap("Export PDF");
}

/// Presses the button of the dialog and gives the file a name.
fn export(app: &mut App, name: &str) -> PathBuf {
    app.tap("Export");
    let file = app.folder.at(name);
    app.choose_new(file.clone());
    file
}

fn fill(app: &mut App, name: &'static str, value: &str) {
    app.tap(name);
    app.keys("ctrl-a");
    app.typed(value);
}

#[gpui::test]
fn the_document_becomes_a_pdf_file(cx: &mut TestAppContext) {
    let mut app = three_pages(cx);
    ask(&mut app);
    let file = export(&mut app, "tide.pdf");
    assert_eq!(pages(&file), ["One", "Two", "Three"]);
    // It is not the file of the document, which is not saved by this.
    assert!(app.session(|s| s.modified() && s.path().is_none()));
    assert_eq!(app.notice().as_deref(), Some("“tide.pdf” is ready."));
    app.tap("Open PDF");
    assert_eq!(app.cx.opened_path(), Some(file));
    // It is told until the user has seen it.
    app.tap("Dismiss");
    assert_eq!(app.notice(), None);
}

#[gpui::test]
fn only_the_page_in_view_or_some_pages(cx: &mut TestAppContext) {
    let mut app = three_pages(cx);
    ask(&mut app);
    app.tap("Current Page");
    let file = export(&mut app, "three.pdf");
    assert_eq!(pages(&file), ["Three"]);

    ask(&mut app);
    assert!(!app.shows("First page"), "there is nothing to fill in for all pages");
    app.tap("Some Pages");
    fill(&mut app, "First page", "1");
    fill(&mut app, "Last page", "2");
    let file = export(&mut app, "two.pdf");
    assert_eq!(pages(&file), ["One", "Two"]);
}

#[gpui::test]
fn pages_that_are_not_there_are_not_exported(cx: &mut TestAppContext) {
    let mut app = three_pages(cx);
    ask(&mut app);
    app.tap("Some Pages");
    fill(&mut app, "First page", "3");
    fill(&mut app, "Last page", "2");
    app.tap("Export");
    assert!(app.shows("wrong"));
    assert!(!app.cx.did_prompt_for_new_path());
    fill(&mut app, "Last page", "4");
    app.press("enter");
    assert!(app.shows("wrong"));
    app.keys("escape");
    assert!(!app.shows("Export"));
    assert_eq!(app.text(), "One\nTwo\nThree");
}

#[gpui::test]
fn bookmarks_and_the_kind_of_file_can_be_chosen(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    let look = |file: &Path| {
        let d = Document::load(file).unwrap();
        let archive = d
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .any(|s| String::from_utf8_lossy(&s.content).contains("<pdfaid:part>2</pdfaid:part>"));
        (d.get_toc().is_ok_and(|t| !t.toc.is_empty()), archive)
    };
    ask(&mut app);
    let file = export(&mut app, "a.pdf");
    assert_eq!(look(&file), (true, false));
    ask(&mut app);
    app.tap("Bookmarks from headings");
    app.tap("Archive file (PDF/A)");
    let file = export(&mut app, "b.pdf");
    assert_eq!(look(&file), (false, true));
}

#[gpui::test]
fn a_name_without_its_ending_does_not_replace_a_file_in_silence(cx: &mut TestAppContext) {
    let mut app = three_pages(cx);
    let file = app.folder.at("plan.pdf");
    std::fs::write(&file, b"old").unwrap();
    ask(&mut app);
    export(&mut app, "plan");
    assert_eq!(app.question().as_deref(), Some("Replace “plan.pdf”?"));
    assert_eq!(std::fs::read(&file).unwrap(), b"old");
    app.keys("tab");
    app.press("enter");
    assert_eq!(pages(&file).len(), 3);
    // Or another name after all.
    ask(&mut app);
    export(&mut app, "plan");
    app.press("enter");
    let other = app.folder.at("other.pdf");
    app.choose_new(other.clone());
    assert_eq!(pages(&other).len(), 3);
}

#[gpui::test]
fn an_export_that_fails_is_told(cx: &mut TestAppContext) {
    let mut app = three_pages(cx);
    ask(&mut app);
    export(&mut app, "missing/folder/a.pdf");
    assert!(app.problem().unwrap().contains("a.pdf"), "{:?}", app.problem());
    assert_eq!(app.notice(), None);
    assert!(app.session(|s| s.modified()));
}

/// Without the mouse: Alt, F, E and Enter make a file of all pages.
#[gpui::test]
fn the_keyboard_is_enough(cx: &mut TestAppContext) {
    let mut app = three_pages(cx);
    app.keys("alt-f e enter");
    let file = app.folder.at("a.pdf");
    app.choose_new(file.clone());
    assert_eq!(pages(&file).len(), 3);
}

/// The window closes when the file is there, and not before.
#[gpui::test]
fn closing_waits_for_the_file(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    let file = app.folder.at("a.pdf");
    for act in [Act::ExportTo(file.clone(), PdfWishes::default()), Act::Close] {
        // Both come before anything else has time.
        app.cx.update(|w, cx| w.dispatch_action(Box::new(Do(act)), cx));
    }
    assert_eq!(app.windows(), 1);
    app.cx.run_until_parked();
    assert_eq!((pages(&file).len(), app.windows()), (5, 0));
}

/// A document with two charts, which Write cannot draw yet, and with a character that no font has.
fn with_charts(name: &str, cx: &mut TestAppContext) -> App {
    let folder = Folder::new(name);
    let mut p = Package::read(&write_doc::Document::new(write_doc::Paper::A4).save().unwrap()).unwrap();
    let xml = String::from_utf8(p.get("word/document.xml").unwrap().to_vec()).unwrap();
    let chart = "<w:p><w:r><w:t>\u{10ffff}</w:t></w:r><w:r><w:drawing><wp:inline><wp:extent cx=\"1270000\" cy=\"1270000\"/><wp:docPr id=\"1\" name=\"x\"/>\
                 <a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>";
    let at = xml.find("<w:body>").unwrap() + 8;
    p.set("word/document.xml", (xml[..at].to_string() + &chart.repeat(2) + &xml[at..]).into_bytes());
    std::fs::write(folder.at("chart.docx"), p.write().unwrap()).unwrap();
    let file = folder.at("chart.docx");
    start_in(folder, Some(file), cx)
}

#[gpui::test]
fn what_is_missing_in_the_file_is_told(cx: &mut TestAppContext) {
    let mut app = with_charts("export-missing", cx);
    ask(&mut app);
    app.tap("Archive file (PDF/A)");
    export(&mut app, "chart.pdf");
    assert_eq!(
        app.notice().as_deref(),
        Some(
            "“chart.pdf” is ready. It has gray boxes for what Write cannot draw yet: chart. \
             It does not follow the rules for archives (PDF/A). Some characters are not in any font on this computer."
        )
    );
}

/// The user could not hear of it from a window that is gone.
#[gpui::test]
fn a_window_does_not_close_over_what_is_missing(cx: &mut TestAppContext) {
    let mut app = with_charts("export-close", cx);
    let file = app.folder.at("a.pdf");
    for act in [Act::ExportTo(file.clone(), PdfWishes::default()), Act::Close] {
        app.cx.update(|w, cx| w.dispatch_action(Box::new(Do(act)), cx));
    }
    app.cx.run_until_parked();
    assert_eq!((pages(&file).len(), app.windows()), (1, 1));
    assert!(app.notice().is_some_and(|n| n.contains("chart")));
    app.run(Act::Close);
    assert_eq!(app.windows(), 0);
}
