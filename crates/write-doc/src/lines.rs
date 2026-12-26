//! Lines around cells, paragraphs and letters, and colours behind them.
use crate::{
    format::{Gap, LineStyle},
    model::Props,
    order,
    theme::Paint,
    xml::{El, Node},
};

/// A line to put around something. Its width is in points, and without a colour it is that of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub style: LineStyle,
    pub width: f32,
    pub color: Option<Paint>,
}

impl Line {
    /// The line as an element, this far from what it is around.
    pub(crate) fn element(&self, name: &str, space: f32) -> El {
        let style = match self.style {
            LineStyle::Single => "single",
            LineStyle::Double => "double",
            LineStyle::Dotted => "dotted",
            LineStyle::Dashed => "dashed",
            LineStyle::DotDash => "dotDash",
            LineStyle::Wave => "wave",
            LineStyle::Triple => "triple",
            LineStyle::ThinThickThin(Gap::Small) => "thinThickThinSmallGap",
            LineStyle::ThinThickThin(Gap::Medium) => "thinThickThinMediumGap",
            LineStyle::ThinThickThin(Gap::Large) => "thinThickThinLargeGap",
            LineStyle::ThickThin(Gap::Small) => "thinThickSmallGap",
            LineStyle::ThickThin(Gap::Medium) => "thinThickMediumGap",
            LineStyle::ThickThin(Gap::Large) => "thinThickLargeGap",
            LineStyle::ThinThick(Gap::Small) => "thickThinSmallGap",
            LineStyle::ThinThick(Gap::Medium) => "thickThinMediumGap",
            LineStyle::ThinThick(Gap::Large) => "thickThinLargeGap",
        };
        let e = match &self.color {
            Some(c) => c.element(name, "w:color"),
            None => El::new(name).with("w:color", "auto"),
        };
        let e = e.with("w:val", style).with("w:sz", format!("{:.0}", self.width * 8.0));
        e.with("w:space", format!("{space:.0}"))
    }
}

/// Which lines of the selected cells or paragraphs. Between paragraphs there are only those from side to side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    All,
    Outside,
    Inside,
    InsideH,
    InsideV,
    Top,
    Bottom,
    Left,
    Right,
}

pub(crate) const SIDES: [&str; 6] = ["w:top", "w:left", "w:bottom", "w:right", "w:insideH", "w:insideV"];
/// Files that start from the beginning of lines have other names for the same sides.
const SAME: [(&str, &str); 2] = [("w:left", "w:start"), ("w:right", "w:end")];

fn other(side: &str) -> Option<&'static str> {
    SAME.iter().find(|s| s.0 == side).map(|s| s.1)
}

impl Edge {
    /// Whether one side is among these.
    pub fn has_side(self, side: Edge) -> bool {
        let inside = matches!(side, Edge::InsideH | Edge::InsideV);
        match self {
            Edge::All => true,
            Edge::Outside => !inside,
            Edge::Inside => inside,
            one => one == side,
        }
    }

    pub(crate) fn has(self, side: &str) -> bool {
        let of = [Edge::Top, Edge::Left, Edge::Bottom, Edge::Right, Edge::InsideH, Edge::InsideV];
        // Paragraphs have another name for the lines between them.
        let side = if side == "w:between" { "w:insideH" } else { side };
        SIDES.iter().zip(of).any(|(name, one)| *name == side && self.has_side(one))
    }
}

/// Sets one side in the list of lines under `key`, or takes away what it says about that side.
pub(crate) fn set_side(props: &mut Props, key: &str, side: &str, to: Option<El>) {
    let mut all = props.el(key).unwrap_or_else(|| El::new(&format!("w:{key}")));
    let names = [Some(side), other(side)];
    let old = names.into_iter().flatten().find(|n| all.get(n).is_some());
    let name = old.unwrap_or(side).to_string();
    all.kids.retain(|k| !matches!(k, Node::El(k) if names.contains(&Some(k.name.as_str()))));
    if let Some(mut line) = to {
        line.name = name;
        order::place(&mut all, line, order::SIDES);
    }
    *props = props.with(key, (!all.kids.is_empty()).then(|| all.to_string()).as_deref());
}

/// A colour behind something, or none.
pub(crate) fn ground(paint: Option<Paint>) -> El {
    let e = paint.map_or_else(|| El::new("w:shd").with("w:fill", "auto"), |p| p.fill("w:shd"));
    e.with("w:val", "clear").with("w:color", "auto")
}
