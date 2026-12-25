//! Citing sources, and what the document knows about them.
mod util;
use util::*;
use write_cite::Cite;
use write_doc::{CiteStyle, Contents, Listed, NoteKind, Pos, Wrapping};
use write_session::{Error, Motion, NewPicture, Session};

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
    // One that has only what cannot be read tells what that is.
    let told = s.import_sources(b"@book{x, title = ").unwrap();
    assert_eq!((told.new, told.known, told.bad), (0, 0, vec!["x".to_string()]));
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
    let mine = style("whatever", None);
    s.use_own_cite_style(MINE, &mine).unwrap();
    assert_eq!(text(&s), "Birds [The Raven]");
    assert!(matches!(s.use_own_cite_style("<x/>", &mine), Err(Error::Edit(_))));
    s.undo().unwrap();
    assert_eq!(text(&s), "Birds [1]");
    // One for notes puts them where one wants them, all in one step.
    let notes = MINE.replace("in-text", "note");
    s.use_own_cite_style(&notes, &style("whatever", Some(NoteKind::End))).unwrap();
    assert_eq!((s.notes(NoteKind::Foot).len(), s.notes(NoteKind::End).len()), (0, 1));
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

#[test]
fn styles_can_be_tried_and_may_be_unknown() {
    let said = |runs: &[write_cite::Run]| runs.iter().map(|r| r.text.as_str()).collect::<String>();
    let mut s = open(&p("Birds fly ."));
    let apa = s.try_cite_style(&s.cite_style_or_usual(), None).unwrap();
    assert_eq!(said(&apa.citation), "(Darwin, 1859; Watson & Crick, 1953)");
    assert_eq!(apa.entries.len(), 3);
    s.import_sources(BIB.as_bytes()).unwrap();
    let raven = key(&s, "The Raven");
    // The own sources come before those that everybody knows.
    let apa = s.try_cite_style(&s.cite_style_or_usual(), None).unwrap();
    assert_eq!(said(&apa.citation), "(Lee, 1960; Poe, 1845)");
    let mine = s.try_cite_style(&style("mine", None), Some(MINE)).unwrap();
    assert_ne!(mine.citation, apa.citation);
    assert_eq!(s.try_cite_style(&style("nobody-has-this", None), None), None);
    go(&mut s, 0, 10);
    let page = Cite { locator: Some("7".into()), ..Cite::of(&raven) };
    assert_eq!(said(&s.preview_citation(std::slice::from_ref(&page))), "(Poe, 1845, p. 7)");
    let data = s.sources().into_iter().find(|k| k.key == raven).unwrap().data;
    assert_eq!(said(&s.preview_source(&data)), "Poe, E. A. (1845). The Raven. Wiley.");
    assert_eq!((s.cite_style(), s.unknown_cite_style()), (None, None));
    // One that Write does not have can't say what a new citation says.
    s.set_cite_style(&style("nobody-has-this", None)).unwrap();
    assert_eq!(s.unknown_cite_style().as_deref(), Some("nobody-has-this"));
    assert!(matches!(s.cite(std::slice::from_ref(&page)), Err(Error::NoStyle(n)) if n == "nobody-has-this"));
    assert!(matches!(s.insert_source_list(None), Err(Error::NoStyle(_))));
    assert_eq!(text(&s), "Birds fly .");
    assert!(s.preview_citation(&[page]).is_empty());
}

#[test]
fn text_from_another_document_cites_the_same_works() {
    let other = |bib: &str| {
        let mut s = open(&p("They fly "));
        s.import_sources(bib.as_bytes()).unwrap();
        go(&mut s, 0, 9);
        s.cite(&[Cite::of(&s.sources()[0].key)]).unwrap();
        select(&mut s, (0, 0), (0, usize::MAX));
        s.copy().unwrap()
    };
    let mut s = open(&(p("Birds ") + &p("") + &p("") + &p("End")));
    s.import_sources(BIB.as_bytes()).unwrap();
    go(&mut s, 0, 6);
    s.cite(&[Cite::of(&key(&s, "The Raven"))]).unwrap();
    go(&mut s, 2, 0);
    s.insert_source_list(None).unwrap();
    // The same one, as somebody else wrote it down.
    go(&mut s, 1, 0);
    s.paste(&other("@book{p, author = {Poe, E. A.}, title = {The raven}, year = 1845}")).unwrap();
    s.freshen().unwrap();
    let list = "|Poe, E. A. (1845). The Raven. Wiley.|";
    assert_eq!(text(&s), format!("Birds (Poe, 1845)|They fly (Poe, 1845){list}|End"));
    assert_eq!(s.sources().iter().filter(|k| k.cited > 0).map(|k| k.cited).collect::<Vec<_>>(), [2]);
    s.undo().unwrap();
    assert_eq!(text(&s), format!("Birds (Poe, 1845)|{list}|End"));
    // Another one of the same author stays another one.
    go(&mut s, 1, 0);
    s.paste(&other("@book{p, author = {Poe, E. A.}, title = {The Bells}, year = 1849}")).unwrap();
    s.freshen().unwrap();
    assert!(text(&s).starts_with("Birds (Poe, 1845)|They fly (Poe, 1849)|Poe"), "{}", text(&s));
}

#[test]
fn sources_and_styles_that_change_are_seen_at_once() {
    let mut s = open(&(p("Birds ") + &p("") + &p("End")));
    s.import_sources(BIB.as_bytes()).unwrap();
    go(&mut s, 0, 6);
    s.cite(&[Cite::of(&key(&s, "The Raven"))]).unwrap();
    // One that nothing cites stands in the list as well, if the writer wants that.
    let birds = key(&s, "On Birds");
    go(&mut s, 1, 0);
    s.insert_source_list(None).unwrap();
    s.list_source(&birds, Listed::Always).unwrap();
    s.freshen().unwrap();
    let mut data = s.sources().into_iter().find(|k| k.key == birds).unwrap().data;
    data.insert("title".into(), "On Fish".into());
    s.put_source(Some(&birds), &data).unwrap();
    s.freshen().unwrap();
    assert!(text(&s).contains("On Fish") && !text(&s).contains("On Birds"), "{}", text(&s));
    // A style of one's own that is loaded again after it was changed.
    let mine = style("mine", None);
    s.use_own_cite_style(MINE, &mine).unwrap();
    s.freshen().unwrap();
    let before = text(&s);
    let other = MINE.replacen("prefix=\"[\"", "prefix=\"{\"", 1);
    assert_ne!(other, MINE);
    s.use_own_cite_style(&other, &mine).unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s), before.replacen('[', "{", 1));
}

#[test]
fn bookmarks_get_no_fields_beside_them() {
    let mut s = open(&p("Birds "));
    s.set_cite_style(&style("apa", None)).unwrap();
    s.import_sources(BIB.as_bytes()).unwrap();
    let mut s = changed(&s, "docProps/custom.xml", |xml, _| {
        xml.replace("value=\"Field", "value=\"Bookmark").replace("value=&quot;Field", "value=&quot;Bookmark")
    });
    go(&mut s, 0, 6);
    let raven = key(&s, "The Raven");
    assert!(matches!(s.cite(&[Cite::of(&raven)]), Err(Error::Bookmarks)));
    assert!(matches!(s.insert_source_list(None), Err(Error::Bookmarks)));
    assert_eq!(text(&s), "Birds ");
}

#[test]
fn what_follows_later_also_does_after_undo() {
    let mut s = open(&(p("Birds ") + &p("Fish ") + &p("End")));
    s.import_sources(BIB.as_bytes()).unwrap();
    s.set_cite_style(&style("ieee", None)).unwrap();
    for (para, title) in [(0, "The Raven"), (1, "On Birds")] {
        let at = s.snapshot().body().paras()[para].len();
        go(&mut s, para, at);
        s.cite(&[Cite::of(&key(&s, title))]).unwrap();
    }
    assert_eq!(text(&s), "Birds [1]|Fish [2]|End");
    let end = s.snapshot().body().paras()[0].len();
    select(&mut s, (0, 0), (0, end));
    s.erase(Motion::Left).unwrap();
    // Before its number could follow, something else happens and brings it up to date.
    assert_eq!(text(&s), "|Fish [2]|End");
    s.set_cite_style(&style("nature", None)).unwrap();
    assert_eq!(text(&s), "|Fish 1|End");
    s.undo().unwrap();
    assert_eq!(text(&s), "|Fish [2]|End");
    s.freshen().unwrap();
    assert_eq!(text(&s), "|Fish [1]|End");
    s.undo().unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s), "Birds [1]|Fish [2]|End");
}

#[test]
fn a_citation_that_waited_for_a_style_does_not_move_the_next() {
    let mut other = open(&p("Birds "));
    other.import_sources(BIB.as_bytes()).unwrap();
    go(&mut other, 0, 6);
    let raven = key(&other, "The Raven");
    other.set_cite_style(&style("ieee", None)).unwrap();
    other.cite(&[Cite::of(&raven)]).unwrap();
    other.select_all();
    let clip = other.copy().unwrap();
    let mut s = open(&p("Fish "));
    s.import_sources(BIB.as_bytes()).unwrap();
    go(&mut s, 0, 0);
    s.paste(&clip).unwrap();
    assert_eq!(text(&s), "Birds [1]Fish ");
    s.go(Motion::End, false);
    s.cite(&[Cite::of(&key(&s, "On Birds"))]).unwrap();
    assert_eq!(text(&s), "Birds (Poe, 1845)Fish (Lee, 1960)");
}

/// What is out of date can lose the paragraph with the caret when it is written anew.
#[test]
fn what_takes_no_citation_does_not_get_one_when_it_is_brought_up_to_date() {
    let toc = "<w:p><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>TOC \\u</w:instrText></w:r>\
        <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>old</w:t></w:r></w:p><w:p><w:r><w:t>older</w:t></w:r></w:p>\
        <w:p><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>";
    let mut s =
        open(&(p("Birds") + toc + "<w:p><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr><w:r><w:t>One</w:t></w:r></w:p>"));
    s.import_sources(BIB.as_bytes()).unwrap();
    go(&mut s, 0, 5);
    s.input(" sing").unwrap();
    go(&mut s, 2, 5);
    assert!(!s.can_cite());
    assert!(s.cite(&[Cite::of(&key(&s, "On Birds"))]).is_err());
    s.freshen().unwrap();
    assert_eq!(text(&s), "Birds sing|One\t1||One");
}

#[test]
fn a_list_of_sources_takes_neither_citations_nor_another_list() {
    let mut s = open(&(p("Birds ") + &p("Fish")));
    s.import_sources(BIB.as_bytes()).unwrap();
    for (para, title) in [(0, "The Raven"), (1, "On Birds")] {
        let at = s.snapshot().body().paras()[para].len();
        go(&mut s, para, at);
        s.cite(&[Cite::of(&key(&s, title))]).unwrap();
    }
    s.insert_source_list(None).unwrap();
    let whole = text(&s);
    assert_eq!(whole.matches('|').count(), 4, "{whole}");
    for (para, at) in [(2, 0), (2, 3), (3, 0), (3, 3)] {
        go(&mut s, para, at);
        assert!(!s.can_cite() && !s.takes_contents(), "{para} {at}");
        s.insert_source_list(None).unwrap();
        assert!(s.cite(&[Cite::of(&key(&s, "On Birds"))]).is_err());
        assert_eq!(text(&s), whole);
    }
    // Below it there is place for both.
    go(&mut s, 4, 0);
    assert!(s.can_cite() && s.takes_contents());
    s.cite(&[Cite::of(&key(&s, "On Birds"))]).unwrap();
    s.renew_citations().unwrap();
    assert_eq!(text(&s), whole + "(Lee, 1960)");
}

/// The paragraph would be split there, and with it the citation.
#[test]
fn no_list_goes_into_the_midst_of_a_citation() {
    let mut s = open(&(p("some words") + &p("last")));
    s.import_sources(BIB.as_bytes()).unwrap();
    go(&mut s, 0, 5);
    let raven = key(&s, "The Raven");
    s.cite(&[Cite::of(&raven)]).unwrap();
    s.go(Motion::Left, false);
    s.go(Motion::Left, false);
    assert!(matches!(s.insert_contents(&Contents::headings(3), true), Err(Error::Told)));
    assert!(matches!(s.insert_source_list(None), Err(Error::Told)));
    assert_eq!(text(&s), "some (Poe, 1845)words|last");
    // Right behind it they can go.
    s.go(Motion::Right, false);
    s.go(Motion::Right, false);
    s.insert_source_list(None).unwrap();
    assert_eq!(text(&s), "some (Poe, 1845)|Poe, E. A. (1845). The Raven. Wiley.||words|last");
}

/// Such a picture is no text, so a citation goes where that is held. Here that is still in the list.
#[test]
fn a_floating_picture_beside_a_list_takes_no_citation() {
    let mut s = open(&(p("some words") + &p("last")));
    s.import_sources(BIB.as_bytes()).unwrap();
    let raven = key(&s, "The Raven");
    go(&mut s, 0, 0);
    s.insert_pictures(&[NewPicture::of(png_bytes(6, 8)).unwrap()]).unwrap();
    s.wrap_picture(Wrapping::Square).unwrap();
    s.insert_source_list(None).unwrap();
    s.go(Motion::Left, false);
    s.erase(Motion::Right).unwrap();
    let held = s.snapshot().body().paras()[0].clone();
    let at = held.spans().find(|(_, r)| r.obj.as_ref().is_some_and(|o| o.name() == "w:drawing")).unwrap().0;
    s.take_picture(Pos { para: held.id, at });
    assert!(!s.can_cite() && !s.can_note());
    assert!(matches!(s.cite(&[Cite::of(&raven)]), Err(Error::NoCitation)));
}

/// A citation as Zotero writes it, with something else in its text.
fn cited(shown: &str) -> String {
    let code = r#" ADDIN ZOTERO_ITEM CSL_CITATION {"citationItems":[{"id":1,"itemData":{"id":1,"type":"book","title":"Tales"}}]} "#;
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = format!("<w:r><w:instrText xml:space=\"preserve\">{code}</w:instrText></w:r>");
    mark("begin") + &code + &mark("separate") + shown + &mark("end")
}

#[test]
fn a_citation_in_the_text_of_another_goes_with_that() {
    let r = |t: &str| format!("<w:r><w:t>{t}</w:t></w:r>");
    let mut s =
        open(&format!("<w:p>{}{}{}</w:p>", r("See"), cited(&(r("(one") + &cited(&r("two")) + &r(")"))), r(".")));
    assert_eq!(s.snapshot().citations().len(), 1);
    s.set_cite_style(&style("chicago-notes-bibliography", None)).unwrap();
    assert_eq!((text(&s).as_str(), s.snapshot().citations().len()), ("See.", 1));
}

#[test]
fn nothing_is_cited_within_a_citation() {
    let mut s = open(&(p("Birds") + &format!("<w:p>{}</w:p>", cited("<w:r><w:t>(Tales)</w:t></w:r>"))));
    let tales = key(&s, "Tales");
    // The style that it waits for comes with the first one that is put here.
    s.go(Motion::End, false);
    s.go(Motion::Left, false);
    s.go(Motion::Left, false);
    assert!(s.is_at_citation() && !s.can_cite());
    assert!(matches!(s.cite(&[Cite::of(&tales)]), Err(Error::NoCitation)));
    go(&mut s, 0, 5);
    s.cite(&[Cite::of(&tales)]).unwrap();
    assert_eq!(s.snapshot().citations().len(), 2);
}
