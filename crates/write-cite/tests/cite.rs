//! What is written for the sources of a document, in styles that many use.
use serde_json::{Value, json};
use write_cite::{Citation, Cite, Item, Run, Shelf, Works};

/// Papers and a book that exist, in the form that Zotero keeps them in.
fn sources() -> Vec<Item> {
    let person = |family: &str, given: &str| json!({ "family": family, "given": given });
    let year = |y: u32| json!({ "date-parts": [[y]] });
    let all: [Value; 4] = [
        json!({
            "id": "mountain", "type": "article-journal", "author": [person("Easterly", "William"), person("Kraay", "Aart")],
            "title": "Small states, small problems? Income, growth, and volatility in small states",
            "container-title": "World Development", "volume": "28", "issue": "11", "page": "2013-2027",
            "issued": year(2000), "DOI": "10.1016/S0305-750X(00)00068-1",
        }),
        json!({
            "id": "knuth84", "type": "article-journal", "author": [person("Knuth", "Donald E.")],
            "title": "Literate programming", "container-title": "The Computer Journal", "volume": "27", "issue": "2",
            "page": "97-111", "issued": year(1984),
        }),
        json!({
            "id": "texbook", "type": "book", "author": [person("Knuth", "Donald E.")], "title": "The TeXbook",
            "publisher": "Addison-Wesley", "issued": year(1984),
        }),
        json!({
            "id": "seven", "type": "article-journal", "title": "Array programming with NumPy",
            "author": [person("Harris", "Charles R."), person("Millman", "K. Jarrod"), person("van der Walt", "Stéfan J.")],
            "container-title": "Nature", "volume": "585", "page": "357-362", "issued": year(2020),
        }),
    ];
    all.iter().map(|v| Item::read(v).unwrap()).collect()
}

fn plain(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

/// The citations of a document and its list. Each citation has sources, such as `knuth84:12` with a page.
fn written(style: &str, language: &str, citations: &[&str]) -> (Vec<String>, Vec<String>) {
    let shelf = Shelf::get();
    let style = shelf.style(style).unwrap();
    let locale = shelf.locale(&style, language);
    let sources = sources();
    let works = Works::new(&style, &locale, &sources);
    let cite = |s: &str| {
        let (id, page) = s.split_once(':').unwrap_or((s, ""));
        Cite { locator: Some(page.to_string()).filter(|p| !p.is_empty()), ..Cite::of(id) }
    };
    let notes = style.about().way == write_cite::Way::Note;
    let all = citations.iter().enumerate().map(|(n, c)| Citation {
        cites: c.split(' ').map(cite).collect(),
        note: if notes { n as u32 + 1 } else { 0 },
        unsorted: false,
    });
    let all: Vec<Citation> = all.collect();
    let list = works.list(&all, &[]);
    let said = (0..all.len()).map(|n| plain(&list.citation(n))).collect();
    (said, list.entries(&[]).iter().map(|e| plain(&e.runs)).collect())
}

#[test]
fn apa_names_authors_and_years() {
    let (said, list) = written("apa", "en-US", &["mountain", "seven", "mountain:2015-2020"]);
    assert_eq!(said, ["(Easterly & Kraay, 2000)", "(Harris et al., 2020)", "(Easterly & Kraay, 2000, pp. 2015–2020)",]);
    assert_eq!(
        list,
        [
            "Easterly, W., & Kraay, A. (2000). Small states, small problems? Income, growth, and volatility in small \
         states. World Development, 28(11), 2013–2027. https://doi.org/10.1016/S0305-750X(00)00068-1",
            "Harris, C. R., Millman, K. J., & van der Walt, S. J. (2020). Array programming with NumPy. Nature, 585, \
         357–362.",
        ]
    );
}

#[test]
fn the_words_are_in_the_language_of_the_document() {
    let (said, _) = written("apa", "id-ID", &["mountain:2015-2020", "seven"]);
    assert_eq!(said, ["(Easterly & Kraay, 2000, hlm. 2015–2020)", "(Harris dkk., 2020)"]);
}

#[test]
fn two_works_of_one_year_get_letters() {
    // In the order of the list: "Literate programming" is before "The TeXbook".
    let (said, list) = written("apa", "en-US", &["texbook", "knuth84", "knuth84 texbook"]);
    assert_eq!(said, ["(Knuth, 1984b)", "(Knuth, 1984a)", "(Knuth, 1984a, 1984b)"]);
    assert!(list[0].starts_with("Knuth, D. E. (1984a). Literate programming."), "{list:?}");
}

#[test]
fn ieee_counts_the_sources_as_they_come() {
    let (said, list) = written("ieee", "en-US", &["seven", "mountain:2015", "seven mountain knuth84"]);
    assert_eq!(said, ["[1]", "[2, p. 2015]", "[1], [2], [3]"]);
    let first = &list[0];
    assert!(
        first.starts_with("[1]") && first.contains("C. R. Harris, K. J. Millman, and S. J. van der Walt"),
        "{first}"
    );
}

#[test]
fn notes_say_less_when_a_source_comes_again() {
    let (said, _) =
        written("chicago-notes-bibliography", "en-US", &["texbook:12", "texbook:13", "seven", "texbook:20"]);
    assert_eq!(
        said,
        [
            "Donald E. Knuth, The TeXbook (Addison-Wesley, 1984), 12.",
            "Knuth, The TeXbook, 13.",
            "Charles R. Harris et al., “Array Programming with NumPy,” Nature 585 (2020): 357–62.",
            "Knuth, The TeXbook, 20.",
        ]
    );
}

#[test]
fn a_source_that_no_one_has_does_not_stop_the_others() {
    let shelf = Shelf::get();
    let style = shelf.style("apa").unwrap();
    let locale = shelf.locale(&style, "en-US");
    let sources = sources();
    let works = Works::new(&style, &locale, &sources);
    let both = Citation { cites: vec![Cite::of("gone"), Cite::of("seven")], ..Citation::default() };
    let list = works.list(&[both], &[]);
    assert_eq!(plain(&list.citation(0)), "(Harris et al., 2020)");
}

#[test]
fn a_list_has_sources_that_are_not_cited_and_can_leave_some_out() {
    let shelf = Shelf::get();
    let style = shelf.style("apa").unwrap();
    let locale = shelf.locale(&style, "en-US");
    let sources = sources();
    let works = Works::new(&style, &locale, &sources);
    let one = Citation { cites: vec![Cite::of("seven")], ..Citation::default() };
    let list = works.list(&[one], &["texbook".into()]);
    let ids = |without: &[&str]| -> Vec<String> {
        let without: Vec<String> = without.iter().map(|s| s.to_string()).collect();
        list.entries(&without).into_iter().map(|e| e.id).collect()
    };
    assert_eq!(ids(&[]), ["seven", "texbook"]);
    assert_eq!(ids(&["seven"]), ["texbook"]);
}

#[test]
fn numbers_out_of_all_measure_do_no_harm() {
    let far = |id: &str, year: i64| {
        let title = format!("Of {id}");
        Item::read(&json!({ "id": id, "type": "book", "title": title, "issued": { "date-parts": [[year]] } })).unwrap()
    };
    let items = [far("late", i64::from(i32::MAX)), far("early", i64::from(i32::MIN)), far("now", 2020)];
    let xml = "<style xmlns=\"http://purl.org/net/xbiblio/csl\" class=\"in-text\" version=\"1.0\"><info><title>T</title>\
               <id>http://example.org/t</id></info><macro name=\"when\"><date variable=\"issued\" form=\"numeric\"/></macro>\
               <citation><layout><text macro=\"when\"/></layout></citation>\
               <bibliography entry-spacing=\"4000000000\" line-spacing=\"-7\"><sort><key macro=\"when\"/></sort>\
               <layout><text variable=\"title\"/></layout></bibliography></style>";
    let style = write_cite::Style::read(xml).unwrap();
    let locale = Shelf::get().locale(&style, "en-US");
    let works = Works::new(&style, &locale, &items);
    let all: Vec<String> = items.iter().map(|i| i.id().to_string()).collect();
    let list = works.list(&[], &all);
    let shape = list.shape();
    assert_eq!((shape.gap, shape.line), (10, 1));
    let said: Vec<_> = list.entries(&[]).iter().map(|e| plain(&e.runs)).collect();
    assert_eq!(said, ["Of early", "Of now", "Of late"]);
}

#[test]
fn marks_in_a_title_can_be_as_deep_as_they_like() {
    let title = format!("{}deep{}", "<i>".repeat(20_000), "</i>".repeat(20_000));
    let item = Item::read(&json!({ "id": "a", "type": "book", "title": title })).unwrap();
    let style = Shelf::get().style("apa").unwrap();
    let locale = Shelf::get().locale(&style, "en-US");
    let items = [item];
    let works = Works::new(&style, &locale, &items);
    let list = works.list(&[], &["a".to_string()]);
    assert_eq!(plain(&list.entries(&[])[0].runs), "deep. (n.d.).");
}
