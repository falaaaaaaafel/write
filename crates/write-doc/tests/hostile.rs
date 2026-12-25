//! Small files that ask for a lot. None may take Write down, and with it every other open document.
use write_doc::{
    Document, Error, Paper, Pos, Selection,
    numbering::number,
    package::Package,
    xml::{namespace, parse_part},
};

fn package(styles: &str, parts: &[(&str, &str, &str)], body: &str) -> Package {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    p.set("word/styles.xml", format!("<w:styles{ns}>{styles}</w:styles>").into_bytes());
    let mut rels = String::from_utf8(p.get("word/_rels/document.xml.rels").unwrap().to_vec()).unwrap();
    for (n, (name, kind, xml)) in parts.iter().enumerate() {
        if !xml.is_empty() {
            p.set(&format!("word/{name}"), xml.replacen('>', &format!("{ns}>"), 1).into_bytes());
        }
        let base = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let link = format!("<Relationship Id=\"rIdH{n}\" Type=\"{base}/{kind}\" Target=\"{name}\"/></Relationships>");
        rels = rels.replace("</Relationships>", &link);
    }
    p.set("word/_rels/document.xml.rels", rels.into_bytes());
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    p
}

fn small<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(2 << 20).spawn(f).unwrap().join().unwrap()
}

#[test]
fn numbers_stay_short() {
    let all = "none decimal decimalZero upperRoman lowerRoman upperLetter lowerLetter ordinal numberInDash \
               decimalEnclosedCircle arabicAbjad arabicAlpha hebrew1 hebrew2 hindiNumbers hindiConsonants thaiLetters \
               thaiCounting cardinalText ordinalText vietnameseCounting koreanLegal chineseCountingThousand \
               japaneseLegal chicago 0000000000000000000000000000000000000000000000000 anything";
    for format in all.split_whitespace() {
        for n in [i32::MIN, -1, 0, 1, 77, 32_767, 1_000_000, i32::MAX] {
            assert!(number(n, format).chars().count() < 200, "{n} as {format}");
        }
    }
    assert_eq!((number(1, "chicago"), number(6, "chicago")), ("*".into(), "††".into()));
}

#[test]
fn too_many_elements_or_names() {
    let many = |n: usize| format!("<a>{}</a>", "<b/>".repeat(n));
    assert!(parse_part(many(100_000).as_bytes()).is_ok());
    assert!(matches!(parse_part(many(10_000_001).as_bytes()), Err(Error::TooLarge)));
    let names = |n: usize| format!("<a{}/>", (0..n).map(|i| format!(" xmlns:n{i}=\"u{i}\"")).collect::<String>());
    assert!(parse_part(names(200).as_bytes()).is_ok());
    assert!(matches!(parse_part(names(1_001).as_bytes()), Err(Error::TooLarge)));
}

#[test]
fn one_header_under_two_names() {
    let header = "<w:hdr><w:p/></w:hdr>";
    let p = package("", &[("h1.xml", "header", header), ("H1.xml", "header", "")], "<w:p/>");
    let doc = Document::open(&p.write().unwrap()).unwrap();
    assert_eq!(doc.snapshot().stories.len(), 2);
}

#[test]
fn styles_that_lead_to_each_other_forever() {
    let chain: String = (0..20_000)
        .map(|i| {
            format!(
                "<w:style w:type=\"paragraph\" w:styleId=\"S{i}\"><w:name w:val=\"s{i}\"/><w:basedOn w:val=\"S{}\"/></w:style>",
                i + 1
            )
        })
        .collect();
    let body = "<w:p><w:pPr><w:pStyle w:val=\"S0\"/></w:pPr><w:r><w:t>text</w:t></w:r></w:p><w:p/>";
    let from = package(&chain, &[], body).write().unwrap();
    let pasted = small(move || {
        let from = Document::open(&from).unwrap();
        let ids: Vec<_> = from.snapshot().body().paras().iter().map(|p| p.id).collect();
        let all = Selection { anchor: Pos { para: ids[0], at: 0 }, head: Pos { para: ids[1], at: 0 } };
        let clip = from.copy(all).unwrap();
        let mut to = Document::new(Paper::A4);
        let at = Pos { para: to.snapshot().body().paras()[0].id, at: 0 };
        to.edit(None, |e| e.paste(at, &clip).map(|p| Some(Selection::caret(p)))).unwrap();
        to.snapshot().body().paras()[0].plain().to_string()
    });
    assert_eq!(pasted, "text");
}

#[test]
fn definitions_with_one_name_stay_apart_and_in_order() {
    let twice = "<w:style w:styleId=\"A\" w:type=\"paragraph\"><w:name w:val=\"one\"/></w:style>\
                 <w:style w:styleId=\"A\" w:type=\"paragraph\"><w:name w:val=\"two\"/></w:style>\
                 <w:style w:styleId=\"A+\" w:type=\"paragraph\"><w:name w:val=\"three\"/></w:style>\
                 <w:style w:styleId=\"A\" w:type=\"paragraph\"><w:name w:val=\"four\"/></w:style>";
    let doc = Document::open(&package(twice, &[], "<w:p/>").write().unwrap()).unwrap();
    let names: Vec<_> =
        doc.snapshot().styles.keys().map(|k| doc.snapshot().styles.get(k).unwrap().to_string()).collect();
    let order = ["one", "two", "three", "four"];
    assert_eq!(names.len(), 4);
    assert!(names.iter().zip(order).all(|(n, o)| n.contains(o)), "{names:?}");
    let again = Package::read(&doc.save_rewritten().unwrap()).unwrap();
    let text = String::from_utf8(again.get("word/styles.xml").unwrap().to_vec()).unwrap();
    assert!(text.contains(twice), "{text}");
}
