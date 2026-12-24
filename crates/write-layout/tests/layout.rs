//! Rules from docs/riset/03-aturan-tata-letak-word.md about where things go on the page.
use std::path::Path;
use write_doc::{Document, Paper, Pos, package::Package, xml::namespace};
use write_layout::{Area, Engine, Layout, What, fonts::Fonts, line::ParaBox};

const W: f32 = 451.3;

/// A4 with margins of an inch, Arial 10, and only what `body` adds.
fn open(body: &str) -> Document {
    open_with(&[], body)
}

fn open_with(parts: &[(&str, &str, String)], body: &str) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r", "wp", "a", "wps"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    let styles = "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:sz w:val=\"20\"/></w:rPr></w:rPrDefault></w:docDefaults>";
    p.set("word/styles.xml", format!("<w:styles{ns}>{styles}</w:styles>").into_bytes());
    let mut rels = String::from_utf8(p.get("word/_rels/document.xml.rels").unwrap().to_vec()).unwrap();
    let mut types = String::from_utf8(p.get("[Content_Types].xml").unwrap().to_vec()).unwrap();
    for (n, (name, kind, xml)) in parts.iter().enumerate() {
        let root = xml[1..].split(['>', ' ']).next().unwrap().to_string();
        p.set(&format!("word/{name}"), xml.replacen(&root, &format!("{root}{ns}"), 1).into_bytes());
        let base = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        rels = rels.replace(
            "</Relationships>",
            &format!("<Relationship Id=\"rIdT{n}\" Type=\"{base}/{kind}\" Target=\"{name}\"/></Relationships>"),
        );
        types = types.replace(
            "</Types>",
            &format!("<Override PartName=\"/word/{name}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml\"/></Types>"),
        );
    }
    p.set("word/_rels/document.xml.rels", rels.into_bytes());
    p.set("[Content_Types].xml", types.into_bytes());
    let end = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let end = if body.trim_end().ends_with("</w:sectPr>") { "" } else { end };
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}{end}</w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

fn fonts() -> Fonts {
    Fonts::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts"), false)
}

fn engine() -> Engine {
    Engine::new(fonts())
}

fn lay(d: &Document) -> Layout {
    let l = engine().layout(d.snapshot());
    assert_eq!(l.stuck, 0);
    l
}

fn p(props: &str, text: &str) -> String {
    format!("<w:p><w:pPr>{props}</w:pPr><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

#[derive(Debug, Clone, PartialEq)]
struct Seen {
    page: usize,
    area: Area,
    left: f32,
    right: f32,
    top: f32,
    height: f32,
    base: f32,
    text: String,
}

/// Every line of text on every page.
fn lines(l: &Layout) -> Vec<Seen> {
    let mut out = Vec::new();
    for (page, p) in l.pages.iter().enumerate() {
        for i in &p.items {
            let What::Text { para, lines, x, y } = &i.what else { continue };
            for line in &para.lines[lines.clone()] {
                let left = line.pieces.first().map_or(0.0, |p| x + p.x);
                let right = line.pieces.last().map_or(0.0, |p| x + p.x + p.width);
                let text: String = shown(para, line.from, line.chars.end);
                out.push(Seen {
                    page,
                    area: i.area,
                    left,
                    right,
                    top: y + line.top,
                    height: line.height,
                    base: y + line.top + line.base,
                    text,
                });
            }
        }
    }
    out
}

fn shown(p: &ParaBox, from: usize, end: u32) -> String {
    let chars: Vec<char> = p.para.text.chars().collect();
    let c = p.shaped.clusters[from..].iter().skip_while(|c| c.at < p.shaped.clusters[from].at);
    c.take_while(|c| c.at < end).flat_map(|c| &chars[c.at as usize..c.at as usize + usize::from(c.len)]).collect()
}

fn body(l: &Layout) -> Vec<Seen> {
    lines(l).into_iter().filter(|l| l.area == Area::Body).collect()
}

#[track_caller]
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.11, "{a} is not {b}");
}

const LONG: &str = "The quick brown fox jumps over the lazy dog while the sun goes down behind the hills and the river runs on to the sea without a sound, as it has done for longer than anyone can say.";

#[test]
fn lh01_lh07_lh09_lh10_line_heights() {
    let one = |spacing: &str| {
        let l = lay(&open(&p(&format!("<w:spacing {spacing}/>"), LONG)));
        let b = body(&l);
        assert!(b.len() > 1);
        (b[1].top - b[0].top, b[0].base - b[0].top)
    };
    near(one("w:line=\"240\" w:lineRule=\"auto\"").0, 11.5);
    near(one("w:line=\"276\" w:lineRule=\"auto\"").0, 13.22);
    let (height, base) = one("w:line=\"400\" w:lineRule=\"exact\"");
    near(height, 20.0);
    near(base, 16.0);
    // The extra room of a minimum height goes above the text.
    let (height, base) = one("w:line=\"400\" w:lineRule=\"atLeast\"");
    near(height, 20.0);
    near(base, 20.0 - 2.12);
}

#[test]
fn sp01_sp02_the_larger_space_counts() {
    let gap = |a: &str, b: &str| {
        let l = lay(&open(&format!("{}{}", p(a, "one"), p(b, "two"))));
        let b = body(&l);
        b[1].top - b[0].top - b[0].height
    };
    near(gap("<w:spacing w:after=\"240\"/>", "<w:spacing w:before=\"80\"/>"), 12.0);
    near(gap("<w:spacing w:after=\"80\"/>", "<w:spacing w:before=\"240\"/>"), 12.0);
    near(gap("<w:spacing w:after=\"200\"/><w:contextualSpacing/>", "<w:spacing w:before=\"40\"/>"), 2.0);
}

#[test]
fn sp06_pages_start_without_the_space_before() {
    let text: String = (0..60).map(|n| p("<w:spacing w:before=\"200\"/>", &format!("line {n}"))).collect();
    let l = lay(&open(&text));
    assert!(l.pages.len() > 1);
    let b = body(&l);
    // The document starts with it, the page after a full one does not.
    near(b[0].top, 72.0 + 10.0);
    near(b.iter().find(|l| l.page == 1).unwrap().top, 72.0);
}

#[test]
fn pg01_no_line_stands_alone() {
    let filler = |n: usize| (0..n).map(|n| p("", &format!("line {n}"))).collect::<String>();
    // 60 lines of 11.5 fit on a page of 697.9.
    let split = |before: usize, control: &str| {
        let l = lay(&open(&format!("{}{}", filler(before), p(control, &format!("{LONG} {LONG}")))));
        let b = body(&l);
        let own: Vec<&Seen> = b.iter().filter(|l| !l.text.starts_with("line")).collect();
        (own.iter().filter(|l| l.page == 0).count(), own.iter().filter(|l| l.page == 1).count())
    };
    let all = split(0, "").0;
    assert!(all >= 4);
    assert_eq!(split(59, ""), (0, all));
    assert_eq!(split(60 - all + 1, ""), (all - 2, 2));
    assert_eq!(split(59, "<w:widowControl w:val=\"0\"/>"), (1, all - 1));
    assert_eq!(split(58, "<w:keepLines/>"), (0, all));
}

#[test]
fn pg03_headings_stay_with_what_follows() {
    let filler: String = (0..58).map(|n| p("", &format!("line {n}"))).collect();
    let l = lay(&open(&format!("{filler}{}{}", p("<w:keepNext/>", "heading"), p("<w:keepLines/>", LONG))));
    let b = body(&l);
    let heading = b.iter().find(|l| l.text == "heading").unwrap();
    assert_eq!(heading.page, 1);
    near(heading.top, 72.0);
}

#[test]
fn breaks_start_new_pages() {
    let l = lay(&open(&format!(
        "{}<w:p><w:r><w:t>b</w:t><w:br w:type=\"page\"/><w:t>c</w:t></w:r></w:p>{}",
        p("", "a"),
        p("<w:pageBreakBefore/>", "d")
    )));
    let b: Vec<(usize, String)> = body(&l).into_iter().map(|l| (l.page, l.text.trim().to_string())).collect();
    assert_eq!(b.iter().map(|b| b.0).collect::<Vec<_>>(), [0, 0, 1, 2]);
    assert_eq!(l.pages.iter().map(|p| p.number).collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
fn alignment_and_tabs() {
    let at = |props: &str, text: &str| {
        let l = lay(&open(&p(props, text)));
        body(&l)[0].clone()
    };
    near(at("", "word").left, 72.0);
    let r = at("<w:jc w:val=\"right\"/>", "word");
    near(r.right, 72.0 + W);
    let c = at("<w:jc w:val=\"center\"/>", "word");
    near(c.left - 72.0, 72.0 + W - c.right);
    let j = at("<w:jc w:val=\"both\"/>", LONG);
    near(j.right, 72.0 + W);
    let i = at("<w:ind w:left=\"720\" w:hanging=\"360\"/>", "word");
    near(i.left, 72.0 + 18.0);
    let tab = |tab: &str| {
        let l = lay(&open(&format!(
            "<w:p><w:pPr><w:tabs>{tab}</w:tabs></w:pPr><w:r><w:t>a</w:t><w:tab/><w:t>12.5</w:t></w:r></w:p>"
        )));
        let id = l_para(&l);
        let caret = |n| l.caret(id, n, false, 0).unwrap().x;
        (caret(2), caret(4), caret(6))
    };
    near(tab("<w:tab w:val=\"left\" w:pos=\"2880\"/>").0, 72.0 + 144.0);
    near(tab("<w:tab w:val=\"right\" w:pos=\"2880\"/>").2, 72.0 + 144.0);
    near(tab("<w:tab w:val=\"decimal\" w:pos=\"2880\"/>").1, 72.0 + 144.0);
    let (a, _, z) = tab("<w:tab w:val=\"center\" w:pos=\"2880\"/>");
    near((a + z) / 2.0, 72.0 + 144.0);
}

fn l_para(l: &Layout) -> write_doc::model::NodeId {
    l.pages[0]
        .items
        .iter()
        .find_map(|i| match &i.what {
            What::Text { para, .. } => Some(para.para.id),
            _ => None,
        })
        .unwrap()
}

fn table(props: &str, rows: &[(&str, Vec<String>)]) -> String {
    let border = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .map(|e| format!("<w:{e} w:val=\"single\" w:sz=\"8\" w:color=\"000000\"/>"))
        .concat();
    let rows: String = rows
        .iter()
        .map(|(tr, cells)| {
            let cells: String = cells
                .iter()
                .map(|c| format!("<w:tc><w:tcPr><w:tcW w:w=\"2000\" w:type=\"dxa\"/></w:tcPr>{c}</w:tc>"))
                .collect();
            format!("<w:tr><w:trPr>{tr}</w:trPr>{cells}</w:tr>")
        })
        .collect();
    format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>{border}</w:tblBorders>{props}</w:tblPr><w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>{rows}</w:tbl>"
    )
}

#[test]
fn tl18_header_rows_come_back_on_every_page() {
    let row = |n: usize| ("", vec![p("", &format!("row {n}")), p("", "x")]);
    let mut rows = vec![("<w:tblHeader/>", vec![p("", "Name"), p("", "Value")])];
    rows.extend((0..120).map(row));
    let l = lay(&open(&format!("{}{}", table("<w:tblLayout w:type=\"fixed\"/>", &rows), p("", "end"))));
    assert_eq!(l.pages.len(), 3);
    let b = body(&l);
    assert_eq!(b.iter().filter(|l| l.text == "Name").map(|l| l.page).collect::<Vec<_>>(), [0, 1, 2]);
    // Every row is there once.
    let rows: Vec<&Seen> = b.iter().filter(|l| l.text.starts_with("row")).collect();
    assert_eq!(rows.len(), 120);
    // Lines of the table are drawn as part of the page: around and between the cells.
    let rules = l.pages[0].items.iter().filter(|i| matches!(i.what, What::Rule { .. })).count();
    assert!(rules >= 50, "{rules}");
}

#[test]
fn tl15_rows_split_between_lines() {
    let filler: String = (0..56).map(|n| p("", &format!("line {n}"))).collect();
    let cell = |n: usize| (0..n).map(|n| p("", &format!("cell {n}"))).collect::<String>();
    let split = |tr: &str| {
        let t = table("", &[(tr, vec![cell(8), p("", "x")])]);
        let l = lay(&open(&format!("{filler}{t}{}", p("", "end"))));
        let b = body(&l);
        let on = |page| b.iter().filter(|l| l.text.starts_with("cell") && l.page == page).count();
        (on(0), on(1))
    };
    let (a, z) = split("");
    assert!(a >= 2 && z >= 2 && a + z == 8, "{a} and {z}");
    assert_eq!(split("<w:cantSplit/>"), (0, 8));
}

#[test]
fn tables_with_merged_cells_keep_the_row_heights_apart() {
    let cell = |merge: &str, inner: &str| {
        format!("<w:tc><w:tcPr><w:tcW w:w=\"2000\" w:type=\"dxa\"/>{merge}</w:tcPr>{inner}</w:tc>")
    };
    let (start, more) = ("<w:vMerge w:val=\"restart\"/>", "<w:vMerge/>");
    let tall: String = (0..3).map(|n| p("", &format!("tall {n}"))).collect();
    let body_xml = format!(
        "<w:tbl><w:tblPr><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>\
         <w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>{}",
        cell(start, &tall),
        cell("", &p("", "a")),
        cell(more, "<w:p/>"),
        cell("", &p("", "b")),
        p("", "end")
    );
    let l = lay(&open(&body_xml));
    let b = body(&l);
    let top = |t: &str| b.iter().find(|l| l.text == t).unwrap().top;
    near(top("tall 0"), top("a"));
    near(top("b") - top("a"), 11.5);
    // The merged cell decides where the table ends.
    near(top("end") - top("tall 0"), 3.0 * 11.5);
}

fn float(wrap: &str, x: i32, y: i32, w: i32, h: i32) -> String {
    let e = 12_700;
    format!(
        "<w:r><w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" relativeHeight=\"1\" behindDoc=\"0\">\
         <wp:positionH relativeFrom=\"page\"><wp:posOffset>{}</wp:posOffset></wp:positionH>\
         <wp:positionV relativeFrom=\"page\"><wp:posOffset>{}</wp:posOffset></wp:positionV>\
         <wp:extent cx=\"{}\" cy=\"{}\"/>{wrap}<wp:docPr id=\"1\" name=\"x\"/><a:graphic><a:graphicData uri=\"u\"><wps:wsp><wps:spPr><a:prstGeom prst=\"rect\"/><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></wps:spPr></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>",
        x * e,
        y * e,
        w * e,
        h * e
    )
}

#[test]
fn fl_text_keeps_clear_of_floating_objects() {
    let text = format!("{LONG} {LONG} {LONG} {LONG}");
    let doc = |wrap: &str, x| {
        let f = float(wrap, x, 100, 150, 60);
        // The object is anchored after text that it pushes away.
        open(&format!("{}<w:p>{f}<w:r><w:t>{text}</w:t></w:r></w:p>", p("", &text)))
    };
    let crosses = |l: &Layout, x: f32| {
        lines(l)
            .into_iter()
            .filter(|l| l.top < 160.0 - 0.5 && l.top + l.height > 100.5 && l.right > x && l.left < x + 150.0)
            .count()
    };
    let l = lay(&doc("<wp:wrapSquare wrapText=\"bothSides\"/>", 380));
    assert_eq!(crosses(&l, 380.0), 0);
    assert!(lines(&l).iter().any(|l| l.top > 100.0 && l.top < 150.0), "text runs beside it");
    let l = lay(&doc("<wp:wrapTopAndBottom/>", 100));
    assert!(lines(&l).iter().all(|l| l.top + l.height <= 100.6 || l.top >= 159.4));
    // Without wrapping, text runs across it.
    assert!(crosses(&lay(&doc("<wp:wrapNone/>", 100)), 100.0) > 0);
}

#[test]
fn hd04_headers_push_the_text_and_count_pages() {
    let field = |code: &str| {
        format!(
            "<w:r><w:fldChar w:fldCharType=\"begin\"/><w:instrText> {code} </w:instrText><w:fldChar w:fldCharType=\"separate\"/><w:t>9</w:t><w:fldChar w:fldCharType=\"end\"/></w:r>"
        )
    };
    let header = format!("<w:hdr>{}</w:hdr>", (0..8).map(|n| p("", &format!("head {n}"))).collect::<String>());
    let footer = format!("<w:ftr><w:p>{}<w:r><w:t>/</w:t></w:r>{}</w:p></w:ftr>", field("PAGE"), field("NUMPAGES"));
    let text: String = (0..100).map(|n| p("", &format!("line {n}"))).collect();
    let sect = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT0\"/><w:footerReference w:type=\"default\" r:id=\"rIdT1\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let d =
        open_with(&[("header1.xml", "header", header), ("footer1.xml", "footer", footer)], &format!("{text}{sect}"));
    let l = lay(&d);
    assert_eq!(l.pages.len(), 2);
    near(body(&l)[0].top, 36.0 + 8.0 * 11.5);
    let all = lines(&l);
    assert_eq!(all.iter().filter(|l| l.area == Area::Header).count(), 16);
    // The footer has one line per page, and the numbers are those of the pages.
    for page in 0..2 {
        let f = l.pages[page].items.iter().find(|i| i.area == Area::Footer).unwrap();
        let What::Text { para, .. } = &f.what else { panic!() };
        let mut glyphs = para.shaped.clusters.iter().map(|c| para.shaped.glyphs[c.glyphs.start as usize].id);
        let face = &l.faces[usize::from(para.shaped.looks[0].face.0)];
        let digit = |c| face.glyph(c).unwrap();
        assert!(glyphs.next() == Some(digit(['1', '2'][page])) && glyphs.next() == Some(digit('/')));
        assert_eq!(glyphs.next(), Some(digit('2')));
    }
}

/// Inner margin 100, outer 50 and 20 more for the binding, on four pages.
fn facing() -> Layout {
    let header = format!("<w:hdr>{}</w:hdr>", p("", "Top"));
    let sect = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT0\"/><w:pgSz w:w=\"10000\" w:h=\"10000\"/><w:pgMar w:top=\"1440\" w:right=\"1000\" w:bottom=\"1440\" w:left=\"2000\" w:header=\"720\" w:footer=\"720\" w:gutter=\"400\"/></w:sectPr>";
    let text: String = (0..4).map(|n| p("<w:pageBreakBefore/>", &format!("page {n}"))).collect();
    let mut d = open_with(&[("header1.xml", "header", header)], &(text + sect));
    let id = d.snapshot().body().blocks.last().unwrap().id();
    d.edit(None, |e| e.change_page(id, &[write_doc::PageChange::Mirrored(true)]).map(|()| None)).unwrap();
    lay(&d)
}

#[test]
fn margins_change_sides_on_even_pages() {
    let l = facing();
    let lefts: Vec<f32> = lines(&l).iter().map(|l| l.left).collect();
    assert_eq!(l.pages.len(), 4);
    for (got, want) in lefts.iter().zip([120.0, 120.0, 50.0, 50.0, 120.0, 120.0, 50.0, 50.0]) {
        near(*got, want);
    }
}

#[test]
fn what_shows_on_many_pages_has_a_place_on_each() {
    let l = facing();
    let header = l.pages[0].items.iter().find_map(|i| match &i.what {
        What::Text { para, .. } if i.area == Area::Header => Some(para.para.id),
        _ => None,
    });
    let id = header.unwrap();
    for page in 0..4 {
        let c = l.caret(id, 0, false, page).unwrap();
        assert_eq!((c.page, l.lines(id, page)[0].page, l.lines(id, page).len()), (page, page, 1));
        near(c.x, if page % 2 == 0 { 120.0 } else { 50.0 });
    }
    // Where it does not show, the first place counts.
    assert_eq!(l.caret(id, 0, false, 9).unwrap().page, 0);
}

#[test]
fn fn_notes_stand_at_the_bottom_of_their_page() {
    let note = |id: &str, text: &str| format!("<w:footnote w:id=\"{id}\">{}</w:footnote>", p("", text));
    let notes = format!("<w:footnotes>{}{}</w:footnotes>", note("2", "first note"), note("3", "second note"));
    let refer = |id: &str| format!("<w:p><w:r><w:t>see</w:t><w:footnoteReference w:id=\"{id}\"/></w:r></w:p>");
    let filler: String = (0..70).map(|n| p("", &format!("line {n}"))).collect();
    let d = open_with(&[("footnotes.xml", "footnotes", notes)], &format!("{}{filler}{}", refer("2"), refer("3")));
    let l = lay(&d);
    let all = lines(&l);
    let find = |t: &str| all.iter().find(|l| l.text == t).unwrap();
    assert_eq!((find("first note").page, find("second note").page), (0, 1));
    let note = find("first note");
    assert_eq!(note.area, Area::Note);
    near(note.top + note.height, 841.9 - 72.0);
    // Text stops above the notes.
    let low = all.iter().filter(|l| l.area == Area::Body && l.page == 0).map(|l| l.top + l.height).fold(0.0, f32::max);
    assert!(low < note.top - 10.0);
}

#[test]
fn sc02_columns_before_a_continuous_section_end_level() {
    let cols = "<w:p><w:pPr><w:sectPr><w:type w:val=\"continuous\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/><w:cols w:num=\"2\" w:space=\"720\"/></w:sectPr></w:pPr></w:p>";
    let text: String = (0..20).map(|n| p("", &format!("line {n}"))).collect();
    let last = "<w:sectPr><w:type w:val=\"continuous\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/></w:sectPr>";
    let l = lay(&open(&format!("{text}{cols}{}{last}", p("", "after"))));
    assert_eq!(l.pages.len(), 1);
    let b = body(&l);
    let left = b.iter().filter(|l| l.text.starts_with("line") && l.left < 200.0).count();
    let right = b.iter().filter(|l| l.text.starts_with("line") && l.left > 200.0).count();
    assert_eq!((left, right), (10, 10));
    near(b.iter().find(|l| l.text == "after").unwrap().top, 72.0 + 10.0 * 11.5);
    assert_eq!(l.pages[0].zones.len(), 2);
}

#[test]
fn clicks_find_the_place_the_caret_is_drawn_at() {
    let arabic = "<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>שלום עולם</w:t></w:r></w:p>";
    let d = open(&format!(
        "{}{arabic}{}",
        p("<w:jc w:val=\"both\"/>", LONG),
        table("", &[("", vec![p("", "in a cell"), p("", "next")])])
    ));
    let l = lay(&d);
    let mut seen = 0;
    for para in d.snapshot().body().paras() {
        for at in 0..=para.text.chars().count() {
            let Some(c) = l.caret(para.id, at, false, 0) else { panic!("no caret at {at} of {}", para.text) };
            let (id, hit, _) = l.hit(c.page, c.x, c.top + c.height / 2.0, &[Area::Body]).unwrap();
            assert_eq!((id, hit), (para.id, at), "{}", para.text);
            seen += 1;
        }
    }
    assert!(seen > 200);
}

#[test]
fn covers_what_is_selected() {
    let d = open(&p("", LONG));
    let l = lay(&d);
    let id = d.snapshot().body().paras()[0].id;
    let all = l.cover(id, 0..LONG.len());
    assert_eq!(all.len(), body(&l).len());
    let part = l.cover(id, 4..9);
    assert_eq!(part.len(), 1);
    let (a, z) = (l.caret(id, 4, false, 0).unwrap(), l.caret(id, 9, true, 0).unwrap());
    near(part[0].1.x, a.x);
    near(part[0].1.right(), z.x);
}

#[test]
fn typing_only_shapes_what_changed_and_ends_up_the_same() {
    let text: String = (0..300).map(|n| p("", &format!("{n} {LONG}"))).collect();
    let rows: Vec<_> = (0..30).map(|n| ("", vec![p("", &format!("row {n}")), p("", "x")])).collect();
    let mut d = open(&format!("{text}{}{text}", table("", &rows)));
    let mut e = engine();
    let mut l = e.layout(d.snapshot());
    assert!(l.pages.len() > 10);
    for (n, para) in [(5, 5), (100, 100), (310, 310)] {
        let id = d.snapshot().body().paras()[para].id;
        d.edit(None, |e| e.insert_text(Pos { para: id, at: 1 }, "some more words ", None).map(|_| None)).unwrap();
        l = e.layout(d.snapshot());
        assert!(e.shaped <= 2, "{} paragraphs shaped again for {n}", e.shaped);
        assert_eq!(lines(&l), lines(&lay(&d)));
    }
}

#[test]
fn a_new_definition_only_shapes_the_text_that_uses_it() {
    let style = |id: &str, kind: &str, look: &str| {
        format!("<w:style w:type=\"{kind}\" w:styleId=\"{id}\"><w:name w:val=\"{id}\"/>{look}</w:style>")
    };
    let level = |text: &str, left: u32| {
        format!(
            "<w:abstractNum w:abstractNumId=\"3\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"{text}\"/><w:pPr><w:ind w:left=\"{left}\"/></w:pPr></w:lvl></w:abstractNum>"
        )
    };
    let num = |id: u32| format!("<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"3\"/></w:num>");
    // Some of the text names definitions that are not there yet, each in another way.
    let box_ = float("<wp:wrapNone/>", 0, 0, 300, 100);
    let inside = p("<w:pStyle w:val=\"Boxed\"/>", "in a box");
    let inside = format!("</wps:spPr><wps:txbx><w:txbxContent>{inside}</w:txbxContent></wps:txbx>");
    let box_ = format!("<w:p>{}</w:p>", box_.replace("</wps:spPr>", &inside));
    let named = [
        p("<w:pStyle w:val=\"Quote\"/>", LONG),
        "<w:p><w:r><w:rPr><w:rStyle w:val=\"Strong\"/></w:rPr><w:t>strong</w:t></w:r></w:p>".into(),
        p("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"7\"/></w:numPr>", LONG),
        p("<w:pStyle w:val=\"Listed\"/>", LONG),
        table("<w:tblStyle w:val=\"Grid\"/>", &[("", vec![p("", "a cell"), p("", LONG)])]),
        box_,
    ];
    let text: String = (0..200).map(|n| p("", &format!("{n} {LONG}"))).collect();
    let mut d = open(&format!("{text}{}{text}", named.concat()));
    let mut e = engine();
    let first = e.layout(d.snapshot());
    let all = e.shaped;
    let steps: Vec<(&str, &str, Option<String>, usize)> = vec![
        // Nothing uses this one.
        ("styles", "Note", Some(style("Note", "paragraph", "<w:rPr><w:sz w:val=\"60\"/></w:rPr>")), 0),
        ("styles", "Quote", Some(style("Quote", "paragraph", "<w:rPr><w:sz w:val=\"30\"/></w:rPr>")), 2),
        ("styles", "Strong", Some(style("Strong", "character", "<w:rPr><w:sz w:val=\"48\"/></w:rPr>")), 2),
        ("styles", "Boxed", Some(style("Boxed", "paragraph", "<w:rPr><w:sz w:val=\"30\"/></w:rPr>")), 2),
        ("styles", "Grid", Some(style("Grid", "table", "<w:rPr><w:sz w:val=\"40\"/></w:rPr>")), 4),
        ("numbering", "abstractNum:3", Some(level("%1.", 1440)), 0),
        ("numbering", "num:7", Some(num(7)), 2),
        ("numbering", "num:9", Some(num(9)), 2),
        (
            "styles",
            "Listed",
            Some(style("Listed", "paragraph", "<w:pPr><w:numPr><w:numId w:val=\"9\"/></w:numPr></w:pPr>")),
            2,
        ),
        // The list behind both of them. The numbers read the same, but stand elsewhere.
        ("numbering", "abstractNum:3", Some(level("%1.", 2880)), 4),
        ("numbering", "abstractNum:3", Some(level("(%1)", 2880)), 4),
        ("styles", "Quote", Some(style("Quote", "paragraph", "<w:basedOn w:val=\"Note\"/>")), 3),
        ("styles", "Note", Some(style("Note", "paragraph", "<w:rPr><w:sz w:val=\"16\"/></w:rPr>")), 3),
        ("settings", "zoom", Some("<w:zoom w:percent=\"90\"/>".into()), 0),
        ("settings", "defaultTabStop", Some("<w:defaultTabStop w:val=\"100\"/>".into()), all),
        ("settings", "mirrorMargins", Some("<w:mirrorMargins/>".into()), 0),
        ("styles", "Quote", None, 3),
    ];
    let mut pages = first;
    let count = steps.len();
    for (sheet, key, xml, most) in steps {
        d.edit(None, |e| e.define(sheet, key, xml.as_deref()).map(|_| None)).unwrap();
        let now = e.layout(d.snapshot());
        assert!(e.shaped <= most, "{} paragraphs shaped again for {sheet} {key}", e.shaped);
        assert_eq!(lines(&now), lines(&lay(&d)), "after {sheet} {key}");
        if key == "Note" && most == 0 {
            let same = |(a, b)| std::sync::Arc::ptr_eq(a, b);
            assert!(pages.pages.iter().zip(&now.pages).all(same), "no page is made again");
        }
        pages = now;
    }
    for n in 0..count {
        d.undo().unwrap();
        let now = e.layout(d.snapshot());
        assert_eq!(lines(&now), lines(&lay(&d)), "undo {n}");
    }
}

#[test]
fn pages_after_a_change_are_taken_over_when_they_begin_as_before() {
    let chapter = |n: usize| p("<w:pageBreakBefore/>", &format!("{n}")) + &p("", LONG).repeat(30);
    let mut d = open(&(0..12).map(chapter).collect::<String>());
    let mut e = engine();
    let before = e.layout(d.snapshot());
    assert_eq!(before.pages.len(), 24);
    let kept = |a: &Layout, b: &Layout| -> Vec<bool> {
        let new = |p| b.pages.iter().any(|q| std::sync::Arc::ptr_eq(p, q));
        a.pages.iter().map(new).collect()
    };
    let id = d.snapshot().body().paras()[31 * 5 + 2].id;
    d.edit(None, |e| e.insert_text(Pos { para: id, at: 0 }, LONG, None).map(|_| None)).unwrap();
    let after = e.layout(d.snapshot());
    let same = kept(&before, &after);
    assert_eq!(same.iter().filter(|s| !**s).count(), 2, "only one chapter is new: {same:?}");
    assert_eq!(lines(&after), lines(&lay(&d)));
    // Nothing is left to do when nothing changed.
    assert!(kept(&after, &e.layout(d.snapshot())).iter().all(|s| *s));
}

#[test]
fn a_header_changes_without_its_pages() {
    let part = |n: &str, tag: &str, text: &str| {
        let field = "<w:fldSimple w:instr=\"PAGE\"><w:r><w:t>1</w:t></w:r></w:fldSimple>";
        (format!("{n}.xml"), format!("<w:{tag}><w:p><w:r><w:t>{text}</w:t></w:r>{field}</w:p></w:{tag}>"))
    };
    let (one, two) = (part("h1", "hdr", "one"), part("h2", "hdr", "two"));
    let sect = |id: &str| {
        format!(
            "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"{id}\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>"
        )
    };
    let text = p("", LONG).repeat(60);
    let body = format!("{text}<w:p><w:pPr>{}</w:pPr></w:p>{text}{}", sect("rIdT0"), sect("rIdT1"));
    let mut d = open_with(&[(&one.0, "header", one.1), (&two.0, "header", two.1)], &body);
    let mut e = engine();
    let before = e.layout(d.snapshot());
    let first = before.pages.iter().filter(|p| p.section == 0).count();
    assert!(first >= 2 && before.pages.len() >= first + 2, "{first} of {}", before.pages.len());
    let id = d.snapshot().story("word/h2.xml").unwrap().paras()[0].id;
    let write = |d: &mut Document, text: &str| {
        d.edit(None, |e| e.insert_text(Pos { para: id, at: 0 }, text, None).map(|_| None)).unwrap();
    };
    write(&mut d, "more ");
    let after = e.layout(d.snapshot());
    // The body is not even looked at, and pages with the other header are the same ones.
    let same =
        |a: &Layout, b: &Layout| a.pages.iter().zip(&b.pages).filter(|(a, b)| std::sync::Arc::ptr_eq(a, b)).count();
    assert_eq!(same(&before, &after), first);
    assert_eq!(lines(&after), lines(&lay(&d)));
    // One that takes more room pushes the text.
    write(&mut d, &LONG.repeat(6));
    let tall = e.layout(d.snapshot());
    assert!(tall.pages.last().unwrap().body.y > after.pages.last().unwrap().body.y);
    assert_eq!(lines(&tall), lines(&lay(&d)));
}

#[test]
fn dr_shapes_of_strict_files_are_shapes_too() {
    let pale = "<a:schemeClr val=\"accent1\"><a:lumMod val=\"20000\"/><a:lumOff val=\"80000\"/></a:schemeClr>";
    let usual = float("<wp:wrapNone/>", 100, 100, 150, 60).replace("<a:srgbClr val=\"FF0000\"/>", pale);
    let strict = usual.replace("wps:", "wp:").replace("0000\"/>", "0%\"/>");
    assert!(strict.contains("\"20%\""));
    let art = |xml: &str| {
        let l = lay(&open(&format!("<w:p>{xml}</w:p>")));
        l.pages[0].items.iter().find_map(|i| match &i.what {
            What::Art { art, .. } => Some(format!("{art:?}")),
            _ => None,
        })
    };
    assert_ne!(usual, strict);
    assert!(art(&usual).unwrap().starts_with("Shape"));
    assert_eq!(art(&strict), art(&usual));
}

#[test]
fn paragraphs_without_room_still_have_a_caret() {
    let nested =
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"2000\"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>";
    let table = nested.replace("<w:p/>", &format!("{nested}<w:p/>"));
    let end = "<w:sectPr><w:type w:val=\"continuous\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr>";
    let (one, two, three) = (p("", "one"), p("", "two"), p("", "three"));
    let d = open(&format!("{one}<w:p><w:pPr>{end}</w:pPr></w:p>{two}{table}{three}{end}"));
    let l = lay(&d);
    let paras = d.snapshot().body().paras();
    let y = |n: usize| l.caret(paras[n].id, 0, false, 0).unwrap_or_else(|| panic!("no caret in {n}")).top;
    // 0 one, 1 the end of the section, 2 two, 3 in the inner table, 4 after it, 5 three
    assert!((y(1) - y(2)).abs() < 2.0, "it takes no room: {} {}", y(1), y(2));
    assert!(y(4) > y(3) && y(4) <= y(5), "{:?}", [y(2), y(3), y(4), y(5)]);
    let c = l.caret(paras[2].id, 0, false, 0).unwrap();
    let (id, ..) = l.hit(c.page, c.x, c.top + 5.0, &[Area::Body]).unwrap();
    assert_eq!(id, paras[2].id, "and a click there goes to what does show");
}

#[test]
fn text_boxes_in_footers_know_the_number_of_pages() {
    let field = "<w:p><w:fldSimple w:instr=\"NUMPAGES\"><w:r><w:t>7</w:t></w:r></w:fldSimple></w:p>";
    let shape = float("<wp:wrapNone/>", 0, 0, 100, 40);
    let shape = shape
        .replace("</wps:spPr>", &format!("</wps:spPr><wps:txbx><w:txbxContent>{field}</w:txbxContent></wps:txbx>"));
    assert!(shape.contains("NUMPAGES"));
    let footer = ("f.xml", "footer", format!("<w:ftr><w:p>{shape}</w:p></w:ftr>"));
    let sect = "<w:sectPr><w:footerReference w:type=\"default\" r:id=\"rIdT0\"/></w:sectPr>";
    let text = p("", "x") + &p("<w:pageBreakBefore/>", "x").repeat(11);
    let l = lay(&open_with(&[footer], &format!("{text}{sect}")));
    assert_eq!(l.pages.len(), 12);
    // The file says 7. What is shown takes the place of that one character.
    let digits = |p: &write_layout::Page| {
        let shown = p.items.iter().filter_map(|i| match &i.what {
            What::Text { para, .. } if i.area != Area::Body => Some(para.shaped.clusters.len()),
            _ => None,
        });
        shown.sum::<usize>()
    };
    assert!(l.pages.iter().all(|p| digits(p) == 2), "{:?}", l.pages.iter().map(|p| digits(p)).collect::<Vec<_>>());
}

#[test]
fn fonts_to_choose_from() {
    let fonts = fonts();
    let names = fonts.families();
    for known in ["Arial", "Calibri", "Cambria", "Courier New", "Times New Roman"] {
        assert!(names.iter().any(|n| n == known), "{known}: {names:?}");
    }
    // Stand-ins do their work unseen, and signs are not for writing.
    for hidden in ["Carlito", "Liberation Sans", "Symbol", "Wingdings", "Noto Symbols CF"] {
        assert!(!names.iter().any(|n| n == hidden), "{hidden}: {names:?}");
    }
    assert!(names.is_sorted_by_key(|n| n.to_lowercase()));
    assert_eq!(fonts.drawn_with("calibri"), Some("Carlito"));
    assert_eq!(fonts.drawn_with("Carlito"), Some("Carlito"));
    assert_eq!(fonts.drawn_with("Zapfino"), None);
}

/// The cells of a page, by the text that stands in the model at their place.
fn cells_on(l: &Layout, page: usize) -> Vec<&write_layout::CellAt> {
    l.pages[page].cells(&[Area::Body]).collect()
}

#[test]
fn the_page_knows_where_its_cells_are() {
    let tall: String = (0..4).map(|n| p("", &format!("tall {n}"))).collect();
    let t =
        table("<w:tblLayout w:type=\"fixed\"/>", &[("", vec![tall, p("", "a")]), ("", vec![p("", "b"), p("", "c")])]);
    let d = open(&format!("{}{t}{}", p("", "before"), p("", "end")));
    let l = lay(&d);
    let write_doc::model::Block::Group(g) = &d.snapshot().body().blocks[1] else { panic!("no table") };
    let ids: Vec<_> = write_doc::format::rows_of(g).iter().flat_map(|r| r.1.iter().map(|c| c.id)).collect();
    let cells = cells_on(&l, 0);
    assert_eq!(cells.iter().map(|c| c.id()).collect::<Vec<_>>(), ids);
    assert!(cells.iter().all(|c| c.of.id == g.id));
    // Two columns of 100 points, and rows as high as what is in them with the line above.
    let row = |n: usize, c: usize| cells[n * 2 + c].rect;
    near(row(0, 0).w, 100.0);
    near(row(0, 1).x - row(0, 0).x, 100.0);
    near(row(0, 1).h, 4.0 * 11.5 + 1.0);
    near(row(1, 0).y, row(0, 0).bottom());
    near(row(1, 1).h, 11.5 + 1.0);
}

#[test]
fn a_point_in_a_cell_finds_the_text_of_that_cell() {
    let tall: String = (0..4).map(|n| p("", &format!("tall {n}"))).collect();
    let inner = table("", &[("", vec![p("", "in"), p("", "deep")])]);
    let rows = [("", vec![tall, p("", "a")]), ("", vec![p("", "b"), format!("{inner}{}", p("", "after"))])];
    let l = lay(&open(&format!("{}{}", table("<w:tblLayout w:type=\"fixed\"/>", &rows), p("", "end"))));
    let text = |x: f32, y: f32| {
        let (id, ..) = l.hit(0, x, y, &[Area::Body]).unwrap();
        l.shown(id).unwrap().para.plain()
    };
    let cells = cells_on(&l, 0);
    // "a" is one line in a cell that is four lines high: all of the cell is its place, and not only
    // the part that is closer to it than to the row below.
    let a = cells[1].rect;
    assert_eq!(text(a.x + 50.0, a.bottom() - 1.0), "a");
    // Beside the table, the cell of that row that is nearest.
    assert_eq!(text(a.right() + 60.0, a.bottom() - 1.0), "a");
    assert_eq!(text(a.x - 150.0, a.bottom() - 1.0), "tall 3");
    // In a table inside a cell, the innermost cell counts.
    let deep = cells.iter().find(|c| c.of.id != cells[0].of.id && c.boxed().columns.start == 1).unwrap().rect;
    assert_eq!(text(deep.x + 20.0, deep.y + 2.0), "deep");
    assert_eq!(text(300.0, 700.0), "end");
}

#[test]
fn a_cell_that_goes_on_without_text_leads_to_the_end_of_its_text() {
    let filler: String = (0..56).map(|n| p("", &format!("line {n}"))).collect();
    let long: String = (0..8).map(|n| p("", &format!("cell {n}"))).collect();
    let t = table("", &[("", vec![long, p("", "x") + &p("", "y")])]);
    let l = lay(&open(&format!("{filler}{t}{}", p("", "end"))));
    let c = cells_on(&l, 1)[1].rect;
    let (id, at, _) = l.hit(1, c.x + 40.0, c.y + 5.0, &[Area::Body]).unwrap();
    assert_eq!((l.shown(id).unwrap().para.plain().as_str(), at), ("y", 1));
}
