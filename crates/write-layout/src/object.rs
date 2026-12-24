//! Reads images and shapes: how large they are, where they go and what to draw.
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
    theme::with_lightness,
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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub width: f32,
    pub color: Rgb,
    pub style: LineStyle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub outline: Outline,
    pub fill: Option<(Rgb, f32)>,
    pub line: Option<Line>,
    pub turn: f32,
    pub text: Option<Arc<TextBox>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    Rect,
    /// Corner radius as a part of the shorter side.
    Round(f32),
    Ellipse,
    /// Corners as parts of the width and height. The flag tells whether it is closed.
    Path(Vec<(f32, f32)>, bool),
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

#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub blocks: Vec<Block>,
    pub inset: Edges<f32>,
    pub valign: VAlign,
    /// Colour of text that states none.
    pub ink: Option<Rgb>,
    /// The part its links belong to.
    pub part: Arc<str>,
}

const EMU: f32 = 12_700.0;

fn emu(e: &El, attr: &str) -> Option<f32> {
    e.attr(attr)?.trim().parse::<f32>().ok().map(|n| n / EMU)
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
        let art = data.els().find_map(|d| self.art(d, size)).unwrap_or(Art::Missing("object"));
        let doc = h.get("wp:docPr");
        let alt = doc.and_then(|d| d.attr("descr").or_else(|| d.attr("title"))).unwrap_or_default().to_string();
        let place = if h.name == "wp:inline" { Place::Inline } else { Place::Anchor(anchor(h)) };
        Some(Drawing { size, place, art, alt })
    }

    fn art(&self, e: &El, size: (f32, f32)) -> Option<Art> {
        match e.name.as_str() {
            "pic:pic" => self.picture(e),
            "wps:wsp" => Some(self.shape(e)),
            "wps:cxnSp" => Some(self.shape(e)),
            "wpg:wgp" | "wpg:grpSp" => Some(Art::Group(self.group(e, size))),
            "wpc:wpc" => {
                Some(Art::Group(e.els().filter_map(|k| self.member(k, (0.0, 0.0), (1.0, 1.0), (0.0, 0.0))).collect()))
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

    fn picture(&self, e: &El) -> Option<Art> {
        let fill = e.get("pic:blipFill")?;
        let blip = fill.get("a:blip")?;
        let Some(part) = blip.attr("r:embed").and_then(|id| self.image_part(id)) else {
            return Some(Art::Missing("linked picture"));
        };
        let props = e.get("pic:spPr");
        let xfrm = props.and_then(|p| p.get("a:xfrm"));
        let cut =
            |a: &str| fill.get("a:srcRect").and_then(|r| r.attr(a)?.parse::<f32>().ok()).unwrap_or(0.0) / 100_000.0;
        Some(Art::Image(Image {
            part,
            crop: Edges { top: cut("t"), left: cut("l"), bottom: cut("b"), right: cut("r") },
            turn: turn(xfrm),
            flip: (flag(xfrm, "flipH"), flag(xfrm, "flipV")),
            line: props.and_then(|p| self.line(p.get("a:ln")?)),
        }))
    }

    fn shape(&self, e: &El) -> Art {
        let props = e.get("wps:spPr");
        let style = e.get("wps:style");
        let styled = |name: &str| {
            style.and_then(|s| s.get(name)).filter(|r| r.attr("idx").is_none_or(|i| i != "0" && i != "none"))
        };
        let get = |name: &str| props.and_then(|p| p.get(name));
        let fill = if get("a:noFill").is_some() {
            None
        } else if let Some(f) = get("a:solidFill") {
            self.color(f)
        } else if let Some(g) = get("a:gradFill") {
            // One colour stands for the blend.
            g.path(&["a:gsLst", "a:gs"]).and_then(|s| self.color(s))
        } else if get("a:blipFill").is_some() || get("a:pattFill").is_some() {
            get("a:pattFill").and_then(|p| self.color(p.get("a:bgClr")?))
        } else {
            styled("a:fillRef").and_then(|r| self.color(r))
        };
        let line = match get("a:ln") {
            Some(l) if l.get("a:noFill").is_some() => None,
            Some(l) => self.line(l).or_else(|| {
                let (color, _) = styled("a:lnRef").and_then(|r| self.color(r))?;
                Some(Line { width: emu(l, "w").unwrap_or(0.75), color, style: LineStyle::Single })
            }),
            None => styled("a:lnRef").and_then(|r| self.color(r)).map(|(color, _)| Line {
                width: 1.0,
                color,
                style: LineStyle::Single,
            }),
        };
        let xfrm = get("a:xfrm");
        let mut outline = props.map_or(Outline::Rect, outline);
        if let Outline::Path(p, _) = &mut outline {
            for (x, y) in p {
                if flag(xfrm, "flipH") {
                    *x = 1.0 - *x;
                }
                if flag(xfrm, "flipV") {
                    *y = 1.0 - *y;
                }
            }
        }
        let body = e.get("wps:bodyPr");
        let text = e.path(&["wps:txbx", "w:txbxContent"]).map(|c| {
            let inset = |a: &str, base: f32| body.and_then(|b| emu(b, a)).unwrap_or(base);
            self.text_box(
                c,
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
                style.and_then(|s| s.get("a:fontRef")).and_then(|r| self.color(r)).map(|(c, _)| c),
            )
        });
        Art::Shape(Box::new(Shape { outline, fill, line, turn: turn(xfrm), text }))
    }

    fn text_box(&self, content: &El, inset: Edges<f32>, valign: VAlign, ink: Option<Rgb>) -> Arc<TextBox> {
        let mut xml = String::new();
        content.els().for_each(|k| k.write(&mut xml));
        // The text in no two boxes may have the same ids, even if it is the same.
        let mut hash = FxHasher::default();
        (self.at, self.boxes.replace(self.boxes.get() + 1), &xml).hash(&mut hash);
        let hash = hash.finish();
        let blocks = write_doc::read_aside(&xml, (hash ^ (hash >> 32)) as u32).unwrap_or_default();
        Arc::new(TextBox { blocks, inset, valign, ink, part: self.part.into() })
    }

    /// Members of a group, placed in a box of `size` points.
    fn group(&self, e: &El, size: (f32, f32)) -> Vec<(Rect, Art)> {
        let xfrm = e.path(&["wpg:grpSpPr", "a:xfrm"]);
        let pair =
            |name: &str, a: &str, b: &str| xfrm.and_then(|x| x.get(name)).and_then(|p| Some((emu(p, a)?, emu(p, b)?)));
        let off = pair("a:chOff", "x", "y").unwrap_or((0.0, 0.0));
        let inner = pair("a:chExt", "cx", "cy").unwrap_or(size);
        let scale = |a: f32, b: f32| if b > 0.0 { a / b } else { 1.0 };
        let scale = (scale(size.0, inner.0), scale(size.1, inner.1));
        e.els().filter_map(|k| self.member(k, off, scale, (0.0, 0.0))).collect()
    }

    fn member(&self, k: &El, off: (f32, f32), scale: (f32, f32), at: (f32, f32)) -> Option<(Rect, Art)> {
        let props = match k.name.as_str() {
            "pic:pic" => k.get("pic:spPr"),
            "wps:wsp" | "wps:cxnSp" => k.get("wps:spPr"),
            "wpg:grpSp" | "wpg:wgp" => k.get("wpg:grpSpPr"),
            _ => return None,
        };
        let xfrm = props?.get("a:xfrm")?;
        let (o, x) = (xfrm.get("a:off")?, xfrm.get("a:ext")?);
        let rect = Rect::new(
            at.0 + (emu(o, "x")? - off.0) * scale.0,
            at.1 + (emu(o, "y")? - off.1) * scale.1,
            emu(x, "cx")? * scale.0,
            emu(x, "cy")? * scale.1,
        );
        Some((rect, self.art(k, (rect.w, rect.h))?))
    }

    fn line(&self, l: &El) -> Option<Line> {
        let (color, _) = self.color(l.get("a:solidFill")?)?;
        let style = match l.get("a:prstDash").and_then(|d| d.attr("val")) {
            Some("dot" | "sysDot") => LineStyle::Dotted,
            Some("dash" | "sysDash" | "lgDash") => LineStyle::Dashed,
            Some("dashDot" | "lgDashDot" | "sysDashDot") => LineStyle::DotDash,
            _ => LineStyle::Single,
        };
        Some(Line { width: emu(l, "w").unwrap_or(0.75), color, style })
    }

    /// The colour held by an element such as `a:solidFill`, with its opacity.
    fn color(&self, holder: &El) -> Option<(Rgb, f32)> {
        let e = holder.els().find(|k| k.name.ends_with("Clr"))?;
        let base = match e.name.as_str() {
            "a:srgbClr" => Rgb::hex(e.attr("val")?)?,
            "a:sysClr" => Rgb::hex(e.attr("lastClr")?)?,
            "a:schemeClr" => self.snap.theme.color(e.attr("val")?, None, None)?,
            "a:prstClr" => named_color(e.attr("val")?),
            _ => return None,
        };
        let (mut rgb, mut alpha) = (base, 1.0);
        for m in e.els() {
            let v = m.attr("val").and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).unwrap_or(0.0) / 100_000.0;
            match m.local() {
                "lumMod" => rgb = with_lightness(rgb, |l| l * v),
                "lumOff" => rgb = with_lightness(rgb, |l| l + v),
                "shade" => rgb = Rgb(dim(rgb.0, v), dim(rgb.1, v), dim(rgb.2, v)),
                "tint" => rgb = Rgb(255 - dim(255 - rgb.0, v), 255 - dim(255 - rgb.1, v), 255 - dim(255 - rgb.2, v)),
                "alpha" => alpha = v,
                _ => {}
            }
        }
        Some((rgb, alpha))
    }

    /// Drawings in the older format, still used for embedded objects and watermarks.
    fn vml(&self, e: &El) -> Option<Drawing> {
        let shape = e.els().find(|k| {
            matches!(k.name.as_str(), "v:shape" | "v:rect" | "v:roundrect" | "v:oval" | "v:line" | "v:group")
        })?;
        let style: Vec<(String, String)> = shape
            .attr("style")
            .unwrap_or_default()
            .split(';')
            .filter_map(|p| p.split_once(':'))
            .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
            .collect();
        let get = |k: &str| style.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let size = (get("width").and_then(css).unwrap_or(0.0), get("height").and_then(css).unwrap_or(0.0));
        let off = |v: Option<&str>| matches!(v, Some("f" | "false"));
        let art = if let Some(image) = shape.find("v:imagedata") {
            let cut = |a: &str| {
                image
                    .attr(a)
                    .and_then(|v| match v.strip_suffix('f') {
                        Some(f) => f.parse::<f32>().ok().map(|f| f / 65_536.0),
                        None => v.parse::<f32>().ok(),
                    })
                    .unwrap_or(0.0)
            };
            let part = image.attr("r:id").or_else(|| image.attr("r:pict")).and_then(|id| self.image_part(id))?;
            Art::Image(Image {
                part,
                crop: Edges {
                    top: cut("croptop"),
                    left: cut("cropleft"),
                    bottom: cut("cropbottom"),
                    right: cut("cropright"),
                },
                turn: 0.0,
                flip: (false, false),
                line: None,
            })
        } else if shape.name == "v:group" || shape.find("v:textpath").is_some() {
            Art::Missing("drawing")
        } else {
            let color = |a: &str, base: Option<Rgb>| {
                shape.attr(a).map_or(base, |c| {
                    let c = c.split_whitespace().next().unwrap_or_default();
                    if c.starts_with('#') { Rgb::hex(c).or_else(|| short_hex(c)) } else { Some(named_color(c)) }
                })
            };
            let text = shape
                .find("w:txbxContent")
                .map(|c| self.text_box(c, Edges { top: 3.6, left: 7.2, bottom: 3.6, right: 7.2 }, VAlign::Top, None));
            Art::Shape(Box::new(Shape {
                outline: match shape.name.as_str() {
                    "v:oval" => Outline::Ellipse,
                    "v:roundrect" => Outline::Round(0.17),
                    _ => Outline::Rect,
                },
                fill: color("fillcolor", Some(Rgb(255, 255, 255)))
                    .filter(|_| !off(shape.attr("filled")))
                    .map(|c| (c, 1.0)),
                line: color("strokecolor", Some(Rgb(0, 0, 0))).filter(|_| !off(shape.attr("stroked"))).map(|color| {
                    Line {
                        width: shape.attr("strokeweight").and_then(css).unwrap_or(0.75),
                        color,
                        style: LineStyle::Single,
                    }
                }),
                turn: 0.0,
                text,
            }))
        };
        let place = if get("position") == Some("absolute") {
            let from = |k: &str| match get(k) {
                Some("page") => From::Page,
                Some("margin") => From::Margin,
                Some("char") => From::Character,
                Some("line") => From::Line,
                _ if k.contains("horizontal") => From::Column,
                _ => From::Paragraph,
            };
            let how = |align: &str, offset: &str| match get(align) {
                Some("center") => How::Center,
                Some("left" | "top" | "inside") => How::Start,
                Some("right" | "bottom" | "outside") => How::End,
                _ => How::Offset(get(offset).and_then(css).unwrap_or(0.0)),
            };
            let order = get("z-index").and_then(|z| z.parse::<i64>().ok()).unwrap_or(0);
            let wrap = e.find("w10:wrap").and_then(|w| w.attr("type"));
            Place::Anchor(Anchor {
                x: Along {
                    from: from("mso-position-horizontal-relative"),
                    how: how("mso-position-horizontal", "margin-left"),
                },
                y: Along {
                    from: from("mso-position-vertical-relative"),
                    how: how("mso-position-vertical", "margin-top"),
                },
                wrap: match wrap {
                    Some("square" | "tight" | "through") => Wrap::Square(Side::Both),
                    Some("topAndBottom") => Wrap::TopBottom,
                    _ => Wrap::None,
                },
                gap: Edges { top: 0.0, left: 9.0, bottom: 0.0, right: 9.0 },
                behind: order < 0,
                order,
                relative: (None, None),
            })
        } else {
            Place::Inline
        };
        Some(Drawing { size, place, art, alt: shape.attr("alt").unwrap_or_default().to_string() })
    }
}

fn turn(xfrm: Option<&El>) -> f32 {
    xfrm.and_then(|x| x.attr("rot")?.parse::<f32>().ok()).unwrap_or(0.0) / 60_000.0
}

fn flag(e: Option<&El>, name: &str) -> bool {
    e.and_then(|e| e.attr(name)).is_some_and(|v| matches!(v, "1" | "true"))
}

fn dim(c: u8, by: f32) -> u8 {
    (f32::from(c) * by).round().clamp(0.0, 255.0) as u8
}

fn short_hex(c: &str) -> Option<Rgb> {
    let d: Vec<u8> = c.trim_start_matches('#').chars().filter_map(|c| c.to_digit(16)).map(|d| d as u8 * 17).collect();
    (d.len() == 3).then(|| Rgb(d[0], d[1], d[2]))
}

fn named_color(name: &str) -> Rgb {
    match name.to_ascii_lowercase().as_str() {
        "white" | "window" => Rgb(255, 255, 255),
        "red" => Rgb(255, 0, 0),
        "green" => Rgb(0, 128, 0),
        "lime" => Rgb(0, 255, 0),
        "blue" => Rgb(0, 0, 255),
        "yellow" => Rgb(255, 255, 0),
        "gray" | "grey" => Rgb(128, 128, 128),
        "silver" => Rgb(192, 192, 192),
        "maroon" => Rgb(128, 0, 0),
        "navy" => Rgb(0, 0, 128),
        "teal" => Rgb(0, 128, 128),
        "purple" => Rgb(128, 0, 128),
        "olive" => Rgb(128, 128, 0),
        "aqua" | "cyan" => Rgb(0, 255, 255),
        "fuchsia" | "magenta" => Rgb(255, 0, 255),
        "orange" => Rgb(255, 165, 0),
        _ => Rgb(0, 0, 0),
    }
}

/// A length as written in style attributes. A bare number counts pixels... except that Word
/// writes points without a unit only for zero.
fn css(v: &str) -> Option<f32> {
    let v = v.trim();
    let split = v.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(v.len());
    let n: f32 = v[..split].trim().parse().ok()?;
    Some(match &v[split..] {
        "in" => n * 72.0,
        "cm" => n * 72.0 / 2.54,
        "mm" => n * 72.0 / 25.4,
        "px" => n * 0.75,
        "pc" => n * 12.0,
        "emu" => n / EMU,
        "%" => return None,
        _ => n,
    })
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
        let how = if let Some(p) = part.and_then(|p| p.text().trim().parse::<f32>().ok()) {
            How::Part(p / 100_000.0)
        } else if let Some(a) = e.and_then(|e| e.get("wp:align")) {
            match a.text().trim() {
                "center" => How::Center,
                "right" | "bottom" | "outside" => How::End,
                _ => How::Start,
            }
        } else {
            let n = e.and_then(|e| e.get("wp:posOffset")).and_then(|o| o.text().trim().parse::<f32>().ok());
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
        let v = e.get(pct)?.text().trim().parse::<f32>().ok()?;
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

fn outline(props: &El) -> Outline {
    if let Some(path) = props.path(&["a:custGeom", "a:pathLst", "a:path"]) {
        return custom(path).unwrap_or(Outline::Rect);
    }
    let Some(g) = props.get("a:prstGeom") else { return Outline::Rect };
    let adjust = g
        .path(&["a:avLst", "a:gd"])
        .and_then(|d| d.attr("fmla")?.strip_prefix("val ")?.trim().parse::<f32>().ok())
        .map(|v| v / 100_000.0);
    let p = |v: &[(f32, f32)]| Outline::Path(v.to_vec(), true);
    match g.attr("prst").unwrap_or("rect") {
        "roundRect" | "round2SameRect" | "flowChartAlternateProcess" => Outline::Round(adjust.unwrap_or(0.166_67)),
        "ellipse" | "flowChartConnector" => Outline::Ellipse,
        "flowChartTerminator" => Outline::Round(0.5),
        "line" | "straightConnector1" => Outline::Path(vec![(0.0, 0.0), (1.0, 1.0)], false),
        "bentConnector3" => Outline::Path(vec![(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)], false),
        "triangle" | "flowChartExtract" => p(&[(adjust.unwrap_or(0.5), 0.0), (1.0, 1.0), (0.0, 1.0)]),
        "rtTriangle" => p(&[(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        "diamond" | "flowChartDecision" => p(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)]),
        "parallelogram" | "flowChartInputOutput" => p(&[(0.25, 0.0), (1.0, 0.0), (0.75, 1.0), (0.0, 1.0)]),
        "trapezoid" => p(&[(0.25, 0.0), (0.75, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        "homePlate" => p(&[(0.0, 0.0), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.0, 1.0)]),
        "chevron" => p(&[(0.0, 0.0), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.0, 1.0), (0.25, 0.5)]),
        "hexagon" => p(&[(0.25, 0.0), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.25, 1.0), (0.0, 0.5)]),
        "pentagon" => p(&[(0.5, 0.0), (1.0, 0.38), (0.81, 1.0), (0.19, 1.0), (0.0, 0.38)]),
        "rightArrow" => p(&[(0.0, 0.25), (0.6, 0.25), (0.6, 0.0), (1.0, 0.5), (0.6, 1.0), (0.6, 0.75), (0.0, 0.75)]),
        "leftArrow" => p(&[(1.0, 0.25), (0.4, 0.25), (0.4, 0.0), (0.0, 0.5), (0.4, 1.0), (0.4, 0.75), (1.0, 0.75)]),
        "downArrow" => p(&[(0.25, 0.0), (0.25, 0.6), (0.0, 0.6), (0.5, 1.0), (1.0, 0.6), (0.75, 0.6), (0.75, 0.0)]),
        "upArrow" => p(&[(0.25, 1.0), (0.25, 0.4), (0.0, 0.4), (0.5, 0.0), (1.0, 0.4), (0.75, 0.4), (0.75, 1.0)]),
        "star5" => {
            let point = |i: usize| {
                let r = if i.is_multiple_of(2) { 0.5 } else { 0.19 };
                let a = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
                (0.5 + r * a.cos(), 0.5 + r * a.sin())
            };
            p(&(0..10).map(point).collect::<Vec<_>>())
        }
        _ => Outline::Rect,
    }
}

/// A free shape. Curves are drawn as short straight steps.
fn custom(path: &El) -> Option<Outline> {
    let n = |e: &El, a: &str| e.attr(a)?.parse::<f32>().ok();
    let (w, h) = (n(path, "w").filter(|w| *w > 0.0)?, n(path, "h").filter(|h| *h > 0.0)?);
    let point = |e: &El| Some((n(e, "x")? / w, n(e, "y")? / h));
    let (mut out, mut closed) = (Vec::new(), false);
    for step in path.els() {
        let pts: Vec<(f32, f32)> = step.els().filter_map(point).collect();
        match (step.name.as_str(), pts.as_slice()) {
            ("a:moveTo", [p]) if out.is_empty() => out.push(*p),
            // Only the first of several outlines is drawn.
            ("a:moveTo", _) => break,
            ("a:lnTo", [p]) => out.push(*p),
            ("a:cubicBezTo", [a, b, c]) => {
                let s = *out.last()?;
                for i in 1..=8 {
                    let t = i as f32 / 8.0;
                    let u = 1.0 - t;
                    let at = |s: f32, a: f32, b: f32, c: f32| {
                        u * u * u * s + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * c
                    };
                    out.push((at(s.0, a.0, b.0, c.0), at(s.1, a.1, b.1, c.1)));
                }
            }
            ("a:close", _) => closed = true,
            _ => {}
        }
    }
    (out.len() > 1).then_some(Outline::Path(out, closed))
}
