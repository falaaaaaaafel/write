//! The selected picture on the desk: the frame with its handles, and what comes of pulling at it.
use crate::{
    paint::{View, stroke},
    theme::on_page,
};
use gpui::{Bounds, CursorStyle, PathBuilder, Pixels, Point, Window, fill, point, px, quad, size};
use write_doc::format::LineStyle;
use write_layout::{Caret, Rect};
use write_session::Picture;

/// Which sides a handle pulls: -1 is left or top, 1 is right or bottom, and 0 is neither.
pub type Side = (f32, f32);

/// Corners first, as they count when there is no room for all.
const SIDES: [Side; 8] =
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
/// How large a handle is, and how far from its middle it can be taken, in pixels.
const HANDLE: f32 = 11.0;
const REACH: f32 = 12.0;
/// Shorter sides than this have no handle in their middle.
const SHORT: f32 = 48.0;
/// The least and the most that a side can measure, in points.
const SIZES: (f32, f32) = (4.0, 1584.0);
/// How close to a margin or the middle a picture must come to go there, in pixels.
const NEAR: f32 = 6.0;

/// A picture that the mouse has hold of.
pub struct Grab {
    pub picture: Picture,
    /// The handle, or none when the picture itself moves.
    pub side: Option<Side>,
    /// Where it was taken, on the desk before scrolling.
    pub from: (f32, f32),
    /// Where the mouse was pressed in the window, and where it is.
    pub down: Point<Pixels>,
    pub now: Point<Pixels>,
    /// Whether it went further than in a click.
    pub going: bool,
}

/// What would come of letting go now.
pub struct Outcome {
    pub page: usize,
    pub rect: Rect,
    /// Lines that the picture keeps to, across and down.
    pub guides: (Option<f32>, Option<f32>),
    /// The place in the text where it would go.
    pub landing: Option<Caret>,
}

/// The corners of a picture on its page, clockwise from the top left.
fn corners(r: Rect, turn: f32) -> [(f32, f32); 4] {
    [(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())].map(|(x, y)| r.turned(turn, x, y))
}

/// The room that a turned picture takes up.
pub fn extent(r: Rect, turn: f32) -> Rect {
    let c = corners(r, turn);
    let (x, y) = (c.iter().fold(f32::MAX, |m, p| m.min(p.0)), c.iter().fold(f32::MAX, |m, p| m.min(p.1)));
    let (right, bottom) = (c.iter().fold(f32::MIN, |m, p| m.max(p.0)), c.iter().fold(f32::MIN, |m, p| m.max(p.1)));
    Rect::new(x, y, right - x, bottom - y)
}

/// The handles of a picture that is drawn this large, and where they are on the page.
fn handles(p: &Picture, scale: f32) -> impl Iterator<Item = (Side, (f32, f32))> {
    let r = p.rect;
    let room = move |s: &Side| (s.0 != 0.0 || r.w * scale >= SHORT) && (s.1 != 0.0 || r.h * scale >= SHORT);
    let turn = p.turn;
    SIDES
        .into_iter()
        .filter(room)
        .map(move |s| (s, r.turned(turn, r.x + r.w * (s.0 + 1.0) / 2.0, r.y + r.h * (s.1 + 1.0) / 2.0)))
}

/// The handle at a place on the page.
pub fn handle_at(p: &Picture, scale: f32, (x, y): (f32, f32)) -> Option<Side> {
    // A small picture keeps a part in its middle by which to move it.
    let reach = REACH.min(p.rect.w.min(p.rect.h) * scale / 3.0).max(4.0) / scale;
    handles(p, scale).find(|(_, h)| (h.0 - x).hypot(h.1 - y) <= reach).map(|h| h.0)
}

/// How the mouse looks over a handle.
pub fn cursor(p: &Picture, side: Side) -> CursorStyle {
    let way = side.1.atan2(side.0).to_degrees() + p.turn;
    match (way / 45.0).round().rem_euclid(4.0) as i32 {
        1 => CursorStyle::ResizeUpLeftDownRight,
        2 => CursorStyle::ResizeUpDown,
        3 => CursorStyle::ResizeUpRightDownLeft,
        _ => CursorStyle::ResizeLeftRight,
    }
}

/// The picture after its handle was pulled this far. What is across from the handle stays in place.
pub fn resized(p: &Picture, side: Side, (dx, dy): (f32, f32)) -> Rect {
    let r = p.rect;
    let (sin, cos) = p.turn.to_radians().sin_cos();
    let (dx, dy) = (side.0 * (dx * cos + dy * sin), side.1 * (dy * cos - dx * sin));
    let (mut w, mut h) = (r.w + dx, r.h + dy);
    if side.0 != 0.0 && side.1 != 0.0 && (p.image || p.keeps_shape) {
        let by = 1.0 + (dx * r.w + dy * r.h) / (r.w * r.w + r.h * r.h);
        let by = by.min(SIZES.1 / r.w.max(r.h)).max(SIZES.0 / r.w.min(r.h));
        (w, h) = (r.w * by, r.h * by);
    }
    let (w, h) = (w.clamp(SIZES.0, SIZES.1), h.clamp(SIZES.0, SIZES.1));
    let (gx, gy) = (side.0 * (w - r.w) / 2.0, side.1 * (h - r.h) / 2.0);
    let (x, y) = r.middle();
    Rect::new(x + gx * cos - gy * sin - w / 2.0, y + gx * sin + gy * cos - h / 2.0, w, h)
}

/// Lets a picture that comes close to the margins or to the middle go there. Returns the lines that it
/// keeps to then.
pub fn guided(r: Rect, body: Rect, scale: f32) -> (Rect, (Option<f32>, Option<f32>)) {
    let along = |at: f32, len: f32, from: f32, room: f32| {
        let places = [0.0, 0.5, 1.0].map(|k| (from + room * k, from + (room - len) * k - at));
        let best = places.into_iter().min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
        best.filter(|b| b.1.abs() * scale <= NEAR)
    };
    let (x, y) = (along(r.x, r.w, body.x, body.w), along(r.y, r.h, body.y, body.h));
    (r.moved(x.map_or(0.0, |x| x.1), y.map_or(0.0, |y| y.1)), (x.map(|x| x.0), y.map(|y| y.0)))
}

/// A line around a picture, with a light tint while it is on its way.
fn outline(v: &View, r: Rect, turn: f32, tinted: bool, w: &mut Window) {
    let t = on_page();
    if turn.rem_euclid(180.0) == 0.0 {
        let tint = if tinted { t.accent.opacity(0.12) } else { gpui::transparent_black() };
        w.paint_quad(quad(v.rect(r), px(0.0), tint, px(1.5), t.accent, gpui::BorderStyle::Solid));
        return;
    }
    let all = corners(r, turn).map(|(x, y)| v.at(x, y));
    let mut paths = vec![(PathBuilder::stroke(px(1.5)), t.accent)];
    if tinted {
        paths.insert(0, (PathBuilder::fill(), t.accent.opacity(0.12)));
    }
    for (mut path, ink) in paths {
        path.add_polygon(&all, true);
        if let Ok(path) = path.build() {
            w.paint_path(path, ink);
        }
    }
}

/// Draws the frame of the selected picture and, when it can be changed, its handles.
pub fn frame(v: &View, p: &Picture, w: &mut Window) {
    let t = on_page();
    outline(v, p.rect, p.turn, false, w);
    if !p.changeable {
        return;
    }
    for (_, (x, y)) in handles(p, v.scale) {
        let side = px(HANDLE);
        let b = Bounds::new(v.at(x, y) - point(side / 2.0, side / 2.0), size(side, side));
        let under = b.dilate(px(1.0)) + point(px(0.0), px(1.0));
        w.paint_quad(fill(under, t.shade.opacity(0.22)).corner_radii(side));
        w.paint_quad(quad(b, side / 2.0, t.paper, px(2.0), t.accent, gpui::BorderStyle::Solid));
    }
}

/// Draws what would come of letting go now.
pub fn ghost(v: &View, o: &Outcome, turn: f32, w: &mut Window) {
    let t = on_page();
    let long = v.layout.pages[o.page].size;
    if let Some(x) = o.guides.0 {
        stroke(v.at(x, 0.0), v.at(x, long.1), px(1.0), LineStyle::Single, t.rose, w);
    }
    if let Some(y) = o.guides.1 {
        stroke(v.at(0.0, y), v.at(long.0, y), px(1.0), LineStyle::Single, t.rose, w);
    }
    outline(v, o.rect, turn, true, w);
}

/// Shows the place in the text where something would go that is let go now.
pub fn landing(v: &View, c: &Caret, w: &mut Window) {
    let wide = px(3.0);
    let bar = Bounds::new(v.at(c.x, c.top) - point(wide / 2.0, px(0.0)), size(wide, v.len(c.height)));
    w.paint_quad(fill(bar, on_page().rose).corner_radii(wide / 2.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(turn: f32) -> Picture {
        let para = write_doc::Document::new(write_doc::Paper::A4).snapshot().body().paras()[0].id;
        Picture {
            at: write_doc::Pos { para, at: 0 },
            page: 0,
            rect: Rect::new(100.0, 100.0, 80.0, 60.0),
            turn,
            floats: true,
            wrapping: None,
            changeable: true,
            image: true,
            keeps_shape: true,
            alt: String::new(),
        }
    }

    fn near(a: Rect, b: Rect) {
        let close = |x: f32, y: f32| (x - y).abs() < 0.01;
        assert!(close(a.x, b.x) && close(a.y, b.y) && close(a.w, b.w) && close(a.h, b.h), "{a:?} is not {b:?}");
    }

    #[test]
    fn pulling_handles() {
        let p = picture(0.0);
        near(resized(&p, (1.0, 0.0), (20.0, 99.0)), Rect::new(100.0, 100.0, 100.0, 60.0));
        near(resized(&p, (-1.0, 0.0), (20.0, 0.0)), Rect::new(120.0, 100.0, 60.0, 60.0));
        near(resized(&p, (0.0, -1.0), (0.0, -30.0)), Rect::new(100.0, 70.0, 80.0, 90.0));
        // Corners keep the shape, and never turn a picture inside out.
        near(resized(&p, (1.0, 1.0), (40.0, 30.0)), Rect::new(100.0, 100.0, 120.0, 90.0));
        near(resized(&p, (-1.0, -1.0), (-80.0, -60.0)), Rect::new(20.0, 40.0, 160.0, 120.0));
        let least = resized(&p, (1.0, 1.0), (-500.0, -500.0));
        assert!((least.h - 4.0).abs() < 0.01 && (least.w / least.h - 80.0 / 60.0).abs() < 0.01);
        // One that lies on its side gets wider when its right side, now the bottom, goes down.
        let p = picture(90.0);
        let r = resized(&p, (1.0, 0.0), (0.0, 20.0));
        near(extent(r, 90.0), Rect::new(110.0, 90.0, 60.0, 100.0));
    }

    #[test]
    fn handles_and_what_the_mouse_shows() {
        let p = picture(0.0);
        assert_eq!(handle_at(&p, 1.0, (182.0, 162.0)), Some((1.0, 1.0)));
        assert_eq!(handle_at(&p, 1.0, (140.0, 98.0)), Some((0.0, -1.0)));
        assert_eq!(handle_at(&p, 1.0, (140.0, 130.0)), None);
        // From far away there are only corners.
        assert_eq!(handle_at(&p, 0.4, (140.0, 98.0)), None);
        assert_eq!(cursor(&p, (1.0, 1.0)), CursorStyle::ResizeUpLeftDownRight);
        assert_eq!(cursor(&p, (-1.0, 1.0)), CursorStyle::ResizeUpRightDownLeft);
        assert_eq!(cursor(&p, (0.0, -1.0)), CursorStyle::ResizeUpDown);
        let p = picture(90.0);
        assert_eq!(cursor(&p, (0.0, -1.0)), CursorStyle::ResizeLeftRight);
        // The top left corner is now at the top right.
        assert_eq!(handle_at(&p, 1.0, (170.0, 90.0)), Some((-1.0, -1.0)));
    }

    #[test]
    fn keeping_to_the_margins() {
        let body = Rect::new(72.0, 72.0, 400.0, 600.0);
        let at = |x, y| Rect::new(x, y, 100.0, 50.0);
        assert_eq!(guided(at(75.0, 300.0), body, 1.0), (at(72.0, 300.0), (Some(72.0), None)));
        assert_eq!(guided(at(220.0, 619.0), body, 1.0), (at(222.0, 622.0), (Some(272.0), Some(672.0))));
        assert_eq!(guided(at(90.0, 90.0), body, 1.0), (at(90.0, 90.0), (None, None)));
    }
}
