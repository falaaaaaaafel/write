//! Reads images and shapes: how large they are, where they go and what to draw.
mod geometry;
mod older;
mod paint;
mod words;

pub use geometry::{Contour, Outline, Step};
pub use paint::{Blend, Colors, Fill, Run, Stop, Tone};
pub use words::Words;

use geometry::Geometry;
use rustc_hash::FxHasher;
use std::{
    cell::Cell,
    hash::{Hash, Hasher},
    sync::Arc,
};
use write_doc::{
    Snapshot,
    format::{Edges, LineStyle, Rgb, VAlign},
    model::{Block, NodeId},
    theme::in_hsl,
    xml::{El, Node},
};

/// A rectangle in points, measured from the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn moved(self, dx: f32, dy: f32) -> Self {
        Rect { x: self.x + dx, y: self.y + dy, ..self }
    }
    /// What is in both, without any size when they are apart.
    pub fn common(self, o: Rect) -> Self {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect { x, y, w: (self.right().min(o.right()) - x).max(0.0), h: (self.bottom().min(o.bottom()) - y).max(0.0) }
    }
    /// The smallest rectangle with both in it.
    pub fn around(&self, o: &Rect) -> Self {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect { x, y, w: self.right().max(o.right()) - x, h: self.bottom().max(o.bottom()) - y }
    }
    pub fn middle(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    /// Where a point of this rectangle is once that is turned clockwise around its middle.
    pub fn turned(&self, degrees: f32, x: f32, y: f32) -> (f32, f32) {
        let ((cx, cy), (sin, cos)) = (self.middle(), degrees.to_radians().sin_cos());
        let (dx, dy) = (x - cx, y - cy);
        (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
    }
    /// Where a point on the page is in this rectangle, when that is turned.
    pub fn turned_back(&self, degrees: f32, x: f32, y: f32) -> (f32, f32) {
        self.turned(-degrees, x, y)
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// Something drawn that is not text: an image, a shape or a group of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub size: (f32, f32),
    pub place: Place,
    pub art: Art,
    /// For a line across the text: how much of its width it takes, when that is not its own size, and at which side.
    pub across: Option<(Option<f32>, How)>,
    /// What it shows, in words, for readers who cannot see it.
    pub alt: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// In the text, like a large letter.
    Inline,
    Anchor(Anchor),
}

/// A size given as a part of the page or of the space inside the margins.
pub type Part = (From, f32);

/// Where a floating object sits and how text gets out of its way.
#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    pub x: Along,
    pub y: Along,
    pub wrap: Wrap,
    /// Space kept free around it.
    pub gap: Edges<f32>,
    pub behind: bool,
    /// Higher is closer to the reader.
    pub order: i64,
    /// Size as a part of the page or margins, which wins over the size in points.
    pub relative: (Option<Part>, Option<Part>),
}

/// A position along one direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Along {
    pub from: From,
    pub how: How,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Page,
    Margin,
    Column,
    Paragraph,
    Line,
    Character,
    /// The strips outside the margins.
    StartMargin,
    EndMargin,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Offset(f32),
    /// Part of the size of what it is measured from.
    Part(f32),
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    None,
    Square(Side),
    TopBottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Both,
    Left,
    Right,
    Largest,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Art {
    Image(Image),
    Shape(Box<Shape>),
    /// Each member with its place inside the group, in points.
    Group(Vec<(Rect, Art)>),
    /// Something Write cannot draw yet, by name. Its place is kept.
    Missing(&'static str),
}

impl Art {
    /// How far it is turned clockwise, in degrees.
    pub fn turn(&self) -> f32 {
        match self {
            Art::Image(i) => i.turn,
            Art::Shape(s) => s.turn,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// The part that holds the picture file.
    pub part: Arc<str>,
    /// How much is cut off on each side, as a part of the whole.
    pub crop: Edges<f32>,
    /// Clockwise, in degrees.
    pub turn: f32,
    /// Whether left and right, and above and below, change places.
    pub flip: (bool, bool),
    pub line: Option<Line>,
    /// What shows of it is cut out along this.
    pub outline: Outline,
    pub tone: Tone,
    /// It is put side by side at these parts of its own size, instead of once.
    pub tiles: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub width: f32,
    pub color: Rgb,
    /// How much of it one sees, from 0 to 1.
    pub alpha: f32,
    pub style: LineStyle,
    /// What is at its beginning and at its end.
    pub tips: (Option<Tip>, Option<Tip>),
}

impl Line {
    pub fn new(width: f32, color: Rgb, style: LineStyle) -> Self {
        Line { width, color, alpha: 1.0, style, tips: (None, None) }
    }
}

impl Image {
    /// Where the whole picture is when only a part of it shows in an area. A turn does not count.
    pub fn whole(&self, area: Rect) -> Rect {
        // Files that were made to do harm cut off more than there is.
        let c = Edges {
            top: self.crop.top.clamp(-1e4, 1e4),
            left: self.crop.left.clamp(-1e4, 1e4),
            bottom: self.crop.bottom.clamp(-1e4, 1e4),
            right: self.crop.right.clamp(-1e4, 1e4),
        };
        let left = if self.flip.0 { c.right } else { c.left };
        let top = if self.flip.1 { c.bottom } else { c.top };
        let rest = |a: f32, b: f32| (1.0 - a - b).max(0.01);
        let (w, h) = (area.w / rest(c.left, c.right), area.h / rest(c.top, c.bottom));
        Rect::new(area.x - left * w, area.y - top * h, w, h)
    }

    /// The same picture for another area, so that it stays where it is. Around it there is nothing.
    fn seen_from(self, area: Rect, other: Rect) -> Image {
        let all = self.whole(area);
        let part = |v: f32, of: f32| if of > 0.0 { v / of } else { 0.0 };
        let crop = Edges {
            top: part(other.y - all.y, all.h),
            left: part(other.x - all.x, all.w),
            bottom: part(all.bottom() - other.bottom(), all.h),
            right: part(all.right() - other.right(), all.w),
        };
        Image { crop, ..self }
    }
}

/// The head of an arrow. Its size is in widths of the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tip {
    pub kind: TipKind,
    pub width: f32,
    pub length: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipKind {
    Triangle,
    /// A triangle with a notch.
    Stealth,
    /// Two strokes.
    Open,
    Diamond,
    Oval,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub outline: Outline,
    pub fill: Option<Fill>,
    pub line: Option<Line>,
    pub turn: f32,
    pub text: Option<Arc<TextBox>>,
}

impl Art {
    /// The text inside of shapes.
    pub fn boxes(&self) -> Vec<&TextBox> {
        match self {
            Art::Shape(s) => s.text.as_deref().into_iter().collect(),
            Art::Group(all) => all.iter().flat_map(|(_, a)| a.boxes()).collect(),
            Art::Image(_) | Art::Missing(_) => vec![],
        }
    }
}

/// What happens when there is more text than a shape has room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Full {
    /// What is past the inset does not show.
    Cut,
    /// The shape is as high as it takes.
    Grow,
    /// All of it shows. Write cannot yet set text that runs down, or that goes on in another shape.
    Show,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub blocks: Vec<Block>,
    /// Where in the shape it goes, in parts of the width and height, before the inset.
    pub area: Rect,
    pub inset: Edges<f32>,
    pub valign: VAlign,
    pub full: Full,
    /// Whether lines end at the side of the shape. Otherwise only paragraphs and breaks end them.
    pub wraps: bool,
    /// Colour of text that states none.
    pub ink: Option<Rgb>,
    /// The part its links belong to.
    pub part: Arc<str>,
}

impl TextBox {
    /// How wide its lines are in a shape of a width.
    pub fn width(&self, of: f32) -> f32 {
        (of * self.area.w - self.inset.left - self.inset.right).max(1.0)
    }
}

const EMU: f32 = 12_700.0;

/// A number in a drawing. One that is no number, or larger than anything can be, counts as not told: it would
/// go on from here into every place and size.
fn number(v: &str) -> Option<f32> {
    v.trim().parse::<f32>().ok().filter(|n| n.abs() < 1e12)
}

fn emu(e: &El, attr: &str) -> Option<f32> {
    number(e.attr(attr)?).map(|n| n / EMU)
}

/// Namespaces of alternative content that this module can draw.
const KNOWN: [&str; 6] = ["wps", "wpg", "wp14", "pic14", "a14", "wpc"];

/// Reads `w:drawing`, `w:pict`, `w:object` or alternatives of them.
///
/// `at` is the paragraph and the character that holds it.
pub fn read_drawing(e: &El, snap: &Snapshot, part: &str, at: (NodeId, u32)) -> Option<Drawing> {
    let ctx = Ctx { snap, part, at, boxes: Cell::new(0) };
    match e.name.as_str() {
        "mc:AlternateContent" => {
            // The first choice whose needs are all met, otherwise the fallback (DR-01).
            let choice = e
                .els()
                .filter(|c| c.name == "mc:Choice")
                .find(|c| c.attr("Requires").is_some_and(|r| r.split_whitespace().all(|n| KNOWN.contains(&n))));
            let from = |c: &El| c.els().find_map(|k| read_drawing(k, snap, part, at));
            choice.and_then(from).or_else(|| e.get("mc:Fallback").and_then(from)).or_else(|| {
                // A choice Write does not know can still tell its place and size. The one from above has
                // had its turn: asking it again would double the work with every level.
                let tried = |c: &El| choice.is_some_and(|t| std::ptr::eq(t, c));
                e.els().filter(|c| c.name == "mc:Choice" && !tried(c)).find_map(from)
            })
        }
        "w:drawing" => {
            let holder = e.els().find(|k| matches!(k.name.as_str(), "wp:inline" | "wp:anchor"))?;
            ctx.drawing(holder)
        }
        "w:pict" | "w:object" => ctx.vml(e),
        _ => None,
    }
}

/// Whether a drawing is written the way of strict files: with shapes in the namespace of drawings, and with
/// parts of a whole as `20%` where other files say `20000`.
fn is_strict(e: &El) -> bool {
    matches!(e.name.as_str(), "wp:wsp" | "wp:wgp" | "wp:wpc")
        || e.attrs.iter().any(|(_, v)| part(v).is_some())
        || e.kids.iter().any(|k| match k {
            Node::El(k) => k.name != "w:txbxContent" && is_strict(k),
            Node::Text(t) => part(t).is_some(),
        })
}

/// `20%` as thousandths of a percent.
fn part(v: &str) -> Option<String> {
    let n: f64 = v.trim().strip_suffix('%')?.parse().ok()?;
    Some(format!("{:.0}", n * 1000.0))
}

/// The same drawing, written the way of other files.
fn unstrict(e: &El, data: bool) -> El {
    let mut e = e.clone();
    if let Some(name) = e.name.strip_prefix("wp:").filter(|_| data) {
        let space = match name {
            "wgp" | "grpSp" | "cNvGrpSpPr" | "grpSpPr" => "wpg",
            "wpc" | "bg" | "whole" => "wpc",
            _ => "wps",
        };
        e.name = format!("{space}:{name}");
    }
    for (_, v) in &mut e.attrs {
        if let Some(n) = part(v) {
            *v = n;
        }
    }
    let data = data || e.name == "a:graphicData";
    for k in &mut e.kids {
        match k {
            // Text in a shape can hold drawings, which come here by themselves.
            Node::El(k) if k.name != "w:txbxContent" => *k = unstrict(k, data),
            Node::Text(t) => {
                if let Some(n) = part(t) {
                    *t = n;
                }
            }
            _ => {}
        }
    }
    e
}

struct Ctx<'a> {
    snap: &'a Snapshot,
    part: &'a str,
    at: (NodeId, u32),
    /// How many boxes with text were read.
    boxes: Cell<u32>,
}

impl Ctx<'_> {
    fn drawing(&self, h: &El) -> Option<Drawing> {
        let usual = is_strict(h).then(|| unstrict(h, false));
        let h = usual.as_ref().unwrap_or(h);
        let ext = h.get("wp:extent")?;
        let size = (emu(ext, "cx")?, emu(ext, "cy")?);
        let data = h.path(&["a:graphic", "a:graphicData"])?;
        let art = data.els().find_map(|d| self.art(d, size, None)).unwrap_or(Art::Missing("object"));
        let doc = h.get("wp:docPr");
        let alt = doc.and_then(|d| d.attr("descr").or_else(|| d.attr("title"))).unwrap_or_default().to_string();
        let place = if h.name == "wp:inline" { Place::Inline } else { Place::Anchor(anchor(h)) };
        Some(Drawing { size, place, art, across: None, alt })
    }

    fn art(&self, e: &El, size: (f32, f32), group: Option<&Fill>) -> Option<Art> {
        match e.name.as_str() {
            "pic:pic" => self.picture(e, size),
            "wps:wsp" | "wps:cxnSp" => Some(self.shape(e, size, group)),
            "wpg:wgp" | "wpg:grpSp" => Some(Art::Group(self.group(e, size, group))),
            "wpc:wpc" => {
                Some(Art::Group(e.els().filter_map(|k| self.member(k, (0.0, 0.0), (1.0, 1.0), None)).collect()))
            }
            "c:chart" | "cx:chart" => Some(Art::Missing("chart")),
            "dgm:relIds" => Some(Art::Missing("diagram")),
            "a:ext" | "a:extLst" => None,
            _ => Some(Art::Missing("object")),
        }
    }

    fn image_part(&self, id: &str) -> Option<Arc<str>> {
        self.snap.rel(self.part, id).filter(|r| !r.external).map(|r| r.target.as_str().into())
    }

    fn picture(&self, e: &El, size: (f32, f32)) -> Option<Art> {
        let fill = e.get("pic:blipFill")?;
        fill.get("a:blip")?;
        let Some(image) = self.image(fill) else { return Some(Art::Missing("linked picture")) };
        let props = e.get("pic:spPr");
        let xfrm = props.and_then(|p| p.get("a:xfrm"));
        Some(Art::Image(Image {
            turn: turn(xfrm),
            flip: flips(xfrm),
            line: props.and_then(|p| self.line(p.get("a:ln")?)),
            outline: props.map_or(Outline::Rect, |p| Geometry::read(p, size).outline.flipped(flips(xfrm))),
            ..image
        }))
    }

    /// The picture that `pic:blipFill` or `a:blipFill` names, with what is cut off and how it is coloured.
    fn image(&self, fill: &El) -> Option<Image> {
        let blip = fill.get("a:blip")?;
        let part = blip.attr("r:embed").and_then(|id| self.image_part(id))?;
        let source = fill.get("a:srcRect");
        let cut = |a: &str| source.and_then(|r| thousandths(r, a)).unwrap_or(0.0);
        Some(Image {
            part,
            crop: Edges { top: cut("t"), left: cut("l"), bottom: cut("b"), right: cut("r") },
            turn: 0.0,
            flip: (false, false),
            line: None,
            outline: Outline::Rect,
            tone: self.tone(blip),
            tiles: None,
        })
    }

    fn tone(&self, blip: &El) -> Tone {
        let mut tone = Tone::default();
        for e in blip.els() {
            let part = |a: &str| (thousandths(e, a).unwrap_or(0.0) * 1000.0).round().clamp(-1000.0, 1000.0) as i16;
            match e.local() {
                "lum" => (tone.bright, tone.contrast) = (part("bright"), part("contrast")),
                "grayscl" => tone.colors = Colors::Grey,
                "biLevel" => tone.colors = Colors::Ink(part("thresh").unsigned_abs()),
                "alphaModFix" => tone.faint = e.attr("amt").map_or(0, |_| 1000 - part("amt").unsigned_abs()),
                "duotone" => {
                    let mut two = e.els().filter_map(|c| self.one_color(c)).map(|c| c.0);
                    if let Some((a, z)) = two.next().zip(two.next()) {
                        tone.colors = Colors::Two(a, z);
                    }
                }
                _ => {}
            }
        }
        tone
    }

    /// What the properties of a shape or a group say about its fill: nothing, no fill, or this one.
    fn fill(&self, props: Option<&El>, group: Option<&Fill>) -> Option<Option<Fill>> {
        let plain = |(color, alpha)| Fill::Plain(color, alpha);
        props?.els().find_map(|f| {
            Some(match f.name.as_str() {
                "a:noFill" => None,
                "a:solidFill" => self.color(f).map(plain),
                "a:gradFill" => self.blend(f),
                "a:blipFill" => self.picture_fill(f),
                "a:pattFill" => self.pattern(f).map(plain),
                "a:grpFill" => group.cloned(),
                _ => return None,
            })
        })
    }

    /// GB-08: patterns are not drawn yet. The colour that one sees from afar stands for them.
    fn pattern(&self, f: &El) -> Option<(Rgb, f32)> {
        let (front, back) =
            (f.get("a:fgClr").and_then(|c| self.color(c)), f.get("a:bgClr").and_then(|c| self.color(c)));
        let ((front, a), (back, b)) = (front.or(back)?, back.or(front)?);
        let name = f.attr("prst").unwrap_or("pct50");
        let part = match name.strip_prefix("pct").and_then(number) {
            Some(percent) => percent / 100.0,
            None if name.starts_with("dk") => 0.5,
            None => 0.25,
        };
        let mix = |x: f32, y: f32| x * part + y * (1.0 - part);
        let (x, y) = (front.parts(), back.parts());
        Some((Rgb::of([mix(x[0], y[0]), mix(x[1], y[1]), mix(x[2], y[2])]), mix(a, b)))
    }

    fn blend(&self, f: &El) -> Option<Fill> {
        let stop = |s: &El| {
            let (color, alpha) = self.color(s)?;
            let at = (thousandths(s, "pos")? * 1000.0).round().clamp(0.0, 1000.0) as u16;
            Some(Stop { at, color, alpha: (alpha.clamp(0.0, 1.0) * 255.0).round() as u8 })
        };
        let stops: Vec<Stop> = f.get("a:gsLst")?.els().filter_map(stop).collect();
        let run = match f.get("a:path") {
            Some(p) => {
                let to = p.get("a:fillToRect");
                let side = |a: &str| to.and_then(|t| thousandths(t, a)).unwrap_or(0.0).clamp(0.0, 1.0);
                let middle = |near: f32, far: f32| ((near + 1.0 - far) * 500.0).round() as i16;
                // GB-03: Word draws circles around the middle, whatever the document says about where they begin.
                match p.attr("path") {
                    Some("circle") => Run::Round,
                    _ => Run::Frames(middle(side("l"), side("r")), middle(side("t"), side("b"))),
                }
            }
            None => {
                let angle = f.get("a:lin").and_then(|l| number(l.attr("ang")?)).unwrap_or(0.0);
                Run::Along((angle / 6000.0).round().rem_euclid(3600.0) as i16)
            }
        };
        let one = stops.first().map(|s| Fill::Plain(s.color, f32::from(s.alpha) / 255.0));
        let turns = !matches!(f.attr("rotWithShape"), Some("0" | "false"));
        Blend::new(stops, run, turns).map(|b| Fill::Blend(Arc::new(b))).or(one)
    }

    fn picture_fill(&self, f: &El) -> Option<Fill> {
        let image = self.image(f)?;
        Some(Fill::Picture(match f.get("a:tile") {
            Some(t) => {
                let scale = |a: &str| thousandths(t, a).unwrap_or(1.0).abs().max(0.01);
                Image { tiles: Some((scale("sx"), scale("sy"))), ..image }
            }
            None => {
                let to = f.path(&["a:stretch", "a:fillRect"]);
                let side = |a: &str| to.and_then(|t| thousandths(t, a)).unwrap_or(0.0);
                let (l, t) = (side("l"), side("t"));
                let lies = Rect::new(l, t, 1.0 - l - side("r"), 1.0 - t - side("b"));
                image.seen_from(lies, Rect::new(0.0, 0.0, 1.0, 1.0))
            }
        }))
    }

    fn shape(&self, e: &El, size: (f32, f32), group: Option<&Fill>) -> Art {
        let props = e.get("wps:spPr");
        let style = e.get("wps:style");
        // A number and a colour, for something that the theme describes. 0 and 1000 stand for nothing.
        let styled = |name: &str| {
            let r = style?.get(name)?;
            let number = r.attr("idx").map_or(Some(1), |i| i.parse::<usize>().ok()).filter(|n| n % 1000 > 0)?;
            Some((number, r))
        };
        let get = |name: &str| props.and_then(|p| p.get(name));
        let fill = self.fill(props, group).unwrap_or_else(|| {
            let (number, r) = styled("a:fillRef")?;
            // A picture there belongs to the theme, where its number stands for something else.
            let fill = self.snap.theme.fill(number, r.els().next()?).filter(|f| f.name != "a:blipFill");
            let plain = || self.color(r).map(|(color, alpha)| Fill::Plain(color, alpha));
            fill.map_or_else(plain, |f| self.fill(Some(&El::new("a:fill").child(f)), group).flatten())
        });
        let from_theme = styled("a:lnRef").and_then(|(number, r)| {
            let color = r.els().next()?;
            let plain = || El::new("a:ln").child(El::new("a:solidFill").child(color.clone()));
            Some(self.snap.theme.line(number, color).unwrap_or_else(plain))
        });
        let line = match (get("a:ln"), from_theme) {
            (Some(own), Some(theme)) => Some(line_over(own, theme)),
            (own, theme) => own.cloned().or(theme),
        };
        // FL-19: text keeps clear of the inner half of the line, even when that does not show.
        let clear = line.as_ref().and_then(|l| emu(l, "w")).map_or(0.0, |w| w / 2.0);
        let line = line.filter(|l| l.get("a:noFill").is_none()).and_then(|l| self.line(&l));
        let xfrm = get("a:xfrm");
        let geometry = props.map_or(Geometry::plain(Outline::Rect), |p| Geometry::read(p, size));
        let outline = geometry.outline.flipped(flips(xfrm));
        let body = e.get("wps:bodyPr");
        let text = e.path(&["wps:txbx", "w:txbxContent"]).map(|c| {
            let inset = |a: &str, base: f32| body.and_then(|b| emu(b, a)).unwrap_or(base) + clear;
            let goes_on = e.get("wps:txbx").is_some_and(|t| t.attr("id").is_some());
            let full = if body.is_some_and(|b| b.get("a:spAutoFit").is_some()) {
                Full::Grow
            } else if goes_on || body.and_then(|b| b.attr("vert")).is_some_and(|v| v != "horz") {
                Full::Show
            } else {
                Full::Cut
            };
            self.text_box(
                c,
                geometry.text,
                full,
                Edges {
                    top: inset("tIns", 3.6),
                    left: inset("lIns", 7.2),
                    bottom: inset("bIns", 3.6),
                    right: inset("rIns", 7.2),
                },
                match body.and_then(|b| b.attr("anchor")) {
                    Some("ctr") => VAlign::Center,
                    Some("b") => VAlign::Bottom,
                    _ => VAlign::Top,
                },
                (
                    body.and_then(|b| b.attr("wrap")) != Some("none"),
                    style.and_then(|s| s.get("a:fontRef")).and_then(|r| self.color(r)).map(|(c, _)| c),
                ),
            )
        });
        Art::Shape(Box::new(Shape { outline, fill, line, turn: turn(xfrm), text }))
    }

    fn text_box(
        &self,
        content: &El,
        area: Rect,
        full: Full,
        inset: Edges<f32>,
        valign: VAlign,
        (wraps, ink): (bool, Option<Rgb>),
    ) -> Arc<TextBox> {
        let mut xml = String::new();
        content.els().for_each(|k| k.write(&mut xml));
        // The text in no two boxes may have the same ids, even if it is the same.
        let mut hash = FxHasher::default();
        (self.at, self.boxes.replace(self.boxes.get() + 1), &xml).hash(&mut hash);
        let hash = hash.finish();
        let blocks = write_doc::read_aside(&xml, (hash ^ (hash >> 32)) as u32).unwrap_or_default();
        Arc::new(TextBox { blocks, area, inset, valign, full, wraps, ink, part: self.part.into() })
    }

    /// Members of a group, placed in a box of `size` points.
    fn group(&self, e: &El, size: (f32, f32), outer: Option<&Fill>) -> Vec<(Rect, Art)> {
        let props = e.get("wpg:grpSpPr");
        let fill = self.fill(props, outer).flatten();
        let xfrm = props.and_then(|p| p.get("a:xfrm"));
        let pair =
            |name: &str, a: &str, b: &str| xfrm.and_then(|x| x.get(name)).and_then(|p| Some((emu(p, a)?, emu(p, b)?)));
        let off = pair("a:chOff", "x", "y").unwrap_or((0.0, 0.0));
        let inner = pair("a:chExt", "cx", "cy").unwrap_or(size);
        let scale = |a: f32, b: f32| if b > 0.0 { a / b } else { 1.0 };
        let scale = (scale(size.0, inner.0), scale(size.1, inner.1));
        let all = e.els().filter_map(|k| self.member(k, off, scale, fill.as_ref().map(|f| (f, size)))).collect();
        turned(all, size, turn(xfrm), flips(xfrm))
    }

    /// `fill` is that of the group, with the size of the group.
    fn member(
        &self,
        k: &El,
        off: (f32, f32),
        scale: (f32, f32),
        fill: Option<(&Fill, (f32, f32))>,
    ) -> Option<(Rect, Art)> {
        let props = match k.name.as_str() {
            "pic:pic" => k.get("pic:spPr"),
            "wps:wsp" | "wps:cxnSp" => k.get("wps:spPr"),
            "wpg:grpSp" | "wpg:wgp" => k.get("wpg:grpSpPr"),
            _ => return None,
        };
        let xfrm = props?.get("a:xfrm")?;
        let (o, x) = (xfrm.get("a:off")?, xfrm.get("a:ext")?);
        let rect = Rect::new(
            (emu(o, "x")? - off.0) * scale.0,
            (emu(o, "y")? - off.1) * scale.1,
            emu(x, "cx")? * scale.0,
            emu(x, "cy")? * scale.1,
        );
        // Each member shows its own part of a picture that fills the group.
        let own = fill.map(|(fill, (w, h))| match fill {
            Fill::Picture(i) if i.tiles.is_none() => {
                Fill::Picture(i.clone().seen_from(Rect::new(0.0, 0.0, w, h), rect))
            }
            _ => fill.clone(),
        });
        Some((rect, self.art(k, (rect.w, rect.h), own.as_ref())?))
    }

    fn line(&self, l: &El) -> Option<Line> {
        let (color, alpha) = match self.fill(Some(l), None)?? {
            Fill::Plain(color, alpha) => (color, alpha),
            // One colour stands for the blend.
            Fill::Blend(b) => (b.stops[0].color, f32::from(b.stops[0].alpha) / 255.0),
            Fill::Picture(..) => return None,
        };
        let tips = (tip(l, "a:headEnd"), tip(l, "a:tailEnd"));
        Some(Line { tips, alpha, ..Line::new(emu(l, "w").unwrap_or(0.75), color, dash(l)) })
    }

    /// The colour held by an element such as `a:solidFill`, with its opacity.
    fn color(&self, holder: &El) -> Option<(Rgb, f32)> {
        holder.els().find_map(|e| self.one_color(e))
    }

    /// The colour that an element such as `a:srgbClr` is, with its opacity.
    fn one_color(&self, e: &El) -> Option<(Rgb, f32)> {
        let base = match e.name.as_str() {
            "a:srgbClr" => Rgb::hex(e.attr("val")?)?,
            "a:sysClr" => Rgb::hex(e.attr("lastClr")?)?,
            "a:schemeClr" => self.snap.theme.drawn(e.attr("val")?)?,
            "a:prstClr" => named_color(e.attr("val")?),
            "a:hslClr" => {
                let hue = number(e.attr("hue")?)? / 60_000.0 / 60.0;
                let hsl = [hue, thousandths(e, "sat")?, thousandths(e, "lum")?];
                Rgb::of(in_hsl([0.0; 3], |_| hsl))
            }
            "a:scrgbClr" => {
                let [r, g, b] = ["r", "g", "b"].map(|part| thousandths(e, part).unwrap_or(0.0));
                Rgb::of([r, g, b].map(from_light))
            }
            _ => return None,
        };
        let (mut rgb, mut alpha) = (base.parts(), 1.0);
        for m in e.els() {
            let v = m.attr("val").and_then(|v| number(v.trim_end_matches('%'))).unwrap_or(0.0) / 100_000.0;
            rgb = match m.local() {
                "lumMod" => in_hsl(rgb, |[h, s, l]| [h, s, l * v]),
                "lumOff" => in_hsl(rgb, |[h, s, l]| [h, s, l + v]),
                "satMod" => in_hsl(rgb, |[h, s, l]| [h, s * v, l]),
                "satOff" => in_hsl(rgb, |[h, s, l]| [h, (s + v).max(0.0), l]),
                "hueMod" => in_hsl(rgb, |[h, s, l]| [h * v, s, l]),
                // Written in 60,000ths of a degree, where a step of the hue is 60 degrees.
                "hueOff" => in_hsl(rgb, |[h, s, l]| [h + v / 36.0, s, l]),
                // GB-02: by how much light there is, not by the numbers that stand for it.
                "shade" => rgb.map(|c| from_light(light(c) * v)),
                "tint" => rgb.map(|c| from_light(1.0 - (1.0 - light(c)) * v)),
                "alpha" => {
                    alpha = v;
                    rgb
                }
                "alphaMod" => {
                    alpha *= v;
                    rgb
                }
                "alphaOff" => {
                    alpha += v;
                    rgb
                }
                _ => rgb,
            }
        }
        Some((Rgb::of(rgb), alpha.clamp(0.0, 1.0)))
    }
}

/// What is in a group, once that is mirrored and then turned around its middle.
fn turned(all: Vec<(Rect, Art)>, size: (f32, f32), degrees: f32, flip: (bool, bool)) -> Vec<(Rect, Art)> {
    if degrees == 0.0 && flip == (false, false) {
        return all;
    }
    let whole = Rect::new(0.0, 0.0, size.0, size.1);
    let mut out = Vec::new();
    for (mut r, mut art) in all {
        if let Art::Group(inner) = art {
            let inner = inner.into_iter().map(|(place, a)| (place.moved(r.x, r.y), a)).collect();
            out.extend(turned(inner, size, degrees, flip));
            continue;
        }
        if flip.0 {
            r.x = size.0 - r.right();
        }
        if flip.1 {
            r.y = size.1 - r.bottom();
        }
        let (x, y) = r.middle();
        let (to_x, to_y) = whole.turned(degrees, x, y);
        r = r.moved(to_x - x, to_y - y);
        // What is turned to the right is turned to the left in a mirror.
        let own = |turn: f32| if flip.0 != flip.1 { degrees - turn } else { degrees + turn };
        match &mut art {
            Art::Image(i) => {
                i.turn = own(i.turn);
                i.flip = (i.flip.0 != flip.0, i.flip.1 != flip.1);
                i.outline = i.outline.clone().flipped(flip);
            }
            Art::Shape(s) => {
                s.turn = own(s.turn);
                s.outline = s.outline.clone().flipped(flip);
            }
            Art::Group(_) | Art::Missing(_) => {}
        }
        out.push((r, art));
    }
    out
}

fn turn(xfrm: Option<&El>) -> f32 {
    xfrm.and_then(|x| number(x.attr("rot")?)).unwrap_or(0.0) / 60_000.0
}

fn flips(xfrm: Option<&El>) -> (bool, bool) {
    (flag(xfrm, "flipH"), flag(xfrm, "flipV"))
}

/// An attribute in thousandths of a percent, as a part of the whole.
fn thousandths(e: &El, name: &str) -> Option<f32> {
    number(e.attr(name)?).map(|v| v / 100_000.0)
}

fn dash(l: &El) -> LineStyle {
    if l.get("a:custDash").is_some() {
        return LineStyle::Dashed;
    }
    match l.get("a:prstDash").and_then(|d| d.attr("val")) {
        Some("dot" | "sysDot") => LineStyle::Dotted,
        Some("dash" | "sysDash" | "lgDash") => LineStyle::Dashed,
        Some("dashDot" | "lgDashDot" | "sysDashDot" | "lgDashDotDot" | "sysDashDotDot") => LineStyle::DotDash,
        _ => LineStyle::Single,
    }
}

fn tip(l: &El, name: &str) -> Option<Tip> {
    let e = l.get(name)?;
    let kind = match e.attr("type")? {
        "triangle" => TipKind::Triangle,
        "stealth" => TipKind::Stealth,
        "arrow" => TipKind::Open,
        "diamond" => TipKind::Diamond,
        "oval" => TipKind::Oval,
        _ => return None,
    };
    let size = |a: &str| match e.attr(a) {
        Some("sm") => 2.0,
        Some("lg") => 5.0,
        _ => 3.0,
    };
    Some(Tip { kind, width: size("w"), length: size("len") })
}

fn flag(e: Option<&El>, name: &str) -> bool {
    e.and_then(|e| e.attr(name)).is_some_and(|v| matches!(v, "1" | "true"))
}

/// How much light a part of a colour stands for, both from 0 to 1.
fn light(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn from_light(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// The line of a shape, with what it does not say about it taken from the theme.
fn line_over(own: &El, theme: El) -> El {
    let kind = |e: &El| match e.local() {
        "solidFill" | "gradFill" | "pattFill" | "noFill" => 0,
        "prstDash" | "custDash" => 1,
        "round" | "bevel" | "miter" => 2,
        "headEnd" => 3,
        "tailEnd" => 4,
        _ => 5,
    };
    let mut all = own.clone();
    for (name, value) in &theme.attrs {
        if own.attr(name).is_none() {
            all.set(name, value);
        }
    }
    all.kids
        .extend(theme.kids.into_iter().filter(|k| matches!(k, Node::El(t) if own.els().all(|e| kind(e) != kind(t)))));
    all
}

/// Colours by name, as in web pages. After them come those of the parts of windows, as Windows has them.
const COLORS: &str = "aliceblue f0f8ff antiquewhite faebd7 aqua 00ffff aquamarine 7fffd4 azure f0ffff beige f5f5dc bisque ffe4c4 \
black 000000 blanchedalmond ffebcd blue 0000ff blueviolet 8a2be2 brown a52a2a burlywood deb887 \
cadetblue 5f9ea0 chartreuse 7fff00 chocolate d2691e coral ff7f50 cornflowerblue 6495ed cornsilk fff8dc \
crimson dc143c cyan 00ffff darkblue 00008b darkcyan 008b8b darkgoldenrod b8860b darkgray a9a9a9 \
darkgreen 006400 darkkhaki bdb76b darkmagenta 8b008b darkolivegreen 556b2f darkorange ff8c00 \
darkorchid 9932cc darkred 8b0000 darksalmon e9967a darkseagreen 8fbc8f darkslateblue 483d8b \
darkslategray 2f4f4f darkturquoise 00ced1 darkviolet 9400d3 deeppink ff1493 deepskyblue 00bfff \
dimgray 696969 dodgerblue 1e90ff firebrick b22222 floralwhite fffaf0 forestgreen 228b22 fuchsia ff00ff \
gainsboro dcdcdc ghostwhite f8f8ff gold ffd700 goldenrod daa520 gray 808080 green 008000 greenyellow adff2f \
honeydew f0fff0 hotpink ff69b4 indianred cd5c5c indigo 4b0082 ivory fffff0 khaki f0e68c lavender e6e6fa \
lavenderblush fff0f5 lawngreen 7cfc00 lemonchiffon fffacd lightblue add8e6 lightcoral f08080 \
lightcyan e0ffff lightgoldenrodyellow fafad2 lightgray d3d3d3 lightgreen 90ee90 lightpink ffb6c1 \
lightsalmon ffa07a lightseagreen 20b2aa lightskyblue 87cefa lightslategray 778899 lightsteelblue b0c4de \
lightyellow ffffe0 lime 00ff00 limegreen 32cd32 linen faf0e6 magenta ff00ff maroon 800000 \
mediumaquamarine 66cdaa mediumblue 0000cd mediumorchid ba55d3 mediumpurple 9370db mediumseagreen 3cb371 \
mediumslateblue 7b68ee mediumspringgreen 00fa9a mediumturquoise 48d1cc mediumvioletred c71585 \
midnightblue 191970 mintcream f5fffa mistyrose ffe4e1 moccasin ffe4b5 navajowhite ffdead navy 000080 \
oldlace fdf5e6 olive 808000 olivedrab 6b8e23 orange ffa500 orangered ff4500 orchid da70d6 \
palegoldenrod eee8aa palegreen 98fb98 paleturquoise afeeee palevioletred db7093 papayawhip ffefd5 \
peachpuff ffdab9 peru cd853f pink ffc0cb plum dda0dd powderblue b0e0e6 purple 800080 red ff0000 \
rosybrown bc8f8f royalblue 4169e1 saddlebrown 8b4513 salmon fa8072 sandybrown f4a460 seagreen 2e8b57 \
seashell fff5ee sienna a0522d silver c0c0c0 skyblue 87ceeb slateblue 6a5acd slategray 708090 snow fffafa \
springgreen 00ff7f steelblue 4682b4 tan d2b48c teal 008080 thistle d8bfd8 tomato ff6347 turquoise 40e0d0 \
violet ee82ee wheat f5deb3 white ffffff whitesmoke f5f5f5 yellow ffff00 yellowgreen 9acd32 \
window ffffff buttonface f0f0f0 menu f0f0f0 scrollbar c8c8c8 threedface f0f0f0 buttonhighlight ffffff \
buttonshadow a0a0a0 graytext 6d6d6d highlight 0078d7 highlighttext ffffff infobackground ffffe1";

fn named_color(name: &str) -> Rgb {
    let name = name.to_ascii_lowercase().replace("grey", "gray");
    // Drawings have short words for some.
    let long = [("dk", "dark"), ("lt", "light"), ("med", "medium")].into_iter();
    let long = long.filter_map(|(short, long)| Some(format!("{long}{}", name.strip_prefix(short)?)));
    let known = |name: &str| {
        let mut words = COLORS.split_whitespace();
        while let Some((n, hex)) = words.next().zip(words.next()) {
            if n == name {
                return Rgb::hex(hex);
            }
        }
        None
    };
    known(&name).or_else(|| long.filter_map(|n| known(&n)).next()).unwrap_or(Rgb(0, 0, 0))
}

fn anchor(h: &El) -> Anchor {
    let along = |name: &str, vertical: bool| {
        // Positions given as a part come as an alternative inside the same place.
        let e = h.get(name).or_else(|| h.els().filter(|k| k.name == "mc:AlternateContent").find_map(|k| k.find(name)));
        let from = match e.and_then(|e| e.attr("relativeFrom")) {
            Some("page") => From::Page,
            Some("margin") => From::Margin,
            Some("column") => From::Column,
            Some("paragraph") => From::Paragraph,
            Some("line") => From::Line,
            Some("character") => From::Character,
            Some("leftMargin" | "topMargin" | "insideMargin") => From::StartMargin,
            Some("rightMargin" | "bottomMargin" | "outsideMargin") => From::EndMargin,
            _ if vertical => From::Paragraph,
            _ => From::Column,
        };
        let part = e.and_then(|e| e.els().find(|k| k.name.starts_with("wp14:pctPos")));
        let how = if let Some(p) = part.and_then(|p| number(&p.text())) {
            How::Part(p / 100_000.0)
        } else if let Some(a) = e.and_then(|e| e.get("wp:align")) {
            match a.text().trim() {
                "center" => How::Center,
                "right" | "bottom" | "outside" => How::End,
                _ => How::Start,
            }
        } else {
            let n = e.and_then(|e| e.get("wp:posOffset")).and_then(|o| number(&o.text()));
            How::Offset(n.unwrap_or(0.0) / EMU)
        };
        Along { from, how }
    };
    let wrap = h.els().find(|k| k.name.starts_with("wp:wrap"));
    let side = match wrap.and_then(|w| w.attr("wrapText")) {
        Some("left") => Side::Left,
        Some("right") => Side::Right,
        Some("largest") => Side::Largest,
        _ => Side::Both,
    };
    let size = |name: &str, pct: &str| {
        let e = h.get(name)?;
        let from = match e.attr("relativeFrom") {
            Some("page") => From::Page,
            _ => From::Margin,
        };
        let v = number(&e.get(pct)?.text())?;
        (v > 0.0).then_some((from, v / 100_000.0))
    };
    let d = |a: &str| emu(h, a).unwrap_or(0.0);
    let fx = |a: &str| h.get("wp:effectExtent").and_then(|e| emu(e, a)).unwrap_or(0.0);
    Anchor {
        x: along("wp:positionH", false),
        y: along("wp:positionV", true),
        wrap: match wrap.map(|w| w.name.as_str()) {
            Some("wp:wrapSquare" | "wp:wrapTight" | "wp:wrapThrough") => Wrap::Square(side),
            Some("wp:wrapTopAndBottom") => Wrap::TopBottom,
            _ => Wrap::None,
        },
        // FL-04
        gap: Edges {
            top: d("distT") + fx("t"),
            left: d("distL") + fx("l"),
            bottom: d("distB") + fx("b"),
            right: d("distR") + fx("r"),
        },
        behind: flag(Some(h), "behindDoc"),
        order: h.attr("relativeHeight").and_then(|r| r.parse().ok()).unwrap_or(0),
        relative: (size("wp14:sizeRelH", "wp14:pctWidth"), size("wp14:sizeRelV", "wp14:pctHeight")),
    }
}
