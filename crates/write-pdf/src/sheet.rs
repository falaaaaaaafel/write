//! A page of the file that is drawn on.
use crate::{
    Source, about,
    places::Places,
    stock::Stock,
    tags::{Marks, Part, is_frame},
};
use krilla::{
    annotation::Annotation,
    color::rgb,
    geom::{self, Path, PathBuilder, Point, Size, Transform},
    num::NormalizedF32,
    paint::{Fill, FillRule, Stroke, StrokeDash},
    surface::Surface,
    tagging::ArtifactType,
    text::{GlyphId, KrillaGlyph},
};
use std::{ops::Range, sync::Arc};
use write_doc::{
    field::LinkTo,
    format::{Border, LineStyle, Rgb},
    model::{NodeId, OBJECT},
};
use write_layout::{
    draw::{Canvas, Letter, Step, dashes},
    fonts::symbol,
    line::ParaBox,
    object::{Image, Rect, Shape},
    page::{Area, CellAt, Placed, What},
    shape::Kind,
};

/// What the pages of a file share.
pub struct Book<'a> {
    source: &'a Source<'a>,
    pub stock: Stock<'a>,
    /// The paragraph that is drawn.
    text: Text,
    language: String,
    pub places: Places<'a>,
    pub marks: Marks,
    /// What had to be left out, by name.
    pub left_out: Vec<String>,
}

/// What the letters of a paragraph are taken from.
#[derive(Default)]
struct Text {
    para: Option<NodeId>,
    chars: Vec<char>,
    /// Where a link begins or ends, or something else interrupts the text.
    cuts: Vec<u32>,
}

impl<'a> Book<'a> {
    pub fn new(source: &'a Source<'a>, pages: Range<usize>) -> Self {
        Book {
            source,
            stock: Stock::new(source),
            text: Text::default(),
            language: about::language(source),
            places: Places::new(source, pages),
            marks: Marks::default(),
            left_out: vec![],
        }
    }

    /// Forgets what was drawn before.
    pub fn begin(&mut self) {
        self.marks = Marks::default();
        self.left_out.clear();
    }

    fn text(&mut self, para: &ParaBox) -> &Text {
        let p = &para.para;
        if self.text.para != Some(p.id) {
            let links = self.places.links(p);
            let links = links.iter().flat_map(|l| [l.range.start as u32, l.range.end as u32]);
            // Text after a drawing begins one later than the drawing itself.
            let mut cuts: Vec<u32> = links.chain(para.shaped.drawings().map(|d| d.0 + 1)).collect();
            cuts.sort_unstable();
            self.text = Text { para: Some(p.id), chars: p.text.chars().collect(), cuts };
        }
        &self.text
    }

    /// What a letter belongs to for those who hear the text.
    fn part(&mut self, para: &ParaBox, l: &Letter) -> Part {
        let lang = about::language_tag(&l.look.format.lang);
        let lang = Some(lang).filter(|lang| *lang != self.language && !lang.is_empty()).map(Arc::from);
        let cuts = &self.text(para).cuts;
        let from = cuts[..cuts.partition_point(|c| *c <= l.cluster.at)].last().copied().unwrap_or(0);
        Part::Text { para: para.para.id, from: if l.label { 0 } else { from }, label: l.label, lang }
    }

    /// What each letter of a line stands for. Several that say something together say it once, and it is
    /// empty for the others.
    fn say(&mut self, para: &ParaBox, letters: &[Letter]) -> Vec<String> {
        let mut out = Vec::with_capacity(letters.len());
        for all in letters.chunk_by(|a, b| a.cluster.at == b.cluster.at && a.label == b.label) {
            let said = self.said(para, &all[0]);
            // The space after a number in a list is not part of what it says.
            let n = said.chars().count();
            if n == all.len() || (all[0].label && n + 1 == all.len()) {
                out.extend(said.chars().chain([' ']).take(all.len()).map(String::from));
            } else {
                out.push(said);
                out.extend(all[1..].iter().map(|_| String::new()));
            }
        }
        out
    }

    /// The text that a letter of a paragraph stands for.
    fn said(&mut self, para: &ParaBox, l: &Letter) -> String {
        let (s, c) = (&para.shaped, l.cluster);
        if l.label {
            return s.said.clone();
        }
        if let Ok(i) = s.stands.binary_search_by_key(&c.at, |t| t.0) {
            return s.stands[i].1.chars().map(|c| sign(l, c)).collect();
        }
        if c.kind == Kind::SoftHyphen {
            return '\u{AD}'.into();
        }
        let chars = &self.text(para).chars;
        let from = (c.at as usize).min(chars.len());
        let to = (from + usize::from(c.len.max(1))).min(chars.len());
        let text = chars[from..to].iter().filter(|c| **c != OBJECT && !c.is_control());
        let f = &l.look.format;
        if f.caps || f.small_caps {
            return text.flat_map(|c| c.to_uppercase()).collect();
        }
        text.map(|c| sign(l, *c)).collect()
    }
}

/// What a character means in the font that it is in, where some fonts have signs in place of letters.
fn sign(l: &Letter, c: char) -> char {
    let private = |c: char| ('\u{E000}'..='\u{F8FF}').contains(&c);
    match symbol(&l.look.format.ascii, c).unwrap_or(c) {
        c if private(c) => '•',
        c => c,
    }
}

pub struct Sheet<'b, 's, 'p> {
    surface: Surface<'p>,
    book: &'b mut Book<'s>,
    /// The page in the file.
    page: usize,
    links: Vec<Linked>,
    /// What the things that are drawn now belong to. Text finds that out letter by letter.
    now: Option<Part>,
    /// What the last things on the page belong to.
    open: Option<Part>,
}

/// A link on a page: where it is there and what it says.
struct Linked {
    para: NodeId,
    to: LinkTo,
    range: Range<usize>,
    text: String,
    areas: Vec<Rect>,
    /// Whether it is read out.
    read: bool,
}

fn paint(c: Rgb) -> Fill {
    Fill { paint: rgb::Color::new(c.0, c.1, c.2).into(), ..Default::default() }
}

fn stroke(c: Rgb, width: f32, style: LineStyle) -> Stroke {
    let dash = match dashes(style) {
        [] => None,
        all => Some(StrokeDash { array: all.iter().map(|d| d * width).collect(), offset: 0.0 }),
    };
    Stroke { paint: paint(c).paint, width, dash, ..Default::default() }
}

/// Printers may leave out a line that has hardly any width.
const THINNEST: f32 = 0.1;

fn boxed(r: Rect) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.push_rect(geom::Rect::from_xywh(r.x, r.y, r.w, r.h)?);
    path.finish()
}

fn trace(steps: &[Step]) -> Option<Path> {
    let mut path = PathBuilder::new();
    for s in steps {
        match *s {
            Step::Move(x, y) => path.move_to(x, y),
            Step::Line(x, y) => path.line_to(x, y),
            Step::Quad(a, b, x, y) => path.quad_to(a, b, x, y),
            Step::Cubic(a, b, c, d, x, y) => path.cubic_to(a, b, c, d, x, y),
            Step::Close => path.close(),
        }
    }
    path.finish()
}

/// A wavy line to the right.
fn wave(path: &mut PathBuilder, (mut x, y): (f32, f32), end: f32, thick: f32) {
    let half = thick * 2.5;
    let mut up = -1.0;
    while x < end {
        let next = (x + half).min(end);
        path.quad_to((x + next) / 2.0, y + up * thick * 2.0, next, y);
        (x, up) = (next, -up);
    }
}

/// Whether two letters look the same.
fn alike(a: &Letter, b: &Letter) -> bool {
    std::ptr::eq(a.look, b.look) && a.color == b.color && a.label == b.label
}

impl Canvas for Sheet<'_, '_, '_> {
    fn begins(&mut self, item: &Placed) -> bool {
        self.now = match (item.area, &item.what) {
            (Area::Header, _) => Some(Part::Aside(ArtifactType::Header)),
            (Area::Footer, _) => Some(Part::Aside(ArtifactType::Footer)),
            (Area::Separator, _) => Some(Part::Aside(ArtifactType::Layout)),
            (_, What::Art { rect, owner, .. }) => {
                let shown = self.book.source.layout.shown(owner.0);
                let drawing = shown.and_then(|s| s.shaped.drawings().find(|d| d.0 == owner.1));
                let frame = drawing.is_some_and(|d| is_frame(d.1));
                let read = !frame && self.book.marks.draws(*owner, self.page, *rect);
                Some(if read { Part::Drawing(owner.0, owner.1) } else { Part::Aside(ArtifactType::Layout) })
            }
            _ => None,
        };
        true
    }

    fn cell(&mut self, at: &CellAt, _: Option<Rgb>) {
        self.book.marks.cell(at.id());
    }

    fn fill(&mut self, area: Rect, color: Rgb) {
        if let Some(path) = boxed(area) {
            self.mark_line();
            self.path(&path, Some(paint(color)), None);
        }
    }

    fn rule(&mut self, from: (f32, f32), to: (f32, f32), border: &Border, color: Rgb) {
        self.mark_line();
        let across = (to.1 - from.1).abs() <= (to.0 - from.0).abs();
        let thick = border.width.max(THINNEST);
        let solid = |shift: f32| {
            let shift = shift - thick / 2.0;
            boxed(match across {
                true => Rect::new(from.0, from.1 + shift, to.0 - from.0, thick),
                false => Rect::new(from.0 + shift, from.1, thick, to.1 - from.1),
            })
        };
        let path = match border.style {
            LineStyle::Single => solid(0.0),
            LineStyle::Double => {
                if let Some(first) = solid(-thick) {
                    self.path(&first, Some(paint(color)), None);
                }
                solid(thick)
            }
            _ => {
                let mut path = PathBuilder::new();
                path.move_to(from.0, from.1);
                if border.style == LineStyle::Wave && across {
                    wave(&mut path, from, to.0, thick);
                } else {
                    path.line_to(to.0, to.1);
                }
                if let Some(path) = path.finish() {
                    self.path(&path, None, Some(stroke(color, thick, border.style)));
                }
                return;
            }
        };
        if let Some(path) = path {
            self.path(&path, Some(paint(color)), None);
        }
    }

    fn letters(&mut self, para: &ParaBox, letters: &[Letter]) {
        let mut said = self.book.say(para, letters).into_iter();
        let cuts = match self.now {
            None => self.book.text(para).cuts.clone(),
            Some(_) => vec![],
        };
        // A link takes a part of letters that may all look the same.
        let piece = |l: &Letter| cuts.partition_point(|c| *c <= l.cluster.at);
        for run in letters.chunk_by(|a, b| alike(a, b) && piece(a) == piece(b)) {
            let part = self.now.clone().unwrap_or_else(|| self.book.part(para, &run[0]));
            self.mark(part);
            self.run(run, &mut said);
        }
    }

    fn line(&mut self, para: &ParaBox, n: usize, (x, y): (f32, f32), _: Option<Rgb>) {
        let l = &para.lines[n];
        // The first rows of a table may be there again on the next page.
        if matches!(self.now, None | Some(Part::Aside(ArtifactType::PaginationOther))) {
            let read = self.book.marks.is_new(para.para.id, n);
            self.now = (!read).then_some(Part::Aside(ArtifactType::PaginationOther));
        }
        for link in self.book.places.links(&para.para).iter() {
            let range = link.range.start as u32..link.range.end as u32;
            let areas = para.spans(n, &range).into_iter().map(|(a, z)| Rect::new(x + a, y, z - a, l.height));
            let areas: Vec<Rect> = areas.collect();
            if areas.is_empty() {
                continue;
            }
            match self.links.iter_mut().find(|l| l.para == para.para.id && l.range == link.range) {
                Some(l) => l.areas.extend(areas),
                None => self.links.push(Linked {
                    para: para.para.id,
                    to: link.to.clone(),
                    range: link.range.clone(),
                    text: para.para.plain_in(link.range.clone()),
                    areas,
                    read: self.now.is_none(),
                }),
            }
        }
    }

    fn image(&mut self, area: Rect, image: &Image) -> bool {
        let Some(pixels) = self.book.stock.picture(&image.part) else { return false };
        self.mark_drawing();
        let whole = image.whole(area);
        let (Some(size), Some(clip)) = (Size::from_wh(whole.w, whole.h), boxed(area)) else { return true };
        let (x, y) = area.middle();
        self.surface.push_transform(&Transform::from_rotate_at(image.turn, x, y));
        self.surface.push_clip_path(&clip, &FillRule::NonZero);
        let side = |mirrored: bool, near: f32, far: f32| if mirrored { (-1.0, far) } else { (1.0, near) };
        let (sx, x) = side(image.flip.0, whole.x, whole.right());
        let (sy, y) = side(image.flip.1, whole.y, whole.bottom());
        self.surface.push_transform(&Transform::from_row(sx, 0.0, 0.0, sy, x, y));
        self.surface.draw_image(pixels, size);
        (0..3).for_each(|_| self.surface.pop());
        true
    }

    fn shape(&mut self, area: Rect, shape: &Shape) {
        let (steps, closed) = shape.steps(area);
        let fill = shape.fill.filter(|_| closed).map(|(color, alpha)| Fill {
            opacity: NormalizedF32::new(alpha.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE),
            ..paint(color)
        });
        let line = shape.line.map(|l| stroke(l.color, l.width.max(THINNEST), l.style));
        // What has neither would come out black.
        if let Some(path) = trace(&steps).filter(|_| fill.is_some() || line.is_some()) {
            self.mark_drawing();
            self.path(&path, fill, line);
        }
    }

    fn missing(&mut self, area: Rect, name: &str) {
        self.book.left_out.push(name.into());
        self.mark_drawing();
        if let Some(path) = boxed(area) {
            let edge = stroke(Rgb(0xC7, 0xC7, 0xCC), 0.5, LineStyle::Single);
            self.path(&path, Some(paint(Rgb(0xF2, 0xF2, 0xF7))), Some(edge));
        }
    }
}

impl<'b, 's, 'p> Sheet<'b, 's, 'p> {
    pub fn new(surface: Surface<'p>, book: &'b mut Book<'s>, page: usize) -> Self {
        Sheet { surface, book, page, links: vec![], now: None, open: None }
    }

    /// Ends the page and gives the links that belong on it, with the paragraph and character where each
    /// of them begins if it is read out.
    pub fn finish(mut self) -> Vec<(Annotation, Option<(NodeId, usize)>)> {
        if self.open.take().is_some() {
            self.surface.end_tagged();
        }
        self.surface.finish();
        let link = |l: &Linked| {
            let from = l.read.then_some((l.para, l.range.start));
            Some((self.book.places.link(&l.to, &l.areas, &l.text)?, from))
        };
        self.links.iter().filter_map(link).collect()
    }

    /// Says what the things that are drawn next belong to.
    fn mark(&mut self, part: Part) {
        if self.open.as_ref() == Some(&part) {
            return;
        }
        if self.open.is_some() {
            self.surface.end_tagged();
        }
        let id = self.surface.start_tagged(part.tag());
        self.book.marks.add(part.clone(), id);
        self.open = Some(part);
    }

    fn mark_drawing(&mut self) {
        self.mark(self.now.clone().unwrap_or(Part::Aside(ArtifactType::Layout)));
    }

    /// Lines and colours are not read out.
    fn mark_line(&mut self) {
        let kind = match self.now {
            Some(Part::Aside(kind)) => kind,
            _ => ArtifactType::Layout,
        };
        self.mark(Part::Aside(kind));
    }

    fn path(&mut self, path: &Path, fill: Option<Fill>, stroke: Option<Stroke>) {
        self.surface.set_fill(fill);
        self.surface.set_stroke(stroke);
        self.surface.draw_path(path);
        self.surface.set_stroke(None);
    }

    /// Letters next to each other that look the same, and what each of them says.
    fn run(&mut self, run: &[Letter], said: &mut impl Iterator<Item = String>) {
        let (first, l) = (&run[0], run[0].look);
        let Some(letters) = self.book.stock.letters(usize::from(l.face.0)) else {
            return said.take(run.len()).for_each(drop);
        };
        let mut text = String::new();
        let mut glyphs: Vec<KrillaGlyph> = Vec::with_capacity(run.len());
        let (slant, stretch) = (first.slant(), l.format.scale);
        for (i, g) in run.iter().enumerate() {
            let range = match (said.next().unwrap_or_default(), glyphs.last()) {
                (s, Some(before)) if s.is_empty() => before.text_range.clone(),
                (s, _) => {
                    text.push_str(&s);
                    text.len() - s.len()..text.len()
                }
            };
            let wide = |x: f32| x / l.size / stretch;
            let next = run.get(i + 1).map_or(g.cluster.width, |n| n.x - g.x);
            let up = (first.y - g.y) / l.size;
            glyphs.push(KrillaGlyph::new(GlyphId::new(g.glyph), wide(next), 0.0, up, 0.0, range, None));
        }
        self.surface.set_fill(Some(paint(first.color)));
        self.surface.set_stroke(first.thickened().then(|| stroke(first.color, l.size / 30.0, LineStyle::Single)));
        // Letters lean and stretch from where the first of them stands.
        let shaped = slant != 0.0 || stretch != 1.0;
        let at = if shaped { Point::from_xy(0.0, 0.0) } else { Point::from_xy(first.x, first.y) };
        if shaped {
            let t = Transform::from_row(stretch, 0.0, -slant * stretch, 1.0, first.x, first.y);
            self.surface.push_transform(&t);
        }
        self.surface.draw_glyphs(at, &glyphs, letters.font, &text, l.size, letters.outlined);
        if shaped {
            self.surface.pop();
        }
        self.surface.set_stroke(None);
    }
}
