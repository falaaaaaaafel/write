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

/// What a part of the window says to a screen reader.
fn says(app: &mut App, id: &str) -> Option<String> {
    let tree = app.tree();
    let id = format!("Name(\"{id}\")");
    let mut nodes = tree["nodes"].as_object().unwrap().values();
    let node = nodes.find(|n| n["element_id"] == id.as_str())?;
    Some(node["aria"]["label"].as_str().unwrap_or_default().to_string())
}

#[gpui::test]
fn a_verse_is_found_and_put_in(cx: &mut TestAppContext) {
    let mut app = with("Firman Allah:", cx);
    look_for(&mut app, "2:255");
    assert!(app.shows("row Al-Baqarah 2:255"));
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
    let said = says(&mut app, "preview").unwrap();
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
    assert!(says(&mut app, "preview").unwrap().ends_with("[2]: 184)"));
    end(&mut app, "To verse", "185");
    assert!(says(&mut app, "preview").unwrap().ends_with("[2]: 184–185)"));
    end(&mut app, "From verse", "183");
    app.keys("enter");
    assert!(app.text().ends_with("(QS. Al-Baqarah [2]: 183–185)"), "{}", app.text());
}

#[gpui::test]
fn what_cannot_be_put_in_is_told(cx: &mut TestAppContext) {
    let mut app = with("Kata", cx);
    look_for(&mut app, "qwerty");
    assert!(!app.shows("Whole Surah"));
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
    assert_eq!(says(&mut app, "preview"), Some(text.clone()));
    app.tap("Insert");
    assert_eq!(app.text(), format!("Kata {text}"));
    let xml = app.xml();
    assert!(xml.contains("cs=\"Amiri Quran\"") && xml.contains("<szCs val=\"48\"/>"), "{xml}");
    let kept = Quoting {
        khat: "Amiri Quran".into(),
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
    assert_eq!(says(&mut app, "source").as_deref(), Some("Text: Tanzil Project, tanzil.net"));
    app.tap("source");
    assert_eq!(app.cx.opened_url().as_deref(), Some("https://tanzil.net"));
}

#[gpui::test]
fn a_long_surah_is_not_all_in_the_preview(cx: &mut TestAppContext) {
    let mut app = with("", cx);
    look_for(&mut app, "al baqarah");
    app.tap("Whole Surah");
    let said = says(&mut app, "preview").unwrap();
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
