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

/// What a person fills in on a form is their own text.
#[test]
fn what_is_filled_in_on_a_form_is_read() {
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = "<w:r><w:instrText> FORMTEXT </w:instrText></w:r>";
    let form = mark("begin") + code + &mark("separate") + &run("", "wrng") + &mark("end");
    assert_eq!(said(&reads(open(&(p(ENGLISH) + &para(&(run("", "This is ") + &form)))))), ["wrng"]);
}

/// An equation is something to read, so what is before and after it is not said twice.
#[test]
fn equations_stand_between_words() {
    let sum = "<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>";
    let text = run("", "This is ") + sum + &run("", " and ") + sum + &run("", " and ") + sum + &run("", " for you.");
    assert_eq!(said(&reads(open(&(p(ENGLISH) + &para(&text))))), Vec::<String>::new());
}

/// Nobody sees why such a word would be wrong.
#[test]
fn a_word_with_hidden_letters_in_it_is_left_alone() {
    let text = run("", "This is wri") + &run("<w:vanish/>", "xq") + &run("", "te and so is wrte.");
    assert_eq!(said(&reads(open(&(p(ENGLISH) + &para(&text))))), ["wrte"]);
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
fn a_word_that_is_put_together_is_not_marked() {
    let mut s = reads(open(&p(ENGLISH)));
    s.go(Motion::End, false);
    let para = s.selection().head.para;
    s.input(" A ").unwrap();
    s.compose("mistke", 6).unwrap();
    assert_eq!(s.mistakes_in(para), []);
    s.end_composing();
    s.input(" ").unwrap();
    assert_eq!(s.mistakes_in(para).len(), 1);
}

/// Whoever asks about spelling is done with the word at the caret.
#[test]
fn the_word_that_was_just_typed_can_be_asked_about() {
    let mut s = reads(open(&p(ENGLISH)));
    s.go(Motion::End, false);
    s.input(" A mistke").unwrap();
    assert_eq!((s.mistake_here(), s.mistakes_left()), (None, 0));
    s.finish_word();
    assert_eq!((s.mistake_here().unwrap().word.as_str(), s.mistakes_left()), ("mistke", 1));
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
    s.correct_all(&m, "Small").unwrap();
    assert_eq!(said(&s), ["tpyo"]);
    assert!(saved(&s).contains(" step. Small steps, small and tpyo."));
    s.undo().unwrap();
    assert_eq!(said(&s), ["Smal", "smal", "tpyo"]);
}

/// A name has its capital everywhere, also where it was forgotten.
#[test]
fn names_keep_their_capital() {
    let mut s = reads(open(&(p(ENGLISH) + &p("From Jakrta to jakrta."))));
    let m = first(&s);
    s.correct_all(&m, "Jakarta").unwrap();
    assert!(saved(&s).contains("From Jakarta to Jakarta."));
}

/// Text that a tracked change took out is still there to be put back.
#[test]
fn what_was_struck_out_stays() {
    let struck =
        |text: &str| format!("<w:del w:id=\"1\" w:author=\"A\"><w:r><w:delText>{text}</w:delText></w:r></w:del>");
    let body = para(&(run("", "This is t") + &struck("x") + &run("", "eh end.")));
    let mut s = reads(open(&(p(ENGLISH) + &body)));
    let m = first(&s);
    s.correct(&m, "the").unwrap();
    assert!(s.snapshot().body().paras()[1].plain() == "This is the end.");
    assert!(saved(&s).contains("<delText>x</delText>"), "{}", saved(&s));
    let body = para(&(run("", "One and ") + &struck("old") + &run("", " and two.")));
    let mut s = reads(open(&(p(ENGLISH) + &body)));
    let m = first(&s);
    s.remove_mistake(&m).unwrap();
    assert_eq!(s.snapshot().body().paras()[1].plain(), "One and two.");
    assert!(saved(&s).contains("<delText>old</delText>"), "{}", saved(&s));
}

/// What the writer puts there is meant, also when no dictionary has it.
#[test]
fn a_correction_is_not_a_mistake() {
    let mut s = reads(open(&(p(ENGLISH) + &p("A smal step to the house of Rohmtun. Then smal and Smal."))));
    let m = s.mistakes()[1].clone();
    assert_eq!(m.word, "Rohmtun");
    s.correct(&m, "Rohmatun Qwzx").unwrap();
    assert_eq!(said(&s), ["smal", "smal", "Smal"]);
    let m = first(&s);
    s.correct_all(&m, "smaal").unwrap();
    assert_eq!(said(&s), Vec::<String>::new());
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

/// Only what has the word in it is read again, however it is written there.
#[test]
fn a_learned_word_is_found_in_any_form() {
    let text = run("", "The rock’n’rohl of Blok") + "<w:r><w:softHyphen/></w:r>" + &run("", "jar and blokjar’s qwzx.");
    let mut s = reads(open(&(p(ENGLISH) + &para(&text) + &p("Here is qwzx."))));
    assert_eq!(said(&s), ["rock'n'rohl", "Blokjar", "blokjar's", "qwzx", "qwzx"]);
    for (word, left) in [("blokjar", 3), ("rock'n'rohl", 2), ("qwzx", 0)] {
        s.speller().unwrap().learn(word);
        assert_eq!(said(&s).len(), left, "{word}");
    }
    s.format(&CharChange::Bold(true)).unwrap();
    s.speller().unwrap().forget("qwzx");
    assert_eq!(said(&s), ["qwzx", "qwzx"]);
}

#[test]
fn the_language_of_what_is_selected_can_change() {
    let mut s = reads_with(open(&(p(ENGLISH) + &p("Rumah besar"))), false);
    assert_eq!(said(&s), ["Rumah", "besar"]);
    select(&mut s, (1, 0), (1, 11));
    assert_eq!(s.reading().language, None);
    s.format(&CharChange::Language("id-ID".into())).unwrap();
    assert_eq!(said(&s), Vec::<String>::new());
    assert_eq!(s.reading().language.as_deref(), Some("id-ID"));
    assert_eq!(s.reading().skip, Some(false));
    s.format(&CharChange::Unchecked(true)).unwrap();
    assert_eq!(s.reading().skip, Some(true));
    select(&mut s, (0, 0), (1, 11));
    assert_eq!((s.reading().language, s.reading().skip), (None, None));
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

#[test]
fn the_mistake_at_the_caret_comes_before_the_next_one() {
    let mut s = reads(open(&(p("A smal mistake and a tpyo.") + &p(ENGLISH) + &p("The lst one."))));
    let here = |s: &Session| s.mistake_here().unwrap().word;
    assert_eq!(here(&s), "smal");
    for (para, at, word) in [(0, 6, "smal"), (0, 7, "tpyo"), (1, 0, "lst"), (2, 9, "smal")] {
        select(&mut s, (para, at), (para, at));
        assert_eq!(here(&s), word, "{para} {at}");
    }
    let m = s.mistake_here().unwrap();
    s.select_mistake(&m).unwrap();
    assert_eq!(s.copy().unwrap().text(), "smal");
    assert_eq!(s.mistake_here(), Some(m.clone()), "it is the one that is selected");
    s.correct(&m, "small").unwrap();
    assert_eq!(here(&s), "tpyo");
    assert!(s.select_mistake(&m).is_err());
    assert_eq!(reads(open(&p(ENGLISH))).mistake_here(), None);
}

#[test]
fn one_mistake_can_stay_as_it_is() {
    let mut s = reads(open(&(p(ENGLISH) + &p("A smal step, a smal man, and and a tpyo."))));
    let all = s.mistakes();
    s.ignore_mistake(&all[1]);
    s.ignore_mistake(&all[2]);
    let left: Vec<_> = s.mistakes().iter().map(|m| (m.word.clone(), m.from.at)).collect();
    assert_eq!(left, [("smal".to_string(), 2), ("tpyo".into(), 35)]);
    let para = s.snapshot().body().paras()[1].id;
    assert_eq!(s.mistakes_in(para), [2..6, 35..39]);
    // What is written elsewhere in the paragraph moves it, and no more.
    select(&mut s, (1, 0), (1, 0));
    s.input("Now: ").unwrap();
    assert_eq!(said(&s), ["smal", "tpyo"]);
}

/// The next one is often right beside it.
#[test]
fn what_stays_as_it_is_does_so_when_the_next_word_changes() {
    let mut s = reads(open(&(p(ENGLISH) + &p("A smal mistke"))));
    let m = first(&s);
    s.ignore_mistake(&m);
    let m = first(&s);
    assert_eq!(m.word, "mistke");
    s.correct(&m, "mistake").unwrap();
    assert_eq!(said(&s), Vec::<String>::new());
}

/// A word or two are also words in another language by chance.
#[test]
fn a_few_words_are_in_the_language_of_the_document() {
    assert_eq!(said(&reads(open(&p("teh ")))), ["teh"]);
    assert_eq!(said(&reads(open(&(p(ENGLISH) + &p("teh cat"))))), ["teh"]);
    // Those that can hardly be chance.
    assert_eq!(said(&reads(open(&(p(ENGLISH) + &p("Kata Pengantar"))))), Vec::<String>::new());
    assert_eq!(said(&reads(open(&(p(INDONESIAN) + &p("Introduction"))))), Vec::<String>::new());
}

/// A computer in German writes new documents in German, whatever is typed into them.
#[test]
fn text_can_be_in_another_language_than_one_without_a_dictionary() {
    let tagged = |tag: &str, text: &str| para(&run(&format!("<w:lang w:val=\"{tag}\"/>"), text));
    let text = "This is the first line of a text that is easy to raed.";
    let s = reads(open(&(tagged("de-DE", text) + &tagged("de-DE", "A smal title"))));
    assert_eq!((said(&s), s.words_unread()), (vec!["raed".into(), "smal".into()], 0));
    let s = reads(open(&tagged("de-DE", "Der schnelle braune Fuchs springt über den faulen Hund am Morgen.")));
    assert_eq!((said(&s), s.words_unread()), (vec![], 11));
    // Malay has most of its words in common with Indonesian, and is not the same.
    let s = reads(open(&tagged("ms-MY", INDONESIAN)));
    assert_eq!((said(&s), s.words_unread()), (vec![], 12));
    let s = reads_with(open(&tagged("de-DE", text)), false);
    assert_eq!((said(&s), s.words_unread()), (vec![], 12));
}

#[test]
fn words_that_no_dictionary_is_for_are_counted() {
    let french = run("<w:lang w:val=\"fr-FR\"/>", "Bonjour le monde. ");
    let code = run("<w:noProof/>", "let mut itr = vecc;");
    let s = reads_with(open(&(para(&(french + &code)) + &p(ENGLISH))), false);
    assert_eq!(s.words_unread(), 3);
    // Told from the words, and not from what the text says that it is.
    let german = "Der schnelle braune Fuchs springt über den faulen Hund, und dann schläft er unter dem Baum ein.";
    assert_eq!(reads(open(&(p(ENGLISH) + &p(german)))).words_unread(), 17);
    assert_eq!(reads(open(&p(ENGLISH))).words_unread(), 0);
}
