//! Small files that ask for a lot. None may take Write down, and with it every other open document.
use write_doc::{
    Document, Error, PageChange, Paper, Pos, Selection,
    format::Formats,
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

/// Texts that say what others say, so that each is twice as long as the one before, or that go on and on.
#[test]
fn references_to_references() {
    let field = |code: &str| {
        let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
        let code = format!("<w:r><w:instrText>{code}</w:instrText></w:r>");
        format!("{}{code}{}<w:r><w:t>x</w:t></w:r>{}", c("begin"), c("separate"), c("end"))
    };
    let named = |n: usize, text: &str| {
        format!("<w:p><w:bookmarkStart w:id=\"{n}\" w:name=\"b{n}\"/>{text}<w:bookmarkEnd w:id=\"{n}\"/></w:p>")
    };
    let chain = |long: usize, times: usize| {
        (0..long).map(|n| named(n, &field(&format!("REF b{}", n + 1)).repeat(times))).collect::<String>()
            + &named(long, "<w:r><w:t>end</w:t></w:r>")
    };
    let crowd = named(1, &field("SEQ a").repeat(10_000)) + &named(2, &field("REF b1"));
    for body in [chain(40, 2), chain(4_000, 1), crowd] {
        let p = package("", &[], &body);
        small(move || {
            let mut d = Document::open(&p.write().unwrap()).unwrap();
            let formats = Formats::new(d.snapshot());
            d.freshen(&formats, &|_| None, None).unwrap();
            let longest = d.snapshot().body().paras().iter().map(|p| p.len()).max();
            assert!(longest.unwrap() < 200_000, "{longest:?}");
        });
    }
}

#[test]
fn numbers_at_the_end_of_what_there_is() {
    let marks = "<w:p><w:bookmarkStart w:id=\"18446744073709551615\" w:name=\"_Toc18446744073709551615\"/>\
        <w:bookmarkEnd w:id=\"18446744073709551615\"/></w:p>";
    let toc = "<w:p><w:pPr><w:tabs><w:tab w:val=\"right\" w:pos=\"-2147483648\"/></w:tabs></w:pPr>\
        <w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>TOC \\o \\u \\t \"a,0,b,99999999999999999999\"</w:instrText></w:r>\
        <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>";
    let head = "<w:p><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr><w:r><w:t>One</w:t></w:r></w:p>";
    let end = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr>";
    let mut d = Document::open(&package("", &[], &format!("{marks}{toc}{head}{end}")).write().unwrap()).unwrap();
    let last = d.snapshot().body().blocks.last().unwrap().id();
    d.edit(None, |e| e.change_page(last, &[PageChange::Landscape(true)]).map(|()| None)).unwrap();
    let formats = Formats::new(d.snapshot());
    d.freshen(&formats, &|_| None, None).unwrap();
    let names: Vec<String> = d.snapshot().bookmarks().into_iter().map(|b| b.name).collect();
    assert_eq!(names, ["_Toc18446744073709551615", "_Toc200000001"]);
}
