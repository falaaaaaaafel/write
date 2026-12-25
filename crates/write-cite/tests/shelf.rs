//! The styles and languages that come with the program.
use write_cite::{Fault, Shelf, Way};

#[test]
fn a_style_is_found_by_the_name_that_a_document_has_for_it() {
    let s = Shelf::get();
    let apa = s.find("http://www.zotero.org/styles/apa").unwrap();
    assert_eq!((apa.name, apa.way, apa.parent), ("apa", Way::AuthorDate, None));
    assert_eq!(apa.id(), "http://www.zotero.org/styles/apa");
    assert_eq!(s.find("https://www.zotero.org/styles/ieee/").map(|k| k.way), Some(Way::Number));
    assert_eq!(s.find("chicago-notes-bibliography").map(|k| k.way), Some(Way::Note));
    assert!(s.find("http://example.org/my-own-style").is_none());
}

#[test]
fn a_style_that_was_renamed_is_still_found() {
    let s = Shelf::get();
    assert_eq!(s.find("http://www.zotero.org/styles/advances-physiology-education").unwrap().name, {
        "advances-in-physiology-education"
    });
}

#[test]
fn the_style_of_a_journal_is_read_from_the_one_that_it_is_the_same_as() {
    let s = Shelf::get();
    let journal = s.styles.iter().find(|k| k.parent == Some("apa")).unwrap();
    assert_eq!(s.style(journal.name).unwrap().about().title, s.style("apa").unwrap().about().title);
}

#[test]
fn every_style_can_be_read() {
    let s = Shelf::get();
    assert!(s.styles.len() > 10_000, "{}", s.styles.len());
    for k in &s.styles {
        let own = k.parent.map_or(Some(k), |p| s.find(p));
        assert!(own.is_some_and(|o| o.parent.is_none()), "{} has no style to be read from", k.name);
        assert!(!k.title.is_empty(), "{} has no title", k.name);
    }
    // One of each block at least; reading all of them takes long.
    for k in s.styles.iter().filter(|k| k.parent.is_none()).step_by(97) {
        assert!(s.style(k.name).is_some(), "{} cannot be read", k.name);
    }
}

#[test]
fn the_makers_of_a_style_stay_in_it() {
    // The licence of the styles asks for it.
    let about = Shelf::get().style("apa").unwrap().about();
    assert!(about.makers.contains(&"Brenton M. Wiernik".to_string()), "{:?}", about.makers);
}

#[test]
fn there_are_words_for_indonesian_and_english() {
    let all = Shelf::get().languages();
    assert!(all.contains(&"id-ID") && all.contains(&"en-US") && all.contains(&"en-GB"), "{all:?}");
}

#[test]
fn a_style_of_ones_own_can_be_one_from_the_shelf_under_another_name() {
    let s = Shelf::get();
    let own = |parent: &str| {
        format!(
            r#"<style xmlns="http://purl.org/net/xbiblio/csl" version="1.0" default-locale="id-ID"><info>
            <title>Jurnal Kami</title><id>http://example.org/jurnal</id>
            <link href="http://www.zotero.org/styles/{parent}" rel="independent-parent"/></info></style>"#
        )
    };
    let (about, style) = s.read_own(&own("apa")).unwrap();
    assert_eq!(about.title, "Jurnal Kami");
    assert_eq!(style.about().language.as_deref(), Some("id-ID"));
    assert_eq!(s.read_own(&own("nowhere")).unwrap_err(), {
        Fault::NeedsParent("http://www.zotero.org/styles/nowhere".into())
    });
    assert_eq!(s.read_own("<note/>").unwrap_err(), Fault::NotStyle);
    assert!(matches!(s.read_own("not a style").unwrap_err(), Fault::NotXml(_)));
}
