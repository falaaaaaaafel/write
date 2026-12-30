//! Every command for pages, pressed in the window and looked up in the saved file.
mod util;
use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use util::*;

fn written(paras: &[&str], cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    for (i, p) in paras.iter().enumerate() {
        if i > 0 {
            app.keys("enter");
        }
        app.typed(p);
    }
    app
}

fn para(props: &str, text: &str) -> String {
    let props = if props.is_empty() { String::new() } else { format!("<pPr>{props}</pPr>") };
    format!("<p>{props}<r><t>{text}</t></r></p>")
}

fn fill(app: &mut App, name: &'static str, text: &str) {
    app.tap(name);
    app.keys("ctrl-a");
    app.typed(text);
}

/// The setup of the last section in the saved file.
fn setup(app: &mut App) -> String {
    let xml = app.part("word/document.xml").replace("w:", "");
    xml[xml.rfind("<sectPr").unwrap()..xml.rfind("</sectPr>").unwrap()].into()
}

fn has(app: &mut App, what: &str) {
    let s = setup(app);
    assert!(s.contains(what), "no {what} in {s}");
}

/// What is in a header or footer of the saved file, without prefixes and without what comes before.
fn margin(app: &mut App, name: &str) -> String {
    let xml = app.part(name).replace("w:", "").replace(" xml:space=\"preserve\"", "");
    xml[xml.find("<p>").or(xml.find("<p ")).unwrap()..xml.rfind("</").unwrap()].into()
}

const PAGE: &str = "<r><fldChar fldCharType=\"begin\"/><instrText> PAGE </instrText><fldChar fldCharType=\"separate\"/><t>1</t><fldChar fldCharType=\"end\"/></r>";

#[gpui::test]
fn breaks_and_blank_pages(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb and flow"], cx);
    app.keys("home ctrl-right");
    app.tap("Insert tab");
    app.tap("Page Break");
    let broken = "<p><r><t>Ebb </t><br type=\"page\"/></r></p>".to_string();
    assert_eq!(app.xml(), broken.clone() + &para("", "and flow"));
    assert_eq!(app.desk(|d| d.pages()), 2);
    // The text has the caret, on the new page.
    app.typed("so ");
    assert_eq!(app.xml(), broken.clone() + &para("", "so and flow"));
    app.keys("ctrl-z ctrl-z");
    assert_eq!(app.xml(), para("", "Ebb and flow"));
    app.keys("ctrl-enter");
    assert_eq!(app.xml(), broken.clone() + &para("", "and flow"));
    app.keys("ctrl-z");
    app.tap("Blank Page");
    assert_eq!(app.xml(), broken.clone() + "<p><r><br type=\"page\"/></r></p>" + &para("", "and flow"));
    app.keys("ctrl-z");
    app.tap("Layout tab");
    app.tap("Breaks");
    app.tap("Page Break");
    assert_eq!(app.xml(), broken + &para("", "and flow"));
}

#[gpui::test]
fn margins_orientation_and_size(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.tap("Layout tab");
    let choices = [
        ("Normal", "<pgMar top=\"1440\" right=\"1440\" bottom=\"1440\" left=\"1440\""),
        ("Narrow", "<pgMar top=\"720\" right=\"720\" bottom=\"720\" left=\"720\""),
        ("Moderate", "<pgMar top=\"1440\" right=\"1080\" bottom=\"1440\" left=\"1080\""),
        ("Wide", "<pgMar top=\"1440\" right=\"2880\" bottom=\"1440\" left=\"2880\""),
        ("Thesis", "<pgMar top=\"2268\" right=\"1701\" bottom=\"1701\" left=\"2268\""),
        ("Mirrored", "<pgMar top=\"1440\" right=\"1440\" bottom=\"1440\" left=\"1800\""),
    ];
    for (name, margins) in choices {
        app.tap("Margins");
        app.tap(name);
        has(&mut app, margins);
        let settings = app.part("word/settings.xml");
        assert_eq!(settings.contains("<w:mirrorMargins/>"), name == "Mirrored", "{name}");
    }
    app.tap("Margins");
    app.tap("Normal");
    assert!(!app.part("word/settings.xml").contains("<w:mirrorMargins/>"));

    for (name, size) in [
        ("A5", "<pgSz w=\"8391\" h=\"11906\"/>"),
        ("F4", "<pgSz w=\"12189\" h=\"18709\"/>"),
        ("Letter", "<pgSz w=\"12240\" h=\"15840\"/>"),
        ("A4", "<pgSz w=\"11906\" h=\"16838\"/>"),
    ] {
        app.tap("Size");
        app.tap(name);
        has(&mut app, size);
    }
    app.tap("Orientation");
    app.tap("Landscape");
    has(&mut app, "<pgSz w=\"16838\" h=\"11906\" orient=\"landscape\"/>");
    // Other paper lies on its side as well.
    app.tap("Size");
    app.tap("A5");
    has(&mut app, "<pgSz w=\"11906\" h=\"8391\" orient=\"landscape\"/>");
    app.tap("Orientation");
    app.tap("Portrait");
    has(&mut app, "<pgSz w=\"8391\" h=\"11906\"/>");
}

#[gpui::test]
fn boxes_for_paragraphs_in_the_ribbon(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.tap("Layout tab");
    fill(&mut app, "Indent Left", "1 in");
    app.keys("enter");
    assert_eq!(app.xml(), para("<ind left=\"1440\"/>", "Tide"));
    // The text has the caret again.
    app.typed("s");
    assert_eq!(app.xml(), para("<ind left=\"1440\"/>", "Tides"));
    // An arrow, or going to another box, is enough.
    app.tap("Spacing Before");
    app.keys("up");
    assert_eq!(app.xml(), para("<spacing before=\"120\"/><ind left=\"1440\"/>", "Tides"));
    app.keys("up");
    assert_eq!(app.xml(), para("<spacing before=\"240\"/><ind left=\"1440\"/>", "Tides"));
    fill(&mut app, "Spacing After", "3");
    app.tap("Indent Right");
    assert_eq!(app.xml(), para("<spacing before=\"240\" after=\"60\"/><ind left=\"1440\"/>", "Tides"));
    app.keys("ctrl-a");
    app.typed("0.5 in");
    app.keys("enter");
    assert_eq!(app.xml(), para("<spacing before=\"240\" after=\"60\"/><ind left=\"1440\" right=\"720\"/>", "Tides"));
    // Escape forgets what was typed.
    fill(&mut app, "Indent Right", "3 in");
    app.keys("escape");
    assert!(app.xml().contains("right=\"720\""));
    // What makes no sense is told and not done.
    fill(&mut app, "Spacing Before", "9999");
    app.keys("enter");
    assert!(app.problem().unwrap().contains("Spacing Before"));
    assert!(app.xml().contains("before=\"240\""));
    app.tap("Paragraph…");
    assert!(app.shows("Cancel"));
    app.keys("escape");
}

/// A number that was typed is for the text that was selected then, and not for what is clicked on.
#[gpui::test]
fn a_box_is_about_the_text_from_before_the_click(cx: &mut TestAppContext) {
    let mut app = written(&["Ebb", "Flow"], cx);
    app.tap("Layout tab");
    let second = app.caret();
    app.keys("up");
    fill(&mut app, "Indent Left", "1 in");
    app.click(second, MouseButton::Left, 1, Modifiers::none());
    app.cx.run_until_parked();
    assert_eq!(app.xml(), para("<ind left=\"1440\"/>", "Ebb") + &para("", "Flow"));
}

#[gpui::test]
fn page_setup_by_its_numbers(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    let before = setup(&mut app);
    app.tap("Layout tab");
    app.tap("Page Setup…");
    app.tap("Done");
    assert_eq!(setup(&mut app), before, "nothing changes that was not touched");

    app.tap("Page Setup…");
    app.tap("Paper");
    fill(&mut app, "Width", "10 in");
    fill(&mut app, "Height", "12 in");
    app.tap("Margins");
    fill(&mut app, "Top margin", "1 in");
    fill(&mut app, "Bottom margin", "2 in");
    fill(&mut app, "Left margin", "1.5 in");
    fill(&mut app, "Right margin", "0.5 in");
    fill(&mut app, "Gutter", "0.25 in");
    app.tap("Headers");
    fill(&mut app, "Header from top", "0.4 in");
    fill(&mut app, "Footer from bottom", "0.6 in");
    app.tap("Different first page");
    app.tap("Different odd and even pages");
    app.tap("Done");
    has(&mut app, "<pgSz w=\"14400\" h=\"17280\"/>");
    has(
        &mut app,
        "<pgMar top=\"1440\" right=\"720\" bottom=\"2880\" left=\"2160\" header=\"576\" footer=\"864\" gutter=\"360\"/>",
    );
    has(&mut app, "<titlePg/>");
    assert!(app.part("word/settings.xml").contains("<w:evenAndOddHeaders/>"));

    // The margins turn with the paper.
    app.tap("Page Setup…");
    app.tap("Landscape");
    app.tap("Mirror margins");
    app.tap("Done");
    has(&mut app, "<pgSz w=\"17280\" h=\"14400\" orient=\"landscape\"/>");
    has(&mut app, "<pgMar top=\"2160\" right=\"1440\" bottom=\"720\" left=\"2880\"");
    assert!(app.part("word/settings.xml").contains("<w:mirrorMargins/>"));

    // The list of papers fills in the size, and an impossible page is refused.
    app.tap("Size");
    app.tap("More Paper Sizes…");
    app.tap("Paper size list");
    app.tap("option A5");
    app.tap("Margins");
    fill(&mut app, "Inside margin", "20 in");
    app.tap("Done");
    assert!(app.shows("wrong"));
    fill(&mut app, "Inside margin", "1 in");
    app.tap("Done");
    assert!(!app.shows("wrong"));
    has(&mut app, "<pgSz w=\"11906\" h=\"8391\" orient=\"landscape\"/>");
}

/// A section that begins on the right is bound there too, unless something else was chosen.
#[gpui::test]
fn setup_of_pages_from_the_right(cx: &mut TestAppContext) {
    let mut app = written(&["One"], cx);
    app.tap("Layout tab");
    let ends = |app: &mut App| {
        let xml = setup(app);
        (xml.contains("<bidi/>"), xml.contains("<rtlGutter/>"))
    };
    app.tap("Page Setup…");
    fill(&mut app, "Gutter", "0.5 in");
    app.tap("Section");
    app.tap("Right to left");
    app.tap("Done");
    assert_eq!(ends(&mut app), (true, true));
    let text = app.session(|s| s.section().body());
    assert_eq!((text.x, (595.3 - text.right()).round()), (72.0, 108.0));

    // In a book the inner margin is the one on the right.
    app.tap("Page Setup…");
    app.tap("Mirror margins");
    fill(&mut app, "Outside margin", "2 in");
    app.tap("Done");
    assert_eq!(app.session(|s| (s.section().margins.left, s.section().margins.right)), (144.0, 72.0));
    app.tap("Margins");
    assert!(app.shows("Mirrored"));
    app.keys("escape");

    // The binding can be on the other side, and the direction can go without it.
    app.tap("Page Setup…");
    app.tap("Left");
    app.tap("Done");
    assert_eq!(ends(&mut app), (true, false));
    app.tap("Page Setup…");
    app.tap("Section");
    app.tap("Left to right");
    app.tap("Done");
    assert_eq!(ends(&mut app), (false, false));
}

#[gpui::test]
fn setup_for_one_section_or_all(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    let wide =
        |app: &mut App| app.session(|s| s.layout().sections.iter().map(|s| s.size.0 > s.size.1).collect::<Vec<_>>());
    assert_eq!(wide(&mut app), [false, false, false, false, true]);
    app.tap("Layout tab");
    app.tap("Page Setup…");
    app.tap("Landscape");
    app.tap("Done");
    assert_eq!(wide(&mut app), [true, false, false, false, true]);
    app.tap("Page Setup…");
    app.tap("Portrait");
    app.tap("Apply to list");
    app.tap("option Whole document");
    app.tap("Done");
    assert_eq!(wide(&mut app), [false; 5]);
    app.keys("ctrl-z");
    assert_eq!(wide(&mut app), [true, false, false, false, true]);
}

#[gpui::test]
fn a_header_is_written_in_its_place(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.tap("View tab");
    app.tap("One Page");
    app.tap("Insert tab");
    assert!(!app.shows("Header & Footer tab"));
    app.tap("Header");
    // Its tab comes with it.
    assert!(app.shows("Header & Footer tab") && app.shows("Close Header and Footer"));
    app.typed("Handbook");
    assert_eq!(margin(&mut app, "word/header1.xml"), para("<pStyle val=\"Header\"/>", "Handbook"));
    app.tap("Go to Footer");
    app.typed("page ");
    app.keys("alt-shift-p");
    let page = PAGE.replace("<r>", "<r><t>page </t>");
    assert_eq!(margin(&mut app, "word/footer1.xml"), format!("<p><pPr><pStyle val=\"Footer\"/></pPr>{page}</p>"));
    // The sign next to the header leads there.
    app.tap("Header");
    app.typed("The ");
    assert!(margin(&mut app, "word/header1.xml").contains("<t>The Handbook</t>"));
    app.tap("Close Header and Footer");
    assert!(!app.shows("Header & Footer tab") && app.shows("Blank Page"), "the tab from before is back");
    app.typed("s");
    assert_eq!(app.xml(), para("", "Tides"));
    // Two clicks lead there too, and Escape leads back.
    let top = app.caret() - point(px(0.0), px(30.0));
    app.click(top, MouseButton::Left, 1, Modifiers::none());
    app.click(top, MouseButton::Left, 2, Modifiers::none());
    assert!(app.shows("Close Header and Footer"));
    app.keys("escape");
    assert!(!app.shows("Close Header and Footer"));
    assert_eq!(app.xml(), para("", "Tides"));
}

#[gpui::test]
fn headers_of_their_own_for_some_pages(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.keys("ctrl-enter ctrl-enter ctrl-home");
    app.tap("Insert tab");
    app.tap("Header");
    app.typed("all");
    app.tap("Different First Page");
    has(&mut app, "<titlePg/>");
    assert!(app.shows("First Page Header"));
    app.typed("first");
    app.tap("Next");
    assert!(app.shows("Header") && !app.shows("First Page Header"));
    app.tap("Different Odd & Even Pages");
    assert!(app.part("word/settings.xml").contains("<w:evenAndOddHeaders/>"));
    assert!(app.shows("Even Page Header"));
    app.typed("even");
    app.tap("Previous");
    assert!(app.shows("First Page Header"));
    let texts = ["header1", "header2", "header3"].map(|n| margin(&mut app, &format!("word/{n}.xml")));
    for (xml, text) in texts.iter().zip(["all", "first", "even"]) {
        assert!(xml.contains(&format!("<t>{text}</t>")), "{xml}");
    }
    app.tap("Different First Page");
    assert!(!setup(&mut app).contains("titlePg"));
    assert!(app.shows("Header"));
    app.tap("Different Odd & Even Pages");
    assert!(!app.part("word/settings.xml").contains("evenAndOddHeaders"));
    fill(&mut app, "Header from Top", "0.3 in");
    app.keys("enter");
    has(&mut app, "header=\"432\"");
    fill(&mut app, "Footer from Bottom", "0.7 in");
    app.keys("enter");
    has(&mut app, "footer=\"1008\"");
    assert!(app.shows("Close Header and Footer"), "the caret is still in the header");
}

#[gpui::test]
fn page_numbers_from_the_list(cx: &mut TestAppContext) {
    let mut app = written(&["Tide"], cx);
    app.tap("Insert tab");
    let places = [
        ("Top Left", "header1", ""),
        ("Top Center", "header1", "<jc val=\"center\"/>"),
        ("Top Right", "header1", "<jc val=\"right\"/>"),
        ("Bottom Right", "footer1", "<jc val=\"right\"/>"),
        ("Bottom Center", "footer1", "<jc val=\"center\"/>"),
        ("Bottom Left", "footer1", ""),
    ];
    for (name, part, align) in places {
        app.tap("Page Number");
        app.tap(name);
        let style = if part == "header1" { "Header" } else { "Footer" };
        let xml = margin(&mut app, &format!("word/{part}.xml"));
        assert_eq!(
            xml.replace("<jc val=\"left\"/>", ""),
            format!("<p><pPr><pStyle val=\"{style}\"/>{align}</pPr>{PAGE}</p>"),
            "{name}"
        );
    }
    app.tap("Page Number");
    app.tap("Format Page Numbers…");
    app.tap("Number format list");
    app.tap("option i, ii, iii, …");
    app.tap("Page numbering list");
    app.tap("option Start at");
    fill(&mut app, "First number", "4");
    app.keys("enter");
    has(&mut app, "<pgNumType fmt=\"lowerRoman\" start=\"4\"/>");
    assert_eq!(app.session(|s| s.layout().pages[0].label.clone()), "iv");
    app.tap("Page Number");
    app.tap("Format Page Numbers…");
    app.tap("Page numbering list");
    app.tap("option Start at 1");
    app.tap("Done");
    has(&mut app, "<pgNumType fmt=\"lowerRoman\"/>");

    app.tap("Page Number");
    app.tap("Remove Page Numbers");
    assert!(!app.part("word/header1.xml").contains("PAGE") && !app.part("word/footer1.xml").contains("PAGE"));
    // With nothing left to remove, the command does nothing.
    app.tap("Page Number");
    app.tap("Remove Page Numbers");
    app.keys("escape");
    app.tap("Page Number");
    app.tap("Page Number at the Caret");
    app.typed(" of ");
    app.tap("Page Number");
    app.tap("Number of Pages at the Caret");
    let xml = app.xml();
    assert!(xml.contains("<t>Tide</t>") && xml.contains(" PAGE ") && xml.contains(" NUMPAGES "), "{xml}");
}
