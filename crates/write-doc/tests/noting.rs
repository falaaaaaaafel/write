//! Making notes, and what becomes of them when the text that refers to them changes.
mod util;
use util::*;
use write_doc::{Document, NoteKind, NoteLine, NoteOptions, NotePlace, NoteRef, PageChange, Pos, Restart, Selection};

const FOOT: NoteKind = NoteKind::Foot;
const END: NoteKind = NoteKind::End;

/// Puts a note at a place in a paragraph, and text into it.
fn note(d: &mut Document, kind: NoteKind, n: usize, offset: usize, text: &str) {
    let pos = at(d, n, offset);
    d.edit(None, |e| {
        let inside = e.insert_note(pos, kind, None)?;
        e.insert_text(inside, text, None).map(|p| Some(Selection::caret(p)))
    })
    .unwrap();
}

/// The text of the notes of a kind as they come in the text, each with what refers to it in front.
fn notes(d: &Document, kind: NoteKind) -> String {
    let snap = d.snapshot();
    let all = snap.notes();
    let marks = all.marks().iter().filter(|m| m.note.kind == kind);
    let text = |n: &NoteRef| -> Option<String> {
        Some(snap.note(n)?.paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("/"))
    };
    marks.map(|m| text(&m.note).unwrap_or_else(|| "none".into())).collect::<Vec<_>>().join("|")
}

/// How many notes of a kind there are, apart from the lines above them.
fn count(d: &Document, kind: NoteKind) -> usize {
    let xml = part(d, &format!("word/{}s.xml", kind.name()));
    xml.matches(&format!("<w:{} w:id=", kind.name())).count()
}

fn delete(d: &mut Document, from: Pos, to: Pos) {
    d.edit(None, |e| e.delete(from, to).map(|p| Some(Selection::caret(p)))).unwrap();
}

fn select(from: Pos, to: Pos) -> Selection {
    Selection { anchor: from, head: to }
}

#[test]
fn the_first_note_brings_all_that_it_needs() {
    let mut d = open(&p(&t("One two")));
    note(&mut d, FOOT, 0, 3, "Mine");
    let text = part(&d, "word/document.xml");
    let mark = "<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteReference w:id=\"1\"/></w:r>";
    assert!(text.contains(mark), "{text}");
    let all = part(&d, "word/footnotes.xml");
    let line = "<w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>";
    let first =
        format!("<w:footnote w:type=\"separator\" w:id=\"-1\">{line}<w:r><w:separator/></w:r></w:p></w:footnote>");
    assert!(all.contains(&first), "{all}");
    assert!(all.contains("<w:footnote w:type=\"continuationSeparator\" w:id=\"0\">"), "{all}");
    let own = "<w:footnote w:id=\"1\"><w:p><w:pPr><w:pStyle w:val=\"FootnoteText\"/></w:pPr>\
               <w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteRef/></w:r>\
               <w:r><w:t xml:space=\"preserve\"> Mine</w:t></w:r></w:p></w:footnote>";
    assert!(all.contains(own), "{all}");
    // FN-04: Word only knows the lines that the settings tell of.
    let settings = part(&d, "word/settings.xml");
    let told = "<w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr>";
    assert!(settings.contains(told) && settings.find(told) < settings.find("<w:compat>"), "{settings}");
    let styles = part(&d, "word/styles.xml");
    assert!(styles.contains("w:styleId=\"FootnoteText\"") && styles.contains("w:styleId=\"FootnoteReference\""));

    // It opens again as it was, and goes back in one step.
    let again = Document::open(&d.save().unwrap()).unwrap();
    assert_eq!(notes(&again, FOOT), " Mine");
    d.undo().unwrap();
    assert_eq!(text_of_body(&d), "One two");
    assert_eq!(count(&d, FOOT), 0, "nothing refers to it");
    d.redo().unwrap();
    assert_eq!(notes(&d, FOOT), " Mine");
    d.undo().unwrap();
    note(&mut d, FOOT, 0, 7, "Other");
    assert_eq!((notes(&d, FOOT).as_str(), count(&d, FOOT)), (" Other", 1));
    assert_eq!(part(&d, "word/settings.xml"), settings);
}

fn text_of_body(d: &Document) -> String {
    d.snapshot().body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("|")
}

#[test]
fn text_after_a_note_does_not_look_like_its_mark() {
    let mut d = open(&p(&t("One")));
    note(&mut d, END, 0, 3, "Mine");
    insert(&mut d, 0, 4, " two");
    let text = part(&d, "word/document.xml");
    assert!(
        text.contains("<w:endnoteReference w:id=\"1\"/></w:r><w:r><w:t xml:space=\"preserve\"> two</w:t>"),
        "{text}"
    );
}

#[test]
fn a_mark_of_ones_own_stands_in_both_places() {
    let mut d = open(&p(&t("One")));
    let pos = at(&d, 0, 3);
    d.edit(None, |e| e.insert_note(pos, FOOT, Some("*")).map(|p| Some(Selection::caret(p)))).unwrap();
    let text = part(&d, "word/document.xml");
    let mark = "<w:footnoteReference w:customMarkFollows=\"1\" w:id=\"1\"/><w:t>*</w:t></w:r>";
    assert!(text.contains(mark), "{text}");
    let all = part(&d, "word/footnotes.xml");
    assert!(all.contains("<w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:t>*</w:t></w:r>"), "{all}");
}

#[test]
fn a_note_belongs_to_the_text_only() {
    let mut d = open(&p(&t("One")));
    note(&mut d, FOOT, 0, 3, "Mine");
    let inside = d.snapshot().note(&NoteRef { kind: FOOT, id: "1".into() }).unwrap().paras()[0].id;
    let refused = d.edit(None, |e| e.insert_note(Pos { para: inside, at: 1 }, FOOT, None).map(|_| None));
    assert!(refused.is_err());
    assert_eq!(notes(&d, FOOT), " Mine");
}

#[test]
fn a_note_goes_with_what_refers_to_it() {
    let mut d = open(&(p(&t("One two")) + &p(&t("Three")) + &p(&t("Four"))));
    note(&mut d, FOOT, 0, 3, "first");
    note(&mut d, FOOT, 1, 5, "second");
    note(&mut d, END, 2, 4, "end");
    // One letter.
    let (from, to) = (at(&d, 0, 3), at(&d, 0, 4));
    delete(&mut d, from, to);
    assert_eq!((notes(&d, FOOT).as_str(), count(&d, FOOT)), (" second", 1));
    d.undo().unwrap();
    assert_eq!((notes(&d, FOOT).as_str(), count(&d, FOOT)), (" first| second", 2));
    // Text over several paragraphs.
    let (from, to) = (at(&d, 0, 1), at(&d, 2, 2));
    delete(&mut d, from, to);
    assert_eq!((count(&d, FOOT), count(&d, END)), (0, 1));
    assert_eq!(notes(&d, END), " end");
    d.undo().unwrap();
    assert_eq!(notes(&d, FOOT), " first| second");
    d.redo().unwrap();
    assert_eq!((count(&d, FOOT), count(&d, END)), (0, 1));
}

#[test]
fn text_that_moves_or_doubles_keeps_or_doubles_its_notes() {
    let mut d = open(&(p(&t("One two")) + &p(&t("Three"))));
    note(&mut d, FOOT, 0, 3, "first");
    let clip = d.copy(select(at(&d, 0, 0), at(&d, 0, 4))).unwrap();
    assert_eq!(clip.text(), "One");
    // Twice in the document, each with a note of its own.
    let there = at(&d, 1, 5);
    d.edit(None, |e| e.paste(there, &clip).map(|p| Some(Selection::caret(p)))).unwrap();
    assert_eq!((notes(&d, FOOT).as_str(), count(&d, FOOT)), (" first| first", 2));
    // Moved in one step, it is still the same one.
    let ids = |d: &Document| d.snapshot().notes().marks().iter().map(|m| m.note.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&d), ["1", "2"]);
    let (from, to, there) = (at(&d, 0, 0), at(&d, 0, 4), at(&d, 1, 0));
    let moving = d.copy(select(from, to)).unwrap();
    d.edit(None, |e| {
        e.delete(from, to)?;
        e.paste(there, &moving).map(|p| Some(Selection::caret(p)))
    })
    .unwrap();
    assert_eq!(ids(&d), ["1", "2"]);
    // Cut in one step and pasted later, even twice.
    let (from, to) = (at(&d, 1, 0), at(&d, 1, 4));
    let cut = d.copy(select(from, to)).unwrap();
    delete(&mut d, from, to);
    assert_eq!(count(&d, FOOT), 1);
    for _ in 0..2 {
        let there = at(&d, 0, 0);
        d.edit(None, |e| e.paste(there, &cut).map(|p| Some(Selection::caret(p)))).unwrap();
    }
    assert_eq!((notes(&d, FOOT).as_str(), count(&d, FOOT)), (" first| first| first", 3));
}

#[test]
fn a_note_comes_along_to_another_document() {
    let mut from = open(&p(&t("One two")));
    note(&mut from, END, 0, 3, "with a link ");
    let inside = from.snapshot().note(&NoteRef { kind: END, id: "1".into() }).unwrap().paras()[0].clone();
    let end = Pos { para: inside.id, at: inside.len() };
    from.edit(None, |e| {
        let id = e.add_link(end.para, "https://example.org/")?;
        let xml = format!("<w:hyperlink r:id=\"{id}\"><w:r><w:t>here</w:t></w:r></w:hyperlink>");
        e.insert_xml(end.para, true, &format!("<w:p>{xml}</w:p>")).map(|_| None)
    })
    .unwrap();
    let clip = from.copy(select(at(&from, 0, 0), at(&from, 0, 5))).unwrap();
    let mut d = open(&p(&t("Three")));
    note(&mut d, END, 0, 5, "own");
    let there = at(&d, 0, 0);
    d.edit(None, |e| e.paste(there, &clip).map(|p| Some(Selection::caret(p)))).unwrap();
    assert_eq!(notes(&d, END), " with a link /here| own");
    let rels = part(&d, "word/_rels/endnotes.xml.rels");
    assert!(rels.contains("https://example.org/"), "{rels}");
    // Where no note can be, only the text goes.
    let inside = d.snapshot().note(&NoteRef { kind: END, id: "1".into() }).unwrap().paras()[0].id;
    d.edit(None, |e| e.paste(Pos { para: inside, at: 2 }, &clip).map(|p| Some(Selection::caret(p)))).unwrap();
    assert_eq!(notes(&d, END), " with a link /here| One own");
    assert_eq!(count(&d, END), 2);
}

#[test]
fn notes_turn_into_the_other_kind() {
    let mut d = open(&(p(&t("One two")) + &p(&t("Three"))));
    note(&mut d, FOOT, 0, 3, "first");
    note(&mut d, FOOT, 1, 5, "second");
    note(&mut d, END, 0, 0, "end");
    let one = d.snapshot().notes().marks()[1].note.clone();
    d.edit(None, |e| e.convert_notes(&[one]).map(|_| None)).unwrap();
    assert_eq!((notes(&d, FOOT), notes(&d, END)), (" second".into(), " end| first".into()));
    let all = part(&d, "word/endnotes.xml");
    let own = "<w:pStyle w:val=\"EndnoteText\"/></w:pPr><w:r><w:rPr><w:rStyle w:val=\"EndnoteReference\"/></w:rPr>\
               <w:endnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> first";
    assert!(all.contains(own), "{all}");
    let text = part(&d, "word/document.xml");
    let mark = "<w:rStyle w:val=\"EndnoteReference\"/></w:rPr><w:endnoteReference w:id=\"2\"/>";
    assert!(text.contains(mark), "{text}");
    // All of them change places.
    let every: Vec<_> = d.snapshot().notes().marks().iter().map(|m| m.note.clone()).collect();
    d.edit(None, |e| e.convert_notes(&every).map(|_| None)).unwrap();
    assert_eq!((notes(&d, FOOT), notes(&d, END)), (" end| first".into(), " second".into()));
    assert_eq!((count(&d, FOOT), count(&d, END)), (2, 1));
    d.undo().unwrap();
    d.undo().unwrap();
    assert_eq!((notes(&d, FOOT), notes(&d, END)), (" first| second".into(), " end".into()));
}

#[test]
fn a_section_tells_how_its_notes_are() {
    let end = "<w:sectPr><w:type w:val=\"continuous\"/><w:docGrid w:linePitch=\"360\"/></w:sectPr>";
    let mut d = open(&(p(&t("One")) + end));
    let section = d.snapshot().body().blocks.last().unwrap().id();
    let mut foot = NoteOptions::usual(FOOT);
    assert_eq!((&*foot.format, foot.start, foot.place), ("decimal", 1, NotePlace::PageBottom));
    foot = NoteOptions {
        place: NotePlace::BelowText,
        columns: Some(2),
        format: "chicago".into(),
        start: 3,
        restart: Restart::EachPage,
    };
    let change = PageChange::Notes(FOOT, foot.clone());
    d.edit(None, |e| e.change_page(section, &[change]).map(|()| None)).unwrap();
    assert_eq!(d.snapshot().notes().options(0, FOOT), &foot);
    let text = part(&d, "word/document.xml");
    let says = "<w:sectPr><w:footnotePr><w:pos w:val=\"beneathText\"/><w:numFmt w:val=\"chicago\"/><w:numStart w:val=\"3\"/>\
                <w:numRestart w:val=\"eachPage\"/></w:footnotePr><w:type w:val=\"continuous\"/>\
                <w:docGrid w:linePitch=\"360\"/><w15:footnoteColumns w:val=\"2\"/></w:sectPr>";
    assert!(text.contains(says), "{text}");
    // Word from before there were such columns leaves them out.
    assert!(text.contains(" mc:Ignorable=\"w15\"") && text.contains(" xmlns:w15="), "{text}");
    // What is usual needs no words.
    let usual = PageChange::Notes(FOOT, NoteOptions::usual(FOOT));
    d.edit(None, |e| e.change_page(section, &[usual]).map(|()| None)).unwrap();
    assert!(part(&d, "word/document.xml").contains(end));
}

#[test]
fn where_endnotes_go_holds_for_all_sections() {
    let mut d = open(&p(&t("One")));
    note(&mut d, END, 0, 3, "end");
    let section = d.snapshot().body().blocks.last().unwrap().id();
    let place = |d: &mut Document, place: NotePlace| {
        let options = NoteOptions { place, ..NoteOptions::usual(END) };
        d.edit(None, |e| e.change_page(section, &[PageChange::Notes(END, options)]).map(|()| None)).unwrap();
        part(d, "word/settings.xml")
    };
    let settings = place(&mut d, NotePlace::SectionEnd);
    let listed = "<w:endnote w:id=\"-1\"/><w:endnote w:id=\"0\"/></w:endnotePr>";
    assert!(settings.contains(&format!("<w:endnotePr><w:pos w:val=\"sectEnd\"/>{listed}")), "{settings}");
    assert_eq!(d.snapshot().notes().options(0, END).place, NotePlace::SectionEnd);
    let settings = place(&mut d, NotePlace::DocumentEnd);
    assert!(settings.contains(&format!("<w:endnotePr>{listed}")), "{settings}");
}

#[test]
fn the_line_above_notes_can_be_another() {
    let mut d = open(&p(&t("One")));
    let set = |d: &mut Document, line| d.edit(None, |e| e.set_note_line(FOOT, line).map(|()| None)).unwrap();
    assert_eq!(d.snapshot().note_line(FOOT), NoteLine::Short);
    // Also before there are notes.
    set(&mut d, NoteLine::Full);
    assert_eq!((d.snapshot().note_line(FOOT), d.snapshot().note_line(END)), (NoteLine::Full, NoteLine::Short));
    note(&mut d, FOOT, 0, 3, "first");
    let all = part(&d, "word/footnotes.xml");
    assert_eq!(all.matches("<w:continuationSeparator/>").count(), 2, "{all}");
    assert!(part(&d, "word/settings.xml").contains("<w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/>"));
    set(&mut d, NoteLine::None);
    assert_eq!(d.snapshot().note_line(FOOT), NoteLine::None);
    assert!(!part(&d, "word/footnotes.xml").contains("eparator/>"));
    set(&mut d, NoteLine::Short);
    let all = part(&d, "word/footnotes.xml");
    assert!(all.contains("<w:separator/>") && all.contains("<w:continuationSeparator/>"), "{all}");
    assert_eq!(notes(&d, FOOT), " first");
    d.undo().unwrap();
    assert_eq!(d.snapshot().note_line(FOOT), NoteLine::None);
}

#[test]
fn a_line_that_the_settings_do_not_tell_of_is_told_when_it_changes() {
    // FN-04: this one is there, but Word does not use it.
    let line = "<w:footnotes xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:footnote \
                w:type=\"separator\" w:id=\"0\"><w:p><w:r><w:t>~</w:t></w:r></w:p></w:footnote><w:footnote w:id=\"1\"><w:p>\
                <w:r><w:t>a</w:t></w:r></w:p></w:footnote></w:footnotes>";
    let mut files = files(&p("<w:r><w:footnoteReference w:id=\"1\"/></w:r>"));
    add(&mut files, "footnotes", line.into());
    let mut d = read(files);
    assert_eq!(d.snapshot().note_line(FOOT), NoteLine::Short);
    d.edit(None, |e| e.set_note_line(FOOT, NoteLine::Full).map(|()| None)).unwrap();
    assert_eq!(d.snapshot().note_line(FOOT), NoteLine::Full);
    let all = part(&d, "word/footnotes1.xml");
    assert!(all.contains("<w:footnote w:type=\"continuationSeparator\" w:id=\"-1\">") && !all.contains('~'), "{all}");
}

#[test]
fn a_note_that_is_referred_to_twice_turns_as_one() {
    let all = "<w:footnotes xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:footnote \
               w:id=\"1\"><w:p><w:r><w:t>first</w:t></w:r></w:p></w:footnote></w:footnotes>";
    let mark = p("<w:r><w:footnoteReference w:id=\"1\"/></w:r>");
    let mut files = files(&(mark.clone() + &mark));
    add(&mut files, "footnotes", all.into());
    let mut d = read(files);
    let every: Vec<_> = d.snapshot().notes().marks().iter().map(|m| m.note.clone()).collect();
    assert_eq!(every.len(), 2);
    let new = d.edit(None, |e| {
        assert_eq!(e.convert_notes(&every)?.len(), 1);
        Ok(None)
    });
    new.unwrap();
    assert_eq!((notes(&d, FOOT), notes(&d, END)), (String::new(), "first|first".into()));
    assert_eq!(count(&d, END), 1);
}

#[test]
fn only_what_stands_above_notes_is_told_of_in_the_settings() {
    let all = "<w:footnotes xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:footnote \
               w:type=\"separator\" w:id=\"0\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote \
               w:type=\"normal\" w:id=\"1\"><w:p><w:r><w:t>a</w:t></w:r></w:p></w:footnote></w:footnotes>";
    let mut files = files(&(p("<w:r><w:footnoteReference w:id=\"1\"/></w:r>") + &p(&t("Two"))));
    add(&mut files, "footnotes", all.into());
    let mut d = read(files);
    d.edit(None, |e| e.set_note_line(FOOT, NoteLine::Full).map(|()| None)).unwrap();
    let told = part(&d, "word/settings.xml");
    let told = &told[told.find("<w:footnotePr>").unwrap()..told.find("</w:footnotePr>").unwrap()];
    assert_eq!(told, "<w:footnotePr><w:footnote w:id=\"0\"/><w:footnote w:id=\"-1\"/>");
}

#[test]
fn a_copy_of_a_note_has_no_names_of_the_first() {
    // CM-02: these names are there once in a part.
    let all = "<w:footnotes xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
               xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\"><w:footnote w:id=\"1\">\
               <w:p w14:paraId=\"0A0A0A0A\"><w:r><w:t>a</w:t></w:r></w:p></w:footnote></w:footnotes>";
    let mut files = files(&(p(&(t("One") + "<w:r><w:footnoteReference w:id=\"1\"/></w:r>")) + &p(&t("Two"))));
    add(&mut files, "footnotes", all.into());
    let mut d = read(files);
    let clip = d.copy(select(at(&d, 0, 0), at(&d, 0, 4))).unwrap();
    let to = at(&d, 1, 3);
    d.edit(None, |e| e.paste(to, &clip).map(|_| None)).unwrap();
    assert_eq!(notes(&d, FOOT), "a|a");
    let name = |d: &Document| part(d, "word/footnotes1.xml").matches("0A0A0A0A").count();
    assert_eq!(name(&d), 1);
    // One that only changes its kind is still the same.
    let every: Vec<_> = d.snapshot().notes().marks().iter().map(|m| m.note.clone()).collect();
    d.edit(None, |e| e.convert_notes(&every).map(|_| None)).unwrap();
    assert_eq!(part(&d, "word/endnotes.xml").matches("0A0A0A0A").count(), 1);
}
