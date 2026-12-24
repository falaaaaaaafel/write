//! Links, fields and bookmarks, the way Word writes them.
use write_doc::{
    Document, Paper, Pos,
    field::{LinkTo, bookmarks},
    package::Package,
    xml::namespace,
};

fn open(body: &str) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    let rels = String::from_utf8(p.get("word/_rels/document.xml.rels").unwrap().to_vec()).unwrap();
    let link = |id: &str, to: &str| {
        format!(
            "<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{to}\" TargetMode=\"External\"/>"
        )
    };
    let more = link("L1", "https://example.org/a?b=1&amp;c=2") + &link("L2", "#here") + "</Relationships>";
    p.set("word/_rels/document.xml.rels", rels.replace("</Relationships>", &more).into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

fn t(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

fn field(code: &str, result: &str) -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = code.replace('"', "&quot;");
    format!(
        "{}<w:r><w:instrText xml:space=\"preserve\">{code}</w:instrText></w:r>{}{result}{}",
        c("begin"),
        c("separate"),
        c("end")
    )
}

/// The text of each link in the first paragraph and where it leads: `#name` or an address.
fn links(xml: &str) -> Vec<(String, String)> {
    let d = open(&format!("<w:p>{xml}</w:p>"));
    let snap = d.snapshot();
    let p = snap.body().paras()[0];
    let to = |to: LinkTo| match to {
        LinkTo::Address(a) => a,
        LinkTo::Bookmark(b) => format!("#{b}"),
    };
    snap.links(&snap.body().part, p).into_iter().map(|l| (p.plain_in(l.range), to(l.to))).collect()
}

#[test]
fn links_lead_somewhere() {
    let link = |attrs: &str, text: &str| format!("<w:hyperlink {attrs}>{}</w:hyperlink>", t(text));
    let one = |xml: &str| {
        let mut all = links(&(t("before ") + xml + &t(" after")));
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    };
    let is = |text: &str, to: &str| (text.to_string(), to.to_string());
    assert_eq!(one(&link("r:id=\"L1\"", "web")), is("web", "https://example.org/a?b=1&c=2"));
    assert_eq!(one(&link("r:id=\"L1\" w:anchor=\"part\"", "web")), is("web", "https://example.org/a?b=1&c=2#part"));
    assert_eq!(one(&link("w:anchor=\"_Toc1\"", "place")), is("place", "#_Toc1"));
    assert_eq!(one(&link("r:id=\"L2\"", "place")), is("place", "#here"));
    assert_eq!(
        one(&field(" HYPERLINK \"mailto:a@example.org\" \\o \"Write to us\" ", &t("mail"))),
        is("mail", "mailto:a@example.org")
    );
    assert_eq!(one(&field(" HYPERLINK \\l \"_Ref9\" ", &t("place"))), is("place", "#_Ref9"));
    assert_eq!(
        one(&field(" HYPERLINK \"https://example.org\" \\l \"x\"", &t("both"))),
        is("both", "https://example.org#x")
    );
    assert_eq!(one(&field(" REF _Ref7 \\h ", &t("Figure 1"))), is("Figure 1", "#_Ref7"));
    // An entry of a table of contents has a link with a link in it.
    assert_eq!(
        one(&link("w:anchor=\"_Toc1\"", "Title ")
            .replace("</w:hyperlink>", &(field(" PAGEREF _Toc1 \\h ", &t("7")) + "</w:hyperlink>"))),
        is("Title 7", "#_Toc1")
    );
    // These lead nowhere.
    for xml in [
        link("r:id=\"none\"", "x"),
        link("", "x"),
        field(" REF _Ref7 ", &t("x")),
        field(" PAGE ", &t("x")),
        link("w:anchor=\"a\"", ""),
    ] {
        assert_eq!(links(&xml), [], "{xml}");
    }
}

#[test]
fn fields_may_be_inside_others() {
    let d = open(&format!("<w:p>{}</w:p>", field(" IF ", &(t("a") + &field(" PAGE ", &t("7")) + &t("b")))));
    let p = d.snapshot().body().paras()[0].clone();
    let all: Vec<_> = p.fields().iter().map(|f| (f.name(), p.plain_in(f.result.clone()))).collect();
    assert_eq!(all, [("PAGE".into(), "7".into()), ("IF".into(), "a7b".to_string())]);
    assert_eq!(p.fields()[1].range, 0..p.len());
}

#[test]
fn bookmarks_are_found_by_name() {
    let mark = |name: &str| format!("<w:bookmarkStart w:id=\"1\" w:name=\"{name}\"/><w:bookmarkEnd w:id=\"1\"/>");
    let cell = format!("<w:tbl><w:tr><w:tc><w:p>{}{}</w:p></w:tc></w:tr></w:tbl>", t("in a cell"), mark("Cell"));
    let d = open(&format!(
        "<w:p>{}{}</w:p>{}<w:p>{}</w:p>{cell}<w:p/>",
        t("one"),
        mark("A &amp; B"),
        mark("Between"),
        t("two")
    ));
    let paras = d.snapshot().body().paras();
    let marks = bookmarks(&d.snapshot().body().blocks);
    let at = |para: usize, at| Pos { para: paras[para].id, at };
    assert_eq!((marks["a & b"], marks["between"], marks["cell"]), (at(0, 3), at(1, 0), at(2, 9)));
}
