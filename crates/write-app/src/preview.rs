//! Some words with a look that is being tried on, drawn as the pages draw them.
use crate::{
    desk::Desk,
    paint::{Painter, View},
    size::{self, ratio},
    theme::on_page,
};
use gpui::{App, Bounds, Div, Entity, Pixels, Role, Stateful, Window, canvas, div, point, prelude::*, px};
use std::{cell::RefCell, rc::Rc};
use write_doc::{CharChange, model::IdMap};
use write_session::{Marked, ONE_LINE, Sample};

/// The room around the words on their sheet.
const AIR: f32 = 16.0;
/// How much smaller than on a page the words of a long text are at most.
pub const LEAST: f32 = 0.6;

/// A sheet with some of the selected words as these changes would make them look, on one line.
pub fn preview(name: &'static str, changes: &[CharChange], desk: &Entity<Desk>, cx: &App) -> Stateful<Div> {
    let sample = desk.read(cx).session().borrow_mut().sample(changes, &[], ONE_LINE);
    sample_sheet(name, Some(Rc::new(sample)), 104.0, 0.0, desk, cx).aria_label(name)
}

/// Lays out what is to stand on a sheet that is so high, in lines as wide as these points. If it is too long for that, the
/// lines get longer instead, and the letters smaller with them.
pub fn fitted(wide: f32, high: f32, lay: impl FnMut(f32) -> Sample) -> Sample {
    fit(wide, (high - 2.0 * AIR) * 0.75, lay, |s| s.rect.h)
}

fn fit<S>(wide: f32, room: f32, mut lay: impl FnMut(f32) -> S, high: impl Fn(&S) -> f32) -> S {
    for scale in [1.0, 0.8] {
        let sample = lay(wide / scale);
        if high(&sample) * scale <= room {
            return sample;
        }
    }
    lay(wide / LEAST)
}

/// How large something is drawn that would be `full` on a page, but may be no smaller than a part of that. It has so much
/// room, and needs so much, across and down.
fn scale(full: f32, least: f32, room: (f32, f32), need: (f32, f32)) -> f32 {
    let of = |have: f32, need: f32| have / need.max(1.0);
    full.min(of(room.0, need.0)).min(of(room.1, need.1).max(least * full))
}

/// A sheet with a sample on it. It is as large as it is on a page at 100% if there is room for that, or else smaller, but
/// not below the part `least` of that. What has no room then is cut off below.
pub fn sample_sheet(
    name: &'static str,
    sample: Option<Rc<Sample>>,
    high: f32,
    least: f32,
    desk: &Entity<Desk>,
    cx: &App,
) -> Stateful<Div> {
    let painter = desk.read(cx).painter().clone();
    let says = sample.as_ref().map_or("Nothing is chosen yet".into(), |s| s.text.clone());
    let draw = move |b: Bounds<Pixels>, (), w: &mut Window, cx: &mut App| {
        sample.iter().for_each(|s| show(s, least, &painter, b, w, cx));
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

fn show(sample: &Sample, least: f32, painter: &Rc<RefCell<Painter>>, b: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
    let r = sample.rect;
    let room = (f32::from(b.size.width), f32::from(b.size.height));
    let scale = scale(4.0 / 3.0 * ratio(), least, room, (r.w, r.h));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Lays out a text of so many letters that are 10 wide in lines that are 20 high.
    fn lay(letters: f32) -> impl Fn(f32) -> (f32, f32) {
        move |wide| (wide, (letters / (wide / 10.0).floor()).ceil() * 20.0)
    }

    #[test]
    fn a_long_text_gets_longer_lines_and_no_more_than_that() {
        let wide = |letters| fit(400.0, 100.0, lay(letters), |s| s.1).0;
        // Five lines of forty letters fit, six of fifty do when they are smaller, and then it is as small as it gets.
        assert_eq!([wide(40.0), wide(200.0)], [400.0, 400.0]);
        assert_eq!([wide(201.0), wide(300.0)], [500.0, 500.0]);
        assert_eq!([wide(301.0), wide(100_000.0)].map(f32::round), [667.0, 667.0]);
    }

    #[test]
    fn a_sample_is_as_large_as_on_a_page_where_there_is_room() {
        assert_eq!(scale(1.5, 0.0, (300.0, 90.0), (100.0, 20.0)), 1.5);
        assert_eq!(scale(1.5, 0.0, (300.0, 90.0), (300.0, 20.0)), 1.0);
        // Large letters are seen with all of them. Of a long text the end can be missing, but never a side.
        assert_eq!(scale(1.5, 0.0, (300.0, 90.0), (100.0, 180.0)), 0.5);
        assert_eq!(scale(1.5, LEAST, (300.0, 90.0), (100.0, 180.0)), 0.6 * 1.5);
        assert_eq!(scale(1.5, LEAST, (300.0, 90.0), (600.0, 180.0)), 0.5);
        assert_eq!(scale(1.5, LEAST, (300.0, 90.0), (0.0, 0.0)), 1.5);
    }
}
