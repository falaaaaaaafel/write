//! Mistakes in an open document: where they are, and what can be done about them.
mod util;
use std::sync::Arc;
use util::*;
use write_doc::{CharChange, Pos};
use write_session::{Mistake, Motion, Proofreading, Session};
use write_spell::{Language, Speller};

fn reads_with(mut s: Session, guess: bool) -> Session {
    s.proofread(Some(Proofreading { speller: Arc::new(Speller::default()), guess }));
    s
}

fn reads(s: Session) -> Session {
    reads_with(s, true)
}

fn said(s: &Session) -> Vec<String> {
    s.mistakes().iter().map(|m| m.word.clone()).collect()
}

fn first(s: &Session) -> Mistake {
    s.mistakes()[0].clone()
}

fn run(props: &str, text: &str) -> String {
    format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

fn para(runs: &str) -> String {
    format!("<w:p>{runs}</w:p>")
}

const ENGLISH: &str = "This is the first line of a text that is easy to read.";
const INDONESIAN: &str = "Ini adalah baris pertama dari teks yang mudah dibaca oleh semua orang.";

#[test]
fn mistakes_are_found_where_they_are() {
    let s = reads(open(&(p(ENGLISH) + &p("A smal mistake, and and a tpyo."))));
    let all = s.mistakes();
    let seen: Vec<_> = all.iter().map(|m| (m.word.as_str(), m.from.at, m.to.at, m.again)).collect();
    assert_eq!(seen, [("smal", 2, 6, false), ("and", 20, 23, true), ("tpyo", 26, 30, false)]);
    let second = s.snapshot().body().paras()[1].id;
    assert!(all.iter().all(|m| m.from.para == second && m.language == Language::American));
    assert_eq!(s.mistakes_in(second), [2..6, 20..23, 26..30]);
    // Nobody asked for it here.
    assert_eq!(open(&p("A smal mistake")).mistakes().len(), 0);
}

#[test]
fn each_text_is_read_in_its_own_language() {
    let id = "<w:lang w:val=\"id-ID\"/>";
    let s = reads(open(&(para(&run(id, "Kami membacca the bok.")) + &p("They read teks ini."))));
    assert_eq!(said(&s), ["membacca", "the", "bok", "teks", "ini"]);
    // A language that there is no dictionary for, and what is not to be read.
    let french = run("<w:lang w:val=\"fr-FR\"/>", "Bonjour le mondde. ");
    let code = run("<w:noProof/>", "let mut itr = vecc;");
    let hidden = run("<w:vanish/>", "hiddn");
    assert_eq!(said(&reads(open(&para(&(french + &code + &hidden))))), Vec::<String>::new());
}

/// Most documents say that they are in English, whatever they are in.
#[test]
fn the_language_is_told_from_the_words() {
    let body = p(INDONESIAN) + &p("Judul singakt") + &p(ENGLISH);
    let s = reads(open(&body));
    assert_eq!(said(&s), ["singakt"]);
    assert_eq!(first(&s).language, Language::Indonesian);
    // The file still says what it said.
    assert!(!saved(&s).contains("lang"));
    let s = reads_with(s, false);
    assert!(said(&s).len() > 8, "{:?}", said(&s));
}

/// The title of a table of contents and the like are read where they were written.
#[test]
fn what_fields_show_is_not_read() {
    let field = "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>REF x</w:instrText></w:r>\
        <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>wrng</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>";
    let deleted = "<w:del w:id=\"1\" w:author=\"x\"><w:r><w:delText>delted</w:delText></w:r></w:del>";
    let s = reads(open(&(p(ENGLISH) + &para(&(run("", "See ") + field + deleted + &run("", " for tihs."))))));
    assert_eq!(said(&s), ["tihs"]);
}

/// A bookmark or the end of a comment in a word does not cut it, and a line break does.
#[test]
fn marks_do_not_cut_words() {
    let mark = "<w:bookmarkStart w:id=\"1\" w:name=\"x\"/>";
    let text = run("", "Read the instr") + mark + &run("", "uctions") + "<w:r><w:br/></w:r>" + &run("", "again.");
    assert_eq!(said(&reads(open(&para(&text)))), Vec::<String>::new());
}

#[test]
fn a_word_is_not_marked_while_it_is_typed() {
    let mut s = reads(open(&p(ENGLISH)));
    s.go(Motion::End, false);
    let para = s.selection().head.para;
    s.input(" A mistke").unwrap();
    assert_eq!(s.mistakes_in(para), []);
    s.input(" ").unwrap();
    assert_eq!(s.mistakes_in(para).len(), 1);
    // Coming back to it is not typing.
    s.go(Motion::Left, false);
    assert_eq!(s.mistakes_in(para).len(), 1);
    s.erase(Motion::Left).unwrap();
    assert_eq!(s.mistakes_in(para), []);
}

#[test]
fn one_mistake_leads_to_the_next() {
    let mut s = reads(open(&(p("A smal mistake and a tpyo.") + &p(ENGLISH) + &p("The lst one."))));
    let went: Vec<String> = (0..4).map(|_| s.next_mistake(false).unwrap().word).collect();
    assert_eq!(went, ["smal", "tpyo", "lst", "smal"]);
    assert_eq!(see(&s).split('¶').next().unwrap(), "A <smal| mistake and a tpyo.");
    assert_eq!(s.next_mistake(true).unwrap().word, "lst");
    let here = s.selection();
    assert_eq!(s.mistake_at(here.head).unwrap().word, "lst");
    assert_eq!(s.mistake_at(here.anchor).unwrap().word, "lst");
    assert_eq!(s.mistake_at(Pos { at: 0, ..here.anchor }), None);
}

#[test]
fn a_mistake_is_corrected_in_its_own_letters() {
    let b = "<w:b/>";
    let body = p(ENGLISH) + &para(&(run("", "A ") + &run(b, "smal") + &run("", " step. Smal steps, smal and tpyo.")));
    let mut s = reads(open(&body));
    let m = first(&s);
    assert_eq!(s.suggestions(&m)[0], "small");
    s.correct(&m, "small").unwrap();
    assert!(saved(&s).contains("<rPr><b/></rPr><t>small</t>"));
    assert_eq!(said(&s), ["Smal", "smal", "tpyo"]);
    // It is not there any more.
    assert!(s.correct(&m, "small").is_err());
    let m = first(&s);
    assert_eq!(s.correct_all(&m, "Small").unwrap(), 2);
    assert_eq!(said(&s), ["tpyo"]);
    assert!(saved(&s).contains(" step. Small steps, small and tpyo."));
    s.undo().unwrap();
    assert_eq!(said(&s), ["Smal", "smal", "tpyo"]);
}

#[test]
fn a_word_said_twice_goes_with_its_space() {
    let mut s = reads(open(&(p(ENGLISH) + &p("One and and two."))));
    let m = first(&s);
    assert!(m.again && s.suggestions(&m).is_empty());
    s.remove_mistake(&m).unwrap();
    assert!(saved(&s).contains("One and two."));
    assert_eq!(said(&s), Vec::<String>::new());
}

#[test]
fn words_can_be_passed_over_and_learned() {
    let mut s = reads(open(&(p(ENGLISH) + &p("Blokjar and blokjar and qwzx and Qwzx."))));
    assert_eq!(said(&s), ["Blokjar", "blokjar", "qwzx", "Qwzx"]);
    s.ignore_mistakes("qwzx");
    assert_eq!(said(&s), ["Blokjar", "blokjar"]);
    s.speller().unwrap().learn("blokjar");
    assert_eq!(said(&s), Vec::<String>::new());
    s.speller().unwrap().forget("blokjar");
    assert_eq!(said(&s), ["Blokjar", "blokjar"]);
}

#[test]
fn the_language_of_what_is_selected_can_change() {
    let mut s = reads_with(open(&(p(ENGLISH) + &p("Rumah besar"))), false);
    assert_eq!(said(&s), ["Rumah", "besar"]);
    select(&mut s, (1, 0), (1, 11));
    assert_eq!(s.proofing().language, None);
    s.format(&CharChange::Language("id-ID".into())).unwrap();
    assert_eq!(said(&s), Vec::<String>::new());
    assert_eq!(s.proofing().language.as_deref(), Some("id-ID"));
    assert_eq!(s.proofing().skip, Some(false));
    s.format(&CharChange::Unchecked(true)).unwrap();
    assert_eq!(s.proofing().skip, Some(true));
    select(&mut s, (0, 0), (1, 11));
    assert_eq!((s.proofing().language, s.proofing().skip), (None, None));
}

#[test]
fn a_document_can_keep_its_mistakes_to_itself() {
    let mut s = reads(open(&(p(ENGLISH) + &p("A smal mistake"))));
    let id = first(&s).from.para;
    s.hide_mistakes(true).unwrap();
    assert!(s.hides_mistakes());
    assert_eq!(s.mistakes_in(id), []);
    // They can still be gone through.
    assert_eq!(said(&s), ["smal"]);
    s.undo().unwrap();
    assert_eq!(s.mistakes_in(id).len(), 1);
}

/// A long text is read beside the window, and what is read there is right at once.
#[test]
fn a_document_can_be_read_elsewhere() {
    let s = reads(open(&(p(ENGLISH) + &p("A smal mistake"))));
    let work = s.proof_work().unwrap();
    let read = std::thread::spawn(move || work.run()).join().unwrap();
    s.take_proof(read);
    assert!(s.proof_work().is_none());
    assert_eq!(said(&s), ["smal"]);
}
