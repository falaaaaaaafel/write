//! Citing sources in the window: the dialogs, files with sources, doi.org, and a Zotero that is open.
#[path = "util/server.rs"]
mod server;
mod util;
#[path = "../../write-session/tests/util/zotero.rs"]
mod zotero;
use gpui::{Modifiers, MouseButton, TestAppContext};
use serde_json::Value;
use server::{listen, nobody};
use std::{
    thread::{JoinHandle, sleep, spawn},
    time::{Duration, Instant},
};
use util::*;
use write_app::net::Places;
use zotero::{Cancelled, Zotero, item};

const BIB: &str = r#"
@book{poe, author = {Edgar Allan Poe}, title = {The Raven}, year = 1845, publisher = {Wiley}}
@article{lee, author = {Harper Lee}, title = {On Birds}, journal = {Nature}, volume = 4, year = 1960, doi = {10.1000/abc}}
@book{eco, author = {Umberto Eco and Jane Roe and Ann Poe}, title = {Signs}, year = 1976, publisher = {Wiley}}
"#;

/// A document in which these are the sources.
fn with(sources: &str, body: &str, cx: &mut TestAppContext) -> App {
    let folder = Folder::new(std::thread::current().name().unwrap());
    let file = folder.document("birds.docx", body);
    let mut app = start_in(folder, Some(file), cx);
    app.cx.update(|_, cx| cx.set_global(Places { zotero: nobody(), doi: nobody() }));
    if !sources.is_empty() {
        app.desk(|d| d.session().borrow_mut().import_sources(sources.as_bytes()).unwrap());
    }
    app.widen();
    app.tap("References tab");
    app
}

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

/// What a part of the window says to a screen reader.
fn says(app: &mut App, id: &str) -> Option<String> {
    let tree = app.tree();
    let id = format!("Name(\"{id}\")");
    let mut nodes = tree["nodes"].as_object().unwrap().values();
    let node = nodes.find(|n| n["element_id"] == id.as_str())?;
    Some(node["aria"]["label"].as_str().unwrap_or_default().to_string())
}

/// Lets the time go on until something is so.
fn wait(app: &mut App, what: &str, mut so: impl FnMut(&mut App) -> bool) {
    let begun = Instant::now();
    loop {
        app.cx.run_until_parked();
        if so(app) {
            return;
        }
        assert!(begun.elapsed() < Duration::from_secs(20), "it never came to this: {what}");
        sleep(Duration::from_millis(3));
    }
}

#[gpui::test]
fn a_source_is_cited(cx: &mut TestAppContext) {
    let mut app = with(BIB, &p("Birds fly"), cx);
    app.keys("ctrl-home end");
    app.typed(" .");
    app.keys("left");
    app.tap("Insert Citation…");
    // The first that fits is chosen while its name is typed.
    app.typed("rav");
    assert_eq!(says(&mut app, "preview").as_deref(), Some("(Poe, 1845)"));
    app.tap("Place in the source");
    app.typed("7");
    assert_eq!(says(&mut app, "preview").as_deref(), Some("(Poe, 1845, p. 7)"));
    app.keys("enter");
    assert!(!app.shows("Find a source"));
    assert_eq!(app.text(), "Birds fly (Poe, 1845, p. 7).\n");
    // The next key goes to the text again.
    app.typed("!");
    assert_eq!(app.text(), "Birds fly (Poe, 1845, p. 7)!.\n");
}

#[gpui::test]
fn one_citation_has_several_sources(cx: &mut TestAppContext) {
    let mut app = with(BIB, &p("Birds"), cx);
    app.keys("ctrl-home end");
    app.tap("Insert Citation…");
    app.tap("row Poe 1845, The Raven");
    app.tap("Before");
    app.typed("see");
    app.tap("Add Another Source");
    // The boxes are about the new one now, which waits for its source.
    app.tap("row Lee 1960, On Birds");
    app.tap("Kind of place list");
    app.tap("option Chapter");
    app.tap("Place in the source");
    app.typed("3");
    assert_eq!(says(&mut app, "preview").as_deref(), Some("(Lee, 1960, Chapter 3; see Poe, 1845)"));
    // Going back to the first one shows what was said about that.
    app.tap("slot Poe 1845");
    app.tap("Leave out the author");
    assert_eq!(says(&mut app, "preview").as_deref(), Some("(Lee, 1960, Chapter 3; see 1845)"));
    app.tap("Leave Out Lee 1960");
    assert_eq!(says(&mut app, "preview").as_deref(), Some("(see 1845)"));
    app.tap("Insert");
    assert_eq!(app.text(), "Birds(see 1845)\n");
}

#[gpui::test]
fn a_citation_is_changed_and_deleted(cx: &mut TestAppContext) {
    let mut app = with(BIB, &p("Birds "), cx);
    app.keys("ctrl-home end");
    app.tap("Insert Citation…");
    app.typed("signs");
    app.keys("enter");
    assert_eq!(app.text(), "Birds (Eco et al., 1976)\n");
    app.keys("left");
    // The same button changes the one at the caret.
    app.tap("Edit Citation…");
    assert_eq!(says(&mut app, "preview").as_deref(), Some("(Eco et al., 1976)"));
    app.typed("birds");
    app.tap("Change");
    assert_eq!(app.text(), "Birds (Lee, 1960)\n");
    app.keys("left");
    let at = app.caret();
    app.click(at, MouseButton::Right, 1, Modifiers::none());
    app.cx.run_until_parked();
    app.tap("Delete Citation");
    // The blank before it goes with it.
    assert_eq!(app.text(), "Birds\n");
    app.keys("ctrl-z");
    assert_eq!(app.text(), "Birds (Lee, 1960)\n");
}

#[gpui::test]
fn a_list_of_sources_follows_the_citations(cx: &mut TestAppContext) {
    let mut app = with(BIB, &p("Birds "), cx);
    app.keys("ctrl-end");
    app.tap("Bibliography");
    app.tap("Works Cited");
    assert_eq!(app.text().lines().nth(1), Some("Works Cited"));
    app.keys("ctrl-home end");
    app.tap("Insert Citation…");
    app.typed("raven");
    app.keys("enter");
    assert_eq!(app.text(), "Birds (Poe, 1845)\nWorks Cited\nPoe, E. A. (1845). The Raven. Wiley.\n");
}

#[gpui::test]
fn sources_come_from_a_file(cx: &mut TestAppContext) {
    let mut app = with("", &p("Birds"), cx);
    app.keys("ctrl-home end");
    let file = app.folder.at("all.bib");
    std::fs::write(&file, BIB.to_string() + "@article{broken, title = ").unwrap();
    // A citation that waits for its source comes back with it.
    app.tap("Insert Citation…");
    app.tap("Sources…");
    app.tap("Import File…");
    app.cx.simulate_path_prompt_response(|_| Some(vec![file.clone()]));
    app.cx.run_until_parked();
    let told = says(&mut app, "told").unwrap();
    assert!(told.starts_with("Added 3 sources. These could not be read: broken"), "{told}");
    app.tap("row Poe 1845, The Raven");
    assert_eq!(says(&mut app, "entry").as_deref(), Some("Poe, E. A. (1845). The Raven. Wiley."));
    app.tap("Done");
    assert_eq!(says(&mut app, "preview").as_deref(), Some("(Poe, 1845)"));
    app.tap("Insert");
    assert_eq!(app.text(), "Birds(Poe, 1845)\n");
    // A file without sources tells so and changes nothing.
    app.keys("ctrl-home");
    app.tap("Sources…");
    std::fs::write(&file, "nothing").unwrap();
    app.tap("Import File…");
    app.cx.simulate_path_prompt_response(|_| Some(vec![file]));
    app.cx.run_until_parked();
    assert!(
        says(&mut app, "told").unwrap().starts_with("There is no source in this file."),
        "{:?}",
        says(&mut app, "told")
    );
    app.keys("escape");
    assert_eq!(app.session(|s| s.sources().len()), 3);
}

#[gpui::test]
fn a_doi_is_looked_up_only_when_asked(cx: &mut TestAppContext) {
    let mut app = with("", &p("Birds"), cx);
    let (place, heard) = listen();
    app.cx.update(|_, cx| cx.set_global(Places { zotero: nobody(), doi: place }));
    let server = spawn(move || {
        let first = heard.recv().unwrap();
        assert!(first.head.starts_with("get /10.1000/182 "), "{}", first.head);
        first.answer("404 Not Found", "", "");
        let next = heard.recv().unwrap();
        let found = r#"{"type":"article-journal","title":"Tides","DOI":"10.1000/183",
            "author":[{"family":"Lee","given":"Ann"}],"issued":{"date-parts":[[2020]]}}"#;
        next.answer("200 OK", "Content-Type: application/vnd.citationstyles.csl+json\r\n", found);
        heard.try_recv().is_err()
    });
    app.tap("Sources…");
    app.tap("DOI");
    app.typed("so");
    app.tap("Look Up");
    assert!(says(&mut app, "told").unwrap().starts_with("Type a DOI"));
    app.keys("ctrl-a");
    app.tap("DOI");
    app.keys("ctrl-a");
    app.typed("https://doi.org/10.1000/182");
    app.tap("Look Up");
    wait(&mut app, "nobody has it", |app| says(app, "told").unwrap().contains("Nobody has the DOI 10.1000/182"));
    app.tap("DOI");
    app.keys("ctrl-a");
    app.typed("10.1000/183");
    app.keys("enter");
    wait(&mut app, "it was found", |app| app.session(|s| s.sources().len()) == 1);
    assert!(app.shows("row Lee 2020, Tides"));
    assert!(server.join().unwrap(), "something else was asked for");
    // Without the internet it tells what to look at.
    app.cx.update(|_, cx| cx.set_global(Places { zotero: nobody(), doi: nobody() }));
    app.tap("DOI");
    app.typed("10.1000/184");
    app.keys("enter");
    wait(&mut app, "there is no internet", |app| says(app, "told").unwrap().contains("could not be reached"));
}

#[gpui::test]
fn sources_are_typed_in_and_put_right(cx: &mut TestAppContext) {
    let mut app = with("", &p("Birds"), cx);
    app.keys("ctrl-home end");
    app.tap("Insert Citation…");
    app.tap("Sources…");
    app.tap("New Source…");
    app.keys("enter");
    assert!(app.shows("Kind of source"), "it was closed without a title");
    app.tap("Kind of source list");
    app.tap("option Law");
    app.tap("Title");
    app.typed("Undang-Undang tentang Hak Cipta");
    app.tap("Date");
    app.typed("2014-10-16");
    app.tap("Authors");
    app.typed("Republik Indonesia");
    app.tap("Number");
    app.typed("28");
    app.keys("enter");
    // It is chosen in the list, and from there it goes to the citation.
    assert!(app.shows("row Republik Indonesia 2014, Undang-Undang tentang Hak Cipta"));
    app.tap("Edit…");
    app.tap("Authors");
    app.keys("ctrl-a");
    app.typed("Lee, Harper; Poe, Edgar Allan");
    app.tap("Done");
    let data = app.session(|s| s.sources()[0].data.clone());
    let want = serde_json::json!({
        "type": "legislation", "title": "Undang-Undang tentang Hak Cipta", "number": "28",
        "issued": { "date-parts": [[2014, 10, 16]] },
        "author": [{ "family": "Lee", "given": "Harper" }, { "family": "Poe", "given": "Edgar Allan" }]
    });
    for (name, value) in want.as_object().unwrap() {
        assert_eq!(data.get(name), Some(value), "{name}");
    }
    app.tap("Done");
    assert!(app.shows("slot Lee & Poe 2014"));
    app.keys("escape");
    assert_eq!(app.text(), "Birds\n");
}

#[gpui::test]
fn what_is_not_typed_again_stays(cx: &mut TestAppContext) {
    let odd = r#"[{"id":"x","type":"book","title":"The <i>Raven</i>","author":[{"family":"Beethoven",
        "given":"Ludwig","non-dropping-particle":"van"}],"issued":{"date-parts":[["1845"]],"season":"1"},
        "custom":{"a":1},"note":"mine"}]"#;
    let mut app = with(odd, &p("Birds"), cx);
    let before = app.session(|s| s.sources()[0].data.clone());
    app.tap("Sources…");
    app.tap("Edit…");
    app.tap("Publisher");
    app.typed("Wiley");
    app.tap("Done");
    let mut after = app.session(|s| s.sources()[0].data.clone());
    assert_eq!(after.shift_remove("publisher"), Some("Wiley".into()));
    assert_eq!(after, before);
    app.keys("escape");
    app.keys("ctrl-z");
    assert_eq!(app.session(|s| s.sources()[0].data.clone()), before);
}

#[gpui::test]
fn a_source_is_removed_or_listed_without_a_citation(cx: &mut TestAppContext) {
    let mut app = with(BIB, &p("Birds "), cx);
    app.keys("ctrl-end");
    app.tap("Bibliography");
    app.tap("Without a Title");
    app.tap("Sources…");
    app.tap("row Poe 1845, The Raven");
    app.tap("Always");
    assert_eq!(app.text(), "Birds \nPoe, E. A. (1845). The Raven. Wiley.\n");
    app.tap("row Eco et al. 1976, Signs");
    app.tap("Remove");
    assert!(!app.shows("row Eco et al. 1976, Signs"));
    assert_eq!(app.session(|s| s.sources().len()), 2);
    app.tap("Done");
    app.keys("ctrl-home end");
    app.tap("Insert Citation…");
    app.typed("birds");
    app.keys("enter");
    // One that is cited can't go.
    app.tap("Sources…");
    app.tap("row Lee 1960, On Birds");
    assert!(!app.shows("Remove"));
}

#[gpui::test]
fn another_style_writes_all_anew(cx: &mut TestAppContext) {
    let mut app = with(BIB, &p("Birds "), cx);
    app.keys("ctrl-end");
    app.tap("Bibliography");
    app.tap("Without a Title");
    app.keys("ctrl-home end");
    app.tap("Insert Citation…");
    app.typed("raven");
    app.keys("enter");
    app.tap("Citation Style…");
    app.typed("ieee");
    // Hundreds have it in their names. The one that all those are made after comes first.
    let first = app.place("row IEEE Reference Guide version 11.29.2023").top();
    assert!(first < app.place("row IEEE Access").top());
    let sample = says(&mut app, "sample").unwrap();
    assert!(sample.contains("[1]") && sample.contains("The Raven"), "{sample}");
    app.keys("enter");
    assert_eq!(app.text(), "Birds [1]\n[1]\tE. A. Poe, The Raven. Wiley, 1845.\n");
    // In notes, and in another language.
    app.tap("Citation Style…");
    app.typed("chicago notes");
    app.tap("Endnotes");
    app.tap("Language");
    app.keys("ctrl-a");
    app.typed("Indonesian");
    app.tap("Done");
    let style = app.session(|s| s.cite_style().unwrap());
    assert_eq!((style.language.as_str(), style.notes), ("id-ID", Some(write_doc::NoteKind::End)));
    assert!(app.part("word/endnotes.xml").contains("Edgar Allan Poe"));
    app.keys("ctrl-z");
    assert!(app.text().starts_with("Birds [1]"));
}

#[gpui::test]
fn a_style_comes_from_a_file(cx: &mut TestAppContext) {
    let mut app = with(BIB, &p("Birds "), cx);
    let file = app.folder.at("own.csl");
    let xml = r#"<style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0"><info>
        <title>Our Faculty</title><id>http://example.org/our-faculty</id><updated>2020-01-01T00:00:00+00:00</updated>
        <category citation-format="author-date"/></info><citation><layout prefix="{" suffix="}" delimiter="; ">
        <text variable="title"/></layout></citation></style>"#;
    std::fs::write(&file, xml).unwrap();
    let load = |app: &mut App| {
        app.tap("Load Style File…");
        let file = file.clone();
        app.cx.simulate_path_prompt_response(|_| Some(vec![file]));
        app.cx.run_until_parked();
    };
    app.tap("Citation Style…");
    load(&mut app);
    assert!(app.shows("row Our Faculty"));
    assert!(says(&mut app, "sample").unwrap().starts_with("{"), "{:?}", says(&mut app, "sample"));
    app.tap("Done");
    app.keys("ctrl-home end");
    app.tap("Insert Citation…");
    app.typed("raven");
    app.keys("enter");
    assert_eq!(app.text(), "Birds {The Raven}\n");
    std::fs::write(&file, "<style/>").unwrap();
    app.tap("Citation Style…");
    load(&mut app);
    assert!(says(&mut app, "told").unwrap().starts_with("This file has no citation style"));
}

// --- With Zotero --------------------------------------------------------------------------------

/// A Zotero that does this once.
fn open_zotero(
    app: &mut App,
    mut doing: impl FnMut(&mut Zotero) -> Result<(), Cancelled> + Send + 'static,
) -> JoinHandle<()> {
    let (place, heard) = listen();
    app.cx.update(|_, cx| cx.set_global(Places { zotero: place, doi: nobody() }));
    spawn(move || {
        let mut now = Some(heard.recv().unwrap());
        let mut ask = |said: Value| {
            now.take().unwrap().answer("200 OK", "", &said.to_string());
            if said["command"] == "Document.complete" {
                return Value::Null;
            }
            let next = heard.recv().unwrap();
            let body = next.body.clone();
            now = Some(next);
            body
        };
        Zotero::run(&mut ask, &mut doing);
    })
}

const APA: &str = "http://www.zotero.org/styles/apa";

#[gpui::test]
fn zotero_cites_from_its_library(cx: &mut TestAppContext) {
    let mut app = with("", &p("Birds "), cx);
    app.keys("ctrl-home end");
    let zotero = open_zotero(&mut app, |z| {
        z.with_style(APA, 0);
        z.cite(&[item(1, "Poe", "The Raven", 1845)], "(Poe, 1845)", "(Poe, 1845)");
        Ok(())
    });
    app.tap("Zotero");
    app.tap("Add or Edit Citation…");
    wait(&mut app, "Zotero is through", |app| !app.shows("zotero"));
    zotero.join().unwrap();
    assert_eq!(app.problem(), None);
    assert_eq!(app.text(), "Birds (Poe, 1845)\n");
    app.typed("!");
    assert_eq!(app.text(), "Birds (Poe, 1845)!\n");
    // The sources that Zotero cited are there without it.
    app.tap("Sources…");
    assert!(app.shows("row Poe 1845, The Raven"));
}

#[gpui::test]
fn nothing_else_happens_while_zotero_works(cx: &mut TestAppContext) {
    let mut app = with("", &p("Birds "), cx);
    app.keys("ctrl-home end");
    let (go, wait_for) = std::sync::mpsc::channel::<()>();
    let zotero = open_zotero(&mut app, move |z| {
        z.with_style(APA, 0);
        wait_for.recv().unwrap();
        let yes = z.say("Document.displayAlert", &["write".into(), "Go on?".into(), 1.into(), 2.into()]);
        assert_eq!(yes, 1);
        let read = z.say("Document.displayAlert", &["write".into(), "It is so.".into(), 1.into(), 0.into()]);
        assert_eq!(read, 0);
        z.cite(&[item(1, "Poe", "The Raven", 1845)], "(Poe, 1845)", "(Poe, 1845)");
        Ok(())
    });
    app.tap("Zotero");
    app.tap("Add or Edit Citation…");
    assert!(app.shows("Stop Waiting"));
    app.typed("x");
    app.keys("ctrl-b ctrl-z ctrl-a delete");
    assert_eq!(app.text(), "Birds \n");
    go.send(()).unwrap();
    wait(&mut app, "it asks", |app| app.question().is_some());
    // Only an answer takes the question away: Zotero waits for one.
    app.keys("ctrl-s ctrl-b ctrl-z");
    assert!(app.question().is_some());
    app.tap("Yes");
    wait(&mut app, "it tells", |app| app.shows("OK"));
    app.keys("escape");
    wait(&mut app, "Zotero is through", |app| !app.shows("zotero"));
    zotero.join().unwrap();
    assert_eq!(app.text(), "Birds (Poe, 1845)\n");
}

#[gpui::test]
fn one_can_stop_waiting(cx: &mut TestAppContext) {
    let mut app = with("", &p("Birds "), cx);
    app.keys("ctrl-home end");
    let (go, wait_for) = std::sync::mpsc::channel::<()>();
    let (begin, begun) = std::sync::mpsc::channel::<()>();
    let zotero = open_zotero(&mut app, move |z| {
        z.with_style(APA, 0);
        begin.send(()).unwrap();
        wait_for.recv().unwrap();
        z.say("Document.canInsertField", &["write".into(), "Http".into()]);
        Err(Cancelled)
    });
    app.tap("Zotero");
    app.tap("Add or Edit Citation…");
    wait(&mut app, "a window of Zotero is open", |_| begun.try_recv().is_ok());
    app.tap("Stop Waiting");
    assert!(!app.shows("zotero"));
    app.typed("fly");
    go.send(()).unwrap();
    // Zotero comes to its end nevertheless, so that it is free for the next time.
    zotero.join().unwrap();
    app.cx.run_until_parked();
    assert_eq!(app.text(), "Birds fly\n");
    assert_eq!(app.problem(), None);
}

#[gpui::test]
fn zotero_may_be_closed(cx: &mut TestAppContext) {
    let mut app = with("", &p("Birds "), cx);
    app.tap("Zotero");
    app.tap("Refresh");
    wait(&mut app, "it tells", |app| app.problem().is_some());
    assert!(app.problem().unwrap().starts_with("Zotero is not open."));
    assert!(!app.shows("zotero"));
    app.typed("x");
    assert_eq!(app.text(), "xBirds \n");
}

/// Two works of one author in one year, of which one is cited twice in a paragraph. The citation of the other one goes.
const TWINS: &str = "@book{a, author={Ada Poe}, title={Bells}, year=1845}
@book{b, author={Ada Poe}, title={Raven}, year=1845}";

fn one_of_twins_is_gone(cx: &mut TestAppContext) -> App {
    let mut app = with(TWINS, &(p("One ") + &p("Two ") + &p("End")), cx);
    app.keys("ctrl-home end");
    for (name, then) in [("bells", ""), ("raven", " and "), ("raven", "")] {
        app.tap("Insert Citation…");
        app.typed(name);
        app.keys("enter");
        app.typed(then);
        if name == "bells" {
            app.keys("down end");
        }
    }
    let both = app.text();
    assert!(both.starts_with("One (Poe, 1845a)\nTwo (Poe, 1845b) and (Poe, 1845b)\nEnd"), "{both}");
    app.keys("ctrl-home shift-end delete down end left");
    // What the other one says follows a moment later.
    assert!(app.text().starts_with("\nTwo (Poe, 1845b) and (Poe, 1845b)\nEnd"), "{}", app.text());
    app
}

#[gpui::test]
fn a_dialog_does_not_lose_its_citation(cx: &mut TestAppContext) {
    let mut app = one_of_twins_is_gone(cx);
    app.tap("Edit Citation…");
    app.cx.executor().advance_clock(Duration::from_secs(5));
    app.cx.run_until_parked();
    app.typed("bells");
    app.tap("Change");
    app.cx.executor().advance_clock(Duration::from_secs(5));
    app.cx.run_until_parked();
    assert_eq!(app.problem(), None);
    assert!(app.text().starts_with("\nTwo (Poe, 1845b) and (Poe, 1845a)\nEnd"), "{}", app.text());
}

#[gpui::test]
fn zotero_finds_all_where_it_was(cx: &mut TestAppContext) {
    let mut app = one_of_twins_is_gone(cx);
    let (go, wait_for) = std::sync::mpsc::channel::<()>();
    let (begin, begun) = std::sync::mpsc::channel::<()>();
    let zotero = open_zotero(&mut app, move |z| {
        begin.send(()).unwrap();
        wait_for.recv().unwrap();
        z.cite(&[item(1, "Zed", "Zoo", 1900)], "(Zed, 1900)", "(Zed, 1900)");
        Ok(())
    });
    app.tap("Zotero");
    app.tap("Add or Edit Citation…");
    wait(&mut app, "a window of Zotero is open", |_| begun.try_recv().is_ok());
    app.cx.executor().advance_clock(Duration::from_secs(5));
    app.cx.run_until_parked();
    go.send(()).unwrap();
    wait(&mut app, "Zotero is through", |app| !app.shows("zotero"));
    zotero.join().unwrap();
    app.cx.executor().advance_clock(Duration::from_secs(5));
    app.cx.run_until_parked();
    assert!(app.text().starts_with("\nTwo (Poe, 1845) and (Zed, 1900)\nEnd"), "{}", app.text());
}

#[gpui::test]
fn the_window_closes_while_zotero_works(cx: &mut TestAppContext) {
    let mut app = with("", &p("Birds "), cx);
    app.keys("ctrl-home end");
    app.typed("fly ");
    let (go, wait_for) = std::sync::mpsc::channel::<()>();
    let (begin, begun) = std::sync::mpsc::channel::<()>();
    let zotero = open_zotero(&mut app, move |z| {
        z.with_style(APA, 0);
        begin.send(()).unwrap();
        wait_for.recv().unwrap();
        // It hears that nobody waits any more.
        z.say("Document.canInsertField", &["write".into(), "Http".into()]);
        Err(Cancelled)
    });
    app.tap("Zotero");
    app.tap("Add or Edit Citation…");
    wait(&mut app, "a window of Zotero is open", |_| begun.try_recv().is_ok());
    assert!(!app.cx.simulate_close());
    app.cx.run_until_parked();
    // It is not waited for any more, so the question is one that can be answered.
    assert!(!app.shows("zotero"));
    assert!(app.question().unwrap().starts_with("Save changes to"));
    app.tap("Cancel");
    assert_eq!(app.question(), None);
    go.send(()).unwrap();
    zotero.join().unwrap();
    app.typed("!");
    assert_eq!(app.text(), "Birds fly !\n");
    assert!(!app.cx.simulate_close());
    app.tap("Save");
    wait(&mut app, "it is saved and closed", |app| app.windows() == 0);
}
