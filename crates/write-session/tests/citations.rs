//! Citing sources, and what the document knows about them.
mod util;
use util::*;
use write_cite::Cite;
use write_doc::{CiteStyle, NoteKind};
use write_session::{Error, Motion, Session};

const BIB: &str = r#"
@book{poe, author = {Edgar Allan Poe}, title = {The Raven}, year = 1845, publisher = {Wiley}}
@article{lee, author = {Harper Lee}, title = {On Birds}, journal = {Nature}, volume = 4, year = 1960, doi = {10.1000/ABC}}
@article{broken, title = "#;

fn text(s: &Session) -> String {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("|")
}

fn key(s: &Session, title: &str) -> String {
    s.sources().into_iter().find(|k| k.data["title"] == title).unwrap().key
}

fn style(id: &str, notes: Option<NoteKind>) -> CiteStyle {
    CiteStyle { id: format!("http://www.zotero.org/styles/{id}"), language: "en-US".into(), notes }
}

fn go(s: &mut Session, para: usize, at: usize) {
    select(s, (para, at), (para, at));
}

#[test]
fn sources_from_a_file_come_once() {
    let mut s = open(&p("Birds"));
    let told = s.import_sources(BIB.as_bytes()).unwrap();
    assert_eq!((told.new, told.known, told.bad.len()), (2, 0, 1));
    // The same work, by its number or by its author, title and year.
    let again = "TY  - JOUR\nAU  - Lee, H.\nTI  - On birds: a study\nDO  - https://doi.org/10.1000/abc\nER  - \n\
                 TY  - BOOK\nAU  - Poe, E. A.\nTI  - the raven.\nPY  - 1845\nER  - \n\
                 TY  - BOOK\nAU  - Poe, E. A.\nTI  - The raven\nPY  - 1900\nER  - \n";
    let told = s.import_sources(again.as_bytes()).unwrap();
    assert_eq!((told.new, told.known), (1, 2));
    assert_eq!(s.sources().len(), 3);
    s.undo().unwrap();
    assert_eq!(s.sources().len(), 2);
    assert!(matches!(s.import_sources(b"nothing here"), Err(Error::NoSources)));
    let missing = s.import_sources(b"@book{x, title = ");
    assert!(matches!(missing, Err(Error::NoSources)));
}

#[test]
fn citing_goes_on_in_the_text() {
    let mut s = open(&(p("Birds fly .") + &p("End")));
    s.import_sources(BIB.as_bytes()).unwrap();
    let (raven, birds) = (key(&s, "The Raven"), key(&s, "On Birds"));
    assert_eq!(s.cite_style(), None);
    go(&mut s, 0, 10);
    // Without a style it is one that most know.
    s.cite(&[Cite::of(&raven)]).unwrap();
    assert_eq!(text(&s), "Birds fly (Poe, 1845).|End");
    assert_eq!(s.cite_style().map(|s| s.id), Some("http://www.zotero.org/styles/apa".into()));
    s.input(",").unwrap();
    assert_eq!(text(&s), "Birds fly (Poe, 1845),.|End");
    s.undo().unwrap();
    // The caret beside one is at that one.
    let here = s.citation_here().unwrap();
    assert_eq!(here.citation.cites, [Cite::of(&raven)]);
    s.change_citation(&here, &[Cite::of(&raven), Cite::of(&birds)]).unwrap();
    assert_eq!(text(&s), "Birds fly (Lee, 1960; Poe, 1845).|End");
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(text(&s), "Birds fly .|End");
    assert_eq!(s.cite_style(), None);
    assert!(s.citation_here().is_none());
}

#[test]
fn a_style_with_notes_puts_them_there() {
    let mut s = open(&(p("Birds fly.") + &p("End")));
    s.import_sources(BIB.as_bytes()).unwrap();
    s.set_cite_style(&style("chicago-notes-bibliography", None)).unwrap();
    // It is known that this one needs notes.
    assert_eq!(s.cite_style().unwrap().notes, Some(NoteKind::Foot));
    go(&mut s, 0, 10);
    s.cite(&[Cite::of(&key(&s, "The Raven"))]).unwrap();
    let note = s.notes(NoteKind::Foot).pop().unwrap();
    let said = |s: &Session| s.snapshot().note(&note).unwrap().paras()[0].plain();
    assert_eq!(said(&s), " Edgar Allan Poe, The Raven (Wiley, 1845).");
    s.input(" Yes.").unwrap();
    assert_eq!(text(&s), "Birds fly. Yes.|End");
    // In a note there is no other note.
    s.go_to_note(&note, true);
    s.go(Motion::End, false);
    s.input(" Also ").unwrap();
    s.cite(&[Cite::of(&key(&s, "On Birds"))]).unwrap();
    assert_eq!(
        said(&s),
        " Edgar Allan Poe, The Raven (Wiley, 1845). Also Harper Lee, “On Birds,” Nature 4 (1960), https://doi.org/10.1000/ABC."
    );
    assert_eq!(s.notes(NoteKind::Foot).len(), 1);
    // At the mark of a note one is at what it cites, if that is one alone.
    s.undo().unwrap();
    s.go_to_note(&note, false);
    assert!(s.citation_here().is_some());
}

#[test]
fn the_list_comes_with_a_title_that_the_contents_know() {
    let mut s = open(&(p("Birds ") + &p("") + &p("End")));
    s.import_sources(BIB.as_bytes()).unwrap();
    go(&mut s, 0, 6);
    s.cite(&[Cite::of(&key(&s, "On Birds"))]).unwrap();
    go(&mut s, 1, 0);
    s.insert_source_list(Some("References")).unwrap();
    assert_eq!(
        text(&s),
        "Birds (Lee, 1960)|References|Lee, H. (1960). On Birds. Nature, 4. https://doi.org/10.1000/ABC||End"
    );
    assert_eq!(s.headings().iter().map(|h| h.text.to_string()).collect::<Vec<_>>(), ["References"]);
    s.undo().unwrap();
    assert_eq!(text(&s), "Birds (Lee, 1960)||End");
}

#[test]
fn a_source_goes_when_nothing_cites_it() {
    let mut s = open(&p("Birds "));
    s.import_sources(BIB.as_bytes()).unwrap();
    let (raven, birds) = (key(&s, "The Raven"), key(&s, "On Birds"));
    go(&mut s, 0, 6);
    s.cite(&[Cite::of(&raven)]).unwrap();
    s.remove_source(&birds).unwrap();
    assert!(matches!(s.remove_source(&raven), Err(Error::Cited)));
    assert_eq!(s.sources().len(), 1);
    let mut data = s.sources()[0].data.clone();
    data["title"] = "The Crow".into();
    data["issued"] = serde_json::json!({"date-parts": [[1846]]});
    s.put_source(Some(&raven), &data).unwrap();
    assert_eq!(text(&s), "Birds (Poe, 1846)");
    let new = s.put_source(None, &data).unwrap();
    assert_eq!(s.sources().iter().map(|k| k.cited).collect::<Vec<_>>(), [1, 0]);
    assert_ne!(new, raven);
}

#[test]
fn it_is_told_where_one_can_cite() {
    let mut s = open(&p("Birds"));
    s.import_sources(BIB.as_bytes()).unwrap();
    assert!(s.can_cite());
    s.enter_margin(0, false).unwrap();
    assert!(!s.can_cite());
    assert!(s.cite(&[Cite::of(&key(&s, "The Raven"))]).is_err());
    s.leave_margin().unwrap();
    // Behind what is selected.
    select(&mut s, (0, 0), (0, 5));
    s.cite(&[Cite::of(&key(&s, "The Raven"))]).unwrap();
    assert_eq!(text(&s), "Birds(Poe, 1845)");
}

const MINE: &str = r#"<style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0"><info><title>Mine</title>
<id>http://example.org/mine</id></info><citation><layout prefix="["  suffix="]"><text variable="title"/></layout></citation></style>"#;

#[test]
fn another_style_is_used_at_once() {
    let mut s = open(&p("Birds "));
    s.import_sources(BIB.as_bytes()).unwrap();
    go(&mut s, 0, 6);
    s.cite(&[Cite::of(&key(&s, "The Raven"))]).unwrap();
    s.set_cite_style(&style("ieee", None)).unwrap();
    assert_eq!(text(&s), "Birds [1]");
    s.use_own_cite_style(MINE).unwrap();
    assert_eq!(text(&s), "Birds [The Raven]");
    assert!(matches!(s.use_own_cite_style("<x/>"), Err(Error::Edit(_))));
    s.undo().unwrap();
    assert_eq!(text(&s), "Birds [1]");
}

#[test]
fn an_entry_does_not_leave_the_list() {
    let mut s = open(&(p("Birds ") + &p("") + &p("End")));
    s.import_sources(BIB.as_bytes()).unwrap();
    go(&mut s, 0, 6);
    s.cite(&[Cite::of(&key(&s, "On Birds")), Cite::of(&key(&s, "The Raven"))]).unwrap();
    go(&mut s, 1, 0);
    s.insert_source_list(None).unwrap();
    let was = text(&s);
    for (n, down) in [(1, true), (1, false), (2, true), (2, false)] {
        go(&mut s, n, 3);
        assert!(matches!(s.move_paras(down), Err(Error::HalfField)), "{n} {down}");
        assert_eq!(text(&s), was);
    }
}

/// The caret is in a new note also when a list of sources before it is written anew at once.
#[test]
fn a_new_note_has_the_caret() {
    let mut s = open(&(p("Birds ") + &p("some text")));
    s.import_sources(BIB.as_bytes()).unwrap();
    go(&mut s, 0, 6);
    s.cite(&[Cite::of(&key(&s, "On Birds"))]).unwrap();
    s.insert_note(NoteKind::Foot, None).unwrap();
    assert_eq!(s.note_here().map(|n| n.kind), Some(NoteKind::Foot));
}
