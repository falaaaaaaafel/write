//! Moving parts of the text, and what becomes of sections, bookmarks and fields then.
use write_doc::{Document, Paper, model::*, package::Package, xml::namespace};

const HEADER: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";
const SIZE: &str = "<w:pgSz w:w=\"11906\" w:h=\"16838\"/>";
const WIDE: &str = "<w:pgSz w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"/>";

fn open(body: &str) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    let mut body = body.to_string();
    for id in ["A", "B"] {
        let xml = format!("<w:hdr{ns}><w:p><w:r><w:t>{id}</w:t></w:r></w:p></w:hdr>").into_bytes();
        let part = p.add_part("word/header", "xml", HEADER, xml).unwrap();
        let rel = p.add_rel("word/document.xml", "header", &part, false).unwrap();
        body = body.replace(&format!("r:id=\"{id}\""), &format!("r:id=\"{rel}\""));
    }
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

/// Paragraphs, one for each letter. `|` with a setup in brackets ends a section with the letter before it,
/// or with an empty paragraph after `_`.
fn doc(text: &str, setups: &[&str]) -> Document {
    let mut out = String::new();
    let mut setups = setups.iter();
    let letters: Vec<char> = text.chars().collect();
    for (i, c) in letters.iter().enumerate().filter(|(_, c)| **c != '|') {
        let end = letters.get(i + 1) == Some(&'|');
        let end = if end { format!("<w:sectPr>{}</w:sectPr>", setups.next().unwrap()) } else { String::new() };
        let props = if end.is_empty() { end } else { format!("<w:pPr>{end}</w:pPr>") };
        let run = if *c == '_' { String::new() } else { format!("<w:r><w:t>{c}</w:t></w:r>") };
        out += &format!("<w:p>{props}{run}</w:p>");
    }
    open(&format!("{out}<w:sectPr>{}</w:sectPr>", setups.next().unwrap()))
}

/// The text with the end of every section, and the setups.
fn told(d: &Document) -> (String, Vec<String>) {
    let (mut text, mut setups) = (String::new(), vec![]);
    let bare = |xml: &str| {
        let xml = xml.replace("w:", "").replace(" r:id", " id");
        let from = xml.find('>').unwrap() + 1;
        xml.rfind("</").filter(|to| *to >= from).map_or(String::new(), |to| xml[from..to].into())
    };
    for b in &d.snapshot().body().blocks {
        match b {
            Block::Para(p) => {
                text += &if p.is_empty() { "_".into() } else { p.plain() };
                if let Some(s) = p.props.get("sectPr") {
                    text.push('|');
                    setups.push(bare(s));
                }
            }
            Block::Group(_) => text.push('#'),
            Block::Section(r) => setups.push(bare(&r.xml)),
            Block::Raw(_) => text.push('-'),
        }
    }
    (text, setups)
}

fn go(d: &mut Document, part: std::ops::Range<usize>, to: usize) -> (String, Vec<String>) {
    let before = d.save().unwrap();
    d.edit(None, |e| e.move_blocks(part, to, &mut vec![]).map(|_| None)).unwrap();
    assert!(d.is_current());
    let out = told(d);
    d.undo().unwrap();
    assert_eq!(d.save().unwrap(), before, "one step back");
    d.redo().unwrap();
    out
}

fn plain(xml: &str) -> String {
    xml.replace("w:", "")
}

#[test]
fn text_without_sections_only_changes_its_order() {
    for (part, to, want) in [
        (0..2, 5, "cdeab"),
        (0..2, 3, "cabde"),
        (3..5, 0, "deabc"),
        (4..5, 1, "aebcd"),
        (1..2, 1, "abcde"),
        (1..3, 3, "abcde"),
        (1..4, 2, "abcde"),
        (0..5, 5, "abcde"),
    ] {
        assert_eq!(go(&mut doc("abcde", &[SIZE]), part.clone(), to).0, want, "{part:?} to {to}");
    }
}

#[test]
fn whole_sections_take_their_pages_along() {
    let (size, wide) = (plain(SIZE), plain(WIDE));
    let small = "<pgSz w=\"5000\" h=\"5000\"/>";
    let all = [SIZE, WIDE, "<w:pgSz w:w=\"5000\" w:h=\"5000\"/>"];
    let new = || doc("ab|cd|ef", &all);
    // The first to the end, the last to the front, and the middle one either way.
    assert_eq!(go(&mut new(), 0..2, 6), ("cd|ef|ab".into(), vec![wide.clone(), small.into(), size.clone()]));
    assert_eq!(go(&mut new(), 4..6, 0), ("ef|ab|cd".into(), vec![small.into(), size.clone(), wide.clone()]));
    assert_eq!(go(&mut new(), 2..4, 0), ("cd|ab|ef".into(), vec![wide.clone(), size.clone(), small.into()]));
    assert_eq!(go(&mut new(), 2..4, 6), ("ab|ef|cd".into(), vec![size.clone(), small.into(), wide.clone()]));
    // One with nothing in it stays a page without text.
    assert_eq!(go(&mut doc("_|ab", &[WIDE, SIZE]), 1..3, 0), ("ab|_".into(), vec![size.clone(), wide.clone()]));
    // A paragraph that was there for the break alone goes when there is none after it.
    assert_eq!(go(&mut doc("a_|b", &[SIZE, WIDE]), 0..2, 3), ("b|a".into(), vec![wide, size]));
}

#[test]
fn a_part_of_a_section_joins_the_one_where_it_goes() {
    let (size, wide) = (plain(SIZE), plain(WIDE));
    let both = || vec![size.clone(), wide.clone()];
    let new = || doc("abc|def", &[SIZE, WIDE]);
    assert_eq!(go(&mut new(), 0..1, 5), ("bc|deaf".into(), both()));
    assert_eq!(go(&mut new(), 4..5, 1), ("aebc|df".into(), both()));
    // The end of a section stays where it is, whether in a paragraph with text or in one of its own.
    assert_eq!(go(&mut new(), 2..3, 6), ("ab|defc".into(), both()));
    assert_eq!(go(&mut new(), 5..6, 0), ("fabc|de".into(), both()));
    assert_eq!(go(&mut doc("ab_|c", &[SIZE, WIDE]), 1..3, 4), ("a_|cb".into(), both()));
    // Between two sections, it is a part of the next one, unless it comes from the other.
    assert_eq!(go(&mut doc("a|b|cd", &[SIZE, WIDE, SIZE]), 3..4, 1).0, "a|db|c");
    assert_eq!(go(&mut doc("ab|c", &[SIZE, WIDE]), 0..1, 2).0, "ba|c");
}

#[test]
fn a_section_inside_goes_along() {
    // A chapter with a wide page in its middle.
    let (size, wide) = (plain(SIZE), plain(WIDE));
    let new = |last: &str| doc("abcd|w|ef", &[SIZE, WIDE, last]);
    let continued = vec![size.clone(), wide.clone(), size.clone()];
    // It is d, w and e. The text that comes together around the gap is one section again.
    assert_eq!(go(&mut new(SIZE), 3..6, 1), ("ad|w|ebcf".into(), continued.clone()));
    assert_eq!(go(&mut new(SIZE), 3..6, 7), ("abcfd|w|e".into(), continued));
    // A break without other pages goes along too.
    assert_eq!(go(&mut doc("ab|cd|xyz", &[SIZE, SIZE, SIZE]), 1..3, 6).0, "ad|xyb|cz");
    // Unless the pages after the wide one are others.
    let other = "<w:pgSz w:w=\"5000\" w:h=\"5000\"/>";
    let (text, setups) = go(&mut new(other), 3..6, 1);
    assert_eq!((text.as_str(), setups), ("ad|w|ebc|f", vec![size.clone(), wide, size, plain(other)]));
}

#[test]
fn a_section_that_goes_on_after_another_does_not_begin_anew() {
    let numbers = format!("{SIZE}<w:pgNumType w:fmt=\"decimal\" w:start=\"1\"/><w:titlePg/>");
    let mut d = doc("w|abc", &[WIDE, &numbers]);
    let (text, setups) = go(&mut d, 0..1, 2);
    assert_eq!(text, "a|w|bc");
    let rest = "<pgSz w=\"11906\" h=\"16838\"/><pgNumType fmt=\"decimal\"/>";
    assert_eq!(setups, [plain(&numbers), plain(WIDE), rest.into()]);
    // On the same page it goes on there.
    let columns = format!("<w:type w:val=\"continuous\"/>{SIZE}<w:cols w:num=\"2\"/>");
    let (text, setups) = go(&mut doc("w|abc", &[&columns, SIZE]), 0..1, 2);
    assert_eq!(text, "a|w|bc");
    assert_eq!(setups[2], format!("<type val=\"continuous\"/>{}", plain(SIZE)));
}

#[test]
fn every_section_keeps_its_headers() {
    let header = |id: &str| format!("<w:headerReference w:type=\"default\" r:id=\"{id}\"/>{SIZE}");
    let shown = |d: &Document| -> Vec<String> {
        let snap = d.snapshot();
        let mut last = String::new();
        told(d)
            .1
            .iter()
            .map(|s| {
                if let Some(at) = s.find("id=\"") {
                    let id = s[at + 4..].split('"').next().unwrap();
                    let part = snap.rel(&snap.body().part, id).unwrap().target.clone();
                    last = snap.story(&part).unwrap().paras().iter().map(|p| p.plain()).collect();
                }
                last.clone()
            })
            .collect()
    };
    // The second follows the first, and the third has its own.
    let setups = [header("A"), SIZE.into(), header("B")];
    let new = || doc("a|b|c", &setups.each_ref().map(String::as_str));
    assert_eq!(shown(&new()), ["A", "A", "B"]);
    for (part, to, text, headers) in [
        (0..1, 3, "b|c|a", ["A", "B", "A"]),
        (1..2, 0, "b|a|c", ["A", "A", "B"]),
        (1..2, 3, "a|c|b", ["A", "B", "A"]),
        (2..3, 0, "c|a|b", ["B", "A", "A"]),
    ] {
        let mut d = new();
        assert_eq!(go(&mut d, part, to).0, text);
        assert_eq!(shown(&d), headers, "{text}");
    }
    // One without a header still has none after one that has.
    let mut d = doc("a|b", &[SIZE, &header("B")]);
    assert_eq!(go(&mut d, 0..1, 2).0, "b|a");
    assert_eq!(shown(&d), ["B", ""]);
}

#[test]
fn what_marks_a_part_goes_along() {
    let p = |t: &str| format!("<w:p><w:r><w:t>{t}</w:t></w:r></w:p>");
    let start = |n: u32| format!("<w:bookmarkStart w:id=\"{n}\" w:name=\"m{n}\"/>");
    let end = |n: u32| format!("<w:bookmarkEnd w:id=\"{n}\"/>");
    let order = |d: &Document| {
        let of = |b: &Block| match b {
            Block::Para(p) => Some(p.plain()),
            Block::Raw(r) => {
                let id = r.xml.split("w:id=\"").nth(1)?.split('"').next()?;
                Some(if r.xml.contains("Start") { format!("<{id}") } else { format!("{id}>") })
            }
            _ => None,
        };
        d.snapshot().body().blocks.iter().filter_map(of).collect::<Vec<_>>().join(" ")
    };
    let mut d = open(&[start(1), p("a"), end(1), start(2), p("b"), end(2), p("c"), "<w:sectPr/>".into()].concat());
    assert_eq!(order(&d), "<1 a 1> <2 b 2> c");
    // The caller knows of the text alone: b is all there is up to c.
    go(&mut d, 4..6, 0);
    assert_eq!(order(&d), "<2 b 2> <1 a 1> c");
    // a is all up to b, and goes to the end.
    let mut d = open(&[start(1), p("a"), end(1), start(2), p("b"), end(2), p("c"), "<w:sectPr/>".into()].concat());
    go(&mut d, 1..4, 7);
    assert_eq!(order(&d), "<2 b 2> c <1 a 1>");

    // Marks go with the text that they are about, and stay about the same.
    let text = |marks: &str| {
        let part = |t: &str| match (t.strip_prefix('<'), t.strip_suffix('>')) {
            (Some(n), _) => start(n.parse().unwrap()),
            (_, Some(n)) => end(n.parse().unwrap()),
            _ => p(t),
        };
        open(&(marks.split(' ').map(part).collect::<String>() + "<w:sectPr/>"))
    };
    for (was, part, to, now) in [
        ("<1 a 1> b c", 1..2, 4, "b <1 a 1> c"),
        ("a <1 b 1> c", 0..1, 3, "<1 b 1> a c"),
        ("a <1 b 1> c", 2..3, 0, "<1 b 1> a c"),
        ("a <1 b 1> c", 4..5, 2, "a c <1 b 1>"),
        ("<1 <2 a 2> 1> b", 2..3, 6, "b <1 <2 a 2> 1>"),
        // Two in one bookmark change places in it.
        ("<1 a b 1> c", 1..2, 3, "<1 b a 1> c"),
        ("<1 a b 1> c", 2..3, 1, "<1 b a 1> c"),
        ("<1 a <2 b 2> 1> c", 1..2, 4, "<1 <2 b 2> a 1> c"),
    ] {
        let mut d = text(was);
        go(&mut d, part, to);
        assert_eq!(order(&d), now, "{was}");
    }
    // Marks alone are no text to move or to take away.
    let mut d = text("<1 a 1>");
    d.edit(None, |e| {
        assert!(e.remove_blocks(0..1)? && e.move_blocks(0..1, 3, &mut vec![])?);
        Ok(None)
    })
    .unwrap();
    assert_eq!(order(&d), "<1 a 1>");
}

#[test]
fn a_mark_still_begins_before_it_ends() {
    // Paragraphs are in round brackets, and what the bookmark is about in square ones.
    let signs = [
        ("(", "<w:p>"),
        (")", "</w:p>"),
        ("[", "<w:bookmarkStart w:id=\"1\" w:name=\"m\"/>"),
        ("]", "<w:bookmarkEnd w:id=\"1\"/>"),
    ];
    let xml = |text: &str| {
        let sign = |c: char| signs.iter().find(|s| s.0.starts_with(c)).map(|s| s.1.to_string());
        text.chars().map(|c| sign(c).unwrap_or_else(|| format!("<w:r><w:t>{c}</w:t></w:r>"))).collect::<String>()
    };
    let shown = |d: &Document| {
        let p = Package::read(&d.save().unwrap()).unwrap();
        let xml = String::from_utf8(p.get("word/document.xml").unwrap().to_vec()).unwrap();
        let body = xml.split("<w:body>").nth(1).unwrap().split("<w:sectPr").next().unwrap().to_string();
        let body = body.replace("<w:r><w:t>", "").replace("</w:t></w:r>", "");
        signs.iter().fold(body, |b, (sign, xml)| b.replace(xml, sign))
    };
    for (was, part, to, now) in [
        // It keeps the part with its end, where a comment has its sign.
        ("(a)(b[c)(d]e)(f)", 2..3, 0, "[(d]e)(a)(bc)(f)"),
        ("(a)(b[c)(d]e)(f)", 1..2, 4, "(a)[(d]e)(f)(bc)"),
        // The marks can also stand between paragraphs.
        ("(a)[(b)(c)](d)", 3..5, 0, "[(c)](a)(b)(d)"),
        ("(a)[(b)(c)](d)", 0..1, 3, "[(b)(a)(c)](d)"),
        // What is all in one part or around both stays as it is.
        ("(a[b]c)(d)", 1..2, 0, "(d)(a[b]c)"),
        ("(a[b)(c)(d)(e]f)", 1..2, 3, "(a[b)(d)(c)(e]f)"),
    ] {
        let mut d = open(&(xml(was) + "<w:sectPr/>"));
        assert_eq!(shown(&d), was);
        go(&mut d, part, to);
        assert_eq!(shown(&d), now, "{was}");
    }
}

#[test]
fn nothing_moves_into_a_field() {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let first = format!("<w:p>{}<w:r><w:instrText> TOC </w:instrText></w:r>{}</w:p>", c("begin"), c("separate"));
    let p = |t: &str| format!("<w:p><w:r><w:t>{t}</w:t></w:r></w:p>");
    let last = format!("<w:p>{}<w:r><w:t>c</w:t></w:r></w:p>", c("end"));
    let mut d = open(&[p("a"), first, p("b"), last, p("d"), "<w:sectPr/>".into()].concat());
    for (part, to, moved) in [(4..5, 3, false), (0..1, 2, false), (4..5, 1, true), (0..1, 4, true)] {
        let mut done = None;
        d.edit(None, |e| {
            done = Some(e.move_blocks(part.clone(), to, &mut vec![])?);
            Ok(None)
        })
        .unwrap();
        assert_eq!(done, Some(moved), "{part:?} to {to}");
        if moved {
            d.undo().unwrap();
        }
    }
}

#[test]
fn half_a_field_does_not_move() {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let first = format!("<w:p>{}<w:r><w:instrText> TOC </w:instrText></w:r>{}</w:p>", c("begin"), c("separate"));
    let last = format!("<w:p>{}</w:p>", c("end"));
    let p = |t: &str| format!("<w:p><w:r><w:t>{t}</w:t></w:r></w:p>");
    let mut d = open(&[p("a"), first, p("b"), last, p("c"), "<w:sectPr/>".into()].concat());
    let before = d.save().unwrap();
    let mut done = true;
    for (part, moved) in [(1..3, false), (2..4, false), (1..4, true), (2..3, true)] {
        d.edit(None, |e| {
            done = e.move_blocks(part.clone(), 0, &mut vec![])?;
            Ok(None)
        })
        .unwrap();
        assert_eq!(done, moved, "{part:?}");
        if moved {
            d.undo().unwrap();
        }
        assert_eq!(d.save().unwrap(), before);
    }
}

#[test]
fn a_table_at_the_end_gets_a_paragraph_after_it() {
    let p = |t: &str| format!("<w:p><w:r><w:t>{t}</w:t></w:r></w:p>");
    let table = format!(
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"900\"/></w:tblGrid><w:tr><w:tc><w:tcPr/>{}</w:tc></w:tr></w:tbl>",
        p("t")
    );
    let mut d = open(&[p("a"), table.clone(), p("b"), "<w:sectPr/>".into()].concat());
    assert_eq!(go(&mut d, 0..2, 3).0, "ba#_");
    // The end of a section stands below a table too.
    let end = format!("<w:p><w:pPr><w:sectPr>{SIZE}</w:sectPr></w:pPr></w:p>");
    let mut d = open(&[p("a"), end, p("b"), table.clone(), format!("<w:sectPr>{WIDE}</w:sectPr>")].concat());
    assert_eq!(go(&mut d, 2..4, 0).0, "b#_|a");
}

#[test]
fn whole_sections_go_with_their_text() {
    let (size, wide) = (plain(SIZE), plain(WIDE));
    let take = |text: &str, setups: &[&str], part: std::ops::Range<usize>| {
        let mut d = doc(text, setups);
        let before = d.save().unwrap();
        d.edit(None, |e| e.remove_blocks(part).map(|_| None)).unwrap();
        assert!(d.is_current());
        let out = told(&d);
        d.undo().unwrap();
        assert_eq!(d.save().unwrap(), before);
        out
    };
    assert_eq!(take("abc", &[SIZE], 1..2), ("ac".into(), vec![size.clone()]));
    assert_eq!(take("a|b|c", &[SIZE, WIDE, SIZE], 1..2), ("a|c".into(), vec![size.clone(), size.clone()]));
    assert_eq!(take("a|bc", &[WIDE, SIZE], 1..3), ("a".into(), vec![wide.clone()]));
    // The rest of a section keeps its pages, and text around a gap goes on when they are the same.
    assert_eq!(take("ab|cd", &[SIZE, WIDE], 1..2), ("a|cd".into(), vec![size.clone(), wide]));
    assert_eq!(take("ab|w|cd", &[SIZE, WIDE, SIZE], 1..4), ("ad".into(), vec![size.clone()]));
    assert_eq!(take("ab|cd", &[SIZE, WIDE], 1..3).0, "a|d");
    // There is always a paragraph.
    assert_eq!(take("a|bc", &[WIDE, SIZE], 0..3), ("_".into(), vec![size]));
}

#[test]
fn what_stays_the_same_is_not_written_anew() {
    // Somebody else's order of what is in a setup, and a name that nobody knows.
    let odd = "<w:cols w:space=\"720\"/><w:pgSz w:h=\"16838\" w:w=\"11906\"/><w:strange/>";
    let mut d = doc("ab|cd", &[odd, odd]);
    let (_, setups) = go(&mut d, 2..3, 4);
    assert_eq!(setups, [plain(odd), plain(odd)]);
}
