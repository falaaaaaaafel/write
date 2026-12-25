//! What a laid out page looks like, whatever it is drawn on.
//!
//! The order in which things cover each other, the colours that a document leaves open and the lines
//! that belong to letters are settled here. A [`Canvas`] only puts them down.
use crate::{
    fonts::Face,
    line::ParaBox,
    object::{Art, Fill, Image, Line, Outline, Rect, Shape, Step, TipKind},
    page::{CellAt, Layout, Placed, What},
    shape::{Cluster, Kind, Look, Object},
};
use std::sync::Arc;
use write_doc::format::{Border, CharFormat, LineStyle, Rgb, TabAlign};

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
    /// Draws something of which only what is inside of an area shows.
    fn within(&mut self, area: Rect, what: Inside);
    fn fill(&mut self, area: Rect, color: Rgb);
    /// A line across or down, centred between two points. Its colour is settled already.
    fn rule(&mut self, from: (f32, f32), to: (f32, f32), border: &Border, color: Rgb);
    /// The letters of one line.
    fn letters(&mut self, para: &ParaBox, letters: &[Letter]);
    /// The signs in front of the tab stops of one line, which say nothing.
    fn leaders(&mut self, para: &ParaBox, letters: &[Letter]) {
        self.letters(para, letters);
    }
    /// A picture, cut out along its outline, and whether it could be drawn. Its line is drawn by itself.
    fn image(&mut self, area: Rect, image: &Image) -> bool;
    /// A shape with one path. Its fill is a colour or a blend.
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

/// Something on a page that only shows in part.
pub struct Inside<'a> {
    faces: &'a [Arc<Face>],
    item: &'a Placed,
    fills: &'a mut Vec<(Rect, Rgb)>,
}

impl Inside<'_> {
    pub fn draw(self, on: &mut impl Canvas) {
        item(self.faces, self.item, self.fills, on);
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
        match item.clip {
            Some(area) if area.w > 0.0 && area.h > 0.0 => {
                on.within(area, Inside { faces: &layout.faces, item, fills: &mut fills });
            }
            Some(_) => {}
            None => self::item(&layout.faces, item, &mut fills, on),
        }
    }
}

fn item(faces: &[Arc<Face>], item: &Placed, fills: &mut Vec<(Rect, Rgb)>, on: &mut impl Canvas) {
    match &item.what {
        What::Fill { rect, color } => {
            on.fill(*rect, *color);
            fills.push((*rect, *color));
        }
        What::Cell(c) => on.cell(c, ground(fills, c.rect.x + 1.0, c.rect.y + 1.0)),
        What::Rule { from, to, border } => {
            on.rule(*from, *to, border, ink(border.color, ground(fills, from.0, from.1)));
        }
        What::Art { rect, art: a, .. } => {
            if let Art::Shape(s) = &**a
                && let Some(c) = s.fill.as_ref().and_then(Fill::ground)
            {
                fills.push((*rect, c));
            }
            art(*rect, a, on);
        }
        What::Text { para, lines, x, y } => {
            for n in lines.clone() {
                let l = &para.lines[n];
                let top = y + l.top;
                if item.clip.is_some_and(|c| top >= c.bottom() || top + l.height <= c.y) {
                    continue;
                }
                // Letters can stand out of their line, for example in tight line spacing.
                let area = Rect::new(*x - 36.0, top - l.height, para.width + 72.0, l.height * 3.0);
                if on.shows(area) {
                    let ground = ground(fills, x + 1.0, top + l.height / 2.0);
                    line(faces, para, n, (*x, top), ground, on);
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
            picture(area, i, on);
            if i.line.is_some() {
                let edge = Shape { outline: i.outline.clone(), fill: None, line: i.line, turn: i.turn, text: None };
                shape(area, &edge, on);
            }
        }
        Art::Shape(s) => {
            // Callouts and arrow heads stand out of their shape.
            let more = 8.0 + area.w.max(area.h) * if matches!(s.outline, Outline::Free(_)) { 1.0 } else { 0.0 };
            let near = Rect::new(area.x - more, area.y - more, area.w + 2.0 * more, area.h + 2.0 * more);
            if s.turn != 0.0 || on.shows(near) {
                shape(area, s, on);
            }
        }
        Art::Group(all) => all.iter().for_each(|(place, a)| self::art(place.moved(area.x, area.y), a, on)),
        Art::Missing(name) => on.missing(area, name),
    }
}

fn picture(area: Rect, i: &Image, on: &mut impl Canvas) {
    if !on.image(area, i) {
        let kind = i.part.rsplit('.').next().unwrap_or("").to_uppercase();
        on.missing(area, &format!("{kind} picture"));
    }
}

/// Draws a shape one path after the other, so that a [`Canvas`] only gets those with one path.
fn shape(area: Rect, s: &Shape, on: &mut impl Canvas) {
    let Outline::Free(paths) = &s.outline else {
        if let Some(Fill::Picture(i)) = &s.fill {
            picture(area, &Image { outline: s.outline.clone(), turn: s.turn, ..i.clone() }, on);
            on.shape(area, &Shape { fill: None, ..s.clone() });
        } else {
            on.shape(area, s);
        }
        return;
    };
    if let Some(Fill::Picture(i)) = &s.fill {
        let filled = paths.iter().filter(|c| c.shade.is_some()).cloned().collect();
        picture(area, &Image { outline: Outline::Free(filled), turn: s.turn, ..i.clone() }, on);
    }
    for c in paths.iter() {
        let fill = s.fill.as_ref().filter(|f| !matches!(f, Fill::Picture(_))).zip(c.shade);
        let fill = fill.map(|(f, by)| if by == 0.0 { f.clone() } else { f.shaded(by) });
        let mut line = s.line.filter(|_| c.lined);
        let mut path = c.clone();
        let mut heads = Vec::new();
        if let Some(l) = &mut line
            && l.tips != (None, None)
            && !c.steps.contains(&Step::Close)
        {
            heads = tips(&mut path.steps, area, s.turn, l);
        }
        on.shape(area, &Shape { outline: Outline::Free([path].into()), fill, line, turn: s.turn, text: None });
        for (area, head) in heads {
            on.shape(area, &head);
        }
    }
}

/// The heads of an arrow, each with its own area. The line gets shorter, so that it does not stand out of them.
fn tips(steps: &mut [Step], area: Rect, turn: f32, line: &Line) -> Vec<(Rect, Shape)> {
    let mut out = Vec::new();
    // Heads stay large enough to be seen on thin lines.
    let unit = line.width.max(2.0);
    let on_page = |(x, y): (f32, f32)| (area.x + x * area.w, area.y + y * area.h);
    for (tip, first) in [(line.tips.0, true), (line.tips.1, false)] {
        let Some(t) = tip else { continue };
        let Some((end, before)) = ends(steps, first) else { continue };
        let (p, q) = (on_page(end), on_page(before));
        let (dx, dy) = (p.0 - q.0, p.1 - q.1);
        let far = dx.hypot(dy);
        if far < 0.01 {
            continue;
        }
        let (dx, dy) = (dx / far, dy / far);
        let (long, half) = (t.length * unit, t.width * unit / 2.0);
        // `along` is the way back from the tip.
        let at = |along: f32, aside: f32| (p.0 - dx * along - dy * aside, p.1 - dy * along + dx * aside);
        let (points, back) = match t.kind {
            TipKind::Triangle => (vec![at(0.0, 0.0), at(long, half), at(long, -half)], long * 0.9),
            TipKind::Stealth => (vec![at(0.0, 0.0), at(long, half), at(long * 0.65, 0.0), at(long, -half)], long * 0.6),
            TipKind::Open => (vec![at(long, half), at(0.0, 0.0), at(long, -half)], line.width * 0.5),
            TipKind::Diamond => (vec![at(-long / 2.0, 0.0), at(0.0, half), at(long / 2.0, 0.0), at(0.0, -half)], 0.0),
            TipKind::Oval => {
                let angle = |i: u16| f32::from(i).to_radians().sin_cos();
                ((0..360).step_by(15).map(|i| at(long / 2.0 * angle(i).1, half * angle(i).0)).collect(), 0.0)
            }
        };
        let points: Vec<(f32, f32)> = points.into_iter().map(|(x, y)| area.turned(turn, x, y)).collect();
        // Any area will do that has a size.
        let own = Rect::new(points[0].0, points[0].1, 100.0, 100.0);
        let parts: Vec<_> = points.iter().map(|(x, y)| ((x - own.x) / own.w, (y - own.y) / own.h)).collect();
        let open = t.kind == TipKind::Open;
        let plain = Line { tips: (None, None), style: LineStyle::Single, ..*line };
        let head = Shape {
            outline: Outline::corners(&parts, !open),
            fill: (!open).then_some(Fill::Plain(line.color, line.alpha)),
            line: open.then_some(plain),
            turn: 0.0,
            text: None,
        };
        out.push((own, head));
        let part = |v: f32, of: f32| if of > 0.01 { v / of } else { 0.0 };
        let back = back.min(far);
        shorten(steps, first, (part(-dx * back, area.w), part(-dy * back, area.h)));
    }
    out
}

/// Where a way begins or ends, and the last point before that.
fn ends(steps: &[Step], first: bool) -> Option<((f32, f32), (f32, f32))> {
    let after = |s: &Step| match *s {
        Step::Quad(a, b, ..) | Step::Cubic(a, b, ..) => Some((a, b)),
        _ => s.end(),
    };
    let before = |s: &Step| match *s {
        Step::Quad(a, b, ..) | Step::Cubic(_, _, a, b, ..) => Some((a, b)),
        _ => None,
    };
    match steps {
        [start, next, ..] if first => Some((start.end()?, after(next)?)),
        [.., last, end] if !first => Some((end.end()?, before(end).or_else(|| last.end())?)),
        _ => None,
    }
}

fn shorten(steps: &mut [Step], first: bool, (dx, dy): (f32, f32)) {
    let step = if first { steps.first_mut() } else { steps.last_mut() };
    if let Some(Step::Move(x, y) | Step::Line(x, y) | Step::Quad(.., x, y) | Step::Cubic(.., x, y)) = step {
        (*x, *y) = (*x + dx, *y + dy);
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
    let mut leaders: Vec<Letter> = Vec::new();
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
            let leader = item.leader.and_then(|s| shaped.leaders.iter().find(|l| l.sign == s && l.tab == c.look));
            if let Some(l) = leader {
                let look = &shaped.looks[usize::from(l.look)];
                let face = &faces[usize::from(look.face.0)];
                let y = base - look.rise;
                let new = |x| Letter { glyph: l.glyph, x, y, color, look, face, cluster: c, label };
                leaders.extend(l.places(x + a..x + z).map(new));
            }
            if let Kind::Object(o) = c.kind {
                if let Object::Rule(_) = shaped.objects[usize::from(o)] {
                    across.push((a, if z > a { z } else { para.width }, base - look.size * 0.25));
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
    // TB-09
    for t in para.format.tabs.iter().filter(|t| t.align == TabAlign::Bar) {
        let x = x + if para.format.bidi { para.width - t.at } else { t.at };
        let border = Border { style: LineStyle::Single, width: 0.5, space: 0.0, color: None };
        on.rule((x, y), (x, y + l.height), &border, ink(None, ground));
    }
    if !leaders.is_empty() {
        on.leaders(para, &leaders);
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
    if f.hidden && !matches!(kind, Kind::Break(_) | Kind::Object(_)) {
        // It is only here because the writer asked for it.
        out.push(Stripe { y: 0.16 * look.size, border: line(LineStyle::Dotted, 0.75) });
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

/// What a line is made of, where `thick` is how its width is drawn. It is centred between two points.
pub fn strokes(from: (f32, f32), to: (f32, f32), thick: f32, line: &Border) -> Strokes {
    let across = (to.1 - from.1).abs() <= (to.0 - from.0).abs();
    match line.style {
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
        LineStyle::Wave | LineStyle::Dotted | LineStyle::Dashed | LineStyle::DotDash => {
            Strokes::Along(vec![Step::Move(from.0, from.1), Step::Line(to.0, to.1)])
        }
        _ => {
            let first = -line.thickness() / line.width / 2.0;
            let bar = |(at, part): (f32, f32)| {
                let (shift, thick) = ((first + at) * thick, part * thick);
                match across {
                    true => Rect::new(from.0, from.1 + shift, to.0 - from.0, thick),
                    false => Rect::new(from.0 + shift, from.1, thick, to.1 - from.1),
                }
            };
            Strokes::Bars(line.bars().into_iter().map(bar).collect())
        }
    }
}
