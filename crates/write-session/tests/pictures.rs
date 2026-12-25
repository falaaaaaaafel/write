//! Pictures in an open document: putting them there, taking hold of them, and changing them.
use write_doc::{
    Document, PageChange, Pos, Wrapping,
    format::{Align, Edges, VAlign},
    package::Package,
    xml::{El, parse_part},
};
use write_layout::Rect;
use write_session::{Error, Layer, Motion::*, NewPicture, Picture, Scope, Session, Toggle, Unit};

mod util;
use util::*;

/// 72 points across for every 96 pixels.
fn png(w: u32, h: u32) -> NewPicture {
    NewPicture::of(png_bytes(w, h)).unwrap()
}

/// What the file has for each drawing in the text.
fn drawings(s: &Session) -> Vec<El> {
    let p = Package::read(&s.draft().save().unwrap()).unwrap();
    let root = parse_part(p.get("word/document.xml").unwrap()).unwrap().root;
    fn look(e: &El, out: &mut Vec<El>) {
        if e.name == "w:drawing" {
            return out.push(e.els().next().unwrap().clone());
        }
        e.els().for_each(|k| look(k, out));
    }
    let mut out = Vec::new();
    look(&root, &mut out);
    out
}

fn points(e: &El, a: &str) -> f32 {
    e.attr(a).unwrap().parse::<f32>().unwrap() / 12_700.0
}

fn size(e: &El) -> (f32, f32) {
    let x = e.find("a:xfrm").unwrap().get("a:ext").unwrap();
    let e = e.get("wp:extent").unwrap();
    assert_eq!((x.attr("cx"), x.attr("cy")), (e.attr("cx"), e.attr("cy")), "both sizes in the file are the same");
    (points(e, "cx"), points(e, "cy"))
}

fn media(s: &Session) -> Vec<String> {
    let p = Package::read(&s.draft().save().unwrap()).unwrap();
    p.names().filter(|n| n.contains("media/")).map(str::to_string).collect()
}

#[track_caller]
fn pic(s: &Session) -> Picture {
    s.picture().expect("a picture is selected")
}

#[track_caller]
fn near(a: (f32, f32), b: (f32, f32)) {
    assert!((a.0 - b.0).abs() < 0.1 && (a.1 - b.1).abs() < 0.1, "{a:?} is not {b:?}");
}

/// Undo leads to the start, redo back again, and the file opens with the same in it.
fn sound(s: &mut Session) {
    let now = s.snapshot().clone();
    let bytes = s.draft().save().unwrap();
    let again = Session::of(Document::open(&bytes).unwrap(), fonts());
    assert_eq!(drawings(&again), drawings(s));
    let mut steps = 0;
    while s.can_undo() {
        s.undo().unwrap();
        steps += 1;
    }
    assert!(!s.modified());
    (0..steps).for_each(|_| s.redo().unwrap());
    assert!(now.same(s.snapshot()));
}

/// A document with a floating picture that is selected, 72 points large.
fn floating(body: &str, at: usize) -> Session {
    let mut s = open(body);
    let para = s.snapshot().body().paras()[at].id;
    s.select(Pos { para, at: 0 }, Pos { para, at: 0 });
    s.insert_pictures(&[png(96, 96)]).unwrap();
    s.wrap_picture(Wrapping::Square).unwrap();
    s
}

#[test]
fn a_picture_goes_where_the_caret_is() {
    let mut s = open(&p("ab"));
    s.go(Right, false);
    s.insert_pictures(&[png(192, 96)]).unwrap();
    let d = &drawings(&s)[0];
    assert_eq!((d.name.as_str(), size(d)), ("wp:inline", (144.0, 72.0)));
    assert_eq!(media(&s), ["word/media/image1.png"]);
    let p1 = pic(&s);
    assert!(p1.changeable && p1.image && p1.keeps_shape && !p1.floats);
    assert_eq!((p1.wrapping, p1.page), (Some(Wrapping::Inline), 0));
    near((p1.rect.w, p1.rect.h), (144.0, 72.0));
    // It stands between the letters, and the next picture takes its place.
    assert_eq!(s.snapshot().body().paras()[0].text.chars().position(|c| c == write_doc::model::OBJECT), Some(1));
    s.insert_pictures(&[png(96, 96)]).unwrap();
    assert_eq!(drawings(&s).len(), 1);
    assert_eq!(media(&s).len(), 1, "what is not shown any more is not in the file");
    s.go(Right, false);
    s.insert_pictures(&[png(96, 96)]).unwrap();
    let ids: Vec<_> = drawings(&s).iter().map(|d| d.get("wp:docPr").unwrap().attr("id").unwrap().to_string()).collect();
    assert!(ids.len() == 2 && ids[0] != ids[1], "{ids:?}");
    assert_eq!(media(&s).len(), 1, "the same picture is there once");
    sound(&mut s);
}

/// A picture that leaves the text above lets that take less room, and still lands where it was dropped.
#[test]
fn it_lands_where_it_is_dropped() {
    let words = "Leaves rot into food for shrimp, and the tangle of roots hides young fish. ".repeat(6);
    let body = p(&words).repeat(6);
    let mut s = open(&body);
    s.insert_pictures(&[png(320, 200)]).unwrap();
    s.wrap_picture(Wrapping::Square).unwrap();
    let steps = |s: &mut Session| {
        let mut n = 0;
        while s.can_undo() {
            s.undo().unwrap();
            n += 1;
        }
        (0..n).for_each(|_| s.redo().unwrap());
        n
    };
    assert_eq!(steps(&mut s), 2);
    for (n, (x, y)) in [(200.0, 330.0), (90.0, 500.0), (300.0, 120.0), (72.0, 290.5)].into_iter().enumerate() {
        s.drop_picture(0, x + 5.0, y + 5.0, (5.0, 5.0)).unwrap();
        let r = pic(&s).rect;
        assert!((r.x - x).abs() < 0.3 && (r.y - y).abs() < 0.3, "{r:?} is not at {x} {y}");
        assert_eq!(steps(&mut s), 3 + n, "a drop is one step");
    }
    // One that is dropped where it is changes nothing.
    let r = pic(&s).rect;
    s.drop_picture(0, r.x, r.y, (0.0, 0.0)).unwrap();
    assert_eq!(steps(&mut s), 6);
}

/// One that fills the page leaves no room there for the paragraph that holds it.
#[test]
fn it_is_still_selected_when_its_paragraph_goes_to_the_next_page() {
    let mut s = open(&p("text").repeat(3));
    s.insert_pictures(&[png(60, 80)]).unwrap();
    s.wrap_picture(Wrapping::Square).unwrap();
    s.size_picture(Some(560.0), None).unwrap();
    assert_eq!((pic(&s).page, s.layout().page_of(pic(&s).at.para)), (0, Some(1)));
    s.size_picture(Some(60.0), None).unwrap();
    assert_eq!((pic(&s).rect.w, s.layout().page_of(pic(&s).at.para)), (60.0, Some(0)));
}

/// The link goes when nothing is left in it.
#[test]
fn the_only_thing_in_a_link_can_be_dropped_behind_it() {
    let mut s = open(&p("ab"));
    s.insert_pictures(&[png(48, 48)]).unwrap();
    let link = write_doc::LinkGoal::Address("https://example.com".into());
    s.set_link(&link, None).unwrap();
    assert!(saved(&s).contains("<hyperlink"));
    let para = s.snapshot().body().paras()[0].id;
    s.take_picture(Pos { para, at: 1 });
    let r = pic(&s).rect;
    s.drop_picture(0, r.right() + 40.0, r.bottom() - 1.0, (0.0, 0.0)).unwrap();
    assert!(!saved(&s).contains("<hyperlink") && see(&s) == "ab<|", "{}", see(&s));
    assert_eq!(pic(&s).at.at, 2);
    sound(&mut s);
}

#[test]
fn several_at_once() {
    let mut s = open(&p("text"));
    s.insert_pictures(&[png(48, 48), png(96, 96)]).unwrap();
    let sizes: Vec<_> = drawings(&s).iter().map(size).collect();
    assert_eq!(sizes, [(36.0, 36.0), (72.0, 72.0)]);
    assert_eq!((pic(&s).at.at, media(&s).len()), (1, 2));
    s.undo().unwrap();
    assert!(!s.can_undo() && drawings(&s).is_empty());
    s.insert_pictures(&[]).unwrap();
    assert!(!s.modified());
    // Escape leaves the caret behind the picture.
    s.insert_pictures(&[png(48, 48)]).unwrap();
    s.leave_picture();
    assert!(s.picture().is_none() && s.selection().head.at == 1);
}

#[test]
fn the_look_of_letters_next_to_a_picture() {
    // A paragraph with nothing but a floating picture is empty for who writes in it.
    let mut s = floating("<w:p/>", 0);
    s.go(Left, false);
    s.toggle(Toggle::Bold).unwrap();
    assert_eq!(s.look().letter(|f| f.bold), Some(true));
    s.input("x").unwrap();
    assert_eq!(s.look().letter(|f| f.bold), Some(true));
}

#[test]
fn no_larger_than_there_is_room() {
    let mut s = open(&p(""));
    s.insert_pictures(&[png(4000, 1000)]).unwrap();
    // The text of an A4 page with margins of an inch is 451.3 points wide.
    near(size(&drawings(&s)[0]), (451.3, 112.8));
    let mut s = open(&p(""));
    s.insert_pictures(&[png(500, 5000)]).unwrap();
    let (w, h) = size(&drawings(&s)[0]);
    assert!(h < 698.0 && (h / w - 10.0).abs() < 0.01 && s.layout().pages.len() == 1);
    let mut s = open(&table());
    s.insert_pictures(&[png(4000, 1000)]).unwrap();
    let cell = s.layout().lines(s.selection().head.para, 0)[0].width;
    near(size(&drawings(&s)[0]), (cell, cell / 4.0));
    // The old size comes back, as far as there is room.
    let mut s = open(&p(""));
    s.insert_pictures(&[png(96, 192)]).unwrap();
    s.size_picture(Some(30.0), None).unwrap();
    near(size(&drawings(&s)[0]), (30.0, 60.0));
    assert!(s.can_reset_picture());
    s.reset_picture().unwrap();
    near(size(&drawings(&s)[0]), (72.0, 144.0));
    sound(&mut s);
}

#[test]
fn sizes() {
    let mut s = open(&p("text"));
    s.insert_pictures(&[png(96, 96)]).unwrap();
    s.size_picture(None, Some(50.0)).unwrap();
    near(size(&drawings(&s)[0]), (50.0, 50.0));
    // The handles at the sides change only one direction.
    let r = pic(&s).rect;
    s.fit_picture(Rect { w: 80.0, ..r }).unwrap();
    near(size(&drawings(&s)[0]), (80.0, 50.0));
    s.fit_picture(Rect { w: 0.0, h: 9000.0, ..r }).unwrap();
    near(size(&drawings(&s)[0]), (1.0, 1584.0));
    sound(&mut s);
    // A floating one keeps the side that is not pulled.
    let mut s = floating(&p("text"), 0);
    let r = pic(&s).rect;
    s.fit_picture(Rect::new(r.x + 20.0, r.y + 10.0, r.w - 20.0, r.h - 10.0)).unwrap();
    let now = pic(&s).rect;
    near((now.x, now.y), (r.x + 20.0, r.y + 10.0));
    near((now.right(), now.bottom()), (r.right(), r.bottom()));
}

#[test]
fn text_goes_around() {
    let body = p(&"some words to wrap ".repeat(40)) + &p("next");
    let mut s = open(&body);
    s.insert_pictures(&[png(96, 96)]).unwrap();
    let was = pic(&s).rect;
    for w in [Wrapping::Square, Wrapping::TopBottom, Wrapping::Behind, Wrapping::InFront] {
        s.wrap_picture(w).unwrap();
        let p1 = pic(&s);
        assert_eq!((p1.wrapping, p1.floats), (Some(w), true));
        near((p1.rect.x, p1.rect.y), (was.x, was.y));
        let line = s.layout().lines(p1.at.para, 0)[0];
        let start = s.layout().caret(p1.at.para, 1, false, 0).unwrap();
        match w {
            Wrapping::Square => assert!(start.x > was.right(), "beside it"),
            Wrapping::TopBottom => assert!(line.top >= was.bottom() - 0.1, "below it"),
            _ => assert!(start.x < was.right() && line.top < was.bottom(), "over it"),
        }
    }
    s.wrap_picture(Wrapping::Inline).unwrap();
    assert!(!pic(&s).floats);
    assert_eq!(drawings(&s)[0].name, "wp:inline");
    near((pic(&s).rect.x, pic(&s).rect.y), (was.x, was.y));
    sound(&mut s);
}

#[test]
fn nine_places_on_the_page() {
    let mut s = open(&p("text"));
    s.insert_pictures(&[png(96, 96)]).unwrap();
    let body = s.layout().pages[0].body;
    for (i, across) in [Align::Left, Align::Center, Align::Right].into_iter().enumerate() {
        for (j, down) in [VAlign::Top, VAlign::Center, VAlign::Bottom].into_iter().enumerate() {
            s.spot_picture(across, down).unwrap();
            let r = pic(&s).rect;
            let want = (body.x + (body.w - 72.0) * i as f32 / 2.0, body.y + (body.h - 72.0) * j as f32 / 2.0);
            near((r.x, r.y), want);
            assert_eq!(pic(&s).wrapping, Some(Wrapping::Square));
        }
    }
    // It keeps to its place when the page changes.
    let m = Edges { top: 36.0, left: 36.0, bottom: 36.0, right: 36.0 };
    s.change_pages(Scope::Document, &[PageChange::Margins(m)]).unwrap();
    let (r, body) = (pic(&s).rect, s.layout().pages[0].body);
    near((r.right(), r.bottom()), (body.right(), body.bottom()));
    sound(&mut s);
}

#[test]
fn a_floating_picture_is_held_by_the_text_next_to_it() {
    let body: String = (0..30).map(|i| p(&format!("line {i}"))).collect();
    let mut s = floating(&body, 0);
    let holder = |s: &Session| {
        let id = pic(s).at.para;
        s.snapshot().body().paras().iter().position(|p| p.id == id).unwrap()
    };
    assert_eq!(holder(&s), 0);
    let r = pic(&s).rect;
    // Taken by its middle, and dropped 200 points lower.
    s.drop_picture(0, r.x + 136.0, r.y + 236.0, (36.0, 36.0)).unwrap();
    let now = pic(&s).rect;
    near((now.x, now.y), (r.x + 100.0, r.y + 200.0));
    let n = holder(&s);
    let top = |n: usize| s.layout().origin(s.snapshot().body().paras()[n].id, 0).unwrap().y;
    assert!(n > 5 && top(n) <= now.y + 1.0 && top(n + 1) > now.y, "held by line {n}");
    let v = drawings(&s)[0].get("wp:positionV").unwrap().clone();
    assert_eq!(v.attr("relativeFrom"), Some("paragraph"));
    // It moves with that text from now on.
    let first = s.snapshot().body().paras()[0].id;
    s.select(Pos { para: first, at: 0 }, Pos { para: first, at: 0 });
    s.enter().unwrap();
    let r = s.layout().drawing(s.snapshot().body().paras()[n + 1].id, 0, 0).unwrap().rect;
    assert!(r.y > now.y + 8.0);
    sound(&mut s);
}

#[test]
fn to_another_page() {
    let mut s = floating(&(0..120).map(|i| p(&format!("line {i}"))).collect::<String>(), 2);
    s.drop_picture(1, 200.0, 300.0, (0.0, 0.0)).unwrap();
    let p1 = pic(&s);
    assert_eq!(p1.page, 1);
    near((p1.rect.x, p1.rect.y), (200.0, 300.0));
    sound(&mut s);
    // Nothing begins on this page, so there is nothing to hold it.
    let mut s = floating(&(p("one") + &p(&"many words ".repeat(1500))), 0);
    let was = s.snapshot().clone();
    assert!(s.layout().pages.len() > 2);
    s.drop_picture(1, 200.0, 300.0, (0.0, 0.0)).unwrap();
    assert!(was.same(s.snapshot()));
}

#[test]
fn a_picture_in_a_line_moves_through_the_text() {
    let mut s = open(&(p("abc") + &p("def")));
    s.insert_pictures(&[png(48, 48)]).unwrap();
    let paras: Vec<_> = s.snapshot().body().paras().iter().map(|p| p.id).collect();
    let c = s.layout().caret(paras[1], 2, false, 0).unwrap();
    s.drop_picture(0, c.x, c.top + 3.0, (5.0, 5.0)).unwrap();
    assert_eq!(pic(&s).at, Pos { para: paras[1], at: 2 });
    assert_eq!(s.snapshot().body().paras()[0].plain(), "abc");
    // On itself, nothing happens.
    let was = s.snapshot().clone();
    let r = pic(&s).rect;
    s.drop_picture(0, r.x + 3.0, r.y + 3.0, (5.0, 5.0)).unwrap();
    assert!(was.same(s.snapshot()));
    // Further on in the same paragraph.
    let c = s.layout().caret(paras[1], 4, false, 0).unwrap();
    s.drop_picture(0, c.x, c.top + 3.0, (5.0, 5.0)).unwrap();
    assert_eq!(pic(&s).at, Pos { para: paras[1], at: 3 });
    sound(&mut s);
}

#[test]
fn the_arrow_keys_move_a_floating_picture() {
    let mut s = floating(&(p("text") + &p("more")), 0);
    let r = pic(&s).rect;
    for m in [Right, Right, Down, WordLeft, ParaUp] {
        assert!(s.nudge_picture(m).unwrap());
    }
    near((pic(&s).rect.x, pic(&s).rect.y), (r.x + 13.65, r.y + 6.45));
    assert!(!s.nudge_picture(End).unwrap());
    s.wrap_picture(Wrapping::Inline).unwrap();
    assert!(!s.nudge_picture(Right).unwrap(), "in the text the caret moves");
    sound(&mut s);
}

#[test]
fn typing_beside_a_picture() {
    // A floating picture is not text: what is typed goes beside it.
    let mut s = floating(&p("text"), 0);
    s.input("x").unwrap();
    assert_eq!(drawings(&s).len(), 1);
    assert_eq!(s.snapshot().body().paras()[0].plain(), "xtext");
    // Nobody sees where it is held, so deleting letters there leaves it alone.
    s.erase(Left).unwrap();
    s.erase(Right).unwrap();
    s.erase(WordRight).unwrap();
    assert_eq!((drawings(&s).len(), s.snapshot().body().paras()[0].plain().as_str()), (1, ""));
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(
        (drawings(&s).len(), s.snapshot().body().paras()[0].plain().as_str()),
        (1, "xtext"),
        "letters come back"
    );
    // Selected, it is deleted, and undo selects it again.
    let at = Pos {
        para: s.selection().head.para,
        at: s.snapshot().body().paras()[0].text.chars().position(|c| c == write_doc::model::OBJECT).unwrap(),
    };
    s.take_picture(at);
    s.erase(Right).unwrap();
    assert!(drawings(&s).is_empty() && media(&s).is_empty());
    s.undo().unwrap();
    assert_eq!(pic(&s).at, at);
    assert_eq!(media(&s).len(), 1);
    // One in a line of text is like a letter.
    let mut s = open(&p("text"));
    s.insert_pictures(&[png(48, 48)]).unwrap();
    s.input("x").unwrap();
    assert!(drawings(&s).is_empty());
    assert_eq!(s.snapshot().body().paras()[0].plain(), "xtext");
    sound(&mut s);
}

#[test]
fn the_mouse_takes_hold_of_pictures() {
    let mut s = floating(&(p(&"some words to wrap ".repeat(40)) + &p("next")), 0);
    let r = pic(&s).rect;
    let (x, y) = r.middle();
    s.go(End, false);
    assert!(s.picture().is_none());
    s.press(0, x, y, Unit::Char, false).unwrap();
    assert_eq!(pic(&s).rect, r);
    s.press(0, r.right() + 40.0, y, Unit::Char, false).unwrap();
    assert!(s.picture().is_none(), "beside it is text");
    // Behind the text it can be reached only where there is no text.
    s.press(0, x, y, Unit::Char, false).unwrap();
    s.wrap_picture(Wrapping::Behind).unwrap();
    s.press(0, x, y, Unit::Char, false).unwrap();
    assert!(s.picture().is_none());
    let line = s.layout().lines(s.selection().head.para, 0).last().copied().unwrap();
    let above = (r.x - 20.0, line.top);
    let at = s.snapshot().body().paras()[0].text.chars().position(|c| c == write_doc::model::OBJECT).unwrap();
    s.take_picture(Pos { para: s.selection().head.para, at });
    s.drop_picture(0, above.0, above.1, (0.0, 0.0)).unwrap();
    s.go(End, false);
    s.press(0, r.x - 10.0, line.top + 5.0, Unit::Char, false).unwrap();
    assert!(s.picture().is_some(), "beside the text it can");
    sound(&mut s);
}

#[test]
fn in_front_and_behind() {
    let mut s = open(&(p("a") + &p("b") + &p("c")));
    let paras: Vec<_> = s.snapshot().body().paras().iter().map(|p| p.id).collect();
    for para in &paras {
        s.select(Pos { para: *para, at: 0 }, Pos { para: *para, at: 0 });
        s.insert_pictures(&[png(48, 48)]).unwrap();
        s.wrap_picture(Wrapping::InFront).unwrap();
    }
    let order = |s: &Session| {
        let mut all: Vec<(i64, usize)> = drawings(s)
            .iter()
            .enumerate()
            .map(|(i, d)| (d.attr("relativeHeight").unwrap().parse().unwrap(), i))
            .collect();
        all.sort_unstable();
        assert!(all.windows(2).all(|w| w[0].0 < w[1].0), "no two have the same place: {all:?}");
        all.into_iter().map(|a| a.1).collect::<Vec<_>>()
    };
    assert_eq!((order(&s), s.can_layer()), (vec![0, 1, 2], (false, true)));
    let mut go = |to: Layer, want: [usize; 3], can: (bool, bool)| {
        s.layer_picture(to).unwrap();
        assert_eq!((order(&s), s.can_layer()), (want.to_vec(), can), "{to:?}");
    };
    go(Layer::Backward, [0, 2, 1], (true, true));
    go(Layer::Back, [2, 0, 1], (true, false));
    go(Layer::Backward, [2, 0, 1], (true, false));
    go(Layer::Forward, [0, 2, 1], (true, true));
    go(Layer::Front, [0, 1, 2], (false, true));
    // Behind the text there is another order.
    s.wrap_picture(Wrapping::Behind).unwrap();
    assert_eq!(s.can_layer(), (false, false));
    sound(&mut s);
}

#[test]
fn another_picture_in_its_place() {
    let mut s = floating(&p("text"), 0);
    s.describe_picture(" A small square ").unwrap();
    assert_eq!(pic(&s).alt, "A small square");
    let r = pic(&s).rect;
    s.replace_picture(&png(100, 50)).unwrap();
    let now = pic(&s);
    near((now.rect.w, now.rect.h), (72.0, 36.0));
    near((now.rect.x, now.rect.y), (r.x, r.y));
    assert_eq!((now.wrapping, now.alt.as_str()), (Some(Wrapping::Square), "A small square"));
    assert_eq!(media(&s).len(), 1);
    s.describe_picture("").unwrap();
    assert_eq!(drawings(&s)[0].get("wp:docPr").unwrap().attr("descr"), None);
    sound(&mut s);
}

#[test]
fn a_picture_in_a_header() {
    let mut s = open(&p("text"));
    s.enter_margin(0, false).unwrap();
    s.insert_pictures(&[png(96, 48)]).unwrap();
    assert!(s.margin().is_some());
    let bytes = s.draft().save().unwrap();
    let pack = Package::read(&bytes).unwrap();
    let link = pack.rel_of_kind("word/header1.xml", "image").unwrap();
    assert!(pack.get(&link.target).is_some());
    // It floats there too, and goes no further than its page.
    s.wrap_picture(Wrapping::Behind).unwrap();
    s.drop_picture(0, 300.0, 400.0, (0.0, 0.0)).unwrap();
    near((pic(&s).rect.x, pic(&s).rect.y), (300.0, 400.0));
    // The text does not reach it.
    s.leave_margin().unwrap();
    s.press(0, 310.0, 410.0, Unit::Char, false).unwrap();
    assert!(s.picture().is_none());
    s.enter_margin(0, false).unwrap();
    s.press(0, 310.0, 410.0, Unit::Char, false).unwrap();
    assert!(pic(&s).floats);
    // Without its header, the picture is not in the file.
    while s.can_undo() {
        s.undo().unwrap();
    }
    let pack = Package::read(&s.draft().save().unwrap()).unwrap();
    assert!(
        pack.names().all(|n| !n.contains("media/") && !n.contains("header")),
        "{:?}",
        pack.names().collect::<Vec<_>>()
    );
}

#[test]
fn copied_with_its_picture() {
    let mut s = open(&p("one"));
    s.insert_pictures(&[png(96, 96)]).unwrap();
    let clip = s.cut().unwrap().unwrap();
    assert!(drawings(&s).is_empty());
    let mut other = open(&p("two"));
    other.paste(&clip).unwrap();
    assert_eq!((drawings(&other).len(), media(&other).len()), (1, 1));
    sound(&mut other);
}

#[test]
fn what_older_versions_made() {
    let old = "<w:p><w:r><w:t>a</w:t></w:r><w:r><w:pict xmlns:v=\"urn:schemas-microsoft-com:vml\"><v:rect style=\"width:50pt;height:40pt\"/></w:pict></w:r></w:p>";
    let mut s = open(old);
    let para = s.snapshot().body().paras()[0].id;
    s.take_picture(Pos { para, at: 1 });
    let p1 = pic(&s);
    assert!(!p1.changeable && !p1.image);
    let was = s.snapshot().clone();
    s.size_picture(Some(10.0), None).unwrap();
    s.wrap_picture(Wrapping::Square).unwrap();
    s.describe_picture("x").unwrap();
    s.reset_picture().unwrap();
    assert!(was.same(s.snapshot()));
    s.erase(Right).unwrap();
    assert_eq!(s.snapshot().body().paras()[0].text, "a");
}

#[test]
fn files_that_are_no_pictures() {
    let dir = std::env::temp_dir().join(format!("write-pictures-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("notes.png");
    std::fs::write(&file, "not a picture").unwrap();
    assert!(matches!(NewPicture::read(&file), Err(Error::NotPicture(n)) if n == "notes.png"));
    std::fs::write(&file, png_bytes(3, 3)).unwrap();
    assert!(NewPicture::read(&file).is_ok());
    assert!(matches!(NewPicture::read(&dir.join("none.png")), Err(Error::Missing(_))));
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_dir(&dir).unwrap();
}
