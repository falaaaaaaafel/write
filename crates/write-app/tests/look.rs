//! A dark window, with white pages or dark ones.
mod util;
use gpui::{Hsla, TestAppContext};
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
    let made = |app: &mut App| app.session(|s| s.pdf(PdfWishes::default()).make().unwrap());
    let bright = made(&mut app);
    app.run(Act::Appearance(Appearance::Dark));
    app.run(Act::DarkPage);
    assert_eq!(made(&mut app).bytes.len(), bright.bytes.len());
}
