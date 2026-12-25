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

/// A table of contents begins in one paragraph and ends in another.
#[test]
fn a_field_may_go_over_several_paragraphs() {
    let entry = |n: &str| field(&format!(" PAGEREF _Toc{n} \\h "), &t(n));
    let whole = field(" TOC \\o ", &format!("{}</w:p><w:p>{}</w:p><w:p>", entry("4"), entry("5")));
    let d = open(&format!("<w:p>{}{whole}{}</w:p><w:p>{}</w:p>", t("a"), t("b"), field(" PAGE ", "")));
    let story = d.snapshot().body();
    let paras = story.paras();
    let at = |n: usize, at: usize| Pos { para: paras[n].id, at };
    let all = story.fields();
    let names: Vec<_> = all.iter().map(|f| (f.name(), f.parts().arg().unwrap_or_default().to_string())).collect();
    let is = |name: &str, first: &str| (name.to_string(), first.to_string());
    assert_eq!(names, [is("PAGEREF", "_Toc4"), is("PAGEREF", "_Toc5"), is("TOC", ""), is("PAGE", "")]);
    assert_eq!((all[2].range.clone(), all[2].result.clone()), (at(0, 1)..at(2, 1), at(0, 4)..at(2, 0)));
    // Each paragraph alone knows what of it is its code.
    assert_eq!(paras[0].fields().iter().map(|f| f.name()).collect::<Vec<_>>(), ["PAGEREF"]);
    let begun = paras[0].fields_begun();
    assert_eq!(begun.iter().map(|f| f.name()).collect::<Vec<_>>(), ["PAGEREF", "TOC"]);
    assert_eq!((begun[1].range.clone(), begun[1].result.clone()), (1..paras[0].len(), 4..paras[0].len()));
    assert_eq!(paras.iter().map(|p| p.plain()).collect::<Vec<_>>(), ["a4", "5", "b", ""]);
}

#[test]
fn the_code_of_a_field_is_no_text() {
    let hyphen = "<w:r><w:noBreakHyphen/></w:r>";
    let plain = |xml: &str| {
        let d = open(&format!("<w:p>{xml}</w:p>"));
        let p = d.snapshot().body().paras()[0].clone();
        (p.plain(), p.fields().first().map(|f| f.code.clone()))
    };
    let code =
        |xml: &str| field("X", &t("9")).replacen("</w:instrText></w:r>", &format!("</w:instrText></w:r>{xml}"), 1);
    let is = |text: &str, code: &str| (text.to_string(), Some(code.to_string()));
    assert_eq!(plain(&(t("a") + &code(hyphen) + hyphen + &t("b"))), is("a9-b", "X-"));
    assert_eq!(plain(&code(&t("quoted"))), is("9", "Xquoted"));
    // One that does not even get to its result is no field.
    assert_eq!(
        plain(&(t("a") + "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>" + &t("b"))),
        ("ab".to_string(), None)
    );
}

#[test]
fn a_field_can_be_locked() {
    let locked = |xml: &str| {
        let d = open(&format!("<w:p>{xml}</w:p>"));
        d.snapshot().body().paras()[0].fields()[0].locked
    };
    let begin = "w:fldCharType=\"begin\"";
    let with = |attr: &str| field(" SEQ a ", &t("1")).replacen(begin, &format!("{begin} {attr}"), 1);
    assert_eq!([with(""), with("w:fldLock=\"1\""), with("w:fldLock=\"0\"")].map(|x| locked(&x)), [false, true, false]);
    let simple = |attr: &str| format!("<w:fldSimple w:instr=\" SEQ a \" {attr}>{}</w:fldSimple>", t("1"));
    assert_eq!([simple(""), simple("w:fldLock=\"true\"")].map(|x| locked(&x)), [false, true]);
}

#[test]
fn bookmarks_are_found_by_name() {
    let begin = |id: u32, name: &str| format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{name}\"/>");
    let end = |id: u32| format!("<w:bookmarkEnd w:id=\"{id}\"/>");
    let mark = |name: &str| begin(1, name) + &end(1);
    let cell = format!("<w:tbl><w:tr><w:tc><w:p>{}{}</w:p></w:tc></w:tr></w:tbl>", t("in a cell"), mark("Cell"));
    let d = open(&format!(
        "<w:p>{}{}</w:p>{}{}<w:p>{}{}{}</w:p>{}{cell}<w:p/>",
        t("one"),
        mark("A &amp; B"),
        mark("Between"),
        begin(2, "Long") + &begin(3, "Endless"),
        begin(4, "Word"),
        t("two"),
        end(4),
        end(2),
    ));
    let paras = d.snapshot().body().paras();
    let marks: std::collections::HashMap<String, std::ops::Range<Pos>> =
        bookmarks(&d.snapshot().body().blocks).into_iter().map(|(key, m)| (key, m.range)).collect();
    let at = |para: usize, from: usize, to: usize| {
        Pos { para: paras[para].id, at: from }..Pos { para: paras[para].id, at: to }
    };
    assert_eq!(
        (marks["a & b"].clone(), marks["between"].clone(), marks["cell"].clone()),
        (at(0, 3, 4), at(1, 0, 0), at(2, 9, 10))
    );
    assert_eq!((marks["word"].clone(), marks["long"].clone()), (at(1, 0, 4), at(1, 0, 5)));
    assert_eq!(marks["endless"], at(1, 0, 0).start..at(3, 0, 0).end);
}

/// Codes that are written as usual are read without a parser. It has to come to the same.
#[test]
fn a_code_is_the_same_however_it_is_written() {
    let code = "X \\t &quot;a &amp;amp; b&quot; &lt;c&gt; &#x2014;&#233; &apos;\t\n  d";
    let read = |head: &str, code: &str| {
        let xml = field("X", &t("9")).replace("<w:instrText xml:space=\"preserve\">X<", &format!("{head}{code}<"));
        let d = open(&format!("<w:p>{xml}</w:p>"));
        d.snapshot().body().fields().remove(0).code
    };
    let want = "X \\t \"a &amp; b\" <c> —é '\t\n  d";
    for head in ["<w:instrText xml:space=\"preserve\">", "<w:instrText>", "<w:instrText w:rsid=\"a>b\">"] {
        assert_eq!(read(head, code), want, "{head}");
    }
    // What is only said to be text is that as well.
    assert_eq!(read("<w:instrText>", "<![CDATA[a &amp; <b>]]>"), "a &amp; <b>");
}
