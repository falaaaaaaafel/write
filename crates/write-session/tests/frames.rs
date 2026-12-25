//! Lines around letters, paragraphs and cells, and moving text to another place.
use write_doc::{Edge, Line, ParaChange, format::*, theme::Paint};
use write_session::{Framed, Session};

mod util;
use util::*;

const LINE: Line = Line { style: LineStyle::Single, width: 0.5, color: None };

fn red() -> Option<Paint> {
    Some(Paint::plain(Rgb(255, 0, 0)))
}

const RED: &str = "<shd fill=\"FF0000\" val=\"clear\" color=\"auto\"/>";

fn side(name: &str, space: u8) -> String {
    format!("<{name} color=\"auto\" val=\"single\" sz=\"4\" space=\"{space}\"/>")
}

#[test]
fn a_frame_around_what_is_selected() {
    let mut s = open(&(p("one two") + &p("three")));
    // Some of the letters.
    select(&mut s, (0, 4), (0, 7));
    assert_eq!(s.framed(), Framed::Letters);
    s.surround(s.framed(), &[(Edge::Outside, Some(LINE))], Some(red())).unwrap();
    let boxed = format!("<rPr>{}{RED}</rPr>", side("bdr", 0));
    assert!(saved(&s).starts_with(&format!("<p><r><t>one </t></r><r>{boxed}<t>two</t></r></p>")), "{}", saved(&s));
    s.surround(Framed::Letters, &[(Edge::All, None)], Some(None)).unwrap();
    assert!(saved(&s).starts_with(&line("", &[("", "one two")])), "{}", saved(&s));
    s.undo().unwrap();
    s.undo().unwrap();
    assert!(!s.can_undo(), "each is one step");
    // One side is never for letters.
    s.surround(Framed::Letters, &[(Edge::Bottom, Some(LINE))], None).unwrap();
    let below = format!("<pBdr>{}</pBdr>", side("bottom", 1));
    assert!(saved(&s).starts_with(&line(&below, &[("", "one two")])), "{}", saved(&s));
    s.undo().unwrap();
    // Paragraphs, with a caret or as a whole.
    for (from, to) in [((0, 2), (0, 2)), ((0, 0), (0, 7)), ((0, 3), (1, 2))] {
        select(&mut s, from, to);
        assert_eq!(s.framed(), Framed::Paragraphs, "{from:?}");
    }
    s.surround(Framed::Paragraphs, &[(Edge::Top, Some(LINE)), (Edge::InsideH, Some(LINE))], Some(red())).unwrap();
    let ppr = format!("<pBdr>{}{}</pBdr>{RED}", side("top", 1), side("between", 1));
    assert_eq!(saved(&s), line(&ppr, &[("", "one two")]) + &line(&ppr, &[("", "three")]));
}

#[test]
fn cells_get_the_lines_when_they_are_selected() {
    let cell = |t: &str| format!("<w:tc><w:tcPr/>{}</w:tc>", p(t));
    let grid = "<w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>";
    let table = format!("<w:tbl><w:tblPr/>{grid}<w:tr>{}{}</w:tr></w:tbl>{}", cell("one"), cell("two"), p(""));
    let mut s = open(&table);
    select(&mut s, (0, 1), (0, 1));
    assert_eq!(s.framed(), Framed::Cells, "a caret stands for its cell");
    s.surround(Framed::Cells, &[(Edge::Bottom, Some(LINE))], Some(red())).unwrap();
    let new = format!("<tcPr><tcBorders>{}</tcBorders>{RED}</tcPr><p><r><t>one", side("bottom", 0));
    assert!(saved(&s).contains(&new), "{}", saved(&s));
    s.undo().unwrap();
    assert!(!s.can_undo(), "it is one step");
    select(&mut s, (0, 0), (0, 3));
    assert_eq!(s.framed(), Framed::Paragraphs);
    select(&mut s, (0, 0), (0, 2));
    assert_eq!(s.framed(), Framed::Letters);
    select(&mut s, (0, 0), (1, 1));
    assert_eq!(s.framed(), Framed::Cells);
}

/// The styles of the lines at these sides, with “?” where they differ.
fn lines(s: &Session, what: Framed, at: &[Edge]) -> String {
    let frame = s.frame(what);
    let say = |e: &Edge| match frame.line(*e) {
        None => "?".to_string(),
        Some(None) => "-".into(),
        Some(Some(b)) => format!("{:?}", b.style),
    };
    at.iter().map(say).collect::<Vec<_>>().join(" ")
}

#[test]
fn the_lines_that_there_are() {
    use Edge::*;
    let mut s = open(&(p("one two") + &p("three")));
    select(&mut s, (0, 4), (0, 7));
    assert_eq!(lines(&s, Framed::Letters, &[All, Outside, Top]), "- - -");
    s.surround(Framed::Letters, &[(All, Some(LINE))], Some(red())).unwrap();
    assert_eq!(lines(&s, Framed::Letters, &[All, Outside, Top]), "Single Single Single");
    assert_eq!(s.frame(Framed::Letters).shade, Some(Some(Rgb(255, 0, 0))));
    assert_eq!(lines(&s, Framed::Paragraphs, &[All]), "-");
    select(&mut s, (0, 0), (0, 7));
    assert_eq!((lines(&s, Framed::Letters, &[All]).as_str(), s.frame(Framed::Letters).shade), ("?", None));

    // A paragraph has nothing inside of it, and several have a line between them.
    s.surround(Framed::Paragraphs, &[(Bottom, Some(Line { style: LineStyle::Double, ..LINE }))], None).unwrap();
    assert_eq!(lines(&s, Framed::Paragraphs, &[Bottom, Top, Outside, InsideH]), "Double - ? ?");
    assert!(!s.frame(Framed::Paragraphs).has(Inside));
    select(&mut s, (0, 0), (1, 5));
    assert_eq!(lines(&s, Framed::Paragraphs, &[Bottom, Top, Inside, InsideH, InsideV]), "? - - - ?");
    let frame = s.frame(Framed::Paragraphs);
    assert_eq!([Inside, InsideH, InsideV].map(|e| frame.has(e)), [true, true, false]);

    // Cells have lines between them too.
    let cell = |t: &str| format!("<w:tc><w:tcPr/>{}</w:tc>", p(t));
    let row = format!("<w:tr>{}{}</w:tr>", cell("one"), cell("two"));
    let grid = "<w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>";
    let mut s = open(&format!("<w:tbl><w:tblPr/>{grid}{row}{row}</w:tbl>{}", p("")));
    select(&mut s, (0, 0), (3, 1));
    s.surround(Framed::Cells, &[(Outside, Some(LINE))], None).unwrap();
    assert_eq!(lines(&s, Framed::Cells, &[Outside, Inside, InsideH, InsideV, All]), "Single - - - ?");
    select(&mut s, (0, 0), (1, 1));
    assert_eq!(lines(&s, Framed::Cells, &[Top, Bottom, Left, InsideV, InsideH]), "Single - Single - ?");
    select(&mut s, (0, 1), (0, 1));
    assert_eq!(lines(&s, Framed::Cells, &[Top, Bottom, Left, Right, Inside]), "Single - Single - ?");
}

// --- Moving text --------------------------------------------------------------------------------

fn place(s: &Session, para: usize, at: usize) -> write_doc::Pos {
    write_doc::Pos { para: s.snapshot().body().paras()[para].id, at }
}

fn text(s: &Session) -> String {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("|")
}

fn chosen(s: &Session) -> String {
    s.copy().map(|c| c.text().to_string()).unwrap_or_default()
}

#[test]
fn text_moves_to_another_place() {
    let start = p("one two three") + &p("four") + &p("five");
    type Case = ((usize, usize), (usize, usize), (usize, usize), &'static str, &'static str, &'static str);
    let cases: [Case; 8] = [
        // From, to, the place, the text after moving, after copying, and what is selected then.
        ((0, 4), (0, 8), (0, 0), "two one three|four|five", "two one two three|four|five", "two "),
        ((0, 0), (0, 4), (0, 13), "two threeone |four|five", "one two threeone |four|five", "one "),
        ((0, 4), (0, 8), (0, 9), "one ttwo hree|four|five", "one two ttwo hree|four|five", "two "),
        ((0, 4), (0, 8), (1, 2), "one three|fotwo ur|five", "one two three|fotwo ur|five", "two "),
        ((1, 0), (1, 2), (0, 3), "onefo two three|ur|five", "onefo two three|four|five", "fo"),
        // Over the end of a paragraph.
        ((0, 8), (1, 2), (2, 1), "one two ur|fthree|foive", "one two three|four|fthree|foive", "three\nfo"),
        ((0, 8), (1, 2), (1, 3), "one two uthree|for|five", "one two three|fouthree|for|five", "three\nfo"),
        ((1, 2), (2, 2), (0, 3), "oneur|fi two three|fove", "oneur|fi two three|four|five", "ur\nfi"),
    ];
    for (from, to, at, moved, copied, selected) in cases {
        for (copy, want) in [(false, moved), (true, copied)] {
            let mut s = open(&start);
            select(&mut s, from, to);
            let there = place(&s, at.0, at.1);
            s.move_selection(there, copy).unwrap();
            assert_eq!((text(&s).as_str(), chosen(&s).as_str()), (want, selected), "{from:?} {to:?} {at:?} {copy}");
            s.undo().unwrap();
            assert_eq!((text(&s).as_str(), s.can_undo()), ("one two three|four|five", false));
            assert_eq!(chosen(&s), selected, "undo shows where it was");
        }
    }
}

#[test]
fn text_dropped_on_itself_stays() {
    let mut s = open(&p("one two"));
    select(&mut s, (0, 4), (0, 7));
    for at in [4, 5, 7] {
        let there = place(&s, 0, at);
        s.move_selection(there, false).unwrap();
        assert!(!s.can_undo(), "{at}");
    }
}

#[test]
fn moved_text_keeps_its_look() {
    let mut s = open(
        "<w:p><w:r><w:t xml:space=\"preserve\">one </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>two</w:t></w:r></w:p>",
    );
    s.format_paras(&[ParaChange::KeepNext(true)]).unwrap();
    select(&mut s, (0, 4), (0, 7));
    let there = place(&s, 0, 0);
    s.move_selection(there, false).unwrap();
    assert_eq!(saved(&s), line("<keepNext/>", &[("<b/>", "two"), ("", "one ")]));
}

/// Notes, comments and bookmarks go along with the text around them, to a place before it or after it.
#[test]
fn what_belongs_to_moved_text_goes_along() {
    let reference = |name: &str| format!("<w:r><w:{name}Reference w:id=\"2\"/></w:r>");
    let marked = format!(
        "<w:p><w:r><w:t xml:space=\"preserve\">one </w:t></w:r><w:bookmarkStart w:id=\"7\" w:name=\"_Ref1\"/>\
         <w:commentRangeStart w:id=\"2\"/><w:r><w:t>two</w:t></w:r><w:commentRangeEnd w:id=\"2\"/>{}{}{}\
         <w:bookmarkEnd w:id=\"7\"/><w:r><w:t xml:space=\"preserve\"> three</w:t></w:r></w:p>",
        reference("comment"),
        reference("footnote"),
        reference("endnote"),
    );
    let body = p("before") + &marked + &p("after");
    let [note, end, said] = ["footnote", "endnote", "comment"].map(|n| format!("<w:{n} w:id=\"2\">{}</w:{n}>", p(n)));
    let more = [("footnotes", &*note), ("endnotes", &*end), ("comments", &*said)];
    let kept = [
        "<bookmarkStart ",
        "name=\"_Ref1\"",
        "<bookmarkEnd ",
        "<commentRangeStart ",
        "<commentRangeEnd ",
        "<commentReference ",
        "<footnoteReference ",
        "<endnoteReference ",
    ];
    // In the same paragraph and in others, and with the end of the paragraph.
    for (to, at) in [((1, 14), (0, 3)), ((1, 14), (2, 3)), ((1, 14), (1, 0)), ((1, 14), (1, 18)), ((2, 2), (0, 0))] {
        for copy in [false, true] {
            let mut s = open_with(&body, &more);
            select(&mut s, (1, 4), to);
            let (there, was) = (place(&s, at.0, at.1), chosen(&s));
            s.move_selection(there, copy).unwrap();
            assert_eq!(chosen(&s), was, "{to:?} {at:?} {copy}");
            // Text that is copied gets notes of its own, but the rest is there only once.
            let count = |s: &Session, n: usize, notes: usize| {
                for k in kept {
                    let n = if k.contains("noteReference") { notes } else { n };
                    assert_eq!(saved(s).matches(k).count(), n, "{k} {to:?} {at:?} {copy}: {}", saved(s));
                }
            };
            count(&s, 1, 1 + usize::from(copy));
            // They are where the text is now, and stay where they were when that was only copied.
            s.cut().unwrap();
            count(&s, usize::from(copy), usize::from(copy));
        }
    }
}

/// Whoever selects all of a link has the link, and all of what a comment is about the comment.
#[test]
fn what_is_around_the_text_moves_as_well() {
    let part = "<w:commentRangeStart w:id=\"2\"/><w:hyperlink w:anchor=\"there\"><w:r><w:t>two</w:t></w:r></w:hyperlink>\
                <w:commentRangeEnd w:id=\"2\"/><w:r><w:commentReference w:id=\"2\"/></w:r>";
    let body = p("one ").replace("</w:p>", part) + "<w:r><w:t xml:space=\"preserve\"> three</w:t></w:r></w:p>";
    let said = format!("<w:comment w:id=\"2\">{}</w:comment>", p("Why?"));
    let open = || open_with(&body, &[("comments", &said)]);
    let mut s = open();
    s.find_next(&write_session::Query { text: "two".into(), ..Default::default() }, false);
    assert_eq!(chosen(&s), "two");
    let there = place(&s, 0, 0);
    s.move_selection(there, false).unwrap();
    let now = saved(&s);
    let order = [
        "<commentRangeStart",
        "<hyperlink ",
        "two",
        "</hyperlink>",
        "<commentRangeEnd",
        "<commentReference",
        "one ",
        " three",
    ];
    let places: Vec<_> = order.iter().map(|o| now.find(o).unwrap_or(usize::MAX)).collect();
    assert!(places.is_sorted() && places[7] < usize::MAX, "{places:?} {now}");
    assert_eq!(now.matches("<hyperlink").count(), 1, "{now}");
    // A part of the link is only text.
    let mut s = open();
    select(&mut s, (0, 6), (0, 8));
    let was = s.copy().unwrap().text().to_string();
    let there = place(&s, 0, 0);
    s.move_selection(there, false).unwrap();
    assert!(saved(&s).starts_with(&format!("<p><r><t>{was}one ")), "{was} {}", saved(&s));
}
