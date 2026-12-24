//! Tables in the window: putting them in, taking hold of them with the mouse, and changing them.
mod util;
use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext, point, px, size};
use util::*;
use write_app::window::Tab;
use write_doc::table::CellRange;
use write_layout::{Area, CellAt, Rect, What};

fn tab(app: &mut App) -> Tab {
    app.shell.read_with(&app.cx, |s, _| s.tab()).unwrap()
}

/// How many rows, cells and columns there are in the saved text.
fn counted(app: &mut App) -> (usize, usize, usize) {
    let xml = app.xml();
    let n = |what: &str| xml.matches(what).count();
    (n("<tr>") + n("<tr "), n("<tc>"), n("<gridCol "))
}

/// A document with a table that has a letter and a number in each cell, and the caret in the first.
fn with_table(cx: &mut TestAppContext, rows: usize, columns: usize) -> App {
    let mut app = start(None, cx);
    app.typed("Tides");
    app.keys("enter");
    app.tap("Insert tab");
    app.tap("Table");
    app.tap(Box::leak(format!("{columns} × {rows} Table").into_boxed_str()));
    for row in 1..=rows {
        for column in 0..columns {
            if (row, column) != (1, 0) {
                app.keys("tab");
            }
            app.typed(&format!("{}{row}", char::from(b'a' + column as u8)));
        }
    }
    app.keys("ctrl-home down");
    app
}

/// The cells that are selected, or the one with the caret, by rows and columns.
fn marked(app: &mut App) -> String {
    match app.session(|s| s.cells()) {
        Some(CellRange { rows, columns, .. }) => format!("{rows:?} {columns:?}"),
        None => "none".into(),
    }
}

/// Where the cell with this text is on the page.
fn cell(app: &mut App, text: &str) -> Rect {
    app.session(|s| {
        let on = &s.layout().pages[0];
        let holds = |c: &&CellAt| {
            let within = |i: &write_layout::Placed| match &i.what {
                What::Text { para, .. } => i.cell == c.id() && para.para.plain() == text,
                _ => false,
            };
            on.items.iter().any(within)
        };
        on.cells(&[Area::Body]).find(holds).unwrap_or_else(|| panic!("no cell with {text}")).rect
    })
}

/// A place on the first page in the window.
fn at(app: &mut App, x: f32, y: f32) -> Point<Pixels> {
    app.desk(|d| d.in_window(0, x, y))
}

fn pull(app: &mut App, from: (f32, f32), to: (f32, f32)) {
    let (from, to) = (at(app, from.0, from.1), at(app, to.0, to.1));
    app.cx.simulate_mouse_move(from, None, Modifiers::none());
    app.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    let middle = point((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    app.cx.simulate_mouse_move(middle, MouseButton::Left, Modifiers::none());
    app.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
}

fn let_go(app: &mut App) {
    app.cx.simulate_mouse_up(point(px(0.0), px(0.0)), MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn a_table_is_chosen_by_its_size(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Tides");
    app.keys("enter");
    app.tap("Insert tab");
    app.tap("Table");
    app.tap("3 × 2 Table");
    assert_eq!(counted(&mut app), (2, 6, 3));
    // What can be done with it is there at once, and the caret is in its first cell.
    assert_eq!((tab(&mut app), &*marked(&mut app)), (Tab::TableDesign, "0..1 0..1"));
    app.typed("Ebb");
    assert!(app.xml().contains("<t>Ebb</t></r></p></tc>"), "{}", app.xml());
    // Outside of it the tabs for tables go.
    app.keys("ctrl-home");
    assert_eq!(tab(&mut app), Tab::Insert);
    assert!(!app.shows("Table Design tab") && !app.shows("Table Layout tab"));
    app.keys("down");
    assert!(app.shows("Table Design tab") && app.shows("Table Layout tab"));
    assert_eq!(tab(&mut app), Tab::Insert, "the tab stays until it is asked for");
}

#[gpui::test]
fn the_keys_choose_the_size_too(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.keys("alt-n t");
    assert!(app.shows("“Insert a Table”"));
    // The first press leads into the squares, and each further one makes the table larger.
    app.keys("down right right down");
    assert!(app.shows("“3 × 2 Table”"));
    app.press("enter");
    app.cx.run_until_parked();
    assert_eq!(counted(&mut app), (2, 6, 3));
}

#[gpui::test]
fn a_larger_table_comes_from_a_dialog(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.tap("Insert tab");
    app.tap("Table");
    app.tap("Insert Table…");
    // The first box has the focus.
    app.keys("ctrl-a");
    app.typed("12");
    app.keys("tab ctrl-a");
    app.typed("14");
    app.tap("Done");
    assert_eq!(counted(&mut app), (14, 168, 12));
    assert_eq!(tab(&mut app), Tab::TableDesign);
    // One step back takes it away again.
    app.keys("ctrl-z");
    assert_eq!(counted(&mut app), (0, 0, 0));
    app.tap("Insert tab");
    app.tap("Table");
    app.tap("Insert Table…");
    app.keys("ctrl-a");
    app.typed("64");
    app.tap("Done");
    assert!(app.shows("Cancel"), "more columns than a table can have");
    // Nor can there be a table without a number of them.
    app.keys("ctrl-a backspace");
    app.tap("Done");
    assert!(app.shows("Cancel"), "no number of columns");
    app.keys("escape");
    assert_eq!(counted(&mut app), (0, 0, 0));
}

/// The widths of the columns in the saved text, in twentieths of a point.
fn widths(app: &mut App) -> Vec<i32> {
    let xml = app.xml();
    let after = |s: &str| s.split('"').next().unwrap().parse().unwrap();
    xml.split("<gridCol w=\"").skip(1).map(after).collect()
}

#[gpui::test]
fn the_mouse_selects_cells_rows_and_columns(cx: &mut TestAppContext) {
    let mut app = with_table(cx, 3, 3);
    let (a1, b2, c3) = (cell(&mut app, "a1"), cell(&mut app, "b2"), cell(&mut app, "c3"));
    pull(&mut app, a1.middle(), b2.middle());
    assert_eq!(marked(&mut app), "0..2 0..2");
    let_go(&mut app);
    let none = Modifiers::none();
    // Just above the second column, and left of the third row.
    let above = at(&mut app, b2.middle().0, a1.y - 3.0);
    app.click(above, MouseButton::Left, 1, none);
    assert_eq!(marked(&mut app), "0..3 1..2");
    let beside = at(&mut app, a1.x - 8.0, c3.middle().1);
    app.click(beside, MouseButton::Left, 1, none);
    assert_eq!(marked(&mut app), "2..3 0..3");
    // Pulled over more of them, there are more.
    pull(&mut app, (b2.middle().0, a1.y - 3.0), (c3.middle().0, a1.y - 3.0));
    let_go(&mut app);
    assert_eq!(marked(&mut app), "0..3 1..3");
    // Their text goes at once.
    app.keys("delete");
    assert_eq!(app.text(), "Tides\na1\n\n\na2\n\n\na3\n\n\n");
}

#[gpui::test]
fn lines_are_pulled_with_the_mouse(cx: &mut TestAppContext) {
    let mut app = with_table(cx, 2, 3);
    let (had, b1) = (widths(&mut app), cell(&mut app, "b1"));
    let line = (b1.x, b1.middle().1);
    pull(&mut app, line, (line.0 + 30.0, line.1 + 4.0));
    assert!(app.shows("size"), "how wide the column gets");
    assert_eq!(widths(&mut app), had, "nothing is changed before the line is let go");
    let_go(&mut app);
    assert!(!app.shows("size"));
    let now = widths(&mut app);
    assert!((now[0] - had[0] - 600).abs() < 8 && (now[1] - had[1] + 600).abs() < 8, "{had:?} {now:?}");
    assert_eq!(now[2], had[2]);
    app.keys("ctrl-z");
    assert_eq!(widths(&mut app), had);

    // The keys take it back while it is held.
    pull(&mut app, line, (line.0 - 30.0, line.1));
    app.keys("escape");
    let_go(&mut app);
    assert_eq!(widths(&mut app), had);

    // The line below a row makes it higher.
    let a1 = cell(&mut app, "a1");
    pull(&mut app, (a1.middle().0, a1.bottom()), (a1.middle().0, a1.bottom() + 20.0));
    let_go(&mut app);
    let high = cell(&mut app, "a1").h;
    assert!((high - a1.h - 20.0).abs() < 1.0, "{} {high}", a1.h);

    // A press that goes nowhere is one for the text.
    app.keys("ctrl-home");
    let on = at(&mut app, line.0 + 1.0, line.1);
    app.click(on, MouseButton::Left, 1, Modifiers::none());
    assert_eq!(marked(&mut app), "0..1 1..2");
}

#[gpui::test]
fn the_other_button_lists_what_can_be_done(cx: &mut TestAppContext) {
    let mut app = with_table(cx, 2, 2);
    let choose = |app: &mut App, from: &str, name: &'static str| {
        let (x, y) = cell(app, from).middle();
        let on = at(app, x, y);
        app.click(on, MouseButton::Right, 1, Modifiers::none());
        app.cx.run_until_parked();
        app.tap(name);
    };
    choose(&mut app, "a2", "Insert Row Above");
    assert_eq!((counted(&mut app), &*marked(&mut app)), ((3, 6, 2), "1..2 0..2"));
    choose(&mut app, "a2", "Insert Row Below");
    choose(&mut app, "b1", "Insert Column to the Left");
    choose(&mut app, "b1", "Insert Column to the Right");
    assert_eq!(counted(&mut app), (4, 16, 4));
    choose(&mut app, "b2", "Delete Columns");
    choose(&mut app, "a2", "Delete Rows");
    assert_eq!(counted(&mut app), (3, 9, 3));
    choose(&mut app, "a1", "Split Cells…");
    app.tap("Done");
    assert_eq!(counted(&mut app), (3, 10, 4));
    // Several cells can be made one instead.
    let (a1, below) = (cell(&mut app, "a1"), 10.0);
    pull(&mut app, a1.middle(), (a1.middle().0, a1.bottom() + below));
    let_go(&mut app);
    choose(&mut app, "a1", "Merge Cells");
    assert!(app.xml().contains("<vMerge val=\"restart\"/>"), "{}", app.xml());
    choose(&mut app, "a1", "Delete Table");
    assert_eq!(counted(&mut app), (0, 0, 0));
    assert_eq!(app.text(), "Tides\n");
}

#[gpui::test]
fn a_page_begins_with_a_row(cx: &mut TestAppContext) {
    let mut app = with_table(cx, 3, 2);
    app.keys("down");
    app.tap("Insert tab");
    app.tap("Blank Page");
    assert_eq!(app.session(|s| s.layout().pages.len()), 1, "there is no whole page in a table");
    app.tap("Page Break");
    let (pages, tables) = (app.session(|s| s.layout().pages.len()), app.xml().matches("<tbl>").count());
    assert_eq!((pages, tables), (2, 2));
}

#[gpui::test]
fn the_keys_lead_through_all_styles(cx: &mut TestAppContext) {
    let mut app = with_table(cx, 2, 2);
    // The styles of one kind alone are higher than this window.
    app.cx.simulate_resize(size(px(1200.0), px(400.0)));
    app.keys("alt-j t s");
    let inside = |app: &mut App, name: &'static str| {
        let (list, one) = (app.place("menu"), app.place(name));
        list.contains(&one.origin) && list.contains(&one.bottom_right())
    };
    assert!(inside(&mut app, "Table Grid Light") && !inside(&mut app, "List Table 7 Colorful"));
    // The first press leads to the style that there is now, and up from the first row to the last one.
    app.keys("down");
    assert!(app.shows("“Table Grid”"));
    app.keys("up");
    assert!(inside(&mut app, "List Table 7 Colorful") && app.shows("“List Table 7 Colorful”"));
    app.keys("up up up up up up up");
    assert!(inside(&mut app, "Grid Table 7 Colorful"));
    app.keys("down right");
    app.press("enter");
    app.cx.run_until_parked();
    assert!(app.xml().contains("<tblStyle val=\"ListTable1Light-Accent1\"/>"), "{}", app.xml());
    // The list opens at the style that there is now.
    app.tap("All Table Styles");
    app.cx.run_until_parked();
    assert!(inside(&mut app, "List Table 1 Light - Accent 1") && !inside(&mut app, "Table Grid Light"));
    app.keys("right");
    assert!(app.shows("“List Table 1 Light - Accent 1”"));
    // What the mouse is on is named too.
    let there = app.place("List Table 1 Light - Accent 3").center();
    app.cx.simulate_mouse_move(there, None, gpui::Modifiers::none());
    app.cx.run_until_parked();
    assert!(app.shows("“List Table 1 Light - Accent 3”"));
    // The keys go on from there, also when the list moves below the mouse.
    app.keys("down down down down");
    assert!(app.shows("“List Table 5 Dark - Accent 3”"));
}
