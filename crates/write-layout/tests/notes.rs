//! Rules from docs/riset/03-aturan-tata-letak-word.md about footnotes and endnotes.
//!
//! A page has room for 60 lines. The line above notes is as high as one of them.
mod util;

use util::*;
use write_layout::{Area, Layout, What};

type Part = (&'static str, &'static str, String);

fn notes(kind: &'static str, all: &[(i32, String)]) -> Part {
    let one = |(id, text): &(i32, String)| format!("<w:{kind} w:id=\"{id}\">{text}</w:{kind}>");
    let list: String = all.iter().map(one).collect();
    let (file, part) = if kind == "footnote" { ("footnotes.xml", "footnotes") } else { ("endnotes.xml", "endnotes") };
    (file, part, format!("<w:{kind}s>{list}</w:{kind}s>"))
}

fn settings(xml: &str) -> Part {
    let mode = "<w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat>";
    ("settings.xml", "settings", format!("<w:settings>{xml}{mode}</w:settings>"))
}

fn refers(kind: &str, id: i32) -> String {
    format!("<w:p><w:r><w:t>see</w:t><w:{kind}Reference w:id=\"{id}\"/></w:r></w:p>")
}

fn foot(id: i32) -> String {
    refers("footnote", id)
}

fn end(id: i32) -> String {
    refers("endnote", id)
}

/// The end of a section with so many columns. `notes` is what it says about them, and `more` what comes after the margins.
fn ends(kind: &str, notes: &str, columns: usize, more: &str) -> String {
    format!(
        "<w:sectPr>{notes}<w:type w:val=\"{kind}\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" \
         w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>{more}<w:cols w:num=\"{columns}\" w:space=\"720\"/></w:sectPr>"
    )
}

/// One that others follow.
fn section(kind: &str, notes: &str, columns: usize) -> String {
    format!("<w:p><w:pPr>{}</w:pPr></w:p>", ends(kind, notes, columns, ""))
}

fn find(l: &Layout, text: &str) -> Seen {
    lines(l).into_iter().find(|l| l.text == text).unwrap_or_else(|| panic!("{text} is not there"))
}

/// How many of the lines `name 0`, `name 1` and so on are at each place: the page, and the left edge.
fn places(l: &Layout, name: &str) -> Vec<(usize, i32, usize)> {
    let mut out: Vec<(usize, i32, usize)> = Vec::new();
    for line in lines(l).iter().filter(|l| l.text.strip_prefix(name).is_some_and(|t| t.starts_with(' '))) {
        let at = (line.page, line.left.round() as i32);
        match out.last_mut() {
            Some(o) if (o.0, o.1) == at => o.2 += 1,
            _ => out.push((at.0, at.1, 1)),
        }
    }
    out
}

/// Left edges of the two columns of these sections.
const LEFT: i32 = 72;
const RIGHT: i32 = 316;

#[test]
fn fn02_a_note_takes_what_the_text_down_to_its_line_leaves() {
    let l = with_note(&some("note", 30), &(some("before", 40) + REFERS + &some("after", 60)));
    // 41 lines and the line above notes leave 18.
    assert_eq!(whole(&l, "note", 30), [18, 12, 0]);
    assert_eq!(whole(&l, "after", 60), [0, 47, 13]);
}

#[test]
fn fn02_the_rest_of_a_note_can_fill_pages() {
    let l = with_note(&some("note", 150), &(REFERS.to_string() + &some("after", 40)));
    assert_eq!(whole(&l, "note", 150), [58, 59, 33, 0]);
    assert_eq!(whole(&l, "after", 40), [0, 0, 26, 14]);
}

#[test]
fn fn02_no_part_of_a_note_is_a_single_line() {
    let long = LONG.repeat(5);
    let text = lines(&with_note(&p("", &long), REFERS)).iter().filter(|l| l.area == Area::Note).count();
    // There is room for all lines of the note but the last one.
    let l = with_note(&p("", &long), &(some("before", 60 - text) + REFERS + &some("after", 10)));
    let on = |page| lines(&l).iter().filter(|l| l.area == Area::Note && l.page == page).count();
    assert_eq!((on(0), on(1)), (text - 2, 2));
}

#[test]
fn fn03_a_line_goes_on_with_its_note_when_that_can_not_begin_beside_it() {
    let l = with_note(&some("note", 5), &(some("before", 59) + REFERS + &some("after", 5)));
    assert_eq!(whole(&l, "before", 59), [59, 0]);
    assert_eq!(whole(&l, "note", 5), [0, 5]);
}

#[test]
fn fn03_after_a_note_that_is_cut_only_lines_that_may_not_be_alone_follow() {
    // The note is in the first line of a paragraph, whose second line has to stay with it.
    let para =
        format!("<w:p><w:r><w:t>see</w:t><w:footnoteReference w:id=\"2\"/><w:t> {}</w:t></w:r></w:p>", LONG.repeat(2));
    let l = with_note(&some("note", 40), &(some("before", 30) + &para));
    assert_eq!(whole(&l, "note", 40), [27, 13]);
    let of = |page| body(&l).iter().filter(|l| l.page == page && !l.text.starts_with("before")).count();
    assert_eq!(of(0), 2);
    assert!(of(1) >= 2);
}

#[test]
fn fn04_separators_count_only_when_the_settings_name_them() {
    let own =
        [(-1, p("", "own separator")), (0, p("", "own continuation")), (1, p("", "own notice")), (2, some("note", 70))];
    let typed = |xml: &str| {
        ["separator", "continuationSeparator", "continuationNotice"]
            .iter()
            .zip(["-1", "0", "1"])
            .fold(xml.to_string(), |xml, (kind, id)| {
                xml.replace(&format!("w:id=\"{id}\""), &format!("w:type=\"{kind}\" w:id=\"{id}\""))
            })
    };
    let (file, kind, xml) = notes("footnote", &own);
    let part = (file, kind, typed(&xml));
    let text = REFERS.to_string() + &some("after", 5);
    let there = |l: &Layout, t: &str| lines(l).iter().filter(|l| l.text == t).map(|l| l.page).collect::<Vec<_>>();

    let l = lay(&open_with(&[part.clone(), settings("")], &text));
    assert!(there(&l, "own separator").is_empty() && there(&l, "own continuation").is_empty());
    assert_eq!(whole(&l, "note", 70), [58, 12]);

    let names =
        "<w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/><w:footnote w:id=\"1\"/></w:footnotePr>";
    let l = lay(&open_with(&[part, settings(names)], &text));
    assert_eq!((there(&l, "own separator"), there(&l, "own continuation")), (vec![0], vec![1]));
    // The notice stands below a note that goes on.
    assert_eq!(there(&l, "own notice"), [0]);
    assert_eq!(whole(&l, "note", 70), [57, 13]);
    near(find(&l, "own notice").top + 11.5, 769.9);
}

#[test]
fn fn05_a_note_that_stays_whole_moves_its_line_to_a_new_page() {
    let kept = |n: usize| (0..n).map(|n| format!("note {n}")).collect::<Vec<_>>().join("</w:t><w:br/><w:t>");
    let note = |n: usize| p("<w:keepLines/>", &kept(n));
    let l = with_note(&note(30), &(some("before", 45) + REFERS + &some("after", 5)));
    assert_eq!(whole(&l, "note", 30), [0, 30]);
    assert_eq!(whole(&l, "after", 5), [0, 5]);

    // One that is higher than a page begins on the next one, and the page with its line is filled with text.
    let l = with_note(&note(80), &(some("before", 45) + REFERS + &some("after", 70)));
    assert_eq!(whole(&l, "before", 45), [45, 0, 0, 0]);
    assert_eq!(whole(&l, "note", 80), [0, 0, 59, 21]);
    assert_eq!(whole(&l, "after", 70), [0, 59, 0, 11]);
}

#[test]
fn fn05_notes_after_one_that_waits_for_the_next_page_wait_too() {
    let kept = (0..80).map(|n| format!("first {n}")).collect::<Vec<_>>().join("</w:t><w:br/><w:t>");
    let part = notes("footnote", &[(2, p("<w:keepLines/>", &kept)), (3, some("second", 3))]);
    let l = lay(&open_with(&[part], &(foot(2) + &some("between", 5) + &foot(3) + &some("after", 5))));
    assert_eq!(whole(&l, "between", 5), [5, 0, 0]);
    assert_eq!(whole(&l, "after", 5), [5, 0, 0]);
    assert_eq!(whole(&l, "first", 80), [0, 59, 21]);
    assert_eq!(whole(&l, "second", 3), [0, 0, 3]);
}

#[test]
fn fn06_notes_are_in_the_columns_of_the_section_and_about_as_long() {
    let text = |more: &str| some("line", 20) + REFERS + &some("after", 90) + &ends("nextPage", "", 2, more);
    let l = with_note(&some("note", 20), &text(""));
    assert_eq!(places(&l, "note"), [(0, LEFT, 10), (0, RIGHT, 10)]);
    near(find(&l, "note 0").top, find(&l, "note 10").top);
    // Both columns of text are shorter for them.
    assert_eq!(places(&l, "after")[..2], [(0, LEFT, 28), (0, RIGHT, 49)]);

    // The section can say otherwise.
    let one = "<w15:footnoteColumns xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\" w:val=\"1\"/>";
    let l = with_note(&some("note", 20), &text(one));
    assert_eq!(places(&l, "note"), [(0, LEFT, 20)]);
}

#[test]
fn fn06_a_note_of_a_later_column_makes_room_in_those_before_it() {
    let l =
        with_note(&some("note", 20), &(some("line", 70) + REFERS + &some("after", 10) + &ends("nextPage", "", 2, "")));
    // 91 lines of text and 10 of the notes, in two columns with room for 59.
    assert_eq!(places(&l, "line"), [(0, LEFT, 49), (0, RIGHT, 21)]);
    assert_eq!(places(&l, "note"), [(0, LEFT, 10), (0, RIGHT, 10)]);
    assert_eq!(places(&l, "after"), [(0, RIGHT, 10)]);
}

#[test]
fn fn06_text_goes_on_beside_the_line_whose_note_takes_the_rest_of_the_page() {
    let l = with_note(&some("note", 140), &(REFERS.to_string() + &some("after", 1) + &ends("nextPage", "", 2, "")));
    assert_eq!(places(&l, "after"), [(0, RIGHT, 1)]);
}

#[test]
fn fn07_the_rest_of_notes_comes_before_a_new_section_and_on_its_pages() {
    for kind in ["nextPage", "continuous"] {
        let footer = "<w:footerReference w:type=\"default\" r:id=\"rIdT1\"/>";
        let part = ("footer1.xml", "footer", format!("<w:ftr><w:p><w:r><w:t>next </w:t></w:r>{PAGE}</w:p></w:ftr>"));
        let number = "<w:pgNumType w:start=\"5\"/>";
        let next = ends(kind, footer, 1, number);
        let note = notes("footnote", &[(2, some("note", 100))]);
        let d = open_with(&[note, part], &(foot(2) + &section("nextPage", "", 1) + &some("after", 5) + &next));
        let l = lay(&d);
        assert_eq!(whole(&l, "note", 100), [58, 42, 0], "{kind}");
        assert_eq!(whole(&l, "after", 5), [0, 0, 5], "{kind}");
        assert_eq!(l.pages.iter().map(|p| p.number).collect::<Vec<_>>(), [1, 5, 5], "{kind}");
        let feet = |page| lines(&l).iter().filter(|l| l.page == page && l.text.starts_with("next")).count();
        assert_eq!([feet(0), feet(1), feet(2)], [0, 1, 1], "{kind}");
    }
}

#[test]
fn fn07_a_paragraph_on_a_new_page_comes_after_the_rest_of_notes() {
    let l = with_note(&some("note", 70), &(REFERS.to_string() + &p("<w:pageBreakBefore/>", "after 0")));
    assert_eq!((whole(&l, "note", 70), whole(&l, "after", 1)), (vec![58, 12, 0], vec![0, 0, 1]));
    // A break in the text has done its work when the page ends because of the note.
    let next = "<w:p><w:r><w:br w:type=\"page\"/><w:t>after 0</w:t></w:r></w:p>";
    let l = with_note(&some("note", 70), &(REFERS.to_string() + next));
    assert_eq!((whole(&l, "note", 70), whole(&l, "after", 1)), (vec![58, 12], vec![0, 1]));
}

#[test]
fn fn07_a_note_that_has_a_page_for_itself_is_in_one_column_unless_it_began_in_more() {
    let two = |note: &str| {
        let text = REFERS.to_string() + &section("nextPage", "", 2) + &some("after", 3) + &ends("nextPage", "", 1, "");
        places(&with_note(note, &text), "note")
    };
    assert_eq!(two(&some("note", 140)), [(0, LEFT, 58), (0, RIGHT, 58), (1, LEFT, 12), (1, RIGHT, 12)]);
    let kept = (0..70).map(|n| format!("note {n}")).collect::<Vec<_>>().join("</w:t><w:br/><w:t>");
    assert_eq!(two(&p("<w:keepLines/>", &kept)), [(1, LEFT, 59), (2, LEFT, 11)]);
}

#[test]
fn fn08_a_continuous_section_stays_on_the_page_when_all_notes_are_there() {
    let text = REFERS.to_string() + &section("nextPage", "", 1) + &some("after", 5) + &ends("continuous", "", 1, "");
    let l = with_note(&some("note", 5), &text);
    assert_eq!((whole(&l, "note", 5), whole(&l, "after", 5)), (vec![5], vec![5]));
}

#[test]
fn fn09_notes_can_stand_right_below_the_text() {
    let below = "<w:footnotePr><w:pos w:val=\"beneathText\"/></w:footnotePr>";
    let l = with_note(&some("note", 5), &(REFERS.to_string() + &some("after", 5) + &ends("nextPage", below, 1, "")));
    near(find(&l, "note 0").top, find(&l, "after 4").top + 2.0 * 11.5);
    // What the settings say about it does not count.
    let part = notes("footnote", &[(2, some("note", 5))]);
    let l = lay(&open_with(&[part, settings(below)], &(foot(2) + &some("after", 5))));
    near(find(&l, "note 4").top + 11.5, 769.9);
}

#[test]
fn fn11_numbers_that_begin_again_on_every_page() {
    let marked = |id: i32| (id, "<w:p><w:r><w:footnoteRef/><w:t>x</w:t></w:r></w:p>".to_string());
    let part = notes("footnote", &[marked(2), marked(3), marked(4)]);
    let each = "<w:footnotePr><w:numRestart w:val=\"eachPage\"/></w:footnotePr>";
    let text = |rule: &str| {
        foot(2) + &foot(3) + &some("line", 55) + &some("more", 5) + &foot(4) + &ends("nextPage", rule, 1, "")
    };
    let glyphs = |l: &Layout| -> Vec<Vec<u32>> {
        let notes = l.pages.iter().flat_map(|p| &p.items).filter(|i| i.area == Area::Note);
        let text = notes.filter_map(|i| if let What::Text { para, .. } = &i.what { Some(para) } else { None });
        text.map(|p| p.shaped.glyphs.iter().map(|g| g.id).collect()).collect()
    };
    let l = lay(&open_with(std::slice::from_ref(&part), &text(each)));
    let on = glyphs(&l);
    assert_eq!(on.len(), 3);
    assert!(on[0] != on[1] && on[0] == on[2], "{on:?}");
    let on = glyphs(&lay(&open_with(&[part], &text(""))));
    assert!(on[0] != on[2] && on[1] != on[2], "{on:?}");
}

#[test]
fn fn13_the_notes_of_a_merged_cell_are_where_it_ends() {
    let long = some("merged", 28) + REFERS + &some("rest", 10);
    let rows = [("", some("a", 1)), ("", some("b", 1)), ("", some("c", 1))];
    let l = with_note(&some("note", 3), &(some("before", 20) + &merged(&long, &rows) + &some("after", 3)));
    assert_eq!(whole(&l, "merged", 28), [28, 0]);
    assert_eq!(whole(&l, "note", 3)[0], 3);
    whole(&l, "rest", 10);
    // Without room for the note on the first page, the line that refers to it goes on.
    let l = with_note(&some("note", 3), &(some("before", 30) + &merged(&long, &rows) + &some("after", 3)));
    assert_eq!(whole(&l, "note", 3), [0, 3]);
    whole(&l, "merged", 28);
    whole(&l, "rest", 10);
}

/// Such a cell is one piece in a table that is in a cell itself, and belongs to the row that it begins in.
#[test]
fn fn13_the_notes_of_a_merged_cell_in_an_inner_table_stay() {
    let long = p("", "merged") + REFERS;
    for wide in [false, true] {
        let rest = some("rest", if wide { 60 } else { 3 });
        let inner = merged(&long, &[("", rest.clone()), ("", rest)]);
        let l = with_note(
            &some("note", 3),
            &format!(
                "<w:tbl><w:tblGrid><w:gridCol w:w=\"9000\"/></w:tblGrid><w:tr><w:tc>{inner}<w:p/></w:tc></w:tr></w:tbl>"
            ),
        );
        whole(&l, "note", 3);
    }
}

/// As in the cases FT3 and FR5a of word-stops-floats.
#[test]
fn fn17_the_notes_of_what_stands_beside_the_text_are_on_its_page() {
    let place = "w:hAnchor=\"margin\" w:vAnchor=\"text\" w:x=\"1000\" w:y=\"300\"";
    let frame = format!("<w:framePr w:w=\"3000\" w:h=\"300\" w:hSpace=\"180\" w:wrap=\"around\" {place}/>");
    let frame = format!("<w:p><w:pPr>{frame}</w:pPr><w:r><w:t>see</w:t><w:footnoteReference w:id=\"2\"/></w:r></w:p>");
    let float = "<w:tblpPr w:horzAnchor=\"margin\" w:vertAnchor=\"text\" w:tblpX=\"1000\" w:tblpY=\"300\"/>";
    let float = format!(
        "<w:tbl><w:tblPr>{float}</w:tblPr><w:tblGrid><w:gridCol w:w=\"3000\"/></w:tblGrid><w:tr><w:tc>{REFERS}</w:tc></w:tr></w:tbl>"
    );
    for beside in [frame, float] {
        let l = with_note(&some("note", 3), &(some("before", 5) + &beside + &some("after", 80)));
        assert_eq!(whole(&l, "note", 3), [3, 0]);
        whole(&l, "after", 80);
        let low = body(&l).iter().filter(|s| s.page == 0).map(|s| s.top + s.height).fold(0.0, f32::max);
        assert!(low < find(&l, "note 0").top, "the text goes into the notes");
        // Where there is no room for the notes, it goes on together with them.
        let l = with_note(&some("note", 9), &(some("before", 57) + &beside + &some("after", 10)));
        assert_eq!(whole(&l, "note", 9), [0, 9]);
        assert_eq!(whole(&l, "before", 57), [57, 0]);
        let on: Vec<usize> = body(&l).iter().filter(|s| s.text.starts_with("see")).map(|s| s.page).collect();
        assert_eq!(on, [1]);
        // On an empty page there is no other place, and they go on by themselves.
        let l = with_note(&some("note", 70), &(beside + &some("after", 3)));
        assert_eq!(whole(&l, "note", 70).iter().sum::<usize>(), 70);
        whole(&l, "after", 3);
    }
}

#[test]
fn fn14_a_table_at_the_end_of_a_note_has_an_empty_line_below_it() {
    let rows = [("", vec![p("", "last cell")])];
    let l = with_note(&(some("note", 1) + &table("", &rows)), REFERS);
    let low = find(&l, "last cell").top + 11.5;
    assert!((769.9 - low - 11.5).abs() < 1.5, "{low}");
}

#[test]
fn fn15_automatic_space_counts_at_both_ends_of_the_notes() {
    let auto = "<w:spacing w:beforeAutospacing=\"1\" w:afterAutospacing=\"1\"/>";
    let l = with_note(&(p(auto, "note 0") + &p(auto, "note 1")), REFERS);
    let (first, last) = (find(&l, "note 0").top, find(&l, "note 1").top);
    near(last + 11.5 + 14.0, 769.9);
    near(last - first, 11.5 + 14.0);
    let rule = l.pages[0].items.iter().find(|i| i.area == Area::Separator).unwrap();
    let What::Text { para, y, .. } = &rule.what else { panic!() };
    near(y + para.height + 14.0, first);
}

#[test]
fn fn16_notes_are_on_the_grid_of_the_section_but_the_line_above_them_is_not() {
    let grid = ends("nextPage", "", 1, "")
        .replace("</w:sectPr>", "<w:docGrid w:type=\"lines\" w:linePitch=\"360\"/></w:sectPr>");
    let l = with_note(&some("note", 3), &(REFERS.to_string() + &grid));
    near(find(&l, "note 1").top - find(&l, "note 0").top, 18.0);
    let rule = l.pages[0].items.iter().find(|i| i.area == Area::Separator).unwrap();
    let What::Text { para, .. } = &rule.what else { panic!() };
    near(para.height, 11.5);
}

#[test]
fn pg10_space_below_a_line_does_not_reach_into_the_notes() {
    let double = |t: &str| p("<w:spacing w:line=\"480\" w:lineRule=\"auto\"/>", t);
    // One line is free, and it would do for the text of the last paragraph without the space below it.
    let l = with_note(&some("note", 5), &(some("before", 52) + REFERS + &double("double")));
    assert_eq!(find(&l, "double").page, 1);
    let l = lay(&open(&(some("before", 59) + &double("double"))));
    assert_eq!(find(&l, "double").page, 0);
}

#[test]
fn pg10_space_after_a_paragraph_does_not_reach_into_the_notes() {
    let spaced = |t: &str| p("<w:spacing w:after=\"240\"/>", t);
    // One line is free, but less than that is left with the space after the last paragraph.
    let l = with_note(&some("note", 5), &(some("before", 52) + REFERS + &spaced("spaced")));
    assert_eq!(find(&l, "spaced").page, 1);
    let l = lay(&open(&(some("before", 59) + &spaced("spaced"))));
    assert_eq!(find(&l, "spaced").page, 0);
    // The same for the paragraph that refers to the note: the text and all of its note would fill the page.
    let own = REFERS.replace("<w:p>", "<w:p><w:pPr><w:spacing w:after=\"240\"/></w:pPr>");
    let l = with_note(&some("note", 5), &(some("before", 53) + &own));
    assert_eq!(whole(&l, "note", 5), [4, 1]);
}

/// Endnotes at the end of their section.
const BY_SECTION: &str = "<w:endnotePr><w:pos w:val=\"sectEnd\"/></w:endnotePr>";

#[test]
fn en01_the_settings_tell_where_endnotes_are() {
    let part = notes("endnote", &[(2, some("one", 2)), (3, some("two", 2))]);
    let text = end(2) + &section("nextPage", "", 1) + &end(3);
    let l = lay(&open_with(&[part.clone(), settings(BY_SECTION)], &text));
    assert_eq!((whole(&l, "one", 2), whole(&l, "two", 2)), (vec![2, 0], vec![0, 2]));
    // The section does not.
    let text = end(2) + &section("nextPage", BY_SECTION, 1) + &end(3) + &ends("nextPage", BY_SECTION, 1, "");
    let l = lay(&open_with(&[part], &text));
    assert_eq!((whole(&l, "one", 2), whole(&l, "two", 2)), (vec![0, 2], vec![0, 2]));
}

#[test]
fn en02_text_and_endnotes_are_evened_out_each_for_itself() {
    let part = notes("endnote", &[(2, some("note", 10))]);
    let text = some("line", 19) + &end(2) + &ends("nextPage", "", 2, "");
    let l = lay(&open_with(&[part], &text));
    assert_eq!(places(&l, "line"), [(0, LEFT, 10), (0, RIGHT, 9)]);
    assert_eq!(places(&l, "note"), [(0, LEFT, 5), (0, RIGHT, 5)]);
    // EN-05: the line above them is in the first column, and the other one begins as far down.
    near(find(&l, "note 0").top, find(&l, "note 5").top);
    near(find(&l, "note 0").top, find(&l, "line 9").top + 2.0 * 11.5);
}

#[test]
fn en03_the_line_above_endnotes_does_not_stay_behind() {
    let part = notes("endnote", &[(2, some("note", 3))]);
    let l = lay(&open_with(&[part], &(some("line", 58) + &end(2))));
    assert_eq!(whole(&l, "note", 3), [0, 3]);
    let on: Vec<usize> =
        (0..l.pages.len()).filter(|n| l.pages[*n].items.iter().any(|i| i.area == Area::Separator)).collect();
    assert_eq!(on, [1]);
}

#[test]
fn en04_a_page_that_endnotes_go_on_on_is_filled_as_if_there_were_no_line_above_them() {
    let part = notes("endnote", &[(2, some("note", 150))]);
    let l = lay(&open_with(&[part], &end(2)));
    assert_eq!(places(&l, "note"), [(0, LEFT, 58), (1, LEFT, 60), (2, LEFT, 32)]);
    near(find(&l, "note 58").top, 72.0 + 11.5);
}

#[test]
fn fn08_a_note_stays_when_the_columns_above_it_are_evened_out() {
    for columns in [1, 2, 3] {
        for (before, after) in [(0, 0), (1, 1), (3, 0), (4, 6)] {
            let one = |n: usize| (0..n).map(|_| p("", "line")).collect::<String>();
            let body = one(before) + &foot(1) + &one(after) + &section("continuous", "", columns);
            let body = body + &p("", "next") + &ends("continuous", "", 1, "");
            let l = lay(&open_with(&[notes("footnote", &[(1, p("", "note"))]), settings("")], &body));
            let (note, next) = (find(&l, "note"), find(&l, "next"));
            assert_eq!((note.page, next.page), (0, 0), "{columns} {before} {after}");
            assert!(note.top > next.top, "{columns} {before} {after}");
        }
    }
}

#[test]
fn fn05_a_line_that_no_page_has_room_for_keeps_its_note() {
    let tall =
        "<w:p><w:r><w:rPr><w:sz w:val=\"1600\"/></w:rPr><w:t>T</w:t><w:footnoteReference w:id=\"1\"/></w:r></w:p>";
    let l = lay(&open_with(
        &[notes("footnote", &[(1, p("", "note"))]), settings("")],
        &(tall.to_string() + &p("", "next")),
    ));
    // The mark is on a line of its own, and that on another page.
    assert_eq!((find(&l, "note").page, find(&l, "next").page), (2, 2));
}

/// The first line of a paragraph stands alone in its column then, which only happens where there is no other way.
#[test]
fn fn08_a_note_on_a_line_that_stays_alone_in_its_column_is_there() {
    let two_lines = "some more words than there is room for on one line";
    for columns in [2, 3] {
        for before in ["", "word "] {
            let mark = "<w:footnoteReference w:id=\"1\"/>";
            let text = format!(
                "<w:p><w:pPr>{}</w:pPr><w:r><w:t>{before}</w:t>{mark}<w:t>{two_lines}</w:t></w:r></w:p>",
                ends("nextPage", "", columns, "")
            );
            let body = text + &p("", "next") + &ends("continuous", "", 1, "");
            let l = lay(&open_with(&[notes("footnote", &[(1, p("", "note"))]), settings("")], &body));
            assert_eq!((find(&l, "note").page, find(&l, "next").page), (0, 0), "{columns} {before}");
        }
    }
}

/// Text goes around this shape. Its place is counted down from here.
fn shape(from: &str) -> String {
    let at = |axis: &str, from: &str| {
        format!("<wp:position{axis} relativeFrom=\"{from}\"><wp:posOffset>0</wp:posOffset></wp:position{axis}>")
    };
    format!(
        "<w:r><w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" relativeHeight=\"1\" behindDoc=\"0\">{}{}\
         <wp:extent cx=\"635000\" cy=\"635000\"/><wp:wrapSquare wrapText=\"bothSides\"/><wp:docPr id=\"1\" name=\"x\"/>\
         <a:graphic><a:graphicData uri=\"u\"><wps:wsp><wps:spPr><a:prstGeom prst=\"rect\"/></wps:spPr></wps:wsp>\
         </a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>",
        at("H", "column"),
        at("V", from)
    )
}

/// A page with nothing but what hangs from the line itself is as good as an empty one.
#[test]
fn fn05_a_note_that_no_page_has_room_for_is_there_beside_a_shape() {
    let tall = "<w:p><w:r><w:rPr><w:sz w:val=\"1600\"/></w:rPr><w:t>T</w:t></w:r></w:p>";
    let mark = "<w:r><w:t>see</w:t><w:footnoteReference w:id=\"1\"/></w:r>";
    let body = format!("<w:p>{}{mark}</w:p>", shape("paragraph")) + &p("", "next");
    let l = lay(&open_with(&[notes("footnote", &[(1, tall.into())]), settings("")], &body));
    // The text stays, and the note is on the next page.
    assert_eq!((find(&l, "next").page, find(&l, "T").page, l.pages.len()), (0, 1, 2));
}

/// The page begins again for the shape, after it was tried how high the columns have to be.
#[test]
fn en02_text_stays_when_a_shape_in_the_endnotes_goes_to_the_top() {
    let note = format!("<w:p>{}<w:r><w:t>note</w:t></w:r></w:p>", shape("margin"));
    let part = notes("endnote", &[(2, note)]);
    let text = some("line", 19) + &end(2) + &ends("nextPage", "", 2, "");
    let l = lay(&open_with(&[part], &text));
    assert_eq!(whole(&l, "line", 19), [19]);
    assert_eq!(find(&l, "note").page, 0);
}
