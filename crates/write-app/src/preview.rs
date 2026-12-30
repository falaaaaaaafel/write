//! Some words with a look that is being tried on, drawn as the pages draw them.
use crate::{
    desk::Desk,
    paint::{Painter, View},
    size::{self, ratio},
    theme::on_page,
};
use gpui::{App, Bounds, Div, Entity, Pixels, Role, Stateful, Window, canvas, div, point, prelude::*, px};
use std::{cell::RefCell, rc::Rc};
use write_doc::{CharChange, ParaChange, model::IdMap};
use write_session::{Marked, Sample};

/// The room around the words on their sheet.
const AIR: f32 = 16.0;
/// How much smaller than on a page they are at most.
const LEAST: f32 = 0.6;

/// A sheet with some of the selected words as these changes would make them look. A sample is as wide as its longest
/// line, up to `width` in points.
pub fn preview(
    name: &'static str,
    (letters, paras): (&[CharChange], &[ParaChange]),
    width: f32,
    desk: &Entity<Desk>,
    cx: &App,
) -> Stateful<Div> {
    let sample = desk.read(cx).session().borrow_mut().sample(letters, paras, width);
    paper(name, Some(Rc::new(sample)), 104.0, desk, cx).aria_label(name)
}

/// Lays out what is to stand on a sheet that is so high, in lines as wide as these points. If it is too long for that, the
/// lines get longer instead, and the letters smaller with them.
pub fn fitted(wide: f32, high: f32, mut lay: impl FnMut(f32) -> Sample) -> Sample {
    let room = (high - 2.0 * AIR) * 0.75;
    for scale in [1.0, 0.8] {
        let sample = lay(wide / scale);
        if sample.rect.h * scale <= room {
            return sample;
        }
    }
    lay(wide / LEAST)
}

/// A sheet with a sample on it. It is as large as it is on a page at 100%, if there is room for that. What is too long
/// to be read then is cut off below.
pub fn paper(
    name: &'static str,
    sample: Option<Rc<Sample>>,
    high: f32,
    desk: &Entity<Desk>,
    cx: &App,
) -> Stateful<Div> {
    let painter = desk.read(cx).painter().clone();
    let says = sample.as_ref().map_or(String::new(), |s| s.text.clone());
    let draw = move |b: Bounds<Pixels>, (), w: &mut Window, cx: &mut App| {
        sample.iter().for_each(|s| show(s, &painter, b, w, cx));
    };
    div()
        .id(name)
        .role(Role::Image)
        .aria_label(says)
        .debug_selector(|| name.to_string())
        .h(size::px(high))
        .flex_none()
        .p(size::px(AIR))
        .rounded(size::px(16.0))
        .bg(on_page().paper)
        .overflow_hidden()
        .child(canvas(|_, _, _| (), draw).size_full())
}

fn show(sample: &Sample, painter: &Rc<RefCell<Painter>>, b: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
    let r = sample.rect;
    let room = |have: Pixels, need: f32| f32::from(have) / need.max(1.0);
    let full = 4.0 / 3.0 * ratio();
    let scale = full.min(room(b.size.width, r.w)).min(room(b.size.height, r.h).max(LEAST * full));
    let mut origin = b.center() - point(px((r.x + r.w / 2.0) * scale), px((r.y + r.h / 2.0) * scale));
    origin.y = origin.y.max(b.top() - px(r.y * scale));
    let (selected, found) = (Marked::default(), IdMap::default());
    let clip = b.dilate(size::px(AIR));
    let view = View {
        layout: &sample.layout,
        page: 0,
        origin,
        scale,
        clip,
        selected: &selected,
        found: &found,
        margins: None,
        signs: false,
        marks: None,
    };
    painter.borrow_mut().page(&view, w, cx);
}
