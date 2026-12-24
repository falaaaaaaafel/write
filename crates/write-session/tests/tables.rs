//! Tables: selecting cells, and what can be done with cells, rows and columns.
use write_doc::{
    Edge, Line,
    format::{Align, Edges, LineStyle, Rgb, RowHeight, VAlign},
    table::{AutoFit, Grid, Parts, StyleGroup, TableChange},
    theme::Paint,
};
use write_layout::{Area, CellAt, Rect, What};
use write_session::{Hold, Motion::*, Session, Toggle, Unit};

mod util;
use util::*;

fn nine() -> Session {
    open(&(p("before") + &table_of("a1 | b1 | c1 / a2 | b2 | c2 / a3 | b3 | c3") + &p("after")))
}

/// The paragraphs with something bold in them.
fn bold(s: &Session) -> String {
    let all = s.snapshot().body().paras();
    let bold = all.iter().filter(|p| p.runs.iter().any(|r| r.props.has("b")));
    bold.map(|p| p.plain()).collect::<Vec<_>>().join(" ")
}

// --- Selecting ----------------------------------------------------------------------------------

#[test]
fn from_one_cell_to_another_the_cells_between_them_are_selected() {
    let mut s = nine();
    between(&mut s, "b1", "c2");
    assert_eq!(s.words_selected(), 4);
    assert_eq!(s.copy().unwrap().text(), "b1\tc1\nb2\tc2\n");
    s.toggle(Toggle::Bold).unwrap();
    assert_eq!(bold(&s), "b1 c1 b2 c2");
    s.erase(Right).unwrap();
    assert_eq!(blocks(&s)[1], "[a1 |  |  / a2 |  |  / a3 | b3 | c3]");
    s.undo().unwrap();
    // It is the same from the other corners.
    between(&mut s, "c1", "b2");
    s.input("x").unwrap();
    assert_eq!(blocks(&s)[1], "[a1 | x |  / a2 |  |  / a3 | b3 | c3]");
}

#[test]
fn whole_cells_show_as_selected_and_not_their_text() {
    let mut s = open(&(p("before") + &table_of("a1 | b1 / a2 | b2") + &p("after")));
    let id = |s: &Session, text: &str| para(s, text).id;
    between(&mut s, "a1", "a2");
    let now = s.marked();
    assert_eq!((now.text.len(), now.cells.len()), (0, 2));
    // A press beside the text of such a cell is on what is selected.
    let (a, b) = (cell(&s, "a2"), cell(&s, "b2"));
    assert!(s.over_selection(0, a.right() - 3.0, a.bottom() - 2.0));
    assert!(!s.over_selected_text(0, a.x + 8.0, a.y + 8.0), "cells are not text to take along");
    assert!(!s.over_selection(0, b.right() - 3.0, b.bottom() - 2.0));
    // Within one cell it is the text.
    between(&mut s, "b2", "b2");
    let now = s.marked();
    assert_eq!((now.text.get(&id(&s, "b2")), now.cells.len()), (Some(&(0..2)), 0));
    assert!(!s.over_selection(0, b.right() - 3.0, b.bottom() - 2.0));
    // With the text around the table both are there.
    let (a, z) = (id(&s, "before"), id(&s, "after"));
    s.select(write_doc::Pos { para: a, at: 1 }, write_doc::Pos { para: z, at: 2 });
    let now = s.marked();
    assert_eq!((now.text.len(), now.cells.len()), (2, 4));
}

#[test]
fn from_text_into_a_table_whole_rows_are_selected() {
    let mut s = nine();
    let (a, z) = (para(&s, "before"), para(&s, "b2"));
    let at = |p: &write_doc::model::Para, at| write_doc::Pos { para: p.id, at };
    s.select(at(&a, 3), at(&z, 1));
    assert_eq!(s.words_selected(), 7);
    s.toggle(Toggle::Bold).unwrap();
    assert_eq!(bold(&s), "before a1 b1 c1 a2 b2 c2");
    s.undo().unwrap();
    s.erase(Right).unwrap();
    assert_eq!(blocks(&s), ["bef", "[a3 | b3 | c3]", "after"]);
    assert_eq!(see(&s), "bef|¶a3¶b3¶c3¶after");
    s.undo().unwrap();
    // The other way round, out of the table.
    let (a, z) = (para(&s, "after"), para(&s, "b2"));
    s.select(at(&a, 2), at(&z, 1));
    assert_eq!(s.copy().unwrap().text(), "a2\tb2\tc2\na3\tb3\tc3\naf");
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s), ["before", "[a1 | b1 | c1]", "ter"]);
    assert_eq!(see(&s), "before¶a1¶b1¶c1¶|ter");
    s.undo().unwrap();
    // All of it.
    between(&mut s, "before", "after");
    s.erase(Right).unwrap();
    assert_eq!(blocks(&s), [""]);
}

// --- Rows and columns ---------------------------------------------------------------------------

/// The table after a change made with this selected, and what is selected then.
fn after(rows: &str, (from, to): (&str, &str), change: TableChange) -> (String, String) {
    let mut s = open(&(p("before") + &table_of(rows) + &p("after")));
    between(&mut s, from, to);
    s.change_table(&change).unwrap();
    let table = blocks(&s).into_iter().find(|b| b.starts_with('[')).unwrap_or_default();
    let chosen = if table.is_empty() { see(&s) } else { marked(&s) };
    let table = table.trim_matches(['[', ']']).to_string();
    // It is one step, and nothing of it stays behind.
    s.undo().unwrap();
    assert_eq!(blocks(&s), ["before", &format!("[{rows}]"), "after"]);
    (table, chosen)
}

/// The cells that are selected, or else the one with the caret, by row and column.
fn marked(s: &Session) -> String {
    let r = s.cells().unwrap();
    format!("{:?} {:?}", r.rows, r.columns)
}

/// The widths of the columns as they are in the file, in points.
fn widths(s: &Session) -> Vec<f32> {
    let xml = saved(s);
    let grid = xml.split("<gridCol w=\"").skip(1);
    grid.map(|c| c.split('"').next().unwrap().parse::<f32>().unwrap() / 20.0).collect()
}

#[test]
fn rows_are_added_above_and_below_what_is_selected() {
    let two = "a1 | b1 / a2 | b2";
    let (above, below) = (TableChange::InsertRows { after: false }, TableChange::InsertRows { after: true });
    assert_eq!(after(two, ("b2", "b2"), above.clone()), ("a1 | b1 /  |  / a2 | b2".into(), "1..2 0..2".into()));
    assert_eq!(after(two, ("a2", "a2"), below.clone()), ("a1 | b1 / a2 | b2 /  | ".into(), "2..3 0..2".into()));
    // As many as are selected.
    assert_eq!(after(two, ("a1", "b2"), below.clone()), (format!("{two} /  |  /  | "), "2..4 0..2".into()));
    // Between the rows of a merged cell that cell grows, and beside its end it does not.
    let merged = "v:a | b1 / ^ | b2 / a3 | b3";
    assert_eq!(after(merged, ("b1", "b1"), below.clone()).0, "v:a | b1 / ^ |  / ^ | b2 / a3 | b3");
    assert_eq!(after(merged, ("b2", "b2"), below).0, "v:a | b1 / ^ | b2 /  |  / a3 | b3");
    assert_eq!(after("2:a / a2 | b2", ("a", "a"), above).0, "2: / 2:a / a2 | b2");
}

#[test]
fn columns_are_added_beside_what_is_selected() {
    let two = "a1 | b1 / a2 | b2";
    let (left, right) = (TableChange::InsertColumns { after: false }, TableChange::InsertColumns { after: true });
    assert_eq!(after(two, ("a2", "a2"), left), (" | a1 | b1 /  | a2 | b2".into(), "0..2 0..1".into()));
    assert_eq!(after(two, ("a2", "a2"), right.clone()), ("a1 |  | b1 / a2 |  | b2".into(), "0..2 1..2".into()));
    assert_eq!(after(two, ("a1", "b1"), right.clone()).0, "a1 | b1 |  |  / a2 | b2 |  | ");
    // A cell across the new column gets wider, and one that ends beside it does not.
    assert_eq!(after("2:t / a | b", ("a", "a"), right.clone()).0, "3:t / a |  | b");
    assert_eq!(after("2:t | u / a | b | c", ("b", "b"), right).0, "2:t |  | u / a | b |  | c");
}

#[test]
fn a_table_with_a_new_column_stays_on_the_paper() {
    // Three columns of 75 points: there is room for a fourth, and for ten more there is not.
    let mut s = nine();
    between(&mut s, "b1", "b1");
    s.change_table(&TableChange::InsertColumns { after: true }).unwrap();
    assert_eq!(widths(&s), [75.0; 4]);
    between(&mut s, "a1", "c1");
    s.change_table(&TableChange::InsertColumns { after: true }).unwrap();
    // The text is 451.3 points wide, and so is the table now.
    let all = widths(&s);
    assert_eq!(all.len(), 8);
    assert!((all.iter().sum::<f32>() - 451.3).abs() < 0.5, "{all:?}");
}

#[test]
fn rows_and_columns_can_go() {
    let (rows, columns) = (TableChange::DeleteRows, TableChange::DeleteColumns);
    let three = "a1 | b1 | c1 / a2 | b2 | c2 / a3 | b3 | c3";
    assert_eq!(after(three, ("b1", "c2"), rows.clone()), ("a3 | b3 | c3".into(), "0..1 0..1".into()));
    assert_eq!(after(three, ("b3", "b3"), rows.clone()), ("a1 | b1 | c1 / a2 | b2 | c2".into(), "1..2 0..1".into()));
    assert_eq!(after(three, ("b1", "c2"), columns.clone()), ("a1 / a2 / a3".into(), "0..1 0..1".into()));
    assert_eq!(after(three, ("a2", "a2"), columns.clone()).0, "b1 | c1 / b2 | c2 / b3 | c3");
    // What is in a merged cell stays as long as any of its rows does.
    assert_eq!(after("v:a | b1 / ^ | b2 / ^ | b3", ("b1", "b1"), rows.clone()).0, "v:a | b2 / ^ | b3");
    assert_eq!(after("v:a | b1 / ^ | b2", ("b1", "b1"), rows.clone()).0, "a | b2");
    assert_eq!(after("v:a | b1 / ^ | b2", ("b2", "b2"), rows).0, "a | b1");
    assert_eq!(after("2:t | u / a | b | c", ("b", "b"), columns.clone()).0, "t | u / a | c");
    // Without columns or rows there is no table.
    assert_eq!(after("2:t / a | b", ("t", "t"), columns), ("".into(), "before¶|after".into()));
}

// --- Merging and splitting ----------------------------------------------------------------------

#[test]
fn cells_merge_into_one() {
    let merge = TableChange::Merge;
    let three = "a1 | b1 | c1 / a2 | b2 | c2 / a3 | b3 | c3";
    // The text of all goes into the first, row by row, and empty cells bring no empty paragraphs.
    assert_eq!(after(three, ("a1", "b1"), merge.clone()).0, "2:a1¶b1 | c1 / a2 | b2 | c2 / a3 | b3 | c3");
    assert_eq!(after(three, ("a1", "a2"), merge.clone()).0, "v:a1¶a2 | b1 | c1 / ^ | b2 | c2 / a3 | b3 | c3");
    assert_eq!(after(three, ("b1", "c2"), merge.clone()).0, "a1 | 2v:b1¶c1¶b2¶c2 / a2 | 2^ / a3 | b3 | c3");
    assert_eq!(after("a |  | c / d | e | f", ("a", "c"), merge.clone()).0, "3:a¶c / d | e | f");
    // Cells that stick out on one side come along whole.
    assert_eq!(after("2:t | u / a | b | c", ("b", "c"), merge.clone()).0, "2:t | u / a | 2:b¶c");
    // Rows and columns that no cell tells apart any more are one.
    assert_eq!(after("2:t | u / a | b | c", ("u", "b"), merge.clone()).0, "t¶u¶a¶b¶c");
    assert_eq!(after("a | b / c | d / e | f", ("a", "d"), merge.clone()).0, "2:a¶b¶c¶d / e | f");
    // One cell alone has nothing to merge with.
    let mut s = nine();
    between(&mut s, "b2", "b2");
    s.change_table(&merge).unwrap();
    assert!(!s.can_undo());
}

#[test]
fn a_cell_splits_into_columns_and_rows() {
    let split = |columns, rows| TableChange::Split { columns, rows };
    let two = "a1 | b1 / a2 | b2";
    // The other rows go on as they were, over more columns of the grid.
    assert_eq!(after(two, ("a1", "a1"), split(2, 1)), ("a1 |  | b1 / 2:a2 | b2".into(), "0..1 0..2".into()));
    assert_eq!(after(two, ("b1", "b1"), split(1, 2)).0, "v:a1 | b1 / ^ |  / a2 | b2");
    assert_eq!(after(two, ("b2", "b2"), split(3, 2)).0, "a1 | 3:b1 / v:a2 | b2 |  |  / ^ |  |  | ");
    // A merged cell falls apart along the lines that are there already.
    assert_eq!(after("2:t / a | b", ("t", "t"), split(2, 1)).0, "t |  / a | b");
    assert_eq!(after("v:a | b1 / ^ | b2", ("a", "a"), split(1, 2)).0, "a | b1 /  | b2");
    assert_eq!(after("v:a | b1 / ^ | b2 / ^ | b3", ("a", "a"), split(1, 1)).0, "v:a | b1 / ^ | b2 / ^ | b3");
    // The widths of a split cell are parts of the one it had.
    let mut s = nine();
    between(&mut s, "b2", "b2");
    s.change_table(&split(3, 1)).unwrap();
    assert_eq!(widths(&s), [75.0, 25.0, 25.0, 25.0, 75.0]);
}

// --- A table as a whole -------------------------------------------------------------------------

#[test]
fn a_new_table_is_as_wide_as_the_text() {
    let mut s = open(&p("one two"));
    s.go(WordRight, false);
    s.insert_table(3, 2).unwrap();
    // The text around it is split, and the caret is in the first cell.
    assert_eq!(blocks(&s), ["one ", "[ |  |  /  |  | ]", "two"]);
    assert_eq!(see(&s), "one ¶|¶¶¶¶¶¶two");
    assert_eq!(marked(&s), "0..1 0..1");
    let all = widths(&s);
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|w| (w - 150.4).abs() < 0.2), "{all:?}");
    // It has lines, which come from a style that every document can have.
    let xml = saved(&s);
    assert!(xml.contains("<tblStyle val=\"TableGrid\"/>"), "{xml}");
    let table = s.layout().table(s.cells().unwrap().table).unwrap().clone();
    assert!(table.format.inside_h.is_some() && table.format.borders.top.is_some());
    // Typing goes on in it, and undo takes all of it back.
    s.input("x").unwrap();
    assert_eq!(blocks(&s)[1], "[x |  |  /  |  | ]");
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(blocks(&s), ["one two"]);
}

#[test]
fn a_new_table_leaves_room_to_go_on_typing() {
    // At the end of the text there is a paragraph after it, and between two tables one as well.
    let mut s = open(&p("end"));
    s.go(End, false);
    s.insert_table(1, 1).unwrap();
    assert_eq!(blocks(&s), ["end", "[]", ""]);
    let mut s = open("<w:p/>");
    s.insert_table(2, 1).unwrap();
    assert_eq!(blocks(&s), ["[ | ]", ""]);
    // In a cell it is a table in the table.
    s.insert_table(1, 1).unwrap();
    assert_eq!(blocks(&s), ["[[]¶ | ]", ""]);
}

#[test]
fn a_table_can_go() {
    let three = "a1 | b1 | c1 / a2 | b2 | c2 / a3 | b3 | c3";
    assert_eq!(after(three, ("b2", "b2"), TableChange::DeleteTable), ("".into(), "before¶|after".into()));
    // Nothing is left without a paragraph.
    let mut s = open(&table_of("a | b"));
    between(&mut s, "a", "a");
    s.change_table(&TableChange::DeleteTable).unwrap();
    assert_eq!(blocks(&s), [""]);
    // Only the table around the caret goes, not the one around that.
    let mut s = open(&(p("x") + &table_of("a | b") + &p("y")));
    between(&mut s, "a", "a");
    s.insert_table(1, 1).unwrap();
    s.change_table(&TableChange::DeleteTable).unwrap();
    assert!(blocks(&s)[1].ends_with(" | b]"), "{:?}", blocks(&s));
}

#[test]
fn a_table_splits_above_a_row() {
    let mut s = nine();
    between(&mut s, "b2", "b2");
    s.change_table(&TableChange::SplitTable).unwrap();
    assert_eq!(blocks(&s), ["before", "[a1 | b1 | c1]", "", "[a2 | b2 | c2 / a3 | b3 | c3]", "after"]);
    assert_eq!(see(&s), "before¶a1¶b1¶c1¶|¶a2¶b2¶c2¶a3¶b3¶c3¶after");
    s.undo().unwrap();
    // Above the first row it is a paragraph before the table, the only way to get one at the very top.
    let mut s = open(&table_of("a | b"));
    between(&mut s, "a", "a");
    s.change_table(&TableChange::SplitTable).unwrap();
    assert_eq!(blocks(&s)[..2], ["", "[a | b]"]);
    // A merged cell across the cut is two after it.
    let mut s = open(&table_of("v:a | b1 / ^ | b2 / ^ | b3"));
    between(&mut s, "b2", "b2");
    s.change_table(&TableChange::SplitTable).unwrap();
    assert_eq!(blocks(&s)[..3], ["[a | b1]", "", "[v: | b2 / ^ | b3]"]);
}

// --- Sizes --------------------------------------------------------------------------------------

/// The widths of the columns as they show.
fn shown(s: &Session) -> Vec<f32> {
    let id = s.cells().unwrap().table;
    s.layout().table(id).unwrap().widths().map(|w| (w * 10.0).round() / 10.0).collect()
}

fn heights(s: &Session) -> Vec<f32> {
    let id = s.cells().unwrap().table;
    s.layout().table(id).unwrap().rows.iter().map(|r| (r.height * 10.0).round() / 10.0).collect()
}

fn change(s: &mut Session, change: TableChange) {
    s.change_table(&change).unwrap();
}

#[test]
fn columns_get_a_width() {
    let mut s = nine();
    between(&mut s, "b1", "c1");
    change(&mut s, TableChange::ColumnWidth(100.0));
    assert_eq!((widths(&s), shown(&s)), (vec![75.0, 100.0, 100.0], vec![75.0, 100.0, 100.0]));
    // The selection stays, so one change can follow another.
    assert_eq!(marked(&s), "0..1 1..3");
    change(&mut s, TableChange::ColumnWidth(50.0));
    assert_eq!(shown(&s), [75.0, 50.0, 50.0]);
    between(&mut s, "a1", "b1");
    change(&mut s, TableChange::ShareColumns);
    assert_eq!(shown(&s), [62.5, 62.5, 50.0]);
    // With only a caret it is all of them.
    between(&mut s, "a2", "a2");
    s.go(Left, false);
    change(&mut s, TableChange::ShareColumns);
    assert_eq!(shown(&s), [58.3, 58.3, 58.3]);
    // Nothing gets narrower than can be seen.
    change(&mut s, TableChange::ColumnWidth(0.0));
    assert!(shown(&s)[0] >= 10.0);
}

#[test]
fn a_line_between_columns_moves() {
    let mut s = nine();
    between(&mut s, "a1", "a1");
    // What one column gets, the next one gives.
    change(&mut s, TableChange::MoveLine { line: 1, by: 20.0 });
    assert_eq!(shown(&s), [95.0, 55.0, 75.0]);
    // The last one makes the table wider.
    change(&mut s, TableChange::MoveLine { line: 3, by: 20.0 });
    assert_eq!(shown(&s), [95.0, 55.0, 95.0]);
    // No line passes the next one.
    change(&mut s, TableChange::MoveLine { line: 1, by: 500.0 });
    let now = shown(&s);
    // The word in it still has room.
    assert!(now[1] >= 10.0 && now[1] < 25.0 && (now.iter().sum::<f32>() - 245.0).abs() < 0.2, "{now:?}");
}

#[test]
fn rows_get_a_height() {
    let mut s = nine();
    let usual = heights(s_at(&mut s, "a1"))[0];
    between(&mut s, "a1", "a2");
    change(&mut s, TableChange::RowHeight(RowHeight::AtLeast(40.0)));
    assert_eq!(heights(&s), [40.0, 40.0, usual]);
    change(&mut s, TableChange::RowHeight(RowHeight::Exact(9.0)));
    assert_eq!(heights(&s), [9.0, 9.0, usual]);
    change(&mut s, TableChange::RowHeight(RowHeight::Auto));
    assert_eq!(heights(&s), [usual; 3]);
    assert!(!saved(&s).contains("trHeight"));
    // Rows that share their height take as much together as before.
    between(&mut s, "a3", "a3");
    change(&mut s, TableChange::RowHeight(RowHeight::AtLeast(60.0)));
    s.go(Left, false);
    change(&mut s, TableChange::ShareRows);
    let each = ((usual * 2.0 + 60.0) / 3.0 * 10.0).round() / 10.0;
    assert!(heights(&s).iter().all(|h| (h - each).abs() <= 0.11), "{:?} {each}", heights(&s));
}

fn s_at<'a>(s: &'a mut Session, text: &str) -> &'a Session {
    between(s, text, text);
    s
}

#[test]
fn a_table_fits_its_text_or_the_window() {
    let mut s = nine();
    between(&mut s, "a1", "a1");
    change(&mut s, TableChange::Fit(AutoFit::Window));
    // The paper has 451.3 points between its margins.
    assert!((shown(&s).iter().sum::<f32>() - 451.3).abs() < 1.0, "{:?}", shown(&s));
    change(&mut s, TableChange::Fit(AutoFit::Contents));
    assert!(shown(&s).iter().all(|w| *w < 40.0), "{:?}", shown(&s));
    // With fixed columns a long word changes nothing.
    change(&mut s, TableChange::ColumnWidth(60.0));
    change(&mut s, TableChange::Fit(AutoFit::Fixed));
    let before = shown(&s);
    s.input("incomprehensibilities").unwrap();
    assert_eq!(shown(&s), before);
    change(&mut s, TableChange::Fit(AutoFit::Contents));
    assert!(shown(&s)[0] > 80.0, "{:?}", shown(&s));
    // A column that comes to such a table fits its text too.
    change(&mut s, TableChange::InsertColumns { after: true });
    assert!(shown(&s)[1] < 40.0, "{:?}", shown(&s));
}

// --- How cells look -----------------------------------------------------------------------------

#[test]
fn text_stands_in_nine_places_of_a_cell() {
    let mut s = nine();
    between(&mut s, "a1", "b2");
    s.align_cells(Align::Center, VAlign::Bottom).unwrap();
    let look = s.table_look().unwrap();
    assert_eq!(look.align, Some((Align::Center, VAlign::Bottom)));
    let xml = saved(&s);
    assert_eq!(xml.matches("<vAlign val=\"bottom\"/>").count(), 4);
    assert_eq!(xml.matches("<jc val=\"center\"/>").count(), 4);
    s.undo().unwrap();
    assert!(!saved(&s).contains("vAlign") && !saved(&s).contains("jc"));
    // The usual place needs no word in the file.
    s.align_cells(Align::Left, VAlign::Top).unwrap();
    assert!(!saved(&s).contains("vAlign"));
}

#[test]
fn the_first_rows_come_back_on_every_page() {
    let mut s = nine();
    between(&mut s, "b2", "b2");
    // Only from the first row on.
    assert_eq!(s.table_look().unwrap().header, None);
    between(&mut s, "a1", "a2");
    assert_eq!(s.table_look().unwrap().header, Some(false));
    change(&mut s, TableChange::Header(true));
    assert_eq!(saved(&s).matches("<tblHeader/>").count(), 2);
    assert_eq!(s.table_look().unwrap().header, Some(true));
    change(&mut s, TableChange::Header(false));
    assert!(!saved(&s).contains("tblHeader"));
}

/// The lines around a cell as they show: top, right, bottom and left, with their thickness.
fn lines(s: &Session, text: &str) -> String {
    let id = para(s, text).id;
    let table = s.layout().table(s.cells().unwrap().table).unwrap();
    let grid = s.snapshot().table(table.id).unwrap();
    let cell = grid
        .parts(write_doc::model::GroupKind::Row)
        .into_iter()
        .flat_map(|r| r.kids.iter())
        .find(|c| c.find_para(&mut |p| (p.id == id).then_some(())).is_some());
    let cell = cell.unwrap().id();
    let shown = table.rows.iter().flat_map(|r| &r.cells).find(|c| c.id == cell).unwrap();
    let b = &shown.borders;
    let one = |b: &Option<write_doc::format::Border>| b.map_or("-".into(), |b| format!("{}", b.width));
    [&b.top, &b.right, &b.bottom, &b.left].map(one).join(" ")
}

#[test]
fn cells_get_lines() {
    let line = |width| Line { style: LineStyle::Single, width, color: None };
    let mut s = nine();
    between(&mut s, "b2", "b2");
    assert_eq!(lines(&s, "b2"), "- - - -");
    change(&mut s, TableChange::Lines(Edge::Outside, Some(line(1.5))));
    assert_eq!(lines(&s, "b2"), "1.5 1.5 1.5 1.5");
    // The cells beside it say the same about the lines they share.
    assert_eq!([lines(&s, "a2"), lines(&s, "c2")], ["- 1.5 - -", "- - - 1.5"]);
    assert_eq!([lines(&s, "b1"), lines(&s, "b3")], ["- - 1.5 -", "1.5 - - -"]);
    change(&mut s, TableChange::Lines(Edge::Top, None));
    assert_eq!([lines(&s, "b2"), lines(&s, "b1")], ["- 1.5 1.5 1.5", "- - - -"]);
    // Between some cells.
    between(&mut s, "a1", "b2");
    change(&mut s, TableChange::Lines(Edge::All, None));
    change(&mut s, TableChange::Lines(Edge::Inside, Some(line(0.5))));
    assert_eq!([lines(&s, "a1"), lines(&s, "b1")], ["- 0.5 0.5 -", "- - 0.5 0.5"]);
    assert_eq!([lines(&s, "a2"), lines(&s, "b2")], ["0.5 0.5 - -", "0.5 - - 0.5"]);
    // For a whole table it is the table that has them, and new rows look the same.
    between(&mut s, "a1", "c3");
    change(&mut s, TableChange::Lines(Edge::All, Some(line(1.0))));
    let xml = saved(&s);
    assert!(xml.contains("<tblBorders>") && !xml.contains("<tcBorders>"), "{xml}");
    assert_eq!(lines(&s, "b2"), "1 1 1 1");
    change(&mut s, TableChange::Lines(Edge::InsideH, None));
    assert_eq!([lines(&s, "b1"), lines(&s, "b2")], ["1 1 - 1", "- 1 - 1"]);
}

#[test]
fn a_merged_cell_has_its_lines_all_the_way() {
    let mut s = open(&(p("before") + &table_of("v:a | b1 / ^ | b2 / a3 | b3")));
    between(&mut s, "a", "a");
    change(&mut s, TableChange::Lines(Edge::Outside, Some(Line { style: LineStyle::Double, width: 0.5, color: None })));
    assert_eq!(lines(&s, "a"), "0.5 0.5 0.5 0.5");
    assert_eq!([lines(&s, "b1"), lines(&s, "b2"), lines(&s, "a3")], ["- - - 0.5", "- - - 0.5", "0.5 - - -"]);
}

#[test]
fn cells_get_a_colour() {
    let mut s = nine();
    between(&mut s, "a1", "b1");
    change(&mut s, TableChange::Shade(Some(Paint::plain(Rgb(255, 230, 153)))));
    assert_eq!(saved(&s).matches("fill=\"FFE699\"").count(), 2);
    assert_eq!(s.table_look().unwrap().shade, Some(Some(Rgb(255, 230, 153))));
    between(&mut s, "a1", "c1");
    assert_eq!(s.table_look().unwrap().shade, None);
    change(&mut s, TableChange::Shade(None));
    assert_eq!(s.table_look().unwrap().shade, Some(None));
}

#[test]
fn a_table_stands_left_right_or_in_the_middle() {
    let mut s = nine();
    between(&mut s, "a1", "a1");
    change(&mut s, TableChange::Place(Align::Center));
    let x = |s: &Session| s.layout().table(s.cells().unwrap().table).unwrap().x;
    assert!((x(&s) - (451.3 - 225.0) / 2.0).abs() < 0.1);
    assert_eq!(s.table_look().unwrap().place, Align::Center);
    change(&mut s, TableChange::Place(Align::Right));
    assert!((x(&s) - (451.3 - 225.0)).abs() < 0.1);
    change(&mut s, TableChange::Place(Align::Left));
    assert!(!saved(&s).contains("jc"));
}

// --- The keyboard -------------------------------------------------------------------------------

#[test]
fn tab_in_the_last_cell_adds_a_row() {
    let mut s = open(&(p("before") + &table_of("a1 | b1 / a2 | b2") + &p("after")));
    between(&mut s, "b1", "b1");
    s.tab(false).unwrap();
    assert_eq!(s.copy().unwrap().text(), "a2");
    s.tab(false).unwrap();
    s.tab(false).unwrap();
    assert_eq!(blocks(&s)[1], "[a1 | b1 / a2 | b2 /  | ]");
    assert_eq!(see(&s), "before¶a1¶b1¶a2¶b2¶|¶¶after");
    s.tab(true).unwrap();
    assert_eq!(s.copy().unwrap().text(), "b2");
    // Before the first cell there is nothing.
    between(&mut s, "a1", "a1");
    s.tab(true).unwrap();
    assert_eq!(s.copy().unwrap().text(), "a1");
    // In a table in a cell it is that table which gets the row.
    between(&mut s, "a1", "a1");
    s.insert_table(1, 1).unwrap();
    s.input("in").unwrap();
    s.tab(false).unwrap();
    s.input("new").unwrap();
    assert!(blocks(&s)[1].starts_with("[[in / new]¶ | b1 /"), "{:?}", blocks(&s));
}

#[test]
fn a_page_break_in_a_table_splits_it() {
    let mut s = nine();
    between(&mut s, "b2", "b2");
    s.page_break().unwrap();
    let (page, table) = (s.layout().pages.len(), blocks(&s));
    assert_eq!(page, 2);
    assert_eq!((table[1].as_str(), table[3].as_str()), ("[a1 | b1 | c1]", "[a2 | b2 | c2 / a3 | b3 | c3]"));
    assert!(saved(&s).contains("<br type=\"page\"/>"));
    s.undo().unwrap();
    assert_eq!(blocks(&s).len(), 3);
}

#[test]
fn backspace_takes_away_whole_rows_and_columns() {
    let mut s = nine();
    // Delete empties the cells, whatever is selected.
    between(&mut s, "a1", "c1");
    s.erase(Right).unwrap();
    assert_eq!(blocks(&s)[1], "[ |  |  / a2 | b2 | c2 / a3 | b3 | c3]");
    s.undo().unwrap();
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s)[1], "[a2 | b2 | c2 / a3 | b3 | c3]");
    between(&mut s, "b2", "b3");
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s)[1], "[a2 | c2 / a3 | c3]");
    // Only some of the cells of a row keep their place.
    between(&mut s, "a2", "a2");
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s)[1], "[ | c2 / a3 | c3]");
    s.undo().unwrap();
    between(&mut s, "a2", "c3");
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s), ["before", "after"]);
}

// --- The clipboard ------------------------------------------------------------------------------

#[test]
fn copied_cells_go_over_others() {
    let mut s = nine();
    between(&mut s, "a1", "b2");
    let clip = s.copy().unwrap();
    between(&mut s, "b2", "b2");
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[1], "[a1 | b1 | c1 / a2 | a1 | b1 / a3 | a2 | b2]");
    s.undo().unwrap();
    // The table grows when there are not enough of them.
    between(&mut s, "c3", "c3");
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[1], "[a1 | b1 | c1 |  / a2 | b2 | c2 |  / a3 | b3 | a1 | b1 /  |  | a2 | b2]");
    s.undo().unwrap();
    // Outside of a table they are a table.
    between(&mut s, "after", "after");
    s.go(End, false);
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[3..], ["[a1 | b1 / a2 | b2]", ""]);
}

#[test]
fn whole_rows_move_with_cut_and_paste() {
    let mut s = nine();
    between(&mut s, "a1", "c1");
    let clip = s.cut().unwrap().unwrap();
    assert_eq!(blocks(&s)[1], "[a2 | b2 | c2 / a3 | b3 | c3]");
    between(&mut s, "b3", "b3");
    s.go(Left, false);
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[1], "[a2 | b2 | c2 / a1 | b1 | c1 / a3 | b3 | c3]");
    // Over as many selected cells they take the place of what is there.
    between(&mut s, "a3", "c3");
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[1], "[a2 | b2 | c2 / a1 | b1 | c1 / a1 | b1 | c1]");
}

#[test]
fn pasted_cells_bring_their_lists_and_letters() {
    let item = "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>item</w:t></w:r></w:p>";
    let mut s = open(&(table_of("a | b / c | d").replace(&p("a"), item) + &p("after")));
    between(&mut s, "item", "b");
    let clip = s.copy().unwrap();
    let mut other = nine();
    between(&mut other, "b2", "b2");
    other.paste(&clip).unwrap();
    assert_eq!(blocks(&other)[1], "[a1 | b1 | c1 / a2 | item | b / a3 | b3 | c3]");
    assert_eq!(bold(&other), "item");
    let id = para(&other, "item").id;
    assert_eq!(other.layout().shown(id).unwrap().format.list.map(|l| l.1), Some(0));
}

// --- The mouse ----------------------------------------------------------------------------------

/// Where the cell with this text is on the first page.
fn cell(s: &Session, text: &str) -> Rect {
    let all = s.snapshot().stories.iter().flat_map(|s| s.paras());
    let id = all.into_iter().find(|p| p.plain() == text).unwrap_or_else(|| panic!("there is no {text}")).id;
    let on = &s.layout().pages[0];
    let holds = |c: &&CellAt| {
        on.items.iter().any(|i| i.cell == c.id() && matches!(&i.what, What::Text { para, .. } if para.para.id == id))
    };
    on.cells(&[Area::Body, Area::Header]).find(holds).unwrap_or_else(|| panic!("no cell with {text}")).rect
}

/// What the mouse takes hold of there, with lines that are taken from three points away.
fn spot(s: &Session, (x, y): (f32, f32)) -> Option<Hold> {
    s.table_spot(0, x, y, 3.0).map(|t| t.hold)
}

#[test]
fn the_mouse_takes_cells_rows_and_columns() {
    let mut s = nine();
    let (a2, b1, b2, c1) = (cell(&s, "a2"), cell(&s, "b1"), cell(&s, "b2"), cell(&s, "c1"));
    let press = |s: &mut Session, at: (f32, f32), unit| {
        assert_eq!(spot(s, at), Some(Hold::Select(unit)));
        s.press(0, at.0, at.1, unit, false).unwrap();
        marked(s)
    };
    // From the left of a row, and further with the button held down.
    let beside = (a2.x - 12.0, a2.y + 6.0);
    assert_eq!(press(&mut s, beside, Unit::Row), "1..2 0..3");
    s.drag(0, beside.0, a2.bottom() + 6.0);
    assert_eq!(marked(&s), "1..3 0..3");
    s.drag(0, beside.0, a2.y - 6.0);
    assert_eq!(marked(&s), "0..2 0..3");
    // From above a column, also when the mouse is no longer above it.
    let above = (b1.x + 30.0, b1.y - 4.0);
    assert_eq!(press(&mut s, above, Unit::Column), "0..3 1..2");
    s.drag(0, c1.x + 30.0, above.1);
    assert_eq!(marked(&s), "0..3 1..3");
    s.drag(0, a2.x + 30.0, 5.0);
    assert_eq!(marked(&s), "0..3 0..2");
    s.drag(0, a2.x + 30.0, 700.0);
    assert_eq!(marked(&s), "0..3 0..2");
    // From between the line and the text of a cell.
    assert_eq!(press(&mut s, (b2.x + 4.0, b2.y + 6.0), Unit::Cell), "1..2 1..2");
    assert_eq!(s.copy().unwrap().text(), "b2");
    s.drag(0, c1.x + 30.0, c1.y + 6.0);
    assert_eq!(marked(&s), "0..2 1..3");
    // In the text there is nothing but text.
    assert_eq!(spot(&s, (b2.x + 9.0, b2.y + 6.0)), None);
    assert_eq!(spot(&s, (a2.x - 12.0, b1.y - 14.0)), None);
}

#[test]
fn the_mouse_takes_the_lines_of_a_table() {
    let mut s = nine();
    let (b2, c3) = (cell(&s, "b2"), cell(&s, "c3"));
    let table = s.layout().pages[0].cells(&[Area::Body]).next().unwrap().of.id;
    let line = |line| Some(Hold::Line { table, line });
    assert_eq!(spot(&s, (b2.right() - 2.0, b2.y + 6.0)), line(2));
    assert_eq!(spot(&s, (b2.right() + 2.0, b2.y + 6.0)), line(2));
    assert_eq!(spot(&s, (c3.right() + 2.0, c3.y + 6.0)), line(3));
    let foot = |s: &Session, row: usize, height: f32| {
        let row = s.layout().table(table).unwrap().rows[row].id;
        Hold::Foot { table, row, height }
    };
    let row = |row, height: f32| Some(foot(&s, row, height));
    assert_eq!(spot(&s, (b2.x + 20.0, b2.bottom() - 2.0)), row(1, b2.h));
    assert_eq!(spot(&s, (b2.x + 20.0, b2.bottom() + 2.0)), row(1, b2.h));
    assert_eq!(spot(&s, (c3.x + 20.0, c3.bottom() + 2.0)), row(2, c3.h));
    // The rect is what lights up: the whole line on this page.
    let at = s.table_spot(0, b2.right(), b2.y + 6.0, 3.0).unwrap().rect;
    assert_eq!((at.x, at.w), (b2.right(), 0.0));
    assert!((at.h - (c3.bottom() - cell(&s, "a1").y)).abs() < 0.01, "{at:?}");
    // Pulling moves it.
    s.pull(&Hold::Line { table, line: 1 }, 30.0).unwrap();
    assert_eq!(widths(&s).iter().map(|w| w.round()).collect::<Vec<_>>(), [105.0, 45.0, 75.0]);
    let before = cell(&s, "b2").h;
    s.pull(&foot(&s, 1, before), 20.0).unwrap();
    assert!((cell(&s, "b2").h - before - 20.0).abs() < 0.1);
    s.pull(&foot(&s, 1, before + 20.0), -500.0).unwrap();
    assert!((cell(&s, "b2").h - before).abs() < 0.1, "a row is as high as its text at least");
}

#[test]
fn a_line_goes_no_further_than_there_is_room() {
    // Three columns that are 75 points wide, and none can be less than 10.
    let s = nine();
    let table = s.layout().pages[0].cells(&[Area::Body]).next().unwrap().of.id;
    let line = |line, by| s.pulled(&Hold::Line { table, line }, by).map(|(by, wide)| (by.round(), wide.round()));
    assert_eq!(line(1, 30.0), Some((30.0, 105.0)));
    assert_eq!(line(1, 300.0), Some((65.0, 140.0)));
    assert_eq!(line(2, -300.0), Some((-65.0, 10.0)));
    assert_eq!(line(3, 300.0), Some((300.0, 375.0)));
    let c = cell(&s, "a2");
    let row = s.layout().table(table).unwrap().rows[1].id;
    let foot = |by| s.pulled(&Hold::Foot { table, row, height: c.h }, by).unwrap();
    assert_eq!(foot(20.0), (20.0, c.h + 20.0));
    assert_eq!(foot(-20.0), (0.0, c.h));
    assert_eq!(s.pulled(&Hold::Select(Unit::Row), 5.0), None);
}

#[test]
fn only_the_table_that_is_written_on_can_be_taken() {
    let mut s = open(&(table_of("a1 | b1") + &p("after")));
    s.enter_margin(0, false).unwrap();
    s.insert_table(2, 1).unwrap();
    s.input("h1").unwrap();
    s.leave_margin().unwrap();
    let (h, a) = (cell(&s, "h1"), cell(&s, "a1"));
    let line = |r: Rect| (r.right(), r.y + 6.0);
    assert!(spot(&s, line(h)).is_none() && spot(&s, line(a)).is_some());
    s.enter_margin(0, false).unwrap();
    assert!(spot(&s, line(h)).is_some() && spot(&s, line(a)).is_none());
}

#[test]
fn parts_of_a_table_are_selected_around_the_caret() {
    let around = |unit| {
        let mut s = nine();
        let at = write_doc::Pos { para: para(&s, "b2").id, at: 1 };
        s.select(at, at);
        s.select_cells(unit);
        (marked(&s), s.words_selected())
    };
    assert_eq!(around(Unit::Cell), ("1..2 1..2".into(), 1));
    assert_eq!(around(Unit::Row), ("1..2 0..3".into(), 3));
    assert_eq!(around(Unit::Column), ("0..3 1..2".into(), 3));
    assert_eq!(around(Unit::Table), ("0..3 0..3".into(), 9));
    // Around all of what is selected, and with cells that reach over others.
    let mut s = open(&(table_of("v:a | b1 / ^ | b2 / a3 | b3") + &p("after")));
    between(&mut s, "b1", "b2");
    s.select_cells(Unit::Row);
    assert_eq!(marked(&s), "0..2 0..2");
    let mut s = open(&(table_of("a1 | b1 / a2 | v:b / a3 | ^") + &p("after")));
    between(&mut s, "a1", "a1");
    s.select_cells(Unit::Table);
    assert_eq!(marked(&s), "0..3 0..2");
}

// --- Styles -------------------------------------------------------------------------------------

/// What is seen of the cells of the first table: the colour behind each, and `*` for bold text.
fn dressed(s: &Session) -> String {
    let (table, f) = (s.layout().pages[0].cells(&[Area::Body]).next().unwrap().of.clone(), &s.layout().formats);
    let group = s.snapshot().table(table.id).unwrap();
    let grid = Grid::of(group);
    let hex = |c: Option<Rgb>| c.map_or("-".to_string(), |c| format!("{:02X}{:02X}{:02X}", c.0, c.1, c.2));
    let whole = f.table(group);
    let formats = std::cell::RefCell::new(f.cells(group, &whole, (grid.rows.len(), grid.columns)));
    let cell = |r: usize, c: usize| {
        let format = formats.borrow_mut().of(grid.rows[r].cells[c].group, (r, c));
        let bold = f.run(f.default_style(), Some(&format.text), &Default::default()).bold;
        hex(table.rows[r].cells[c].shade) + if bold { "*" } else { "" }
    };
    let row = |r: usize| (0..grid.rows[r].cells.len()).map(|c| cell(r, c)).collect::<Vec<_>>().join(" ");
    (0..grid.rows.len()).map(row).collect::<Vec<_>>().join(" / ")
}

/// A part of the package.
fn file(s: &Session, name: &str) -> String {
    let p = write_doc::package::Package::read(&s.draft().save().unwrap()).unwrap();
    String::from_utf8(p.get(name).unwrap().to_vec()).unwrap()
}

#[test]
fn a_table_takes_a_style_that_word_knows() {
    let mut s = nine();
    between(&mut s, "a1", "c3");
    s.change_table(&TableChange::Style("Grid Table 4 Accent 1".into())).unwrap();
    // As Word defines it: white on the colour at the top, bands of a fifth of it, bold first column.
    let style = file(&s, "word/styles.xml");
    let from = style.find("w:styleId=\"GridTable4-Accent1\"").expect("the id that Word gives it");
    let style = &style[from..from + style[from..].find("</w:style>").unwrap()];
    for part in [
        "<w:name w:val=\"Grid Table 4 Accent 1\"/><w:basedOn w:val=\"TableNormal\"/><w:uiPriority w:val=\"49\"/>",
        "<w:tblStyleRowBandSize w:val=\"1\"/><w:tblStyleColBandSize w:val=\"1\"/><w:tblBorders>",
        "<w:tblStylePr w:type=\"firstRow\">",
        "<w:tblStylePr w:type=\"band1Horz\">",
    ] {
        assert!(style.contains(part), "{part} is not in {style}");
    }
    assert!(saved(&s).contains("<tblStyle val=\"GridTable4-Accent1\"/>"));
    let (color, light) = (dressed(&s).split('*').next().unwrap().to_string(), "CAD4F5");
    assert_eq!(dressed(&s), format!("{color}* {color}* {color}* / {light}* {light} {light} / -* - -"));
    // Taking another one replaces it, and only the ones in use are added.
    s.change_table(&TableChange::Style("Table Grid".into())).unwrap();
    assert_eq!(dressed(&s), "- - - / - - - / - - -");
    s.undo().unwrap();
    s.undo().unwrap();
    assert!(!file(&s, "word/styles.xml").contains("GridTable4"));
}

#[test]
fn a_style_shows_through_what_cells_had_of_their_own() {
    let mut s = nine();
    between(&mut s, "a1", "c3");
    s.change_table(&TableChange::Shade(Some(Paint::plain(Rgb(255, 0, 0))))).unwrap();
    s.change_table(&TableChange::Lines(Edge::All, None)).unwrap();
    s.align_cells(Align::Center, VAlign::Center).unwrap();
    s.change_table(&TableChange::Style("Grid Table 5 Dark Accent 2".into())).unwrap();
    let xml = saved(&s);
    assert!(!xml.contains("FF0000") && !xml.contains("tblBorders") && !xml.contains("tcBorders"), "{xml}");
    assert!(xml.contains("<vAlign val=\"center\"/>") && xml.contains("<jc val=\"center\"/>"), "{xml}");
}

#[test]
fn the_parts_of_a_table_stand_out_when_asked() {
    let mut s = nine();
    between(&mut s, "a1", "c3");
    s.change_table(&TableChange::Style("Grid Table 4 Accent 1".into())).unwrap();
    let look = s.table_look().unwrap();
    assert_eq!(look.style.as_deref(), Some("Grid Table 4 Accent 1"));
    let usual = Parts { header: true, rows: true, first: true, ..Parts::default() };
    assert_eq!(look.parts, usual);
    let mut with = |parts: Parts| {
        s.change_table(&TableChange::Parts(parts)).unwrap();
        assert_eq!(s.table_look().unwrap().parts, parts);
        dressed(&s)
    };
    assert_eq!(with(Parts::default()), "- - - / - - - / - - -");
    assert_eq!(with(Parts { rows: true, ..Parts::default() }), "CAD4F5 CAD4F5 CAD4F5 / - - - / CAD4F5 CAD4F5 CAD4F5");
    assert_eq!(
        with(Parts { columns: true, ..Parts::default() }),
        "CAD4F5 - CAD4F5 / CAD4F5 - CAD4F5 / CAD4F5 - CAD4F5"
    );
    assert_eq!(with(Parts { total: true, last: true, ..Parts::default() }), "- - -* / - - -* / -* -* -*");
    let xml = saved(&s);
    let look = "<tblLook val=\"0740\" firstRow=\"0\" lastRow=\"1\" firstColumn=\"0\" lastColumn=\"1\" noHBand=\"1\" noVBand=\"1\"/>";
    assert!(xml.contains(look), "{xml}");
}

#[test]
fn styles_for_tables_are_offered_with_a_sample() {
    let mut s = nine();
    between(&mut s, "a1", "c3");
    let all = s.table_styles(Parts { header: true, rows: true, first: true, ..Parts::default() });
    let count = |g: StyleGroup| all.iter().filter(|t| t.group == g).count();
    // Seven plain ones, and seven with lines around all cells and seven without, in seven colours each.
    assert_eq!(
        (count(StyleGroup::Own), count(StyleGroup::Plain), count(StyleGroup::Grid), count(StyleGroup::List)),
        (0, 7, 49, 49)
    );
    let find = |name: &str| all.iter().find(|t| t.shown == name).unwrap_or_else(|| panic!("no {name}"));
    let four = find("Grid Table 4 - Accent 1");
    assert_eq!(four.name, "Grid Table 4 Accent 1");
    let first = &four.sample[0][0];
    assert!(first.bold && first.shade.is_some() && first.ink == Some(Rgb(255, 255, 255)), "{first:?}");
    assert_eq!(four.sample[1][1].shade, Some(Rgb(0xCA, 0xD4, 0xF5)));
    assert_eq!(four.sample[2][1].shade, None);
    let lines = |name: &str| {
        let Edges { top, left, bottom, right } = find(name).sample[2][2].borders;
        [top, left, bottom, right].map(|b| b.is_some())
    };
    assert_eq!((lines("Table Grid"), lines("Plain Table 4")), ([true; 4], [false; 4]));
    // The one in use is marked, and what the document has itself comes first.
    s.change_table(&TableChange::Style("Grid Table 4 Accent 1".into())).unwrap();
    assert_eq!(s.table_look().unwrap().style.as_deref(), Some(&*four.name));
}

// --- What files have in them ----------------------------------------------------------------------

/// A table with these rows, each with what it says about itself and its cells. A cell is 75 points wide.
fn rows_with(table: &str, columns: usize, rows: &[(&str, &[&str])]) -> String {
    let cell = |t: &&str| format!("<w:tc><w:tcPr><w:tcW w:w=\"1500\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>", p(t));
    let row = |(props, cells): &(&str, &[&str])| {
        format!("<w:tr><w:trPr>{props}</w:trPr>{}</w:tr>", cells.iter().map(cell).collect::<String>())
    };
    let grid = "<w:gridCol w:w=\"1500\"/>".repeat(columns);
    let rows: String = rows.iter().map(row).collect();
    format!("<w:tbl><w:tblPr>{table}</w:tblPr><w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl>")
}

#[test]
fn a_row_can_be_pulled_below_one_that_someone_deleted() {
    let gone = "<w:del w:id=\"1\" w:author=\"A\"/>";
    let rows: [(&str, &[&str]); 3] = [(gone, &["a1", "b1"]), ("", &["a2", "b2"]), ("", &["a3", "b3"])];
    let mut s = open(&(p("before") + &rows_with("", 2, &rows) + &p("after")));
    between(&mut s, "a2", "a2");
    let b2 = cell(&s, "b2");
    let hold = spot(&s, (b2.x + 20.0, b2.bottom())).unwrap();
    assert_eq!(s.pulled(&hold, 20.0), Some((20.0, b2.h + 20.0)));
    s.pull(&hold, 20.0).unwrap();
    assert!((cell(&s, "b2").h - b2.h - 20.0).abs() < 0.1, "{:?}", heights(&s));
    assert!((cell(&s, "b3").h - b2.h).abs() < 0.1, "{:?}", heights(&s));
}

#[test]
fn a_row_with_a_height_of_its_own_keeps_it_when_pulled() {
    let exact = "<w:trHeight w:val=\"600\" w:hRule=\"exact\"/>";
    let mut s = open(&(p("before") + &rows_with("", 1, &[(exact, &["a1"]), ("", &["a2"])])));
    between(&mut s, "a1", "a1");
    let a1 = cell(&s, "a1");
    let hold = spot(&s, (a1.x + 20.0, a1.bottom())).unwrap();
    s.pull(&hold, 10.0).unwrap();
    assert!(saved(&s).contains("<trHeight val=\"800\" hRule=\"exact\"/>"), "{}", saved(&s));
}

#[test]
fn a_table_with_text_around_it_moves_too() {
    let place = "<w:tblpPr w:horzAnchor=\"margin\" w:vertAnchor=\"text\" w:tblpX=\"700\" w:tblpY=\"100\"/>";
    let mut s = open(&(p("before") + &rows_with(place, 2, &[("", &["a1", "b1"])]) + &p("after")));
    between(&mut s, "a1", "a1");
    let x = |s: &Session| cell(s, "a1").x - 72.0;
    assert!((x(&s) - 35.0).abs() < 0.1, "{}", x(&s));
    change(&mut s, TableChange::Place(Align::Right));
    let xml = saved(&s);
    assert!(xml.contains("tblpXSpec=\"right\"") && !xml.contains("tblpX=") && xml.contains("tblpY=\"100\""), "{xml}");
    assert!((x(&s) - (451.3 - 150.0)).abs() < 0.1, "{}", x(&s));
}

#[test]
fn lines_with_names_for_both_directions_can_be_changed() {
    // Newer files call the left side the start.
    let borders =
        "<w:tblBorders><w:start w:val=\"single\" w:sz=\"24\"/><w:end w:val=\"single\" w:sz=\"24\"/></w:tblBorders>";
    let mut s = open(&(p("before") + &rows_with(borders, 2, &[("", &["a1", "b1"])]) + &p("after")));
    between(&mut s, "a1", "b1");
    assert_eq!([lines(&s, "a1"), lines(&s, "b1")], ["- - - 3", "- 3 - -"]);
    change(&mut s, TableChange::Lines(Edge::Left, None));
    assert_eq!([lines(&s, "a1"), lines(&s, "b1")], ["- - - -", "- 3 - -"]);
}

#[test]
fn rows_that_begin_further_in_stay_so() {
    let (before, after) =
        ("<w:gridBefore w:val=\"1\"/><w:wBefore w:w=\"1500\" w:type=\"dxa\"/>", "<w:gridAfter w:val=\"1\"/>");
    let rows: [(&str, &[&str]); 3] = [("", &["a1", "b1", "c1"]), (before, &["b2", "c2"]), (after, &["a3", "b3"])];
    let body = p("before") + &rows_with("", 3, &rows) + &p("after");
    let changed = |at: &str, change: TableChange| {
        let mut s = open(&body);
        between(&mut s, at, at);
        s.change_table(&change).unwrap();
        s
    };
    let sides = |s: &Session| {
        let snap = s.snapshot().clone();
        let table = snap.body().blocks.iter().find_map(|b| match b {
            write_doc::model::Block::Group(g) => Some(g.clone()),
            _ => None,
        });
        let grid = Grid::of(table.as_ref().unwrap());
        let row = |r: &write_doc::table::GridRow| {
            let c = r.cells.iter().map(|c| format!("{}-{}", c.columns.start, c.columns.end));
            c.collect::<Vec<_>>().join(" ")
        };
        (grid.columns, grid.rows.iter().map(row).collect::<Vec<_>>().join(" / "))
    };
    assert_eq!(sides(&open(&body)), (3, "0-1 1-2 2-3 / 1-2 2-3 / 0-1 1-2".into()));
    // The first column goes, and the rows that had nothing there move along.
    let s = changed("a1", TableChange::DeleteColumns);
    assert_eq!(sides(&s), (2, "0-1 1-2 / 0-1 1-2 / 0-1".into()));
    assert!(!saved(&s).contains("gridBefore") && !saved(&s).contains("wBefore"), "{}", saved(&s));
    // A new row looks like the one beside it.
    let s = changed("b2", TableChange::InsertRows { after: true });
    assert_eq!(sides(&s), (3, "0-1 1-2 2-3 / 1-2 2-3 / 1-2 2-3 / 0-1 1-2".into()));
    // What the others have to the left of a new column stays empty.
    let s = changed("b1", TableChange::InsertColumns { after: false });
    assert_eq!(sides(&s).0, 4);
    assert_eq!(blocks(&s)[1].matches('|').count(), "[a1 |  | b1 | c1 /  | b2 | c2 / a3 |  | b3]".matches('|').count());
}

// --- Merged cells beside what is selected -------------------------------------------------------

/// A document with this table and with these cells selected.
fn with(rows: &str, (from, to): (&str, &str)) -> Session {
    let mut s = open(&(p("before") + &table_of(rows) + &p("after")));
    between(&mut s, from, to);
    s
}

#[test]
fn what_is_new_is_selected_without_the_merged_cells_beside_it() {
    let (right, below) = (TableChange::InsertColumns { after: true }, TableChange::InsertRows { after: true });
    let title = "3:t / a | b | c / d | e | f";
    let mut s = with(title, ("b", "b"));
    change(&mut s, right.clone());
    assert_eq!((&*blocks(&s)[1], &*marked(&s)), ("[4:t / a | b |  | c / d | e |  | f]", "1..3 2..3"));
    change(&mut s, right);
    assert_eq!((&*blocks(&s)[1], &*marked(&s)), ("[5:t / a | b |  |  | c / d | e |  |  | f]", "1..3 3..4"));
    change(&mut s, TableChange::DeleteColumns);
    assert_eq!((&*blocks(&s)[1], &*marked(&s)), ("[4:t / a | b |  | c / d | e |  | f]", "1..2 3..4"));
    let side = "v:t | a | b / ^ | c | d / ^ | e | f";
    let mut s = with(side, ("a", "a"));
    change(&mut s, below.clone());
    assert_eq!((&*blocks(&s)[1], &*marked(&s)), ("[v:t | a | b / ^ |  |  / ^ | c | d / ^ | e | f]", "1..2 1..3"));
    change(&mut s, below);
    assert_eq!(marked(&s), "2..3 1..3");
    change(&mut s, TableChange::DeleteRows);
    change(&mut s, TableChange::DeleteRows);
    assert_eq!((&*blocks(&s)[1], &*marked(&s)), ("[v:t | a | b / ^ |  |  / ^ | e | f]", "2..3 1..2"));
}

#[test]
fn rows_and_columns_beside_merged_cells_go_alone() {
    let mut s = with("3:t / a | b | c / d | e | f", ("b", "b"));
    s.select_cells(Unit::Column);
    assert_eq!(marked(&s), "1..3 1..2");
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s)[1], "[2:t / a | c / d | f]");
    let mut s = with("v:t | a | b / ^ | c | d / ^ | e | f", ("c", "c"));
    s.select_cells(Unit::Row);
    assert_eq!(marked(&s), "1..2 1..3");
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s)[1], "[v:t | a | b / ^ | e | f]");
    // With the merged cell itself it is all that it reaches over.
    between(&mut s, "t", "t");
    s.select_cells(Unit::Row);
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s), ["before", "after"]);
}

#[test]
fn a_table_whose_first_row_begins_further_in_is_selected_whole() {
    let before = "<w:gridBefore w:val=\"1\"/>";
    let rows: [(&str, &[&str]); 2] = [(before, &["b1", "c1"]), ("", &["a2", "b2", "c2"])];
    let body = p("before") + &rows_with("", 3, &rows) + &p("after");
    let mut s = open(&body);
    between(&mut s, "c1", "c1");
    s.select_cells(Unit::Table);
    assert_eq!(marked(&s), "0..2 0..3");
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s), ["before", "after"]);
    let mut s = open(&body);
    between(&mut s, "c1", "c1");
    s.select_cells(Unit::Row);
    assert_eq!(marked(&s), "0..1 1..3");
    s.erase(Left).unwrap();
    assert_eq!(blocks(&s)[1], "[a2 | b2 | c2]");
    // A new row begins where the last one does, with the caret in its first cell.
    let rows: [(&str, &[&str]); 2] = [("", &["a1", "b1", "c1"]), (before, &["b2", "c2"])];
    let mut s = open(&(p("before") + &rows_with("", 3, &rows) + &p("after")));
    between(&mut s, "c2", "c2");
    s.tab(false).unwrap();
    s.input("x").unwrap();
    assert_eq!(blocks(&s)[1], "[a1 | b1 | c1 / b2 | c2 / x | ]");
}

#[test]
fn typing_over_cells_clears_empty_ones_too() {
    let mut s = open(&(p("before") + &table_of("a1 | b1 / a2 | ") + &p("after")));
    let empty = s.snapshot().body().paras()[4].id;
    let (a1, before) = (para(&s, "a1").id, para(&s, "before").id);
    s.select(write_doc::Pos { para: a1, at: 0 }, write_doc::Pos { para: empty, at: 0 });
    s.input("x").unwrap();
    assert_eq!(blocks(&s)[1], "[x |  /  | ]");
    s.undo().unwrap();
    // From the text above it takes the row, as it shows.
    s.select(write_doc::Pos { para: before, at: 3 }, write_doc::Pos { para: empty, at: 0 });
    s.input("x").unwrap();
    assert_eq!(blocks(&s), ["befx", "after"]);
}

#[test]
fn pasted_rows_leave_a_merged_cell_beside_them_alone() {
    let mut s = with("v:a | b1 / ^ | b2 / c | d", ("c", "d"));
    let clip = s.copy().unwrap();
    between(&mut s, "b2", "b2");
    s.go(Left, false);
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[1], "[a | b1 / c | d /  | b2 / c | d]");
}

#[test]
fn copied_cells_stay_merged() {
    let mut s = with("2:t | u / a | b | c / d | e | f", ("t", "u"));
    let clip = s.copy().unwrap();
    between(&mut s, "d", "d");
    s.go(Left, false);
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[1], "[2:t | u / a | b | c / 2:t | u / d | e | f]");
    // Over other cells too, whose text goes.
    between(&mut s, "a", "c");
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[1], "[2:t | u / 2:t | u / 2:t | u / d | e | f]");
    let mut s = with("v:t | u / ^ | b / c | d / e | f", ("t", "b"));
    let clip = s.copy().unwrap();
    between(&mut s, "c", "f");
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[1], "[v:t | u / ^ | b / v:t | u / ^ | b]");
    // Also when nothing of a row is left but the rest of merged cells.
    let mut s = with("v:t | v:u / ^ | ^ / c | d / e | f", ("t", "u"));
    let clip = s.copy().unwrap();
    between(&mut s, "c", "f");
    s.paste(&clip).unwrap();
    assert_eq!(blocks(&s)[1], "[v:t | v:u / ^ | ^ / v:t | v:u / ^ | ^]");
    s.input("x").unwrap();
    assert_eq!(blocks(&s)[1], "[v:t | v:u / ^ | ^ / v:t | v:ux / ^ | ^]");
}

// --- Other ways of writing tables ---------------------------------------------------------------

#[test]
fn a_table_from_right_to_left_has_its_sides_the_other_way_round() {
    let rows: [(&str, &[&str]); 2] = [("", &["a1", "b1", "c1"]), ("", &["a2", "b2", "c2"])];
    let body = p("before") + &rows_with("<w:bidiVisual/>", 3, &rows) + &p("after");
    let mut s = open(&body);
    between(&mut s, "b1", "b1");
    let (a, b, c) = (cell(&s, "a1"), cell(&s, "b1"), cell(&s, "c1"));
    assert!(c.x < b.x && b.x < a.x);
    // The line goes with the mouse, and both cells beside it change.
    let hold = spot(&s, (b.right(), b.y + 3.0)).unwrap();
    assert_eq!(s.pulled(&hold, 20.0), Some((20.0, 55.0)));
    s.pull(&hold, 20.0).unwrap();
    let (a, b) = (cell(&s, "a1"), cell(&s, "b1"));
    assert!((a.w - 55.0).abs() < 0.2 && (b.w - 95.0).abs() < 0.2, "{a:?} {b:?}");
    s.undo().unwrap();
    // The outer line on the left is the last one.
    let hold = spot(&s, (c.x, c.y + 3.0)).unwrap();
    assert_eq!(s.pulled(&hold, -20.0), Some((-20.0, 95.0)));
    // To the right of a column is before it.
    change(&mut s, TableChange::InsertColumns { after: true });
    assert_eq!(blocks(&s)[1], "[a1 |  | b1 | c1 / a2 |  | b2 | c2]");
    s.undo().unwrap();
    change(&mut s, TableChange::InsertColumns { after: false });
    assert_eq!(blocks(&s)[1], "[a1 | b1 |  | c1 / a2 | b2 |  | c2]");
    s.undo().unwrap();
    between(&mut s, "b1", "b1");
    change(&mut s, TableChange::Lines(Edge::Left, Some(Line { style: LineStyle::Single, width: 1.0, color: None })));
    // Files call the side where the row begins the left one.
    assert_eq!([lines(&s, "a1"), lines(&s, "b1"), lines(&s, "c1")], ["- - - -", "- 1 - -", "- - - 1"]);
}

#[test]
fn columns_that_no_cell_uses_do_not_count() {
    let table = rows_with("", 4, &[("", &["a1", "b1"]), ("", &["a2", "b2"])])
        .replace("gridCol w:w=\"1500\"", "gridCol w:w=\"500\"");
    let mut s = open(&(p("before") + &table + &p("after")));
    between(&mut s, "a1", "a1");
    let (a, b) = (cell(&s, "a1"), cell(&s, "b1"));
    let hold = spot(&s, (a.right(), a.y + 3.0)).unwrap();
    s.pull(&hold, 5.0).unwrap();
    let now = (cell(&s, "a1").w, cell(&s, "b1").w);
    assert!((now.0 - a.w - 5.0).abs() < 0.2 && (now.1 - b.w + 5.0).abs() < 0.2, "{a:?} {b:?} {now:?}");
    // The last line that shows can go as far as one likes.
    let b = cell(&s, "b1");
    let hold = spot(&s, (b.right(), b.y + 3.0)).unwrap();
    assert_eq!(s.pulled(&hold, 90.0).map(|p| p.0), Some(90.0));
}

#[test]
fn the_height_of_a_row_is_told_without_its_line() {
    let borders =
        "<w:tblBorders><w:top w:val=\"single\" w:sz=\"8\"/><w:insideH w:val=\"single\" w:sz=\"8\"/></w:tblBorders>";
    let rows: [(&str, &[&str]); 3] = [("", &["a1"]), ("", &["a2"]), ("", &["a3"])];
    let mut s = open(&(p("before") + &rows_with(borders, 1, &rows) + &p("after")));
    between(&mut s, "a1", "a3");
    change(&mut s, TableChange::RowHeight(RowHeight::AtLeast(30.0)));
    assert_eq!(s.table_look().unwrap().height, Some(30.0));
    change(&mut s, TableChange::ShareRows);
    change(&mut s, TableChange::ShareRows);
    assert_eq!(s.table_look().unwrap().height, Some(30.0));
    // Pulled down by ten points, it is ten points higher.
    let a1 = cell(&s, "a1");
    let hold = spot(&s, (a1.x + 20.0, a1.bottom())).unwrap();
    assert_eq!(s.pulled(&hold, 10.0), Some((10.0, 40.0)));
    s.pull(&hold, 10.0).unwrap();
    assert_eq!((cell(&s, "a1").h * 10.0).round() / 10.0, ((a1.h + 10.0) * 10.0).round() / 10.0);
    change(&mut s, TableChange::RowHeight(RowHeight::Exact(25.0)));
    assert_eq!(s.table_look().unwrap().height, Some(25.0));
}

/// The room above and below the text comes on top of the height that a file gives a row.
#[test]
fn the_height_of_a_row_is_told_without_the_room_around_its_text() {
    let pad = "<w:tblCellMar><w:top w:w=\"100\" w:type=\"dxa\"/><w:bottom w:w=\"60\" w:type=\"dxa\"/></w:tblCellMar>";
    let mut s = open(&(p("before") + &rows_with(pad, 1, &[("", &["a1"]), ("", &["a2"])]) + &p("after")));
    between(&mut s, "a1", "a2");
    change(&mut s, TableChange::RowHeight(RowHeight::AtLeast(30.0)));
    assert_eq!(cell(&s, "a1").h, 38.0);
    assert_eq!(s.table_look().unwrap().height, Some(30.0));
    change(&mut s, TableChange::ShareRows);
    assert_eq!(cell(&s, "a1").h, 38.0);
    let a1 = cell(&s, "a1");
    let hold = spot(&s, (a1.x + 20.0, a1.bottom())).unwrap();
    s.pull(&hold, 10.0).unwrap();
    assert_eq!(cell(&s, "a1").h, 48.0);
    // It does not get lower than its text.
    let a1 = cell(&s, "a1");
    let hold = spot(&s, (a1.x + 20.0, a1.bottom())).unwrap();
    let (by, to) = s.pulled(&hold, -100.0).unwrap();
    assert_eq!((by, to), (to - 40.0, to));
    s.pull(&hold, by).unwrap();
    assert!((cell(&s, "a1").h - to - 8.0).abs() < 0.1 && to > 10.0, "{} {to}", cell(&s, "a1").h);
}

#[test]
fn rows_that_someone_deleted_are_passed_over() {
    let gone = "<w:del w:id=\"1\" w:author=\"A\"/>";
    let rows: [(&str, &[&str]); 4] =
        [("", &["a1", "b1"]), (gone, &["a2", "b2"]), ("", &["a3", "b3"]), (gone, &["a4", "b4"])];
    let mut s = open(&(p("before") + &rows_with("", 2, &rows) + &p("after")));
    between(&mut s, "b1", "b1");
    s.tab(false).unwrap();
    assert_eq!(s.copy().unwrap().text(), "a3");
    s.tab(true).unwrap();
    assert_eq!(s.copy().unwrap().text(), "b1");
    change(&mut s, TableChange::DeleteRows);
    assert_eq!(marked(&s), "1..2 0..1");
    // After the last one that shows comes a new one.
    between(&mut s, "b3", "b3");
    s.tab(false).unwrap();
    s.input("x").unwrap();
    assert_eq!(blocks(&s)[1], "[a2 | b2 / a3 | b3 / x |  / a4 | b4]");
    // A table of which nothing would show is gone.
    between(&mut s, "a3", "x");
    change(&mut s, TableChange::DeleteRows);
    assert_eq!(blocks(&s), ["before", "after"]);
}

#[test]
fn the_width_of_a_merged_cell_is_that_of_the_cell() {
    let mut s = with("2:t | u / a | b | c", ("t", "t"));
    assert_eq!(s.table_look().unwrap().width, Some(150.0));
    change(&mut s, TableChange::ColumnWidth(200.0));
    assert_eq!((shown(&s), s.table_look().unwrap().width), (vec![100.0, 100.0, 75.0], Some(200.0)));
    // Several cells next to each other get it each.
    between(&mut s, "a", "b");
    change(&mut s, TableChange::ColumnWidth(60.0));
    assert_eq!(shown(&s), [60.0, 60.0, 75.0]);
}

#[test]
fn a_wrapper_goes_with_the_only_row_in_it() {
    let table = table_of("a1 | b1 / a2 | b2");
    let at = table.find("<w:tr>").unwrap();
    let end = table.find("</w:tr>").unwrap() + 7;
    let wrapped = format!(
        "{}<w:sdt><w:sdtPr/><w:sdtContent>{}</w:sdtContent></w:sdt>{}",
        &table[..at],
        &table[at..end],
        &table[end..]
    );
    let mut s = open(&(p("before") + &wrapped + &p("after")));
    between(&mut s, "a1", "a1");
    change(&mut s, TableChange::DeleteRows);
    assert!(!saved(&s).contains("sdt"), "{}", saved(&s));
    assert_eq!(blocks(&s)[1], "[a2 | b2]");
}

#[test]
fn a_press_beside_a_table_in_a_cell_finds_text() {
    // The text of the outer cell comes only after a table that ends on the next page.
    let rows: Vec<String> = (0..80).map(|i| format!("n{i}")).collect();
    let inner = table_of(&rows.join(" / "));
    let outer = table_of("a1 | b1").replace(&p("a1"), &(inner + &p("own")));
    let s = open(&(p("before") + &outer + &p("after")));
    let page = &s.layout().pages[0];
    let c = page.cells(&[Area::Body]).find(|c| c.row == 0 && c.rect.w > 74.0).unwrap().rect;
    let (x, y) = (c.right() - 2.0, c.y + 100.0);
    assert!(s.layout().hit(0, x, y, &[Area::Body]).is_some());
}
