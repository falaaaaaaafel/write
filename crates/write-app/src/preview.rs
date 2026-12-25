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

/// A sheet with some of the selected words as these changes would make them look. They are as large as
/// they are on a page at 100%, if there is room for that. A sample is as wide as its longest line, up to
/// `width` in points.
pub fn preview(
    name: &'static str,
    (letters, paras): (&[CharChange], &[ParaChange]),
    width: f32,
    desk: &Entity<Desk>,
    cx: &App,
) -> Stateful<Div> {
    let desk = desk.read(cx);
    let sample = desk.session().borrow_mut().sample(letters, paras, width);
    let painter = desk.painter().clone();
    let draw = move |b: Bounds<Pixels>, (), w: &mut Window, cx: &mut App| show(&sample, &painter, b, w, cx);
    div()
        .id(name)
        .role(Role::Image)
        .aria_label(name)
        .debug_selector(|| name.to_string())
        .h(size::px(104.0))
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
    let scale = (4.0 / 3.0 * ratio()).min(room(b.size.width, r.w)).min(room(b.size.height, r.h));
    let origin = b.center() - point(px((r.x + r.w / 2.0) * scale), px((r.y + r.h / 2.0) * scale));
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
