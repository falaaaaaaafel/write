//! What shapes are filled with, and what is done to the colours of pictures before they are drawn.
use super::{Image, Rect};
use std::sync::Arc;
use write_doc::format::Rgb;

/// What a shape is filled with.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    /// A colour, and how much it covers what is behind it.
    Plain(Rgb, f32),
    Blend(Arc<Blend>),
    /// A picture, whose outline and turn are those of the shape.
    Picture(Image),
}

impl Fill {
    /// The colour that text on it has as its ground.
    pub fn ground(&self) -> Option<Rgb> {
        match self {
            Fill::Plain(c, alpha) => (*alpha > 0.5).then_some(*c),
            Fill::Blend(b) => b.mean(),
            Fill::Picture(_) => None,
        }
    }

    /// The same, lighter or darker by a part.
    pub fn shaded(&self, by: f32) -> Fill {
        let end = if by < 0.0 { 0.0 } else { 255.0 };
        let part = |v: u8| (f32::from(v) + (end - f32::from(v)) * by.abs()).round() as u8;
        let shade = |c: Rgb| Rgb(part(c.0), part(c.1), part(c.2));
        match self {
            Fill::Plain(c, alpha) => Fill::Plain(shade(*c), *alpha),
            Fill::Blend(b) => {
                let stops = b.stops.iter().map(|s| Stop { color: shade(s.color), ..*s }).collect();
                Fill::Blend(Arc::new(Blend { stops, ..**b }))
            }
            Fill::Picture(_) => self.clone(),
        }
    }
}

/// Colours that go over into each other.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Blend {
    /// In order, and at least two.
    pub stops: Vec<Stop>,
    pub run: Run,
    /// Whether it turns when the shape is turned.
    pub turns: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stop {
    /// In thousandths of the way.
    pub at: u16,
    pub color: Rgb,
    /// How much it covers what is behind it, up to 255.
    pub alpha: u8,
}

/// The way that a blend takes. Places are in thousandths of the width and height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Run {
    /// Across the shape, in tenths of a degree clockwise from left to right.
    Along(i16),
    /// In circles around the middle, as far as the corners.
    Round,
    /// In frames around a point.
    Frames(i16, i16),
}

impl Blend {
    pub fn new(mut stops: Vec<Stop>, run: Run, turns: bool) -> Option<Self> {
        stops.sort_by_key(|s| s.at);
        (stops.len() > 1).then_some(Blend { stops, run, turns })
    }

    /// Where on the page it begins and ends when it runs across a shape that is turned.
    pub fn ends(&self, area: Rect, turn: f32) -> ((f32, f32), (f32, f32)) {
        let Run::Along(angle) = self.run else { return ((area.x, area.y), (area.x, area.y)) };
        let (sin, cos) = (f32::from(angle) / 10.0).to_radians().sin_cos();
        // The lines of one colour that touch the corners are where it begins and ends.
        let reach = ((area.w * cos).abs() + (area.h * sin).abs()) / 2.0;
        let (x, y) = area.middle();
        let turn = if self.turns { turn } else { 0.0 };
        let at = |by: f32| area.turned(turn, x + cos * by, y + sin * by);
        (at(-reach), at(reach))
    }

    /// Where one that runs in circles has its middle, and how far it goes (GB-03).
    pub fn circle(area: Rect) -> ((f32, f32), f32) {
        (area.middle(), area.w.hypot(area.h) / 2.0)
    }

    /// The colour at a part of the way.
    fn at(&self, t: f32) -> (Rgb, f32) {
        let t = t * 1000.0;
        let after = self.stops.partition_point(|s| f32::from(s.at) <= t);
        let (a, z) = match (after.checked_sub(1).map(|i| self.stops[i]), self.stops.get(after)) {
            (Some(a), Some(z)) => (a, *z),
            (Some(one), None) | (None, Some(&one)) => return (one.color, f32::from(one.alpha) / 255.0),
            (None, None) => return (Rgb(0, 0, 0), 0.0),
        };
        let k = (t - f32::from(a.at)) / f32::from(z.at - a.at).max(1.0);
        let mix = |a: u8, z: u8| f32::from(a) + (f32::from(z) - f32::from(a)) * k;
        let part = |a: u8, z: u8| mix(a, z).round() as u8;
        let color = Rgb(part(a.color.0, z.color.0), part(a.color.1, z.color.1), part(a.color.2, z.color.2));
        (color, mix(a.alpha, z.alpha) / 255.0)
    }

    /// How many pixels one that runs in frames is painted with, in each direction. It has no fine parts.
    pub const SIDE: u32 = 256;

    /// A picture of one that runs in frames: red, green, blue, alpha.
    pub fn pixels(&self) -> Vec<u8> {
        let side = Self::SIDE;
        let Run::Frames(px, py) = self.run else { return vec![0; (side * side * 4) as usize] };
        let (px, py) = (f32::from(px) / 1000.0, f32::from(py) / 1000.0);
        let place = |i: u32, p: f32| ((i as f32 + 0.5) / side as f32 - p).abs() / p.max(1.0 - p);
        let all = (0..side).flat_map(|y| (0..side).map(move |x| (x, y)));
        let pixel = |(x, y)| {
            let (c, alpha) = self.at(place(x, px).max(place(y, py)));
            [c.0, c.1, c.2, (alpha * 255.0).round() as u8]
        };
        all.flat_map(pixel).collect()
    }

    /// What it looks like from afar, unless one mostly sees through it.
    fn mean(&self) -> Option<Rgb> {
        const POINTS: u32 = 16;
        let all: Vec<(Rgb, f32)> = (0..=POINTS).map(|i| self.at(i as f32 / POINTS as f32)).collect();
        let mean = |f: &dyn Fn(&(Rgb, f32)) -> f32| all.iter().map(f).sum::<f32>() / all.len() as f32;
        let part = |f: &dyn Fn(&Rgb) -> u8| mean(&|c| f32::from(f(&c.0))).round() as u8;
        (mean(&|c| c.1) > 0.5).then(|| Rgb(part(&|c| c.0), part(&|c| c.1), part(&|c| c.2)))
    }
}

/// What is done to the colours of a picture. Parts are in thousandths, so that equal wishes compare equal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tone {
    /// From -1000 to 1000.
    pub bright: i16,
    pub contrast: i16,
    pub colors: Colors,
    /// How much of what is behind shows through.
    pub faint: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Colors {
    #[default]
    Own,
    Grey,
    /// From one colour for black to another for white.
    Two(Rgb, Rgb),
    /// Only black and white: what is at least this bright is white.
    Ink(u16),
}

impl Tone {
    /// Whether nothing is done at all.
    pub fn is_plain(&self) -> bool {
        *self == Tone::default()
    }

    /// Changes pixels of red, green, blue and alpha.
    pub fn apply(&self, pixels: &mut [u8]) {
        if self.is_plain() {
            return;
        }
        // GB-04: Word's PDF files show how it does this. Washed out, black is 205 and the steps are 0.3 as large.
        let part = |v: i16| f32::from(v.clamp(-1000, 1000)) / 1000.0;
        let (up, contrast) = (part(self.bright) / 2.0, part(self.contrast));
        let steep = if contrast < 0.0 { 1.0 + contrast } else { 1.0 / (1.0 - contrast).max(0.002) };
        let shown: Vec<u8> = (0..=255u8)
            .map(|v| (((f32::from(v) / 255.0 + up - 0.5) * steep + 0.5 + up) * 255.0).round().clamp(0.0, 255.0) as u8)
            .collect();
        let through = 1.0 - f32::from(self.faint.min(1000)) / 1000.0;
        for p in pixels.as_chunks_mut::<4>().0 {
            let light = 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]);
            let mix = |a: u8, z: u8| (f32::from(a) + (f32::from(z) - f32::from(a)) * light / 255.0).round() as u8;
            let [r, g, b] = match self.colors {
                Colors::Own => [p[0], p[1], p[2]],
                Colors::Grey => [light.round() as u8; 3],
                Colors::Two(a, z) => [mix(a.0, z.0), mix(a.1, z.1), mix(a.2, z.2)],
                Colors::Ink(at) => [if light / 255.0 >= f32::from(at) / 1000.0 { 255 } else { 0 }; 3],
            };
            let own = [r, g, b].map(|v| shown[usize::from(v)]);
            p[..3].copy_from_slice(&own);
            p[3] = (f32::from(p[3]) * through).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toned(t: Tone, c: [u8; 3]) -> [u8; 4] {
        let mut p = [c[0], c[1], c[2], 255];
        t.apply(&mut p);
        p
    }

    /// Colours before, and in a PDF file that Word wrote.
    #[test]
    fn a_picture_is_washed_out_as_word_does_it() {
        let washed = Tone { bright: 700, contrast: -700, ..Default::default() };
        for (before, after) in [
            ([220, 30, 30], [255, 214, 214]),
            ([30, 160, 60], [214, 253, 223]),
            ([40, 70, 200], [217, 226, 255]),
            ([240, 200, 20], [255, 255, 211]),
        ] {
            let ours = toned(washed, before);
            assert!(ours.iter().zip(after).all(|(a, b)| a.abs_diff(b) <= 1), "{before:?}: {ours:?}, not {after:?}");
        }
    }

    #[test]
    fn a_picture_is_grey_as_word_does_it() {
        let grey = Tone { colors: Colors::Grey, ..Default::default() };
        for (before, after) in
            [([12, 51, 160], 49), ([243, 51, 160], 98), ([12, 204, 160], 159), ([243, 204, 160], 208)]
        {
            let ours = toned(grey, before);
            assert!(ours[..3].iter().all(|v| v.abs_diff(after) <= 2), "{before:?}: {ours:?}, not {after}");
        }
    }

    #[test]
    fn two_colours_and_a_part_of_what_is_behind() {
        // Word shows these at half strength on white.
        let t = Tone {
            colors: Colors::Two(Rgb(0x1F, 0x38, 0x64), Rgb(0xFF, 0xD9, 0x66)),
            faint: 500,
            ..Default::default()
        };
        for (before, after) in [([12, 51, 160], [162, 168, 174]), ([243, 204, 160], [232, 219, 175])] {
            let ours = toned(t, before);
            let on_white = [ours[0], ours[1], ours[2]].map(|v| ((u16::from(v) + 255) / 2) as u8);
            assert!(on_white.iter().zip(after).all(|(a, b)| a.abs_diff(b) <= 5), "{on_white:?}, not {after:?}");
        }
    }

    #[test]
    fn a_blend_runs_from_corner_to_corner() {
        let stop = |at, v| Stop { at, color: Rgb(v, v, v), alpha: 255 };
        let b = Blend::new(vec![stop(1000, 200), stop(0, 0), stop(500, 50)], Run::Along(900), true).unwrap();
        assert_eq!((b.at(-1.0).0, b.at(0.25).0, b.at(0.75).0, b.at(2.0).0), {
            let g = |v| Rgb(v, v, v);
            (g(0), g(25), g(125), g(200))
        });
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        let area = Rect::new(10.0, 20.0, 100.0, 50.0);
        let (from, to) = b.ends(area, 0.0);
        assert!(near(from, (60.0, 20.0)) && near(to, (60.0, 70.0)));
        // Turned by a quarter, what was at the top is at the right.
        let (from, to) = b.ends(area, 90.0);
        assert!(near(from, (85.0, 45.0)) && near(to, (35.0, 45.0)));
    }
}
