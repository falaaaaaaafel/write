//! Sections and columns: what the window offers for them, pressed there and looked up in the saved file.
mod util;
use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use util::*;
use write_app::act::Act;
use write_doc::{
    PageChange, Start,
    format::{Edges, LineStyle, VAlign},
    page::BorderPages,
};
use write_session::Scope;

/// Five paragraphs, a page with plain margins around them, and the caret in the third one.
fn written(cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    app.typed("Ebb");
    for text in ["Flood", "Tide", "Neap", "Spring"] {
        app.keys("enter");
        app.typed(text);
    }
    app.keys("up up home");
    app.tap("Layout tab");
    app
}

/// What tells the sections apart: which paragraphs they have, and one more thing about each.
fn sections<T>(app: &mut App, f: impl Fn(&write_layout::section::Section) -> T) -> Vec<(String, T)> {
    app.session(|s| {
        let body = &s.snapshot().body().blocks;
        let text = |blocks: std::ops::Range<usize>| {
            let mut out = vec![];
            body[blocks].iter().for_each(|b| b.each_para(&mut |p| out.push(p.plain())));
            out.retain(|t| !t.is_empty());
            out.join(" ")
        };
        s.layout().sections.iter().map(|s| (text(s.blocks.clone()), f(s))).collect()
    })
}

fn told<T: Clone>(all: &[(&str, T)]) -> Vec<(String, T)> {
    all.iter().map(|(t, v)| (t.to_string(), v.clone())).collect()
}

fn fill(app: &mut App, name: &'static str, text: &str) {
    app.tap(name);
    app.keys("ctrl-a");
    app.typed(text);
}

fn pick(app: &mut App, list: &'static str, option: &'static str) {
    app.tap(list);
    app.tap(option);
}

#[gpui::test]
fn columns_are_for_the_selected_text(cx: &mut TestAppContext) {
    let mut app = written(cx);
    app.keys("shift-end");
    app.tap("Columns");
    app.tap("Two");
    let count = |s: &write_layout::section::Section| (s.columns.len(), s.start);
    let next = Start::Continuous;
    let want = told(&[("Ebb Flood", (1, Start::NextPage)), ("Tide", (2, next)), ("Neap Spring", (1, next))]);
    assert_eq!(sections(&mut app, count), want);
    assert_eq!(app.desk(|d| d.pages()), 1);
    app.keys("ctrl-z");
    assert_eq!(sections(&mut app, count).len(), 1);
    // Without a selection they are for the whole section.
    app.keys("left");
    app.tap("Columns");
    app.tap("Right");
    let wide = sections(&mut app, |s| s.columns.iter().map(|c| c.0.round()).collect::<Vec<_>>());
    assert_eq!(wide, told(&[("Ebb Flood Tide Neap Spring", vec![289.0, 126.0])]));
}

#[gpui::test]
fn columns_by_their_widths(cx: &mut TestAppContext) {
    let mut app = written(cx);
    let was = app.part("word/document.xml");
    app.tap("Columns");
    app.tap("More Columns…");
    app.tap("Done");
    assert_eq!(app.part("word/document.xml"), was, "nothing changes that was not touched");

    app.tap("Columns");
    app.tap("More Columns…");
    fill(&mut app, "Number of columns", "3");
    app.tap("Line between");
    fill(&mut app, "Spacing", "18 pt");
    app.tap("Done");
    let xml = app.part("word/document.xml");
    assert!(xml.contains("<w:cols w:space=\"360\" w:num=\"3\" w:sep=\"1\"/>"), "{xml}");

    // Widths of their own, of which the last one gets what is left.
    app.tap("Columns");
    app.tap("More Columns…");
    app.tap("Equal width");
    fill(&mut app, "Width 1", "100 pt");
    fill(&mut app, "Spacing 1", "20 pt");
    fill(&mut app, "Width 2", "150 pt");
    fill(&mut app, "Spacing 2", "30 pt");
    app.tap("Line between");
    app.tap("Done");
    let of = |app: &mut App| app.session(|s| s.layout().sections[0].columns.clone());
    let all: Vec<_> = of(&mut app).iter().map(|c| (c.0.round(), c.1.round())).collect();
    assert_eq!(all, [(100.0, 20.0), (150.0, 30.0), (151.0, 0.0)]);
    assert!(!app.part("word/document.xml").contains("w:sep="));

    // What leaves no room is refused.
    app.tap("Columns");
    app.tap("More Columns…");
    fill(&mut app, "Width 1", "250 pt");
    app.tap("Done");
    assert!(app.shows("wrong"));
    fill(&mut app, "Width 1", "120 pt");
    app.tap("Done");
    assert!(!app.shows("wrong"));
    assert_eq!(of(&mut app).iter().map(|c| c.0.round()).collect::<Vec<_>>(), [120.0, 150.0, 131.0]);

    // For the text from the caret on.
    app.tap("Columns");
    app.tap("More Columns…");
    app.tap("One");
    pick(&mut app, "Apply to list", "option From here on");
    app.tap("Done");
    let count = sections(&mut app, |s| s.columns.len());
    assert_eq!(count, told(&[("Ebb Flood", 3), ("Tide Neap Spring", 1)]));
}

/// The narrow column of the menu stands where its picture shows it.
#[gpui::test]
fn columns_from_the_right(cx: &mut TestAppContext) {
    let mut app = written(cx);
    app.tap("Columns");
    app.tap("More Columns…");
    app.tap("Two");
    app.tap("Right to left");
    app.tap("Done");
    let xml = app.part("word/document.xml");
    assert!(xml.contains("w:num=\"2\"/><w:bidi/><w:rtlGutter/>"), "{xml}");
    let lefts = |app: &mut App| app.session(|s| [0, 1].map(|n| s.section().column(n).0.round()));
    let [first, second] = lefts(&mut app);
    assert!(first > second);
    app.tap("Columns");
    app.tap("Left");
    assert_eq!(app.session(|s| s.section().columns.iter().map(|c| c.0.round()).collect::<Vec<_>>()), [289.0, 126.0]);
    app.keys("ctrl-z ctrl-z");
    assert!(!app.part("word/document.xml").contains("<w:bidi/>"));
}

/// Margins can leave less room than columns need.
#[gpui::test]
fn columns_where_there_is_no_room_for_them(cx: &mut TestAppContext) {
    let mut app = written(cx);
    let wide = Edges { top: 72.0, bottom: 72.0, left: 283.0, right: 283.0 };
    app.run(Act::Pages(Scope::Document, vec![PageChange::Margins(wide)]));
    app.tap("Columns");
    app.tap("More Columns…");
    app.tap("Two");
    for name in ["Width", "Spacing"] {
        app.tap(name);
        app.keys("up down");
    }
    app.tap("Done");
    assert!(app.shows("wrong"));
    app.keys("escape");
    assert_eq!(app.session(|s| s.layout().sections[0].columns.len()), 1);
}

/// What was made for the pages with the caret keeps its share of the others.
#[gpui::test]
fn columns_for_all_pages_fill_each_of_them(cx: &mut TestAppContext) {
    let mut app = written(cx);
    app.tap("Orientation");
    app.tap("From Here On");
    app.tap("Columns");
    app.tap("More Columns…");
    app.tap("Left");
    pick(&mut app, "Apply to list", "option Whole document");
    app.tap("Done");
    let rest = |s: &write_layout::section::Section| {
        let all: f32 = s.columns.iter().map(|c| c.0 + c.1).sum();
        ((all - s.body().w).round() as i32, s.columns.len())
    };
    assert_eq!(sections(&mut app, rest), told(&[("Ebb Flood", (0, 2)), ("Tide Neap Spring", (0, 2))]));
}

#[gpui::test]
fn some_text_on_pages_that_lie_on_their_side(cx: &mut TestAppContext) {
    let wide = |s: &write_layout::section::Section| s.size.0 > s.size.1;
    let mut app = written(cx);
    app.keys("shift-end");
    app.tap("Orientation");
    app.tap("Only the Selected Text");
    assert_eq!(sections(&mut app, wide), told(&[("Ebb Flood", false), ("Tide", true), ("Neap Spring", false)]));
    assert_eq!(app.desk(|d| d.pages()), 3);
    app.keys("ctrl-z left");
    app.tap("Orientation");
    app.tap("From Here On");
    assert_eq!(sections(&mut app, wide), told(&[("Ebb Flood", false), ("Tide Neap Spring", true)]));
    // The same way back.
    app.keys("down home");
    app.tap("Orientation");
    app.tap("From Here On");
    let want = told(&[("Ebb Flood", false), ("Tide", true), ("Neap Spring", false)]);
    assert_eq!(sections(&mut app, wide), want);
}

#[gpui::test]
fn breaks_that_begin_a_section(cx: &mut TestAppContext) {
    let mut app = written(cx);
    app.tap("Breaks");
    app.tap("Continuous");
    app.keys("down");
    app.tap("Breaks");
    app.tap("Odd Page");
    let want = [("Ebb Flood", Start::NextPage), ("Tide", Start::Continuous), ("Neap Spring", Start::OddPage)];
    assert_eq!(sections(&mut app, |s| s.start), told(&want));
    app.keys("ctrl-shift-enter");
    assert!(app.xml().contains("<br type=\"column\"/>"), "{}", app.xml());
}

#[gpui::test]
fn a_section_in_page_setup(cx: &mut TestAppContext) {
    let mut app = written(cx);
    app.tap("Breaks");
    app.tap("Next Page");
    app.tap("Page Setup…");
    app.tap("Section");
    pick(&mut app, "Section start list", "option Even page");
    pick(&mut app, "Vertical alignment list", "option Center");
    app.tap("Done");
    let about = |s: &write_layout::section::Section| (s.start, s.valign);
    let want = [("Ebb Flood", (Start::NextPage, VAlign::Top)), ("Tide Neap Spring", (Start::EvenPage, VAlign::Center))];
    assert_eq!(sections(&mut app, about), told(&want));
    // The first section has nothing before it, so nothing is said about where it begins.
    app.keys("ctrl-home");
    app.tap("Page Setup…");
    app.tap("Section");
    assert!(!app.shows("Section start list") && app.shows("Vertical alignment list"));
    // What the user is asked for is about new sections as well.
    pick(&mut app, "Apply to list", "option From here on");
    assert!(app.shows("Section start list"));
    app.keys("escape");

    // The binding at the top of the pages.
    app.tap("Page Setup…");
    fill(&mut app, "Gutter", "36 pt");
    app.tap("Top");
    app.tap("Done");
    assert!(app.part("word/settings.xml").contains("<w:gutterAtTop/>"));
    let first = app.session(|s| s.layout().sections[0].edges());
    assert_eq!((first.top.round(), first.left.round()), (108.0, 72.0));
}

#[gpui::test]
fn lines_around_pages(cx: &mut TestAppContext) {
    let mut app = written(cx);
    app.tap("Page Borders…");
    app.tap("Done");
    assert!(!app.part("word/document.xml").contains("pgBorders"));
    app.tap("Page Borders…");
    app.tap("Box");
    app.tap("Done");
    let of = |app: &mut App| {
        let xml = app.part("word/document.xml").replace("w:", "");
        let from = xml.find("<pgBorders").map(|a| xml[a..xml.find("</pgBorders>").unwrap()].to_string());
        from.unwrap_or_default()
    };
    let line = |side: &str| format!("<{side} color=\"auto\" val=\"single\" sz=\"4\" space=\"24\"/>");
    let all: String = ["top", "left", "bottom", "right"].map(line).concat();
    assert_eq!(of(&mut app), format!("<pgBorders offsetFrom=\"page\">{all}"));

    app.tap("Page Borders…");
    app.tap("Double");
    app.tap("Left");
    app.tap("Right");
    app.tap("Text");
    pick(&mut app, "Show on list", "option First page only");
    app.tap("Done");
    let line = |side: &str| format!("<{side} color=\"auto\" val=\"double\" sz=\"4\" space=\"4\"/>");
    let all: String = ["top", "bottom"].map(line).concat();
    assert_eq!(of(&mut app), format!("<pgBorders display=\"firstPage\">{all}"));

    app.tap("Page Borders…");
    app.tap("None");
    app.tap("Done");
    assert_eq!(of(&mut app), "");
}

#[gpui::test]
fn lines_around_all_pages_but_the_first(cx: &mut TestAppContext) {
    let mut app = written(cx);
    // The lines of the second section are double ones, and the first section has none.
    app.tap("Breaks");
    app.tap("Next Page");
    app.tap("Page Borders…");
    app.tap("Double");
    app.tap("Done");
    let of = |s: &write_layout::section::Section| {
        let b = &s.borders;
        (b.lines.top.map(|l| l.style), b.pages)
    };
    let double = Some(LineStyle::Double);
    let want = [("Ebb Flood", (None, BorderPages::All)), ("Tide Neap Spring", (double, BorderPages::All))];
    assert_eq!(sections(&mut app, of), told(&want));
    // Both get the lines that the form shows.
    app.tap("Page Borders…");
    pick(&mut app, "Show on list", "option All but the first page");
    pick(&mut app, "Apply to list", "option Whole document");
    app.tap("Done");
    let all = (double, BorderPages::NotFirst);
    assert_eq!(sections(&mut app, of), told(&[("Ebb Flood", all), ("Tide Neap Spring", all)]));
}

#[gpui::test]
fn page_setup_for_a_part_of_the_text(cx: &mut TestAppContext) {
    let left = |s: &write_layout::section::Section| s.margins.left.round() as i32;
    let mut app = written(cx);
    app.keys("shift-end");
    app.tap("Page Setup…");
    fill(&mut app, "Left margin", "100 pt");
    pick(&mut app, "Apply to list", "option Selected text");
    app.tap("Done");
    assert_eq!(sections(&mut app, left), told(&[("Ebb Flood", 72), ("Tide", 100), ("Neap Spring", 72)]));
    app.keys("ctrl-z left");
    app.tap("Page Setup…");
    fill(&mut app, "Left margin", "100 pt");
    pick(&mut app, "Apply to list", "option From here on");
    app.tap("Done");
    assert_eq!(sections(&mut app, left), told(&[("Ebb Flood", 72), ("Tide Neap Spring", 100)]));
}

#[gpui::test]
fn a_header_follows_the_one_before_until_it_is_let_go(cx: &mut TestAppContext) {
    let mut app = written(cx);
    app.tap("Breaks");
    app.tap("Next Page");
    app.keys("ctrl-home");
    app.tap("Insert tab");
    app.tap("Header");
    app.typed("Coast");
    assert!(!app.shows("Link to Previous"), "there is no section before the first one");
    assert!(app.shows("All pages"));
    app.tap("Next");
    app.tap("Link to Previous");
    assert!(app.shows("Page 2"));
    app.typed("Deep ");
    let texts = |app: &mut App| {
        let of = |s: &write_session::Session, n: usize| {
            let part = s.layout().margin(n, false)?;
            let story = s.snapshot().stories.iter().find(|t| &*t.part == part)?;
            Some(story.paras().iter().map(|p| p.plain().to_string()).collect::<String>())
        };
        app.session(|s| [of(s, 0), of(s, 1)].map(Option::unwrap_or_default))
    };
    let both = texts(&mut app);
    assert!(both[0] == "Coast" && both[1].contains("Deep"), "{both:?}");
    // Its own text would go, so that is asked for first.
    app.tap("Link to Previous");
    assert_eq!(app.question().as_deref(), Some("Link to the Header of Section 1?"));
    app.tap("Cancel");
    assert_eq!(texts(&mut app), both);
    app.tap("Link to Previous");
    app.tap("Link");
    assert_eq!(texts(&mut app), ["Coast", "Coast"]);
    // A copy that is still the same has nothing to lose.
    app.tap("Link to Previous");
    app.tap("Link to Previous");
    assert_eq!((app.question(), texts(&mut app)), (None, ["Coast", "Coast"].map(String::from)));
}

#[gpui::test]
fn sections_become_one_from_the_list_of_pages(cx: &mut TestAppContext) {
    let wide = |s: &write_layout::section::Section| s.size.0 > s.size.1;
    let mut app = written(cx);
    app.tap("Orientation");
    app.tap("From Here On");
    app.keys("ctrl-home");
    let two = told(&[("Ebb Flood", false), ("Tide Neap Spring", true)]);
    // The menu is about the section it was opened at.
    app.tap("Section 2 Options");
    assert_eq!(app.session(|s| s.sections_here()), 1..2);
    app.tap("Join Sections 1 and 2");
    assert_eq!(app.question().as_deref(), Some("Join Sections 1 and 2?"));
    app.tap("Cancel");
    assert_eq!(sections(&mut app, wide), two);
    for (answer, lies) in [("Like Section 1", false), ("Like Section 2", true)] {
        app.tap("Section 1 Options");
        app.tap("Join Sections 1 and 2");
        app.tap(answer);
        assert_eq!(sections(&mut app, wide), told(&[("Ebb Flood Tide Neap Spring", lies)]));
        app.keys("ctrl-z");
        assert_eq!(sections(&mut app, wide), two);
    }
    // A right click on what a section is called opens the same list.
    let name = app.place("Section 1 in the pane").center();
    app.click(name, MouseButton::Right, 1, Modifiers::none());
    app.cx.run_until_parked();
    app.tap("Columns…");
    assert!(app.shows("Number of columns"));
}

#[gpui::test]
fn a_key_does_not_change_pages_unasked(cx: &mut TestAppContext) {
    let wide = |s: &write_layout::section::Section| s.size.0 > s.size.1;
    let mut app = written(cx);
    app.tap("Orientation");
    app.tap("From Here On");
    app.keys("backspace");
    assert_eq!(app.question().as_deref(), Some("Join Sections 1 and 2?"));
    app.keys("escape");
    assert_eq!(sections(&mut app, wide).len(), 2);
    app.keys("up end delete");
    assert!(app.question().is_some());
    app.keys("right");
    app.press("enter");
    assert_eq!(sections(&mut app, wide), told(&[("Ebb Flood Tide Neap Spring", true)]));
    // The break alone can be selected, and cut.
    app.keys("ctrl-z");
    assert_eq!(sections(&mut app, wide).len(), 2);
    app.keys("ctrl-home down end shift-right ctrl-x");
    assert!(app.question().is_some());
    app.tap("Like Section 1");
    assert_eq!(sections(&mut app, wide), told(&[("Ebb Flood Tide Neap Spring", false)]));
    app.keys("ctrl-z");
    app.keys("ctrl-home down end shift-right delete");
    assert!(app.question().is_some());
    app.tap("Like Section 2");
    // Where both look the same, there is nothing to ask.
    app.keys("down home");
    app.tap("Breaks");
    app.tap("Next Page");
    assert_eq!(sections(&mut app, wide).len(), 2);
    app.keys("backspace");
    assert_eq!((app.question(), sections(&mut app, wide).len()), (None, 1));
}

#[gpui::test]
fn columns_are_pulled_on_the_ruler(cx: &mut TestAppContext) {
    let mut app = written(cx);
    app.tap("Columns");
    app.tap("Two");
    app.run(write_app::act::Act::Rulers);
    let ruler = app.session(|s| s.ruler().unwrap());
    let (from, to) = ruler.gaps[0];
    let strip = app.place("Horizontal Ruler");
    let at = |app: &mut App, x: f32| point(app.desk(|d| d.in_window(0, x, 0.0)).x, strip.top() + px(14.0));
    let (a, z) = (at(&mut app, from), at(&mut app, from - 36.0));
    let held = Modifiers { alt: true, ..Modifiers::none() };
    app.cx.simulate_mouse_down(a, MouseButton::Left, held);
    app.cx.simulate_mouse_move(z, MouseButton::Left, held);
    app.cx.simulate_mouse_up(z, MouseButton::Left, held);
    app.cx.run_until_parked();
    // Both columns stay as wide as each other.
    let all = app.session(|s| s.layout().sections[0].columns.clone());
    assert!((all[0].0 - all[1].0).abs() < 0.1 && (all[0].1 - (to - from + 72.0)).abs() < 1.0, "{all:?}");
}
