//! Changing how text looks: letters, paragraphs, lists and styles, checked in the saved file.
mod util;
use util::*;
use write_doc::{CharChange, ParaChange, format::*, lists::ListKind};
use write_session::{Error, Look, Motion::*, Session, StyleChoice, Toggle};

const P: &str = "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:t xml:space=\"preserve\">one two </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>three</w:t></w:r></w:p>";

fn choice(s: &Session, name: &str) -> StyleChoice {
    s.styles().iter().find(|c| c.draft.name == name).cloned().unwrap_or_else(|| panic!("no style {name}"))
}

fn labels(s: &Session) -> Vec<String> {
    let all = s.layout().formats.labels(s.snapshot().body());
    let text = |id| all.get(id).map_or(String::new(), |l| l.text.clone());
    s.snapshot().body().paras().iter().map(|p| text(&p.id)).collect()
}

const CENTER: &str = "<jc val=\"center\"/>";

// --- Letters ------------------------------------------------------------------------------------

#[test]
fn buttons_turn_things_on_unless_all_of_it_has_them() {
    for (t, on) in [
        (Toggle::Bold, "<b/><bCs/>"),
        (Toggle::Italic, "<i/><iCs/>"),
        (Toggle::Underline, "<u val=\"single\"/>"),
        (Toggle::Strike, "<strike/>"),
        (Toggle::DoubleStrike, "<dstrike/>"),
        (Toggle::Sub, "<vertAlign val=\"subscript\"/>"),
        (Toggle::Super, "<vertAlign val=\"superscript\"/>"),
        (Toggle::SmallCaps, "<smallCaps/>"),
        (Toggle::AllCaps, "<caps/>"),
    ] {
        let mut s = open(&p("one two"));
        select(&mut s, (0, 4), (0, 7));
        assert!(!s.look().has(t));
        s.toggle(t).unwrap();
        assert!(s.look().has(t), "{t:?}");
        assert_eq!(saved(&s), line("", &[("", "one "), (on, "two")]));
        // The selection stays, so that the next press takes it away again.
        assert_eq!(see(&s), "one <two|");
        s.select_all();
        assert!(!s.look().has(t), "only a part has it");
        s.toggle(t).unwrap();
        assert_eq!(saved(&s), line("", &[(on, "one two")]));
        s.toggle(t).unwrap();
        assert_eq!(saved(&s), line("", &[("", "one two")]));
        (0..3).for_each(|_| s.undo().unwrap());
        assert_eq!((saved(&s), s.can_undo()), (line("", &[("", "one two")]), false));
    }
}

#[test]
fn letters_that_are_hidden_come_back() {
    let mut s = open(&p("one two"));
    let width = |s: &Session| s.layout().shown(s.selection().head.para).map(|b| b.lines[0].pieces[0].width);
    let whole = width(&s).unwrap();
    select(&mut s, (0, 4), (0, 7));
    s.toggle(Toggle::Hidden).unwrap();
    assert_eq!(saved(&s), line("", &[("", "one "), ("<vanish/>", "two")]));
    assert!(width(&s).unwrap() < whole * 0.6);
    // Nobody can see them to select them, but they are in all of the text.
    s.select_all();
    assert_eq!(s.look().letter(|f| f.hidden), None);
    s.toggle(Toggle::Hidden).unwrap();
    // Even when there is nothing else.
    s.select_all();
    assert!(s.look().has(Toggle::Hidden));
    s.toggle(Toggle::Hidden).unwrap();
    assert_eq!((saved(&s), width(&s)), (line("", &[("", "one two")]), Some(whole)));
}

#[test]
fn a_caret_in_a_word_changes_the_word() {
    let mut s = open(&p("one two"));
    select(&mut s, (0, 5), (0, 5));
    s.toggle(Toggle::Bold).unwrap();
    assert_eq!(saved(&s), line("", &[("", "one "), ("<b/><bCs/>", "two")]));
    assert_eq!(see(&s), "one t|wo");
    assert!(s.look().has(Toggle::Bold));
}

#[test]
fn what_is_chosen_at_a_caret_holds_for_what_is_typed_next() {
    let mut s = open(&p("ab "));
    s.go(End, false);
    s.toggle(Toggle::Bold).unwrap();
    s.format(&CharChange::Size(20.0)).unwrap();
    assert!(s.look().has(Toggle::Bold) && !s.can_undo() && !s.modified());
    s.input("c").unwrap();
    s.input("d").unwrap();
    s.toggle(Toggle::Bold).unwrap();
    s.input("e").unwrap();
    let size = "<sz val=\"40\"/><szCs val=\"40\"/>";
    let bold = format!("<b/><bCs/>{size}");
    assert_eq!(saved(&s), line("", &[("", "ab "), (&bold, "cd"), (size, "e")]));
    // Going elsewhere forgets it.
    s.toggle(Toggle::Italic).unwrap();
    s.go(Left, false);
    s.go(Right, false);
    assert!(!s.look().has(Toggle::Italic));
    // It goes along to the next paragraph.
    s.toggle(Toggle::Italic).unwrap();
    s.enter().unwrap();
    s.input("f").unwrap();
    assert!(saved(&s).ends_with(&format!("<r><rPr><i/><iCs/>{size}</rPr><t>f</t></r></p>")), "{}", saved(&s));
}

#[test]
fn an_empty_paragraph_remembers_its_letters() {
    let mut s = open("<w:p/>");
    s.format(&CharChange::Size(30.0)).unwrap();
    assert_eq!(s.look().letter(|f| f.size), Some(30.0));
    assert!(s.can_undo());
    s.input("x").unwrap();
    let size = "<sz val=\"60\"/><szCs val=\"60\"/>";
    assert_eq!(saved(&s), line(&format!("<rPr>{size}</rPr>"), &[(size, "x")]));
}

#[test]
fn fonts_sizes_and_colours_over_several_paragraphs() {
    let mut s = open(&format!("{P}{}", p("four")));
    select(&mut s, (0, 4), (1, 2));
    let look: std::sync::Arc<Look> = s.look();
    assert_eq!((look.letter(|f| f.bold), look.letter(|f| f.size), look.para(|f| f.align)), (None, Some(10.0), None));
    s.format(&CharChange::Font("Georgia".into())).unwrap();
    s.format(&CharChange::Grow(true)).unwrap();
    s.format(&CharChange::Color(Some(s.snapshot().theme.palette()[4][0].1))).unwrap();
    s.format(&CharChange::Highlight(Some("yellow"))).unwrap();
    let new = "<rFonts ascii=\"Georgia\" hAnsi=\"Georgia\" cs=\"Georgia\"/>";
    let more = "<color val=\"1F3FA8\"/><sz val=\"22\"/><szCs val=\"22\"/><highlight val=\"yellow\"/>";
    let (plain, bold) = (format!("{new}{more}"), format!("{new}<b/>{more}"));
    // The end of the first paragraph was selected as well, and takes part.
    let first = line(&format!("{CENTER}<rPr>{plain}</rPr>"), &[("", "one "), (&plain, "two "), (&bold, "three")]);
    assert_eq!(saved(&s), first + &line("", &[(&plain, "fo"), ("", "ur")]));
    assert_eq!(s.look().letter(|f| (f.ascii.to_string(), f.size)), Some(("Georgia".into(), 11.0)));
}

#[test]
fn clearing_leaves_the_rest_of_the_paragraph() {
    let heading = "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:jc w:val=\"center\"/></w:pPr><w:r><w:rPr><w:i/></w:rPr><w:t>one two</w:t></w:r></w:p>";
    let mut s = open(heading);
    select(&mut s, (0, 0), (0, 3));
    s.clear().unwrap();
    let style = "<pStyle val=\"Heading1\"/><jc val=\"center\"/>";
    assert_eq!(saved(&s), line(style, &[("", "one"), ("<i/>", " two")]));
    // With only a caret it is all of the paragraph, style and all.
    select(&mut s, (0, 5), (0, 5));
    s.clear().unwrap();
    assert_eq!(saved(&s), line("", &[("", "one two")]));
    assert_eq!(see(&s), "one t|wo");
    s.undo().unwrap();
    assert_eq!(saved(&s), line(style, &[("", "one"), ("<i/>", " two")]));
}

// --- Paragraphs ---------------------------------------------------------------------------------

#[test]
fn every_paragraph_of_the_selection_changes() {
    let mut s = open(&format!("{P}{}{}", p("four"), p("five")));
    select(&mut s, (0, 4), (1, 2));
    s.format_paras(&[ParaChange::Align(Align::Justify), ParaChange::Line(LineHeight::Multiple(1.5))]).unwrap();
    let new = "<spacing line=\"360\" lineRule=\"auto\"/><jc val=\"both\"/>";
    let first = line(new, &[("", "one two "), ("<b/>", "three")]);
    assert_eq!(saved(&s), first + &line(new, &[("", "four")]) + &line("", &[("", "five")]));
    assert_eq!(s.look().para(|f| f.align), Some(Align::Justify));
    // Both changes were one step.
    s.undo().unwrap();
    assert!(!s.can_undo());
    // Up to the start of a paragraph does not take that one along.
    select(&mut s, (1, 0), (2, 0));
    s.format_paras(&[ParaChange::KeepNext(true)]).unwrap();
    assert!(saved(&s).ends_with(&(line("<keepNext/>", &[("", "four")]) + &line("", &[("", "five")]))));
}

#[test]
fn cells_keep_what_their_table_says() {
    let table = "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"3000\"/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/>";
    let mut s = open(table);
    s.format_paras(&[ParaChange::Align(Align::Center)]).unwrap();
    assert!(saved(&s).contains(&format!("<tc>{}</tc>", line(CENTER, &[("", "cell")]))), "{}", saved(&s));
}

// --- Lists --------------------------------------------------------------------------------------

const ITEM: &str = "<pStyle val=\"ListParagraph\"/>";

fn item(num: i32, level: usize) -> String {
    format!("{ITEM}<numPr><ilvl val=\"{level}\"/><numId val=\"{num}\"/></numPr>")
}

#[test]
fn a_list_begins_goes_on_and_ends() {
    let mut s = open(&["a", "", "b", "c"].map(p).concat());
    select(&mut s, (0, 0), (2, 1));
    let numbers = ListKind::number(0);
    s.toggle_list(&numbers).unwrap();
    // The empty paragraph is there for the space.
    assert_eq!(labels(&s), ["1.", "", "2.", ""]);
    assert!(saved(&s).starts_with(&line(&item(2, 0), &[("", "a")])));
    // What comes right after a list joins it.
    select(&mut s, (3, 0), (3, 0));
    s.toggle_list(&numbers).unwrap();
    assert_eq!(labels(&s), ["1.", "", "2.", "3."]);
    assert_eq!(s.look().list(), Some(numbers.clone()));
    // Enter goes on, and Enter in an empty item ends the list.
    s.go(End, false);
    s.enter().unwrap();
    assert_eq!(labels(&s).last().unwrap(), "4.");
    s.enter().unwrap();
    assert_eq!(labels(&s).last().unwrap(), "");
    assert!(saved(&s).ends_with("<p/>"), "{}", saved(&s));
    // Pressed again on all of it, the button ends the list.
    select(&mut s, (2, 0), (3, 1));
    s.toggle_list(&numbers).unwrap();
    assert_eq!(labels(&s), ["1.", "", "", "", ""]);
    s.undo().unwrap();
    assert_eq!(labels(&s), ["1.", "", "2.", "3.", ""]);
}

#[test]
fn levels_go_in_and_out() {
    let mut s = open(&["a", "b", "c"].map(p).concat());
    s.select_all();
    s.set_list(Some(&ListKind::Outline(1))).unwrap();
    select(&mut s, (1, 0), (2, 1));
    s.tab(false).unwrap();
    assert_eq!(labels(&s), ["1.", "1.1.", "1.2."]);
    select(&mut s, (2, 0), (2, 0));
    s.tab(false).unwrap();
    assert_eq!(labels(&s), ["1.", "1.1.", "1.1.1."]);
    s.tab(true).unwrap();
    s.tab(true).unwrap();
    assert_eq!(labels(&s), ["1.", "1.1.", "2."]);
    // Inside the text a tab is a tab.
    s.go(End, false);
    s.tab(false).unwrap();
    assert!(saved(&s).contains("<t>c</t><tab/>"), "{}", saved(&s));
    // An empty item goes back by levels.
    select(&mut s, (1, 1), (1, 1));
    s.enter().unwrap();
    s.enter().unwrap();
    assert_eq!(labels(&s), ["1.", "1.1.", "2.", "3."]);
    s.enter().unwrap();
    assert_eq!(labels(&s), ["1.", "1.1.", "", "2."]);
}

#[test]
fn a_caret_changes_the_kind_of_the_whole_list() {
    let mut s = open(&["a", "b", "c", "d"].map(p).concat());
    select(&mut s, (0, 0), (2, 1));
    s.set_list(Some(&ListKind::number(0))).unwrap();
    select(&mut s, (1, 0), (1, 0));
    s.tab(false).unwrap();
    s.set_list(Some(&ListKind::number(2))).unwrap();
    // Only the level with the caret has new numbers.
    assert_eq!(labels(&s), ["1.", "I.", "2.", ""]);
    s.set_list(Some(&ListKind::bullet(5))).unwrap();
    assert_eq!(labels(&s), ["1.", "\u{F0FC}", "2.", ""]);
    assert_eq!(s.look().list(), Some(ListKind::bullet(5)));
    // Items that are selected become a list of their own.
    select(&mut s, (2, 0), (3, 1));
    s.set_list(Some(&ListKind::number(4))).unwrap();
    assert_eq!(labels(&s), ["1.", "\u{F0FC}", "a)", "b)"]);
}

#[test]
fn numbers_begin_anew_and_go_on() {
    let mut s = open(&["a", "b", "x", "c", "d"].map(p).concat());
    let list = ListKind::number(1);
    select(&mut s, (0, 0), (1, 1));
    s.set_list(Some(&list)).unwrap();
    select(&mut s, (3, 0), (4, 1));
    s.set_list(Some(&list)).unwrap();
    assert_eq!(labels(&s), ["1)", "2)", "", "1)", "2)"]);
    assert!(s.numbers().unwrap().can_continue);
    s.continue_numbers().unwrap();
    assert_eq!(labels(&s), ["1)", "2)", "", "3)", "4)"]);
    assert!(!s.numbers().unwrap().can_continue);
    select(&mut s, (4, 0), (4, 0));
    s.restart_numbers(7).unwrap();
    assert_eq!(labels(&s), ["1)", "2)", "", "3)", "7)"]);
    select(&mut s, (1, 0), (1, 0));
    s.restart_numbers(1).unwrap();
    assert_eq!(labels(&s), ["1)", "1)", "", "2)", "7)"]);
    select(&mut s, (2, 0), (2, 0));
    assert_eq!(s.numbers(), None);
    // It is in the file and not only here.
    let again = Session::of(write_doc::Document::open(&s.draft().save().unwrap()).unwrap(), fonts());
    assert_eq!(labels(&again), labels(&s));
}

// --- Styles -------------------------------------------------------------------------------------

#[test]
fn a_style_replaces_most_of_what_was_set_by_hand() {
    let body = "<w:p><w:pPr><w:jc w:val=\"right\"/></w:pPr><w:r><w:rPr><w:sz w:val=\"30\"/><w:lang w:val=\"id-ID\"/></w:rPr><w:t xml:space=\"preserve\">a long one </w:t></w:r><w:r><w:rPr><w:i/><w:sz w:val=\"30\"/></w:rPr><w:t>word</w:t></w:r></w:p>";
    let mut s = open(body);
    s.use_style(&choice(&s, "heading 1").draft).unwrap();
    let head = "<pStyle val=\"Heading1\"/>";
    let words = [("<lang val=\"id-ID\"/>", "a long one "), ("<i/>", "word")];
    assert_eq!(saved(&s), line(head, &words));
    assert_eq!(s.look().para(|f| f.style.to_string()), Some("Heading1".into()));
    // On some words only, the look of its letters.
    select(&mut s, (0, 2), (0, 6));
    s.use_named("Normal").unwrap();
    select(&mut s, (0, 2), (0, 6));
    s.use_style(&choice(&s, "heading 1").draft).unwrap();
    let part = "<rStyle val=\"Heading1Char\"/><lang val=\"id-ID\"/>";
    let lang = "<lang val=\"id-ID\"/>";
    assert_eq!(saved(&s), line("", &[(lang, "a "), (part, "long"), (lang, " one "), ("<i/>", "word")]));
}

#[test]
fn styles_that_the_document_lacks_come_along_when_used() {
    let mut s = open(&p("a title"));
    let names: Vec<_> = s.styles().iter().filter(|c| c.quick).map(|c| c.draft.name.clone()).collect();
    assert_eq!(names[..5], ["Normal", "No Spacing", "heading 1", "heading 2", "heading 3"], "{names:?}");
    assert!(names.iter().filter(|n| *n == "heading 1").count() == 1);
    let title = choice(&s, "Title");
    assert_eq!((title.draft.id.clone(), title.letters.size), (None, 28.0));
    s.use_named("title").unwrap();
    assert_eq!(saved(&s), line("<pStyle val=\"Title\"/>", &[("", "a title")]));
    assert_eq!(s.look().letter(|f| f.size), Some(28.0));
    assert_eq!(choice(&s, "Title").draft.id.as_deref(), Some("Title"));
    // It goes again with the step that brought it.
    s.undo().unwrap();
    assert_eq!((choice(&s, "Title").draft.id, s.can_undo()), (None, false));
    // A style for letters.
    select(&mut s, (0, 2), (0, 7));
    s.use_named("Strong").unwrap();
    assert_eq!(saved(&s), line("", &[("", "a "), ("<rStyle val=\"Strong\"/>", "title")]));
    assert!(s.look().has(Toggle::Bold));
}

#[test]
fn a_style_made_from_the_selection_and_changed_later() {
    let mut s = open(&format!("{P}{}", p("four")));
    select(&mut s, (0, 8), (0, 13));
    let mut new = s.new_style();
    assert_eq!(new.name, "Style 1");
    new.name = "Heading 1".into();
    assert!(matches!(s.keep_style(&new, true), Err(Error::Named(_))));
    new.name = "  ".into();
    assert!(matches!(s.keep_style(&new, true), Err(Error::NoName)));
    new.name = "Note to self".into();
    s.keep_style(&new, true).unwrap();
    // The style centres and is bold, so nothing has to be said twice.
    let style = "<pStyle val=\"NoteToSelf\"/>";
    assert_eq!(saved(&s), line(style, &[("", "one two "), ("<b/>", "three")]) + &line("", &[("", "four")]));
    assert_eq!((s.look().para(|f| f.align), s.look().has(Toggle::Bold)), (Some(Align::Center), true));
    // Another paragraph takes it on, changes, and passes the change on to the style.
    select(&mut s, (1, 0), (1, 4));
    s.use_named("Note to self").unwrap();
    s.format(&CharChange::Size(40.0)).unwrap();
    s.format_paras(&[ParaChange::Align(Align::Right)]).unwrap();
    s.match_named("note to self").unwrap();
    assert_eq!(saved(&s), line(style, &[("", "one two "), ("<b/>", "three")]) + &line(style, &[("", "four")]));
    s.select_all();
    let look = s.look();
    assert_eq!((look.para(|f| f.align), look.letter(|f| f.size)), (Some(Align::Right), Some(40.0)));
    s.undo().unwrap();
    s.select_all();
    assert_eq!(s.look().letter(|f| f.size), None);
}

#[test]
fn a_style_may_have_any_name() {
    let mut s = open(&p("text"));
    let names = ["Überschrift – neu", "Élan", "Заголовок", "标题", "– ", "İçindekiler 1", "a\u{301}b"];
    for name in names {
        let mut new = s.new_style();
        new.name = name.into();
        s.keep_style(&new, true).unwrap();
        choice(&s, name.trim());
        // Word makes ids of the same letters.
        let id = saved(&s).split("pStyle val=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
        assert!(!id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()), "{name}: {id}");
    }
}
