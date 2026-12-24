//! Sections of an open document: breaks between them, which part of the text a change is for, columns, and
//! headers that follow others.
use write_doc::{Columns, Keep, PageChange, Pos, Start, Which, model::*};
use write_session::{Motion::*, Scope, Session};

mod util;
use util::*;

const SETUP: &str = "<w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>";

/// A paragraph that ends a section.
fn end(text: &str, more: &str) -> String {
    let run = if text.is_empty() { String::new() } else { format!("<w:r><w:t>{text}</w:t></w:r>") };
    format!("<w:p><w:pPr><w:sectPr>{SETUP}{more}</w:sectPr></w:pPr>{run}</w:p>")
}

/// The text of every section and what is known of its pages: `L` when they lie, the number of columns, and
/// `c` when it begins where the one before it ends.
fn parts(s: &Session) -> Vec<String> {
    let blocks = &s.snapshot().body().blocks;
    let one = |x: &write_layout::section::Section| {
        let mut text = Vec::new();
        for b in &blocks[x.blocks.clone()] {
            match b {
                Block::Para(p) => text.push(p.plain()),
                Block::Group(_) => text.push("[table]".into()),
                _ => {}
            }
        }
        let lies = if x.size.0 > x.size.1 { "L" } else { "" };
        let columns = if x.columns.len() > 1 { x.columns.len().to_string() } else { String::new() };
        let starts = if x.start == Start::Continuous { "c" } else { "" };
        format!("{}:{lies}{columns}{starts}", text.join("/"))
    };
    s.layout().sections.iter().map(one).collect()
}

fn header(s: &Session, page: usize) -> String {
    let story = s.layout().margin(page, false).and_then(|m| s.snapshot().story(m));
    story.map_or("-".into(), |m| m.paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("/"))
}

const LIE: [PageChange; 1] = [PageChange::Landscape(true)];

fn two() -> [PageChange; 1] {
    [PageChange::Columns(Columns::even(2, 36.0))]
}

// --- Breaks -----------------------------------------------------------------------------------------

#[test]
fn a_section_ends_where_the_caret_is() {
    let mut s = open(&(p("onetwo") + &p("three")));
    select(&mut s, (0, 3), (0, 3));
    s.section_break(Start::NextPage).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (vec!["one:".into(), "two/three:".to_string()], "one¶|two¶three"));
    assert_eq!((s.layout().pages.len(), s.caret().unwrap().page), (2, 1));
    s.undo().unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (vec!["onetwo/three:".to_string()], "one|two¶three"));
    s.section_break(Start::Continuous).unwrap();
    assert_eq!((parts(&s)[1].as_str(), s.layout().pages.len()), ("two/three:c", 1));
}

#[test]
fn what_is_selected_makes_room_for_the_break() {
    let mut s = open(&p("one two"));
    select(&mut s, (0, 3), (0, 4));
    s.section_break(Start::NextPage).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (vec!["one:".into(), "two:".to_string()], "one¶|two"));
}

#[test]
fn a_section_can_begin_with_a_row_of_a_table() {
    let mut s = open(&table());
    // The first cell of the second row.
    let at = s.snapshot().body().paras().iter().position(|p| p.plain() == "a2").unwrap();
    select(&mut s, (at, 1), (at, 1));
    assert!(s.can_begin_section());
    s.section_break(Start::NextPage).unwrap();
    assert_eq!(parts(&s), ["before/[table]/:", "[table]/after:"]);
    assert_eq!(s.snapshot().para(s.selection().head.para).unwrap().plain(), "a2");
    s.undo().unwrap();
    assert_eq!(parts(&s), ["before/[table]/after:"]);
    s.enter_margin(0, false).unwrap();
    assert!(!s.can_begin_section());
    let before = saved(&s);
    s.section_break(Start::NextPage).unwrap();
    assert_eq!(saved(&s), before);
}

#[test]
fn a_column_ends_where_the_caret_is() {
    let mut s = open(&p("onetwo"));
    s.change_pages(Scope::Sections, &two()).unwrap();
    select(&mut s, (0, 3), (0, 3));
    s.column_break().unwrap();
    // It stays one paragraph, as Word has it.
    assert_eq!((see(&s).as_str(), s.layout().pages.len()), ("one|two", 1));
    assert!(saved(&s).contains("<t>one</t><br type=\"column\"/><t>two</t>"), "{}", saved(&s));
    assert!(s.caret().unwrap().x > 290.0, "{:?}", s.caret());
}

// --- Which part of the text -------------------------------------------------------------------------

#[test]
fn selected_paragraphs_get_pages_of_their_own() {
    let mut s = open(&["one", "two", "three", "four"].map(p).concat());
    select(&mut s, (1, 1), (2, 2));
    s.change_pages(Scope::Selection, &LIE).unwrap();
    assert_eq!(parts(&s), ["one:", "two/three:L", "four:"]);
    assert_eq!(see(&s), "one¶t<wo¶th|ree¶four", "it stays selected");
    s.undo().unwrap();
    assert_eq!(parts(&s), ["one/two/three/four:"]);

    // Up to the start of a paragraph takes nothing of that one. Columns begin on the same page.
    select(&mut s, (0, 0), (2, 0));
    s.change_pages(Scope::Selection, &two()).unwrap();
    assert_eq!(parts(&s), ["one/two:2", "three/four:c"]);
    assert_eq!(s.layout().pages.len(), 1);
    // The same once more needs no breaks.
    s.change_pages(Scope::Selection, &[PageChange::Columns(Columns::even(3, 20.0))]).unwrap();
    assert_eq!(parts(&s), ["one/two:3", "three/four:c"]);
}

#[test]
fn a_wide_table_gets_a_page_that_lies() {
    let mut s = open(&table());
    let at = s.snapshot().body().paras().iter().position(|p| p.plain() == "b2").unwrap();
    select(&mut s, (at, 0), (at, 0));
    s.change_pages(Scope::Selection, &LIE).unwrap();
    // The paragraph below the table is there to end the section.
    assert_eq!(parts(&s), ["before:", "[table]/:L", "after:"]);
    assert_eq!(s.layout().pages.len(), 3);
}

#[test]
fn a_selection_over_several_sections_changes_those_between_as_a_whole() {
    let mut s = open(&(p("a") + &end("b", "") + &end("c", "") + &p("d") + &p("e")));
    select(&mut s, (1, 0), (3, 1));
    s.change_pages(Scope::Selection, &LIE).unwrap();
    assert_eq!(parts(&s), ["a:", "b:L", "c:L", "d:L", "e:"]);
}

#[test]
fn from_here_on_all_pages_change() {
    let text = p("a") + &p("bc") + &end("d", "") + &p("e");
    let mut s = open(&text);
    select(&mut s, (1, 1), (1, 1));
    s.change_pages(Scope::Onward, &LIE).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (["a:", "bc/d:L", "e:L"].map(String::from).to_vec(), "a¶b|c¶d¶e"));

    // At the end of a paragraph it is what comes next, and at the end of all there is an empty one for that.
    let mut s = open(&text);
    select(&mut s, (1, 2), (1, 2));
    s.change_pages(Scope::Onward, &LIE).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (["a/bc:", "d:L", "e:L"].map(String::from).to_vec(), "a¶bc¶|d¶e"));
    let mut s = open(&text);
    select(&mut s, (2, 1), (2, 1));
    s.change_pages(Scope::Onward, &LIE).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (["a/bc/d:", "e:L"].map(String::from).to_vec(), "a¶bc¶d¶|e"));
    let mut s = open(&text);
    select(&mut s, (3, 1), (3, 1));
    s.change_pages(Scope::Onward, &LIE).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (["a/bc/d:", "e:", ":L"].map(String::from).to_vec(), "a¶bc¶d¶e¶|"));

    // Where a section begins, no break is needed.
    let mut s = open(&text);
    s.change_pages(Scope::Onward, &LIE).unwrap();
    assert_eq!(parts(&s), ["a/bc/d:L", "e:L"]);
}

#[test]
fn a_change_that_cannot_be_leaves_no_breaks() {
    let mut s = open(&(p("one") + &p("two")));
    select(&mut s, (1, 0), (1, 1));
    let narrow = [PageChange::Columns(Columns::even(9, 36.0))];
    assert!(s.change_pages(Scope::Selection, &narrow).is_err());
    assert_eq!((parts(&s), s.modified()), (vec!["one/two:".to_string()], false));
}

#[test]
fn only_what_makes_a_difference_is_offered() {
    let mut s = open(&(p("one") + &p("two")));
    assert_eq!(s.scopes(), [Scope::Sections, Scope::Onward]);
    select(&mut s, (0, 0), (0, 2));
    assert_eq!(s.scopes(), [Scope::Sections, Scope::Selection, Scope::Onward]);
    s.section_break(Start::NextPage).unwrap();
    assert_eq!(s.scopes(), [Scope::Sections, Scope::Onward, Scope::Document]);
    s.enter_margin(0, false).unwrap();
    assert_eq!(s.scopes(), [Scope::Sections, Scope::Document]);
    let s = open(&table());
    let mut s = s;
    let at = s.snapshot().body().paras().iter().position(|p| p.plain() == "b2").unwrap();
    select(&mut s, (at, 0), (at, 0));
    assert_eq!(s.scopes(), [Scope::Sections, Scope::Selection, Scope::Onward]);
}

/// A table of contents that Word made is one block with many paragraphs, and bookmarks between paragraphs are
/// blocks without any. The pages of the right section change for all that.
#[test]
fn what_stands_in_a_document_does_not_lead_to_other_sections() {
    let contents = format!("<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>", ["a", "b", "c", "d", "e"].map(p).concat());
    let mark = "<w:bookmarkStart w:id=\"1\" w:name=\"x\"/><w:bookmarkEnd w:id=\"1\"/>";
    let body = contents + &end("f", "") + &p("one") + mark + &end("two", "") + &p("three");
    let lies = |s: &Session| s.layout().sections.iter().map(|x| x.size.0 > x.size.1).collect::<Vec<_>>();
    for (n, id) in [(5, 0), (6, 1), (7, 1), (8, 2)] {
        let mut s = open(&body);
        select(&mut s, (n, 0), (n, 0));
        assert_eq!(s.sections_here(), id..id + 1);
        s.change_pages(Scope::Sections, &LIE).unwrap();
        assert_eq!(lies(&s), (0..3).map(|i| i == id).collect::<Vec<_>>());
        s.undo().unwrap();
        s.change_pages(Scope::Onward, &LIE).unwrap();
        let from = lies(&s).iter().position(|l| *l).unwrap();
        assert!(lies(&s)[from..].iter().all(|l| *l), "{:?}", lies(&s));
        s.undo().unwrap();
        s.go_to_section(id).unwrap();
        assert_eq!(s.sections_here(), id..id + 1);
    }
    // Endnotes come after the text of the last section and are not in it.
    let note = "<w:p><w:r><w:t>one</w:t></w:r><w:r><w:endnoteReference w:id=\"1\"/></w:r></w:p>";
    let notes = "<w:endnote w:id=\"1\"><w:p><w:r><w:t>note</w:t></w:r></w:p></w:endnote>";
    let mut s = open_with(&(end("a", "") + note), &[("endnotes", notes)]);
    s.go_to_section(1).unwrap();
    assert_eq!(s.sections_here(), 1..2);
}

#[test]
fn the_same_part_twice_gets_one_section() {
    let mut s = open(&table());
    let at = s.snapshot().body().paras().iter().position(|p| p.plain() == "a2").unwrap();
    select(&mut s, (at, 1), (at, 1));
    s.change_pages(Scope::Selection, &LIE).unwrap();
    let want = parts(&s);
    let pages = s.layout().pages.len();
    s.change_pages(Scope::Selection, &two()).unwrap();
    assert_eq!((parts(&s), s.layout().pages.len()), (want.iter().map(|p| p.replace(":L", ":L2")).collect(), pages));
}

#[test]
fn what_holds_for_all_pages_makes_no_section() {
    let mut s = open(&["one", "two", "three"].map(p).concat());
    select(&mut s, (1, 0), (1, 3));
    for scope in [Scope::Selection, Scope::Onward] {
        s.change_pages(scope, &[PageChange::Mirrored(true)]).unwrap();
        assert_eq!(parts(&s), ["one/two/three:"]);
    }
    assert!(s.layout().formats.mirrored);
}

/// A break after a heading or an item leaves room for text, and not for another one of those.
#[test]
fn what_follows_a_break_is_no_empty_heading() {
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:next w:val=\"Normal\"/><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr></w:style><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>";
    let heading = "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>one</w:t></w:r></w:p>";
    for onward in [false, true] {
        let mut s = open_with(heading, &[("styles", styles)]);
        select(&mut s, (0, 3), (0, 3));
        match onward {
            false => s.section_break(Start::NextPage).unwrap(),
            true => s.change_pages(Scope::Onward, &LIE).unwrap(),
        }
        let paras = s.snapshot().body().paras();
        let looks: Vec<_> = paras.iter().map(|p| (p.plain(), p.props.has("pStyle"))).collect();
        assert_eq!(looks, [("one".to_string(), true), (String::new(), false)], "{onward}");
    }
}

// --- Two sections become one ---------------------------------------------------------------------------

#[test]
fn backspace_takes_the_break_away_and_no_text() {
    let text = p("one") + &end("two", "") + &p("three");
    let mut s = open(&text);
    select(&mut s, (2, 0), (2, 0));
    assert_eq!(s.break_beside(Left), Some(0));
    s.erase(Left).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (vec!["one/two/three:".to_string()], "one¶two¶|three"));
    // And the next one joins the paragraphs.
    s.erase(Left).unwrap();
    assert_eq!(see(&s), "one¶two|three");
    s.undo().unwrap();
    s.undo().unwrap();
    select(&mut s, (1, 3), (1, 3));
    assert_eq!((s.break_beside(Right), s.break_beside(Left)), (Some(0), None));
    s.erase(Right).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (vec!["one/two/three:".to_string()], "one¶two|¶three"));

    // An empty paragraph that only held the break goes with it.
    let mut s = open(&(p("one") + &end("", "") + &p("three")));
    select(&mut s, (2, 0), (2, 0));
    s.erase(Left).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (vec!["one/three:".to_string()], "one¶|three"));
}

#[test]
fn the_caret_goes_on_when_its_paragraph_goes_with_the_break() {
    let mut s = open(&(p("one") + &end("", "") + &p("three")));
    select(&mut s, (1, 0), (1, 0));
    assert_eq!(s.break_beside(Right), Some(0));
    s.erase(Right).unwrap();
    assert_eq!(see(&s), "one¶|three");
}

/// Backspace takes an item out of its list first, so it does not ask about pages yet.
#[test]
fn the_number_of_an_item_goes_before_the_break() {
    let item = "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>two</w:t></w:r></w:p>";
    let list = "<w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.\"/></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";
    let mut s = open_with(&(end("one", "") + item), &[("numbering", list)]);
    select(&mut s, (1, 0), (1, 0));
    assert_eq!(s.break_beside(Left), None);
    s.erase(Left).unwrap();
    assert_eq!((parts(&s).len(), s.break_beside(Left)), (2, Some(0)));
}

#[test]
fn either_section_can_give_the_pages() {
    let wide = "<w:pgSz w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"/>";
    let body = p("one") + &end("two", "").replace("<w:pgSz w:w=\"11906\" w:h=\"16838\"/>", wide) + &p("three");
    let mut s = open(&body);
    assert!(s.sections_differ(0));
    s.join_sections(0, Keep::Second).unwrap();
    assert_eq!(parts(&s), ["one/two/three:"]);
    s.undo().unwrap();
    s.join_sections(0, Keep::First).unwrap();
    assert_eq!(parts(&s), ["one/two/three:L"]);
    let s = open(&(end("one", "") + &p("two")));
    assert!(!s.sections_differ(0), "how a section begins is no difference between pages");
}

// --- Text that goes with a break ---------------------------------------------------------------------------

fn pos(s: &Session, (para, at): (usize, usize)) -> Pos {
    Pos { para: s.snapshot().body().paras()[para].id, at }
}

/// Three sections: the pages of the second one lie.
fn three() -> Session {
    let wide = "<w:pgSz w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"/>";
    let lie = end("four", "").replace("<w:pgSz w:w=\"11906\" w:h=\"16838\"/>", wide);
    open(&(p("one") + &end("two", "") + &p("three") + &lie + &p("five") + &p("six")))
}

#[test]
fn text_that_goes_leaves_the_pages_of_what_stays() {
    // From where to where, and what is left with the caret in it.
    for (from, to, left, caret) in [
        // Something is left on both sides, which look different: the break stays between them.
        ((1, 1), (2, 2), ["one/t:", "ree/four:L", "five/six:"].as_slice(), (1, 1)),
        ((0, 1), (2, 5), &["o:", "/four:L", "five/six:"], (0, 1)),
        ((0, 3), (3, 1), &["one:", "our:L", "five/six:"], (0, 3)),
        ((2, 2), (5, 1), &["one/two:", "th:L", "ix:"], (2, 2)),
        // Only the first section has text left, and keeps its pages.
        ((1, 1), (3, 4), &["one/t:", "five/six:"], (1, 1)),
        ((2, 1), (5, 3), &["one/two:", "t:L"], (2, 1)),
        // Only the last one has.
        ((0, 0), (2, 2), &["ree/four:L", "five/six:"], (0, 0)),
        ((2, 0), (4, 1), &["one/two:", "ive/six:"], (2, 0)),
        // The whole of one section, with its break.
        ((2, 0), (4, 0), &["one/two:", "five/six:"], (2, 0)),
        // Nothing is left.
        ((0, 0), (5, 3), &[":"], (0, 0)),
    ] {
        let mut s = three();
        let was = saved(&s);
        select(&mut s, from, to);
        s.erase(Right).unwrap();
        assert_eq!(parts(&s), left, "{from:?} to {to:?}");
        let head = s.selection().head;
        let at = s.snapshot().body().paras().iter().position(|p| p.id == head.para).unwrap();
        assert_eq!((at, head.at), caret, "{from:?} to {to:?}");
        s.undo().unwrap();
        assert_eq!(saved(&s), was);
        // What is typed in its place makes no difference. Up to the start of a paragraph that is text of the
        // one before it, which stays one.
        select(&mut s, from, to);
        s.input("X").unwrap();
        if to.1 == 0 {
            assert_eq!(parts(&s), ["one/two:", "X:L", "five/six:"]);
            continue;
        }
        let typed: Vec<_> = parts(&s).iter().map(|p| p.replace('X', "")).collect();
        assert_eq!((typed, saved(&s).matches('X').count()), (left.iter().map(|p| p.to_string()).collect(), 1));
    }
    // Whole paragraphs leave no empty one.
    let mut s = three();
    select(&mut s, (1, 0), (2, 0));
    s.erase(Right).unwrap();
    assert_eq!(
        (parts(&s), see(&s).as_str()),
        (vec!["one:".into(), "three/four:L".into(), "five/six:".to_string()], "one¶|three¶four¶five¶six")
    );
    // Pages that look the same have no such break, also when others between them went.
    s.undo().unwrap();
    select(&mut s, (1, 1), (4, 1));
    s.erase(Right).unwrap();
    assert_eq!(parts(&s), ["one/tive/six:"]);
    let mut s = open(&(p("one") + &end("two", "") + &p("three")));
    select(&mut s, (1, 1), (2, 2));
    s.erase(Right).unwrap();
    assert_eq!((parts(&s), see(&s).as_str()), (vec!["one/tree:".to_string()], "one¶t|ree"));
}

#[test]
fn a_break_that_is_selected_alone_goes() {
    let mut s = three();
    select(&mut s, (1, 3), (2, 0));
    assert_eq!((s.break_beside(Left), s.break_beside(Right)), (Some(0), Some(0)));
    s.erase(Left).unwrap();
    assert_eq!(
        (parts(&s), see(&s).as_str()),
        (vec!["one/two/three/four:L".into(), "five/six:".into()], "one¶two|¶three¶four¶five¶six")
    );
    s.undo().unwrap();
    // Typing over it is no wish to change the pages.
    select(&mut s, (1, 3), (2, 0));
    s.input("X").unwrap();
    assert_eq!(parts(&s), ["one/twoX:", "three/four:L", "five/six:"]);
    select(&mut s, (1, 2), (2, 0));
    assert_eq!(s.break_beside(Right), None);
}

#[test]
fn text_that_moves_leaves_and_brings_its_pages() {
    // Text on both sides of a break moves below, and takes the break along.
    let mut s = three();
    select(&mut s, (1, 1), (2, 2));
    let to = pos(&s, (5, 1));
    s.move_selection(to, false).unwrap();
    assert_eq!(parts(&s), ["one/t:", "ree/four:L", "five/s:", "wo:", "thix:"]);
    s.undo().unwrap();
    // To the paragraph that it ends in.
    select(&mut s, (1, 1), (2, 2));
    let to = pos(&s, (2, 4));
    s.move_selection(to, false).unwrap();
    assert_eq!(parts(&s), ["one/t:", "re:L", "wo:", "the/four:L", "five/six:"]);
    s.undo().unwrap();
    // A whole section, up to the front.
    select(&mut s, (2, 0), (4, 0));
    let to = pos(&s, (0, 0));
    s.move_selection(to, false).unwrap();
    assert_eq!(parts(&s), ["three/four:L", "one/two:", "five/six:"]);
}

// --- Headers that follow others ---------------------------------------------------------------------------

#[test]
fn a_header_stops_following_the_one_before_it_and_goes_on_again() {
    let mut s = open(&(end("one", "") + &end("two", "") + &p("three")));
    s.enter_margin(0, false).unwrap();
    assert!(!s.can_link());
    s.input("top").unwrap();
    s.enter_margin(1, false).unwrap();
    assert!(s.can_link() && s.margin().unwrap().shared());
    s.go(End, false);
    s.link_margin(false).unwrap();
    // It begins as the same text with the caret where it was.
    let m = s.margin().unwrap();
    assert_eq!((m.shared(), m.section, m.page, s.selection().head.at), (false, 1, 1, 3));
    s.input(" two").unwrap();
    assert_eq!([0, 1, 2].map(|n| header(&s, n)), ["top", "top two", "top two"]);
    assert_eq!((s.margin_pages(), s.near_page()), (vec![1, 2], 1));

    s.link_margin(true).unwrap();
    assert_eq!([0, 1, 2].map(|n| header(&s, n)), ["top"; 3]);
    assert!(s.margin().unwrap().shared());
    assert_eq!((s.margin_pages(), s.near_page()), (vec![0, 1, 2], 1));
    s.undo().unwrap();
    assert_eq!([0, 1, 2].map(|n| header(&s, n)), ["top", "top two", "top two"]);
}

#[test]
fn a_section_without_any_header_gets_an_empty_one_of_its_own() {
    let mut s = open(&(end("one", "") + &p("two")));
    s.enter_margin(1, true).unwrap();
    assert!(s.margin().unwrap().shared());
    s.link_margin(false).unwrap();
    s.input("mine").unwrap();
    let m = s.margin().unwrap();
    assert_eq!((m.section, m.from, m.which), (1, 1, Which::Default));
    assert_eq!(s.layout().margin(0, true), None);
    s.leave_margin().unwrap();
    assert_eq!(parts(&s), ["one:", "two:"]);
}

#[test]
fn an_empty_page_between_sections_has_no_header() {
    let mut s = open(&(end("one", "") + &p("two")));
    select(&mut s, (1, 0), (1, 0));
    s.change_pages(Scope::Sections, &[PageChange::Start(Start::OddPage)]).unwrap();
    assert_eq!(s.layout().pages.iter().map(|p| p.empty).collect::<Vec<_>>(), [false, true, false]);
    let before = saved(&s);
    s.enter_margin(1, false).unwrap();
    assert_eq!((s.margin(), saved(&s)), (None, before));
    s.enter_margin(2, false).unwrap();
    assert_eq!(s.margin().map(|m| m.page), Some(2));
}

#[test]
fn a_header_in_the_text_is_not_linked() {
    let mut s = open(&(end("one", "") + &p("two")));
    let before = saved(&s);
    assert!(!s.can_link());
    s.link_margin(false).unwrap();
    s.link_margin(true).unwrap();
    assert_eq!(saved(&s), before);
    let id = s.snapshot().body().paras()[1].id;
    s.select(Pos { para: id, at: 0 }, Pos { para: id, at: 0 });
    assert_eq!(s.margin_pages(), Vec::<usize>::new());
}

#[test]
fn the_caret_goes_to_where_a_section_begins() {
    let table = "<w:tbl><w:tblGrid><w:gridCol w:w=\"3000\"/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
    let mut s = open(&(end("one", "") + table + &end("two", "") + &p("three")));
    for (n, want) in [(1, "one¶|cell¶two¶three"), (2, "one¶cell¶two¶|three"), (0, "|one¶cell¶two¶three")] {
        s.go_to_section(n).unwrap();
        assert_eq!((see(&s).as_str(), s.sections_here()), (want, n..n + 1));
    }
    s.go_to_section(7).unwrap();
    assert_eq!(s.sections_here(), 0..1);
    // Out of a header as well.
    s.enter_margin(0, false).unwrap();
    s.go_to_section(2).unwrap();
    assert_eq!((s.margin(), s.sections_here()), (None, 2..3));
}
