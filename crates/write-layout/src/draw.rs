//! What a laid out page looks like, whatever it is drawn on.
//!
//! The order in which things cover each other, the colours that a document leaves open and the lines
//! that belong to letters are settled here. A [`Canvas`] only puts them down.
use crate::{
    fonts::Face,
    line::ParaBox,
    object::{Art, Image, Outline, Rect, Shape},
    page::{CellAt, Layout, Placed, What},
    shape::{Cluster, Kind, Look, Object},
};
use std::sync::Arc;
use write_doc::format::{Border, CharFormat, LineStyle, Rgb};

/// What pages are drawn on. Places are in points from the top left corner of the page, and what comes
/// later covers what came before.
pub trait Canvas {
    /// Says what the calls that follow draw. Without a wish for it, nothing of it is drawn.
    fn begins(&mut self, _: &Placed) -> bool {
        true
    }
    /// Whether anything in an area would show.
    fn shows(&self, _: Rect) -> bool {
        true
    }
    fn fill(&mut self, area: Rect, color: Rgb);
    /// A line across or down, centred between two points. Its colour is settled already.
    fn rule(&mut self, from: (f32, f32), to: (f32, f32), border: &Border, color: Rgb);
    /// The letters of one line.
    fn letters(&mut self, para: &ParaBox, letters: &[Letter]);
    /// A picture, and whether it could be drawn.
    fn image(&mut self, area: Rect, image: &Image) -> bool;
    fn shape(&mut self, area: Rect, shape: &Shape);
    /// Holds the place of something that cannot be drawn, by name.
    fn missing(&mut self, area: Rect, name: &str);
    /// Called for each cell, before what is in it is drawn.
    fn cell(&mut self, _: &CellAt, _ground: Option<Rgb>) {}
    /// Called for line `n` of a paragraph at a place, before its letters are drawn.
    fn line(&mut self, _: &ParaBox, _n: usize, _at: (f32, f32), _ground: Option<Rgb>) {}
}

/// A letter with its place on the baseline.
#[derive(Clone, Copy)]
pub struct Letter<'a> {
    pub glyph: u32,
    pub x: f32,
    pub y: f32,
    pub color: Rgb,
    pub look: &'a Look,
    pub face: &'a Arc<Face>,
    /// What it stands for.
    pub cluster: &'a Cluster,
    /// Whether it belongs to the number or sign in front of a paragraph in a list.
    pub label: bool,
}

impl Letter<'_> {
    /// How wide a line around a letter is that makes it bold. Word does that itself when the font has no
    /// bold face.
    pub fn thickening(&self) -> Option<f32> {
        (self.look.format.bold && self.face.weight < 600).then_some(self.look.size / 30.0)
    }
    /// How far the top of a letter leans to the right, in parts of its height. Word slants letters itself
    /// when the font has no italic face.
    pub fn slant(&self) -> f32 {
        if self.look.format.italic && !self.face.italic { 0.21 } else { 0.0 }
    }
}

/// Draws a page.
pub fn page(layout: &Layout, page: usize, on: &mut impl Canvas) {
    // Coloured areas so far, to choose between black and white for text without a colour.
    let mut fills: Vec<(Rect, Rgb)> = Vec::new();
    for item in &layout.pages[page].items {
        if !on.begins(item) {
            continue;
        }
        match &item.what {
            What::Fill { rect, color } => {
                on.fill(*rect, *color);
                fills.push((*rect, *color));
            }
            What::Cell(c) => on.cell(c, ground(&fills, c.rect.x + 1.0, c.rect.y + 1.0)),
            What::Rule { from, to, border } => {
                on.rule(*from, *to, border, ink(border.color, ground(&fills, from.0, from.1)));
            }
            What::Art { rect, art: a, .. } => {
                if let Art::Shape(s) = &**a
                    && let Some((c, alpha)) = s.fill
                    && alpha > 0.5
                {
                    fills.push((*rect, c));
                }
                art(*rect, a, on);
            }
            What::Text { para, lines, x, y } => {
                for n in lines.clone() {
                    let l = &para.lines[n];
                    // Letters can stand out of their line, for example in tight line spacing.
                    let area = Rect::new(*x - 36.0, y + l.top - l.height, para.width + 72.0, l.height * 3.0);
                    if on.shows(area) {
                        let ground = ground(&fills, x + 1.0, y + l.top + l.height / 2.0);
                        line(&layout.faces, para, n, (*x, y + l.top), ground, on);
                    }
                }
            }
        }
    }
}

/// Draws an image, a shape or a group of them.
pub fn art(area: Rect, art: &Art, on: &mut impl Canvas) {
    match art {
        Art::Image(i) => {
            let (w, h) = around((area.w, area.h), i.turn);
            let (x, y) = area.middle();
            if !on.shows(Rect::new(x - w / 2.0, y - h / 2.0, w, h)) {
                return;
            }
            if !on.image(area, i) {
                let kind = i.part.rsplit('.').next().unwrap_or("").to_uppercase();
                on.missing(area, &format!("{kind} picture"));
            }
            if i.line.is_some() {
                on.shape(area, &Shape { outline: Outline::Rect, fill: None, line: i.line, turn: i.turn, text: None });
            }
        }
        Art::Shape(s) => {
            if s.turn != 0.0 || on.shows(Rect::new(area.x - 4.0, area.y - 4.0, area.w + 8.0, area.h + 8.0)) {
                on.shape(area, s);
            }
        }
        Art::Group(all) => all.iter().for_each(|(place, a)| self::art(place.moved(area.x, area.y), a, on)),
        Art::Missing(name) => on.missing(area, name),
    }
}

/// The size of the upright box around something that is turned.
pub fn around(size: (f32, f32), degrees: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (sin, cos) = (sin.abs(), cos.abs());
    (size.0 * cos + size.1 * sin, size.0 * sin + size.1 * cos)
}

/// A stretch of a line that looks the same.
pub struct Span<T> {
    pub from: f32,
    pub to: f32,
    pub what: T,
}

/// Adds a stretch to a list, joining it to the last one if they touch and look the same.
pub fn extend<T: PartialEq>(v: &mut Vec<Span<T>>, from: f32, to: f32, what: T) {
    match v.last_mut() {
        Some(s) if s.what == what && (s.to - from).abs() < 0.05 => s.to = to,
        Some(s) if s.what == what && (s.from - to).abs() < 0.05 => s.from = from,
        _ => v.push(Span { from, to, what }),
    }
}

/// A line above, through or under letters.
#[derive(Clone, Copy, PartialEq)]
struct Stripe {
    y: f32,
    border: Border,
}

fn line(faces: &[Arc<Face>], para: &ParaBox, n: usize, (x, y): (f32, f32), ground: Option<Rgb>, on: &mut impl Canvas) {
    let (l, shaped) = (&para.lines[n], &*para.shaped);
    let base = y + l.base;
    let mut backs: Vec<Span<(Rgb, u16)>> = Vec::new();
    let mut boxes: Vec<Span<(Border, u16)>> = Vec::new();
    let mut stripes: Vec<Span<(Stripe, Rgb)>> = Vec::new();
    let mut letters: Vec<Letter> = Vec::new();
    let mut across: Vec<(f32, f32, f32)> = Vec::new();
    for item in l.pieces.iter().flat_map(|p| &p.items) {
        let mut n = item.clusters.start;
        para.each(item, |c, a, z| {
            let label = n < shaped.label;
            n += 1;
            let look = &shaped.looks[usize::from(c.look)];
            let face = &faces[usize::from(look.face.0)];
            let f = &*look.format;
            let back = f.highlight.or(f.shade);
            if let Some(back) = back {
                extend(&mut backs, a, z, (back, c.look));
            }
            if let Some(b) = f.border {
                extend(&mut boxes, a, z, (b, c.look));
            }
            let color = ink(f.color, back.or(ground));
            for s in lines_of(f, look, face, c.kind) {
                extend(&mut stripes, a, z, (s, s.border.color.unwrap_or(color)));
            }
            if let Kind::Object(o) = c.kind {
                if let Object::Rule(_) = shaped.objects[usize::from(o)] {
                    across.push((a, if z > a { z } else { para.width }, base - look.up * 0.3));
                }
                return;
            }
            if c.kind == Kind::SoftHyphen && z <= a {
                return;
            }
            letters.extend(shaped.glyphs[c.glyphs.start as usize..c.glyphs.end as usize].iter().map(|g| Letter {
                glyph: g.id,
                x: x + a + g.x,
                y: base - look.rise - g.y,
                color,
                look,
                face,
                cluster: c,
                label,
            }));
        });
    }
    for s in &backs {
        let look = &shaped.looks[usize::from(s.what.1)];
        on.fill(Rect::new(x + s.from, base - look.up, s.to - s.from, look.up + look.down), s.what.0);
    }
    on.line(para, n, (x, y), ground);
    for (a, z, y) in across {
        let border = Border { style: LineStyle::Single, width: 0.5, space: 0.0, color: None };
        on.rule((x + a, y), (x + z, y), &border, ink(None, ground));
    }
    if !letters.is_empty() {
        on.letters(para, &letters);
    }
    for s in &stripes {
        let y = base + s.what.0.y;
        on.rule((x + s.from, y), (x + s.to, y), &s.what.0.border, s.what.1);
    }
    for s in &boxes {
        let (b, look) = (s.what.0, &shaped.looks[usize::from(s.what.1)]);
        let (l, r, t, d) = (x + s.from, x + s.to, base - look.up, base + look.down);
        for (from, to) in [((l, t), (r, t)), ((l, d), (r, d)), ((l, t), (l, d)), ((r, t), (r, d))] {
            on.rule(from, to, &b, ink(b.color, ground));
        }
    }
}

/// The colour that was put down last at a place.
fn ground(fills: &[(Rect, Rgb)], x: f32, y: f32) -> Option<Rgb> {
    fills.iter().rev().find(|(r, _)| r.contains(x, y)).map(|f| f.1)
}

/// The colour for text or lines that may not state one: black, or white on something dark.
pub fn ink(c: Option<Rgb>, ground: Option<Rgb>) -> Rgb {
    let dark = |c: Rgb| 0.299 * f32::from(c.0) + 0.587 * f32::from(c.1) + 0.114 * f32::from(c.2) < 96.0;
    match (c, ground) {
        (Some(c), _) => c,
        (None, Some(b)) if dark(b) => Rgb(255, 255, 255),
        _ => Rgb(0, 0, 0),
    }
}

/// The lines that belong to letters: underlined, struck through.
fn lines_of(f: &CharFormat, look: &Look, face: &Face, kind: Kind) -> Vec<Stripe> {
    let mut out = Vec::new();
    let line = |style, width| Border { style, width, space: 0.0, color: None };
    if let Some((style, thick)) = f.underline
        && !(f.underline_words && kind == Kind::Space)
        && !matches!(kind, Kind::Break(_) | Kind::Object(_))
    {
        let (offset, width) = face.underline;
        let width = (width * look.size).clamp(0.4, 4.0) * if thick { 2.0 } else { 1.0 };
        let border = Border { color: f.underline_color, ..line(style, width) };
        out.push(Stripe { y: -offset * look.size + width / 2.0, border });
    }
    if f.strike || f.double_strike {
        let (offset, width) = face.strike;
        let width = (width * look.size).max(0.4);
        let style = if f.double_strike { LineStyle::Double } else { LineStyle::Single };
        out.push(Stripe { y: -look.rise - offset * look.size, border: line(style, width) });
    }
    out
}

/// The strokes and gaps of a line, in parts of its thickness. Empty for one without gaps.
pub fn dashes(style: LineStyle) -> &'static [f32] {
    match style {
        LineStyle::Dotted => &[1.0, 1.0],
        LineStyle::Dashed => &[4.0, 3.0],
        LineStyle::DotDash => &[4.0, 2.0, 1.0, 2.0],
        _ => &[],
    }
}

/// How a line across or down is put down.
pub enum Strokes {
    /// Areas to fill.
    Bars(Vec<Rect>),
    /// A way to go along, with the gaps that [`dashes`] gives.
    Along(Vec<Step>),
}

/// What a line is made of. It is centred between two points.
pub fn strokes(from: (f32, f32), to: (f32, f32), thick: f32, style: LineStyle) -> Strokes {
    let across = (to.1 - from.1).abs() <= (to.0 - from.0).abs();
    let bar = |shift: f32| {
        let shift = shift - thick / 2.0;
        match across {
            true => Rect::new(from.0, from.1 + shift, to.0 - from.0, thick),
            false => Rect::new(from.0 + shift, from.1, thick, to.1 - from.1),
        }
    };
    match style {
        LineStyle::Single => Strokes::Bars(vec![bar(0.0)]),
        LineStyle::Double => Strokes::Bars(vec![bar(-thick), bar(thick)]),
        LineStyle::Wave if across => {
            let mut steps = vec![Step::Move(from.0, from.1)];
            let (mut x, mut up) = (from.0, -1.0);
            while x < to.0 {
                let next = (x + thick * 2.5).min(to.0);
                steps.push(Step::Quad((x + next) / 2.0, from.1 + up * thick * 2.0, next, from.1));
                (x, up) = (next, -up);
            }
            Strokes::Along(steps)
        }
        _ => Strokes::Along(vec![Step::Move(from.0, from.1), Step::Line(to.0, to.1)]),
    }
}

/// A step along an outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

impl Step {
    /// The same step with every point put elsewhere.
    pub fn map(self, at: impl Fn(f32, f32) -> (f32, f32)) -> Step {
        match self {
            Step::Move(x, y) => {
                let (x, y) = at(x, y);
                Step::Move(x, y)
            }
            Step::Line(x, y) => {
                let (x, y) = at(x, y);
                Step::Line(x, y)
            }
            Step::Quad(a, b, x, y) => {
                let ((a, b), (x, y)) = (at(a, b), at(x, y));
                Step::Quad(a, b, x, y)
            }
            Step::Cubic(a, b, c, d, x, y) => {
                let ((a, b), (c, d), (x, y)) = (at(a, b), at(c, d), at(x, y));
                Step::Cubic(a, b, c, d, x, y)
            }
            Step::Close => Step::Close,
        }
    }
}

impl Image {
    /// Where the whole picture is when only a part of it shows in an area. A turn does not count.
    pub fn whole(&self, area: Rect) -> Rect {
        let c = &self.crop;
        let left = if self.flip.0 { c.right } else { c.left };
        let top = if self.flip.1 { c.bottom } else { c.top };
        let rest = |a: f32, b: f32| (1.0 - a - b).max(0.01);
        let (w, h) = (area.w / rest(c.left, c.right), area.h / rest(c.top, c.bottom));
        Rect::new(area.x - left * w, area.y - top * h, w, h)
    }
}

impl Shape {
    /// The outline on the page, turned, and whether it is closed.
    pub fn steps(&self, area: Rect) -> (Vec<Step>, bool) {
        let (steps, closed) = outline(&self.outline, area);
        let place = |x: f32, y: f32| area.turned(self.turn, area.x + x * area.w, area.y + y * area.h);
        (steps.into_iter().map(|s| s.map(place)).collect(), closed)
    }
}

/// An outline in parts of the width and height, and whether it is closed.
fn outline(o: &Outline, area: Rect) -> (Vec<Step>, bool) {
    use Step::*;
    // How far control points are from the ends of a quarter circle.
    const ROUND: f32 = 0.552_284_8;
    match o {
        Outline::Rect => (vec![Move(0.0, 0.0), Line(1.0, 0.0), Line(1.0, 1.0), Line(0.0, 1.0), Close], true),
        Outline::Path(p, closed) => {
            let mut s: Vec<Step> = p.iter().map(|(x, y)| Line(*x, *y)).collect();
            if let Some(first) = p.first() {
                s[0] = Move(first.0, first.1);
            }
            if *closed {
                s.push(Close);
            }
            (s, *closed)
        }
        Outline::Ellipse | Outline::Round(_) => {
            let (a, b) = match o {
                Outline::Round(k) => {
                    let c = k * area.w.min(area.h);
                    ((c / area.w.max(0.01)).min(0.5), (c / area.h.max(0.01)).min(0.5))
                }
                _ => (0.5, 0.5),
            };
            let (i, j) = (a * (1.0 - ROUND), b * (1.0 - ROUND));
            let s = vec![
                Move(a, 0.0),
                Line(1.0 - a, 0.0),
                Cubic(1.0 - i, 0.0, 1.0, j, 1.0, b),
                Line(1.0, 1.0 - b),
                Cubic(1.0, 1.0 - j, 1.0 - i, 1.0, 1.0 - a, 1.0),
                Line(a, 1.0),
                Cubic(i, 1.0, 0.0, 1.0 - j, 0.0, 1.0 - b),
                Line(0.0, b),
                Cubic(0.0, j, i, 0.0, a, 0.0),
                Close,
            ];
            (s, true)
        }
    }
}
