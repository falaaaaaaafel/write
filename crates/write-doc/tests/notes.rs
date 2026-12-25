//! Footnotes and endnotes: how they are numbered and where they go.
mod util;
use util::*;
use write_doc::{Document, NoteKind, NotePlace, NoteRef, Restart};

fn refer(kind: &str, id: i32, more: &str) -> String {
    format!("<w:r><w:{kind}Reference{more} w:id=\"{id}\"/></w:r>")
}

fn foot(id: i32) -> String {
    p(&(t("see") + &refer("footnote", id, "")))
}

/// Ends a section, with what it says about its notes.
fn section(start: &str, notes: &str) -> String {
    p(&format!("<w:pPr><w:sectPr>{notes}<w:type w:val=\"{start}\"/></w:sectPr></w:pPr>"))
}

fn rule(kind: &str, what: &str, value: &str) -> String {
    format!("<w:{kind}Pr><w:{what} w:val=\"{value}\"/></w:{kind}Pr>")
}

/// The numbers of the footnotes from the first one on, with the page of each.
fn numbers(d: &Document, pages: &[usize]) -> String {
    let notes = d.snapshot().notes();
    let page = |n: &NoteRef| pages.get(n.id.parse::<usize>().unwrap() - 1).copied();
    let all = notes.numbers(&page);
    let one = |id: usize| all.get(&NoteRef { kind: NoteKind::Foot, id: id.to_string() }).cloned();
    (1..=pages.len()).map(|n| one(n).unwrap_or_else(|| "-".into())).collect::<Vec<_>>().join(" ")
}

/// FN-12, as Word numbered them in word-stops-note-numbers and word-stops-notes.
#[test]
fn a_section_counts_from_its_own_start_or_goes_on_from_the_whole_text() {
    let each = rule("footnote", "numRestart", "eachSect");
    let body = [
        foot(1) + &foot(2) + &section("nextPage", ""),
        foot(3) + &foot(4) + &section("nextPage", &each),
        // One that does not begin anew counts those before it too, also those that had their own numbers.
        foot(5) + &foot(6) + &section("nextPage", ""),
        foot(7) + &section("nextPage", &rule("footnote", "numStart", "5")),
        foot(8) + &section("nextPage", &rule("footnote", "numFmt", "upperRoman")),
    ];
    let d = open(&body.concat());
    assert_eq!(numbers(&d, &[0; 8]), "1 2 1 2 5 6 11 VIII");
}

#[test]
fn pages_count_anew_and_sections_on_one_page_go_on() {
    let each = rule("footnote", "numRestart", "eachPage");
    let body = [
        foot(1) + &foot(2) + &section("nextPage", ""),
        // On the page of the section before, which counts otherwise.
        foot(3) + &foot(4) + &section("continuous", &each),
        // Two more on the next page, and the section after it begins on that page too.
        foot(5) + &foot(6) + &section("nextPage", &each),
        foot(7) + &foot(8) + &section("continuous", &each),
        foot(9) + &section("nextPage", ""),
    ];
    let d = open(&body.concat());
    assert!(d.snapshot().notes().by_page());
    assert_eq!(numbers(&d, &[0, 0, 0, 0, 1, 1, 1, 2, 3]), "1 2 1 2 1 2 3 1 9");
}

#[test]
fn a_mark_of_ones_own_takes_no_number() {
    let own = p(&(t("own") + &refer("footnote", 2, " w:customMarkFollows=\"1\"") + &t("*")));
    let d = open(&(foot(1) + &own + &foot(3)));
    assert_eq!(numbers(&d, &[0; 3]), "1 - 2");
    assert!(!d.snapshot().notes().by_page());
}

/// FN-12, as in the cases case74 and case75.
#[test]
fn only_the_section_tells_the_format() {
    let told = rule("endnote", "numFmt", "lowerLetter");
    let body = p(&refer("endnote", 1, "")) + &p(&refer("endnote", 2, ""));
    let end = |d: &Document, id: &str| {
        d.snapshot().notes().numbers(&|_| None)[&NoteRef { kind: NoteKind::End, id: id.into() }].clone()
    };
    let mut files = files(&body);
    let settings = String::from_utf8(files.get("word/settings.xml").unwrap().to_vec()).unwrap();
    files.set("word/settings.xml", settings.replace("</w:settings>", &format!("{told}</w:settings>")).into_bytes());
    let d = read(files);
    assert_eq!((end(&d, "1"), end(&d, "2")), ("i".into(), "ii".into()));
    let d = open(&(body + &format!("<w:sectPr>{told}</w:sectPr>")));
    assert_eq!((end(&d, "1"), end(&d, "2")), ("a".into(), "b".into()));
}

#[test]
fn footnotes_go_where_the_section_says_and_endnotes_where_the_settings_say() {
    let beneath = rule("footnote", "pos", "beneathText") + &rule("endnote", "pos", "sectEnd");
    let columns =
        "<w15:footnoteColumns xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\" w:val=\"3\"/>";
    let body = foot(1) + &section("nextPage", &beneath) + &foot(2) + &format!("<w:sectPr>{columns}</w:sectPr>");
    let mut files = files(&body);
    let place = |files: &write_doc::package::Package| {
        let d = Document::open(&files.write().unwrap()).unwrap();
        let notes = d.snapshot().notes();
        let foot = |n| notes.options(n, NoteKind::Foot).place;
        ((foot(0), foot(1)), notes.options(1, NoteKind::Foot).columns, notes.options(0, NoteKind::End).place)
    };
    let foot = (NotePlace::BelowText, NotePlace::PageBottom);
    assert_eq!(place(&files), (foot, Some(3), NotePlace::DocumentEnd));
    let settings = String::from_utf8(files.get("word/settings.xml").unwrap().to_vec()).unwrap();
    let more = rule("footnote", "pos", "beneathText") + &rule("endnote", "pos", "sectEnd");
    files.set("word/settings.xml", settings.replace("</w:settings>", &format!("{more}</w:settings>")).into_bytes());
    assert_eq!(place(&files), (foot, Some(3), NotePlace::SectionEnd));
    let d = Document::open(&files.write().unwrap()).unwrap();
    assert_eq!(d.snapshot().notes().options(0, NoteKind::Foot).restart, Restart::Never);
}

#[test]
fn a_start_that_no_text_can_reach_is_no_trouble() {
    let far = rule("footnote", "numStart", "2147483647");
    let d = open(&(foot(1) + &foot(2) + &section("nextPage", &far)));
    assert_eq!(numbers(&d, &[0; 2]), "2147483647 2147483647");
}
