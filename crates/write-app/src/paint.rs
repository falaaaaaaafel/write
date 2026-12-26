//! Draws laid out pages.
use crate::{
    assets::known_as,
    pictures::{Cut, Ink, Picture, Pictures},
    signs,
    theme::{color, contrast, on, on_page, page_color, page_rgb},
};
use gpui::{
    App, Bounds, ContentMask, Corners, FontId, FontStyle, FontWeight, GlyphId, Hsla, Path, PathBuilder, Pixels, Point,
    RenderImage, SharedString, TextRun, UnderlineStyle, Window, fill, font, point, px, size,
};
use image::Frame;
use skrifa::{
    FontRef, MetadataProvider,
    bitmap::{BitmapData, Origin},
    instance::Size as FontSize,
    raw::TableProvider,
};
use std::{collections::HashMap, ops::Range, rc::Rc, sync::Arc};
use write_doc::{
    format::{Border, LineStyle, Rgb},
    model::{IdMap, NodeId},
};
use write_layout::{
    Area, CellAt, Layout, Placed, What,
    draw::{self, Canvas, Inside, Letter, Span, Strokes, extend},
    fonts::Face,
    line::ParaBox,
    object::{Blend, Fill, Image, Outline, Rect, Shape, Step},
    shape::Kind,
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
    /// Shows what is in the text without being seen, such as spaces.
    pub signs: bool,
    /// The characters of a paragraph that are marked as mistakes.
    pub marks: Option<&'a dyn Fn(NodeId) -> Rc<[Range<usize>]>>,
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
    strokes: HashMap<(FaceKey, u32), Rc<Vec<Step>>>,
    pictures: Pictures,
}

impl Painter {
    pub fn new(pictures: Pictures) -> Self {
        Painter { faces: HashMap::new(), emoji: HashMap::new(), strokes: HashMap::new(), pictures }
    }

    pub fn page(&mut self, v: &View, w: &mut Window, cx: &mut App) {
        draw::page(v.layout, v.page, &mut Screen { painter: self, v, w, cx, fade: 1.0, lit: Lit::default() });
    }

    fn letter(&mut self, v: &View, l: &Letter, paint: Hsla, w: &mut Window) {
        let (face, glyph, at) = (l.face, l.glyph, v.at(l.x, l.y));
        let ready = *self.faces.entry(key(face)).or_insert_with(|| find(face, w));
        let size = l.look.size * v.scale;
        let (bolder, slant, stretch) = (l.thickening(), l.slant(), l.look.format.scale);
        if let (Some(id), true) = (ready.id, slant == 0.0 && (stretch - 1.0).abs() < 0.001) {
            let glyph = GlyphId(glyph);
            let done = if ready.colourful {
                w.paint_emoji(at, id, glyph, px(size))
            } else {
                if bolder.is_some() {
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
        let strokes = self.strokes.entry((key(face), glyph)).or_insert_with(|| Rc::new(face.outline(glyph)));
        let place = |x: f32, y: f32| at + point(px((x + y * slant) * stretch * size), px(-y * size));
        if let Some(p) = trace(strokes, PathBuilder::fill(), place) {
            w.paint_path(p, paint);
        }
        if let Some(wide) = bolder
            && let Some(p) = trace(strokes, PathBuilder::stroke(px(wide * v.scale)), place)
        {
            w.paint_path(p, paint);
        }
    }

    /// A page as a small picture of itself: text as bars, everything else as it is.
    pub fn miniature(&mut self, v: &View, w: &mut Window, cx: &mut App) {
        for item in &v.layout.pages[v.page].items {
            match item.clip {
                Some(area) if area.w > 0.0 && area.h > 0.0 => {
                    let mask = ContentMask { bounds: v.rect(area) };
                    w.with_content_mask(Some(mask), |w| self.small(item, v, w, cx));
                }
                Some(_) => {}
                None => self.small(item, v, w, cx),
            }
        }
    }

    fn small(&mut self, item: &Placed, v: &View, w: &mut Window, cx: &mut App) {
        match &item.what {
            What::Fill { rect, color: c } => w.paint_quad(fill(v.rect(*rect), page_color(*c))),
            What::Cell(_) => {}
            What::Rule { from, to, border } => {
                let paint = border.color.map_or(on_page().edge, page_color).opacity(0.6);
                rule(v, *from, *to, &Border { style: LineStyle::Single, ..*border }, paint, w);
            }
            What::Art { rect, art, .. } => {
                draw::art(*rect, art, &mut Screen { painter: self, v, w, cx, fade: 1.0, lit: Lit::default() });
            }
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
                        let h = v.len(tall * 0.46).max(hair(w));
                        for b in bars {
                            let ink = match b.what {
                                (Some(c), large) if c != Rgb(0, 0, 0) => {
                                    page_color(c).opacity(if large { 0.72 } else { 0.4 })
                                }
                                (_, true) => on_page().quiet.opacity(0.62),
                                _ => on_page().quiet.opacity(0.3),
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

/// The window as something that pages are drawn on.
struct Screen<'a, 'v> {
    painter: &'a mut Painter,
    v: &'a View<'v>,
    w: &'a mut Window,
    cx: &'a mut App,
    /// How strong the letters and lines are.
    fade: f32,
    lit: Lit,
}

/// The areas of a page that something lies in so far, and whether that is a picture. Those are as bright on
/// a dark page as on a white one, so what is on them keeps its colours too.
#[derive(Default)]
struct Lit(Vec<(Rect, bool)>);

impl Lit {
    fn put(&mut self, area: Rect, picture: bool) {
        // Without a picture below nothing changes.
        if picture || !self.0.is_empty() {
            self.0.push((area, picture));
        }
    }

    /// How a colour shows at a place.
    fn color(&self, c: Rgb, (x, y): (f32, f32)) -> Hsla {
        let there = self.0.iter().rev().find(|(r, _)| r.contains(x, y));
        if there.is_some_and(|t| t.1) { color(c) } else { page_color(c) }
    }
}

impl Canvas for Screen<'_, '_> {
    fn begins(&mut self, item: &Placed) -> bool {
        let margin = matches!(item.area, Area::Header | Area::Footer);
        // Headers and footers step back while the text is being written.
        self.fade = if margin && self.v.margins.is_none() { 0.62 } else { 1.0 };
        self.v.margins.is_none_or(|only| only == margin)
    }

    fn shows(&self, area: Rect) -> bool {
        self.v.shows(area)
    }

    fn within(&mut self, area: Rect, what: Inside) {
        if !self.shows(area) {
            return;
        }
        let mask = ContentMask { bounds: self.v.rect(area) };
        let (painter, cx) = (&mut *self.painter, &mut *self.cx);
        let (v, fade, lit) = (self.v, self.fade, std::mem::take(&mut self.lit));
        self.lit = self.w.with_content_mask(Some(mask), |w| {
            let mut inside = Screen { painter, v, w, cx, fade, lit };
            what.draw(&mut inside);
            inside.lit
        });
    }

    fn fill(&mut self, area: Rect, c: Rgb) {
        if self.shows(area) {
            self.w.paint_quad(fill(self.v.rect(area), page_color(c)));
        }
        self.lit.put(area, false);
    }

    fn rule(&mut self, from: (f32, f32), to: (f32, f32), border: &Border, c: Rgb) {
        let ink = self.lit.color(c, from).opacity(self.fade);
        rule(self.v, from, to, border, ink, self.w);
    }

    fn letters(&mut self, _: &ParaBox, letters: &[Letter]) {
        let (painter, v, fade, lit) = (&mut *self.painter, self.v, self.fade, &self.lit);
        // Letters do not hide each other, so they can go to the window as one layer.
        self.w.paint_layer(|w| {
            letters.iter().for_each(|l| painter.letter(v, l, lit.color(l.color, (l.x, l.y)).opacity(fade), w))
        });
    }

    fn image(&mut self, r: Rect, i: &Image) -> bool {
        let v = self.v;
        self.lit.put(r, true);
        if i.outline != Outline::Rect || i.turn != 0.0 || i.tiles.is_some() {
            return self.cut(r, Ink::Picture(i.clone()), &i.outline, i.turn);
        }
        // The whole picture is larger than what is left after cropping.
        let whole = i.whole(r);
        match self.painter.pictures.whole(i, whole.w * v.scale * self.w.scale_factor(), self.w, self.cx) {
            Picture::Ready(i) => {
                let shown = v.rect(r).intersect(&v.rect(whole));
                let _ = self.w.paint_image(shown, v.rect(whole), Corners::default(), i, 0, false);
            }
            Picture::Loading => self.w.paint_quad(fill(v.rect(r), on_page().fill)),
            Picture::Bad => return false,
        }
        true
    }

    fn shape(&mut self, r: Rect, s: &Shape) {
        if let Some(Fill::Blend(b)) = &s.fill {
            let mut b = Blend::clone(b);
            b.stops.iter_mut().for_each(|s| s.color = page_rgb(s.color));
            self.cut(r, Ink::Blend(b.into()), &s.outline, s.turn);
        }
        let plain = match s.fill {
            Some(Fill::Plain(c, a)) => Some(page_color(c).opacity(a)),
            _ => None,
        };
        if s.fill.as_ref().is_some_and(|f| f.ground().is_some()) {
            self.lit.put(r, false);
        }
        let edge = s.line.map(|l| self.lit.color(l.color, r.middle()).opacity(l.alpha));
        let (v, w) = (self.v, &mut *self.w);
        let rounded = match s.outline {
            Outline::Rect => Some(0.0),
            Outline::Round(k) => Some(k * r.w.min(r.h)),
            _ => None,
        };
        let solid = s.line.is_none_or(|l| l.style == LineStyle::Single);
        if let (Some(radius), 0.0, true) = (rounded, s.turn, solid) {
            let b = v.rect(r);
            if let Some(plain) = plain {
                w.paint_quad(fill(b, plain).corner_radii(v.len(radius)));
            }
            if let Some((l, ink)) = s.line.zip(edge) {
                // Lines are centred on the edge.
                let t = v.len(l.width).max(hair(w));
                let mut edge = fill(b.dilate(t / 2.0), gpui::transparent_black());
                edge.corner_radii = Corners::all(v.len(radius) + if radius > 0.0 { t / 2.0 } else { px(0.0) });
                edge.border_widths = gpui::Edges::all(t);
                edge.border_color = ink;
                w.paint_quad(edge);
            }
            return;
        }
        let steps = s.outline.steps(r, s.turn);
        if let Some(plain) = plain
            && let Some(p) = trace(&steps, PathBuilder::fill(), |x, y| v.at(x, y))
        {
            w.paint_path(p, plain);
        }
        if let Some((l, ink)) = s.line.zip(edge) {
            let width = v.len(l.width).max(hair(w));
            if let Some(p) = trace(&steps, dashed(PathBuilder::stroke(width), l.style, width), |x, y| v.at(x, y)) {
                w.paint_path(p, ink);
            }
        }
    }

    fn missing(&mut self, area: Rect, name: &str) {
        missing(self.v, area, name, self.w, self.cx);
    }

    fn cell(&mut self, c: &CellAt, ground: Option<Rgb>) {
        if self.v.selected.cells.contains_key(&c.id()) && self.shows(c.rect) {
            self.w.paint_quad(fill(self.v.rect(c.rect), tint(ground)));
        }
    }

    fn line(&mut self, para: &ParaBox, n: usize, (x, y): (f32, f32), ground: Option<Rgb>) {
        let (v, l, shaped) = (self.v, &para.lines[n], &*para.shaped);
        let chosen = v.selected.text.get(&para.para.id);
        let hits = v.found.get(&para.para.id).map_or(&[][..], |f| f);
        for r in hits {
            let ink = if chosen == Some(r) { on_page().found_now } else { on_page().found };
            for (a, z) in para.spans(n, r) {
                let place = v.rect(Rect::new(x + a, y, z - a, l.height));
                self.w.paint_quad(fill(place, ink).corner_radii(v.len(2.0)));
            }
        }
        if let Some(r) = chosen.filter(|r| !hits.contains(r)) {
            let mut spans = para.spans(n, r);
            // The paragraph mark shows as selected too, so that empty lines do.
            if r.end > shaped.len && n + 1 == para.lines.len() {
                let (end, wide) = (para.edges(n).1, shaped.mark.size * 0.35);
                spans.push(if para.format.bidi { (end - wide, end) } else { (end, end + wide) });
            }
            for (a, z) in spans {
                self.w.paint_quad(fill(v.rect(Rect::new(x + a, y, z - a, l.height)), tint(ground)));
            }
        }
        if let Some(marks) = v.marks.map(|marks| marks(para.para.id)).filter(|m| !m.is_empty()) {
            self.mistakes(&marks, para, n, (x, y));
        }
        if v.signs {
            signs::show(v, para, n, (x, y), ground, self.w, self.cx);
        }
    }
}

impl Screen<'_, '_> {
    /// A red wave below words with a mistake.
    fn mistakes(&mut self, marks: &[Range<usize>], para: &ParaBox, n: usize, (x, y): (f32, f32)) {
        let (v, l) = (self.v, &para.lines[n]);
        let wide = v.len(0.85).max(hair(self.w)).min(px(2.5));
        // Letters this small are not read, and the waves would only be a grey haze.
        if l.height * v.scale < 5.0 {
            return;
        }
        let style = UnderlineStyle { thickness: wide, color: Some(on_page().danger), wavy: true };
        // The wave is three times as high as it is thick, and it stays within its line.
        let room = y + l.height - 2.2;
        for r in marks {
            for (a, z) in para.spans(n, &(r.start as u32..r.end as u32)) {
                self.w.paint_underline(v.at(x + a, (y + l.base + 1.4).min(room)), v.len(z - a), &style);
            }
        }
    }

    /// Draws what fills an outline and is more than a colour. It tells whether that can be drawn.
    fn cut(&mut self, r: Rect, what: Ink, outline: &Outline, turn: f32) -> bool {
        let v = self.v;
        let steps = outline.steps(Rect::new(0.0, 0.0, r.w, r.h), turn);
        let simple = matches!(what, Ink::Blend(_)) && *outline == Outline::Rect && turn == 0.0;
        let ground = match &what {
            Ink::Blend(b) => Fill::Blend(b.clone()).ground().map(page_color),
            Ink::Picture(_) => Some(on_page().fill),
        };
        let cut = Cut { what, steps, size: (r.w, r.h), turn };
        let bounds = cut.bounds().moved(r.x, r.y);
        if bounds.w <= 0.0 || bounds.h <= 0.0 {
            return true;
        }
        let need = bounds.w * v.scale * self.w.scale_factor();
        // A blend without an edge of its own looks the same when it is painted small.
        let need = if simple { need.min(256.0) } else { need };
        match self.painter.pictures.cut(cut, need, self.w, self.cx) {
            Picture::Ready(i) => {
                let _ = self.w.paint_image(v.rect(bounds), v.rect(bounds), Corners::default(), i, 0, false);
            }
            Picture::Loading => {
                let path = trace(&outline.steps(r, turn), PathBuilder::fill(), |x, y| v.at(x, y));
                if let Some((path, ground)) = path.zip(ground) {
                    self.w.paint_path(path, ground);
                }
            }
            Picture::Bad => return false,
        }
        true
    }
}

/// The thinnest line the screen can show.
pub(crate) fn hair(w: &Window) -> Pixels {
    px(1.0 / w.scale_factor())
}

/// The colour over what is selected. On some grounds another one is needed, or it would hardly show.
fn tint(under: Option<Rgb>) -> Hsla {
    let (all, ground) = (on_page().select, under.map_or(on_page().paper, page_color));
    all.into_iter().find(|c| contrast(on(*c, ground), ground) >= 1.3).unwrap_or(all[2])
}

/// The colour for text or lines that may not state one, on some ground.
pub(crate) fn ink(c: Option<Rgb>, ground: Option<Rgb>) -> Hsla {
    page_color(draw::ink(c, ground))
}

fn dashed(p: PathBuilder, style: LineStyle, width: Pixels) -> PathBuilder {
    match draw::dashes(style) {
        [] => p,
        all => p.dash_array(&all.iter().map(|d| width * *d).collect::<Vec<_>>()),
    }
}

/// A straight line that runs across or down.
fn rule(v: &View, from: (f32, f32), to: (f32, f32), b: &Border, paint: Hsla, w: &mut Window) {
    let thick = v.len(b.width).max(hair(w));
    let (p, q) = (v.at(from.0, from.1), v.at(to.0, to.1));
    if !Bounds::from_corners(p, q).dilate(thick * 3.0).intersects(&v.clip) {
        return;
    }
    border(p, q, thick, b, paint, w);
}

/// Draws a line across or down.
pub fn stroke(p: Point<Pixels>, q: Point<Pixels>, thick: Pixels, style: LineStyle, paint: Hsla, w: &mut Window) {
    border(p, q, thick, &Border { style, width: f32::from(thick), space: 0.0, color: None }, paint, w);
}

/// The same for one from a document, whose width is drawn this thick.
fn border(p: Point<Pixels>, q: Point<Pixels>, thick: Pixels, b: &Border, paint: Hsla, w: &mut Window) {
    let at = |p: Point<Pixels>| (f32::from(p.x), f32::from(p.y));
    match draw::strokes(at(p), at(q), f32::from(thick), b) {
        Strokes::Bars(all) => {
            for r in all {
                w.paint_quad(fill(Bounds::new(point(px(r.x), px(r.y)), size(px(r.w), px(r.h))), paint));
            }
        }
        Strokes::Along(steps) => {
            let pen = dashed(PathBuilder::stroke(thick), b.style, thick);
            if let Some(path) = trace(&steps, pen, |x, y| point(px(x), px(y))) {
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
    let t = on_page();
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

pub fn trace(s: &[Step], mut p: PathBuilder, at: impl Fn(f32, f32) -> Point<Pixels>) -> Option<Path> {
    if s.len() < 2 {
        return None;
    }
    for s in s {
        match *s {
            Step::Move(x, y) => p.move_to(at(x, y)),
            Step::Line(x, y) => p.line_to(at(x, y)),
            Step::Quad(a, b, x, y) => p.curve_to(at(x, y), at(a, b)),
            Step::Cubic(a, b, c, d, x, y) => p.cubic_bezier_to(at(x, y), at(a, b), at(c, d)),
            Step::Close => p.close(),
        }
    }
    p.build().ok()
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
    use crate::theme::darken;

    #[test]
    fn what_is_selected_shows_on_every_ground() {
        for dark in [false, true] {
            darken(dark, dark);
            selected_shows();
        }
        darken(false, false);
    }

    fn selected_shows() {
        for i in 0..16u32.pow(3) {
            let ground = Rgb((i % 16 * 17) as u8, (i / 16 % 16 * 17) as u8, (i / 256 * 17) as u8);
            let (tint, below) = (tint(Some(ground)), page_color(ground));
            assert!(contrast(on(tint, below), below) >= 1.29, "{ground:?}");
        }
        // White letters stand on these colours of tables, and stay as easy to read.
        for ground in [Rgb(0x44, 0x72, 0xc4), Rgb(0x4f, 0x81, 0xbd), Rgb(0xc0, 0x50, 0x4d)] {
            let below = page_color(ground);
            assert!(contrast(gpui::white(), on(tint(Some(ground)), below)) > contrast(gpui::white(), below));
        }
    }

    /// Black letters over a photo stay black, also where the page is dark around it.
    #[test]
    fn what_is_on_a_picture_keeps_its_colours() {
        let black = Rgb(0, 0, 0);
        for dark in [false, true] {
            darken(dark, dark);
            let mut lit = Lit::default();
            lit.put(Rect::new(0.0, 0.0, 500.0, 500.0), false);
            assert_eq!(lit.color(black, (50.0, 50.0)), page_color(black));
            lit.put(Rect::new(0.0, 0.0, 100.0, 100.0), true);
            assert_eq!(lit.color(black, (50.0, 50.0)), color(black));
            assert_eq!(lit.color(black, (150.0, 50.0)), page_color(black));
            // A box on the picture is as dark as everywhere.
            lit.put(Rect::new(20.0, 20.0, 40.0, 40.0), false);
            assert_eq!(lit.color(black, (50.0, 50.0)), page_color(black));
            assert_eq!(lit.color(black, (90.0, 50.0)), color(black));
        }
        assert_ne!(color(black), page_color(black));
        darken(false, false);
    }
}
