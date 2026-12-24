//! Sections: where they end, what becomes of them when that goes, their columns, and headers of their own.
use write_doc::{
    Columns, Document, Keep, Line, PageChange, Paper, Pos, Selection, Start, Which,
    format::{Edges, LineStyle, VAlign},
    model::*,
    package::Package,
    page::{BorderPages, Borders},
    xml::namespace,
};

const HEADER: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";

/// A document with headers that go by these ids.
fn open_with(body: &str, headers: &[(&str, &str)]) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r", "wp", "a", "pic", "w14"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    let mut body = body.to_string();
    for (id, text) in headers {
        let xml = format!("<w:hdr{ns}>{text}</w:hdr>").into_bytes();
        let part = p.add_part("word/header", "xml", HEADER, xml).unwrap();
        let rel = p.add_rel("word/document.xml", "header", &part, false).unwrap();
        body = body.replace(&format!("r:id=\"{id}\""), &format!("r:id=\"{rel}\""));
    }
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

fn open(body: &str) -> Document {
    open_with(body, &[])
}

const SIZE: &str = "<w:pgSz w:w=\"11906\" w:h=\"16838\"/>";
const WIDE: &str = "<w:pgSz w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"/>";

fn sect(content: &str) -> String {
    format!("<w:sectPr>{content}</w:sectPr>")
}

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// A paragraph that ends a section.
fn last(text: &str, content: &str) -> String {
    let run = if text.is_empty() { String::new() } else { format!("<w:r><w:t>{text}</w:t></w:r>") };
    format!("<w:p><w:pPr>{}</w:pPr>{run}</w:p>", sect(content))
}

fn header(kind: &str, id: &str) -> String {
    format!("<w:headerReference w:type=\"{kind}\" r:id=\"{id}\"/>")
}

fn part(d: &Document, name: &str) -> String {
    let p = Package::read(&d.save().unwrap()).unwrap();
    String::from_utf8(p.get(name).unwrap_or_else(|| panic!("there is no {name}")).to_vec()).unwrap()
}

/// The body in the file, without prefixes.
fn body(d: &Document) -> String {
    let xml = part(d, "word/document.xml");
    let from = xml.find("<w:body>").unwrap() + 8;
    xml[from..xml.rfind("</w:body>").unwrap()].replace("w:", "")
}

/// The same for what a test expects.
fn plain(xml: &str) -> String {
    xml.replace("w:", "")
}

fn block(d: &Document, n: usize) -> NodeId {
    d.snapshot().body().blocks[n].id()
}

/// The node that ends the last section.
fn end(d: &Document) -> NodeId {
    d.snapshot().body().blocks.last().unwrap().id()
}

/// Ends the section at a character of a block, and tells what the caret is before then.
fn split(d: &mut Document, (n, at): (usize, usize), start: Start) -> (String, usize) {
    let pos = Pos { para: block(d, n), at };
    let mut to = pos;
    d.edit(None, |e| {
        to = e.break_section(pos, start)?;
        Ok(None)
    })
    .unwrap();
    assert!(d.is_current());
    (d.snapshot().para(to.para).unwrap().plain(), to.at)
}

fn join(d: &mut Document, first: NodeId, keep: Keep) {
    d.edit(None, |e| e.join_sections(first, keep).map(|_| None)).unwrap();
    assert!(d.is_current());
}

fn change(d: &mut Document, id: NodeId, c: &[PageChange]) {
    d.edit(None, |e| e.change_page(id, c).map(|()| None)).unwrap();
}

// --- Where a section ends ---------------------------------------------------------------------------

#[test]
fn a_section_ends_in_the_middle_of_a_paragraph() {
    let mut d = open(&(p("onetwo") + &sect(SIZE)));
    assert_eq!(split(&mut d, (0, 3), Start::NextPage), ("two".into(), 0));
    let rest = sect(SIZE);
    assert_eq!(body(&d), plain(&(last("one", SIZE) + &p("two") + &rest)));
    d.undo().unwrap();
    assert_eq!(body(&d), plain(&(p("onetwo") + &sect(SIZE))));
}

#[test]
fn a_section_that_ends_between_paragraphs_leaves_no_empty_one() {
    let text = p("one") + &p("two") + &sect(SIZE);
    let want = last("one", SIZE) + &p("two") + &sect(&format!("<w:type w:val=\"continuous\"/>{SIZE}"));
    // Before a paragraph, and after the one before it.
    for at in [(1, 0), (0, 3)] {
        let mut d = open(&text);
        assert_eq!(split(&mut d, at, Start::Continuous), ("two".into(), 0), "{at:?}");
        assert_eq!(body(&d), plain(&want), "{at:?}");
    }
}

#[test]
fn a_section_that_ends_in_this_paragraph_ends_there_again() {
    let rest = |text: &str| last(text, &format!("<w:type w:val=\"continuous\"/>{WIDE}"));
    for (at, one, two) in [(3, "one", "two"), (6, "onetwo", ""), (0, "", "onetwo")] {
        let mut d = open(&(last("onetwo", WIDE) + &p("three") + &sect(SIZE)));
        assert_eq!(split(&mut d, (0, at), Start::Continuous), (two.into(), 0));
        assert_eq!(body(&d), plain(&(last(one, WIDE) + &rest(two) + &p("three") + &sect(SIZE))), "{at}");
    }
}

#[test]
fn a_section_can_end_where_no_paragraph_can_hold_it() {
    let table =
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"3000\"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>";
    // At the start of the text, after a table, and at the end where there is nothing to go on with.
    let mut d = open(&(p("one") + &sect(SIZE)));
    split(&mut d, (0, 0), Start::OddPage);
    let rest = sect(&format!("<w:type w:val=\"oddPage\"/>{SIZE}"));
    assert_eq!(body(&d), plain(&(last("", SIZE) + &p("one") + &rest)));

    let mut d = open(&(table.to_string() + &p("one") + &sect(SIZE)));
    split(&mut d, (1, 0), Start::EvenPage);
    let rest = sect(&format!("<w:type w:val=\"evenPage\"/>{SIZE}"));
    assert_eq!(body(&d), plain(&(table.to_string() + &last("", SIZE) + &p("one") + &rest)));

    let mut d = open(&(p("one") + &sect(SIZE)));
    assert_eq!(split(&mut d, (0, 3), Start::NextPage), (String::new(), 0));
    let rest = sect(SIZE);
    assert_eq!(body(&d), plain(&(last("one", SIZE) + "<w:p/>" + &rest)));
}

#[test]
fn a_new_paragraph_for_the_break_is_no_heading() {
    let heading = "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>one</w:t></w:r></w:p>";
    let mut d = open(&(heading.to_string() + &sect(SIZE)));
    split(&mut d, (0, 0), Start::NextPage);
    assert!(body(&d).starts_with(&plain(&(last("", SIZE) + heading))), "{}", body(&d));
}

/// What says how a section begins stays with its beginning, and headers go on in what follows.
#[test]
fn a_break_changes_nothing_but_the_break() {
    let begins = "<w:type w:val=\"oddPage\"/>";
    let number = "<w:pgNumType w:fmt=\"lowerRoman\" w:start=\"5\"/>";
    let (def, first) = (header("default", "h1"), header("first", "h2"));
    let content = format!("{def}{first}{begins}{SIZE}{number}<w:cols w:num=\"2\"/><w:titlePg/>");
    let mut d = open_with(&(p("one") + &p("two") + &sect(&content)), &[("h1", &p("top")), ("h2", &p("first"))]);
    let was = body(&d);
    split(&mut d, (1, 0), Start::Continuous);
    let now = body(&d);
    let (head, tail) = now.split_at(now.find("two").unwrap());
    let has = |s: &str| {
        ["Reference", "oddPage", "continuous", "start=\"5\"", "lowerRoman", "titlePg", "num=\"2\""]
            .map(|k| s.contains(k) as u8)
    };
    assert_eq!(has(head), [1, 1, 0, 1, 1, 1, 1], "{head}");
    assert_eq!(has(tail), [0, 0, 1, 0, 1, 0, 1], "{tail}");
    // And when the break goes, all is as it was, whichever section is kept.
    for keep in [Keep::First, Keep::Second] {
        let mut d = Document::open(&d.save().unwrap()).unwrap();
        let first = block(&d, 0);
        join(&mut d, first, keep);
        assert_eq!(body(&d), was, "{keep:?}");
    }
}

#[test]
fn a_section_can_end_where_the_file_says_nothing_of_pages() {
    let mut d = open(&(p("one") + &p("two")));
    split(&mut d, (1, 0), Start::Continuous);
    assert_eq!(
        body(&d),
        plain(&(last("one", "") + &p("two") + &sect("<w:type w:val=\"continuous\"/>")))
            .replace("<sectPr></sectPr>", "<sectPr/>")
    );
}

// --- Two sections become one -------------------------------------------------------------------------

/// Three sections: upright, lying and upright, the second and third with headers of their own.
fn three() -> Document {
    let (a, b, c) = (header("default", "h1"), header("default", "h2"), header("default", "h3"));
    let text = last("one", &format!("{a}{SIZE}"))
        + &last("two", &format!("{b}<w:type w:val=\"continuous\"/>{WIDE}"))
        + &p("three")
        + &sect(&format!("{c}{SIZE}"));
    open_with(&text, &[("h1", &p("A")), ("h2", &p("B")), ("h3", &p("C"))])
}

/// The headers of all sections in the file, by what is in them, and whether the paper lies.
fn pages(d: &Document) -> Vec<(String, bool)> {
    let snap = d.snapshot();
    let xml = body(d);
    let one = |s: &str| {
        let s = &s[..s.find("</sectPr>").unwrap_or(0)];
        let id = s.split("r:id=\"").nth(1).map(|r| &r[..r.find('"').unwrap()]);
        let text = id.map(|i| {
            let part = &snap.rel("word/document.xml", i).unwrap().target;
            snap.story(part).unwrap().paras().iter().map(|p| p.plain()).collect::<String>()
        });
        (text.unwrap_or("-".into()), s.contains("landscape"))
    };
    xml.split("<sectPr").skip(1).map(one).collect()
}

fn of(all: &[(&str, bool)]) -> Vec<(String, bool)> {
    all.iter().map(|(t, w)| (t.to_string(), *w)).collect()
}

#[test]
fn the_pages_of_either_section_are_kept() {
    let mut d = three();
    assert_eq!(pages(&d), of(&[("A", false), ("B", true), ("C", false)]));
    let first = block(&d, 0);
    join(&mut d, first, Keep::Second);
    assert_eq!(pages(&d), of(&[("B", true), ("C", false)]));
    assert!(!body(&d)[..body(&d).find("two").unwrap()].contains("continuous"), "it begins as the first one did");
    d.undo().unwrap();
    join(&mut d, first, Keep::First);
    assert_eq!(pages(&d), of(&[("A", false), ("C", false)]));
    assert!(body(&d).starts_with("<p><r><t>one</t></r></p><p><pPr><sectPr>"), "{}", body(&d));
}

/// A section without headers shows those of the one before it, also when that one goes.
#[test]
fn headers_that_others_follow_do_not_get_lost() {
    let a = header("default", "h1");
    let text = last("one", &format!("{a}{SIZE}")) + &last("two", WIDE) + &p("three") + &sect(SIZE);
    let open = || open_with(&text, &[("h1", &p("A"))]);
    let mut d = open();
    let first = block(&d, 0);
    join(&mut d, first, Keep::Second);
    assert_eq!(pages(&d), of(&[("A", true), ("-", false)]));

    // The third section went on with a header that the second one had.
    let mut d = three();
    let last = end(&d);
    d.edit(None, |e| e.link_margin(last, false, Which::Default).map(|()| None)).unwrap();
    assert_eq!(pages(&d), of(&[("A", false), ("B", true), ("-", false)]));
    let first = block(&d, 0);
    join(&mut d, first, Keep::First);
    assert_eq!(pages(&d), of(&[("A", false), ("B", false)]));
}

#[test]
fn an_empty_paragraph_goes_with_the_break_that_it_was_there_for() {
    let mut d = open(&(p("one") + &last("", SIZE) + &p("two") + &sect(WIDE)));
    let id = block(&d, 1);
    join(&mut d, id, Keep::Second);
    assert_eq!(body(&d), plain(&(p("one") + &p("two") + &sect(WIDE))));

    // Between two tables it keeps them apart.
    let table =
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"3000\"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>";
    let mut d = open(&(table.to_string() + &last("", SIZE) + table + "<w:p/>" + &sect(SIZE)));
    let id = block(&d, 1);
    join(&mut d, id, Keep::Second);
    assert_eq!(d.snapshot().body().blocks.len(), 5);
}

/// One that is there for a line, or that the user put there, is more than a place for the break.
#[test]
fn an_empty_paragraph_that_was_there_before_the_break_stays() {
    let text = p("one") + "<w:p/>" + &p("three") + &sect(SIZE);
    let mut d = open(&text);
    split(&mut d, (2, 0), Start::Continuous);
    let id = block(&d, 2);
    assert!(d.snapshot().para(id).is_some_and(|p| p.is_empty() && p.props.has("sectPr")), "{}", body(&d));
    join(&mut d, id, Keep::Second);
    assert_eq!(body(&d), plain(&text));

    let line = "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"auto\"/></w:pBdr><w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr></w:pPr></w:p>";
    let mut d = open(&(line.to_string() + &p("two") + &sect(SIZE)));
    let id = block(&d, 0);
    join(&mut d, id, Keep::Second);
    assert!(body(&d).contains("<pBdr>") && !body(&d).contains("</sectPr></pPr>"), "{}", body(&d));
}

// --- Text that goes with the end of its section --------------------------------------------------------

fn delete(d: &mut Document, from: (usize, usize), to: (usize, usize)) {
    let at = |d: &Document, (n, at): (usize, usize)| Pos { para: d.snapshot().body().paras()[n].id, at };
    let (a, z) = (at(d, from), at(d, to));
    d.edit(None, |e| e.delete(a, z).map(|_| None)).unwrap();
    assert!(d.is_current());
}

#[test]
fn text_that_loses_the_end_of_its_section_joins_the_next() {
    // Of the first section something is left: how it began, and its header, which the second one shows.
    let a = header("default", "h1");
    let text = last("one", &format!("{a}<w:type w:val=\"oddPage\"/>{SIZE}"))
        + &p("two")
        + &sect(&format!("<w:type w:val=\"continuous\"/>{WIDE}"));
    let mut d = open_with(&text, &[("h1", &p("A"))]);
    delete(&mut d, (0, 1), (1, 1));
    assert!(body(&d).starts_with(&plain(&p("owo"))), "{}", body(&d));
    assert_eq!(pages(&d), of(&[("A", true)]));
    assert!(body(&d).contains("oddPage") && !body(&d).contains("continuous"));
}

#[test]
fn a_section_that_goes_whole_leaves_the_next_one_as_it_was() {
    let a = header("default", "h1");
    let text = last("one", &format!("{a}{SIZE}"))
        + &p("two")
        + &last("too", &format!("<w:type w:val=\"continuous\"/>{WIDE}"))
        + &p("three")
        + &sect(&format!("<w:type w:val=\"evenPage\"/>{SIZE}<w:titlePg/>"));
    let mut d = open_with(&text, &[("h1", &p("A"))]);
    delete(&mut d, (1, 0), (3, 0));
    assert_eq!(pages(&d), of(&[("A", false), ("-", false)]));
    let tail = body(&d)[body(&d).find("three").unwrap()..].to_string();
    assert!(tail.contains("evenPage") && tail.contains("titlePg"), "{tail}");
}

// --- Text that brings the end of a section along ----------------------------------------------------------

/// Copies some paragraphs, from the start of one to the start of another, and pastes them somewhere.
fn paste(d: &mut Document, (a, z): (usize, usize), (n, at): (usize, usize)) {
    let id = |d: &Document, n: usize| d.snapshot().body().paras()[n].id;
    let from = Selection { anchor: Pos { para: id(d, a), at: 0 }, head: Pos { para: id(d, z), at: 0 } };
    let clip = d.copy(from).unwrap();
    let to = Pos { para: id(d, n), at };
    d.edit(None, |e| e.paste(to, &clip).map(|_| None)).unwrap();
    assert!(d.is_current());
}

/// The text of the sections with their paper, and how they begin.
fn shape(d: &Document) -> Vec<String> {
    let told = |text: &mut Vec<String>, setup: &str| {
        let wide = if setup.contains("landscape") { "L" } else { "" };
        let next = if setup.contains("continuous") { "c" } else { "" };
        format!("{}:{wide}{next}", std::mem::take(text).join("/"))
    };
    let (mut out, mut text) = (Vec::new(), Vec::new());
    for b in &d.snapshot().body().blocks {
        match b {
            Block::Para(p) => {
                text.push(p.plain());
                out.extend(p.props.get("sectPr").map(|s| told(&mut text, s)));
            }
            Block::Group(_) => text.push("[table]".into()),
            _ => {}
        }
    }
    let xml = body(d);
    out.push(told(&mut text, &xml[xml.rfind("<sectPr").unwrap()..]));
    out
}

#[test]
fn pasted_pages_change_none_around_them() {
    let text = p("one") + &last("two", SIZE) + &p("three") + &last("four", WIDE) + &p("five") + &p("six") + &sect(SIZE);
    // A whole section, before a paragraph, in the middle of one, where a section begins, and at the very end.
    for (at, want) in [
        ((5, 0), ["one/two:", "three/four:L", "five:", "three/four:L", "six:"].as_slice()),
        ((5, 1), &["one/two:", "three/four:L", "five/s:", "three/four:L", "ix:"]),
        ((4, 0), &["one/two:", "three/four:L", "three/four:L", "five/six:"]),
        ((0, 0), &["three/four:L", "one/two:", "three/four:L", "five/six:"]),
        ((5, 3), &["one/two:", "three/four:L", "five/six:", "three/four:L", ":"]),
    ] {
        let mut d = open(&text);
        paste(&mut d, (2, 4), at);
        assert_eq!(shape(&d), want, "{at:?}");
    }
    // Text with a break in the middle: what follows the break joins the text there.
    let mut d = open(&text);
    let id = |d: &Document, n: usize| d.snapshot().body().paras()[n].id;
    let from = Selection { anchor: Pos { para: id(&d, 1), at: 1 }, head: Pos { para: id(&d, 2), at: 2 } };
    let (clip, to) = (d.copy(from).unwrap(), Pos { para: id(&d, 5), at: 0 });
    d.edit(None, |e| e.paste(to, &clip).map(|_| None)).unwrap();
    assert_eq!(shape(&d), ["one/two:", "three/four:L", "five:", "wo:", "thsix:"]);
}

#[test]
fn pasted_headers_stay_on_the_pages_that_they_came_with() {
    let (a, b) = (header("default", "h1"), header("default", "h2"));
    let text = last("one", &format!("{a}{SIZE}"))
        + &last("two", &format!("{b}{WIDE}"))
        + &last("three", SIZE)
        + &p("four")
        + &sect(SIZE);
    let mut d = open_with(
        &text.replacen(&last("three", SIZE), &last("three", &format!("{a}{SIZE}")), 1),
        &[("h1", &p("A")), ("h2", &p("B"))],
    );
    paste(&mut d, (1, 2), (3, 2));
    let shown: Vec<_> = pages(&d).into_iter().map(|x| x.0).collect();
    assert_eq!(shown, ["A", "B", "A", "-", "B", "A"]);
    // Pages without a header get none from the pasted ones before them.
    let mut d = open_with(
        &(p("one") + &last("two", SIZE) + &last("three", &format!("{b}{WIDE}")) + &p("four") + &sect(SIZE)),
        &[("h2", &p("B"))],
    );
    paste(&mut d, (2, 3), (1, 0));
    let shown: Vec<_> = pages(&d).into_iter().map(|x| x.0).collect();
    assert_eq!(shown, ["-", "B", "", "B", "-"]);
}

#[test]
fn no_section_ends_in_a_cell() {
    let table = "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"3000\"/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
    let mut d = open(&(last("one", WIDE) + table + &p("two") + &sect(SIZE)));
    paste(&mut d, (0, 1), (1, 0));
    assert_eq!(shape(&d), ["one:L", "[table]/two:"]);
    assert_eq!(body(&d).matches("one").count(), 2);
}

// --- Headers of their own ---------------------------------------------------------------------------------

#[test]
fn a_header_of_its_own_begins_as_a_copy() {
    let picture = "<w:p w14:paraId=\"11111111\"><w:r><w:t>Logo</w:t></w:r><w:hyperlink r:id=\"rId1\"><w:r><w:t>site</w:t></w:r></w:hyperlink></w:p>";
    let a = header("default", "h1");
    let text = last("one", &format!("{a}{SIZE}")) + &p("two") + &sect(SIZE);
    let d = open_with(&text, &[("h1", picture)]);
    let mut p = Package::read(&d.save().unwrap()).unwrap();
    assert_eq!(p.add_rel("word/header1.xml", "hyperlink", "https://example.com/", true).unwrap(), "rId1");
    let mut d = Document::open(&p.write().unwrap()).unwrap();

    let id = end(&d);
    let mut made = NodeId::NONE;
    d.edit(None, |e| {
        made = e.own_margin(id, false, Which::Default, Some("word/header1.xml"))?;
        Ok(None)
    })
    .unwrap();
    assert_eq!(pages(&d), of(&[("Logosite", false), ("Logosite", false)]));
    let (one, two) = (part(&d, "word/header1.xml"), part(&d, "word/header2.xml"));
    assert!(two.contains("<w:hyperlink r:id=\"rId1\">") && two.contains("Logo"), "{two}");
    assert!(one.contains("11111111") && !two.contains("11111111"), "no paragraph has the name of another");
    assert!(part(&d, "word/_rels/header2.xml.rels").contains("https://example.com/"));

    // From now on each has its own text.
    d.edit(None, |e| e.insert_text(Pos { para: made, at: 0 }, "My ", None).map(|_| None)).unwrap();
    assert_eq!(pages(&d), of(&[("Logosite", false), ("My Logosite", false)]));
    assert!(d.is_current());
    let again = Document::open(&d.save().unwrap()).unwrap();
    assert_eq!(pages(&again), pages(&d));

    // And it follows the section before again.
    d.edit(None, |e| e.link_margin(id, false, Which::Default).map(|()| None)).unwrap();
    assert_eq!(pages(&d), of(&[("Logosite", false), ("-", false)]));
    d.undo().unwrap();
    assert_eq!(pages(&d), of(&[("Logosite", false), ("My Logosite", false)]));
}

#[test]
fn a_header_of_its_own_where_there_was_none_is_empty() {
    let mut d = open(&(last("one", SIZE) + &p("two") + &sect(SIZE)));
    let id = end(&d);
    d.edit(None, |e| e.own_margin(id, false, Which::First, None).map(|_| None)).unwrap();
    assert_eq!(pages(&d), of(&[("-", false), ("", false)]));
    assert!(body(&d).contains("<headerReference type=\"first\""));
}

// --- Columns, lines around pages, and how a section begins ---------------------------------------------------

#[test]
fn columns_are_written_as_word_does() {
    let start = format!("{SIZE}<w:cols w:space=\"720\"/><w:docGrid w:linePitch=\"360\"/>");
    let mut d = open(&(p("one") + &sect(&start)));
    let id = end(&d);
    let cols = |d: &Document| {
        let b = body(d);
        let from = b.find("<cols").unwrap();
        b[from..b.find("<docGrid").unwrap()].to_string()
    };
    change(&mut d, id, &[PageChange::Columns(Columns::even(3, 35.4))]);
    assert_eq!(cols(&d), "<cols space=\"708\" num=\"3\"/>");
    change(&mut d, id, &[PageChange::Columns(Columns { rule: true, ..Columns::each(&[(150.0, 36.0), (290.0, 0.0)]) })]);
    assert_eq!(
        cols(&d),
        "<cols space=\"720\" num=\"2\" sep=\"1\" equalWidth=\"0\"><col w=\"3000\" space=\"720\"/><col w=\"5800\"/></cols>"
    );
    change(&mut d, id, &[PageChange::Columns(Columns::even(1, 36.0))]);
    assert_eq!(cols(&d), "<cols space=\"720\"/>");
}

/// What was made for one paper keeps its share of the room on another one.
#[test]
fn columns_of_their_own_widths_fit_other_pages() {
    let mut d = open(&(last("one", WIDE) + &p("two") + &sect(SIZE)));
    let (a, z) = (block(&d, 0), end(&d));
    // The room on the wide pages is 13958 twentieths, and 9026 on the others.
    let c = [PageChange::Columns(Columns::each(&[(200.0, 36.0), (461.9, 0.0)]).made_for(697.9))];
    change(&mut d, a, &c);
    change(&mut d, z, &c);
    let widths: Vec<f32> =
        body(&d).split("<col w=\"").skip(1).map(|c| c.split('"').next().unwrap().parse().unwrap()).collect();
    assert_eq!(widths[..2], [4000.0, 9238.0]);
    assert!((widths[2] - 4000.0 * 9026.0 / 13958.0).abs() < 2.0, "{widths:?}");
}

#[test]
fn no_margin_leaves_columns_that_nothing_fits_in() {
    let mut d = open(&(p("one") + &sect(&format!("{SIZE}<w:cols w:num=\"5\" w:space=\"720\"/>"))));
    let id = end(&d);
    let wide = Edges { top: 72.0, bottom: 72.0, left: 200.0, right: 200.0 };
    let err = d.edit(None, |e| e.change_page(id, &[PageChange::Margins(wide)]).map(|()| None));
    assert!(err.is_err_and(|e| e.to_string().contains("too narrow")));
    // What was that narrow before can still be changed in other ways.
    let mut d = open(&(p("one") + &sect(&format!("{SIZE}<w:cols w:num=\"9\" w:space=\"720\"/>"))));
    let id = end(&d);
    change(&mut d, id, &[PageChange::HeaderFrom(20.0)]);
}

#[test]
fn columns_go_on_filling_the_page_when_the_gutter_moves() {
    let gutter = format!(
        "{SIZE}<w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"1200\"/>"
    );
    let own =
        "<w:cols w:num=\"2\" w:equalWidth=\"0\"><w:col w:w=\"2000\" w:space=\"720\"/><w:col w:w=\"5106\"/></w:cols>";
    let mut d = open(&(last("one", &format!("{gutter}{own}")) + &p("two") + &sect(&format!("{gutter}{own}"))));
    let sum = |d: &Document| -> Vec<i32> {
        let n =
            |c: &str, a: &str| c.split(a).nth(1).map_or(0, |v| v.split('"').next().unwrap().parse::<i32>().unwrap());
        let all: Vec<i32> = body(d)
            .split("<col ")
            .skip(1)
            .map(|c| n(c, "w=\"") + n(c.split("/>").next().unwrap(), "space=\""))
            .collect();
        all.chunks(2).map(|c| c.iter().sum()).collect()
    };
    assert_eq!(sum(&d), [7826, 7826]);
    let ids = [block(&d, 0), end(&d)];
    d.edit(None, |e| ids.iter().try_for_each(|id| e.change_page(*id, &[PageChange::GutterAtTop(true)])).map(|()| None))
        .unwrap();
    assert!(sum(&d).iter().all(|s| (s - 9026).abs() < 3), "{:?}", sum(&d));
}

#[test]
fn a_section_begins_as_it_is_told_to() {
    let mut d = open(&(p("one") + &sect(SIZE)));
    let id = end(&d);
    change(&mut d, id, &[PageChange::Start(Start::Continuous), PageChange::Align(VAlign::Center)]);
    assert_eq!(
        body(&d),
        plain(&(p("one") + &sect(&format!("<w:type w:val=\"continuous\"/>{SIZE}<w:vAlign w:val=\"center\"/>"))))
    );
    change(&mut d, id, &[PageChange::Start(Start::NextPage), PageChange::Align(VAlign::Top)]);
    // The usual way needs no words.
    assert_eq!(body(&d), plain(&(p("one") + &sect(SIZE))));
}

fn usual() -> Line {
    Line { style: LineStyle::Single, width: 0.5, color: None }
}

#[test]
fn lines_go_around_the_pages() {
    let mut d = open(&(p("one") + &sect(&format!("{SIZE}<w:cols w:space=\"720\"/>"))));
    let id = end(&d);
    let line = Line { style: LineStyle::Double, width: 0.75, color: None };
    let all = Borders { line, keep: false, sides: [true; 4], space: None, from_text: false, pages: BorderPages::All };
    change(&mut d, id, &[PageChange::Borders(Some(all.clone()))]);
    let side = |n: &str| format!("<{n} color=\"auto\" val=\"double\" sz=\"6\" space=\"24\"/>");
    let sides = ["top", "left", "bottom", "right"].map(side).concat();
    assert!(body(&d).contains(&format!("<pgBorders offsetFrom=\"page\">{sides}</pgBorders><cols")), "{}", body(&d));

    // Only above and below, on the first page, and measured from the text. The lines stay as they are.
    let some = Borders {
        line: usual(),
        keep: true,
        sides: [true, false, true, false],
        space: Some(4.0),
        from_text: true,
        pages: BorderPages::First,
    };
    change(&mut d, id, &[PageChange::Borders(Some(some))]);
    let sides = [side("top"), side("bottom")].concat().replace("24", "4");
    assert!(body(&d).contains(&format!("<pgBorders display=\"firstPage\">{sides}</pgBorders>")), "{}", body(&d));
    change(&mut d, id, &[PageChange::Borders(None)]);
    assert!(!body(&d).contains("pgBorders"));
}

/// What was not asked for stays: here only the pages that have lines change.
#[test]
fn lines_keep_a_distance_of_their_own() {
    let line =
        |n: &str, space: u8| format!("<w:{n} w:val=\"single\" w:sz=\"4\" w:space=\"{space}\" w:color=\"auto\"/>");
    let borders = format!("<w:pgBorders>{}{}</w:pgBorders>", line("top", 1), line("left", 4));
    let mut d = open(&(p("one") + &sect(&(SIZE.to_string() + &borders))));
    let id = end(&d);
    let sides = [true, true, true, false];
    let new = Borders { line: usual(), keep: true, sides, space: None, from_text: true, pages: BorderPages::First };
    change(&mut d, id, &[PageChange::Borders(Some(new))]);
    // The new one below is like the first one that there is.
    let all = plain(&format!("<w:pgBorders w:display=\"firstPage\">{}{}", line("top", 1), line("left", 4)));
    assert!(
        body(&d).contains(&all) && body(&d).contains("<bottom val=\"single\" sz=\"4\" space=\"1\""),
        "{}",
        body(&d)
    );
}

/// Where there are none yet, all sides get the line that was chosen, though the ones that are there stay.
#[test]
fn a_section_without_lines_gets_the_ones_that_were_seen() {
    let mut d = open(&(p("one") + &sect(SIZE)));
    let id = end(&d);
    let seen = Line { style: LineStyle::Double, width: 3.0, color: None };
    let new = Borders {
        line: seen,
        keep: true,
        sides: [true, false, false, false],
        pages: BorderPages::All,
        space: None,
        from_text: false,
    };
    change(&mut d, id, &[PageChange::Borders(Some(new))]);
    assert!(body(&d).contains("<top color=\"auto\" val=\"double\" sz=\"24\" space=\"24\"/>"), "{}", body(&d));
}

/// Kinds of lines that Write has no name for stay as they are when only their place changes.
#[test]
fn lines_without_a_name_here_stay() {
    let line = |n: &str| format!("<w:{n} w:val=\"thickThinSmallGap\" w:sz=\"24\" w:space=\"24\" w:color=\"FF0000\"/>");
    let borders = format!("<w:pgBorders w:offsetFrom=\"page\">{}{}</w:pgBorders>", line("top"), line("bottom"));
    let mut d = open(&(p("one") + &sect(&(SIZE.to_string() + &borders))));
    let id = end(&d);
    let frame = Borders {
        line: usual(),
        keep: true,
        sides: [true, false, true, false],
        space: Some(10.0),
        from_text: false,
        pages: BorderPages::All,
    };
    change(&mut d, id, &[PageChange::Borders(Some(frame))]);
    assert_eq!(
        body(&d),
        plain(&(p("one") + &sect(&(SIZE.to_string() + &borders.replace("w:space=\"24\"", "w:space=\"10\"")))))
    );
}
