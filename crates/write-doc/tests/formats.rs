//! Rules from docs/riset/03-aturan-tata-letak-word.md about what formatting wins.
use write_doc::{
    Document, Paper, StyleDraft,
    format::*,
    model::*,
    numbering::number,
    package::Package,
    xml::{namespace, parse_part},
};

/// A document with these styles, lists and body. Only what is given exists.
fn open(styles: &str, numbering: &str, body: &str) -> Document {
    let mut d = Document::new(Paper::A4);
    let caret = d.snapshot().body().paras()[0].id;
    d.edit(None, |e| {
        // Make the numbering part exist, so that it is linked.
        e.define("numbering", "num:99", Some("<w:num w:numId=\"99\"/>")).map(|()| None)
    })
    .unwrap();
    let _ = caret;
    let mut p = Package::read(&d.save().unwrap()).unwrap();
    let ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    for (part, root, inner) in [
        ("word/styles.xml", "w:styles", styles.to_string()),
        ("word/numbering.xml", "w:numbering", numbering.to_string()),
        ("word/document.xml", "w:document", format!("<w:body>{body}</w:body>")),
    ] {
        let xml = format!("<{root}{ns}>{inner}</{root}>");
        parse_part(xml.as_bytes()).unwrap();
        p.set(part, xml.into_bytes());
    }
    Document::open(&p.write().unwrap()).unwrap()
}

fn first_run(d: &Document) -> CharFormat {
    let (f, snap) = (Formats::new(d.snapshot()), d.snapshot().clone());
    let p = snap.body().paras()[0].clone();
    f.run(&f.para(&p.props, None).style, None, &p.runs[0].props)
}

fn para(d: &Document, n: usize) -> ParaFormat {
    Formats::new(d.snapshot()).para(&d.snapshot().body().paras()[n].props, None)
}

/// Measured in Word: cases case84, case105 and frame-page-break-before, which have no file with styles.
#[test]
fn st23_a_document_without_styles_looks_like_a_new_one_in_word() {
    let table =
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"2000\"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>";
    let styled = open("", "", &format!("<w:p><w:r><w:t>x</w:t></w:r></w:p>{table}<w:p/>"));
    // A file that cannot be read counts as none.
    let mut p = Package::read(&styled.save().unwrap()).unwrap();
    p.set("word/styles.xml", b"<w:styles".to_vec());
    let mut d = Document::open(&p.write().unwrap()).unwrap();
    let check = |d: &Document| {
        let (r, p) = (first_run(d), para(d, 0));
        assert_eq!((&*r.ascii, r.size), ("Aptos", 12.0));
        assert_eq!((p.after, p.line), (8.0, LineHeight::Multiple(278.0 / 240.0)));
        assert_eq!(Formats::new(d.snapshot()).para(&d.snapshot().body().paras()[1].props, None).after, 8.0);
    };
    check(&d);
    // That stays so once it has a style.
    let usual = StyleDraft::usual(&Formats::new(d.snapshot()), "heading 1").unwrap();
    d.edit(None, |e| e.keep_style(&usual).map(|_| None)).unwrap();
    check(&d);
    check(&Document::open(&d.save().unwrap()).unwrap());
}

#[test]
fn st01_the_nearest_layer_wins() {
    let layers = |run: &str, cstyle: &str, pstyle: &str| {
        let styles = format!(
            "<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val=\"20\"/></w:rPr></w:rPrDefault></w:docDefaults>\
             <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"P\"><w:name w:val=\"P\"/><w:rPr>{pstyle}</w:rPr></w:style>\
             <w:style w:type=\"character\" w:styleId=\"C\"><w:name w:val=\"C\"/><w:rPr>{cstyle}</w:rPr></w:style>"
        );
        first_run(&open(
            &styles,
            "",
            &format!("<w:p><w:r><w:rPr><w:rStyle w:val=\"C\"/>{run}</w:rPr><w:t>x</w:t></w:r></w:p>"),
        ))
        .size
    };
    let sz = |n: u32| format!("<w:sz w:val=\"{n}\"/>");
    assert_eq!(layers(&sz(32), &sz(28), &sz(24)), 16.0);
    assert_eq!(layers("", &sz(28), &sz(24)), 14.0);
    assert_eq!(layers("", "", &sz(24)), 12.0);
    assert_eq!(layers("", "", ""), 10.0);
}

/// Measured in Word: 23 documents, most of them made by PHPWord.
#[test]
fn st24_without_paragraph_defaults_word_has_its_own() {
    let spacing = |defaults: &str| {
        let normal = "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"P\"><w:name w:val=\"P\"/></w:style>";
        let p = para(&open(&format!("{defaults}{normal}"), "", "<w:p/>"), 0);
        (p.after, p.line)
    };
    let own = (8.0, LineHeight::Multiple(278.0 / 240.0));
    assert_eq!(spacing("<w:docDefaults><w:rPrDefault/></w:docDefaults>"), own);
    assert_eq!(spacing(""), own);
    // Defaults that say nothing are defaults too.
    assert_eq!(spacing("<w:docDefaults><w:pPrDefault/></w:docDefaults>"), (0.0, LineHeight::Multiple(1.0)));
}

#[test]
fn st05_st06_toggles_flip_between_styles_but_not_when_direct() {
    let styles = "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"P\"><w:name w:val=\"P\"/><w:rPr><w:b/></w:rPr></w:style>\
        <w:style w:type=\"character\" w:styleId=\"C\"><w:name w:val=\"C\"/><w:rPr><w:b/><w:i/></w:rPr></w:style>";
    let run = |more: &str| {
        first_run(&open(
            styles,
            "",
            &format!("<w:p><w:r><w:rPr><w:rStyle w:val=\"C\"/>{more}</w:rPr><w:t>x</w:t></w:r></w:p>"),
        ))
    };
    assert!(!run("").bold && run("").italic);
    assert!(run("<w:b/>").bold);
    assert!(!run("<w:i w:val=\"0\"/>").italic);
}

#[test]
fn st03_st04_indents_from_styles_lists_and_the_paragraph() {
    let list = "<w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.\"/>\
        <w:pPr><w:ind w:left=\"720\" w:hanging=\"360\"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";
    let num = "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>";
    let styles = format!(
        "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"N\"><w:name w:val=\"N\"/></w:style>\
         <w:style w:type=\"paragraph\" w:styleId=\"Ind\"><w:name w:val=\"Ind\"/><w:pPr><w:ind w:left=\"200\"/></w:pPr></w:style>\
         <w:style w:type=\"paragraph\" w:styleId=\"Both\"><w:name w:val=\"Both\"/><w:pPr>{num}<w:ind w:left=\"200\"/></w:pPr></w:style>\
         <w:style w:type=\"paragraph\" w:styleId=\"Late\"><w:name w:val=\"Late\"/><w:basedOn w:val=\"Ind\"/><w:pPr>{num}</w:pPr></w:style>\
         <w:style w:type=\"paragraph\" w:styleId=\"Hang\"><w:name w:val=\"Hang\"/><w:pPr><w:ind w:hanging=\"543\"/></w:pPr></w:style>"
    );
    let ind = |ppr: &str| {
        let f = para(&open(&styles, list, &format!("<w:p><w:pPr>{ppr}</w:pPr></w:p>")), 0);
        (f.left * 20.0, f.first * 20.0)
    };
    assert_eq!(ind(&format!("{num}<w:ind w:left=\"100\"/>")), (100.0, -360.0), "a direct indent always wins");
    assert_eq!(
        ind(&format!("<w:pStyle w:val=\"Ind\"/>{num}")),
        (720.0, -360.0),
        "a direct list beats the style's indent"
    );
    assert_eq!(ind("<w:pStyle w:val=\"Both\"/>").0, 200.0, "the style that brings the list may set the indent");
    assert_eq!(ind("<w:pStyle w:val=\"Late\"/>").0, 720.0, "a parent style may not");
    assert_eq!(ind("<w:pStyle w:val=\"Hang\"/><w:ind w:left=\"281\" w:firstLine=\"0\"/>"), (281.0, 0.0));
}

#[test]
fn tb02_tabs_add_up_and_can_be_cleared() {
    let styles = "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"N\"><w:name w:val=\"N\"/><w:pPr><w:tabs><w:tab w:val=\"left\" w:pos=\"1000\"/><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"9000\"/></w:tabs></w:pPr></w:style>";
    let d = open(
        styles,
        "",
        "<w:p><w:pPr><w:tabs><w:tab w:val=\"clear\" w:pos=\"1000\"/><w:tab w:val=\"center\" w:pos=\"4000\"/></w:tabs></w:pPr></w:p>",
    );
    let tabs: Vec<_> = para(&d, 0).tabs.iter().map(|t| (t.at, t.align, t.leader)).collect();
    assert_eq!(tabs, [(200.0, TabAlign::Center, None), (450.0, TabAlign::Right, Some('.'))]);
}

fn labels(numbering: &str, paras: &[(i32, usize)]) -> Vec<String> {
    let body: String = paras
        .iter()
        .map(|(n, l)| {
            format!("<w:p><w:pPr><w:numPr><w:ilvl w:val=\"{l}\"/><w:numId w:val=\"{n}\"/></w:numPr></w:pPr></w:p>")
        })
        .collect();
    let d = open("", numbering, &body);
    let all = Formats::new(d.snapshot()).labels(d.snapshot().body());
    d.snapshot().body().paras().iter().map(|p| all.get(&p.id).map_or("-".into(), |l| l.text.clone())).collect()
}

fn levels(texts: &[(&str, &str, &str)]) -> String {
    let l: String = texts
        .iter()
        .enumerate()
        .map(|(i, (fmt, text, more))| {
            format!("<w:lvl w:ilvl=\"{i}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{fmt}\"/>{more}<w:lvlText w:val=\"{text}\"/></w:lvl>")
        })
        .collect();
    format!("<w:abstractNum w:abstractNumId=\"0\">{l}</w:abstractNum>")
}

#[test]
fn nu01_nu02_lists_share_a_count_until_one_starts_over() {
    let n = levels(&[("decimal", "%1.", "")])
        + "<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num><w:num w:numId=\"2\"><w:abstractNumId w:val=\"0\"/></w:num>\
           <w:num w:numId=\"3\"><w:abstractNumId w:val=\"0\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"1\"/></w:lvlOverride></w:num>";
    assert_eq!(labels(&n, &[(1, 0), (1, 0), (2, 0), (3, 0), (3, 0), (0, 0)]), ["1.", "2.", "3.", "1.", "2.", "-"]);
}

#[test]
fn nu03_where_a_replaced_level_begins_is_for_the_list_to_say() {
    let own = |more: &str| {
        let lvl = |l: usize, text: &str, more: &str| {
            format!(
                "<w:lvlOverride w:ilvl=\"{l}\"><w:lvl w:ilvl=\"{l}\"><w:start w:val=\"5\"/><w:numFmt w:val=\"decimal\"/>{more}\
                 <w:lvlText w:val=\"{text}\"/></w:lvl></w:lvlOverride>"
            )
        };
        let both = lvl(0, "(%1)", "") + &lvl(1, "(%2)", more);
        levels(&[("decimal", "%1.", ""), ("decimal", "%2.", "")])
            + &format!("<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/>{both}</w:num>")
    };
    let items = [(1, 0), (1, 1), (1, 0), (1, 1)];
    assert_eq!(labels(&own(""), &items), ["(1)", "(1)", "(2)", "(1)"]);
    assert_eq!(labels(&own("<w:lvlRestart w:val=\"0\"/>"), &items), ["(1)", "(1)", "(2)", "(1)"]);
}

#[test]
fn nu05_to_nu09_levels_restart_and_combine() {
    let num = "<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";
    let n = levels(&[("upperRoman", "%1", ""), ("decimal", "%1.%2", ""), ("decimal", "%1.%2.%3", "<w:isLgl/>")]) + num;
    assert_eq!(
        labels(&n, &[(1, 0), (1, 1), (1, 1), (1, 0), (1, 1), (1, 2)]),
        ["I", "I.1", "I.2", "II", "II.1", "2.1.1"]
    );
    let never = levels(&[("decimal", "%1", ""), ("decimal", "%2", "<w:lvlRestart w:val=\"0\"/>")]) + num;
    assert_eq!(labels(&never, &[(1, 0), (1, 1), (1, 0), (1, 1)]), ["1", "1", "2", "2"]);
    let ahead = levels(&[("decimal", "%1", ""), ("decimal", "%1.%3", "")]) + num;
    assert_eq!(labels(&ahead, &[(1, 1)]), [""]);
}

#[test]
fn nu09_legal_numbers_keep_their_leading_zero() {
    let num = "<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";
    let n = levels(&[("upperRoman", "Article %1.", ""), ("decimalZero", "Section %1.%2", "<w:isLgl/>")]) + num;
    assert_eq!(labels(&n, &[(1, 0), (1, 1), (1, 1)]), ["Article I.", "Section 1.01", "Section 1.02"]);
}

/// The numbers up to 32767 as Word printed them, for each format it has.
#[test]
fn nu17_numbers_read_as_word_writes_them() {
    let table = include_str!("number-formats.tsv");
    let rows = table.lines().filter(|l| !l.starts_with('#'));
    let mut seen = std::collections::HashSet::new();
    for row in rows {
        let [format, n, want] = row.split('\t').collect::<Vec<_>>()[..] else { panic!("{row}") };
        assert_eq!(number(n.parse().unwrap(), format), want, "{n} as {format}");
        seen.insert(format);
    }
    assert_eq!(seen.len(), 55);
    // One of the reader's own, given by example.
    assert_eq!([number(7, "001, 002, 003, ..."), number(1234, "001, 002, 003, ...")], ["007", "1234"]);
}

#[test]
fn nu18_an_empty_paragraph_that_ends_a_section_is_not_counted() {
    let n = levels(&[("decimal", "%1.", "")]) + "<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";
    let p = |sect: &str, runs: &str| {
        format!("<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>{sect}</w:pPr>{runs}</w:p>")
    };
    let text = "<w:r><w:t>x</w:t></w:r>";
    let mark = "<w:bookmarkStart w:id=\"0\" w:name=\"a\"/><w:bookmarkEnd w:id=\"0\"/>";
    let body = p("", text) + &p("<w:sectPr/>", mark) + &p("<w:sectPr/>", text) + &p("", "") + &p("", text);
    let d = open("", &n, &body);
    let all = Formats::new(d.snapshot()).labels(d.snapshot().body());
    let got: Vec<_> = d.snapshot().body().paras().iter().map(|p| all.get(&p.id).map(|l| l.text.clone())).collect();
    let want = [Some("1."), None, Some("2."), Some("3."), Some("4.")];
    assert_eq!(got, want.map(|w| w.map(String::from)));
}

#[test]
fn nu13_a_heading_takes_the_level_that_names_it() {
    let n = "<w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:pStyle w:val=\"H1\"/><w:lvlText w:val=\"%1\"/></w:lvl>\
        <w:lvl w:ilvl=\"1\"><w:start w:val=\"1\"/><w:pStyle w:val=\"H2\"/><w:lvlText w:val=\"%1.%2\"/></w:lvl></w:abstractNum>\
        <w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";
    let style = |id: &str, name: &str| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:pPr><w:numPr><w:numId w:val=\"1\"/></w:numPr></w:pPr></w:style>"
        )
    };
    let styles = style("H1", "heading 1") + &style("H2", "heading 2");
    let p = |s: &str| format!("<w:p><w:pPr><w:pStyle w:val=\"{s}\"/></w:pPr></w:p>");
    let d = open(&styles, n, &(p("H1") + &p("H2") + &p("H2")));
    let f = Formats::new(d.snapshot());
    let all = f.labels(d.snapshot().body());
    let got: Vec<_> = d.snapshot().body().paras().iter().map(|p| all[&p.id].text.clone()).collect();
    assert_eq!(got, ["1", "1.1", "1.2"]);
    assert_eq!(para(&d, 2).outline, Some(1), "ST-20: a heading has its level even when the file does not say so");
}

#[test]
fn st07_st09_st10_table_styles() {
    let styles = "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"P\"><w:name w:val=\"P\"/><w:rPr><w:b/></w:rPr></w:style>\
        <w:style w:type=\"table\" w:styleId=\"T\"><w:name w:val=\"T\"/><w:rPr><w:b/></w:rPr><w:tblPr><w:tblStyleRowBandSize w:val=\"1\"/></w:tblPr>\
        <w:tblStylePr w:type=\"firstRow\"><w:tcPr><w:shd w:val=\"clear\" w:fill=\"111111\"/><w:tcBorders><w:bottom w:val=\"single\" w:sz=\"8\"/></w:tcBorders></w:tcPr></w:tblStylePr>\
        <w:tblStylePr w:type=\"firstCol\"><w:rPr><w:i/></w:rPr><w:tcPr><w:shd w:val=\"clear\" w:fill=\"222222\"/></w:tcPr></w:tblStylePr>\
        <w:tblStylePr w:type=\"band1Horz\"><w:tcPr><w:shd w:val=\"clear\" w:fill=\"333333\"/></w:tcPr></w:tblStylePr>\
        <w:tblStylePr w:type=\"nwCell\"><w:tcPr><w:shd w:val=\"clear\" w:fill=\"444444\"/></w:tcPr></w:tblStylePr></w:style>";
    let table = |look: &str| {
        let row = "<w:tr><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr>".repeat(3);
        let d = open(styles, "", &format!("<w:tbl><w:tblPr><w:tblStyle w:val=\"T\"/>{look}</w:tblPr>{row}</w:tbl>"));
        let (f, snap) = (Formats::new(d.snapshot()), d.snapshot().clone());
        let Block::Group(t) = &snap.body().blocks[0] else { panic!("a table") };
        let fmt = f.table(t);
        let mut formats = f.cells(t, &fmt, (3, 2));
        let cells: Vec<Vec<CellFormat>> = rows_of(t)
            .iter()
            .enumerate()
            .map(|(r, (_, cells))| cells.iter().enumerate().map(|(c, cell)| formats.of(cell, (r, c))).collect())
            .collect();
        let text = f.run("P", Some(&cells[1][0].text), &Props::default());
        (cells, text)
    };
    let hex = |c: &CellFormat| c.shade.map(|Rgb(r, ..)| format!("{r:x}")).unwrap_or_default();
    let (cells, text) = table("<w:tblLook w:val=\"04A0\"/>");
    let shades: Vec<Vec<String>> = cells.iter().map(|r| r.iter().map(hex).collect()).collect();
    assert_eq!(shades, [["44", "11"], ["22", "33"], ["22", ""]]);
    assert_eq!(cells[0][1].borders.bottom.flatten().map(|b| b.width), Some(1.0));
    assert!(text.bold && text.italic, "bold in both the table and paragraph style stays bold");
    let (cells, _) = table("<w:tblLook w:val=\"0420\" w:firstRow=\"1\" w:firstColumn=\"0\"/>");
    assert_eq!(hex(&cells[0][0]), "11", "the corner needs both its row and its column");
}

#[test]
fn nothing_given_means_times_at_ten_points() {
    let f = first_run(&open("", "", "<w:p><w:r><w:t>x</w:t></w:r></w:p>"));
    assert_eq!((&*f.ascii, f.size), ("Times New Roman", 10.0));
}
