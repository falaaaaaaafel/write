//! What was written is not lost, whatever goes wrong around it.
mod util;
use gpui::{ClipboardItem, Entity, Image, ImageFormat, Keystroke, TestAppContext, Window};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use util::*;
use write_app::{
    act::{Act, After, Do, Named},
    window::Shell,
};
use write_doc::package::Package;

/// Does something to the window without time for anything else in between.
fn at_once(app: &mut App, f: impl FnOnce(&Entity<Shell>, &mut Window, &mut gpui::App)) {
    let shell = app.shell.entity(&app.cx).unwrap();
    app.cx.update(|w, cx| f(&shell, w, cx));
}

fn act(app: &mut App, act: Act) {
    at_once(app, |_, w, cx| w.dispatch_action(Box::new(Do(act)), cx));
}

fn wait(app: &mut App) {
    app.cx.executor().advance_clock(Duration::from_secs(21));
    app.cx.run_until_parked();
}

fn copies(folder: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(folder.join("state/recovery")).unwrap().flatten().map(|f| f.path());
    all.filter(|f| f.extension().is_some_and(|e| e == "docx")).collect()
}

/// What a program that stops now leaves behind.
fn crash(app: &App, name: &str) -> Folder {
    let after = Folder::new(name);
    fs::create_dir_all(after.at("state/recovery")).unwrap();
    for f in fs::read_dir(app.folder.at("state/recovery")).unwrap().flatten() {
        fs::copy(f.path(), after.at("state/recovery").join(f.file_name())).unwrap();
    }
    after
}

#[gpui::test]
fn while_a_file_opens_nothing_is_typed_in_the_old_document(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    act(&mut app, Act::OpenFile(sample()));
    at_once(&mut app, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse("x").unwrap(), cx);
    });
    assert!(!app.shows("Page Text") && app.session(|s| !s.modified()), "nothing got the letter");
    act(&mut app, Act::Save(After::Stay));
    app.cx.run_until_parked();
    assert!(!app.cx.did_prompt_for_new_path(), "there was nothing to save");
    assert!(app.view().0 == 0 && app.session(|s| s.name() == "coastal-restoration-handbook.docx" && !s.modified()));
    // Now it gets them.
    app.typed("x");
    assert!(app.session(|s| s.modified()));
    // A file that does not open leaves the document as it is, and the caret in it.
    app.run(Act::Undo);
    act(&mut app, Act::OpenFile("/nowhere/lost.docx".into()));
    app.cx.run_until_parked();
    assert_eq!(app.windows(), 2, "there was a document here already");
}

#[gpui::test]
fn a_file_that_does_not_open_gives_the_caret_back(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.run(Act::OpenFile("/nowhere/lost.docx".into()));
    assert!(app.problem().unwrap().contains("lost.docx"));
    app.typed("still here");
    assert_eq!(app.text(), "still here");
}

#[gpui::test]
fn what_is_asked_for_during_a_save_is_done_afterwards(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("One");
    let (a, b) = (app.folder.at("a.docx"), app.folder.at("b.docx"));
    act(&mut app, Act::SaveOver(Some(a.clone()), After::Stay));
    act(&mut app, Act::SaveOver(Some(b.clone()), After::Stay));
    // A plain save does not take the place of the one that has a name.
    act(&mut app, Act::Save(After::Stay));
    app.cx.run_until_parked();
    assert_eq!((text_of(&a), text_of(&b)), ("One".into(), "One".into()));
    assert_eq!(app.session(|s| s.name()), "b.docx");
    // The wish to close stays too, and nothing is asked, as all is saved by then.
    app.typed(" and two");
    act(&mut app, Act::Save(After::Stay));
    act(&mut app, Act::Close);
    act(&mut app, Act::Save(After::Stay));
    app.cx.run_until_parked();
    assert_eq!((app.windows(), text_of(&b)), (0, "One and two".into()));
}

#[gpui::test]
fn an_answer_counts_while_a_dialog_is_open(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    let file = app.folder.at("a.docx");
    app.run(Act::SaveOver(Some(file.clone()), After::Stay));
    app.typed("Kept");
    app.run(Act::Paragraph);
    assert!(!app.cx.simulate_close(), "it asks first");
    app.keys("escape");
    assert!(app.question().is_none() && app.shows("Done"), "the dialog is still there");
    app.cx.simulate_close();
    app.press("enter");
    app.cx.run_until_parked();
    assert_eq!((app.windows(), text_of(&file)), (0, "Kept".into()));
}

#[gpui::test]
fn without_a_window_for_names_there_is_still_a_way_to_save(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Winter tides");
    let folder = app.folder.0.clone();
    fs::write(folder.join("Winter tides.docx"), "someone else's").unwrap();
    at_once(&mut app, |s, w, cx| {
        s.update(cx, |s, cx| {
            s.no_name_chooser(gpui::private::anyhow::anyhow!("no portal"), Named::Document(After::Stay), &folder, w, cx)
        })
    });
    app.cx.run_until_parked();
    assert!(app.question().unwrap().contains("could not be shown"));
    app.press("enter");
    app.cx.run_until_parked();
    assert_eq!(text_of(&app.folder.at("Winter tides 2.docx")), "Winter tides");
    assert_eq!(fs::read(app.folder.at("Winter tides.docx")).unwrap(), b"someone else's");
    assert!(app.session(|s| !s.modified()));
}

#[gpui::test]
fn later_copies_hold_what_was_typed_later(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("One");
    wait(&mut app);
    app.typed(" two");
    wait(&mut app);
    app.typed(" three");
    // This was typed too short a time ago.
    let mut again = cx.new_app();
    let mut after = start_in(crash(&app, "later"), None, &mut again);
    after.run(Act::Recover);
    assert_eq!(after.text(), "One two");
}

#[gpui::test]
fn a_copy_that_cannot_be_read_is_offered_again(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("One");
    wait(&mut app);
    let after = crash(&app, "broken-copy");
    fs::write(&copies(&after.0)[0], "PK nothing of use").unwrap();
    let mut again = cx.new_app();
    let mut app = start_in(after, None, &mut again);
    app.tap("Recover");
    let text = app.problem().unwrap();
    assert!(text.contains("Untitled"), "it is called by its own name: {text}");
    assert!(app.shows("Recover"));
    assert_eq!(copies(&app.folder.0).len(), 1);
    app.tap("Discard");
    app.tap("Discard Copy");
    assert!(!app.shows("Recover") && copies(&app.folder.0).is_empty());
}

#[gpui::test]
fn it_says_so_when_no_copies_can_be_kept(cx: &mut TestAppContext) {
    let folder = Folder::new("no-copies");
    // There is a file where the folder should be.
    fs::write(folder.at("state"), "").unwrap();
    let mut app = start_in(folder, None, cx);
    let text = app.problem().unwrap();
    assert!(text.contains("cannot keep a copy") && text.contains("Save often"), "{text}");
    app.typed("One");
    wait(&mut app);
    let file = app.folder.at("a.docx");
    app.run(Act::SaveOver(Some(file.clone()), After::Stay));
    assert_eq!((app.problem(), text_of(&file)), (None, "One".into()));
}

#[gpui::test]
fn damaged_parts_are_named(cx: &mut TestAppContext) {
    let folder = Folder::new("damaged");
    let file = folder.at("report.docx");
    let mut p = Package::read(&fs::read(sample()).unwrap()).unwrap();
    p.set("word/styles.xml", b"<w:styles".to_vec());
    p.set("word/numbering.xml", b"nonsense".to_vec());
    fs::write(&file, p.write().unwrap()).unwrap();
    let mut app = start_in(folder, Some(file), cx);
    let text = app.problem().unwrap();
    assert!(text.contains("“report.docx”") && text.contains("styles") && text.contains("lists"), "{text}");
    app.typed("x");
    app.run(Act::Save(After::Stay));
    assert_eq!(app.problem(), None);
}

#[gpui::test]
fn a_file_that_may_only_be_read(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    let file = app.folder.at("a.docx");
    app.run(Act::SaveOver(Some(file.clone()), After::Stay));
    let lock = |on: bool| {
        let mut p = fs::metadata(&file).unwrap().permissions();
        p.set_readonly(on);
        fs::set_permissions(&file, p).unwrap();
    };
    lock(true);
    app.typed("One");
    app.keys("ctrl-s");
    assert!(app.question().unwrap().contains("protected"));
    app.keys("escape");
    assert_eq!(text_of(&file), "");
    app.keys("ctrl-s");
    app.tap("Replace");
    assert_eq!(text_of(&file), "One");
    assert!(fs::metadata(&file).unwrap().permissions().readonly(), "it is as protected as before");
}

#[gpui::test]
fn pasting_says_what_is_wrong(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.keys("ctrl-v");
    assert!(app.problem().unwrap().contains("nothing on the clipboard"));
    let image = Image::from_bytes(ImageFormat::Svg, b"<svg/>".to_vec());
    app.cx.write_to_clipboard(ClipboardItem::new_image(&image));
    app.keys("ctrl-v");
    assert!(app.problem().unwrap().contains("a kind that Write cannot read"));
    let text = "one\r\ntwo\rthree\n\tfour\u{0}\u{b}five";
    app.cx.write_to_clipboard(ClipboardItem::new_string(text.into()));
    app.keys("ctrl-v");
    assert_eq!(app.text(), "one\ntwo\nthree\n\tfour\nfive");
}
