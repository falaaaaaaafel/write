//! What a PDF file says to programs that read it out: headings, lists, tables, links and pictures.
mod util;
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeMap;
use util::*;
use write_doc::{Wrapping, package::Package};
use write_session::{NewPicture, PdfWishes, Session};

/// The text of each marked piece of each page, by its number there.
fn marked(d: &Document) -> BTreeMap<(ObjectId, i64), String> {
    let mut out = BTreeMap::new();
    for page in d.get_pages().into_values() {
        let fonts = d.get_page_fonts(page).unwrap();
        let encodings: BTreeMap<_, _> = fonts.into_iter().map(|(n, f)| (n, f.get_font_encoding(d).unwrap())).collect();
        let (mut open, mut font): (Vec<Option<i64>>, _) = (vec![], vec![]);
        for op in d.get_and_decode_page_content(page).unwrap().operations {
            match op.operator.as_str() {
                "BDC" | "BMC" => {
                    let props = op.operands.get(1).and_then(|p| p.as_dict().ok());
                    let instead = props.and_then(|p| p.get(b"ActualText").ok()).map(lopdf::decode_text_string);
                    let id = op.operands.get(1).and_then(|p| p.as_dict().ok()).and_then(|p| p.get(b"MCID").ok());
                    let id = id.map(|i| i.as_i64().unwrap());
                    if let Some(id) = id {
                        let text = out.entry((page, id)).or_insert_with(String::new);
                        text.extend(instead.map(|t| t.unwrap()));
                    }
                    open.push(id);
                }
                "EMC" => drop(open.pop().unwrap()),
                "Tf" => font = op.operands[0].as_name().unwrap().to_vec(),
                "Tj" | "TJ" => {
                    let Some(id) = open.iter().rev().find_map(|i| *i) else { continue };
                    let text = out.get_mut(&(page, id)).unwrap();
                    let parts = op.operands.iter().flat_map(|o| o.as_array().cloned().unwrap_or(vec![o.clone()]));
                    for part in parts.filter(|p| p.as_str().is_ok()) {
                        text.push_str(&Document::decode_text(&encodings[&font], part.as_str().unwrap()).unwrap());
                    }
                }
                _ => {}
            }
        }
        assert!(open.is_empty(), "a mark is not closed");
    }
    out
}

/// The structure of a file such as `H1{Title} P{See Link{our page}}`.
fn told(d: &Document) -> String {
    let texts = marked(d);
    let root = d.catalog().unwrap().get(b"StructTreeRoot").unwrap();
    let root = d.dereference(root).unwrap().1.as_dict().unwrap();
    let mut seen = 0;
    let out = kids(d, root, None, &texts, &mut seen);
    assert_eq!(seen, texts.len(), "all marks are in the structure, once: {out}");
    out.strip_prefix("Document{").unwrap().strip_suffix('}').unwrap().to_string()
}

fn kids(
    d: &Document,
    e: &Dictionary,
    page: Option<ObjectId>,
    texts: &BTreeMap<(ObjectId, i64), String>,
    seen: &mut usize,
) -> String {
    let page = e.get(b"Pg").and_then(Object::as_reference).ok().or(page);
    let Ok(k) = e.get(b"K") else { return String::new() };
    let k = d.dereference(k).unwrap().1;
    let all = k.as_array().cloned().unwrap_or_else(|_| vec![k.clone()]);
    let mut out: Vec<String> = vec![];
    for kid in &all {
        let kid = d.dereference(kid).unwrap().1;
        if let Ok(id) = kid.as_i64() {
            *seen += 1;
            out.push(texts[&(page.unwrap(), id)].clone());
            continue;
        }
        let kid = kid.as_dict().unwrap();
        if let Ok(id) = kid.get(b"MCID") {
            *seen += 1;
            let on = kid.get(b"Pg").and_then(Object::as_reference).ok().or(page).unwrap();
            out.push(texts[&(on, id.as_i64().unwrap())].clone());
        } else if kid.get(b"Obj").is_ok() {
            out.push("@".into());
        } else {
            let mut name = String::from_utf8(kid.get(b"S").unwrap().as_name().unwrap().to_vec()).unwrap();
            if let Ok(alt) = kid.get(b"Alt") {
                name += &format!("({})", lopdf::decode_text_string(alt).unwrap());
            }
            for key in ["RowSpan", "ColSpan"] {
                let Ok(a) = kid.get(b"A") else { continue };
                let a = d.dereference(a).unwrap().1;
                for a in a.as_array().cloned().unwrap_or_else(|_| vec![a.clone()]) {
                    if let Ok(n) = a.as_dict().unwrap().get(key.as_bytes()) {
                        name += &format!("({key} {})", n.as_i64().unwrap());
                    }
                }
            }
            out.push(format!("{name}{{{}}}", kids(d, kid, page, texts, seen)));
        }
    }
    let mut text = String::new();
    for o in out.iter().filter(|o| !o.is_empty()) {
        let apart = o.ends_with('}') || text.ends_with('}') || o == "@";
        text += if apart && !text.is_empty() && !text.ends_with(' ') { " " } else { "" };
        text += o;
    }
    text.trim().into()
}

fn plain(s: &mut Session) -> Document {
    Document::load_mem(&s.pdf(PdfWishes::default()).make().unwrap().bytes).unwrap()
}

fn structure(body: &str) -> String {
    told(&plain(&mut open(body)))
}

const NEXT_PAGE: &str = "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>";

fn styled(props: &str, text: &str) -> String {
    format!("<w:p><w:pPr>{props}</w:pPr><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

#[test]
fn headings_text_and_links() {
    let link = "<w:r><w:t xml:space=\"preserve\">See </w:t></w:r><w:fldSimple w:instr=\"HYPERLINK &quot;https://example.org&quot;\"><w:r><w:t xml:space=\"preserve\">our </w:t></w:r><w:r><w:rPr><w:u w:val=\"single\"/></w:rPr><w:t>page</w:t></w:r></w:fldSimple><w:r><w:t>.</w:t></w:r>";
    let body = styled("<w:outlineLvl w:val=\"0\"/>", "Title")
        + "<w:p/>"
        + &styled("<w:outlineLvl w:val=\"1\"/>", "Part")
        + &format!("<w:p>{link}</w:p>")
        // A line under the letters and a colour behind them are not read out.
        + &styled("<w:shd w:val=\"clear\" w:fill=\"FFFF00\"/><w:pBdr><w:top w:val=\"single\" w:sz=\"4\" w:color=\"0000FF\"/></w:pBdr>", "In colour");
    assert_eq!(structure(&body), "H1{Title} H2{Part} P{See Link{our page @} .} P{In colour}");
}

#[test]
fn a_paragraph_that_goes_on_over_the_page_is_one() {
    let long = "word ".repeat(1200);
    let told = structure(&p(&long));
    assert_eq!(told.matches("P{").count(), 1);
    assert_eq!(told.matches("word").count(), 1200);
}

#[test]
fn lists() {
    let item = |num: usize, level: usize, text: &str| {
        styled(&format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{num}\"/></w:numPr>"), text)
    };
    let s = open(
        &[&item(1, 0, "One"), &item(1, 1, "Inside"), &item(1, 0, "Two"), &p("Between"), &item(1, 0, "Three")]
            .map(String::as_str)
            .concat(),
    );
    let mut p = Package::read(&s.draft().save().unwrap()).unwrap();
    let list = String::from_utf8(p.get("word/numbering1.xml").unwrap().to_vec()).unwrap();
    let inner = "<w:lvl w:ilvl=\"1\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"-\"/></w:lvl></w:abstractNum>";
    p.set("word/numbering1.xml", list.replace("</w:abstractNum>", inner).into_bytes());
    let mut s = Session::of(write_doc::Document::open(&p.write().unwrap()).unwrap(), fonts());
    assert_eq!(
        told(&plain(&mut s)),
        "L{LI{Lbl{1.} LBody{One L{LI{Lbl{•} LBody{Inside}}}}} LI{Lbl{2.} LBody{Two}}} P{Between} L{LI{Lbl{3.} LBody{Three}}}"
    );
}

#[test]
fn tables() {
    let head = |t: String| t.replacen("<w:tr>", "<w:tr><w:trPr><w:tblHeader/></w:trPr>", 1);
    assert_eq!(
        structure(&head(table_of("Name | 2:Rest / v:a | b | c / ^ | d | "))),
        "Table{TR{TH{P{Name}} TH(ColSpan 2){P{Rest}}} TR{TD(RowSpan 2){P{a}} TD{P{b}} TD{P{c}}} TR{TD{P{d}} TD{}}}"
    );
    // The first row is there again on the next page, but is read out once.
    let rows: Vec<String> = (0..70).map(|n| format!("r{n} | x")).collect();
    let told = structure(&head(table_of(&format!("Head | too / {}", rows.join(" / ")))));
    assert_eq!((told.matches("Head").count(), told.matches("TR{").count()), (1, 71));
    assert!(told.contains("TR{TD{P{r69}} TD{P{x}}}"), "{told}");
}

#[test]
fn only_the_rows_on_the_pages_that_were_asked_for() {
    let rows: Vec<String> = (0..70).map(|n| format!("r{n} | x")).collect();
    let mut s = open(&(p("Before") + &table_of(&rows.join(" / ")) + &p("After")));
    let made = s.pdf(PdfWishes { pages: 1..2, ..Default::default() }).make().unwrap();
    let told = told(&Document::load_mem(&made.bytes).unwrap());
    assert!(told.starts_with("Table{TR{") && told.ends_with("P{After}"), "{told}");
    assert!(!told.contains("TR{}") && !told.contains("{r1}") && told.contains("{r69}"), "{told}");
}

#[test]
fn pictures() {
    let mut s = open(&p("Text"));
    s.insert_pictures(&[NewPicture::of(png_bytes(40, 40)).unwrap()]).unwrap();
    s.describe_picture("A black square").unwrap();
    assert_eq!(told(&plain(&mut s)), "P{Figure(A black square){} Text}");
    s.wrap_picture(Wrapping::Square).unwrap();
    assert_eq!(told(&plain(&mut s)), "P{Figure(A black square){} Text}");
}

#[test]
fn text_in_a_shape_comes_after_its_paragraph() {
    let shape = text_in_shape(&p("In the box"));
    let text = "<w:r><w:t>Around it</w:t></w:r>";
    let body = format!("<w:p>{shape}{text}</w:p>") + &p("After");
    assert_eq!(structure(&body), "P{Around it} P{In the box} P{After}");
    let body = body.replace("name=\"x\"", "name=\"x\" descr=\"A red box\"");
    assert_eq!(structure(&body), "P{Figure(A red box){} Around it} P{In the box} P{After}");
}

#[test]
fn notes_come_after_the_text_that_refers_to_them() {
    let s = open(&(p("One") + &p("Two") + NEXT_PAGE + &p("Three")));
    let mut s = with_notes(&s, "One", |kind| format!("My {kind}</w:t></w:r><w:r><w:t>"));
    assert_eq!(told(&plain(&mut s)), "P{One1i} Note{P{My footnote}} P{Two} P{Three} Note{P{My endnote}}");
}

/// Adds a footnote and an endnote after some text. `says` gives what is in them.
fn with_notes(s: &Session, after: &str, says: impl Fn(&str) -> String) -> Session {
    changed(s, "word/document.xml", |xml, p| {
        for kind in ["footnote", "endnote"] {
            let says = says(kind);
            let xml = format!(
                "<w:{kind}s xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:{kind} w:id=\"2\"><w:p><w:r><w:t>{says}</w:t></w:r></w:p></w:{kind}></w:{kind}s>"
            );
            let content = format!("application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}s+xml");
            let part = p.add_part(&format!("word/{kind}s"), "xml", &content, xml.into_bytes()).unwrap();
            p.add_rel("word/document.xml", &format!("{kind}s"), &part, false).unwrap();
        }
        let after = format!("{after}</w:t></w:r>");
        let refer = "<w:r><w:footnoteReference w:id=\"2\"/></w:r><w:r><w:endnoteReference w:id=\"2\"/></w:r>";
        xml.replace(&after, &(after.clone() + refer))
    })
}

/// Word cannot make such a file, but others can.
#[test]
fn a_note_that_refers_to_itself_is_told_once() {
    let refer = |kind: &str| format!("My {kind}</w:t></w:r><w:r><w:{kind}Reference w:id=\"2\"/></w:r><w:r><w:t>");
    let told = told(&plain(&mut with_notes(&open(&p("One")), "One", refer)));
    assert_eq!((told.matches("My footnote").count(), told.matches("My endnote").count()), (1, 1), "{told}");
}

/// The number is a part of the paragraph, and what comes after it may be a tab, a space or nothing.
#[test]
fn numbers_are_apart_from_the_text() {
    let item = "<w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr>";
    let list = open(&p("Plant early").replace("<w:p>", &format!("<w:p>{item}")));
    let after = |s: &Session, suff: &str| {
        changed(s, "word/numbering1.xml", |xml, _| {
            let new = format!("<w:suff w:val=\"{suff}\"/><w:lvlText");
            xml.replace("<w:lvlText", &new)
        })
    };
    let heading = item.replace("</w:pPr>", "<w:outlineLvl w:val=\"0\"/></w:pPr>");
    let heading = open(&p("Plant early").replace("<w:p>", &format!("<w:p>{heading}")));
    for suff in ["tab", "space", "nothing"] {
        assert_eq!(told(&plain(&mut after(&list, suff))), "L{LI{Lbl{1.} LBody{Plant early}}}", "{suff}");
        let apart = if suff == "nothing" { "" } else { " " };
        assert_eq!(told(&plain(&mut after(&heading, suff))), format!("H1{{1.{apart}Plant early}}"), "{suff}");
    }
}

#[test]
fn boxes_that_say_the_same_are_all_told() {
    let shape = text_in_shape(&p("Approved: Yes"));
    let one =
        format!("<w:p>{shape}<w:r><w:t>First</w:t></w:r></w:p><w:p>{shape}{shape}<w:r><w:t>Second</w:t></w:r></w:p>");
    let yes = "P{Approved: Yes}";
    assert_eq!(structure(&one), format!("P{{First}} {yes} P{{Second}} {yes} {yes}"));
}

/// Text that runs from right to left is told in the order in which it is read.
#[test]
fn text_in_both_directions_is_told_in_order() {
    let run = |props: &str, t: &str| format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    let words = [
        run("<w:rtl/>", "אחת "),
        run("", "Latin"),
        run("<w:rtl/>", " שתיים "),
        run("", "Second one"),
        run("<w:rtl/>", " שלוש"),
    ];
    let body = |props: &str| format!("<w:p><w:pPr>{props}</w:pPr>{}</w:p>", words.concat());
    for props in ["<w:bidi/>", ""] {
        assert_eq!(structure(&body(props)), "P{אחת Latin שתיים Second one שלוש}", "{props}");
    }
}

#[test]
fn tabs_and_line_breaks_keep_words_apart() {
    let body = p("Name").replace("</w:r></w:p>", "<w:tab/><w:t>Value</w:t><w:br/><w:t>after it</w:t></w:r></w:p>");
    assert_eq!(structure(&body), "P{Name Value after it}");
}

/// Rows may begin later than others or end sooner.
/// The dots in a table of contents can be copied, but nobody wants to hear them.
#[test]
fn what_fills_the_space_before_a_stop_is_not_told() {
    let stop = "<w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"2000\"/></w:tabs>";
    let line = format!("<w:p><w:pPr>{stop}</w:pPr><w:r><w:t>Coast</w:t></w:r><w:r><w:tab/><w:t>12</w:t></w:r></w:p>");
    assert_eq!(structure(&line), "P{Coast 12}");
    let d = plain(&mut open(&line));
    let all = d.extract_text(&[1]).unwrap();
    assert!(all.contains("............") && all.contains("Coast 12"), "{all}");
    let archive = open(&line).pdf(PdfWishes { archive: true, ..Default::default() }).make().unwrap();
    assert_eq!(archive.not_archive, None);
}

#[test]
fn rows_with_a_part_of_the_columns() {
    let body = table_of("Region | Q1 | Q2 / x | y / z");
    let late = |xml: String| {
        let (first, rest) = xml.split_once("</w:tr><w:tr>").unwrap();
        format!("{first}</w:tr><w:tr><w:trPr><w:gridBefore w:val=\"1\"/></w:trPr>{rest}")
    };
    assert_eq!(
        structure(&late(body)),
        "Table{TR{TD{P{Region}} TD{P{Q1}} TD{P{Q2}}} TR{TD{} TD{P{x}} TD{P{y}}} TR{TD{P{z}} TD(ColSpan 2){}}}"
    );
}

/// The letters of such a font are only drawn, so what they say has to be written beside them.
#[test]
fn text_in_a_font_that_is_not_in_the_file_is_told() {
    let two = p("First words")
        .replace("<w:r>", "<w:r><w:t xml:space=\"preserve\">The </w:t></w:r><w:r><w:rPr><w:b/></w:rPr>");
    let (_folder, fonts) = licensed(2);
    assert_eq!(told(&plain(&mut Session::of(document(&two), fonts))), "P{The First words}");
}

#[test]
fn headers_are_not_read_out() {
    let mut s = open(&p("Text"));
    s.enter_margin(0, false).unwrap();
    s.input("At the top").unwrap();
    s.leave_margin().unwrap();
    let d = plain(&mut s);
    assert!(d.extract_text(&[1]).unwrap().contains("At the top"));
    assert_eq!(told(&d), "P{Text}");
}
