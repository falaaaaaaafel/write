//! Quoting in the window: verses of the Qur'an, and the letters that Arabic words are written with in another script.
mod util;
use gpui::TestAppContext;
use util::*;
use write_app::act::Act;
use write_session::{Quoting, Reference, Settings};

/// A document with this text, and the caret at its end.
fn with(text: &str, cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    app.widen();
    app.typed(text);
    app.tap("Insert tab");
    app
}

/// Opens the dialog and looks for something.
fn look_for(app: &mut App, what: &str) {
    app.tap("Qur’an Verse…");
    app.typed(what);
}

fn verse(surah: u16, n: u16) -> &'static str {
    write_quran::verse(surah, n).unwrap()
}

#[gpui::test]
fn a_verse_is_found_and_put_in(cx: &mut TestAppContext) {
    let mut app = with("Firman Allah:", cx);
    look_for(&mut app, "2:255");
    assert!(app.shows("row Al-Baqarah 2:255"));
    assert!(app.told("0").is_some_and(|d| verse(2, 255).starts_with(d.trim_end_matches('…'))));
    app.keys("enter");
    let text = app.text();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines[0], "Firman Allah:");
    assert_eq!(lines[1], format!("\u{FD3F}{}\u{A0}\u{6DD}٢٥٥\u{FD3E}", verse(2, 255)));
    assert_eq!(lines[2], "(QS. Al-Baqarah [2]: 255)");
    assert!(app.xml().contains("cs=\"DigitalKhatt New Madina\""));
    // The text goes on after it, and one step takes it back.
    app.typed(".");
    assert!(app.text().ends_with("255)."));
    app.keys("ctrl-z ctrl-z");
    assert_eq!(app.text(), "Firman Allah:");
}

#[gpui::test]
fn all_surahs_are_there_before_anything_is_typed(cx: &mut TestAppContext) {
    let mut app = with("", cx);
    app.tap("Qur’an Verse…");
    assert!(app.shows("row 1. Al-Fatihah") && app.shows("row 2. Al-Baqarah"));
    app.keys("down down");
    let said = app.says("preview").unwrap();
    assert!(said.contains(verse(3, 1)) && said.ends_with("[3]: 1)"), "{said}");
    app.keys("enter");
    assert!(app.text().ends_with("[3]: 1)"), "{}", app.text());
}

#[gpui::test]
fn verses_that_follow_each_other_go_in_together(cx: &mut TestAppContext) {
    let mut app = with("", cx);
    look_for(&mut app, "al ikhlas");
    app.tap("Whole Surah");
    app.keys("enter");
    assert!(app.text().ends_with("(QS. Al-Ikhlas [112]: 1–4)"), "{}", app.text());
    app.keys("ctrl-z");

    // The last one goes along with the first until it is another.
    look_for(&mut app, "2:183");
    let end = |app: &mut App, name: &'static str, n: &str| {
        app.tap(name);
        app.keys("ctrl-a");
        app.typed(n);
    };
    end(&mut app, "From verse", "184");
    assert!(app.says("preview").unwrap().ends_with("[2]: 184)"));
    end(&mut app, "To verse", "185");
    assert!(app.says("preview").unwrap().ends_with("[2]: 184–185)"));
    end(&mut app, "From verse", "183");
    app.keys("enter");
    assert!(app.text().ends_with("(QS. Al-Baqarah [2]: 183–185)"), "{}", app.text());
}

#[gpui::test]
fn what_cannot_be_put_in_is_told(cx: &mut TestAppContext) {
    let mut app = with("Kata", cx);
    look_for(&mut app, "qwerty");
    assert!(!app.shows("Whole Surah"));
    assert_eq!(app.says("preview").as_deref(), Some("Nothing is chosen yet"));
    app.keys("enter");
    assert!(app.shows("wrong"));
    for (from, to) in [("255", "300"), ("255", "254"), ("0", "3"), ("", "3")] {
        app.keys("escape");
        look_for(&mut app, "2:1");
        for (name, n) in [("From verse", from), ("To verse", to)] {
            app.tap(name);
            app.keys("ctrl-a backspace");
            app.typed(n);
        }
        app.keys("enter");
        assert!(app.shows("wrong"), "{from} to {to}");
    }
    // On its way to nothing, the size was one of those that there are.
    for size in ["", "0", "x"] {
        app.keys("escape");
        look_for(&mut app, "2:1");
        app.tap("Font Size");
        app.keys("end backspace backspace");
        app.typed(size);
        app.tap("Insert");
        assert!(app.shows("wrong"), "{size}");
    }
    app.keys("escape");
    assert_eq!(app.text(), "Kata");
}

#[gpui::test]
fn how_verses_stand_is_chosen_and_kept(cx: &mut TestAppContext) {
    let mut app = with("Kata", cx);
    look_for(&mut app, "قل هو الله احد");
    assert!(app.shows("row Al-Ikhlas 112:1"));
    // The line above a surah is only offered where there is one.
    app.tap("Bismillah above");
    for name in ["In the Sentence", "Verse brackets", "Verse numbers", "Arabic"] {
        app.tap(name);
    }
    for (name, value) in [("Font", "Amiri Quran"), ("Font Size", "24")] {
        app.tap(name);
        app.keys("ctrl-a");
        app.typed(value);
    }
    let line = write_quran::bismillah(112).unwrap();
    let text = format!("{line} {} [الإخلاص: ١]", verse(112, 1));
    assert_eq!(app.says("preview"), Some(text.clone()));
    app.tap("Insert");
    assert_eq!(app.text(), format!("Kata {text}"));
    let xml = app.xml();
    assert!(xml.contains("cs=\"Amiri Quran\"") && xml.contains("<szCs val=\"48\"/>"), "{xml}");
    let kept = Quoting {
        font: "Amiri Quran".into(),
        size: 24.0,
        apart: false,
        brackets: false,
        numbers: false,
        bismillah: true,
        reference: Reference::Arabic,
    };
    assert_eq!(Settings::load(Some(&app.folder.at("state"))).quoting, kept);
    look_for(&mut app, "112:2");
    assert!(!app.shows("Bismillah above"));
    app.keys("enter");
    assert!(app.text().ends_with(&format!(" {} [الإخلاص: ٢]", verse(112, 2))), "{}", app.text());
}

#[gpui::test]
fn it_is_said_where_the_text_is_from(cx: &mut TestAppContext) {
    let mut app = with("", cx);
    app.tap("Qur’an Verse…");
    assert_eq!(app.says("source").as_deref(), Some("Text: Tanzil Project, tanzil.net"));
    app.tap("source");
    assert_eq!(app.cx.opened_url().as_deref(), Some("https://tanzil.net"));
}

#[gpui::test]
fn a_long_surah_is_not_all_in_the_preview(cx: &mut TestAppContext) {
    let mut app = with("", cx);
    look_for(&mut app, "al baqarah");
    app.tap("Whole Surah");
    let said = app.says("preview").unwrap();
    assert!(said.contains(verse(2, 1)) && said.chars().count() < 2000, "{}", said.chars().count());
    app.keys("enter");
    assert!(app.text().contains(verse(2, 286)) && app.text().ends_with("[2]: 1–286)"));
}

// --- Letters ------------------------------------------------------------------------------------

#[gpui::test]
fn letters_with_marks_are_put_in_while_one_types(cx: &mut TestAppContext) {
    let mut app = with("", cx);
    app.tap("Transliteration");
    app.typed("al-Qur");
    app.tap("ʾ");
    app.tap("ā");
    app.typed("n, ");
    for letter in ["Ṣ", "a", "ḥ", "ī", "ḥ"] {
        if letter == "a" { app.typed("a") } else { app.tap(letter) }
    }
    assert_eq!(app.text(), "al-Qurʾān, Ṣaḥīḥ");
    // Where a letter says little by itself, it is told what it is for.
    assert_eq!(app.says("ʾ").as_deref(), Some("ʾ hamza"));
    assert_eq!(app.told("ḥ").as_deref(), Some("ḥ for ح"));
    // They are Latin letters.
    assert!(!app.xml().contains("rtl"));
    // The button, its own cross and Escape take it away.
    app.tap("Transliteration");
    assert!(!app.shows("ḥ"));
    app.tap("Transliteration");
    app.tap("Close Transliteration");
    assert!(!app.shows("ḥ"));
    app.tap("Transliteration");
    app.keys("escape");
    assert!(!app.shows("ḥ"));
}

#[gpui::test]
fn the_letters_make_room_for_other_panels(cx: &mut TestAppContext) {
    let mut app = with("Kata", cx);
    for (open, there) in [(Act::Find, "Close Find"), (Act::Spelling, "Close Spelling")] {
        app.tap("Transliteration");
        assert!(app.shows("ḥ"));
        app.run(open);
        assert!(app.shows(there) && !app.shows("ḥ"), "{there}");
        app.tap("Transliteration");
        assert!(app.shows("ḥ") && !app.shows(there), "{there}");
        app.keys("escape");
    }
}

/// The menu about a mistake takes no place from them.
#[gpui::test]
fn the_letters_stay_while_a_mistake_is_looked_at(cx: &mut TestAppContext) {
    let mut app = with("This is a tpyo in a text that is easy to read.", cx);
    app.tap("Transliteration");
    app.keys("ctrl-home alt-f7");
    assert!(app.shows("typo") && app.shows("ḥ"));
    app.keys("escape");
    assert!(!app.shows("typo") && app.shows("ḥ"));
}

/// A word with any of them is written so on purpose.
#[gpui::test]
fn words_with_these_letters_are_no_mistakes(cx: &mut TestAppContext) {
    let mut app = with("Ini adalah teks yang mudah dibaca oleh semua orang.", cx);
    app.tap("Transliteration");
    let tree = app.tree();
    let nodes = tree["nodes"].as_object().unwrap().values();
    let letters: Vec<String> = nodes
        .filter(|n| n["aria"]["description"].as_str().is_some_and(|d| d.contains(" for ")))
        .map(|n| n["aria"]["label"].as_str().unwrap().split(' ').next().unwrap().to_string())
        .collect();
    assert_eq!(letters.len(), 34);
    for letter in letters {
        app.typed(" zx");
        app.tap(letter.leak());
        app.typed("qxz");
    }
    app.typed(" itu.");
    let wrong: Vec<_> = app.session(|s| s.mistakes().iter().map(|m| m.word.clone()).collect());
    assert_eq!(wrong, Vec::<String>::new());
}

#[gpui::test]
fn the_keys_lead_to_the_letters(cx: &mut TestAppContext) {
    let mut app = with("", cx);
    app.tap("Transliteration");
    // From the text to the tabs, the pages and the letters.
    app.keys("f6 f6 f6");
    // Its cross is the first there, and then the letters as they are read.
    app.keys("right right right right right");
    app.press("enter");
    app.cx.run_until_parked();
    assert_eq!(app.text(), "ḥ");
    app.typed("a");
    assert_eq!(app.text(), "ḥa");
}
