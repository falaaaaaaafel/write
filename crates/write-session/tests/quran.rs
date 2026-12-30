//! Verses of the Qur'an in a document.
mod util;
use util::*;
use write_doc::{Pos, format::Align};
use write_quran::Passage;
use write_session::{Motion, Quote, Reference, Session};

const KHAT: &str = "Amiri Quran";

fn quote(surah: u16, from: u16, to: u16) -> Quote {
    Quote { khat: KHAT.into(), ..Quote::new(Passage::new(surah, from, to).unwrap()) }
}

fn verse(surah: u16, n: u16) -> &'static str {
    write_quran::verse(surah, n).unwrap()
}

fn at_end(body: &str) -> Session {
    let mut s = open(body);
    s.go(Motion::End, false);
    s
}

/// The text of each paragraph.
fn texts(s: &Session) -> Vec<String> {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

/// Whether each paragraph that is shown runs from the right, and where its lines stand.
fn looks(s: &Session) -> Vec<(bool, Align)> {
    let format = |id| &s.layout().shown(id).unwrap().format;
    s.snapshot().body().paras().iter().map(|p| (format(p.id).bidi, format(p.id).align)).collect()
}

#[test]
fn verses_in_a_sentence_have_brackets_numbers_and_a_reference() {
    let mut s = at_end(&p("Allah berfirman:"));
    s.insert_quote(&Quote { apart: false, ..quote(112, 1, 2) }).unwrap();
    let (one, two) = (verse(112, 1), verse(112, 2));
    let verses = format!("\u{FD3F}{one}\u{A0}\u{6DD}١ {two}\u{A0}\u{6DD}٢\u{FD3E}");
    assert_eq!(texts(&s), [format!("Allah berfirman: {verses} (QS. Al-Ikhlas [112]: 1–2)")]);
    let xml = saved(&s);
    let letters = "<rPr><rFonts ascii=\"Amiri Quran\" hAnsi=\"Amiri Quran\" cs=\"Amiri Quran\"/><noProof/><sz val=\"36\"/><szCs val=\"36\"/><rtl/><lang bidi=\"ar-SA\"/></rPr>";
    assert!(xml.contains(&format!("<r>{letters}<t>{verses}</t></r>")), "{xml}");
    assert!(xml.contains("<r><t> (QS. Al-Ikhlas [112]: 1–2)</t></r>"), "{xml}");
    // The sentence runs as it did.
    assert_eq!(looks(&s), [(false, Align::Left)]);
    // What is typed next is of the sentence.
    s.input(" ya").unwrap();
    assert!(saved(&s).contains("<t> (QS. Al-Ikhlas [112]: 1–2) ya</t>"));
    // All of it is one step.
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(see(&s), "Allah berfirman:|");
}

#[test]
fn text_after_verses_without_a_reference_has_its_own_letters() {
    let mut s = at_end(&p("Kata "));
    let bare = Quote { apart: false, brackets: false, numbers: false, reference: Reference::None, ..quote(1, 5, 5) };
    s.insert_quote(&bare).unwrap();
    assert_eq!(texts(&s), [format!("Kata {}", verse(1, 5))]);
    s.input(" itu").unwrap();
    assert!(saved(&s).ends_with("<r><t> itu</t></r></p>"), "{}", saved(&s));
}

#[test]
fn a_space_stands_between_verses_and_words() {
    let mut s = open(&p("Ayat (lihat) ini"));
    let bare = Quote { apart: false, brackets: false, numbers: false, reference: Reference::None, ..quote(112, 2, 2) };
    let verse = verse(112, 2);
    // Within a bracket there is none, nor where there is one.
    select(&mut s, (0, 6), (0, 11));
    s.insert_quote(&bare).unwrap();
    assert_eq!(texts(&s), [format!("Ayat ({verse}) ini")]);
    s.undo().unwrap();
    select(&mut s, (0, 5), (0, 5));
    s.insert_quote(&bare).unwrap();
    assert_eq!(texts(&s), [format!("Ayat {verse} (lihat) ini")]);
    s.undo().unwrap();
    select(&mut s, (0, 14), (0, 14));
    s.insert_quote(&bare).unwrap();
    assert_eq!(texts(&s), [format!("Ayat (lihat) i {verse} ni")]);
}

#[test]
fn verses_apart_have_a_paragraph_of_their_own() {
    let justified = "<w:pPr><w:spacing w:line=\"480\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"720\"/><w:jc w:val=\"both\"/></w:pPr>";
    let body = format!("<w:p>{justified}<w:r><w:t>Allah berfirman:</w:t></w:r></w:p>");
    let mut s = at_end(&body);
    s.insert_quote(&quote(2, 255, 255)).unwrap();
    let verse = format!("\u{FD3F}{}\u{A0}\u{6DD}٢٥٥\u{FD3E}", verse(2, 255));
    assert_eq!(texts(&s), ["Allah berfirman:", &verse, "(QS. Al-Baqarah [2]: 255)"]);
    assert_eq!(looks(&s), [(false, Align::Justify), (true, Align::Justify), (false, Align::Justify)]);
    let paras = s.snapshot().body().paras();
    let format = |i: usize| s.layout().shown(paras[i].id).unwrap().format.clone();
    // Nothing is cut off, and the first line begins where the others do. The reference looks like the text.
    assert_eq!((format(1).first, format(2).first), (0.0, 36.0));
    assert_eq!(format(2).line, format(0).line);
    assert_ne!(format(1).line, format(0).line);
    assert!(format(1).keep_next && !format(2).keep_next);
    assert!(see(&s).ends_with("255)|"));
    s.undo().unwrap();
    assert_eq!(see(&s), "Allah berfirman:|");
}

#[test]
fn verses_apart_take_an_empty_paragraph() {
    let mut s = open("<w:p/>");
    s.insert_quote(&Quote { reference: Reference::None, ..quote(112, 1, 1) }).unwrap();
    // The caret stands below, in a paragraph as the one was.
    assert_eq!(texts(&s), [format!("\u{FD3F}{}\u{A0}\u{6DD}١\u{FD3E}", verse(112, 1)), String::new()]);
    assert_eq!(looks(&s), [(true, Align::Right), (false, Align::Left)]);
    s.input("Artinya").unwrap();
    assert!(saved(&s).ends_with("<p><r><t>Artinya</t></r></p>"), "{}", saved(&s));
}

#[test]
fn text_after_the_caret_comes_below_the_verses() {
    let mut s = open(&[p("satu dua"), p("tiga")].concat());
    select(&mut s, (0, 4), (0, 4));
    s.insert_quote(&Quote { numbers: false, ..quote(112, 2, 2) }).unwrap();
    let verse = format!("\u{FD3F}{}\u{FD3E}", verse(112, 2));
    assert_eq!(texts(&s), ["satu", &verse, "(QS. Al-Ikhlas [112]: 2)", " dua", "tiga"]);
    s.undo().unwrap();
    select(&mut s, (1, 0), (1, 0));
    s.insert_quote(&Quote { numbers: false, reference: Reference::None, ..quote(112, 2, 2) }).unwrap();
    assert_eq!(texts(&s), ["satu dua", &verse, "tiga"]);
    assert_eq!(looks(&s)[2], (false, Align::Left));
    let last = s.snapshot().body().paras()[2].id;
    assert_eq!(s.selection().head, Pos { para: last, at: 0 });
}

#[test]
fn the_bismillah_stands_on_a_line_above() {
    let mut s = open("<w:p/>");
    s.insert_quote(&Quote { bismillah: true, numbers: false, ..quote(112, 1, 1) }).unwrap();
    let line = write_quran::bismillah(112).unwrap();
    assert_eq!(texts(&s)[..2], [line.to_string(), format!("\u{FD3F}{}\u{FD3E}", verse(112, 1))]);
    assert_eq!(looks(&s)[0], (true, Align::Center));
    // Only above the first verse of a surah that has it.
    for q in [quote(112, 2, 2), quote(1, 1, 1), quote(9, 1, 1)] {
        let mut s = open("<w:p/>");
        s.insert_quote(&Quote { bismillah: true, ..q }).unwrap();
        assert_eq!(texts(&s).len(), 2);
    }
    let mut s = open("<w:p/>");
    s.insert_quote(&Quote { bismillah: true, apart: false, numbers: false, ..quote(112, 1, 1) }).unwrap();
    assert!(texts(&s)[0].starts_with(&format!("{line} \u{FD3F}قُلْ")));
}

#[test]
fn a_reference_can_be_in_arabic() {
    let mut s = at_end(&p("Kata"));
    s.insert_quote(&Quote { apart: false, reference: Reference::Arabic, ..quote(2, 255, 257) }).unwrap();
    assert!(texts(&s)[0].ends_with("\u{FD3E} [البقرة: ٢٥٥–٢٥٧]"), "{:?}", texts(&s));
    // All of it runs from the right, also the bracket at its end.
    assert!(saved(&s).ends_with("<r><rPr><rtl/><lang bidi=\"ar-SA\"/></rPr><t> [البقرة: ٢٥٥–٢٥٧]</t></r></p>"));
}

/// The number of a list stands at the item, and not at what is quoted in it.
#[test]
fn verses_in_a_list_have_no_number() {
    let item = "<w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr><w:ind w:left=\"720\" w:hanging=\"360\"/></w:pPr>";
    let mut s = at_end(&format!("<w:p>{item}<w:r><w:t>Dalil</w:t></w:r></w:p>"));
    s.insert_quote(&quote(112, 1, 1)).unwrap();
    let paras = s.snapshot().body().paras();
    let format = |i: usize| s.layout().shown(paras[i].id).unwrap().format.clone();
    assert!(format(0).list.is_some());
    for i in [1, 2] {
        assert_eq!((format(i).list, format(i).left, format(i).first), (None, 36.0, 0.0), "{i}");
    }
}

/// After a heading comes text.
#[test]
fn verses_after_a_heading_are_no_heading() {
    let mut s = at_end("<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>Tauhid</w:t></w:r></w:p>");
    s.insert_quote(&quote(112, 1, 1)).unwrap();
    let xml = saved(&s);
    assert_eq!(xml.matches("Heading1").count(), 1, "{xml}");
    // In a heading the letters are not bold, as the font has none that are.
    let mut s = open("<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>Tauhid</w:t></w:r></w:p>");
    s.insert_quote(&Quote { apart: false, ..quote(112, 1, 1) }).unwrap();
    assert!(saved(&s).contains("<b val=\"0\"/><bCs val=\"0\"/>"), "{}", saved(&s));
}

#[test]
fn verses_stand_in_the_cell_of_a_table_and_replace_what_is_selected() {
    let mut s = open(&table());
    between(&mut s, "a1", "a1");
    s.insert_quote(&Quote { numbers: false, reference: Reference::None, ..quote(112, 2, 2) }).unwrap();
    let verse = format!("\u{FD3F}{}\u{FD3E}", verse(112, 2));
    assert_eq!(blocks(&s)[1], format!("[{verse}¶ | b1¶b1 too / a2 | b2]"));
}

#[test]
fn a_quote_can_be_seen_before_it_is_put_in() {
    let mut s = at_end(&p("Kata"));
    let sample = s.quote_sample(&Quote { bismillah: true, ..quote(112, 1, 4) }, 300.0);
    assert!(sample.text.contains(verse(112, 4)));
    assert!(sample.rect.w > 100.0 && sample.rect.h > 60.0, "{:?}", sample.rect);
    assert_eq!(texts(&s), ["Kata"]);
}
