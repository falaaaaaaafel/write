//! Where the pages lie on the desk. All sizes are in pixels of the window.
use crate::size::ratio;
use std::ops::Range;
use write_layout::object::Rect;

/// Pixels per point at 100%.
pub const PER_POINT: f32 = 96.0 / 72.0;
const GAP: f32 = 22.0;
const TOP: f32 = 8.0;
const SIDE: f32 = 24.0;
/// The strip at the foot of the desk where the page count and the zoom float over the pages.
pub fn foot() -> f32 {
    54.0 * ratio()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zoom {
    /// A fixed scale; 1 is 100%.
    Free(f32),
    /// As wide as the desk.
    Width,
    /// One whole page.
    Page,
    /// Several pages next to each other.
    Many,
}

pub const LEAST: f32 = 0.1;
pub const MOST: f32 = 5.0;

impl Zoom {
    /// The scale for pages of these sizes, in points, on a desk with this much room.
    pub fn scale(self, pages: &[(f32, f32)], at: usize, room: (f32, f32)) -> f32 {
        let widest = pages.iter().map(|p| p.0).fold(1.0, f32::max) * PER_POINT;
        let (w, h) = pages.get(at).copied().unwrap_or((612.0, 792.0));
        let whole = |across: f32| {
            let side = (room.0 - 2.0 * SIDE - (across - 1.0) * GAP) / across / (w * PER_POINT);
            side.min((room.1 - TOP - foot()) / (h * PER_POINT))
        };
        let s = match self {
            Zoom::Free(s) => s,
            Zoom::Width => (room.0 - 2.0 * SIDE) / widest,
            Zoom::Page => whole(1.0),
            Zoom::Many => whole(3.0).min(whole(2.0)),
        };
        s.clamp(LEAST, MOST)
    }
}

/// How the pages lie on the desk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rows {
    /// One below the other.
    One,
    /// As many next to each other as there is room for.
    Many { from_right: bool },
}

#[derive(Default, Debug)]
pub struct Spread {
    pub scale: f32,
    /// Where each page is, from the top left of the desk.
    pub pages: Vec<Rect>,
    pub size: (f32, f32),
}

impl Spread {
    pub fn new(sizes: &[(f32, f32)], scale: f32, room: f32, rows_of: Rows) -> Spread {
        let k = scale * PER_POINT;
        let many = rows_of != Rows::One;
        let mut rows: Vec<(Range<usize>, f32, f32)> = Vec::new();
        for (i, (w, h)) in sizes.iter().map(|(w, h)| (w * k, h * k)).enumerate() {
            match rows.last_mut() {
                Some((r, width, height)) if many && *width + GAP + w <= room - 2.0 * SIDE => {
                    r.end = i + 1;
                    *width += GAP + w;
                    *height = height.max(h);
                }
                _ => rows.push((i..i + 1, w, h)),
            }
        }
        // All rows start where the widest one does, so that a short last row does not jump.
        let widest = rows.iter().map(|r| r.1).fold(0.0, f32::max);
        let full = (widest + 2.0 * SIDE).max(room);
        let (mut pages, mut y) = (Vec::with_capacity(sizes.len()), TOP);
        for (r, width, height) in rows {
            let mut x = if many { (full - widest) / 2.0 } else { (full - width) / 2.0 };
            for i in r {
                let (w, h) = (sizes[i].0 * k, sizes[i].1 * k);
                let left = if rows_of == (Rows::Many { from_right: true }) { full - x - w } else { x };
                pages.push(Rect::new(left.round(), y.round(), w, h));
                x += w + GAP;
            }
            y += height + GAP;
        }
        Spread { scale, pages, size: (full, y - GAP + foot()) }
    }

    /// Points on the page to pixels.
    pub fn factor(&self) -> f32 {
        self.scale * PER_POINT
    }

    /// The pages that show between two heights.
    pub fn visible(&self, top: f32, bottom: f32) -> Range<usize> {
        // Pages in one row can differ in height, so their lower edges are not in order.
        let from = self.pages.iter().position(|p| p.bottom() >= top).unwrap_or(self.pages.len());
        let to = self.pages.partition_point(|p| p.y < bottom);
        from..to.max(from)
    }

    /// The page closest to a point.
    pub fn nearest(&self, x: f32, y: f32) -> Option<usize> {
        let far = |p: &Rect| {
            let away = |v: f32, a: f32, z: f32| (a - v).max(v - z).max(0.0);
            away(x, p.x, p.right()) + away(y, p.y, p.bottom())
        };
        let near = self.visible(y - 2.0 * GAP - 1.0, y + 2.0 * GAP + 1.0);
        let all = if near.is_empty() { 0..self.pages.len() } else { near };
        all.min_by(|a, b| far(&self.pages[*a]).total_cmp(&far(&self.pages[*b])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A4: (f32, f32) = (595.0, 842.0);

    #[test]
    fn one_below_the_other() {
        let s = Spread::new(&[A4, (842.0, 595.0), A4], 1.0, 1400.0, Rows::One);
        assert_eq!(s.pages.len(), 3);
        assert!(s.pages.windows(2).all(|p| p[1].y >= p[0].bottom() + GAP - 1.0));
        for p in &s.pages {
            assert!((p.x + p.w / 2.0 - 700.0).abs() < 1.0, "centred");
        }
        assert_eq!(s.visible(0.0, 100.0), 0..1);
        assert_eq!(s.nearest(700.0, s.pages[1].y + 10.0), Some(1));
        assert_eq!(s.nearest(0.0, 1e9), Some(2));
        // The end of the last page can be brought above what floats over the foot of the desk.
        assert!(s.size.1 >= s.pages[2].bottom() + foot() - 1.0);
    }

    #[test]
    fn side_by_side() {
        let s = Spread::new(&[A4; 5], 0.4, 1200.0, Rows::Many { from_right: false });
        assert_eq!(s.pages[0].y, s.pages[1].y);
        assert!(s.pages[4].y >= s.pages[0].y);
        assert_eq!(s.nearest(s.pages[1].x + 5.0, 50.0), Some(1));
        // A book that opens on the other side goes on to the left, and so does a row that is not full.
        let r = Spread::new(&[A4; 5], 0.4, 1200.0, Rows::Many { from_right: true });
        assert!(r.pages[1].x < r.pages[0].x && r.pages[0].y == r.pages[1].y);
        assert_eq!(r.pages[3].x, r.pages[0].x);
        assert_eq!(r.nearest(r.pages[1].x + 5.0, 50.0), Some(1));
        assert_eq!(r.size, s.size);
    }

    #[test]
    fn fits_the_desk() {
        let room = (900.0, 700.0);
        let k = |z: Zoom| z.scale(&[A4, (842.0, 595.0)], 0, room) * PER_POINT;
        assert!(842.0 * k(Zoom::Width) <= room.0);
        assert!(842.0 * k(Zoom::Page) <= room.1 - TOP - foot() + 1.0);
        assert!(k(Zoom::Many) <= k(Zoom::Page));
        assert_eq!(Zoom::Free(90.0).scale(&[A4], 0, room), MOST);
    }
}
