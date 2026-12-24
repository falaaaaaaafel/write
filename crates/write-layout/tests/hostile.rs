//! Small files that ask for a lot. None may take Write down, and with it every other open document.
use std::{
    path::Path,
    time::{Duration, Instant},
};
use write_doc::{Document, Paper, package::Package, xml::namespace};
use write_layout::{Engine, fonts::Fonts};

const NS: [&str; 6] = ["w", "r", "wp", "a", "wps", "mc"];

fn file(numbering: &str, settings: &str, body: &str) -> Vec<u8> {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = NS.map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    let mut rels = String::from_utf8(p.get("word/_rels/document.xml.rels").unwrap().to_vec()).unwrap();
    let mut types = String::from_utf8(p.get("[Content_Types].xml").unwrap().to_vec()).unwrap();
    for (kind, xml) in [("numbering", numbering), ("settings", settings)] {
        p.set(&format!("word/{kind}.xml"), format!("<w:{kind}{ns}>{xml}</w:{kind}>").into_bytes());
        if !rels.contains(&format!("{kind}.xml")) {
            let base = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
            let link = format!("<Relationship Id=\"rIdH{kind}\" Type=\"{base}/{kind}\" Target=\"{kind}.xml\"/>");
            rels = rels.replace("</Relationships>", &format!("{link}</Relationships>"));
            let kind = format!("application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml");
            let part = kind.rsplit('.').next().unwrap().trim_end_matches("+xml");
            let kind = format!("<Override PartName=\"/word/{part}.xml\" ContentType=\"{kind}\"/>");
            types = types.replace("</Types>", &format!("{kind}</Types>"));
        }
    }
    p.set("word/_rels/document.xml.rels", rels.into_bytes());
    p.set("[Content_Types].xml", types.into_bytes());
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    p.write().unwrap()
}

/// Opens a file and lays it out on a thread with as little room as the ones Write uses.
fn survives(what: &str, file: Vec<u8>, seconds: u64) -> usize {
    let start = Instant::now();
    let work = std::thread::Builder::new().stack_size(2 << 20).spawn(move || {
        let doc = Document::open(&file).unwrap();
        let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
        let layout = Engine::new(Fonts::new(&fonts, false)).layout(doc.snapshot());
        let labels = layout.pages.iter().flat_map(|p| &p.items);
        let longest = labels.filter_map(|i| match &i.what {
            write_layout::What::Text { para, .. } => Some(para.shaped.clusters.len()),
            _ => None,
        });
        longest.max().unwrap_or(0)
    });
    let work = work.unwrap();
    while !work.is_finished() {
        assert!(start.elapsed() < Duration::from_secs(seconds), "{what} takes too long");
        std::thread::sleep(Duration::from_millis(5));
    }
    work.join().unwrap_or_else(|_| panic!("{what} ends Write"))
}

#[test]
fn a_table_that_says_it_has_billions_of_columns() {
    for n in ["99999999999", "1000000000"] {
        let table = format!(
            "<w:tbl><w:tblPr/><w:tr><w:trPr><w:gridBefore w:val=\"{n}\"/><w:gridAfter w:val=\"{n}\"/></w:trPr>\
             <w:tc><w:p><w:r><w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/>"
        );
        survives("the table", file("", "", &table), 5);
    }
}

#[test]
fn numbers_of_lists_that_never_end() {
    let list = |text: &str| {
        format!(
            "<w:abstractNum w:abstractNumId=\"1\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"2147483647\"/>\
             <w:numFmt w:val=\"chicago\"/><w:lvlText w:val=\"{text}\"/></w:lvl></w:abstractNum>\
             <w:num w:numId=\"1\"><w:abstractNumId w:val=\"1\"/></w:num>"
        )
    };
    let para = "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr></w:p>";
    assert!(survives("one number", file(&list("%1"), "", para), 5) < 100);
    assert!(survives("the text of a number", file(&list(&"x".repeat(1 << 20)), "", &para.repeat(50)), 5) < 300);
    // Two of them, as counting goes past the largest number there is.
    survives("counting on", file(&list("%1"), "", &para.repeat(2)), 5);
}

#[test]
fn tables_in_tables_that_show_the_page() {
    let mut inner = "<w:p><w:r><w:pgNum/></w:r></w:p>".to_string();
    for width in ["<w:tblW w:type=\"auto\" w:w=\"0\"/>", "<w:tblW w:type=\"pct\" w:w=\"4800\"/>"] {
        for _ in 0..40 {
            inner = format!("<w:tbl><w:tblPr>{width}</w:tblPr><w:tr><w:tc>{inner}<w:p/></w:tc></w:tr></w:tbl>");
        }
        survives("tables in tables", file("", "", &format!("{inner}<w:p/>")), 20);
    }
}

#[test]
fn as_deep_as_a_file_may_go() {
    let mut inner = "<w:p><w:r><w:t>deep</w:t></w:r></w:p>".to_string();
    (0..125).for_each(|_| inner = format!("<w:tbl><w:tr><w:tc>{inner}<w:p/></w:tc></w:tr></w:tbl>"));
    survives("deep tables", file("", "", &format!("{inner}<w:p/>")), 20);
    let mut inner = "<w:p><w:r><w:t>deep</w:t></w:r></w:p>".to_string();
    (0..390).for_each(|_| inner = format!("<w:customXml>{inner}</w:customXml>"));
    survives("deep wrappers", file("", "", &format!("{inner}<w:p/>")), 20);
}

#[test]
fn choices_in_choices() {
    let mut inner = "<mc:AlternateContent/>".to_string();
    for _ in 0..90 {
        let choice = format!("<mc:Choice Requires=\"wps\">{inner}</mc:Choice>");
        inner = format!("<mc:AlternateContent>{choice}</mc:AlternateContent>");
    }
    survives("choices in choices", file("", "", &format!("<w:p><w:r>{inner}</w:r></w:p>")), 5);
}

#[test]
fn many_settings_with_one_name() {
    survives("settings", file("", &"<w:a/>".repeat(30_000), "<w:p/>"), 5);
}

#[test]
fn pages_after_the_last_number_there_is() {
    let page = "<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>".repeat(3);
    let sect = "<w:sectPr><w:pgNumType w:start=\"2147483647\"/></w:sectPr>";
    survives("page numbers", file("", "", &format!("{page}{sect}")), 5);
}

#[test]
fn a_table_with_very_many_rows() {
    let cell = |merge: &str, text: usize| {
        format!("<w:tc><w:tcPr>{merge}</w:tcPr><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>")
    };
    let row = |n: usize| {
        let merge = if n.is_multiple_of(3) { "<w:vMerge w:val=\"restart\"/>" } else { "<w:vMerge/>" };
        format!("<w:tr>{}{}</w:tr>", cell(merge, n), cell("", n))
    };
    let rows: String = (0..12_000).map(row).collect();
    let table = format!(
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>{rows}</w:tbl><w:p/>"
    );
    survives("many rows", file("", "", &table), 15);
}
