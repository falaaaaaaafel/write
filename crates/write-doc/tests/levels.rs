//! Lists of which each level is set, and chapter numbers that go with styles.
use write_doc::{
    Document, Editor, Paper, StyleDraft,
    format::Formats,
    levels::{CHAPTERS, LevelDraft, Levels, chapters},
    numbering::Suffix,
    package::Package,
    xml::namespace,
};

const STYLES: &str = "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Judul1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:keepNext/><w:ind w:left=\"99\"/><w:outlineLvl w:val=\"0\"/></w:pPr></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Judul2\"><w:name w:val=\"heading 2\"/><w:basedOn w:val=\"Judul1\"/><w:pPr><w:outlineLvl w:val=\"1\"/></w:pPr></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Appendix\"><w:name w:val=\"Appendix\"/><w:basedOn w:val=\"Judul1\"/></w:style>";

fn open(numbering: &str, body: &str) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "w15"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    p.set("word/styles.xml", format!("<w:styles{ns}>{STYLES}</w:styles>").into_bytes());
    let mime = "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";
    let list = p.add_part("word/numbering", "xml", mime, vec![]).unwrap();
    p.set(&list, format!("<w:numbering{ns}>{numbering}</w:numbering>").into_bytes());
    p.add_rel("word/document.xml", "numbering", &list, false).unwrap();
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}</w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

fn edit<T>(d: &mut Document, f: impl FnOnce(&mut Editor) -> write_doc::Result<T>) -> T {
    let mut out = None;
    d.edit(None, |e| {
        out = Some(f(e)?);
        Ok(None)
    })
    .unwrap();
    out.unwrap()
}

fn keep(e: &mut Editor, list: Option<i32>, levels: &Levels) -> write_doc::Result<i32> {
    Ok(e.keep_levels(&[(list, levels.clone())])?[0])
}

fn part(d: &Document, name: &str) -> String {
    String::from_utf8(Package::read(&d.save().unwrap()).unwrap().get(name).unwrap().to_vec()).unwrap()
}

fn style(d: &Document, id: &str) -> String {
    let all = part(d, "word/styles.xml");
    let from = all.find(&format!("w:styleId=\"{id}\"")).unwrap_or_else(|| panic!("no {id}"));
    let to = from + all[from..].find("</w:style>").unwrap();
    all[from..to].to_string()
}

/// The levels of the last list of a document.
fn lvls(d: &Document) -> String {
    let all = part(d, "word/numbering1.xml");
    let from = all.rfind("<w:abstractNum ").unwrap();
    let list = &all[from..from + all[from..].find("</w:abstractNum>").unwrap()];
    list[list.find("<w:lvl ").unwrap()..].to_string()
}

fn numbers(d: &Document) -> Vec<String> {
    let all = Formats::new(d.snapshot()).labels(d.snapshot().body());
    d.snapshot().body().paras().iter().map(|p| all.get(&p.id).map_or("-".into(), |l| l.text.clone())).collect()
}

fn p(style: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>")
}

/// As Word writes its own chapter numbers, seen in many documents.
#[test]
fn chapter_numbers_are_written_as_word_does() {
    let lvl = |n: usize, format: &str, link: &str, more: &str, text: &str, align: &str, ind: &str| {
        format!(
            "<w:lvl w:ilvl=\"{n}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/><w:pStyle w:val=\"{link}\"/>{more}\
             <w:lvlText w:val=\"{text}\"/><w:lvlJc w:val=\"{align}\"/><w:pPr><w:ind {ind}/></w:pPr></w:lvl>"
        )
    };
    let hang = |left: u32, hanging: u32| format!("w:left=\"{left}\" w:hanging=\"{hanging}\"");
    let flat = "w:left=\"0\" w:firstLine=\"0\"";
    let name = |n: usize| if n < 2 { format!("Judul{}", n + 1) } else { format!("Heading{}", n + 1) };

    let mut d = open("", "<w:p/>");
    edit(&mut d, |e| keep(e, None, &chapters(0)));
    let mut want = String::new();
    for n in 0..9 {
        let text: String = (1..=n + 1).map(|i| format!("%{i}")).collect::<Vec<_>>().join(".");
        let at = 432 + 144 * n as u32;
        want += &lvl(n, "decimal", &name(n), "", &text, "left", &hang(at, at));
    }
    assert_eq!(lvls(&d), want);

    let mut d = open("", "<w:p/>");
    let articles = (0..CHAPTERS).map(chapters).find(|c| c[0].text.starts_with("Article")).unwrap();
    edit(&mut d, |e| keep(e, None, &articles));
    let want = [
        lvl(0, "upperRoman", &name(0), "", "Article %1.", "left", flat),
        lvl(1, "decimalZero", &name(1), "<w:isLgl/>", "Section %1.%2", "left", flat),
        lvl(2, "lowerLetter", &name(2), "", "(%3)", "left", &hang(720, 432)),
        lvl(3, "lowerRoman", &name(3), "", "(%4)", "right", &hang(864, 144)),
        lvl(4, "decimal", &name(4), "", "%5)", "left", &hang(1008, 432)),
        lvl(5, "lowerLetter", &name(5), "", "%6)", "left", &hang(1152, 432)),
        lvl(6, "lowerRoman", &name(6), "", "%7)", "right", &hang(1296, 288)),
        lvl(7, "lowerLetter", &name(7), "", "%8.", "left", &hang(1440, 432)),
        lvl(8, "lowerRoman", &name(8), "", "%9.", "right", &hang(1584, 144)),
    ];
    assert_eq!(lvls(&d), want.concat());
}

#[test]
fn each_level_goes_with_its_style() {
    let mut d = open("", &(p("Judul1") + &p("Judul2") + &p("Judul2") + &p("Judul1") + &p("Judul2")));
    let num = edit(&mut d, |e| keep(e, None, &chapters(0)));
    assert_eq!(numbers(&d), ["1", "1.1", "1.2", "2", "2.1"]);
    // The first level is not written, and an indent of the style gives way to that of the list.
    let first = style(&d, "Judul1");
    let want = format!("<w:keepNext/><w:numPr><w:numId w:val=\"{num}\"/></w:numPr><w:outlineLvl w:val=\"0\"/></w:pPr>");
    assert!(first.contains(&want), "{first}");
    let second =
        format!("<w:numPr><w:ilvl w:val=\"1\"/><w:numId w:val=\"{num}\"/></w:numPr><w:outlineLvl w:val=\"1\"/>");
    assert!(style(&d, "Judul2").contains(&second));
    // Headings that the document did not have come with it.
    assert!(style(&d, "Heading9").contains("<w:ilvl w:val=\"8\"/>"));
    assert_eq!(Formats::new(d.snapshot()).chapter_lists(), [num]);
}

#[test]
fn every_scheme_reads_back_as_it_was() {
    for n in 0..CHAPTERS {
        let mut d = open("", "<w:p/>");
        let num = edit(&mut d, |e| keep(e, None, &chapters(n)));
        assert_eq!(Formats::new(d.snapshot()).levels(num).unwrap(), chapters(n), "scheme {n}");
    }
    let mut own = chapters(0);
    own[2] = LevelDraft {
        style: Some("Appendix".into()),
        format: "upperLetter".into(),
        text: "<%3> & \"%1\"".into(),
        start: 4,
        restart: 0,
        legal: true,
        follow: Suffix::Nothing,
        align: "center".into(),
        at: 36.0,
        text_at: 18.0,
    };
    own[3].restart = 1;
    own[4].style = None;
    let mut d = open("", "<w:p/>");
    let num = edit(&mut d, |e| keep(e, None, &own));
    assert_eq!(Formats::new(d.snapshot()).levels(num).unwrap(), own);
}

/// A list of Word with things that Write knows nothing of.
const WORDS: &str = "<w:abstractNum w:abstractNumId=\"4\" w15:restartNumberingAfterBreak=\"0\"><w:nsid w:val=\"11111111\"/><w:multiLevelType w:val=\"multilevel\"/><w:tmpl w:val=\"04090025\"/>\
    <w:lvl w:ilvl=\"0\" w:tplc=\"AA\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:pStyle w:val=\"Judul1\"/><w:lvlText w:val=\"%1\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:tabs><w:tab w:val=\"num\" w:pos=\"432\"/></w:tabs><w:ind w:left=\"432\" w:hanging=\"432\"/></w:pPr><w:rPr><w:color w:val=\"FF0000\"/></w:rPr></w:lvl>\
    <w:lvl w:ilvl=\"1\" w:tplc=\"BB\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.%2\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"576\" w:hanging=\"576\"/></w:pPr></w:lvl>\
    </w:abstractNum><w:num w:numId=\"7\"><w:abstractNumId w:val=\"4\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"5\"/></w:lvlOverride></w:num>";

#[test]
fn a_list_that_exists_changes_where_it_is() {
    let mut d = open(WORDS, &p("Judul1"));
    let mut levels = Formats::new(d.snapshot()).levels(7).unwrap();
    levels[0].text = "Bab %1".into();
    assert_eq!(edit(&mut d, |e| keep(e, Some(7), &levels)), 7);
    let all = part(&d, "word/numbering1.xml");
    assert!(all.contains("<w:lvlText w:val=\"Bab %1\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:tabs><w:tab w:val=\"num\" w:pos=\"432\"/></w:tabs><w:ind w:left=\"432\" w:hanging=\"432\"/></w:pPr><w:rPr><w:color w:val=\"FF0000\"/></w:rPr></w:lvl>"), "{all}");
    // What did not change stays as it was, word for word. The name of the scheme it was made from goes.
    let second = &WORDS[WORDS.find("<w:lvl w:ilvl=\"1\"").unwrap()..WORDS.find("</w:abstractNum>").unwrap()];
    assert!(all.contains(second));
    assert!(!all.contains("w:tmpl") && all.contains("w:startOverride w:val=\"5\""));

    levels[0].start = 3;
    edit(&mut d, |e| keep(e, Some(7), &levels));
    let all = part(&d, "word/numbering1.xml");
    assert!(all.contains("<w:start w:val=\"3\"/>") && !all.contains("w:startOverride"), "the new start counts: {all}");
}

#[test]
fn a_style_that_leaves_the_list_has_no_number() {
    let body = p("Judul1") + &p("Judul2") + &p("Appendix");
    let mut d = open("", &body);
    let num = edit(&mut d, |e| keep(e, None, &chapters(0)));
    let mut levels = chapters(0);
    levels[1].style = None;
    edit(&mut d, |e| keep(e, Some(num), &levels));
    // Heading 2 is based on heading 1 here and would have its number.
    assert!(style(&d, "Judul2").contains("<w:numPr><w:numId w:val=\"0\"/></w:numPr>"));
    assert_eq!(numbers(&d), ["1", "-", "2"]);

    levels.iter_mut().for_each(|l| l.style = None);
    edit(&mut d, |e| keep(e, Some(num), &levels));
    assert_eq!(numbers(&d), ["-", "-", "-"]);
    assert!(!style(&d, "Judul1").contains("numPr") && !style(&d, "Heading3").contains("numPr"));
    assert!(!part(&d, "word/numbering1.xml").contains("w:pStyle"));
    assert!(Formats::new(d.snapshot()).chapter_lists().is_empty());
}

#[test]
fn a_style_belongs_to_one_list_and_one_level() {
    let mut d = open(WORDS, &(p("Judul1") + &p("Judul2")));
    let mut levels: Levels = chapters(0);
    levels[1].style = levels[0].style.clone();
    let num = edit(&mut d, |e| keep(e, None, &levels));
    assert_ne!(num, 7);
    let all = part(&d, "word/numbering1.xml");
    assert_eq!(all.matches("<w:pStyle w:val=\"Judul1\"/>").count(), 1, "{all}");
    assert_eq!(numbers(&d), ["1", "-"]);
}

/// What a button of Word for simple lists makes, with only the levels that are used.
#[test]
fn a_simple_list_becomes_one_of_several_levels() {
    let list = "<w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.\"/><w:lvlJc w:val=\"left\"/></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";
    let mut d = open(list, "<w:p/>");
    let mut levels = Formats::new(d.snapshot()).levels(1).unwrap();
    levels[1].format = "lowerLetter".into();
    levels[1].text = "%2)".into();
    edit(&mut d, |e| keep(e, Some(1), &levels));
    let all = lvls(&d);
    assert_eq!(all.matches("<w:lvl ").count(), 2, "{all}");
    assert!(all.ends_with("<w:numFmt w:val=\"lowerLetter\"/><w:suff w:val=\"nothing\"/><w:lvlText w:val=\"%2)\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"360\" w:firstLine=\"0\"/></w:pPr></w:lvl>"), "{all}");
    assert!(part(&d, "word/numbering1.xml").contains("w:val=\"multilevel\""));
}

/// Some lists only point at a list style, which has the levels.
#[test]
fn a_list_that_points_at_a_list_style_changes_there() {
    let list = WORDS.replace("<w:lvl w:ilvl=\"0\"", "<w:styleLink w:val=\"Bab\"/><w:lvl w:ilvl=\"0\"")
        .replacen("<w:num ", "<w:abstractNum w:abstractNumId=\"5\"><w:multiLevelType w:val=\"multilevel\"/><w:numStyleLink w:val=\"Bab\"/></w:abstractNum><w:num ", 1)
        + "<w:num w:numId=\"8\"><w:abstractNumId w:val=\"5\"/></w:num>";
    let own = "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"1\"/><w:numId w:val=\"8\"/></w:numPr></w:pPr></w:p>";
    let mut d = open(&list, own);
    let mut levels = Formats::new(d.snapshot()).levels(8).unwrap();
    levels[1].text = "§ %2".into();
    edit(&mut d, |e| keep(e, Some(8), &levels));
    assert_eq!(numbers(&d), ["§ 1"]);
    let all = part(&d, "word/numbering1.xml");
    assert!(all.contains("<w:numStyleLink w:val=\"Bab\"/></w:abstractNum>"), "{all}");
}

fn lvl(n: usize, format: &str, text: &str, more: &str) -> String {
    format!(
        "<w:lvl w:ilvl=\"{n}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/><w:lvlText w:val=\"{text}\"/>{more}</w:lvl>"
    )
}

fn list_of(levels: &str, own: &str) -> String {
    format!(
        "<w:abstractNum w:abstractNumId=\"4\"><w:multiLevelType w:val=\"multilevel\"/>{levels}</w:abstractNum>\
         <w:num w:numId=\"7\"><w:abstractNumId w:val=\"4\"/>{own}</w:num><w:num w:numId=\"8\"><w:abstractNumId w:val=\"4\"/></w:num>"
    )
}

fn item(num: i32, l: usize) -> String {
    format!(
        "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"{l}\"/><w:numId w:val=\"{num}\"/></w:numPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"
    )
}

#[test]
fn a_level_that_one_list_has_of_its_own_stays_its_own() {
    let own = |l: usize, lvl: String| format!("<w:lvlOverride w:ilvl=\"{l}\">{lvl}</w:lvlOverride>");
    let list = list_of(
        &(lvl(0, "decimal", "%1.", "") + &lvl(1, "decimal", "%2.", "")),
        &own(1, lvl(1, "upperLetter", "Part %2)", "<w:lvlJc w:val=\"left\"/>")),
    );
    let mut d = open(&list, &(item(7, 0) + &item(7, 1) + &item(8, 0) + &item(8, 1)));
    assert_eq!(numbers(&d), ["1.", "Part A)", "2.", "1."]);
    let of = |d: &Document| Formats::new(d.snapshot()).levels(7).unwrap();

    // What another level says stays.
    let mut levels = of(&d);
    levels[0].text = "%1)".into();
    edit(&mut d, |e| keep(e, Some(7), &levels));
    assert_eq!(numbers(&d), ["1)", "Part A)", "2)", "1."]);
    assert_eq!(of(&d), levels);

    // And it is there that this level changes.
    levels[1].text = "Section %2)".into();
    edit(&mut d, |e| keep(e, Some(7), &levels));
    assert_eq!(numbers(&d), ["1)", "Section A)", "2)", "1."]);
    assert_eq!(of(&d), levels);

    // Except for where it begins, which all lists that count together share (NU-03).
    levels[1].start = 3;
    edit(&mut d, |e| keep(e, Some(7), &levels));
    assert_eq!(numbers(&d), ["1)", "Section C)", "2)", "3."]);
    assert_eq!(of(&d), levels);
}

#[test]
fn a_style_keeps_its_indent_while_its_level_does() {
    let mut d = open("", &p("Judul1"));
    let num = edit(&mut d, |e| keep(e, None, &chapters(0)));
    let indented = |d: &Document| style(d, "Judul1").contains("<w:ind w:left=\"1440\"/>");
    edit(&mut d, |e| {
        let mut s = StyleDraft::of(e.snapshot(), "Judul1").unwrap();
        s.para = s.para.with("ind", Some("<w:ind w:left=\"1440\"/>"));
        e.keep_style(&s)
    });
    assert!(indented(&d));
    let mut levels = Formats::new(d.snapshot()).levels(num).unwrap();
    levels[0].text = "Bab %1".into();
    edit(&mut d, |e| keep(e, Some(num), &levels));
    assert_eq!((numbers(&d), indented(&d)), (vec!["Bab 1".to_string()], true));
    // A new place for the number is one for all that has it.
    levels[0].text_at = 50.0;
    edit(&mut d, |e| keep(e, Some(num), &levels));
    assert!(!indented(&d));
}

#[test]
fn a_new_place_and_a_new_sign_leave_the_rest_of_a_level() {
    let ind = "<w:pPr><w:ind w:start=\"720\" w:right=\"300\" w:hanging=\"360\" w:hangingChars=\"5\"/></w:pPr>";
    let more = format!("<w:lvlPicBulletId w:val=\"0\"/><w:lvlJc w:val=\"left\"/>{ind}<w:rPr><w:b/></w:rPr>");
    let mut d = open(&list_of(&lvl(0, "bullet", "•", &more), ""), &item(7, 0));
    let mut levels = Formats::new(d.snapshot()).levels(7).unwrap();
    (levels[0].at, levels[0].text_at) = (10.0, 40.0);
    edit(&mut d, |e| keep(e, Some(7), &levels));
    let first = |d: &Document| lvls(d).split("</w:lvl>").next().unwrap().to_string();
    let now = first(&d);
    assert!(now.contains("<w:ind w:right=\"300\" w:left=\"800\" w:hanging=\"600\"/>"), "{now}");
    assert!(now.contains("w:lvlPicBulletId"), "{now}");
    (levels[0].format, levels[0].text) = ("decimal".into(), "%1.".into());
    edit(&mut d, |e| keep(e, Some(7), &levels));
    let now = first(&d);
    assert!(!now.contains("w:lvlPicBulletId") && now.contains("<w:b/>"), "{now}");
}
