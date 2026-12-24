//! PDF files, read back the way another program does.
mod util;
use hayro::{RenderSettings, hayro_interpret::InterpreterSettings, hayro_syntax::Pdf, vello_cpu::Pixmap};
use lopdf::{Dictionary, Document, Object};
use util::*;
use write_doc::package::Package;
use write_session::{NewPicture, PdfWishes, Session};

fn made(s: &Session, wishes: PdfWishes) -> Document {
    Document::load_mem(&s.pdf(wishes).make().unwrap().bytes).unwrap()
}

fn plain(s: &Session) -> Document {
    made(s, PdfWishes::default())
}

fn text(d: &Document, page: u32) -> String {
    d.extract_text(&[page]).unwrap().trim_end().to_string()
}

fn page(d: &Document, n: u32) -> &Dictionary {
    d.get_dictionary(d.get_pages()[&n]).unwrap()
}

fn numbers(o: &Object) -> Vec<f32> {
    o.as_array().unwrap().iter().map(|n| n.as_float().unwrap().round()).collect()
}

/// How the first page looks, with two pixels for each point.
struct Seen(Pixmap);

fn seen(s: &Session) -> Seen {
    let pdf = Pdf::new(s.pdf(PdfWishes::default()).make().unwrap().bytes).unwrap();
    let mut all =
        hayro::render_pdf(&pdf, 2.0, InterpreterSettings::default(), &RenderSettings::default(), Some(0..=0)).unwrap();
    Seen(all.remove(0))
}

impl Seen {
    /// The colour at a place on the page, in points.
    fn at(&self, x: f32, y: f32) -> &'static str {
        let p = self.0.sample((x * 2.0) as u16, (y * 2.0) as u16);
        let near = |a: u8, b: u8| a.abs_diff(b) < 40;
        let known = [
            ("white", (255, 255, 255)),
            ("black", (0, 0, 0)),
            ("red", (255, 0, 0)),
            ("green", (0, 255, 0)),
            ("blue", (0, 0, 255)),
            ("yellow", (255, 255, 0)),
        ];
        known.iter().find(|(_, c)| near(p.r, c.0) && near(p.g, c.1) && near(p.b, c.2)).map_or("another", |k| k.0)
    }
    fn all(&self, places: &[(f32, f32)]) -> Vec<&'static str> {
        places.iter().map(|(x, y)| self.at(*x, *y)).collect()
    }
}

/// The same document after something in its XML was replaced.
fn with(s: &Session, from: &str, to: &str) -> Session {
    changed(s, "word/document.xml", |xml, _| {
        assert!(xml.contains(from), "{from} is not in {xml}");
        xml.replace(from, to)
    })
}

const NEXT_PAGE: &str = "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>";

#[test]
fn a_page_has_the_size_and_the_text_of_the_document() {
    let s = open(&(p("Hello there, world") + NEXT_PAGE + &p("And on")));
    let d = plain(&s);
    assert_eq!(d.get_pages().len(), 2);
    assert_eq!(numbers(page(&d, 1).get(b"MediaBox").unwrap()), [0.0, 0.0, 595.0, 842.0]);
    assert_eq!(text(&d, 1), "Hello there, world");
    assert_eq!(text(&d, 2), "And on");
}

/// Letters are as in the text, whatever they look like.
#[test]
fn text_that_is_shown_in_another_way_can_be_copied() {
    let field = |code: &str| format!("<w:fldSimple w:instr=\"{code}\"><w:r><w:t>?</w:t></w:r></w:fldSimple>");
    let run =
        |props: &str, text: &str| format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
    let s = open(&format!(
        "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr>{}</w:p>\
         <w:p>{}{}{}</w:p><w:p>{}{}</w:p><w:p>{}{}{}</w:p>",
        run("", "First"),
        run("", "Page "),
        field("PAGE"),
        run("", " of 1"),
        run("<w:caps/>", "straße "),
        run("<w:b/><w:i/><w:w w:val=\"150\"/>", "wide"),
        run("", "co"),
        "<w:r><w:noBreakHyphen/></w:r>",
        run("", "op"),
    ));
    let said: String = text(&plain(&s), 1).split_whitespace().collect();
    assert_eq!(said, "1.FirstPage1of1STRASSEwideco-op");
}

#[test]
fn colours_and_lines() {
    let line =
        |side: &str, style: &str| format!("<w:{side} w:val=\"{style}\" w:sz=\"24\" w:space=\"0\" w:color=\"0000FF\"/>");
    let para = |props: &str| {
        format!(
            "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"800\" w:lineRule=\"exact\"/>{props}</w:pPr></w:p>"
        )
    };
    let s = open(
        &[
            para("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"FFFF00\"/>"),
            para(&format!("<w:pBdr>{}</w:pBdr>", line("top", "single"))),
            para(&format!("<w:pBdr>{}</w:pBdr>", line("top", "dashed"))),
            para(&format!("<w:pBdr>{}</w:pBdr>", line("top", "double"))),
            para(&format!("<w:pBdr>{}</w:pBdr>", line("top", "wave"))),
        ]
        .concat(),
    );
    let page = seen(&s);
    assert_eq!(page.all(&[(100.0, 73.0), (300.0, 110.0), (60.0, 90.0)]), ["yellow", "yellow", "white"]);
    // How much of a stretch is drawn on, half a point after the other down the page.
    let part = |y: f32| (0..200).filter(|x| page.at(80.0 + *x as f32, y) == "blue").count();
    let down = |x: f32, y: f32| -> Vec<&str> {
        let mut all: Vec<_> = (0..40).map(|d| page.at(x, y - 10.0 + d as f32 / 2.0)).collect();
        all.retain(|c| ["blue", "white"].contains(c));
        all.dedup();
        all
    };
    let line = |y: f32| (0..20).map(|d| y - 5.0 + d as f32 / 2.0).max_by_key(|y| part(*y)).unwrap();
    let (single, dashed, double, wave) = (line(112.0), line(152.0), line(192.0), line(242.0));
    assert_eq!(part(single), 200);
    assert!((100..140).contains(&part(dashed)), "{}", part(dashed));
    assert_eq!(part(double), 200);
    // The first is right under the yellow paragraph.
    assert_eq!(down(200.0, single), ["blue", "white"]);
    assert_eq!(down(200.0, double), ["white", "blue", "white", "blue", "white"]);
    // A wave is on both sides of its middle, but never at once.
    assert!((10..190).contains(&part(wave)), "{}", part(wave));
    let highest = |x: usize| (0..40).find(|d| page.at(80.0 + x as f32, wave - 10.0 + *d as f32 / 2.0) == "blue");
    let tops: Vec<_> = (0..40).map(|x| highest(x).unwrap()).collect();
    assert!(tops.iter().max().unwrap() - tops.iter().min().unwrap() >= 4, "{tops:?}");
}

/// Red and green above blue and yellow.
fn quarters() -> Vec<u8> {
    let mut i = image::RgbImage::new(96, 96);
    for (x, y, p) in i.enumerate_pixels_mut() {
        p.0 = match (x < 48, y < 48) {
            (true, true) => [255, 0, 0],
            (false, true) => [0, 255, 0],
            (true, false) => [0, 0, 255],
            (false, false) => [255, 255, 0],
        };
    }
    let mut out = std::io::Cursor::new(Vec::new());
    i.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn with_quarters(body: &str) -> Session {
    let mut s = open(body);
    s.insert_pictures(&[NewPicture::of(quarters()).unwrap()]).unwrap();
    s
}

#[test]
fn pictures_are_cut_turned_and_mirrored() {
    let s = with_quarters("<w:p/>");
    // It begins at the margins and is 72 points large.
    let corners = [(80.0, 80.0), (136.0, 80.0), (80.0, 136.0), (136.0, 136.0)];
    assert_eq!(seen(&s).all(&corners), ["red", "green", "blue", "yellow"]);
    assert_eq!(seen(&s).all(&[(70.0, 80.0), (146.0, 80.0), (80.0, 146.0)]), ["white"; 3]);
    let xfrm = "<a:xfrm>";
    assert_eq!(seen(&with(&s, xfrm, "<a:xfrm flipH=\"1\">")).all(&corners), ["green", "red", "yellow", "blue"]);
    assert_eq!(seen(&with(&s, xfrm, "<a:xfrm rot=\"5400000\">")).all(&corners), ["blue", "red", "yellow", "green"]);
    // Only the right half is left, and takes all of the place.
    let cut = with(&s, "<a:stretch>", "<a:srcRect l=\"50000\"/><a:stretch>");
    assert_eq!(seen(&cut).all(&corners), ["green", "green", "yellow", "yellow"]);
    assert_eq!(seen(&cut).all(&[(70.0, 80.0), (60.0, 80.0)]), ["white"; 2]);
}

#[test]
fn shapes() {
    let red = "<a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill>";
    let blue = "<a:solidFill><a:srgbClr val=\"0000FF\"/></a:solidFill>";
    let shape = |kind: &str, fill: &str, line: &str| {
        format!(
            "<w:p><w:r><w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" relativeHeight=\"1\" behindDoc=\"0\">\
             <wp:positionH relativeFrom=\"page\"><wp:posOffset>1270000</wp:posOffset></wp:positionH>\
             <wp:positionV relativeFrom=\"page\"><wp:posOffset>1270000</wp:posOffset></wp:positionV>\
             <wp:extent cx=\"1270000\" cy=\"1270000\"/><wp:wrapNone/><wp:docPr id=\"1\" name=\"x\"/><a:graphic><a:graphicData uri=\"u\">\
             <wps:wsp><wps:spPr><a:prstGeom prst=\"{kind}\"/>{fill}<a:ln w=\"127000\">{line}</a:ln></wps:spPr></wps:wsp>\
             </a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p>"
        )
    };
    let places = [(150.0, 150.0), (150.0, 100.0), (103.0, 103.0), (150.0, 210.0)];
    let look = |kind: &str, fill: &str, line: &str| seen(&open(&shape(kind, fill, line))).all(&places);
    assert_eq!(look("rect", red, blue), ["red", "blue", "blue", "white"]);
    assert_eq!(look("ellipse", red, blue), ["red", "blue", "white", "white"]);
    assert_eq!(look("rect", "<a:noFill/>", blue), ["white", "blue", "blue", "white"]);
    assert_eq!(look("rect", "<a:noFill/>", "<a:noFill/>"), ["white"; 4]);
}

/// Where a link or bookmark leads: the page, counted from 1, and how far down.
fn leads(d: &Document, dest: &Object) -> (u32, f32) {
    let to = d.dereference(dest).unwrap().1.as_array().unwrap();
    let page = to[0].as_reference().unwrap();
    let page = d.get_pages().into_iter().find(|(_, id)| *id == page).unwrap().0;
    (page, 841.9 - to[3].as_float().unwrap())
}

/// The links on a page: how far from the left and from the top they are, and where they lead.
fn links(d: &Document, n: u32) -> Vec<([f32; 4], String)> {
    let Ok(all) = page(d, n).get(b"Annots") else { return vec![] };
    let all = d.dereference(all).unwrap().1.as_array().unwrap();
    all.iter()
        .map(|a| {
            let a = d.dereference(a).unwrap().1.as_dict().unwrap();
            let r = numbers(a.get(b"Rect").unwrap());
            let to = match a.get(b"A").and_then(|x| d.dereference(x)) {
                Ok((_, x)) => {
                    String::from_utf8(x.as_dict().unwrap().get(b"URI").unwrap().as_str().unwrap().to_vec()).unwrap()
                }
                Err(_) => {
                    let (page, y) = leads(d, a.get(b"Dest").unwrap());
                    format!("page {page}, {:.0} down", y / 10.0)
                }
            };
            ([r[0], 842.0 - r[3], r[2], 842.0 - r[1]], to)
        })
        .collect()
}

#[test]
fn links_can_be_followed() {
    let run = |t: &str| format!("<w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    let place = "<w:bookmarkStart w:id=\"1\" w:name=\"There\"/><w:bookmarkEnd w:id=\"1\"/>";
    let code = "<w:fldSimple w:instr=\"HYPERLINK &quot;https://example.org/é ü&quot;\">";
    let s = open(&format!(
        "<w:p>{}{code}{}</w:fldSimple></w:p><w:p><w:hyperlink w:anchor=\"there\">{}</w:hyperlink></w:p>\
         <w:p><w:hyperlink w:anchor=\"nowhere\">{}</w:hyperlink></w:p>{NEXT_PAGE}<w:p>{}{place}</w:p>",
        run("See "),
        run("our page"),
        run("the next page"),
        run("nothing"),
        run("Here it is"),
    ));
    let d = plain(&s);
    let all = links(&d, 1);
    assert_eq!(all.len(), 2, "{all:?}");
    let [x0, y0, x1, y1] = all[0].0;
    // Text begins 72 points from the left and from the top, and a line is about 12 high.
    assert!(x0 > 85.0 && x1 > x0 + 30.0 && x1 < 150.0 && (y0 - 72.0).abs() < 2.0 && y1 < 86.0, "{all:?}");
    assert_eq!(all[0].1, "https://example.org/%C3%A9%20%C3%BC");
    assert_eq!((all[1].0[0], all[1].1.as_str()), (72.0, "page 2, 7 down"));
    // What a link leads to may not be among the pages.
    let first = PdfWishes { pages: 0..1, ..PdfWishes::default() };
    assert_eq!(links(&made(&s, first), 1).len(), 1);
}

/// A link says where it leads in the part of the document that it is in, also from inside of a shape.
#[test]
fn links_in_shapes_can_be_followed() {
    let link = |inside: &str| format!("<w:p><w:hyperlink {inside}><w:r><w:t>Link</w:t></w:r></w:hyperlink></w:p>");
    let place = "<w:p><w:bookmarkStart w:id=\"1\" w:name=\"There\"/><w:bookmarkEnd w:id=\"1\"/><w:r><w:t>Here</w:t></w:r></w:p>";
    let mut s = open(&format!(
        "<w:p><w:r><w:t>Text</w:t></w:r></w:p>{}{NEXT_PAGE}<w:p>{}</w:p>",
        link("w:anchor=\"there\""),
        text_in_shape(place)
    ));
    s.enter_margin(0, false).unwrap();
    s.input("At the top").unwrap();
    s.leave_margin().unwrap();
    let s = changed(&s, "word/document.xml", |xml, p| {
        // The same name leads elsewhere from the main text.
        p.add_rel("word/document.xml", "hyperlink", "https://other.example/", true).unwrap();
        xml
    });
    let header = "word/header1.xml";
    let s = changed(&s, header, |xml, p| {
        let id = p.add_rel(header, "hyperlink", "https://company.example/", true).unwrap();
        let shape = text_in_shape(&link(&format!("r:id=\"{id}\"")));
        xml.replacen("<w:r>", &(shape + "<w:r>"), 1)
    });
    let to: Vec<String> = links(&plain(&s), 1).into_iter().map(|l| l.1).collect();
    // The box is 257 points down the page, with its text a little lower.
    assert_eq!(to, ["https://company.example/", "page 2, 26 down"]);
}

#[test]
fn many_links_in_one_paragraph() {
    let link = "<w:hyperlink w:anchor=\"there\"><w:r><w:t xml:space=\"preserve\">a </w:t></w:r></w:hyperlink>";
    let place = "<w:bookmarkStart w:id=\"1\" w:name=\"There\"/><w:bookmarkEnd w:id=\"1\"/>";
    let s = open(&format!("<w:p>{place}{}</w:p>", link.repeat(20_000)));
    let from = std::time::Instant::now();
    let d = plain(&s);
    assert!(from.elapsed().as_secs() < 8, "{:?}", from.elapsed());
    let all: usize = d.get_pages().keys().map(|n| links(&d, *n).len()).sum();
    assert_eq!(all, 20_000);
}

#[test]
fn hidden_text_stays_hidden() {
    let run = |props: &str, t: &str| format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    let s = open(&format!(
        "<w:p><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr>{}{}<w:r><w:tab/></w:r>{}</w:p>",
        run("", "Visible "),
        run("<w:vanish/>", "SECRET "),
        run("<w:caps/>", "title"),
    ));
    let d = plain(&s);
    let titles = d.get_toc().unwrap().toc.into_iter().map(|t| t.title).collect::<Vec<_>>();
    assert_eq!(titles, ["Visible TITLE"]);
    let named = |key: &[u8]| -> Vec<String> {
        let all = d.objects.values().filter_map(|o| o.as_dict().ok()).filter(|o| o.has(b"S"));
        all.filter_map(|o| lopdf::decode_text_string(o.get(key).ok()?).ok()).collect()
    };
    assert_eq!(named(b"T"), ["Visible TITLE"]);
}

#[test]
fn headings_are_bookmarks() {
    let h = |level: usize, text: &str| {
        format!("<w:p><w:pPr><w:outlineLvl w:val=\"{level}\"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
    };
    let first = [h(0, "One"), h(2, "Deep"), h(1, "Inside"), p("text"), h(0, "")].concat();
    let s = open(&(first + NEXT_PAGE + &h(0, "Two")));
    let toc = |d: &Document| -> Vec<(usize, String, usize)> {
        d.get_toc().map_or(vec![], |t| t.toc.into_iter().map(|t| (t.level, t.title, t.page)).collect())
    };
    let is = |l: usize, t: &str, p: usize| (l, t.to_string(), p);
    assert_eq!(toc(&plain(&s)), [is(1, "One", 1), is(2, "Deep", 1), is(2, "Inside", 1), is(1, "Two", 2)]);
    assert_eq!(toc(&made(&s, PdfWishes { pages: 1..2, ..Default::default() })), [is(1, "Two", 1)]);
    assert_eq!(toc(&made(&s, PdfWishes { bookmarks: false, ..Default::default() })), []);
}

#[test]
fn page_numbers_are_those_of_the_document() {
    let section = |number: &str| {
        format!(
            "<w:p><w:pPr><w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgNumType {number}/></w:sectPr></w:pPr></w:p>"
        )
    };
    let mut s = open(&(section("w:fmt=\"lowerRoman\"") + &section("w:start=\"5\"") + &p("end")));
    let labels = |s: &Session| -> Vec<(i64, String)> {
        let d = plain(s);
        let Ok(tree) = d.catalog().unwrap().get(b"PageLabels") else { return vec![] };
        let tree = d.dereference(tree).unwrap().1.as_dict().unwrap();
        let nums = tree.get(b"Nums").unwrap().as_array().unwrap();
        nums.chunks(2)
            .map(|c| {
                let l = d.dereference(&c[1]).unwrap().1.as_dict().unwrap();
                let style = l.get(b"S").map_or("", |s| str::from_utf8(s.as_name().unwrap()).unwrap());
                let from = l.get(b"St").map_or(1, |n| n.as_i64().unwrap());
                (c[0].as_i64().unwrap(), format!("{style}{from}"))
            })
            .collect()
    };
    assert_eq!(labels(&s), [(0, "r1".to_string()), (1, "D5".into()), (2, "D6".into())]);
    s = open(&(p("one") + NEXT_PAGE + &p("two")));
    assert_eq!(labels(&s), [], "a file that counts from 1 needs none");
}

#[test]
fn the_file_says_what_it_is() {
    let s = open(&p("Hello"));
    let mut p = Package::read(&s.draft().save().unwrap()).unwrap();
    let info = |d: &Document, key: &[u8]| -> Option<String> {
        let info = d.dereference(d.trailer.get(b"Info").unwrap()).unwrap().1.as_dict().unwrap();
        info.get(key).ok().map(|v| lopdf::decode_text_string(v).unwrap())
    };
    // Without a title of its own it is called like its file.
    assert_eq!(info(&plain(&s), b"Title").as_deref(), Some("Untitled"));
    let core = "<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>Wäter</dc:title><dc:creator>A. Person;B. Person</dc:creator><dc:subject>Rain</dc:subject><cp:keywords>wet, blue</cp:keywords></cp:coreProperties>";
    p.set("docProps/core.xml", core.as_bytes().to_vec());
    let s = Session::of(write_doc::Document::open(&p.write().unwrap()).unwrap(), fonts());
    let d = plain(&s);
    assert_eq!(info(&d, b"Title").as_deref(), Some("Wäter"));
    assert_eq!(info(&d, b"Author").as_deref(), Some("A. Person, B. Person"));
    assert_eq!(info(&d, b"Subject").as_deref(), Some("Rain"));
    assert_eq!(info(&d, b"Keywords").as_deref(), Some("wet, blue"));
    assert_eq!(info(&d, b"Creator").as_deref(), Some("Write"));
    assert!(info(&d, b"CreationDate").unwrap().starts_with("D:20"));
    assert_eq!(d.catalog().unwrap().get(b"Lang").unwrap().as_str().unwrap(), b"en-US");
}

/// The languages of the marked pieces of a page.
fn languages(d: &Document, n: u32) -> Vec<String> {
    let content = d.get_and_decode_page_content(d.get_pages()[&n]).unwrap();
    let marks = content.operations.iter().filter(|op| op.operator == "BDC");
    let lang = |op: &lopdf::content::Operation| op.operands[1].as_dict().unwrap().get(b"Lang").ok().cloned();
    marks.filter_map(lang).map(|l| lopdf::decode_text_string(&l).unwrap()).collect()
}

/// Word writes some languages with a part that no other program knows.
#[test]
fn languages_are_named_as_in_the_standard() {
    let run = |lang: &str| format!("<w:p><w:r><w:rPr><w:lang w:val=\"{lang}\"/></w:rPr><w:t>Text</w:t></w:r></w:p>");
    let d = plain(&open(&(run("en-US") + &run("de-CH") + &run("es-ES_tradnl"))));
    assert_eq!(languages(&d, 1), ["de-CH", "es-ES"]);
}

/// A document with a picture whose file has other bytes.
fn with_picture(bytes: &[u8], ext: &str) -> Session {
    let s = with_quarters("<w:p/>");
    let mut p = Package::read(&s.draft().save().unwrap()).unwrap();
    let part = p.names().find(|n| n.starts_with("word/media/")).unwrap().to_string();
    let rels = String::from_utf8(p.get("word/_rels/document.xml.rels").unwrap().to_vec()).unwrap();
    let new = p.add_part("word/media/other", ext, "image/x", bytes.to_vec()).unwrap();
    let to = |part: &str| part.strip_prefix("word/").unwrap().to_string();
    assert!(rels.contains(&to(&part)));
    p.set("word/_rels/document.xml.rels", rels.replace(&to(&part), &to(&new)).into_bytes());
    Session::of(write_doc::Document::open(&p.write().unwrap()).unwrap(), fonts())
}

#[test]
fn pictures_of_all_kinds() {
    use image::ImageFormat::*;
    let corners = [(80.0, 80.0), (136.0, 80.0), (80.0, 136.0), (136.0, 136.0)];
    let i = image::load_from_memory(&quarters()).unwrap();
    for (format, ext) in [(Png, "png"), (Jpeg, "jpg"), (Gif, "gif"), (Bmp, "bmp"), (Tiff, "tif")] {
        let mut out = std::io::Cursor::new(Vec::new());
        i.write_to(&mut out, format).unwrap();
        let s = with_picture(out.get_ref(), ext);
        assert_eq!(seen(&s).all(&corners), ["red", "green", "blue", "yellow"], "{ext}");
        assert_eq!(s.pdf(PdfWishes::default()).make().unwrap().left_out, [""; 0], "{ext}");
    }
    // One for printing goes into the file with colours for screens.
    let s = with_picture(include_bytes!("files/four-colours.jpg"), "jpg");
    let page = seen(&s);
    let colour = |(x, y): (f32, f32)| {
        let p = page.0.sample((x * 2.0) as u16, (y * 2.0) as u16);
        [p.r > 128, p.g > 128, p.b > 128]
    };
    assert_eq!(
        corners.map(colour),
        [[true, false, false], [false, true, false], [false, false, true], [true, true, false]]
    );
    let made = String::from_utf8_lossy(&s.pdf(PdfWishes::default()).make().unwrap().bytes).into_owned();
    assert!(!made.contains("DeviceCMYK"));
}

/// One that asks for more memory than the window gives it does not get it here either.
#[test]
fn a_picture_without_end_is_left_out() {
    let mut out = std::io::Cursor::new(Vec::new());
    image::GrayImage::new(14_200, 14_200).write_to(&mut out, image::ImageFormat::Png).unwrap();
    let s = with_picture(out.get_ref(), "png");
    assert_eq!(s.pdf(PdfWishes::default()).make().unwrap().left_out, ["PNG picture"]);
}

/// A picture that cannot be drawn must not keep the rest from being saved.
#[test]
fn a_picture_that_cannot_be_drawn_is_left_out() {
    let png = quarters();
    for (bytes, ext, name) in [(&png[..png.len() / 2], "png", "PNG picture"), (b"\x01\0\0\0 EMF", "emf", "EMF picture")]
    {
        let s = with_picture(bytes, ext);
        let made = s.pdf(PdfWishes::default()).make().unwrap();
        assert_eq!(made.left_out, [name]);
        let box_color = seen(&s).0.sample(160, 160);
        assert_eq!((box_color.r, box_color.b), (0xF2, 0xF7), "a grey box holds its place");
    }
}

#[test]
fn a_font_that_may_not_be_put_into_files_is_drawn() {
    let text = p("IIIIIIII").replace("<w:r>", "<w:r><w:rPr><w:b/><w:sz w:val=\"96\"/></w:rPr>");
    let fonts = |d: &Document| {
        let of = |f: &Object| f.as_dict().is_ok_and(|f| f.has(b"FontFile2") || f.has(b"FontFile3"));
        d.objects.values().filter(|o| of(o)).count()
    };
    assert_eq!(fonts(&plain(&open(&text))), 1);
    // The licence forbids it, or allows only the pictures of letters that some fonts have.
    for bits in [2, 0x200] {
        let (_folder, licensed) = licensed(bits);
        let s = Session::of(document(&text), licensed);
        assert_eq!(fonts(&plain(&s)), 0, "{bits}");
        assert_eq!(s.pdf(PdfWishes::default()).make().unwrap().drawn, ["Liberation Sans"], "{bits}");
        let page = seen(&s);
        assert!((72..200).any(|x| page.at(x as f32, 95.0) == "black"));
    }
}

#[test]
fn a_file_for_archives_says_so() {
    let claims = |s: &Session, archive: bool| {
        let made = s.pdf(PdfWishes { archive, ..PdfWishes::default() }).make().unwrap();
        let d = Document::load_mem(&made.bytes).unwrap();
        let about = d.catalog().unwrap().get(b"Metadata").unwrap();
        let about = d.dereference(about).unwrap().1.as_stream().unwrap();
        let about = about.decompressed_content().unwrap_or_else(|_| about.content.clone());
        (String::from_utf8(about).unwrap().contains("pdfaid:part"), made.not_archive.is_some())
    };
    let s = with_quarters(&p("Text"));
    assert_eq!((claims(&s, false), claims(&s, true)), ((false, false), (true, false)));
    // None of the fonts here has this letter, and such a file must have all of them.
    let s = open(&p("\u{10900}"));
    assert_eq!(claims(&s, true), (false, true));
}

#[test]
fn some_pages_or_none() {
    let s = open(&(p("One") + NEXT_PAGE + &p("Two") + NEXT_PAGE + &p("Three")));
    let d = made(&s, PdfWishes { pages: 1..2, ..Default::default() });
    assert_eq!((d.get_pages().len(), text(&d, 1).as_str()), (1, "Two"));
    let none = s.pdf(PdfWishes { pages: 7..9, ..Default::default() }).make();
    assert!(none.unwrap_err().to_string().contains("None of these pages"));
}

#[test]
fn it_is_saved_as_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let to = folder.path().join("a file.pdf");
    let s = open(&p("Hello"));
    s.pdf(PdfWishes::default()).save(&to).unwrap();
    assert!(std::fs::read(&to).unwrap().starts_with(b"%PDF-"));
    assert!(s.pdf(PdfWishes::default()).save(&folder.path().join("none/a.pdf")).is_err());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1, "nothing else is left there");
}
