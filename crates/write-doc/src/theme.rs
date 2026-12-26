//! Fonts and colours that a document takes from its theme.
use crate::{
    format::Rgb,
    package::Package,
    xml::{El, Node, parse_part},
};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Debug, Default)]
pub struct Theme {
    /// By name as used in run properties, such as `minorHAnsi`.
    fonts: HashMap<&'static str, Arc<str>>,
    /// The same for one kind of letters, such as `Arab`.
    scripts: Vec<(&'static str, String, Arc<str>)>,
    colors: HashMap<String, Rgb>,
    /// Ways to fill shapes, ways to fill what is behind them, and lines. Shapes name them by number.
    fills: Vec<El>,
    grounds: Vec<El>,
    lines: Vec<El>,
}

impl Theme {
    pub(crate) fn read(package: &Package, main: &str) -> Theme {
        let part = package.rel_of_kind(main, "theme").and_then(|r| package.get(&r.target).cloned());
        let Some(Ok(doc)) = part.map(|b| parse_part(&b)) else { return Theme::default() };
        let mut t = Theme::default();
        for (group, names) in [
            ("a:majorFont", ["majorAscii", "majorHAnsi", "majorEastAsia", "majorBidi"]),
            ("a:minorFont", ["minorAscii", "minorHAnsi", "minorEastAsia", "minorBidi"]),
        ] {
            let Some(g) = doc.root.find(group) else { continue };
            for (name, kind) in names.into_iter().zip(["a:latin", "a:latin", "a:ea", "a:cs"]) {
                if let Some(f) = g.get(kind).and_then(|e| e.attr("typeface")).filter(|f| !f.is_empty()) {
                    t.fonts.insert(name, f.into());
                }
            }
            for e in g.els().filter(|e| e.name == "a:font") {
                if let (Some(script), Some(f)) = (e.attr("script"), e.attr("typeface").filter(|f| !f.is_empty())) {
                    t.scripts.push((names[3], script.into(), f.into()));
                }
            }
        }
        for c in doc.root.find("a:clrScheme").into_iter().flat_map(|s| s.els()) {
            let value = c.els().next().and_then(|v| v.attr("lastClr").or_else(|| v.attr("val"))).and_then(Rgb::hex);
            if let Some(rgb) = value {
                t.colors.insert(c.local().into(), rgb);
            }
        }
        let list = |name: &str| doc.root.find(name).map_or_else(Vec::new, |l| l.els().cloned().collect());
        t.fills = list("a:fillStyleLst");
        t.grounds = list("a:bgFillStyleLst");
        t.lines = list("a:lnStyleLst");
        t
    }

    /// GB-01: the fill with this number, in the colour that a shape asks for: an element such as `a:schemeClr`.
    pub fn fill(&self, number: usize, color: &El) -> Option<El> {
        let from = number.checked_sub(1001).map_or((&self.fills, number.checked_sub(1)), |n| (&self.grounds, Some(n)));
        from.0.get(from.1?).map(|e| in_color(e, color))
    }

    /// The line with this number, in the colour that a shape asks for.
    pub fn line(&self, number: usize, color: &El) -> Option<El> {
        self.lines.get(number.checked_sub(1)?).map(|e| in_color(e, color))
    }

    /// A colour in a drawing. Word has colours of its own for a document that comes without a theme.
    pub fn drawn(&self, name: &str) -> Option<Rgb> {
        let own = self.color(name, None, None);
        own.or_else(|| OFFICE.iter().find(|(n, _)| *n == slot(name)).map(|(_, rgb)| *rgb))
    }

    /// The font with a name such as `minorHAnsi`. The one for complex text depends on its language (RL-11).
    pub fn font(&self, name: &str, script: &str) -> Option<Arc<str>> {
        let own = self.scripts.iter().find(|(n, s, _)| *n == name && s == script).map(|(.., f)| f);
        own.or_else(|| self.fonts.get(name)).cloned()
    }

    /// A theme colour made lighter by `tint` or darker by `shade`, both hexadecimal out of FF.
    pub fn color(&self, name: &str, tint: Option<&str>, shade: Option<&str>) -> Option<Rgb> {
        let base = *self.colors.get(slot(name))?;
        let part = |s: Option<&str>| s.and_then(|s| u8::from_str_radix(s, 16).ok()).map(|n| f32::from(n) / 255.0);
        // In lightness, not in red, green and blue (ST-15).
        Some(match (part(tint), part(shade)) {
            (Some(t), _) => with_lightness(base, |l| l * t + (1.0 - t)),
            (_, Some(s)) => with_lightness(base, |l| l * s),
            _ => base,
        })
    }
}

/// What a colour is called in the theme itself.
fn slot(name: &str) -> &str {
    match name {
        "dark1" | "text1" | "tx1" => "dk1",
        "light1" | "background1" | "bg1" => "lt1",
        "dark2" | "text2" | "tx2" => "dk2",
        "light2" | "background2" | "bg2" => "lt2",
        "hyperlink" => "hlink",
        "followedHyperlink" => "folHlink",
        other => other,
    }
}

/// The same element with `color` wherever it leaves the colour open. What is done to that place is done to `color`.
fn in_color(e: &El, color: &El) -> El {
    let open = e.name == "a:schemeClr" && e.attr("val") == Some("phClr");
    let kids = e.kids.iter().map(|k| match k {
        Node::El(e) => Node::El(in_color(e, color)),
        other => other.clone(),
    });
    let first = if open { color.kids.clone() } else { Vec::new() };
    let like = if open { color } else { e };
    let mut new = El::new(&like.name);
    new.attrs = like.attrs.clone();
    new.kids = first.into_iter().chain(kids).collect();
    new
}

/// What Word draws with in a document without a theme.
const OFFICE: [(&str, Rgb); 12] = [
    ("dk1", Rgb(0x00, 0x00, 0x00)),
    ("lt1", Rgb(0xFF, 0xFF, 0xFF)),
    ("dk2", Rgb(0x0E, 0x28, 0x41)),
    ("lt2", Rgb(0xE8, 0xE8, 0xE8)),
    ("accent1", Rgb(0x15, 0x60, 0x82)),
    ("accent2", Rgb(0xE9, 0x71, 0x32)),
    ("accent3", Rgb(0x19, 0x6B, 0x24)),
    ("accent4", Rgb(0x0F, 0x9E, 0xD5)),
    ("accent5", Rgb(0xA0, 0x2B, 0x93)),
    ("accent6", Rgb(0x4E, 0xA7, 0x2E)),
    ("hlink", Rgb(0x46, 0x78, 0x86)),
    ("folHlink", Rgb(0x96, 0x60, 0x7D)),
];

/// A colour to give to something, which may follow the theme of the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Paint {
    pub rgb: Rgb,
    theme: Option<(&'static str, Option<Mix>)>,
}

/// How far a theme colour is mixed with white or black, out of 255. Less is further.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Mix {
    White(u8),
    Black(u8),
}

impl Mix {
    fn of(self, base: Rgb) -> Rgb {
        let part = |n: u8| f32::from(n) / 255.0;
        match self {
            Mix::White(n) => with_lightness(base, |l| l * part(n) + 1.0 - part(n)),
            Mix::Black(n) => with_lightness(base, |l| l * part(n)),
        }
    }
}

impl Paint {
    pub fn plain(rgb: Rgb) -> Paint {
        Paint { rgb, theme: None }
    }
    /// The colour as an element that fills something with it.
    pub(crate) fn fill(&self, name: &str) -> El {
        self.named(name, "w:fill", ["w:themeFill", "w:themeFillTint", "w:themeFillShade"])
    }
    /// The colour as an element, with its value under `attr`.
    pub(crate) fn element(&self, name: &str, attr: &str) -> El {
        self.named(name, attr, ["w:themeColor", "w:themeTint", "w:themeShade"])
    }
    fn named(&self, name: &str, attr: &str, [of, tint, shade]: [&str; 3]) -> El {
        let e = El::new(name).with(attr, format!("{:02X}{:02X}{:02X}", self.rgb.0, self.rgb.1, self.rgb.2));
        let Some((theme, mix)) = self.theme else { return e };
        let e = e.with(of, theme);
        match mix {
            Some(Mix::White(n)) => e.with(tint, format!("{n:02X}")),
            Some(Mix::Black(n)) => e.with(shade, format!("{n:02X}")),
            None => e,
        }
    }
}

const NAMES: [&str; 10] =
    ["background1", "text1", "background2", "text2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6"];

/// The colours of a document without a theme.
const PLAIN: [Rgb; 10] = [
    Rgb(0xFF, 0xFF, 0xFF),
    Rgb(0x00, 0x00, 0x00),
    Rgb(0xE8, 0xEC, 0xF6),
    Rgb(0x1B, 0x2A, 0x52),
    Rgb(0x1F, 0x3F, 0xA8),
    Rgb(0x0B, 0x7A, 0xA6),
    Rgb(0x0C, 0x7A, 0x5B),
    Rgb(0xC9, 0x6A, 0x0A),
    Rgb(0xC8, 0x1E, 0x4D),
    Rgb(0x6A, 0x3F, 0xBF),
];

impl Theme {
    /// A colour of the theme with this much of it left after mixing it with white, or with black.
    pub(crate) fn paint(&self, name: &'static str, part: Option<u8>, darker: bool) -> Paint {
        let own = self.color(name, None, None);
        let base = own.unwrap_or_else(|| PLAIN[NAMES.iter().position(|n| *n == name).unwrap_or(1)]);
        let mix = part.map(if darker { Mix::Black } else { Mix::White });
        Paint { rgb: mix.map_or(base, |m| m.of(base)), theme: own.is_some().then_some((name, mix)) }
    }

    /// Colours to choose from: ten columns, each with the colour itself and five lighter or darker
    /// ones, all with their names. Those of the theme change with it.
    pub fn palette(&self) -> Vec<[(String, Paint); 6]> {
        let own: Option<Vec<Rgb>> = NAMES.iter().map(|n| self.color(n, None, None)).collect();
        let colors = own.clone().unwrap_or(PLAIN.to_vec());
        const SHOWN: [&str; 4] = ["Background 1", "Text 1", "Background 2", "Text 2"];
        let column = |(i, (name, base)): (usize, (&'static str, Rgb))| {
            let shown = SHOWN.get(i).map_or_else(|| format!("Accent {}", i - 3), |s| s.to_string());
            use Mix::{Black, White};
            let (max, min) = (base.0.max(base.1).max(base.2), base.0.min(base.1).min(base.2));
            let light = (f32::from(max) + f32::from(min)) / 510.0;
            let mixes = match light {
                l if l > 0.99 => [0xF2, 0xD9, 0xBF, 0xA6, 0x80].map(Black),
                l if l < 0.01 => [0x80, 0xA6, 0xBF, 0xD9, 0xF2].map(White),
                l if l >= 0.8 => [0xE6, 0xBF, 0x80, 0x40, 0x1A].map(Black),
                l if l <= 0.2 => [0x1A, 0x40, 0x80, 0xBF, 0xE6].map(White),
                _ => [White(0x33), White(0x66), White(0x99), Black(0xBF), Black(0x80)],
            };
            let all: [Option<Mix>; 6] = std::array::from_fn(|i| i.checked_sub(1).map(|i| mixes[i]));
            all.map(|mix| {
                let rgb = mix.map_or(base, |m| m.of(base));
                let far = |n: u8, way: &str| format!("{shown}, {way} {:.0}%", (1.0 - f32::from(n) / 255.0) * 100.0);
                let shown = match mix {
                    None => shown.clone(),
                    Some(White(n)) => far(n, "Lighter"),
                    Some(Black(n)) => far(n, "Darker"),
                };
                (shown, Paint { rgb, theme: own.is_some().then_some((name, mix)) })
            })
        };
        NAMES.into_iter().zip(colors).enumerate().map(column).collect()
    }
}

pub fn with_lightness(c: Rgb, f: impl Fn(f32) -> f32) -> Rgb {
    Rgb::of(in_hsl(c.parts(), |[h, s, l]| [h, s, f(l)]))
}

/// Changes the hue, from 0 to 6, the saturation and the lightness of red, green and blue. More saturation than there
/// can be is kept for the red, green and blue that come out of it, as Word does.
pub fn in_hsl([r, g, b]: [f32; 3], f: impl FnOnce([f32; 3]) -> [f32; 3]) -> [f32; 3] {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    let [h, s, l] = f([h, s, l]);
    let (h, l) = (h.rem_euclid(6.0), l.clamp(0.0, 1.0));
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r, g, b].map(|v| (v + l - c / 2.0).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shade_works_on_lightness() {
        let t = Theme { colors: [("accent2".to_string(), Rgb(0xC0, 0x50, 0x4D))].into(), ..Theme::default() };
        // The example from Microsoft's notes; one step of rounding is allowed.
        let Rgb(r, g, b) = t.color("accent2", None, Some("BF")).unwrap();
        for (got, want) in [(r, 0x94u8), (g, 0x36), (b, 0x34)] {
            assert!(got.abs_diff(want) <= 1, "{r:02X}{g:02X}{b:02X}");
        }
    }
}
