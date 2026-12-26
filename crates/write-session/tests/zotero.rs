//! Working on citations with a Zotero that runs on the same computer.
mod util;
#[path = "util/zotero.rs"]
mod zotero;
use serde_json::{Value, json};
use util::*;
use write_doc::{Answers, CiteStyle, Errand, NoteKind, Turn, package::Package};
use write_session::{Error, Session};
use zotero::{Cancelled, Doing, Zotero, citation, item};

const APA: &str = "http://www.zotero.org/styles/apa";
const NOTES: &str = "http://www.zotero.org/styles/chicago-notes-bibliography";
/// A style that nobody but this writer has.
const OWN: &str = "http://example.org/styles/our-faculty";

fn text(s: &Session) -> String {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("|")
}

fn part(s: &Session, name: &str) -> String {
    let package = Package::read(&s.draft().save().unwrap()).unwrap();
    String::from_utf8(package.get(name).unwrap().to_vec()).unwrap()
}

fn go(s: &mut Session, para: usize, at: usize) {
    select(s, (para, at), (para, at));
}

/// Asks the stand-in for something and lets it work on the document. Questions get their first answer.
fn ask(s: &mut Session, errand: Errand, doing: Doing) -> Vec<String> {
    let mut talk = s.talk_with_zotero(errand).unwrap();
    let (mut asked, mut done) = (Vec::new(), false);
    let mut hear = |said: Value| match talk.hear(&said) {
        Turn::Say(answer) => answer,
        Turn::Front | Turn::Show(_) => Value::Null,
        Turn::Ask { text, answers } => {
            asked.push(text);
            answers.all()[0].1.into()
        }
        Turn::Done => {
            done = true;
            Value::Null
        }
    };
    Zotero::run(&mut hear, doing);
    assert!(done);
    s.heed_zotero(&talk).unwrap();
    asked
}

fn codes(s: &Session) -> Vec<String> {
    let xml = part(s, "word/document.xml");
    let codes = xml.split("<w:instrText").skip(1).map(|c| c.split_once('>').unwrap().1.split_once('<').unwrap().0);
    codes
        .map(|c| c.trim().replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
        .collect()
}

#[test]
fn a_new_citation_is_one_step() {
    let mut s = open(&(p("Birds fly .") + &p("End")));
    go(&mut s, 0, 10);
    ask(&mut s, Errand::Cite, &mut |z| {
        assert_eq!(z.style, None);
        z.with_style(APA, 0);
        z.cite(&[item(1, "Poe", "The Raven", 1845)], "(Poe, 1845)", "(Poe, 1845)");
        Ok(())
    });
    assert_eq!(text(&s), "Birds fly (Poe, 1845).|End");
    let code = &codes(&s)[0];
    assert!(code.starts_with("ADDIN ZOTERO_ITEM CSL_CITATION {"), "{code}");
    assert!(code.contains("http://zotero.org/users/1/items/ITEM1"), "{code}");
    // Word finds the preferences that Zotero has for it.
    let custom = part(&s, "docProps/custom.xml");
    assert!(custom.contains("ZOTERO_PREF_1") && custom.contains("Field") && !custom.contains("Http"), "{custom}");
    // The text goes on behind it.
    s.input("!").unwrap();
    assert_eq!(text(&s), "Birds fly (Poe, 1845)!.|End");
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(text(&s), "Birds fly .|End");
    assert!(!s.modified());
}

#[test]
fn a_citation_at_the_caret_changes() {
    let mut s = open(&p("Birds fly ."));
    go(&mut s, 0, 10);
    ask(&mut s, Errand::Cite, &mut |z| {
        z.with_style(APA, 0);
        z.cite(&[item(1, "Poe", "The Raven", 1845)], "(Poe, 1845)", "(Poe, 1845)");
        Ok(())
    });
    let both = [item(1, "Poe", "The Raven", 1845), item(2, "Lee", "On Birds", 1960)];
    ask(&mut s, Errand::Cite, &mut |z| {
        assert_eq!(z.style, Some((APA.into(), 0)));
        let field = z.cite(&both, "(Lee, 1960; Poe, 1845)", "(Lee, 1960; Poe, 1845)");
        // It hears the texts in its own form, so that it sees that they are up to date.
        assert!(field["code"].as_str().unwrap().contains(r#""formattedCitation":"(Poe, 1845)""#), "{field}");
        assert_eq!((&field["text"], &field["noteIndex"]), (&json!("(Poe, 1845)"), &json!(0)));
        assert_eq!(z.fields().len(), 1);
        Ok(())
    });
    assert_eq!(text(&s), "Birds fly (Lee, 1960; Poe, 1845).");
    assert_eq!(s.sources().len(), 2);
}

#[test]
fn a_window_that_was_closed_changes_nothing() {
    let mut s = open(&p("Birds fly ."));
    go(&mut s, 0, 10);
    ask(&mut s, Errand::Cite, &mut |z| {
        // The one for the style.
        let _ = z;
        Err(Cancelled)
    });
    assert!(!s.modified());
    ask(&mut s, Errand::Cite, &mut |z| {
        z.with_style(APA, 0);
        let new = z.field(true);
        z.say("Field.delete", &["write".into(), new["id"].clone()]);
        assert!(z.fields().is_empty());
        Err(Cancelled)
    });
    assert_eq!((text(&s).as_str(), codes(&s).len()), ("Birds fly .", 0));
    // What was chosen before that stays.
    assert_eq!(s.cite_style().unwrap().id, APA);
    let before = part(&s, "docProps/custom.xml");
    s.undo().unwrap();
    s.redo().unwrap();
    ask(&mut s, Errand::Cite, &mut |_| Err(Cancelled));
    assert_eq!(part(&s, "docProps/custom.xml"), before);
}

#[test]
fn a_style_with_notes_gets_them() {
    let mut s = open(&(p("One.") + &p("Two.") + &p("Three.")));
    for para in [2, 0] {
        go(&mut s, para, 4);
        ask(&mut s, Errand::Cite, &mut |z| {
            z.with_style(NOTES, 1);
            let raven = item(1, "Poe", "The Raven", 1845);
            let field = z.cite(&[raven], "A. Poe, <i>The Raven</i> (Wiley, 1845).", "A. Poe, The Raven (Wiley, 1845).");
            assert_eq!(field["noteIndex"], 1);
            let numbers: Vec<Value> = z.fields().iter().map(|f| f["noteIndex"].clone()).collect();
            assert_eq!(numbers, if para == 2 { vec![json!(1)] } else { vec![json!(1), json!(2)] });
            Ok(())
        });
    }
    let notes: Vec<String> = s.notes(NoteKind::Foot).into_iter().filter_map(|n| s.snapshot().note_says(&n)).collect();
    // The second one is short, and that is what the style of the document says.
    assert_eq!(notes, ["A. Poe, The Raven (Wiley, 1845).", "Poe, The Raven."]);
    assert!(part(&s, "word/footnotes.xml").contains("<w:i/>"));
}

#[test]
fn a_style_that_only_zotero_has_is_no_trouble() {
    let mut s = open(&(p("Birds fly .") + &p("")));
    go(&mut s, 0, 10);
    ask(&mut s, Errand::Cite, &mut |z| {
        z.with_style(OWN, 0);
        z.cite(&[item(1, "Poe", "The Raven", 1845)], "[<b>Poe</b> 45]", "[Poe 45]");
        Ok(())
    });
    assert_eq!(text(&s), "Birds fly [Poe 45].|");
    go(&mut s, 1, 0);
    ask(&mut s, Errand::Sources, &mut |z| {
        z.list(
            "<div class=\"csl-bib-body\">\n  <div class=\"csl-entry\">Lee, <i>Birds</i></div>\n  \
             <div class=\"csl-entry\">Poe, Raven</div>\n</div>",
        );
        Ok(())
    });
    assert_eq!(text(&s), "Birds fly [Poe 45].|Lee, Birds|Poe, Raven|");
    let body = part(&s, "word/document.xml");
    assert!(body.contains("<w:b/>") && body.contains("<w:i/>"), "{body}");
    let styles = part(&s, "word/styles.xml");
    let list = styles.split("<w:style ").find(|s| s.contains("\"Bibliography\"")).unwrap();
    assert!(list.contains("w:hanging=\"720\"") && list.contains("w:line=\"480\""), "{list}");
    assert!(codes(&s)[1].starts_with("ADDIN ZOTERO_BIBL {"));
    // Typing beside it leaves it as it is.
    go(&mut s, 0, 0);
    s.input("x").unwrap();
    assert_eq!(text(&s), "xBirds fly [Poe 45].|Lee, Birds|Poe, Raven|");
    // The list can get other entries.
    ask(&mut s, Errand::Refresh, &mut |z| {
        z.list("<div class=\"csl-bib-body\">\n  <div class=\"csl-entry\">Poe, Raven</div>\n</div>");
        Ok(())
    });
    assert_eq!(text(&s), "xBirds fly [Poe 45].|Poe, Raven|");
}

#[test]
fn citations_move_when_the_style_does() {
    let mut s = open(&(p("Birds fly .") + &p("Fish swim .")));
    for (para, at) in [(0, 10), (1, 10)] {
        go(&mut s, para, at);
        ask(&mut s, Errand::Cite, &mut |z| {
            z.with_style(APA, 0);
            z.cite(&[item(1, "Poe", "The Raven", 1845)], "(Poe, 1845)", "(Poe, 1845)");
            Ok(())
        });
    }
    ask(&mut s, Errand::Style, &mut |z| {
        z.style = Some((NOTES.into(), 2));
        let ids: Vec<Value> = z.fields().iter().map(|f| f["id"].clone()).collect();
        z.say("Document.convert", &["write".into(), ids.into(), "Http".into(), json!([2, 2]), 2.into()]);
        let numbers: Vec<Value> = z.fields().iter().map(|f| f["noteIndex"].clone()).collect();
        assert_eq!(numbers, [1, 2]);
        Ok(())
    });
    assert_eq!(text(&s), "Birds fly.\u{fffc}|Fish swim.\u{fffc}".replace('\u{fffc}', ""));
    let notes: Vec<String> = s.notes(NoteKind::End).into_iter().filter_map(|n| s.snapshot().note_says(&n)).collect();
    assert_eq!(notes, ["A. Poe, The Raven (Wiley, 1845).", "Poe, The Raven."]);
    ask(&mut s, Errand::Style, &mut |z| {
        z.style = Some((APA.into(), 0));
        let ids: Vec<Value> = z.fields().iter().map(|f| f["id"].clone()).collect();
        z.say("Document.convert", &["write".into(), ids.into(), "Http".into(), json!([0, 0]), 2.into()]);
        let numbers: Vec<Value> = z.fields().iter().map(|f| f["noteIndex"].clone()).collect();
        assert_eq!(numbers, [0, 0]);
        Ok(())
    });
    assert_eq!(text(&s), "Birds fly (Poe, 1845).|Fish swim (Poe, 1845).");
}

#[test]
fn a_list_goes_between_paragraphs() {
    let mut s = open(&(p("Birds fly .") + &p("End")));
    go(&mut s, 0, 10);
    ask(&mut s, Errand::Cite, &mut |z| {
        z.with_style(APA, 0);
        z.cite(&[item(1, "Poe", "The Raven", 1845)], "(Poe, 1845)", "(Poe, 1845)");
        Ok(())
    });
    // The caret is at the citation, and that is not what gets replaced.
    ask(&mut s, Errand::Sources, &mut |z| {
        z.list("<div class=\"csl-bib-body\"><div class=\"csl-entry\">Poe</div></div>");
        Ok(())
    });
    assert_eq!(text(&s), "Birds fly (Poe, 1845)|Poe, A. (1845). The Raven. Wiley.||.|End");
    assert!(s.has_source_list());
}

#[test]
fn a_text_of_the_writer_can_go() {
    let mut s = open(&p("Birds fly ."));
    go(&mut s, 0, 10);
    let raven = [item(1, "Poe", "The Raven", 1845)];
    let apa = "(Poe, 1845)";
    ask(&mut s, Errand::Cite, &mut |z| {
        z.with_style(APA, 0);
        z.cite(&raven, apa, apa);
        Ok(())
    });
    // It kept what somebody typed in another program.
    let typed = citation(&raven, apa, apa).replace("\"noteIndex\":0", "\"noteIndex\":0,\"dontUpdate\":true");
    ask(&mut s, Errand::Refresh, &mut |z| {
        let field = z.fields().remove(0);
        z.set(&field["id"], "see Poe", &typed);
        Ok(())
    });
    assert_eq!(text(&s), "Birds fly see Poe.");
    select(&mut s, (0, 14), (0, 14));
    assert!(s.citation_here().unwrap().own);
    // Zotero asks whether to keep it. This writer does not want to.
    ask(&mut s, Errand::Refresh, &mut |z| {
        let field = z.fields().remove(0);
        assert_eq!(field["text"], "see Poe");
        z.say("Field.select", &["write".into(), field["id"].clone()]);
        let args = ["write".into(), "You have modified this citation.".into(), 2.into(), 2.into()];
        assert_eq!(z.say("Document.displayAlert", &args), 1);
        z.set(&field["id"], apa, &citation(&raven, apa, apa));
        Ok(())
    });
    assert_eq!(text(&s), "Birds fly (Poe, 1845).");
    assert!(!s.citation_here().unwrap().own);
}

#[test]
fn fields_that_go_leave_their_text_or_not() {
    let mut s = open(&p("Birds fly ."));
    go(&mut s, 0, 10);
    let raven = [item(1, "Poe", "The Raven", 1845)];
    ask(&mut s, Errand::Cite, &mut |z| {
        z.with_style(APA, 0);
        z.cite(&raven, "(Poe, 1845)", "(Poe, 1845)");
        Ok(())
    });
    ask(&mut s, Errand::Refresh, &mut |z| {
        let field = z.fields().remove(0);
        z.say("Field.removeCode", &["write".into(), field["id"].clone()]);
        Ok(())
    });
    assert_eq!((text(&s).as_str(), codes(&s).len()), ("Birds fly (Poe, 1845).", 0));
    s.undo().unwrap();
    assert_eq!(codes(&s).len(), 1);
    ask(&mut s, Errand::Refresh, &mut |z| {
        let field = z.fields().remove(0);
        z.say("Field.delete", &["write".into(), field["id"].clone()]);
        Ok(())
    });
    assert_eq!((text(&s).as_str(), codes(&s).len()), ("Birds fly .", 0));
}

#[test]
fn zotero_knows_a_document_again() {
    let mut s = open(&(p("Birds fly .") + &p("") + &p("End")));
    go(&mut s, 0, 10);
    let cite = |s: &mut Session, name: &str| {
        let shown = format!("({name}, 1845)");
        ask(s, Errand::Cite, &mut |z| {
            z.with_style(APA, 0);
            z.cite(&[item(1, name, "The Raven", 1845)], &shown, &shown);
            Ok(())
        });
    };
    cite(&mut s, "Poe");
    // The Zotero of another day had another number for its work on the document.
    let session = |name: &str| format!("session id=\"{name}\"");
    let mut s = changed(&s, "docProps/custom.xml", |xml, _| xml.replace(&session("S1"), &session("S0")));
    assert!(part(&s, "docProps/custom.xml").contains(&session("S0")));
    ask(&mut s, Errand::Refresh, &mut |z| {
        // It tells all codes again, also when they are the same.
        let field = z.fields().remove(0);
        z.say("Field.setCode", &["write".into(), field["id"].clone(), field["code"].clone()]);
        Ok(())
    });
    assert!(!s.modified());
    go(&mut s, 1, 0);
    let list = "<div class=\"csl-bib-body\"><div class=\"csl-entry\">Poe, <i>The Raven</i></div></div>";
    ask(&mut s, Errand::Sources, &mut |z| {
        z.list(list);
        Ok(())
    });
    let mut s = changed(&s, "docProps/custom.xml", |xml, _| xml.replace(&session("S1"), &session("S0")));
    ask(&mut s, Errand::Refresh, &mut |z| {
        z.list(list);
        Ok(())
    });
    assert!(!s.modified());
    // Its number is in the codes too. Without it in the document they would be other ones every time.
    go(&mut s, 0, 12);
    cite(&mut s, "Lee");
    let custom = part(&s, "docProps/custom.xml");
    assert!(custom.contains(&session("S1")), "{custom}");
}

#[test]
fn what_write_can_not_do_is_told() {
    let mut s = open(&p("Birds fly ."));
    let mut talk = s.talk_with_zotero(Errand::Cite).unwrap();
    let mut say = |command: &str, args: Value| talk.hear(&json!({ "command": command, "arguments": args }));
    for (command, args) in [
        ("Document.exportDocument", json!(["write"])),
        ("Document.insertText", json!(["write", "<p>x</p>"])),
        ("Field.setCode", json!(["write", "field7", "x"])),
        ("", json!([])),
    ] {
        let Turn::Say(answer) = say(command, args) else { panic!("{command}") };
        assert_eq!(answer["error"], "Alert", "{command}");
    }
    let args = json!(["write", "Gone wrong", 0, 3]);
    let Turn::Ask { text, answers } = say("Document.displayAlert", args) else { panic!() };
    assert_eq!((text.as_str(), answers), ("Gone wrong", Answers::YesNoCancel));
    assert_eq!(answers.all(), [("Yes", 2), ("No", 1), ("Cancel", 0)]);
    assert!(!talk.has_news());
    // Bookmarks stand in for fields in documents that other programs work on too.
    s.set_cite_style(&CiteStyle { id: APA.into(), language: "en-US".into(), notes: None }).unwrap();
    let mut s = changed(&s, "docProps/custom.xml", |xml, _| {
        let new = xml.replace("value=\"Field", "value=\"Bookmark").replace("value=&quot;Field", "value=&quot;Bookmark");
        assert_ne!(new, xml);
        new
    });
    assert!(matches!(s.talk_with_zotero(Errand::Cite), Err(Error::Bookmarks)));
}

#[test]
fn citations_in_boxes_are_told_and_changed() {
    let poe = |year: u32| {
        let shown = format!("(Poe, {year})");
        (citation(&[item(1, "Poe", "The Raven", year)], &shown, &shown), shown)
    };
    let field = |(code, shown): (String, String)| {
        let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
        let code = format!("<w:r><w:instrText xml:space=\"preserve\"> ADDIN ZOTERO_{code} </w:instrText></w:r>");
        let shown = format!("<w:r><w:t>{shown}</w:t></w:r>");
        format!("{}{code}{}{shown}{}", mark("begin"), mark("separate"), mark("end"))
    };
    let content = format!("<w:txbxContent><w:p>{}</w:p></w:txbxContent>", field(poe(1845)));
    let boxed = format!("<w:r><w:pict><v:rect><v:textbox>{content}</v:textbox></v:rect></w:pict></w:r>");
    let body = format!("<w:p>{boxed}<w:r><w:t xml:space=\"preserve\">Birds </w:t></w:r></w:p>") + &p("End");
    let mut s = open(&body);
    go(&mut s, 0, 7);
    ask(&mut s, Errand::Cite, &mut |z| {
        z.with_style(APA, 0);
        z.cite(&[item(1, "Poe", "The Raven", 1845)], "(Poe, 1845)", "(Poe, 1845)");
        Ok(())
    });
    assert_eq!((text(&s).as_str(), codes(&s).len()), ("Birds (Poe, 1845)|End", 2));
    ask(&mut s, Errand::Refresh, &mut |z| {
        let fields = z.fields();
        assert_eq!(fields.iter().map(|f| f["text"].clone()).collect::<Vec<_>>(), ["(Poe, 1845)", "(Poe, 1845)"]);
        for f in fields {
            z.set(&f["id"], &poe(1846).1, &poe(1846).0);
        }
        Ok(())
    });
    assert_eq!(text(&s), "Birds (Poe, 1846)|End");
    assert_eq!(part(&s, "word/document.xml").matches("<w:t>(Poe, 1846)</w:t>").count(), 2);
    assert!(codes(&s).iter().all(|c| c.contains("[[1846]]")), "{:?}", codes(&s));
    // It cannot go into a note, and it goes only with its box.
    ask(&mut s, Errand::Style, &mut |z| {
        z.style = Some((NOTES.into(), 1));
        let ids: Vec<Value> = z.fields().iter().map(|f| f["id"].clone()).collect();
        z.say("Field.delete", &["write".into(), ids[0].clone()]);
        z.say("Document.convert", &["write".into(), ids.into(), "Http".into(), json!([1, 1]), 2.into()]);
        assert_eq!(z.fields().iter().map(|f| f["noteIndex"].clone()).collect::<Vec<_>>(), [0, 1]);
        Ok(())
    });
    assert_eq!(text(&s), "Birds|End");
    assert_eq!(part(&s, "word/document.xml").matches("ZOTERO_ITEM").count(), 1);
    assert_eq!(s.notes(NoteKind::Foot).len(), 1);
}
