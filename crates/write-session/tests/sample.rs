//! Trying a look on some words before the document gets it, and a line across the page.
mod util;
use util::*;
use write_doc::{Capitals, CharChange, Edge, Line, ParaChange, format::*, theme::Paint};
use write_layout::What;
use write_session::{Case, ONE_LINE, Sample};

const TIDE: &str = "The tide comes in twice a day and leaves the shore a little different, always.";

fn wide(sample: &Sample) -> f32 {
    sample.rect.w
}

#[test]
fn a_look_is_tried_on_some_of_the_selected_words() {
    let mut s = open(&(p(TIDE) + &p("more")));
    s.select_all();
    let before = saved(&s);
    let plain = s.sample(&[], &[], 400.0);
    assert_eq!(plain.text, "The tide comes in twice a day and leaves");
    assert_eq!(plain.layout.pages.len(), 1);
    assert_eq!((saved(&s), s.can_undo()), (before, false), "the document is as it was");
    // Every change shows in it.
    let mut with = |c: CharChange| wide(&s.sample(&[c], &[], 900.0)) / wide(&plain);
    assert!((with(CharChange::Stretch(1.5)) - 1.5).abs() < 0.01);
    assert!((with(CharChange::Size(20.0)) - 2.0).abs() < 0.01);
    assert!(with(CharChange::Spacing(2.0)) > 1.3);
    let (small, all) = (with(CharChange::Case(Capitals::Small)), with(CharChange::Case(Capitals::All)));
    assert!(1.02 < small && small < all, "{small} {all}");
    // Letters that nobody would see still have to be judged.
    assert_eq!(with(CharChange::Hidden(true)), 1.0);
    // The words have the look of where they begin.
    let mut s = open(&format!("<w:p><w:r><w:rPr><w:sz w:val=\"40\"/></w:rPr><w:t>{TIDE}</w:t></w:r></w:p>"));
    s.select_all();
    let large = s.sample(&[], &[], 900.0);
    assert!((wide(&large) / wide(&plain) - 2.0).abs() < 0.01);
}

#[test]
fn the_largest_letters_stay_on_one_line() {
    let mut s = open(&p(&"W".repeat(40)));
    let sample = s.sample(&[CharChange::Size(write_doc::SIZE_RANGE.1)], &[], ONE_LINE);
    assert!(sample.rect.h < 2.0 * write_doc::SIZE_RANGE.1, "{:?}", sample.rect);
}

#[test]
fn a_look_is_tried_on_words_of_its_own() {
    let sample = open("<w:p/>").sample(&[], &[], 400.0);
    assert!(sample.text.len() > 10 && sample.rect.w > 50.0, "{}", sample.text);
    // A caret in a word stands for the word.
    let mut s = open(&p("Ebb"));
    assert_eq!(s.sample(&[], &[], 400.0).text, "Ebb");
}

#[test]
fn a_paragraph_is_tried_with_its_lines_and_ground() {
    let mut s = open(&p(TIDE));
    let line = Line { style: LineStyle::Double, width: 1.5, color: None };
    let around = [ParaChange::Lines(Edge::Outside, Some(line)), ParaChange::Shade(Some(Paint::plain(Rgb(1, 2, 3))))];
    let sample = s.sample(&[], &around, 200.0);
    let page = &sample.layout.pages[0];
    let rules = page.items.iter().filter(|i| matches!(&i.what, What::Rule { border, .. } if border.width == 1.5));
    assert_eq!(rules.count(), 4);
    assert!(page.items.iter().any(|i| matches!(&i.what, What::Fill { color: Rgb(1, 2, 3), .. })));
    assert!(s.change_case(Case::Upper).is_ok() && !s.layout().pages.is_empty(), "the fonts are back");
}

#[test]
fn a_line_across_the_page_has_a_paragraph_of_its_own() {
    const RULE: &str = "<r><pict><v:rect style=\"width:0;height:1.5pt\" o:hralign=\"center\" o:hrstd=\"t\" o:hr=\"t\" fillcolor=\"#a0a0a0\" stroked=\"f\"/></pict></r>";
    let rule = format!("<p>{RULE}</p>");
    let l = |t: &str| line("", &[("", t)]);
    for (at, want, caret) in [
        (0, format!("{rule}{}", l("one two")), "¶|one two"),
        (4, format!("{}{rule}{}", l("one "), l("two")), "one ¶¶|two"),
        (7, format!("{}{rule}<p/>", l("one two")), "one two¶¶|"),
    ] {
        let mut s = open(&p("one two"));
        select(&mut s, (0, at), (0, at));
        s.horizontal_line().unwrap();
        assert_eq!((saved(&s), see(&s).as_str()), (want, caret), "at {at}");
        s.undo().unwrap();
        assert_eq!((saved(&s), s.can_undo()), (l("one two"), false));
    }
    // It is as wide as the text, and drawn.
    let mut s = open(&p("one"));
    s.horizontal_line().unwrap();
    let width = s.layout().sections[0].size.0 - 144.0;
    let art = |s: &write_session::Session| {
        s.layout().pages[0].items.iter().find_map(|i| match &i.what {
            What::Art { rect, .. } => Some(*rect),
            _ => None,
        })
    };
    let r = art(&s).expect("a line is drawn");
    assert!((r.w - width).abs() < 0.1 && (r.h - 1.5).abs() < 0.01, "{r:?}");
}
