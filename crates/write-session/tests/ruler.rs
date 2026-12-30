//! What the rulers show, and what comes of pulling at it.
mod util;
use util::*;
use write_doc::format::{Tab, TabAlign};
use write_session::{Grip, Scope, Session, Side};

fn at(s: &Session, grip: Grip) -> f32 {
    (s.ruler().unwrap().at(grip) * 100.0).round() / 100.0
}

fn para(ppr: &str, text: &str) -> String {
    format!("<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// The formatting of a paragraph in the saved file.
fn ppr(s: &Session, n: usize) -> String {
    let all = saved(s);
    let p = all.split("<p>").nth(n + 1).unwrap();
    p.split_once("<pPr>").map_or("", |(_, p)| p.split_once("</pPr>").unwrap().0).to_string()
}

#[test]
fn indents_are_where_the_text_begins_and_ends() {
    let mut s = open(&(para("<w:ind w:left=\"720\" w:right=\"1440\" w:hanging=\"360\"/>", "One") + &p("Two")));
    let all = |s: &Session| [Grip::First, Grip::Hanging, Grip::Right].map(|g| at(s, g));
    // The margins are an inch, and the paper is A4.
    assert_eq!(all(&s), [90.0, 108.0, 451.3]);
    let r = s.ruler().unwrap();
    assert_eq!((r.page, r.paper), (0, (595.3, 841.9)));
    assert_eq!(
        [Side::Left, Side::Right, Side::Top, Side::Bottom].map(|m| at(&s, Grip::Margin(m))),
        [72.0, 523.3, 72.0, 769.9]
    );
    select(&mut s, (1, 0), (1, 0));
    assert_eq!(all(&s), [72.0, 72.0, 523.3]);
}

#[test]
fn indents_are_pulled() {
    let start = para("<w:ind w:left=\"720\" w:hanging=\"360\"/>", "One");
    let mut s = open(&start);
    // The first line alone.
    s.move_grip(Grip::First, 144.0).unwrap();
    assert_eq!(ppr(&s, 0), "<ind left=\"720\" firstLine=\"720\"/>");
    s.undo().unwrap();
    // The other lines, while the first one stays.
    s.move_grip(Grip::Hanging, 144.0).unwrap();
    assert_eq!(ppr(&s, 0), "<ind left=\"1440\" hanging=\"1080\"/>");
    s.undo().unwrap();
    // All of them.
    s.move_grip(Grip::Left, 144.0).unwrap();
    assert_eq!(ppr(&s, 0), "<ind hanging=\"360\" left=\"1440\"/>");
    s.undo().unwrap();
    s.move_grip(Grip::Right, 487.3).unwrap();
    assert_eq!(ppr(&s, 0), "<ind left=\"720\" hanging=\"360\" right=\"720\"/>");
    // Some room for text is always left, and nothing leaves the paper.
    s.move_grip(Grip::Right, 10.0).unwrap();
    assert!(at(&s, Grip::Right) >= at(&s, Grip::Hanging) + 18.0);
    s.move_grip(Grip::Left, -500.0).unwrap();
    assert!(at(&s, Grip::First) >= 0.0);
}

#[test]
fn text_that_runs_to_the_left_begins_on_the_right() {
    let mut s = open(&para("<w:bidi/><w:ind w:left=\"720\" w:firstLine=\"360\"/>", "אב"));
    assert_eq!([Grip::First, Grip::Hanging, Grip::Right].map(|g| at(&s, g)), [469.3, 487.3, 72.0]);
    s.move_grip(Grip::Left, 451.3).unwrap();
    assert_eq!(ppr(&s, 0), "<bidi/><ind firstLine=\"360\" left=\"1440\"/>");
    s.set_stop(None, Some(Tab { at: 100.0, align: TabAlign::Right, leader: None })).unwrap();
    assert_eq!(at(&s, Grip::Stop(0)), 423.3);
}

#[test]
fn columns_and_cells_have_their_own_beginning() {
    let cell = |t: &str| format!("<w:tc><w:tcPr><w:tcW w:w=\"2880\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>", p(t));
    let table = format!(
        "<w:tbl><w:tblPr><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"2880\"/><w:gridCol w:w=\"2880\"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>",
        cell("a"),
        cell("b")
    );
    let end = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/><w:cols w:num=\"2\" w:space=\"720\"/></w:sectPr>";
    let broken = "<w:r><w:br w:type=\"column\"/></w:r>";
    let mut s = open(&format!("{table}<w:p>{broken}</w:p>{}", para(end, "second")));
    let inner = |s: &Session| [at(s, Grip::Left), at(s, Grip::Right)];
    select(&mut s, (1, 0), (1, 0));
    // The second cell, less the space between its edge and the text.
    assert_eq!(inner(&s), [72.0 + 144.0 + 5.4, 72.0 + 288.0 - 5.4]);
    select(&mut s, (3, 0), (3, 0));
    assert_eq!(inner(&s), [315.65, 523.3]);
    // The margins stay those of the page.
    assert_eq!(at(&s, Grip::Margin(Side::Left)), 72.0);
}

#[test]
fn margins_are_pulled() {
    let mut s = open(&p("One"));
    s.move_grip(Grip::Margin(Side::Left), 90.0).unwrap();
    s.move_grip(Grip::Margin(Side::Right), 505.3).unwrap();
    s.move_grip(Grip::Margin(Side::Top), 100.0).unwrap();
    s.move_grip(Grip::Margin(Side::Bottom), 741.9).unwrap();
    let m = s.section().margins;
    assert_eq!([m.left, m.right, m.top, m.bottom], [90.0, 90.0, 100.0, 100.0]);
    s.undo().unwrap();
    assert_eq!(s.section().margins.bottom, 72.0, "each is a step of its own");
    // They never meet.
    s.move_grip(Grip::Margin(Side::Left), 600.0).unwrap();
    assert!(at(&s, Grip::Margin(Side::Right)) - at(&s, Grip::Margin(Side::Left)) >= 36.0);
}

#[test]
fn a_top_margin_that_headers_never_move_stays_one() {
    let page = "<w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"-1440\" w:right=\"1440\" w:bottom=\"-1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>";
    let mut s = open(&(para(&format!("<w:sectPr>{page}</w:sectPr>"), "One") + &p("Two")));
    s.move_grip(Grip::Margin(Side::Left), 90.0).unwrap();
    s.move_grip(Grip::Margin(Side::Top), 100.0).unwrap();
    let xml = saved(&s);
    assert!(
        xml.contains("top=\"-2000\"") && xml.contains("bottom=\"-1440\"") && xml.contains("left=\"1800\""),
        "{xml}"
    );
}

#[test]
fn a_top_margin_is_pulled_with_the_gutter_above_it() {
    let mut s = open(&p("One"));
    s.change_pages(Scope::Document, &[write_doc::PageChange::GutterAtTop(true), write_doc::PageChange::Gutter(18.0)])
        .unwrap();
    assert_eq!(at(&s, Grip::Margin(Side::Top)), 90.0);
    s.move_grip(Grip::Margin(Side::Top), 118.0).unwrap();
    assert_eq!((s.section().margins.top, s.section().gutter), (100.0, 18.0));
    assert_eq!(at(&s, Grip::Margin(Side::Top)), 118.0);
}

#[test]
fn a_right_margin_is_pulled_with_the_gutter_beside_it() {
    use write_doc::PageChange::{FromRight, Gutter, Mirrored};
    let mut s = open(&format!("{}<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>{}", p("One"), p("Two")));
    s.change_pages(Scope::Document, &[FromRight(true), Gutter(18.0)]).unwrap();
    let sides = |s: &Session| [Side::Left, Side::Right].map(|m| at(s, Grip::Margin(m)));
    let told = |s: &Session| (s.section().margins.left, s.section().margins.right, s.section().gutter);
    assert_eq!(sides(&s), [72.0, 505.3]);
    s.move_grip(Grip::Margin(Side::Right), 487.3).unwrap();
    s.move_grip(Grip::Margin(Side::Left), 54.0).unwrap();
    assert_eq!((sides(&s), told(&s)), ([54.0, 487.3], (54.0, 90.0, 18.0)));
    // A book that opens on the other side has its first page on the left.
    s.change_pages(Scope::Document, &[Mirrored(true)]).unwrap();
    assert_eq!(sides(&s), [54.0, 487.3]);
    select(&mut s, (2, 0), (2, 0));
    assert_eq!((s.ruler().unwrap().page, sides(&s)), (1, [108.0, 541.3]));
    s.move_grip(Grip::Margin(Side::Left), 90.0).unwrap();
    s.move_grip(Grip::Margin(Side::Right), 523.3).unwrap();
    assert_eq!((sides(&s), told(&s)), ([90.0, 523.3], (72.0, 72.0, 18.0)));
}

#[test]
fn margins_of_a_page_on_the_left_are_mirrored() {
    let mut s = open(&format!("{}<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>{}", p("One"), p("Two")));
    s.change_pages(Scope::Document, &[write_doc::PageChange::Mirrored(true), write_doc::PageChange::Gutter(18.0)])
        .unwrap();
    s.move_grip(Grip::Margin(Side::Left), 108.0).unwrap();
    assert_eq!((s.section().margins.left, s.section().gutter), (90.0, 18.0));
    let sides = |s: &Session| [Side::Left, Side::Right].map(|m| at(s, Grip::Margin(m)));
    assert_eq!(sides(&s), [108.0, 523.3]);
    // On the second page the inner margin and the gutter are on the right.
    select(&mut s, (2, 0), (2, 0));
    assert_eq!((s.ruler().unwrap().page, sides(&s)), (1, [72.0, 487.3]));
    s.move_grip(Grip::Margin(Side::Left), 54.0).unwrap();
    s.move_grip(Grip::Margin(Side::Right), 505.3).unwrap();
    let m = s.section().margins;
    assert_eq!([m.left, m.right], [72.0, 54.0]);
}

#[test]
fn tab_stops_come_move_and_go() {
    let stop = |at: f32, align| Tab { at, align, leader: None };
    let other = "<w:tabs><w:tab w:val=\"left\" w:pos=\"1440\"/><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"5760\"/></w:tabs>";
    let mut s = open(&(p("One") + &para(other, "Two")));
    select(&mut s, (0, 0), (1, 2));
    s.set_stop(None, Some(stop(144.0, TabAlign::Center))).unwrap();
    assert_eq!(ppr(&s, 0), "<tabs><tab val=\"center\" pos=\"2880\"/></tabs>");
    assert_eq!(
        ppr(&s, 1),
        "<tabs><tab val=\"left\" pos=\"1440\"/><tab val=\"center\" pos=\"2880\"/><tab val=\"right\" leader=\"dot\" pos=\"5760\"/></tabs>",
        "each paragraph keeps the stops that only it has"
    );
    // The place on the page, and what is there.
    assert_eq!(at(&s, Grip::Stop(0)), 144.0);
    s.move_grip(Grip::Stop(0), 162.0).unwrap();
    assert_eq!(ppr(&s, 0), "<tabs><tab val=\"center\" pos=\"2880\"/></tabs>", "only the second one has this");
    select(&mut s, (1, 0), (1, 0));
    assert_eq!(at(&s, Grip::Stop(0)), 162.0);
    s.move_grip(Grip::Stop(2), 450.0).unwrap();
    assert!(ppr(&s, 1).ends_with("<tab val=\"right\" leader=\"dot\" pos=\"7560\"/></tabs>"), "{}", ppr(&s, 1));
    // One that is pulled onto another takes its place.
    s.move_grip(Grip::Stop(1), 162.0).unwrap();
    assert!(ppr(&s, 1).starts_with("<tabs><tab val=\"center\" pos=\"1800\"/><tab val=\"right\""), "{}", ppr(&s, 1));
    let first = s.ruler().unwrap().stops[0];
    s.set_stop(Some(first.at), None).unwrap();
    s.set_stop(Some(378.0), None).unwrap();
    assert_eq!(ppr(&s, 1), "");
}

const PAGE: &str = "<w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>";

fn columns(cols: &str) -> Session {
    open(&(para(&format!("<w:sectPr>{PAGE}{cols}</w:sectPr>"), "One") + &p("Two")))
}

fn gaps(s: &Session) -> Vec<(f32, f32)> {
    s.ruler().unwrap().gaps.iter().map(|g| (g.0.round(), g.1.round())).collect()
}

/// The columns in the saved file.
fn cols(s: &Session) -> String {
    let xml = saved(s);
    xml[xml.find("<cols").unwrap()..].split("</sectPr>").next().unwrap().to_string()
}

#[test]
fn columns_of_one_width_stay_so_when_one_is_pulled() {
    let mut s = columns("<w:cols w:num=\"2\" w:space=\"720\" w:sep=\"1\"/>");
    assert_eq!(gaps(&s), [(280.0, 316.0)]);
    s.move_grip(Grip::Gap(0, true), 315.65 + 18.0).unwrap();
    assert_eq!(gaps(&s), [(262.0, 334.0)]);
    assert_eq!(cols(&s), "<cols num=\"2\" space=\"1440\" sep=\"1\"/>");
    s.move_grip(Grip::Gap(0, false), 279.65).unwrap();
    assert_eq!(gaps(&s), [(280.0, 316.0)]);
    // Neither below nothing, nor until no room is left for text.
    s.move_grip(Grip::Gap(0, false), 500.0).unwrap();
    assert_eq!(gaps(&s), [(298.0, 298.0)]);
    s.move_grip(Grip::Gap(0, true), 5000.0).unwrap();
    assert_eq!(gaps(&s), [(108.0, 487.0)]);

    // What is pulled follows the mouse with more columns as well.
    for (grip, to) in [
        (Grip::Gap(0, false), 190.0),
        (Grip::Gap(0, true), 240.0),
        (Grip::Gap(1, false), 350.0),
        (Grip::Gap(1, true), 400.0),
    ] {
        let mut s = columns("<w:cols w:num=\"3\" w:space=\"720\"/>");
        assert_eq!(gaps(&s), [(198.0, 234.0), (361.0, 397.0)]);
        s.move_grip(grip, to).unwrap();
        assert!((at(&s, grip) - to).abs() < 0.2, "{grip:?}: {} and not {to}", at(&s, grip));
        let wide: Vec<_> = s.section().columns.iter().map(|c| c.0).collect();
        assert!(wide.iter().all(|w| (w - wide[0]).abs() < 0.1), "{grip:?}: {wide:?}");
    }
}

#[test]
fn columns_that_only_happen_to_be_as_wide_keep_widths_of_their_own() {
    let own =
        "<w:cols w:num=\"2\" w:equalWidth=\"0\"><w:col w:w=\"4153\" w:space=\"720\"/><w:col w:w=\"4153\"/></w:cols>";
    let mut s = columns(own);
    assert_eq!(gaps(&s), [(280.0, 316.0)]);
    s.move_grip(Grip::Gap(0, true), 336.0).unwrap();
    assert_eq!(gaps(&s), [(280.0, 336.0)]);
}

#[test]
fn columns_with_widths_of_their_own_are_pulled_one_by_one() {
    let own = "<w:cols w:num=\"3\" w:equalWidth=\"0\"><w:col w:w=\"2000\" w:space=\"400\"/><w:col w:w=\"3000\" w:space=\"600\"/><w:col w:w=\"3026\"/></w:cols>";
    let mut s = columns(own);
    assert_eq!(gaps(&s), [(172.0, 192.0), (342.0, 372.0)]);
    s.move_grip(Grip::Gap(0, true), 202.0).unwrap();
    assert_eq!(gaps(&s), [(172.0, 202.0), (342.0, 372.0)]);
    s.move_grip(Grip::Gap(1, false), 330.0).unwrap();
    assert_eq!(gaps(&s), [(172.0, 202.0), (330.0, 372.0)]);
    // A column keeps some room, and the ones beside it stay as they are.
    s.move_grip(Grip::Gap(1, false), 100.0).unwrap();
    assert_eq!(gaps(&s), [(172.0, 202.0), (238.0, 372.0)]);
    s.undo().unwrap();

    // One that has gone in the meantime, by undo or because the caret went on, is let go.
    let before = saved(&s);
    let r = s.ruler().unwrap();
    for end in [false, true] {
        assert_eq!(r.allowed(Grip::Gap(7, end), 300.0), 300.0);
        s.move_grip(Grip::Gap(7, end), 300.0).unwrap();
    }
    assert_eq!(saved(&s), before);

    // Where text goes from right to left, the first column is on the right.
    let mut s = columns(&own.replace("</w:cols>", "</w:cols><w:bidi/>"));
    assert_eq!(gaps(&s), [(223.0, 253.0), (403.0, 423.0)]);
    s.move_grip(Grip::Gap(1, false), 393.3).unwrap();
    assert_eq!(gaps(&s), [(223.0, 253.0), (393.0, 423.0)]);
    assert!(cols(&s).contains("<col w=\"2000\" space=\"600\"/>"), "{}", cols(&s));
}
