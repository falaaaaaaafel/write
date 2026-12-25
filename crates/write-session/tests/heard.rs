//! What someone hears who cannot see the pages.
mod util;
use util::*;
use write_doc::{Pos, format::Align};
use write_session::{Motion, NewPicture, Session, Told, Unit};

fn told(s: &Session) -> Vec<Told> {
    s.told(0..s.layout().pages.len())
}

fn words(t: &Told) -> Vec<Vec<String>> {
    let line = |l: &write_session::Line| {
        let mut out: Vec<String> = vec![];
        for s in &l.steps {
            if s.word || out.is_empty() {
                out.push(String::new());
            }
            out.last_mut().unwrap().push_str(&s.text);
        }
        out
    };
    t.lines.iter().map(line).collect()
}

#[test]
fn letters_as_a_reader_counts_them() {
    // A family is one sign, and so is a letter with its accent.
    let s = open(&(p("Ebb 👨‍👩‍👧 e\u{301}nd, fine.") + &p("")));
    let t = told(&s);
    assert_eq!(words(&t[0]), [["Ebb ", "👨‍👩‍👧 ", "e\u{301}nd", ", ", "fine", ".\n"]]);
    let steps = &t[0].lines[0].steps;
    assert_eq!(steps[4].text, "👨‍👩‍👧");
    assert_eq!((steps[5].at, steps[6].at, steps[7].at), (9, 10, 12));
    assert_eq!(words(&t[1]), [["\n"]]);
}

#[test]
fn only_what_shows_is_told() {
    let link = "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText> HYPERLINK \"x\" </w:instrText></w:r>\
        <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>coast</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>";
    let gone = "<w:del w:id=\"1\" w:author=\"A\"><w:r><w:delText>never </w:delText></w:r></w:del>";
    let body = format!(
        "<w:p><w:r><w:t xml:space=\"preserve\">The </w:t></w:r>{gone}{link}<w:r><w:noBreakHyphen/><w:t>line</w:t><w:tab/><w:t>7</w:t><w:br/><w:t>on</w:t></w:r></w:p>"
    );
    let t = told(&open(&body));
    let lines: Vec<String> = words(&t[0]).iter().map(|l| l.concat()).collect();
    assert_eq!(lines, ["The coast-line\t7\n", "on\n"]);
}

#[test]
fn numbers_of_lists_and_headings() {
    let item = |text: &str| p(text).replace("<w:p>", "<w:p><w:pPr><w:numPr><w:numId w:val=\"1\"/></w:numPr></w:pPr>");
    let head = p("Tides").replace("<w:p>", "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr>");
    let t = told(&open(&(head + &item("Ebb") + &item(""))));
    assert_eq!(t.iter().map(|t| t.heading).collect::<Vec<_>>(), [Some(0), None, None]);
    assert_eq!(words(&t[1]), [["1. ", "Ebb\n"]]);
    assert_eq!(words(&t[2]), [["2. \n"]]);
}

/// The caret passes the same steps as are told, one with each key.
fn walk(mut s: Session, most: usize) -> usize {
    let mut want: Vec<Pos> = vec![];
    for t in told(&s) {
        want.extend(t.lines.iter().flat_map(|l| &l.steps).map(|x| Pos { para: t.para, at: x.at }));
    }
    want.dedup();
    s.go(Motion::Start, false);
    for (n, w) in want.iter().take(most).enumerate() {
        assert_eq!(s.selection().head, *w, "step {n}");
        // On to the left where the text runs to the left.
        let rtl = s.look().para(|p| p.bidi) == Some(true);
        s.go(if rtl { Motion::Left } else { Motion::Right }, false);
    }
    want.len().min(most)
}

#[test]
fn the_caret_passes_what_is_told() {
    let rtl = "<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>שלום עולם 12</w:t></w:r></w:p>";
    let cell = |text: &str| format!("<w:tc><w:tcPr><w:tcW w:w=\"2000\"/></w:tcPr>{}</w:tc>", p(text));
    let table = format!(
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>\
         <w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>",
        cell("Ebb"),
        cell("Flow"),
        cell("Low"),
        cell("High")
    );
    let long = p(&"office fjord e\u{301}lan 👍🏽 ".repeat(40));
    assert!(walk(open(&(p("Tide\u{AD}land") + &long + &table + rtl + &p("End"))), usize::MAX) > 700);
    let sample =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/coastal-restoration-handbook.docx");
    assert_eq!(walk(Session::open(&sample, fonts()).unwrap(), 4000), 4000);
}

/// Each step is where its letter is drawn.
#[test]
fn steps_are_where_the_letters_are() {
    let s = open(
        &(p("Ebb and flow") + "<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>שלום</w:t></w:r></w:p>"),
    );
    for t in told(&s) {
        for x in &t.lines[0].steps {
            let caret = s.layout().caret(t.para, x.at, false, 0).unwrap();
            // The caret is before a letter: on the right of it where the text runs to the left.
            let edge = if t.lines[0].rtl { x.x + x.width } else { x.x };
            assert!((caret.x - t.lines[0].rect.x - edge).abs() < 0.01, "{x:?}: {caret:?}");
        }
    }
    assert!(told(&s)[1].lines[0].rtl);
}

/// A line with both directions runs like its paragraph, and its number stands at its beginning.
#[test]
fn lines_of_both_directions() {
    let bidi = |more: &str| {
        format!(
            "<w:p><w:pPr><w:bidi/>{more}</w:pPr><w:r><w:t xml:space=\"preserve\">Ebb </w:t></w:r><w:r><w:rPr><w:rtl/></w:rPr><w:t>שלום</w:t></w:r></w:p>"
        )
    };
    let list = "<w:numPr><w:numId w:val=\"1\"/></w:numPr>";
    let s = open(&(bidi("").replace("<w:bidi/>", "") + &bidi("") + &bidi(list)));
    let t = told(&s);
    assert_eq!(t.iter().map(|t| t.lines[0].rtl).collect::<Vec<_>>(), [false, true, true]);
    let line = &t[2].lines[0];
    let (number, first) = (&line.steps[0], &line.steps[1]);
    assert_eq!((&*number.text, &*first.text), ("1. ", "E"));
    let text = line.steps[1..].iter().map(|s| s.x + s.width).fold(0.0, f32::max);
    assert!(number.width > 5.0 && number.x >= text - 0.01, "{number:?} beside {text}");
    // The caret in an item without text is before the number too.
    let s = open(&(p("") + &format!("<w:p><w:pPr><w:bidi/>{list}</w:pPr></w:p>")));
    let id = s.snapshot().body().paras()[1].id;
    let (line, caret) = (s.layout().lines(id, 0)[0], s.layout().caret(id, 0, false, 0).unwrap());
    assert!(caret.x < line.x + line.width - 5.0, "{caret:?} in {line:?}");
}

/// A header is told as it is on the page where it is written, also when it is longer there.
#[test]
fn headers_are_told_as_on_their_page() {
    let page = |n: usize| p(&format!("Body {n}")).replace("</w:r>", "<w:br w:type=\"page\"/></w:r>");
    let mut s = open(&(1..=12).map(page).collect::<String>());
    s.number_pages(false, Align::Left).unwrap();
    s.enter_margin(10, false).unwrap();
    for _ in 0..70 {
        s.number_here(false).unwrap();
        s.input(" ").unwrap();
    }
    let text = |s: &Session| told(s).iter().flat_map(words).flatten().collect::<String>();
    let there = text(&s);
    assert!(there.starts_with("11 11 11 ") && there.matches("11").count() == 71, "{there}");
    // The caret goes through all lines that it has here.
    s.go(Motion::Start, false);
    let tops: Vec<f32> = (0..3)
        .map(|_| {
            let top = s.caret().unwrap().top;
            s.go(Motion::Down, false);
            top
        })
        .collect();
    assert!(tops[0] < tops[1] && tops[1] < tops[2], "{tops:?}");
    s.enter_margin(1, false).unwrap();
    assert!(text(&s).starts_with("2 2 2 "), "{}", text(&s));
}

/// The line above footnotes is not text, neither to hear nor to write in.
#[test]
fn footnotes_come_after_the_text() {
    let mark = "<w:r><w:footnoteReference w:id=\"2\"/></w:r></w:p>";
    let body = p("Ebb").replace("</w:p>", mark) + &p("Flow");
    let note = "<w:footnote w:type=\"separator\" w:id=\"0\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>\
        <w:footnote w:id=\"2\"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> Low tide</w:t></w:r></w:p></w:footnote>";
    let mut s = open_with(&body, &[("footnotes", note)]);
    let all: Vec<String> = told(&s).iter().map(|t| words(t).concat().concat()).collect();
    assert_eq!(all, ["Ebb footnote 1\n", "Flow\n", "1 Low tide\n"]);
    let last = told(&s)[2].lines[0].rect;
    s.press(0, last.x + 5.0, last.y - 2.0, Unit::Char, false).unwrap();
    assert_eq!(s.selection().head.para, told(&s)[2].para);
}

/// A picture in a line, 10 points wide and high.
const SHELL: &str = "<w:r><w:drawing><wp:inline xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"><wp:extent cx=\"127000\" cy=\"127000\"/><wp:docPr id=\"1\" name=\"Shell\" descr=\"A shell\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:blipFill><a:blip r:embed=\"none\"/></pic:blipFill><pic:spPr/></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>";

/// The first row of a table is there again on every page, but only told once, as is what it shows.
#[test]
fn rows_that_repeat_are_told_once() {
    let row = |more: &str, text: &str| format!("<w:tr>{more}<w:tc>{text}</w:tc></w:tr>");
    let rows: String = (0..150).map(|n| row("", &p(&format!("Row {n}")))).collect();
    let head = row("<w:trPr><w:tblHeader/></w:trPr>", &p("Head").replace("</w:p>", SHELL));
    let table = format!("<w:tbl><w:tblGrid><w:gridCol w:w=\"3000\"/></w:tblGrid>{head}{rows}</w:tbl>");
    let s = open(&(table + &p("End")));
    let t = told(&s);
    assert_eq!(t.len(), 152);
    assert_eq!(words(&t[0]).concat().concat(), "HeadPicture: A shell\n");
    assert_eq!(t[0].drawings.len(), 1, "{:?}", t[0].drawings);
}

/// What stands in a box comes after the text around it, and nothing twice.
#[test]
fn boxes_are_told_after_the_text() {
    let ns = "xmlns:wps=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\"";
    let inside = format!("<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx><wps:bodyPr/>", p("In the box"));
    let shape = SHELL
        .replace("drawingml/2006/picture\">", "drawingml/2006/shape\">")
        .replace("127000", "1270000")
        .replace("Shell", "Box");
    let (from, to) = (shape.find("<pic:pic").unwrap(), shape.find("</pic:pic>").unwrap() + "</pic:pic>".len());
    let size =
        "<a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"1270000\" cy=\"1270000\"/></a:xfrm><a:prstGeom prst=\"rect\"/>";
    let wps = format!("<wps:wsp {ns}><wps:spPr>{size}</wps:spPr>{inside}</wps:wsp>");
    let shape = format!("{}{wps}{}", &shape[..from], &shape[to..]);
    let s = open(&(p("Before").replace("</w:p>", &shape) + &p("After")));
    let all: Vec<String> = told(&s).iter().map(|t| words(t).concat().concat()).collect();
    assert_eq!(all, ["BeforePicture: A shell\n", "After\n", "In the box\n"]);
}

/// The picture in a header is told where the header is written, and nowhere else.
#[test]
fn pictures_of_a_header_are_told_once() {
    let page = |n: usize| p(&format!("Body {n}")).replace("</w:r>", "<w:br w:type=\"page\"/></w:r>");
    let mut s = open(&(0..3).map(page).collect::<String>());
    s.enter_margin(1, false).unwrap();
    s.input("Coast ").unwrap();
    s.insert_pictures(&[NewPicture::of(png_bytes(40, 40)).unwrap()]).unwrap();
    s.describe_picture("A buoy").unwrap();
    let t = told(&s);
    assert_eq!((t.len(), words(&t[0]).concat().concat().as_str()), (1, "Coast Picture: A buoy\n"));
    let at: Vec<_> = t[0].drawings.iter().map(|d| (d.page, d.alt.as_str())).collect();
    assert_eq!(at, [(1, "A buoy")]);
    s.leave_margin().unwrap();
    assert!(told(&s).iter().all(|t| t.drawings.is_empty()));
}

/// Where each paragraph is among cells: the row and column of each cell around it, from outside.
fn cells(s: &Session) -> Vec<(String, Vec<String>)> {
    let place = |c: &write_session::InCell| {
        let head = if c.header { "head " } else { "" };
        format!("{head}{:?} {:?} of {:?}", c.rows, c.columns, c.size)
    };
    told(s).iter().map(|t| (words(t).concat().concat(), t.cells.iter().map(place).collect())).collect()
}

#[test]
fn cells_are_told_with_their_place() {
    let cell = |more: &str, inside: &str| format!("<w:tc><w:tcPr>{more}</w:tcPr>{inside}</w:tc>");
    let grid = "<w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>";
    let table = |rows: &str| format!("<w:tbl><w:tblPr/>{grid}{rows}</w:tbl>");
    let row = |more: &str, cells: String| format!("<w:tr><w:trPr>{more}</w:trPr>{cells}</w:tr>");
    let inner = table(&row("", cell("", &p("in")) + &cell("", &p("side"))));
    let rows = [
        row("<w:tblHeader/>", cell("<w:gridSpan w:val=\"2\"/>", &(p("Tides") + &p("and winds")))),
        row("", cell("<w:vMerge w:val=\"restart\"/>", &p("Ebb")) + &cell("", &(inner + &p("after")))),
        row("", cell("<w:vMerge/>", &p("hidden")) + &cell("", &p("Flow"))),
    ];
    let s = open(&(p("Before") + &table(&rows.concat()) + &p("After")));
    let want: [(&str, &[&str]); 9] = [
        ("Before\n", &[]),
        ("Tides\n", &["head 0..1 0..2 of (3, 2)"]),
        ("and winds\n", &["head 0..1 0..2 of (3, 2)"]),
        ("Ebb\n", &["1..3 0..1 of (3, 2)"]),
        ("in\n", &["1..2 1..2 of (3, 2)", "0..1 0..1 of (1, 2)"]),
        ("side\n", &["1..2 1..2 of (3, 2)", "0..1 1..2 of (1, 2)"]),
        ("after\n", &["1..2 1..2 of (3, 2)"]),
        ("Flow\n", &["2..3 1..2 of (3, 2)"]),
        ("After\n", &[]),
    ];
    let got = cells(&s);
    let got: Vec<(&str, Vec<&str>)> = got.iter().map(|(t, c)| (&**t, c.iter().map(|c| &**c).collect())).collect();
    assert_eq!(got, want.map(|(t, c)| (t, c.to_vec())));
}

/// A row that goes on over the page is read cell by cell, not page by page.
#[test]
fn cells_on_two_pages_are_told_in_one() {
    let many = |name: &str| (0..60).map(|n| p(&format!("{name}{n}"))).collect::<String>();
    let grid = "<w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>";
    let row = format!("<w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr>", many("a"), many("b"));
    let s = open(&(format!("<w:tbl><w:tblPr/>{grid}{row}</w:tbl>") + &p("After")));
    assert!(s.layout().pages.len() > 1);
    let all: Vec<String> = cells(&s).into_iter().map(|c| c.0).collect();
    let want = ["a", "b"].iter().flat_map(|name| (0..60).map(move |n| format!("{name}{n}\n")));
    assert_eq!(all, want.chain(["After\n".to_string()]).collect::<Vec<_>>());
}

#[test]
fn notes_are_told_after_their_page() {
    let mark = |kind: &str, id: i32| format!("<w:r><w:{kind}Reference w:id=\"{id}\"/></w:r>");
    let with = |text: &str, mark: String| p(text).replace("</w:p>", &(mark + "</w:p>"));
    let note = |kind: &str, id: i32, text: &str| {
        format!(
            "<w:{kind} w:id=\"{id}\"><w:p><w:r><w:{kind}Ref/></w:r><w:r><w:t xml:space=\"preserve\"> {text}</w:t></w:r></w:p>{}</w:{kind}>",
            p("more")
        )
    };
    let own = "<w:r><w:footnoteReference w:customMarkFollows=\"1\" w:id=\"3\"/><w:t>*</w:t></w:r>".to_string();
    let body = [
        with("one", mark("footnote", 2)),
        with("two", mark("endnote", 2)),
        p("next").replace("<w:p>", "<w:p><w:pPr><w:pageBreakBefore/></w:pPr>"),
        with("last", own),
    ]
    .concat();
    let feet = note("footnote", 2, "first") + &note("footnote", 3, "third").replace("<w:footnoteRef/>", "<w:t>*</w:t>");
    let s = open_with(&body, &[("footnotes", &feet), ("endnotes", &note("endnote", 2, "second"))]);
    let all: Vec<String> = told(&s)
        .iter()
        .map(|t| format!("{:?} {}", t.note.as_ref().map(|n| n.kind), words(t).concat().concat().trim_end()))
        .collect();
    let want = [
        "None one footnote 1",
        "None two endnote i",
        "Some(Foot) 1 first",
        "Some(Foot) more",
        "None next",
        "None last footnote *",
        "Some(End) i second",
        "Some(End) more",
        "Some(Foot) * third",
        "Some(Foot) more",
    ];
    assert_eq!(all, want);
}
