//! Writing in an open document: the caret, the keyboard, the clipboard and the file.
use proptest::prelude::*;
use std::path::{Path, PathBuf};
use write_doc::{Document, Paper, Pos, model::*, package::Package, xml::namespace};
use write_layout::fonts::Fonts;
use write_session::{Error, Motion, Motion::*, Safety, Session, Unit, with_extension};

fn fonts() -> Fonts {
    Fonts::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts"), false)
}

const STYLES: &str = "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:sz w:val=\"20\"/></w:rPr></w:rPrDefault></w:docDefaults>\
    <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:next w:val=\"Normal\"/><w:rPr><w:b/></w:rPr></w:style>";
const LIST: &str = "<w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.\"/></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";

fn document(body: &str) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    p.set("word/styles.xml", format!("<w:styles{ns}>{STYLES}</w:styles>").into_bytes());
    let list = p
        .add_part(
            "word/numbering",
            "xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
            vec![],
        )
        .unwrap();
    p.set(&list, format!("<w:numbering{ns}>{LIST}</w:numbering>").into_bytes());
    p.add_rel("word/document.xml", "numbering", &list, false).unwrap();
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/></w:sectPr></w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

fn open(body: &str) -> Session {
    Session::of(document(body), fonts())
}

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

/// The text with `|` where the caret is and, when something is selected, `<` or `>` at the other end.
fn see(s: &Session) -> String {
    let sel = s.selection();
    let after = s.snapshot().ordered(sel).is_some_and(|(a, _)| a == sel.anchor);
    let mut out = String::new();
    for p in s.snapshot().body().paras() {
        for (i, c) in p.text.chars().chain(['¶']).enumerate() {
            let here = Pos { para: p.id, at: i };
            if here == sel.anchor && here != sel.head {
                out.push(if after { '<' } else { '>' });
            }
            if here == sel.head {
                out.push('|');
            }
            if c != OBJECT {
                out.push(c);
            }
        }
    }
    out.pop();
    out
}

fn go(s: &mut Session, all: &[Motion]) -> String {
    all.iter().for_each(|m| s.go(*m, false));
    see(s)
}

fn extend(s: &mut Session, all: &[Motion]) -> String {
    all.iter().for_each(|m| s.go(*m, true));
    see(s)
}

/// Where a character of a paragraph is on the page.
fn spot(s: &Session, para: usize, at: usize) -> (usize, f32, f32) {
    let id = s.snapshot().body().paras()[para].id;
    let c = s.layout().caret(id, at, false).unwrap();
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
    s.press(start.0, start.1, start.2, Unit::Char, false);
    let x = s.caret().unwrap().x;
    let lines = s.layout().lines(s.snapshot().body().paras()[0].id).len();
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

fn table() -> String {
    let cell = |t: &str| {
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
            t.split('/').map(p).collect::<String>()
        )
    };
    let row = |a: &str, b: &str| format!("<w:tr>{}{}</w:tr>", cell(a), cell(b));
    let grid = "<w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>";
    format!(
        "{}<w:tbl><w:tblPr><w:tblW w:w=\"6000\" w:type=\"dxa\"/></w:tblPr>{grid}{}{}</w:tbl>{}",
        p("before"),
        row("a1", "b1/b1 too"),
        row("a2", "b2"),
        p("after")
    )
}

#[test]
fn up_and_down_in_a_table_follow_the_column() {
    let mut s = open(&table());
    assert_eq!(go(&mut s, &[Down]), "before¶|a1¶b1¶b1 too¶a2¶b2¶after");
    assert_eq!(go(&mut s, &[Down]), "before¶a1¶b1¶b1 too¶|a2¶b2¶after");
    assert_eq!(go(&mut s, &[Down]), "before¶a1¶b1¶b1 too¶a2¶b2¶|after");
    assert_eq!(go(&mut s, &[Up, Up]), "before¶|a1¶b1¶b1 too¶a2¶b2¶after");
    let b = spot(&s, 2, 0);
    s.press(b.0, b.1, b.2, Unit::Char, false);
    assert_eq!(go(&mut s, &[Down]), "before¶a1¶b1¶|b1 too¶a2¶b2¶after");
    assert_eq!(go(&mut s, &[Down]), "before¶a1¶b1¶b1 too¶a2¶|b2¶after");
    assert_eq!(go(&mut s, &[Up]), "before¶a1¶b1¶|b1 too¶a2¶b2¶after");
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
    s.press(a.0, a.1, a.2, Unit::Char, false);
    assert_eq!(see(&s), "One t|wo. Three four.¶five six");
    s.drag(b.0, b.1, b.2);
    assert_eq!(see(&s), "One t<wo. Th|ree four.¶five six");
    s.press(a.0, a.1, a.2, Unit::Word, false);
    assert_eq!(see(&s), "One <two|. Three four.¶five six");
    s.drag(b.0, b.1, b.2);
    assert_eq!(see(&s), "One <two. Three| four.¶five six");
    // Back over where it began, the first word stays selected.
    let zero = spot(&s, 0, 1);
    s.drag(zero.0, zero.1, zero.2);
    assert_eq!(see(&s), "|One two>. Three four.¶five six");
    s.press(b.0, b.1, b.2, Unit::Sentence, false);
    assert_eq!(see(&s), "One two. <Three four.|¶five six");
    s.press(a.0, a.1, a.2, Unit::Para, false);
    assert_eq!(see(&s), "<One two. Three four.¶|five six");
    assert!(s.over_selection(b.0, b.1, b.2));
    let c = spot(&s, 1, 3);
    assert!(!s.over_selection(c.0, c.1, c.2));
    s.press(c.0, c.1, c.2, Unit::Char, true);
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
    s.press(a.0, a.1, a.2, Unit::Para, false);
    s.input("N").unwrap();
    s.input("ew").unwrap();
    assert_eq!(see(&s), "New|¶text");
    let p = s.snapshot().body().paras()[0].clone();
    assert!(p.props.has("pStyle") && p.runs[0].props.has("i"));
    // Deleting takes all of it.
    s.press(a.0, a.1, a.2, Unit::Para, false);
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
        let c = s.layout().caret(id, at, false).unwrap();
        s.press(c.page, c.x, c.top + 2.0, Unit::Char, false);
        s.erase(motion).unwrap();
        assert_eq!(see(&s).replace('|', ""), before.replace('|', ""));
    }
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
    let name = |n: &str| with_extension(n.into()).to_string_lossy().into_owned();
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
    drop(quiet);
    assert_eq!(std::fs::read_dir(&other.0).unwrap().count(), 0, "a document that was closed leaves nothing");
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
}

fn op() -> impl Strategy<Value = Op> {
    let motion = prop::sample::select(vec![
        Left, Right, WordLeft, WordRight, Up, Down, LineStart, LineEnd, ParaUp, ParaDown, Start, End,
    ]);
    let unit = prop::sample::select(vec![Unit::Char, Unit::Word, Unit::Sentence, Unit::Line, Unit::Para]);
    prop_oneof![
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
        3 => (0.0f32..600.0, 0.0f32..300.0, unit, any::<bool>()).prop_map(|(x, y, u, e)| Op::Click(x, y, u, e)),
    ]
}

fn mixed() -> String {
    let link = "<w:p><w:r><w:t>see </w:t></w:r><w:hyperlink r:id=\"rId1\"><w:r><w:t>this link</w:t></w:r></w:hyperlink><w:bookmarkStart w:id=\"1\" w:name=\"b\"/><w:r><w:t>.</w:t></w:r><w:bookmarkEnd w:id=\"1\"/></w:p>";
    let item = "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>item</w:t></w:r></w:p>";
    let page = "<w:p><w:r><w:t>page </w:t></w:r><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>12</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:br/><w:t>new line</w:t></w:r></w:p>";
    link.to_string() + &table() + item + &p(&"some words to wrap ".repeat(12)) + page + "<w:p/>"
}

/// `CASES=5000` looks harder than there is time for on every run.
fn config() -> ProptestConfig {
    let cases = std::env::var("CASES").ok().and_then(|c| c.parse().ok()).unwrap_or(60);
    ProptestConfig { cases, failure_persistence: None, ..ProptestConfig::default() }
}

proptest! {
    #![proptest_config(config())]

    /// Whatever the user does, there is a caret to see, the file says what the window says, and
    /// undo leads back to the start.
    #[test]
    fn nothing_breaks_it(ops in proptest::collection::vec(op(), 1..40)) {
        let mut s = open(&mixed());
        let start = see(&s).replace('|', "");
        for op in ops {
            let what = format!("{op:?}");
            match op {
                Op::Go(m, e) => s.go(m, e),
                Op::Input(t) => s.input(&t).unwrap(),
                Op::Enter => s.enter().unwrap(),
                Op::Break => s.line_break().unwrap(),
                Op::Tab(b) => s.tab(b).unwrap(),
                Op::Erase(m) => s.erase(m).unwrap(),
                Op::CopyPaste(cut) => {
                    let clip = if cut { s.cut().unwrap() } else { s.copy() };
                    if let Some(c) = clip {
                        s.go(ParaDown, false);
                        s.paste(&c).unwrap();
                    }
                }
                Op::Text(t) => s.paste_text(&t).unwrap(),
                Op::Undo => s.undo().unwrap(),
                Op::Redo => s.redo().unwrap(),
                Op::Click(x, y, u, e) => s.press(0, x, y, u, e),
            }
            prop_assert!(s.caret().is_some(), "no caret after {}: {}", what, see(&s));
            let count: usize = s.snapshot().body().paras().iter().map(|p| p.plain().split_whitespace().count()).sum();
            prop_assert_eq!(s.words(), count);
        }
        let again = Document::open(&s.draft().save().unwrap()).unwrap();
        let say = |d: &write_doc::Snapshot| d.body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>();
        prop_assert_eq!(say(again.snapshot()), say(s.snapshot()));
        while s.can_undo() {
            s.undo().unwrap();
        }
        prop_assert_eq!(start, see(&s).replace(['|', '<', '>'], ""));
        prop_assert!(!s.modified());
    }

    /// From one end to the other and back, the caret stops at the same places.
    #[test]
    fn there_and_back(words in "[a-z\u{5d0}\u{5d1} ,.é👩\n]{0,40}") {
        let mut s = open("<w:p/>");
        s.paste_text(&words).unwrap();
        s.go(Start, false);
        let mut there = vec![s.selection().head];
        for _ in 0..200 {
            s.go(Right, false);
            if there.last() == Some(&s.selection().head) { break; }
            there.push(s.selection().head);
        }
        s.go(End, false);
        prop_assert_eq!(there.last(), Some(&s.selection().head));
        let mut back = vec![s.selection().head];
        while back.len() < there.len() {
            s.go(Left, false);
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
