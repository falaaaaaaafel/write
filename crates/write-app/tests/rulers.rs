//! The rulers above and beside the pages.
mod util;
use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext, point, px};
use util::*;
use write_app::act::Act;
use write_session::{Grip, Side};

/// Where in the strip of the ruler the mouse goes: on what begins the first line, on margins and tab
/// stops, on what begins the other lines, and on the box below that.
const TOP: f32 = 7.0;
const MIDDLE: f32 = 14.0;
const FOOT: f32 = 20.0;
const BOX: f32 = 27.0;

fn open(cx: &mut TestAppContext, body: &str) -> App {
    let folder = Folder::new(std::thread::current().name().unwrap());
    let file = folder.document("rulers.docx", body);
    let mut app = start_in(folder, Some(file), cx);
    app.run(Act::Rulers);
    app
}

/// A place on the ruler above the pages, for a place on the paper.
fn above(app: &mut App, x: f32, y: f32) -> Point<Pixels> {
    let strip = app.cx.debug_bounds("Horizontal Ruler").expect("there is a ruler");
    point(app.desk(|d| d.in_window(0, x, 0.0)).x, strip.top() + px(y))
}

fn at(app: &mut App, grip: Grip) -> f32 {
    app.session(|s| s.ruler().unwrap().at(grip)).round()
}

/// Pulls from a place on the ruler to another one.
fn pull(app: &mut App, from: Point<Pixels>, to: Point<Pixels>, held: Modifiers) {
    app.cx.simulate_mouse_down(from, MouseButton::Left, held);
    for part in [0.3, 0.7, 1.0] {
        let on = point(from.x + (to.x - from.x) * part, from.y + (to.y - from.y) * part);
        app.cx.simulate_mouse_move(on, MouseButton::Left, held);
    }
    app.cx.simulate_mouse_up(to, MouseButton::Left, held);
    app.cx.run_until_parked();
}

fn across(app: &mut App, from: f32, to: f32, y: f32) {
    let (a, z) = (above(app, from, y), above(app, to, y));
    pull(app, a, z, Modifiers::alt());
}

#[gpui::test]
fn indents_and_margins_are_pulled(cx: &mut TestAppContext) {
    let mut app = open(cx, "<w:p><w:r><w:t>Tides</w:t></w:r></w:p>");
    let all = |app: &mut App| [Grip::First, Grip::Hanging, Grip::Right].map(|g| at(app, g));
    assert_eq!(all(&mut app), [72.0, 72.0, 523.0]);
    across(&mut app, 72.0, 108.0, TOP);
    assert_eq!(all(&mut app), [108.0, 72.0, 523.0]);
    across(&mut app, 72.0, 90.0, FOOT);
    assert_eq!(all(&mut app), [108.0, 90.0, 523.0]);
    across(&mut app, 90.0, 126.0, BOX);
    assert_eq!(all(&mut app), [144.0, 126.0, 523.0]);
    across(&mut app, 523.0, 450.0, FOOT);
    assert_eq!(all(&mut app), [144.0, 126.0, 450.0]);
    across(&mut app, 72.0, 54.0, MIDDLE);
    across(&mut app, 523.0, 541.0, MIDDLE);
    let sides = |app: &mut App| [Side::Left, Side::Right].map(|m| at(app, Grip::Margin(m)));
    assert_eq!(sides(&mut app), [54.0, 541.0]);
    // Each of these was one step.
    app.keys("ctrl-z ctrl-z");
    assert_eq!((sides(&mut app), all(&mut app)), ([72.0, 523.0], [144.0, 126.0, 450.0]));
    app.keys("ctrl-z ctrl-z ctrl-z ctrl-z");
    assert!(!app.session(|s| s.modified()));
}

#[gpui::test]
fn places_go_in_steps_unless_alt_is_held(cx: &mut TestAppContext) {
    let mut app = open(cx, "<w:p><w:r><w:t>Tides</w:t></w:r></w:p>");
    let (a, z) = (above(&mut app, 72.0, TOP), above(&mut app, 72.0 + 30.0, TOP));
    pull(&mut app, a, z, Modifiers::default());
    // A quarter of a centimetre is 7.09 points.
    let first = app.session(|s| s.ruler().unwrap().at(Grip::First)) - 72.0;
    assert!((first - 28.35).abs() < 0.05, "{first}");
}

#[gpui::test]
fn a_click_makes_a_tab_stop_and_pulling_it_off_takes_it_away(cx: &mut TestAppContext) {
    let mut app = open(cx, "<w:p><w:r><w:t>Tides</w:t></w:r></w:p>");
    let stops = |app: &mut App| {
        app.session(|s| {
            s.ruler().unwrap().stops.iter().map(|t| (t.at.round(), format!("{:?}", t.align))).collect::<Vec<_>>()
        })
    };
    across(&mut app, 144.0, 144.0, MIDDLE);
    assert_eq!(stops(&mut app), [(72.0, "Left".into())]);
    app.tap("Left Tab");
    app.tap("Center Tab");
    across(&mut app, 288.0, 288.0, MIDDLE);
    assert_eq!(stops(&mut app), [(72.0, "Left".into()), (216.0, "Right".into())]);
    across(&mut app, 144.0, 180.0, MIDDLE);
    assert_eq!(stops(&mut app)[0], (108.0, "Left".into()));
    assert_eq!(app.text().lines().next().unwrap(), "Tides");
    // Away from the ruler.
    let (a, z) = (above(&mut app, 180.0, MIDDLE), above(&mut app, 180.0, 90.0));
    pull(&mut app, a, z, Modifiers::default());
    assert_eq!(stops(&mut app), [(216.0, "Right".into())]);
    app.keys("ctrl-z");
    assert_eq!(stops(&mut app).len(), 2);
}

#[gpui::test]
fn escape_leaves_everything_as_it_was(cx: &mut TestAppContext) {
    let mut app = open(cx, "<w:p><w:r><w:t>Tides</w:t></w:r></w:p>");
    let (a, z) = (above(&mut app, 72.0, TOP), above(&mut app, 144.0, TOP));
    app.cx.simulate_mouse_down(a, MouseButton::Left, Modifiers::default());
    app.cx.simulate_mouse_move(z, MouseButton::Left, Modifiers::default());
    app.cx.run_until_parked();
    assert!(app.shows("size"));
    app.keys("escape");
    assert!(!app.shows("size"));
    app.cx.simulate_mouse_up(z, MouseButton::Left, Modifiers::default());
    app.cx.run_until_parked();
    assert!(!app.session(|s| s.modified()));
}

#[gpui::test]
fn the_ruler_beside_the_pages_has_the_other_margins(cx: &mut TestAppContext) {
    let mut app = open(cx, "<w:p><w:r><w:t>Tides</w:t></w:r></w:p>");
    let strip = app.cx.debug_bounds("Vertical Ruler").unwrap();
    let (a, z) = app.desk(|d| (d.in_window(0, 0.0, 72.0).y, d.in_window(0, 0.0, 108.0).y));
    pull(&mut app, point(strip.center().x, a), point(strip.center().x, z), Modifiers::alt());
    assert_eq!(at(&mut app, Grip::Margin(Side::Top)), 108.0);
    // Two clicks lead to the numbers behind it.
    let on = app.desk(|d| d.in_window(0, 0.0, 108.0).y);
    app.click(point(strip.center().x, on), MouseButton::Left, 2, Modifiers::default());
    app.cx.run_until_parked();
    assert!(app.shows("Margins"));
    app.keys("escape");
    let foot = above(&mut app, 72.0, FOOT);
    app.click(foot, MouseButton::Left, 2, Modifiers::default());
    app.cx.run_until_parked();
    assert!(app.shows("Indents and Spacing"));
}

#[gpui::test]
fn they_come_and_go_with_their_button(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    assert!(app.cx.debug_bounds("Horizontal Ruler").is_none());
    app.keys("alt-w r");
    assert!(app.cx.debug_bounds("Horizontal Ruler").is_some());
    app.typed("Tides");
    assert_eq!(app.text(), "Tides");
    app.run(Act::Rulers);
    assert!(app.cx.debug_bounds("Horizontal Ruler").is_none());
}
