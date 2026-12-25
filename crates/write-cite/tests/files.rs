//! Sources from files of other programs.
use serde_json::{Map, Value, json};
use write_cite::{Citation, Cite, FromFile, Item, Shelf, Works, doi_in, read_file};

fn one(text: &str) -> Value {
    one_of(text.as_bytes())
}

fn one_of(text: &[u8]) -> Value {
    let FromFile { mut sources, bad, partly } = read_file(text);
    assert_eq!((sources.len(), bad.len(), partly.len()), (1, 0, 0), "{}", String::from_utf8_lossy(text));
    Value::Object(sources.remove(0))
}

/// Only these fields of a source.
fn only(v: &Value, fields: &[&str]) -> Value {
    let all = v.as_object().expect("a source has fields");
    Value::Object(fields.iter().filter_map(|f| Some((f.to_string(), all.get(*f)?.clone()))).collect::<Map<_, _>>())
}

fn entry(source: &Value, style: &str) -> String {
    let style = Shelf::get().style(style).expect("it is on the shelf");
    let locale = Shelf::get().locale(&style, "en-US");
    let items = [Item::read(source).expect("it is a source")];
    let id = items[0].id().to_string();
    let works = Works::new(&style, &locale, &items);
    let list = works.list(&[Citation { cites: vec![Cite::of(&id)], ..Default::default() }], &[]);
    list.entries(&[])[0].runs.iter().map(|r| r.text.as_str()).collect()
}

#[test]
fn an_article_in_bibtex() {
    let v = one(r#"
        This is what a journal hands out.
        @Article{Khan_2019,
            author  = {Khan, Shabbir and M{\"u}ller, J{\"o}rg and van der Berg, Ludo and others},
            title   = "{Genome} editing of {CO$_2$} uptake: The {\it Arabidopsis} case",
            journal = {Plant Biology},
            year = 2019, month = mar, volume = {12}, number = {3--4}, pages = {101--119},
            doi = {https://doi.org/10.1000/ab.c(12)34},
            issn = "1234-5678",
        }"#);
    let want = json!({
        "type": "article-journal", "id": "Khan_2019", "citation-key": "Khan_2019",
        "author": [
            { "family": "Khan", "given": "Shabbir" },
            { "family": "Müller", "given": "Jörg" },
            { "family": "Berg", "given": "Ludo", "non-dropping-particle": "van der" },
            { "literal": "others" },
        ],
        "container-title": "Plant Biology", "volume": "12", "page": "101-119",
        "issued": { "date-parts": [[2019, 3]] }, "DOI": "10.1000/ab.c(12)34", "ISSN": "1234-5678",
    });
    let fields: Vec<&str> = want.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(only(&v, &fields), want);
    let title = v["title"].as_str().unwrap();
    assert!(title.starts_with("<span class=\"nocase\">Genome</span> editing of"), "{title}");
    assert!(title.contains("<sub>2</sub>") && title.contains("Arabidopsis") && !title.contains('\\'), "{title}");
}

#[test]
fn tex_does_not_stay_in_the_text() {
    let v =
        one(r"@article{t, author={Knuth, D.~E. and {\'E}t{\'e}, {\O}yvind and J.\ Doe}, year={1984}, journal={A \& B},
        title={{\it Oryza sativa} in \emph{the {US}}: {\'E}tude {\relax of} $\alpha$ 5\% more~rice}}");
    assert_eq!(
        v["author"],
        json!([{ "family": "Knuth", "given": "D. E." }, { "family": "Été", "given": "Øyvind" },
        { "family": "Doe", "given": "J." }])
    );
    assert_eq!(v["title"], "<i>Oryza sativa</i> in <i>the US</i>: Étude of α 5% more rice");
    assert_eq!(v["container-title"], "A & B");
}

#[test]
fn a_body_is_no_person() {
    let v = one("@techreport{who, author = {{World Health Organization} and Smith, Jane and ann lee}, title={Air}, \
                 institution={WHO}, year={2020}, number={7}}");
    assert_eq!(
        v["author"],
        json!([{ "literal": "World Health Organization" }, { "family": "Smith", "given": "Jane" }, { "family": "lee", "given": "ann" }])
    );
    assert_eq!((&v["publisher"], &v["number"], &v["type"]), (&json!("WHO"), &json!("7"), &json!("report")));
}

#[test]
fn chapters_theses_and_preprints() {
    let v = one("@incollection{a, author={Ann Lee}, editor={Bo Ek and Cy Oh}, title={Part}, booktitle={Whole}, \
                 series={Notes}, number={9}, edition={2nd}, publisher={Acme}, address={Oslo}, year={1999}}");
    let want = json!({ "type": "chapter", "container-title": "Whole", "collection-title": "Notes",
        "collection-number": "9", "edition": "2", "publisher": "Acme", "publisher-place": "Oslo",
        "editor": [{ "family": "Ek", "given": "Bo" }, { "family": "Oh", "given": "Cy" }] });
    let fields: Vec<&str> = want.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(only(&v, &fields), want);

    let v = one("@phdthesis{b, author={Ann Lee}, title={Work}, school={Universitas Gadjah Mada}, year={2011}}");
    assert_eq!(
        only(&v, &["type", "genre", "publisher"]),
        json!({ "type": "thesis", "genre": "PhD thesis", "publisher": "Universitas Gadjah Mada" })
    );

    let v = one("@misc{c, title={Nets}, author={Ann Lee}, year={2017}, eprint={1706.03762}, archivePrefix={arXiv}, \
                 primaryClass={cs.CL}}");
    assert_eq!(
        only(&v, &["type", "publisher", "number", "URL"]),
        json!({ "type": "article", "publisher": "arXiv",
        "number": "arXiv:1706.03762", "URL": "https://arxiv.org/abs/1706.03762" })
    );

    let v = one("@online{d, title={Site}, subtitle={About it}, date={2020-05-04}, url={https://a.org/x_y?z=1}, \
                 urldate={2021-01-02}, langid={bahasa}}");
    assert_eq!(
        only(&v, &["type", "title", "issued", "accessed", "URL", "language"]),
        json!({
        "type": "webpage", "title": "Site: About it", "issued": { "date-parts": [[2020, 5, 4]] },
        "accessed": { "date-parts": [[2021, 1, 2]] }, "URL": "https://a.org/x_y?z=1", "language": "id-ID" })
    );
}

#[test]
fn one_bad_entry_leaves_the_others() {
    let got = read_file(
        br#"@string{pb = "Plant Biology"}
@comment{ @book{no, title={Not one}} }
@article{good, title={One}, journal=pb, year=2001}
@article{bad, title={Two, year=2002
@book{good, title={The same name}, year=2003}
@book(round, title={In round brackets}, year=2004)
@book{last, title={Mail me@home.org}, year={n.d.}}"#,
    );
    let names: Vec<&str> = got.sources.iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(names, ["good", "good", "round", "last"]);
    assert_eq!(got.sources[0]["container-title"], "Plant Biology");
    assert_eq!(got.sources[3]["issued"], json!({ "literal": "n.d." }));
    assert_eq!(got.sources[1]["title"], "The same name");
    assert_eq!(got.bad, ["bad"]);
}

#[test]
fn a_mistake_in_a_field_costs_only_that_field() {
    let got = read_file(
        b"@article{comma, title={No comma} journal = \"Q {one}\"\n year=2001}\n\
          @article{month, title={An unknown word}, month = Sept, year=2002}\n@article{none}",
    );
    let of = |n: usize, f: &str| got.sources[n].get(f).cloned().unwrap_or_default();
    assert_eq!((of(0, "title"), of(0, "container-title")), (json!("No comma"), json!("Q one")));
    assert_eq!(of(0, "issued"), json!({ "date-parts": [[2001]] }));
    assert_eq!((of(1, "title"), of(1, "issued")), (json!("An unknown word"), json!({ "date-parts": [[2002]] })));
    assert_eq!((got.bad, got.partly), (vec!["none".to_string()], vec!["month".to_string()]));
}

#[test]
fn a_part_takes_over_from_the_whole() {
    let got = read_file(
        b"@inproceedings{part, author={Ann Lee}, title={Part}, pages={3--4}, crossref={whole}}\n\
          @proceedings{whole, title={All of It}, editor={Bo Ek}, year=2001, month=5, publisher={Acme}, doi={10.1000/9},\n\
            crossref={part}}\n@book{self, title={Alone}, crossref={self}}\n@xdata{x, publisher={Acme}}\n\
          @book{x1, title={Uses it}, xdata={x, nowhere}}",
    );
    assert_eq!(
        Value::Object(got.sources[0].clone()),
        json!({ "type": "paper-conference", "id": "part",
        "citation-key": "part", "author": [{ "family": "Lee", "given": "Ann" }],
        "editor": [{ "family": "Ek", "given": "Bo" }], "title": "Part", "container-title": "All of It",
        "page": "3-4", "publisher": "Acme", "issued": { "date-parts": [[2001, 5]] } })
    );
    assert_eq!(got.sources[1]["title"], "All of It");
    assert_eq!((got.sources.len(), &got.sources[3]["publisher"]), (4, &json!("Acme")));
}

#[test]
fn braces_without_end_are_a_mistake() {
    let deep = format!("@book{{a, title={{{}T{}}}}}", "\\emph{".repeat(5000), "}".repeat(5000));
    assert_eq!(read_file(deep.as_bytes()).bad, ["a"]);
}

#[test]
fn dates_in_bibtex() {
    for (said, want) in [
        ("year=2019, month=3", json!([[2019, 3]])),
        ("year={2019}, month=jun, day=7", json!([[2019, 6, 7]])),
        ("year={2019}, month={10~} # jan", json!([[2019, 1, 10]])),
        ("year={2019}, month={June}", json!([[2019, 6]])),
        ("year={2019}, month={sept.}", json!([[2019, 9]])),
        ("year={2019}, month={00}", json!([[2019]])),
        ("year={2019}, month={Michaelmas}", json!([[2019]])),
        ("date={2019-02-03/2020-04}", json!([[2019, 2, 3], [2020, 4]])),
        ("date={2019/}", json!([[2019]])),
        ("date={2019-00-00}", json!([[2019]])),
    ] {
        let v = one(&format!("@book{{a, title={{T}}, {said}}}"));
        assert_eq!(v["issued"]["date-parts"], want, "{said}");
    }
}

#[test]
fn names_with_all_their_parts() {
    let v = one("@book{a, title={T}, year=2001, author={family=Berg, given=Ludo, prefix=van der, useprefix=true and \
                 Beethoven, Jr, Ludwig}}");
    assert_eq!(
        v["author"],
        json!([{ "family": "Berg", "given": "Ludo", "non-dropping-particle": "van der" },
        { "family": "Beethoven", "given": "Ludwig", "suffix": "Jr" }])
    );
}

#[test]
fn ris_of_a_library() {
    let v = one("\u{feff}TY  - JOUR\r\nAU  - Sari, Dewi A.\r\nAU  - King, M. L., Jr.\r\n\
        TI  - Rice in the\r\n      wet season\r\nT2  - Field Studies\r\nJ2  - Field Stud.\r\nPY  - 2018\r\n\
        DA  - 2018/07/09/\r\nVL  - 4\r\nIS  - 2\r\nSP  - 11\r\nEP  - 19\r\nDO  - doi:10.5555/12345678.\r\n\
        SN  - 0028-0836\r\nLA  - en\r\nER  - \r\n");
    assert_eq!(
        v,
        json!({ "type": "article-journal",
        "author": [{ "family": "Sari", "given": "Dewi A." }, { "family": "King", "given": "M. L.", "suffix": "Jr." }],
        "title": "Rice in the wet season", "container-title": "Field Studies", "container-title-short": "Field Stud.",
        "issued": { "date-parts": [[2018, 7, 9]] }, "volume": "4", "issue": "2", "page": "11-19",
        "ISSN": "0028-0836", "DOI": "10.5555/12345678", "language": "en" })
    );
}

#[test]
fn ris_with_one_space_and_both_tags_for_authors() {
    let v = one(
        "TY - JOUR\nA1 - Lee, Ann\nAU - Ek, Bo\nTI - Non-linear\nJF - Field Studies\nJO - Field Stud.\nPY - 2001\nER -",
    );
    assert_eq!(
        v,
        json!({ "type": "article-journal",
        "author": [{ "family": "Lee", "given": "Ann" }, { "family": "Ek", "given": "Bo" }], "title": "Non-linear",
        "container-title": "Field Studies", "container-title-short": "Field Stud.",
        "issued": { "date-parts": [[2001]] } })
    );
}

#[test]
fn ris_of_books_and_bodies() {
    let got = read_file(
        b"TY  - BOOK\nAU  - Lee, Ann\nT1  - Soil\nT2  - Farm Books\nA2  - Ek, Bo\nPB  - Acme\nCY  - Oslo\nET  - 3\n\
          SP  - 210\nSN  - 978-3-16-148410-0\nPY  - 2001///\nER  -\nTY  - CHAP\nAU  - UNESCO\nTI  - Water\n\
          T2  - All of it\nA2  - Ek, Bo\nY1  - 2002/05//\nSP  - 5-9\nER  - \n",
    );
    assert_eq!(
        Value::Object(got.sources[0].clone()),
        json!({ "type": "book",
        "author": [{ "family": "Lee", "given": "Ann" }], "collection-editor": [{ "family": "Ek", "given": "Bo" }],
        "title": "Soil", "collection-title": "Farm Books", "issued": { "date-parts": [[2001]] },
        "number-of-pages": "210", "publisher": "Acme", "publisher-place": "Oslo", "edition": "3",
        "ISBN": "978-3-16-148410-0" })
    );
    assert_eq!(
        Value::Object(got.sources[1].clone()),
        json!({ "type": "chapter",
        "author": [{ "literal": "UNESCO" }], "editor": [{ "family": "Ek", "given": "Bo" }], "title": "Water",
        "container-title": "All of it", "issued": { "date-parts": [[2002, 5]] }, "page": "5-9" })
    );
}

/// Such as doi.org answers, with everything that is no part of a source.
#[test]
fn what_a_service_sends_becomes_a_source() {
    let v = one(r#"{"indexed":{"date-parts":[[2024,1,1]]},"reference-count":3,"publisher":"Acme","issue":"2",
        "DOI":"10.5555/1","type":"article-journal","created":{},"page":"1-3","source":"Crossref","score":1,
        "title":"Rice","prefix":"10.5555","volume":"4","author":[{"given":"Dewi","family":"Sari","sequence":"first",
        "affiliation":[],"ORCID":"x"},{"name":"UNESCO","sequence":"additional","affiliation":[]}],
        "container-title":"Field Studies","ISSN":["0028-0836","1476-4687"],"issued":{"date-parts":[[2018,7]]},
        "link":[],"URL":"https://doi.org/10.5555/1","relation":{}}"#);
    assert_eq!(
        v,
        json!({ "publisher": "Acme", "issue": "2", "DOI": "10.5555/1", "type": "article-journal",
        "page": "1-3", "source": "Crossref", "title": "Rice", "volume": "4",
        "author": [{ "given": "Dewi", "family": "Sari" }, { "literal": "UNESCO" }],
        "container-title": "Field Studies", "ISSN": "0028-0836", "issued": { "date-parts": [[2018, 7]] },
        "URL": "https://doi.org/10.5555/1" })
    );
}

#[test]
fn a_source_from_a_file_is_written_in_a_style() {
    let v = one("@article{k, author={Khan, Shabbir and Sari, Dewi}, title={Rice in {Java}}, journal={Field Studies}, \
                 year=2019, volume=12, number=3, pages={101--119}, doi={10.1000/abc}}");
    assert_eq!(
        entry(&v, "apa"),
        "Khan, S., & Sari, D. (2019). Rice in Java. Field Studies, 12(3), 101–119. https://doi.org/10.1000/abc"
    );
}

#[test]
fn other_files_have_no_sources() {
    for text in
        ["", "Dear reader, write to me@home.org.", "{\"a\": 1", "<xml/>", "@", "@{", "@book{", "@book{a, title = "]
    {
        assert!(read_file(text.as_bytes()).sources.is_empty(), "{text}");
    }
    assert_eq!(read_file(b"@book{a, title={Caf\xe9}, year=2001}").sources[0]["title"], "Café");
}

#[test]
fn a_doi_is_found_in_what_was_pasted() {
    for (said, want) in [
        ("10.1000/182", "10.1000/182"),
        ("  doi:10.1000/182. ", "10.1000/182"),
        (
            "https://doi.org/10.1002/(SICI)1097-4571(199806)49:8<693::AID-ASI4>3.0.CO;2-O",
            "10.1002/(SICI)1097-4571(199806)49:8<693::AID-ASI4>3.0.CO;2-O",
        ),
        ("(see http://dx.doi.org/10.1000/a(b)c)", "10.1000/a(b)c"),
        ("https://doi.org/10.1000%2F182", "10.1000/182"),
        ("<a href=\"https://doi.org/10.1000/182\">10.1000/9</a>", "10.1000/182"),
        ("<b>10.1000/182</b>", "10.1000/182"),
    ] {
        assert_eq!(doi_in(said).as_deref(), Some(want), "{said}");
    }
    for said in ["", "10.", "10.1000", "10.1000/", "version 10.4 / beta", "https://example.org"] {
        assert_eq!(doi_in(said), None, "{said}");
    }
}

#[test]
fn what_doi_services_send() {
    // As from doi.org for something that Crossref knows.
    let v = one(r#"{"indexed":{"date-parts":[[2024,1,1]],"timestamp":1},"reference-count":31,"publisher":"Springer",
        "issue":"7653","license":[{"URL":"http://x.org"}],"DOI":"10.5555\/nature21056","type":"journal-article",
        "created":{"date-parts":[[2017,1,24]]},"page":"115-118","source":"Crossref","is-referenced-by-count":9,
        "title":"Cells &amp; <i>E. coli<\/i> at 5 &lt; 6","prefix":"10.5555","volume":"542",
        "author":[{"given":"Andre","family":"Esteva","sequence":"first","affiliation":[]},
        {"name":"The Cell Group","sequence":"additional","affiliation":[]}],"container-title":"Nature",
        "original-title":[],"language":"en","issued":{"date-parts":[[2017,1,25]]},"references-count":31,
        "ISSN":["0028-0836","1476-4687"],"subject":[],"published":{"date-parts":[[2017,1,25]]}}"#);
    let want = json!({
        "publisher": "Springer", "issue": "7653", "DOI": "10.5555/nature21056", "type": "article-journal",
        "page": "115-118", "title": "Cells & <i>E. coli</i> at 5 < 6", "volume": "542",
        "author": [{ "given": "Andre", "family": "Esteva" }, { "literal": "The Cell Group" }],
        "container-title": "Nature", "language": "en", "issued": { "date-parts": [[2017, 1, 25]] },
        "ISSN": "0028-0836",
    });
    let mut v = v.as_object().unwrap().clone();
    v.shift_remove("source");
    assert_eq!(Value::Object(v), want);
    for (theirs, ours) in [
        ("book-chapter", "chapter"),
        ("proceedings-article", "paper-conference"),
        ("monograph", "book"),
        ("posted-content", "article"),
        ("dissertation", "thesis"),
        ("reference-entry", "entry"),
        ("book-series", "book"),
        ("something new", "document"),
        ("motion_picture", "motion_picture"),
    ] {
        assert_eq!(one(&format!(r#"{{"type":"{theirs}","title":"x"}}"#))["type"], ours);
    }
}

#[test]
fn commands_that_go_on_until_the_end() {
    assert_eq!(one("@book{a, title = {Of \\it mice \\bf and men}}")["title"], "Of <i>mice <b>and men</b></i>");
    // So many of them are no more work than letters.
    let many = format!("@book{{a, title = {{{}x}}}}", "\\it ".repeat(50_000));
    let read = read_file(many.as_bytes());
    assert_eq!(read.sources.len() + read.bad.len(), 1);
}

#[test]
fn an_abbreviation_can_use_others() {
    let text = "@string{jan1 = {January}} @string{J = {Journal of } # what} @string{what = {Birds}} @string{bad = }\n\
                @article{a, title = {T}, journal = J, publisher = {jan1}}";
    let v = one(text);
    assert_eq!(v["container-title"], "Journal of Birds");
}

#[test]
fn a_quote_in_braces_does_not_end_a_value() {
    let quoted = r#"@book{a, title="Quoted {"}in{"} title", edition={2nd}, publisher = "Wiley", year=2001}"#;
    let v = one(quoted);
    assert_eq!(v["title"], "Quoted \"in\" title");
    assert_eq!((&v["publisher"], &v["edition"]), (&json!("Wiley"), &json!("2")));
    assert_eq!(v["issued"], json!({ "date-parts": [[2001]] }));
    assert_eq!(read_file(quoted.as_bytes()).partly, [""; 0]);
}

#[test]
fn authors_who_are_not_named_are_et_al() {
    let v = one("@book{a, author = {Khan, Shabbir and Berg, Ludo and others}, title = {Birds}, year = 2001}");
    assert_eq!(v["author"][2], json!({ "literal": "others" }));
    assert_eq!(entry(&v, "apa"), "Khan, S., Berg, L., et al. (2001). Birds.");
    assert_eq!(entry(&v, "ieee"), "[1]S. Khan, L. Berg, et al., Birds. 2001.");
    // Nobody but them says nothing.
    assert!(one("@book{a, author = {others}, title = {Birds}}").get("author").is_none());
}

#[test]
fn files_of_old_programs_on_windows() {
    let v = one_of(b"@book{a, author = {M\xfcller, J.}, title = {\x93Birds\x94 \x96 it\x92s \x80 5}}");
    assert_eq!(
        (&v["author"][0]["family"], &v["title"]),
        (&json!("M\u{fc}ller"), &json!("\u{201c}Birds\u{201d} \u{2013} it\u{2019}s \u{20ac} 5"))
    );
}
