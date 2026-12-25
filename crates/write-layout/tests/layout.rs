//! Rules from docs/riset/03-aturan-tata-letak-word.md about where things go on the page.
use std::path::Path;
use write_doc::format::{Border, Rgb};
use write_doc::{Document, Paper, Pos, package::Package, xml::namespace};
use write_layout::{
    Area, Engine, Layout, Placed, Rect, What,
    draw::{self, Canvas, Inside, Letter},
    fonts::Fonts,
    line::ParaBox,
    object::{Image, Shape},
};

const W: f32 = 451.3;

/// A4 with margins of an inch, Arial 10, and only what `body` adds.
fn open(body: &str) -> Document {
    open_with(&[], body)
}

fn open_with(parts: &[(&str, &str, String)], body: &str) -> Document {
    let mut p = Package::read(&Document::new(Paper::A4).save().unwrap()).unwrap();
    let ns = ["w", "r", "wp", "a", "wps"].map(|p| format!(" xmlns:{p}=\"{}\"", namespace(p).unwrap())).concat();
    let styles = "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:sz w:val=\"20\"/></w:rPr></w:rPrDefault></w:docDefaults>";
    p.set("word/styles.xml", format!("<w:styles{ns}>{styles}</w:styles>").into_bytes());
    let mut rels = String::from_utf8(p.get("word/_rels/document.xml.rels").unwrap().to_vec()).unwrap();
    let mut types = String::from_utf8(p.get("[Content_Types].xml").unwrap().to_vec()).unwrap();
    for (n, (name, kind, xml)) in parts.iter().enumerate() {
        let root = xml[1..].split(['>', ' ']).next().unwrap().to_string();
        let there = p.get(&format!("word/{name}")).is_some();
        p.set(&format!("word/{name}"), xml.replacen(&root, &format!("{root}{ns}"), 1).into_bytes());
        if there {
            continue;
        }
        let base = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        rels = rels.replace(
            "</Relationships>",
            &format!("<Relationship Id=\"rIdT{n}\" Type=\"{base}/{kind}\" Target=\"{name}\"/></Relationships>"),
        );
        types = types.replace(
            "</Types>",
            &format!("<Override PartName=\"/word/{name}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml\"/></Types>"),
        );
    }
    p.set("word/_rels/document.xml.rels", rels.into_bytes());
    p.set("[Content_Types].xml", types.into_bytes());
    let end = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let end = if body.trim_end().ends_with("</w:sectPr>") { "" } else { end };
    p.set("word/document.xml", format!("<w:document{ns}><w:body>{body}{end}</w:body></w:document>").into_bytes());
    Document::open(&p.write().unwrap()).unwrap()
}

fn fonts() -> Fonts {
    Fonts::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts"), false)
}

fn engine() -> Engine {
    Engine::new(fonts())
}

fn lay(d: &Document) -> Layout {
    let l = engine().layout(d.snapshot());
    assert_eq!(l.stuck, 0);
    l
}

fn p(props: &str, text: &str) -> String {
    format!("<w:p><w:pPr>{props}</w:pPr><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

#[derive(Debug, Clone, PartialEq)]
struct Seen {
    page: usize,
    area: Area,
    left: f32,
    right: f32,
    top: f32,
    height: f32,
    base: f32,
    text: String,
}

/// Every line of text on every page.
fn lines(l: &Layout) -> Vec<Seen> {
    let mut out = Vec::new();
    for (page, p) in l.pages.iter().enumerate() {
        for i in &p.items {
            let What::Text { para, lines, x, y } = &i.what else { continue };
            for line in &para.lines[lines.clone()] {
                let left = line.pieces.first().map_or(0.0, |p| x + p.x);
                let right = line.pieces.last().map_or(0.0, |p| x + p.x + p.width);
                let text: String = shown(para, line.from, line.chars.end);
                out.push(Seen {
                    page,
                    area: i.area,
                    left,
                    right,
                    top: y + line.top,
                    height: line.height,
                    base: y + line.top + line.base,
                    text,
                });
            }
        }
    }
    out
}

fn shown(p: &ParaBox, from: usize, end: u32) -> String {
    let chars: Vec<char> = p.para.text.chars().collect();
    let c = p.shaped.clusters[from..].iter().skip_while(|c| c.at < p.shaped.clusters[from].at);
    c.take_while(|c| c.at < end).flat_map(|c| &chars[c.at as usize..c.at as usize + usize::from(c.len)]).collect()
}

fn body(l: &Layout) -> Vec<Seen> {
    lines(l).into_iter().filter(|l| l.area == Area::Body).collect()
}

#[track_caller]
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.11, "{a} is not {b}");
}

const LONG: &str = "The quick brown fox jumps over the lazy dog while the sun goes down behind the hills and the river runs on to the sea without a sound, as it has done for longer than anyone can say.";

#[test]
fn lh01_lh07_lh09_lh10_line_heights() {
    let one = |spacing: &str| {
        let l = lay(&open(&p(&format!("<w:spacing {spacing}/>"), LONG)));
        let b = body(&l);
        assert!(b.len() > 1);
        (b[1].top - b[0].top, b[0].base - b[0].top)
    };
    near(one("w:line=\"240\" w:lineRule=\"auto\"").0, 11.5);
    near(one("w:line=\"276\" w:lineRule=\"auto\"").0, 13.22);
    let (height, base) = one("w:line=\"400\" w:lineRule=\"exact\"");
    near(height, 20.0);
    near(base, 16.0);
    // The extra room of a minimum height goes above the text.
    let (height, base) = one("w:line=\"400\" w:lineRule=\"atLeast\"");
    near(height, 20.0);
    near(base, 20.0 - 2.12);
}

/// Measured in Word: scraped school_meal_assistance_faq (tabs), vaccines_history_chapter (spaces) and
/// advocacy_initiative_newsletter_2013 (the mark at the end).
#[test]
fn lh16_only_letters_make_a_line_higher() {
    let height = |runs: &str| {
        let l = lay(&open(&format!("<w:p><w:pPr><w:rPr><w:sz w:val=\"48\"/></w:rPr></w:pPr>{runs}</w:p>")));
        body(&l)[0].height
    };
    let large = |what: &str| format!("<w:r><w:rPr><w:sz w:val=\"48\"/></w:rPr>{what}</w:r>");
    let word = "<w:r><w:t>word</w:t></w:r>";
    let (tab, space) = (large("<w:tab/>"), large("<w:t xml:space=\"preserve\"> </w:t>"));
    near(height(word), 11.5);
    near(height(&format!("{tab}{word}{space}{word}{space}")), 11.5);
    // Without letters they are all there is.
    near(height(""), 27.6);
    near(height(&tab), 27.6);
}

/// Measured in Word: scraped italian_project_proposal.
#[test]
fn lh17_small_capitals_leave_the_line_as_high_as_whole_letters() {
    let l = lay(&open("<w:p><w:r><w:rPr><w:smallCaps/></w:rPr><w:t>word</w:t></w:r></w:p>"));
    near(body(&l)[0].height, 11.5);
}

#[test]
fn sp01_sp02_the_larger_space_counts() {
    let gap = |a: &str, b: &str| {
        let l = lay(&open(&format!("{}{}", p(a, "one"), p(b, "two"))));
        let b = body(&l);
        b[1].top - b[0].top - b[0].height
    };
    near(gap("<w:spacing w:after=\"240\"/>", "<w:spacing w:before=\"80\"/>"), 12.0);
    near(gap("<w:spacing w:after=\"80\"/>", "<w:spacing w:before=\"240\"/>"), 12.0);
    let quiet = "<w:contextualSpacing/>";
    let (after, before) = (|n| format!("<w:spacing w:after=\"{n}\"/>"), |n| format!("<w:spacing w:before=\"{n}\"/>"));
    // The example of the standard, and `word-rules2` Q1a to Q1d.
    near(gap(&(after(200) + quiet), &before(240)), 2.0);
    near(gap(&(after(200) + quiet), &before(400)), 10.0);
    near(gap(&after(200), &(before(400) + quiet)), 10.0);
    near(gap(&(after(400) + quiet), &before(400)), 0.0);
    near(gap(&after(400), &(before(400) + quiet)), 20.0);
}

/// Measured in Word: cases border-group-between-bands, border-group-between-rule-fill and header-footer-border-groups.
#[test]
fn sp12_one_frame_leaves_room_for_the_line_between_its_paragraphs() {
    // A box, and what is between its paragraphs: the style of the line, its eighths of a point and its space.
    let framed = |between: Option<(&str, u32, u32)>, shade: &str, text: &str| {
        let side = |name: &str, (style, size, space): (&str, u32, u32)| {
            format!("<w:{name} w:val=\"{style}\" w:sz=\"{size}\" w:space=\"{space}\" w:color=\"112233\"/>")
        };
        let mut sides: String = ["top", "left", "bottom", "right"].map(|s| side(s, ("single", 6, 1))).concat();
        sides.extend(between.map(|b| side("between", b)));
        let shade =
            if shade.is_empty() { String::new() } else { format!("<w:shd w:val=\"clear\" w:fill=\"{shade}\"/>") };
        p(&format!("<w:pBdr>{sides}</w:pBdr>{shade}"), text)
    };
    let room = |above, below| {
        let xml = format!("{}{}", framed(above, "FFD966", "above"), framed(below, "", "below"));
        let b = body(&lay(&open(&xml)));
        b[1].top - b[0].top - b[0].height
    };
    let thin = Some(("single", 6, 8));
    // The space of the lower one, the line of the upper one, and the space of that.
    near(room(thin, thin), 16.75);
    near(room(Some(("single", 24, 8)), Some(("single", 6, 2))), 13.0);
    near(room(None, thin), 8.0);
    near(room(thin, None), 8.75);
    near(room(None, None), 0.0);
    // Two lines and as much between them.
    let double = Some(("double", 36, 1));
    near(room(double, double), 15.5);

    // The upper background ends where the line begins, and the lower one begins where it ends.
    let xml = format!("{}{}", framed(thin, "FFD966", "above"), framed(thin, "9DC3E6", "below"));
    let l = lay(&open(&xml));
    let fills: Vec<Rect> = l.pages[0]
        .items
        .iter()
        .filter_map(|i| if let What::Fill { rect, .. } = i.what { Some(rect) } else { None })
        .collect();
    let b = body(&l);
    let below = |y: f32| fills.iter().filter(|r| (r.y - y).abs() < 0.01).count();
    let line = b[0].top + b[0].height + 8.0;
    assert!(fills.iter().any(|r| (r.bottom() - line).abs() < 0.01), "{fills:?} {line}");
    assert_eq!(below(line + 0.75), 1, "{fills:?} {line}");
    let across = |i: &Placed| matches!(i.what, What::Rule { from, to, .. } if from.1 == to.1);
    assert_eq!(l.pages[0].items.iter().filter(|i| across(i)).count(), 3);
}

/// A line between paragraphs needs no frame around them, but both have to ask for it.
#[test]
fn sp12_a_line_between_paragraphs_can_stand_alone() {
    let line = "<w:pBdr><w:between w:val=\"single\" w:sz=\"6\" w:space=\"8\" w:color=\"112233\"/></w:pBdr>";
    let lines = |props: [&str; 3]| {
        let l = lay(&open(&props.map(|x| p(x, "text")).concat()));
        let across = |i: &&Placed| matches!(i.what, What::Rule { from, to, .. } if from.1 == to.1);
        let b = body(&l);
        let room = b[1].top - b[0].top - b[0].height;
        (l.pages[0].items.iter().filter(across).count(), room)
    };
    let (all, room) = lines([line; 3]);
    assert_eq!(all, 2);
    near(room, 16.75);
    assert_eq!(lines([line, line, ""]).0, 1);
    assert_eq!(lines([line, "", line]), (0, 0.0));
}

#[test]
fn sp06_pages_start_without_the_space_before() {
    let text: String = (0..60).map(|n| p("<w:spacing w:before=\"200\"/>", &format!("line {n}"))).collect();
    let l = lay(&open(&text));
    assert!(l.pages.len() > 1);
    let b = body(&l);
    // The document starts with it, the page after a full one does not.
    near(b[0].top, 72.0 + 10.0);
    near(b.iter().find(|l| l.page == 1).unwrap().top, 72.0);
}

#[test]
fn pg01_no_line_stands_alone() {
    let filler = |n: usize| (0..n).map(|n| p("", &format!("line {n}"))).collect::<String>();
    // 60 lines of 11.5 fit on a page of 697.9.
    let split = |before: usize, control: &str| {
        let l = lay(&open(&format!("{}{}", filler(before), p(control, &format!("{LONG} {LONG}")))));
        let b = body(&l);
        let own: Vec<&Seen> = b.iter().filter(|l| !l.text.starts_with("line")).collect();
        (own.iter().filter(|l| l.page == 0).count(), own.iter().filter(|l| l.page == 1).count())
    };
    let all = split(0, "").0;
    assert!(all >= 4);
    assert_eq!(split(59, ""), (0, all));
    assert_eq!(split(60 - all + 1, ""), (all - 2, 2));
    assert_eq!(split(59, "<w:widowControl w:val=\"0\"/>"), (1, all - 1));
    assert_eq!(split(58, "<w:keepLines/>"), (0, all));
}

#[test]
fn pg03_headings_stay_with_what_follows() {
    let filler: String = (0..58).map(|n| p("", &format!("line {n}"))).collect();
    let l = lay(&open(&format!("{filler}{}{}", p("<w:keepNext/>", "heading"), p("<w:keepLines/>", LONG))));
    let b = body(&l);
    let heading = b.iter().find(|l| l.text == "heading").unwrap();
    assert_eq!(heading.page, 1);
    near(heading.top, 72.0);
}

/// Measured in Word: page 17 of carbon_farming_initiative_rule.
#[test]
fn pg15_a_chain_of_paragraphs_breaks_inside_the_last_one_that_can_be_split() {
    let kept = |name: &str, lines: usize, more: &str| {
        let text = (0..lines).map(|n| format!("<w:t>{name} {n}</w:t>")).collect::<Vec<_>>().join("<w:br/>");
        format!("<w:p><w:pPr><w:keepNext/>{more}</w:pPr><w:r>{text}</w:r></w:p>")
    };
    let first_page = |before: usize, more: &str| {
        let filler: String = (0..before).map(|n| p("", &format!("line {n}"))).collect();
        let chain = kept("a", 1, "") + &kept("b", 5, more) + &kept("c", 2, "") + &kept("d", 5, more);
        let l = lay(&open(&format!("{filler}{chain}{}", p("", "end"))));
        let b = body(&l);
        b.iter().filter(|l| l.page == 0 && !l.text.starts_with("line")).map(|l| l.text.trim().to_string()).next_back()
    };
    // There is room for 60 lines, and the chain has 13 of them.
    assert_eq!(first_page(46, ""), Some("end".into()));
    assert_eq!(first_page(47, ""), Some("d 2".into()));
    assert_eq!(first_page(50, ""), Some("d 1".into()));
    assert_eq!(first_page(51, ""), Some("b 2".into()));
    assert_eq!(first_page(57, ""), Some("b 1".into()));
    assert_eq!(first_page(58, ""), None);
    assert_eq!(first_page(50, "<w:keepLines/>"), None);
}

#[test]
fn breaks_start_new_pages() {
    let l = lay(&open(&format!(
        "{}<w:p><w:r><w:t>b</w:t><w:br w:type=\"page\"/><w:t>c</w:t></w:r></w:p>{}",
        p("", "a"),
        p("<w:pageBreakBefore/>", "d")
    )));
    let b: Vec<(usize, String)> = body(&l).into_iter().map(|l| (l.page, l.text.trim().to_string())).collect();
    assert_eq!(b.iter().map(|b| b.0).collect::<Vec<_>>(), [0, 0, 1, 2]);
    assert_eq!(l.pages.iter().map(|p| p.number).collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
fn alignment_and_tabs() {
    let at = |props: &str, text: &str| {
        let l = lay(&open(&p(props, text)));
        body(&l)[0].clone()
    };
    near(at("", "word").left, 72.0);
    let r = at("<w:jc w:val=\"right\"/>", "word");
    near(r.right, 72.0 + W);
    let c = at("<w:jc w:val=\"center\"/>", "word");
    near(c.left - 72.0, 72.0 + W - c.right);
    let j = at("<w:jc w:val=\"both\"/>", LONG);
    near(j.right, 72.0 + W);
    let i = at("<w:ind w:left=\"720\" w:hanging=\"360\"/>", "word");
    near(i.left, 72.0 + 18.0);
    let tab = |tab: &str| {
        let l = lay(&open(&format!(
            "<w:p><w:pPr><w:tabs>{tab}</w:tabs></w:pPr><w:r><w:t>a</w:t><w:tab/><w:t>12.5</w:t></w:r></w:p>"
        )));
        let id = l_para(&l);
        let caret = |n| l.caret(id, n, false, 0).unwrap().x;
        (caret(2), caret(4), caret(6))
    };
    near(tab("<w:tab w:val=\"left\" w:pos=\"2880\"/>").0, 72.0 + 144.0);
    near(tab("<w:tab w:val=\"right\" w:pos=\"2880\"/>").2, 72.0 + 144.0);
    near(tab("<w:tab w:val=\"decimal\" w:pos=\"2880\"/>").1, 72.0 + 144.0);
    let (a, _, z) = tab("<w:tab w:val=\"center\" w:pos=\"2880\"/>");
    near((a + z) / 2.0, 72.0 + 144.0);
}

/// What stands in front of tab stops on a page, by line: where every sign begins. And the lines that are drawn.
#[derive(Default)]
struct Drawn {
    leaders: Vec<Vec<f32>>,
    rules: Vec<((f32, f32), (f32, f32))>,
}

impl Drawn {
    fn of(l: &Layout, page: usize) -> Drawn {
        let mut out = Drawn::default();
        draw::page(l, page, &mut out);
        out
    }
}

impl Canvas for Drawn {
    fn within(&mut self, _: Rect, what: Inside) {
        what.draw(self);
    }
    fn fill(&mut self, _: Rect, _: Rgb) {}
    fn rule(&mut self, from: (f32, f32), to: (f32, f32), _: &Border, _: Rgb) {
        self.rules.push((from, to));
    }
    fn letters(&mut self, _: &ParaBox, _: &[Letter]) {}
    fn leaders(&mut self, _: &ParaBox, letters: &[Letter]) {
        self.leaders.push(letters.iter().map(|l| l.x).collect());
    }
    fn image(&mut self, _: Rect, _: &Image) -> bool {
        true
    }
    fn shape(&mut self, _: Rect, _: &Shape) {}
    fn missing(&mut self, _: Rect, _: &str) {}
}

const MARGIN: &str = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" \
                      w:left=\"1418\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr>";

/// The signs stand in the same columns on the whole page. Measured in Word: cases tab-leader-fill.
#[test]
fn tb08_signs_fill_the_space_in_front_of_a_stop() {
    let line = |kind: &str, leader: &str, at: u32, before: &str, look: &str, after: &str| {
        format!(
            "<w:p><w:pPr><w:tabs><w:tab w:val=\"{kind}\" w:leader=\"{leader}\" w:pos=\"{at}\"/></w:tabs></w:pPr>\
             <w:r><w:t>{before}</w:t></w:r><w:r><w:rPr>{look}</w:rPr><w:tab/></w:r><w:r><w:t>{after}</w:t></w:r></w:p>"
        )
    };
    let small = "<w:sz w:val=\"18\"/>";
    let cases = [
        (line("right", "dot", 6300, "dot right", "", "Page 7"), (89, 107.25, 2.75)),
        (line("center", "dot", 5200, "dot centre", "", "centred"), (72, 115.5, 2.75)),
        (line("decimal", "dot", 7400, "dot decimal", "", "12.50"), (111, 123.75, 2.75)),
        (line("left", "hyphen", 4100, "hyphen left", "", "after"), (47, 120.25, 3.25)),
        (line("right", "underscore", 6300, "underscore right", "", "Page 7"), (37, 148.5, 5.5)),
        (line("left", "heavy", 4100, "heavy left", "", "after"), (29, 115.5, 5.5)),
        (line("left", "middleDot", 4100, "middleDot left", "", "after"), (43, 133.25, 3.25)),
        (line("right", "underscore", 1569, "Narrowlll", "", "9"), (6, 110.0, 5.5)),
        (line("right", "dot", 7000, "Smalltab", small, "12"), (0, 0.0, 2.5)),
    ];
    let body: String = cases.iter().map(|c| c.0.as_str()).collect();
    let drawn = Drawn::of(&lay(&open(&(body + MARGIN))), 0).leaders;
    assert_eq!(drawn.len(), cases.len());
    for (n, (all, (_, (count, from, step)))) in drawn.iter().zip(&cases).enumerate() {
        assert!(all.windows(2).all(|w| (w[1] - w[0] - step).abs() < 0.01), "{n}: {all:?}");
        if *count > 0 {
            assert_eq!((all.len(), all[0]), (*count, *from), "{n}");
        }
    }
    // Nothing fills a stop without a sign, or the space to the next usual one.
    let none = line("left", "none", 4100, "a", "", "b") + "<w:p><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t></w:r></w:p>";
    assert!(Drawn::of(&lay(&open(&(none + MARGIN))), 0).leaders.is_empty());
    // A place at the margins can have one too.
    let far = "<w:p><w:r><w:t>a</w:t><w:ptab w:relativeTo=\"margin\" w:alignment=\"right\" w:leader=\"dot\"/><w:t>b</w:t></w:r></w:p>";
    let far = Drawn::of(&lay(&open(&(far.to_string() + MARGIN))), 0).leaders;
    assert!(far.len() == 1 && far[0].len() > 160, "{far:?}");
    // A stop far away from the page asks for no more signs than a page has room for.
    let old = "<w:p><w:pPr><w:tabs><w:tab w:val=\"left\" w:leader=\"dot\" w:pos=\"900000000\"/></w:tabs></w:pPr><w:r><w:tab/></w:r></w:p>";
    let settings = "<w:settings><w:compat><w:compatSetting w:name=\"compatibilityMode\" \
                    w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"14\"/></w:compat></w:settings>";
    let old = open_with(&[("settings.xml", "settings", settings.into())], &(old.to_string() + MARGIN));
    assert!(Drawn::of(&lay(&old), 0).leaders.iter().flatten().count() < 1000);
}

/// A bar is no stop: it is a line down through the paragraph.
#[test]
fn tb09_a_bar_goes_down_through_every_line() {
    let l = lay(&open(&p("<w:tabs><w:tab w:val=\"bar\" w:pos=\"1440\"/></w:tabs>", LONG)));
    let (text, rules) = (body(&l), Drawn::of(&l, 0).rules);
    assert!(text.len() > 1 && rules.len() == text.len(), "{rules:?}");
    for (t, ((x0, y0), (x1, y1))) in text.iter().zip(rules) {
        assert_eq!((x0, x1), (144.0, 144.0));
        near(y0, t.top);
        near(y1, t.top + t.height);
    }
}

/// As in most tables of contents: the text keeps clear of the right edge, the page numbers do not.
/// Measured in Word: scraped wa_child_services_regulations.
#[test]
fn tb05_a_stop_past_the_right_indent_still_counts() {
    let entry = |at: u32, text: &str| {
        let tabs = format!("<w:tabs><w:tab w:val=\"right\" w:pos=\"{at}\"/></w:tabs><w:ind w:right=\"1440\"/>");
        let runs = format!("<w:r><w:t>{text}</w:t><w:tab/><w:t>12</w:t></w:r>");
        lines(&lay(&open(&format!("<w:p><w:pPr>{tabs}</w:pPr>{runs}</w:p>"))))
    };
    let short = entry(8640, "Citation");
    assert_eq!(short.len(), 1);
    near(short[0].right, 72.0 + 432.0);
    // The text of the entry itself still ends at the indent.
    let long = entry(8640, LONG);
    assert!(long[0].right < 72.0 + W - 72.0 && long.last().unwrap().text.ends_with("12"));
    near(long.last().unwrap().right, 72.0 + 432.0);
    // Text that begins at another stop does not go past the indent.
    let point = format!(
        "<w:p><w:pPr><w:tabs><w:tab w:val=\"decimal\" w:pos=\"720\"/></w:tabs><w:ind w:right=\"1440\"/></w:pPr><w:r><w:tab/><w:t>{LONG}</w:t></w:r></w:p>"
    );
    assert!(lines(&lay(&open(&point)))[0].right < 72.0 + W - 72.0 + 0.1);
    // Past the margin it moves to the margin.
    let far = entry(20_000, "Citation");
    assert_eq!(far.len(), 1);
    near(far[0].right, 72.0 + W);
}

fn l_para(l: &Layout) -> write_doc::model::NodeId {
    l.pages[0]
        .items
        .iter()
        .find_map(|i| match &i.what {
            What::Text { para, .. } => Some(para.para.id),
            _ => None,
        })
        .unwrap()
}

fn table(props: &str, rows: &[(&str, Vec<String>)]) -> String {
    let border = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .map(|e| format!("<w:{e} w:val=\"single\" w:sz=\"8\" w:color=\"000000\"/>"))
        .concat();
    let rows: String = rows
        .iter()
        .map(|(tr, cells)| {
            let cells: String = cells
                .iter()
                .map(|c| format!("<w:tc><w:tcPr><w:tcW w:w=\"2000\" w:type=\"dxa\"/></w:tcPr>{c}</w:tc>"))
                .collect();
            format!("<w:tr><w:trPr>{tr}</w:trPr>{cells}</w:tr>")
        })
        .collect();
    format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>{border}</w:tblBorders>{props}</w:tblPr><w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>{rows}</w:tbl>"
    )
}

#[test]
fn tl18_header_rows_come_back_on_every_page() {
    let row = |n: usize| ("", vec![p("", &format!("row {n}")), p("", "x")]);
    let mut rows = vec![("<w:tblHeader/>", vec![p("", "Name"), p("", "Value")])];
    rows.extend((0..120).map(row));
    let l = lay(&open(&format!("{}{}", table("<w:tblLayout w:type=\"fixed\"/>", &rows), p("", "end"))));
    assert_eq!(l.pages.len(), 3);
    let b = body(&l);
    assert_eq!(b.iter().filter(|l| l.text == "Name").map(|l| l.page).collect::<Vec<_>>(), [0, 1, 2]);
    // Every row is there once.
    let rows: Vec<&Seen> = b.iter().filter(|l| l.text.starts_with("row")).collect();
    assert_eq!(rows.len(), 120);
    // Lines of the table are drawn as part of the page: around and between the cells.
    let rules = l.pages[0].items.iter().filter(|i| matches!(i.what, What::Rule { .. })).count();
    assert!(rules >= 50, "{rules}");
}

/// Measured in Word in 80 documents without a style for tables.
#[test]
fn tl11_without_a_style_for_tables_the_text_nearly_touches_the_lines() {
    let xml = format!("{}{}", table("", &[("", vec![p("", "in"), p("", "x")])]), p("", "end"));
    let b = body(&lay(&open(&xml)));
    near(b[0].left, 72.0 + 0.5);
}

/// Measured in Word in the documents polish_municipal_letter and turkish_chemistry_course_plan.
#[test]
fn tl27_a_double_line_takes_three_times_its_size() {
    let line = |style: &str| {
        let sides = ["top", "left", "bottom", "right", "insideH", "insideV"];
        let all = sides.map(|s| format!("<w:{s} w:val=\"{style}\" w:sz=\"8\"/>")).concat();
        let rows = [("", vec![p("", "a"), p("", "x")]), ("", vec![p("", "b"), p("", "x")])];
        let xml = table("", &rows);
        let (head, tail) = (xml.find("<w:tblBorders>").unwrap() + 14, xml.find("</w:tblBorders>").unwrap());
        let b = body(&lay(&open(&format!("{}{all}{}{}", &xml[..head], &xml[tail..], p("", "end")))));
        let top = |text: &str| b.iter().find(|l| l.text == text).unwrap().top;
        (top("b") - top("a"), top("end") - top("b"))
    };
    let (thin, thick) = (line("single"), line("double"));
    near(thick.0 - thin.0, 2.0);
    near(thick.1 - thin.1, 2.0);
}

/// Measured in Word in the document persian_isfahan_livestock_statistics.
#[test]
fn tl26_text_that_must_not_wrap_does_wrap_in_a_cell_with_a_width() {
    let wide = |props: &str| {
        let cell = format!("<w:tc><w:tcPr>{props}<w:noWrap/></w:tcPr>{}</w:tc>", p("", "several words in a cell"));
        let t = table("", &[]).replace("</w:tbl>", &format!("<w:tr>{cell}</w:tr></w:tbl>"));
        let t = t.replacen("<w:tblW w:w=\"0\" w:type=\"auto\"/>", "<w:tblW w:w=\"1000\" w:type=\"dxa\"/>", 1);
        body(&lay(&open(&format!("{t}{}", p("", "end"))))).len() - 1
    };
    assert_eq!(wide("<w:tcW w:w=\"0\" w:type=\"auto\"/>"), 1);
    assert_eq!(wide("<w:tcW w:w=\"1000\" w:type=\"dxa\"/>"), 3);
}

#[test]
fn tl15_rows_split_between_lines() {
    let filler: String = (0..56).map(|n| p("", &format!("line {n}"))).collect();
    let cell = |n: usize| (0..n).map(|n| p("", &format!("cell {n}"))).collect::<String>();
    let split = |tr: &str| {
        let t = table("", &[(tr, vec![cell(8), p("", "x")])]);
        let l = lay(&open(&format!("{filler}{t}{}", p("", "end"))));
        let b = body(&l);
        let on = |page| b.iter().filter(|l| l.text.starts_with("cell") && l.page == page).count();
        (on(0), on(1))
    };
    let (a, z) = split("");
    assert!(a >= 2 && z >= 2 && a + z == 8, "{a} and {z}");
    assert_eq!(split("<w:cantSplit/>"), (0, 8));
}

/// Measured in Word: documents from before Word 2013 do not keep the paragraphs of a cell together.
#[test]
fn tl15_an_older_document_splits_a_cell_wherever_a_line_ends() {
    let filler: String = (0..56).map(|n| p("", &format!("line {n}"))).collect();
    let cell: String = (0..8).map(|n| p("<w:keepNext/>", &format!("cell {n}"))).collect();
    let on_first = |mode: u32| {
        let compat = format!(
            "<w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"{mode}\"/></w:compat>"
        );
        let settings = format!("<w:settings>{compat}</w:settings>");
        let t = table("", &[("", vec![cell.clone()])]);
        let l = lay(&open_with(&[("settings.xml", "settings", settings)], &format!("{filler}{t}{}", p("", "end"))));
        body(&l).iter().filter(|l| l.text.starts_with("cell") && l.page == 0).count()
    };
    assert_eq!((on_first(14), on_first(15)), (4, 0));
}

/// Measured in Word: cases table-row-split-lines. The row counts anew on every page that it is on.
#[test]
fn tl25_each_piece_of_a_row_is_as_high_as_the_row_must_be() {
    let filler: String = (0..54).map(|n| p("", &format!("line {n}"))).collect();
    let cell: String = (0..6).map(|n| p("", &format!("cell {n}"))).collect();
    let pad = "<w:tblCellMar><w:top w:w=\"100\" w:type=\"dxa\"/><w:bottom w:w=\"100\" w:type=\"dxa\"/></w:tblCellMar>";
    let t = table(pad, &[("<w:trHeight w:val=\"900\"/>", vec![cell, p("", "x")])]);
    let b = body(&lay(&open(&format!("{filler}{t}{}", p("", "end")))));
    let first = b.iter().find(|l| l.text.starts_with("cell") && l.page == 1).unwrap();
    assert!(b.iter().any(|l| l.text == "cell 1" && l.page == 0));
    near(first.top, 72.0 + 1.0 + 5.0);
    // 45 points and 10 of padding, between lines of one point.
    near(b.last().unwrap().top, 72.0 + 1.0 + 55.0 + 1.0);

    // Where its height does not fit, all of it moves.
    let filler: String = (0..57).map(|n| p("", &format!("line {n}"))).collect();
    let cell: String = (0..2).map(|n| p("", &format!("cell {n}"))).collect();
    let t = table(pad, &[("<w:trHeight w:val=\"900\"/>", vec![cell, p("", "x")])]);
    let b = body(&lay(&open(&format!("{filler}{t}{}", p("", "end")))));
    assert!(b.iter().filter(|l| l.text.starts_with("cell")).all(|l| l.page == 1));
}

#[test]
fn a_table_without_rows_takes_no_room() {
    let b = body(&lay(&open(&format!("{}{}{}", p("", "a"), table("", &[]), p("", "b")))));
    assert_eq!(b.iter().map(|l| &*l.text).collect::<Vec<_>>(), ["a", "b"]);
}

/// Measured in Word: cases modern-oversized-lines55-cant1-prefix0 and its sisters. Microsoft's own notes say that
/// the end is cut off, but nobody wants to lose text.
#[test]
fn tl17_a_row_that_is_higher_than_a_page_is_split_whatever_it_says() {
    let cell: String = (0..100).map(|n| p("", &format!("c{n}"))).collect();
    let t = table("", &[("<w:cantSplit/>", vec![cell, p("", "x")])]);
    let b = body(&lay(&open(&format!("{}{t}{}", p("", "before"), p("", "end")))));
    // It begins on a page of its own.
    let on = |page: usize| b.iter().filter(|l| l.text.starts_with('c') && l.page == page).count();
    assert_eq!((on(0), on(1), on(2)), (0, 60, 40));
    assert_eq!(b.iter().find(|l| l.text == "end").unwrap().page, 2);
}

/// Whatever is in a cell that covers several rows goes on across pages like any other.
#[test]
fn text_in_merged_cells_is_never_lost() {
    let long: String = (0..90).map(|n| p("", &format!("c{n}"))).collect();
    let row = |merge: &str, first: &str, second: &str| {
        let cell = |props: &str, inner: &str| {
            format!("<w:tc><w:tcPr><w:tcW w:w=\"2000\" w:type=\"dxa\"/>{props}</w:tcPr>{inner}</w:tc>")
        };
        format!("<w:tr>{}{}</w:tr>", cell(merge, first), cell("", second))
    };
    let begin = "<w:vMerge w:val=\"restart\"/>";
    let rows = [
        row(begin, &long, &p("", "one")),
        row("<w:vMerge/>", &p("", ""), &p("", "two")),
        row("<w:vMerge/>", &p("", ""), &p("", "three")),
    ];
    let before: String = (0..40).map(|n| p("", &format!("b{n}"))).collect();
    let t = table("", &[]).replace("</w:tbl>", &format!("{}</w:tbl>", rows.concat()));
    let b = body(&lay(&open(&format!("{before}{t}{}", p("", "end")))));
    let seen: Vec<&str> = b.iter().map(|l| &*l.text).filter(|t| t.starts_with('c')).collect();
    let all: Vec<String> = (0..90).map(|n| format!("c{n}")).collect();
    assert_eq!(seen, all);
    // And all of it is on the paper.
    let low = b.iter().map(|l| l.top + l.height).fold(0.0, f32::max);
    assert!(low <= 842.0 - 72.0 + 0.1, "{low}");
}

/// Measured in Word: cases table-row-split-lines, a table in a cell.
#[test]
fn tl24_a_table_in_a_cell_is_split_between_its_lines_too() {
    let cell: String = (0..150).map(|n| p("", &format!("c{n}"))).collect();
    let inner = table("", &[("", vec![p("", "above"), p("", "beside")]), ("", vec![cell, p("", "x")])]);
    let twice = table("", &[("", vec![format!("{inner}<w:p/>"), p("", "y")])]);
    for nested in [&inner, &twice] {
        let outer = table("", &[("", vec![format!("{}{nested}{}", p("", "first"), p("", "last")), p("", "z")])]);
        let l = lay(&open(&format!("{outer}{}", p("", "end"))));
        let b = body(&l);
        let cells: Vec<&Seen> = b.iter().filter(|l| l.text.starts_with('c')).collect();
        assert_eq!(
            cells.iter().map(|l| l.text.clone()).collect::<Vec<_>>(),
            (0..150).map(|n| format!("c{n}")).collect::<Vec<_>>()
        );
        assert!(b.iter().all(|l| l.top >= 72.0 && l.top + l.height <= 841.9 - 72.0 + 0.1), "{b:?}");
        assert_eq!(l.pages.len(), 3);
        // Each page is full but the last.
        assert!(cells.iter().filter(|l| l.page == 0).count() > 55 && cells.iter().filter(|l| l.page == 1).count() > 58);
        let last = b.iter().find(|l| l.text == "last").unwrap();
        assert!(last.page == 2 && last.top > cells[149].top && b.last().unwrap().text == "end");
    }
}

#[test]
fn tables_with_merged_cells_keep_the_row_heights_apart() {
    let cell = |merge: &str, inner: &str| {
        format!("<w:tc><w:tcPr><w:tcW w:w=\"2000\" w:type=\"dxa\"/>{merge}</w:tcPr>{inner}</w:tc>")
    };
    let (start, more) = ("<w:vMerge w:val=\"restart\"/>", "<w:vMerge/>");
    let tall: String = (0..3).map(|n| p("", &format!("tall {n}"))).collect();
    let body_xml = format!(
        "<w:tbl><w:tblPr><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>\
         <w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>{}",
        cell(start, &tall),
        cell("", &p("", "a")),
        cell(more, "<w:p/>"),
        cell("", &p("", "b")),
        p("", "end")
    );
    let l = lay(&open(&body_xml));
    let b = body(&l);
    let top = |t: &str| b.iter().find(|l| l.text == t).unwrap().top;
    near(top("tall 0"), top("a"));
    near(top("b") - top("a"), 11.5);
    // The merged cell decides where the table ends.
    near(top("end") - top("tall 0"), 3.0 * 11.5);
}

fn float(wrap: &str, x: i32, y: i32, w: i32, h: i32) -> String {
    let e = 12_700;
    format!(
        "<w:r><w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" relativeHeight=\"1\" behindDoc=\"0\">\
         <wp:positionH relativeFrom=\"page\"><wp:posOffset>{}</wp:posOffset></wp:positionH>\
         <wp:positionV relativeFrom=\"page\"><wp:posOffset>{}</wp:posOffset></wp:positionV>\
         <wp:extent cx=\"{}\" cy=\"{}\"/>{wrap}<wp:docPr id=\"1\" name=\"x\"/><a:graphic><a:graphicData uri=\"u\"><wps:wsp><wps:spPr><a:prstGeom prst=\"rect\"/><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></wps:spPr></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>",
        x * e,
        y * e,
        w * e,
        h * e
    )
}

#[test]
fn fl_text_keeps_clear_of_floating_objects() {
    let text = format!("{LONG} {LONG} {LONG} {LONG}");
    let doc = |wrap: &str, x| {
        let f = float(wrap, x, 100, 150, 60);
        // The object is anchored after text that it pushes away.
        open(&format!("{}<w:p>{f}<w:r><w:t>{text}</w:t></w:r></w:p>", p("", &text)))
    };
    let crosses = |l: &Layout, x: f32| {
        lines(l)
            .into_iter()
            .filter(|l| l.top < 160.0 - 0.5 && l.top + l.height > 100.5 && l.right > x && l.left < x + 150.0)
            .count()
    };
    let l = lay(&doc("<wp:wrapSquare wrapText=\"bothSides\"/>", 380));
    assert_eq!(crosses(&l, 380.0), 0);
    assert!(lines(&l).iter().any(|l| l.top > 100.0 && l.top < 150.0), "text runs beside it");
    let l = lay(&doc("<wp:wrapTopAndBottom/>", 100));
    assert!(lines(&l).iter().all(|l| l.top + l.height <= 100.6 || l.top >= 159.4));
    // Without wrapping, text runs across it.
    assert!(crosses(&lay(&doc("<wp:wrapNone/>", 100)), 100.0) > 0);
}

/// Measured in Word: feminist_voice_dissertation, where 0.05 pt decide over 80 pages.
#[test]
fn pg14_a_line_must_fit_to_the_last_twentieth_of_a_point() {
    let on_first = |last: u32| {
        // The page has room for 13 958 twentieths of a point: 57 lines of 240, and one of what is left.
        let line = |h: u32, text: &str| p(&format!("<w:spacing w:line=\"{h}\" w:lineRule=\"exact\"/>"), text);
        let text = (0..57).map(|n| line(240, &format!("line {n}"))).collect::<String>() + &line(last, "last");
        lay(&open(&text)).pages.len()
    };
    assert_eq!((on_first(278), on_first(279)), (1, 2));
}

/// Measured in Word: carbon_farming_initiative_rule, whose footers have rows without lines this way.
#[test]
fn tl22_a_row_can_have_other_lines_and_room_than_its_table() {
    let line =
        |side: &str, kind: &str| format!("<w:{side} w:val=\"{kind}\" w:sz=\"16\" w:space=\"0\" w:color=\"000000\"/>");
    let borders = |kind: &str| {
        let sides = ["top", "left", "bottom", "right", "insideH", "insideV"].map(|s| line(s, kind)).concat();
        format!("<w:tblBorders>{sides}</w:tblBorders>")
    };
    let row = |other: &str, name: &str| {
        let other = if other.is_empty() { String::new() } else { format!("<w:tblPrEx>{other}</w:tblPrEx>") };
        format!("<w:tr>{other}<w:tc>{}</w:tc></w:tr>", p("", name))
    };
    let bare = format!("{}<w:tblCellMar><w:left w:w=\"400\" w:type=\"dxa\"/></w:tblCellMar>", borders("none"));
    let xml = format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"4000\" w:type=\"dxa\"/>{}<w:tblCellMar><w:left w:w=\"100\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>\
         <w:tblGrid><w:gridCol w:w=\"4000\"/></w:tblGrid>{}{}{}{}</w:tbl>{}",
        borders("single"),
        row("", "one"),
        row("", "two"),
        row(&bare, "three"),
        row(&bare, "four"),
        p("", "end"),
    );
    let all = body(&lay(&open(&xml)));
    let top = |name: &str| all.iter().find(|l| l.text == name).unwrap().top;
    near(top("two") - top("one"), 11.5 + 2.0);
    // The row above still has its line at the bottom.
    near(top("three") - top("two"), 11.5 + 2.0);
    near(top("four") - top("three"), 11.5);
    near(top("end") - top("four"), 11.5);
    let left = |name: &str| all.iter().find(|l| l.text == name).unwrap().left;
    near(left("three") - left("two"), 15.0);
}

/// Measured in Word: learning_cultures_dissertation and 23 others with a page number in a frame.
#[test]
fn hd08_frames_and_floating_tables_in_a_footer_do_not_make_it_higher() {
    let sect = "<w:sectPr><w:footerReference w:type=\"default\" r:id=\"rIdT0\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"720\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let with = |apart: &str| {
        let footer = format!("<w:ftr>{apart}{}</w:ftr>", p("", "foot"));
        lay(&open_with(&[("footer1.xml", "footer", footer)], &format!("{}{sect}", p("", "text"))))
    };
    let plain = with("");
    let foot = |l: &Layout| lines(l).into_iter().find(|l| l.text == "foot").unwrap().top;
    let body = |l: &Layout| l.pages[0].body;
    let frame =
        p("<w:framePr w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"margin\" w:xAlign=\"right\" w:y=\"1\"/>", "7");
    let framed = with(&frame);
    assert_eq!((foot(&framed), body(&framed)), (foot(&plain), body(&plain)));
    let number = lines(&framed).into_iter().find(|l| l.text == "7").unwrap();
    near(number.top, foot(&plain) + 0.05);
    near(number.right, 523.3);
    // In a field for page numbers, as Word puts them there.
    let wrapped = with(&format!("<w:sdt><w:sdtPr/><w:sdtContent>{frame}</w:sdtContent></w:sdt>"));
    assert_eq!((foot(&wrapped), body(&wrapped)), (foot(&plain), body(&plain)));
    let table = "<w:tbl><w:tblPr><w:tblpPr w:vertAnchor=\"page\" w:horzAnchor=\"page\" w:tblpX=\"1440\" w:tblpY=\"15000\"/><w:tblW w:w=\"2000\" w:type=\"dxa\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"2000\"/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
    let table = with(table);
    assert_eq!((foot(&table), body(&table)), (foot(&plain), body(&plain)));
    near(lines(&table).into_iter().find(|l| l.text == "cell").unwrap().top, 750.0);
}

/// Measured in Word: case float-band-over-earlier-lines-moves-anchor.
#[test]
fn fl21_an_object_that_would_push_its_own_paragraph_away_goes_on_the_next_page() {
    let high = float("<wp:wrapSquare wrapText=\"bothSides\"/>", 72, 90, 451, 690);
    let some = |name: &str| (0..4).map(|n| p("", &format!("{name} {n}"))).collect::<String>();
    let l = lay(&open(&format!("{}<w:p>{high}</w:p>{}", some("before"), some("after"))));
    let on = |name: &str| {
        let all = body(&l).into_iter().filter(|l| l.text.starts_with(name));
        all.map(|l| (l.page, l.top)).collect::<Vec<_>>()
    };
    assert_eq!(on("before").iter().map(|l| l.0).collect::<Vec<_>>(), [0; 4]);
    near(on("before")[3].1, 72.0 + 3.0 * 11.5);
    let object = |page: usize| l.pages[page].items.iter().filter(|i| matches!(i.what, What::Art { .. })).count();
    assert_eq!((object(0), object(1)), (0, 1));
    assert_eq!(on("after").iter().map(|l| l.0).collect::<Vec<_>>(), [2; 4]);
}

#[test]
fn fl21_everything_that_hangs_from_the_paragraph_goes_with_it() {
    let square = "<wp:wrapSquare wrapText=\"bothSides\"/>";
    let both = float(square, 72, 80, 451, 12) + &float(square, 72, 100, 451, 680);
    let some = |name: &str| (0..4).map(|n| p("", &format!("{name} {n}"))).collect::<String>();
    let l = lay(&open(&format!("{}<w:p>{both}</w:p>{}", some("before"), some("after"))));
    let before: Vec<_> = body(&l).into_iter().filter(|l| l.text.starts_with("before")).collect();
    // Nothing is left on the first page of what is now on the second.
    assert_eq!(before.iter().map(|l| l.page).collect::<Vec<_>>(), [0; 4]);
    near(before[3].top, 72.0 + 3.0 * 11.5);
    let objects = |page: usize| l.pages[page].items.iter().filter(|i| matches!(i.what, What::Art { .. })).count();
    assert_eq!((objects(0), objects(1)), (0, 2));
}

#[test]
fn hd04_text_goes_around_an_object_in_a_header_where_it_is_drawn() {
    let sect = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT0\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    for (from, top) in [("paragraph", 36.0), ("line", 48.0)] {
        let object = float("<wp:wrapTopAndBottom/>", 72, 30, 150, 60)
            .replace("<wp:positionV relativeFrom=\"page\">", &format!("<wp:positionV relativeFrom=\"{from}\">"));
        let header = format!("<w:hdr><w:p><w:pPr><w:spacing w:before=\"240\"/></w:pPr>{object}</w:p></w:hdr>");
        let l = lay(&open_with(&[("header1.xml", "header", header)], &format!("{}{sect}", p("", "text"))));
        let art = l.pages[0].items.iter().find_map(|i| match &i.what {
            What::Art { rect, .. } => Some(*rect),
            _ => None,
        });
        near(art.unwrap().y, top + 30.0);
        near(body(&l)[0].top, top + 30.0 + 60.0);
    }
}

#[test]
fn hd08_a_table_in_a_header_goes_below_a_frame_and_text_beside_it() {
    let sect = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT0\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let frame = p("<w:framePr w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"margin\" w:y=\"1\"/>", "frame");
    let top = |after: String| {
        let header = format!("<w:hdr>{frame}{after}</w:hdr>");
        let l = lay(&open_with(&[("header1.xml", "header", header)], &format!("{}{sect}", p("", "text"))));
        lines(&l).into_iter().find(|l| l.text == "next").unwrap().top
    };
    near(top(p("", "next")), 36.0);
    // One line of the frame, and the line above the table.
    near(top(table("", &[("", vec![p("", "next")])]) + &p("", "")), 36.0 + 11.5 + 1.0);
}

#[test]
fn hd04_text_ends_above_an_object_in_a_footer() {
    let sect = "<w:sectPr><w:footerReference w:type=\"default\" r:id=\"rIdT0\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let footer = format!("<w:ftr><w:p>{}</w:p></w:ftr>", float("<wp:wrapTopAndBottom/>", 72, 600, 150, 160));
    let text: String = (0..60).map(|n| p("", &format!("line {n}"))).collect();
    let l = lay(&open_with(&[("footer1.xml", "footer", footer)], &(text + sect)));
    let last = body(&l).into_iter().rfind(|l| l.page == 0).unwrap();
    // There is room for 45 lines above it and for none below it.
    near(last.top + last.height, 72.0 + 45.0 * 11.5);
}

/// The first page has room for 50 lines less a tall header, the second one has room for the whole table.
#[test]
fn a_floating_table_that_was_split_goes_on_where_it_was() {
    let sect = "<w:sectPr><w:headerReference w:type=\"first\" r:id=\"rIdT0\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/><w:titlePg/></w:sectPr>";
    let header = format!("<w:hdr>{}</w:hdr>", (0..20).map(|n| p("", &format!("head {n}"))).collect::<String>());
    let float = "<w:tblpPr w:vertAnchor=\"text\" w:horzAnchor=\"margin\" w:tblpX=\"0\" w:tblpY=\"1\"/>";
    let rows = |name: &str, n: usize| (0..n).map(|n| ("", vec![p("", &format!("{name} {n}"))])).collect::<Vec<_>>();
    let d = open_with(
        &[("header1.xml", "header", header)],
        &format!("{}{}{}{sect}", table(float, &rows("one", 52)), p("", "between"), table("", &rows("two", 30))),
    );
    let l = lay(&d);
    let of = |name: &str| body(&l).into_iter().filter(|l| l.text.starts_with(name)).collect::<Vec<_>>();
    let one = of("one");
    assert_eq!(one.len(), 52, "every row once");
    assert!(one[0].page == 0 && one[51].page == 1);
    assert_eq!(of("two").len(), 30);
}

#[test]
fn hd04_headers_push_the_text_and_count_pages() {
    let field = |code: &str| {
        format!(
            "<w:r><w:fldChar w:fldCharType=\"begin\"/><w:instrText> {code} </w:instrText><w:fldChar w:fldCharType=\"separate\"/><w:t>9</w:t><w:fldChar w:fldCharType=\"end\"/></w:r>"
        )
    };
    let header = format!("<w:hdr>{}</w:hdr>", (0..8).map(|n| p("", &format!("head {n}"))).collect::<String>());
    let footer = format!("<w:ftr><w:p>{}<w:r><w:t>/</w:t></w:r>{}</w:p></w:ftr>", field("PAGE"), field("NUMPAGES"));
    let text: String = (0..100).map(|n| p("", &format!("line {n}"))).collect();
    let sect = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT0\"/><w:footerReference w:type=\"default\" r:id=\"rIdT1\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let d =
        open_with(&[("header1.xml", "header", header), ("footer1.xml", "footer", footer)], &format!("{text}{sect}"));
    let l = lay(&d);
    assert_eq!(l.pages.len(), 2);
    near(body(&l)[0].top, 36.0 + 8.0 * 11.5);
    let all = lines(&l);
    assert_eq!(all.iter().filter(|l| l.area == Area::Header).count(), 16);
    // The footer has one line per page, and the numbers are those of the pages.
    for page in 0..2 {
        let f = l.pages[page].items.iter().find(|i| i.area == Area::Footer).unwrap();
        let What::Text { para, .. } = &f.what else { panic!() };
        let mut glyphs = para.shaped.clusters.iter().map(|c| para.shaped.glyphs[c.glyphs.start as usize].id);
        let face = &l.faces[usize::from(para.shaped.looks[0].face.0)];
        let digit = |c| face.glyph(c).unwrap();
        assert!(glyphs.next() == Some(digit(['1', '2'][page])) && glyphs.next() == Some(digit('/')));
        assert_eq!(glyphs.next(), Some(digit('2')));
    }
}

/// Inner margin 100, outer 50 and 20 more for the binding, on four pages.
fn facing() -> Layout {
    let header = format!("<w:hdr>{}</w:hdr>", p("", "Top"));
    let sect = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT0\"/><w:pgSz w:w=\"10000\" w:h=\"10000\"/><w:pgMar w:top=\"1440\" w:right=\"1000\" w:bottom=\"1440\" w:left=\"2000\" w:header=\"720\" w:footer=\"720\" w:gutter=\"400\"/></w:sectPr>";
    let text: String = (0..4).map(|n| p("<w:pageBreakBefore/>", &format!("page {n}"))).collect();
    let mut d = open_with(&[("header1.xml", "header", header)], &(text + sect));
    let id = d.snapshot().body().blocks.last().unwrap().id();
    d.edit(None, |e| e.change_page(id, &[write_doc::PageChange::Mirrored(true)]).map(|()| None)).unwrap();
    lay(&d)
}

#[test]
fn margins_change_sides_on_even_pages() {
    let l = facing();
    let lefts: Vec<f32> = lines(&l).iter().map(|l| l.left).collect();
    assert_eq!(l.pages.len(), 4);
    for (got, want) in lefts.iter().zip([120.0, 120.0, 50.0, 50.0, 120.0, 120.0, 50.0, 50.0]) {
        near(*got, want);
    }
}

/// Three sections of one page each, which begin as told, below a header. Gives the numbers of the
/// pages, and how many things are on each.
fn sections(starts: [&str; 2], change: Option<write_doc::PageChange>) -> Vec<(i32, usize)> {
    let sect = |start: &str| {
        format!(
            "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT0\"/><w:headerReference w:type=\"even\" r:id=\"rIdT0\"/>{start}</w:sectPr>"
        )
    };
    let text = format!("{}{}{}{}", p(&sect(""), "one"), p(&sect(starts[0]), "two"), p("", "three"), sect(starts[1]));
    let mut d = open_with(&[("header1.xml", "header", format!("<w:hdr>{}</w:hdr>", p("", "Top")))], &text);
    let id = d.snapshot().body().blocks.last().unwrap().id();
    if let Some(change) = change {
        d.edit(None, |e| e.change_page(id, &[change]).map(|()| None)).unwrap();
    }
    lay(&d).pages.iter().map(|p| (p.number, p.items.len())).collect()
}

#[test]
fn sc06_an_empty_page_makes_up_for_the_wrong_side() {
    let odd = "<w:type w:val=\"oddPage\"/>";
    assert_eq!(sections([odd, ""], None), [(1, 2), (2, 0), (3, 2), (4, 2)]);
    assert_eq!(sections(["", odd], None), [(1, 2), (2, 2), (3, 2)]);
}

/// Measured in Word: scraped wa_local_government_regulations, inside-outside-alignment-mirror.
#[test]
fn sc06_two_pages_after_each_other_are_never_on_the_same_side() {
    let again = "<w:pgNumType w:start=\"1\"/>";
    let ten = "<w:pgNumType w:start=\"10\"/>";
    // Without two sides there is no wrong one, even when the section wants an odd page.
    assert_eq!(sections([again, ""], None), [(1, 2), (1, 2), (2, 2)]);
    let odd = "<w:type w:val=\"oddPage\"/><w:pgNumType w:start=\"1\"/>";
    assert_eq!(sections([odd, ""], None), [(1, 2), (1, 2), (2, 2)]);
    for change in [write_doc::PageChange::EvenDiffers(true), write_doc::PageChange::Mirrored(true)] {
        assert_eq!(sections([again, ""], Some(change.clone())), [(1, 2), (2, 0), (1, 2), (2, 2)]);
        assert_eq!(sections(["", ten], Some(change.clone())), [(1, 2), (2, 2), (3, 0), (10, 2)]);
        assert_eq!(sections([ten, ""], Some(change)), [(1, 2), (10, 2), (11, 2)]);
    }
}

#[test]
fn what_shows_on_many_pages_has_a_place_on_each() {
    let l = facing();
    let header = l.pages[0].items.iter().find_map(|i| match &i.what {
        What::Text { para, .. } if i.area == Area::Header => Some(para.para.id),
        _ => None,
    });
    let id = header.unwrap();
    for page in 0..4 {
        let c = l.caret(id, 0, false, page).unwrap();
        assert_eq!((c.page, l.lines(id, page)[0].page, l.lines(id, page).len()), (page, page, 1));
        near(c.x, if page % 2 == 0 { 120.0 } else { 50.0 });
    }
    // Where it does not show, the first place counts.
    assert_eq!(l.caret(id, 0, false, 9).unwrap().page, 0);
}

#[test]
fn fn_notes_stand_at_the_bottom_of_their_page() {
    let note = |id: &str, text: &str| format!("<w:footnote w:id=\"{id}\">{}</w:footnote>", p("", text));
    let notes = format!("<w:footnotes>{}{}</w:footnotes>", note("2", "first note"), note("3", "second note"));
    let refer = |id: &str| format!("<w:p><w:r><w:t>see</w:t><w:footnoteReference w:id=\"{id}\"/></w:r></w:p>");
    let filler: String = (0..70).map(|n| p("", &format!("line {n}"))).collect();
    let d = open_with(&[("footnotes.xml", "footnotes", notes)], &format!("{}{filler}{}", refer("2"), refer("3")));
    let l = lay(&d);
    let all = lines(&l);
    let find = |t: &str| all.iter().find(|l| l.text == t).unwrap();
    assert_eq!((find("first note").page, find("second note").page), (0, 1));
    let note = find("first note");
    assert_eq!(note.area, Area::Note);
    near(note.top + note.height, 841.9 - 72.0);
    // Text stops above the notes.
    let low = all.iter().filter(|l| l.area == Area::Body && l.page == 0).map(|l| l.top + l.height).fold(0.0, f32::max);
    assert!(low < note.top - 10.0);
}

#[test]
fn sc02_columns_before_a_continuous_section_end_level() {
    let cols = "<w:p><w:pPr><w:sectPr><w:type w:val=\"continuous\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/><w:cols w:num=\"2\" w:space=\"720\"/></w:sectPr></w:pPr></w:p>";
    let text: String = (0..20).map(|n| p("", &format!("line {n}"))).collect();
    let last = "<w:sectPr><w:type w:val=\"continuous\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/></w:sectPr>";
    let l = lay(&open(&format!("{text}{cols}{}{last}", p("", "after"))));
    assert_eq!(l.pages.len(), 1);
    let b = body(&l);
    let left = b.iter().filter(|l| l.text.starts_with("line") && l.left < 200.0).count();
    let right = b.iter().filter(|l| l.text.starts_with("line") && l.left > 200.0).count();
    assert_eq!((left, right), (10, 10));
    near(b.iter().find(|l| l.text == "after").unwrap().top, 72.0 + 10.0 * 11.5);
    assert_eq!(l.pages[0].zones.len(), 2);
}

/// The end of a section with some columns, in an empty paragraph as Word writes it.
fn section(kind: &str, more: &str) -> String {
    format!("<w:p>{}</w:p>", section_in(kind, more))
}

fn section_in(kind: &str, more: &str) -> String {
    format!(
        "<w:pPr><w:sectPr><w:type w:val=\"{kind}\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/>{more}</w:sectPr></w:pPr>"
    )
}

const TWO: &str = "<w:cols w:num=\"2\" w:space=\"720\"/>";

/// The top of the line with a text, in lines below the margin when every one is 11.5 points high.
fn top(all: &[Seen], text: &str) -> f32 {
    all.iter().find(|l| l.text == text).unwrap_or_else(|| panic!("no {text} in {all:?}")).top - 72.0
}

/// Cases of Word's own files `word-balance` and `word-balance2`, where the space between a section and
/// the next one is the space after the first and that before the second, and not the larger of them.
#[test]
fn sc10_space_around_the_end_of_a_section_adds_up() {
    let after = |tw: u32| format!("<w:spacing w:after=\"{tw}\"/>");
    let before = |tw: u32| format!("<w:spacing w:before=\"{tw}\"/>");
    let four = |tw: u32| (0..4).map(|n| p(&after(tw), &format!("{n}"))).collect::<String>();
    let gap = |text: &str, rest: &str| {
        let last = section("continuous", "");
        let l = body(&lay(&open(&format!(
            "{}{}{text}{}{rest}{last}",
            p("", "top"),
            section("nextPage", ""),
            section("continuous", TWO)
        ))));
        (
            top(&l, "end")
                - l.iter()
                    .filter(|l| l.text.parse::<u8>().is_ok())
                    .map(|l| l.top + l.height - 72.0)
                    .fold(0.0, f32::max),
            l,
        )
    };
    near(gap(&four(120), &p(&before(240), "end")).0, 18.0);
    near(gap(&four(240), &p(&before(120), "end")).0, 18.0);
    near(gap(&four(120), &p("", "end")).0, 6.0);
    // Paragraphs of one style can leave out their own part here too (`continuous-context` of docxide).
    let quiet = |space: &str| format!("<w:spacing {space}/><w:contextualSpacing/>");
    near(gap(&(0..2).map(|n| p(&quiet("w:after=\"240\""), &format!("{n}"))).collect::<String>(), &p("", "end")).0, 0.0);
    near(gap(&four(0), &p(&quiet("w:before=\"240\""), "end")).0, 0.0);
    // The space after the last line of the first column counts too, when it reaches further down.
    let text = format!("{}{}{}{}{}", p("", "0"), p("", "1"), p(&after(480), "2"), p("", "3"), p("", "4"));
    let (space, l) = gap(&text, &p(&before(240), "end"));
    near(space, 36.0);
    near(top(&l, "3"), top(&l, "0"));
    // And so it is without columns.
    let one = format!("{}{}{}", p(&after(120), "0"), section("nextPage", ""), p(&before(240), "end"));
    near(top(&body(&lay(&open(&(one + &section("continuous", ""))))), "end"), 11.5 + 18.0);
}

/// The paragraph that only ends a section takes its own space after off what the next one begins with
/// (`word-rules2` Q2a), and all columns begin below the space after the text above them.
#[test]
fn sc10_columns_begin_level() {
    let end = |kind: &str, more: &str| section(kind, more).replace("<w:pPr>", "<w:pPr><w:spacing w:after=\"200\"/>");
    let above = p("<w:spacing w:after=\"200\"/>", "top") + &end("nextPage", "");
    let text: String = (0..4).map(|n| p("", &format!("{n}"))).collect();
    let l = body(&lay(&open(&format!("{above}{text}{}{}", section("continuous", TWO), section("continuous", "")))));
    near(top(&l, "0"), 21.5);
    near(top(&l, "2"), 21.5);
    let l = body(&lay(&open(&format!(
        "{}{}{}",
        end("nextPage", ""),
        p("<w:spacing w:before=\"1440\"/>", "0"),
        section("nextPage", "")
    ))));
    near(top(&l, "0"), 62.0);
}

/// `word-balance` W1a: the end of a paragraph after a column break is a line of its own in the next column.
#[test]
fn sc11_a_column_break_at_the_end_of_a_paragraph_leaves_a_line() {
    let broken = "<w:p><w:r><w:t>one</w:t></w:r><w:r><w:br w:type=\"column\"/></w:r></w:p>";
    let l = body(&lay(&open(&format!("{broken}{}{}", p("", "two"), section("nextPage", TWO)))));
    near(top(&l, "two"), 11.5);
    // Pages after the one with the break end level again (`word-balance2` C2).
    let rest: String = (0..130).map(|n| p("", &format!("{n}"))).collect();
    let l = body(&lay(&open(&format!("{broken}{rest}{}{}", section("nextPage", TWO), section("continuous", "")))));
    let last = l.iter().map(|l| l.page).max().unwrap();
    let count = |left: bool| l.iter().filter(|s| s.page == last && (s.left < 200.0) == left).count();
    assert!(last == 1 && count(true).abs_diff(count(false)) <= 1, "{} and {}", count(true), count(false));
    let within = "<w:p><w:r><w:t>one</w:t></w:r><w:r><w:br w:type=\"column\"/><w:t>two</w:t></w:r></w:p>";
    near(top(&body(&lay(&open(&format!("{within}{}", section("nextPage", TWO))))), "two"), 0.0);
}

/// `word-next-column` N1: a column that a section begins in keeps the space before its first paragraph.
#[test]
fn sc05_a_section_begins_in_the_next_column() {
    let text = format!(
        "{}{}{}{}",
        p("", "one"),
        section("nextPage", TWO),
        p("<w:spacing w:before=\"1440\"/>", "two"),
        section("nextColumn", TWO)
    );
    let l = body(&lay(&open(&text)));
    let two = l.iter().find(|l| l.text == "two").unwrap();
    near(two.top, 72.0 + 72.0);
    near(two.left, 315.65);
    assert_eq!(two.page, 0);
    // The page keeps the columns that it has, and the ones of the section are on the next (`word-next-column` N4
    // and `word-column-stops` CS1).
    let wide =
        "<w:cols w:num=\"2\" w:equalWidth=\"0\"><w:col w:w=\"2000\" w:space=\"720\"/><w:col w:w=\"6306\"/></w:cols>";
    let long = (0..30).map(|_| LONG).collect::<Vec<_>>().join(" ");
    let text = format!("{}{}{}{}", p("", "one"), section("nextPage", TWO), p("", &long), section("nextColumn", wide));
    let l = body(&lay(&open(&text)));
    let lefts = |page: usize| {
        let mut all: Vec<i32> = l.iter().filter(|s| s.page == page).map(|s| s.left.round() as i32).collect();
        all.dedup();
        all
    };
    assert_eq!((lefts(0), lefts(1)), (vec![72, 316], vec![72, 208]));
    let widest = |page: usize, left: f32| {
        l.iter().filter(|s| s.page == page && s.left > left).map(|s| s.right - s.left).fold(0.0, f32::max)
    };
    assert!(widest(0, 300.0) < 208.0 && widest(1, 200.0) > 250.0);
}

/// The rectangles of the lines around a page.
fn frame(l: &Layout, page: usize) -> Vec<[f32; 4]> {
    let rules = l.pages[page].items.iter().filter_map(|i| match &i.what {
        What::Rule { from, to, border } => Some((from, to, border.width / 2.0)),
        _ => None,
    });
    rules
        .map(
            |(a, z, half)| {
                if a.1 == z.1 { [a.0, a.1 - half, z.0, z.1 + half] } else { [a.0 - half, a.1, a.0 + half, z.1] }
            },
        )
        .collect()
}

/// A page of a file from a set that docx4j measured in Word: A4 with margins of 72 points, headers at 35.4 points
/// and thin lines on all sides at 24 points from the text.
fn framed(attrs: &str, sides: &[&str], more: &str, parts: &[(&str, &str, String)], settings: &str) -> Layout {
    let line = |s: &&str| format!("<w:{s} w:val=\"single\" w:sz=\"4\" w:space=\"24\" w:color=\"000000\"/>");
    let borders: String = sides.iter().map(line).collect();
    let refs: String =
        (0..parts.len()).map(|n| format!("<w:{}Reference w:type=\"default\" r:id=\"rIdT{n}\"/>", parts[n].1)).collect();
    let sect = format!(
        "<w:sectPr>{refs}<w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/><w:pgBorders{attrs}>{borders}</w:pgBorders>{more}</w:sectPr>"
    );
    let text: String = (0..70).map(|n| p("", &format!("{n}"))).collect();
    let settings = ("settings.xml", "settings", format!("<w:settings>{settings}</w:settings>"));
    let parts: Vec<_> = parts.iter().cloned().chain([settings]).collect();
    lay(&open_with(&parts, &format!("{text}{sect}")))
}

const BOX: [&str; 4] = ["top", "left", "bottom", "right"];

#[track_caller]
fn around(l: &Layout, page: usize, [left, top, right, bottom]: [f32; 4]) {
    let all = frame(l, page);
    assert_eq!(all.len(), 4, "{all:?}");
    let edge = |n: usize, f: fn(f32, f32) -> f32| all.iter().map(|r| r[n]).reduce(f).unwrap();
    let got = [edge(0, f32::min), edge(1, f32::min), edge(2, f32::max), edge(3, f32::max)];
    let near = got.iter().zip([left, top, right, bottom]).all(|(a, b)| (a - b).abs() < 0.35);
    assert!(near, "{got:?} is not {:?}", [left, top, right, bottom]);
}

#[test]
fn pb01_lines_around_pages_are_where_word_draws_them() {
    // From the text (wpb01) and from the edge of the paper (wpb02).
    around(&framed("", &BOX, "", &[], ""), 0, [47.54, 47.54, 547.9, 794.64]);
    around(&framed(" w:offsetFrom=\"page\"", &BOX, "", &[], ""), 0, [24.0, 24.0, 571.42, 818.16]);
    // Two sides alone are as long as the text (wpb10), or as the paper (wpd54).
    let two = |attrs: &str| frame(&framed(attrs, &["top", "bottom"], "", &[], ""), 0);
    assert!(two("").iter().all(|r| (r[0] - 72.0).abs() < 0.3 && (r[2] - 523.4).abs() < 0.3), "{:?}", two(""));
    let page = two(" w:offsetFrom=\"page\"");
    assert!(page.iter().all(|r| r[0].abs() < 0.3 && (r[2] - 595.3).abs() < 0.3), "{page:?}");
}

#[test]
fn pb02_lines_around_pages_go_around_headers_and_footers() {
    let part = |kind: &str, tag: &str| {
        (format!("{kind}1.xml"), kind.to_string(), format!("<w:{tag}>{}</w:{tag}>", p("", "some text")))
    };
    let (head, foot) = (part("header", "hdr"), part("footer", "ftr"));
    let refs = |p: &(String, String, String)| (p.0.clone(), p.1.clone(), p.2.clone());
    let lay = |parts: &[(String, String, String)], more: &str, settings: &str| {
        let parts: Vec<_> = parts.iter().map(|p| (p.0.as_str(), p.1.as_str(), p.2.clone())).collect();
        framed("", &BOX, more, &parts, settings)
    };
    let both = [refs(&head), refs(&foot)];
    // wpb08, wpb09, wpd44 and wpd47.
    around(&lay(&both, "", ""), 0, [47.54, 10.8, 547.9, 831.12]);
    let (not_head, not_foot) = ("<w:bordersDoNotSurroundHeader/>", "<w:bordersDoNotSurroundFooter/>");
    around(&lay(&both, "", &format!("{not_head}{not_foot}")), 0, [47.54, 47.54, 547.9, 794.64]);
    around(&lay(&both, "", not_head), 0, [47.54, 47.54, 547.9, 831.12]);
    around(&lay(&[refs(&head)], "", ""), 0, [47.54, 10.8, 547.9, 794.64]);
    // A first page without a header of its own has nothing to go around (wpd61).
    let first = lay(&[refs(&head)], "<w:titlePg/>", "");
    around(&first, 0, [47.54, 47.54, 547.9, 794.64]);
    around(&first, 1, [47.54, 10.8, 547.9, 794.64]);
}

#[test]
fn pb03_lines_can_be_around_the_first_page_only_or_all_but_that() {
    let count = |attrs: &str| {
        let l = framed(attrs, &BOX, "", &[], "");
        l.pages.iter().enumerate().map(|(n, _)| frame(&l, n).len()).collect::<Vec<_>>()
    };
    assert_eq!(count(" w:display=\"allPages\""), [4, 4]);
    assert_eq!(count(" w:display=\"firstPage\""), [4, 0]);
    assert_eq!(count(" w:display=\"notFirstPage\""), [0, 4]);
    // They are drawn over the text, unless the file says otherwise.
    let last = |attrs: &str| {
        let l = framed(attrs, &BOX, "", &[], "");
        matches!(l.pages[0].items.last().unwrap().what, What::Rule { .. })
    };
    assert!(last("") && !last(" w:zOrder=\"back\""));
}

/// `wpc01`, `wpc06` and `wpc07`: sections that share a page.
#[test]
fn pb04_a_page_has_the_lines_of_the_section_that_it_begins_in() {
    let borders = |attrs: &str, space: u32| {
        let line = |s: &str| format!("<w:{s} w:val=\"single\" w:sz=\"4\" w:space=\"{space}\"/>");
        format!("<w:pgBorders{attrs}>{}</w:pgBorders>", BOX.map(line).concat())
    };
    let text = |n: usize| (0..n).map(|n| p("", &format!("{n}"))).collect::<String>();
    let lay = |attrs: &str| {
        let (a, b) = (section("nextPage", &borders("", 24)), section("continuous", &borders(attrs, 4)));
        lay(&open(&format!("{}{a}{}{b}", text(20), text(120))))
    };
    let l = lay("");
    around(&l, 0, [47.54, 47.54, 547.9, 794.64]);
    around(&l, 1, [67.46, 67.46, 527.98, 774.72]);
    let count = |attrs: &str| (0..3).map(|n| frame(&lay(attrs), n).len()).collect::<Vec<_>>();
    assert_eq!(count(" w:display=\"firstPage\""), [4, 0, 0]);
    assert_eq!(count(" w:display=\"notFirstPage\""), [4, 4, 4]);
}

/// `word-watertight-sections` SC3 and `word-watertight-settings` ST3.
#[test]
fn hd09_the_gutter_can_be_at_the_top() {
    let sect = section("nextPage", "").replace("w:left=\"1440\"/>", "w:left=\"1440\" w:gutter=\"1440\"/>");
    let text = |settings: &str| {
        let part = ("settings.xml", "settings", format!("<w:settings>{settings}</w:settings>"));
        let first = body(&lay(&open_with(&[part], &(p("", "text") + &sect)))).remove(0);
        (first.left, first.top)
    };
    assert_eq!(text(""), (144.0, 72.0));
    assert_eq!(text("<w:gutterAtTop/>"), (72.0, 144.0));
    // Pages that are bound at the side have it there.
    assert_eq!(text("<w:mirrorMargins/><w:gutterAtTop/>"), (144.0, 72.0));
}

/// The numbers of the pages, up to the empty one at the end, when section B begins on the page of section A and counts from `start`. All
/// numbers are from `word-watertight-sections` SC2 and `word-watertight-pages` PG2.
fn numbers(a: usize, b: usize, start: &str, then: &str) -> Vec<i32> {
    let text = |n: usize| (0..n).map(|n| p("", &format!("{n}"))).collect::<String>();
    let from = format!("<w:pgNumType w:start=\"{start}\"/>");
    let (first, second) = (section("nextPage", ""), section("continuous", &from));
    let l = lay(&open(&format!("{}{first}{}{second}{then}", text(a), text(b))));
    l.pages[..l.pages.len() - 1].iter().map(|p| p.number).collect()
}

#[test]
fn hd05_a_count_that_begins_on_a_page_of_another_section_goes_on_after_it() {
    assert_eq!(numbers(20, 110, "7", ""), [1, 8, 9]);
    assert_eq!(numbers(20, 60, "1", ""), [1, 2]);
    // Nothing of the section fits on the page before.
    assert_eq!(numbers(60, 80, "7", ""), [1, 7, 8]);
    // A section without a count of its own goes on with the one before it, and the last new count wins.
    let more = |kind: &str, start: &str| p("", "more") + &section(kind, start);
    assert_eq!(numbers(20, 5, "7", &more("nextPage", "")), [1, 8]);
    let (long, from) = ((0..60).map(|_| p("", "c")).collect::<String>(), "<w:pgNumType w:start=\"20\"/>");
    assert_eq!(numbers(20, 5, "7", &(long.clone() + &section("continuous", ""))), [1, 8]);
    assert_eq!(numbers(20, 5, "7", &(long + &section("continuous", from))), [1, 21]);
}

/// `word-rules2` Q7c: a paragraph over columns of different widths is as low as it can be.
#[test]
fn sc02_columns_of_different_widths_end_level_too() {
    let cols =
        "<w:cols w:num=\"2\" w:equalWidth=\"0\"><w:col w:w=\"2000\" w:space=\"720\"/><w:col w:w=\"6306\"/></w:cols>";
    let text = p("", &format!("{LONG} {LONG} {LONG} {LONG}"));
    let l = body(&lay(&open(&format!("{text}{}{}", section("continuous", cols), section("continuous", "")))));
    let count = |left: bool| l.iter().filter(|s| (s.left < 200.0) == left && !s.text.is_empty()).count();
    assert!(count(true).abs_diff(count(false)) <= 1, "{} and {} lines", count(true), count(false));
}

/// Columns that the file gives no width at all must not stop anything.
#[test]
fn columns_without_any_width_still_show_their_text() {
    let cols = "<w:cols w:num=\"2\" w:equalWidth=\"0\"><w:col w:w=\"0\" w:space=\"0\"/><w:col w:w=\"0\"/></w:cols>";
    for kind in ["continuous", "nextPage"] {
        let l = body(&lay(&open(&format!("{}{}{}", p("", "one two"), section(kind, cols), section("continuous", "")))));
        let text: String = l.iter().map(|s| s.text.as_str()).collect();
        assert!(text.contains("one") && l.iter().all(|s| s.left.is_finite() && s.top.is_finite()), "{text}");
    }
}

/// What is known of Word, though SC-12 has not been measured there: columns without text have no line beside
/// them.
#[test]
fn sc12_a_line_stands_between_columns_with_text() {
    let lines = |n: usize| {
        let text: String = (0..n).map(|n| p("", &format!("{n}"))).collect();
        let cols = "<w:cols w:num=\"3\" w:space=\"720\" w:sep=\"1\"/>";
        let l = lay(&open(&(text + &section("nextPage", cols))));
        frame(&l, 0).iter().map(|r| ((r[0] + r[2]) / 2.0).round() as i32).collect::<Vec<_>>()
    };
    assert!(lines(20).is_empty());
    assert_eq!(lines(80), [216]);
    assert_eq!(lines(140), [216, 379]);
}

#[test]
fn clicks_find_the_place_the_caret_is_drawn_at() {
    let arabic = "<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>שלום עולם</w:t></w:r></w:p>";
    let d = open(&format!(
        "{}{arabic}{}",
        p("<w:jc w:val=\"both\"/>", LONG),
        table("", &[("", vec![p("", "in a cell"), p("", "next")])])
    ));
    let l = lay(&d);
    let mut seen = 0;
    for para in d.snapshot().body().paras() {
        for at in 0..=para.text.chars().count() {
            let Some(c) = l.caret(para.id, at, false, 0) else { panic!("no caret at {at} of {}", para.text) };
            let (id, hit, _) = l.hit(c.page, c.x, c.top + c.height / 2.0, &[Area::Body]).unwrap();
            assert_eq!((id, hit), (para.id, at), "{}", para.text);
            seen += 1;
        }
    }
    assert!(seen > 200);
}

#[test]
fn covers_what_is_selected() {
    let d = open(&p("", LONG));
    let l = lay(&d);
    let id = d.snapshot().body().paras()[0].id;
    let all = l.cover(id, 0..LONG.len());
    assert_eq!(all.len(), body(&l).len());
    let part = l.cover(id, 4..9);
    assert_eq!(part.len(), 1);
    let (a, z) = (l.caret(id, 4, false, 0).unwrap(), l.caret(id, 9, true, 0).unwrap());
    near(part[0].1.x, a.x);
    near(part[0].1.right(), z.x);
}

#[test]
fn typing_only_shapes_what_changed_and_ends_up_the_same() {
    let text: String = (0..300).map(|n| p("", &format!("{n} {LONG}"))).collect();
    let rows: Vec<_> = (0..30).map(|n| ("", vec![p("", &format!("row {n}")), p("", "x")])).collect();
    let mut d = open(&format!("{text}{}{text}", table("", &rows)));
    let mut e = engine();
    let mut l = e.layout(d.snapshot());
    assert!(l.pages.len() > 10);
    for (n, para) in [(5, 5), (100, 100), (310, 310)] {
        let id = d.snapshot().body().paras()[para].id;
        d.edit(None, |e| e.insert_text(Pos { para: id, at: 1 }, "some more words ", None).map(|_| None)).unwrap();
        l = e.layout(d.snapshot());
        assert!(e.shaped <= 2, "{} paragraphs shaped again for {n}", e.shaped);
        assert_eq!(lines(&l), lines(&lay(&d)));
    }
}

#[test]
fn a_new_definition_only_shapes_the_text_that_uses_it() {
    let style = |id: &str, kind: &str, look: &str| {
        format!("<w:style w:type=\"{kind}\" w:styleId=\"{id}\"><w:name w:val=\"{id}\"/>{look}</w:style>")
    };
    let level = |text: &str, left: u32| {
        format!(
            "<w:abstractNum w:abstractNumId=\"3\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"{text}\"/><w:pPr><w:ind w:left=\"{left}\"/></w:pPr></w:lvl></w:abstractNum>"
        )
    };
    let num = |id: u32| format!("<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"3\"/></w:num>");
    // Some of the text names definitions that are not there yet, each in another way.
    let box_ = float("<wp:wrapNone/>", 0, 0, 300, 100);
    let inside = p("<w:pStyle w:val=\"Boxed\"/>", "in a box");
    let inside = format!("</wps:spPr><wps:txbx><w:txbxContent>{inside}</w:txbxContent></wps:txbx>");
    let box_ = format!("<w:p>{}</w:p>", box_.replace("</wps:spPr>", &inside));
    let named = [
        p("<w:pStyle w:val=\"Quote\"/>", LONG),
        "<w:p><w:r><w:rPr><w:rStyle w:val=\"Strong\"/></w:rPr><w:t>strong</w:t></w:r></w:p>".into(),
        p("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"7\"/></w:numPr>", LONG),
        p("<w:pStyle w:val=\"Listed\"/>", LONG),
        table("<w:tblStyle w:val=\"Grid\"/>", &[("", vec![p("", "a cell"), p("", LONG)])]),
        box_,
    ];
    let text: String = (0..200).map(|n| p("", &format!("{n} {LONG}"))).collect();
    let mut d = open(&format!("{text}{}{text}", named.concat()));
    let mut e = engine();
    let first = e.layout(d.snapshot());
    let all = e.shaped;
    let steps: Vec<(&str, &str, Option<String>, usize)> = vec![
        // Nothing uses this one.
        ("styles", "Note", Some(style("Note", "paragraph", "<w:rPr><w:sz w:val=\"60\"/></w:rPr>")), 0),
        ("styles", "Quote", Some(style("Quote", "paragraph", "<w:rPr><w:sz w:val=\"30\"/></w:rPr>")), 2),
        ("styles", "Strong", Some(style("Strong", "character", "<w:rPr><w:sz w:val=\"48\"/></w:rPr>")), 2),
        ("styles", "Boxed", Some(style("Boxed", "paragraph", "<w:rPr><w:sz w:val=\"30\"/></w:rPr>")), 2),
        ("styles", "Grid", Some(style("Grid", "table", "<w:rPr><w:sz w:val=\"40\"/></w:rPr>")), 4),
        ("numbering", "abstractNum:3", Some(level("%1.", 1440)), 0),
        ("numbering", "num:7", Some(num(7)), 2),
        ("numbering", "num:9", Some(num(9)), 2),
        (
            "styles",
            "Listed",
            Some(style("Listed", "paragraph", "<w:pPr><w:numPr><w:numId w:val=\"9\"/></w:numPr></w:pPr>")),
            2,
        ),
        // The list behind both of them. The numbers read the same, but stand elsewhere.
        ("numbering", "abstractNum:3", Some(level("%1.", 2880)), 4),
        ("numbering", "abstractNum:3", Some(level("(%1)", 2880)), 4),
        ("styles", "Quote", Some(style("Quote", "paragraph", "<w:basedOn w:val=\"Note\"/>")), 3),
        ("styles", "Note", Some(style("Note", "paragraph", "<w:rPr><w:sz w:val=\"16\"/></w:rPr>")), 3),
        ("settings", "zoom", Some("<w:zoom w:percent=\"90\"/>".into()), 0),
        ("settings", "defaultTabStop", Some("<w:defaultTabStop w:val=\"100\"/>".into()), all),
        ("settings", "mirrorMargins", Some("<w:mirrorMargins/>".into()), 0),
        ("styles", "Quote", None, 3),
    ];
    let mut pages = first;
    let count = steps.len();
    for (sheet, key, xml, most) in steps {
        d.edit(None, |e| e.define(sheet, key, xml.as_deref()).map(|_| None)).unwrap();
        let now = e.layout(d.snapshot());
        assert!(e.shaped <= most, "{} paragraphs shaped again for {sheet} {key}", e.shaped);
        assert_eq!(lines(&now), lines(&lay(&d)), "after {sheet} {key}");
        if key == "Note" && most == 0 {
            let same = |(a, b)| std::sync::Arc::ptr_eq(a, b);
            assert!(pages.pages.iter().zip(&now.pages).all(same), "no page is made again");
        }
        pages = now;
    }
    for n in 0..count {
        d.undo().unwrap();
        let now = e.layout(d.snapshot());
        assert_eq!(lines(&now), lines(&lay(&d)), "undo {n}");
    }
}

#[test]
fn pages_after_a_change_are_taken_over_when_they_begin_as_before() {
    let chapter = |n: usize| p("<w:pageBreakBefore/>", &format!("{n}")) + &p("", LONG).repeat(30);
    let mut d = open(&(0..12).map(chapter).collect::<String>());
    let mut e = engine();
    let before = e.layout(d.snapshot());
    assert_eq!(before.pages.len(), 24);
    let kept = |a: &Layout, b: &Layout| -> Vec<bool> {
        let new = |p| b.pages.iter().any(|q| std::sync::Arc::ptr_eq(p, q));
        a.pages.iter().map(new).collect()
    };
    let id = d.snapshot().body().paras()[31 * 5 + 2].id;
    d.edit(None, |e| e.insert_text(Pos { para: id, at: 0 }, LONG, None).map(|_| None)).unwrap();
    let after = e.layout(d.snapshot());
    let same = kept(&before, &after);
    assert_eq!(same.iter().filter(|s| !**s).count(), 2, "only one chapter is new: {same:?}");
    assert_eq!(lines(&after), lines(&lay(&d)));
    // Nothing is left to do when nothing changed.
    assert!(kept(&after, &e.layout(d.snapshot())).iter().all(|s| *s));

    // One paragraph more moves the others along, in this section and in the next one. A block of the body can
    // hold several paragraphs.
    let chapters = |from: usize| {
        let all = |n: std::ops::Range<usize>| n.map(chapter).collect::<String>();
        format!("<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>{}", all(from..from + 5), all(from + 5..from + 6))
    };
    let mut d = open(&(chapters(0) + &section("nextPage", "") + &chapters(6) + &section("nextPage", "")));
    let mut e = engine();
    let before = e.layout(d.snapshot());
    let id = d.snapshot().body().paras()[31 * 5 + 2].id;
    d.edit(None, |e| e.split(Pos { para: id, at: 0 }).map(|_| None)).unwrap();
    let after = e.layout(d.snapshot());
    let same = kept(&before, &after);
    assert!(same.iter().filter(|s| !**s).count() <= 2, "only one chapter is new: {same:?}");
    assert_eq!(lines(&after), lines(&lay(&d)));
}

#[test]
fn a_header_changes_without_its_pages() {
    let part = |n: &str, tag: &str, text: &str| {
        let field = "<w:fldSimple w:instr=\"PAGE\"><w:r><w:t>1</w:t></w:r></w:fldSimple>";
        (format!("{n}.xml"), format!("<w:{tag}><w:p><w:r><w:t>{text}</w:t></w:r>{field}</w:p></w:{tag}>"))
    };
    let (one, two) = (part("h1", "hdr", "one"), part("h2", "hdr", "two"));
    let sect = |id: &str| {
        format!(
            "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"{id}\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>"
        )
    };
    let text = p("", LONG).repeat(60);
    let body = format!("{text}<w:p><w:pPr>{}</w:pPr></w:p>{text}{}", sect("rIdT0"), sect("rIdT1"));
    let mut d = open_with(&[(&one.0, "header", one.1), (&two.0, "header", two.1)], &body);
    let mut e = engine();
    let before = e.layout(d.snapshot());
    let first = before.pages.iter().filter(|p| p.section == 0).count();
    assert!(first >= 2 && before.pages.len() >= first + 2, "{first} of {}", before.pages.len());
    let id = d.snapshot().story("word/h2.xml").unwrap().paras()[0].id;
    let write = |d: &mut Document, text: &str| {
        d.edit(None, |e| e.insert_text(Pos { para: id, at: 0 }, text, None).map(|_| None)).unwrap();
    };
    write(&mut d, "more ");
    let after = e.layout(d.snapshot());
    // The body is not even looked at, and pages with the other header are the same ones.
    let same =
        |a: &Layout, b: &Layout| a.pages.iter().zip(&b.pages).filter(|(a, b)| std::sync::Arc::ptr_eq(a, b)).count();
    assert_eq!(same(&before, &after), first);
    assert_eq!(lines(&after), lines(&lay(&d)));
    // One that takes more room pushes the text.
    write(&mut d, &LONG.repeat(6));
    let tall = e.layout(d.snapshot());
    assert!(tall.pages.last().unwrap().body.y > after.pages.last().unwrap().body.y);
    assert_eq!(lines(&tall), lines(&lay(&d)));
}

#[test]
fn dr_shapes_of_strict_files_are_shapes_too() {
    let pale = "<a:schemeClr val=\"accent1\"><a:lumMod val=\"20000\"/><a:lumOff val=\"80000\"/></a:schemeClr>";
    let usual = float("<wp:wrapNone/>", 100, 100, 150, 60).replace("<a:srgbClr val=\"FF0000\"/>", pale);
    let strict = usual.replace("wps:", "wp:").replace("0000\"/>", "0%\"/>");
    assert!(strict.contains("\"20%\""));
    let art = |xml: &str| {
        let l = lay(&open(&format!("<w:p>{xml}</w:p>")));
        l.pages[0].items.iter().find_map(|i| match &i.what {
            What::Art { art, .. } => Some(format!("{art:?}")),
            _ => None,
        })
    };
    assert_ne!(usual, strict);
    assert!(art(&usual).unwrap().starts_with("Shape"));
    assert_eq!(art(&strict), art(&usual));
}

#[test]
fn paragraphs_without_room_still_have_a_caret() {
    let nested =
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"2000\"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>";
    let table = nested.replace("<w:p/>", &format!("{nested}<w:p/>"));
    let end = "<w:sectPr><w:type w:val=\"continuous\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr>";
    let (one, two, three) = (p("", "one"), p("", "two"), p("", "three"));
    let d = open(&format!("{one}<w:p><w:pPr>{end}</w:pPr></w:p>{two}{table}{three}{end}"));
    let l = lay(&d);
    let paras = d.snapshot().body().paras();
    let y = |n: usize| l.caret(paras[n].id, 0, false, 0).unwrap_or_else(|| panic!("no caret in {n}")).top;
    // 0 one, 1 the end of the section, 2 two, 3 in the inner table, 4 after it, 5 three
    assert!((y(1) - y(2)).abs() < 2.0, "it takes no room: {} {}", y(1), y(2));
    assert!(y(4) > y(3) && y(4) <= y(5), "{:?}", [y(2), y(3), y(4), y(5)]);
    let c = l.caret(paras[2].id, 0, false, 0).unwrap();
    let (id, ..) = l.hit(c.page, c.x, c.top + 5.0, &[Area::Body]).unwrap();
    assert_eq!(id, paras[2].id, "and a click there goes to what does show");
}

#[test]
fn links_in_a_table_of_contents_look_like_the_text_around_them() {
    let look = "<w:color w:val=\"0000FF\"/><w:u w:val=\"single\"/>";
    let style = |id: &str, name: &str| {
        format!(
            "<w:style w:type=\"character\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:rPr>{look}</w:rPr></w:style>"
        )
    };
    let styles = format!("<w:styles>{}{}</w:styles>", style("Link", "Hyperlink"), style("Other", "Other"));
    let run = |props: &str, text: &str| format!("<w:r><w:rPr>{props}</w:rPr><w:t>{text}</w:t></w:r>");
    let link = |to: &str, inner: &str| format!("<w:hyperlink w:anchor=\"{to}\">{inner}</w:hyperlink>");
    let linked = "<w:rStyle w:val=\"Link\"/>";
    let field = "<w:r><w:fldChar w:fldCharType=\"begin\"/><w:instrText>HYPERLINK \\l \"_Toc1\"</w:instrText>\
                 <w:fldChar w:fldCharType=\"separate\"/></w:r>";
    let body = [
        link("_Toc1", &(run(linked, "a") + &run("<w:rStyle w:val=\"Other\"/>", "b"))),
        link("_Toc1", &run(&format!("{linked}<w:color w:val=\"FF0000\"/>"), "c")),
        link("Place", &run(linked, "d")),
        field.to_string() + &run(linked, "e") + "<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
        run(linked, "f"),
    ];
    let d = open_with(&[("styles.xml", "styles", styles)], &format!("<w:p>{}</w:p>", body.concat()));
    let l = lay(&d);
    let What::Text { para, .. } = &l.pages[0].items[0].what else { panic!() };
    let look = |(at, c): (usize, char)| {
        let cluster = para.shaped.clusters.iter().find(|k| k.at == at as u32).unwrap();
        let f = &para.shaped.looks[usize::from(cluster.look)].format;
        (c, f.color.map(|c| [c.0, c.1, c.2]), f.underline.is_some())
    };
    let looks: Vec<(char, Option<[u8; 3]>, bool)> =
        para.para.text.chars().enumerate().filter(|(_, c)| c.is_ascii()).map(look).collect();
    let (red, blue) = (Some([255, 0, 0]), Some([0, 0, 255]));
    let want = [('a', None, false), ('b', blue, true), ('c', red, false), ('d', blue, true)];
    assert_eq!(looks[..4], want);
    assert_eq!(looks[4..], [('e', None, false), ('f', blue, true)]);
}

#[test]
fn text_boxes_in_footers_know_the_number_of_pages() {
    let field = "<w:p><w:fldSimple w:instr=\"NUMPAGES\"><w:r><w:t>7</w:t></w:r></w:fldSimple></w:p>";
    let shape = float("<wp:wrapNone/>", 0, 0, 100, 40);
    let shape = shape
        .replace("</wps:spPr>", &format!("</wps:spPr><wps:txbx><w:txbxContent>{field}</w:txbxContent></wps:txbx>"));
    assert!(shape.contains("NUMPAGES"));
    let footer = ("f.xml", "footer", format!("<w:ftr><w:p>{shape}</w:p></w:ftr>"));
    let sect = "<w:sectPr><w:footerReference w:type=\"default\" r:id=\"rIdT0\"/></w:sectPr>";
    let text = p("", "x") + &p("<w:pageBreakBefore/>", "x").repeat(11);
    let l = lay(&open_with(&[footer], &format!("{text}{sect}")));
    assert_eq!(l.pages.len(), 12);
    // The file says 7. What is shown takes the place of that one character.
    let digits = |p: &write_layout::Page| {
        let shown = p.items.iter().filter_map(|i| match &i.what {
            What::Text { para, .. } if i.area != Area::Body => Some(para.shaped.clusters.len()),
            _ => None,
        });
        shown.sum::<usize>()
    };
    assert!(l.pages.iter().all(|p| digits(p) == 2), "{:?}", l.pages.iter().map(|p| digits(p)).collect::<Vec<_>>());
}

#[test]
fn fonts_to_choose_from() {
    let fonts = fonts();
    let names = fonts.families();
    for known in ["Arial", "Calibri", "Cambria", "Courier New", "Times New Roman"] {
        assert!(names.iter().any(|n| n == known), "{known}: {names:?}");
    }
    // Stand-ins do their work unseen, and signs are not for writing.
    for hidden in ["Carlito", "Liberation Sans", "Symbol", "Wingdings", "Noto Symbols CF"] {
        assert!(!names.iter().any(|n| n == hidden), "{hidden}: {names:?}");
    }
    assert!(names.is_sorted_by_key(|n| n.to_lowercase()));
    assert_eq!(fonts.drawn_with("calibri"), Some("Carlito"));
    assert_eq!(fonts.drawn_with("Carlito"), Some("Carlito"));
    assert_eq!(fonts.drawn_with("Zapfino"), None);
    // Some documents name a face instead of a family.
    let mut fonts = fonts;
    for (name, family, weight, italic) in [
        ("Arial Bold", "Liberation Sans", 700, false),
        ("Times New Roman Italic", "Liberation Serif", 400, true),
        ("Calibri,BoldItalic", "Carlito", 700, true),
    ] {
        let id = fonts.named(&name.into(), false, false).unwrap();
        let face = fonts.face(id);
        assert_eq!((face.family.as_str(), face.weight, face.italic), (family, weight, italic), "{name}");
    }
}

/// The cells of a page, by the text that stands in the model at their place.
fn cells_on(l: &Layout, page: usize) -> Vec<&write_layout::CellAt> {
    l.pages[page].cells(&[Area::Body]).collect()
}

#[test]
fn the_page_knows_where_its_cells_are() {
    let tall: String = (0..4).map(|n| p("", &format!("tall {n}"))).collect();
    let t =
        table("<w:tblLayout w:type=\"fixed\"/>", &[("", vec![tall, p("", "a")]), ("", vec![p("", "b"), p("", "c")])]);
    let d = open(&format!("{}{t}{}", p("", "before"), p("", "end")));
    let l = lay(&d);
    let write_doc::model::Block::Group(g) = &d.snapshot().body().blocks[1] else { panic!("no table") };
    let ids: Vec<_> = write_doc::format::rows_of(g).iter().flat_map(|r| r.1.iter().map(|c| c.id)).collect();
    let cells = cells_on(&l, 0);
    assert_eq!(cells.iter().map(|c| c.id()).collect::<Vec<_>>(), ids);
    assert!(cells.iter().all(|c| c.of.id == g.id));
    // Two columns of 100 points, and rows as high as what is in them with the line above.
    let row = |n: usize, c: usize| cells[n * 2 + c].rect;
    near(row(0, 0).w, 100.0);
    near(row(0, 1).x - row(0, 0).x, 100.0);
    near(row(0, 1).h, 4.0 * 11.5 + 1.0);
    near(row(1, 0).y, row(0, 0).bottom());
    near(row(1, 1).h, 11.5 + 1.0);
}

#[test]
fn a_point_in_a_cell_finds_the_text_of_that_cell() {
    let tall: String = (0..4).map(|n| p("", &format!("tall {n}"))).collect();
    let inner = table("", &[("", vec![p("", "in"), p("", "deep")])]);
    let rows = [("", vec![tall, p("", "a")]), ("", vec![p("", "b"), format!("{inner}{}", p("", "after"))])];
    let l = lay(&open(&format!("{}{}", table("<w:tblLayout w:type=\"fixed\"/>", &rows), p("", "end"))));
    let text = |x: f32, y: f32| {
        let (id, ..) = l.hit(0, x, y, &[Area::Body]).unwrap();
        l.shown(id).unwrap().para.plain()
    };
    let cells = cells_on(&l, 0);
    // "a" is one line in a cell that is four lines high: all of the cell is its place, and not only
    // the part that is closer to it than to the row below.
    let a = cells[1].rect;
    assert_eq!(text(a.x + 50.0, a.bottom() - 1.0), "a");
    // Beside the table, the cell of that row that is nearest.
    assert_eq!(text(a.right() + 60.0, a.bottom() - 1.0), "a");
    assert_eq!(text(a.x - 150.0, a.bottom() - 1.0), "tall 3");
    // In a table inside a cell, the innermost cell counts.
    let deep = cells.iter().find(|c| c.of.id != cells[0].of.id && c.boxed().columns.start == 1).unwrap().rect;
    assert_eq!(text(deep.x + 20.0, deep.y + 2.0), "deep");
    assert_eq!(text(300.0, 700.0), "end");
}

#[test]
fn a_cell_that_goes_on_without_text_leads_to_the_end_of_its_text() {
    let filler: String = (0..56).map(|n| p("", &format!("line {n}"))).collect();
    let long: String = (0..8).map(|n| p("", &format!("cell {n}"))).collect();
    let t = table("", &[("", vec![long, p("", "x") + &p("", "y")])]);
    let l = lay(&open(&format!("{filler}{t}{}", p("", "end"))));
    let c = cells_on(&l, 1)[1].rect;
    let (id, at, _) = l.hit(1, c.x + 40.0, c.y + 5.0, &[Area::Body]).unwrap();
    assert_eq!((l.shown(id).unwrap().para.plain().as_str(), at), ("y", 1));
}

/// So many paragraphs of one line, called `name 0`, `name 1` and so on.
fn some(name: &str, n: usize) -> String {
    (0..n).map(|n| p("", &format!("{name} {n}"))).collect()
}

/// Looks for the lines that [`some`] made: every one is there once, in order, and on the paper between the margins.
/// Tells how many there are on each page.
#[track_caller]
fn whole(l: &Layout, name: &str, n: usize) -> Vec<usize> {
    let of = |l: &Seen| l.text.strip_prefix(name)?.strip_prefix(' ')?.parse::<usize>().ok();
    let found: Vec<_> = lines(l).into_iter().filter_map(|l| Some((of(&l)?, l))).collect();
    assert_eq!(found.iter().map(|(n, _)| *n).collect::<Vec<_>>(), (0..n).collect::<Vec<_>>(), "{name}");
    let mut on = vec![0; l.pages.len()];
    for (_, line) in &found {
        assert!(line.top > 71.9 && line.top + line.height < 770.0, "{name}: {line:?}");
        on[line.page] += 1;
    }
    on
}

const RESTART: &str = "<w:tcPr><w:vMerge w:val=\"restart\"/></w:tcPr>";
const CONTINUE: &str = "<w:tcPr><w:vMerge/></w:tcPr>";

/// A table of two columns in which the first cell covers all rows.
fn merged(first: &str, rows: &[(&str, String)]) -> String {
    let row = |(n, (tr, cell)): (usize, &(&str, String))| {
        let first = if n == 0 { format!("{RESTART}{first}") } else { format!("{CONTINUE}<w:p/>") };
        format!("<w:tr><w:trPr>{tr}</w:trPr><w:tc>{first}</w:tc><w:tc>{cell}</w:tc></w:tr>")
    };
    let rows: String = rows.iter().enumerate().map(row).collect();
    format!("<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>{rows}</w:tbl>")
}

fn with_note(note: &str, body: &str) -> Layout {
    let notes = format!("<w:footnotes><w:footnote w:id=\"2\">{note}</w:footnote></w:footnotes>");
    lay(&open_with(&[("footnotes.xml", "footnotes", notes)], body))
}

const REFERS: &str = "<w:p><w:r><w:t>see</w:t><w:footnoteReference w:id=\"2\"/></w:r></w:p>";

#[test]
fn fn01_a_note_in_a_row_that_fills_the_page_is_not_lost() {
    // Room for 60 lines: the row has 58 of them, and the note does not fit below it.
    let row = table("", &[("", vec![some("cell", 57) + REFERS])]);
    let l = with_note(&some("note", 6), &format!("{row}{}", some("after", 3)));
    whole(&l, "cell", 57);
    whole(&l, "note", 6);
    whole(&l, "after", 3);
}

#[test]
fn fn01_a_note_stands_on_the_page_with_the_piece_of_the_row_that_refers_to_it() {
    let row = table("", &[("", vec![some("first", 4) + REFERS + &some("cell", 30)])]);
    let l = with_note(&some("note", 4), &format!("{}{row}{}", some("before", 40), some("after", 3)));
    assert_eq!(whole(&l, "note", 4)[0], 4);
    whole(&l, "first", 4);
    let on = whole(&l, "cell", 30);
    assert!(on[0] > 2 && on[1] > 2, "{on:?}");
    // The text of the row ends above the note.
    let all = lines(&l);
    let low = all.iter().filter(|l| l.page == 0 && l.area == Area::Body).map(|l| l.top + l.height).fold(0.0, f32::max);
    assert!(low < all.iter().find(|l| l.text == "note 0").unwrap().top);
}

#[test]
fn tl24_a_merged_cell_in_a_table_in_a_cell_stays_whole() {
    let rows = ["a", "b", "c"].map(|n| ("", some(n, 6)));
    let inner = merged(&some("merged", 18), &rows);
    let outer = table("", &[("", vec![format!("{inner}<w:p/>")])]);
    let l = lay(&open(&format!("{}{outer}{}", some("before", 50), some("after", 3))));
    whole(&l, "merged", 18);
    ["a", "b", "c"].iter().for_each(|n| _ = whole(&l, n, 6));
    whole(&l, "after", 3);
}

#[test]
fn tl28_a_merged_cell_goes_on_when_the_last_of_its_rows_is_higher_than_a_page() {
    let high = "<w:trHeight w:val=\"16000\" w:hRule=\"atLeast\"/>";
    let t = merged(&some("merged", 100), &[("", some("a", 1)), ("", some("b", 1)), (high, some("c", 1))]);
    let l = lay(&open(&format!("{t}{}", some("after", 3))));
    whole(&l, "merged", 100);
    ["a", "b", "c"].iter().for_each(|n| _ = whole(&l, n, 1));
    whole(&l, "after", 3);
}

#[test]
fn tl18_a_header_row_that_is_higher_than_a_page_is_split() {
    let t = table("", &[("<w:tblHeader/>", vec![some("head", 80)]), ("", vec![some("cell", 3)])]);
    let l = lay(&open(&format!("{}{t}{}", some("before", 3), some("after", 3))));
    ["before", "cell", "after"].iter().for_each(|n| _ = whole(&l, n, 3));
    whole(&l, "head", 80);
}

#[test]
fn fl21_text_that_an_object_leaves_no_room_for_goes_on_the_next_page() {
    let cover = float("<wp:wrapTopAndBottom/>", 0, 0, 595, 842);
    let l = lay(&open(&format!("<w:p>{cover}<w:r><w:t>first 0</w:t></w:r></w:p>{}", some("after", 3))));
    assert_eq!(whole(&l, "first", 1), [0, 1]);
    assert_eq!(whole(&l, "after", 3), [0, 3]);
    let object = |page: usize| l.pages[page].items.iter().filter(|i| matches!(i.what, What::Art { .. })).count();
    assert_eq!((object(0), object(1)), (1, 0));
}

#[test]
fn fl21_an_object_that_would_push_its_paragraph_out_of_the_column_goes_with_it() {
    let sect = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/><w:cols w:num=\"2\" w:space=\"400\"/></w:sectPr>";
    let object = float("<wp:wrapTopAndBottom/>", 0, -60, 200, 150)
        .replace("<wp:positionV relativeFrom=\"page\">", "<wp:positionV relativeFrom=\"paragraph\">")
        .replace("<wp:positionH relativeFrom=\"page\">", "<wp:positionH relativeFrom=\"column\">");
    let l = lay(&open(&format!(
        "{}<w:p>{object}<w:r><w:t>with 0</w:t></w:r></w:p>{}{sect}",
        some("before", 55),
        some("after", 3)
    )));
    let b = body(&l);
    let left = |name: &str| b.iter().filter(|l| l.text.starts_with(name) && l.left < 250.0).count();
    // All that was above it stays where it was.
    assert_eq!((left("before"), left("with"), left("after")), (55, 0, 0));
    assert_eq!(l.pages.len(), 1);
}

#[test]
fn pg03_a_heading_goes_with_a_paragraph_that_its_object_pushes_away() {
    let object = float("<wp:wrapTopAndBottom/>", 72, 0, 400, 200)
        .replace("<wp:positionV relativeFrom=\"page\">", "<wp:positionV relativeFrom=\"paragraph\">");
    let text = format!("<w:p>{object}<w:r><w:t>with 0</w:t></w:r></w:p>");
    let l = lay(&open(&format!("{}{}{text}", some("before", 50), p("<w:keepNext/>", "head 0"))));
    assert_eq!((whole(&l, "head", 1), whole(&l, "with", 1)), (vec![0, 1], vec![0, 1]));
    assert_eq!(whole(&l, "before", 50), [50, 0]);
}

/// Measured in Word in the document anchor_meadow_health_centre_letter.
#[test]
fn tl16_a_paragraph_in_a_cell_ends_with_the_space_after_it() {
    let on = |after: u32| {
        let cell = |n| p(&format!("<w:spacing w:after=\"{}\"/>", if n == 9 { after } else { 0 }), &format!("cell {n}"));
        let row = table("", &[("", vec![(0..12).map(cell).collect()])]);
        whole(&lay(&open(&format!("{}{row}{}", some("line", 50), some("after", 1)))), "cell", 12)
    };
    // There is room for ten lines and seven points.
    assert_eq!(on(120), [10, 2]);
    assert_eq!(on(160), [9, 3]);
}

#[test]
fn tl14_what_does_not_fit_in_a_row_of_a_fixed_height_is_cut_off() {
    let low = "<w:trHeight w:val=\"300\" w:hRule=\"exact\"/>";
    let l = lay(&open(&format!("{}{}", table("", &[(low, vec![some("cell", 3)])]), some("after", 1))));
    let clips: Vec<_> = l.pages[0]
        .items
        .iter()
        .filter(|i| matches!(&i.what, What::Text { para, .. } if para.para.text.starts_with("cell")))
        .map(|i| i.clip.map(|c| c.bottom()))
        .collect();
    assert_eq!(clips.len(), 3);
    // The first line fits. The others end with the row.
    assert_eq!(clips[0], None);
    near(clips[1].unwrap(), 72.0 + 15.0);
    near(clips[2].unwrap(), 72.0 + 15.0);
}

#[test]
fn hd08_a_table_goes_below_the_lowest_of_the_frames_beside_it() {
    let sect = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT0\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"2880\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let frame = |x: u32, y: u32, name: &str| {
        let place = "w:w=\"2000\" w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"margin\"";
        p(&format!("<w:framePr {place} w:x=\"{x}\" w:y=\"{y}\"/>"), name)
    };
    let tops = |frames: String| {
        let table = table("", &[("", vec![p("", "next")])]);
        let header = format!("<w:hdr>{frames}{table}<w:p/></w:hdr>");
        let l = lay(&open_with(&[("header1.xml", "header", header)], &format!("{}{sect}", p("", "text"))));
        let top = |name: &str| lines(&l).into_iter().find(|l| l.text == name).map(|l| l.top);
        (top("one"), top("two"), top("next").unwrap())
    };
    let (one, two, next) = tops(frame(1, 1, "one") + &frame(4000, 1, "two"));
    near(one.unwrap(), 36.05);
    near(two.unwrap(), 36.05);
    near(next, 36.0 + 11.5 + 1.0);
    // One that begins lower ends lower.
    near(tops(frame(1, 200, "one")).2, 36.0 + 10.0 + 11.5 + 1.0);
}

#[test]
fn notes_do_not_stand_over_the_text_of_other_columns() {
    let sect = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/><w:cols w:num=\"2\" w:space=\"400\"/></w:sectPr>";
    let l = with_note(&some("note", 6), &format!("{}{REFERS}{}{sect}", some("line", 80), some("after", 10)));
    let all = lines(&l);
    let note = all.iter().find(|l| l.text == "note 0").unwrap();
    assert_eq!(note.page, 0);
    let low = all.iter().filter(|l| l.page == 0 && l.area == Area::Body).map(|l| l.top + l.height).fold(0.0, f32::max);
    assert!(low < note.top, "text goes down to {low}, the note begins at {}", note.top);
    whole(&l, "line", 80);
    whole(&l, "after", 10);
}

const PAGE: &str = "<w:fldSimple w:instr=\"PAGE\"><w:r><w:t>9</w:t></w:r></w:fldSimple>";

/// A document where some levels of headings are numbered, each with a format and a text, and every page has
/// its number in the header. List 50 belongs to no heading.
fn chapters(lists: &[(usize, &str, &str)], body: &str) -> Document {
    // Headings 1 and 2 share a list.
    let place = |n: usize| if n == 2 { (1, 1) } else { (n, 0) };
    let level = |l: usize, format: &str, text: &str, style: &str| {
        format!(
            "<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>{style}<w:lvlText w:val=\"{text}\"/></w:lvl>"
        )
    };
    let style = |n: usize| {
        let number = lists.iter().find(|l| l.0 == n).map_or(String::new(), |_| {
            let (id, at) = place(n);
            format!("<w:numPr><w:ilvl w:val=\"{at}\"/><w:numId w:val=\"{id}\"/></w:numPr>")
        });
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"Heading{n}\"><w:name w:val=\"heading {n}\"/><w:pPr>{number}</w:pPr></w:style>"
        )
    };
    let mine = "<w:style w:type=\"paragraph\" w:styleId=\"Mine\"><w:name w:val=\"My Chapter\"/><w:basedOn w:val=\"Heading1\"/></w:style>";
    let of = |id: usize| {
        let own = lists.iter().filter(|l| place(l.0).0 == id);
        let all: String =
            own.map(|(n, f, t)| level(place(*n).1, f, t, &format!("<w:pStyle w:val=\"Heading{n}\"/>"))).collect();
        if id == 50 { level(0, "decimal", "%1)", "") } else { all }
    };
    let ids = || (1..10).chain([50]);
    let kinds: String =
        ids().map(|id| format!("<w:abstractNum w:abstractNumId=\"{id}\">{}</w:abstractNum>", of(id))).collect();
    let uses: String =
        ids().map(|id| format!("<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"{id}\"/></w:num>")).collect();
    let header = format!("<w:hdr><w:p><w:r><w:t xml:space=\"preserve\">header </w:t></w:r>{PAGE}</w:p></w:hdr>");
    let parts = [
        ("styles.xml", "styles", format!("<w:styles>{}{mine}</w:styles>", (1..10).map(style).collect::<String>())),
        ("numbering.xml", "numbering", format!("<w:numbering>{kinds}{uses}</w:numbering>")),
        ("header1.xml", "header", header),
    ];
    open_with(&parts, body)
}

/// The end of a section whose pages count from 1 behind the number of the heading of a level.
fn chaptered(level: usize, more: &str) -> String {
    format!(
        "<w:p><w:pPr><w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT2\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgNumType w:start=\"1\" w:chapStyle=\"{level}\" {more}/></w:sectPr></w:pPr></w:p>"
    )
}

fn heading(level: usize) -> String {
    p(&format!("<w:pStyle w:val=\"Heading{level}\"/>"), "heading")
}

/// Text with the number of its page.
fn told() -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">page </w:t></w:r>{PAGE}</w:p>")
}

/// The letters that stand there, which can be others than the file has.
fn seen(l: &Layout, p: &ParaBox) -> String {
    let all: Vec<char> = (' '..='~').chain(['–', '—']).collect();
    let letter = |c: &write_layout::shape::Cluster| {
        let face = &l.faces[usize::from(p.shaped.looks[usize::from(c.look)].face.0)];
        let glyph = p.shaped.glyphs[c.glyphs.start as usize].id;
        all.iter().find(|c| face.glyph(**c) == Some(glyph)).copied().unwrap_or('?')
    };
    p.shaped.clusters.iter().filter(|c| !c.glyphs.is_empty()).map(letter).collect()
}

/// What the lines with a page number say, by page: the header first, and then the text.
fn told_on(l: &Layout) -> Vec<Vec<String>> {
    let said = |p: &std::sync::Arc<write_layout::Page>| {
        let mut all: Vec<_> = p
            .items
            .iter()
            .filter_map(|i| {
                let What::Text { para, .. } = &i.what else { return None };
                let text = seen(l, para);
                let n = text.strip_prefix("header ").or(text.strip_prefix("page "))?;
                Some((i.area == Area::Body, n.to_string()))
            })
            .collect();
        all.sort_by_key(|a| a.0);
        all.into_iter().map(|a| a.1).collect()
    };
    l.pages.iter().map(said).collect()
}

/// Cases C1 to C15 of Word's own files `word-page-number-formats` and `word-page-number-formats2`.
#[test]
fn hd10_pages_have_the_number_of_their_chapter() {
    let one = (1, "decimal", "Chapter %1");
    let next = |t: String| t.replacen("<w:pPr>", "<w:pPr><w:pageBreakBefore/>", 1);
    let plain = next("<w:p><w:pPr></w:pPr></w:p>".into());
    // The page after the last section is none of these.
    let says = |lists: &[(usize, &str, &str)], body: String| {
        let mut all = told_on(&lay(&chapters(lists, &body)));
        all.pop();
        all
    };
    // C1, C2, C10: the sign between them, and the format of the number of the page alone.
    for (more, all) in [
        ("", "1-1"),
        ("w:chapSep=\"hyphen\"", "1-1"),
        ("w:chapSep=\"period\"", "1.1"),
        ("w:chapSep=\"colon\"", "1:1"),
        ("w:chapSep=\"emDash\"", "1—1"),
        ("w:chapSep=\"enDash\"", "1–1"),
        ("w:fmt=\"lowerRoman\"", "1-i"),
        ("w:fmt=\"upperLetter\"", "1-A"),
    ] {
        assert_eq!(says(&[one], heading(1) + &told() + &chaptered(1, more))[0], [all, all], "{more}");
    }
    // C3 to C6: the number itself, without the words and signs around it, if there is one.
    let two = (2, "decimal", "%1.%2");
    for (level, list, all) in [
        (2, Some(two), "1.1-1"),
        (3, Some((3, "upperRoman", "%1")), "I-1"),
        (4, Some((4, "lowerLetter", "(%1)")), "a-1"),
        (5, None, "1"),
        // C14
        (2, Some((2, "decimal", "Appendix")), "1"),
    ] {
        let lists: Vec<_> = [one].into_iter().chain(list).collect();
        assert_eq!(says(&lists, heading(1) + &heading(level) + &told() + &chaptered(level, ""))[0], [all, all]);
    }
    // C7: a number that the paragraph has by itself does not count, and neither does it end the one before (C13).
    let own = |level| {
        heading(level)
            .replace("/></w:pPr>", "/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"50\"/></w:numPr></w:pPr>")
    };
    assert_eq!(says(&[one], own(6) + &told() + &chaptered(6, ""))[0], ["1", "1"]);
    assert_eq!(says(&[one], heading(1) + &own(1) + &told() + &chaptered(1, ""))[0], ["1-1", "1-1"]);
    // C12: and so does a heading without a number, and (C15) one in a style made from that of the heading.
    let none = heading(1).replace("/></w:pPr>", "/><w:numPr><w:numId w:val=\"0\"/></w:numPr></w:pPr>");
    let mine = p("<w:pStyle w:val=\"Mine\"/>", "mine");
    assert_eq!(
        says(&[one], heading(1) + &told() + &none + &told() + &mine + &told() + &chaptered(1, ""))[0],
        ["1-1"; 4]
    );
    // C8: text above a heading is in the chapter before, and the header is in the one that begins on the page.
    // C11: a chapter goes on in the next section.
    let first = heading(1) + &told() + &chaptered(1, "");
    let middle = told() + &heading(1) + &told() + &plain + &told() + &chaptered(1, "");
    let last = told() + &chaptered(1, "");
    assert_eq!(
        says(&[one], first + &middle + &last),
        [vec!["1-1", "1-1"], vec!["2-1", "1-1", "2-1"], vec!["2-2", "2-2"], vec!["2-1", "2-1"]]
    );
    // C9: before the first one, there is only the number of the page.
    assert_eq!(
        says(&[one], told() + &plain + &heading(1) + &told() + &chaptered(1, "")),
        [vec!["1", "1"], vec!["1-2", "1-2"]]
    );
}

/// HD-11: the same numbers have capitals in lists.
#[test]
fn hd11_page_numbers_in_words_are_small() {
    let says = |format: &str| {
        let numbers = format!("w:fmt=\"{format}\"");
        told_on(&lay(&chapters(&[], &(told() + &chaptered(1, &numbers)))))[0].clone()
    };
    assert_eq!(says("cardinalText"), ["one", "one"]);
    assert_eq!(says("ordinalText"), ["first", "first"]);
    assert_eq!(says("upperRoman"), ["I", "I"]);
}

#[test]
fn one_chapter_less_counts_on_all_pages_after_it() {
    let begins = "<w:pageBreakBefore/>";
    let next = p(&format!("<w:pStyle w:val=\"Heading1\"/>{begins}"), "heading");
    // The last page is in the third chapter, and has nothing but its number.
    let body = heading(1) + &told() + &(next + &told()).repeat(2) + &p(begins, "") + &told() + &chaptered(1, "");
    let mut d = chapters(&[(1, "decimal", "%1.")], &body);
    let mut e = engine();
    let first = told_on(&e.layout(d.snapshot()));
    assert_eq!(first[..4], [["1-1"; 2], ["2-2"; 2], ["3-3"; 2], ["3-4"; 2]]);
    let id = d.snapshot().body().blocks[0].id();
    d.edit(None, |e| e.set_props(id, &Default::default()).map(|()| None)).unwrap();
    let then = told_on(&e.layout(d.snapshot()));
    assert_eq!(then[..4], [["1"; 2], ["1-2"; 2], ["2-3"; 2], ["2-4"; 2]]);
}

fn next(text: String) -> String {
    text.replacen("<w:pPr>", "<w:pPr><w:pageBreakBefore/>", 1)
}

/// A document with headings in one style and a header with these fields.
fn running(codes: &[&str], body: &str) -> Document {
    let field = |c: &&str| {
        let code = c.replace('"', "&quot;");
        format!("<w:fldSimple w:instr=\" {code} \"><w:r><w:t>old</w:t></w:r></w:fldSimple>")
    };
    let fields: Vec<String> = codes.iter().map(field).collect();
    let header = format!(
        "<w:hdr><w:p><w:r><w:t xml:space=\"preserve\">header </w:t></w:r>{}</w:p></w:hdr>",
        fields.join("<w:r><w:t>;</w:t></w:r>")
    );
    let styles = "<w:styles><w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/></w:style></w:styles>";
    let sect = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdT1\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr>";
    open_with(&[("styles.xml", "styles", styles.into()), ("header1.xml", "header", header)], &format!("{body}{sect}"))
}

fn titled(text: &str) -> String {
    p("<w:pStyle w:val=\"Heading1\"/>", text)
}

#[test]
fn a_header_tells_the_chapter_of_its_page() {
    let body = p("", "before")
        + &next(titled("One"))
        + &titled("Two")
        + &next(p("<w:keepNext/>", "more"))
        + &p("", "text")
        + &titled("Three");
    let mut d = running(&["STYLEREF 1", "STYLEREF \"Heading 1\" \\l", "STYLEREF Gone"], &body);
    let headers = |l: &Layout| told_on(l).into_iter().map(|p| p[0].clone()).collect::<Vec<_>>();
    let mut e = engine();
    // A page without one goes on with the last one before it, or else tells the next.
    assert_eq!(headers(&e.layout(d.snapshot())), ["One;One;old", "One;Two;old", "Three;Three;old"]);
    let third = d.snapshot().body().paras()[5].id;
    d.edit(None, |e| e.replace_text(write_doc::Pos { para: third, at: 0 }, 5, "", None).map(|_| None)).unwrap();
    assert_eq!(headers(&e.layout(d.snapshot())), ["One;One;old", "One;Two;old", "Two;Two;old"]);
    let second = d.snapshot().body().paras()[2].id;
    d.edit(None, |e| e.insert_text(write_doc::Pos { para: second, at: 3 }, "nd", None).map(|_| None)).unwrap();
    assert_eq!(headers(&e.layout(d.snapshot())), ["One;One;old", "One;Twond;old", "Twond;Twond;old"]);
}

#[test]
fn fields_about_pages_need_no_result() {
    let say = |code: &str| {
        format!("<w:p><w:r><w:t xml:space=\"preserve\">page </w:t></w:r><w:fldSimple w:instr=\"{code}\"/></w:p>")
    };
    let sect = "<w:p><w:pPr><w:sectPr/></w:pPr></w:p>";
    let l = lay(&open(&(say("PAGE") + sect + &say("SECTION \\* roman") + &say("NUMPAGES"))));
    assert_eq!(told_on(&l), [vec!["1".to_string()], vec!["ii".into(), "2".into()]]);
}
