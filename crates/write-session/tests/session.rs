//! Writing in an open document: the caret, the keyboard, the clipboard and the file.
use proptest::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};
use write_cite::Cite;
use write_doc::{
    Authorities, Caption, CaptionNumbers, Chapter, CharChange, CiteStyle, Clip, Columns, Contents, Document, Edge,
    Entry, Index, Keep, Line, LinkGoal, Listed, NoteKind, NoteLine, NoteOptions, NotePlace, PageChange, ParaChange,
    Pos, Reference, Restart, Start, TargetKind, Wrapping,
    authorities::{AuthorityMark, AuthorityPlan},
    field::Field,
    format::*,
    index::{IndexMark, IndexPlan, Paged},
    levels::CHAPTERS,
    lists::ListKind,
    model::*,
    rich::Rich,
    table::{AutoFit, Grid, Parts, TableChange},
    theme::Paint,
};
use write_layout::{Engine, Layout, Rect, What, section::Section};
use write_session::{
    Beside, Chapters, DOCUMENTS, Error, Layer, Listing, Look, Motion, Motion::*, NewPicture, Query, Safety, Scope,
    Session, Unit, with_extension,
};

mod util;
use util::*;

fn go(s: &mut Session, all: &[Motion]) -> String {
    all.iter().for_each(|m| s.go(*m, false));
    see(s)
}

fn extend(s: &mut Session, all: &[Motion]) -> String {
    all.iter().for_each(|m| s.go(*m, true));
    see(s)
}

/// Everything that is on the pages, by where it is.
fn places(l: &Layout) -> Vec<String> {
    let item = |i: &write_layout::Placed| match &i.what {
        What::Text { para, lines, x, y } => {
            let line = |l: &write_layout::line::Line| format!("{} {} {}", l.from, l.top, l.height);
            let all: Vec<_> = para.lines[lines.clone()].iter().map(line).collect();
            format!("{:?} {:?} {x} {y} {all:?} {}", i.area, para.para.id, para.shaped.clusters.len())
        }
        what => format!("{:?} {what:?}", i.area),
    };
    let page = |p: &std::sync::Arc<write_layout::Page>| {
        let items: Vec<_> = p.items.iter().map(item).collect();
        format!("{:?} {} {} {:?} {:?} {items:#?}", p.size, p.section, p.label, p.which, p.body)
    };
    l.pages.iter().map(page).collect()
}

/// Where a character of a paragraph is on the page.
fn spot(s: &Session, para: usize, at: usize) -> (usize, f32, f32) {
    let id = s.snapshot().body().paras()[para].id;
    let c = s.layout().caret(id, at, false, 0).unwrap();
    (c.page, c.x, c.top + c.height / 2.0)
}

// --- Moving -------------------------------------------------------------------------------------

#[test]
fn arrows_step_over_what_a_reader_sees_as_one_character() {
    let mut s = open(&(p("ae\u{301}👩‍🚀z") + &p("x")));
    assert_eq!(see(&s), "|ae\u{301}👩‍🚀z¶x");
    assert_eq!(go(&mut s, &[Right, Right]), "ae\u{301}|👩‍🚀z¶x");
    assert_eq!(go(&mut s, &[Right]), "ae\u{301}👩‍🚀|z¶x");
    assert_eq!(go(&mut s, &[Right, Right]), "ae\u{301}👩‍🚀z¶|x");
    assert_eq!(go(&mut s, &[Left, Left, Left, Left]), "a|e\u{301}👩‍🚀z¶x");
}

#[test]
fn arrows_pass_links_and_fields_without_stopping_in_what_does_not_show() {
    let field = "<w:p><w:r><w:t>a</w:t></w:r><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>REF x</w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>5</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:t>b</w:t></w:r></w:p>";
    let mut s = open(field);
    let at = |s: &Session| s.selection().head.at;
    let mut seen = vec![at(&s)];
    for _ in 0..3 {
        s.go(Right, false);
        seen.push(at(&s));
    }
    // Before the field and after it, and never between its parts.
    assert_eq!(seen, [0, 1, 6, 7]);
    s.go(Left, false);
    s.erase(Left).unwrap();
    assert_eq!(see(&s), "a|b");
}

#[test]
fn words_and_signs() {
    let mut s = open(&(p("One, two...  don't") + &p("end")));
    let mut seen = vec![];
    for _ in 0..7 {
        s.go(WordRight, false);
        seen.push(see(&s).find('|').unwrap());
    }
    assert_eq!(seen, [3, 5, 8, 13, 18, 20, 23]);
    assert_eq!(go(&mut s, &[WordLeft, WordLeft, WordLeft]), "One, two...  |don't¶end");
}

#[test]
fn lines_keep_the_column_and_both_ends_of_a_wrapped_line() {
    let long = "word ".repeat(60);
    let mut s = open(&(p(&long) + &p("ab") + &p(&long)));
    s.go(LineEnd, false);
    let end = s.caret().unwrap();
    let first = s.selection().head.at;
    assert!(end.x > 400.0, "the caret stays at the end of the line it was on");
    s.go(LineEnd, false);
    assert_eq!(s.selection().head.at, first);
    s.go(Right, false);
    s.go(LineStart, false);
    assert_eq!(s.selection().head.at, first, "the same place is the start of the next line");
    assert!(s.caret().unwrap().top > end.top);
    // Down through a short paragraph and on, at the same distance from the margin.
    let start = spot(&s, 0, 10);
    s.press(start.0, start.1, start.2, Unit::Char, false).unwrap();
    let x = s.caret().unwrap().x;
    let lines = s.layout().lines(s.snapshot().body().paras()[0].id, 0).len();
    for _ in 0..lines + 1 {
        s.go(Down, false);
    }
    assert_eq!(s.selection().head.para, s.snapshot().body().paras()[2].id);
    assert!((s.caret().unwrap().x - x).abs() < 6.0);
    for _ in 0..lines + 1 {
        s.go(Up, false);
    }
    assert_eq!(s.selection().head, Pos { para: s.snapshot().body().paras()[0].id, at: 10 });
}

#[test]
fn up_and_down_in_a_table_follow_the_column() {
    let room = "<w:tblCellMar><w:left w:w=\"10\" w:type=\"dxa\"/><w:right w:w=\"10\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>";
    // Also when the text nearly touches the lines, as in files without a style for tables.
    for table in [table(), table().replace("</w:tblPr>", room)] {
        let mut s = open(&table);
        assert_eq!(go(&mut s, &[Down]), "before¶|a1¶b1¶b1 too¶a2¶b2¶after");
        assert_eq!(go(&mut s, &[Down]), "before¶a1¶b1¶b1 too¶|a2¶b2¶after");
        assert_eq!(go(&mut s, &[Down]), "before¶a1¶b1¶b1 too¶a2¶b2¶|after");
        assert_eq!(go(&mut s, &[Up, Up]), "before¶|a1¶b1¶b1 too¶a2¶b2¶after");
        let b = spot(&s, 2, 0);
        s.press(b.0, b.1, b.2, Unit::Char, false).unwrap();
        assert_eq!(go(&mut s, &[Down]), "before¶a1¶b1¶|b1 too¶a2¶b2¶after");
        assert_eq!(go(&mut s, &[Down]), "before¶a1¶b1¶b1 too¶a2¶|b2¶after");
        assert_eq!(go(&mut s, &[Up]), "before¶a1¶b1¶|b1 too¶a2¶b2¶after");
    }
}

#[test]
fn tab_goes_from_cell_to_cell_and_types_elsewhere() {
    let mut s = open(&table());
    s.tab(false).unwrap();
    assert_eq!(see(&s), "\t|before¶a1¶b1¶b1 too¶a2¶b2¶after");
    s.go(Down, false);
    s.tab(false).unwrap();
    assert_eq!(see(&s), "\tbefore¶a1¶<b1¶b1 too|¶a2¶b2¶after");
    s.tab(false).unwrap();
    assert_eq!(see(&s), "\tbefore¶a1¶b1¶b1 too¶<a2|¶b2¶after");
    s.tab(true).unwrap();
    s.tab(true).unwrap();
    assert_eq!(see(&s), "\tbefore¶<a1|¶b1¶b1 too¶a2¶b2¶after");
}

// --- Selecting ----------------------------------------------------------------------------------

#[test]
fn shift_selects_and_an_arrow_lets_go() {
    let mut s = open(&(p("one two") + &p("three")));
    assert_eq!(extend(&mut s, &[Right, WordRight]), "<one |two¶three");
    assert_eq!(s.words_selected(), 1);
    assert_eq!(go(&mut s, &[Left]), "|one two¶three");
    go(&mut s, &[End]);
    assert_eq!(extend(&mut s, &[WordLeft, WordLeft]), "one two|¶three>");
    assert_eq!(go(&mut s, &[Right]), "one two¶three|");
    s.select_all();
    assert_eq!(see(&s), "<one two¶three|");
    let picked = s.selected();
    let ids: Vec<NodeId> = s.snapshot().body().paras().iter().map(|p| p.id).collect();
    assert_eq!((picked[&ids[0]].clone(), picked[&ids[1]].clone()), (0..8, 0..5));
}

#[test]
fn the_mouse_takes_letters_words_sentences_and_paragraphs() {
    let mut s = open(&(p("One two. Three four.") + &p("five six")));
    let (a, b) = (spot(&s, 0, 5), spot(&s, 0, 11));
    s.press(a.0, a.1, a.2, Unit::Char, false).unwrap();
    assert_eq!(see(&s), "One t|wo. Three four.¶five six");
    s.drag(b.0, b.1, b.2);
    assert_eq!(see(&s), "One t<wo. Th|ree four.¶five six");
    s.press(a.0, a.1, a.2, Unit::Word, false).unwrap();
    assert_eq!(see(&s), "One <two|. Three four.¶five six");
    s.drag(b.0, b.1, b.2);
    assert_eq!(see(&s), "One <two. Three| four.¶five six");
    // Back over where it began, the first word stays selected.
    let zero = spot(&s, 0, 1);
    s.drag(zero.0, zero.1, zero.2);
    assert_eq!(see(&s), "|One two>. Three four.¶five six");
    s.press(b.0, b.1, b.2, Unit::Sentence, false).unwrap();
    assert_eq!(see(&s), "One two. <Three four.|¶five six");
    s.press(a.0, a.1, a.2, Unit::Para, false).unwrap();
    assert_eq!(see(&s), "<One two. Three four.¶|five six");
    assert!(s.over_selection(b.0, b.1, b.2) && s.over_selected_text(b.0, b.1, b.2));
    let c = spot(&s, 1, 3);
    assert!(!s.over_selection(c.0, c.1, c.2) && !s.over_selected_text(c.0, c.1, c.2));
    s.press(c.0, c.1, c.2, Unit::Char, true).unwrap();
    assert_eq!(see(&s), "<One two. Three four.¶fiv|e six");
}

// --- Typing -------------------------------------------------------------------------------------

#[test]
fn typing_erasing_and_going_back() {
    let mut s = open(&p("one"));
    s.go(End, false);
    " two".chars().for_each(|c| s.input(&c.to_string()).unwrap());
    assert_eq!(see(&s), "one two|");
    assert_eq!(s.words(), 2);
    s.erase(Left).unwrap();
    s.erase(WordLeft).unwrap();
    assert_eq!(see(&s), "one |");
    s.go(Start, false);
    s.erase(Right).unwrap();
    assert_eq!(see(&s), "|ne ");
    for _ in 0..3 {
        s.undo().unwrap();
    }
    assert_eq!(see(&s), "one two|");
    s.undo().unwrap();
    assert_eq!(see(&s), "one|");
    assert!(!s.can_undo() && s.can_redo() && !s.modified());
    s.redo().unwrap();
    assert_eq!(see(&s), "one two|");
}

#[test]
fn long_typing_undoes_in_parts() {
    let mut s = open("<w:p/>");
    for _ in 0..20 {
        "typed ".chars().for_each(|c| s.input(&c.to_string()).unwrap());
    }
    s.undo().unwrap();
    let left = s.words();
    assert!((10..20).contains(&left), "{left}");
}

#[test]
fn typing_over_three_clicks_keeps_the_paragraph() {
    let heading =
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:rPr><w:i/></w:rPr><w:t>Title</w:t></w:r></w:p>";
    let mut s = open(&(heading.to_string() + &p("text")));
    let a = spot(&s, 0, 2);
    s.press(a.0, a.1, a.2, Unit::Para, false).unwrap();
    s.input("N").unwrap();
    s.input("ew").unwrap();
    assert_eq!(see(&s), "New|¶text");
    let p = s.snapshot().body().paras()[0].clone();
    assert!(p.props.has("pStyle") && p.runs[0].props.has("i"));
    // Deleting takes all of it.
    s.press(a.0, a.1, a.2, Unit::Para, false).unwrap();
    s.erase(Right).unwrap();
    assert_eq!(see(&s), "|text");
}

#[test]
fn enter_goes_on_with_the_right_style() {
    let heading =
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:jc w:val=\"center\"/></w:pPr><w:r><w:t>Title</w:t></w:r></w:p>";
    let mut s = open(heading);
    s.go(Right, false);
    s.enter().unwrap();
    assert_eq!(see(&s), "T¶|itle");
    s.go(End, false);
    s.enter().unwrap();
    s.input("x").unwrap();
    assert_eq!(see(&s), "T¶itle¶x|");
    let has: Vec<bool> =
        s.snapshot().body().paras().iter().map(|p| p.props.has("pStyle") || p.props.has("jc")).collect();
    assert_eq!(has, [true, true, false]);
    s.line_break().unwrap();
    assert_eq!(see(&s), "T¶itle¶x\n|");
}

#[test]
fn a_new_paragraph_goes_on_with_the_same_letters() {
    let mut s = open("<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>bold</w:t></w:r></w:p>");
    s.go(End, false);
    s.enter().unwrap();
    s.enter().unwrap();
    s.input("x").unwrap();
    assert!(s.snapshot().body().paras()[2].runs[0].props.has("b"));
}

#[test]
fn enter_and_backspace_leave_a_list() {
    let item = |t: &str| {
        format!(
            "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"
        )
    };
    let mut s = open(&(item("one") + &item("two")));
    let label = |s: &Session, n: usize| s.layout().shown(s.snapshot().body().paras()[n].id).unwrap().shaped.label > 0;
    s.go(ParaDown, false);
    s.erase(Left).unwrap();
    assert_eq!((see(&s).as_str(), label(&s, 0), label(&s, 1)), ("one¶|two", true, false));
    s.erase(Left).unwrap();
    assert_eq!(see(&s), "one|two");
    s.go(End, false);
    s.enter().unwrap();
    assert_eq!((see(&s).as_str(), label(&s, 1)), ("onetwo¶|", true));
    s.enter().unwrap();
    assert_eq!((see(&s).as_str(), label(&s, 1)), ("onetwo¶|", false));
}

#[test]
fn erasing_stops_at_the_edge_of_a_table() {
    let mut s = open(&table());
    let before = see(&s);
    for (para, motion) in [(0, Right), (1, Left), (2, Left), (3, Right), (6, Left)] {
        let id = s.snapshot().body().paras()[para].id;
        let at = if motion == Left { 0 } else { 99 };
        let c = s.layout().caret(id, at, false, 0).unwrap();
        s.press(c.page, c.x, c.top + 2.0, Unit::Char, false).unwrap();
        s.erase(motion).unwrap();
        assert_eq!(see(&s).replace('|', ""), before.replace('|', ""));
    }
}

#[test]
fn a_caret_next_to_a_word_is_not_in_it() {
    // Between them ends a bookmark, which does not show.
    let mut s = open(
        "<w:p><w:bookmarkStart w:id=\"1\" w:name=\"b\"/><w:r><w:t>.</w:t></w:r><w:bookmarkEnd w:id=\"1\"/><w:r><w:t>word</w:t></w:r></w:p>",
    );
    let para = s.snapshot().body().paras()[0].id;
    let at = Pos { para, at: 3 };
    s.select(at, at);
    s.format(&CharChange::Bold(true)).unwrap();
    assert!(!saved(&s).contains("<b/>"));
    s.input("x").unwrap();
    assert!(
        saved(&s).contains("<b/></rPr><t>x</t>") || saved(&s).contains("<b/><bCs/></rPr><t>x</t>"),
        "{}",
        saved(&s)
    );
}

#[test]
fn an_input_method_replaces_its_own_text() {
    let mut s = open(&p("ab"));
    s.go(Right, false);
    s.compose("ni", 2).unwrap();
    s.compose("nih", 1).unwrap();
    assert_eq!(see(&s), "an|ihb");
    s.compose("你", 1).unwrap();
    s.end_composing();
    assert_eq!(see(&s), "a你|b");
    s.compose("x", 1).unwrap();
    s.compose("", 0).unwrap();
    assert_eq!((see(&s).as_str(), s.composed()), ("a你|b", None));
    s.undo().unwrap();
    assert_eq!(see(&s), "a|b");
}

// --- The clipboard ------------------------------------------------------------------------------

#[test]
fn cut_and_paste_move_text() {
    let mut s = open(&(p("one two") + &p("three")));
    s.go(WordRight, true);
    let clip = s.cut().unwrap().unwrap();
    assert_eq!((clip.text(), see(&s).as_str()), ("one ", "|two¶three"));
    s.go(End, false);
    s.paste(&clip).unwrap();
    assert_eq!(see(&s), "two¶threeone |");
    s.paste_text("x\r\ny\n").unwrap();
    assert_eq!(see(&s), "two¶threeone x¶y¶|");
    s.undo().unwrap();
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(see(&s), "<one |two¶three");
    assert!(s.copy().is_some());
    s.go(Left, false);
    assert!(s.copy().is_none());
}

// --- Files --------------------------------------------------------------------------------------

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let f = std::env::temp_dir().join(format!("write-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&f).unwrap();
        Folder(f)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn text(path: &Path) -> String {
    let d = Document::open(&std::fs::read(path).unwrap()).unwrap();
    d.snapshot().body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("¶")
}

#[test]
fn saving_keeps_track_of_what_is_in_the_file() {
    let dir = Folder::new("save");
    let file = dir.0.join("a.docx");
    let mut s = open(&p("one"));
    assert!(s.save(None, false).is_none(), "there is no file yet");
    s.input("x").unwrap();
    assert!(s.modified());
    let done = s.save(Some(file.clone()), false).unwrap().run().unwrap();
    // What is typed while the file is written is not in it.
    s.input("y").unwrap();
    s.saved(done);
    assert!(s.modified());
    assert_eq!((s.name().as_str(), text(&file).as_str()), ("a.docx", "xone"));
    s.undo().unwrap();
    assert!(!s.modified());
    s.redo().unwrap();
    let done = s.save(None, false).unwrap().run().unwrap();
    s.saved(done);
    assert_eq!((s.modified(), text(&file).as_str()), (false, "xyone"));
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 1, "nothing else is left in the folder");
}

#[test]
fn a_file_changed_elsewhere_is_not_replaced_without_asking() {
    let dir = Folder::new("changed");
    let file = dir.0.join("a.docx");
    std::fs::write(&file, document(&p("one")).save().unwrap()).unwrap();
    let mut s = Session::open(&file, fonts()).unwrap();
    s.input("x").unwrap();
    std::fs::write(&file, document(&p("another one, longer")).save().unwrap()).unwrap();
    assert!(matches!(s.save(None, false).unwrap().run(), Err(Error::Changed(_))));
    assert_eq!(text(&file), "another one, longer");
    assert!(s.save(None, true).unwrap().run().is_ok());
    assert_eq!(text(&file), "xone");
}

#[test]
fn a_failed_save_leaves_the_document_unsaved() {
    let dir = Folder::new("failed");
    let mut s = open(&p("one"));
    s.input("x").unwrap();
    let to = dir.0.join("no such folder/a.docx");
    assert!(matches!(s.save(Some(to), false).unwrap().run(), Err(Error::NotSaved(..))));
    assert!(s.modified() && s.path().is_none());
}

#[test]
fn names_end_in_something_word_opens() {
    let name = |n: &str| with_extension(n.into(), DOCUMENTS).to_string_lossy().into_owned();
    assert_eq!(name("a"), "a.docx");
    assert_eq!(name("version 1.2"), "version 1.2.docx");
    assert_eq!(name("a.DOCX"), "a.DOCX");
    assert_eq!(name("a.dotm"), "a.dotm");
}

#[test]
fn unsaved_work_can_be_brought_back() {
    let dir = Folder::new("lost");
    let mut s = open(&p("one"));
    let safety = Safety::new(&dir.0, "My letter").unwrap();
    assert_eq!(Safety::lost(&dir.0), [], "it is still open");
    s.input("x").unwrap();
    safety.keep(s.draft()).unwrap();
    // The program stops: its lock goes, but its files stay.
    std::mem::forget(safety);
    let files: Vec<PathBuf> = std::fs::read_dir(&dir.0).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(files.len(), 2);
    let other = Folder::new("lost-later");
    for f in &files {
        std::fs::copy(f, other.0.join(f.file_name().unwrap())).unwrap();
    }
    let lost = Safety::lost(&other.0);
    assert_eq!(lost.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["My letter"]);
    let back = Session::recover(&lost[0], fonts()).unwrap();
    assert_eq!((back.name().as_str(), back.words(), back.modified()), ("My letter", 1, true));
    assert_eq!(see(&back), "|xone");
    lost[0].discard().unwrap();
    assert_eq!(std::fs::read_dir(&other.0).unwrap().count(), 0);
    let quiet = Safety::new(&other.0, "x").unwrap();
    quiet.keep(s.draft()).unwrap();
    quiet.give_up();
    // A copy that was still being made comes too late.
    quiet.keep(s.draft()).unwrap();
    drop(quiet);
    assert_eq!(std::fs::read_dir(&other.0).unwrap().count(), 0, "a document that was closed leaves nothing");
    let saved = Safety::new(&other.0, "x").unwrap();
    saved.keep(s.draft()).unwrap();
    saved.clear();
    drop(saved);
    assert_eq!(std::fs::read_dir(&other.0).unwrap().count(), 0, "neither does one that was saved");
}

#[test]
fn copies_outlive_a_panic() {
    let dir = Folder::new("panic");
    let s = open(&p("one"));
    let crash = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let safety = Safety::new(&dir.0, "My letter").unwrap();
        safety.keep(s.draft()).unwrap();
        panic!("something is wrong with Write");
    }));
    assert!(crash.is_err());
    assert_eq!(Safety::lost(&dir.0).len(), 1);
}

// --- Anything -----------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Op {
    Go(Motion, bool),
    Input(String),
    Enter,
    Break,
    Tab(bool),
    Erase(Motion),
    CopyPaste(bool),
    Text(String),
    Undo,
    Redo,
    Click(f32, f32, Unit, bool),
    Letters(CharChange),
    Paras(ParaChange),
    List(Option<ListKind>),
    Restart(i32),
    Continue,
    Chapters(Option<usize>),
    Levels(bool, usize, i32),
    /// Moves a chapter before a heading, or to the end.
    MoveChapter(usize, usize),
    DeleteChapter(usize),
    LevelChapter(usize, bool),
    NewHeading(usize, Beside),
    LevelParas(bool),
    MoveParas(bool),
    Style(usize),
    NewStyle,
    Match,
    Clear,
    Replace(String, String),
    Pages(Scope, PageChange),
    /// Ends a section, or with `None` a column.
    Part(Option<Start>),
    /// Joins a section with the next, whose pages stay unless this is on.
    Join(usize, bool),
    Link(bool),
    Margin(usize, bool),
    Leave,
    PageBreak(bool),
    Numbers(bool, Align),
    Number(bool),
    NoNumbers,
    Insert(bool),
    Take(usize),
    Picture(Change),
    NewTable(usize, usize),
    /// Selects from a place in one section to one in another. There is a page that lies if there was only
    /// one section.
    Across([usize; 4]),
    /// Selects from one cell of a table to another.
    Cells(usize, usize),
    Table(TableChange),
    AlignCells(Align, VAlign),
    /// Brings fields up to date.
    Freshen,
    /// The same when asked, with the table of contents at the caret written anew or not.
    Renew(bool),
    Refer(Refer),
    Note(Noted),
    Source(Sourced),
    Index(Indexed),
}

/// What is done with marks, and with the indexes and tables of authorities made of them.
#[derive(Clone, Debug)]
enum Indexed {
    /// What is selected, or this at the caret. The pages can be bold.
    Mark(&'static str, bool),
    /// A court case, and whether the mark says all about it.
    Case(bool),
    MarkAll(&'static str),
    AllCases,
    /// The marks at the selection say this then, or go.
    Again(Option<&'static str>),
    Insert(Option<usize>, bool),
    Change(Option<usize>, bool),
    Tables(bool),
    ChangeTable(bool),
    Remove,
}

/// What is done with citations and lists of sources.
#[derive(Clone, Debug)]
enum Sourced {
    /// Some of the sources, and whether a page is told.
    Cite(Vec<usize>, bool),
    /// The citation at the caret has these then.
    Change(Vec<usize>),
    List(bool),
    Style(&'static str, NoteKind),
    Listed(usize, Listed),
    Edit(usize),
    Drop(usize),
    Renew,
    /// Text of Zotero from another document, see [`from_zotero`].
    Paste(usize),
}

/// What is done with notes, those at the foot of the page or, where it is on, at the end.
#[derive(Clone, Debug)]
enum Noted {
    Insert(bool, Option<&'static str>),
    /// To the next or the one before.
    Next(bool, bool),
    Cross,
    /// All of one kind, or only the nth of them.
    Convert(bool, Option<usize>),
    Delete(bool, usize),
    Options(Scope, bool, NoteOptions),
    Line(bool, NoteLine),
}

/// What leads from one place in the text to another.
#[derive(Clone, Debug)]
enum Refer {
    Caption(bool, bool, Option<char>),
    /// To one of the things of a kind, with one of what it can say.
    Reference(TargetKind, usize, usize, bool),
    Bookmark(&'static str),
    Forget(&'static str),
    Link(Option<&'static str>, Option<&'static str>),
    Unlink,
    Contents(usize, bool),
    Change(usize, bool),
    Figures,
    RemoveContents,
}

/// What is done with a picture.
#[derive(Clone, Debug)]
enum Change {
    Wrap(Wrapping),
    Size(f32),
    Fit(f32, f32, f32, f32),
    Drop(usize, f32, f32),
    Nudge(Motion),
    Spot(Align, VAlign),
    Layer(Layer),
    Alt(String),
    Replace,
    Reset,
}

fn op() -> impl Strategy<Value = Op> {
    let motion = prop::sample::select(vec![
        Left, Right, WordLeft, WordRight, Up, Down, LineStart, LineEnd, ParaUp, ParaDown, Start, End,
    ]);
    let unit = prop::sample::select(vec![Unit::Char, Unit::Word, Unit::Sentence, Unit::Line, Unit::Para]);
    let on = any::<bool>;
    let kind = prop_oneof![
        Just(TargetKind::Heading),
        Just(TargetKind::Numbered),
        Just(TargetKind::Bookmark),
        Just(TargetKind::Caption("Figure".into())),
        Just(TargetKind::Note(NoteKind::Foot)),
        Just(TargetKind::Note(NoteKind::End)),
    ];
    let name = || prop_oneof![Just("b"), Just("place")];
    let sign = prop_oneof![Just(None), Just(Some('-')), Just(Some('.'))];
    let refer = prop_oneof![
        3 => (any::<bool>(), any::<bool>(), sign).prop_map(|(a, b, s)| Refer::Caption(a, b, s)),
        4 => (kind, 0usize..6, 0usize..6, any::<bool>()).prop_map(|(k, n, s, l)| Refer::Reference(k, n, s, l)),
        2 => name().prop_map(Refer::Bookmark),
        1 => name().prop_map(Refer::Forget),
        3 => (prop_oneof![Just(None), Just(Some("example.org"))], prop_oneof![Just(None), Just(Some("here")), Just(Some(""))])
            .prop_map(|(t, w)| Refer::Link(t, w)),
        1 => Just(Refer::Unlink),
        2 => (1usize..4, any::<bool>()).prop_map(|(l, t)| Refer::Contents(l, t)),
        2 => (1usize..4, any::<bool>()).prop_map(|(l, t)| Refer::Change(l, t)),
        1 => Just(Refer::Figures),
        1 => Just(Refer::RemoveContents),
    ];
    let letters = prop_oneof![
        on().prop_map(CharChange::Bold),
        on().prop_map(CharChange::Italic),
        on().prop_map(|b| CharChange::Underline(b.then_some("wave"))),
        on().prop_map(|b| CharChange::Baseline(if b { Baseline::Super } else { Baseline::Normal })),
        on().prop_map(|b| CharChange::Font(if b { "Arial" } else { "Georgia" }.into())),
        (2u8..90).prop_map(|n| CharChange::Size(f32::from(n) / 2.0)),
        on().prop_map(CharChange::Grow),
        on().prop_map(|b| CharChange::Color(b.then(|| Paint::plain(Rgb(200, 0, 0))))),
        on().prop_map(|b| CharChange::Highlight(b.then_some("yellow"))),
        Just(CharChange::Clear),
    ];
    let align = prop::sample::select(vec![Align::Left, Align::Center, Align::Right, Align::Justify]);
    let paras = prop_oneof![
        align.prop_map(ParaChange::Align),
        (0u8..100).prop_map(|n| ParaChange::Left(f32::from(n))),
        (0u8..100).prop_map(|n| ParaChange::First(f32::from(n) - 50.0)),
        (0u8..50).prop_map(|n| ParaChange::After(f32::from(n))),
        (4u8..12).prop_map(|n| ParaChange::Line(LineHeight::Multiple(f32::from(n) / 4.0))),
        on().prop_map(ParaChange::PageBreakBefore),
        on().prop_map(ParaChange::Deeper),
        Just(ParaChange::Tabs(vec![Tab { at: 100.0, align: TabAlign::Right, leader: Some('.') }])),
        Just(ParaChange::Clear),
    ];
    let starts = prop::sample::select(vec![
        Start::NextPage,
        Start::Continuous,
        Start::NextColumn,
        Start::EvenPage,
        Start::OddPage,
    ]);
    let pages = prop_oneof![
        on().prop_map(PageChange::Landscape),
        (0u8..60).prop_map(|n| PageChange::HeaderFrom(f32::from(n) * 2.0)),
        (0u8..60).prop_map(|n| PageChange::Gutter(f32::from(n))),
        on().prop_map(PageChange::FirstDiffers),
        on().prop_map(PageChange::EvenDiffers),
        on().prop_map(PageChange::Mirrored),
        (300u16..900).prop_map(|n| PageChange::Size(f32::from(n), f32::from(1100 - n))),
        (on(), 0i32..9).prop_map(|(b, n)| PageChange::Numbers("upperRoman".into(), b.then_some(n))),
        prop::option::of((0..3usize, prop::sample::select(vec!['-', ':'])))
            .prop_map(|c| PageChange::ChapterNumber(c.map(|(level, sign)| Chapter { level, sign }))),
        (1..4usize, 10u8..40).prop_map(|(n, s)| PageChange::Columns(Columns::even(n, f32::from(s)))),
        starts.clone().prop_map(PageChange::Start),
    ];
    let scope = prop::sample::select(vec![Scope::Sections, Scope::Selection, Scope::Onward, Scope::Document]);
    let side = prop::sample::select(vec![Align::Left, Align::Center, Align::Right]);
    let list = prop_oneof![
        Just(None),
        (0..8usize).prop_map(|n| Some(ListKind::bullet(n))),
        (0..7usize).prop_map(|n| Some(ListKind::number(n))),
        (0..3usize).prop_map(|n| Some(ListKind::Outline(n))),
    ];
    let far = || -50.0f32..700.0;
    let wraps = vec![Wrapping::Inline, Wrapping::Square, Wrapping::TopBottom, Wrapping::Behind, Wrapping::InFront];
    let picture = prop_oneof![
        4 => prop::sample::select(wraps).prop_map(Change::Wrap),
        1 => (0.0f32..700.0).prop_map(Change::Size),
        1 => (far(), far(), 0.0f32..300.0, 0.0f32..300.0).prop_map(|(x, y, w, h)| Change::Fit(x, y, w, h)),
        3 => (0..3usize, far(), far()).prop_map(|(p, x, y)| Change::Drop(p, x, y)),
        1 => motion.clone().prop_map(Change::Nudge),
        1 => (side.clone(), prop::sample::select(vec![VAlign::Top, VAlign::Bottom])).prop_map(|(a, v)| Change::Spot(a, v)),
        1 => prop::sample::select(vec![Layer::Forward, Layer::Front, Layer::Backward, Layer::Back]).prop_map(Change::Layer),
        1 => "[a-z<&\" ]{0,5}".prop_map(Change::Alt),
        1 => Just(Change::Replace),
        1 => Just(Change::Reset),
    ];
    let line = |on: bool| on.then_some(Line { style: LineStyle::Single, width: 1.5, color: None });
    let edge = prop::sample::select(vec![Edge::All, Edge::Outside, Edge::Inside, Edge::Top, Edge::Right]);
    let table = prop_oneof![
        3 => on().prop_map(|after| TableChange::InsertRows { after }),
        3 => on().prop_map(|after| TableChange::InsertColumns { after }),
        2 => Just(TableChange::DeleteRows),
        2 => Just(TableChange::DeleteColumns),
        1 => Just(TableChange::DeleteTable),
        5 => Just(TableChange::Merge),
        4 => (1..4usize, 1..4usize).prop_map(|(columns, rows)| TableChange::Split { columns, rows }),
        2 => Just(TableChange::SplitTable),
        1 => (0.0f32..300.0).prop_map(TableChange::ColumnWidth),
        2 => (0..5usize, -200.0f32..200.0).prop_map(|(line, by)| TableChange::MoveLine { line, by }),
        1 => (0.0f32..90.0).prop_map(|h| TableChange::RowHeight(RowHeight::AtLeast(h))),
        1 => (0.0f32..90.0).prop_map(|h| TableChange::RowHeight(RowHeight::Exact(h))),
        1 => Just(TableChange::ShareColumns),
        1 => Just(TableChange::ShareRows),
        2 => prop::sample::select(vec![AutoFit::Contents, AutoFit::Window, AutoFit::Fixed]).prop_map(TableChange::Fit),
        1 => on().prop_map(TableChange::Header),
        2 => (edge, on()).prop_map(move |(e, o)| TableChange::Lines(e, line(o))),
        1 => on().prop_map(|b| TableChange::Shade(b.then(|| Paint::plain(Rgb(200, 200, 0))))),
        1 => side.clone().prop_map(TableChange::Place),
        2 => prop::sample::select(vec!["Table Grid", "Plain Table 3", "Grid Table 4 Accent 1", "List Table 7 Colorful"])
            .prop_map(|n| TableChange::Style(n.into())),
        1 => (on(), on(), on(), on(), on(), on()).prop_map(|(header, total, rows, first, last, columns)| {
            TableChange::Parts(Parts { header, total, rows, first, last, columns })
        }),
    ];
    let down = prop::sample::select(vec![VAlign::Top, VAlign::Center, VAlign::Bottom]);
    let places = vec![NotePlace::PageBottom, NotePlace::BelowText, NotePlace::SectionEnd, NotePlace::DocumentEnd];
    let restart = prop::sample::select(vec![Restart::Never, Restart::EachSection, Restart::EachPage]);
    let options = (on(), prop::sample::select(places), prop::option::of(1..4usize), 1..9i32, restart).prop_map(
        |(end, place, columns, start, restart)| {
            let usual = NoteOptions::usual(if end { NoteKind::End } else { NoteKind::Foot });
            // Each kind has two places of its own.
            let own = end == matches!(place, NotePlace::SectionEnd | NotePlace::DocumentEnd);
            let place = if own { place } else { usual.place };
            // Endnotes have no pages of their own.
            let restart = if end && restart == Restart::EachPage { Restart::Never } else { restart };
            let columns = columns.filter(|_| !end);
            (end, NoteOptions { place, columns, format: "upperLetter".into(), start, restart })
        },
    );
    let lines = prop::sample::select(vec![NoteLine::Short, NoteLine::Full, NoteLine::None]);
    let noted = prop_oneof![
        6 => (on(), prop_oneof![4 => Just(None), 1 => Just(Some("*")), 1 => Just(Some("ab"))])
            .prop_map(|(end, own)| Noted::Insert(end, own)),
        2 => (on(), on()).prop_map(|(end, after)| Noted::Next(end, after)),
        2 => Just(Noted::Cross),
        2 => (on(), prop::option::of(0..5usize)).prop_map(|(end, n)| Noted::Convert(end, n)),
        1 => (on(), 0..5usize).prop_map(|(end, n)| Noted::Delete(end, n)),
        2 => (scope.clone(), options).prop_map(|(s, (end, o))| Noted::Options(s, end, o)),
        1 => (on(), lines).prop_map(|(end, l)| Noted::Line(end, l)),
    ];
    let some = || prop::collection::vec(0..4usize, 0..4);
    let styles = vec!["apa", "ieee", "chicago-notes-bibliography", "nature", "oscola"];
    let notes = prop::sample::select(NoteKind::ALL.to_vec());
    let sourced = prop_oneof![
        6 => (prop::collection::vec(0..4usize, 1..4), on()).prop_map(|(n, page)| Sourced::Cite(n, page)),
        2 => some().prop_map(Sourced::Change),
        2 => on().prop_map(Sourced::List),
        3 => (prop::sample::select(styles), notes).prop_map(|(s, n)| Sourced::Style(s, n)),
        1 => (0..4usize, prop::sample::select(vec![Listed::Cited, Listed::Always, Listed::Never]))
            .prop_map(|(n, l)| Sourced::Listed(n, l)),
        1 => (0..4usize).prop_map(Sourced::Edit),
        1 => (0..4usize).prop_map(Sourced::Drop),
        1 => Just(Sourced::Renew),
        2 => (0..3usize).prop_map(Sourced::Paste),
    ];
    let entry = || prop::sample::select(vec!["words", "words:some", "Apple; pear:core", ":"]);
    let columns = || prop::option::of(1..4usize);
    let indexed = prop_oneof![
        6 => (entry(), on()).prop_map(|(e, b)| Indexed::Mark(e, b)),
        2 => on().prop_map(Indexed::Case),
        2 => prop::sample::select(vec!["words", "Figure", "item"]).prop_map(Indexed::MarkAll),
        1 => Just(Indexed::AllCases),
        2 => prop::option::of(entry()).prop_map(Indexed::Again),
        5 => (columns(), on()).prop_map(|(n, b)| Indexed::Insert(n, b)),
        4 => (columns(), on()).prop_map(|(n, b)| Indexed::Change(n, b)),
        2 => on().prop_map(Indexed::Tables),
        2 => on().prop_map(Indexed::ChangeTable),
        2 => Just(Indexed::Remove),
    ];
    prop_oneof![
        12 => sourced.prop_map(Op::Source),
        12 => indexed.prop_map(Op::Index),
        12 => noted.prop_map(Op::Note),
        2 => (1..4usize, 1..4usize).prop_map(|(r, c)| Op::NewTable(r, c)),
        8 => (any::<usize>(), any::<usize>()).prop_map(|(a, z)| Op::Cells(a, z)),
        3 => any::<[usize; 4]>().prop_map(Op::Across),
        10 => table.prop_map(Op::Table),
        1 => (side.clone(), down).prop_map(|(a, d)| Op::AlignCells(a, d)),
        3 => on().prop_map(Op::Insert),
        6 => any::<usize>().prop_map(Op::Take),
        10 => picture.prop_map(Op::Picture),
        4 => (scope, pages).prop_map(|(s, c)| Op::Pages(s, c)),
        3 => prop::option::weighted(0.8, starts).prop_map(Op::Part),
        2 => (any::<usize>(), on()).prop_map(|(n, first)| Op::Join(n, first)),
        2 => on().prop_map(Op::Link),
        2 => (0..4usize, on()).prop_map(|(p, f)| Op::Margin(p, f)),
        2 => Just(Op::Leave),
        2 => on().prop_map(Op::PageBreak),
        1 => (on(), side).prop_map(|(f, a)| Op::Numbers(f, a)),
        1 => on().prop_map(Op::Number),
        1 => Just(Op::NoNumbers),
        4 => letters.prop_map(Op::Letters),
        3 => paras.prop_map(Op::Paras),
        3 => list.prop_map(Op::List),
        1 => (1..20i32).prop_map(Op::Restart),
        1 => Just(Op::Continue),
        1 => prop::option::of(0..CHAPTERS).prop_map(Op::Chapters),
        1 => (any::<bool>(), 0..9usize, 1..5i32).prop_map(|(c, l, n)| Op::Levels(c, l, n)),
        2 => (0..9usize, 0..9usize).prop_map(|(n, to)| Op::MoveChapter(n, to)),
        1 => (0..9usize).prop_map(Op::DeleteChapter),
        2 => (0..9usize, on()).prop_map(|(n, b)| Op::LevelChapter(n, b)),
        2 => (0..9usize, prop::sample::select(vec![Beside::Before, Beside::After, Beside::Below]))
            .prop_map(|(n, b)| Op::NewHeading(n, b)),
        2 => on().prop_map(Op::LevelParas),
        3 => on().prop_map(Op::MoveParas),
        2 => any::<usize>().prop_map(Op::Style),
        1 => Just(Op::NewStyle),
        1 => Just(Op::Match),
        1 => Just(Op::Clear),
        1 => ("[a-z ]{1,2}", "[a-z ]{0,3}").prop_map(|(q, w)| Op::Replace(q, w)),
        8 => (motion.clone(), any::<bool>()).prop_map(|(m, e)| Op::Go(m, e)),
        3 => "[a-z ,é\u{5d0}👩]{1,3}".prop_map(Op::Input),
        2 => Just(Op::Enter),
        1 => Just(Op::Break),
        1 => any::<bool>().prop_map(Op::Tab),
        3 => motion.prop_map(Op::Erase),
        2 => any::<bool>().prop_map(Op::CopyPaste),
        1 => "[a-z\n]{1,5}".prop_map(Op::Text),
        2 => Just(Op::Undo),
        1 => Just(Op::Redo),
        3 => Just(Op::Freshen),
        2 => on().prop_map(Op::Renew),
        8 => refer.prop_map(Op::Refer),
        3 => (0.0f32..600.0, 0.0f32..300.0, unit, any::<bool>()).prop_map(|(x, y, u, e)| Op::Click(x, y, u, e)),
    ]
}

fn noted(s: &mut Session, n: Noted) -> Result<(), Error> {
    let of = |end: bool| if end { NoteKind::End } else { NoteKind::Foot };
    match n {
        Noted::Insert(end, own) => {
            let can = s.can_note();
            let before = s.notes(of(end)).len();
            s.insert_note(of(end), own)?;
            assert!(can && s.note_here().is_some_and(|n| n.kind == of(end)), "not in the new note: {}", see(s));
            // The selection stays, and so do the notes in it.
            assert_eq!(s.notes(of(end)).len(), before + 1);
            Ok(())
        }
        Noted::Next(end, after) => {
            assert_eq!(s.next_note(of(end), after), !s.notes(of(end)).is_empty(), "{}", see(s));
            Ok(())
        }
        Noted::Cross => {
            s.cross_note();
            Ok(())
        }
        Noted::Convert(end, n) => {
            let (from, to) = (s.notes(of(end)), s.notes(of(!end)));
            let some = n.map_or(from.clone(), |n| from.get(n).cloned().into_iter().collect());
            s.convert_notes(&some)?;
            let left = (s.notes(of(end)).len(), s.notes(of(!end)).len());
            assert_eq!(left, (from.len() - some.len(), to.len() + some.len()), "{}", see(s));
            Ok(())
        }
        Noted::Delete(end, n) => {
            let all = s.notes(of(end));
            let Some(note) = all.get(n) else { return Ok(()) };
            s.delete_note(note)?;
            assert!(!s.notes(of(end)).contains(note), "{}", see(s));
            Ok(())
        }
        Noted::Options(scope, end, options) => s.change_pages(scope, &[PageChange::Notes(of(end), options)]),
        Noted::Line(end, line) => {
            s.set_note_line(of(end), line)?;
            assert_eq!(s.snapshot().note_line(of(end)), line);
            Ok(())
        }
    }
}

const SOURCES: &str = "@book{a, author = {Ada Poe}, title = {The Raven}, year = 1845, publisher = {Wiley}}
@article{b, author = {Bo Lee and Cy Hall}, title = {On Birds}, journal = {Nature}, year = 1960, volume = 4}
@book{c, author = {Ada Poe}, title = {The Bells}, year = 1845, publisher = {Wiley}}
@misc{d, title = {Nobody}}";

/// A paragraph with a citation that Zotero wrote: of a book that others know as well, one of whose sources nothing is
/// known, or one in a box.
fn from_zotero(which: usize) -> Clip {
    let raven = r#"{"id":1,"uris":["http://zotero.org/1"],"itemData":{"id":1,"type":"book","title":"The Raven","author":[{"family":"Poe","given":"Ada"}],"issued":{"date-parts":[[1845]]}}}"#;
    let items = if which == 1 { format!(r#"{{"id":2,"uris":["http://zotero.org/2"]}},{raven}"#) } else { raven.into() };
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let cite = format!(
        "{}<w:r><w:instrText> ADDIN ZOTERO_ITEM CSL_CITATION {{\"citationID\":\"a\",\"properties\":{{\
         \"plainCitation\":\"(Poe)\",\"noteIndex\":0}},\"citationItems\":[{items}]}} </w:instrText></w:r>{}\
         <w:r><w:t>(Poe)</w:t></w:r>{}",
        mark("begin"),
        mark("separate"),
        mark("end")
    );
    let there = if which == 2 { text_in_shape(&format!("<w:p>{cite}</w:p>")) } else { cite };
    let mut s = open(&format!("<w:p><w:r><w:t>cited</w:t></w:r>{there}</w:p>"));
    s.select_all();
    s.copy().expect("there is something")
}

fn sourced(s: &mut Session, what: Sourced) -> Result<(), Error> {
    if !matches!(what, Sourced::Renew | Sourced::Style(..)) {
        s.import_sources(SOURCES.as_bytes())?;
    }
    let mut all = s.sources();
    all.sort_by_key(|s| s.data.get("title").map(|t| t.to_string()));
    let cites = |n: Vec<usize>, page: bool| -> Vec<Cite> {
        let one = |n: usize| Cite { locator: page.then(|| "7".into()), ..Cite::of(&all[n % all.len()].key) };
        n.into_iter().map(one).collect()
    };
    match what {
        Sourced::Cite(n, page) => {
            let (can, before) = (s.can_cite(), s.snapshot().citations().len());
            let done = s.cite(&cites(n, page));
            assert_eq!(can, done.is_ok(), "{}: {done:?}", see(s));
            assert_eq!(s.snapshot().citations().len(), before + usize::from(can), "{}", see(s));
            Ok(())
        }
        Sourced::Change(n) => {
            let Some(c) = s.citation_here() else { return Ok(()) };
            let before = s.snapshot().citations().len();
            let gone = usize::from(n.is_empty());
            s.change_citation(&c, &cites(n, false))?;
            assert_eq!(s.snapshot().citations().len(), before - gone, "{}", see(s));
            Ok(())
        }
        Sourced::List(titled) => {
            let can = s.takes_contents();
            s.insert_source_list(titled.then_some("References"))?;
            assert!(!can || s.has_source_list());
            Ok(())
        }
        Sourced::Style(name, notes) => {
            let id = format!("http://www.zotero.org/styles/{name}");
            s.set_cite_style(&CiteStyle { id: id.clone(), language: "en-US".into(), notes: Some(notes) })?;
            assert_eq!(s.cite_style().unwrap().id, id);
            Ok(())
        }
        Sourced::Listed(n, listed) => {
            let key = &all[n % all.len()].key;
            s.list_source(key, listed)?;
            assert!(s.listed_source(key).is_none_or(|l| l == listed));
            Ok(())
        }
        Sourced::Edit(n) => {
            let mut one = all[n % all.len()].clone();
            one.data.insert("edition".into(), "3".into());
            s.put_source(Some(&one.key), &one.data).map(drop)
        }
        Sourced::Drop(n) => match s.remove_source(&all[n % all.len()].key) {
            Err(Error::Cited) => Ok(()),
            done => done,
        },
        Sourced::Renew => s.renew_citations(),
        Sourced::Paste(which) => s.paste(&from_zotero(which)),
    }
}

/// How each part of the text that is not in an index or a table looks as a page.
fn pages_of_text(s: &Session) -> HashMap<NodeId, Section> {
    let snap = s.snapshot();
    let mut all = section_of_blocks(s);
    all.retain(|id, _| snap.body().para(*id).is_some_and(|p| !p.shows_nothing()));
    all.retain(|id, _| snap.written_at(Pos { para: *id, at: 0 }).is_none());
    all
}

/// The paragraphs of the tables of contents that came with a title.
fn ready_made(blocks: &[Block]) -> Vec<NodeId> {
    let of = |b: &Block| match b {
        Block::Group(g) if g.shell.contains("docPartGallery") => g.paras().iter().map(|p| p.id).collect(),
        Block::Group(g) => ready_made(&g.kids),
        _ => Vec::new(),
    };
    blocks.iter().flat_map(of).collect()
}

fn indexed(s: &mut Session, what: Indexed) -> Result<(), Error> {
    let index = |columns: Option<usize>, plain: bool| Index {
        plan: IndexPlan { columns, heading: (!plain).then(|| "A".into()), run_in: plain, ..IndexPlan::default() },
        leader: plain.then_some('.'),
    };
    let table = |category: usize, heading: bool| Authorities {
        plan: AuthorityPlan { category, heading, passim: heading, ..AuthorityPlan::default() },
        leader: heading.then_some('-'),
    };
    let entry = |text: &str, bold: bool| {
        let mark = IndexMark::parted(&Rich::plain(text)).unwrap_or_else(|| IndexMark::of(Rich::plain(text)));
        Entry::Index(IndexMark { paged: Paged { bold, ..Paged::default() }, ..mark })
    };
    let case = |told: bool| {
        let long = told.then(|| Rich::plain("some words, 12"));
        let category = told.then_some(2);
        Entry::Authority(AuthorityMark { long, short: "words".into(), category, ..AuthorityMark::default() })
    };
    let marks = |s: &Session| s.snapshot().entries(&s.layout().formats).len();
    let (before, was) = (marks(s), pages_of_text(s));
    let mut added = 0;
    match what {
        Indexed::Mark(..) | Indexed::Case(_) => {
            let new = match what {
                Indexed::Mark(text, bold) => match s.selected_term() {
                    Some(term) => Entry::Index(IndexMark::of(term)),
                    None => entry(text, bold),
                },
                _ => case(matches!(what, Indexed::Case(true))),
            };
            // What is worked out from the text can still be waiting for that.
            s.freshen()?;
            let (can, looks) = (s.can_mark(), see(s));
            let done = s.mark_entry(&new);
            assert_eq!(can, done.is_ok(), "{done:?}: {}", see(s));
            if can {
                added = 1;
                assert!(s.entries_here().iter().any(|e| e.1 == new), "{new:?} is not in {:?}", s.entries_here());
                // Lists can have another line now, and citations that were pasted read as those here. Nothing else shows.
                let fields = s.snapshot().body().fields();
                let lists = fields.iter().any(|f| ["TOC", "TOA", "INDEX"].contains(&f.name().as_str()));
                assert!(lists || !s.snapshot().citations().is_empty() || looks == see(s), "{looks} is now {}", see(s));
            }
        }
        Indexed::MarkAll(words) => added = s.mark_all(&entry("all of them", false), words)?,
        Indexed::AllCases => added = s.mark_all(&case(true), "some words")?,
        Indexed::Again(to) => {
            let Some((at, _)) = s.entries_here().pop() else { return Ok(()) };
            if let Some(text) = to {
                s.change_entry(at, &entry(text, true))?;
            } else {
                s.remove_entry(at)?;
            }
            assert_eq!(marks(s), before - usize::from(to.is_none()), "{}", see(s));
            return Ok(());
        }
        Indexed::Insert(columns, plain) => {
            let count = |s: &Session| s.snapshot().body().fields().iter().filter(|f| f.name() == "INDEX").count();
            let (can, all) = (s.takes_contents(), count(s));
            s.insert_index(&index(columns, plain))?;
            assert_eq!(count(s), all + usize::from(can), "{}", see(s));
        }
        Indexed::Change(columns, plain) => {
            if s.list_here() == Some(Listing::Index) {
                let new = index(columns, plain);
                s.change_index(&new)?;
                assert_eq!(s.list_here(), Some(Listing::Index), "{}", see(s));
                assert_eq!(s.index().map(|x| (x.plan.run_in, x.plan.heading)), Some((plain, new.plan.heading)));
            }
        }
        Indexed::Tables(headed) => s.insert_authorities(&[table(1, headed), table(2, headed)])?,
        Indexed::ChangeTable(headed) => {
            if s.list_here() == Some(Listing::Authorities) {
                let new = table(2, headed);
                s.change_authorities(&new)?;
                assert_eq!(s.authorities().map(|t| t.plan), Some(new.plan), "{}", see(s));
            }
        }
        Indexed::Remove => {
            // The title of a ready-made table goes with it, and so does what was marked there.
            let titled: Vec<NodeId> = {
                let all = s.snapshot().entries(&s.layout().formats);
                let paras = ready_made(&s.snapshot().body().blocks);
                all.iter().map(|e| e.0.range.start.para).filter(|p| paras.contains(p)).collect()
            };
            s.remove_list()?;
            let gone = titled.iter().filter(|p| s.snapshot().para(**p).is_none()).count();
            assert_eq!(marks(s), before - gone, "{}", see(s));
            return Ok(());
        }
    }
    assert_eq!(marks(s), before + added, "{}", see(s));
    let now = pages_of_text(s);
    for (id, then) in &was {
        assert!(now.get(id).is_none_or(|n| n.same_pages(then)), "text that stays looks different: {}", see(s));
    }
    Ok(())
}

fn refer(s: &mut Session, r: Refer) -> Result<(), Error> {
    match r {
        Refer::Caption(above, bare, sign) => {
            let numbers = CaptionNumbers { chapter: sign.map(|sign| Chapter { level: 0, sign }), ..Default::default() };
            let new = Caption { label: "Figure".into(), text: "text".into(), numbers, bare };
            let can = s.captioned().is_some();
            s.next_caption(&new, above);
            s.insert_caption(&new, above)?;
            assert!(!can || s.caption_kinds().iter().any(|k| k.label == "Figure"));
            Ok(())
        }
        Refer::Reference(kind, nth, show, link) => {
            let all = s.targets(&kind);
            let Some(to) = all.get(nth % all.len().max(1)) else { return Ok(()) };
            let shows = kind.shows();
            s.insert_reference(to, &Reference { show: shows[show % shows.len()], link, ..Default::default() })
        }
        Refer::Bookmark(name) => {
            let before = see(s);
            s.set_bookmark(name)?;
            assert!(s.go_to_bookmark(name).unwrap(), "from {before}\nto {}: {:?}", see(s), s.bookmarks());
            Ok(())
        }
        Refer::Forget(name) => {
            s.delete_bookmark(name).unwrap();
            assert!(!s.go_to_bookmark(name).unwrap());
            Ok(())
        }
        Refer::Link(to, text) => {
            let to = to.map_or(LinkGoal::Top, |a| LinkGoal::Address(a.into()));
            s.set_link(&to, text)
        }
        Refer::Unlink => {
            let was = s.link_here();
            s.remove_link()?;
            // Another one may begin right where it ended.
            assert!(s.link_here().is_none_or(|l| was.is_some_and(|w| w.to != l.to)), "{}", see(s));
            Ok(())
        }
        Refer::Contents(levels, titled) => s.insert_contents(&Contents::headings(levels), titled),
        Refer::Figures => s.insert_contents(&Contents::figures("Figure"), false),
        Refer::Change(levels, led) => {
            let Some(now) = s.contents() else { return Ok(()) };
            let new = Contents { leader: led.then_some('.'), ..Contents::headings(levels) };
            s.change_contents(&new)?;
            let is = s.contents();
            assert!(is.as_ref().is_some_and(|c| c.plan == new.plan), "{now:?} is {is:?}: {}", see(s));
            Ok(())
        }
        Refer::RemoveContents => {
            s.remove_list().unwrap();
            Ok(())
        }
    }
}

fn mixed() -> String {
    let link = "<w:p><w:r><w:t>see </w:t></w:r><w:hyperlink r:id=\"rId1\"><w:r><w:t>this link</w:t></w:r></w:hyperlink><w:bookmarkStart w:id=\"1\" w:name=\"b\"/><w:r><w:t>.</w:t></w:r><w:bookmarkEnd w:id=\"1\"/></w:p>";
    let item = "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>item</w:t></w:r></w:p>";
    let page = "<w:p><w:r><w:t>page </w:t></w:r><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>12</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:br/><w:t>new line</w:t></w:r></w:p>";
    let chapter =
        |t: &str| format!("<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>");
    let text = p(&"some words to wrap ".repeat(12));
    let field = |code: &str| {
        let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
        let code = format!("<w:r><w:instrText>{code}</w:instrText></w:r>");
        format!("{}{code}{}<w:r><w:t>8</w:t></w:r>{}", mark("begin"), mark("separate"), mark("end"))
    };
    let figure = |id: usize| {
        let (from, to) =
            (format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"f{id}\"/>"), format!("<w:bookmarkEnd w:id=\"{id}\"/>"));
        format!("<w:p>{from}<w:r><w:t>Figure </w:t></w:r>{}{to}</w:p>", field("SEQ Figure"))
    };
    let told = format!("<w:p>{}{}{}</w:p>", field("REF f7"), field("PAGEREF f7 \\p"), field("STYLEREF 1"));
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let begin = format!("{}<w:r><w:instrText>TOC \\o \\h</w:instrText></w:r>{}", mark("begin"), mark("separate"));
    let contents = format!("<w:p>{begin}<w:r><w:t>old</w:t></w:r></w:p><w:p>{}</w:p>", mark("end"));
    // Beside the text, where notes can be made too.
    let frame = "<w:p><w:pPr><w:framePr w:w=\"2000\" w:hSpace=\"180\" w:wrap=\"around\" w:hAnchor=\"margin\" w:vAnchor=\"text\" w:x=\"6000\" w:y=\"100\"/></w:pPr><w:r><w:t>beside</w:t></w:r></w:p>";
    let float = "<w:tbl><w:tblPr><w:tblpPr w:horzAnchor=\"margin\" w:vertAnchor=\"text\" w:tblpX=\"3000\" w:tblpY=\"200\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"1500\"/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>afloat</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
    [
        link,
        &table(),
        item,
        &contents,
        &chapter("one"),
        &figure(6),
        &text,
        page,
        &chapter("two"),
        &figure(7),
        &told,
        frame,
        float,
        "<w:p/>",
    ]
    .concat()
}

fn picture(wide: bool) -> NewPicture {
    NewPicture::of(if wide { png_bytes(900, 90) } else { png_bytes(60, 80) }).unwrap()
}

/// `CASES=5000` looks harder than there is time for on every run.
fn config() -> ProptestConfig {
    let cases = std::env::var("CASES").ok().and_then(|c| c.parse().ok()).unwrap_or(60);
    ProptestConfig { cases, failure_persistence: None, ..ProptestConfig::default() }
}

/// Whether the selection looks as this change asks for.
fn took(look: &Look, c: &CharChange) -> bool {
    match c {
        CharChange::Bold(on) => look.letter(|f| f.bold) == Some(*on),
        CharChange::Italic(on) => look.letter(|f| f.italic) == Some(*on),
        CharChange::Underline(kind) => look.letter(|f| f.underline.is_some()) == Some(kind.is_some()),
        CharChange::Baseline(b) => look.letter(|f| f.baseline) == Some(*b),
        CharChange::Font(name) => look.letter(|f| f.ascii.clone()).as_ref() == Some(name),
        CharChange::Size(n) => look.letter(|f| f.size) == Some(*n),
        CharChange::Color(p) => look.letter(|f| f.color) == Some(p.map(|p| p.rgb)),
        CharChange::Highlight(h) => look.letter(|f| f.highlight.is_some()) == Some(h.is_some()),
        _ => true,
    }
}

/// A letter that its own font does not have comes from the same other font, whatever was drawn before.
#[test]
fn borrowed_letters() {
    let mut s = open("<w:p/>");
    s.format(&CharChange::Font("Georgia".into())).unwrap();
    s.input("אx").unwrap();
    assert_eq!(places(s.layout()), places(&Engine::new(fonts()).layout(s.snapshot())));
}

/// A page number that is put in a table goes along when the numbers begin somewhere else.
#[test]
fn page_numbers_in_tables() {
    let mut s = open(&table());
    s.go(Down, false);
    assert!(see(&s).contains("|a1"));
    s.number_here(false).unwrap();
    s.change_pages(Scope::Sections, &[PageChange::Numbers("upperRoman".into(), Some(2))]).unwrap();
    s.change_pages(Scope::Sections, &[PageChange::HeaderFrom(0.0)]).unwrap();
    s.undo().unwrap();
    assert_eq!(places(s.layout()), places(&Engine::new(fonts()).layout(s.snapshot())));
}

/// All tables in the text, those inside others too.
fn tables(s: &write_doc::Snapshot) -> Vec<std::sync::Arc<Group>> {
    fn walk(blocks: &[Block], out: &mut Vec<std::sync::Arc<Group>>) {
        for b in blocks {
            if let Block::Group(g) = b {
                out.extend((g.kind == GroupKind::Table).then(|| g.clone()));
                walk(&g.kids, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&s.body().blocks, &mut out);
    out
}

/// What would make another program refuse a table, or show it in another way.
fn unsound(t: &Group) -> Option<String> {
    let grid = Grid::of(t);
    let shell = t.shell.matches("<w:gridCol ").count();
    if shell != grid.columns {
        return Some(format!("{} columns of which {shell} have a width", grid.columns));
    }
    for (r, row) in grid.rows.iter().enumerate() {
        let end = row.cells.last().map(|c| c.columns.end);
        if end.is_none_or(|e| e > grid.columns) || row.cells.first().is_some_and(|c| c.columns.start > 0) {
            return Some(format!("row {r} ends at {end:?} of {}", grid.columns));
        }
        for c in &row.cells {
            if !matches!(c.group.kids.last(), Some(Block::Para(_))) {
                return Some(format!("a cell in row {r} does not end with a paragraph"));
            }
            let above = r.checked_sub(1).map(|r| &grid.rows[r]);
            let same = above.and_then(|a| a.cells.iter().find(|a| a.columns == c.columns));
            if c.merge == Merge::Continue && same.is_none_or(|a| a.merge == Merge::None) {
                return Some(format!("a cell in row {r} goes on from nothing"));
            }
        }
    }
    None
}

/// The section of every block of the body.
/// The section of each block. A header without anything in it is no other than none: text that has none needs one
/// after a section that has some.
fn section_of_blocks(s: &Session) -> HashMap<NodeId, Section> {
    let snap = s.snapshot();
    let shows = |part: &str| {
        let story = snap.stories.iter().find(|s| *s.part == *part);
        story.is_some_and(|s| s.paras().iter().any(|p| !p.is_empty()))
    };
    let mut all = s.layout().sections.to_vec();
    for x in &mut all {
        x.headers.retain(|_, part| shows(part));
        x.footers.retain(|_, part| shows(part));
    }
    let blocks = &snap.body().blocks;
    all.iter().flat_map(|x| blocks[x.blocks.clone()].iter().map(|b| (b.id(), x.clone()))).collect()
}

/// The blocks that a change to the pages of a part of the document leaves alone.
fn spared(s: &Session, scope: Scope) -> Vec<NodeId> {
    let blocks = &s.snapshot().body().blocks;
    let find = |id: NodeId| blocks.iter().position(|b| b.find_para(&mut |p| (p.id == id).then_some(())).is_some());
    let Some((from, to)) = s.snapshot().ordered(s.selection()) else { return vec![] };
    let (Some(a), Some(z)) = (find(from.para), find(to.para)) else { return vec![] };
    // Marks between the paragraphs show nothing. The setup at the end is written anew when it changes, so it is not
    // looked for either.
    let shows = |b: &Block| matches!(b, Block::Para(_) | Block::Group(_));
    let all = blocks.iter().enumerate().filter(|b| shows(b.1)).map(|(n, b)| (n, b.id()));
    match scope {
        Scope::Selection => {
            // An empty paragraph right below, where the section ends, is there for just that.
            let end = (z + 1..blocks.len()).find(|n| shows(&blocks[*n])).filter(|n| {
                blocks[*n].find_para(&mut |p| (p.is_empty() && p.props.has("sectPr")).then_some(())).is_some()
            });
            all.filter(|(n, _)| *n < a || *n > z && Some(*n) != end).map(|b| b.1).collect()
        }
        Scope::Onward => all.filter(|(n, _)| *n < a).map(|b| b.1).collect(),
        _ => vec![],
    }
}

/// The blocks that look the same whatever becomes of the selected text. None when only a break is selected.
fn untouched(s: &Session) -> Vec<NodeId> {
    let from = s.snapshot().ordered(s.selection()).map(|(from, _)| from.para);
    let top = s.snapshot().body().blocks.iter().any(|b| Some(b.id()) == from);
    if s.any_selected() && top && s.break_beside(Left).is_none() { spared(s, Scope::Selection) } else { vec![] }
}

fn words(s: &Session) -> Vec<String> {
    let text = s.snapshot().body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join(" ");
    text.split_whitespace().map(String::from).collect()
}

/// Every paragraph with text, in no order of the document.
fn words_of(s: &Session) -> Vec<String> {
    let mut all: Vec<String> =
        s.snapshot().body().paras().iter().map(|p| p.plain()).filter(|t| !t.is_empty()).collect();
    all.sort();
    all
}

/// The blocks from a heading to the next one that is no deeper, and what else may have other pages after that
/// moved.
fn chapter_blocks(s: &Session, n: usize) -> HashSet<NodeId> {
    let all = s.headings();
    let Some(h) = all.get(n) else { return HashSet::new() };
    let end = all[n + 1..].iter().find(|o| o.level <= h.level).map(|o| o.para);
    let holds = |b: &Block, id: NodeId| b.find_para(&mut |p| (p.id == id).then_some(())).is_some();
    let blocks = &s.snapshot().body().blocks;
    let own = blocks.iter().skip_while(|b| !holds(b, h.para)).take_while(|b| end.is_none_or(|e| !holds(b, e)));
    // The setup at the end is that of whatever comes last.
    own.chain(blocks.last()).map(Block::id).collect()
}

/// What came of a change, unless it was refused because Write keeps the text there up to date itself, or because an
/// empty note would go.
fn made<T>(done: Result<T, Error>) -> Option<T> {
    match done {
        Err(Error::Told | Error::EmptyNote(_)) => None,
        done => Some(done.unwrap()),
    }
}

/// Does all of this to the mixed document, and looks after each step whether all is well.
fn all_of(ops: Vec<Op>) -> Result<(), TestCaseError> {
    let mut s = open(&mixed());
    let (start, first) = (see(&s).replace('|', ""), s.snapshot().clone());
    for op in ops {
        let what = format!("{op:?}");
        match op {
            Op::Go(m, e) => s.go(m, e),
            Op::Input(t) => {
                let was = s.snapshot().clone();
                if made(s.input(&t)).is_none() {
                    prop_assert!(was.same(s.snapshot()), "{} changed something: {}", what, see(&s));
                }
            }
            Op::Enter => _ = made(s.enter()),
            Op::Break => _ = made(s.line_break()),
            Op::Tab(b) => _ = made(s.tab(b)),
            Op::Erase(m) => {
                let (was, spared) = (section_of_blocks(&s), untouched(&s));
                made(s.erase(m));
                let now = section_of_blocks(&s);
                for id in spared {
                    prop_assert!(now.get(&id).is_none_or(|n| n.same_pages(&was[&id])), "text that goes: {}", see(&s));
                }
            }
            Op::CopyPaste(cut) => {
                let (was, spared) = (section_of_blocks(&s), untouched(&s));
                let clip = if cut { made(s.cut()).flatten() } else { s.copy() };
                if let Some(c) = clip {
                    // Text that is not selected comes before it then.
                    s.go(ParaDown, false);
                    s.go(ParaDown, false);
                    made(s.paste(&c));
                }
                let now = section_of_blocks(&s);
                for id in spared {
                    prop_assert!(now.get(&id).is_none_or(|n| n.same_pages(&was[&id])), "text that moves: {}", see(&s));
                }
            }
            Op::Text(t) => _ = made(s.paste_text(&t)),
            Op::Undo => s.undo().unwrap(),
            Op::Redo => s.redo().unwrap(),
            Op::Freshen => {
                let (undo, redo, was) = (s.can_undo(), s.can_redo(), s.is_stale());
                s.freshen().unwrap();
                prop_assert!(!s.is_stale());
                prop_assert_eq!((undo, redo), (s.can_undo(), s.can_redo()));
                let figures = s.snapshot().body().fields().into_iter().filter(|f| f.name() == "SEQ");
                let shown = |f: Field<Pos>| {
                    s.snapshot().para(f.result.start.para).unwrap().plain_in(f.result.start.at..f.result.end.at)
                };
                let numbers: Vec<String> = figures.map(shown).collect();
                let right: Vec<String> = (1..=numbers.len()).map(|n| n.to_string()).collect();
                let anew = s.snapshot().body().fields().iter().any(|f| f.name() == "SEQ" && f.parts().has('s'));
                prop_assert!(!was || anew || numbers == right, "{:?}", numbers);
                // There is nothing left to do then.
                if was {
                    let done = s.snapshot().clone();
                    s.renew().unwrap();
                    prop_assert!(std::sync::Arc::ptr_eq(&done, s.snapshot()), "not settled: {}", see(&s));
                    // Written anew, all citations say the same. Their looks can be other ones.
                    let said = |s: &Session| {
                        let all = s.snapshot().stories.iter().flat_map(|t| t.paras());
                        all.map(|p| p.plain()).collect::<Vec<_>>()
                    };
                    let before = said(&s);
                    s.renew_citations().unwrap();
                    prop_assert_eq!(before, said(&s), "citations are out of date");
                }
            }
            Op::Refer(r) => {
                let (was, before) = (s.snapshot().clone(), s.selection());
                let done = refer(&mut s, r);
                // What cannot be done leaves all as it was.
                if done.is_err() {
                    prop_assert!(was.stories == s.snapshot().stories, "{} left something: {}", what, see(&s));
                    prop_assert_eq!(before, s.selection());
                }
            }
            Op::Source(what) => {
                let took = sourced(&mut s, what.clone());
                prop_assert!(matches!(took, Ok(()) | Err(Error::Told)), "{:?}: {:?}: {}", what, took, see(&s));
            }
            Op::Index(what) => {
                let took = indexed(&mut s, what.clone());
                let fine =
                    matches!(took, Ok(()) | Err(Error::Told | Error::Stays(_) | Error::NoMark | Error::MarkInList));
                // A narrow page can have no room for the columns.
                let narrow = matches!(&took, Err(Error::Edit(e)) if e.to_string().contains("too narrow"));
                prop_assert!(fine || narrow, "{:?}: {:?}: {}", what, took, see(&s));
            }
            Op::Note(n) => {
                let (was, before) = (s.snapshot().clone(), s.selection());
                if let Err(e) = noted(&mut s, n) {
                    prop_assert!(!matches!(e, Error::Edit(write_doc::Error::Xml(_))), "{}: {e}", what);
                    prop_assert!(was.stories == s.snapshot().stories, "{} left something: {}", what, see(&s));
                    prop_assert_eq!(before, s.selection());
                }
            }
            Op::Renew(contents) => match if contents { s.renew_list() } else { s.renew() } {
                Err(Error::Stays(_)) => {}
                done => done.unwrap(),
            },
            Op::Click(x, y, u, e) => s.press(0, x, y, u, e).unwrap(),
            Op::Letters(c) => {
                s.format(&c).unwrap();
                // A picture beside the text has no letters.
                let beside = s.picture().is_some_and(|p| p.floats);
                prop_assert!(beside || took(&s.look(), &c), "{} is not to be seen: {}", what, see(&s));
            }
            Op::Paras(c) => {
                let deeper = matches!(c, ParaChange::Deeper(_));
                s.format_paras(std::slice::from_ref(&c)).unwrap();
                if let ParaChange::Align(a) = c {
                    prop_assert_eq!(s.look().para(|f| f.align), Some(a));
                } else if !deeper {
                    let (undo, look) = (s.can_undo(), s.snapshot().clone());
                    s.format_paras(&[c]).unwrap();
                    prop_assert!(undo == s.can_undo() && look.same(s.snapshot()), "twice is once");
                }
            }
            Op::List(k) => {
                s.set_list(k.as_ref()).unwrap();
                prop_assert!(k.is_some() || s.look().para(|f| f.list) == Some(None));
            }
            Op::Restart(n) => s.restart_numbers(n).unwrap(),
            Op::Continue => s.continue_numbers().unwrap(),
            Op::Chapters(n) => {
                s.set_chapters(n).unwrap();
                prop_assert_eq!(s.chapters(), n.map_or(Chapters::None, Chapters::Scheme));
            }
            Op::Levels(chapters, l, start) => {
                let mut all = if chapters { s.chapter_levels() } else { s.list_levels() };
                all.levels[l].start = start;
                all.levels[l].text = format!("({start}) %{}", l + 1);
                all.levels[(l + 1) % 9].style = (start > 2).then(|| format!("heading {}", l % 6 + 1));
                s.set_levels(&all).unwrap();
                prop_assert!(s.level_numbers(&all).is_ok());
            }
            Op::MoveChapter(n, to) => {
                // A header that is still empty goes with the caret.
                s.leave_margin().unwrap();
                let (was, heads, words) = (section_of_blocks(&s), s.headings(), words_of(&s));
                let inside = chapter_blocks(&s, n);
                match s.move_chapter(n, (to < heads.len()).then_some(to)) {
                    Err(Error::HalfField) => {}
                    done => done.unwrap(),
                }
                prop_assert_eq!(words, words_of(&s), "text got lost");
                let now = section_of_blocks(&s);
                for (id, then) in was.iter().filter(|b| !inside.contains(b.0)) {
                    prop_assert!(now.get(id).is_none_or(|n| n.same_pages(then)), "text that stays: {}", see(&s));
                }
            }
            Op::DeleteChapter(n) => {
                // A header that is still empty goes with the caret.
                s.leave_margin().unwrap();
                let (was, inside) = (section_of_blocks(&s), chapter_blocks(&s, n));
                match s.delete_chapter(n) {
                    Err(Error::HalfField) => {}
                    done => done.unwrap(),
                }
                let now = section_of_blocks(&s);
                for (id, then) in was.iter().filter(|b| !inside.contains(b.0)) {
                    prop_assert!(now.get(id).is_none_or(|n| n.same_pages(then)), "text that stays: {}", see(&s));
                }
            }
            Op::LevelChapter(n, deeper) => {
                let (was, can) = (s.headings(), s.can_level(n, deeper));
                s.level_chapter(n, deeper).unwrap();
                if can {
                    let level = if deeper { was[n].level + 1 } else { was[n].level - 1 };
                    prop_assert_eq!(s.headings()[n].level, level);
                }
            }
            Op::NewHeading(n, beside) => {
                let new =
                    s.headings().get(n).filter(|h| h.moves()).map(|h| h.level + usize::from(beside == Beside::Below));
                let added = s.add_heading(n, beside);
                if let Some(level) = new.filter(|_| !matches!(added, Err(Error::Told))) {
                    added.unwrap();
                    s.input("new").unwrap();
                    let here = s.selection().head.para;
                    let found = s.headings().iter().find(|h| h.para == here).map(|h| h.level);
                    prop_assert_eq!(found, Some(level.min(8)));
                }
            }
            Op::LevelParas(deeper) => s.level_paras(deeper).unwrap(),
            Op::MoveParas(down) => {
                let words = words_of(&s);
                match s.move_paras(down) {
                    Err(Error::HalfField | Error::Merged) => {}
                    done => done.unwrap(),
                }
                prop_assert_eq!(words, words_of(&s), "text got lost");
            }
            Op::Style(n) => {
                let all = s.styles();
                s.use_style(&all[n % all.len()].draft).unwrap();
            }
            Op::NewStyle => s.keep_style(&s.new_style(), true).unwrap(),
            Op::Match => {
                let id = s.look().para(|f| f.style.clone());
                let all = s.styles();
                if let Some(c) = all.iter().find(|c| c.draft.id == id) {
                    s.match_named(&c.draft.name).unwrap();
                }
            }
            Op::Clear => s.clear().unwrap(),
            Op::Pages(scope, c) => {
                let (was, spared) = (section_of_blocks(&s), spared(&s, scope));
                match s.change_pages(scope, &[c]) {
                    Err(Error::Edit(_)) | Ok(()) => {}
                    Err(e) => panic!("{e}"),
                }
                let now = section_of_blocks(&s);
                for id in spared {
                    prop_assert!(was[&id].same_pages(&now[&id]), "{scope:?} leaves the rest as it is: {}", see(&s));
                }
            }
            Op::Part(start) => {
                let (can, was) = (s.can_begin_section(), section_of_blocks(&s));
                let (all, lone) = (s.layout().sections.len(), !s.any_selected());
                let done = made(match start {
                    Some(start) => s.section_break(start),
                    None => s.column_break(),
                });
                if start.is_some() && done.is_some() {
                    let now = s.layout().sections.len();
                    prop_assert!(now <= all + usize::from(can));
                    prop_assert!(!lone || now == all + usize::from(can), "one more section: {}", see(&s));
                }
                for (id, section) in section_of_blocks(&s) {
                    let same = was.get(&id).is_none_or(|w| w.same_pages(&section));
                    prop_assert!(same || !lone, "a break changes no pages: {}", see(&s));
                }
            }
            Op::Join(n, first) => {
                let (all, text) = (s.layout().sections.len(), words(&s));
                let n = n % all;
                s.join_sections(n, if first { Keep::First } else { Keep::Second }).unwrap();
                let left = if n + 1 < all { all - 1 } else { all };
                prop_assert_eq!((s.layout().sections.len(), words(&s)), (left, text));
            }
            Op::Link(on) => {
                let can = s.can_link();
                s.link_margin(on).unwrap();
                if can {
                    prop_assert_eq!(s.margin().map(|m| m.shared()), Some(on));
                }
            }
            Op::Margin(page, footer) => {
                let page = page.min(s.layout().pages.len() - 1);
                let empty = s.layout().pages[page].empty;
                s.enter_margin(page, footer).unwrap();
                if !empty {
                    prop_assert_eq!(s.margin().map(|m| (m.page, m.footer)), Some((page, footer)));
                }
            }
            Op::Leave => {
                s.leave_margin().unwrap();
                prop_assert_eq!(s.margin(), None);
            }
            Op::PageBreak(blank) => _ = made(if blank { s.blank_page() } else { s.page_break() }),
            Op::Numbers(footer, align) => {
                s.number_pages(footer, align).unwrap();
                prop_assert!(s.has_numbers());
            }
            Op::Number(total) => _ = made(s.number_here(total)),
            Op::NoNumbers => {
                s.remove_numbers().unwrap();
                prop_assert!(!s.has_numbers());
            }
            Op::Insert(wide) => {
                let done = made(s.insert_pictures(&[picture(wide)]));
                prop_assert!(done.is_none() || s.picture().is_some(), "the new picture is selected: {}", see(&s));
            }
            Op::Take(n) => {
                let all: Vec<Pos> = s
                    .snapshot()
                    .body()
                    .paras()
                    .iter()
                    .flat_map(|p| {
                        let at = p.text.char_indices().map(|c| c.1).enumerate().filter(|c| c.1 == OBJECT);
                        at.map(|(at, _)| Pos { para: p.id, at }).collect::<Vec<_>>()
                    })
                    .filter(|at| s.layout().drawing(at.para, at.at, 0).is_some())
                    .collect();
                if !all.is_empty() {
                    s.take_picture(all[n % all.len()]);
                    prop_assert!(s.picture().is_some(), "{} is not selected: {}", n % all.len(), see(&s));
                }
            }
            Op::Picture(c) => {
                let was = s.picture();
                match c {
                    Change::Wrap(w) => s.wrap_picture(w).unwrap(),
                    Change::Size(w) => s.size_picture(Some(w), None).unwrap(),
                    Change::Fit(x, y, w, h) => s.fit_picture(Rect::new(x, y, w, h)).unwrap(),
                    Change::Drop(page, x, y) => s.drop_picture(page, x, y, (3.0, 3.0)).unwrap(),
                    Change::Nudge(m) => {
                        s.nudge_picture(m).unwrap();
                    }
                    Change::Spot(a, v) => s.spot_picture(a, v).unwrap(),
                    Change::Layer(l) => s.layer_picture(l).unwrap(),
                    Change::Alt(t) => s.describe_picture(&t).unwrap(),
                    Change::Replace => s.replace_picture(&picture(false)).unwrap(),
                    Change::Reset => s.reset_picture().unwrap(),
                }
                prop_assert_eq!(was.is_some(), s.picture().is_some(), "{} keeps it: {}", what, see(&s));
            }
            Op::NewTable(rows, columns) => {
                if made(s.insert_table(columns, rows)).is_some() {
                    let look = s.table_look().expect("the caret is in the new table");
                    prop_assert_eq!((look.rows, look.columns), (rows, columns));
                }
            }
            Op::Across([m, n, from, to]) => {
                s.leave_margin().unwrap();
                let own = |s: &Session| -> Vec<std::sync::Arc<Para>> {
                    let blocks = s.snapshot().body().blocks.iter();
                    blocks.filter_map(|b| if let Block::Para(p) = b { Some(p.clone()) } else { None }).collect()
                };
                let at = |p: &Para, at: usize| Pos { para: p.id, at: at % (p.len() + 1) };
                if s.layout().sections.len() == 1 {
                    let all = own(&s);
                    let p = &all[m % all.len()];
                    s.select(at(p, 0), at(p, p.len()));
                    drop(s.change_pages(Scope::Selection, &[PageChange::Landscape(true)]));
                }
                let all = own(&s);
                let (a, z) = (m % all.len(), n % all.len());
                s.select(at(&all[a.min(z)], from), at(&all[a.max(z)], to));
            }
            Op::Cells(from, to) => {
                let tables: Vec<_> = tables(s.snapshot());
                if !tables.is_empty() {
                    // What a merged cell goes on with does not show.
                    let grid = Grid::of(&tables[from % tables.len()]);
                    let cells = grid.rows.iter().flat_map(|r| &r.cells).filter(|c| c.merge != Merge::Continue);
                    let all = cells.flat_map(|c| c.group.paras());
                    let paras: Vec<_> = all.filter(|p| s.layout().shown(p.id).is_some()).collect();
                    let at = |n: usize| paras[n % paras.len()];
                    let (a, z) = (at(from / 7), at(to));
                    s.select(Pos { para: a.id, at: 0 }, Pos { para: z.id, at: z.len() });
                }
            }
            Op::Table(c) => s.change_table(&c).unwrap(),
            Op::AlignCells(across, down) => {
                s.align_cells(across, down).unwrap();
                if let Some(look) = s.table_look() {
                    prop_assert_eq!(look.align, Some((across, down)));
                }
            }
            Op::Replace(text, with) => {
                let q = Query { text, case: true, whole: false };
                let kept = |(a, z): &(Pos, Pos)| {
                    let mut all = (a.at..z.at).map(|at| Pos { at, ..*a });
                    all.any(|p| s.snapshot().kept_at(&s.layout().formats, p).is_some())
                };
                let all = s.find(&q);
                let hits: Vec<_> = all.iter().filter(|h| !kept(h)).collect();
                let done = hits.len();
                // Every place gets the new text but those that Write writes itself, and nothing else changes.
                let paras = |s: &Session| -> Vec<(write_doc::model::NodeId, String)> {
                    let all = s.snapshot().stories.iter().flat_map(|s| s.paras());
                    all.map(|p| (p.id, p.text.clone())).collect()
                };
                let want: Vec<String> = paras(&s)
                    .into_iter()
                    .map(|(id, text)| {
                        let mut out = String::new();
                        for (i, c) in text.chars().enumerate() {
                            let hit = hits.iter().find(|(a, z)| a.para == id && (a.at..z.at).contains(&i));
                            if hit.is_some_and(|(a, _)| a.at == i) {
                                out.push_str(&with);
                            }
                            if hit.is_none() && c != OBJECT {
                                out.push(c);
                            }
                        }
                        out
                    })
                    .collect();
                match s.replace_all(&q, &with) {
                    Err(Error::Told) => prop_assert!(done == 0 && !all.is_empty()),
                    took => prop_assert_eq!(took.unwrap().done, done),
                }
                let got: Vec<String> = paras(&s).into_iter().map(|(_, t)| t.replace(OBJECT, "")).collect();
                prop_assert_eq!(got, want);
            }
        }
        prop_assert!(s.caret().is_some(), "no caret after {}: {}", what, see(&s));
        for t in tables(s.snapshot()) {
            prop_assert_eq!(unsound(&t), None, "after {}", what);
        }
        for story in &s.snapshot().stories {
            let marks =
                story.paras().into_iter().flat_map(|p| p.runs.iter().filter_map(|r| r.obj.clone()).collect::<Vec<_>>());
            let mut depth = 0;
            for o in marks {
                depth += o.nests();
                prop_assert!(depth >= 0, "a field without a beginning after {}: {}", what, see(&s));
            }
            prop_assert_eq!(depth, 0, "a field without an end after {}: {}", what, see(&s));
        }
        let count: usize = s.snapshot().body().paras().iter().map(|p| p.plain().split_whitespace().count()).sum();
        prop_assert_eq!(s.words(), count);
    }
    // What was laid out change by change is the same as when it is done at once.
    prop_assert_eq!(places(s.layout()), places(&Engine::new(fonts()).layout(s.snapshot())));
    let again = Document::open(&s.draft().save().unwrap()).unwrap();
    let sections = |snap: &write_doc::Snapshot, all: &[Section]| -> Vec<String> {
        all.iter()
            .map(|x| {
                let mut margins: Vec<_> = x
                    .headers
                    .iter()
                    .chain(&x.footers)
                    .map(|(which, part)| {
                        let text = snap.story(part).map(|t| t.paras().iter().map(|p| p.plain()).collect::<Vec<_>>());
                        format!("{which:?}{text:?}")
                    })
                    .collect();
                margins.sort();
                let mut x = x.clone();
                x.own.sort_by_key(|o| format!("{o:?}"));
                (x.id, x.headers, x.footers) = (NodeId::NONE, HashMap::new(), HashMap::new());
                format!("{x:?}{margins:?}")
            })
            .collect()
    };
    let laid = Engine::new(fonts()).layout(again.snapshot());
    prop_assert_eq!(sections(again.snapshot(), &laid.sections), sections(s.snapshot(), &s.layout().sections));
    // A header that nothing shows any more, because adding it was undone, is not in the file.
    let margins = s.layout().sections.iter().flat_map(|x| x.headers.values().chain(x.footers.values()));
    let shown: Vec<String> = margins.chain(again.snapshot().stories.iter().map(|s| &s.part)).cloned().collect();
    // The text, and all that is said about how it looks.
    let say = |d: &write_doc::Snapshot| {
        let f = Formats::new(d);
        let labels = f.labels(d.body());
        let para = |p: &&std::sync::Arc<Para>| {
            let format = f.para(&p.props, None);
            let runs: Vec<_> = p.runs.iter().map(|r| f.run(&format.style, None, &r.props)).collect();
            (p.plain(), labels.get(&p.id).map(|l| l.text.clone()), format!("{format:?}{runs:?}"))
        };
        // The body first, and the others in the order of their names.
        let mut rest: Vec<_> = d.stories[1..].iter().filter(|s| shown.contains(&s.part)).collect();
        rest.sort_by(|a, b| a.part.cmp(&b.part));
        let all = [&d.stories[0]].into_iter().chain(rest);
        all.map(|s| s.paras().iter().map(para).collect::<Vec<_>>()).filter(|p| !p.is_empty()).collect::<Vec<_>>()
    };
    prop_assert_eq!(say(again.snapshot()), say(s.snapshot()));
    let cells = |d: &write_doc::Snapshot| -> Vec<String> {
        let row = |t: &Group, r: &write_doc::table::GridRow| {
            let cell = |c: &write_doc::table::GridCell| format!("{:?} {:?} {:?}", c.columns, c.merge, c.group.props);
            format!("{} {:?} {:?}", t.shell, r.group.props, r.cells.iter().map(cell).collect::<Vec<_>>())
        };
        let all = tables(d);
        all.iter().flat_map(|t| Grid::of(t).rows.iter().map(|r| row(t, r)).collect::<Vec<_>>()).collect()
    };
    prop_assert_eq!(cells(again.snapshot()), cells(s.snapshot()));
    while s.can_undo() {
        s.undo().unwrap();
    }
    prop_assert_eq!(start, see(&s).replace(['|', '<', '>'], ""));
    prop_assert!(first.same(s.snapshot()), "undo brings back all of it");
    prop_assert!(!s.modified());
    Ok(())
}

proptest! {
    #![proptest_config(config())]

    /// Whatever the user does, there is a caret to see, the file says what the window says, and
    /// undo leads back to the start.
    #[test]
    fn nothing_breaks_it(ops in proptest::collection::vec(op(), 1..40)) {
        all_of(ops)?;
    }

    /// From one end to the other and back, the caret stops at the same places. The keys follow the lines, so the one
    /// that goes on in the text points left where that runs from right to left.
    #[test]
    fn there_and_back(words in "[a-z\u{5d0}\u{5d1} ,.é👩\n]{0,40}") {
        let mut s = open("<w:p/>");
        s.paste_text(&words).unwrap();
        let key = |s: &Session, on: bool| if s.look().para(|f| f.bidi) == Some(on) { Left } else { Right };
        s.go(Start, false);
        let mut there = vec![s.selection().head];
        for _ in 0..200 {
            s.go(key(&s, true), false);
            if there.last() == Some(&s.selection().head) { break; }
            there.push(s.selection().head);
        }
        s.go(End, false);
        prop_assert_eq!(there.last(), Some(&s.selection().head));
        let mut back = vec![s.selection().head];
        while back.len() < there.len() {
            s.go(key(&s, false), false);
            back.push(s.selection().head);
        }
        back.reverse();
        prop_assert_eq!(there, back);
    }
}

#[test]
fn a_name_for_a_new_file() {
    let name = |body: &str| open(body).file_name();
    assert_eq!(name(&p("")), "Untitled.docx");
    assert_eq!(name(&[p(" "), p("Report: May/June, final.")].concat()), "Report May June, final.docx");
    let long = name(&p(&"seagrass ".repeat(20)));
    assert!(long.len() < 60 && long.ends_with("seagrass.docx"), "{long}");
    let mut s = open(&p("text"));
    let file = std::env::temp_dir().join(format!("write-name-{}.docx", std::process::id()));
    let saved = s.save(Some(file.clone()), false).unwrap().run().unwrap();
    s.saved(saved);
    assert_eq!(s.file_name(), write_session::session_name(&file));
    std::fs::remove_file(file).unwrap();
}

/// A link or a page number that begins a wrapped line does not hold the caret back: where a reader
/// sees the line begin, the caret is on that line, and at the end of the line above it stays there.
#[test]
fn lines_that_begin_with_a_link() {
    let words = "tide ".repeat(18);
    let run = |t: &str| format!("<w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    let link = format!("<w:hyperlink w:anchor=\"a\">{}</w:hyperlink>", run(&format!("{}ebb", "x".repeat(60))));
    for (before, after) in [(link.clone(), run(" end")), (run(&"y".repeat(60)), link)] {
        let mut s = open(&format!("<w:p>{}{before} {after}</w:p>", run(&words)));
        let id = s.snapshot().body().paras()[0].id;
        let tops: Vec<f32> = s.layout().lines(id, 0).iter().map(|l| l.top).collect();
        assert!(tops.len() > 1);
        s.go(Motion::Start, false);
        for top in &tops {
            assert_eq!(s.caret().unwrap().top, *top);
            s.go(Motion::LineEnd, false);
            let end = s.caret().unwrap();
            assert_eq!(end.top, *top);
            s.go(Motion::LineStart, false);
            let start = s.caret().unwrap();
            assert!(start.top == *top && start.x < end.x, "{start:?} {end:?}");
            s.go(Motion::Down, false);
        }
        for top in tops.iter().rev() {
            assert_eq!(s.caret().unwrap().top, *top);
            s.go(Motion::Up, false);
        }
    }
}
