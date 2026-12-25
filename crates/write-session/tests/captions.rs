//! Captions of pictures and tables.
mod util;
use util::*;
use write_doc::{Caption, CaptionNumbers, Chapter, Contents, ParaChange, format::Align, package::Package};
use write_session::{AutoCaption, Captioned, Error, Motion, NewPicture, Session};

fn caption(label: &str, text: &str) -> Caption {
    Caption { label: label.into(), text: text.into(), ..Default::default() }
}

fn text(s: &Session) -> Vec<String> {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

fn picture() -> NewPicture {
    NewPicture::of(png_bytes(60, 40)).unwrap()
}

fn part(s: &Session, name: &str) -> String {
    let file = Package::read(&s.draft().save().unwrap()).unwrap();
    String::from_utf8(file.get(name).unwrap().to_vec()).unwrap()
}

/// The file without where runs begin and end.
fn joined(xml: &str) -> String {
    xml.replace("</r><r>", "")
}

/// A field as the file has it.
fn field(code: &str, result: &str) -> String {
    format!(
        "<r><fldChar fldCharType=\"begin\"/></r><r><instrText> {code} </instrText></r>\
         <r><fldChar fldCharType=\"separate\"/></r><r><rPr><noProof/></rPr><t>{result}</t></r>\
         <r><fldChar fldCharType=\"end\"/></r>"
    )
}

#[test]
fn a_picture_gets_a_caption_below_it() {
    let mut s = open(&(p("before") + "<w:p/>" + &p("after")));
    s.go(Motion::ParaDown, false);
    s.insert_pictures(&[picture()]).unwrap();
    s.format_paras(&[ParaChange::Align(Align::Center)]).unwrap();
    assert_eq!(s.captioned(), Some(Captioned::Picture));
    let steps = s.can_undo();
    s.insert_caption(&caption("Figure", "A map"), false).unwrap();
    assert!(steps);
    assert_eq!(text(&s), ["before", "", "Figure 1 A map", "after"]);
    let xml = saved(&s);
    // It stays with the picture, and stands below its middle.
    let (first, rest) = xml.split_once("<drawing>").unwrap();
    assert!(first.ends_with("<p><pPr><keepNext/><jc val=\"center\"/></pPr><r>"), "{first}");
    let wanted = "<p><pPr><pStyle val=\"Caption\"/><jc val=\"center\"/></pPr><r><t>Figure </t></r>".to_string()
        + &field("SEQ Figure \\* ARABIC", "1")
        + "<r><t> A map</t></r></p><p><r><t>after</t></r></p>";
    assert!(joined(rest).contains(&joined(&wanted)), "{rest}");
    assert!(part(&s, "word/styles.xml").contains("w:styleId=\"Caption\""));
    // The caret is where one can go on writing.
    s.input("!").unwrap();
    assert_eq!(text(&s)[2], "Figure 1 A map!");
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(text(&s), ["before", "", "after"]);
    assert!(!saved(&s).contains("keepNext"));
}

#[test]
fn a_table_gets_one_above_and_those_after_it_count_on() {
    let mut s = open(&(table_of("a1 | b1") + &p("between") + &table_of("a2 | b2") + &p("after")));
    between(&mut s, "b2", "b2");
    assert_eq!(s.captioned(), Some(Captioned::Table));
    s.insert_caption(&caption("Table", ": second"), true).unwrap();
    assert_eq!(blocks(&s), ["[a1 | b1]", "between", "Table 1: second", "[a2 | b2]", "after"]);
    assert!(saved(&s).contains("<pPr><pStyle val=\"Caption\"/><keepNext/></pPr>"));
    s.go(Motion::Start, false);
    assert_eq!(s.next_caption(&caption("Table", ""), true), "Table 1");
    s.insert_caption(&caption("Table", "first"), true).unwrap();
    assert_eq!(blocks(&s), ["Table 1: first", "[a1 | b1]", "between", "Table 2: second", "[a2 | b2]", "after"]);
    // Below is a place too, and the caret can stay in the table.
    between(&mut s, "a2", "a2");
    assert_eq!(s.next_caption(&caption("Table", ""), false), "Table 3");
    s.insert_caption_beside(&caption("Table", ""), false).unwrap();
    assert_eq!(blocks(&s)[4..], ["[a2 | b2]", "Table 3", "after"]);
    s.input("x").unwrap();
    assert_eq!(blocks(&s)[4], "[x | b2]");
    // The new number of the other one goes with its reason.
    (0..3).for_each(|_| s.undo().unwrap());
    assert_eq!(blocks(&s), ["[a1 | b1]", "between", "Table 1: second", "[a2 | b2]", "after"]);
}

#[test]
fn text_can_have_one_too() {
    let mut s = open(&(p("one") + "<w:p/>"));
    assert_eq!(s.captioned(), Some(Captioned::Text));
    s.insert_caption(&caption("Listing", ""), false).unwrap();
    assert_eq!(text(&s), ["one", "Listing 1", ""]);
    // An empty paragraph becomes the caption itself.
    s.go(Motion::End, false);
    s.insert_caption(&Caption { bare: true, ..caption("Listing", "two") }, false).unwrap();
    assert_eq!(text(&s), ["one", "Listing 1", "2 two"]);
    assert!(matches!(s.insert_caption(&caption(" ", ""), false), Err(Error::NoLabel)));
    // A label of more words is one word in the field.
    s.insert_caption(&caption("Peta Wilayah", ""), false).unwrap();
    assert_eq!(text(&s)[3], "Peta Wilayah 1");
    assert!(saved(&s).contains(" SEQ Peta_Wilayah \\* ARABIC "));
    let kinds: Vec<String> = s.caption_kinds().into_iter().map(|k| k.label).collect();
    assert_eq!(kinds, ["Listing", "Peta Wilayah"]);
}

#[test]
fn nothing_in_a_header_has_a_caption() {
    let mut s = open(&p("text"));
    s.enter_margin(0, false).unwrap();
    assert_eq!(s.captioned(), None);
}

/// The headings of a document with numbers, each with an empty paragraph below.
fn chapters() -> Session {
    let head = |t: &str| {
        format!(
            "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p><w:p/>"
        )
    };
    open(&(head("One") + &head("Two")))
}

#[test]
fn captions_can_have_the_number_of_their_chapter() {
    let mut s = chapters();
    s.go(Motion::End, false);
    s.insert_caption(&caption("Figure", "b"), false).unwrap();
    s.enter().unwrap();
    s.insert_caption(&caption("Figure", "c"), false).unwrap();
    assert_eq!(text(&s), ["One", "", "Two", "Figure 1 b", "Figure 2 c"]);
    assert_eq!(s.caption_kinds()[0].numbers, CaptionNumbers::default());
    // The others with the same label follow.
    s.go(Motion::Start, false);
    s.go(Motion::ParaDown, false);
    let numbers = CaptionNumbers { format: "upperLetter", chapter: Some(Chapter { level: 0, sign: '-' }) };
    let new = Caption { numbers: numbers.clone(), ..caption("Figure", "a") };
    assert_eq!(s.next_caption(&new, false), "Figure 1-A a");
    s.insert_caption(&new, false).unwrap();
    assert_eq!(text(&s), ["One", "Figure 1-A a", "Two", "Figure 2-A b", "Figure 2-B c"]);
    let wanted = field("STYLEREF 1 \\s", "2")
        + "<r><noBreakHyphen/></r>"
        + &field("SEQ Figure \\* ALPHABETIC \\s 1", "B")
        + "<r><t> c</t></r>";
    assert!(joined(&saved(&s)).contains(&joined(&wanted)[3..]), "{}", saved(&s));
    assert_eq!(s.caption_kinds()[0].numbers, numbers);
    // Another sign, and then none.
    let again = |s: &mut Session, numbers: CaptionNumbers| {
        s.go(Motion::End, false);
        s.insert_caption(&Caption { numbers, ..caption("Figure", "d") }, false).unwrap();
        let last = text(s).pop().unwrap();
        s.undo().unwrap();
        s.redo().unwrap();
        assert_eq!(text(s).pop().unwrap(), last);
    };
    again(&mut s, CaptionNumbers { format: "decimal", chapter: Some(Chapter { level: 0, sign: '.' }) });
    assert_eq!(text(&s)[1..], ["Figure 1.1 a", "Two", "Figure 2.1 b", "Figure 2.2 c", "Figure 2.3 d"]);
    s.undo().unwrap();
    again(&mut s, CaptionNumbers::default());
    assert_eq!(text(&s)[1..], ["Figure 1 a", "Two", "Figure 2 b", "Figure 3 c", "Figure 4 d"]);
    assert!(!saved(&s).contains("STYLEREF"));
    s.undo().unwrap();
    assert_eq!(text(&s)[4], "Figure 2-B c");
}

/// The captions of a document that someone else wrote, below each other.
fn there(all: &[&str]) -> Session {
    let line = |c: &&str| format!("<w:p><w:r><w:t xml:space=\"preserve\">Figure </w:t></w:r>{c}</w:p>");
    open(&(all.iter().map(line).collect::<String>() + "<w:p/>"))
}

fn whole(code: &str, result: &str) -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = format!("<w:r><w:instrText xml:space=\"preserve\"> {code} </w:instrText></w:r>");
    format!("{}{code}{}<w:r><w:t>{result}</w:t></w:r>{}", c("begin"), c("separate"), c("end"))
}

/// Asks for a caption with numbers that differ from those that the document has, or not.
fn add(s: &mut Session, change: impl FnOnce(&mut CaptionNumbers)) {
    s.go(Motion::End, false);
    let mut numbers = s.caption_kinds()[0].numbers.clone();
    change(&mut numbers);
    s.insert_caption(&Caption { numbers, ..caption("Figure", "") }, false).unwrap();
}

#[test]
fn a_new_caption_leaves_the_others_as_they_are() {
    let slash = whole("STYLEREF 1 \\s", "1") + "<w:r><w:t>/</w:t></w:r>" + &whole("SEQ Figure \\* ARABIC \\s 1", "1");
    let all =
        [&*whole("SEQ Figure  \\* CardText", "one"), &slash, &whole("SEQ figure \\* Ordinal \\* MERGEFORMAT", "3rd")];
    let mut s = there(&all);
    let codes = |s: &Session| {
        let xml = saved(s);
        let codes = xml.split("<instrText>").skip(1).map(|c| c.split("</instrText>").next().unwrap().to_string());
        codes.collect::<Vec<_>>()
    };
    let before = codes(&s);
    add(&mut s, |_| {});
    let after = codes(&s);
    assert_eq!(after[..before.len()], before);
    assert_eq!(after[before.len()], " SEQ Figure \\* CardText ");
    assert_eq!(text(&s).last().unwrap(), "Figure four");
}

#[test]
fn only_captions_like_the_first_follow_a_change() {
    let number = |level: usize, sign: &str, n: usize| {
        let seq = whole(&format!("SEQ Figure \\* ARABIC \\s {level}"), &n.to_string());
        whole(&format!("STYLEREF {level} \\s"), "0") + &format!("<w:r><w:t>{sign}</w:t></w:r>") + &seq
    };
    let locked = whole("SEQ Figure \\* ARABIC", "9").replacen("\"begin\"", "\"begin\" w:fldLock=\"1\"", 1);
    // Those of an appendix begin with the number of another heading, and this one has no result yet.
    let bare = "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>SEQ Figure \\* ARA</w:instrText></w:r>\
        <w:r><w:instrText>BIC</w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>";
    let mut s = there(&[&number(1, ".", 1), &number(7, ".", 2), &number(1, "/", 3), &locked, bare]);
    add(&mut s, |n| n.format = "upperRoman");
    let xml = saved(&s);
    assert_eq!(xml.matches("SEQ Figure \\* ROMAN \\s 1 ").count(), 3, "{xml}");
    assert_eq!(xml.matches("SEQ Figure \\* ROMAN \\s 7 ").count(), 1, "{xml}");
    assert_eq!(xml.matches("SEQ Figure \\* ROMAN </instrText>").count(), 1, "{xml}");
    assert_eq!(xml.matches("ARABIC").count(), 1, "{xml}");
    add(&mut s, |n| n.chapter = None);
    let xml = saved(&s);
    assert_eq!(xml.matches("STYLEREF 7 \\s").count(), 1, "{xml}");
    assert_eq!(xml.matches("STYLEREF 1 \\s").count(), 1, "{xml}");
    assert_eq!(xml.matches("SEQ Figure \\* ROMAN </instrText>").count(), 4, "{xml}");
}

/// Word keeps the full stop of a label in its fields, and takes a line for each blank.
#[test]
fn labels_can_have_blanks_and_full_stops() {
    let line = |label: &str, code: &str| {
        format!("<w:p><w:r><w:t xml:space=\"preserve\">{label} </w:t></w:r>{}</w:p>", whole(code, "1"))
    };
    let body = line("Abb.", "SEQ Abb. \\* ARABIC") + &line("Peta Kota", "SEQ \"Peta Kota\" \\* ARABIC");
    let mut s = open(&(body + "<w:p/>"));
    for (label, wanted) in [("Abb.", "Abb. 2"), ("Peta Kota", "Peta Kota 2"), ("Fig-1", "Fig-1 1")] {
        s.go(Motion::End, false);
        s.insert_caption(&caption(label, ""), false).unwrap();
        assert_eq!(text(&s).last().unwrap(), wanted);
        let count: usize = wanted.split(' ').next_back().unwrap().parse().unwrap();
        assert_eq!(s.listed(&Contents::figures(label), 9).len(), count);
    }
    let xml = saved(&s);
    assert_eq!(xml.matches(" SEQ Abb. \\* ARABIC ").count(), 2, "{xml}");
    assert!(xml.contains(" SEQ Peta_Kota \\* ARABIC ") && xml.contains(" SEQ Fig-1 \\* ARABIC "), "{xml}");
}

/// The end of a section stays below the caption of its last picture.
#[test]
fn a_section_can_end_with_a_caption() {
    let end = "<w:p><w:pPr><w:sectPr><w:type w:val=\"nextPage\"/></w:sectPr></w:pPr><w:r><w:t>end</w:t></w:r></w:p>";
    let mut s = open(&(end.to_string() + &p("next")));
    s.insert_caption(&caption("Figure", ""), false).unwrap();
    let id = s.snapshot().body().paras()[1].id;
    assert_eq!(s.layout().page_of(id), Some(0));
    assert!(saved(&s).contains("<pStyle val=\"Caption\"/><sectPr>"), "{}", saved(&s));
}

#[test]
fn the_text_follows_the_number_as_it_does_elsewhere() {
    let there = |after: &str| {
        let t = |text: &str| format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
        let number = format!("<w:fldSimple w:instr=\"SEQ Figure\">{}</w:fldSimple>", t("1"));
        format!("<w:p>{}{number}{}</w:p><w:p/>", t("Figure "), t(after))
    };
    let add = |after: &str, label: &str, new: &str| {
        let mut s = open(&there(after));
        s.go(Motion::End, false);
        let told = s.next_caption(&caption(label, new), false);
        s.insert_caption(&caption(label, new), false).unwrap();
        assert_eq!(text(&s)[1], told);
        told
    };
    assert_eq!(add(": Shore", "Figure", "Tide"), "Figure 2: Tide");
    assert_eq!(add(". Shore", "Figure", "Tide"), "Figure 2. Tide");
    assert_eq!(add(" – Shore", "Figure", "“Tide”"), "Figure 2 – “Tide”");
    assert_eq!(add("  Shore", "Figure", "Tide"), "Figure 2 Tide");
    // What was typed goes first, and other captions have nothing to do with it.
    assert_eq!(add(": Shore", "Figure", ". Tide"), "Figure 2. Tide");
    assert_eq!(add(": Shore", "Figure", " "), "Figure 2");
    assert_eq!(add(": Shore", "Table", "(old) tides"), "Table 1 (old) tides");
}

#[test]
fn a_document_shows_what_its_captions_are_like() {
    let usual =
        |s: &Session| s.usual_caption().map(|(label, above)| format!("{} {above}", label.unwrap_or("-".into())));
    let mut s = open(&(table_of("a | b") + "<w:p/>" + "<w:p/>" + &p("end")));
    between(&mut s, "a", "a");
    assert_eq!(usual(&s).unwrap(), "- true");
    between(&mut s, "end", "end");
    assert_eq!(usual(&s).unwrap(), "- false");
    // From here on its words are other ones, and the captions of its tables stand below.
    between(&mut s, "a", "a");
    s.insert_caption(&caption("Tabel", "x"), false).unwrap();
    s.go(Motion::ParaDown, false);
    s.insert_pictures(&[picture()]).unwrap();
    assert_eq!(usual(&s).unwrap(), "- false");
    s.insert_caption(&caption("Gambar", "y"), true).unwrap();
    let blocks: Vec<_> = blocks(&s).into_iter().map(|b| b.trim().to_string()).collect();
    assert_eq!(blocks, ["[a | b]", "Tabel 1 x", "Gambar 1 y", "", "", "end"]);
    between(&mut s, "a", "a");
    assert_eq!(usual(&s).unwrap(), "Tabel false");
    between(&mut s, "end", "end");
    assert_eq!(usual(&s).unwrap(), "Gambar false");
    s.insert_pictures(&[picture()]).unwrap();
    assert_eq!(usual(&s).unwrap(), "Gambar true");
    s.enter_margin(0, false).unwrap();
    assert_eq!(usual(&s), None);
}

/// The paragraphs, with a star at the end of those that have a picture.
fn shown(s: &Session) -> Vec<String> {
    let all = s.snapshot().body().paras().into_iter();
    all.map(|p| p.plain() + if p.has_drawing() { "*" } else { "" }).collect()
}

/// What is new gets its caption at once, and one undoes both together.
#[test]
fn each_new_picture_gets_a_caption() {
    let auto = |label: &str, above| AutoCaption { label: label.into(), above };
    let mut s = open(&(p("before") + &p("after")));
    s.go(Motion::LineEnd, false);
    s.insert_captioned_pictures(&[picture(), picture(), picture()], &auto("Gambar", false)).unwrap();
    assert_eq!(shown(&s), ["before*", "Gambar 1", "*", "Gambar 2", "*", "Gambar 3", "after"]);
    assert!(s.picture().is_some());
    s.undo().unwrap();
    assert_eq!(shown(&s), ["before", "after"]);
    assert!(!s.can_undo());
    s.redo().unwrap();
    assert_eq!(shown(&s).len(), 7);
    s.undo().unwrap();
    s.go(Motion::End, false);
    s.insert_captioned_pictures(&[picture(), picture()], &auto("Gambar", true)).unwrap();
    assert_eq!(shown(&s), ["before", "Gambar 1", "after*", "Gambar 2", "*"]);
    assert!(s.picture().is_some());
    s.undo().unwrap();
    s.go(Motion::End, false);
    s.insert_captioned_table(1, 2, &auto("Tabel", true)).unwrap();
    assert_eq!(s.table_look().map(|t| t.rows), Some(2));
    assert_eq!(shown(&s)[..3], ["before", "after", "Tabel 1"]);
    s.undo().unwrap();
    assert_eq!(shown(&s), ["before", "after"]);
}
