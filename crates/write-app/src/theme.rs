//! Colours of the window: calm blue-grey surfaces, one accent, and four icon colours that tell
//! kinds of commands apart.
use gpui::{BoxShadow, Hsla, Rgba, px};
use std::sync::OnceLock;
use write_doc::format::Rgb;

/// A colour by lightness (0 to 1), chroma and hue in degrees, which keeps equal steps looking equal.
pub fn oklch(l: f32, c: f32, h: f32) -> Hsla {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let cube = |v: f32| v * v * v;
    let (x, y, z) = (
        cube(l + 0.396_337_78 * a + 0.215_803_76 * b),
        cube(l - 0.105_561_346 * a - 0.063_854_17 * b),
        cube(l - 0.089_484_18 * a - 1.291_485_5 * b),
    );
    let encode = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    };
    Rgba {
        r: encode(4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z),
        g: encode(-1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z),
        b: encode(-0.004_196_086 * x - 0.703_418_6 * y + 1.707_614_7 * z),
        a: 1.0,
    }
    .into()
}

pub fn color(c: Rgb) -> Hsla {
    Rgba { r: f32::from(c.0) / 255.0, g: f32::from(c.1) / 255.0, b: f32::from(c.2) / 255.0, a: 1.0 }.into()
}

/// Colours of a section: a strong one, a soft surface and text on that surface.
pub struct Tint {
    pub strong: Hsla,
    pub soft: Hsla,
    pub text: Hsla,
}

pub struct Theme {
    pub back: Hsla,
    pub surface: Hsla,
    pub text: Hsla,
    pub quiet: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub edge: Hsla,
    /// The frame of a box, which must stand out from what is around it.
    pub box_edge: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub hover: Hsla,
    pub press: Hsla,
    pub chosen: Hsla,
    pub chosen_edge: Hsla,
    pub tile: Hsla,
    pub on_accent: Hsla,
    pub blue: Hsla,
    pub green: Hsla,
    pub amber: Hsla,
    pub rose: Hsla,
    pub violet: Hsla,
    pub shade: Hsla,
    pub select: Hsla,
    /// Behind text that was looked for, and behind the place that is gone to.
    pub found: Hsla,
    pub found_now: Hsla,
    pub danger: Hsla,
    /// Sections take these in turn.
    pub tints: [Tint; 3],
}

pub fn theme() -> &'static Theme {
    static T: OnceLock<Theme> = OnceLock::new();
    T.get_or_init(|| Theme {
        back: oklch(0.955, 0.018, 255.0),
        surface: gpui::white(),
        text: oklch(0.26, 0.05, 265.0),
        quiet: oklch(0.45, 0.045, 262.0),
        faint: oklch(0.53, 0.04, 262.0),
        line: oklch(0.91, 0.02, 258.0),
        edge: oklch(0.84, 0.03, 258.0),
        box_edge: oklch(0.65, 0.04, 258.0),
        accent: oklch(0.49, 0.2, 264.0),
        accent_hover: oklch(0.44, 0.2, 264.0),
        hover: oklch(0.965, 0.015, 258.0),
        press: oklch(0.925, 0.03, 260.0),
        chosen: oklch(0.94, 0.035, 262.0),
        chosen_edge: oklch(0.72, 0.13, 264.0),
        tile: oklch(0.975, 0.01, 258.0),
        on_accent: gpui::white(),
        blue: oklch(0.55, 0.15, 235.0),
        green: oklch(0.55, 0.13, 165.0),
        amber: oklch(0.66, 0.16, 62.0),
        rose: oklch(0.6, 0.21, 8.0),
        violet: oklch(0.52, 0.2, 300.0),
        shade: oklch(0.4, 0.1, 262.0),
        select: oklch(0.62, 0.17, 262.0).opacity(0.28),
        found: oklch(0.86, 0.16, 88.0).opacity(0.5),
        found_now: oklch(0.8, 0.17, 68.0),
        danger: oklch(0.52, 0.19, 25.0),
        tints: [
            Tint { strong: oklch(0.5, 0.09, 262.0), soft: oklch(0.96, 0.012, 262.0), text: oklch(0.42, 0.04, 262.0) },
            Tint { strong: oklch(0.5, 0.11, 168.0), soft: oklch(0.955, 0.035, 168.0), text: oklch(0.37, 0.075, 168.0) },
            Tint { strong: oklch(0.53, 0.12, 55.0), soft: oklch(0.962, 0.04, 80.0), text: oklch(0.43, 0.085, 62.0) },
        ],
    })
}

/// The shadow under a surface that lies on the window.
pub fn raised() -> Vec<BoxShadow> {
    let c = theme().shade;
    vec![
        BoxShadow::new(px(0.), px(1.), c.opacity(0.07)).blur_radius(px(2.)),
        BoxShadow::new(px(0.), px(10.), c.opacity(0.24)).blur_radius(px(26.)).spread_radius(px(-12.)),
    ]
}

/// The shadow under a sheet of paper.
pub fn paper() -> Vec<BoxShadow> {
    let c = theme().shade;
    vec![
        BoxShadow::new(px(0.), px(2.), c.opacity(0.08)).blur_radius(px(6.)),
        BoxShadow::new(px(0.), px(20.), c.opacity(0.26)).blur_radius(px(44.)).spread_radius(px(-18.)),
    ]
}

/// The shadow under menus and tips, which float above everything.
pub fn floating() -> Vec<BoxShadow> {
    let c = theme().shade;
    vec![
        BoxShadow::new(px(0.), px(0.), c.opacity(0.16)).spread_radius(px(1.)),
        BoxShadow::new(px(0.), px(12.), c.opacity(0.3)).blur_radius(px(32.)).spread_radius(px(-8.)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklch_matches_the_browser() {
        // What a browser makes of oklch(.49 .2 264).
        let c: Rgba = oklch(0.49, 0.2, 264.0).into();
        let bytes = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32);
        for (a, b) in bytes.iter().zip([33, 82, 206]) {
            assert!((a - b).abs() <= 3, "{bytes:?}");
        }
    }

    /// Text must keep a contrast of 4.5 to 1 with what is behind it.
    #[test]
    fn text_can_be_read() {
        let light = |c: Hsla| {
            let c: Rgba = c.into();
            let l = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * l(c.r) + 0.7152 * l(c.g) + 0.0722 * l(c.b)
        };
        let contrast = |a: Hsla, b: Hsla| {
            let (a, b) = (light(a) + 0.05, light(b) + 0.05);
            a.max(b) / a.min(b)
        };
        let t = theme();
        let mut pairs = vec![
            (t.text, t.back),
            (t.quiet, t.back),
            (t.faint, t.surface),
            (t.accent, t.surface),
            (t.accent, t.chosen),
            (t.quiet, t.tile),
            (t.on_accent, t.accent),
            (t.danger, t.surface),
        ];
        for tint in &t.tints {
            pairs.push((tint.text, tint.soft));
            pairs.push((t.on_accent, tint.strong));
        }
        for (i, (a, b)) in pairs.into_iter().enumerate() {
            assert!(contrast(a, b) >= 4.5, "pair {i}: {}", contrast(a, b));
        }
        assert!(contrast(t.box_edge, t.surface) >= 3.0);
    }
}
