//! Chapter numbers: schemes and lists of several levels that go with the heading styles.
mod util;
use util::*;
use write_doc::{Document, lists::ListKind, model::*, package::Package, xml::namespace};
use write_session::{Chapters, Error, Session};

fn h(style: &str, text: &str) -> String {
    styled(style, "", text)
}

fn styled(style: &str, more: &str, text: &str) -> String {
    format!(
        "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{more}</w:pPr><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>"
    )
}

/// One level of a list.
fn lvl(at: usize, format: &str, text: &str, style: &str) -> String {
    let style = if style.is_empty() { String::new() } else { format!("<w:pStyle w:val=\"{style}\"/>") };
    format!(
        "<w:lvl w:ilvl=\"{at}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>{style}\
         <w:lvlText w:val=\"{text}\"/><w:lvlJc w:val=\"left\"/></w:lvl>"
    )
}

/// A paragraph that is in a list by itself.
fn item(num: u32, level: usize, text: &str) -> String {
    let list = format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{num}\"/></w:numPr>");
    format!("<w:p><w:pPr>{list}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// A document in which list 3 has these levels. List 4 counts with it, and begins at 1 for itself. The styles
/// with a level in it get their number from there, after what `styles` makes of their sheet.
fn listed(body: &str, levels: &[String], styles: impl Fn(String) -> String) -> Session {
    let mut file = Package::read(&open(body).draft().save().unwrap()).unwrap();
    let ns = format!("xmlns:w=\"{}\"", namespace("w").unwrap());
    let list = format!(
        "<w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"multilevel\"/>{}</w:abstractNum>\
         <w:num w:numId=\"3\"><w:abstractNumId w:val=\"1\"/></w:num>\
         <w:num w:numId=\"4\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"1\"/>\
         </w:lvlOverride></w:num>",
        levels.concat()
    );
    let mime = "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";
    let xml = format!("<w:numbering {ns}>{list}</w:numbering>").into_bytes();
    match file.rels("word/document.xml").iter().find(|r| r.kind == "numbering").map(|r| r.target.clone()) {
        Some(part) => file.set(&part, xml),
        None => {
            let part = file.add_part("word/numbering", "xml", mime, xml).unwrap();
            file.add_rel("word/document.xml", "numbering", &part, false).unwrap();
        }
    }
    let named = |id: &str, name: &str, more: &str| {
        format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{more}</w:style>")
    };
    let sheet = [
        named("Normal", "Normal", "").replacen(" w:styleId", " w:default=\"1\" w:styleId", 1),
        named("Heading1", "heading 1", "<w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr>"),
        named("Heading2", "heading 2", "<w:pPr><w:outlineLvl w:val=\"1\"/></w:pPr>"),
    ];
    let mut sheet = styles(format!("<w:styles {ns}>{}</w:styles>", sheet.concat()));
    for id in levels.iter().filter_map(|l| l.split("<w:pStyle w:val=\"").nth(1)?.split('"').next()) {
        let from = sheet.find(&format!("w:styleId=\"{id}\"")).unwrap_or_else(|| panic!("no {id}"));
        let at = from + sheet[from..].find("<w:pPr>").unwrap() + 7;
        sheet.insert_str(at, "<w:numPr><w:numId w:val=\"3\"/></w:numPr>");
    }
    file.set("word/styles.xml", sheet.into_bytes());
    Session::of(Document::open(&file.write().unwrap()).unwrap(), fonts())
}

/// Puts more styles at the end of the sheet.
fn more(sheet: String, styles: &str) -> String {
    sheet.replace("</w:styles>", &format!("{styles}</w:styles>"))
}

/// The number and the text of every paragraph.
fn all(s: &Session) -> Vec<(String, String)> {
    let labels = s.layout().formats.labels(s.snapshot().body());
    let text = |p: &Para| (labels.get(&p.id).map_or(String::new(), |l| l.text.clone()), p.plain());
    s.snapshot().body().paras().iter().map(|p| text(p)).collect()
}

fn numbers(s: &Session) -> Vec<String> {
    all(s).into_iter().map(|(n, _)| n).collect()
}

/// A document with headings on three levels.
fn thesis() -> Session {
    let mut s = open(&(h("Heading1", "Start") + &p("Aim") + &p("Words") + &p("Part") + &h("Heading1", "End")));
    for (at, style) in [(1, "heading 2"), (3, "heading 3")] {
        select(&mut s, (at, 0), (at, 0));
        s.use_named(style).unwrap();
    }
    s
}

#[test]
fn a_scheme_numbers_all_headings_in_one_step() {
    let mut s = thesis();
    assert_eq!(s.chapters(), Chapters::None);
    s.set_chapters(Some(0)).unwrap();
    assert_eq!(numbers(&s), ["1", "1.1", "", "1.1.1", "2"]);
    assert_eq!(s.chapters(), Chapters::Scheme(0));
    // Another scheme takes the place of the first.
    s.set_chapters(Some(2)).unwrap();
    assert_eq!(numbers(&s), ["BAB I", "1.1", "", "1.1.1", "BAB II"]);
    assert_eq!(s.chapters(), Chapters::Scheme(2));
    s.set_chapters(None).unwrap();
    assert_eq!(numbers(&s), ["", "", "", "", ""]);
    assert_eq!(s.chapters(), Chapters::None);
    (0..3).for_each(|_| s.undo().unwrap());
    assert_eq!((numbers(&s), s.chapters()), (vec![String::new(); 5], Chapters::None));
    // Headings that come later have their number as well.
    s.set_chapters(Some(0)).unwrap();
    select(&mut s, (2, 0), (2, 0));
    s.use_named("heading 2").unwrap();
    assert_eq!(numbers(&s), ["1", "1.1", "1.2", "1.2.1", "2"]);
}

#[test]
fn numbers_that_headings_had_by_hand_give_way() {
    let own =
        |num: i32| format!("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{num}\"/></w:numPr><w:ind w:left=\"700\"/>");
    let body = [
        styled("Heading1", &own(1), "One"),
        styled("Heading1", &own(0), "Preface"),
        styled("ListParagraph", &own(1), "An item"),
        h("Heading1", "Two"),
    ];
    let mut s = open(&body.concat());
    s.set_chapters(Some(0)).unwrap();
    // A heading that was told to have no number keeps to that, and lists in the text stay.
    assert_eq!(numbers(&s), ["1", "", "1.", "2"]);
    let xml = saved(&s);
    assert!(xml.starts_with("<p><pPr><pStyle val=\"Heading1\"/></pPr>"), "{xml}");
    assert_eq!(xml.matches("<ind left=\"700\"/>").count(), 2);

    // One that gets another list afterwards keeps it when the scheme changes.
    select(&mut s, (3, 0), (3, 0));
    s.set_list(Some(&ListKind::number(3))).unwrap();
    s.set_chapters(Some(1)).unwrap();
    assert_eq!(numbers(&s), ["Chapter 1", "", "1.", "A."]);
    s.set_chapters(None).unwrap();
    assert_eq!(numbers(&s), ["", "", "1.", "A."]);
}

#[test]
fn a_number_that_was_typed_is_not_there_twice() {
    let bookmark = "<w:bookmarkStart w:id=\"1\" w:name=\"_Toc1\"/>";
    let broken = format!(
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr>{bookmark}<w:r><w:t>Bab i</w:t><w:br/><w:t>PENDAHULUAN</w:t></w:r></w:p>"
    );
    let body = [
        broken,
        h("Heading1", "BAB II TINJAUAN"),
        h("Heading1", "BAB III. METODE"),
        h("Heading1", "BAB IVAN"),
        h("Heading1", "BAB VII HASIL"),
        p("BAB I in the text"),
    ];
    let mut s = open(&body.concat());
    s.set_chapters(Some(2)).unwrap();
    let want = [
        ("BAB I", "PENDAHULUAN"),
        ("BAB II", "TINJAUAN"),
        ("BAB III", "METODE"),
        ("BAB IV", "BAB IVAN"),
        ("BAB V", "BAB VII HASIL"),
        ("", "BAB I in the text"),
    ];
    let have = all(&s);
    assert_eq!(have.iter().map(|(n, t)| (&**n, t.trim())).collect::<Vec<_>>(), want);
    // The break and what others point at are still there.
    let xml = saved(&s);
    assert!(xml.contains("<bookmarkStart id=\"1\" name=\"_Toc1\"/><r><br/><t>PENDAHULUAN</t></r>"), "{xml}");
    s.undo().unwrap();
    assert_eq!(all(&s)[1], (String::new(), "BAB II TINJAUAN".into()));
}

#[test]
fn chapter_numbers_can_be_made_ones_own() {
    let mut s = thesis();
    // Without any there is a scheme to begin with.
    let mut own = s.chapter_levels();
    assert_eq!((own.list, own.at, own.levels[0].text.as_str()), (None, 0, "%1"));
    own.levels[0].text = "Part %1:".into();
    own.levels[1].restart = 0;
    s.set_levels(&own).unwrap();
    assert_eq!(numbers(&s), ["Part 1:", "1.1", "", "1.1.1", "Part 2:"]);
    assert_eq!(s.chapters(), Chapters::Own);

    let mut own = s.chapter_levels();
    assert!(own.list.is_some());
    own.levels[0].start = 4;
    s.set_levels(&own).unwrap();
    assert_eq!(numbers(&s), ["Part 4:", "4.1", "", "4.1.1", "Part 5:"]);
}

#[test]
fn a_list_in_the_text_has_levels_of_its_own() {
    let mut s = open(&(p("One") + &p("Two") + &p("Three")));
    select(&mut s, (0, 0), (1, 1));
    let mut own = s.list_levels();
    assert!(own.list.is_none() && own.levels.iter().all(|l| l.style.is_none()));
    own.levels[0].text = "Item %1".into();
    s.set_levels(&own).unwrap();
    assert_eq!(numbers(&s), ["Item 1", "Item 2", ""]);
    assert_eq!(s.chapters(), Chapters::None);

    // With the caret in it, that list changes and nothing else.
    select(&mut s, (1, 0), (1, 0));
    s.format_paras(&[write_doc::ParaChange::Deeper(true)]).unwrap();
    let mut own = s.list_levels();
    assert_eq!((own.at, own.list.is_some()), (1, true));
    own.levels[1].text = "(%2)".into();
    own.levels[1].format = "lowerLetter".into();
    s.set_levels(&own).unwrap();
    assert_eq!(numbers(&s), ["Item 1", "(a)", ""]);

    // A style gives its paragraphs the list. The selection does not need to be asked then.
    let mut s = thesis();
    select(&mut s, (2, 0), (2, 0));
    let mut own = s.list_levels();
    own.levels[0].style = Some("heading 1".into());
    s.set_levels(&own).unwrap();
    assert_eq!(numbers(&s), ["1", "", "", "", "2"]);
}

#[test]
fn bullets_are_no_levels_to_begin_with() {
    let mut s = open(&p("One"));
    s.set_list(Some(&ListKind::bullet(0))).unwrap();
    assert!(s.list_levels().list.is_none());
}

#[test]
fn levels_can_be_tried_on() {
    let s = thesis();
    let before = s.snapshot().clone();
    let mut own = s.chapter_levels();
    own.levels[0].text = "BAB %1".into();
    own.levels[8].style = None;
    own.levels[8].format = "bullet".into();
    own.levels[8].text = "\u{F0B7}".into();
    let want = ["BAB 1", "1.1", "1.1.1", "1.1.1.1", "1.1.1.1.1", "1.1.1.1.1.1"];
    let numbers = s.level_numbers(&own).unwrap();
    assert_eq!((&numbers[..6], &*numbers[8]), (&want.map(String::from)[..], "•"));
    assert!(s.snapshot().same(&before), "the document stays as it is");
}

#[test]
fn headings_can_have_more_than_one_list() {
    let mut s = thesis();
    s.set_chapters(Some(0)).unwrap();
    let mut other = s.list_levels();
    other.list = None;
    other.levels = other.levels.map(|l| write_doc::levels::LevelDraft { style: None, ..l });
    other.levels[0].style = Some("heading 3".into());
    s.set_levels(&other).unwrap();
    assert_eq!(numbers(&s), ["1", "1.1", "", "1", "2"]);
    s.set_chapters(None).unwrap();
    assert_eq!((numbers(&s), s.chapters()), (vec![String::new(); 5], Chapters::None));
    s.undo().unwrap();
    assert_eq!(numbers(&s), ["1", "1.1", "", "1", "2"]);
    s.set_chapters(Some(0)).unwrap();
    assert_eq!(numbers(&s), ["1", "1.1", "", "1.1.1", "2"]);
}

#[test]
fn lists_in_the_text_keep_their_numbers() {
    // Word lets lists in the text share a list with the headings.
    let levels = [lvl(0, "decimal", "%1.", "Heading1"), lvl(1, "decimal", "%1.%2", "Heading2")];
    let levels = [&levels[..], &[lvl(2, "lowerLetter", "%3)", "")]].concat();
    let body = [
        h("Heading1", "One"),
        h("Heading2", "Sub"),
        item(3, 2, "item"),
        item(3, 2, "item"),
        h("Heading1", "Two"),
        item(4, 0, "step"),
        item(4, 0, "step"),
    ];
    let mut s = listed(&body.concat(), &levels, |s| s);
    assert_eq!(numbers(&s), ["1.", "1.1", "a)", "b)", "2.", "1.", "2."]);
    s.set_chapters(Some(2)).unwrap();
    assert_eq!(numbers(&s), ["BAB I", "1.1", "a)", "b)", "BAB II", "1.", "2."]);
    assert_eq!(s.chapters(), Chapters::Scheme(2));
    s.set_chapters(None).unwrap();
    assert_eq!(numbers(&s), ["", "", "a)", "b)", "", "1.", "2."]);
    (0..2).for_each(|_| s.undo().unwrap());
    s.set_chapters(None).unwrap();
    assert_eq!(numbers(&s), ["", "", "a)", "b)", "", "1.", "2."]);
}

const APPENDIX: &str = "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"App\"><w:name w:val=\"Appendix\"/>\
    <w:basedOn w:val=\"Normal\"/><w:pPr><w:ind w:left=\"111\"/></w:pPr></w:style>";

#[test]
fn other_styles_keep_their_level() {
    // One that has nothing to do with the chapters.
    let levels = [lvl(0, "decimal", "%1.", "Heading1"), lvl(6, "upperLetter", "Appendix %7", "App")];
    let body = [h("Heading1", "One"), h("App", "Data"), h("App", "Forms")].concat();
    let mut s = listed(&body, &levels, |s| more(s, APPENDIX));
    let own = |s: &Session| s.snapshot().styles.get("style:App").unwrap().to_string();
    let before = own(&s);
    assert_eq!(numbers(&s), ["1.", "Appendix A", "Appendix B"]);
    s.set_chapters(Some(2)).unwrap();
    assert_eq!(numbers(&s), ["BAB I", "Appendix A", "Appendix B"]);
    s.set_chapters(None).unwrap();
    assert_eq!(numbers(&s), ["", "Appendix A", "Appendix B"]);
    assert_eq!(own(&s), before);

    // And one that tells the number of its chapter: it goes on doing so.
    let levels = [lvl(0, "decimal", "%1.", "Heading1"), lvl(6, "decimal", "Table %1-%7", "App")];
    let body = [h("Heading1", "One"), h("Heading1", "Two"), h("App", "Data"), h("App", "Forms")].concat();
    let mut s = listed(&body, &levels, |s| more(s, APPENDIX));
    s.set_chapters(Some(1)).unwrap();
    assert_eq!(numbers(&s), ["Chapter 1", "Chapter 2", "Table 2-1", "Table 2-2"]);
    assert_eq!(own(&s), before);
}

#[test]
fn the_title_of_the_contents_is_no_chapter() {
    let toc = "<w:style w:type=\"paragraph\" w:styleId=\"TOCHeading\"><w:name w:val=\"TOC Heading\"/>\
        <w:basedOn w:val=\"Heading1\"/><w:pPr><w:outlineLvl w:val=\"9\"/></w:pPr></w:style>";
    let body = h("TOCHeading", "Contents") + &h("Heading1", "One");
    let mut s = listed(&body, &[], |s| more(s, toc));
    s.set_chapters(Some(2)).unwrap();
    assert_eq!(numbers(&s), ["", "BAB I"]);
    // Where it has a number, that was somebody's wish.
    let mut s = listed(&body, &[lvl(0, "decimal", "%1.", "Heading1")], |s| more(s, toc));
    assert_eq!(numbers(&s), ["1.", "2."]);
    s.set_chapters(Some(2)).unwrap();
    assert_eq!(numbers(&s), ["BAB I", "BAB II"]);
}

#[test]
fn a_digit_that_begins_a_title_stays() {
    let titles = |s: &Session| all(s).into_iter().map(|(n, t)| format!("{n}|{t}")).collect::<Vec<_>>();
    let body = ["1 Timothy", "2 Samuel", "4 Kingdoms"].map(|t| h("Heading1", t)).concat();
    let mut s = open(&body);
    s.set_chapters(Some(0)).unwrap();
    assert_eq!(titles(&s), ["1|1 Timothy", "2|2 Samuel", "3|4 Kingdoms"]);
    // When all have theirs, it was the number.
    let body = [("Heading1", "1 Aim"), ("Heading2", "1.1 Why"), ("Heading1", "2 Method"), ("Heading1", "3. End")];
    let mut s = open(&body.map(|(l, t)| h(l, t)).concat());
    s.set_chapters(Some(0)).unwrap();
    assert_eq!(titles(&s), ["1|Aim", "1.1|Why", "2|Method", "3|End"]);
    // One alone does not tell.
    let mut s = open(&h("Heading1", "1 Timothy"));
    s.set_chapters(Some(0)).unwrap();
    assert_eq!(titles(&s), ["1|1 Timothy"]);
    let mut s = open(&h("Heading1", "1. Aim"));
    s.set_chapters(Some(0)).unwrap();
    assert_eq!(titles(&s), ["1|Aim"]);
}

#[test]
fn a_scheme_is_known_whatever_the_case_of_the_names() {
    let body = h("Heading1", "One") + &h("Heading2", "Sub");
    let mut s = listed(&body, &[], |s| s.replace("w:val=\"heading ", "w:val=\"Heading "));
    s.set_chapters(Some(1)).unwrap();
    assert_eq!((numbers(&s), s.chapters()), (vec!["Chapter 1".into(), "1.1".into()], Chapters::Scheme(1)));
    s.set_chapters(Some(2)).unwrap();
    assert_eq!((numbers(&s), s.chapters()), (vec!["BAB I".into(), "1.1".into()], Chapters::Scheme(2)));
}

#[test]
fn a_number_has_room_for_31_letters() {
    let mut s = thesis();
    s.set_chapters(Some(0)).unwrap();
    let before = s.snapshot().clone();
    let mut own = s.chapter_levels();
    own.levels[1].text = "A chapter with a very long name %2".into();
    assert!(matches!(s.set_levels(&own), Err(Error::LongNumber(2))));
    own.levels[1].text = "%1".repeat(10);
    assert!(matches!(s.set_levels(&own), Err(Error::LongNumber(2))));
    assert!(s.snapshot().same(&before));
    own.levels[1].text = "A chapter with a very long na %2".into();
    s.set_levels(&own).unwrap();
}

#[test]
fn the_dialog_is_about_the_list_of_the_heading_with_the_caret() {
    let mut s = thesis();
    s.set_chapters(Some(0)).unwrap();
    let mut other = s.list_levels();
    other.list = None;
    other.levels = other.levels.map(|l| write_doc::levels::LevelDraft { style: None, ..l });
    other.levels[0].style = Some("heading 3".into());
    s.set_levels(&other).unwrap();
    select(&mut s, (0, 0), (0, 0));
    let first = s.chapter_levels();
    assert_eq!(first.levels[0].style.as_deref(), Some("heading 1"));
    select(&mut s, (3, 0), (3, 0));
    let second = s.chapter_levels();
    assert_eq!((second.levels[0].style.as_deref(), second.at), (Some("heading 3"), 0));
    assert_ne!(first.list, second.list);
}

#[test]
fn a_heading_loses_a_list_that_its_style_took_over() {
    let mut s = open(&h("Heading1", "One"));
    s.set_list(Some(&ListKind::bullet(0))).unwrap();
    s.match_named("heading 1").unwrap();
    assert_ne!(s.chapters(), Chapters::None);
    s.set_chapters(None).unwrap();
    assert_eq!((numbers(&s), s.chapters()), (vec![String::new()], Chapters::None));
}
