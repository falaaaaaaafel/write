//! Changing how text looks: what is written, and what is left to the style.
use write_doc::{
    Capitals,
    CharChange::{self, *},
    Document, Edge, Line, Paper,
    ParaChange::{self, *},
    Pos, Selection, Snapshot, StyleDraft,
    format::*,
    lists::{BULLETS, ListKind, NUMBERS, OUTLINES},
    model::*,
    package::Package,
    table::{Laid, TableChange},
    theme::Paint,
    xml::{El, namespace, parse_fragment},
};

const STYLES: &str = "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\" w:cs=\"Arial\" w:eastAsia=\"SimSun\"/><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr></w:rPrDefault>\
    <w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"259\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
    <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Head\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:uiPriority w:val=\"9\"/><w:qFormat/><w:rsid w:val=\"00AA\"/>\
      <w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"240\" w:beforeAutospacing=\"1\"/><w:ind w:left=\"720\" w:hanging=\"360\"/><w:tabs><w:tab w:val=\"left\" w:pos=\"1440\"/><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"9000\"/></w:tabs></w:pPr>\
      <w:rPr><w:b/><w:bCs/><w:color w:val=\"FF0000\"/><w:sz w:val=\"32\"/><w:szCs w:val=\"32\"/><w:u w:val=\"single\"/></w:rPr></w:style>\
    <w:style w:type=\"character\" w:styleId=\"Strong\"><w:name w:val=\"Strong\"/><w:rPr><w:b/><w:bCs/></w:rPr></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Lists\"><w:name w:val=\"List Paragraph\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:ind w:left=\"720\"/></w:pPr></w:style>\
    <w:style w:type=\"paragraph\" w:styleId=\"Numbered\"><w:name w:val=\"Numbered\"/><w:pPr><w:numPr><w:numId w:val=\"1\"/></w:numPr></w:pPr></w:style>";

fn document() -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let w = format!(" xmlns:w=\"{}\"", namespace("w").unwrap());
    p.set("word/styles.xml", format!("<w:styles{w}>{STYLES}</w:styles>").into_bytes());
    let mut d = Document::open(&p.write().unwrap()).unwrap();
    d.edit(None, |e| e.new_list(&ListKind::Outline(0), 0).map(|_| None)).unwrap();
    d
}

fn formats() -> Formats {
    Formats::new(document().snapshot())
}

/// With one more style.
fn formats_with(style: &str) -> Formats {
    let mut p = Package::read(&document().save().unwrap()).unwrap();
    let all = String::from_utf8(p.get("word/styles.xml").unwrap().to_vec()).unwrap();
    p.set("word/styles.xml", all.replace("</w:styles>", &format!("{style}</w:styles>")).into_bytes());
    Formats::new(Document::open(&p.write().unwrap()).unwrap().snapshot())
}

fn props(xml: &str) -> Props {
    write_doc::props_of(&parse_fragment(&format!("<x>{xml}</x>")).unwrap())
}

fn say(p: &Props) -> String {
    p.iter().map(|(_, x)| x).collect()
}

/// The properties of a run in a paragraph with this style after some changes.
fn run(style: &str, start: &str, changes: &[CharChange]) -> String {
    let f = formats();
    say(&changes.iter().fold(props(start), |p, c| f.change_run(style, None, &p, c)))
}

fn para(start: &str, changes: &[ParaChange]) -> String {
    let f = formats();
    say(&changes.iter().fold(props(start), |p, c| f.change_para(&f.style_of(&p), None, &p, c)))
}

const HEAD: &str = "<w:pStyle w:val=\"Head\"/>";

#[test]
fn lines_around_paragraphs() {
    let side =
        |name: &str, space: u8| format!("<w:{name} w:color=\"auto\" w:val=\"single\" w:sz=\"4\" w:space=\"{space}\"/>");
    let around =
        |sides: &[(&str, u8)]| format!("<w:pBdr>{}</w:pBdr>", sides.iter().map(|s| side(s.0, s.1)).collect::<String>());
    let line = Some(Line { style: LineStyle::Single, width: 0.5, color: None });
    let lines = |edge, line| ParaChange::Lines(edge, line);
    // Word leaves this much room when nobody says how much.
    assert_eq!(para("", &[lines(Edge::Bottom, line)]), around(&[("bottom", 1)]));
    let four = [("top", 1), ("left", 4), ("bottom", 1), ("right", 4)];
    assert_eq!(para("", &[lines(Edge::Outside, line)]), around(&four));
    assert_eq!(para("", &[lines(Edge::InsideH, line)]), around(&[("between", 1)]));
    let five = [&four[..], &[("between", 1)]].concat();
    assert_eq!(para("", &[lines(Edge::All, line)]), around(&five));
    assert_eq!(para("", &[lines(Edge::All, line), lines(Edge::All, None)]), "");
    assert_eq!(
        para("", &[lines(Edge::All, line), lines(Edge::Left, None)]),
        around(&[five[0], five[2], five[3], five[4]])
    );
    // Paragraphs have nothing upright between them.
    assert_eq!(para("", &[lines(Edge::InsideV, line)]), "");
    // The room that a line has stays, and so does a line beside the text that Word has no button for.
    let old = "<w:pBdr><w:top w:val=\"double\" w:sz=\"8\" w:space=\"12\"/><w:bar w:val=\"single\"/></w:pBdr>";
    let new = format!("<w:pBdr>{}<w:bar w:val=\"single\"/></w:pBdr>", side("top", 12));
    assert_eq!(para(old, &[lines(Edge::Top, line)]), new);
}

#[test]
fn what_the_style_says_about_lines_and_grounds() {
    let lines = "<w:pBdr><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"auto\"/></w:pBdr>";
    let f = formats_with(&format!(
        "<w:style w:type=\"paragraph\" w:styleId=\"Lined\"><w:pPr>{lines}<w:shd w:val=\"clear\" w:fill=\"EEEEEE\"/></w:pPr></w:style>"
    ));
    let style = "<w:pStyle w:val=\"Lined\"/>";
    let to = |c: ParaChange| say(&f.change_para("Lined", None, &props(style), &c));
    let line = Some(Line { style: LineStyle::Single, width: 0.5, color: None });
    assert_eq!(to(ParaChange::Lines(Edge::Bottom, line)), style);
    assert_eq!(to(ParaChange::Lines(Edge::Bottom, None)), format!("<w:pBdr><w:bottom w:val=\"nil\"/></w:pBdr>{style}"));
    assert_eq!(to(ParaChange::Shade(Some(Paint::plain(Rgb(0xEE, 0xEE, 0xEE))))), style);
    let none = "<w:shd w:fill=\"auto\" w:val=\"clear\" w:color=\"auto\"/>";
    assert_eq!(to(ParaChange::Shade(None)), format!("{style}{none}"));
    let blue = "<w:shd w:fill=\"0000FF\" w:val=\"clear\" w:color=\"auto\"/>";
    assert_eq!(para("", &[ParaChange::Shade(Some(Paint::plain(Rgb(0, 0, 255))))]), blue);
    assert_eq!(para(blue, &[ParaChange::Shade(None)]), "");
}

#[test]
fn letters_only_say_what_the_style_does_not() {
    assert_eq!(run("Normal", "", &[Bold(true)]), "<w:b/><w:bCs/>");
    assert_eq!(run("Normal", "", &[Bold(true), Bold(false)]), "");
    assert_eq!(run("Head", "", &[Bold(true)]), "");
    assert_eq!(run("Head", "", &[Bold(false)]), "<w:b w:val=\"0\"/><w:bCs w:val=\"0\"/>");
    assert_eq!(run("Head", "", &[Bold(false), Bold(true)]), "");
    assert_eq!(run("Head", "", &[Underline(None)]), "<w:u w:val=\"none\"/>");
    assert_eq!(run("Normal", "", &[Underline(Some("wave"))]), "<w:u w:val=\"wave\"/>");
    assert_eq!(run("Head", "", &[Size(12.0)]), "<w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/>");
    assert_eq!(run("Head", "", &[Size(12.0), Size(16.0)]), "");
    assert_eq!(run("Head", "", &[Size(10.5), Grow(true), Grow(true)]), "<w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/>");
    assert_eq!(run("Head", "", &[Nudge(true)]), "<w:sz w:val=\"34\"/><w:szCs w:val=\"34\"/>");
    assert_eq!(run("Head", "", &[Color(None)]), "<w:color w:val=\"auto\"/>");
    assert_eq!(run("Normal", "", &[Color(None)]), "");
    assert_eq!(run("Normal", "<w:highlight w:val=\"yellow\"/>", &[Highlight(None)]), "");
    assert_eq!(run("Normal", "<w:dstrike/>", &[Strike(false)]), "");
}

#[test]
fn letters_have_more_than_the_ribbon_shows() {
    assert_eq!(run("Normal", "", &[Case(Capitals::Small)]), "<w:smallCaps/>");
    assert_eq!(run("Normal", "<w:smallCaps/>", &[Case(Capitals::All)]), "<w:caps/>");
    assert_eq!(run("Normal", "<w:caps/><w:smallCaps/>", &[Case(Capitals::AsTyped)]), "");
    // One line through the letters or two, and not both.
    assert_eq!(run("Normal", "<w:strike/>", &[DoubleStrike(true)]), "<w:dstrike/>");
    assert_eq!(run("Normal", "<w:dstrike/>", &[DoubleStrike(false)]), "");
    assert_eq!(run("Normal", "", &[Hidden(true)]), "<w:vanish/>");
    assert_eq!(run("Normal", "", &[Hidden(true), Hidden(false)]), "");
    // Lengths in twentieths, heights in halves, widths in percent.
    assert_eq!(run("Normal", "", &[CharChange::Spacing(1.5)]), "<w:spacing w:val=\"30\"/>");
    assert_eq!(run("Normal", "", &[CharChange::Spacing(-0.5), CharChange::Spacing(0.0)]), "");
    assert_eq!(run("Normal", "", &[Raise(-3.0)]), "<w:position w:val=\"-6\"/>");
    assert_eq!(run("Normal", "", &[Stretch(1.5)]), "<w:w w:val=\"150\"/>");
    assert_eq!(run("Normal", "", &[Stretch(0.5), Stretch(1.0)]), "");
    assert_eq!(run("Normal", "", &[Kern(Some(14.0))]), "<w:kern w:val=\"28\"/>");
    // It says so even where the letters are too small for it now.
    assert_eq!(run("Normal", "<w:kern w:val=\"28\"/>", &[Kern(Some(20.0))]), "<w:kern w:val=\"40\"/>");
    assert_eq!(run("Normal", "<w:kern w:val=\"28\"/>", &[Kern(None)]), "");
}

#[test]
fn a_line_below_letters_keeps_its_colour() {
    let red = Some(Paint::plain(Rgb(255, 0, 0)));
    assert_eq!(run("Normal", "", &[UnderlineColor(red)]), "", "there is no line to colour");
    let lined = run("Normal", "", &[Underline(Some("single")), UnderlineColor(red)]);
    assert_eq!(lined, "<w:u w:val=\"single\" w:color=\"FF0000\"/>");
    assert_eq!(run("Normal", &lined, &[Underline(Some("wave"))]), "<w:u w:val=\"wave\" w:color=\"FF0000\"/>");
    assert_eq!(run("Normal", &lined, &[UnderlineColor(None)]), "<w:u w:val=\"single\"/>");
    assert_eq!(run("Normal", &lined, &[Underline(None)]), "");
    // The line that comes with the style gets a colour by hand.
    assert_eq!(run("Head", "", &[UnderlineColor(red)]), lined);
}

#[test]
fn letters_in_a_box_and_on_a_ground() {
    let line = Line { style: LineStyle::Single, width: 0.5, color: None };
    let boxed = "<w:bdr w:color=\"auto\" w:val=\"single\" w:sz=\"4\" w:space=\"0\"/>";
    assert_eq!(run("Normal", "", &[Boxed(Some(line))]), boxed);
    assert_eq!(run("Normal", boxed, &[Boxed(None)]), "");
    let grey = Some(Paint::plain(Rgb(0xD9, 0xD9, 0xD9)));
    let shaded = "<w:shd w:fill=\"D9D9D9\" w:val=\"clear\" w:color=\"auto\"/>";
    assert_eq!(run("Normal", "", &[CharChange::Shade(grey)]), shaded);
    assert_eq!(run("Normal", shaded, &[CharChange::Shade(None)]), "");
}

#[test]
fn a_font_replaces_the_theme_font_and_spares_other_scripts() {
    let themed = "<w:rFonts w:asciiTheme=\"minorHAnsi\" w:hAnsiTheme=\"minorHAnsi\" w:eastAsia=\"MS Mincho\"/>";
    assert_eq!(
        run("Normal", themed, &[Font("Georgia".into())]),
        "<w:rFonts w:eastAsia=\"MS Mincho\" w:ascii=\"Georgia\" w:hAnsi=\"Georgia\" w:cs=\"Georgia\"/>"
    );
    assert_eq!(run("Normal", "", &[Font("Georgia".into()), Font("Arial".into())]), "");
    assert_eq!(run("Normal", "", &[EastFont("SimHei".into())]), "<w:rFonts w:eastAsia=\"SimHei\"/>");
}

#[test]
fn clearing_letters_keeps_what_is_not_looks() {
    let start = "<w:b/><w:lang w:val=\"id-ID\"/><w:rStyle w:val=\"Strong\"/><w14:glow/><w:rtl/>";
    assert_eq!(run("Normal", start, &[CharChange::Clear]), "<w:lang w:val=\"id-ID\"/><w:rtl/>");
    assert_eq!(
        run("Normal", "<w:sz w:val=\"40\"/>", &[CharChange::Style(Some("Strong".into()))]),
        "<w:rStyle w:val=\"Strong\"/>"
    );
}

#[test]
fn paragraphs_only_say_what_the_style_does_not() {
    assert_eq!(para("", &[Align(write_doc::format::Align::Left)]), "");
    assert_eq!(para(HEAD, &[Align(write_doc::format::Align::Center)]), HEAD);
    assert_eq!(para("", &[Align(write_doc::format::Align::Justify)]), "<w:jc w:val=\"both\"/>");
    // In text from right to left, files mean the other side.
    assert_eq!(para("<w:bidi/>", &[Align(write_doc::format::Align::Left)]), "<w:bidi/><w:jc w:val=\"right\"/>");
    assert_eq!(para("", &[Left(36.0), First(-18.0)]), "<w:ind w:left=\"720\" w:hanging=\"360\"/>");
    assert_eq!(para("", &[First(-18.0), First(18.0)]), "<w:ind w:firstLine=\"360\"/>");
    assert_eq!(para(HEAD, &[First(0.0)]), format!("<w:ind w:firstLine=\"0\"/>{HEAD}"));
    assert_eq!(para(HEAD, &[Left(36.0), First(-18.0)]), HEAD);
    assert_eq!(para("", &[After(8.0)]), "");
    assert_eq!(
        para("", &[After(0.0), Line(LineHeight::Multiple(1.0))]),
        "<w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>"
    );
    assert_eq!(para("", &[Line(LineHeight::Exact(14.5))]), "<w:spacing w:line=\"290\" w:lineRule=\"exact\"/>");
    // The style leaves the space to Word, which has to be taken back too.
    assert_eq!(para(HEAD, &[Before(12.0)]), format!("{HEAD}<w:spacing w:before=\"240\" w:beforeAutospacing=\"0\"/>"));
    assert_eq!(para("", &[KeepNext(true), WidowControl(true)]), "<w:keepNext/>");
    assert_eq!(para("", &[WidowControl(false)]), "<w:widowControl w:val=\"0\"/>");
}

#[test]
fn tabs_take_away_those_of_the_style() {
    let tab = |at: f32, align, leader| Tab { at, align, leader };
    let keep = tab(450.0, TabAlign::Right, Some('.'));
    assert_eq!(para(HEAD, &[Tabs(vec![tab(72.0, TabAlign::Left, None), keep])]), HEAD);
    let xml = para(HEAD, &[Tabs(vec![tab(36.0, TabAlign::Decimal, None), keep])]);
    assert_eq!(
        xml,
        format!(
            "{HEAD}<w:tabs><w:tab w:val=\"decimal\" w:pos=\"720\"/><w:tab w:val=\"clear\" w:pos=\"1440\"/></w:tabs>"
        )
    );
    assert_eq!(formats().para(&props(&xml), None).tabs, [tab(36.0, TabAlign::Decimal, None), keep]);
    assert_eq!(para(&xml, &[Tabs(vec![])]).matches("clear").count(), 2);
}

#[test]
fn a_style_replaces_what_was_set_by_hand() {
    let own = "<w:jc w:val=\"right\"/><w:rPr><w:b/></w:rPr><w:sectPr/><w:keepNext/>";
    assert_eq!(para(own, &[ParaChange::Style("Head".into())]), format!("{HEAD}<w:rPr><w:b/></w:rPr><w:sectPr/>"));
    assert_eq!(para(HEAD, &[ParaChange::Style("Normal".into())]), "");
    assert_eq!(para(&format!("{HEAD}{own}"), &[ParaChange::Clear]), format!("{HEAD}<w:rPr><w:b/></w:rPr><w:sectPr/>"));
}

#[test]
fn deeper_and_back() {
    let ind = |n: u32| format!("<w:ind w:left=\"{n}\"/>");
    assert_eq!(para("", &[Deeper(true)]), ind(720));
    assert_eq!(para(&ind(800), &[Deeper(true)]), ind(1440));
    assert_eq!(para(&ind(800), &[Deeper(false)]), ind(720));
    assert_eq!(para(&ind(720), &[Deeper(false), Deeper(false)]), "");
    let list = |n: usize| {
        format!("<w:numPr><w:ilvl w:val=\"{n}\"/><w:numId w:val=\"1\"/></w:numPr><w:pStyle w:val=\"Lists\"/>")
    };
    assert_eq!(para("", &[List(Some((1, 0)))]), list(0));
    assert_eq!(para("", &[List(Some((1, 0))), Deeper(true), Deeper(true), Deeper(false)]), list(1));
    assert_eq!(para(&list(0), &[Deeper(false)]), list(0));
    assert_eq!(para(&list(2), &[List(None)]), "");
    let named = "<w:pStyle w:val=\"Numbered\"/>";
    assert_eq!(
        para(named, &[List(None)]),
        format!("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>{named}")
    );
}

#[test]
fn the_first_line_stays_when_the_others_go_in() {
    let ind = |left: u32, hanging: u32| format!("<w:ind w:left=\"{left}\" w:hanging=\"{hanging}\"/>");
    assert_eq!(para("", &[Hang(true)]), ind(720, 720));
    assert_eq!(para("", &[Hang(true), Hang(true)]), ind(1440, 1440));
    assert_eq!(para(&ind(1440, 720), &[Hang(false)]), "<w:ind w:left=\"720\"/>");
    assert_eq!(para(&ind(1000, 200), &[Hang(false)]), "<w:ind w:left=\"800\"/>");
    let plain = "<w:ind w:left=\"720\"/>";
    assert_eq!(para(plain, &[Hang(false)]), plain);
    assert_eq!(para("", &[Hang(true), Hang(false), Hang(false)]), "");
}

#[test]
fn lists_are_known_again() {
    let kinds = (0..BULLETS.len())
        .map(ListKind::bullet)
        .chain((0..NUMBERS.len()).map(ListKind::number))
        .chain((0..OUTLINES.len()).map(ListKind::Outline));
    let mut d = document();
    for kind in kinds {
        for at in [0, 2] {
            let mut num = 0;
            d.edit(None, |e| {
                num = e.new_list(&kind, at)?;
                Ok(None)
            })
            .unwrap();
            let f = Formats::new(d.snapshot());
            assert_eq!(f.numbering.kind(num, at), Some(kind.clone()), "{kind:?} at {at}");
        }
    }
    // Saving puts them where Word looks for them, the definitions before their use.
    let d = Document::open(&d.save().unwrap()).unwrap();
    let keys: Vec<_> = d.snapshot().numbering.keys().map(|k| k.split(':').next().unwrap()).collect();
    assert!(keys.is_sorted() && keys.len() == 2 * 37, "{}", keys.len());
}

#[test]
fn a_list_begins_again_at_a_number() {
    let mut d = document();
    let first = d.snapshot().body().paras()[0].id;
    let mut num = 0;
    d.edit(None, |e| {
        num = e.restart_list(1, 0, 5)?;
        let ids = e.insert_xml(first, true, "<w:p/><w:p/><w:p/>")?;
        for (id, n) in ids.iter().zip([1, num, num]) {
            e.set_prop(
                *id,
                "numPr",
                Some(&format!("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{n}\"/></w:numPr>")),
            )?;
        }
        Ok(None)
    })
    .unwrap();
    let labels = Formats::new(d.snapshot()).labels(d.snapshot().body());
    let read: Vec<_> =
        d.snapshot().body().paras().iter().filter_map(|p| Some(labels.get(&p.id)?.text.clone())).collect();
    assert_eq!(read, ["1)", "5)", "6)"]);
}

#[test]
fn a_palette_from_the_theme_or_without_one() {
    let d = document();
    let plain = d.snapshot().theme.palette();
    assert_eq!((plain.len(), plain[0][0].1.rgb), (10, Rgb(255, 255, 255)));
    assert_eq!(
        run("Normal", "", &[Color(Some(plain[1][1].1))]),
        "<w:color w:val=\"808080\"/>".replace("808080", "7F7F7F")
    );
    let mut p = Package::read(&d.save().unwrap()).unwrap();
    let slots = ["dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6"];
    let colors = ["000000", "FFFFFF", "44546A", "E7E6E6", "4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5", "70AD47"];
    let slots: String =
        slots.iter().zip(colors).map(|(s, c)| format!("<a:{s}><a:srgbClr val=\"{c}\"/></a:{s}>")).collect();
    let xml = format!(
        "<a:theme xmlns:a=\"{}\"><a:themeElements><a:clrScheme name=\"x\">{slots}</a:clrScheme></a:themeElements></a:theme>",
        namespace("a").unwrap()
    );
    let part = p
        .add_part(
            "word/theme/theme",
            "xml",
            "application/vnd.openxmlformats-officedocument.theme+xml",
            xml.into_bytes(),
        )
        .unwrap();
    p.add_rel("word/document.xml", "theme", &part, false).unwrap();
    let mut d = Document::open(&p.write().unwrap()).unwrap();
    let themed = d.snapshot().theme.palette();
    // The names are those of Word.
    let names = [(0, 1), (1, 1), (4, 0), (4, 1), (4, 5), (9, 4)].map(|(i, k): (usize, usize)| themed[i][k].0.clone());
    assert_eq!(
        names,
        [
            "Background 1, Darker 5%",
            "Text 1, Lighter 50%",
            "Accent 1",
            "Accent 1, Lighter 80%",
            "Accent 1, Darker 50%",
            "Accent 6, Darker 25%"
        ]
    );
    let f = Formats::new(d.snapshot());
    let xml = f.change_run("Normal", None, &Props::default(), &Color(Some(themed[4][3].1)));
    // Word writes 8EAADB for this one; its rounding differs by one step.
    assert_eq!(say(&xml), "<w:color w:val=\"8FAADC\" w:themeColor=\"accent1\" w:themeTint=\"99\"/>");
    assert_eq!(f.run("Normal", None, &xml).color, Some(themed[4][3].1.rgb));
    // Behind a cell the same colour goes by other names.
    let at = Pos { para: d.snapshot().body().paras()[0].id, at: 0 };
    let cell = |s: &Snapshot, at: Pos| s.cells(Selection::caret(at)).unwrap();
    d.edit(None, |e| e.insert_table(at, 1, 1, 100.0).map(|at| Some(Selection::caret(at)))).unwrap();
    let range = cell(d.snapshot(), Pos { para: d.snapshot().body().paras()[0].id, at: 0 });
    let shade = TableChange::Shade(Some(themed[4][3].1));
    d.edit(None, |e| e.change_table(&range, &shade, &Laid::default())).unwrap();
    let xml = Package::read(&d.save().unwrap()).unwrap().get("word/document.xml").unwrap().to_vec();
    let xml = String::from_utf8(xml).unwrap();
    assert!(xml.contains("w:fill=\"8FAADC\" w:themeFill=\"accent1\" w:themeFillTint=\"99\""), "{xml}");
}

#[test]
fn styles_are_made_changed_and_kept() {
    let mut d = document();
    let f = formats();
    let mut s = StyleDraft::of(d.snapshot(), "Head").unwrap();
    s.name = "Big one".into();
    s.change_run(&f, &Bold(false));
    s.change_run(&f, &Italic(true));
    s.change_para(&f, &ParaChange::Align(write_doc::format::Align::Right));
    assert_eq!(
        (s.look(&f).0.align, s.look(&f).1.italic, s.look(&f).1.bold),
        (write_doc::format::Align::Right, true, false)
    );
    d.edit(None, |e| e.keep_style(&s).map(|_| None)).unwrap();
    let xml = d.snapshot().styles.get("style:Head").unwrap().to_string();
    // What Write does not change is still there, and the parts are in the order Word asks for.
    let order = ["w:name", "w:basedOn", "w:next", "w:uiPriority", "w:qFormat", "w:rsid", "w:pPr", "w:rPr"];
    let places: Vec<_> =
        order.iter().map(|n| xml.find(&format!("<{n}")).unwrap_or_else(|| panic!("{n} in {xml}"))).collect();
    assert!(places.is_sorted(), "{xml}");
    let f = Formats::new(d.snapshot());
    assert_eq!(f.run("Head", None, &Props::default()), s.look(&f).1);

    let (para, letters) = (props("<w:pStyle w:val=\"Head\"/><w:keepNext/><w:sectPr/>"), props("<w:sz w:val=\"50\"/>"));
    let new = StyleDraft::new("my  own style!", Some("Head".into()), &para, &letters);
    d.edit(None, |e| {
        e.keep_style(&new).map(|id| {
            assert_eq!(&*id, "MyOwnStyle");
            None
        })
    })
    .unwrap();
    let f = Formats::new(d.snapshot());
    let look = f.run("MyOwnStyle", None, &Props::default());
    assert_eq!((look.size, look.italic), (25.0, true));
    assert!(f.info("MyOwnStyle").unwrap().quick && f.para(&props("<w:pStyle w:val=\"MyOwnStyle\"/>"), None).keep_next);

    // A style cannot end up being based on itself.
    let mut head = StyleDraft::of(d.snapshot(), "Head").unwrap();
    head.based_on = Some("MyOwnStyle".into());
    d.edit(None, |e| e.keep_style(&head).map(|_| None)).unwrap();
    let kept: El = d.snapshot().styles.get("style:Head").unwrap();
    assert!(kept.get("w:basedOn").is_none());
}

#[test]
fn built_in_styles_fit_into_any_document() {
    let mut d = document();
    let missing = StyleDraft::missing(&formats());
    let names: Vec<_> = missing.iter().map(|(s, _)| s.name.as_str()).collect();
    for n in ["No Spacing", "heading 2", "heading 6", "Title", "Quote", "Emphasis"] {
        assert!(names.contains(&n), "{n} in {names:?}");
    }
    // What the document has itself, under whatever id, is not offered a second time.
    for n in ["Normal", "heading 1", "List Paragraph", "Strong", "Hyperlink"] {
        assert!(!names.contains(&n), "{n} in {names:?}");
    }
    let title = missing.into_iter().find(|(s, _)| s.name == "Title").unwrap().0;
    assert!(title.look(&formats()).1.size > 20.0);
    d.edit(None, |e| e.keep_style(&title).map(|_| None)).unwrap();
    let f = Formats::new(d.snapshot());
    assert_eq!(f.run("Title", None, &Props::default()), title.look(&f).1);
}
