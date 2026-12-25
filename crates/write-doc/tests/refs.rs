//! What fields show that are about other places. The expected values are those that Word printed or kept.
mod util;
use std::collections::HashMap;
use util::{add, ns, p, styled, t};
use write_doc::{
    Document, Pos,
    format::Formats,
    refs::{PageAt, Refs},
};

const STYLES: &str = "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Judul1\"><w:name w:val=\"heading 1\"/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Judul2\"><w:name w:val=\"heading 2\"/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"T\"><w:name w:val=\"Term\"/><w:aliases w:val=\"Word,Entry\"/></w:style>";

/// A document with one list for each list of levels, each level written as `format text`, or `format! text` for
/// one with all its numbers in figures. The notes are the paragraphs of footnotes 1, 2 and so on.
fn open(lists: &[&[&str]], body: &str, notes: &[&str]) -> Document {
    let (mut p, ns) = (util::files(body), ns());
    p.set("word/styles.xml", format!("<w:styles{ns}>{STYLES}</w:styles>").into_bytes());
    let level = |(l, level): (usize, &&str)| {
        let (format, text) = level.split_once(' ').unwrap();
        let legal = if format.ends_with('!') { "<w:isLgl/>" } else { "" };
        let format = format.trim_end_matches('!');
        format!(
            "<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>{legal}<w:lvlText w:val=\"{text}\"/></w:lvl>"
        )
    };
    let list = |(n, levels): (usize, &&[&str])| {
        let levels: String = levels.iter().enumerate().map(level).collect();
        format!("<w:abstractNum w:abstractNumId=\"{n}\">{levels}</w:abstractNum>")
    };
    let mut numbering: String = lists.iter().enumerate().map(list).collect();
    for n in 0..lists.len() {
        numbering += &format!("<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{n}\"/></w:num>", n + 1);
    }
    add(&mut p, "numbering", format!("<w:numbering{ns}>{numbering}</w:numbering>"));
    if !notes.is_empty() {
        let note = |(n, xml): (usize, &&str)| format!("<w:footnote w:id=\"{}\">{xml}</w:footnote>", n + 1);
        let notes: String = notes.iter().enumerate().map(note).collect();
        add(&mut p, "footnotes", format!("<w:footnotes{ns}>{notes}</w:footnotes>"));
    }
    util::read(p)
}

/// A paragraph in list `num`, with a bookmark around its text.
fn item(num: usize, level: usize, name: &str) -> String {
    format!(
        "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{num}\"/></w:numPr></w:pPr>{}</w:p>",
        mark(name, &t(name))
    )
}

fn mark(name: &str, content: &str) -> String {
    let id = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b.into())) % 10000;
    format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{name}\"/>{content}<w:bookmarkEnd w:id=\"{id}\"/>")
}

fn field(code: &str) -> String {
    util::field(code, "?")
}

/// What each field shows. `-` for one that keeps what it has.
fn shown_on(d: &Document, page: &dyn Fn(Pos) -> Option<PageAt>) -> Vec<String> {
    let formats = Formats::new(d.snapshot());
    let refs = Refs::new(d.snapshot(), &formats, page);
    (0..refs.fields().len()).map(|n| refs.text(n).unwrap_or("-".into())).collect()
}

fn shown(d: &Document) -> Vec<String> {
    shown_on(d, &|_| None)
}

/// The numbers that a series of codes shows, one after another.
fn counted(codes: &str) -> String {
    let body: String = codes
        .split(',')
        .map(|c| match c.trim() {
            "#1" => styled("Judul1", &t("One")),
            "#2" => styled("Judul2", &t("Two")),
            c => p(&field(&format!("SEQ {c}"))),
        })
        .collect();
    shown(&open(&[], &body, &[])).join(" ")
}

/// Q1 to Q9 of the probe `word-seq` of docx.js.
#[test]
fn captions_are_counted_by_their_names() {
    assert_eq!(counted("Figure, Table, Figure, Table, Figure"), "1 1 2 2 3");
    assert_eq!(counted("R, R \\r 5, R, R \\c, R \\n, R \\r 0, R"), "1 5 6 6 7 0 1");
    assert_eq!(counted("Fresh \\c, Fresh, Fresh \\c"), "0 1 1");
    // A hidden one counts too. It shows when it has a format.
    assert_eq!(counted("H \\h, H, H \\h \\* ARABIC, H \\h \\* MERGEFORMAT, H"), " 2 3  5");
    assert_eq!(counted("Cap, cap, Cap, CAP"), "1 2 3 4");
    assert_eq!(counted("F \\r 27 \\* ALPHABETIC, F \\* roman, F \\# 000"), "AA xxviii 029");
    // Each switch counts for its own field only.
    let chapters = "#1, Sec \\s 1, Sec \\s 1, Sub \\s 2, #2, Sec \\s 1, Sub \\s 2, Sub \\s 2, #1, Sec \\s 1, Sub \\s 2, Sec, Sub, #2, Sub \\s 2, Sec \\s 1";
    assert_eq!(counted(chapters), "1 2 1 3 1 2 1 1 2 2 1 3");
    assert_eq!(counted("\"Quo\", Quo"), "1 2");
}

/// Q9c to Q10 of the same.
#[test]
fn a_caption_number_can_be_told_elsewhere() {
    let body = p(&field("SEQ Bm"))
        + &p(&field("SEQ Bm target"))
        + &p(&field("SEQ Bm"))
        + &p(&mark("target", &field("SEQ Bm")))
        + &p(&field("SEQ Bm"))
        + &p(&field("SEQ Bm target"))
        + &p(&field("SEQ Smp"))
        + &p("<w:fldSimple w:instr=\"SEQ Smp\"/>")
        + &p("<w:fldSimple w:instr=\"SEQ Smp\"><w:r><w:t>?</w:t></w:r></w:fldSimple>");
    assert_eq!(shown(&open(&[], &body, &[])).join(" "), "1 3 2 3 4 3 1 2 3");
}

/// Word 365 kept these for the same lists.
#[test]
fn numbers_of_paragraphs_are_told_in_three_ways() {
    let law: &[&str] = &["decimal %1.", "decimalZero %1.%2", "lowerLetter (%3)", "lowerRoman (%4)"];
    let article: &[&str] = &["upperRoman Article %1", "decimalZero! Section %1.%2", "lowerLetter (%3)"];
    let plain: &[&str] = &["decimal %1.", "lowerLetter %2.", "lowerRoman %3."];
    let apart: &[&str] = &["upperRoman Article %1", "decimal %2.", "lowerLetter (%3)"];
    let step: &[&str] = &["decimal Step %1:", "lowerLetter %2."];
    let brace: &[&str] = &["decimal %1)", "lowerLetter %2)", "lowerRoman %3)"];
    let signs: &[&str] = &["bullet *"];
    let skips: &[&str] = &["upperRoman %1.", "decimal %1.%2", "lowerLetter (%3)"];
    // The items of a list, the last of which the text tells about in another part of the document.
    let is = |levels: &[&str], items: &[usize], want: [&str; 5]| {
        let all: String = items.iter().enumerate().map(|(i, l)| item(1, *l, &format!("n{i}"))).collect();
        let last = format!("REF n{}", items.len() - 1);
        let ways = ["\\n", "\\w", "\\r", "\\w \\t", "\\w \\d -"];
        // A new item on the first level has nothing in common with it.
        let refs: String = ways.iter().map(|w| p(&field(&format!("{last} {w}")))).collect();
        let d = open(&[levels], &(all + &item(1, 0, "end") + &refs), &[]);
        assert_eq!(shown(&d), want, "{items:?} of {levels:?}");
    };
    is(law, &[0, 1, 2], ["(a)", "1.01(a)", "1.01(a)", "1.01(a)", "1.01-(a)"]);
    is(law, &[0, 1, 1, 2, 3, 3], ["(ii)", "1.02(a)(ii)", "1.02(a)(ii)", "1.02(a)(ii)", "1.02-(a)-(ii)"]);
    is(article, &[0, 1, 2], ["(a)", "Section 1.01(a)", "Section 1.01(a)", "1.01(a)", "Section 1.01-(a)"]);
    is(plain, &[0, 1, 2], ["i", "1.a.i", "1.a.i", "1.a.i", "1.-a.-i"]);
    is(apart, &[0, 1, 2], ["(a)", "Article I1(a)", "Article I1(a)", "I1(a)", "Article I-1-(a)"]);
    is(step, &[0, 1], ["a", "Step 1:a", "Step 1:a", "1:a", "Step 1:-a"]);
    is(brace, &[0, 1, 2], ["i)", "1)a)i)", "1)a)i)", "1)a)i)", "1)-a)-i)"]);
    is(signs, &[0], ["*", "*", "*", "0", "*"]);
    // Under a level that was left out, what is there is told.
    is(skips, &[0, 0, 2], ["(a)", "II(a)", "II(a)", "II(a)", "II-(a)"]);
}

#[test]
fn a_number_is_told_as_far_as_it_differs_from_that_of_the_text_around() {
    let law: &[&str] = &["decimal %1.", "decimalZero %1.%2", "lowerLetter (%3)", "lowerRoman (%4)"];
    // 2.01(a)(i) and (ii), and 2.01(b), then 2.02.
    let list = [0, 0, 1, 2, 3, 3, 2, 1];
    let told_at = |place: usize, of: usize| {
        let mut body: Vec<String> = list.iter().enumerate().map(|(i, l)| item(1, *l, &format!("n{i}"))).collect();
        body.insert(place, p(&field(&format!("REF n{of} \\r"))));
        shown(&open(&[law], &body.concat(), &[])).remove(0)
    };
    // Text without a number goes with the paragraph above it.
    assert_eq!(told_at(5, 5), "(ii)");
    assert_eq!(told_at(7, 5), "(a)(ii)");
    assert_eq!(told_at(8, 5), "2.01(a)(ii)");
    assert_eq!(told_at(1, 4), "2.01(a)(i)");
    assert_eq!(told_at(5, 6), "(b)");
    // Those that say all of it by themselves stay whole.
    assert_eq!(told_at(5, 2), "2.01");
}

#[test]
fn a_reference_shows_the_text_or_where_it_is() {
    let body = p(&(field("REF One \\p") + &field("REF one")))
        + &item(1, 0, "one")
        + &p(&mark("two", &(t("Figure ") + &field("SEQ Figure") + "<w:r><w:noBreakHyphen/></w:r>" + &t(" b"))))
        + &p(&(field("REF one \\p") + &field("REF one \\r \\p") + &field("REF two \\* Upper") + &field("REF gone")))
        + &p(&(field("REF one \\w \\p") + &field("REF plain \\r") + &mark("plain", &t("x"))));
    let d = open(&[&["decimal %1."]], &body, &[]);
    let want = ["below", "one", "1", "above", "1 above", "FIGURE 1- B", "-", "1 above", "0"];
    assert_eq!(shown(&d), want);
}

#[test]
fn a_reference_that_is_about_itself_ends() {
    let body = p(&mark("a", &(t("x") + &field("REF b")))) + &p(&mark("b", &(t("y") + &field("REF a"))));
    assert_eq!(shown(&open(&[], &body, &[])).len(), 2);
}

#[test]
fn text_is_found_by_its_style() {
    let law: &[&str] = &["decimal Chapter %1."];
    let numbered = |t: &str| item(1, 0, t).replace("<w:pPr>", "<w:pPr><w:pStyle w:val=\"Judul1\"/>");
    let body = p(&field("STYLEREF 1"))
        + &numbered("One")
        + &p(&(field("STYLEREF \"heading 1\"") + &field("STYLEREF 1 \\s") + &field("STYLEREF 1 \\n")))
        + &styled("T", &t("A\u{a0}b "))
        + &p(&(field("STYLEREF word") + &field("STYLEREF Term") + &field("STYLEREF \"Heading 2\"")))
        + &numbered("Two")
        + &p(&(field("STYLEREF 1") + &field("STYLEREF 1 \\w \\p")));
    // Above it if there is any, and else below. A style that nothing has leaves what was there. Word leaves out the
    // space at the end.
    let want = ["One", "One", "1", "Chapter 1", "A b", "A b", "-", "Two", "Chapter 2 above"];
    assert_eq!(shown(&open(&[law], &body, &[])), want);
}

/// PF1 to PF8 of the probe `word-page-fields` of docx.js.
#[test]
fn pages_are_told_by_their_numbers() {
    let mut body = String::new();
    let mut on = Vec::new();
    let mut add = |page: usize, content: String| {
        body += &p(&content);
        on.push(page);
    };
    let codes = |all: &[&str]| all.iter().map(|c| field(c)).collect::<String>();
    add(0, codes(&["PAGEREF iv \\p", "PAGEREF iv \\p \\* Upper", "PAGEREF iv \\p \\* Arabic", "PAGEREF ch \\p"]));
    add(0, codes(&["PAGEREF iv \\* Arabic", "PAGEREF iv \\* ALPHABETIC", "PAGEREF iv", "PAGEREF ch"]));
    add(0, codes(&["PAGEREF ch \\* roman", "PAGEREF ch \\* Arabic", "PAGEREF ch \\# 00", "PAGEREF gone"]));
    add(1, mark("iv", &t("x")) + &codes(&["PAGEREF iv \\p", "PAGEREF later \\p", "PAGEREF note \\p"]));
    add(1, mark("later", &t("x")) + "<w:r><w:footnoteReference w:id=\"1\"/></w:r>");
    add(2, mark("ch", &t("x")));
    on.push(1);
    let note = p(&(mark("note", &t("x")) + &field("PAGEREF iv \\p") + &field("REF later \\p") + &field("REF ch \\p")));
    let d = open(&[], &body, &[&note]);
    let pages = [(1, "decimal", ""), (4, "lowerRoman", ""), (2, "decimal", "1-")];
    let page: HashMap<_, _> =
        d.snapshot().stories.iter().flat_map(|s| s.paras()).map(|p| p.id).zip(on.iter().copied()).collect();
    let at = |pos: Pos| {
        let n = *page.get(&pos.para)?;
        let (number, format, chapter) = pages[n];
        Some(PageAt { page: n, number, format: format.into(), chapter: chapter.into() })
    };
    let want = [
        ["on page iv", "ON PAGE IV", "4", "on page 1-2"].as_slice(),
        &["4", "D", "iv", "1-2"],
        &["ii", "2", "02", "-"],
        // On the same page the text tells where it is, unless one of them is in a note.
        &["above", "below", "on page iv"],
        &["on page iv", "above", "below"],
    ];
    assert_eq!(shown_on(&d, &at), want.concat());
}

#[test]
fn notes_and_headers_are_not_part_of_the_text() {
    let law: &[&str] = &["decimal %1.", "decimalZero %1.%2", "lowerLetter (%3)"];
    let note = "<w:r><w:footnoteReference w:id=\"1\"/></w:r>";
    let body = item(1, 0, "a") + &item(1, 1, "b") + &item(1, 2, "c") + &p(note) + &item(1, 0, "d");
    let codes =
        field("REF c \\r") + &field("REF c") + &field("STYLEREF Term") + &field("SEQ Figure") + &field("REF own");
    let foot = p(&(mark("own", &t("here")) + &codes));
    // What is told in a note is told as in the text that refers to it.
    let d = open(&[law], &(styled("T", &t("Term")) + &body), &[&foot]);
    assert_eq!(shown(&d), ["(a)", "c", "Term", "-", "here"]);
}
