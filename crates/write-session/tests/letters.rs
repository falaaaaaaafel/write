//! Changing the case of letters, and giving the look of some text to other text.
mod util;
use util::*;
use write_doc::{CharChange, ParaChange, format::*};
use write_session::{Case, Motion::*, Session};

fn plain(s: &Session) -> String {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("\n")
}

#[test]
fn letters_in_five_kinds_of_case() {
    let from = "the TIDE isn't in. it comes LATE! ünder 3 ships? ok";
    for (case, to) in [
        (Case::Sentence, "The tide isn't in. It comes late! Ünder 3 ships? Ok"),
        (Case::Lower, "the tide isn't in. it comes late! ünder 3 ships? ok"),
        (Case::Upper, "THE TIDE ISN'T IN. IT COMES LATE! ÜNDER 3 SHIPS? OK"),
        (Case::Words, "The Tide Isn't In. It Comes Late! Ünder 3 Ships? Ok"),
        (Case::Swap, "THE tide ISN'T IN. IT COMES late! ÜNDER 3 SHIPS? OK"),
    ] {
        let mut s = open(&p(from));
        s.select_all();
        s.change_case(case).unwrap();
        assert_eq!(plain(&s), to);
        assert_eq!(s.words_selected(), 11, "the selection stays");
        s.undo().unwrap();
        assert_eq!((plain(&s).as_str(), s.can_undo()), (from, false), "it is one step");
    }
}

#[test]
fn a_change_of_case_leaves_the_look_and_what_stands_between() {
    let body = "<w:p><w:r><w:t>on</w:t></w:r><w:bookmarkStart w:id=\"1\" w:name=\"x\"/><w:r><w:rPr><w:b/></w:rPr><w:t>ce</w:t></w:r><w:r><w:tab/><w:t>more</w:t></w:r></w:p>";
    let mut s = open(body);
    s.select_all();
    s.change_case(Case::Words).unwrap();
    assert_eq!(
        saved(&s),
        "<p><r><t>On</t></r><bookmarkStart id=\"1\" name=\"x\"/><r><rPr><b/></rPr><t>ce</t></r><r><tab/><t>More</t></r></p>"
    );
    // What is right already is no change.
    let mut s = open(&p("ONE"));
    s.select_all();
    s.change_case(Case::Upper).unwrap();
    assert!(!s.can_undo());
}

#[test]
fn case_as_the_language_of_the_letters_has_it() {
    let word =
        |lang: &str, t: &str| format!("<w:p><w:r><w:rPr><w:lang w:val=\"{lang}\"/></w:rPr><w:t>{t}</w:t></w:r></w:p>");
    for (lang, from, to) in [("en-US", "in straße", "IN STRAßE"), ("tr-TR", "in", "İN"), ("az-Latn-AZ", "ılıq", "ILIQ")]
    {
        let mut s = open(&word(lang, from));
        s.select_all();
        s.change_case(Case::Upper).unwrap();
        assert_eq!(plain(&s), to, "{lang}");
    }
    let mut s = open(&word("tr-TR", "IĞDIR İL"));
    s.select_all();
    s.change_case(Case::Lower).unwrap();
    assert_eq!(plain(&s), "ığdır il");
}

#[test]
fn one_key_goes_through_the_cases() {
    let see = |text: &str, times: usize| {
        let mut s = open(&p(text));
        s.select_all();
        let mut step = |_| {
            s.next_case().unwrap();
            plain(&s)
        };
        (0..times).map(&mut step).collect::<Vec<_>>()
    };
    assert_eq!(see("low tide", 4), ["LOW TIDE", "Low Tide", "low tide", "LOW TIDE"]);
    assert_eq!(see("Low tide", 2), ["low tide", "LOW TIDE"]);
    assert_eq!(see("the tide. the sea.", 3), ["THE TIDE. THE SEA.", "The tide. The sea.", "the tide. the sea."]);
    assert_eq!(see("a", 3), ["A", "a", "A"]);
    assert_eq!(see("12.", 1), ["12."]);
    // With only a caret it is about the word that it is in or at.
    let mut s = open(&p("low tide now"));
    for at in [4, 6, 8] {
        select(&mut s, (0, at), (0, at));
        s.next_case().unwrap();
        assert_eq!(plain(&s), "low TIDE now", "{at}");
        assert_eq!(see_caret(&s), at);
        s.undo().unwrap();
    }
}

fn see_caret(s: &Session) -> usize {
    s.selection().head.at
}

// --- The look of other text ---------------------------------------------------------------------

const HEAD: &str = "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:jc w:val=\"center\"/><w:rPr><w:i/></w:rPr></w:pPr><w:r><w:rPr><w:i/><w:lang w:val=\"id-ID\"/></w:rPr><w:t xml:space=\"preserve\">high </w:t></w:r><w:r><w:rPr><w:color w:val=\"FF0000\"/></w:rPr><w:t>tide</w:t></w:r></w:p>";

#[test]
fn some_words_take_on_the_look_of_others() {
    let mut s = open(&format!("{HEAD}{}", p("one two three")));
    // Only letters are selected, so that only letters change. The style of the heading makes them bold.
    select(&mut s, (0, 1), (0, 3));
    let look = s.copy_look().unwrap();
    select(&mut s, (1, 4), (1, 7));
    s.paste_look(&look).unwrap();
    let two = "<p><r><t>one </t></r><r><rPr><b/><i/></rPr><t>two</t></r><r><t> three</t></r></p>";
    assert!(saved(&s).ends_with(two), "{}", saved(&s));
    assert_eq!(see(&s).split('\n').next_back().map(|l| l.ends_with("one <two| three")), Some(true), "{}", see(&s));
    s.undo().unwrap();
    // A caret in a word stands for the word, and one between words for nothing.
    select(&mut s, (1, 5), (1, 5));
    s.paste_look(&look).unwrap();
    assert!(saved(&s).ends_with(two), "{}", saved(&s));
    s.undo().unwrap();
    assert!(!s.can_undo());
    // The other way round, the style has to be denied.
    select(&mut s, (1, 0), (1, 3));
    let look = s.copy_look().unwrap();
    select(&mut s, (0, 0), (0, 4));
    s.paste_look(&look).unwrap();
    let plain = "<r><rPr><b val=\"0\"/><lang val=\"id-ID\"/></rPr><t>high</t></r>";
    assert!(saved(&s).contains(plain), "{}", saved(&s));
    assert_eq!(s.look().letter(|f| (f.bold, f.italic, f.color)), Some((false, false, None)));
}

#[test]
fn a_paragraph_takes_on_the_look_of_another() {
    let mut s = open(&format!("{HEAD}{}{}", p("one two"), p("three")));
    // A caret stands for its paragraph, and a selected end of a paragraph too.
    for from in [((0, 6), (0, 6)), ((0, 5), (1, 0))] {
        select(&mut s, from.0, from.1);
        let look = s.copy_look().unwrap();
        select(&mut s, (1, 0), (2, 5));
        s.paste_look(&look).unwrap();
        let ppr = "<pPr><pStyle val=\"Heading1\"/><jc val=\"center\"/><rPr><color val=\"FF0000\"/></rPr></pPr>";
        let red = "<rPr><color val=\"FF0000\"/></rPr>";
        let new = format!("<p>{ppr}<r>{red}<t>one two</t></r></p>");
        assert!(saved(&s).contains(&new), "{from:?} {}", saved(&s));
        assert_eq!(s.look().para(|p| p.align), Some(Align::Center));
        s.undo().unwrap();
        assert!(!s.can_undo());
    }
    // Words inside of a paragraph leave it as it is.
    select(&mut s, (0, 6), (0, 6));
    let look = s.copy_look().unwrap();
    select(&mut s, (1, 0), (1, 3));
    s.paste_look(&look).unwrap();
    assert_eq!(s.look().para(|p| p.align), Some(Align::Left));
    assert_eq!(s.look().letter(|f| (f.bold, f.color)), Some((true, Some(Rgb(255, 0, 0)))));
}

#[test]
fn a_look_from_a_caret_is_that_of_what_would_be_typed() {
    let mut s = open(&format!("{}{}", p("one "), p("two")));
    s.go(End, false);
    s.format(&CharChange::Size(30.0)).unwrap();
    let look = s.copy_look().unwrap();
    select(&mut s, (1, 0), (1, 3));
    s.paste_look(&look).unwrap();
    assert_eq!(s.look().letter(|f| f.size), Some(30.0));
    // Lists go along.
    select(&mut s, (0, 0), (0, 0));
    s.set_list(Some(&write_doc::lists::ListKind::bullet(0))).unwrap();
    s.format_paras(&[ParaChange::Before(12.0)]).unwrap();
    let look = s.copy_look().unwrap();
    select(&mut s, (1, 1), (1, 1));
    s.paste_look(&look).unwrap();
    assert!(s.look().list().is_some() && s.look().para(|p| p.before) == Some(12.0));
}
