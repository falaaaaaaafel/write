//! The dots, dashes and lines that lead the eye across the space in front of a tab stop.
use std::ops::Range;

/// A sign that can fill such a space, as it is with the look of some tab.
#[derive(Clone, Copy, Debug)]
pub struct Leader {
    pub sign: char,
    /// The look of the tab.
    pub tab: u16,
    /// The look that the sign is drawn in. That is another one when the font of the tab has no such sign.
    pub look: u16,
    pub glyph: u32,
    /// How wide it is in the font.
    pub width: f32,
}

/// Word puts these signs on a grid of quarter points.
const GRID: f32 = 4.0;
/// No page is wider, in points. Files can ask for a stop that is much farther away.
const WIDEST: f32 = 1584.0;

impl Leader {
    /// Where the signs begin that fill the space between two places on a page (TB-08). They stand in columns that
    /// are counted from the left edge of the page, so that those of different lines are below each other. That
    /// leaves some room at both ends.
    pub fn places(&self, space: Range<f32>) -> impl Iterator<Item = f32> + use<> {
        let on_grid = |x: f32| (x.clamp(0.0, WIDEST) * GRID).round() as u32;
        // A sign takes one step more of the grid from a little less than half on.
        let step = (self.width.clamp(0.0, WIDEST) * GRID + 0.54) as u32;
        let columns = match step {
            0 => 0..0,
            _ => on_grid(space.start).div_ceil(step)..on_grid(space.end) / step,
        };
        columns.map(move |n| (n * step) as f32 / GRID)
    }
}
