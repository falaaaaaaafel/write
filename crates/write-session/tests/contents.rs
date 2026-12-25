//! Making, changing and removing tables of contents and lists of figures.
mod util;
use util::*;
use write_doc::{Caption, Contents, LinkGoal, PageChange, Pos, Reference, Stays, TargetKind, toc::Plan};
use write_session::{Error, Listing, Motion, NewPicture, Scope, Session, Unit};

/// A heading of the first level has a style. The test document has none for the others.
fn head(level: usize, text: &str) -> String {
    let look = match level {
        1 => "<w:pStyle w:val=\"Heading1\"/>".to_string(),
        _ => format!("<w:outlineLvl w:val=\"{}\"/>", level - 1),
    };
    format!("<w:p><w:pPr>{look}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn figure(n: usize, text: &str) -> String {
    let number = format!("<w:fldSimple w:instr=\"SEQ Figure\"><w:r><w:t>{n}</w:t></w:r></w:fldSimple>");
    format!(
        "<w:p><w:r><w:t xml:space=\"preserve\">Figure </w:t></w:r>{number}<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>"
    )
}

fn text(s: &Session) -> Vec<String> {
    s.snapshot().body().paras().iter().map(|p| p.plain()).collect()
}

fn book() -> String {
    head(1, "One") + &head(2, "Detail") + &p("words") + &head(1, "Two")
}

/// Its title looks like a chapter, but is none.
#[test]
fn the_title_does_not_count_as_a_chapter() {
    // Word puts the style for it into its documents, mostly without a word about numbers.
    let own = "<w:style w:type=\"paragraph\" w:styleId=\"TOCHeading\"><w:name w:val=\"TOC Heading\"/><w:basedOn w:val=\"Heading1\"/>\
               <w:pPr>MORE<w:outlineLvl w:val=\"9\"/></w:pPr></w:style>";
    for (style, title) in [(None, ""), (Some(""), ""), (Some("<w:numPr><w:numId w:val=\"1\"/></w:numPr>"), "1.")] {
        let mut s = open(&(p("before") + &book()));
        s.set_chapters(Some(0)).unwrap();
        if let Some(more) = style {
            s = changed(&s, "word/styles.xml", |xml, _| {
                xml.replace("</w:styles>", &(own.replace("MORE", more) + "</w:styles>"))
            });
        }
        s.go(Motion::ParaDown, false);
        s.insert_contents(&Contents::headings(3), true).unwrap();
        s.freshen().unwrap();
        assert_eq!(text(&s)[..3], ["before", "Contents", "1\tOne\t1"], "{style:?}");
        assert_eq!(s.headings().iter().map(|h| h.number.clone()).collect::<Vec<_>>(), ["1", "", "2"], "{style:?}");
        let id = para(&s, "Contents").id;
        let labels = s.layout().formats.labels(s.snapshot().body());
        assert_eq!(labels.get(&id).map_or("", |l| &*l.text), title, "{style:?}");
    }
}

#[test]
fn a_table_of_contents_comes_with_its_title() {
    let mut s = open(&(p("before") + &book()));
    s.go(Motion::ParaDown, false);
    s.insert_contents(&Contents::headings(3), true).unwrap();
    let all = ["before", "Contents", "One\t1", "Detail\t1", "Two\t1", "", "One", "Detail", "words", "Two"];
    assert_eq!(text(&s), all);
    let xml = saved(&s);
    let (_, rest) = xml.split_once("<sdt>").unwrap();
    let (table, _) = rest.split_once("</sdt>").unwrap();
    assert!(
        table.starts_with(
            "<sdtPr><docPartObj><docPartGallery val=\"Table of Contents\"/><docPartUnique/></docPartObj></sdtPr>\
             <sdtContent><p><pPr><pStyle val=\"TOCHeading\"/></pPr><r><t>Contents</t></r></p>"
        ),
        "{table}"
    );
    assert!(table.contains("> TOC \\o \"1-3\" \\h \\z \\u </instrText>"), "{table}");
    assert!(table.contains("<tab val=\"right\" leader=\"dot\" pos="));
    // The caret stays before what it stood before.
    assert!(see(&s).contains("¶|One¶Detail¶words"), "{}", see(&s));
    // The title is no heading.
    assert_eq!(s.headings().len(), 3);
    s.undo().unwrap();
    assert_eq!(text(&s), ["before", "One", "Detail", "words", "Two"]);
}

#[test]
fn a_table_goes_between_paragraphs() {
    // Into the middle of one.
    let mut s = open(&(p("left right") + &book()));
    select(&mut s, (0, 4), (0, 4));
    s.insert_contents(&Contents::headings(1), false).unwrap();
    assert_eq!(text(&s)[..5], ["left", "One\t1", "Two\t1", "", " right"]);
    // An empty one becomes the table.
    let mut s = open(&("<w:p/>".to_string() + &book()));
    s.insert_contents(&Contents::headings(1), false).unwrap();
    assert_eq!(text(&s)[..4], ["One\t1", "Two\t1", "", "One"]);
    // Without headings it says so, and finds them later.
    let mut s = open(&(p("words") + &p("more")));
    s.go(Motion::End, false);
    s.insert_contents(&Contents::headings(3), false).unwrap();
    assert!(text(&s)[2].starts_with("No table of contents entries found."), "{:?}", text(&s));
    s.go(Motion::Start, false);
    s.use_named("heading 1").unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s)[..3], ["words", "more", "words\t1"]);
    // There is no place for one in a header.
    s.enter_margin(0, false).unwrap();
    assert!(!s.takes_contents());
}

#[test]
fn a_table_can_be_changed() {
    let mut s = open(&("<w:p/>".to_string() + &book()));
    s.insert_contents(&Contents::headings(3), false).unwrap();
    assert_eq!(s.contents(), None);
    s.go(Motion::Start, false);
    let now = s.contents().unwrap();
    assert_eq!((now.plan.headings.clone(), now.leader, now.plan.links), (Some(1..=3), Some('.'), true));
    let new = Contents { plan: Plan { headings: Some(1..=1), links: false, ..now.plan.clone() }, leader: None };
    s.change_contents(&new).unwrap();
    assert_eq!(text(&s)[..3], ["One\t1", "Two\t1", ""]);
    let xml = saved(&s);
    assert!(
        !xml.contains("leader=") && !xml.contains("<hyperlink") && xml.contains(" TOC \\o \"1-1\" \\z \\u "),
        "{xml}"
    );
    assert_eq!(s.contents(), Some(new.clone()));
    // Pages can go, or stand right after the text.
    let plan = Plan { between: Some(" ".into()), ..new.plan.clone() };
    s.change_contents(&Contents { plan, ..new.clone() }).unwrap();
    assert_eq!(text(&s)[..2], ["One 1", "Two 1"]);
    let plan = Plan { pageless: Some(1..=9), ..new.plan.clone() };
    s.change_contents(&Contents { plan, ..new }).unwrap();
    assert_eq!(text(&s)[..2], ["One", "Two"]);
    (0..3).for_each(|_| s.undo().unwrap());
    assert_eq!(text(&s)[..4], ["One\t1", "Detail\t1", "Two\t1", ""]);
    assert_eq!(s.contents(), Some(now));
}

#[test]
fn a_table_can_be_removed() {
    let mut s = open(&book());
    s.insert_contents(&Contents::headings(3), true).unwrap();
    s.go(Motion::Start, false);
    s.go(Motion::ParaDown, false);
    s.remove_list().unwrap();
    assert_eq!(text(&s), ["One", "Detail", "words", "Two"]);
    assert!(!saved(&s).contains("sdt"));
    assert_eq!(see(&s), "|One¶Detail¶words¶Two");
    s.undo().unwrap();
    assert_eq!(text(&s)[..3], ["Contents", "One\t1", "Detail\t1"]);
    // One without a title, between others.
    let mut s = open(&(p("before") + &book()));
    s.go(Motion::LineEnd, false);
    s.insert_contents(&Contents::headings(3), false).unwrap();
    s.go(Motion::Start, false);
    s.go(Motion::ParaDown, false);
    s.remove_list().unwrap();
    assert_eq!(text(&s), ["before", "One", "Detail", "words", "Two"]);
    // The only thing in a document.
    let mut s = open("<w:p/>");
    s.insert_contents(&Contents::headings(3), true).unwrap();
    s.go(Motion::Start, false);
    s.go(Motion::ParaDown, false);
    s.remove_list().unwrap();
    assert_eq!(text(&s), [""]);
}

/// Taken out by hand, a table does not come back.
#[test]
fn a_table_that_is_deleted_stays_away() {
    let mut s = open(&(p("before") + "<w:p/>" + &book()));
    s.go(Motion::ParaDown, false);
    s.insert_contents(&Contents::headings(3), false).unwrap();
    let paras: Vec<_> = s.snapshot().body().paras().iter().map(|p| (p.id, p.len())).collect();
    let pos = |n: usize, at: usize| write_doc::Pos { para: paras[n].0, at };
    s.select(pos(1, 0), pos(4, paras[4].1));
    s.erase(Motion::Right).unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s), ["before", "", "One", "Detail", "words", "Two"]);
    assert!(!saved(&s).contains("fldChar"));
}

#[test]
fn figures_have_a_list_of_their_own() {
    let mut s = open(&("<w:p/>".to_string() + &figure(1, " A map") + &figure(2, " A plan")));
    s.insert_contents(&Contents::figures("Figure"), false).unwrap();
    assert_eq!(text(&s)[..3], ["Figure 1 A map\t1", "Figure 2 A plan\t1", ""]);
    let xml = saved(&s);
    assert!(xml.contains(" TOC \\h \\z \\c \"Figure\" ") && xml.contains("<pStyle val=\"TableofFigures\"/>"), "{xml}");
    s.go(Motion::Start, false);
    let now = s.contents().unwrap();
    assert_eq!(now, Contents::figures("Figure"));
    // Without the label and the number.
    let plan = Plan { bare: true, ..now.plan.clone() };
    s.change_contents(&Contents { plan, ..now }).unwrap();
    assert_eq!(text(&s)[..2], ["A map\t1", "A plan\t1"]);
    assert!(saved(&s).contains(" TOC \\h \\z \\a \"Figure\" "));
}

#[test]
fn a_paragraph_can_be_put_into_the_table() {
    let mut s = open(&("<w:p/>".to_string() + &book()));
    s.insert_contents(&Contents::headings(3), false).unwrap();
    let words = para(&s, "words");
    s.select(write_doc::Pos { para: words.id, at: 0 }, write_doc::Pos { para: words.id, at: 0 });
    assert_eq!(s.contents_level(), None);
    s.set_contents_level(Some(1)).unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s)[..4], ["One\t1", "Detail\t1", "words\t1", "Two\t1"]);
    assert_eq!(s.contents_level(), Some(1));
    s.set_contents_level(None).unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s)[..3], ["One\t1", "Detail\t1", "Two\t1"]);
}

/// What Write writes itself takes nothing else, as that would go again without a word.
#[test]
fn nothing_can_be_added_to_a_table_or_a_reference() {
    let mut s = open(&book());
    s.insert_contents(&Contents::headings(3), false).unwrap();
    let line = Pos { para: s.snapshot().body().paras()[1].id, at: 2 };
    s.select(line, line);
    let to = s.targets(&TargetKind::Heading)[0].clone();
    let caption = Caption { label: "Figure".into(), text: "".into(), numbers: Default::default(), bare: false };
    for done in [
        s.set_bookmark("here"),
        s.set_link(&LinkGoal::Top, None),
        s.insert_caption(&caption, false),
        s.insert_reference(&to, &Reference::default()),
    ] {
        assert!(matches!(done, Err(Error::Told)), "{done:?}");
    }
    let (words, end) = (para(&s, "words").id, "words".len());
    s.select(Pos { para: words, at: end }, Pos { para: words, at: end });
    s.insert_reference(&to, &Reference { link: false, ..Default::default() }).unwrap();
    s.go(Motion::Left, false);
    assert!(matches!(s.set_bookmark("here"), Err(Error::Told)));
    assert!(matches!(s.set_link(&LinkGoal::Top, None), Err(Error::Told)));
    // All of a reference can have a name, or be a link.
    let len = s.snapshot().para(words).unwrap().len();
    s.select(Pos { para: words, at: end }, Pos { para: words, at: len });
    s.set_link(&LinkGoal::Top, None).unwrap();
}

#[test]
fn a_table_can_be_looked_at_before_it_is_made() {
    let mut s = open(&(p("before") + &book() + &figure(1, ": Shore") + &figure(2, ": Tide")));
    let told = |s: &Session, c: &Contents, most: usize| -> Vec<String> {
        let line = |l: write_session::Listed| format!("{} {} {}", l.level, l.text, l.page.unwrap_or("none".into()));
        s.listed(c, most).into_iter().map(line).collect()
    };
    assert_eq!(told(&s, &Contents::headings(3), 9), ["1 One 1", "2 Detail 1", "1 Two 1"]);
    assert_eq!(told(&s, &Contents::headings(1), 9), ["1 One 1", "1 Two 1"]);
    assert_eq!(told(&s, &Contents::figures("Figure"), 1), ["1 Figure 1: Shore 1"]);
    let mut c = Contents::figures("Figure");
    (c.plan.captions, c.plan.bare, c.plan.pageless) = (Some("Figure".into()), true, Some(1..=9));
    assert_eq!(told(&s, &c, 9), ["1 : Shore none", "1 : Tide none"]);
    assert!(!s.modified());
    // Its own lines are not part of it.
    s.insert_contents(&Contents::headings(3), true).unwrap();
    s.go(Motion::Start, false);
    s.go(Motion::ParaUp, false);
    assert_eq!(told(&s, &Contents::headings(3), 9), ["1 One 1", "2 Detail 1", "1 Two 1"]);
}

#[test]
fn text_that_is_no_heading_keeps_its_style() {
    let own = "<w:p><w:pPr><w:pStyle w:val=\"Own\"/></w:pPr><w:r><w:t>words</w:t></w:r></w:p>";
    let mut s = open(own);
    s.set_contents_level(None).unwrap();
    assert!(saved(&s).contains("<pStyle val=\"Own\"/>") && !s.can_undo());
    // Of several paragraphs, those that are not so already change.
    let mut s = open(&(head(1, "One") + &p("two")));
    select(&mut s, (0, 0), (1, 1));
    s.set_contents_level(Some(1)).unwrap();
    assert_eq!(saved(&s).matches("<pStyle val=\"Heading1\"/>").count(), 2);
}

#[test]
fn a_table_that_has_to_stay_says_why() {
    let table = |lock: &str, props: &str| {
        let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"{lock}/></w:r>");
        let code = "<w:r><w:instrText> TOC \\o </w:instrText></w:r>";
        let line = |t: &str, props: &str| format!("<w:p><w:pPr>{props}</w:pPr>{t}<w:r><w:t>line</w:t></w:r></w:p>");
        let begin = c("begin") + code + &c("separate");
        line(&begin, "") + &line("", props) + &format!("<w:p>{}</w:p>", c("end").replace(lock, ""))
    };
    for (lock, props) in [(" w:fldLock=\"1\"", ""), ("", "<w:sectPr/>")] {
        let mut s = open(&(table(lock, props) + &book()));
        let was = text(&s);
        for done in [s.renew_list(), s.change_contents(&Contents::headings(1))] {
            assert!(matches!(done, Err(Error::Stays(_))), "{done:?}");
        }
        // The others can still be brought up to date.
        s.renew().unwrap();
        assert_eq!(text(&s), was);
        assert!(!s.can_undo());
    }
}

#[test]
fn a_table_cannot_begin_in_another() {
    let mut s = open(&book());
    s.insert_contents(&Contents::headings(3), false).unwrap();
    let first = s.snapshot().body().paras()[1].id;
    let below = Pos { para: para(&s, "words").id, at: 2 };
    for (a, b) in [(Pos { para: first, at: 1 }, below), (below, Pos { para: first, at: 1 })] {
        s.select(a, b);
        assert!(!s.takes_contents());
    }
}

/// Other tables may list the first line of this one, when it is a heading. They give it a name then.
#[test]
fn the_caret_stays_in_a_table_that_is_asked_for_something_else() {
    let mut s = open(&(head(1, "One") + &head(1, "Two")));
    s.go(Motion::End, false);
    s.insert_contents(&Contents::headings(3), false).unwrap();
    s.go(Motion::Start, false);
    s.insert_contents(&Contents::headings(2), false).unwrap();
    s.go(Motion::Start, false);
    s.use_named("heading 1").unwrap();
    assert!(s.contents().is_some());
    s.change_contents(&Contents::headings(1)).unwrap();
    assert_eq!(s.contents().map(|c| c.plan), Some(Contents::headings(1).plan));
}

/// The end of a table stands in the paragraph below it. What is put there must not go into the table.
#[test]
fn what_goes_below_a_table_stays_when_that_is_written_anew() {
    for whole in [false, true] {
        let mut s = open(&(book() + &p("last")));
        s.insert_contents(&Contents::headings(3), false).unwrap();
        let end = s.snapshot().body().fields().iter().find(|f| f.name() == "TOC").unwrap().range.end.para;
        let c = s.layout().caret(end, 0, false, 0).unwrap();
        let unit = if whole { Unit::Para } else { Unit::Char };
        s.press(c.page, c.x, c.top + c.height / 2.0, unit, false).unwrap();
        assert_eq!(s.selection().anchor, Pos { para: end, at: 1 });
        s.insert_contents(&Contents::figures("Figure"), false).unwrap();
        let tables = |s: &Session| s.snapshot().body().fields().iter().filter(|f| f.name() == "TOC").count();
        assert_eq!(tables(&s), 2);
        let first = s.snapshot().body().fields().iter().find(|f| f.name() == "TOC").unwrap().range.start;
        s.select(first, first);
        s.renew_list().unwrap();
        assert_eq!(tables(&s), 2);
    }
}

/// The heading gets a name for the table to lead to, which stands right before the picture.
#[test]
fn a_picture_in_a_heading_stays_selected_when_a_table_lists_that() {
    let mut s = open(&book());
    s.insert_contents(&Contents::headings(3), false).unwrap();
    let words = Pos { para: para(&s, "words").id, at: 0 };
    s.select(words, words);
    s.insert_pictures(&[NewPicture::of(png_bytes(6, 8)).unwrap()]).unwrap();
    s.level_paras(false).unwrap();
    assert!(s.picture().is_some());
    s.freshen().unwrap();
    assert!(s.picture().is_some(), "{:?}", s.selection());
}

/// A table with the end of a section in it stays as it is, so that one can write there. Without that it is kept up to
/// date again, and what was put in would go.
#[test]
fn nothing_goes_into_a_table_together_with_the_end_of_its_section() {
    let mut s = open(&(p("before") + &book() + &p("last")));
    s.insert_contents(&Contents::headings(3), false).unwrap();
    let clip = {
        let mut other = open(&p("new"));
        other.select_all();
        other.copy().unwrap()
    };
    let row = Pos { para: para(&s, "Two\t1").id, at: 0 };
    s.select(row, row);
    s.change_pages(Scope::Onward, &[PageChange::Landscape(true)]).unwrap();
    s.change_pages(Scope::Onward, &[PageChange::Landscape(false)]).unwrap();
    s.freshen().unwrap();
    let toc = |s: &Session| s.snapshot().body().fields().into_iter().find(|f| f.name() == "TOC").unwrap();
    let f = toc(&s);
    assert_eq!(s.snapshot().table_stays(&f), Some(Stays::HoldsSection));
    let was = text(&s);
    s.select(Pos { para: s.snapshot().body().paras()[1].id, at: 0 }, f.range.end);
    assert!(matches!(s.paste(&clip), Err(Error::Told)));
    assert!(matches!(s.input("k"), Err(Error::Told)));
    assert_eq!(text(&s), was);
    // Rows can go with it. They come back when the table is written anew.
    s.erase(Motion::Left).unwrap();
    s.freshen().unwrap();
    assert_eq!(text(&s)[..3], ["One\t1", "Detail\t1", "Two\t1"]);
}

#[test]
fn a_section_that_ends_in_a_table_goes_without_the_pages_before_it() {
    let sect = |wide: &str, tall: &str| format!("<w:sectPr><w:pgSz w:w=\"{wide}\" w:h=\"{tall}\"/></w:sectPr>");
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = "<w:r><w:instrText>TOC \\o</w:instrText></w:r>";
    let head = mark("begin") + code + &mark("separate") + "<w:r><w:t>old</w:t></w:r>";
    let table = |ends: &str| format!("<w:p><w:pPr>{ends}</w:pPr>{head}</w:p><w:p>{}</w:p>", mark("end"));
    let wide = |s: &Session, text: &str| {
        let para = s.snapshot().body().paras().iter().find(|p| p.plain() == text).unwrap().id;
        let page = s.layout().page_at(Pos { para, at: 0 }).unwrap().page;
        s.layout().pages[page].size.0 > 700.0
    };
    // The text before it stays on its pages, and so does what follows.
    let last = sect("16838", "11906");
    let mut s = open(&(p("one") + &table(&sect("11906", "16838")) + &p("two") + &last));
    assert!(!wide(&s, "one") && wide(&s, "two"));
    s.go(Motion::Down, false);
    assert_eq!(s.list_here(), Some(Listing::Contents));
    s.remove_list().unwrap();
    assert!(!wide(&s, "one") && wide(&s, "two"));
    // A table that is all of its section takes that with it.
    let mut s = open(&(table(&sect("11906", "16838")) + &p("two") + &last));
    let sections = s.layout().sections.len();
    s.remove_list().unwrap();
    assert_eq!((wide(&s, "two"), s.layout().sections.len()), (true, sections - 1));
}
