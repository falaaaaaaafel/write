//! A dark window, with white pages or dark ones.
mod util;
use gpui::{Hsla, TestAppContext, px, size};
use util::*;
use write_app::{act::Act, theme};
use write_doc::format::Rgb;
use write_session::{Appearance, PdfWishes};

const WHITE: Rgb = Rgb(255, 255, 255);

fn dark(c: Hsla) -> bool {
    c.l < 0.35
}

#[gpui::test]
fn a_dark_window_has_white_pages_until_told_otherwise(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    assert!(!theme::theme().dark);
    app.keys("alt-w");
    app.tap("Appearance");
    app.tap("Dark");
    assert!(theme::theme().dark && dark(theme::theme().back));
    assert!(!dark(theme::page_color(WHITE)), "the paper stays white");
    app.tap("Dark Page");
    assert!(dark(theme::page_color(WHITE)) && !dark(theme::page_color(Rgb(0, 0, 0))));
    // It is about the window and not about the document.
    assert!(!app.session(|s| s.modified()));
    // Dark pages in a bright window would be of no use.
    app.tap("Appearance");
    app.tap("Light");
    assert!(!theme::theme().dark && !dark(theme::page_color(WHITE)));
    app.tap("Dark Page");
    assert!(!dark(theme::page_color(WHITE)));
    app.keys("alt-w a");
    app.tap("Dark");
    assert!(dark(theme::page_color(WHITE)), "it was not forgotten");
}

#[gpui::test]
fn the_next_start_looks_the_same(cx: &mut TestAppContext) {
    let folder = Folder::new("look");
    let mut app = start_in(folder, None, cx);
    app.run(Act::Appearance(Appearance::Dark));
    app.run(Act::DarkPage);
    let folder = app.folder;
    theme::darken(false, false);
    let mut again = cx.new_app();
    start_in(folder, None, &mut again);
    assert!(theme::theme().dark && dark(theme::page_color(WHITE)));
}

#[gpui::test]
fn a_pdf_stays_as_the_document_is(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    let made = |app: &mut App| {
        let mut job = app.desk(|d| d.session().borrow_mut().pdf(PdfWishes::default()));
        job.time = std::time::UNIX_EPOCH;
        job.make().unwrap()
    };
    let bright = made(&mut app);
    app.run(Act::Appearance(Appearance::Dark));
    app.run(Act::DarkPage);
    assert!(made(&mut app).bytes == bright.bytes);
}

#[gpui::test]
fn larger_words_leave_the_pages_as_they_are(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    app.cx.simulate_resize(size(px(1500.0), px(960.0)));
    app.run(Act::Rulers);
    let page = |app: &mut App| app.desk(|d| d.scale());
    let (before, save) = (page(&mut app), app.place("Save").size);
    app.run(Act::Resize(Some(150)));
    assert_eq!(page(&mut app), before);
    assert_eq!(app.place("Save").size, save.map(|n| n * 1.5));
    // The mouse still finds what lies on the pages and on the ruler.
    let at = app.desk(|d| d.in_window(0, 100.0, 300.0));
    app.click(at, gpui::MouseButton::Left, 2, Default::default());
    assert!(!app.chosen().is_empty());
    app.tap("Horizontal Ruler");
    assert!(app.session(|s| s.modified()), "a tab stop");
    // A small window keeps every button within reach, and a larger one gets the size back.
    app.cx.simulate_resize(size(px(720.0), px(480.0)));
    assert_eq!(app.place("Save").size, save);
    app.cx.simulate_resize(size(px(1500.0), px(960.0)));
    assert_eq!(app.place("Save").size, save.map(|n| n * 1.5));
}
