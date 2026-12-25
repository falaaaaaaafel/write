//! What a file says must survive opening and saving, whether or not Write understands it.
use write_doc::{Document, Paper, model::*, package::Package, xml::parse_part};

/// A new document with this body in place of its own.
fn docx(body: &str) -> Vec<u8> {
    let blank = Document::new(Paper::A4).save().unwrap();
    let mut p = Package::read(&blank).unwrap();
    let ns = ["w", "r", "mc", "wp", "a", "pic", "w14", "m"]
        .map(|p| format!(" xmlns:{p}=\"{}\"", write_doc::xml::namespace(p).unwrap()))
        .concat();
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    p.write().unwrap()
}

fn body(bytes: &[u8]) -> String {
    let p = parse_part(Package::read(bytes).unwrap().get("word/document.xml").unwrap()).unwrap();
    p.slice(&p.root.get("w:body").unwrap().inner).to_string()
}

fn rewritten(xml: &str) -> String {
    body(&Document::open(&docx(xml)).unwrap().save_rewritten().unwrap())
}

/// Saves by both routes and expects the same XML back.
fn survives(xml: &str) {
    let bytes = docx(xml);
    let doc = Document::open(&bytes).unwrap();
    assert_eq!(body(&doc.save().unwrap()), xml);
    assert_eq!(rewritten(xml), xml);
}

#[test]
fn a_new_document_opens_again() {
    let doc = Document::open(&Document::new(Paper::Letter).save().unwrap()).unwrap();
    let snap = doc.snapshot();
    assert_eq!(snap.body().paras().len(), 1);
    assert!(snap.styles.get("style:Heading1").is_some());
    assert!(matches!(snap.body().blocks.last(), Some(Block::Section(s)) if s.xml.contains("12240")));
}

#[test]
fn runs_links_and_changes_survive() {
    survives(
        "<w:p w14:paraId=\"1A2B3C4D\"><w:pPr><w:pStyle w:val=\"Heading1\"/><w:jc w:val=\"center\"/></w:pPr>\
         <w:r><w:rPr><w:b/><w:color w:val=\"FF0000\"/></w:rPr><w:t xml:space=\"preserve\">Bold </w:t></w:r>\
         <w:hyperlink r:id=\"rId9\" w:history=\"1\"><w:r><w:t>link</w:t></w:r></w:hyperlink>\
         <w:ins w:id=\"1\" w:author=\"A\"><w:r><w:t>new</w:t></w:r></w:ins>\
         <w:del w:id=\"2\" w:author=\"A\"><w:r><w:delText>old</w:delText></w:r></w:del>\
         <w:bookmarkStart w:id=\"0\" w:name=\"here\"/><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t><w:br/><w:t>c &amp; d</w:t></w:r><w:bookmarkEnd w:id=\"0\"/></w:p>",
    );
}

#[test]
fn what_write_does_not_know_survives() {
    survives(
        "<w:p><w:r><w:rPr><w14:glow w14:rad=\"63500\"><w14:srgbClr w14:val=\"FF00FF\"/></w14:glow></w:rPr><w:t>glow</w:t></w:r>\
         <m:oMath><m:r><m:t>x+1</m:t></m:r></m:oMath></w:p><w:altChunk r:id=\"rId7\"/>\
         <mc:AlternateContent><mc:Choice Requires=\"w14\"><w:p/></mc:Choice><mc:Fallback/></mc:AlternateContent>\
         <w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr>",
    );
}

#[test]
fn tables_and_content_controls_survive() {
    survives(
        "<w:sdt><w:sdtPr><w:alias w:val=\"Box\"/></w:sdtPr><w:sdtContent><w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"0\" w:type=\"auto\"/></w:tblPr>\
         <w:tblGrid><w:gridCol w:w=\"4508\"/><w:gridCol w:w=\"4508\"/></w:tblGrid>\
         <w:tr w:rsidR=\"00AB\"><w:tblPrEx><w:jc w:val=\"left\"/></w:tblPrEx><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w=\"4508\" w:type=\"dxa\"/></w:tcPr>\
         <w:p><w:r><w:t>one</w:t></w:r></w:p></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl></w:sdtContent></w:sdt>\
         <w:p><w:sdt><w:sdtPr><w:id w:val=\"5\"/></w:sdtPr><w:sdtContent><w:r><w:t>inline</w:t></w:r></w:sdtContent></w:sdt></w:p>",
    );
}

#[test]
fn what_does_not_belong_there_survives_in_its_place() {
    survives(
        "<w:tbl><w:tblPr><w:jc w:val=\"left\"/></w:tblPr><w:tblPr><w:jc w:val=\"right\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"4000\"/></w:tblGrid><w:tr>a &amp; b<w:tc><w:p/></w:tc></w:tr></w:tbl>",
    );
}

#[test]
fn neighbouring_equal_objects_stay_separate() {
    survives("<w:p><w:r><w:drawing/><w:drawing/><w:cr/><w:cr/></w:r></w:p>");
    let doc = Document::open(&docx("<w:p><w:r><w:cr/><w:cr/><w:t>\u{FFFC}</w:t></w:r></w:p>")).unwrap();
    assert_eq!(doc.snapshot().body().paras()[0].runs.len(), 3);
}

#[test]
fn space_is_read_as_word_reads_it() {
    let doc = Document::open(&docx(
        "<w:p><w:r><w:t> trimmed </w:t></w:r><w:r><w:t xml:space=\"preserve\"> kept </w:t></w:r></w:p>",
    ))
    .unwrap();
    assert_eq!(doc.snapshot().body().paras()[0].text, "trimmed kept ");
    // Some programs say it once for the whole part.
    let mut p = Package::read(&docx("<w:p><w:r><w:t> all </w:t></w:r></w:p>")).unwrap();
    let xml = String::from_utf8(p.get("word/document.xml").unwrap().to_vec()).unwrap();
    p.set("word/document.xml", xml.replace("<w:document", "<w:document xml:space=\"preserve\"").into_bytes());
    let doc = Document::open(&p.write().unwrap()).unwrap();
    assert_eq!(doc.snapshot().body().paras()[0].text, " all ");
}

#[test]
fn an_unedited_save_changes_no_part() {
    let bytes =
        docx("<w:p  ><w:proofErr w:type=\"spellStart\"/><w:r ><w:t>odd   spacing</w:t></w:r></w:p><!-- a comment -->");
    let (a, b) =
        (Package::read(&bytes).unwrap(), Package::read(&Document::open(&bytes).unwrap().save().unwrap()).unwrap());
    for n in a.names() {
        assert_eq!(a.get(n), b.get(n), "{n}");
    }
}
