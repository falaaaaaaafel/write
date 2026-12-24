//! What the mouse finds in a table on the desk: lines to pull, and the places from where cells, rows
//! and columns are selected.
use crate::{
    paint::{View, stroke},
    theme::on_page,
};
use gpui::{Bounds, CursorStyle, Window, fill, point, px, size};
use write_doc::format::LineStyle;
use write_session::{Hold, TableSpot, Unit};

/// How close the mouse must come to a line to take hold of it, in pixels.
pub const NEAR: f32 = 4.0;
/// How far a line has to be pulled to count as more than a click, in pixels.
const MOVES: f32 = 3.0;

/// A line of a table that the mouse has hold of.
pub struct Pull {
    pub page: usize,
    pub spot: TableSpot,
    /// Where it was taken and where the mouse is, on the page.
    pub from: (f32, f32),
    pub now: (f32, f32),
}

impl Pull {
    /// How far it was pulled in the only direction in which it goes.
    fn far(&self) -> f32 {
        match self.spot.hold {
            Hold::Line { .. } => self.now.0 - self.from.0,
            Hold::Foot { .. } => self.now.1 - self.from.1,
            Hold::Select(_) => 0.0,
        }
    }

    /// The same, or none while it may still be a click.
    pub fn by(&self, scale: f32) -> Option<f32> {
        Some(self.far()).filter(|by| by.abs() * scale > MOVES)
    }
}

/// How the mouse looks over this part of a table.
pub fn cursor(hold: &Hold) -> CursorStyle {
    match hold {
        Hold::Line { .. } => CursorStyle::ResizeColumn,
        Hold::Foot { .. } => CursorStyle::ResizeRow,
        Hold::Select(_) => CursorStyle::Arrow,
    }
}

/// Shows what a press would take: a line, or a bar beside what would be selected.
pub fn show(v: &View, spot: &TableSpot, by: f32, w: &mut Window) {
    let (r, ink) = (v.rect(spot.rect), on_page().chosen_edge);
    const BAR: f32 = 3.0;
    let bar = |x, y, wide, high, w: &mut Window| {
        w.paint_quad(fill(Bounds::new(point(x, y), size(wide, high)), ink).corner_radii(px(BAR / 2.0)));
    };
    match spot.hold {
        Hold::Line { .. } => {
            let at = r.origin + point(v.len(by), px(0.0));
            stroke(at, at + point(px(0.0), r.size.height), px(2.0), LineStyle::Single, ink, w);
        }
        Hold::Foot { .. } => {
            let at = r.origin + point(px(0.0), v.len(by));
            stroke(at, at + point(r.size.width, px(0.0)), px(2.0), LineStyle::Single, ink, w);
        }
        Hold::Select(Unit::Column) => bar(r.left(), r.top() - px(BAR + 3.0), r.size.width, px(BAR), w),
        Hold::Select(Unit::Row) => bar(r.left() - px(BAR + 3.0), r.top(), px(BAR), r.size.height, w),
        Hold::Select(_) => bar(r.left() + px(2.0), r.top() + px(2.0), px(BAR), r.size.height - px(4.0), w),
    }
}
