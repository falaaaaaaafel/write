//! Fonts and colours that a document takes from its theme.
use crate::{format::Rgb, package::Package, xml::parse_part};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Debug, Default)]
pub struct Theme {
    /// By name as used in run properties, such as `minorHAnsi`.
    fonts: HashMap<&'static str, Arc<str>>,
    colors: HashMap<String, Rgb>,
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
        }
        for c in doc.root.find("a:clrScheme").into_iter().flat_map(|s| s.els()) {
            let value = c.els().next().and_then(|v| v.attr("lastClr").or_else(|| v.attr("val"))).and_then(Rgb::hex);
            if let Some(rgb) = value {
                t.colors.insert(c.local().into(), rgb);
            }
        }
        t
    }

    pub fn font(&self, name: &str) -> Option<Arc<str>> {
        self.fonts.get(name).cloned()
    }

    /// A theme colour made lighter by `tint` or darker by `shade`, both hexadecimal out of FF.
    pub fn color(&self, name: &str, tint: Option<&str>, shade: Option<&str>) -> Option<Rgb> {
        let slot = match name {
            "dark1" | "text1" | "tx1" => "dk1",
            "light1" | "background1" | "bg1" => "lt1",
            "dark2" | "text2" | "tx2" => "dk2",
            "light2" | "background2" | "bg2" => "lt2",
            "hyperlink" => "hlink",
            "followedHyperlink" => "folHlink",
            other => other,
        };
        let base = *self.colors.get(slot)?;
        let part = |s: Option<&str>| s.and_then(|s| u8::from_str_radix(s, 16).ok()).map(|n| f32::from(n) / 255.0);
        // In lightness, not in red, green and blue (ST-15).
        Some(match (part(tint), part(shade)) {
            (Some(t), _) => with_lightness(base, |l| l * t + (1.0 - t)),
            (_, Some(s)) => with_lightness(base, |l| l * s),
            _ => base,
        })
    }
}

pub fn with_lightness(c: Rgb, f: impl Fn(f32) -> f32) -> Rgb {
    let [r, g, b] = [c.0, c.1, c.2].map(|v| f32::from(v) / 255.0);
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
    let l = f(l).clamp(0.0, 1.0);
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
    let up = |v: f32| ((v + l - c / 2.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgb(up(r), up(g), up(b))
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
