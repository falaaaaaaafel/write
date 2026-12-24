//! Everything that can be done with pictures, done in the window and looked up in the saved file.
mod util;
use gpui::{
    ClipboardItem, ExternalPaths, FileDropEvent, Image, ImageFormat, Modifiers, MouseButton, Pixels, Point,
    TestAppContext, point, px,
};
use std::path::PathBuf;
use util::*;
use write_doc::xml::{El, parse_part};
use write_session::Picture;

const EMU: f32 = 12700.0;

/// Writes a picture file of this size, which is three quarters of that in points.
fn png(app: &App, name: &str, w: u32, h: u32) -> PathBuf {
    let file = app.folder.at(name);
    image::RgbImage::from_pixel(w, h, image::Rgb([w as u8, h as u8, 90])).save(&file).unwrap();
    file
}

fn choose(app: &mut App, files: Vec<PathBuf>) {
    app.cx.simulate_path_prompt_response(|_| Some(files));
    app.cx.run_until_parked();
}

fn insert(app: &mut App, w: u32, h: u32) {
    let file = png(app, "tide.png", w, h);
    app.tap("Insert tab");
    app.tap("Picture…");
    choose(app, vec![file]);
}

/// A document with some text and a picture at its end, which is selected.
fn with_picture(cx: &mut TestAppContext, w: u32, h: u32) -> App {
    let mut app = start(None, cx);
    app.typed("Low tide shows the reef.");
    insert(&mut app, w, h);
    app
}

fn picture(app: &mut App) -> Picture {
    app.session(|s| s.picture()).expect("a picture is selected")
}

/// The drawings in the saved file.
fn drawings(app: &mut App) -> Vec<El> {
    fn all(e: &El, out: &mut Vec<El>) {
        if e.name == "wp:inline" || e.name == "wp:anchor" {
            out.push(e.clone());
        }
        e.els().for_each(|k| all(k, out));
    }
    let mut out = vec![];
    all(&parse_part(app.part("word/document.xml").as_bytes()).unwrap().root, &mut out);
    out
}

fn drawing(app: &mut App) -> El {
    let mut all = drawings(app);
    assert_eq!(all.len(), 1);
    all.remove(0)
}

fn number(e: &El, attr: &str) -> f32 {
    e.attr(attr).unwrap().parse().unwrap()
}

/// The size of a drawing in points.
fn size(e: &El) -> (f32, f32) {
    let ext = e.find("wp:extent").unwrap();
    (number(ext, "cx") / EMU, number(ext, "cy") / EMU)
}

/// Where a drawing is said to be, across and down.
fn places(e: &El) -> [String; 2] {
    ["wp:positionH", "wp:positionV"].map(|n| {
        let p = e.find(n).unwrap();
        let at = p.els().next().unwrap();
        format!("{} {} {}", p.attr("relativeFrom").unwrap(), at.name.trim_start_matches("wp:"), at.text())
    })
}

/// Where a point of the first page is in the window.
fn spot(app: &mut App, x: f32, y: f32) -> Point<Pixels> {
    app.desk(|d| {
        let c = d.session().borrow().caret().unwrap();
        assert_eq!(c.page, 0);
        let k = d.scale() * 96.0 / 72.0;
        d.caret_bounds().unwrap().origin + point(px((x - c.x) * k), px((y - c.top) * k))
    })
}

/// Pulls with the mouse from one point on the page to another, without letting go.
fn pull(app: &mut App, from: (f32, f32), to: (f32, f32)) -> Point<Pixels> {
    let (a, z) = (spot(app, from.0, from.1), spot(app, to.0, to.1));
    let none = Modifiers::none();
    app.cx.simulate_mouse_move(a, None, none);
    app.cx.simulate_mouse_down(a, MouseButton::Left, none);
    app.cx.simulate_mouse_move(a + (z - a) / 2.0, MouseButton::Left, none);
    app.cx.simulate_mouse_move(z, MouseButton::Left, none);
    app.cx.run_until_parked();
    z
}

fn drag(app: &mut App, from: (f32, f32), to: (f32, f32)) {
    let at = pull(app, from, to);
    app.cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    app.cx.run_until_parked();
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.5
}

#[gpui::test]
fn from_files(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Reef");
    let files = vec![png(&app, "a.png", 48, 96), png(&app, "b.png", 80, 40)];
    app.tap("Insert tab");
    app.tap("Picture…");
    choose(&mut app, files);
    let sizes: Vec<_> = drawings(&mut app).iter().map(size).collect();
    assert_eq!(sizes, [(36.0, 72.0), (60.0, 30.0)]);
    assert!(app.part("word/_rels/document.xml.rels").contains("media/image2.png"));
    // What can be done with it is there at once, and goes with the picture.
    assert!(app.shows("Picture Format tab") && app.shows("Change Picture…"));
    app.keys("right");
    assert!(!app.shows("Picture Format tab") && app.shows("Blank Page"));
    app.typed(" life");
    app.keys("ctrl-z ctrl-z");
    assert!(drawings(&mut app).is_empty() && app.text() == "Reef");
    // Nothing chosen, and a file that is no picture.
    app.tap("Picture…");
    app.cx.simulate_path_prompt_response(|_| None);
    app.cx.run_until_parked();
    let text = app.folder.at("notes.png");
    std::fs::write(&text, "tide tables").unwrap();
    let good = png(&app, "c.png", 8, 8);
    app.tap("Picture…");
    choose(&mut app, vec![text, good]);
    assert!(app.problem().unwrap().starts_with("“notes.png” is not a picture"), "{:?}", app.problem());
    assert_eq!(drawings(&mut app).len(), 1);
}

#[gpui::test]
fn from_the_clipboard(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Reef");
    let bytes = std::fs::read(png(&app, "a.png", 64, 32)).unwrap();
    let image = Image { format: ImageFormat::Png, bytes, id: 1 };
    app.cx.write_to_clipboard(ClipboardItem::new_image(&image));
    app.keys("ctrl-shift-v");
    assert!(drawings(&mut app).is_empty(), "there is no text to paste");
    app.keys("ctrl-v");
    assert_eq!(size(&drawing(&mut app)), (48.0, 24.0));
    // It is copied and pasted like a letter.
    app.keys("ctrl-c end ctrl-v");
    assert_eq!(drawings(&mut app).len(), 2);
    let image = Image { bytes: b"no picture".to_vec(), ..image };
    app.cx.write_to_clipboard(ClipboardItem::new_image(&image));
    app.keys("ctrl-v");
    assert!(app.problem().unwrap().contains("on the clipboard") && drawings(&mut app).len() == 2);
}

#[gpui::test]
fn dropped_files(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Low tide");
    app.keys("ctrl-left");
    let at = app.caret();
    app.keys("ctrl-end");
    let file = png(&app, "a.png", 40, 40);
    let paths = ExternalPaths([file].into_iter().collect());
    app.cx.simulate_event(FileDropEvent::Entered { position: at, paths });
    app.cx.simulate_event(FileDropEvent::Pending { position: at });
    app.cx.simulate_event(FileDropEvent::Submit { position: at });
    app.cx.run_until_parked();
    let xml = app.xml();
    assert!(xml.starts_with("<p><r><t>Low </t>") && xml.ends_with("<t>tide</t></r></p>"), "{xml}");
    assert_eq!(size(&drawing(&mut app)), (30.0, 30.0));
}

#[gpui::test]
fn another_file_size_and_words(cx: &mut TestAppContext) {
    let mut app = with_picture(cx, 80, 40);
    // Another picture is just as wide, with its own shape.
    let other = png(&app, "wide.png", 200, 200);
    app.tap("Change Picture…");
    choose(&mut app, vec![other]);
    assert_eq!(size(&drawing(&mut app)), (60.0, 60.0));
    let rels = app.part("word/_rels/document.xml.rels");
    assert_eq!(rels.matches("media/").count(), 1, "the first file is gone: {rels}");
    app.tap("Reset Size");
    assert_eq!(size(&drawing(&mut app)), (150.0, 150.0));

    app.tap("Alt Text…");
    app.typed("The reef at low tide");
    app.keys("enter");
    let d = drawing(&mut app);
    assert_eq!(d.find("wp:docPr").unwrap().attr("descr"), Some("The reef at low tide"));
    // The dialog shows it, and Escape leaves it as it is.
    app.tap("Alt Text…");
    app.typed("nothing");
    app.press("escape");
    app.cx.run_until_parked();
    assert_eq!(picture(&mut app).alt, "The reef at low tide");

    for (name, value, to) in [("Height", "2 in", (144.0, 144.0)), ("Width", "36 pt", (36.0, 36.0))] {
        app.tap(name);
        app.keys("ctrl-a");
        app.typed(value);
        app.keys("enter");
        let now = size(&drawing(&mut app));
        assert!(near(now.0, to.0) && near(now.1, to.1), "{name}: {now:?}");
    }
    // What is not a size is not taken.
    app.tap("Width");
    app.keys("ctrl-a");
    app.typed("0");
    app.keys("enter");
    assert!(app.problem().unwrap().contains("Width"));
}

#[gpui::test]
fn text_around(cx: &mut TestAppContext) {
    let mut app = with_picture(cx, 80, 40);
    let ways = [
        ("Square", "wp:wrapSquare", "0"),
        ("Top and Bottom", "wp:wrapTopAndBottom", "0"),
        ("Behind Text", "wp:wrapNone", "1"),
        ("In Front of Text", "wp:wrapNone", "0"),
    ];
    for (name, tag, behind) in ways {
        app.tap("Wrap Text");
        app.tap(name);
        let d = drawing(&mut app);
        assert!(d.name == "wp:anchor" && d.find(tag).is_some(), "{name}: {d:?}");
        assert_eq!(d.attr("behindDoc"), Some(behind), "{name}");
        assert_eq!(size(&d), (60.0, 30.0));
        assert!(app.shows("Picture Format tab") && app.shows("Bring Forward"), "it is still selected");
    }
    app.tap("Position");
    app.tap("In Line with Text");
    assert_eq!(drawing(&mut app).name, "wp:inline");
}

#[gpui::test]
fn nine_places(cx: &mut TestAppContext) {
    let mut app = with_picture(cx, 80, 40);
    let body = app.session(|s| s.layout().pages[0].body);
    let downs = [("Top", "top", 0.0), ("Middle", "center", 0.5), ("Bottom", "bottom", 1.0)];
    let names = [
        ["Top Left", "Top Center", "Top Right"],
        ["Middle Left", "Middle Center", "Middle Right"],
        ["Bottom Left", "Bottom Center", "Bottom Right"],
    ];
    for ((_, down, y), names) in downs.into_iter().zip(names) {
        for (name, (across, x)) in names.into_iter().zip([("left", 0.0), ("center", 0.5), ("right", 1.0)]) {
            app.tap("Position");
            app.tap(name);
            assert_eq!(places(&drawing(&mut app)), [format!("margin align {across}"), format!("margin align {down}")]);
            let r = picture(&mut app).rect;
            let to = (body.x + (body.w - r.w) * x, body.y + (body.h - r.h) * y);
            assert!(near(r.x, to.0) && near(r.y, to.1), "{name}: {r:?} is not at {to:?}");
        }
    }
    app.keys("ctrl-z");
    assert_eq!(places(&drawing(&mut app))[0], "margin align center", "each choice is one step");
}

#[gpui::test]
fn in_front_and_behind(cx: &mut TestAppContext) {
    let mut app = with_picture(cx, 80, 40);
    for i in 0..3 {
        if i > 0 {
            app.keys("escape");
            insert(&mut app, 80, 40 + i);
        }
        app.tap("Wrap Text");
        app.tap("In Front of Text");
    }
    // The names of the drawings from the one behind all to the one in front.
    let order = |app: &mut App| {
        let mut all: Vec<(i64, f32)> = drawings(app)
            .iter()
            .map(|d| (d.attr("relativeHeight").unwrap().parse().unwrap(), (size(d).1 / 0.75).round()))
            .collect();
        all.sort_by_key(|a| a.0);
        all.into_iter().map(|a| a.1 as i32).collect::<Vec<_>>()
    };
    assert_eq!(order(&mut app), [40, 41, 42]);
    app.tap("Send Backward");
    assert_eq!(order(&mut app), [40, 42, 41]);
    app.tap("Bring Forward");
    assert_eq!(order(&mut app), [40, 41, 42]);
    app.tap("Send to Back");
    assert_eq!(order(&mut app), [42, 40, 41]);
    app.tap("Bring to Front");
    assert_eq!(order(&mut app), [40, 41, 42]);
}

#[gpui::test]
fn pulling_a_handle(cx: &mut TestAppContext) {
    let mut app = with_picture(cx, 160, 80);
    let r = picture(&mut app).rect;
    // The corner keeps the shape. The size is there to read on the way.
    let at = pull(&mut app, (r.right(), r.bottom()), (r.right() + 60.0, r.bottom() + 30.0));
    assert!(app.shows("size"));
    assert_eq!(size(&drawing(&mut app)), (120.0, 60.0), "nothing changes on the way");
    app.cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    app.cx.run_until_parked();
    let now = size(&drawing(&mut app));
    assert!(near(now.0, 180.0) && near(now.1, 90.0) && !app.shows("size"), "{now:?}");
    app.keys("ctrl-z");
    assert_eq!(size(&drawing(&mut app)), (120.0, 60.0));
    // A side only changes one of them.
    let r = picture(&mut app).rect;
    drag(&mut app, (r.right(), r.middle().1), (r.right() - 40.0, r.middle().1 + 50.0));
    let now = size(&drawing(&mut app));
    assert!(near(now.0, 80.0) && near(now.1, 60.0), "{now:?}");
    // Escape leaves everything as it was.
    let r = picture(&mut app).rect;
    let at = pull(&mut app, (r.right(), r.bottom()), (r.right() + 60.0, r.bottom() + 30.0));
    app.keys("escape");
    app.cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    app.cx.run_until_parked();
    assert_eq!(size(&drawing(&mut app)), now);
    assert!(app.shows("Picture Format tab"), "only the pulling ends");
    app.keys("escape");
    assert!(!app.shows("Picture Format tab"));
}

#[gpui::test]
fn moving_one_with_text_around(cx: &mut TestAppContext) {
    let mut app = with_picture(cx, 160, 80);
    app.tap("Wrap Text");
    app.tap("Square");
    let r = picture(&mut app).rect;
    let from = (r.x + 30.0, r.y + 20.0);
    drag(&mut app, from, (from.0 + 40.0, from.1 + 130.0));
    let now = picture(&mut app).rect;
    assert!(near(now.x, r.x + 40.0) && near(now.y, r.y + 130.0), "{now:?} from {r:?}");
    assert!(places(&drawing(&mut app))[0].starts_with("column posOffset"));
    // Close to the margin it goes all the way.
    let body = app.session(|s| s.layout().pages[0].body);
    let from = (now.x + 30.0, now.y + 20.0);
    drag(&mut app, from, (body.right() - now.w + 32.5, from.1 + 9.0));
    let there = picture(&mut app).rect;
    assert!((there.right() - body.right()).abs() < 0.01 && near(there.y, now.y + 9.0), "{there:?}");
    app.keys("left up");
    let moved = picture(&mut app).rect;
    assert!((there.x - moved.x - 7.2).abs() < 0.01 && (there.y - moved.y - 7.2).abs() < 0.01);
    app.keys("ctrl-right");
    assert!((picture(&mut app).rect.x - moved.x - 0.75).abs() < 0.01);
    // A click does not move it, and typing leaves it alone.
    let at = spot(&mut app, moved.x + 20.0, moved.y + 20.0);
    app.click(at, MouseButton::Left, 1, Modifiers::none());
    app.typed("So ");
    assert_eq!(app.text().replace('\u{fffc}', ""), "Low tide shows the reef.So ");
    assert_eq!(drawings(&mut app).len(), 1);
}

#[gpui::test]
fn moving_one_in_a_line(cx: &mut TestAppContext) {
    let mut app = with_picture(cx, 40, 40);
    let r = picture(&mut app).rect;
    app.keys("escape home ctrl-right");
    let to = app.session(|s| s.caret()).unwrap();
    let at = spot(&mut app, r.x + 10.0, r.y + 10.0);
    app.click(at, MouseButton::Left, 1, Modifiers::none());
    app.click(at, MouseButton::Left, 2, Modifiers::none());
    assert!(app.shows("Change Picture…"), "pressed twice, it shows what can be done with it");
    drag(&mut app, (r.x + 10.0, r.y + 10.0), (to.x, to.top + to.height / 2.0));
    let xml = app.xml();
    assert!(xml.starts_with("<p><r><t>Low </t>") && xml.ends_with("<t>tide shows the reef.</t></r></p>"), "{xml}");
    app.keys("ctrl-z");
    assert!(app.xml().starts_with("<p><r><t>Low tide shows the reef.</t>"));
    app.keys("delete");
    assert!(drawings(&mut app).is_empty());
}

#[gpui::test]
fn the_menu_of_a_picture(cx: &mut TestAppContext) {
    let mut app = with_picture(cx, 160, 160);
    let r = picture(&mut app).rect;
    app.keys("escape");
    app.tap("Home tab");
    let at = spot(&mut app, r.x + 40.0, r.y + 40.0);
    app.click(at, MouseButton::Right, 1, Modifiers::none());
    app.cx.run_until_parked();
    assert!(app.shows("Change Picture…") && app.shows("Alt Text…") && !app.shows("Restart at 1"));
    app.tap("Let Text Flow Around");
    assert_eq!(drawing(&mut app).name, "wp:anchor");
    // The same with a key.
    app.keys("shift-f10");
    app.tap("Put in Line with Text");
    assert_eq!(drawing(&mut app).name, "wp:inline");
    app.keys("shift-f10");
    app.tap("Cut");
    assert!(drawings(&mut app).is_empty());
}

#[gpui::test]
fn in_a_header(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Text");
    app.tap("Insert tab");
    app.tap("Header");
    insert(&mut app, 80, 40);
    assert!(app.part("word/header1.xml").contains("<wp:inline"));
    assert!(app.part("word/_rels/header1.xml.rels").contains("media/image1.png"));
    assert!(app.shows("Change Picture…"));
    app.keys("escape");
    assert!(app.shows("Go to Footer"), "the header is still being written");
    app.keys("escape");
    assert!(app.shows("Blank Page") && !app.shows("Header & Footer tab"));
}
