//! Mistakes in the window: the marks below words, the menu at a word, the panel, and what is kept for the next time.
mod util;
use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext};
use util::*;
use write_app::act::Act;
use write_session::Settings;

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

const ENGLISH: &str = "This is the first line of a text that is easy to read.";

fn with(cx: &mut TestAppContext, paras: &[&str]) -> App {
    let name = std::thread::current().name().unwrap_or("test").to_string();
    let folder = Folder::new(&name);
    let file = folder.document("a.docx", &paras.iter().map(|t| p(t)).collect::<String>());
    start_in(folder, Some(file), cx)
}

/// The words with a red line below them.
fn marked(app: &mut App) -> Vec<String> {
    app.desk(|d| {
        let s = d.session().borrow();
        let paras = s.snapshot().body().paras();
        paras.iter().flat_map(|p| d.marks(p.id).into_iter().map(|r| p.plain_in(r).to_string())).collect()
    })
}

/// The middle of a word in the window.
fn spot(app: &mut App, word: &str) -> Point<Pixels> {
    app.desk(|d| {
        let s = d.session().borrow();
        let paras = s.snapshot().body().paras();
        let (p, at) = paras.iter().find_map(|p| Some((p, p.plain().find(word)?))).unwrap();
        let (page, r) = s.layout().cover(p.id, at..at + word.len())[0];
        d.in_window(page, r.x + r.w / 2.0, r.y + r.h / 2.0)
    })
}

fn ask_about(app: &mut App, word: &str) {
    let at = spot(app, word);
    app.click(at, MouseButton::Right, 1, Modifiers::none());
    app.cx.run_until_parked();
}

fn settings(app: &App) -> Settings {
    Settings::load(Some(&app.folder.at("state")))
}

#[gpui::test]
fn mistakes_have_a_mark(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "A smal mistake and and a tpyo."]);
    assert_eq!(marked(&mut app), ["smal", "and", "tpyo"]);
    // A word gets its mark when it is done.
    app.keys("ctrl-end");
    app.typed("Anothr");
    assert_eq!(marked(&mut app), ["smal", "and", "tpyo"]);
    app.typed(" ");
    assert_eq!(marked(&mut app), ["smal", "and", "tpyo", "Anothr"]);
}

#[gpui::test]
fn the_menu_at_a_mistake_begins_with_what_was_meant(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "A smal mistake and and a tpyo."]);
    ask_about(&mut app, "smal");
    app.tap("small");
    assert!(app.text().contains("A small mistake"));
    assert_eq!(marked(&mut app), ["and", "tpyo"]);
    app.keys("ctrl-z");
    assert!(app.text().contains("A smal mistake"));
    ask_about(&mut app, "d and ");
    assert!(!app.shows("Ignore All"), "the word itself is right");
    app.tap("Delete Repeated Word");
    assert!(app.text().contains("mistake and a tpyo"));
    // Words that are right have the usual menu.
    ask_about(&mut app, "easy");
    assert!(app.shows("Cut") && !app.shows("Ignore Once"));
}

#[gpui::test]
fn words_can_be_left_as_they_are(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "The blokjar is a blokjar with qwzx, qwzx and Rohmatun."]);
    let all = ["blokjar", "blokjar", "qwzx", "qwzx"];
    assert_eq!(marked(&mut app)[..4], all);
    ask_about(&mut app, "blokjar");
    app.tap("Ignore Once");
    assert_eq!(marked(&mut app)[..3], all[1..]);
    ask_about(&mut app, "blokjar with");
    ask_about(&mut app, "qwzx");
    app.tap("Ignore All");
    assert!(!marked(&mut app).contains(&"qwzx".into()));
    ask_about(&mut app, "blokjar with");
    app.keys("escape");
    app.run(Act::Mend(write_app::act::Mend::Learn));
    assert!(!marked(&mut app).contains(&"blokjar".into()));
}

#[gpui::test]
fn the_dictionary_of_the_user_is_kept(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "The blokjar is here."]);
    ask_about(&mut app, "blokjar");
    app.tap("Add to Dictionary");
    assert_eq!(marked(&mut app), Vec::<String>::new());
    let kept = std::fs::read_to_string(app.folder.at("state").join("dictionary.txt")).unwrap();
    assert_eq!(kept, "blokjar\n");
    // Another window knows it too.
    app.tap("Review tab");
    app.tap("Dictionary…");
    assert!(app.shows("row blokjar"));
    app.typed("qwzx");
    app.tap("Add");
    app.tap("row blokjar");
    app.tap("Remove");
    // Nothing happens before it is done.
    assert_eq!(marked(&mut app), Vec::<String>::new());
    app.tap("Save");
    assert_eq!(marked(&mut app), ["blokjar"]);
    let kept = std::fs::read_to_string(app.folder.at("state").join("dictionary.txt")).unwrap();
    assert_eq!(kept, "qwzx\n");
}

#[gpui::test]
fn the_panel_leads_through_the_mistakes(cx: &mut TestAppContext) {
    let mut app = with(cx, &["A smal mistake, a smal step, and and a tpyo of blokjar.", ENGLISH, "One lst thing."]);
    app.keys("f7");
    assert_eq!(app.chosen(), "smal");
    assert!(app.shows("suggestion small"));
    app.tap("Ignore Once");
    assert_eq!(app.chosen(), "smal");
    app.keys("enter");
    assert!(app.text().contains("a small step"));
    assert_eq!(app.chosen(), "and");
    app.tap("Delete Repeated Word");
    assert_eq!(app.chosen(), "tpyo");
    // The box takes any words.
    app.keys("ctrl-a");
    app.typed("slip");
    app.tap("Change");
    assert!(app.text().contains("and a slip of blokjar"));
    assert_eq!(app.chosen(), "blokjar");
    app.tap("Add to Dictionary");
    assert_eq!(app.chosen(), "lst");
    app.tap("suggestion list");
    app.tap("Change");
    assert!(app.text().contains("One list thing."));
    assert!(app.shows("No mistakes left"), "{}", app.text());
    app.press("enter");
    assert!(!app.shows("Close Spelling"));
    // The keys are for the text again.
    app.keys("ctrl-end");
    app.typed("x");
    assert!(app.text().ends_with('x'));
}

#[gpui::test]
fn the_panel_changes_a_word_everywhere(cx: &mut TestAppContext) {
    let mut app = with(cx, &["Smal is a smal word with qwzx and Qwzx.", ENGLISH]);
    app.keys("f7");
    app.tap("Change All");
    assert!(app.text().starts_with("Small is a small word"));
    assert_eq!(app.chosen(), "qwzx");
    app.tap("Ignore All");
    assert!(app.shows("No mistakes left"));
    // One step back undoes all of it.
    app.keys("ctrl-z");
    assert!(app.text().starts_with("Smal is a smal word"));
    // The panel goes along with the text.
    assert!(app.shows("Change All"));
    app.keys("escape");
    assert!(!app.shows("Change All"));
}

#[gpui::test]
fn the_panel_goes_where_the_caret_goes(cx: &mut TestAppContext) {
    let mut app = with(cx, &["A smal word and a tpyo.", ENGLISH]);
    app.keys("f7");
    let at = spot(&mut app, "tpyo");
    app.click(at, MouseButton::Left, 1, Modifiers::none());
    app.cx.run_until_parked();
    assert!(app.shows("suggestion typo"));
    app.tap("Change");
    assert!(app.text().starts_with("A smal word and a typo."));
    // Only one panel is there at a time.
    app.keys("ctrl-f");
    assert!(app.shows("Close Find") && !app.shows("Close Spelling"));
    app.keys("f7");
    assert!(!app.shows("Close Find") && app.shows("Close Spelling"));
}

#[gpui::test]
fn the_panel_leaves_a_header_for_the_text(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "A smal word."]);
    app.run(Act::Margin(false));
    app.typed("Tide");
    app.keys("f7");
    assert_eq!(app.chosen(), "smal");
    assert!(app.session(|s| s.margin().is_none()));
    app.press("enter");
    assert!(app.text().contains("A small word."));
}

#[gpui::test]
fn the_panel_says_what_it_could_not_read(cx: &mut TestAppContext) {
    let folder = Folder::new("panel-french");
    let french =
        |text: &str| format!("<w:p><w:r><w:rPr><w:lang w:val=\"fr-FR\"/></w:rPr><w:t>{text}</w:t></w:r></w:p>");
    let file = folder.document("b.docx", &(p(ENGLISH) + &french("Bonjour le monde.")));
    let mut app = start_in(folder, Some(file), cx);
    app.keys("f7");
    assert!(app.shows("No mistakes") && app.shows("Not checked"));
    app.keys("escape ctrl-a delete f7");
    assert!(app.shows("No mistakes") && !app.shows("Not checked"));
}

#[gpui::test]
fn the_next_mistake_comes_with_its_menu(cx: &mut TestAppContext) {
    let mut app = with(cx, &["A smal word and a tpyo.", ENGLISH]);
    app.keys("alt-f7");
    assert!(app.chosen() == "smal" && app.shows("small"));
    app.keys("escape alt-f7");
    assert_eq!(app.chosen(), "tpyo");
    app.keys("down");
    app.press("enter");
    assert!(app.text().starts_with("A smal word and a typo."));
}

#[gpui::test]
fn marks_can_be_left_out(cx: &mut TestAppContext) {
    let mut app = with(cx, &["A smal word.", ENGLISH]);
    app.tap("Review tab");
    app.tap("Mark Mistakes");
    app.tap("Not in This Document");
    assert_eq!(marked(&mut app), Vec::<String>::new());
    assert!(app.part("word/settings.xml").contains("w:hideSpellingErrors"));
    assert!(settings(&app).checking.marks);
    app.tap("Mark Mistakes");
    app.tap("Never");
    assert!(!settings(&app).checking.marks);
    assert_eq!(marked(&mut app), Vec::<String>::new());
    // The panel is there all the same.
    app.keys("f7");
    assert_eq!(app.chosen(), "smal");
    app.keys("escape");
    app.tap("Mark Mistakes");
    app.tap("As You Type");
    assert!(settings(&app).checking.marks);
    assert!(!app.part("word/settings.xml").contains("w:hideSpellingErrors"));
    assert_eq!(marked(&mut app), ["smal"]);
}

#[gpui::test]
fn text_can_be_in_another_language(cx: &mut TestAppContext) {
    let mut app = with(cx, &["Colour is fine.", ENGLISH]);
    app.keys("ctrl-a");
    app.tap("Review tab");
    app.tap("Language…");
    app.tap("row English (United Kingdom)");
    app.tap("Done");
    assert!(app.xml().contains("<lang val=\"en-GB\"/>"));
    app.tap("Language…");
    app.tap("Check spelling");
    app.tap("Detect the language");
    app.tap("Done");
    assert!(app.xml().contains("<noProof/>") && app.xml().contains("en-GB"));
    assert!(!settings(&app).checking.guess);
    app.tap("Language…");
    app.tap("Cancel");
    assert!(app.xml().contains("<noProof/>"));
}

#[gpui::test]
fn readers_hear_of_mistakes(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "A smal mistake and and a tpyo."]);
    let tree = app.tree();
    let nodes = tree["nodes"].as_object().unwrap().values();
    let said: Vec<&str> = nodes.filter_map(|n| n["aria"]["description"].as_str()).collect();
    assert!(said.contains(&"Marked for spelling: smal, and, tpyo"), "{said:?}");
}

/// Whoever works with the keyboard alone must never have to look for the panel again.
#[gpui::test]
fn the_keys_stay_in_the_panel(cx: &mut TestAppContext) {
    let mut app = with(cx, &["The the word is smal and and a tpyo.", ENGLISH]);
    app.keys("f7");
    assert_eq!(app.chosen(), "the");
    // From the button for a word that is there twice to the box for one that is wrong, and back.
    app.press("enter");
    assert_eq!(app.chosen(), "smal");
    app.press("enter");
    assert_eq!(app.chosen(), "and");
    app.press("enter");
    assert_eq!(app.chosen(), "tpyo");
    app.press("enter");
    assert_eq!(app.text().lines().next(), Some("The word is small and a typo."));
    assert!(app.shows("No mistakes left"));
    app.press("enter");
    assert!(!app.shows("Close Spelling"));
}

#[gpui::test]
fn the_panel_finds_the_word_that_was_just_typed(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "A line."]);
    app.keys("ctrl-end");
    app.typed(" Anothr");
    assert_eq!(marked(&mut app), Vec::<String>::new());
    app.keys("f7");
    assert_eq!(app.chosen(), "Anothr");
    app.press("enter");
    assert!(app.text().ends_with("Another"));
}

/// Nobody who typed a word and saved expects it to be gone.
#[gpui::test]
fn a_word_in_the_box_is_saved_too(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "The blokjar is a qwzx."]);
    app.tap("Review tab");
    app.tap("Dictionary…");
    app.typed("blokjar qwzx");
    app.tap("Save");
    assert_eq!(marked(&mut app), Vec::<String>::new());
    let kept = std::fs::read_to_string(app.folder.at("state").join("dictionary.txt")).unwrap();
    assert_eq!(kept, "blokjar\nqwzx\n");
}

#[gpui::test]
fn words_that_cannot_be_kept_are_told(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "The blokjar is here."]);
    // It is not a text at all, and may be worth something to somebody.
    let file = app.folder.at("state").join("dictionary.txt");
    std::fs::write(&file, b"caf\xE9\n").unwrap();
    ask_about(&mut app, "blokjar");
    app.tap("Add to Dictionary");
    assert_eq!(marked(&mut app), Vec::<String>::new());
    assert!(app.problem().is_some_and(|p| p.starts_with("The file with your words could not be changed.")));
    assert_eq!(std::fs::read(&file).unwrap(), b"caf\xE9\n");
}

/// What another Write added is known from the next time that somebody asks.
#[gpui::test]
fn words_of_another_write_are_known(cx: &mut TestAppContext) {
    let mut app = with(cx, &[ENGLISH, "The blokjar is a tpyo."]);
    assert_eq!(marked(&mut app), ["blokjar", "tpyo"]);
    std::fs::write(app.folder.at("state").join("dictionary.txt"), "blokjar\n").unwrap();
    app.keys("f7");
    assert_eq!(app.chosen(), "tpyo");
}

/// Somebody reads another page than the one that the caret is on.
#[gpui::test]
fn marks_do_not_move_the_view(cx: &mut TestAppContext) {
    let many: Vec<&str> = std::iter::repeat_n(ENGLISH, 120).collect();
    let mut app = with(cx, &many);
    app.tap("Review tab");
    let at = app.caret();
    let delta = gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(-1500.0)));
    app.cx.simulate_event(gpui::ScrollEvent { position: at, delta, ..Default::default() });
    let seen = app.view();
    assert!(seen.0 > 0);
    app.tap("Mark Mistakes");
    app.tap("Not in This Document");
    assert_eq!(app.view(), seen);
}
