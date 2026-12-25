//! Footnotes and endnotes: making them, writing in them, and going between them and the text.
mod util;
use util::*;
use write_doc::{
    CharChange, NoteKind, NoteOptions, PageChange, Pos, Reference, Restart, Show, TargetKind,
    lists::ListKind,
    model::{Block, Para},
};
use write_session::{Motion, Scope, Session, Unit};

const FOOT: NoteKind = NoteKind::Foot;
const END: NoteKind = NoteKind::End;

/// A paragraph with `^` for every mark of a note, and `|` for the caret, or `<` and `>` around what is selected.
fn shown(s: &Session, p: &Para) -> String {
    let marks = p.note_marks();
    let (a, z) = s.snapshot().ordered(s.selection()).unwrap();
    let mut out = String::new();
    let sign = |at: usize, out: &mut String| {
        let here = Pos { para: p.id, at };
        match (here == a, here == z) {
            (true, true) => out.push('|'),
            (true, _) => out.push('<'),
            (_, true) => out.push('>'),
            _ => {}
        }
    };
    for (at, c) in p.text.chars().enumerate() {
        sign(at, &mut out);
        match marks.iter().any(|m| m.contains(&at)) {
            true if c == write_doc::model::OBJECT => out.push('^'),
            false if c == write_doc::model::OBJECT => {}
            _ => out.push(c),
        }
    }
    sign(p.len(), &mut out);
    out
}

/// The text, and then every footnote and endnote in square brackets.
fn all(s: &Session) -> String {
    let mut out = String::new();
    for story in &s.snapshot().stories {
        for b in &story.blocks {
            let note = match b {
                Block::Group(g) if g.shell.contains("note") => {
                    if g.attr("w:type").is_some() {
                        continue;
                    }
                    true
                }
                _ => false,
            };
            let mut lines = Vec::new();
            b.each_para(&mut |p| lines.push(shown(s, p)));
            // The settings of the last pages are no text.
            if lines.is_empty() {
                continue;
            }
            let text = lines.join("¶");
            out += &if note { format!("[{text}]") } else { text + "¶" };
        }
    }
    out
}

/// A place in the text, by paragraph and character.
fn at(s: &Session, para: usize, at: usize) -> Pos {
    Pos { para: s.snapshot().body().paras()[para].id, at }
}

/// Selects some words in the text.
fn words(s: &mut Session, words: &str) {
    let place = |p: &std::sync::Arc<Para>| {
        let at = p.text[..p.text.find(words)?].chars().count();
        Some((Pos { para: p.id, at }, Pos { para: p.id, at: at + words.chars().count() }))
    };
    let (a, z) = s.snapshot().body().paras().into_iter().find_map(place).expect("these words are there");
    s.select(a, z);
}

fn after(s: &mut Session, text: &str) {
    words(s, text);
    s.go(Motion::Right, false);
}

#[test]
fn a_note_is_written_where_it_is_made() {
    let mut s = open(&(p("One two") + &p("Three")));
    after(&mut s, "One");
    s.insert_note(FOOT, None).unwrap();
    assert_eq!(all(&s), "One^ two¶Three¶[^ |]");
    s.input("Mine").unwrap();
    assert_eq!(all(&s), "One^ two¶Three¶[^ Mine|]");
    // It goes behind what is selected, and that stays.
    words(&mut s, "Three");
    s.insert_note(END, None).unwrap();
    s.input("Last").unwrap();
    assert_eq!(all(&s), "One^ two¶Three^¶[^ Mine][^ Last|]");
    // A note has no notes, and a header has none.
    assert!(!s.can_note());
    assert!(s.insert_note(FOOT, None).is_err());
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(all(&s), "One^ two¶<Three>¶[^ Mine]");
    s.go(Motion::Start, false);
    assert!(s.can_note());
}

#[test]
fn the_number_of_a_note_is_not_text() {
    let mut s = open(&p("One two"));
    after(&mut s, "One");
    s.insert_note(FOOT, None).unwrap();
    s.input("Mine is long").unwrap();
    s.enter().unwrap();
    s.input("Other").unwrap();
    // The caret does not go in front of the number, and neither does what is typed.
    s.go(Motion::Start, false);
    assert_eq!(all(&s), "One^ two¶[^ |Mine is long¶Other]");
    s.go(Motion::Left, false);
    s.input("No. ").unwrap();
    assert_eq!(all(&s), "One^ two¶[^ No. |Mine is long¶Other]");
    s.go(Motion::LineStart, false);
    assert_eq!(all(&s), "One^ two¶[^ |No. Mine is long¶Other]");
    // Everything in a note is selected without its number, which stays when that goes.
    s.select_all();
    assert_eq!(all(&s), "One^ two¶[^ <No. Mine is long¶Other>]");
    s.erase(Motion::Left).unwrap();
    assert_eq!(all(&s), "One^ two¶[^ |]");
    s.input("New").unwrap();
    assert_eq!(all(&s), "One^ two¶[^ New|]");
}

#[test]
fn a_key_that_is_held_down_stays_in_the_note() {
    let mut s = open(&p("One two"));
    after(&mut s, "One");
    s.insert_note(FOOT, None).unwrap();
    s.input("a").unwrap();
    s.erase(Motion::Left).unwrap();
    assert_eq!(all(&s), "One^ two¶[^ |]");
    // Otherwise it would go on in the text.
    for motion in [Motion::Left, Motion::Right, Motion::Left] {
        let why = s.erase(motion).unwrap_err().to_string();
        assert!(why.contains("Delete Footnote"), "{why}");
        assert_eq!(all(&s), "One^ two¶[^ |]");
    }
    s.delete_note(&s.note_here().unwrap()).unwrap();
    assert_eq!(all(&s), "One| two¶");
}

#[test]
fn a_mark_is_selected_before_it_goes_with_its_note() {
    let mut s = open(&p("One two"));
    after(&mut s, "One");
    s.insert_note(FOOT, None).unwrap();
    s.input("Mine").unwrap();
    s.select(at(&s, 0, 4), at(&s, 0, 4));
    s.erase(Motion::Left).unwrap();
    assert_eq!(all(&s), "One<^> two¶[^ Mine]");
    s.erase(Motion::Left).unwrap();
    assert_eq!(all(&s), "One| two¶");
    s.undo().unwrap();
    s.select(at(&s, 0, 3), at(&s, 0, 3));
    s.erase(Motion::Right).unwrap();
    assert_eq!(all(&s), "One<^> two¶[^ Mine]");
    s.erase(Motion::Right).unwrap();
    assert_eq!(all(&s), "One| two¶");
}

#[test]
fn a_mark_of_several_letters_is_one() {
    let mut s = open(&p("One two"));
    after(&mut s, "One");
    s.insert_note(FOOT, Some("ab")).unwrap();
    s.input("Mine").unwrap();
    s.select(at(&s, 0, 6), at(&s, 0, 6));
    s.go(Motion::Left, false);
    assert_eq!(s.selection().head.at, 3);
    s.go(Motion::Right, false);
    assert_eq!(s.selection().head.at, 6);
    s.erase(Motion::Left).unwrap();
    assert_eq!(all(&s), "One<^ab> two¶[ab Mine]");
    s.erase(Motion::Left).unwrap();
    assert_eq!(all(&s), "One| two¶");
}

#[test]
fn an_own_mark_does_not_take_the_text_after_it() {
    let mut s = open(&p("One two three"));
    after(&mut s, "One");
    s.insert_note(FOOT, Some("*")).unwrap();
    s.input("Mine").unwrap();
    // Now the mark looks like the text around it.
    s.go(Motion::Start, false);
    s.cross_note();
    s.select_all();
    s.format(&CharChange::Clear).unwrap();
    words(&mut s, "two");
    s.go(Motion::Right, false);
    s.go(Motion::Left, false);
    s.erase(Motion::Left).unwrap();
    assert_eq!(all(&s), "One^* t|o three¶[* Mine]");
    let known: Vec<_> = s.targets(&TargetKind::Note(FOOT)).into_iter().map(|t| t.text).collect();
    assert_eq!(known, ["* Mine"]);
    let note = s.notes(FOOT)[0].clone();
    s.delete_note(&note).unwrap();
    assert_eq!(s.snapshot().body().paras()[0].text, "One to three");
}

/// Three footnotes and an endnote.
fn several() -> Session {
    let mut s = open(&(p("One two") + &p("Three four") + &p("Five")));
    for (at, kind, text) in
        [("One", FOOT, "first"), ("Three", END, "second"), ("four", FOOT, "third"), ("Five", FOOT, "fourth")]
    {
        after(&mut s, at);
        s.insert_note(kind, None).unwrap();
        s.input(text).unwrap();
    }
    s.go(Motion::Start, false);
    s
}

#[test]
fn one_goes_from_note_to_note() {
    let mut s = several();
    let text = "One^ two¶Three^ four^¶Five^¶[^ first][^ third][^ fourth][^ second]";
    s.select(at(&s, 0, 0), at(&s, 0, 0));
    assert_eq!(all(&s), format!("|{text}"));
    assert!(s.next_note(FOOT, true));
    assert_eq!(all(&s), text.replace("One^", "One|^"));
    assert!(s.next_note(FOOT, true));
    assert_eq!(all(&s), text.replace("four^", "four|^"));
    assert!(s.next_note(END, false));
    assert_eq!(all(&s), text.replace("Three^", "Three|^"));
    assert!(s.next_note(FOOT, false));
    assert!(s.next_note(FOOT, false));
    // Past the first one it goes on with the last.
    assert_eq!(all(&s), text.replace("Five^", "Five|^"));
    // Between the mark and its note.
    assert!(s.cross_note());
    assert_eq!(all(&s), text.replace(" fourth", " |fourth"));
    // In a note, the next one is the next note.
    assert!(s.next_note(FOOT, true));
    assert_eq!(all(&s), text.replace(" first", " |first"));
    assert!(s.cross_note());
    assert_eq!(all(&s), text.replace("One^", "One^|"));
    // Away from a mark, it is the next one.
    s.select(at(&s, 1, 1), at(&s, 1, 1));
    assert!(s.cross_note());
    assert_eq!(all(&s), text.replace(" second", " |second"));
    let mut s = open(&p("None"));
    assert!(!s.next_note(FOOT, true) && !s.cross_note());
}

#[test]
fn notes_become_the_other_kind_and_the_caret_stays() {
    let mut s = several();
    s.select(at(&s, 0, 0), at(&s, 0, 0));
    s.next_note(FOOT, true);
    s.cross_note();
    s.go(Motion::Right, false);
    assert_eq!(all(&s), "One^ two¶Three^ four^¶Five^¶[^ f|irst][^ third][^ fourth][^ second]");
    let here = s.note_here().unwrap();
    s.convert_notes(&[here]).unwrap();
    assert_eq!(all(&s), "One^ two¶Three^ four^¶Five^¶[^ third][^ fourth][^ second][^ f|irst]");
    // All of them change places.
    let every = [s.notes(FOOT), s.notes(END)].concat();
    s.convert_notes(&every).unwrap();
    assert_eq!(all(&s), "One^ two¶Three^ four^¶Five^¶[^ f|irst][^ second][^ third][^ fourth]");
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(all(&s), "One^ two¶Three^ four^¶Five^¶[^ f|irst][^ third][^ fourth][^ second]");
}

#[test]
fn a_note_tells_where_it_is_and_what_it_says() {
    let mut s = several();
    s.select(at(&s, 0, 4), at(&s, 0, 4));
    let first = s.note_here().unwrap();
    assert_eq!(s.snapshot().note_says(&first).as_deref(), Some("first"));
    s.select(at(&s, 0, 1), at(&s, 0, 1));
    assert_eq!(s.note_here(), None);
    s.delete_note(&first).unwrap();
    assert_eq!(all(&s), "O|ne two¶Three^ four^¶Five^¶[^ third][^ fourth][^ second]");
}

/// Puts a reference to the note with this mark or text at the end of the document.
fn refer(s: &mut Session, to: &str, show: Show) {
    let to = s.targets(&TargetKind::Note(FOOT)).into_iter().find(|t| t.text.contains(to)).unwrap();
    let start = at(s, 0, 0);
    s.select(start, start);
    s.go(Motion::End, false);
    s.insert_reference(&to, &Reference { show, ..Reference::default() }).unwrap();
}

#[test]
fn a_reference_to_a_note_keeps_up_with_its_number() {
    let mut s = open(&(p("One two") + &p("Three ") + &p("See note ")));
    after(&mut s, "Three");
    s.insert_note(FOOT, None).unwrap();
    s.input("late").unwrap();
    let known: Vec<_> = s.targets(&TargetKind::Note(FOOT)).into_iter().map(|t| t.text).collect();
    assert_eq!(known, ["1 late"]);
    refer(&mut s, "late", Show::Mark { raised: false });
    let says = |s: &Session| s.snapshot().body().paras()[2].plain();
    assert_eq!(says(&s), "See note 1");
    let xml = saved(&s);
    assert!(xml.contains(" name=\"_Ref"), "{xml}");
    assert!(xml.contains(" NOTEREF _Ref") && xml.contains(" \\h "), "{xml}");
    // The number of the note changes, and so does what is said about it.
    after(&mut s, "One");
    s.insert_note(FOOT, None).unwrap();
    assert_eq!(says(&s), "See note 2");
    // The same bookmark serves another reference, which looks like the mark itself.
    refer(&mut s, "late", Show::Mark { raised: true });
    assert_eq!(says(&s), "See note 22");
    let xml = saved(&s);
    assert_eq!(xml.matches("<bookmarkStart").count(), 1, "{xml}");
    assert!(xml.contains("<rPr><rStyle val=\"FootnoteReference\"/></rPr><t>2</t>"), "{xml}");
    let options = NoteOptions { format: "upperRoman".into(), start: 4, ..NoteOptions::usual(FOOT) };
    s.change_pages(Scope::Document, &[PageChange::Notes(FOOT, options)]).unwrap();
    s.freshen().unwrap();
    assert_eq!(says(&s), "See note VV");
    refer(&mut s, "late", Show::Page);
    refer(&mut s, "late", Show::Beside);
    assert_eq!(says(&s), "See note VV1above");
    // The file is sound.
    let sound = write_doc::Document::open(&s.draft().save().unwrap()).unwrap();
    assert_eq!(sound.snapshot().body().paras().len(), 3);
}

#[test]
fn notes_can_be_numbered_by_page() {
    let mut s = open(&(p("One") + "<w:p><w:r><w:br w:type=\"page\"/><w:t>Two</w:t></w:r></w:p>" + &p("Note ")));
    for (at, text) in [("One", "first"), ("Two", "second")] {
        after(&mut s, at);
        s.insert_note(FOOT, None).unwrap();
        s.input(text).unwrap();
    }
    refer(&mut s, "second", Show::Mark { raised: false });
    let says = |s: &Session| s.snapshot().body().paras()[2].plain();
    assert_eq!(says(&s), "Note 2");
    let options = NoteOptions { restart: Restart::EachPage, ..NoteOptions::usual(FOOT) };
    s.change_pages(Scope::Document, &[PageChange::Notes(FOOT, options)]).unwrap();
    s.freshen().unwrap();
    assert_eq!(says(&s), "Note 1");
    let known: Vec<_> = s.targets(&TargetKind::Note(FOOT)).into_iter().map(|t| t.text).collect();
    assert_eq!(known, ["1 first", "1 second"]);
}

#[test]
fn a_selection_stays_in_the_text_or_in_one_note() {
    let mut s = open(&(p("One two") + &p("Three")));
    for (at, text) in [("One", "first note"), ("Three", "second note")] {
        after(&mut s, at);
        s.insert_note(FOOT, None).unwrap();
        s.input(text).unwrap();
    }
    let place = |s: &Session, pos: Pos| {
        s.layout().caret(pos.para, pos.at, false, 0).map(|c| (c.x, c.top + c.height / 2.0)).unwrap()
    };
    // The caret is at the end of the second note.
    let inside = s.selection().head;
    let ((x, y), text) = (place(&s, at(&s, 0, 2)), |s: &Session| {
        let (a, z) = s.snapshot().ordered(s.selection()).unwrap();
        assert_eq!(a.para, z.para);
        s.snapshot().para(a.para).unwrap().plain_in(a.at..z.at)
    });
    s.press(0, x, y, Unit::Char, true).unwrap();
    assert_eq!((s.selection().anchor, text(&s).as_str()), (inside, "second note"));
    // From the text it does not come into the notes.
    let (from, note) = (place(&s, at(&s, 1, 0)), place(&s, inside));
    s.press(0, from.0, from.1, Unit::Char, false).unwrap();
    s.drag(0, note.0, note.1);
    assert_eq!(text(&s), "Three");
}

#[test]
fn the_mark_of_a_note_in_columns_has_a_caret() {
    let mut s = open(&(p("One") + &p("Two")));
    let columns = PageChange::Columns(write_doc::Columns::even(2, 10.0));
    s.change_pages(Scope::Selection, &[columns]).unwrap();
    s.insert_note(FOOT, None).unwrap();
    assert!(s.note_here().is_some());
    s.cross_note();
    assert!(s.caret().is_some(), "{:?}", s.selection());
}

#[test]
fn marks_are_found_where_the_mouse_is() {
    let mut s = open(&(p("One two") + &p("Three")));
    after(&mut s, "One");
    s.insert_note(FOOT, None).unwrap();
    s.input("a note").unwrap();
    let note = s.notes(FOOT)[0].clone();
    let snap = s.snapshot();
    let (mark, inside) = (snap.refers_to(&note).unwrap(), snap.note(&note).unwrap().paras()[0].id);
    let middle = |s: &Session, para, at: usize| {
        let (page, r) = s.layout().cover(para, at..at + 1)[0];
        (page, r.x + r.w / 2.0, r.y + r.h / 2.0)
    };
    let (page, x, y) = middle(&s, mark.para, mark.at);
    let (found, r, number) = s.note_under(page, x, y).unwrap();
    assert_eq!((found, number), (note.clone(), false));
    assert!(r.contains(x, y));
    assert!(s.go_to_note(&note, true));
    assert_eq!(s.note_here(), Some(note.clone()));
    // Its number leads back.
    let (page, x, y) = middle(&s, inside, 0);
    assert_eq!(s.note_under(page, x, y).map(|n| (n.0, n.2)), Some((note.clone(), true)));
    assert!(s.go_to_note(&note, false));
    assert_eq!(s.selection().head, Pos { at: mark.at + 1, ..mark });
    let (page, x, y) = middle(&s, mark.para, 0);
    assert!(s.note_under(page, x, y).is_none());
}

#[test]
fn one_can_write_on_in_a_note_that_was_converted() {
    // The name was somewhere else before.
    let named =
        "<w:p><w:bookmarkStart w:id=\"1\" w:name=\"b\"/><w:r><w:t>Two</w:t></w:r><w:bookmarkEnd w:id=\"1\"/></w:p>";
    let mut s = open(&(p("One") + named));
    s.insert_note(FOOT, None).unwrap();
    s.set_bookmark("b").unwrap();
    s.go_to_bookmark("b").unwrap();
    s.convert_notes(&s.notes(FOOT)).unwrap();
    assert_eq!(s.bookmarks().len(), 1);
    s.input("א").unwrap();
    let notes = s.notes(NoteKind::End);
    assert_eq!(s.snapshot().note_says(&notes[0]).as_deref(), Some("א"));
}

#[test]
fn a_selection_stays_in_an_endnote_too() {
    let mut s = open(&(p("One two") + &p("Three")));
    for (at, text) in [("One", "first note"), ("Three", "second note")] {
        after(&mut s, at);
        s.insert_note(END, None).unwrap();
        s.input(text).unwrap();
    }
    let place = |s: &Session, pos: Pos| {
        s.layout().caret(pos.para, pos.at, false, 0).map(|c| (c.x, c.top + c.height / 2.0)).unwrap()
    };
    let text = |s: &Session| {
        let (a, z) = s.snapshot().ordered(s.selection()).unwrap();
        assert_eq!(a.para, z.para);
        s.snapshot().para(a.para).unwrap().plain_in(a.at..z.at)
    };
    let inside = s.selection().head;
    // Four letters back, in the same note.
    let (x, y) = place(&s, Pos { at: inside.at - 4, ..inside });
    s.press(0, x, y, Unit::Char, true).unwrap();
    assert_eq!((s.selection().anchor, text(&s).as_str()), (inside, "note"));
    let first = s.notes(END)[0].clone();
    let other = s.snapshot().note(&first).unwrap().paras()[0].id;
    let (x, y) = place(&s, Pos { para: other, at: 4 });
    s.drag(0, x, y);
    assert_eq!(text(&s), "second note");
    let (from, note) = (place(&s, at(&s, 1, 0)), place(&s, inside));
    s.press(0, from.0, from.1, Unit::Char, false).unwrap();
    s.drag(0, note.0, note.1);
    assert_eq!(text(&s), "Three");
}

#[test]
fn the_caret_walks_over_a_paragraph_that_shows_nothing() {
    // Such as the one that Word puts after a table of contents.
    let nothing = "<w:p><w:bookmarkStart w:id=\"1\" w:name=\"_GoBack\"/><w:bookmarkEnd w:id=\"1\"/></w:p>";
    let mut s = open(&(p("One") + nothing + &p("Two")));
    words(&mut s, "Two");
    s.go(Motion::Left, false);
    s.go(Motion::Left, false);
    s.go(Motion::Left, false);
    assert_eq!(s.selection().head, at(&s, 0, 3));
    s.go(Motion::Right, false);
    // What is empty joins the text before it.
    s.erase(Motion::Left).unwrap();
    assert_eq!(s.snapshot().body().paras().len(), 2);
}

/// Next to the sign of a list there may be no room for any letter. What is on none of the lines then is on the next one.
#[test]
fn a_note_in_a_narrow_cell_is_on_the_page() {
    for width in [100, 400, 700, 1500] {
        let cell = format!("<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/></w:tcPr><w:p/></w:tc>");
        let grid = format!("<w:tblGrid><w:gridCol w:w=\"{width}\"/></w:tblGrid>");
        let mut s = open(&format!("{}<w:tbl>{grid}<w:tr>{cell}</w:tr></w:tbl><w:p/>", p("before")));
        select(&mut s, (1, 0), (1, 0));
        s.set_list(Some(&ListKind::Bullet { font: "Wingdings".into(), sign: "\u{f076}".into() })).unwrap();
        s.insert_note(NoteKind::Foot, Some("*")).unwrap();
        s.input("told").unwrap();
        let note = s.note_here().unwrap();
        let on = s.snapshot().note(&note).unwrap().paras()[0].id;
        assert!(s.layout().shown(on).is_some(), "{width}: {}", see(&s));
    }
}

/// A mark or a link that a word touches is no part of it, so the caret between them is in no word.
#[test]
fn letters_beside_a_mark_or_a_link_look_as_asked() {
    let mut s = open(&p("onetwo"));
    select(&mut s, (0, 3), (0, 3));
    s.insert_note(FOOT, Some("ab")).unwrap();
    s.cross_note();
    let bold = |s: &mut Session| {
        s.format(&CharChange::Bold(true)).unwrap();
        assert!(s.look().letter(|f| f.bold) == Some(true), "{}", see(s));
        s.input("X").unwrap();
        saved(s).matches("<b/>").count()
    };
    assert_eq!(bold(&mut s), 1);
    assert!(saved(&s).contains("<t>X</t>"), "{}", saved(&s));
    let link = |t: &str| format!("<w:hyperlink w:anchor=\"_top\"><w:r><w:t>{t}</w:t></w:r></w:hyperlink>");
    let mut s = open(&format!("<w:p>{}{}</w:p>", link("one"), link("two")));
    s.go(Motion::Right, false);
    s.go(Motion::Right, false);
    s.go(Motion::Right, false);
    assert_eq!(see(&s), "one|two");
    assert_eq!(bold(&mut s), 1);
    assert!(saved(&s).contains("<t>X</t>"), "{}", saved(&s));
}

#[test]
fn a_table_of_contents_takes_no_notes() {
    let mut s = open(&(p("Text") + "<w:p><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr><w:r><w:t>One</w:t></w:r></w:p>"));
    s.insert_contents(&write_doc::Contents::headings(3), false).unwrap();
    let inside = s.snapshot().body().paras().iter().find(|p| p.text.contains('\t')).unwrap().id;
    s.select(Pos { para: inside, at: 1 }, Pos { para: inside, at: 1 });
    assert!(!s.can_note());
    let before = s.snapshot().clone();
    assert!(s.insert_note(FOOT, None).is_err());
    assert!(before.same(s.snapshot()));
}
