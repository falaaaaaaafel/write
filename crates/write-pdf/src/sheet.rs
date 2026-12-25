//! A page of the file that is drawn on.
use crate::{
    Source, about,
    places::Places,
    says::Says,
    stock::{Stock, Typeface},
    tags::{Marks, Part, is_frame},
};
use krilla::{
    annotation::Annotation,
    color::rgb,
    geom::{self, Path, PathBuilder, Point, Size, Transform},
    num::NormalizedF32,
    paint::{Fill, FillRule, LinearGradient, RadialGradient, SpreadMethod, Stop, Stroke, StrokeDash},
    surface::Surface,
    tagging::ArtifactType,
    text::{GlyphId, KrillaGlyph},
};
use std::{
    collections::{BTreeSet, HashMap},
    mem::ManuallyDrop,
    ops::Range,
    sync::Arc,
};
use write_doc::{
    Pos,
    field::LinkTo,
    format::{Border, LineStyle, Rgb},
};
use write_layout::{
    draw::{Canvas, Inside, Letter, Strokes, dashes, strokes},
    line::ParaBox,
    object::{self, Blend, Image, Outline, Rect, Run, Shape, Step},
    page::{Area, CellAt, Placed, What},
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
    /// The fonts whose letters are only drawn.
    pub drawn: BTreeSet<String>,
}

#[derive(Default)]
struct Text {
    says: Says,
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
            drawn: BTreeSet::new(),
        }
    }

    /// Forgets what was drawn before.
    pub fn begin(&mut self) {
        self.marks = Marks::default();
        self.left_out.clear();
        self.drawn.clear();
    }

    fn text(&mut self, para: &ParaBox) -> &Text {
        let p = &para.para;
        if self.text.says.para != Some(p.id) {
            let links = self.places.links(p);
            let links = links.iter().flat_map(|l| [l.range.start as u32, l.range.end as u32]);
            // Text after a drawing begins one later than the drawing itself.
            let mut cuts: Vec<u32> = links.chain(para.shaped.drawings().map(|d| d.0 + 1)).collect();
            cuts.sort_unstable();
            self.text = Text { says: Says::of(para), cuts };
        }
        &self.text
    }

    /// What a letter belongs to for those who hear the text.
    fn part(&mut self, para: &ParaBox, l: &Letter) -> Part {
        let lang = about::language_tag(&l.look.format.lang);
        let lang = Some(lang).filter(|lang| *lang != self.language && !lang.is_empty()).map(Arc::from);
        let cuts = &self.text(para).cuts;
        let from = cuts[..cuts.partition_point(|c| *c <= l.cluster.at)].last().copied().unwrap_or(0);
        Part::Text { para: para.para.id, from: if l.label { 0 } else { from }, label: l.label, lang, instead: None }
    }
}

pub struct Sheet<'b, 's, 'p> {
    /// It checks that all is in order when it goes, and stops the program if that is not so while another mistake
    /// is on its way out. One that was not finished is left as it is.
    surface: ManuallyDrop<Surface<'p>>,
    book: &'b mut Book<'s>,
    /// The page in the file.
    page: usize,
    links: Vec<Linked>,
    /// The place of each of them in that list, by where it begins.
    known: HashMap<Pos, usize>,
    /// What the things that are drawn now belong to. Text finds that out letter by letter.
    now: Option<Part>,
    /// What the last things on the page belong to.
    open: Option<Part>,
}

/// A link on a page: where it is there and what it says.
struct Linked {
    from: Pos,
    to: LinkTo,
    text: String,
    areas: Vec<Rect>,
    /// Whether it is read out.
    read: bool,
}

fn paint(c: Rgb) -> Fill {
    Fill { paint: rgb::Color::new(c.0, c.1, c.2).into(), ..Default::default() }
}

fn part(v: f32) -> NormalizedF32 {
    NormalizedF32::new(v.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE)
}

/// A blend across an area that may be turned. One in frames has no counterpart in PDF.
fn blend(b: &Blend, area: Rect, turn: f32) -> Option<Fill> {
    let stop = |s: &object::Stop| Stop {
        offset: part(f32::from(s.at) / 1000.0),
        color: rgb::Color::new(s.color.0, s.color.1, s.color.2).into(),
        opacity: part(f32::from(s.alpha) / 255.0),
    };
    let stops = b.stops.iter().map(stop).collect();
    let (transform, spread_method, anti_alias) = (Transform::identity(), SpreadMethod::Pad, false);
    let paint = match b.run {
        Run::Along(_) => {
            let ((x1, y1), (x2, y2)) = b.ends(area, turn);
            LinearGradient { x1, y1, x2, y2, transform, spread_method, stops, anti_alias }.into()
        }
        Run::Round => {
            let ((cx, cy), cr) = Blend::circle(area);
            RadialGradient { fx: cx, fy: cy, fr: 0.0, cx, cy, cr, transform, spread_method, stops, anti_alias }.into()
        }
        Run::Frames(..) => return None,
    };
    Some(Fill { paint, ..Default::default() })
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

/// A letter and what it says.
struct Told<'a> {
    letter: Letter<'a>,
    says: String,
    /// Whether a space belongs before it that is not there as a letter.
    apart: bool,
    /// Which part of the paragraph it is in, between its links and drawings.
    piece: usize,
}

/// Whether two letters look the same.
fn alike(a: &Letter, b: &Letter) -> bool {
    let way = |l: &Letter| l.cluster.level % 2;
    std::ptr::eq(a.look, b.look) && a.color == b.color && a.label == b.label && way(a) == way(b)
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

    fn within(&mut self, area: Rect, what: Inside) {
        let Some(path) = boxed(area) else { return };
        // What begins inside has to end there, too.
        self.close();
        self.surface.push_clip_path(&path, &FillRule::NonZero);
        what.draw(self);
        self.close();
        self.surface.pop();
    }

    fn fill(&mut self, area: Rect, color: Rgb) {
        if let Some(path) = boxed(area) {
            self.mark_line();
            self.path(&path, Some(paint(color)), None);
        }
    }

    fn rule(&mut self, from: (f32, f32), to: (f32, f32), border: &Border, color: Rgb) {
        self.mark_line();
        let thick = border.width.max(THINNEST);
        let steps = match strokes(from, to, thick, border.style) {
            Strokes::Bars(all) => {
                for bar in all.into_iter().filter_map(boxed) {
                    self.path(&bar, Some(paint(color)), None);
                }
                return;
            }
            Strokes::Along(steps) => steps,
        };
        if let Some(path) = trace(&steps) {
            self.path(&path, None, Some(stroke(color, thick, border.style)));
        }
    }

    fn letters(&mut self, para: &ParaBox, letters: &[Letter]) {
        let mut letters = letters.to_vec();
        // They come from left to right, but where text runs both ways it is read in another order.
        letters.sort_by_key(|l| (!l.label, l.cluster.at));
        let says = self.book.text(para).says.letters(&para.shaped, &letters);
        let cuts = &self.book.text.cuts;
        // A link takes a part of letters that may all look the same.
        let piece = |l: &Letter| if self.now.is_none() { cuts.partition_point(|c| *c <= l.cluster.at) } else { 0 };
        let all = letters.into_iter().zip(says);
        let all: Vec<Told> =
            all.map(|(letter, (apart, says))| Told { piece: piece(&letter), letter, apart, says }).collect();
        for run in all.chunk_by(|a, b| alike(&a.letter, &b.letter) && a.piece == b.piece) {
            let first = &run[0].letter;
            let Some(face) = self.book.stock.typeface(usize::from(first.look.face.0)) else { continue };
            let mut part = self.now.clone().unwrap_or_else(|| self.book.part(para, first));
            if face.outlined {
                self.book.drawn.insert(first.face.family.clone());
                // Shapes say nothing by themselves.
                if let Part::Text { instead, .. } = &mut part {
                    let space = |t: &Told| if t.apart { " " } else { "" };
                    *instead = Some(run.iter().flat_map(|t| [space(t), &t.says]).collect::<String>().into());
                }
            }
            self.mark(part);
            self.run(run, face);
        }
    }

    fn leaders(&mut self, para: &ParaBox, letters: &[Letter]) {
        self.mark_line();
        // Nobody reads them out, but they are there for those who copy the text.
        let sign = |l: &Letter| para.shaped.leaders.iter().find(|s| s.glyph == l.glyph).map(|s| s.sign);
        let says = |l: &Letter| sign(l).map_or(String::new(), String::from);
        let all = letters.iter().map(|l| Told { letter: *l, says: says(l), apart: false, piece: 0 });
        for run in all.collect::<Vec<_>>().chunk_by(|a, b| alike(&a.letter, &b.letter)) {
            if let Some(face) = self.book.stock.typeface(usize::from(run[0].letter.look.face.0)) {
                self.run(run, face);
            }
        }
    }

    fn line(&mut self, para: &ParaBox, n: usize, (x, y): (f32, f32), _: Option<Rgb>) {
        let (l, id) = (&para.lines[n], para.para.id);
        // The first rows of a table may be there again on the next page.
        if matches!(self.now, None | Some(Part::Aside(ArtifactType::PaginationOther))) {
            let read = self.book.marks.is_new(id, n);
            self.now = (!read).then_some(Part::Aside(ArtifactType::PaginationOther));
        }
        // They are in order and none is inside another.
        let links = self.book.places.links(&para.para);
        let here = &links[links.partition_point(|k| k.range.end as u32 <= l.chars.start)..];
        for link in here.iter().take_while(|k| (k.range.start as u32) < l.chars.end) {
            let range = link.range.start as u32..link.range.end as u32;
            let areas = para.spans(n, &range).into_iter().map(|(a, z)| Rect::new(x + a, y, z - a, l.height));
            let areas: Vec<Rect> = areas.collect();
            if areas.is_empty() {
                continue;
            }
            let from = Pos { para: id, at: link.range.start };
            if let Some(known) = self.known.get(&from) {
                self.links[*known].areas.extend(areas);
                continue;
            }
            self.known.insert(from, self.links.len());
            let text = self.book.text(para).says.shown(&para.shaped, range);
            self.links.push(Linked { from, to: link.to.clone(), text, areas, read: self.now.is_none() });
        }
    }

    fn image(&mut self, area: Rect, image: &Image) -> bool {
        let Some(pixels) = self.book.stock.picture(image) else { return false };
        let clip = trace(&image.outline.steps(area, image.turn));
        let Some(clip) = clip.filter(|_| area.w > 0.0 && area.h > 0.0) else { return true };
        self.mark_drawing();
        self.surface.push_clip_path(&clip, &FillRule::NonZero);
        let (x, y) = area.middle();
        self.surface.push_transform(&Transform::from_rotate_at(image.turn, x, y));
        match image.tiles.zip(self.book.stock.natural(&image.part)) {
            Some(((sx, sy), (w, h))) => {
                // So many that nobody could see them would only make the file large.
                let least = |of: f32| (of / 200.0).max(1.0);
                let (w, h) = ((w * sx).max(least(area.w)), (h * sy).max(least(area.h)));
                let count = |all: f32, one: f32| (all / one).ceil() as u16;
                for (i, j) in (0..count(area.h, h)).flat_map(|j| (0..count(area.w, w)).map(move |i| (i, j))) {
                    let place = Rect::new(area.x + f32::from(i) * w, area.y + f32::from(j) * h, w, h);
                    self.put(pixels.clone(), place, (false, false));
                }
            }
            None => self.put(pixels, image.whole(area), image.flip),
        }
        self.surface.pop();
        self.surface.pop();
        true
    }

    fn shape(&mut self, area: Rect, shape: &Shape) {
        let line =
            shape.line.map(|l| Stroke { opacity: part(l.alpha), ..stroke(l.color, l.width.max(THINNEST), l.style) });
        let fill = match &shape.fill {
            Some(object::Fill::Plain(color, alpha)) => Some(Fill { opacity: part(*alpha), ..paint(*color) }),
            Some(object::Fill::Blend(b)) => {
                let fill = blend(b, area, shape.turn);
                if fill.is_none() {
                    self.frames(area, shape.turn, &shape.outline, b);
                }
                fill
            }
            _ => None,
        };
        let path = trace(&shape.outline.steps(area, shape.turn));
        // What has neither would come out black.
        if let Some(path) = path.filter(|_| fill.is_some() || line.is_some()) {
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
        Sheet {
            surface: ManuallyDrop::new(surface),
            book,
            page,
            links: vec![],
            known: HashMap::new(),
            now: None,
            open: None,
        }
    }

    /// Ends the page and gives the links that belong on it, with the place where each of them begins if it
    /// is read out.
    pub fn finish(mut self) -> Vec<(Annotation, Option<Pos>)> {
        self.close();
        ManuallyDrop::into_inner(self.surface).finish();
        let link = |l: &Linked| Some((self.book.places.link(&l.to, &l.areas, &l.text)?, l.read.then_some(l.from)));
        self.links.iter().filter_map(link).collect()
    }

    fn close(&mut self) {
        if self.open.take().is_some() {
            self.surface.end_tagged();
        }
    }

    /// Says what the things that are drawn next belong to.
    fn mark(&mut self, part: Part) {
        // Two that follow each other may say the same, and still both say it.
        let drawn = matches!(part, Part::Text { instead: Some(_), .. });
        if self.open.as_ref() == Some(&part) && !drawn {
            return;
        }
        self.close();
        let id = self.surface.start_tagged(part.tag());
        self.book.marks.add(part.clone(), id);
        self.open = Some(part);
    }

    /// A picture in a place, not turned.
    fn put(&mut self, pixels: krilla::image::Image, place: Rect, flip: (bool, bool)) {
        // What is written into a file has to be a number.
        if !place.x.is_finite() || !place.y.is_finite() {
            return;
        }
        let Some(size) = Size::from_wh(place.w, place.h) else { return };
        let side = |mirrored: bool, near: f32, far: f32| if mirrored { (-1.0, far) } else { (1.0, near) };
        let (sx, x) = side(flip.0, place.x, place.right());
        let (sy, y) = side(flip.1, place.y, place.bottom());
        self.surface.push_transform(&Transform::from_row(sx, 0.0, 0.0, sy, x, y));
        self.surface.draw_image(pixels, size);
        self.surface.pop();
    }

    /// A blend that runs in frames, as a picture.
    fn frames(&mut self, area: Rect, turn: f32, outline: &Outline, b: &Arc<Blend>) {
        let pixels = self.book.stock.blend(b);
        let Some(clip) = trace(&outline.steps(area, turn)) else { return };
        self.mark_drawing();
        self.surface.push_clip_path(&clip, &FillRule::NonZero);
        let (x, y) = area.middle();
        self.surface.push_transform(&Transform::from_rotate_at(if b.turns { turn } else { 0.0 }, x, y));
        self.put(pixels, area, (false, false));
        self.surface.pop();
        self.surface.pop();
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

    /// Letters after each other that look the same.
    fn run(&mut self, run: &[Told], face: Typeface) {
        let (first, l) = (&run[0].letter, run[0].letter.look);
        let space = first.face.glyph(' ');
        let mut text = String::new();
        let mut glyphs: Vec<KrillaGlyph> = Vec::with_capacity(run.len());
        let (slant, stretch) = (first.slant(), l.format.scale);
        for (i, Told { letter: g, says, apart, .. }) in run.iter().enumerate() {
            let up = (first.y - g.y) / l.size;
            if let Some(space) = space.filter(|_| *apart) {
                text.push(' ');
                let range = text.len() - 1..text.len();
                glyphs.push(KrillaGlyph::new(GlyphId::new(space), 0.0, 0.0, up, 0.0, range, None));
            }
            let range = match glyphs.last() {
                Some(before) if says.is_empty() => before.text_range.clone(),
                _ => {
                    text.push_str(says);
                    text.len() - says.len()..text.len()
                }
            };
            let next = run.get(i + 1).map_or(g.cluster.width, |n| n.letter.x - g.x);
            glyphs.push(KrillaGlyph::new(GlyphId::new(g.glyph), next / l.size / stretch, 0.0, up, 0.0, range, None));
        }
        self.surface.set_fill(Some(paint(first.color)));
        self.surface.set_stroke(first.thickening().map(|width| stroke(first.color, width, LineStyle::Single)));
        // Letters lean and stretch from where the first of them stands.
        let shaped = slant != 0.0 || stretch != 1.0;
        let at = if shaped { Point::from_xy(0.0, 0.0) } else { Point::from_xy(first.x, first.y) };
        if shaped {
            let t = Transform::from_row(stretch, 0.0, -slant * stretch, 1.0, first.x, first.y);
            self.surface.push_transform(&t);
        }
        self.surface.draw_glyphs(at, &glyphs, face.font, &text, l.size, face.outlined);
        if shaped {
            self.surface.pop();
        }
        self.surface.set_stroke(None);
    }
}
