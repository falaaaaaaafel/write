//! Tables of contents and lists of figures that keep up with the text. The expected XML is in the form of Word.
mod util;
use util::*;
use write_doc::{
    Contents, Document, Moved, PageChange, Selection, Start,
    code::Code,
    format::{Edges, Formats},
    package::Package,
    toc::Plan,
};

/// A table of contents as Word writes it: the field begins in the first line and ends after the last.
fn toc(code: &str, lines: &[&str]) -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = code.replace('"', "&quot;");
    let begin = format!("{}<w:r><w:instrText>{code}</w:instrText></w:r>{}", c("begin"), c("separate"));
    let line = |(n, l): (usize, &&str)| styled("TOC1", &(if n == 0 { begin.clone() } else { String::new() } + &t(l)));
    let lines: String = lines.iter().enumerate().map(line).collect();
    lines + &p(&c("end"))
}

/// The paper of the document, with the usual margins.
const A4: &str = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/>\
    <w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr>";

const USUAL: &str = "TOC \\o \"1-3\" \\h \\z \\u";

fn heading(level: usize, text: &str) -> String {
    styled(&format!("Heading{level}"), &t(text))
}

/// Changes something that no table is about.
fn touch(d: &mut Document) {
    let last = d.snapshot().body().paras().len() - 1;
    insert(d, last, 0, ".");
}

/// The lines of the text, with a sign for tabs.
fn lines(d: &Document) -> Vec<String> {
    d.snapshot().body().paras().iter().map(|p| p.plain().replace('\t', "→")).collect()
}

/// The paragraph around some words, as it is in the file.
fn around<'a>(xml: &'a str, words: &str) -> &'a str {
    let at = xml.find(words).unwrap();
    let from = xml[..at].rfind("<w:p>").unwrap();
    &xml[from..at + xml[at..].find("</w:p>").unwrap() + 6]
}

#[test]
fn a_new_table_is_written_as_word_does() {
    let list = "<w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/>\
        <w:lvlText w:val=\"%1.\"/></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";
    let numbered =
        heading(1, "One").replace("</w:pPr>", "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr>");
    let parts = t("Two ") + "<w:r><w:rPr><w:i/><w:color w:val=\"FF0000\"/></w:rPr><w:t>parts</w:t></w:r>";
    let body = toc(USUAL, &["Press F9"]) + &numbered + &styled("Heading2", &parts) + &p("") + A4;
    let mut file = files(&body);
    add(&mut file, "numbering", format!("<w:numbering{}>{list}</w:numbering>", ns()));
    let mut d = read(file);
    touch(&mut d);
    freshen(&mut d);
    // The page is that of the time before the table had its lines.
    assert_eq!(lines(&d), ["1.→One→3", "Two parts→4", "", "One", "Two parts", "."]);
    // What looks the same stands in one run.
    let run = |look: &str, content: &str| format!("<w:r><w:rPr>{look}</w:rPr>{content}</w:r>");
    let page = |name: &str, page: &str| {
        let c = |kind: &str| format!("<w:fldChar w:fldCharType=\"{kind}\"/>");
        let code = format!("<w:instrText xml:space=\"preserve\"> PAGEREF {name} \\h </w:instrText>");
        run(
            "<w:noProof/><w:webHidden/>",
            &format!("<w:tab/>{}{code}{}<w:t>{page}</w:t>{}", c("begin"), c("separate"), c("end")),
        )
    };
    let link = "<w:rStyle w:val=\"Hyperlink\"/><w:noProof/>";
    let xml = part(&d, "word/document.xml");
    let second = format!(
        "<w:p><w:pPr><w:pStyle w:val=\"TOC2\"/><w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"9016\"/></w:tabs>\
         <w:rPr><w:noProof/></w:rPr></w:pPr><w:hyperlink w:anchor=\"_Toc200000002\" w:history=\"1\">{}{}{}</w:hyperlink></w:p>",
        run(link, "<w:t xml:space=\"preserve\">Two </w:t>"),
        run("<w:rStyle w:val=\"Hyperlink\"/><w:i/><w:noProof/>", "<w:t>parts</w:t>"),
        page("_Toc200000002", "4"),
    );
    assert_eq!(around(&xml, "_Toc200000002"), second);
    let first = around(&xml, "_Toc200000001");
    let tabs = "<w:tabs><w:tab w:val=\"left\" w:pos=\"440\"/><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"9016\"/></w:tabs>";
    assert!(first.contains(tabs), "{first}");
    let content = run(link, "<w:t>1.</w:t>") + &run("<w:noProof/>", "<w:tab/>") + &run(link, "<w:t>One</w:t>");
    assert!(first.contains(&(content + &page("_Toc200000001", "3"))), "{first}");
    assert!(xml.contains("<w:bookmarkStart w:id=\"1\" w:name=\"_Toc200000001\"/>"), "{xml}");
    // The styles come with it.
    let styles = part(&d, "word/styles.xml");
    for (id, left) in [("TOC1", ""), ("TOC2", "<w:ind w:left=\"220\"/>")] {
        let at = styles.find(&format!("w:styleId=\"{id}\"")).unwrap();
        let style = &styles[at..at + styles[at..].find("</w:style>").unwrap()];
        assert!(style.contains(&format!("<w:pPr><w:spacing w:after=\"100\"/>{left}</w:pPr>")), "{style}");
    }
    assert!(styles.contains("w:styleId=\"Hyperlink\""));
}

#[test]
fn only_lines_that_changed_are_written_anew() {
    let body = toc(USUAL, &["Press F9"]) + &heading(1, "One") + &heading(1, "Two") + &heading(1, "Three") + &p("");
    let mut d = open(&body);
    touch(&mut d);
    freshen(&mut d);
    let ids = |d: &Document| d.snapshot().body().paras().iter().map(|p| p.id).collect::<Vec<_>>();
    let was = ids(&d);
    assert_eq!(lines(&d)[..4], ["One→3", "Two→4", "Three→5", ""]);
    // Pages follow without a new line.
    freshen(&mut d);
    insert(&mut d, 5, 4, "s");
    freshen(&mut d);
    assert_eq!(lines(&d)[..4], ["One→5", "Twos→6", "Three→7", ""]);
    let now = ids(&d);
    assert_eq!((now[0], now[2], now[3]), (was[0], was[2], was[3]));
    assert_ne!(now[1], was[1]);
    // The first one goes, and the field stays where it is.
    remove(&mut d, 4);
    freshen(&mut d);
    assert_eq!(lines(&d), ["Twos→5", "Three→6", "", "Twos", "Three", "."]);
    assert_eq!(ids(&d)[0], was[0]);
    let first = d.snapshot().body().paras()[0].clone();
    assert_eq!(first.props.el("pStyle").unwrap().val(), Some("TOC1"));
    // One in between, of another level.
    let after = at(&d, 3, 0).para;
    d.edit(None, |e| e.insert_xml(after, true, &heading(2, "Half")).map(|_| None)).unwrap();
    freshen(&mut d);
    // The pages are those of the time before it was there.
    assert_eq!(lines(&d)[..4], ["Twos→4", "Half→5", "Three→6", ""]);
    // Everything back at once.
    while d.can_undo() {
        d.undo().unwrap();
    }
    assert_eq!(lines(&d), ["Press F9", "", "One", "Two", "Three", ""]);
}

#[test]
fn a_table_without_entries_says_so() {
    let mut d = open(&(toc(USUAL, &["One", "Two"]) + &heading(1, "One") + &heading(1, "Two") + &p("")));
    touch(&mut d);
    freshen(&mut d);
    let caret = Selection::caret(at(&d, 1, 2));
    remove(&mut d, 4);
    remove(&mut d, 3);
    let moved = freshen(&mut d);
    assert_eq!(lines(&d), ["No table of contents entries found.", "", "."]);
    assert_eq!(Moved::selection(&moved, caret), Selection::caret(at(&d, 0, 3)));
    let said = d.snapshot().body().paras()[0].clone();
    assert!(said.runs.last().unwrap().props.has("b"));
    // And it finds entries again.
    let after = at(&d, 1, 0).para;
    d.edit(None, |e| e.insert_xml(after, true, &heading(1, "New")).map(|_| None)).unwrap();
    freshen(&mut d);
    assert_eq!(lines(&d), ["New→3", "", "New", "."]);
}

/// Of real documents: headings that became plain text, and styles with the names that Word has in another language.
#[test]
fn a_table_is_not_emptied_by_itself() {
    let text = "<w:bookmarkStart w:id=\"1\" w:name=\"_Toc1\"/><w:r><w:t>One</w:t></w:r><w:bookmarkEnd w:id=\"1\"/>";
    let line = "One\u{2192}3";
    let row = |code: &str| {
        let page = t("One") + "<w:r><w:tab/></w:r>" + &field_of("PAGEREF _Toc1 \\h", &t("3"));
        toc(code, &["-"]).replace(&t("-"), &page)
    };
    for code in [USUAL, "TOC \\t \"Titre 1;1\""] {
        let mut d = open(&(row(code) + &p(text)));
        touch(&mut d);
        freshen(&mut d);
        assert_eq!(lines(&d)[0], line, "{code}");
    }
    // What it was about is gone.
    let mut d = open(&(row(USUAL) + &p(&t("Two"))));
    touch(&mut d);
    freshen(&mut d);
    assert_eq!(lines(&d)[0], "No table of contents entries found.");
}

/// Of a contract with `TC` fields that hold the numbers of its headings.
#[test]
fn entries_of_fields_come_without_what_styles_give_a_level() {
    let number = field_of("REF a \\r", "<w:r><w:instrText>1</w:instrText></w:r>");
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = |s: &str| format!("<w:r><w:instrText xml:space=\"preserve\">{s}</w:instrText></w:r>");
    let tc = c("begin") + &code(" TC \"") + &number + &code(" ONE\" \\l 1 ") + &c("end");
    let titles = |plan: &str| {
        let d = open(&(toc(plan, &["-"]) + &styled("Heading1", &(t("One") + &tc))));
        let f = Formats::new(d.snapshot());
        let refs = write_doc::refs::Refs::new(d.snapshot(), &f, &|_| None);
        refs.table(0).unwrap().iter().map(|e| e.text()).collect::<Vec<_>>()
    };
    assert_eq!(titles("TOC \\f \\u"), ["1 ONE"]);
    // The number belongs to what Word is told, not to the heading.
    assert_eq!(titles("TOC \\o"), ["One"]);
}

#[test]
fn a_document_that_is_up_to_date_stays_as_it_is() {
    let mut d = open(&(toc(USUAL, &["x"]) + &heading(1, "One") + &heading(1, "Two") + &p("")));
    touch(&mut d);
    freshen(&mut d);
    // Now that there are more lines, the headings are on other pages.
    freshen(&mut d);
    let mut d = Document::open(&d.save().unwrap()).unwrap();
    touch(&mut d);
    assert_eq!(lines(&d)[..2], ["One→4", "Two→5"]);
    let was = d.snapshot().body().clone();
    freshen(&mut d);
    assert!(d.snapshot().body().same(&was));
}

#[test]
fn some_tables_are_left_alone() {
    let locked = toc(USUAL, &["old"]).replacen("\"begin\"", "\"begin\" w:fldLock=\"1\"", 1);
    let no_part = toc("TOC \\o \"1-3\" \\b gone", &["old"]);
    let mut d = open(&(locked + &no_part + &heading(1, "One") + &p("")));
    touch(&mut d);
    freshen(&mut d);
    assert_eq!(lines(&d), ["old", "", "old", "", "One", "."]);
}

#[test]
fn the_field_can_stand_in_other_ways() {
    let one = heading(1, "One") + &heading(1, "Two") + &p("");
    let see = |start: &str, want: &[&str]| {
        let mut d = open(&(start.to_string() + &one));
        touch(&mut d);
        freshen(&mut d);
        assert_eq!(lines(&d), [want, &["One", "Two", "."]].concat(), "{start}");
        let d = Document::open(&d.save().unwrap()).unwrap();
        let fields = d.snapshot().body().fields();
        assert_eq!(fields.iter().filter(|f| f.name() == "TOC").count(), 1);
        d
    };
    // All in one paragraph, as a program without its own table of contents writes it.
    let d = see(&p(&field(USUAL, "Update me")), &["One→2", "Two→3", ""]);
    let end = d.snapshot().body().paras()[2].clone();
    assert!(!end.props.has("pStyle") && !end.props.has("tabs"));
    let simple = "<w:fldSimple w:instr=\"TOC \\h\">".to_string() + &t("Update me") + "</w:fldSimple>";
    see(&p(&simple), &["One→2", "Two→3", ""]);
    see(&p("<w:fldSimple w:instr=\"TOC\"/>"), &["One→2", "Two→3", ""]);
    // The end comes after the last line in the same paragraph, or before the text that goes on.
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let begin = c("begin") + "<w:r><w:instrText>TOC</w:instrText></w:r>" + &c("separate");
    see(&(p(&(begin.clone() + &t("a"))) + &p(&(t("b") + &c("end")))), &["One→3", "Two→4", ""]);
    see(&(p(&(begin.clone() + &t("a"))) + &p(&(c("end") + &t("Text")))), &["One→3", "Two→4", "Text"]);
    // The marks have paragraphs of their own.
    see(&(p(&begin) + &p(&t("a")) + &p(&c("end"))), &["", "One→4", "Two→5", ""]);
    // In a content control, as Word puts it there.
    let sdt = |content: &str| format!("<w:sdt><w:sdtPr/><w:sdtContent>{content}</w:sdtContent></w:sdt>");
    see(&sdt(&(p(&t("Contents")) + &toc(USUAL, &["x"]))), &["Contents", "One→4", "Two→5", ""]);
}

#[test]
fn figures_are_listed_with_their_pages() {
    let caption = |n: &str, text: &str| styled("Caption", &(t("Figure ") + &field("SEQ Figure", n) + &t(text)));
    let list = toc("TOC \\h \\z \\c \"Figure\"", &["x"]);
    let mut d = open(&(list + &caption("7", ": A") + &caption("9", ": B") + &p("")));
    touch(&mut d);
    freshen(&mut d);
    assert_eq!(lines(&d), ["Figure 1: A→3", "Figure 2: B→4", "", "Figure 1: A", "Figure 2: B", "."]);
    let line = d.snapshot().body().paras()[1].clone();
    assert_eq!(line.props.el("pStyle").unwrap().val(), Some("TableofFigures"));
}

#[test]
fn text_in_boxes_takes_part() {
    let content = styled("Heading1", &t("In a box")) + &styled("Caption", &(t("Figure ") + &field("SEQ Figure", "5")));
    let content = format!("<w:txbxContent>{content}</w:txbxContent>");
    let boxed = format!(
        "<w:r><mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\">\
         <mc:Choice Requires=\"wps\"><w:drawing>{content}</w:drawing></mc:Choice>\
         <mc:Fallback><w:pict>{content}</w:pict></mc:Fallback></mc:AlternateContent></w:r>"
    );
    let caption = styled("Caption", &(t("Figure ") + &field("SEQ Figure", "5")));
    let body = toc(USUAL, &["x"]) + &caption + &p(&(t("Text") + &boxed)) + &heading(1, "Last") + &p("");
    let mut d = open(&body);
    touch(&mut d);
    freshen(&mut d);
    assert_eq!(lines(&d)[..4], ["In a box→4", "Last→5", "", "Figure 1"]);
    let xml = part(&d, "word/document.xml");
    let name = "w:name=\"_Toc200000001\"";
    assert_eq!(xml.matches(name).count(), 2, "for new programs and for old ones: {xml}");
    assert_eq!(xml.matches("<w:t>2</w:t>").count(), 2);
}

/// ST-25, in text that is read by itself.
#[test]
fn space_in_boxes_counts_when_the_part_says_so() {
    let plain = |text: &str| format!("<w:r><w:t>{text}</w:t></w:r>");
    let caption = p(&(plain("Figure ") + &field("SEQ Figure", "5") + &plain(" shows this")));
    let boxed = format!("<w:r><w:pict><w:txbxContent>{caption}</w:txbxContent></w:pict></w:r>");
    let mut file = Package::read(&open(&(p(&boxed) + &p(""))).save().unwrap()).unwrap();
    let xml = String::from_utf8(file.get("word/document.xml").unwrap().to_vec()).unwrap();
    file.set("word/document.xml", xml.replace("<w:document", "<w:document xml:space=\"preserve\"").into_bytes());
    let mut d = Document::open(&file.write().unwrap()).unwrap();
    touch(&mut d);
    freshen(&mut d);
    let xml = part(&d, "word/document.xml");
    for text in ["Figure ", " shows this"] {
        assert!(xml.contains(&format!("<w:t xml:space=\"preserve\">{text}</w:t>")), "{xml}");
    }
    assert!(xml.contains("<w:t>1</w:t>"), "{xml}");
}

#[test]
fn page_numbers_stay_at_the_right_side_of_the_text() {
    let mut d = open(&(toc(USUAL, &["x"]) + &heading(1, "One") + &p("") + A4));
    touch(&mut d);
    freshen(&mut d);
    let stop = |d: &Document| {
        let p = d.snapshot().body().paras()[0].clone();
        let e = p.props.el("tabs").unwrap().els().next().unwrap().clone();
        (e.attr("w:val").unwrap().to_string(), e.attr("w:pos").unwrap().parse::<i32>().unwrap())
    };
    let right = |at| ("right".to_string(), at);
    assert_eq!(stop(&d), right(9016));
    let end = d.snapshot().body().blocks.last().unwrap().id();
    let wide = Edges { top: 72.0, right: 36.0, bottom: 72.0, left: 72.0 };
    d.edit(None, |e| e.change_page(end, &[PageChange::Margins(wide)]).map(|()| None)).unwrap();
    assert_eq!(stop(&d), right(9736));
    d.edit(None, |e| e.change_page(end, &[PageChange::Start(Start::OddPage)]).map(|()| None)).unwrap();
    assert_eq!(stop(&d), right(9736));
    // One that someone moved stays there.
    let line = d.snapshot().body().paras()[0].clone();
    let own = "<w:tabs><w:tab w:val=\"right\" w:pos=\"5000\"/></w:tabs>";
    d.edit(None, |e| e.set_props(line.id, &line.props.with("tabs", Some(own))).map(|()| None)).unwrap();
    d.edit(None, |e| e.change_page(end, &[PageChange::Landscape(true)]).map(|()| None)).unwrap();
    assert_eq!(stop(&d), right(5000));
}

#[test]
fn a_table_can_be_written_anew() {
    let mut d = open(&(toc(USUAL, &["x"]) + &heading(1, "One") + &p("")));
    touch(&mut d);
    freshen(&mut d);
    // Someone gave the line another look by hand.
    let line = d.snapshot().body().paras()[0].clone();
    d.edit(None, |e| e.set_props(line.id, &line.props.with("tabs", None)).map(|()| None)).unwrap();
    freshen(&mut d);
    assert!(!d.snapshot().body().paras()[0].props.has("tabs"), "it says the right thing");
    let formats = Formats::new(d.snapshot());
    let here = at(&d, 0, 2);
    d.edit(None, |e| e.freshen(&formats, &|_| None, Some(here)).map(|_| None)).unwrap();
    assert!(d.snapshot().body().paras()[0].props.has("tabs"));
}

#[test]
fn each_level_has_the_stop_of_its_own_style() {
    // As in law templates: no dots for chapters, but for what is in them.
    let style = |n: usize, dots: &str| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"TOC{n}\"><w:name w:val=\"toc {n}\"/><w:basedOn w:val=\"Normal\"/>\
             <w:pPr><w:tabs><w:tab w:val=\"right\"{dots} w:pos=\"7088\"/></w:tabs></w:pPr></w:style>"
        )
    };
    let both = style(1, "") + &style(2, " w:leader=\"dot\"");
    let body = toc(USUAL, &["x"]) + &heading(1, "One") + &heading(2, "Part") + &p("");
    let open = |body: &str| {
        let mut file = files(body);
        let styles = String::from_utf8(file.get("word/styles.xml").unwrap().to_vec()).unwrap();
        file.set("word/styles.xml", styles.replace("</w:styles>", &(both.clone() + "</w:styles>")).into_bytes());
        read(file)
    };
    let tabs = |d: &Document| {
        let of = |n: usize| d.snapshot().body().paras()[n].props.get("tabs").map(str::to_string);
        [of(0), of(1)]
    };
    let mut d = open(&body);
    touch(&mut d);
    freshen(&mut d);
    assert_eq!(lines(&d)[..2], ["One→3", "Part→4"]);
    assert_eq!(tabs(&d), [None, None]);
    // What the lines themselves say goes before it.
    let own = "<w:tabs><w:tab w:val=\"right\" w:leader=\"hyphen\" w:pos=\"5000\"/></w:tabs>";
    let mut d = open(&body.replacen("<w:pStyle w:val=\"TOC1\"/>", &format!("<w:pStyle w:val=\"TOC1\"/>{own}"), 1));
    touch(&mut d);
    freshen(&mut d);
    let line = "<w:tabs><w:tab w:val=\"right\" w:leader=\"hyphen\" w:pos=\"7088\"/></w:tabs>";
    assert_eq!(tabs(&d), [Some(line.to_string()), Some(line.to_string())]);
}

#[test]
fn what_can_be_seen_makes_no_room_for_a_table() {
    let floating = "<w:r><w:drawing><wp:anchor xmlns:wp=\"x\"/></w:drawing></w:r>";
    let formula = "<m:oMathPara xmlns:m=\"y\"><m:oMath/></m:oMathPara>";
    // The other end of the bookmark is elsewhere.
    let half = "<w:bookmarkStart w:id=\"7\" w:name=\"half\"/>";
    for (content, kept) in [(floating, "wp:anchor"), (formula, "m:oMathPara"), (half, "w:name=\"half\"")] {
        let mut d = open(&(p(content) + &p("<w:bookmarkEnd w:id=\"7\"/>") + &heading(1, "One")));
        let here = at(&d, 0, 0);
        d.edit(None, |e| e.insert_contents(here, &Contents::headings(3), false, &mut Vec::new()).map(|_| None))
            .unwrap();
        freshen(&mut d);
        assert!(part(&d, "word/document.xml").contains(kept), "{kept}");
        let table = d.snapshot().table_at(at(&d, 0, 2)).unwrap();
        d.edit(None, |e| e.remove_contents(&table).map(|_| None)).unwrap();
        assert!(part(&d, "word/document.xml").contains(kept), "{kept}");
        assert!(!part(&d, "word/document.xml").contains("TOC"));
    }
}

#[test]
fn tables_can_begin_in_the_same_paragraph() {
    // As some programs leave them for Word to fill in.
    let figure = p(&(t("Figure ") + &field("SEQ Figure", "1") + &t(" A plan")));
    let two = field("TOC \\o", "Update me") + &t("then") + &field("TOC \\h \\c \"Figure\"", "Update me");
    let mut d = open(&(p(&two) + &heading(1, "One") + &heading(1, "Two") + &figure + &p("")));
    touch(&mut d);
    let pages = a_page_each(&d);
    while !d.freshen(&Formats::new(d.snapshot()), &pages, None).unwrap().is_empty() {}
    let all = lines(&d);
    assert_eq!(all[..4], ["One→2", "Two→3", "thenFigure 1 A plan→4", ""], "{all:?}");
    let xml = part(&d, "word/document.xml");
    for kind in ["begin", "separate", "end"] {
        assert_eq!(xml.matches(&format!("w:fldCharType=\"{kind}\"")).count(), 6, "{kind}: {xml}");
    }
}

#[test]
fn there_are_nine_levels() {
    let code = "TOC \\t \"Heading 1,12,Heading 2,0,Heading 3,2\" \\f \\l 0-99";
    let entry = p(&(t("x") + &field("TC \"Deep\" \\l 77", "")));
    let mut d = open(&(toc(code, &["x"]) + &heading(1, "One") + &heading(2, "Two") + &heading(3, "Three") + &entry));
    touch(&mut d);
    freshen(&mut d);
    assert_eq!(lines(&d)[..2], ["Three→5", "Deep→6"]);
}

#[test]
fn a_table_by_levels_alone_has_what_styles_give_a_level_too() {
    let own = "<w:p><w:pPr><w:outlineLvl w:val=\"1\"/></w:pPr><w:r><w:t>By hand</w:t></w:r></w:p>";
    let mut d = open(&(toc("TOC \\h \\u", &["x"]) + &heading(1, "One") + own + &p(&t("text"))));
    touch(&mut d);
    freshen(&mut d);
    assert_eq!(lines(&d)[..3], ["One→3", "By hand→4", ""]);
}

#[test]
fn a_paragraph_can_begin_with_a_heading() {
    // Word gives the character style that goes with a heading to a part of a paragraph.
    let part_of = |n: usize, text: &str| {
        format!(
            "<w:r><w:rPr><w:rStyle w:val=\"Heading{n}Char\"/></w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>"
        )
    };
    let link = |n: usize| {
        format!(
            "<w:style w:type=\"character\" w:styleId=\"Heading{n}Char\"><w:name w:val=\"Heading {n} Char\"/>\
             <w:link w:val=\"Heading{n}\"/></w:style>"
        )
    };
    let body = toc("TOC \\o \"1-2\"", &["x"])
        + &p(&(part_of(2, "Run") + &part_of(2, "-in. ") + &t("The text goes on.")))
        + &p(&(t("Not ") + &part_of(1, "at the beginning")))
        + &p(&(part_of(3, "Too deep. ") + &t("More.")));
    let mut file = files(&body);
    let styles = String::from_utf8(file.get("word/styles.xml").unwrap().to_vec()).unwrap();
    let all = [1, 2, 3].map(link).concat() + "</w:styles>";
    file.set("word/styles.xml", styles.replace("</w:styles>", &all).into_bytes());
    let mut d = read(file);
    touch(&mut d);
    freshen(&mut d);
    assert_eq!(lines(&d)[..3], ["Run-in. →3", "", "Run-in. The text goes on."]);
    let xml = part(&d, "word/document.xml");
    let end = xml.find("<w:bookmarkEnd").unwrap();
    assert!(
        xml.find("-in. ").unwrap() < end && end < xml.find("The text goes").unwrap(),
        "only that part is marked: {xml}"
    );
}

#[test]
fn a_heading_after_a_new_page_is_on_that_page() {
    let page = "<w:r><w:br w:type=\"page\"/></w:r>";
    let mut d = open(&(toc(USUAL, &["x"]) + &styled("Heading1", &(page.to_string() + &t("One"))) + &p("")));
    touch(&mut d);
    freshen(&mut d);
    let xml = part(&d, "word/document.xml");
    let (before, _) = xml.split_once("w:name=\"_Toc200000001\"").unwrap();
    assert!(before.contains("w:type=\"page\""), "the bookmark stands after the new page: {xml}");
}

#[test]
fn a_table_parts_styles_as_the_document_does() {
    // Word takes the sign that parts lists in the country of its user.
    let semi = "TOC \\h \\z \\t \"Heading 1;1;Heading 2;2\"";
    let plan = |code: &str| Plan::read(&Code::read(code)).unwrap();
    assert_eq!(plan(semi).code(), semi);
    assert_eq!(plan(&semi.replace(';', ",")).code(), semi.replace(';', ","));
    let mut file = files(&p(""));
    let settings = String::from_utf8(file.get("word/settings.xml").unwrap().to_vec()).unwrap();
    let here = settings.replace("<w:listSeparator w:val=\",\"/>", "<w:listSeparator w:val=\";\"/>");
    file.set("word/settings.xml", here.into_bytes());
    let mut d = read(file);
    let plan = Plan { styles: vec![("BAB".into(), 1), ("Sub".into(), 2)], ..Plan::default() };
    let here = at(&d, 0, 0);
    let c = Contents { plan, leader: None };
    d.edit(None, |e| e.insert_contents(here, &c, false, &mut Vec::new()).map(|_| None)).unwrap();
    assert!(part(&d, "word/document.xml").contains("\\t \"BAB;1;Sub;2\""));
}
