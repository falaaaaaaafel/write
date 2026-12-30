//! Page setup, headers and footers, as they end up in the file.
use write_doc::{
    Chapter, Document, PageChange::*, Paper, Pos, Which, format::Edges, model::*, package::Package, xml::namespace,
};

fn open_strict(body: &str, strict: bool) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let mut ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    if strict {
        ns = ns.replace(
            "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
            "http://purl.oclc.org/ooxml/wordprocessingml/main",
        );
        ns = ns.replace(
            "http://schemas.openxmlformats.org/officeDocument/2006/",
            "http://purl.oclc.org/ooxml/officeDocument/",
        );
    }
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

fn open(body: &str) -> Document {
    open_strict(body, false)
}

const A4: &str = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\" w:code=\"9\"/><w:pgMar w:top=\"1000\" w:right=\"2000\" w:bottom=\"3000\" w:left=\"4000\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/><w:cols w:space=\"708\"/><w:docGrid w:linePitch=\"360\"/></w:sectPr>";

fn para(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn part(d: &Document, name: &str) -> String {
    let p = Package::read(&d.save().unwrap()).unwrap();
    String::from_utf8(p.get(name).unwrap_or_else(|| panic!("there is no {name}")).to_vec()).unwrap()
}

/// The page setups in the saved file, without prefixes.
fn setups(d: &Document) -> Vec<String> {
    let xml = part(d, "word/document.xml").replace("w:", "");
    xml.split("<sectPr")
        .skip(1)
        .map(|s| s[..s.find("</sectPr>").unwrap_or(0)].trim_start_matches('>').to_string())
        .collect()
}

/// The node that ends the last section.
fn end(d: &Document) -> NodeId {
    d.snapshot().body().blocks.last().unwrap().id()
}

fn change(d: &mut Document, id: NodeId, c: &[write_doc::PageChange]) {
    d.edit(None, |e| e.change_page(id, c).map(|()| None)).unwrap();
}

#[test]
fn paper_turns_with_its_margins_and_back() {
    let mut d = open(&(para("a") + A4));
    let id = end(&d);
    change(&mut d, id, &[Landscape(true)]);
    let wide = &setups(&d)[0];
    assert!(wide.starts_with("<pgSz w=\"16838\" h=\"11906\" orient=\"landscape\"/><pgMar top=\"4000\" right=\"1000\" bottom=\"2000\" left=\"3000\""), "{wide}");
    change(&mut d, id, &[Landscape(true)]);
    assert_eq!(&setups(&d)[0], wide, "it lies on its side already");
    change(&mut d, id, &[Landscape(false)]);
    assert_eq!(
        setups(&d)[0],
        open(&(para("a") + A4))
            .save()
            .map(|_| A4.replace("w:", "").replace(" code=\"9\"", ""))
            .map(|x| x[8..x.len() - 9].to_string())
            .unwrap()
    );
    d.undo().unwrap();
    d.undo().unwrap();
    assert!(setups(&d)[0].contains("code=\"9\""));
}

#[test]
fn what_is_added_stands_in_the_prescribed_order() {
    let mut d = open(&(para("a") + "<w:sectPr><w:cols w:space=\"708\"/><w:docGrid w:linePitch=\"360\"/></w:sectPr>"));
    let id = end(&d);
    let m = Edges { top: 113.4, left: 113.4, bottom: 85.05, right: 85.05 };
    change(
        &mut d,
        id,
        &[
            FirstDiffers(true),
            Numbers("lowerRoman".into(), Some(3)),
            Margins(m),
            Size(609.45, 935.45),
            HeaderFrom(20.0),
            Gutter(10.0),
        ],
    );
    assert_eq!(
        setups(&d),
        [
            "<pgSz w=\"12189\" h=\"18709\"/><pgMar top=\"2268\" right=\"1701\" bottom=\"1701\" left=\"2268\" header=\"400\" footer=\"720\" gutter=\"200\"/>\
          <pgNumType fmt=\"lowerRoman\" start=\"3\"/><cols space=\"708\"/><titlePg/><docGrid linePitch=\"360\"/>"
        ]
    );
    change(&mut d, id, &[FirstDiffers(false), Numbers("decimal".into(), None)]);
    assert!(!setups(&d)[0].contains("titlePg") && !setups(&d)[0].contains("pgNumType"));
}

#[test]
fn the_number_of_a_chapter_goes_in_front_of_that_of_a_page() {
    let mut d = open(&(para("a") + "<w:sectPr><w:pgNumType w:fmt=\"upperLetter\" w:chapSep=\"colon\"/></w:sectPr>"));
    let id = end(&d);
    let numbers = |d: &Document| {
        let s = setups(d).remove(0);
        s.find("<pgNumType").map(|n| s[n..].split_inclusive('>').next().unwrap().to_string()).unwrap_or_default()
    };
    change(&mut d, id, &[ChapterNumber(Some(Chapter { level: 1, sign: '—' }))]);
    assert_eq!(numbers(&d), "<pgNumType fmt=\"upperLetter\" chapSep=\"emDash\" chapStyle=\"2\"/>");
    // The number of the page is a thing of its own.
    change(&mut d, id, &[Numbers("decimal".into(), Some(1))]);
    assert_eq!(numbers(&d), "<pgNumType chapSep=\"emDash\" chapStyle=\"2\" start=\"1\"/>");
    // A hyphen is what there is without a word about it.
    change(&mut d, id, &[ChapterNumber(Some(Chapter { level: 0, sign: '-' }))]);
    assert_eq!(numbers(&d), "<pgNumType chapStyle=\"1\" start=\"1\"/>");
    change(&mut d, id, &[ChapterNumber(None), Numbers("decimal".into(), None)]);
    assert_eq!(numbers(&d), "");
}

#[test]
fn a_setup_is_made_where_there_is_none() {
    let mut d = open(&(para("a") + &para("b")));
    let id = end(&d);
    change(&mut d, id, &[Size(500.0, 700.0)]);
    // The same name still leads to it, and there is only one.
    change(&mut d, id, &[FooterFrom(30.0)]);
    assert_eq!(setups(&d).len(), 1);
    assert!(setups(&d)[0].starts_with("<pgSz w=\"10000\" h=\"14000\"/><pgMar top=\"1440\""));
    assert!(matches!(d.snapshot().body().blocks[2], Block::Section(_)));
}

#[test]
fn sections_change_one_by_one() {
    let first = format!("<w:p><w:pPr><w:jc w:val=\"center\"/>{A4}</w:pPr></w:p>");
    let mut d = open(&(first + &para("b") + A4));
    let id = d.snapshot().body().blocks[0].id();
    change(&mut d, id, &[Size(400.0, 600.0)]);
    let all = setups(&d);
    assert!(all[0].starts_with("<pgSz w=\"8000\" h=\"12000\"/>") && all[1].starts_with("<pgSz w=\"11906\""), "{all:?}");
}

#[test]
fn margins_must_leave_room() {
    let mut d = open(&(para("a") + A4));
    let (id, was) = (end(&d), setups(&d));
    let m = Edges { top: 72.0, left: 300.0, bottom: 72.0, right: 300.0 };
    let wrong = d.edit(None, |e| e.change_page(id, &[Margins(m)]).map(|()| None)).unwrap_err();
    assert!(wrong.to_string().contains("no room"), "{wrong}");
    assert_eq!((setups(&d), d.can_undo()), (was, false));
}

#[test]
fn columns_keep_their_share_of_the_text() {
    let set = "<w:sectPr><w:pgSz w:w=\"12000\" w:h=\"16000\"/><w:pgMar w:top=\"1000\" w:right=\"1000\" w:bottom=\"1000\" w:left=\"1000\" w:header=\"0\" w:footer=\"0\" w:gutter=\"0\"/><w:cols w:num=\"2\" w:equalWidth=\"0\"><w:col w:w=\"6000\" w:space=\"1000\"/><w:col w:w=\"3000\"/></w:cols></w:sectPr>";
    let mut d = open(&(para("a") + set));
    let id = end(&d);
    change(&mut d, id, &[Margins(Edges { top: 50.0, left: 175.0, bottom: 50.0, right: 175.0 })]);
    assert!(setups(&d)[0].contains("<col w=\"3000\" space=\"500\"/><col w=\"1500\"/>"), "{:?}", setups(&d));
}

#[test]
fn a_gutter_at_the_top_takes_nothing_from_the_width() {
    let set = "<w:sectPr><w:pgSz w:w=\"12000\" w:h=\"16000\"/><w:pgMar w:top=\"1000\" w:right=\"1000\" w:bottom=\"1000\" w:left=\"1000\" w:header=\"0\" w:footer=\"0\" w:gutter=\"2000\"/><w:cols w:num=\"2\" w:equalWidth=\"0\"><w:col w:w=\"4000\" w:space=\"1000\"/><w:col w:w=\"3000\"/></w:cols></w:sectPr>";
    let mut d = open(&(para("a") + set));
    let id = end(&d);
    let wide = [Margins(Edges { top: 50.0, left: 50.0, bottom: 50.0, right: 450.0 })];
    // At first the text is 400 points wide, and afterwards it is 100 or nothing at all.
    assert!(d.edit(None, |e| e.change_page(id, &wide).map(|()| None)).is_err());
    change(&mut d, id, &[GutterAtTop(true)]);
    assert!(part(&d, "word/settings.xml").contains("<w:gutterAtTop/>"));
    change(&mut d, id, &wide);
    assert!(setups(&d)[0].contains("<col w=\"1000\" space=\"250\"/><col w=\"750\"/>"), "{:?}", setups(&d));
    // On pages that face each other it is always between them, and here nothing is left.
    let was = setups(&d);
    assert!(d.edit(None, |e| e.change_page(id, &[Mirrored(true)]).map(|()| None)).is_err());
    assert_eq!((setups(&d), part(&d, "word/settings.xml").contains("mirrorMargins")), (was, false));
}

#[test]
fn a_section_from_the_right_is_bound_there_as_well() {
    let mut d = open(&(para("a") + A4));
    let id = end(&d);
    let was = setups(&d);
    let said = |d: &Document| {
        let all = setups(d).remove(0);
        all[all.find("<cols").unwrap()..]
            .replace("<cols space=\"708\"/>", "")
            .replace("<docGrid linePitch=\"360\"/>", "")
    };
    change(&mut d, id, &[FromRight(true)]);
    assert_eq!(said(&d), "<bidi/><rtlGutter/>");
    // Each can be had by itself.
    change(&mut d, id, &[GutterOnRight(false)]);
    assert_eq!(said(&d), "<bidi/>");
    change(&mut d, id, &[FromRight(false), GutterOnRight(true)]);
    assert_eq!(said(&d), "<rtlGutter/>");
    change(&mut d, id, &[GutterOnRight(false)]);
    assert_eq!(setups(&d), was);
}

#[test]
fn switches_of_the_whole_document_go_where_the_standard_wants_them() {
    let mut d = open(&(para("a") + A4));
    let id = end(&d);
    change(&mut d, id, &[EvenDiffers(true), Mirrored(true)]);
    let s = part(&d, "word/settings.xml");
    let at = |n: &str| s.find(&format!("<w:{n}")).unwrap_or_else(|| panic!("no {n}"));
    assert!(at("zoom") < at("mirrorMargins") && at("mirrorMargins") < at("defaultTabStop"));
    assert!(at("defaultTabStop") < at("evenAndOddHeaders") && at("evenAndOddHeaders") < at("characterSpacingControl"));
    change(&mut d, id, &[EvenDiffers(false)]);
    assert!(!part(&d, "word/settings.xml").contains("evenAndOddHeaders"));
    d.undo().unwrap();
    d.undo().unwrap();
    assert!(!part(&d, "word/settings.xml").contains("mirrorMargins"));
}

#[test]
fn headers_come_with_all_that_belongs_to_them() {
    let mut d = open(&(para("a") + A4));
    let id = end(&d);
    let mut made = Vec::new();
    d.edit(None, |e| {
        made.push(e.add_margin(id, false, Which::Default)?);
        made.push(e.add_margin(id, false, Which::First)?);
        made.push(e.add_margin(id, true, Which::Default)?);
        e.insert_text(Pos { para: made[0], at: 0 }, "Top", None)?;
        let at = e.insert_text(Pos { para: made[2], at: 0 }, "Page ", None)?;
        e.insert_field(at, "PAGE", "1", None)?;
        Ok(None)
    })
    .unwrap();
    // Of one kind there is only one, and headers come before footers.
    let refs = "<headerReference type=\"default\" r:id=\"rId3\"/><headerReference type=\"first\" r:id=\"rId4\"/><footerReference type=\"default\" r:id=\"rId5\"/><pgSz";
    assert!(setups(&d)[0].starts_with(refs), "{:?}", setups(&d));
    assert!(d.is_current());
    let header = part(&d, "word/header1.xml");
    assert!(
        header.contains("<w:p><w:pPr><w:pStyle w:val=\"Header\"/></w:pPr><w:r><w:t>Top</w:t></w:r></w:p></w:hdr>"),
        "{header}"
    );
    let footer = part(&d, "word/footer1.xml");
    assert!(
        footer.contains("<w:fldChar w:fldCharType=\"begin\"/>")
            && footer.contains("<w:instrText xml:space=\"preserve\"> PAGE </w:instrText>"),
        "{footer}"
    );
    let types = part(&d, "[Content_Types].xml");
    assert!(types.contains("/word/footer1.xml") && types.contains("wordprocessingml.footer+xml"));

    // It all reads as the same again.
    let again = Document::open(&d.save().unwrap()).unwrap();
    let texts = |d: &Document| -> Vec<String> {
        let mut all: Vec<String> = d.snapshot().stories.iter().flat_map(|s| s.paras()).map(|p| p.plain()).collect();
        all.sort();
        all
    };
    assert_eq!(texts(&again), texts(&d));

    // Undo takes back the use of them, and redo brings that back.
    d.undo().unwrap();
    assert!(!setups(&d)[0].contains("Reference"));
    d.redo().unwrap();
    assert!(setups(&d)[0].starts_with(refs));
    assert!(d.is_current());
    // Text that is written there later is undone like any other.
    d.edit(None, |e| e.insert_text(Pos { para: made[0], at: 3 }, "!", None).map(|_| None)).unwrap();
    assert!(part(&d, "word/header1.xml").contains("Top!"));
    d.undo().unwrap();
    assert!(!part(&d, "word/header1.xml").contains("Top!"));
}

#[test]
fn the_style_of_headers_fits_the_text() {
    // A document without the style, whose text is 5906 wide.
    let mut p = Package::read(&open(&(para("a") + A4)).save().unwrap()).unwrap();
    let styles = String::from_utf8(p.get("word/styles.xml").unwrap().to_vec()).unwrap();
    let (a, _) = styles
        .match_indices("<w:style ")
        .find(|(i, _)| styles[*i..].starts_with("<w:style w:type=\"paragraph\" w:styleId=\"Header\""))
        .unwrap();
    let z = a + styles[a..].find("</w:style>").unwrap() + 10;
    p.set("word/styles.xml", format!("{}{}", &styles[..a], &styles[z..]).into_bytes());
    let mut d = Document::open(&p.write().unwrap()).unwrap();
    let id = end(&d);
    d.edit(None, |e| e.add_margin(id, false, Which::Default).map(|_| None)).unwrap();
    let styles = part(&d, "word/styles.xml");
    assert!(
        styles.contains("<w:tab w:val=\"center\" w:pos=\"2953\"/><w:tab w:val=\"right\" w:pos=\"5906\"/>"),
        "{styles}"
    );
}

#[test]
fn strict_files_get_strict_headers() {
    let mut d = open_strict(&(para("a") + A4), true);
    let id = end(&d);
    d.edit(None, |e| e.add_margin(id, true, Which::Even).map(|_| None)).unwrap();
    assert!(part(&d, "word/footer1.xml").contains("xmlns:w=\"http://purl.oclc.org/ooxml/wordprocessingml/main\""));
    let again = Document::open(&d.save().unwrap()).unwrap();
    assert_eq!(again.snapshot().stories.len(), 2);
}

#[test]
fn a_page_ends_where_it_is_told_to() {
    let mut d =
        open(&("<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:t>onetwo</w:t></w:r></w:p>".to_string() + A4));
    let id = d.snapshot().body().blocks[0].id();
    let after =
        d.edit(None, |e| e.break_page(Pos { para: id, at: 3 }).map(|p| Some(write_doc::Selection::caret(p)))).unwrap();
    let xml = part(&d, "word/document.xml");
    let c = "<w:pPr><w:jc w:val=\"center\"/></w:pPr>";
    assert!(
        xml.contains(&format!(
            "<w:p>{c}<w:r><w:t>one</w:t><w:br w:type=\"page\"/></w:r></w:p><w:p>{c}<w:r><w:t>two</w:t></w:r></w:p>"
        )),
        "{xml}"
    );
    assert_eq!(after.unwrap().head.at, 0);
}

/// A failed step leaves nothing behind, not even with a new header in it.
#[test]
fn a_step_that_fails_after_adding_a_header_is_taken_back() {
    let mut d = open(&(para("a") + A4));
    let (id, was) = (end(&d), setups(&d));
    let failed = d.edit(None, |e| {
        e.add_margin(id, false, Which::Default)?;
        Err(write_doc::Error::Edit("no".into()))
    });
    assert!(failed.is_err());
    assert_eq!(setups(&d), was);
    assert!(d.is_current());
    d.edit(None, |e| e.add_margin(id, false, Which::Default).map(|_| None)).unwrap();
    assert!(setups(&d)[0].contains("headerReference") && d.is_current());
}
