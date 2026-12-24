//! The outlines of shapes. Those with a name are known by their definitions, and a document can define
//! its own in the same way: guides that are worked out from the size, and paths that use them.
use super::{Rect, Words};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};
use write_doc::xml::El;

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

    /// Every point that it names, those that bend it first.
    pub fn points(&self) -> impl Iterator<Item = (f32, f32)> + use<> {
        let all = match *self {
            Step::Move(x, y) | Step::Line(x, y) => [None, None, Some((x, y))],
            Step::Quad(a, b, x, y) => [None, Some((a, b)), Some((x, y))],
            Step::Cubic(a, b, c, d, x, y) => [Some((a, b)), Some((c, d)), Some((x, y))],
            Step::Close => [None; 3],
        };
        all.into_iter().flatten()
    }

    /// Where it ends.
    pub fn end(&self) -> Option<(f32, f32)> {
        match *self {
            Step::Move(x, y) | Step::Line(x, y) | Step::Quad(.., x, y) | Step::Cubic(.., x, y) => Some((x, y)),
            Step::Close => None,
        }
    }
}

/// Places are parts of the width and height of the shape.
#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    Rect,
    /// Corner radius as a part of the shorter side.
    Round(f32),
    Ellipse,
    Free(Arc<[Contour]>),
    /// Words that fill the shape. Their outline depends on the fonts there are, see [`Words`].
    Words(Arc<Words>),
}

/// One of the paths that a shape is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    pub steps: Vec<Step>,
    /// How much lighter than the fill of the shape it is, from -1 to 1, or `None` for one without a fill.
    pub shade: Option<f32>,
    /// Whether it has the line of the shape.
    pub lined: bool,
}

impl Outline {
    /// Straight lines between points.
    pub fn corners(points: &[(f32, f32)], closed: bool) -> Outline {
        let mut steps: Vec<Step> = points.iter().map(|(x, y)| Step::Line(*x, *y)).collect();
        if let Some((first, (x, y))) = steps.first_mut().zip(points.first()) {
            *first = Step::Move(*x, *y);
        }
        if closed {
            steps.push(Step::Close);
        }
        Outline::Free([Contour { steps, shade: closed.then_some(0.0), lined: true }].into())
    }

    /// The outline in an area that is turned.
    pub fn steps(&self, area: Rect, turn: f32) -> Vec<Step> {
        let place = |x: f32, y: f32| area.turned(turn, area.x + x * area.w, area.y + y * area.h);
        let on_page = |s: Step| s.map(place);
        use Step::*;
        let round = |a: f32, b: f32| {
            // How far control points are from the ends of a quarter circle.
            const ROUND: f32 = 0.552_284_8;
            let (i, j) = (a * (1.0 - ROUND), b * (1.0 - ROUND));
            [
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
            ]
        };
        match self {
            Outline::Rect => {
                [Move(0.0, 0.0), Line(1.0, 0.0), Line(1.0, 1.0), Line(0.0, 1.0), Close].map(on_page).to_vec()
            }
            Outline::Ellipse => round(0.5, 0.5).map(on_page).to_vec(),
            Outline::Round(k) => {
                let c = k * area.w.min(area.h);
                let part = |of: f32| (c / of.max(0.01)).min(0.5);
                round(part(area.w), part(area.h)).map(on_page).to_vec()
            }
            Outline::Free(all) => all.iter().flat_map(|c| &c.steps).map(|s| on_page(*s)).collect(),
            Outline::Words(_) => vec![],
        }
    }

    /// The same outline with left and right, or above and below, changed.
    pub(super) fn flipped(self, (across, down): (bool, bool)) -> Outline {
        let Outline::Free(paths) = &self else { return self };
        if !across && !down {
            return self;
        }
        let place = |x: f32, y: f32| (if across { 1.0 - x } else { x }, if down { 1.0 - y } else { y });
        let turn = |c: &Contour| Contour { steps: c.steps.iter().map(|s| s.map(place)).collect(), ..c.clone() };
        Outline::Free(paths.iter().map(turn).collect())
    }
}

/// An outline and where in the shape its text goes, in parts of the width and height.
pub(super) struct Geometry {
    pub outline: Outline,
    pub text: Rect,
}

const WHOLE: Rect = Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };

/// The most steps that one shape may have. It keeps files that were made to do harm from taking all memory.
const MOST: usize = 100_000;

impl Geometry {
    pub fn plain(outline: Outline) -> Self {
        Geometry { outline, text: WHOLE }
    }

    /// The outline that `a:prstGeom` or `a:custGeom` in some properties gives a shape of `size`.
    pub fn read(props: &El, size: (f32, f32)) -> Self {
        if let Some(own) = props.get("a:custGeom") {
            return Definition::own(own).worked_out(size, &[]).unwrap_or(Self::plain(Outline::Free([].into())));
        }
        let Some(g) = props.get("a:prstGeom") else { return Self::plain(Outline::Rect) };
        let given = g.get("a:avLst").into_iter().flat_map(|l| l.els()).filter_map(guide).collect::<Vec<_>>();
        Self::named(g.attr("prst").unwrap_or("rect"), size, &given)
    }

    /// A shape by its name. `given` are the values that the document changes.
    pub fn named(name: &str, size: (f32, f32), given: &[(&str, &str)]) -> Self {
        let adjusted = |base: f32| {
            let v =
                given.iter().find(|(n, _)| *n == "adj").and_then(|(_, f)| f.strip_prefix("val ")?.trim().parse().ok());
            v.map_or(base, |v: f32| v.clamp(0.0, 50_000.0) / 100_000.0)
        };
        let known = Definition::named(name).and_then(|d| d.worked_out(size, given));
        let mut all = known.unwrap_or(Self::plain(Outline::Rect));
        // These are drawn better by what draws them than step by step.
        match name {
            "rect" | "flowChartProcess" => all.outline = Outline::Rect,
            "roundRect" => all.outline = Outline::Round(adjusted(0.166_67)),
            "ellipse" | "flowChartConnector" => all.outline = Outline::Ellipse,
            _ => {}
        }
        all
    }
}

fn guide(e: &El) -> Option<(&str, &str)> {
    Some((e.attr("name")?, e.attr("fmla")?))
}

/// What a shape is defined by. All values are names of guides or numbers.
#[derive(Default)]
struct Definition<'a> {
    guides: Vec<(&'a str, &'a str)>,
    text: Option<[&'a str; 4]>,
    paths: Vec<Path<'a>>,
}

struct Path<'a> {
    /// What its places are measured in, or 0 for those of the shape.
    size: (f64, f64),
    shade: Option<f32>,
    lined: bool,
    steps: Vec<(char, Vec<&'a str>)>,
}

fn shade(name: &str) -> Option<f32> {
    match name {
        "none" => None,
        "lighten" => Some(0.4),
        "lightenLess" => Some(0.2),
        "darken" => Some(-0.4),
        "darkenLess" => Some(-0.2),
        _ => Some(0.0),
    }
}

impl<'a> Definition<'a> {
    fn named(name: &str) -> Option<Definition<'static>> {
        static ALL: OnceLock<HashMap<&str, &str>> = OnceLock::new();
        let all = ALL.get_or_init(|| {
            let text = include_str!("../../../../assets/shapes/presets.txt");
            text.split("\n= ").skip(1).filter_map(|s| s.split_once('\n')).collect()
        });
        let mut d = Definition::default();
        for line in all.get(name)?.lines() {
            let (kind, rest) = line.split_at(1);
            let mut words = rest.split_whitespace();
            match kind {
                "v" | "g" => d.guides.extend(rest.trim_start().split_once(' ')),
                "r" => d.text = Some([words.next()?, words.next()?, words.next()?, words.next()?]),
                "p" => {
                    let size = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
                    let (shade, lined) = (shade(words.next()?), words.next()? == "line");
                    d.paths.push(Path { size, shade, lined, steps: vec![] });
                }
                _ => d.paths.last_mut()?.steps.push((kind.chars().next()?, words.collect())),
            }
        }
        Some(d)
    }

    /// One that is written in the document.
    fn own(e: &'a El) -> Self {
        let lists = ["a:avLst", "a:gdLst"].into_iter().filter_map(|l| e.get(l));
        let number = |p: &El, a: &str| p.attr(a).and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let path = |p: &'a El| Path {
            size: (number(p, "w"), number(p, "h")),
            shade: shade(p.attr("fill").unwrap_or("norm")),
            lined: !matches!(p.attr("stroke"), Some("0" | "false")),
            steps: p.els().filter_map(step).collect(),
        };
        Definition {
            guides: lists.flat_map(|l| l.els()).filter_map(guide).collect(),
            text: e.get("a:rect").and_then(|r| Some([r.attr("l")?, r.attr("t")?, r.attr("r")?, r.attr("b")?])),
            paths: e.get("a:pathLst").into_iter().flat_map(|l| l.els()).map(path).collect(),
        }
    }

    fn worked_out(&self, size: (f32, f32), given: &[(&str, &str)]) -> Option<Geometry> {
        // Shapes without a width or height are lines, which can be worked out all the same.
        let (w, h) = (f64::from(size.0.max(0.01)) * EMU, f64::from(size.1.max(0.01)) * EMU);
        let mut known = Known::new(w, h);
        for (name, formula) in &self.guides {
            let formula = given.iter().find(|(n, _)| n == name).map_or(*formula, |(_, f)| f);
            let v = known.formula(formula);
            known.0.insert(name, v);
        }
        let mut out = Vec::new();
        let mut left = MOST;
        for p in &self.paths {
            let unit = |own: f64, all: f64| if own > 0.0 { own } else { all };
            let unit = (unit(p.size.0, w), unit(p.size.1, h));
            let steps = p.trace(&known, unit, &mut left);
            if steps.len() > 1 {
                out.push(Contour { steps, shade: p.shade, lined: p.lined });
            }
        }
        let text = self.text.map_or(WHOLE, |r| {
            let [l, t, r, b] = r.map(|v| known.value(v));
            let part = |v: f64, of: f64| (v / of).clamp(0.0, 1.0) as f32;
            let (x, y) = (part(l, w), part(t, h));
            Rect::new(x, y, (part(r, w) - x).max(0.0), (part(b, h) - y).max(0.0))
        });
        (!out.is_empty()).then(|| Geometry { outline: Outline::Free(out.into()), text })
    }
}

fn step(e: &El) -> Option<(char, Vec<&str>)> {
    let points = || e.els().filter_map(|p| Some([p.attr("x")?, p.attr("y")?])).flatten().collect::<Vec<_>>();
    Some(match e.local() {
        "moveTo" => ('m', points()),
        "lnTo" => ('l', points()),
        "quadBezTo" => ('q', points()),
        "cubicBezTo" => ('c', points()),
        "arcTo" => ('a', vec![e.attr("wR")?, e.attr("hR")?, e.attr("stAng")?, e.attr("swAng")?]),
        "close" => ('z', vec![]),
        _ => return None,
    })
}

impl Path<'_> {
    /// The steps in parts of `unit`.
    fn trace(&self, known: &Known, unit: (f64, f64), left: &mut usize) -> Vec<Step> {
        let mut out: Vec<Step> = Vec::new();
        let mut from = (0.0, 0.0);
        let (mut x, mut y) = (0.0, 0.0);
        for (kind, values) in &self.steps {
            let v: Vec<f64> = values.iter().map(|v| known.value(v)).collect();
            let part = |i: usize| (v[i] / if i.is_multiple_of(2) { unit.0 } else { unit.1 }) as f32;
            // Without a place to begin, there is nothing to go on from.
            if *kind != 'm' && out.is_empty() {
                continue;
            }
            match (kind, v.as_slice()) {
                ('m', [a, b]) => {
                    out.push(Step::Move(part(0), part(1)));
                    (x, y) = (*a, *b);
                    from = (x, y);
                }
                ('l', [a, b]) => {
                    out.push(Step::Line(part(0), part(1)));
                    (x, y) = (*a, *b);
                }
                ('q', [_, _, a, b]) => {
                    out.push(Step::Quad(part(0), part(1), part(2), part(3)));
                    (x, y) = (*a, *b);
                }
                ('c', [_, _, _, _, a, b]) => {
                    out.push(Step::Cubic(part(0), part(1), part(2), part(3), part(4), part(5)));
                    (x, y) = (*a, *b);
                }
                ('a', [rx, ry, start, sweep]) => {
                    let (rx, ry) = (*rx, *ry);
                    let (start, sweep) = ((start / 60_000.0).to_radians(), (sweep / 60_000.0).to_radians());
                    let sweep = sweep.clamp(-std::f64::consts::TAU, std::f64::consts::TAU);
                    // The angles are those at which one sees the ends from the middle.
                    let (a, z) = (on_ellipse(start, rx, ry), on_ellipse(start + sweep, rx, ry));
                    let middle = (x - rx * a.cos(), y - ry * a.sin());
                    let place = |px: f64, py: f64| ((px / unit.0) as f32, (py / unit.1) as f32);
                    (x, y) = arc(&mut out, middle, (rx, ry), a, z - a, place);
                }
                ('z', []) => {
                    out.push(Step::Close);
                    (x, y) = from;
                }
                _ => {}
            }
            if out.len() >= *left {
                break;
            }
        }
        *left -= out.len().min(*left);
        out
    }
}

/// The angle that gives the point of an ellipse which is seen at `a` from its middle. It keeps whole turns.
fn on_ellipse(a: f64, rx: f64, ry: f64) -> f64 {
    let turns = (a / std::f64::consts::TAU).round() * std::f64::consts::TAU;
    let rest = a - turns;
    turns + (rx * rest.sin()).atan2(ry * rest.cos())
}

/// Goes along an ellipse, and returns where it ends.
pub(super) fn arc(
    out: &mut Vec<Step>,
    middle: (f64, f64),
    radius: (f64, f64),
    start: f64,
    sweep: f64,
    place: impl Fn(f64, f64) -> (f32, f32),
) -> (f64, f64) {
    let pieces = (sweep.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0);
    let by = sweep / pieces;
    let reach = 4.0 / 3.0 * (by / 4.0).tan();
    let at = |a: f64, out: f64| {
        let ((sin, cos), (rx, ry)) = (a.sin_cos(), radius);
        (middle.0 + rx * (cos - out * sin), middle.1 + ry * (sin + out * cos))
    };
    for i in 0..pieces as usize {
        let a = start + by * i as f64;
        let ((ax, ay), (bx, by), (x, y)) = (at(a, reach), at(a + by, -reach), at(a + by, 0.0));
        let ((ax, ay), (bx, by), (x, y)) = (place(ax, ay), place(bx, by), place(x, y));
        out.push(Step::Cubic(ax, ay, bx, by, x, y));
    }
    at(start + sweep, 0.0)
}

const EMU: f64 = 12_700.0;

/// The guides that are known so far, by name.
struct Known<'a>(HashMap<&'a str, f64>);

impl<'a> Known<'a> {
    fn new(w: f64, h: f64) -> Self {
        let (short, long) = (w.min(h), w.max(h));
        let mut all: HashMap<&str, f64> = [
            ("w", w),
            ("h", h),
            ("l", 0.0),
            ("t", 0.0),
            ("r", w),
            ("b", h),
            ("hc", w / 2.0),
            ("vc", h / 2.0),
            ("ss", short),
            ("ls", long),
            ("cd2", 10_800_000.0),
            ("cd4", 5_400_000.0),
            ("cd8", 2_700_000.0),
            ("3cd4", 16_200_000.0),
            ("3cd8", 8_100_000.0),
            ("5cd8", 13_500_000.0),
            ("7cd8", 18_900_000.0),
        ]
        .into();
        for (name, v, by) in [("wd2", w, 2.0), ("wd3", w, 3.0), ("wd4", w, 4.0), ("wd5", w, 5.0), ("wd6", w, 6.0)] {
            all.insert(name, v / by);
        }
        for (name, by) in [("wd8", 8.0), ("wd10", 10.0), ("wd12", 12.0), ("wd32", 32.0)] {
            all.insert(name, w / by);
        }
        for (name, by) in [("hd2", 2.0), ("hd3", 3.0), ("hd4", 4.0), ("hd5", 5.0), ("hd6", 6.0), ("hd8", 8.0)] {
            all.insert(name, h / by);
        }
        for (name, by) in [("ssd2", 2.0), ("ssd4", 4.0), ("ssd6", 6.0), ("ssd8", 8.0), ("ssd16", 16.0), ("ssd32", 32.0)]
        {
            all.insert(name, short / by);
        }
        Known(all)
    }

    /// A number or a guide. What is not known counts as nothing.
    fn value(&self, v: &str) -> f64 {
        let known = self.0.get(v).copied().or_else(|| v.parse().ok()).unwrap_or(0.0);
        if known.is_finite() { known.clamp(-1e12, 1e12) } else { 0.0 }
    }

    fn formula(&self, f: &str) -> f64 {
        let mut words = f.split_whitespace();
        let op = words.next().unwrap_or_default();
        let mut next = || words.next().map_or(0.0, |v| self.value(v));
        let (x, y, z) = (next(), next(), next());
        // Angles are in 60000ths of a degree.
        let angle = |a: f64| (a / 60_000.0).to_radians();
        let by = |a: f64, b: f64| if b == 0.0 { 0.0 } else { a / b };
        match op {
            "*/" => by(x * y, z),
            "+-" => x + y - z,
            "+/" => by(x + y, z),
            "?:" => {
                if x > 0.0 {
                    y
                } else {
                    z
                }
            }
            "abs" => x.abs(),
            "at2" => y.atan2(x).to_degrees() * 60_000.0,
            "cat2" => x * z.atan2(y).cos(),
            "sat2" => x * z.atan2(y).sin(),
            "cos" => x * angle(y).cos(),
            "sin" => x * angle(y).sin(),
            "tan" => x * angle(y).tan(),
            "max" => x.max(y),
            "min" => x.min(y),
            "mod" => (x * x + y * y + z * z).sqrt(),
            "pin" => y.min(z).max(x),
            "sqrt" => x.max(0.0).sqrt(),
            "val" => x,
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(name: &str, size: (f32, f32), given: &[(&str, &str)]) -> Vec<Contour> {
        let Outline::Free(all) = Definition::named(name).unwrap().worked_out(size, given).unwrap().outline else {
            panic!()
        };
        all.to_vec()
    }

    #[test]
    fn every_named_shape_can_be_worked_out_and_stays_near_its_place() {
        let text = include_str!("../../../../assets/shapes/presets.txt");
        let names: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("= ")).collect();
        assert_eq!(names.len(), 187);
        for name in names {
            for c in paths(name, (200.0, 100.0), &[]) {
                assert!(matches!(c.steps[0], Step::Move(..)), "{name}");
                for (x, y) in c.steps.iter().filter_map(Step::end) {
                    // Callouts and tabs point to something beside them.
                    assert!((-1.0..=2.0).contains(&x) && (-1.0..=2.0).contains(&y), "{name}: {x} {y}");
                }
            }
        }
    }

    #[test]
    fn an_arrow_has_the_corners_that_its_definition_gives() {
        // ECMA-376, presetShapeDefinitions: the head takes half of the shorter side, the shaft half of the height.
        let arrow = |given: &[(&str, &str)]| -> Vec<(f32, f32)> {
            paths("rightArrow", (200.0, 100.0), given)[0].steps.iter().filter_map(Step::end).collect()
        };
        let usual = [(0.0, 0.25), (0.75, 0.25), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.75, 0.75), (0.0, 0.75)];
        assert_eq!(arrow(&[]), usual);
        let thin = arrow(&[("adj1", "val 20000"), ("adj2", "val 100000")]);
        assert_eq!(thin[1], (0.5, 0.4));
    }

    #[test]
    fn a_circle_of_arcs_comes_back_to_where_it_began() {
        let steps = &paths("ellipse", (200.0, 100.0), &[])[0].steps;
        let near = |p: Option<(f32, f32)>, q: (f32, f32)| {
            p.is_some_and(|p| (p.0 - q.0).abs() < 1e-4 && (p.1 - q.1).abs() < 1e-4)
        };
        let ends = [(0.0, 0.5), (0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)];
        assert!(steps.iter().zip(ends).all(|(s, e)| near(s.end(), e)), "{steps:?}");
    }

    #[test]
    fn what_makes_no_sense_does_no_harm() {
        for f in ["*/ 1 1 0", "sqrt -4", "val nan", "val 1e999", "at2 0 0", "", "what 1 2", "tan 1 5400000"] {
            assert!(Known::new(1.0, 1.0).formula(f).is_finite(), "{f}");
        }
    }
}
