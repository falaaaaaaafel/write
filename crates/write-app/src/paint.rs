//! Draws laid out pages.
use crate::{
    assets::known_as,
    pictures::{Bake, Picture, Pictures, around},
    theme::{color, contrast, on, theme},
};
use gpui::{
    App, Bounds, Corners, FontId, FontStyle, FontWeight, GlyphId, Hsla, Path, PathBuilder, Pixels, Point, RenderImage,
    SharedString, TextRun, UnderlineStyle, Window, fill, font, point, px, size,
};
use image::Frame;
use skrifa::{
    FontRef, MetadataProvider,
    bitmap::{BitmapData, Origin},
    instance::{LocationRef, Size as FontSize},
    outline::{DrawSettings, OutlinePen},
    raw::TableProvider,
};
use std::{collections::HashMap, ops::Range, rc::Rc, sync::Arc};
use write_doc::{
    format::{Border, CharFormat, LineStyle, Rgb},
    model::IdMap,
};
use write_layout::{
    Area, Layout, What,
    fonts::Face,
    line::{Line, ParaBox},
    object::{Art, Outline, Rect, Shape},
    shape::{Kind, Look, Object},
};
use write_session::Marked;

/// One page to draw.
pub struct View<'a> {
    pub layout: &'a Layout,
    pub page: usize,
    /// The top left corner of the page in the window.
    pub origin: Point<Pixels>,
    /// Pixels per point.
    pub scale: f32,
    /// What is outside is not drawn.
    pub clip: Bounds<Pixels>,
    /// The characters and the cells that are selected.
    pub selected: &'a Marked,
    /// Characters that are looked for, by paragraph.
    pub found: &'a IdMap<Vec<Range<u32>>>,
    /// Draws only what is in the headers and footers, as that is what is being written, or only what is
    /// not.
    pub margins: Option<bool>,
}

impl View<'_> {
    pub fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.origin + point(px(x * self.scale), px(y * self.scale))
    }
    pub fn len(&self, v: f32) -> Pixels {
        px(v * self.scale)
    }
    pub fn rect(&self, r: Rect) -> Bounds<Pixels> {
        Bounds::new(self.at(r.x, r.y), size(self.len(r.w), self.len(r.h)))
    }
    fn shows(&self, r: Rect) -> bool {
        self.rect(r).intersects(&self.clip)
    }
}

/// How the letters of a font get on the screen.
#[derive(Clone, Copy)]
struct Ready {
    /// The same font as the window system knows it. Without one, letters are drawn as shapes.
    id: Option<FontId>,
    colourful: bool,
}

/// The shape of a letter in parts of the font size, with up as positive.
type Strokes = Vec<Stroke>;
enum Stroke {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

type FaceKey = (usize, u32);

fn key(f: &Face) -> FaceKey {
    (Arc::as_ptr(&f.data) as usize, f.index)
}

/// A letter that comes as a picture, and its place around the baseline in parts of the font size.
struct Emoji {
    image: Arc<RenderImage>,
    rect: Rect,
}

pub struct Painter {
    faces: HashMap<FaceKey, Ready>,
    emoji: HashMap<(FaceKey, u32), Option<Emoji>>,
    strokes: HashMap<(FaceKey, u32), Rc<Strokes>>,
    pictures: Pictures,
}

/// A run of letters that share a decoration.
struct Span<T> {
    from: f32,
    to: f32,
    what: T,
}

/// Adds a stretch to a list, joining it to the last one if they touch and look the same.
fn extend<T: PartialEq>(v: &mut Vec<Span<T>>, from: f32, to: f32, what: T) {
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

impl Painter {
    pub fn new(pictures: Pictures) -> Self {
        Painter { faces: HashMap::new(), emoji: HashMap::new(), strokes: HashMap::new(), pictures }
    }

    pub fn page(&mut self, v: &View, w: &mut Window, cx: &mut App) {
        // Coloured areas so far, to choose between black and white for text without a colour.
        let mut fills: Vec<(Rect, Rgb)> = Vec::new();
        for item in &v.layout.pages[v.page].items {
            let margin = matches!(item.area, Area::Header | Area::Footer);
            if v.margins.is_some_and(|only| only != margin) {
                continue;
            }
            // Headers and footers step back while the text is being written.
            let fade = if margin && v.margins.is_none() { 0.62 } else { 1.0 };
            match &item.what {
                What::Fill { rect, color: c } => {
                    if v.shows(*rect) {
                        w.paint_quad(fill(v.rect(*rect), color(*c)));
                    }
                    fills.push((*rect, *c));
                }
                What::Cell(c) => {
                    if v.selected.cells.contains_key(&c.id()) && v.shows(c.rect) {
                        let under = behind(&fills, c.rect.x + 1.0, c.rect.y + 1.0);
                        w.paint_quad(fill(v.rect(c.rect), tint(under)));
                    }
                }
                What::Rule { from, to, border } => {
                    let behind = behind(&fills, from.0, from.1);
                    rule(v, *from, *to, border, ink(border.color, behind).opacity(fade), w);
                }
                What::Art { rect, art, .. } => {
                    if let Art::Shape(s) = &**art
                        && let Some((c, a)) = s.fill
                        && a > 0.5
                    {
                        fills.push((*rect, c));
                    }
                    self.art(v, *rect, art, w, cx);
                }
                What::Text { para, lines, x, y } => {
                    for n in lines.clone() {
                        let l = &para.lines[n];
                        // Letters can stand out of their line, for example in tight line spacing.
                        let area = Rect::new(*x - 36.0, y + l.top - l.height, para.width + 72.0, l.height * 3.0);
                        if v.shows(area) {
                            let under = behind(&fills, x + 1.0, y + l.top + l.height / 2.0);
                            self.line(v, para, n, (*x, y + l.top), under, fade, w);
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn line(
        &mut self,
        v: &View,
        para: &ParaBox,
        n: usize,
        (x, y): (f32, f32),
        under: Option<Rgb>,
        fade: f32,
        w: &mut Window,
    ) {
        let (l, shaped): (&Line, _) = (&para.lines[n], &*para.shaped);
        let base = y + l.base;
        let mut backs: Vec<Span<(Rgb, u16)>> = Vec::new();
        let mut boxes: Vec<Span<(Border, u16)>> = Vec::new();
        let mut stripes: Vec<Span<(Stripe, Hsla)>> = Vec::new();
        let items = || l.pieces.iter().flat_map(|p| &p.items);
        for item in items() {
            para.each(item, |c, a, z| {
                let look = &shaped.looks[usize::from(c.look)];
                let f = &*look.format;
                if let Some(c1) = f.highlight.or(f.shade) {
                    extend(&mut backs, a, z, (c1, c.look));
                }
                if let Some(b) = f.border {
                    extend(&mut boxes, a, z, (b, c.look));
                }
                let paint = ink(f.color, f.highlight.or(f.shade).or(under)).opacity(fade);
                for s in lines_of(f, look, &v.layout.faces[usize::from(look.face.0)], c.kind) {
                    extend(&mut stripes, a, z, (s, s.border.color.map_or(paint, color)));
                }
            });
        }
        for s in &backs {
            let look = &shaped.looks[usize::from(s.what.1)];
            let area = Rect::new(x + s.from, base - look.up, s.to - s.from, look.up + look.down);
            w.paint_quad(fill(v.rect(area), color(s.what.0)));
        }
        let chosen = v.selected.text.get(&para.para.id);
        let hits = v.found.get(&para.para.id).map_or(&[][..], |f| f);
        for r in hits {
            let ink = if chosen == Some(r) { theme().found_now } else { theme().found };
            for (a, z) in para.spans(n, r) {
                let place = v.rect(Rect::new(x + a, y, z - a, l.height));
                w.paint_quad(fill(place, ink).corner_radii(v.len(2.0)));
            }
        }
        if let Some(r) = chosen.filter(|r| !hits.contains(r)) {
            let mut spans = para.spans(n, r);
            // The paragraph mark shows as selected too, so that empty lines do.
            if r.end > shaped.len && n + 1 == para.lines.len() {
                let end = spans.last().map_or_else(|| para.caret_x(n, shaped.len), |s| s.1);
                spans.push((end, end + shaped.mark.size * 0.35));
            }
            for (a, z) in spans {
                w.paint_quad(fill(v.rect(Rect::new(x + a, y, z - a, l.height)), tint(under)));
            }
        }
        // Letters do not hide each other, so they can go to the window as one layer.
        w.paint_layer(|w| {
            for item in items() {
                para.each(item, |c, a, z| {
                    let look = &shaped.looks[usize::from(c.look)];
                    if let Kind::Object(o) = c.kind {
                        if let Object::Rule(_) = shaped.objects[usize::from(o)] {
                            let b = Border { style: LineStyle::Single, width: 0.5, space: 0.0, color: None };
                            let y = base - look.up * 0.3;
                            let to = if z > a { z } else { para.width };
                            rule(v, (x + a, y), (x + to, y), &b, ink(None, under), w);
                        }
                        return;
                    }
                    if c.kind == Kind::SoftHyphen && z <= a {
                        return;
                    }
                    let f = &*look.format;
                    let paint = ink(f.color, f.highlight.or(f.shade).or(under)).opacity(fade);
                    let face = &v.layout.faces[usize::from(look.face.0)];
                    for g in &shaped.glyphs[c.glyphs.start as usize..c.glyphs.end as usize] {
                        let at = v.at(x + a + g.x, base - look.rise - g.y);
                        self.letter(face, look, g.id, at, v.scale, paint, w);
                    }
                });
            }
        });
        for s in &stripes {
            let y = base + s.what.0.y;
            rule(v, (x + s.from, y), (x + s.to, y), &s.what.0.border, s.what.1, w);
        }
        for s in &boxes {
            let (b, look) = (s.what.0, &shaped.looks[usize::from(s.what.1)]);
            let paint = ink(b.color, under).opacity(fade);
            let (l, r, t, d) = (x + s.from, x + s.to, base - look.up, base + look.down);
            for (from, to) in [((l, t), (r, t)), ((l, d), (r, d)), ((l, t), (l, d)), ((r, t), (r, d))] {
                rule(v, from, to, &b, paint, w);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn letter(
        &mut self,
        face: &Arc<Face>,
        look: &Look,
        glyph: u32,
        at: Point<Pixels>,
        scale: f32,
        paint: Hsla,
        w: &mut Window,
    ) {
        let ready = *self.faces.entry(key(face)).or_insert_with(|| find(face, w));
        let (f, size) = (&*look.format, look.size * scale);
        // Word thickens and slants letters itself when the font has no such face.
        let bolder = f.bold && face.weight < 600;
        let slant = if f.italic && !face.italic { 0.21 } else { 0.0 };
        let stretch = f.scale;
        if let (Some(id), true) = (ready.id, slant == 0.0 && (stretch - 1.0).abs() < 0.001) {
            let glyph = GlyphId(glyph);
            let done = if ready.colourful {
                w.paint_emoji(at, id, glyph, px(size))
            } else {
                if bolder {
                    let _ = w.paint_glyph(at + point(px(size / 32.0), px(0.0)), id, glyph, px(size), paint);
                }
                w.paint_glyph(at, id, glyph, px(size), paint)
            };
            if done.is_ok() {
                return;
            }
        }
        if ready.colourful
            && let Some(e) = self.emoji.entry((key(face), glyph)).or_insert_with(|| emoji(face, glyph))
        {
            let r = e.rect;
            let b = Bounds::new(at + point(px(r.x * size), px(r.y * size)), gpui::size(px(r.w * size), px(r.h * size)));
            let _ = w.paint_image(b, b, Corners::default(), e.image.clone(), 0, false);
            return;
        }
        let strokes = self.strokes.entry((key(face), glyph)).or_insert_with(|| Rc::new(outline(face, glyph)));
        let place = |x: f32, y: f32| at + point(px((x + y * slant) * stretch * size), px(-y * size));
        if let Some(p) = trace(strokes, PathBuilder::fill(), place) {
            w.paint_path(p, paint);
        }
        if bolder && let Some(p) = trace(strokes, PathBuilder::stroke(px(size / 30.0)), place) {
            w.paint_path(p, paint);
        }
    }

    fn art(&mut self, v: &View, r: Rect, art: &Art, w: &mut Window, cx: &mut App) {
        match art {
            Art::Image { part, crop, turn, flip, line } => {
                let bake = Bake::new(*turn, *flip, crop);
                let (bw, bh) = around((r.w, r.h), *turn);
                let outer = Rect::new(r.x + (r.w - bw) / 2.0, r.y + (r.h - bh) / 2.0, bw, bh);
                if !v.shows(outer) {
                    return;
                }
                // The whole picture is larger than what is left after cropping.
                let whole = if bake.turn == 0 {
                    let (l, t) = if flip.0 { (crop.right, crop.top) } else { (crop.left, crop.top) };
                    let t = if flip.1 { crop.bottom } else { t };
                    let left = |a: f32, b: f32| (1.0 - a - b).max(0.01);
                    let (fw, fh) = (r.w / left(crop.left, crop.right), r.h / left(crop.top, crop.bottom));
                    Rect::new(r.x - l * fw, r.y - t * fh, fw, fh)
                } else {
                    outer
                };
                let need = whole.w * v.scale * w.scale_factor();
                match self.pictures.get(part, &bake, need, w, cx) {
                    Picture::Ready(i) => {
                        let _ = w.paint_image(v.rect(outer), v.rect(whole), Corners::default(), i, 0, false);
                    }
                    Picture::Loading => w.paint_quad(fill(v.rect(outer), theme().fill)),
                    Picture::Bad => {
                        let kind = part.rsplit('.').next().unwrap_or("").to_uppercase();
                        missing(v, r, &format!("{kind} picture"), w, cx);
                    }
                }
                if let Some(l) = line {
                    let shape = Shape { outline: Outline::Rect, fill: None, line: Some(*l), turn: *turn, text: None };
                    self.shape(v, r, &shape, w);
                }
            }
            Art::Shape(s) => {
                if v.shows(Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0)) || s.turn != 0.0 {
                    self.shape(v, r, s, w);
                }
            }
            Art::Group(all) => all.iter().for_each(|(m, a)| self.art(v, m.moved(r.x, r.y), a, w, cx)),
            Art::Missing(name) => missing(v, r, name, w, cx),
        }
    }

    fn shape(&self, v: &View, r: Rect, s: &Shape, w: &mut Window) {
        let b = v.rect(r);
        let rounded = match s.outline {
            Outline::Rect => Some(0.0),
            Outline::Round(k) => Some(k * r.w.min(r.h)),
            _ => None,
        };
        let solid = s.line.is_none_or(|l| l.style == LineStyle::Single);
        if let (Some(radius), 0.0, true) = (rounded, s.turn, solid) {
            let mut quad = fill(b, s.fill.map_or(gpui::transparent_black(), |(c, a)| color(c).opacity(a)));
            quad.corner_radii = Corners::all(v.len(radius));
            w.paint_quad(quad.clone());
            if let Some(l) = s.line {
                // Lines are centred on the edge.
                let t = v.len(l.width).max(hair(w));
                let mut edge = fill(b.dilate(t / 2.0), gpui::transparent_black());
                edge.corner_radii = Corners::all(v.len(radius) + if radius > 0.0 { t / 2.0 } else { px(0.0) });
                edge.border_widths = gpui::Edges::all(t);
                edge.border_color = color(l.color);
                w.paint_quad(edge);
            }
            return;
        }
        let (sin, cos) = s.turn.to_radians().sin_cos();
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let place = |x: f32, y: f32| {
            let (dx, dy) = (x * r.w - r.w / 2.0, y * r.h - r.h / 2.0);
            v.at(cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
        };
        let (strokes, closed) = around_of(&s.outline, r);
        if let Some((c, a)) = s.fill
            && closed
            && let Some(p) = trace(&strokes, PathBuilder::fill(), place)
        {
            w.paint_path(p, color(c).opacity(a));
        }
        if let Some(l) = s.line {
            let width = v.len(l.width).max(hair(w));
            if let Some(p) = trace(&strokes, dashes(PathBuilder::stroke(width), l.style, width), place) {
                w.paint_path(p, color(l.color));
            }
        }
    }

    /// A page as a small picture of itself: text as bars, everything else as it is.
    pub fn miniature(&mut self, v: &View, w: &mut Window, cx: &mut App) {
        let thin = hair(w);
        for item in &v.layout.pages[v.page].items {
            match &item.what {
                What::Fill { rect, color: c } => w.paint_quad(fill(v.rect(*rect), color(*c))),
                What::Cell(_) => {}
                What::Rule { from, to, border } => {
                    let paint = border.color.map_or(theme().edge, color).opacity(0.6);
                    rule(v, *from, *to, &Border { style: LineStyle::Single, ..*border }, paint, w);
                }
                What::Art { rect, art, .. } => self.art(v, *rect, art, w, cx),
                What::Text { para, lines, x, y } => {
                    for l in lines.clone().map(|n| &para.lines[n]) {
                        for p in &l.pieces {
                            let mut bars: Vec<Span<(Option<Rgb>, bool)>> = Vec::new();
                            let mut tall = 0.0f32;
                            for item in &p.items {
                                para.each(item, |c, a, z| {
                                    if matches!(c.kind, Kind::Text | Kind::Space) && z > a {
                                        let look = &para.shaped.looks[usize::from(c.look)];
                                        tall = tall.max(look.size);
                                        extend(&mut bars, a, z, (look.format.color, look.size >= 13.0));
                                    }
                                });
                            }
                            let h = v.len(tall * 0.46).max(thin);
                            for b in bars {
                                let ink = match b.what {
                                    (Some(c), large) if c != Rgb(0, 0, 0) => {
                                        color(c).opacity(if large { 0.72 } else { 0.4 })
                                    }
                                    (_, true) => theme().quiet.opacity(0.62),
                                    _ => theme().quiet.opacity(0.3),
                                };
                                let at = v.at(x + b.from, y + l.top + l.base) - point(px(0.0), h);
                                let mut q = fill(Bounds::new(at, size(v.len(b.to - b.from), h)), ink);
                                q.corner_radii = Corners::all(h / 3.0);
                                w.paint_quad(q);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The thinnest line the screen can show.
fn hair(w: &Window) -> Pixels {
    px(1.0 / w.scale_factor())
}

/// The colour that was painted last at a place.
fn behind(fills: &[(Rect, Rgb)], x: f32, y: f32) -> Option<Rgb> {
    fills.iter().rev().find(|(r, _)| r.contains(x, y)).map(|f| f.1)
}

/// The colour over what is selected. On some grounds another one is needed, or it would hardly show.
fn tint(under: Option<Rgb>) -> Hsla {
    let (all, ground) = (theme().select, under.map_or(gpui::white(), color));
    all.into_iter().find(|c| contrast(on(*c, ground), ground) >= 1.3).unwrap_or(all[2])
}

/// The colour for text or lines that may not state one: black, or white on something dark.
pub(crate) fn ink(c: Option<Rgb>, behind: Option<Rgb>) -> Hsla {
    let dark = |c: Rgb| 0.299 * f32::from(c.0) + 0.587 * f32::from(c.1) + 0.114 * f32::from(c.2) < 96.0;
    match (c, behind) {
        (Some(c), _) => color(c),
        (None, Some(b)) if dark(b) => gpui::white(),
        _ => gpui::black(),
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

fn dashes(p: PathBuilder, style: LineStyle, width: Pixels) -> PathBuilder {
    match style {
        LineStyle::Dotted => p.dash_array(&[width, width]),
        LineStyle::Dashed => p.dash_array(&[width * 4.0, width * 3.0]),
        LineStyle::DotDash => p.dash_array(&[width * 4.0, width * 2.0, width, width * 2.0]),
        _ => p,
    }
}

/// A straight line that runs across or down.
fn rule(v: &View, from: (f32, f32), to: (f32, f32), b: &Border, paint: Hsla, w: &mut Window) {
    let thick = v.len(b.width).max(hair(w));
    let (p, q) = (v.at(from.0, from.1), v.at(to.0, to.1));
    if !Bounds::from_corners(p, q).dilate(thick * 3.0).intersects(&v.clip) {
        return;
    }
    stroke(p, q, thick, b.style, paint, w);
}

/// Draws a line across or down.
pub fn stroke(p: Point<Pixels>, q: Point<Pixels>, thick: Pixels, style: LineStyle, paint: Hsla, w: &mut Window) {
    let across = (q.y - p.y).abs() <= (q.x - p.x).abs();
    let solid = |shift: Pixels, thick: Pixels, w: &mut Window| {
        let b = if across {
            Bounds::new(point(p.x, p.y + shift - thick / 2.0), size(q.x - p.x, thick))
        } else {
            Bounds::new(point(p.x + shift - thick / 2.0, p.y), size(thick, q.y - p.y))
        };
        w.paint_quad(fill(b, paint));
    };
    match style {
        LineStyle::Single => solid(px(0.0), thick, w),
        LineStyle::Double => {
            solid(-thick, thick, w);
            solid(thick, thick, w);
        }
        LineStyle::Wave if across => {
            let wave = UnderlineStyle { thickness: thick, color: Some(paint), wavy: true };
            w.paint_underline(p, q.x - p.x, &wave);
        }
        _ => {
            let mut path = dashes(PathBuilder::stroke(thick), style, thick);
            path.move_to(p);
            path.line_to(q);
            if let Ok(path) = path.build() {
                w.paint_path(path, paint);
            }
        }
    }
}

/// Holds the place of something that cannot be drawn, and says what it is.
fn missing(v: &View, r: Rect, name: &str, w: &mut Window, cx: &mut App) {
    let b = v.rect(r);
    if !b.intersects(&v.clip) {
        return;
    }
    let t = theme();
    let mut quad = fill(b, t.fill);
    quad.corner_radii = Corners::all(v.len(3.0));
    quad.border_widths = gpui::Edges::all(hair(w));
    quad.border_color = t.edge;
    w.paint_quad(quad);
    let size = v.len(9.0);
    let text = SharedString::from(name.to_string());
    let run = TextRun {
        len: text.len(),
        font: font(crate::kit::FONT),
        color: t.faint,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = w.text_system().shape_line(text, size, &[run], None);
    if line.width() + size < b.size.width && size * 2.0 < b.size.height {
        let at = b.center() - point(line.width() / 2.0, size * 0.7);
        let _ = line.paint(at, size * 1.4, gpui::TextAlign::Left, None, w, cx);
    }
}

/// The outline of a shape in parts of its width and height, and whether it is closed.
fn around_of(o: &Outline, r: Rect) -> (Strokes, bool) {
    use Stroke::*;
    // How far control points are from the ends of a quarter circle.
    const ROUND: f32 = 0.552_284_8;
    match o {
        Outline::Rect => (vec![Move(0.0, 0.0), Line(1.0, 0.0), Line(1.0, 1.0), Line(0.0, 1.0), Close], true),
        Outline::Path(p, closed) => {
            let mut s: Strokes = p.iter().map(|(x, y)| Line(*x, *y)).collect();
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
                    let c = k * r.w.min(r.h);
                    ((c / r.w.max(0.01)).min(0.5), (c / r.h.max(0.01)).min(0.5))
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

fn trace(s: &Strokes, mut p: PathBuilder, at: impl Fn(f32, f32) -> Point<Pixels>) -> Option<Path> {
    if s.len() < 2 {
        return None;
    }
    for s in s {
        match *s {
            Stroke::Move(x, y) => p.move_to(at(x, y)),
            Stroke::Line(x, y) => p.line_to(at(x, y)),
            Stroke::Quad(a, b, x, y) => p.curve_to(at(x, y), at(a, b)),
            Stroke::Cubic(a, b, c, d, x, y) => p.cubic_bezier_to(at(x, y), at(a, b), at(c, d)),
            Stroke::Close => p.close(),
        }
    }
    p.build().ok()
}

/// Collects the outline of a letter in parts of the font size.
struct Pen(Strokes, f32);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(Stroke::Move(x / self.1, y / self.1));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(Stroke::Line(x / self.1, y / self.1));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        let k = self.1;
        self.0.push(Stroke::Quad(a / k, b / k, x / k, y / k));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        let k = self.1;
        self.0.push(Stroke::Cubic(a / k, b / k, c / k, d / k, x / k, y / k));
    }
    fn close(&mut self) {
        self.0.push(Stroke::Close);
    }
}

fn outline(face: &Face, glyph: u32) -> Strokes {
    let mut pen = Pen(Vec::new(), face.upem);
    let font = FontRef::from_index(&face.data, face.index).ok();
    if let Some(g) = font.and_then(|f| f.outline_glyphs().get(skrifa::GlyphId::new(glyph))) {
        let _ = g.draw(DrawSettings::unhinted(FontSize::unscaled(), LocationRef::default()), &mut pen);
    }
    pen.0
}

/// Reads a letter that is stored as a picture.
fn emoji(face: &Face, glyph: u32) -> Option<Emoji> {
    let font = FontRef::from_index(&face.data, face.index).ok()?;
    let b = font.bitmap_strikes().glyph_for_size(FontSize::new(160.0), skrifa::GlyphId::new(glyph))?;
    let BitmapData::Png(png) = b.data else { return None };
    let mut i = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.into_rgba8();
    i.pixels_mut().for_each(|p| p.0.swap(0, 2));
    let (w, h) = (i.width() as f32 / b.ppem_x, i.height() as f32 / b.ppem_y);
    let left = b.bearing_x / face.upem + b.inner_bearing_x / b.ppem_x;
    let up = b.bearing_y / face.upem + b.inner_bearing_y / b.ppem_y;
    let top = if b.placement_origin == Origin::TopLeft { -up } else { -up - h };
    Some(Emoji { image: Arc::new(RenderImage::new(vec![Frame::new(i)])), rect: Rect::new(left, top, w, h) })
}

/// Finds the font in the window system. It looks fonts up by name and can find another version, so
/// it is made sure that what it found has the same letters under the same numbers.
fn find(face: &Face, w: &Window) -> Ready {
    let mut f = font(known_as(&face.family).to_owned());
    f.weight = FontWeight(f32::from(face.weight));
    f.style = if face.italic { FontStyle::Italic } else { FontStyle::Normal };
    let system = w.text_system();
    let id = system.resolve_font(&f);
    let data = FontRef::from_index(&face.data, face.index).ok();
    let colourful = data.as_ref().is_some_and(|f| f.colr().is_ok() || f.cbdt().is_ok() || f.sbix().is_ok());
    let known: String = "mAgQ05&é—".chars().filter(|c| face.has(*c)).collect();
    let run = TextRun {
        len: known.len(),
        font: f,
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = system.layout_line(known.as_str(), px(20.0), &[run], None);
    let found: Vec<u32> =
        line.runs.iter().filter(|r| r.font_id == id).flat_map(|r| r.glyphs.iter()).map(|g| g.id.0).collect();
    let ours: Vec<u32> = known.chars().filter_map(|c| face.glyph(c)).collect();
    let same = !ours.is_empty() && found == ours && system.units_per_em(id) as f32 == face.upem;
    Ready { id: same.then_some(id), colourful }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_selected_shows_on_every_ground() {
        for i in 0..16u32.pow(3) {
            let ground = Rgb((i % 16 * 17) as u8, (i / 16 % 16 * 17) as u8, (i / 256 * 17) as u8);
            let (tint, below) = (tint(Some(ground)), color(ground));
            assert!(contrast(on(tint, below), below) >= 1.29, "{ground:?}");
        }
        // White letters stand on these colours of tables, and stay as easy to read.
        for ground in [Rgb(0x44, 0x72, 0xc4), Rgb(0x4f, 0x81, 0xbd), Rgb(0xc0, 0x50, 0x4d)] {
            let below = color(ground);
            assert!(contrast(gpui::white(), on(tint(Some(ground)), below)) > contrast(gpui::white(), below));
        }
    }
}
