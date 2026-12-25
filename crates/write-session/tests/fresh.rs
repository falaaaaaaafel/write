//! Fields that keep up with what is written.
mod util;
use util::*;
use write_doc::{CharChange, Document, Pos, package::Package};
use write_session::{Motion, Session};

fn t(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

fn p(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

fn field(code: &str, result: &str) -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    format!("{}<w:r><w:instrText>{code}</w:instrText></w:r>{}{}{}", c("begin"), c("separate"), t(result), c("end"))
}

fn figure(name: &str, n: usize) -> String {
    let text = t("Figure ") + &field("SEQ Figure", &n.to_string());
    p(&format!("<w:bookmarkStart w:id=\"{n}\" w:name=\"{name}\"/>{text}<w:bookmarkEnd w:id=\"{n}\"/>"))
}

fn part(s: &Session, name: &str) -> String {
    let file = Package::read(&s.draft().save().unwrap()).unwrap();
    String::from_utf8(file.get(name).unwrap().to_vec()).unwrap()
}

fn text(s: &Session) -> Vec<String> {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

#[test]
fn a_document_that_was_only_opened_stays_as_it_is() {
    let mut s = open(&(figure("one", 7) + &p(&field("PAGEREF one", "9"))));
    assert!(!s.is_stale());
    s.freshen().unwrap();
    assert_eq!(text(&s), ["Figure 7", "9"]);
    s.go(Motion::Right, false);
    assert!(!s.is_stale() && !s.modified());
}

#[test]
fn pages_and_numbers_follow_and_the_caret_stays_with_its_text() {
    let refs = p(&(field("REF two", "Figure 2") + &t(" on page ") + &field("PAGEREF two", "1") + &t(" is good")));
    let mut s = open(&(refs + &figure("one", 1) + &figure("two", 2)));
    s.go(Motion::ParaDown, false);
    // Nine new pages before it make the number longer.
    for _ in 0..9 {
        s.page_break().unwrap();
    }
    s.go(Motion::Start, false);
    s.go(Motion::LineEnd, false);
    s.freshen().unwrap();
    assert_eq!(text(&s)[0], "Figure 2 on page 10 is good");
    let (head, all) = (s.selection().head, s.snapshot().body().paras());
    assert_eq!((head.para, head.at), (all[0].id, all[0].len()));
    assert_eq!(s.layout().pages.len(), 10);
    assert!(!s.is_stale());
    // All of it is taken back with the break that was made last.
    s.undo().unwrap();
    assert_eq!(text(&s)[0], "Figure 2 on page 1 is good");
    s.freshen().unwrap();
    assert_eq!(text(&s)[0], "Figure 2 on page 9 is good");
    s.redo().unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s)[0], "Figure 2 on page 10 is good");
}

#[test]
fn a_saved_file_is_up_to_date() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.docx");
    let mut s = open(&(figure("one", 7) + &p(&field("REF one", "Figure 7"))));
    s.save(Some(path.clone()), false).unwrap().run().unwrap();
    assert_eq!(text(&Session::open(&path, fonts()).unwrap()), ["Figure 7"; 2]);
    s.go(Motion::End, false);
    s.input("!").unwrap();
    let saved = s.save(Some(path.clone()), true).unwrap().run().unwrap();
    s.saved(saved);
    assert!(!s.modified());
    assert_eq!(text(&Session::open(&path, fonts()).unwrap()), ["Figure 1", "Figure 1!"]);
}

#[test]
fn nothing_moves_while_text_is_being_composed() {
    let mut s = open(&(figure("one", 7) + &p("")));
    s.go(Motion::End, false);
    s.compose("ka", 2).unwrap();
    assert!(!s.is_stale());
    s.freshen().unwrap();
    assert_eq!(text(&s), ["Figure 7", "ka"]);
    s.compose("か", 1).unwrap();
    s.end_composing();
    s.freshen().unwrap();
    assert_eq!(text(&s), ["Figure 1", "か"]);
}

fn heading(text: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr>{}</w:p>", t(text))
}

/// A table of contents that nobody has filled yet, with two headings after it.
fn contents() -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let begin = format!("{}<w:r><w:instrText>TOC \\h \\o</w:instrText></w:r>{}", c("begin"), c("separate"));
    p(&(begin + &t("Press F9") + &c("end"))) + &heading("One") + &p(&t("text")) + &heading("Two")
}

#[test]
fn a_table_of_contents_follows_the_headings() {
    let mut s = open(&contents());
    s.go(Motion::End, false);
    s.input("!").unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s), ["One\t1", "Two!\t1", "", "One", "text", "Two!"]);
    // The caret stays where the user types, and each letter shows up above.
    s.input("?").unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s)[1], "Two!?\t1");
    let (head, all) = (s.selection().head, s.snapshot().body().paras());
    assert_eq!((head.para, all[5].plain_in(0..head.at).as_str()), (all[5].id, "Two!?"));
    s.page_break().unwrap();
    s.input("x").unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s)[1], "Two!?\t1");
    // All of what was typed goes at once, with what followed from it.
    while s.can_undo() {
        s.undo().unwrap();
    }
    assert_eq!(text(&s), ["Press F9", "One", "text", "Two"]);
    while s.can_redo() {
        s.redo().unwrap();
    }
    assert_eq!(text(&s)[..2], ["One\t1", "Two!?\t1"]);
}

#[test]
fn a_caret_in_a_line_that_goes_stays_in_the_table() {
    let mut s = open(&contents());
    s.renew().unwrap();
    assert_eq!(text(&s)[..3], ["One\t1", "Two\t1", ""]);
    let two = s.snapshot().body().paras()[5].clone();
    let line = s.snapshot().body().paras()[1].clone();
    s.select(Pos { para: two.id, at: 0 }, Pos { para: two.id, at: two.len() });
    s.input("Three").unwrap();
    s.select(Pos { para: line.id, at: 3 }, Pos { para: line.id, at: 3 });
    s.freshen().unwrap();
    assert_eq!(text(&s)[1], "Three\t1");
    assert_eq!(s.selection().head.para, s.snapshot().body().paras()[1].id);
}

#[test]
fn fields_are_brought_up_to_date_when_asked() {
    let mut s = open(&(contents() + &figure("one", 7)));
    s.renew().unwrap();
    assert_eq!(text(&s), ["One\t1", "Two\t1", "", "One", "text", "Two", "Figure 1"]);
    assert!(s.modified() && !s.is_stale());
    s.undo().unwrap();
    assert_eq!(text(&s), ["Press F9", "One", "text", "Two", "Figure 7"]);
    assert!(!s.modified() && !s.can_undo());
    // Nothing to do is no step.
    s.redo().unwrap();
    s.renew().unwrap();
    s.undo().unwrap();
    assert!(!s.can_undo());
}

#[test]
fn a_table_of_contents_can_be_written_anew() {
    let mut s = open(&contents());
    assert!(s.contents_here().is_some());
    s.renew().unwrap();
    s.select_all();
    s.go(Motion::Start, false);
    s.go(Motion::LineEnd, true);
    s.format(&CharChange::Bold(true)).unwrap();
    s.renew().unwrap();
    assert!(s.look().letter(|c| c.bold) == Some(true), "it says the right thing");
    s.renew_contents().unwrap();
    s.go(Motion::Start, false);
    s.go(Motion::LineEnd, true);
    assert_eq!(s.look().letter(|c| c.bold), Some(false));
    s.go(Motion::End, false);
    assert!(s.contents_here().is_none());
}

/// Some programs leave it to the one that opens a document to fill in what fields show.
#[test]
fn a_document_can_ask_to_be_brought_up_to_date() {
    let dirty = |code: &str, result: &str| field(code, result).replacen("\"begin\"", "\"begin\" w:dirty=\"true\"", 1);
    let simple = format!("<w:fldSimple w:instr=\" SEQ Figure \" w:dirty=\"1\">{}</w:fldSimple>", t("?"));
    let mut s = open(&(p(&(t("Figure ") + &simple)) + &p(&dirty("SEQ Figure", "?")) + &p(&dirty("DATE", "today"))));
    assert!(s.asks_for_update() && !s.modified());
    s.renew().unwrap();
    assert_eq!(text(&s), ["Figure 1", "2", "today"]);
    assert!(!s.asks_for_update() && s.modified());
    // Only what was done is done with.
    assert_eq!(saved(&s).matches("dirty").count(), 1, "{}", saved(&s));
    s.undo().unwrap();
    assert!(s.asks_for_update() && !s.can_undo());
    assert_eq!(text(&s), ["Figure ?", "?", "today"]);

    let asking = |body: &str, on: &str| {
        let mut file = Package::read(&document(body).save().unwrap()).unwrap();
        let xml = String::from_utf8(file.get("word/settings.xml").unwrap().to_vec()).unwrap();
        let end = xml.rfind("</w:settings>").unwrap();
        let xml = format!("{}<w:updateFields{on}/>{}", &xml[..end], &xml[end..]);
        file.set("word/settings.xml", xml.into_bytes());
        Session::of(Document::open(&file.write().unwrap()).unwrap(), fonts())
    };
    let settings = |s: &Session| part(s, "word/settings.xml");
    let mut s = asking(&(figure("one", 7) + &p(&field("DATE", "today")) + &p(&field("PAGE", "1"))), "");
    assert!(s.asks_for_update());
    s.renew().unwrap();
    assert_eq!(text(&s), ["Figure 1", "today", "1"]);
    assert!(!s.asks_for_update());
    assert!(!settings(&s).contains("updateFields") && settings(&s).contains("w:compat"), "{}", settings(&s));
    // Another program can still see what is left for it.
    assert_eq!(saved(&s).matches("dirty=\"true\"").count(), 1);
    assert!(saved(&s).contains("<fldChar fldCharType=\"begin\" dirty=\"true\"/><instrText>DATE"), "{}", saved(&s));
    s.undo().unwrap();
    assert!(settings(&s).contains("updateFields"));
    // There is nothing to ask about here.
    assert!(!asking(&figure("one", 7), " w:val=\"false\"").asks_for_update());
    assert!(!asking(&p(&field("DATE", "today")), "").asks_for_update());
    assert!(!open(&p(&dirty("DATE", "today"))).asks_for_update());
}
