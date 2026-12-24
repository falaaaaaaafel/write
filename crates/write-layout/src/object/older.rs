//! Drawings in the format that came before DrawingML. It is still used for watermarks, for lines across the
//! text, for embedded objects, and in documents that other programs wrote.
use super::{
    Along, Anchor, Art, Blend, Ctx, Drawing, EMU, Fill, From, Full, Geometry, How, Image, Line, Outline, Part, Place,
    Rect, Run, Shape, Side, Stop, Tip, TipKind, Tone, Words, Wrap,
    geometry::{Contour, Step, arc},
    named_color, number, turned,
};
use std::sync::Arc;
use write_doc::{
    format::{Edges, LineStyle, Rgb, VAlign},
    xml::El,
};

const SHAPES: [&str; 11] = [
    "v:shape",
    "v:rect",
    "v:roundrect",
    "v:oval",
    "v:line",
    "v:group",
    "v:polyline",
    "v:image",
    "v:arc",
    "v:curve",
    "v:background",
];

/// The names of shapes by their number, from 1 on. Those that only hold words have none.
const NAMES: &str = "rect roundRect ellipse diamond triangle rtTriangle parallelogram trapezoid hexagon octagon plus \
star5 rightArrow rightArrow homePlate cube wedgeRoundRectCallout star16 arc line plaque can donut - - - - - - - - \
straightConnector1 bentConnector2 bentConnector3 bentConnector4 bentConnector5 curvedConnector2 curvedConnector3 \
curvedConnector4 curvedConnector5 callout1 callout2 callout3 accentCallout1 accentCallout2 accentCallout3 \
borderCallout1 borderCallout2 borderCallout3 accentBorderCallout1 accentBorderCallout2 accentBorderCallout3 ribbon \
ribbon2 chevron pentagon noSmoking star8 star16 star32 wedgeRectCallout wedgeRoundRectCallout wedgeEllipseCallout \
wave foldedCorner leftArrow downArrow upArrow leftRightArrow upDownArrow irregularSeal1 irregularSeal2 lightningBolt \
heart - quadArrow leftArrowCallout rightArrowCallout upArrowCallout downArrowCallout leftRightArrowCallout \
upDownArrowCallout quadArrowCallout bevel leftBracket rightBracket leftBrace rightBrace leftUpArrow bentUpArrow \
bentArrow star24 stripedRightArrow notchedRightArrow blockArc smileyFace verticalScroll horizontalScroll \
circularArrow - uturnArrow curvedRightArrow curvedLeftArrow curvedUpArrow curvedDownArrow cloudCallout ellipseRibbon \
ellipseRibbon2 flowChartProcess flowChartDecision flowChartInputOutput flowChartPredefinedProcess \
flowChartInternalStorage flowChartDocument flowChartMultidocument flowChartTerminator flowChartPreparation \
flowChartManualInput flowChartManualOperation flowChartConnector flowChartPunchedCard flowChartPunchedTape \
flowChartSummingJunction flowChartOr flowChartCollate flowChartSort flowChartExtract flowChartMerge \
flowChartOfflineStorage flowChartOnlineStorage flowChartMagneticTape flowChartMagneticDisk flowChartMagneticDrum \
flowChartDisplay flowChartDelay - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - \
flowChartAlternateProcess flowChartOffpageConnector - - - - leftRightUpArrow sun moon bracketPair bracePair star4 \
doubleWave";

/// Pictures, and the shapes that watermarks are.
const PICTURE: usize = 75;
const WATERMARK: usize = 136;

/// What `style` says, as in a web page.
struct Style<'a>(Vec<(String, &'a str)>);

impl<'a> Style<'a> {
    fn of(e: &'a El) -> Self {
        let parts = e.attr("style").unwrap_or_default().split(';').filter_map(|p| p.split_once(':'));
        Style(parts.map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim())).collect())
    }
    fn get(&self, name: &str) -> Option<&'a str> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }
    fn points(&self, name: &str) -> Option<f32> {
        self.get(name).and_then(css)
    }
    /// A bare number, as used inside of groups.
    fn number(&self, name: &str) -> f32 {
        self.get(name).and_then(number).unwrap_or(0.0)
    }
    /// A part of the page or margins. It is written in thousandths.
    fn part(&self, percent: &str, relative: &str) -> Option<Part> {
        let v = number(self.get(percent)?).filter(|v| *v > 0.0)? / 1000.0;
        Some((if self.get(relative) == Some("page") { From::Page } else { From::Margin }, v))
    }
    fn turn(&self) -> f32 {
        self.get("rotation").and_then(degrees).unwrap_or(0.0)
    }
    /// Whether left and right, and above and below, change places.
    fn flip(&self) -> (bool, bool) {
        self.get("flip").map_or((false, false), |f| (f.contains('x'), f.contains('y')))
    }
}

/// What the style of a text box says about it, which is not in the style of its shape.
fn text_style(shape: &El) -> Style<'_> {
    shape.get("v:textbox").map_or(Style(vec![]), Style::of)
}

/// Whether the shape is as high as its text.
fn fits(shape: &El) -> bool {
    on(text_style(shape).get("mso-fit-shape-to-text"))
}

fn off(v: Option<&str>) -> bool {
    matches!(v, Some("f" | "false"))
}
fn on(v: Option<&str>) -> bool {
    matches!(v, Some("t" | "true"))
}

/// A pair such as `1000,200`.
fn pair(v: Option<&str>) -> Option<(f32, f32)> {
    let (a, b) = v?.split_once(',')?;
    let of = |v: &str| if v.trim().is_empty() { Some(0.0) } else { number(v) };
    Some((of(a)?, of(b)?))
}

/// A part of the whole: `.5`, `50%` or `32768f`.
fn part(v: &str) -> Option<f32> {
    let v = v.trim();
    match (v.strip_suffix('f'), v.strip_suffix('%')) {
        (Some(f), _) => number(f).map(|f| f / 65_536.0),
        (_, Some(p)) => number(p).map(|p| p / 100.0),
        _ => number(v),
    }
}

fn degrees(v: &str) -> Option<f32> {
    match v.strip_suffix("fd") {
        Some(f) => number(f).map(|f| f / 65_536.0),
        None => number(v.trim_end_matches("deg")),
    }
}

/// A colour as written there. `base` is what `fill` stands for.
fn color(v: &str, base: Rgb) -> Rgb {
    let v = v.trim();
    if let Some((_, how)) = v.split_once("fill ") {
        let by = how.split(['(', ')']).nth(1).and_then(number).unwrap_or(255.0) / 255.0;
        let part = |c: u8| {
            let c = f32::from(c);
            (if how.starts_with("lighten") { 255.0 - (255.0 - c) * by } else { c * by }).round() as u8
        };
        return Rgb(part(base.0), part(base.1), part(base.2));
    }
    if let Some(parts) = v.strip_prefix("rgb(").and_then(|v| v.split(')').next()) {
        let mut parts = parts.split(',').map(|p| number(p).unwrap_or(0.0).clamp(0.0, 255.0).round() as u8);
        let mut next = || parts.next().unwrap_or(0);
        return Rgb(next(), next(), next());
    }
    let name = v.split_whitespace().next().unwrap_or_default();
    match name.strip_prefix('#') {
        Some(hex) if hex.len() == 3 => {
            let d: Vec<u8> = hex.chars().filter_map(|c| c.to_digit(16)).map(|d| d as u8 * 17).collect();
            if let [r, g, b] = d[..] { Rgb(r, g, b) } else { Rgb(0, 0, 0) }
        }
        Some(_) => Rgb::hex(name).unwrap_or(Rgb(0, 0, 0)),
        None => named_color(name),
    }
}

const BLACK: Rgb = Rgb(0, 0, 0);
const WHITE: Rgb = Rgb(255, 255, 255);

impl Ctx<'_> {
    /// Drawings in `w:pict` and `w:object`.
    pub(super) fn vml(&self, e: &El) -> Option<Drawing> {
        let shape = e.els().find(|k| SHAPES.contains(&k.name.as_str()))?;
        let style = Style::of(shape);
        let size = match reach(shape) {
            Some(r) => (r.w, r.h),
            None => (style.points("width").unwrap_or(0.0), style.points("height").unwrap_or(0.0)),
        };
        let art = self.older(shape, e, size)?;
        let rule = on(shape.attr("o:hr")).then(|| {
            let of = shape.attr("o:hrpct").and_then(number).map(|p| p / 1000.0);
            let at = match shape.attr("o:hralign") {
                Some("center") => How::Center,
                Some("right") => How::End,
                _ => How::Start,
            };
            (of.or((size.0 == 0.0).then_some(1.0)).filter(|p| *p > 0.0).map(|p| p.min(1.0)), at)
        });
        let across = rule.and_then(|(of, at)| Some((of?, at)));
        let place = if style.get("position") == Some("absolute") {
            Place::Anchor(anchor(e, shape, &style))
        } else {
            Place::Inline
        };
        Some(Drawing { size, place, art, across, alt: shape.attr("alt").unwrap_or_default().to_string() })
    }

    /// `size` is in points.
    fn older(&self, shape: &El, holder: &El, size: (f32, f32)) -> Option<Art> {
        if shape.name == "v:group" {
            return Some(Art::Group(self.older_group(shape, holder, size)));
        }
        if matches!(shape.name.as_str(), "v:arc" | "v:curve") {
            return Some(Art::Missing("curve"));
        }
        let style = Style::of(shape);
        let kind = shape.attr("type").map(|t| t.trim_start_matches('#'));
        let definition = kind.and_then(|k| holder.els().find(|e| e.name == "v:shapetype" && e.attr("id") == Some(k)));
        let of_type = |a: &str| shape.attr(a).or_else(|| definition?.attr(a));
        let number = kind
            .and_then(|k| k.rsplit_once("_t")?.1.parse::<usize>().ok())
            .or_else(|| number(of_type("o:spt")?).map(|n| n as usize))
            .unwrap_or(0);
        let (turn, flip) = (style.turn(), style.flip());
        let line = self.older_line(shape, of_type("stroked"), number == PICTURE);
        let geometry = older_geometry(shape, definition, number, size);
        let outline = geometry.outline.flipped(flip);
        if let Some(image) = shape.get("v:imagedata") {
            return Some(match self.older_image(image, outline) {
                Some(image) => Art::Image(Image { turn, flip, line, ..image }),
                None => Art::Missing("linked picture"),
            });
        }
        let words = shape.get("v:textpath").filter(|t| number >= WATERMARK || on(t.attr("on"))).and_then(words);
        let text = shape.find("w:txbxContent").map(|c| {
            let holder = shape.get("v:textbox");
            let mut inset = holder.and_then(|t| t.attr("inset")).unwrap_or_default().split(',').map(css);
            let mut side = |base: f32| inset.next().flatten().unwrap_or(base);
            let clear = line.map_or(0.0, |l| l.width / 2.0);
            let (left, top, right, bottom) = (side(7.2), side(3.6), side(7.2), side(3.6));
            let [top, left, bottom, right] = [top, left, bottom, right].map(|s| s + clear);
            let valign = match style.get("v-text-anchor") {
                Some(v) if v.starts_with("middle") => VAlign::Center,
                Some(v) if v.starts_with("bottom") => VAlign::Bottom,
                _ => VAlign::Top,
            };
            let own = text_style(shape);
            let down = own.get("layout-flow").is_some_and(|f| f.starts_with("vertical"));
            let full = if fits(shape) {
                Full::Grow
            } else if down || own.get("mso-next-textbox").is_some() {
                Full::Show
            } else {
                Full::Cut
            };
            let wraps = style.get("mso-wrap-style") != Some("none");
            self.text_box(c, geometry.text, full, Edges { top, left, bottom, right }, valign, (wraps, None))
        });
        Some(Art::Shape(Box::new(Shape {
            fill: self.older_fill(shape, of_type("filled")),
            outline: words.map_or(outline, |w| Outline::Words(Arc::new(w))),
            line,
            turn,
            text,
        })))
    }

    /// Members have their places in the units of the group.
    fn older_group(&self, group: &El, holder: &El, size: (f32, f32)) -> Vec<(Rect, Art)> {
        let origin = pair(group.attr("coordorigin")).unwrap_or((0.0, 0.0));
        let units = pair(group.attr("coordsize")).unwrap_or((1000.0, 1000.0));
        let scale = |a: f32, b: f32| if b > 0.0 { a / b } else { 1.0 };
        let (sx, sy) = (scale(size.0, units.0), scale(size.1, units.1));
        let member = |k: &El| {
            let style = Style::of(k);
            let (x, y, w, h) = match reach(k) {
                Some(r) => (r.x, r.y, r.w, r.h),
                None => (style.number("left"), style.number("top"), style.number("width"), style.number("height")),
            };
            let rect = Rect::new((x - origin.0) * sx, (y - origin.1) * sy, w * sx, h * sy);
            Some((rect, self.older(k, holder, (rect.w, rect.h))?))
        };
        let all = group.els().filter(|k| SHAPES.contains(&k.name.as_str())).filter_map(member).collect();
        let style = Style::of(group);
        turned(all, size, style.turn(), style.flip())
    }

    fn older_image(&self, image: &El, outline: Outline) -> Option<Image> {
        let cut = |a: &str| image.attr(a).and_then(part).unwrap_or(0.0);
        let id = image.attr("r:id").or_else(|| image.attr("r:pict"))?;
        let whole = |v: f32| (v * 1000.0).round().clamp(-1000.0, 1000.0) as i16;
        // GB-04: they are told as a factor and as what is added, but mean the same as in other drawings.
        let gain = image.attr("gain").and_then(part).unwrap_or(1.0);
        let contrast = if gain <= 1.0 { gain - 1.0 } else { 1.0 - 1.0 / gain };
        let mut tone = Tone {
            contrast: whole(contrast),
            bright: whole(2.0 * image.attr("blacklevel").and_then(part).unwrap_or(0.0)),
            ..Tone::default()
        };
        if on(image.attr("grayscale")) {
            tone.colors = super::Colors::Grey;
        }
        if on(image.attr("bilevel")) {
            tone.colors = super::Colors::Ink(500);
        }
        Some(Image {
            part: self.image_part(id)?,
            crop: Edges {
                top: cut("croptop"),
                left: cut("cropleft"),
                bottom: cut("cropbottom"),
                right: cut("cropright"),
            },
            turn: 0.0,
            flip: (false, false),
            line: None,
            outline,
            tone,
            tiles: None,
        })
    }

    fn older_fill(&self, shape: &El, filled: Option<&str>) -> Option<Fill> {
        let more = shape.get("v:fill");
        if off(filled) || off(more.and_then(|f| f.attr("on"))) {
            return None;
        }
        let first = more.and_then(|f| f.attr("color")).or_else(|| shape.attr("fillcolor"));
        let first = first.map_or(WHITE, |c| color(c, WHITE));
        let alpha = |a: &str| more.and_then(|f| f.attr(a)).and_then(part).unwrap_or(1.0).clamp(0.0, 1.0);
        let plain = Fill::Plain(first, alpha("opacity"));
        let Some(f) = more else { return Some(plain) };
        let image = |tiles| Some(Fill::Picture(Image { tiles, ..self.older_image(f, Outline::Rect)? }));
        match f.attr("type") {
            Some("frame") => image(None),
            Some("tile" | "pattern") => image(Some((1.0, 1.0))),
            Some(kind @ ("gradient" | "gradientRadial")) => {
                let second = f.attr("color2").map_or(WHITE, |c| color(c, first));
                let byte = |a: f32| (a * 255.0).round() as u8;
                let (a, z) = (byte(alpha("opacity")), byte(alpha("o:opacity2")));
                older_blend(f, kind == "gradientRadial", (first, a), (second, z)).map(|b| Fill::Blend(Arc::new(b)))
            }
            _ => None,
        }
        .or(Some(plain))
    }

    fn older_line(&self, shape: &El, stroked: Option<&str>, picture: bool) -> Option<Line> {
        let more = shape.get("v:stroke");
        // Pictures have a line only when it is asked for.
        if off(stroked) || off(more.and_then(|s| s.attr("on"))) || picture && !on(stroked) {
            return None;
        }
        let get = |own: &str, there: &str| more.and_then(|s| s.attr(there)).or_else(|| shape.attr(own));
        let style = match more.and_then(|s| s.attr("dashstyle")) {
            Some("dot" | "1 1" | "shortdot") => LineStyle::Dotted,
            Some("dashDot" | "longDashDot" | "shortdashdot" | "longDashDotDot") => LineStyle::DotDash,
            None | Some("solid") => LineStyle::Single,
            Some(_) => LineStyle::Dashed,
        };
        let tip = |side: &str| {
            let get = |what: &str| more?.attr(&format!("{side}arrow{what}"));
            let kind = match get("")? {
                "block" => TipKind::Triangle,
                "classic" => TipKind::Stealth,
                "open" => TipKind::Open,
                "diamond" => TipKind::Diamond,
                "oval" => TipKind::Oval,
                _ => return None,
            };
            let size = |v: Option<&str>| match v {
                Some("narrow" | "short") => 2.0,
                Some("wide" | "long") => 5.0,
                _ => 3.0,
            };
            Some(Tip { kind, width: size(get("width")), length: size(get("length")) })
        };
        let tips = (tip("start"), tip("end"));
        let width = get("strokeweight", "weight").and_then(css).unwrap_or(0.75);
        Some(Line { tips, ..Line::new(width, get("strokecolor", "color").map_or(BLACK, |c| color(c, BLACK)), style) })
    }
}

/// Text that fills its shape, as in a watermark.
fn words(e: &El) -> Option<Words> {
    let text = e.attr("string").filter(|t| !t.trim().is_empty())?.to_string();
    let style = Style::of(e);
    let family = style.get("font-family").unwrap_or_default().trim_matches(['"', '\'']);
    Some(Words {
        text,
        font: if family.is_empty() { "Times New Roman" } else { family }.into(),
        bold: matches!(style.get("font-weight"), Some("bold" | "700")),
        italic: style.get("font-style") == Some("italic"),
    })
}

/// `focus` tells where on the way the second colour is. Word writes the same blend in both formats, which shows
/// how the angles go together.
fn older_blend(f: &El, round: bool, first: (Rgb, u8), second: (Rgb, u8)) -> Option<Blend> {
    let focus = f.attr("focus").and_then(part_or_percent).unwrap_or(0.0).clamp(-1.0, 1.0);
    let (first, second) = if focus < 0.0 { (second, first) } else { (first, second) };
    let stop = |at: f32, (color, alpha): (Rgb, u8)| Stop { at: (at * 1000.0).round() as u16, color, alpha };
    let own = |all: &str| {
        let one = |s: &str| {
            let (at, c) = s.trim().split_once(' ')?;
            Some(stop(part(at)?.clamp(0.0, 1.0), (color(c, first.0), first.1)))
        };
        all.split(';').map(one).collect::<Option<Vec<Stop>>>().filter(|s| s.len() > 1)
    };
    let stops = f.attr("colors").and_then(own).unwrap_or_else(|| {
        let at = focus.abs();
        let mut all = vec![stop(at, second)];
        if at > 0.0 {
            all.insert(0, stop(0.0, first));
        }
        if at < 1.0 {
            all.push(stop(1.0, first));
        }
        all
    });
    let run = if round {
        let (x, y) = f
            .attr("focusposition")
            .and_then(|p| p.split_once(','))
            .map_or((0.0, 0.0), |(x, y)| (part(x).unwrap_or(0.0), part(y).unwrap_or(0.0)));
        let place = |v: f32| (v.clamp(0.0, 1.0) * 1000.0).round() as i16;
        Run::Frames(place(x), place(y))
    } else {
        let angle = 90.0 - f.attr("angle").and_then(degrees).unwrap_or(0.0);
        Run::Along((angle * 10.0).round().rem_euclid(3600.0) as i16)
    };
    Blend::new(stops, run, on(f.attr("rotate")))
}

fn part_or_percent(v: &str) -> Option<f32> {
    // A bare number is a percentage here.
    if v.ends_with(['%', 'f']) { part(v) } else { number(v).map(|n| n / 100.0) }
}

fn pair_of_points(v: Option<&str>) -> Option<(f32, f32)> {
    let (a, b) = v?.split_once(',')?;
    Some((css(a).unwrap_or(0.0), css(b).unwrap_or(0.0)))
}

/// The points of a line through several, or of one with two ends, as they are written.
fn points(shape: &El) -> Vec<(f32, f32)> {
    match shape.name.as_str() {
        "v:line" => ["from", "to"].iter().filter_map(|a| pair_of_points(shape.attr(a))).collect(),
        "v:polyline" => {
            let all: Vec<f32> = shape.attr("points").unwrap_or_default().split(',').filter_map(css).collect();
            all.as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).collect()
        }
        _ => vec![],
    }
}

/// The box around the points of a line, which has no other place and size.
fn reach(shape: &El) -> Option<Rect> {
    let all = points(shape);
    let first = all.first().filter(|_| all.len() > 1)?;
    let (mut a, mut z) = (*first, *first);
    for p in &all {
        a = (a.0.min(p.0), a.1.min(p.1));
        z = (z.0.max(p.0), z.1.max(p.1));
    }
    Some(Rect::new(a.0, a.1, z.0 - a.0, z.1 - a.1))
}

fn older_geometry(shape: &El, definition: Option<&El>, number: usize, size: (f32, f32)) -> Geometry {
    let drawn = |e: &El| {
        let origin = pair(e.attr("coordorigin")).unwrap_or((0.0, 0.0));
        let units = pair(e.attr("coordsize")).unwrap_or((1000.0, 1000.0));
        let text = with_guides(e.attr("path")?, e, shape.attr("adj"), units)?;
        path(&text, origin, units).map(|p| Geometry::plain(Outline::Free(p.into())))
    };
    let named = || {
        let name = NAMES.split_whitespace().nth(number.checked_sub(1)?).filter(|n| *n != "-")?;
        // Where a callout points to is told from its corner there, and from its middle in other drawings.
        let tip = shape.attr("adj").filter(|_| (61..=63).contains(&number)).and_then(|a| pair(Some(a)));
        let tip = tip.map(|(x, y)| [x, y].map(|v| format!("val {}", (v / 21_600.0 - 0.5) * 100_000.0)));
        let given = tip.as_ref().map(|[x, y]| [("adj1", x.as_str()), ("adj2", y.as_str())]);
        Some(Geometry::named(name, size, given.as_ref().map_or(&[], |g| g)))
    };
    match shape.name.as_str() {
        "v:oval" => Geometry::named("ellipse", size, &[]),
        "v:roundrect" => {
            let round = shape.attr("arcsize").and_then(part).unwrap_or(0.2).clamp(0.0, 0.5);
            Geometry::named("roundRect", size, &[("adj", &format!("val {}", round * 100_000.0))])
        }
        "v:line" | "v:polyline" => {
            let Some(r) = reach(shape) else { return Geometry::plain(Outline::Free([].into())) };
            let part = |v: f32, of: f32| if of > 0.0 { v / of } else { 0.0 };
            let all: Vec<_> = points(shape).iter().map(|(x, y)| (part(x - r.x, r.w), part(y - r.y, r.h))).collect();
            // What it surrounds is filled, even if its ends do not meet.
            let shade = (all.len() > 2).then_some(0.0);
            let Outline::Free(way) = Outline::corners(&all, all.len() > 2 && all.first() == all.last()) else {
                unreachable!("corners are a way of their own")
            };
            Geometry::plain(Outline::Free(way.iter().map(|c| Contour { shade, ..c.clone() }).collect()))
        }
        "v:shape" => {
            // The definition that comes with the shape goes first: the same shape in new drawings has other proportions
            // where the document moves nothing. It does not say so well where the text goes.
            let plain = matches!(number, 1 | PICTURE | 202);
            let own = definition.filter(|_| !plain).and_then(drawn);
            let own = own.map(|own| Geometry { text: named().map_or(own.text, |n| n.text), ..own });
            drawn(shape).or(own).or_else(named).unwrap_or(Geometry::plain(Outline::Rect))
        }
        _ => Geometry::plain(Outline::Rect),
    }
}

/// A path with numbers in place of its guides: `@2` is the third formula, and `#0` the first value that a document
/// can change. `None` when it names one that is not there.
fn with_guides(text: &str, e: &El, given: Option<&str>, units: (f32, f32)) -> Option<String> {
    if !text.contains(['@', '#']) {
        return Some(text.to_string());
    }
    let list = |v: Option<&str>| v.unwrap_or_default().split(',').map(number).collect::<Vec<_>>();
    let (given, usual) = (list(given), list(e.attr("adj")));
    let change = |i: usize| given.get(i).copied().flatten().or(usual.get(i).copied().flatten()).unwrap_or(0.0);
    let mut known: Vec<f64> = Vec::new();
    let formulas = e.get("v:formulas").into_iter().flat_map(|f| f.els()).filter_map(|f| f.attr("eqn"));
    for f in formulas.take(1000) {
        let mut words = f.split_whitespace();
        let how = words.next().unwrap_or_default();
        let mut next = || {
            let v = words.next().unwrap_or("0");
            let place = |v: &str| v.parse::<usize>().ok();
            let (w, h) = (f64::from(units.0), f64::from(units.1));
            match v {
                "width" => w,
                "height" => h,
                "xcenter" => w / 2.0,
                "ycenter" => h / 2.0,
                _ => match (v.strip_prefix('@').and_then(place), v.strip_prefix('#').and_then(place)) {
                    (Some(i), _) => known.get(i).copied().unwrap_or(0.0),
                    (_, Some(i)) => f64::from(change(i)),
                    _ => number(v).map_or(0.0, f64::from),
                },
            }
        };
        let (x, y, z) = (next(), next(), next());
        // Angles are in 65536ths of a degree.
        let angle = |a: f64| (a / 65_536.0).to_radians();
        let v = match how {
            "val" => x,
            "sum" => x + y - z,
            "prod" => x * y / z,
            "mid" => (x + y) / 2.0,
            "abs" => x.abs(),
            "min" => x.min(y),
            "max" => x.max(y),
            "if" => {
                if x > 0.0 {
                    y
                } else {
                    z
                }
            }
            "mod" => (x * x + y * y + z * z).sqrt(),
            "atan2" => y.atan2(x).to_degrees() * 65_536.0,
            "sin" => x * angle(y).sin(),
            "cos" => x * angle(y).cos(),
            "tan" => x * angle(y).tan(),
            "cosatan2" => x * z.atan2(y).cos(),
            "sinatan2" => x * z.atan2(y).sin(),
            "sqrt" => x.sqrt(),
            "sumangle" => x + (y - z) * 65_536.0,
            "ellipse" => z * (1.0 - (x / y).powi(2)).sqrt(),
            _ => 0.0,
        };
        known.push(if v.is_finite() { v.clamp(-1e12, 1e12) } else { 0.0 });
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['@', '#']) {
        let after = &rest[at + 1..];
        let end = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
        let place: usize = after[..end].parse().ok()?;
        let v = if rest[at..].starts_with('@') { *known.get(place)? } else { f64::from(change(place)) };
        out.push_str(&rest[..at]);
        out.push_str(&format!(" {v} "));
        rest = &after[end..];
    }
    Some(out + rest)
}

/// Reads the way along an outline, such as `m,l,21600r21600,l21600,xe`.
fn path(text: &str, origin: (f32, f32), units: (f32, f32)) -> Option<Vec<Contour>> {
    if units.0 <= 0.0 || units.1 <= 0.0 {
        return None;
    }
    let place = |x: f64, y: f64| {
        (
            ((x - f64::from(origin.0)) / f64::from(units.0)) as f32,
            ((y - f64::from(origin.1)) / f64::from(units.1)) as f32,
        )
    };
    let fresh = || Contour { steps: vec![], shade: Some(0.0), lined: true };
    let (mut done, mut now) = (Vec::new(), fresh());
    let (mut x, mut y, mut from) = (0.0f64, 0.0f64, (0.0f64, 0.0f64));
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_ascii_alphabetic()) {
        rest = &rest[start..];
        let two = rest.get(..2).filter(|c| {
            matches!(*c, "nf" | "ns" | "ae" | "al" | "at" | "ar" | "wa" | "wr" | "qx" | "qy" | "qb")
                || c.starts_with('h') && c.as_bytes()[1].is_ascii_lowercase()
        });
        let (command, after) = rest.split_at(two.map_or(1, |_| 2));
        let end = after.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(after.len());
        let n = numbers(&after[..end]);
        rest = &after[end..];
        let relative = matches!(command, "r" | "t" | "v");
        if matches!(command, "l" | "r" | "c" | "v" | "qb" | "qx" | "qy") && now.steps.is_empty() && !n.is_empty() {
            now.steps.push(move_to(place(x, y)));
        }
        match command {
            "m" | "t" | "l" | "r" => {
                for (i, p) in n.as_chunks::<2>().0.iter().enumerate() {
                    (x, y) = if relative { (x + p[0], y + p[1]) } else { (p[0], p[1]) };
                    let at = place(x, y);
                    if i == 0 && matches!(command, "m" | "t") {
                        from = (x, y);
                        now.steps.push(move_to(at));
                    } else {
                        now.steps.push(Step::Line(at.0, at.1));
                    }
                }
            }
            "c" | "v" => {
                for p in n.as_chunks::<6>().0 {
                    let base = if relative { (x, y) } else { (0.0, 0.0) };
                    let at = |i: usize| place(base.0 + p[i], base.1 + p[i + 1]);
                    let (a, b, z) = (at(0), at(2), at(4));
                    now.steps.push(Step::Cubic(a.0, a.1, b.0, b.1, z.0, z.1));
                    (x, y) = (base.0 + p[4], base.1 + p[5]);
                }
            }
            "qb" => {
                for p in n.as_chunks::<4>().0 {
                    let (a, z) = (place(p[0], p[1]), place(p[2], p[3]));
                    now.steps.push(Step::Quad(a.0, a.1, z.0, z.1));
                    (x, y) = (p[2], p[3]);
                }
            }
            // Quarters of an ellipse, which begin across or down by turns.
            "qx" | "qy" => {
                const ROUND: f64 = 0.552_284_8;
                for (i, p) in n.as_chunks::<2>().0.iter().enumerate() {
                    let (dx, dy) = (p[0] - x, p[1] - y);
                    let across = (command == "qx") == i.is_multiple_of(2);
                    let (a, b) = if across {
                        (place(x + dx * ROUND, y), place(p[0], p[1] - dy * ROUND))
                    } else {
                        (place(x, y + dy * ROUND), place(p[0] - dx * ROUND, p[1]))
                    };
                    let z = place(p[0], p[1]);
                    now.steps.push(Step::Cubic(a.0, a.1, b.0, b.1, z.0, z.1));
                    (x, y) = (p[0], p[1]);
                }
            }
            // A part of the ellipse in a box, between the directions to two points.
            "at" | "ar" | "wa" | "wr" => {
                for p in n.as_chunks::<8>().0 {
                    let (rx, ry) = ((p[2] - p[0]) / 2.0, (p[3] - p[1]) / 2.0);
                    let middle = (p[0] + rx, p[1] + ry);
                    if rx == 0.0 || ry == 0.0 {
                        continue;
                    }
                    let angle = |x: f64, y: f64| ((y - middle.1) / ry).atan2((x - middle.0) / rx);
                    let (a, z) = (angle(p[4], p[5]), angle(p[6], p[7]));
                    let turn = std::f64::consts::TAU;
                    let clockwise = command.starts_with('w');
                    let sweep = if clockwise { (z - a).rem_euclid(turn) } else { -(a - z).rem_euclid(turn) };
                    let first = place(middle.0 + rx * a.cos(), middle.1 + ry * a.sin());
                    let begins = command.ends_with('r') || now.steps.is_empty();
                    now.steps.push(if begins { move_to(first) } else { Step::Line(first.0, first.1) });
                    (x, y) = arc(&mut now.steps, middle, (rx, ry), a, sweep, place);
                }
            }
            "ae" | "al" => {
                for p in n.as_chunks::<6>().0 {
                    let angle = |v: f64| (v / 65_536.0).to_radians();
                    let (a, sweep) = (angle(p[4]), angle(p[5]).clamp(-std::f64::consts::TAU, std::f64::consts::TAU));
                    let first = place(p[0] + p[2] * a.cos(), p[1] + p[3] * a.sin());
                    let begins = command == "al" || now.steps.is_empty();
                    now.steps.push(if begins { move_to(first) } else { Step::Line(first.0, first.1) });
                    (x, y) = arc(&mut now.steps, (p[0], p[1]), (p[2], p[3]), a, sweep, place);
                }
            }
            "x" => {
                now.steps.push(Step::Close);
                (x, y) = from;
            }
            "nf" => now.shade = None,
            "ns" => now.lined = false,
            "e" => done.push(std::mem::replace(&mut now, fresh())),
            _ => {}
        }
        if now.steps.len() > 100_000 || done.len() > 10_000 {
            return None;
        }
    }
    done.push(now);
    done.retain(|c| c.steps.len() > 1);
    (!done.is_empty()).then_some(done)
}

fn move_to((x, y): (f32, f32)) -> Step {
    Step::Move(x, y)
}

/// Numbers with a comma or space between them. One that is left out is 0, and a minus also begins a new one.
fn numbers(text: &str) -> Vec<f64> {
    let text = text.trim();
    if text.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    for p in text.split(',') {
        let mut words = p.split_whitespace().peekable();
        if words.peek().is_none() {
            out.push(0.0);
        }
        for w in words {
            let mut from = 0;
            let signs = w.match_indices('-').map(|(i, _)| i).filter(|i| *i > 0 && !w[..*i].ends_with(['e', 'E']));
            for to in signs.chain([w.len()]) {
                out.push(number(&w[from..to]).map_or(0.0, f64::from));
                from = to;
            }
        }
    }
    out
}

fn anchor(holder: &El, shape: &El, style: &Style) -> Anchor {
    let from = |k: &str| match style.get(k) {
        Some("page") => From::Page,
        Some("margin") => From::Margin,
        Some("char") => From::Character,
        Some("line") => From::Line,
        _ if k.contains("horizontal") => From::Column,
        _ => From::Paragraph,
    };
    let how = |align: &str, offset: &str, start: Option<f32>| match style.get(align) {
        Some("center") => How::Center,
        Some("left" | "top" | "inside") => How::Start,
        Some("right" | "bottom" | "outside") => How::End,
        _ => How::Offset(style.points(offset).or(start).unwrap_or(0.0)),
    };
    // Lines tell where they are by their points.
    let start = reach(shape).map(|r| (r.x, r.y));
    let order = style.get("z-index").and_then(|z| z.parse::<i64>().ok()).unwrap_or(0);
    let wrap = holder.find("w10:wrap");
    let side = match wrap.and_then(|w| w.attr("side")) {
        Some("left") => Side::Left,
        Some("right") => Side::Right,
        Some("largest") => Side::Largest,
        _ => Side::Both,
    };
    let gap = |name: &str, base: f32| style.points(name).unwrap_or(base);
    let tall = style.part("mso-height-percent", "mso-height-relative").filter(|_| !fits(shape));
    Anchor {
        x: Along {
            from: from("mso-position-horizontal-relative"),
            how: how("mso-position-horizontal", "margin-left", start.map(|s| s.0)),
        },
        y: Along {
            from: from("mso-position-vertical-relative"),
            how: how("mso-position-vertical", "margin-top", start.map(|s| s.1)),
        },
        wrap: match wrap.and_then(|w| w.attr("type")) {
            Some("square" | "tight" | "through") => Wrap::Square(side),
            Some("topAndBottom") => Wrap::TopBottom,
            _ => Wrap::None,
        },
        gap: Edges {
            top: gap("mso-wrap-distance-top", 0.0),
            left: gap("mso-wrap-distance-left", 9.0),
            bottom: gap("mso-wrap-distance-bottom", 0.0),
            right: gap("mso-wrap-distance-right", 9.0),
        },
        behind: order < 0,
        order,
        relative: (style.part("mso-width-percent", "mso-width-relative"), tall),
    }
}

/// A length as written in style attributes. A number without a unit counts as points.
fn css(v: &str) -> Option<f32> {
    let v = v.trim();
    let split = v.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(v.len());
    let n = number(&v[..split])?;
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
